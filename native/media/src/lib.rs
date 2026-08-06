//! Checked WAV probe/decode and deterministic WAV writing for Foundation-owned fixtures.

use std::io::{Read, SeekFrom, Write};

use amp_types::{
    AssetRead, AudioFileWriter, AudioFrameSource, AudioProperties, BitDepth, ChannelLayout,
    ClippingPolicy, ContractError, DecodedAudioBlock, DecoderSession, DitherMode, ErrorCode,
    ExportFormat, ExportSpec, FrameCount, MediaDecoder, MediaKind, MediaProbeResult, SampleRate,
    Sha256Digest,
};
use sha2::{Digest, Sha256};

const RIFF_HEADER_BYTES: usize = 12;
const CHUNK_HEADER_BYTES: usize = 8;
const FORMAT_CHUNK_BYTES: u32 = 16;
const PCM_FORMAT: u16 = 1;
const IEEE_FLOAT_FORMAT: u16 = 3;
const MAX_CHANNELS: u16 = 64;
/// Hard bound for the dependency-free in-memory WAV fixture adapter.
pub const WAV_R0_MAX_SOURCE_BYTES: u64 = 64 * 1_024 * 1_024;
pub const WAV_DECODER_IMPLEMENTATION: &str = "amp-media-wav";
pub const WAV_DECODER_IMPLEMENTATION_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const WAV_DECODE_POLICY_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SampleEncoding {
    Pcm16,
    Pcm24,
    Float32,
}

impl SampleEncoding {
    const fn bytes_per_sample(self) -> u16 {
        match self {
            Self::Pcm16 => 2,
            Self::Pcm24 => 3,
            Self::Float32 => 4,
        }
    }
}

#[derive(Clone, Debug)]
struct WavInfo {
    properties: AudioProperties,
    encoding: SampleEncoding,
    data_offset: usize,
}

/// Narrow RIFF/WAVE decoder for the independently testable R0 fixture profile.
#[derive(Clone, Copy, Debug, Default)]
pub struct WavDecoder;

impl MediaDecoder for WavDecoder {
    fn probe(
        &self,
        hash: Sha256Digest,
        source: &mut dyn AssetRead,
    ) -> Result<MediaProbeResult, ContractError> {
        let bytes = read_verified(hash, source)?;
        let info = parse_wav(&bytes)?;
        Ok(MediaProbeResult {
            media_kind: MediaKind::Wav,
            audio_properties: info.properties,
            source_metadata_hash: None,
        })
    }

    fn open(
        &self,
        hash: Sha256Digest,
        mut source: Box<dyn AssetRead>,
    ) -> Result<Box<dyn DecoderSession>, ContractError> {
        let bytes = read_verified(hash, &mut source)?;
        let info = parse_wav(&bytes)?;
        Ok(Box::new(WavDecoderSession {
            bytes,
            info,
            position: 0,
        }))
    }
}

#[derive(Debug)]
struct WavDecoderSession {
    bytes: Vec<u8>,
    info: WavInfo,
    position: u64,
}

impl DecoderSession for WavDecoderSession {
    fn properties(&self) -> &AudioProperties {
        &self.info.properties
    }

    fn seek(&mut self, frame: u64) -> Result<(), ContractError> {
        if frame > self.info.properties.frame_count.0 {
            return Err(decode_error("wav.seek.frame"));
        }
        self.position = frame;
        Ok(())
    }

    fn decode(&mut self, max_frames: u32) -> Result<DecodedAudioBlock, ContractError> {
        if max_frames == 0 {
            return Err(decode_error("wav.decode.max_frames"));
        }
        let first_frame = self.position;
        let remaining = self
            .info
            .properties
            .frame_count
            .0
            .checked_sub(first_frame)
            .ok_or_else(|| decode_error("wav.decode.position"))?;
        let frame_count = remaining.min(u64::from(max_frames));
        let frames = u32::try_from(frame_count).map_err(|_| overflow("wav.decode.frames"))?;
        let channels = self.info.properties.channels;
        let mut planar = vec![Vec::with_capacity(frames as usize); usize::from(channels)];
        for frame in 0..frame_count {
            let absolute_frame = first_frame
                .checked_add(frame)
                .ok_or_else(|| overflow("wav.decode.frame"))?;
            for channel in 0..channels {
                planar[usize::from(channel)].push(self.sample(absolute_frame, channel)?);
            }
        }
        self.position = self
            .position
            .checked_add(frame_count)
            .ok_or_else(|| overflow("wav.decode.position"))?;
        Ok(DecodedAudioBlock {
            first_frame,
            frames,
            channels,
            planar_float32: planar,
            end_of_stream: self.position == self.info.properties.frame_count.0,
        })
    }
}

impl WavDecoderSession {
    // PCM24 has exactly 24 significant integer bits, which fit the f32 significand by design.
    #[allow(clippy::cast_precision_loss)]
    fn sample(&self, frame: u64, channel: u16) -> Result<f32, ContractError> {
        let frame = usize::try_from(frame).map_err(|_| overflow("wav.sample.frame"))?;
        let sample_index = frame
            .checked_mul(usize::from(self.info.properties.channels))
            .and_then(|value| value.checked_add(usize::from(channel)))
            .ok_or_else(|| overflow("wav.sample.index"))?;
        let offset = sample_index
            .checked_mul(usize::from(self.info.encoding.bytes_per_sample()))
            .and_then(|value| value.checked_add(self.info.data_offset))
            .ok_or_else(|| overflow("wav.sample.offset"))?;
        let value = match self.info.encoding {
            SampleEncoding::Pcm16 => {
                f32::from(i16::from_le_bytes(take_array::<2>(&self.bytes, offset)?)) / 32_768.0
            }
            SampleEncoding::Pcm24 => {
                let raw = take_array::<3>(&self.bytes, offset)?;
                let mut value =
                    i32::from(raw[0]) | (i32::from(raw[1]) << 8) | (i32::from(raw[2]) << 16);
                if value & 0x0080_0000 != 0 {
                    value |= !0x00ff_ffff;
                }
                value as f32 / 8_388_608.0
            }
            SampleEncoding::Float32 => f32::from_le_bytes(take_array::<4>(&self.bytes, offset)?),
        };
        if !value.is_finite() {
            return Err(decode_error("wav.sample.non_finite"));
        }
        Ok(value)
    }
}

/// Fixed-layout RIFF writer for deterministic Foundation float32 and PCM24 exports.
#[derive(Clone, Copy, Debug, Default)]
pub struct WavFileWriter;

impl AudioFileWriter for WavFileWriter {
    fn write(
        &self,
        spec: &ExportSpec,
        source: &mut dyn AudioFrameSource,
        output: &mut dyn Write,
    ) -> Result<Sha256Digest, ContractError> {
        let profile = WriterProfile::from_spec(spec)?;
        let mut writer = HashingWriter::new(output);
        writer.write_bytes(&profile.header)?;
        let mut random = SplitMix64::new(spec.deterministic_seed);
        let mut written_frames = 0_u64;
        loop {
            let block = source.next_block(spec.render_block_frames)?;
            validate_block(spec, &profile, &block, written_frames)?;
            write_block(&mut writer, &mut random, spec, &block)?;
            written_frames = written_frames
                .checked_add(u64::from(block.frames))
                .ok_or_else(|| overflow("wav.write.frames"))?;
            if block.end_of_stream {
                break;
            }
        }
        if written_frames != spec.duration.0 {
            return Err(decode_error("wav.write.duration"));
        }
        writer.finish()
    }
}

