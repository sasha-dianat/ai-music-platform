# CD-000 Ledger Addendum

Date: 2026-08-06
Status: pending canonical-ledger merge during review

The local patch layer could not reopen the inherited canonical ledger files in this worktree. These
entries are versioned here so no phase evidence is lost. The integration reviewer should merge them
into the named canonical ledgers without changing their meaning.

## Release evidence index

Portable headless Foundation flow — `implemented_tested`: `amp-cli smoke`, workspace tests, strict
Clippy, and JSON evidence bind project/CAS/provider/policy/WAV/manifest/MIDI results. Limitations:
current host and owned fixture only; WAV is not yet a graph-connected multitrack render; no desktop,
FLAC/MP3, stems, package, Apple Silicon, or Windows evidence.

Trust/interchange services — `implemented_tested`: immutable prompt/recipe, deterministic offline
mock, transitive lineage/rights closure, fail-closed decisions, permit freshness, canonical WAV
manifest, MIDI validator, and explicit unsupported reports. Limitations: MIDI remains a one-note/tempo
conformance profile; supported DAWproject/stems remain incomplete; provenance records claims and
lineage but does not prove external truth.

## Product gap ledger

- Prompt/mock deterministic lineage: transitive asset lineage and derived-rights closure now pass;
  evidence `implemented_tested`.
- Rights/provenance export gate: freshness/replay denial, transitive closure, bound canonical manifest,
  and separately authorized WAV/manifest/MIDI publication now pass; evidence `implemented_tested`.

## Integration log

2026-08-06 — CD-000 source/evidence reconciliation and CD-010-01 provenance/manifest closure:
`implemented_tested`, pending review. Frozen v1 project/asset/provenance/rights/export contracts remain
unchanged. Evidence: 39 Rust tests, strict Clippy, Foundation WAV/manifest/MIDI smoke, native build and
CTest 1/1. The exact CLI/rights recovery plus reconstructed domain graph validation occurred in a safe
GitHub-backed worktree; the damaged checkout remains untouched.

## Decision log

- DLOG-012 accepted: R0 through R5 and every required production module/extension define the final
  commercial scope, while implementation continues through dependency-gated increments. R1 Workbench
  is an internal milestone; only CD-140 may declare complete v1.0 distribution readiness.
- DLOG-013 accepted: preserve the damaged external-drive checkout read-only and execute from new
  GitHub-backed worktrees until replacement is approved. The original remains recovery evidence, not
  a development source.

## Risk register

- RISK-001 revised: full R0–R5 target causes uncontrolled parallel scope. Severity critical. Mitigate
  with the complete-platform board plus dependency-gated vertical slices; current implementation stays
  R0. State active.
- RISK-012 new: external-drive Git objects or working files corrupt again and destroy uncommitted work.
  Severity critical. Preserve the checkout read-only, use GitHub-backed worktrees, and push coherent
  checkpoints. State controlled.

## CD-010-02 graph-render update

Release evidence — graph-connected master/stem render is `implemented_tested` on the current host:
canonical project tree and selected tracks compile through the checked Rust/C ABI bridge into the
native C++20 kernel; independent decode verifies timing, peak/clipping, master sum, repeat bytes, and
32/64-frame block invariance. Rights denial creates no output and permit replay fails. Evidence:
`docs/implementation/12-cd-010-02-execution.md`.

Product gap — the prior conformance-only WAV source limitation is closed for the tested owned
two-track fixture. Remaining gaps are compressed media/SRC, worker rings beyond bounded fixture
warming, live devices, desktop flow, platform qualification, and audible/independent review.

Integration log — 2026-08-06: CD-010-02 `implemented_tested; pending review`. Added
`amp-audio-bridge`, the graph-smoke CLI path, independent WAV verification, mandatory gate coverage,
and multitrack native tests without changing the public C ABI.

Risk — RISK-013 new: FFI layout or lifetime drift could invalidate the native bridge. Severity high.
Mitigate with `repr(C)` private mirrors, frozen ABI v1, deep-copy calls, confined reviewed unsafe
blocks, C/C++ header checks, native tests, Rust end-to-end tests, and cross-platform qualification in
CD-030. State controlled on the tested host.

## CD-010-03 WAV waveform-cache update

