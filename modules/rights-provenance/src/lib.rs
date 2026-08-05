//! Rights evaluation, authorization, freshness checking, and a fail-closed publication boundary.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    io::{Read, Write},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use amp_types::{
    AssetId, CanonicalText, CommercialScope, ContractError, EXPORT_SPEC_DOMAIN_V1, ErrorCode,
    EvidenceStatus, ExportAuthorizationId, ExportAuthorizationRecord, ExportFormat, ExportMode,
    ExportSpec, Obligation, PolicyDecision, PolicyDecisionId, PolicyRequest, PolicyStatus,
    ProjectState, RightAction, RightType, RightsPolicyEngine, RightsRecord, RightsRecordId,
    RightsSubject, Sha256Digest, UtcTimestamp, hash_canonical,
};

const POLICY_ID: &str = "amp.r0-rights";
const POLICY_VERSION: &str = "1";
const DECISION_TTL_SECONDS: i64 = 300;
const OBLIGATIONS_DOMAIN_V1: &[u8] = b"amp-export-obligations\0v1\0";

/// Supplies time to policy and freshness checks without hiding nondeterminism in tests.
pub trait Clock: Send + Sync + fmt::Debug {
    /// Returns current UTC.
    ///
    /// # Errors
    ///
    /// Returns a contract error if the platform time cannot be represented.
    fn now(&self) -> Result<UtcTimestamp, ContractError>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Result<UtcTimestamp, ContractError> {
        let duration = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_| {
            ContractError::new(ErrorCode::InvalidTimestamp, "clock.before_epoch", false)
        })?;
        UtcTimestamp::new(
            i64::try_from(duration.as_secs())
                .map_err(|_| ContractError::new(ErrorCode::NumericOverflow, "clock", false))?,
            duration.subsec_nanos(),
        )
    }
}

/// Versioned rule profile defining independently required right dimensions per action.
#[derive(Clone, Debug)]
pub struct PolicyProfile {
    required_dimensions: BTreeMap<RightAction, BTreeSet<RightType>>,
}

impl PolicyProfile {
    pub fn r0() -> Self {
        let creation_rights = BTreeSet::from([RightType::Composition, RightType::Recording]);
        let mut required_dimensions = BTreeMap::new();
        for action in [
            RightAction::ProviderProcess,
            RightAction::Transform,
            RightAction::Share,
            RightAction::ExportMaster,
            RightAction::ExportStems,
            RightAction::ExportMidi,
            RightAction::ExportDawProject,
            RightAction::CommercialRelease,
            RightAction::Distribution,
            RightAction::Sublicense,
            RightAction::Train,
            RightAction::IndexContribution,
        ] {
            required_dimensions.insert(action, creation_rights.clone());
        }
        Self {
            required_dimensions,
        }
    }

    /// Adds a required independent dimension, including voice or style, for an action.
    #[must_use]
    pub fn require(mut self, action: RightAction, right_type: RightType) -> Self {
        self.required_dimensions
            .entry(action)
            .or_default()
            .insert(right_type);
        self
    }

    fn dimensions(&self, action: RightAction) -> BTreeSet<RightType> {
        self.required_dimensions
            .get(&action)
            .cloned()
            .unwrap_or_default()
    }
}

impl Default for PolicyProfile {
    fn default() -> Self {
        Self::r0()
    }
}

/// Fail-closed R0 policy implementation. Authorization records remain audit data, not permits.
#[derive(Clone, Debug)]
pub struct R0RightsPolicyEngine {
    clock: Arc<dyn Clock>,
    profile: PolicyProfile,
}

impl R0RightsPolicyEngine {
    pub fn new() -> Self {
        Self::with_clock(PolicyProfile::r0(), Arc::new(SystemClock))
    }

    pub fn with_clock(profile: PolicyProfile, clock: Arc<dyn Clock>) -> Self {
        Self { clock, profile }
    }

