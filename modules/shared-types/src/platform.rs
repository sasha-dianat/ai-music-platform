use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    AssetId, CanonicalText, ChannelLayout, ClipId, CrossfadeCurve, Fade, GainMilliDb, ProjectId,
    SampleDuration, SamplePosition, SampleRate, Sha256Digest, TrackId,
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RuntimeCapability {
    pub capability_id: CanonicalText,
    pub status: CapabilityStatus,
    pub details: BTreeMap<CanonicalText, CanonicalText>,
    pub evidence: EvidenceClass,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityStatus {
    Available,
    Degraded,
    Unavailable,
    Unknown,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceClass {
    Verified,
    CompiledNotRuntimeTested,
    Unsupported,
    Planned,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AudioGraphSnapshot {
    pub schema_version: u32,
    pub algorithm_version: CanonicalText,
    pub project_id: ProjectId,
    pub sequence_id: crate::SequenceId,
    pub project_tree_hash: Sha256Digest,
    pub publication_sequence: u64,
    pub stable_order_version: CanonicalText,
    pub sample_rate: SampleRate,
    pub max_block_frames: u32,
    pub transport: TransportSnapshot,
    pub tracks: Vec<RenderTrack>,
    pub crossfades: Vec<RenderCrossfade>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct TransportSnapshot {
    pub transition_sequence: u64,
    pub playing: bool,
    pub position: SamplePosition,
    pub loop_range: Option<SampleRange>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct TransportCommand {
    pub transition_sequence: u64,
    pub action: TransportAction,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TransportAction {
    Play,
    Pause,
    Seek { position: SamplePosition },
    SetLoop { range: Option<SampleRange> },
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SampleRange {
    pub start: SamplePosition,
    pub duration: SampleDuration,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RenderTrack {
    pub track_id: TrackId,
    pub gain_millidb: GainMilliDb,
    pub muted: bool,
    pub clips: Vec<RenderClip>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RenderClip {
    pub clip_id: ClipId,
    pub asset_id: AssetId,
    pub asset_hash: Sha256Digest,
    pub source_sample_rate: SampleRate,
    pub source_frame_count: crate::FrameCount,
    pub source_channels: u16,
    pub timeline_start: SamplePosition,
    pub source_start: crate::FrameCount,
    pub duration: SampleDuration,
    pub gain_millidb: GainMilliDb,
    pub fade_in: Option<Fade>,
    pub fade_out: Option<Fade>,
    pub muted: bool,
    pub channel_layout: ChannelLayout,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RenderCrossfade {
    pub left_clip_id: ClipId,
    pub right_clip_id: ClipId,
    pub start: SamplePosition,
    pub duration: SampleDuration,
    pub curve: CrossfadeCurve,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DeviceRequest {
    pub local_device_id: Option<CanonicalText>,
    pub requested_sample_rate: SampleRate,
    pub requested_channel_layout: ChannelLayout,
    pub minimum_buffer_frames: u32,
    pub maximum_buffer_frames: u32,
    pub mode: DeviceMode,
}

/// Exact portable format and callback bound required by one prepared render endpoint.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RenderStreamFormat {
    pub sample_rate: SampleRate,
    pub channel_layout: ChannelLayout,
    pub output_channels: u16,
    pub maximum_block_frames: u32,
}

impl RenderStreamFormat {
    /// Validates channel-plane agreement and the portable R0 callback bound.
    ///
    /// # Errors
    ///
    /// Returns `AudioDevice` for an invalid channel count or block bound.
    pub fn validate(&self) -> Result<(), crate::ContractError> {
        let layout_channels = self.channel_layout.channel_count().map_err(|_| {
            crate::ContractError::new(crate::ErrorCode::AudioDevice, "render_stream.layout", false)
        })?;
        if self.output_channels != layout_channels
            || !(32..=2048).contains(&self.maximum_block_frames)
        {
            return Err(crate::ContractError::new(
                crate::ErrorCode::AudioDevice,
                "render_stream.format",
                false,
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceMode {
    SharedPreferred,
    SharedRequired,
    ExclusivePreferred,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BackendState {
    Closed,
    Open,
    Started,
    StopRequested,
    Stopped,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NegotiatedStream {
    pub local_device_id: CanonicalText,
    pub effective_mode: DeviceMode,
    pub sample_rate: SampleRate,
    pub channel_layout: ChannelLayout,
    pub output_channels: u16,
    pub max_callback_frames: u32,
    pub nominal_buffer_frames: u32,
    pub input_latency_frames: u32,
    pub output_latency_frames: u32,
    pub clock_domain: CanonicalText,
    pub fallback_code: Option<DeviceFallbackCode>,
    pub fallback_diagnostic: Option<CanonicalText>,
}

impl NegotiatedStream {
    /// Validates that the negotiated callback plane count agrees with the returned layout.
    ///
    /// # Errors
    ///
    /// Returns `AudioDevice` for a zero callback bound/buffer or a channel-count mismatch.
    pub fn validate(&self) -> Result<(), crate::ContractError> {
        let layout_channels = self.channel_layout.channel_count().map_err(|_| {
            crate::ContractError::new(crate::ErrorCode::AudioDevice, "channel_layout", false)
        })?;
        if self.output_channels != layout_channels
            || self.max_callback_frames == 0
            || self.nominal_buffer_frames == 0
            || self.nominal_buffer_frames > self.max_callback_frames
        {
            return Err(crate::ContractError::new(
                crate::ErrorCode::AudioDevice,
                "negotiated_stream",
                false,
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceFallbackCode {
    DefaultDeviceSelected,
    SharedModeSelected,
    SampleRateChanged,
    ChannelLayoutChanged,
    BufferSizeChanged,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DeviceDescriptor {
    pub local_device_id: CanonicalText,
    pub display_name: CanonicalText,
    pub is_default: bool,
    pub input_channels: u16,
    pub output_channels: u16,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DeviceCapabilities {
    pub local_device_id: CanonicalText,
    pub sample_rates: Vec<SampleRate>,
    pub channel_layouts: Vec<ChannelLayout>,
    pub minimum_buffer_frames: u32,
    pub maximum_buffer_frames: u32,
    pub modes: Vec<DeviceMode>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DeviceEvent {
    DefaultChanged,
    Removed { local_device_id: CanonicalText },
    FormatChanged { local_device_id: CanonicalText },
    StreamInvalidated { reason_code: CanonicalText },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StructuredEvent {
    pub event_id: CanonicalText,
    pub event_type: CanonicalText,
    pub version: u32,
    pub trace_id: crate::TraceId,
    pub fields: BTreeMap<CanonicalText, CanonicalText>,
}

#[cfg(test)]
mod tests {
    use crate::{CanonicalText, ChannelLayout, SampleRate};

    use super::{DeviceFallbackCode, DeviceMode, NegotiatedStream};

    #[test]
    fn negotiated_stream_binds_endpoint_mode_and_callback_planes() {
        let mut stream = NegotiatedStream {
            local_device_id: CanonicalText::new("default-output").expect("valid device ID"),
            effective_mode: DeviceMode::SharedPreferred,
            sample_rate: SampleRate::new(48_000).expect("valid sample rate"),
            channel_layout: ChannelLayout::Stereo,
            output_channels: 2,
            max_callback_frames: 512,
            nominal_buffer_frames: 256,
            input_latency_frames: 0,
            output_latency_frames: 256,
            clock_domain: CanonicalText::new("device").expect("valid clock domain"),
            fallback_code: Some(DeviceFallbackCode::DefaultDeviceSelected),
            fallback_diagnostic: None,
        };
        stream.validate().expect("stereo stream should validate");
        stream.output_channels = 1;
        assert!(stream.validate().is_err());
    }
}
