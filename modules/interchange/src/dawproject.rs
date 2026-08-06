use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
};

use amp_domain::validate_project_state;
use amp_types::{
    AdapterIdentity, CanonicalText, ContractError, ErrorCode, FindingSeverity, FormatIdentity,
    ImmutableAssetStore, InterchangeDisposition, InterchangeItem, InterchangeItemIdentity,
    InterchangeOperation, InterchangeReport, InterchangeReportId, InterchangeSelection,
    InterchangeStatus, InterchangeSummary, InterchangeValidation, MediaKind, ProjectState,
    Sha256Digest, ValidatorFinding, ValidatorStatus, canonical_json, decode_canonical,
};
use serde::{Deserialize, Serialize};

use crate::zip_store::{ZipEntry, read_store, write_store};

pub const DAWPROJECT_SPECIFICATION_VERSION: &str = "1.0";
pub const DAWPROJECT_SPECIFICATION_COMMIT: &str = "ee4dcdde75940f30e14e55401a26955a58b8322b";
pub const DAWPROJECT_R0_PROFILE: &str = "dawproject-1.0-amp-audio-arrangement-r0-v1";
const ADAPTER_ID: &str = "amp.dawproject-r0";
const VALIDATOR_ID: &str = "amp.dawproject-r0-validator";
const PROJECT_JSON_PATH: &str = "amp/project-v1.json";
const MANIFEST_PATH: &str = "amp/manifest-v1.json";

/// Deterministic `DAWproject` package plus independently reconciled loss report.
#[derive(Clone, Debug)]
pub struct DawprojectExport {
    pub bytes: Vec<u8>,
    pub artifact_hash: Sha256Digest,
    pub project_xml: Vec<u8>,
    pub metadata_xml: Vec<u8>,
    pub report: InterchangeReport,
}