    #[allow(clippy::too_many_arguments)]
    fn evaluate_at(
        &self,
        project: &ProjectState,
        action: RightAction,
        mode: ExportMode,
        territory: &CanonicalText,
        at: UtcTimestamp,
        contributors: &BTreeSet<AssetId>,
        record_versions: &BTreeSet<(RightsRecordId, u32)>,
    ) -> Result<Evaluation, ContractError> {
        let records = resolve_records(project, record_versions)?;
        let mut missing = BTreeSet::new();
        let mut hard_denials = BTreeSet::new();
        let mut obligations = BTreeMap::<CanonicalText, Obligation>::new();

        if contributors.is_empty() && action != RightAction::ExportMidi {
            missing.insert(static_text("MISSING_CONTRIBUTION")?);
        }
        for asset_id in contributors {
            if !project.assets.contains_key(asset_id) {
                missing.insert(static_text("MISSING_CONTRIBUTING_ASSET")?);
            }
        }

        for dimension in self.profile.dimensions(action) {
            if matches!(dimension, RightType::Composition | RightType::Recording) {
                for asset_id in contributors {
                    evaluate_required_record(
                        project,
                        &records,
                        dimension,
                        Some(*asset_id),
                        action,
                        mode,
                        territory,
                        at,
                        &mut missing,
                        &mut hard_denials,
                        &mut obligations,
                    )?;
                }
            } else {
                evaluate_required_record(
                    project,
                    &records,
                    dimension,
                    None,
                    action,
                    mode,
                    territory,
                    at,
                    &mut missing,
                    &mut hard_denials,
                    &mut obligations,
                )?;
            }
        }

        let status = if !hard_denials.is_empty() {
            PolicyStatus::Deny
        } else if !missing.is_empty() {
            PolicyStatus::Review
        } else if obligations.is_empty() {
            PolicyStatus::Allow
        } else {
            PolicyStatus::AllowWithObligations
        };
        let mut reason_codes = hard_denials;
        reason_codes.extend(missing.iter().cloned());
        match status {
            PolicyStatus::Allow => {
                reason_codes.insert(static_text("RIGHTS_VERIFIED")?);
            }
            PolicyStatus::AllowWithObligations => {
                reason_codes.insert(static_text("RIGHTS_WITH_OBLIGATIONS")?);
            }
            PolicyStatus::Deny | PolicyStatus::Review => {}
        }
        Ok(Evaluation {
            status,
            reason_codes,
            missing_requirements: missing,
            obligations: obligations.into_values().collect(),
        })
    }

    fn revalidate_with_territory(
        &self,
        project: &ProjectState,
        spec: &ExportSpec,
        authorization: &ExportAuthorizationRecord,
        territory: &CanonicalText,
    ) -> Result<(), ContractError> {
        self.revalidate_export(project, spec, authorization)?;
        let evaluation = self.evaluate_at(
            project,
            right_action_for_export(spec.format),
            spec.mode,
            territory,
            self.clock.now()?,
            &contributing_assets(project, spec)?,
            &authorization.rights_record_versions,
        )?;
        if !allows_export(evaluation.status)
            || obligations_hash(&evaluation.obligations)? != authorization.obligations_hash
        {
            return Err(unauthorized("export_authorization.rights_changed"));
        }
        Ok(())
    }
}

impl Default for R0RightsPolicyEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl RightsPolicyEngine for R0RightsPolicyEngine {
    fn evaluate(
        &self,
        project: &ProjectState,
        request: &PolicyRequest,
    ) -> Result<PolicyDecision, ContractError> {
        let tree_hash = project
            .tree_hash()
            .map_err(|_| invalid_schema("policy.project"))?;
        if request.project_id != project.project_id || request.project_tree_hash != tree_hash {
            return Err(ContractError::new(
                ErrorCode::StaleBase,
                "policy.project_tree_hash",
                false,
            ));
        }
        let evaluation = self.evaluate_at(
            project,
            request.action,
            request.mode,
            &request.territory,
            request.evaluated_at,
            &request.contributing_asset_ids,
            &request.rights_record_versions,
        )?;
        Ok(PolicyDecision {
            decision_id: PolicyDecisionId::new_v7(),
            policy_id: static_text(POLICY_ID)?,
            policy_version: static_text(POLICY_VERSION)?,
            project_tree_hash: tree_hash,
            action: request.action,
            mode: request.mode,
            territory: request.territory.clone(),
            requestor_id: request.requestor_id,
            trace_id: request.trace_id,
            status: evaluation.status,
            evaluated_rights: request.rights_record_versions.clone(),
            reason_codes: evaluation.reason_codes,
            obligations: evaluation.obligations,
            missing_requirements: evaluation.missing_requirements,
            issued_at: request.evaluated_at,
            expires_at: add_seconds(request.evaluated_at, DECISION_TTL_SECONDS)?,
        })
    }

    fn authorize_export(
        &self,
        project: &ProjectState,
        spec: &ExportSpec,
        decision: &PolicyDecision,
    ) -> Result<ExportAuthorizationRecord, ContractError> {
        let now = self.clock.now()?;
        let tree_hash = project
            .tree_hash()
            .map_err(|_| invalid_schema("export.project"))?;
        let action = right_action_for_export(spec.format);
        if decision.policy_id.as_str() != POLICY_ID
            || decision.policy_version.as_str() != POLICY_VERSION
            || decision.project_tree_hash != tree_hash
            || decision.action != action
            || decision.mode != spec.mode
            || !allows_export(decision.status)
            || !decision.missing_requirements.is_empty()
            || timestamp_ge(now, decision.expires_at)
        {
            return Err(unauthorized("export_authorization.decision"));
        }
        let contributors = contributing_assets(project, spec)?;
        let evaluation = self.evaluate_at(
            project,
            action,
            spec.mode,
            &decision.territory,
            now,
            &contributors,
            &decision.evaluated_rights,
        )?;
        if !allows_export(evaluation.status) || evaluation.obligations != decision.obligations {
            return Err(unauthorized("export_authorization.fresh_rights"));
        }
        let rights_expiry = resolve_records(project, &decision.evaluated_rights)?
            .into_iter()
            .filter_map(|record| record.expires_at)
            .reduce(min_timestamp);
        let mut expires_at =
            min_timestamp(decision.expires_at, add_seconds(now, DECISION_TTL_SECONDS)?);
        if let Some(rights_expiry) = rights_expiry {
            expires_at = min_timestamp(expires_at, rights_expiry);
        }
        Ok(ExportAuthorizationRecord {
            authorization_id: ExportAuthorizationId::new_v7(),
            policy_decision_id: decision.decision_id,
            policy_id: decision.policy_id.clone(),
            policy_version: decision.policy_version.clone(),
            requestor_id: decision.requestor_id,
            trace_id: decision.trace_id,
            project_tree_hash: tree_hash,
            export_spec_hash: hash_canonical(EXPORT_SPEC_DOMAIN_V1, spec)
                .map_err(|_| invalid_schema("export.spec"))?,
            contribution_hashes: contribution_hashes(project, &contributors)?,
            rights_record_versions: decision.evaluated_rights.clone(),
            obligations_hash: obligations_hash(&decision.obligations)?,
            issued_at: now,
            expires_at,
        })
    }

