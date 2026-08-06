# CD-010-03 WAV Waveform Cache Execution

Date: 2026-08-06
Status: dependency-free WAV/cache scope implemented and tested; compressed codecs/SRC blocked
Issue: #9
Owner: AG-02
Reviewers: AG-01, AG-03, AG-04, AG-07, AG-08

## Outcome

The owned-WAV Foundation path now extends from the same immutable CAS asset into both waveform and
graph-render evidence:

```text
verified CAS WAV reader
→ bounded dependency-free decoder session
→ exact contiguous planar float32 blocks outside RT
→ versioned content-derived cache key
→ deterministic min/max/RMS base bins
→ pairwise multiresolution pyramid to one overview bin
→ immutable SHA-256 cache object
→ atomic key index publication
→ verified bounded waveform reads
→ the same CAS asset warms the native graph before render
```

No decoder, allocation, cache, or filesystem call was introduced into the audio callback. The cache
is device-local, derived, regenerable, and excluded from canonical project state.

## Implemented surfaces

- `modules/shared-types`: frozen decoder identity, cancellation, peak-key, artifact, level, bin, and
  bounded-read contracts; typed `cancelled` error.
- `modules/peak-cache`: dependency-free filesystem cache with build limits, exact block validation,
  block-boundary-invariant pyramids, immutable objects, atomic indexes, verified reads, quarantine,
  and regeneration.
- `native/media`: 64 MiB bound for the narrow in-memory WAV fixture adapter plus malformed/truncated,
  oversized-declaration, non-finite PCM, and seek failure fixtures.
- `apps/cli graph-smoke`: peak generation and verified cache reuse for both immutable source assets
  before the same sources enter native graph warming/rendering.
- `docs/implementation/media-codec-src-decision-matrix.yaml`: BLK-003 owner/legal qualification
  packet; no compressed-media or SRC dependency was added.

## Frozen v1 contracts

The cache key contains only content/algorithm facts:

- immutable source SHA-256;
- exact probed `AudioProperties`;
- decoder implementation, implementation version, and decode-policy version;
- peak schema/algorithm versions;
- base window in integer source frames.

Logical asset IDs, paths, volume identities, decode block size, timestamps, UI dimensions, and device
facts are excluded. The decode block size is operational and therefore cannot fragment the cache.

Every decoder block must start at the exact expected frame, contain the declared planar shape, stay
within the requested bound and source duration, and set end-of-stream if and only if it ends at the
declared final frame. A zero-frame non-terminal block, discontinuity, early/late end, shape mismatch,
or non-finite sample returns a typed failure before publication.

## Peak format and publication

The `AMPPEAK1` little-endian format carries canonical key bytes followed by channel-major levels.
Each bin records covered frames and exact float32 bit patterns for minimum, maximum, and RMS. RMS is
computed in stable source-sample order with f64 accumulation and intentionally quantized to float32;
cache bytes are repeat-deterministic on the tested host but are not a semantic project hash or an
unqualified cross-platform audio claim.

The base level groups exact source-frame windows independent of decoder block boundaries. Each next
level combines adjacent prior bins until one overview bin remains. Configured limits reject excessive
source frames, total bins, artifact bytes, or read ranges before unbounded work.

Publication order is:

1. build and validate complete bytes in bounded non-RT work;
2. write a unique staging file and synchronize it;
3. promote an immutable object named by exact content SHA-256 without overwriting a valid object;
4. synchronize the object directory;
5. publish the 32-byte content-hash index named by the domain-separated key hash;
6. synchronize the index directory.

Cancellation or disk failure cannot publish a key index. An object promoted immediately before a
later cancellation/index failure is merely unreferenced derived data. A corrupt/stale index or object
is moved, not deleted, into quarantine before deterministic regeneration.

## Integrated stable evidence

The graph smoke uses the two stable source WAVs from CD-010-02 and a 32-frame peak base window:

| Source | Key SHA-256 | Peak object SHA-256 | Bytes | Bins by level |
| --- | --- | --- | ---: | --- |
| Tone `e2d835a0…4294` | `fd753e9c…ca4e` | `36d5247b…f3aa` | 750 | 8, 4, 2, 1 |
| Impulse `9f01fe4c…29be` | `7daad927…a69d` | `720f9f43…e3e4` | 750 | 8, 4, 2, 1 |

Every level covers all 256 source frames, all stored values are finite, and a repeated request reuses
the verified object. The graph master/stem WAV hashes remain unchanged from CD-010-02.

## Failure corpus

| Failure | Expected evidence |
| --- | --- |
| Truncated RIFF | typed media-decode failure |
| Malformed chunk length | typed media-decode failure |
| Oversized data declaration | checked-bounds media-decode failure |
| Non-finite float PCM | typed media-decode failure before a peak artifact |
| Out-of-bounds seek | stable `wav.seek.frame` media-decode failure |
| Decoder discontinuity/shape/end mismatch | typed media-decode failure and no key index |
| Cancellation | retryable `cancelled` and no key index |
| Injected low-disk write | retryable I/O failure, no object/index, staging cleanup |
| Corrupt cache object/stale index | both quarantined; deterministic regeneration |
| Tampered artifact descriptor/range | integrity/schema failure on verified read |
| Unicode cache root | successful build/read |
| Removed cache volume | retryable I/O failure without a new index |

## Validation gate

The mandatory command remains:

```sh
bash scripts/check-foundation.sh
```

It now exercises waveform generation/reuse inside `graph-smoke` in addition to all prior Rust,
Clippy, Foundation, native ABI, CMake, and CTest gates. Result on the current macOS x86_64 host:

- 52 Rust workspace unit tests passed;
- strict workspace Clippy with `-D warnings` passed;
- Foundation storage/provider/provenance/interchange smoke passed;
- graph-connected render plus waveform-cache smoke passed;
- C11 and C++20 ABI header checks passed;
- native CMake/Ninja build passed;
- CTest passed 1/1, containing the 13 native audio cases;
- `git diff --check` passed.

## Honest scope boundary

This checkpoint implements and tests FR-009 peak-cache behavior for the bounded owned-WAV profile on
the current macOS x86_64 host. It does not claim streaming large-file WAV, RF64/BWF, metadata,
MP3/FLAC, SRC, live playback devices, Apple Silicon, Windows, or commercial format compatibility.

BLK-003 remains active. `media-codec-src-decision-matrix.yaml` records the candidate versions and the
missing exact source hashes, license route, transitive closure, binary slices, minimum OS, security,
fixture, and runtime evidence. Integration is forbidden until the named owners and legal reviewer
approve the complete packet.
