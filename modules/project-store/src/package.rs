//! Dependency-free portable collected-project package v1.

use std::{
    collections::BTreeMap,
    io::{Read, Write},
};

use amp_domain::{apply_group, validate_project_state};
use amp_types::{
    Asset, CANONICAL_SERIALIZER_VERSION, CanonicalText, CanonicalValue, CommandGroup,
    ContractError, ErrorCode, ImmutableAssetStore, MediaKind, ProjectCommand, ProjectId,
    ProjectSnapshot, ProjectState, SEMANTIC_SCHEMA_VERSION, Sha256Digest, canonical_json,
    decode_canonical,
};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    SqliteProjectRepository, decode_group, decode_state, import_replayed_project, integrity,
    load_project_row, replay_project, storage,
};

const PACKAGE_MAGIC: &[u8; 8] = b"AMPPKG01";
const PACKAGE_FORMAT_VERSION: u32 = 1;
const INITIAL_STATE_DOMAIN: &[u8] = b"amp-package-initial-state\0v1\0";
const COMMAND_LOG_DOMAIN: &[u8] = b"amp-package-command-log\0v1\0";

/// Hard read/write bounds for one portable package operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PortablePackageLimits {
    pub maximum_manifest_bytes: u64,
    pub maximum_initial_state_bytes: u64,
    pub maximum_command_count: u64,
    pub maximum_total_command_bytes: u64,
    pub maximum_asset_count: u64,
    pub maximum_asset_bytes: u64,
    pub maximum_total_asset_bytes: u64,
}

impl Default for PortablePackageLimits {
    fn default() -> Self {
        Self {
            maximum_manifest_bytes: 4 * 1_024 * 1_024,
            maximum_initial_state_bytes: 64 * 1_024 * 1_024,
            maximum_command_count: 100_000,
            maximum_total_command_bytes: 256 * 1_024 * 1_024,
            maximum_asset_count: 100_000,
            maximum_asset_bytes: 16 * 1_024 * 1_024 * 1_024,
            maximum_total_asset_bytes: 64 * 1_024 * 1_024 * 1_024,
        }
    }
}

impl PortablePackageLimits {
    fn validate(self) -> Result<(), ContractError> {
        if self.maximum_manifest_bytes == 0
            || self.maximum_initial_state_bytes == 0
            || self.maximum_command_count == 0
            || self.maximum_total_command_bytes == 0
            || self.maximum_asset_count == 0
            || self.maximum_asset_bytes == 0
            || self.maximum_total_asset_bytes < self.maximum_asset_bytes
        {
            return Err(package_error(
                ErrorCode::InvalidSchema,
                "package.limits",
                false,
            ));
        }
        Ok(())
    }
}

/// One deduplicated immutable object required by a collected package and its undo horizon.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct PackageAsset {
    pub content_hash: Sha256Digest,
    pub byte_length: u64,
    pub media_kind: MediaKind,
}

/// Canonical manifest preceding every package payload.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PortableProjectManifest {
    pub format_version: u32,
    pub semantic_schema_version: u32,
    pub canonical_serializer_version: u32,
    pub project_id: ProjectId,
    pub revision: u64,
    pub project_tree_hash: Sha256Digest,
    pub initial_state_hash: Sha256Digest,
    pub command_count: u64,
    pub command_log_hash: Sha256Digest,
    pub collected: bool,
    pub assets: Vec<PackageAsset>,
    pub opaque_extensions: BTreeMap<CanonicalText, CanonicalValue>,
}

