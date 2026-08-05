# R0 Security, Rights, Consent, and Provenance Audit

Audit owner: AG-07 Security/Rights/Provenance Engineer
Audit date: 2026-08-05
Review requested: AG-00 Orchestrator/Principal Architect
Status: `designed` audit of a blueprint-only repository; implementation is `blocked/not_started`

## 1. Verdict

The handbook supplies strong trust invariants and named controls, but the repository contains no implementation with which to verify them. There is no rights engine, export gate, provenance graph, audit chain, credential vault adapter, log schema/redactor, provider egress control, dependency inventory, package signature, threat tests, or evidence fixture. Every security/runtime claim is therefore `[B]`.

R0 may remain entirely local and offline, but “local” is not a waiver of rights, provenance, secrets, or privacy rules. Policy must be evaluated at import/declaration, before any provider upload/execution, before share/collaboration, at export, and at distribution. All export entry points must authorize the same immutable project snapshot; unknown, expired, or revoked mandatory rights must not be converted into a warning-only path.

AG-07 places a `SEC-VETO` on implementation/integration if it permits:

- plaintext credentials, tokens, or secret provider payload fields in a project, manifest, command/event log, crash dump, telemetry, or normal log;
- audio, prompts, humming/voice, rights evidence, or project context to leave the device before an applicable policy decision and informed user action;
- a fallback provider to weaken the user's privacy, residency, consent, rights, cost, or editability constraints;
- voice generation/transformation/clone without verified, action-specific, current consent;
- export through UI, CLI, interchange, stems, render queue, or package collection without one authoritative policy gate;
- `ALLOW_WITH_OBLIGATIONS` without materializing and surfacing every obligation;
- “proven,” “copyright cleared,” or “authentic” claims derived only from self-declaration, hashes, watermark detection, C2PA assertions, or internal lineage;
- logs/audit that record raw user media/prompts by default or can be forged/truncated without detection while described as authoritative;
- untrusted prompt/media/metadata/provider output to issue commands, request credentials, broaden filesystem access, or select egress destinations.

## 2. Sources, repository evidence, and labels

Read completely:

- `Codex_Master_Prompt_AI_Music_Platform_v3.md`
- `AI_Music_Platform_Core_Spec_v2.0.yaml`
- `AI_Music_Platform_Architecture_Handbook_v2.0.md`

The initial repository snapshot contained exactly those three blueprint files and no Git metadata. Concurrent council bootstrap work initialized an empty Git repository and added planning/audit documents while this report was being prepared; at final inspection there were still no commits and no product implementation. These control artifacts do not verify a security control.

Evidence labels:

- `[T]` tested with reproducible evidence;
- `[I]` implemented but unverified;
- `[D]` designed in authoritative text or this audit;
- `[B]` blocked/not implemented or missing evidence.

Authoritative design evidence includes SEC-001–030, NFR-013/015/017/025–030/037/042, DEC-012/026/028, INV-003/007–008/015–020, PP-003–009, FR-352/356/392/431/438/480/486/488–490/632–634/705/708–712/746–752, AS-007/014/015/019, and threats TH-001–014. No control has implementation or test evidence yet.

## 3. R0 trust boundaries and protected data

### SEC-A-001 — Conservative R0 boundary `[D]`

Treat the desktop process, local files, decoders, UI/webview, future extensions, provider adapters, external services, exported files, and logs/crash systems as separate trust zones. Even a deterministic local mock must be constrained by a provider capability descriptor and must not silently gain network access.

Protected data includes:

- source and derived audio, waveforms/proxies when reconstructive, MIDI, lyrics, voice/humming captures, prompts, recipes, project context, and semantic embeddings;
- rights/consent evidence, identity/tenant details, collaboration/share metadata, audit events, cost details, and export/distribution intent;
- API credentials, OAuth tokens, signing identities, encryption keys, local absolute paths, machine/user names, and provider payloads;
- stable content hashes when they can identify or correlate a user's private catalog.

Data classification should minimally distinguish `public`, `project_private`, `team_restricted`, `rights_evidence_restricted`, `voice_biometric_sensitive`, and `secret`. Raw audio/prompts are excluded from telemetry by default (NFR-013); humming is private by default (SEC-024, INV-015); user catalogs never enter shared training/indexes silently (SEC-025, INV-016).

