use std::{
    error::Error,
    fs::{self, File},
    io::Cursor,
    path::Path,
};

use amp_asset_store::FsAssetStore;
use amp_interchange::{
    MidiSkeletonAdapter, MidiSkeletonSpec, StemArtifact, StemDescriptor, aligned_stem_selection,
    consolidate_aligned_bwf_stems, dawproject_selection, export_dawproject, import_dawproject,
    midi_skeleton_selection, validate_type1_smf,
};
use amp_media_wav::{BwfFileWriter, BwfMetadata, validate_bwf_bytes};
use amp_rights_provenance::{AuthorizedExportService, R0RightsPolicyEngine};
use amp_types::{
    AudioFileWriter, AudioFrameSource, BitDepth, CanonicalText, ChannelLayout, ClippingPolicy,
    ContractError, DecodedAudioBlock, DitherMode, ErrorCode, ExportFormat, ExportMode, ExportSpec,
    PolicyStatus, ProjectSnapshot, RightAction, SampleDuration, SamplePosition, SampleRate,
    Sha256Digest, canonical_json,
};
use serde::Serialize;

use crate::{SAMPLE_RATE, SOURCE_FRAMES, evaluate_policy, ingest_source, project_fixture};

#[derive(Debug, Serialize)]
struct InterchangeSmokeEvidence {
    schema_version: u32,
    profile: &'static str,
    project_tree_hash: String,
    dawproject: DawprojectEvidence,
    midi: MidiEvidence,
    stems: StemEvidence,
    failure_corpus: FailureEvidence,
}

#[derive(Debug, Serialize)]
struct DawprojectEvidence {
    artifact_hash: String,
    bytes: u64,
    report_items: u64,
    exact_items: u64,
    approximated_items: u64,
    preserved_opaque_items: u64,
    deterministic_reexport: bool,
    canonical_round_trip: bool,
    rights_policy_status: PolicyStatus,
}

#[derive(Debug, Serialize)]
struct MidiEvidence {
    artifact_hash: String,
    bytes: u64,
    report_items: u64,
    exact_owned_profile_round_trip: bool,
    rights_policy_status: PolicyStatus,
}

#[derive(Debug, Serialize)]
struct StemEvidence {
    manifest_hash: String,
    stem_hashes: Vec<String>,
    report_items: u64,
    sample_aligned: bool,
    bwf_v2_validated: bool,
    rights_policy_status: PolicyStatus,
}

#[derive(Debug, Serialize)]
#[allow(clippy::struct_excessive_bools)]
struct FailureEvidence {
    corrupt_dawproject_rejected: bool,
    corrupt_midi_rejected: bool,
    corrupt_bwf_rejected: bool,
    misaligned_stem_rejected: bool,
}

#[derive(Debug)]
struct PatternSource {
    samples: Vec<f32>,
    position: usize,
}

impl AudioFrameSource for PatternSource {
    fn next_block(&mut self, max_frames: u32) -> Result<DecodedAudioBlock, ContractError> {
        let count = (self.samples.len() - self.position).min(max_frames as usize);
        let first_frame = u64::try_from(self.position)
            .map_err(|_| error(ErrorCode::NumericOverflow, "interchange.source.position"))?;
        let samples = self.samples[self.position..self.position + count].to_vec();
        self.position += count;
        Ok(DecodedAudioBlock {
            first_frame,
            frames: u32::try_from(count)
                .map_err(|_| error(ErrorCode::NumericOverflow, "interchange.source.frames"))?,
            channels: 1,
            planar_float32: vec![samples],
            end_of_stream: self.position == self.samples.len(),
        })
    }
}

