//! Transactional `SQLite` project materialization, append-only history, migration, and recovery.

mod package;

use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    str::FromStr,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use amp_domain::{apply_group, validate_project_state};
use amp_types::{
    CommandGroup, CommandGroupKind, CommandResult, ContractError, ErrorCode, HistoryCommandRequest,
    ProjectCommand, ProjectId, ProjectRepository, ProjectSnapshot, ProjectState, Sha256Digest,
    canonical_json, decode_canonical,
};
use rusqlite::{Connection, MAIN_DB, OptionalExtension, Transaction, TransactionBehavior, params};
use sha2::{Digest, Sha256};

pub use package::{
    PackageAsset, PortablePackageLimits, PortableProjectManifest, import_collected_package,
    write_collected_package,
};

const MIGRATION_1_CHECKSUM: &str = "amp-project-store-schema-v1-append-only-2026-08-05";
const MIGRATION_2_CHECKSUM: &str =
    "amp-project-store-schema-v2-recovery-start-complete-ledger-2026-08-06";
const CURRENT_DATABASE_SCHEMA_VERSION: i64 = 2;
static BACKUP_SEQUENCE: AtomicU64 = AtomicU64::new(0);
const MIGRATION_1: &str = r"
CREATE TABLE projects (
    project_id TEXT PRIMARY KEY NOT NULL,
    revision INTEGER NOT NULL CHECK (revision >= 0),
    tree_hash TEXT NOT NULL,
    initial_state BLOB NOT NULL,
    state BLOB NOT NULL
) STRICT;

CREATE TABLE command_groups (
    group_id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(project_id),
    sequence_no INTEGER NOT NULL CHECK (sequence_no > 0),
    fingerprint TEXT NOT NULL,
    forward_group BLOB NOT NULL,
    inverse_commands BLOB NOT NULL,
    result BLOB NOT NULL,
    UNIQUE (project_id, sequence_no)
) STRICT;

CREATE INDEX command_groups_project_sequence
ON command_groups(project_id, sequence_no);

CREATE TRIGGER command_groups_no_update
BEFORE UPDATE ON command_groups
BEGIN
    SELECT RAISE(ABORT, 'command_groups is append-only');
END;

CREATE TRIGGER command_groups_no_delete
BEFORE DELETE ON command_groups
BEGIN
    SELECT RAISE(ABORT, 'command_groups is append-only');
END;
";

const MIGRATION_2: &str = r"
CREATE TABLE migration_history (
    event_id TEXT PRIMARY KEY NOT NULL,
    migration_id TEXT NOT NULL,
    source_version INTEGER NOT NULL CHECK (source_version >= 0),
    target_version INTEGER NOT NULL CHECK (target_version > source_version),
    code_checksum TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('started', 'completed')),
    verification_code TEXT NOT NULL,
    backup_hash TEXT,
    backup_file TEXT,
    CHECK ((backup_hash IS NULL) = (backup_file IS NULL)),
    CHECK (
        (state = 'started' AND verification_code = 'preflight-ok') OR
        (state = 'completed' AND verification_code = 'quick-check-and-foreign-keys-ok')
    ),
    UNIQUE (migration_id, state)
) STRICT;

CREATE TRIGGER migration_history_no_update
BEFORE UPDATE ON migration_history
BEGIN
    SELECT RAISE(ABORT, 'migration_history is append-only');
END;

CREATE TRIGGER migration_history_no_delete
BEFORE DELETE ON migration_history
BEGIN
    SELECT RAISE(ABORT, 'migration_history is append-only');
END;

CREATE TABLE recovery_events (
    recovery_id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id TEXT NOT NULL REFERENCES projects(project_id),
    prior_revision INTEGER NOT NULL CHECK (prior_revision >= 0),
    recovered_revision INTEGER NOT NULL CHECK (recovered_revision >= 0),
    recovered_tree_hash TEXT NOT NULL,
    reason_code TEXT NOT NULL CHECK (reason_code = 'materialization-mismatch'),
    verification_code TEXT NOT NULL CHECK (verification_code = 'canonical-replay-ok')
) STRICT;

CREATE TRIGGER recovery_events_no_update
BEFORE UPDATE ON recovery_events
BEGIN
    SELECT RAISE(ABORT, 'recovery_events is append-only');
END;

CREATE TRIGGER recovery_events_no_delete
BEFORE DELETE ON recovery_events
BEGIN
    SELECT RAISE(ABORT, 'recovery_events is append-only');
END;
";

/// A thread-safe local repository backed by one `SQLite` connection.
#[derive(Debug)]
pub struct SqliteProjectRepository {
    connection: Mutex<Connection>,
}

impl SqliteProjectRepository {
    /// Opens a database, applies recoverable migrations, and verifies/rebuilds materialized heads.
    ///
    /// # Errors
    ///
    /// Returns a storage or integrity error when `SQLite` cannot be configured or migrated.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, ContractError> {
        Self::open_internal(path.as_ref(), MigrationFault::None)
    }

    fn open_internal(path: &Path, fault: MigrationFault) -> Result<Self, ContractError> {
        let database_existed = path.metadata().is_ok_and(|metadata| metadata.len() > 0);
        let mut connection = Connection::open(path).map_err(|_| storage("database.open"))?;
        connection
            .busy_timeout(Duration::from_secs(5))
            .map_err(|_| storage("database.busy_timeout"))?;
        preflight_database_version(&connection)?;
        connection
            .execute_batch("PRAGMA foreign_keys = ON; PRAGMA synchronous = FULL;")
            .map_err(|_| storage("database.pragmas"))?;
        let _: String = connection
            .query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))
            .map_err(|_| storage("database.journal_mode"))?;
        migrate(&mut connection, path, database_existed, fault)?;
        validate_and_recover_materializations(&mut connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    /// Replays the canonical forward log from the immutable initial state.
    ///
    /// This is an explicit integrity operation rather than the normal load path.
    ///
    /// # Errors
    ///
    /// Returns an integrity error when any canonical row or the replayed materialization differs.
    pub fn replay(&self, project_id: ProjectId) -> Result<ProjectSnapshot, ContractError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| storage("database.lock"))?;
        let snapshot = replay_project(&connection, project_id)?;
        let (_, current) = load_project_row(&connection, project_id)?;
        if snapshot != current {
            return Err(integrity("projects.replay_mismatch"));
        }
        Ok(snapshot)
    }

    /// Returns the number of persisted groups for diagnostics and invariant tests.
    ///
    /// # Errors
    ///
    /// Returns a storage error when the row count cannot be read.
    pub fn group_count(&self, project_id: ProjectId) -> Result<u64, ContractError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| storage("database.lock"))?;
        let count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM command_groups WHERE project_id = ?1",
                [project_id.to_string()],
                |row| row.get(0),
            )
            .map_err(|_| storage("command_groups.count"))?;
        u64::try_from(count).map_err(|_| integrity("command_groups.count"))
    }

    /// Returns the number of append-only materialization recovery records for a project.
    ///
    /// # Errors
    ///
    /// Returns a storage error when the recovery ledger cannot be read.
    pub fn recovery_count(&self, project_id: ProjectId) -> Result<u64, ContractError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| storage("database.lock"))?;
        let count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM recovery_events WHERE project_id = ?1",
                [project_id.to_string()],
                |row| row.get(0),
            )
            .map_err(|_| storage("recovery_events.count"))?;
        u64::try_from(count).map_err(|_| integrity("recovery_events.count"))
    }

    /// Revalidates database pages, foreign keys, canonical logs, and every materialized head.
    ///
    /// # Errors
    ///
    /// Returns an integrity/storage error without rewriting append-only history.
    pub fn verify_all(&self) -> Result<(), ContractError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| storage("database.lock"))?;
        verify_database(&connection)?;
        let project_ids = project_ids(&connection)?;
        for project_id in project_ids {
            let replayed = replay_project(&connection, project_id)?;
            let (_, current) = load_project_row(&connection, project_id)?;
            if replayed != current {
                return Err(integrity("projects.replay_mismatch"));
            }
        }
        Ok(())
    }

    /// Returns the linked `SQLite` runtime version for dependency audit evidence.
    pub fn sqlite_version() -> &'static str {
        rusqlite::version()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum MigrationFault {
    None,
    AfterBackup,
    BeforeCommit,
}

