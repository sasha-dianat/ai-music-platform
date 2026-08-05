# 09 — Commercial Distribution Readiness Program

Date: 2026-08-05  
Owner: AG-00 / Product and Release Council  
Status: proposed for execution  
Target: AI Music Workbench v1.0 for macOS and Windows  
Tracker: `team/commercial-readiness-board.yaml`

## Executive decision

The first commercial product is **AI Music Workbench v1.0**. Its launch scope is the completed R0
desktop foundation plus the R1 Workbench capabilities selected below. Producer IDE, Studio, live
performance, and Music OS remain R2–R5 products and are not prerequisites for the first commercial
distribution.

The current repository is an executable headless Foundation checkpoint, not a distributable app.
It has tested project/CAS/command, deterministic mock, narrow rights/interchange, native render
kernel, and WAV adapter components. It does not yet have the graph-connected multitrack render path,
compressed media support, device playback, desktop shell, production AI features, signed packages,
or required cross-platform runtime evidence.

Commercial release work therefore advances through the gated phases below. A phase may develop in
parallel where dependencies permit, but no phase may claim completion until its exit evidence is
reviewed and indexed.

## Definition of distribution ready

Workbench v1.0 is distribution ready only when all of the following are true:

1. The feature-lock contract is met with no placeholder or fake-success paths.
2. Import, analyze, edit, save/reopen, AI transform, rights review, and export work end to end.
3. Core workflows operate offline; network/provider work never enters the real-time audio path.
4. macOS Monterey 12.7.6 Intel, macOS Apple Silicon, and Windows 11 x64 have physical runtime
   evidence. Compilation alone is not support.
5. macOS artifacts are universal2, hardened, signed, and notarized; Windows artifacts and installer
   are Authenticode signed.
6. Install, update, rollback, uninstall, and project recovery pass on clean machines.
7. All exports are rights-gated and bind transitive provenance, policy, obligations, and limitations.
8. Dependencies have approved versions, minimum OS, architectures, licenses, redistribution terms,
   security status, and SBOM entries.
9. Security, privacy, accessibility, performance, reliability, interchange, and model/feature gates
   pass with reviewable evidence.
10. There are no open P0/P1 defects. Any accepted P2 limitation has an owner, user-visible disclosure,
    and dated remediation issue.
11. Support, incident response, privacy/terms/EULA, pricing/entitlement, refund, and distribution
    channel decisions are approved by their business or legal owners.
12. The release can be reproduced from a protected commit and verified by tag, artifact hashes,
    signatures, SBOM, release notes, migration notes, and rollback instructions.

## Launch feature lock

### Required v1.0 value

- R0: portable project, immutable CAS, MP3/FLAC/WAV import, waveform/analysis, basic multitrack
  timeline, CoreAudio/WASAPI playback, deterministic offline WAV/stem export, prompt recipes,
  provider contracts, rights/provenance, MIDI/DAWproject interchange reports, and accessible desktop
  workflows.
- R1: source separation; beat/key/chord/melody analysis; semantic private library; private-catalog
  Humming Search; Style Explorer; Prompt Lab workflow DAG; Remix Anything v1; Emotion Mixer v1;
  DJ Prepare/Copilot v1; provider routing; supported DAWproject, stems, and MIDI export.
- Trust: private-by-default catalog and humming data, pre-execution cost/privacy/rights preview,
  credential vaults, egress allowlists, fail-closed provider and export policy, and no hidden training
  opt-in.
- Product quality: editable outputs, explicit limitations, undoable AI command groups, measurable
  producer workflow improvement, and usable recovery/fallback paths.

### Explicitly deferred from v1.0

- Full recording/comping, piano roll, advanced mixer/automation, plugin hosting, instruments,
  mastering, collaboration, ARA, and Link/OSC (R2).
- Score, post, immersive, marketplace, enterprise, and distribution connectors (R3).
- Live decks, DVS/HID/controller certification, and live autonomous operation (R4).
- Music OS ecosystem and personalized model platform (R5).
- AAF/AAX or proprietary DJ adapters unless a separately approved license and increment exists.