    fn revalidate_export(
        &self,
        project: &ProjectState,
        spec: &ExportSpec,
        authorization: &ExportAuthorizationRecord,
    ) -> Result<(), ContractError> {
        let now = self.clock.now()?;
        let tree_hash = project
            .tree_hash()
            .map_err(|_| invalid_schema("export.project"))?;
        let spec_hash = hash_canonical(EXPORT_SPEC_DOMAIN_V1, spec)
            .map_err(|_| invalid_schema("export.spec"))?;
        let contributors = contributing_assets(project, spec)?;
        if authorization.policy_id.as_str() != POLICY_ID
            || authorization.policy_version.as_str() != POLICY_VERSION
            || authorization.project_tree_hash != tree_hash
            || authorization.export_spec_hash != spec_hash
            || authorization.contribution_hashes != contribution_hashes(project, &contributors)?
            || timestamp_ge(now, authorization.expires_at)
            || timestamp_ge(authorization.issued_at, authorization.expires_at)
        {
            return Err(unauthorized("export_authorization.revalidate"));
        }
        for record in resolve_records(project, &authorization.rights_record_versions)? {
            if record.evidence.status == EvidenceStatus::Expired
                || record.evidence.status == EvidenceStatus::Revoked
                || record
                    .expires_at
                    .is_some_and(|expiry| timestamp_ge(now, expiry))
                || record
                    .revocation
                    .as_ref()
                    .is_some_and(|revocation| timestamp_ge(now, revocation.revoked_at))
                || record
                    .effective_at
                    .is_some_and(|effective| timestamp_lt(now, effective))
            {
                return Err(unauthorized("export_authorization.right_freshness"));
            }
        }
        Ok(())
    }
}

/// Owns the private runtime permit and the only publication path in this module.
#[derive(Debug)]
pub struct AuthorizedExportService {
    engine: R0RightsPolicyEngine,
    permits: Mutex<BTreeMap<ExportAuthorizationId, RuntimeExportPermit>>,
}

/// Deliberately private and non-serializable. It cannot be reconstructed from an audit record.
#[derive(Clone, Debug)]
struct RuntimeExportPermit {
    record: ExportAuthorizationRecord,
    territory: CanonicalText,
}

impl AuthorizedExportService {
    pub fn new(engine: R0RightsPolicyEngine) -> Self {
        Self {
            engine,
            permits: Mutex::new(BTreeMap::new()),
        }
    }

    /// Creates an audit record and a process-local runtime permit.
    ///
    /// # Errors
    ///
    /// Returns a contract error when rights fail or permit storage is unavailable.
    pub fn authorize(
        &self,
        project: &ProjectState,
        spec: &ExportSpec,
        decision: &PolicyDecision,
    ) -> Result<ExportAuthorizationRecord, ContractError> {
        let record = self.engine.authorize_export(project, spec, decision)?;
        self.permits
            .lock()
            .map_err(|_| storage("export_permits"))?
            .insert(
                record.authorization_id,
                RuntimeExportPermit {
                    record: record.clone(),
                    territory: decision.territory.clone(),
                },
            );
        Ok(record)
    }

    /// Revalidates after staging, then copies to a caller-scoped destination exactly once.
    ///
    /// # Errors
    ///
    /// Returns a contract error for a missing/replayed permit, any bound-state change, expiry,
    /// rights change, or I/O failure.
    pub fn publish(
        &self,
        project: &ProjectState,
        spec: &ExportSpec,
        authorization: &ExportAuthorizationRecord,
        staged: &mut dyn Read,
        destination: &mut dyn Write,
    ) -> Result<u64, ContractError> {
        let permit = self
            .permits
            .lock()
            .map_err(|_| storage("export_permits"))?
            .get(&authorization.authorization_id)
            .cloned()
            .ok_or_else(|| unauthorized("export_permit.missing"))?;
        if permit.record != *authorization {
            return Err(unauthorized("export_permit.record_mismatch"));
        }
        self.engine
            .revalidate_with_territory(project, spec, authorization, &permit.territory)?;
        let written = std::io::copy(staged, destination)
            .map_err(|_| ContractError::new(ErrorCode::Io, "export.publish", true))?;
        self.permits
            .lock()
            .map_err(|_| storage("export_permits"))?
            .remove(&authorization.authorization_id);
        Ok(written)
    }
}

