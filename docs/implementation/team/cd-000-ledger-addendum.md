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
