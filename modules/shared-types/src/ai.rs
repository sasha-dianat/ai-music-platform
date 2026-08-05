use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    ActorId, AiJobId, AssetId, CanonicalText, CanonicalValue, EvaluationId, GenerationId,
    PolicyDecisionId, PromptFamilyId, PromptRevisionId, ProvenanceNodeId, RecipeId, RightsRecordId,
    SampleDuration, SampleRate, Sha256Digest, TraceId,
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PromptFamily {
    pub family_id: PromptFamilyId,
    pub name: CanonicalText,
    pub revision_order: Vec<PromptRevisionId>,
    pub revisions: BTreeMap<PromptRevisionId, PromptRevision>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PromptRevision {
    pub revision_id: PromptRevisionId,
    pub family_id: PromptFamilyId,
    pub parent_revision_id: Option<PromptRevisionId>,
    pub positive: CanonicalText,
    pub negative: CanonicalText,
    pub structured: CanonicalValue,
    pub variables: BTreeMap<CanonicalText, PromptVariable>,
    pub created_by: ActorId,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PromptVariable {
    pub value_type: VariableType,
    pub default_value: Option<CanonicalValue>,
    pub allowed_values: Vec<CanonicalValue>,
    pub required: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VariableType {
    Boolean,
    Integer,
    Text,
    AssetReference,
    SampleDuration,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Recipe {
    pub recipe_id: RecipeId,
    pub revision: u32,
    pub task: CapabilityId,
    pub prompt_revision_id: PromptRevisionId,
    pub resolved_variables: BTreeMap<CanonicalText, CanonicalValue>,
    pub input_asset_ids: Vec<AssetId>,
    pub selector: ProviderSelector,
    pub constraints: RecipeConstraints,
    pub seed: u64,
    pub policy_ref: CanonicalText,
    pub evaluation_profile: CanonicalText,
    pub created_by: ActorId,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityId {
    GenerateMusic,
    GenerateStem,
    GenerateSfx,
    GenerateVoice,
    TransformVoice,
    SeparateStems,
    TranscribeSpeech,
    TranscribeMusic,
    DetectBeat,
    DetectKey,
    DetectChord,
    DetectMelody,
    Restore,
    MixAnalyze,
    MixApply,
    Master,
    EmbedAudio,
    CaptionAudio,
    Lyrics,
    Arrange,
    Orchestrate,
    Fingerprint,
    HumRecognize,
    StyleTransfer,
    EmotionBlend,
    DjRank,
    TransitionGenerate,
    LocalMockTransform,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProviderSelector {
    Automatic {
        profile: RoutingProfile,
    },
    Pinned {
        provider_id: CanonicalText,
        model_id: CanonicalText,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RoutingProfile {
    Draft,
    Balanced,
    Studio,
    Private,
    Live,
    LowCost,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RecipeConstraints {
    pub bpm_milli: Option<u32>,
    pub key: Option<CanonicalText>,
    pub duration: SampleDuration,
    pub sample_rate: SampleRate,
    pub channels: u16,
    pub preservation_locks: BTreeSet<PreservationLock>,
    pub target_traits: BTreeSet<CanonicalText>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PreservationLock {
    Melody,
    Lyrics,
    Voice,
    Groove,
    Structure,
    Ambience,
    Timing,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProviderDescriptor {
    pub provider_id: CanonicalText,
    pub version: CanonicalText,
    pub display_name: CanonicalText,
    pub regions: BTreeSet<CanonicalText>,
    pub capabilities: BTreeMap<CapabilityId, ProviderCapability>,
    pub data_policy: ProviderDataPolicy,
    pub rights_policy: ProviderRightsPolicy,
    pub local_requirements: BTreeSet<CanonicalText>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProviderCapability {
    pub input_schema_hash: Sha256Digest,
    pub output_schema_hash: Sha256Digest,
    pub modes: BTreeSet<ExecutionMode>,
    pub deterministic: Determinism,
    pub editability: Editability,
    pub limits: BTreeMap<CanonicalText, u64>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionMode {
    Sync,
    Async,
    Stream,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Determinism {
    Deterministic,
    SeededBestEffort,
    NondeterministicRecorded,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Editability {
    Structured,
    Stems,
    StereoOnly,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProviderDataPolicy {
    pub network_used: bool,
    pub retention_seconds: Option<u64>,
    pub training_use: TrainingUse,
    pub regions: BTreeSet<CanonicalText>,
    pub context_minimized: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrainingUse {
    None,
    OptInOnly,
    ProviderPolicyReview,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProviderRightsPolicy {
    pub required_actions: BTreeSet<crate::RightAction>,
    pub voice_consent_required: bool,
    pub style_pack_required: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AiJob {
    pub job_id: AiJobId,
    pub trace_id: TraceId,
    pub idempotency_hash: Sha256Digest,
    pub recipe_id: RecipeId,
    pub provider_id: CanonicalText,
    pub provider_version: CanonicalText,
    pub provider_descriptor_hash: Sha256Digest,
    pub capability: CapabilityId,
    pub provider_payload_hash: Sha256Digest,
    pub input_hashes: Vec<Sha256Digest>,
    pub policy_decision_id: PolicyDecisionId,
    pub state: JobState,
    pub seed: u64,
    pub partial_output_hashes: Vec<Sha256Digest>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    Created,
    Validated,
    PolicyOk,
    Planned,
    Queued,
    Running,
    Normalizing,
    Evaluating,
    Succeeded,
    Failed,
    Cancelled,
    Rejected,
    Expired,
}

impl JobState {
    pub const fn allows_transition_to(self, next: Self) -> bool {
        use JobState::{
            Cancelled, Created, Evaluating, Expired, Failed, Normalizing, Planned, PolicyOk,
            Queued, Rejected, Running, Succeeded, Validated,
        };

        matches!(
            (self, next),
            (Created, Validated | Cancelled | Rejected | Expired)
                | (Validated, PolicyOk | Rejected | Cancelled | Expired)
                | (PolicyOk, Planned | Rejected | Cancelled | Expired)
                | (Planned, Queued | Cancelled | Expired)
                | (Queued, Running | Failed | Cancelled | Expired)
                | (Running, Normalizing | Failed | Cancelled | Expired)
                | (Normalizing, Evaluating | Failed | Cancelled)
                | (Evaluating, Succeeded | Failed | Cancelled)
        )
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct JobTransition {
    pub job_id: AiJobId,
    pub from: JobState,
    pub to: JobState,
    pub trace_id: TraceId,
    pub reason_code: CanonicalText,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Generation {
    pub generation_id: GenerationId,
    pub job_id: AiJobId,
    pub recipe_id: RecipeId,
    pub input_asset_ids: Vec<AssetId>,
    pub input_hashes: Vec<Sha256Digest>,
    pub provider_id: CanonicalText,
    pub provider_version: CanonicalText,
    pub model_id: CanonicalText,
    pub parameters: CanonicalValue,
    pub seed: u64,
    pub policy_decision_id: PolicyDecisionId,
    pub rights_record_versions: BTreeSet<(RightsRecordId, u32)>,
    pub output_asset_ids: Vec<AssetId>,
    pub output_hashes: Vec<Sha256Digest>,
    pub provenance_node_ids: Vec<ProvenanceNodeId>,
    pub evaluation_ids: Vec<EvaluationId>,
    pub network_used: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProviderExecutionResult {
    pub job_id: AiJobId,
    pub state: JobState,
    pub outputs: Vec<ProviderOutputArtifact>,
    pub provider_payload_hash: Sha256Digest,
    pub network_used: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProviderExecutionRequest {
    pub job_id: AiJobId,
    pub trace_id: TraceId,
    pub provider_id: CanonicalText,
    pub provider_version: CanonicalText,
    pub provider_descriptor_hash: Sha256Digest,
    pub capability: CapabilityId,
    pub provider_payload_hash: Sha256Digest,
    pub input_hashes: Vec<Sha256Digest>,
    pub policy_decision_id: PolicyDecisionId,
    pub credential_reference: Option<CanonicalText>,
    pub network_allowed: bool,
    pub allowed_egress_destinations: BTreeSet<CanonicalText>,
    pub seed: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProviderOutputArtifact {
    pub content_hash: Sha256Digest,
    pub byte_length: u64,
    pub media_kind: crate::MediaKind,
}

#[cfg(test)]
mod tests {
    use super::JobState;

    #[test]
    fn job_state_machine_accepts_only_declared_edges() {
        assert!(JobState::Created.allows_transition_to(JobState::Validated));
        assert!(JobState::Running.allows_transition_to(JobState::Normalizing));
        assert!(JobState::Evaluating.allows_transition_to(JobState::Succeeded));
        assert!(!JobState::Created.allows_transition_to(JobState::Succeeded));
        assert!(!JobState::Succeeded.allows_transition_to(JobState::Running));
    }
}