/// Validated import result for the exact AMP-owned R0 profile.
#[derive(Clone, Debug)]
pub struct DawprojectImport {
    pub project: ProjectState,
    pub project_xml: Vec<u8>,
    pub metadata_xml: Vec<u8>,
    pub report: InterchangeReport,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct DawprojectManifest {
    schema_version: u32,
    profile: CanonicalText,
    specification_version: CanonicalText,
    specification_commit: CanonicalText,
    project_tree_hash: Sha256Digest,
    project_json_hash: Sha256Digest,
    project_xml_hash: Sha256Digest,
    metadata_xml_hash: Sha256Digest,
    collected_entries: BTreeMap<CanonicalText, CollectedEntry>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct CollectedEntry {
    content_hash: Sha256Digest,
    byte_length: u64,
}

#[derive(Clone, Debug)]
struct ClassifiedItem {
    identity: InterchangeItemIdentity,
    disposition: InterchangeDisposition,
    reason: &'static str,
    severity: FindingSeverity,
    target_refs: Vec<CanonicalText>,
}

/// Derives the exhaustive R0 selection independently of adapter output.
///
/// The selection includes the official XML mapping and every AMP-only semantic group retained in
/// the canonical sidecar. `preserved_opaque` is never described as native `DAWproject` support.
///
/// # Errors
///
/// Returns a typed error when the project is outside the narrow audio profile or invalid.
pub fn dawproject_selection(project: &ProjectState) -> Result<InterchangeSelection, ContractError> {
    validate_supported_project(project)?;
    Ok(InterchangeSelection {
        schema_version: 1,
        identities: classified_items(project)?
            .into_iter()
            .map(|item| item.identity)
            .collect(),
    })
}

/// Writes a deterministic ZIP-store `DAWproject` 1.0 package for the narrow R0 audio profile.
///
/// The official `project.xml`/`metadata.xml` files are accompanied by a versioned AMP canonical
/// sidecar so unsupported application semantics and opaque device bytes survive an AMP round trip.
///
/// # Errors
///
/// Returns a typed error for an invalid project/selection, missing or corrupt immutable asset,
/// archive bound violation, or failed post-write validation.
pub fn export_dawproject(
    project: &ProjectState,
    assets: &dyn ImmutableAssetStore,
    selection: &InterchangeSelection,
) -> Result<DawprojectExport, ContractError> {
    validate_supported_project(project)?;
    validate_selection(project, selection)?;
    let project_xml = project_xml(project)?;
    let metadata_xml = metadata_xml(project);
    let project_json = canonical_json(project).map_err(|_| invalid("dawproject.project_json"))?;
    let mut collected = BTreeMap::new();
    collect_project_assets(project, assets, &mut collected)?;
    collect_opaque_assets(project, assets, &mut collected)?;

    let collected_entries = collected
        .iter()
        .map(|(path, bytes)| {
            Ok((
                text(path)?,
                CollectedEntry {
                    content_hash: Sha256Digest::of_bytes(bytes),
                    byte_length: u64::try_from(bytes.len())
                        .map_err(|_| overflow("dawproject.entry.length"))?,
                },
            ))
        })
        .collect::<Result<BTreeMap<_, _>, ContractError>>()?;
    let manifest = DawprojectManifest {
        schema_version: 1,
        profile: text(DAWPROJECT_R0_PROFILE)?,
        specification_version: text(DAWPROJECT_SPECIFICATION_VERSION)?,
        specification_commit: text(DAWPROJECT_SPECIFICATION_COMMIT)?,
        project_tree_hash: project
            .tree_hash()
            .map_err(|_| invalid("dawproject.project_hash"))?,
        project_json_hash: Sha256Digest::of_bytes(&project_json),
        project_xml_hash: Sha256Digest::of_bytes(&project_xml),
        metadata_xml_hash: Sha256Digest::of_bytes(&metadata_xml),
        collected_entries,
    };
    let manifest_json = canonical_json(&manifest).map_err(|_| invalid("dawproject.manifest"))?;
    collected.insert("metadata.xml".to_owned(), metadata_xml.clone());
    collected.insert("project.xml".to_owned(), project_xml.clone());
    collected.insert(PROJECT_JSON_PATH.to_owned(), project_json);
    collected.insert(MANIFEST_PATH.to_owned(), manifest_json);
    let archive_entries = collected
        .into_iter()
        .map(|(name, bytes)| ZipEntry { name, bytes })
        .collect::<Vec<_>>();
    let bytes = write_store(&archive_entries)?;
    let artifact_hash = Sha256Digest::of_bytes(&bytes);
    validate_dawproject_bytes(&bytes)?;
    let report = build_report(
        project,
        selection,
        InterchangeOperation::Export,
        BTreeSet::new(),
        vec![artifact_hash],
        artifact_hash,
    )?;
    Ok(DawprojectExport {
        bytes,
        artifact_hash,
        project_xml,
        metadata_xml,
        report,
    })
}

/// Imports only the exact AMP-owned R0 profile after ZIP, hash, canonical-state, media, and XML
/// regeneration checks. General third-party `DAWproject` import remains outside this profile.
///
/// # Errors
///
/// Returns a typed error for malformed/untrusted input, an unsupported profile, hash disagreement,
/// invalid canonical state, unexpected entries, or loss-selection disagreement.
pub fn import_dawproject(
    bytes: &[u8],
    selection: &InterchangeSelection,
) -> Result<DawprojectImport, ContractError> {
    let (project, project_xml, metadata_xml) = validate_dawproject_bytes(bytes)?;
    validate_selection(&project, selection)?;
    let artifact_hash = Sha256Digest::of_bytes(bytes);
    let report = build_report(
        &project,
        selection,
        InterchangeOperation::Import,
        BTreeSet::from([artifact_hash]),
        Vec::new(),
        artifact_hash,
    )?;
    Ok(DawprojectImport {
        project,
        project_xml,
        metadata_xml,
        report,
    })
}

fn validate_dawproject_bytes(
    bytes: &[u8],
) -> Result<(ProjectState, Vec<u8>, Vec<u8>), ContractError> {
    let entries = read_store(bytes)?;
    let entries = entries
        .into_iter()
        .map(|entry| (entry.name, entry.bytes))
        .collect::<BTreeMap<_, _>>();
    let manifest_bytes = required_entry(&entries, MANIFEST_PATH)?;
    let manifest: DawprojectManifest =
        decode_canonical(manifest_bytes).map_err(|_| invalid("dawproject.manifest"))?;
    if manifest.schema_version != 1
        || manifest.profile.as_str() != DAWPROJECT_R0_PROFILE
        || manifest.specification_version.as_str() != DAWPROJECT_SPECIFICATION_VERSION
        || manifest.specification_commit.as_str() != DAWPROJECT_SPECIFICATION_COMMIT
    {
        return Err(unsupported("dawproject.profile"));
    }
    let project_bytes = required_entry(&entries, PROJECT_JSON_PATH)?;
    if Sha256Digest::of_bytes(project_bytes) != manifest.project_json_hash {
        return Err(integrity("dawproject.project_json_hash"));
    }
    let project: ProjectState =
        decode_canonical(project_bytes).map_err(|_| invalid("dawproject.project_json"))?;
    validate_supported_project(&project)?;
    if project
        .tree_hash()
        .map_err(|_| invalid("dawproject.project_hash"))?
        != manifest.project_tree_hash
    {
        return Err(integrity("dawproject.project_hash"));
    }
    let project_xml_bytes = required_entry(&entries, "project.xml")?.to_vec();
    let metadata_xml_bytes = required_entry(&entries, "metadata.xml")?.to_vec();
    if Sha256Digest::of_bytes(&project_xml_bytes) != manifest.project_xml_hash
        || Sha256Digest::of_bytes(&metadata_xml_bytes) != manifest.metadata_xml_hash
        || project_xml(&project)? != project_xml_bytes
        || metadata_xml(&project) != metadata_xml_bytes
    {
        return Err(integrity("dawproject.xml"));
    }
    let expected_paths = manifest
        .collected_entries
        .keys()
        .map(|path| path.as_str().to_owned())
        .chain([
            "metadata.xml".to_owned(),
            "project.xml".to_owned(),
            PROJECT_JSON_PATH.to_owned(),
            MANIFEST_PATH.to_owned(),
        ])
        .collect::<BTreeSet<_>>();
    if entries.keys().cloned().collect::<BTreeSet<_>>() != expected_paths {
        return Err(invalid("dawproject.entries"));
    }
    for (path, expected) in &manifest.collected_entries {
        let entry = required_entry(&entries, path.as_str())?;
        if Sha256Digest::of_bytes(entry) != expected.content_hash
            || u64::try_from(entry.len()).map_err(|_| overflow("dawproject.entry.length"))?
                != expected.byte_length
        {
            return Err(integrity("dawproject.collected_entry"));
        }
    }
    Ok((project, project_xml_bytes, metadata_xml_bytes))
}

fn validate_supported_project(project: &ProjectState) -> Result<(), ContractError> {
    validate_project_state(project)?;
    if project.sequence_order.len() != 1 {
        return Err(unsupported("dawproject.sequence_count"));
    }
    let sequence = project
        .sequences
        .get(&project.sequence_order[0])
        .ok_or_else(|| invalid("dawproject.sequence"))?;
    for track_id in &sequence.track_order {
        let track = sequence
            .tracks
            .get(track_id)
            .ok_or_else(|| invalid("dawproject.track"))?;
        if track.kind != amp_types::TrackKind::Audio {
            return Err(unsupported("dawproject.track_kind"));
        }
        for clip_id in &track.clip_order {
            let clip = track
                .clips
                .get(clip_id)
                .ok_or_else(|| invalid("dawproject.clip"))?;
            let asset = project
                .assets
                .get(&clip.asset_id)
                .ok_or_else(|| invalid("dawproject.asset"))?;
            if asset.media_kind != MediaKind::Wav || asset.audio_properties.is_none() {
                return Err(unsupported("dawproject.clip_media"));
            }
        }
    }
    Ok(())
}

fn validate_selection(
    project: &ProjectState,
    selection: &InterchangeSelection,
) -> Result<(), ContractError> {
    if *selection != dawproject_selection(project)? {
        return Err(ContractError::new(
            ErrorCode::InterchangeLossUnclassified,
            "dawproject.selection",
            false,
        ));
    }
    Ok(())
}

fn collect_project_assets(
    project: &ProjectState,
    store: &dyn ImmutableAssetStore,
    output: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), ContractError> {
    for asset in project.assets.values() {
        let path = asset_path(asset.content_hash, &asset.media_kind);
        let bytes = read_asset(store, asset.content_hash)?;
        if Sha256Digest::of_bytes(&bytes) != asset.content_hash
            || u64::try_from(bytes.len()).map_err(|_| overflow("dawproject.asset.length"))?
                != asset.byte_length
        {
            return Err(integrity("dawproject.asset"));
        }
        if output.insert(path, bytes).is_some() {
            return Err(invalid("dawproject.asset.path"));
        }
    }
    Ok(())
}

fn collect_opaque_assets(
    project: &ProjectState,
    store: &dyn ImmutableAssetStore,
    output: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), ContractError> {
    let hashes = project
        .opaque_extensions
        .values()
        .map(|state| state.blob_hash)
        .chain(
            project
                .sequences
                .values()
                .flat_map(|sequence| sequence.tracks.values())
                .flat_map(|track| track.opaque_device_state.iter())
                .map(|state| state.blob_hash),
        )
        .collect::<BTreeSet<_>>();
    for hash in hashes {
        let path = format!("opaque/{}.bin", digest_hex(hash));
        output.entry(path).or_insert(read_asset(store, hash)?);
    }
    Ok(())
}

fn read_asset(
    store: &dyn ImmutableAssetStore,
    hash: Sha256Digest,
) -> Result<Vec<u8>, ContractError> {
    let mut source = store.open(hash)?;
    let mut bytes = Vec::new();
    Read::take(&mut source, 64 * 1_024 * 1_024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ContractError::new(ErrorCode::Io, "dawproject.asset.read", true))?;
    if bytes.len() > 64 * 1_024 * 1_024 {
        return Err(unsupported("dawproject.asset.limit"));
    }
    Ok(bytes)
}

#[allow(clippy::format_push_string)]
fn project_xml(project: &ProjectState) -> Result<Vec<u8>, ContractError> {
    let sequence = project
        .sequences
        .get(&project.sequence_order[0])
        .ok_or_else(|| invalid("dawproject.sequence"))?;
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Project version=\"1.0\">\n  <Application name=\"AI Music Platform\" version=\"0.1.0\"/>\n  <Structure>\n",
    );
    for track_id in &sequence.track_order {
        let track = &sequence.tracks[track_id];
        let track_ref = xml_id("track", &track.track_id.to_string());
        let channel_ref = xml_id("channel", &track.track_id.to_string());
        xml.push_str(&format!(
            "    <Track id=\"{}\" name=\"{}\" contentType=\"audio\" loaded=\"true\">\n      <Channel id=\"{}\" name=\"{}\" audioChannels=\"{}\" role=\"regular\">\n        <Mute id=\"{}\" value=\"{}\"/>\n        <Volume id=\"{}\" unit=\"decibel\" value=\"{}\"/>\n      </Channel>\n    </Track>\n",
            track_ref,
            xml_escape(track.name.as_str()),
            channel_ref,
            xml_escape(track.name.as_str()),
            track_channel_count(project, track)?,
            xml_id("mute", &track.track_id.to_string()),
            track.muted,
            xml_id("volume", &track.track_id.to_string()),
            milli_db(track.gain_millidb.get()),
        ));
    }
    xml.push_str("  </Structure>\n");
    xml.push_str(&format!(
        "  <Arrangement id=\"{}\" name=\"{}\">\n    <Lanes id=\"{}\" timeUnit=\"seconds\">\n",
        xml_id("arrangement", &sequence.sequence_id.to_string()),
        xml_escape(sequence.name.as_str()),
        xml_id("lanes", &sequence.sequence_id.to_string()),
    ));
    let rate = project.sample_rate.get();
    for track_id in &sequence.track_order {
        let track = &sequence.tracks[track_id];
        xml.push_str(&format!(
            "      <Clips id=\"{}\" timeUnit=\"seconds\" track=\"{}\">\n",
            xml_id("clips", &track.track_id.to_string()),
            xml_id("track", &track.track_id.to_string()),
        ));
        for clip_id in &track.clip_order {
            let clip = &track.clips[clip_id];
            let asset = &project.assets[&clip.asset_id];
            let properties = asset
                .audio_properties
                .as_ref()
                .ok_or_else(|| invalid("dawproject.asset.properties"))?;
            let play_stop = clip
                .source_start
                .0
                .checked_add(clip.duration.0)
                .ok_or_else(|| overflow("dawproject.clip.play_stop"))?;
            xml.push_str(&format!(
                "        <Clip name=\"{}\" time=\"{}\" duration=\"{}\" contentTimeUnit=\"seconds\" playStart=\"{}\" playStop=\"{}\" fadeTimeUnit=\"seconds\" fadeInTime=\"{}\" fadeOutTime=\"{}\" enable=\"{}\">\n          <Audio id=\"{}\" timeUnit=\"seconds\" duration=\"{}\" channels=\"{}\" sampleRate=\"{}\">\n            <File path=\"{}\" external=\"false\"/>\n          </Audio>\n        </Clip>\n",
                xml_escape(track.name.as_str()),
                signed_samples_to_seconds(clip.timeline_start.0, rate)?,
                samples_to_seconds(clip.duration.0, rate),
                samples_to_seconds(clip.source_start.0, properties.sample_rate.get()),
                samples_to_seconds(play_stop, properties.sample_rate.get()),
                samples_to_seconds(clip.fade_in.map_or(0, |fade| fade.duration.0), rate),
                samples_to_seconds(clip.fade_out.map_or(0, |fade| fade.duration.0), rate),
                !clip.muted,
                xml_id("audio", &clip.clip_id.to_string()),
                samples_to_seconds(properties.frame_count.0, properties.sample_rate.get()),
                properties.channels,
                properties.sample_rate.get(),
                asset_path(asset.content_hash, &asset.media_kind),
            ));
        }
        xml.push_str("      </Clips>\n");
    }
    xml.push_str("    </Lanes>\n  </Arrangement>\n  <Scenes/>\n</Project>\n");
    Ok(xml.into_bytes())
}

fn metadata_xml(project: &ProjectState) -> Vec<u8> {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<MetaData>\n  <Title>{}</Title>\n  <Comment>AMP R0 profile {}; canonical AMP-only state is retained in {}.</Comment>\n</MetaData>\n",
        xml_escape(project.name.as_str()),
        DAWPROJECT_R0_PROFILE,
        PROJECT_JSON_PATH,
    )
    .into_bytes()
}

