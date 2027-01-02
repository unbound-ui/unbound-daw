use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_SEMITONE_SHIFT: i32 = 48;
const MIN_SEMITONE_SHIFT: i32 = -48;
const MAX_FINE_CENTS: f64 = 100.0;
const MIN_FINE_CENTS: f64 = -100.0;
const MAX_FORMANT_SEMITONES: f64 = 24.0;
const MIN_FORMANT_SEMITONES: f64 = -24.0;
const MAX_TOTAL_CENTS: f64 = 4900.0;
const MIN_TOTAL_CENTS: f64 = -4900.0;
const MAX_ENVELOPE_POINTS: usize = 512;
const MAX_ALGORITHM_HISTORY: usize = 128;
const MAX_KEY_CHANGES: usize = 256;
const MIN_SAMPLE_RATE_HZ: u32 = 8000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_LOW_FREQ_PROTECT_HZ: f64 = 1000.0;
const MIN_LOW_FREQ_PROTECT_HZ: f64 = 20.0;
const MAX_HIGH_FREQ_ROLLOFF_HZ: f64 = 24_000.0;
const MIN_HIGH_FREQ_ROLLOFF_HZ: f64 = 2000.0;
const EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchShiftAlgorithm {
    ElastiquePro,
    ElastiqueEfficient,
    ComplexPro,
    PhaseVocoder,
    TransientAware,
    MonophonicVocal,
    PolyphonicHarmonic,
    PitchSyncGrain,
}

