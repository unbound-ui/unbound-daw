use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_CUTOFF_HZ: f64 = 300.0;
const MAX_CUTOFF_HZ: f64 = 2000.0;
const MIN_FEED_DB: f64 = 1.0;
const MAX_FEED_DB: f64 = 15.0;
const MIN_SAMPLE_RATE_HZ: u32 = 44_100;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MIN_LOW_FREQ_REF_HZ: f64 = 20.0;
const MAX_LOW_FREQ_REF_HZ: f64 = 300.0;
const MAX_PHASE_THRESHOLD_DEG: f64 = 45.0;
const MAX_MONO_SUM_ERROR_DB: f64 = 0.5;
const DEFAULT_PHASE_THRESHOLD_DEG: f64 = 15.0;
const DEFAULT_LOW_FREQ_REF_HZ: f64 = 100.0;
const CHECKPOINT_FREQS_HZ: [u32; 9] = [50, 100, 250, 500, 700, 1000, 2000, 4000, 10_000];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Bs2bPreset {
    Default,
    ChuMoy,
    JanMeier,
    Custom,
}

impl Bs2bPreset {
    pub fn nominal_cutoff_hz(self) -> Option<f64> {
        match self {
            Self::Default => Some(700.0),
            Self::ChuMoy => Some(700.0),
            Self::JanMeier => Some(650.0),
            Self::Custom => None,
        }
    }