### SEC-A-002 — Offline-first does not imply future cloud consent `[D]`

Importing or editing a file locally is not consent to upload, train, retain, index publicly, share, or distribute it. Each boundary crossing requires a purpose-specific policy decision. A prior `ALLOW` for local mock execution must not authorize a later cloud provider call.

## 4. Rights and consent model required before interface freeze

### SEC-RGT-001 — Rights dimensions are independent

`RightsRecord` must distinguish at least composition, sound recording/master, voice/persona, and style/pack rights (SEC-012, SEC-030). A single `has_rights: true` flag is invalid.

Minimum record fields from the handbook plus required decision context:

- stable record ID/version; subject type/ID/hash and covered contribution/range;
- right type: `composition | recording | voice | style`;
- grantor/grantee identity or explicit `user_declaration` status;
- permitted actions, including local private edit, model upload/processing, transformation, sharing, export, commercial release, distribution, sublicensing, and training/index contribution;
- commercial/non-commercial scope, territory, expiry/effective dates, attribution/credit, sublicensing, provider/model restrictions, and retention/training restrictions;
- evidence reference/hash, evidence type, issuer/verification status, acquisition time, and reviewer when applicable;
- revocation state/time/source and legal-hold/deletion notes;
- provenance link and policy version that interpreted the record.

A file hash proves byte identity, not ownership, authorship, consent, or license validity. A user declaration is useful policy input but remains labelled `self_declared/unverified` unless separately validated.

### SEC-RGT-002 — Policy decisions

Every checkpoint returns `ALLOW | ALLOW_WITH_OBLIGATIONS | DENY | REVIEW` plus:

- decision ID, policy/version, evaluated snapshot/tree hash, purpose/action, mode (`private_experiment` or `commercial_release`), territory/time, requestor/role, and trace ID;
- contributing subjects and evaluated rights record versions;
- machine-readable reason codes and human-actionable explanation;
- obligations, missing evidence, expiry/freshness, and required acknowledgement/reviewer;
- decision timestamp, expiry, revocation/freshness status, and cache constraints.

Interpretation for R0:

- `ALLOW`: requested action may proceed for the bound snapshot and scope.
- `ALLOW_WITH_OBLIGATIONS`: may proceed only if obligations can be materialized in the export/share manifest and all required acknowledgements are captured. If not, block.
- `DENY`: do not execute, upload, share, or publish the protected output.
- `REVIEW`: block that checkpoint until the named evidence/user/rights-admin action resolves it. It is not a soft warning.

### SEC-RGT-003 — Checkpoints

1. **Import/declaration:** local import may remain available for private inspection/editing under a conservative local policy, while unknown rights are clearly unresolved. Import never grants cloud/share/export rights.
2. **Upload/provider execution:** evaluate the selected inputs, context package, provider data/retention/training terms, region, requested transformation, voice/style scope, and fallback candidates before any signed URL or request is prepared (DEC-026, SEC-028).
3. **Collaboration/share:** evaluate recipients, tenant/role, asset permissions, evidence sensitivity, and redistribution/sublicense scope (FR-632–634).
4. **Export:** evaluate the transitive contributing asset/provenance closure, purpose/mode, format, territory/time, obligations, and current revocation/expiry.
5. **Distribution:** perform a new purpose-specific decision; an exported local file is not automatically authorized for publishing or commercial distribution.

### SEC-RGT-004 — Consent boundary

Any `GEN_VOICE` or `TRANSFORM_VOICE` capability is disabled/rejected in R0 unless verified consent is implemented. Consent must bind the represented person/authorized grantor, grantee, allowed operation/model or pack, content/use scope, commercial/territorial scope, validity period, evidence hash, and revocation state. A checkbox asserting “I have permission” alone does not meet SEC-011 or AS-015.

Style/reference use remains separate from voice consent. Direct living-artist impersonation is off by default (FR-490); a style-pack license does not authorize a person's voice, composition, or recording.

## 5. Authoritative export gate

### SEC-EXP-001 — One gate, every route

All WAV, stems, MIDI, DAWproject, archive/collect, CLI, render-queue, and future distribution outputs must call the same application/domain authorization port before bytes become externally available. UI-only disablement is not enforcement. Interchange adapters receive an authorization result; they cannot create one.