Release evidence — the bounded dependency-free WAV waveform cache is `implemented_tested` on the
current host. The same verified immutable CAS sources used by graph warming generate deterministic,
block-boundary-invariant min/max/RMS pyramids with content-derived keys, immutable objects, atomic
indexes, verified bounded reads, quarantine, and regeneration. Evidence:
`docs/implementation/13-cd-010-03-execution.md`.

Integration log — 2026-08-06: CD-010-03 WAV/cache scope `implemented_tested; pending review`. Added
the frozen peak-cache/cancellation contracts, `amp-peak-cache`, integrated graph-smoke evidence, and
malformed-media, discontinuity, seek, cancellation, low-disk, corruption, Unicode, and removed-volume
fixtures. No decoder/cache/file I/O entered the RT callback.

Decision — BLK-003 remains active. The versioned candidate and missing-evidence packet is
`docs/implementation/media-codec-src-decision-matrix.yaml`; MP3, FLAC, metadata, RF64/BWF, and SRC
remain unimplemented and may not be claimed or integrated before owner/legal approval.

## CD-010-04 portable playback/device-recovery update

Release evidence — the warmed native graph is now a live `AudioRenderEndpoint` with exact format,
borrowed callback planes, a fixed bounded transport queue, and acknowledged sequence/position facts.
The portable controller/null backend enforce endpoint-returning failed opens, exact negotiation,
two-phase shutdown, relevant-event recovery, explicit-position resume, and retry after device return.
Evidence: `docs/implementation/14-cd-010-04-execution.md`.

Integration log — 2026-08-06: CD-010-04 portable playback scope `implemented_tested; pending review`.
The native queue tests play/pause/seek/loop ordering, queue saturation/recovery, and callback
allocation invariants. The null backend proves lifecycle and fault behavior without platform types.

Decision — BLK-004 remains active. Compilation and null-backend evidence cannot approve native
audio. AUHAL/CoreAudio and MMDevice/WASAPI implementations plus physical unplug/default/format/
sleep-wake, RT-safety, latency, and soak matrices remain required by
`docs/implementation/audio-device-runtime-matrix.yaml`.

## CD-010-05 portable project/migration/recovery update

Release evidence — local SQLite v1 now migrates through a verified content-addressed online backup
into schema v2 with an immutable migration/recovery ledger. Startup validates database/schema
integrity and canonical command replay, repairs only a valid replayed materialized head, and fails
closed on log corruption. Collected package v1 deterministically transports genesis, complete command
history, and the CAS objects required by both current state and undo. Evidence:
`docs/implementation/15-cd-010-05-execution.md`.

Integration log — 2026-08-06: CD-010-05 `implemented_tested; pending review`. Added 11 focused
project-store tests, a bounded package failure corpus, and the mandatory `project-recovery-smoke`
source/export/fresh-import/exact-re-export/reopen flow.

Decision — semantic schema/package v1 is the only released major and remains readable. SQLite v1/v2
are materialization revisions, not substitutes for the three prior semantic-major readers required
once those majors exist. Cross-platform round trips, process-kill/disk-full faults, explicit restore,
autosave scheduling, and full structured interchange remain later gates. The authoritative claim
boundary is `docs/implementation/project-version-recovery-matrix.yaml`.

## CD-010-06 supported R0 interchange update

Release evidence — a bounded deterministic DAWproject 1.0 ZIP now carries official-schema-valid
audio-arrangement XML, collected hash-verified WAV media, a canonical AMP sidecar, and explicit loss
dispositions. The owned Type-1 SMF fixture imports and exports exactly. PCM24 BWF v2 stems are
consolidated only after sample start/rate/channel/frame alignment and canonical manifest validation.
Evidence: `docs/implementation/16-cd-010-06-execution.md`.

Integration log — 2026-08-06: CD-010-06 `implemented_tested; pending independent and external
review`. Added strict ZIP/CRC/path limits, BWF/RF64 header arithmetic, corrupt/misaligned failure
fixtures, `interchange-smoke`, pinned official DAWproject schemas, XSD validation, and ZIP testing to
the mandatory gate.

Decision — the supported claim is limited to the exact profiles in
`docs/implementation/interchange-r0-profile-matrix.yaml`. General third-party DAW import, external
DAW round-trip, broad editable MIDI, large-file RF64/BW64, and cross-platform evidence remain later
gates. The only remaining CD-010 implementation slices require the external inputs recorded as
BLK-003 (licensed codec/SRC choices) and BLK-004 (native device build/runtime laboratories).