impl ProjectRepository for SqliteProjectRepository {
    fn create(&self, state: &ProjectState) -> Result<Sha256Digest, ContractError> {
        validate_project_state(state)?;
        let tree_hash = state
            .tree_hash()
            .map_err(|_| integrity("project.tree_hash"))?;
        let state_bytes = encode_state(state)?;
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| storage("database.lock"))?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| storage("project.create.begin"))?;
        let exists = transaction
            .query_row(
                "SELECT 1 FROM projects WHERE project_id = ?1",
                [state.project_id.to_string()],
                |_| Ok(()),
            )
            .optional()
            .map_err(|_| storage("project.create.lookup"))?
            .is_some();
        if exists {
            return Err(ContractError::new(
                ErrorCode::DuplicateId,
                "project.project_id",
                false,
            ));
        }
        transaction
            .execute(
                "INSERT INTO projects \
                 (project_id, revision, tree_hash, initial_state, state) \
                 VALUES (?1, 0, ?2, ?3, ?3)",
                params![
                    state.project_id.to_string(),
                    tree_hash.to_string(),
                    state_bytes
                ],
            )
            .map_err(|_| storage("project.create.insert"))?;
        transaction
            .commit()
            .map_err(|_| storage("project.create.commit"))?;
        Ok(tree_hash)
    }

    fn load(&self, project_id: ProjectId) -> Result<ProjectSnapshot, ContractError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| storage("database.lock"))?;
        let (_, snapshot) = load_project_row(&connection, project_id)?;
        Ok(snapshot)
    }

    fn apply(&self, group: &CommandGroup) -> Result<CommandResult, ContractError> {
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| storage("database.lock"))?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| storage("command_group.begin"))?;
        let result = apply_transaction(&transaction, group)?;
        transaction
            .commit()
            .map_err(|_| storage("command_group.commit"))?;
        Ok(result)
    }

    fn undo(&self, request: &HistoryCommandRequest) -> Result<CommandResult, ContractError> {
        self.apply_history(request, false)
    }

    fn redo(&self, request: &HistoryCommandRequest) -> Result<CommandResult, ContractError> {
        self.apply_history(request, true)
    }
}

impl SqliteProjectRepository {
    fn apply_history(
        &self,
        request: &HistoryCommandRequest,
        redo: bool,
    ) -> Result<CommandResult, ContractError> {
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| storage("database.lock"))?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| storage("history.begin"))?;
        let (forward_bytes, inverse_bytes): (Vec<u8>, Vec<u8>) = transaction
            .query_row(
                "SELECT forward_group, inverse_commands FROM command_groups \
                 WHERE group_id = ?1 AND project_id = ?2",
                params![
                    request.original_group_id.to_string(),
                    request.project_id.to_string()
                ],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|_| storage("history.original.lookup"))?
            .ok_or_else(|| {
                ContractError::new(ErrorCode::NotFound, "history.original_group_id", false)
            })?;
        let commands = if redo {
            let original = decode_group(&forward_bytes, "history.forward_group")?;
            original.commands
        } else {
            decode_commands(&inverse_bytes, "history.inverse_commands")?
        };
        let kind = if redo {
            CommandGroupKind::Redo {
                original_group_id: request.original_group_id,
            }
        } else {
            CommandGroupKind::Undo {
                original_group_id: request.original_group_id,
            }
        };
        let group = CommandGroup {
            schema_version: 1,
            group_id: request.group_id,
            project_id: request.project_id,
            actor_id: request.actor_id,
            trace_id: request.trace_id,
            expected_revision: request.expected_revision,
            expected_tree_hash: request.expected_tree_hash,
            kind,
            commands,
        };
        let result = apply_transaction(&transaction, &group)?;
        transaction
            .commit()
            .map_err(|_| storage("history.commit"))?;
        Ok(result)
    }
}

fn import_replayed_project(
    repository: &SqliteProjectRepository,
    initial: &ProjectState,
    groups: &[CommandGroup],
    expected: &ProjectSnapshot,
) -> Result<ProjectSnapshot, ContractError> {
    validate_project_state(initial)?;
    let initial_hash = initial
        .tree_hash()
        .map_err(|_| integrity("package.import.initial_hash"))?;
    let mut replayed = ProjectSnapshot {
        revision: 0,
        project_tree_hash: initial_hash,
        state: initial.clone(),
    };
    for group in groups {
        replayed = apply_group(&replayed, group)?.snapshot;
    }
    if &replayed != expected {
        return Err(integrity("package.import.replay"));
    }
    let initial_bytes = encode_state(initial)?;
    let mut connection = repository
        .connection
        .lock()
        .map_err(|_| storage("database.lock"))?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| storage("package.import.begin"))?;
    let exists = transaction
        .query_row(
            "SELECT 1 FROM projects WHERE project_id = ?1",
            [initial.project_id.to_string()],
            |_| Ok(()),
        )
        .optional()
        .map_err(|_| storage("package.import.lookup"))?
        .is_some();
    if exists {
        return Err(ContractError::new(
            ErrorCode::DuplicateId,
            "package.project_id",
            false,
        ));
    }
    transaction
        .execute(
            "INSERT INTO projects \
             (project_id, revision, tree_hash, initial_state, state) \
             VALUES (?1, 0, ?2, ?3, ?3)",
            params![
                initial.project_id.to_string(),
                initial_hash.to_string(),
                initial_bytes
            ],
        )
        .map_err(|_| storage("package.import.project"))?;
    for group in groups {
        apply_transaction(&transaction, group)?;
    }
    let (_, imported) = load_project_row(&transaction, initial.project_id)?;
    if &imported != expected {
        return Err(integrity("package.import.materialization"));
    }
    transaction
        .commit()
        .map_err(|_| storage("package.import.commit"))?;
    Ok(imported)
}

