//! Versioned, platform-neutral contracts for the R0 Workbench Foundation.
//!
//! This crate contains data and byte-level canonicalization only. It must not depend on UI,
//! operating-system, database, cloud-provider, or audio-device implementations.

pub mod ai;
pub mod canonical;
pub mod command;
pub mod id;
pub mod interchange;
pub mod platform;
pub mod ports;
pub mod project;
pub mod rights;
pub mod scalar;

pub use ai::*;
pub use canonical::*;
pub use command::*;
pub use id::*;
pub use interchange::*;
pub use platform::*;
pub use ports::*;
pub use project::*;
pub use rights::*;
pub use scalar::*;

/// Semantic schema version frozen for the first executable Foundation slice.
pub const SEMANTIC_SCHEMA_VERSION: u32 = 1;

/// Canonical serializer version frozen for the first executable Foundation slice.
pub const CANONICAL_SERIALIZER_VERSION: u32 = 1;
