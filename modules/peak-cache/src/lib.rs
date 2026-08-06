//! Deterministic, bounded, content-addressed min/max/RMS waveform peak pyramids.
#![allow(clippy::missing_errors_doc)]

use std::{
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use amp_types::{
    CancellationSignal, ContractError, DecoderSession, ErrorCode, PEAK_CACHE_ALGORITHM_VERSION,
    PEAK_CACHE_SCHEMA_VERSION, PeakBin, PeakCache, PeakCacheArtifact, PeakCacheBuildRequest,
    PeakCacheKey, PeakLevelDescriptor, PeakLevelSlice, Sha256Digest, canonical_json,
    decode_canonical,
};
const MAGIC: &[u8; 8] = b"AMPPEAK1";
const MAX_KEY_BYTES: usize = 64 * 1_024;
const MAX_LEVELS: usize = 64;
const BIN_BYTES: u64 = 20;
const MAX_EXACT_F64_INTEGER: u64 = 1_u64 << 53;
static FILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PeakCacheLimits {
    pub max_source_frames: u64,
    pub max_total_bins: u64,
    pub max_cache_bytes: u64,
    pub max_read_bins: u32,
}

impl Default for PeakCacheLimits {
    fn default() -> Self {
        Self {
            max_source_frames: 48_000 * 60 * 60 * 24,
            max_total_bins: 32 * 1_024 * 1_024,
            max_cache_bytes: 768 * 1_024 * 1_024,
            max_read_bins: 65_536,
        }
    }
}

/// Filesystem peak cache with immutable objects, atomic key indexes, and corruption quarantine.
#[derive(Debug)]
pub struct FsPeakCache {
    objects: PathBuf,
    keys: PathBuf,
    staging: PathBuf,
    quarantine: PathBuf,
    limits: PeakCacheLimits,
    fault_write_limit: Option<u64>,
}

impl FsPeakCache {
    pub fn new(root: impl AsRef<Path>) -> Result<Self, ContractError> {
        Self::with_limits(root, PeakCacheLimits::default())
    }

    pub fn with_limits(
        root: impl AsRef<Path>,
        limits: PeakCacheLimits,
    ) -> Result<Self, ContractError> {
        validate_limits(limits)?;
        let root = root.as_ref();
        let cache = Self {
            objects: root.join("objects"),
            keys: root.join("keys"),
            staging: root.join("staging"),
            quarantine: root.join("quarantine"),
            limits,
            fault_write_limit: None,
        };
        fs::create_dir_all(root).map_err(|_| io_error("peak_cache.root.create"))?;
        for directory in [
            &cache.objects,
            &cache.keys,
            &cache.staging,
            &cache.quarantine,
        ] {
            fs::create_dir_all(directory).map_err(|_| io_error("peak_cache.directory.create"))?;
            sync_directory(directory)?;
        }
        sync_directory(root)?;
        Ok(cache)
    }

    #[cfg(test)]
    fn with_fault_write_limit(
        root: impl AsRef<Path>,
        limits: PeakCacheLimits,
        write_limit: u64,
    ) -> Result<Self, ContractError> {
        let mut cache = Self::with_limits(root, limits)?;
        cache.fault_write_limit = Some(write_limit);
        Ok(cache)
    }

    fn object_path(&self, hash: Sha256Digest) -> PathBuf {
        self.objects.join(hex_name(hash))
    }

    fn key_path(&self, hash: Sha256Digest) -> PathBuf {
        self.keys.join(hex_name(hash))
    }

    fn try_reuse(
        &self,
        key: &PeakCacheKey,
        key_hash: Sha256Digest,
    ) -> Result<Option<PeakCacheArtifact>, ContractError> {
        let index_path = self.key_path(key_hash);
        let Some(content_hash) = self.read_index(&index_path)? else {
            return Ok(None);
        };
        match self.load_artifact(content_hash, true) {
            Ok(artifact) if artifact.key == *key && artifact.key_hash == key_hash => {
                Ok(Some(artifact))
            }
            Ok(_) => {
                self.quarantine(&index_path, "key-mismatch")?;
                Ok(None)
            }
            Err(error) if is_recoverable_corruption(&error) => {
                let object_path = self.object_path(content_hash);
                if object_path.exists() {
                    self.quarantine(&object_path, "object-corrupt")?;
                }
                self.quarantine(&index_path, "index-stale")?;
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    fn read_index(&self, path: &Path) -> Result<Option<Sha256Digest>, ContractError> {
        let metadata = match fs::metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(io_error("peak_cache.index.metadata")),
        };
        if metadata.len() != 32 {
            self.quarantine(path, "index-corrupt")?;
            return Ok(None);
        }
        let Ok(bytes) = fs::read(path) else {
            return Err(io_error("peak_cache.index.read"));
        };
        let Ok(bytes): Result<[u8; 32], _> = bytes.try_into() else {
            self.quarantine(path, "index-corrupt")?;
            return Ok(None);
        };
        Ok(Some(Sha256Digest::from_array(bytes)))
    }

    fn load_artifact(
        &self,
        content_hash: Sha256Digest,
        reused: bool,
    ) -> Result<PeakCacheArtifact, ContractError> {
        let bytes = self.read_verified_object(content_hash)?;
        let parsed = parse_pyramid(&bytes, self.limits)?;
        artifact_from_parsed(&parsed, content_hash, bytes.len(), reused)
    }

    fn read_verified_object(&self, content_hash: Sha256Digest) -> Result<Vec<u8>, ContractError> {
        let path = self.object_path(content_hash);
        let metadata = fs::metadata(&path).map_err(|error| match error.kind() {
            ErrorKind::NotFound => {
                ContractError::new(ErrorCode::NotFound, "peak_cache.object", false)
            }
            _ => io_error("peak_cache.object.metadata"),
        })?;
        if metadata.len() > self.limits.max_cache_bytes {
            return Err(integrity_error("peak_cache.object.length"));
        }
        let bytes = fs::read(path).map_err(|_| io_error("peak_cache.object.read"))?;
        if Sha256Digest::of_bytes(&bytes) != content_hash {
            return Err(integrity_error("peak_cache.object.hash"));
        }
        Ok(bytes)
    }

    fn publish(
        &self,
        directory: &Path,
        destination: &Path,
        bytes: &[u8],
    ) -> Result<(), ContractError> {
        if destination.exists() {
            let metadata = fs::metadata(destination)
                .map_err(|_| io_error("peak_cache.destination.metadata"))?;
            if metadata.len()
                == u64::try_from(bytes.len())
                    .map_err(|_| overflow("peak_cache.destination.length"))?
            {
                match fs::read(destination) {
                    Ok(existing) if existing == bytes => return Ok(()),
                    Ok(_) => self.quarantine(destination, "publish-conflict")?,
                    Err(_) => return Err(io_error("peak_cache.destination.read")),
                }
            } else {
                self.quarantine(destination, "publish-conflict")?;
            }
        }

        let (mut temporary, mut file) = self.create_staging_file()?;
        self.write_staging(&mut file, bytes)?;
        file.sync_all()
            .map_err(|_| io_error("peak_cache.staging.sync"))?;
        drop(file);

        match fs::hard_link(temporary.path(), destination) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                let existing = fs::read(destination)
                    .map_err(|_| io_error("peak_cache.destination.race.read"))?;
                if existing != bytes {
                    return Err(integrity_error("peak_cache.destination.race"));
                }
            }
            Err(_) => return Err(io_error("peak_cache.destination.promote")),
        }
        sync_directory(directory)?;
        temporary.remove()?;
        sync_directory(&self.staging)?;
        Ok(())
    }

    fn create_staging_file(&self) -> Result<(TempFile, File), ContractError> {
        for _ in 0..1_024 {
            let sequence = FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let path = self
                .staging
                .join(format!(".tmp-{}-{sequence}", std::process::id()));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => return Ok((TempFile::new(path), file)),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(_) => return Err(io_error("peak_cache.staging.create")),
            }
        }
        Err(io_error("peak_cache.staging.exhausted"))
    }

    fn write_staging(&self, file: &mut File, bytes: &[u8]) -> Result<(), ContractError> {
        if let Some(limit) = self.fault_write_limit {
            let allowed = usize::try_from(limit)
                .unwrap_or(usize::MAX)
                .min(bytes.len());
            file.write_all(&bytes[..allowed])
                .map_err(|_| io_error("peak_cache.staging.write"))?;
            if allowed != bytes.len() {
                return Err(io_error("peak_cache.staging.disk_full"));
            }
            return Ok(());
        }
        file.write_all(bytes)
            .map_err(|_| io_error("peak_cache.staging.write"))
    }

    fn quarantine(&self, path: &Path, reason: &str) -> Result<(), ContractError> {
        if !path.exists() {
            return Ok(());
        }
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| integrity_error("peak_cache.quarantine.name"))?;
        for _ in 0..1_024 {
            let sequence = FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let destination = self
                .quarantine
                .join(format!("{name}-{reason}-{sequence}.corrupt"));
            match fs::rename(path, &destination) {
                Ok(()) => {
                    sync_directory(&self.quarantine)?;
                    if let Some(parent) = path.parent() {
                        sync_directory(parent)?;
                    }
                    return Ok(());
                }
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(_) => return Err(io_error("peak_cache.quarantine.move")),
            }
        }
        Err(io_error("peak_cache.quarantine.exhausted"))
    }
}

