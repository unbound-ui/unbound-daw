use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SEMITONES: i8 = -36;
const MAX_SEMITONES: i8 = 36;
const MIN_FINE_CENTS: f64 = -100.0;
const MAX_FINE_CENTS: f64 = 100.0;
const MIN_TOTAL_CENTS: f64 = -3600.0;
const MAX_TOTAL_CENTS: f64 = 3600.0;
const MIN_FORMANT_SHIFT_ST: f64 = -12.0;
const MAX_FORMANT_SHIFT_ST: f64 = 12.0;
const MIN_TRANSIENT_WINDOW_MS: f64 = 1.0;
const MAX_TRANSIENT_WINDOW_MS: f64 = 30.0;
const MIN_TRANSIENT_HOLD_MS: f64 = 0.0;
const MAX_TRANSIENT_HOLD_MS: f64 = 120.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_PITCH_RATIO: f64 = 0.125;
const MAX_PITCH_RATIO: f64 = 8.0;
const IDENTITY_EPS: f64 = 1e-6;

#[derive(Debug, Clone, PartialEq)]
pub enum PitchShiftSpecError {
    NonFiniteParameter {
        field: &'static str,
    },
    SemitonesOutOfRange {
        value: i8,
        min: i8,
        max: i8,
    },
    CentsOutOfRange {
        value: f64,
        min: f64,
        max: f64,
    },
    TotalShiftOutOfRange {
        total_cents: f64,
        min_cents: f64,
        max_cents: f64,
    },
    FormantPreserveOutOfRange {
        value: f64,
    },
    FormantShiftOutOfRange {
        semitones: f64,
        min: f64,
        max: f64,
    },
    TransientSensitivityOutOfRange {
        value: f64,
    },
    TransientWindowOutOfRange {
        window_ms: f64,
        min_ms: f64,
        max_ms: f64,
    },
    TransientHoldOutOfRange {
        hold_ms: f64,
        min_ms: f64,
        max_ms: f64,
    },
    PhaseLockStrengthOutOfRange {
        value: f64,
    },
    FftSizeUnsupported {
        size: usize,
    },
    HopOverlapOutOfRange {
        overlap: usize,
    },
    SampleRateInvalid {
        sample_rate_hz: u32,
    },
    PitchRatioOutOfRange {
        ratio: f64,
    },
    ClipRangeInvalid {
        start_tick: u64,
        end_tick: u64,
    },
    ClipNotFound {
        clip_id: u64,
    },
    DuplicateClipId {
        clip_id: u64,
    },
    EmptyBatch,
}

impl fmt::Display for PitchShiftSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteParameter { field } => {
                write!(f, "参数 {} 包含非有限数值（NaN 或无穷大）", field)
            }
            Self::SemitonesOutOfRange { value, min, max } => {
                write!(f, "半音移调 {} 超出允许范围 [{} 至 {}]", value, min, max)
            }
            Self::CentsOutOfRange { value, min, max } => {
                write!(
                    f,
                    "音分微调 {:.3} 超出允许范围 [{:.1} 至 {:.1}]",
                    value, min, max
                )
            }
            Self::TotalShiftOutOfRange {
                total_cents,
                min_cents,
                max_cents,
            } => write!(
                f,
                "总移调量 {:.3} 音分超出允许范围 [{:.1} 至 {:.1}]",
                total_cents, min_cents, max_cents
            ),
            Self::FormantPreserveOutOfRange { value } => {
                write!(f, "共振峰保留系数 {:.3} 超出允许范围 [0.0 至 1.0]", value)
            }
            Self::FormantShiftOutOfRange {
                semitones,
                min,
                max,
            } => write!(
                f,
                "共振峰偏移 {:.3} 半音超出允许范围 [{:.1} 至 {:.1}]",
                semitones, min, max
            ),
            Self::TransientSensitivityOutOfRange { value } => {
                write!(f, "瞬态检测灵敏度 {:.3} 超出允许范围 [0.0 至 1.0]", value)
            }
            Self::TransientWindowOutOfRange {
                window_ms,
                min_ms,
                max_ms,
            } => write!(
                f,
                "瞬态保护窗口 {:.2} 毫秒超出允许范围 [{:.1} 至 {:.1}]",
                window_ms, min_ms, max_ms
            ),
            Self::TransientHoldOutOfRange {
                hold_ms,
                min_ms,
                max_ms,
            } => write!(
                f,
                "瞬态保持时长 {:.2} 毫秒超出允许范围 [{:.1} 至 {:.1}]",
                hold_ms, min_ms, max_ms
            ),
            Self::PhaseLockStrengthOutOfRange { value } => {
                write!(f, "相位锁定强度 {:.3} 超出允许范围 [0.0 至 1.0]", value)
            }
            Self::FftSizeUnsupported { size } => {
                write!(
                    f,
                    "不支持的 FFT 窗口大小：{}（仅支持 512/1024/2048/4096/8192）",
                    size
                )
            }
            Self::HopOverlapOutOfRange { overlap } => {
                write!(f, "不支持的重叠倍数：{}（仅支持 2/4/8）", overlap)
            }
            Self::SampleRateInvalid { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {} Hz 无效（允许范围 {} 至 {} Hz）",
                    sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                )
            }
            Self::PitchRatioOutOfRange { ratio } => {
                write!(
                    f,
                    "音高倍频比 {:.5} 超出允许范围 [{:.3} 至 {:.1}]",
                    ratio, MIN_PITCH_RATIO, MAX_PITCH_RATIO
                )
            }
            Self::ClipRangeInvalid {
                start_tick,
                end_tick,
            } => write!(
                f,
                "片段区间无效：起始 tick {} 必须小于结束 tick {}",
                start_tick, end_tick
            ),
            Self::ClipNotFound { clip_id } => write!(f, "找不到指定片段编号：{}", clip_id),
            Self::DuplicateClipId { clip_id } => write!(f, "片段编号重复：{}", clip_id),
            Self::EmptyBatch => write!(f, "批量移调目标列表不能为空"),
        }
    }
}

