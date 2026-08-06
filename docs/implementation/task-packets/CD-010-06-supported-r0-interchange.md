# CD-010-06 — Supported R0 Interchange

Issue: #9
Status: implemented/tested on the current host; independent and external-DAW review pending
Owner: AG-10
Reviewers: AG-01, AG-04, AG-07, AG-08
Depends on: frozen interchange contracts, immutable CAS, rights publication gate, deterministic render

## Vertical slice

```text
immutable project + CAS + independent selection
  → DAWproject 1.0 XML + collected media + canonical AMP sidecar + exhaustive report
  → bounded deterministic ZIP → strict AMP-profile import → exact canonical tree

owned SMF Type-1 fixture → strict write/parse → exact fixture reconstruction + report

aligned graph-shaped sources → PCM24 BWF v2 → per-file validation
  → shared start/rate/channels/frames → canonical stem manifest + exhaustive report
```

## Completed work

- [x] Pin official DAWproject 1.0 schemas and MIT license to an exact upstream commit and hashes.
- [x] Implement deterministic, store-only ZIP writing plus bounded untrusted ZIP parsing.
- [x] Emit official-schema-valid `project.xml` and `metadata.xml` for one audio arrangement.
- [x] Collect immutable WAV media by SHA-256 and reject missing, corrupt, duplicate, or unexpected data.
- [x] Preserve the complete canonical AMP project plus opaque blobs without calling that native support.
- [x] Import and validate the exact AMP-owned DAWproject profile with exact project-tree recovery.
- [x] Parse the owned Type-1 SMF profile and reconstruct tempo, PPQ, channel, key, velocity, and duration.
- [x] Write/validate PCM24 BWF v2 metadata with exact sample time reference.
- [x] Select RIFF or legacy RF64 headers from checked exact-size arithmetic.
- [x] Reject corrupt DAWproject/MIDI/BWF and any misaligned stem in the consolidated set.
- [x] Bind every successful output to a passing validator and exhaustive `InterchangeReport`.
- [x] Publish retained smoke artifacts only through the existing one-time rights authorization service.
- [x] Add the integrated command and official-schema/archive checks to the mandatory local gate.

## Exit gate

- deterministic DAWproject bytes repeat from the same immutable project and CAS;
- the emitted XML validates against the exact pinned official 1.0 schemas;
- exact owned-profile import reproduces the complete canonical project tree;
- every non-native application domain or opaque blob is explicitly `preserved_opaque`;
- MIDI is non-empty, independently parsed, and exact only for the declared two-track fixture profile;
- every BWF stem has the same time reference, sample rate, channel count, and frame count;
- manifest and all artifacts have unique SHA-256 identities bound to passing validation;
- corruption and alignment failure cases fail closed;
- strict formatting, workspace tests, Clippy, native tests, XML validation, ZIP validation, and diff checks pass.

## Scope boundary

This does not claim arbitrary third-party DAWproject import, external DAW application round-trip,
editable project MIDI, broad SMF event support, compression/encryption/data descriptors in ZIP,
large-file RF64 execution, BW64, ADM, iXML, cue/axml, or cross-platform byte equality. DAWproject
sample positions are written as decimal seconds and reported `approximated`; canonical integer sample
state remains exact only in the versioned AMP sidecar. EBU Tech 3306 v2 identifies BW64 as the
current replacement for RF64; legacy RF64 is implemented only because the authoritative blueprint
explicitly requires it, and no modern-preference claim is made.

## Evidence

- Execution record: `../16-cd-010-06-execution.md`
- Profile matrix: `../interchange-r0-profile-matrix.yaml`
- Implementations: `../../../modules/interchange`, `../../../native/media`
- Integrated command: `../../../apps/cli/src/interchange_smoke.rs`
- Pinned schema/license: `../../../third_party/dawproject`
- Mandatory gate: `../../../scripts/check-foundation.sh`
