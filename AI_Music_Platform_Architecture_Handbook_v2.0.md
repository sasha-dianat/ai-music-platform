# AI MUSIC PLATFORM — PRODUCT AND ARCHITECTURE HANDBOOK
Version: 2.0-draft
Form: normative, AI-ingestible, implementation blueprint
Product family: AI Music Workbench → Producer IDE → Live/DJ Platform → Music OS
Primary readers: product council, architects, audio/DSP engineers, AI engineers, UX designers, music producers, DJ specialists, release engineers, coding agents
Normative words: MUST, MUST NOT, SHOULD, SHOULD NOT, MAY
Maturity tags: `[P]` production-ready pattern; `[E]` experimental; `[R]` research; `[F]` future
Priority tags: `M` must; `S` should; `C` could; `W` not-now
Evidence tags: `T` tested; `I` implemented/unverified; `D` designed; `B` blocked

---

## 0. AI INGESTION AND GOVERNANCE CONTRACT

Read order:
`0→1→2→3→4→5→6→7→8→9→10→11→12→13→14→15→16→17→18→19→20→21→22→23→24→25→26`.

Stable identifiers:
- Product decisions: `DEC-*`
- Functional requirements: `FR-*`
- Non-functional requirements: `NFR-*`
- Security/rights: `SEC-*`
- Components: `C-*`
- Domain entities: `D-*`
- Invariants: `INV-*`
- APIs/events: `API-*`, `EV-*`
- Acceptance scenarios: `AS-*`
- Roadmap increments: `R-*`

Authority:
1. `SEC-*`, `NFR-*`, `INV-*`
2. `DEC-*`
3. `FR-*`
4. Data/API/event contracts
5. Roadmap/prioritization
6. Engineering judgment

Conflict rules:
- Rights, privacy, real-time safety, project integrity and supported-platform constraints override convenience.
- Later explicit version supersedes earlier text.
- Missing detail is not permission to invent a destructive or vendor-coupled design.
- Compatibility claims require runtime evidence.
- Artistic quality scores are advisory, never factual truth.

Canonical conventions:
- Time: integer sample positions plus explicit sample rate; UI may show bars/beats/timecode.
- Identity: UUID for logical objects; SHA-256 for immutable bytes.
- Serialization: canonical UTF-8, deterministic ordering, locale-independent numbers, UTC timestamps.
- Mutations: validated commands only.
- Generations: immutable outputs linked to exact recipe, inputs, model/provider, parameters, seed, policy, rights and evaluations.
- Assets: originals immutable; every transform creates a derived asset.
- Paths: platform-specific paths are optional local hints, never canonical identity.

---

## 1. EXECUTIVE PRODUCT THESIS

### 1.1 Vision

Build the first professional, provider-neutral music creation and performance platform that unifies:

```text
recognize/understand
→ import/organize
→ compose/record
→ edit/warp
→ generate/transform
→ mix/master
→ prepare DJ set
→ perform
→ collaborate/version
→ export/distribute
```

The product is not merely an AI song generator and not initially a full replacement for every mature DAW. It is a staged platform whose durable moat is:

1. a semantic, editable music project graph;
2. provider-neutral AI orchestration;
3. reversible prompt/workflow pipelines;
4. production-to-DJ continuity;
5. rights-aware transformation and provenance;
6. cross-platform project portability;
7. an open extension and interoperability layer.

North-star workflow:

`idea or source audio → structured musical context → controllable transformations → professional editable result → verified delivery/performance assets`

### 1.2 Product family and staged market entry

#### Product A — AI Music Workbench
Primary launch product.

Purpose:
- understand, search, separate, transcribe, transform, remix and prepare music;
- interoperate with existing DAWs and DJ ecosystems;
- provide Prompt Lab, Style Explorer, Humming Search, Remix Anything, Emotion Mixer and DJ Copilot preparation;
- avoid requiring users to abandon Ableton, Logic, Cubase, Pro Tools, FL Studio, Bitwig, REAPER, rekordbox, Serato or Traktor.

#### Product B — Producer IDE
Adds:
- full multitrack recording;
- advanced MIDI/composition;
- first-party instruments;
- professional mixer;
- plugin hosting;
- spectral restoration;
- mastering and delivery;
- deep collaboration.

#### Product C — Live/DJ Platform
Adds:
- four-deck performance;
- stems;
- DVS/HID/controller ecosystem;
- generative transitions;
- offline AI assistance;
- video/lighting;
- emergency fallback.

#### Product D — Music OS
Adds:
- marketplace;
- enterprise/studio deployment;
- adaptive/game music;
- immersive/post;
- verified voice ecosystem;
- personalized local models;
- cross-product agent runtime.

### 1.3 Binding platform baseline

PLAT-MAC:
- Minimum runtime: macOS Monterey 12.7.6.
- Deployment target: macOS 12.0.
- Required architectures: `x86_64` and `arm64`.
- Preferred release: signed/notarized universal2 application.
- Required audio backend: CoreAudio.
- Core workflow MUST run on a 2016-class Intel Mac with 16 GB RAM.
- Core editing/playback/export MUST NOT require Apple Silicon, Neural Engine or post-Monterey APIs.

PLAT-WIN:
- Primary runtime: Windows 11 x64.
- Compatibility target: Windows 10 22H2 x64 where maintained and tested.
- Required architecture: x64.
- Required audio backend: WASAPI.
- ASIO MAY be supported only through a legally distributable integration.
- Installation MUST NOT depend on Microsoft Store access.

PLAT-SHARED:
- Projects MUST open on both platforms.
- Core import/edit/play/save/export MUST work offline.
- Platform APIs MUST be isolated behind narrow adapters.
- Missing platform-specific plugins MUST become preserved bypass placeholders.
- Runtime compatibility, not compilation alone, is the release gate.

### 1.4 Explicit non-goals

NG-001 Replace expert artistic judgment.
NG-002 Guarantee copyright clearance or commercial success.
NG-003 Train on user content without explicit opt-in.
NG-004 Run cloud/model/network work on the real-time audio thread.
NG-005 Launch with complete parity against every mature DAW and DJ platform.
NG-006 Auto-publish or distribute transformed copyrighted material without rights checks.
NG-007 Use opaque autonomous live behavior without performer-defined boundaries.
NG-008 Make a single vendor model the product’s architectural center.

---

## 2. PRODUCT REQUIREMENTS DOCUMENT

### 2.1 Primary users

U-01 Electronic producer.
U-02 Recording producer.
U-03 Mixing/mastering engineer.
U-04 DJ and live performer.
U-05 Vocalist/songwriter.
U-06 Composer/orchestrator.
U-07 Film/TV scorer.
U-08 Game/adaptive-music designer.
U-09 Content creator/podcaster.
U-10 Sound designer.
U-11 Researcher/plugin/model developer.
U-12 Label/studio reviewer.
U-13 Educator/student.
U-14 Rights administrator.

### 2.2 Core jobs

J-001 Import MP3/FLAC/WAV and preserve original quality/metadata.
J-002 Identify an exact recording or composition from humming, singing or whistling.
J-003 Search samples, songs, stems, presets and projects by musical meaning.
J-004 Separate stems and convert audio to editable musical structures.
J-005 Generate or replace selected regions while preserving declared musical intent.
J-006 Remix a legally usable song into another production vocabulary.
J-007 Blend songs while preserving emotional and harmonic continuity.
J-008 Record, comp, edit, arrange and mix professional sessions.
J-009 Compose with MIDI, notation, harmony and orchestration tools.
J-010 Prepare and perform DJ sets with explainable assistance.
J-011 Compare models/providers reproducibly.
J-012 Move projects between DAWs and DJ ecosystems.
J-013 Collaborate without duplicating large assets.
J-014 Audit source, consent, transformations and export rights.
J-015 Work offline in recording/performance-critical contexts.
J-016 Reduce repetitive production time without removing creative control.

### 2.3 Product principles

PP-001 Non-destructive first.
PP-002 Structured/editable outputs over flattened audio.
PP-003 Human approval before costly, irreversible or rights-sensitive actions.
PP-004 Every generation is inspectable and reproducible.
PP-005 Local-first project ownership; cloud optional.
PP-006 Real-time plane isolated from AI/control/trust planes.
PP-007 Capability-based providers; vendor names never define domain semantics.
PP-008 Graceful degradation offline and on older hardware.
PP-009 Rights/consent are executable policy.
PP-010 Keyboard-first and accessible.
PP-011 Cross-platform semantic equivalence.
PP-012 Interoperate before attempting ecosystem replacement.
PP-013 Explain AI recommendations and uncertainty.
PP-014 Preserve producer intent explicitly.
PP-015 Optimize total workflow time and cost, not only model latency.

### 2.4 Success metrics

PM-001 First useful imported/analysed project in <5 minutes.
PM-002 First editable AI result in <10 minutes.
PM-003 ≥80% task completion for import→transform→export.
PM-004 ≥70% of supported AI tasks return stems/MIDI/structure rather than stereo-only output.
PM-005 Crash-free sessions ≥99.5%.
PM-006 Audio glitches caused by host <1 per 10 hours at declared supported load.
PM-007 p95 project command acknowledgment <100 ms.
PM-008 AI job success ≥98%, excluding provider outage/user cancellation.
PM-009 Cost estimate error <10% for metered providers.
PM-010 100% generated/exported assets contain lineage and rights state.
PM-011 Cross-platform semantic project hash equality =100% for conformance fixtures.
PM-012 Humming top-10 composition recall target ≥90% on qualified benchmark; top-1 reported separately.
PM-013 DJ recommendation acceptance/shortlist rate improves against deterministic baseline.
PM-014 Producer golden workflows reduce meaningful actions/time by ≥30% before claiming productivity advantage.
PM-015 Exported audio passes declared loudness/true-peak/spec requirements.
PM-016 Clean-machine launch and core workflow pass on Monterey 12.7.6 Intel and Windows 11 x64.

---

## 3. PRODUCT EDITIONS, WORKSPACES AND EXPERIENCE MODES

### 3.1 Editions

Workbench:
- import, analyze, search, separate, transcribe, transform, prompt workflows, DJ prepare, export/interchange.

Producer:
- Workbench + recording, MIDI, mixer, instruments, plugins, restoration, mastering.