impl PeakCache for FsPeakCache {
    fn build(
        &self,
        request: &PeakCacheBuildRequest,
        mut decoder: Box<dyn DecoderSession>,
        cancellation: &dyn CancellationSignal,
    ) -> Result<PeakCacheArtifact, ContractError> {
        validate_request(request)?;
        validate_properties(decoder.properties())?;
        let key = PeakCacheKey {
            schema_version: PEAK_CACHE_SCHEMA_VERSION,
            algorithm_version: PEAK_CACHE_ALGORITHM_VERSION,
            asset_hash: request.asset_hash,
            audio_properties: decoder.properties().clone(),
            decoder: request.decoder.clone(),
            base_window_frames: request.base_window_frames,
        };
        let key_hash = key
            .key_hash()
            .map_err(|_| schema_error("peak_cache.key.canonical"))?;
        if let Some(artifact) = self.try_reuse(&key, key_hash)? {
            return Ok(artifact);
        }
        check_cancelled(cancellation)?;
        validate_build_bounds(&key, self.limits)?;
        let levels = build_levels(
            decoder.as_mut(),
            request.decode_block_frames,
            request.base_window_frames,
            cancellation,
        )?;
        let (bytes, descriptors) = encode_pyramid(&key, &levels, self.limits)?;
        check_cancelled(cancellation)?;
        let content_hash = Sha256Digest::of_bytes(&bytes);
        let object_path = self.object_path(content_hash);
        self.publish(&self.objects, &object_path, &bytes)?;
        check_cancelled(cancellation)?;
        let index_path = self.key_path(key_hash);
        self.publish(&self.keys, &index_path, content_hash.as_bytes())?;
        Ok(PeakCacheArtifact {
            key,
            key_hash,
            content_hash,
            byte_length: u64::try_from(bytes.len())
                .map_err(|_| overflow("peak_cache.artifact.length"))?,
            levels: descriptors,
            reused: false,
        })
    }

