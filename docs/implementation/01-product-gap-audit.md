# R0 Producer Workflow and Product-Gap Audit

Audit owner: AG-01 Music Producer and Creative Workflow Specialist
Audit date: 2026-08-05
Review requested: AG-00 Orchestrator/Principal Architect
Status: `designed` audit of a blueprint-only repository; implementation is `blocked/not_started`

## 1. Verdict

The authoritative documents define a coherent R0 destination, but the repository has no executable product, source tree, fixtures, tests, build system, or Git history. Consequently, no producer workflow, audible result, usability metric, or productivity claim is presently verified.

The smallest musically credible R0 remains the master prompt's Foundation slice: import three supported audio formats, arrange them on a basic multitrack timeline, perform sample-accurate non-destructive edits, audition and undo them, save/reopen, run a clearly labelled deterministic local mock recipe, inspect rights/lineage, and export WAV plus the R0 interchange artifacts. That flow must be completed before later Workbench capabilities in the YAML `mvp` list are started.

AG-01 places a `MUSIC-VETO` on calling the Foundation producer-usable if any of these are true:

- trim, move, split, fades, crossfades, gain, AI-derived changes, or undo can alter original media;
- a UI gesture has no real validated command or its audible result is materially different from its preview;
- save/reopen changes sample positions, source ranges, envelopes, asset identity, or audible output;
- the mock provider is presented as evidence of AI music quality;
- the producer golden session uses unlicensed/unknown fixtures or omits real listening;
- productivity is claimed without a predeclared, reproducible baseline and measured result;
- export or interchange silently omits material, bypasses rights review, or reports an empty skeleton as a completed professional interchange workflow.

## 2. Sources, method, and evidence labels

Read completely:

- `Codex_Master_Prompt_AI_Music_Platform_v3.md`
- `AI_Music_Platform_Core_Spec_v2.0.yaml`
- `AI_Music_Platform_Architecture_Handbook_v2.0.md`

The initial repository snapshot contained only those three files and was not a Git repository. Concurrent council bootstrap work initialized an empty Git repository and added planning/audit documents while this report was being prepared; at final inspection there were still no commits and no product source or test artifacts. Those concurrent control artifacts are not implementation evidence for this audit.

Evidence labels follow the handbook:

- `[T]` tested by reproducible evidence;
- `[I]` implemented but not independently/runtime verified;
- `[D]` designed in an authoritative document or this audit;
- `[B]` blocked/not implemented or missing evidence.

This report contains `[D]` recommendations and `[B]` gap observations. It contains no `[I]` or `[T]` product evidence.

## 3. Scope and requirement reconciliation

### PROD-A-001 — R0 scope assumption `[D]`

The core YAML `mvp.core_flows` includes semantic search, separation/transcription, Remix Anything, Emotion Mixer, and DJ Prepare, while its `product_stages.R0` and the handbook roadmap place those capabilities in R1. The master prompt explicitly orders the team to build only the Foundation slice first.

Assumption: for the first implementation graph, the master prompt Foundation slice and the handbook R0 roadmap govern. The broader YAML `mvp` list describes the launch Workbench outcome, not the first executable increment. AG-00 should record this interpretation in the decision log. Starting R1 features before the R0 exit tests pass is a scope blocker under RK-001 and DEC-002.

### PROD-A-002 — Priority tag interpretation `[D]`

Many handbook functional requirements are tagged `[M/P]` even when their roadmap delivery is R2-R4. Assumption: `M` means mandatory for the product stage in which the roadmap schedules the capability, not mandatory in R0. Security, NFRs, invariants, and explicit master-prompt Foundation requirements remain immediately binding.

### PROD-A-003 — MIDI skeleton ambiguity `[B]`

The producer golden session calls for WAV/stems/MIDI/manifest export, but full MIDI authoring is R2 and the R0 frozen entity list does not name a Note/Event entity. A skeleton cannot be honestly tested with an empty file alone.

Decision required from AG-00/AG-10 before interface freeze: define whether R0 MIDI evidence is (a) a schema-valid, deterministic Type-1 SMF exported from a small pre-authored legal note fixture in the domain, or (b) adapter/conformance wiring only, explicitly labelled `skeleton/not musically complete`. Do not expand R0 into piano-roll/MIDI editing to resolve this ambiguity.

## 4. R0 producer golden flow gap matrix

All rows are current `[B]` implementation gaps. A row becomes `[T]` only when the cited acceptance evidence is reproducible.

