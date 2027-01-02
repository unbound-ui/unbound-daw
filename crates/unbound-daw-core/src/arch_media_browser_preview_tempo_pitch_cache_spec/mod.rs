use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const MIN_SAMPLE_RATE: u32 = 8_000;
const MAX_SAMPLE_RATE: u32 = 384_000;
const MAX_CHANNEL_COUNT: u16 = 16;
const MIN_SEMITONE_SHIFT: i16 = -24;
const MAX_SEMITONE_SHIFT: i16 = 24;
const MIN_CENTS_OFFSET: i16 = -50;
const MAX_CENTS_OFFSET: i16 = 50;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum AssetCategory {
    Loop,
    OneShot,
    Vocal,
    Stem,
    Instrument,
    Fx,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PitchClass {
    C,
    Cs,
    D,
    Ds,
    E,
    F,
    Fs,
    G,
    Gs,
    A,
    As,
    B,
}

impl PitchClass {
    pub fn to_semitone(self) -> i16 {
        match self {
            Self::C => 0,
            Self::Cs => 1,
            Self::D => 2,
            Self::Ds => 3,
            Self::E => 4,
            Self::F => 5,
            Self::Fs => 6,
            Self::G => 7,
            Self::Gs => 8,
            Self::A => 9,
            Self::As => 10,
            Self::B => 11,
        }
    }

    pub fn from_semitone(value: i16) -> Self {
        let normalized = value.rem_euclid(12);
        match normalized {
            0 => Self::C,
            1 => Self::Cs,
            2 => Self::D,
            3 => Self::Ds,
            4 => Self::E,
            5 => Self::F,
            6 => Self::Fs,
            7 => Self::G,
            8 => Self::Gs,
            9 => Self::A,
            10 => Self::As,
            _ => Self::B,
        }
    }

    pub fn tag_u8(self) -> u8 {
        self.to_semitone() as u8
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ScaleMode {
    Major,
    Minor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
    Unknown,
}

impl ScaleMode {
    pub fn tag_u8(self) -> u8 {
        match self {
            Self::Major => 1,
            Self::Minor => 2,
            Self::Dorian => 3,
            Self::Phrygian => 4,
            Self::Lydian => 5,
            Self::Mixolydian => 6,
            Self::Locrian => 7,
            Self::Unknown => 0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct MusicalKey {
    pub root: PitchClass,
    pub mode: ScaleMode,
}

impl MusicalKey {
    pub fn new(root: PitchClass, mode: ScaleMode) -> Self {
        Self { root, mode }
    }

    pub fn relative_major_root(self) -> Option<PitchClass> {
        match self.mode {
            ScaleMode::Major => Some(self.root),
            ScaleMode::Minor => Some(PitchClass::from_semitone(self.root.to_semitone() + 3)),
            ScaleMode::Dorian => Some(PitchClass::from_semitone(self.root.to_semitone() + 10)),
            ScaleMode::Phrygian => Some(PitchClass::from_semitone(self.root.to_semitone() + 8)),
            ScaleMode::Lydian => Some(PitchClass::from_semitone(self.root.to_semitone() + 7)),
            ScaleMode::Mixolydian => Some(PitchClass::from_semitone(self.root.to_semitone() + 5)),
            ScaleMode::Locrian => Some(PitchClass::from_semitone(self.root.to_semitone() + 1)),
            ScaleMode::Unknown => None,
        }
    }

    pub fn is_relative_compatible(self, other: Self) -> bool {
        match (self.relative_major_root(), other.relative_major_root()) {
            (Some(a), Some(b)) => a == b,
            _ => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, PreviewCacheSpecError> {
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > 32 || !valid_denom {
            return Err(PreviewCacheSpecError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn quarter_beats_per_bar(self) -> f64 {
        f64::from(self.numerator) * (4.0 / f64::from(self.denominator))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TempoSyncMode {
    Raw,
    HostTempo,
    HalfTime,
    DoubleTime,
    SmartOctaveMatch,
    CustomBpm,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum LaunchQuantize {
    Immediate,
    NextSixteenth,
    NextBeat,
    NextHalfBar,
    NextBar,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum KeyMatchMode {
    Off,
    ExactRoot,
    RelativeKeyCompatible,
    ParallelRoot,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TimeStretchAlgorithm {
    Bypass,
    ResampleVarispeed,
    ElasticPro,
    TransientSlice,
    ComplexFormant,
    GranularAmbient,
}

impl TimeStretchAlgorithm {
    pub fn tag_u8(self) -> u8 {
        match self {
            Self::Bypass => 0,
            Self::ResampleVarispeed => 1,
            Self::ElasticPro => 2,
            Self::TransientSlice => 3,
            Self::ComplexFormant => 4,
            Self::GranularAmbient => 5,
        }
    }

    pub fn cost_multiplier_milli(self) -> u32 {
        match self {
            Self::Bypass => 100,
            Self::ResampleVarispeed => 350,
            Self::TransientSlice => 900,
            Self::ElasticPro => 1_400,
            Self::ComplexFormant => 1_850,
            Self::GranularAmbient => 1_600,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TempoBypassReason {
    ModeRaw,
    NonLoopOneShotBypass,
    MissingTempoMetadata,
    LowTempoConfidence,
    RatioNearUnity,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PitchBypassReason {
    ModeOff,
    PercussiveBypass,
    MissingKeyMetadata,
    LowKeyConfidence,
    RelativeKeyAlreadyCompatible,
    ZeroShiftRequired,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum EvictionPolicy {
    Lru,
    Lfu,
    WeightedCostAware,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CacheTier {
    MemoryHot,
    DiskWarm,
    PinnedActive,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PreviewCacheSpecError {
    EmptyAssetId,
    InvalidSampleRate {
        sample_rate: u32,
    },
    InvalidChannelCount {
        channels: u16,
    },
    ZeroFrameCount {
        asset_id: String,
    },
    InvalidBpm {
        field: String,
        bpm: String,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidBeatPosition {
        beat_in_bar: String,
    },
    InvalidConfidence {
        field: String,
        value: String,
    },
    InvalidStretchBounds {
        min_ratio: String,
        max_ratio: String,
    },
    StretchRatioOutOfBounds {
        ratio: String,
        min_ratio: String,
        max_ratio: String,
    },
    PitchShiftOutOfBounds {
        semitones: i16,
        cents: i16,
    },
    InvalidQuantizeStep {
        step_milli: u32,
    },
    InvalidCacheBudget {
        reason: String,
    },
    EntryTooLargeForCache {
        entry_bytes: u64,
        limit_bytes: u64,
    },
    InsufficientEvictableSpace {
        required_bytes: u64,
        available_bytes: u64,
    },
    EntryNotFound {
        fingerprint: u64,
    },
    InvalidPrefetchWindow {
        reason: String,
    },
    FingerprintMismatch {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for PreviewCacheSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyAssetId => write!(f, "媒体素材标识不能为空"),
            Self::InvalidSampleRate { sample_rate } => {
                write!(
                    f,
                    "采样率超出允许范围：{}（需在 {} 至 {} 赫兹之间）",
                    sample_rate, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE
                )
            }
            Self::InvalidChannelCount { channels } => {
                write!(
                    f,
                    "声道数非法：{}（需在 1 至 {} 之间）",
                    channels, MAX_CHANNEL_COUNT
                )
            }
            Self::ZeroFrameCount { asset_id } => {
                write!(f, "媒体素材「{}」音频总帧数必须大于零", asset_id)
            }
            Self::InvalidBpm { field, bpm } => {
                write!(
                    f,
                    "速度参数「{}」非法：{}（需为有限数值且位于 {} 至 {} BPM 之间）",
                    field, bpm, MIN_BPM, MAX_BPM
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "拍号非法：{}/{}", numerator, denominator)
            }
            Self::InvalidBeatPosition { beat_in_bar } => {
                write!(f, "小节内拍位置非法：{}（必须为非负有限数值）", beat_in_bar)
            }
            Self::InvalidConfidence { field, value } => {
                write!(
                    f,
                    "置信度参数「{}」非法：{}（需位于 0.0 至 1.0 之间）",
                    field, value
                )
            }
            Self::InvalidStretchBounds {
                min_ratio,
                max_ratio,
            } => {
                write!(
                    f,
                    "时间拉伸倍率上下界非法：下界 {}，上界 {}",
                    min_ratio, max_ratio
                )
            }
            Self::StretchRatioOutOfBounds {
                ratio,
                min_ratio,
                max_ratio,
            } => {
                write!(
                    f,
                    "计算所得时间拉伸倍率 {} 超出允许范围 [{}, {}]",
                    ratio, min_ratio, max_ratio
                )
            }
            Self::PitchShiftOutOfBounds { semitones, cents } => {
                write!(f, "变调偏移超出允许范围：{} 半音 {} 音分", semitones, cents)
            }
            Self::InvalidQuantizeStep { step_milli } => {
                write!(f, "缓存键量化步长非法：{}（必须大于零）", step_milli)
            }
            Self::InvalidCacheBudget { reason } => {
                write!(f, "试听缓存预算配置非法：{}", reason)
            }
            Self::EntryTooLargeForCache {
                entry_bytes,
                limit_bytes,
            } => {
                write!(
                    f,
                    "单条试听缓存体积 {} 字节超过单条目上限 {} 字节",
                    entry_bytes, limit_bytes
                )
            }
            Self::InsufficientEvictableSpace {
                required_bytes,
                available_bytes,
            } => {
                write!(
                    f,
                    "可淘汰试听缓存空间不足：需要 {} 字节，但释放后仅剩 {} 字节（存在锁定活跃条目）",
                    required_bytes, available_bytes
                )
            }
            Self::EntryNotFound { fingerprint } => {
                write!(f, "未找到指定指纹 {:016x} 的试听缓存条目", fingerprint)
            }
            Self::InvalidPrefetchWindow { reason } => {
                write!(f, "试听预取窗口配置非法：{}", reason)
            }
            Self::FingerprintMismatch { expected, actual } => {
                write!(
                    f,
                    "试听缓存指纹校验不一致：期望 {:016x}，实际 {:016x}",
                    expected, actual
                )
            }
        }
    }
}

impl std::error::Error for PreviewCacheSpecError {}

#[derive(Clone, PartialEq, Debug)]
pub struct MediaAssetMeta {
    pub asset_id: String,
    pub content_hash: u64,
    pub sample_rate: u32,
    pub channels: u16,
    pub total_frames: u64,
    pub source_bpm: Option<f64>,
    pub bpm_confidence: f64,
    pub bar_count: Option<f64>,
    pub time_signature: TimeSignature,
    pub is_loop: bool,
    pub source_key: Option<MusicalKey>,
    pub key_confidence: f64,
    pub is_percussive: bool,
    pub category: AssetCategory,
    pub bit_depth_bytes: u8,
}

impl MediaAssetMeta {
    pub fn validate(&self) -> Result<(), PreviewCacheSpecError> {
        if self.asset_id.trim().is_empty() {
            return Err(PreviewCacheSpecError::EmptyAssetId);
        }
        if self.sample_rate < MIN_SAMPLE_RATE || self.sample_rate > MAX_SAMPLE_RATE {
            return Err(PreviewCacheSpecError::InvalidSampleRate {
                sample_rate: self.sample_rate,
            });
        }
        if self.channels == 0 || self.channels > MAX_CHANNEL_COUNT {
            return Err(PreviewCacheSpecError::InvalidChannelCount {
                channels: self.channels,
            });
        }
        if self.total_frames == 0 {
            return Err(PreviewCacheSpecError::ZeroFrameCount {
                asset_id: self.asset_id.clone(),
            });
        }
        if let Some(bpm) = self.source_bpm {
            validate_bpm("素材源速度", bpm)?;
        }
        validate_confidence("速度置信度", self.bpm_confidence)?;
        validate_confidence("调性置信度", self.key_confidence)?;
        if let Some(bars) = self.bar_count
            && (!bars.is_finite() || bars <= 0.0 || bars > 4096.0)
        {
            return Err(PreviewCacheSpecError::InvalidBpm {
                field: String::from("素材小节数"),
                bpm: format!("{:.4}", bars),
            });
        }
        TimeSignature::new(
            self.time_signature.numerator,
            self.time_signature.denominator,
        )?;
        Ok(())
    }

    pub fn duration_seconds(&self) -> f64 {
        self.total_frames as f64 / f64::from(self.sample_rate)
    }

    pub fn effective_bpm(&self, infer_from_bars: bool) -> Option<f64> {
        if let Some(bpm) = self.source_bpm {
            return Some(bpm);
        }
        if !infer_from_bars {
            return None;
        }
        let bars = self.bar_count?;
        let duration = self.duration_seconds();
        if duration <= 0.0 {
            return None;
        }
        let total_quarters = bars * self.time_signature.quarter_beats_per_bar();
        let inferred = (total_quarters * 60.0) / duration;
        if inferred.is_finite() && (MIN_BPM..=MAX_BPM).contains(&inferred) {
            Some(inferred)
        } else {
            None
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct HostTransportContext {
    pub host_bpm: f64,
    pub time_signature: TimeSignature,
    pub host_sample_rate: u32,
    pub is_playing: bool,
    pub beat_in_bar: f64,
    pub host_key: Option<MusicalKey>,
}

impl HostTransportContext {
    pub fn validate(&self) -> Result<(), PreviewCacheSpecError> {
        validate_bpm("宿主工程速度", self.host_bpm)?;
        TimeSignature::new(
            self.time_signature.numerator,
            self.time_signature.denominator,
        )?;
        if self.host_sample_rate < MIN_SAMPLE_RATE || self.host_sample_rate > MAX_SAMPLE_RATE {
            return Err(PreviewCacheSpecError::InvalidSampleRate {
                sample_rate: self.host_sample_rate,
            });
        }
        if !self.beat_in_bar.is_finite() || self.beat_in_bar < 0.0 {
            return Err(PreviewCacheSpecError::InvalidBeatPosition {
                beat_in_bar: format!("{:.4}", self.beat_in_bar),
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct TempoSyncPolicy {
    pub mode: TempoSyncMode,
    pub custom_bpm: Option<f64>,
    pub launch_quantize: LaunchQuantize,
    pub sync_one_shots: bool,
    pub infer_bpm_from_bars: bool,
    pub min_bpm_confidence: f64,
    pub min_stretch_ratio: f64,
    pub max_stretch_ratio: f64,
    pub clamp_out_of_bounds: bool,
    pub smart_octave_low_threshold: f64,
    pub smart_octave_high_threshold: f64,
    pub unity_tolerance: f64,
    pub preferred_algorithm: Option<TimeStretchAlgorithm>,
}

impl TempoSyncPolicy {
    pub fn studio_default() -> Self {
        Self {
            mode: TempoSyncMode::SmartOctaveMatch,
            custom_bpm: None,
            launch_quantize: LaunchQuantize::NextBeat,
            sync_one_shots: false,
            infer_bpm_from_bars: true,
            min_bpm_confidence: 0.55,
            min_stretch_ratio: 0.25,
            max_stretch_ratio: 4.0,
            clamp_out_of_bounds: true,
            smart_octave_low_threshold: 0.68,
            smart_octave_high_threshold: 1.48,
            unity_tolerance: 0.002,
            preferred_algorithm: None,
        }
    }

    pub fn validate(&self) -> Result<(), PreviewCacheSpecError> {
        if let Some(bpm) = self.custom_bpm {
            validate_bpm("自定义试听速度", bpm)?;
        }
        if self.mode == TempoSyncMode::CustomBpm && self.custom_bpm.is_none() {
            return Err(PreviewCacheSpecError::InvalidBpm {
                field: String::from("自定义试听速度"),
                bpm: String::from("未提供"),
            });
        }
        validate_confidence("最低速度置信度", self.min_bpm_confidence)?;
        if !self.min_stretch_ratio.is_finite()
            || !self.max_stretch_ratio.is_finite()
            || self.min_stretch_ratio <= 0.0
            || self.min_stretch_ratio >= self.max_stretch_ratio
            || self.max_stretch_ratio > 16.0
        {
            return Err(PreviewCacheSpecError::InvalidStretchBounds {
                min_ratio: format!("{:.4}", self.min_stretch_ratio),
                max_ratio: format!("{:.4}", self.max_stretch_ratio),
            });
        }
        if !self.smart_octave_low_threshold.is_finite()
            || !self.smart_octave_high_threshold.is_finite()
            || self.smart_octave_low_threshold <= 0.25
            || self.smart_octave_low_threshold >= 1.0
            || self.smart_octave_high_threshold <= 1.0
            || self.smart_octave_high_threshold >= 4.0
        {
            return Err(PreviewCacheSpecError::InvalidStretchBounds {
                min_ratio: format!("{:.4}", self.smart_octave_low_threshold),
                max_ratio: format!("{:.4}", self.smart_octave_high_threshold),
            });
        }
        if !self.unity_tolerance.is_finite()
            || self.unity_tolerance < 0.0
            || self.unity_tolerance > 0.1
        {
            return Err(PreviewCacheSpecError::InvalidStretchBounds {
                min_ratio: String::from("0.0"),
                max_ratio: format!("{:.4}", self.unity_tolerance),
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct PitchSyncPolicy {
    pub mode: KeyMatchMode,
    pub bypass_percussive: bool,
    pub min_key_confidence: f64,
    pub manual_semitone_offset: i16,
    pub manual_cents_offset: i16,
    pub min_semitone_shift: i16,
    pub max_semitone_shift: i16,
    pub clamp_out_of_bounds: bool,
    pub preserve_formant_for_vocals: bool,
    pub preserve_formant_always: bool,
}

impl PitchSyncPolicy {
    pub fn studio_default() -> Self {
        Self {
            mode: KeyMatchMode::RelativeKeyCompatible,
            bypass_percussive: true,
            min_key_confidence: 0.60,
            manual_semitone_offset: 0,
            manual_cents_offset: 0,
            min_semitone_shift: -12,
            max_semitone_shift: 12,
            clamp_out_of_bounds: true,
            preserve_formant_for_vocals: true,
            preserve_formant_always: false,
        }
    }

    pub fn validate(&self) -> Result<(), PreviewCacheSpecError> {
        validate_confidence("最低调性置信度", self.min_key_confidence)?;
        if self.manual_semitone_offset < MIN_SEMITONE_SHIFT
            || self.manual_semitone_offset > MAX_SEMITONE_SHIFT
            || self.manual_cents_offset < MIN_CENTS_OFFSET
            || self.manual_cents_offset > MAX_CENTS_OFFSET
        {
            return Err(PreviewCacheSpecError::PitchShiftOutOfBounds {
                semitones: self.manual_semitone_offset,
                cents: self.manual_cents_offset,
            });
        }
        if self.min_semitone_shift < MIN_SEMITONE_SHIFT
            || self.max_semitone_shift > MAX_SEMITONE_SHIFT
            || self.min_semitone_shift > self.max_semitone_shift
        {
            return Err(PreviewCacheSpecError::PitchShiftOutOfBounds {
                semitones: self.min_semitone_shift,
                cents: self.max_semitone_shift,
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct LaunchSchedule {
    pub delay_beats: f64,
    pub delay_frames: u64,
    pub entry_offset_frames: u64,
    pub output_frames: u64,
    pub output_duration_ms: u64,
}

#[derive(Clone, PartialEq, Debug)]
pub struct TempoPlan {
    pub applied_bpm: f64,
    pub source_bpm_used: Option<f64>,
    pub raw_ratio: f64,
    pub effective_ratio: f64,
    pub octave_factor: f64,
    pub clamped: bool,
    pub algorithm: TimeStretchAlgorithm,
    pub bypass_reason: Option<TempoBypassReason>,
    pub launch: LaunchSchedule,
}

#[derive(Clone, PartialEq, Debug)]
pub struct PitchPlan {
    pub semitones: i16,
    pub cents: i16,
    pub total_cents: i32,
    pub pitch_ratio: f64,
    pub preserve_formant: bool,
    pub clamped: bool,
    pub bypass_reason: Option<PitchBypassReason>,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PreviewCacheKey {
    pub asset_id: String,
    pub content_hash: u64,
    pub target_sample_rate: u32,
    pub channels: u16,
    pub quantized_tempo_ratio_milli: u32,
    pub quantized_pitch_cents: i32,
    pub algorithm: TimeStretchAlgorithm,
    pub preserve_formant: bool,
    pub fingerprint: u64,
}

impl PreviewCacheKey {
    pub fn compute_fingerprint(
        asset_id: &str,
        content_hash: u64,
        target_sample_rate: u32,
        channels: u16,
        quantized_tempo_ratio_milli: u32,
        quantized_pitch_cents: i32,
        algorithm: TimeStretchAlgorithm,
        preserve_formant: bool,
    ) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        h = fnv1a_bytes(h, asset_id.as_bytes());
        h = fnv1a_u64(h, content_hash);
        h = fnv1a_u32(h, target_sample_rate);
        h = fnv1a_u16(h, channels);
        h = fnv1a_u32(h, quantized_tempo_ratio_milli);
        h = fnv1a_u32(h, quantized_pitch_cents as u32);
        h = fnv1a_u8(h, algorithm.tag_u8());
        h = fnv1a_u8(h, u8::from(preserve_formant));
        h
    }

    pub fn from_plans(
        asset: &MediaAssetMeta,
        target_sample_rate: u32,
        tempo_plan: &TempoPlan,
        pitch_plan: &PitchPlan,
        tempo_quant_step_milli: u32,
        pitch_quant_step_cents: u32,
    ) -> Result<Self, PreviewCacheSpecError> {
        if tempo_quant_step_milli == 0 {
            return Err(PreviewCacheSpecError::InvalidQuantizeStep {
                step_milli: tempo_quant_step_milli,
            });
        }
        if pitch_quant_step_cents == 0 {
            return Err(PreviewCacheSpecError::InvalidQuantizeStep {
                step_milli: pitch_quant_step_cents,
            });
        }
        let raw_ratio_milli = (tempo_plan.effective_ratio * 1000.0).round().max(1.0) as u32;
        let quantized_tempo_ratio_milli =
            quantize_u32(raw_ratio_milli, tempo_quant_step_milli).max(1);
        let quantized_pitch_cents =
            quantize_i32(pitch_plan.total_cents, pitch_quant_step_cents as i32);
        let fingerprint = Self::compute_fingerprint(
            &asset.asset_id,
            asset.content_hash,
            target_sample_rate,
            asset.channels,
            quantized_tempo_ratio_milli,
            quantized_pitch_cents,
            tempo_plan.algorithm,
            pitch_plan.preserve_formant,
        );
        Ok(Self {
            asset_id: asset.asset_id.clone(),
            content_hash: asset.content_hash,
            target_sample_rate,
            channels: asset.channels,
            quantized_tempo_ratio_milli,
            quantized_pitch_cents,
            algorithm: tempo_plan.algorithm,
            preserve_formant: pitch_plan.preserve_formant,
            fingerprint,
        })
    }

    pub fn verify_fingerprint(&self) -> Result<(), PreviewCacheSpecError> {
        let actual = Self::compute_fingerprint(
            &self.asset_id,
            self.content_hash,
            self.target_sample_rate,
            self.channels,
            self.quantized_tempo_ratio_milli,
            self.quantized_pitch_cents,
            self.algorithm,
            self.preserve_formant,
        );
        if actual != self.fingerprint {
            return Err(PreviewCacheSpecError::FingerprintMismatch {
                expected: self.fingerprint,
                actual,
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct PreviewRenderPlan {
    pub asset_id: String,
    pub tempo: TempoPlan,
    pub pitch: PitchPlan,
    pub cache_key: PreviewCacheKey,
    pub estimated_buffer_bytes: u64,
    pub estimated_render_cost_ms: u32,
    pub warnings: Vec<String>,
}

pub fn build_preview_render_plan(
    asset: &MediaAssetMeta,
    host: &HostTransportContext,
    tempo_policy: &TempoSyncPolicy,
    pitch_policy: &PitchSyncPolicy,
    tempo_quant_step_milli: u32,
    pitch_quant_step_cents: u32,
) -> Result<PreviewRenderPlan, PreviewCacheSpecError> {
    asset.validate()?;
    host.validate()?;
    tempo_policy.validate()?;
    pitch_policy.validate()?;

    let mut warnings = Vec::new();
    let tempo = compute_tempo_plan(asset, host, tempo_policy, &mut warnings)?;
    let pitch = compute_pitch_plan(asset, host, pitch_policy, &mut warnings)?;

    let effective_algorithm = resolve_final_algorithm(asset, tempo_policy, &tempo, &pitch);
    let mut final_tempo = tempo;
    final_tempo.algorithm = effective_algorithm;

    let cache_key = PreviewCacheKey::from_plans(
        asset,
        host.host_sample_rate,
        &final_tempo,
        &pitch,
        tempo_quant_step_milli,
        pitch_quant_step_cents,
    )?;

    let bytes_per_sample = 4_u64;
    let estimated_buffer_bytes = final_tempo
        .launch
        .output_frames
        .saturating_mul(u64::from(asset.channels))
        .saturating_mul(bytes_per_sample);

    let base_ms = (final_tempo.launch.output_duration_ms / 25).max(1);
    let alg_factor = u64::from(final_tempo.algorithm.cost_multiplier_milli());
    let formant_extra = if pitch.preserve_formant {
        1_250_u64
    } else {
        1_000_u64
    };
    let estimated_render_cost_ms = ((base_ms
        .saturating_mul(alg_factor)
        .saturating_mul(formant_extra))
        / 1_000_000)
        .clamp(1, 60_000) as u32;

    Ok(PreviewRenderPlan {
        asset_id: asset.asset_id.clone(),
        tempo: final_tempo,
        pitch,
        cache_key,
        estimated_buffer_bytes,
        estimated_render_cost_ms,
        warnings,
    })
}

fn compute_tempo_plan(
    asset: &MediaAssetMeta,
    host: &HostTransportContext,
    policy: &TempoSyncPolicy,
    warnings: &mut Vec<String>,
) -> Result<TempoPlan, PreviewCacheSpecError> {
    let target_bpm = match policy.mode {
        TempoSyncMode::CustomBpm => match policy.custom_bpm {
            Some(bpm) => bpm,
            None => host.host_bpm,
        },
        _ => host.host_bpm,
    };

    let mut bypass_reason = None;
    let source_bpm = asset.effective_bpm(policy.infer_bpm_from_bars);

    if policy.mode == TempoSyncMode::Raw {
        bypass_reason = Some(TempoBypassReason::ModeRaw);
    } else if !asset.is_loop && !policy.sync_one_shots {
        bypass_reason = Some(TempoBypassReason::NonLoopOneShotBypass);
    } else if source_bpm.is_none() {
        bypass_reason = Some(TempoBypassReason::MissingTempoMetadata);
        warnings.push(String::from(
            "素材缺少速度元数据且无法按小节推导，已回退原速试听",
        ));
    } else if asset.source_bpm.is_some() && asset.bpm_confidence < policy.min_bpm_confidence {
        bypass_reason = Some(TempoBypassReason::LowTempoConfidence);
        warnings.push(String::from("素材速度检测置信度低于阈值，已回退原速试听"));
    }

    let (raw_ratio, mut effective_ratio, octave_factor, clamped) = if bypass_reason.is_some() {
        (1.0, 1.0, 1.0, false)
    } else {
        let src = match source_bpm {
            Some(v) => v,
            None => target_bpm,
        };
        let base_ratio = target_bpm / src;
        let (candidate_ratio, oct) = match policy.mode {
            TempoSyncMode::HalfTime => (base_ratio * 0.5, 0.5),
            TempoSyncMode::DoubleTime => (base_ratio * 2.0, 2.0),
            TempoSyncMode::SmartOctaveMatch => {
                if base_ratio < policy.smart_octave_low_threshold {
                    (base_ratio * 2.0, 2.0)
                } else if base_ratio > policy.smart_octave_high_threshold {
                    (base_ratio * 0.5, 0.5)
                } else {
                    (base_ratio, 1.0)
                }
            }
            _ => (base_ratio, 1.0),
        };

        if candidate_ratio < policy.min_stretch_ratio || candidate_ratio > policy.max_stretch_ratio
        {
            if policy.clamp_out_of_bounds {
                let bounded =
                    candidate_ratio.clamp(policy.min_stretch_ratio, policy.max_stretch_ratio);
                warnings.push(String::from("时间拉伸倍率超出安全范围，已钳位至边界值"));
                (candidate_ratio, bounded, oct, true)
            } else {
                return Err(PreviewCacheSpecError::StretchRatioOutOfBounds {
                    ratio: format!("{:.4}", candidate_ratio),
                    min_ratio: format!("{:.4}", policy.min_stretch_ratio),
                    max_ratio: format!("{:.4}", policy.max_stretch_ratio),
                });
            }
        } else {
            (candidate_ratio, candidate_ratio, oct, false)
        }
    };

    if bypass_reason.is_none() && (effective_ratio - 1.0).abs() <= policy.unity_tolerance {
        effective_ratio = 1.0;
        bypass_reason = Some(TempoBypassReason::RatioNearUnity);
    }

    let resample_scale = f64::from(host.host_sample_rate) / f64::from(asset.sample_rate);
    let output_frames = ((asset.total_frames as f64 * resample_scale) / effective_ratio)
        .round()
        .max(1.0) as u64;
    let output_duration_ms = ((output_frames as f64 * 1000.0) / f64::from(host.host_sample_rate))
        .round()
        .max(1.0) as u64;

    let launch = compute_launch_schedule(
        host,
        policy.launch_quantize,
        asset.is_loop,
        output_frames,
        output_duration_ms,
    );

    let applied_bpm = match source_bpm {
        Some(src) if bypass_reason.is_none() => src * effective_ratio,
        Some(src) => src,
        None => target_bpm,
    };

    Ok(TempoPlan {
        applied_bpm,
        source_bpm_used: source_bpm,
        raw_ratio,
        effective_ratio,
        octave_factor,
        clamped,
        algorithm: TimeStretchAlgorithm::Bypass,
        bypass_reason,
        launch,
    })
}

fn compute_launch_schedule(
    host: &HostTransportContext,
    quantize: LaunchQuantize,
    is_loop: bool,
    output_frames: u64,
    output_duration_ms: u64,
) -> LaunchSchedule {
    if !host.is_playing || quantize == LaunchQuantize::Immediate {
        return LaunchSchedule {
            delay_beats: 0.0,
            delay_frames: 0,
            entry_offset_frames: 0,
            output_frames,
            output_duration_ms,
        };
    }

    let bar_beats = host.time_signature.quarter_beats_per_bar();
    let grid_beats = match quantize {
        LaunchQuantize::Immediate => 0.0,
        LaunchQuantize::NextSixteenth => 0.25,
        LaunchQuantize::NextBeat => 1.0,
        LaunchQuantize::NextHalfBar => (bar_beats * 0.5).max(0.5),
        LaunchQuantize::NextBar => bar_beats,
    };

    let pos_in_bar = host.beat_in_bar.rem_euclid(bar_beats);
    let rem = pos_in_bar.rem_euclid(grid_beats);
    let delay_beats = if rem <= 1e-6 || (grid_beats - rem).abs() <= 1e-6 {
        0.0
    } else {
        grid_beats - rem
    };

    let frames_per_beat = (60.0 / host.host_bpm) * f64::from(host.host_sample_rate);
    let delay_frames = (delay_beats * frames_per_beat).round().max(0.0) as u64;

    let entry_offset_frames = if is_loop && output_frames > 0 {
        let target_beat_in_bar = (pos_in_bar + delay_beats).rem_euclid(bar_beats);
        let raw_offset = (target_beat_in_bar * frames_per_beat).round().max(0.0) as u64;
        raw_offset % output_frames
    } else {
        0
    };

    LaunchSchedule {
        delay_beats,
        delay_frames,
        entry_offset_frames,
        output_frames,
        output_duration_ms,
    }
}

fn compute_pitch_plan(
    asset: &MediaAssetMeta,
    host: &HostTransportContext,
    policy: &PitchSyncPolicy,
    warnings: &mut Vec<String>,
) -> Result<PitchPlan, PreviewCacheSpecError> {
    let mut bypass_reason = None;
    let mut auto_semitones: i16 = 0;

    if policy.mode == KeyMatchMode::Off {
        bypass_reason = Some(PitchBypassReason::ModeOff);
    } else if asset.is_percussive && policy.bypass_percussive {
        bypass_reason = Some(PitchBypassReason::PercussiveBypass);
    } else if asset.source_key.is_none() || host.host_key.is_none() {
        bypass_reason = Some(PitchBypassReason::MissingKeyMetadata);
    } else if asset.key_confidence < policy.min_key_confidence {
        bypass_reason = Some(PitchBypassReason::LowKeyConfidence);
        warnings.push(String::from("素材调性检测置信度低于阈值，已跳过自动移调"));
    } else if let (Some(src_key), Some(host_key)) = (asset.source_key, host.host_key) {
        match policy.mode {
            KeyMatchMode::Off => {}
            KeyMatchMode::RelativeKeyCompatible => {
                if src_key.is_relative_compatible(host_key) {
                    bypass_reason = Some(PitchBypassReason::RelativeKeyAlreadyCompatible);
                } else {
                    let src_rel = src_key
                        .relative_major_root()
                        .pitch_or_fallback(src_key.root);
                    let host_rel = host_key
                        .relative_major_root()
                        .pitch_or_fallback(host_key.root);
                    auto_semitones = shortest_semitone_delta(src_rel, host_rel);
                }
            }
            KeyMatchMode::ExactRoot | KeyMatchMode::ParallelRoot => {
                auto_semitones = shortest_semitone_delta(src_key.root, host_key.root);
            }
        }
    }

    let raw_semitones = auto_semitones + policy.manual_semitone_offset;
    let cents = policy.manual_cents_offset;

    let (semitones, clamped) =
        if raw_semitones < policy.min_semitone_shift || raw_semitones > policy.max_semitone_shift {
            if policy.clamp_out_of_bounds {
                warnings.push(String::from("目标移调半音数超出范围，已钳位至边界值"));
                (
                    raw_semitones.clamp(policy.min_semitone_shift, policy.max_semitone_shift),
                    true,
                )
            } else {
                return Err(PreviewCacheSpecError::PitchShiftOutOfBounds {
                    semitones: raw_semitones,
                    cents,
                });
            }
        } else {
            (raw_semitones, false)
        };

    let total_cents = i32::from(semitones) * 100 + i32::from(cents);
    if total_cents == 0 && bypass_reason.is_none() {
        bypass_reason = Some(PitchBypassReason::ZeroShiftRequired);
    }

    let pitch_ratio = if total_cents == 0 {
        1.0
    } else {
        2.0_f64.powf(f64::from(total_cents) / 1200.0)
    };

    let preserve_formant = total_cents != 0
        && (policy.preserve_formant_always
            || (policy.preserve_formant_for_vocals
                && matches!(
                    asset.category,
                    AssetCategory::Vocal | AssetCategory::Instrument
                )));

    Ok(PitchPlan {
        semitones,
        cents,
        total_cents,
        pitch_ratio,
        preserve_formant,
        clamped,
        bypass_reason,
    })
}

fn resolve_final_algorithm(
    asset: &MediaAssetMeta,
    policy: &TempoSyncPolicy,
    tempo: &TempoPlan,
    pitch: &PitchPlan,
) -> TimeStretchAlgorithm {
    let tempo_active = (tempo.effective_ratio - 1.0).abs() > policy.unity_tolerance;
    let pitch_active = pitch.total_cents != 0;
    if !tempo_active && !pitch_active {
        return TimeStretchAlgorithm::Bypass;
    }
    if let Some(preferred) = policy.preferred_algorithm {
        return preferred;
    }
    if pitch.preserve_formant {
        return TimeStretchAlgorithm::ComplexFormant;
    }
    if asset.is_percussive {
        return TimeStretchAlgorithm::TransientSlice;
    }
    match asset.category {
        AssetCategory::Fx => TimeStretchAlgorithm::GranularAmbient,
        AssetCategory::Vocal => TimeStretchAlgorithm::ComplexFormant,
        AssetCategory::Loop | AssetCategory::Stem | AssetCategory::Instrument => {
            TimeStretchAlgorithm::ElasticPro
        }
        AssetCategory::OneShot => TimeStretchAlgorithm::ResampleVarispeed,
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PreviewCacheConfig {
    pub max_memory_bytes: u64,
    pub max_disk_bytes: u64,
    pub max_entries: usize,
    pub max_single_entry_bytes: u64,
    pub ttl_ticks: u64,
    pub eviction_policy: EvictionPolicy,
    pub hot_pin_min_hits: u64,
    pub allow_disk_spillover: bool,
    pub tempo_quant_step_milli: u32,
    pub pitch_quant_step_cents: u32,
}

impl PreviewCacheConfig {
    pub fn studio_default() -> Self {
        Self {
            max_memory_bytes: 64 * 1024 * 1024,
            max_disk_bytes: 512 * 1024 * 1024,
            max_entries: 512,
            max_single_entry_bytes: 16 * 1024 * 1024,
            ttl_ticks: 3_600,
            eviction_policy: EvictionPolicy::WeightedCostAware,
            hot_pin_min_hits: 4,
            allow_disk_spillover: true,
            tempo_quant_step_milli: 5,
            pitch_quant_step_cents: 5,
        }
    }

    pub fn validate(&self) -> Result<(), PreviewCacheSpecError> {
        if self.max_memory_bytes == 0 {
            return Err(PreviewCacheSpecError::InvalidCacheBudget {
                reason: String::from("内存缓存预算上限必须大于零"),
            });
        }
        if self.max_entries == 0 {
            return Err(PreviewCacheSpecError::InvalidCacheBudget {
                reason: String::from("最大缓存条目数必须大于零"),
            });
        }
        if self.max_single_entry_bytes == 0 || self.max_single_entry_bytes > self.max_memory_bytes {
            return Err(PreviewCacheSpecError::InvalidCacheBudget {
                reason: String::from("单条目体积上限必须大于零且不超过内存总预算"),
            });
        }
        if self.ttl_ticks == 0 {
            return Err(PreviewCacheSpecError::InvalidCacheBudget {
                reason: String::from("缓存生存周期必须大于零"),
            });
        }
        if self.tempo_quant_step_milli == 0 || self.pitch_quant_step_cents == 0 {
            return Err(PreviewCacheSpecError::InvalidQuantizeStep { step_milli: 0 });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PreviewCacheEntry {
    pub key: PreviewCacheKey,
    pub tier: CacheTier,
    pub byte_size: u64,
    pub render_cost_ms: u32,
    pub created_tick: u64,
    pub last_access_tick: u64,
    pub hit_count: u64,
    pub pinned_ref_count: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CacheLookupOutcome {
    HitMemory,
    HitDiskPromoted,
    HitDiskDirect,
    Miss,
    Expired,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CacheInsertOutcome {
    pub fingerprint: u64,
    pub tier: CacheTier,
    pub evicted_fingerprints: Vec<u64>,
    pub demoted_fingerprints: Vec<u64>,
    pub replaced_existing: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CacheStats {
    pub memory_bytes_used: u64,
    pub disk_bytes_used: u64,
    pub total_entries: usize,
    pub memory_entries: usize,
    pub disk_entries: usize,
    pub pinned_entries: usize,
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
    pub demotions: u64,
    pub promotions: u64,
    pub expirations: u64,
    pub invalidations: u64,
}

impl CacheStats {
    pub fn hit_rate_permille(&self) -> u32 {
        let total = self.hits.saturating_add(self.misses);
        if total == 0 {
            return 0;
        }
        ((self.hits.saturating_mul(1000)) / total) as u32
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CacheAuditReport {
    pub is_healthy: bool,
    pub stats: CacheStats,
    pub violations: Vec<String>,
    pub state_checksum: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PreviewCacheStore {
    config: PreviewCacheConfig,
    entries: BTreeMap<u64, PreviewCacheEntry>,
    asset_index: BTreeMap<String, BTreeSet<u64>>,
    memory_bytes_used: u64,
    disk_bytes_used: u64,
    hits: u64,
    misses: u64,
    evictions: u64,
    demotions: u64,
    promotions: u64,
    expirations: u64,
    invalidations: u64,
}

impl PreviewCacheStore {
    pub fn new(config: PreviewCacheConfig) -> Result<Self, PreviewCacheSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            entries: BTreeMap::new(),
            asset_index: BTreeMap::new(),
            memory_bytes_used: 0,
            disk_bytes_used: 0,
            hits: 0,
            misses: 0,
            evictions: 0,
            demotions: 0,
            promotions: 0,
            expirations: 0,
            invalidations: 0,
        })
    }

    pub fn config(&self) -> &PreviewCacheConfig {
        &self.config
    }

    pub fn contains_fingerprint(&self, fingerprint: u64) -> bool {
        self.entries.contains_key(&fingerprint)
    }

    pub fn get_entry(&self, fingerprint: u64) -> Option<&PreviewCacheEntry> {
        self.entries.get(&fingerprint)
    }

    pub fn lookup(
        &mut self,
        fingerprint: u64,
        now_tick: u64,
    ) -> Result<(CacheLookupOutcome, Option<PreviewCacheEntry>), PreviewCacheSpecError> {
        let is_expired = match self.entries.get(&fingerprint) {
            Some(entry) => {
                entry.pinned_ref_count == 0
                    && now_tick.saturating_sub(entry.last_access_tick) > self.config.ttl_ticks
            }
            None => {
                self.misses = self.misses.saturating_add(1);
                return Ok((CacheLookupOutcome::Miss, None));
            }
        };

        if is_expired {
            self.remove_entry_internal(fingerprint);
            self.expirations = self.expirations.saturating_add(1);
            self.misses = self.misses.saturating_add(1);
            return Ok((CacheLookupOutcome::Expired, None));
        }

        let current_tier = match self.entries.get(&fingerprint) {
            Some(e) => e.tier,
            None => return Ok((CacheLookupOutcome::Miss, None)),
        };

        let mut outcome = CacheLookupOutcome::HitMemory;
        if current_tier == CacheTier::DiskWarm {
            let need_bytes = match self.entries.get(&fingerprint) {
                Some(e) => e.byte_size,
                None => 0,
            };
            let mut evicted = Vec::new();
            let mut demoted = Vec::new();
            if self
                .ensure_memory_capacity(
                    need_bytes,
                    now_tick,
                    Some(fingerprint),
                    &mut evicted,
                    &mut demoted,
                )
                .is_ok()
            {
                if let Some(entry) = self.entries.get_mut(&fingerprint) {
                    entry.tier = CacheTier::MemoryHot;
                    self.disk_bytes_used = self.disk_bytes_used.saturating_sub(entry.byte_size);
                    self.memory_bytes_used = self.memory_bytes_used.saturating_add(entry.byte_size);
                    self.promotions = self.promotions.saturating_add(1);
                    outcome = CacheLookupOutcome::HitDiskPromoted;
                }
            } else {
                outcome = CacheLookupOutcome::HitDiskDirect;
            }
        }

        let snapshot = if let Some(entry) = self.entries.get_mut(&fingerprint) {
            entry.last_access_tick = now_tick;
            entry.hit_count = entry.hit_count.saturating_add(1);
            Some(entry.clone())
        } else {
            None
        };
        self.hits = self.hits.saturating_add(1);
        Ok((outcome, snapshot))
    }

    pub fn insert(
        &mut self,
        key: PreviewCacheKey,
        byte_size: u64,
        render_cost_ms: u32,
        now_tick: u64,
        pin_active: bool,
    ) -> Result<CacheInsertOutcome, PreviewCacheSpecError> {
        key.verify_fingerprint()?;
        if byte_size > self.config.max_single_entry_bytes {
            return Err(PreviewCacheSpecError::EntryTooLargeForCache {
                entry_bytes: byte_size,
                limit_bytes: self.config.max_single_entry_bytes,
            });
        }

        let fp = key.fingerprint;
        let replaced_existing = self.entries.contains_key(&fp);
        if replaced_existing {
            self.remove_entry_internal(fp);
        }

        let mut evicted_fingerprints = Vec::new();
        let mut demoted_fingerprints = Vec::new();

        while self.entries.len() >= self.config.max_entries {
            if let Some(victim_fp) = self.select_eviction_victim(None, None, now_tick) {
                self.remove_entry_internal(victim_fp);
                self.evictions = self.evictions.saturating_add(1);
                evicted_fingerprints.push(victim_fp);
            } else {
                return Err(PreviewCacheSpecError::InsufficientEvictableSpace {
                    required_bytes: byte_size,
                    available_bytes: self
                        .config
                        .max_memory_bytes
                        .saturating_sub(self.memory_bytes_used),
                });
            }
        }

        self.ensure_memory_capacity(
            byte_size,
            now_tick,
            None,
            &mut evicted_fingerprints,
            &mut demoted_fingerprints,
        )?;

        let tier = if pin_active {
            CacheTier::PinnedActive
        } else {
            CacheTier::MemoryHot
        };

        let entry = PreviewCacheEntry {
            key: key.clone(),
            tier,
            byte_size,
            render_cost_ms,
            created_tick: now_tick,
            last_access_tick: now_tick,
            hit_count: 1,
            pinned_ref_count: u32::from(pin_active),
        };

        self.memory_bytes_used = self.memory_bytes_used.saturating_add(byte_size);
        self.asset_index.entry(key.asset_id).or_default().insert(fp);
        self.entries.insert(fp, entry);

        Ok(CacheInsertOutcome {
            fingerprint: fp,
            tier,
            evicted_fingerprints,
            demoted_fingerprints,
            replaced_existing,
        })
    }

    pub fn pin_entry(&mut self, fingerprint: u64) -> Result<u32, PreviewCacheSpecError> {
        let entry = self
            .entries
            .get_mut(&fingerprint)
            .ok_or(PreviewCacheSpecError::EntryNotFound { fingerprint })?;
        entry.pinned_ref_count = entry.pinned_ref_count.saturating_add(1);
        if entry.tier == CacheTier::DiskWarm {
            self.disk_bytes_used = self.disk_bytes_used.saturating_sub(entry.byte_size);
            self.memory_bytes_used = self.memory_bytes_used.saturating_add(entry.byte_size);
            self.promotions = self.promotions.saturating_add(1);
        }
        entry.tier = CacheTier::PinnedActive;
        Ok(entry.pinned_ref_count)
    }

    pub fn unpin_entry(&mut self, fingerprint: u64) -> Result<u32, PreviewCacheSpecError> {
        let entry = self
            .entries
            .get_mut(&fingerprint)
            .ok_or(PreviewCacheSpecError::EntryNotFound { fingerprint })?;
        entry.pinned_ref_count = entry.pinned_ref_count.saturating_sub(1);
        if entry.pinned_ref_count == 0 && entry.tier == CacheTier::PinnedActive {
            entry.tier = CacheTier::MemoryHot;
        }
        Ok(entry.pinned_ref_count)
    }

    pub fn invalidate_asset(&mut self, asset_id: &str) -> Vec<u64> {
        let fps: Vec<u64> = match self.asset_index.get(asset_id) {
            Some(set) => set.iter().copied().collect(),
            None => Vec::new(),
        };
        let mut removed = Vec::new();
        for fp in fps {
            if self.remove_entry_internal(fp) {
                self.invalidations = self.invalidations.saturating_add(1);
                removed.push(fp);
            }
        }
        removed
    }

    pub fn purge_expired(&mut self, now_tick: u64) -> Vec<u64> {
        let expired: Vec<u64> = self
            .entries
            .iter()
            .filter_map(|(&fp, entry)| {
                if entry.pinned_ref_count == 0
                    && now_tick.saturating_sub(entry.last_access_tick) > self.config.ttl_ticks
                {
                    Some(fp)
                } else {
                    None
                }
            })
            .collect();
        for &fp in &expired {
            if self.remove_entry_internal(fp) {
                self.expirations = self.expirations.saturating_add(1);
            }
        }
        expired
    }

    pub fn stats(&self) -> CacheStats {
        let mut memory_entries = 0_usize;
        let mut disk_entries = 0_usize;
        let mut pinned_entries = 0_usize;
        for entry in self.entries.values() {
            match entry.tier {
                CacheTier::MemoryHot => memory_entries += 1,
                CacheTier::DiskWarm => disk_entries += 1,
                CacheTier::PinnedActive => {
                    memory_entries += 1;
                    pinned_entries += 1;
                }
            }
        }
        CacheStats {
            memory_bytes_used: self.memory_bytes_used,
            disk_bytes_used: self.disk_bytes_used,
            total_entries: self.entries.len(),
            memory_entries,
            disk_entries,
            pinned_entries,
            hits: self.hits,
            misses: self.misses,
            evictions: self.evictions,
            demotions: self.demotions,
            promotions: self.promotions,
            expirations: self.expirations,
            invalidations: self.invalidations,
        }
    }

    pub fn audit(&self) -> CacheAuditReport {
        let mut violations = Vec::new();
        let mut computed_mem = 0_u64;
        let mut computed_disk = 0_u64;
        let mut checksum = FNV1A_OFFSET_BASIS;

        for (&fp, entry) in &self.entries {
            if entry.key.fingerprint != fp {
                violations.push(format!("缓存键索引指纹 {:016x} 与条目指纹不一致", fp));
            }
            if entry.key.verify_fingerprint().is_err() {
                violations.push(format!("缓存条目 {:016x} 指纹自检失败", fp));
            }
            if entry.tier == CacheTier::PinnedActive && entry.pinned_ref_count == 0 {
                violations.push(format!("活跃锁定条目 {:016x} 的引用计数为零", fp));
            }
            if entry.tier == CacheTier::DiskWarm && entry.pinned_ref_count > 0 {
                violations.push(format!("磁盘温层条目 {:016x} 不应持有活跃锁定计数", fp));
            }
            match entry.tier {
                CacheTier::MemoryHot | CacheTier::PinnedActive => {
                    computed_mem = computed_mem.saturating_add(entry.byte_size);
                }
                CacheTier::DiskWarm => {
                    computed_disk = computed_disk.saturating_add(entry.byte_size);
                }
            }
            checksum = fnv1a_u64(checksum, fp);
            checksum = fnv1a_u64(checksum, entry.byte_size);
            checksum = fnv1a_u64(checksum, entry.hit_count);
            checksum = fnv1a_u32(checksum, entry.pinned_ref_count);
        }

        if computed_mem != self.memory_bytes_used {
            violations.push(format!(
                "内存占用统计不一致：记账 {} 字节，实算 {} 字节",
                self.memory_bytes_used, computed_mem
            ));
        }
        if computed_disk != self.disk_bytes_used {
            violations.push(format!(
                "磁盘占用统计不一致：记账 {} 字节，实算 {} 字节",
                self.disk_bytes_used, computed_disk
            ));
        }
        if self.memory_bytes_used > self.config.max_memory_bytes {
            violations.push(format!(
                "内存缓存占用 {} 字节超过预算上限 {} 字节",
                self.memory_bytes_used, self.config.max_memory_bytes
            ));
        }
        if self.disk_bytes_used > self.config.max_disk_bytes {
            violations.push(format!(
                "磁盘缓存占用 {} 字节超过预算上限 {} 字节",
                self.disk_bytes_used, self.config.max_disk_bytes
            ));
        }
        if self.entries.len() > self.config.max_entries {
            violations.push(format!(
                "缓存条目总数 {} 超过上限 {}",
                self.entries.len(),
                self.config.max_entries
            ));
        }

        let stats = self.stats();
        CacheAuditReport {
            is_healthy: violations.is_empty(),
            stats,
            violations,
            state_checksum: checksum,
        }
    }

    fn ensure_memory_capacity(
        &mut self,
        required_bytes: u64,
        now_tick: u64,
        exclude_fp: Option<u64>,
        evicted: &mut Vec<u64>,
        demoted: &mut Vec<u64>,
    ) -> Result<(), PreviewCacheSpecError> {
        while self.memory_bytes_used.saturating_add(required_bytes) > self.config.max_memory_bytes {
            let victim =
                self.select_eviction_victim(Some(CacheTier::MemoryHot), exclude_fp, now_tick);
            let victim_fp = match victim {
                Some(fp) => fp,
                None => {
                    return Err(PreviewCacheSpecError::InsufficientEvictableSpace {
                        required_bytes,
                        available_bytes: self
                            .config
                            .max_memory_bytes
                            .saturating_sub(self.memory_bytes_used),
                    });
                }
            };

            let victim_bytes = match self.entries.get(&victim_fp) {
                Some(e) => e.byte_size,
                None => 0,
            };

            let can_spill =
                self.config.allow_disk_spillover && victim_bytes <= self.config.max_disk_bytes;

            if can_spill {
                while self.disk_bytes_used.saturating_add(victim_bytes) > self.config.max_disk_bytes
                {
                    if let Some(disk_victim) =
                        self.select_eviction_victim(Some(CacheTier::DiskWarm), exclude_fp, now_tick)
                    {
                        self.remove_entry_internal(disk_victim);
                        self.evictions = self.evictions.saturating_add(1);
                        evicted.push(disk_victim);
                    } else {
                        break;
                    }
                }
            }

            if can_spill
                && self.disk_bytes_used.saturating_add(victim_bytes) <= self.config.max_disk_bytes
            {
                if let Some(entry) = self.entries.get_mut(&victim_fp) {
                    entry.tier = CacheTier::DiskWarm;
                    self.memory_bytes_used = self.memory_bytes_used.saturating_sub(entry.byte_size);
                    self.disk_bytes_used = self.disk_bytes_used.saturating_add(entry.byte_size);
                    self.demotions = self.demotions.saturating_add(1);
                    demoted.push(victim_fp);
                }
            } else {
                self.remove_entry_internal(victim_fp);
                self.evictions = self.evictions.saturating_add(1);
                evicted.push(victim_fp);
            }
        }
        Ok(())
    }

    fn select_eviction_victim(
        &self,
        tier_filter: Option<CacheTier>,
        exclude_fp: Option<u64>,
        now_tick: u64,
    ) -> Option<u64> {
        let mut best_fp: Option<u64> = None;
        let mut best_score: (u64, u64, u64) = (u64::MAX, u64::MAX, u64::MAX);

        for (&fp, entry) in &self.entries {
            if Some(fp) == exclude_fp {
                continue;
            }
            if entry.pinned_ref_count > 0 || entry.tier == CacheTier::PinnedActive {
                continue;
            }
            if let Some(req_tier) = tier_filter
                && entry.tier != req_tier
            {
                continue;
            }

            let score = match self.config.eviction_policy {
                EvictionPolicy::Lru => (entry.last_access_tick, entry.hit_count, fp),
                EvictionPolicy::Lfu => (entry.hit_count, entry.last_access_tick, fp),
                EvictionPolicy::WeightedCostAware => {
                    let age = now_tick.saturating_sub(entry.last_access_tick).max(1);
                    let hot_bonus = if entry.hit_count >= self.config.hot_pin_min_hits {
                        4_u64
                    } else {
                        1_u64
                    };
                    let value_num = entry
                        .hit_count
                        .saturating_mul(u64::from(entry.render_cost_ms).max(1))
                        .saturating_mul(hot_bonus)
                        .saturating_mul(1024);
                    let denom = age.saturating_mul((entry.byte_size / 4096).max(1));
                    let retention_score = value_num / denom.max(1);
                    (retention_score, entry.last_access_tick, fp)
                }
            };

            if best_fp.is_none() || score < best_score {
                best_fp = Some(fp);
                best_score = score;
            }
        }

        best_fp
    }

    fn remove_entry_internal(&mut self, fingerprint: u64) -> bool {
        let entry = match self.entries.remove(&fingerprint) {
            Some(e) => e,
            None => return false,
        };
        match entry.tier {
            CacheTier::MemoryHot | CacheTier::PinnedActive => {
                self.memory_bytes_used = self.memory_bytes_used.saturating_sub(entry.byte_size);
            }
            CacheTier::DiskWarm => {
                self.disk_bytes_used = self.disk_bytes_used.saturating_sub(entry.byte_size);
            }
        }
        let remove_key = if let Some(set) = self.asset_index.get_mut(&entry.key.asset_id) {
            set.remove(&fingerprint);
            set.is_empty()
        } else {
            false
        };
        if remove_key {
            self.asset_index.remove(&entry.key.asset_id);
        }
        true
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PrefetchPolicy {
    pub lookahead_count: usize,
    pub lookbehind_count: usize,
    pub max_prefetch_bytes_budget: u64,
    pub skip_cached_entries: bool,
    pub prioritize_forward: bool,
}

impl PrefetchPolicy {
    pub fn studio_default() -> Self {
        Self {
            lookahead_count: 3,
            lookbehind_count: 1,
            max_prefetch_bytes_budget: 24 * 1024 * 1024,
            skip_cached_entries: true,
            prioritize_forward: true,
        }
    }

    pub fn validate(&self) -> Result<(), PreviewCacheSpecError> {
        if self.lookahead_count == 0 && self.lookbehind_count == 0 {
            return Err(PreviewCacheSpecError::InvalidPrefetchWindow {
                reason: String::from("前瞻与回看预取窗口不能同时为零"),
            });
        }
        if self.max_prefetch_bytes_budget == 0 {
            return Err(PreviewCacheSpecError::InvalidPrefetchWindow {
                reason: String::from("单次预取字节预算必须大于零"),
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct PrefetchCandidate {
    pub list_index: usize,
    pub priority_rank: u32,
    pub plan: PreviewRenderPlan,
}

#[derive(Clone, PartialEq, Debug)]
pub struct PrefetchPlan {
    pub anchor_index: usize,
    pub candidates: Vec<PrefetchCandidate>,
    pub skipped_cached_count: usize,
    pub skipped_over_budget_count: usize,
    pub total_planned_bytes: u64,
}

pub fn build_browser_prefetch_plan(
    browser_items: &[MediaAssetMeta],
    selected_index: usize,
    host: &HostTransportContext,
    tempo_policy: &TempoSyncPolicy,
    pitch_policy: &PitchSyncPolicy,
    prefetch_policy: &PrefetchPolicy,
    cache: &PreviewCacheStore,
) -> Result<PrefetchPlan, PreviewCacheSpecError> {
    prefetch_policy.validate()?;
    host.validate()?;
    tempo_policy.validate()?;
    pitch_policy.validate()?;

    if browser_items.is_empty() || selected_index >= browser_items.len() {
        return Err(PreviewCacheSpecError::InvalidPrefetchWindow {
            reason: String::from("浏览器选中索引越界或列表为空"),
        });
    }

    let mut ordered_indices: Vec<usize> = Vec::new();
    let max_step = prefetch_policy
        .lookahead_count
        .max(prefetch_policy.lookbehind_count);

    for step in 1..=max_step {
        if prefetch_policy.prioritize_forward {
            if step <= prefetch_policy.lookahead_count
                && selected_index + step < browser_items.len()
            {
                ordered_indices.push(selected_index + step);
            }
            if step <= prefetch_policy.lookbehind_count && selected_index >= step {
                ordered_indices.push(selected_index - step);
            }
        } else {
            if step <= prefetch_policy.lookbehind_count && selected_index >= step {
                ordered_indices.push(selected_index - step);
            }
            if step <= prefetch_policy.lookahead_count
                && selected_index + step < browser_items.len()
            {
                ordered_indices.push(selected_index + step);
            }
        }
    }

    let cfg = cache.config();
    let mut candidates = Vec::new();
    let mut skipped_cached_count = 0_usize;
    let mut skipped_over_budget_count = 0_usize;
    let mut total_planned_bytes = 0_u64;
    let mut rank = 1_u32;

    for idx in ordered_indices {
        let asset = &browser_items[idx];
        let plan = build_preview_render_plan(
            asset,
            host,
            tempo_policy,
            pitch_policy,
            cfg.tempo_quant_step_milli,
            cfg.pitch_quant_step_cents,
        )?;
        if prefetch_policy.skip_cached_entries
            && cache.contains_fingerprint(plan.cache_key.fingerprint)
        {
            skipped_cached_count += 1;
            continue;
        }
        if plan.estimated_buffer_bytes > cfg.max_single_entry_bytes
            || total_planned_bytes.saturating_add(plan.estimated_buffer_bytes)
                > prefetch_policy.max_prefetch_bytes_budget
        {
            skipped_over_budget_count += 1;
            continue;
        }
        total_planned_bytes = total_planned_bytes.saturating_add(plan.estimated_buffer_bytes);
        candidates.push(PrefetchCandidate {
            list_index: idx,
            priority_rank: rank,
            plan,
        });
        rank = rank.saturating_add(1);
    }

    Ok(PrefetchPlan {
        anchor_index: selected_index,
        candidates,
        skipped_cached_count,
        skipped_over_budget_count,
        total_planned_bytes,
    })
}

trait OptionPitchExt {
    fn pitch_or_fallback(self, fallback: PitchClass) -> PitchClass;
}

impl OptionPitchExt for Option<PitchClass> {
    fn pitch_or_fallback(self, fallback: PitchClass) -> PitchClass {
        match self {
            Some(v) => v,
            None => fallback,
        }
    }
}

fn shortest_semitone_delta(from: PitchClass, to: PitchClass) -> i16 {
    let raw = (to.to_semitone() - from.to_semitone()).rem_euclid(12);
    if raw > 6 { raw - 12 } else { raw }
}

fn validate_bpm(field: &str, bpm: f64) -> Result<(), PreviewCacheSpecError> {
    if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        return Err(PreviewCacheSpecError::InvalidBpm {
            field: String::from(field),
            bpm: format!("{:.4}", bpm),
        });
    }
    Ok(())
}

fn validate_confidence(field: &str, value: f64) -> Result<(), PreviewCacheSpecError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(PreviewCacheSpecError::InvalidConfidence {
            field: String::from(field),
            value: format!("{:.4}", value),
        });
    }
    Ok(())
}

fn quantize_u32(value: u32, step: u32) -> u32 {
    let half = step / 2;
    ((value.saturating_add(half)) / step).saturating_mul(step)
}

fn quantize_i32(value: i32, step: i32) -> i32 {
    let half = step / 2;
    if value >= 0 {
        ((value + half) / step) * step
    } else {
        ((value - half) / step) * step
    }
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv1a_u8(hash: u64, value: u8) -> u64 {
    fnv1a_bytes(hash, &[value])
}

fn fnv1a_u16(hash: u64, value: u16) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_u32(hash: u64, value: u32) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

#[cfg(test)]
mod tests;
