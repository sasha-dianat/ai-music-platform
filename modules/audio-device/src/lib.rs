//! Portable playback lifecycle and deterministic null-device infrastructure.
//!
//! Native CoreAudio/WASAPI adapters implement the same frozen port. This crate deliberately owns
//! no OS types and makes no hardware-support claim.

use std::{collections::VecDeque, fmt, sync::Arc};

use amp_types::{
    AudioDeviceBackend, AudioRenderControl, AudioRenderEndpoint, BackendState, CanonicalText,
    ChannelLayout, ContractError, DeviceCapabilities, DeviceDescriptor, DeviceEvent,
    DeviceFallbackCode, DeviceMode, DeviceOpenFailure, DeviceRequest, ErrorCode, NegotiatedStream,
    ProcessBlock, ProcessStatus, SamplePosition, SampleRange, SampleRate, TransportAction,
    TransportCommand, TransportSnapshot,
};

/// One deterministic null-device endpoint and its exact portable capabilities.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NullDeviceProfile {
    pub descriptor: DeviceDescriptor,
    pub capabilities: DeviceCapabilities,
    pub nominal_buffer_frames: u32,
    pub input_latency_frames: u32,
    pub output_latency_frames: u32,
    pub clock_domain: CanonicalText,
}

impl NullDeviceProfile {
    /// Creates the standard 48 kHz stereo profile used by portable lifecycle tests.
    ///
    /// # Errors
    ///
    /// Returns a canonical-text error only if a static Foundation identifier becomes invalid.
    pub fn foundation_stereo() -> Result<Self, ContractError> {
        let local_device_id = CanonicalText::new("null-output")?;
        Ok(Self {
            descriptor: DeviceDescriptor {
                local_device_id: local_device_id.clone(),
                display_name: CanonicalText::new("Deterministic Null Output")?,
                is_default: true,
                input_channels: 0,
                output_channels: 2,
            },
            capabilities: DeviceCapabilities {
                local_device_id,
                sample_rates: vec![SampleRate::new(48_000)?],
                channel_layouts: vec![ChannelLayout::Stereo],
                minimum_buffer_frames: 32,
                maximum_buffer_frames: 2048,
                modes: vec![DeviceMode::SharedPreferred, DeviceMode::SharedRequired],
            },
            nominal_buffer_frames: 128,
            input_latency_frames: 0,
            output_latency_frames: 128,
            clock_domain: CanonicalText::new("null-monotonic-v1")?,
        })
    }

    fn validate(&self) -> Result<(), ContractError> {
        if self.descriptor.local_device_id != self.capabilities.local_device_id
            || self.descriptor.output_channels == 0
            || self.capabilities.sample_rates.is_empty()
            || self.capabilities.channel_layouts.is_empty()
            || self.capabilities.modes.is_empty()
            || !(32..=2048).contains(&self.capabilities.minimum_buffer_frames)
            || self.capabilities.maximum_buffer_frames < self.capabilities.minimum_buffer_frames
            || self.capabilities.maximum_buffer_frames > 2048
            || !(self.capabilities.minimum_buffer_frames..=self.capabilities.maximum_buffer_frames)
                .contains(&self.nominal_buffer_frames)
        {
            return Err(device_error("null_backend.profile", false));
        }
        Ok(())
    }
}

/// Synchronous, deterministic backend for lifecycle, recovery, and long-run fault harnesses.
#[derive(Debug)]
pub struct NullAudioBackend {
    profiles: Vec<NullDeviceProfile>,
    state: BackendState,
    endpoint: Option<AudioRenderEndpoint>,
    negotiated: Option<NegotiatedStream>,
    events: VecDeque<DeviceEvent>,
    last_process_status: Option<ProcessStatus>,
    device_sample_position: i64,
    monotonic_host_nanoseconds: u64,
}