fn migrate(
    connection: &mut Connection,
    database_path: &Path,
    database_existed: bool,
    fault: MigrationFault,
) -> Result<(), ContractError> {
    let user_version: i64 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|_| storage("migration.user_version"))?;
    if user_version > CURRENT_DATABASE_SCHEMA_VERSION {
        return Err(ContractError::new(
            ErrorCode::InvalidSchema,
            "migration.database_newer",
            false,
        ));
    }
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (\
                 version INTEGER PRIMARY KEY NOT NULL, \
                 checksum TEXT NOT NULL\
             ) STRICT;",
        )
        .map_err(|_| storage("migration.table"))?;
    reject_unknown_migration_versions(connection)?;
    let checksum = connection
        .query_row(
            "SELECT checksum FROM schema_migrations WHERE version = 1",
            [],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|_| storage("migration.lookup"))?;
    match checksum {
        Some(checksum) if checksum == MIGRATION_1_CHECKSUM => {}
        Some(_) => return Err(integrity("migration.1.checksum")),
        None => {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|_| storage("migration.begin"))?;
            transaction
                .execute_batch(MIGRATION_1)
                .map_err(|_| storage("migration.1.apply"))?;
            transaction
                .execute(
                    "INSERT INTO schema_migrations(version, checksum) VALUES (1, ?1)",
                    [MIGRATION_1_CHECKSUM],
                )
                .map_err(|_| storage("migration.1.record"))?;
            transaction
                .commit()
                .map_err(|_| storage("migration.1.commit"))?;
        }
    }

    let migration_2 = connection
        .query_row(
            "SELECT checksum FROM schema_migrations WHERE version = 2",
            [],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|_| storage("migration.2.lookup"))?;
    match migration_2 {
        Some(checksum) if checksum == MIGRATION_2_CHECKSUM => {
            verify_migration_2_ledger(connection)?;
            Ok(())
        }
        Some(_) => Err(integrity("migration.2.checksum")),
        None => {
            let backup = if database_existed {
                create_migration_backup(connection, database_path, 1)?
            } else {
                None
            };
            if fault == MigrationFault::AfterBackup {
                return Err(storage("migration.injected.after_backup"));
            }
            apply_migration_2(connection, backup.as_ref(), fault)
        }
    }
}

fn preflight_database_version(connection: &Connection) -> Result<(), ContractError> {
    let user_version: i64 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|_| storage("migration.user_version"))?;
    if user_version > CURRENT_DATABASE_SCHEMA_VERSION {
        return Err(ContractError::new(
            ErrorCode::InvalidSchema,
            "migration.database_newer",
            false,
        ));
    }
    let has_ledger: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM sqlite_schema \
             WHERE type = 'table' AND name = 'schema_migrations'",
            [],
            |row| row.get(0),
        )
        .map_err(|_| storage("migration.table.preflight"))?;
    if has_ledger == 1 {
        reject_unknown_migration_versions(connection)?;
    }
    Ok(())
}

fn apply_migration_2(
    connection: &mut Connection,
    backup: Option<&MigrationBackup>,
    fault: MigrationFault,
) -> Result<(), ContractError> {
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| storage("migration.2.begin"))?;
    transaction
        .execute_batch(MIGRATION_2)
        .map_err(|_| storage("migration.2.apply"))?;
    verify_database(&transaction)?;
    transaction
        .execute(
            "INSERT INTO migration_history \
             (event_id, migration_id, source_version, target_version, code_checksum, state, \
              verification_code, backup_hash, backup_file) \
             VALUES \
             ('sqlite-schema-000-to-001:started', 'sqlite-schema-000-to-001', 0, 1, ?1, \
              'started', 'preflight-ok', NULL, NULL), \
             ('sqlite-schema-000-to-001:completed', 'sqlite-schema-000-to-001', 0, 1, ?1, \
              'completed', 'quick-check-and-foreign-keys-ok', NULL, NULL)",
            [MIGRATION_1_CHECKSUM],
        )
        .map_err(|_| storage("migration.1.history"))?;
    let (backup_hash, backup_file) = backup.map_or((None, None), |backup| {
        (
            Some(backup.content_hash.to_string()),
            Some(backup.file_name.clone()),
        )
    });
    transaction
        .execute(
            "INSERT INTO migration_history \
             (event_id, migration_id, source_version, target_version, code_checksum, state, \
              verification_code, backup_hash, backup_file) \
             VALUES \
             ('sqlite-schema-001-to-002:started', 'sqlite-schema-001-to-002', 1, 2, ?1, \
              'started', 'preflight-ok', ?2, ?3), \
             ('sqlite-schema-001-to-002:completed', 'sqlite-schema-001-to-002', 1, 2, ?1, \
              'completed', 'quick-check-and-foreign-keys-ok', ?2, ?3)",
            params![MIGRATION_2_CHECKSUM, backup_hash, backup_file],
        )
        .map_err(|_| storage("migration.2.history"))?;
    transaction
        .execute(
            "INSERT INTO schema_migrations(version, checksum) VALUES (2, ?1)",
            [MIGRATION_2_CHECKSUM],
        )
        .map_err(|_| storage("migration.2.record"))?;
    transaction
        .pragma_update(None, "user_version", CURRENT_DATABASE_SCHEMA_VERSION)
        .map_err(|_| storage("migration.2.user_version"))?;
    if fault == MigrationFault::BeforeCommit {
        return Err(storage("migration.injected.before_commit"));
    }
    transaction
        .commit()
        .map_err(|_| storage("migration.2.commit"))
}

fn verify_migration_2_ledger(connection: &Connection) -> Result<(), ContractError> {
    let user_version: i64 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|_| storage("migration.user_version"))?;
    if user_version != CURRENT_DATABASE_SCHEMA_VERSION {
        return Err(integrity("migration.user_version"));
    }
    let rows: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM migration_history \
             WHERE \
               (migration_id = 'sqlite-schema-000-to-001' AND source_version = 0 \
                AND target_version = 1 AND code_checksum = ?1) \
               OR \
               (migration_id = 'sqlite-schema-001-to-002' AND source_version = 1 \
                AND target_version = 2 AND code_checksum = ?2)",
            params![MIGRATION_1_CHECKSUM, MIGRATION_2_CHECKSUM],
            |row| row.get(0),
        )
        .map_err(|_| storage("migration.history.verify"))?;
    if rows != 4 {
        return Err(integrity("migration.history"));
    }
    reject_unknown_migration_versions(connection)
}

fn reject_unknown_migration_versions(connection: &Connection) -> Result<(), ContractError> {
    let unknown: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version NOT IN (1, 2)",
            [],
            |row| row.get(0),
        )
        .map_err(|_| storage("migration.unknown.lookup"))?;
    if unknown != 0 {
        return Err(ContractError::new(
            ErrorCode::InvalidSchema,
            "migration.database_newer",
            false,
        ));
    }
    Ok(())
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct MigrationBackup {
    content_hash: Sha256Digest,
    file_name: String,
}

fn create_migration_backup(
    connection: &Connection,
    database_path: &Path,
    source_version: u32,
) -> Result<Option<MigrationBackup>, ContractError> {
    if database_path == Path::new(":memory:") {
        return Ok(None);
    }
    let parent = database_path
        .parent()
        .ok_or_else(|| storage("migration.backup.parent"))?;
    let database_name = database_path
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| storage("migration.backup.file_name"))?;
    let mut staging = None;
    for _ in 0..1_024 {
        let sequence = BACKUP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(
            ".{database_name}.migration-v{source_version}-{}-{sequence}.staging",
            std::process::id()
        ));
        if !candidate.exists() {
            staging = Some(candidate);
            break;
        }
    }
    let staging = staging.ok_or_else(|| storage("migration.backup.staging_exhausted"))?;
    let mut guard = StagingBackup::new(staging);
    connection
        .backup(MAIN_DB, guard.path(), None)
        .map_err(|_| storage("migration.backup.copy"))?;
    File::open(guard.path())
        .and_then(|file| file.sync_all())
        .map_err(|_| storage("migration.backup.sync"))?;
    let content_hash = hash_file(guard.path())?;
    let file_name = format!(
        "{database_name}.migration-v{source_version}-{}.sqlite3.backup",
        &content_hash.to_prefixed_hex()["sha256:".len()..]
    );
    let destination = parent.join(&file_name);
    if destination.exists() {
        if hash_file(&destination)? != content_hash {
            return Err(integrity("migration.backup.existing_hash"));
        }
        guard.remove()?;
    } else {
        fs::rename(guard.path(), &destination).map_err(|_| storage("migration.backup.promote"))?;
        guard.promoted = true;
        sync_directory(parent)?;
    }
    Ok(Some(MigrationBackup {
        content_hash,
        file_name,
    }))
}

