use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs::{self, File},
    io::Cursor,
    path::Path,
};

use amp_asset_store::FsAssetStore;
use amp_audio_bridge::{
    RenderCancellation, RenderLimits, RenderRequest, RenderedGraphWav, render_project_wav,
};
use amp_domain::apply_group;
use amp_media_wav::{
    DecodedWav, WAV_DECODE_POLICY_VERSION, WAV_DECODER_IMPLEMENTATION,
    WAV_DECODER_IMPLEMENTATION_VERSION, WavDecoder, WavFileWriter, decode_wav_bytes,
    verify_master_sum,
};
use amp_peak_cache::FsPeakCache;
use amp_rights_provenance::{
    AuthorizedExportService, Clock, ExportManifestService, ManifestRequest, R0RightsPolicyEngine,
    SystemClock, export_manifest_hash,
};
use amp_types::{
    ActorId, Asset, AssetId, AssetOrigin, AssetPutResult, AudioFileWriter, AudioFrameSource,
    AudioProperties, BitDepth, CanonicalText, CanonicalValue, ChannelLayout, Clip, ClipId,
    ClippingPolicy, CommandGroup, CommandGroupId, CommandGroupKind, CommercialScope, ContractError,
    Crossfade, CrossfadeCurve, CrossfadeId, DecodedAudioBlock, DecoderIdentity, DitherMode,
    ErrorCode, EvidenceStatus, EvidenceType, ExportAuthorizationRecord, ExportFormat, ExportMode,
    ExportSpec, Fade, FadeCurve, FadeEdge, FrameCount, GainMilliDb, ImmutableAssetStore,
    MediaDecoder, MediaKind, NeverCancelled, PeakCache, PeakCacheBuildRequest, PolicyDecision,
    PolicyRequest, PolicyStatus, ProjectCommand, ProjectId, ProjectSnapshot, ProjectState,
    RightAction, RightType, RightsEvidence, RightsPolicyEngine, RightsRecord, RightsRecordId,
    RightsSubject, SampleDuration, SamplePosition, SampleRate, Sequence, SequenceId, Sha256Digest,
    TraceId, Track, TrackId, TrackKind, canonical_json,
};
use serde::Serialize;

const SAMPLE_RATE: u32 = 48_000;
const SOURCE_FRAMES: usize = 256;
const RENDER_FRAMES: u64 = 256;

#[derive(Debug, Serialize)]
struct GraphSmokeEvidence {
    schema_version: u32,
    project_id: String,
    project_revision: u64,
    project_tree_hash: String,
    applied_edit_commands: usize,
    source_hashes: Vec<String>,
    waveforms: Vec<WaveformEvidence>,
    master: PublishedEvidence,
    stems: Vec<PublishedEvidence>,
    determinism: DeterminismChecks,
    timeline: TimelineChecks,
    signal: SignalChecks,
    trust: TrustChecks,
}

#[derive(Debug, Serialize)]
struct WaveformEvidence {
    source_hash: String,
    cache_key_hash: String,
    cache_content_hash: String,
    cache_bytes: u64,
    level_bin_counts: Vec<u64>,
    full_coverage_verified: bool,
    cache_reuse_verified: bool,
}

#[derive(Debug, Serialize)]
struct DeterminismChecks {
    repeat_byte_identical: bool,
    block_size_invariant: bool,
}

#[derive(Debug, Serialize)]
struct TimelineChecks {
    master_sum_verified: bool,
    exact_timing_verified: bool,
    mute_verified: bool,
}

#[derive(Debug, Serialize)]
struct SignalChecks {
    clipping_verified: bool,
}

#[derive(Debug, Serialize)]
struct TrustChecks {
    rights_denial_published_nothing: bool,
    permit_replay_denied: bool,
}

#[derive(Debug, Serialize)]
struct PublishedEvidence {
    selected_track_ids: Vec<String>,
    wav_hash: String,
    wav_bytes: u64,
    manifest_hash: String,
    manifest_bytes: u64,
    peak: f32,
    clipped_samples: u64,
    wav_path: String,
    manifest_path: String,
}

#[derive(Clone, Copy, Debug)]
struct FixtureIds {
    actor: ActorId,
    project: ProjectId,
    sequence: SequenceId,
    tone_asset: AssetId,
    impulse_asset: AssetId,
    tone_track: TrackId,
    impulse_track: TrackId,
    tone_original: ClipId,
    tone_muted: ClipId,
    tone_left: ClipId,
    tone_right: ClipId,
    impulse_left: ClipId,
    impulse_right: ClipId,
    crossfade: CrossfadeId,
    tone_composition: RightsRecordId,
    tone_recording: RightsRecordId,
    impulse_composition: RightsRecordId,
    impulse_recording: RightsRecordId,
}