impl NullAudioBackend {
    /// Creates a closed backend from one or more validated portable profiles.
    ///
    /// # Errors
    ///
    /// Returns `AudioDevice` for an empty, duplicate, or internally inconsistent profile set.
    pub fn new(profiles: Vec<NullDeviceProfile>) -> Result<Self, ContractError> {
        if profiles.is_empty() {
            return Err(device_error("null_backend.profiles", false));
        }
        for (index, profile) in profiles.iter().enumerate() {
            profile.validate()?;
            if profiles[..index]
                .iter()
                .any(|prior| prior.descriptor.local_device_id == profile.descriptor.local_device_id)
            {
                return Err(device_error("null_backend.profile_duplicate", false));
            }
        }
        Ok(Self {
            profiles,
            state: BackendState::Closed,
            endpoint: None,
            negotiated: None,
            events: VecDeque::new(),
            last_process_status: None,
            device_sample_position: 0,
            monotonic_host_nanoseconds: 0,
        })
    }

    /// Adds an available device to the non-RT simulation inventory.
    ///
    /// # Errors
    ///
    /// Returns `AudioDevice` for an invalid or duplicate profile.
    pub fn add_profile(&mut self, profile: NullDeviceProfile) -> Result<(), ContractError> {
        profile.validate()?;
        if self.profiles.iter().any(|existing| {
            existing.descriptor.local_device_id == profile.descriptor.local_device_id
        }) {
            return Err(device_error("null_backend.profile_duplicate", false));
        }
        self.profiles.push(profile);
        Ok(())
    }

    /// Removes a device and emits the same local event a native adapter would enqueue.
    ///
    /// # Errors
    ///
    /// Returns `NotFound` when the local device is not currently available.
    pub fn remove_device(&mut self, local_device_id: &CanonicalText) -> Result<(), ContractError> {
        let index = self
            .profiles
            .iter()
            .position(|profile| profile.descriptor.local_device_id == *local_device_id)
            .ok_or_else(|| ContractError::new(ErrorCode::NotFound, "null_backend.device", false))?;
        self.profiles.remove(index);
        self.events.push_back(DeviceEvent::Removed {
            local_device_id: local_device_id.clone(),
        });
        Ok(())
    }

    /// Enqueues one deterministic non-RT device notification.
    pub fn inject_event(&mut self, event: DeviceEvent) {
        self.events.push_back(event);
    }

