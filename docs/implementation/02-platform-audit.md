# 02 — R0 Platform, Dependency, Build, and Release Feasibility Audit

- Date: 2026-08-05
- Roles: AG-03 Cross-Platform Native/Release, with AG-02 audio consultation
- Review request: AG-00 synthesis
- Scope: R0 AI Music Workbench Foundation only
- Status: `designed`; no application, package, or runtime matrix has been built

## Evidence legend

- **[OBSERVED]** Reproduced from this repository or the current host during this audit.
- **[AUTHORITATIVE]** Required by the master prompt, architecture handbook, or core YAML.
- **[VERIFIED-DOC]** Supported by linked first-party/vendor documentation.
- **[INFERENCE]** Engineering conclusion drawn from authoritative or vendor evidence; not runtime proof.
- **[PLANNED]** Required verification that does not exist yet.
- **[BLOCKED]** Cannot be completed without a decision, credential, machine, or artifact not currently present.

No `verified` product compatibility claim is made in this report. Vendor documentation establishes plausibility, not this product's runtime compatibility.

## Executive verdict

R0 is feasible on the declared platform matrix if build and runtime evidence are kept separate, the desktop shell remains behind its ADR gate, and every shipped binary is audited recursively for deployment target and architecture. The safest near-term path is:

1. build the headless project/media/audio slice before selecting a UI shell;
2. keep a C++20 real-time/render kernel with narrow CoreAudio and WASAPI adapters;
3. use Rust only for non-real-time infrastructure after its toolchain is installed and exercised;
4. build macOS artifacts on a modern supported Xcode host with deployment target `12.0`, then run them on the existing Monterey 12.7.6 Intel machine;
5. build Windows x64 with a pinned supported MSVC toolset and ship an offline NSIS installer;
6. defer ASIO and all plugin hosting until their licensing, signing, sandboxing, and architecture obligations are independently approved.

The platform contract is not blocked architecturally. Release claims are currently blocked by the absence of source/build artifacts, a full Xcode installation, Apple Silicon and Windows runtime machines, signing identities, and accepted dependency licenses.

## Requirements covered

| Requirement | Audit interpretation |
|---|---|
| PLAT-MAC, NFR-019, NFR-020, SEC-019, SEC-023 | Runtime Monterey 12.7.6; deployment target 12.0; x86_64 and arm64; newer APIs guarded; signed/notarized release. |
| PLAT-WIN, NFR-021, SEC-020 | Windows 11 x64 primary; WASAPI; signed offline-capable installer; Windows 10 is not claimed by default. |
| PLAT-SHARED, NFR-010, NFR-022, NFR-024, NFR-025 | Portable semantic state; optional systems cannot block opening; OS types and absolute paths do not enter canonical state. |
| NFR-026, NFR-027, NFR-037 | Dependency minimum OS, architecture, license, and prerequisites are known; no AI accelerator required; claims use explicit evidence labels. |
| DEC-004 through DEC-006, DEC-016 through DEC-020, DEC-022 | C++20 RT core; Rust non-RT preference; measured UI selection; narrow platform adapters; universal2 preference; legal prerequisites bundled. |
| FR-044, FR-045, AS-002, AS-003, AS-012, AS-020 | Device recovery, aggregate-device awareness, portability, offline operation, device-loss behavior, and long-session evidence. |

## Repository and host findings

### Repository

- **[OBSERVED]** The repository began as the three authoritative blueprint files. Git and planning documentation were created during the council bootstrap, but there is still no application source, test fixture, dependency manifest/lock, CI definition, package recipe, SBOM, or release artifact.
- **[OBSERVED]** ADR-0001 assigns C++20 to RT/render/device contracts, Rust to new non-RT infrastructure, and TypeScript to UI/control only. ADR-0002 intentionally leaves the desktop shell unselected. ADR-0003 keeps SQLite bytes outside the canonical cross-platform project hash.
- **[INFERENCE]** There is no legacy build constraint to preserve. This is the least expensive point to make deployment-target checks, deterministic dependency resolution, and signed-artifact evidence mandatory.

### Current minimum-runtime lab