#[derive(Debug)]
struct Evaluation {
    status: PolicyStatus,
    reason_codes: BTreeSet<CanonicalText>,
    missing_requirements: BTreeSet<CanonicalText>,
    obligations: Vec<Obligation>,
}

#[derive(Debug)]
enum RecordValidity {
    Strong,
    SelfDeclared(Obligation),
    Denied(CanonicalText),
}

#[allow(clippy::too_many_arguments)]
fn evaluate_required_record(
    project: &ProjectState,
    records: &[&RightsRecord],
    dimension: RightType,
    asset_id: Option<AssetId>,
    action: RightAction,
    mode: ExportMode,
    territory: &CanonicalText,
    at: UtcTimestamp,
    missing: &mut BTreeSet<CanonicalText>,
    hard_denials: &mut BTreeSet<CanonicalText>,
    obligations: &mut BTreeMap<CanonicalText, Obligation>,
) -> Result<(), ContractError> {
    let candidates = records
        .iter()
        .copied()
        .filter(|record| {
            record.right_type == dimension
                && subject_matches_dimension(record)
                && asset_id.is_none_or(|id| record_covers_asset(project, record, id))
        })
        .collect::<Vec<_>>();
    if candidates.is_empty() {
        missing.insert(static_text(match dimension {
            RightType::Composition => "MISSING_COMPOSITION_RIGHT",
            RightType::Recording => "MISSING_RECORDING_RIGHT",
            RightType::Voice => "MISSING_VOICE_RIGHT",
            RightType::Style => "MISSING_STYLE_RIGHT",
        })?);
        return Ok(());
    }

    let mut candidate_denials = BTreeSet::new();
    for record in candidates {
        match validate_record(record, action, mode, territory, at)? {
            RecordValidity::Strong => {
                add_obligations(obligations, &record.attribution);
                return Ok(());
            }
            RecordValidity::SelfDeclared(obligation) => {
                add_obligations(obligations, &record.attribution);
                obligations.insert(obligation.code.clone(), obligation);
                return Ok(());
            }
            RecordValidity::Denied(reason) => {
                candidate_denials.insert(reason);
            }
        }
    }
    hard_denials.extend(candidate_denials);
    Ok(())
}

fn validate_record(
    record: &RightsRecord,
    action: RightAction,
    mode: ExportMode,
    territory: &CanonicalText,
    at: UtcTimestamp,
) -> Result<RecordValidity, ContractError> {
    if record.evidence.status == EvidenceStatus::Expired
        || record
            .expires_at
            .is_some_and(|expiry| timestamp_ge(at, expiry))
    {
        return Ok(RecordValidity::Denied(static_text("RIGHT_EXPIRED")?));
    }
    if record.evidence.status == EvidenceStatus::Revoked
        || record
            .revocation
            .as_ref()
            .is_some_and(|revocation| timestamp_ge(at, revocation.revoked_at))
    {
        return Ok(RecordValidity::Denied(static_text("RIGHT_REVOKED")?));
    }
    if record
        .effective_at
        .is_some_and(|effective| timestamp_lt(at, effective))
    {
        return Ok(RecordValidity::Denied(static_text("RIGHT_NOT_EFFECTIVE")?));
    }
    if !record.actions.contains(&action)
        || (!record.territories.contains(territory)
            && !record
                .territories
                .iter()
                .any(|value| value.as_str() == "worldwide"))
        || (action == RightAction::Sublicense && !record.sublicensing_allowed)
    {
        return Ok(RecordValidity::Denied(static_text("RIGHT_SCOPE_MISMATCH")?));
    }
    if !record.provider_restrictions.is_empty() && action == RightAction::ProviderProcess {
        return Ok(RecordValidity::Denied(static_text(
            "PROVIDER_RESTRICTION_UNRESOLVED",
        )?));
    }
    if matches!(
        mode,
        ExportMode::CommercialRelease | ExportMode::Distribution
    ) && (record.commercial_use != CommercialScope::CommercialAllowed
        || !record.actions.contains(&RightAction::CommercialRelease)
        || (mode == ExportMode::Distribution
            && !record.actions.contains(&RightAction::Distribution)))
    {
        return Ok(RecordValidity::Denied(static_text(
            "COMMERCIAL_SCOPE_MISMATCH",
        )?));
    }
    if record.evidence.status == EvidenceStatus::SelfDeclared {
        if mode != ExportMode::PrivateExperiment {
            return Ok(RecordValidity::Denied(static_text(
                "COMMERCIAL_EVIDENCE_INSUFFICIENT",
            )?));
        }
        return Ok(RecordValidity::SelfDeclared(Obligation {
            code: static_text("UNVERIFIED_SELF_DECLARATION")?,
            text: static_text("Rights are self-declared and not independently verified")?,
            acknowledgement_required: true,
        }));
    }
    if matches!(
        mode,
        ExportMode::CommercialRelease | ExportMode::Distribution
    ) && !matches!(
        record.evidence.status,
        EvidenceStatus::IssuerVerified | EvidenceStatus::Reviewed
    ) {
        return Ok(RecordValidity::Denied(static_text(
            "COMMERCIAL_EVIDENCE_INSUFFICIENT",
        )?));
    }
    if record.evidence.status == EvidenceStatus::VerificationUnavailable {
        return Ok(RecordValidity::Denied(static_text(
            "EVIDENCE_VERIFICATION_UNAVAILABLE",
        )?));
    }
    Ok(RecordValidity::Strong)
}