fn hash_file(path: &Path) -> Result<Sha256Digest, ContractError> {
    let mut file = File::open(path).map_err(|_| storage("migration.backup.hash.open"))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 64 * 1_024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|_| storage("migration.backup.hash.read"))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(Sha256Digest::from_array(hasher.finalize().into()))
}

#[derive(Debug)]
struct StagingBackup {
    path: PathBuf,
    promoted: bool,
}

impl StagingBackup {
    fn new(path: PathBuf) -> Self {
        Self {
            path,
            promoted: false,
        }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn remove(&mut self) -> Result<(), ContractError> {
        fs::remove_file(&self.path).map_err(|_| storage("migration.backup.staging.remove"))?;
        self.promoted = true;
        Ok(())
    }
}

impl Drop for StagingBackup {
    fn drop(&mut self) {
        if !self.promoted {
            let _ = fs::remove_file(&self.path);
        }
    }
}

#[cfg(unix)]
fn sync_directory(path: &Path) -> Result<(), ContractError> {
    File::open(path)
        .and_then(|directory| directory.sync_all())
        .map_err(|_| storage("migration.backup.directory_sync"))
}

#[cfg(not(unix))]
fn sync_directory(_path: &Path) -> Result<(), ContractError> {
    Ok(())
}

fn verify_database(connection: &Connection) -> Result<(), ContractError> {
    let quick_check: String = connection
        .query_row("PRAGMA quick_check", [], |row| row.get(0))
        .map_err(|_| storage("database.quick_check"))?;
    if quick_check != "ok" {
        return Err(integrity("database.quick_check"));
    }
    let mut statement = connection
        .prepare("PRAGMA foreign_key_check")
        .map_err(|_| storage("database.foreign_key_check.prepare"))?;
    let mut rows = statement
        .query([])
        .map_err(|_| storage("database.foreign_key_check.query"))?;
    if rows
        .next()
        .map_err(|_| storage("database.foreign_key_check.row"))?
        .is_some()
    {
        return Err(integrity("database.foreign_key_check"));
    }
    for (object_type, name) in [
        ("table", "schema_migrations"),
        ("table", "projects"),
        ("table", "command_groups"),
        ("table", "migration_history"),
        ("table", "recovery_events"),
        ("index", "command_groups_project_sequence"),
        ("trigger", "command_groups_no_update"),
        ("trigger", "command_groups_no_delete"),
        ("trigger", "migration_history_no_update"),
        ("trigger", "migration_history_no_delete"),
        ("trigger", "recovery_events_no_update"),
        ("trigger", "recovery_events_no_delete"),
    ] {
        let present: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_schema WHERE type = ?1 AND name = ?2",
                params![object_type, name],
                |row| row.get(0),
            )
            .map_err(|_| storage("database.schema_objects.query"))?;
        if present != 1 {
            return Err(integrity("database.schema_objects"));
        }
    }
    Ok(())
}

fn project_ids(connection: &Connection) -> Result<Vec<ProjectId>, ContractError> {
    let mut statement = connection
        .prepare("SELECT project_id FROM projects ORDER BY project_id")
        .map_err(|_| storage("projects.ids.prepare"))?;
    let rows = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|_| storage("projects.ids.query"))?;
    rows.map(|row| {
        let value = row.map_err(|_| storage("projects.ids.row"))?;
        ProjectId::from_str(&value).map_err(|_| integrity("projects.project_id"))
    })
    .collect()
}

fn replay_project(
    connection: &Connection,
    project_id: ProjectId,
) -> Result<ProjectSnapshot, ContractError> {
    let initial_bytes = connection
        .query_row(
            "SELECT initial_state FROM projects WHERE project_id = ?1",
            [project_id.to_string()],
            |row| row.get::<_, Vec<u8>>(0),
        )
        .optional()
        .map_err(|_| storage("projects.initial_state.query"))?
        .ok_or_else(|| ContractError::new(ErrorCode::NotFound, "project.project_id", false))?;
    let initial = decode_state(&initial_bytes, "projects.initial_state")?;
    validate_project_state(&initial)?;
    if initial.project_id != project_id {
        return Err(integrity("projects.initial_state.project_id"));
    }
    let initial_hash = initial
        .tree_hash()
        .map_err(|_| integrity("projects.initial_state.tree_hash"))?;
    let mut snapshot = ProjectSnapshot {
        revision: 0,
        project_tree_hash: initial_hash,
        state: initial,
    };

    let mut statement = connection
        .prepare(
            "SELECT sequence_no, group_id, fingerprint, forward_group, inverse_commands, result \
             FROM command_groups WHERE project_id = ?1 ORDER BY sequence_no ASC",
        )
        .map_err(|_| storage("command_groups.replay.prepare"))?;
    let rows = statement
        .query_map([project_id.to_string()], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Vec<u8>>(3)?,
                row.get::<_, Vec<u8>>(4)?,
                row.get::<_, Vec<u8>>(5)?,
            ))
        })
        .map_err(|_| storage("command_groups.replay.query"))?;
    for row in rows {
        let (sequence_no, group_id, fingerprint, forward, inverse, result) =
            row.map_err(|_| storage("command_groups.replay.row"))?;
        let group = decode_group(&forward, "command_groups.forward_group")?;
        let expected_sequence = snapshot
            .revision
            .checked_add(1)
            .ok_or_else(|| integrity("command_groups.sequence_no"))?;
        if sequence_no
            != i64::try_from(expected_sequence).map_err(|_| {
                ContractError::new(
                    ErrorCode::NumericOverflow,
                    "command_groups.sequence_no",
                    false,
                )
            })?
            || group_id != group.group_id.to_string()
            || group.project_id != project_id
            || fingerprint
                != group
                    .fingerprint()
                    .map_err(|_| integrity("command_groups.fingerprint"))?
                    .to_string()
        {
            return Err(integrity("command_groups.identity"));
        }
        let applied = apply_group(&snapshot, &group)?;
        let stored_inverse = decode_commands(&inverse, "command_groups.inverse_commands")?;
        let stored_result = decode_result(&result, "command_groups.result")?;
        if stored_inverse != applied.result.inverse_commands || stored_result != applied.result {
            return Err(integrity("command_groups.replay_evidence"));
        }
        snapshot = applied.snapshot;
    }
    Ok(snapshot)
}