    fn read_level(
        &self,
        artifact: &PeakCacheArtifact,
        level_index: u32,
        first_bin: u64,
        max_bins: u32,
    ) -> Result<PeakLevelSlice, ContractError> {
        if max_bins == 0 || max_bins > self.limits.max_read_bins {
            return Err(schema_error("peak_cache.read.max_bins"));
        }
        let bytes = self.read_verified_object(artifact.content_hash)?;
        if u64::try_from(bytes.len()).map_err(|_| overflow("peak_cache.read.length"))?
            != artifact.byte_length
        {
            return Err(integrity_error("peak_cache.artifact.length"));
        }
        let parsed = parse_pyramid(&bytes, self.limits)?;
        let actual = artifact_from_parsed(&parsed, artifact.content_hash, bytes.len(), false)?;
        if actual.key != artifact.key
            || actual.key_hash != artifact.key_hash
            || actual.levels != artifact.levels
        {
            return Err(integrity_error("peak_cache.artifact.descriptor"));
        }
        let level = parsed
            .levels
            .get(usize::try_from(level_index).map_err(|_| overflow("peak_cache.read.level"))?)
            .ok_or_else(|| ContractError::new(ErrorCode::NotFound, "peak_cache.level", false))?;
        if first_bin > level.descriptor.bin_count {
            return Err(schema_error("peak_cache.read.first_bin"));
        }
        let end = first_bin
            .checked_add(u64::from(max_bins))
            .ok_or_else(|| overflow("peak_cache.read.end"))?
            .min(level.descriptor.bin_count);
        let start = usize::try_from(first_bin).map_err(|_| overflow("peak_cache.read.start"))?;
        let end = usize::try_from(end).map_err(|_| overflow("peak_cache.read.end"))?;
        Ok(PeakLevelSlice {
            descriptor: level.descriptor,
            first_bin,
            planar_bins: level
                .planar_bins
                .iter()
                .map(|channel| channel[start..end].to_vec())
                .collect(),
        })
    }
}

#[derive(Clone, Copy, Debug)]
struct WorkBin {
    covered_frames: u64,
    minimum: f32,
    maximum: f32,
    sum_squares: f64,
}

impl WorkBin {
    fn combine(left: Self, right: Self) -> Result<Self, ContractError> {
        Ok(Self {
            covered_frames: left
                .covered_frames
                .checked_add(right.covered_frames)
                .ok_or_else(|| overflow("peak_cache.bin.frames"))?,
            minimum: if right.minimum < left.minimum {
                right.minimum
            } else {
                left.minimum
            },
            maximum: if right.maximum > left.maximum {
                right.maximum
            } else {
                left.maximum
            },
            sum_squares: left.sum_squares + right.sum_squares,
        })
    }

    // Source frames are bounded well below f64's exact integer range. The f32 conversion is the
    // deliberate v1 cache quantization and never enters canonical project state.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn stored(self) -> Result<PeakBin, ContractError> {
        let rms = (self.sum_squares / self.covered_frames as f64).sqrt() as f32;
        if !self.minimum.is_finite()
            || !self.maximum.is_finite()
            || !rms.is_finite()
            || self.minimum > self.maximum
            || rms < 0.0
        {
            return Err(integrity_error("peak_cache.bin.value"));
        }
        Ok(PeakBin {
            covered_frames: self.covered_frames,
            minimum_bits: self.minimum.to_bits(),
            maximum_bits: self.maximum.to_bits(),
            rms_bits: rms.to_bits(),
        })
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Accumulator {
    covered_frames: u64,
    minimum: f32,
    maximum: f32,
    sum_squares: f64,
}

impl Accumulator {
    fn push(&mut self, sample: f32) -> Result<(), ContractError> {
        if !sample.is_finite() {
            return Err(decode_error("peak_cache.decoder.non_finite"));
        }
        if self.covered_frames == 0 {
            self.minimum = sample;
            self.maximum = sample;
        } else {
            if sample < self.minimum {
                self.minimum = sample;
            }
            if sample > self.maximum {
                self.maximum = sample;
            }
        }
        self.covered_frames = self
            .covered_frames
            .checked_add(1)
            .ok_or_else(|| overflow("peak_cache.accumulator.frames"))?;
        let sample = f64::from(sample);
        self.sum_squares += sample * sample;
        if !self.sum_squares.is_finite() {
            return Err(overflow("peak_cache.accumulator.sum_squares"));
        }
        Ok(())
    }