/// EBU Tech 3285 v2 metadata supported by the R0 BWF stem profile.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BwfMetadata {
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    pub origination_date: String,
    pub origination_time: String,
    pub time_reference: u64,
    pub coding_history: String,
}

impl BwfMetadata {
    /// Validates the fixed-width ASCII fields and bounded CR/LF coding history.
    ///
    /// # Errors
    ///
    /// Returns `InvalidSchema` when a field is non-ASCII, too long, malformed, or contains NUL.
    pub fn validate(&self) -> Result<(), ContractError> {
        for (value, maximum) in [
            (&self.description, 256_usize),
            (&self.originator, 32),
            (&self.originator_reference, 32),
        ] {
            if value.len() > maximum
                || !value.is_ascii()
                || value
                    .bytes()
                    .any(|byte| byte == 0 || !(0x20..=0x7e).contains(&byte))
            {
                return Err(invalid_schema("bwf.metadata.ascii"));
            }
        }
        let valid_date = self.origination_date.len() == 10
            && self
                .origination_date
                .bytes()
                .enumerate()
                .all(|(index, byte)| {
                    if matches!(index, 4 | 7) {
                        byte == b'-'
                    } else {
                        byte.is_ascii_digit()
                    }
                });
        let valid_time = self.origination_time.len() == 8
            && self
                .origination_time
                .bytes()
                .enumerate()
                .all(|(index, byte)| {
                    if matches!(index, 2 | 5) {
                        byte == b':'
                    } else {
                        byte.is_ascii_digit()
                    }
                });
        if !valid_date
            || !valid_time
            || self.coding_history.is_empty()
            || self.coding_history.len() > 4_096
            || !self.coding_history.is_ascii()
            || !self.coding_history.ends_with("\r\n")
            || self.coding_history.bytes().any(|byte| {
                byte == 0 || (!(0x20..=0x7e).contains(&byte) && !matches!(byte, b'\r' | b'\n'))
            })
        {
            return Err(invalid_schema("bwf.metadata"));
        }
        Ok(())
    }
}

/// Container selected from the exact computed output size.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BwfContainer {
    Riff,
    Rf64,
}

/// Parsed facts from an independently checked BWF v2 artifact.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BwfValidation {
    pub content_hash: Sha256Digest,
    pub container: BwfContainer,
    pub properties: AudioProperties,
    pub time_reference: u64,
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    pub origination_date: String,
    pub origination_time: String,
    pub coding_history: String,
}

/// Streaming PCM24 BWF v2 writer with automatic RIFF/RF64 selection.
#[derive(Clone, Debug)]
pub struct BwfFileWriter {
    metadata: BwfMetadata,
}

impl BwfFileWriter {
    /// Creates a writer after validating all metadata fields.
    ///
    /// # Errors
    ///
    /// Returns `InvalidSchema` for metadata outside the declared R0 profile.
    pub fn new(metadata: BwfMetadata) -> Result<Self, ContractError> {
        metadata.validate()?;
        Ok(Self { metadata })
    }
}

impl AudioFileWriter for BwfFileWriter {
    fn write(
        &self,
        spec: &ExportSpec,
        source: &mut dyn AudioFrameSource,
        output: &mut dyn Write,
    ) -> Result<Sha256Digest, ContractError> {
        if spec.format != ExportFormat::WavStems
            || spec.bit_depth != BitDepth::Pcm24
            || spec.duration.0 == 0
            || spec.range_start.0 < 0
            || spec.render_block_frames == 0
            || spec.clipping_policy != ClippingPolicy::Fail
        {
            return Err(unsupported("bwf.write.profile"));
        }
        let channels = spec.channel_layout.channel_count()?;
        let header = bwf_header(spec, channels, &self.metadata)?;
        let profile = WriterProfile { channels, header };
        let mut writer = HashingWriter::new(output);
        writer.write_bytes(&profile.header)?;
        let mut random = SplitMix64::new(spec.deterministic_seed);
        let mut written_frames = 0_u64;
        loop {
            let block = source.next_block(spec.render_block_frames)?;
            validate_block(spec, &profile, &block, written_frames)?;
            write_block(&mut writer, &mut random, spec, &block)?;
            written_frames = written_frames
                .checked_add(u64::from(block.frames))
                .ok_or_else(|| overflow("bwf.write.frames"))?;
            if block.end_of_stream {
                break;
            }
        }
        if written_frames != spec.duration.0 {
            return Err(decode_error("bwf.write.duration"));
        }
        let data_bytes = spec
            .duration
            .0
            .checked_mul(u64::from(channels))
            .and_then(|value| value.checked_mul(3))
            .ok_or_else(|| overflow("bwf.write.data_bytes"))?;
        if data_bytes & 1 != 0 {
            writer.write_bytes(&[0])?;
        }
        writer.finish()
    }
}

/// Independently validates a complete, in-memory RIFF/BWF v2 artifact.
///
/// RF64 selection is covered by header arithmetic tests because the in-memory R0 validator is
/// intentionally bounded below 4 GiB.
///
/// # Errors
///
/// Returns a typed error for malformed RIFF, missing/duplicate/out-of-order chunks, non-PCM24
/// format, invalid BEXT v2 metadata, or inconsistent content identity.
pub fn validate_bwf_bytes(bytes: &[u8]) -> Result<BwfValidation, ContractError> {
    let info = parse_wav(bytes)?;
    if info.encoding != SampleEncoding::Pcm24 {
        return Err(unsupported("bwf.format.encoding"));
    }
    let (bext_start, bext_length) = find_unique_chunk(bytes, *b"bext")?;
    let (format_start, _) = find_unique_chunk(bytes, *b"fmt ")?;
    let (data_start, _) = find_unique_chunk(bytes, *b"data")?;
    if bext_start != 20
        || bext_start >= format_start
        || format_start >= data_start
        || bext_length < 602
    {
        return Err(decode_error("bwf.chunk.order"));
    }
    let bext_end = bext_start
        .checked_add(bext_length)
        .ok_or_else(|| overflow("bwf.bext"))?;
    let bext = bytes
        .get(bext_start..bext_end)
        .ok_or_else(|| decode_error("bwf.bext"))?;
    if le_u16(bext, 346)? != 2
        || bext[348..412].iter().any(|byte| *byte != 0)
        || bext[422..602].iter().any(|byte| *byte != 0)
    {
        return Err(decode_error("bwf.bext.version"));
    }
    for offset in [412_usize, 414, 416, 418, 420] {
        if le_u16(bext, offset)? != 0x7fff {
            return Err(decode_error("bwf.bext.loudness"));
        }
    }
    let coding_history = std::str::from_utf8(&bext[602..])
        .map_err(|_| decode_error("bwf.bext.coding_history"))?
        .to_owned();
    let validation = BwfValidation {
        content_hash: Sha256Digest::of_bytes(bytes),
        container: BwfContainer::Riff,
        properties: info.properties,
        time_reference: u64::from(le_u32(bext, 338)?) | (u64::from(le_u32(bext, 342)?) << 32),
        description: fixed_ascii(bext, 0, 256)?,
        originator: fixed_ascii(bext, 256, 32)?,
        originator_reference: fixed_ascii(bext, 288, 32)?,
        origination_date: fixed_ascii(bext, 320, 10)?,
        origination_time: fixed_ascii(bext, 330, 8)?,
        coding_history,
    };
    BwfMetadata {
        description: validation.description.clone(),
        originator: validation.originator.clone(),
        originator_reference: validation.originator_reference.clone(),
        origination_date: validation.origination_date.clone(),
        origination_time: validation.origination_time.clone(),
        time_reference: validation.time_reference,
        coding_history: validation.coding_history.clone(),
    }
    .validate()?;
    Ok(validation)
}

