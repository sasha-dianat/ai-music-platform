# 11 — CD-000 Execution and Recovery Checkpoint

Date: 2026-08-06
Owner: AG-00
Status: active
Branch: `agent/cd-000-program-baseline`
Parent: `program/commercial-distribution-roadmap`

## Outcome

CD-000 has moved from roadmap definition into executable control. The complete blueprint inventory,
phase mapping, blocker ownership, and first CD-010 task packets are versioned. The uncommitted
provenance/manifest checkpoint was also preserved from the damaged external-drive checkout and
verified in a safe worktree.

CD-000 is not yet complete. It remains open for release-council scope approval, owner acceptance of
the blocker inputs, and review of the traceability dispositions.

## Checkout recovery

The external-drive working tree is readable, but its Git object database is not trustworthy:

- `HEAD` and the local/remote Foundation refs point to `658378c`, whose commit object is missing;
- `git fsck --no-reflogs --full` reports missing commits, trees, and blobs plus invalid cache-tree
  pointers;
- the working `modules/domain/src/lib.rs` is truncated to 225 lines and is identified as binary/OpenPGP
  data rather than Rust source;
- no repair, reset, checkout, object deletion, unmount, or overwrite was attempted.

A checksum comparison against the GitHub-backed Foundation baseline found exactly three source-content
differences. Two were recovered byte-for-byte:

| File | Recovered SHA-256 | Result |
|---|---|---|
| `apps/cli/src/main.rs` | `ff5b60e4805fc9e7d3e67a5d72540bb978e77d1fd6be19b40425194ff2d92b57` | exact drive/safe match |
| `modules/rights-provenance/src/lib.rs` | `107807c53b2763c4e4a007ddd527778a93bb31436a8a484dd425a59e3009702c` | exact drive/safe match |
| `modules/domain/src/lib.rs` | drive content corrupt | reconstructed from intended invariants and independently tested |

The reconstructed domain validation now requires:

- every derived asset to have unique, existing parents;
- every derived asset to bind an existing provenance node that declares its output hash;
- provenance keys and node IDs to agree;
- provenance parents to be unique and existing;
- every source contribution to bind an existing asset and exact content hash;
- asset and provenance ancestry graphs to be acyclic.

## Recovered vertical slice

The Foundation smoke flow now publishes a rights-authorized canonical sidecar manifest for the WAV
artifact. The manifest binds the project tree, export spec, decision, authorization, artifact hash,
transitive provenance, rights record versions, obligations, claims, limitations, and tool version.

Evidence from the safe worktree:

| Artifact | SHA-256 | Bytes |
|---|---|---:|
| WAV | `18cebb1466e689dda57ad7c4da278cab1677516b4dce673c8981b50249e56b8d` | 1,964 |
| Manifest file | `e6a72b0ed631fb36072024301d96b6bce6fb2b10a2733c6d9a6e89dd690a310f` | 1,050 |
| MIDI | `8ac9b189dfe8380bd7b877056090b2d5df114fe66c55982d5e91bdd2cbf280cf` | 54 |

The manifest's domain-separated canonical hash is
`sha256:1920b432b36c9ecb3e1e230c6d091f0933eaadc2a7919fe32b9e143dbc14d589`.
UUID-bearing evidence/manifest file hashes vary per smoke execution; the deterministic WAV, MIDI,
source fixture, and mock output hashes remain stable.

## Validation

Command: `bash scripts/check-foundation.sh`

- 39 Rust unit tests passed;
- Rust documentation tests passed;
- strict Clippy with `-D warnings` passed;
- headless CAS/project/mock/rights/WAV/manifest/MIDI smoke passed;
- native C and C++ compiled with AppleClang 14;
- native audio CTest passed 1/1.

This evidence is `implemented_tested` on the current macOS Monterey Intel host. It does not claim
Apple Silicon, Windows, universal2, graph-connected multitrack WAV, device playback, compressed media,
desktop UI, or release-package support.

## CD-000 control artifacts

- `team/complete-commercial-platform-board.yaml`: phase and task registry.
- `team/complete-traceability-matrix.yaml`: complete compact requirement/component/phase ownership.
- `team/cd-000-blocker-register.yaml`: unblock owners and required inputs.
- `team/CD-000-TASKS.md`: ordered phase checklist.
- `task-packets/CD-010-01-provenance-manifest-closure.md`: recovered tested slice.
- `task-packets/CD-010-02-graph-connected-render.md`: next implementation slice.
