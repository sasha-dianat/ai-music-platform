# Native audio engine R0

This directory implements the frozen `amp/audio_engine_v1.h` C ABI as a standard-library-only
C++20 render kernel.

The sibling `native/audio-bridge` crate is the checked application bridge. It validates the
canonical project tree hash and selection, decodes immutable WAV assets off-thread, enforces bounded
warming limits, deep-copies the versioned graph through this ABI, and exposes the kernel as a
deterministic offline `AudioFrameSource`. All FFI unsafety is confined to that crate.

## Real-time ownership model

- PCM registration copies finite, project-sample-rate planar float32 data into engine-owned,
  pointer-stable storage on the control thread.
- Graph publication validates and deep-copies the caller's arrays, resolves assets, combines
  clip/track gains, and precomputes fade/crossfade coefficient vectors off-thread.
- `amp_audio_engine_process_v1` performs one atomic pending-graph exchange at the block boundary.
  The old graph is pushed onto an intrusive atomic retirement list without allocation or
  destruction. `amp_audio_engine_reclaim_v1` deletes retired graphs on the non-RT thread.
- The build rejects a target unless graph-pointer atomics are always lock-free.
- Play, pause, seek, and loop transitions enter a fixed 64-command SPSC queue. The callback drains
  it at the next block boundary, rejects stale sequences, and reports the acknowledged sequence and
  resulting integer-sample position. A full queue returns explicit backpressure without waiting.
- The process path initializes every valid output plane, renders exactly the requested valid
  frame count, and contains no allocation/free, locks, I/O, or logging.

## R0 behavior and limits

- Registered PCM must already use the configured project sample rate. SRC and worker-fed PCM
  rings are later media-layer work.
- Assets are immutable and remain registered until quiescent engine destruction; unregistering
  or replacing a hash is not part of ABI v1.
- R0 accepts exact output-channel assets or mono assets (duplicated to each output plane), with a
  portable maximum of 64 channels. It does not perform surround remapping or downmixing.
- A crossfade must cover the complete intersection of two distinct, unmuted clips. A clip may
  participate in only one explicit R0 crossfade, and an explicit crossfade may not intersect a
  participant's edge fade.
- The C ABI control functions are expected to be serialized by the controller. Graph
  publication/reclamation and the single transport producer are synchronized against the single
  exclusive process caller; other concurrent control calls are forbidden.
- Engine destruction requires callback quiescence as frozen by the higher-level backend contract.
- CoreAudio/WASAPI adapters, real-device runtime evidence, compressed decoding, SRC, dither,
  clipping, and WAV container writing are outside this kernel and are not claimed here.

## Build and test

```sh
cmake -S native/audio-engine -B build/native-audio -G Ninja \
  -DCMAKE_BUILD_TYPE=RelWithDebInfo
cmake --build build/native-audio
ctest --test-dir build/native-audio --output-on-failure
```

The native tests cover configuration/graph rejection, missing assets, impulse timing, millidecibel
gain, exact fade and crossfade endpoints, graph and queued loop transport, bounded command ordering,
queue backpressure/recovery, split/block-size equivalence, publication acknowledgement/reclamation,
multitrack master/stem summing, full output initialization, and zero callback allocations/frees via
global allocation instrumentation.