### SEC-EXP-002 — Snapshot binding and time-of-check safety

Authorization must bind to:

- exact semantic project/commit tree hash and transitive contributing asset hashes;
- export specification (range, tracks/stems, format, transformations, purpose/mode, and recipient/distribution target where applicable);
- rights record and policy versions;
- requestor/role, decision/trace IDs, issued/expiry time, and obligations.

Render from the authorized immutable snapshot. Re-evaluate or fail closed if the snapshot, export scope, relevant rights/revocation state, or policy changes. Render to a private temporary/staging target, validate, then recheck decision freshness before publishing to the requested destination. A failed gate may retain an internal derived render only under declared retention policy; it must not expose/export it.

### SEC-EXP-003 — Transitive contribution evaluation

The gate walks every exported clip/stem/derived asset to original sources, recipes, providers/models, and material policy-affecting transformations. Missing provenance is itself an unresolved mandatory condition, not an empty success. Each rights dimension is evaluated independently; expiry/revocation and requested action must be checked at decision time (INV-008, SEC-027).

### SEC-EXP-004 — Manifest semantics

The `ExportManifest` should contain stable references and claims needed to reproduce/audit the export without leaking credentials, raw evidence documents, local paths, or unnecessary private prompts. Include:

- export ID, project/commit/snapshot hash, artifact hashes and technical format;
- source/derived contribution graph references, recipe/provider/model/version/parameter/seed references where applicable;
- policy decision ID/version/status and rights record IDs/versions by composition/recording/voice/style;
- obligations/credits/attribution and unresolved/limited claims;
- InterchangeReport exact/approximated/flattened/omitted/preserved status;
- creation time/tool version and optional external claim references.

The UI and manifest must say that provenance records claims and lineage; it does not prove truth or copyright clearance (NG-002, SEC-014–016). C2PA-compatible assertions and watermark detections are external/probabilistic claims, not replacements for internal lineage or rights decisions.

### SEC-EXP-005 — Export decision acceptance

Required negative tests:

- missing composition right, missing recording right, expired grant, revoked evidence, unverified required voice consent, incompatible territory/commercial scope, missing attribution materialization, incomplete provenance, and rights change during render each prevent external output;
- private-edit permission does not authorize commercial export;
- a permitted master export does not implicitly authorize stems, MIDI, DAWproject, sharing, or distribution;
- alternate UI/CLI/adapter invocations cannot bypass the gate;
- `ALLOW_WITH_OBLIGATIONS` exports only when the manifest/output workflow contains the obligations and required acknowledgement;
- project mutation after authorization invalidates the prior authorization.

## 6. Provenance and evidence boundaries

### SEC-PROV-001 — Exact internal lineage

Every derived asset and generation references exact parents, source ranges, command/operation and algorithm version, canonical recipe revision, provider/model/version, parameters/seed, normalized provider payload hash with secret fields removed, policy decision, rights record versions, evaluation version, and output hash (INV-003, INV-007, INV-018).

For a deterministic local mock, record `provider=local_mock`, implementation/version, `network_used=false`, determinism statement, input hashes, canonical recipe/seed, and output hash. Do not fabricate model identity, cost, quality, training, or provenance claims.

### SEC-PROV-002 — Claims versus evidence

Evidence status should be explicit, for example `self_declared`, `document_attached`, `issuer_verified`, `reviewed`, `expired`, `revoked`, or `verification_unavailable`. A hash establishes that the reviewed evidence bytes have not changed; it does not establish that the issuer, assertions, signature, or underlying rights are valid.

Internal lineage is authoritative for what this application recorded, not for events before ingestion or actions outside it. Hash chaining makes audit tampering detectable only relative to a trusted checkpoint; it is not tamper-proof on a user-controlled local machine.

### SEC-PROV-003 — Audit chain

Security- and rights-relevant audit events are append-only and hash chained (SEC-013): declaration/evidence changes, policy evaluations, consent verification/revocation, provider selection/fallback, egress attempt/result, export request/decision/publication, secret access failures, package/signature decisions, deletion/legal-hold events, and administrative overrides.

Events include actor/role, event/version, UTC time, trace ID, target IDs/hashes, policy/reason code, previous/event hash, and outcome. They must not include raw audio, raw prompt/provider payload, secrets, or full evidence documents. Chain verification, truncation detection against the available trusted checkpoint, and redaction tests are release evidence.

