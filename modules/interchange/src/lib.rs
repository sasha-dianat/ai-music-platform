//! Loss-explicit Foundation MIDI writer, validator, and skeleton reports.

mod dawproject;
mod stems;
mod zip_store;

pub use dawproject::*;
pub use stems::*;

use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write,
};

use amp_types::{
    AdapterCapabilities, AdapterIdentity, CanonicalText, ContractError, ErrorCode, ExportFormat,
    ExportSpec, FindingSeverity, FormatIdentity, InterchangeAdapter, InterchangeDisposition,
    InterchangeItem, InterchangeItemIdentity, InterchangeOperation, InterchangeReport,
    InterchangeReportId, InterchangeSelection, InterchangeStatus, InterchangeSummary,
    InterchangeValidation, ProjectState, Sha256Digest, ValidatorFinding, ValidatorStatus,
};

const MIDI_PROFILE: &str = "smf-type-1-r0-v1";
const MIDI_ADAPTER_ID: &str = "amp.midi-skeleton";
const MIDI_VALIDATOR_ID: &str = "amp.midi-skeleton-validator";

/// Self-authored, deterministic note/tempo fixture parameters for the R0 Type-1 profile.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MidiSkeletonSpec {
    pub pulses_per_quarter: u16,
    pub tempo_microseconds_per_quarter: u32,
    pub channel: u8,
    pub key: u8,
    pub velocity: u8,
    pub duration_ticks: u32,
}

impl Default for MidiSkeletonSpec {
    fn default() -> Self {
        Self {
            pulses_per_quarter: 480,
            tempo_microseconds_per_quarter: 500_000,
            channel: 0,
            key: 60,
            velocity: 96,
            duration_ticks: 480,
        }
    }
}

impl MidiSkeletonSpec {
    /// Validates the bounded R0 subset.
    ///
    /// # Errors
    ///
    /// Returns a contract error for zero/out-of-range MIDI values.
    pub fn validate(self) -> Result<(), ContractError> {
        if self.pulses_per_quarter == 0
            || self.pulses_per_quarter > 0x7fff
            || self.tempo_microseconds_per_quarter == 0
            || self.tempo_microseconds_per_quarter > 0x00ff_ffff
            || self.channel >= 16
            || self.key >= 128
            || self.velocity == 0
            || self.velocity >= 128
            || self.duration_ticks == 0
            || self.duration_ticks > 0x0fff_ffff
        {
            return Err(invalid("midi_skeleton.spec"));
        }
        Ok(())
    }
}

/// Parsed evidence from the deliberately small Type-1 conformance profile.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MidiValidationResult {
    pub artifact_hash: Sha256Digest,
    pub track_count: u16,
    pub pulses_per_quarter: u16,
    pub tempo_microseconds_per_quarter: u32,
    pub channel: u8,
    pub key: u8,
    pub velocity: u8,
    pub duration_ticks: u32,
    pub note_event_count: u32,
}

/// Parsed SMF fixture and its hash-bound validation/report evidence.
#[derive(Clone, Debug)]
pub struct MidiImportResult {
    pub spec: MidiSkeletonSpec,
    pub validation: MidiValidationResult,
    pub report: InterchangeReport,
}

/// Builds deterministic SMF Type-1 bytes containing a tempo track and one note track.
///
/// # Errors
///
/// Returns a contract error for invalid profile values or numeric overflow.
pub fn write_type1_smf(spec: MidiSkeletonSpec) -> Result<Vec<u8>, ContractError> {
    spec.validate()?;
    let tempo = spec.tempo_microseconds_per_quarter.to_be_bytes();
    let tempo_track = vec![
        0x00, 0xff, 0x51, 0x03, tempo[1], tempo[2], tempo[3], 0x00, 0xff, 0x2f, 0x00,
    ];

    let mut note_track = vec![0x00, 0x90 | spec.channel, spec.key, spec.velocity];
    write_variable_length(spec.duration_ticks, &mut note_track);
    note_track.extend_from_slice(&[0x80 | spec.channel, spec.key, 0x00, 0x00, 0xff, 0x2f, 0x00]);

    let mut output = Vec::new();
    output.extend_from_slice(b"MThd");
    output.extend_from_slice(&6_u32.to_be_bytes());
    output.extend_from_slice(&1_u16.to_be_bytes());
    output.extend_from_slice(&2_u16.to_be_bytes());
    output.extend_from_slice(&spec.pulses_per_quarter.to_be_bytes());
    push_track(&mut output, &tempo_track)?;
    push_track(&mut output, &note_track)?;
    Ok(output)
}