Live:
- Producer + decks, DVS/HID/controllers, live stems, transitions, video/lighting, fallback.

Studio/Enterprise:
- team policy, on-prem/hybrid, review, audit, asset governance, compute administration.

### 3.2 Workspaces

W-01 Home/Projects.
W-02 Library and Style Explorer.
W-03 Prompt Lab.
W-04 Audio Editor.
W-05 Arrangement.
W-06 Recording.
W-07 MIDI/Score.
W-08 Sound Design/Rack.
W-09 Mix.
W-10 Master/Delivery.
W-11 Spectral Repair.
W-12 DJ Prepare.
W-13 DJ Perform.
W-14 Video/Post.
W-15 Review/Version History.
W-16 Developer/Workflow Graph.
W-17 Rights/Provenance.
W-18 Settings/Hardware.

### 3.3 Assistant autonomy levels

A0 Observe.
A1 Explain.
A2 Suggest.
A3 Preview.
A4 Apply reversible command group.
A5 Execute bounded workflow after explicit policy.
A6 Live autonomous behavior: research/limited, off by default.

---

## 4. EXHAUSTIVE FUNCTIONAL REQUIREMENTS

### 4.1 Project, media and asset foundation

FR-001 [M/P] Versioned local project format.
FR-002 [M/P] Multiple sequences/arrangements per project.
FR-003 [M/P] Audio, MIDI, instrument, aux, group, VCA, master, video and marker tracks.
FR-004 [M/P] Immutable content-addressed asset store.
FR-005 [M/P] MP3, FLAC, WAV import.
FR-006 [M/P] BWF and RF64 support.
FR-007 [S/P] AIFF, AAC/M4A, OGG and Opus import/export where licensed.
FR-008 [M/P] Metadata/artwork preservation and editing.
FR-009 [M/P] Proxy, peak, spectrogram and analysis caches.
FR-010 [M/P] Missing-media relink by hash, metadata and user selection.
FR-011 [M/P] Autosave, journaling, recovery and project validation.
FR-012 [M/P] Consolidate/collect project for portability.
FR-013 [M/P] Batch import, conform and export.
FR-014 [M/P] Project templates and track presets.
FR-015 [M/P] Searchable markers, regions, cue points and comments.
FR-016 [S/P] Project archive with integrity manifest.
FR-017 [M/P] Deterministic undo/redo through command log.
FR-018 [M/P] Alternative arrangements and mix versions.
FR-019 [S/P] Album/project container spanning multiple songs.
FR-020 [M/P] Sample-rate, bit-depth and channel-layout conversion.

### 4.2 Recording and monitoring

FR-030 [M/P] Multitrack audio recording.
FR-031 [M/P] MIDI recording.
FR-032 [M/P] Punch, loop and cycle recording.
FR-033 [M/P] Pre-roll/post-roll.
FR-034 [M/P] Take lanes/playlists and comping.
FR-035 [S/P] Retrospective MIDI capture.
FR-036 [S/P] Retrospective buffered audio capture within explicit privacy limits.
FR-037 [M/P] Input monitoring modes.
FR-038 [M/P] Low-latency monitoring path.
FR-039 [M/P] Record/input safe.
FR-040 [M/P] Per-track input selection and channel mapping.
FR-041 [S/P] Multiple performer cue mixes.
FR-042 [S/P] Talkback, dim and control-room routing.
FR-043 [S/P] External hardware insert with round-trip calibration.
FR-044 [M/P] Device hot-plug/default-device recovery.
FR-045 [M/P] Aggregate device support on macOS where available; multi-device strategy on Windows documented.
FR-046 [S/P] Session notes, performer/take metadata.
FR-047 [M/P] Latency measurement and compensation.
FR-048 [S/P] Remote recording control/companion app later.

### 4.3 Audio editing, warping and arrangement

FR-060 [M/P] Sample-accurate split, trim, slip, move, copy and mute.
FR-061 [M/P] Fades, crossfades and fade presets.
FR-062 [M/P] Clip gain and envelopes.
FR-063 [M/P] Non-destructive reverse, normalize and polarity.
FR-064 [M/P] Elastic time/warp with transient markers.
FR-065 [M/P] Multiple warp modes: rhythmic, monophonic, polyphonic, complex.
FR-066 [M/P] Pitch shift/formant controls.
FR-067 [M/P] Tempo map and time-signature map.
FR-068 [M/P] Key/chord map.
FR-069 [M/P] Groove extraction/application.
FR-070 [M/P] Quantize, swing and humanize.
FR-071 [M/P] Region-based processing and render-in-place.
FR-072 [M/P] Freeze, flatten and reversible freeze history.
FR-073 [S/P] Audio alignment for doubles/vocals.
FR-074 [S/P] Phase-coherent multitrack editing groups.
FR-075 [M/P] Arrangement sections, duplication and conditional variations.
FR-076 [S/P] Clip launcher/session view.
FR-077 [S/P] Follow actions and scene launching.
FR-078 [M/P] Audition bus and level-matched comparison.
FR-079 [S/P] Conform to picture/timecode.
FR-080 [M/P] Loop and one-shot handling.

### 4.4 MIDI, composition, harmony and notation

FR-100 [M/P] MIDI 1.0 import/export and device I/O.
FR-101 [S/P] MIDI 2.0/UMP architecture and capability negotiation.
FR-102 [S/P] MIDI-CI Profiles/Property Exchange where devices support it.
FR-103 [M/P] Piano roll.
FR-104 [M/P] Drum editor/maps.
FR-105 [M/P] Step input and step sequencer.
FR-106 [M/P] MPE and per-note expression.
FR-107 [M/P] Articulation/expression maps.
FR-108 [M/P] Quantize, groove, humanize, legato, scale constrain.
FR-109 [M/P] Logical MIDI transform and macros.
FR-110 [M/P] Chord track and scale track.
FR-111 [M/P] Chord detection/suggestion/voicing.
FR-112 [S/P] Polyphonic audio-to-MIDI.
FR-113 [M/P] Melody/bass/drum audio-to-MIDI.
FR-114 [S/P] Score editor.
FR-115 [S/P] MusicXML import/export.
FR-116 [S/P] Lyrics, phonemes and syllable alignment.
FR-117 [S/P] Microtonal tuning, MTS-ESP/Scala where applicable.
FR-118 [S/P] SysEx and external instrument definitions.
FR-119 [S/P] CV/gate integration through supported hardware.
FR-120 [S/P] Orchestration templates and instrument ranges.
FR-121 [E] AI orchestration assistant returns editable notation/MIDI.
FR-122 [M/P] MIDI capture remains sample/time aligned with audio.

### 4.5 First-party instruments and sound design

FR-140 [M/P] Sampler with zone/key/velocity mapping.
FR-141 [M/P] Drum rack/machine with choke groups and round robin.
FR-142 [S/P] Multisampler with disk streaming.
FR-143 [S/P] Subtractive/wavetable synthesizer.
FR-144 [S/P] FM/phase-modulation synthesizer.
FR-145 [S/P] Granular instrument.
FR-146 [C/P] Physical-modeling instruments.
FR-147 [M/P] Modulation matrix, envelopes, LFOs, macros.
FR-148 [M/P] Device racks, chains and macro controls.
FR-149 [M/P] Preset format with migration and semantic metadata.
FR-150 [M/P] Semantic preset/sample search.
FR-151 [M/P] Convolution reverb/IR loader.
FR-152 [S/P] Guitar/bass amp and cabinet chain.
FR-153 [S/P] Core orchestral/acoustic sound library.
FR-154 [M/P] Content license manifest.
FR-155 [M/P] Offline core factory library.
FR-156 [S/P] User multisample authoring.
FR-157 [S/P] Modulation visualization.
FR-158 [S/P] AI sound-design assistant proposes editable device chains.
FR-159 [M/P] Third-party sample/preset import with rights metadata.
FR-160 [C/P] Modular synthesis/grid environment.

### 4.6 Mixer, routing and control room

FR-180 [M/P] Channel strips, inserts, sends and pre/post routing.
FR-181 [M/P] Aux, group, folder and master channels.
FR-182 [M/P] VCA faders.
FR-183 [M/P] Sidechain routing.
FR-184 [M/P] Automatic plugin delay compensation.
FR-185 [M/P] Automation read/touch/latch/write.
FR-186 [M/P] Sample-accurate automation playback where supported.
FR-187 [M/P] Automation trim and snapshots.
FR-188 [M/P] Mix snapshots/alternative mixes.
FR-189 [M/P] Channel linking and edit groups.
FR-190 [M/P] Phase/polarity, delay and channel utilities.
FR-191 [M/P] Stereo, mono and multichannel buses.
FR-192 [S/P] Surround/immersive buses and object routing.
FR-193 [M/P] Reference-track lane with loudness matching.
FR-194 [M/P] Spectrum, phase, correlation, loudness and true-peak metering.
FR-195 [S/P] Masking and mix-translation analysis.
FR-196 [S/P] Room/headphone correction integration.
FR-197 [S/P] External hardware recall sheets.
FR-198 [M/P] Mixer history and reversible AI operations.
FR-199 [M/P] CPU/latency visibility per channel/plugin.
FR-200 [S/P] Control-room monitor sets, cue sends, talkback and downmix.
FR-201 [M/P] Bounce stems/groups/master with naming templates.

### 4.7 Built-in effects

FR-220 [M/P] Parametric EQ and filters.
FR-221 [M/P] Compressor, limiter, gate and expander.
FR-222 [M/P] Saturation/distortion.
FR-223 [M/P] Delay, chorus, flanger, phaser and modulation.
FR-224 [M/P] Algorithmic and convolution reverb.
FR-225 [M/P] Transient shaper.
FR-226 [M/P] Multiband dynamics.
FR-227 [M/P] De-esser.
FR-228 [M/P] Stereo/immersive imaging tools.
FR-229 [S/P] Pitch correction and vocal timing.
FR-230 [S/P] Vocoder and harmonizer.
FR-231 [S/P] Beat repeat/stutter/granular effects.
FR-232 [M/P] Utility, gain, channel and metering devices.
FR-233 [M/P] All first-party effects expose automation, preset and latency metadata.
FR-234 [M/P] Oversampling and quality modes are explicit and offline-render aware.