fn subject_matches_dimension(record: &RightsRecord) -> bool {
    matches!(
        (&record.right_type, &record.subject),
        (
            RightType::Composition | RightType::Recording,
            RightsSubject::Asset { .. } | RightsSubject::Contribution { .. }
        ) | (RightType::Voice, RightsSubject::VoicePersona { .. })
            | (RightType::Style, RightsSubject::StylePack { .. })
    )
}

fn record_covers_asset(project: &ProjectState, record: &RightsRecord, asset_id: AssetId) -> bool {
    match record.subject {
        RightsSubject::Asset {
            asset_id: id,
            content_hash,
        } => {
            id == asset_id
                && project
                    .assets
                    .get(&id)
                    .is_some_and(|asset| asset.content_hash == content_hash)
        }
        RightsSubject::Contribution {
            asset_id: id,
            start,
            duration,
        } => {
            id == asset_id
                && duration.0 > 0
                && start.0 >= 0
                && project.assets.get(&id).is_some_and(|asset| {
                    asset.audio_properties.as_ref().is_some_and(|properties| {
                        u64::try_from(start.0)
                            .ok()
                            .and_then(|start| start.checked_add(duration.0))
                            .is_some_and(|end| end <= properties.frame_count.0)
                    })
                })
        }
        RightsSubject::VoicePersona { .. } | RightsSubject::StylePack { .. } => false,
    }
}

fn resolve_records<'a>(
    project: &'a ProjectState,
    versions: &BTreeSet<(RightsRecordId, u32)>,
) -> Result<Vec<&'a RightsRecord>, ContractError> {
    versions
        .iter()
        .map(|(id, revision)| {
            project
                .rights_records
                .get(id)
                .and_then(|records| records.get(revision))
                .ok_or_else(|| {
                    ContractError::new(
                        ErrorCode::RightsReviewRequired,
                        "rights_record.version",
                        false,
                    )
                })
        })
        .collect()
}

fn contributing_assets(
    project: &ProjectState,
    spec: &ExportSpec,
) -> Result<BTreeSet<AssetId>, ContractError> {
    if spec.format == ExportFormat::CollectedProject {
        return Ok(project.assets.keys().copied().collect());
    }
    let selected = spec
        .selected_track_ids
        .iter()
        .copied()
        .collect::<BTreeSet<_>>();
    if selected.len() != spec.selected_track_ids.len() {
        return Err(invalid_schema("export.selected_track_ids"));
    }
    let mut found = BTreeSet::new();
    let mut assets = BTreeSet::new();
    for sequence in project.sequences.values() {
        for track_id in &selected {
            if let Some(track) = sequence.tracks.get(track_id) {
                if !found.insert(*track_id) {
                    return Err(invalid_schema("export.track_identity"));
                }
                assets.extend(track.clips.values().map(|clip| clip.asset_id));
            }
        }
    }
    if found != selected {
        return Err(ContractError::new(
            ErrorCode::NotFound,
            "export.selected_track",
            false,
        ));
    }
    Ok(assets)
}

fn contribution_hashes(
    project: &ProjectState,
    contributors: &BTreeSet<AssetId>,
) -> Result<BTreeSet<Sha256Digest>, ContractError> {
    contributors
        .iter()
        .map(|id| {
            project
                .assets
                .get(id)
                .map(|asset| asset.content_hash)
                .ok_or_else(|| ContractError::new(ErrorCode::MissingAsset, "asset", false))
        })
        .collect()
}

pub const fn right_action_for_export(format: ExportFormat) -> RightAction {
    match format {
        ExportFormat::WavMaster => RightAction::ExportMaster,
        ExportFormat::WavStems => RightAction::ExportStems,
        ExportFormat::MidiType1Skeleton => RightAction::ExportMidi,
        ExportFormat::DawProjectSkeleton | ExportFormat::CollectedProject => {
            RightAction::ExportDawProject
        }
    }
}

fn add_obligations(target: &mut BTreeMap<CanonicalText, Obligation>, values: &[Obligation]) {
    target.extend(
        values
            .iter()
            .cloned()
            .map(|obligation| (obligation.code.clone(), obligation)),
    );
}

fn obligations_hash(obligations: &[Obligation]) -> Result<Sha256Digest, ContractError> {
    hash_canonical(OBLIGATIONS_DOMAIN_V1, &obligations)
        .map_err(|_| invalid_schema("export.obligations"))
}

fn allows_export(status: PolicyStatus) -> bool {
    matches!(
        status,
        PolicyStatus::Allow | PolicyStatus::AllowWithObligations
    )
}