/// Independently validates the exact non-empty R0 Type-1 subset.
///
/// # Errors
///
/// Returns a contract error for an invalid header, track count/length, tempo event, note pair,
/// variable-length duration, or trailing/empty data.
pub fn validate_type1_smf(bytes: &[u8]) -> Result<MidiValidationResult, ContractError> {
    if bytes.len() < 14 || &bytes[..4] != b"MThd" || be_u32(&bytes[4..8])? != 6 {
        return Err(invalid("midi.header"));
    }
    let format = be_u16(&bytes[8..10])?;
    let track_count = be_u16(&bytes[10..12])?;
    let division = be_u16(&bytes[12..14])?;
    if format != 1 || track_count != 2 || division == 0 || division & 0x8000 != 0 {
        return Err(invalid("midi.header.profile"));
    }
    let (tempo_track, next) = read_track(bytes, 14)?;
    let (note_track, end) = read_track(bytes, next)?;
    if end != bytes.len()
        || tempo_track.len() != 11
        || tempo_track[..4] != [0x00, 0xff, 0x51, 0x03]
        || tempo_track[7..] != [0x00, 0xff, 0x2f, 0x00]
    {
        return Err(invalid("midi.tempo_track"));
    }
    let tempo = u32::from_be_bytes([0, tempo_track[4], tempo_track[5], tempo_track[6]]);
    if tempo == 0 {
        return Err(invalid("midi.tempo"));
    }
    let (duration_ticks, channel, key, velocity) = validate_note_track(note_track)?;
    Ok(MidiValidationResult {
        artifact_hash: Sha256Digest::of_bytes(bytes),
        track_count,
        pulses_per_quarter: division,
        tempo_microseconds_per_quarter: tempo,
        channel,
        key,
        velocity,
        duration_ticks,
        note_event_count: 2,
    })
}

/// Selection is constructed separately from adapter output and contains two real semantics.
///
/// # Errors
///
/// Returns a contract error only if static canonical identities cannot be constructed.
pub fn midi_skeleton_selection() -> Result<InterchangeSelection, ContractError> {
    Ok(InterchangeSelection {
        schema_version: 1,
        identities: BTreeSet::from([
            InterchangeItemIdentity {
                semantic_path: text("sequence/tempo")?,
                feature_id: text("tempo_map")?,
            },
            InterchangeItemIdentity {
                semantic_path: text("sequence/midi-track/note-0")?,
                feature_id: text("midi_note")?,
            },
        ]),
    })
}

/// Deterministic adapter for the exact owned R0 conformance skeleton.
#[derive(Clone, Debug)]
pub struct MidiSkeletonAdapter {
    fixture: MidiSkeletonSpec,
    capabilities: AdapterCapabilities,
}

impl MidiSkeletonAdapter {
    /// Creates the adapter after validating its fixed fixture.
    ///
    /// # Errors
    ///
    /// Returns a contract error for invalid fixture or static canonical data.
    pub fn new(fixture: MidiSkeletonSpec) -> Result<Self, ContractError> {
        fixture.validate()?;
        Ok(Self {
            fixture,
            capabilities: AdapterCapabilities {
                format: format_identity("midi", MIDI_PROFILE)?,
                directions: BTreeSet::from([
                    InterchangeOperation::Import,
                    InterchangeOperation::Export,
                    InterchangeOperation::Validate,
                ]),
                feature_ids: BTreeSet::from([text("tempo_map")?, text("midi_note")?]),
                deterministic: true,
                opaque_round_trip: false,
                limits: BTreeMap::from([(text("note_count")?, 1)]),
                validator: Some(adapter_identity(MIDI_VALIDATOR_ID)?),
            },
        })
    }