    fn take(&mut self) -> Result<WorkBin, ContractError> {
        if self.covered_frames == 0 {
            return Err(integrity_error("peak_cache.accumulator.empty"));
        }
        let bin = WorkBin {
            covered_frames: self.covered_frames,
            minimum: self.minimum,
            maximum: self.maximum,
            sum_squares: self.sum_squares,
        };
        *self = Self::default();
        Ok(bin)
    }
}

#[derive(Clone, Debug)]
struct WorkLevel {
    window_frames: u64,
    planar_bins: Vec<Vec<WorkBin>>,
}

fn build_levels(
    decoder: &mut dyn DecoderSession,
    decode_block_frames: u32,
    base_window_frames: u32,
    cancellation: &dyn CancellationSignal,
) -> Result<Vec<WorkLevel>, ContractError> {
    let properties = decoder.properties().clone();
    let channels = usize::from(properties.channels);
    let mut planar_bins = vec![Vec::new(); channels];
    let mut accumulators = vec![Accumulator::default(); channels];
    let mut expected_frame = 0_u64;

    loop {
        check_cancelled(cancellation)?;
        let block = decoder.decode(decode_block_frames)?;
        validate_decode_block(&block, &properties, expected_frame, decode_block_frames)?;
        for frame in
            0..usize::try_from(block.frames).map_err(|_| overflow("peak_cache.decoder.frames"))?
        {
            for (channel, accumulator) in accumulators.iter_mut().enumerate() {
                accumulator.push(block.planar_float32[channel][frame])?;
            }
            if accumulators[0].covered_frames == u64::from(base_window_frames) {
                for (channel, accumulator) in accumulators.iter_mut().enumerate() {
                    planar_bins[channel].push(accumulator.take()?);
                }
            }
        }
        expected_frame = expected_frame
            .checked_add(u64::from(block.frames))
            .ok_or_else(|| overflow("peak_cache.decoder.position"))?;
        if block.end_of_stream {
            break;
        }
    }

    if expected_frame != properties.frame_count.0 {
        return Err(decode_error("peak_cache.decoder.duration"));
    }
    if accumulators
        .first()
        .is_some_and(|value| value.covered_frames > 0)
    {
        for (channel, accumulator) in accumulators.iter_mut().enumerate() {
            planar_bins[channel].push(accumulator.take()?);
        }
    }
    if planar_bins.first().is_some_and(Vec::is_empty) {
        return Ok(Vec::new());
    }

    let mut levels = vec![WorkLevel {
        window_frames: u64::from(base_window_frames),
        planar_bins,
    }];
    while levels
        .last()
        .and_then(|level| level.planar_bins.first())
        .is_some_and(|bins| bins.len() > 1)
    {
        check_cancelled(cancellation)?;
        let prior = levels.last().expect("a base level exists");
        let mut next = vec![Vec::new(); channels];
        for (channel, bins) in prior.planar_bins.iter().enumerate() {
            for pair in bins.chunks(2) {
                next[channel].push(if pair.len() == 2 {
                    WorkBin::combine(pair[0], pair[1])?
                } else {
                    pair[0]
                });
            }
        }
        levels.push(WorkLevel {
            window_frames: prior
                .window_frames
                .checked_mul(2)
                .ok_or_else(|| overflow("peak_cache.level.window"))?,
            planar_bins: next,
        });
    }
    Ok(levels)
}

fn validate_decode_block(
    block: &amp_types::DecodedAudioBlock,
    properties: &amp_types::AudioProperties,
    expected_frame: u64,
    max_frames: u32,
) -> Result<(), ContractError> {
    if block.first_frame != expected_frame {
        return Err(decode_error("peak_cache.decoder.discontinuity"));
    }
    if block.frames > max_frames
        || block.channels != properties.channels
        || block.planar_float32.len() != usize::from(properties.channels)
        || block
            .planar_float32
            .iter()
            .any(|channel| channel.len() != block.frames as usize)
    {
        return Err(decode_error("peak_cache.decoder.shape"));
    }
    let end = block
        .first_frame
        .checked_add(u64::from(block.frames))
        .ok_or_else(|| overflow("peak_cache.decoder.end"))?;
    if end > properties.frame_count.0
        || block.end_of_stream != (end == properties.frame_count.0)
        || (block.frames == 0 && !block.end_of_stream)
    {
        return Err(decode_error("peak_cache.decoder.end_of_stream"));
    }
    Ok(())
}

fn encode_pyramid(
    key: &PeakCacheKey,
    levels: &[WorkLevel],
    limits: PeakCacheLimits,
) -> Result<(Vec<u8>, Vec<PeakLevelDescriptor>), ContractError> {
    let key_bytes = canonical_json(key).map_err(|_| schema_error("peak_cache.key.encode"))?;
    let key_length =
        u32::try_from(key_bytes.len()).map_err(|_| overflow("peak_cache.key.length"))?;
    if key_bytes.len() > MAX_KEY_BYTES || levels.len() > MAX_LEVELS {
        return Err(schema_error("peak_cache.format.bounds"));
    }

    let mut bytes = Vec::new();
    bytes.extend_from_slice(MAGIC);
    put_u32(&mut bytes, PEAK_CACHE_SCHEMA_VERSION);
    put_u32(&mut bytes, PEAK_CACHE_ALGORITHM_VERSION);
    put_u32(&mut bytes, key_length);
    bytes.extend_from_slice(&key_bytes);
    put_u32(
        &mut bytes,
        u32::try_from(levels.len()).map_err(|_| overflow("peak_cache.level.count"))?,
    );
    let mut descriptors = Vec::with_capacity(levels.len());
    for (index, level) in levels.iter().enumerate() {
        let bin_count = u64::try_from(level.planar_bins.first().map_or(0, Vec::len))
            .map_err(|_| overflow("peak_cache.level.bins"))?;
        if level
            .planar_bins
            .iter()
            .any(|channel| channel.len() as u64 != bin_count)
        {
            return Err(integrity_error("peak_cache.level.shape"));
        }
        put_u64(&mut bytes, level.window_frames);
        put_u64(&mut bytes, bin_count);
        for channel in &level.planar_bins {
            for bin in channel {
                let stored = bin.stored()?;
                put_u64(&mut bytes, stored.covered_frames);
                put_u32(&mut bytes, stored.minimum_bits);
                put_u32(&mut bytes, stored.maximum_bits);
                put_u32(&mut bytes, stored.rms_bits);
            }
        }
        descriptors.push(PeakLevelDescriptor {
            level_index: u32::try_from(index).map_err(|_| overflow("peak_cache.level.index"))?,
            window_frames: level.window_frames,
            bin_count,
        });
    }
    if u64::try_from(bytes.len()).map_err(|_| overflow("peak_cache.bytes"))?
        > limits.max_cache_bytes
    {
        return Err(schema_error("peak_cache.limit.cache_bytes"));
    }
    Ok((bytes, descriptors))
}

#[derive(Clone, Debug)]
struct ParsedLevel {
    descriptor: PeakLevelDescriptor,
    planar_bins: Vec<Vec<PeakBin>>,
}

#[derive(Clone, Debug)]
struct ParsedPyramid {
    key: PeakCacheKey,
    levels: Vec<ParsedLevel>,
}

fn parse_pyramid(bytes: &[u8], limits: PeakCacheLimits) -> Result<ParsedPyramid, ContractError> {
    if u64::try_from(bytes.len()).map_err(|_| overflow("peak_cache.parse.length"))?
        > limits.max_cache_bytes
    {
        return Err(integrity_error("peak_cache.parse.limit"));
    }
    let mut cursor = ByteCursor::new(bytes);
    if cursor.take(MAGIC.len())? != MAGIC {
        return Err(integrity_error("peak_cache.magic"));
    }
    if cursor.u32()? != PEAK_CACHE_SCHEMA_VERSION || cursor.u32()? != PEAK_CACHE_ALGORITHM_VERSION {
        return Err(integrity_error("peak_cache.version"));
    }
    let key_length =
        usize::try_from(cursor.u32()?).map_err(|_| overflow("peak_cache.key.length"))?;
    if key_length > MAX_KEY_BYTES {
        return Err(integrity_error("peak_cache.key.bounds"));
    }
    let key: PeakCacheKey = decode_canonical(cursor.take(key_length)?)
        .map_err(|_| integrity_error("peak_cache.key.decode"))?;
    if key.schema_version != PEAK_CACHE_SCHEMA_VERSION
        || key.algorithm_version != PEAK_CACHE_ALGORITHM_VERSION
    {
        return Err(integrity_error("peak_cache.key.version"));
    }
    validate_properties(&key.audio_properties)
        .map_err(|_| integrity_error("peak_cache.key.audio_properties"))?;
    validate_build_bounds(&key, limits)
        .map_err(|_| integrity_error("peak_cache.key.build_bounds"))?;
    let level_count =
        usize::try_from(cursor.u32()?).map_err(|_| overflow("peak_cache.level.count"))?;
    if level_count > MAX_LEVELS
        || level_count
            != expected_level_count(
                key.audio_properties.frame_count.0,
                u64::from(key.base_window_frames),
            )?
    {
        return Err(integrity_error("peak_cache.level.count"));
    }
    let channels = usize::from(key.audio_properties.channels);
    let mut levels = Vec::with_capacity(level_count);
    let mut expected_window = u64::from(key.base_window_frames);
    for index in 0..level_count {
        let window_frames = cursor.u64()?;
        let bin_count = cursor.u64()?;
        let expected_bins = div_ceil(key.audio_properties.frame_count.0, window_frames)?;
        if window_frames != expected_window || bin_count != expected_bins {
            return Err(integrity_error("peak_cache.level.descriptor"));
        }
        let bins =
            usize::try_from(bin_count).map_err(|_| overflow("peak_cache.level.bin_count"))?;
        let mut planar_bins = Vec::with_capacity(channels);
        for _ in 0..channels {
            let mut channel = Vec::with_capacity(bins);
            let mut covered = 0_u64;
            for _ in 0..bins {
                let bin = PeakBin {
                    covered_frames: cursor.u64()?,
                    minimum_bits: cursor.u32()?,
                    maximum_bits: cursor.u32()?,
                    rms_bits: cursor.u32()?,
                };
                if bin.covered_frames == 0
                    || !bin.minimum().is_finite()
                    || !bin.maximum().is_finite()
                    || !bin.rms().is_finite()
                    || bin.minimum() > bin.maximum()
                    || bin.rms() < 0.0
                {
                    return Err(integrity_error("peak_cache.bin"));
                }
                covered = covered
                    .checked_add(bin.covered_frames)
                    .ok_or_else(|| overflow("peak_cache.level.coverage"))?;
                channel.push(bin);
            }
            if covered != key.audio_properties.frame_count.0 {
                return Err(integrity_error("peak_cache.level.coverage"));
            }
            planar_bins.push(channel);
        }
        levels.push(ParsedLevel {
            descriptor: PeakLevelDescriptor {
                level_index: u32::try_from(index)
                    .map_err(|_| overflow("peak_cache.level.index"))?,
                window_frames,
                bin_count,
            },
            planar_bins,
        });
        expected_window = expected_window
            .checked_mul(2)
            .ok_or_else(|| overflow("peak_cache.level.window"))?;
    }
    if cursor.remaining() != 0 {
        return Err(integrity_error("peak_cache.trailing_bytes"));
    }
    Ok(ParsedPyramid { key, levels })
}

fn artifact_from_parsed(
    parsed: &ParsedPyramid,
    content_hash: Sha256Digest,
    byte_length: usize,
    reused: bool,
) -> Result<PeakCacheArtifact, ContractError> {
    let key_hash = parsed
        .key
        .key_hash()
        .map_err(|_| integrity_error("peak_cache.key.hash"))?;
    Ok(PeakCacheArtifact {
        key: parsed.key.clone(),
        key_hash,
        content_hash,
        byte_length: u64::try_from(byte_length)
            .map_err(|_| overflow("peak_cache.artifact.length"))?,
        levels: parsed.levels.iter().map(|level| level.descriptor).collect(),
        reused,
    })
}

fn validate_request(request: &PeakCacheBuildRequest) -> Result<(), ContractError> {
    if request.base_window_frames == 0 || request.decode_block_frames == 0 {
        return Err(schema_error("peak_cache.request.frames"));
    }
    if request.decoder.decode_policy_version == 0
        || request.decoder.implementation.as_str().is_empty()
        || request.decoder.implementation_version.as_str().is_empty()
    {
        return Err(schema_error("peak_cache.request.decoder"));
    }
    Ok(())
}

fn validate_properties(properties: &amp_types::AudioProperties) -> Result<(), ContractError> {
    if properties.channels == 0 || properties.channel_layout.channel_count()? != properties.channels
    {
        return Err(schema_error("peak_cache.audio_properties.channels"));
    }
    Ok(())
}

fn validate_limits(limits: PeakCacheLimits) -> Result<(), ContractError> {
    if limits.max_source_frames == 0
        || limits.max_source_frames > MAX_EXACT_F64_INTEGER
        || limits.max_total_bins == 0
        || limits.max_cache_bytes == 0
        || limits.max_read_bins == 0
    {
        return Err(schema_error("peak_cache.limits"));
    }
    Ok(())
}

fn validate_build_bounds(key: &PeakCacheKey, limits: PeakCacheLimits) -> Result<(), ContractError> {
    if key.base_window_frames == 0 || key.audio_properties.frame_count.0 > limits.max_source_frames
    {
        return Err(schema_error("peak_cache.limit.source_frames"));
    }
    let mut bins = div_ceil(
        key.audio_properties.frame_count.0,
        u64::from(key.base_window_frames),
    )?;
    let mut total_per_channel = 0_u64;
    while bins > 0 {
        total_per_channel = total_per_channel
            .checked_add(bins)
            .ok_or_else(|| overflow("peak_cache.limit.bins"))?;
        bins = if bins > 1 { bins.div_ceil(2) } else { 0 };
    }
    let total_bins = total_per_channel
        .checked_mul(u64::from(key.audio_properties.channels))
        .ok_or_else(|| overflow("peak_cache.limit.channel_bins"))?;
    if total_bins > limits.max_total_bins {
        return Err(schema_error("peak_cache.limit.total_bins"));
    }
    let bin_bytes = total_bins
        .checked_mul(BIN_BYTES)
        .ok_or_else(|| overflow("peak_cache.limit.cache_bytes"))?;
    if bin_bytes > limits.max_cache_bytes {
        return Err(schema_error("peak_cache.limit.cache_bytes"));
    }
    Ok(())
}

fn check_cancelled(cancellation: &dyn CancellationSignal) -> Result<(), ContractError> {
    if cancellation.is_cancelled() {
        return Err(ContractError::new(
            ErrorCode::Cancelled,
            "peak_cache.build.cancelled",
            true,
        ));
    }
    Ok(())
}

fn div_ceil(value: u64, divisor: u64) -> Result<u64, ContractError> {
    if divisor == 0 {
        return Err(schema_error("peak_cache.divisor"));
    }
    Ok(value.div_ceil(divisor))
}

fn expected_level_count(frame_count: u64, base_window_frames: u64) -> Result<usize, ContractError> {
    let mut bins = div_ceil(frame_count, base_window_frames)?;
    let mut levels = 0_usize;
    while bins > 0 {
        levels = levels
            .checked_add(1)
            .ok_or_else(|| overflow("peak_cache.level.count"))?;
        bins = if bins > 1 { bins.div_ceil(2) } else { 0 };
    }
    Ok(levels)
}

fn hex_name(hash: Sha256Digest) -> String {
    hash.to_prefixed_hex()["sha256:".len()..].to_owned()
}

fn put_u32(bytes: &mut Vec<u8>, value: u32) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

fn put_u64(bytes: &mut Vec<u8>, value: u64) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

#[derive(Debug)]
struct ByteCursor<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> ByteCursor<'a> {
    const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], ContractError> {
        let end = self
            .offset
            .checked_add(length)
            .ok_or_else(|| overflow("peak_cache.parse.offset"))?;
        let result = self
            .bytes
            .get(self.offset..end)
            .ok_or_else(|| integrity_error("peak_cache.parse.bounds"))?;
        self.offset = end;
        Ok(result)
    }

    fn u32(&mut self) -> Result<u32, ContractError> {
        let bytes: [u8; 4] = self
            .take(4)?
            .try_into()
            .map_err(|_| integrity_error("peak_cache.parse.u32"))?;
        Ok(u32::from_le_bytes(bytes))
    }

    fn u64(&mut self) -> Result<u64, ContractError> {
        let bytes: [u8; 8] = self
            .take(8)?
            .try_into()
            .map_err(|_| integrity_error("peak_cache.parse.u64"))?;
        Ok(u64::from_le_bytes(bytes))
    }

    const fn remaining(&self) -> usize {
        self.bytes.len() - self.offset
    }
}