    /// Drives one already-allocated callback block synchronously.
    ///
    /// This is a non-RT test/offline clock. Native adapters call the same endpoint directly from
    /// their platform callback after validating the negotiated format.
    ///
    /// # Errors
    ///
    /// Returns `AudioDevice` for an invalid lifecycle state, callback shape/bound, render result,
    /// or simulated clock overflow.
    pub fn pump_callback<'a>(
        &mut self,
        outputs: &'a mut [&'a mut [f32]],
        frames: u32,
        discontinuity: bool,
    ) -> Result<ProcessStatus, ContractError> {
        if self.state != BackendState::Started {
            return Err(device_error("null_backend.pump.state", false));
        }
        let stream = self
            .negotiated
            .as_ref()
            .ok_or_else(|| device_error("null_backend.pump.stream", false))?;
        if frames == 0
            || frames > stream.max_callback_frames
            || outputs.len() != usize::from(stream.output_channels)
            || outputs.iter().any(|plane| plane.len() < frames as usize)
        {
            return Err(device_error("null_backend.pump.block", false));
        }
        let endpoint = self
            .endpoint
            .as_mut()
            .ok_or_else(|| device_error("null_backend.pump.endpoint", false))?;
        let status = endpoint.process(ProcessBlock {
            outputs,
            frames,
            device_sample_position: Some(self.device_sample_position),
            monotonic_host_nanoseconds: Some(self.monotonic_host_nanoseconds),
            discontinuity,
        });
        if status.rendered_frames != frames {
            return Err(device_error("null_backend.pump.rendered_frames", true));
        }
        self.device_sample_position = self
            .device_sample_position
            .checked_add(i64::from(frames))
            .ok_or_else(|| device_error("null_backend.device_position", false))?;
        let elapsed = u64::from(frames)
            .checked_mul(1_000_000_000)
            .and_then(|numerator| numerator.checked_div(u64::from(stream.sample_rate.get())))
            .ok_or_else(|| device_error("null_backend.host_time", false))?;
        self.monotonic_host_nanoseconds = self
            .monotonic_host_nanoseconds
            .checked_add(elapsed)
            .ok_or_else(|| device_error("null_backend.host_time", false))?;
        self.last_process_status = Some(status);
        Ok(status)
    }

    #[allow(clippy::too_many_lines)]
    fn negotiate(
        &self,
        request: &DeviceRequest,
        endpoint: &AudioRenderEndpoint,
    ) -> Result<NegotiatedStream, ContractError> {
        if self.state != BackendState::Closed
            || request.minimum_buffer_frames == 0
            || request.maximum_buffer_frames < request.minimum_buffer_frames
            || !(32..=2048).contains(&request.minimum_buffer_frames)
            || request.maximum_buffer_frames > 2048
        {
            return Err(device_error("audio_device.open.request", false));
        }
        endpoint.format().validate()?;
        if request.requested_sample_rate != endpoint.format().sample_rate
            || request.requested_channel_layout != endpoint.format().channel_layout
        {
            return Err(device_error("audio_device.open.render_format", false));
        }

        let requested = request.local_device_id.as_ref();
        let exact = requested.and_then(|id| {
            self.profiles
                .iter()
                .find(|profile| profile.descriptor.local_device_id == *id)
        });
        let profile = exact
            .or_else(|| {
                self.profiles
                    .iter()
                    .find(|profile| profile.descriptor.is_default)
            })
            .or_else(|| self.profiles.first())
            .ok_or_else(|| device_error("audio_device.open.no_devices", true))?;

        let mut fallback = None;
        if requested.is_some() && exact.is_none() {
            fallback = Some((
                DeviceFallbackCode::DefaultDeviceSelected,
                "requested device unavailable; selected default",
            ));
        }
        if !profile
            .capabilities
            .sample_rates
            .contains(&endpoint.format().sample_rate)
        {
            return Err(device_error("audio_device.open.sample_rate", false));
        }
        if !profile
            .capabilities
            .channel_layouts
            .contains(&endpoint.format().channel_layout)
            || profile.descriptor.output_channels != endpoint.format().output_channels
        {
            return Err(device_error("audio_device.open.channel_layout", false));
        }

        let effective_mode = if profile.capabilities.modes.contains(&request.mode) {
            request.mode
        } else if profile
            .capabilities
            .modes
            .contains(&DeviceMode::SharedPreferred)
        {
            DeviceMode::SharedPreferred
        } else if profile
            .capabilities
            .modes
            .contains(&DeviceMode::SharedRequired)
        {
            DeviceMode::SharedRequired
        } else {
            return Err(device_error("audio_device.open.mode", false));
        };
        if effective_mode != request.mode && fallback.is_none() {
            fallback = Some((
                DeviceFallbackCode::SharedModeSelected,
                "requested mode unavailable; selected shared mode",
            ));
        }

        let minimum = request
            .minimum_buffer_frames
            .max(profile.capabilities.minimum_buffer_frames);
        let maximum = request
            .maximum_buffer_frames
            .min(profile.capabilities.maximum_buffer_frames)
            .min(endpoint.format().maximum_block_frames);
        if minimum > maximum {
            return Err(device_error("audio_device.open.buffer_range", false));
        }
        let nominal = profile.nominal_buffer_frames.clamp(minimum, maximum);
        if (maximum != request.maximum_buffer_frames || nominal != profile.nominal_buffer_frames)
            && fallback.is_none()
        {
            fallback = Some((
                DeviceFallbackCode::BufferSizeChanged,
                "device callback range constrained the requested maximum",
            ));
        }
        let (fallback_code, fallback_diagnostic) = fallback
            .map_or((None, None), |(code, diagnostic)| {
                (Some(code), CanonicalText::new(diagnostic).ok())
            });
        let stream = NegotiatedStream {
            local_device_id: profile.descriptor.local_device_id.clone(),
            effective_mode,
            sample_rate: endpoint.format().sample_rate,
            channel_layout: endpoint.format().channel_layout.clone(),
            output_channels: endpoint.format().output_channels,
            max_callback_frames: maximum,
            nominal_buffer_frames: nominal,
            input_latency_frames: profile.input_latency_frames,
            output_latency_frames: profile.output_latency_frames,
            clock_domain: profile.clock_domain.clone(),
            fallback_code,
            fallback_diagnostic,
        };
        stream.validate()?;
        Ok(stream)
    }
}