/// Fully decoded WAV used by independent export verification.
#[derive(Clone, Debug, PartialEq)]
pub struct DecodedWav {
    pub properties: AudioProperties,
    pub planar_float32: Vec<Vec<f32>>,
}

/// Measured facts from independently decoding a staged WAV.
#[derive(Clone, Debug, PartialEq)]
pub struct WavVerification {
    pub content_hash: Sha256Digest,
    pub frame_count: u64,
    pub channels: u16,
    pub sample_rate: u32,
    pub peak: f32,
    pub clipped_samples: u64,
    pub silent: bool,
}

/// Independently decodes a complete WAV and checks contiguous blocks and final shape.
///
/// # Errors
///
/// Returns a typed error for a hash mismatch, malformed WAV, discontinuity, shape mismatch, or
/// decoded frame-count mismatch.
pub fn decode_wav_bytes(hash: Sha256Digest, bytes: &[u8]) -> Result<DecodedWav, ContractError> {
    let decoder = WavDecoder;
    let mut session = decoder.open(hash, Box::new(std::io::Cursor::new(bytes.to_vec())))?;
    let properties = session.properties().clone();
    let mut planar = vec![Vec::new(); usize::from(properties.channels)];
    let mut expected_first = 0_u64;
    loop {
        let block = session.decode(2048)?;
        let shape_matches = block.channels == properties.channels
            && block.planar_float32.len() == planar.len()
            && block
                .planar_float32
                .iter()
                .all(|channel| channel.len() == block.frames as usize);
        if block.first_frame != expected_first
            || !shape_matches
            || (block.frames == 0 && !block.end_of_stream)
        {
            return Err(decode_error("wav.verify.block"));
        }
        for (destination, source) in planar.iter_mut().zip(block.planar_float32) {
            destination.extend(source);
        }
        expected_first = expected_first
            .checked_add(u64::from(block.frames))
            .ok_or_else(|| overflow("wav.verify.frames"))?;
        if block.end_of_stream {
            break;
        }
    }
    let expected_length =
        usize::try_from(expected_first).map_err(|_| overflow("wav.verify.frame_count"))?;
    if expected_first != properties.frame_count.0
        || planar
            .iter()
            .any(|channel| channel.len() != expected_length)
    {
        return Err(decode_error("wav.verify.frame_count"));
    }
    Ok(DecodedWav {
        properties,
        planar_float32: planar,
    })
}

/// Verifies a staged WAV against its frozen export specification and measures peak/clipping.
///
/// # Errors
///
/// Returns a typed error when the decoded layout, sample rate, duration, or clipping policy does
/// not match the specification.
pub fn verify_wav_export(
    spec: &ExportSpec,
    hash: Sha256Digest,
    bytes: &[u8],
) -> Result<WavVerification, ContractError> {
    if Sha256Digest::of_bytes(bytes) != hash {
        return Err(ContractError::new(
            ErrorCode::IntegrityFailure,
            "wav.verify.hash",
            false,
        ));
    }
    let decoded = decode_wav_bytes(hash, bytes)?;
    let expected_channels = spec.channel_layout.channel_count()?;
    if decoded.properties.sample_rate != spec.sample_rate
        || decoded.properties.channels != expected_channels
        || decoded.properties.frame_count.0 != spec.duration.0
    {
        return Err(decode_error("wav.verify.profile"));
    }
    let mut peak = 0.0_f32;
    let mut clipped_samples = 0_u64;
    let mut silent = true;
    for sample in decoded.planar_float32.iter().flatten().copied() {
        if !sample.is_finite() {
            return Err(decode_error("wav.verify.non_finite"));
        }
        let magnitude = sample.abs();
        peak = peak.max(magnitude);
        silent &= sample == 0.0;
        if magnitude > 1.0 {
            clipped_samples = clipped_samples
                .checked_add(1)
                .ok_or_else(|| overflow("wav.verify.clipped_samples"))?;
        }
    }
    if spec.clipping_policy == ClippingPolicy::Fail && clipped_samples != 0 {
        return Err(decode_error("wav.verify.clipping"));
    }
    Ok(WavVerification {
        content_hash: hash,
        frame_count: decoded.properties.frame_count.0,
        channels: decoded.properties.channels,
        sample_rate: decoded.properties.sample_rate.get(),
        peak,
        clipped_samples,
        silent,
    })
}

/// Verifies that a decoded master equals the ordered sum of decoded stems within tolerance.
///
/// # Errors
///
/// Returns a typed error for invalid tolerance, profile/shape disagreement, or a sample mismatch.
pub fn verify_master_sum(
    master: &DecodedWav,
    stems: &[DecodedWav],
    tolerance: f32,
) -> Result<(), ContractError> {
    if stems.is_empty() || !tolerance.is_finite() || tolerance < 0.0 {
        return Err(decode_error("wav.verify.master_sum.arguments"));
    }
    if stems
        .iter()
        .any(|stem| stem.properties != master.properties)
    {
        return Err(decode_error("wav.verify.master_sum.profile"));
    }
    for channel in 0..master.planar_float32.len() {
        for frame in 0..master.planar_float32[channel].len() {
            let expected = stems
                .iter()
                .map(|stem| stem.planar_float32[channel][frame])
                .sum::<f32>();
            if (master.planar_float32[channel][frame] - expected).abs() > tolerance {
                return Err(ContractError::new(
                    ErrorCode::IntegrityFailure,
                    "wav.verify.master_sum.sample",
                    false,
                ));
            }
        }
    }
    Ok(())
}

#[derive(Debug)]
struct WriterProfile {
    channels: u16,
    header: Vec<u8>,
}

