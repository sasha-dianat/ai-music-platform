# ADR-0001: Foundation Language Boundaries

- Status: proposed
- Date: 2026-08-05
- Requirements: DEC-003 through DEC-006, DEC-011, DEC-016, NFR-001 through NFR-003, NFR-019

## Context

The R0 slice needs hard real-time audio, portable durable project state, and an accessible cross-platform control surface. The repository is greenfield, and the current minimum host is macOS Monterey 12.7.6 on Intel.

## Proposed decision

- C++20 owns the real-time graph, render kernel, device backend contracts, and later plugin/DSP hosting.
- Rust owns new non-real-time domain/storage/CAS/media orchestration where dependency evidence passes.
- TypeScript owns UI/control only; it cannot be the audio callback process or the canonical source of project state.
- Cross-language boundaries are narrow, versioned, and serialization-based. Protobuf is preferred once two processes need the contract; no internal MCP bus.
- The first executable slice is headless. Desktop shell selection remains a separate decision.

## Consequences

This follows the blueprint and isolates RT safety, but introduces integration/build cost. The implementation must avoid duplicating canonical schemas in three languages; generated representations or a single owned schema are required before cross-process integration.

## Acceptance evidence required

- Pinned toolchains build on macOS 12 x86_64 and CI targets.
- C++ callback harness demonstrates fixed allocation and bounded execution.
- Canonical project fixture produces the same bytes/hash across supported targets.
- Dependency manifest records license, minimum OS, architectures, prerequisites, and source evidence.
