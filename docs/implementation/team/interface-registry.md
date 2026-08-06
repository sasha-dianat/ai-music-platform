# Interface Registry

Status: `v1-frozen`, independently approved for Foundation implementation
Freeze source-set digest: `sha256:83a526ae59f083212805a957f48ae8c7776b00233dbae72251c5446e2785da66`
Digest recipe: sort files under `modules/shared-types` and `native/audio-engine/include` bytewise, SHA-256 each file, then SHA-256 the resulting lines.

## Version 1 source authority

| Contract | Source | Owner | Binding decisions |
|---|---|---|---|
| UUID logical IDs | `modules/shared-types/src/id.rs` | AG-00/04 | lowercase hyphenated UUID; application creates v7; fixed IDs accepted for replay/tests |
| Hash/text/time/gain/scalars | `modules/shared-types/src/scalar.rs` | AG-00/04 | `sha256:` + lowercase hex; NFC text; integer samples/rates/millidecibels; checked domain validation |
| Canonical serializer/tree hash | `modules/shared-types/src/canonical.rs` | AG-04 | restricted integer-only canonical JSON; exact canonical decoder; normalized/sorted keys; domain-separated SHA-256 |
| Project/Snapshot/Sequence/Track/Clip/Asset/Commit | `modules/shared-types/src/project.rs` | AG-04 | revision is outside semantic state; explicit order vectors; immutable asset refs; no paths; opaque unavailable state preserved |
| Command/Result/history request | `modules/shared-types/src/command.rs` | AG-04 | exact base revision/hash; atomic ordered group; trace-independent idempotency fingerprint; inverse commands; undo/redo carry new ID/actor/trace/base and append groups |
| Prompt/Recipe/ProviderDescriptor/AIJob/Generation | `modules/shared-types/src/ai.rs` | AG-05 | provider-neutral capability; exact hashes/seed/policy; local mock declares network false |
| RightsRecord/PolicyDecision/AuthorizationRecord/Provenance/Manifest | `modules/shared-types/src/rights.rs` | AG-07 | four independent rights types; fail-closed review; snapshot/spec/requestor/trace/policy-bound record; runtime permit remains private; claims are not truth |
| Interchange selection/report/adapter capabilities | `modules/shared-types/src/interchange.rs` | AG-10 | independent selected identity set/hash; exact/approximated/flattened/omitted/preserved opaque; exhaustive reconciled counts; validator binding |
| Audio graph/device/runtime/event data | `modules/shared-types/src/platform.rs` | AG-02/03 | immutable portable snapshots; selected local endpoint/effective mode/callback plane count explicit; local device identity excluded from project state; evidence classes explicit |
| Hexagonal ports | `modules/shared-types/src/ports.rs` | AG-00 + owners | storage/media/audio/provider/rights/interchange/platform/vault/log boundaries; no implementation type leakage |
| Native RT bridge ABI | `native/audio-engine/include/amp/audio_engine_v1.h` | AG-02/03 | stable C ABI v1; non-RT graph/PCM publication and reclamation; single hard-RT process entrypoint |

## Canonical byte contract

- Schema version and serializer version are independently fixed at `1`.
- Canonical values are null, booleans, signed/unsigned integers, NFC UTF-8 text, arrays whose order is defined by the owning domain type, and objects sorted by normalized UTF-8 key bytes.
- Floating-point JSON values, noncanonical UUID/hash text, invalid/control text, platform paths/types, NaN/infinity, and implicit database/map iteration order are invalid.
- Project semantic hash is `SHA-256("amp-project-tree\\0v1\\0" || canonical_json(project_semantic_projection))`.
- The v1 `ProjectState` is the semantic projection; `ProjectSnapshot.revision` is operational concurrency state outside it. Operational timestamps, command trace IDs, UI/device state, local path hints, caches, SQLite bytes/row IDs, and runtime capabilities are outside it.
- Asset CAS identity is SHA-256 of exact immutable bytes without the project-tree domain prefix. Derived decoded/audio/cache identities use distinct declared domains/versions in their owning implementation.

## Command and storage protocol

