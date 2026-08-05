# 08 — Headless Foundation Checkpoint Evidence

Date: 2026-08-05  
Host: macOS 12.7.6 x86_64  
Branch: `agent/r0-foundation-implementation`  
Status: `implemented_tested` on the recorded host; not a release claim

## Git checkpoints

| Commit | Scope |
|---|---|
| `1135bef` | Atomic project commands, compensating undo/redo, SQLite WAL log/materialization, and immutable CAS. |
| `8c358bc` | Standard-library C++20 render kernel and real-time conformance harness. |
| `91ec32f` | Immutable prompt/recipe services, deterministic offline mock, fail-closed rights, and interchange reports. |
| `f7a5c68` | Executable headless Foundation orchestration and machine-readable evidence. |
| `a6bc8db` | Checked WAV probe/decode and deterministic float32/PCM24 writer integrated behind rights authorization. |

## Reproduction

Run from the repository root with the pinned Rust 1.97.1 toolchain available on `PATH`:

```sh
scripts/check-foundation.sh
```

The gate runs formatting, locked/offline workspace tests, strict Clippy, the headless smoke command,
C and C++ frozen-header checks, the CMake/Ninja native build, CTest, and `git diff --check`.

The 2026-08-05 checkpoint passed:

- 36 Rust unit tests across the workspace;
- strict workspace Clippy with warnings denied;
- one complete `amp-cli smoke` integration run;
- native CMake/Ninja build and CTest;
- prior AddressSanitizer and UndefinedBehaviorSanitizer native run, with leak detection unavailable
  on the Monterey host as already recorded.

## Stable owned-fixture artifacts

The smoke command writes ignored local evidence under `.amp-work/foundation-smoke/output/`.
Application-created UUIDv7 project, trace, decision, and authorization identifiers change on every
run; deterministic content artifacts do not.

| Artifact | SHA-256 | Bytes | Validation |
|---|---|---:|---|
| Owned PCM16 source WAV | `f33c27764e56d1c6b80cfb26005f2702978d6614cf42a38b28fb58cae17130c4` | 1,004 | Immutable CAS hash and length. |
| Offline mock WAV | `25b8704874a6d5c3efa653f1582962230962270439a2d0b605c40b2f28c37dc6` | 1,004 | Provider sink binding plus immutable CAS verification; no network. |
| Float32 WAV adapter output | `18cebb1466e689dda57ad7c4da278cab1677516b4dce673c8981b50249e56b8d` | 1,964 | Fresh `ExportMaster` policy permit; exact hash; independent probe and full 480-frame decode. |
| Type-1 MIDI skeleton | `8ac9b189dfe8380bd7b877056090b2d5df114fe66c55982d5e91bdd2cbf280cf` | 54 | Fresh `ExportMidi` policy permit; independent SMF validation; two exact report items. |

The project evidence also verifies revision 3, exactly three append-only edit/undo/redo command
groups, replay equality, and reopen equality. Provider execution and both export routes are denied
ambient filesystem/network authority and use separately evaluated policy decisions.

## Explicit non-claims and remaining gates

- The WAV output uses a deterministic conformance `AudioFrameSource`; the C++ multitrack graph is
  not yet wired into the Rust WAV writer. This is not a completed project master render.
- WAV support is limited to checked RIFF PCM16/PCM24/float32 decode and float32/PCM24 write below the
  RIFF size limit. RF64, WAVEX, BWF, PCM8/PCM32, float64, resampling, and metadata preservation remain.
- FLAC and MP3 remain blocked on the recorded codec/license/deployment decision.
- DAWproject and aligned stems remain explicit failed reports, not supported exports.
- Provenance/manifest transitive closure, desktop UI/accessibility, CoreAudio/WASAPI, Apple Silicon,
  Windows, packaging, signing, notarization, clean-machine, reliability, and producer-value evidence
  remain incomplete or blocked.
