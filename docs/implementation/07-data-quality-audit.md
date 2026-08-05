# Domain, Storage and Data-Quality Audit

Status: audit complete; implementation evidence absent
Owner roles: AG-04 Domain/Project/Storage and AG-08 QA/Performance/Compatibility
Review request: AG-00 synthesis; AG-08 independently verifies AG-04 implementation
Repository basis: blueprint-only inspection on 2026-08-05

## Evidence vocabulary and repository finding

This report uses `verified`, `compiled_not_runtime_tested`, `unsupported`, and `planned` exactly as required by the master prompt. Handbook maturity tags express design intent and do not establish implementation status.

All three authoritative files were read completely. The repository initially contains only those files: no source tree, schemas, migration ledger, package manifest, fixtures, test runner, CI configuration, dependency lock, binary, or runtime evidence. It is not a Git repository. Consequently every domain/storage/QA capability is `planned`, and no platform, durability, portability, performance, or migration claim is verified.

## Executive finding

The blueprint correctly prioritizes validated commands, append-only history, immutable content-addressed assets, deterministic serialization, and path-independent project state. It does not yet freeze the byte-level canonical format, semantic tree projection, time arithmetic, command transaction protocol, undo/redo semantics, SQLite durability profile, CAS/metadata commit ordering, migration recovery contract, or portable package format. These details cannot be delegated independently without risking cross-platform hash drift or unrecoverable state.

Wave A should begin only after one v1 domain/storage interface packet resolves the blockers below. The first executable slice should be deliberately small: canonical Project/Sequence/Track/Clip/Asset types, deterministic serializer/tree hash, validated append-only commands and compensating undo, SQLite migration 1, streaming SHA-256 CAS, collected-project validation, and a CLI conformance harness. No UI or audio dependency is required to prove this slice.

## Requirement traceability

| Audit ID | Governing requirements | Audited obligation | Current evidence | Gate |
|---|---|---|---|---|
| DATA-001 | canonical conventions, `NFR-038`, `INV-006`, `INV-010`, `PM-011` | Canonical UTF-8 serialization and semantic tree hashing are deterministic across OSes. | `planned` | Golden canonical bytes/hashes pass on all target architectures. |
| DATA-002 | canonical conventions, `FR-060`, `FR-122`, `NFR-023` | Time uses checked integer sample positions with explicit sample rate. | `planned` | Type/range/conversion policy is frozen and property-tested. |
| DATA-003 | `FR-017`, `DEC-007`, `INV-004`, `INV-005`, `NFR-009` | All mutations are validated commands in an append-only log with deterministic undo/redo. | `planned` | State-machine, crash and latency tests pass. |
| DATA-004 | `FR-001`, `FR-011`, `NFR-012`, `NFR-018`, `NFR-025`, `NFR-039` | Local project persistence is versioned, transactional, recoverable, and reads the last three major versions. | `planned` | Migration/recovery matrix passes from every supported version. |
| DATA-005 | `FR-004`, `DEC-008`, `INV-001`–`INV-003`, `NFR-029` | Original and derived assets are immutable SHA-256-addressed blobs with lineage. | `planned` | CAS fault, corruption, dedupe and lineage tests pass. |
| DATA-006 | `DEC-021`, `INV-009`, `NFR-022`, `NFR-024`, `AS-002` | Semantic project state has no required platform path or OS/UI-native value. | `planned` | Mac/Windows semantic hashes match. |
| DATA-007 | `FR-010`, `FR-012`, `FR-016`, `API-019` | Missing media relinks by hash and collected/archive projects prove integrity. | `planned` | Portable package and missing-media fixtures pass offline. |
| DATA-008 | `FR-620`–`FR-624`, `DEC-031` | Commits cover semantic state/asset refs and binary conflicts are explicit. | `planned` | Commit/branch semantics and conflict fixtures are frozen before collaboration. |
| DATA-009 | `NFR-028`, `NFR-035`, `NFR-040` | Startup checks writable storage; storage performance and long-session growth are measured. | `planned` | Benchmarks and runtime evidence meet declared profiles. |
| DATA-010 | `SEC-006`, `SEC-013`, `SEC-018`, `SEC-022` | Secrets/raw content are excluded from logs and audit/deletion behavior is explicit. | `planned` | Security review and redaction/retention tests pass. |
| DATA-011 | `NFR-037`, `INV-019`, master prompt section 18 | Compatibility claims have structured runtime evidence. | `planned` | Evidence records exist; compile status is not promoted. |
| DATA-012 | `AS-001`, `AS-003`, `AS-013` | Save/reopen, offline flow, and deterministic mock lineage survive persistence. | `planned` | End-to-end golden sessions pass. |