### 4.8 Mastering and delivery

FR-250 [M/P] Dedicated mastering workspace/project.
FR-251 [M/P] Album sequencing and gap/crossfade control.
FR-252 [M/P] Loudness targets by delivery profile.
FR-253 [M/P] True-peak ceiling.
FR-254 [M/P] Reference matching with advisory controls.
FR-255 [M/P] Dither and noise shaping.
FR-256 [M/P] Sample-rate/bit-depth conversion.
FR-257 [M/P] Batch export presets.
FR-258 [M/P] Stems, instrumental, a cappella and alternate-version export.
FR-259 [M/P] BWF metadata, ISRC/UPC fields and credits.
FR-260 [S/P] DDP export.
FR-261 [S/P] ADM BWF/immersive delivery.
FR-262 [M/P] Export validation report.
FR-263 [M/P] Clipping, silence, DC, file-integrity and metadata checks.
FR-264 [S/P] Distribution-service integration through explicit connectors.
FR-265 [M/P] Delivery manifest includes provenance/rights obligations.
FR-266 [M/P] Mastering assistant returns editable chain and rationale.
FR-267 [M/P] Blind, loudness-matched A/B comparison.

### 4.9 Spectral editing and restoration

FR-280 [S/P] Spectrogram editor with time/frequency selection.
FR-281 [S/P] Spectral attenuate/replace/repair.
FR-282 [M/P] De-click/de-crackle.
FR-283 [M/P] De-clip.
FR-284 [M/P] De-hum.
FR-285 [M/P] Broadband/spectral denoise.
FR-286 [S/P] De-reverb.
FR-287 [S/P] Dialogue/vocal isolation.
FR-288 [S/P] Breath, mouth-noise and plosive control.
FR-289 [S/P] Wow/flutter correction.
FR-290 [S/P] Ambience matching.
FR-291 [M/P] Repair history and before/after audition.
FR-292 [M/P] Batch processing.
FR-293 [M/P] Restoration jobs preserve source and exact parameters.
FR-294 [S/P] Third-party ARA restoration integration.
FR-295 [M/P] Repair confidence and artifact warnings.

### 4.10 Video, post-production and immersive audio

FR-310 [S/P] Video reference playback.
FR-311 [S/P] SMPTE timecode, frame-rate and pull-up/down handling.
FR-312 [S/P] Spotting markers and cue sheets.
FR-313 [S/P] OTIO/EDL exchange.
FR-314 [S/P] AAF/OMF interchange where licensed.
FR-315 [S/P] ADR cueing and take management.
FR-316 [S/P] Dialogue/music/effects stem groups.
FR-317 [S/P] Surround and binaural monitoring.
FR-318 [C/P] Dolby Atmos-compatible workflow through licensed integration.
FR-319 [S/P] Video export/reference render.
FR-320 [S/P] Game loop, layer and transition authoring.
FR-321 [S/P] Middleware export adapters for adaptive music.
FR-322 [C/E] AI cue extension and adaptive variations.

### 4.11 Prompt IDE and workflow automation

FR-340 [M/P] Structured prompt editor.
FR-341 [M/P] Typed templates/variables/defaults/enums.
FR-342 [M/P] Immutable revisions and semantic diff.
FR-343 [M/P] Private/team/public prompt libraries.
FR-344 [M/P] Reproducible recipes.
FR-345 [M/P] Batch variants and A/B tests.
FR-346 [M/P] Visual typed DAG.
FR-347 [S/P] Prompt/workflow debugger.
FR-348 [S/E] Prompt optimizer creates child revisions only.
FR-349 [M/P] Test fixtures and expected metrics.
FR-350 [M/P] Project variables: BPM, key, selection, lyrics, target LUFS, voice rights.
FR-351 [M/P] Natural-language requests compile to previewable domain commands.
FR-352 [M/P] Cost, privacy and rights preview before execution.
FR-353 [M/P] Local/cloud/hybrid node selection.
FR-354 [M/P] Cache and resumability.
FR-355 [M/P] Workflow packages with versions and permissions.
FR-356 [M/P] External text is untrusted by default.
FR-357 [S/P] Workflow scheduling/batch queues.
FR-358 [S/P] User macros and command palette integration.
FR-359 [M/P] Every applied workflow maps to one reversible command group.

### 4.12 AI production capabilities

FR-380 [M/P] Music/stem generation adapter.
FR-381 [M/P] Source separation.
FR-382 [M/P] Beat/downbeat/tempo detection.
FR-383 [M/P] Key/chord/melody detection.
FR-384 [M/P] Speech/lyrics/music transcription.
FR-385 [M/P] Restoration adapter.
FR-386 [M/P] Mix analysis.
FR-387 [M/P] Mastering adapter.
FR-388 [S/P] Arrangement continuation/variation.
FR-389 [S/P] Reharmonization.
FR-390 [S/P] Sound-effect generation.
FR-391 [S/P] Stem-consistent region regeneration.
FR-392 [S/P] Vocal synthesis/transformation with verified rights.
FR-393 [S/P] Trait-based style transfer.
FR-394 [M/P] Preservation locks: melody, lyrics, voice, groove, structure, ambience, timing.
FR-395 [M/P] Multi-provider comparison.
FR-396 [S/P] Cross-model consensus/evaluator.
FR-397 [S/P] Bounded mix agent.
FR-398 [E] End-to-end producer agent, sandbox only.
FR-399 [M/P] AI operations produce editable outputs where capability allows.
FR-400 [M/P] User can pin model/provider or choose auto-routing.

### 4.13 Recognition, humming search and semantic retrieval

FR-420 [M/P] Exact-recording fingerprint recognition.
FR-421 [M/P] Humming/singing/whistling composition recognition.
FR-422 [M/P] Pitch contour extraction.
FR-423 [M/P] Tempo and transposition normalization.
FR-424 [M/P] Melody embedding and approximate-nearest-neighbor retrieval.
FR-425 [M/P] Sequence alignment/reranking.
FR-426 [M/P] Result confidence and alternative candidates.
FR-427 [M/P] Distinguish composition match from recording match.
FR-428 [M/P] Section-level match: intro/verse/chorus/bridge or time range.
FR-429 [M/P] User-library/private-catalog search.
FR-430 [S/P] Licensed external catalog connectors.
FR-431 [M/P] Catalog ingestion cannot silently publish user content.
FR-432 [M/P] False-positive threshold and “no reliable match” state.
FR-433 [M/P] Semantic search across assets, presets, prompts and projects.
FR-434 [M/P] Multi-view embeddings: timbre, rhythm, harmony, melody, emotion, era, production.
FR-435 [M/P] Similarity explanation.
FR-436 [S/P] Cover/version relationship graph.
FR-437 [S/P] Duplicate/near-duplicate detection with uncertainty.
FR-438 [M/P] Privacy controls for uploaded/hummed queries.

### 4.14 Musical Style Explorer

FR-450 [M/P] Interactive 2D/3D map.
FR-451 [M/P] Canonical similarity remains high-dimensional; visualization is projection only.
FR-452 [M/P] User-selectable embedding lens.
FR-453 [M/P] Zoom from catalog→cluster→track→section→stem.
FR-454 [M/P] Pin/reference/compare tracks.
FR-455 [M/P] Draw/select region to build playlist or prompt reference set.
FR-456 [M/P] Explain cluster attributes without presenting them as objective genre truth.
FR-457 [S/P] Time evolution/era animation.
FR-458 [S/P] Team/private maps.
FR-459 [S/P] Map presets for DJ energy, timbre or harmony exploration.
FR-460 [M/P] Projection versions are stored for reproducibility.

### 4.15 Remix Anything

FR-480 [M/P] Import legally usable source.
FR-481 [M/P] Analyze structure, tempo, harmony and stems.
FR-482 [M/P] Select target traits or licensed style pack.
FR-483 [M/P] Declare preservation locks.
FR-484 [M/P] Generate/transform stems separately where possible.
FR-485 [M/P] Align phase, tempo, key and structure.
FR-486 [M/P] Keep source/derived contribution lineage.
FR-487 [M/P] Preview multiple variants.
FR-488 [M/P] Export rights gate.
FR-489 [M/P] Private experiment and commercial release are distinct policy modes.
FR-490 [M/P] No direct living-artist impersonation mode by default.
FR-491 [S/P] Transformation-distance report.
FR-492 [S/P] Hybrid manual/AI remix editor.
FR-493 [M/P] Revert each transformed component independently.
FR-494 [S/P] Convert arrangement to editable MIDI/score where feasible.

### 4.16 Emotion Mixer

FR-510 [M/P] Estimate time-varying emotion vector.
FR-511 [M/P] Dimensions include valence, arousal, tension, intimacy, brightness, density and power.
FR-512 [M/P] User can edit emotion curves.
FR-513 [M/P] Find candidate transition windows.
FR-514 [M/P] Phrase, tempo, key and energy alignment.
FR-515 [M/P] Stem-aware blending.
FR-516 [S/P] Generate bridge/fill/ambience material.
FR-517 [M/P] Continuity metrics and warnings.
FR-518 [M/P] Transition remains editable as clips, automation and effects.
FR-519 [M/P] Level-matched audition.
FR-520 [S/P] Long-form emotional arc planner.
FR-521 [M/P] User can prioritize emotional continuity versus surprise.
FR-522 [M/P] Do not label emotion inference as ground truth.

### 4.17 DJ preparation and Copilot

FR-540 [M/P] Library ingest and analysis.
FR-541 [M/P] BPM, beat-grid, key, phrase, energy, loudness, cue and stem metadata.
FR-542 [M/P] Set timeline and playlist planning.
FR-543 [M/P] Explainable next-track ranking.
FR-544 [M/P] Constraints: BPM/key/phrase/energy/history/venue/availability.
FR-545 [M/P] Suggested cue-in/out and transition type.
FR-546 [M/P] Transition-risk estimate.
FR-547 [M/P] Preview transition before load.
FR-548 [M/P] Long-range set narrative.
FR-549 [M/P] Explicit DJ feedback.
FR-550 [M/P] Start with rules + learned ranker.
FR-551 [S/E] Offline contextual bandit.
FR-552 [E] Constrained online learning, opt-in only.
FR-553 [M/P] No auto-load/play without autonomy policy.
FR-554 [M/P] Local-library fallback.
FR-555 [M/P] Export cue/grid/playlist metadata through ecosystem adapters.
FR-556 [S/P] Post-set analysis.
FR-557 [M/P] Recommendation reasons and alternatives.
FR-558 [M/P] Avoid optimizing only immediate crowd response.
FR-559 [S/P] Collaborative set planning.
FR-560 [M/P] Prepared fallback tracks and transitions.

