# 06 — R0 Workbench Foundation Plan

Date: 2026-08-05
Owner: AG-00
Status: active
Inputs: repository, producer, platform, audio, security/rights, data/QA, and interoperability audits

Current checkpoint: Wave 1 is integrated and locally tested through `amp-cli smoke`. Wave 2 has a
tested render kernel and deterministic WAV probe/decode/write adapter, but they are not yet connected
into the multitrack render path. Wave 3 has tested services but remains incomplete against its full
exit criteria; Waves 4 and 5 remain gated. Evidence labels and limitations are recorded in
`team/release-evidence-index.md`.

## Outcome

Build one coherent desktop Workbench flow, not the broader R1 Workbench MVP:

```text
create/open portable project
→ import immutable WAV/FLAC/MP3 assets
→ view metadata/waveforms and arrange audio tracks
→ play/seek/loop
→ move/trim/split/fade/crossfade/gain through commands
→ undo/redo and save/reopen with the same semantic hash
→ create an immutable recipe revision
→ run Local Mock — no model inference/no network
→ inspect exact lineage and rights state
→ authorize and render WAV/stems
→ emit MIDI/DAWproject skeleton artifacts and complete loss reports
→ package and exercise macOS/Windows builds
```

The headless flow is the first integration checkpoint. It does not satisfy the required vertical slice until the accessible desktop workflow and native runtime/package gates pass.

## Reconciled scope decisions

1. The master prompt Foundation slice and handbook R0 roadmap govern this increment. Semantic search, separation/transcription, Style Explorer, Remix Anything, Emotion Mixer, and DJ Prepare remain R1.
2. `M` requirements scheduled in later roadmap stages are mandatory for those stages, not automatic R0 scope. Security, NFRs, invariants, and explicit Foundation items remain binding now.
3. R0 MIDI is a non-empty, deterministic Type-1 Standard MIDI File conformance skeleton using a self-authored note/tempo fixture. It is not a piano roll, MIDI recorder, or claim of full project MIDI interchange.
4. Fade v1 is linear-amplitude with duration in samples. Crossfade v1 is an explicit relationship between overlapping clips using complementary linear gains (`left=1-t`, `right=t`). The UI must name the curve; no implicit crossfade is inferred from overlap.
5. R0 gain staging comprises numeric millidecibel clip gain, output sample peak, and clipping indication. It does not pull the Producer-edition mixer into R0.
6. Missing, expired, revoked, or incomplete mandatory rights produce `REVIEW` or `DENY` and block every external export route. A private local export may use a non-expired self-declaration only as `ALLOW_WITH_OBLIGATIONS`, visibly labelled unverified; commercial/distribution mode remains blocked without the policy-required evidence.
7. Voice generation/transformation and living-artist impersonation are not exposed in R0. The local mock declares no voice or style capability and has no network permission.
8. No CAS garbage collection ships in the initial slice. Removing a reference never claims physical erasure; retention/deletion work is a later separately reviewed task.
9. Audio repeat determinism means byte-identical output for the same frozen build/architecture/input. Cross-platform audio is assessed by a later measured numerical tolerance; semantic tree hashes remain exact across platforms.

## Architecture freeze summary

- Logical IDs are canonical lowercase hyphenated UUIDs; the application creates UUIDv7 values and tests may supply fixed IDs.
- Immutable bytes use `sha256:<64 lowercase hex>` externally and 32-byte values internally.
- Musical time uses signed 64-bit sample positions, unsigned 64-bit durations/frame counts, and an explicit positive integer sample rate. Checked arithmetic is mandatory.
- Canonical v1 JSON accepts only null, booleans, UTF-8 NFC strings, schema-approved integers, arrays with domain-defined order, and object keys sorted by normalized UTF-8 bytes. Floats, NaN, infinity, negative zero, local paths, and OS-native values are forbidden.
- Project tree hash is `SHA-256("amp-project-tree\\0v1\\0" || canonical_semantic_bytes)`.
- Operational clocks, trace IDs, UI/device state, local path hints, caches, and database row order are excluded from the semantic projection.
- A command group validates atomically against an exact base revision/hash. Accepted groups append once; rejected commands do not enter the replay log. Undo/redo append compensating groups and never rewrite history.
- CAS bytes are streamed, hashed, flushed, atomically promoted, and verified before SQLite may reference them.
- SQLite is a materialization/log store, not canonical bytes. WAL, foreign keys, transactional migration, single-writer ownership, and integrity checks are mandatory.
- The C++20 render kernel receives immutable, preallocated compiled snapshots. Publication is atomic at a block boundary; reclamation happens on a non-RT thread after an epoch acknowledgement.
- CoreAudio AUHAL and WASAPI `IAudioClient3` adapters own negotiation/device lifecycle only. The renderer owns music semantics; decoder workers feed bounded PCM rings.
- Rights authorization records bind an immutable project tree hash, export-spec hash, transitive contribution closure, requestor/trace, rights/policy versions, obligations, and expiry. The rights implementation owns the non-serializable runtime capability; adapters only receive scoped output sinks after the gate. Every route rechecks freshness before publication.
- Interchange maps each selected semantic element to exactly one disposition: exact, approximated, flattened, omitted, or preserved opaque. Counts must reconcile and a missing classification is failure.

