use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const FILE_MAGIC: [u8; 8] = *b"UBPK\x00\xDA\x1A\x0A";
const CHUNK_MAGIC: [u8; 4] = *b"PKCK";
const FOOTER_MAGIC: [u8; 8] = *b"UBPKEND\x0A";

const FORMAT_MAJOR_CURRENT: u16 = 1;
const FORMAT_MINOR_CURRENT: u16 = 2;

const HEADER_BYTE_LEN: usize = 96;
const CHUNK_HEADER_BYTE_LEN: usize = 40;
const FOOTER_BYTE_LEN: usize = 24;

const MAX_CHANNEL_COUNT: u16 = 64;
const MAX_FRAMES_PER_CHUNK: u32 = 1_048_576;
const MAX_CHUNKS_PER_FILE: u32 = 65_536;

const FLAG_HAS_RMS: u32 = 1 << 0;
const FLAG_MULTI_LOD: u32 = 1 << 1;
const FLAG_EXTENDED_FINGERPRINT: u32 = 1 << 2;
const FLAG_STRICT_MONOTONIC_TIME: u32 = 1 << 3;
const KNOWN_FLAGS_MASK: u32 =
    FLAG_HAS_RMS | FLAG_MULTI_LOD | FLAG_EXTENDED_FINGERPRINT | FLAG_STRICT_MONOTONIC_TIME;

const CRC32_POLY_REFLECTED: u32 = 0xEDB8_8320;
const FNV1A_64_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

pub fn file_magic_bytes() -> [u8; 8] {
    FILE_MAGIC
}

pub fn chunk_magic_bytes() -> [u8; 4] {
    CHUNK_MAGIC
}

pub fn footer_magic_bytes() -> [u8; 8] {
    FOOTER_MAGIC
}

pub fn current_format_version() -> FormatVersion {
    FormatVersion {
        major: FORMAT_MAJOR_CURRENT,
        minor: FORMAT_MINOR_CURRENT,
    }
}

pub fn compute_crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= u32::from(byte);
        let mut bit = 0;
        while bit < 8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ CRC32_POLY_REFLECTED;
            } else {
                crc >>= 1;
            }
            bit += 1;
        }
    }
    !crc
}