| Audit ID | Producer outcome | Binding requirements | Current gap | Minimum acceptance evidence |
|---|---|---|---|---|
| PROD-R0-001 | Create a project and reopen it without musical change | FR-001, FR-011, FR-017, NFR-012, NFR-038, INV-004–006, AS-001 | No project core, serializer, command log, recovery, or UI | Golden project saved, closed, reopened, and rendered before/after; semantic hash and render hash/tolerance meet the declared contract |
| PROD-R0-002 | Import MP3, FLAC, and WAV while preserving originals and useful metadata | J-001, FR-004–005, FR-008–010, INV-001–003, AS-001 | No importer, CAS, decoder, metadata view, waveform, or legal fixture | Each format imports offline; source bytes/hash never change; format/sample rate/channels/duration are visible; duplicate and failed import states are actionable |
| PROD-R0-003 | Build a basic multitrack arrangement | FR-002–003 as scoped to audio tracks, FR-060, PP-014, AS-001 | No timeline, tracks, clips, selection model, or transport | At least three clips can be placed on at least two tracks at exact integer-sample positions and played through the same graph used for render |
| PROD-R0-004 | Trim, move, split, fade, and crossfade predictably | FR-060–063, NFR-042, INV-002, PP-001, AS-001 | Command semantics and audible edge behavior are not frozen | Semantic tests in section 5 plus reference renders and independent listening pass |
| PROD-R0-005 | Gain-stage and audition changes without hidden loudness bias | FR-062, FR-078, PP-003, PP-014, master prompt §17 | No gain command, peak feedback, loop/audition flow, or comparison contract | Clip/track gain is non-destructive and numeric; peak/clipping state is visible; producer can loop a region and compare before/after at matched level when the comparison is intended to judge quality |
| PROD-R0-006 | Undo/redo creative decisions exactly | FR-017, FR-359, DEC-007, DEC-034, INV-004–005, INV-012 | No validated commands or history UI | Each golden edit and mock-AI application undoes/redoes without changing source hashes; undo to initial state gives identical semantic state and declared render result |
| PROD-R0-007 | Save, move, and reopen a portable project | FR-010–012, NFR-022, NFR-024, DEC-021, INV-009–010, AS-002 | No package format, path policy, relink flow, or cross-platform fixture | Project collected to a new root and reopened without canonical absolute paths; missing media is reported and relinked by hash; macOS/Windows semantic hashes match when runtime evidence exists |
| PROD-R0-008 | Create and revise a reproducible recipe | FR-340–344, FR-350, FR-352, FR-359, PP-004 | No Prompt Lab/recipe model | Producer creates a recipe, makes an immutable child revision, sees resolved variables/policy, and can repeat a deterministic mock invocation |
| PROD-R0-009 | Receive an editable, honestly labelled mock-derived asset | FR-344, FR-354, FR-359, FR-399, NFR-015, INV-003, INV-007, INV-012, AS-013 | No provider-neutral contract, job state, mock provider, derived asset, or insertion flow | Same canonical recipe/input/seed yields the same output hash; output is a new asset with exact parents and one reversible apply command group; UI says `Local Mock — no model inference` |
| PROD-R0-010 | Understand lineage and rights before delivery | J-014, PM-010, FR-352, FR-486, FR-488, INV-008, AS-007 | No rights/provenance inspector or policy state | Every contributing source/derived asset is traceable; unknown/expired mandatory rights block export with an actionable reason; claims are not presented as legal truth |
| PROD-R0-011 | Export deterministic WAV, stems, MIDI skeleton, and manifest without silent loss | FR-020, FR-258, FR-262–265, FR-661, FR-666, FR-681–682, NFR-023, DEC-029, AS-001, AS-016 | No renderer, export UX, validation, or interchange adapters | WAV repeats deterministically; stems align to the same start/sample rate/duration; MIDI meets the recorded R0 skeleton decision; manifest and InterchangeReport identify exact/approximated/flattened/omitted/preserved data |
| PROD-R0-012 | Finish the core flow offline and on supported runtime classes | J-015, PP-005, PP-008, PLAT-SHARED, NFR-008–009, AS-003 | No application or runtime evidence | Network denied from launch through export; no dead controls; operations remain responsive within budgets; compatibility label reflects actual runtime evidence, not compilation |

## 5. Minimum non-destructive edit semantics

These semantics should be frozen before timeline and audio implementation proceed in parallel. The canonical time model is integer sample positions with explicit sample rate; UI bars/beats/timecode are views, not stored floating-point truth.

### PROD-EDIT-001 — Asset preservation

