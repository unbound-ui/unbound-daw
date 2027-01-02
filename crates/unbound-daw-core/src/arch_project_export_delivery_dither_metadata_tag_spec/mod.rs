use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeliveryBitDepth {
    Pcm16,
    Pcm24,
    Float32,
}

impl DeliveryBitDepth {
    pub fn bits(self) -> u8 {
        match self {
            Self::Pcm16 => 16,
            Self::Pcm24 => 24,
            Self::Float32 => 32,
        }
    }

    pub fn is_integer_pcm(self) -> bool {
        matches!(self, Self::Pcm16 | Self::Pcm24)
    }

    pub fn full_scale_steps(self) -> Option<f64> {
        match self {
            Self::Pcm16 => Some(32_767.0),
            Self::Pcm24 => Some(8_388_607.0),
            Self::Float32 => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Pcm16 => "16-bit PCM",
            Self::Pcm24 => "24-bit PCM",
            Self::Float32 => "32-bit Float",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DitherAlgorithm {
    None,
    Rpdf,
    Tpdf,
    NoiseShapedHighPass,
    NoiseShapedPsychoacoustic,
}

impl DitherAlgorithm {
    pub fn uses_prng(self) -> bool {
        !matches!(self, Self::None)
    }

    pub fn uses_noise_shaping(self) -> bool {
        matches!(
            self,
            Self::NoiseShapedHighPass | Self::NoiseShapedPsychoacoustic
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "无抖动",
            Self::Rpdf => "RPDF 矩形分布抖动",
            Self::Tpdf => "TPDF 三角分布抖动",
            Self::NoiseShapedHighPass => "高通噪声整形抖动",
            Self::NoiseShapedPsychoacoustic => "心理声学噪声整形抖动",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DitherStrengthMode {
    Subtle,
    Standard,
    Aggressive,
}

impl DitherStrengthMode {
    pub fn lsb_scale(self) -> f64 {
        match self {
            Self::Subtle => 0.75,
            Self::Standard => 1.0,
            Self::Aggressive => 1.25,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DitherConfig {
    pub algorithm: DitherAlgorithm,
    pub target_bit_depth: DeliveryBitDepth,
    pub strength: DitherStrengthMode,
    pub prng_seed: u64,
    pub anti_truncation_guard: bool,
    pub noise_shaping_order: u8,
}

impl DitherConfig {
    pub fn new(
        algorithm: DitherAlgorithm,
        target_bit_depth: DeliveryBitDepth,
        prng_seed: u64,
    ) -> Self {
        let noise_shaping_order = if algorithm.uses_noise_shaping() { 3 } else { 0 };
        Self {
            algorithm,
            target_bit_depth,
            strength: DitherStrengthMode::Standard,
            prng_seed,
            anti_truncation_guard: target_bit_depth.is_integer_pcm(),
            noise_shaping_order,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantizeResult {
    pub samples: Vec<f64>,
    pub clipped_count: usize,
    pub peak_abs: f64,
    pub rms_delta_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeliveryFormat {
    Wav,
    Bwf,
    Flac,
    Aiff,
    Mp3,
    Aac,
    OggVorbis,
}

impl DeliveryFormat {
    pub fn is_lossless(self) -> bool {
        matches!(self, Self::Wav | Self::Bwf | Self::Flac | Self::Aiff)
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Bwf => "wav",
            Self::Flac => "flac",
            Self::Aiff => "aiff",
            Self::Mp3 => "mp3",
            Self::Aac => "m4a",
            Self::OggVorbis => "ogg",
        }
    }

    pub fn mime_type(self) -> &'static str {
        match self {
            Self::Wav | Self::Bwf => "audio/wav",
            Self::Flac => "audio/flac",
            Self::Aiff => "audio/aiff",
            Self::Mp3 => "audio/mpeg",
            Self::Aac => "audio/mp4",
            Self::OggVorbis => "audio/ogg",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TagScheme {
    Id3v23,
    Id3v24,
    BextChunk,
    IxMl,
    RiffInfo,
    VorbisComment,
    Mp4Ilst,
}

impl TagScheme {
    pub fn max_text_bytes(self) -> usize {
        match self {
            Self::RiffInfo => 255,
            Self::BextChunk => 256,
            Self::IxMl => 65_536,
            Self::Id3v23 | Self::Id3v24 => 4_096,
            Self::VorbisComment => 16_384,
            Self::Mp4Ilst => 8_192,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Id3v23 => "ID3v2.3",
            Self::Id3v24 => "ID3v2.4",
            Self::BextChunk => "BWF bext",
            Self::IxMl => "iXML",
            Self::RiffInfo => "RIFF INFO",
            Self::VorbisComment => "Vorbis Comment",
            Self::Mp4Ilst => "MP4 ilst",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StandardTagKey {
    Title,
    Artist,
    Album,
    AlbumArtist,
    TrackNumber,
    DiscNumber,
    Year,
    Genre,
    Isrc,
    Upc,
    Composer,
    Bpm,
    KeySignature,
    Copyright,
    Originator,
    OriginatorReference,
    OriginationDate,
    OriginationTime,
    TimeReference,
    CodingHistory,
    ReplayGainTrack,
    ReplayGainAlbum,
    Comment,
    Custom,
}

impl StandardTagKey {
    pub fn canonical_name(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Artist => "artist",
            Self::Album => "album",
            Self::AlbumArtist => "album_artist",
            Self::TrackNumber => "track_number",
            Self::DiscNumber => "disc_number",
            Self::Year => "year",
            Self::Genre => "genre",
            Self::Isrc => "isrc",
            Self::Upc => "upc",
            Self::Composer => "composer",
            Self::Bpm => "bpm",
            Self::KeySignature => "key_signature",
            Self::Copyright => "copyright",
            Self::Originator => "originator",
            Self::OriginatorReference => "originator_reference",
            Self::OriginationDate => "origination_date",
            Self::OriginationTime => "origination_time",
            Self::TimeReference => "time_reference",
            Self::CodingHistory => "coding_history",
            Self::ReplayGainTrack => "replaygain_track_gain",
            Self::ReplayGainAlbum => "replaygain_album_gain",
            Self::Comment => "comment",
            Self::Custom => "custom",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverArtSpec {
    pub mime_type: String,
    pub width_px: u32,
    pub height_px: u32,
    pub payload_bytes: usize,
    pub sha256_hex: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessTagSummary {
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
    pub loudness_range_lu: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataEntry {
    pub key: StandardTagKey,
    pub custom_key: Option<String>,
    pub value: String,
    pub language: String,
    pub immutable: bool,
}

impl MetadataEntry {
    pub fn standard(key: StandardTagKey, value: &str) -> Self {
        Self {
            key,
            custom_key: None,
            value: value.to_string(),
            language: "zho".to_string(),
            immutable: false,
        }
    }

    pub fn custom(name: &str, value: &str) -> Self {
        Self {
            key: StandardTagKey::Custom,
            custom_key: Some(name.to_string()),
            value: value.to_string(),
            language: "zho".to_string(),
            immutable: false,
        }
    }

    pub fn effective_key(&self) -> String {
        match self.key {
            StandardTagKey::Custom => self
                .custom_key
                .as_deref()
                .unwrap_or("custom")
                .trim()
                .to_ascii_lowercase(),
            other => other.canonical_name().to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MetadataEnvelope {
    pub format: DeliveryFormat,
    pub tag_scheme: TagScheme,
    pub entries: BTreeMap<String, MetadataEntry>,
    pub cover_art: Option<CoverArtSpec>,
    pub encoding_tool: String,
    pub loudness: Option<LoudnessTagSummary>,
}

impl MetadataEnvelope {
    pub fn new(format: DeliveryFormat, tag_scheme: TagScheme, encoding_tool: &str) -> Self {
        Self {
            format,
            tag_scheme,
            entries: BTreeMap::new(),
            cover_art: None,
            encoding_tool: encoding_tool.to_string(),
            loudness: None,
        }
    }

    pub fn insert_entry(&mut self, entry: MetadataEntry) {
        let key = entry.effective_key();
        self.entries.insert(key, entry);
    }

    pub fn get_value(&self, key: StandardTagKey) -> Option<&str> {
        self.entries
            .get(key.canonical_name())
            .map(|entry| entry.value.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeliveryPresetKind {
    StreamingMaster,
    CdRedBook,
    BroadcastBwf,
    ArchiveLossless,
    PodcastStereo,
    SyncLicensing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliverySpec {
    pub preset: DeliveryPresetKind,
    pub format: DeliveryFormat,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub dither: DitherConfig,
    pub tag_scheme: TagScheme,
    pub strict_metadata: bool,
    pub require_isrc: bool,
    pub require_loudness_tag: bool,
    pub allow_lossy_transcode: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub code: String,
    pub severity: AuditSeverity,
    pub field: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeliveryAuditReport {
    pub ready_for_delivery: bool,
    pub findings: Vec<AuditFinding>,
    pub estimated_noise_floor_dbfs: f64,
    pub encoded_tag_count: usize,
    pub total_tag_payload_bytes: usize,
    pub effective_bit_depth: u8,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeliverySpecError {
    InvalidDitherConfiguration(String),
    UnsupportedTagScheme(String),
    InvalidSampleBuffer(String),
    MissingRequiredMetadata(String),
    InvalidMetadataValue(String),
    MetadataTooLarge(String),
    InvalidCoverArt(String),
}

impl fmt::Display for DeliverySpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDitherConfiguration(msg) => write!(f, "抖动配置无效：{msg}"),
            Self::UnsupportedTagScheme(msg) => write!(f, "元数据标签方案不受支持：{msg}"),
            Self::InvalidSampleBuffer(msg) => write!(f, "采样缓冲区无效：{msg}"),
            Self::MissingRequiredMetadata(msg) => write!(f, "缺少必需元数据：{msg}"),
            Self::InvalidMetadataValue(msg) => write!(f, "元数据取值非法：{msg}"),
            Self::MetadataTooLarge(msg) => write!(f, "元数据字段超过长度上限：{msg}"),
            Self::InvalidCoverArt(msg) => write!(f, "封面图像规格无效：{msg}"),
        }
    }
}

impl std::error::Error for DeliverySpecError {}

pub fn supported_tag_schemes(format: DeliveryFormat) -> Vec<TagScheme> {
    match format {
        DeliveryFormat::Wav => vec![TagScheme::RiffInfo, TagScheme::Id3v24, TagScheme::BextChunk],
        DeliveryFormat::Bwf => vec![TagScheme::BextChunk, TagScheme::IxMl, TagScheme::RiffInfo],
        DeliveryFormat::Flac => vec![TagScheme::VorbisComment],
        DeliveryFormat::Aiff => vec![TagScheme::Id3v24, TagScheme::Id3v23],
        DeliveryFormat::Mp3 => vec![TagScheme::Id3v24, TagScheme::Id3v23],
        DeliveryFormat::Aac => vec![TagScheme::Mp4Ilst],
        DeliveryFormat::OggVorbis => vec![TagScheme::VorbisComment],
    }
}

pub fn preferred_tag_scheme(format: DeliveryFormat) -> TagScheme {
    match format {
        DeliveryFormat::Wav => TagScheme::RiffInfo,
        DeliveryFormat::Bwf => TagScheme::BextChunk,
        DeliveryFormat::Flac => TagScheme::VorbisComment,
        DeliveryFormat::Aiff => TagScheme::Id3v24,
        DeliveryFormat::Mp3 => TagScheme::Id3v24,
        DeliveryFormat::Aac => TagScheme::Mp4Ilst,
        DeliveryFormat::OggVorbis => TagScheme::VorbisComment,
    }
}

pub fn default_delivery_spec(preset: DeliveryPresetKind) -> DeliverySpec {
    match preset {
        DeliveryPresetKind::StreamingMaster => DeliverySpec {
            preset,
            format: DeliveryFormat::Wav,
            sample_rate_hz: 48_000,
            channels: 2,
            dither: DitherConfig::new(DitherAlgorithm::Tpdf, DeliveryBitDepth::Pcm24, 0xA465_0001),
            tag_scheme: TagScheme::RiffInfo,
            strict_metadata: true,
            require_isrc: true,
            require_loudness_tag: true,
            allow_lossy_transcode: false,
        },
        DeliveryPresetKind::CdRedBook => DeliverySpec {
            preset,
            format: DeliveryFormat::Wav,
            sample_rate_hz: 44_100,
            channels: 2,
            dither: DitherConfig::new(
                DitherAlgorithm::NoiseShapedPsychoacoustic,
                DeliveryBitDepth::Pcm16,
                0xA465_0002,
            ),
            tag_scheme: TagScheme::Id3v24,
            strict_metadata: true,
            require_isrc: true,
            require_loudness_tag: false,
            allow_lossy_transcode: false,
        },
        DeliveryPresetKind::BroadcastBwf => DeliverySpec {
            preset,
            format: DeliveryFormat::Bwf,
            sample_rate_hz: 48_000,
            channels: 2,
            dither: DitherConfig::new(DitherAlgorithm::Tpdf, DeliveryBitDepth::Pcm24, 0xA465_0003),
            tag_scheme: TagScheme::BextChunk,
            strict_metadata: true,
            require_isrc: false,
            require_loudness_tag: true,
            allow_lossy_transcode: false,
        },
        DeliveryPresetKind::ArchiveLossless => DeliverySpec {
            preset,
            format: DeliveryFormat::Flac,
            sample_rate_hz: 96_000,
            channels: 2,
            dither: DitherConfig::new(DitherAlgorithm::None, DeliveryBitDepth::Pcm24, 0),
            tag_scheme: TagScheme::VorbisComment,
            strict_metadata: true,
            require_isrc: false,
            require_loudness_tag: true,
            allow_lossy_transcode: false,
        },
        DeliveryPresetKind::PodcastStereo => DeliverySpec {
            preset,
            format: DeliveryFormat::Mp3,
            sample_rate_hz: 44_100,
            channels: 2,
            dither: DitherConfig::new(
                DitherAlgorithm::NoiseShapedHighPass,
                DeliveryBitDepth::Pcm16,
                0xA465_0005,
            ),
            tag_scheme: TagScheme::Id3v24,
            strict_metadata: false,
            require_isrc: false,
            require_loudness_tag: true,
            allow_lossy_transcode: true,
        },
        DeliveryPresetKind::SyncLicensing => DeliverySpec {
            preset,
            format: DeliveryFormat::Bwf,
            sample_rate_hz: 48_000,
            channels: 2,
            dither: DitherConfig::new(DitherAlgorithm::Tpdf, DeliveryBitDepth::Pcm24, 0xA465_0006),
            tag_scheme: TagScheme::IxMl,
            strict_metadata: true,
            require_isrc: true,
            require_loudness_tag: true,
            allow_lossy_transcode: false,
        },
    }
}

pub fn validate_dither_config(config: &DitherConfig) -> Result<(), DeliverySpecError> {
    if config.target_bit_depth == DeliveryBitDepth::Float32
        && config.algorithm != DitherAlgorithm::None
    {
        return Err(DeliverySpecError::InvalidDitherConfiguration(
            "32-bit 浮点输出不允许叠加整数抖动算法".to_string(),
        ));
    }

    if config.algorithm.uses_prng() && config.prng_seed == 0 {
        return Err(DeliverySpecError::InvalidDitherConfiguration(
            "启用抖动算法时必须提供非零随机种子".to_string(),
        ));
    }

    if config.algorithm.uses_noise_shaping() {
        if !(1..=9).contains(&config.noise_shaping_order) {
            return Err(DeliverySpecError::InvalidDitherConfiguration(
                "噪声整形阶数必须在 1 到 9 之间".to_string(),
            ));
        }
    } else if config.noise_shaping_order != 0 {
        return Err(DeliverySpecError::InvalidDitherConfiguration(
            "非噪声整形抖动算法必须将整形阶数设为 0".to_string(),
        ));
    }

    if config.target_bit_depth == DeliveryBitDepth::Pcm16
        && config.algorithm == DitherAlgorithm::None
        && config.anti_truncation_guard
    {
        return Err(DeliverySpecError::InvalidDitherConfiguration(
            "16-bit PCM 开启防截断保护时不能禁用抖动".to_string(),
        ));
    }

    Ok(())
}

pub fn compute_dither_noise_floor_dbfs(
    bit_depth: DeliveryBitDepth,
    algorithm: DitherAlgorithm,
) -> f64 {
    let base_floor = match bit_depth {
        DeliveryBitDepth::Pcm16 => -96.33,
        DeliveryBitDepth::Pcm24 => -144.49,
        DeliveryBitDepth::Float32 => -152.0,
    };
    let offset = match algorithm {
        DitherAlgorithm::None => 0.0,
        DitherAlgorithm::Rpdf => 1.76,
        DitherAlgorithm::Tpdf => 3.01,
        DitherAlgorithm::NoiseShapedHighPass => 2.15,
        DitherAlgorithm::NoiseShapedPsychoacoustic => -6.0,
    };
    if bit_depth == DeliveryBitDepth::Float32 {
        base_floor
    } else {
        base_floor + offset
    }
}

fn splitmix64_next(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    let unit = (z >> 11) as f64 / ((1u64 << 53) as f64);
    unit
}

pub fn apply_dither_and_quantize(
    samples: &[f64],
    config: &DitherConfig,
) -> Result<QuantizeResult, DeliverySpecError> {
    validate_dither_config(config)?;
    if samples.is_empty() {
        return Err(DeliverySpecError::InvalidSampleBuffer(
            "输入采样序列不能为空".to_string(),
        ));
    }

    for &sample in samples {
        if !sample.is_finite() {
            return Err(DeliverySpecError::InvalidSampleBuffer(
                "输入采样包含 NaN 或无穷大数值".to_string(),
            ));
        }
    }

    let Some(scale) = config.target_bit_depth.full_scale_steps() else {
        let mut peak_abs = 0.0f64;
        for &s in samples {
            let abs = s.abs();
            if abs > peak_abs {
                peak_abs = abs;
            }
        }
        return Ok(QuantizeResult {
            samples: samples.to_vec(),
            clipped_count: 0,
            peak_abs,
            rms_delta_db: -180.0,
        });
    };

    let lsb = 1.0 / scale;
    let amp = config.strength.lsb_scale();
    let mut rng_state = config.prng_seed;
    let mut prev_err = 0.0f64;
    let mut out = Vec::with_capacity(samples.len());
    let mut clipped_count = 0usize;
    let mut peak_abs = 0.0f64;
    let mut sq_err_sum = 0.0f64;

    let feedback_gain = match config.algorithm {
        DitherAlgorithm::NoiseShapedHighPass => 0.5,
        DitherAlgorithm::NoiseShapedPsychoacoustic => {
            0.35 + (f64::from(config.noise_shaping_order.min(5)) * 0.05)
        }
        _ => 0.0,
    };

    for &sample in samples {
        let dither = match config.algorithm {
            DitherAlgorithm::None => 0.0,
            DitherAlgorithm::Rpdf => (splitmix64_next(&mut rng_state) - 0.5) * lsb * amp,
            DitherAlgorithm::Tpdf
            | DitherAlgorithm::NoiseShapedHighPass
            | DitherAlgorithm::NoiseShapedPsychoacoustic => {
                let u1 = splitmix64_next(&mut rng_state);
                let u2 = splitmix64_next(&mut rng_state);
                (u1 - u2) * lsb * amp
            }
        };

        let shaped = sample + dither - (prev_err * feedback_gain);
        let quantized_step = (shaped * scale).round();
        let clamped_step = if quantized_step > scale {
            clipped_count += 1;
            scale
        } else if quantized_step < -scale {
            clipped_count += 1;
            -scale
        } else {
            quantized_step
        };

        let quantized = clamped_step / scale;
        prev_err = quantized - shaped;
        let diff = quantized - sample;
        sq_err_sum += diff * diff;
        let abs = quantized.abs();
        if abs > peak_abs {
            peak_abs = abs;
        }
        out.push(quantized);
    }

    let rms_err = (sq_err_sum / (samples.len() as f64)).sqrt();
    let rms_delta_db = if rms_err <= 1e-12 {
        -240.0
    } else {
        20.0 * rms_err.log10()
    };

    Ok(QuantizeResult {
        samples: out,
        clipped_count,
        peak_abs,
        rms_delta_db,
    })
}

pub fn validate_isrc(isrc: &str) -> bool {
    let trimmed = isrc.trim();
    if trimmed.len() != 12 {
        return false;
    }
    let bytes = trimmed.as_bytes();
    bytes[0].is_ascii_alphabetic()
        && bytes[1].is_ascii_alphabetic()
        && bytes[2].is_ascii_alphanumeric()
        && bytes[3].is_ascii_alphanumeric()
        && bytes[4].is_ascii_alphanumeric()
        && bytes[5].is_ascii_digit()
        && bytes[6].is_ascii_digit()
        && bytes[7].is_ascii_digit()
        && bytes[8].is_ascii_digit()
        && bytes[9].is_ascii_digit()
        && bytes[10].is_ascii_digit()
        && bytes[11].is_ascii_digit()
}

pub fn validate_upc(upc: &str) -> bool {
    let trimmed = upc.trim();
    if !(trimmed.len() == 12 || trimmed.len() == 13) {
        return false;
    }
    trimmed.bytes().all(|b| b.is_ascii_digit())
}

fn validate_iso_date(date: &str) -> bool {
    let b = date.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let digits_ok = b[0].is_ascii_digit()
        && b[1].is_ascii_digit()
        && b[2].is_ascii_digit()
        && b[3].is_ascii_digit()
        && b[5].is_ascii_digit()
        && b[6].is_ascii_digit()
        && b[8].is_ascii_digit()
        && b[9].is_ascii_digit();
    if !digits_ok {
        return false;
    }
    let month: u32 = match date[5..7].parse() {
        Ok(v) => v,
        Err(_) => return false,
    };
    let day: u32 = match date[8..10].parse() {
        Ok(v) => v,
        Err(_) => return false,
    };
    (1..=12).contains(&month) && (1..=31).contains(&day)
}

fn validate_iso_time(time: &str) -> bool {
    let b = time.as_bytes();
    if b.len() != 8 || b[2] != b':' || b[5] != b':' {
        return false;
    }
    let digits_ok = b[0].is_ascii_digit()
        && b[1].is_ascii_digit()
        && b[3].is_ascii_digit()
        && b[4].is_ascii_digit()
        && b[6].is_ascii_digit()
        && b[7].is_ascii_digit();
    if !digits_ok {
        return false;
    }
    let hour: u32 = match time[0..2].parse() {
        Ok(v) => v,
        Err(_) => return false,
    };
    let min: u32 = match time[3..5].parse() {
        Ok(v) => v,
        Err(_) => return false,
    };
    let sec: u32 = match time[6..8].parse() {
        Ok(v) => v,
        Err(_) => return false,
    };
    hour <= 23 && min <= 59 && sec <= 59
}

fn validate_cover_art(cover: &CoverArtSpec) -> Result<(), DeliverySpecError> {
    if cover.mime_type != "image/jpeg" && cover.mime_type != "image/png" {
        return Err(DeliverySpecError::InvalidCoverArt(
            "封面 MIME 类型仅允许 image/jpeg 或 image/png".to_string(),
        ));
    }
    if cover.width_px < 600 || cover.height_px < 600 {
        return Err(DeliverySpecError::InvalidCoverArt(
            "封面分辨率不得低于 600x600 像素".to_string(),
        ));
    }
    if cover.payload_bytes == 0 || cover.payload_bytes > 10 * 1024 * 1024 {
        return Err(DeliverySpecError::InvalidCoverArt(
            "封面字节大小必须在 1 字节到 10 MiB 之间".to_string(),
        ));
    }
    if cover.sha256_hex.len() != 64 || !cover.sha256_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(DeliverySpecError::InvalidCoverArt(
            "封面 SHA-256 摘要必须为 64 位十六进制字符".to_string(),
        ));
    }
    Ok(())
}

pub fn validate_metadata_envelope(
    spec: &DeliverySpec,
    envelope: &MetadataEnvelope,
) -> Result<(), DeliverySpecError> {
    let supported = supported_tag_schemes(spec.format);
    if !supported.contains(&envelope.tag_scheme) {
        return Err(DeliverySpecError::UnsupportedTagScheme(format!(
            "格式 {} 不支持标签方案 {}",
            spec.format.extension(),
            envelope.tag_scheme.label()
        )));
    }

    if envelope.format != spec.format {
        return Err(DeliverySpecError::UnsupportedTagScheme(format!(
            "元数据信封格式 {} 与交付规范格式 {} 不一致",
            envelope.format.extension(),
            spec.format.extension()
        )));
    }

    if envelope.encoding_tool.trim().is_empty() {
        return Err(DeliverySpecError::MissingRequiredMetadata(
            "编码工具标识 encoding_tool 不能为空".to_string(),
        ));
    }

    let max_bytes = envelope.tag_scheme.max_text_bytes();
    for (map_key, entry) in &envelope.entries {
        if entry.value.contains('\0') || map_key.contains('\0') {
            return Err(DeliverySpecError::InvalidMetadataValue(format!(
                "标签 {map_key} 包含非法的空字符"
            )));
        }
        if entry.value.len() > max_bytes {
            return Err(DeliverySpecError::MetadataTooLarge(format!(
                "标签 {map_key} 长度为 {} 字节，超过 {} 上限 {} 字节",
                entry.value.len(),
                envelope.tag_scheme.label(),
                max_bytes
            )));
        }
        if entry.key == StandardTagKey::Custom {
            match entry.custom_key.as_deref() {
                Some(custom) if !custom.trim().is_empty() => {}
                _ => {
                    return Err(DeliverySpecError::InvalidMetadataValue(
                        "自定义标签必须提供非空的 custom_key".to_string(),
                    ));
                }
            }
        }
        match entry.key {
            StandardTagKey::Isrc if !validate_isrc(&entry.value) => {
                return Err(DeliverySpecError::InvalidMetadataValue(format!(
                    "ISRC 编码格式非法：{}",
                    entry.value
                )));
            }
            StandardTagKey::Upc if !validate_upc(&entry.value) => {
                return Err(DeliverySpecError::InvalidMetadataValue(format!(
                    "UPC 编码格式非法：{}",
                    entry.value
                )));
            }
            StandardTagKey::Year => {
                let parsed: u32 = entry.value.trim().parse().map_err(|_| {
                    DeliverySpecError::InvalidMetadataValue(format!(
                        "年份格式非法：{}",
                        entry.value
                    ))
                })?;
                if !(1900..=2100).contains(&parsed) {
                    return Err(DeliverySpecError::InvalidMetadataValue(format!(
                        "年份超出合法范围：{parsed}"
                    )));
                }
            }
            StandardTagKey::Bpm => {
                let parsed: u32 = entry.value.trim().parse().map_err(|_| {
                    DeliverySpecError::InvalidMetadataValue(format!(
                        "BPM 格式非法：{}",
                        entry.value
                    ))
                })?;
                if !(20..=400).contains(&parsed) {
                    return Err(DeliverySpecError::InvalidMetadataValue(format!(
                        "BPM 超出合法范围：{parsed}"
                    )));
                }
            }
            StandardTagKey::TrackNumber | StandardTagKey::DiscNumber => {
                let head = entry.value.split('/').next().unwrap_or("").trim();
                let parsed: u32 = head.parse().map_err(|_| {
                    DeliverySpecError::InvalidMetadataValue(format!(
                        "编号字段格式非法：{}",
                        entry.value
                    ))
                })?;
                if parsed == 0 {
                    return Err(DeliverySpecError::InvalidMetadataValue(
                        "曲目编号与碟片编号必须大于 0".to_string(),
                    ));
                }
            }
            StandardTagKey::OriginationDate if !validate_iso_date(entry.value.trim()) => {
                return Err(DeliverySpecError::InvalidMetadataValue(format!(
                    "原始日期必须符合 YYYY-MM-DD：{}",
                    entry.value
                )));
            }
            StandardTagKey::OriginationTime if !validate_iso_time(entry.value.trim()) => {
                return Err(DeliverySpecError::InvalidMetadataValue(format!(
                    "原始时间必须符合 HH:MM:SS：{}",
                    entry.value
                )));
            }
            _ => {}
        }
    }

    if spec.strict_metadata {
        let required_title = envelope
            .get_value(StandardTagKey::Title)
            .is_some_and(|v| !v.trim().is_empty());
        let required_artist = envelope
            .get_value(StandardTagKey::Artist)
            .is_some_and(|v| !v.trim().is_empty());
        if !required_title {
            return Err(DeliverySpecError::MissingRequiredMetadata(
                "严格交付模式下缺少非空 title 标签".to_string(),
            ));
        }
        if !required_artist {
            return Err(DeliverySpecError::MissingRequiredMetadata(
                "严格交付模式下缺少非空 artist 标签".to_string(),
            ));
        }
    }

    if spec.require_isrc {
        let has_isrc = envelope
            .get_value(StandardTagKey::Isrc)
            .is_some_and(validate_isrc);
        if !has_isrc {
            return Err(DeliverySpecError::MissingRequiredMetadata(
                "当前交付规范要求有效的 ISRC 编码".to_string(),
            ));
        }
    }

    if spec.require_loudness_tag && envelope.loudness.is_none() {
        return Err(DeliverySpecError::MissingRequiredMetadata(
            "当前交付规范要求附带响度统计标签".to_string(),
        ));
    }

    if let Some(loudness) = &envelope.loudness {
        if !loudness.integrated_lufs.is_finite()
            || !loudness.true_peak_dbtp.is_finite()
            || !loudness.loudness_range_lu.is_finite()
        {
            return Err(DeliverySpecError::InvalidMetadataValue(
                "响度统计包含非法浮点值".to_string(),
            ));
        }
        if loudness.true_peak_dbtp > 0.0 {
            return Err(DeliverySpecError::InvalidMetadataValue(
                "真峰值 true_peak_dbtp 不得高于 0.0 dBTP".to_string(),
            ));
        }
    }

    if let Some(cover) = &envelope.cover_art {
        validate_cover_art(cover)?;
    }

    Ok(())
}

pub fn build_deterministic_tag_snapshot(envelope: &MetadataEnvelope) -> BTreeMap<String, String> {
    let mut snapshot = BTreeMap::new();
    snapshot.insert(
        "__format".to_string(),
        envelope.format.extension().to_string(),
    );
    snapshot.insert(
        "__scheme".to_string(),
        envelope.tag_scheme.label().to_string(),
    );
    snapshot.insert(
        "__encoding_tool".to_string(),
        envelope.encoding_tool.trim().to_string(),
    );

    for entry in envelope.entries.values() {
        snapshot.insert(entry.effective_key(), entry.value.trim().to_string());
    }

    if let Some(loudness) = &envelope.loudness {
        snapshot.insert(
            "__loudness_lufs".to_string(),
            format!("{:.2}", loudness.integrated_lufs),
        );
        snapshot.insert(
            "__loudness_true_peak".to_string(),
            format!("{:.2}", loudness.true_peak_dbtp),
        );
        snapshot.insert(
            "__loudness_range".to_string(),
            format!("{:.2}", loudness.loudness_range_lu),
        );
    }

    if let Some(cover) = &envelope.cover_art {
        snapshot.insert("__cover_sha256".to_string(), cover.sha256_hex.clone());
    }

    snapshot
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
}

pub fn compute_envelope_fingerprint(spec: &DeliverySpec, envelope: &MetadataEnvelope) -> u64 {
    let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
    fnv1a_update(&mut hash, spec.format.extension().as_bytes());
    fnv1a_update(&mut hash, &[0]);
    fnv1a_update(&mut hash, &spec.sample_rate_hz.to_le_bytes());
    fnv1a_update(&mut hash, &spec.channels.to_le_bytes());
    fnv1a_update(&mut hash, &[spec.dither.target_bit_depth.bits()]);
    fnv1a_update(&mut hash, spec.dither.algorithm.label().as_bytes());
    fnv1a_update(&mut hash, &spec.dither.prng_seed.to_le_bytes());

    let snapshot = build_deterministic_tag_snapshot(envelope);
    for (k, v) in snapshot {
        fnv1a_update(&mut hash, k.as_bytes());
        fnv1a_update(&mut hash, b"=");
        fnv1a_update(&mut hash, v.as_bytes());
        fnv1a_update(&mut hash, b"\n");
    }
    hash
}

pub fn evaluate_delivery_package(
    spec: &DeliverySpec,
    envelope: &MetadataEnvelope,
) -> DeliveryAuditReport {
    let mut findings = Vec::new();
    let mut seen_codes = BTreeSet::new();

    if let Err(err) = validate_dither_config(&spec.dither) {
        seen_codes.insert("DITHER_CONFIG_INVALID");
        findings.push(AuditFinding {
            code: "DITHER_CONFIG_INVALID".to_string(),
            severity: AuditSeverity::Error,
            field: "dither".to_string(),
            message: err.to_string(),
        });
    }

    if !spec.allow_lossy_transcode && !spec.format.is_lossless() {
        findings.push(AuditFinding {
            code: "LOSSY_FORMAT_DISALLOWED".to_string(),
            severity: AuditSeverity::Error,
            field: "format".to_string(),
            message: format!("当前交付规范禁止使用有损格式 {}", spec.format.extension()),
        });
    }

    if spec.sample_rate_hz < 44_100 {
        findings.push(AuditFinding {
            code: "SAMPLE_RATE_LOW".to_string(),
            severity: AuditSeverity::Warning,
            field: "sample_rate_hz".to_string(),
            message: format!(
                "采样率 {} Hz 低于交付建议下限 44100 Hz",
                spec.sample_rate_hz
            ),
        });
    }

    if spec.dither.target_bit_depth == DeliveryBitDepth::Pcm16
        && spec.dither.algorithm == DitherAlgorithm::None
        && !seen_codes.contains("DITHER_CONFIG_INVALID")
    {
        findings.push(AuditFinding {
            code: "PCM16_NO_DITHER".to_string(),
            severity: AuditSeverity::Warning,
            field: "dither.algorithm".to_string(),
            message: "16-bit PCM 输出未启用抖动，可能引入量化失真".to_string(),
        });
    }

    if let Err(err) = validate_metadata_envelope(spec, envelope) {
        findings.push(AuditFinding {
            code: "METADATA_INVALID".to_string(),
            severity: AuditSeverity::Error,
            field: "metadata".to_string(),
            message: err.to_string(),
        });
    }

    if envelope.tag_scheme != preferred_tag_scheme(spec.format) {
        findings.push(AuditFinding {
            code: "NON_PREFERRED_TAG_SCHEME".to_string(),
            severity: AuditSeverity::Info,
            field: "tag_scheme".to_string(),
            message: format!(
                "当前标签方案 {} 可用，但 {} 格式推荐使用 {}",
                envelope.tag_scheme.label(),
                spec.format.extension(),
                preferred_tag_scheme(spec.format).label()
            ),
        });
    }

    let total_tag_payload_bytes: usize = envelope
        .entries
        .iter()
        .map(|(k, e)| k.len() + e.value.len())
        .sum();

    let has_error = findings
        .iter()
        .any(|finding| finding.severity == AuditSeverity::Error);

    let fingerprint = compute_envelope_fingerprint(spec, envelope);
    let estimated_noise_floor_dbfs =
        compute_dither_noise_floor_dbfs(spec.dither.target_bit_depth, spec.dither.algorithm);

    DeliveryAuditReport {
        ready_for_delivery: !has_error,
        findings,
        estimated_noise_floor_dbfs,
        encoded_tag_count: envelope.entries.len(),
        total_tag_payload_bytes,
        effective_bit_depth: spec.dither.target_bit_depth.bits(),
        fingerprint,
    }
}

pub fn serialize_tag_manifest_lines(
    spec: &DeliverySpec,
    envelope: &MetadataEnvelope,
) -> Result<Vec<String>, DeliverySpecError> {
    validate_dither_config(&spec.dither)?;
    validate_metadata_envelope(spec, envelope)?;

    let mut lines = Vec::new();
    lines.push(format!("format={}", spec.format.extension()));
    lines.push(format!("mime={}", spec.format.mime_type()));
    lines.push(format!("sample_rate_hz={}", spec.sample_rate_hz));
    lines.push(format!("channels={}", spec.channels));
    lines.push(format!(
        "bit_depth={}",
        spec.dither.target_bit_depth.label()
    ));
    lines.push(format!("dither={}", spec.dither.algorithm.label()));
    lines.push(format!("tag_scheme={}", envelope.tag_scheme.label()));

    for (k, v) in build_deterministic_tag_snapshot(envelope) {
        if !k.starts_with("__") {
            lines.push(format!("tag.{k}={v}"));
        }
    }

    if let Some(loudness) = &envelope.loudness {
        lines.push(format!("loudness.lufs={:.2}", loudness.integrated_lufs));
        lines.push(format!("loudness.true_peak={:.2}", loudness.true_peak_dbtp));
        lines.push(format!("loudness.range={:.2}", loudness.loudness_range_lu));
    }

    lines.push(format!(
        "fingerprint={:016x}",
        compute_envelope_fingerprint(spec, envelope)
    ));
    Ok(lines)
}

#[cfg(test)]
mod tests;