impl FixtureIds {
    fn new() -> Self {
        Self {
            actor: ActorId::new_v7(),
            project: ProjectId::new_v7(),
            sequence: SequenceId::new_v7(),
            tone_asset: AssetId::new_v7(),
            impulse_asset: AssetId::new_v7(),
            tone_track: TrackId::new_v7(),
            impulse_track: TrackId::new_v7(),
            tone_original: ClipId::new_v7(),
            tone_muted: ClipId::new_v7(),
            tone_left: ClipId::new_v7(),
            tone_right: ClipId::new_v7(),
            impulse_left: ClipId::new_v7(),
            impulse_right: ClipId::new_v7(),
            crossfade: CrossfadeId::new_v7(),
            tone_composition: RightsRecordId::new_v7(),
            tone_recording: RightsRecordId::new_v7(),
            impulse_composition: RightsRecordId::new_v7(),
            impulse_recording: RightsRecordId::new_v7(),
        }
    }
}

#[derive(Debug)]
struct GraphFixture {
    ids: FixtureIds,
    snapshot: ProjectSnapshot,
    edit_command_count: usize,
    source_hashes: Vec<Sha256Digest>,
    rights_by_asset: BTreeMap<AssetId, BTreeSet<(RightsRecordId, u32)>>,
}

#[derive(Debug)]
struct PreparedExport {
    name: String,
    spec: ExportSpec,
    render: RenderedGraphWav,
    authorization: ExportAuthorizationRecord,
    manifest_authorization: ExportAuthorizationRecord,
    manifest_hash: Sha256Digest,
    manifest_bytes: Vec<u8>,
}

#[derive(Clone, Copy, Debug)]
struct ExportServices<'a> {
    policy: &'a R0RightsPolicyEngine,
    publication: &'a AuthorizedExportService,
    manifests: &'a ExportManifestService,
}

#[derive(Debug)]
struct SelectedRights {
    assets: BTreeSet<AssetId>,
    versions: BTreeSet<(RightsRecordId, u32)>,
}

#[derive(Debug)]
struct SignalSource {
    samples: Vec<f32>,
    position: usize,
}

impl AudioFrameSource for SignalSource {
    fn next_block(&mut self, max_frames: u32) -> Result<DecodedAudioBlock, ContractError> {
        let count = (self.samples.len() - self.position).min(max_frames as usize);
        let first_frame = u64::try_from(self.position)
            .map_err(|_| contract(ErrorCode::NumericOverflow, "graph_smoke.source.position"))?;
        let planar = self.samples[self.position..self.position + count].to_vec();
        self.position += count;
        Ok(DecodedAudioBlock {
            first_frame,
            frames: u32::try_from(count)
                .map_err(|_| contract(ErrorCode::NumericOverflow, "graph_smoke.source.frames"))?,
            channels: 1,
            planar_float32: vec![planar],
            end_of_stream: self.position == self.samples.len(),
        })
    }
}