### 4.18 DJ live performance and hardware

FR-580 [S/P] Two/four-deck engine.
FR-581 [S/P] Pre-cue/headphone monitoring.
FR-582 [S/P] Live stem controls.
FR-583 [S/P] Loops, hot cues, beat jump and performance pads.
FR-584 [S/P] Slip mode and quantized triggering.
FR-585 [S/P] External mixer mode and multiple outputs.
FR-586 [S/P] MIDI/HID mapping editor.
FR-587 [S/P] Certified controller profiles.
FR-588 [S/P] Jog-wheel/platter latency calibration.
FR-589 [S/P] DVS/timecode vinyl where licensed.
FR-590 [S/P] CDJ/media-player integration strategy.
FR-591 [S/P] Hardware-screen feedback.
FR-592 [S/P] Remix/sample decks.
FR-593 [S/P] Set recording/history.
FR-594 [S/P] Video mixing.
FR-595 [S/P] Lighting/DMX synchronization.
FR-596 [M/P] Emergency bypass and fallback audio.
FR-597 [M/P] No unbounded cloud dependency in performance mode.
FR-598 [M/P] Freeze configuration before performance.
FR-599 [M/P] Watchdog and recoverable deck failure.
FR-600 [S/P] Streaming-service connectors subject to licensing/region.

### 4.19 Collaboration and version control

FR-620 [M/P] Commit graph.
FR-621 [M/P] Branch, tag, compare and revert.
FR-622 [M/P] Content-addressed large-media sync.
FR-623 [M/P] Structured three-way merge for prompts, MIDI, automation and arrangement metadata.
FR-624 [M/P] Binary audio conflict: choose A/B/keep both/manual composite.
FR-625 [M/P] Comments anchored to object/time/revision.
FR-626 [M/P] Reviews and approvals.
FR-627 [M/P] Protected release branches.
FR-628 [M/P] Presence and soft locks.
FR-629 [S/P] Real-time metadata/MIDI co-edit.
FR-630 [E] Audio CRDT/co-edit research.
FR-631 [M/P] Offline commits and later sync.
FR-632 [M/P] Roles: owner, editor, performer, reviewer, viewer, compute-admin, rights-admin.
FR-633 [M/P] Asset permissions and share links.
FR-634 [M/P] Audit of who applied AI transformations.
FR-635 [S/P] Session handoff packages.

### 4.20 Interoperability and ecosystem bridges

FR-660 [M/P] DAWproject import/export.
FR-661 [M/P] Standard MIDI file import/export.
FR-662 [S/P] MusicXML import/export.
FR-663 [S/P] AAF/OMF import/export where licensed.
FR-664 [M/P] BWF/RF64.
FR-665 [S/P] ADM BWF.
FR-666 [M/P] Consolidated stems/tracks export.
FR-667 [S/P] OTIO/EDL.
FR-668 [M/P] Ableton Link.
FR-669 [M/P] OSC control.
FR-670 [M/P] MIDI Clock and MTC.
FR-671 [S/P] LTC.
FR-672 [S/P] ARA host integration.
FR-673 [M/P] VST3 host.
FR-674 [M/P] Audio Unit host on macOS.
FR-675 [S/P] CLAP host.
FR-676 [C/P] AAX bridge only under license.
FR-677 [M/P] DJ library/cue adapter SDK.
FR-678 [S/P] rekordbox-compatible exchange where legally/documentedly possible.
FR-679 [S/P] Serato/Traktor/Engine adapters subject to supported formats/terms.
FR-680 [M/P] Preserve unknown plugin/device state.
FR-681 [M/P] Interchange validation report.
FR-682 [M/P] No silent loss of automation/routing; unsupported data becomes explicit warning.
FR-683 [S/P] Control-surface protocols: Mackie Control/HUI where appropriate.
FR-684 [S/P] Open Sound Control remote surfaces.
FR-685 [M/P] Import/export adapters are versioned plugins.

### 4.21 Content, browser and marketplace

FR-700 [M/P] Unified browser for files, samples, presets, plugins, prompts, workflows and projects.
FR-701 [M/P] Tagging, favorites, ratings and collections.
FR-702 [M/P] Semantic and textual search.
FR-703 [M/P] Audition synchronized to project tempo/key.
FR-704 [M/P] Duplicate detection.
FR-705 [M/P] Content license metadata.
FR-706 [S/P] Cloud team library.
FR-707 [S/P] Marketplace for plugins, workflows, prompts, style packs, models and content.
FR-708 [M/P] Signed packages and permission manifest.
FR-709 [M/P] Compatibility and minimum-OS metadata.
FR-710 [M/P] Revocation and quarantine.
FR-711 [M/P] Publisher identity and reviews.
FR-712 [M/P] No marketplace package gets implicit project/network access.
FR-713 [S/P] Creator revenue share.
FR-714 [S/P] Dependency resolution and lockfile.
FR-715 [M/P] Offline package export/import.

### 4.22 Extensibility and developer platform

FR-740 [M/P] Provider Adapter SDK.
FR-741 [M/P] Workflow Node SDK.
FR-742 [M/P] Evaluator SDK.
FR-743 [M/P] Import/export adapter SDK.
FR-744 [M/P] Controller/device mapping SDK.
FR-745 [M/P] DSP/instrument extension support.
FR-746 [M/P] MCP gateway with constrained project resources/tools.
FR-747 [M/P] TypeScript/JavaScript sandbox.
FR-748 [S/P] Python out-of-process research runtime.
FR-749 [M/P] Versioned extension ABI/API.
FR-750 [M/P] Capability negotiation.
FR-751 [M/P] Permission declarations.
FR-752 [M/P] Test harness and conformance suite.
FR-753 [M/P] Documentation generator from schemas.
FR-754 [S/P] Headless CLI and automation server.
FR-755 [S/P] REST/gRPC SDKs.
FR-756 [S/P] Workflow webhooks/connectors subject to security policy.
FR-757 [M/P] Developer mode cannot silently weaken release security.

### 4.23 Accessibility, localization and education

FR-780 [M/P] WCAG 2.2 AA target.
FR-781 [M/P] Full keyboard navigation.
FR-782 [M/P] Screen-reader names and structure.
FR-783 [M/P] Scalable UI and high contrast.
FR-784 [M/P] Non-color state indicators.
FR-785 [M/P] Reduced-motion mode.
FR-786 [M/P] Caption/transcript support.
FR-787 [M/P] Locale-independent project data.
FR-788 [S/P] Localized UI and documentation.
FR-789 [S/P] Tutorial projects and guided workflows.
FR-790 [S/P] Explain-why mode for AI and mixing recommendations.
FR-791 [S/P] Accessible controller mapping.
FR-792 [M/P] Retina and Windows high-DPI behavior.
FR-793 [M/P] Fonts are bundled/licensed or use robust fallbacks.

---

## 5. NON-FUNCTIONAL REQUIREMENTS

NFR-001 Audio callback allocates no heap.
NFR-002 Audio callback locks no mutex and performs no blocking wait.
NFR-003 Audio callback performs no disk/network/model/UI/logging work.
NFR-004 Supported buffer range: 32–2048 samples where backend/device permits.
NFR-005 Internal engine float32; optional float64 mix/render path.
NFR-006 Host overhead target p95 <0.5 ms at 48 kHz/128 samples on reference modern machine, excluding plugins.
NFR-007 Older Intel Monterey reference profile uses 48 kHz/256 samples as baseline.
NFR-008 UI remains interactive during analysis/render/model jobs.
NFR-009 p95 command acknowledgment <100 ms.
NFR-010 Project opens without optional plugins/providers.
NFR-011 Jobs are idempotent by key.
NFR-012 Local project format documented and forward-migratable.
NFR-013 Raw audio/prompts excluded from telemetry by default.
NFR-014 Accessibility target WCAG 2.2 AA.
NFR-015 Model nondeterminism explicitly recorded.
NFR-016 Graceful cancellation/resume.
NFR-017 Trace ID spans desktop, services and provider.
NFR-018 Reader supports last three major project versions.
NFR-019 macOS deployment target remains 12.0.
NFR-020 Newer macOS APIs require availability checks and fallback.
NFR-021 Windows installer works on clean supported x64 machine.
NFR-022 Semantic project hashes match across OSes.
NFR-023 Offline renders remain within declared cross-platform numerical tolerance.
NFR-024 No OS/UI-native types in persisted domain entities.
NFR-025 Platform failures cannot corrupt command log/project.
NFR-026 Dependency minimum-OS/architecture/license known and audited.
NFR-027 Core DAW does not require AI accelerator.
NFR-028 Startup validates writable storage and runtime capabilities.
NFR-029 Asset durability and integrity verified by hashes.
NFR-030 Large uploads/downloads resumable.
NFR-031 Cloud control-plane SLO target 99.9%.
NFR-032 Managed asset durability target 11 nines.
NFR-033 Plugin/process crash isolation where format/latency permits.
NFR-034 Cold startup target <8 s on reference modern machine; Monterey baseline reported separately.
NFR-035 Memory growth during 8-hour session bounded and tested.
NFR-036 Performance mode forbids background updates, scans and unbounded analysis.
NFR-037 Release claims separate verified/compiled/planned.
NFR-038 Canonical serializer is deterministic.
NFR-039 Database migrations are transactional/recoverable.
NFR-040 Content-search latency p95 <300 ms for local indexed library target.
NFR-041 DJ deck audio path has deterministic fallback if assistance fails.
NFR-042 Every destructive-looking action has preview, undo or explicit irreversible confirmation.

---

## 6. ARCHITECTURAL DECISIONS

