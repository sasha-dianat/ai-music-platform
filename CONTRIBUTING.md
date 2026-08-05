# Contributing to AI Music Platform

This repository advances through reviewed Foundation tasks, not untracked feature drops. Start with
`docs/implementation/team/task-board.yaml` and the linked requirement IDs before changing code.

## Branch and pull-request workflow

1. Branch from the current `main` as `agent/<task-id>-<short-description>` or
   `developer/<task-id>-<short-description>`.
2. Keep one functional ownership area per branch. Shared-contract changes require a decision-log
   entry and the reviewers listed in `docs/implementation/team/interface-registry.md`.
3. Commit coherent checkpoints with the task ID in the subject when practical. Do not mix local
   build output, credentials, provider payloads, imported media, or unrelated changes.
4. Push the branch and open a draft pull request early. Link its task issue and keep evidence and
   limitations current as implementation progresses.
5. Run `scripts/check-foundation.sh` before requesting review. Record unavailable platform checks
   as `planned` or `blocked`; compilation is not runtime compatibility evidence.
6. Merge only after every applicable domain veto is cleared. Tag completed phase boundaries; do
   not tag an unverified checkpoint as a release.

## Evidence vocabulary

Use only these statuses for claims:

- `implemented_tested`
- `implemented_unverified`
- `compiled_only`
- `designed`
- `planned`
- `blocked`

Never claim production readiness, rights safety, audible quality, timing performance, minimum-OS
support, or cross-platform compatibility without evidence attached to the pull request.

## Required review surfaces

- Project/state/command/CAS work: DATA and QA.
- Render, media, callback, device, or DSP work: RT, PORT, QA, and music workflow where audible.
- Provider, prompt, network, credential, export, rights, or provenance work: AI, SEC, and QA.
- Import/export adapters: INTEROP, DATA, SEC, and QA.
- Desktop workflows: UX/accessibility, music workflow, PORT, and QA.

The canonical source files and frozen contracts must never be weakened merely to make an adapter,
test, or platform build pass.