- A source `Asset` is immutable and identified by SHA-256 bytes, never by a file path (INV-001–003, INV-009).
- Timeline edits change `Clip`/arrangement state only. They do not rewrite, normalize, re-encode, or replace source bytes.
- Any operation that materializes audio creates a new derived asset with parent asset(s), exact source ranges, operation/version/parameters, and provenance.
- Removing a clip removes a reference, not source bytes. Physical garbage collection is a separate storage policy.

Acceptance: hash all source assets before and after every golden edit, undo, redo, save/reopen, and export; all hashes remain equal.

### PROD-EDIT-002 — Move

Move changes only the clip's sequence start (and track when explicitly moved). Its source start, source length, fades, clip gain, channel mapping, and asset reference remain unchanged. Movement is sample-accurate; snapping is an explicit UI constraint and may be temporarily disabled.

Acceptance: moving by `N` samples shifts every rendered source sample by exactly `N` samples, except where the destination causes explicit overlap/summing. Undo restores the full prior clip state, not merely its start.

### PROD-EDIT-003 — Trim/slip distinction

R0 trim changes the visible source interval and corresponding timeline interval without resampling. Leading-edge trim advances both timeline start and source start by the same sample count; trailing-edge trim changes duration only. Bounds cannot extend before source sample zero or beyond decodable source length unless a later explicit slip/loop policy permits it. A trim is not destructive crop and not normalize.

Acceptance: rendered retained samples match the equivalent source range under the declared decoder/render tolerance; undo restores exact boundaries and envelopes. The UI must not label trim as delete/crop.

### PROD-EDIT-004 — Split

Splitting at an interior sample replaces one clip with two clips referencing the same source. The children cover the original source/timeline interval exactly once: no gap, duplicate sample, or one-sample loss. Existing gain/fade envelopes are clipped/remapped so the pre-split rendered signal is unchanged unless the user then edits a child. A split does not silently add a fade.

Acceptance: render before split and immediately after split and compare using the deterministic render oracle; they must be identical within the declared numerical contract. Undo recreates the original single clip identity/state according to the frozen command contract.

### PROD-EDIT-005 — Fade

A fade is an explicit clip gain envelope with stored duration in samples and a named/versioned curve. Its bounds cannot exceed the clip. The default curve must be documented; curve changes are commands. The preview and offline renderer use the same envelope semantics.

Acceptance: automated tests probe start, midpoint, end, zero-length rejection, full-clip fade, and save/reopen. Independent listening checks for added clicks, unintended silence, or abrupt slope changes.

### PROD-EDIT-006 — Crossfade

A crossfade is an explicit relationship or pair of compatible clip envelopes over an explicit overlap; it must not be inferred only from drawing order. The UI shows both participating clips, overlap length, and curve. Moving/trimming either clip must validate or intentionally update the relationship through a command. The default equal-gain/equal-power choice must be visible because neither is universally correct for correlated versus uncorrelated material.

Acceptance: reference render verifies both envelopes and overlap bounds, both sources remain independently editable, deleting/undoing the crossfade does not delete media, and a producer listening test detects no unexplained hole, jump, or click at the seam.

### PROD-EDIT-007 — Gain staging and audition

Clip gain is a stored, numeric, non-destructive amplitude parameter; it is not peak normalization and never changes source bytes. R0 needs enough feedback to make “gain-stage” meaningful: current gain value, master/output peak with clipping indication, and an unambiguous zero-gain/default state. Audition must use the production playback graph, support play/pause/seek/loop, and expose whether before/after comparison is level matched.

Acceptance: a known gain step produces the expected numeric amplitude within render tolerance; clipping indication is triggered by a fixture designed to clip; undo restores the original parameter and render.

### PROD-EDIT-008 — AI/mock apply

The deterministic mock job should make a bounded, audible, editable derived result without pretending to demonstrate generative quality. Recommended R0 behavior: derive the selected source region with a documented deterministic transform (for example a fixed gain/envelope chosen from canonical recipe parameters), return a valid audio asset, and apply it as one command group. Label the provider and result as a test mock everywhere.

Acceptance: the original remains available, output hash repeats for identical canonical inputs, a parameter/revision change produces a separately linked result, and one undo removes all applied clips/refs while retaining job/history evidence.

## 6. Minimum R0 interaction contract

The blueprint names a basic timeline but does not define the minimum interaction details needed to test producer usefulness. The first UI slice should include only the controls needed for the golden flow, each backed by a real command:

- visible track identity, waveform, clip boundaries, source offset, playhead, selection, and current time/sample position;
- horizontal zoom/scroll sufficient to place a sample-accurate edit, with an explicit snap on/off state;
- drag move and trim handles, split at playhead/selection, fade handles, and an explicit overlap/crossfade affordance;
- numeric clip gain plus master/output peak and clipping feedback;
- play/pause, seek, loop-selection, undo, redo, save, export, and actionable job/import state;
- keyboard route for every golden-flow edit, focus visibility, accessible names, non-color-only error/state indicators, scalable/high-DPI rendering (FR-780–784, FR-792);
- export and mock-run previews that show target, scope, output location/type, rights/privacy state, and the undo boundary (PP-003, FR-352, UI §18.2).

`MUSIC-VETO`: displaying a button, menu item, waveform placeholder, synthetic progress, or success toast without executing the corresponding validated command and reporting failure truthfully is not acceptable evidence.

## 7. Producer golden fixture and listening protocol

### PROD-FIX-001 — Legally usable fixture pack `[D]`

Create `testdata/projects/producer-golden-session/` only during an approved implementation task. The fixture manifest should contain:

- original self-created, commissioned-for-test, public-domain, or clearly compatible open-licensed audio; evidence and obligations stored by hash;
- at least one MP3, one FLAC, and one WAV, including two clips with a musically useful overlap/seam and one controlled clipping/gain case;
- known sample rate, channel count, exact duration, tempo/phrase notes, musical role, expected source hash, and decoder reference metadata;
- a Unicode/non-Latin filename and a duplicate-by-bytes/different-name case without making path part of identity;
- if the MIDI skeleton decision requires it, a short self-authored note/tempo fixture with an expected SMF parse report;
- no copyrighted commercial recording, scraped stem, living-artist imitation prompt, or unverified voice.

The manifest must distinguish legal evidence from a user declaration; neither is described as guaranteed copyright clearance.

### PROD-LISTEN-001 — Audible acceptance `[D]`

Automated numeric/render tests are necessary but do not replace listening. At least one qualified producer who did not implement the edit path must:

1. level-match comparisons where quality rather than intentional level change is judged;
2. audition each trim/split/fade/crossfade seam on headphones or monitors;
3. confirm no new click/pop, missing attack, unintended overlap/hole, channel swap, polarity surprise, or unexplained level jump;
4. verify move/trim/split behavior matches the visible boundaries and undo expectation;
5. reopen the project and repeat a spot-check against the pre-save render;
6. record hardware, OS, audio device/settings, fixture hashes, build hash, steps, observations, failures, and resulting artifact hashes.

The result is evidence for this fixture and configuration only, not a universal music-quality claim.

## 8. Workflow-time measurement and claim gate

PM-014 and DEC-035 require meaningful actions/time to improve by at least 30% before a productivity advantage is claimed. R0 must establish the measurement harness, but it need not claim that advantage.

### PROD-METRIC-001 — Predeclared benchmark

Use the same qualified participant, hardware, fixtures, target arrangement, output specification, and warm/cold-cache policy for both paths:

- **baseline:** the declared existing/manual workflow and product/version;
- **candidate:** the R0 Workbench flow.

Start at “fixtures available, application launched, no project created”; stop only after WAV/stems/MIDI skeleton/manifest exist and pass validation. Record separately:

- active human time;
- application/provider wait time;
- correction/recovery time;
- meaningful actions;
- errors, failed attempts, and help/documentation use;
- final correctness and audible acceptance.

A meaningful action is one deliberate user input or decision (click, drag completion, keyboard shortcut/chord, command invocation, or committed text field), not internal command/event count. Do not split one gesture into multiple telemetry events or hide correction actions to improve the result.

### PROD-METRIC-002 — Claim rules

- A scripted engineering run may prove completion and collect timing but cannot prove general productivity.
- Report median and distribution, not only the fastest run; disclose participant count and experience.
- Exclude neither model/render wait nor rights/export friction from total elapsed time; report them separately as well.
- A faster incorrect, destructive, unlicensed, or audibly worse result is a failure, not saved time.
- The statement “saves ≥30%” remains `[B]` until a predeclared study with representative qualified producers meets PM-014 and preserves output/rights quality. Early single-user results must be labelled exploratory.

## 9. Usability and musical-product risks