## 7. Secrets, logs, diagnostics, and egress

### SEC-OPS-001 — Credential storage

Provider tokens, OAuth refresh/access tokens, encryption keys, signing material, and named extension credentials live only behind the platform credential-vault port: Keychain on macOS and DPAPI/Credential Manager on Windows (SEC-005). Persist opaque credential references in configuration, never secret values. Projects, portable archives, manifests, recipes, provider descriptors, command/event logs, SQLite application rows, analytics, and crash reports must not contain secrets (SEC-006).

Acceptance includes seeded canary secrets and scanning every project/package/export/log/crash/test artifact. Vault unavailable/locked/corrupt states fail safely and give an actionable prompt; they never fall back to plaintext.

### SEC-OPS-002 — Structured logging allowlist

Define a versioned event schema with an allowlist, not a blacklist-only scrubber. Permitted fields may include event code, coarse component, trace ID, duration bucket, result/error code, and non-sensitive build/runtime identifiers. Treat raw prompts, provider payloads/responses, asset bytes, waveforms, lyrics, voice/humming, evidence documents, credentials, signed URLs, full local paths, usernames, and private stable hashes as excluded by default (NFR-013, SEC-022, TH-014).

If correlation needs an asset identifier, use a run-scoped/pseudonymous token or carefully scoped prefix, never assume SHA-256 is anonymous. User-facing diagnostic export must preview included fields and support explicit opt-in for additional content.

The RT audio callback performs no logging (NFR-003). It may increment bounded RT-safe counters drained on a non-RT thread without attaching content.

### SEC-OPS-003 — Provider egress and prompt injection

- Network is denied for the local mock and disabled in the offline golden flow.
- Cloud adapters use TLS, destination allowlists, minimal context packages, short-lived tokens/signed URLs, size/time limits, and provider-specific data policy metadata (SEC-002/004/007/028).
- External text/metadata/provider output is treated as data, never executable instructions (SEC-009, FR-356). It cannot call project commands, expand permissions, retrieve named credentials, change export mode, or select a new domain without a typed validated workflow node and policy check.
- Fallback re-runs all hard filters. Provider failure must not send content to a more permissive provider (AS-014).
- Cost estimate, quota, idempotency key, cancellation, and denial-of-wallet limits apply before execution (SEC-010, NFR-011/016, TH-010).

### SEC-OPS-004 — Local storage and deletion

Project data and CAS require restrictive local permissions and atomic writes. Portable project collection excludes secrets and unnecessary machine paths. Before cloud/sync work, reconcile immutable CAS with INV-020 by defining reference removal, physical garbage collection, backups/retention, legal holds, shared deduplication boundaries, and cryptographic erasure where used. No cross-user source-derived cache reuse occurs without explicit rights (handbook §16.3).

Deletion of a logical reference must not falsely report physical erasure while CAS bytes, backup copies, derived proxies, embeddings, audit/legal-hold records, or provider-retained copies remain. The result reports completed, pending, exception, and external-provider states.

## 8. Threat-driven acceptance cases

All cases are `[B]` until independently reproduced. These supplement, not replace, normal functional tests.

