# Release Evidence Index

No release artifact exists. All product-level release claims are `planned`.

Implementation checkpoints are recorded separately from release claims:

| Checkpoint | Evidence class | Evidence | Limitations |
|---|---|---|---|
| Portable headless Foundation flow | implemented_tested | `amp-cli smoke`; workspace tests; strict Clippy; JSON evidence binds project/CAS/provider/policy/WAV/MIDI results | Current host and deterministic owned fixtures only; no desktop, FLAC/MP3, portable package, Apple Silicon, or Windows evidence. |
| Native audio and WAV adapters | implemented_tested | strict C/C++ header checks; CMake/Ninja build; CTest behavior suite; checked RIFF probe/decode; deterministic float32/PCM24 writer; BWF v2 write/validation and checked RF64 header selection; graph-connected master/stem tests | No large-file RF64 execution, BW64/WAVEX/ADM/iXML, FLAC/MP3, native device adapter, audible review, or cross-platform runtime evidence. |
| Trust/interchange services | implemented_tested | prompt/recipe, deterministic offline mock, fail-closed rights, permit freshness; exact owned SMF Type-1 import/export; DAWproject 1.0 audio ZIP with pinned official XSD validation and canonical sidecar; aligned PCM24 BWF stem manifest; exhaustive loss reports | Narrow owned R0 profiles on current host; no general third-party DAWproject import, external DAW runtime round-trip, broad/editable MIDI, large-file RF64, or cross-platform claim. |
| Graph-connected master/stems | implemented_tested | `amp-cli graph-smoke`; checked Rust/C bridge; native graph; independent WAV timing, sum, clipping, repeat, and block-size evidence | Current macOS x86_64 host and owned WAV fixtures only; audible/independent review and CD-030 platform matrix remain. |
| WAV waveform peak cache | implemented_tested | `amp-peak-cache`; integrated graph smoke; deterministic block-invariant min/max/RMS pyramid; cancellation, disk, corruption, malformed-media, Unicode, and removed-volume fixtures | Bounded 64 MiB in-memory WAV profile; no streaming large WAV, RF64/BWF, metadata, MP3/FLAC, SRC, or cross-platform runtime claim. |
| Portable project migration/recovery | implemented_tested | SQLite v1→v2 fixture/backup/fault tests; startup replay/repair and corrupt-log tests; bounded collected package failure corpus; `amp-cli project-recovery-smoke` exact export/import/re-export/reopen evidence | Semantic/package v1 only; no user-facing restore, process-kill/disk-full/multi-process campaign, encryption, or cross-platform runtime evidence. |

| Target | Evidence class | Evidence | Limitations |
|---|---|---|---|
| macOS 12.7.6 x86_64 runtime host | verified | `sw_vers`, `uname`, `sysctl`: macOS 12.7.6 (21H1320), MacBookPro13,3, 16 GiB; headless Foundation checkpoint passed locally | Host/headless implementation only; no desktop application or release package. |
| macOS arm64 | planned | none | No compile or runtime evidence. |
| universal2 package | planned | none | No package/signature/notarization evidence. |
| Windows 11 x64 | planned | none | No compile or runtime evidence. |
| Windows 10 22H2 x64 | unsupported | none | Becomes supported only if explicitly maintained and tested. |

Future entries must include artifact hash, signature, OS build, hardware, test-suite version, result, and limitations.