impl PortableProjectManifest {
    fn validate(&self, limits: PortablePackageLimits) -> Result<(), ContractError> {
        if self.format_version != PACKAGE_FORMAT_VERSION
            || self.semantic_schema_version != SEMANTIC_SCHEMA_VERSION
            || self.canonical_serializer_version != CANONICAL_SERIALIZER_VERSION
            || !self.collected
            || self.command_count > limits.maximum_command_count
            || u64::try_from(self.assets.len())
                .map_err(|_| package_error(ErrorCode::NumericOverflow, "package.assets", false))?
                > limits.maximum_asset_count
            || self
                .assets
                .windows(2)
                .any(|pair| pair[0].content_hash >= pair[1].content_hash)
            || self
                .assets
                .iter()
                .any(|asset| asset.byte_length > limits.maximum_asset_bytes)
        {
            return Err(package_error(
                ErrorCode::InvalidSchema,
                "package.manifest",
                false,
            ));
        }
        let total = self.assets.iter().try_fold(0_u64, |total, asset| {
            total.checked_add(asset.byte_length).ok_or_else(|| {
                package_error(ErrorCode::NumericOverflow, "package.asset_bytes", false)
            })
        })?;
        if total > limits.maximum_total_asset_bytes {
            return Err(package_error(
                ErrorCode::NumericOverflow,
                "package.asset_bytes",
                false,
            ));
        }
        Ok(())
    }
}

/// Writes one fully collected project/history/asset stream in deterministic package order.
///
/// Callers must stage and atomically publish the output; an I/O failure can leave this output stream
/// partial but cannot mutate the repository or immutable asset store.
///
/// # Errors
///
/// Returns a typed error for replay/materialization mismatch, package bounds, missing/corrupt assets,
/// canonical encoding, or output I/O.
pub fn write_collected_package(
    repository: &SqliteProjectRepository,
    project_id: ProjectId,
    assets: &dyn ImmutableAssetStore,
    output: &mut dyn Write,
    limits: PortablePackageLimits,
) -> Result<PortableProjectManifest, ContractError> {
    limits.validate()?;
    let (initial_bytes, groups, current) = package_source(repository, project_id)?;
    let command_bytes = groups
        .iter()
        .map(canonical_json)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| integrity("package.command.encode"))?;
    validate_payload_bounds(&initial_bytes, &command_bytes, limits)?;
    let package_assets = collect_package_assets(&initial_bytes, &groups, &current.state)?;
    if u64::try_from(package_assets.len())
        .map_err(|_| package_error(ErrorCode::NumericOverflow, "package.assets", false))?
        > limits.maximum_asset_count
    {
        return Err(package_error(
            ErrorCode::NumericOverflow,
            "package.assets",
            false,
        ));
    }
    let total_asset_bytes = package_assets.iter().try_fold(0_u64, |total, asset| {
        if asset.byte_length > limits.maximum_asset_bytes {
            return Err(package_error(
                ErrorCode::NumericOverflow,
                "package.asset_bytes",
                false,
            ));
        }
        total
            .checked_add(asset.byte_length)
            .ok_or_else(|| package_error(ErrorCode::NumericOverflow, "package.asset_bytes", false))
    })?;
    if total_asset_bytes > limits.maximum_total_asset_bytes {
        return Err(package_error(
            ErrorCode::NumericOverflow,
            "package.asset_bytes",
            false,
        ));
    }
    for asset in &package_assets {
        let actual = assets.verify(asset.content_hash)?;
        if actual != asset.byte_length {
            return Err(integrity("package.asset.length"));
        }
    }

    let manifest = PortableProjectManifest {
        format_version: PACKAGE_FORMAT_VERSION,
        semantic_schema_version: SEMANTIC_SCHEMA_VERSION,
        canonical_serializer_version: CANONICAL_SERIALIZER_VERSION,
        project_id,
        revision: current.revision,
        project_tree_hash: current.project_tree_hash,
        initial_state_hash: hash_parts(INITIAL_STATE_DOMAIN, [&initial_bytes[..]]),
        command_count: u64::try_from(command_bytes.len())
            .map_err(|_| package_error(ErrorCode::NumericOverflow, "package.commands", false))?,
        command_log_hash: command_log_hash(&command_bytes),
        collected: true,
        assets: package_assets,
        opaque_extensions: BTreeMap::new(),
    };
    manifest.validate(limits)?;
    let manifest_bytes =
        canonical_json(&manifest).map_err(|_| integrity("package.manifest.encode"))?;
    if u64::try_from(manifest_bytes.len())
        .map_err(|_| package_error(ErrorCode::NumericOverflow, "package.manifest", false))?
        > limits.maximum_manifest_bytes
    {
        return Err(package_error(
            ErrorCode::NumericOverflow,
            "package.manifest",
            false,
        ));
    }

    write_all(output, PACKAGE_MAGIC, "package.magic.write")?;
    write_u32(output, PACKAGE_FORMAT_VERSION, "package.version.write")?;
    write_sized(output, &manifest_bytes, "package.manifest.write")?;
    write_sized(output, &initial_bytes, "package.initial_state.write")?;
    for bytes in &command_bytes {
        write_sized(output, bytes, "package.command.write")?;
    }
    for asset in &manifest.assets {
        write_all(
            output,
            asset.content_hash.as_bytes(),
            "package.asset.hash.write",
        )?;
        write_u64(output, asset.byte_length, "package.asset.length.write")?;
        let mut source = assets.open(asset.content_hash)?;
        copy_exact_asset(&mut source, output, asset.byte_length)?;
    }
    Ok(manifest)
}