fn track_channel_count(
    project: &ProjectState,
    track: &amp_types::Track,
) -> Result<u16, ContractError> {
    let mut channels = None;
    for clip in track.clips.values() {
        let current = project
            .assets
            .get(&clip.asset_id)
            .and_then(|asset| asset.audio_properties.as_ref())
            .ok_or_else(|| invalid("dawproject.track.channels"))?
            .channels;
        if channels
            .replace(current)
            .is_some_and(|prior| prior != current)
        {
            return Err(unsupported("dawproject.track.mixed_channels"));
        }
    }
    Ok(channels.unwrap_or(2))
}

#[allow(clippy::too_many_lines)]
fn classified_items(project: &ProjectState) -> Result<Vec<ClassifiedItem>, ContractError> {
    let sequence = &project.sequences[&project.sequence_order[0]];
    let mut items = vec![
        classified(
            "project/metadata/name",
            "project_name",
            InterchangeDisposition::Exact,
            "DAWPROJECT_METADATA_TITLE",
            FindingSeverity::Info,
            &["metadata.xml/MetaData/Title"],
        )?,
        classified(
            "project/canonical-state",
            "amp_canonical_state",
            InterchangeDisposition::PreservedOpaque,
            "AMP_SIDECAR_PRESERVED_NOT_NATIVE_DAWPROJECT",
            FindingSeverity::Warning,
            &[PROJECT_JSON_PATH],
        )?,
        classified(
            "sequence/arrangement",
            "arrangement",
            InterchangeDisposition::Exact,
            "DAWPROJECT_ARRANGEMENT",
            FindingSeverity::Info,
            &["project.xml/Project/Arrangement"],
        )?,
    ];
    for track_id in &sequence.track_order {
        let track = &sequence.tracks[track_id];
        let base = format!("sequence/track/{}", track.track_id);
        items.push(classified_owned(
            &format!("{base}/structure"),
            "audio_track",
            InterchangeDisposition::Exact,
            "DAWPROJECT_AUDIO_TRACK",
            FindingSeverity::Info,
            vec![text(xml_id("track", &track.track_id.to_string()))?],
        )?);
        items.push(classified_owned(
            &format!("{base}/mixer"),
            "track_gain_mute",
            InterchangeDisposition::Exact,
            "DAWPROJECT_CHANNEL_PARAMETERS",
            FindingSeverity::Info,
            vec![text(xml_id("channel", &track.track_id.to_string()))?],
        )?);
        for (index, state) in track.opaque_device_state.iter().enumerate() {
            items.push(classified_owned(
                &format!("{base}/opaque-device/{index}"),
                "opaque_device_state",
                InterchangeDisposition::PreservedOpaque,
                "OPAQUE_BYTES_PRESERVED_NOT_EXECUTED",
                FindingSeverity::Warning,
                vec![text(format!("opaque/{}.bin", digest_hex(state.blob_hash)))?],
            )?);
        }
        for clip_id in &track.clip_order {
            let clip = &track.clips[clip_id];
            let clip_base = format!("{base}/clip/{}", clip.clip_id);
            items.push(classified_owned(
                &format!("{clip_base}/placement"),
                "audio_clip",
                InterchangeDisposition::Approximated,
                "SAMPLE_TIME_WRITTEN_AS_DECIMAL_SECONDS",
                FindingSeverity::Warning,
                vec![text(format!("clip:{}", clip.clip_id))?],
            )?);
            items.push(classified_owned(
                &format!("{clip_base}/gain-mute-fades"),
                "clip_envelope",
                if clip.gain_millidb.get() == 0 {
                    InterchangeDisposition::Approximated
                } else {
                    InterchangeDisposition::PreservedOpaque
                },
                if clip.gain_millidb.get() == 0 {
                    "DAWPROJECT_CLIP_ENABLE_AND_FADES"
                } else {
                    "CLIP_GAIN_PRESERVED_IN_AMP_SIDECAR"
                },
                FindingSeverity::Warning,
                vec![text(format!("clip:{}", clip.clip_id))?],
            )?);
            let asset = &project.assets[&clip.asset_id];
            items.push(classified_owned(
                &format!("{clip_base}/media"),
                "collected_audio",
                InterchangeDisposition::Exact,
                "COLLECTED_HASH_VERIFIED_AUDIO",
                FindingSeverity::Info,
                vec![text(asset_path(asset.content_hash, &asset.media_kind))?],
            )?);
        }
    }
    for crossfade in sequence.crossfades.values() {
        items.push(classified_owned(
            &format!("sequence/crossfade/{}", crossfade.crossfade_id),
            "crossfade",
            InterchangeDisposition::PreservedOpaque,
            "CROSSFADE_PRESERVED_IN_AMP_SIDECAR",
            FindingSeverity::Warning,
            vec![text(PROJECT_JSON_PATH)?],
        )?);
    }
    for namespace in project.opaque_extensions.keys() {
        items.push(classified_owned(
            &format!("project/opaque-extension/{namespace}"),
            "opaque_extension",
            InterchangeDisposition::PreservedOpaque,
            "OPAQUE_BYTES_PRESERVED_NOT_EXECUTED",
            FindingSeverity::Warning,
            vec![text(PROJECT_JSON_PATH)?],
        )?);
    }
    if !project.prompt_families.is_empty()
        || !project.recipes.is_empty()
        || !project.generations.is_empty()
        || !project.rights_records.is_empty()
        || !project.provenance_nodes.is_empty()
    {
        items.push(classified(
            "project/amp-only-domains",
            "amp_application_domains",
            InterchangeDisposition::PreservedOpaque,
            "AMP_DOMAINS_PRESERVED_NOT_NATIVE_DAWPROJECT",
            FindingSeverity::Warning,
            &[PROJECT_JSON_PATH],
        )?);
    }
    Ok(items)
}

