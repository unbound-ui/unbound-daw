use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PhaseAuditError {
    EmptyChannelId,
    DuplicateChannelId(String),
    ChannelNotFound(String),
    InvalidSampleRate(String),
    InvalidCrossover(String),
    InvalidMatrixGain(String),
    InvalidThreshold(String),
    InvalidDuration(String),
    InvalidSampleValue(String),
    InvalidLagBound(usize),
    EmptyAudioBlock,
    MismatchedBlockLength { left_len: usize, right_len: usize },
    EmptyMicGroup,
    DuplicateMicId(String),
    InvalidGroupId,
    InvalidHistoryLimit,
    MissingReferenceMic(String),
    TooManyChannels(usize),
}

impl PhaseAuditError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::EmptyChannelId => "通道编号不能为空",
            Self::DuplicateChannelId(_) => "通道编号重复",
            Self::ChannelNotFound(_) => "未找到指定通道",
            Self::InvalidSampleRate(_) => "采样率参数无效",
            Self::InvalidCrossover(_) => "分频点参数无效",
            Self::InvalidMatrixGain(_) => "立体声矩阵增益参数无效",
            Self::InvalidThreshold(_) => "相位告警阈值参数无效",
            Self::InvalidDuration(_) => "持续时间参数无效",
            Self::InvalidSampleValue(_) => "音频采样包含非有限数值",
            Self::InvalidLagBound(_) => "最大延迟搜索样本数超出允许范围",
            Self::EmptyAudioBlock => "音频采样块不能为空",
            Self::MismatchedBlockLength { .. } => "左右声道采样块长度不一致",
            Self::EmptyMicGroup => "多话筒拾音组不能为空",
            Self::DuplicateMicId(_) => "话筒编号重复",
            Self::InvalidGroupId => "拾音组编号不能为空",
            Self::InvalidHistoryLimit => "审计日志容量上限必须大于零",
            Self::MissingReferenceMic(_) => "未找到指定参考话筒",
            Self::TooManyChannels(_) => "通道数量超出允许上限",
        }
    }
}

impl fmt::Display for PhaseAuditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChannelId => write!(f, "通道编号不能为空"),
            Self::DuplicateChannelId(id) => write!(f, "通道编号重复: {id}"),
            Self::ChannelNotFound(id) => write!(f, "未找到指定通道: {id}"),
            Self::InvalidSampleRate(msg) => write!(f, "采样率参数无效: {msg}"),
            Self::InvalidCrossover(msg) => write!(f, "分频点参数无效: {msg}"),
            Self::InvalidMatrixGain(msg) => write!(f, "立体声矩阵增益参数无效: {msg}"),
            Self::InvalidThreshold(msg) => write!(f, "相位告警阈值参数无效: {msg}"),
            Self::InvalidDuration(msg) => write!(f, "持续时间参数无效: {msg}"),
            Self::InvalidSampleValue(msg) => write!(f, "音频采样包含非有限数值: {msg}"),
            Self::InvalidLagBound(val) => write!(f, "最大延迟搜索样本数超出允许范围: {val}"),
            Self::EmptyAudioBlock => write!(f, "音频采样块不能为空"),
            Self::MismatchedBlockLength {
                left_len,
                right_len,
            } => {
                write!(f, "左右声道采样块长度不一致: 左={left_len}, 右={right_len}")
            }
            Self::EmptyMicGroup => write!(f, "多话筒拾音组不能为空"),
            Self::DuplicateMicId(id) => write!(f, "话筒编号重复: {id}"),
            Self::InvalidGroupId => write!(f, "拾音组编号不能为空"),
            Self::InvalidHistoryLimit => write!(f, "审计日志容量上限必须大于零"),
            Self::MissingReferenceMic(id) => write!(f, "未找到指定参考话筒: {id}"),
            Self::TooManyChannels(count) => write!(f, "通道数量超出允许上限: {count}"),
        }
    }
}

impl std::error::Error for PhaseAuditError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoFrame {
    pub left: f64,
    pub right: f64,
}

