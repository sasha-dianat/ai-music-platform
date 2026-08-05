# ADR-0005: Rights, Export Authorization, and Provenance

- Status: accepted for R0 interfaces
- Date: 2026-08-05
- Requirements: INV-003, INV-007, INV-008, DEC-026, SEC-006, SEC-011 through SEC-016, SEC-027, FR-352, FR-488

## Decision

`RightsRecord` represents composition, recording, voice, and style independently. A right binds a subject/contribution, permitted actions, commercial scope, territory, effective/expiry times, attribution/obligations, provider restrictions, evidence hash/status, and revocation state. A hash or self-declaration is never described as proof of ownership or clearance.

Policy returns `ALLOW`, `ALLOW_WITH_OBLIGATIONS`, `DENY`, or `REVIEW`. `REVIEW` is fail-closed for the requested checkpoint. Missing, expired, revoked, or incomplete mandatory rights block export. A non-expired self-declaration may allow only a private local export with visible unverified obligations; commercial/distribution actions require the policy-defined stronger evidence. R0 exposes no voice/style generation capability.

One application-level export gate covers WAV, stems, MIDI, DAWproject, CLI, UI, render queue, and collection/package routes. Shared contracts persist an `ExportAuthorizationRecord` bound to the project tree hash, export-spec hash, transitive contribution/asset closure, rights/policy versions, obligations, requestor, trace, and expiry. The rights implementation wraps a validated record in a non-serializable opaque runtime `AuthorizedExport`; that type is not part of shared schemas. Adapters receive no ambient filesystem authority and can only write to a scoped sink opened by the export service after authorization. Publication rechecks snapshot and decision freshness after staging/validation.

`ProvenanceNode` records exact parent hashes, source ranges, operation/algorithm, canonical recipe/provider/mock metadata, secret-redacted payload hash, policy/right versions, and output hash. `ExportManifest` carries references and claims, not credentials, raw evidence, local paths, or unnecessary prompts. Provenance is exact application lineage; it does not prove external truth.

The initial slice performs no physical CAS garbage collection and makes no erasure claim.
