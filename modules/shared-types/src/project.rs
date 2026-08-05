use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    ActorId, AssetId, CanonicalText, CanonicalValue, ClipId, CommitId, CrossfadeId, FrameCount,
    GainMilliDb, Generation, GenerationId, ProjectId, PromptFamily, PromptFamilyId, ProvenanceNode,
    ProvenanceNodeId, Recipe, RecipeId, RightsRecord, RightsRecordId, SampleDuration,
    SamplePosition, SampleRate, SequenceId, Sha256Digest, TrackId,
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProjectState {
    pub schema_version: u32,
    pub project_id: ProjectId,
    pub name: CanonicalText,
    pub sample_rate: SampleRate,
    pub sequence_order: Vec<SequenceId>,
    pub sequences: BTreeMap<SequenceId, Sequence>,
    pub assets: BTreeMap<AssetId, Asset>,
    pub prompt_families: BTreeMap<PromptFamilyId, PromptFamily>,
    pub recipes: BTreeMap<RecipeId, Recipe>,
    pub generations: BTreeMap<GenerationId, Generation>,
    pub rights_records: BTreeMap<RightsRecordId, BTreeMap<u32, RightsRecord>>,
    pub provenance_nodes: BTreeMap<ProvenanceNodeId, ProvenanceNode>,
    pub opaque_extensions: BTreeMap<CanonicalText, OpaqueState>,
}

