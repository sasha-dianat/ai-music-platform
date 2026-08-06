use std::collections::{BTreeMap, BTreeSet};

use amp_media_wav::{BwfContainer, validate_bwf_bytes};
use amp_types::{
    AdapterIdentity, BitDepth, CanonicalText, ContractError, ErrorCode, ExportFormat, ExportSpec,
    FindingSeverity, FormatIdentity, InterchangeDisposition, InterchangeItem,
    InterchangeItemIdentity, InterchangeOperation, InterchangeReport, InterchangeReportId,
    InterchangeSelection, InterchangeStatus, InterchangeSummary, InterchangeValidation,
    ProjectState, Sha256Digest, TrackId, ValidatorFinding, ValidatorStatus, canonical_json,
};
use serde::{Deserialize, Serialize};

pub const ALIGNED_STEM_PROFILE: &str = "bwf-pcm24-aligned-stems-r0-v1";
const ADAPTER_ID: &str = "amp.aligned-bwf-stems";
const VALIDATOR_ID: &str = "amp.aligned-bwf-stems-validator";

/// Stable semantic identity for one consolidated stem.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct StemDescriptor {
    pub stem_id: CanonicalText,
    pub semantic_path: CanonicalText,
    pub source_track_id: Option<TrackId>,
}

/// One already-rendered BWF artifact to be consolidated and independently checked.
#[derive(Clone, Debug)]
pub struct StemArtifact {
    pub descriptor: StemDescriptor,
    pub bytes: Vec<u8>,
}