#[allow(clippy::too_many_lines)]
pub(crate) fn run_graph_smoke(work_dir: &Path) -> Result<(), Box<dyn Error>> {
    let output_dir = work_dir.join("graph-output");
    fs::create_dir_all(&output_dir)?;
    let store = FsAssetStore::new(work_dir.join("graph-cas"))?;
    let fixture = build_fixture(&store)?;
    let waveforms = build_waveforms(work_dir, &fixture, &store)?;
    let decoder = WavDecoder;
    let master_32_spec = export_spec(
        ExportFormat::WavMaster,
        vec![fixture.ids.tone_track, fixture.ids.impulse_track],
        32,
        "Graph-connected deterministic master",
    )?;
    let master_repeat_spec = master_32_spec.clone();
    let mut master_64_spec = master_32_spec.clone();
    master_64_spec.render_block_frames = 64;
    let tone_spec = export_spec(
        ExportFormat::WavStems,
        vec![fixture.ids.tone_track],
        32,
        "Graph-connected tone stem",
    )?;
    let impulse_spec = export_spec(
        ExportFormat::WavStems,
        vec![fixture.ids.impulse_track],
        32,
        "Graph-connected impulse stem",
    )?;

    let master = render(&fixture, &store, decoder, &master_32_spec)?;
    let master_repeat = render(&fixture, &store, decoder, &master_repeat_spec)?;
    let master_64 = render(&fixture, &store, decoder, &master_64_spec)?;
    let tone = render(&fixture, &store, decoder, &tone_spec)?;
    let impulse = render(&fixture, &store, decoder, &impulse_spec)?;
    let repeat_byte_identical = master.bytes == master_repeat.bytes;
    let block_size_invariant = master.bytes == master_64.bytes;
    if !repeat_byte_identical || !block_size_invariant {
        return Err("native render changed across an identical rerun or block size".into());
    }

    let decoded_master = decode_wav_bytes(master.content_hash, &master.bytes)?;
    let decoded_tone = decode_wav_bytes(tone.content_hash, &tone.bytes)?;
    let decoded_impulse = decode_wav_bytes(impulse.content_hash, &impulse.bytes)?;
    verify_master_sum(
        &decoded_master,
        &[decoded_tone.clone(), decoded_impulse.clone()],
        1.0e-6,
    )?;
    let (exact_timing_verified, mute_verified) =
        verify_timeline_semantics(&decoded_tone, &decoded_impulse)?;
    if !exact_timing_verified || !mute_verified {
        return Err("graph timeline semantics did not match the command-derived state".into());
    }

    let policy = R0RightsPolicyEngine::new();
    let publication = AuthorizedExportService::new(policy.clone());
    let manifests = ExportManifestService::new(text(env!("CARGO_PKG_VERSION"))?)?;
    let services = ExportServices {
        policy: &policy,
        publication: &publication,
        manifests: &manifests,
    };
    let prepared = vec![
        prepare_export(
            "graph-master",
            &fixture,
            services,
            master_32_spec,
            master,
            RightAction::ExportMaster,
        )?,
        prepare_export(
            "graph-stem-tone",
            &fixture,
            services,
            tone_spec,
            tone,
            RightAction::ExportStems,
        )?,
        prepare_export(
            "graph-stem-impulse",
            &fixture,
            services,
            impulse_spec,
            impulse,
            RightAction::ExportStems,
        )?,
    ];
    let rights_denial_published_nothing =
        verify_rights_denial(&fixture, &policy, &publication, &output_dir)?;
    if !rights_denial_published_nothing {
        return Err("rights denial produced or retained an output".into());
    }

    let mut published = Vec::with_capacity(prepared.len());
    let mut permit_replay_denied = true;
    for export in prepared {
        let (evidence, replay_denied) =
            publish_prepared(&publication, &fixture.snapshot.state, export, &output_dir)?;
        permit_replay_denied &= replay_denied;
        published.push(evidence);
    }
    if !permit_replay_denied {
        return Err("an export permit could be replayed".into());
    }

    let master_evidence = published.remove(0);
    let clipping_verified = master_evidence.clipped_samples == 0
        && published.iter().all(|item| item.clipped_samples == 0);
    let evidence = GraphSmokeEvidence {
        schema_version: 2,
        project_id: fixture.snapshot.state.project_id.to_string(),
        project_revision: fixture.snapshot.revision,
        project_tree_hash: fixture.snapshot.project_tree_hash.to_string(),
        applied_edit_commands: fixture.edit_command_count,
        source_hashes: fixture
            .source_hashes
            .iter()
            .map(ToString::to_string)
            .collect(),
        waveforms,
        master: master_evidence,
        stems: published,
        determinism: DeterminismChecks {
            repeat_byte_identical,
            block_size_invariant,
        },
        timeline: TimelineChecks {
            master_sum_verified: true,
            exact_timing_verified,
            mute_verified,
        },
        signal: SignalChecks { clipping_verified },
        trust: TrustChecks {
            rights_denial_published_nothing,
            permit_replay_denied,
        },
    };
    let evidence_path = output_dir.join("graph-render-evidence.json");
    fs::write(&evidence_path, serde_json::to_vec_pretty(&evidence)?)?;
    println!("Graph-connected render smoke passed");
    println!("evidence={}", evidence_path.display());
    Ok(())
}