Deferral does not permit silent loss. Project and interchange contracts must preserve or report
unsupported data explicitly.

## Phase plan and gates

### CD-000 — Program baseline and feature lock

**Depends on:** current Foundation checkpoint.  
**Outcome:** one approved scope, requirement map, critical path, ownership model, and release policy.

Deliver:

- Reconcile the active Foundation branch, provenance/manifest work, GitHub issues, and evidence index.
- Freeze the Workbench v1.0 feature list above; identify any feature that requires licensed data,
  third-party terms, provider agreements, or physical hardware.
- Approve severity definitions, change control, supported-platform policy, and release evidence schema.
- Open one GitHub issue per phase and one pull request per independently reviewable task packet.

Exit evidence:

- Program document and machine-readable board approved.
- Every required capability maps to a requirement, owner, dependency, issue, test, and evidence path.
- Scope additions require written tradeoff, dependency, legal, schedule, and release-gate impact.

### CD-010 — Complete the R0 native and trust foundation

**Depends on:** CD-000; FND-020 integrated.  
**Outcome:** the headless Foundation becomes a complete audio/trust/interchange application service.

Build in this order:

1. Connect immutable project/timeline graph snapshots to the native renderer and deterministic WAV
   writer; add multitrack, offset, gain, fade, crossfade, sample-rate, stem, clipping, and repeat tests.
2. Qualify legally redistributable MP3/FLAC metadata/decode and sample-rate conversion dependencies;
   reject candidates without exact license, minimum-OS, and architecture evidence.
3. Implement waveform/peak generation, corrupt/truncated/large/Unicode/cancellation/removable-media
   cases, and transactional import recovery.
4. Implement CoreAudio and WASAPI device lifecycle adapters with play/pause/seek/loop, device-loss
   recovery, and a null/offline backend.
5. Complete transitive provenance closure, immutable manifest binding, authorization freshness, and
   obligation materialization for every output route.
6. Upgrade stems and DAWproject from explicit unsupported reports to the approved supported subset;
   preserve complete InterchangeReport accounting and validate Type-1 MIDI output.
7. Complete portable package/reopen, transactional migrations, corruption recovery, and the last-three
   major-version reader policy.

Exit evidence:

- AS-001, AS-003, AS-012, AS-013, and the R0 subset of AS-016 pass headlessly.
- Repeat render hash, block-boundary invariance, callback traps, and rights-bypass negative tests pass.
- No unknown codec/license/minimum-OS dependency remains.
- R0 release evidence is `implemented_tested` on the development host, with other platforms labelled
  truthfully until CD-030.

### CD-020 — Select the shell and deliver the accessible desktop vertical slice

**Depends on:** stable CD-010 application ports; shell ADR gate may benchmark in parallel.  
**Outcome:** a real keyboard-first desktop Workbench, not a UI prototype.

Build in this order:

1. Benchmark and license-review exact Tauri, Qt/QML, and JUCE candidates against Monterey Intel,
   Apple Silicon, Windows, accessibility, high-DPI, IPC, memory/CPU, packaging, and offline operation.
2. Accept ADR-0002 with a pinned version and fallback plan; freeze versioned IPC and platform-service
   contracts.
3. Deliver Home/Projects, browser/import, waveform/timeline, transport, edit/undo/redo, save/reopen,
   rights/provenance, export/report, settings/hardware, and failure/recovery states.
4. Deliver Prompt Lab with deterministic local mock first, including job progress, cancel/retry,
   cost/privacy/rights preview, lineage, and reversible apply.
5. Verify accessible names/structure, complete keyboard routes, visible focus, non-color states,
   high contrast, scalable UI, reduced motion, and Retina/Windows high-DPI behavior.

Exit evidence:

- Every visible control dispatches a real operation and truthful result state.
- The producer golden R0 workflow passes offline through the packaged desktop UI.
- No accessibility-critical defect, fake provider state, hidden interchange loss, or export bypass.
- Cold start, command acknowledgment, job responsiveness, and shell resource measurements recorded.