Concrete schemas live in the `amp-types` and `amp-domain` source crates and are indexed in `team/interface-registry.md`.

## Implementation waves

### Wave 1 — portable core

Deliver shared types, canonical serializer/tree hash, Project/Sequence/Track/Clip/Asset, validated atomic command groups, compensating undo/redo, SQLite migration 1, SHA-256 CAS, portability validation, and a conformance CLI.

Exit evidence:

- exact canonical golden bytes/hash;
- invalid command has no effect/log record;
- apply/undo and undo/redo hash laws;
- replay equals materialized state;
- CAS duplicate/corruption/failure cases;
- save/reopen and local-hint exclusion.

### Wave 2 — graph, WAV, and RT harness

Deliver the standard-library C++20 graph/render kernel, move/trim/split/fade/crossfade/gain semantics, WAV reader/writer sufficient for owned fixtures, deterministic peaks, null/offline clocks, RT allocator/lock/I/O traps, and CoreAudio/WASAPI adapter contracts/skeletons.

Exit evidence:

- impulse/tone sample timing and split equivalence;
- repeat WAV byte hash;
- block-boundary invariance;
- no callback allocation/lock/I/O/logging in the instrumented harness;
- native CoreAudio runtime only when real device evidence exists.

Compressed FLAC/MP3 dependencies remain behind the approved license/dependency gate.

### Wave 3 — mock/trust/interchange

Deliver immutable prompt revisions/recipes, provider descriptor and job state machine, deterministic no-network local mock, transitive provenance, rights decisions/export capability, manifest, Type-1 SMF fixture writer, stems/DAWproject adapter skeletons, and complete `InterchangeReport` validation.

Exit evidence:

- repeated mock output hash and one-group undo;
- missing/expired/revoked rights block every route;
- authorization invalidates on snapshot/rights change;
- obligations materialize in manifest;
- all interchange item counts reconcile and unsupported semantics are explicit.

### Wave 4 — desktop and media completion

After shell and codec ADRs are accepted, deliver project/create/open/import, browser/metadata/waveform, timeline, transport, edit/undo/redo, Prompt Lab mock flow, rights/provenance inspector, export/reports, keyboard routes, accessible names, focus, non-color states, scaling, and job/error/cancel states.

Exit evidence:

- every visible control dispatches a real command/operation;
- producer golden flow works offline;
- independent audible seam review;
- UI accessibility and high-DPI checks;
- no fake provider, interchange, or release state.

### Wave 5 — platform and release evidence

Build macOS x86_64/arm64, universal2, and Windows x64; recursively audit slices/minimum OS/imports; package offline; sign/notarize where credentials exist; run clean-machine workflows and cross-platform hash/render tests.

Current host is an exact Monterey 12.7.6 Intel runtime lab, not the preferred modern build host. Apple Silicon/Windows runtime systems, signing identities, and a desktop/codec license choice remain genuine release blockers.

## Test and review policy

- Implementers run format, lint/static analysis, unit, negative, and scoped integration tests.
- AG-08 independently reruns each wave and at least one failure path.
- AG-01 independently reviews edit semantics and audible seams.
- AG-02 reviews callback call graph and render behavior; AG-03 reviews binary/deployment evidence.
- AG-07 reviews export bypass/TOCTOU, rights, secrets, egress, and provenance wording.
- AG-10 reviews every interchange report and validator result.
- Evidence labels remain `implemented_tested`, `implemented_unverified`, `compiled_only`, `designed`, `planned`, or `blocked` as applicable.

## Known blockers that do not prevent Wave 1

- Desktop shell distribution/license choice and benchmark.
- LGPL/MPL media dependency acceptance for MP3/FLAC metadata/SRC.
- Full Xcode 15.4+ build host and Apple Silicon/Windows runtime labs.
- Developer ID/notarization and Authenticode credentials.
- Defensible cross-platform render tolerance, supported load, 8-hour reliability, and producer time-saving measurements; these require implemented artifacts and runtime studies.
