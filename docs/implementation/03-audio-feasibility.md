# 03 — R0 Real-Time Audio, Media, and Offline-Render Feasibility Audit

- Date: 2026-08-05
- Role: AG-02 Real-Time Audio/DSP, with AG-03 platform consultation
- Review request: AG-00 synthesis
- Scope: R0 import/playback/basic edits/offline WAV render and backend skeletons
- Status: `designed`; no audio/media implementation or runtime evidence exists

## Evidence legend

- **[OBSERVED]** Reproduced from the repository or current host.
- **[AUTHORITATIVE]** Required by the master prompt, handbook, or core YAML.
- **[VERIFIED-DOC]** Supported by linked first-party/vendor documentation.
- **[INFERENCE]** Engineering conclusion; must still be implemented and tested.
- **[PLANNED]** Test or artifact does not exist yet.
- **[BLOCKED]** Needs an unavailable decision, machine, dependency approval, or artifact.

## Executive verdict

The R0 audio slice is feasible without a plugin host, recording engine, time stretching, or a webview-resident audio engine. The minimum viable architecture is a shared C++20 graph/render kernel driven by either a CoreAudio AUHAL adapter, a WASAPI event-driven adapter, or an offline clock. Compressed sources are decoded and prefetched on worker threads into bounded rings; the audio thread only consumes resident PCM. Timeline edits compile a replacement immutable graph snapshot and publish it at a block boundary.

The hard problem is not basic summing or fades. It is proving that every source/cache/control transition remains bounded and nonblocking during device changes, seeks, underruns, and graph swaps, while the offline path remains repeatable across block sizes and architectures. The design below is acceptable; any implementation that performs allocation, destruction, locking, file access, logging, decoder calls, IPC, or model/network work on the render callback receives an `RT-VETO`.

## Requirements covered

| Requirement | Feasibility obligation |
|---|---|
| FR-005, FR-008, FR-009, FR-020 | MP3/FLAC/WAV import; metadata; peaks/proxy cache; sample-rate/bit-depth/channel conversion. |
| FR-044, FR-045 | Device hot-plug/default-device recovery; macOS aggregate awareness; documented Windows multi-device strategy. |
| FR-060 through FR-062, FR-078, FR-080 | Sample-accurate move/trim/split, fades/crossfades, gain, audition/loop handling. |
| NFR-001 through NFR-007 | No callback allocation/lock/blocking/I/O/network/model/UI/logging; 32–2048 where supported; float32 engine; performance baselines. |
| NFR-023, NFR-025, NFR-035, NFR-037 | Declared render tolerance; platform failure cannot corrupt project; bounded 8-hour memory; evidence labels. |
| DEC-004, DEC-011, DEC-017 | Shared C++20 RT core; separate planes; CoreAudio/WASAPI thin backends. |
| INV-001 through INV-004, INV-009, INV-010 | Immutable assets/derivations; commands only; path-neutral state; equal normalized commands yield equal semantic state. |
| AS-001, AS-003, AS-012, AS-020 | Import/edit/export; offline; device loss; eight-hour reliability. |

## Proposed R0 audio boundary

```text
project commands / transport / device UI                 non-RT
                    |
        graph compiler + media coordinator               non-RT
          |                          |
 immutable CompiledGraph       decoder/prefetch workers  non-RT
          |                          |
 atomic/epoch publication      bounded SPSC PCM rings
          \__________________________/
                       |
             AudioRenderKernel::process()                RT-safe
             /               |              \
     CoreAudio adapter   WASAPI adapter   OfflineClock
          RT                   RT           non-RT driver,
                                              same kernel
```

The renderer owns musical semantics. Backends own only device enumeration, negotiation, buffer/timestamp translation, start/stop, and device notifications. Decoder libraries, the project database, rights policy, UI, structured logging, and IPC never enter the callback call graph.

## Version 1 interface recommendations

These shapes are recommendations to AG-00 for interface freeze; no schema or source is changed here.

### `AudioDeviceBackend`

Control-thread methods:

```text
enumerate() -> DeviceDescriptor[]
probe(device_id) -> DeviceCapabilities
open(DeviceRequest, RenderEndpoint) -> NegotiatedStream | DeviceOpenFailure(RenderEndpoint)
start() / request_stop() / close()
poll_events() -> DeviceEvent[]
```

