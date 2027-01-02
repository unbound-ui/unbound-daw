use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 22_050;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_SPEED_OF_SOUND: f64 = 300.0;
const MAX_SPEED_OF_SOUND: f64 = 370.0;
const MAX_CHANNEL_COUNT: usize = 64;
const MAX_SUBWOOFER_COUNT: usize = 16;
const MIN_GAIN_DB: f64 = -96.0;
const MAX_GAIN_DB: f64 = 24.0;
const DEFAULT_MAX_DELAY_MS: f64 = 500.0;
const DEFAULT_PHASE_TOLERANCE_DEG: f64 = 15.0;
const MARGINAL_MULTIPLIER: f64 = 2.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const MIN_LINEAR_LEVEL: f64 = 1.0e-12;
const MAX_ALLPASS_SECTIONS: usize = 4;

#[derive(Debug, Clone, PartialEq)]
pub enum PhaseAlignError {
    InvalidSampleRate { hz: u32 },
    InvalidCrossoverFreq { hz: f64 },
    InvalidAcousticDistance { channel_id: u32, meters: f64 },
    InvalidSpeedOfSound { m_per_s: f64 },
    InvalidTemperatureC { temp_c: f64 },
    InvalidPhaseOffset { degrees: f64 },
    InvalidAllPassQ { q: f64 },
    InvalidAllPassOrder { order: u8 },
    InvalidGainDb { db: f64 },
    InvalidChannelId { channel_id: u32 },
    SpeakerNotFound { channel_id: u32 },
    SubwooferNotFound { sub_id: u32 },
    EmptyArray,
    ExceedsMaxChannels { count: usize, max_allowed: usize },
    ExceedsMaxDelayMs { delay_ms: f64, max_ms: f64 },
    InvalidSlopeDbPerOct { slope: u16 },
    NonFiniteMeasurement { field: &'static str },
    InvalidTolerance { value: f64 },
    CalibrationOutOfTolerance { residual_deg: f64, max_deg: f64 },
}

impl PhaseAlignError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate { .. } => "采样率无效，必须在 22050 Hz 至 384000 Hz 之间",
            Self::InvalidCrossoverFreq { .. } => "分频点频率无效，必须为有限正数且低于奈奎斯特频率",
            Self::InvalidAcousticDistance { .. } => "扬声器声学距离无效，必须为非负有限数值",
            Self::InvalidSpeedOfSound { .. } => "声速参数无效，必须在 300.0 至 370.0 米/秒之间",
            Self::InvalidTemperatureC { .. } => "环境温度参数无效，必须在 -40.0 至 60.0 摄氏度之间",
            Self::InvalidPhaseOffset { .. } => "相位偏移无效，必须为有限数值",
            Self::InvalidAllPassQ { .. } => "全通滤波器品质因数无效，必须为有限正数",
            Self::InvalidAllPassOrder { .. } => "全通滤波器阶数无效，仅支持 1 阶或 2 阶",
            Self::InvalidGainDb { .. } => "增益值无效，必须为有限数值且位于 -96.0 至 +24.0 dB 之间",
            Self::InvalidChannelId { .. } => "通道编号无效或存在重复定义",
            Self::SpeakerNotFound { .. } => "未找到指定的扬声器通道配置",
            Self::SubwooferNotFound { .. } => "未找到指定的低音炮通道配置",
            Self::EmptyArray => "扬声器阵列或低音炮列表不能为空",
            Self::ExceedsMaxChannels { .. } => "通道数量超过系统允许上限",
            Self::ExceedsMaxDelayMs { .. } => "补偿延迟超过最大允许缓冲上限",
            Self::InvalidSlopeDbPerOct { .. } => "分频斜率无效，仅支持 12、24、36 或 48 dB/Oct",
            Self::NonFiniteMeasurement { .. } => "测量数据包含非有限数值（NaN 或无穷大）",
            Self::InvalidTolerance { .. } => "校准容差参数无效，必须为有限正数且不超过 180.0 度",
            Self::CalibrationOutOfTolerance { .. } => "校准残余相位差超出目标容差范围",
        }
    }
}

impl fmt::Display for PhaseAlignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl std::error::Error for PhaseAlignError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerRole {
    MainLeft,
    MainRight,
    Center,
    WideLeft,
    WideRight,
    SurroundLeft,
    SurroundRight,
    RearLeft,
    RearRight,
    TopFrontLeft,
    TopFrontRight,
    TopRearLeft,
    TopRearRight,
}