/// Strictly reads, verifies, imports, and replays one collected package.
///
/// Asset objects are promoted before the single database transaction. A later failure may leave
/// safe unreferenced immutable objects, but never a committed dangling reference or partial project.
///
/// # Errors
///
/// Returns a typed error before canonical mutation for unknown versions, noncanonical/unknown
/// fields, bounds, truncation/trailing bytes, identity/hash/replay mismatch, corrupt assets, or an
/// existing project ID.
pub fn import_collected_package(
    repository: &SqliteProjectRepository,
    assets: &dyn ImmutableAssetStore,
    input: &mut dyn Read,
    limits: PortablePackageLimits,
) -> Result<ProjectSnapshot, ContractError> {
    limits.validate()?;
    let manifest = read_manifest(input, limits)?;
    if repository_contains(repository, manifest.project_id)? {
        return Err(package_error(
            ErrorCode::DuplicateId,
            "package.project_id",
            false,
        ));
    }
    let (initial, groups, snapshot) = read_replayed_project(input, &manifest, limits)?;
    import_assets(input, assets, &manifest.assets)?;
    reject_trailing_bytes(input)?;
    import_replayed_project(repository, &initial, &groups, &snapshot)
}

fn read_manifest(
    input: &mut dyn Read,
    limits: PortablePackageLimits,
) -> Result<PortableProjectManifest, ContractError> {
    let mut magic = [0_u8; 8];
    read_exact(input, &mut magic, "package.magic.read")?;
    if &magic != PACKAGE_MAGIC {
        return Err(package_error(
            ErrorCode::InvalidSchema,
            "package.magic",
            false,
        ));
    }
    let format_version = read_u32(input, "package.version.read")?;
    if format_version != PACKAGE_FORMAT_VERSION {
        return Err(package_error(
            ErrorCode::InvalidSchema,
            "package.format_version",
            false,
        ));
    }
    let manifest_bytes = read_sized(
        input,
        limits.maximum_manifest_bytes,
        "package.manifest.read",
    )?;
    let manifest: PortableProjectManifest = decode_canonical(&manifest_bytes)
        .map_err(|_| package_error(ErrorCode::InvalidSchema, "package.manifest.decode", false))?;
    manifest.validate(limits)?;
    if manifest.format_version != format_version {
        return Err(integrity("package.format_version"));
    }
    Ok(manifest)
}