    /// Writes, independently validates, and loss-accounts against an external selection.
    ///
    /// # Errors
    ///
    /// Returns a contract error for profile mismatch, selection mismatch, I/O, validation, or
    /// incomplete loss accounting.
    pub fn write_validated(
        &self,
        project: &ProjectState,
        spec: &ExportSpec,
        selection: &InterchangeSelection,
        output: &mut dyn Write,
    ) -> Result<InterchangeReport, ContractError> {
        if spec.format != ExportFormat::MidiType1Skeleton
            || *selection != midi_skeleton_selection()?
        {
            return Err(ContractError::new(
                ErrorCode::UnsupportedFormat,
                "midi_skeleton.profile",
                false,
            ));
        }
        let bytes = write_type1_smf(self.fixture)?;
        let validation = validate_type1_smf(&bytes)?;
        output
            .write_all(&bytes)
            .map_err(|_| ContractError::new(ErrorCode::Io, "midi_skeleton.output", true))?;
        let output_hashes = vec![validation.artifact_hash];
        let report = InterchangeReport {
            report_id: InterchangeReportId::new_v7(),
            schema_version: 1,
            operation: InterchangeOperation::Export,
            status: InterchangeStatus::Succeeded,
            format: self.capabilities.format.clone(),
            adapter: adapter_identity(MIDI_ADAPTER_ID)?,
            source_tree_hash: Some(
                project
                    .tree_hash()
                    .map_err(|_| invalid("midi_skeleton.project"))?,
            ),
            source_artifact_hashes: BTreeSet::new(),
            target_profile: text(MIDI_PROFILE)?,
            selected_item_count: u64::try_from(selection.identities.len())
                .map_err(|_| overflow("midi_skeleton.selection"))?,
            selection_hash: selection
                .selection_hash()
                .map_err(|_| invalid("midi_skeleton.selection"))?,
            items: exact_midi_items()?,
            summary: InterchangeSummary {
                exact: 2,
                ..InterchangeSummary::default()
            },
            validator_findings: vec![ValidatorFinding {
                validator_id: text(MIDI_VALIDATOR_ID)?,
                validator_version: text("1")?,
                code: text("SMF_TYPE1_R0_VALID")?,
                severity: FindingSeverity::Info,
                semantic_path: None,
                details: BTreeMap::new(),
            }],
            output_artifact_hashes: output_hashes,
            validation: Some(InterchangeValidation {
                validator: adapter_identity(MIDI_VALIDATOR_ID)?,
                status: ValidatorStatus::Passed,
                validated_artifact_hashes: BTreeSet::from([validation.artifact_hash]),
            }),
        };
        report.validate_complete(selection)?;
        Ok(report)
    }

    /// Imports and loss-accounts the exact owned Type-1 profile.
    ///
    /// General SMF parsing and editable piano-roll semantics remain outside R0.
    ///
    /// # Errors
    ///
    /// Returns a typed error for selection disagreement or bytes outside the exact owned profile.
    pub fn import_validated(
        &self,
        bytes: &[u8],
        selection: &InterchangeSelection,
    ) -> Result<MidiImportResult, ContractError> {
        if *selection != midi_skeleton_selection()? {
            return Err(ContractError::new(
                ErrorCode::InterchangeLossUnclassified,
                "midi_skeleton.selection",
                false,
            ));
        }
        let validation = validate_type1_smf(bytes)?;
        let spec = MidiSkeletonSpec {
            pulses_per_quarter: validation.pulses_per_quarter,
            tempo_microseconds_per_quarter: validation.tempo_microseconds_per_quarter,
            channel: validation.channel,
            key: validation.key,
            velocity: validation.velocity,
            duration_ticks: validation.duration_ticks,
        };
        spec.validate()?;
        let report = InterchangeReport {
            report_id: InterchangeReportId::new_v7(),
            schema_version: 1,
            operation: InterchangeOperation::Import,
            status: InterchangeStatus::Succeeded,
            format: self.capabilities.format.clone(),
            adapter: adapter_identity(MIDI_ADAPTER_ID)?,
            source_tree_hash: None,
            source_artifact_hashes: BTreeSet::from([validation.artifact_hash]),
            target_profile: text(MIDI_PROFILE)?,
            selected_item_count: u64::try_from(selection.identities.len())
                .map_err(|_| overflow("midi_skeleton.selection"))?,
            selection_hash: selection
                .selection_hash()
                .map_err(|_| invalid("midi_skeleton.selection"))?,
            items: exact_midi_items()?,
            summary: InterchangeSummary {
                exact: 2,
                ..InterchangeSummary::default()
            },
            validator_findings: vec![ValidatorFinding {
                validator_id: text(MIDI_VALIDATOR_ID)?,
                validator_version: text("1")?,
                code: text("SMF_TYPE1_R0_VALID")?,
                severity: FindingSeverity::Info,
                semantic_path: None,
                details: BTreeMap::new(),
            }],
            // The imported immutable MIDI asset is the output of this narrow import operation.
            output_artifact_hashes: vec![validation.artifact_hash],
            validation: Some(InterchangeValidation {
                validator: adapter_identity(MIDI_VALIDATOR_ID)?,
                status: ValidatorStatus::Passed,
                validated_artifact_hashes: BTreeSet::from([validation.artifact_hash]),
            }),
        };
        report.validate_complete(selection)?;
        Ok(MidiImportResult {
            spec,
            validation,
            report,
        })
    }
}

