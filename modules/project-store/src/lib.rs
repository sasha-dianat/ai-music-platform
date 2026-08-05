//! Transactional `SQLite` project materialization and append-only command history.

use std::{path::Path, str::FromStr, sync::Mutex, time::Duration};

use amp_domain::{apply_group, validate_project_state};
use amp_types::{
    CommandGroup, CommandGroupKind, CommandResult, ContractError, ErrorCode, HistoryCommandRequest,
    ProjectCommand, ProjectId, ProjectRepository, ProjectSnapshot, ProjectState, Sha256Digest,
    canonical_json, decode_canonical,
};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

const MIGRATION_1_CHECKSUM: &str = "amp-project-store-schema-v1-append-only-2026-08-05";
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

/// A thread-safe local repository backed by one `SQLite` connection.
#[derive(Debug)]
pub struct SqliteProjectRepository {
    connection: Mutex<Connection>,
}

impl SqliteProjectRepository {
    /// Opens a database, enables foreign keys and WAL durability, and applies migration 1.
    ///
    /// # Errors
    ///
    /// Returns a storage or integrity error when `SQLite` cannot be configured or migrated.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, ContractError> {
        let mut connection = Connection::open(path).map_err(|_| storage("database.open"))?;
        connection
            .busy_timeout(Duration::from_secs(5))
            .map_err(|_| storage("database.busy_timeout"))?;
        connection
            .execute_batch("PRAGMA foreign_keys = ON; PRAGMA synchronous = FULL;")
            .map_err(|_| storage("database.pragmas"))?;
        let _: String = connection
            .query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))
            .map_err(|_| storage("database.journal_mode"))?;
        migrate(&mut connection)?;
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
        let (initial_bytes, current) = load_project_row(&connection, project_id)?;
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
                "SELECT forward_group FROM command_groups \
                 WHERE project_id = ?1 ORDER BY sequence_no ASC",
            )
            .map_err(|_| storage("command_groups.replay.prepare"))?;
        let rows = statement
            .query_map([project_id.to_string()], |row| row.get::<_, Vec<u8>>(0))
            .map_err(|_| storage("command_groups.replay.query"))?;
        for row in rows {
            let bytes = row.map_err(|_| storage("command_groups.replay.row"))?;
            let group = decode_group(&bytes, "command_groups.forward_group")?;
            snapshot = apply_group(&snapshot, &group)?.snapshot;
        }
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

    /// Returns the linked `SQLite` runtime version for dependency audit evidence.
    pub fn sqlite_version() -> &'static str {
        rusqlite::version()
    }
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

fn migrate(connection: &mut Connection) -> Result<(), ContractError> {
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (\
                 version INTEGER PRIMARY KEY NOT NULL, \
                 checksum TEXT NOT NULL\
             ) STRICT;",
        )
        .map_err(|_| storage("migration.table"))?;
    let checksum = connection
        .query_row(
            "SELECT checksum FROM schema_migrations WHERE version = 1",
            [],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|_| storage("migration.lookup"))?;
    match checksum {
        Some(checksum) if checksum == MIGRATION_1_CHECKSUM => Ok(()),
        Some(_) => Err(integrity("migration.1.checksum")),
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
                .map_err(|_| storage("migration.commit"))
        }
    }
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

    use amp_types::{
        ActorId, CanonicalText, CommandGroupId, SampleRate, Sequence, SequenceId, TraceId,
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
}
