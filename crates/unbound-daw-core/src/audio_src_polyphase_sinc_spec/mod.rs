use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_TAPS_PER_PHASE: usize = 4;
const MAX_TAPS_PER_PHASE: usize = 256;
const MAX_PHASES_LIMIT: usize = 1_024;
const MAX_BETA: f64 = 20.0;
const MIN_CUTOFF_MARGIN: f64 = 0.5;
const MAX_CUTOFF_MARGIN: f64 = 0.99;
const MIN_ATTENUATION_DB: f64 = 21.0;
const MAX_ATTENUATION_DB: f64 = 160.0;
const BESSEL_MAX_TERMS: usize = 128;
const BESSEL_EPS: f64 = 1e-15;
const PHASE_GAIN_EPS: f64 = 1e-12;
const DFT_STOPBAND_BINS: usize = 96;
const DFT_PASSBAND_BINS: usize = 32;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq)]
pub enum SrcSpecError {
    InvalidSampleRate {
        role: &'static str,
        rate_hz: u32,
    },
    InvalidTapsPerPhase {
        taps: usize,
        min: usize,
        max: usize,
    },
    InvalidPhaseCount {
        phases: usize,
        max: usize,
    },
    InvalidBeta {
        beta: f64,
    },
    InvalidCutoffMargin {
        margin: f64,
    },
    InvalidAttenuationDb {
        attenuation_db: f64,
    },
    InvalidTransitionWidth {
        width_hz: f64,
    },
    ZeroPhaseGain {
        phase_index: usize,
    },
    NonFiniteCoefficient {
        phase_index: usize,
        tap_index: usize,
    },
    OverflowTotalTaps,
    InvalidFrequencyRange,
}

impl fmt::Display for SrcSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { role, rate_hz } => write!(
                f,
                "{role}采样率无效：{rate_hz} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz"
            ),
            Self::InvalidTapsPerPhase { taps, min, max } => {
                write!(f, "每相抽头数无效：{taps}，允许范围为 {min} 至 {max}")
            }
            Self::InvalidPhaseCount { phases, max } => {
                write!(f, "多相分支数无效：{phases}，允许范围为 1 至 {max}")
            }
            Self::InvalidBeta { beta } => {
                write!(f, "Kaiser 窗参数无效：{beta}，允许范围为 0.0 至 {MAX_BETA}")
            }
            Self::InvalidCutoffMargin { margin } => write!(
                f,
                "截止频率余量无效：{margin}，允许范围为 {MIN_CUTOFF_MARGIN} 至 {MAX_CUTOFF_MARGIN}"
            ),
            Self::InvalidAttenuationDb { attenuation_db } => write!(
                f,
                "目标阻带衰减无效：{attenuation_db} dB，允许范围为 {MIN_ATTENUATION_DB} 至 {MAX_ATTENUATION_DB} dB"
            ),
            Self::InvalidTransitionWidth { width_hz } => {
                write!(
                    f,
                    "过渡带宽度无效：{width_hz} Hz，必须为有限正数且小于奈奎斯特频率"
                )
            }
            Self::ZeroPhaseGain { phase_index } => {
                write!(
                    f,
                    "第 {phase_index} 相滤波器系数总和接近零，无法完成直流增益归一化"
                )
            }
            Self::NonFiniteCoefficient {
                phase_index,
                tap_index,
            } => write!(
                f,
                "第 {phase_index} 相第 {tap_index} 抽头系数不是有限浮点数"
            ),
            Self::OverflowTotalTaps => write!(f, "原型滤波器总抽头数计算溢出"),
            Self::InvalidFrequencyRange => write!(f, "频响采样频率区间无效，无法估算阻带衰减"),
        }
    }
}

impl Error for SrcSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StandardSampleRate {
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
    Hz192000,
}