fn validate_and_recover_materializations(connection: &mut Connection) -> Result<(), ContractError> {
    verify_database(connection)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| storage("recovery.begin"))?;
    let project_ids = project_ids(&transaction)?;
    for project_id in project_ids {
        let replayed = replay_project(&transaction, project_id)?;
        let row: (i64, String, Vec<u8>) = transaction
            .query_row(
                "SELECT revision, tree_hash, state FROM projects WHERE project_id = ?1",
                [project_id.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .map_err(|_| storage("recovery.materialization.query"))?;
        if row.0 < 0 {
            return Err(integrity("recovery.materialization.revision"));
        }
        let recovered_revision = i64::try_from(replayed.revision)
            .map_err(|_| integrity("recovery.materialization.revision"))?;
        let recovered_hash = replayed.project_tree_hash.to_string();
        let recovered_state = encode_state(&replayed.state)?;
        if row.0 == recovered_revision && row.1 == recovered_hash && row.2 == recovered_state {
            continue;
        }
        let updated = transaction
            .execute(
                "UPDATE projects SET revision = ?1, tree_hash = ?2, state = ?3 \
                 WHERE project_id = ?4",
                params![
                    recovered_revision,
                    recovered_hash,
                    recovered_state,
                    project_id.to_string()
                ],
            )
            .map_err(|_| storage("recovery.materialization.update"))?;
        if updated != 1 {
            return Err(integrity("recovery.materialization.update"));
        }
        transaction
            .execute(
                "INSERT INTO recovery_events \
                 (project_id, prior_revision, recovered_revision, recovered_tree_hash, \
                  reason_code, verification_code) \
                 VALUES (?1, ?2, ?3, ?4, 'materialization-mismatch', 'canonical-replay-ok')",
                params![
                    project_id.to_string(),
                    row.0,
                    recovered_revision,
                    replayed.project_tree_hash.to_string()
                ],
            )
            .map_err(|_| storage("recovery.event.append"))?;
    }
    transaction
        .commit()
        .map_err(|_| storage("recovery.commit"))?;
    verify_database(connection)
}

fn apply_transaction(
    transaction: &Transaction<'_>,
    group: &CommandGroup,
) -> Result<CommandResult, ContractError> {
    let fingerprint = group
        .fingerprint()
        .map_err(|_| ContractError::new(ErrorCode::InvalidCommand, "command.fingerprint", false))?;
    if let Some((stored_fingerprint, result_bytes)) = transaction
        .query_row(
            "SELECT fingerprint, result FROM command_groups WHERE group_id = ?1",
            [group.group_id.to_string()],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, Vec<u8>>(1)?)),
        )
        .optional()
        .map_err(|_| storage("command_group.idempotency.lookup"))?
    {
        if stored_fingerprint != fingerprint.to_string() {
            return Err(ContractError::new(
                ErrorCode::IdempotencyCollision,
                "command.group_id",
                false,
            ));
        }
        let result = decode_result(&result_bytes, "command_groups.result")?;
        if result.group_id != group.group_id || result.project_id != group.project_id {
            return Err(integrity("command_groups.result.identity"));
        }
        return Ok(result);
    }

    let (_, snapshot) = load_project_row(transaction, group.project_id)?;
    let applied = apply_group(&snapshot, group)?;
    let revision = i64::try_from(applied.snapshot.revision)
        .map_err(|_| ContractError::new(ErrorCode::NumericOverflow, "project.revision", false))?;
    let state_bytes = encode_state(&applied.snapshot.state)?;
    let forward_bytes = canonical_json(group).map_err(|_| integrity("command_group.encode"))?;
    let inverse_bytes = canonical_json(&applied.result.inverse_commands)
        .map_err(|_| integrity("command_group.inverse.encode"))?;
    let result_bytes =
        canonical_json(&applied.result).map_err(|_| integrity("command_group.result.encode"))?;

    let updated = transaction
        .execute(
            "UPDATE projects SET revision = ?1, tree_hash = ?2, state = ?3 \
             WHERE project_id = ?4 AND revision = ?5 AND tree_hash = ?6",
            params![
                revision,
                applied.snapshot.project_tree_hash.to_string(),
                state_bytes,
                group.project_id.to_string(),
                i64::try_from(snapshot.revision).map_err(|_| integrity("project.revision"))?,
                snapshot.project_tree_hash.to_string()
            ],
        )
        .map_err(|_| storage("project.materialize.update"))?;
    if updated != 1 {
        return Err(ContractError::new(
            ErrorCode::StaleBase,
            "command.expected_base",
            false,
        ));
    }
    transaction
        .execute(
            "INSERT INTO command_groups \
             (group_id, project_id, sequence_no, fingerprint, forward_group, inverse_commands, result) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                group.group_id.to_string(),
                group.project_id.to_string(),
                revision,
                fingerprint.to_string(),
                forward_bytes,
                inverse_bytes,
                result_bytes
            ],
        )
        .map_err(|_| storage("command_group.append"))?;
    Ok(applied.result)
}

