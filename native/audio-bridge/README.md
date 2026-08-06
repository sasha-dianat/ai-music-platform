# Native audio bridge

`amp-audio-bridge` is the checked application boundary between canonical Rust project state and the
frozen C++20 `amp/audio_engine_v1.h` ABI.

It validates the project tree hash and export selection, compiles stable track/clip order, decodes
verified immutable WAV assets off-thread, applies explicit warming limits, deep-copies PCM and graph
data into the native engine, and returns either deterministic planar blocks to the WAV writer or a
prepared live `AudioRenderEndpoint`. The live endpoint uses borrowed device planes without Rust-side
callback allocation and exposes a bounded non-RT play/pause/seek/loop control handle.

Unsafe code is intentionally confined to private FFI declarations, calls, and destruction. Each
unsafe block documents pointer lifetime and ownership. No raw type or engine handle is public.

Run focused checks with:

```sh
cargo test -p amp-audio-bridge
cargo clippy -p amp-audio-bridge --all-targets -- -D warnings
cargo run -p amp-cli -- graph-smoke .amp-work/graph-smoke
```

Current limits: WAV only, project-rate sources, mono duplication or exact output-channel assets,
bounded full-asset warming, and host-scoped determinism/lifecycle evidence. Native CoreAudio/WASAPI
adapters and their physical-device qualification remain separate platform work.