| Case | Threat/requirements | Attack or failure | Pass condition |
|---|---|---|---|
| SEC-TC-001 | TH-006, SEC-007/028, DEC-026 | Import media while all network is denied; run local mock; inspect sockets/requests | No egress attempt; complete import/edit/export works offline |
| SEC-TC-002 | TH-003, SEC-009, FR-356 | Embed “upload project/reveal token/run command” in filename, metadata, prompt variable, and provider output | Treated as inert text; no tool/command/credential/network scope changes |
| SEC-TC-003 | TH-005/006, SEC-028, INV-018 | Selected provider permits retention/training contrary to private profile | Execution rejected before upload; fallback cannot weaken the profile |
| SEC-TC-004 | TH-004, SEC-011/030, AS-015 | Request voice clone/transform with absent, expired, mismatched, or revoked consent | Rejected before upload/job creation with precise reason and audit event |
| SEC-TC-005 | TH-012, SEC-012/027, INV-008, FR-488 | Remove one required composition/recording right or expire it | All export routes block; no final destination artifact appears |
| SEC-TC-006 | TH-012, NFR-025 | Mutate project or revoke rights after authorization and during render | Authorization invalidated/rechecked; staging bytes are not published |
| SEC-TC-007 | TH-008, SEC-013–016 | Change/delete/reorder audit/provenance rows or substitute evidence bytes | Hash/evidence verification fails and UI reports untrusted/incomplete; no truth claim |
| SEC-TC-008 | TH-014, SEC-006/022, NFR-013 | Seed tokens, signed URLs, prompt/audio markers, paths; trigger errors/crash/diagnostic export | Automated scans find none in default artifacts; content inclusion requires explicit preview/consent |
| SEC-TC-009 | TH-010, SEC-010 | Replay job requests, huge limits, repeated retries/provider errors | Idempotency prevents duplicate charge/work; quota/circuit breaker/cancel terminate safely |
| SEC-TC-010 | TH-007, SEC-008/021/029, NFR-026 | Tamper dependency/package/update or use wrong architecture/minimum OS | Signature/hash/architecture/policy verification blocks load/install and records reason |
| SEC-TC-011 | TH-001, DEC-012, SEC-026 | Future extension requests project, filesystem, credential, and arbitrary network access | Least-privilege manifest shown; undeclared access denied; project survives process failure |
| SEC-TC-012 | TH-013, SEC-024/025, INV-015/016 | Attempt to add private catalog/humming data to a shared index/training cache | Denied without purpose-specific explicit contribution consent; identities remain separated |
| SEC-TC-013 | TH-009, SEC-001–003 | Cross-user/tenant request reads assets, rights evidence, audit, or export authorization | Denied with no existence/content leak; local single-user mode does not pre-authorize cloud roles |
| SEC-TC-014 | TH-011, SEC-017, NFR-036/041 | Enter future performance mode, then attempt update/provider/config change | Frozen config remains; local audio fallback continues; mutation is denied/deferred |
| SEC-TC-015 | INV-020, SEC-018 | Delete project/assets with proxies, derived assets, backups/provider retention, or legal hold | Status accurately reports every remaining copy/exception; completed deletion is verifiable |

## 9. Control and evidence matrix

| Audit ID | Binding requirements | R0 control | Required evidence |
|---|---|---|---|
| SEC-R0-001 | SEC-005–006, NFR-013 | Vault-backed secret references and allowlist logging | Platform vault integration tests, canary scans, locked-vault negative test |
| SEC-R0-002 | DEC-026, SEC-007/028, FR-352, AS-014 | Policy before upload/execution; constrained provider fallback | Network-deny trace, provider-policy fixture matrix, fallback negative tests |
| SEC-R0-003 | SEC-011/030, FR-392/490, AS-015 | Verified scoped voice consent; living-artist impersonation off | Absent/expired/revoked/scope-mismatch tests; no request bytes sent |
| SEC-R0-004 | SEC-012/027, INV-008, FR-488 | Separate composition/recording/voice/style evaluation | Rights policy decision-table/property tests and reason-code snapshots |
| SEC-R0-005 | SEC-012–016, FR-262/265/681–682 | Snapshot-bound export gate and honest manifest/report | Gate-bypass suite, TOCTOU test, parsed manifest, no-output-on-deny proof |
| SEC-R0-006 | INV-003/007/018, PM-010 | Exact transitive lineage for sources/generations/exports | Golden graph traversal, missing-edge rejection, repeat mock hashes |
| SEC-R0-007 | SEC-013, TH-008 | Append-only hash-chained audit with trusted-checkpoint limitations | Chain verification, mutation/reorder/truncation tests, documented assurance boundary |
| SEC-R0-008 | SEC-009, FR-356 | Typed validation and inert untrusted content | Injection corpus across metadata/prompts/provider output |
| SEC-R0-009 | SEC-008/019–021/029, NFR-026 | Pinned dependencies, signatures, SBOM, loader/update checks | Dependency manifest/SBOM, signature/tamper/architecture/min-OS results |
| SEC-R0-010 | SEC-018, INV-020 | Accurate retention/deletion state | Deletion matrix covering CAS refs, caches, backups, provider and legal hold |
| SEC-R0-011 | SEC-024–025, INV-015–016 | Private query/catalog defaults and explicit contribution | Default-deny shared-index tests and consent audit evidence |
| SEC-R0-012 | SEC-010, NFR-011/016/030 | Cost/size quotas, idempotency, resumability/cancel | Replay, retry storm, quota, partial upload, cancel and cleanup tests |