DEC-001 Product family shares one domain/project graph; editions expose capability sets.
DEC-002 Launch as interoperable Workbench before full DAW/live replacement.
DEC-003 Modular monolith desktop plus service-oriented cloud.
DEC-004 C++20 shared real-time audio/plugin core.
DEC-005 Rust preferred for new non-RT native infrastructure.
DEC-006 TypeScript UI/control permitted behind measured shell.
DEC-007 Event-sourced command log plus materialized project graph.
DEC-008 Content-addressed immutable asset store.
DEC-009 Typed DAG for workflows.
DEC-010 Capability-based model routing.
DEC-011 Separate planes: RT, control, AI, trust, platform.
DEC-012 Sandboxing by default.
DEC-013 MCP is integration edge, not internal bus.
DEC-014 OTIO is editorial interchange, not canonical music state.
DEC-015 DAWproject is primary open DAW interchange target.
DEC-016 Platform-neutral hexagonal architecture.
DEC-017 CoreAudio and WASAPI are thin backends around shared graph.
DEC-018 UI framework selected through Monterey/Windows/accessibility/performance gate.
DEC-019 universal2 macOS preferred.
DEC-020 Windows installer bundles legal prerequisites.
DEC-021 Portable project uses hashes/logical refs; external paths are optional hints.
DEC-022 Compatibility matrix is executable release policy.
DEC-023 Semantic music representation is multi-view, not one opaque “vibe score.”
DEC-024 Artistic/emotion/style predictions expose uncertainty.
DEC-025 Online RL is not initial DJ recommendation strategy.
DEC-026 Rights policy evaluated before upload, model execution and export.
DEC-027 First-party instruments are platform services of Producer edition, not blockers for Workbench launch.
DEC-028 Live performance mode uses frozen, local, prevalidated configuration.
DEC-029 Unsupported interchange data is preserved/warned, never silently discarded.
DEC-030 Instruments/effects expose normalized parameter metadata for automation and AI.
DEC-031 Large binary media never uses naive Git storage.
DEC-032 Plugin state is preserved even when plugin unavailable.
DEC-033 Project semantic operations are invariant across UI/workspace.
DEC-034 AI assistant applies atomic reversible command groups.
DEC-035 Product metrics prioritize user time saved and editability over generation count.

---

## 7. SYSTEM ARCHITECTURE

### 7.1 Planes

RT plane:
- audio graph;
- MIDI/event scheduling;
- plugin DSP;
- recording;
- playback;
- deck engine.

Control plane:
- project commands;
- UI/application services;
- undo/versioning;
- collaboration;
- library/index.

AI plane:
- workflow planner;
- router;
- providers;
- local inference;
- evaluation;
- embeddings/retrieval.

Trust plane:
- identity;
- rights/consent;
- provenance;
- secrets;
- audit;
- plugin policy.

Platform plane:
- CoreAudio/WASAPI;
- files/atomic writes;
- credentials;
- processes/sandbox;
- dynamic libraries;
- installers/updaters.

### 7.2 Component map

C-001 DesktopShell.
C-002 CommandPalette.
C-003 WorkspaceManager.
C-004 ProjectCore.
C-005 CommandLog.
C-006 ProjectStore.
C-007 AssetStoreLocal.
C-008 MediaEngine.
C-009 AudioGraphCompiler.
C-010 AudioEngineRT.
C-011 RecordingEngine.
C-012 OfflineRenderer.
C-013 PluginHost.
C-014 InstrumentRack.
C-015 DevicePresetSystem.
C-016 TimelineEditor.
C-017 MidiScoreEngine.
C-018 MixerControlRoom.
C-019 SpectralEditor.
C-020 MasteringDelivery.
C-021 VideoPostEngine.
C-022 PromptIDE.
C-023 WorkflowEngineLocal.
C-024 AIClient.
C-025 LocalModelRuntime.
C-026 RecognitionServiceLocal.
C-027 EmbeddingIndexLocal.
C-028 StyleExplorer.
C-029 RemixEngine.
C-030 EmotionMixer.
C-031 DJPrepareEngine.
C-032 DJDeckEngine.
C-033 ControllerMapping.
C-034 InterchangeService.
C-035 CollaborationClient.
C-036 SyncClient.
C-037 RightsPolicyClient.
C-038 ProvenanceClient.
C-039 PlatformAbstraction.
C-040 MacPlatformAdapter.
C-041 WindowsPlatformAdapter.
C-042 CompatibilityService.
C-043 InstallerUpdater.
C-044 APIGateway.
C-045 Orchestrator.
C-046 ProviderRegistry.
C-047 ProviderWorkers.
C-048 EvaluationService.
C-049 RecognitionCatalogService.
C-050 EmbeddingSearchService.
C-051 CollaborationService.
C-052 AssetService.
C-053 RightsService.
C-054 ProvenanceService.
C-055 MarketplaceService.
C-056 AuditService.
C-057 MCPGateway.
C-058 CostService.
C-059 NotificationService.
C-060 DistributionConnectorService.
C-061 CrossPlatformConformance.

### 7.3 Text diagram

```text
[Desktop UI C001-003]
       |
       v
[Project/Application C004-007]---[Library/Search C026-028]
       |                                   |
       v                                   v
[Timeline/MIDI/Mixer C016-018]      [Prompt/Workflow C022-023]
       |                                   |
       +------->[Audio/Media C008-012]<-----+
                      |
                [Plugin/Instrument C013-015]
                      |
        [Platform C039]--Mac C040 / Win C041

[AI Client C024]====TLS====[Gateway C044]-->[Orchestrator C045]
                                  |-->Registry/Workers C046-047
                                  |-->Evaluation C048
                                  |-->Recognition/Search C049-050
                                  |-->Rights/Provenance C053-054
                                  |-->Cost/Audit C058/C056

[Collaboration C035/C051] <--> Project commits/assets
[Interchange C034] <--> DAWs, MIDI, DJ libraries, video/post
[DJ Prepare C031] --> [DJ Deck C032] --> hardware/controllers C033
```

### 7.4 Dependency direction

```text
UI / adapters
      ↓
application services
      ↓
domain / commands / policies
      ↓
ports
      ↑
infrastructure implementations
```

RT engine receives immutable compiled graph snapshots; it never calls project database, UI, cloud or policy services.

---

## 8. DOMAIN AND PROJECT MODEL

### 8.1 Canonical graph

```text
Project
├── Sequences/Arrangements
│   ├── Tracks
│   │   ├── Clips
│   │   ├── DeviceChain
│   │   ├── Automation
│   │   └── Routing
│   ├── Tempo/TimeSignature/Key/Chord maps
│   ├── Markers/Cues/Lyrics
│   └── Video/Timecode references
├── Prompt families/recipes/workflows
├── Generations/evaluations
├── DJ sets/transitions
├── Rights/provenance
└── Commit graph
```

### 8.2 Core entities

D-001 User.
D-002 Tenant.
D-003 Project.
D-004 Sequence.
D-005 Track.
D-006 Clip.
D-007 Asset.
D-008 AssetRef.
D-009 Device.
D-010 DeviceChain.
D-011 Parameter.
D-012 AutomationLane.
D-013 TempoMap.
D-014 KeyMap.
D-015 ChordMap.
D-016 Marker.
D-017 Command.
D-018 Commit.
D-019 PromptFamily.
D-020 PromptRevision.
D-021 Recipe.
D-022 Workflow.
D-023 Job.
D-024 Generation.
D-025 Evaluation.
D-026 ProviderDescriptor.
D-027 RightsRecord.
D-028 ProvenanceNode.
D-029 Comment.
D-030 Review.
D-031 PluginPackage.
D-032 InstrumentPreset.
D-033 SampleMetadata.
D-034 AudioFingerprint.
D-035 MelodySegment.
D-036 Composition.
D-037 Recording.
D-038 Embedding.
D-039 Projection.
D-040 EmotionCurve.
D-041 TransformationLock.
D-042 RemixPlan.
D-043 DJSet.
D-044 DJRecommendation.
D-045 TransitionRecipe.
D-046 ControllerProfile.
D-047 InterchangeReport.
D-048 ExportManifest.
D-049 DependencyCompatibility.
D-050 RuntimeCapability.
D-051 ReleaseEvidence.
D-052 DistributionRelease.
D-053 Credit.
D-054 LicenseObligation.

### 8.3 Invariants

INV-001 Asset hash immutable.
INV-002 Originals never overwritten.
INV-003 Every derived asset references parents/action.
INV-004 Project mutation only by validated command.
INV-005 Command log append-only.
INV-006 Commit tree hash covers semantic state and asset refs.
INV-007 Generation references exact recipe and inputs.
INV-008 Export blocked when mandatory rights absent/expired.
INV-009 Canonical project state requires no platform path.
INV-010 Equal normalized commands produce equal semantic tree hash.
INV-011 Missing plugin cannot destroy state.
INV-012 AI operation is one reversible command group.
INV-013 DJ live assistance cannot alter deck state beyond autonomy policy.
INV-014 Interchange loss is explicit.
INV-015 Humming query remains private unless user explicitly contributes it.
INV-016 Catalog and user-library identities are separated.
INV-017 Emotion/style labels include model/version/confidence.
INV-018 External provider retention/training policy recorded.
INV-019 Release compatibility claims require evidence.
INV-020 Deletion honors retention/legal hold and cryptographic erasure policy.

---

## 9. AUDIO ENGINE AND MEDIA ARCHITECTURE

### 9.1 Graph

Nodes:
- source/clip;
- sampler/instrument;
- plugin/effect;
- bus/send;
- mixer;
- meter/tap;
- recorder;
- deck;
- output.

Graph compilation:
1. validate routing/cycles;
2. resolve channels;
3. compute latency/PDC;
4. allocate fixed buffers outside callback;
5. compile immutable schedule;
6. atomically swap at safe boundary.

### 9.2 Real-time rules

Forbidden:
- allocation;
- mutex;
- blocking wait;
- file/network;
- dynamic plugin scan;
- model inference;
- unbounded loop;
- normal logger.

Allowed:
- bounded lock-free queues;
- fixed pools;
- preallocated buffers;
- atomic snapshot pointers;
- RT-safe counters.

### 9.3 Media pipeline

Import:
`stream hash → validate → CAS original → metadata → decode/proxy → peaks/spectrogram → analysis → asset ref`

Render:
`project snapshot → graph compile → offline process → validate → CAS output → provenance/export manifest`