## Canonical v1 contract to freeze

### Identity and scalar types

Use domain newtypes rather than interchangeable strings or integers:

- Logical IDs: UUID with one canonical textual encoding (lowercase hyphenated form) and a fixed byte representation for hashing. The UUID version/generation strategy must be chosen; equality must not depend on display text.
- Immutable bytes: SHA-256 over exact raw bytes, represented as 32 bytes internally and lowercase 64-character hex at text boundaries. Prefix algorithm in external references (`sha256:<hex>`) to preserve future agility.
- `SamplePosition`: checked signed 64-bit integer plus explicit timeline/sample-rate context. If v1 forbids negative project positions, reject them at validation rather than changing the storage type; future pre-roll/timecode must not force a schema rewrite.
- `FrameCount`/`SampleDuration`: checked non-negative 64-bit integer.
- `SampleRate`: checked positive integer Hz. Accepted ranges belong to validation policy, not primitive parsing.
- Rational conversions: checked numerator/denominator with a documented rounding mode; use wider intermediates to prevent overflow. Never derive a canonical sample position using locale or binary floating-point formatting.
- Timestamps: UTC, normalized textual form with explicit precision. Creation/audit time must be separated from musical/semantic state when it should not change a tree hash.
- Gain, pan, fade shape, tempo and other numeric values need one schema-level representation (bounded integer/fixed-point/rational, or an explicitly canonical finite float subset). NaN, infinities, negative zero ambiguity and platform-dependent math output are forbidden in canonical state.

The same integer is not interchangeable across asset frames, project sample time, device sample time, MIDI ticks or wall-clock time. Each conversion names its source and target rates/timebase and returns an error on overflow or unsupported precision.

### Canonical serializer

The handbook requires canonical UTF-8. Freeze a byte grammar rather than relying on a language library's default JSON behavior. A viable v1 is a restricted canonical JSON profile with:

1. UTF-8 only; reject invalid sequences and choose one normalization policy for user/domain strings. Preserve raw external metadata separately when normalization would destroy round-trip bytes.
2. Object keys ordered by UTF-8 byte order under the pinned profile; arrays ordered by domain semantics, never map iteration order.
3. No insignificant whitespace or alternate escape spellings.
4. Booleans/null with one spelling; enums as frozen ASCII tokens.
5. Numbers restricted to schema-approved integers or one rigorously specified canonical finite representation. Locale, exponent choice and host float formatting cannot affect bytes.
6. UUIDs, hashes, timestamps and sample-time objects in their single canonical representation.
7. Unknown fields either rejected by strict v1 readers or retained in a namespaced extension map with deterministic ordering. Silently ignoring them risks destructive save/reopen.
8. Serializer version and semantic schema version are explicit and independently migratable.

If RFC 8785/JCS or another standard is adopted, pin the exact rules and conformance vectors, then constrain domain numeric types beyond what generic JSON permits. “Sorted JSON” is not an adequate contract.

### Semantic projection and tree hash

Define the semantic projection separately from database rows, event-log metadata and UI state. Recommended v1 construction:

```text
tree_hash = SHA-256(
  "amp-project-tree\0v1\0" ||
  canonical_serialize(semantic_project_projection)
)
```

Include logical Project/Sequence/Track/Clip state, ordered relationships, routing/automation supported by v1, recipe/generation/rights/provenance references that affect the project, and all referenced immutable asset hashes. Include schema and algorithm versions. Use domain separators for project trees, CAS blobs, commands, commits and packages so equal bytes in different namespaces cannot be confused.

Exclude absolute/local paths, cache locations, decoded proxies/peaks that can be regenerated, window layout, last-opened timestamp, device enumeration, runtime capabilities, OS-native handles and nondeterministic database row order. Decide explicitly whether display-only annotations and audit metadata are semantic; do not let storage convenience decide.

Hash a normalized immutable projection, not a SQLite file, ZIP package, protobuf wire order, in-memory object layout or command-log physical bytes. A materialized snapshot and replayed command log at the same logical revision must yield the same tree hash. Equal normalized commands must yield equal state/hash (`INV-010`), while commands may retain distinct audit IDs outside that projection.

