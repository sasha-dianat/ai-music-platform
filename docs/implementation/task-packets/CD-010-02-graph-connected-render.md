# CD-010-02 — Graph-Connected Deterministic Render

Issue: #9
Status: ready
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

1. Freeze the v1 bridge contract for sample rate, channel layout, block size, clip/source offsets,
   gain, mute, fades, crossfades, selected tracks, output buffers, and stable errors.
2. Compile validated project state into immutable preallocated native graph snapshots; reject missing
   media, overflow, invalid ranges, unsupported layouts, and stale project hashes before rendering.
3. Feed decoded owned PCM fixtures through bounded non-RT buffers; render master and stems across
   multiple block sizes without callback allocation, lock, I/O, logging, or policy calls.
4. Stream checked PCM into the existing deterministic float32/PCM24 WAV writer only after render
   completion; bind exact hashes to fresh export authorizations/manifests.
5. Independently decode outputs and verify frame count, sample timing, peak/clipping, silence, channel
   layout, stem selection, repeat byte hash, and block-boundary invariance.
6. Add failure tests for missing/corrupt media, invalid graph, overflow, cancellation, partial output,
   stale authorization, disk error, and attempted permit replay.

## Exit gate

- two or more tracks with distinct owned tone/impulse fixtures render at exact sample positions;
- move, trim, split, gain, mute, fade, and crossfade semantics match domain commands audibly and
  numerically;
- master equals the declared sum/tolerance and selected stems contain only selected tracks;
- identical frozen input/build/architecture produces byte-identical output;
- render result is invariant across declared block sizes within the exact/tolerance policy;
- no callback invariant violation under instrumented native tests;
- rights denial publishes no partial master, stem, or manifest;
- AG-01 audible seam review and AG-08 independent negative rerun pass;
- release evidence remains limited to the tested host until CD-030.
