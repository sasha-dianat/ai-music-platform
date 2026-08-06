# CD-010-05 — Portable Project, Migrations, and Recovery

Issue: #9
Status: SQLite v1→v2 migration, startup replay recovery, and collected package v1 implemented/tested
Owner: AG-04
Reviewers: AG-01, AG-03, AG-07, AG-08, AG-10
Depends on: CD-000 canonical/storage contracts; CD-010-01 provenance closure

## Vertical slice

```text
released SQLite v1 fixture → online SQLite backup → transactional schema v2 migration/ledger
current database → page/FK/schema checks → canonical command replay → head repair or fail closed
project genesis + complete command history + required CAS objects
→ bounded deterministic collected package v1
→ strict preflight/replay/hash verification → CAS promotion → one database import transaction
→ exact re-export and reopen
```

## Completed work

- [x] Add monotonic SQLite schema version 2 and an append-only checksummed migration ledger.
- [x] Back up a live WAL database through SQLite's supported backup API before the v1→v2 change.
- [x] Make migration DDL, ledger rows, verification result, and active version one transaction.
- [x] Reject unknown newer `user_version` or ledger versions before backup/upgrade mutation.
- [x] Verify database pages, foreign keys, required tables/indexes, and append-only triggers at startup.
- [x] Replay every canonical command and its stored inverse/result from immutable genesis at startup.
- [x] Repair only a divergent materialized head and append a recovery record; corrupt history blocks open.
- [x] Define bounded collected package v1 with strict canonical manifest and deterministic byte order.
- [x] Preserve all assets reachable from genesis, current state, and asset-registration history for undo.
- [x] Verify complete command replay, semantic hashes, asset identities, truncation, trailing bytes, and limits.
- [x] Import CAS objects before one atomic database transaction, so failures never commit partial projects.
- [x] Add a mandatory `project-recovery-smoke` export/import/re-export/reopen conformance path.

## Exit gate

- released SQLite v1 migrates to v2 with a content-addressed backup and verified immutable ledger;
- injected post-backup/pre-commit failure leaves v1 active and a retry reaches one valid v2 state;
- unknown newer versions are rejected without backup or migration;
- startup produces either the replayed complete head or a typed integrity failure, never a hybrid log/head;
- collected packages are bounded, canonical, path-independent, offline, and include their undo asset horizon;
- malformed/corrupt/truncated/newer packages commit no project rows;
- source → package → fresh stores → package yields identical package bytes and project tree hash;
- the workspace gate, strict Clippy, and YAML validation pass.

## Scope boundary

Semantic schema v1 and package v1 are the only released formats. NFR-018 therefore requires the v1
reader today; no fictional v0/v2 semantic reader is claimed. SQLite schema versions are local
materialization revisions, not semantic project major versions. Explicit user-facing backup restore,
autosave scheduling, long-running/resumable semantic transforms, multi-process writers, encrypted
packages, general third-party ZIP/interchange compatibility, cross-OS round trips, and
low-disk/process-kill campaigns remain later gates. The subsequent narrow owned R0 interchange
profile is tracked separately by `CD-010-06-supported-r0-interchange.md`.

## Evidence

- Execution record: `../15-cd-010-05-execution.md`
- Compatibility matrix: `../project-version-recovery-matrix.yaml`
- Store/package implementation: `../../../modules/project-store`
- Mandatory gate: `../../../scripts/check-foundation.sh`
