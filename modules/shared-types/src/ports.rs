//! Version 1 hexagonal ports. Implementations live in infrastructure crates and must not leak
//! platform, database, provider-vendor, or UI types through these boundaries.
#![allow(clippy::missing_errors_doc)]

use std::{
    fmt,
    io::{Read, Seek, Write},
    sync::Arc,
};

use serde::{Deserialize, Serialize};

use crate::{
    AdapterCapabilities, AudioProperties, BackendState, CanonicalText, CommandGroup, CommandResult,
    ContractError, DeviceEvent, DeviceRequest, ExportAuthorizationRecord, ExportSpec,
    HistoryCommandRequest, InterchangeReport, MediaKind, NegotiatedStream, PolicyDecision,
    PolicyRequest, ProjectId, ProjectSnapshot, ProjectState, ProviderDescriptor,
    ProviderExecutionRequest, ProviderExecutionResult, RenderStreamFormat, RuntimeCapability,
    SamplePosition, Sha256Digest, TransportCommand,
};

pub trait AssetRead: Read + Seek + Send {}
impl<T: Read + Seek + Send> AssetRead for T {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AssetPutResult {
    pub content_hash: Sha256Digest,
    pub byte_length: u64,
    pub deduplicated: bool,
}

pub trait ImmutableAssetStore: Send + Sync {
    /// Streams bytes into durable content-addressed storage before returning.
    fn put(&self, source: &mut dyn Read) -> Result<AssetPutResult, ContractError>;

    /// Opens a verified immutable object by content identity, never by canonical path.
    fn open(&self, hash: Sha256Digest) -> Result<Box<dyn AssetRead>, ContractError>;

    fn verify(&self, hash: Sha256Digest) -> Result<u64, ContractError>;
}

pub trait ProjectRepository: Send + Sync {
    fn create(&self, state: &ProjectState) -> Result<Sha256Digest, ContractError>;
    fn load(&self, project_id: ProjectId) -> Result<ProjectSnapshot, ContractError>;
    fn apply(&self, group: &CommandGroup) -> Result<CommandResult, ContractError>;
    fn undo(&self, request: &HistoryCommandRequest) -> Result<CommandResult, ContractError>;
    fn redo(&self, request: &HistoryCommandRequest) -> Result<CommandResult, ContractError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MediaProbeResult {
    pub media_kind: MediaKind,
    pub audio_properties: AudioProperties,
    pub source_metadata_hash: Option<Sha256Digest>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DecodedAudioBlock {
    pub first_frame: u64,
    pub frames: u32,
    pub channels: u16,
    pub planar_float32: Vec<Vec<f32>>,
    pub end_of_stream: bool,
}

pub trait DecoderSession: Send {
    fn properties(&self) -> &AudioProperties;
    fn seek(&mut self, frame: u64) -> Result<(), ContractError>;
    fn decode(&mut self, max_frames: u32) -> Result<DecodedAudioBlock, ContractError>;
}

pub trait MediaDecoder: Send + Sync {
    fn probe(
        &self,
        hash: Sha256Digest,
        source: &mut dyn AssetRead,
    ) -> Result<MediaProbeResult, ContractError>;
    fn open(
        &self,
        hash: Sha256Digest,
        source: Box<dyn AssetRead>,
    ) -> Result<Box<dyn DecoderSession>, ContractError>;
}

pub trait AudioFileWriter: Send + Sync {
    fn write(
        &self,
        spec: &ExportSpec,
        source: &mut dyn AudioFrameSource,
        output: &mut dyn Write,
    ) -> Result<Sha256Digest, ContractError>;
}

pub trait AudioFrameSource {
    /// Returns planar blocks whose channel count/shape match the frozen export specification.
    /// An empty block with `end_of_stream=true` terminates the stream.
    fn next_block(&mut self, max_frames: u32) -> Result<DecodedAudioBlock, ContractError>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProcessStatus {
    pub rendered_frames: u32,
    pub source_underruns: u32,
    pub silence: bool,
    pub acknowledged_publication_sequence: u64,
    pub acknowledged_transport_sequence: u64,
    pub transport_position: Option<SamplePosition>,
}

#[derive(Debug)]
pub struct ProcessBlock<'a> {
    pub outputs: &'a mut [&'a mut [f32]],
    pub frames: u32,
    pub device_sample_position: Option<i64>,
    pub monotonic_host_nanoseconds: Option<u64>,
    pub discontinuity: bool,
}

pub trait AudioRenderEntrypoint: Send {
    /// The implementation must obey NFR-001 through NFR-003 and never unwind.
    fn process(&mut self, block: ProcessBlock<'_>) -> ProcessStatus;
}

/// Non-real-time command handle paired with one render entrypoint.
pub trait AudioRenderControl: Send + Sync {
    /// Enqueues a monotonic transport transition without touching canonical project state.
    fn submit_transport(&self, command: &TransportCommand) -> Result<(), ContractError>;
}

/// Render callback ownership plus a cloneable non-RT control handle and exact stream contract.
pub struct AudioRenderEndpoint {
    format: RenderStreamFormat,
    render: Box<dyn AudioRenderEntrypoint>,
    control: Arc<dyn AudioRenderControl>,
}

impl AudioRenderEndpoint {
    pub fn new(
        format: RenderStreamFormat,
        render: Box<dyn AudioRenderEntrypoint>,
        control: Arc<dyn AudioRenderControl>,
    ) -> Result<Self, ContractError> {
        format.validate()?;
        Ok(Self {
            format,
            render,
            control,
        })
    }