#[derive(Debug)]
struct TempFile {
    path: PathBuf,
    removed: bool,
}

impl TempFile {
    const fn new(path: PathBuf) -> Self {
        Self {
            path,
            removed: false,
        }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn remove(&mut self) -> Result<(), ContractError> {
        fs::remove_file(&self.path).map_err(|_| io_error("peak_cache.staging.remove"))?;
        self.removed = true;
        Ok(())
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        if !self.removed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

#[cfg(unix)]
fn sync_directory(path: &Path) -> Result<(), ContractError> {
    File::open(path)
        .and_then(|directory| directory.sync_all())
        .map_err(|_| io_error("peak_cache.directory.sync"))
}

#[cfg(not(unix))]
fn sync_directory(_path: &Path) -> Result<(), ContractError> {
    Ok(())
}

fn is_recoverable_corruption(error: &ContractError) -> bool {
    matches!(
        error.code,
        ErrorCode::IntegrityFailure | ErrorCode::NotFound
    )
}

fn schema_error(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::InvalidSchema, path, false)
}

fn integrity_error(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::IntegrityFailure, path, false)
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

#[cfg(test)]
mod tests {
    use std::{
        fs,
        io::Cursor,
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    use amp_media_wav::WavDecoder;
    use amp_types::{
        AudioProperties, CancellationSignal, CanonicalText, ChannelLayout, DecodedAudioBlock,
        DecoderIdentity, DecoderSession, ErrorCode, FrameCount, MediaDecoder, NeverCancelled,
        PeakCache, PeakCacheBuildRequest, SampleRate, Sha256Digest,
    };

    use super::{FILE_SEQUENCE, FsPeakCache, PeakCacheLimits, hex_name};

    fn test_root(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "amp-peak-cache-{name}-{}-{}",
            std::process::id(),
            FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ))
    }

    fn wav_bytes(samples: &[f32]) -> Vec<u8> {
        let data_bytes = u32::try_from(samples.len() * 4).expect("fixture length");
        let riff_bytes = 36_u32.checked_add(data_bytes).expect("riff length");
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&riff_bytes.to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16_u32.to_le_bytes());
        bytes.extend_from_slice(&3_u16.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&48_000_u32.to_le_bytes());
        bytes.extend_from_slice(&(48_000_u32 * 4).to_le_bytes());
        bytes.extend_from_slice(&4_u16.to_le_bytes());
        bytes.extend_from_slice(&32_u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_bytes.to_le_bytes());
        for sample in samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        bytes
    }

