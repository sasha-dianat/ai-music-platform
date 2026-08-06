# CD-010-06 Supported R0 Interchange Execution

Date: 2026-08-06
Status: implemented and tested on the current host; independent/external-DAW review pending
Issue: #9
Owner: AG-10
Reviewers: AG-01, AG-04, AG-07, AG-08

## Outcome

The former DAWproject/stem failure placeholders now have executable, loss-explicit R0 profiles.
DAWproject output is a real deterministic ZIP container with official-schema-valid XML and collected
WAV media. A versioned AMP sidecar carries the canonical project and opaque bytes, making the exact
owned profile recoverable without pretending those fields are natively understood by other DAWs.
The MIDI fixture now imports as well as exports. PCM24 BWF v2 stems carry a sample time reference and
are accepted as a set only when start, rate, channels, and frame count all agree.

```text
project/CAS → DAWproject XML + media + AMP sidecar → ZIP/hash/report
           → bounded validate/import → exact project tree

SMF Type-1 bytes ↔ exact owned tempo/note fixture

PCM24 sources → BEXT v2 RIFF/RF64 headers → aligned set → manifest/hash/report
```

## Standards and trust boundary

The official DAWproject schemas and MIT license are pinned from `bitwig/dawproject` commit
`ee4dcdde75940f30e14e55401a26955a58b8322b`; the mandatory gate verifies their local hashes before
using them. MIDI is pinned to Standard MIDI Files RP-001 v1.0. BWF follows EBU Tech 3285 v2. RF64
header layout follows EBU Tech 3306 v2, with the explicit caveat that the same publication says
BW64 should now replace RF64.

The ZIP reader accepts only sorted unique UTF-8 store entries with fixed bounds. It rejects absolute,
parent, empty, backslash, colon, case-colliding, compressed, encrypted, extra-field, commented,
multi-disk, CRC-mismatched, gapped, truncated, or trailing input. XML is regenerated and byte-matched
on owned-profile import; official XSD validation is a separate gate, not replaced by that check.

## Loss accounting

The application derives a selection before adapter output. Every selected identity has one terminal
disposition and reconciles with the existing frozen report contract. Core project/track/media
mappings are exact; integer sample positions emitted as decimal seconds are `approximated`; complete
canonical AMP application domains and unknown state are `preserved_opaque`. Successful artifacts
carry unique hashes and a passed versioned validator binding. Rights authorization remains upstream,
and the integrated smoke publishes DAWproject, MIDI, and the stem manifest through one-use permits.

## Failure and interoperability evidence

| Case | Result |
|---|---|
| Identical DAWproject export | exact repeated ZIP bytes |
| Official `Project.xsd` / `MetaData.xsd` | emitted XML validates |
| `unzip -t` | every collected entry and CRC validates |
| Exact AMP-profile import | canonical project state/tree reproduced |
| Corrupt DAWproject | rejected before import success |
| Owned SMF Type-1 export/import | exact tempo, PPQ, channel, key, velocity, duration |
| Corrupt/truncated SMF | rejected |
| PCM24 BWF v2 | BEXT version/order/reserved/loudness/time reference validated |
| Two-stem set | common start/rate/channels/frames and unique hashes validated |
| Shifted BWF time reference | entire consolidated set rejected |
| Oversized computed BWF | RF64/ds64 selected by checked arithmetic |

## Validation

The mandatory command is:

```sh
bash scripts/check-foundation.sh
```

It now includes `amp-cli interchange-smoke`, vendored-schema hash verification, official XSD checks,
and an independent ZIP integrity test in addition to all prior Rust/native/smoke gates. Local retained
evidence is written to `.amp-work/interchange-smoke/output/interchange-evidence.json` with the actual
artifact hashes, report counts, rights decisions, round-trip results, and failure-corpus outcomes.
The completed local run passed 72 Rust tests, strict workspace Clippy, four smoke commands, both XSD
checks, vendored-file hash verification, ZIP integrity, C11/C++20 syntax, and native CTest 1/1.

## Honest scope boundary

This is host-scoped evidence using owned fixtures. It is not general third-party DAWproject import,
an Ableton/Bitwig/Studio One/Reaper runtime result, full editable MIDI, large-file RF64 execution,
BW64/ADM/iXML support, codec/SRC completion, or macOS arm64/Windows conformance. Those claims remain
gated by independent review, external application fixtures, BLK-003, and CD-030.
