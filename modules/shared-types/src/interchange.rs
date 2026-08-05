use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{CanonicalText, CanonicalValue, InterchangeReportId, Sha256Digest, hash_canonical};

pub const INTERCHANGE_SELECTION_DOMAIN_V1: &[u8] = b"amp-interchange-selection\0v1\0";

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct InterchangeItemIdentity {
    pub semantic_path: CanonicalText,
    pub feature_id: CanonicalText,
}

/// The independently constructed set of semantic elements selected for interchange.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct InterchangeSelection {
    pub schema_version: u32,
    pub identities: BTreeSet<InterchangeItemIdentity>,
}

impl InterchangeSelection {
    /// Hashes the selected identities using the frozen selection domain.
    ///
    /// # Errors
    ///
    /// Returns a canonicalization error if the selection cannot be encoded.
    pub fn selection_hash(&self) -> Result<Sha256Digest, crate::CanonicalError> {
        hash_canonical(INTERCHANGE_SELECTION_DOMAIN_V1, self)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct InterchangeReport {
    pub report_id: InterchangeReportId,
    pub schema_version: u32,
    pub operation: InterchangeOperation,
    pub status: InterchangeStatus,
    pub format: FormatIdentity,
    pub adapter: AdapterIdentity,
    pub source_tree_hash: Option<Sha256Digest>,
    pub source_artifact_hashes: BTreeSet<Sha256Digest>,
    pub target_profile: CanonicalText,
    pub selected_item_count: u64,
    pub selection_hash: Sha256Digest,
    pub items: Vec<InterchangeItem>,
    pub summary: InterchangeSummary,
    pub validator_findings: Vec<ValidatorFinding>,
    pub output_artifact_hashes: Vec<Sha256Digest>,
    pub validation: Option<InterchangeValidation>,
}

impl InterchangeReport {
    /// Verifies exhaustive one-item/one-disposition accounting for the declared selection.
    ///
    /// # Errors
    ///
    /// Returns `InterchangeLossUnclassified` when item identity is duplicated, selected counts do
    /// not match, summary counts do not reconcile, or a successful report contains a blocker.
    pub fn validate_complete(
        &self,
        selection: &InterchangeSelection,
    ) -> Result<(), crate::ContractError> {
        let identities = self
            .items
            .iter()
            .map(|item| InterchangeItemIdentity {
                semantic_path: item.semantic_path.clone(),
                feature_id: item.feature_id.clone(),
            })
            .collect::<BTreeSet<_>>();
        let total = [
            self.summary.exact,
            self.summary.approximated,
            self.summary.flattened,
            self.summary.omitted,
            self.summary.preserved_opaque,
        ]
        .into_iter()
        .try_fold(0_u64, u64::checked_add);
        let has_blocker = self
            .items
            .iter()
            .any(|item| item.severity == FindingSeverity::Blocker)
            || self
                .validator_findings
                .iter()
                .any(|finding| finding.severity == FindingSeverity::Blocker);

        let expected_hash = selection.selection_hash().map_err(|_| {
            crate::ContractError::new(
                crate::ErrorCode::InterchangeLossUnclassified,
                "interchange_selection",
                false,
            )
        })?;
        let is_success = matches!(
            self.status,
            InterchangeStatus::Succeeded | InterchangeStatus::SucceededWithWarnings
        );
        let is_midi = self.format.format_id.as_str() == "midi";
        let output_hashes = self
            .output_artifact_hashes
            .iter()
            .copied()
            .collect::<BTreeSet<_>>();
        let successful_midi_is_incomplete = is_success
            && is_midi
            && (selection.identities.is_empty()
                || output_hashes.is_empty()
                || output_hashes.len() != self.output_artifact_hashes.len()
                || !matches!(
                    &self.validation,
                    Some(validation)
                        if validation.status == ValidatorStatus::Passed
                            && validation.validated_artifact_hashes == output_hashes
                ));

        if selection.schema_version != 1
            || identities.len() != self.items.len()
            || identities != selection.identities
            || self.items.len() as u64 != self.selected_item_count
            || self.selected_item_count != selection.identities.len() as u64
            || self.selection_hash != expected_hash
            || total != Some(self.selected_item_count)
            || successful_midi_is_incomplete
            || (is_success && has_blocker)
        {
            return Err(crate::ContractError::new(
                crate::ErrorCode::InterchangeLossUnclassified,
                "interchange_report",
                false,
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InterchangeOperation {
    Import,
    Export,
    Validate,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InterchangeStatus {
    Succeeded,
    SucceededWithWarnings,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct FormatIdentity {
    pub format_id: CanonicalText,
    pub specification_version: CanonicalText,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AdapterIdentity {
    pub adapter_id: CanonicalText,
    pub version: CanonicalText,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct InterchangeItem {
    pub semantic_path: CanonicalText,
    pub feature_id: CanonicalText,
    pub disposition: InterchangeDisposition,
    pub reason_code: CanonicalText,
    pub severity: FindingSeverity,
    pub target_refs: Vec<CanonicalText>,
    pub details: BTreeMap<CanonicalText, CanonicalValue>,
    pub opaque_asset_hash: Option<Sha256Digest>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InterchangeDisposition {
    Exact,
    Approximated,
    Flattened,
    Omitted,
    PreservedOpaque,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingSeverity {
    Info,
    Warning,
    Error,
    Blocker,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct InterchangeSummary {
    pub exact: u64,
    pub approximated: u64,
    pub flattened: u64,
    pub omitted: u64,
    pub preserved_opaque: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ValidatorFinding {
    pub validator_id: CanonicalText,
    pub validator_version: CanonicalText,
    pub code: CanonicalText,
    pub severity: FindingSeverity,
    pub semantic_path: Option<CanonicalText>,
    pub details: BTreeMap<CanonicalText, CanonicalValue>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct InterchangeValidation {
    pub validator: AdapterIdentity,
    pub status: ValidatorStatus,
    pub validated_artifact_hashes: BTreeSet<Sha256Digest>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidatorStatus {
    Passed,
    Failed,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AdapterCapabilities {
    pub format: FormatIdentity,
    pub directions: BTreeSet<InterchangeOperation>,
    pub feature_ids: BTreeSet<CanonicalText>,
    pub deterministic: bool,
    pub opaque_round_trip: bool,
    pub limits: BTreeMap<CanonicalText, u64>,
    pub validator: Option<AdapterIdentity>,
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use uuid::Uuid;

    use crate::{CanonicalText, InterchangeReportId};

    use super::{
        AdapterIdentity, FindingSeverity, FormatIdentity, InterchangeDisposition, InterchangeItem,
        InterchangeItemIdentity, InterchangeOperation, InterchangeReport, InterchangeSelection,
        InterchangeStatus, InterchangeSummary, InterchangeValidation, ValidatorStatus,
    };

    fn text(value: &str) -> CanonicalText {
        CanonicalText::new(value).expect("test text is valid")
    }

    #[test]
    fn exhaustive_report_reconciles_selection_and_summary() {
        let item = InterchangeItem {
            semantic_path: text("sequence/track/clip"),
            feature_id: text("audio_clip"),
            disposition: InterchangeDisposition::Exact,
            reason_code: text("REPRESENTED_EXACTLY"),
            severity: FindingSeverity::Info,
            target_refs: vec![text("track-1")],
            details: BTreeMap::new(),
            opaque_asset_hash: None,
        };
        let selection = InterchangeSelection {
            schema_version: 1,
            identities: BTreeSet::from([InterchangeItemIdentity {
                semantic_path: item.semantic_path.clone(),
                feature_id: item.feature_id.clone(),
            }]),
        };
        let output_hash = crate::Sha256Digest::of_bytes(b"midi-output");
        let mut report = InterchangeReport {
            report_id: InterchangeReportId::from_uuid(Uuid::nil()),
            schema_version: 1,
            operation: InterchangeOperation::Export,
            status: InterchangeStatus::Succeeded,
            format: FormatIdentity {
                format_id: text("midi"),
                specification_version: text("type-1-r0"),
            },
            adapter: AdapterIdentity {
                adapter_id: text("amp-midi"),
                version: text("1"),
            },
            source_tree_hash: None,
            source_artifact_hashes: BTreeSet::new(),
            target_profile: text("r0-skeleton"),
            selected_item_count: 1,
            selection_hash: selection.selection_hash().expect("selection should hash"),
            items: vec![item],
            summary: InterchangeSummary {
                exact: 1,
                ..InterchangeSummary::default()
            },
            validator_findings: Vec::new(),
            output_artifact_hashes: vec![output_hash],
            validation: Some(InterchangeValidation {
                validator: AdapterIdentity {
                    adapter_id: text("amp-midi-validator"),
                    version: text("1"),
                },
                status: ValidatorStatus::Passed,
                validated_artifact_hashes: BTreeSet::from([output_hash]),
            }),
        };
        report
            .validate_complete(&selection)
            .expect("report should reconcile");
        report.selected_item_count = 2;
        assert!(report.validate_complete(&selection).is_err());
        report.selected_item_count = 1;
        report.summary = InterchangeSummary {
            exact: u64::MAX,
            approximated: 1,
            ..InterchangeSummary::default()
        };
        assert!(report.validate_complete(&selection).is_err());
    }

    #[test]
    fn rejects_self_attested_or_empty_successful_midi_selection() {
        let empty = InterchangeSelection {
            schema_version: 1,
            identities: BTreeSet::new(),
        };
        let report = InterchangeReport {
            report_id: InterchangeReportId::from_uuid(Uuid::nil()),
            schema_version: 1,
            operation: InterchangeOperation::Export,
            status: InterchangeStatus::Succeeded,
            format: FormatIdentity {
                format_id: text("midi"),
                specification_version: text("type-1-r0"),
            },
            adapter: AdapterIdentity {
                adapter_id: text("amp-midi"),
                version: text("1"),
            },
            source_tree_hash: None,
            source_artifact_hashes: BTreeSet::new(),
            target_profile: text("r0-skeleton"),
            selected_item_count: 0,
            selection_hash: empty.selection_hash().expect("selection should hash"),
            items: Vec::new(),
            summary: InterchangeSummary::default(),
            validator_findings: Vec::new(),
            output_artifact_hashes: Vec::new(),
            validation: None,
        };
        assert!(report.validate_complete(&empty).is_err());
    }

    #[test]
    fn rejects_a_report_hash_not_bound_to_the_external_selection() {
        let selection = InterchangeSelection {
            schema_version: 1,
            identities: BTreeSet::from([InterchangeItemIdentity {
                semantic_path: text("sequence/tempo"),
                feature_id: text("tempo_map"),
            }]),
        };
        let item = InterchangeItem {
            semantic_path: text("sequence/tempo"),
            feature_id: text("tempo_map"),
            disposition: InterchangeDisposition::Exact,
            reason_code: text("REPRESENTED_EXACTLY"),
            severity: FindingSeverity::Info,
            target_refs: Vec::new(),
            details: BTreeMap::new(),
            opaque_asset_hash: None,
        };
        let report = InterchangeReport {
            report_id: InterchangeReportId::from_uuid(Uuid::nil()),
            schema_version: 1,
            operation: InterchangeOperation::Validate,
            status: InterchangeStatus::Succeeded,
            format: FormatIdentity {
                format_id: text("dawproject"),
                specification_version: text("skeleton-r0"),
            },
            adapter: AdapterIdentity {
                adapter_id: text("amp-dawproject"),
                version: text("1"),
            },
            source_tree_hash: None,
            source_artifact_hashes: BTreeSet::new(),
            target_profile: text("r0-skeleton"),
            selected_item_count: 1,
            selection_hash: crate::Sha256Digest::of_bytes(b"self-attested"),
            items: vec![item],
            summary: InterchangeSummary {
                exact: 1,
                ..InterchangeSummary::default()
            },
            validator_findings: Vec::new(),
            output_artifact_hashes: Vec::new(),
            validation: None,
        };
        assert!(report.validate_complete(&selection).is_err());
    }
}
