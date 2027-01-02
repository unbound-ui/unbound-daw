use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_SAMPLE_RATE_HZ: u32 = 44_100;
const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
const MIN_DELAY_SAMPLES: usize = 31;
const MAX_DELAY_SAMPLES_48K: usize = 16_384;
const MIN_CROSSOVER_HZ: f64 = 20.0;
const MAX_MODULATION_DEPTH_MS: f64 = 8.0;
const MAX_MODULATION_RATE_HZ: f64 = 8.0;
const MIN_RT60_SEC: f64 = 0.05;
const MAX_RT60_SEC: f64 = 60.0;
const DEFAULT_ORTHOGONALITY_TOL: f64 = 1.0e-9;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FdnMatrixSpecError {
    InvalidChannelOrder {
        order: usize,
    },
    InvalidSampleRate {
        rate_hz: u32,
    },
    NonPositiveDelayLength {
        channel: usize,
        samples: usize,
    },
    DuplicateDelayLength {
        samples: usize,
    },
    DelayLengthOutOfRange {
        channel: usize,
        samples: usize,
        min: usize,
        max: usize,
    },
    DelayCountMismatch {
        expected: usize,
        actual: usize,
    },
    InvalidRt60Range {
        low_sec: String,
        high_sec: String,
    },
    DampingExceedsRt60 {
        low_sec: String,
        high_sec: String,
    },
    InvalidCrossoverFreq {
        freq_hz: String,
        nyquist_hz: String,
    },
    InvalidModulationDepth {
        depth_ms: String,
        max_ms: String,
    },
    InvalidModulationRate {
        rate_hz: String,
    },
    InvalidMatrixDimension {
        expected: usize,
        actual: usize,
    },
    InvalidHouseholderVector,
    NonOrthogonalMatrix {
        max_error: String,
    },
    InvalidFeedbackGain {
        channel: usize,
        gain: String,
    },
    EmptyPresetName,
    PresetNotFound {
        name: String,
    },
    InvalidInputVector,
}

impl fmt::Display for FdnMatrixSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannelOrder { order } => {
                write!(f, "FDN 通道阶数无效：{order}，仅支持 4、8 或 16 阶")
            }
            Self::InvalidSampleRate { rate_hz } => {
                write!(
                    f,
                    "采样率无效：{rate_hz}Hz，必须位于 {MIN_SAMPLE_RATE_HZ}Hz 至 {MAX_SAMPLE_RATE_HZ}Hz 之间"
                )
            }
            Self::NonPositiveDelayLength { channel, samples } => {
                write!(
                    f,
                    "第 {channel} 条延迟线长度必须大于 0，当前为 {samples} 采样点"
                )
            }
            Self::DuplicateDelayLength { samples } => {
                write!(
                    f,
                    "延迟线长度存在重复值 {samples} 采样点，会导致模态重叠与金属染色"
                )
            }
            Self::DelayLengthOutOfRange {
                channel,
                samples,
                min,
                max,
            } => {
                write!(
                    f,
                    "第 {channel} 条延迟线长度 {samples} 采样点超出允许范围 [{min}, {max}]"
                )
            }
            Self::DelayCountMismatch { expected, actual } => {
                write!(f, "延迟线数量不匹配：期望 {expected}，实际 {actual}")
            }
            Self::InvalidRt60Range { low_sec, high_sec } => {
                write!(
                    f,
                    "混响时间参数无效：低频 RT60={low_sec}s，高频 RT60={high_sec}s"
                )
            }
            Self::DampingExceedsRt60 { low_sec, high_sec } => {
                write!(
                    f,
                    "高频阻尼 RT60（{high_sec}s）不得高于低频 RT60（{low_sec}s）"
                )
            }
            Self::InvalidCrossoverFreq {
                freq_hz,
                nyquist_hz,
            } => {
                write!(
                    f,
                    "高频阻尼转折频率 {freq_hz}Hz 必须位于 ({MIN_CROSSOVER_HZ}Hz, {nyquist_hz}Hz) 范围内"
                )
            }
            Self::InvalidModulationDepth { depth_ms, max_ms } => {
                write!(f, "调制深度 {depth_ms}ms 超出允许范围 [0, {max_ms}ms]")
            }
            Self::InvalidModulationRate { rate_hz } => {
                write!(
                    f,
                    "调制速率 {rate_hz}Hz 超出允许范围 [0, {MAX_MODULATION_RATE_HZ}Hz]"
                )
            }
            Self::InvalidMatrixDimension { expected, actual } => {
                write!(
                    f,
                    "反馈矩阵维度不匹配：期望 {expected}×{expected}，实际长度 {actual}"
                )
            }
            Self::InvalidHouseholderVector => {
                write!(f, "Householder 反射向量无效：不能为零向量或包含非有限数值")
            }
            Self::NonOrthogonalMatrix { max_error } => {
                write!(f, "反馈矩阵不满足正交性约束，最大误差 {max_error}")
            }
            Self::InvalidFeedbackGain { channel, gain } => {
                write!(
                    f,
                    "第 {channel} 条通道反馈增益 {gain} 非法或超出稳定区间 (0, 1)"
                )
            }
            Self::EmptyPresetName => write!(f, "预设名称不能为空"),
            Self::PresetNotFound { name } => write!(f, "未找到名为“{name}”的混响尾音预设"),
            Self::InvalidInputVector => {
                write!(f, "输入信号向量无效：长度不匹配或包含非有限数值")
            }
        }
    }
}