fn build_waveforms(
    work_dir: &Path,
    fixture: &GraphFixture,
    store: &FsAssetStore,
) -> Result<Vec<WaveformEvidence>, ContractError> {
    let cache = FsPeakCache::new(work_dir.join("graph-peaks"))?;
    let mut evidence = Vec::with_capacity(fixture.source_hashes.len());
    for source_hash in &fixture.source_hashes {
        let request = PeakCacheBuildRequest {
            asset_hash: *source_hash,
            decoder: DecoderIdentity {
                implementation: text(WAV_DECODER_IMPLEMENTATION)?,
                implementation_version: text(WAV_DECODER_IMPLEMENTATION_VERSION)?,
                decode_policy_version: WAV_DECODE_POLICY_VERSION,
            },
            base_window_frames: 32,
            decode_block_frames: 17,
        };
        let first = cache.build(
            &request,
            WavDecoder.open(*source_hash, store.open(*source_hash)?)?,
            &NeverCancelled,
        )?;
        let mut full_coverage_verified = true;
        for level in &first.levels {
            let max_bins = u32::try_from(level.bin_count)
                .map_err(|_| contract(ErrorCode::NumericOverflow, "graph_smoke.peaks.bins"))?;
            let slice = cache.read_level(&first, level.level_index, 0, max_bins)?;
            full_coverage_verified &= slice.planar_bins.iter().all(|channel| {
                channel.iter().map(|bin| bin.covered_frames).sum::<u64>() == SOURCE_FRAMES as u64
                    && channel.iter().all(|bin| {
                        bin.minimum().is_finite()
                            && bin.maximum().is_finite()
                            && bin.rms().is_finite()
                    })
            });
        }
        let repeat = cache.build(
            &request,
            WavDecoder.open(*source_hash, store.open(*source_hash)?)?,
            &NeverCancelled,
        )?;
        let cache_reuse_verified = repeat.reused && repeat.content_hash == first.content_hash;
        if !full_coverage_verified || !cache_reuse_verified {
            return Err(contract(
                ErrorCode::IntegrityFailure,
                "graph_smoke.waveform_evidence",
            ));
        }
        evidence.push(WaveformEvidence {
            source_hash: source_hash.to_string(),
            cache_key_hash: first.key_hash.to_string(),
            cache_content_hash: first.content_hash.to_string(),
            cache_bytes: first.byte_length,
            level_bin_counts: first.levels.iter().map(|level| level.bin_count).collect(),
            full_coverage_verified,
            cache_reuse_verified,
        });
    }
    Ok(evidence)
}

fn render(
    fixture: &GraphFixture,
    store: &FsAssetStore,
    decoder: WavDecoder,
    spec: &ExportSpec,
) -> Result<RenderedGraphWav, ContractError> {
    render_project_wav(RenderRequest {
        project: &fixture.snapshot.state,
        expected_tree_hash: fixture.snapshot.project_tree_hash,
        sequence_id: fixture.ids.sequence,
        spec,
        assets: store,
        decoder: &decoder,
        limits: RenderLimits::default(),
        cancellation: RenderCancellation::default(),
    })
}

fn prepare_export(
    name: &str,
    fixture: &GraphFixture,
    services: ExportServices<'_>,
    spec: ExportSpec,
    render: RenderedGraphWav,
    action: RightAction,
) -> Result<PreparedExport, ContractError> {
    let decision = evaluate_policy(services.policy, fixture, &spec, action)?;
    if !matches!(
        decision.status,
        PolicyStatus::Allow | PolicyStatus::AllowWithObligations
    ) {
        return Err(contract(ErrorCode::RightsDenied, "graph_smoke.policy"));
    }
    let authorization =
        services
            .publication
            .authorize(&fixture.snapshot.state, &spec, &decision)?;
    let manifest_authorization =
        services
            .publication
            .authorize(&fixture.snapshot.state, &spec, &decision)?;
    let manifest = services.manifests.build(ManifestRequest {
        project: &fixture.snapshot.state,
        spec: &spec,
        decision: &decision,
        authorization: &manifest_authorization,
        artifact_hashes: &[render.content_hash],
        claims: BTreeMap::from([
            (
                text("render_profile")?,
                CanonicalValue::Text(text("native-graph-float32-v1")?),
            ),
            (
                text("render_block_frames")?,
                CanonicalValue::Integer(i64::from(spec.render_block_frames)),
            ),
        ]),
        limitations: vec![text(
            "Host-scoped conformance evidence; full platform matrix remains CD-030",
        )?],
    })?;
    let manifest_hash = export_manifest_hash(&manifest)?;
    let manifest_bytes = canonical_json(&manifest)
        .map_err(|_| contract(ErrorCode::IntegrityFailure, "graph_smoke.manifest"))?;
    Ok(PreparedExport {
        name: name.to_owned(),
        spec,
        render,
        authorization,
        manifest_authorization,
        manifest_hash,
        manifest_bytes,
    })
}