| Risk ID | Risk | Consequence | Required mitigation/acceptance |
|---|---|---|---|
| PROD-RISK-001 | “Basic timeline” lacks frozen gesture and snap semantics | Sample-accurate engine feels unpredictable; undo intent is ambiguous | Freeze section 5 semantics and minimum interaction contract before UI/audio split |
| PROD-RISK-002 | Gain-stage flow has no metering/clipping feedback | Golden task can be completed only nominally, with unusable output | Provide minimal output peak/clipping state and numeric gain; do not pull the full R2 mixer into R0 |
| PROD-RISK-003 | Playback preview and offline render use different graph/envelopes | Producer approves one sound and exports another | Golden reference test renders the same snapshot and compares preview capture/known probes |
| PROD-RISK-004 | Import/analysis success is shown before durable CAS/metadata completion | Producer edits unavailable or corrupt media | Explicit importing/ready/failed/cancelled states; edits only target a durable validated asset |
| PROD-RISK-005 | Crossfade defaults hide curve/overlap decisions | Loudness dip/jump or phase surprise | Visible curve/participants; multiple fixture types; independent listening |
| PROD-RISK-006 | AI mock resembles a real provider | False product-quality and privacy assumptions | Persistent `Local Mock — no model inference/no network` label and capability metadata |
| PROD-RISK-007 | Rights workflow is added only at final export | Late blocker wastes producer time | Show rights state at import, recipe/run preview, inspector, and export; preserve private editing |
| PROD-RISK-008 | Skeleton interchange produces technically valid but empty/misleading artifacts | False compatibility claim and unusable handoff | Resolve PROD-A-003; InterchangeReport names limitations; validate with independent parser |
| PROD-RISK-009 | Autosave/recovery not exercised in golden flow | Demo passes while real sessions lose work | Add crash/failure recovery scenario before production-quality claim (FR-011, NFR-025, NFR-039) |
| PROD-RISK-010 | Keyboard/accessibility deferred because R0 is “only a slice” | Core flow must later be redesigned and PM timing is distorted | Include keyboard/focus/name requirements in first controls; test at 100%/200% scale |
| PROD-RISK-011 | Action count derived from internal command telemetry | Inflated productivity claim | Use the human-action definition in PROD-METRIC-001 and retain raw observation notes |
| PROD-RISK-012 | R1 scope begins before R0 feedback | Foundational edit model hardens without producer validation | Require a completed golden session and issue triage before approving next increment |

## 10. Concrete exit criteria for AG-01 approval

AG-01 can approve the Foundation workflow only when all are true:

1. `PROD-R0-001` through `PROD-R0-012` have indexed evidence and no result is inferred from compilation alone.
2. Original source hashes are unchanged through the complete flow; every materialized transform is derived and linked.
3. Move/trim/split/fade/crossfade/gain semantics pass unit/property/reference-render tests, save/reopen, and independent audible review.
4. Every golden UI control invokes a real validated command; failures, cancellation, and offline state are visible and actionable.
5. Undo/redo and AI apply are atomic from the producer's perspective and return to the verified semantic/audible state.
6. The producer can inspect recipe revision, input selection, mock identity, rights decision, and provenance without reading logs or project internals.
7. Export policy is enforced for WAV, stems, MIDI skeleton, and all alternate adapter/CLI routes; outputs carry manifest/report limitations.
8. A clean scripted golden run records actions, active/wait/recovery time, audible criteria, failures, OS/hardware/build, and artifact hashes.
9. No time-saving, AI-quality, rights-clearance, interchange-completeness, or platform-support claim exceeds its evidence label.
10. AG-08 independently reruns the workflow and at least one negative path; AG-01 reviews the audible and interaction evidence.

## 11. Open blockers and requested AG-00 decisions

| Blocker | Owner(s) | Required decision |
|---|---|---|
| PROD-BLK-001 `[B]` R0 versus broad YAML MVP scope | AG-00 | Record PROD-A-001 and prevent R1 work from entering the Foundation task graph |
| PROD-BLK-002 `[B]` MIDI skeleton has no minimum musical/data contract | AG-00 + AG-10 + AG-04 | Resolve PROD-A-003 before interface freeze and fixture creation |
| PROD-BLK-003 `[B]` Crossfade representation/default curve is not frozen | AG-02 + AG-04 + AG-01 | Select explicit relationship/envelope schema and curve/version behavior |
| PROD-BLK-004 `[B]` “gain-stage” lacks minimum R0 feedback contract | AG-01 + AG-02 + AG-06 | Approve numeric gain plus output peak/clipping feedback without broadening to an R2 mixer |
| PROD-BLK-005 `[B]` No legal golden fixtures or evidence manifest exist | AG-01 + AG-07 + AG-08 | Create/approve fixture rights, hashes, ground truth, and audible protocol in a scoped task |
| PROD-BLK-006 `[B]` Git was initialized during the audit but had no committed baseline at final inspection | AG-00 + AG-09 | Establish a reviewed baseline and integration evidence before implementation merges or review claims |

No source interface is changed by this audit. This report is ready for AG-00 synthesis into the Foundation plan, interface registry, risk register, product-gap ledger, and task board.