1. Decode/bounds validation.
2. Primitive and reference validation.
3. Domain validation, including clip source ranges, fades, explicit crossfade overlap, and immutable assets.
4. Applicable policy validation.
5. Exact base revision/tree-hash comparison.
6. Apply all commands to a transaction snapshot and compute inverse commands/new tree hash.
7. Append group, materialized state, revision, and result in one SQLite transaction.

Rejected groups create no replay entry or semantic mutation. An idempotent retry with the same group ID and canonical payload returns the original result; different payload is `IdempotencyCollision`. Undo/redo append new groups containing the recorded inverse/forward operations.

CAS promotion and verification occur before the transaction references a new hash. A crash after promotion may leave a safe orphan; a committed dangling reference is forbidden. Initial R0 does not garbage-collect.

SQLite materialization schema v2 records the v1→v2 transition in an append-only checksummed ledger
and uses a verified online-backup snapshot before migration. Startup validates database/schema
integrity and replays canonical history; only a valid complete replay may replace a divergent
materialized head. `AMPPKG01` collected package v1 carries canonical genesis, complete ordered
forward history, and sorted immutable objects needed by current state and undo history. Import
promotes verified CAS objects first and commits the entire replayed project in one transaction.
Unknown newer storage/package versions fail closed without downgrade.

## Audio protocol

- `AudioGraphSnapshot` includes sequence/source-rate/frame mapping, explicit stable order and monotonic graph/transport sequences. It is compiled/warmed off-thread into a C++ `CompiledGraph` with fixed buffers.
- Publication is one atomic block-boundary exchange; callback epoch acknowledgement enables non-RT reclamation.
- `AudioRenderEntrypoint::process` performs no allocation/free, destruction, lock/wait, I/O, decoder/database/network/model/UI/IPC call, or normal logging.
- Decoder sessions and `DecodedAudioBlock` are non-RT. RT source nodes consume bounded prefilled PCM rings.
- Fade `linear_amplitude_v1`; crossfade `complementary_linear_v1` is explicit between overlapping clips.
- Device backends negotiate/translate only; CoreAudio/WASAPI values are never canonical state. Stop, quiescence wait, close, and render-entrypoint destruction happen in that order off the callback.

## AI/trust/export protocol

- `LocalMockTransform` is the only executable provider capability in the first slice. It is deterministic, local, and `network_used=false`; voice/style capabilities are absent.
- Jobs follow the frozen state enum and are idempotent by canonical request hash.
- Missing/expired/revoked applicable composition/recording/voice/style rights yield `REVIEW` or `DENY`. `REVIEW` blocks the checkpoint.
- `ExportAuthorizationRecord` binds the current project hash, export-spec hash, requestor/trace/policy, contribution hashes, rights versions, obligation hash, and expiry. The rights implementation owns a non-serializable runtime permit and revalidates before external publication.
- All UI/CLI/interchange routes use the same service gate. Adapters have no ambient destination authority and cannot infer permission from `InterchangeReport`.

## Interchange protocol

Each selected feature has exactly one disposition. The application constructs `InterchangeSelection` independently from the immutable project/profile. Its cardinality, domain-separated hash, exact identity set, unique report identities, and summary counts are validated by `InterchangeReport::validate_complete`. `preserved_opaque` means byte preservation without understanding/execution; it is not `exact`. A blocker validator finding or missing item/report fails the operation. R0 MIDI output is a real non-empty deterministic Type-1 conformance skeleton with non-empty artifacts and a versioned passing validator result; its exact owned-profile parser reconstructs the same fixture fields, explicitly not full MIDI editing/interchange. The shared contract source set is unchanged by CD-010-06.

## Change control

Once all mandatory reviewers approve this candidate, status becomes `v1-frozen` and the candidate digest becomes the freeze digest. Any later source change requires:

1. decision-log proposal and affected requirement/task list;
2. owner plus relevant AG-02/04/07/08/10 review;
3. version/migration determination;
4. updated golden/schema/port tests;
5. a new source-set digest and integration-log entry.

No implementation may modify `modules/shared-types` in parallel without AG-00 assigning sole ownership.