impl InterchangeAdapter for MidiSkeletonAdapter {
    fn capabilities(&self) -> &AdapterCapabilities {
        &self.capabilities
    }

    fn plan_export(
        &self,
        _project: &ProjectState,
        _spec: &ExportSpec,
    ) -> Result<InterchangeReport, ContractError> {
        Err(ContractError::new(
            ErrorCode::UnsupportedFormat,
            "midi_skeleton.plan_requires_staged_output",
            false,
        ))
    }

    fn write_export(
        &self,
        project: &ProjectState,
        spec: &ExportSpec,
        output: &mut dyn Write,
    ) -> Result<InterchangeReport, ContractError> {
        self.write_validated(project, spec, &midi_skeleton_selection()?, output)
    }
}

/// Reports every selected `DAWproject` mapping as explicitly omitted and blocks success.
///
/// # Errors
///
/// Returns a contract error if canonical report construction or reconciliation fails.
pub fn unsupported_dawproject_report(
    project: &ProjectState,
    selection: &InterchangeSelection,
) -> Result<InterchangeReport, ContractError> {
    unsupported_report(
        project,
        selection,
        "dawproject",
        "r0-skeleton-unimplemented",
        "DAWPROJECT_MAPPING_NOT_IMPLEMENTED",
    )
}

/// Reports every selected aligned-stem mapping as explicitly omitted and blocks success.
///
/// # Errors
///
/// Returns a contract error if canonical report construction or reconciliation fails.
pub fn unsupported_stems_report(
    project: &ProjectState,
    selection: &InterchangeSelection,
) -> Result<InterchangeReport, ContractError> {
    unsupported_report(
        project,
        selection,
        "wav-stems",
        "r0-skeleton-unimplemented",
        "STEM_RENDER_MAPPING_NOT_IMPLEMENTED",
    )
}

fn unsupported_report(
    project: &ProjectState,
    selection: &InterchangeSelection,
    format_id: &'static str,
    profile: &'static str,
    reason: &'static str,
) -> Result<InterchangeReport, ContractError> {
    let items = selection
        .identities
        .iter()
        .map(|identity| {
            Ok(InterchangeItem {
                semantic_path: identity.semantic_path.clone(),
                feature_id: identity.feature_id.clone(),
                disposition: InterchangeDisposition::Omitted,
                reason_code: text(reason)?,
                severity: FindingSeverity::Blocker,
                target_refs: Vec::new(),
                details: BTreeMap::new(),
                opaque_asset_hash: None,
            })
        })
        .collect::<Result<Vec<_>, ContractError>>()?;
    let report = InterchangeReport {
        report_id: InterchangeReportId::new_v7(),
        schema_version: 1,
        operation: InterchangeOperation::Export,
        status: InterchangeStatus::Failed,
        format: format_identity(format_id, profile)?,
        adapter: adapter_identity("amp.unsupported-skeleton")?,
        source_tree_hash: Some(
            project
                .tree_hash()
                .map_err(|_| invalid("interchange.project"))?,
        ),
        source_artifact_hashes: BTreeSet::new(),
        target_profile: text(profile)?,
        selected_item_count: u64::try_from(selection.identities.len())
            .map_err(|_| overflow("interchange.selection"))?,
        selection_hash: selection
            .selection_hash()
            .map_err(|_| invalid("interchange.selection"))?,
        summary: InterchangeSummary {
            omitted: u64::try_from(items.len()).map_err(|_| overflow("interchange.summary"))?,
            ..InterchangeSummary::default()
        },
        items,
        validator_findings: vec![ValidatorFinding {
            validator_id: text("amp.unsupported-skeleton-validator")?,
            validator_version: text("1")?,
            code: text(reason)?,
            severity: FindingSeverity::Blocker,
            semantic_path: None,
            details: BTreeMap::new(),
        }],
        output_artifact_hashes: Vec::new(),
        validation: None,
    };
    report.validate_complete(selection)?;
    Ok(report)
}

