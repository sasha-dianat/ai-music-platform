# CD-010-04 — Playback, Device Lifecycle, and Recovery

Issue: #9
Status: portable lifecycle/null backend implemented and tested; native adapters/runtime blocked
Owner: AG-02 + AG-03
Reviewers: AG-01, AG-04, AG-07, AG-08
Depends on: CD-010-02 graph render; CD-010-03 owned-WAV warming

## Vertical slice

```text
validated project graph + warmed immutable PCM
→ exact RenderStreamFormat + callback endpoint + non-RT control handle
→ bounded monotonic play/pause/seek/loop queue
→ device negotiation/open/start
→ borrowed callback planes + acknowledged position
→ stop/quiesce/close
→ same/default device reopen + explicit-position resume
```

## Completed portable work

- [x] Correct failed-open ownership so a typed `DeviceOpenFailure` returns the warmed endpoint.
- [x] Freeze callback status acknowledgement for graph, transport, and resulting sample position.
- [x] Implement the fixed 64-command native SPSC transport queue with explicit saturation.
- [x] Expose the warmed native graph as an allocation-free Rust callback endpoint.
- [x] Make non-RT asset warming cooperatively cancellable between bounded decode blocks.
- [x] Implement the portable controller and deterministic null backend with exact negotiation facts.
- [x] Prove two-phase shutdown, event handling, explicit resume seek, default/shared fallback, device
  removal, failed reopen ownership retention, retry, invalid buffers, and stale commands.

## Remaining native work

- [ ] Implement the thin AUHAL/CoreAudio adapter on a control thread plus render callback.
- [ ] Implement the thin MMDevice/IAudioClient3/WASAPI event-driven adapter and COM/MMCSS lifetime.
- [ ] Run unplug/default-change/format-change/sleep-wake/buffer-range/permission fault matrices.
- [ ] Run allocator/lock/I/O deny instrumentation and callback latency/underrun soak evidence on the
  declared Monterey Intel, Apple Silicon, and Windows 11 systems.

The source adapters may advance incrementally, but no platform availability claim can pass until
BLK-004 provides the required physical labs. Compilation or this null backend is insufficient.

## Exit gate

- callback work is bounded and contains no allocation, lock/wait, I/O, decoder, UI, or logging;
- every accepted transport transition is ordered and acknowledged at a block boundary;
- invalid negotiation/open never loses render ownership;
- stop/close cannot race callback ownership;
- device loss leaves project state untouched and either resumes from an explicit position or
  returns an actionable retryable error while retaining the endpoint;
- CoreAudio and WASAPI each pass their physical-device matrix before the corresponding capability is
  marked available.

## Evidence

- Execution record: `../14-cd-010-04-execution.md`
- Runtime claim matrix: `../audio-device-runtime-matrix.yaml`
- Portable implementation: `../../../modules/audio-device`
- Native queue/live endpoint: `../../../native/audio-engine`, `../../../native/audio-bridge`