impl ProjectState {
    /// Computes the frozen semantic project-tree hash.
    ///
    /// # Errors
    ///
    /// Returns a canonicalization error if state cannot be encoded by canonical schema v1.
    pub fn tree_hash(&self) -> Result<Sha256Digest, crate::CanonicalError> {
        crate::hash_canonical(crate::PROJECT_TREE_DOMAIN_V1, self)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProjectSnapshot {
    pub revision: u64,
    pub project_tree_hash: Sha256Digest,
    pub state: ProjectState,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Sequence {
    pub sequence_id: SequenceId,
    pub name: CanonicalText,
    pub track_order: Vec<TrackId>,
    pub tracks: BTreeMap<TrackId, Track>,
    pub crossfades: BTreeMap<CrossfadeId, Crossfade>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Track {
    pub track_id: TrackId,
    pub name: CanonicalText,
    pub kind: TrackKind,
    pub clip_order: Vec<ClipId>,
    pub clips: BTreeMap<ClipId, Clip>,
    pub gain_millidb: GainMilliDb,
    pub muted: bool,
    pub opaque_device_state: Vec<OpaqueState>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackKind {
    Audio,
    Midi,
    Instrument,
    Aux,
    Group,
    Vca,
    Master,
    Video,
    Marker,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Clip {
    pub clip_id: ClipId,
    pub asset_id: AssetId,
    pub timeline_start: SamplePosition,
    pub source_start: FrameCount,
    pub duration: SampleDuration,
    pub gain_millidb: GainMilliDb,
    pub fade_in: Option<Fade>,
    pub fade_out: Option<Fade>,
    pub muted: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Fade {
    pub duration: SampleDuration,
    pub curve: FadeCurve,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FadeCurve {
    LinearAmplitudeV1,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Crossfade {
    pub crossfade_id: CrossfadeId,
    pub left_clip_id: ClipId,
    pub right_clip_id: ClipId,
    pub timeline_start: SamplePosition,
    pub duration: SampleDuration,
    pub curve: CrossfadeCurve,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CrossfadeCurve {
    ComplementaryLinearV1,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Asset {
    pub asset_id: AssetId,
    pub content_hash: Sha256Digest,
    pub byte_length: u64,
    pub media_kind: MediaKind,
    pub audio_properties: Option<AudioProperties>,
    pub source_metadata_hash: Option<Sha256Digest>,
    pub origin: AssetOrigin,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum MediaKind {
    Wav,
    Flac,
    Mp3,
    Midi,
    Other(CanonicalText),
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AudioProperties {
    pub sample_rate: SampleRate,
    pub channels: u16,
    pub frame_count: FrameCount,
    pub channel_layout: ChannelLayout,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Discrete {
        channel_count: u16,
        ordered_positions: Vec<CanonicalText>,
    },
    UnknownPreserved {
        channel_count: u16,
        descriptor: CanonicalText,
    },
}

impl ChannelLayout {
    /// Returns the exact number of planar channels represented by this layout.
    ///
    /// # Errors
    ///
    /// Returns `InvalidSchema` for a zero-channel layout or when a discrete layout's ordered
    /// positions do not account for every channel.
    pub fn channel_count(&self) -> Result<u16, crate::ContractError> {
        let count = match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Discrete {
                channel_count,
                ordered_positions,
            } if usize::from(*channel_count) == ordered_positions.len() => *channel_count,
            Self::UnknownPreserved { channel_count, .. } => *channel_count,
            Self::Discrete { .. } => 0,
        };
        if count == 0 {
            return Err(crate::ContractError::new(
                crate::ErrorCode::InvalidSchema,
                "channel_layout.channel_count",
                false,
            ));
        }
        Ok(count)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AssetOrigin {
    Original,
    Derived {
        parent_asset_ids: Vec<AssetId>,
        operation: CanonicalText,
        provenance_node_id: ProvenanceNodeId,
    },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct OpaqueState {
    pub namespace: CanonicalText,
    pub version: CanonicalText,
    pub blob_hash: Sha256Digest,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Commit {
    pub commit_id: CommitId,
    pub parent_commit_ids: Vec<CommitId>,
    pub project_id: ProjectId,
    pub revision: u64,
    pub project_tree_hash: Sha256Digest,
    pub command_group_ids: Vec<crate::CommandGroupId>,
    pub author_id: ActorId,
    pub message: CanonicalText,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SemanticExtension {
    pub namespace: CanonicalText,
    pub version: CanonicalText,
    pub value: CanonicalValue,
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use uuid::Uuid;

    use crate::{CanonicalText, ProjectId, SampleRate, canonical_json};

    use super::ProjectState;

    #[test]
    fn operational_revision_is_not_part_of_semantic_state() {
        let state = ProjectState {
            schema_version: 1,
            project_id: ProjectId::from_uuid(Uuid::nil()),
            name: CanonicalText::new("Foundation").expect("valid name"),
            sample_rate: SampleRate::new(48_000).expect("valid sample rate"),
            sequence_order: Vec::new(),
            sequences: BTreeMap::new(),
            assets: BTreeMap::new(),
            prompt_families: BTreeMap::new(),
            recipes: BTreeMap::new(),
            generations: BTreeMap::new(),
            rights_records: BTreeMap::new(),
            provenance_nodes: BTreeMap::new(),
            opaque_extensions: BTreeMap::new(),
        };

        let expected = b"{\"assets\":{},\"generations\":{},\"name\":\"Foundation\",\"opaque_extensions\":{},\"project_id\":\"00000000-0000-0000-0000-000000000000\",\"prompt_families\":{},\"provenance_nodes\":{},\"recipes\":{},\"rights_records\":{},\"sample_rate\":48000,\"schema_version\":1,\"sequence_order\":[],\"sequences\":{}}";
        assert_eq!(
            canonical_json(&state).expect("state should encode"),
            expected
        );

        let initial = state.tree_hash().expect("state should hash");
        assert_eq!(
            initial.to_prefixed_hex(),
            "sha256:4f12fa16c43426c409e6f1d2b1afbb9d06bdb03fb91b80dfca3490aa943e7f03"
        );
        let after_compensating_undo = state.tree_hash().expect("same state should hash");
        assert_eq!(initial, after_compensating_undo);
    }

    #[test]
    fn discrete_channel_layout_requires_one_position_per_channel() {
        let invalid = super::ChannelLayout::Discrete {
            channel_count: 2,
            ordered_positions: vec![CanonicalText::new("front-left").expect("valid position")],
        };
        assert!(invalid.channel_count().is_err());

        let preserved = super::ChannelLayout::UnknownPreserved {
            channel_count: 6,
            descriptor: CanonicalText::new("vendor-5.1").expect("valid descriptor"),
        };
        assert_eq!(preserved.channel_count().expect("count is explicit"), 6);
    }
}