fn exact_midi_items() -> Result<Vec<InterchangeItem>, ContractError> {
    Ok(vec![
        InterchangeItem {
            semantic_path: text("sequence/tempo")?,
            feature_id: text("tempo_map")?,
            disposition: InterchangeDisposition::Exact,
            reason_code: text("REPRESENTED_EXACTLY")?,
            severity: FindingSeverity::Info,
            target_refs: vec![text("track-0")?],
            details: BTreeMap::new(),
            opaque_asset_hash: None,
        },
        InterchangeItem {
            semantic_path: text("sequence/midi-track/note-0")?,
            feature_id: text("midi_note")?,
            disposition: InterchangeDisposition::Exact,
            reason_code: text("REPRESENTED_EXACTLY")?,
            severity: FindingSeverity::Info,
            target_refs: vec![text("track-1")?],
            details: BTreeMap::new(),
            opaque_asset_hash: None,
        },
    ])
}

fn push_track(output: &mut Vec<u8>, track: &[u8]) -> Result<(), ContractError> {
    output.extend_from_slice(b"MTrk");
    output.extend_from_slice(
        &u32::try_from(track.len())
            .map_err(|_| overflow("midi.track_length"))?
            .to_be_bytes(),
    );
    output.extend_from_slice(track);
    Ok(())
}

fn write_variable_length(value: u32, output: &mut Vec<u8>) {
    let mut buffer = [0_u8; 4];
    let mut index = 3_usize;
    buffer[index] = u8::try_from(value & 0x7f).expect("7-bit value");
    let mut remaining = value >> 7;
    while remaining != 0 {
        index -= 1;
        buffer[index] = u8::try_from((remaining & 0x7f) | 0x80).expect("7-bit value");
        remaining >>= 7;
    }
    output.extend_from_slice(&buffer[index..]);
}