fn add_seconds(timestamp: UtcTimestamp, seconds: i64) -> Result<UtcTimestamp, ContractError> {
    UtcTimestamp::new(
        timestamp
            .unix_seconds()
            .checked_add(seconds)
            .ok_or_else(|| ContractError::new(ErrorCode::NumericOverflow, "timestamp", false))?,
        timestamp.nanoseconds(),
    )
}

fn timestamp_lt(left: UtcTimestamp, right: UtcTimestamp) -> bool {
    (left.unix_seconds(), left.nanoseconds()) < (right.unix_seconds(), right.nanoseconds())
}

fn timestamp_ge(left: UtcTimestamp, right: UtcTimestamp) -> bool {
    !timestamp_lt(left, right)
}

fn min_timestamp(left: UtcTimestamp, right: UtcTimestamp) -> UtcTimestamp {
    if timestamp_lt(left, right) {
        left
    } else {
        right
    }
}

fn static_text(value: &'static str) -> Result<CanonicalText, ContractError> {
    CanonicalText::new(value)
}

fn invalid_schema(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::InvalidSchema, path, false)
}

fn unauthorized(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::UnauthorizedExport, path, false)
}

fn storage(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::Storage, path, true)
}

#[cfg(test)]
mod tests {
    use std::{
        collections::{BTreeMap, BTreeSet},
        io::Cursor,
        sync::{
            Arc,
            atomic::{AtomicI64, Ordering},
        },
    };

    use amp_types::{
        ActorId, Asset, AssetId, AssetOrigin, AudioProperties, BitDepth, ChannelLayout, Clip,
        ClipId, ClippingPolicy, CommercialScope, DitherMode, EvidenceStatus, EvidenceType,
        ExportFormat, ExportMode, ExportSpec, FrameCount, GainMilliDb, MediaKind, PolicyRequest,
        PolicyStatus, ProjectId, ProjectState, Revocation, RightAction, RightType, RightsEvidence,
        RightsPolicyEngine, RightsRecord, RightsRecordId, RightsSubject, SampleDuration,
        SamplePosition, SampleRate, Sequence, SequenceId, Sha256Digest, TraceId, Track, TrackId,
        TrackKind, UtcTimestamp,
    };

    use super::{AuthorizedExportService, Clock, PolicyProfile, R0RightsPolicyEngine};

    #[derive(Debug)]
    struct FixedClock(AtomicI64);

    impl FixedClock {
        fn set(&self, seconds: i64) {
            self.0.store(seconds, Ordering::SeqCst);
        }
    }

    impl Clock for FixedClock {
        fn now(&self) -> Result<UtcTimestamp, amp_types::ContractError> {
            UtcTimestamp::new(self.0.load(Ordering::SeqCst), 0)
        }
    }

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

    fn asset_record(
        id_suffix: u8,
        asset_id: AssetId,
        right_type: RightType,
        status: EvidenceStatus,
    ) -> RightsRecord {
        RightsRecord {
            record_id: id(id_suffix),
            revision: 1,
            subject: RightsSubject::Asset {
                asset_id,
                content_hash: Sha256Digest::of_bytes(b"source"),
            },
            right_type,
            grantor: text("fixture-author"),
            grantee: text("fixture-user"),
            actions: BTreeSet::from([
                RightAction::PrivateEdit,
                RightAction::ExportMaster,
                RightAction::CommercialRelease,
                RightAction::Distribution,
            ]),
            commercial_use: CommercialScope::CommercialAllowed,
            territories: BTreeSet::from([text("worldwide")]),
            effective_at: Some(UtcTimestamp::new(900, 0).expect("time")),
            expires_at: Some(UtcTimestamp::new(2_000, 0).expect("time")),
            attribution: Vec::new(),
            sublicensing_allowed: false,
            provider_restrictions: BTreeSet::new(),
            evidence: RightsEvidence {
                evidence_hash: Sha256Digest::of_bytes(b"evidence"),
                evidence_type: EvidenceType::UserDeclaration,
                status,
                issuer: None,
                reviewer: None,
            },
            revocation: None,
        }
    }

    fn subject_record(id_suffix: u8, right_type: RightType) -> RightsRecord {
        let subject = match right_type {
            RightType::Voice => RightsSubject::VoicePersona {
                subject_id: text("voice-owner"),
            },
            RightType::Style => RightsSubject::StylePack {
                pack_id: text("licensed-style-pack"),
            },
            RightType::Composition | RightType::Recording => unreachable!("subject fixture"),
        };
        let mut record = asset_record(id_suffix, id(1), right_type, EvidenceStatus::Reviewed);
        record.subject = subject;
        record
    }

