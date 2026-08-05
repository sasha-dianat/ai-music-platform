use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    ActorId, AssetId, CanonicalText, CanonicalValue, ExportAuthorizationId, ExportManifestId,
    PolicyDecisionId, ProjectId, ProvenanceNodeId, RecipeId, RightsRecordId, SampleDuration,
    SamplePosition, Sha256Digest, TraceId, UtcTimestamp,
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RightsRecord {
    pub record_id: RightsRecordId,
    pub revision: u32,
    pub subject: RightsSubject,
    pub right_type: RightType,
    pub grantor: CanonicalText,
    pub grantee: CanonicalText,
    pub actions: BTreeSet<RightAction>,
    pub commercial_use: CommercialScope,
    pub territories: BTreeSet<CanonicalText>,
    pub effective_at: Option<UtcTimestamp>,
    pub expires_at: Option<UtcTimestamp>,
    pub attribution: Vec<Obligation>,
    pub sublicensing_allowed: bool,
    pub provider_restrictions: BTreeSet<CanonicalText>,
    pub evidence: RightsEvidence,
    pub revocation: Option<Revocation>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RightsSubject {
    Asset {
        asset_id: AssetId,
        content_hash: Sha256Digest,
    },
    Contribution {
        asset_id: AssetId,
        start: SamplePosition,
        duration: SampleDuration,
    },
    VoicePersona {
        subject_id: CanonicalText,
    },
    StylePack {
        pack_id: CanonicalText,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RightType {
    Composition,
    Recording,
    Voice,
    Style,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RightAction {
    PrivateEdit,
    ProviderProcess,
    Transform,
    Share,
    ExportMaster,
    ExportStems,
    ExportMidi,
    ExportDawProject,
    CommercialRelease,
    Distribution,
    Sublicense,
    Train,
    IndexContribution,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CommercialScope {
    NonCommercialOnly,
    CommercialAllowed,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RightsEvidence {
    pub evidence_hash: Sha256Digest,
    pub evidence_type: EvidenceType,
    pub status: EvidenceStatus,
    pub issuer: Option<CanonicalText>,
    pub reviewer: Option<ActorId>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceType {
    UserDeclaration,
    LicenseDocument,
    PublicDomainRecord,
    ConsentDocument,
    IssuerAssertion,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceStatus {
    SelfDeclared,
    DocumentAttached,
    IssuerVerified,
    Reviewed,
    VerificationUnavailable,
    Expired,
    Revoked,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Revocation {
    pub revoked_at: UtcTimestamp,
    pub source: CanonicalText,
    pub reason_code: CanonicalText,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Obligation {
    pub code: CanonicalText,
    pub text: CanonicalText,
    pub acknowledgement_required: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PolicyRequest {
    pub project_id: ProjectId,
    pub project_tree_hash: Sha256Digest,
    pub action: RightAction,
    pub mode: ExportMode,
    pub territory: CanonicalText,
    pub evaluated_at: UtcTimestamp,
    pub requestor_id: ActorId,
    pub trace_id: TraceId,
    pub contributing_asset_ids: BTreeSet<AssetId>,
    pub rights_record_versions: BTreeSet<(RightsRecordId, u32)>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportMode {
    PrivateExperiment,
    CommercialRelease,
    Distribution,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PolicyDecision {
    pub decision_id: PolicyDecisionId,
    pub policy_id: CanonicalText,
    pub policy_version: CanonicalText,
    pub project_tree_hash: Sha256Digest,
    pub action: RightAction,
    pub mode: ExportMode,
    pub territory: CanonicalText,
    pub requestor_id: ActorId,
    pub trace_id: TraceId,
    pub status: PolicyStatus,
    pub evaluated_rights: BTreeSet<(RightsRecordId, u32)>,
    pub reason_codes: BTreeSet<CanonicalText>,
    pub obligations: Vec<Obligation>,
    pub missing_requirements: BTreeSet<CanonicalText>,
    pub issued_at: UtcTimestamp,
    pub expires_at: UtcTimestamp,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicyStatus {
    Allow,
    AllowWithObligations,
    Deny,
    Review,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ExportSpec {
    pub format: ExportFormat,
    pub mode: ExportMode,
    pub range_start: SamplePosition,
    pub duration: SampleDuration,
    pub selected_track_ids: Vec<crate::TrackId>,
    pub sample_rate: crate::SampleRate,
    pub channel_layout: crate::ChannelLayout,
    pub bit_depth: BitDepth,
    pub render_block_frames: u32,
    pub dither: DitherMode,
    pub clipping_policy: ClippingPolicy,
    pub purpose: CanonicalText,
    pub recipient: Option<CanonicalText>,
    pub deterministic_seed: u64,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    WavMaster,
    WavStems,
    MidiType1Skeleton,
    DawProjectSkeleton,
    CollectedProject,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BitDepth {
    Float32,
    Pcm24,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DitherMode {
    None,
    TpdfV1,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ClippingPolicy {
    Fail,
    AllowAndReport,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ExportAuthorizationRecord {
    pub authorization_id: ExportAuthorizationId,
    pub policy_decision_id: PolicyDecisionId,
    pub policy_id: CanonicalText,
    pub policy_version: CanonicalText,
    pub requestor_id: ActorId,
    pub trace_id: TraceId,
    pub project_tree_hash: Sha256Digest,
    pub export_spec_hash: Sha256Digest,
    pub contribution_hashes: BTreeSet<Sha256Digest>,
    pub rights_record_versions: BTreeSet<(RightsRecordId, u32)>,
    pub obligations_hash: Sha256Digest,
    pub issued_at: UtcTimestamp,
    pub expires_at: UtcTimestamp,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SourceContribution {
    pub asset_id: AssetId,
    pub asset_hash: Sha256Digest,
    pub source_start: crate::FrameCount,
    pub duration: SampleDuration,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProvenanceNode {
    pub node_id: ProvenanceNodeId,
    pub parent_node_ids: Vec<ProvenanceNodeId>,
    pub source_contributions: Vec<SourceContribution>,
    pub action: CanonicalText,
    pub algorithm_id: CanonicalText,
    pub algorithm_version: CanonicalText,
    pub recipe_id: Option<RecipeId>,
    pub provider_id: Option<CanonicalText>,
    pub provider_version: Option<CanonicalText>,
    pub model_id: Option<CanonicalText>,
    pub parameters: CanonicalValue,
    pub seed: Option<u64>,
    pub redacted_payload_hash: Option<Sha256Digest>,
    pub policy_decision_id: Option<PolicyDecisionId>,
    pub rights_record_versions: BTreeSet<(RightsRecordId, u32)>,
    pub output_hashes: Vec<Sha256Digest>,
    pub network_used: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ExportManifest {
    pub manifest_id: ExportManifestId,
    pub project_id: ProjectId,
    pub project_tree_hash: Sha256Digest,
    pub export_spec_hash: Sha256Digest,
    pub artifact_hashes: Vec<Sha256Digest>,
    pub provenance_node_ids: Vec<ProvenanceNodeId>,
    pub policy_decision_id: PolicyDecisionId,
    pub rights_record_versions: BTreeSet<(RightsRecordId, u32)>,
    pub obligations: Vec<Obligation>,
    pub claims: BTreeMap<CanonicalText, CanonicalValue>,
    pub limitations: Vec<CanonicalText>,
    pub tool_version: CanonicalText,
}