    fn request(hash: Sha256Digest, decode_block_frames: u32) -> PeakCacheBuildRequest {
        PeakCacheBuildRequest {
            asset_hash: hash,
            decoder: DecoderIdentity {
                implementation: CanonicalText::new("amp-media-wav").expect("identity"),
                implementation_version: CanonicalText::new("0.1.0").expect("version"),
                decode_policy_version: 1,
            },
            base_window_frames: 3,
            decode_block_frames,
        }
    }

    fn open_decoder(bytes: &[u8]) -> (Sha256Digest, Box<dyn DecoderSession>) {
        let hash = Sha256Digest::of_bytes(bytes);
        let decoder = WavDecoder
            .open(hash, Box::new(Cursor::new(bytes.to_vec())))
            .expect("open fixture");
        (hash, decoder)
    }

    #[test]
    fn pyramid_is_deterministic_block_invariant_and_reused_without_decode() {
        let root = test_root("deterministic");
        let cache = FsPeakCache::new(root.join("block-2")).expect("cache");
        let bytes = wav_bytes(&[-1.0, -0.5, 0.5, 1.0, 0.25, -0.25, 0.75]);
        let (hash, first_decoder) = open_decoder(&bytes);
        let first_request = request(hash, 2);
        let first = cache
            .build(&first_request, first_decoder, &NeverCancelled)
            .expect("build");
        assert!(!first.reused);
        assert_eq!(
            first
                .levels
                .iter()
                .map(|level| level.bin_count)
                .collect::<Vec<_>>(),
            vec![3, 2, 1]
        );

        let level = cache.read_level(&first, 0, 0, 8).expect("level");
        assert_eq!(level.planar_bins[0].len(), 3);
        assert_eq!(level.planar_bins[0][0].minimum_bits, (-1.0_f32).to_bits());
        assert_eq!(level.planar_bins[0][0].maximum_bits, 0.5_f32.to_bits());
        assert_eq!(level.planar_bins[0][2].covered_frames, 1);

        let other_cache = FsPeakCache::new(root.join("block-7")).expect("other cache");
        let (_, second_decoder) = open_decoder(&bytes);
        let mut second_request = first_request.clone();
        second_request.decode_block_frames = 7;
        let second = other_cache
            .build(&second_request, second_decoder, &NeverCancelled)
            .expect("independent build");
        assert!(!second.reused);
        assert_eq!(first.content_hash, second.content_hash);
        assert_eq!(first.byte_length, second.byte_length);

        let (_, reuse_decoder) = open_decoder(&bytes);
        let reused = cache
            .build(&second_request, reuse_decoder, &NeverCancelled)
            .expect("reuse");
        assert!(reused.reused);
        assert_eq!(first.content_hash, reused.content_hash);
        drop(other_cache);
        drop(cache);
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[derive(Debug)]
    struct FaultyDecoder {
        properties: AudioProperties,
        block: Option<DecodedAudioBlock>,
    }

    impl DecoderSession for FaultyDecoder {
        fn properties(&self) -> &AudioProperties {
            &self.properties
        }

        fn seek(&mut self, _frame: u64) -> Result<(), amp_types::ContractError> {
            Ok(())
        }

        fn decode(
            &mut self,
            _max_frames: u32,
        ) -> Result<DecodedAudioBlock, amp_types::ContractError> {
            self.block.take().ok_or_else(|| {
                amp_types::ContractError::new(ErrorCode::MediaDecode, "fixture.exhausted", false)
            })
        }
    }

    fn faulty(block: DecodedAudioBlock) -> Box<dyn DecoderSession> {
        Box::new(FaultyDecoder {
            properties: AudioProperties {
                sample_rate: SampleRate::new(48_000).expect("rate"),
                channels: 1,
                frame_count: FrameCount(2),
                channel_layout: ChannelLayout::Mono,
            },
            block: Some(block),
        })
    }

    #[test]
    fn discontinuity_and_non_finite_samples_fail_before_publication() {
        for (name, block) in [
            (
                "discontinuity",
                DecodedAudioBlock {
                    first_frame: 1,
                    frames: 2,
                    channels: 1,
                    planar_float32: vec![vec![0.0, 0.5]],
                    end_of_stream: true,
                },
            ),
            (
                "non-finite",
                DecodedAudioBlock {
                    first_frame: 0,
                    frames: 2,
                    channels: 1,
                    planar_float32: vec![vec![0.0, f32::NAN]],
                    end_of_stream: true,
                },
            ),
        ] {
            let root = test_root(name);
            let cache = FsPeakCache::new(&root).expect("cache");
            let request = request(Sha256Digest::of_bytes(name.as_bytes()), 2);
            let error = cache
                .build(&request, faulty(block), &NeverCancelled)
                .expect_err("failure");
            assert_eq!(error.code, ErrorCode::MediaDecode);
            assert_eq!(fs::read_dir(root.join("keys")).expect("keys").count(), 0);
            drop(cache);
            fs::remove_dir_all(root).expect("cleanup");
        }
    }

    #[derive(Debug)]
    struct CancelAfter(AtomicUsize);

    impl CancellationSignal for CancelAfter {
        fn is_cancelled(&self) -> bool {
            self.0.fetch_add(1, Ordering::Relaxed) >= 1
        }
    }

    #[test]
    fn cancellation_and_disk_failure_never_publish_a_key_index() {
        let bytes = wav_bytes(&[0.0; 12]);
        let (hash, decoder) = open_decoder(&bytes);
        let request = request(hash, 4);

        let cancel_root = test_root("cancel");
        let cache = FsPeakCache::new(&cancel_root).expect("cache");
        let error = cache
            .build(&request, decoder, &CancelAfter(AtomicUsize::new(0)))
            .expect_err("cancel");
        assert_eq!(error.code, ErrorCode::Cancelled);
        assert_eq!(
            fs::read_dir(cancel_root.join("keys"))
                .expect("keys")
                .count(),
            0
        );
        drop(cache);
        fs::remove_dir_all(cancel_root).expect("cleanup");

        let disk_root = test_root("disk");
        let (_, decoder) = open_decoder(&bytes);
        let cache = FsPeakCache::with_fault_write_limit(&disk_root, PeakCacheLimits::default(), 16)
            .expect("cache");
        let error = cache
            .build(&request, decoder, &NeverCancelled)
            .expect_err("disk full");
        assert_eq!(error.code, ErrorCode::Io);
        assert_eq!(
            fs::read_dir(disk_root.join("keys")).expect("keys").count(),
            0
        );
        assert_eq!(
            fs::read_dir(disk_root.join("objects"))
                .expect("objects")
                .count(),
            0
        );
        assert_eq!(
            fs::read_dir(disk_root.join("staging"))
                .expect("staging")
                .count(),
            0
        );
        drop(cache);
        fs::remove_dir_all(disk_root).expect("cleanup");
    }

    #[test]
    fn corrupt_object_is_quarantined_and_regenerated() {
        let root = test_root("corruption");
        let cache = FsPeakCache::new(&root).expect("cache");
        let bytes = wav_bytes(&[-0.5, 0.5, 0.25, -0.25]);
        let (hash, decoder) = open_decoder(&bytes);
        let request = request(hash, 2);
        let first = cache
            .build(&request, decoder, &NeverCancelled)
            .expect("first");
        fs::write(cache.object_path(first.content_hash), b"corrupt").expect("corrupt fixture");

        let (_, decoder) = open_decoder(&bytes);
        let rebuilt = cache
            .build(&request, decoder, &NeverCancelled)
            .expect("rebuild");
        assert!(!rebuilt.reused);
        assert_eq!(rebuilt.content_hash, first.content_hash);
        assert_eq!(
            cache
                .read_level(&rebuilt, 0, 0, 2)
                .expect("read")
                .planar_bins[0]
                .len(),
            2
        );
        assert!(
            fs::read_dir(root.join("quarantine"))
                .expect("quarantine")
                .count()
                >= 2
        );
        drop(cache);
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn unicode_cache_root_works_and_removed_volume_fails_without_an_index() {
        let root = test_root("unicode-موج-波形");
        let cache = FsPeakCache::new(&root).expect("unicode cache root");
        let bytes = wav_bytes(&[0.125, -0.125, 0.25]);
        let (hash, decoder) = open_decoder(&bytes);
        cache
            .build(&request(hash, 2), decoder, &NeverCancelled)
            .expect("unicode build");
        fs::remove_dir_all(&root).expect("simulate removed volume");

        let other_bytes = wav_bytes(&[0.5, -0.5]);
        let (other_hash, decoder) = open_decoder(&other_bytes);
        let error = cache
            .build(&request(other_hash, 1), decoder, &NeverCancelled)
            .expect_err("removed volume");
        assert_eq!(error.code, ErrorCode::Io);
        assert!(!root.exists());
    }

    #[test]
    fn reader_rejects_tampered_artifact_and_bounds_requests() {
        let root = test_root("reader");
        let cache = FsPeakCache::new(&root).expect("cache");
        let bytes = wav_bytes(&[0.0, 0.5, -0.5]);
        let (hash, decoder) = open_decoder(&bytes);
        let artifact = cache
            .build(&request(hash, 2), decoder, &NeverCancelled)
            .expect("build");
        let mut tampered = artifact.clone();
        tampered.byte_length += 1;
        assert_eq!(
            cache
                .read_level(&tampered, 0, 0, 1)
                .expect_err("tamper")
                .code,
            ErrorCode::IntegrityFailure
        );
        assert_eq!(
            cache
                .read_level(&artifact, 0, 0, 0)
                .expect_err("zero range")
                .code,
            ErrorCode::InvalidSchema
        );
        assert!(
            cache
                .object_path(artifact.content_hash)
                .ends_with(hex_name(artifact.content_hash))
        );
        drop(cache);
        fs::remove_dir_all(root).expect("cleanup");
    }
}