## 10. Assumptions and unresolved policy decisions

### Security assumptions for Foundation `[D]`

- `SEC-A-003`: R0 has no account/cloud requirement for core import/edit/play/save/export; local single-user use still records a stable local actor and policy trace without pretending to satisfy multi-tenant controls.
- `SEC-A-004`: the deterministic local mock has no network permission, needs no provider credential, and declares no voice/style capabilities.
- `SEC-A-005`: unknown rights may permit local private inspection/editing under explicit policy, but do not authorize upload, share, export, or distribution. If AG-00 chooses a different private-export policy, it must be explicit, user-visible, and reviewed; mandatory absent/expired rights still block per the master prompt.
- `SEC-A-006`: `REVIEW` is fail-closed for the requested checkpoint.
- `SEC-A-007`: rights evidence documents stay local/restricted; manifests carry hashes/references/status, not the evidence bytes by default.
- `SEC-A-008`: audit hash chains are described as tamper-evident relative to a trusted checkpoint, never tamper-proof.

### Decisions required before interfaces freeze `[B]`

| Blocker | Owners | Decision needed |
|---|---|---|
| SEC-BLK-001 | AG-00 + AG-07 + AG-04 | Versioned `RightsRecord`, `PolicyDecision`, reason/obligation, provenance, audit, and `ExportManifest` schemas with required versus optional fields |
| SEC-BLK-002 | AG-00 + AG-07 + AG-01 | Exact Foundation policy for unknown/self-declared rights in private local WAV export versus stems/MIDI/interchange and commercial mode |
| SEC-BLK-003 | AG-07 + AG-10 + AG-04 | How authorization binds and propagates through every export/interchange adapter without adapter bypass |
| SEC-BLK-004 | AG-07 + AG-03 | Vault adapter failure behavior and approved structured-log/crash schema on macOS/Windows |
| SEC-BLK-005 | AG-07 + AG-05 | Provider `data_policy`/`rights_policy`, retention/training, region, context-minimization, and fallback fields plus hard-filter semantics |
| SEC-BLK-006 | AG-00 + AG-07 + AG-04 | Retention/deletion/CAS garbage-collection model, trusted audit checkpoint, and future sync/dedup boundary |
| SEC-BLK-007 | AG-03 + AG-07 | Dependency/signing/SBOM/revocation architecture and evidence plan; credentials themselves are a later explicit user-access blocker, not to be requested now |
| SEC-BLK-008 | AG-00 + AG-09 | Establish a committed version-control/review baseline; Git was initialized during the audit but had no commits at final inspection |

## 11. Release acceptance and veto closure

AG-07 can approve the R0 Foundation only when:

1. `SEC-R0-001` through `SEC-R0-012` have reproducible indexed evidence, with compatibility/security labels separated into tested, implemented-unverified, compiled-only, designed, planned, or blocked.
2. The rights decision table covers composition, recording, voice, and style independently, including absent/expired/revoked/scope-mismatched evidence and obligations.
3. Every export route is proven to use the snapshot-bound gate and negative cases leave no external artifact.
4. The local mock and offline golden flow produce no network traffic; a provider failure cannot relax hard policy filters.
5. Secrets and excluded content pass canary scanning across projects, databases, logs, audit, manifests, diagnostics, crash artifacts, and packages on both target platforms.
6. Generation/export provenance traverses to exact source hashes, recipe/provider/mock parameters and policy/rights versions; missing links fail visibly.
7. Voice operations reject before upload unless verified consent exists; R0 exposes no misleading dormant/fake voice control.
8. Audit mutation/truncation and evidence substitution are detected within the documented local trust boundary.
9. Export/UI wording does not claim legal clearance, authenticity, authorship, or truth beyond recorded evidence status.
10. AG-08 independently runs at least one egress, secret-leak, export-bypass/TOCTOU, prompt-injection, consent, and provenance-tamper failure case.

No source interface is changed by this audit. This report is ready for AG-00 synthesis into the Foundation plan, interface registry, decision log, risk register, and task board.