fn publish_prepared(
    service: &AuthorizedExportService,
    project: &ProjectState,
    prepared: PreparedExport,
    output_dir: &Path,
) -> Result<(PublishedEvidence, bool), Box<dyn Error>> {
    let wav_path = output_dir.join(format!("{}.wav", prepared.name));
    let manifest_path = output_dir.join(format!("{}.wav.manifest.json", prepared.name));
    let wav_bytes = service.publish(
        project,
        &prepared.spec,
        &prepared.authorization,
        &mut Cursor::new(prepared.render.bytes.clone()),
        &mut File::create(&wav_path)?,
    )?;
    let manifest_bytes = service.publish(
        project,
        &prepared.spec,
        &prepared.manifest_authorization,
        &mut Cursor::new(prepared.manifest_bytes),
        &mut File::create(&manifest_path)?,
    )?;
    let replay_denied = service
        .publish(
            project,
            &prepared.spec,
            &prepared.authorization,
            &mut Cursor::new(prepared.render.bytes.clone()),
            &mut Vec::new(),
        )
        .is_err();
    Ok((
        PublishedEvidence {
            selected_track_ids: prepared
                .spec
                .selected_track_ids
                .iter()
                .map(ToString::to_string)
                .collect(),
            wav_hash: prepared.render.content_hash.to_string(),
            wav_bytes,
            manifest_hash: prepared.manifest_hash.to_string(),
            manifest_bytes,
            peak: prepared.render.verification.peak,
            clipped_samples: prepared.render.verification.clipped_samples,
            wav_path: wav_path.display().to_string(),
            manifest_path: manifest_path.display().to_string(),
        },
        replay_denied,
    ))
}

fn verify_rights_denial(
    fixture: &GraphFixture,
    policy: &R0RightsPolicyEngine,
    publication: &AuthorizedExportService,
    output_dir: &Path,
) -> Result<bool, ContractError> {
    let spec = export_spec(
        ExportFormat::WavMaster,
        vec![fixture.ids.tone_track],
        32,
        "Rights-denied negative render",
    )?;
    let mut denied_state = fixture.snapshot.state.clone();
    let recording = denied_state
        .rights_records
        .get_mut(&fixture.ids.tone_recording)
        .and_then(|versions| versions.get_mut(&1))
        .ok_or_else(|| contract(ErrorCode::NotFound, "graph_smoke.denied_right"))?;
    recording.actions.remove(&RightAction::ExportMaster);
    let decision = evaluate_policy_for_state(
        policy,
        fixture,
        &denied_state,
        &spec,
        RightAction::ExportMaster,
    )?;
    let denied = publication
        .authorize(&denied_state, &spec, &decision)
        .is_err();
    let output = output_dir.join("rights-denied-should-not-exist.wav");
    let manifest = output_dir.join("rights-denied-should-not-exist.wav.manifest.json");
    Ok(denied && !output.exists() && !manifest.exists())
}

fn evaluate_policy(
    policy: &R0RightsPolicyEngine,
    fixture: &GraphFixture,
    spec: &ExportSpec,
    action: RightAction,
) -> Result<PolicyDecision, ContractError> {
    evaluate_policy_for_state(policy, fixture, &fixture.snapshot.state, spec, action)
}

fn evaluate_policy_for_state(
    policy: &R0RightsPolicyEngine,
    fixture: &GraphFixture,
    state: &ProjectState,
    spec: &ExportSpec,
    action: RightAction,
) -> Result<PolicyDecision, ContractError> {
    let selected = selected_rights(fixture, spec)?;
    policy.evaluate(
        state,
        &PolicyRequest {
            project_id: state.project_id,
            project_tree_hash: state
                .tree_hash()
                .map_err(|_| contract(ErrorCode::IntegrityFailure, "graph_smoke.tree_hash"))?,
            action,
            mode: spec.mode,
            territory: text("worldwide")?,
            evaluated_at: SystemClock.now()?,
            requestor_id: fixture.ids.actor,
            trace_id: TraceId::new_v7(),
            contributing_asset_ids: selected.assets,
            rights_record_versions: selected.versions,
        },
    )
}

fn selected_rights(
    fixture: &GraphFixture,
    spec: &ExportSpec,
) -> Result<SelectedRights, ContractError> {
    let mut assets = BTreeSet::new();
    for track_id in &spec.selected_track_ids {
        let asset_id = if *track_id == fixture.ids.tone_track {
            fixture.ids.tone_asset
        } else if *track_id == fixture.ids.impulse_track {
            fixture.ids.impulse_asset
        } else {
            return Err(contract(ErrorCode::NotFound, "graph_smoke.selected_track"));
        };
        assets.insert(asset_id);
    }
    let versions = assets
        .iter()
        .flat_map(|asset_id| {
            fixture
                .rights_by_asset
                .get(asset_id)
                .into_iter()
                .flatten()
                .copied()
        })
        .collect();
    Ok(SelectedRights { assets, versions })
}