impl std::error::Error for FdnMatrixSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FdnOrder {
    Four = 4,
    Eight = 8,
    Sixteen = 16,
}

impl FdnOrder {
    pub fn as_usize(self) -> usize {
        self as usize
    }

    pub fn from_usize(order: usize) -> Result<Self, FdnMatrixSpecError> {
        match order {
            4 => Ok(Self::Four),
            8 => Ok(Self::Eight),
            16 => Ok(Self::Sixteen),
            _ => Err(FdnMatrixSpecError::InvalidChannelOrder { order }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoomTailPresetKind {
    Chamber,
    Studio,
    Hall,
    Cathedral,
    Plate,
}

impl RoomTailPresetKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Chamber => "混响室",
            Self::Studio => "录音棚",
            Self::Hall => "音乐厅",
            Self::Cathedral => "大教堂",
            Self::Plate => "板式混响",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DampingCurveKind {
    OnePoleLowpass,
    HighShelf,
    DualBandSplit,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HouseholderMatrix {
    order: FdnOrder,
    entries: Vec<f64>,
    unit_vector: Vec<f64>,
}

impl HouseholderMatrix {
    pub fn canonical_uniform(order: FdnOrder) -> Self {
        let n = order.as_usize();
        let inv_sqrt_n = 1.0 / (n as f64).sqrt();
        let unit_vector = vec![inv_sqrt_n; n];
        let coeff = 2.0 / (n as f64);
        let mut entries = vec![0.0; n * n];
        for r in 0..n {
            for c in 0..n {
                let identity = if r == c { 1.0 } else { 0.0 };
                entries[r * n + c] = identity - coeff;
            }
        }
        Self {
            order,
            entries,
            unit_vector,
        }
    }

    pub fn from_reflection_vector(
        order: FdnOrder,
        vector: &[f64],
    ) -> Result<Self, FdnMatrixSpecError> {
        let n = order.as_usize();
        if vector.len() != n {
            return Err(FdnMatrixSpecError::InvalidMatrixDimension {
                expected: n,
                actual: vector.len(),
            });
        }
        let mut norm_sq = 0.0;
        for &val in vector {
            if !val.is_finite() {
                return Err(FdnMatrixSpecError::InvalidHouseholderVector);
            }
            norm_sq += val * val;
        }
        if norm_sq <= f64::EPSILON {
            return Err(FdnMatrixSpecError::InvalidHouseholderVector);
        }
        let norm = norm_sq.sqrt();
        let mut unit_vector = Vec::with_capacity(n);
        for &val in vector {
            unit_vector.push(val / norm);
        }
        let mut entries = vec![0.0; n * n];
        for r in 0..n {
            for c in 0..n {
                let identity = if r == c { 1.0 } else { 0.0 };
                entries[r * n + c] = identity - 2.0 * unit_vector[r] * unit_vector[c];
            }
        }
        Ok(Self {
            order,
            entries,
            unit_vector,
        })
    }

    pub fn from_signed_vector(order: FdnOrder, signs: &[f64]) -> Result<Self, FdnMatrixSpecError> {
        let n = order.as_usize();
        if signs.len() != n {
            return Err(FdnMatrixSpecError::InvalidMatrixDimension {
                expected: n,
                actual: signs.len(),
            });
        }
        let mut normalized = Vec::with_capacity(n);
        for &s in signs {
            if !s.is_finite() || (s.abs() - 1.0).abs() > 1.0e-12 {
                return Err(FdnMatrixSpecError::InvalidHouseholderVector);
            }
            normalized.push(s);
        }
        Self::from_reflection_vector(order, &normalized)
    }

    pub fn from_raw_entries(
        order: FdnOrder,
        entries: Vec<f64>,
    ) -> Result<Self, FdnMatrixSpecError> {
        let n = order.as_usize();
        if entries.len() != n * n {
            return Err(FdnMatrixSpecError::InvalidMatrixDimension {
                expected: n,
                actual: entries.len(),
            });
        }
        for &val in &entries {
            if !val.is_finite() {
                return Err(FdnMatrixSpecError::NonOrthogonalMatrix {
                    max_error: "非有限值".to_string(),
                });
            }
        }
        let matrix = Self {
            order,
            entries,
            unit_vector: vec![0.0; n],
        };
        matrix.verify_orthogonality(DEFAULT_ORTHOGONALITY_TOL)?;
        Ok(matrix)
    }

    pub fn order(&self) -> FdnOrder {
        self.order
    }

    pub fn entries(&self) -> &[f64] {
        &self.entries
    }

    pub fn unit_vector(&self) -> &[f64] {
        &self.unit_vector
    }

    pub fn get(&self, row: usize, col: usize) -> Option<f64> {
        let n = self.order.as_usize();
        if row >= n || col >= n {
            return None;
        }
        self.entries.get(row * n + col).copied()
    }

    pub fn apply(&self, input: &[f64], output: &mut [f64]) -> Result<(), FdnMatrixSpecError> {
        let n = self.order.as_usize();
        if input.len() != n || output.len() != n {
            return Err(FdnMatrixSpecError::InvalidInputVector);
        }
        for &val in input {
            if !val.is_finite() {
                return Err(FdnMatrixSpecError::InvalidInputVector);
            }
        }
        for (r, out_slot) in output.iter_mut().enumerate() {
            let mut acc = 0.0;
            for (c, &in_val) in input.iter().enumerate() {
                acc += self.entries[r * n + c] * in_val;
            }
            *out_slot = acc;
        }
        Ok(())
    }

    pub fn verify_orthogonality(&self, tolerance: f64) -> Result<f64, FdnMatrixSpecError> {
        let n = self.order.as_usize();
        let tol = if tolerance.is_finite() && tolerance >= 0.0 {
            tolerance
        } else {
            DEFAULT_ORTHOGONALITY_TOL
        };
        let mut max_err = 0.0_f64;
        for i in 0..n {
            for j in 0..n {
                let mut dot = 0.0;
                for k in 0..n {
                    dot += self.entries[k * n + i] * self.entries[k * n + j];
                }
                let target = if i == j { 1.0 } else { 0.0 };
                let err = (dot - target).abs();
                if err > max_err {
                    max_err = err;
                }
            }
        }
        if max_err > tol {
            return Err(FdnMatrixSpecError::NonOrthogonalMatrix {
                max_error: format!("{max_err:.3e}"),
            });
        }
        Ok(max_err)
    }

    pub fn verify_symmetry(&self, tolerance: f64) -> Result<f64, FdnMatrixSpecError> {
        let n = self.order.as_usize();
        let mut max_err = 0.0_f64;
        for r in 0..n {
            for c in (r + 1)..n {
                let err = (self.entries[r * n + c] - self.entries[c * n + r]).abs();
                if err > max_err {
                    max_err = err;
                }
            }
        }
        if max_err > tolerance {
            return Err(FdnMatrixSpecError::NonOrthogonalMatrix {
                max_error: format!("{max_err:.3e}"),
            });
        }
        Ok(max_err)
    }

    pub fn energy_preservation_error(&self, input: &[f64]) -> Result<f64, FdnMatrixSpecError> {
        let n = self.order.as_usize();
        let mut output = vec![0.0; n];
        self.apply(input, &mut output)?;
        let e_in = energy_norm_sq(input);
        let e_out = energy_norm_sq(&output);
        Ok((e_out - e_in).abs())
    }

    pub fn determinant_sign(&self) -> i32 {
        -1
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HighFreqDampingParams {
    pub curve: DampingCurveKind,
    pub rt60_low_sec: f64,
    pub rt60_high_sec: f64,
    pub crossover_hz: f64,
    pub sample_rate_hz: u32,
}

impl HighFreqDampingParams {
    pub fn new(
        curve: DampingCurveKind,
        rt60_low_sec: f64,
        rt60_high_sec: f64,
        crossover_hz: f64,
        sample_rate_hz: u32,
    ) -> Result<Self, FdnMatrixSpecError> {
        let params = Self {
            curve,
            rt60_low_sec,
            rt60_high_sec,
            crossover_hz,
            sample_rate_hz,
        };
        params.validate()?;
        Ok(params)
    }

    pub fn validate(&self) -> Result<(), FdnMatrixSpecError> {
        validate_sample_rate(self.sample_rate_hz)?;
        if !self.rt60_low_sec.is_finite()
            || !self.rt60_high_sec.is_finite()
            || self.rt60_low_sec < MIN_RT60_SEC
            || self.rt60_low_sec > MAX_RT60_SEC
            || self.rt60_high_sec < MIN_RT60_SEC
            || self.rt60_high_sec > MAX_RT60_SEC
        {
            return Err(FdnMatrixSpecError::InvalidRt60Range {
                low_sec: format!("{:.3}", self.rt60_low_sec),
                high_sec: format!("{:.3}", self.rt60_high_sec),
            });
        }
        if self.rt60_high_sec > self.rt60_low_sec {
            return Err(FdnMatrixSpecError::DampingExceedsRt60 {
                low_sec: format!("{:.3}", self.rt60_low_sec),
                high_sec: format!("{:.3}", self.rt60_high_sec),
            });
        }
        let nyquist = f64::from(self.sample_rate_hz) * 0.5;
        if !self.crossover_hz.is_finite()
            || self.crossover_hz <= MIN_CROSSOVER_HZ
            || self.crossover_hz >= nyquist
        {
            return Err(FdnMatrixSpecError::InvalidCrossoverFreq {
                freq_hz: format!("{:.1}", self.crossover_hz),
                nyquist_hz: format!("{nyquist:.1}"),
            });
        }
        Ok(())
    }

    pub fn channel_feedback_gain(&self, delay_samples: usize) -> Result<f64, FdnMatrixSpecError> {
        self.validate()?;
        let delay_sec = delay_samples as f64 / f64::from(self.sample_rate_hz);
        let gain = 10.0_f64.powf(-3.0 * delay_sec / self.rt60_low_sec);
        if !gain.is_finite() || gain <= 0.0 || gain >= 1.0 {
            return Err(FdnMatrixSpecError::InvalidFeedbackGain {
                channel: 0,
                gain: format!("{gain:.6}"),
            });
        }
        Ok(gain)
    }

    pub fn channel_high_freq_gain(&self, delay_samples: usize) -> Result<f64, FdnMatrixSpecError> {
        self.validate()?;
        let delay_sec = delay_samples as f64 / f64::from(self.sample_rate_hz);
        let gain = 10.0_f64.powf(-3.0 * delay_sec / self.rt60_high_sec);
        if !gain.is_finite() || gain <= 0.0 || gain >= 1.0 {
            return Err(FdnMatrixSpecError::InvalidFeedbackGain {
                channel: 0,
                gain: format!("{gain:.6}"),
            });
        }
        Ok(gain)
    }

    pub fn one_pole_damping_coeff(&self, delay_samples: usize) -> Result<f64, FdnMatrixSpecError> {
        let g_dc = self.channel_feedback_gain(delay_samples)?;
        let g_hf = self.channel_high_freq_gain(delay_samples)?;
        let ratio = (g_hf / g_dc).clamp(1.0e-6, 1.0);
        let alpha = (1.0 - ratio) / (1.0 + ratio);
        let omega =
            2.0 * core::f64::consts::PI * self.crossover_hz / f64::from(self.sample_rate_hz);
        let freq_weight = (1.0 - omega.cos()) * 0.5;
        let coeff = (alpha * (0.5 + 0.5 * (1.0 - freq_weight))).clamp(0.0, 0.995);
        Ok(coeff)
    }

    pub fn high_shelf_gains(&self, delay_samples: usize) -> Result<(f64, f64), FdnMatrixSpecError> {
        let g_dc = self.channel_feedback_gain(delay_samples)?;
        let g_hf = self.channel_high_freq_gain(delay_samples)?;
        Ok((g_dc, g_hf / g_dc))
    }

    pub fn rt60_ratio(&self) -> f64 {
        if self.rt60_low_sec <= 0.0 {
            0.0
        } else {
            self.rt60_high_sec / self.rt60_low_sec
        }
    }

    pub fn excess_hf_decay_db_per_sec(&self) -> f64 {
        if self.rt60_low_sec <= 0.0 || self.rt60_high_sec <= 0.0 {
            0.0
        } else {
            60.0 / self.rt60_high_sec - 60.0 / self.rt60_low_sec
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DelayLineProfile {
    pub channel: usize,
    pub length_samples: usize,
    pub delay_ms: f64,
    pub is_prime: bool,
    pub modulation_depth_ms: f64,
    pub modulation_rate_hz: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FdnStabilityReport {
    pub is_stable: bool,
    pub matrix_orthogonality_error: f64,
    pub max_channel_dc_gain: f64,
    pub max_channel_hf_gain: f64,
    pub spectral_radius_upper_bound: f64,
    pub coprime_pair_ratio: f64,
    pub all_delays_prime: bool,
    pub diagnostics: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FdnTailSpec {
    pub preset_name: String,
    pub preset_kind: RoomTailPresetKind,
    pub order: FdnOrder,
    pub sample_rate_hz: u32,
    pub delay_lengths: Vec<usize>,
    pub damping: HighFreqDampingParams,
    pub matrix: HouseholderMatrix,
    pub modulation_depth_ms: f64,
    pub modulation_rate_hz: f64,
}

impl FdnTailSpec {
    pub fn validate(&self) -> Result<(), FdnMatrixSpecError> {
        if self.preset_name.trim().is_empty() {
            return Err(FdnMatrixSpecError::EmptyPresetName);
        }
        validate_sample_rate(self.sample_rate_hz)?;
        let n = self.order.as_usize();
        if self.delay_lengths.len() != n {
            return Err(FdnMatrixSpecError::DelayCountMismatch {
                expected: n,
                actual: self.delay_lengths.len(),
            });
        }
        if self.matrix.order() != self.order {
            return Err(FdnMatrixSpecError::InvalidMatrixDimension {
                expected: n,
                actual: self.matrix.entries().len(),
            });
        }
        self.matrix
            .verify_orthogonality(DEFAULT_ORTHOGONALITY_TOL)?;
        let max_delay = max_delay_for_sample_rate(self.sample_rate_hz);
        let mut seen = BTreeSet::new();
        for (idx, &len) in self.delay_lengths.iter().enumerate() {
            if len == 0 {
                return Err(FdnMatrixSpecError::NonPositiveDelayLength {
                    channel: idx,
                    samples: len,
                });
            }
            if len < MIN_DELAY_SAMPLES || len > max_delay {
                return Err(FdnMatrixSpecError::DelayLengthOutOfRange {
                    channel: idx,
                    samples: len,
                    min: MIN_DELAY_SAMPLES,
                    max: max_delay,
                });
            }
            if !seen.insert(len) {
                return Err(FdnMatrixSpecError::DuplicateDelayLength { samples: len });
            }
        }
        self.damping.validate()?;
        if !self.modulation_depth_ms.is_finite()
            || self.modulation_depth_ms < 0.0
            || self.modulation_depth_ms > MAX_MODULATION_DEPTH_MS
        {
            return Err(FdnMatrixSpecError::InvalidModulationDepth {
                depth_ms: format!("{:.3}", self.modulation_depth_ms),
                max_ms: format!("{MAX_MODULATION_DEPTH_MS:.3}"),
            });
        }
        if !self.modulation_rate_hz.is_finite()
            || self.modulation_rate_hz < 0.0
            || self.modulation_rate_hz > MAX_MODULATION_RATE_HZ
        {
            return Err(FdnMatrixSpecError::InvalidModulationRate {
                rate_hz: format!("{:.3}", self.modulation_rate_hz),
            });
        }
        Ok(())
    }

    pub fn delay_profiles(&self) -> Vec<DelayLineProfile> {
        let sr = f64::from(self.sample_rate_hz);
        let n = self.delay_lengths.len().max(1) as f64;
        self.delay_lengths
            .iter()
            .enumerate()
            .map(|(ch, &samples)| {
                let offset = 1.0 + 0.07 * (ch as f64 - n * 0.5) / n;
                DelayLineProfile {
                    channel: ch,
                    length_samples: samples,
                    delay_ms: (samples as f64 / sr) * 1000.0,
                    is_prime: is_prime(samples),
                    modulation_depth_ms: self.modulation_depth_ms,
                    modulation_rate_hz: (self.modulation_rate_hz * offset)
                        .clamp(0.0, MAX_MODULATION_RATE_HZ),
                }
            })
            .collect()
    }

    pub fn per_channel_dc_gains(&self) -> Result<Vec<f64>, FdnMatrixSpecError> {
        self.validate()?;
        let mut gains = Vec::with_capacity(self.delay_lengths.len());
        for (ch, &len) in self.delay_lengths.iter().enumerate() {
            let g = self.damping.channel_feedback_gain(len).map_err(|_| {
                FdnMatrixSpecError::InvalidFeedbackGain {
                    channel: ch,
                    gain: "越界".to_string(),
                }
            })?;
            gains.push(g);
        }
        Ok(gains)
    }

    pub fn per_channel_hf_gains(&self) -> Result<Vec<f64>, FdnMatrixSpecError> {
        self.validate()?;
        let mut gains = Vec::with_capacity(self.delay_lengths.len());
        for (ch, &len) in self.delay_lengths.iter().enumerate() {
            let g = self.damping.channel_high_freq_gain(len).map_err(|_| {
                FdnMatrixSpecError::InvalidFeedbackGain {
                    channel: ch,
                    gain: "越界".to_string(),
                }
            })?;
            gains.push(g);
        }
        Ok(gains)
    }

    pub fn per_channel_damping_coeffs(&self) -> Result<Vec<f64>, FdnMatrixSpecError> {
        self.validate()?;
        let mut coeffs = Vec::with_capacity(self.delay_lengths.len());
        for &len in &self.delay_lengths {
            coeffs.push(self.damping.one_pole_damping_coeff(len)?);
        }
        Ok(coeffs)
    }

    pub fn pairwise_coprime_ratio(&self) -> f64 {
        let count = self.delay_lengths.len();
        if count < 2 {
            return 1.0;
        }
        let mut total_pairs = 0usize;
        let mut coprime_pairs = 0usize;
        for i in 0..count {
            for j in (i + 1)..count {
                total_pairs += 1;
                if gcd(self.delay_lengths[i], self.delay_lengths[j]) == 1 {
                    coprime_pairs += 1;
                }
            }
        }
        if total_pairs == 0 {
            1.0
        } else {
            coprime_pairs as f64 / total_pairs as f64
        }
    }

    pub fn min_delay_ms(&self) -> f64 {
        let min_s = self.delay_lengths.iter().copied().min().unwrap_or(0);
        (min_s as f64 / f64::from(self.sample_rate_hz)) * 1000.0
    }

    pub fn max_delay_ms(&self) -> f64 {
        let max_s = self.delay_lengths.iter().copied().max().unwrap_or(0);
        (max_s as f64 / f64::from(self.sample_rate_hz)) * 1000.0
    }

    pub fn mean_delay_ms(&self) -> f64 {
        if self.delay_lengths.is_empty() {
            return 0.0;
        }
        let sum: usize = self.delay_lengths.iter().sum();
        let mean_s = sum as f64 / self.delay_lengths.len() as f64;
        (mean_s / f64::from(self.sample_rate_hz)) * 1000.0
    }

    pub fn delay_spread_ratio(&self) -> f64 {
        let min_ms = self.min_delay_ms();
        if min_ms <= 0.0 {
            0.0
        } else {
            self.max_delay_ms() / min_ms
        }
    }

    pub fn echo_density_estimate_per_sec(&self) -> f64 {
        let mean_ms = self.mean_delay_ms();
        if mean_ms <= 0.0 {
            0.0
        } else {
            (self.order.as_usize() as f64) / (mean_ms * 0.001)
        }
    }

    pub fn evaluate_stability(&self) -> Result<FdnStabilityReport, FdnMatrixSpecError> {
        self.validate()?;
        let ortho_err = self
            .matrix
            .verify_orthogonality(DEFAULT_ORTHOGONALITY_TOL)?;
        let dc_gains = self.per_channel_dc_gains()?;
        let hf_gains = self.per_channel_hf_gains()?;
        let max_dc = dc_gains.iter().copied().fold(0.0_f64, f64::max);
        let max_hf = hf_gains.iter().copied().fold(0.0_f64, f64::max);
        let radius = spectral_radius_upper_bound(&self.matrix, &dc_gains)?;
        let coprime_ratio = self.pairwise_coprime_ratio();
        let all_prime = self.delay_lengths.iter().copied().all(is_prime);
        let is_stable = radius < 1.0 && ortho_err <= DEFAULT_ORTHOGONALITY_TOL && max_hf <= max_dc;
        let mut diagnostics = BTreeMap::new();
        diagnostics.insert(
            "房间类型".to_string(),
            self.preset_kind.label_zh().to_string(),
        );
        diagnostics.insert("矩阵阶数".to_string(), format!("{}", self.order.as_usize()));
        diagnostics.insert("正交误差".to_string(), format!("{ortho_err:.3e}"));
        diagnostics.insert("最大低频增益".to_string(), format!("{max_dc:.6}"));
        diagnostics.insert("最大高频增益".to_string(), format!("{max_hf:.6}"));
        diagnostics.insert("谱半径上界".to_string(), format!("{radius:.6}"));
        diagnostics.insert("互质比例".to_string(), format!("{coprime_ratio:.4}"));
        diagnostics.insert(
            "全质数延迟".to_string(),
            if all_prime { "是" } else { "否" }.to_string(),
        );
        Ok(FdnStabilityReport {
            is_stable,
            matrix_orthogonality_error: ortho_err,
            max_channel_dc_gain: max_dc,
            max_channel_hf_gain: max_hf,
            spectral_radius_upper_bound: radius,
            coprime_pair_ratio: coprime_ratio,
            all_delays_prime: all_prime,
            diagnostics,
        })
    }

    pub fn compute_preset_fingerprint(&self) -> String {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in self.preset_name.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        let meta = [
            self.order.as_usize() as u64,
            u64::from(self.sample_rate_hz),
            self.damping.rt60_low_sec.to_bits(),
            self.damping.rt60_high_sec.to_bits(),
            self.damping.crossover_hz.to_bits(),
            self.modulation_depth_ms.to_bits(),
            self.modulation_rate_hz.to_bits(),
        ];
        for word in meta {
            for b in word.to_le_bytes() {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }
        for &len in &self.delay_lengths {
            for b in (len as u64).to_le_bytes() {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }
        format!("{hash:016x}")
    }
}

#[derive(Debug, Clone, Default)]
pub struct FdnPresetCatalog {
    presets: BTreeMap<String, FdnTailSpec>,
}

impl FdnPresetCatalog {
    pub fn new() -> Self {
        Self {
            presets: BTreeMap::new(),
        }
    }

    pub fn with_default_presets(sample_rate_hz: u32) -> Result<Self, FdnMatrixSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        let mut catalog = Self::new();
        let defs = [
            (
                "chamber_4",
                RoomTailPresetKind::Chamber,
                FdnOrder::Four,
                DampingCurveKind::OnePoleLowpass,
                0.85,
                0.48,
                3_800.0,
                0.35,
                0.7,
            ),
            (
                "studio_8",
                RoomTailPresetKind::Studio,
                FdnOrder::Eight,
                DampingCurveKind::HighShelf,
                1.25,
                0.65,
                4_500.0,
                0.45,
                0.85,
            ),
            (
                "hall_8",
                RoomTailPresetKind::Hall,
                FdnOrder::Eight,
                DampingCurveKind::DualBandSplit,
                2.40,
                1.10,
                3_200.0,
                0.60,
                0.62,
            ),
            (
                "cathedral_16",
                RoomTailPresetKind::Cathedral,
                FdnOrder::Sixteen,
                DampingCurveKind::DualBandSplit,
                5.20,
                1.85,
                2_600.0,
                0.85,
                0.41,
            ),
            (
                "plate_8",
                RoomTailPresetKind::Plate,
                FdnOrder::Eight,
                DampingCurveKind::HighShelf,
                1.80,
                1.15,
                6_200.0,
                0.28,
                1.25,
            ),
        ];

        for (name, kind, order, curve, rt_low, rt_high, xover, depth, rate) in defs {
            let delays = default_delay_lengths(order, kind, sample_rate_hz)?;
            let damping =
                HighFreqDampingParams::new(curve, rt_low, rt_high, xover, sample_rate_hz)?;
            let matrix = HouseholderMatrix::canonical_uniform(order);
            let spec = FdnTailSpec {
                preset_name: name.to_string(),
                preset_kind: kind,
                order,
                sample_rate_hz,
                delay_lengths: delays,
                damping,
                matrix,
                modulation_depth_ms: depth,
                modulation_rate_hz: rate,
            };
            catalog.register(spec)?;
        }
        Ok(catalog)
    }

    pub fn register(&mut self, spec: FdnTailSpec) -> Result<(), FdnMatrixSpecError> {
        spec.validate()?;
        self.presets.insert(spec.preset_name.clone(), spec);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<&FdnTailSpec, FdnMatrixSpecError> {
        self.presets
            .get(name)
            .ok_or_else(|| FdnMatrixSpecError::PresetNotFound {
                name: name.to_string(),
            })
    }

    pub fn len(&self) -> usize {
        self.presets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.presets.is_empty()
    }

    pub fn names(&self) -> BTreeSet<String> {
        self.presets.keys().cloned().collect()
    }

    pub fn filter_by_order(&self, order: FdnOrder) -> Vec<&FdnTailSpec> {
        self.presets
            .values()
            .filter(|spec| spec.order == order)
            .collect()
    }

    pub fn filter_by_kind(&self, kind: RoomTailPresetKind) -> Vec<&FdnTailSpec> {
        self.presets
            .values()
            .filter(|spec| spec.preset_kind == kind)
            .collect()
    }
}

pub fn is_prime(n: usize) -> bool {
    if n < 2 {
        return false;
    }
    if n == 2 || n == 3 {
        return true;
    }
    if n.is_multiple_of(2) || n.is_multiple_of(3) {
        return false;
    }
    let mut i = 5usize;
    while i.saturating_mul(i) <= n {
        if n.is_multiple_of(i) || n.is_multiple_of(i + 2) {
            return false;
        }
        i += 6;
    }
    true
}

pub fn gcd(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        let rem = a % b;
        a = b;
        b = rem;
    }
    a
}

pub fn next_prime_at_least(start: usize) -> usize {
    let mut candidate = start.max(2);
    if candidate > 2 && candidate.is_multiple_of(2) {
        candidate += 1;
    }
    while !is_prime(candidate) {
        candidate += if candidate == 2 { 1 } else { 2 };
    }
    candidate
}

pub fn scale_prime_delays(
    base_delays_48k: &[usize],
    sample_rate_hz: u32,
) -> Result<Vec<usize>, FdnMatrixSpecError> {
    validate_sample_rate(sample_rate_hz)?;
    let scale = f64::from(sample_rate_hz) / 48_000.0;
    let max_delay = max_delay_for_sample_rate(sample_rate_hz);
    let mut used = BTreeSet::new();
    let mut scaled = Vec::with_capacity(base_delays_48k.len());
    for (idx, &base) in base_delays_48k.iter().enumerate() {
        if base == 0 {
            return Err(FdnMatrixSpecError::NonPositiveDelayLength {
                channel: idx,
                samples: 0,
            });
        }
        let target = ((base as f64) * scale)
            .round()
            .max(MIN_DELAY_SAMPLES as f64) as usize;
        let mut p = next_prime_at_least(target);
        while used.contains(&p) {
            p = next_prime_at_least(p + 2);
        }
        if p > max_delay {
            return Err(FdnMatrixSpecError::DelayLengthOutOfRange {
                channel: idx,
                samples: p,
                min: MIN_DELAY_SAMPLES,
                max: max_delay,
            });
        }
        used.insert(p);
        scaled.push(p);
    }
    Ok(scaled)
}

pub fn default_delay_lengths(
    order: FdnOrder,
    kind: RoomTailPresetKind,
    sample_rate_hz: u32,
) -> Result<Vec<usize>, FdnMatrixSpecError> {
    let base: &[usize] = match (order, kind) {
        (FdnOrder::Four, RoomTailPresetKind::Chamber) => &[887, 1_193, 1_559, 1_997],
        (FdnOrder::Four, RoomTailPresetKind::Studio) => &[1_031, 1_361, 1_759, 2_213],
        (FdnOrder::Four, RoomTailPresetKind::Hall) => &[1_601, 2_111, 2_729, 3_343],
        (FdnOrder::Four, RoomTailPresetKind::Cathedral) => &[2_311, 3_019, 3_907, 4_799],
        (FdnOrder::Four, RoomTailPresetKind::Plate) => &[673, 941, 1_237, 1_607],
        (FdnOrder::Eight, RoomTailPresetKind::Chamber) => {
            &[887, 1_031, 1_193, 1_361, 1_559, 1_759, 1_997, 2_213]
        }
        (FdnOrder::Eight, RoomTailPresetKind::Studio) => {
            &[941, 1_117, 1_301, 1_489, 1_709, 1_933, 2_179, 2_447]
        }
        (FdnOrder::Eight, RoomTailPresetKind::Hall) => {
            &[1_489, 1_789, 2_111, 2_447, 2_803, 3_187, 3_571, 3_989]
        }
        (FdnOrder::Eight, RoomTailPresetKind::Cathedral) => {
            &[2_029, 2_447, 2_903, 3_391, 3_911, 4_457, 5_009, 5_623]
        }
        (FdnOrder::Eight, RoomTailPresetKind::Plate) => {
            &[673, 811, 953, 1_109, 1_283, 1_459, 1_663, 1_871]
        }
        (FdnOrder::Sixteen, RoomTailPresetKind::Chamber) => &[
            701, 809, 919, 1_031, 1_151, 1_277, 1_409, 1_543, 1_693, 1_847, 2_003, 2_179, 2_357,
            2_543, 2_729, 2_927,
        ],
        (FdnOrder::Sixteen, RoomTailPresetKind::Studio) => &[
            823, 941, 1_069, 1_201, 1_361, 1_511, 1_667, 1_831, 2_011, 2_179, 2_371, 2_557, 2_767,
            2_969, 3_191, 3_407,
        ],
        (FdnOrder::Sixteen, RoomTailPresetKind::Hall) => &[
            1_301, 1_489, 1_693, 1_907, 2_111, 2_339, 2_579, 2_819, 3_079, 3_343, 3_607, 3_889,
            4_177, 4_463, 4_759, 5_077,
        ],
        (FdnOrder::Sixteen, RoomTailPresetKind::Cathedral) => &[
            1_867, 2_111, 2_371, 2_633, 2_903, 3_187, 3_469, 3_769, 4_079, 4_391, 4_721, 5_059,
            5_407, 5_749, 6_113, 6_491,
        ],
        (FdnOrder::Sixteen, RoomTailPresetKind::Plate) => &[
            593, 673, 761, 853, 953, 1_061, 1_171, 1_283, 1_409, 1_531, 1_663, 1_789, 1_931, 2_081,
            2_221, 2_377,
        ],
    };
    scale_prime_delays(base, sample_rate_hz)
}

pub fn energy_norm_sq(vector: &[f64]) -> f64 {
    vector.iter().map(|&v| v * v).sum()
}

pub fn spectral_radius_upper_bound(
    matrix: &HouseholderMatrix,
    dc_gains: &[f64],
) -> Result<f64, FdnMatrixSpecError> {
    let n = matrix.order().as_usize();
    if dc_gains.len() != n {
        return Err(FdnMatrixSpecError::DelayCountMismatch {
            expected: n,
            actual: dc_gains.len(),
        });
    }
    matrix.verify_orthogonality(DEFAULT_ORTHOGONALITY_TOL)?;
    let mut max_gain = 0.0_f64;
    for (idx, &g) in dc_gains.iter().enumerate() {
        if !g.is_finite() || g <= 0.0 || g >= 1.0 {
            return Err(FdnMatrixSpecError::InvalidFeedbackGain {
                channel: idx,
                gain: format!("{g:.6}"),
            });
        }
        if g > max_gain {
            max_gain = g;
        }
    }
    Ok(max_gain)
}

fn validate_sample_rate(rate_hz: u32) -> Result<(), FdnMatrixSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&rate_hz) {
        return Err(FdnMatrixSpecError::InvalidSampleRate { rate_hz });
    }
    Ok(())
}

fn max_delay_for_sample_rate(sample_rate_hz: u32) -> usize {
    ((MAX_DELAY_SAMPLES_48K as f64) * (f64::from(sample_rate_hz) / 48_000.0)).ceil() as usize
}

#[cfg(test)]
mod tests;