### 9.4 Backends

macOS:
- CoreAudio;
- device callback;
- aggregate-device awareness;
- sample-rate/buffer negotiation;
- device change listener.

Windows:
- WASAPI shared/exclusive;
- endpoint change;
- event-driven buffering;
- optional ASIO adapter.

### 9.5 Performance classes

Class L: older Intel Monterey, core editing + lightweight analysis.
Class M: modern CPU, local embeddings/separation preview.
Class H: dedicated GPU, advanced local generation/separation.
Cloud: optional heavy jobs.

Features query capability class; projects remain portable independent of class.

---

## 10. AI ORCHESTRATION

### 10.1 Capabilities

`GEN_MUSIC, GEN_STEM, GEN_SFX, GEN_VOICE, TRANSFORM_VOICE, SEP_STEMS, TRANSCRIBE_SPEECH, TRANSCRIBE_MUSIC, DETECT_BEAT, DETECT_KEY, DETECT_CHORD, DETECT_MELODY, RESTORE, MIX_ANALYZE, MIX_APPLY, MASTER, EMBED_AUDIO, CAPTION_AUDIO, LYRICS, ARRANGE, ORCHESTRATE, FINGERPRINT, HUM_RECOGNIZE, STYLE_TRANSFER, EMOTION_BLEND, DJ_RANK, TRANSITION_GENERATE`

### 10.2 Provider descriptor

```yaml
id:
version:
regions: []
capabilities:
  - id:
    input_schema:
    output_schema:
    modes: [sync, async, stream]
    limits:
    determinism:
    editability:
    data_policy:
    rights_policy:
    pricing:
    latency_model:
    local_requirements:
```

### 10.3 Routing

Hard filters:
1. capability/schema;
2. rights/consent;
3. region/residency;
4. privacy/offline;
5. input limits;
6. deadline;
7. budget;
8. local hardware compatibility;
9. editability requirement.

Score:
`quality + editability + latency + cost + reliability + privacy + user preference + energy usage`

Profiles:
- draft;
- balanced;
- studio;
- private;
- live;
- low-cost.

Router returns ranked candidates, explanation and uncertainty.

### 10.4 Job state

`CREATED→VALIDATED→POLICY_OK→PLANNED→QUEUED→RUNNING→NORMALIZING→EVALUATING→SUCCEEDED`

Terminal:
`FAILED|CANCELLED|REJECTED|EXPIRED`

Requirements:
- idempotency;
- resumability;
- partial outputs;
- cost ledger;
- trace;
- exact provider payload hash;
- fallback constrained by rights/privacy/editability.

### 10.5 Context minimization

Never send the entire project by default.

Context package:
- selected region/stems;
- neighboring bars if needed;
- tempo/key/chords;
- prompt/negative constraints;
- preservation locks;
- technical target;
- rights token;
- retention classification.

### 10.6 AI council behavior

For high-value operations, optional specialist evaluators:
- musical coherence;
- audio fidelity;
- mix;
- rights;
- editability;
- cost/latency.

Consensus does not override user intent. Divergence is shown.

---

## 11. RECOGNITION, EMBEDDINGS AND MUSICAL SEMANTICS

### 11.1 Exact recognition

Use acoustic fingerprint:
- robust landmarks;
- compact index;
- offset consistency;
- recording-level result.

### 11.2 Humming recognition

Pipeline:
1. voice activity/noise cleanup;
2. pitch estimation;
3. note/contour extraction;
4. rhythm/tempo normalization;
5. transposition normalization;
6. melody embedding retrieval;
7. sequence alignment reranking;
8. composition/section candidate output.

Do not present a composition match as proof of exact recording.

### 11.3 Catalog tiers

Tier P: user private library.
Tier T: team/studio catalog.
Tier L: licensed external catalog.
Tier O: public-domain/open licensed catalog.

No query or uploaded content enters shared index without explicit policy.

### 11.4 Semantic representation

Multi-view embeddings:
- timbre;
- rhythm;
- harmony;
- melody;
- structure;
- emotion;
- production;
- era/context.

“Vibe DNA” is a user-facing composite view, not a single universal vector.

### 11.5 Emotion representation

EmotionCurve:
`time → {valence, arousal, tension, intimacy, brightness, density, power, confidence}`

Users may override/edit inferred curve.

---

## 12. PROMPT, RECIPE AND WORKFLOW ARCHITECTURE

### 12.1 Recipe

```yaml
id:
revision:
task:
prompt:
  positive:
  negative:
  structured:
variables:
inputs:
model:
  selector:
  provider_id:
  model_id:
  parameters:
  seed:
constraints:
  bpm:
  key:
  duration_samples:
  sample_rate:
  channels:
  preserve:
  target_traits:
policy_ref:
evaluation_profile:
created_by:
```

### 12.2 Compilation

`template → variable resolution → validation → policy sanitization → context minimization → provider translation → exact request`

Store:
- canonical prompt;
- provider payload with secrets redacted;
- environment/model version;
- result linkage.

### 12.3 Workflow nodes

```yaml
type:
version:
inputs:
outputs:
execution: local|cloud|either
realtime_safe: false
deterministic:
permissions:
cache:
cost_estimator:
evaluator_hooks:
platform_requirements:
```

### 12.4 Debugging

Expose:
- node inputs/outputs;
- cache hit/miss;
- cost/latency;
- model/provider;
- prompt expansion;
- failed constraint;
- rights decision;
- evaluation vector.

---

## 13. PLUGIN, DEVICE AND INSTRUMENT ARCHITECTURE

### 13.1 Plugin formats

VST3: macOS/Windows.
Audio Unit: macOS.
CLAP: qualified macOS/Windows.
AAX: licensed bridge only.

### 13.2 Trust tiers

T0 built-in.
T1 verified signed marketplace.
T2 sandboxed process/WASM.
T3 developer-local unsigned.

### 13.3 Permissions

`asset.read, asset.write:derived, project.read, project.command, audio.realtime, midi.realtime, network:domains, model.invoke, credentials:named, ui.panel, filesystem:scoped, microphone, camera, sensor`

### 13.4 Validation

Scanner records:
- format;
- architecture;
- signature;
- minimum OS;
- latency;
- parameter metadata;
- crash history;
- validation result.

### 13.5 First-party device framework

Every device:
- stable type/version;
- normalized parameters;
- modulation/automation metadata;
- preset migration;
- latency/tail;
- oversampling/quality modes;
- deterministic state serialization;
- UI separated from DSP state.

### 13.6 Controller abstraction

Input events normalized from:
- MIDI;
- HID;
- keyboard;
- OSC;
- supported proprietary protocols.

Mapping:
- layers;
- modifiers;
- feedback;
- motorized controls;
- displays;
- context-sensitive pages.

---

## 14. DJ ARCHITECTURE

### 14.1 Preparation graph

```text
Library item
→ analysis version
→ beat grid/key/phrases/stems
→ cues/loops
→ set candidates
→ transition recipes
→ exported ecosystem metadata
```

### 14.2 Copilot model progression

V1 deterministic rules and learned ranker.
V2 supervised preference model.
V3 offline contextual bandit.
V4 constrained online learning, opt-in/research.

Reward cannot be only crowd response. Include:
- DJ acceptance;
- transition safety;
- narrative consistency;
- diversity;
- repetition avoidance;
- explicit artistic goals.

### 14.3 Live safety

Before performance:
- freeze versions;
- cache tracks/stems;
- validate controllers;
- precompute analysis;
- generate fallback;
- disable updates/scans;
- verify audio routes.

During performance:
- cloud optional;
- assistant can degrade to observe-only;
- deck engine never depends on orchestration service;
- emergency bypass available.

---

## 15. INTEROPERABILITY ARCHITECTURE

### 15.1 Canonical versus interchange

Canonical project contains full internal semantics.
Adapters map supported subset to external formats.
Every import/export produces InterchangeReport:
- represented exactly;
- approximated;
- flattened;
- omitted with reason;
- preserved as opaque metadata.

### 15.2 DAWproject

Primary open structured interchange target:
- tracks;
- clips;
- notes;
- automation;
- channels;
- plugin references/state when supported.

### 15.3 ARA

ARA host integration exposes:
- audio source access;
- tempo/time context;
- region selection;
- non-destructive extension state.

### 15.4 Link/OSC/MIDI sync

Ableton Link:
- tempo/beat/phase.

MIDI:
- clock;
- MTC;
- song position where applicable.

OSC:
- remote control;
- automation surfaces;
- headless workflow.

### 15.5 DJ ecosystem adapters

Adapter SDK maps:
- library IDs;
- cue points;
- loops;
- beat grids;
- playlists;
- color/rating;
- analysis limitations.

Do not reverse-engineer or violate platform terms; prefer documented/open exchange.

---

## 16. DATA STORAGE

### 16.1 Stores

Local:
- SQLite WAL metadata/commands;
- filesystem CAS;
- search/embedding index;
- secrets in OS vault.

Cloud:
- PostgreSQL;
- object storage;
- NATS JetStream initially;
- Redis-compatible ephemeral state;
- pgvector/OpenSearch based on scale.

### 16.2 Core tables

`users, tenants, projects, sequences, tracks, clips, commands, commits, assets, asset_refs, prompts, recipes, workflows, jobs, generations, evaluations, providers, rights_records, provenance_nodes, comments, reviews, plugins, presets, fingerprints, melody_segments, compositions, recordings, embeddings, projections, emotion_curves, remix_plans, dj_sets, recommendations, transition_recipes, controller_profiles, interchange_reports, export_manifests, dependency_compatibility, runtime_capabilities, release_evidence, audit_events, cost_ledger`

### 16.3 Cache key

`hash(node_type + node_version + normalized_inputs + model + params + seed + policy_relevant_flags + platform_independent_algorithm_version)`

No cross-user source-derived cache reuse without explicit rights.

---

## 17. API AND EVENT CONTRACTS

### 17.1 External style

REST/JSON for CRUD.
SSE/WebSocket for progress.
Signed URLs for blobs.
Idempotency key on writes.
Version `/v1`.

### 17.2 Essential APIs

