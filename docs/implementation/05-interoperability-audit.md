# Interoperability Audit

Status: audit complete; implementation evidence absent
Owner role: AG-10 Interoperability and Ecosystem
Review request: AG-00 synthesis, with AG-04/AG-07/AG-08 review before interface freeze
Repository basis: blueprint-only inspection on 2026-08-05

## Evidence vocabulary

This report uses the release labels required by the master prompt:

- `verified`: reproducible test or runtime evidence exists.
- `compiled_not_runtime_tested`: a target compiled, but no qualifying runtime evidence exists.
- `unsupported`: intentionally outside the declared contract.
- `planned`: specified or recommended, with no implementation evidence.

The handbook maturity tags are cited only when quoting source intent. They are not implementation evidence. At audit time every interoperability capability is `planned`: the repository contains three authoritative blueprint files and no source, fixtures, dependency lock, tests, CI, binaries, or runtime results. It is not a Git repository, so revision provenance is also unavailable.

## Executive finding

The blueprint establishes the right governing rule—canonical state is richer than any interchange format and all loss is explicit—but it does not freeze an adapter ABI, an `InterchangeReport` schema, a portable package layout, target standard versions, or conformance tooling. Those omissions are pre-implementation blockers because independently developed adapters could otherwise disagree about time, identity, loss severity, opaque preservation, and success.

The R0 boundary should be a narrow, versioned skeleton for DAWproject, Standard MIDI Files, and consolidated WAV/BWF/RF64 stems. A skeleton means real capability negotiation, deterministic validation and report generation over a minimal declared subset; it does not mean placeholder buttons or a success result with an empty file. AAF/OMF, ARA, Link, OSC, proprietary DJ databases, MusicXML, ADM BWF, and plugin-state translation remain outside R0. The adapter ABI must be extensible enough to add them without changing canonical project semantics.

## Requirement traceability

| Audit ID | Governing requirements | Audited obligation | Current evidence | Gate |
|---|---|---|---|---|
| INT-001 | `INV-014`, `DEC-029`, `FR-681`, `FR-682` | Every operation classifies every selected semantic element as exact, approximated, flattened, omitted, or opaque-preserved. | `planned` | No adapter success without a complete report. |
| INT-002 | `FR-660`, `DEC-015`, `AS-016` | DAWproject is the primary open structured DAW target. | `planned` | Pin a specification/version and pass schema/package validation. |
| INT-003 | `FR-100`, `FR-661`, `FR-122` | MIDI 1.0 file exchange preserves supported musical events and reports sample/tick conversion. | `planned` | Golden round trips and boundary tests pass. |
| INT-004 | `FR-006`, `FR-258`, `FR-259`, `FR-664`, `FR-666` | WAV/BWF/RF64 and consolidated stems carry aligned audio plus declared metadata. | `planned` | Independent header/audio validation and stem alignment pass. |
| INT-005 | `FR-680`, `INV-011`, `AS-004` | Unknown or unavailable plugin/device state survives as an opaque bypass placeholder. | `planned` | Round-trip preservation fixture passes. |
| INT-006 | `FR-685`, `FR-743`, `FR-749`, `FR-750`, `FR-752` | Adapters are versioned plugins with capability negotiation and a conformance suite. | `planned` | ABI/API v1 is frozen before adapter work. |
| INT-007 | `DEC-021`, `INV-009`, `NFR-022`, `AS-002` | Project/interchange identity never depends on an absolute or platform path. | `planned` | Cross-platform semantic hash fixture passes. |
| INT-008 | `FR-262`, `FR-263`, `FR-265`, `INV-008` | Delivery validation and manifest remain separate from, but linked to, interchange reporting and export authorization. | `planned` | An adapter cannot bypass the rights/export gate. |
| INT-009 | `NFR-018`, `NFR-024`, `NFR-038`, `INV-006`, `INV-010` | Imported semantics use frozen canonical types and deterministic serialization. | `planned` | Canonical v1 dependency is frozen first. |
| INT-010 | `NFR-026`, section 28 source baseline | Standards, libraries, minimum OS, architecture and redistribution terms are pinned and audited. | `planned` | Unknown version/license/OS data blocks release claims. |
| INT-011 | `FR-010`, `FR-012`, `FR-016`, `AS-002`, `AS-003` | Collected projects and archives relink by content identity and expose missing media. | `planned` | Portability/fault fixtures pass offline. |
| INT-012 | `NFR-037`, `INV-019`, `PM-016` | Compile results and runtime compatibility are reported separately. | `planned` | Runtime evidence record is mandatory for support. |

## Adapter boundary proposed for interface freeze

The canonical model must not import DAWproject, MIDI, RIFF, BWF, ZIP, OS-path, or vendor SDK types. `InterchangeService` owns orchestration; format adapters depend on a read-only canonical snapshot and return proposed commands or derived artifacts. Imports must not mutate a project directly.