fn read_variable_length(bytes: &[u8], offset: &mut usize) -> Result<u32, ContractError> {
    let mut value = 0_u32;
    for _ in 0..4 {
        let byte = *bytes
            .get(*offset)
            .ok_or_else(|| invalid("midi.variable_length"))?;
        *offset += 1;
        value = value
            .checked_shl(7)
            .and_then(|value| value.checked_add(u32::from(byte & 0x7f)))
            .ok_or_else(|| overflow("midi.variable_length"))?;
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err(invalid("midi.variable_length"))
}

fn validate_note_track(track: &[u8]) -> Result<(u32, u8, u8, u8), ContractError> {
    if track.len() < 12
        || track[0] != 0
        || track[1] & 0xf0 != 0x90
        || track[2] >= 0x80
        || track[3] == 0
        || track[3] >= 0x80
    {
        return Err(invalid("midi.note_on"));
    }
    let channel = track[1] & 0x0f;
    let key = track[2];
    let velocity = track[3];
    let mut offset = 4;
    let duration = read_variable_length(track, &mut offset)?;
    if duration == 0
        || track.get(offset) != Some(&(0x80 | channel))
        || track.get(offset + 1) != Some(&key)
        || track.get(offset + 2) != Some(&0)
        || track.get(offset + 3..) != Some([0x00, 0xff, 0x2f, 0x00].as_slice())
    {
        return Err(invalid("midi.note_off"));
    }
    Ok((duration, channel, key, velocity))
}

fn read_track(bytes: &[u8], offset: usize) -> Result<(&[u8], usize), ContractError> {
    let header_end = offset
        .checked_add(8)
        .ok_or_else(|| overflow("midi.track"))?;
    if bytes.get(offset..offset + 4) != Some(b"MTrk".as_slice()) {
        return Err(invalid("midi.track_header"));
    }
    let length = usize::try_from(be_u32(
        bytes
            .get(offset + 4..header_end)
            .ok_or_else(|| invalid("midi.track_length"))?,
    )?)
    .map_err(|_| overflow("midi.track_length"))?;
    let end = header_end
        .checked_add(length)
        .ok_or_else(|| overflow("midi.track_length"))?;
    let track = bytes
        .get(header_end..end)
        .ok_or_else(|| invalid("midi.track_length"))?;
    Ok((track, end))
}

fn be_u16(bytes: &[u8]) -> Result<u16, ContractError> {
    let value: [u8; 2] = bytes.try_into().map_err(|_| invalid("midi.u16"))?;
    Ok(u16::from_be_bytes(value))
}

fn be_u32(bytes: &[u8]) -> Result<u32, ContractError> {
    let value: [u8; 4] = bytes.try_into().map_err(|_| invalid("midi.u32"))?;
    Ok(u32::from_be_bytes(value))
}

fn format_identity(
    format_id: &'static str,
    version: &'static str,
) -> Result<FormatIdentity, ContractError> {
    Ok(FormatIdentity {
        format_id: text(format_id)?,
        specification_version: text(version)?,
    })
}

fn adapter_identity(id: &'static str) -> Result<AdapterIdentity, ContractError> {
    Ok(AdapterIdentity {
        adapter_id: text(id)?,
        version: text("1")?,
    })
}

fn text(value: &'static str) -> Result<CanonicalText, ContractError> {
    CanonicalText::new(value)
}

fn invalid(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::InvalidSchema, path, false)
}