API-001 `POST /jobs:estimate`
API-002 `POST /jobs`
API-003 `GET /jobs/{id}`
API-004 `POST /jobs/{id}:cancel`
API-005 `POST /projects/{id}/commits`
API-006 `POST /assets:prepare-upload`
API-007 `POST /assets:complete-upload`
API-008 `GET /providers`
API-009 `POST /evaluations:compare`
API-010 `POST /exports:authorize`
API-011 `POST /recognition:fingerprint`
API-012 `POST /recognition:hum`
API-013 `POST /search:semantic`
API-014 `POST /style-map:project`
API-015 `POST /remixes:plan`
API-016 `POST /emotion-blends:plan`
API-017 `POST /dj/recommendations`
API-018 `POST /dj/transitions:preview`
API-019 `POST /projects/{id}:portability-check`
API-020 `GET /runtime/capabilities`
API-021 `GET /plugins/{id}/compatibility`
API-022 `POST /interchange:validate`
API-023 `POST /distribution:validate`
API-024 `POST /mcp/sessions`

### 17.3 Events

EV-001 job.state_changed
EV-002 job.progress
EV-003 asset.created
EV-004 generation.completed
EV-005 evaluation.completed
EV-006 project.head_changed
EV-007 review.updated
EV-008 rights.expiring
EV-009 plugin.revoked
EV-010 provider.health_changed
EV-011 audio_device.changed
EV-012 runtime.capability_changed
EV-013 plugin.compatibility_changed
EV-014 project.portability_warning
EV-015 recognition.completed
EV-016 embedding.indexed
EV-017 dj.recommendation_ready
EV-018 transition.rendered
EV-019 interchange.completed
EV-020 export.authorized
EV-021 release.compatibility_verified

Envelope:
`{event_id,type,version,tenant_id,ts,trace_id,payload}`

Consumers idempotent.

---

## 18. UI/UX SPECIFICATION

### 18.1 Global layout

Left:
- projects/library/browser.

Center:
- active editor.

Right:
- inspector/assistant/rights.

Bottom:
- mixer/job console.

Top:
- transport/sync/cost/privacy/performance state.

Panes dockable; layouts shareable.

### 18.2 Assistant card

Every proposal shows:
- target;
- operations;
- expected audible effect;
- uncertainty;
- cost/latency;
- model/provider;
- privacy/rights;
- preservation locks;
- undo boundary.

### 18.3 Vibe controls

Vibe controls are macro intent surfaces:
- dark↔bright;
- relaxed↔aggressive;
- intimate↔epic;
- sparse↔dense;
- stable↔surprising.

Moving a control previews a visible set of parameter/arrangement operations. No hidden irreversible transformation.

### 18.4 Musical diff

Compare versions by:
- audio A/B;
- level matched;
- track/clip changes;
- device/parameter changes;
- MIDI/harmony changes;
- prompt/model changes;
- quality/cost metrics.

### 18.5 Semantic history

Queries:
- “version where chorus was wider”;
- “before vocal timing edit”;
- “keep drums from B and harmony from A.”

Semantic operation compiles to explicit candidate commands and requests confirmation.

### 18.6 Style Explorer

Map offers:
- lens selector;
- confidence;
- cluster explanation;
- references;
- playlist/prompt creation;
- section/stem drilldown.

### 18.7 DJ UI

Prepare:
- library, phrase map, set timeline, Copilot reasons, transition preview.

Perform:
- decks, waveforms, stems, cues, mixer, assistant lane, fallback state.

Performance UI minimizes modal dialogs and background tasks.

---

## 19. SECURITY, PRIVACY, RIGHTS AND PROVENANCE

### 19.1 Threats

TH-001 malicious plugin.
TH-002 malicious provider/model.
TH-003 prompt injection.
TH-004 voice impersonation.
TH-005 training/retention leakage.
TH-006 asset exfiltration.
TH-007 supply-chain compromise.
TH-008 tampered provenance.
TH-009 account takeover.
TH-010 denial-of-wallet.
TH-011 live disruption.
TH-012 unauthorized derivative export.
TH-013 catalog poisoning.
TH-014 diagnostic-data leakage.

### 19.2 Controls

SEC-001 OIDC/OAuth/passkeys.
SEC-002 short-lived tokens.
SEC-003 tenant isolation and row-level security.
SEC-004 encryption in transit/at rest.
SEC-005 secrets in Keychain/DPAPI/Credential Manager.
SEC-006 secrets excluded from projects/logs.
SEC-007 plugin/provider egress allowlist.
SEC-008 signed packages/SBOM/revocation.
SEC-009 untrusted content cannot issue instructions.
SEC-010 cost quotas/limits.
SEC-011 verified voice consent.
SEC-012 export policy checks composition and recording rights separately.
SEC-013 append-only hash-chained audit.
SEC-014 C2PA-compatible bridge may attach claims; it is not truth proof.
SEC-015 internal lineage remains authoritative.
SEC-016 watermark support recorded as probabilistic capability.
SEC-017 live mode freezes configuration.
SEC-018 deletion propagation/exceptions recorded.
SEC-019 macOS hardened runtime/signing/notarization.
SEC-020 Windows Authenticode.
SEC-021 dynamic library architecture/trust validation.
SEC-022 crash dumps exclude raw content/secrets by default.
SEC-023 minimum OS cannot silently rise.
SEC-024 humming queries private by default.
SEC-025 user catalog cannot silently become public training/index data.
SEC-026 marketplace least privilege.
SEC-027 rights evidence hash and revocation state.
SEC-028 provider data policy shown before execution.
SEC-029 release/update artifact signature verification.
SEC-030 voice/style packs carry usage scope.

### 19.3 Rights decisions

`ALLOW | ALLOW_WITH_OBLIGATIONS | DENY | REVIEW`

RightsRecord:
- subject;
- composition/recording/voice/style distinction;
- grantor/grantee;
- actions;
- commercial;
- territory;
- expiry;
- attribution;
- sublicensing;
- evidence;
- revocation.

Policy checkpoints:
1. import/declaration;
2. upload/provider execution;
3. collaboration/share;
4. export;
5. distribution.

---

## 20. EVALUATION FRAMEWORK

### 20.1 Technical metrics

- LUFS/LRA/true peak;
- clipping/DC/noise/bandwidth;
- SI-SDR/SNR where reference;
- stem leakage;
- pitch/onset/beat/key/chord accuracy;
- WER/lyric alignment;
- fingerprint precision/recall;
- humming top-k recall;
- latency/realtime factor;
- failure/cost;
- CPU/RAM/VRAM;
- audio dropouts;
- cross-platform render tolerance.

### 20.2 Perceptual/musical metrics

- fidelity/artifacts;
- coherence;
- structure;
- groove;
- timbre;
- vocal naturalness;
- mix balance;
- prompt adherence;
- originality/diversity;
- usefulness/editability;
- transition quality;
- emotional continuity;
- recommendation relevance.

### 20.3 Testing methods

- licensed golden corpus;
- pairwise blind preference;
- loudness matching;
- MUSHRA-like tests where appropriate;
- genre/language/voice stratification;
- confidence intervals;
- regression by model/version;
- safety/rights red-team;
- producer workflow timing;
- DJ set simulation;
- real hardware sessions.

No single “music quality” score.

### 20.4 Release gates for models/features

Quality threshold.
Rights/privacy review.
Cost/latency profile.
Failure/fallback test.
Editability check.
Rollback path.
User-visible limitations.

---

## 21. DEPLOYMENT AND PLATFORM COMPATIBILITY

### 21.1 Desktop stack recommendation

- C++20: RT engine, DSP, plugin host.
- Rust: CAS, command persistence, jobs, IPC, compatibility/updater helpers.
- TypeScript: UI/control if shell passes gate.
- SQLite WAL.
- Protobuf/versioned IPC.
- CMake + Cargo + pnpm.

JUCE MAY be used after license/minimum-OS/performance review.
Qt/QML, Tauri or another shell MAY be selected after benchmark.
Electron is not default; must justify Monterey support, footprint and update policy.

### 21.2 Platform services

`AudioDeviceBackend, FileSystemAtomicWrite, FileDialog, CredentialVault, DynamicLibraryLoader, ProcessSandbox, MemoryMapping, CrashReporter, PowerThermalStatus, SigningVerifier, InstallerUpdater`

### 21.3 macOS

Build:
`CMAKE_OSX_DEPLOYMENT_TARGET=12.0`
`MACOSX_DEPLOYMENT_TARGET=12.0`
`CMAKE_OSX_ARCHITECTURES=x86_64;arm64`

Release:
- inspect with file/lipo/otool;
- bundle compatible dylibs/frameworks;
- sign nested code;
- hardened runtime;
- notarize;
- test clean Monterey 12.7.6 Intel;
- test native Apple Silicon.

### 21.4 Windows

- x64 Release;
- bundle redistributables;
- signed installer;
- clean Windows 11 test;
- long paths/Unicode/locked files;
- WASAPI device recovery;
- Windows 10 status explicitly recorded.

### 21.5 CI matrix

- macOS x86_64 compile/test;
- macOS arm64 compile/test;
- universal2 package;
- Windows x64 compile/test/package;
- canonical serialization tests;
- cross-platform project hash;
- render comparison;
- dependency minimum-OS audit;
- plugin fixtures;
- offline install;
- release signatures.

### 21.6 Dependency manifest

```yaml
name:
version:
source:
license:
macos_min:
architectures:
windows_min:
runtime_prerequisites:
redistribution:
security_status:
evidence:
owner:
```

Reject unknown minimum OS, missing slices, prohibited licenses or unbundled runtime.

---

## 22. COMPETITIVE POSITION AND DEFENSIBILITY

### 22.1 Existing strengths elsewhere

Traditional DAWs:
- mature recording/editing/MIDI/mixing/plugins.

DJ platforms:
- hardware, DVS, club workflows, reliability.

AI generators:
- fast generation and proprietary model quality.

Restoration/mastering specialists:
- deep focused processing.

### 22.2 Our advantages

ADV-001 Provider-neutral AI.
ADV-002 Prompt/workflow IDE.
ADV-003 Structured reproducible recipes.
ADV-004 Production-to-DJ continuity.
ADV-005 Rights-aware transformations.
ADV-006 Semantic multi-view music graph.
ADV-007 Git-like project history.
ADV-008 Local/cloud/hybrid.
ADV-009 Cross-platform Monterey/Windows.
ADV-010 Interoperability-first entry.
ADV-011 Explainable recommendations.
ADV-012 Editable AI outputs and preservation locks.