#[allow(clippy::too_many_lines)]
pub(crate) fn run_interchange_smoke(work_dir: &Path) -> Result<(), Box<dyn Error>> {
    let output_dir = work_dir.join("output");
    fs::create_dir_all(&output_dir)?;
    let store = FsAssetStore::new(work_dir.join("cas"))?;
    let source = ingest_source(&store)?;
    let mut fixture = project_fixture(source.content_hash, source.byte_length)?;
    for versions in fixture.state.rights_records.values_mut() {
        for record in versions.values_mut() {
            record
                .actions
                .extend([RightAction::ExportDawProject, RightAction::ExportStems]);
        }
    }
    amp_domain::validate_project_state(&fixture.state)?;
    let project_tree_hash = fixture.state.tree_hash()?;
    let snapshot = ProjectSnapshot {
        revision: 0,
        project_tree_hash,
        state: fixture.state.clone(),
    };
    let policy = R0RightsPolicyEngine::new();
    let publication = AuthorizedExportService::new(policy.clone());

    let daw_spec = export_spec(&fixture, ExportFormat::DawProjectSkeleton)?;
    let daw_decision =
        evaluate_policy(&policy, &snapshot, &fixture, RightAction::ExportDawProject)?;
    require_allowed(daw_decision.status, "DAWproject")?;
    let daw_selection = dawproject_selection(&fixture.state)?;
    let daw = export_dawproject(&fixture.state, &store, &daw_selection)?;
    let repeated_daw = export_dawproject(&fixture.state, &store, &daw_selection)?;
    let deterministic_reexport = daw.bytes == repeated_daw.bytes;
    if !deterministic_reexport {
        return Err("DAWproject package changed across identical exports".into());
    }
    let imported_daw = import_dawproject(&daw.bytes, &daw_selection)?;
    let canonical_round_trip = imported_daw.project == fixture.state;
    if !canonical_round_trip {
        return Err("DAWproject AMP profile did not round-trip canonical project state".into());
    }
    let daw_authorization = publication.authorize(&fixture.state, &daw_spec, &daw_decision)?;
    let daw_path = output_dir.join("foundation-r0.dawproject");
    publication.publish(
        &fixture.state,
        &daw_spec,
        &daw_authorization,
        &mut Cursor::new(daw.bytes.clone()),
        &mut File::create(&daw_path)?,
    )?;
    fs::write(output_dir.join("project.xml"), &daw.project_xml)?;
    fs::write(output_dir.join("metadata.xml"), &daw.metadata_xml)?;
    fs::write(
        output_dir.join("dawproject-export-report.json"),
        serde_json::to_vec_pretty(&daw.report)?,
    )?;
    fs::write(
        output_dir.join("dawproject-import-report.json"),
        serde_json::to_vec_pretty(&imported_daw.report)?,
    )?;

    let midi_spec = export_spec(&fixture, ExportFormat::MidiType1Skeleton)?;
    let midi_decision = evaluate_policy(&policy, &snapshot, &fixture, RightAction::ExportMidi)?;
    require_allowed(midi_decision.status, "MIDI")?;
    let midi_adapter = MidiSkeletonAdapter::new(MidiSkeletonSpec::default())?;
    let midi_selection = midi_skeleton_selection()?;
    let mut midi_bytes = Vec::new();
    let midi_report = midi_adapter.write_validated(
        &fixture.state,
        &midi_spec,
        &midi_selection,
        &mut midi_bytes,
    )?;
    let midi_import = midi_adapter.import_validated(&midi_bytes, &midi_selection)?;
    let midi_round_trip = midi_import.spec == MidiSkeletonSpec::default();
    if !midi_round_trip {
        return Err("owned MIDI profile did not round-trip".into());
    }
    let midi_authorization = publication.authorize(&fixture.state, &midi_spec, &midi_decision)?;
    publication.publish(
        &fixture.state,
        &midi_spec,
        &midi_authorization,
        &mut Cursor::new(midi_bytes.clone()),
        &mut File::create(output_dir.join("foundation-r0.mid"))?,
    )?;
    fs::write(
        output_dir.join("midi-export-report.json"),
        serde_json::to_vec_pretty(&midi_report)?,
    )?;
    fs::write(
        output_dir.join("midi-import-report.json"),
        serde_json::to_vec_pretty(&midi_import.report)?,
    )?;

    let stem_spec = export_spec(&fixture, ExportFormat::WavStems)?;
    let stem_decision = evaluate_policy(&policy, &snapshot, &fixture, RightAction::ExportStems)?;
    require_allowed(stem_decision.status, "stems")?;
    let descriptors = vec![
        StemDescriptor {
            stem_id: text("foundation-harmonic")?,
            semantic_path: text("sequence/stems/foundation-harmonic")?,
            source_track_id: Some(fixture.track_id),
        },
        StemDescriptor {
            stem_id: text("foundation-transient")?,
            semantic_path: text("sequence/stems/foundation-transient")?,
            source_track_id: Some(fixture.track_id),
        },
    ];
    let stem_selection = aligned_stem_selection(&descriptors)?;
    let mut artifacts = Vec::new();
    for (index, descriptor) in descriptors.into_iter().enumerate() {
        let mut bytes = Vec::new();
        let metadata = BwfMetadata {
            description: format!("AMP aligned R0 stem {index}"),
            originator: "AI Music Platform".to_owned(),
            originator_reference: format!("foundation-r0-{index}"),
            origination_date: "2026-08-06".to_owned(),
            origination_time: "00:00:00".to_owned(),
            time_reference: 0,
            coding_history: "A=PCM,F=48000,W=24,M=mono,T=AMP\r\n".to_owned(),
        };
        BwfFileWriter::new(metadata)?.write(&stem_spec, &mut pattern_source(index), &mut bytes)?;
        validate_bwf_bytes(&bytes)?;
        fs::write(
            output_dir.join(format!("{}.wav", descriptor.stem_id)),
            &bytes,
        )?;
        artifacts.push(StemArtifact { descriptor, bytes });
    }
    let stem_package =
        consolidate_aligned_bwf_stems(&fixture.state, &stem_spec, &stem_selection, &artifacts)?;
    let stem_authorization = publication.authorize(&fixture.state, &stem_spec, &stem_decision)?;
    publication.publish(
        &fixture.state,
        &stem_spec,
        &stem_authorization,
        &mut Cursor::new(stem_package.manifest_json.clone()),
        &mut File::create(output_dir.join("aligned-stems.manifest.json"))?,
    )?;
    fs::write(
        output_dir.join("aligned-stems-report.json"),
        serde_json::to_vec_pretty(&stem_package.report)?,
    )?;

    let corrupt_dawproject_rejected = {
        let mut corrupt = daw.bytes.clone();
        corrupt[30] ^= 1;
        import_dawproject(&corrupt, &daw_selection).is_err()
    };
    let corrupt_midi_rejected = {
        let mut corrupt = midi_bytes.clone();
        let final_byte = corrupt.len() - 1;
        corrupt[final_byte] ^= 1;
        validate_type1_smf(&corrupt).is_err()
    };
    let corrupt_bwf_rejected = {
        let mut corrupt = artifacts[0].bytes.clone();
        corrupt[20 + 346] = 1;
        validate_bwf_bytes(&corrupt).is_err()
    };
    let misaligned_stem_rejected = {
        let mut misaligned = artifacts.clone();
        let mut shifted = Vec::new();
        let metadata = BwfMetadata {
            description: "misaligned rejection fixture".to_owned(),
            originator: "AI Music Platform".to_owned(),
            originator_reference: "misaligned".to_owned(),
            origination_date: "2026-08-06".to_owned(),
            origination_time: "00:00:00".to_owned(),
            time_reference: 1,
            coding_history: "A=PCM,F=48000,W=24,M=mono,T=AMP\r\n".to_owned(),
        };
        BwfFileWriter::new(metadata)?.write(&stem_spec, &mut pattern_source(0), &mut shifted)?;
        misaligned[0].bytes = shifted;
        consolidate_aligned_bwf_stems(&fixture.state, &stem_spec, &stem_selection, &misaligned)
            .is_err()
    };
    if !corrupt_dawproject_rejected
        || !corrupt_midi_rejected
        || !corrupt_bwf_rejected
        || !misaligned_stem_rejected
    {
        return Err("interchange failure corpus was not rejected".into());
    }

    let evidence = InterchangeSmokeEvidence {
        schema_version: 1,
        profile: "CD-010-06-supported-r0-interchange-v1",
        project_tree_hash: project_tree_hash.to_string(),
        dawproject: DawprojectEvidence {
            artifact_hash: daw.artifact_hash.to_string(),
            bytes: u64::try_from(daw.bytes.len())?,
            report_items: daw.report.selected_item_count,
            exact_items: daw.report.summary.exact,
            approximated_items: daw.report.summary.approximated,
            preserved_opaque_items: daw.report.summary.preserved_opaque,
            deterministic_reexport,
            canonical_round_trip,
            rights_policy_status: daw_decision.status,
        },
        midi: MidiEvidence {
            artifact_hash: Sha256Digest::of_bytes(&midi_bytes).to_string(),
            bytes: u64::try_from(midi_bytes.len())?,
            report_items: midi_report.selected_item_count,
            exact_owned_profile_round_trip: midi_round_trip,
            rights_policy_status: midi_decision.status,
        },
        stems: StemEvidence {
            manifest_hash: stem_package.manifest_hash.to_string(),
            stem_hashes: stem_package
                .stem_hashes
                .iter()
                .map(ToString::to_string)
                .collect(),
            report_items: stem_package.report.selected_item_count,
            sample_aligned: true,
            bwf_v2_validated: true,
            rights_policy_status: stem_decision.status,
        },
        failure_corpus: FailureEvidence {
            corrupt_dawproject_rejected,
            corrupt_midi_rejected,
            corrupt_bwf_rejected,
            misaligned_stem_rejected,
        },
    };
    let evidence_path = output_dir.join("interchange-evidence.json");
    fs::write(&evidence_path, serde_json::to_vec_pretty(&evidence)?)?;
    let canonical_evidence = canonical_json(&evidence)?;
    fs::write(
        output_dir.join("interchange-evidence.canonical.json"),
        canonical_evidence,
    )?;
    println!("Supported R0 interchange smoke passed");
    println!("evidence={}", evidence_path.display());
    Ok(())
}