impl PitchShiftAlgorithm {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::ElastiquePro => "弹性专业移调",
            Self::ElastiqueEfficient => "弹性高效移调",
            Self::ComplexPro => "复合专业模式",
            Self::PhaseVocoder => "相位声码器",
            Self::TransientAware => "瞬态感知移调",
            Self::MonophonicVocal => "单音人声专精",
            Self::PolyphonicHarmonic => "复音谐波保留",
            Self::PitchSyncGrain => "基频同步颗粒",
        }
    }

    pub fn profile(self) -> AlgorithmProfile {
        match self {
            Self::ElastiquePro => AlgorithmProfile {
                algorithm: self,
                supports_formant_preserve: true,
                supports_independent_formant: true,
                supports_transient_preserve: true,
                supports_polyphonic: true,
                realtime_capable: true,
                min_semitones: -36,
                max_semitones: 36,
                latency_ms: 46.0,
                cpu_cost_score: 68,
                quality_tier: PitchShiftQualityTier::High,
            },
            Self::ElastiqueEfficient => AlgorithmProfile {
                algorithm: self,
                supports_formant_preserve: true,
                supports_independent_formant: false,
                supports_transient_preserve: true,
                supports_polyphonic: true,
                realtime_capable: true,
                min_semitones: -24,
                max_semitones: 24,
                latency_ms: 23.0,
                cpu_cost_score: 32,
                quality_tier: PitchShiftQualityTier::Standard,
            },
            Self::ComplexPro => AlgorithmProfile {
                algorithm: self,
                supports_formant_preserve: true,
                supports_independent_formant: true,
                supports_transient_preserve: true,
                supports_polyphonic: true,
                realtime_capable: true,
                min_semitones: -48,
                max_semitones: 48,
                latency_ms: 64.0,
                cpu_cost_score: 88,
                quality_tier: PitchShiftQualityTier::Mastering,
            },
            Self::PhaseVocoder => AlgorithmProfile {
                algorithm: self,
                supports_formant_preserve: false,
                supports_independent_formant: false,
                supports_transient_preserve: false,
                supports_polyphonic: true,
                realtime_capable: true,
                min_semitones: -36,
                max_semitones: 36,
                latency_ms: 35.0,
                cpu_cost_score: 40,
                quality_tier: PitchShiftQualityTier::Standard,
            },
            Self::TransientAware => AlgorithmProfile {
                algorithm: self,
                supports_formant_preserve: false,
                supports_independent_formant: false,
                supports_transient_preserve: true,
                supports_polyphonic: true,
                realtime_capable: true,
                min_semitones: -24,
                max_semitones: 24,
                latency_ms: 18.0,
                cpu_cost_score: 45,
                quality_tier: PitchShiftQualityTier::Standard,
            },
            Self::MonophonicVocal => AlgorithmProfile {
                algorithm: self,
                supports_formant_preserve: true,
                supports_independent_formant: true,
                supports_transient_preserve: true,
                supports_polyphonic: false,
                realtime_capable: true,
                min_semitones: -24,
                max_semitones: 24,
                latency_ms: 28.0,
                cpu_cost_score: 54,
                quality_tier: PitchShiftQualityTier::High,
            },
            Self::PolyphonicHarmonic => AlgorithmProfile {
                algorithm: self,
                supports_formant_preserve: true,
                supports_independent_formant: true,
                supports_transient_preserve: false,
                supports_polyphonic: true,
                realtime_capable: false,
                min_semitones: -48,
                max_semitones: 48,
                latency_ms: 92.0,
                cpu_cost_score: 96,
                quality_tier: PitchShiftQualityTier::Mastering,
            },
            Self::PitchSyncGrain => AlgorithmProfile {
                algorithm: self,
                supports_formant_preserve: true,
                supports_independent_formant: false,
                supports_transient_preserve: true,
                supports_polyphonic: false,
                realtime_capable: true,
                min_semitones: -18,
                max_semitones: 18,
                latency_ms: 10.0,
                cpu_cost_score: 22,
                quality_tier: PitchShiftQualityTier::Draft,
            },
        }
    }

    pub fn fallback_for_realtime(self) -> Self {
        match self {
            Self::PolyphonicHarmonic => Self::ElastiquePro,
            Self::ComplexPro => Self::ElastiquePro,
            other => other,
        }
    }

    pub fn recommended_for_clip(is_vocal: bool, is_percussive: bool) -> Self {
        if is_percussive {
            Self::TransientAware
        } else if is_vocal {
            Self::MonophonicVocal
        } else {
            Self::ElastiquePro
        }
    }

    pub fn all_variants() -> [Self; 8] {
        [
            Self::ElastiquePro,
            Self::ElastiqueEfficient,
            Self::ComplexPro,
            Self::PhaseVocoder,
            Self::TransientAware,
            Self::MonophonicVocal,
            Self::PolyphonicHarmonic,
            Self::PitchSyncGrain,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchShiftQualityTier {
    Draft,
    Standard,
    High,
    Mastering,
}

impl PitchShiftQualityTier {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Draft => "草稿实时",
            Self::Standard => "标准平衡",
            Self::High => "高品质",
            Self::Mastering => "母带级",
        }
    }

    pub fn rank(self) -> u8 {
        match self {
            Self::Draft => 0,
            Self::Standard => 1,
            Self::High => 2,
            Self::Mastering => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlgorithmProfile {
    pub algorithm: PitchShiftAlgorithm,
    pub supports_formant_preserve: bool,
    pub supports_independent_formant: bool,
    pub supports_transient_preserve: bool,
    pub supports_polyphonic: bool,
    pub realtime_capable: bool,
    pub min_semitones: i32,
    pub max_semitones: i32,
    pub latency_ms: f64,
    pub cpu_cost_score: u8,
    pub quality_tier: PitchShiftQualityTier,
}

impl AlgorithmProfile {
    pub fn latency_samples(&self, sample_rate_hz: u32) -> u64 {
        let samples = (self.latency_ms * f64::from(sample_rate_hz)) / 1000.0;
        if samples.is_finite() && samples >= 0.0 {
            samples.round() as u64
        } else {
            0
        }
    }

    pub fn covers_shift(&self, semitones: f64) -> bool {
        semitones >= f64::from(self.min_semitones) - EPSILON
            && semitones <= f64::from(self.max_semitones) + EPSILON
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FormantPreserveMode {
    Off,
    Auto,
    Preserve,
    IndependentShift,
    AdaptiveByRegister,
    SpectralEnvelopeLock,
}

impl FormantPreserveMode {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Off => "关闭共振峰处理",
            Self::Auto => "自动共振峰保留",
            Self::Preserve => "强制共振峰保留",
            Self::IndependentShift => "独立共振峰偏移",
            Self::AdaptiveByRegister => "音区自适应共振峰",
            Self::SpectralEnvelopeLock => "频谱包络锁定",
        }
    }

    pub fn requires_formant_support(self) -> bool {
        !matches!(self, Self::Off)
    }

    pub fn uses_independent_offset(self) -> bool {
        matches!(self, Self::IndependentShift | Self::AdaptiveByRegister)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FormantCorrectionMethod {
    CepstralLiftering,
    LinearPrediction,
    TrueEnvelope,
    HarmonicSpectralWarp,
    HybridVocal,
}

impl FormantCorrectionMethod {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::CepstralLiftering => "倒谱提升法",
            Self::LinearPrediction => "线性预测包络",
            Self::TrueEnvelope => "真实频谱包络",
            Self::HarmonicSpectralWarp => "谐波频谱翘曲",
            Self::HybridVocal => "混合人声包络",
        }
    }

    pub fn smoothing_default(self) -> f64 {
        match self {
            Self::CepstralLiftering => 0.35,
            Self::LinearPrediction => 0.45,
            Self::TrueEnvelope => 0.25,
            Self::HarmonicSpectralWarp => 0.50,
            Self::HybridVocal => 0.30,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FormantRegionPreset {
    NaturalVocal,
    WarmBaritone,
    BrightSoprano,
    ChipmunkEffect,
    DeepMonster,
    SubtleTighten,
    InstrumentNeutral,
}

impl FormantRegionPreset {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::NaturalVocal => "自然人声",
            Self::WarmBaritone => "温暖男中音",
            Self::BrightSoprano => "明亮女高音",
            Self::ChipmunkEffect => "花栗鼠效果",
            Self::DeepMonster => "低沉巨兽效果",
            Self::SubtleTighten => "微收紧音色",
            Self::InstrumentNeutral => "乐器中性包络",
        }
    }

    pub fn to_config(self) -> FormantShiftConfig {
        match self {
            Self::NaturalVocal => FormantShiftConfig {
                mode: FormantPreserveMode::Preserve,
                method: FormantCorrectionMethod::HybridVocal,
                shift_semitones: 0.0,
                fine_cents: 0.0,
                preserve_strength: 0.92,
                tracking_ratio: 1.0,
                low_freq_protect_hz: 90.0,
                high_freq_rolloff_hz: 16_000.0,
                spectral_smoothing: 0.30,
                anti_chipmunk_clamp: true,
                anti_monster_clamp: true,
                gender_factor: 0.0,
            },
            Self::WarmBaritone => FormantShiftConfig {
                mode: FormantPreserveMode::IndependentShift,
                method: FormantCorrectionMethod::TrueEnvelope,
                shift_semitones: -2.0,
                fine_cents: -15.0,
                preserve_strength: 0.85,
                tracking_ratio: 0.85,
                low_freq_protect_hz: 70.0,
                high_freq_rolloff_hz: 14_000.0,
                spectral_smoothing: 0.35,
                anti_chipmunk_clamp: true,
                anti_monster_clamp: true,
                gender_factor: -0.25,
            },
            Self::BrightSoprano => FormantShiftConfig {
                mode: FormantPreserveMode::IndependentShift,
                method: FormantCorrectionMethod::HybridVocal,
                shift_semitones: 2.0,
                fine_cents: 15.0,
                preserve_strength: 0.85,
                tracking_ratio: 1.15,
                low_freq_protect_hz: 120.0,
                high_freq_rolloff_hz: 18_500.0,
                spectral_smoothing: 0.25,
                anti_chipmunk_clamp: true,
                anti_monster_clamp: true,
                gender_factor: 0.25,
            },
            Self::ChipmunkEffect => FormantShiftConfig {
                mode: FormantPreserveMode::IndependentShift,
                method: FormantCorrectionMethod::HarmonicSpectralWarp,
                shift_semitones: 9.0,
                fine_cents: 0.0,
                preserve_strength: 0.60,
                tracking_ratio: 1.40,
                low_freq_protect_hz: 150.0,
                high_freq_rolloff_hz: 20_000.0,
                spectral_smoothing: 0.40,
                anti_chipmunk_clamp: false,
                anti_monster_clamp: true,
                gender_factor: 0.75,
            },
            Self::DeepMonster => FormantShiftConfig {
                mode: FormantPreserveMode::IndependentShift,
                method: FormantCorrectionMethod::LinearPrediction,
                shift_semitones: -8.0,
                fine_cents: 0.0,
                preserve_strength: 0.70,
                tracking_ratio: 0.60,
                low_freq_protect_hz: 45.0,
                high_freq_rolloff_hz: 11_000.0,
                spectral_smoothing: 0.45,
                anti_chipmunk_clamp: true,
                anti_monster_clamp: false,
                gender_factor: -0.80,
            },
            Self::SubtleTighten => FormantShiftConfig {
                mode: FormantPreserveMode::AdaptiveByRegister,
                method: FormantCorrectionMethod::CepstralLiftering,
                shift_semitones: 0.5,
                fine_cents: 10.0,
                preserve_strength: 0.78,
                tracking_ratio: 0.95,
                low_freq_protect_hz: 100.0,
                high_freq_rolloff_hz: 16_500.0,
                spectral_smoothing: 0.32,
                anti_chipmunk_clamp: true,
                anti_monster_clamp: true,
                gender_factor: 0.05,
            },
            Self::InstrumentNeutral => FormantShiftConfig {
                mode: FormantPreserveMode::SpectralEnvelopeLock,
                method: FormantCorrectionMethod::TrueEnvelope,
                shift_semitones: 0.0,
                fine_cents: 0.0,
                preserve_strength: 0.80,
                tracking_ratio: 1.0,
                low_freq_protect_hz: 60.0,
                high_freq_rolloff_hz: 20_000.0,
                spectral_smoothing: 0.25,
                anti_chipmunk_clamp: true,
                anti_monster_clamp: true,
                gender_factor: 0.0,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FormantShiftConfig {
    pub mode: FormantPreserveMode,
    pub method: FormantCorrectionMethod,
    pub shift_semitones: f64,
    pub fine_cents: f64,
    pub preserve_strength: f64,
    pub tracking_ratio: f64,
    pub low_freq_protect_hz: f64,
    pub high_freq_rolloff_hz: f64,
    pub spectral_smoothing: f64,
    pub anti_chipmunk_clamp: bool,
    pub anti_monster_clamp: bool,
    pub gender_factor: f64,
}

impl Default for FormantShiftConfig {
    fn default() -> Self {
        Self {
            mode: FormantPreserveMode::Auto,
            method: FormantCorrectionMethod::TrueEnvelope,
            shift_semitones: 0.0,
            fine_cents: 0.0,
            preserve_strength: 0.85,
            tracking_ratio: 1.0,
            low_freq_protect_hz: 80.0,
            high_freq_rolloff_hz: 18_000.0,
            spectral_smoothing: 0.25,
            anti_chipmunk_clamp: true,
            anti_monster_clamp: true,
            gender_factor: 0.0,
        }
    }
}

impl FormantShiftConfig {
    pub fn total_shift_cents(&self) -> f64 {
        self.shift_semitones * 100.0 + self.fine_cents
    }

    pub fn validate(&self) -> Result<(), PitchShiftValidationError> {
        if !self.shift_semitones.is_finite()
            || self.shift_semitones < MIN_FORMANT_SEMITONES
            || self.shift_semitones > MAX_FORMANT_SEMITONES
        {
            return Err(PitchShiftValidationError::FormantShiftOutOfRange {
                value: self.shift_semitones,
                min: MIN_FORMANT_SEMITONES,
                max: MAX_FORMANT_SEMITONES,
            });
        }
        if !self.fine_cents.is_finite()
            || self.fine_cents < MIN_FINE_CENTS
            || self.fine_cents > MAX_FINE_CENTS
        {
            return Err(PitchShiftValidationError::FineCentsOutOfRange {
                value: self.fine_cents,
                min: MIN_FINE_CENTS,
                max: MAX_FINE_CENTS,
            });
        }
        if !self.preserve_strength.is_finite()
            || self.preserve_strength < 0.0
            || self.preserve_strength > 1.0
        {
            return Err(PitchShiftValidationError::InvalidUnitRange {
                field: "共振峰保留强度",
                value: self.preserve_strength,
            });
        }
        if !self.tracking_ratio.is_finite()
            || self.tracking_ratio < 0.0
            || self.tracking_ratio > 2.0
        {
            return Err(PitchShiftValidationError::TrackingRatioOutOfRange {
                value: self.tracking_ratio,
            });
        }
        if !self.low_freq_protect_hz.is_finite()
            || self.low_freq_protect_hz < MIN_LOW_FREQ_PROTECT_HZ
            || self.low_freq_protect_hz > MAX_LOW_FREQ_PROTECT_HZ
        {
            return Err(PitchShiftValidationError::FrequencyBoundOutOfRange {
                field: "低频保护截止频率",
                value_hz: self.low_freq_protect_hz,
            });
        }
        if !self.high_freq_rolloff_hz.is_finite()
            || self.high_freq_rolloff_hz < MIN_HIGH_FREQ_ROLLOFF_HZ
            || self.high_freq_rolloff_hz > MAX_HIGH_FREQ_ROLLOFF_HZ
            || self.high_freq_rolloff_hz <= self.low_freq_protect_hz
        {
            return Err(PitchShiftValidationError::FrequencyBoundOutOfRange {
                field: "高频滚降截止频率",
                value_hz: self.high_freq_rolloff_hz,
            });
        }
        if !self.spectral_smoothing.is_finite()
            || self.spectral_smoothing < 0.0
            || self.spectral_smoothing > 1.0
        {
            return Err(PitchShiftValidationError::InvalidUnitRange {
                field: "频谱平滑系数",
                value: self.spectral_smoothing,
            });
        }
        if !self.gender_factor.is_finite() || self.gender_factor < -1.0 || self.gender_factor > 1.0
        {
            return Err(PitchShiftValidationError::GenderFactorOutOfRange {
                value: self.gender_factor,
            });
        }
        Ok(())
    }

    pub fn effective_formant_cents(
        &self,
        pitch_shift_cents: f64,
        envelope_formant_cents: f64,
    ) -> f64 {
        let base_gender_cents = self.gender_factor * 200.0;
        let raw = match self.mode {
            FormantPreserveMode::Off => pitch_shift_cents,
            FormantPreserveMode::Auto => {
                let compensated = pitch_shift_cents * (1.0 - self.preserve_strength);
                compensated + envelope_formant_cents
            }
            FormantPreserveMode::Preserve | FormantPreserveMode::SpectralEnvelopeLock => {
                let residual = pitch_shift_cents * (1.0 - self.preserve_strength);
                residual + base_gender_cents + envelope_formant_cents
            }
            FormantPreserveMode::IndependentShift => {
                self.total_shift_cents() + base_gender_cents + envelope_formant_cents
            }
            FormantPreserveMode::AdaptiveByRegister => {
                let register_scale = (pitch_shift_cents.abs() / 1200.0).min(1.0);
                let auto_shift = self.total_shift_cents() * self.tracking_ratio
                    + pitch_shift_cents * (1.0 - self.preserve_strength) * register_scale;
                auto_shift + base_gender_cents + envelope_formant_cents
            }
        };
        self.apply_safety_clamps(raw)
    }

    fn apply_safety_clamps(&self, cents: f64) -> f64 {
        let mut adjusted = cents;
        if self.anti_chipmunk_clamp && adjusted > 600.0 {
            adjusted = 600.0;
        }
        if self.anti_monster_clamp && adjusted < -600.0 {
            adjusted = -600.0;
        }
        adjusted.clamp(MIN_FORMANT_SEMITONES * 100.0, MAX_FORMANT_SEMITONES * 100.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeySignatureRoot {
    C,
    CSharp,
    D,
    DSharp,
    E,
    F,
    FSharp,
    G,
    GSharp,
    A,
    ASharp,
    B,
}

impl KeySignatureRoot {
    pub fn pitch_class(self) -> i32 {
        match self {
            Self::C => 0,
            Self::CSharp => 1,
            Self::D => 2,
            Self::DSharp => 3,
            Self::E => 4,
            Self::F => 5,
            Self::FSharp => 6,
            Self::G => 7,
            Self::GSharp => 8,
            Self::A => 9,
            Self::ASharp => 10,
            Self::B => 11,
        }
    }

    pub fn from_pitch_class(pc: i32) -> Self {
        match pc.rem_euclid(12) {
            0 => Self::C,
            1 => Self::CSharp,
            2 => Self::D,
            3 => Self::DSharp,
            4 => Self::E,
            5 => Self::F,
            6 => Self::FSharp,
            7 => Self::G,
            8 => Self::GSharp,
            9 => Self::A,
            10 => Self::ASharp,
            _ => Self::B,
        }
    }

    pub fn name(self, prefer_flats: bool) -> &'static str {
        match (self, prefer_flats) {
            (Self::C, _) => "C",
            (Self::CSharp, false) => "C#",
            (Self::CSharp, true) => "Db",
            (Self::D, _) => "D",
            (Self::DSharp, false) => "D#",
            (Self::DSharp, true) => "Eb",
            (Self::E, _) => "E",
            (Self::F, _) => "F",
            (Self::FSharp, false) => "F#",
            (Self::FSharp, true) => "Gb",
            (Self::G, _) => "G",
            (Self::GSharp, false) => "G#",
            (Self::GSharp, true) => "Ab",
            (Self::A, _) => "A",
            (Self::ASharp, false) => "A#",
            (Self::ASharp, true) => "Bb",
            (Self::B, _) => "B",
        }
    }

    pub fn shortest_delta_to(self, target: Self) -> i32 {
        let raw = (target.pitch_class() - self.pitch_class()).rem_euclid(12);
        if raw > 6 { raw - 12 } else { raw }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScaleMode {
    Major,
    NaturalMinor,
    HarmonicMinor,
    MelodicMinor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
    PentatonicMajor,
    PentatonicMinor,
    Blues,
    Chromatic,
}

impl ScaleMode {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Major => "自然大调",
            Self::NaturalMinor => "自然小调",
            Self::HarmonicMinor => "和声小调",
            Self::MelodicMinor => "旋律小调",
            Self::Dorian => "多利亚调式",
            Self::Phrygian => "弗里几亚调式",
            Self::Lydian => "利底亚调式",
            Self::Mixolydian => "混合利底亚调式",
            Self::Locrian => "洛克里亚调式",
            Self::PentatonicMajor => "大调五声",
            Self::PentatonicMinor => "小调五声",
            Self::Blues => "布鲁斯音阶",
            Self::Chromatic => "半音阶",
        }
    }

    pub fn interval_mask(self) -> u16 {
        match self {
            Self::Major => 0b1010_1011_0101,
            Self::NaturalMinor => 0b0101_1010_1101,
            Self::HarmonicMinor => 0b1001_1010_1101,
            Self::MelodicMinor => 0b1010_1010_1101,
            Self::Dorian => 0b0110_1010_1101,
            Self::Phrygian => 0b0101_1010_1011,
            Self::Lydian => 0b1010_1101_0101,
            Self::Mixolydian => 0b0110_1011_0101,
            Self::Locrian => 0b0101_0110_1011,
            Self::PentatonicMajor => 0b0010_1001_0101,
            Self::PentatonicMinor => 0b0100_1010_1001,
            Self::Blues => 0b0100_1110_1001,
            Self::Chromatic => 0b1111_1111_1111,
        }
    }

    pub fn contains_interval(self, interval: i32) -> bool {
        let bit = interval.rem_euclid(12) as u16;
        (self.interval_mask() & (1 << bit)) != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    DominantSeventh,
    MajorSeventh,
    MinorSeventh,
    SuspendedSecond,
    SuspendedFourth,
    Power,
}

impl ChordQuality {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Major => "大三和弦",
            Self::Minor => "小三和弦",
            Self::Diminished => "减三和弦",
            Self::Augmented => "增三和弦",
            Self::DominantSeventh => "属七和弦",
            Self::MajorSeventh => "大七和弦",
            Self::MinorSeventh => "小七和弦",
            Self::SuspendedSecond => "挂二和弦",
            Self::SuspendedFourth => "挂四和弦",
            Self::Power => "强力和弦",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeySignature {
    pub root: KeySignatureRoot,
    pub mode: ScaleMode,
    pub prefer_flats: bool,
    pub octave_anchor: i8,
}

impl Default for KeySignature {
    fn default() -> Self {
        Self {
            root: KeySignatureRoot::C,
            mode: ScaleMode::Major,
            prefer_flats: false,
            octave_anchor: 4,
        }
    }
}

impl KeySignature {
    pub fn new(root: KeySignatureRoot, mode: ScaleMode) -> Self {
        Self {
            root,
            mode,
            prefer_flats: false,
            octave_anchor: 4,
        }
    }

    pub fn display_label(self) -> String {
        format!(
            "{} {}",
            self.root.name(self.prefer_flats),
            self.mode.display_name()
        )
    }

    pub fn contains_pitch_class(self, pc: i32) -> bool {
        let interval = (pc - self.root.pitch_class()).rem_euclid(12);
        self.mode.contains_interval(interval)
    }

    pub fn shortest_transpose_to(self, target: Self) -> i32 {
        self.root.shortest_delta_to(target.root)
    }

    pub fn scale_pitch_classes(self) -> Vec<i32> {
        let mut pcs = Vec::new();
        for interval in 0..12 {
            if self.mode.contains_interval(interval) {
                pcs.push((self.root.pitch_class() + interval).rem_euclid(12));
            }
        }
        pcs
    }

    pub fn snap_pitch_class(self, pc: i32, strategy: SnapStrategy) -> i32 {
        let normalized = pc.rem_euclid(12);
        if self.contains_pitch_class(normalized) || strategy == SnapStrategy::KeepOffset {
            return normalized;
        }
        for step in 1..=6 {
            let up = (normalized + step).rem_euclid(12);
            let down = (normalized - step).rem_euclid(12);
            let up_ok = self.contains_pitch_class(up);
            let down_ok = self.contains_pitch_class(down);
            match strategy {
                SnapStrategy::RoundUp if up_ok => return up,
                SnapStrategy::RoundDown if down_ok => return down,
                SnapStrategy::Nearest => {
                    if down_ok && !up_ok {
                        return down;
                    }
                    if up_ok && !down_ok {
                        return up;
                    }
                    if down_ok && up_ok {
                        return up;
                    }
                }
                _ => {}
            }
        }
        normalized
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SnapStrategy {
    Nearest,
    RoundDown,
    RoundUp,
    KeepOffset,
}

impl SnapStrategy {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Nearest => "吸附最近调内音",
            Self::RoundDown => "向下吸附调内音",
            Self::RoundUp => "向上吸附调内音",
            Self::KeepOffset => "保持原始音程偏移",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchLockMode {
    Free,
    FollowProjectKey,
    FollowSectionKey,
    LockToScaleDegree,
    LockToFixedKey,
    BypassTranspose,
}

impl PitchLockMode {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Free => "自由移调",
            Self::FollowProjectKey => "跟随工程调号",
            Self::FollowSectionKey => "跟随段落调号",
            Self::LockToScaleDegree => "锁定音阶级数",
            Self::LockToFixedKey => "锁定固定调号",
            Self::BypassTranspose => "跳过全局移调",
        }
    }

    pub fn follows_key_changes(self) -> bool {
        matches!(
            self,
            Self::FollowProjectKey | Self::FollowSectionKey | Self::LockToScaleDegree
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PitchLockRule {
    pub mode: PitchLockMode,
    pub source_key: KeySignature,
    pub target_key: KeySignature,
    pub max_transpose_semitones: i32,
    pub prefer_nearest_direction: bool,
    pub preserve_bass_weight: bool,
    pub ignore_percussive_clips: bool,
    pub snap_strategy: SnapStrategy,
}

impl Default for PitchLockRule {
    fn default() -> Self {
        Self {
            mode: PitchLockMode::Free,
            source_key: KeySignature::default(),
            target_key: KeySignature::default(),
            max_transpose_semitones: 6,
            prefer_nearest_direction: true,
            preserve_bass_weight: false,
            ignore_percussive_clips: true,
            snap_strategy: SnapStrategy::Nearest,
        }
    }
}

impl PitchLockRule {
    pub fn validate(&self) -> Result<(), PitchShiftValidationError> {
        if self.max_transpose_semitones < 0 || self.max_transpose_semitones > MAX_SEMITONE_SHIFT {
            return Err(PitchShiftValidationError::SemitoneOutOfRange {
                value: self.max_transpose_semitones,
                min: 0,
                max: MAX_SEMITONE_SHIFT,
            });
        }
        Ok(())
    }

    pub fn compute_key_shift(&self, is_percussive: bool, new_key: KeySignature) -> i32 {
        if !self.mode.follows_key_changes() {
            return 0;
        }
        if is_percussive && self.ignore_percussive_clips {
            return 0;
        }
        let raw_delta = if self.prefer_nearest_direction {
            self.source_key.shortest_transpose_to(new_key)
        } else {
            (new_key.root.pitch_class() - self.source_key.root.pitch_class()).rem_euclid(12)
        };
        let mut adjusted =
            raw_delta.clamp(-self.max_transpose_semitones, self.max_transpose_semitones);
        if self.preserve_bass_weight && adjusted > 4 {
            adjusted -= 12;
            adjusted = adjusted.clamp(-self.max_transpose_semitones, self.max_transpose_semitones);
        }
        adjusted
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyChangeDirective {
    pub directive_id: u64,
    pub effective_tick: u64,
    pub previous_key: KeySignature,
    pub new_key: KeySignature,
    pub transpose_override_semitones: Option<i32>,
    pub smooth_glide_ticks: u64,
    pub locked_clips_only: bool,
    pub label: String,
}

impl KeyChangeDirective {
    pub fn validate(&self) -> Result<(), PitchShiftValidationError> {
        if self.directive_id == 0 {
            return Err(PitchShiftValidationError::InvalidIdentifier {
                field: "调号变更指令编号",
            });
        }
        if let Some(ov) = self.transpose_override_semitones
            && !(MIN_SEMITONE_SHIFT..=MAX_SEMITONE_SHIFT).contains(&ov)
        {
            return Err(PitchShiftValidationError::SemitoneOutOfRange {
                value: ov,
                min: MIN_SEMITONE_SHIFT,
                max: MAX_SEMITONE_SHIFT,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchEnvelopeCurve {
    Hold,
    Linear,
    EaseIn,
    EaseOut,
    SmoothStep,
    Exponential,
    SCurve,
}

impl PitchEnvelopeCurve {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Hold => "阶跃保持",
            Self::Linear => "线性插值",
            Self::EaseIn => "缓入曲线",
            Self::EaseOut => "缓出曲线",
            Self::SmoothStep => "平滑阶跃",
            Self::Exponential => "指数弯曲",
            Self::SCurve => "双曲 S 型",
        }
    }

    pub fn shape_factor(self, t: f64, tension: f64) -> f64 {
        let clamped_t = t.clamp(0.0, 1.0);
        let clamped_tension = tension.clamp(-1.0, 1.0);
        let base = match self {
            Self::Hold => {
                if clamped_t >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Linear => clamped_t,
            Self::EaseIn => clamped_t * clamped_t,
            Self::EaseOut => 1.0 - (1.0 - clamped_t) * (1.0 - clamped_t),
            Self::SmoothStep => clamped_t * clamped_t * (3.0 - 2.0 * clamped_t),
            Self::Exponential => {
                let power = 2.0 + clamped_tension.abs() * 2.0;
                if clamped_tension >= 0.0 {
                    clamped_t.powf(power)
                } else {
                    1.0 - (1.0 - clamped_t).powf(power)
                }
            }
            Self::SCurve => {
                let s = clamped_t
                    * clamped_t
                    * clamped_t
                    * (clamped_t * (clamped_t * 6.0 - 15.0) + 10.0);
                s.clamp(0.0, 1.0)
            }
        };
        if matches!(self, Self::Hold | Self::Exponential) {
            base
        } else if clamped_tension.abs() > EPSILON {
            let bent = if clamped_tension > 0.0 {
                base.powf(1.0 + clamped_tension)
            } else {
                1.0 - (1.0 - base).powf(1.0 - clamped_tension)
            };
            bent.clamp(0.0, 1.0)
        } else {
            base
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PitchEnvelopePoint {
    pub point_id: u64,
    pub tick: u64,
    pub semitones: i32,
    pub fine_cents: f64,
    pub formant_cents: f64,
    pub curve_to_next: PitchEnvelopeCurve,
    pub tension: f64,
    pub locked: bool,
}

impl PitchEnvelopePoint {
    pub fn total_cents(&self) -> f64 {
        f64::from(self.semitones) * 100.0 + self.fine_cents
    }

    pub fn validate(&self) -> Result<(), PitchShiftValidationError> {
        if self.point_id == 0 {
            return Err(PitchShiftValidationError::InvalidIdentifier {
                field: "包络控制点编号",
            });
        }
        if !(MIN_SEMITONE_SHIFT..=MAX_SEMITONE_SHIFT).contains(&self.semitones) {
            return Err(PitchShiftValidationError::SemitoneOutOfRange {
                value: self.semitones,
                min: MIN_SEMITONE_SHIFT,
                max: MAX_SEMITONE_SHIFT,
            });
        }
        if !self.fine_cents.is_finite()
            || self.fine_cents < MIN_FINE_CENTS
            || self.fine_cents > MAX_FINE_CENTS
        {
            return Err(PitchShiftValidationError::FineCentsOutOfRange {
                value: self.fine_cents,
                min: MIN_FINE_CENTS,
                max: MAX_FINE_CENTS,
            });
        }
        if !self.formant_cents.is_finite()
            || self.formant_cents < MIN_FORMANT_SEMITONES * 100.0
            || self.formant_cents > MAX_FORMANT_SEMITONES * 100.0
        {
            return Err(PitchShiftValidationError::FormantShiftOutOfRange {
                value: self.formant_cents / 100.0,
                min: MIN_FORMANT_SEMITONES,
                max: MAX_FORMANT_SEMITONES,
            });
        }
        if !self.tension.is_finite() || self.tension < -1.0 || self.tension > 1.0 {
            return Err(PitchShiftValidationError::InvalidTension {
                value: self.tension,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PitchEnvelopeSegment {
    pub start: PitchEnvelopePoint,
    pub end: PitchEnvelopePoint,
}

impl PitchEnvelopeSegment {
    pub fn duration_ticks(&self) -> u64 {
        self.end.tick.saturating_sub(self.start.tick)
    }

    pub fn sample_pitch_cents(&self, tick: u64) -> f64 {
        if tick <= self.start.tick {
            return self.start.total_cents();
        }
        if tick >= self.end.tick {
            return self.end.total_cents();
        }
        let span = self.duration_ticks();
        if span == 0 {
            return self.end.total_cents();
        }
        let ratio = (tick - self.start.tick) as f64 / span as f64;
        let shaped = self
            .start
            .curve_to_next
            .shape_factor(ratio, self.start.tension);
        self.start.total_cents() + (self.end.total_cents() - self.start.total_cents()) * shaped
    }

    pub fn sample_formant_cents(&self, tick: u64) -> f64 {
        if tick <= self.start.tick {
            return self.start.formant_cents;
        }
        if tick >= self.end.tick {
            return self.end.formant_cents;
        }
        let span = self.duration_ticks();
        if span == 0 {
            return self.end.formant_cents;
        }
        let ratio = (tick - self.start.tick) as f64 / span as f64;
        let shaped = self
            .start
            .curve_to_next
            .shape_factor(ratio, self.start.tension);
        self.start.formant_cents + (self.end.formant_cents - self.start.formant_cents) * shaped
    }

    pub fn cents_per_beat(&self, ppq: u32) -> f64 {
        let span = self.duration_ticks();
        if span == 0 || ppq == 0 {
            return 0.0;
        }
        let delta = self.end.total_cents() - self.start.total_cents();
        delta / (span as f64 / f64::from(ppq))
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PitchEnvelope {
    pub enabled: bool,
    pub points: Vec<PitchEnvelopePoint>,
}

impl PitchEnvelope {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            points: Vec::new(),
        }
    }

    pub fn validate(&self, max_duration_ticks: u64) -> Result<(), PitchShiftValidationError> {
        if self.points.len() > MAX_ENVELOPE_POINTS {
            return Err(PitchShiftValidationError::EnvelopePointLimitExceeded {
                count: self.points.len(),
                limit: MAX_ENVELOPE_POINTS,
            });
        }
        let mut seen_ids = BTreeSet::new();
        let mut prev_tick: Option<u64> = None;
        for pt in &self.points {
            pt.validate()?;
            if !seen_ids.insert(pt.point_id) {
                return Err(PitchShiftValidationError::DuplicateEnvelopePointId {
                    point_id: pt.point_id,
                });
            }
            if max_duration_ticks > 0 && pt.tick > max_duration_ticks {
                return Err(PitchShiftValidationError::EnvelopeTickOutOfBounds {
                    tick: pt.tick,
                    clip_duration_ticks: max_duration_ticks,
                });
            }
            if let Some(last) = prev_tick
                && pt.tick < last
            {
                return Err(PitchShiftValidationError::EnvelopeNotSorted {
                    tick: pt.tick,
                    previous_tick: last,
                });
            }
            prev_tick = Some(pt.tick);
        }
        Ok(())
    }

    pub fn upsert_point(
        &mut self,
        point: PitchEnvelopePoint,
    ) -> Result<(), PitchShiftValidationError> {
        point.validate()?;
        if let Some(pos) = self
            .points
            .iter()
            .position(|p| p.point_id == point.point_id)
        {
            self.points[pos] = point;
        } else {
            if self.points.len() >= MAX_ENVELOPE_POINTS {
                return Err(PitchShiftValidationError::EnvelopePointLimitExceeded {
                    count: self.points.len() + 1,
                    limit: MAX_ENVELOPE_POINTS,
                });
            }
            self.points.push(point);
        }
        self.points.sort_by_key(|p| (p.tick, p.point_id));
        Ok(())
    }

    pub fn remove_point(&mut self, point_id: u64) -> Option<PitchEnvelopePoint> {
        let pos = self.points.iter().position(|p| p.point_id == point_id)?;
        Some(self.points.remove(pos))
    }

    pub fn segments(&self) -> Vec<PitchEnvelopeSegment> {
        let mut result = Vec::new();
        if self.points.len() < 2 {
            return result;
        }
        for pair in self.points.windows(2) {
            result.push(PitchEnvelopeSegment {
                start: pair[0].clone(),
                end: pair[1].clone(),
            });
        }
        result
    }

    pub fn sample_at(&self, tick: u64) -> (f64, f64) {
        if !self.enabled || self.points.is_empty() {
            return (0.0, 0.0);
        }
        let first = &self.points[0];
        if self.points.len() == 1 || tick <= first.tick {
            return (first.total_cents(), first.formant_cents);
        }
        let last = &self.points[self.points.len() - 1];
        if tick >= last.tick {
            return (last.total_cents(), last.formant_cents);
        }
        for pair in self.points.windows(2) {
            if tick >= pair[0].tick && tick <= pair[1].tick {
                let seg = PitchEnvelopeSegment {
                    start: pair[0].clone(),
                    end: pair[1].clone(),
                };
                return (seg.sample_pitch_cents(tick), seg.sample_formant_cents(tick));
            }
        }
        (0.0, 0.0)
    }

    pub fn transpose_unlocked(&mut self, delta_semitones: i32) {
        for pt in &mut self.points {
            if !pt.locked {
                pt.semitones =
                    (pt.semitones + delta_semitones).clamp(MIN_SEMITONE_SHIFT, MAX_SEMITONE_SHIFT);
            }
        }
    }

    pub fn simplify_redundant(&mut self, tolerance_cents: f64) -> usize {
        if self.points.len() < 3 {
            return 0;
        }
        let tol = tolerance_cents.max(0.0);
        let mut kept = Vec::with_capacity(self.points.len());
        kept.push(self.points[0].clone());
        let mut removed = 0usize;
        for idx in 1..self.points.len() - 1 {
            let prev = &kept[kept.len() - 1];
            let curr = &self.points[idx];
            let next = &self.points[idx + 1];
            if curr.locked || prev.curve_to_next == PitchEnvelopeCurve::Hold {
                kept.push(curr.clone());
                continue;
            }
            let seg = PitchEnvelopeSegment {
                start: prev.clone(),
                end: next.clone(),
            };
            let interp_pitch = seg.sample_pitch_cents(curr.tick);
            let interp_formant = seg.sample_formant_cents(curr.tick);
            if (curr.total_cents() - interp_pitch).abs() <= tol
                && (curr.formant_cents - interp_formant).abs() <= tol
            {
                removed += 1;
            } else {
                kept.push(curr.clone());
            }
        }
        kept.push(self.points[self.points.len() - 1].clone());
        self.points = kept;
        removed
    }

    pub fn peak_abs_cents(&self) -> f64 {
        self.points
            .iter()
            .map(|p| p.total_cents().abs())
            .fold(0.0_f64, f64::max)
    }

    pub fn reverse_in_span(&mut self, duration_ticks: u64) {
        for pt in &mut self.points {
            pt.tick = duration_ticks.saturating_sub(pt.tick);
        }
        self.points.sort_by_key(|p| (p.tick, p.point_id));
    }

    pub fn split_at_tick(
        &mut self,
        split_tick: u64,
        new_point_id: u64,
    ) -> Result<(), PitchShiftValidationError> {
        if self.points.iter().any(|p| p.tick == split_tick) {
            return Ok(());
        }
        let (pitch_cents, formant_cents) = self.sample_at(split_tick);
        let (semitones, fine_cents) = PitchRatioHelper::split_cents(pitch_cents);
        let point = PitchEnvelopePoint {
            point_id: new_point_id,
            tick: split_tick,
            semitones,
            fine_cents,
            formant_cents,
            curve_to_next: PitchEnvelopeCurve::Linear,
            tension: 0.0,
            locked: false,
        };
        self.upsert_point(point)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlgorithmSwitchPolicy {
    pub target_algorithm: PitchShiftAlgorithm,
    pub crossfade_ms: f64,
    pub reset_envelope_on_switch: bool,
    pub preserve_formant_on_switch: bool,
    pub latency_budget_ms: f64,
    pub require_realtime_capable: bool,
    pub offline_quality_boost: bool,
    pub fallback_algorithm: Option<PitchShiftAlgorithm>,
}

impl Default for AlgorithmSwitchPolicy {
    fn default() -> Self {
        Self {
            target_algorithm: PitchShiftAlgorithm::ElastiquePro,
            crossfade_ms: 12.0,
            reset_envelope_on_switch: false,
            preserve_formant_on_switch: true,
            latency_budget_ms: 80.0,
            require_realtime_capable: true,
            offline_quality_boost: false,
            fallback_algorithm: Some(PitchShiftAlgorithm::ElastiqueEfficient),
        }
    }
}

impl AlgorithmSwitchPolicy {
    pub fn validate(&self) -> Result<(), PitchShiftValidationError> {
        if !self.crossfade_ms.is_finite() || self.crossfade_ms < 0.0 || self.crossfade_ms > 500.0 {
            return Err(PitchShiftValidationError::CrossfadeOutOfRange {
                value_ms: self.crossfade_ms,
            });
        }
        if !self.latency_budget_ms.is_finite()
            || self.latency_budget_ms < 1.0
            || self.latency_budget_ms > 500.0
        {
            return Err(PitchShiftValidationError::LatencyBudgetOutOfRange {
                value_ms: self.latency_budget_ms,
            });
        }
        Ok(())
    }

    pub fn resolve_algorithm(&self) -> PitchShiftAlgorithm {
        let profile = self.target_algorithm.profile();
        let over_latency = profile.latency_ms > self.latency_budget_ms;
        let fails_realtime = self.require_realtime_capable && !profile.realtime_capable;
        if over_latency || fails_realtime {
            if let Some(fb) = self.fallback_algorithm {
                return fb;
            }
            return self.target_algorithm.fallback_for_realtime();
        }
        if self.offline_quality_boost && !self.require_realtime_capable {
            return match self.target_algorithm {
                PitchShiftAlgorithm::ElastiqueEfficient => PitchShiftAlgorithm::ElastiquePro,
                PitchShiftAlgorithm::PhaseVocoder => PitchShiftAlgorithm::ComplexPro,
                PitchShiftAlgorithm::ElastiquePro => PitchShiftAlgorithm::ComplexPro,
                other => other,
            };
        }
        self.target_algorithm
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlgorithmSwitchEvent {
    pub event_id: u64,
    pub at_tick: u64,
    pub from_algorithm: PitchShiftAlgorithm,
    pub to_algorithm: PitchShiftAlgorithm,
    pub reason: String,
    pub latency_delta_samples: i64,
    pub crossfade_applied_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipPitchMetadata {
    pub clip_id: u64,
    pub clip_name: String,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub sample_rate_hz: u32,
    pub base_semitones: i32,
    pub fine_cents: f64,
    pub is_vocal: bool,
    pub is_percussive: bool,
    pub original_key: KeySignature,
    pub current_key: KeySignature,
    pub algorithm: PitchShiftAlgorithm,
    pub formant: FormantShiftConfig,
    pub lock_rule: PitchLockRule,
    pub envelope: PitchEnvelope,
    pub switch_history: Vec<AlgorithmSwitchEvent>,
    pub tags: BTreeSet<String>,
    pub revision: u64,
}

impl ClipPitchMetadata {
    pub fn new(
        clip_id: u64,
        clip_name: impl Into<String>,
        start_tick: u64,
        duration_ticks: u64,
        sample_rate_hz: u32,
    ) -> Self {
        Self {
            clip_id,
            clip_name: clip_name.into(),
            start_tick,
            duration_ticks,
            sample_rate_hz,
            base_semitones: 0,
            fine_cents: 0.0,
            is_vocal: false,
            is_percussive: false,
            original_key: KeySignature::default(),
            current_key: KeySignature::default(),
            algorithm: PitchShiftAlgorithm::ElastiquePro,
            formant: FormantShiftConfig::default(),
            lock_rule: PitchLockRule::default(),
            envelope: PitchEnvelope::new(false),
            switch_history: Vec::new(),
            tags: BTreeSet::new(),
            revision: 1,
        }
    }

    pub fn base_total_cents(&self) -> f64 {
        f64::from(self.base_semitones) * 100.0 + self.fine_cents
    }

    pub fn set_base_shift(
        &mut self,
        semitones: i32,
        fine_cents: f64,
    ) -> Result<(), PitchShiftValidationError> {
        if !(MIN_SEMITONE_SHIFT..=MAX_SEMITONE_SHIFT).contains(&semitones) {
            return Err(PitchShiftValidationError::SemitoneOutOfRange {
                value: semitones,
                min: MIN_SEMITONE_SHIFT,
                max: MAX_SEMITONE_SHIFT,
            });
        }
        if !fine_cents.is_finite() || fine_cents < MIN_FINE_CENTS || fine_cents > MAX_FINE_CENTS {
            return Err(PitchShiftValidationError::FineCentsOutOfRange {
                value: fine_cents,
                min: MIN_FINE_CENTS,
                max: MAX_FINE_CENTS,
            });
        }
        self.base_semitones = semitones;
        self.fine_cents = fine_cents;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_base_shift_from_total_cents(
        &mut self,
        total_cents: f64,
    ) -> Result<(), PitchShiftValidationError> {
        if !total_cents.is_finite()
            || total_cents < MIN_TOTAL_CENTS
            || total_cents > MAX_TOTAL_CENTS
        {
            return Err(PitchShiftValidationError::TotalCentsOutOfRange {
                value: total_cents,
                min: MIN_TOTAL_CENTS,
                max: MAX_TOTAL_CENTS,
            });
        }
        let (semi, fine) = PitchRatioHelper::split_cents(total_cents);
        self.set_base_shift(semi, fine)
    }

    pub fn apply_formant_preset(&mut self, preset: FormantRegionPreset) {
        self.formant = preset.to_config();
        self.revision = self.revision.saturating_add(1);
    }

    pub fn switch_algorithm(
        &mut self,
        policy: &AlgorithmSwitchPolicy,
        at_tick: u64,
        event_id: u64,
        reason: impl Into<String>,
    ) -> Result<PitchShiftAlgorithm, PitchShiftValidationError> {
        policy.validate()?;
        if event_id == 0 {
            return Err(PitchShiftValidationError::InvalidIdentifier {
                field: "算法切换事件编号",
            });
        }
        if self.switch_history.len() >= MAX_ALGORITHM_HISTORY {
            return Err(PitchShiftValidationError::SwitchHistoryLimitExceeded {
                count: self.switch_history.len() + 1,
                limit: MAX_ALGORITHM_HISTORY,
            });
        }
        let resolved = policy.resolve_algorithm();
        let old_algo = self.algorithm;
        let old_latency = old_algo.profile().latency_samples(self.sample_rate_hz) as i64;
        let new_latency = resolved.profile().latency_samples(self.sample_rate_hz) as i64;
        if policy.reset_envelope_on_switch {
            self.envelope.points.clear();
        }
        if policy.preserve_formant_on_switch && !resolved.profile().supports_formant_preserve {
            self.formant.mode = FormantPreserveMode::Off;
        }
        self.algorithm = resolved;
        self.switch_history.push(AlgorithmSwitchEvent {
            event_id,
            at_tick,
            from_algorithm: old_algo,
            to_algorithm: resolved,
            reason: reason.into(),
            latency_delta_samples: new_latency - old_latency,
            crossfade_applied_ms: policy.crossfade_ms,
        });
        self.revision = self.revision.saturating_add(1);
        Ok(resolved)
    }

    pub fn apply_key_change(
        &mut self,
        directive: &KeyChangeDirective,
    ) -> Result<i32, PitchShiftValidationError> {
        directive.validate()?;
        if directive.locked_clips_only && !self.lock_rule.mode.follows_key_changes() {
            return Ok(0);
        }
        if self.lock_rule.mode == PitchLockMode::BypassTranspose {
            return Ok(0);
        }
        let delta = if let Some(override_st) = directive.transpose_override_semitones {
            if self.is_percussive && self.lock_rule.ignore_percussive_clips {
                0
            } else {
                override_st.clamp(
                    -self.lock_rule.max_transpose_semitones,
                    self.lock_rule.max_transpose_semitones,
                )
            }
        } else {
            self.lock_rule
                .compute_key_shift(self.is_percussive, directive.new_key)
        };
        if delta != 0 {
            let next_semi =
                (self.base_semitones + delta).clamp(MIN_SEMITONE_SHIFT, MAX_SEMITONE_SHIFT);
            self.base_semitones = next_semi;
            self.envelope.transpose_unlocked(delta);
        }
        self.current_key = directive.new_key;
        self.lock_rule.target_key = directive.new_key;
        self.revision = self.revision.saturating_add(1);
        Ok(delta)
    }

    pub fn validate(&self) -> Result<(), PitchShiftValidationError> {
        if self.clip_id == 0 {
            return Err(PitchShiftValidationError::InvalidIdentifier {
                field: "片段编号"
            });
        }
        if self.clip_name.trim().is_empty() {
            return Err(PitchShiftValidationError::EmptyClipName);
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(PitchShiftValidationError::SampleRateOutOfRange {
                sample_rate_hz: self.sample_rate_hz,
                min: MIN_SAMPLE_RATE_HZ,
                max: MAX_SAMPLE_RATE_HZ,
            });
        }
        if !(MIN_SEMITONE_SHIFT..=MAX_SEMITONE_SHIFT).contains(&self.base_semitones) {
            return Err(PitchShiftValidationError::SemitoneOutOfRange {
                value: self.base_semitones,
                min: MIN_SEMITONE_SHIFT,
                max: MAX_SEMITONE_SHIFT,
            });
        }
        if !self.fine_cents.is_finite()
            || self.fine_cents < MIN_FINE_CENTS
            || self.fine_cents > MAX_FINE_CENTS
        {
            return Err(PitchShiftValidationError::FineCentsOutOfRange {
                value: self.fine_cents,
                min: MIN_FINE_CENTS,
                max: MAX_FINE_CENTS,
            });
        }
        self.formant.validate()?;
        self.lock_rule.validate()?;
        self.envelope.validate(self.duration_ticks)?;
        if self.switch_history.len() > MAX_ALGORITHM_HISTORY {
            return Err(PitchShiftValidationError::SwitchHistoryLimitExceeded {
                count: self.switch_history.len(),
                limit: MAX_ALGORITHM_HISTORY,
            });
        }
        Ok(())
    }

    pub fn evaluate_at(&self, relative_tick: u64) -> ClipPitchEvaluation {
        let clamped_tick = if self.duration_ticks > 0 {
            relative_tick.min(self.duration_ticks)
        } else {
            relative_tick
        };
        let (env_pitch_cents, env_formant_cents) = self.envelope.sample_at(clamped_tick);
        let raw_total_cents = self.base_total_cents() + env_pitch_cents;
        let total_cents = raw_total_cents.clamp(MIN_TOTAL_CENTS, MAX_TOTAL_CENTS);
        let (resolved_semitones, residual_cents) = PitchRatioHelper::split_cents(total_cents);
        let frequency_ratio = PitchRatioHelper::cents_to_ratio(total_cents);
        let profile = self.algorithm.profile();
        let effective_formant_cents = if profile.supports_formant_preserve {
            self.formant
                .effective_formant_cents(total_cents, env_formant_cents)
        } else {
            total_cents
        };
        let mut warnings = Vec::new();
        if self.formant.mode.requires_formant_support() && !profile.supports_formant_preserve {
            warnings.push("ALGORITHM_NO_FORMANT_SUPPORT");
        }
        if self.formant.mode.uses_independent_offset() && !profile.supports_independent_formant {
            warnings.push("ALGORITHM_NO_INDEPENDENT_FORMANT");
        }
        if !profile.covers_shift(total_cents / 100.0) {
            warnings.push("SHIFT_EXCEEDS_ALGORITHM_RANGE");
        }
        if self.is_percussive && total_cents.abs() >= 700.0 {
            warnings.push("PERCUSSIVE_EXTREME_SHIFT");
        }
        if self.is_vocal
            && self.formant.mode == FormantPreserveMode::Off
            && total_cents.abs() >= 300.0
        {
            warnings.push("VOCAL_FORMANT_OFF_CHIPMUNK_RISK");
        }
        if !self.is_vocal && self.algorithm == PitchShiftAlgorithm::MonophonicVocal {
            warnings.push("POLYPHONIC_ON_MONOPHONIC_ALGO");
        }
        ClipPitchEvaluation {
            clip_id: self.clip_id,
            relative_tick: clamped_tick,
            total_shift_cents: total_cents,
            resolved_semitones,
            residual_cents,
            frequency_ratio,
            effective_formant_cents,
            formant_ratio: PitchRatioHelper::cents_to_ratio(effective_formant_cents),
            active_algorithm: self.algorithm,
            latency_samples: profile.latency_samples(self.sample_rate_hz),
            cpu_cost_score: profile.cpu_cost_score,
            warning_codes: warnings,
        }
    }

    pub fn audit(&self) -> Vec<PitchShiftAuditIssue> {
        let mut issues = Vec::new();
        let profile = self.algorithm.profile();
        if self.formant.mode.requires_formant_support() && !profile.supports_formant_preserve {
            issues.push(PitchShiftAuditIssue {
                clip_id: self.clip_id,
                severity: PitchShiftAuditSeverity::Error,
                code: "E_FORMANT_UNSUPPORTED",
                message: format!(
                    "片段 {} 启用了共振峰模式「{}」，但当前算法「{}」不支持共振峰保留。",
                    self.clip_id,
                    self.formant.mode.display_name(),
                    self.algorithm.display_name()
                ),
            });
        }
        if self.formant.mode.uses_independent_offset() && !profile.supports_independent_formant {
            issues.push(PitchShiftAuditIssue {
                clip_id: self.clip_id,
                severity: PitchShiftAuditSeverity::Warning,
                code: "W_INDEPENDENT_FORMANT_DOWNGRADE",
                message: format!(
                    "片段 {} 配置了独立共振峰偏移，但算法「{}」仅支持基础保留，将自动降级。",
                    self.clip_id,
                    self.algorithm.display_name()
                ),
            });
        }
        if self.is_percussive
            && self.lock_rule.mode.follows_key_changes()
            && !self.lock_rule.ignore_percussive_clips
        {
            issues.push(PitchShiftAuditIssue {
                clip_id: self.clip_id,
                severity: PitchShiftAuditSeverity::Warning,
                code: "W_PERCUSSIVE_FOLLOWS_KEY",
                message: format!(
                    "打击乐片段 {} 开启了调号跟随且未忽略打击乐，调号变更可能破坏瞬态音色。",
                    self.clip_id
                ),
            });
        }
        if !profile.realtime_capable {
            issues.push(PitchShiftAuditIssue {
                clip_id: self.clip_id,
                severity: PitchShiftAuditSeverity::Info,
                code: "I_OFFLINE_ONLY_ALGORITHM",
                message: format!(
                    "片段 {} 使用仅离线高质量算法「{}」，实时回放时建议切换至弹性专业移调。",
                    self.clip_id,
                    self.algorithm.display_name()
                ),
            });
        }
        let max_shift_st = (self.base_total_cents().abs() + self.envelope.peak_abs_cents()) / 100.0;
        if !profile.covers_shift(max_shift_st) {
            issues.push(PitchShiftAuditIssue {
                clip_id: self.clip_id,
                severity: PitchShiftAuditSeverity::Warning,
                code: "W_ENVELOPE_EXCEEDS_RANGE",
                message: format!(
                    "片段 {} 峰值移调 {:.2} 半音超出算法「{}」推荐范围。",
                    self.clip_id,
                    max_shift_st,
                    self.algorithm.display_name()
                ),
            });
        }
        if self.is_vocal
            && self.formant.mode == FormantPreserveMode::Off
            && self.base_semitones.abs() >= 3
        {
            issues.push(PitchShiftAuditIssue {
                clip_id: self.clip_id,
                severity: PitchShiftAuditSeverity::Warning,
                code: "W_VOCAL_FORMANT_DISABLED",
                message: format!(
                    "人声片段 {} 移调 {} 半音且关闭共振峰保留，可能产生明显变声失真。",
                    self.clip_id, self.base_semitones
                ),
            });
        }
        issues
    }

    pub fn snapshot(&self) -> PitchMetadataSnapshot {
        PitchMetadataSnapshot {
            clip_id: self.clip_id,
            revision: self.revision,
            base_semitones: self.base_semitones,
            fine_cents: self.fine_cents,
            algorithm: self.algorithm,
            formant_mode: self.formant.mode,
            formant_total_cents: self.formant.total_shift_cents(),
            current_key: self.current_key,
            lock_mode: self.lock_rule.mode,
            envelope_point_count: self.envelope.points.len(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipPitchEvaluation {
    pub clip_id: u64,
    pub relative_tick: u64,
    pub total_shift_cents: f64,
    pub resolved_semitones: i32,
    pub residual_cents: f64,
    pub frequency_ratio: f64,
    pub effective_formant_cents: f64,
    pub formant_ratio: f64,
    pub active_algorithm: PitchShiftAlgorithm,
    pub latency_samples: u64,
    pub cpu_cost_score: u8,
    pub warning_codes: Vec<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchShiftAuditSeverity {
    Info,
    Warning,
    Error,
}

impl PitchShiftAuditSeverity {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PitchShiftAuditIssue {
    pub clip_id: u64,
    pub severity: PitchShiftAuditSeverity,
    pub code: &'static str,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PitchMetadataSnapshot {
    pub clip_id: u64,
    pub revision: u64,
    pub base_semitones: i32,
    pub fine_cents: f64,
    pub algorithm: PitchShiftAlgorithm,
    pub formant_mode: FormantPreserveMode,
    pub formant_total_cents: f64,
    pub current_key: KeySignature,
    pub lock_mode: PitchLockMode,
    pub envelope_point_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PitchMetadataDiff {
    pub clip_id: u64,
    pub from_revision: u64,
    pub to_revision: u64,
    pub pitch_delta_cents: f64,
    pub formant_delta_cents: f64,
    pub algorithm_changed: bool,
    pub key_changed: bool,
    pub lock_mode_changed: bool,
    pub envelope_count_delta: isize,
}

impl PitchMetadataSnapshot {
    pub fn diff(&self, next: &Self) -> PitchMetadataDiff {
        let prev_pitch = f64::from(self.base_semitones) * 100.0 + self.fine_cents;
        let next_pitch = f64::from(next.base_semitones) * 100.0 + next.fine_cents;
        PitchMetadataDiff {
            clip_id: self.clip_id,
            from_revision: self.revision,
            to_revision: next.revision,
            pitch_delta_cents: next_pitch - prev_pitch,
            formant_delta_cents: next.formant_total_cents - self.formant_total_cents,
            algorithm_changed: self.algorithm != next.algorithm,
            key_changed: self.current_key != next.current_key,
            lock_mode_changed: self.lock_mode != next.lock_mode,
            envelope_count_delta: next.envelope_point_count as isize
                - self.envelope_point_count as isize,
        }
    }

    pub fn is_noop_diff(diff: &PitchMetadataDiff) -> bool {
        diff.pitch_delta_cents.abs() <= EPSILON
            && diff.formant_delta_cents.abs() <= EPSILON
            && !diff.algorithm_changed
            && !diff.key_changed
            && !diff.lock_mode_changed
            && diff.envelope_count_delta == 0
    }
}

pub struct PitchRatioHelper;

impl PitchRatioHelper {
    pub fn cents_to_ratio(cents: f64) -> f64 {
        if !cents.is_finite() {
            return 1.0;
        }
        (cents / 1200.0).exp2()
    }

    pub fn ratio_to_cents(ratio: f64) -> Result<f64, PitchShiftValidationError> {
        if !ratio.is_finite() || ratio <= 0.0 {
            return Err(PitchShiftValidationError::InvalidFrequencyRatio { ratio });
        }
        Ok(ratio.log2() * 1200.0)
    }

    pub fn transpose_hz(base_hz: f64, cents: f64) -> Result<f64, PitchShiftValidationError> {
        if !base_hz.is_finite() || base_hz <= 0.0 {
            return Err(PitchShiftValidationError::InvalidFrequencyRatio { ratio: base_hz });
        }
        Ok(base_hz * Self::cents_to_ratio(cents))
    }

    pub fn split_cents(total_cents: f64) -> (i32, f64) {
        if !total_cents.is_finite() {
            return (0, 0.0);
        }
        let rounded_semi = (total_cents / 100.0).round() as i32;
        let clamped_semi = rounded_semi.clamp(MIN_SEMITONE_SHIFT, MAX_SEMITONE_SHIFT);
        let fine =
            (total_cents - f64::from(clamped_semi) * 100.0).clamp(MIN_FINE_CENTS, MAX_FINE_CENTS);
        (clamped_semi, fine)
    }

    pub fn midi_note_to_hz(midi_note: f64, a4_hz: f64) -> f64 {
        if !midi_note.is_finite() || !a4_hz.is_finite() || a4_hz <= 0.0 {
            return 440.0;
        }
        a4_hz * ((midi_note - 69.0) / 12.0).exp2()
    }

    pub fn hz_to_midi_note(hz: f64, a4_hz: f64) -> Result<f64, PitchShiftValidationError> {
        if !hz.is_finite() || hz <= 0.0 || !a4_hz.is_finite() || a4_hz <= 0.0 {
            return Err(PitchShiftValidationError::InvalidFrequencyRatio { ratio: hz });
        }
        Ok(69.0 + 12.0 * (hz / a4_hz).log2())
    }

    pub fn quantize_cents_to_step(cents: f64, step_cents: f64) -> f64 {
        if !cents.is_finite() || !step_cents.is_finite() || step_cents <= 0.0 {
            return cents;
        }
        (cents / step_cents).round() * step_cents
    }

    pub fn fold_semitones_octave(delta: i32) -> i32 {
        let mut d = delta.rem_euclid(12);
        if d > 6 {
            d -= 12;
        }
        d
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PitchShiftSummaryReport {
    pub total_clips: usize,
    pub vocal_clips: usize,
    pub percussive_clips: usize,
    pub envelope_enabled_clips: usize,
    pub key_locked_clips: usize,
    pub by_algorithm: BTreeMap<PitchShiftAlgorithm, usize>,
    pub by_formant_mode: BTreeMap<FormantPreserveMode, usize>,
    pub by_lock_mode: BTreeMap<PitchLockMode, usize>,
    pub min_latency_samples: u64,
    pub max_latency_samples: u64,
    pub avg_latency_samples: f64,
    pub max_abs_shift_cents: f64,
    pub error_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClipPitchCatalog {
    pub project_key: KeySignature,
    pub global_policy: AlgorithmSwitchPolicy,
    pub clips: BTreeMap<u64, ClipPitchMetadata>,
    pub key_changes: Vec<KeyChangeDirective>,
}

impl ClipPitchCatalog {
    pub fn new(project_key: KeySignature) -> Self {
        Self {
            project_key,
            global_policy: AlgorithmSwitchPolicy::default(),
            clips: BTreeMap::new(),
            key_changes: Vec::new(),
        }
    }

    pub fn register_clip(
        &mut self,
        meta: ClipPitchMetadata,
    ) -> Result<(), PitchShiftValidationError> {
        meta.validate()?;
        if self.clips.contains_key(&meta.clip_id) {
            return Err(PitchShiftValidationError::DuplicateClipId {
                clip_id: meta.clip_id,
            });
        }
        self.clips.insert(meta.clip_id, meta);
        Ok(())
    }

    pub fn upsert_clip(
        &mut self,
        meta: ClipPitchMetadata,
    ) -> Result<Option<ClipPitchMetadata>, PitchShiftValidationError> {
        meta.validate()?;
        Ok(self.clips.insert(meta.clip_id, meta))
    }

    pub fn remove_clip(&mut self, clip_id: u64) -> Option<ClipPitchMetadata> {
        self.clips.remove(&clip_id)
    }

    pub fn get_clip(&self, clip_id: u64) -> Option<&ClipPitchMetadata> {
        self.clips.get(&clip_id)
    }

    pub fn get_clip_mut(&mut self, clip_id: u64) -> Option<&mut ClipPitchMetadata> {
        self.clips.get_mut(&clip_id)
    }

    pub fn apply_key_change_all(
        &mut self,
        directive: KeyChangeDirective,
    ) -> Result<BTreeMap<u64, i32>, PitchShiftValidationError> {
        directive.validate()?;
        if self.key_changes.len() >= MAX_KEY_CHANGES {
            return Err(PitchShiftValidationError::KeyChangeLimitExceeded {
                count: self.key_changes.len() + 1,
                limit: MAX_KEY_CHANGES,
            });
        }
        let mut applied_deltas = BTreeMap::new();
        for (clip_id, meta) in &mut self.clips {
            let delta = meta.apply_key_change(&directive)?;
            applied_deltas.insert(*clip_id, delta);
        }
        self.project_key = directive.new_key;
        self.key_changes.push(directive);
        self.key_changes
            .sort_by_key(|d| (d.effective_tick, d.directive_id));
        Ok(applied_deltas)
    }

    pub fn active_key_at_tick(&self, tick: u64) -> KeySignature {
        let mut current = self.project_key;
        for change in &self.key_changes {
            if change.effective_tick <= tick {
                current = change.new_key;
            } else {
                break;
            }
        }
        current
    }

    pub fn batch_switch_algorithm(
        &mut self,
        policy: &AlgorithmSwitchPolicy,
        at_tick: u64,
        base_event_id: u64,
        reason: &str,
        only_tag: Option<&str>,
    ) -> Result<BTreeMap<u64, PitchShiftAlgorithm>, PitchShiftValidationError> {
        policy.validate()?;
        let mut switched = BTreeMap::new();
        let mut offset = 0u64;
        for (clip_id, meta) in &mut self.clips {
            if let Some(tag) = only_tag
                && !meta.tags.contains(tag)
            {
                continue;
            }
            let resolved =
                meta.switch_algorithm(policy, at_tick, base_event_id + offset, reason)?;
            switched.insert(*clip_id, resolved);
            offset += 1;
        }
        Ok(switched)
    }

    pub fn clips_in_tick_range(&self, start_tick: u64, end_tick: u64) -> Vec<&ClipPitchMetadata> {
        self.clips
            .values()
            .filter(|c| {
                let clip_end = c.start_tick.saturating_add(c.duration_ticks);
                c.start_tick <= end_tick && clip_end >= start_tick
            })
            .collect()
    }

    pub fn audit_all(&self) -> Vec<PitchShiftAuditIssue> {
        let mut all = Vec::new();
        for meta in self.clips.values() {
            all.extend(meta.audit());
        }
        all
    }

    pub fn build_summary_report(&self) -> PitchShiftSummaryReport {
        let mut by_algorithm = BTreeMap::new();
        let mut by_formant_mode = BTreeMap::new();
        let mut by_lock_mode = BTreeMap::new();
        let mut vocal_clips = 0usize;
        let mut percussive_clips = 0usize;
        let mut envelope_enabled_clips = 0usize;
        let mut key_locked_clips = 0usize;
        let mut min_latency = u64::MAX;
        let mut max_latency = 0u64;
        let mut sum_latency = 0u128;
        let mut max_abs_shift_cents = 0.0_f64;

        for meta in self.clips.values() {
            *by_algorithm.entry(meta.algorithm).or_insert(0) += 1;
            *by_formant_mode.entry(meta.formant.mode).or_insert(0) += 1;
            *by_lock_mode.entry(meta.lock_rule.mode).or_insert(0) += 1;
            if meta.is_vocal {
                vocal_clips += 1;
            }
            if meta.is_percussive {
                percussive_clips += 1;
            }
            if meta.envelope.enabled {
                envelope_enabled_clips += 1;
            }
            if meta.lock_rule.mode.follows_key_changes() {
                key_locked_clips += 1;
            }
            let lat = meta
                .algorithm
                .profile()
                .latency_samples(meta.sample_rate_hz);
            min_latency = min_latency.min(lat);
            max_latency = max_latency.max(lat);
            sum_latency += u128::from(lat);
            let peak = meta.base_total_cents().abs() + meta.envelope.peak_abs_cents();
            if peak > max_abs_shift_cents {
                max_abs_shift_cents = peak;
            }
        }

        let total_clips = self.clips.len();
        let avg_latency_samples = if total_clips > 0 {
            sum_latency as f64 / total_clips as f64
        } else {
            0.0
        };
        if total_clips == 0 {
            min_latency = 0;
        }

        let issues = self.audit_all();
        let mut error_count = 0usize;
        let mut warning_count = 0usize;
        let mut info_count = 0usize;
        for issue in issues {
            match issue.severity {
                PitchShiftAuditSeverity::Error => error_count += 1,
                PitchShiftAuditSeverity::Warning => warning_count += 1,
                PitchShiftAuditSeverity::Info => info_count += 1,
            }
        }

        PitchShiftSummaryReport {
            total_clips,
            vocal_clips,
            percussive_clips,
            envelope_enabled_clips,
            key_locked_clips,
            by_algorithm,
            by_formant_mode,
            by_lock_mode,
            min_latency_samples: min_latency,
            max_latency_samples: max_latency,
            avg_latency_samples,
            max_abs_shift_cents,
            error_count,
            warning_count,
            info_count,
        }
    }

    pub fn format_deterministic_digest(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!("工程调号={}", self.project_key.display_label()));
        lines.push(format!("片段总数={}", self.clips.len()));
        lines.push(format!("调号变更记录数={}", self.key_changes.len()));
        for meta in self.clips.values() {
            lines.push(format!(
                "片段[{}]={} 半音={} 微调={:.2} 共振峰={:.2} 模式={} 算法={} 锁定={} 包络点={}",
                meta.clip_id,
                meta.clip_name,
                meta.base_semitones,
                meta.fine_cents,
                meta.formant.total_shift_cents(),
                meta.formant.mode.display_name(),
                meta.algorithm.display_name(),
                meta.lock_rule.mode.display_name(),
                meta.envelope.points.len()
            ));
        }
        lines.join("\n")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PitchShiftValidationError {
    InvalidIdentifier {
        field: &'static str,
    },
    EmptyClipName,
    DuplicateClipId {
        clip_id: u64,
    },
    DuplicateEnvelopePointId {
        point_id: u64,
    },
    SampleRateOutOfRange {
        sample_rate_hz: u32,
        min: u32,
        max: u32,
    },
    SemitoneOutOfRange {
        value: i32,
        min: i32,
        max: i32,
    },
    FineCentsOutOfRange {
        value: f64,
        min: f64,
        max: f64,
    },
    TotalCentsOutOfRange {
        value: f64,
        min: f64,
        max: f64,
    },
    FormantShiftOutOfRange {
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidUnitRange {
        field: &'static str,
        value: f64,
    },
    TrackingRatioOutOfRange {
        value: f64,
    },
    FrequencyBoundOutOfRange {
        field: &'static str,
        value_hz: f64,
    },
    GenderFactorOutOfRange {
        value: f64,
    },
    InvalidTension {
        value: f64,
    },
    InvalidFrequencyRatio {
        ratio: f64,
    },
    EnvelopePointLimitExceeded {
        count: usize,
        limit: usize,
    },
    EnvelopeTickOutOfBounds {
        tick: u64,
        clip_duration_ticks: u64,
    },
    EnvelopeNotSorted {
        tick: u64,
        previous_tick: u64,
    },
    CrossfadeOutOfRange {
        value_ms: f64,
    },
    LatencyBudgetOutOfRange {
        value_ms: f64,
    },
    SwitchHistoryLimitExceeded {
        count: usize,
        limit: usize,
    },
    KeyChangeLimitExceeded {
        count: usize,
        limit: usize,
    },
}

impl PitchShiftValidationError {
    pub fn error_code(&self) -> &'static str {
        match self {
            Self::InvalidIdentifier { .. } => "E_PITCH_INVALID_ID",
            Self::EmptyClipName => "E_PITCH_EMPTY_CLIP_NAME",
            Self::DuplicateClipId { .. } => "E_PITCH_DUPLICATE_CLIP",
            Self::DuplicateEnvelopePointId { .. } => "E_PITCH_DUPLICATE_ENV_POINT",
            Self::SampleRateOutOfRange { .. } => "E_PITCH_SAMPLE_RATE",
            Self::SemitoneOutOfRange { .. } => "E_PITCH_SEMITONE_RANGE",
            Self::FineCentsOutOfRange { .. } => "E_PITCH_FINE_CENTS_RANGE",
            Self::TotalCentsOutOfRange { .. } => "E_PITCH_TOTAL_CENTS_RANGE",
            Self::FormantShiftOutOfRange { .. } => "E_PITCH_FORMANT_RANGE",
            Self::InvalidUnitRange { .. } => "E_PITCH_UNIT_RANGE",
            Self::TrackingRatioOutOfRange { .. } => "E_PITCH_TRACKING_RATIO",
            Self::FrequencyBoundOutOfRange { .. } => "E_PITCH_FREQ_BOUND",
            Self::GenderFactorOutOfRange { .. } => "E_PITCH_GENDER_FACTOR",
            Self::InvalidTension { .. } => "E_PITCH_TENSION",
            Self::InvalidFrequencyRatio { .. } => "E_PITCH_FREQ_RATIO",
            Self::EnvelopePointLimitExceeded { .. } => "E_PITCH_ENV_LIMIT",
            Self::EnvelopeTickOutOfBounds { .. } => "E_PITCH_ENV_TICK_BOUNDS",
            Self::EnvelopeNotSorted { .. } => "E_PITCH_ENV_UNSORTED",
            Self::CrossfadeOutOfRange { .. } => "E_PITCH_CROSSFADE_RANGE",
            Self::LatencyBudgetOutOfRange { .. } => "E_PITCH_LATENCY_BUDGET",
            Self::SwitchHistoryLimitExceeded { .. } => "E_PITCH_SWITCH_HISTORY_LIMIT",
            Self::KeyChangeLimitExceeded { .. } => "E_PITCH_KEY_CHANGE_LIMIT",
        }
    }
}

impl fmt::Display for PitchShiftValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentifier { field } => write!(f, "{field}必须为大于零的有效正整数。"),
            Self::EmptyClipName => write!(f, "片段名称不能为空或仅包含空白字符。"),
            Self::DuplicateClipId { clip_id } => {
                write!(f, "片段编号 {clip_id} 已存在于目录中，请勿重复注册。")
            }
            Self::DuplicateEnvelopePointId { point_id } => {
                write!(f, "包络控制点编号 {point_id} 重复。")
            }
            Self::SampleRateOutOfRange {
                sample_rate_hz,
                min,
                max,
            } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} Hz 超出允许范围 [{min}, {max}] Hz。"
                )
            }
            Self::SemitoneOutOfRange { value, min, max } => {
                write!(f, "半音移调值 {value} 超出允许范围 [{min}, {max}]。")
            }
            Self::FineCentsOutOfRange { value, min, max } => {
                write!(f, "微调音分 {value:.2} 超出允许范围 [{min:.2}, {max:.2}]。")
            }
            Self::TotalCentsOutOfRange { value, min, max } => {
                write!(
                    f,
                    "总音分偏移 {value:.2} 超出允许范围 [{min:.2}, {max:.2}]。"
                )
            }
            Self::FormantShiftOutOfRange { value, min, max } => {
                write!(
                    f,
                    "共振峰偏移 {value:.2} 半音超出允许范围 [{min:.2}, {max:.2}]。"
                )
            }
            Self::InvalidUnitRange { field, value } => {
                write!(f, "{field} {value:.3} 必须位于闭区间 [0.0, 1.0] 内。")
            }
            Self::TrackingRatioOutOfRange { value } => {
                write!(
                    f,
                    "共振峰跟踪比率 {value:.3} 必须位于闭区间 [0.0, 2.0] 内。"
                )
            }
            Self::FrequencyBoundOutOfRange { field, value_hz } => {
                write!(f, "{field} {value_hz:.1} Hz 非法或高低频边界倒置。")
            }
            Self::GenderFactorOutOfRange { value } => {
                write!(f, "性别音色系数 {value:.3} 必须位于闭区间 [-1.0, 1.0] 内。")
            }
            Self::InvalidTension { value } => {
                write!(f, "包络曲线张力 {value:.3} 必须位于闭区间 [-1.0, 1.0] 内。")
            }
            Self::InvalidFrequencyRatio { ratio } => {
                write!(f, "频率或倍率参数 {ratio:.6} 必须为大于零的有限浮点数。")
            }
            Self::EnvelopePointLimitExceeded { count, limit } => {
                write!(f, "包络控制点数量 {count} 超过上限 {limit}。")
            }
            Self::EnvelopeTickOutOfBounds {
                tick,
                clip_duration_ticks,
            } => {
                write!(
                    f,
                    "包络控制点时刻 {tick} 超出片段时长 {clip_duration_ticks}。"
                )
            }
            Self::EnvelopeNotSorted {
                tick,
                previous_tick,
            } => {
                write!(
                    f,
                    "包络控制点时刻未按升序排列：当前 {tick} 小于前一点 {previous_tick}。"
                )
            }
            Self::CrossfadeOutOfRange { value_ms } => {
                write!(
                    f,
                    "算法切换交叉淡化时长 {value_ms:.2} ms 必须位于 [0.0, 500.0] ms 内。"
                )
            }
            Self::LatencyBudgetOutOfRange { value_ms } => {
                write!(f, "延迟预算 {value_ms:.2} ms 必须位于 [1.0, 500.0] ms 内。")
            }
            Self::SwitchHistoryLimitExceeded { count, limit } => {
                write!(f, "算法切换历史记录数 {count} 超过上限 {limit}。")
            }
            Self::KeyChangeLimitExceeded { count, limit } => {
                write!(f, "调号变更记录数 {count} 超过上限 {limit}。")
            }
        }
    }
}

impl std::error::Error for PitchShiftValidationError {}

#[cfg(test)]
mod tests;