impl WriterProfile {
    fn from_spec(spec: &ExportSpec) -> Result<Self, ContractError> {
        if !matches!(
            spec.format,
            ExportFormat::WavMaster | ExportFormat::WavStems
        ) || spec.duration.0 == 0
            || spec.range_start.0 < 0
            || spec.render_block_frames == 0
            || spec.clipping_policy != ClippingPolicy::Fail
        {
            return Err(unsupported("wav.write.spec"));
        }
        let channels = spec.channel_layout.channel_count()?;
        let encoding = match spec.bit_depth {
            BitDepth::Float32 if spec.dither == DitherMode::None => SampleEncoding::Float32,
            BitDepth::Pcm24 => SampleEncoding::Pcm24,
            BitDepth::Float32 => return Err(unsupported("wav.write.float_dither")),
        };
        let header = wav_header(channels, spec.sample_rate, encoding, spec.duration.0)?;
        Ok(Self { channels, header })
    }
}

fn validate_block(
    spec: &ExportSpec,
    profile: &WriterProfile,
    block: &DecodedAudioBlock,
    written_frames: u64,
) -> Result<(), ContractError> {
    let range_start =
        u64::try_from(spec.range_start.0).map_err(|_| decode_error("wav.write.range_start"))?;
    let expected_first = range_start
        .checked_add(written_frames)
        .ok_or_else(|| overflow("wav.write.first_frame"))?;
    let next_total = written_frames
        .checked_add(u64::from(block.frames))
        .ok_or_else(|| overflow("wav.write.block.frames"))?;
    let shape_matches = block.channels == profile.channels
        && block.planar_float32.len() == usize::from(profile.channels)
        && block
            .planar_float32
            .iter()
            .all(|channel| channel.len() == block.frames as usize);
    if block.first_frame != expected_first
        || !shape_matches
        || block.frames > spec.render_block_frames
        || (block.frames == 0 && !block.end_of_stream)
        || next_total > spec.duration.0
        || (block.end_of_stream && next_total != spec.duration.0)
    {
        return Err(decode_error("wav.write.block"));
    }
    Ok(())
}

fn write_block(
    writer: &mut HashingWriter<'_>,
    random: &mut SplitMix64,
    spec: &ExportSpec,
    block: &DecodedAudioBlock,
) -> Result<(), ContractError> {
    for frame in 0..block.frames as usize {
        for channel in &block.planar_float32 {
            let sample = channel[frame];
            if !sample.is_finite() || !(-1.0..=1.0).contains(&sample) {
                return Err(decode_error("wav.write.sample"));
            }
            match spec.bit_depth {
                BitDepth::Float32 => writer.write_bytes(&sample.to_le_bytes())?,
                BitDepth::Pcm24 => {
                    let quantized = quantize_pcm24(sample, spec.dither, random);
                    let bytes = quantized.to_le_bytes();
                    writer.write_bytes(&bytes[..3])?;
                }
            }
        }
    }
    Ok(())
}

// The value is rounded and clamped to the exact 24-bit range before this narrowing conversion.
#[allow(clippy::cast_possible_truncation)]
fn quantize_pcm24(sample: f32, dither: DitherMode, random: &mut SplitMix64) -> i32 {
    let scale = if sample.is_sign_negative() {
        8_388_608.0_f64
    } else {
        8_388_607.0_f64
    };
    let noise = match dither {
        DitherMode::None => 0.0,
        DitherMode::TpdfV1 => random.unit_interval() - random.unit_interval(),
    };
    (f64::from(sample) * scale + noise)
        .round()
        .clamp(-8_388_608.0, 8_388_607.0) as i32
}

fn wav_header(
    channels: u16,
    sample_rate: SampleRate,
    encoding: SampleEncoding,
    frame_count: u64,
) -> Result<Vec<u8>, ContractError> {
    let bytes_per_sample = u64::from(encoding.bytes_per_sample());
    let block_align = u64::from(channels)
        .checked_mul(bytes_per_sample)
        .ok_or_else(|| overflow("wav.header.block_align"))?;
    let data_bytes = frame_count
        .checked_mul(block_align)
        .ok_or_else(|| overflow("wav.header.data_bytes"))?;
    let riff_size = 36_u64
        .checked_add(data_bytes)
        .ok_or_else(|| overflow("wav.header.riff_size"))?;
    let data_bytes = u32::try_from(data_bytes).map_err(|_| unsupported("wav.header.rf64"))?;
    let riff_size = u32::try_from(riff_size).map_err(|_| unsupported("wav.header.rf64"))?;
    let block_align = u16::try_from(block_align).map_err(|_| overflow("wav.header.block_align"))?;
    let byte_rate = sample_rate
        .get()
        .checked_mul(u32::from(block_align))
        .ok_or_else(|| overflow("wav.header.byte_rate"))?;
    let format = match encoding {
        SampleEncoding::Pcm16 | SampleEncoding::Pcm24 => PCM_FORMAT,
        SampleEncoding::Float32 => IEEE_FLOAT_FORMAT,
    };
    let bits = encoding.bytes_per_sample() * 8;
    let mut bytes = Vec::with_capacity(44);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&riff_size.to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&FORMAT_CHUNK_BYTES.to_le_bytes());
    bytes.extend_from_slice(&format.to_le_bytes());
    bytes.extend_from_slice(&channels.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.get().to_le_bytes());
    bytes.extend_from_slice(&byte_rate.to_le_bytes());
    bytes.extend_from_slice(&block_align.to_le_bytes());
    bytes.extend_from_slice(&bits.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_bytes.to_le_bytes());
    Ok(bytes)
}

