# Product Gap Ledger

| Gap | Required state | Current state | Evidence label | Owner |
|---|---|---|---|---|
| Portable project, commands, undo/redo | executable and tested | CLI/SQLite/CAS flow passes apply, undo, redo, replay, and reopen | implemented_tested | AG-04 |
| Immutable CAS and media import | WAV/FLAC/MP3, failure cases | CAS and narrow WAV hash/probe/decode pass; FLAC/MP3 remain blocked | implemented_tested (partial) | AG-04/02 |
| Timeline edits and offline render | deterministic multitrack WAV | edit reducer, render kernel, and deterministic WAV adapter pass separately; graph-to-file integration remains | implemented_tested (partial) | AG-02/06 |
| CoreAudio/WASAPI playback | runtime-tested adapters | blueprint only | planned | AG-02/03 |
| Prompt revisions and mock AI | deterministic lineage | immutable prompt/recipe and offline mock pass; transitive lineage remains | implemented_tested (partial) | AG-05 |
| Rights/provenance export gate | negative and obligation tests | fail-closed decisions, freshness, replay denial, and WAV/MIDI publication permits pass; manifest closure remains | implemented_tested (partial) | AG-07 |
| DAWproject/MIDI/stems skeleton | explicit loss report | validated Type-1 MIDI and explicit unsupported reports pass; supported DAWproject/stems remain | implemented_tested (partial) | AG-10 |
| Desktop workflow/accessibility | keyboard-first real commands | blueprint only | planned | AG-06 |
| Signed macOS/Windows packages | clean-machine evidence | blueprint only | planned | AG-03/08 |
| Producer time-saving claim | measured golden-session baseline | not measured | blocked | AG-01 |