pub fn compute_fnv1a64(data: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET;
    for &byte in data {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Endianness {
    Little,
    Big,
}

impl Endianness {
    pub fn wire_tag(self) -> u8 {
        match self {
            Self::Little => 1,
            Self::Big => 2,
        }
    }

    pub fn from_wire_tag(tag: u8) -> Result<Self, PeakCacheCodecError> {
        match tag {
            1 => Ok(Self::Little),
            2 => Ok(Self::Big),
            other => Err(PeakCacheCodecError::InvalidEndiannessTag { tag: other }),
        }
    }

    pub fn bom_bytes(self) -> [u8; 2] {
        match self {
            Self::Little => [0xFF, 0xFE],
            Self::Big => [0xFE, 0xFF],
        }
    }

    fn write_u16(self, out: &mut Vec<u8>, value: u16) {
        let bytes = match self {
            Self::Little => value.to_le_bytes(),
            Self::Big => value.to_be_bytes(),
        };
        out.extend_from_slice(&bytes);
    }

    fn write_u32(self, out: &mut Vec<u8>, value: u32) {
        let bytes = match self {
            Self::Little => value.to_le_bytes(),
            Self::Big => value.to_be_bytes(),
        };
        out.extend_from_slice(&bytes);
    }

    fn write_u64(self, out: &mut Vec<u8>, value: u64) {
        let bytes = match self {
            Self::Little => value.to_le_bytes(),
            Self::Big => value.to_be_bytes(),
        };
        out.extend_from_slice(&bytes);
    }

    fn write_i64(self, out: &mut Vec<u8>, value: i64) {
        let bytes = match self {
            Self::Little => value.to_le_bytes(),
            Self::Big => value.to_be_bytes(),
        };
        out.extend_from_slice(&bytes);
    }

    fn write_i16(self, out: &mut Vec<u8>, value: i16) {
        let bytes = match self {
            Self::Little => value.to_le_bytes(),
            Self::Big => value.to_be_bytes(),
        };
        out.extend_from_slice(&bytes);
    }

    fn write_f32(self, out: &mut Vec<u8>, value: f32) {
        let bytes = match self {
            Self::Little => value.to_le_bytes(),
            Self::Big => value.to_be_bytes(),
        };
        out.extend_from_slice(&bytes);
    }

    fn read_u16(self, bytes: [u8; 2]) -> u16 {
        match self {
            Self::Little => u16::from_le_bytes(bytes),
            Self::Big => u16::from_be_bytes(bytes),
        }
    }

    fn read_u32(self, bytes: [u8; 4]) -> u32 {
        match self {
            Self::Little => u32::from_le_bytes(bytes),
            Self::Big => u32::from_be_bytes(bytes),
        }
    }

    fn read_u64(self, bytes: [u8; 8]) -> u64 {
        match self {
            Self::Little => u64::from_le_bytes(bytes),
            Self::Big => u64::from_be_bytes(bytes),
        }
    }

    fn read_i64(self, bytes: [u8; 8]) -> i64 {
        match self {
            Self::Little => i64::from_le_bytes(bytes),
            Self::Big => i64::from_be_bytes(bytes),
        }
    }

    fn read_i16(self, bytes: [u8; 2]) -> i16 {
        match self {
            Self::Little => i16::from_le_bytes(bytes),
            Self::Big => i16::from_be_bytes(bytes),
        }
    }

    fn read_f32(self, bytes: [u8; 4]) -> f32 {
        match self {
            Self::Little => f32::from_le_bytes(bytes),
            Self::Big => f32::from_be_bytes(bytes),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct FormatVersion {
    pub major: u16,
    pub minor: u16,
}

impl FormatVersion {
    pub fn new(major: u16, minor: u16) -> Self {
        Self { major, minor }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VersionCompatibility {
    ExactMatch,
    BackwardCompatibleMinor,
    ForwardCompatibleMinor,
    IncompatibleMajor,
    BelowMinimumSupported,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct VersionPolicy {
    pub reader_version: FormatVersion,
    pub min_supported_minor: u16,
    pub allow_newer_minor: bool,
}

impl VersionPolicy {
    pub fn strict_current() -> Self {
        Self {
            reader_version: current_format_version(),
            min_supported_minor: 0,
            allow_newer_minor: false,
        }
    }

    pub fn forward_tolerant_current() -> Self {
        Self {
            reader_version: current_format_version(),
            min_supported_minor: 0,
            allow_newer_minor: true,
        }
    }

    pub fn evaluate(self, found: FormatVersion) -> VersionCompatibility {
        if found.major != self.reader_version.major {
            return VersionCompatibility::IncompatibleMajor;
        }
        if found.minor < self.min_supported_minor {
            return VersionCompatibility::BelowMinimumSupported;
        }
        if found.minor == self.reader_version.minor {
            return VersionCompatibility::ExactMatch;
        }
        if found.minor < self.reader_version.minor {
            return VersionCompatibility::BackwardCompatibleMinor;
        }
        if self.allow_newer_minor {
            VersionCompatibility::ForwardCompatibleMinor
        } else {
            VersionCompatibility::IncompatibleMajor
        }
    }

    pub fn validate(
        self,
        found: FormatVersion,
    ) -> Result<VersionCompatibility, PeakCacheCodecError> {
        let verdict = self.evaluate(found);
        match verdict {
            VersionCompatibility::ExactMatch
            | VersionCompatibility::BackwardCompatibleMinor
            | VersionCompatibility::ForwardCompatibleMinor => Ok(verdict),
            VersionCompatibility::IncompatibleMajor => {
                Err(PeakCacheCodecError::UnsupportedVersion {
                    found,
                    supported: self.reader_version,
                })
            }
            VersionCompatibility::BelowMinimumSupported => {
                Err(PeakCacheCodecError::VersionBelowMinimum {
                    found,
                    min_minor: self.min_supported_minor,
                })
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct HeaderFlags {
    bits: u32,
}

impl HeaderFlags {
    pub fn empty() -> Self {
        Self { bits: 0 }
    }

    pub fn standard_multi_lod() -> Self {
        Self {
            bits: FLAG_HAS_RMS | FLAG_MULTI_LOD | FLAG_EXTENDED_FINGERPRINT,
        }
    }

    pub fn from_bits_checked(bits: u32) -> Result<Self, PeakCacheCodecError> {
        let unknown = bits & !KNOWN_FLAGS_MASK;
        if unknown != 0 {
            return Err(PeakCacheCodecError::UnknownHeaderFlags {
                unknown_bits: unknown,
            });
        }
        Ok(Self { bits })
    }

    pub fn bits(self) -> u32 {
        self.bits
    }

    pub fn with_rms(self) -> Self {
        Self {
            bits: self.bits | FLAG_HAS_RMS,
        }
    }

    pub fn with_multi_lod(self) -> Self {
        Self {
            bits: self.bits | FLAG_MULTI_LOD,
        }
    }

    pub fn with_extended_fingerprint(self) -> Self {
        Self {
            bits: self.bits | FLAG_EXTENDED_FINGERPRINT,
        }
    }

    pub fn with_strict_monotonic_time(self) -> Self {
        Self {
            bits: self.bits | FLAG_STRICT_MONOTONIC_TIME,
        }
    }

    pub fn has_rms(self) -> bool {
        (self.bits & FLAG_HAS_RMS) != 0
    }

    pub fn has_multi_lod(self) -> bool {
        (self.bits & FLAG_MULTI_LOD) != 0
    }

    pub fn has_extended_fingerprint(self) -> bool {
        (self.bits & FLAG_EXTENDED_FINGERPRINT) != 0
    }

    pub fn has_strict_monotonic_time(self) -> bool {
        (self.bits & FLAG_STRICT_MONOTONIC_TIME) != 0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum QuantizationFormat {
    Int8Compact,
    Int16Symmetric,
    Float32Full,
}

impl QuantizationFormat {
    pub fn wire_tag(self) -> u8 {
        match self {
            Self::Int8Compact => 1,
            Self::Int16Symmetric => 2,
            Self::Float32Full => 3,
        }
    }

    pub fn from_wire_tag(tag: u8) -> Result<Self, PeakCacheCodecError> {
        match tag {
            1 => Ok(Self::Int8Compact),
            2 => Ok(Self::Int16Symmetric),
            3 => Ok(Self::Float32Full),
            other => Err(PeakCacheCodecError::InvalidQuantizationTag { tag: other }),
        }
    }

    pub fn bytes_per_frame(self) -> usize {
        match self {
            Self::Int8Compact => 3,
            Self::Int16Symmetric => 6,
            Self::Float32Full => 12,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PeakFrame {
    pub min_sample: f32,
    pub max_sample: f32,
    pub rms: f32,
}

impl PeakFrame {
    pub fn new(min_sample: f32, max_sample: f32, rms: f32) -> Result<Self, PeakCacheCodecError> {
        if !min_sample.is_finite() || !max_sample.is_finite() || !rms.is_finite() {
            return Err(PeakCacheCodecError::NonFiniteSampleValue);
        }
        if min_sample > max_sample {
            return Err(PeakCacheCodecError::InvertedPeakBounds {
                min_sample,
                max_sample,
            });
        }
        if rms < 0.0 {
            return Err(PeakCacheCodecError::NegativeRmsValue { rms });
        }
        Ok(Self {
            min_sample,
            max_sample,
            rms,
        })
    }

    pub fn silence() -> Self {
        Self {
            min_sample: 0.0,
            max_sample: 0.0,
            rms: 0.0,
        }
    }

    pub fn from_samples(samples: &[f32]) -> Result<Self, PeakCacheCodecError> {
        if samples.is_empty() {
            return Ok(Self::silence());
        }
        let mut min_val = f32::INFINITY;
        let mut max_val = f32::NEG_INFINITY;
        let mut sum_sq: f64 = 0.0;
        for &s in samples {
            if !s.is_finite() {
                return Err(PeakCacheCodecError::NonFiniteSampleValue);
            }
            if s < min_val {
                min_val = s;
            }
            if s > max_val {
                max_val = s;
            }
            let sd = f64::from(s);
            sum_sq += sd * sd;
        }
        let rms = (sum_sq / (samples.len() as f64)).sqrt() as f32;
        Self::new(min_val, max_val, rms)
    }

    pub fn merge(self, other: Self) -> Self {
        let min_sample = if self.min_sample < other.min_sample {
            self.min_sample
        } else {
            other.min_sample
        };
        let max_sample = if self.max_sample > other.max_sample {
            self.max_sample
        } else {
            other.max_sample
        };
        let a = f64::from(self.rms);
        let b = f64::from(other.rms);
        let rms = ((a * a + b * b) * 0.5).sqrt() as f32;
        Self {
            min_sample,
            max_sample,
            rms,
        }
    }
}

pub fn downsample_peak_frames(
    frames: &[PeakFrame],
    factor: usize,
) -> Result<Vec<PeakFrame>, PeakCacheCodecError> {
    if factor == 0 {
        return Err(PeakCacheCodecError::InvalidDownsampleFactor { factor });
    }
    if frames.is_empty() {
        return Ok(Vec::new());
    }
    if factor == 1 {
        return Ok(frames.to_vec());
    }
    let mut out = Vec::with_capacity(frames.len().div_ceil(factor));
    let mut idx = 0;
    while idx < frames.len() {
        let end = (idx + factor).min(frames.len());
        let slice = &frames[idx..end];
        let mut min_val = slice[0].min_sample;
        let mut max_val = slice[0].max_sample;
        let mut sum_sq: f64 = 0.0;
        for frame in slice {
            if frame.min_sample < min_val {
                min_val = frame.min_sample;
            }
            if frame.max_sample > max_val {
                max_val = frame.max_sample;
            }
            let r = f64::from(frame.rms);
            sum_sq += r * r;
        }
        let rms = (sum_sq / (slice.len() as f64)).sqrt() as f32;
        out.push(PeakFrame {
            min_sample: min_val,
            max_sample: max_val,
            rms,
        });
        idx = end;
    }
    Ok(out)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SourceFileBinding {
    pub file_size_bytes: u64,
    pub modified_unix_ns: i64,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub total_source_frames: u64,
    pub head_tail_fnv1a64: u64,
    pub content_crc32: u32,
    pub source_key_fnv1a64: u64,
}

impl SourceFileBinding {
    pub fn validate(&self) -> Result<(), PeakCacheCodecError> {
        if self.sample_rate_hz == 0 {
            return Err(PeakCacheCodecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.channel_count == 0 || self.channel_count > MAX_CHANNEL_COUNT {
            return Err(PeakCacheCodecError::InvalidChannelCount {
                channel_count: self.channel_count,
                max_channels: MAX_CHANNEL_COUNT,
            });
        }
        Ok(())
    }

    pub fn compute_partial_fingerprint(head_bytes: &[u8], tail_bytes: &[u8]) -> (u64, u32) {
        let mut combined = Vec::with_capacity(head_bytes.len() + tail_bytes.len() + 8);
        combined.extend_from_slice(&(head_bytes.len() as u32).to_le_bytes());
        combined.extend_from_slice(head_bytes);
        combined.extend_from_slice(&(tail_bytes.len() as u32).to_le_bytes());
        combined.extend_from_slice(tail_bytes);
        (compute_fnv1a64(&combined), compute_crc32(&combined))
    }

    pub fn hash_source_key(normalized_key: &str) -> u64 {
        compute_fnv1a64(normalized_key.as_bytes())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct InvalidationPolicy {
    pub timestamp_tolerance_ns: u64,
    pub allow_timestamp_drift_if_fingerprint_matches: bool,
    pub require_source_key_match: bool,
    pub require_content_crc_match: bool,
}

impl InvalidationPolicy {
    pub fn strict() -> Self {
        Self {
            timestamp_tolerance_ns: 0,
            allow_timestamp_drift_if_fingerprint_matches: false,
            require_source_key_match: true,
            require_content_crc_match: true,
        }
    }

    pub fn filesystem_tolerant() -> Self {
        Self {
            timestamp_tolerance_ns: 2_000_000_000,
            allow_timestamp_drift_if_fingerprint_matches: true,
            require_source_key_match: false,
            require_content_crc_match: true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum InvalidationReason {
    FileSizeMismatch,
    TimestampDriftExceeded,
    FingerprintMismatch,
    ContentCrcMismatch,
    SampleRateMismatch,
    ChannelCountMismatch,
    TotalFramesMismatch,
    SourceKeyMismatch,
}

impl InvalidationReason {
    pub fn description_zh(self) -> &'static str {
        match self {
            Self::FileSizeMismatch => "源文件字节大小不一致",
            Self::TimestampDriftExceeded => "源文件修改时间戳超出允许容差",
            Self::FingerprintMismatch => "源文件首尾内容指纹不匹配",
            Self::ContentCrcMismatch => "源文件摘要校验和不一致",
            Self::SampleRateMismatch => "源音频采样率不一致",
            Self::ChannelCountMismatch => "源音频声道数不一致",
            Self::TotalFramesMismatch => "源音频总采样帧数不一致",
            Self::SourceKeyMismatch => "源文件路径键哈希不一致",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum InvalidationVerdict {
    Valid,
    ValidWithTimestampDrift {
        delta_ns: u64,
    },
    Stale {
        reasons: BTreeSet<InvalidationReason>,
    },
}

impl InvalidationVerdict {
    pub fn is_usable(&self) -> bool {
        matches!(self, Self::Valid | Self::ValidWithTimestampDrift { .. })
    }
}

pub fn evaluate_source_binding(
    cached: &SourceFileBinding,
    current: &SourceFileBinding,
    policy: InvalidationPolicy,
) -> InvalidationVerdict {
    let mut reasons = BTreeSet::new();

    if cached.file_size_bytes != current.file_size_bytes {
        reasons.insert(InvalidationReason::FileSizeMismatch);
    }
    if cached.sample_rate_hz != current.sample_rate_hz {
        reasons.insert(InvalidationReason::SampleRateMismatch);
    }
    if cached.channel_count != current.channel_count {
        reasons.insert(InvalidationReason::ChannelCountMismatch);
    }
    if cached.total_source_frames != current.total_source_frames {
        reasons.insert(InvalidationReason::TotalFramesMismatch);
    }
    if cached.head_tail_fnv1a64 != current.head_tail_fnv1a64 {
        reasons.insert(InvalidationReason::FingerprintMismatch);
    }
    if policy.require_content_crc_match && cached.content_crc32 != current.content_crc32 {
        reasons.insert(InvalidationReason::ContentCrcMismatch);
    }
    if policy.require_source_key_match && cached.source_key_fnv1a64 != current.source_key_fnv1a64 {
        reasons.insert(InvalidationReason::SourceKeyMismatch);
    }

    let delta_ns = cached.modified_unix_ns.abs_diff(current.modified_unix_ns);
    let ts_exceeded = delta_ns > policy.timestamp_tolerance_ns;

    if ts_exceeded {
        let fingerprint_intact = reasons.is_empty();
        if !(policy.allow_timestamp_drift_if_fingerprint_matches && fingerprint_intact) {
            reasons.insert(InvalidationReason::TimestampDriftExceeded);
        }
    }

    if !reasons.is_empty() {
        return InvalidationVerdict::Stale { reasons };
    }
    if delta_ns > 0 {
        return InvalidationVerdict::ValidWithTimestampDrift { delta_ns };
    }
    InvalidationVerdict::Valid
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PeakCacheHeader {
    pub version: FormatVersion,
    pub endianness: Endianness,
    pub flags: HeaderFlags,
    pub default_quantization: QuantizationFormat,
    pub chunk_count: u32,
    pub source_binding: SourceFileBinding,
}

#[derive(Clone, PartialEq, Debug)]
pub struct PeakChunk {
    pub lod_samples_per_peak: u32,
    pub channel_index: u16,
    pub frame_start_index: u64,
    pub quantization: QuantizationFormat,
    pub frames: Vec<PeakFrame>,
}

impl PeakChunk {
    pub fn validate(&self, channel_count: u16) -> Result<(), PeakCacheCodecError> {
        if self.lod_samples_per_peak == 0 {
            return Err(PeakCacheCodecError::InvalidLodResolution {
                samples_per_peak: self.lod_samples_per_peak,
            });
        }
        if self.channel_index >= channel_count {
            return Err(PeakCacheCodecError::ChannelIndexOutOfRange {
                channel_index: self.channel_index,
                channel_count,
            });
        }
        if self.frames.len() > MAX_FRAMES_PER_CHUNK as usize {
            return Err(PeakCacheCodecError::ChunkFrameCountExceeded {
                frame_count: self.frames.len(),
                max_frames: MAX_FRAMES_PER_CHUNK,
            });
        }
        for frame in &self.frames {
            let _ = PeakFrame::new(frame.min_sample, frame.max_sample, frame.rms)?;
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct PeakCacheDocument {
    pub version: FormatVersion,
    pub endianness: Endianness,
    pub flags: HeaderFlags,
    pub default_quantization: QuantizationFormat,
    pub source_binding: SourceFileBinding,
    pub chunks: Vec<PeakChunk>,
}

impl PeakCacheDocument {
    pub fn index_by_lod_and_channel(&self) -> BTreeMap<(u32, u16), Vec<usize>> {
        let mut index: BTreeMap<(u32, u16), Vec<usize>> = BTreeMap::new();
        for (idx, chunk) in self.chunks.iter().enumerate() {
            index
                .entry((chunk.lod_samples_per_peak, chunk.channel_index))
                .or_default()
                .push(idx);
        }
        index
    }

    pub fn validate(&self) -> Result<(), PeakCacheCodecError> {
        self.source_binding.validate()?;
        if self.chunks.len() > MAX_CHUNKS_PER_FILE as usize {
            return Err(PeakCacheCodecError::ChunkCountExceeded {
                chunk_count: self.chunks.len(),
                max_chunks: MAX_CHUNKS_PER_FILE,
            });
        }
        for chunk in &self.chunks {
            chunk.validate(self.source_binding.channel_count)?;
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CorruptedChunkReport {
    pub chunk_index: usize,
    pub byte_offset: usize,
    pub reason: String,
}

#[derive(Clone, PartialEq, Debug)]
pub struct RecoveryDecodeResult {
    pub document: PeakCacheDocument,
    pub version_compatibility: VersionCompatibility,
    pub corrupted_chunks: BTreeMap<usize, CorruptedChunkReport>,
    pub footer_verified: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub enum PeakCacheCodecError {
    TruncatedBuffer {
        needed: usize,
        available: usize,
    },
    TrailingBytesDetected {
        extra_bytes: usize,
    },
    InvalidFileMagic {
        found: [u8; 8],
    },
    InvalidEndiannessTag {
        tag: u8,
    },
    EndiannessBomMismatch {
        declared: Endianness,
        bom: [u8; 2],
    },
    UnsupportedVersion {
        found: FormatVersion,
        supported: FormatVersion,
    },
    VersionBelowMinimum {
        found: FormatVersion,
        min_minor: u16,
    },
    UnknownHeaderFlags {
        unknown_bits: u32,
    },
    InvalidQuantizationTag {
        tag: u8,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidChannelCount {
        channel_count: u16,
        max_channels: u16,
    },
    ChannelIndexOutOfRange {
        channel_index: u16,
        channel_count: u16,
    },
    InvalidLodResolution {
        samples_per_peak: u32,
    },
    ChunkCountExceeded {
        chunk_count: usize,
        max_chunks: u32,
    },
    ChunkFrameCountExceeded {
        frame_count: usize,
        max_frames: u32,
    },
    HeaderChecksumMismatch {
        target_crc32: u32,
        actual_crc32: u32,
        target_fnv1a64: u64,
        actual_fnv1a64: u64,
    },
    InvalidChunkMagic {
        chunk_index: usize,
        found: [u8; 4],
    },
    ChunkPayloadLengthMismatch {
        chunk_index: usize,
        declared_bytes: usize,
        required_bytes: usize,
    },
    ChunkChecksumMismatch {
        chunk_index: usize,
        target_crc32: u32,
        actual_crc32: u32,
        target_fnv1a64: u64,
        actual_fnv1a64: u64,
    },
    InvalidFooterMagic {
        found: [u8; 8],
    },
    FooterChunkCountMismatch {
        header_chunks: u32,
        footer_chunks: u32,
    },
    FooterChecksumMismatch {
        target_crc32: u32,
        actual_crc32: u32,
        target_fnv1a64: u64,
        actual_fnv1a64: u64,
    },
    NonFiniteSampleValue,
    InvertedPeakBounds {
        min_sample: f32,
        max_sample: f32,
    },
    NegativeRmsValue {
        rms: f32,
    },
    InvalidDownsampleFactor {
        factor: usize,
    },
}

impl fmt::Display for PeakCacheCodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedBuffer { needed, available } => {
                write!(
                    f,
                    "峰值缓存数据截断：至少需要 {} 字节，当前仅剩 {} 字节",
                    needed, available
                )
            }
            Self::TrailingBytesDetected { extra_bytes } => {
                write!(f, "峰值缓存文件尾后存在 {} 字节未消费冗余数据", extra_bytes)
            }
            Self::InvalidFileMagic { found } => {
                write!(f, "峰值缓存文件头魔数无效：实际字节为 {:02X?}", found)
            }
            Self::InvalidEndiannessTag { tag } => {
                write!(f, "峰值缓存端序标记无效：不支持的值 {}", tag)
            }
            Self::EndiannessBomMismatch { declared, bom } => {
                write!(
                    f,
                    "峰值缓存字节序标记与声明端序 {:?} 不一致：实际 BOM 为 {:02X?}",
                    declared, bom
                )
            }
            Self::UnsupportedVersion { found, supported } => {
                write!(
                    f,
                    "峰值缓存格式版本不兼容：文件版本 {}.{}，当前解码器支持 {}.{}",
                    found.major, found.minor, supported.major, supported.minor
                )
            }
            Self::VersionBelowMinimum { found, min_minor } => {
                write!(
                    f,
                    "峰值缓存格式次版本过低：文件版本 {}.{} 低于最低要求次版本 {}",
                    found.major, found.minor, min_minor
                )
            }
            Self::UnknownHeaderFlags { unknown_bits } => {
                write!(f, "峰值缓存头包含未识别的标志位：0x{:08X}", unknown_bits)
            }
            Self::InvalidQuantizationTag { tag } => {
                write!(f, "峰值缓存量化格式编码无效：不支持的值 {}", tag)
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "源音频采样率无效：{} Hz", sample_rate_hz)
            }
            Self::InvalidChannelCount {
                channel_count,
                max_channels,
            } => {
                write!(
                    f,
                    "源音频声道数无效：{}（允许范围 1..={}）",
                    channel_count, max_channels
                )
            }
            Self::ChannelIndexOutOfRange {
                channel_index,
                channel_count,
            } => {
                write!(
                    f,
                    "峰值块声道索引越界：索引 {} 超出总声道数 {}",
                    channel_index, channel_count
                )
            }
            Self::InvalidLodResolution { samples_per_peak } => {
                write!(
                    f,
                    "峰值层每帧采样跨度无效：{}（必须大于 0）",
                    samples_per_peak
                )
            }
            Self::ChunkCountExceeded {
                chunk_count,
                max_chunks,
            } => {
                write!(
                    f,
                    "峰值块总数超出上限：当前 {} 块，上限 {} 块",
                    chunk_count, max_chunks
                )
            }
            Self::ChunkFrameCountExceeded {
                frame_count,
                max_frames,
            } => {
                write!(
                    f,
                    "单个峰值块帧数超出上限：当前 {} 帧，上限 {} 帧",
                    frame_count, max_frames
                )
            }
            Self::HeaderChecksumMismatch {
                target_crc32,
                actual_crc32,
                target_fnv1a64,
                actual_fnv1a64,
            } => {
                write!(
                    f,
                    "峰值缓存文件头校验失败：CRC32 声明 0x{:08X} 实算 0x{:08X}，FNV1a64 声明 0x{:016X} 实算 0x{:016X}",
                    target_crc32, actual_crc32, target_fnv1a64, actual_fnv1a64
                )
            }
            Self::InvalidChunkMagic { chunk_index, found } => {
                write!(
                    f,
                    "第 {} 个峰值块魔数无效：实际字节为 {:02X?}",
                    chunk_index, found
                )
            }
            Self::ChunkPayloadLengthMismatch {
                chunk_index,
                declared_bytes,
                required_bytes,
            } => {
                write!(
                    f,
                    "第 {} 个峰值块负载长度与帧数不匹配：声明 {} 字节，计算需要 {} 字节",
                    chunk_index, declared_bytes, required_bytes
                )
            }
            Self::ChunkChecksumMismatch {
                chunk_index,
                target_crc32,
                actual_crc32,
                target_fnv1a64,
                actual_fnv1a64,
            } => {
                write!(
                    f,
                    "第 {} 个峰值块数据损坏：CRC32 声明 0x{:08X} 实算 0x{:08X}，FNV1a64 声明 0x{:016X} 实算 0x{:016X}",
                    chunk_index, target_crc32, actual_crc32, target_fnv1a64, actual_fnv1a64
                )
            }
            Self::InvalidFooterMagic { found } => {
                write!(f, "峰值缓存文件尾魔数无效：实际字节为 {:02X?}", found)
            }
            Self::FooterChunkCountMismatch {
                header_chunks,
                footer_chunks,
            } => {
                write!(
                    f,
                    "峰值缓存文件尾块数不一致：头声明 {} 块，尾记录 {} 块",
                    header_chunks, footer_chunks
                )
            }
            Self::FooterChecksumMismatch {
                target_crc32,
                actual_crc32,
                target_fnv1a64,
                actual_fnv1a64,
            } => {
                write!(
                    f,
                    "峰值缓存全局文件尾校验失败：CRC32 声明 0x{:08X} 实算 0x{:08X}，FNV1a64 声明 0x{:016X} 实算 0x{:016X}",
                    target_crc32, actual_crc32, target_fnv1a64, actual_fnv1a64
                )
            }
            Self::NonFiniteSampleValue => {
                write!(f, "峰值帧包含非有限浮点数（NaN 或无穷大）")
            }
            Self::InvertedPeakBounds {
                min_sample,
                max_sample,
            } => {
                write!(
                    f,
                    "峰值帧上下界倒置：最小值 {} 大于最大值 {}",
                    min_sample, max_sample
                )
            }
            Self::NegativeRmsValue { rms } => {
                write!(f, "峰值帧均方根值不能为负数：{}", rms)
            }
            Self::InvalidDownsampleFactor { factor } => {
                write!(f, "降采样倍率无效：{}（必须大于 0）", factor)
            }
        }
    }
}

impl std::error::Error for PeakCacheCodecError {}

fn quantize_signed_i8(sample: f32) -> i8 {
    let clamped = sample.clamp(-1.0, 1.0);
    (clamped * 127.0).round() as i8
}

fn dequantize_signed_i8(code: i8) -> f32 {
    if code == i8::MIN {
        return -1.0;
    }
    f32::from(code) / 127.0
}

fn quantize_unsigned_u8(rms: f32) -> u8 {
    let clamped = rms.clamp(0.0, 1.0);
    (clamped * 255.0).round() as u8
}

fn dequantize_unsigned_u8(code: u8) -> f32 {
    f32::from(code) / 255.0
}

fn quantize_signed_i16(sample: f32) -> i16 {
    let clamped = sample.clamp(-1.0, 1.0);
    (clamped * 32767.0).round() as i16
}

fn dequantize_signed_i16(code: i16) -> f32 {
    if code == i16::MIN {
        return -1.0;
    }
    f32::from(code) / 32767.0
}

fn quantize_unsigned_u16(rms: f32) -> u16 {
    let clamped = rms.clamp(0.0, 1.0);
    (clamped * 65535.0).round() as u16
}

fn dequantize_unsigned_u16(code: u16) -> f32 {
    f32::from(code) / 65535.0
}

pub fn encode_peak_frames(
    frames: &[PeakFrame],
    quantization: QuantizationFormat,
    endianness: Endianness,
) -> Result<Vec<u8>, PeakCacheCodecError> {
    let mut out = Vec::with_capacity(frames.len() * quantization.bytes_per_frame());
    for frame in frames {
        let valid = PeakFrame::new(frame.min_sample, frame.max_sample, frame.rms)?;
        match quantization {
            QuantizationFormat::Int8Compact => {
                out.push(quantize_signed_i8(valid.min_sample) as u8);
                out.push(quantize_signed_i8(valid.max_sample) as u8);
                out.push(quantize_unsigned_u8(valid.rms));
            }
            QuantizationFormat::Int16Symmetric => {
                endianness.write_i16(&mut out, quantize_signed_i16(valid.min_sample));
                endianness.write_i16(&mut out, quantize_signed_i16(valid.max_sample));
                endianness.write_u16(&mut out, quantize_unsigned_u16(valid.rms));
            }
            QuantizationFormat::Float32Full => {
                endianness.write_f32(&mut out, valid.min_sample);
                endianness.write_f32(&mut out, valid.max_sample);
                endianness.write_f32(&mut out, valid.rms);
            }
        }
    }
    Ok(out)
}

pub fn decode_peak_frames(
    payload: &[u8],
    frame_count: usize,
    quantization: QuantizationFormat,
    endianness: Endianness,
) -> Result<Vec<PeakFrame>, PeakCacheCodecError> {
    let required = frame_count
        .checked_mul(quantization.bytes_per_frame())
        .ok_or(PeakCacheCodecError::ChunkFrameCountExceeded {
            frame_count,
            max_frames: MAX_FRAMES_PER_CHUNK,
        })?;
    if payload.len() < required {
        return Err(PeakCacheCodecError::TruncatedBuffer {
            needed: required,
            available: payload.len(),
        });
    }
    let mut frames = Vec::with_capacity(frame_count);
    let mut cursor = 0;
    for _ in 0..frame_count {
        let frame = match quantization {
            QuantizationFormat::Int8Compact => {
                let min_s = dequantize_signed_i8(payload[cursor] as i8);
                let max_s = dequantize_signed_i8(payload[cursor + 1] as i8);
                let rms = dequantize_unsigned_u8(payload[cursor + 2]);
                cursor += 3;
                PeakFrame::new(min_s, max_s, rms)?
            }
            QuantizationFormat::Int16Symmetric => {
                let min_raw = endianness.read_i16([payload[cursor], payload[cursor + 1]]);
                let max_raw = endianness.read_i16([payload[cursor + 2], payload[cursor + 3]]);
                let rms_raw = endianness.read_u16([payload[cursor + 4], payload[cursor + 5]]);
                cursor += 6;
                PeakFrame::new(
                    dequantize_signed_i16(min_raw),
                    dequantize_signed_i16(max_raw),
                    dequantize_unsigned_u16(rms_raw),
                )?
            }
            QuantizationFormat::Float32Full => {
                let min_s = endianness.read_f32([
                    payload[cursor],
                    payload[cursor + 1],
                    payload[cursor + 2],
                    payload[cursor + 3],
                ]);
                let max_s = endianness.read_f32([
                    payload[cursor + 4],
                    payload[cursor + 5],
                    payload[cursor + 6],
                    payload[cursor + 7],
                ]);
                let rms = endianness.read_f32([
                    payload[cursor + 8],
                    payload[cursor + 9],
                    payload[cursor + 10],
                    payload[cursor + 11],
                ]);
                cursor += 12;
                PeakFrame::new(min_s, max_s, rms)?
            }
        };
        frames.push(frame);
    }
    Ok(frames)
}

fn read_array<const N: usize>(buf: &[u8], offset: usize) -> Result<[u8; N], PeakCacheCodecError> {
    let end = offset
        .checked_add(N)
        .ok_or(PeakCacheCodecError::TruncatedBuffer {
            needed: usize::MAX,
            available: buf.len(),
        })?;
    if end > buf.len() {
        return Err(PeakCacheCodecError::TruncatedBuffer {
            needed: end,
            available: buf.len(),
        });
    }
    let mut arr = [0u8; N];
    arr.copy_from_slice(&buf[offset..end]);
    Ok(arr)
}

pub fn encode_peak_cache(doc: &PeakCacheDocument) -> Result<Vec<u8>, PeakCacheCodecError> {
    doc.validate()?;
    let endian = doc.endianness;
    let mut out = Vec::with_capacity(HEADER_BYTE_LEN + doc.chunks.len() * 64 + FOOTER_BYTE_LEN);

    out.extend_from_slice(&FILE_MAGIC);
    out.push(endian.wire_tag());
    out.push(doc.default_quantization.wire_tag());
    out.extend_from_slice(&endian.bom_bytes());
    endian.write_u16(&mut out, doc.version.major);
    endian.write_u16(&mut out, doc.version.minor);
    endian.write_u32(&mut out, doc.flags.bits());
    endian.write_u32(&mut out, doc.chunks.len() as u32);
    endian.write_u64(&mut out, doc.source_binding.file_size_bytes);
    endian.write_i64(&mut out, doc.source_binding.modified_unix_ns);
    endian.write_u32(&mut out, doc.source_binding.sample_rate_hz);
    endian.write_u16(&mut out, doc.source_binding.channel_count);
    endian.write_u16(&mut out, 0);
    endian.write_u64(&mut out, doc.source_binding.total_source_frames);
    endian.write_u64(&mut out, doc.source_binding.head_tail_fnv1a64);
    endian.write_u32(&mut out, doc.source_binding.content_crc32);
    endian.write_u32(&mut out, 0);
    endian.write_u64(&mut out, doc.source_binding.source_key_fnv1a64);

    let header_body_len = out.len();
    let header_crc = compute_crc32(&out[..header_body_len]);
    let header_fnv = compute_fnv1a64(&out[..header_body_len]);
    endian.write_u32(&mut out, header_crc);
    endian.write_u64(&mut out, header_fnv);
    endian.write_u32(&mut out, 0);

    let body_start = out.len();
    for chunk in &doc.chunks {
        let payload = encode_peak_frames(&chunk.frames, chunk.quantization, endian)?;
        let payload_crc = compute_crc32(&payload);
        let payload_fnv = compute_fnv1a64(&payload);

        out.extend_from_slice(&CHUNK_MAGIC);
        endian.write_u32(&mut out, chunk.lod_samples_per_peak);
        endian.write_u16(&mut out, chunk.channel_index);
        out.push(chunk.quantization.wire_tag());
        out.push(0);
        endian.write_u64(&mut out, chunk.frame_start_index);
        endian.write_u32(&mut out, chunk.frames.len() as u32);
        endian.write_u32(&mut out, payload.len() as u32);
        endian.write_u32(&mut out, payload_crc);
        endian.write_u64(&mut out, payload_fnv);
        out.extend_from_slice(&payload);
    }
    let body_end = out.len();

    let body_crc = compute_crc32(&out[body_start..body_end]);
    let body_fnv = compute_fnv1a64(&out[body_start..body_end]);

    out.extend_from_slice(&FOOTER_MAGIC);
    endian.write_u32(&mut out, doc.chunks.len() as u32);
    endian.write_u32(&mut out, body_crc);
    endian.write_u64(&mut out, body_fnv);

    Ok(out)
}

pub fn decode_peak_cache_header(
    bytes: &[u8],
    version_policy: VersionPolicy,
) -> Result<(PeakCacheHeader, VersionCompatibility), PeakCacheCodecError> {
    if bytes.len() < HEADER_BYTE_LEN {
        return Err(PeakCacheCodecError::TruncatedBuffer {
            needed: HEADER_BYTE_LEN,
            available: bytes.len(),
        });
    }
    let magic = read_array::<8>(bytes, 0)?;
    if magic != FILE_MAGIC {
        return Err(PeakCacheCodecError::InvalidFileMagic { found: magic });
    }
    let endian = Endianness::from_wire_tag(bytes[8])?;
    let default_quantization = QuantizationFormat::from_wire_tag(bytes[9])?;
    let bom = read_array::<2>(bytes, 10)?;
    if bom != endian.bom_bytes() {
        return Err(PeakCacheCodecError::EndiannessBomMismatch {
            declared: endian,
            bom,
        });
    }

    let header_body_end = HEADER_BYTE_LEN - 16;
    let target_crc = endian.read_u32(read_array::<4>(bytes, header_body_end)?);
    let target_fnv = endian.read_u64(read_array::<8>(bytes, header_body_end + 4)?);
    let actual_crc = compute_crc32(&bytes[..header_body_end]);
    let actual_fnv = compute_fnv1a64(&bytes[..header_body_end]);
    if target_crc != actual_crc || target_fnv != actual_fnv {
        return Err(PeakCacheCodecError::HeaderChecksumMismatch {
            target_crc32: target_crc,
            actual_crc32: actual_crc,
            target_fnv1a64: target_fnv,
            actual_fnv1a64: actual_fnv,
        });
    }

    let major = endian.read_u16(read_array::<2>(bytes, 12)?);
    let minor = endian.read_u16(read_array::<2>(bytes, 14)?);
    let version = FormatVersion::new(major, minor);
    let compat = version_policy.validate(version)?;

    let flags_bits = endian.read_u32(read_array::<4>(bytes, 16)?);
    let flags = HeaderFlags::from_bits_checked(flags_bits)?;
    let chunk_count = endian.read_u32(read_array::<4>(bytes, 20)?);
    if chunk_count > MAX_CHUNKS_PER_FILE {
        return Err(PeakCacheCodecError::ChunkCountExceeded {
            chunk_count: chunk_count as usize,
            max_chunks: MAX_CHUNKS_PER_FILE,
        });
    }

    let file_size_bytes = endian.read_u64(read_array::<8>(bytes, 24)?);
    let modified_unix_ns = endian.read_i64(read_array::<8>(bytes, 32)?);
    let sample_rate_hz = endian.read_u32(read_array::<4>(bytes, 40)?);
    let channel_count = endian.read_u16(read_array::<2>(bytes, 44)?);
    let total_source_frames = endian.read_u64(read_array::<8>(bytes, 48)?);
    let head_tail_fnv1a64 = endian.read_u64(read_array::<8>(bytes, 56)?);
    let content_crc32 = endian.read_u32(read_array::<4>(bytes, 64)?);
    let source_key_fnv1a64 = endian.read_u64(read_array::<8>(bytes, 72)?);

    let source_binding = SourceFileBinding {
        file_size_bytes,
        modified_unix_ns,
        sample_rate_hz,
        channel_count,
        total_source_frames,
        head_tail_fnv1a64,
        content_crc32,
        source_key_fnv1a64,
    };
    source_binding.validate()?;

    Ok((
        PeakCacheHeader {
            version,
            endianness: endian,
            flags,
            default_quantization,
            chunk_count,
            source_binding,
        },
        compat,
    ))
}

struct ParsedChunkHeader {
    lod_samples_per_peak: u32,
    channel_index: u16,
    quantization: QuantizationFormat,
    frame_start_index: u64,
    frame_count: u32,
    payload_len: usize,
    payload_crc32: u32,
    payload_fnv1a64: u64,
}

fn parse_chunk_header(
    bytes: &[u8],
    offset: usize,
    chunk_index: usize,
    endian: Endianness,
) -> Result<ParsedChunkHeader, PeakCacheCodecError> {
    if offset + CHUNK_HEADER_BYTE_LEN > bytes.len() {
        return Err(PeakCacheCodecError::TruncatedBuffer {
            needed: offset + CHUNK_HEADER_BYTE_LEN,
            available: bytes.len(),
        });
    }
    let magic = read_array::<4>(bytes, offset)?;
    if magic != CHUNK_MAGIC {
        return Err(PeakCacheCodecError::InvalidChunkMagic {
            chunk_index,
            found: magic,
        });
    }
    let lod_samples_per_peak = endian.read_u32(read_array::<4>(bytes, offset + 4)?);
    let channel_index = endian.read_u16(read_array::<2>(bytes, offset + 8)?);
    let quantization = QuantizationFormat::from_wire_tag(bytes[offset + 10])?;
    let frame_start_index = endian.read_u64(read_array::<8>(bytes, offset + 12)?);
    let frame_count = endian.read_u32(read_array::<4>(bytes, offset + 20)?);
    let payload_len = endian.read_u32(read_array::<4>(bytes, offset + 24)?) as usize;
    let payload_crc32 = endian.read_u32(read_array::<4>(bytes, offset + 28)?);
    let payload_fnv1a64 = endian.read_u64(read_array::<8>(bytes, offset + 32)?);

    Ok(ParsedChunkHeader {
        lod_samples_per_peak,
        channel_index,
        quantization,
        frame_start_index,
        frame_count,
        payload_len,
        payload_crc32,
        payload_fnv1a64,
    })
}

fn decode_single_chunk(
    bytes: &[u8],
    offset: usize,
    chunk_index: usize,
    endian: Endianness,
    channel_count: u16,
) -> Result<(PeakChunk, usize), PeakCacheCodecError> {
    let ch = parse_chunk_header(bytes, offset, chunk_index, endian)?;
    if ch.lod_samples_per_peak == 0 {
        return Err(PeakCacheCodecError::InvalidLodResolution {
            samples_per_peak: ch.lod_samples_per_peak,
        });
    }
    if ch.channel_index >= channel_count {
        return Err(PeakCacheCodecError::ChannelIndexOutOfRange {
            channel_index: ch.channel_index,
            channel_count,
        });
    }
    if ch.frame_count > MAX_FRAMES_PER_CHUNK {
        return Err(PeakCacheCodecError::ChunkFrameCountExceeded {
            frame_count: ch.frame_count as usize,
            max_frames: MAX_FRAMES_PER_CHUNK,
        });
    }
    let required_bytes = (ch.frame_count as usize)
        .checked_mul(ch.quantization.bytes_per_frame())
        .ok_or(PeakCacheCodecError::ChunkFrameCountExceeded {
            frame_count: ch.frame_count as usize,
            max_frames: MAX_FRAMES_PER_CHUNK,
        })?;
    if ch.payload_len != required_bytes {
        return Err(PeakCacheCodecError::ChunkPayloadLengthMismatch {
            chunk_index,
            declared_bytes: ch.payload_len,
            required_bytes,
        });
    }
    let payload_start = offset + CHUNK_HEADER_BYTE_LEN;
    let payload_end =
        payload_start
            .checked_add(ch.payload_len)
            .ok_or(PeakCacheCodecError::TruncatedBuffer {
                needed: usize::MAX,
                available: bytes.len(),
            })?;
    if payload_end > bytes.len() {
        return Err(PeakCacheCodecError::TruncatedBuffer {
            needed: payload_end,
            available: bytes.len(),
        });
    }
    let payload = &bytes[payload_start..payload_end];
    let actual_crc = compute_crc32(payload);
    let actual_fnv = compute_fnv1a64(payload);
    if actual_crc != ch.payload_crc32 || actual_fnv != ch.payload_fnv1a64 {
        return Err(PeakCacheCodecError::ChunkChecksumMismatch {
            chunk_index,
            target_crc32: ch.payload_crc32,
            actual_crc32: actual_crc,
            target_fnv1a64: ch.payload_fnv1a64,
            actual_fnv1a64: actual_fnv,
        });
    }
    let frames = decode_peak_frames(payload, ch.frame_count as usize, ch.quantization, endian)?;
    Ok((
        PeakChunk {
            lod_samples_per_peak: ch.lod_samples_per_peak,
            channel_index: ch.channel_index,
            frame_start_index: ch.frame_start_index,
            quantization: ch.quantization,
            frames,
        },
        payload_end,
    ))
}

fn verify_footer(
    bytes: &[u8],
    body_start: usize,
    footer_offset: usize,
    header_chunk_count: u32,
    endian: Endianness,
) -> Result<(), PeakCacheCodecError> {
    let footer_end =
        footer_offset
            .checked_add(FOOTER_BYTE_LEN)
            .ok_or(PeakCacheCodecError::TruncatedBuffer {
                needed: usize::MAX,
                available: bytes.len(),
            })?;
    if footer_end > bytes.len() {
        return Err(PeakCacheCodecError::TruncatedBuffer {
            needed: footer_end,
            available: bytes.len(),
        });
    }
    let magic = read_array::<8>(bytes, footer_offset)?;
    if magic != FOOTER_MAGIC {
        return Err(PeakCacheCodecError::InvalidFooterMagic { found: magic });
    }
    let footer_chunks = endian.read_u32(read_array::<4>(bytes, footer_offset + 8)?);
    if footer_chunks != header_chunk_count {
        return Err(PeakCacheCodecError::FooterChunkCountMismatch {
            header_chunks: header_chunk_count,
            footer_chunks,
        });
    }
    let target_crc = endian.read_u32(read_array::<4>(bytes, footer_offset + 12)?);
    let target_fnv = endian.read_u64(read_array::<8>(bytes, footer_offset + 16)?);
    let actual_crc = compute_crc32(&bytes[body_start..footer_offset]);
    let actual_fnv = compute_fnv1a64(&bytes[body_start..footer_offset]);
    if target_crc != actual_crc || target_fnv != actual_fnv {
        return Err(PeakCacheCodecError::FooterChecksumMismatch {
            target_crc32: target_crc,
            actual_crc32: actual_crc,
            target_fnv1a64: target_fnv,
            actual_fnv1a64: actual_fnv,
        });
    }
    if footer_end < bytes.len() {
        return Err(PeakCacheCodecError::TrailingBytesDetected {
            extra_bytes: bytes.len() - footer_end,
        });
    }
    Ok(())
}

pub fn decode_peak_cache(
    bytes: &[u8],
    version_policy: VersionPolicy,
) -> Result<(PeakCacheDocument, VersionCompatibility), PeakCacheCodecError> {
    let (header, compat) = decode_peak_cache_header(bytes, version_policy)?;
    let mut offset = HEADER_BYTE_LEN;
    let mut chunks = Vec::with_capacity(header.chunk_count as usize);

    for chunk_idx in 0..(header.chunk_count as usize) {
        let (chunk, next_offset) = decode_single_chunk(
            bytes,
            offset,
            chunk_idx,
            header.endianness,
            header.source_binding.channel_count,
        )?;
        chunks.push(chunk);
        offset = next_offset;
    }

    verify_footer(
        bytes,
        HEADER_BYTE_LEN,
        offset,
        header.chunk_count,
        header.endianness,
    )?;

    Ok((
        PeakCacheDocument {
            version: header.version,
            endianness: header.endianness,
            flags: header.flags,
            default_quantization: header.default_quantization,
            source_binding: header.source_binding,
            chunks,
        },
        compat,
    ))
}

pub fn decode_peak_cache_with_recovery(
    bytes: &[u8],
    version_policy: VersionPolicy,
) -> Result<RecoveryDecodeResult, PeakCacheCodecError> {
    let (header, compat) = decode_peak_cache_header(bytes, version_policy)?;
    let mut offset = HEADER_BYTE_LEN;
    let mut valid_chunks = Vec::new();
    let mut corrupted_chunks = BTreeMap::new();

    for chunk_idx in 0..(header.chunk_count as usize) {
        match decode_single_chunk(
            bytes,
            offset,
            chunk_idx,
            header.endianness,
            header.source_binding.channel_count,
        ) {
            Ok((chunk, next_offset)) => {
                valid_chunks.push(chunk);
                offset = next_offset;
            }
            Err(err) => {
                corrupted_chunks.insert(
                    chunk_idx,
                    CorruptedChunkReport {
                        chunk_index: chunk_idx,
                        byte_offset: offset,
                        reason: err.to_string(),
                    },
                );
                match parse_chunk_header(bytes, offset, chunk_idx, header.endianness) {
                    Ok(ch) => {
                        let candidate_next = offset
                            .saturating_add(CHUNK_HEADER_BYTE_LEN)
                            .saturating_add(ch.payload_len);
                        if candidate_next <= bytes.len() && candidate_next > offset {
                            offset = candidate_next;
                        } else {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        }
    }

    let footer_verified = verify_footer(
        bytes,
        HEADER_BYTE_LEN,
        offset,
        header.chunk_count,
        header.endianness,
    )
    .is_ok();

    Ok(RecoveryDecodeResult {
        document: PeakCacheDocument {
            version: header.version,
            endianness: header.endianness,
            flags: header.flags,
            default_quantization: header.default_quantization,
            source_binding: header.source_binding,
            chunks: valid_chunks,
        },
        version_compatibility: compat,
        corrupted_chunks,
        footer_verified,
    })
}

#[cfg(test)]
mod tests;