### CD-030 — Qualify the cross-platform R0 release candidate

**Depends on:** CD-010 and CD-020.  
**Outcome:** R0 satisfies its handbook exit gate before R1 product expansion.

Deliver:

- CI jobs for macOS x86_64, macOS arm64, universal2, and Windows x64.
- Cross-platform semantic hashes, render comparisons, dependency/minimum-OS audit, offline tests,
  security scans, installer smoke tests, and evidence normalization.
- Physical runtime labs on Monterey 12.7.6 Intel, Apple Silicon, and clean Windows 11 x64.
- Producer golden R0 fixture and project round-trip across macOS and Windows.

Exit evidence:

- Clean-machine R0 workflow passes on all required runtime targets.
- Semantic project hash equality is 100% for conformance fixtures.
- No real-time invariant violation; numerical render tolerance is measured and approved.
- R0 is tagged as a verified milestone, not marketed as the commercial Workbench.

### CD-040 — Deliver the R1 AI Music Workbench feature set

**Depends on:** CD-030; approved data/provider/legal inputs.  
**Outcome:** the launch product provides differentiated, editable AI music workflows.

Build as independent vertical slices, each including UI, domain commands, local/provider adapter,
evaluation, rights/privacy, failure/fallback, provenance, undo, export, and documentation:

1. Shared analysis substrate: beat, tempo, key, chord, melody, section, embeddings, confidence, and
   versioned cache keys.
2. Source separation and transcription with editable stems/MIDI/structure and quality benchmarks.
3. Semantic private library, text search, private-catalog Humming Search, and Style Explorer.
4. Provider SDK/routing, OS credential vault, capability negotiation, explicit pin/fallback rules,
   cost/latency estimates, egress allowlists, quotas, traceability, and offline/local modes.
5. Prompt Lab workflow DAG, validation, dry run, comparison, version pinning, and reproducibility.
6. Remix Anything v1 with rights modes, structure preservation controls, editable results, and
   transformation limitations.
7. Emotion Mixer v1 with versioned emotion curves, editable automation, and continuity/surprise
   controls.
8. DJ Prepare/Copilot v1 with ranked suggestions, reasons, cue/transition risk, and no automatic live
   load or cloud-dependent deck behavior.
9. Supported DAWproject, stems, and MIDI export profiles with reconciled loss reports.

Exit evidence for every slice:

- Quality threshold and stratified licensed/self-authored benchmark.
- Rights/privacy review and negative tests.
- Cost/latency profile, outage/cancellation/fallback test, editability check, rollback path, and
  user-visible limitations.
- AS-005 through AS-009, AS-014, and AS-016 pass for the supported profile.

R1 phase exit additionally requires 50–100 qualified early users to complete projects and a measured
producer golden workflow improvement of at least 30% before that productivity claim is published.

### CD-050 — Close security, privacy, legal, and commercial operations

**Depends on:** CD-000; runs continuously and becomes blocking before beta.  
**Outcome:** the product can be sold and operated without unsupported policy or security claims.

Deliver:

- Threat model and controls for providers, prompt injection, supply chain, exfiltration, diagnostic
  leakage, account/credential compromise, denial-of-wallet, and unauthorized derivative export.
- Keychain/DPAPI credentials; signed artifact/SBOM/revocation; signature verification; crash-dump and
  telemetry minimization; private-by-default catalog/humming; deletion/retention behavior; dependency
  vulnerability response; update security; append-only audit where required.
- Provider data-use/retention/subprocessor disclosures and contracts for every enabled production
  provider. Features without approval remain disabled or local-only.
- Legal-owner approval for EULA, privacy policy, terms, open-source notices, third-party codecs/data,
  copyright/rights wording, consent, regional availability, and commercial export policy.
- Business-owner approval for edition/SKU, pricing, trial, entitlement/offline grace, refunds, taxes,
  payment/vendor operations, supported countries, distribution channels, support SLA, and incident
  communications.

