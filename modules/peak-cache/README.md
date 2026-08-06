# Peak cache

`amp-peak-cache` is the C-008 MediaEngine waveform-cache adapter for the CD-010-03 WAV slice.

It consumes verified, contiguous planar float32 decoder blocks outside the real-time thread and
publishes a versioned min/max/RMS pyramid through a local content-addressed store. Cache keys bind
the immutable source hash, probed audio properties, decoder implementation/policy version, peak
algorithm version, and base window size. The cache is derived and regenerable; its path and bytes
never enter canonical project state.

Publication stages and synchronizes an immutable object before atomically publishing its key index.
Every read verifies the complete object hash. Corrupt index/object files are moved to quarantine and
regenerated; cancellation or I/O failure leaves no successful key index. Decode, allocation, and file
I/O are forbidden from the audio callback.

CD-010-03 currently qualifies the owned WAV adapter only. MP3, FLAC, metadata, and sample-rate
conversion remain blocked by BLK-003 pending exact dependency, license, redistribution, minimum-OS,
architecture, and security approval.
