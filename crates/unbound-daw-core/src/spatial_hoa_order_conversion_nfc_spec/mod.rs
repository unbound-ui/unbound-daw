use std::collections::BTreeMap;
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const MAX_HOA_ORDER: u8 = 7;
const MAX_FUMA_ORDER: u8 = 3;
const MAX_FUMA_CHANNELS: usize = 16;
const DENORMAL_THRESHOLD: f64 = 1.0e-20;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MIN_SPEED_OF_SOUND: f64 = 200.0;
const MAX_SPEED_OF_SOUND: f64 = 500.0;
const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 384_000.0;
const MAX_POLE_RADIUS: f64 = 1.0 - 1.0e-12;

const FUMA_TO_ACN_MAP: [usize; MAX_FUMA_CHANNELS] =
    [0, 3, 1, 2, 6, 7, 5, 8, 4, 12, 13, 11, 14, 10, 15, 9];

const ACN_TO_FUMA_MAP: [usize; MAX_FUMA_CHANNELS] =
    [0, 2, 3, 1, 8, 6, 4, 5, 7, 15, 13, 11, 9, 10, 12, 14];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HoaNormalization {
    Sn3d,
    N3d,
    FuMa,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OrderConversionMode {
    Truncate,
    ZeroPad,
    EnergyCompensated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AmbisonicsOrder(u8);

impl AmbisonicsOrder {
    pub fn new(order: u8) -> Result<Self, HoaSpecError> {
        if order > MAX_HOA_ORDER {
            return Err(HoaSpecError::UnsupportedOrder {
                order,
                max_order: MAX_HOA_ORDER,
            });
        }
        Ok(Self(order))
    }

    pub fn get(self) -> u8 {
        self.0
    }

    pub fn channel_count(self) -> usize {
        let n = usize::from(self.0) + 1;
        n * n
    }

    pub fn from_channel_count(count: usize) -> Result<Self, HoaSpecError> {
        if count == 0 {
            return Err(HoaSpecError::InvalidChannelCount { count });
        }
        let root = isqrt_usize(count);
        if root * root != count || root == 0 {
            return Err(HoaSpecError::InvalidChannelCount { count });
        }
        let order_usize = root - 1;
        let order =
            u8::try_from(order_usize).map_err(|_| HoaSpecError::InvalidChannelCount { count })?;
        Self::new(order)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DegreeOrder {
    pub degree: u8,
    pub order: i8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HoaSpecError {
    UnsupportedOrder { order: u8, max_order: u8 },
    FuMaOrderOutOfRange { order: u8 },
    InvalidChannelCount { count: usize },
    InvalidAcnIndex { acn: usize, max_channels: usize },
    InvalidDegreeOrder { degree: u8, order: i8 },
    NonFiniteValue { field: &'static str },
    InvalidSpeedOfSound { value: String },
    InvalidSampleRate { value: String },
    InvalidRadius { field: &'static str },
    InvalidMaxBoostDb { value: String },
    InvalidMinDistance { value: String },
    InvalidFrequency { value: String },
    MissingDegreeSection { degree: u8 },
    UnstableFilterPole { degree: u8, pole_radius: String },
}

impl HoaSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::UnsupportedOrder { .. } => "球谐阶数超出支持范围（允许 0 到 7 阶）",
            Self::FuMaOrderOutOfRange { .. } => "FuMa 归一化格式仅支持 0 到 3 阶",
            Self::InvalidChannelCount { .. } => {
                "Ambisonics 通道数必须为 (N+1)^2 且 N 在 0 到 7 之间"
            }
            Self::InvalidAcnIndex { .. } => "ACN 通道索引超出当前阶数上限",
            Self::InvalidDegreeOrder { .. } => {
                "球谐分量阶数与次数不合法（需满足 -l <= m <= l 且 l <= 7）"
            }
            Self::NonFiniteValue { .. } => "输入数值包含非有限值（NaN 或无穷大）",
            Self::InvalidSpeedOfSound { .. } => "声速参数超出合理范围（允许 200 到 500 m/s）",
            Self::InvalidSampleRate { .. } => "采样率超出支持范围（允许 8000 到 384000 Hz）",
            Self::InvalidRadius { .. } => "半径或声源距离必须为有限正数",
            Self::InvalidMaxBoostDb { .. } => "最大低频提升上限必须为非负有限数值",
            Self::InvalidMinDistance { .. } => {
                "最小正则化距离必须为有限正数且不超过扬声器阵列半径上限"
            }
            Self::InvalidFrequency { .. } => "频率参数必须为有限正数且小于奈奎斯特频率",
            Self::MissingDegreeSection { .. } => "近场补偿滤波器组中缺少指定阶数的系数",
            Self::UnstableFilterPole { .. } => "近场补偿离散滤波器极点超出单位圆，稳定性校验失败",
        }
    }
}

impl fmt::Display for HoaSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for HoaSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct OrderConversionReport {
    pub input_order: u8,
    pub output_order: u8,
    pub input_channels: usize,
    pub output_channels: usize,
    pub mode: OrderConversionMode,
    pub scalar_gain: f64,
    pub energy_before: f64,
    pub energy_after: f64,
    pub energy_ratio: f64,
    pub channels: Vec<f64>,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NfcModelParams {
    pub max_order: u8,
    pub sample_rate_hz: f64,
    pub speed_of_sound_mps: f64,
    pub speaker_radius_m: f64,
    pub source_distance_m: f64,
    pub min_distance_m: f64,
    pub max_boost_db: f64,
    pub plane_wave_source: bool,
}

impl NfcModelParams {
    pub fn validate(&self) -> Result<(), HoaSpecError> {
        let _ = AmbisonicsOrder::new(self.max_order)?;
        ensure_finite(self.sample_rate_hz, "sample_rate_hz")?;
        if self.sample_rate_hz < MIN_SAMPLE_RATE || self.sample_rate_hz > MAX_SAMPLE_RATE {
            return Err(HoaSpecError::InvalidSampleRate {
                value: format!("{:.2}", self.sample_rate_hz),
            });
        }
        ensure_finite(self.speed_of_sound_mps, "speed_of_sound_mps")?;
        if self.speed_of_sound_mps < MIN_SPEED_OF_SOUND
            || self.speed_of_sound_mps > MAX_SPEED_OF_SOUND
        {
            return Err(HoaSpecError::InvalidSpeedOfSound {
                value: format!("{:.2}", self.speed_of_sound_mps),
            });
        }
        ensure_finite(self.speaker_radius_m, "speaker_radius_m")?;
        if self.speaker_radius_m <= 0.0 {
            return Err(HoaSpecError::InvalidRadius {
                field: "speaker_radius_m",
            });
        }
        ensure_finite(self.min_distance_m, "min_distance_m")?;
        if self.min_distance_m <= 0.0 {
            return Err(HoaSpecError::InvalidMinDistance {
                value: format!("{:.4}", self.min_distance_m),
            });
        }
        if !self.plane_wave_source {
            ensure_finite(self.source_distance_m, "source_distance_m")?;
            if self.source_distance_m <= 0.0 {
                return Err(HoaSpecError::InvalidRadius {
                    field: "source_distance_m",
                });
            }
        }
        ensure_finite(self.max_boost_db, "max_boost_db")?;
        if self.max_boost_db < 0.0 {
            return Err(HoaSpecError::InvalidMaxBoostDb {
                value: format!("{:.2}", self.max_boost_db),
            });
        }
        Ok(())
    }

    pub fn effective_source_distance_m(&self) -> f64 {
        if self.plane_wave_source {
            return f64::INFINITY;
        }
        let max_gain = 10.0_f64.powf(self.max_boost_db / 20.0);
        let gain_clamped_min = if max_gain > 0.0 {
            self.speaker_radius_m / max_gain
        } else {
            self.speaker_radius_m
        };
        self.source_distance_m
            .max(self.min_distance_m)
            .max(gain_clamped_min)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FirstOrderSection {
    pub b0: f64,
    pub b1: f64,
    pub a1: f64,
}

impl FirstOrderSection {
    pub fn magnitude_response(self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let num_re = self.b0 + self.b1 * cos_w;
        let num_im = -self.b1 * sin_w;
        let den_re = 1.0 + self.a1 * cos_w;
        let den_im = -self.a1 * sin_w;
        let num_mag = (num_re * num_re + num_im * num_im).sqrt();
        let den_mag = (den_re * den_re + den_im * den_im).sqrt();
        if den_mag == 0.0 {
            0.0
        } else {
            flush_denormal(num_mag / den_mag)
        }
    }

    pub fn max_pole_radius(self) -> f64 {
        self.a1.abs()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SecondOrderSection {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl SecondOrderSection {
    pub fn magnitude_response(self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let cos1 = omega.cos();
        let sin1 = omega.sin();
        let cos2 = (2.0 * omega).cos();
        let sin2 = (2.0 * omega).sin();
        let num_re = self.b0 + self.b1 * cos1 + self.b2 * cos2;
        let num_im = -self.b1 * sin1 - self.b2 * sin2;
        let den_re = 1.0 + self.a1 * cos1 + self.a2 * cos2;
        let den_im = -self.a1 * sin1 - self.a2 * sin2;
        let num_mag = (num_re * num_re + num_im * num_im).sqrt();
        let den_mag = (den_re * den_re + den_im * den_im).sqrt();
        if den_mag == 0.0 {
            0.0
        } else {
            flush_denormal(num_mag / den_mag)
        }
    }

    pub fn max_pole_radius(self) -> f64 {
        let disc = self.a1 * self.a1 - 4.0 * self.a2;
        if disc >= 0.0 {
            let root = disc.sqrt();
            let p1 = 0.5 * (-self.a1 + root);
            let p2 = 0.5 * (-self.a1 - root);
            p1.abs().max(p2.abs())
        } else {
            self.a2.abs().sqrt()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NfcSection {
    FirstOrder(FirstOrderSection),
    SecondOrder(SecondOrderSection),
}

impl NfcSection {
    pub fn magnitude_response(self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        match self {
            Self::FirstOrder(sec) => sec.magnitude_response(freq_hz, sample_rate_hz),
            Self::SecondOrder(sec) => sec.magnitude_response(freq_hz, sample_rate_hz),
        }
    }

    pub fn max_pole_radius(self) -> f64 {
        match self {
            Self::FirstOrder(sec) => sec.max_pole_radius(),
            Self::SecondOrder(sec) => sec.max_pole_radius(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NfcDegreePlan {
    pub degree: u8,
    pub transition_freq_hz: f64,
    pub sections: Vec<NfcSection>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NfcFilterBankPlan {
    pub params: NfcModelParams,
    pub effective_source_distance_m: f64,
    pub degree_plans: BTreeMap<u8, NfcDegreePlan>,
    pub digest_fnv1a64: u64,
}

impl NfcFilterBankPlan {
    pub fn magnitude_response(&self, degree: u8, freq_hz: f64) -> Result<f64, HoaSpecError> {
        ensure_finite(freq_hz, "freq_hz")?;
        let nyquist = 0.5 * self.params.sample_rate_hz;
        if freq_hz <= 0.0 || freq_hz >= nyquist {
            return Err(HoaSpecError::InvalidFrequency {
                value: format!("{:.2}", freq_hz),
            });
        }
        let plan = self
            .degree_plans
            .get(&degree)
            .ok_or(HoaSpecError::MissingDegreeSection { degree })?;
        let mut gain = 1.0;
        for sec in &plan.sections {
            gain *= sec.magnitude_response(freq_hz, self.params.sample_rate_hz);
        }
        Ok(flush_denormal(gain))
    }

    pub fn magnitude_db(&self, degree: u8, freq_hz: f64) -> Result<f64, HoaSpecError> {
        let mag = self.magnitude_response(degree, freq_hz)?;
        if mag <= 0.0 {
            return Ok(f64::NEG_INFINITY);
        }
        Ok(20.0 * mag.log10())
    }

    pub fn verify_stability(&self) -> Result<(), HoaSpecError> {
        for (degree, plan) in &self.degree_plans {
            for sec in &plan.sections {
                let radius = sec.max_pole_radius();
                if !radius.is_finite() || radius >= MAX_POLE_RADIUS {
                    return Err(HoaSpecError::UnstableFilterPole {
                        degree: *degree,
                        pole_radius: format!("{:.9}", radius),
                    });
                }
            }
        }
        Ok(())
    }
}

pub fn flush_denormal(value: f64) -> f64 {
    if value == 0.0 || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

pub fn acn_to_degree_order(acn: usize) -> Result<DegreeOrder, HoaSpecError> {
    let max_channels = (usize::from(MAX_HOA_ORDER) + 1) * (usize::from(MAX_HOA_ORDER) + 1);
    if acn >= max_channels {
        return Err(HoaSpecError::InvalidAcnIndex { acn, max_channels });
    }
    let degree_usize = isqrt_usize(acn);
    let order_isize = isize::try_from(acn)
        .map_err(|_| HoaSpecError::InvalidAcnIndex { acn, max_channels })?
        - isize::try_from(degree_usize * degree_usize + degree_usize)
            .map_err(|_| HoaSpecError::InvalidAcnIndex { acn, max_channels })?;
    let degree = u8::try_from(degree_usize)
        .map_err(|_| HoaSpecError::InvalidAcnIndex { acn, max_channels })?;
    let order = i8::try_from(order_isize)
        .map_err(|_| HoaSpecError::InvalidAcnIndex { acn, max_channels })?;
    Ok(DegreeOrder { degree, order })
}

pub fn degree_order_to_acn(degree: u8, order: i8) -> Result<usize, HoaSpecError> {
    let deg_i =
        i8::try_from(degree).map_err(|_| HoaSpecError::InvalidDegreeOrder { degree, order })?;
    if degree > MAX_HOA_ORDER || order < -deg_i || order > deg_i {
        return Err(HoaSpecError::InvalidDegreeOrder { degree, order });
    }
    let d = usize::from(degree);
    let base = d * d + d;
    if order >= 0 {
        Ok(base + usize::from(order.unsigned_abs()))
    } else {
        Ok(base - usize::from(order.unsigned_abs()))
    }
}

pub fn order_channel_range(degree: u8) -> Result<(usize, usize), HoaSpecError> {
    let _ = AmbisonicsOrder::new(degree)?;
    let d = usize::from(degree);
    let start = d * d;
    let end = (d + 1) * (d + 1);
    Ok((start, end))
}

pub fn acn_to_fuma_index(acn: usize) -> Result<usize, HoaSpecError> {
    ACN_TO_FUMA_MAP
        .get(acn)
        .copied()
        .ok_or_else(|| HoaSpecError::FuMaOrderOutOfRange {
            order: match u8::try_from(isqrt_usize(acn)) {
                Ok(v) => v,
                Err(_) => u8::MAX,
            },
        })
}

pub fn fuma_to_acn_index(fuma: usize) -> Result<usize, HoaSpecError> {
    FUMA_TO_ACN_MAP
        .get(fuma)
        .copied()
        .ok_or_else(|| HoaSpecError::FuMaOrderOutOfRange {
            order: match u8::try_from(isqrt_usize(fuma)) {
                Ok(v) => v,
                Err(_) => u8::MAX,
            },
        })
}

pub fn fuma_to_sn3d_gain(degree: u8, order: i8) -> Result<f64, HoaSpecError> {
    let _ = degree_order_to_acn(degree, order)?;
    if degree > MAX_FUMA_ORDER {
        return Err(HoaSpecError::FuMaOrderOutOfRange { order: degree });
    }
    let abs_m = order.unsigned_abs();
    let gain = match (degree, abs_m) {
        (0, 0) => 2.0_f64.sqrt(),
        (1, 0) | (1, 1) => 1.0,
        (2, 0) => 1.0,
        (2, 1) | (2, 2) => (3.0_f64).sqrt() / 2.0,
        (3, 0) => 1.0,
        (3, 1) => (32.0_f64 / 45.0).sqrt(),
        (3, 2) => (5.0_f64).sqrt() / 3.0,
        (3, 3) => (5.0_f64 / 8.0).sqrt(),
        _ => return Err(HoaSpecError::InvalidDegreeOrder { degree, order }),
    };
    Ok(gain)
}

pub fn conversion_factor(
    from: HoaNormalization,
    to: HoaNormalization,
    degree: u8,
    order: i8,
) -> Result<f64, HoaSpecError> {
    let _ = degree_order_to_acn(degree, order)?;
    if (from == HoaNormalization::FuMa || to == HoaNormalization::FuMa) && degree > MAX_FUMA_ORDER {
        return Err(HoaSpecError::FuMaOrderOutOfRange { order: degree });
    }
    if from == to {
        return Ok(1.0);
    }
    let to_sn3d = match from {
        HoaNormalization::Sn3d => 1.0,
        HoaNormalization::N3d => 1.0 / ((2 * u32::from(degree) + 1) as f64).sqrt(),
        HoaNormalization::FuMa => fuma_to_sn3d_gain(degree, order)?,
    };
    let from_sn3d = match to {
        HoaNormalization::Sn3d => 1.0,
        HoaNormalization::N3d => ((2 * u32::from(degree) + 1) as f64).sqrt(),
        HoaNormalization::FuMa => 1.0 / fuma_to_sn3d_gain(degree, order)?,
    };
    Ok(to_sn3d * from_sn3d)
}

pub fn convert_channel_vector(
    from: HoaNormalization,
    to: HoaNormalization,
    input: &[f64],
) -> Result<Vec<f64>, HoaSpecError> {
    let order = AmbisonicsOrder::from_channel_count(input.len())?;
    if (from == HoaNormalization::FuMa || to == HoaNormalization::FuMa)
        && order.get() > MAX_FUMA_ORDER
    {
        return Err(HoaSpecError::FuMaOrderOutOfRange { order: order.get() });
    }
    for value in input {
        ensure_finite(*value, "channel_sample")?;
    }
    let mut sn3d = vec![0.0_f64; input.len()];
    if from == HoaNormalization::FuMa {
        for (fuma_idx, value) in input.iter().enumerate() {
            let acn_idx = fuma_to_acn_index(fuma_idx)?;
            let deg_ord = acn_to_degree_order(acn_idx)?;
            let gain =
                conversion_factor(from, HoaNormalization::Sn3d, deg_ord.degree, deg_ord.order)?;
            sn3d[acn_idx] = flush_denormal(*value * gain);
        }
    } else {
        for (acn_idx, value) in input.iter().enumerate() {
            let deg_ord = acn_to_degree_order(acn_idx)?;
            let gain =
                conversion_factor(from, HoaNormalization::Sn3d, deg_ord.degree, deg_ord.order)?;
            sn3d[acn_idx] = flush_denormal(*value * gain);
        }
    }
    let mut output = vec![0.0_f64; input.len()];
    if to == HoaNormalization::FuMa {
        for (acn_idx, value) in sn3d.iter().enumerate() {
            let fuma_idx = acn_to_fuma_index(acn_idx)?;
            let deg_ord = acn_to_degree_order(acn_idx)?;
            let gain =
                conversion_factor(HoaNormalization::Sn3d, to, deg_ord.degree, deg_ord.order)?;
            output[fuma_idx] = flush_denormal(*value * gain);
        }
    } else {
        for (acn_idx, value) in sn3d.iter().enumerate() {
            let deg_ord = acn_to_degree_order(acn_idx)?;
            let gain =
                conversion_factor(HoaNormalization::Sn3d, to, deg_ord.degree, deg_ord.order)?;
            output[acn_idx] = flush_denormal(*value * gain);
        }
    }
    Ok(output)
}

pub fn convert_order(
    input: &[f64],
    target_order: u8,
    mode: OrderConversionMode,
) -> Result<OrderConversionReport, HoaSpecError> {
    let in_order = AmbisonicsOrder::from_channel_count(input.len())?;
    let out_order = AmbisonicsOrder::new(target_order)?;
    for value in input {
        ensure_finite(*value, "channel_sample")?;
    }
    let in_ch = in_order.channel_count();
    let out_ch = out_order.channel_count();
    let copy_len = in_ch.min(out_ch);
    let mut energy_before = 0.0_f64;
    for value in input {
        energy_before += value * value;
    }
    let mut channels = vec![0.0_f64; out_ch];
    let mut retained_energy = 0.0_f64;
    for idx in 0..copy_len {
        let val = flush_denormal(input[idx]);
        channels[idx] = val;
        retained_energy += val * val;
    }
    let scalar_gain = match mode {
        OrderConversionMode::Truncate | OrderConversionMode::ZeroPad => 1.0,
        OrderConversionMode::EnergyCompensated => {
            if retained_energy > 0.0 && energy_before > 0.0 {
                (energy_before / retained_energy).sqrt()
            } else {
                1.0
            }
        }
    };
    if (scalar_gain - 1.0).abs() > 0.0 {
        for val in &mut channels[..copy_len] {
            *val = flush_denormal(*val * scalar_gain);
        }
    }
    let mut energy_after = 0.0_f64;
    for val in &channels {
        energy_after += val * val;
    }
    let energy_ratio = if energy_before > 0.0 {
        flush_denormal(energy_after / energy_before)
    } else {
        1.0
    };
    let digest_fnv1a64 = hash_order_report(in_order.get(), out_order.get(), mode, &channels);
    Ok(OrderConversionReport {
        input_order: in_order.get(),
        output_order: out_order.get(),
        input_channels: in_ch,
        output_channels: out_ch,
        mode,
        scalar_gain: flush_denormal(scalar_gain),
        energy_before: flush_denormal(energy_before),
        energy_after: flush_denormal(energy_after),
        energy_ratio,
        channels,
        digest_fnv1a64,
    })
}

pub fn transition_frequency_hz(
    degree: u8,
    radius_m: f64,
    speed_of_sound_mps: f64,
) -> Result<f64, HoaSpecError> {
    let _ = AmbisonicsOrder::new(degree)?;
    ensure_finite(radius_m, "radius_m")?;
    if radius_m <= 0.0 {
        return Err(HoaSpecError::InvalidRadius { field: "radius_m" });
    }
    ensure_finite(speed_of_sound_mps, "speed_of_sound_mps")?;
    if speed_of_sound_mps < MIN_SPEED_OF_SOUND || speed_of_sound_mps > MAX_SPEED_OF_SOUND {
        return Err(HoaSpecError::InvalidSpeedOfSound {
            value: format!("{:.2}", speed_of_sound_mps),
        });
    }
    if degree == 0 {
        return Ok(0.0);
    }
    Ok(f64::from(degree) * speed_of_sound_mps / (2.0 * PI * radius_m))
}

pub fn build_nfc_filter_bank(params: NfcModelParams) -> Result<NfcFilterBankPlan, HoaSpecError> {
    params.validate()?;
    let eff_src = params.effective_source_distance_m();
    let omega_p_scale = params.speed_of_sound_mps / params.speaker_radius_m;
    let omega_z_scale = if params.plane_wave_source {
        0.0
    } else {
        params.speed_of_sound_mps / eff_src
    };
    let mut degree_plans = BTreeMap::new();
    for degree in 0..=params.max_order {
        let transition_freq_hz =
            transition_frequency_hz(degree, params.speaker_radius_m, params.speed_of_sound_mps)?;
        let sections =
            design_degree_sections(degree, omega_z_scale, omega_p_scale, params.sample_rate_hz)?;
        degree_plans.insert(
            degree,
            NfcDegreePlan {
                degree,
                transition_freq_hz,
                sections,
            },
        );
    }
    let digest_fnv1a64 = hash_nfc_plan(&params, eff_src, &degree_plans);
    let plan = NfcFilterBankPlan {
        params,
        effective_source_distance_m: eff_src,
        degree_plans,
        digest_fnv1a64,
    };
    plan.verify_stability()?;
    Ok(plan)
}

fn design_degree_sections(
    degree: u8,
    omega_z_scale: f64,
    omega_p_scale: f64,
    sample_rate_hz: f64,
) -> Result<Vec<NfcSection>, HoaSpecError> {
    let mut sections = Vec::new();
    let k_s = 2.0 * sample_rate_hz;
    let (real_root, complex_pairs) = hankel_roots_for_degree(degree)?;
    if let Some(alpha) = real_root {
        let wp = alpha * omega_p_scale;
        let wz = alpha * omega_z_scale;
        let a0 = k_s + wp;
        let b0 = flush_denormal((k_s + wz) / a0);
        let b1 = flush_denormal((-k_s + wz) / a0);
        let a1 = flush_denormal((-k_s + wp) / a0);
        sections.push(NfcSection::FirstOrder(FirstOrderSection { b0, b1, a1 }));
    }
    for (re, im) in complex_pairs {
        let abs_sq = re * re + im * im;
        let two_re = 2.0 * re;
        let c1_p = two_re * omega_p_scale;
        let c0_p = abs_sq * omega_p_scale * omega_p_scale;
        let c1_z = two_re * omega_z_scale;
        let c0_z = abs_sq * omega_z_scale * omega_z_scale;
        let ks2 = k_s * k_s;
        let a0 = ks2 + c1_p * k_s + c0_p;
        let b0 = flush_denormal((ks2 + c1_z * k_s + c0_z) / a0);
        let b1 = flush_denormal((2.0 * (c0_z - ks2)) / a0);
        let b2 = flush_denormal((ks2 - c1_z * k_s + c0_z) / a0);
        let a1 = flush_denormal((2.0 * (c0_p - ks2)) / a0);
        let a2 = flush_denormal((ks2 - c1_p * k_s + c0_p) / a0);
        sections.push(NfcSection::SecondOrder(SecondOrderSection {
            b0,
            b1,
            b2,
            a1,
            a2,
        }));
    }
    Ok(sections)
}

fn hankel_roots_for_degree(
    degree: u8,
) -> Result<(Option<f64>, &'static [(f64, f64)]), HoaSpecError> {
    match degree {
        0 => Ok((None, &[])),
        1 => Ok((Some(1.0), &[])),
        2 => Ok((None, &[(1.5, 0.866_025_403_784_438_6)])),
        3 => Ok((
            Some(2.322_185_354_626_085),
            &[(1.838_907_322_686_957, 1.754_380_959_783_722)],
        )),
        4 => Ok((
            None,
            &[
                (2.896_210_602_820_362, 0.867_234_128_934_504),
                (2.103_789_397_179_638, 2.657_418_041_856_752),
            ],
        )),
        5 => Ok((
            Some(3.646_738_595_329_659),
            &[
                (3.351_956_399_153_79, 1.742_661_416_182_93),
                (2.324_674_303_181_38, 3.571_022_920_337_93),
            ],
        )),
        6 => Ok((
            None,
            &[
                (4.248_359_395_909_48, 0.867_509_673_231_30),
                (3.735_708_356_325_84, 2.626_272_311_447_04),
                (2.515_932_247_764_69, 4.492_672_953_653_93),
            ],
        )),
        7 => Ok((
            Some(4.971_786_858_542_25),
            &[
                (4.758_290_528_093_62, 1.739_286_061_139_11),
                (4.070_139_163_651_86, 3.517_174_047_710_18),
                (2.685_676_878_983_40, 5.420_694_130_740_44),
            ],
        )),
        _ => Err(HoaSpecError::UnsupportedOrder {
            order: degree,
            max_order: MAX_HOA_ORDER,
        }),
    }
}

fn ensure_finite(value: f64, field: &'static str) -> Result<(), HoaSpecError> {
    if !value.is_finite() {
        return Err(HoaSpecError::NonFiniteValue { field });
    }
    Ok(())
}

fn isqrt_usize(n: usize) -> usize {
    let mut x = n;
    let mut y = x.saturating_add(1) / 2;
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

fn fnv_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_update_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv_update(hash, &normalized.to_le_bytes())
}

fn hash_order_report(
    in_order: u8,
    out_order: u8,
    mode: OrderConversionMode,
    channels: &[f64],
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    h = fnv_update(h, &[in_order, out_order]);
    let mode_tag = match mode {
        OrderConversionMode::Truncate => 0_u8,
        OrderConversionMode::ZeroPad => 1_u8,
        OrderConversionMode::EnergyCompensated => 2_u8,
    };
    h = fnv_update(h, &[mode_tag]);
    for val in channels {
        h = fnv_update_f64(h, *val);
    }
    h
}

fn hash_nfc_plan(
    params: &NfcModelParams,
    effective_source_distance_m: f64,
    degree_plans: &BTreeMap<u8, NfcDegreePlan>,
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    h = fnv_update(h, &[params.max_order, u8::from(params.plane_wave_source)]);
    h = fnv_update_f64(h, params.sample_rate_hz);
    h = fnv_update_f64(h, params.speed_of_sound_mps);
    h = fnv_update_f64(h, params.speaker_radius_m);
    h = fnv_update_f64(h, effective_source_distance_m);
    h = fnv_update_f64(h, params.min_distance_m);
    h = fnv_update_f64(h, params.max_boost_db);
    for (degree, plan) in degree_plans {
        h = fnv_update(h, &[*degree]);
        h = fnv_update_f64(h, plan.transition_freq_hz);
        for sec in &plan.sections {
            match sec {
                NfcSection::FirstOrder(s) => {
                    h = fnv_update(h, &[1]);
                    h = fnv_update_f64(h, s.b0);
                    h = fnv_update_f64(h, s.b1);
                    h = fnv_update_f64(h, s.a1);
                }
                NfcSection::SecondOrder(s) => {
                    h = fnv_update(h, &[2]);
                    h = fnv_update_f64(h, s.b0);
                    h = fnv_update_f64(h, s.b1);
                    h = fnv_update_f64(h, s.b2);
                    h = fnv_update_f64(h, s.a1);
                    h = fnv_update_f64(h, s.a2);
                }
            }
        }
    }
    h
}

#[cfg(test)]
mod tests;
