# Foundation WAV adapter

This crate implements the narrow, dependency-free WAV profile used by the R0 owned-fixture and
offline-render gates. It verifies the caller-supplied SHA-256 identity before probing or decoding,
parses RIFF chunks with checked bounds and padding, and supports PCM16, PCM24, and IEEE float32.

The writer emits a fixed RIFF/WAVE chunk order for float32 or PCM24, validates every planar block,
uses deterministic seeded TPDF dither when requested, rejects non-finite samples, and returns the
hash of the exact bytes written.

Limitations are deliberate: this in-memory fixture adapter has a 64 MiB source bound. RF64, WAVEX,
BWF metadata, streaming large-file decode, compressed WAV, PCM8/PCM32, float64, resampling, channel
remapping, and FLAC/MP3 are not implemented. Files requiring those features fail with a typed
error; this crate makes no compatibility claim for them.