`RenderEndpoint` pairs exact stream-format/callback bounds, callback ownership, and a cloneable
non-RT transport handle. A failed open returns that endpoint to the controller; consuming and losing
the render engine on a recoverable device-open failure is forbidden. `close()` likewise returns the
endpoint only after callback quiescence.

`DeviceRequest` must distinguish requested from required values: device ID, sample rate, channel layout, buffer range, shared/exclusive preference, and output/input enablement. `NegotiatedStream` returns the exact device format, maximum frames per callback, effective latency components, clock domain, and fallback/reason codes. None of these native details belong in canonical project state.

RT entrypoint:

```text
process(ProcessBlock) noexcept -> ProcessStatus

ProcessBlock:
  input/output channel spans
  frames <= negotiated_max_frames
  device sample position if valid
  monotonic host timestamp if valid
  discontinuity/silence flags
```

The entrypoint accepts borrowed, already-described buffers. It cannot resize, throw, retain COM/Objective-C objects, format a message, or allocate an error. `ProcessStatus` is a small value; diagnostics are incremented in fixed atomic counters or written to a bounded SPSC event ring for later non-RT formatting.

### `CompiledGraph`

The immutable graph snapshot contains:

- validated acyclic schedule and stable node order;
- channel maps and precomputed mix matrices;
- fixed scratch-buffer offsets and maximum block size;
- integer timeline/sample positions and clip source offsets;
- latency values and compensation schedule;
- fade/crossfade curve IDs, version, and precomputed coefficients/state;
- source-reader handles bound to prefilled PCM rings, never files/decoders;
- transport/loop configuration for the next safe boundary;
- an algorithm version used by render evidence.

The control thread allocates and warms a new snapshot. Publication uses one atomic pointer/index exchange at a block boundary. Retirement uses an epoch or acknowledgement returned to a non-RT reclamation queue. A callback-side `shared_ptr` decrement is forbidden because the final release can destruct/free on the callback.

### Media ports

```text
MediaProbe: bounded header/metadata inspection outside RT
MediaDecoder: open immutable byte source; seek/decode frames outside RT
PcmPrefetcher: worker-owned decoder -> bounded SPSC frame ring
PeakBuilder: deterministic multiresolution min/max/RMS cache
AudioFileWriter: canonical WAV/RF64/BWF serialization outside RT
```

All ports accept a content hash plus an opened/scoped immutable asset stream, not a canonical absolute path. Cancellation is cooperative outside RT. A corrupt/truncated/unsupported file produces a typed error and no partially committed derived asset.

## CoreAudio adapter feasibility

### Recommended R0 approach