fn bwf_header(
    spec: &ExportSpec,
    channels: u16,
    metadata: &BwfMetadata,
) -> Result<Vec<u8>, ContractError> {
    metadata.validate()?;
    let bytes_per_sample = u64::from(SampleEncoding::Pcm24.bytes_per_sample());
    let block_align = u64::from(channels)
        .checked_mul(bytes_per_sample)
        .ok_or_else(|| overflow("bwf.header.block_align"))?;
    let data_bytes = spec
        .duration
        .0
        .checked_mul(block_align)
        .ok_or_else(|| overflow("bwf.header.data_bytes"))?;
    let block_align = u16::try_from(block_align).map_err(|_| overflow("bwf.header.block_align"))?;
    let byte_rate = spec
        .sample_rate
        .get()
        .checked_mul(u32::from(block_align))
        .ok_or_else(|| overflow("bwf.header.byte_rate"))?;
    let bext = bext_payload(metadata)?;
    let bext_length = u32::try_from(bext.len()).map_err(|_| overflow("bwf.bext.length"))?;
    let bext_padding = u64::from(bext_length & 1);
    let data_padding = data_bytes & 1;
    let common_chunks = 8_u64
        .checked_add(u64::from(bext_length))
        .and_then(|value| value.checked_add(bext_padding))
        .and_then(|value| value.checked_add(8 + u64::from(FORMAT_CHUNK_BYTES)))
        .and_then(|value| value.checked_add(8))
        .ok_or_else(|| overflow("bwf.header.size"))?;
    let riff_size_without_ds64 = 4_u64
        .checked_add(common_chunks)
        .and_then(|value| value.checked_add(data_bytes))
        .and_then(|value| value.checked_add(data_padding))
        .ok_or_else(|| overflow("bwf.header.riff_size"))?;
    let container =
        if u32::try_from(riff_size_without_ds64).is_ok() && u32::try_from(data_bytes).is_ok() {
            BwfContainer::Riff
        } else {
            BwfContainer::Rf64
        };
    let ds64_bytes = if container == BwfContainer::Rf64 {
        36_u64
    } else {
        0
    };
    let final_riff_size = riff_size_without_ds64
        .checked_add(ds64_bytes)
        .ok_or_else(|| overflow("bwf.header.rf64_size"))?;
    let header_size = 12_u64
        .checked_add(ds64_bytes)
        .and_then(|value| value.checked_add(common_chunks))
        .ok_or_else(|| overflow("bwf.header.capacity"))?;
    let mut bytes = Vec::with_capacity(
        usize::try_from(header_size).map_err(|_| overflow("bwf.header.capacity"))?,
    );
    match container {
        BwfContainer::Riff => {
            bytes.extend_from_slice(b"RIFF");
            bytes.extend_from_slice(
                &u32::try_from(final_riff_size)
                    .map_err(|_| overflow("bwf.header.riff_size"))?
                    .to_le_bytes(),
            );
            bytes.extend_from_slice(b"WAVE");
        }
        BwfContainer::Rf64 => {
            bytes.extend_from_slice(b"RF64");
            bytes.extend_from_slice(&u32::MAX.to_le_bytes());
            bytes.extend_from_slice(b"WAVEds64");
            bytes.extend_from_slice(&28_u32.to_le_bytes());
            bytes.extend_from_slice(&final_riff_size.to_le_bytes());
            bytes.extend_from_slice(&data_bytes.to_le_bytes());
            bytes.extend_from_slice(&spec.duration.0.to_le_bytes());
            bytes.extend_from_slice(&0_u32.to_le_bytes());
        }
    }
    bytes.extend_from_slice(b"bext");
    bytes.extend_from_slice(&bext_length.to_le_bytes());
    bytes.extend_from_slice(&bext);
    if bext_length & 1 != 0 {
        bytes.push(0);
    }
    bytes.extend_from_slice(b"fmt ");
    bytes.extend_from_slice(&FORMAT_CHUNK_BYTES.to_le_bytes());
    bytes.extend_from_slice(&PCM_FORMAT.to_le_bytes());
    bytes.extend_from_slice(&channels.to_le_bytes());
    bytes.extend_from_slice(&spec.sample_rate.get().to_le_bytes());
    bytes.extend_from_slice(&byte_rate.to_le_bytes());
    bytes.extend_from_slice(&block_align.to_le_bytes());
    bytes.extend_from_slice(&24_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    let data_size = if container == BwfContainer::Riff {
        u32::try_from(data_bytes).map_err(|_| overflow("bwf.header.data_size"))?
    } else {
        u32::MAX
    };
    bytes.extend_from_slice(&data_size.to_le_bytes());
    Ok(bytes)
}

fn bext_payload(metadata: &BwfMetadata) -> Result<Vec<u8>, ContractError> {
    metadata.validate()?;
    let mut bytes = vec![0_u8; 602];
    write_fixed_ascii(&mut bytes, 0, 256, &metadata.description)?;
    write_fixed_ascii(&mut bytes, 256, 32, &metadata.originator)?;
    write_fixed_ascii(&mut bytes, 288, 32, &metadata.originator_reference)?;
    write_fixed_ascii(&mut bytes, 320, 10, &metadata.origination_date)?;
    write_fixed_ascii(&mut bytes, 330, 8, &metadata.origination_time)?;
    bytes[338..346].copy_from_slice(&metadata.time_reference.to_le_bytes());
    bytes[346..348].copy_from_slice(&2_u16.to_le_bytes());
    for offset in [412_usize, 414, 416, 418, 420] {
        bytes[offset..offset + 2].copy_from_slice(&0x7fff_u16.to_le_bytes());
    }
    bytes.extend_from_slice(metadata.coding_history.as_bytes());
    Ok(bytes)
}

fn write_fixed_ascii(
    bytes: &mut [u8],
    offset: usize,
    width: usize,
    value: &str,
) -> Result<(), ContractError> {
    let end = offset
        .checked_add(width)
        .ok_or_else(|| overflow("bwf.fixed_ascii"))?;
    let field = bytes
        .get_mut(offset..end)
        .ok_or_else(|| invalid_schema("bwf.fixed_ascii"))?;
    let destination = field
        .get_mut(..value.len())
        .ok_or_else(|| invalid_schema("bwf.fixed_ascii"))?;
    destination.copy_from_slice(value.as_bytes());
    Ok(())
}

fn find_unique_chunk(bytes: &[u8], wanted: [u8; 4]) -> Result<(usize, usize), ContractError> {
    if bytes.len() < RIFF_HEADER_BYTES || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(decode_error("bwf.header"));
    }
    let mut offset = RIFF_HEADER_BYTES;
    let mut found = None;
    while offset < bytes.len() {
        let header_end = offset
            .checked_add(CHUNK_HEADER_BYTES)
            .ok_or_else(|| overflow("bwf.chunk.header"))?;
        if header_end > bytes.len() {
            return Err(decode_error("bwf.chunk.header"));
        }
        let length = usize::try_from(le_u32(bytes, offset + 4)?)
            .map_err(|_| overflow("bwf.chunk.length"))?;
        let end = header_end
            .checked_add(length)
            .ok_or_else(|| overflow("bwf.chunk.end"))?;
        if end > bytes.len() {
            return Err(decode_error("bwf.chunk.bounds"));
        }
        if bytes.get(offset..offset + 4) == Some(wanted.as_slice())
            && found.replace((header_end, length)).is_some()
        {
            return Err(decode_error("bwf.chunk.duplicate"));
        }
        offset = end
            .checked_add(length & 1)
            .ok_or_else(|| overflow("bwf.chunk.padding"))?;
    }
    found.ok_or_else(|| decode_error("bwf.chunk.missing"))
}

fn fixed_ascii(bytes: &[u8], offset: usize, width: usize) -> Result<String, ContractError> {
    let end = offset
        .checked_add(width)
        .ok_or_else(|| overflow("bwf.fixed_ascii"))?;
    let field = bytes
        .get(offset..end)
        .ok_or_else(|| decode_error("bwf.fixed_ascii"))?;
    let content_end = field.iter().position(|byte| *byte == 0).unwrap_or(width);
    if field[content_end..].iter().any(|byte| *byte != 0) {
        return Err(decode_error("bwf.fixed_ascii.padding"));
    }
    let value = std::str::from_utf8(&field[..content_end])
        .map_err(|_| decode_error("bwf.fixed_ascii.encoding"))?;
    Ok(value.to_owned())
}

