use std::{fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use uuid::Uuid;

use crate::scalar::{ContractError, ErrorCode};

macro_rules! logical_id {
    ($name:ident) => {
        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
        pub struct $name(Uuid);

        impl $name {
            pub fn new_v7() -> Self {
                Self(Uuid::now_v7())
            }

            pub const fn from_uuid(value: Uuid) -> Self {
                Self(value)
            }

            pub const fn as_uuid(self) -> Uuid {
                self.0
            }

            /// Parses the single lowercase, hyphenated UUID text representation.
            ///
            /// # Errors
            ///
            /// Returns `InvalidId` for malformed UUIDs or alternate text representations.
            pub fn parse_canonical(value: &str) -> Result<Self, ContractError> {
                let parsed = Uuid::parse_str(value).map_err(|_| {
                    ContractError::new(ErrorCode::InvalidId, stringify!($name), false)
                })?;
                let canonical = parsed.hyphenated().to_string();
                if value != canonical {
                    return Err(ContractError::new(
                        ErrorCode::InvalidId,
                        stringify!($name),
                        false,
                    ));
                }
                Ok(Self(parsed))
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.hyphenated().fmt(formatter)
            }
        }

        impl FromStr for $name {
            type Err = ContractError;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Self::parse_canonical(value)
            }
        }

        impl Serialize for $name {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where
                S: Serializer,
            {
                serializer.collect_str(self)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                let value = String::deserialize(deserializer)?;
                Self::parse_canonical(&value).map_err(de::Error::custom)
            }
        }
    };
}

logical_id!(ActorId);
logical_id!(AiJobId);
logical_id!(AssetId);
logical_id!(CommandGroupId);
logical_id!(CommitId);
logical_id!(CrossfadeId);
logical_id!(EvaluationId);
logical_id!(ExportAuthorizationId);
logical_id!(ExportManifestId);
logical_id!(GenerationId);
logical_id!(InterchangeReportId);
logical_id!(PolicyDecisionId);
logical_id!(ProjectId);
logical_id!(PromptFamilyId);
logical_id!(PromptRevisionId);
logical_id!(ProvenanceNodeId);
logical_id!(RecipeId);
logical_id!(RightsRecordId);
logical_id!(SequenceId);
logical_id!(TraceId);
logical_id!(TrackId);
logical_id!(ClipId);