Golden fixtures must check exact bytes, not merely object equality. At least two independent implementations or a reference-vector tool should verify the serializer before it becomes a shared dependency.

## Command, log and undo integrity

### Command envelope and validation

Freeze an envelope containing `command_id`, schema/version, project ID, actor/origin, expected base revision or tree hash, optional atomic group ID, payload discriminator/payload, and trace/correlation ID. Operational timestamps and authentication context are audit data and should not introduce semantic nondeterminism.

Validation layers, in order:

1. Decode limits and schema/version validation.
2. Primitive checks: UUID/hash shape, enum, string/collection bounds, finite numeric values, checked time arithmetic.
3. Referential checks: target project/entity/asset exists and has the expected kind/revision.
4. Domain checks: clip source ranges, track compatibility, nonnegative durations, fade/crossfade bounds, routing invariants and immutable-source rules.
5. Policy checks: rights, permissions and AI command-group boundaries where applicable.
6. Optimistic concurrency precondition against the exact base revision/tree hash.

Invalid commands produce a stable structured `Error` and no semantic log entry or materialized mutation. Rejected attempts may go to a separate redacted security/audit channel; mixing them into the replay log would violate “validated commands only.” Error codes, offending semantic paths and retryability must be machine-readable. User strings are noncanonical presentation.

### Atomic persistence protocol

For an accepted command or group, one SQLite transaction should:

1. acquire/confirm the expected project revision;
2. validate against the transaction snapshot;
3. append immutable command envelope(s) with deterministic sequence numbers;
4. apply the deterministic reducer to materialized semantic tables/snapshot;
5. compute or confirm the new semantic tree hash;
6. append commit/head metadata and audit linkage as applicable;
7. commit once.

No observer may see a log entry without its state transition or a state transition without its log entry. The database transaction must never span audio callbacks, network calls, UI waits, external providers, or bulk CAS copying. Commands reference already durable CAS hashes. Idempotent retry by command ID returns the original result if envelope/payload match and raises a collision error if they differ.

### Undo/redo

Undo is an appended compensating command or validated inverse command referencing the command/group it reverses; it never deletes or rewrites history. AI workflows undo as one atomic group (`INV-012`). The implementation must define:

- which commands are invertible and what preimage/inverse data is captured;
- behavior when later commands touched the same objects;
- redo as a new append referencing the undo/original, not log resurrection;
- branch/head behavior after undo followed by a new edit;
- asset reachability during undo/redo and garbage collection;
- maximum group size and bounded validation time;
- stable errors for stale base, missing asset, policy change and non-invertible commands.

Required algebraic tests include: apply then undo returns the same semantic hash; undo then redo returns the post-apply hash; failed grouped command applies nothing; replay from genesis equals the materialized snapshot; replay after crash yields either the old or new complete revision, never a hybrid.

An append-only hash-chained security audit (`SEC-013`) is a separate concern from the project replay log. Link them by IDs/hashes without storing secrets or raw audio/prompt content.

## SQLite integrity and migrations

### Database profile

The blueprint selects SQLite WAL but leaves durability undefined. Freeze and test:

- supported SQLite library/version and compilation options per platform;
- `journal_mode=WAL`, `foreign_keys=ON`, busy handling and connection ownership;
- synchronous/durability policy for explicit save, autosave and normal commands;
- page size, checkpoint strategy, WAL size limits and shutdown/recovery behavior;
- STRICT tables or equivalent constraints, explicit collations, and no locale-dependent ordering in semantic queries;
- single-writer serialization and read snapshot rules;
- startup checks for filesystem writability, schema version, `quick_check`/`integrity_check` policy and `foreign_key_check`;
- backup/export mechanism using SQLite's supported backup/snapshot behavior, never an unlocked file copy of a live WAL database.

Foreign keys, unique command IDs/sequence numbers, project-head references, nonnegative counts, hash lengths/algorithms and enum domains must be database-constrained where practical and revalidated in the domain. SQLite row IDs are storage details, not domain identities.

### Migration contract

Use a monotonic schema version and an append-only migration ledger containing migration ID, source/target version, code checksum, start/completion state and verification result. Each migration must be deterministic, bounded or resumable, and covered by a fixture from every supported source major version (`NFR-018`).

Migration sequence:

1. Preflight schema/version, free disk space, CAS reachability and database integrity.
2. Create a recoverable backup/snapshot and record its hash/location without overwriting the original.
3. Execute transactional DDL/data migration where SQLite permits. For long transforms, use an explicit resumable shadow-copy/state machine with atomic final switch.
4. Revalidate constraints, foreign keys, semantic tree hashes, command replay and asset reachability.
5. Atomically mark the new version active only after checks pass.
6. On failure or process death, reopen the prior valid version or resume from an explicit checkpoint; never guess.

Schema migration and semantic-project migration are distinct. If a semantic migration intentionally changes normalized state/hash, record old/new hashes, algorithm version and deterministic transformation. Never modify CAS originals. Opening a newer unknown major version is read-only/rejected with a clear error, not best-effort destructive downgrade.

## Filesystem CAS integrity

### Identity and write protocol

CAS identity is SHA-256 of exact immutable source bytes; decoded PCM hashes, perceptual fingerprints and semantic identities are separate named values. A safe import/derived-output protocol is:

1. Stream bytes to a unique staging file while computing SHA-256 and size with bounded memory.
2. Validate format/declared limits and, for generated/downloaded content, any expected hash.
3. Flush file data according to the chosen durability profile.
4. Derive a fan-out path solely from algorithm and digest; do not include source filename.
5. If the object already exists, verify type/size and byte hash rather than overwrite it.
6. Atomically rename from staging on the same filesystem and persist directory metadata as required by the platform profile.
7. Only after the object is durable, commit the database `Asset`/`AssetRef`/lineage transaction.

If the process fails after CAS promotion but before the DB commit, the unreachable blob is safe and later collectible. The reverse order could create a committed dangling reference and is vetoed. Copy the original into CAS; never edit, normalize tags in place, or treat a source path as the asset (`INV-001`–`INV-003`). Every transform has a new blob hash and immutable parent/action lineage.

Reads validate path/digest shape and length. Define verification tiers (on first ingest always; on package validation/export always; optionally sampled/background for trusted local reads). A mismatch quarantines the blob, marks dependents unavailable and emits an actionable integrity event; it must not silently substitute similarly named media.

### Reachability and garbage collection

GC is out of the initial critical write path. Before enabling deletion, freeze roots across live heads, commits/branches, undo/redo horizon, autosaves/recovery, exports, opaque interchange state, generations/provenance, retained backups, collaboration pins and legal holds (`INV-020`). Use mark-and-sweep with a quarantine/grace period and an exclusive generation/epoch so concurrent writes cannot be collected. A dry-run manifest and restore test are mandatory. Binary conflicts retain A/B or both by explicit command; they are never byte-merged (`FR-624`).

## Portable project format and validation

A v1 project/package manifest should carry format/schema/serializer versions, project ID, semantic tree hash, command-log/snapshot references, required/optional CAS blob hashes with sizes/media kinds, rights/provenance/export references, and an integrity manifest. A collected package includes required blobs; a thin project records unavailable blobs explicitly. Package bytes need not be identical across OSes, but the semantic tree hash must be.

Portability rules:

- No required absolute path, drive letter, volume ID, inode, file bookmark, OS handle or native UI type in canonical entities.
- Local path/bookmark hints live in a device-local sidecar and are excluded from tree hashes and shared command replay.
- Relink uses SHA-256 first, then deterministic metadata-assisted candidate ranking with explicit user confirmation; a filename match alone cannot replace identity.
- Package member paths use a fixed separator/normalization profile and reject absolute paths, traversal, link escape, duplicates after normalization/case folding, reserved names and size expansion attacks.
- Unknown plugins/providers become preserved bypass placeholders. Unknown schema-major versions never undergo a lossy save.
- Archives/manifests have bounded entry count, nesting, total expanded size, per-file size and parsing depth.
- Save writes a new temporary package/database, validates it, and atomically replaces only the intended target; the previous good copy remains recoverable.

The portability validator (`API-019`) must report, without mutation: missing/corrupt blobs, schema/serializer compatibility, unsupported optional components, path/case/Unicode hazards, required disk space, external dependencies, rights/export constraints and whether the current reader can round-trip unknown data.

## Data-quality constraints

At minimum, schema/domain validation should enforce:

- Entity IDs unique in the project and entity references type-correct.
- Track/clip ordering is explicit; database row order is never meaning.
- Clip timeline start, duration and source range use checked arithmetic; `source_start + duration` cannot exceed declared asset frames unless an explicit silence/loop semantic allows it.
- Fade lengths are bounded by clips; crossfades identify both clips and a valid overlap.
- Asset metadata distinguishes observed container fields from derived analysis and user edits; analysis includes algorithm/version/confidence.
- Channel layouts and sample rates use versioned enumerations with an unknown-preserved path.
- Every derived asset has parent(s), action/parameters and provenance; every generation has exact recipe/input/model/policy/rights/output linkage (`INV-003`, `INV-007`).
- Required rights expiry/revocation state participates in export authorization but does not mutate historical asset bytes.
- Caches are rebuildable and cannot be authoritative for semantic state.
- No secret, provider credential, raw prompt/audio telemetry or crash-dump content is stored in project/log fields (`SEC-006`, `SEC-022`, `NFR-013`).

## Verification plan

### Golden/reference tests

Create version-controlled, legally usable, compact fixtures with expected canonical bytes, tree hashes, command results, DB invariants and package manifests:

1. Minimal empty project and one of each v1 entity.
2. Multi-sequence/tracks/clips with duplicate asset refs and Unicode/non-Latin labels.
3. Boundary sample positions/rates/durations and rational conversions.
4. Command/group history with undo, redo, stale base, invalid references and replay.
5. Original plus derived assets and full lineage.
6. Missing/corrupt/removable media and relink candidates.
7. Unknown plugin/provider placeholder.
8. Each supported migration source version, including maximum-size representative data.
9. Producer golden session save/reopen and cross-platform package.

Exact canonical bytes and SHA-256 values must be checked into fixtures so tests cannot “verify” output using the same faulty serializer. A reference CLI prints schema, canonical bytes/hash, replay result, CAS verification, database checks and portability findings in machine-readable form.

### Property/model tests

- Serializer idempotence: `encode(decode(encode(x))) == encode(x)`.
- Map/insertion/database row permutation cannot change canonical bytes or tree hash.
- Equivalent normalized commands produce equal semantic hashes.
- UUID/hash parse-format round trips are unique and reject noncanonical variants at canonical boundaries.
- Sample conversion is monotonic, deterministic, bounded and overflow-safe across generated rates/positions.
- Apply/undo and undo/redo hash laws hold for every command generated within preconditions.
- Replay prefixes match corresponding materialized revisions; grouped commands are all-or-nothing.
- CAS put is idempotent; equal bytes deduplicate and unequal bytes never alias.
- Collect/open/collect preserves semantic tree hash; local hints never affect it.
- Migration is idempotent where rerun is supported and produces one documented target hash.
- Arbitrary valid state never produces dangling references after a valid command.

A small executable reference model for commands can drive state-machine tests independently from the production reducer.

### Fuzz and adversarial tests

Fuzz canonical JSON/manifest decoding, UUID/hash/time parsing, every command payload, command sequences, SQLite migration inputs, project packages, CAS fan-out/path handling and media metadata boundaries. Seed with truncated, duplicate, deeply nested, oversized, invalid UTF-8, normalization/case-collision, integer-boundary, NaN/infinity, unknown-version and checksum-mismatch cases.

Assertions: no panic/crash, out-of-bounds access, unbounded allocation/time, partial mutation, path escape, secret disclosure or inconsistent replay/materialized state. Malformed data returns stable bounded errors.

### Crash/fault injection matrix

Inject process termination or I/O failure before/after each CAS stage, SQLite append/apply/commit, WAL checkpoint, snapshot, migration step, backup, package finalization and atomic rename. Also simulate disk full, read-only directory, permission change, locked file, removable-volume loss, torn/truncated object, hash mismatch, corrupt DB page/WAL, concurrent writer, clock change and cancellation.

For every injection point, assert one of two outcomes: the prior valid revision opens, or the complete new revision opens. Hybrid log/state, committed missing blob, overwritten source, unreported data loss and automatic destructive repair are failures.

### Performance and longevity

Measure rather than infer:

- p50/p95/p99 command acknowledgment, separated into validation, SQLite commit and snapshot/hash work; p95 target `<100 ms` (`NFR-009`).
- Streaming CAS throughput and peak memory for small, duplicate, multi-GB and cancelled imports.
- Project open/replay/checkpoint time versus entities, commands and asset refs.
- Migration time, temporary disk amplification and recovery time on representative large projects.
- WAL growth/checkpoint stalls, database/CAS size amplification and orphan cleanup.
- Eight-hour edit/save/import loop memory/file-descriptor/thread growth (`NFR-035`).
- Older Intel Monterey baseline separately from modern Mac/Windows results.