impl StandardSampleRate {
    pub fn as_hz(self) -> u32 {
        match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz88200 => 88_200,
            Self::Hz96000 => 96_000,
            Self::Hz192000 => 192_000,
        }
    }

    pub fn all() -> [StandardSampleRate; 5] {
        [
            Self::Hz44100,
            Self::Hz48000,
            Self::Hz88200,
            Self::Hz96000,
            Self::Hz192000,
        ]
    }

    pub fn from_hz(hz: u32) -> Option<Self> {
        match hz {
            44_100 => Some(Self::Hz44100),
            48_000 => Some(Self::Hz48000),
            88_200 => Some(Self::Hz88200),
            96_000 => Some(Self::Hz96000),
            192_000 => Some(Self::Hz192000),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RationalRatio {
    pub src_rate_hz: u32,
    pub dst_rate_hz: u32,
    pub up_factor: u32,
    pub down_factor: u32,
    pub gcd: u32,
    pub exact_ratio: f64,
    pub is_identity: bool,
    pub is_upsampling: bool,
    pub is_downsampling: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SrcQualityPreset {
    Draft,
    Standard,
    High,
    Mastering,
}

impl SrcQualityPreset {
    pub fn taps_per_phase(self) -> usize {
        match self {
            Self::Draft => 8,
            Self::Standard => 16,
            Self::High => 32,
            Self::Mastering => 64,
        }
    }

    pub fn target_attenuation_db(self) -> f64 {
        match self {
            Self::Draft => 60.0,
            Self::Standard => 90.0,
            Self::High => 110.0,
            Self::Mastering => 135.0,
        }
    }

    pub fn cutoff_margin(self) -> f64 {
        match self {
            Self::Draft => 0.85,
            Self::Standard => 0.90,
            Self::High => 0.94,
            Self::Mastering => 0.96,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolyphaseSincConfig {
    pub src_rate_hz: u32,
    pub dst_rate_hz: u32,
    pub taps_per_phase: usize,
    pub max_phases: usize,
    pub target_attenuation_db: f64,
    pub cutoff_margin: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroupDelayCompensation {
    pub prototype_taps: usize,
    pub prototype_half_delay: f64,
    pub input_delay_samples: f64,
    pub output_delay_samples: f64,
    pub delay_ms: f64,
    pub input_compensation_floor: usize,
    pub input_compensation_round: usize,
    pub input_compensation_ceil: usize,
    pub output_compensation_floor: usize,
    pub output_compensation_round: usize,
    pub output_compensation_ceil: usize,
    pub residual_output_samples: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StopbandEstimate {
    pub beta: f64,
    pub empirical_attenuation_db: f64,
    pub measured_attenuation_db: f64,
    pub measured_peak_gain: f64,
    pub measured_worst_freq_ratio: f64,
    pub passband_ripple_db: f64,
    pub normalized_transition_width: f64,
    pub transition_width_hz: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolyphaseSincSpec {
    pub ratio: RationalRatio,
    pub num_phases: usize,
    pub taps_per_phase: usize,
    pub total_taps: usize,
    pub cutoff_ratio: f64,
    pub beta: f64,
    pub phases: Vec<Vec<f64>>,
    pub phase_sums: Vec<f64>,
    pub group_delay: GroupDelayCompensation,
    pub stopband: StopbandEstimate,
    pub fingerprint: u64,
}

pub fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

fn validate_sample_rate(role: &'static str, rate_hz: u32) -> Result<(), SrcSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&rate_hz) {
        return Err(SrcSpecError::InvalidSampleRate { role, rate_hz });
    }
    Ok(())
}

pub fn reduce_sample_rate_ratio(
    src_rate_hz: u32,
    dst_rate_hz: u32,
) -> Result<RationalRatio, SrcSpecError> {
    validate_sample_rate("源", src_rate_hz)?;
    validate_sample_rate("目标", dst_rate_hz)?;
    let g = gcd_u32(src_rate_hz, dst_rate_hz);
    let up_factor = dst_rate_hz / g;
    let down_factor = src_rate_hz / g;
    Ok(RationalRatio {
        src_rate_hz,
        dst_rate_hz,
        up_factor,
        down_factor,
        gcd: g,
        exact_ratio: f64::from(dst_rate_hz) / f64::from(src_rate_hz),
        is_identity: up_factor == 1 && down_factor == 1,
        is_upsampling: up_factor > down_factor,
        is_downsampling: up_factor < down_factor,
    })
}

pub fn reduce_standard_ratio(
    src: StandardSampleRate,
    dst: StandardSampleRate,
) -> Result<RationalRatio, SrcSpecError> {
    reduce_sample_rate_ratio(src.as_hz(), dst.as_hz())
}

pub fn common_rate_conversion_matrix() -> Result<Vec<RationalRatio>, SrcSpecError> {
    let rates = StandardSampleRate::all();
    let mut matrix = Vec::with_capacity(rates.len() * rates.len());
    for src in rates {
        for dst in rates {
            matrix.push(reduce_standard_ratio(src, dst)?);
        }
    }
    Ok(matrix)
}

pub fn bessel_i0(x: f64) -> Result<f64, SrcSpecError> {
    if !x.is_finite() {
        return Err(SrcSpecError::InvalidBeta { beta: x });
    }
    let half_x = 0.5 * x.abs();
    let half_x_sq = half_x * half_x;
    let mut sum = 1.0;
    let mut term = 1.0;
    for k in 1..=BESSEL_MAX_TERMS {
        let kf = k as f64;
        term *= half_x_sq / (kf * kf);
        if !term.is_finite() {
            return Err(SrcSpecError::InvalidBeta { beta: x });
        }
        sum += term;
        if term <= sum * BESSEL_EPS {
            break;
        }
    }
    Ok(sum)
}

pub fn normalized_sinc(x: f64) -> f64 {
    if x.abs() < 1e-12 {
        return 1.0;
    }
    let px = PI * x;
    px.sin() / px
}

pub fn kaiser_beta_from_attenuation(attenuation_db: f64) -> Result<f64, SrcSpecError> {
    if !attenuation_db.is_finite()
        || !(MIN_ATTENUATION_DB..=MAX_ATTENUATION_DB).contains(&attenuation_db)
    {
        return Err(SrcSpecError::InvalidAttenuationDb { attenuation_db });
    }
    let beta = if attenuation_db > 50.0 {
        0.1102 * (attenuation_db - 8.7)
    } else if attenuation_db >= 21.0 {
        0.5842 * (attenuation_db - 21.0).powf(0.4) + 0.07886 * (attenuation_db - 21.0)
    } else {
        0.0
    };
    Ok(beta.min(MAX_BETA))
}

pub fn kaiser_attenuation_from_beta(beta: f64) -> Result<f64, SrcSpecError> {
    if !beta.is_finite() || !(0.0..=MAX_BETA).contains(&beta) {
        return Err(SrcSpecError::InvalidBeta { beta });
    }
    if beta <= 0.0 {
        return Ok(MIN_ATTENUATION_DB);
    }
    let mut low = MIN_ATTENUATION_DB;
    let mut high = MAX_ATTENUATION_DB;
    if kaiser_beta_from_attenuation(high)? <= beta {
        return Ok(high);
    }
    for _ in 0..64 {
        let mid = 0.5 * (low + high);
        let mid_beta = kaiser_beta_from_attenuation(mid)?;
        if mid_beta < beta {
            low = mid;
        } else {
            high = mid;
        }
    }
    Ok(0.5 * (low + high))
}

pub fn estimate_required_taps(
    attenuation_db: f64,
    transition_width_hz: f64,
    reference_rate_hz: u32,
) -> Result<usize, SrcSpecError> {
    validate_sample_rate("参考", reference_rate_hz)?;
    if !attenuation_db.is_finite()
        || !(MIN_ATTENUATION_DB..=MAX_ATTENUATION_DB).contains(&attenuation_db)
    {
        return Err(SrcSpecError::InvalidAttenuationDb { attenuation_db });
    }
    let nyquist = 0.5 * f64::from(reference_rate_hz);
    if !transition_width_hz.is_finite()
        || transition_width_hz <= 0.0
        || transition_width_hz >= nyquist
    {
        return Err(SrcSpecError::InvalidTransitionWidth {
            width_hz: transition_width_hz,
        });
    }
    let norm_width = transition_width_hz / f64::from(reference_rate_hz);
    let raw = if attenuation_db > 21.0 {
        ((attenuation_db - 7.95) / (14.36 * norm_width)).ceil() + 1.0
    } else {
        (0.9222 / norm_width).ceil()
    };
    Ok((raw as usize).max(MIN_TAPS_PER_PHASE))
}

pub fn kaiser_window_weight(index: usize, length: usize, beta: f64) -> Result<f64, SrcSpecError> {
    if length == 0 {
        return Err(SrcSpecError::InvalidPhaseCount {
            phases: 0,
            max: MAX_PHASES_LIMIT,
        });
    }
    if !beta.is_finite() || !(0.0..=MAX_BETA).contains(&beta) {
        return Err(SrcSpecError::InvalidBeta { beta });
    }
    if length == 1 {
        return Ok(1.0);
    }
    let denom = bessel_i0(beta)?;
    let ratio = 2.0 * (index as f64) / ((length - 1) as f64) - 1.0;
    let inside = (1.0 - ratio * ratio).max(0.0);
    let numer = bessel_i0(beta * inside.sqrt())?;
    Ok(numer / denom)
}

fn validate_config(config: &PolyphaseSincConfig) -> Result<(), SrcSpecError> {
    validate_sample_rate("源", config.src_rate_hz)?;
    validate_sample_rate("目标", config.dst_rate_hz)?;
    if !(MIN_TAPS_PER_PHASE..=MAX_TAPS_PER_PHASE).contains(&config.taps_per_phase) {
        return Err(SrcSpecError::InvalidTapsPerPhase {
            taps: config.taps_per_phase,
            min: MIN_TAPS_PER_PHASE,
            max: MAX_TAPS_PER_PHASE,
        });
    }
    if config.max_phases == 0 || config.max_phases > MAX_PHASES_LIMIT {
        return Err(SrcSpecError::InvalidPhaseCount {
            phases: config.max_phases,
            max: MAX_PHASES_LIMIT,
        });
    }
    if !config.target_attenuation_db.is_finite()
        || !(MIN_ATTENUATION_DB..=MAX_ATTENUATION_DB).contains(&config.target_attenuation_db)
    {
        return Err(SrcSpecError::InvalidAttenuationDb {
            attenuation_db: config.target_attenuation_db,
        });
    }
    if !config.cutoff_margin.is_finite()
        || !(MIN_CUTOFF_MARGIN..=MAX_CUTOFF_MARGIN).contains(&config.cutoff_margin)
    {
        return Err(SrcSpecError::InvalidCutoffMargin {
            margin: config.cutoff_margin,
        });
    }
    Ok(())
}

fn compute_group_delay(
    ratio: &RationalRatio,
    num_phases: usize,
    total_taps: usize,
) -> GroupDelayCompensation {
    let prototype_half_delay = ((total_taps - 1) as f64) * 0.5;
    let input_delay_samples = prototype_half_delay / (num_phases as f64);
    let output_delay_samples = input_delay_samples * ratio.exact_ratio;
    let delay_ms = (output_delay_samples / f64::from(ratio.dst_rate_hz)) * 1_000.0;
    let output_compensation_floor = output_delay_samples.floor() as usize;
    let output_compensation_round = output_delay_samples.round() as usize;
    let output_compensation_ceil = output_delay_samples.ceil() as usize;
    GroupDelayCompensation {
        prototype_taps: total_taps,
        prototype_half_delay,
        input_delay_samples,
        output_delay_samples,
        delay_ms,
        input_compensation_floor: input_delay_samples.floor() as usize,
        input_compensation_round: input_delay_samples.round() as usize,
        input_compensation_ceil: input_delay_samples.ceil() as usize,
        output_compensation_floor,
        output_compensation_round,
        output_compensation_ceil,
        residual_output_samples: output_delay_samples - (output_compensation_round as f64),
    }
}

fn eval_symmetric_magnitude(prototype: &[f64], normalized_freq: f64) -> f64 {
    let n = prototype.len();
    let center = ((n - 1) as f64) * 0.5;
    let omega = 2.0 * PI * normalized_freq;
    let mut real = 0.0;
    let mut imag = 0.0;
    for (idx, &coeff) in prototype.iter().enumerate() {
        let angle = omega * (idx as f64 - center);
        real += coeff * angle.cos();
        imag -= coeff * angle.sin();
    }
    (real * real + imag * imag).sqrt()
}

fn estimate_stopband(
    prototype: &[f64],
    ratio: &RationalRatio,
    num_phases: usize,
    cutoff_ratio: f64,
    beta: f64,
    empirical_attenuation_db: f64,
) -> Result<StopbandEstimate, SrcSpecError> {
    let dc_gain: f64 = prototype.iter().copied().sum();
    if dc_gain.abs() <= PHASE_GAIN_EPS || !dc_gain.is_finite() {
        return Err(SrcSpecError::ZeroPhaseGain { phase_index: 0 });
    }
    let total_taps = prototype.len();
    let norm_transition = if total_taps > 1 {
        ((empirical_attenuation_db - 7.95).max(0.0)) / (14.36 * ((total_taps - 1) as f64))
    } else {
        0.5
    };
    let proto_rate_hz = f64::from(ratio.src_rate_hz) * (num_phases as f64);
    let transition_width_hz = norm_transition * proto_rate_hz;
    let fc = 0.5 * cutoff_ratio;
    let stopband_start = (fc + 0.5 * norm_transition).min(0.495);
    let passband_end = (fc - 0.5 * norm_transition).max(0.0);
    if stopband_start >= 0.5 || !stopband_start.is_finite() {
        return Err(SrcSpecError::InvalidFrequencyRange);
    }

    let mut peak_gain = 0.0_f64;
    let mut worst_freq = stopband_start;
    let stop_span = 0.5 - stopband_start;
    for bin in 0..=DFT_STOPBAND_BINS {
        let frac = (bin as f64) / (DFT_STOPBAND_BINS as f64);
        let freq = stopband_start + frac * stop_span;
        let mag = eval_symmetric_magnitude(prototype, freq) / dc_gain.abs();
        if mag > peak_gain {
            peak_gain = mag;
            worst_freq = freq;
        }
    }
    let measured_attenuation_db = if peak_gain <= 1e-12 {
        240.0
    } else {
        -20.0 * peak_gain.log10()
    };

    let mut max_dev_db = 0.0_f64;
    if passband_end > 0.0 {
        for bin in 0..=DFT_PASSBAND_BINS {
            let frac = (bin as f64) / (DFT_PASSBAND_BINS as f64);
            let freq = frac * passband_end;
            let mag = eval_symmetric_magnitude(prototype, freq) / dc_gain.abs();
            if mag > 1e-12 {
                let dev_db = (20.0 * mag.log10()).abs();
                if dev_db > max_dev_db {
                    max_dev_db = dev_db;
                }
            }
        }
    }

    Ok(StopbandEstimate {
        beta,
        empirical_attenuation_db,
        measured_attenuation_db,
        measured_peak_gain: peak_gain,
        measured_worst_freq_ratio: worst_freq,
        passband_ripple_db: max_dev_db,
        normalized_transition_width: norm_transition,
        transition_width_hz,
    })
}

fn fnv1a_update_u64(hash: &mut u64, val: u64) {
    for b in val.to_le_bytes() {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn compute_fingerprint(
    ratio: &RationalRatio,
    num_phases: usize,
    taps_per_phase: usize,
    beta: f64,
    phases: &[Vec<f64>],
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update_u64(&mut hash, u64::from(ratio.src_rate_hz));
    fnv1a_update_u64(&mut hash, u64::from(ratio.dst_rate_hz));
    fnv1a_update_u64(&mut hash, num_phases as u64);
    fnv1a_update_u64(&mut hash, taps_per_phase as u64);
    fnv1a_update_u64(&mut hash, beta.to_bits());
    for phase in phases {
        for &coeff in phase {
            fnv1a_update_u64(&mut hash, coeff.to_bits());
        }
    }
    hash
}

pub fn build_polyphase_sinc_spec(
    config: &PolyphaseSincConfig,
) -> Result<PolyphaseSincSpec, SrcSpecError> {
    validate_config(config)?;
    let ratio = reduce_sample_rate_ratio(config.src_rate_hz, config.dst_rate_hz)?;
    let num_phases = (ratio.up_factor as usize).min(config.max_phases);
    let taps_per_phase = config.taps_per_phase;
    let total_taps = num_phases
        .checked_mul(taps_per_phase)
        .ok_or(SrcSpecError::OverflowTotalTaps)?;
    let beta = kaiser_beta_from_attenuation(config.target_attenuation_db)?;
    let empirical_attenuation_db = kaiser_attenuation_from_beta(beta)?;
    let effective_scale = (num_phases as f64) * (1.0 / ratio.exact_ratio).max(1.0);
    let cutoff_ratio = (config.cutoff_margin / effective_scale).clamp(1e-4, 0.99);
    let center = ((total_taps - 1) as f64) * 0.5;
    let i0_beta = bessel_i0(beta)?;

    let mut prototype = Vec::with_capacity(total_taps);
    for n in 0..total_taps {
        let offset = (n as f64) - center;
        let win_pos = if total_taps > 1 {
            2.0 * (n as f64) / ((total_taps - 1) as f64) - 1.0
        } else {
            0.0
        };
        let inside = (1.0 - win_pos * win_pos).max(0.0);
        let weight = bessel_i0(beta * inside.sqrt())? / i0_beta;
        let coeff = cutoff_ratio * normalized_sinc(cutoff_ratio * offset) * weight;
        prototype.push(coeff);
    }

    let mut phases = Vec::with_capacity(num_phases);
    let mut phase_sums = Vec::with_capacity(num_phases);
    for phase_index in 0..num_phases {
        let mut raw_phase = Vec::with_capacity(taps_per_phase);
        let mut sum = 0.0;
        for tap_index in 0..taps_per_phase {
            let proto_idx = tap_index * num_phases + phase_index;
            let coeff = prototype[proto_idx];
            if !coeff.is_finite() {
                return Err(SrcSpecError::NonFiniteCoefficient {
                    phase_index,
                    tap_index,
                });
            }
            raw_phase.push(coeff);
            sum += coeff;
        }
        if !sum.is_finite() || sum.abs() <= PHASE_GAIN_EPS {
            return Err(SrcSpecError::ZeroPhaseGain { phase_index });
        }
        let inv_sum = 1.0 / sum;
        let mut normalized_sum = 0.0;
        for coeff in &mut raw_phase {
            *coeff *= inv_sum;
            normalized_sum += *coeff;
        }
        phases.push(raw_phase);
        phase_sums.push(normalized_sum);
    }

    let group_delay = compute_group_delay(&ratio, num_phases, total_taps);
    let stopband = estimate_stopband(
        &prototype,
        &ratio,
        num_phases,
        cutoff_ratio,
        beta,
        empirical_attenuation_db,
    )?;
    let fingerprint = compute_fingerprint(&ratio, num_phases, taps_per_phase, beta, &phases);

    Ok(PolyphaseSincSpec {
        ratio,
        num_phases,
        taps_per_phase,
        total_taps,
        cutoff_ratio,
        beta,
        phases,
        phase_sums,
        group_delay,
        stopband,
        fingerprint,
    })
}

pub fn build_preset_spec(
    src_rate_hz: u32,
    dst_rate_hz: u32,
    preset: SrcQualityPreset,
) -> Result<PolyphaseSincSpec, SrcSpecError> {
    let config = PolyphaseSincConfig {
        src_rate_hz,
        dst_rate_hz,
        taps_per_phase: preset.taps_per_phase(),
        max_phases: 512,
        target_attenuation_db: preset.target_attenuation_db(),
        cutoff_margin: preset.cutoff_margin(),
    };
    build_polyphase_sinc_spec(&config)
}
