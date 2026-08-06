use std::{collections::BTreeMap, fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use sha2::{Digest, Sha256};
use thiserror::Error;
use unicode_normalization::UnicodeNormalization;

pub const MAX_CANONICAL_TEXT_BYTES: usize = 65_536;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Error, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    #[error("invalid schema")]
    InvalidSchema,
    #[error("invalid logical identifier")]
    InvalidId,
    #[error("invalid content hash")]
    InvalidHash,
    #[error("invalid canonical text")]
    InvalidText,
    #[error("invalid timestamp")]
    InvalidTimestamp,
    #[error("invalid sample rate")]
    InvalidSampleRate,
    #[error("numeric overflow")]
    NumericOverflow,
    #[error("stale project base")]
    StaleBase,
    #[error("duplicate identifier")]
    DuplicateId,
    #[error("entity not found")]
    NotFound,
    #[error("entity type mismatch")]
    TypeMismatch,
    #[error("clip is outside its source or timeline bounds")]
    ClipOutOfBounds,
    #[error("fade is outside clip bounds")]
    FadeOutOfBounds,
    #[error("crossfade is invalid")]
    CrossfadeInvalid,
    #[error("invalid command")]
    InvalidCommand,
    #[error("idempotency key collision")]
    IdempotencyCollision,
    #[error("asset is missing")]
    MissingAsset,
    #[error("integrity verification failed")]
    IntegrityFailure,
    #[error("rights policy denied the operation")]
    RightsDenied,
    #[error("rights review is required")]
    RightsReviewRequired,
    #[error("required obligations were not satisfied")]
    ObligationsUnsatisfied,
    #[error("export is not authorized")]
    UnauthorizedExport,
    #[error("format is unsupported")]
    UnsupportedFormat,
    #[error("interchange loss is unclassified")]
    InterchangeLossUnclassified,
    #[error("I/O operation failed")]
    Io,
    #[error("storage operation failed")]
    Storage,
    #[error("media decoding failed")]
    MediaDecode,
    #[error("operation was cancelled")]
    Cancelled,
    #[error("audio device operation failed")]
    AudioDevice,
}

#[derive(Clone, Debug, Deserialize, Eq, Error, PartialEq, Serialize)]
#[error("{code} at {path}")]
pub struct ContractError {
    pub code: ErrorCode,
    pub path: String,
    pub retryable: bool,
}