    fn project(status: EvidenceStatus) -> (ProjectState, AssetId, TrackId) {
        let asset_id = id::<AssetId>(1);
        let track_id = id::<TrackId>(2);
        let clip_id = id::<ClipId>(3);
        let sequence_id = id::<SequenceId>(4);
        let records = [
            asset_record(5, asset_id, RightType::Composition, status),
            asset_record(6, asset_id, RightType::Recording, status),
        ];
        let track = Track {
            track_id,
            name: text("Audio"),
            kind: TrackKind::Audio,
            clip_order: vec![clip_id],
            clips: BTreeMap::from([(
                clip_id,
                Clip {
                    clip_id,
                    asset_id,
                    timeline_start: SamplePosition(0),
                    source_start: FrameCount(0),
                    duration: SampleDuration(480),
                    gain_millidb: GainMilliDb::UNITY,
                    fade_in: None,
                    fade_out: None,
                    muted: false,
                },
            )]),
            gain_millidb: GainMilliDb::UNITY,
            muted: false,
            opaque_device_state: Vec::new(),
        };
        let sequence = Sequence {
            sequence_id,
            name: text("Main"),
            track_order: vec![track_id],
            tracks: BTreeMap::from([(track_id, track)]),
            crossfades: BTreeMap::new(),
        };
        let rights_records = records
            .into_iter()
            .map(|record| (record.record_id, BTreeMap::from([(1, record)])))
            .collect();
        (
            ProjectState {
                schema_version: 1,
                project_id: id::<ProjectId>(7),
                name: text("Rights fixture"),
                sample_rate: SampleRate::new(48_000).expect("sample rate"),
                sequence_order: vec![sequence_id],
                sequences: BTreeMap::from([(sequence_id, sequence)]),
                assets: BTreeMap::from([(
                    asset_id,
                    Asset {
                        asset_id,
                        content_hash: Sha256Digest::of_bytes(b"source"),
                        byte_length: 6,
                        media_kind: MediaKind::Wav,
                        audio_properties: Some(AudioProperties {
                            sample_rate: SampleRate::new(48_000).expect("sample rate"),
                            channels: 1,
                            frame_count: FrameCount(480),
                            channel_layout: ChannelLayout::Mono,
                        }),
                        source_metadata_hash: None,
                        origin: AssetOrigin::Original,
                    },
                )]),
                prompt_families: BTreeMap::new(),
                recipes: BTreeMap::new(),
                generations: BTreeMap::new(),
                rights_records,
                provenance_nodes: BTreeMap::new(),
                opaque_extensions: BTreeMap::new(),
            },
            asset_id,
            track_id,
        )
    }

    fn export_spec(track_id: TrackId, mode: ExportMode) -> ExportSpec {
        ExportSpec {
            format: ExportFormat::WavMaster,
            mode,
            range_start: SamplePosition(0),
            duration: SampleDuration(480),
            selected_track_ids: vec![track_id],
            sample_rate: SampleRate::new(48_000).expect("sample rate"),
            channel_layout: ChannelLayout::Mono,
            bit_depth: BitDepth::Pcm24,
            render_block_frames: 128,
            dither: DitherMode::None,
            clipping_policy: ClippingPolicy::Fail,
            purpose: text("fixture"),
            recipient: None,
            deterministic_seed: 1,
        }
    }

    fn policy_request(
        project: &ProjectState,
        asset_id: AssetId,
        mode: ExportMode,
    ) -> PolicyRequest {
        PolicyRequest {
            project_id: project.project_id,
            project_tree_hash: project.tree_hash().expect("project hash"),
            action: RightAction::ExportMaster,
            mode,
            territory: text("worldwide"),
            evaluated_at: UtcTimestamp::new(1_000, 0).expect("time"),
            requestor_id: id::<ActorId>(8),
            trace_id: id::<TraceId>(9),
            contributing_asset_ids: BTreeSet::from([asset_id]),
            rights_record_versions: BTreeSet::from([
                (id::<RightsRecordId>(5), 1),
                (id::<RightsRecordId>(6), 1),
            ]),
        }
    }

    fn engine(clock: Arc<FixedClock>) -> R0RightsPolicyEngine {
        R0RightsPolicyEngine::with_clock(PolicyProfile::r0(), clock)
    }

    #[test]
    fn private_self_declaration_has_obligations_and_commercial_needs_stronger_evidence() {
        let (self_declared_project, asset_id, _) = project(EvidenceStatus::SelfDeclared);
        let engine = engine(Arc::new(FixedClock(AtomicI64::new(1_000))));
        let private = engine
            .evaluate(
                &self_declared_project,
                &policy_request(
                    &self_declared_project,
                    asset_id,
                    ExportMode::PrivateExperiment,
                ),
            )
            .expect("private decision");
        assert_eq!(private.status, PolicyStatus::AllowWithObligations);
        assert!(
            private
                .obligations
                .iter()
                .any(|item| item.acknowledgement_required)
        );
        let commercial = engine
            .evaluate(
                &self_declared_project,
                &policy_request(
                    &self_declared_project,
                    asset_id,
                    ExportMode::CommercialRelease,
                ),
            )
            .expect("commercial decision");
        assert_eq!(commercial.status, PolicyStatus::Deny);

        let (reviewed, asset_id, _) = project(EvidenceStatus::Reviewed);
        assert_eq!(
            engine
                .evaluate(
                    &reviewed,
                    &policy_request(&reviewed, asset_id, ExportMode::CommercialRelease),
                )
                .expect("reviewed decision")
                .status,
            PolicyStatus::Allow
        );
    }