fn read_verified(
    expected: Sha256Digest,
    mut source: &mut dyn AssetRead,
) -> Result<Vec<u8>, ContractError> {
    source
        .seek(SeekFrom::Start(0))
        .map_err(|_| io_error("wav.source.seek"))?;
    let mut bytes = Vec::new();
    Read::take(&mut source, WAV_R0_MAX_SOURCE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| io_error("wav.source.read"))?;
    if u64::try_from(bytes.len()).map_err(|_| overflow("wav.source.length"))?
        > WAV_R0_MAX_SOURCE_BYTES
    {
        return Err(decode_error("wav.source.limit"));
    }
    if Sha256Digest::of_bytes(&bytes) != expected {
        return Err(ContractError::new(
            ErrorCode::IntegrityFailure,
            "wav.source.hash",
            false,
        ));
    }
    Ok(bytes)
}

fn parse_wav(bytes: &[u8]) -> Result<WavInfo, ContractError> {
    if bytes.len() < RIFF_HEADER_BYTES || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(unsupported("wav.header"));
    }
    let declared_size = usize::try_from(le_u32(bytes, 4)?)
        .map_err(|_| overflow("wav.riff_size"))?
        .checked_add(8)
        .ok_or_else(|| overflow("wav.riff_size"))?;
    if declared_size != bytes.len() {
        return Err(decode_error("wav.riff_size"));
    }
    let mut offset = RIFF_HEADER_BYTES;
    let mut format = None;
    let mut data = None;
    while offset < bytes.len() {
        let header_end = offset
            .checked_add(CHUNK_HEADER_BYTES)
            .ok_or_else(|| overflow("wav.chunk.header"))?;
        if header_end > bytes.len() {
            return Err(decode_error("wav.chunk.header"));
        }
        let chunk_id = &bytes[offset..offset + 4];
        let chunk_length = usize::try_from(le_u32(bytes, offset + 4)?)
            .map_err(|_| overflow("wav.chunk.length"))?;
        let chunk_start = header_end;
        let chunk_end = chunk_start
            .checked_add(chunk_length)
            .ok_or_else(|| overflow("wav.chunk.end"))?;
        if chunk_end > bytes.len() {
            return Err(decode_error("wav.chunk.bounds"));
        }
        match chunk_id {
            b"fmt " => {
                if format
                    .replace(parse_format(&bytes[chunk_start..chunk_end])?)
                    .is_some()
                {
                    return Err(decode_error("wav.format.duplicate"));
                }
            }
            b"data" if data.replace((chunk_start, chunk_length)).is_some() => {
                return Err(decode_error("wav.data.duplicate"));
            }
            _ => {}
        }
        offset = chunk_end
            .checked_add(chunk_length & 1)
            .ok_or_else(|| overflow("wav.chunk.padding"))?;
        if offset > bytes.len() {
            return Err(decode_error("wav.chunk.padding"));
        }
    }
    let format = format.ok_or_else(|| decode_error("wav.format.missing"))?;
    let (data_offset, data_length) = data.ok_or_else(|| decode_error("wav.data.missing"))?;
    finish_info(format, data_offset, data_length)
}

#[derive(Clone, Copy, Debug)]
struct RawFormat {
    channels: u16,
    sample_rate: u32,
    block_align: u16,
    encoding: SampleEncoding,
}

fn parse_format(bytes: &[u8]) -> Result<RawFormat, ContractError> {
    if bytes.len() < FORMAT_CHUNK_BYTES as usize {
        return Err(decode_error("wav.format.length"));
    }
    let format = le_u16(bytes, 0)?;
    let channels = le_u16(bytes, 2)?;
    let sample_rate = le_u32(bytes, 4)?;
    let byte_rate = le_u32(bytes, 8)?;
    let block_align = le_u16(bytes, 12)?;
    let bits = le_u16(bytes, 14)?;
    let encoding = match (format, bits) {
        (PCM_FORMAT, 16) => SampleEncoding::Pcm16,
        (PCM_FORMAT, 24) => SampleEncoding::Pcm24,
        (IEEE_FLOAT_FORMAT, 32) => SampleEncoding::Float32,
        _ => return Err(unsupported("wav.format.encoding")),
    };
    let expected_align = channels
        .checked_mul(encoding.bytes_per_sample())
        .ok_or_else(|| overflow("wav.format.block_align"))?;
    let expected_rate = sample_rate
        .checked_mul(u32::from(expected_align))
        .ok_or_else(|| overflow("wav.format.byte_rate"))?;
    if channels == 0
        || channels > MAX_CHANNELS
        || sample_rate == 0
        || block_align != expected_align
        || byte_rate != expected_rate
    {
        return Err(decode_error("wav.format.fields"));
    }
    Ok(RawFormat {
        channels,
        sample_rate,
        block_align,
        encoding,
    })
}

fn finish_info(
    format: RawFormat,
    data_offset: usize,
    data_length: usize,
) -> Result<WavInfo, ContractError> {
    let block_align = usize::from(format.block_align);
    if !data_length.is_multiple_of(block_align) {
        return Err(decode_error("wav.data.alignment"));
    }
    let frames = data_length / block_align;
    let channel_layout = match format.channels {
        1 => ChannelLayout::Mono,
        2 => ChannelLayout::Stereo,
        channel_count => ChannelLayout::UnknownPreserved {
            channel_count,
            descriptor: amp_types::CanonicalText::new("wav-interleaved-v1")?,
        },
    };
    Ok(WavInfo {
        properties: AudioProperties {
            sample_rate: SampleRate::new(format.sample_rate)?,
            channels: format.channels,
            frame_count: FrameCount(
                u64::try_from(frames).map_err(|_| overflow("wav.data.frames"))?,
            ),
            channel_layout,
        },
        encoding: format.encoding,
        data_offset,
    })
}

fn le_u16(bytes: &[u8], offset: usize) -> Result<u16, ContractError> {
    Ok(u16::from_le_bytes(take_array::<2>(bytes, offset)?))
}

fn le_u32(bytes: &[u8], offset: usize) -> Result<u32, ContractError> {
    Ok(u32::from_le_bytes(take_array::<4>(bytes, offset)?))
}

fn take_array<const N: usize>(bytes: &[u8], offset: usize) -> Result<[u8; N], ContractError> {
    let end = offset
        .checked_add(N)
        .ok_or_else(|| overflow("wav.bytes.offset"))?;
    bytes
        .get(offset..end)
        .ok_or_else(|| decode_error("wav.bytes.bounds"))?
        .try_into()
        .map_err(|_| decode_error("wav.bytes.array"))
}

struct HashingWriter<'a> {
    output: &'a mut dyn Write,
    hasher: Sha256,
}

impl<'a> HashingWriter<'a> {
    fn new(output: &'a mut dyn Write) -> Self {
        Self {
            output,
            hasher: Sha256::new(),
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), ContractError> {
        self.output
            .write_all(bytes)
            .map_err(|_| io_error("wav.output.write"))?;
        self.hasher.update(bytes);
        Ok(())
    }

    fn finish(self) -> Result<Sha256Digest, ContractError> {
        self.output
            .flush()
            .map_err(|_| io_error("wav.output.flush"))?;
        Ok(Sha256Digest::from_array(self.hasher.finalize().into()))
    }
}

#[derive(Clone, Copy, Debug)]
struct SplitMix64(u64);

impl SplitMix64 {
    const fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        value ^ (value >> 31)
    }