fn read_replayed_project(
    input: &mut dyn Read,
    manifest: &PortableProjectManifest,
    limits: PortablePackageLimits,
) -> Result<(ProjectState, Vec<CommandGroup>, ProjectSnapshot), ContractError> {
    let initial_bytes = read_sized(
        input,
        limits.maximum_initial_state_bytes,
        "package.initial_state.read",
    )?;
    if hash_parts(INITIAL_STATE_DOMAIN, [&initial_bytes[..]]) != manifest.initial_state_hash {
        return Err(integrity("package.initial_state.hash"));
    }
    let initial: ProjectState = decode_state(&initial_bytes, "package.initial_state")?;
    validate_project_state(&initial)?;
    if initial.project_id != manifest.project_id {
        return Err(integrity("package.initial_state.project_id"));
    }
    let mut snapshot = ProjectSnapshot {
        revision: 0,
        project_tree_hash: initial
            .tree_hash()
            .map_err(|_| integrity("package.initial_state.tree_hash"))?,
        state: initial.clone(),
    };
    let command_capacity = usize::try_from(manifest.command_count)
        .map_err(|_| package_error(ErrorCode::NumericOverflow, "package.commands", false))?;
    let mut groups = Vec::with_capacity(command_capacity);
    let mut command_bytes = Vec::with_capacity(command_capacity);
    let mut total_command_bytes = 0_u64;
    for _ in 0..manifest.command_count {
        let remaining = limits
            .maximum_total_command_bytes
            .checked_sub(total_command_bytes)
            .ok_or_else(|| {
                package_error(ErrorCode::NumericOverflow, "package.command_bytes", false)
            })?;
        let bytes = read_sized(input, remaining, "package.command.read")?;
        total_command_bytes = total_command_bytes
            .checked_add(u64::try_from(bytes.len()).map_err(|_| {
                package_error(ErrorCode::NumericOverflow, "package.command_bytes", false)
            })?)
            .ok_or_else(|| {
                package_error(ErrorCode::NumericOverflow, "package.command_bytes", false)
            })?;
        let group = decode_group(&bytes, "package.command")?;
        let applied = apply_group(&snapshot, &group)?;
        snapshot = applied.snapshot;
        groups.push(group);
        command_bytes.push(bytes);
    }
    if command_log_hash(&command_bytes) != manifest.command_log_hash
        || snapshot.revision != manifest.revision
        || snapshot.project_tree_hash != manifest.project_tree_hash
        || snapshot.state.project_id != manifest.project_id
    {
        return Err(integrity("package.replay"));
    }
    let declared_assets = collect_package_assets(&initial_bytes, &groups, &snapshot.state)?;
    if declared_assets != manifest.assets {
        return Err(integrity("package.assets.manifest"));
    }
    Ok((initial, groups, snapshot))
}

fn import_assets(
    input: &mut dyn Read,
    assets: &dyn ImmutableAssetStore,
    expected_assets: &[PackageAsset],
) -> Result<(), ContractError> {
    for expected in expected_assets {
        let mut hash = [0_u8; 32];
        read_exact(input, &mut hash, "package.asset.hash.read")?;
        let declared_length = read_u64(input, "package.asset.length.read")?;
        if Sha256Digest::from_array(hash) != expected.content_hash
            || declared_length != expected.byte_length
        {
            return Err(integrity("package.asset.header"));
        }
        let mut limited = input.take(declared_length);
        let stored = assets.put(&mut limited)?;
        if limited.limit() != 0
            || stored.content_hash != expected.content_hash
            || stored.byte_length != expected.byte_length
        {
            return Err(integrity("package.asset.content"));
        }
    }
    Ok(())
}

fn reject_trailing_bytes(input: &mut dyn Read) -> Result<(), ContractError> {
    let mut trailing = [0_u8; 1];
    if input
        .read(&mut trailing)
        .map_err(|_| package_error(ErrorCode::Io, "package.trailing.read", true))?
        != 0
    {
        return Err(package_error(
            ErrorCode::InvalidSchema,
            "package.trailing_bytes",
            false,
        ));
    }
    Ok(())
}