| Item | Evidence | Classification |
|---|---|---|
| OS | macOS 12.7.6, build 21H1320 | **[OBSERVED]** Exact PLAT-MAC runtime. |
| Architecture/hardware | x86_64, MacBookPro13,3, 16 GiB | **[OBSERVED]** Suitable 2016-class Intel baseline. |
| C/C++ | Apple clang 14.0.0, SDK 13.1 | **[OBSERVED]** Plausible for the headless C++20 spike; no application build exists. |
| Xcode | Full Xcode absent; active developer directory is Command Line Tools | **[OBSERVED]** Cannot serve as the accepted Qt 6.8 build environment or full package/archive workflow. |
| Build tools | CMake 4.3.3, Ninja 1.13.2 | **[OBSERVED]** Tools run locally; project version policy is not frozen. |
| Rust | Not on `PATH` | **[OBSERVED]** Rust feasibility is documented, not compiled. |
| Node/pnpm | Node 24.15.0, pnpm 11.9.0 | **[OBSERVED]** Development tools only; no web shell is accepted. |
| Release tools | `codesign`, `lipo`, `otool`, `pkgbuild`, `productbuild`, `notarytool`, and `stapler` are present | **[OBSERVED]** Tool presence is not signing/notarization evidence. |
| Windows | No Windows build or runtime machine was inspected | **[BLOCKED]** Windows support remains planned. |