Exit evidence:

- Security review and release threat model approved; no open critical/high release vulnerability.
- SBOM and license/redistribution audit reconcile to shipped binaries and assets.
- Privacy/terms/EULA and provider disclosures match actual product behavior.
- Commercial mode cannot be enabled without policy-required evidence; no dark pattern or hidden opt-in.

### CD-060 — Prove product quality and compatibility

**Depends on:** feature-complete CD-040; test design starts earlier.  
**Outcome:** release claims are backed by reproducible technical and producer evidence.

Deliver:

- Unit, property, integration, golden, fuzz, fault-injection, migration, recovery, offline, security,
  accessibility, installer, and cross-platform suites.
- Licensed/self-authored audio corpus stratified by format, duration, sample rate, channel layout,
  genre, language, and failure condition.
- Performance baselines for cold start, p95 command acknowledgment, audio callback overhead, supported
  load, CPU/RAM/storage, model latency/cost, and library search.
- Eight-hour audio/session soak on declared profiles, device-loss tests, network/provider outage,
  disk-full/locked-file/removable-media cases, and crash/restart recovery.
- Screen-reader and keyboard verification on macOS and Windows, contrast/scaling/reduced-motion checks,
  and accessibility conformance report.
- Producer usability and workflow study, including baseline, app actions/time, audible criteria,
  failures, confidence, and limitations.

Exit evidence:

- PM-001 through PM-011 and PM-014 through PM-016 meet targets or have an approved, disclosed waiver.
- Crash-free sessions meet 99.5%; host-caused glitches remain below the declared target/load.
- Zero open P0/P1 defects; P2 waivers are explicit and owned.
- QA, RT, portability, security, product, accessibility, and interoperability vetoes are clear.

### CD-070 — Package, sign, update, and distribute

**Depends on:** CD-050 and a stable CD-060 release candidate.  
**Outcome:** reproducible, authentic, recoverable artifacts are ready for approved channels.

Deliver:

- Reproducible release pipeline with protected environment, two-person approval, provenance, artifact
  hashes, SBOM, licenses, release notes, and retention policy.
- macOS universal2 application/installer, nested signing, hardened runtime, notarization, staple,
  quarantine/first-run/offline verification, update signature verification, and clean uninstall.
- Windows x64 signed application/installer, bundled prerequisites, long-path/Unicode/locked-file tests,
  offline install, repair, update, rollback, and uninstall.
- Versioned project migrations, backup/recovery, downgrade policy, signed update manifest, staged
  rollout, pause/rollback switch, and last-known-good artifact retention.
- Store/direct-channel metadata, screenshots, privacy declarations, support links, system requirements,
  checksums, and channel-specific compliance.

Exit evidence:

- Clean machines install, launch, complete the core workflow, update, roll back, and uninstall.
- Signatures/notarization validate independently; binaries match the SBOM and approved commit.
- No minimum OS drift, missing architecture slice, unbundled runtime, or unsigned executable component.
- Disaster recovery and update rollback are rehearsed.

Signing identities, notarization credentials, payment accounts, and distribution-console access are
owner-controlled inputs. Their absence is a documented blocker, never bypassed.

### CD-080 — Alpha, beta, release candidate, and go/no-go

**Depends on:** CD-040 through CD-070.  
**Outcome:** controlled external evidence replaces internal confidence.

Stages:

1. Internal alpha: dogfood complete workflows; daily P0/P1 triage; no unsupported release claims.
2. Private producer beta: 50–100 qualified users under clear data/rights terms; support and issue
   response exercised; privacy-preserving telemetry is opt-in or strictly necessary and disclosed.
3. Release candidate: feature/code/content freeze; only reviewed release blockers may change.
4. Go/no-go: release council reviews evidence packet, unresolved risks, rollback, support staffing,
   channel readiness, and all veto domains.

Exit evidence:

- Beta completion, retention/task success, crash/failure, provider, cost, rights, support, and producer
  workflow findings are recorded without overclaiming.
