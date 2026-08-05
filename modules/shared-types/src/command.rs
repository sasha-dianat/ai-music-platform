use serde::{Deserialize, Serialize};

use crate::{
    ActorId, Asset, AssetId, Clip, ClipId, CommandGroupId, Crossfade, CrossfadeId, Fade,
    GainMilliDb, Generation, GenerationId, ProjectId, PromptFamily, PromptFamilyId, PromptRevision,
    PromptRevisionId, ProvenanceNode, ProvenanceNodeId, Recipe, RecipeId, RightsRecord,
    RightsRecordId, SampleDuration, SamplePosition, Sequence, SequenceId, Sha256Digest, TraceId,
    Track, TrackId,
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CommandGroup {
    pub schema_version: u32,
    pub group_id: CommandGroupId,
    pub project_id: ProjectId,
    pub actor_id: ActorId,
    pub trace_id: TraceId,
    pub expected_revision: u64,
    pub expected_tree_hash: Sha256Digest,
    pub kind: CommandGroupKind,
    pub commands: Vec<ProjectCommand>,
}

impl CommandGroup {
    /// Computes the stable idempotency fingerprint for this command group.
    ///
    /// Trace identity is intentionally excluded so an otherwise identical retry can be correlated
    /// through a new trace without becoming an idempotency collision.
    ///
    /// # Errors
    ///
    /// Returns an error if the command projection cannot be canonically encoded.
    pub fn fingerprint(&self) -> Result<Sha256Digest, crate::CanonicalError> {
        #[derive(Serialize)]
        struct Fingerprint<'a> {
            schema_version: u32,
            group_id: CommandGroupId,
            project_id: ProjectId,
            actor_id: ActorId,
            expected_revision: u64,
            expected_tree_hash: Sha256Digest,
            kind: &'a CommandGroupKind,
            commands: &'a [ProjectCommand],
        }

        crate::hash_canonical(
            crate::COMMAND_DOMAIN_V1,
            &Fingerprint {
                schema_version: self.schema_version,
                group_id: self.group_id,
                project_id: self.project_id,
                actor_id: self.actor_id,
                expected_revision: self.expected_revision,
                expected_tree_hash: self.expected_tree_hash,
                kind: &self.kind,
                commands: &self.commands,
            },
        )
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CommandGroupKind {
    User,
    Workflow { recipe_id: RecipeId },
    Undo { original_group_id: CommandGroupId },
    Redo { original_group_id: CommandGroupId },
    Migration { migration_id: crate::CanonicalText },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProjectCommand {
    AddSequence {
        sequence: Sequence,
        index: u32,
    },
    RemoveSequence {
        sequence_id: SequenceId,
    },
    AddTrack {
        sequence_id: SequenceId,
        track: Track,
        index: u32,
    },
    RemoveTrack {
        sequence_id: SequenceId,
        track_id: TrackId,
    },
    RegisterAsset {
        asset: Asset,
    },
    UnregisterAsset {
        asset_id: AssetId,
    },
    InsertClip {
        sequence_id: SequenceId,
        track_id: TrackId,
        clip: Clip,
        index: u32,
    },
    RemoveClip {
        sequence_id: SequenceId,
        track_id: TrackId,
        clip_id: ClipId,
    },
    MoveClip {
        sequence_id: SequenceId,
        clip_id: ClipId,
        from_track_id: TrackId,
        to_track_id: TrackId,
        timeline_start: SamplePosition,
        index: u32,
    },
    TrimClip {
        sequence_id: SequenceId,
        track_id: TrackId,
        clip_id: ClipId,
        timeline_start: SamplePosition,
        source_start: crate::FrameCount,
        duration: SampleDuration,
    },
    SplitClip {
        sequence_id: SequenceId,
        track_id: TrackId,
        original_clip_id: ClipId,
        left_clip: Clip,
        right_clip: Clip,
    },
    RestoreSplit {
        sequence_id: SequenceId,
        track_id: TrackId,
        original_clip: Clip,
        left_clip_id: ClipId,
        right_clip_id: ClipId,
        index: u32,
    },
    SetClipGain {
        sequence_id: SequenceId,
        track_id: TrackId,
        clip_id: ClipId,
        gain_millidb: GainMilliDb,
    },
    SetClipFade {
        sequence_id: SequenceId,
        track_id: TrackId,
        clip_id: ClipId,
        edge: FadeEdge,
        fade: Option<Fade>,
    },
    SetClipMuted {
        sequence_id: SequenceId,
        track_id: TrackId,
        clip_id: ClipId,
        muted: bool,
    },
    PutCrossfade {
        sequence_id: SequenceId,
        crossfade: Crossfade,
    },
    RemoveCrossfade {
        sequence_id: SequenceId,
        crossfade_id: CrossfadeId,
    },
    AddPromptFamily {
        family: PromptFamily,
    },
    RemovePromptFamily {
        family_id: PromptFamilyId,
    },
    AddPromptRevision {
        family_id: PromptFamilyId,
        revision: PromptRevision,
    },
    RemovePromptRevision {
        family_id: PromptFamilyId,
        revision_id: PromptRevisionId,
    },
    AddRecipe {
        recipe: Recipe,
    },
    RemoveRecipe {
        recipe_id: RecipeId,
    },
    AddGeneration {
        generation: Generation,
    },
    RemoveGeneration {
        generation_id: GenerationId,
    },
    AddRightsRecordRevision {
        record: RightsRecord,
    },
    RemoveRightsRecordRevision {
        record_id: RightsRecordId,
        revision: u32,
    },
    AddProvenanceNode {
        node: ProvenanceNode,
    },
    RemoveProvenanceNode {
        node_id: ProvenanceNodeId,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FadeEdge {
    In,
    Out,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CommandResult {
    pub group_id: CommandGroupId,
    pub project_id: ProjectId,
    pub prior_revision: u64,
    pub revision: u64,
    pub prior_tree_hash: Sha256Digest,
    pub project_tree_hash: Sha256Digest,
    pub inverse_commands: Vec<ProjectCommand>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct HistoryCommandRequest {
    pub group_id: CommandGroupId,
    pub original_group_id: CommandGroupId,
    pub project_id: ProjectId,
    pub actor_id: ActorId,
    pub trace_id: TraceId,
    pub expected_revision: u64,
    pub expected_tree_hash: Sha256Digest,
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use crate::{ActorId, CommandGroupId, ProjectId, Sha256Digest, TraceId};

    use super::{CommandGroup, CommandGroupKind};

    #[test]
    fn command_fingerprint_excludes_retry_trace_identity() {
        let mut group = CommandGroup {
            schema_version: 1,
            group_id: CommandGroupId::from_uuid(Uuid::from_u128(1)),
            project_id: ProjectId::from_uuid(Uuid::from_u128(2)),
            actor_id: ActorId::from_uuid(Uuid::from_u128(3)),
            trace_id: TraceId::from_uuid(Uuid::from_u128(4)),
            expected_revision: 7,
            expected_tree_hash: Sha256Digest::of_bytes(b"base"),
            kind: CommandGroupKind::User,
            commands: Vec::new(),
        };
        let initial = group.fingerprint().expect("group should fingerprint");
        group.trace_id = TraceId::from_uuid(Uuid::from_u128(5));
        assert_eq!(
            initial,
            group.fingerprint().expect("retry should fingerprint")
        );
        group.expected_revision += 1;
        assert_ne!(
            initial,
            group.fingerprint().expect("changed group should hash")
        );
    }
}
