# ADR-0009: Checked Project-to-Native Render Bridge

- Status: accepted for R0 graph-connected offline render
- Date: 2026-08-06
- Requirements: FR-060 through FR-062, FR-201 foundation, NFR-001 through NFR-007, NFR-023
- Extends: ADR-0004

## Decision

A dedicated Rust crate, `amp-audio-bridge`, compiles validated canonical `ProjectState` selections
into the frozen `amp/audio_engine_v1.h` C ABI and exposes native offline rendering as the existing
safe `AudioFrameSource` port.

The bridge must:

- recompute and compare the project tree hash before graph compilation;
- use canonical sequence, track, and clip order as native summing order;
- reject duplicate/missing selections, unsupported track/media/layout/sample-rate combinations,
  source corruption, invalid ranges, and configured warming-limit overflow;
- decode and warm immutable PCM only on the non-real-time controller;
- pass only temporary pointer arrays to native functions that synchronously deep-copy their inputs;
- keep all FFI declarations, raw layouts, unsafe calls, and engine destruction private;
- process one exclusive native engine synchronously for offline rendering;
- stage a complete deterministic WAV and independently decode/verify it before authorization and
  publication;
- retain the frozen public C ABI instead of introducing Rust layout or ownership into the native
  contract.

The bridge uses the exact pinned `cc` build dependency to compile the same C++20 kernel source used
by CMake. Strict floating-point flags disable contraction/fast-math changes in this path.

## Consequences

- Canonical state, native render semantics, WAV output, and rights publication are connected without
  exposing unsafe APIs to the application.
- Master and stem selection use separate immutable native snapshots, keeping the v1 kernel small.
- The current implementation deep-copies bounded decoded PCM. Worker-fed streaming rings and SRC
  remain later media work.
- ABI layout and toolchain behavior require Apple Silicon and Windows qualification in CD-030.

## Rejected alternatives

- Duplicating the audio algorithm in Rust for offline export.
- Passing canonical Rust structures directly across FFI.
- Parsing project JSON inside C++.
- Reading/decoding files or evaluating rights from the audio callback.
- Publishing a file before independent decode and fresh authorization.
