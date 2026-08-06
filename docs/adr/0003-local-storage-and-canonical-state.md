# ADR-0003: Local Storage and Canonical State

- Status: accepted for R0 interfaces
- Date: 2026-08-05
- Requirements: DEC-007, DEC-008, DEC-021, FR-001, FR-004, FR-011, FR-017, NFR-022, NFR-029, NFR-038, NFR-039

## Decision

- A portable project package contains versioned canonical semantic state, append-only commands/commits, and hash-based asset references.
- SQLite WAL materializes/query-indexes local state and command records; migrations are transactional. SQLite database bytes are not the cross-platform canonical hash input.
- Asset bytes live in a filesystem SHA-256 CAS and are atomically committed after stream verification. Source paths are optional local hints outside semantic identity.
- Canonical serialization uses UTF-8, lexicographic object-key ordering, deterministic collection ordering, locale-independent finite numbers, UTC timestamps, lowercase hexadecimal hashes, UUID logical IDs, and integer sample positions with explicit sample rate.
- Undo/redo is implemented as validated inverse/reapply commands appended to history, never by deleting history.

## Consequences

The format remains portable and auditable, but schema migrations and semantic hash fixtures become release-critical. Absolute paths, OS-native handles/types, secrets, and mutable provider state are forbidden in canonical entities.

## Implemented R0 profile (CD-010-05)

The SQLite implementation uses WAL, foreign keys, `synchronous=FULL`, strict tables, append-only
history/ledger guards, a supported online backup before v1→v2 migration, and startup page/FK/schema
plus canonical replay verification. A valid log may reconstruct a torn materialized head; an invalid
log is never rewritten or guessed through.

Collected package v1 is path-independent and binds canonical genesis, the complete forward command
log, final semantic hash, and the sorted CAS asset set needed by both current state and undo history.
Import verifies/replays before mutation, promotes CAS objects, then uses one database transaction.
Safe orphan objects are possible after a late failure; partial projects and committed dangling asset
references are forbidden.