fn package_source(
    repository: &SqliteProjectRepository,
    project_id: ProjectId,
) -> Result<(Vec<u8>, Vec<CommandGroup>, ProjectSnapshot), ContractError> {
    let connection = repository
        .connection
        .lock()
        .map_err(|_| storage("database.lock"))?;
    let replayed = replay_project(&connection, project_id)?;
    let (initial_bytes, current) = load_project_row(&connection, project_id)?;
    if replayed != current {
        return Err(integrity("package.materialization"));
    }
    let mut statement = connection
        .prepare(
            "SELECT forward_group FROM command_groups \
             WHERE project_id = ?1 ORDER BY sequence_no ASC",
        )
        .map_err(|_| storage("package.commands.prepare"))?;
    let rows = statement
        .query_map([project_id.to_string()], |row| row.get::<_, Vec<u8>>(0))
        .map_err(|_| storage("package.commands.query"))?;
    let groups = rows
        .map(|row| {
            let bytes = row.map_err(|_| storage("package.commands.row"))?;
            decode_group(&bytes, "package.command")
        })
        .collect::<Result<Vec<_>, ContractError>>()?;
    Ok((initial_bytes, groups, current))
}

fn repository_contains(
    repository: &SqliteProjectRepository,
    project_id: ProjectId,
) -> Result<bool, ContractError> {
    let connection = repository
        .connection
        .lock()
        .map_err(|_| storage("database.lock"))?;
    connection
        .query_row(
            "SELECT 1 FROM projects WHERE project_id = ?1",
            [project_id.to_string()],
            |_| Ok(()),
        )
        .optional()
        .map(|value| value.is_some())
        .map_err(|_| storage("package.project.lookup"))
}

fn collect_package_assets(
    initial_bytes: &[u8],
    groups: &[CommandGroup],
    current: &ProjectState,
) -> Result<Vec<PackageAsset>, ContractError> {
    let initial: ProjectState = decode_state(initial_bytes, "package.initial_state")?;
    let mut assets = BTreeMap::new();
    for asset in initial.assets.values().chain(current.assets.values()) {
        insert_asset(&mut assets, asset)?;
    }
    for group in groups {
        for command in &group.commands {
            if let ProjectCommand::RegisterAsset { asset } = command {
                insert_asset(&mut assets, asset)?;
            }
        }
    }
    Ok(assets.into_values().collect())
}

fn insert_asset(
    assets: &mut BTreeMap<Sha256Digest, PackageAsset>,
    asset: &Asset,
) -> Result<(), ContractError> {
    let packaged = PackageAsset {
        content_hash: asset.content_hash,
        byte_length: asset.byte_length,
        media_kind: asset.media_kind.clone(),
    };
    if let Some(existing) = assets.insert(asset.content_hash, packaged.clone())
        && existing != packaged
    {
        return Err(integrity("package.asset.identity_collision"));
    }
    Ok(())
}

fn validate_payload_bounds(
    initial: &[u8],
    commands: &[Vec<u8>],
    limits: PortablePackageLimits,
) -> Result<(), ContractError> {
    let initial_length = u64::try_from(initial.len())
        .map_err(|_| package_error(ErrorCode::NumericOverflow, "package.initial_state", false))?;
    let command_count = u64::try_from(commands.len())
        .map_err(|_| package_error(ErrorCode::NumericOverflow, "package.commands", false))?;
    let command_bytes = commands.iter().try_fold(0_u64, |total, bytes| {
        total
            .checked_add(u64::try_from(bytes.len()).map_err(|_| {
                package_error(ErrorCode::NumericOverflow, "package.command_bytes", false)
            })?)
            .ok_or_else(|| {
                package_error(ErrorCode::NumericOverflow, "package.command_bytes", false)
            })
    })?;
    if initial_length > limits.maximum_initial_state_bytes
        || command_count > limits.maximum_command_count
        || command_bytes > limits.maximum_total_command_bytes
    {
        return Err(package_error(
            ErrorCode::NumericOverflow,
            "package.payload_bounds",
            false,
        ));
    }
    Ok(())
}

fn command_log_hash(commands: &[Vec<u8>]) -> Sha256Digest {
    let mut hasher = Sha256::new();
    hasher.update(COMMAND_LOG_DOMAIN);
    for command in commands {
        hasher.update((command.len() as u64).to_le_bytes());
        hasher.update(command);
    }
    Sha256Digest::from_array(hasher.finalize().into())
}