Benchmarks run on cold/warm cache as declared and record dataset hash, build, OS, hardware, filesystem, storage medium, dependency versions and limitations. Synthetic results cannot establish producer-session support by themselves.

## CI and runtime evidence gates

| Required job/evidence | Acceptance | Current status |
|---|---|---|
| Domain unit/static checks | Validation/error/command/reducer coverage, lint and language-specific static analysis pass. | `planned` |
| Canonical golden suite | Exact canonical bytes/tree hashes match checked-in vectors. | `planned` |
| Cross-platform semantic hash | Same fixtures/replay match on macOS x86_64, macOS arm64 and Windows x64. | `planned` |
| SQLite migration/recovery | Every supported source version plus crash matrix passes integrity/FK/replay checks. | `planned` |
| CAS integrity/fault suite | Streaming hash, dedupe, collision handling, corrupt blob, orphan and crash ordering pass. | `planned` |
| Property/model suite | Generated command/time/serializer/replay laws pass with stored seeds. | `planned` |
| Fuzz/sanitizer suite | Bounded duration/seed corpus has zero crash, hang, memory error or invariant escape. | `planned` |
| Offline/portability | Import/edit/save/reopen/export works offline; Mac↔Windows fixture keeps semantic hash. | `planned` |
| Performance | Command latency, open/replay, CAS, migration and eight-hour growth evidence recorded. | `planned` |
| Runtime labs | Monterey 12.7.6 Intel, native Apple Silicon and clean Windows 11 x64 results recorded. | `planned` |

Evidence records must include `artifact_hash`, signature where applicable, OS build, hardware, filesystem/storage, test-suite and fixture versions, exact command, random seed when relevant, result and limitations. Preserve logs and test reports by content hash. `compiled_not_runtime_tested` is the maximum label for a successful compile without a qualifying runtime run.

## Assumptions

- SQLite and the filesystem CAS remain the R0 storage choices pending required dependency/license/minimum-OS ADRs.
- Canonical project serialization is a logical interchange/snapshot format, not a byte dump of database or in-memory structures.
- A single local writer owns each project database in R0; collaboration/conflict merging is later, but commits/IDs must not preclude it.
- Autosave/recovery may checkpoint an append-only command stream, but checkpoints are derived and replay-verifiable.
- Hash collision is operationally improbable but never handled by overwrite; an existing digest with differing verified bytes is a fatal integrity event.
- Project-local timestamps/audit IDs can be retained without entering the semantic projection unless an explicit domain rule says otherwise.
- Tests may run on additional CI OSes, but only the declared macOS/Windows runtime matrix can establish support.

## Vetoes and blockers

- `DATA-VETO DATA-V01 — ACTIVE`: UUID/hash/sample-time/numeric types and canonical byte rules are not frozen. Domain, storage and adapter implementations must not invent them independently.
- `DATA-VETO DATA-V02 — ACTIVE`: The semantic projection/tree-hash include/exclude list and algorithm/domain separator are undefined; cross-platform equality cannot yet be tested.
- `DATA-VETO DATA-V03 — ACTIVE`: Command envelope, validation order, idempotency, transaction boundary and compensating undo/redo semantics are undefined; mutation work cannot safely parallelize.
- `DATA-VETO DATA-V04 — ACTIVE`: SQLite durability/checkpoint/backup profile and CAS-before-DB commit ordering lack an ADR and executable fault tests. Persistence cannot be called recoverable.
- `DATA-VETO DATA-V05 — ACTIVE`: Migration ledger, last-three-major-version fixtures and rollback/resume rules do not exist. No destructive or in-place migration should ship.
- `DATA-VETO DATA-V06 — ACTIVE`: Portable package layout, local-hint sidecar and unknown-field/plugin preservation are undefined. Project portability remains a design claim.
- `QA-VETO DATA-V07 — ACTIVE`: No independent golden vectors, property/model tests, fuzz corpus, fault injection, benchmarks or CI exist. No data-integrity or performance acceptance is verified.
- `PORT-VETO DATA-V08 — ACTIVE`: No Monterey Intel, Apple Silicon or Windows runtime evidence exists; compilation will not clear this veto.
- `SEC-VETO DATA-V09 — ACTIVE`: Audit-log redaction, backup/GC retention, legal hold and secure deletion boundaries require AG-07 approval before logs, telemetry, GC or recovery packages handle user content.

These are interface-freeze and release gates. They can be cleared incrementally by the smallest executable domain/storage slice plus independently reproduced evidence; they do not require implementing the broader Music OS.