fn verify_timeline_semantics(
    tone: &DecodedWav,
    impulse: &DecodedWav,
) -> Result<(bool, bool), ContractError> {
    let tone_channel = tone
        .planar_float32
        .first()
        .ok_or_else(|| contract(ErrorCode::MediaDecode, "graph_smoke.tone_channel"))?;
    let impulse_channel = impulse
        .planar_float32
        .first()
        .ok_or_else(|| contract(ErrorCode::MediaDecode, "graph_smoke.impulse_channel"))?;
    let exact = tone_channel[..16].iter().all(|sample| *sample == 0.0)
        && tone_channel[16] == 0.0
        && tone_channel[17] != 0.0
        && impulse_channel[..64].iter().all(|sample| *sample == 0.0)
        && (impulse_channel[64] - 0.25).abs() <= 1.0e-7
        && impulse_channel[128].is_finite()
        && impulse_channel[159].is_finite();
    let muted = tone_channel[160..192].iter().all(|sample| *sample == 0.0);
    Ok((exact, muted))
}

#[allow(clippy::too_many_lines)]
fn build_fixture(store: &FsAssetStore) -> Result<GraphFixture, ContractError> {
    let ids = FixtureIds::new();
    let tone_bytes = signal_wav(tone_signal(), ids.tone_track)?;
    let impulse_bytes = signal_wav(impulse_signal(), ids.impulse_track)?;
    let tone_put = store.put(&mut Cursor::new(tone_bytes))?;
    let impulse_put = store.put(&mut Cursor::new(impulse_bytes))?;
    let properties = AudioProperties {
        sample_rate: SampleRate::new(SAMPLE_RATE)?,
        channels: 1,
        frame_count: FrameCount(SOURCE_FRAMES as u64),
        channel_layout: ChannelLayout::Mono,
    };
    let tone_asset = asset(ids.tone_asset, tone_put, properties.clone());
    let impulse_asset = asset(ids.impulse_asset, impulse_put, properties);
    let rights = [
        rights_record(
            ids.tone_composition,
            ids.tone_asset,
            tone_put.content_hash,
            RightType::Composition,
            ids.actor,
        )?,
        rights_record(
            ids.tone_recording,
            ids.tone_asset,
            tone_put.content_hash,
            RightType::Recording,
            ids.actor,
        )?,
        rights_record(
            ids.impulse_composition,
            ids.impulse_asset,
            impulse_put.content_hash,
            RightType::Composition,
            ids.actor,
        )?,
        rights_record(
            ids.impulse_recording,
            ids.impulse_asset,
            impulse_put.content_hash,
            RightType::Recording,
            ids.actor,
        )?,
    ];
    let initial = initial_state(&ids, tone_asset, impulse_asset, rights)?;
    let initial_hash = initial
        .tree_hash()
        .map_err(|_| contract(ErrorCode::IntegrityFailure, "graph_smoke.initial_hash"))?;
    let snapshot = ProjectSnapshot {
        revision: 0,
        project_tree_hash: initial_hash,
        state: initial,
    };
    let edit = edit_group(&ids, &snapshot)?;
    let edit_command_count = edit.commands.len();
    let applied = apply_group(&snapshot, &edit)?;
    let rights_by_asset = BTreeMap::from([
        (
            ids.tone_asset,
            BTreeSet::from([(ids.tone_composition, 1), (ids.tone_recording, 1)]),
        ),
        (
            ids.impulse_asset,
            BTreeSet::from([(ids.impulse_composition, 1), (ids.impulse_recording, 1)]),
        ),
    ]);
    Ok(GraphFixture {
        ids,
        snapshot: applied.snapshot,
        edit_command_count,
        source_hashes: vec![tone_put.content_hash, impulse_put.content_hash],
        rights_by_asset,
    })
}