/// Deterministic manifest and loss report for a validated aligned set.
#[derive(Clone, Debug)]
pub struct AlignedStemPackage {
    pub manifest_json: Vec<u8>,
    pub manifest_hash: Sha256Digest,
    pub stem_hashes: Vec<Sha256Digest>,
    pub report: InterchangeReport,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct StemManifest {
    schema_version: u32,
    profile: CanonicalText,
    project_tree_hash: Sha256Digest,
    range_start_samples: i64,
    duration_frames: u64,
    sample_rate: u32,
    channels: u16,
    bit_depth: CanonicalText,
    render_profile: CanonicalText,
    stems: Vec<StemManifestEntry>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct StemManifestEntry {
    stem_id: CanonicalText,
    semantic_path: CanonicalText,
    source_track_id: Option<TrackId>,
    file_name: CanonicalText,
    content_hash: Sha256Digest,
    byte_length: u64,
    time_reference: u64,
    frame_count: u64,
    container: CanonicalText,
}

/// Constructs the independent selected identity set for a declared stem plan.
///
/// # Errors
///
/// Returns `InvalidSchema` when descriptors are empty, duplicated, unsorted, or path-unsafe.
pub fn aligned_stem_selection(
    descriptors: &[StemDescriptor],
) -> Result<InterchangeSelection, ContractError> {
    validate_descriptors(descriptors)?;
    let feature_id = CanonicalText::new("aligned_bwf_stem")?;
    Ok(InterchangeSelection {
        schema_version: 1,
        identities: descriptors
            .iter()
            .map(|descriptor| InterchangeItemIdentity {
                semantic_path: descriptor.semantic_path.clone(),
                feature_id: feature_id.clone(),
            })
            .collect(),
    })
}

/// Checks every BWF against one shared sample-alignment contract and emits a hash-bound manifest.
///
/// # Errors
///
/// Returns a typed error for profile/selection disagreement, malformed BWF, alignment mismatch,
/// duplicate content, noncanonical manifest output, or incomplete loss accounting.
#[allow(clippy::too_many_lines)]
pub fn consolidate_aligned_bwf_stems(
    project: &ProjectState,
    spec: &ExportSpec,
    selection: &InterchangeSelection,
    artifacts: &[StemArtifact],
) -> Result<AlignedStemPackage, ContractError> {
    if spec.format != ExportFormat::WavStems
        || spec.bit_depth != BitDepth::Pcm24
        || spec.range_start.0 < 0
        || spec.duration.0 == 0
    {
        return Err(unsupported("stems.profile"));
    }
    let descriptors = artifacts
        .iter()
        .map(|artifact| artifact.descriptor.clone())
        .collect::<Vec<_>>();
    validate_descriptors(&descriptors)?;
    if *selection != aligned_stem_selection(&descriptors)? {
        return Err(loss("stems.selection"));
    }
    let channels = spec.channel_layout.channel_count()?;
    let expected_time_reference =
        u64::try_from(spec.range_start.0).map_err(|_| invalid("stems.range_start"))?;
    let mut stem_hashes = Vec::with_capacity(artifacts.len());
    let mut entries = Vec::with_capacity(artifacts.len());
    for artifact in artifacts {
        let validation = validate_bwf_bytes(&artifact.bytes)?;
        if validation.properties.sample_rate != spec.sample_rate
            || validation.properties.channels != channels
            || validation.properties.frame_count.0 != spec.duration.0
            || validation.time_reference != expected_time_reference
        {
            return Err(integrity("stems.alignment"));
        }
        let hash = validation.content_hash;
        stem_hashes.push(hash);
        entries.push(StemManifestEntry {
            stem_id: artifact.descriptor.stem_id.clone(),
            semantic_path: artifact.descriptor.semantic_path.clone(),
            source_track_id: artifact.descriptor.source_track_id,
            file_name: CanonicalText::new(format!("{}.wav", artifact.descriptor.stem_id))?,
            content_hash: hash,
            byte_length: u64::try_from(artifact.bytes.len())
                .map_err(|_| overflow("stems.byte_length"))?,
            time_reference: validation.time_reference,
            frame_count: validation.properties.frame_count.0,
            container: CanonicalText::new(match validation.container {
                BwfContainer::Riff => "RIFF/BWF-v2",
                BwfContainer::Rf64 => "RF64/BWF-v2",
            })?,
        });
    }
    if stem_hashes.iter().copied().collect::<BTreeSet<_>>().len() != stem_hashes.len() {
        return Err(invalid("stems.duplicate_content"));
    }
    let manifest = StemManifest {
        schema_version: 1,
        profile: CanonicalText::new(ALIGNED_STEM_PROFILE)?,
        project_tree_hash: project
            .tree_hash()
            .map_err(|_| integrity("stems.project_hash"))?,
        range_start_samples: spec.range_start.0,
        duration_frames: spec.duration.0,
        sample_rate: spec.sample_rate.get(),
        channels,
        bit_depth: CanonicalText::new("pcm24")?,
        render_profile: CanonicalText::new("native-graph-to-bwf-v2-r0-v1")?,
        stems: entries,
    };
    let manifest_json = canonical_json(&manifest).map_err(|_| invalid("stems.manifest"))?;
    let decoded: StemManifest = amp_types::decode_canonical(&manifest_json)
        .map_err(|_| invalid("stems.manifest.canonical"))?;
    if decoded != manifest {
        return Err(integrity("stems.manifest.round_trip"));
    }
    let manifest_hash = Sha256Digest::of_bytes(&manifest_json);
    let mut output_hashes = stem_hashes.clone();
    output_hashes.push(manifest_hash);
    let validated_artifact_hashes = output_hashes.iter().copied().collect::<BTreeSet<_>>();
    if validated_artifact_hashes.len() != output_hashes.len() {
        return Err(invalid("stems.output_hashes"));
    }
    let items = descriptors
        .iter()
        .zip(stem_hashes.iter())
        .map(|(descriptor, hash)| {
            Ok(InterchangeItem {
                semantic_path: descriptor.semantic_path.clone(),
                feature_id: CanonicalText::new("aligned_bwf_stem")?,
                disposition: InterchangeDisposition::Exact,
                reason_code: CanonicalText::new("SAMPLE_ALIGNED_BWF_PCM24")?,
                severity: FindingSeverity::Info,
                target_refs: vec![CanonicalText::new(format!("{}.wav", descriptor.stem_id))?],
                details: BTreeMap::new(),
                opaque_asset_hash: Some(*hash),
            })
        })
        .collect::<Result<Vec<_>, ContractError>>()?;
    let report = InterchangeReport {
        report_id: InterchangeReportId::new_v7(),
        schema_version: 1,
        operation: InterchangeOperation::Export,
        status: InterchangeStatus::Succeeded,
        format: FormatIdentity {
            format_id: CanonicalText::new("bwf-stems")?,
            specification_version: CanonicalText::new("EBU-Tech-3285-v2")?,
        },
        adapter: identity(ADAPTER_ID)?,
        source_tree_hash: Some(manifest.project_tree_hash),
        source_artifact_hashes: BTreeSet::new(),
        target_profile: CanonicalText::new(ALIGNED_STEM_PROFILE)?,
        selected_item_count: u64::try_from(items.len())
            .map_err(|_| overflow("stems.item_count"))?,
        selection_hash: selection
            .selection_hash()
            .map_err(|_| loss("stems.selection_hash"))?,
        summary: InterchangeSummary {
            exact: u64::try_from(items.len()).map_err(|_| overflow("stems.summary"))?,
            ..InterchangeSummary::default()
        },
        items,
        validator_findings: vec![ValidatorFinding {
            validator_id: CanonicalText::new(VALIDATOR_ID)?,
            validator_version: CanonicalText::new("1")?,
            code: CanonicalText::new("ALIGNED_BWF_STEM_SET_VALID")?,
            severity: FindingSeverity::Info,
            semantic_path: None,
            details: BTreeMap::new(),
        }],
        output_artifact_hashes: output_hashes,
        validation: Some(InterchangeValidation {
            validator: identity(VALIDATOR_ID)?,
            status: ValidatorStatus::Passed,
            validated_artifact_hashes,
        }),
    };
    report.validate_complete(selection)?;
    Ok(AlignedStemPackage {
        manifest_json,
        manifest_hash,
        stem_hashes,
        report,
    })
}

fn validate_descriptors(descriptors: &[StemDescriptor]) -> Result<(), ContractError> {
    if descriptors.is_empty()
        || descriptors.windows(2).any(|pair| pair[0] >= pair[1])
        || descriptors.iter().any(|descriptor| {
            let id = descriptor.stem_id.as_str();
            id.is_empty()
                || id.len() > 80
                || !id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        })
    {
        return Err(invalid("stems.descriptors"));
    }
    let identities = descriptors
        .iter()
        .map(|descriptor| &descriptor.semantic_path)
        .collect::<BTreeSet<_>>();
    if identities.len() != descriptors.len() {
        return Err(invalid("stems.semantic_path"));
    }
    Ok(())
}

fn identity(id: &str) -> Result<AdapterIdentity, ContractError> {
    Ok(AdapterIdentity {
        adapter_id: CanonicalText::new(id)?,
        version: CanonicalText::new("1")?,
    })
}

fn invalid(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::InvalidSchema, path, false)
}

fn unsupported(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::UnsupportedFormat, path, false)
}

fn integrity(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::IntegrityFailure, path, false)
}

fn loss(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::InterchangeLossUnclassified, path, false)
}

fn overflow(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::NumericOverflow, path, false)
}
