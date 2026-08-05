# FND-010 Version 1 Trust/Product Contract Review

Reviewer roles: AG-01 / AG-05 / AG-07 / AG-10
Reviewed candidate: `sha256:83a526ae59f083212805a957f48ae8c7776b00233dbae72251c5446e2785da66`
Date: 2026-08-05

## Decision

**APPROVED for Version 1 interface freeze.**

- MUSIC: approved.
- AI: approved.
- SEC: approved.
- INTEROP: approved; the former `FND-010-P0-01` `INTEROP-VETO` is closed.
- Remaining P0-P3 findings in this focused review: none.

Approval is for the frozen contract design and its shared-type tests. Local-mock network denial, the private runtime export permit, TOCTOU publication revalidation, actual MIDI bytes/validator execution, rights-policy behavior, and audible edit behavior still require implementation/runtime evidence before product or release claims.

## Former P0 closure

Requirements: INV-014, DEC-029, FR-661, FR-681, FR-682; ADR-0006.

`modules/shared-types/src/interchange.rs` now closes the silent-loss path:

1. `InterchangeSelection` is a separate canonical contract whose `BTreeSet<InterchangeItemIdentity>` is constructed outside the adapter from the immutable project/profile.
2. Its hash uses the versioned domain `amp-interchange-selection\0v1\0`.
3. `InterchangeReport::validate_complete(&selection)` requires the report's exact unique identity set, item count, selected count, and selection hash to equal the external selection; an adapter cannot omit an element and repair only its own counter.
4. Disposition summary accumulation uses checked addition. Overflow fails closed instead of wrapping or panicking.
5. A successful MIDI report requires a non-empty external selection, non-empty unique output hashes, `ValidatorStatus::Passed`, and a versioned validator record whose validated hash set equals all output hashes.
6. Success with a blocker, duplicate report identity, count/summary mismatch, arbitrary selection hash, or empty successful MIDI selection/output fails with `InterchangeLossUnclassified`.

The tests include valid reconciliation plus negative probes for external-selection hash mismatch, empty/self-attested successful MIDI, selected-count mismatch, and summary-counter overflow. The exact set equality and output-hash equality branches additionally enforce omitted/unexpected identity and incomplete/duplicate artifact rejection.

## Other confirmed contract gates

| Area | Result |
|---|---|
| Producer edits | Versioned, non-destructive commands remain suitable for validated move/trim/split/fade/crossfade/gain. ADR-0004 fixes `N >= 2` fade/crossfade endpoints and forbids participating edge-fade overlap with an explicit crossfade. |
| Local mock/provider | The request binds provider/version/descriptor, capability, payload/input hashes, policy decision, seed, credential reference, network permission, and egress destinations. Output bytes flow through `DerivedAssetSink`; shared results contain artifact hashes/length/type. |
| Job state/lineage | Legal state edges are typed and tested. Generation/provenance retain input/output, recipe/provider/model, policy/right versions, parameters/seed, and network-use evidence. |
| Rights/export | Composition, recording, voice, and style remain distinct. `REVIEW` is fail-closed. The shared authorization object is an audit record; ADR-0005 reserves the non-serializable runtime permit to the rights implementation and requires freshness revalidation before publication. |
| Secrets/egress | Provider requests carry only credential references, not secret bytes, and explicitly bind network/egress permission. R0 local mock requires no credential, network disabled, and an empty destination set. |
| Provenance wording | ADR-0005 correctly limits provenance to exact application lineage and explicitly rejects interpreting hashes, declarations, or claims as proof of external truth or copyright clearance. |

## Commands and results

```text
find modules/shared-types native/audio-engine/include ... | sort | shasum
PASS — 83a526ae59f083212805a957f48ae8c7776b00233dbae72251c5446e2785da66

cargo fmt --all -- --check
PASS

cargo test -p amp-types --all-targets --offline
PASS — 13 passed, 0 failed

cargo clippy -p amp-types --all-targets --all-features --offline -- -D warnings
PASS

git diff --check -- <reviewed candidate paths>
PASS
```

The Rust test and Clippy gates were run with an isolated temporary target directory to avoid concurrent build-cache locks; no contract source was modified by this review.
