# Portable audio-device lifecycle

`amp-audio-device` owns the OS-neutral playback controller and deterministic null backend for
CD-010-04. It implements exact negotiation facts, two-phase stop/close, endpoint-returning open
failures, monotonic transport commands, relevant-event filtering, acknowledged-position capture,
explicit seek-before-resume recovery, and retained endpoint ownership when a reopen fails.

`NullAudioBackend` is a synchronous non-RT test/offline clock. It accepts already allocated planar
buffers and drives the same `AudioRenderEndpoint` used by native adapters. Its inventory can add or
remove profiles and inject default/format/invalidation events for bounded fault tests.

This crate contains no CoreAudio, WASAPI, COM, Objective-C, filesystem, decoder, UI, or project-state
types. Passing its tests proves the portable lifecycle contract only; it does not approve native
audio support.

```sh
cargo test -p amp-audio-device --all-targets --locked --offline
cargo clippy -p amp-audio-device --all-targets --locked --offline -- -D warnings
```
