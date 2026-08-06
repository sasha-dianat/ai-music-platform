# Integration Log

| Date | Task | Status | Interfaces | Tests/evidence | Notes |
|---|---|---|---|---|---|
| 2026-08-05 | Repository bootstrap | active | none frozen | repository inspection | Blueprint-only repository; no merges or release claims. |
| 2026-08-05 | FND-010 interface freeze | verified | v1 frozen at `83a526ae...` | 13 Rust tests, Clippy `-D warnings`, C11/C++20 header syntax, independent audio/platform/data/QA/trust/product reviews | Contract-design approval only; runtime and cross-platform evidence remains later-gated. |
| 2026-08-06 | CD-010-02 graph-connected render | implemented_tested_pending_review | project snapshot → checked bridge → native graph → WAV master/stems → manifest | graph smoke, stable WAV hashes, native CTest, full local gate | Current macOS x86_64 host; audible and independent review pending. |
| 2026-08-06 | CD-010-03 WAV waveform cache | implemented_tested_pending_review | decoder/version key → bounded peak pyramid → immutable cache object/index → verified read | integrated graph smoke; malformed, continuity, cancellation, low-disk, corruption, Unicode, and removed-volume tests | MP3/FLAC/metadata/SRC remain blocked by BLK-003. |
| 2026-08-06 | CD-010-04 portable playback lifecycle | implemented_tested_pending_review | warmed graph → render endpoint/control → bounded transport → null device → recovery | Rust lifecycle/native bridge tests; 15-case native CTest; full local gate | CoreAudio/WASAPI adapters and physical runtime evidence remain behind BLK-004. |
| 2026-08-06 | CD-010-05 portable project recovery | implemented_tested_pending_review | SQLite v1 backup/migration → v2 ledger → startup replay/repair; project/history/CAS → collected package v1 → fresh stores | 11 project-store tests; migration/package failure corpus; exact package round trip; project-recovery smoke; full local gate | Only semantic/package v1 is released; independent/cross-platform, process-kill, disk-full, and user-facing restore evidence remain. |