The minimum runtime machine should remain deliberately old. Build on a separate modern macOS host, then install and exercise the packaged artifact here. Apple states that runtime compatibility is controlled by the deployment target rather than merely by using an older SDK, and a universal binary must contain all executable/library slices, not only the main app ([Apple notarization troubleshooting](https://developer.apple.com/documentation/Security/resolving-common-notarization-issues), [Apple universal binary guidance](https://developer.apple.com/documentation/apple-silicon/building-a-universal-macos-binary)).

## Platform feasibility

### macOS Monterey 12.7.6, x86_64 and arm64

**Feasible design**

- Set `CMAKE_OSX_DEPLOYMENT_TARGET=12.0` and `MACOSX_DEPLOYMENT_TARGET=12.0` for every target and third-party build, not just the app target. **[AUTHORITATIVE]**
- Produce `x86_64` and `arm64` CI builds independently, execute their tests natively, and assemble universal2 only from already-tested matching artifacts. **[INFERENCE]**
- Recursively inspect the app executable, helper executables, frameworks, dylibs, plug-ins, and command-line tools with `file`, `lipo -archs`, `otool -L`, `otool -l`, and `vtool -show-build`. Reject a missing slice, a minimum OS above 12.0, an absolute non-system dylib path, or an unexpected SDK/runtime dependency. **[PLANNED]**
- Use availability annotations/checks and an explicit fallback for every API introduced after macOS 12. Do not persist the chosen fallback in canonical project state. **[AUTHORITATIVE]**
- Sign nested code from the inside out, enable hardened runtime, sign the final bundle/package with Developer ID, notarize with `notarytool`, staple, and validate with `codesign --verify --deep --strict` and Gatekeeper assessment. Apple documents hardened runtime, Developer ID, secure timestamps, and notarization as distribution requirements ([Apple notarization](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)). **[VERIFIED-DOC]**
- Run core create/import/edit/play/save/export completely offline after installation. Notarization lookup cannot be a runtime dependency; staple the ticket and retain an offline test. **[AUTHORITATIVE]**

**Specific risk**

Qt 6.8 officially targets macOS 12+ on `x86_64`, `x86_64h`, and `arm64`, but its documented build environment is Xcode 15 with the macOS 14 SDK or newer ([Qt 6.8 supported platforms](https://doc.qt.io/qt-6.8/supported-platforms.html)). The current Monterey host lacks full Xcode and therefore must not be cited as a supported Qt build host. It remains valuable as the exact runtime lab. **[VERIFIED-DOC][OBSERVED]**

### Windows 11 x64 and WASAPI

**Feasible design**

- Target desktop x64 with MSVC; do not produce AnyCPU, ARM64, or Store-only artifacts for R0. **[AUTHORITATIVE]**
- Use the Windows Core Audio COM interfaces directly behind `AudioDeviceBackend`; WASAPI and MMDevice are desktop APIs and are not a Microsoft Store dependency. Microsoft documents MMDevice for endpoint discovery and WASAPI for streams ([Windows Core Audio overview](https://learn.microsoft.com/en-us/windows/win32/coreaudio/about-the-windows-core-audio-apis)). **[VERIFIED-DOC]**
- Default to event-driven low-period shared mode through `IAudioClient3` on Windows 11; offer exclusive mode as an explicit device option, not the default. Microsoft recommends evaluating low-period shared mode before exclusive mode and documents `IAudioClient3` as available from Windows 10 desktop ([shared engine period](https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nf-audioclient-iaudioclient3-getsharedmodeengineperiod), [exclusive streams](https://learn.microsoft.com/en-us/windows/win32/coreaudio/exclusive-mode-streams)). **[VERIFIED-DOC]**
- Ship an x64 NSIS installer built offline from pinned inputs. Sign the application executable, DLLs where appropriate, uninstaller, and final installer with SHA-256 and a timestamp; then verify with `signtool verify /pa /all`. SignTool is the official Windows SDK tool for executable and installer Authenticode validation ([SignTool](https://learn.microsoft.com/en-us/windows/win32/seccrypto/signtool)). **[VERIFIED-DOC]**
- Bundle the applicable Visual C++ v14 x64 redistributable or use a documented static-runtime decision. Microsoft requires a redistributable at least as recent as the MSVC toolset used and limits redistribution to the applicable Visual Studio license ([VC++ redistributable guidance](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist?view=msvc-170)). **[VERIFIED-DOC]**
- Exercise Unicode/non-Latin paths, spaces, long paths, reserved device names, locked files, removable media, endpoint changes, suspend/resume, and clean uninstall on a clean Windows 11 x64 machine. **[PLANNED]**

**Windows 10 status**

Windows 10 22H2 is `unsupported` for R0 until it is explicitly added to the executable compatibility policy and receives the same clean-machine, audio-device, installer, and long-session evidence. A dependency's Windows 10 support does not create a product support claim. **[AUTHORITATIVE]**

### Cross-platform semantic and filesystem boundary

- Canonical identity is UUID/SHA-256; canonical state contains no absolute path, drive letter, Finder alias, bookmark, shell item, COM pointer, Objective-C object, file ID, or native error object. **[AUTHORITATIVE]**
- Persist platform paths only as optional local hints in a non-canonical local database/table. Normalize for lookup but retain original display spelling. **[INFERENCE]**
- Treat macOS normalization differences and Windows case-folding/reserved names as adapter concerns. Hash file bytes, not path text. **[AUTHORITATIVE]**
- Map OS error codes into a stable domain error code plus a redacted platform diagnostic; platform errors must never partially append a command. **[INFERENCE]**
- Missing providers, plug-ins, devices, or codecs preserve their typed state as unavailable placeholders. The project remains openable. **[AUTHORITATIVE]**

## Provisional dependency and toolchain baseline

These are audit-date candidates, not accepted ADRs. Exact source archive hashes, transitive dependencies, build flags, SBOM entries, and native runtime evidence are still required.

| Layer | Provisional pin/constraint | License/minimum-OS assessment | Recommendation and evidence |
|---|---|---|---|
| C++ language | C++20; Apple clang from Xcode 15.4 build lane; MSVC v143 from supported VS 2022 17.14 servicing lane | Apple/MS toolchain terms; target flags determine runtime floor | **Recommend.** Keep `-ffast-math`/`/fp:fast` off for render code. VS 2022 is supported through 2032 ([Microsoft lifecycle](https://learn.microsoft.com/en-us/lifecycle/products/visual-studio-2022)). **[VERIFIED-DOC][PLANNED]** |
| macOS build | Xcode 15.4 + macOS 14 SDK; deploy 12.0 | Qt 6.8's documented Xcode 15/macOS 14 SDK baseline | **Recommend as reproducible build lane**, with a separately versioned current `notarytool` lane if Apple service policy requires it. Runtime test remains Monterey Intel. **[INFERENCE]** |
| Build orchestration | CMake 4.3.3 tool pin; project minimum 3.28; Ninja 1.13.2 | BSD/Apache-style tool licenses; build-time only | **Recommend provisionally.** Current host already has these versions. Generated project behavior must be identical on Windows/macOS. **[OBSERVED]** |
| Rust | Rust 1.97.1 via `rust-toolchain.toml`, with `Cargo.lock` and vendored/offline crates | Rust toolchain/library licenses require SBOM; crate MSRV/minimum-OS varies | **Recommend for non-RT only after a spike.** 1.97.1 is the latest official stable listed before the audit date ([Rust releases](https://blog.rust-lang.org/releases/)). Current host has no Rust. **[VERIFIED-DOC][BLOCKED]** |
| SQLite | Amalgamation 3.53.4, exact SHA3/source ID; bundled rather than OS SQLite | Public-domain project; actual amalgamation provenance/hash still required | **Recommend.** 3.53.4 is listed in SQLite's official chronology; WAL/migrations remain non-canonical ([SQLite chronology](https://sqlite.org/chronology.html)). **[VERIFIED-DOC][PLANNED]** |
| IPC schema | Protobuf compiler/runtime 35.0, exact release hashes; only where a process boundary exists | BSD-3-Clause; transitive Abseil/UTF8 dependencies must be recorded | **Conditional.** Do not add an IPC runtime to an in-process callback boundary. The official release page publishes source and tool hashes ([Protobuf releases](https://github.com/protocolbuffers/protobuf/releases)). **[VERIFIED-DOC]** |
| UI candidate | Qt 6.8.8 commercial LTS, Qt Core/Gui/Quick/Accessibility only; avoid WebEngine/Multimedia initially | Qt commercial license or LGPLv3/GPL obligations; 6.8.8 LTS patches are commercial-only; macOS 12+, x86_64/arm64; Windows 10/11 x64 | **Preferred candidate for the ADR benchmark, not selected.** Commercial 6.8.8 has current fixes and five-year LTS; license owner approval is required ([Qt 6.8.8 LTS](https://www.qt.io/blog/commercial-lts-qt-6.8.8-released), [Qt licensing](https://doc.qt.io/qt-6/licensing.html)). **[BLOCKED]** |
| Alternative UI/audio framework | JUCE 8 exact patch/tag after benchmark | Dual JUCE commercial/AGPLv3; vendor states deployment to macOS 10.11 and Windows 10, but product evidence is still needed | **Do not select implicitly.** JUCE is plausible, but license, accessibility, custom timeline rendering, and backend observability must beat Qt/Tauri in ADR-0002 ([JUCE requirements](https://juce.com/releases/whats-new/), [JUCE licensing](https://juce.com/get-juce/)). **[VERIFIED-DOC][PLANNED]** |
| Media decode | libsndfile 1.2.2, dynamically linked/bundled; mpg123 1.33.6 as required by the chosen build | libsndfile and mpg123 are LGPL-2.1; relinking/source/notices and exact linkage must be reviewed | **Recommend for the R0 codec spike only.** It supports WAV/WAVEX/RF64, FLAC, and MP3; do not use OS codecs as canonical decoders ([libsndfile formats](https://libsndfile.github.io/libsndfile/formats.html), [mpg123 release/license](https://www.mpg123.de/)). **[VERIFIED-DOC][BLOCKED]** |
| Metadata | TagLib 2.3.1 | Dual LGPL/MPL; no external toolkit dependency; supports MP3/FLAC/WAV metadata and Unicode | **Recommend for spike**, with parse limits and source-preserving semantics. TagLib 2.3 adds BEXT/iXML support; 2.3.1 is the latest audit-date bugfix ([TagLib](https://taglib.org/), [TagLib releases](https://github.com/taglib/taglib/releases)). **[VERIFIED-DOC][PLANNED]** |
| Sample-rate conversion | libsamplerate 0.2.2 | BSD-2-Clause; Apple CMake/Autotools ABI warning in release notes must be respected | **Recommend offline/high-quality candidate.** Build with one build system consistently per platform and test both macOS slices ([libsamplerate 0.2.2](https://github.com/libsndfile/libsamplerate/releases)). **[VERIFIED-DOC][PLANNED]** |
| Windows installer | NSIS 3.12 with zlib compressor; CPack or reviewed `.nsi` | NSIS core zlib/libpng; bundled compression modules have distinct licenses; avoid LZMA/CPL unless approved | **Recommend.** It is offline-capable and does not require Store access ([NSIS 3.12](https://nsis.sourceforge.io/Download), [NSIS licenses](https://nsis.sourceforge.io/Docs/AppendixI.html)). **[VERIFIED-DOC][PLANNED]** |
| Dependency resolution | Exact vcpkg `builtin-baseline` or reviewed source superbuild; Cargo lock/vendor; pnpm lock/offline store only if UI selects TS | License and provenance are per package, not delegated to the package manager | **Required.** Floating branches, download-at-configure release builds, and unverified prebuilt binaries are vetoed. **[AUTHORITATIVE]** |

### Dependency choices explicitly not approved

- System SQLite as the release database: OS versions differ and cannot be audited as one product dependency. **PORT-VETO**
- Platform-native MP3/FLAC decode as the canonical import path: decoder/version differences undermine repeatable metadata, peaks, and render evidence. **PORT-VETO**
- A default/full FFmpeg build: it may pull GPL/nonfree codecs and a much larger parser/security surface than R0 needs. A minimal LGPL build remains an ADR alternative only. **PORT-VETO**
- JUCE under AGPLv3 or Qt under GPL/LGPL without an owner-approved distribution/compliance plan. **PORT-VETO**
- WiX 7 binaries without explicit acceptance of the current Open Source Maintenance Fee EULA; NSIS is the lower-friction R0 packaging candidate. **PORT-VETO**
- ASIO in R0. Steinberg currently offers GPLv3 and proprietary paths; a closed-source release needs the applicable proprietary approval, and trademark terms are separate ([Steinberg ASIO licensing](https://www.steinberg.net/developers/asiosdk-open/)). **PORT-VETO**
- Electron by default or any architecture that hosts the RT engine in a webview/renderer process. **PORT-VETO/RT-VETO**

## Build and release topology

```text
authoritative source + exact locks + source hashes
                    |
          reproducible per-arch builds
          /                         \
 macOS x86_64 + arm64 CI          Windows x64 CI
          |                         |
 native tests per slice            native tests
          |                         |
 universal2 assembly               NSIS offline installer
 recursive Mach-O audit            PE/import/runtime audit
 nested signing                    Authenticode signing
 notarize + staple                 signature verification
          |                         |
 Monterey Intel runtime lab        clean Windows 11 x64 lab
 Apple Silicon runtime lab         audio/device-loss lab
          \_________________________/
             cross-platform project/hash/render evidence
```

### Required build policy

- Release builds are network-disabled after dependencies are mirrored. **[PLANNED]**
- Every dependency record contains version, source URL, source hash/signature, license/SPDX, build options, transitive dependencies, minimum OS, architectures, runtime prerequisites, redistribution action, vulnerability status, owner, and evidence path. **[AUTHORITATIVE]**
- Generate SPDX or CycloneDX SBOMs for each packaged platform and diff them in release review. **[PLANNED]**
- Compile C/C++ with warnings-as-errors for owned code, stack protection, control-flow protection where supported, and no fast-math for the render kernel. Dependency warnings may be scoped but not hidden from the manifest. **[INFERENCE]**
- Sanitizer jobs run on supported developer/CI hosts; sanitizers are not shipped. Architecture-specific optimized codec/DSP paths require scalar-reference comparisons. **[PLANNED]**
- No build may fetch floating `main`, `latest`, an unversioned VC redistributable permalink, or an installer tool during package generation. Mirror and hash the exact bytes. **[INFERENCE]**

## Evidence matrix and gaps

| Gate | x86_64 Monterey 12.7.6 | macOS arm64 | Windows 11 x64 | Current status |
|---|---|---|---|---|
| Headless compile/unit tests | Host/toolchain only | No machine/artifact | No machine/artifact | `planned` |
| Native audio runtime | No implementation | No implementation | No implementation | `planned` |
| Desktop shell | ADR unselected | ADR unselected | ADR unselected | `blocked` by ADR benchmark/license choice |
| Dependency architecture/minimum OS scan | No dependencies | No dependencies | No dependencies | `planned` |
| Cross-platform semantic hash | No executable fixture | No executable fixture | No executable fixture | `planned` |
| Cross-platform offline render comparison | No renderer | No renderer | No renderer | `planned` |
| Universal2 package | Can inspect, cannot yet produce accepted build | Native run unavailable | N/A | `blocked` |
| Signed/notarized app | Tools present; identity/artifact absent | Native run unavailable | N/A | `blocked` |
| Signed offline installer | N/A | N/A | Machine/certificate absent | `blocked` |
| Clean-machine core workflow | No package | No package | No package | `planned` |
| 8-hour reliability | No application | No application | No application | `planned` |

Compilation is never promoted to runtime support. Each release evidence record must include `artifact_hash`, signature result, OS build, hardware, test-suite version, result, and limitations.

## Recommendations

1. Accept the current Monterey Intel machine as the minimum runtime lab, not the primary build host.
2. Provision one modern macOS build runner with full Xcode 15.4 (or an ADR-approved later Xcode verified with Qt 6.8) and one native Apple Silicon runtime machine.
3. Provision a clean Windows 11 x64 build/runtime machine with VS 2022 v143, Windows SDK, audio endpoints, and no developer prerequisites preinstalled during installer testing.
4. Keep ADR-0002 open. Benchmark Qt 6.8.8 commercial, Tauri, and JUCE with the same waveform/timeline/accessibility workload; accept no shell based only on vendor support tables.
5. Ask the product owner to choose commercial-versus-open-source distribution obligations before Qt/JUCE/libsndfile/TagLib are locked.
6. Use a checked-in dependency manifest and exact source hashes before the first third-party build.
7. Start with WASAPI only on Windows. Add ASIO in a later increment after the proprietary/GPL choice is signed off.
8. Make recursive minimum-OS/slice/import scanning a CI release gate from the first executable artifact.

## Blockers and veto conditions

### Genuine current blockers

- **[BLOCKED] UI license/stack decision:** Qt 6.8.8 commercial is the strongest currently documented Monterey candidate, but neither the commercial purchase nor an LGPL compliance strategy is approved.
- **[BLOCKED] Release credentials:** Developer ID/notarization authentication and Windows Authenticode certificate access are absent. Credentials must be injected only in protected release jobs.
- **[BLOCKED] Native runtime coverage:** No Apple Silicon or Windows 11 x64 machine/evidence is available.
- **[BLOCKED] Build host:** The current Monterey host lacks full Xcode; it cannot produce the accepted Qt/universal2 package workflow as configured.
- **[BLOCKED] Dependency acceptance:** No legal/security owner has approved LGPL distribution for the proposed decoder/metadata libraries.

### PORT-VETO triggers

- Raising deployment target above 12.0 or using a post-Monterey API without a runtime guard and tested fallback.
- A universal app containing any required thin-only nested binary.
- Calling `compiled` or Rosetta-translated execution “native support.”
- Persisting platform paths/types in semantic state or hashing SQLite/database bytes as canonical project state.
- Requiring Store, network, Rosetta, Neural Engine, or an AI accelerator for the core workflow.
- Shipping an installer whose prerequisites are downloaded on first run rather than bundled/offline-capable.
- Shipping unreviewed GPL/nonfree codec or ASIO code in a proprietary product.
- Claiming Windows 10 compatibility without adding it to the matrix and executing the full runtime gate.

## Handoff

- Interfaces changed: none.
- Files intentionally changed: this report only.
- Commands run: repository enumeration; `sw_vers`; `uname -m`; hardware query; Xcode/SDK/compiler/build-tool/runtime version checks; Git status; release-tool presence checks.
- Result: R0 platform path is plausible; all product compatibility remains `planned` or `blocked` pending artifacts and native runtime evidence.
- AG-00 synthesis requests: preserve the build-host/runtime-lab distinction; retain ADR-0002 as a gate; create owner decisions for UI and LGPL strategy before dependency lock; do not schedule ASIO in R0.
