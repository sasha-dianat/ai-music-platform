# ADR-0002: Desktop Shell Selection

- Status: proposed; intentionally not selected
- Date: 2026-08-05
- Requirements: DEC-018, FR-780 through FR-783, FR-792, NFR-008, NFR-019, NFR-020, NFR-034

## Context

The shell must run on Monterey Intel/ARM and Windows 11 x64, provide keyboard and assistive-technology access, render dense waveforms/timelines efficiently, and keep the RT engine outside any webview process.

## Candidates

- Tauri with a TypeScript UI and native core process.
- Qt/QML with native accessibility and rendering.
- JUCE application shell with custom/native views.

Electron is not the default and requires an explicit footprint, support, and update-policy justification.

## Gate

Before acceptance, pin an exact version and record official minimum-OS/architecture/license evidence, a launch/package prototype on Monterey Intel, keyboard/screen-reader semantics, high-DPI behavior, idle/loaded CPU and memory, IPC round-trip, offline operation, signing implications, and Windows build evidence. Until then, desktop UI is `planned` and must not constrain domain contracts.