Minimum v1 operations:

```text
probe(input) -> FormatIdentity + AdapterCapabilities
plan_import(input, policy) -> ImportPlan + InterchangeReport
apply_import(plan) -> validated CommandGroup + InterchangeReport
plan_export(snapshot, selection, target_profile) -> ExportPlan + InterchangeReport
write_export(plan, sink) -> ArtifactSet + InterchangeReport
validate(artifact_set, target_profile) -> ValidationFindings + InterchangeReport
```

Boundary rules:

1. `plan_*` is deterministic for identical canonical input, adapter version, target profile, and policy.
2. Import application returns one validated, atomic, reversible command group (`INV-004`, `INV-012`, `DEC-034`).
3. Export receives an immutable project snapshot identified by semantic tree hash. It has no database write capability.
4. Blob input/output is streamed through bounded readers/writers; adapters receive no ambient filesystem authority.
5. Paths in external containers are normalized, relative, traversal-safe locators. They never become asset identity.
6. `AdapterCapabilities` declares direction, format/version range, semantic feature IDs, limits, determinism, opaque round-trip support, and external validator identity.
7. Unknown extensions are rejected or retained in a namespaced opaque blob; they are never silently interpreted.
8. Reports are emitted for failed, cancelled, and partially written operations as well as success.
9. A write is not reported successful until the artifact is atomically finalized and independently validated.
10. Rights authorization and `ExportManifest` are upstream gates. `InterchangeReport` describes fidelity, not permission or truth.

The ABI should exchange stable serialized messages across an out-of-process boundary even if R0 ships adapters in-process. Capability negotiation and adapter-version pinning avoid binding future ARA, AAF, Link, OSC, and DJ adapters to desktop implementation types.

## `InterchangeReport` loss-accounting contract

The report is a first-class artifact (`D-047`), not a diagnostic string. Freeze a schema with at least:

```yaml
report_id: uuid
schema_version: 1
operation: import|export|validate
status: succeeded|succeeded_with_warnings|failed|cancelled
format:
  id: stable-format-id
  specification_version: pinned-version
adapter:
  id: stable-adapter-id
  version: exact-version
source:
  semantic_tree_hash: optional-sha256
  artifact_hashes: [sha256]
target_profile: stable-profile-id
items:
  - item_id: uuid
    source_path: stable-semantic-path
    feature_id: stable-feature-id
    disposition: exact|approximated|flattened|omitted|preserved_opaque
    reason_code: stable-code
    severity: info|warning|error|blocker
    target_refs: [stable-external-ref]
    details: structured-values
    opaque_asset_ref: optional-cas-ref
summary:
  exact: integer
  approximated: integer
  flattened: integer
  omitted: integer
  preserved_opaque: integer
validator_findings: []
output_artifact_hashes: [sha256]
```

Required semantics:

- `exact`: the declared semantic feature is representable within the pinned target profile and round-trips within its defined equivalence rule.
- `approximated`: the result remains editable but a declared semantic or numeric tolerance changes. The report includes the algorithm, tolerance and affected range.
- `flattened`: editable source structure is rendered into a less editable representation. The output asset and renderer settings are identified.
- `omitted`: no target representation or preserved payload exists. A non-empty reason and user mitigation are mandatory.
- `preserved_opaque`: original bytes and namespace/version are retained for possible round trip but are not understood or executed. This is not equivalent to exact representation.

Every element selected for transfer must produce exactly one terminal disposition. Summary counts must equal item counts. An unclassified feature, unknown enum, validator error, or missing report is failure. User-facing summaries may aggregate items, but must retain the complete machine-readable report. Report ordering must be deterministic. Operational timestamps and local output paths must be outside the semantic projection used for repeatability comparisons.

Recommended stable reason codes include `TARGET_UNSUPPORTED`, `TARGET_LIMIT_EXCEEDED`, `TIMEBASE_QUANTIZED`, `PARAMETER_MAPPING_APPROXIMATE`, `ROUTING_FLATTENED`, `PLUGIN_UNAVAILABLE`, `UNKNOWN_EXTENSION_PRESERVED`, `MEDIA_MISSING`, `POLICY_BLOCKED`, and `VALIDATION_FAILED`. Free-form reasons alone are not testable.

## R0 format boundaries

### DAWproject skeleton

R0 should support only a declared profile, for example basic project metadata, sequences, audio tracks, audio clips, simple note clips, tempo/time-signature data, gain/pan, and a minimal automation subset that the pinned standard actually supports. The final subset must be derived from the pinned official specification and fixtures; this report does not assert a current standard version.

Rules:

- Validate container structure and XML/schema before import and after export.
- Treat the container as untrusted: reject absolute paths, `..` traversal, link escapes, duplicate normalized names, decompression bombs, excessive nesting, and declared/actual size mismatch.
- Map canonical logical UUIDs to stable external IDs without using filenames as identity.
- Content files are checked against CAS hashes; duplicate audio references remain duplicate references, not duplicate canonical assets.
- Unsupported devices/plugins retain namespaced opaque state only where the target format and policy permit. Never instantiate unknown state during parsing.
- Routing, automation curves, channel layouts, time domains, devices, and plugin state each receive separate report items; a track-level `exact` result must not hide child loss.
- A DAWproject export that contains only a flattened mix is a stems/audio export, not a successful structured DAWproject export, unless every flattening is explicitly reported and the chosen profile permits it.

### Standard MIDI File skeleton

R0 interchange is file import/export, not realtime device I/O, MIDI 2.0/UMP, MIDI-CI, MPE fidelity, or sync. Support should be profile-driven (SMF type, division mode, channel messages, tempo/time-signature/key/meta events) and version-pinned to the official specification.

Canonical timing remains integer samples plus sample rate. MIDI tick conversion must use checked rational arithmetic and a declared tempo-map snapshot. The report records PPQ/SMPTE division, rounding policy, maximum timing error in samples/ticks, clipped values, unsupported events, and note pairing repairs. Running status, malformed variable-length quantities, event-length overflow, overlapping notes, tempo zero, truncated tracks, and adversarial event counts require negative tests.

Imported SysEx, sequencer-specific meta events, MPE expression, MIDI 2.0 data, and unknown chunks are either policy-approved opaque payloads or explicit omissions. Opaque payloads are never executed or sent to hardware during import. Export ordering for simultaneous events must be deterministic and musically safe (for example, note-off ordering rules must be specified and tested).

### WAV, BWF, RF64 and consolidated stems skeleton

R0 stems are rendered audio files sharing a declared origin, duration, sample rate, bit depth/sample format and channel-layout convention, plus a deterministic manifest and `InterchangeReport`. A filename is presentation only; manifest IDs and content hashes are identity.

Rules:

- WAV/RF64 selection is based on computed container limits; files that exceed RIFF size constraints require RF64 rather than overflow or truncation.
- Validate RIFF/RF64 chunk sizes, `ds64`, padding, format/channel metadata, frame count and final content hash with an independent reader.
- BWF export declares which metadata fields are supported, including time reference/origin, and reports omitted or normalized metadata field-by-field. Unknown chunks are preserved only when byte-safe and policy-approved.
- All stems start at the same project sample origin or carry an explicit per-file BWF time reference. Alignment is checked at sample precision.
- The stem manifest records project tree hash, render profile, sample rate, format, channel layout, start sample, frame count, asset hash and semantic source for every file.
- Missing sources, muted/solo policy, pre/post-fader choice, tails, normalization, dither, loudness processing and bus inclusion are explicit render-profile fields.
- Audio equivalence uses a declared tolerance where floating-point render identity is not promised. Metadata equivalence is tested separately from sample equivalence.

## Portable project and relink boundary

A collected project package should contain a versioned canonical manifest, semantic state or snapshot/log references, required CAS blobs (or an explicit thin-package omission list), and integrity metadata. It must not contain a required absolute path. Local source locations, recent export folders, drive letters, volume names and file-dialog state are optional device-local hints excluded from semantic hashes and portable archives by default.

Package and adapter tests must cover:

- macOS decomposed/composed Unicode names, case-only collisions, non-Latin text and spaces;
- Windows reserved names, drive letters, separators, case folding and long-path behavior;
- duplicate content under different source names;
- missing/removable media and deterministic relink by SHA-256;
- unknown plugin/provider/adapter state preserved as placeholders;
- offline open, validate, edit, save and export;
- copy between macOS and Windows without semantic hash drift.

Extraction uses an internal safe name mapping; the mapping must not alter logical identity. A portability check reports missing blobs, corrupt hashes, unsupported optional systems, case collisions, unsafe paths, unknown schema versions and required disk space before mutation.

## Verification strategy

### Golden and round-trip fixtures

Create small, legally usable, hand-inspectable fixtures for each pinned profile. Store source, expected canonical semantic projection, expected serialized report, expected external validation result and hashes. Required cases:

1. DAWproject basic audio arrangement with tempo, clips and one supported automation lane.
2. DAWproject with nested routing, unsupported device, unknown extension and missing media.
3. MIDI tempo changes, time signatures, simultaneous events, boundary values and Unicode metadata.
4. MIDI malformed/truncated/adversarial corpus.
5. WAV PCM/float mono/stereo/multichannel boundaries; BWF metadata; RF64 size/header fixture.
6. Aligned stems with silence, tails, different channel layouts and a known transient at a shared sample.
7. Portable package produced on each supported OS and reopened on the other.

