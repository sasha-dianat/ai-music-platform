# ADR-0008: Schema Versioning and Migration

- Status: accepted for R0 interfaces
- Date: 2026-08-05
- Requirements: DEC-008, DEC-021, NFR-022, NFR-038, NFR-039

## Decision

Semantic schema and canonical-serializer versions are independent monotonically increasing integers. R0 writes and reads schema version 1 only. A newer unknown semantic or canonical version is never interpreted as the current version: the application either opens it through an explicitly implemented read-only compatibility path or rejects it with `InvalidSchema` without mutation.

Every migration is a named, version-to-version operation over canonical state. It validates the source, writes into a transaction or new package staging area, validates the target, records the migration command and before/after hashes, and commits atomically. Failure leaves the last valid version recoverable. Migrations never rewrite immutable asset bytes merely to change schema metadata.

Once four or more major semantic versions exist, the release gate requires working readers for the current and three preceding major versions. Until then, every released version remains readable. Dropping a reader requires an explicit ADR, a conversion tool, fixtures from every affected version, and recovery evidence.

## Consequences

Compatibility claims are backed by golden packages and migration tests rather than permissive deserialization. Unknown fields cannot silently disappear from canonical state; deliberately preserved unavailable data uses explicit opaque extensions and is never executable.