    #[test]
    fn all_four_right_dimensions_are_independently_enforceable() {
        let (mut project, asset_id, _) = project(EvidenceStatus::Reviewed);
        for record in [
            subject_record(10, RightType::Voice),
            subject_record(11, RightType::Style),
        ] {
            project
                .rights_records
                .insert(record.record_id, BTreeMap::from([(1, record)]));
        }
        let mut request = policy_request(&project, asset_id, ExportMode::PrivateExperiment);
        request
            .rights_record_versions
            .extend([(id::<RightsRecordId>(10), 1), (id::<RightsRecordId>(11), 1)]);
        request.project_tree_hash = project.tree_hash().expect("project hash");
        let profile = PolicyProfile::r0()
            .require(RightAction::ExportMaster, RightType::Voice)
            .require(RightAction::ExportMaster, RightType::Style);
        let engine =
            R0RightsPolicyEngine::with_clock(profile, Arc::new(FixedClock(AtomicI64::new(1_000))));
        assert_eq!(
            engine
                .evaluate(&project, &request)
                .expect("all rights")
                .status,
            PolicyStatus::Allow
        );
        request
            .rights_record_versions
            .remove(&(id::<RightsRecordId>(11), 1));
        assert_eq!(
            engine
                .evaluate(&project, &request)
                .expect("missing style decision")
                .status,
            PolicyStatus::Review
        );
    }

    #[test]
    fn missing_expired_and_revoked_rights_fail_closed() {
        let (mut project, asset_id, _) = project(EvidenceStatus::Reviewed);
        let engine = engine(Arc::new(FixedClock(AtomicI64::new(1_000))));
        let mut missing = policy_request(&project, asset_id, ExportMode::PrivateExperiment);
        missing
            .rights_record_versions
            .remove(&(id::<RightsRecordId>(6), 1));
        assert_eq!(
            engine
                .evaluate(&project, &missing)
                .expect("missing decision")
                .status,
            PolicyStatus::Review
        );

        let composition = project
            .rights_records
            .get_mut(&id::<RightsRecordId>(5))
            .expect("record")
            .get_mut(&1)
            .expect("revision");
        composition.evidence.status = EvidenceStatus::Expired;
        let expired = policy_request(&project, asset_id, ExportMode::PrivateExperiment);
        assert_eq!(
            engine
                .evaluate(&project, &expired)
                .expect("expired decision")
                .status,
            PolicyStatus::Deny
        );
        let composition = project
            .rights_records
            .get_mut(&id::<RightsRecordId>(5))
            .expect("record")
            .get_mut(&1)
            .expect("revision");
        composition.evidence.status = EvidenceStatus::Reviewed;
        composition.revocation = Some(Revocation {
            revoked_at: UtcTimestamp::new(999, 0).expect("time"),
            source: text("issuer"),
            reason_code: text("WITHDRAWN"),
        });
        let revoked = policy_request(&project, asset_id, ExportMode::PrivateExperiment);
        assert_eq!(
            engine
                .evaluate(&project, &revoked)
                .expect("revoked decision")
                .status,
            PolicyStatus::Deny
        );
    }

    #[test]
    fn runtime_permit_invalidates_on_snapshot_spec_expiry_and_replay() {
        let (project, asset_id, track_id) = project(EvidenceStatus::Reviewed);
        let clock = Arc::new(FixedClock(AtomicI64::new(1_000)));
        let engine = engine(clock.clone());
        let decision = engine
            .evaluate(
                &project,
                &policy_request(&project, asset_id, ExportMode::PrivateExperiment),
            )
            .expect("decision");
        let service = AuthorizedExportService::new(engine);
        let spec = export_spec(track_id, ExportMode::PrivateExperiment);
        let authorization = service
            .authorize(&project, &spec, &decision)
            .expect("authorization");

        let mut changed_project = project.clone();
        changed_project.name = text("Changed");
        assert!(
            service
                .publish(
                    &changed_project,
                    &spec,
                    &authorization,
                    &mut Cursor::new(b"staged"),
                    &mut Vec::new(),
                )
                .is_err()
        );
        let mut changed_spec = spec.clone();
        changed_spec.deterministic_seed = 2;
        assert!(
            service
                .publish(
                    &project,
                    &changed_spec,
                    &authorization,
                    &mut Cursor::new(b"staged"),
                    &mut Vec::new(),
                )
                .is_err()
        );

        let mut output = Vec::new();
        assert_eq!(
            service
                .publish(
                    &project,
                    &spec,
                    &authorization,
                    &mut Cursor::new(b"staged"),
                    &mut output,
                )
                .expect("publish"),
            6
        );
        assert_eq!(output, b"staged");
        assert!(
            service
                .publish(
                    &project,
                    &spec,
                    &authorization,
                    &mut Cursor::new(b"again"),
                    &mut Vec::new(),
                )
                .is_err()
        );

        let authorization = service
            .authorize(&project, &spec, &decision)
            .expect("second authorization");
        clock.set(1_301);
        assert!(
            service
                .publish(
                    &project,
                    &spec,
                    &authorization,
                    &mut Cursor::new(b"late"),
                    &mut Vec::new(),
                )
                .is_err()
        );
    }
}