fn build_report(
    project: &ProjectState,
    selection: &InterchangeSelection,
    operation: InterchangeOperation,
    source_artifact_hashes: BTreeSet<Sha256Digest>,
    output_artifact_hashes: Vec<Sha256Digest>,
    validated_hash: Sha256Digest,
) -> Result<InterchangeReport, ContractError> {
    let classified = classified_items(project)?;
    let mut summary = InterchangeSummary::default();
    let mut items = Vec::with_capacity(classified.len());
    for item in classified {
        match item.disposition {
            InterchangeDisposition::Exact => summary.exact += 1,
            InterchangeDisposition::Approximated => summary.approximated += 1,
            InterchangeDisposition::Flattened => summary.flattened += 1,
            InterchangeDisposition::Omitted => summary.omitted += 1,
            InterchangeDisposition::PreservedOpaque => summary.preserved_opaque += 1,
        }
        items.push(InterchangeItem {
            semantic_path: item.identity.semantic_path,
            feature_id: item.identity.feature_id,
            disposition: item.disposition,
            reason_code: text(item.reason)?,
            severity: item.severity,
            target_refs: item.target_refs,
            details: BTreeMap::new(),
            opaque_asset_hash: None,
        });
    }
    let report = InterchangeReport {
        report_id: InterchangeReportId::new_v7(),
        schema_version: 1,
        operation,
        status: if summary.approximated + summary.flattened + summary.preserved_opaque == 0 {
            InterchangeStatus::Succeeded
        } else {
            InterchangeStatus::SucceededWithWarnings
        },
        format: FormatIdentity {
            format_id: text("dawproject")?,
            specification_version: text(DAWPROJECT_SPECIFICATION_VERSION)?,
        },
        adapter: identity(ADAPTER_ID)?,
        source_tree_hash: Some(
            project
                .tree_hash()
                .map_err(|_| invalid("dawproject.project_hash"))?,
        ),
        source_artifact_hashes,
        target_profile: text(DAWPROJECT_R0_PROFILE)?,
        selected_item_count: u64::try_from(selection.identities.len())
            .map_err(|_| overflow("dawproject.selection"))?,
        selection_hash: selection
            .selection_hash()
            .map_err(|_| invalid("dawproject.selection"))?,
        items,
        summary,
        validator_findings: vec![ValidatorFinding {
            validator_id: text(VALIDATOR_ID)?,
            validator_version: text("1")?,
            code: text("DAWPROJECT_R0_PACKAGE_VALID")?,
            severity: FindingSeverity::Info,
            semantic_path: None,
            details: BTreeMap::new(),
        }],
        output_artifact_hashes,
        validation: Some(InterchangeValidation {
            validator: identity(VALIDATOR_ID)?,
            status: ValidatorStatus::Passed,
            validated_artifact_hashes: BTreeSet::from([validated_hash]),
        }),
    };
    report.validate_complete(selection)?;
    Ok(report)
}