fn initial_state(
    ids: &FixtureIds,
    tone_asset: Asset,
    impulse_asset: Asset,
    rights: [RightsRecord; 4],
) -> Result<ProjectState, ContractError> {
    let tone_original = clip(ids.tone_original, ids.tone_asset, 0, 0, 128);
    let tone_muted = clip(ids.tone_muted, ids.tone_asset, 160, 128, 32);
    let impulse_left = clip(ids.impulse_left, ids.impulse_asset, 64, 0, 96);
    let impulse_right = clip(ids.impulse_right, ids.impulse_asset, 128, 96, 96);
    let tone_track = track(
        ids.tone_track,
        "Command-derived tone",
        vec![tone_original, tone_muted],
    )?;
    let impulse_track = track(
        ids.impulse_track,
        "Crossfaded impulse",
        vec![impulse_left, impulse_right],
    )?;
    Ok(ProjectState {
        schema_version: 1,
        project_id: ids.project,
        name: text("CD-010-02 graph render conformance")?,
        sample_rate: SampleRate::new(SAMPLE_RATE)?,
        sequence_order: vec![ids.sequence],
        sequences: BTreeMap::from([(
            ids.sequence,
            Sequence {
                sequence_id: ids.sequence,
                name: text("Graph render")?,
                track_order: vec![ids.tone_track, ids.impulse_track],
                tracks: BTreeMap::from([
                    (ids.tone_track, tone_track),
                    (ids.impulse_track, impulse_track),
                ]),
                crossfades: BTreeMap::new(),
            },
        )]),
        assets: BTreeMap::from([
            (ids.tone_asset, tone_asset),
            (ids.impulse_asset, impulse_asset),
        ]),
        prompt_families: BTreeMap::new(),
        recipes: BTreeMap::new(),
        generations: BTreeMap::new(),
        rights_records: rights
            .into_iter()
            .map(|record| (record.record_id, BTreeMap::from([(1, record)])))
            .collect(),
        provenance_nodes: BTreeMap::new(),
        opaque_extensions: BTreeMap::new(),
    })
}

fn edit_group(ids: &FixtureIds, snapshot: &ProjectSnapshot) -> Result<CommandGroup, ContractError> {
    let gain = GainMilliDb::new(-6_000)?;
    let fade = Fade {
        duration: SampleDuration(16),
        curve: FadeCurve::LinearAmplitudeV1,
    };
    let left = Clip {
        clip_id: ids.tone_left,
        asset_id: ids.tone_asset,
        timeline_start: SamplePosition(16),
        source_start: FrameCount(8),
        duration: SampleDuration(56),
        gain_millidb: gain,
        fade_in: Some(fade),
        fade_out: None,
        muted: false,
    };
    let right = Clip {
        clip_id: ids.tone_right,
        asset_id: ids.tone_asset,
        timeline_start: SamplePosition(72),
        source_start: FrameCount(64),
        duration: SampleDuration(56),
        gain_millidb: gain,
        fade_in: None,
        fade_out: Some(fade),
        muted: false,
    };
    Ok(CommandGroup {
        schema_version: 1,
        group_id: CommandGroupId::new_v7(),
        project_id: snapshot.state.project_id,
        actor_id: ids.actor,
        trace_id: TraceId::new_v7(),
        expected_revision: snapshot.revision,
        expected_tree_hash: snapshot.project_tree_hash,
        kind: CommandGroupKind::User,
        commands: vec![
            ProjectCommand::MoveClip {
                sequence_id: ids.sequence,
                clip_id: ids.tone_original,
                from_track_id: ids.tone_track,
                to_track_id: ids.tone_track,
                timeline_start: SamplePosition(16),
                index: 0,
            },
            ProjectCommand::TrimClip {
                sequence_id: ids.sequence,
                track_id: ids.tone_track,
                clip_id: ids.tone_original,
                timeline_start: SamplePosition(16),
                source_start: FrameCount(8),
                duration: SampleDuration(112),
            },
            ProjectCommand::SetClipGain {
                sequence_id: ids.sequence,
                track_id: ids.tone_track,
                clip_id: ids.tone_original,
                gain_millidb: gain,
            },
            ProjectCommand::SetClipFade {
                sequence_id: ids.sequence,
                track_id: ids.tone_track,
                clip_id: ids.tone_original,
                edge: FadeEdge::In,
                fade: Some(fade),
            },
            ProjectCommand::SetClipFade {
                sequence_id: ids.sequence,
                track_id: ids.tone_track,
                clip_id: ids.tone_original,
                edge: FadeEdge::Out,
                fade: Some(fade),
            },
            ProjectCommand::SplitClip {
                sequence_id: ids.sequence,
                track_id: ids.tone_track,
                original_clip_id: ids.tone_original,
                left_clip: left,
                right_clip: right,
            },
            ProjectCommand::SetClipMuted {
                sequence_id: ids.sequence,
                track_id: ids.tone_track,
                clip_id: ids.tone_muted,
                muted: true,
            },
            ProjectCommand::PutCrossfade {
                sequence_id: ids.sequence,
                crossfade: Crossfade {
                    crossfade_id: ids.crossfade,
                    left_clip_id: ids.impulse_left,
                    right_clip_id: ids.impulse_right,
                    timeline_start: SamplePosition(128),
                    duration: SampleDuration(32),
                    curve: CrossfadeCurve::ComplementaryLinearV1,
                },
            },
        ],
    })
}

