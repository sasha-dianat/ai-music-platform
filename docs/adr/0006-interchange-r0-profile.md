# ADR-0006: R0 Interchange Profile and Loss Accounting

- Status: accepted for R0 interfaces
- Date: 2026-08-05
- Requirements: DEC-015, DEC-029, INV-014, FR-660, FR-661, FR-664, FR-666, FR-681, FR-682

## Decision

Canonical project semantics remain independent of DAWproject, MIDI, RIFF/BWF/RF64, ZIP, and vendor types. Adapters operate on immutable snapshots and produce proposed import command groups or derived export artifacts.

Every selected semantic element receives exactly one terminal disposition: `exact`, `approximated`, `flattened`, `omitted`, or `preserved_opaque`. The application derives an `InterchangeSelection` from the immutable source snapshot before adapter execution. Reports must match that independent identity set, count, and domain-separated canonical selection hash exactly. Reports include stable reason/severity codes, target references, validator findings, output hashes, and reconciled summary counts. Unclassified elements, unknown disposition values, missing reports, or validator blockers fail the operation.

R0 profiles are:

- a minimal DAWproject structured skeleton only after its exact official specification/profile and validator are pinned;
- deterministic Type-1 SMF from a self-authored non-empty note/tempo conformance fixture, explicitly not full project MIDI authoring/interchange; successful MIDI reports require non-empty output hashes and a passed, version-identified validator result bound to every output hash;
- aligned WAV stems with a deterministic manifest; BWF/RF64 features are reported according to actual implemented support.

Rights authorization is upstream. `InterchangeReport` describes fidelity, not permission, ownership, or truth. A skeleton can report success only for real emitted/validated data inside its declared profile; empty placeholders and silent loss are forbidden.
