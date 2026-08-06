# CD-010-02 Graph-Connected Render Execution

Date: 2026-08-06
Status: implemented_tested; pending audible and independent review
Issue: #9
Owner: AG-02
Reviewers: AG-01, AG-03, AG-04, AG-08

## Outcome

The Foundation now has one real canonical-project-to-file audio path:

```text
validated ProjectState and tree hash
→ stable sequence/track/clip selection
→ checked Rust/C ABI graph bridge
→ prewarmed C++20 native render snapshot
→ deterministic planar float32 blocks
→ deterministic RIFF/WAV master and selected-track stems
→ independent decode, timing, peak, clipping, and master-sum verification
→ fresh rights authorization
→ canonical manifest
→ one-time publication permit
```

This replaces the prior conformance-only generated signal as the strongest WAV evidence. The original
Foundation smoke remains intact for project storage, mock provider, provenance, MIDI, and replay
coverage.

## Implemented surfaces

- `native/audio-bridge`: safe graph compiler, bounded PCM warmer, private FFI types/calls, native
  engine lifetime, offline frame source, cancellation, and staged render API.
- `modules/shared-types/src/platform.rs`: the frozen render clip now carries the canonical mute
  value required by the native ABI.
- `native/media`: complete WAV decode result, independent export profile/peak/clipping verifier,
  master-versus-stems comparison, and injected output failure test.
- `native/audio-engine/tests`: native multitrack master/selected-stem equality and exact selection
  timing.
- `apps/cli/src/graph_smoke.rs`: two-track owned fixture, validated edit group, native master/stem
  rendering, rights/manifests, denial/no-output proof, replay denial, and JSON evidence.
- `scripts/check-foundation.sh`: graph-connected smoke is now a mandatory local gate.

## Contract decisions

1. The bridge accepts only a validated schema-v1 `ProjectState` whose recomputed tree hash equals the
   expected hash.
2. Track and clip order come only from canonical sequence order vectors; map iteration does not
   define summing order.
3. R0 accepts project-rate WAV PCM only. No hidden sample-rate conversion or channel remapping occurs.
4. Sources must be mono or match the output channel count. Unknown/unsupported layouts fail closed.
5. Non-real-time warming is explicitly bounded by track, clip, per-asset frame, and total-sample
   limits.
6. The native engine deep-copies decoded PCM and the graph before the Rust caller releases temporary
   buffers.
7. Unsafe Rust is permitted only inside the bridge crate and only around reviewed C ABI calls. The
   public render API remains safe Rust.
8. WAV output is staged and independently decoded before rights authorization and destination
   creation.
9. All master/stem authorizations and manifests are prepared before the first destination is opened.
10. Publication permits are one-use and are negatively tested for replay.

## Command-derived fixture

The graph smoke starts with two distinct owned 48 kHz mono WAV assets and two tracks. One validated
eight-command group performs:

1. move;
2. trim/slip;
3. clip gain;
4. fade-in;
5. fade-out;
6. split;
7. mute;
8. explicit complementary linear crossfade.

The final project revision is compiled rather than re-described in an application-only graph model.
The tone track proves move/trim/split/gain/fade/mute. The impulse track proves exact placement and an
explicit 32-frame crossfade. The master selects both tracks; each stem selects exactly one.

## Stable audio evidence

The owned source and output hashes repeated across two independent smoke directories even though
project, trace, policy, authorization, and manifest IDs were regenerated:

| Artifact | SHA-256 | Bytes | Peak |
| --- | --- | ---: | ---: |
| Tone source WAV | `e2d835a0761858b60c9822969cbeabc758740b7608c60a3f548a7c5eb4a44294` | 1068 | 0.125 |
| Impulse source WAV | `9f01fe4c76b419c29c3488cb9953805f8d764929f3d84ee4d2d0a965e82029be` | 1068 | 0.25 |
| Graph master WAV | `92e7aa37a9c1a291116d4f1cb1708da00ce445b4421bf33ee0e5465ffba0fca6` | 1068 | 0.31264842 |
| Tone stem WAV | `84289ac4155cc119545f1eb20ca16defcedd1d759b4742a682ea56a13bf45926` | 1068 | 0.0626484 |
| Impulse stem WAV | `98f9b2d5a3ecd5e2e8c3190c05ae5aba2ff9cd19fa1b047323b00b967876bafc` | 1068 | 0.25 |

Manifest domain hashes are intentionally not golden because they bind fresh project/policy/
authorization identities and timestamps. Each manifest is still canonical, rights-bound, and
published through its own permit.

## Verified properties

- 256 exact output frames at 48 kHz mono for master and each stem.
- First tone activity occurs at the commanded/faded sample boundary.
- The distinct impulse occurs at its exact commanded sample.
- The muted clip contributes zero samples across its range.
- The independently decoded master equals the ordered decoded stem sum within `1e-6`.
- Identical repeated render produces identical WAV bytes.
- 32- and 64-frame native render blocks produce identical WAV bytes.
- All independently decoded samples are finite.
- Master and both stems report zero clipped samples.
- A rights-denied state creates no output or manifest path.
- A consumed publication permit cannot be replayed.
- The native callback allocation/free trap remains zero.

## Negative coverage

| Failure | Evidence |
| --- | --- |
| Stale project hash | bridge compiler unit test |
| Duplicate/missing selection | bridge compiler and missing-media tests |
| Corrupt source bytes | decoder hash verification through bridge test |
| Invalid native graph/fade/crossfade | native C++ graph tests |
| Asset/frame/sample limits | bridge warming overflow test |
| Cancellation | bridge controller test before a render is returned |
| Non-finite/clipping/shape | WAV writer/verifier tests |
| Output/disk failure | injected failing writer returns no success hash |
| Stale authorization and spec/state change | rights service unit tests |
| Rights denial and partial publication | graph smoke negative flow |
| Permit replay | graph smoke and rights service unit tests |

## Validation command and result

```sh
bash scripts/check-foundation.sh
```

Result:

- 44 Rust workspace unit tests passed;
- Rust doc tests passed;
- strict workspace Clippy with `-D warnings` passed;
- Foundation storage/provider/provenance/interchange smoke passed;
- graph-connected render smoke passed;
- C and C++ ABI header checks passed;
- native AppleClang build passed;
- CTest passed 1/1, containing 13 native audio cases;
- `git diff --check` passed.

## Review and scope boundary

CD-010-02 is implemented and tested on the current macOS x86_64 host. AG-01 must still perform the
audible seam review, and AG-08 must independently rerun the negative/evidence flow before the slice
is marked verified. Apple Silicon, Windows, cross-platform tolerance, real devices, compressed
codecs, SRC, desktop UI, packaging, and signing remain assigned to later CD-010/CD-030 slices.