- Use the macOS HAL Output Audio Unit (AUHAL) to bind one selected `AudioDeviceID` to the shared render entrypoint. Apple documents AUHAL as the Audio Unit layer over an `AudioDevice`, including input enablement and render callbacks ([Apple TN2091](https://developer.apple.com/library/archive/technotes/tn2091/_index.html)). **[VERIFIED-DOC]**
- Negotiate the device's nominal sample rate, stream format, channel layout, buffer-frame range/current size, safety offset, and latency on a control thread. Preallocate for the negotiated maximum frames. **[INFERENCE]**
- Prefer non-interleaved float32 at the kernel boundary. If the hardware cannot expose it, perform a fixed, preallocated conversion in the adapter; never allow OS-specific layouts into DSP nodes. **[INFERENCE]**
- Register device/default-device/property listeners that enqueue a small device event to control code. The listener must not rebuild a graph, stop/reopen a device, or log synchronously on the RT path. **[INFERENCE]**
- Treat aggregate devices as discoverable CoreAudio devices and report their clock/sample-rate/channel capabilities. Creating/reconfiguring aggregate devices is outside R0; the adapter must not persist `AudioDeviceID` as project state. **[AUTHORITATIVE]**
- Do not require AudioWorkgroup or any post-Monterey feature. If later used, availability-check it and retain the base callback path. Apple explains that the audio server wakes a real-time render thread each cycle and a missed deadline overloads playback ([Apple Audio Workgroups](https://developer.apple.com/documentation/audiotoolbox/understanding-audio-workgroups)). **[VERIFIED-DOC]**

### CoreAudio failure handling

1. Callback observes a stop/discontinuity flag and emits silence if necessary.
2. Non-RT controller stops/uninitializes/disposes the failed unit.
3. Controller resolves the same logical/local device preference if present, otherwise the current default.
4. It renegotiates format/buffer, rebuilds adapter conversion and prefetch capacity, then resumes from an explicit transport position.
5. Project command log and semantic state are untouched; a device preference remains local-only.

The adapter must test sample-rate changes, buffer-size changes, device removal, default-device change, sleep/wake, aggregate-device selection, and permission denial if input is enabled. **[PLANNED]**

## WASAPI adapter feasibility

### Recommended R0 approach

- Enumerate endpoints using MMDevice and open an `IAudioClient3`/`IAudioRenderClient` on a dedicated native audio thread. Microsoft describes `IAudioClient` as the primary stream interface and `IAudioRenderClient` as the endpoint-buffer writer ([WASAPI stream management](https://learn.microsoft.com/en-us/windows/win32/coreaudio/stream-management)). **[VERIFIED-DOC]**
- Default to shared, event-driven, low-period operation on Windows 11 with `AUDCLNT_STREAMFLAGS_EVENTCALLBACK`. Query the fundamental/minimum/default/maximum periods and choose a supported value; do not assume 128 frames. Microsoft documents that the requested period must be an in-range integral multiple of the fundamental period ([IAudioClient3 period query](https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nf-audioclient-iaudioclient3-getsharedmodeengineperiod)). **[VERIFIED-DOC]**
- The Windows audio thread may block waiting for the WASAPI event before a cycle; `AudioRenderKernel::process` itself may not block. After wake, use `GetCurrentPadding`, `IAudioRenderClient::GetBuffer`, fill exactly the available frames, then `ReleaseBuffer`. Microsoft documents this buffer/padding contract ([Rendering a stream](https://learn.microsoft.com/en-us/windows/win32/coreaudio/rendering-a-stream)). **[VERIFIED-DOC]**
- Assign the audio thread to the appropriate MMCSS task/category, retain and later revert its handle, and ensure COM initialization/lifetime is confined to the adapter thread. **[INFERENCE]**
- Accept the device mix format in shared mode and run the product's explicit, versioned SRC/channel mapper at the adapter boundary. WASAPI shared-mode conversion is limited, while exclusive mode requires a hardware-supported format ([Windows device formats](https://learn.microsoft.com/en-us/windows/win32/coreaudio/device-formats)). **[VERIFIED-DOC]**
- Offer exclusive mode only as an explicit user option with actionable fallback to shared mode. Exclusive access can be disabled or denied and can silence other applications ([Exclusive-mode streams](https://learn.microsoft.com/en-us/windows/win32/coreaudio/exclusive-mode-streams)). **[VERIFIED-DOC]**

### WASAPI recovery

Register `IMMNotificationClient` and session-disconnect notifications outside the render loop. On `AUDCLNT_E_DEVICE_INVALIDATED`, release the stream on the controller/adapter thread, resolve the same or default endpoint according to user preference, reopen, renegotiate, and resume explicitly. Microsoft documents this recovery sequence and the causes of invalidation ([invalid-device recovery](https://learn.microsoft.com/en-us/windows/win32/coreaudio/recovering-from-an-invalid-device-error), [device events](https://learn.microsoft.com/en-us/windows/win32/coreaudio/device-events)). **[VERIFIED-DOC]**

R0 supports one render endpoint. Multiple unsynchronized Windows devices are not an aggregate-device substitute and are out of scope; the local capability report must state this. ASIO is also out of R0 pending license approval.

## Callback invariants

The following are absolute, testable invariants for `AudioRenderKernel::process` and any function reachable from it.

### Forbidden

- heap allocation/free, including hidden container growth, exceptions, locale conversion, Objective-C autorelease, COM allocation, and last-reference destruction;
- mutex, condition variable, semaphore acquisition, blocking atomics, or waiting for another application thread;
- file operations, memory-mapped page faults relied upon as a streaming strategy, decoder calls, database/CAS access, network/model/IPC calls;
- normal logging, string formatting, tracing spans, UI events, or error-object construction;
- dynamic plugin scan/loading, graph construction, resampler/filter coefficient construction, or unbounded retry;
- unbounded loops or work proportional to project size rather than `frames × active_nodes/channels` in the compiled schedule.

Apple explicitly warns that real-time audio render callbacks must return inside a fixed time slice and avoid blocking APIs, synchronous file/network I/O, memory allocation, and Objective-C messaging ([Apple QA1715](https://developer.apple.com/library/archive/qa/qa1715/_index.html)). This R0 applies the same rule to both platform adapters. **[VERIFIED-DOC][AUTHORITATIVE]**

### Allowed

- fixed-size arithmetic over the current block;
- preallocated buffer access;
- bounded SPSC queue pop/push with a defined full/empty policy;
- acquire-load of the pending graph publication token and release-store of an epoch/acknowledgement;
- lock-free atomic integer counters for xrun/underrun/deadline telemetry;
- reading immutable node state and writing node-local preallocated state owned by the audio thread.

### Required enforcement

- A thread-local RT marker and test allocator hooks must fail a test if `new/delete`, `malloc/free`, or an instrumented pool operation occurs in a callback. **[PLANNED]**
- Link/call-graph denylist or wrapper interposition must cover mutex, file, socket, logger, SQLite, decoder, and IPC symbols reachable from RT targets. **[PLANNED]**
- Callback fuzz/stress uses varying valid frame counts from 32 through 2048, zero active sources, maximum R0 active sources, rapid seek/loop/edit publication, ring underrun, and stop/device-loss flags. **[PLANNED]**
- Measure wall time per callback and deadline misses without logging from RT; drain counters after the run. Report p50/p95/p99/max and hardware/OS/build flags. **[PLANNED]**

## Media import and decoder feasibility

### Proposed pipeline

```text
selected file handle
  -> bounded streaming SHA-256 + size limits
  -> validate complete immutable bytes
  -> atomically commit original to CAS
  -> bounded metadata probe
  -> decoder conformance/seek scan
  -> versioned PCM/proxy blocks + deterministic peaks
  -> derived asset records linked to original hash
```

The source is never overwritten. Import cancellation before CAS commit leaves no referenced partial; cancellation after the original CAS commit may leave an unreferenced hash that garbage collection can reclaim only through a separately validated policy.

### Recommended decoder/media stack

- **libsndfile 1.2.2** as the first R0 decoder spike for WAV/WAVEX/RF64, FLAC, and MP3. Its official format/API documentation lists these formats, including broadcast information and RF64 commands ([libsndfile API](https://libsndfile.github.io/libsndfile/api.html), [libsndfile commands](https://libsndfile.github.io/libsndfile/command.html)). **[VERIFIED-DOC]**
- **mpg123 1.33.6** for the libsndfile MPEG dependency where required. The project describes MP3 decoding on macOS and Windows and LGPL-2.1 licensing ([mpg123](https://www.mpg123.de/)). **[VERIFIED-DOC]**
- **TagLib 2.3.1** for independent source metadata/artwork/BEXT/iXML extraction. It supports MP3, FLAC, and WAV and Unicode metadata without a toolkit dependency ([TagLib API](https://taglib.org/api/)). **[VERIFIED-DOC]**
- **libsamplerate 0.2.2** as the initial high-quality offline/adapter SRC candidate, with its CMake-versus-Autotools Apple ABI warning explicitly tested ([libsamplerate releases](https://github.com/libsndfile/libsamplerate/releases)). **[VERIFIED-DOC]**

These are not accepted until the LGPL/MPL distribution strategy, exact transitive set, source hashes, universal slices, Windows DLLs, security status, malformed-input tests, and minimum OS are recorded. **[BLOCKED]**

### Decoder rules

- Decoder libraries run only on worker/offline threads. Playback source nodes consume predecoded resident frames from bounded rings. **[AUTHORITATIVE]**
- Use library virtual-I/O/stream callbacks over a scoped immutable CAS reader so the media domain does not depend on platform paths. **[INFERENCE]**
- Cap metadata length/count, artwork bytes/dimensions, channel count, sample rate, duration/frame count, nesting, and decoded-byte expansion before allocation. Reject integer overflow and contradictory headers. **[INFERENCE]**
- Determine format by validated content/signature, not extension alone. Preserve the original filename and metadata as display/source evidence, never as canonical decoder authority. **[INFERENCE]**
- Preserve unknown source metadata/side data as opaque hashed bytes where practical; normalized editable metadata is a separate derived representation. Never rewrite the original asset to “fix” tags. **[AUTHORITATIVE]**
- Include codec/library version and decode-policy version in proxy, peak, waveform, and render cache keys. **[INFERENCE]**
- Normalize decoder output into explicit planar float32 plus channel labels. Never infer a channel layout only from channel count when the container provides one. **[INFERENCE]**
- Unicode paths and Windows reserved names are exercised through file-handle/open-stream adapters. Canonical tests use hashes and UTF-8 metadata, not platform path equality. **[AUTHORITATIVE]**

### Required media corpus

| Class | Required cases |
|---|---|
| WAV | PCM 8/16/24/32, float32/64, mono/stereo/multichannel, WAVEX, BWF, RF64, odd/padded/unknown chunks, >4 GiB sparse/fixture strategy. |
| FLAC | 16/24-bit, mono/stereo/multichannel, seek table present/absent, Unicode Vorbis comments, artwork, truncation, checksum failure. |
| MP3 | MPEG versions/layers accepted by policy, CBR/VBR/free-format policy, ID3v1/v2, Unicode/artwork, encoder delay/padding, corrupt frames, truncation. |
| Filesystem | spaces, non-Latin, decomposed/composed Unicode on macOS, Windows reserved names, long paths, removable media, permission loss, concurrent lock. |
| Adversarial | huge/recursive metadata, forged sizes, zero-length chunks, integer overflow, decompression expansion, random mutation/fuzz corpus. |

The fixture corpus must be legally redistributable and include expected decoded frame count, channel layout, sample rate, normalized metadata, peak hash, and failure code. **[PLANNED]**

## Timeline and transport feasibility

- Store all project/timeline locations as signed 64-bit integer samples with explicit project sample rate. Convert UI beats/time only outside RT. **[AUTHORITATIVE]**
- A clip binds immutable source hash, source offset, timeline start, duration, channel mapping, gain, and fade definitions. Move/trim/split/delete are validated commands that compile a new graph; the RT graph never mutates the project. **[AUTHORITATIVE]**
- Seek/loop/play/pause requests enter a bounded single-producer/single-consumer control queue with
  monotonic sequence numbers. At a block boundary the kernel applies valid transport transitions in
  order, returns the acknowledged sequence and resulting integer-sample position, and resets only
  the affected preallocated node state. Queue saturation is explicit retryable backpressure; an
  accepted transition is never silently dropped. **[IMPLEMENTED_TESTED]**
- A graph edit during playback is compiled and prefetched before publication. If source frames are not ready, continue the old graph or publish with defined silence/underrun behavior; never synchronously decode to make the edit “instant.” **[INFERENCE]**
- Fade and crossfade semantics need a versioned curve identifier and parameters. Do not encode UI pixels or implicit framework curves. AG-01 should choose audible defaults; tests cover exact boundary samples, unity/energy behavior, and no discontinuity. **[INFERENCE]**
- Summing order is the stable compiled node order. Track reorder cannot accidentally change output unless it changes the explicit semantic order/version. **[INFERENCE]**

## Deterministic offline render

### Definition

“Deterministic” has two evidence levels:

1. **Repeat deterministic:** identical project snapshot, source hashes, export settings, algorithm/dependency versions, architecture, and build produce identical WAV bytes.
2. **Cross-platform conformant:** macOS x86_64, macOS arm64, and Windows x64 renders satisfy a declared sample-domain tolerance. Bit identity is a stronger optional result, not presumed by NFR-023.

The product must not equate matching project semantic hashes with matching floating-point audio bytes.

### Required render design

- Drive the same compiled DSP node implementations with an `OfflineClock`; do not route through CoreAudio/WASAPI or use their sample-rate converters. **[AUTHORITATIVE]**
- Freeze the project snapshot, asset hashes, graph/compiler algorithm version, decoder/SRC versions, export settings, and rights decision before the first frame. **[AUTHORITATIVE]**
- Use a fixed documented render block size, stable node and channel summing order, deterministic automation/fade interpolation, and no parallel reductions whose ordering can vary. **[INFERENCE]**
- Compile render targets with strict IEEE behavior: no `-ffast-math`, no `/fp:fast`, explicit floating-point contraction policy, and the same denormal/flush policy on each architecture. **[INFERENCE]**
- Make every stochastic processor seed explicit. For 24-bit PCM dither, derive/store a stable seed from the frozen export identity or require an explicit seed; never read wall-clock or process entropy. **[INFERENCE]**
- Serialize WAV/RF64 chunks in a fixed order with fixed padding, endianness, format fields, and metadata normalization. Exclude volatile timestamps/build paths unless the export manifest marks them non-audio/non-deterministic. **[INFERENCE]**
- Write to a temporary file, fsync/close, reopen and validate header/frame count/size/clipping policy, hash bytes, then atomically commit the output to CAS. Only then attach provenance/export manifest. **[AUTHORITATIVE]**
- Long renders may allocate and perform file I/O because they are non-RT, but must remain cancellable, leave no referenced partial output, and keep UI/control responsive. **[AUTHORITATIVE]**

### Proposed R0 WAV profiles

- Canonical conformance profile: stereo or explicit source channel layout, project-selected sample rate, 32-bit float WAV with no dither. This minimizes quantization ambiguity for DSP comparison.
- Delivery smoke profile: stereo 24-bit PCM WAV with deterministic seeded TPDF dither and explicit clip/true-peak validation outcome.
- RF64 is selected deterministically when RIFF size limits would be exceeded; BWF fields are included only when fully specified and normalized.

These profiles are recommendations for an export ADR. They do not authorize export; rights policy still gates rendering/delivery.

### Render tests

- Repeat byte hash: render the same fixture twice in one process and in fresh processes.
- Block-boundary invariance: compare fixed reference render against multiple process block sizes; any intended block-size dependence is a documented algorithm version and generally an R0 defect.
- Cross-architecture: compare decoded samples using max absolute error, RMS error/noise, alignment, channel count, frame count, and NaN/Inf checks; set thresholds only after reference measurements.
- Impulse/tone fixtures: verify sample-exact clip start/end, source offsets, split equivalence, fades, crossfades, gain, loop boundary, and SRC latency/tail.
- File validation: independently parse WAV/RF64, confirm frames/format/chunks, hash, silence/clipping/DC checks, and stable manifest linkage.

**[PLANNED]** No renderer exists, so no numerical tolerance can honestly be frozen yet.

## Performance and reliability evidence plan

### Baselines

- Monterey Intel Class L: macOS 12.7.6 on the observed 2016 MacBookPro13,3/16 GiB at 48 kHz/256 samples. **[OBSERVED][AUTHORITATIVE]**
- Apple Silicon: native arm64 at 48 kHz/128 and 256 samples. **[BLOCKED]**
- Windows 11 x64: integrated endpoint plus one USB endpoint, shared low-period and exclusive fallback cases. **[BLOCKED]**

### Required metrics

- callback duration p50/p95/p99/max and deadline-miss count;
- host-caused underruns/dropouts and source-ring underruns separately;
- CPU per graph and active clip/track count;
- resident/virtual memory and allocation counts over eight hours;
- graph compile/publication time and old-snapshot retirement backlog;
- seek/edit-to-audible boundary latency;
- device reopen/recovery time and transport discontinuity;
- offline render real-time factor, output hash/tolerance, and peak memory.

NFR-006's `<0.5 ms p95 at 48 kHz/128` applies on a declared modern reference machine and excludes plugins. NFR-007's older Intel baseline is 48 kHz/256. Results must name machine, power state, device/driver, stream mode, build type, active graph, sample rate, buffer, and test version.

### Test layers

1. Pure node unit/golden tests for gain, summing, fades, channel mapping, SRC, and transport.
2. Graph property/fuzz tests for routing validation, cycle rejection, latency, buffer bounds, and snapshot swaps.
3. RT instrumentation harness with allocator/lock/I/O/logger denylist and synthetic callback deadlines.
4. Null-backend long-run harness with random bounded commands, seeks, and device faults.
5. Native CoreAudio/WASAPI integration tests with actual devices and unplug/default-change/suspend faults.
6. Eight-hour physical-machine session plus captured evidence record.
7. Cross-platform offline-render comparison and independent WAV parser validation.

Compilation and a null backend cannot approve native audio support.

## Risks and mitigations

| Risk | Severity | Mitigation |
|---|---:|---|
| Hidden allocation/destruction in callback | Critical | RT allocator traps, ban callback smart-pointer ownership, preallocate graph/node state, inspect call graph. |
| Decoder or disk access from source node | Critical | Worker decoder plus bounded PCM ring; underrun becomes silence/counter, not blocking. |
| Device callback/frame size exceeds allocation | Critical | Allocate negotiated maximum, bounds-check before process, fail/recover outside RT. |
| Graph swap reclaims old memory on RT | Critical | Epoch/acknowledgement and control-thread reclamation. |
| WASAPI shared-mode format mismatch | High | Explicit adapter SRC/channel map; query actual mix format/period. |
| Device removal corrupts transport/project | High | Separate local device state; controller state machine; no project mutation on backend failure. |
| Cross-architecture floating-point drift | High | Strict FP flags, fixed order, versioned coefficients, tolerance metrics; no premature byte-identity claim. |
| Stale/media parser vulnerability | High | Exact pins, fuzz corpus, size limits, sandbox option, security update policy, no background parser on RT. |
| LGPL distribution noncompliance | High | Owner/legal review, dynamic linkage/relink path/source/notices, or select a permissive alternative. |
| MP3 gapless delay/padding differences | Medium/High | Normalize and test encoder delay/padding; store decoded-frame policy version. |
| Page faults from memory-mapped audio | High | Prefetch into resident bounded buffers; memory mapping alone is not RT-safe. |
| Old Intel overload | High | Class-L limits/capability inventory, 256-frame baseline, proxy/prefetch, disable background analysis. |

## Vetoes and blockers

### RT-VETO triggers

- Any allocation/free, mutex/wait, disk/network/database/decoder/model/UI/logging call reachable from the render entrypoint.
- Reference-count destruction, exception throwing, or autorelease/Objective-C messaging on the callback.
- Decoding compressed media or relying on demand-paged memory mapping in the callback.
- Graph compilation, dynamic node/plugin discovery, or unbounded work in the callback.
- Webview/renderer ownership of the RT engine or transport clock.
- Publishing an unwarmed graph whose normal operation requires blocking to fetch source frames.

### PORT-VETO triggers

- CoreAudio/WASAPI types leaking into the graph/domain/project schema.
- Using platform codecs or device sample-rate conversion as the canonical offline render path.
- Claiming CoreAudio/WASAPI support without native runtime device-loss evidence.
- ASIO integration before the applicable proprietary/GPL and trademark route is accepted.

### Current blockers

- **[BLOCKED]** Decoder/metadata/SRC dependency licenses and exact build options are not accepted.
- **[BLOCKED]** No Apple Silicon or Windows 11 x64 runtime lab exists.
- **[BLOCKED]** No legal audio fixture corpus is present.
- **[BLOCKED]** No graph/media/backend interfaces are frozen, so implementation must not preempt AG-00's Version 1 freeze.
- **[BLOCKED]** No implementation exists from which to set a defensible cross-platform render tolerance or supported track/clip load.

Signing credentials are not required to begin graph/media work but are required before packaged runtime claims.

## Recommendations to the foundation plan

1. Freeze `AudioDeviceBackend`, `MediaDecoder`, `CompiledGraph`, transport message, fade-curve, channel-layout, and render-settings contracts before implementation.
2. Implement a pure C++ null-backend render kernel first, with RT allocator/lock/I/O traps from the first test.
3. Implement WAV import/export and impulse/tone graph tests before compressed codecs; then add FLAC and MP3 behind the same media port.
4. Compile deterministic peaks and PCM proxy/ring behavior before attaching CoreAudio or WASAPI.
5. Add AUHAL and WASAPI adapters as separate targets with no shared native headers above the backend boundary.
6. Treat device loss as a backend/controller state-machine event, never a project command.
7. Establish repeat determinism before freezing cross-platform tolerance; keep exact project hash and audio numerical tolerance as different release gates.
8. Run the first native baseline on the observed Monterey Intel host at 48 kHz/256 before expanding R0 load claims.
9. Defer recording, plugins, ASIO, time stretching, instruments, decks, multi-device Windows audio, and live assistance to later increments.

## Handoff

- Interfaces changed: none; interface shapes above are recommendations only.
- Files intentionally changed: this report only.
- Tests run: none; there is no audio/media source or fixture corpus.
- Platform evidence: exact Monterey Intel host observed; Apple Silicon and Windows native evidence absent.
- Result: R0 media/playback/render is architecturally feasible, with hard callback rules and concrete evidence gates; implementation/support remain `planned`.
- AG-00 synthesis requests: preserve the decoder/prefetch/RT boundary; freeze epoch-based graph publication; distinguish repeat byte determinism from cross-platform numerical conformance; retain all vetoes as release blockers.