impl Error for PitchShiftSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum PitchShiftAlgorithm {
    PhaseVocoder,
    #[default]
    ElastiquePro,
    FormantSpectralEnvelope,
    GranularTransientSafe,
    MonophonicTimeDomain,
}

impl PitchShiftAlgorithm {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PhaseVocoder => "相位声码器",
            Self::ElastiquePro => "弹性专业模式",
            Self::FormantSpectralEnvelope => "共振峰频谱包络",
            Self::GranularTransientSafe => "颗粒瞬态保护",
            Self::MonophonicTimeDomain => "单声部时域基音",
        }
    }

    pub fn supports_formant_preserve(self) -> bool {
        matches!(
            self,
            Self::ElastiquePro | Self::FormantSpectralEnvelope | Self::MonophonicTimeDomain
        )
    }

    pub fn default_fft_size(self) -> usize {
        match self {
            Self::PhaseVocoder => 2048,
            Self::ElastiquePro => 2048,
            Self::FormantSpectralEnvelope => 4096,
            Self::GranularTransientSafe => 1024,
            Self::MonophonicTimeDomain => 512,
        }
    }

    pub fn default_overlap_factor(self) -> usize {
        match self {
            Self::PhaseVocoder => 4,
            Self::ElastiquePro => 4,
            Self::FormantSpectralEnvelope => 8,
            Self::GranularTransientSafe => 4,
            Self::MonophonicTimeDomain => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum FormantEnvelopeMethod {
    CepstralLiftering,
    LinearPrediction,
    #[default]
    TrueEnvelope,
}

impl FormantEnvelopeMethod {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CepstralLiftering => "倒谱提升",
            Self::LinearPrediction => "线性预测编码",
            Self::TrueEnvelope => "真实包络估计",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum TransientProtectMode {
    Off,
    EnergyReset,
    PhaseReinit,
    #[default]
    HybridBypass,
}

impl TransientProtectMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::EnergyReset => "能量触发重置",
            Self::PhaseReinit => "相位重初始化",
            Self::HybridBypass => "混合直通防涂抹",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum PhaseLockMode {
    None,
    Identity,
    #[default]
    Scaled,
}

impl PhaseLockMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无相位锁定",
            Self::Identity => "严格峰值锁定",
            Self::Scaled => "比例峰值锁定",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmearRiskLevel {
    Low,
    Moderate,
    High,
    Severe,
}

impl SmearRiskLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Low => "低风险",
            Self::Moderate => "中等风险",
            Self::High => "高风险",
            Self::Severe => "严重风险",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PitchShiftWarning {
    ExtremePitchShift,
    FormantPreserveUnsupported,
    TransientGuardDisabledOnShift,
    HighAlgorithmicLatency,
    FormantDriftNoticeable,
}

impl PitchShiftWarning {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ExtremePitchShift => "移调幅度超过八度，可能引入明显音色失真",
            Self::FormantPreserveUnsupported => "当前算法不支持共振峰保留系数，参数将被忽略",
            Self::TransientGuardDisabledOnShift => "已关闭瞬态防涂抹保护，打击乐起音可能变糊",
            Self::HighAlgorithmicLatency => "算法潜伏期偏高，建议实时监听时降低 FFT 窗口",
            Self::FormantDriftNoticeable => "共振峰偏移量较大，人声或独奏乐器音色将显著变化",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchShiftSpec {
    pub semitones: i8,
    pub cents_fine: f64,
    pub algorithm: PitchShiftAlgorithm,
    pub formant_preserve_coeff: f64,
    pub formant_shift_semitones: f64,
    pub formant_method: FormantEnvelopeMethod,
    pub transient_mode: TransientProtectMode,
    pub transient_sensitivity: f64,
    pub transient_window_ms: f64,
    pub transient_hold_ms: f64,
    pub transient_bypass_smear_guard: bool,
    pub phase_lock_mode: PhaseLockMode,
    pub phase_lock_strength: f64,
    pub fft_size: usize,
    pub overlap_factor: usize,
}

impl Default for PitchShiftSpec {
    fn default() -> Self {
        Self {
            semitones: 0,
            cents_fine: 0.0,
            algorithm: PitchShiftAlgorithm::ElastiquePro,
            formant_preserve_coeff: 1.0,
            formant_shift_semitones: 0.0,
            formant_method: FormantEnvelopeMethod::TrueEnvelope,
            transient_mode: TransientProtectMode::HybridBypass,
            transient_sensitivity: 0.65,
            transient_window_ms: 8.0,
            transient_hold_ms: 25.0,
            transient_bypass_smear_guard: true,
            phase_lock_mode: PhaseLockMode::Scaled,
            phase_lock_strength: 0.85,
            fft_size: 2048,
            overlap_factor: 4,
        }
    }
}

impl PitchShiftSpec {
    pub fn validate(&self) -> Result<(), PitchShiftSpecError> {
        if !self.cents_fine.is_finite() {
            return Err(PitchShiftSpecError::NonFiniteParameter {
                field: "cents_fine",
            });
        }
        if !self.formant_preserve_coeff.is_finite() {
            return Err(PitchShiftSpecError::NonFiniteParameter {
                field: "formant_preserve_coeff",
            });
        }
        if !self.formant_shift_semitones.is_finite() {
            return Err(PitchShiftSpecError::NonFiniteParameter {
                field: "formant_shift_semitones",
            });
        }
        if !self.transient_sensitivity.is_finite() {
            return Err(PitchShiftSpecError::NonFiniteParameter {
                field: "transient_sensitivity",
            });
        }
        if !self.transient_window_ms.is_finite() {
            return Err(PitchShiftSpecError::NonFiniteParameter {
                field: "transient_window_ms",
            });
        }
        if !self.transient_hold_ms.is_finite() {
            return Err(PitchShiftSpecError::NonFiniteParameter {
                field: "transient_hold_ms",
            });
        }
        if !self.phase_lock_strength.is_finite() {
            return Err(PitchShiftSpecError::NonFiniteParameter {
                field: "phase_lock_strength",
            });
        }
        if self.semitones < MIN_SEMITONES || self.semitones > MAX_SEMITONES {
            return Err(PitchShiftSpecError::SemitonesOutOfRange {
                value: self.semitones,
                min: MIN_SEMITONES,
                max: MAX_SEMITONES,
            });
        }
        if self.cents_fine < MIN_FINE_CENTS || self.cents_fine > MAX_FINE_CENTS {
            return Err(PitchShiftSpecError::CentsOutOfRange {
                value: self.cents_fine,
                min: MIN_FINE_CENTS,
                max: MAX_FINE_CENTS,
            });
        }
        let total = self.total_cents();
        if total < MIN_TOTAL_CENTS || total > MAX_TOTAL_CENTS {
            return Err(PitchShiftSpecError::TotalShiftOutOfRange {
                total_cents: total,
                min_cents: MIN_TOTAL_CENTS,
                max_cents: MAX_TOTAL_CENTS,
            });
        }
        if self.formant_preserve_coeff < 0.0 || self.formant_preserve_coeff > 1.0 {
            return Err(PitchShiftSpecError::FormantPreserveOutOfRange {
                value: self.formant_preserve_coeff,
            });
        }
        if self.formant_shift_semitones < MIN_FORMANT_SHIFT_ST
            || self.formant_shift_semitones > MAX_FORMANT_SHIFT_ST
        {
            return Err(PitchShiftSpecError::FormantShiftOutOfRange {
                semitones: self.formant_shift_semitones,
                min: MIN_FORMANT_SHIFT_ST,
                max: MAX_FORMANT_SHIFT_ST,
            });
        }
        if self.transient_sensitivity < 0.0 || self.transient_sensitivity > 1.0 {
            return Err(PitchShiftSpecError::TransientSensitivityOutOfRange {
                value: self.transient_sensitivity,
            });
        }
        if self.transient_window_ms < MIN_TRANSIENT_WINDOW_MS
            || self.transient_window_ms > MAX_TRANSIENT_WINDOW_MS
        {
            return Err(PitchShiftSpecError::TransientWindowOutOfRange {
                window_ms: self.transient_window_ms,
                min_ms: MIN_TRANSIENT_WINDOW_MS,
                max_ms: MAX_TRANSIENT_WINDOW_MS,
            });
        }
        if self.transient_hold_ms < MIN_TRANSIENT_HOLD_MS
            || self.transient_hold_ms > MAX_TRANSIENT_HOLD_MS
        {
            return Err(PitchShiftSpecError::TransientHoldOutOfRange {
                hold_ms: self.transient_hold_ms,
                min_ms: MIN_TRANSIENT_HOLD_MS,
                max_ms: MAX_TRANSIENT_HOLD_MS,
            });
        }
        if self.phase_lock_strength < 0.0 || self.phase_lock_strength > 1.0 {
            return Err(PitchShiftSpecError::PhaseLockStrengthOutOfRange {
                value: self.phase_lock_strength,
            });
        }
        if !matches!(self.fft_size, 512 | 1024 | 2048 | 4096 | 8192) {
            return Err(PitchShiftSpecError::FftSizeUnsupported {
                size: self.fft_size,
            });
        }
        if !matches!(self.overlap_factor, 2 | 4 | 8) {
            return Err(PitchShiftSpecError::HopOverlapOutOfRange {
                overlap: self.overlap_factor,
            });
        }
        Ok(())
    }

    pub fn total_cents(&self) -> f64 {
        f64::from(self.semitones) * 100.0 + self.cents_fine
    }

    pub fn total_semitones(&self) -> f64 {
        self.total_cents() / 100.0
    }

    pub fn pitch_ratio(&self) -> f64 {
        2.0_f64.powf(self.total_cents() / 1200.0)
    }

    pub fn from_ratio(
        ratio: f64,
        algorithm: PitchShiftAlgorithm,
    ) -> Result<Self, PitchShiftSpecError> {
        if !ratio.is_finite() {
            return Err(PitchShiftSpecError::NonFiniteParameter { field: "ratio" });
        }
        if ratio < MIN_PITCH_RATIO || ratio > MAX_PITCH_RATIO {
            return Err(PitchShiftSpecError::PitchRatioOutOfRange { ratio });
        }
        let total_cents = 1200.0 * ratio.log2();
        let (semitones, cents_fine) = split_total_cents(total_cents)?;
        let spec = Self {
            semitones,
            cents_fine,
            algorithm,
            fft_size: algorithm.default_fft_size(),
            overlap_factor: algorithm.default_overlap_factor(),
            ..Self::default()
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn normalized_cents(&self) -> Result<Self, PitchShiftSpecError> {
        self.validate()?;
        let (semitones, cents_fine) = split_total_cents(self.total_cents())?;
        let next = Self {
            semitones,
            cents_fine,
            ..*self
        };
        next.validate()?;
        Ok(next)
    }

    pub fn is_identity(&self) -> bool {
        self.total_cents().abs() <= IDENTITY_EPS
            && self.formant_shift_semitones.abs() <= IDENTITY_EPS
    }

    pub fn effective_formant_ratio(&self) -> f64 {
        let pitch_st = self.total_semitones();
        let unpreserved_st = if self.algorithm.supports_formant_preserve() {
            pitch_st * (1.0 - self.formant_preserve_coeff)
        } else {
            pitch_st
        };
        let effective_st = unpreserved_st + self.formant_shift_semitones;
        2.0_f64.powf(effective_st / 12.0)
    }

    pub fn hop_size_samples(&self) -> usize {
        self.fft_size / self.overlap_factor
    }

    pub fn algorithmic_latency_samples(
        &self,
        sample_rate_hz: u32,
    ) -> Result<usize, PitchShiftSpecError> {
        self.validate()?;
        validate_sample_rate(sample_rate_hz)?;
        if self.is_identity() {
            return Ok(0);
        }
        let base_window = match self.algorithm {
            PitchShiftAlgorithm::PhaseVocoder => self.fft_size + self.hop_size_samples(),
            PitchShiftAlgorithm::ElastiquePro => self.fft_size,
            PitchShiftAlgorithm::FormantSpectralEnvelope => {
                self.fft_size + self.hop_size_samples() * 2
            }
            PitchShiftAlgorithm::GranularTransientSafe => self.fft_size,
            PitchShiftAlgorithm::MonophonicTimeDomain => self.fft_size / 2,
        };
        let guard_samples = if self.transient_mode != TransientProtectMode::Off
            && self.transient_bypass_smear_guard
        {
            ms_to_samples(self.transient_window_ms * 0.5, sample_rate_hz)
        } else {
            0
        };
        Ok(base_window + guard_samples)
    }

    pub fn algorithmic_latency_ms(&self, sample_rate_hz: u32) -> Result<f64, PitchShiftSpecError> {
        let samples = self.algorithmic_latency_samples(sample_rate_hz)?;
        Ok(samples as f64 * 1000.0 / f64::from(sample_rate_hz))
    }

    pub fn evaluate_transient_plan(
        &self,
        sample_rate_hz: u32,
    ) -> Result<TransientGuardPlan, PitchShiftSpecError> {
        self.validate()?;
        validate_sample_rate(sample_rate_hz)?;
        let attack_window_samples = ms_to_samples(self.transient_window_ms, sample_rate_hz);
        let hold_samples = ms_to_samples(self.transient_hold_ms, sample_rate_hz);
        let fft_ms = self.fft_size as f64 * 1000.0 / f64::from(sample_rate_hz);
        let smear_reduction = match self.transient_mode {
            TransientProtectMode::Off => 0.0,
            TransientProtectMode::EnergyReset => 0.45 * self.transient_sensitivity,
            TransientProtectMode::PhaseReinit => 0.65 * self.transient_sensitivity,
            TransientProtectMode::HybridBypass => {
                let bonus = if self.transient_bypass_smear_guard {
                    0.2
                } else {
                    0.0
                };
                (0.72 * self.transient_sensitivity + bonus).clamp(0.0, 0.95)
            }
        };
        let shift_scale = (self.total_semitones().abs() / 12.0).clamp(0.0, 2.0);
        let estimated_smear_ms = if self.is_identity() {
            0.0
        } else {
            (fft_ms * 0.35 * (0.25 + 0.75 * shift_scale) * (1.0 - smear_reduction)).max(0.0)
        };
        Ok(TransientGuardPlan {
            mode: self.transient_mode,
            attack_window_samples,
            hold_samples,
            sensitivity: self.transient_sensitivity,
            reset_phase_on_peak: matches!(
                self.transient_mode,
                TransientProtectMode::PhaseReinit | TransientProtectMode::HybridBypass
            ),
            estimated_smear_ms,
        })
    }

    pub fn compute_smear_risk(&self) -> SmearRiskReport {
        if self.is_identity() {
            return SmearRiskReport {
                score: 0.0,
                level: SmearRiskLevel::Low,
                phase_dispersion_factor: 0.0,
                formant_drift_semitones: 0.0,
                transient_loss_estimate: 0.0,
            };
        }
        let abs_st = self.total_semitones().abs();
        let shift_factor = (abs_st / 24.0).clamp(0.0, 1.0);
        let phase_lock_mitigation = match self.phase_lock_mode {
            PhaseLockMode::None => 0.0,
            PhaseLockMode::Identity => 0.45,
            PhaseLockMode::Scaled => 0.5 * self.phase_lock_strength,
        };
        let fft_weight = match self.fft_size {
            512 => 0.35,
            1024 => 0.5,
            2048 => 0.7,
            4096 => 0.88,
            _ => 1.0,
        };
        let phase_dispersion_factor =
            (shift_factor * fft_weight * (1.0 - phase_lock_mitigation)).clamp(0.0, 1.0);
        let formant_drift_semitones = if self.algorithm.supports_formant_preserve() {
            (abs_st * (1.0 - self.formant_preserve_coeff) + self.formant_shift_semitones.abs())
                .max(0.0)
        } else {
            abs_st + self.formant_shift_semitones.abs()
        };
        let transient_protection = match self.transient_mode {
            TransientProtectMode::Off => 0.0,
            TransientProtectMode::EnergyReset => 0.4 * self.transient_sensitivity,
            TransientProtectMode::PhaseReinit => 0.6 * self.transient_sensitivity,
            TransientProtectMode::HybridBypass => {
                let bypass_bonus = if self.transient_bypass_smear_guard {
                    0.2
                } else {
                    0.0
                };
                (0.7 * self.transient_sensitivity + bypass_bonus).clamp(0.0, 0.95)
            }
        };
        let transient_loss_estimate =
            (shift_factor * fft_weight * (1.0 - transient_protection)).clamp(0.0, 1.0);
        let formant_factor = (formant_drift_semitones / 12.0).clamp(0.0, 1.0);
        let score = (0.42 * transient_loss_estimate
            + 0.33 * phase_dispersion_factor
            + 0.25 * formant_factor)
            .clamp(0.0, 1.0);
        let level = if score < 0.25 {
            SmearRiskLevel::Low
        } else if score < 0.5 {
            SmearRiskLevel::Moderate
        } else if score < 0.75 {
            SmearRiskLevel::High
        } else {
            SmearRiskLevel::Severe
        };
        SmearRiskReport {
            score,
            level,
            phase_dispersion_factor,
            formant_drift_semitones,
            transient_loss_estimate,
        }
    }

    pub fn detect_warnings(&self, sample_rate_hz: u32) -> Vec<PitchShiftWarning> {
        let mut warnings = Vec::new();
        if self.total_semitones().abs() > 12.0 {
            warnings.push(PitchShiftWarning::ExtremePitchShift);
        }
        if !self.algorithm.supports_formant_preserve() && self.formant_preserve_coeff > 0.0 {
            warnings.push(PitchShiftWarning::FormantPreserveUnsupported);
        }
        if self.transient_mode == TransientProtectMode::Off && !self.is_identity() {
            warnings.push(PitchShiftWarning::TransientGuardDisabledOnShift);
        }
        if let Ok(latency_ms) = self.algorithmic_latency_ms(sample_rate_hz)
            && latency_ms > 80.0
        {
            warnings.push(PitchShiftWarning::HighAlgorithmicLatency);
        }
        let effective_drift = if self.algorithm.supports_formant_preserve() {
            (self.total_semitones().abs() * (1.0 - self.formant_preserve_coeff)
                + self.formant_shift_semitones.abs())
            .max(0.0)
        } else {
            self.total_semitones().abs() + self.formant_shift_semitones.abs()
        };
        if effective_drift >= 6.0 {
            warnings.push(PitchShiftWarning::FormantDriftNoticeable);
        }
        warnings
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientGuardPlan {
    pub mode: TransientProtectMode,
    pub attack_window_samples: usize,
    pub hold_samples: usize,
    pub sensitivity: f64,
    pub reset_phase_on_peak: bool,
    pub estimated_smear_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmearRiskReport {
    pub score: f64,
    pub level: SmearRiskLevel,
    pub phase_dispersion_factor: f64,
    pub formant_drift_semitones: f64,
    pub transient_loss_estimate: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PitchShiftPreset {
    NaturalVocal,
    TightPercussion,
    HarmonicPad,
    FormantCharacterUp,
    SubOctaveBass,
}

impl PitchShiftPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NaturalVocal => "自然人声保真",
            Self::TightPercussion => "紧凑打击乐瞬态",
            Self::HarmonicPad => "宽阔铺底和声",
            Self::FormantCharacterUp => "共振峰音色上提",
            Self::SubOctaveBass => "八度低音下潜",
        }
    }

    pub fn to_spec(self) -> PitchShiftSpec {
        match self {
            Self::NaturalVocal => PitchShiftSpec {
                algorithm: PitchShiftAlgorithm::ElastiquePro,
                formant_preserve_coeff: 1.0,
                formant_method: FormantEnvelopeMethod::TrueEnvelope,
                transient_mode: TransientProtectMode::HybridBypass,
                transient_sensitivity: 0.55,
                transient_window_ms: 10.0,
                transient_hold_ms: 30.0,
                transient_bypass_smear_guard: true,
                phase_lock_mode: PhaseLockMode::Scaled,
                phase_lock_strength: 0.9,
                fft_size: 2048,
                overlap_factor: 4,
                ..PitchShiftSpec::default()
            },
            Self::TightPercussion => PitchShiftSpec {
                algorithm: PitchShiftAlgorithm::GranularTransientSafe,
                formant_preserve_coeff: 0.0,
                transient_mode: TransientProtectMode::HybridBypass,
                transient_sensitivity: 0.9,
                transient_window_ms: 4.0,
                transient_hold_ms: 15.0,
                transient_bypass_smear_guard: true,
                phase_lock_mode: PhaseLockMode::Identity,
                phase_lock_strength: 1.0,
                fft_size: 1024,
                overlap_factor: 4,
                ..PitchShiftSpec::default()
            },
            Self::HarmonicPad => PitchShiftSpec {
                algorithm: PitchShiftAlgorithm::FormantSpectralEnvelope,
                formant_preserve_coeff: 0.75,
                formant_method: FormantEnvelopeMethod::TrueEnvelope,
                transient_mode: TransientProtectMode::EnergyReset,
                transient_sensitivity: 0.35,
                transient_window_ms: 18.0,
                transient_hold_ms: 60.0,
                transient_bypass_smear_guard: false,
                phase_lock_mode: PhaseLockMode::Scaled,
                phase_lock_strength: 0.95,
                fft_size: 4096,
                overlap_factor: 8,
                ..PitchShiftSpec::default()
            },
            Self::FormantCharacterUp => PitchShiftSpec {
                semitones: 2,
                algorithm: PitchShiftAlgorithm::FormantSpectralEnvelope,
                formant_preserve_coeff: 0.8,
                formant_shift_semitones: 3.0,
                formant_method: FormantEnvelopeMethod::CepstralLiftering,
                transient_mode: TransientProtectMode::PhaseReinit,
                transient_sensitivity: 0.6,
                transient_window_ms: 8.0,
                transient_hold_ms: 20.0,
                transient_bypass_smear_guard: true,
                phase_lock_mode: PhaseLockMode::Scaled,
                phase_lock_strength: 0.8,
                fft_size: 2048,
                overlap_factor: 4,
                ..PitchShiftSpec::default()
            },
            Self::SubOctaveBass => PitchShiftSpec {
                semitones: -12,
                algorithm: PitchShiftAlgorithm::MonophonicTimeDomain,
                formant_preserve_coeff: 0.6,
                formant_method: FormantEnvelopeMethod::LinearPrediction,
                transient_mode: TransientProtectMode::EnergyReset,
                transient_sensitivity: 0.7,
                transient_window_ms: 6.0,
                transient_hold_ms: 20.0,
                transient_bypass_smear_guard: true,
                phase_lock_mode: PhaseLockMode::Identity,
                phase_lock_strength: 1.0,
                fft_size: 512,
                overlap_factor: 2,
                ..PitchShiftSpec::default()
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipPitchEntry {
    pub clip_id: u64,
    pub track_id: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub spec: PitchShiftSpec,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipPitchAuditReport {
    pub clip_count: usize,
    pub active_shift_count: usize,
    pub identity_count: usize,
    pub max_abs_cents: f64,
    pub max_latency_ms: f64,
    pub risk_histogram: BTreeMap<SmearRiskLevel, usize>,
    pub algorithm_counts: BTreeMap<PitchShiftAlgorithm, usize>,
    pub high_risk_clips: BTreeSet<u64>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct ClipPitchSpecRegistry {
    entries: BTreeMap<u64, ClipPitchEntry>,
}

impl ClipPitchSpecRegistry {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn insert(&mut self, entry: ClipPitchEntry) -> Result<(), PitchShiftSpecError> {
        if entry.start_tick >= entry.end_tick {
            return Err(PitchShiftSpecError::ClipRangeInvalid {
                start_tick: entry.start_tick,
                end_tick: entry.end_tick,
            });
        }
        entry.spec.validate()?;
        if self.entries.contains_key(&entry.clip_id) {
            return Err(PitchShiftSpecError::DuplicateClipId {
                clip_id: entry.clip_id,
            });
        }
        self.entries.insert(entry.clip_id, entry);
        Ok(())
    }

    pub fn get(&self, clip_id: u64) -> Option<&ClipPitchEntry> {
        self.entries.get(&clip_id)
    }

    pub fn remove(&mut self, clip_id: u64) -> Option<ClipPitchEntry> {
        self.entries.remove(&clip_id)
    }

    pub fn set_spec(
        &mut self,
        clip_id: u64,
        spec: PitchShiftSpec,
    ) -> Result<(), PitchShiftSpecError> {
        spec.validate()?;
        let entry = self
            .entries
            .get_mut(&clip_id)
            .ok_or(PitchShiftSpecError::ClipNotFound { clip_id })?;
        entry.spec = spec;
        Ok(())
    }

    pub fn batch_transpose_cents(
        &mut self,
        clip_ids: &[u64],
        delta_cents: f64,
    ) -> Result<usize, PitchShiftSpecError> {
        if clip_ids.is_empty() {
            return Err(PitchShiftSpecError::EmptyBatch);
        }
        if !delta_cents.is_finite() {
            return Err(PitchShiftSpecError::NonFiniteParameter {
                field: "delta_cents",
            });
        }
        let mut staged: Vec<(u64, PitchShiftSpec)> = Vec::with_capacity(clip_ids.len());
        let mut seen = BTreeSet::new();
        for &clip_id in clip_ids {
            if !seen.insert(clip_id) {
                return Err(PitchShiftSpecError::DuplicateClipId { clip_id });
            }
            let entry = self
                .entries
                .get(&clip_id)
                .ok_or(PitchShiftSpecError::ClipNotFound { clip_id })?;
            let next_total = entry.spec.total_cents() + delta_cents;
            let (semitones, cents_fine) = split_total_cents(next_total)?;
            let next_spec = PitchShiftSpec {
                semitones,
                cents_fine,
                ..entry.spec
            };
            next_spec.validate()?;
            staged.push((clip_id, next_spec));
        }
        for (clip_id, next_spec) in staged {
            if let Some(entry) = self.entries.get_mut(&clip_id) {
                entry.spec = next_spec;
            }
        }
        Ok(seen.len())
    }

    pub fn reset_all(&mut self) {
        for entry in self.entries.values_mut() {
            entry.spec = PitchShiftSpec::default();
        }
    }

    pub fn audit_all(
        &self,
        sample_rate_hz: u32,
    ) -> Result<ClipPitchAuditReport, PitchShiftSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        let mut active_shift_count = 0usize;
        let mut identity_count = 0usize;
        let mut max_abs_cents = 0.0_f64;
        let mut max_latency_ms = 0.0_f64;
        let mut risk_histogram = BTreeMap::new();
        let mut algorithm_counts = BTreeMap::new();
        let mut high_risk_clips = BTreeSet::new();

        for entry in self.entries.values() {
            if entry.spec.is_identity() {
                identity_count += 1;
            } else {
                active_shift_count += 1;
            }
            let abs_cents = entry.spec.total_cents().abs();
            if abs_cents > max_abs_cents {
                max_abs_cents = abs_cents;
            }
            let latency_ms = entry.spec.algorithmic_latency_ms(sample_rate_hz)?;
            if latency_ms > max_latency_ms {
                max_latency_ms = latency_ms;
            }
            let risk = entry.spec.compute_smear_risk();
            *risk_histogram.entry(risk.level).or_insert(0) += 1;
            *algorithm_counts.entry(entry.spec.algorithm).or_insert(0) += 1;
            if matches!(risk.level, SmearRiskLevel::High | SmearRiskLevel::Severe) {
                high_risk_clips.insert(entry.clip_id);
            }
        }

        Ok(ClipPitchAuditReport {
            clip_count: self.entries.len(),
            active_shift_count,
            identity_count,
            max_abs_cents,
            max_latency_ms,
            risk_histogram,
            algorithm_counts,
            high_risk_clips,
        })
    }
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), PitchShiftSpecError> {
    if sample_rate_hz < MIN_SAMPLE_RATE_HZ || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(PitchShiftSpecError::SampleRateInvalid { sample_rate_hz });
    }
    Ok(())
}

fn split_total_cents(total_cents: f64) -> Result<(i8, f64), PitchShiftSpecError> {
    if !total_cents.is_finite() {
        return Err(PitchShiftSpecError::NonFiniteParameter {
            field: "total_cents",
        });
    }
    if total_cents < MIN_TOTAL_CENTS || total_cents > MAX_TOTAL_CENTS {
        return Err(PitchShiftSpecError::TotalShiftOutOfRange {
            total_cents,
            min_cents: MIN_TOTAL_CENTS,
            max_cents: MAX_TOTAL_CENTS,
        });
    }
    let rounded_st = (total_cents / 100.0).round();
    let clamped_st = rounded_st.clamp(f64::from(MIN_SEMITONES), f64::from(MAX_SEMITONES)) as i8;
    let fine = total_cents - f64::from(clamped_st) * 100.0;
    Ok((clamped_st, fine))
}

fn ms_to_samples(ms: f64, sample_rate_hz: u32) -> usize {
    if ms <= 0.0 {
        return 0;
    }
    ((ms * f64::from(sample_rate_hz)) / 1000.0).round() as usize
}

#[cfg(test)]
mod tests;