- Release candidate passes the entire immutable suite on the exact signed artifacts.
- All mandatory owners approve; no veto, P0/P1, policy mismatch, or untested supported-platform claim.

### CD-090 — Declare Workbench v1.0 distribution ready

**Depends on:** successful CD-080 go/no-go.  
**Outcome:** one auditable, reversible commercial release.

Deliver:

- Merge approved release commit; create signed `v1.0.0` tag and immutable release record.
- Publish exact artifacts, hashes, signatures, SBOM, notices, system requirements, release/migration
  notes, limitations, support path, and privacy/rights documentation to approved channels.
- Begin staged rollout with health, crash, support, entitlement, provider, cost, and update monitors;
  keep pause/rollback authority active.
- Archive the complete release evidence packet and decision record.

The readiness declaration must state verified platforms and features exactly. Planned, compiled-only,
or disabled capabilities are not advertised as shipped.

### CD-100 — Post-launch operations (continuous)

**Depends on:** CD-090.  
**Outcome:** preserve user trust and project compatibility after launch.

- Monitor incidents, crashes, provider drift, vulnerabilities, signing/notarization, entitlement, and
  support load without collecting raw audio/prompts by default.
- Patch through semantic versioning and the same release gates; publish migration and security notes.
- Revalidate providers/models and minimum-OS/dependency changes; exercise rollback regularly.
- Review v1 evidence and prioritize the next smallest Workbench increment before R2 expansion.

## Critical path and parallel lanes

```text
CD-000
  └─ CD-010 R0 completion
       └─ CD-020 desktop vertical slice
            └─ CD-030 cross-platform R0 gate
                 └─ CD-040 R1 feature set
                      └─ CD-060 quality proof
                           └─ CD-070 signed distribution
                                └─ CD-080 beta/RC
                                     └─ CD-090 v1.0

CD-050 security/legal/commercial ───────────────┘ (continuous; blocking before beta)
```

Provider research, evaluation design, legal review, test-corpus preparation, build-lab provisioning,
and support planning may run early. They may not create release claims ahead of executable evidence.

## GitHub and version-control policy

- `main` is protected and releasable. No direct pushes.
- Use `agent/<task-id>-<slug>` or `developer/<task-id>-<slug>` for one independently reviewable packet.
- Use `program/<slug>` for program-control documents and `release/1.0` only after feature freeze.
- Open a draft pull request early, link exactly one primary task issue, and update evidence and
  limitations as work changes.
- Commit coherent checkpoints; never combine unrelated ownership areas, credentials, imported media,
  provider payloads, generated packages, or local build output.
- Require the reviewers and veto domains named by the task packet. Shared contract changes also
  require interface-registry and decision-log updates.
- Tag verified milestones (`v0.x.0`) and release candidates (`v1.0.0-rc.N`). Only the approved signed
  release commit receives `v1.0.0`.
- Every phase completion updates the task board, review ledger, integration log, product-gap ledger,
  risk register, dependency manifest, and release-evidence index in the same pull request.
- Preserve history. Deprecations include migration notes and supported reading behavior; artifacts and
  records are archived rather than silently replaced.

## Go/no-go evidence packet

The final packet contains:

- requirement and feature traceability;
- exact commit/tag, reproducible build identity, artifact hashes, signatures, SBOM, notices;
- OS build/hardware/test-suite versions and results for every supported target;
- semantic hash, render comparison, RT, soak, recovery, offline, installer/update/rollback evidence;
- security threat model, vulnerability scan, privacy/legal/commercial approvals;
- provider/model evaluation, data policy, cost/latency, failure/fallback, and limitations;
- rights/provenance/export and interchange validation;
- accessibility conformance and producer workflow study;
- open defect/risk/waiver list, support readiness, incident plan, and rollback authority;
- signed release-council decision.

Evidence statuses remain: `implemented_tested`, `implemented_unverified`, `compiled_only`, `designed`,
`planned`, or `blocked`. “Distribution ready” is allowed only after CD-090.
