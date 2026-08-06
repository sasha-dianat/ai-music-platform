# CD-010-03 — Media Formats, SRC, Waveforms, and Failure Corpus

Issue: #9
Status: WAV/cache work ready; compressed codecs and SRC blocked by BLK-003
Owner: AG-02
Reviewers: AG-01, AG-03, AG-04, AG-07, AG-08
Depends on: CD-010-02

## Vertical slice

```text
immutable imported media
→ verified format probe/metadata
→ worker decode with exact frame continuity
→ explicit project-rate SRC
→ bounded PCM blocks
→ content-addressed multiresolution peak cache
→ graph playback/render source
→ corruption/fault/compatibility evidence
```

## Authorized work

- Build the dependency-free WAV peak-cache and failure-corpus path now.
- Define exact codec/SRC capability, error, version, license, and runtime evidence contracts.
- Do not add MP3, FLAC, metadata, or SRC libraries until BLK-003 records approved exact versions,
  source hashes, license/redistribution terms, binary slices, minimum OS, and security evidence.

## Tasks

1. Freeze decoder worker/block/seek/cancellation errors and cache-key/version contracts.
2. Implement content-addressed min/max/RMS peak pyramids from verified WAV blocks with atomic cache
   publication and corruption recovery.
3. Add truncation, malformed chunks, oversized declarations, non-finite PCM, discontinuity, seek,
   cancellation, low-disk, and cache-corruption fixtures.
4. Produce the codec/SRC decision matrix and owner/legal approval packet required by BLK-003.
5. After approval, integrate MP3/FLAC/metadata adapters and explicit deterministic SRC behind the
   frozen ports.
6. Prove imported media feeds both graph rendering and future playback without callback I/O.

## Exit gate

- waveform cache is deterministic, bounded, portable, and regenerable;
- corrupt media/cache never becomes canonical project state or callback input;
- decode blocks are contiguous and exact or return typed failure;
- approved MP3/FLAC/WAV matrix passes independent fixtures;
- SRC quality, latency, deterministic-offline behavior, license, and platform slices are recorded;
- no dependency or platform claim exceeds runtime evidence.