Round-trip assertions are semantic and profile-specific: `canonical -> external -> canonical` must preserve every `exact` item; approximated items must stay within declared tolerance; opaque-preserved bytes must match exactly; omitted/flattened items must remain explicit. Byte equality is required only where the target profile promises it.

### Property and fuzz tests

- Permuting canonical entity insertion order does not change adapter output ordering or report semantics.
- Every selected element receives exactly one disposition; counts always reconcile.
- Serialization/deserialization of reports is canonical and idempotent.
- Sample↔tick conversion is monotonic, overflow-safe and bounded by its declared error.
- Random valid MIDI event streams never panic, hang, or create out-of-range sample positions.
- Fuzz DAWproject/XML/ZIP, MIDI chunk/event parsing, RIFF/RF64 chunks, manifests and opaque payloads with bounded CPU/memory/file output.
- Metamorphic mutations (unknown field, chunk reorder, whitespace, equivalent Unicode input) retain or intentionally change semantics according to the pinned profile.

### Fault injection

- Cancel, disk-full, permission loss, destination disconnect and process termination at every export phase.
- Corrupt source/CAS hash, truncated input, read error and missing asset during planning and writing.
- Validator unavailable or returns conflicting result.
- Adapter crash/time-out and oversized output.

No fault may corrupt the source project, command log or existing destination. Partial files use unique staging names and are atomically promoted; cleanup is recoverable and independently tested.

## CI and runtime evidence gates

| Job/evidence | Required result | Current status |
|---|---|---|
| Canonical serializer/tree hash prerequisite | Golden bytes and tree hash agree across macOS x86_64, macOS arm64 and Windows x64. | `planned` |
| Adapter unit/conformance | Each declared format/profile passes positive and negative official/owned fixtures. | `planned` |
| Round-trip/loss accounting | Exact/approximate/flat/omit/opaque assertions and deterministic reports pass. | `planned` |
| Parser fuzz/sanitizers | Seed corpus plus bounded fuzz run has no crash, hang, OOB access or unbounded expansion. | `planned` |
| Stem render comparison | Alignment, length, headers, hashes and numerical tolerance pass on both OS families. | `planned` |
| Portability | Collected package crosses Monterey Intel, Apple Silicon and Windows 11 without semantic drift. | `planned` |
| Runtime standard validators | Exact validator version, command, input/output hashes and result recorded. | `planned` |
| Clean-machine/offline | Import/export/validate succeeds with network disabled and only packaged dependencies. | `planned` |

Each evidence record must include `artifact_hash`, signature where applicable, OS build, hardware, adapter and standard/profile versions, test-suite version, exact command, result and limitations. A CI compile can only yield `compiled_not_runtime_tested`; Monterey Intel, native Apple Silicon and Windows 11 support require physical/runtime evidence.

## Assumptions

- R0 means a minimal real interoperability profile, not full `FR-660`/`FR-661`/`FR-664` feature coverage.
- Official/public specifications and legally redistributable validators/fixtures will be selected before implementation.
- Canonical sample-time, serializer, project graph, asset reference, command and rights/export contracts are frozen by their owning roles before adapters consume them.
- Opaque preservation is allowed only for non-secret, policy-approved bytes and carries size/type limits.
- Interchange reports are retained with project/export provenance, while machine-local paths and operational timestamps are excluded from semantic hashes.

## Vetoes and blockers

- `INTEROP-VETO INT-V01 — ACTIVE`: No adapter may return success until `InterchangeReport` v1, disposition completeness, severity rules and failure behavior are frozen.
- `INTEROP-VETO INT-V02 — ACTIVE`: No DAWproject/MIDI/BWF compatibility claim until the exact specification/profile, dependency versions, licenses and independent validators are recorded.
- `INTEROP-VETO INT-V03 — ACTIVE`: Any silent drop, unclassified selected element, catch-all “unsupported” string, or flattened result presented as exact blocks integration (`INV-014`, `FR-682`).
- `DATA-VETO INT-V04 — ACTIVE`: Adapter implementation must wait for canonical UUID/hash/sample-time/serializer/tree-hash and project package contracts; otherwise cross-platform equivalence is untestable.
- `SEC-VETO INT-V05 — ACTIVE`: Archive/XML/MIDI/RIFF parsing and opaque data handling require bounded untrusted-input rules; unknown device/SysEx state must never execute on import.
- `QA-VETO INT-V06 — ACTIVE`: There are no fixtures, tests, CI or runtime results. All interoperability and portability support claims remain `planned`.
- `PORT-VETO INT-V07 — ACTIVE`: Monterey Intel, Apple Silicon and Windows runtime validation cannot be replaced by compilation.

These vetoes are release/integration gates, not a request to broaden R0. They clear through frozen interfaces and reproducible evidence, not prose approval.
