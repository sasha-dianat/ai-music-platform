//! Headless Foundation conformance path.

mod graph_smoke;
mod interchange_smoke;

use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs::{self, File},
    io::{Cursor, Read},
    path::{Path, PathBuf},
};

use amp_asset_store::FsAssetStore;
use amp_interchange::{MidiSkeletonAdapter, MidiSkeletonSpec, midi_skeleton_selection};
use amp_media_wav::{WavDecoder, WavFileWriter};
use amp_mock_provider::LocalMockProvider;
use amp_project_store::{
    PortablePackageLimits, SqliteProjectRepository, import_collected_package,
    write_collected_package,
};
use amp_prompt_recipes::{validate_prompt_family, validate_recipe};
use amp_rights_provenance::{
    AuthorizedExportService, Clock, ExportManifestService, ManifestRequest, R0RightsPolicyEngine,
    SystemClock, export_manifest_hash,
};
use amp_types::{
    ActorId, AiJobId, Asset, AssetId, AssetOrigin, AssetPutResult, AudioFileWriter,
    AudioFrameSource, AudioProperties, BitDepth, CanonicalText, CanonicalValue, CapabilityId,
    ChannelLayout, Clip, ClipId, ClippingPolicy, CommandGroup, CommandGroupId, CommandGroupKind,
    CommercialScope, ContractError, DecodedAudioBlock, DerivedAssetSink, DitherMode,
    EvidenceStatus, EvidenceType, ExportAuthorizationId, ExportFormat, ExportMode, ExportSpec,
    FrameCount, GainMilliDb, HistoryCommandRequest, ImmutableAssetStore, MediaDecoder, MediaKind,
    PolicyDecision, PolicyRequest, PolicyStatus, PreservationLock, ProjectCommand, ProjectId,
    ProjectRepository, ProjectSnapshot, ProjectState, PromptFamily, PromptFamilyId, PromptRevision,
    PromptRevisionId, PromptVariable, ProviderAdapter, ProviderExecutionRequest,
    ProviderOutputArtifact, ProviderSelector, Recipe, RecipeConstraints, RecipeId, RightAction,
    RightType, RightsEvidence, RightsPolicyEngine, RightsRecord, RightsRecordId, RightsSubject,
    RoutingProfile, SampleDuration, SamplePosition, SampleRate, Sequence, SequenceId, Sha256Digest,
    TraceId, Track, TrackId, TrackKind, VariableType, canonical_json,
};
use serde::Serialize;

const SOURCE_FRAMES: u32 = 480;
const SAMPLE_RATE: u32 = 48_000;

#[derive(Debug, Serialize)]
struct SmokeEvidence {
    schema_version: u32,
    project_id: String,
    project_revision: u64,
    project_tree_hash: String,
    persisted_command_groups: u64,
    sqlite_version: String,
    source_asset_hash: String,
    mock_output_hash: String,
    mock_output_bytes: u64,
    provider_network_used: bool,
    provider_policy_status: PolicyStatus,
    wav_policy_status: PolicyStatus,
    wav_authorization_id: String,
    wav_hash: String,
    wav_bytes: u64,
    manifest_authorization_id: String,
    manifest_hash: String,
    manifest_bytes: u64,
    export_policy_status: PolicyStatus,
    export_authorization_id: String,
    midi_hash: String,
    midi_bytes: u64,
    midi_exact_items: u64,
    verification: VerificationChecks,
}

#[derive(Debug, Serialize)]
struct VerificationChecks {
    wav_decode_verified: bool,
    replay_verified: bool,
    reopen_verified: bool,
}

#[derive(Debug, Serialize)]
struct ProjectRecoveryEvidence {
    schema_version: u32,
    package_format_version: u32,
    project_id: String,
    project_revision: u64,
    project_tree_hash: String,
    command_groups: u64,
    collected_assets: u64,
    package_hash: String,
    package_bytes: u64,
    deterministic_reexport: bool,
    imported_replay_verified: bool,
    reopened_replay_verified: bool,
    imported_asset_bytes_verified: u64,
}

#[derive(Debug)]
struct CasSink<'a> {
    store: &'a FsAssetStore,
}