fn classified(
    path: &'static str,
    feature: &'static str,
    disposition: InterchangeDisposition,
    reason: &'static str,
    severity: FindingSeverity,
    targets: &[&'static str],
) -> Result<ClassifiedItem, ContractError> {
    classified_owned(
        path,
        feature,
        disposition,
        reason,
        severity,
        targets.iter().map(text).collect::<Result<Vec<_>, _>>()?,
    )
}

fn classified_owned(
    path: &str,
    feature: &'static str,
    disposition: InterchangeDisposition,
    reason: &'static str,
    severity: FindingSeverity,
    target_refs: Vec<CanonicalText>,
) -> Result<ClassifiedItem, ContractError> {
    Ok(ClassifiedItem {
        identity: InterchangeItemIdentity {
            semantic_path: text(path)?,
            feature_id: text(feature)?,
        },
        disposition,
        reason,
        severity,
        target_refs,
    })
}

fn asset_path(hash: Sha256Digest, kind: &MediaKind) -> String {
    match kind {
        MediaKind::Wav => format!("audio/{}.wav", digest_hex(hash)),
        _ => format!("assets/{}.bin", digest_hex(hash)),
    }
}

fn digest_hex(hash: Sha256Digest) -> String {
    hash.to_prefixed_hex()
        .strip_prefix("sha256:")
        .expect("digest formatter has a stable prefix")
        .to_owned()
}

fn xml_id(prefix: &str, id: &str) -> String {
    format!("{prefix}_{}", id.replace('-', "_"))
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
        .replace('\n', "&#10;")
        .replace('\t', "&#9;")
}

fn samples_to_seconds(samples: u64, rate: u32) -> String {
    let rate = u64::from(rate);
    let seconds = samples / rate;
    let remainder = samples % rate;
    if remainder == 0 {
        return seconds.to_string();
    }
    let fraction = u128::from(remainder) * 1_000_000_000_000_u128 / u128::from(rate);
    format!("{seconds}.{fraction:012}")
        .trim_end_matches('0')
        .to_owned()
}

fn signed_samples_to_seconds(samples: i64, rate: u32) -> Result<String, ContractError> {
    let samples = u64::try_from(samples).map_err(|_| unsupported("dawproject.negative_time"))?;
    Ok(samples_to_seconds(samples, rate))
}

fn milli_db(value: i32) -> String {
    let sign = if value < 0 { "-" } else { "" };
    let magnitude = value.unsigned_abs();
    let whole = magnitude / 1_000;
    let fraction = magnitude % 1_000;
    if fraction == 0 {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{fraction:03}")
            .trim_end_matches('0')
            .to_owned()
    }
}

fn required_entry<'a>(
    entries: &'a BTreeMap<String, Vec<u8>>,
    path: &str,
) -> Result<&'a [u8], ContractError> {
    entries
        .get(path)
        .map(Vec::as_slice)
        .ok_or_else(|| invalid("dawproject.entry.missing"))
}

fn identity(id: &str) -> Result<AdapterIdentity, ContractError> {
    Ok(AdapterIdentity {
        adapter_id: text(id)?,
        version: text("1")?,
    })
}

fn text(value: impl AsRef<str>) -> Result<CanonicalText, ContractError> {
    CanonicalText::new(value)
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

fn overflow(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::NumericOverflow, path, false)
}