impl ContractError {
    pub fn new(code: ErrorCode, path: impl Into<String>, retryable: bool) -> Self {
        Self {
            code,
            path: path.into(),
            retryable,
        }
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct CanonicalText(String);

impl CanonicalText {
    /// Normalizes user/domain text to NFC and rejects unsafe control characters or oversized text.
    ///
    /// # Errors
    ///
    /// Returns `InvalidText` when the normalized text exceeds the v1 bound or contains forbidden
    /// control characters.
    pub fn new(value: impl AsRef<str>) -> Result<Self, ContractError> {
        let normalized: String = value.as_ref().nfc().collect();
        if normalized.len() > MAX_CANONICAL_TEXT_BYTES
            || normalized
                .chars()
                .any(|character| character.is_control() && character != '\n' && character != '\t')
        {
            return Err(ContractError::new(ErrorCode::InvalidText, "text", false));
        }
        Ok(Self(normalized))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CanonicalText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl FromStr for CanonicalText {
    type Err = ContractError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::new(value)
    }
}

impl Serialize for CanonicalText {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for CanonicalText {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Self::new(value).map_err(de::Error::custom)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Sha256Digest([u8; 32]);

impl Sha256Digest {
    pub fn of_bytes(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }

    pub fn of_domain_bytes(domain: &[u8], bytes: &[u8]) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(domain);
        hasher.update(bytes);
        Self(hasher.finalize().into())
    }

    pub const fn from_array(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn to_prefixed_hex(self) -> String {
        let mut output = String::with_capacity(71);
        output.push_str("sha256:");
        for byte in self.0 {
            use fmt::Write as _;
            write!(output, "{byte:02x}").expect("writing to a String cannot fail");
        }
        output
    }

    /// Parses the required `sha256:`-prefixed lowercase hexadecimal representation.
    ///
    /// # Errors
    ///
    /// Returns `InvalidHash` for an incorrect prefix, length, or noncanonical hexadecimal text.
    pub fn parse_canonical(value: &str) -> Result<Self, ContractError> {
        let hex = value
            .strip_prefix("sha256:")
            .ok_or_else(|| ContractError::new(ErrorCode::InvalidHash, "sha256", false))?;
        if hex.len() != 64
            || !hex
                .as_bytes()
                .iter()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
        {
            return Err(ContractError::new(ErrorCode::InvalidHash, "sha256", false));
        }

        let mut output = [0_u8; 32];
        for (index, pair) in hex.as_bytes().chunks_exact(2).enumerate() {
            let pair = std::str::from_utf8(pair)
                .map_err(|_| ContractError::new(ErrorCode::InvalidHash, "sha256", false))?;
            output[index] = u8::from_str_radix(pair, 16)
                .map_err(|_| ContractError::new(ErrorCode::InvalidHash, "sha256", false))?;
        }
        Ok(Self(output))
    }
}

impl fmt::Display for Sha256Digest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.to_prefixed_hex().fmt(formatter)
    }
}

impl FromStr for Sha256Digest {
    type Err = ContractError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse_canonical(value)
    }
}

impl Serialize for Sha256Digest {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Sha256Digest {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Self::parse_canonical(&value).map_err(de::Error::custom)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct SamplePosition(pub i64);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct SampleDuration(pub u64);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct FrameCount(pub u64);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct SampleRate(u32);

impl SampleRate {
    /// Creates a positive sample rate in hertz.
    ///
    /// # Errors
    ///
    /// Returns `InvalidSampleRate` for zero. Product-specific upper/lower limits are validated by
    /// the consuming domain operation.
    pub fn new(value: u32) -> Result<Self, ContractError> {
        if value == 0 {
            return Err(ContractError::new(
                ErrorCode::InvalidSampleRate,
                "sample_rate",
                false,
            ));
        }
        Ok(Self(value))
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

impl Serialize for SampleRate {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_u32(self.0)
    }
}

impl<'de> Deserialize<'de> for SampleRate {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Self::new(u32::deserialize(deserializer)?).map_err(de::Error::custom)
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct GainMilliDb(i32);

impl GainMilliDb {
    pub const MIN: i32 = -120_000;
    pub const MAX: i32 = 24_000;
    pub const UNITY: Self = Self(0);

    /// Creates a bounded gain value in one-thousandth decibels.
    ///
    /// # Errors
    ///
    /// Returns `InvalidCommand` when the value is outside the v1 gain range.
    pub fn new(value: i32) -> Result<Self, ContractError> {
        if !(Self::MIN..=Self::MAX).contains(&value) {
            return Err(ContractError::new(
                ErrorCode::InvalidCommand,
                "gain_millidb",
                false,
            ));
        }
        Ok(Self(value))
    }

    pub const fn get(self) -> i32 {
        self.0
    }
}

impl Serialize for GainMilliDb {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_i32(self.0)
    }
}

impl<'de> Deserialize<'de> for GainMilliDb {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Self::new(i32::deserialize(deserializer)?).map_err(de::Error::custom)
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct UtcTimestamp {
    unix_seconds: i64,
    nanoseconds: u32,
}

impl<'de> Deserialize<'de> for UtcTimestamp {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct RawTimestamp {
            unix_seconds: i64,
            nanoseconds: u32,
        }

        let value = RawTimestamp::deserialize(deserializer)?;
        Self::new(value.unix_seconds, value.nanoseconds).map_err(de::Error::custom)
    }
}

impl UtcTimestamp {
    /// Creates a UTC Unix timestamp with explicit nanosecond precision.
    ///
    /// # Errors
    ///
    /// Returns `InvalidTimestamp` when nanoseconds are not in `0..1_000_000_000`.
    pub fn new(unix_seconds: i64, nanoseconds: u32) -> Result<Self, ContractError> {
        if nanoseconds >= 1_000_000_000 {
            return Err(ContractError::new(
                ErrorCode::InvalidTimestamp,
                "timestamp.nanoseconds",
                false,
            ));
        }
        Ok(Self {
            unix_seconds,
            nanoseconds,
        })
    }

    pub const fn unix_seconds(self) -> i64 {
        self.unix_seconds
    }

    pub const fn nanoseconds(self) -> u32 {
        self.nanoseconds
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum CanonicalValue {
    Null,
    Boolean(bool),
    Integer(i64),
    Unsigned(u64),
    Text(CanonicalText),
    List(Vec<Self>),
    Object(BTreeMap<CanonicalText, Self>),
}

#[cfg(test)]
mod tests {
    use super::UtcTimestamp;

    #[test]
    fn timestamp_deserialization_rejects_out_of_range_nanoseconds() {
        let result =
            serde_json::from_str::<UtcTimestamp>(r#"{"unix_seconds":0,"nanoseconds":1000000000}"#);
        assert!(result.is_err());
    }
}