fn hash_parts<'a>(domain: &[u8], parts: impl IntoIterator<Item = &'a [u8]>) -> Sha256Digest {
    let mut hasher = Sha256::new();
    hasher.update(domain);
    for part in parts {
        hasher.update(part);
    }
    Sha256Digest::from_array(hasher.finalize().into())
}

fn copy_exact_asset(
    source: &mut dyn Read,
    output: &mut dyn Write,
    length: u64,
) -> Result<(), ContractError> {
    let mut remaining = length;
    let mut buffer = vec![0_u8; 64 * 1_024];
    while remaining > 0 {
        let maximum = usize::try_from(remaining.min(buffer.len() as u64))
            .map_err(|_| package_error(ErrorCode::NumericOverflow, "package.asset.copy", false))?;
        let count = source
            .read(&mut buffer[..maximum])
            .map_err(|_| package_error(ErrorCode::Io, "package.asset.read", true))?;
        if count == 0 {
            return Err(integrity("package.asset.truncated"));
        }
        write_all(output, &buffer[..count], "package.asset.write")?;
        remaining -= u64::try_from(count)
            .map_err(|_| package_error(ErrorCode::NumericOverflow, "package.asset.copy", false))?;
    }
    let mut extra = [0_u8; 1];
    if source
        .read(&mut extra)
        .map_err(|_| package_error(ErrorCode::Io, "package.asset.read", true))?
        != 0
    {
        return Err(integrity("package.asset.length"));
    }
    Ok(())
}

fn write_sized(
    output: &mut dyn Write,
    bytes: &[u8],
    path: &'static str,
) -> Result<(), ContractError> {
    let length = u64::try_from(bytes.len())
        .map_err(|_| package_error(ErrorCode::NumericOverflow, path, false))?;
    write_u64(output, length, path)?;
    write_all(output, bytes, path)
}

fn read_sized(
    input: &mut dyn Read,
    maximum: u64,
    path: &'static str,
) -> Result<Vec<u8>, ContractError> {
    let length = read_u64(input, path)?;
    if length > maximum {
        return Err(package_error(ErrorCode::NumericOverflow, path, false));
    }
    let length = usize::try_from(length)
        .map_err(|_| package_error(ErrorCode::NumericOverflow, path, false))?;
    let mut bytes = vec![0_u8; length];
    read_exact(input, &mut bytes, path)?;
    Ok(bytes)
}

fn write_u32(output: &mut dyn Write, value: u32, path: &'static str) -> Result<(), ContractError> {
    write_all(output, &value.to_le_bytes(), path)
}

fn write_u64(output: &mut dyn Write, value: u64, path: &'static str) -> Result<(), ContractError> {
    write_all(output, &value.to_le_bytes(), path)
}

fn read_u32(input: &mut dyn Read, path: &'static str) -> Result<u32, ContractError> {
    let mut bytes = [0_u8; 4];
    read_exact(input, &mut bytes, path)?;
    Ok(u32::from_le_bytes(bytes))
}

fn read_u64(input: &mut dyn Read, path: &'static str) -> Result<u64, ContractError> {
    let mut bytes = [0_u8; 8];
    read_exact(input, &mut bytes, path)?;
    Ok(u64::from_le_bytes(bytes))
}

fn write_all(
    output: &mut dyn Write,
    bytes: &[u8],
    path: &'static str,
) -> Result<(), ContractError> {
    output
        .write_all(bytes)
        .map_err(|_| package_error(ErrorCode::Io, path, true))
}

fn read_exact(
    input: &mut dyn Read,
    bytes: &mut [u8],
    path: &'static str,
) -> Result<(), ContractError> {
    input
        .read_exact(bytes)
        .map_err(|_| package_error(ErrorCode::Io, path, true))
}

fn package_error(code: ErrorCode, path: &'static str, retryable: bool) -> ContractError {
    ContractError::new(code, path, retryable)
}