    pub fn nominal_feed_db(self) -> Option<f64> {
        match self {
            Self::Default => Some(4.5),
            Self::ChuMoy => Some(6.0),
            Self::JanMeier => Some(9.5),
            Self::Custom => None,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Default => "标准默认 (700 Hz / 4.5 dB)",
            Self::ChuMoy => "Chu Moy (700 Hz / 6.0 dB)",
            Self::JanMeier => "Jan Meier (650 Hz / 9.5 dB)",
            Self::Custom => "自定义配置",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Bs2bViolationKind {
    LowFreqPhaseExcessive,
    MonoSumDeviation,
    InterlockBypassRequired,
}

impl Bs2bViolationKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LowFreqPhaseExcessive => "低频相位差超出允许阈值",
            Self::MonoSumDeviation => "单声道合并直流增益偏差超限",
            Self::InterlockBypassRequired => "双耳 HRTF 监听激活期间必须自动旁路交叉馈送",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bs2bCrossfeedSpec {
    pub preset: Bs2bPreset,
    pub cutoff_hz: f64,
    pub feed_db: f64,
    pub sample_rate_hz: u32,
    pub low_freq_ref_hz: f64,
    pub max_low_freq_phase_diff_deg: f64,
    pub binaural_hrtf_active: bool,
    pub bypassed: bool,
}

impl Bs2bCrossfeedSpec {
    pub fn from_preset(preset: Bs2bPreset, sample_rate_hz: u32) -> Result<Self, Bs2bSpecError> {
        let (cutoff_hz, feed_db) = match preset {
            Bs2bPreset::Default => (700.0, 4.5),
            Bs2bPreset::ChuMoy => (700.0, 6.0),
            Bs2bPreset::JanMeier => (650.0, 9.5),
            Bs2bPreset::Custom => (700.0, 4.5),
        };
        let spec = Self {
            preset,
            cutoff_hz,
            feed_db,
            sample_rate_hz,
            low_freq_ref_hz: DEFAULT_LOW_FREQ_REF_HZ,
            max_low_freq_phase_diff_deg: DEFAULT_PHASE_THRESHOLD_DEG,
            binaural_hrtf_active: false,
            bypassed: false,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), Bs2bSpecError> {
        if !self.cutoff_hz.is_finite()
            || !self.feed_db.is_finite()
            || !self.low_freq_ref_hz.is_finite()
            || !self.max_low_freq_phase_diff_deg.is_finite()
        {
            return Err(Bs2bSpecError::NonFiniteParameter);
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(Bs2bSpecError::SampleRateOutOfRange {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.cutoff_hz < MIN_CUTOFF_HZ || self.cutoff_hz > MAX_CUTOFF_HZ {
            return Err(Bs2bSpecError::CutoffOutOfRange {
                cutoff_hz: self.cutoff_hz,
            });
        }
        let max_nyquist_hz = f64::from(self.sample_rate_hz) * MAX_NYQUIST_RATIO;
        if self.cutoff_hz >= max_nyquist_hz {
            return Err(Bs2bSpecError::CutoffExceedsNyquistLimit {
                cutoff_hz: self.cutoff_hz,
                max_allowed_hz: max_nyquist_hz,
            });
        }
        if self.feed_db < MIN_FEED_DB || self.feed_db > MAX_FEED_DB {
            return Err(Bs2bSpecError::FeedAttenuationOutOfRange {
                feed_db: self.feed_db,
            });
        }
        if self.low_freq_ref_hz < MIN_LOW_FREQ_REF_HZ || self.low_freq_ref_hz > MAX_LOW_FREQ_REF_HZ
        {
            return Err(Bs2bSpecError::ReferenceFrequencyOutOfRange {
                ref_hz: self.low_freq_ref_hz,
            });
        }
        if self.low_freq_ref_hz >= self.cutoff_hz {
            return Err(Bs2bSpecError::ReferenceFrequencyNotBelowCutoff {
                ref_hz: self.low_freq_ref_hz,
                cutoff_hz: self.cutoff_hz,
            });
        }
        if self.max_low_freq_phase_diff_deg <= 0.0
            || self.max_low_freq_phase_diff_deg > MAX_PHASE_THRESHOLD_DEG
        {
            return Err(Bs2bSpecError::PhaseThresholdOutOfRange {
                threshold_deg: self.max_low_freq_phase_diff_deg,
            });
        }
        Ok(())
    }

    pub fn feed_gain_linear(&self) -> f64 {
        normalize_zero(10.0_f64.powf(-self.feed_db / 20.0))
    }

    pub fn pole_decay_x(&self) -> f64 {
        let omega = 2.0 * PI * self.cutoff_hz;
        normalize_zero((-omega / f64::from(self.sample_rate_hz)).exp())
    }

    pub fn crossfeed_coeffs(&self) -> Bs2bFilterCoeffs {
        let x = self.pole_decay_x();
        let feed_gain = self.feed_gain_linear();
        let level_norm = 1.0 / (1.0 + feed_gain);
        let a0_lo = (1.0 - x) * feed_gain * level_norm;
        let b1_lo = -x;
        let a0_hi = level_norm;
        let a1_hi = -level_norm * x;
        let b1_hi = -x;
        Bs2bFilterCoeffs {
            a0_lo: normalize_zero(a0_lo),
            b1_lo: normalize_zero(b1_lo),
            a0_hi: normalize_zero(a0_hi),
            a1_hi: normalize_zero(a1_hi),
            b1_hi: normalize_zero(b1_hi),
            level_norm: normalize_zero(level_norm),
        }
    }

    pub fn crossfeed_response_at(&self, freq_hz: f64) -> (f64, f64) {
        let ratio = freq_hz / self.cutoff_hz;
        let feed_gain = self.feed_gain_linear();
        let mag = feed_gain / (1.0 + ratio * ratio).sqrt();
        let phase_deg = -ratio.atan().to_degrees();
        (normalize_zero(mag), normalize_zero(phase_deg))
    }

    pub fn crossfeed_attenuation_db_at(&self, freq_hz: f64) -> f64 {
        let (mag, _) = self.crossfeed_response_at(freq_hz);
        if mag <= 1e-20 {
            return -400.0;
        }
        normalize_zero(20.0 * mag.log10())
    }

    pub fn low_freq_phase_diff_deg(&self) -> f64 {
        let (_, phase_deg) = self.crossfeed_response_at(self.low_freq_ref_hz);
        normalize_zero(phase_deg.abs())
    }

    pub fn mono_sum_dc_error_db(&self) -> f64 {
        let coeffs = self.crossfeed_coeffs();
        let dc_lo = coeffs.a0_lo / (1.0 + coeffs.b1_lo);
        let dc_hi = (coeffs.a0_hi + coeffs.a1_hi) / (1.0 + coeffs.b1_hi);
        let sum_dc = dc_lo + dc_hi;
        if sum_dc <= 1e-20 {
            return -400.0;
        }
        normalize_zero((20.0 * sum_dc.log10()).abs())
    }

    pub fn evaluate(&self) -> Result<Bs2bComplianceReport, Bs2bSpecError> {
        self.validate()?;
        let coeffs = self.crossfeed_coeffs();
        let feed_gain_linear = self.feed_gain_linear();
        let low_freq_phase_diff_deg = self.low_freq_phase_diff_deg();
        let (_, cutoff_phase_deg) = self.crossfeed_response_at(self.cutoff_hz);
        let mono_sum_dc_error_db = self.mono_sum_dc_error_db();
        let interlock_bypassed = self.binaural_hrtf_active;
        let effective_bypassed = self.bypassed || interlock_bypassed;

        let mut violations = BTreeSet::new();
        if low_freq_phase_diff_deg > self.max_low_freq_phase_diff_deg {
            violations.insert(Bs2bViolationKind::LowFreqPhaseExcessive);
        }
        if mono_sum_dc_error_db > MAX_MONO_SUM_ERROR_DB {
            violations.insert(Bs2bViolationKind::MonoSumDeviation);
        }
        if self.binaural_hrtf_active && !self.bypassed {
            violations.insert(Bs2bViolationKind::InterlockBypassRequired);
        }

        let mut stage_metrics_db = BTreeMap::new();
        for freq in CHECKPOINT_FREQS_HZ {
            stage_metrics_db.insert(freq, self.crossfeed_attenuation_db_at(f64::from(freq)));
        }

        let compliant = violations.is_empty();
        Ok(Bs2bComplianceReport {
            preset: self.preset,
            effective_bypassed,
            interlock_bypassed,
            feed_gain_linear,
            pole_decay_x: coeffs.b1_lo.abs(),
            low_freq_phase_diff_deg,
            cutoff_phase_deg,
            mono_sum_dc_error_db,
            compliant,
            violations,
            stage_metrics_db,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bs2bFilterCoeffs {
    pub a0_lo: f64,
    pub b1_lo: f64,
    pub a0_hi: f64,
    pub a1_hi: f64,
    pub b1_hi: f64,
    pub level_norm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bs2bComplianceReport {
    pub preset: Bs2bPreset,
    pub effective_bypassed: bool,
    pub interlock_bypassed: bool,
    pub feed_gain_linear: f64,
    pub pole_decay_x: f64,
    pub low_freq_phase_diff_deg: f64,
    pub cutoff_phase_deg: f64,
    pub mono_sum_dc_error_db: f64,
    pub compliant: bool,
    pub violations: BTreeSet<Bs2bViolationKind>,
    pub stage_metrics_db: BTreeMap<u32, f64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bs2bProfileCatalog {
    profiles: BTreeMap<String, Bs2bCrossfeedSpec>,
}

impl Bs2bProfileCatalog {
    pub fn new() -> Self {
        Self {
            profiles: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, name: &str, spec: Bs2bCrossfeedSpec) -> Result<(), Bs2bSpecError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(Bs2bSpecError::EmptyProfileName);
        }
        spec.validate()?;
        self.profiles.insert(trimmed.to_string(), spec);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<&Bs2bCrossfeedSpec> {
        self.profiles.get(name.trim())
    }

    pub fn len(&self) -> usize {
        self.profiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.profiles.is_empty()
    }

    pub fn evaluate_all(&self) -> Result<BTreeMap<String, Bs2bComplianceReport>, Bs2bSpecError> {
        let mut results = BTreeMap::new();
        for (name, spec) in &self.profiles {
            results.insert(name.clone(), spec.evaluate()?);
        }
        Ok(results)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Bs2bSpecError {
    NonFiniteParameter,
    SampleRateOutOfRange { sample_rate_hz: u32 },
    CutoffOutOfRange { cutoff_hz: f64 },
    CutoffExceedsNyquistLimit { cutoff_hz: f64, max_allowed_hz: f64 },
    FeedAttenuationOutOfRange { feed_db: f64 },
    ReferenceFrequencyOutOfRange { ref_hz: f64 },
    ReferenceFrequencyNotBelowCutoff { ref_hz: f64, cutoff_hz: f64 },
    PhaseThresholdOutOfRange { threshold_deg: f64 },
    EmptyProfileName,
}

impl Bs2bSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteParameter => "交叉馈送参数包含非法数值（NaN 或无穷大）",
            Self::SampleRateOutOfRange { .. } => "采样率超出支持范围（44100 Hz 至 384000 Hz）",
            Self::CutoffOutOfRange { .. } => "交叉馈送截止频率超出允许范围（300 Hz 至 2000 Hz）",
            Self::CutoffExceedsNyquistLimit { .. } => "交叉馈送截止频率超过采样率奈奎斯特安全上限",
            Self::FeedAttenuationOutOfRange { .. } => {
                "交叉馈送衰减电平超出允许范围（1.0 dB 至 15.0 dB）"
            }
            Self::ReferenceFrequencyOutOfRange { .. } => {
                "低频相位校验参考频率超出范围（20 Hz 至 300 Hz）"
            }
            Self::ReferenceFrequencyNotBelowCutoff { .. } => "低频相位校验参考频率必须低于截止频率",
            Self::PhaseThresholdOutOfRange { .. } => "低频相位差阈值必须位于 (0, 45] 度范围内",
            Self::EmptyProfileName => "交叉馈送配置档案名称不能为空",
        }
    }
}

impl fmt::Display for Bs2bSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl std::error::Error for Bs2bSpecError {}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

#[cfg(test)]
mod tests;