fn export_spec(
    fixture: &crate::Fixture,
    format: ExportFormat,
) -> Result<ExportSpec, ContractError> {
    Ok(ExportSpec {
        format,
        mode: ExportMode::PrivateExperiment,
        range_start: SamplePosition(0),
        duration: SampleDuration(u64::from(SOURCE_FRAMES)),
        selected_track_ids: vec![fixture.track_id],
        sample_rate: SampleRate::new(SAMPLE_RATE)?,
        channel_layout: ChannelLayout::Mono,
        bit_depth: BitDepth::Pcm24,
        render_block_frames: 64,
        dither: DitherMode::None,
        clipping_policy: ClippingPolicy::Fail,
        purpose: text("CD-010-06 supported R0 interchange conformance")?,
        recipient: None,
        deterministic_seed: 42,
    })
}

fn pattern_source(index: usize) -> PatternSource {
    const HARMONIC: [f32; 16] = [
        -0.125, -0.109_375, -0.093_75, -0.078_125, -0.062_5, -0.046_875, -0.031_25, -0.015_625,
        0.0, 0.015_625, 0.031_25, 0.046_875, 0.062_5, 0.078_125, 0.093_75, 0.109_375,
    ];
    let samples = (0..SOURCE_FRAMES)
        .map(|frame| {
            let phase = frame % 16;
            if index == 0 {
                HARMONIC[phase as usize]
            } else if phase == 0 {
                0.5
            } else {
                0.0
            }
        })
        .collect();
    PatternSource {
        samples,
        position: 0,
    }
}

fn require_allowed(status: PolicyStatus, label: &str) -> Result<(), Box<dyn Error>> {
    if matches!(
        status,
        PolicyStatus::Allow | PolicyStatus::AllowWithObligations
    ) {
        Ok(())
    } else {
        Err(format!("{label} rights policy did not allow publication: {status:?}").into())
    }
}

fn text(value: impl AsRef<str>) -> Result<CanonicalText, ContractError> {
    CanonicalText::new(value)
}

fn error(code: ErrorCode, path: &'static str) -> ContractError {
    ContractError::new(code, path, false)
}