    fn unit_interval(&mut self) -> f64 {
        let bytes = self.next().to_le_bytes();
        let upper = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        f64::from(upper) * (1.0 / 4_294_967_296.0)
    }
}

fn unsupported(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::UnsupportedFormat, path, false)
}

fn decode_error(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::MediaDecode, path, false)
}

fn overflow(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::NumericOverflow, path, false)
}

fn io_error(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::Io, path, true)
}

fn invalid_schema(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::InvalidSchema, path, false)
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Error as IoError, Write};

    use amp_types::{
        AudioFileWriter, AudioFrameSource, BitDepth, CanonicalText, ChannelLayout, ClippingPolicy,
        ContractError, DecodedAudioBlock, DitherMode, ExportFormat, ExportMode, ExportSpec,
        MediaDecoder, SampleDuration, SamplePosition, SampleRate, Sha256Digest,
    };

    use super::{
        BwfContainer, BwfFileWriter, BwfMetadata, WavDecoder, WavFileWriter, bwf_header,
        validate_bwf_bytes,
    };

    #[derive(Debug)]
    struct FixtureSource {
        planar: Vec<Vec<f32>>,
        position: usize,
        first_frame: u64,
    }

    #[derive(Debug)]
    struct FailingWriter {
        remaining_bytes: usize,
    }

    impl Write for FailingWriter {
        fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
            if self.remaining_bytes == 0 {
                return Err(IoError::other("injected disk failure"));
            }
            let written = buffer.len().min(self.remaining_bytes);
            self.remaining_bytes -= written;
            Ok(written)
        }

        fn flush(&mut self) -> std::io::Result<()> {
            if self.remaining_bytes == 0 {
                Err(IoError::other("injected flush failure"))
            } else {
                Ok(())
            }
        }
    }

    impl AudioFrameSource for FixtureSource {
        fn next_block(&mut self, max_frames: u32) -> Result<DecodedAudioBlock, ContractError> {
            let total = self.planar.first().map_or(0, Vec::len);
            let count = (total - self.position).min(max_frames as usize);
            let first_frame = self.first_frame + self.position as u64;
            let block = self
                .planar
                .iter()
                .map(|channel| channel[self.position..self.position + count].to_vec())
                .collect();
            self.position += count;
            Ok(DecodedAudioBlock {
                first_frame,
                frames: u32::try_from(count).map_err(|_| {
                    ContractError::new(amp_types::ErrorCode::NumericOverflow, "test.frames", false)
                })?,
                channels: u16::try_from(self.planar.len()).map_err(|_| {
                    ContractError::new(
                        amp_types::ErrorCode::NumericOverflow,
                        "test.channels",
                        false,
                    )
                })?,
                planar_float32: block,
                end_of_stream: self.position == total,
            })
        }
    }

    fn spec(bit_depth: BitDepth, dither: DitherMode, seed: u64) -> ExportSpec {
        ExportSpec {
            format: ExportFormat::WavMaster,
            mode: ExportMode::PrivateExperiment,
            range_start: SamplePosition(17),
            duration: SampleDuration(5),
            selected_track_ids: Vec::new(),
            sample_rate: SampleRate::new(48_000).expect("sample rate"),
            channel_layout: ChannelLayout::Stereo,
            bit_depth,
            render_block_frames: 2,
            dither,
            clipping_policy: ClippingPolicy::Fail,
            purpose: CanonicalText::new("fixture").expect("text"),
            recipient: None,
            deterministic_seed: seed,
        }
    }

    fn bwf_spec(duration: u64) -> ExportSpec {
        ExportSpec {
            format: ExportFormat::WavStems,
            mode: ExportMode::PrivateExperiment,
            range_start: SamplePosition(17),
            duration: SampleDuration(duration),
            selected_track_ids: Vec::new(),
            sample_rate: SampleRate::new(48_000).expect("sample rate"),
            channel_layout: ChannelLayout::Stereo,
            bit_depth: BitDepth::Pcm24,
            render_block_frames: 2,
            dither: DitherMode::None,
            clipping_policy: ClippingPolicy::Fail,
            purpose: CanonicalText::new("aligned stem").expect("text"),
            recipient: None,
            deterministic_seed: 19,
        }
    }

    fn bwf_metadata() -> BwfMetadata {
        BwfMetadata {
            description: "AMP aligned stem".to_owned(),
            originator: "AI Music Platform".to_owned(),
            originator_reference: "fixture-0001".to_owned(),
            origination_date: "2026-08-06".to_owned(),
            origination_time: "12:34:56".to_owned(),
            time_reference: 17,
            coding_history: "A=PCM,F=48000,W=24,M=stereo,T=AMP\r\n".to_owned(),
        }
    }

    fn source() -> FixtureSource {
        FixtureSource {
            planar: vec![
                vec![-1.0, -0.5, 0.0, 0.5, 1.0],
                vec![0.25, -0.25, 0.75, -0.75, 0.0],
            ],
            position: 0,
            first_frame: 17,
        }
    }

    fn write(spec: &ExportSpec) -> (Vec<u8>, Sha256Digest) {
        let mut bytes = Vec::new();
        let hash = WavFileWriter
            .write(spec, &mut source(), &mut bytes)
            .expect("fixture should write");
        (bytes, hash)
    }

    #[test]
    fn float32_round_trip_is_deterministic_and_seekable() {
        let spec = spec(BitDepth::Float32, DitherMode::None, 7);
        let (first, hash) = write(&spec);
        let (second, second_hash) = write(&spec);
        assert_eq!(first, second);
        assert_eq!(hash, second_hash);
        assert_eq!(hash, Sha256Digest::of_bytes(&first));

        let decoder = WavDecoder;
        let probe = decoder
            .probe(hash, &mut Cursor::new(first.clone()))
            .expect("fixture should probe");
        assert_eq!(probe.audio_properties.frame_count.0, 5);
        assert_eq!(probe.audio_properties.channels, 2);
        let mut session = decoder
            .open(hash, Box::new(Cursor::new(first)))
            .expect("fixture should open");
        let leading = session.decode(3).expect("first block");
        assert_eq!(leading.frames, 3);
        assert!(!leading.end_of_stream);
        assert_eq!(leading.planar_float32[0], vec![-1.0, -0.5, 0.0]);
        session.seek(4).expect("seek should succeed");
        let tail = session.decode(8).expect("tail block");
        assert_eq!(tail.first_frame, 4);
        assert_eq!(tail.planar_float32[0], vec![1.0]);
        assert!(tail.end_of_stream);
    }

    #[test]
    fn pcm24_dither_repeats_for_seed_and_changes_across_seeds() {
        let (first, first_hash) = write(&spec(BitDepth::Pcm24, DitherMode::TpdfV1, 11));
        let (repeat, repeat_hash) = write(&spec(BitDepth::Pcm24, DitherMode::TpdfV1, 11));
        let (other, other_hash) = write(&spec(BitDepth::Pcm24, DitherMode::TpdfV1, 12));
        assert_eq!(first, repeat);
        assert_eq!(first_hash, repeat_hash);
        assert_ne!(first, other);
        assert_ne!(first_hash, other_hash);
        assert_eq!(&first[..4], b"RIFF");
        assert_eq!(&first[8..12], b"WAVE");
    }

    #[test]
    fn bwf_v2_round_trip_preserves_time_reference_and_audio_shape() {
        let spec = bwf_spec(5);
        let mut bytes = Vec::new();
        let hash = BwfFileWriter::new(bwf_metadata())
            .expect("metadata")
            .write(&spec, &mut source(), &mut bytes)
            .expect("BWF should write");
        let validation = validate_bwf_bytes(&bytes).expect("BWF should validate");
        assert_eq!(validation.content_hash, hash);
        assert_eq!(validation.container, BwfContainer::Riff);
        assert_eq!(validation.time_reference, 17);
        assert_eq!(validation.properties.frame_count.0, 5);
        assert_eq!(validation.properties.channels, 2);
        assert_eq!(validation.coding_history, bwf_metadata().coding_history);

        let mut mono_spec = bwf_spec(5);
        mono_spec.channel_layout = ChannelLayout::Mono;
        let mut mono_source = source();
        mono_source.planar.truncate(1);
        let mut odd_data_bytes = Vec::new();
        BwfFileWriter::new(bwf_metadata())
            .expect("metadata")
            .write(&mono_spec, &mut mono_source, &mut odd_data_bytes)
            .expect("odd PCM data length should be padded");
        assert_eq!(odd_data_bytes.len() & 1, 0);
        validate_bwf_bytes(&odd_data_bytes).expect("padded mono BWF should validate");
    }

    #[test]
    fn bwf_metadata_and_corrupt_bext_are_rejected() {
        let mut metadata = bwf_metadata();
        metadata.origination_date = "2026/08/06".to_owned();
        assert!(BwfFileWriter::new(metadata).is_err());

        let spec = bwf_spec(5);
        let mut bytes = Vec::new();
        BwfFileWriter::new(bwf_metadata())
            .expect("metadata")
            .write(&spec, &mut source(), &mut bytes)
            .expect("BWF should write");
        bytes[20 + 346] = 1;
        assert!(validate_bwf_bytes(&bytes).is_err());
    }

    #[test]
    fn bwf_header_selects_rf64_from_exact_size_arithmetic() {
        let mut spec = bwf_spec(5);
        spec.duration = SampleDuration(u64::from(u32::MAX));
        let header = bwf_header(&spec, 2, &bwf_metadata()).expect("RF64 header");
        assert_eq!(&header[..4], b"RF64");
        assert_eq!(&header[12..16], b"ds64");
        let data = header
            .windows(4)
            .rposition(|window| window == b"data")
            .expect("data chunk");
        assert_eq!(&header[data + 4..data + 8], &u32::MAX.to_le_bytes());
    }

    #[test]
    fn probe_skips_padded_unknown_chunks_but_rejects_corruption() {
        let (mut bytes, _) = write(&spec(BitDepth::Float32, DitherMode::None, 1));
        bytes.splice(12..12, [b'J', b'U', b'N', b'K', 1, 0, 0, 0, 9, 0]);
        let size = u32::try_from(bytes.len() - 8).expect("small fixture");
        bytes[4..8].copy_from_slice(&size.to_le_bytes());
        let hash = Sha256Digest::of_bytes(&bytes);
        WavDecoder
            .probe(hash, &mut Cursor::new(bytes.clone()))
            .expect("unknown padded chunk should be skipped");
        assert!(
            WavDecoder
                .probe(Sha256Digest::of_bytes(b"wrong"), &mut Cursor::new(bytes))
                .is_err()
        );
    }

    #[test]
    fn malformed_and_truncated_wav_corpus_has_stable_typed_failures() {
        let (valid, _) = write(&spec(BitDepth::Float32, DitherMode::None, 1));
        let cases = [
            ("truncated", {
                let mut bytes = valid.clone();
                bytes.pop();
                bytes
            }),
            ("malformed-format", {
                let mut bytes = valid.clone();
                bytes[16..20].copy_from_slice(&15_u32.to_le_bytes());
                bytes
            }),
            ("oversized-data-declaration", {
                let mut bytes = valid.clone();
                bytes[40..44].copy_from_slice(&u32::MAX.to_le_bytes());
                bytes
            }),
        ];
        for (name, bytes) in cases {
            let hash = Sha256Digest::of_bytes(&bytes);
            let error = WavDecoder
                .probe(hash, &mut Cursor::new(bytes))
                .expect_err(name);
            assert_eq!(error.code, amp_types::ErrorCode::MediaDecode, "{name}");
        }
    }

    #[test]
    fn decoder_rejects_non_finite_pcm_and_out_of_bounds_seek() {
        let (mut bytes, _) = write(&spec(BitDepth::Float32, DitherMode::None, 1));
        bytes[44..48].copy_from_slice(&f32::NAN.to_le_bytes());
        let hash = Sha256Digest::of_bytes(&bytes);
        let mut session = WavDecoder
            .open(hash, Box::new(Cursor::new(bytes)))
            .expect("header remains valid");
        let error = session.decode(1).expect_err("non-finite sample");
        assert_eq!(error.code, amp_types::ErrorCode::MediaDecode);
        assert_eq!(error.path, "wav.sample.non_finite");

        let (bytes, hash) = write(&spec(BitDepth::Float32, DitherMode::None, 1));
        let mut session = WavDecoder
            .open(hash, Box::new(Cursor::new(bytes)))
            .expect("valid fixture");
        let error = session.seek(6).expect_err("past final frame");
        assert_eq!(error.code, amp_types::ErrorCode::MediaDecode);
        assert_eq!(error.path, "wav.seek.frame");
        session.seek(5).expect("exact end is valid");
        let end = session.decode(1).expect("end block");
        assert_eq!(end.frames, 0);
        assert!(end.end_of_stream);
    }

    #[test]
    fn writer_rejects_non_finite_clipping_and_invalid_block_shape() {
        let spec = spec(BitDepth::Float32, DitherMode::None, 1);
        for sample in [f32::NAN, 1.01] {
            let mut invalid = source();
            invalid.planar[0][0] = sample;
            assert!(
                WavFileWriter
                    .write(&spec, &mut invalid, &mut Vec::new())
                    .is_err()
            );
        }
        let mut wrong_start = source();
        wrong_start.first_frame = 18;
        assert!(
            WavFileWriter
                .write(&spec, &mut wrong_start, &mut Vec::new())
                .is_err()
        );
    }

    #[test]
    fn writer_returns_no_hash_after_an_injected_disk_error() {
        let failure = WavFileWriter
            .write(
                &spec(BitDepth::Float32, DitherMode::None, 1),
                &mut source(),
                &mut FailingWriter {
                    remaining_bytes: 48,
                },
            )
            .expect_err("injected write failure");
        assert_eq!(failure.code, amp_types::ErrorCode::Io);
    }
}