impl SpeakerRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainLeft => "主左",
            Self::MainRight => "主右",
            Self::Center => "中置",
            Self::WideLeft => "宽左",
            Self::WideRight => "宽右",
            Self::SurroundLeft => "左环绕",
            Self::SurroundRight => "右环绕",
            Self::RearLeft => "左后环绕",
            Self::RearRight => "右后环绕",
            Self::TopFrontLeft => "顶前左",
            Self::TopFrontRight => "顶前右",
            Self::TopRearLeft => "顶后左",
            Self::TopRearRight => "顶后右",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PolarityState {
    Normal,
    Inverted,
}

impl PolarityState {
    pub fn multiplier(self) -> f64 {
        match self {
            Self::Normal => 1.0,
            Self::Inverted => -1.0,
        }
    }

    pub fn flipped(self) -> Self {
        match self {
            Self::Normal => Self::Inverted,
            Self::Inverted => Self::Normal,
        }
    }

    pub fn phase_offset_deg(self) -> f64 {
        match self {
            Self::Normal => 0.0,
            Self::Inverted => 180.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossoverTopology {
    LinkwitzRiley2,
    LinkwitzRiley4,
    LinkwitzRiley6,
    LinkwitzRiley8,
    Butterworth2,
    Butterworth4,
}

impl CrossoverTopology {
    pub fn slope_db_per_oct(self) -> u16 {
        match self {
            Self::LinkwitzRiley2 | Self::Butterworth2 => 12,
            Self::LinkwitzRiley4 | Self::Butterworth4 => 24,
            Self::LinkwitzRiley6 => 36,
            Self::LinkwitzRiley8 => 48,
        }
    }

    pub fn from_lr_slope(slope_db_per_oct: u16) -> Result<Self, PhaseAlignError> {
        match slope_db_per_oct {
            12 => Ok(Self::LinkwitzRiley2),
            24 => Ok(Self::LinkwitzRiley4),
            36 => Ok(Self::LinkwitzRiley6),
            48 => Ok(Self::LinkwitzRiley8),
            other => Err(PhaseAlignError::InvalidSlopeDbPerOct { slope: other }),
        }
    }

    pub fn relative_phase_diff_at_crossover_deg(self) -> f64 {
        match self {
            Self::LinkwitzRiley2 => 180.0,
            Self::LinkwitzRiley4 => 0.0,
            Self::LinkwitzRiley6 => 180.0,
            Self::LinkwitzRiley8 => 0.0,
            Self::Butterworth2 => 180.0,
            Self::Butterworth4 => 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AllPassSectionKind {
    FirstOrder,
    SecondOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlignmentStatus {
    Aligned,
    Marginal,
    Misaligned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CalibrationTargetMode {
    AcousticTimeFirst,
    PhaseCoherentAtCrossover,
    HybridAllPassDelay,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerChannelConfig {
    pub channel_id: u32,
    pub role: SpeakerRole,
    pub distance_meters: f64,
    pub trim_db: f64,
    pub polarity: PolarityState,
    pub extra_group_delay_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubwooferConfig {
    pub sub_id: u32,
    pub distance_meters: f64,
    pub trim_db: f64,
    pub polarity: PolarityState,
    pub lowpass_freq_hz: f64,
    pub topology: CrossoverTopology,
    pub extra_group_delay_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AllPassBiquadCoeffs {
    pub kind: AllPassSectionKind,
    pub center_freq_hz: f64,
    pub q: f64,
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl AllPassBiquadCoeffs {
    pub fn evaluate_complex(&self, freq_hz: f64, sample_rate_hz: f64) -> (f64, f64) {
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let cos_2w = (2.0 * omega).cos();
        let sin_2w = (2.0 * omega).sin();

        let num_re = self.b0 + self.b1 * cos_w + self.b2 * cos_2w;
        let num_im = -(self.b1 * sin_w + self.b2 * sin_2w);

        let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
        let den_im = -(self.a1 * sin_w + self.a2 * sin_2w);

        let den_mag_sq = (den_re * den_re + den_im * den_im).max(MIN_LINEAR_LEVEL);
        let re = (num_re * den_re + num_im * den_im) / den_mag_sq;
        let im = (num_im * den_re - num_re * den_im) / den_mag_sq;
        (sanitize_f64(re), sanitize_f64(im))
    }

    pub fn magnitude_response(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let (re, im) = self.evaluate_complex(freq_hz, sample_rate_hz);
        sanitize_f64((re * re + im * im).sqrt())
    }

    pub fn phase_response_rad(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let (re, im) = self.evaluate_complex(freq_hz, sample_rate_hz);
        sanitize_f64(im.atan2(re))
    }

    pub fn phase_response_deg(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        wrap_phase_deg(
            self.phase_response_rad(freq_hz, sample_rate_hz)
                .to_degrees(),
        )
    }

    pub fn group_delay_samples(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let delta_hz = (freq_hz * 1.0e-4).max(0.05);
        let f_lo = (freq_hz - delta_hz).max(1.0);
        let f_hi = (freq_hz + delta_hz).min(sample_rate_hz * 0.499);
        let df_rad = 2.0 * PI * (f_hi - f_lo) / sample_rate_hz;
        if df_rad <= MIN_LINEAR_LEVEL {
            return 0.0;
        }
        let phi_lo = self.phase_response_rad(f_lo, sample_rate_hz);
        let phi_hi = self.phase_response_rad(f_hi, sample_rate_hz);
        let mut dphi = phi_hi - phi_lo;
        while dphi > PI {
            dphi -= 2.0 * PI;
        }
        while dphi < -PI {
            dphi += 2.0 * PI;
        }
        sanitize_f64(-dphi / df_rad)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolarityCheckResult {
    pub recommended_polarity: PolarityState,
    pub normal_sum_db: f64,
    pub inverted_sum_db: f64,
    pub gain_advantage_db: f64,
    pub phase_diff_normal_deg: f64,
    pub phase_diff_inverted_deg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelAlignmentPlan {
    pub channel_id: u32,
    pub is_subwoofer: bool,
    pub propagation_delay_ms: f64,
    pub compensation_delay_ms: f64,
    pub compensation_samples: f64,
    pub compensation_samples_int: u64,
    pub fractional_sample: f64,
    pub polarity: PolarityState,
    pub allpass_sections: Vec<AllPassBiquadCoeffs>,
    pub residual_phase_deg: f64,
    pub summed_level_at_xo_db: f64,
    pub status: AlignmentStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArrayAlignmentSpec {
    pub sample_rate_hz: u32,
    pub speed_of_sound_m_per_s: f64,
    pub crossover_freq_hz: f64,
    pub crossover_topology: CrossoverTopology,
    pub target_mode: CalibrationTargetMode,
    pub phase_tolerance_deg: f64,
    pub max_delay_ms: f64,
    pub speakers: BTreeMap<u32, SpeakerChannelConfig>,
    pub subwoofers: BTreeMap<u32, SubwooferConfig>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArrayAlignmentReport {
    pub reference_delay_ms: f64,
    pub crossover_freq_hz: f64,
    pub sample_rate_hz: u32,
    pub channel_plans: BTreeMap<u32, ChannelAlignmentPlan>,
    pub subwoofer_plans: BTreeMap<u32, ChannelAlignmentPlan>,
    pub worst_residual_phase_deg: f64,
    pub overall_status: AlignmentStatus,
    pub fingerprint_fnv1a64: u64,
}

pub fn sanitize_f64(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn wrap_phase_deg(deg: f64) -> f64 {
    let mut wrapped = deg % 360.0;
    if wrapped <= -180.0 {
        wrapped += 360.0;
    } else if wrapped > 180.0 {
        wrapped -= 360.0;
    }
    sanitize_f64(wrapped)
}

pub fn phase_distance_deg(a: f64, b: f64) -> f64 {
    sanitize_f64(wrap_phase_deg(a - b).abs())
}

pub fn db_to_linear(db: f64) -> f64 {
    sanitize_f64(10.0_f64.powf(db / 20.0))
}

pub fn linear_to_db(linear: f64) -> f64 {
    let clamped = linear.abs().max(MIN_LINEAR_LEVEL);
    sanitize_f64(20.0 * clamped.log10())
}

pub fn speed_of_sound_for_temp_c(temp_c: f64) -> Result<f64, PhaseAlignError> {
    if !temp_c.is_finite() || !(-40.0..=60.0).contains(&temp_c) {
        return Err(PhaseAlignError::InvalidTemperatureC { temp_c });
    }
    Ok(sanitize_f64(331.3 + 0.606 * temp_c))
}

pub fn acoustic_delay_ms(
    distance_meters: f64,
    speed_of_sound_m_per_s: f64,
) -> Result<f64, PhaseAlignError> {
    if !distance_meters.is_finite() || distance_meters < 0.0 {
        return Err(PhaseAlignError::InvalidAcousticDistance {
            channel_id: 0,
            meters: distance_meters,
        });
    }
    if !speed_of_sound_m_per_s.is_finite()
        || !(MIN_SPEED_OF_SOUND..=MAX_SPEED_OF_SOUND).contains(&speed_of_sound_m_per_s)
    {
        return Err(PhaseAlignError::InvalidSpeedOfSound {
            m_per_s: speed_of_sound_m_per_s,
        });
    }
    Ok(sanitize_f64(
        (distance_meters / speed_of_sound_m_per_s) * 1000.0,
    ))
}

pub fn delay_ms_to_phase_deg(delay_ms: f64, freq_hz: f64) -> f64 {
    wrap_phase_deg(-360.0 * freq_hz * delay_ms / 1000.0)
}

pub fn phase_lag_deg_to_delay_ms(lag_deg: f64, freq_hz: f64) -> f64 {
    let positive_lag = lag_deg.rem_euclid(360.0);
    if freq_hz <= 0.0 {
        return 0.0;
    }
    sanitize_f64((positive_lag / 360.0) * (1000.0 / freq_hz))
}

pub fn crossover_phase_shift_deg(
    topology: CrossoverTopology,
    is_highpass: bool,
    freq_hz: f64,
    xo_hz: f64,
) -> f64 {
    if !freq_hz.is_finite() || freq_hz <= 0.0 || !xo_hz.is_finite() || xo_hz <= 0.0 {
        return 0.0;
    }
    let ratio = freq_hz / xo_hz;
    let first_order_phase = if is_highpass {
        (1.0 / ratio).atan().to_degrees()
    } else {
        -(ratio.atan().to_degrees())
    };
    let butterworth2_phase = if is_highpass {
        let num = (2.0_f64).sqrt() * ratio;
        let den = ratio * ratio - 1.0;
        let angle = num.atan2(den).to_degrees();
        angle
    } else {
        let num = -(2.0_f64).sqrt() * ratio;
        let den = 1.0 - ratio * ratio;
        num.atan2(den).to_degrees()
    };
    let raw = match topology {
        CrossoverTopology::LinkwitzRiley2 => first_order_phase * 2.0,
        CrossoverTopology::LinkwitzRiley4 => butterworth2_phase * 2.0,
        CrossoverTopology::LinkwitzRiley6 => first_order_phase * 6.0,
        CrossoverTopology::LinkwitzRiley8 => butterworth2_phase * 4.0,
        CrossoverTopology::Butterworth2 => butterworth2_phase,
        CrossoverTopology::Butterworth4 => butterworth2_phase * 2.0,
    };
    wrap_phase_deg(raw)
}

pub fn evaluate_polarity_inversion(
    main_phase_deg: f64,
    main_gain_lin: f64,
    sub_phase_deg: f64,
    sub_gain_lin: f64,
) -> Result<PolarityCheckResult, PhaseAlignError> {
    if !main_phase_deg.is_finite() || !sub_phase_deg.is_finite() {
        return Err(PhaseAlignError::InvalidPhaseOffset {
            degrees: if main_phase_deg.is_finite() {
                sub_phase_deg
            } else {
                main_phase_deg
            },
        });
    }
    if !main_gain_lin.is_finite() || !sub_gain_lin.is_finite() {
        return Err(PhaseAlignError::NonFiniteMeasurement {
            field: "linear_gain",
        });
    }
    let m_rad = main_phase_deg.to_radians();
    let s_rad = sub_phase_deg.to_radians();

    let m_re = main_gain_lin * m_rad.cos();
    let m_im = main_gain_lin * m_rad.sin();
    let s_re = sub_gain_lin * s_rad.cos();
    let s_im = sub_gain_lin * s_rad.sin();

    let norm_mag = ((m_re + s_re).powi(2) + (m_im + s_im).powi(2)).sqrt();
    let inv_mag = ((m_re - s_re).powi(2) + (m_im - s_im).powi(2)).sqrt();

    let normal_sum_db = linear_to_db(norm_mag);
    let inverted_sum_db = linear_to_db(inv_mag);

    let phase_diff_normal_deg = phase_distance_deg(main_phase_deg, sub_phase_deg);
    let phase_diff_inverted_deg = phase_distance_deg(main_phase_deg, sub_phase_deg + 180.0);

    let (recommended_polarity, gain_advantage_db) = if inverted_sum_db > normal_sum_db {
        (
            PolarityState::Inverted,
            sanitize_f64(inverted_sum_db - normal_sum_db),
        )
    } else {
        (
            PolarityState::Normal,
            sanitize_f64(normal_sum_db - inverted_sum_db),
        )
    };

    Ok(PolarityCheckResult {
        recommended_polarity,
        normal_sum_db,
        inverted_sum_db,
        gain_advantage_db,
        phase_diff_normal_deg,
        phase_diff_inverted_deg,
    })
}

pub fn design_allpass_first_order(
    freq_hz: f64,
    sample_rate_hz: f64,
) -> Result<AllPassBiquadCoeffs, PhaseAlignError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ as f64
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ as f64
    {
        return Err(PhaseAlignError::InvalidSampleRate {
            hz: sample_rate_hz as u32,
        });
    }
    if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= sample_rate_hz * 0.5 {
        return Err(PhaseAlignError::InvalidCrossoverFreq { hz: freq_hz });
    }
    let tan_w = (PI * freq_hz / sample_rate_hz).tan();
    let c = (tan_w - 1.0) / (tan_w + 1.0);
    Ok(AllPassBiquadCoeffs {
        kind: AllPassSectionKind::FirstOrder,
        center_freq_hz: sanitize_f64(freq_hz),
        q: 0.5,
        b0: sanitize_f64(c),
        b1: 1.0,
        b2: 0.0,
        a1: sanitize_f64(c),
        a2: 0.0,
    })
}

pub fn design_allpass_second_order(
    freq_hz: f64,
    q: f64,
    sample_rate_hz: f64,
) -> Result<AllPassBiquadCoeffs, PhaseAlignError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ as f64
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ as f64
    {
        return Err(PhaseAlignError::InvalidSampleRate {
            hz: sample_rate_hz as u32,
        });
    }
    if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= sample_rate_hz * 0.5 {
        return Err(PhaseAlignError::InvalidCrossoverFreq { hz: freq_hz });
    }
    if !q.is_finite() || q <= 0.0 {
        return Err(PhaseAlignError::InvalidAllPassQ { q });
    }
    let omega = 2.0 * PI * freq_hz / sample_rate_hz;
    let cos_w = omega.cos();
    let alpha = omega.sin() / (2.0 * q);
    let a0 = 1.0 + alpha;
    Ok(AllPassBiquadCoeffs {
        kind: AllPassSectionKind::SecondOrder,
        center_freq_hz: sanitize_f64(freq_hz),
        q: sanitize_f64(q),
        b0: sanitize_f64((1.0 - alpha) / a0),
        b1: sanitize_f64((-2.0 * cos_w) / a0),
        b2: 1.0,
        a1: sanitize_f64((-2.0 * cos_w) / a0),
        a2: sanitize_f64((1.0 - alpha) / a0),
    })
}

pub fn design_allpass_by_order(
    order: u8,
    freq_hz: f64,
    q: f64,
    sample_rate_hz: f64,
) -> Result<AllPassBiquadCoeffs, PhaseAlignError> {
    match order {
        1 => design_allpass_first_order(freq_hz, sample_rate_hz),
        2 => design_allpass_second_order(freq_hz, q, sample_rate_hz),
        other => Err(PhaseAlignError::InvalidAllPassOrder { order: other }),
    }
}

pub fn solve_allpass_for_phase_lag(
    target_lag_deg: f64,
    xo_freq_hz: f64,
    sample_rate_hz: f64,
) -> Result<Vec<AllPassBiquadCoeffs>, PhaseAlignError> {
    if !target_lag_deg.is_finite() {
        return Err(PhaseAlignError::InvalidPhaseOffset {
            degrees: target_lag_deg,
        });
    }
    let normalized = target_lag_deg.rem_euclid(360.0);
    if normalized < 0.5 || normalized > 359.5 {
        return Ok(Vec::new());
    }
    let sr = sample_rate_hz;
    let nyquist_cap = sr * 0.45;
    let mut sections = Vec::new();
    let mut remaining = normalized;
    let mut index = 0usize;
    while remaining > 0.5 && index < MAX_ALLPASS_SECTIONS {
        let step_lag = if remaining > 180.0 { 180.0 } else { remaining };
        let coeff = if step_lag <= 150.0 {
            let half_rad = (step_lag * 0.5).to_radians();
            let ratio = half_rad.tan().max(0.05);
            let fc = (xo_freq_hz / ratio).clamp(10.0, nyquist_cap);
            design_allpass_first_order(fc, sr)?
        } else {
            design_allpass_second_order(xo_freq_hz.clamp(10.0, nyquist_cap), 0.707_106_78, sr)?
        };
        let actual_lag = -coeff.phase_response_deg(xo_freq_hz, sr);
        let consumed = actual_lag.rem_euclid(360.0).max(0.5);
        sections.push(coeff);
        remaining = (remaining - consumed).max(0.0);
        index += 1;
    }
    Ok(sections)
}

fn fnv1a_64_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn classify_alignment(residual_deg: f64, tolerance_deg: f64) -> AlignmentStatus {
    if residual_deg <= tolerance_deg {
        AlignmentStatus::Aligned
    } else if residual_deg <= tolerance_deg * MARGINAL_MULTIPLIER {
        AlignmentStatus::Marginal
    } else {
        AlignmentStatus::Misaligned
    }
}

impl ArrayAlignmentSpec {
    pub fn new(sample_rate_hz: u32, crossover_freq_hz: f64, topology: CrossoverTopology) -> Self {
        Self {
            sample_rate_hz,
            speed_of_sound_m_per_s: 343.0,
            crossover_freq_hz,
            crossover_topology: topology,
            target_mode: CalibrationTargetMode::HybridAllPassDelay,
            phase_tolerance_deg: DEFAULT_PHASE_TOLERANCE_DEG,
            max_delay_ms: DEFAULT_MAX_DELAY_MS,
            speakers: BTreeMap::new(),
            subwoofers: BTreeMap::new(),
        }
    }

    pub fn add_speaker(&mut self, cfg: SpeakerChannelConfig) -> Result<(), PhaseAlignError> {
        if self.speakers.len() >= MAX_CHANNEL_COUNT {
            return Err(PhaseAlignError::ExceedsMaxChannels {
                count: self.speakers.len() + 1,
                max_allowed: MAX_CHANNEL_COUNT,
            });
        }
        if self.speakers.contains_key(&cfg.channel_id) {
            return Err(PhaseAlignError::InvalidChannelId {
                channel_id: cfg.channel_id,
            });
        }
        self.speakers.insert(cfg.channel_id, cfg);
        Ok(())
    }

    pub fn add_subwoofer(&mut self, cfg: SubwooferConfig) -> Result<(), PhaseAlignError> {
        if self.subwoofers.len() >= MAX_SUBWOOFER_COUNT {
            return Err(PhaseAlignError::ExceedsMaxChannels {
                count: self.subwoofers.len() + 1,
                max_allowed: MAX_SUBWOOFER_COUNT,
            });
        }
        if self.subwoofers.contains_key(&cfg.sub_id) {
            return Err(PhaseAlignError::InvalidChannelId {
                channel_id: cfg.sub_id,
            });
        }
        self.subwoofers.insert(cfg.sub_id, cfg);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), PhaseAlignError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(PhaseAlignError::InvalidSampleRate {
                hz: self.sample_rate_hz,
            });
        }
        let nyquist = self.sample_rate_hz as f64 * 0.5;
        if !self.crossover_freq_hz.is_finite()
            || self.crossover_freq_hz <= 0.0
            || self.crossover_freq_hz >= nyquist
        {
            return Err(PhaseAlignError::InvalidCrossoverFreq {
                hz: self.crossover_freq_hz,
            });
        }
        if !self.speed_of_sound_m_per_s.is_finite()
            || !(MIN_SPEED_OF_SOUND..=MAX_SPEED_OF_SOUND).contains(&self.speed_of_sound_m_per_s)
        {
            return Err(PhaseAlignError::InvalidSpeedOfSound {
                m_per_s: self.speed_of_sound_m_per_s,
            });
        }
        if !self.phase_tolerance_deg.is_finite()
            || self.phase_tolerance_deg <= 0.0
            || self.phase_tolerance_deg > 180.0
        {
            return Err(PhaseAlignError::InvalidTolerance {
                value: self.phase_tolerance_deg,
            });
        }
        if !self.max_delay_ms.is_finite() || self.max_delay_ms <= 0.0 {
            return Err(PhaseAlignError::ExceedsMaxDelayMs {
                delay_ms: self.max_delay_ms,
                max_ms: DEFAULT_MAX_DELAY_MS,
            });
        }
        if self.speakers.is_empty() || self.subwoofers.is_empty() {
            return Err(PhaseAlignError::EmptyArray);
        }
        if self.speakers.len() > MAX_CHANNEL_COUNT {
            return Err(PhaseAlignError::ExceedsMaxChannels {
                count: self.speakers.len(),
                max_allowed: MAX_CHANNEL_COUNT,
            });
        }
        if self.subwoofers.len() > MAX_SUBWOOFER_COUNT {
            return Err(PhaseAlignError::ExceedsMaxChannels {
                count: self.subwoofers.len(),
                max_allowed: MAX_SUBWOOFER_COUNT,
            });
        }
        let mut seen_ids = BTreeSet::new();
        for (&id, spk) in &self.speakers {
            if id != spk.channel_id || !seen_ids.insert(id) {
                return Err(PhaseAlignError::InvalidChannelId { channel_id: id });
            }
            if !spk.distance_meters.is_finite() || spk.distance_meters < 0.0 {
                return Err(PhaseAlignError::InvalidAcousticDistance {
                    channel_id: id,
                    meters: spk.distance_meters,
                });
            }
            if !spk.trim_db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&spk.trim_db) {
                return Err(PhaseAlignError::InvalidGainDb { db: spk.trim_db });
            }
            if !spk.extra_group_delay_ms.is_finite() || spk.extra_group_delay_ms < 0.0 {
                return Err(PhaseAlignError::NonFiniteMeasurement {
                    field: "extra_group_delay_ms",
                });
            }
        }
        for (&id, sub) in &self.subwoofers {
            if id != sub.sub_id {
                return Err(PhaseAlignError::InvalidChannelId { channel_id: id });
            }
            if !sub.distance_meters.is_finite() || sub.distance_meters < 0.0 {
                return Err(PhaseAlignError::InvalidAcousticDistance {
                    channel_id: id,
                    meters: sub.distance_meters,
                });
            }
            if !sub.trim_db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&sub.trim_db) {
                return Err(PhaseAlignError::InvalidGainDb { db: sub.trim_db });
            }
            if !sub.lowpass_freq_hz.is_finite()
                || sub.lowpass_freq_hz <= 0.0
                || sub.lowpass_freq_hz >= nyquist
            {
                return Err(PhaseAlignError::InvalidCrossoverFreq {
                    hz: sub.lowpass_freq_hz,
                });
            }
            if !sub.extra_group_delay_ms.is_finite() || sub.extra_group_delay_ms < 0.0 {
                return Err(PhaseAlignError::NonFiniteMeasurement {
                    field: "extra_group_delay_ms",
                });
            }
        }
        Ok(())
    }

    pub fn calibrate(&self) -> Result<ArrayAlignmentReport, PhaseAlignError> {
        self.validate()?;
        let sr = self.sample_rate_hz as f64;
        let xo = self.crossover_freq_hz;

        let mut max_total_delay_ms = 0.0_f64;
        let mut spk_delays = BTreeMap::new();
        for (&id, spk) in &self.speakers {
            let prop = acoustic_delay_ms(spk.distance_meters, self.speed_of_sound_m_per_s)?;
            let total = sanitize_f64(prop + spk.extra_group_delay_ms);
            if total > max_total_delay_ms {
                max_total_delay_ms = total;
            }
            spk_delays.insert(id, total);
        }

        let mut sub_delays = BTreeMap::new();
        for (&id, sub) in &self.subwoofers {
            let prop = acoustic_delay_ms(sub.distance_meters, self.speed_of_sound_m_per_s)?;
            let total = sanitize_f64(prop + sub.extra_group_delay_ms);
            if total > max_total_delay_ms {
                max_total_delay_ms = total;
            }
            sub_delays.insert(id, total);
        }

        let main_xo_phase = crossover_phase_shift_deg(self.crossover_topology, true, xo, xo);
        let mut channel_plans = BTreeMap::new();
        let mut worst_residual = 0.0_f64;

        for (&id, spk) in &self.speakers {
            let total = *spk_delays
                .get(&id)
                .ok_or(PhaseAlignError::SpeakerNotFound { channel_id: id })?;
            let comp_ms = sanitize_f64((max_total_delay_ms - total).max(0.0));
            if comp_ms > self.max_delay_ms {
                return Err(PhaseAlignError::ExceedsMaxDelayMs {
                    delay_ms: comp_ms,
                    max_ms: self.max_delay_ms,
                });
            }
            let samples = sanitize_f64(comp_ms * sr / 1000.0);
            let samples_int = samples.floor() as u64;
            let frac = sanitize_f64(samples - samples_int as f64);
            let plan = ChannelAlignmentPlan {
                channel_id: id,
                is_subwoofer: false,
                propagation_delay_ms: total,
                compensation_delay_ms: comp_ms,
                compensation_samples: samples,
                compensation_samples_int: samples_int,
                fractional_sample: frac,
                polarity: spk.polarity,
                allpass_sections: Vec::new(),
                residual_phase_deg: 0.0,
                summed_level_at_xo_db: sanitize_f64(spk.trim_db),
                status: AlignmentStatus::Aligned,
            };
            channel_plans.insert(id, plan);
        }

        let mut subwoofer_plans = BTreeMap::new();
        for (&id, sub) in &self.subwoofers {
            let total = *sub_delays
                .get(&id)
                .ok_or(PhaseAlignError::SubwooferNotFound { sub_id: id })?;
            let mut comp_ms = sanitize_f64((max_total_delay_ms - total).max(0.0));
            let sub_xo_phase =
                crossover_phase_shift_deg(sub.topology, false, xo, sub.lowpass_freq_hz);
            let base_sub_phase = wrap_phase_deg(sub_xo_phase + sub.polarity.phase_offset_deg());
            let main_gain = 1.0_f64;
            let sub_gain = db_to_linear(sub.trim_db);
            let pol_check =
                evaluate_polarity_inversion(main_xo_phase, main_gain, base_sub_phase, sub_gain)?;
            let selected_polarity = match pol_check.recommended_polarity {
                PolarityState::Normal => sub.polarity,
                PolarityState::Inverted => sub.polarity.flipped(),
            };
            let adjusted_sub_phase =
                wrap_phase_deg(sub_xo_phase + selected_polarity.phase_offset_deg());
            let needed_lag = (adjusted_sub_phase - main_xo_phase).rem_euclid(360.0);

            let allpass_sections = match self.target_mode {
                CalibrationTargetMode::AcousticTimeFirst => Vec::new(),
                CalibrationTargetMode::PhaseCoherentAtCrossover => {
                    let extra_ms = phase_lag_deg_to_delay_ms(needed_lag, xo);
                    comp_ms = sanitize_f64(comp_ms + extra_ms);
                    Vec::new()
                }
                CalibrationTargetMode::HybridAllPassDelay => {
                    solve_allpass_for_phase_lag(needed_lag, xo, sr)?
                }
            };

            if comp_ms > self.max_delay_ms {
                return Err(PhaseAlignError::ExceedsMaxDelayMs {
                    delay_ms: comp_ms,
                    max_ms: self.max_delay_ms,
                });
            }

            let mut allpass_phase = 0.0_f64;
            for sec in &allpass_sections {
                allpass_phase += sec.phase_response_deg(xo, sr);
            }
            let delay_phase = match self.target_mode {
                CalibrationTargetMode::PhaseCoherentAtCrossover => {
                    delay_ms_to_phase_deg(phase_lag_deg_to_delay_ms(needed_lag, xo), xo)
                }
                _ => 0.0,
            };
            let final_sub_phase = wrap_phase_deg(adjusted_sub_phase + allpass_phase + delay_phase);
            let residual_deg = phase_distance_deg(main_xo_phase, final_sub_phase);
            if residual_deg > worst_residual {
                worst_residual = residual_deg;
            }
            let final_sum =
                evaluate_polarity_inversion(main_xo_phase, main_gain, final_sub_phase, sub_gain)?;
            let status = classify_alignment(residual_deg, self.phase_tolerance_deg);

            let samples = sanitize_f64(comp_ms * sr / 1000.0);
            let samples_int = samples.floor() as u64;
            let frac = sanitize_f64(samples - samples_int as f64);

            let plan = ChannelAlignmentPlan {
                channel_id: id,
                is_subwoofer: true,
                propagation_delay_ms: total,
                compensation_delay_ms: comp_ms,
                compensation_samples: samples,
                compensation_samples_int: samples_int,
                fractional_sample: frac,
                polarity: selected_polarity,
                allpass_sections,
                residual_phase_deg: residual_deg,
                summed_level_at_xo_db: final_sum.normal_sum_db,
                status,
            };
            subwoofer_plans.insert(id, plan);
        }

        let overall_status = classify_alignment(worst_residual, self.phase_tolerance_deg);
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_64_update(hash, &self.sample_rate_hz.to_le_bytes());
        hash = fnv1a_64_update(hash, &xo.to_bits().to_le_bytes());
        hash = fnv1a_64_update(hash, &max_total_delay_ms.to_bits().to_le_bytes());
        for (&id, plan) in &channel_plans {
            hash = fnv1a_64_update(hash, &id.to_le_bytes());
            hash = fnv1a_64_update(hash, &plan.compensation_delay_ms.to_bits().to_le_bytes());
            hash = fnv1a_64_update(hash, &[plan.polarity as u8]);
        }
        for (&id, plan) in &subwoofer_plans {
            hash = fnv1a_64_update(hash, &id.to_le_bytes());
            hash = fnv1a_64_update(hash, &plan.compensation_delay_ms.to_bits().to_le_bytes());
            hash = fnv1a_64_update(hash, &[plan.polarity as u8]);
            hash = fnv1a_64_update(hash, &plan.residual_phase_deg.to_bits().to_le_bytes());
        }

        Ok(ArrayAlignmentReport {
            reference_delay_ms: max_total_delay_ms,
            crossover_freq_hz: xo,
            sample_rate_hz: self.sample_rate_hz,
            channel_plans,
            subwoofer_plans,
            worst_residual_phase_deg: worst_residual,
            overall_status,
            fingerprint_fnv1a64: hash,
        })
    }
}

#[cfg(test)]
mod tests;
