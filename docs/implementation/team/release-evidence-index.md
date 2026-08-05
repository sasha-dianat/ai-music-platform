# Release Evidence Index

No release artifact exists. All product-level release claims are `planned`.

Implementation checkpoints are recorded separately from release claims:

| Checkpoint | Evidence class | Evidence | Limitations |
|---|---|---|---|
| Portable headless Foundation flow | implemented_tested | `amp-cli smoke`; workspace tests; strict Clippy; JSON evidence binds project/CAS/provider/policy/WAV/MIDI results | Current host only; deterministic owned fixture; WAV source is adapter conformance rather than graph-connected multitrack render; no desktop, FLAC/MP3, stems, or package. |
| Native audio and WAV adapters | implemented_tested | strict C/C++ header checks; CMake/Ninja build; CTest behavior suite; prior ASan/UBSan run; checked RIFF probe/decode; deterministic float32/PCM24 writer tests | Kernel and WAV adapter are not yet connected; no RF64/WAVEX/BWF, FLAC/MP3, device adapter, or cross-platform runtime evidence. |
| Trust/interchange services | implemented_tested | prompt/recipe, deterministic offline mock, fail-closed rights, permit freshness, MIDI validator, explicit unsupported reports | MIDI is a one-note/tempo conformance skeleton; manifest/provenance closure and supported DAWproject/stems remain incomplete. |

| Target | Evidence class | Evidence | Limitations |
|---|---|---|---|
| macOS 12.7.6 x86_64 runtime host | verified | `sw_vers`, `uname`, `sysctl`: macOS 12.7.6 (21H1320), MacBookPro13,3, 16 GiB; headless Foundation checkpoint passed locally | Host/headless implementation only; no desktop application or release package. |
| macOS arm64 | planned | none | No compile or runtime evidence. |
| universal2 package | planned | none | No package/signature/notarization evidence. |
| Windows 11 x64 | planned | none | No compile or runtime evidence. |
| Windows 10 22H2 x64 | unsupported | none | Becomes supported only if explicitly maintained and tested. |

Future entries must include artifact hash, signature, OS build, hardware, test-suite version, result, and limitations.