impl DerivedAssetSink for CasSink<'_> {
    fn put(
        &mut self,
        media_kind: &MediaKind,
        bytes: &mut dyn Read,
    ) -> Result<ProviderOutputArtifact, ContractError> {
        let stored = self.store.put(bytes)?;
        Ok(ProviderOutputArtifact {
            content_hash: stored.content_hash,
            byte_length: stored.byte_length,
            media_kind: media_kind.clone(),
        })
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("amp-cli: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args_os().skip(1);
    let command = arguments.next();
    let work_dir = arguments.next();
    if work_dir.is_none() || arguments.next().is_some() {
        return Err(
            "usage: amp-cli <smoke|graph-smoke|project-recovery-smoke|interchange-smoke> <work-directory>".into(),
        );
    }
    let work_dir = PathBuf::from(work_dir.ok_or("missing work directory")?);
    match command.as_deref() {
        Some(value) if value == std::ffi::OsStr::new("smoke") => run_smoke(&work_dir),
        Some(value) if value == std::ffi::OsStr::new("graph-smoke") => {
            graph_smoke::run_graph_smoke(&work_dir)
        }
        Some(value) if value == std::ffi::OsStr::new("project-recovery-smoke") => {
            run_project_recovery_smoke(&work_dir)
        }
        Some(value) if value == std::ffi::OsStr::new("interchange-smoke") => {
            interchange_smoke::run_interchange_smoke(&work_dir)
        }
        _ => {
            Err("usage: amp-cli <smoke|graph-smoke|project-recovery-smoke|interchange-smoke> <work-directory>".into())
        }
    }
}

fn run_project_recovery_smoke(work_dir: &Path) -> Result<(), Box<dyn Error>> {
    let output_dir = work_dir.join("output");
    fs::create_dir_all(&output_dir)?;
    let source_assets = FsAssetStore::new(work_dir.join("source-cas"))?;
    let source_put = ingest_source(&source_assets)?;
    let fixture = project_fixture(source_put.content_hash, source_put.byte_length)?;
    validate_fixture(&fixture)?;
    let durable = exercise_repository(work_dir, &fixture)?;
    let source = SqliteProjectRepository::open(work_dir.join("foundation.sqlite3"))?;
    let limits = PortablePackageLimits::default();
    let mut package_bytes = Vec::new();
    let manifest = write_collected_package(
        &source,
        fixture.state.project_id,
        &source_assets,
        &mut package_bytes,
        limits,
    )?;
    let mut repeated_bytes = Vec::new();
    let repeated_manifest = write_collected_package(
        &source,
        fixture.state.project_id,
        &source_assets,
        &mut repeated_bytes,
        limits,
    )?;
    if manifest != repeated_manifest || package_bytes != repeated_bytes {
        return Err("collected package export is not deterministic".into());
    }
    let package_path = output_dir.join("portable-project-v1.amp-project");
    fs::write(&package_path, &package_bytes)?;

    let imported_assets = FsAssetStore::new(work_dir.join("imported-cas"))?;
    let imported_repository = SqliteProjectRepository::open(work_dir.join("imported.sqlite3"))?;
    let imported = import_collected_package(
        &imported_repository,
        &imported_assets,
        &mut Cursor::new(&package_bytes),
        limits,
    )?;
    if imported != durable.snapshot {
        return Err("portable package import differs from source snapshot".into());
    }
    imported_repository.verify_all()?;
    let imported_replay_verified =
        imported_repository.replay(fixture.state.project_id)? == durable.snapshot;
    let command_groups = imported_repository.group_count(fixture.state.project_id)?;
    if !imported_replay_verified || command_groups != durable.persisted_command_groups {
        return Err("portable package command-log replay differs from source".into());
    }
    let imported_asset_bytes_verified = imported_assets.verify(source_put.content_hash)?;
    if imported_asset_bytes_verified != source_put.byte_length {
        return Err("portable package imported asset differs from source".into());
    }
    let mut reexported_bytes = Vec::new();
    write_collected_package(
        &imported_repository,
        fixture.state.project_id,
        &imported_assets,
        &mut reexported_bytes,
        limits,
    )?;
    let deterministic_reexport = reexported_bytes == package_bytes;
    if !deterministic_reexport {
        return Err("imported package does not reproduce exact package bytes".into());
    }
    drop(imported_repository);
    let reopened = SqliteProjectRepository::open(work_dir.join("imported.sqlite3"))?;
    reopened.verify_all()?;
    let reopened_replay_verified = reopened.replay(fixture.state.project_id)? == durable.snapshot;
    if !reopened_replay_verified {
        return Err("reopened imported project differs from source".into());
    }

    let evidence = ProjectRecoveryEvidence {
        schema_version: 1,
        package_format_version: manifest.format_version,
        project_id: manifest.project_id.to_string(),
        project_revision: manifest.revision,
        project_tree_hash: manifest.project_tree_hash.to_string(),
        command_groups,
        collected_assets: u64::try_from(manifest.assets.len())?,
        package_hash: Sha256Digest::of_bytes(&package_bytes).to_string(),
        package_bytes: u64::try_from(package_bytes.len())?,
        deterministic_reexport,
        imported_replay_verified,
        reopened_replay_verified,
        imported_asset_bytes_verified,
    };
    let evidence_path = output_dir.join("project-recovery-evidence.json");
    fs::write(&evidence_path, serde_json::to_vec_pretty(&evidence)?)?;
    println!("Portable project recovery smoke path passed");
    println!("evidence={}", evidence_path.display());
    println!("package={}", package_path.display());
    Ok(())
}

fn run_smoke(work_dir: &Path) -> Result<(), Box<dyn Error>> {
    let output_dir = work_dir.join("output");
    fs::create_dir_all(&output_dir)?;
    let asset_store = FsAssetStore::new(work_dir.join("cas"))?;
    let source_put = ingest_source(&asset_store)?;
    let fixture = project_fixture(source_put.content_hash, source_put.byte_length)?;
    validate_fixture(&fixture)?;
    let durable = exercise_repository(work_dir, &fixture)?;

    let policy_engine = R0RightsPolicyEngine::new();
    let provider_decision = evaluate_policy(
        &policy_engine,
        &durable.snapshot,
        &fixture,
        RightAction::ProviderProcess,
    )?;
    ensure_allowed(provider_decision.status, "provider policy")?;
    let provider = execute_mock_provider(
        &asset_store,
        source_put.content_hash,
        provider_decision.decision_id,
    )?;
    let wav = export_wav(
        &output_dir,
        &durable.snapshot,
        &fixture,
        policy_engine.clone(),
    )?;
    let export = export_midi(&output_dir, &durable.snapshot, &fixture, policy_engine)?;

    let evidence = SmokeEvidence {
        schema_version: 1,
        project_id: durable.snapshot.state.project_id.to_string(),
        project_revision: durable.snapshot.revision,
        project_tree_hash: durable.snapshot.project_tree_hash.to_string(),
        persisted_command_groups: durable.persisted_command_groups,
        sqlite_version: SqliteProjectRepository::sqlite_version().to_owned(),
        source_asset_hash: source_put.content_hash.to_string(),
        mock_output_hash: provider.output_hash.to_string(),
        mock_output_bytes: provider.output_bytes,
        provider_network_used: provider.network_used,
        provider_policy_status: provider_decision.status,
        wav_policy_status: wav.policy_status,
        wav_authorization_id: wav.authorization_id.to_string(),
        wav_hash: wav.wav_hash.to_string(),
        wav_bytes: wav.wav_bytes,
        manifest_authorization_id: wav.manifest_authorization_id.to_string(),
        manifest_hash: wav.manifest_hash.to_string(),
        manifest_bytes: wav.manifest_bytes,
        export_policy_status: export.policy_status,
        export_authorization_id: export.authorization_id.to_string(),
        midi_hash: export.midi_hash.to_string(),
        midi_bytes: export.midi_bytes,
        midi_exact_items: export.exact_items,
        verification: VerificationChecks {
            wav_decode_verified: wav.decode_verified,
            replay_verified: durable.replay_verified,
            reopen_verified: durable.reopen_verified,
        },
    };
    let evidence_path = output_dir.join("foundation-evidence.json");
    fs::write(&evidence_path, serde_json::to_vec_pretty(&evidence)?)?;
    println!("Foundation smoke path passed");
    println!("evidence={}", evidence_path.display());
    println!("wav={}", wav.wav_path.display());
    println!("manifest={}", wav.manifest_path.display());
    println!("midi={}", export.midi_path.display());
    Ok(())
}

fn ingest_source(asset_store: &FsAssetStore) -> Result<AssetPutResult, Box<dyn Error>> {
    let source_put = asset_store.put(&mut Cursor::new(silent_wav(SOURCE_FRAMES)))?;
    if asset_store.verify(source_put.content_hash)? != source_put.byte_length {
        return Err("source CAS verification length mismatch".into());
    }
    Ok(source_put)
}

fn validate_fixture(fixture: &Fixture) -> Result<(), Box<dyn Error>> {
    let family = fixture
        .state
        .prompt_families
        .get(&fixture.prompt_family_id)
        .ok_or("prompt family missing from fixture")?;
    let recipe = fixture
        .state
        .recipes
        .get(&fixture.recipe_id)
        .ok_or("recipe missing from fixture")?;
    validate_prompt_family(family)?;
    validate_recipe(family, recipe)?;
    Ok(())
}

#[derive(Debug)]
struct DurableEvidence {
    snapshot: ProjectSnapshot,
    persisted_command_groups: u64,
    replay_verified: bool,
    reopen_verified: bool,
}

fn exercise_repository(
    work_dir: &Path,
    fixture: &Fixture,
) -> Result<DurableEvidence, Box<dyn Error>> {
    let database_path = work_dir.join("foundation.sqlite3");
    let repository = SqliteProjectRepository::open(&database_path)?;
    repository.create(&fixture.state)?;
    let initial = repository.load(fixture.state.project_id)?;
    let edit_group_id = CommandGroupId::new_v7();
    let edited = repository.apply(&gain_edit(fixture, &initial, edit_group_id)?)?;
    let undone = repository.undo(&history_request(fixture, edit_group_id, &edited))?;
    let redone = repository.redo(&history_request(fixture, edit_group_id, &undone))?;
    let snapshot = repository.load(fixture.state.project_id)?;
    if snapshot.revision != redone.revision
        || snapshot.project_tree_hash != redone.project_tree_hash
    {
        return Err("redo result does not match materialized state".into());
    }
    let replay_verified = repository.replay(fixture.state.project_id)? == snapshot;
    let persisted_command_groups = repository.group_count(fixture.state.project_id)?;
    if !replay_verified || persisted_command_groups != 3 {
        return Err("append-only replay invariant failed".into());
    }
    drop(repository);
    let reopen_verified =
        SqliteProjectRepository::open(database_path)?.load(fixture.state.project_id)? == snapshot;
    if !reopen_verified {
        return Err("reopened project differs from durable state".into());
    }
    Ok(DurableEvidence {
        snapshot,
        persisted_command_groups,
        replay_verified,
        reopen_verified,
    })
}

fn gain_edit(
    fixture: &Fixture,
    initial: &ProjectSnapshot,
    group_id: CommandGroupId,
) -> Result<CommandGroup, ContractError> {
    Ok(CommandGroup {
        schema_version: 1,
        group_id,
        project_id: initial.state.project_id,
        actor_id: fixture.actor_id,
        trace_id: TraceId::new_v7(),
        expected_revision: initial.revision,
        expected_tree_hash: initial.project_tree_hash,
        kind: CommandGroupKind::User,
        commands: vec![ProjectCommand::SetClipGain {
            sequence_id: fixture.sequence_id,
            track_id: fixture.track_id,
            clip_id: fixture.clip_id,
            gain_millidb: GainMilliDb::new(-3_000)?,
        }],
    })
}

fn history_request(
    fixture: &Fixture,
    original_group_id: CommandGroupId,
    base: &amp_types::CommandResult,
) -> HistoryCommandRequest {
    HistoryCommandRequest {
        group_id: CommandGroupId::new_v7(),
        original_group_id,
        project_id: fixture.state.project_id,
        actor_id: fixture.actor_id,
        trace_id: TraceId::new_v7(),
        expected_revision: base.revision,
        expected_tree_hash: base.project_tree_hash,
    }
}

fn evaluate_policy(
    engine: &R0RightsPolicyEngine,
    snapshot: &ProjectSnapshot,
    fixture: &Fixture,
    action: RightAction,
) -> Result<PolicyDecision, ContractError> {
    engine.evaluate(
        &snapshot.state,
        &PolicyRequest {
            project_id: snapshot.state.project_id,
            project_tree_hash: snapshot.project_tree_hash,
            action,
            mode: ExportMode::PrivateExperiment,
            territory: text("worldwide")?,
            evaluated_at: SystemClock.now()?,
            requestor_id: fixture.actor_id,
            trace_id: TraceId::new_v7(),
            contributing_asset_ids: BTreeSet::from([fixture.asset_id]),
            rights_record_versions: fixture.rights_record_versions.clone(),
        },
    )
}

#[derive(Debug)]
struct ProviderEvidence {
    output_hash: Sha256Digest,
    output_bytes: u64,
    network_used: bool,
}

fn execute_mock_provider(
    asset_store: &FsAssetStore,
    source_hash: Sha256Digest,
    policy_decision_id: amp_types::PolicyDecisionId,
) -> Result<ProviderEvidence, Box<dyn Error>> {
    let provider = LocalMockProvider::new()?;
    let descriptor = provider.descriptor();
    let request = ProviderExecutionRequest {
        job_id: AiJobId::new_v7(),
        trace_id: TraceId::new_v7(),
        provider_id: descriptor.provider_id.clone(),
        provider_version: descriptor.version.clone(),
        provider_descriptor_hash: provider.descriptor_hash(),
        capability: CapabilityId::LocalMockTransform,
        provider_payload_hash: Sha256Digest::of_bytes(b"foundation-smoke-v1"),
        input_hashes: vec![source_hash],
        policy_decision_id,
        credential_reference: None,
        network_allowed: false,
        allowed_egress_destinations: BTreeSet::new(),
        seed: 42,
    };
    let result = provider.execute(&request, &mut CasSink { store: asset_store })?;
    if result.network_used || result.outputs.len() != 1 {
        return Err("local provider violated its offline output contract".into());
    }
    let output = result
        .outputs
        .first()
        .ok_or("local provider did not return an output")?;
    if asset_store.verify(output.content_hash)? != output.byte_length {
        return Err("provider output CAS verification length mismatch".into());
    }
    Ok(ProviderEvidence {
        output_hash: output.content_hash,
        output_bytes: output.byte_length,
        network_used: result.network_used,
    })
}

#[derive(Debug)]
struct WavEvidence {
    policy_status: PolicyStatus,
    authorization_id: ExportAuthorizationId,
    wav_hash: Sha256Digest,
    wav_bytes: u64,
    manifest_authorization_id: ExportAuthorizationId,
    manifest_hash: Sha256Digest,
    manifest_bytes: u64,
    decode_verified: bool,
    wav_path: PathBuf,
    manifest_path: PathBuf,
}

fn export_wav(
    output_dir: &Path,
    snapshot: &ProjectSnapshot,
    fixture: &Fixture,
    policy_engine: R0RightsPolicyEngine,
) -> Result<WavEvidence, Box<dyn Error>> {
    let spec = wav_export_spec(fixture.track_id)?;
    let decision = evaluate_policy(&policy_engine, snapshot, fixture, RightAction::ExportMaster)?;
    ensure_allowed(decision.status, "WAV export policy")?;
    let mut staged = Vec::new();
    let wav_hash =
        WavFileWriter.write(&spec, &mut ConformanceAudioSource::default(), &mut staged)?;
    verify_wav(wav_hash, &staged)?;
    let service = AuthorizedExportService::new(policy_engine);
    let authorization = service.authorize(&snapshot.state, &spec, &decision)?;
    let manifest_authorization = service.authorize(&snapshot.state, &spec, &decision)?;
    let manifest =
        ExportManifestService::new(text(env!("CARGO_PKG_VERSION"))?)?.build(ManifestRequest {
            project: &snapshot.state,
            spec: &spec,
            decision: &decision,
            authorization: &manifest_authorization,
            artifact_hashes: &[wav_hash],
            claims: BTreeMap::from([(
                text("render_profile")?,
                CanonicalValue::Text(text("float32-riff-v1")?),
            )]),
            limitations: vec![text(
                "Conformance audio source; not a graph-connected multitrack master",
            )?],
        })?;
    let manifest_hash = export_manifest_hash(&manifest)?;
    let manifest_bytes = canonical_json(&manifest)?;
    let wav_path = output_dir.join("foundation.wav");
    let wav_bytes = service.publish(
        &snapshot.state,
        &spec,
        &authorization,
        &mut Cursor::new(staged),
        &mut File::create(&wav_path)?,
    )?;
    let manifest_path = output_dir.join("foundation.wav.manifest.json");
    let published_manifest_bytes = service.publish(
        &snapshot.state,
        &spec,
        &manifest_authorization,
        &mut Cursor::new(manifest_bytes),
        &mut File::create(&manifest_path)?,
    )?;
    Ok(WavEvidence {
        policy_status: decision.status,
        authorization_id: authorization.authorization_id,
        wav_hash,
        wav_bytes,
        manifest_authorization_id: manifest_authorization.authorization_id,
        manifest_hash,
        manifest_bytes: published_manifest_bytes,
        decode_verified: true,
        wav_path,
        manifest_path,
    })
}

#[derive(Debug, Default)]
struct ConformanceAudioSource {
    position: u32,
}

impl AudioFrameSource for ConformanceAudioSource {
    fn next_block(&mut self, max_frames: u32) -> Result<DecodedAudioBlock, ContractError> {
        const SIGNAL: [f32; 8] = [0.0, 0.125, 0.25, 0.125, 0.0, -0.125, -0.25, -0.125];
        let remaining = SOURCE_FRAMES.checked_sub(self.position).ok_or_else(|| {
            ContractError::new(amp_types::ErrorCode::MediaDecode, "cli.wav.position", false)
        })?;
        let frames = remaining.min(max_frames);
        let mut mono = Vec::with_capacity(frames as usize);
        for offset in 0..frames {
            let index = usize::try_from((self.position + offset) % 8).map_err(|_| {
                ContractError::new(
                    amp_types::ErrorCode::NumericOverflow,
                    "cli.wav.signal",
                    false,
                )
            })?;
            mono.push(SIGNAL[index]);
        }
        let first_frame = u64::from(self.position);
        self.position += frames;
        Ok(DecodedAudioBlock {
            first_frame,
            frames,
            channels: 1,
            planar_float32: vec![mono],
            end_of_stream: self.position == SOURCE_FRAMES,
        })
    }
}

fn verify_wav(hash: Sha256Digest, bytes: &[u8]) -> Result<(), Box<dyn Error>> {
    let decoder = WavDecoder;
    let probe = decoder.probe(hash, &mut Cursor::new(bytes))?;
    if probe.audio_properties.channels != 1
        || probe.audio_properties.sample_rate.get() != SAMPLE_RATE
        || probe.audio_properties.frame_count.0 != u64::from(SOURCE_FRAMES)
    {
        return Err("WAV probe did not reproduce the staged render profile".into());
    }
    let mut session = decoder.open(hash, Box::new(Cursor::new(bytes.to_vec())))?;
    let mut expected_frame = 0_u64;
    loop {
        let block = session.decode(113)?;
        if block.first_frame != expected_frame || block.channels != 1 {
            return Err("WAV decoder returned a discontinuous block".into());
        }
        expected_frame = expected_frame
            .checked_add(u64::from(block.frames))
            .ok_or("WAV decoded frame count overflow")?;
        if block.end_of_stream {
            break;
        }
    }
    if expected_frame != u64::from(SOURCE_FRAMES) {
        return Err("WAV decoder did not return the expected frame count".into());
    }
    Ok(())
}

fn wav_export_spec(track_id: TrackId) -> Result<ExportSpec, ContractError> {
    Ok(ExportSpec {
        format: ExportFormat::WavMaster,
        mode: ExportMode::PrivateExperiment,
        range_start: SamplePosition(0),
        duration: SampleDuration(u64::from(SOURCE_FRAMES)),
        selected_track_ids: vec![track_id],
        sample_rate: SampleRate::new(SAMPLE_RATE)?,
        channel_layout: ChannelLayout::Mono,
        bit_depth: BitDepth::Float32,
        render_block_frames: 128,
        dither: DitherMode::None,
        clipping_policy: ClippingPolicy::Fail,
        purpose: text("Foundation WAV adapter conformance")?,
        recipient: None,
        deterministic_seed: 42,
    })
}

#[derive(Debug)]
struct ExportEvidence {
    policy_status: PolicyStatus,
    authorization_id: ExportAuthorizationId,
    midi_hash: Sha256Digest,
    midi_bytes: u64,
    exact_items: u64,
    midi_path: PathBuf,
}

fn export_midi(
    output_dir: &Path,
    snapshot: &ProjectSnapshot,
    fixture: &Fixture,
    policy_engine: R0RightsPolicyEngine,
) -> Result<ExportEvidence, Box<dyn Error>> {
    let spec = midi_export_spec(fixture.track_id)?;
    let decision = evaluate_policy(&policy_engine, snapshot, fixture, RightAction::ExportMidi)?;
    ensure_allowed(decision.status, "export policy")?;
    let adapter = MidiSkeletonAdapter::new(MidiSkeletonSpec::default())?;
    let selection = midi_skeleton_selection()?;
    let mut staged = Vec::new();
    let report = adapter.write_validated(&snapshot.state, &spec, &selection, &mut staged)?;
    report.validate_complete(&selection)?;
    let midi_hash = Sha256Digest::of_bytes(&staged);
    let service = AuthorizedExportService::new(policy_engine);
    let authorization = service.authorize(&snapshot.state, &spec, &decision)?;
    let midi_path = output_dir.join("foundation.mid");
    let midi_bytes = service.publish(
        &snapshot.state,
        &spec,
        &authorization,
        &mut Cursor::new(staged),
        &mut File::create(&midi_path)?,
    )?;
    Ok(ExportEvidence {
        policy_status: decision.status,
        authorization_id: authorization.authorization_id,
        midi_hash,
        midi_bytes,
        exact_items: report.summary.exact,
        midi_path,
    })
}

fn midi_export_spec(track_id: TrackId) -> Result<ExportSpec, ContractError> {
    Ok(ExportSpec {
        format: ExportFormat::MidiType1Skeleton,
        mode: ExportMode::PrivateExperiment,
        range_start: SamplePosition(0),
        duration: SampleDuration(u64::from(SOURCE_FRAMES)),
        selected_track_ids: vec![track_id],
        sample_rate: SampleRate::new(SAMPLE_RATE)?,
        channel_layout: ChannelLayout::Mono,
        bit_depth: BitDepth::Pcm24,
        render_block_frames: 128,
        dither: DitherMode::None,
        clipping_policy: ClippingPolicy::Fail,
        purpose: text("Foundation headless conformance")?,
        recipient: None,
        deterministic_seed: 42,
    })
}

fn ensure_allowed(status: PolicyStatus, label: &str) -> Result<(), Box<dyn Error>> {
    if matches!(
        status,
        PolicyStatus::Allow | PolicyStatus::AllowWithObligations
    ) {
        Ok(())
    } else {
        Err(format!("{label} did not allow the operation: {status:?}").into())
    }
}

#[derive(Debug)]
struct Fixture {
    state: ProjectState,
    actor_id: ActorId,
    asset_id: AssetId,
    sequence_id: SequenceId,
    track_id: TrackId,
    clip_id: ClipId,
    prompt_family_id: PromptFamilyId,
    recipe_id: RecipeId,
    rights_record_versions: BTreeSet<(RightsRecordId, u32)>,
}

#[derive(Clone, Copy, Debug)]
struct FixtureIds {
    asset: AssetId,
    sequence: SequenceId,
    track: TrackId,
    clip: ClipId,
    prompt_family: PromptFamilyId,
    prompt_revision: PromptRevisionId,
    recipe: RecipeId,
    composition_record: RightsRecordId,
    recording_record: RightsRecordId,
}

impl FixtureIds {
    fn new() -> Self {
        Self {
            asset: AssetId::new_v7(),
            sequence: SequenceId::new_v7(),
            track: TrackId::new_v7(),
            clip: ClipId::new_v7(),
            prompt_family: PromptFamilyId::new_v7(),
            prompt_revision: PromptRevisionId::new_v7(),
            recipe: RecipeId::new_v7(),
            composition_record: RightsRecordId::new_v7(),
            recording_record: RightsRecordId::new_v7(),
        }
    }
}

fn project_fixture(content_hash: Sha256Digest, byte_length: u64) -> Result<Fixture, ContractError> {
    let actor_id = ActorId::new_v7();
    let ids = FixtureIds::new();
    let (prompt_family, recipe) = prompt_and_recipe(ids, actor_id)?;
    let (asset, sequence) = asset_and_sequence(ids, content_hash, byte_length)?;
    let composition = rights_record(
        ids.composition_record,
        ids.asset,
        content_hash,
        RightType::Composition,
        actor_id,
    )?;
    let recording = rights_record(
        ids.recording_record,
        ids.asset,
        content_hash,
        RightType::Recording,
        actor_id,
    )?;
    let rights_record_versions =
        BTreeSet::from([(ids.composition_record, 1), (ids.recording_record, 1)]);

    Ok(Fixture {
        state: ProjectState {
            schema_version: 1,
            project_id: ProjectId::new_v7(),
            name: text("Foundation headless conformance")?,
            sample_rate: SampleRate::new(SAMPLE_RATE)?,
            sequence_order: vec![ids.sequence],
            sequences: BTreeMap::from([(ids.sequence, sequence)]),
            assets: BTreeMap::from([(ids.asset, asset)]),
            prompt_families: BTreeMap::from([(ids.prompt_family, prompt_family)]),
            recipes: BTreeMap::from([(ids.recipe, recipe)]),
            generations: BTreeMap::new(),
            rights_records: BTreeMap::from([
                (ids.composition_record, BTreeMap::from([(1, composition)])),
                (ids.recording_record, BTreeMap::from([(1, recording)])),
            ]),
            provenance_nodes: BTreeMap::new(),
            opaque_extensions: BTreeMap::new(),
        },
        actor_id,
        asset_id: ids.asset,
        sequence_id: ids.sequence,
        track_id: ids.track,
        clip_id: ids.clip,
        prompt_family_id: ids.prompt_family,
        recipe_id: ids.recipe,
        rights_record_versions,
    })
}

fn prompt_and_recipe(
    ids: FixtureIds,
    actor_id: ActorId,
) -> Result<(PromptFamily, Recipe), ContractError> {
    let revision = PromptRevision {
        revision_id: ids.prompt_revision,
        family_id: ids.prompt_family,
        parent_revision_id: None,
        positive: text("Apply the deterministic local mock transform")?,
        negative: text("Do not use a network")?,
        structured: CanonicalValue::Object(BTreeMap::new()),
        variables: BTreeMap::from([(
            text("amount")?,
            PromptVariable {
                value_type: VariableType::Integer,
                default_value: Some(CanonicalValue::Integer(1)),
                allowed_values: vec![CanonicalValue::Integer(1), CanonicalValue::Integer(2)],
                required: true,
            },
        )]),
        created_by: actor_id,
    };
    let family = PromptFamily {
        family_id: ids.prompt_family,
        name: text("Local mock transform")?,
        revision_order: vec![ids.prompt_revision],
        revisions: BTreeMap::from([(ids.prompt_revision, revision)]),
    };
    let recipe = Recipe {
        recipe_id: ids.recipe,
        revision: 1,
        task: CapabilityId::LocalMockTransform,
        prompt_revision_id: ids.prompt_revision,
        resolved_variables: BTreeMap::from([(text("amount")?, CanonicalValue::Integer(1))]),
        input_asset_ids: vec![ids.asset],
        selector: ProviderSelector::Automatic {
            profile: RoutingProfile::Private,
        },
        constraints: RecipeConstraints {
            bpm_milli: Some(120_000),
            key: Some(text("C major")?),
            duration: SampleDuration(u64::from(SOURCE_FRAMES)),
            sample_rate: SampleRate::new(SAMPLE_RATE)?,
            channels: 1,
            preservation_locks: BTreeSet::from([PreservationLock::Timing]),
            target_traits: BTreeSet::new(),
        },
        seed: 42,
        policy_ref: text("amp.r0-rights:1")?,
        evaluation_profile: text("foundation-conformance")?,
        created_by: actor_id,
    };
    Ok((family, recipe))
}

fn asset_and_sequence(
    ids: FixtureIds,
    content_hash: Sha256Digest,
    byte_length: u64,
) -> Result<(Asset, Sequence), ContractError> {
    let asset = Asset {
        asset_id: ids.asset,
        content_hash,
        byte_length,
        media_kind: MediaKind::Wav,
        audio_properties: Some(AudioProperties {
            sample_rate: SampleRate::new(SAMPLE_RATE)?,
            channels: 1,
            frame_count: FrameCount(u64::from(SOURCE_FRAMES)),
            channel_layout: ChannelLayout::Mono,
        }),
        source_metadata_hash: None,
        origin: AssetOrigin::Original,
    };
    let clip = Clip {
        clip_id: ids.clip,
        asset_id: ids.asset,
        timeline_start: SamplePosition(0),
        source_start: FrameCount(0),
        duration: SampleDuration(u64::from(SOURCE_FRAMES)),
        gain_millidb: GainMilliDb::UNITY,
        fade_in: None,
        fade_out: None,
        muted: false,
    };
    let track = Track {
        track_id: ids.track,
        name: text("Foundation audio")?,
        kind: TrackKind::Audio,
        clip_order: vec![ids.clip],
        clips: BTreeMap::from([(ids.clip, clip)]),
        gain_millidb: GainMilliDb::UNITY,
        muted: false,
        opaque_device_state: Vec::new(),
    };
    Ok((
        asset,
        Sequence {
            sequence_id: ids.sequence,
            name: text("Main")?,
            track_order: vec![ids.track],
            tracks: BTreeMap::from([(ids.track, track)]),
            crossfades: BTreeMap::new(),
        },
    ))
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
        grantor: text("Foundation fixture author")?,
        grantee: text("Foundation fixture operator")?,
        actions: BTreeSet::from([
            RightAction::PrivateEdit,
            RightAction::ProviderProcess,
            RightAction::Transform,
            RightAction::ExportMaster,
            RightAction::ExportMidi,
        ]),
        commercial_use: CommercialScope::NonCommercialOnly,
        territories: BTreeSet::from([text("worldwide")?]),
        effective_at: None,
        expires_at: None,
        attribution: Vec::new(),
        sublicensing_allowed: false,
        provider_restrictions: BTreeSet::new(),
        evidence: RightsEvidence {
            evidence_hash: Sha256Digest::of_bytes(b"foundation-reviewed-fixture-evidence-v1"),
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

fn silent_wav(frame_count: u32) -> Vec<u8> {
    let data_bytes = frame_count.saturating_mul(2);
    let riff_size = 36_u32.saturating_add(data_bytes);
    let mut bytes = Vec::with_capacity(44 + data_bytes as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&riff_size.to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    bytes.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    bytes.extend_from_slice(&2_u16.to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_bytes.to_le_bytes());
    bytes.resize(44 + data_bytes as usize, 0);
    bytes
}
