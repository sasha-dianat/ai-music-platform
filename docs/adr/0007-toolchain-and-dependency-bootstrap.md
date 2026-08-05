# ADR-0007: Toolchain and Dependency Bootstrap

- Status: accepted for Wave 1; media/UI portions deferred
- Date: 2026-08-05
- Requirements: DEC-004 through DEC-006, NFR-019, NFR-026, SEC-008, SEC-023

## Decision

- Pin Rust 1.97.1 for non-RT Wave 1 with `Cargo.lock`, rustfmt, Clippy, and macOS x86_64/arm64 plus Windows MSVC standard-library targets. Rust officially supports platform floors below macOS 12; product evidence still comes from our builds/runs.
- Use C++20 with CMake project minimum 3.28. Set deployment target 12.0 on every macOS target and keep fast-math disabled in the render kernel.
- Bundle SQLite through the audited Rust binding for the local project store; database bytes are noncanonical. Exact SQLite version/build flags and source ID are captured from the resolved lock/build before integration.
- Wave 1 third-party code is limited to permissive or public-domain dependencies whose exact versions/licenses appear in the dependency manifest.
- Qt/JUCE/Tauri remains under ADR-0002. Tauri is benchmarkable without the Qt/JUCE commercial/copyleft choice but is not accepted until timeline/accessibility/performance/package evidence exists.
- MP3/FLAC/metadata/SRC choices remain deferred. Proposed LGPL/MPL dependencies are not locked without an owner-approved distribution/compliance strategy.
- ASIO is excluded from R0.

## Consequences

Portable project/CAS/command development is unblocked. Full media import, desktop packaging, and release signing remain intentionally separate gates rather than hidden transitive commitments.