fn signal_wav(samples: Vec<f32>, track_id: TrackId) -> Result<Vec<u8>, ContractError> {
    let spec = export_spec(
        ExportFormat::WavMaster,
        vec![track_id],
        64,
        "Owned graph source fixture",
    )?;
    let mut output = Vec::new();
    WavFileWriter.write(
        &spec,
        &mut SignalSource {
            samples,
            position: 0,
        },
        &mut output,
    )?;
    Ok(output)
}

fn tone_signal() -> Vec<f32> {
    (0..SOURCE_FRAMES)
        .map(|index| if index % 8 < 4 { 0.125 } else { -0.125 })
        .collect()
}

fn impulse_signal() -> Vec<f32> {
    let mut samples = vec![0.0625; SOURCE_FRAMES];
    samples[0] = 0.25;
    samples[96] = -0.125;
    samples
}

fn export_spec(
    format: ExportFormat,
    selected_track_ids: Vec<TrackId>,
    render_block_frames: u32,
    purpose: &str,
) -> Result<ExportSpec, ContractError> {
    Ok(ExportSpec {
        format,
        mode: ExportMode::PrivateExperiment,
        range_start: SamplePosition(0),
        duration: SampleDuration(RENDER_FRAMES),
        selected_track_ids,
        sample_rate: SampleRate::new(SAMPLE_RATE)?,
        channel_layout: ChannelLayout::Mono,
        bit_depth: BitDepth::Float32,
        render_block_frames,
        dither: DitherMode::None,
        clipping_policy: ClippingPolicy::Fail,
        purpose: text(purpose)?,
        recipient: None,
        deterministic_seed: 42,
    })
}

fn asset(id: AssetId, put: AssetPutResult, properties: AudioProperties) -> Asset {
    Asset {
        asset_id: id,
        content_hash: put.content_hash,
        byte_length: put.byte_length,
        media_kind: MediaKind::Wav,
        audio_properties: Some(properties),
        source_metadata_hash: None,
        origin: AssetOrigin::Original,
    }
}

fn track(id: TrackId, name: &str, clips: Vec<Clip>) -> Result<Track, ContractError> {
    Ok(Track {
        track_id: id,
        name: text(name)?,
        kind: TrackKind::Audio,
        clip_order: clips.iter().map(|clip| clip.clip_id).collect(),
        clips: clips.into_iter().map(|clip| (clip.clip_id, clip)).collect(),
        gain_millidb: GainMilliDb::UNITY,
        muted: false,
        opaque_device_state: Vec::new(),
    })
}

fn clip(id: ClipId, asset_id: AssetId, start: i64, source: u64, duration: u64) -> Clip {
    Clip {
        clip_id: id,
        asset_id,
        timeline_start: SamplePosition(start),
        source_start: FrameCount(source),
        duration: SampleDuration(duration),
        gain_millidb: GainMilliDb::UNITY,
        fade_in: None,
        fade_out: None,
        muted: false,
    }
}

fn rights_record(
    record_id: RightsRecordId,
    asset_id: AssetId,
    content_hash: Sha256Digest,
    right_type: RightType,
    reviewer: ActorId,
) -> Result<RightsRecord, ContractError> {
    Ok(RightsRecord {
        record_id,
        revision: 1,
        subject: RightsSubject::Asset {
            asset_id,
            content_hash,
        },
        right_type,
        grantor: text("CD-010 owned fixture author")?,
        grantee: text("CD-010 conformance operator")?,
        actions: BTreeSet::from([
            RightAction::PrivateEdit,
            RightAction::ExportMaster,
            RightAction::ExportStems,
        ]),
        commercial_use: CommercialScope::NonCommercialOnly,
        territories: BTreeSet::from([text("worldwide")?]),
        effective_at: None,
        expires_at: None,
        attribution: Vec::new(),
        sublicensing_allowed: false,
        provider_restrictions: BTreeSet::new(),
        evidence: RightsEvidence {
            evidence_hash: Sha256Digest::of_bytes(b"cd-010-owned-fixture-evidence-v1"),
            evidence_type: EvidenceType::UserDeclaration,
            status: EvidenceStatus::Reviewed,
            issuer: None,
            reviewer: Some(reviewer),
        },
        revocation: None,
    })
}

fn text(value: &str) -> Result<CanonicalText, ContractError> {
    CanonicalText::new(value)
}

fn contract(code: ErrorCode, path: &'static str) -> ContractError {
    ContractError::new(code, path, false)
}
