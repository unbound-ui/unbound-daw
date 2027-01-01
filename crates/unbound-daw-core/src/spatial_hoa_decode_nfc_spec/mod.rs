use std::f64::consts::PI;
use std::fmt;

const MIN_HOA_ORDER: u8 = 1;
const MAX_HOA_ORDER: u8 = 7;
const MAX_FUMA_ORDER: u8 = 3;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_SPEAKER_RADIUS_M: f64 = 0.3;
const MAX_SPEAKER_RADIUS_M: f64 = 50.0;
const MAX_SOURCE_DISTANCE_M: f64 = 200.0;
const MIN_SPEED_OF_SOUND_MPS: f64 = 300.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 360.0;
const MAX_BASS_BOOST_CAP_DB: f64 = 24.0;
const NYQUIST_CUTOFF_RATIO: f64 = 0.95;
const MIN_ROW_ENERGY: f64 = 1.0e-12;
const MAX_RE_DEG_CONST: f64 = 137.9;
const MAX_RE_OFFSET_CONST: f64 = 1.51;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoaChannelOrder {
    Acn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoaNormalization {
    Sn3d,
    N3d,
    FuMa,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoaDecoderWeighting {
    Basic,
    MaxRe,
    InPhase,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HoaNfcFilterSpec {
    pub order: u8,
    pub sample_rate_hz: f64,
    pub speaker_radius_m: f64,
    pub source_distance_m: Option<f64>,
    pub speed_of_sound_mps: f64,
    pub max_bass_boost_db: f64,
    pub cutoff_min_hz: f64,
    pub cutoff_max_hz: f64,
    pub normalization: HoaNormalization,
    pub channel_order: HoaChannelOrder,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HoaNfcSectionSpec {
    pub order_degree: u8,
    pub corner_freq_hz: f64,
    pub b_coeffs: [f64; 3],
    pub a_coeffs: [f64; 3],
    pub low_freq_gain_db: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HoaNfcReport {
    pub order: u8,
    pub channel_count: usize,
    pub nyquist_hz: f64,
    pub angular_cutoff_base_hz: f64,
    pub sections: Vec<HoaNfcSectionSpec>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HoaDecodeMatrixSpec {
    pub order: u8,
    pub speaker_count: usize,
    pub weighting: HoaDecoderWeighting,
    pub normalization: HoaNormalization,
    pub row_major_weights: Vec<f64>,
    pub max_row_energy_spread_db: f64,
    pub max_ortho_residual: f64,
    pub max_gain_abs: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HoaDecodeMatrixReport {
    pub order: u8,
    pub channel_count: usize,
    pub speaker_count: usize,
    pub min_speaker_energy: f64,
    pub max_speaker_energy: f64,
    pub row_energy_spread_db: f64,
    pub omni_gain_mean: f64,
    pub ortho_residual: f64,
    pub order_gains: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum HoaNfcDecodeError {
    InvalidOrder {
        order: u8,
        min: u8,
        max: u8,
    },
    UnsupportedFuMaOrder {
        order: u8,
    },
    InvalidSampleRate {
        value: f64,
    },
    InvalidSpeakerRadius {
        value: f64,
    },
    InvalidSourceDistance {
        value: f64,
    },
    InvalidSpeedOfSound {
        value: f64,
    },
    InvalidMaxBassBoost {
        value: f64,
    },
    InvalidCutoffRange {
        min_hz: f64,
        max_hz: f64,
        nyquist_hz: f64,
    },
    InvalidEvaluationFrequency {
        freq_hz: f64,
        nyquist_hz: f64,
    },
    NfcGainExceedsLimit {
        order_degree: u8,
        gain_db: f64,
        limit_db: f64,
    },
    NonFiniteSectionCoeff {
        order_degree: u8,
    },
    InvalidSpeakerCount {
        speaker_count: usize,
        required_min: usize,
    },
    MatrixSizeMismatch {
        expected: usize,
        actual: usize,
    },
    NonFiniteMatrixValue {
        row: usize,
        col: usize,
    },
    MatrixGainExceedsLimit {
        row: usize,
        col: usize,
        value: f64,
        limit: f64,
    },
    InvalidEnergySpreadLimit {
        value: f64,
    },
    InvalidOrthoResidualLimit {
        value: f64,
    },
    InvalidGainLimit {
        value: f64,
    },
    RowEnergyTooLow {
        row: usize,
        energy: f64,
    },
    RowEnergySpreadExceeded {
        spread_db: f64,
        limit_db: f64,
    },
    OrthoResidualExceeded {
        residual: f64,
        limit: f64,
    },
    InvalidDegreeForOrder {
        degree: u8,
        order: u8,
    },
}

impl fmt::Display for HoaNfcDecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOrder { order, min, max } => {
                write!(f, "高阶声场阶数无效：{order}，允许范围为 {min} 到 {max}")
            }
            Self::UnsupportedFuMaOrder { order } => {
                write!(f, "FuMa 归一化仅支持 1 到 3 阶，当前阶数为 {order}")
            }
            Self::InvalidSampleRate { value } => {
                write!(f, "采样率无效：{value} Hz，需为有限数值且位于合法范围内")
            }
            Self::InvalidSpeakerRadius { value } => {
                write!(f, "扬声器阵列半径无效：{value} m，需在 0.3 到 50.0 m 之间")
            }
            Self::InvalidSourceDistance { value } => {
                write!(f, "声源距离无效：{value} m，需大于 0 且不超过 200.0 m")
            }
            Self::InvalidSpeedOfSound { value } => {
                write!(f, "声速无效：{value} m/s，需在 300.0 到 360.0 m/s 之间")
            }
            Self::InvalidMaxBassBoost { value } => {
                write!(
                    f,
                    "低频最大提升限制无效：{value} dB，需在 0.0 到 24.0 dB 之间"
                )
            }
            Self::InvalidCutoffRange {
                min_hz,
                max_hz,
                nyquist_hz,
            } => {
                write!(
                    f,
                    "近场补偿截止频率范围无效：下限 {min_hz} Hz，上限 {max_hz} Hz，奈奎斯特频率 {nyquist_hz} Hz"
                )
            }
            Self::InvalidEvaluationFrequency {
                freq_hz,
                nyquist_hz,
            } => {
                write!(
                    f,
                    "频响评估频率无效：{freq_hz} Hz，需为正数且不超过奈奎斯特频率 {nyquist_hz} Hz"
                )
            }
            Self::NfcGainExceedsLimit {
                order_degree,
                gain_db,
                limit_db,
            } => {
                write!(
                    f,
                    "第 {order_degree} 阶近场补偿低频增益 {gain_db:.2} dB 超过上限 {limit_db:.2} dB"
                )
            }
            Self::NonFiniteSectionCoeff { order_degree } => {
                write!(f, "第 {order_degree} 阶近场补偿二阶节系数存在非有限数值")
            }
            Self::InvalidSpeakerCount {
                speaker_count,
                required_min,
            } => {
                write!(
                    f,
                    "扬声器数量不足：当前 {speaker_count}，至少需要 {required_min}"
                )
            }
            Self::MatrixSizeMismatch { expected, actual } => {
                write!(f, "解码矩阵元素数量不匹配：预期 {expected}，实际 {actual}")
            }
            Self::NonFiniteMatrixValue { row, col } => {
                write!(f, "解码矩阵在位置 ({row}, {col}) 存在非有限数值")
            }
            Self::MatrixGainExceedsLimit {
                row,
                col,
                value,
                limit,
            } => {
                write!(
                    f,
                    "解码矩阵元素 ({row}, {col}) 幅值 {value:.4} 超过上限 {limit:.4}"
                )
            }
            Self::InvalidEnergySpreadLimit { value } => {
                write!(f, "扬声器行能量波动上限无效：{value} dB，需为非负有限数值")
            }
            Self::InvalidOrthoResidualLimit { value } => {
                write!(f, "正交残差上限无效：{value}，需为非负有限数值")
            }
            Self::InvalidGainLimit { value } => {
                write!(f, "矩阵元素绝对增益上限无效：{value}，需为正有限数值")
            }
            Self::RowEnergyTooLow { row, energy } => {
                write!(f, "扬声器第 {row} 行能量过低：{energy:.6}")
            }
            Self::RowEnergySpreadExceeded {
                spread_db,
                limit_db,
            } => {
                write!(
                    f,
                    "扬声器行能量波动 {spread_db:.2} dB 超过允许上限 {limit_db:.2} dB"
                )
            }
            Self::OrthoResidualExceeded { residual, limit } => {
                write!(
                    f,
                    "球谐解码矩阵正交残差 {residual:.6} 超过允许上限 {limit:.6}"
                )
            }
            Self::InvalidDegreeForOrder { degree, order } => {
                write!(f, "球谐阶度 {degree} 超出最大阶数 {order}")
            }
        }
    }
}

impl std::error::Error for HoaNfcDecodeError {}

pub fn hoa_channel_count(order: u8) -> Result<usize, HoaNfcDecodeError> {
    if !(MIN_HOA_ORDER..=MAX_HOA_ORDER).contains(&order) {
        return Err(HoaNfcDecodeError::InvalidOrder {
            order,
            min: MIN_HOA_ORDER,
            max: MAX_HOA_ORDER,
        });
    }
    let n = usize::from(order) + 1;
    Ok(n * n)
}

pub fn validate_order_and_normalization(
    order: u8,
    normalization: HoaNormalization,
) -> Result<usize, HoaNfcDecodeError> {
    let channels = hoa_channel_count(order)?;
    if matches!(normalization, HoaNormalization::FuMa) && order > MAX_FUMA_ORDER {
        return Err(HoaNfcDecodeError::UnsupportedFuMaOrder { order });
    }
    Ok(channels)
}

fn legendre_p(degree: u8, x: f64) -> f64 {
    if degree == 0 {
        return 1.0;
    }
    if degree == 1 {
        return x;
    }
    let mut prev2 = 1.0;
    let mut prev1 = x;
    for k in 2..=degree {
        let kf = f64::from(k);
        let curr = ((2.0 * kf - 1.0) * x * prev1 - (kf - 1.0) * prev2) / kf;
        prev2 = prev1;
        prev1 = curr;
    }
    prev1
}

fn factorial_f64(n: usize) -> f64 {
    let mut acc = 1.0;
    for k in 2..=n {
        acc *= k as f64;
    }
    acc
}

pub fn spherical_harmonic_order_weights(
    order: u8,
    weighting: HoaDecoderWeighting,
) -> Result<Vec<f64>, HoaNfcDecodeError> {
    let _ = hoa_channel_count(order)?;
    let n = usize::from(order);
    let mut weights = Vec::with_capacity(n + 1);
    match weighting {
        HoaDecoderWeighting::Basic => {
            for _ in 0..=n {
                weights.push(1.0);
            }
        }
        HoaDecoderWeighting::MaxRe => {
            let angle_rad = (MAX_RE_DEG_CONST / (n as f64 + MAX_RE_OFFSET_CONST)).to_radians();
            let x = angle_rad.cos();
            for m in 0..=order {
                weights.push(legendre_p(m, x));
            }
        }
        HoaDecoderWeighting::InPhase => {
            let base = factorial_f64(n) * factorial_f64(n + 1);
            for m in 0..=n {
                let denom = factorial_f64(n - m) * factorial_f64(n + m + 1);
                weights.push(base / denom);
            }
        }
    }
    Ok(weights)
}

pub fn nfc_section_for_degree(
    degree: u8,
    order: u8,
    sample_rate_hz: f64,
    speaker_radius_m: f64,
    source_distance_m: Option<f64>,
    speed_of_sound_mps: f64,
) -> Result<HoaNfcSectionSpec, HoaNfcDecodeError> {
    if degree > order {
        return Err(HoaNfcDecodeError::InvalidDegreeForOrder { degree, order });
    }
    if degree == 0 {
        return Ok(HoaNfcSectionSpec {
            order_degree: 0,
            corner_freq_hz: 0.0,
            b_coeffs: [1.0, 0.0, 0.0],
            a_coeffs: [1.0, 0.0, 0.0],
            low_freq_gain_db: 0.0,
        });
    }
    let m = f64::from(degree);
    let base_corner_hz = (m * speed_of_sound_mps) / (2.0 * PI * speaker_radius_m);
    let k = 2.0 * sample_rate_hz;
    let w_speaker = 2.0 * PI * base_corner_hz;
    let a0 = k + w_speaker;
    let a1 = w_speaker - k;

    let (b0, b1, gain_ratio) = match source_distance_m {
        Some(dist_m) => {
            let source_corner_hz = (m * speed_of_sound_mps) / (2.0 * PI * dist_m);
            let w_source = 2.0 * PI * source_corner_hz;
            (k + w_source, w_source - k, w_source / w_speaker)
        }
        None => (k, -k, 1.0),
    };

    let b_coeffs = [b0 / a0, b1 / a0, 0.0];
    let a_coeffs = [1.0, a1 / a0, 0.0];
    let low_freq_gain_db = if gain_ratio > 0.0 {
        20.0 * gain_ratio.log10()
    } else {
        0.0
    };

    if b_coeffs.iter().any(|v| !v.is_finite())
        || a_coeffs.iter().any(|v| !v.is_finite())
        || !base_corner_hz.is_finite()
        || !low_freq_gain_db.is_finite()
    {
        return Err(HoaNfcDecodeError::NonFiniteSectionCoeff {
            order_degree: degree,
        });
    }

    Ok(HoaNfcSectionSpec {
        order_degree: degree,
        corner_freq_hz: base_corner_hz,
        b_coeffs,
        a_coeffs,
        low_freq_gain_db,
    })
}

pub fn validate_nfc_filter_spec(
    spec: &HoaNfcFilterSpec,
) -> Result<HoaNfcReport, HoaNfcDecodeError> {
    let channel_count = validate_order_and_normalization(spec.order, spec.normalization)?;
    if !spec.sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&spec.sample_rate_hz)
    {
        return Err(HoaNfcDecodeError::InvalidSampleRate {
            value: spec.sample_rate_hz,
        });
    }
    if !spec.speaker_radius_m.is_finite()
        || !(MIN_SPEAKER_RADIUS_M..=MAX_SPEAKER_RADIUS_M).contains(&spec.speaker_radius_m)
    {
        return Err(HoaNfcDecodeError::InvalidSpeakerRadius {
            value: spec.speaker_radius_m,
        });
    }
    if let Some(dist) = spec.source_distance_m
        && (!dist.is_finite() || dist <= 0.0 || dist > MAX_SOURCE_DISTANCE_M)
    {
        return Err(HoaNfcDecodeError::InvalidSourceDistance { value: dist });
    }
    if !spec.speed_of_sound_mps.is_finite()
        || !(MIN_SPEED_OF_SOUND_MPS..=MAX_SPEED_OF_SOUND_MPS).contains(&spec.speed_of_sound_mps)
    {
        return Err(HoaNfcDecodeError::InvalidSpeedOfSound {
            value: spec.speed_of_sound_mps,
        });
    }
    if !spec.max_bass_boost_db.is_finite()
        || !(0.0..=MAX_BASS_BOOST_CAP_DB).contains(&spec.max_bass_boost_db)
    {
        return Err(HoaNfcDecodeError::InvalidMaxBassBoost {
            value: spec.max_bass_boost_db,
        });
    }
    let nyquist_hz = spec.sample_rate_hz * 0.5;
    if !spec.cutoff_min_hz.is_finite()
        || !spec.cutoff_max_hz.is_finite()
        || spec.cutoff_min_hz <= 0.0
        || spec.cutoff_max_hz <= spec.cutoff_min_hz
        || spec.cutoff_max_hz > nyquist_hz * NYQUIST_CUTOFF_RATIO
    {
        return Err(HoaNfcDecodeError::InvalidCutoffRange {
            min_hz: spec.cutoff_min_hz,
            max_hz: spec.cutoff_max_hz,
            nyquist_hz,
        });
    }

    let angular_cutoff_base_hz = spec.speed_of_sound_mps / (2.0 * PI * spec.speaker_radius_m);
    let mut sections = Vec::with_capacity(usize::from(spec.order));
    for degree in 1..=spec.order {
        let section = nfc_section_for_degree(
            degree,
            spec.order,
            spec.sample_rate_hz,
            spec.speaker_radius_m,
            spec.source_distance_m,
            spec.speed_of_sound_mps,
        )?;
        if section.corner_freq_hz < spec.cutoff_min_hz
            || section.corner_freq_hz > spec.cutoff_max_hz
        {
            return Err(HoaNfcDecodeError::InvalidCutoffRange {
                min_hz: spec.cutoff_min_hz,
                max_hz: spec.cutoff_max_hz,
                nyquist_hz,
            });
        }
        if section.low_freq_gain_db > spec.max_bass_boost_db {
            return Err(HoaNfcDecodeError::NfcGainExceedsLimit {
                order_degree: degree,
                gain_db: section.low_freq_gain_db,
                limit_db: spec.max_bass_boost_db,
            });
        }
        sections.push(section);
    }

    Ok(HoaNfcReport {
        order: spec.order,
        channel_count,
        nyquist_hz,
        angular_cutoff_base_hz,
        sections,
    })
}

pub fn evaluate_nfc_section_magnitude_db(
    section: &HoaNfcSectionSpec,
    freq_hz: f64,
    sample_rate_hz: f64,
) -> Result<f64, HoaNfcDecodeError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(HoaNfcDecodeError::InvalidSampleRate {
            value: sample_rate_hz,
        });
    }
    let nyquist_hz = sample_rate_hz * 0.5;
    if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz > nyquist_hz {
        return Err(HoaNfcDecodeError::InvalidEvaluationFrequency {
            freq_hz,
            nyquist_hz,
        });
    }
    if section.b_coeffs.iter().any(|v| !v.is_finite())
        || section.a_coeffs.iter().any(|v| !v.is_finite())
    {
        return Err(HoaNfcDecodeError::NonFiniteSectionCoeff {
            order_degree: section.order_degree,
        });
    }
    let omega = 2.0 * PI * freq_hz / sample_rate_hz;
    let c1 = omega.cos();
    let s1 = -omega.sin();
    let c2 = (2.0 * omega).cos();
    let s2 = -(2.0 * omega).sin();

    let num_re = section.b_coeffs[0] + section.b_coeffs[1] * c1 + section.b_coeffs[2] * c2;
    let num_im = section.b_coeffs[1] * s1 + section.b_coeffs[2] * s2;
    let den_re = section.a_coeffs[0] + section.a_coeffs[1] * c1 + section.a_coeffs[2] * c2;
    let den_im = section.a_coeffs[1] * s1 + section.a_coeffs[2] * s2;

    let num_sq = num_re * num_re + num_im * num_im;
    let den_sq = den_re * den_re + den_im * den_im;
    if den_sq <= MIN_ROW_ENERGY {
        return Err(HoaNfcDecodeError::NonFiniteSectionCoeff {
            order_degree: section.order_degree,
        });
    }
    let mag_sq = num_sq / den_sq;
    if mag_sq <= MIN_ROW_ENERGY {
        return Ok(-120.0);
    }
    Ok(10.0 * mag_sq.log10())
}

pub fn apply_order_weighting_to_matrix(
    matrix: &[f64],
    order: u8,
    speaker_count: usize,
    weighting: HoaDecoderWeighting,
) -> Result<Vec<f64>, HoaNfcDecodeError> {
    let channel_count = hoa_channel_count(order)?;
    if speaker_count < channel_count {
        return Err(HoaNfcDecodeError::InvalidSpeakerCount {
            speaker_count,
            required_min: channel_count,
        });
    }
    let expected = speaker_count * channel_count;
    if matrix.len() != expected {
        return Err(HoaNfcDecodeError::MatrixSizeMismatch {
            expected,
            actual: matrix.len(),
        });
    }
    let order_gains = spherical_harmonic_order_weights(order, weighting)?;
    let mut out = vec![0.0; expected];
    for row in 0..speaker_count {
        for col in 0..channel_count {
            let deg = (col as f64).sqrt().floor() as usize;
            let idx = row * channel_count + col;
            let val = matrix[idx];
            if !val.is_finite() {
                return Err(HoaNfcDecodeError::NonFiniteMatrixValue { row, col });
            }
            out[idx] = val * order_gains[deg];
        }
    }
    Ok(out)
}

pub fn validate_decode_matrix(
    spec: &HoaDecodeMatrixSpec,
) -> Result<HoaDecodeMatrixReport, HoaNfcDecodeError> {
    let channel_count = validate_order_and_normalization(spec.order, spec.normalization)?;
    if spec.speaker_count < channel_count {
        return Err(HoaNfcDecodeError::InvalidSpeakerCount {
            speaker_count: spec.speaker_count,
            required_min: channel_count,
        });
    }
    if !spec.max_row_energy_spread_db.is_finite() || spec.max_row_energy_spread_db < 0.0 {
        return Err(HoaNfcDecodeError::InvalidEnergySpreadLimit {
            value: spec.max_row_energy_spread_db,
        });
    }
    if !spec.max_ortho_residual.is_finite() || spec.max_ortho_residual < 0.0 {
        return Err(HoaNfcDecodeError::InvalidOrthoResidualLimit {
            value: spec.max_ortho_residual,
        });
    }
    if !spec.max_gain_abs.is_finite() || spec.max_gain_abs <= 0.0 {
        return Err(HoaNfcDecodeError::InvalidGainLimit {
            value: spec.max_gain_abs,
        });
    }
    let expected = spec.speaker_count * channel_count;
    if spec.row_major_weights.len() != expected {
        return Err(HoaNfcDecodeError::MatrixSizeMismatch {
            expected,
            actual: spec.row_major_weights.len(),
        });
    }

    let mut min_energy = f64::INFINITY;
    let mut max_energy = 0.0_f64;
    let mut omni_sum = 0.0_f64;

    for row in 0..spec.speaker_count {
        let mut energy = 0.0_f64;
        for col in 0..channel_count {
            let val = spec.row_major_weights[row * channel_count + col];
            if !val.is_finite() {
                return Err(HoaNfcDecodeError::NonFiniteMatrixValue { row, col });
            }
            if val.abs() > spec.max_gain_abs {
                return Err(HoaNfcDecodeError::MatrixGainExceedsLimit {
                    row,
                    col,
                    value: val.abs(),
                    limit: spec.max_gain_abs,
                });
            }
            energy += val * val;
            if col == 0 {
                omni_sum += val;
            }
        }
        if energy <= MIN_ROW_ENERGY {
            return Err(HoaNfcDecodeError::RowEnergyTooLow { row, energy });
        }
        if energy < min_energy {
            min_energy = energy;
        }
        if energy > max_energy {
            max_energy = energy;
        }
    }

    let row_energy_spread_db = 10.0 * (max_energy / min_energy).log10();
    if row_energy_spread_db > spec.max_row_energy_spread_db {
        return Err(HoaNfcDecodeError::RowEnergySpreadExceeded {
            spread_db: row_energy_spread_db,
            limit_db: spec.max_row_energy_spread_db,
        });
    }

    let order_gains = spherical_harmonic_order_weights(spec.order, spec.weighting)?;
    let mut target_diag = vec![0.0_f64; channel_count];
    for (col, slot) in target_diag.iter_mut().enumerate() {
        let deg = (col as f64).sqrt().floor() as usize;
        let g = order_gains[deg];
        *slot = g * g;
    }

    let mut max_residual = 0.0_f64;
    for i in 0..channel_count {
        for j in i..channel_count {
            let mut dot = 0.0_f64;
            for row in 0..spec.speaker_count {
                let a = spec.row_major_weights[row * channel_count + i];
                let b = spec.row_major_weights[row * channel_count + j];
                dot += a * b;
            }
            let target = if i == j { target_diag[i] } else { 0.0 };
            let err = (dot - target).abs();
            if err > max_residual {
                max_residual = err;
            }
        }
    }

    if max_residual > spec.max_ortho_residual {
        return Err(HoaNfcDecodeError::OrthoResidualExceeded {
            residual: max_residual,
            limit: spec.max_ortho_residual,
        });
    }

    Ok(HoaDecodeMatrixReport {
        order: spec.order,
        channel_count,
        speaker_count: spec.speaker_count,
        min_speaker_energy: min_energy,
        max_speaker_energy: max_energy,
        row_energy_spread_db,
        omni_gain_mean: omni_sum / (spec.speaker_count as f64),
        ortho_residual: max_residual,
        order_gains,
    })
}

pub fn build_harmonic_orthonormal_decode_matrix(
    order: u8,
    speaker_count: usize,
    weighting: HoaDecoderWeighting,
    normalization: HoaNormalization,
) -> Result<HoaDecodeMatrixSpec, HoaNfcDecodeError> {
    let channel_count = validate_order_and_normalization(order, normalization)?;
    if speaker_count < channel_count {
        return Err(HoaNfcDecodeError::InvalidSpeakerCount {
            speaker_count,
            required_min: channel_count,
        });
    }
    let order_gains = spherical_harmonic_order_weights(order, weighting)?;
    let mut raw = vec![0.0_f64; speaker_count * channel_count];
    let inv_sqrt_s = 1.0 / (speaker_count as f64).sqrt();
    let inv_sqrt_half_s = (2.0 / (speaker_count as f64)).sqrt();
    for row in 0..speaker_count {
        for col in 0..channel_count {
            let val = if col == 0 {
                inv_sqrt_s
            } else {
                let harmonic = (col + 1) / 2;
                let angle = (2.0 * PI * ((harmonic * row) as f64)) / (speaker_count as f64);
                if col % 2 == 1 {
                    angle.cos() * inv_sqrt_half_s
                } else {
                    angle.sin() * inv_sqrt_half_s
                }
            };
            let deg = (col as f64).sqrt().floor() as usize;
            raw[row * channel_count + col] = val * order_gains[deg];
        }
    }
    Ok(HoaDecodeMatrixSpec {
        order,
        speaker_count,
        weighting,
        normalization,
        row_major_weights: raw,
        max_row_energy_spread_db: 6.0,
        max_ortho_residual: 1.0e-6,
        max_gain_abs: 2.0,
    })
}

#[cfg(test)]
mod tests;
