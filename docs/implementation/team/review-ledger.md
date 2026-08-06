# Review Ledger

| Task | Implementer | Reviewer | Status | Vetoes | Evidence |
|---|---|---|---|---|---|
| AUD-000 | AG-00 | AG-08 | approved | none | `reviews/AUD-000-review.md` |
| AUD-010 | AG-01/07 | AG-00 | synthesized | MUSIC/SEC gates carried forward | `01-product-gap-audit.md`, `04-security-rights-audit.md` |
| AUD-020 | AG-02/03 | AG-00 | synthesized | RT/PORT gates carried forward | `02-platform-audit.md`, `03-audio-feasibility.md` |
| AUD-030 | AG-04/08/10 | AG-00 | synthesized | DATA/INTEROP/QA gates carried forward | `05-interoperability-audit.md`, `07-data-quality-audit.md` |
| FND-010 | AG-00 | AG-02/03/04/05/07/08/10 | approved | none; RT/PORT/DATA/QA/MUSIC/AI/SEC/INTEROP cleared | frozen digest `83a526ae...`; 13 Rust tests; C11/C++20 ABI syntax; three final reviews |
| CD-010-02 | AG-02 | AG-01/03/04/08 | pending | audible seam and independent rerun pending | `../12-cd-010-02-execution.md` |
| CD-010-03-WAV-CACHE | AG-02 | AG-01/03/04/07/08 | pending | compressed formats/SRC vetoed by BLK-003 | `../13-cd-010-03-execution.md`; `../media-codec-src-decision-matrix.yaml` |
| CD-010-04-PORTABLE-PLAYBACK | AG-02/03 | AG-01/04/07/08 | pending | native availability vetoed until CoreAudio/WASAPI adapters and BLK-004 physical evidence pass | `../14-cd-010-04-execution.md`; `../audio-device-runtime-matrix.yaml` |
| CD-010-05-PORTABLE-PROJECT-RECOVERY | AG-04 | AG-01/03/07/08/10 | pending | independent package/migration review and CD-030 cross-platform round trip pending | `../15-cd-010-05-execution.md`; `../project-version-recovery-matrix.yaml` |
| CD-010-06-SUPPORTED-R0-INTERCHANGE | AG-10 | AG-01/04/07/08 | pending | independent loss/security review, external DAW fixture round-trip, large RF64, and CD-030 cross-platform evidence pending | `../16-cd-010-06-execution.md`; `../interchange-r0-profile-matrix.yaml` |