fn overflow(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::NumericOverflow, path, false)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use amp_types::{
        BitDepth, ChannelLayout, ClippingPolicy, DitherMode, ExportFormat, ExportMode, ExportSpec,
        FindingSeverity, InterchangeAdapter, InterchangeItemIdentity, InterchangeSelection,
        ProjectId, ProjectState, SampleDuration, SamplePosition, SampleRate,
    };

    use super::{
        MidiSkeletonAdapter, MidiSkeletonSpec, midi_skeleton_selection,
        unsupported_dawproject_report, unsupported_stems_report, validate_type1_smf,
        write_type1_smf,
    };

    fn id<T: std::str::FromStr>(suffix: u8) -> T
    where
        T::Err: std::fmt::Debug,
    {
        format!("00000000-0000-0000-0000-{suffix:012}")
            .parse()
            .expect("fixture ID should parse")
    }

    fn text(value: &str) -> amp_types::CanonicalText {
        amp_types::CanonicalText::new(value).expect("fixture text")
    }

    fn project() -> ProjectState {
        ProjectState {
            schema_version: 1,
            project_id: id::<ProjectId>(1),
            name: text("MIDI fixture"),
            sample_rate: SampleRate::new(48_000).expect("sample rate"),
            sequence_order: Vec::new(),
            sequences: BTreeMap::new(),
            assets: BTreeMap::new(),
            prompt_families: BTreeMap::new(),
            recipes: BTreeMap::new(),
            generations: BTreeMap::new(),
            rights_records: BTreeMap::new(),
            provenance_nodes: BTreeMap::new(),
            opaque_extensions: BTreeMap::new(),
        }
    }

    fn spec() -> ExportSpec {
        ExportSpec {
            format: ExportFormat::MidiType1Skeleton,
            mode: ExportMode::PrivateExperiment,
            range_start: SamplePosition(0),
            duration: SampleDuration(480),
            selected_track_ids: Vec::new(),
            sample_rate: SampleRate::new(48_000).expect("sample rate"),
            channel_layout: ChannelLayout::Stereo,
            bit_depth: BitDepth::Pcm24,
            render_block_frames: 128,
            dither: DitherMode::None,
            clipping_policy: ClippingPolicy::Fail,
            purpose: text("conformance"),
            recipient: None,
            deterministic_seed: 1,
        }
    }

    #[test]
    fn writes_and_validates_non_empty_type1_tempo_and_note_tracks() {
        let bytes = write_type1_smf(MidiSkeletonSpec::default()).expect("SMF bytes");
        assert_eq!(&bytes[..4], b"MThd");
        assert_eq!(&bytes[8..10], &1_u16.to_be_bytes());
        assert_eq!(&bytes[10..12], &2_u16.to_be_bytes());
        assert_eq!(
            bytes.windows(4).filter(|window| *window == b"MTrk").count(),
            2
        );
        let validation = validate_type1_smf(&bytes).expect("valid SMF");
        assert_eq!(validation.track_count, 2);
        assert_eq!(validation.note_event_count, 2);
        assert!(validate_type1_smf(&[]).is_err());
        assert!(validate_type1_smf(&bytes[..bytes.len() - 1]).is_err());
    }

    #[test]
    fn adapter_is_deterministic_and_report_is_exhaustive() {
        let adapter = MidiSkeletonAdapter::new(MidiSkeletonSpec::default()).expect("adapter");
        let selection = midi_skeleton_selection().expect("selection");
        let mut first = Vec::new();
        let first_report = adapter
            .write_validated(&project(), &spec(), &selection, &mut first)
            .expect("first export");
        let mut second = Vec::new();
        let second_report = adapter
            .write_export(&project(), &spec(), &mut second)
            .expect("second export");
        assert_eq!(first, second);
        assert_eq!(
            first_report.output_artifact_hashes,
            second_report.output_artifact_hashes
        );
        first_report
            .validate_complete(&selection)
            .expect("complete report");

        let imported = adapter
            .import_validated(&first, &selection)
            .expect("owned MIDI profile should import");
        assert_eq!(imported.spec, MidiSkeletonSpec::default());
        assert_eq!(
            imported.report.operation,
            amp_types::InterchangeOperation::Import
        );
        imported
            .report
            .validate_complete(&selection)
            .expect("complete import report");
    }

    #[test]
    fn report_rejects_omission_hash_mismatch_empty_artifact_and_blocker() {
        let adapter = MidiSkeletonAdapter::new(MidiSkeletonSpec::default()).expect("adapter");
        let selection = midi_skeleton_selection().expect("selection");
        let mut bytes = Vec::new();
        let report = adapter
            .write_validated(&project(), &spec(), &selection, &mut bytes)
            .expect("report");

        let mut omitted = report.clone();
        omitted.items.pop();
        assert!(omitted.validate_complete(&selection).is_err());

        let mut mismatched = report.clone();
        mismatched.selection_hash = amp_types::Sha256Digest::of_bytes(b"mismatch");
        assert!(mismatched.validate_complete(&selection).is_err());

        let mut empty = report.clone();
        empty.output_artifact_hashes.clear();
        assert!(empty.validate_complete(&selection).is_err());

        let mut blocker = report;
        blocker.items[0].severity = FindingSeverity::Blocker;
        assert!(blocker.validate_complete(&selection).is_err());
    }

    #[test]
    fn unsupported_dawproject_and_stems_are_explicit_failed_reports() {
        let selection = InterchangeSelection {
            schema_version: 1,
            identities: BTreeSet::from([InterchangeItemIdentity {
                semantic_path: text("sequence/track/routing"),
                feature_id: text("routing"),
            }]),
        };
        for report in [
            unsupported_dawproject_report(&project(), &selection).expect("DAWproject report"),
            unsupported_stems_report(&project(), &selection).expect("stems report"),
        ] {
            assert_eq!(report.status, amp_types::InterchangeStatus::Failed);
            assert_eq!(report.summary.omitted, 1);
            assert_eq!(
                report.items[0].disposition,
                amp_types::InterchangeDisposition::Omitted
            );
            report
                .validate_complete(&selection)
                .expect("failed report still accounts for every item");
        }
    }
}
