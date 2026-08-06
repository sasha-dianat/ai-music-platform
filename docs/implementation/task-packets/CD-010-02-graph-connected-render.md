# CD-010-02 — Graph-Connected Deterministic Render

Issue: #9
Status: implemented_tested; pending AG-01 audible review and AG-08 independent rerun
Owner: AG-02
Reviewers: AG-01, AG-03, AG-04, AG-08

## Vertical slice

```text
portable ProjectState/Sequence selection
→ immutable compiled audio graph snapshot
→ native block renderer
→ checked planar/interleaved PCM bridge
→ deterministic WAV master and selected-track stems
→ independent decode/peak/clipping verification
→ rights-authorized publication and manifest binding
```

This slice proves one audible, deterministic project-to-file path. It excludes compressed codecs,
live device adapters, desktop UI, advanced DSP, mastering, and R1 AI features.

## Component disposition

- Reuses as-is: C-004 ProjectCore, C-008 MediaEngine WAV decode, C-009 graph contracts, C-010 native
  render kernel, C-012 WAV writer, C-037/C-038 export gate and manifest.
- Modifies: `native/audio-engine`, `native/media`, the narrow application/FFI render bridge, CLI
  conformance command, and Foundation evidence.
- Creates: versioned graph compiler/bridge fixtures, multitrack render selection, stem naming/profile,
  independent result verifier, and golden-session audio fixtures.

## Implementation tasks

- [x] Freeze the v1 bridge contract for sample rate, channel layout, block size, clip/source offsets,
   gain, mute, fades, crossfades, selected tracks, output buffers, and stable errors.
- [x] Compile validated project state into immutable preallocated native graph snapshots; reject missing
   media, overflow, invalid ranges, unsupported layouts, and stale project hashes before rendering.
- [x] Feed decoded owned PCM fixtures through bounded non-RT buffers; render master and stems across
   multiple block sizes without callback allocation, lock, I/O, logging, or policy calls.
- [x] Stream checked PCM into the existing deterministic float32/PCM24 WAV writer only after render
   completion; bind exact hashes to fresh export authorizations/manifests.
- [x] Independently decode outputs and verify frame count, sample timing, peak/clipping, silence, channel
   layout, stem selection, repeat byte hash, and block-boundary invariance.
- [x] Add failure tests for missing/corrupt media, invalid graph, overflow, cancellation, partial output,
   stale authorization, disk error, and attempted permit replay.

## Exit gate

- [x] Two tracks with distinct owned tone/impulse fixtures render at exact sample positions.
- [ ] Move, trim, split, gain, mute, fade, and crossfade semantics match domain commands audibly and
  numerically. Numerical and file evidence pass; AG-01 audible review remains.
- [x] Master equals the declared sum/tolerance and selected stems contain only selected tracks.
- [x] Identical frozen input/build/architecture produces byte-identical output.
- [x] Render result is invariant across 32- and 64-frame blocks.
- [x] No callback allocation/free under the instrumented native test.
- [x] Rights denial publishes no partial master, stem, or manifest.
- [ ] AG-01 audible seam review and AG-08 independent negative rerun pass.
- [x] Release evidence is explicitly limited to the tested host until CD-030.

## Execution evidence

- Implementation record: `docs/implementation/12-cd-010-02-execution.md`.
- Safe bridge: `native/audio-bridge`; all FFI unsafety is confined to its private wrapper.
- Conformance command: `cargo run --locked --offline -p amp-cli -- graph-smoke
  .amp-work/graph-smoke`.
- Stable WAV hashes across independent runs:
  - master: `sha256:92e7aa37a9c1a291116d4f1cb1708da00ce445b4421bf33ee0e5465ffba0fca6`;
  - tone stem: `sha256:84289ac4155cc119545f1eb20ca16defcedd1d759b4742a682ea56a13bf45926`;
  - impulse stem: `sha256:98f9b2d5a3ecd5e2e8c3190c05ae5aba2ff9cd19fa1b047323b00b967876bafc`.
- Full gate: 44 Rust tests, strict workspace Clippy, both headless smoke paths, native build, and
  CTest 1/1 containing 13 native cases.
