# ADR-0004: Audio Graph, Backends, and Render Determinism

- Status: accepted for R0 interfaces
- Date: 2026-08-05
- Requirements: DEC-004, DEC-011, DEC-017, NFR-001 through NFR-007, NFR-023, FR-044, FR-060 through FR-062

## Decision

The C++20 `AudioRenderKernel` owns summing, clip source ranges, gain, fades/crossfades, transport boundaries, and offline processing. It consumes an immutable `CompiledGraph` containing stable node order, precomputed channel maps/buffer offsets/curve data, a maximum block size, and references to prefilled bounded PCM rings.

Graph compilation and warming occur on a non-RT thread. A pending snapshot is published by one atomic exchange at a block boundary. The callback acknowledges an epoch; old graphs are destroyed only by a non-RT reclaimer. Callback-side shared ownership and last-reference destruction are forbidden.

CoreAudio AUHAL and WASAPI `IAudioClient3` implementations are thin `AudioDeviceBackend` adapters. They own enumeration, negotiation, buffer/timestamp translation, lifecycle, and device events. Device IDs/preferences remain local and do not mutate canonical project state. R0 Windows supports one WASAPI endpoint; ASIO and unsynchronized multi-device output are out of scope.

Every successful device open returns the exact selected local endpoint, effective shared/exclusive mode, sample rate, portable layout, explicit output-channel count, callback bound, nominal buffer, latency, clock domain, and a closed fallback code. The result is invalid if the explicit output-channel count disagrees with the layout or if a buffer bound is zero. Human-readable fallback diagnostics are optional and never drive behavior.

The render callback and its non-RT transport handle travel as one `AudioRenderEndpoint` with an
exact portable stream format. Device `open` returns the endpoint with a typed failure when
negotiation fails, and `close` returns it only after callback quiescence. This ownership correction
prevents a failed recovery attempt from consuming the warmed render engine. Transport commands use
a bounded SPSC queue and monotonic sequences; process status acknowledges both transition sequence
and resulting integer-sample position so device recovery can resume explicitly without mutating
project state.

Media decoders execute on workers and feed bounded PCM rings. WAV is implemented first for owned fixtures. MP3/FLAC libraries are selected only after license/security/deployment approval.

Fade curve v1 is linear amplitude. For a fade of `N >= 2` frames over a half-open clip range, fade-in gain is `i/(N-1)` and fade-out gain is `1-i/(N-1)` for `i=0..N-1`; outside the fade it is unity. Crossfade v1 is explicit and complementary linear over `N >= 2` overlap frames: left is `1-i/(N-1)` and right is `i/(N-1)`. A participating clip-edge fade may not overlap an explicit crossfade in v1, avoiding hidden envelope multiplication. Both store integer sample lengths and a stable curve/version ID.

Repeat determinism requires identical WAV bytes for a frozen build, architecture, graph, dependencies, inputs, seed, and settings. Cross-platform conformance uses measured sample-domain tolerance; bit identity is not assumed. Strict floating-point flags, fixed summing order, fixed block size, versioned algorithms, and explicit dither seed are required.

Device shutdown is two-phase: request stop, wait on a non-RT thread for callback quiescence, then close and destroy the returned render entrypoint on that non-RT thread. Decoder blocks have an explicit first frame, frame/channel shape, and end-of-stream flag; implementations reject noncontiguous frames, channel-length mismatch, oversized blocks, and ambiguous partial EOF. Seek either positions the next decoded frame exactly or returns a typed unsupported/error result.

## Rejected alternatives

- Decoding or page-fault-dependent media reads in the callback.
- Platform codecs/SRC as the canonical offline path.
- Backend-native types in the graph/domain.
- Webview ownership of audio engine/clock.
- Inferring a crossfade solely from overlapping clip drawing order.
