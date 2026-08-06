# CD-010-01 — Provenance and Export Manifest Closure

Issue: #9
Status: implemented_tested; pending review
Owner: AG-07
Reviewers: AG-04, AG-08, AG-10, AG-00

## Vertical slice

```text
derived asset
→ exact parent and provenance validation
→ transitive contribution/rights closure
→ fail-closed export authorization
→ canonical manifest bound to artifact and limitations
→ separately authorized sidecar publication
```

## Component disposition

- Reuses: C-004 ProjectCore, C-007 AssetStoreLocal, C-012 OfflineRenderer boundary, C-037 rights
  policy client, C-038 provenance client, existing WAV/MIDI publication permits.
- Modifies: `modules/domain`, `modules/rights-provenance`, `apps/cli`.
- Creates: manifest build/hash/publication service, transitive lineage closure, negative lineage graph
  validation, and smoke evidence fields.

## Acceptance

- derived assets require existing unique parents and a provenance node containing their output hash;
- source contribution asset hashes match canonical assets;
- asset and provenance ancestry are acyclic;
- rights closure includes transitive original and derived contributions;
- manifest binds authorization, artifacts, policy, rights versions, obligations, claims, limitations,
  and tool version;
- manifest claim keys cannot contain credential/secret/token/password material;
- WAV and manifest each consume a fresh scoped one-time authorization;
- full Foundation gate passes.

## Evidence

- 39 Rust tests and documentation tests passed;
- strict Clippy passed;
- Foundation smoke emitted WAV, manifest, MIDI, and evidence JSON;
- native audio CTest passed 1/1;
- detailed hashes and limitations: `docs/implementation/11-cd-000-execution.md`.

## Known limitation

The WAV remains a deterministic conformance source, not the graph-connected multitrack render. That
integration is isolated in CD-010-02.
