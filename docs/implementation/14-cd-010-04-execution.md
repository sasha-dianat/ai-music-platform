# CD-010-04 Portable Playback and Device-Recovery Execution

Date: 2026-08-06
Status: portable lifecycle/null/native-transport scope implemented and tested; native adapters pending
Issue: #9
Owner: AG-02 + AG-03
Reviewers: AG-01, AG-04, AG-07, AG-08

## Outcome

The graph-connected owned-WAV path can now be warmed once and handed to a portable device lifecycle:

```text
immutable CAS WAV → decoded/warmed native graph (non-RT)
→ AudioRenderEndpoint(exact format, callback owner, transport control)
→ NullAudioBackend negotiation/open/start
→ borrowed planar callback block
→ native graph adopts ordered play/pause/seek/loop transitions at the boundary
→ ProcessStatus acknowledges graph, transition, and next integer-sample position
→ controller stop/quiesce/close/reopen/explicit seek/start recovery
```

No device preference or fault enters canonical project state. No filesystem, decoder, project,
policy, UI, network, model, or logger call was added to the callback graph.

## Ownership correction

The earlier `AudioDeviceBackend::open(request, Box<RenderEntrypoint>) -> Result<...>` shape could not
return the warmed render engine when open failed. Rust ownership meant a recoverable device error
could destroy or strand playback state. The frozen endpoint now contains exact render format,
callback ownership, and an independently cloneable non-RT transport handle. A failed open returns
`DeviceOpenFailure { error, endpoint }`; close returns the endpoint only from `Open` or `Stopped`.

This is a correctness amendment to ADR-0004, not a native-platform claim.

## Transport and callback boundary

The native kernel contains a fixed 64-slot single-producer/single-consumer queue. The non-RT producer
accepts only monotonic transition sequences. The callback acquires and drains accepted transitions at
the next block boundary, applies play/pause/seek/loop in order, and reports the latest acknowledged
sequence and resulting transport position. A full queue returns retryable typed backpressure; stale,
zero-sequence, empty-loop, and overflowing-loop commands fail closed.

The live Rust endpoint preallocates its 64-plane pointer table. Each process call validates the exact
plane count, per-plane frame bound, and 32–2048 configured maximum before crossing the C ABI. Invalid
blocks are silenced and report zero rendered frames. PCM decoding, graph compilation, coefficient
allocation, and asset registration finish before the endpoint is returned.

## Portable lifecycle and recovery

`PlaybackController` and `NullAudioBackend` prove:

1. deterministic enumerate/probe and exact successful negotiation facts;
2. missing selected-device fallback to default and exclusive-preference fallback to shared;
3. `Closed → Open → Started → StopRequested → Stopped → Closed` transition enforcement;
4. callback pumping only while started with exact channel/frame validation;
5. relevant default/removal/format/invalidation event filtering;
6. stop and quiescence before capturing the last acknowledged sample position;
7. endpoint return, explicit seek submission, reopen, and start;
8. retained endpoint ownership and later retry when no output device is available.

Project commands and semantic hashes are not involved in any recovery transition.

## Failure evidence

| Case | Result |
|---|---|
| Open in invalid state/range/format | typed failure returns endpoint |
| Missing selected local device | exact default-device fallback facts |
| Unsupported exclusive preference | exact shared-mode fallback facts |
| Close while callback started | rejected until stop/quiescence |
| Zero/oversized/wrong-plane callback | typed null-backend error or fail-safe silence |
| Stale transport sequence | rejected without changing transport |
| 65th queued command before consumption | explicit retryable queue-full backpressure |
| Device invalidation | quiesce, explicit acknowledged-position seek, reopen/start |
| Removed only device | retryable reopen failure; endpoint retained |
| Device returns | same controller retries successfully |
| Empty/overflowing loop | invalid-command failure |
| Cancelled graph warming | retryable `cancelled`; no live endpoint returned |

## Validation gate

The mandatory command is:

```sh
bash scripts/check-foundation.sh
```

The complete gate passed on the current macOS x86_64 host:

- 59 Rust workspace unit tests passed;
- strict workspace Clippy with `-D warnings` passed;
- Foundation storage/provider/provenance/interchange smoke passed;
- graph-connected render plus waveform-cache smoke passed;
- C11 and C++20 ABI header checks passed;
- native CMake/Ninja build passed;
- CTest passed 1/1, containing the 15 native audio cases;
- both changed YAML ledgers parsed successfully and `git diff --check` passed.

## Honest scope boundary

This checkpoint is `implemented_tested` for the portable controller, deterministic null backend,
native transport queue, and live callback bridge on the current macOS x86_64 development host. It
does not implement or approve AUHAL/CoreAudio or MMDevice/WASAPI adapters, hardware hot-plug,
sleep/wake, native permissions, MMCSS, physical latency/underrun performance, Apple Silicon, or
Windows runtime support.

BLK-004 remains active. `audio-device-runtime-matrix.yaml` is the claim boundary: native capabilities
stay planned until adapter source plus physical-device fault, RT-safety, and soak evidence pass.