    pub fn format(&self) -> &RenderStreamFormat {
        &self.format
    }

    pub fn control(&self) -> Arc<dyn AudioRenderControl> {
        Arc::clone(&self.control)
    }

    pub fn process(&mut self, block: ProcessBlock<'_>) -> ProcessStatus {
        self.render.process(block)
    }
}

impl fmt::Debug for AudioRenderEndpoint {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AudioRenderEndpoint")
            .field("format", &self.format)
            .finish_non_exhaustive()
    }
}

/// Failed device open that returns the render endpoint to its non-RT owner for retry/recovery.
#[derive(Debug)]
pub struct DeviceOpenFailure {
    pub error: ContractError,
    pub endpoint: AudioRenderEndpoint,
}

pub trait AudioDeviceBackend: Send {
    fn state(&self) -> BackendState;
    /// Last callback facts captured without invoking or blocking the callback.
    fn last_process_status(&self) -> Option<ProcessStatus>;
    fn enumerate(&self) -> Result<Vec<crate::DeviceDescriptor>, ContractError>;
    fn probe(
        &self,
        local_device_id: &crate::CanonicalText,
    ) -> Result<crate::DeviceCapabilities, ContractError>;
    fn open(
        &mut self,
        request: &DeviceRequest,
        endpoint: AudioRenderEndpoint,
    ) -> Result<NegotiatedStream, DeviceOpenFailure>;
    fn start(&mut self) -> Result<(), ContractError>;
    fn request_stop(&mut self) -> Result<(), ContractError>;
    /// Waits outside the audio callback until no callback can still access the render entrypoint.
    fn wait_stopped(&mut self, timeout_milliseconds: u32) -> Result<(), ContractError>;
    /// Closes only from `Stopped`/`Open`, returning callback ownership for non-RT destruction.
    fn close(&mut self) -> Result<AudioRenderEndpoint, ContractError>;
    fn poll_events(&mut self) -> Vec<DeviceEvent>;
}

pub trait ProviderAdapter: Send + Sync {
    fn descriptor(&self) -> &ProviderDescriptor;
    fn execute(
        &self,
        request: &ProviderExecutionRequest,
        output: &mut dyn DerivedAssetSink,
    ) -> Result<ProviderExecutionResult, ContractError>;
    fn cancel(&self, job_id: crate::AiJobId) -> Result<(), ContractError>;
}

pub trait DerivedAssetSink {
    fn put(
        &mut self,
        media_kind: &MediaKind,
        bytes: &mut dyn Read,
    ) -> Result<crate::ProviderOutputArtifact, ContractError>;
}

pub trait RightsPolicyEngine: Send + Sync {
    fn evaluate(
        &self,
        project: &ProjectState,
        request: &PolicyRequest,
    ) -> Result<PolicyDecision, ContractError>;
    fn authorize_export(
        &self,
        project: &ProjectState,
        spec: &ExportSpec,
        decision: &PolicyDecision,
    ) -> Result<ExportAuthorizationRecord, ContractError>;
    fn revalidate_export(
        &self,
        project: &ProjectState,
        spec: &ExportSpec,
        authorization: &ExportAuthorizationRecord,
    ) -> Result<(), ContractError>;
}

pub trait InterchangeAdapter: Send + Sync {
    fn capabilities(&self) -> &AdapterCapabilities;
    fn plan_export(
        &self,
        project: &ProjectState,
        spec: &ExportSpec,
    ) -> Result<InterchangeReport, ContractError>;
    fn write_export(
        &self,
        project: &ProjectState,
        spec: &ExportSpec,
        output: &mut dyn Write,
    ) -> Result<InterchangeReport, ContractError>;
}

pub trait RuntimeCapabilityProvider: Send + Sync {
    fn inventory(&self) -> Vec<RuntimeCapability>;
}

pub trait CredentialVault: Send + Sync {
    fn store(&self, name: &str, secret: &[u8]) -> Result<(), ContractError>;
    fn load(&self, name: &str) -> Result<Vec<u8>, ContractError>;
    fn remove(&self, name: &str) -> Result<(), ContractError>;
}

pub trait AtomicFileWriter: Send + Sync {
    fn replace(&self, bytes: &mut dyn Read, destination_token: &str) -> Result<(), ContractError>;
}

pub trait StructuredEventSink: Send + Sync {
    fn emit(&self, event: &crate::StructuredEvent) -> Result<(), ContractError>;
}

pub const PEAK_CACHE_SCHEMA_VERSION: u32 = 1;
pub const PEAK_CACHE_ALGORITHM_VERSION: u32 = 1;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DecoderIdentity {
    pub implementation: CanonicalText,
    pub implementation_version: CanonicalText,
    pub decode_policy_version: u32,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PeakCacheKey {
    pub schema_version: u32,
    pub algorithm_version: u32,
    pub asset_hash: Sha256Digest,
    pub audio_properties: AudioProperties,
    pub decoder: DecoderIdentity,
    pub base_window_frames: u32,
}

impl PeakCacheKey {
    /// Computes the domain-separated identity used by the local cache index.
    ///
    /// # Errors
    ///
    /// Returns a canonicalization error when a future key field violates the canonical profile.
    pub fn key_hash(&self) -> Result<Sha256Digest, crate::CanonicalError> {
        crate::hash_canonical(b"amp.peak-cache-key.v1\0", self)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeakCacheBuildRequest {
    pub asset_hash: Sha256Digest,
    pub decoder: DecoderIdentity,
    pub base_window_frames: u32,
    pub decode_block_frames: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PeakLevelDescriptor {
    pub level_index: u32,
    pub window_frames: u64,
    pub bin_count: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeakCacheArtifact {
    pub key: PeakCacheKey,
    pub key_hash: Sha256Digest,
    pub content_hash: Sha256Digest,
    pub byte_length: u64,
    pub levels: Vec<PeakLevelDescriptor>,
    pub reused: bool,
}

/// One deterministic waveform bin. Values are stored as exact IEEE-754 bits so cache bytes never
/// participate in canonical project state and do not require float serialization.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PeakBin {
    pub covered_frames: u64,
    pub minimum_bits: u32,
    pub maximum_bits: u32,
    pub rms_bits: u32,
}

impl PeakBin {
    pub const fn minimum(self) -> f32 {
        f32::from_bits(self.minimum_bits)
    }

    pub const fn maximum(self) -> f32 {
        f32::from_bits(self.maximum_bits)
    }

    pub const fn rms(self) -> f32 {
        f32::from_bits(self.rms_bits)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeakLevelSlice {
    pub descriptor: PeakLevelDescriptor,
    pub first_bin: u64,
    pub planar_bins: Vec<Vec<PeakBin>>,
}

pub trait CancellationSignal: Send + Sync {
    fn is_cancelled(&self) -> bool;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct NeverCancelled;

impl CancellationSignal for NeverCancelled {
    fn is_cancelled(&self) -> bool {
        false
    }
}

pub trait PeakCache: Send + Sync {
    fn build(
        &self,
        request: &PeakCacheBuildRequest,
        decoder: Box<dyn DecoderSession>,
        cancellation: &dyn CancellationSignal,
    ) -> Result<PeakCacheArtifact, ContractError>;

    /// Loads a bounded range after verifying the complete cache artifact by content hash.
    fn read_level(
        &self,
        artifact: &PeakCacheArtifact,
        level_index: u32,
        first_bin: u64,
        max_bins: u32,
    ) -> Result<PeakLevelSlice, ContractError>;
}
