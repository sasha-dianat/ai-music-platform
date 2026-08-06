# CD-010-05 Portable Project, Migration, and Recovery Execution

Date: 2026-08-06
Status: implemented and tested on the current host; independent/cross-platform review pending
Issue: #9
Owner: AG-04
Reviewers: AG-01, AG-03, AG-07, AG-08, AG-10

## Outcome

The local project boundary now has a recoverable SQLite schema upgrade, startup command-log replay,
and a deterministic collected-project transport:

```text
SQLite v1 + WAL → supported online backup → one verified v2 transaction
v2 startup → quick/FK/schema checks → replay genesis + ordered commands
               ├─ valid log + stale head → exact head repair + recovery event
               └─ invalid log/schema     → fail closed without repair

source DB + source CAS → AMPPKG01 v1 → fresh CAS + one DB transaction
→ verified replayed project → exact AMPPKG01 v1 re-export
```

## SQLite migration and recovery

Schema v2 adds `migration_history` and `recovery_events`, both protected by update/delete rejection
triggers. The v1→v2 migration uses the bundled SQLite backup API against the live connection, syncs
the staging database, hashes it, promotes it to a non-overwriting content-addressed backup name, and
then runs DDL, verification, v1/v2 started/completed ledger-event insertion, and `user_version=2` in
one immediate transaction.

Startup rejects a `user_version` above 2 or any unknown migration-ledger version before it creates a
backup or applies v2. It verifies page health, foreign keys, and every required table/index/trigger.
For every project it decodes canonical genesis and ordered command rows; checks contiguous sequence,
group/project identity, fingerprint, stored inverse, stored result, and reducer output; then compares
the exact canonical materialized head. Only a fully valid replay may repair the materialization. A
corrupt immutable row aborts startup and the recovery transaction writes nothing.

## Collected package v1

`AMPPKG01` is a bounded, dependency-free stream: magic/version, a sized canonical manifest, sized
canonical genesis, ordered sized canonical forward groups, then sorted unique CAS objects. The
manifest binds semantic/serializer versions, project identity/revision/tree hash, genesis hash,
command count/log hash, collection mode, required asset identities, and explicit opaque extensions.

Export verifies replay equals the materialized head and verifies every CAS object before writing.
The collection includes assets in genesis, current state, and every `RegisterAsset` command so undo
history does not become media-lossy. Import rejects unknown/noncanonical fields and versions, applies
the command log in memory, verifies all hashes and declared assets, rejects truncation/trailing bytes,
streams verified objects into CAS, and only then imports genesis plus all groups in one SQLite
transaction. A late failure can leave a safe unreferenced CAS object; it cannot leave a partial or
dangling committed project.

## Failure and compatibility evidence

| Case | Result |
|---|---|
| Real SQLite v1 fixture | verified backup; complete v1/v2 ledger; active v2; project unchanged |
| Injected failure before v2 commit | v1 remains active; retry succeeds; one verified backup reused |
| Newer `user_version` or ledger row | `InvalidSchema`; no backup/upgrade mutation |
| Torn/corrupt materialized head with valid log | exact replay repair and append-only recovery event |
| Corrupt command row | startup `IntegrityFailure`; no recovery write |
| Removed append-only trigger | startup `IntegrityFailure` |
| Package export/import/re-export/reopen | exact project, history, asset, and package bytes |
| Newer/oversized/corrupt/trailing/truncated package | typed rejection and no project row |

The machine-readable matrix is `project-version-recovery-matrix.yaml`. Semantic schema v1 is the
only released major, so its reader is the complete present NFR-018 set. SQLite v1/v2 are local storage
revisions and are not counted as semantic major versions.

## Validation

The mandatory gate is:

```sh
bash scripts/check-foundation.sh
```

It includes all workspace tests and strict Clippy, the Foundation and graph smokes, the new
`project-recovery-smoke`, native ABI syntax checks, the native build/CTest suite, and
`git diff --check`; the changed YAML ledgers are parsed separately. The project recovery smoke proves deterministic source export, fresh-store
import, exact re-export, CAS verification, repository verification, and reopen/replay outside the
unit-test module.

The completed run passed 68 Rust tests, strict Clippy with `-D warnings`, all three smoke commands,
C11/C++20 header checks, native CMake/Ninja, CTest 1/1, both changed YAML parses, and the diff check.

## Honest scope boundary

This is implemented/tested for the current host and self-authored fixtures. It is not yet evidence
for three prior semantic majors, automatic/user-facing backup restore, process-kill or disk-full
recovery, network filesystems, concurrent processes, encrypted packages, third-party container
compatibility, long semantic transforms, or cross-platform byte equality. Autosave scheduling and
general third-party interchange remain later gates; the separate narrow owned R0 interchange profile
is recorded by `16-cd-010-06-execution.md`.