impl AudioDeviceBackend for NullAudioBackend {
    fn state(&self) -> BackendState {
        self.state
    }

    fn last_process_status(&self) -> Option<ProcessStatus> {
        self.last_process_status
    }

    fn enumerate(&self) -> Result<Vec<DeviceDescriptor>, ContractError> {
        Ok(self
            .profiles
            .iter()
            .map(|profile| profile.descriptor.clone())
            .collect())
    }

    fn probe(&self, local_device_id: &CanonicalText) -> Result<DeviceCapabilities, ContractError> {
        self.profiles
            .iter()
            .find(|profile| profile.descriptor.local_device_id == *local_device_id)
            .map(|profile| profile.capabilities.clone())
            .ok_or_else(|| ContractError::new(ErrorCode::NotFound, "audio_device.probe", false))
    }

    fn open(
        &mut self,
        request: &DeviceRequest,
        endpoint: AudioRenderEndpoint,
    ) -> Result<NegotiatedStream, DeviceOpenFailure> {
        match self.negotiate(request, &endpoint) {
            Ok(stream) => {
                self.endpoint = Some(endpoint);
                self.negotiated = Some(stream.clone());
                self.last_process_status = None;
                self.state = BackendState::Open;
                Ok(stream)
            }
            Err(error) => Err(DeviceOpenFailure { error, endpoint }),
        }
    }

    fn start(&mut self) -> Result<(), ContractError> {
        if self.state != BackendState::Open || self.endpoint.is_none() {
            return Err(device_error("audio_device.start.state", false));
        }
        self.state = BackendState::Started;
        Ok(())
    }

    fn request_stop(&mut self) -> Result<(), ContractError> {
        match self.state {
            BackendState::Started => self.state = BackendState::StopRequested,
            BackendState::StopRequested => {}
            _ => return Err(device_error("audio_device.request_stop.state", false)),
        }
        Ok(())
    }

    fn wait_stopped(&mut self, timeout_milliseconds: u32) -> Result<(), ContractError> {
        if self.state != BackendState::StopRequested || timeout_milliseconds == 0 {
            return Err(device_error("audio_device.wait_stopped.state", false));
        }
        self.state = BackendState::Stopped;
        Ok(())
    }

    fn close(&mut self) -> Result<AudioRenderEndpoint, ContractError> {
        if !matches!(self.state, BackendState::Open | BackendState::Stopped) {
            return Err(device_error("audio_device.close.state", false));
        }
        let endpoint = self
            .endpoint
            .take()
            .ok_or_else(|| device_error("audio_device.close.endpoint", false))?;
        self.negotiated = None;
        self.state = BackendState::Closed;
        Ok(endpoint)
    }

    fn poll_events(&mut self) -> Vec<DeviceEvent> {
        self.events.drain(..).collect()
    }
}

/// Result of one non-RT device-event poll and recovery pass.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RecoveryOutcome {
    NoAction {
        events: Vec<DeviceEvent>,
    },
    Recovered {
        events: Vec<DeviceEvent>,
        stream: NegotiatedStream,
        resume_position: Option<SamplePosition>,
    },
}

/// Owns device lifecycle while transport control remains on a lock-free render handle.
pub struct PlaybackController<B: AudioDeviceBackend> {
    backend: B,
    request: DeviceRequest,
    endpoint: Option<AudioRenderEndpoint>,
    control: Arc<dyn AudioRenderControl>,
    negotiated: Option<NegotiatedStream>,
    transport: TransportSnapshot,
    next_transition_sequence: u64,
    recovery_count: u64,
}

impl<B: AudioDeviceBackend> fmt::Debug for PlaybackController<B> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PlaybackController")
            .field("backend_state", &self.backend.state())
            .field("request", &self.request)
            .field("negotiated", &self.negotiated)
            .field("transport", &self.transport)
            .field("recovery_count", &self.recovery_count)
            .finish_non_exhaustive()
    }
}