### 22.3 Our weaknesses

FLAW-001 Enormous scope.
FLAW-002 No existing plugin/content/hardware ecosystem.
FLAW-003 New audio engine reliability risk.
FLAW-004 Catalog licensing dependency for global humming search.
FLAW-005 Legal ambiguity of remix/style/voice.
FLAW-006 DJ hardware certification cost.
FLAW-007 Old Intel compatibility constrains dependencies.
FLAW-008 Full DAW parity requires years.
FLAW-009 Multi-language native stack increases coordination cost.
FLAW-010 Provider API instability.
FLAW-011 AI quality can commoditize.
FLAW-012 User trust risk from opaque automation.

### 22.4 Strategic response

- Launch Workbench, not “complete DAW.”
- Export to existing DAWs/DJ platforms.
- Make project graph/recipes/provenance the moat.
- Add native DAW depth only after Workbench retention.
- Treat hardware/live as separate certified program.
- Build licensed catalog/style/voice partnerships.
- Maintain open SDK/interchange.
- Measure time saved.

---

## 23. ROADMAP AND STAGE GATES

### R0 — Architecture and executable foundation (0–6 months)

Deliver:
- cross-platform shell;
- project/command/CAS;
- MP3/FLAC/WAV import;
- waveform/analysis;
- basic multitrack timeline;
- playback/offline export;
- prompt recipes;
- provider contracts/mock provider;
- rights/provenance;
- DAWproject/MIDI/stem export skeleton;
- Monterey/Windows builds.

Exit:
- clean-machine workflow passes;
- cross-platform project hash passes;
- no RT invariant violations.

### R1 — AI Music Workbench MVP (6–12 months)

Deliver:
- source separation;
- beat/key/chord/melody detection;
- semantic library;
- Humming Search private catalog;
- Style Explorer;
- Prompt Lab/workflow DAG;
- Remix Anything v1;
- Emotion Mixer v1;
- DJ Prepare/Copilot v1;
- provider routing;
- DAWproject/stems/MIDI export;
- plugin analysis tools optional, not full DAW plugin host dependency.

Exit:
- producer golden workflows save ≥30% time;
- 50–100 qualified early users complete projects;
- rights/export workflow proven.

### R2 — Producer IDE V1 (12–24 months)

Deliver:
- recording/comping;
- advanced timeline/warp;
- MIDI/piano roll/chord;
- mixer/automation;
- VST3/AU/CLAP host;
- sampler/drum rack/core effects;
- mastering;
- collaboration commits/reviews;
- ARA/Link/OSC;
- spectral repair baseline.

Exit:
- reliable daily production for early professional users;
- crash-free/performance targets;
- project interchange benchmarks.

### R3 — Producer IDE V2 / Studio (24–36 months)

Deliver:
- score/MusicXML;
- full instrument suite;
- control room/hardware inserts;
- advanced restoration;
- video/post;
- surround/immersive baseline;
- marketplace;
- team/cloud/on-prem;
- verified voice/style packs;
- distribution connectors.

### R4 — Live/DJ Platform (30–48 months)

Deliver:
- deck engine;
- controller profiles;
- HID/DVS;
- live stems;
- generative transitions;
- video/lighting;
- streaming connectors;
- performance certification;
- offline safe AI.

Exit:
- certified hardware matrix;
- 8-hour performance reliability;
- fallback tests.

### R5 — Music OS (48+ months)

- adaptive/game music;
- personalized local models;
- enterprise policy;
- real-time collaboration research;
- advanced semantic merge;
- ecosystem marketplace.

---

## 24. PRIORITIZATION

| Capability | Reach | Impact | Confidence | Effort | Class |
|---|---:|---:|---:|---:|---|
| Project/CAS/undo |10|10|9|8|M|
| Import/analyze/export |10|9|9|5|M|
| Provider adapter/recipes |9|10|9|6|M|
| DAW/DJ interchange |9|9|8|6|M|
| Source separation/transcription |9|8|9|5|M|
| Semantic library/Style Explorer |8|9|8|6|M|
| Remix Anything v1 |8|9|7|7|M|
| DJ Prepare/Copilot |7|9|7|7|M|
| Humming private catalog |7|8|7|7|S/M|
| Full recording/mixer |8|10|8|10|S after Workbench|
| Instruments/content |7|8|7|10|S|
| Live deck/hardware |5|9|5|10|C until platform fit|
| Global licensed recognition |8|9|4|10|partner-dependent|
| Full autonomous producer |5|8|3|10|R|

---

## 25. RISK REGISTER

RK-001 Scope dilution.
Mitigation: staged products, exit gates, workbench first.

RK-002 Inferior parity with mature DAWs.
Mitigation: interoperability, focus on AI/semantic workflows.

RK-003 RT instability.
Mitigation: isolated C++ engine, hard callback rules, stress suite.

RK-004 Dependency drops Monterey.
Mitigation: pinned compatibility manifest and physical test machine.

RK-005 Provider instability.
Mitigation: adapters, conformance, fallback.

RK-006 Rights conflict.
Mitigation: executable policy and export gate.

RK-007 Humming catalog insufficient.
Mitigation: private catalog first, licensed connectors later.

RK-008 Remix legal overclaim.
Mitigation: rights modes and evidence.

RK-009 DJ RL optimizes wrong objective.
Mitigation: rules/ranker first, constrained learning.

RK-010 Plugin crash/security.
Mitigation: scan, sandbox, placeholders.

RK-011 Storage/egress cost.
Mitigation: CAS, proxies, lifecycle, visibility.

RK-012 AI output not editable.
Mitigation: stems/MIDI/structure and editability score.

RK-013 Hardware ecosystem cost.
Mitigation: adapter SDK, limited certified launch matrix.

RK-014 UI complexity.
Mitigation: edition/workspace progressive disclosure.

RK-015 Cross-platform drift.
Mitigation: canonical serializer and conformance.

RK-016 Multi-language build complexity.
Mitigation: narrow boundaries, interface registry, ownership.

RK-017 Catalog poisoning/privacy.
Mitigation: tier separation, explicit contribution.

RK-018 Marketplace supply chain.
Mitigation: signatures, SBOM, permissions, revocation.

RK-019 Live cloud outage.
Mitigation: local prepared assets and fallback.

RK-020 C2PA/watermark overclaim.
Mitigation: present as claims/probabilities.

RK-021 AI commoditization.
Mitigation: own workflow/project/evaluation ecosystem.

RK-022 User distrust.
Mitigation: preview, explain, undo, explicit autonomy.

---

## 26. ACCEPTANCE SCENARIOS

AS-001 Import/edit/export:
Import MP3/FLAC/WAV; hash/store; create tracks; trim/crossfade; save/reopen; export WAV+manifest.

AS-002 Cross-platform:
Create on Monterey Intel; modify on Windows; reopen on macOS; semantic tree hash preserved.

AS-003 Offline:
Disable network; import/edit/play/save/export continue.

AS-004 Missing plugin:
Open AU project on Windows; preserve/bypass plugin and automation.

AS-005 Humming:
Hum melody with transposition/tempo variation; system returns ranked composition candidates, section and confidence or no-match.

AS-006 Style Explorer:
Index private library; change embedding lens; select cluster; create reference collection; projection version recorded.

AS-007 Remix:
Transform legally usable song to orchestral traits while preserving melody/lyrics/structure; return editable stems; export blocked if rights incomplete.

AS-008 Emotion Mixer:
Blend two tracks; show emotion curves, candidate transition and editable automation; user can alter continuity/surprise.

AS-009 DJ Copilot:
Given current deck/set history, return ranked next tracks with reasons, cue points and transition-risk; no auto-load at A2.

AS-010 Producer recording:
Record multiple takes; comp; apply timing edit; undo; export stems.

AS-011 Plugin crash:
Sandboxed plugin crashes; audio bypasses, session survives, state preserved.

AS-012 Device loss:
Disconnect audio device; app remains responsive and recovers/actionably reports.

AS-013 Prompt reproducibility:
Run deterministic mock recipe twice; metadata/output hash equal.

AS-014 AI provider outage:
Pinned provider fails; no fallback violating rights/privacy; user sees alternatives.

AS-015 Voice consent:
Clone request without verified consent rejected before upload.

AS-016 Interchange:
Export DAWproject; validation lists exact/approximated/unsupported elements.

AS-017 Master delivery:
Export streaming master; validation confirms LUFS/true peak/metadata and provenance.

AS-018 Live safety:
Lose network during set; decks/stems/cues/fallback continue; Copilot observe-only.

AS-019 Marketplace:
Install signed workflow; permissions shown; revoked package quarantined.

AS-020 Performance:
Run 8-hour stress session; bounded memory; no host-caused glitch above target.

---

## 27. BUILD ORDER

```text
Platform/dependency audit
→ canonical domain + serializer
→ command log + CAS
→ media import/analysis
→ RT audio graph + CoreAudio/WASAPI
→ timeline + offline render
→ prompt/recipe/provider contract
→ rights/provenance/export
→ interchange skeleton
→ Workbench semantic/AI features
→ Producer recording/MIDI/mixer/plugins
→ Studio/post/marketplace
→ DJ live/hardware
```

Critical freezes before parallel work:
1. domain schema;
2. command semantics;
3. time model;
4. asset identity;
5. IPC;
6. provider contract;
7. rights policy;
8. platform ports;
9. interchange report;
10. test fixtures.

---

## 28. SOURCE AND STANDARDS BASELINE

Implementation teams MUST validate and pin current versions of:
- VST3 SDK;
- Audio Unit/AUv3 documentation;
- CLAP;
- MIDI 1.0/2.0 and MIDI-CI;
- DAWproject;
- ARA;
- Ableton Link;
- OSC;
- OpenTimelineIO;
- BWF/RF64;
- MusicXML;
- AAF/OMF licensing/SDK constraints;
- ADM BWF/immersive standards;
- C2PA;
- MCP;
- CoreAudio;
- WASAPI;
- macOS signing/notarization;
- Windows code signing/deployment.

Standards evolve. Runtime evidence and conformance tests override assumptions.