impl StereoFrame {
    pub fn new(left: f64, right: f64) -> Result<Self, PhaseAuditError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(PhaseAuditError::InvalidSampleValue(format!(
                "左={left}, 右={right}"
            )));
        }
        Ok(Self { left, right })
    }

    pub fn energy(&self) -> f64 {
        self.left * self.left + self.right * self.right
    }

    pub fn mono_sum_equal_gain(&self) -> f64 {
        0.5 * (self.left + self.right)
    }

    pub fn mono_sum_power_ref(&self) -> f64 {
        (self.left + self.right) * std::f64::consts::FRAC_1_SQRT_2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PolarityMode {
    Normal,
    InvertLeft,
    InvertRight,
    InvertBoth,
}

impl PolarityMode {
    pub fn from_flags(invert_left: bool, invert_right: bool) -> Self {
        match (invert_left, invert_right) {
            (false, false) => Self::Normal,
            (true, false) => Self::InvertLeft,
            (false, true) => Self::InvertRight,
            (true, true) => Self::InvertBoth,
        }
    }

    pub fn left_sign(&self) -> f64 {
        match self {
            Self::Normal | Self::InvertRight => 1.0,
            Self::InvertLeft | Self::InvertBoth => -1.0,
        }
    }

    pub fn right_sign(&self) -> f64 {
        match self {
            Self::Normal | Self::InvertLeft => 1.0,
            Self::InvertRight | Self::InvertBoth => -1.0,
        }
    }

    pub fn is_left_inverted(&self) -> bool {
        matches!(self, Self::InvertLeft | Self::InvertBoth)
    }

    pub fn is_right_inverted(&self) -> bool {
        matches!(self, Self::InvertRight | Self::InvertBoth)
    }

    pub fn toggle_left(&self) -> Self {
        Self::from_flags(!self.is_left_inverted(), self.is_right_inverted())
    }

    pub fn toggle_right(&self) -> Self {
        Self::from_flags(self.is_left_inverted(), !self.is_right_inverted())
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Normal => "正相",
            Self::InvertLeft => "左声道反相",
            Self::InvertRight => "右声道反相",
            Self::InvertBoth => "双声道反相",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CustomStereoMatrix {
    pub m_ll: f64,
    pub m_lr: f64,
    pub m_rl: f64,
    pub m_rr: f64,
}

impl CustomStereoMatrix {
    pub fn validate(&self) -> Result<(), PhaseAuditError> {
        let entries = [self.m_ll, self.m_lr, self.m_rl, self.m_rr];
        for v in entries {
            if !v.is_finite() || v.abs() > 4.0 {
                return Err(PhaseAuditError::InvalidMatrixGain(format!(
                    "矩阵系数须为有限值且绝对值不超过 4.0，当前值={v}"
                )));
            }
        }
        Ok(())
    }

    pub fn identity() -> Self {
        Self {
            m_ll: 1.0,
            m_lr: 0.0,
            m_rl: 0.0,
            m_rr: 1.0,
        }
    }

    pub fn swap() -> Self {
        Self {
            m_ll: 0.0,
            m_lr: 1.0,
            m_rl: 1.0,
            m_rr: 0.0,
        }
    }

    pub fn determinant(&self) -> f64 {
        self.m_ll * self.m_rr - self.m_lr * self.m_rl
    }

    pub fn preserves_polarity_handedness(&self) -> bool {
        self.determinant() >= 0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StereoMatrixMode {
    Normal,
    SwapLr,
    MonoLeft,
    MonoRight,
    MonoSum,
    MonoDiff,
    MidSideEncode,
    MidSideDecode,
    Custom(CustomStereoMatrix),
}

impl StereoMatrixMode {
    pub fn to_matrix(&self) -> CustomStereoMatrix {
        let inv_sqrt2 = std::f64::consts::FRAC_1_SQRT_2;
        match self {
            Self::Normal => CustomStereoMatrix::identity(),
            Self::SwapLr => CustomStereoMatrix::swap(),
            Self::MonoLeft => CustomStereoMatrix {
                m_ll: 1.0,
                m_lr: 0.0,
                m_rl: 1.0,
                m_rr: 0.0,
            },
            Self::MonoRight => CustomStereoMatrix {
                m_ll: 0.0,
                m_lr: 1.0,
                m_rl: 0.0,
                m_rr: 1.0,
            },
            Self::MonoSum => CustomStereoMatrix {
                m_ll: 0.5,
                m_lr: 0.5,
                m_rl: 0.5,
                m_rr: 0.5,
            },
            Self::MonoDiff => CustomStereoMatrix {
                m_ll: 0.5,
                m_lr: -0.5,
                m_rl: -0.5,
                m_rr: 0.5,
            },
            Self::MidSideEncode => CustomStereoMatrix {
                m_ll: inv_sqrt2,
                m_lr: inv_sqrt2,
                m_rl: inv_sqrt2,
                m_rr: -inv_sqrt2,
            },
            Self::MidSideDecode => CustomStereoMatrix {
                m_ll: inv_sqrt2,
                m_lr: inv_sqrt2,
                m_rl: inv_sqrt2,
                m_rr: -inv_sqrt2,
            },
            Self::Custom(m) => *m,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Normal => "直通立体声",
            Self::SwapLr => "左右互换",
            Self::MonoLeft => "单声道取左",
            Self::MonoRight => "单声道取右",
            Self::MonoSum => "单声道求和",
            Self::MonoDiff => "单声道差分",
            Self::MidSideEncode => "中侧编码",
            Self::MidSideDecode => "中侧解码",
            Self::Custom(_) => "自定义矩阵",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelPhaseConfig {
    pub channel_id: String,
    pub display_name: String,
    pub polarity: PolarityMode,
    pub matrix_mode: StereoMatrixMode,
    pub trim_db: f64,
    pub bypassed: bool,
    pub group_id: Option<String>,
}

impl ChannelPhaseConfig {
    pub fn new(channel_id: &str, display_name: &str) -> Result<Self, PhaseAuditError> {
        if channel_id.trim().is_empty() {
            return Err(PhaseAuditError::EmptyChannelId);
        }
        Ok(Self {
            channel_id: channel_id.trim().to_string(),
            display_name: display_name.trim().to_string(),
            polarity: PolarityMode::Normal,
            matrix_mode: StereoMatrixMode::Normal,
            trim_db: 0.0,
            bypassed: false,
            group_id: None,
        })
    }

    pub fn validate(&self) -> Result<(), PhaseAuditError> {
        if self.channel_id.trim().is_empty() {
            return Err(PhaseAuditError::EmptyChannelId);
        }
        if !self.trim_db.is_finite() || self.trim_db < -60.0 || self.trim_db > 24.0 {
            return Err(PhaseAuditError::InvalidMatrixGain(format!(
                "微调增益须位于 [-60.0, 24.0] dB，当前值={}",
                self.trim_db
            )));
        }
        if let StereoMatrixMode::Custom(m) = self.matrix_mode {
            m.validate()?;
        }
        Ok(())
    }

    pub fn effective_matrix(&self) -> CustomStereoMatrix {
        if self.bypassed {
            return CustomStereoMatrix::identity();
        }
        let base = self.matrix_mode.to_matrix();
        let gain = 10.0_f64.powf(self.trim_db / 20.0);
        let ls = self.polarity.left_sign() * gain;
        let rs = self.polarity.right_sign() * gain;
        CustomStereoMatrix {
            m_ll: base.m_ll * ls,
            m_lr: base.m_lr * rs,
            m_rl: base.m_rl * ls,
            m_rr: base.m_rr * rs,
        }
    }
}

pub fn apply_phase_matrix(
    config: &ChannelPhaseConfig,
    frame: StereoFrame,
) -> Result<StereoFrame, PhaseAuditError> {
    config.validate()?;
    if !frame.left.is_finite() || !frame.right.is_finite() {
        return Err(PhaseAuditError::InvalidSampleValue(format!(
            "输入采样非有限值: 左={}, 右={}",
            frame.left, frame.right
        )));
    }
    let m = config.effective_matrix();
    let out_l = m.m_ll * frame.left + m.m_lr * frame.right;
    let out_r = m.m_rl * frame.left + m.m_rr * frame.right;
    StereoFrame::new(out_l, out_r)
}

pub fn apply_phase_matrix_block(
    config: &ChannelPhaseConfig,
    left: &[f64],
    right: &[f64],
) -> Result<(Vec<f64>, Vec<f64>), PhaseAuditError> {
    config.validate()?;
    if left.len() != right.len() {
        return Err(PhaseAuditError::MismatchedBlockLength {
            left_len: left.len(),
            right_len: right.len(),
        });
    }
    if left.is_empty() {
        return Err(PhaseAuditError::EmptyAudioBlock);
    }
    let m = config.effective_matrix();
    let mut out_l = Vec::with_capacity(left.len());
    let mut out_r = Vec::with_capacity(right.len());
    for (idx, (&l, &r)) in left.iter().zip(right.iter()).enumerate() {
        if !l.is_finite() || !r.is_finite() {
            return Err(PhaseAuditError::InvalidSampleValue(format!(
                "采样索引 {idx} 包含非有限值: 左={l}, 右={r}"
            )));
        }
        let nl = m.m_ll * l + m.m_lr * r;
        let nr = m.m_rl * l + m.m_rr * r;
        if !nl.is_finite() || !nr.is_finite() {
            return Err(PhaseAuditError::InvalidSampleValue(format!(
                "采样索引 {idx} 输出溢出"
            )));
        }
        out_l.push(nl);
        out_r.push(nr);
    }
    Ok((out_l, out_r))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FrequencyBand {
    Low,
    Mid,
    High,
    FullBand,
}

impl FrequencyBand {
    pub fn all_split() -> [Self; 3] {
        [Self::Low, Self::Mid, Self::High]
    }

    pub fn all() -> [Self; 4] {
        [Self::Low, Self::Mid, Self::High, Self::FullBand]
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Low => "低频段",
            Self::Mid => "中频段",
            Self::High => "高频段",
            Self::FullBand => "全频段",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossoverSpec {
    pub sample_rate_hz: f64,
    pub low_mid_hz: f64,
    pub mid_high_hz: f64,
}

impl CrossoverSpec {
    pub fn default_for_rate(sample_rate_hz: f64) -> Result<Self, PhaseAuditError> {
        let spec = Self {
            sample_rate_hz,
            low_mid_hz: 200.0,
            mid_high_hz: 2500.0,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), PhaseAuditError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < 8000.0
            || self.sample_rate_hz > 384000.0
        {
            return Err(PhaseAuditError::InvalidSampleRate(format!(
                "采样率须位于 [8000.0, 384000.0] Hz，当前值={}",
                self.sample_rate_hz
            )));
        }
        let nyquist = self.sample_rate_hz * 0.5;
        if !self.low_mid_hz.is_finite()
            || !self.mid_high_hz.is_finite()
            || self.low_mid_hz < 20.0
            || self.mid_high_hz >= nyquist * 0.95
            || self.low_mid_hz >= self.mid_high_hz
        {
            return Err(PhaseAuditError::InvalidCrossover(format!(
                "分频点须满足 20 <= low_mid({}) < mid_high({}) < Nyquist*0.95({:.1})",
                self.low_mid_hz,
                self.mid_high_hz,
                nyquist * 0.95
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn lowpass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let omega = 2.0 * std::f64::consts::PI * freq_hz / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 - cos_w) * 0.5) / a0,
            b1: (1.0 - cos_w) / a0,
            b2: ((1.0 - cos_w) * 0.5) / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha) / a0,
        }
    }

    fn highpass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let omega = 2.0 * std::f64::consts::PI * freq_hz / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 + cos_w) * 0.5) / a0,
            b1: (-(1.0 + cos_w)) / a0,
            b2: ((1.0 + cos_w) * 0.5) / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha) / a0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn process(&mut self, c: BiquadCoeffs, x: f64) -> f64 {
        let y = c.b0 * x + self.z1;
        let nz1 = c.b1 * x - c.a1 * y + self.z2;
        let nz2 = c.b2 * x - c.a2 * y;
        self.z1 = if nz1.is_finite() { nz1 } else { 0.0 };
        self.z2 = if nz2.is_finite() { nz2 } else { 0.0 };
        if y.is_finite() { y } else { 0.0 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BandSplitBuffers {
    pub low_l: Vec<f64>,
    pub low_r: Vec<f64>,
    pub mid_l: Vec<f64>,
    pub mid_r: Vec<f64>,
    pub high_l: Vec<f64>,
    pub high_r: Vec<f64>,
}

pub fn split_stereo_three_bands(
    crossover: CrossoverSpec,
    left: &[f64],
    right: &[f64],
) -> Result<BandSplitBuffers, PhaseAuditError> {
    crossover.validate()?;
    validate_stereo_block(left, right)?;
    let q = std::f64::consts::FRAC_1_SQRT_2;
    let lp1_c = BiquadCoeffs::lowpass(crossover.sample_rate_hz, crossover.low_mid_hz, q);
    let hp1_c = BiquadCoeffs::highpass(crossover.sample_rate_hz, crossover.low_mid_hz, q);
    let lp2_c = BiquadCoeffs::lowpass(crossover.sample_rate_hz, crossover.mid_high_hz, q);
    let hp2_c = BiquadCoeffs::highpass(crossover.sample_rate_hz, crossover.mid_high_hz, q);

    let mut lp1_l = BiquadState::default();
    let mut lp1_r = BiquadState::default();
    let mut hp1_l = BiquadState::default();
    let mut hp1_r = BiquadState::default();
    let mut lp2_l = BiquadState::default();
    let mut lp2_r = BiquadState::default();
    let mut hp2_l = BiquadState::default();
    let mut hp2_r = BiquadState::default();

    let n = left.len();
    let mut out = BandSplitBuffers {
        low_l: Vec::with_capacity(n),
        low_r: Vec::with_capacity(n),
        mid_l: Vec::with_capacity(n),
        mid_r: Vec::with_capacity(n),
        high_l: Vec::with_capacity(n),
        high_r: Vec::with_capacity(n),
    };

    for (&l, &r) in left.iter().zip(right.iter()) {
        let ll = lp1_l.process(lp1_c, l);
        let lr = lp1_r.process(lp1_c, r);
        let hi_tmp_l = hp1_l.process(hp1_c, l);
        let hi_tmp_r = hp1_r.process(hp1_c, r);
        let ml = lp2_l.process(lp2_c, hi_tmp_l);
        let mr = lp2_r.process(lp2_c, hi_tmp_r);
        let hl = hp2_l.process(hp2_c, hi_tmp_l);
        let hr = hp2_r.process(hp2_c, hi_tmp_r);
        out.low_l.push(ll);
        out.low_r.push(lr);
        out.mid_l.push(ml);
        out.mid_r.push(mr);
        out.high_l.push(hl);
        out.high_r.push(hr);
    }

    Ok(out)
}

fn validate_stereo_block(left: &[f64], right: &[f64]) -> Result<(), PhaseAuditError> {
    if left.len() != right.len() {
        return Err(PhaseAuditError::MismatchedBlockLength {
            left_len: left.len(),
            right_len: right.len(),
        });
    }
    if left.is_empty() {
        return Err(PhaseAuditError::EmptyAudioBlock);
    }
    for (idx, (&l, &r)) in left.iter().zip(right.iter()).enumerate() {
        if !l.is_finite() || !r.is_finite() {
            return Err(PhaseAuditError::InvalidSampleValue(format!(
                "采样索引 {idx} 包含非有限值: 左={l}, 右={r}"
            )));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandCorrelationReading {
    pub band: FrequencyBand,
    pub correlation: f64,
    pub rms_left: f64,
    pub rms_right: f64,
    pub balance_db: f64,
    pub sample_count: usize,
    pub active: bool,
}

pub fn compute_band_correlation(
    band: FrequencyBand,
    left: &[f64],
    right: &[f64],
    noise_floor_rms: f64,
) -> Result<BandCorrelationReading, PhaseAuditError> {
    validate_stereo_block(left, right)?;
    if !noise_floor_rms.is_finite() || noise_floor_rms < 0.0 {
        return Err(PhaseAuditError::InvalidThreshold(format!(
            "底噪门限须为非负有限值，当前值={noise_floor_rms}"
        )));
    }
    let mut sum_lr = 0.0_f64;
    let mut sum_ll = 0.0_f64;
    let mut sum_rr = 0.0_f64;
    for (&l, &r) in left.iter().zip(right.iter()) {
        sum_lr += l * r;
        sum_ll += l * l;
        sum_rr += r * r;
    }
    let n = left.len() as f64;
    let rms_left = (sum_ll / n).sqrt();
    let rms_right = (sum_rr / n).sqrt();
    let denom = (sum_ll * sum_rr).sqrt();
    let active = rms_left.max(rms_right) > noise_floor_rms && denom > 1e-18;
    let correlation = if active {
        (sum_lr / denom).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let balance_db = if rms_left <= 1e-12 && rms_right <= 1e-12 {
        0.0
    } else if rms_left <= 1e-12 {
        60.0
    } else if rms_right <= 1e-12 {
        -60.0
    } else {
        (20.0 * (rms_right / rms_left).log10()).clamp(-60.0, 60.0)
    };
    Ok(BandCorrelationReading {
        band,
        correlation,
        rms_left,
        rms_right,
        balance_db,
        sample_count: left.len(),
        active,
    })
}

pub fn compute_multiband_correlations(
    crossover: CrossoverSpec,
    left: &[f64],
    right: &[f64],
    noise_floor_rms: f64,
) -> Result<BTreeMap<FrequencyBand, BandCorrelationReading>, PhaseAuditError> {
    let bands = split_stereo_three_bands(crossover, left, right)?;
    let mut map = BTreeMap::new();
    map.insert(
        FrequencyBand::Low,
        compute_band_correlation(
            FrequencyBand::Low,
            &bands.low_l,
            &bands.low_r,
            noise_floor_rms,
        )?,
    );
    map.insert(
        FrequencyBand::Mid,
        compute_band_correlation(
            FrequencyBand::Mid,
            &bands.mid_l,
            &bands.mid_r,
            noise_floor_rms,
        )?,
    );
    map.insert(
        FrequencyBand::High,
        compute_band_correlation(
            FrequencyBand::High,
            &bands.high_l,
            &bands.high_r,
            noise_floor_rms,
        )?,
    );
    map.insert(
        FrequencyBand::FullBand,
        compute_band_correlation(FrequencyBand::FullBand, left, right, noise_floor_rms)?,
    );
    Ok(map)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhaseAlarmLevel {
    Normal,
    Warning,
    Critical,
    LatchedCritical,
}

impl PhaseAlarmLevel {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Normal => "正常",
            Self::Warning => "相位警告",
            Self::Critical => "严重反相告警",
            Self::LatchedCritical => "锁存严重反相告警",
        }
    }

    pub fn is_alarming(&self) -> bool {
        !matches!(self, Self::Normal)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseAlarmPolicy {
    pub warn_threshold: f64,
    pub critical_threshold: f64,
    pub recovery_threshold: f64,
    pub warn_hold_ms: f64,
    pub critical_hold_ms: f64,
    pub recovery_hold_ms: f64,
    pub latch_critical: bool,
    pub noise_floor_rms: f64,
}

impl PhaseAlarmPolicy {
    pub fn default_policy() -> Self {
        Self {
            warn_threshold: -0.2,
            critical_threshold: -0.6,
            recovery_threshold: 0.0,
            warn_hold_ms: 100.0,
            critical_hold_ms: 250.0,
            recovery_hold_ms: 200.0,
            latch_critical: false,
            noise_floor_rms: 1e-4,
        }
    }

    pub fn validate(&self) -> Result<(), PhaseAuditError> {
        let vals = [
            self.warn_threshold,
            self.critical_threshold,
            self.recovery_threshold,
            self.noise_floor_rms,
        ];
        for v in vals {
            if !v.is_finite() {
                return Err(PhaseAuditError::InvalidThreshold(
                    "阈值包含非有限数值".to_string(),
                ));
            }
        }
        if self.critical_threshold < -1.0 || self.critical_threshold > self.warn_threshold {
            return Err(PhaseAuditError::InvalidThreshold(format!(
                "严重阈值({})须位于 [-1.0, 警告阈值({})]",
                self.critical_threshold, self.warn_threshold
            )));
        }
        if self.warn_threshold > self.recovery_threshold || self.recovery_threshold > 1.0 {
            return Err(PhaseAuditError::InvalidThreshold(format!(
                "恢复阈值({})须位于 [警告阈值({}), 1.0]",
                self.recovery_threshold, self.warn_threshold
            )));
        }
        if self.noise_floor_rms < 0.0 {
            return Err(PhaseAuditError::InvalidThreshold(
                "底噪门限不能为负数".to_string(),
            ));
        }
        let durs = [
            self.warn_hold_ms,
            self.critical_hold_ms,
            self.recovery_hold_ms,
        ];
        for d in durs {
            if !d.is_finite() || d < 0.0 {
                return Err(PhaseAuditError::InvalidDuration(format!(
                    "保持时间须为非负有限值，当前值={d}"
                )));
            }
        }
        if self.critical_hold_ms < self.warn_hold_ms {
            return Err(PhaseAuditError::InvalidDuration(format!(
                "严重告警保持时间({})不能小于警告保持时间({})",
                self.critical_hold_ms, self.warn_hold_ms
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseAlarmEvent {
    pub sequence: u64,
    pub channel_id: String,
    pub band: FrequencyBand,
    pub from_level: PhaseAlarmLevel,
    pub to_level: PhaseAlarmLevel,
    pub correlation: f64,
    pub duration_ms: f64,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BandAlarmState {
    pub level: PhaseAlarmLevel,
    pub negative_duration_ms: f64,
    pub critical_duration_ms: f64,
    pub recovery_duration_ms: f64,
    pub last_correlation: f64,
    pub min_correlation_seen: f64,
    pub transition_count: u64,
}

impl Default for BandAlarmState {
    fn default() -> Self {
        Self {
            level: PhaseAlarmLevel::Normal,
            negative_duration_ms: 0.0,
            critical_duration_ms: 0.0,
            recovery_duration_ms: 0.0,
            last_correlation: 0.0,
            min_correlation_seen: 1.0,
            transition_count: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseAlarmMonitor {
    pub policy: PhaseAlarmPolicy,
    pub states: BTreeMap<(String, FrequencyBand), BandAlarmState>,
    pub events: Vec<PhaseAlarmEvent>,
    pub max_events: usize,
    next_sequence: u64,
}

impl PhaseAlarmMonitor {
    pub fn new(policy: PhaseAlarmPolicy, max_events: usize) -> Result<Self, PhaseAuditError> {
        policy.validate()?;
        if max_events == 0 {
            return Err(PhaseAuditError::InvalidHistoryLimit);
        }
        Ok(Self {
            policy,
            states: BTreeMap::new(),
            events: Vec::new(),
            max_events,
            next_sequence: 1,
        })
    }

    pub fn update_reading(
        &mut self,
        channel_id: &str,
        reading: BandCorrelationReading,
        elapsed_ms: f64,
    ) -> Result<Option<PhaseAlarmEvent>, PhaseAuditError> {
        if channel_id.trim().is_empty() {
            return Err(PhaseAuditError::EmptyChannelId);
        }
        if !elapsed_ms.is_finite() || elapsed_ms < 0.0 {
            return Err(PhaseAuditError::InvalidDuration(format!(
                "时间步长须为非负有限值，当前值={elapsed_ms}"
            )));
        }
        if !reading.correlation.is_finite()
            || reading.correlation < -1.0
            || reading.correlation > 1.0
        {
            return Err(PhaseAuditError::InvalidThreshold(format!(
                "相关系数须位于 [-1.0, 1.0]，当前值={}",
                reading.correlation
            )));
        }

        let key = (channel_id.trim().to_string(), reading.band);
        let state = self.states.entry(key.clone()).or_default();
        let prev = state.level;

        if !reading.active {
            state.negative_duration_ms = 0.0;
            state.critical_duration_ms = 0.0;
            return Ok(None);
        }

        state.last_correlation = reading.correlation;
        if reading.correlation < state.min_correlation_seen {
            state.min_correlation_seen = reading.correlation;
        }

        if reading.correlation <= self.policy.critical_threshold {
            state.negative_duration_ms += elapsed_ms;
            state.critical_duration_ms += elapsed_ms;
            state.recovery_duration_ms = 0.0;
        } else if reading.correlation <= self.policy.warn_threshold {
            state.negative_duration_ms += elapsed_ms;
            state.critical_duration_ms = 0.0;
            state.recovery_duration_ms = 0.0;
        } else if reading.correlation >= self.policy.recovery_threshold {
            state.recovery_duration_ms += elapsed_ms;
            state.negative_duration_ms = 0.0;
            state.critical_duration_ms = 0.0;
        } else {
            state.recovery_duration_ms = 0.0;
            state.critical_duration_ms = 0.0;
        }

        let next = match prev {
            PhaseAlarmLevel::Normal => {
                if state.critical_duration_ms >= self.policy.critical_hold_ms {
                    if self.policy.latch_critical {
                        PhaseAlarmLevel::LatchedCritical
                    } else {
                        PhaseAlarmLevel::Critical
                    }
                } else if state.negative_duration_ms >= self.policy.warn_hold_ms {
                    PhaseAlarmLevel::Warning
                } else {
                    PhaseAlarmLevel::Normal
                }
            }
            PhaseAlarmLevel::Warning => {
                if state.critical_duration_ms >= self.policy.critical_hold_ms {
                    if self.policy.latch_critical {
                        PhaseAlarmLevel::LatchedCritical
                    } else {
                        PhaseAlarmLevel::Critical
                    }
                } else if state.recovery_duration_ms >= self.policy.recovery_hold_ms {
                    PhaseAlarmLevel::Normal
                } else {
                    PhaseAlarmLevel::Warning
                }
            }
            PhaseAlarmLevel::Critical => {
                if state.recovery_duration_ms >= self.policy.recovery_hold_ms {
                    PhaseAlarmLevel::Normal
                } else if self.policy.latch_critical {
                    PhaseAlarmLevel::LatchedCritical
                } else {
                    PhaseAlarmLevel::Critical
                }
            }
            PhaseAlarmLevel::LatchedCritical => PhaseAlarmLevel::LatchedCritical,
        };

        if next != prev {
            state.level = next;
            state.transition_count += 1;
            let duration_ms = match next {
                PhaseAlarmLevel::Normal => state.recovery_duration_ms,
                PhaseAlarmLevel::Warning => state.negative_duration_ms,
                PhaseAlarmLevel::Critical | PhaseAlarmLevel::LatchedCritical => {
                    state.critical_duration_ms
                }
            };
            let message_zh = format!(
                "通道 {} {} 状态从「{}」切换为「{}」，相关系数={:.3}，持续={:.1}ms",
                key.0,
                reading.band.label_zh(),
                prev.label_zh(),
                next.label_zh(),
                reading.correlation,
                duration_ms
            );
            let event = PhaseAlarmEvent {
                sequence: self.next_sequence,
                channel_id: key.0,
                band: reading.band,
                from_level: prev,
                to_level: next,
                correlation: reading.correlation,
                duration_ms,
                message_zh,
            };
            self.next_sequence += 1;
            if self.events.len() >= self.max_events {
                self.events.remove(0);
            }
            self.events.push(event.clone());
            return Ok(Some(event));
        }

        Ok(None)
    }

    pub fn reset_channel(&mut self, channel_id: &str) -> usize {
        let target = channel_id.trim();
        let mut reset_count = 0_usize;
        for ((cid, _), st) in &mut self.states {
            if cid == target {
                *st = BandAlarmState::default();
                reset_count += 1;
            }
        }
        reset_count
    }

    pub fn alarming_channels(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for ((cid, _), st) in &self.states {
            if st.level.is_alarming() {
                out.insert(cid.clone());
            }
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonoFoldSeverity {
    Compatible,
    MildLoss,
    ModerateLoss,
    SevereCancellation,
}

impl MonoFoldSeverity {
    pub fn classify(loss_db: f64) -> Self {
        if loss_db >= -1.5 {
            Self::Compatible
        } else if loss_db >= -3.5 {
            Self::MildLoss
        } else if loss_db >= -8.0 {
            Self::ModerateLoss
        } else {
            Self::SevereCancellation
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Compatible => "单声道兼容良好",
            Self::MildLoss => "轻度能量损失",
            Self::ModerateLoss => "中度相位抵消",
            Self::SevereCancellation => "严重单声道抵消",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BandMonoFoldMetrics {
    pub band: FrequencyBand,
    pub stereo_rms_db: f64,
    pub mono_rms_db: f64,
    pub energy_loss_db: f64,
    pub cancellation_percent: f64,
    pub mid_rms_db: f64,
    pub side_rms_db: f64,
    pub side_to_mid_db: f64,
    pub severity: MonoFoldSeverity,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonoFoldAuditReport {
    pub full_band: BandMonoFoldMetrics,
    pub band_metrics: BTreeMap<FrequencyBand, BandMonoFoldMetrics>,
    pub worst_band: FrequencyBand,
    pub worst_severity: MonoFoldSeverity,
    pub summary_zh: String,
}

fn power_to_db(power: f64) -> f64 {
    if !power.is_finite() || power <= 1e-12 {
        -120.0
    } else {
        (10.0 * power.log10()).clamp(-120.0, 24.0)
    }
}

pub fn evaluate_band_mono_fold(
    band: FrequencyBand,
    left: &[f64],
    right: &[f64],
) -> Result<BandMonoFoldMetrics, PhaseAuditError> {
    validate_stereo_block(left, right)?;
    let n = left.len() as f64;
    let mut sum_stereo = 0.0_f64;
    let mut sum_mid = 0.0_f64;
    let mut sum_side = 0.0_f64;
    let inv_sqrt2 = std::f64::consts::FRAC_1_SQRT_2;

    for (&l, &r) in left.iter().zip(right.iter()) {
        sum_stereo += l * l + r * r;
        let mid = (l + r) * inv_sqrt2;
        let side = (l - r) * inv_sqrt2;
        sum_mid += mid * mid;
        sum_side += side * side;
    }

    let stereo_power = sum_stereo / n;
    let mono_power = sum_mid / n;
    let side_power = sum_side / n;

    let energy_loss_db = if stereo_power <= 1e-12 {
        0.0
    } else {
        (power_to_db(mono_power / stereo_power)).clamp(-120.0, 0.0)
    };
    let cancellation_percent = if stereo_power <= 1e-12 {
        0.0
    } else {
        ((1.0 - (mono_power / stereo_power)).clamp(0.0, 1.0)) * 100.0
    };
    let mid_rms_db = power_to_db(mono_power);
    let side_rms_db = power_to_db(side_power);
    let side_to_mid_db = (side_rms_db - mid_rms_db).clamp(-120.0, 120.0);
    let severity = MonoFoldSeverity::classify(energy_loss_db);

    Ok(BandMonoFoldMetrics {
        band,
        stereo_rms_db: power_to_db(stereo_power),
        mono_rms_db: mid_rms_db,
        energy_loss_db,
        cancellation_percent,
        mid_rms_db,
        side_rms_db,
        side_to_mid_db,
        severity,
    })
}

pub fn evaluate_mono_fold_audit(
    crossover: CrossoverSpec,
    left: &[f64],
    right: &[f64],
) -> Result<MonoFoldAuditReport, PhaseAuditError> {
    let split = split_stereo_three_bands(crossover, left, right)?;
    let full_band = evaluate_band_mono_fold(FrequencyBand::FullBand, left, right)?;
    let low = evaluate_band_mono_fold(FrequencyBand::Low, &split.low_l, &split.low_r)?;
    let mid = evaluate_band_mono_fold(FrequencyBand::Mid, &split.mid_l, &split.mid_r)?;
    let high = evaluate_band_mono_fold(FrequencyBand::High, &split.high_l, &split.high_r)?;

    let mut band_metrics = BTreeMap::new();
    band_metrics.insert(FrequencyBand::Low, low);
    band_metrics.insert(FrequencyBand::Mid, mid);
    band_metrics.insert(FrequencyBand::High, high);

    let mut worst_band = full_band.band;
    let mut worst_loss = full_band.energy_loss_db;
    let mut worst_severity = full_band.severity;
    for (b, metrics) in &band_metrics {
        if metrics.energy_loss_db < worst_loss {
            worst_loss = metrics.energy_loss_db;
            worst_band = *b;
            worst_severity = metrics.severity;
        }
    }

    let summary_zh = format!(
        "全频单声道折叠损失={:.2}dB（{}），最差频段={}（{:.2}dB，抵消={:.1}%）",
        full_band.energy_loss_db,
        full_band.severity.label_zh(),
        worst_band.label_zh(),
        worst_loss,
        match band_metrics.get(&worst_band) {
            Some(m) => m.cancellation_percent,
            None => full_band.cancellation_percent,
        }
    );

    Ok(MonoFoldAuditReport {
        full_band,
        band_metrics,
        worst_band,
        worst_severity,
        summary_zh,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MicRole {
    Anchor,
    CompanionClose,
    CompanionBottom,
    OverheadLeft,
    OverheadRight,
    Room,
    DirectInject,
    Amplifier,
}

impl MicRole {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Anchor => "基准话筒",
            Self::CompanionClose => "近场副话筒",
            Self::CompanionBottom => "底部反面话筒",
            Self::OverheadLeft => "头顶左话筒",
            Self::OverheadRight => "头顶右话筒",
            Self::Room => "环境房间话筒",
            Self::DirectInject => "直插信号",
            Self::Amplifier => "音箱拾音话筒",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MicCapture {
    pub channel_id: String,
    pub group_id: String,
    pub role: MicRole,
    pub current_polarity: PolarityMode,
    pub samples: Vec<f64>,
}

impl MicCapture {
    pub fn validate(&self) -> Result<(), PhaseAuditError> {
        if self.channel_id.trim().is_empty() {
            return Err(PhaseAuditError::EmptyChannelId);
        }
        if self.group_id.trim().is_empty() {
            return Err(PhaseAuditError::InvalidGroupId);
        }
        if self.samples.is_empty() {
            return Err(PhaseAuditError::EmptyAudioBlock);
        }
        for (idx, &s) in self.samples.iter().enumerate() {
            if !s.is_finite() {
                return Err(PhaseAuditError::InvalidSampleValue(format!(
                    "话筒 {} 索引 {idx} 包含非有限值: {s}",
                    self.channel_id
                )));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PolarityFixAction {
    Keep,
    InvertPolarity,
    DelayAlignSamples(usize),
    InvertAndDelayAlign(usize),
}

impl PolarityFixAction {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Keep => "保持现状",
            Self::InvertPolarity => "反转极性",
            Self::DelayAlignSamples(_) => "延迟对齐",
            Self::InvertAndDelayAlign(_) => "反转极性并延迟对齐",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolarityFixSuggestion {
    pub group_id: String,
    pub reference_channel_id: String,
    pub target_channel_id: String,
    pub target_role: MicRole,
    pub action: PolarityFixAction,
    pub correlation_before: f64,
    pub correlation_after: f64,
    pub estimated_mono_gain_db: f64,
    pub optimal_lag_samples: isize,
    pub confidence: f64,
    pub rationale_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MultiMicAuditReport {
    pub group_id: String,
    pub reference_channel_id: String,
    pub suggestions: BTreeMap<String, PolarityFixSuggestion>,
    pub fingerprint: String,
}

fn correlation_with_lag(ref_sig: &[f64], target_sig: &[f64], lag: isize) -> f64 {
    let len = ref_sig.len().min(target_sig.len());
    if len == 0 {
        return 0.0;
    }
    let mut sum_xy = 0.0_f64;
    let mut sum_xx = 0.0_f64;
    let mut sum_yy = 0.0_f64;
    let len_i = len as isize;
    for i in 0..len_i {
        let j = i + lag;
        if j >= 0 && j < len_i {
            let x = ref_sig[i as usize];
            let y = target_sig[j as usize];
            sum_xy += x * y;
            sum_xx += x * x;
            sum_yy += y * y;
        }
    }
    let denom = (sum_xx * sum_yy).sqrt();
    if denom <= 1e-18 {
        0.0
    } else {
        (sum_xy / denom).clamp(-1.0, 1.0)
    }
}

fn mono_sum_gain_db(corr_before: f64, corr_after: f64) -> f64 {
    let p_before = (1.0 + corr_before).max(1e-6);
    let p_after = (1.0 + corr_after).max(1e-6);
    (10.0 * (p_after / p_before).log10()).clamp(-60.0, 60.0)
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

pub fn audit_multi_mic_phase(
    group_id: &str,
    reference_channel_id: &str,
    mics: &[MicCapture],
    max_lag_samples: usize,
) -> Result<MultiMicAuditReport, PhaseAuditError> {
    if group_id.trim().is_empty() {
        return Err(PhaseAuditError::InvalidGroupId);
    }
    if mics.is_empty() {
        return Err(PhaseAuditError::EmptyMicGroup);
    }
    if max_lag_samples > 4096 {
        return Err(PhaseAuditError::InvalidLagBound(max_lag_samples));
    }

    let mut by_id: BTreeMap<String, &MicCapture> = BTreeMap::new();
    for mic in mics {
        mic.validate()?;
        if by_id.contains_key(&mic.channel_id) {
            return Err(PhaseAuditError::DuplicateMicId(mic.channel_id.clone()));
        }
        by_id.insert(mic.channel_id.clone(), mic);
    }

    let ref_mic = by_id
        .get(reference_channel_id)
        .ok_or_else(|| PhaseAuditError::MissingReferenceMic(reference_channel_id.to_string()))?;

    let ref_sign = ref_mic.current_polarity.left_sign();
    let ref_eff: Vec<f64> = ref_mic.samples.iter().map(|&v| v * ref_sign).collect();

    let mut suggestions = BTreeMap::new();
    let mut fp_buf = String::new();
    fp_buf.push_str(group_id.trim());
    fp_buf.push('|');
    fp_buf.push_str(reference_channel_id.trim());

    for (cid, mic) in &by_id {
        if cid == reference_channel_id {
            continue;
        }
        let target_sign = mic.current_polarity.left_sign();
        let target_eff: Vec<f64> = mic.samples.iter().map(|&v| v * target_sign).collect();

        let corr_before = correlation_with_lag(&ref_eff, &target_eff, 0);
        let max_lag_i = max_lag_samples as isize;
        let mut best_lag = 0_isize;
        let mut best_abs_corr = corr_before.abs();
        let mut best_corr = corr_before;

        for lag in -max_lag_i..=max_lag_i {
            let c = correlation_with_lag(&ref_eff, &target_eff, lag);
            if c.abs() > best_abs_corr + 1e-6 {
                best_abs_corr = c.abs();
                best_corr = c;
                best_lag = lag;
            }
        }

        let invert_only_corr = -corr_before;
        let lag_needed = best_lag.unsigned_abs();
        let (action, corr_after, rationale_zh) = if invert_only_corr > corr_before + 0.25
            && invert_only_corr >= best_abs_corr - 0.08
        {
            (
                PolarityFixAction::InvertPolarity,
                invert_only_corr,
                format!(
                    "与基准话筒 {} 在零延迟处呈明显负相关（{:.3}），反转极性后提升至 {:.3}",
                    reference_channel_id, corr_before, invert_only_corr
                ),
            )
        } else if lag_needed > 0 && best_abs_corr > corr_before.abs() + 0.15 {
            if best_corr < 0.0 {
                (
                    PolarityFixAction::InvertAndDelayAlign(lag_needed),
                    -best_corr,
                    format!(
                        "检测到 {} 采样延迟与极性反转（原始={:.3}），建议对齐并反转极性以提升至 {:.3}",
                        lag_needed, corr_before, -best_corr
                    ),
                )
            } else {
                (
                    PolarityFixAction::DelayAlignSamples(lag_needed),
                    best_corr,
                    format!(
                        "检测到 {} 采样延迟偏移（原始={:.3}），建议延迟对齐以提升至 {:.3}",
                        lag_needed, corr_before, best_corr
                    ),
                )
            }
        } else if best_corr < -0.2 {
            (
                PolarityFixAction::InvertPolarity,
                -best_corr,
                format!(
                    "存在负相位相关（{:.3}），建议反转极性以提升至 {:.3}",
                    best_corr, -best_corr
                ),
            )
        } else {
            (
                PolarityFixAction::Keep,
                corr_before,
                format!(
                    "与基准话筒 {} 相位关系正常（{:.3}），无需调整",
                    reference_channel_id, corr_before
                ),
            )
        };

        let estimated_mono_gain_db = mono_sum_gain_db(corr_before, corr_after);
        let confidence =
            (corr_after - corr_before).max(0.0).min(1.0) * 0.7 + corr_after.abs().min(1.0) * 0.3;

        fp_buf.push('|');
        fp_buf.push_str(cid);
        fp_buf.push(':');
        fp_buf.push_str(action.label_zh());
        fp_buf.push(':');
        fp_buf.push_str(&format!("{:.3}", corr_after));

        suggestions.insert(
            cid.clone(),
            PolarityFixSuggestion {
                group_id: group_id.trim().to_string(),
                reference_channel_id: reference_channel_id.trim().to_string(),
                target_channel_id: cid.clone(),
                target_role: mic.role,
                action,
                correlation_before: corr_before,
                correlation_after: corr_after,
                estimated_mono_gain_db,
                optimal_lag_samples: best_lag,
                confidence: confidence.clamp(0.0, 1.0),
                rationale_zh,
            },
        );
    }

    let fingerprint = format!("mixer-phase-v1:{:016x}", fnv1a_64(fp_buf.as_bytes()));
    Ok(MultiMicAuditReport {
        group_id: group_id.trim().to_string(),
        reference_channel_id: reference_channel_id.trim().to_string(),
        suggestions,
        fingerprint,
    })
}

pub fn apply_polarity_suggestions(
    channels: &mut BTreeMap<String, ChannelPhaseConfig>,
    report: &MultiMicAuditReport,
) -> Result<Vec<String>, PhaseAuditError> {
    let mut applied = Vec::new();
    for (cid, suggestion) in &report.suggestions {
        let should_invert = matches!(
            suggestion.action,
            PolarityFixAction::InvertPolarity | PolarityFixAction::InvertAndDelayAlign(_)
        );
        if !should_invert {
            continue;
        }
        let cfg = channels
            .get_mut(cid)
            .ok_or_else(|| PhaseAuditError::ChannelNotFound(cid.clone()))?;
        cfg.polarity = cfg.polarity.toggle_left().toggle_right();
        applied.push(cid.clone());
    }
    Ok(applied)
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixerPhaseBusRegistry {
    pub channels: BTreeMap<String, ChannelPhaseConfig>,
    pub max_channels: usize,
}

impl MixerPhaseBusRegistry {
    pub fn new(max_channels: usize) -> Result<Self, PhaseAuditError> {
        if max_channels == 0 {
            return Err(PhaseAuditError::TooManyChannels(0));
        }
        Ok(Self {
            channels: BTreeMap::new(),
            max_channels,
        })
    }

    pub fn register_channel(&mut self, config: ChannelPhaseConfig) -> Result<(), PhaseAuditError> {
        config.validate()?;
        if self.channels.contains_key(&config.channel_id) {
            return Err(PhaseAuditError::DuplicateChannelId(config.channel_id));
        }
        if self.channels.len() >= self.max_channels {
            return Err(PhaseAuditError::TooManyChannels(self.channels.len() + 1));
        }
        self.channels.insert(config.channel_id.clone(), config);
        Ok(())
    }

    pub fn get_channel(&self, channel_id: &str) -> Result<&ChannelPhaseConfig, PhaseAuditError> {
        self.channels
            .get(channel_id)
            .ok_or_else(|| PhaseAuditError::ChannelNotFound(channel_id.to_string()))
    }

    pub fn set_polarity(
        &mut self,
        channel_id: &str,
        polarity: PolarityMode,
    ) -> Result<(), PhaseAuditError> {
        let cfg = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| PhaseAuditError::ChannelNotFound(channel_id.to_string()))?;
        cfg.polarity = polarity;
        Ok(())
    }

    pub fn set_matrix_mode(
        &mut self,
        channel_id: &str,
        matrix_mode: StereoMatrixMode,
    ) -> Result<(), PhaseAuditError> {
        if let StereoMatrixMode::Custom(m) = matrix_mode {
            m.validate()?;
        }
        let cfg = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| PhaseAuditError::ChannelNotFound(channel_id.to_string()))?;
        cfg.matrix_mode = matrix_mode;
        Ok(())
    }

    pub fn state_fingerprint(&self) -> String {
        let mut buf = String::new();
        for (id, cfg) in &self.channels {
            buf.push_str(id);
            buf.push(':');
            buf.push_str(cfg.polarity.label_zh());
            buf.push(':');
            buf.push_str(cfg.matrix_mode.label_zh());
            buf.push(':');
            buf.push_str(&format!("{:.2}", cfg.trim_db));
            buf.push(':');
            buf.push(if cfg.bypassed { '1' } else { '0' });
            buf.push(';');
        }
        format!("mixer-phase-bus-v1:{:016x}", fnv1a_64(buf.as_bytes()))
    }
}

#[cfg(test)]
mod tests;