impl<B: AudioDeviceBackend> PlaybackController<B> {
    /// Creates a stopped controller without opening the device.
    ///
    /// # Errors
    ///
    /// Returns a typed contract error for an invalid initial transport sequence or loop range.
    pub fn new(
        backend: B,
        endpoint: AudioRenderEndpoint,
        request: DeviceRequest,
        initial_transport: TransportSnapshot,
    ) -> Result<Self, ContractError> {
        if initial_transport.transition_sequence == 0 {
            return Err(ContractError::new(
                ErrorCode::InvalidCommand,
                "playback.transport.sequence",
                false,
            ));
        }
        validate_loop(initial_transport.loop_range.as_ref())?;
        let next_transition_sequence = initial_transport
            .transition_sequence
            .checked_add(1)
            .ok_or_else(|| {
                ContractError::new(
                    ErrorCode::NumericOverflow,
                    "playback.transport.sequence",
                    false,
                )
            })?;
        let control = endpoint.control();
        Ok(Self {
            backend,
            request,
            endpoint: Some(endpoint),
            control,
            negotiated: None,
            transport: initial_transport,
            next_transition_sequence,
            recovery_count: 0,
        })
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    pub fn negotiated_stream(&self) -> Option<&NegotiatedStream> {
        self.negotiated.as_ref()
    }

    pub fn transport(&self) -> &TransportSnapshot {
        &self.transport
    }

    pub fn recovery_count(&self) -> u64 {
        self.recovery_count
    }

    /// Opens (or retries opening) and starts the selected backend without losing endpoint ownership.
    ///
    /// # Errors
    ///
    /// Returns the backend's typed negotiation/start failure. A failed open leaves the endpoint
    /// attached to the controller for a later retry.
    pub fn start(&mut self) -> Result<&NegotiatedStream, ContractError> {
        if self.backend.state() == BackendState::Closed {
            let endpoint = self
                .endpoint
                .take()
                .ok_or_else(|| device_error("playback.start.endpoint", false))?;
            match self.backend.open(&self.request, endpoint) {
                Ok(stream) => self.negotiated = Some(stream),
                Err(failure) => {
                    self.endpoint = Some(failure.endpoint);
                    return Err(failure.error);
                }
            }
        }
        if self.backend.state() == BackendState::Open {
            self.backend.start()?;
        }
        if self.backend.state() != BackendState::Started {
            return Err(device_error("playback.start.state", false));
        }
        self.negotiated
            .as_ref()
            .ok_or_else(|| device_error("playback.start.stream", false))
    }

    /// Queues play at the next render-block boundary.
    ///
    /// # Errors
    ///
    /// Returns a typed command/backpressure error without changing the desired transport state.
    pub fn play(&mut self) -> Result<(), ContractError> {
        self.submit(TransportAction::Play)
    }

    /// Queues pause at the next render-block boundary.
    ///
    /// # Errors
    ///
    /// Returns a typed command/backpressure error without changing the desired transport state.
    pub fn pause(&mut self) -> Result<(), ContractError> {
        self.submit(TransportAction::Pause)
    }

    /// Queues an integer-sample seek at the next render-block boundary.
    ///
    /// # Errors
    ///
    /// Returns a typed command/backpressure error without changing the desired transport state.
    pub fn seek(&mut self, position: SamplePosition) -> Result<(), ContractError> {
        self.submit(TransportAction::Seek { position })
    }

    /// Queues a checked loop-range transition at the next render-block boundary.
    ///
    /// # Errors
    ///
    /// Returns `InvalidCommand` for an empty/overflowing range, or the render control's typed
    /// backpressure error.
    pub fn set_loop(&mut self, range: Option<SampleRange>) -> Result<(), ContractError> {
        validate_loop(range.as_ref())?;
        self.submit(TransportAction::SetLoop { range })
    }

    /// Stops, quiesces, closes, reopens, and explicitly resumes after relevant device events.
    ///
    /// # Errors
    ///
    /// Returns the first typed lifecycle, command, or reopen failure. Render ownership is retained
    /// after a failed reopen so the caller can retry when a device becomes available.
    pub fn poll_and_recover(
        &mut self,
        timeout_milliseconds: u32,
    ) -> Result<RecoveryOutcome, ContractError> {
        let events = self.backend.poll_events();
        let affected = self.negotiated.as_ref().is_some_and(|stream| {
            let follows_default = self
                .request
                .local_device_id
                .as_ref()
                .is_none_or(|requested| requested != &stream.local_device_id);
            events
                .iter()
                .any(|event| event_affects(event, &stream.local_device_id, follows_default))
        });
        if !affected {
            return Ok(RecoveryOutcome::NoAction { events });
        }
        if self.backend.state() == BackendState::Started {
            self.backend.request_stop()?;
        }
        if self.backend.state() == BackendState::StopRequested {
            self.backend.wait_stopped(timeout_milliseconds)?;
        }
        let resume_position = self
            .backend
            .last_process_status()
            .and_then(|status| status.transport_position);
        if matches!(
            self.backend.state(),
            BackendState::Open | BackendState::Stopped
        ) {
            self.endpoint = Some(self.backend.close()?);
            self.negotiated = None;
        }
        if let Some(position) = resume_position {
            self.seek(position)?;
        }
        let stream = self.start()?.clone();
        self.recovery_count = self
            .recovery_count
            .checked_add(1)
            .ok_or_else(|| device_error("playback.recovery_count", false))?;
        Ok(RecoveryOutcome::Recovered {
            events,
            stream,
            resume_position,
        })
    }

    /// Performs the required two-phase shutdown and recovers render ownership.
    ///
    /// # Errors
    ///
    /// Returns the backend's typed stop, quiescence, or close failure.
    pub fn shutdown(&mut self, timeout_milliseconds: u32) -> Result<(), ContractError> {
        if self.backend.state() == BackendState::Started {
            self.backend.request_stop()?;
        }
        if self.backend.state() == BackendState::StopRequested {
            self.backend.wait_stopped(timeout_milliseconds)?;
        }
        if matches!(
            self.backend.state(),
            BackendState::Open | BackendState::Stopped
        ) {
            self.endpoint = Some(self.backend.close()?);
            self.negotiated = None;
        }
        Ok(())
    }

    fn submit(&mut self, action: TransportAction) -> Result<(), ContractError> {
        let sequence = self.next_transition_sequence;
        let command = TransportCommand {
            transition_sequence: sequence,
            action,
        };
        self.control.submit_transport(&command)?;
        match command.action {
            TransportAction::Play => self.transport.playing = true,
            TransportAction::Pause => self.transport.playing = false,
            TransportAction::Seek { position } => self.transport.position = position,
            TransportAction::SetLoop { range } => self.transport.loop_range = range,
        }
        self.transport.transition_sequence = sequence;
        self.next_transition_sequence = sequence.checked_add(1).ok_or_else(|| {
            ContractError::new(
                ErrorCode::NumericOverflow,
                "playback.transport.sequence",
                false,
            )
        })?;
        Ok(())
    }
}

fn event_affects(event: &DeviceEvent, selected: &CanonicalText, follows_default: bool) -> bool {
    match event {
        DeviceEvent::DefaultChanged => follows_default,
        DeviceEvent::StreamInvalidated { .. } => true,
        DeviceEvent::Removed { local_device_id }
        | DeviceEvent::FormatChanged { local_device_id } => local_device_id == selected,
    }
}

fn validate_loop(range: Option<&SampleRange>) -> Result<(), ContractError> {
    let Some(range) = range else {
        return Ok(());
    };
    let duration = i64::try_from(range.duration.0).map_err(|_| {
        ContractError::new(ErrorCode::InvalidCommand, "playback.loop.duration", false)
    })?;
    if duration == 0 || range.start.0.checked_add(duration).is_none() {
        return Err(ContractError::new(
            ErrorCode::InvalidCommand,
            "playback.loop.range",
            false,
        ));
    }
    Ok(())
}

fn device_error(path: &'static str, retryable: bool) -> ContractError {
    ContractError::new(ErrorCode::AudioDevice, path, retryable)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use amp_types::{AudioRenderEntrypoint, RenderStreamFormat, SampleDuration};

    use super::*;

    #[derive(Debug, Default)]
    struct RecordingControl(Mutex<Vec<TransportCommand>>);

    impl AudioRenderControl for RecordingControl {
        fn submit_transport(&self, command: &TransportCommand) -> Result<(), ContractError> {
            self.0
                .lock()
                .expect("recording control lock")
                .push(command.clone());
            Ok(())
        }
    }

    #[derive(Debug)]
    struct TestRender {
        position: SamplePosition,
    }

    impl AudioRenderEntrypoint for TestRender {
        fn process(&mut self, block: ProcessBlock<'_>) -> ProcessStatus {
            for output in block.outputs.iter_mut() {
                output[..block.frames as usize].fill(0.25);
            }
            self.position.0 += i64::from(block.frames);
            ProcessStatus {
                rendered_frames: block.frames,
                source_underruns: 0,
                silence: false,
                acknowledged_publication_sequence: 1,
                acknowledged_transport_sequence: 1,
                transport_position: Some(self.position),
            }
        }
    }

    fn endpoint() -> (AudioRenderEndpoint, Arc<RecordingControl>) {
        let control = Arc::new(RecordingControl::default());
        let erased: Arc<dyn AudioRenderControl> = control.clone();
        let endpoint = AudioRenderEndpoint::new(
            RenderStreamFormat {
                sample_rate: SampleRate::new(48_000).expect("sample rate"),
                channel_layout: ChannelLayout::Stereo,
                output_channels: 2,
                maximum_block_frames: 2048,
            },
            Box::new(TestRender {
                position: SamplePosition(0),
            }),
            erased,
        )
        .expect("endpoint");
        (endpoint, control)
    }

    fn request(device: Option<&str>, mode: DeviceMode) -> DeviceRequest {
        DeviceRequest {
            local_device_id: device.map(|value| CanonicalText::new(value).expect("device ID")),
            requested_sample_rate: SampleRate::new(48_000).expect("sample rate"),
            requested_channel_layout: ChannelLayout::Stereo,
            minimum_buffer_frames: 32,
            maximum_buffer_frames: 2048,
            mode,
        }
    }

    fn transport() -> TransportSnapshot {
        TransportSnapshot {
            transition_sequence: 1,
            playing: false,
            position: SamplePosition(0),
            loop_range: None,
        }
    }

    fn controller() -> (PlaybackController<NullAudioBackend>, Arc<RecordingControl>) {
        let backend = NullAudioBackend::new(vec![
            NullDeviceProfile::foundation_stereo().expect("profile"),
        ])
        .expect("backend");
        let (endpoint, control) = endpoint();
        let controller = PlaybackController::new(
            backend,
            endpoint,
            request(None, DeviceMode::SharedPreferred),
            transport(),
        )
        .expect("controller");
        (controller, control)
    }

    #[test]
    fn exact_lifecycle_requires_quiescence_before_close() {
        let (mut controller, _) = controller();
        let stream = controller.start().expect("start").clone();
        assert_eq!(stream.local_device_id.as_str(), "null-output");
        assert_eq!(controller.backend().state(), BackendState::Started);
        assert!(controller.backend_mut().close().is_err());

        let mut left = [0.0_f32; 64];
        let mut right = [0.0_f32; 64];
        let mut outputs: [&mut [f32]; 2] = [&mut left, &mut right];
        let status = controller
            .backend_mut()
            .pump_callback(&mut outputs, 64, false)
            .expect("callback");
        assert_eq!(status.transport_position, Some(SamplePosition(64)));
        assert!(
            left.iter()
                .all(|sample| (*sample - 0.25).abs() < f32::EPSILON)
        );

        controller.shutdown(100).expect("shutdown");
        assert_eq!(controller.backend().state(), BackendState::Closed);
    }

    #[test]
    fn missing_device_and_exclusive_mode_return_closed_fallback_facts() {
        let backend = NullAudioBackend::new(vec![
            NullDeviceProfile::foundation_stereo().expect("profile"),
        ])
        .expect("backend");
        let (endpoint, _) = endpoint();
        let mut controller = PlaybackController::new(
            backend,
            endpoint,
            request(Some("removed-usb"), DeviceMode::ExclusivePreferred),
            transport(),
        )
        .expect("controller");
        let stream = controller.start().expect("fallback start");
        assert_eq!(stream.local_device_id.as_str(), "null-output");
        assert_eq!(stream.effective_mode, DeviceMode::SharedPreferred);
        assert_eq!(
            stream.fallback_code,
            Some(DeviceFallbackCode::DefaultDeviceSelected)
        );
        assert!(stream.fallback_diagnostic.is_some());
    }

    #[test]
    fn device_invalidation_recovers_and_queues_explicit_resume_seek() {
        let (mut controller, control) = controller();
        controller.start().expect("start");
        let mut left = [0.0_f32; 32];
        let mut right = [0.0_f32; 32];
        let mut outputs: [&mut [f32]; 2] = [&mut left, &mut right];
        controller
            .backend_mut()
            .pump_callback(&mut outputs, 32, false)
            .expect("callback");
        controller
            .backend_mut()
            .inject_event(DeviceEvent::StreamInvalidated {
                reason_code: CanonicalText::new("simulated-device-loss").expect("reason"),
            });

        let outcome = controller.poll_and_recover(100).expect("recovery");
        assert!(matches!(
            outcome,
            RecoveryOutcome::Recovered {
                resume_position: Some(SamplePosition(32)),
                ..
            }
        ));
        assert_eq!(controller.backend().state(), BackendState::Started);
        assert_eq!(controller.recovery_count(), 1);
        let commands = control.0.lock().expect("recording control lock");
        assert!(matches!(
            commands.last().map(|command| &command.action),
            Some(TransportAction::Seek {
                position: SamplePosition(32)
            })
        ));
    }

    #[test]
    fn unrelated_device_event_does_not_restart_selected_stream() {
        let (mut controller, _) = controller();
        controller.start().expect("start");
        controller
            .backend_mut()
            .inject_event(DeviceEvent::FormatChanged {
                local_device_id: CanonicalText::new("other-output").expect("other device"),
            });
        let outcome = controller.poll_and_recover(100).expect("event poll");
        assert!(matches!(outcome, RecoveryOutcome::NoAction { .. }));
        assert_eq!(controller.recovery_count(), 0);
        assert_eq!(controller.backend().state(), BackendState::Started);
    }

    #[test]
    fn failed_reopen_keeps_endpoint_for_later_device_return() {
        let (mut controller, _) = controller();
        controller.start().expect("start");
        let selected = controller
            .negotiated_stream()
            .expect("stream")
            .local_device_id
            .clone();
        controller
            .backend_mut()
            .remove_device(&selected)
            .expect("remove");
        let failure = controller
            .poll_and_recover(100)
            .expect_err("no output devices should fail reopen");
        assert!(failure.retryable);
        assert_eq!(controller.backend().state(), BackendState::Closed);

        controller
            .backend_mut()
            .add_profile(NullDeviceProfile::foundation_stereo().expect("returned profile"))
            .expect("device return");
        controller.start().expect("retry start");
        assert_eq!(controller.backend().state(), BackendState::Started);
    }

    #[test]
    fn transport_commands_are_monotonic_and_loop_ranges_are_checked() {
        let (mut controller, control) = controller();
        controller.play().expect("play");
        controller.pause().expect("pause");
        controller.seek(SamplePosition(77)).expect("seek");
        controller
            .set_loop(Some(SampleRange {
                start: SamplePosition(64),
                duration: SampleDuration(32),
            }))
            .expect("loop");
        let commands = control.0.lock().expect("recording control lock");
        assert_eq!(
            commands
                .iter()
                .map(|command| command.transition_sequence)
                .collect::<Vec<_>>(),
            vec![2, 3, 4, 5]
        );
        drop(commands);
        assert!(
            controller
                .set_loop(Some(SampleRange {
                    start: SamplePosition(i64::MAX),
                    duration: SampleDuration(2),
                }))
                .is_err()
        );
    }
}
