//! Checked bridge from canonical project state to the frozen C++20 audio-render ABI.
//!
//! Unsafe operations are confined to private FFI calls. Public callers provide validated semantic
//! state, immutable assets, a decoder, and an export specification.

use std::{
    collections::BTreeSet,
    ffi::c_int,
    fmt,
    ptr::NonNull,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use amp_domain::validate_project_state;
use amp_media_wav::{WavFileWriter, WavVerification, verify_wav_export};
use amp_types::{
    AudioFileWriter, AudioFrameSource, AudioGraphSnapshot, AudioRenderControl, AudioRenderEndpoint,
    AudioRenderEntrypoint, ChannelLayout, Clip, ClipId, ContractError, CrossfadeCurve,
    DecodedAudioBlock, ErrorCode, ExportFormat, ExportSpec, Fade, FadeCurve, ImmutableAssetStore,
    MediaDecoder, ProcessBlock, ProcessStatus, ProjectState, RenderClip, RenderCrossfade,
    RenderStreamFormat, RenderTrack, SampleRange, Sequence, SequenceId, Sha256Digest, TrackId,
    TrackKind, TransportAction, TransportCommand, TransportSnapshot,
};

const ABI_V1: u32 = 1;
const STATUS_OK: c_int = 0;
const STATUS_INVALID_ARGUMENT: c_int = 1;
const STATUS_INVALID_STATE: c_int = 2;
const STATUS_OUT_OF_MEMORY: c_int = 3;
const STATUS_GRAPH_INVALID: c_int = 4;
const STATUS_ASSET_MISSING: c_int = 5;
const STATUS_BUFFER_TOO_SMALL: c_int = 6;
const FADE_LINEAR_AMPLITUDE: c_int = 1;
const CROSSFADE_COMPLEMENTARY_LINEAR: c_int = 2;
const TRANSPORT_PLAY: c_int = 1;
const TRANSPORT_PAUSE: c_int = 2;
const TRANSPORT_SEEK: c_int = 3;
const TRANSPORT_SET_LOOP: c_int = 4;
const MAXIMUM_PORTABLE_CHANNELS: usize = 64;

#[repr(C)]
struct RawEngine {
    _private: [u8; 0],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawHash256 {
    bytes: [u8; 32],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawEngineConfig {
    abi_version: u32,
    sample_rate: u32,
    output_channels: u32,
    maximum_block_frames: u32,
    maximum_tracks: u32,
    maximum_clips: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawPcmAsset {
    content_hash: RawHash256,
    sample_rate: u32,
    channels: u32,
    frame_count: u64,
    planar_channels: *const *const f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawFade {
    duration_frames: u64,
    curve: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawRenderClip {
    clip_uuid: [u8; 16],
    asset_hash: RawHash256,
    timeline_start: i64,
    source_start: u64,
    duration_frames: u64,
    gain_millidb: i32,
    fade_in: RawFade,
    fade_out: RawFade,
    has_fade_in: u8,
    has_fade_out: u8,
    muted: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawRenderTrack {
    track_uuid: [u8; 16],
    gain_millidb: i32,
    muted: u8,
    clips: *const RawRenderClip,
    clip_count: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawRenderCrossfade {
    left_clip_uuid: [u8; 16],
    right_clip_uuid: [u8; 16],
    timeline_start: i64,
    duration_frames: u64,
    curve: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawGraphSnapshot {
    abi_version: u32,
    publication_sequence: u64,
    transport_transition_sequence: u64,
    transport_position: i64,
    playing: u8,
    loop_enabled: u8,
    loop_start: i64,
    loop_duration: u64,
    tracks: *const RawRenderTrack,
    track_count: u32,
    crossfades: *const RawRenderCrossfade,
    crossfade_count: u32,
}

#[repr(C)]
struct RawProcessBlock {
    output_channels: *const *mut f32,
    output_channel_count: u32,
    frames: u32,
    device_sample_position: i64,
    monotonic_host_nanoseconds: u64,
    has_device_sample_position: u8,
    has_monotonic_host_time: u8,
    discontinuity: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawProcessStatus {
    rendered_frames: u32,
    source_underruns: u32,
    silence: u8,
    acknowledged_publication_sequence: u64,
    acknowledged_transport_sequence: u64,
    transport_position: i64,
    has_transport_position: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawTransportCommand {
    transition_sequence: u64,
    action: c_int,
    position: i64,
    loop_enabled: u8,
    loop_start: i64,
    loop_duration: u64,
}

unsafe extern "C" {
    fn amp_audio_engine_create_v1(
        config: *const RawEngineConfig,
        status_out: *mut c_int,
    ) -> *mut RawEngine;
    fn amp_audio_engine_destroy_v1(engine: *mut RawEngine);
    fn amp_audio_engine_register_pcm_v1(engine: *mut RawEngine, asset: *const RawPcmAsset)
    -> c_int;
    fn amp_audio_engine_publish_graph_v1(
        engine: *mut RawEngine,
        snapshot: *const RawGraphSnapshot,
    ) -> c_int;
    fn amp_audio_engine_submit_transport_v1(
        engine: *mut RawEngine,
        command: *const RawTransportCommand,
    ) -> c_int;
    fn amp_audio_engine_process_v1(
        engine: *mut RawEngine,
        block: *const RawProcessBlock,
    ) -> RawProcessStatus;
    fn amp_audio_engine_reclaim_v1(engine: *mut RawEngine) -> c_int;
}

/// Explicit bounds for non-real-time graph compilation and PCM warming.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RenderLimits {
    pub maximum_tracks: u32,
    pub maximum_clips: u32,
    pub maximum_asset_frames: u64,
    pub maximum_total_samples: u64,
}

impl Default for RenderLimits {
    fn default() -> Self {
        Self {
            maximum_tracks: 512,
            maximum_clips: 16_384,
            maximum_asset_frames: 48_000 * 60 * 10,
            maximum_total_samples: 48_000 * 60 * 10 * 8,
        }
    }
}

/// Cloneable cancellation signal checked only on the non-real-time render controller.
#[derive(Clone, Debug, Default)]
pub struct RenderCancellation(Arc<AtomicBool>);

impl RenderCancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// Completed staged WAV plus independently decoded verification facts.
#[derive(Clone, Debug, PartialEq)]
pub struct RenderedGraphWav {
    pub bytes: Vec<u8>,
    pub content_hash: Sha256Digest,
    pub project_tree_hash: Sha256Digest,
    pub selected_track_ids: Vec<TrackId>,
    pub render_block_frames: u32,
    pub verification: WavVerification,
}

/// Complete input set for one staged project render.
pub struct RenderRequest<'a> {
    pub project: &'a ProjectState,
    pub expected_tree_hash: Sha256Digest,
    pub sequence_id: SequenceId,
    pub spec: &'a ExportSpec,
    pub assets: &'a dyn ImmutableAssetStore,
    pub decoder: &'a dyn MediaDecoder,
    pub limits: RenderLimits,
    pub cancellation: RenderCancellation,
}

impl fmt::Debug for RenderRequest<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RenderRequest")
            .field("project_id", &self.project.project_id)
            .field("expected_tree_hash", &self.expected_tree_hash)
            .field("sequence_id", &self.sequence_id)
            .field("spec", &self.spec)
            .field("limits", &self.limits)
            .field("cancellation", &self.cancellation)
            .finish_non_exhaustive()
    }
}

/// Fully compiled graph plus immutable media inputs used to prepare one live render endpoint.
pub struct PlaybackEndpointRequest<'a> {
    pub project: &'a ProjectState,
    pub graph: &'a AudioGraphSnapshot,
    pub channel_layout: ChannelLayout,
    pub assets: &'a dyn ImmutableAssetStore,
    pub decoder: &'a dyn MediaDecoder,
    pub limits: RenderLimits,
    pub cancellation: RenderCancellation,
}

impl fmt::Debug for PlaybackEndpointRequest<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PlaybackEndpointRequest")
            .field("project_id", &self.project.project_id)
            .field("publication_sequence", &self.graph.publication_sequence)
            .field("channel_layout", &self.channel_layout)
            .field("limits", &self.limits)
            .field("cancellation", &self.cancellation)
            .finish_non_exhaustive()
    }
}

/// Warms immutable PCM and returns an allocation-free live callback endpoint plus transport handle.
///
/// # Errors
///
/// Returns a typed error when project/graph identity, format, bounds, media, or native graph
/// validation fails. All decoding, allocation, and graph publication occur before this returns.
pub fn prepare_playback_endpoint(
    request: PlaybackEndpointRequest<'_>,
) -> Result<AudioRenderEndpoint, ContractError> {
    validate_project_state(request.project)?;
    let actual_hash = request
        .project
        .tree_hash()
        .map_err(|_| error(ErrorCode::IntegrityFailure, "playback.project_tree_hash"))?;
    if request.graph.project_id != request.project.project_id
        || request.graph.project_tree_hash != actual_hash
        || request.graph.publication_sequence == 0
        || request.graph.transport.transition_sequence == 0
        || !(32..=2048).contains(&request.graph.max_block_frames)
    {
        return Err(error(ErrorCode::InvalidSchema, "playback.graph_identity"));
    }
    let channels = request.channel_layout.channel_count()?;
    let mut engine = NativeEngine::new(
        request.graph.sample_rate.get(),
        u32::from(channels),
        request.graph.max_block_frames,
        request.limits.maximum_tracks,
        request.limits.maximum_clips,
    )?;
    let warmed_assets = decode_graph_assets(
        request.project,
        request.graph,
        request.assets,
        request.decoder,
        request.limits,
        &request.cancellation,
    )?;
    for asset in &warmed_assets {
        engine.register(asset)?;
    }
    engine.publish(request.graph)?;
    let control: Arc<dyn AudioRenderControl> = Arc::new(NativeTransportControl {
        engine: Arc::clone(&engine.handle),
    });
    let render = NativePlaybackEntrypoint {
        engine,
        output_pointers: [std::ptr::null_mut(); MAXIMUM_PORTABLE_CHANNELS],
        output_channels: channels,
        maximum_block_frames: request.graph.max_block_frames,
    };
    AudioRenderEndpoint::new(
        RenderStreamFormat {
            sample_rate: request.graph.sample_rate,
            channel_layout: request.channel_layout,
            output_channels: channels,
            maximum_block_frames: request.graph.max_block_frames,
        },
        Box::new(render),
        control,
    )
}

/// Compiles a validated semantic project/sequence selection into stable graph order.
///
/// # Errors
///
/// Returns a typed error for stale state, unsupported media/layouts, duplicate or missing
/// selections, invalid ranges, or graph limits.
pub fn compile_project_graph(
    project: &ProjectState,
    expected_tree_hash: Sha256Digest,
    sequence_id: SequenceId,
    spec: &ExportSpec,
    publication_sequence: u64,
    limits: RenderLimits,
) -> Result<AudioGraphSnapshot, ContractError> {
    validate_project_state(project)?;
    let actual_hash = project
        .tree_hash()
        .map_err(|_| error(ErrorCode::IntegrityFailure, "audio_graph.project_tree_hash"))?;
    if actual_hash != expected_tree_hash {
        return Err(error(ErrorCode::StaleBase, "audio_graph.project_tree_hash"));
    }
    validate_spec(project, spec, publication_sequence, limits)?;
    let sequence = project
        .sequences
        .get(&sequence_id)
        .ok_or_else(|| error(ErrorCode::NotFound, "audio_graph.sequence_id"))?;
    let selected = spec
        .selected_track_ids
        .iter()
        .copied()
        .collect::<BTreeSet<_>>();
    if selected.len() != spec.selected_track_ids.len() {
        return Err(error(
            ErrorCode::DuplicateId,
            "audio_graph.selected_track_ids",
        ));
    }

    let (tracks, included_clips) =
        compile_selected_tracks(project, sequence, spec, &selected, limits)?;

    let crossfades = sequence
        .crossfades
        .values()
        .filter(|crossfade| {
            included_clips.contains(&crossfade.left_clip_id)
                && included_clips.contains(&crossfade.right_clip_id)
        })
        .map(|crossfade| RenderCrossfade {
            left_clip_id: crossfade.left_clip_id,
            right_clip_id: crossfade.right_clip_id,
            start: crossfade.timeline_start,
            duration: crossfade.duration,
            curve: crossfade.curve,
        })
        .collect();

    Ok(AudioGraphSnapshot {
        schema_version: 1,
        algorithm_version: amp_types::CanonicalText::new("amp.audio-graph.v1")?,
        project_id: project.project_id,
        sequence_id,
        project_tree_hash: actual_hash,
        publication_sequence,
        stable_order_version: amp_types::CanonicalText::new("track-order-clip-order-v1")?,
        sample_rate: project.sample_rate,
        max_block_frames: spec.render_block_frames,
        transport: TransportSnapshot {
            transition_sequence: publication_sequence,
            playing: true,
            position: spec.range_start,
            loop_range: None,
        },
        tracks,
        crossfades,
    })
}

/// Renders a selected master or stem graph into a staged deterministic WAV.
///
/// # Errors
///
/// Returns a typed error for project/asset/graph validation, cancellation, native processing,
/// WAV writing, or independent decode verification.
pub fn render_project_wav(request: RenderRequest<'_>) -> Result<RenderedGraphWav, ContractError> {
    let graph = compile_project_graph(
        request.project,
        request.expected_tree_hash,
        request.sequence_id,
        request.spec,
        1,
        request.limits,
    )?;
    let mut source = NativeGraphSource::new(
        request.project,
        &graph,
        request.spec,
        request.assets,
        request.decoder,
        request.limits,
        request.cancellation,
    )?;
    let mut bytes = Vec::new();
    let content_hash = WavFileWriter.write(request.spec, &mut source, &mut bytes)?;
    let verification = verify_wav_export(request.spec, content_hash, &bytes)?;
    Ok(RenderedGraphWav {
        bytes,
        content_hash,
        project_tree_hash: request.expected_tree_hash,
        selected_track_ids: request.spec.selected_track_ids.clone(),
        render_block_frames: request.spec.render_block_frames,
        verification,
    })
}

fn compile_selected_tracks(
    project: &ProjectState,
    sequence: &Sequence,
    spec: &ExportSpec,
    selected: &BTreeSet<TrackId>,
    limits: RenderLimits,
) -> Result<(Vec<RenderTrack>, BTreeSet<ClipId>), ContractError> {
    let mut tracks = Vec::with_capacity(selected.len());
    let mut included_clips = BTreeSet::new();
    for track_id in &sequence.track_order {
        if !selected.contains(track_id) {
            continue;
        }
        let track = sequence
            .tracks
            .get(track_id)
            .ok_or_else(|| error(ErrorCode::NotFound, "audio_graph.track_id"))?;
        if track.kind != TrackKind::Audio {
            return Err(error(
                ErrorCode::UnsupportedFormat,
                "audio_graph.track_kind",
            ));
        }
        let mut clips = Vec::with_capacity(track.clip_order.len());
        for clip_id in &track.clip_order {
            let clip = track
                .clips
                .get(clip_id)
                .ok_or_else(|| error(ErrorCode::NotFound, "audio_graph.clip_id"))?;
            clips.push(compile_render_clip(project, spec, *clip_id, clip)?);
            included_clips.insert(*clip_id);
        }
        tracks.push(RenderTrack {
            track_id: *track_id,
            gain_millidb: track.gain_millidb,
            muted: track.muted,
            clips,
        });
    }
    if tracks.len() != selected.len() {
        return Err(error(ErrorCode::NotFound, "audio_graph.selected_track_ids"));
    }
    let clip_count = tracks.iter().map(|track| track.clips.len()).sum::<usize>();
    if tracks.len() > limits.maximum_tracks as usize || clip_count > limits.maximum_clips as usize {
        return Err(error(ErrorCode::NumericOverflow, "audio_graph.limits"));
    }
    Ok((tracks, included_clips))
}

fn compile_render_clip(
    project: &ProjectState,
    spec: &ExportSpec,
    clip_id: ClipId,
    clip: &Clip,
) -> Result<RenderClip, ContractError> {
    let asset = project
        .assets
        .get(&clip.asset_id)
        .ok_or_else(|| error(ErrorCode::MissingAsset, "audio_graph.asset_id"))?;
    let properties = asset.audio_properties.as_ref().ok_or_else(|| {
        error(
            ErrorCode::UnsupportedFormat,
            "audio_graph.asset.audio_properties",
        )
    })?;
    if properties.sample_rate != project.sample_rate || properties.sample_rate != spec.sample_rate {
        return Err(error(
            ErrorCode::UnsupportedFormat,
            "audio_graph.sample_rate_conversion",
        ));
    }
    let source_channels = properties.channel_layout.channel_count()?;
    let output_channels = spec.channel_layout.channel_count()?;
    if properties.channels != source_channels
        || (source_channels != 1 && source_channels != output_channels)
    {
        return Err(error(
            ErrorCode::UnsupportedFormat,
            "audio_graph.channel_layout",
        ));
    }
    Ok(RenderClip {
        clip_id,
        asset_id: clip.asset_id,
        asset_hash: asset.content_hash,
        source_sample_rate: properties.sample_rate,
        source_frame_count: properties.frame_count,
        source_channels,
        timeline_start: clip.timeline_start,
        source_start: clip.source_start,
        duration: clip.duration,
        gain_millidb: clip.gain_millidb,
        fade_in: clip.fade_in,
        fade_out: clip.fade_out,
        muted: clip.muted,
        channel_layout: properties.channel_layout.clone(),
    })
}

fn validate_spec(
    project: &ProjectState,
    spec: &ExportSpec,
    publication_sequence: u64,
    limits: RenderLimits,
) -> Result<(), ContractError> {
    if !matches!(
        spec.format,
        ExportFormat::WavMaster | ExportFormat::WavStems
    ) || spec.range_start.0 < 0
        || spec.duration.0 == 0
        || !(32..=2048).contains(&spec.render_block_frames)
        || spec.sample_rate != project.sample_rate
        || spec.selected_track_ids.is_empty()
        || publication_sequence == 0
        || limits.maximum_tracks == 0
        || limits.maximum_clips == 0
        || limits.maximum_asset_frames == 0
        || limits.maximum_total_samples == 0
    {
        return Err(error(ErrorCode::InvalidSchema, "audio_graph.export_spec"));
    }
    spec.channel_layout.channel_count()?;
    Ok(())
}

#[derive(Debug)]
struct DecodedAsset {
    hash: Sha256Digest,
    sample_rate: u32,
    planar: Vec<Vec<f32>>,
}

impl DecodedAsset {
    fn frame_count(&self) -> Result<u64, ContractError> {
        self.planar.first().map(Vec::len).map_or_else(
            || Err(error(ErrorCode::MediaDecode, "audio_graph.asset.channels")),
            |count| {
                u64::try_from(count)
                    .map_err(|_| error(ErrorCode::NumericOverflow, "audio_graph.asset.frames"))
            },
        )
    }
}

#[derive(Debug)]
struct NativeGraphSource {
    engine: NativeEngine,
    range_start: u64,
    duration: u64,
    position: u64,
    channels: u16,
    maximum_block_frames: u32,
    cancellation: RenderCancellation,
}

impl NativeGraphSource {
    #[allow(clippy::too_many_arguments)]
    fn new(
        project: &ProjectState,
        graph: &AudioGraphSnapshot,
        spec: &ExportSpec,
        assets: &dyn ImmutableAssetStore,
        decoder: &dyn MediaDecoder,
        limits: RenderLimits,
        cancellation: RenderCancellation,
    ) -> Result<Self, ContractError> {
        let channels = spec.channel_layout.channel_count()?;
        let mut engine = NativeEngine::new(
            graph.sample_rate.get(),
            u32::from(channels),
            graph.max_block_frames,
            limits.maximum_tracks,
            limits.maximum_clips,
        )?;
        let warmed_assets =
            decode_graph_assets(project, graph, assets, decoder, limits, &cancellation)?;
        for asset in &warmed_assets {
            engine.register(asset)?;
        }
        engine.publish(graph)?;
        Ok(Self {
            engine,
            range_start: u64::try_from(spec.range_start.0)
                .map_err(|_| error(ErrorCode::NumericOverflow, "audio_graph.range_start"))?,
            duration: spec.duration.0,
            position: 0,
            channels,
            maximum_block_frames: spec.render_block_frames,
            cancellation,
        })
    }
}

impl AudioFrameSource for NativeGraphSource {
    fn next_block(&mut self, max_frames: u32) -> Result<DecodedAudioBlock, ContractError> {
        if self.cancellation.is_cancelled() {
            return Err(ContractError::new(
                ErrorCode::Cancelled,
                "offline_render.cancelled",
                true,
            ));
        }
        if max_frames == 0 || max_frames > self.maximum_block_frames {
            return Err(error(ErrorCode::InvalidSchema, "offline_render.max_frames"));
        }
        let remaining = self
            .duration
            .checked_sub(self.position)
            .ok_or_else(|| error(ErrorCode::NumericOverflow, "offline_render.position"))?;
        let frames = u32::try_from(remaining.min(u64::from(max_frames)))
            .map_err(|_| error(ErrorCode::NumericOverflow, "offline_render.frames"))?;
        if frames == 0 {
            return Ok(DecodedAudioBlock {
                first_frame: self.range_start.checked_add(self.position).ok_or_else(|| {
                    error(ErrorCode::NumericOverflow, "offline_render.first_frame")
                })?,
                frames: 0,
                channels: self.channels,
                planar_float32: vec![Vec::new(); usize::from(self.channels)],
                end_of_stream: true,
            });
        }
        let mut planar = vec![vec![0.0_f32; frames as usize]; usize::from(self.channels)];
        let first_frame = self
            .range_start
            .checked_add(self.position)
            .ok_or_else(|| error(ErrorCode::NumericOverflow, "offline_render.first_frame"))?;
        let status = self.engine.process(&mut planar, frames, first_frame)?;
        if status.rendered_frames != frames || status.source_underruns != 0 {
            return Err(error(ErrorCode::AudioDevice, "offline_render.process"));
        }
        self.position = self
            .position
            .checked_add(u64::from(frames))
            .ok_or_else(|| error(ErrorCode::NumericOverflow, "offline_render.position"))?;
        Ok(DecodedAudioBlock {
            first_frame,
            frames,
            channels: self.channels,
            planar_float32: planar,
            end_of_stream: self.position == self.duration,
        })
    }
}

fn decode_graph_assets(
    project: &ProjectState,
    graph: &AudioGraphSnapshot,
    store: &dyn ImmutableAssetStore,
    decoder: &dyn MediaDecoder,
    limits: RenderLimits,
    cancellation: &RenderCancellation,
) -> Result<Vec<DecodedAsset>, ContractError> {
    let asset_ids = graph
        .tracks
        .iter()
        .flat_map(|track| track.clips.iter().map(|clip| clip.asset_id))
        .collect::<BTreeSet<_>>();
    let mut total_samples = 0_u64;
    let mut decoded_assets = Vec::with_capacity(asset_ids.len());
    for asset_id in asset_ids {
        check_warming_cancelled(cancellation)?;
        let asset = project
            .assets
            .get(&asset_id)
            .ok_or_else(|| error(ErrorCode::MissingAsset, "audio_graph.asset_id"))?;
        let expected = asset.audio_properties.as_ref().ok_or_else(|| {
            error(
                ErrorCode::UnsupportedFormat,
                "audio_graph.asset.audio_properties",
            )
        })?;
        if expected.frame_count.0 > limits.maximum_asset_frames {
            return Err(error(
                ErrorCode::NumericOverflow,
                "audio_graph.asset_frame_limit",
            ));
        }
        let mut session = decoder.open(asset.content_hash, store.open(asset.content_hash)?)?;
        if session.properties() != expected {
            return Err(error(
                ErrorCode::IntegrityFailure,
                "audio_graph.asset_properties",
            ));
        }
        let channels = usize::from(expected.channels);
        let mut planar = vec![Vec::new(); channels];
        let mut expected_first = 0_u64;
        loop {
            check_warming_cancelled(cancellation)?;
            let block = session.decode(2048)?;
            let shape_matches = block.channels == expected.channels
                && block.planar_float32.len() == channels
                && block
                    .planar_float32
                    .iter()
                    .all(|channel| channel.len() == block.frames as usize);
            if block.first_frame != expected_first
                || !shape_matches
                || (block.frames == 0 && !block.end_of_stream)
            {
                return Err(error(ErrorCode::MediaDecode, "audio_graph.decode_block"));
            }
            for (destination, source) in planar.iter_mut().zip(block.planar_float32) {
                if source.iter().any(|sample| !sample.is_finite()) {
                    return Err(error(
                        ErrorCode::MediaDecode,
                        "audio_graph.decode_non_finite",
                    ));
                }
                destination.extend(source);
            }
            expected_first = expected_first
                .checked_add(u64::from(block.frames))
                .ok_or_else(|| error(ErrorCode::NumericOverflow, "audio_graph.decode_frames"))?;
            if block.end_of_stream {
                break;
            }
        }
        if expected_first != expected.frame_count.0 {
            return Err(error(
                ErrorCode::IntegrityFailure,
                "audio_graph.decoded_frame_count",
            ));
        }
        let samples = expected_first
            .checked_mul(u64::from(expected.channels))
            .ok_or_else(|| error(ErrorCode::NumericOverflow, "audio_graph.decoded_samples"))?;
        total_samples = total_samples
            .checked_add(samples)
            .ok_or_else(|| error(ErrorCode::NumericOverflow, "audio_graph.total_samples"))?;
        if total_samples > limits.maximum_total_samples {
            return Err(error(
                ErrorCode::NumericOverflow,
                "audio_graph.total_sample_limit",
            ));
        }
        decoded_assets.push(DecodedAsset {
            hash: asset.content_hash,
            sample_rate: expected.sample_rate.get(),
            planar,
        });
    }
    Ok(decoded_assets)
}

fn check_warming_cancelled(cancellation: &RenderCancellation) -> Result<(), ContractError> {
    if cancellation.is_cancelled() {
        return Err(ContractError::new(
            ErrorCode::Cancelled,
            "audio_graph.warming.cancelled",
            true,
        ));
    }
    Ok(())
}

#[derive(Debug)]
struct NativeEngine {
    handle: Arc<NativeEngineHandle>,
}

#[derive(Debug)]
struct NativeEngineHandle {
    handle: NonNull<RawEngine>,
}

// SAFETY: the C++ ABI permits exactly one render consumer concurrently with the bounded
// single-producer transport submit function. Registration/publication are completed before this
// handle is shared, and Arc keeps the engine alive until both callback and control handles stop.
unsafe impl Send for NativeEngineHandle {}
// SAFETY: same invariant as Send; only the documented concurrent process/transport pair is exposed.
unsafe impl Sync for NativeEngineHandle {}

impl NativeEngine {
    fn new(
        sample_rate: u32,
        output_channels: u32,
        maximum_block_frames: u32,
        maximum_tracks: u32,
        maximum_clips: u32,
    ) -> Result<Self, ContractError> {
        let config = RawEngineConfig {
            abi_version: ABI_V1,
            sample_rate,
            output_channels,
            maximum_block_frames,
            maximum_tracks,
            maximum_clips,
        };
        let mut status = STATUS_INVALID_STATE;
        // SAFETY: config and status are valid for the duration of the call. The returned pointer is
        // uniquely owned by this wrapper and destroyed in Drop.
        let handle = unsafe { amp_audio_engine_create_v1(&raw const config, &raw mut status) };
        native_ok(status, "audio_engine.create")?;
        Ok(Self {
            handle: Arc::new(NativeEngineHandle {
                handle: NonNull::new(handle)
                    .ok_or_else(|| error(ErrorCode::AudioDevice, "audio_engine.create.pointer"))?,
            }),
        })
    }

    fn register(&mut self, asset: &DecodedAsset) -> Result<(), ContractError> {
        let frame_count = asset.frame_count()?;
        let pointers = asset
            .planar
            .iter()
            .map(Vec::as_ptr)
            .collect::<Vec<*const f32>>();
        let channels = u32::try_from(pointers.len())
            .map_err(|_| error(ErrorCode::NumericOverflow, "audio_engine.asset.channels"))?;
        let raw = RawPcmAsset {
            content_hash: raw_hash(asset.hash),
            sample_rate: asset.sample_rate,
            channels,
            frame_count,
            planar_channels: pointers.as_ptr(),
        };
        // SAFETY: the engine is valid and exclusive. Plane pointers remain valid during the call;
        // the native control-thread function deep-copies every sample before returning.
        let status = unsafe {
            amp_audio_engine_register_pcm_v1(self.handle.handle.as_ptr(), &raw const raw)
        };
        native_ok(status, "audio_engine.register_pcm")
    }

    fn publish(&mut self, graph: &AudioGraphSnapshot) -> Result<(), ContractError> {
        let clip_storage = graph
            .tracks
            .iter()
            .map(|track| track.clips.iter().map(raw_clip).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        let tracks = graph
            .tracks
            .iter()
            .zip(&clip_storage)
            .map(|(track, clips)| {
                Ok(RawRenderTrack {
                    track_uuid: *track.track_id.as_uuid().as_bytes(),
                    gain_millidb: track.gain_millidb.get(),
                    muted: u8::from(track.muted),
                    clips: clips.as_ptr(),
                    clip_count: u32::try_from(clips.len()).map_err(|_| {
                        error(ErrorCode::NumericOverflow, "audio_engine.track.clip_count")
                    })?,
                })
            })
            .collect::<Result<Vec<_>, ContractError>>()?;
        let crossfades = graph
            .crossfades
            .iter()
            .map(raw_crossfade)
            .collect::<Vec<_>>();
        let (loop_enabled, loop_start, loop_duration) =
            raw_loop(graph.transport.loop_range.as_ref());
        let raw = RawGraphSnapshot {
            abi_version: ABI_V1,
            publication_sequence: graph.publication_sequence,
            transport_transition_sequence: graph.transport.transition_sequence,
            transport_position: graph.transport.position.0,
            playing: u8::from(graph.transport.playing),
            loop_enabled,
            loop_start,
            loop_duration,
            tracks: tracks.as_ptr(),
            track_count: u32::try_from(tracks.len())
                .map_err(|_| error(ErrorCode::NumericOverflow, "audio_engine.track_count"))?,
            crossfades: crossfades.as_ptr(),
            crossfade_count: u32::try_from(crossfades.len())
                .map_err(|_| error(ErrorCode::NumericOverflow, "audio_engine.crossfade_count"))?,
        };
        // SAFETY: every pointer in raw targets storage kept alive through this call. The native
        // control-thread function validates and deep-copies the entire graph before returning.
        let status = unsafe {
            amp_audio_engine_publish_graph_v1(self.handle.handle.as_ptr(), &raw const raw)
        };
        native_ok(status, "audio_engine.publish_graph")
    }

    fn process(
        &mut self,
        planar: &mut [Vec<f32>],
        frames: u32,
        first_frame: u64,
    ) -> Result<RawProcessStatus, ContractError> {
        let mut pointers = planar
            .iter_mut()
            .map(Vec::as_mut_ptr)
            .collect::<Vec<*mut f32>>();
        let block = RawProcessBlock {
            output_channels: pointers.as_mut_ptr(),
            output_channel_count: u32::try_from(pointers.len())
                .map_err(|_| error(ErrorCode::NumericOverflow, "audio_engine.output_channels"))?,
            frames,
            device_sample_position: i64::try_from(first_frame).map_err(|_| {
                error(
                    ErrorCode::NumericOverflow,
                    "audio_engine.device_sample_position",
                )
            })?,
            monotonic_host_nanoseconds: 0,
            has_device_sample_position: 1,
            has_monotonic_host_time: 0,
            discontinuity: 0,
        };
        // SAFETY: the engine is exclusively borrowed. Every output plane has exactly frames
        // writable samples and remains alive for the bounded, non-unwinding native call.
        Ok(unsafe { amp_audio_engine_process_v1(self.handle.handle.as_ptr(), &raw const block) })
    }
}

impl Drop for NativeEngineHandle {
    fn drop(&mut self) {
        // SAFETY: callback processing is synchronous in this offline wrapper, so it is quiescent.
        // Reclaim is control-thread-only and the uniquely owned engine is destroyed exactly once.
        unsafe {
            let _ = amp_audio_engine_reclaim_v1(self.handle.as_ptr());
            amp_audio_engine_destroy_v1(self.handle.as_ptr());
        }
    }
}

#[derive(Debug)]
struct NativeTransportControl {
    engine: Arc<NativeEngineHandle>,
}

impl AudioRenderControl for NativeTransportControl {
    fn submit_transport(&self, command: &TransportCommand) -> Result<(), ContractError> {
        let raw = raw_transport_command(command);
        // SAFETY: Arc keeps the engine alive. This is the C++ ABI's bounded single-producer
        // non-RT submission function and may run concurrently with process.
        let status = unsafe {
            amp_audio_engine_submit_transport_v1(self.engine.handle.as_ptr(), &raw const raw)
        };
        match status {
            STATUS_OK => Ok(()),
            STATUS_BUFFER_TOO_SMALL => Err(ContractError::new(
                ErrorCode::AudioDevice,
                "audio_engine.transport_queue_full",
                true,
            )),
            STATUS_INVALID_ARGUMENT | STATUS_GRAPH_INVALID => Err(ContractError::new(
                ErrorCode::InvalidCommand,
                "audio_engine.transport_command",
                false,
            )),
            _ => Err(error(
                ErrorCode::AudioDevice,
                "audio_engine.transport_command",
            )),
        }
    }
}

#[derive(Debug)]
struct NativePlaybackEntrypoint {
    engine: NativeEngine,
    output_pointers: [*mut f32; MAXIMUM_PORTABLE_CHANNELS],
    output_channels: u16,
    maximum_block_frames: u32,
}

// SAFETY: the pointer array is scratch storage overwritten only through the entrypoint's exclusive
// mutable callback borrow. It never owns or retains the borrowed output planes across process.
unsafe impl Send for NativePlaybackEntrypoint {}

impl AudioRenderEntrypoint for NativePlaybackEntrypoint {
    fn process(&mut self, block: ProcessBlock<'_>) -> ProcessStatus {
        let frames = block.frames as usize;
        let valid = block.frames > 0
            && block.frames <= self.maximum_block_frames
            && block.outputs.len() == usize::from(self.output_channels)
            && block.outputs.iter().all(|plane| plane.len() >= frames);
        if !valid {
            for plane in block.outputs.iter_mut() {
                let clear_frames = plane.len().min(frames);
                plane[..clear_frames].fill(0.0);
            }
            return ProcessStatus {
                rendered_frames: 0,
                source_underruns: 0,
                silence: true,
                acknowledged_publication_sequence: 0,
                acknowledged_transport_sequence: 0,
                transport_position: None,
            };
        }
        for (destination, output) in self
            .output_pointers
            .iter_mut()
            .zip(block.outputs.iter_mut())
        {
            *destination = output.as_mut_ptr();
        }
        let raw = RawProcessBlock {
            output_channels: self.output_pointers.as_ptr(),
            output_channel_count: u32::from(self.output_channels),
            frames: block.frames,
            device_sample_position: block.device_sample_position.unwrap_or_default(),
            monotonic_host_nanoseconds: block.monotonic_host_nanoseconds.unwrap_or_default(),
            has_device_sample_position: u8::from(block.device_sample_position.is_some()),
            has_monotonic_host_time: u8::from(block.monotonic_host_nanoseconds.is_some()),
            discontinuity: u8::from(block.discontinuity),
        };
        // SAFETY: format validation guarantees the exact preallocated plane count and block bound;
        // every pointer targets at least frames writable samples for this synchronous call.
        let status = unsafe {
            amp_audio_engine_process_v1(self.engine.handle.handle.as_ptr(), &raw const raw)
        };
        ProcessStatus {
            rendered_frames: status.rendered_frames,
            source_underruns: status.source_underruns,
            silence: status.silence != 0,
            acknowledged_publication_sequence: status.acknowledged_publication_sequence,
            acknowledged_transport_sequence: status.acknowledged_transport_sequence,
            transport_position: (status.has_transport_position != 0)
                .then_some(amp_types::SamplePosition(status.transport_position)),
        }
    }
}

fn raw_transport_command(command: &TransportCommand) -> RawTransportCommand {
    let (action, position, loop_enabled, loop_start, loop_duration) = match command.action {
        TransportAction::Play => (TRANSPORT_PLAY, 0, 0, 0, 0),
        TransportAction::Pause => (TRANSPORT_PAUSE, 0, 0, 0, 0),
        TransportAction::Seek { position } => (TRANSPORT_SEEK, position.0, 0, 0, 0),
        TransportAction::SetLoop { range } => range
            .map_or((TRANSPORT_SET_LOOP, 0, 0, 0, 0), |range| {
                (TRANSPORT_SET_LOOP, 0, 1, range.start.0, range.duration.0)
            }),
    };
    RawTransportCommand {
        transition_sequence: command.transition_sequence,
        action,
        position,
        loop_enabled,
        loop_start,
        loop_duration,
    }
}

fn raw_hash(hash: Sha256Digest) -> RawHash256 {
    RawHash256 {
        bytes: *hash.as_bytes(),
    }
}

fn raw_fade(fade: Option<Fade>) -> (RawFade, u8) {
    match fade {
        Some(Fade {
            duration,
            curve: FadeCurve::LinearAmplitudeV1,
        }) => (
            RawFade {
                duration_frames: duration.0,
                curve: FADE_LINEAR_AMPLITUDE,
            },
            1,
        ),
        None => (
            RawFade {
                duration_frames: 0,
                curve: FADE_LINEAR_AMPLITUDE,
            },
            0,
        ),
    }
}

fn raw_clip(clip: &RenderClip) -> RawRenderClip {
    let (fade_in, has_fade_in) = raw_fade(clip.fade_in);
    let (fade_out, has_fade_out) = raw_fade(clip.fade_out);
    RawRenderClip {
        clip_uuid: *clip.clip_id.as_uuid().as_bytes(),
        asset_hash: raw_hash(clip.asset_hash),
        timeline_start: clip.timeline_start.0,
        source_start: clip.source_start.0,
        duration_frames: clip.duration.0,
        gain_millidb: clip.gain_millidb.get(),
        fade_in,
        fade_out,
        has_fade_in,
        has_fade_out,
        muted: u8::from(clip.muted),
    }
}

fn raw_crossfade(crossfade: &RenderCrossfade) -> RawRenderCrossfade {
    let curve = match crossfade.curve {
        CrossfadeCurve::ComplementaryLinearV1 => CROSSFADE_COMPLEMENTARY_LINEAR,
    };
    RawRenderCrossfade {
        left_clip_uuid: *crossfade.left_clip_id.as_uuid().as_bytes(),
        right_clip_uuid: *crossfade.right_clip_id.as_uuid().as_bytes(),
        timeline_start: crossfade.start.0,
        duration_frames: crossfade.duration.0,
        curve,
    }
}

fn raw_loop(range: Option<&SampleRange>) -> (u8, i64, u64) {
    range.map_or((0, 0, 0), |value| (1, value.start.0, value.duration.0))
}

fn native_ok(status: c_int, path: &'static str) -> Result<(), ContractError> {
    if status == STATUS_OK {
        return Ok(());
    }
    let code = match status {
        STATUS_INVALID_ARGUMENT | STATUS_GRAPH_INVALID => ErrorCode::InvalidSchema,
        STATUS_ASSET_MISSING => ErrorCode::MissingAsset,
        STATUS_OUT_OF_MEMORY | STATUS_BUFFER_TOO_SMALL => ErrorCode::NumericOverflow,
        _ => ErrorCode::AudioDevice,
    };
    Err(error(code, path))
}

fn error(code: ErrorCode, path: &'static str) -> ContractError {
    ContractError::new(code, path, false)
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeMap,
        io::{Cursor, Read},
        str::FromStr,
    };

    use amp_media_wav::{WavDecoder, decode_wav_bytes, verify_master_sum};
    use amp_types::{
        Asset, AssetId, AssetOrigin, AssetPutResult, AudioProperties, BitDepth, CanonicalText,
        ChannelLayout, Clip, ClipId, ClippingPolicy, DitherMode, ExportMode, FrameCount,
        GainMilliDb, MediaKind, ProjectId, SampleDuration, SamplePosition, SampleRate, Sequence,
        Track,
    };

    use super::*;

    fn id<T: FromStr<Err = ContractError>>(value: u128) -> T {
        let text = format!("{value:08x}-0000-0000-0000-000000000000");
        T::from_str(&text).expect("test id")
    }

    fn empty_project() -> ProjectState {
        ProjectState {
            schema_version: 1,
            project_id: id::<ProjectId>(1),
            name: CanonicalText::new("bridge").expect("name"),
            sample_rate: SampleRate::new(48_000).expect("rate"),
            sequence_order: Vec::new(),
            sequences: BTreeMap::new(),
            assets: BTreeMap::new(),
            prompt_families: BTreeMap::new(),
            recipes: BTreeMap::new(),
            generations: BTreeMap::new(),
            rights_records: BTreeMap::new(),
            provenance_nodes: BTreeMap::new(),
            opaque_extensions: BTreeMap::new(),
        }
    }

    #[derive(Clone, Debug)]
    struct MemoryStore(BTreeMap<Sha256Digest, Vec<u8>>);

    impl ImmutableAssetStore for MemoryStore {
        fn put(&self, _source: &mut dyn Read) -> Result<AssetPutResult, ContractError> {
            Err(error(ErrorCode::Storage, "test.store.read_only"))
        }

        fn open(&self, hash: Sha256Digest) -> Result<Box<dyn amp_types::AssetRead>, ContractError> {
            self.0
                .get(&hash)
                .cloned()
                .map(|bytes| Box::new(Cursor::new(bytes)) as Box<dyn amp_types::AssetRead>)
                .ok_or_else(|| error(ErrorCode::MissingAsset, "test.store.open"))
        }

        fn verify(&self, hash: Sha256Digest) -> Result<u64, ContractError> {
            self.0.get(&hash).map(Vec::len).map_or_else(
                || Err(error(ErrorCode::MissingAsset, "test.store.verify")),
                |length| {
                    u64::try_from(length)
                        .map_err(|_| error(ErrorCode::NumericOverflow, "test.store.length"))
                },
            )
        }
    }

    #[derive(Debug)]
    struct SignalSource {
        samples: Vec<f32>,
        position: usize,
    }

    impl AudioFrameSource for SignalSource {
        fn next_block(&mut self, max_frames: u32) -> Result<DecodedAudioBlock, ContractError> {
            let count = (self.samples.len() - self.position).min(max_frames as usize);
            let first_frame = u64::try_from(self.position)
                .map_err(|_| error(ErrorCode::NumericOverflow, "test.source.position"))?;
            let samples = self.samples[self.position..self.position + count].to_vec();
            self.position += count;
            Ok(DecodedAudioBlock {
                first_frame,
                frames: u32::try_from(count)
                    .map_err(|_| error(ErrorCode::NumericOverflow, "test.source.frames"))?,
                channels: 1,
                planar_float32: vec![samples],
                end_of_stream: self.position == self.samples.len(),
            })
        }
    }

    fn wav_fixture(samples: Vec<f32>) -> (Vec<u8>, Sha256Digest) {
        let spec = ExportSpec {
            format: ExportFormat::WavMaster,
            mode: ExportMode::PrivateExperiment,
            range_start: SamplePosition(0),
            duration: SampleDuration(samples.len() as u64),
            selected_track_ids: vec![id::<TrackId>(99)],
            sample_rate: SampleRate::new(48_000).expect("rate"),
            channel_layout: ChannelLayout::Mono,
            bit_depth: BitDepth::Float32,
            render_block_frames: 32,
            dither: DitherMode::None,
            clipping_policy: ClippingPolicy::Fail,
            purpose: CanonicalText::new("asset fixture").expect("purpose"),
            recipient: None,
            deterministic_seed: 7,
        };
        let mut bytes = Vec::new();
        let hash = WavFileWriter
            .write(
                &spec,
                &mut SignalSource {
                    samples,
                    position: 0,
                },
                &mut bytes,
            )
            .expect("fixture WAV");
        (bytes, hash)
    }

    struct RenderFixture {
        project: ProjectState,
        store: MemoryStore,
        sequence_id: SequenceId,
        first_track: TrackId,
        second_track: TrackId,
    }

    #[allow(clippy::too_many_lines)]
    fn render_fixture() -> RenderFixture {
        let first_asset = id::<AssetId>(10);
        let second_asset = id::<AssetId>(11);
        let first_track = id::<TrackId>(12);
        let second_track = id::<TrackId>(13);
        let first_clip = id::<ClipId>(14);
        let second_clip = id::<ClipId>(15);
        let sequence_id = id::<SequenceId>(16);
        let first_signal = (0..128)
            .map(|index| if index % 8 < 4 { 0.125 } else { -0.125 })
            .collect::<Vec<_>>();
        let mut second_signal = vec![0.0; 128];
        second_signal[0] = 0.25;
        second_signal[31] = -0.25;
        let (first_bytes, first_hash) = wav_fixture(first_signal);
        let (second_bytes, second_hash) = wav_fixture(second_signal);
        let properties = AudioProperties {
            sample_rate: SampleRate::new(48_000).expect("rate"),
            channels: 1,
            frame_count: FrameCount(128),
            channel_layout: ChannelLayout::Mono,
        };
        let mut project = empty_project();
        project.assets = BTreeMap::from([
            (
                first_asset,
                Asset {
                    asset_id: first_asset,
                    content_hash: first_hash,
                    byte_length: first_bytes.len() as u64,
                    media_kind: MediaKind::Wav,
                    audio_properties: Some(properties.clone()),
                    source_metadata_hash: None,
                    origin: AssetOrigin::Original,
                },
            ),
            (
                second_asset,
                Asset {
                    asset_id: second_asset,
                    content_hash: second_hash,
                    byte_length: second_bytes.len() as u64,
                    media_kind: MediaKind::Wav,
                    audio_properties: Some(properties),
                    source_metadata_hash: None,
                    origin: AssetOrigin::Original,
                },
            ),
        ]);
        project.sequence_order.push(sequence_id);
        project.sequences.insert(
            sequence_id,
            Sequence {
                sequence_id,
                name: CanonicalText::new("main").expect("name"),
                track_order: vec![first_track, second_track],
                tracks: BTreeMap::from([
                    (
                        first_track,
                        Track {
                            track_id: first_track,
                            name: CanonicalText::new("tone").expect("name"),
                            kind: TrackKind::Audio,
                            clip_order: vec![first_clip],
                            clips: BTreeMap::from([(
                                first_clip,
                                Clip {
                                    clip_id: first_clip,
                                    asset_id: first_asset,
                                    timeline_start: SamplePosition(0),
                                    source_start: FrameCount(0),
                                    duration: SampleDuration(128),
                                    gain_millidb: GainMilliDb::UNITY,
                                    fade_in: None,
                                    fade_out: None,
                                    muted: false,
                                },
                            )]),
                            gain_millidb: GainMilliDb::UNITY,
                            muted: false,
                            opaque_device_state: Vec::new(),
                        },
                    ),
                    (
                        second_track,
                        Track {
                            track_id: second_track,
                            name: CanonicalText::new("impulse").expect("name"),
                            kind: TrackKind::Audio,
                            clip_order: vec![second_clip],
                            clips: BTreeMap::from([(
                                second_clip,
                                Clip {
                                    clip_id: second_clip,
                                    asset_id: second_asset,
                                    timeline_start: SamplePosition(16),
                                    source_start: FrameCount(0),
                                    duration: SampleDuration(64),
                                    gain_millidb: GainMilliDb::UNITY,
                                    fade_in: None,
                                    fade_out: None,
                                    muted: false,
                                },
                            )]),
                            gain_millidb: GainMilliDb::UNITY,
                            muted: false,
                            opaque_device_state: Vec::new(),
                        },
                    ),
                ]),
                crossfades: BTreeMap::new(),
            },
        );
        RenderFixture {
            project,
            store: MemoryStore(BTreeMap::from([
                (first_hash, first_bytes),
                (second_hash, second_bytes),
            ])),
            sequence_id,
            first_track,
            second_track,
        }
    }

    fn render_spec(format: ExportFormat, tracks: Vec<TrackId>, block: u32) -> ExportSpec {
        ExportSpec {
            format,
            mode: ExportMode::PrivateExperiment,
            range_start: SamplePosition(0),
            duration: SampleDuration(128),
            selected_track_ids: tracks,
            sample_rate: SampleRate::new(48_000).expect("rate"),
            channel_layout: ChannelLayout::Mono,
            bit_depth: BitDepth::Float32,
            render_block_frames: block,
            dither: DitherMode::None,
            clipping_policy: ClippingPolicy::Fail,
            purpose: CanonicalText::new("bridge conformance").expect("purpose"),
            recipient: None,
            deterministic_seed: 7,
        }
    }

    #[test]
    fn compiler_rejects_stale_tree_and_duplicate_selection() {
        let mut project = empty_project();
        let sequence_id = id::<SequenceId>(2);
        let track_id = id::<TrackId>(3);
        project.sequence_order.push(sequence_id);
        project.sequences.insert(
            sequence_id,
            Sequence {
                sequence_id,
                name: CanonicalText::new("main").expect("name"),
                track_order: vec![track_id],
                tracks: BTreeMap::from([(
                    track_id,
                    Track {
                        track_id,
                        name: CanonicalText::new("track").expect("name"),
                        kind: TrackKind::Audio,
                        clip_order: Vec::new(),
                        clips: BTreeMap::new(),
                        gain_millidb: GainMilliDb::UNITY,
                        muted: false,
                        opaque_device_state: Vec::new(),
                    },
                )]),
                crossfades: BTreeMap::new(),
            },
        );
        let mut spec = ExportSpec {
            format: ExportFormat::WavMaster,
            mode: ExportMode::PrivateExperiment,
            range_start: SamplePosition(0),
            duration: SampleDuration(64),
            selected_track_ids: vec![track_id, track_id],
            sample_rate: project.sample_rate,
            channel_layout: ChannelLayout::Mono,
            bit_depth: BitDepth::Float32,
            render_block_frames: 32,
            dither: DitherMode::None,
            clipping_policy: ClippingPolicy::Fail,
            purpose: CanonicalText::new("test").expect("purpose"),
            recipient: None,
            deterministic_seed: 1,
        };
        let hash = project.tree_hash().expect("hash");
        assert!(
            compile_project_graph(
                &project,
                Sha256Digest::of_bytes(b"stale"),
                sequence_id,
                &spec,
                1,
                RenderLimits::default(),
            )
            .is_err()
        );
        assert!(
            compile_project_graph(
                &project,
                hash,
                sequence_id,
                &spec,
                1,
                RenderLimits::default(),
            )
            .is_err()
        );
        spec.selected_track_ids.pop();
        assert!(
            compile_project_graph(
                &project,
                hash,
                sequence_id,
                &spec,
                1,
                RenderLimits::default(),
            )
            .is_ok()
        );
    }

    #[test]
    fn native_master_stems_are_deterministic_and_sum_after_decode() {
        let fixture = render_fixture();
        let hash = fixture.project.tree_hash().expect("hash");
        let decoder = WavDecoder;
        let master_32_spec = render_spec(
            ExportFormat::WavMaster,
            vec![fixture.first_track, fixture.second_track],
            32,
        );
        let master_32 = render_project_wav(RenderRequest {
            project: &fixture.project,
            expected_tree_hash: hash,
            sequence_id: fixture.sequence_id,
            spec: &master_32_spec,
            assets: &fixture.store,
            decoder: &decoder,
            limits: RenderLimits::default(),
            cancellation: RenderCancellation::default(),
        })
        .expect("master 32");
        let master_64_spec = render_spec(
            ExportFormat::WavMaster,
            vec![fixture.first_track, fixture.second_track],
            64,
        );
        let master_64 = render_project_wav(RenderRequest {
            project: &fixture.project,
            expected_tree_hash: hash,
            sequence_id: fixture.sequence_id,
            spec: &master_64_spec,
            assets: &fixture.store,
            decoder: &decoder,
            limits: RenderLimits::default(),
            cancellation: RenderCancellation::default(),
        })
        .expect("master 64");
        assert_eq!(master_32.bytes, master_64.bytes);
        assert_eq!(master_32.content_hash, master_64.content_hash);
        assert!(!master_32.verification.silent);
        assert_eq!(master_32.verification.clipped_samples, 0);

        let first_spec = render_spec(ExportFormat::WavStems, vec![fixture.first_track], 32);
        let first = render_project_wav(RenderRequest {
            project: &fixture.project,
            expected_tree_hash: hash,
            sequence_id: fixture.sequence_id,
            spec: &first_spec,
            assets: &fixture.store,
            decoder: &decoder,
            limits: RenderLimits::default(),
            cancellation: RenderCancellation::default(),
        })
        .expect("first stem");
        let second_spec = render_spec(ExportFormat::WavStems, vec![fixture.second_track], 32);
        let second = render_project_wav(RenderRequest {
            project: &fixture.project,
            expected_tree_hash: hash,
            sequence_id: fixture.sequence_id,
            spec: &second_spec,
            assets: &fixture.store,
            decoder: &decoder,
            limits: RenderLimits::default(),
            cancellation: RenderCancellation::default(),
        })
        .expect("second stem");
        assert_ne!(first.content_hash, second.content_hash);
        let decoded_master =
            decode_wav_bytes(master_32.content_hash, &master_32.bytes).expect("master decode");
        let decoded_first =
            decode_wav_bytes(first.content_hash, &first.bytes).expect("first decode");
        let decoded_second =
            decode_wav_bytes(second.content_hash, &second.bytes).expect("second decode");
        verify_master_sum(&decoded_master, &[decoded_first, decoded_second], 1.0e-7)
            .expect("master sum");
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn prepared_live_endpoint_applies_transport_at_native_block_boundaries() {
        let fixture = render_fixture();
        let hash = fixture.project.tree_hash().expect("hash");
        let spec = render_spec(
            ExportFormat::WavMaster,
            vec![fixture.first_track, fixture.second_track],
            32,
        );
        let mut graph = compile_project_graph(
            &fixture.project,
            hash,
            fixture.sequence_id,
            &spec,
            1,
            RenderLimits::default(),
        )
        .expect("graph");
        graph.transport.playing = false;
        let mut endpoint = prepare_playback_endpoint(PlaybackEndpointRequest {
            project: &fixture.project,
            graph: &graph,
            channel_layout: ChannelLayout::Mono,
            assets: &fixture.store,
            decoder: &WavDecoder,
            limits: RenderLimits::default(),
            cancellation: RenderCancellation::default(),
        })
        .expect("playback endpoint");
        let control = endpoint.control();

        control
            .submit_transport(&TransportCommand {
                transition_sequence: 2,
                action: TransportAction::Play,
            })
            .expect("play");
        let mut first = [0.0_f32; 32];
        let mut first_outputs: [&mut [f32]; 1] = [&mut first];
        let first_status = endpoint.process(ProcessBlock {
            outputs: &mut first_outputs,
            frames: 32,
            device_sample_position: Some(0),
            monotonic_host_nanoseconds: Some(10),
            discontinuity: false,
        });
        assert_eq!(first_status.rendered_frames, 32);
        assert_eq!(first_status.acknowledged_transport_sequence, 2);
        assert_eq!(first_status.transport_position, Some(SamplePosition(32)));
        assert!(!first_status.silence);

        control
            .submit_transport(&TransportCommand {
                transition_sequence: 3,
                action: TransportAction::Pause,
            })
            .expect("pause");
        let mut paused = [7.0_f32; 32];
        let mut paused_outputs: [&mut [f32]; 1] = [&mut paused];
        let paused_status = endpoint.process(ProcessBlock {
            outputs: &mut paused_outputs,
            frames: 32,
            device_sample_position: Some(32),
            monotonic_host_nanoseconds: Some(20),
            discontinuity: true,
        });
        assert!(paused_status.silence);
        assert_eq!(paused_status.transport_position, Some(SamplePosition(32)));
        assert!(paused.iter().all(|sample| sample.abs() < f32::EPSILON));

        for command in [
            TransportCommand {
                transition_sequence: 4,
                action: TransportAction::SetLoop {
                    range: Some(SampleRange {
                        start: SamplePosition(16),
                        duration: SampleDuration(16),
                    }),
                },
            },
            TransportCommand {
                transition_sequence: 5,
                action: TransportAction::Seek {
                    position: SamplePosition(16),
                },
            },
            TransportCommand {
                transition_sequence: 6,
                action: TransportAction::Play,
            },
        ] {
            control.submit_transport(&command).expect("transport");
        }
        let mut looped = [0.0_f32; 32];
        let mut looped_outputs: [&mut [f32]; 1] = [&mut looped];
        let looped_status = endpoint.process(ProcessBlock {
            outputs: &mut looped_outputs,
            frames: 32,
            device_sample_position: Some(64),
            monotonic_host_nanoseconds: Some(30),
            discontinuity: false,
        });
        assert_eq!(looped_status.acknowledged_transport_sequence, 6);
        assert_eq!(looped_status.transport_position, Some(SamplePosition(16)));
        assert!(
            control
                .submit_transport(&TransportCommand {
                    transition_sequence: 6,
                    action: TransportAction::Pause,
                })
                .is_err()
        );

        let mut oversized = [9.0_f32; 33];
        let mut oversized_outputs: [&mut [f32]; 1] = [&mut oversized];
        let invalid = endpoint.process(ProcessBlock {
            outputs: &mut oversized_outputs,
            frames: 33,
            device_sample_position: None,
            monotonic_host_nanoseconds: None,
            discontinuity: false,
        });
        assert_eq!(invalid.rendered_frames, 0);
        assert!(invalid.silence);
        assert!(oversized.iter().all(|sample| sample.abs() < f32::EPSILON));
    }

    #[test]
    fn cancellation_and_missing_media_fail_before_a_render_is_returned() {
        let fixture = render_fixture();
        let hash = fixture.project.tree_hash().expect("hash");
        let spec = render_spec(
            ExportFormat::WavMaster,
            vec![fixture.first_track, fixture.second_track],
            32,
        );
        let cancellation = RenderCancellation::default();
        cancellation.cancel();
        let cancelled = render_project_wav(RenderRequest {
            project: &fixture.project,
            expected_tree_hash: hash,
            sequence_id: fixture.sequence_id,
            spec: &spec,
            assets: &fixture.store,
            decoder: &WavDecoder,
            limits: RenderLimits::default(),
            cancellation,
        })
        .expect_err("cancelled render");
        assert_eq!(cancelled.code, ErrorCode::Cancelled);
        assert_eq!(cancelled.path, "audio_graph.warming.cancelled");

        let missing_store = MemoryStore(BTreeMap::new());
        let missing = render_project_wav(RenderRequest {
            project: &fixture.project,
            expected_tree_hash: hash,
            sequence_id: fixture.sequence_id,
            spec: &spec,
            assets: &missing_store,
            decoder: &WavDecoder,
            limits: RenderLimits::default(),
            cancellation: RenderCancellation::default(),
        })
        .expect_err("missing media");
        assert_eq!(missing.code, ErrorCode::MissingAsset);
    }

    #[test]
    fn corrupt_media_and_warming_overflow_fail_closed() {
        let fixture = render_fixture();
        let hash = fixture.project.tree_hash().expect("hash");
        let spec = render_spec(
            ExportFormat::WavMaster,
            vec![fixture.first_track, fixture.second_track],
            32,
        );
        let mut corrupt_store = fixture.store.clone();
        let bytes = corrupt_store
            .0
            .values_mut()
            .next()
            .expect("fixture asset bytes");
        bytes[0] ^= 0xff;
        let corrupt = render_project_wav(RenderRequest {
            project: &fixture.project,
            expected_tree_hash: hash,
            sequence_id: fixture.sequence_id,
            spec: &spec,
            assets: &corrupt_store,
            decoder: &WavDecoder,
            limits: RenderLimits::default(),
            cancellation: RenderCancellation::default(),
        })
        .expect_err("corrupt media");
        assert_eq!(corrupt.code, ErrorCode::IntegrityFailure);

        let limited = render_project_wav(RenderRequest {
            project: &fixture.project,
            expected_tree_hash: hash,
            sequence_id: fixture.sequence_id,
            spec: &spec,
            assets: &fixture.store,
            decoder: &WavDecoder,
            limits: RenderLimits {
                maximum_total_samples: 1,
                ..RenderLimits::default()
            },
            cancellation: RenderCancellation::default(),
        })
        .expect_err("warming limit");
        assert_eq!(limited.code, ErrorCode::NumericOverflow);
    }
}