fn load_project_row(
    connection: &Connection,
    project_id: ProjectId,
) -> Result<(Vec<u8>, ProjectSnapshot), ContractError> {
    let row: (i64, String, Vec<u8>, Vec<u8>) = connection
        .query_row(
            "SELECT revision, tree_hash, initial_state, state FROM projects WHERE project_id = ?1",
            [project_id.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()
        .map_err(|_| storage("project.load.query"))?
        .ok_or_else(|| ContractError::new(ErrorCode::NotFound, "project.project_id", false))?;
    let revision = u64::try_from(row.0).map_err(|_| integrity("projects.revision"))?;
    let persisted_hash =
        Sha256Digest::from_str(&row.1).map_err(|_| integrity("projects.tree_hash.encoding"))?;
    let state = decode_state(&row.3, "projects.state")?;
    validate_project_state(&state)?;
    if state.project_id != project_id {
        return Err(integrity("projects.state.project_id"));
    }
    let actual_hash = state
        .tree_hash()
        .map_err(|_| integrity("projects.state.tree_hash"))?;
    if actual_hash != persisted_hash {
        return Err(integrity("projects.tree_hash"));
    }
    Ok((
        row.2,
        ProjectSnapshot {
            revision,
            project_tree_hash: persisted_hash,
            state,
        },
    ))
}

fn encode_state(state: &ProjectState) -> Result<Vec<u8>, ContractError> {
    canonical_json(state).map_err(|_| integrity("project.state.encode"))
}

fn decode_state(bytes: &[u8], path: &'static str) -> Result<ProjectState, ContractError> {
    decode_canonical(bytes).map_err(|_| integrity(path))
}

fn decode_group(bytes: &[u8], path: &'static str) -> Result<CommandGroup, ContractError> {
    decode_canonical(bytes).map_err(|_| integrity(path))
}

fn decode_commands(bytes: &[u8], path: &'static str) -> Result<Vec<ProjectCommand>, ContractError> {
    decode_canonical(bytes).map_err(|_| integrity(path))
}

fn decode_result(bytes: &[u8], path: &'static str) -> Result<CommandResult, ContractError> {
    decode_canonical(bytes).map_err(|_| integrity(path))
}

fn storage(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::Storage, path, true)
}

fn integrity(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::IntegrityFailure, path, false)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;
    use std::io::Cursor;

    use amp_asset_store::FsAssetStore;
    use amp_types::{
        ActorId, Asset, AssetId, AssetOrigin, CanonicalText, CommandGroupId, ImmutableAssetStore,
        MediaKind, SampleRate, Sequence, SequenceId, TraceId,
    };

    use super::*;

    fn id<T: std::str::FromStr<Err = ContractError>>(suffix: u32) -> T {
        format!("00000000-0000-0000-0000-{suffix:012}")
            .parse()
            .expect("fixed id")
    }

    fn state() -> ProjectState {
        ProjectState {
            schema_version: 1,
            project_id: id::<ProjectId>(1),
            name: CanonicalText::new("repository test").expect("text"),
            sample_rate: SampleRate::new(48_000).expect("rate"),
            sequence_order: Vec::new(),
            sequences: BTreeMap::new(),
            assets: BTreeMap::new(),
            prompt_families: BTreeMap::new(),
            recipes: BTreeMap::new(),
            generations: BTreeMap::new(),
            rights_records: BTreeMap::new(),
            provenance_nodes: BTreeMap::new(),
            opaque_extensions: BTreeMap::new(),
        }
    }

    fn sequence(suffix: u32, name: &str) -> Sequence {
        Sequence {
            sequence_id: id::<SequenceId>(suffix),
            name: CanonicalText::new(name).expect("text"),
            track_order: Vec::new(),
            tracks: BTreeMap::new(),
            crossfades: BTreeMap::new(),
        }
    }

    fn group(
        snapshot: &ProjectSnapshot,
        suffix: u32,
        commands: Vec<ProjectCommand>,
    ) -> CommandGroup {
        CommandGroup {
            schema_version: 1,
            group_id: id::<CommandGroupId>(suffix),
            project_id: snapshot.state.project_id,
            actor_id: id::<ActorId>(900),
            trace_id: id::<TraceId>(suffix + 100),
            expected_revision: snapshot.revision,
            expected_tree_hash: snapshot.project_tree_hash,
            kind: CommandGroupKind::User,
            commands,
        }
    }

    fn database_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "amp-project-store-{name}-{}-{}.sqlite3",
            std::process::id(),
            id::<CommandGroupId>(999)
        ))
    }

    fn cleanup_database(path: &Path) {
        for candidate in [
            path.to_path_buf(),
            path.with_extension("sqlite3-wal"),
            path.with_extension("sqlite3-shm"),
        ] {
            if let Err(error) = fs::remove_file(candidate) {
                assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
            }
        }
    }

    fn isolated_root(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "amp-project-recovery-{name}-{}-{}",
            std::process::id(),
            id::<CommandGroupId>(998)
        ))
    }

    fn reset_root(root: &Path) {
        if let Err(error) = fs::remove_dir_all(root) {
            assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
        }
        fs::create_dir_all(root).expect("create isolated test root");
    }

    fn create_v1_database(path: &Path, project: Option<&ProjectState>) {
        let connection = Connection::open(path).expect("open v1 fixture");
        connection
            .execute_batch(
                "PRAGMA foreign_keys = ON; PRAGMA synchronous = FULL; \
                 CREATE TABLE schema_migrations (\
                     version INTEGER PRIMARY KEY NOT NULL, checksum TEXT NOT NULL\
                 ) STRICT;",
            )
            .expect("v1 migration table");
        connection.execute_batch(MIGRATION_1).expect("v1 schema");
        connection
            .execute(
                "INSERT INTO schema_migrations(version, checksum) VALUES (1, ?1)",
                [MIGRATION_1_CHECKSUM],
            )
            .expect("v1 migration row");
        connection
            .pragma_update(None, "user_version", 1_i64)
            .expect("v1 user version");
        if let Some(project) = project {
            let bytes = encode_state(project).expect("state bytes");
            let hash = project.tree_hash().expect("state hash");
            connection
                .execute(
                    "INSERT INTO projects \
                     (project_id, revision, tree_hash, initial_state, state) \
                     VALUES (?1, 0, ?2, ?3, ?3)",
                    params![project.project_id.to_string(), hash.to_string(), bytes],
                )
                .expect("v1 project");
        }
    }

    fn package_fixture(
        root: &Path,
    ) -> (
        SqliteProjectRepository,
        FsAssetStore,
        ProjectSnapshot,
        Vec<u8>,
        PortableProjectManifest,
    ) {
        reset_root(root);
        let repository =
            SqliteProjectRepository::open(root.join("source.sqlite3")).expect("source repository");
        let asset_store = FsAssetStore::new(root.join("source-assets")).expect("source assets");
        let initial = state();
        repository.create(&initial).expect("create source project");
        let mut source = Cursor::new(b"self-authored portable fixture".to_vec());
        let stored = asset_store.put(&mut source).expect("store source asset");
        let base = repository.load(initial.project_id).expect("base");
        let registered = repository
            .apply(&group(
                &base,
                60,
                vec![ProjectCommand::RegisterAsset {
                    asset: Asset {
                        asset_id: id::<AssetId>(61),
                        content_hash: stored.content_hash,
                        byte_length: stored.byte_length,
                        media_kind: MediaKind::Wav,
                        audio_properties: None,
                        source_metadata_hash: None,
                        origin: AssetOrigin::Original,
                    },
                }],
            ))
            .expect("register asset");
        let registered_snapshot = repository
            .load(registered.project_id)
            .expect("registered snapshot");
        repository
            .apply(&group(
                &registered_snapshot,
                62,
                vec![ProjectCommand::AddSequence {
                    sequence: sequence(63, "portable sequence"),
                    index: 0,
                }],
            ))
            .expect("add sequence");
        let expected = repository.load(initial.project_id).expect("expected");
        let mut bytes = Vec::new();
        let manifest = write_collected_package(
            &repository,
            initial.project_id,
            &asset_store,
            &mut bytes,
            PortablePackageLimits::default(),
        )
        .expect("write package");
        (repository, asset_store, expected, bytes, manifest)
    }

    #[test]
    fn invalid_group_has_no_effect_or_log_and_retry_is_trace_independent() {
        let path = database_path("atomic-idempotent");
        cleanup_database(&path);
        let repository = SqliteProjectRepository::open(&path).expect("open");
        let initial = state();
        repository.create(&initial).expect("create");
        let base = repository.load(initial.project_id).expect("base");
        let invalid = group(
            &base,
            10,
            vec![
                ProjectCommand::AddSequence {
                    sequence: sequence(11, "would be rolled back"),
                    index: 0,
                },
                ProjectCommand::RemoveSequence {
                    sequence_id: id::<SequenceId>(12),
                },
            ],
        );
        assert!(repository.apply(&invalid).is_err());
        assert_eq!(
            repository.load(initial.project_id).expect("unchanged"),
            base
        );
        assert_eq!(
            repository.group_count(initial.project_id).expect("count"),
            0
        );

        let add = group(
            &base,
            20,
            vec![ProjectCommand::AddSequence {
                sequence: sequence(21, "kept"),
                index: 0,
            }],
        );
        let first = repository.apply(&add).expect("apply");
        let mut retry = add.clone();
        retry.trace_id = id::<TraceId>(999);
        assert_eq!(repository.apply(&retry).expect("retry"), first);
        assert_eq!(
            repository.group_count(initial.project_id).expect("count"),
            1
        );

        let mut collision = retry;
        collision.commands = vec![ProjectCommand::AddSequence {
            sequence: sequence(22, "collision"),
            index: 0,
        }];
        let error = repository.apply(&collision).expect_err("collision");
        assert_eq!(error.code, ErrorCode::IdempotencyCollision);
        drop(repository);
        cleanup_database(&path);
    }

    #[test]
    fn undo_redo_replay_and_reopen_preserve_semantic_hashes() {
        let path = database_path("history-replay");
        cleanup_database(&path);
        let initial = state();
        let initial_hash = initial.tree_hash().expect("initial hash");
        let repository = SqliteProjectRepository::open(&path).expect("open");
        repository.create(&initial).expect("create");
        let base = repository.load(initial.project_id).expect("base");
        let add = group(
            &base,
            30,
            vec![ProjectCommand::AddSequence {
                sequence: sequence(31, "history"),
                index: 0,
            }],
        );
        let added = repository.apply(&add).expect("add");
        let undo = repository
            .undo(&HistoryCommandRequest {
                group_id: id::<CommandGroupId>(32),
                original_group_id: add.group_id,
                project_id: initial.project_id,
                actor_id: id::<ActorId>(900),
                trace_id: id::<TraceId>(901),
                expected_revision: added.revision,
                expected_tree_hash: added.project_tree_hash,
            })
            .expect("undo");
        assert_eq!(undo.project_tree_hash, initial_hash);
        let redo = repository
            .redo(&HistoryCommandRequest {
                group_id: id::<CommandGroupId>(33),
                original_group_id: add.group_id,
                project_id: initial.project_id,
                actor_id: id::<ActorId>(900),
                trace_id: id::<TraceId>(902),
                expected_revision: undo.revision,
                expected_tree_hash: undo.project_tree_hash,
            })
            .expect("redo");
        assert_eq!(redo.project_tree_hash, added.project_tree_hash);
        let replayed = repository.replay(initial.project_id).expect("replay");
        assert_eq!(replayed, repository.load(initial.project_id).expect("load"));
        assert_eq!(
            repository.group_count(initial.project_id).expect("count"),
            3
        );
        drop(repository);

        let reopened = SqliteProjectRepository::open(&path).expect("reopen");
        assert_eq!(
            reopened.load(initial.project_id).expect("reloaded"),
            replayed
        );
        assert_eq!(
            reopened
                .replay(initial.project_id)
                .expect("replay reopened"),
            replayed
        );
        drop(reopened);
        cleanup_database(&path);
    }

    #[test]
    fn v1_database_migrates_with_verified_backup_and_append_only_ledger() {
        let root = isolated_root("migration-success");
        reset_root(&root);
        let path = root.join("project.sqlite3");
        let initial = state();
        create_v1_database(&path, Some(&initial));

        let repository = SqliteProjectRepository::open(&path).expect("migrate v1");
        repository.verify_all().expect("verify migrated repository");
        assert_eq!(
            repository.load(initial.project_id).expect("load").state,
            initial
        );
        let connection = repository.connection.lock().expect("connection");
        let user_version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .expect("user version");
        assert_eq!(user_version, CURRENT_DATABASE_SCHEMA_VERSION);
        let (backup_hash, backup_file): (String, String) = connection
            .query_row(
                "SELECT backup_hash, backup_file FROM migration_history \
                 WHERE target_version = 2 AND state = 'completed'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("migration backup evidence");
        assert_eq!(
            hash_file(&root.join(&backup_file))
                .expect("hash backup")
                .to_string(),
            backup_hash
        );
        let ledger_events: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM migration_history \
                 WHERE state IN ('started', 'completed')",
                [],
                |row| row.get(0),
            )
            .expect("migration event count");
        assert_eq!(ledger_events, 4);
        assert!(
            connection
                .execute(
                    "UPDATE migration_history SET state = 'completed' WHERE target_version = 2",
                    [],
                )
                .is_err()
        );
        drop(connection);
        drop(repository);
        fs::remove_dir_all(root).expect("remove isolated root");
    }

    #[test]
    fn migration_fault_rolls_back_v2_and_retry_reuses_verified_backup() {
        let root = isolated_root("migration-fault");
        reset_root(&root);
        let path = root.join("project.sqlite3");
        create_v1_database(&path, Some(&state()));
        let failure = SqliteProjectRepository::open_internal(&path, MigrationFault::BeforeCommit)
            .expect_err("injected migration must fail");
        assert_eq!(failure.path, "migration.injected.before_commit");

        let connection = Connection::open(&path).expect("inspect rolled back v1");
        let version_2: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM schema_migrations WHERE version = 2",
                [],
                |row| row.get(0),
            )
            .expect("version count");
        assert_eq!(version_2, 0);
        let user_version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .expect("user version");
        assert_eq!(user_version, 1);
        drop(connection);

        let repository = SqliteProjectRepository::open(&path).expect("retry migration");
        repository.verify_all().expect("verify retried migration");
        drop(repository);
        let backup_count = fs::read_dir(&root)
            .expect("backup directory")
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .ends_with(".sqlite3.backup")
            })
            .count();
        assert_eq!(backup_count, 1);
        fs::remove_dir_all(root).expect("remove isolated root");
    }

    #[test]
    fn unknown_newer_database_version_is_rejected_without_migration() {
        let root = isolated_root("newer-database");
        reset_root(&root);
        let path = root.join("project.sqlite3");
        create_v1_database(&path, None);
        let connection = Connection::open(&path).expect("open newer fixture");
        connection
            .pragma_update(None, "user_version", 99_i64)
            .expect("set newer version");
        drop(connection);
        let bytes_before = fs::read(&path).expect("newer fixture bytes");
        let error = SqliteProjectRepository::open(&path).expect_err("newer schema must fail");
        assert_eq!(error.code, ErrorCode::InvalidSchema);
        assert_eq!(error.path, "migration.database_newer");
        assert_eq!(
            fs::read(&path).expect("rejected fixture bytes"),
            bytes_before
        );
        assert_eq!(
            fs::read_dir(&root)
                .expect("root")
                .filter_map(Result::ok)
                .filter(|entry| entry
                    .file_name()
                    .to_string_lossy()
                    .ends_with(".sqlite3.backup"))
                .count(),
            0
        );
        fs::remove_dir_all(root).expect("remove isolated root");
    }

    #[test]
    fn unknown_migration_ledger_version_is_rejected_before_backup_or_upgrade() {
        let root = isolated_root("newer-ledger");
        reset_root(&root);
        let path = root.join("project.sqlite3");
        create_v1_database(&path, None);
        let connection = Connection::open(&path).expect("open newer ledger fixture");
        connection
            .execute(
                "INSERT INTO schema_migrations(version, checksum) VALUES (3, 'future')",
                [],
            )
            .expect("insert future ledger row");
        drop(connection);
        let bytes_before = fs::read(&path).expect("newer ledger bytes");

        let error = SqliteProjectRepository::open(&path).expect_err("newer ledger must fail");
        assert_eq!(error.code, ErrorCode::InvalidSchema);
        assert_eq!(error.path, "migration.database_newer");
        assert_eq!(
            fs::read(&path).expect("rejected ledger bytes"),
            bytes_before
        );
        let connection = Connection::open(&path).expect("inspect untouched fixture");
        let version_2: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM schema_migrations WHERE version = 2",
                [],
                |row| row.get(0),
            )
            .expect("version count");
        assert_eq!(version_2, 0);
        drop(connection);
        assert_eq!(
            fs::read_dir(&root)
                .expect("root")
                .filter_map(Result::ok)
                .filter(|entry| entry
                    .file_name()
                    .to_string_lossy()
                    .ends_with(".sqlite3.backup"))
                .count(),
            0
        );
        fs::remove_dir_all(root).expect("remove isolated root");
    }

    #[test]
    fn missing_append_only_guard_blocks_startup() {
        let root = isolated_root("missing-schema-guard");
        reset_root(&root);
        let path = root.join("project.sqlite3");
        drop(SqliteProjectRepository::open(&path).expect("create current database"));
        let connection = Connection::open(&path).expect("open schema fixture");
        connection
            .execute_batch("DROP TRIGGER command_groups_no_delete;")
            .expect("drop append-only guard");
        drop(connection);

        let error = SqliteProjectRepository::open(&path).expect_err("missing guard must fail");
        assert_eq!(error.code, ErrorCode::IntegrityFailure);
        assert_eq!(error.path, "database.schema_objects");
        fs::remove_dir_all(root).expect("remove isolated root");
    }

    #[test]
    fn startup_replays_and_repairs_only_the_materialized_head() {
        let root = isolated_root("materialization-recovery");
        reset_root(&root);
        let path = root.join("project.sqlite3");
        let initial = state();
        let repository = SqliteProjectRepository::open(&path).expect("open");
        repository.create(&initial).expect("create");
        let base = repository.load(initial.project_id).expect("base");
        repository
            .apply(&group(
                &base,
                70,
                vec![ProjectCommand::AddSequence {
                    sequence: sequence(71, "recover me"),
                    index: 0,
                }],
            ))
            .expect("apply");
        let expected = repository
            .replay(initial.project_id)
            .expect("expected replay");
        drop(repository);

        let connection = Connection::open(&path).expect("corrupt materialization");
        connection
            .execute(
                "UPDATE projects SET revision = 0, tree_hash = 'invalid', state = x'00' \
                 WHERE project_id = ?1",
                [initial.project_id.to_string()],
            )
            .expect("inject torn materialization");
        drop(connection);

        let recovered = SqliteProjectRepository::open(&path).expect("recover on startup");
        assert_eq!(
            recovered.load(initial.project_id).expect("load recovered"),
            expected
        );
        assert_eq!(
            recovered.recovery_count(initial.project_id).expect("count"),
            1
        );
        recovered.verify_all().expect("verify recovery");
        drop(recovered);
        fs::remove_dir_all(root).expect("remove isolated root");
    }

    #[test]
    fn corrupt_append_only_log_blocks_open_without_materialization_repair() {
        let root = isolated_root("corrupt-log");
        reset_root(&root);
        let path = root.join("project.sqlite3");
        let initial = state();
        let repository = SqliteProjectRepository::open(&path).expect("open");
        repository.create(&initial).expect("create");
        drop(repository);
        let connection = Connection::open(&path).expect("inject corrupt log");
        connection
            .execute(
                "INSERT INTO command_groups \
                 (group_id, project_id, sequence_no, fingerprint, forward_group, \
                  inverse_commands, result) \
                 VALUES (?1, ?2, 1, 'invalid', x'00', x'00', x'00')",
                params![
                    id::<CommandGroupId>(80).to_string(),
                    initial.project_id.to_string()
                ],
            )
            .expect("append corrupt row");
        drop(connection);
        let error = SqliteProjectRepository::open(&path).expect_err("corrupt log must block");
        assert_eq!(error.code, ErrorCode::IntegrityFailure);
        let connection = Connection::open(&path).expect("inspect no recovery");
        let recovery_count: i64 = connection
            .query_row("SELECT COUNT(*) FROM recovery_events", [], |row| row.get(0))
            .expect("recovery count");
        assert_eq!(recovery_count, 0);
        drop(connection);
        fs::remove_dir_all(root).expect("remove isolated root");
    }

    #[test]
    fn collected_package_round_trips_history_assets_and_exact_bytes() {
        let root = isolated_root("package-roundtrip");
        let (source, source_assets, expected, bytes, manifest) = package_fixture(&root);
        assert_eq!(manifest.revision, 2);
        assert_eq!(manifest.command_count, 2);
        assert_eq!(manifest.assets.len(), 1);

        let destination = SqliteProjectRepository::open(root.join("destination.sqlite3"))
            .expect("destination repository");
        let destination_assets =
            FsAssetStore::new(root.join("destination-assets")).expect("destination assets");
        let imported = import_collected_package(
            &destination,
            &destination_assets,
            &mut Cursor::new(bytes.clone()),
            PortablePackageLimits::default(),
        )
        .expect("import package");
        assert_eq!(imported, expected);
        assert_eq!(
            destination.replay(manifest.project_id).expect("replay"),
            expected
        );
        assert_eq!(
            destination_assets
                .verify(manifest.assets[0].content_hash)
                .expect("verify imported asset"),
            manifest.assets[0].byte_length
        );
        let mut reexported = Vec::new();
        let reexported_manifest = write_collected_package(
            &destination,
            manifest.project_id,
            &destination_assets,
            &mut reexported,
            PortablePackageLimits::default(),
        )
        .expect("re-export");
        assert_eq!(reexported_manifest, manifest);
        assert_eq!(reexported, bytes);
        drop(source);
        drop(source_assets);
        drop(destination);
        drop(destination_assets);
        fs::remove_dir_all(root).expect("remove isolated root");
    }

    #[test]
    fn package_failures_never_commit_a_partial_project() {
        let root = isolated_root("package-failures");
        let (source, source_assets, _expected, bytes, manifest) = package_fixture(&root);
        let mut cases = Vec::new();
        let mut newer = bytes.clone();
        newer[8..12].copy_from_slice(&2_u32.to_le_bytes());
        cases.push(("newer", newer, ErrorCode::InvalidSchema));
        let mut oversized = bytes.clone();
        oversized[12..20].copy_from_slice(&u64::MAX.to_le_bytes());
        cases.push(("oversized", oversized, ErrorCode::NumericOverflow));
        let mut tampered = bytes.clone();
        *tampered.last_mut().expect("asset payload") ^= 0xff;
        cases.push(("tampered", tampered, ErrorCode::IntegrityFailure));
        let mut trailing = bytes.clone();
        trailing.push(0xff);
        cases.push(("trailing", trailing, ErrorCode::InvalidSchema));
        cases.push((
            "truncated",
            bytes[..bytes.len() / 2].to_vec(),
            ErrorCode::Io,
        ));

        for (name, candidate, expected_code) in cases {
            let case_root = root.join(name);
            fs::create_dir_all(&case_root).expect("case root");
            let repository = SqliteProjectRepository::open(case_root.join("project.sqlite3"))
                .expect("case repository");
            let assets = FsAssetStore::new(case_root.join("assets")).expect("case assets");
            let error = import_collected_package(
                &repository,
                &assets,
                &mut Cursor::new(candidate),
                PortablePackageLimits::default(),
            )
            .expect_err("invalid package must fail");
            assert_eq!(error.code, expected_code, "case {name}");
            let load = repository
                .load(manifest.project_id)
                .expect_err("partial project must not exist");
            assert_eq!(load.code, ErrorCode::NotFound, "case {name}");
        }
        drop(source);
        drop(source_assets);
        fs::remove_dir_all(root).expect("remove isolated root");
    }
}
