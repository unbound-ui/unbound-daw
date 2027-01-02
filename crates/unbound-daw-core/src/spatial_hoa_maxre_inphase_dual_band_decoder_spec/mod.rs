use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

fn sanitize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn require_finite(value: f64, field: &'static str) -> Result<f64, DecoderSpecError> {
    if !value.is_finite() {
        return Err(DecoderSpecError::NonFiniteParameter { field });
    }
    Ok(sanitize_zero(value))
}

fn factorial_u128(n: u32) -> u128 {
    let mut acc: u128 = 1;
    let mut k: u32 = 2;
    while k <= n {
        acc = acc.saturating_mul(k as u128);
        k += 1;
    }
    acc
}

fn legendre_p(order: u8, x: f64) -> f64 {
    if order == 0 {
        return 1.0;
    }
    if order == 1 {
        return x;
    }
    let mut p_prev = 1.0;
    let mut p_curr = x;
    let mut n: u8 = 2;
    while n <= order {
        let nf = n as f64;
        let next = ((2.0 * nf - 1.0) * x * p_curr - (nf - 1.0) * p_prev) / nf;
        p_prev = p_curr;
        p_curr = next;
        n += 1;
    }
    sanitize_zero(p_curr)
}

fn associated_legendre_p(degree: u8, abs_m: u8, x: f64) -> f64 {
    let mut pmm = 1.0;
    if abs_m > 0 {
        let somx2 = (1.0 - x * x).max(0.0).sqrt();
        let mut fact = 1.0;
        let mut i: u8 = 1;
        while i <= abs_m {
            pmm *= fact * somx2;
            fact += 2.0;
            i += 1;
        }
    }
    if degree == abs_m {
        return sanitize_zero(pmm);
    }
    let mut pmmp1 = x * (2.0 * abs_m as f64 + 1.0) * pmm;
    if degree == abs_m + 1 {
        return sanitize_zero(pmmp1);
    }
    let mut pll = 0.0;
    let mut ll = abs_m + 2;
    while ll <= degree {
        let llf = ll as f64;
        let mf = abs_m as f64;
        pll = ((2.0 * llf - 1.0) * x * pmmp1 - (llf + mf - 1.0) * pmm) / (llf - mf);
        pmm = pmmp1;
        pmmp1 = pll;
        ll += 1;
    }
    sanitize_zero(pll)
}

fn sn3d_norm_factor(degree: u8, abs_m: u8) -> f64 {
    let delta = if abs_m == 0 { 1.0 } else { 2.0 };
    let num = factorial_u128(u32::from(degree.saturating_sub(abs_m))) as f64;
    let den = factorial_u128(u32::from(degree.saturating_add(abs_m))) as f64;
    if den <= 0.0 {
        return 0.0;
    }
    (delta * (num / den)).sqrt()
}

fn n3d_norm_factor(degree: u8, abs_m: u8) -> f64 {
    sn3d_norm_factor(degree, abs_m) * (2.0 * degree as f64 + 1.0).sqrt()
}

fn eval_real_sh(degree: u8, m: i8, az_rad: f64, el_rad: f64, norm: HoaNormalization) -> f64 {
    let abs_m = m.unsigned_abs();
    let sin_el = el_rad.sin().clamp(-1.0, 1.0);
    let p = associated_legendre_p(degree, abs_m, sin_el);
    let norm_scale = match norm {
        HoaNormalization::Sn3d | HoaNormalization::FuMa => sn3d_norm_factor(degree, abs_m),
        HoaNormalization::N3d => n3d_norm_factor(degree, abs_m),
    };
    let trig = if m > 0 {
        (abs_m as f64 * az_rad).cos()
    } else if m < 0 {
        (abs_m as f64 * az_rad).sin()
    } else {
        1.0
    };
    sanitize_zero(norm_scale * p * trig)
}

fn acn_index(degree: u8, m: i8) -> usize {
    let n = i32::from(degree);
    (n * n + n + i32::from(m)) as usize
}

fn channel_count_for_order(order: u8) -> usize {
    let n = usize::from(order) + 1;
    n * n
}

fn max_re_theta_rad(order: u8) -> f64 {
    137.9_f64.to_radians() / (order as f64 + 1.51)
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    let prime: u64 = 0x0000_0100_0000_01b3;
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(prime);
    }
}

fn fnv1a_update_f64(hash: &mut u64, value: f64) {
    let clean = sanitize_zero(value);
    fnv1a_update(hash, &clean.to_le_bytes());
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HoaNormalization {
    Sn3d,
    N3d,
    FuMa,
}

impl HoaNormalization {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sn3d => "SN3D（施密特半归一化）",
            Self::N3d => "N3D（全三维正交归一化）",
            Self::FuMa => "FuMa（传统高阶兼容归一化）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WeightingMode {
    Basic,
    MaxRe,
    InPhase,
}

impl WeightingMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Basic => "基础全通（Basic）",
            Self::MaxRe => "最大能量矢量（Max-rE）",
            Self::InPhase => "同相无反相（In-Phase）",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum BandWeightProfile {
    Preset(WeightingMode),
    Custom(Vec<f64>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossoverSlope {
    LinkwitzRiley2,
    LinkwitzRiley4,
    LinkwitzRiley8,
}

impl CrossoverSlope {
    pub fn db_per_octave(self) -> u16 {
        match self {
            Self::LinkwitzRiley2 => 12,
            Self::LinkwitzRiley4 => 24,
            Self::LinkwitzRiley8 => 48,
        }
    }

    pub fn filter_order(self) -> u8 {
        match self {
            Self::LinkwitzRiley2 => 2,
            Self::LinkwitzRiley4 => 4,
            Self::LinkwitzRiley8 => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GainNormalizationMode {
    None,
    GlobalEnergy,
    PreserveFrontOnAxis,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecoderSpecError {
    OrderOutOfRange {
        order: u8,
        min_order: u8,
        max_order: u8,
    },
    FuMaOrderUnsupported {
        order: u8,
    },
    InsufficientSpeakers {
        speaker_count: usize,
        min_required: usize,
    },
    TooManySpeakers {
        speaker_count: usize,
        max_allowed: usize,
    },
    DuplicateSpeakerId {
        speaker_id: u16,
    },
    EmptySpeakerLayout,
    ElevationOutOfRange {
        speaker_id: u16,
    },
    InvalidCrossoverFrequency {
        freq_hz: i64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    CrossoverAboveNyquist {
        freq_hz: i64,
        nyquist_hz: i64,
    },
    CustomWeightLengthMismatch {
        actual: usize,
        needed: usize,
    },
    CustomWeightOutOfRange {
        degree: u8,
    },
    NonFiniteParameter {
        field: &'static str,
    },
    FrequencyNotPositive {
        field: &'static str,
    },
    EmptySpeakerLabel {
        speaker_id: u16,
    },
}

impl DecoderSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::OrderOutOfRange { .. } => "高阶声场阶数超出允许范围（仅支持 1 至 7 阶）",
            Self::FuMaOrderUnsupported { .. } => "FuMa 归一化仅支持 1 至 3 阶声场配置",
            Self::InsufficientSpeakers { .. } => "扬声器数量不足以支撑当前阶数的稳定解码",
            Self::TooManySpeakers { .. } => "扬声器数量超出解码矩阵上限（最多 64 只）",
            Self::DuplicateSpeakerId { .. } => "扬声器编号重复，请保证每个通道编号唯一",
            Self::EmptySpeakerLayout => "扬声器布局为空，至少需要配置立体声或环绕扬声器",
            Self::ElevationOutOfRange { .. } => "扬声器仰角超出合法区间 [-90°, 90°]",
            Self::InvalidCrossoverFrequency { .. } => {
                "双频段分频频率不在有效范围 [80 Hz, 12000 Hz]"
            }
            Self::InvalidSampleRate { .. } => "采样率非法，必须为 44100 Hz 至 192000 Hz",
            Self::CrossoverAboveNyquist { .. } => "分频频率必须严格低于采样率奈奎斯特频率的 90%",
            Self::CustomWeightLengthMismatch { .. } => "自定义阶数权重长度与 (阶数 + 1) 不一致",
            Self::CustomWeightOutOfRange { .. } => "自定义阶数权重超出合法区间 [0.0, 4.0]",
            Self::NonFiniteParameter { .. } => "参数包含非法数值（NaN 或无穷大）",
            Self::FrequencyNotPositive { .. } => "输入频率必须为严格正数",
            Self::EmptySpeakerLabel { .. } => "扬声器名称标签不能为空",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerDirection {
    pub speaker_id: u16,
    pub label: String,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub gain_trim: f64,
}

impl SpeakerDirection {
    pub fn new(
        speaker_id: u16,
        label: impl Into<String>,
        azimuth_deg: f64,
        elevation_deg: f64,
    ) -> Result<Self, DecoderSpecError> {
        let label_text = label.into();
        if label_text.trim().is_empty() {
            return Err(DecoderSpecError::EmptySpeakerLabel { speaker_id });
        }
        let az = require_finite(azimuth_deg, "azimuth_deg")?;
        let el = require_finite(elevation_deg, "elevation_deg")?;
        if !(-90.0..=90.0).contains(&el) {
            return Err(DecoderSpecError::ElevationOutOfRange { speaker_id });
        }
        let normalized_az = ((az + 180.0).rem_euclid(360.0)) - 180.0;
        Ok(Self {
            speaker_id,
            label: label_text,
            azimuth_deg: sanitize_zero(normalized_az),
            elevation_deg: sanitize_zero(el),
            gain_trim: 1.0,
        })
    }

    pub fn with_gain_trim(mut self, gain_trim: f64) -> Result<Self, DecoderSpecError> {
        let trim = require_finite(gain_trim, "gain_trim")?;
        if !(0.0..=4.0).contains(&trim) {
            return Err(DecoderSpecError::CustomWeightOutOfRange { degree: 0 });
        }
        self.gain_trim = trim;
        Ok(self)
    }

    pub fn unit_cartesian(&self) -> [f64; 3] {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let cos_el = el.cos();
        let x = sanitize_zero(-az.sin() * cos_el);
        let y = sanitize_zero(az.cos() * cos_el);
        let z = sanitize_zero(el.sin());
        [x, y, z]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DualBandCrossoverSpec {
    pub crossover_hz: f64,
    pub sample_rate_hz: u32,
    pub slope: CrossoverSlope,
    pub phase_coherent_sum: bool,
}

impl DualBandCrossoverSpec {
    pub fn new(
        crossover_hz: f64,
        sample_rate_hz: u32,
        slope: CrossoverSlope,
    ) -> Result<Self, DecoderSpecError> {
        if !(44_100..=192_000).contains(&sample_rate_hz) {
            return Err(DecoderSpecError::InvalidSampleRate { sample_rate_hz });
        }
        let fc = require_finite(crossover_hz, "crossover_hz")?;
        if !(80.0..=12_000.0).contains(&fc) {
            return Err(DecoderSpecError::InvalidCrossoverFrequency {
                freq_hz: fc.round() as i64,
            });
        }
        let nyquist = sample_rate_hz as f64 * 0.5;
        if fc >= nyquist * 0.9 {
            return Err(DecoderSpecError::CrossoverAboveNyquist {
                freq_hz: fc.round() as i64,
                nyquist_hz: nyquist.round() as i64,
            });
        }
        Ok(Self {
            crossover_hz: fc,
            sample_rate_hz,
            slope,
            phase_coherent_sum: true,
        })
    }

    pub fn recommended_hz_for_order(order: u8) -> Result<f64, DecoderSpecError> {
        validate_order(order)?;
        let speed_of_sound = 343.0_f64;
        let head_radius = 0.0875_f64;
        let raw_hz = (order as f64 * speed_of_sound) / (2.0 * PI * head_radius);
        Ok(sanitize_zero(raw_hz.clamp(250.0, 4_000.0)))
    }

    pub fn band_energy_split(&self, freq_hz: f64) -> Result<(f64, f64), DecoderSpecError> {
        let f = require_finite(freq_hz, "freq_hz")?;
        if f <= 0.0 {
            return Err(DecoderSpecError::FrequencyNotPositive { field: "freq_hz" });
        }
        let ratio = f / self.crossover_hz;
        let exp = i32::from(self.slope.filter_order());
        let r_pow = ratio.powi(exp);
        if !r_pow.is_finite() {
            return Ok((0.0, 1.0));
        }
        let denom = 1.0 + r_pow;
        let low = sanitize_zero(1.0 / denom);
        let high = sanitize_zero(r_pow / denom);
        Ok((low, high))
    }

    pub fn band_amplitude_split(&self, freq_hz: f64) -> Result<(f64, f64), DecoderSpecError> {
        let (low_e, high_e) = self.band_energy_split(freq_hz)?;
        if self.phase_coherent_sum {
            Ok((sanitize_zero(low_e.sqrt()), sanitize_zero(high_e.sqrt())))
        } else {
            Ok((low_e, high_e))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecoderBandMetrics {
    pub energy_gain: f64,
    pub re_magnitude: f64,
    pub rv_magnitude: f64,
    pub max_abs_coeff: f64,
    pub front_energy_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DualBandDecoderSpec {
    pub order: u8,
    pub normalization: HoaNormalization,
    pub crossover: DualBandCrossoverSpec,
    pub low_band_profile: BandWeightProfile,
    pub high_band_profile: BandWeightProfile,
    pub gain_normalization: GainNormalizationMode,
    pub speakers: BTreeMap<u16, SpeakerDirection>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DualBandDecoderMatrix {
    pub order: u8,
    pub channel_count: usize,
    pub speaker_order: Vec<u16>,
    pub normalization: HoaNormalization,
    pub crossover_hz: f64,
    pub low_band_weights: BTreeMap<u8, f64>,
    pub high_band_weights: BTreeMap<u8, f64>,
    pub low_matrix: Vec<f64>,
    pub high_matrix: Vec<f64>,
    pub low_metrics: DecoderBandMetrics,
    pub high_metrics: DecoderBandMetrics,
}

impl DualBandDecoderMatrix {
    pub fn speaker_count(&self) -> usize {
        self.speaker_order.len()
    }

    pub fn low_coeff(&self, speaker_row: usize, acn: usize) -> Option<f64> {
        if speaker_row >= self.speaker_count() || acn >= self.channel_count {
            return None;
        }
        self.low_matrix
            .get(speaker_row * self.channel_count + acn)
            .copied()
    }

    pub fn high_coeff(&self, speaker_row: usize, acn: usize) -> Option<f64> {
        if speaker_row >= self.speaker_count() || acn >= self.channel_count {
            return None;
        }
        self.high_matrix
            .get(speaker_row * self.channel_count + acn)
            .copied()
    }

    pub fn blended_degree_weights(
        &self,
        crossover: &DualBandCrossoverSpec,
        freq_hz: f64,
    ) -> Result<BTreeMap<u8, f64>, DecoderSpecError> {
        let (w_low, w_high) = crossover.band_amplitude_split(freq_hz)?;
        let mut blended = BTreeMap::new();
        let mut n: u8 = 0;
        while n <= self.order {
            let gl = self.low_band_weights.get(&n).copied().unwrap_or(0.0);
            let gh = self.high_band_weights.get(&n).copied().unwrap_or(0.0);
            blended.insert(n, sanitize_zero(w_low * gl + w_high * gh));
            n += 1;
        }
        Ok(blended)
    }

    pub fn blended_matrix_at_freq(
        &self,
        crossover: &DualBandCrossoverSpec,
        freq_hz: f64,
    ) -> Result<Vec<f64>, DecoderSpecError> {
        let (w_low, w_high) = crossover.band_amplitude_split(freq_hz)?;
        let mut out = Vec::with_capacity(self.low_matrix.len());
        let total = self.low_matrix.len().min(self.high_matrix.len());
        let mut idx: usize = 0;
        while idx < total {
            let v = w_low * self.low_matrix[idx] + w_high * self.high_matrix[idx];
            out.push(sanitize_zero(v));
            idx += 1;
        }
        Ok(out)
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        fnv1a_update(&mut hash, &[self.order]);
        fnv1a_update(&mut hash, &(self.channel_count as u64).to_le_bytes());
        let norm_tag: u8 = match self.normalization {
            HoaNormalization::Sn3d => 1,
            HoaNormalization::N3d => 2,
            HoaNormalization::FuMa => 3,
        };
        fnv1a_update(&mut hash, &[norm_tag]);
        fnv1a_update_f64(&mut hash, self.crossover_hz);
        for speaker_id in &self.speaker_order {
            fnv1a_update(&mut hash, &speaker_id.to_le_bytes());
        }
        for (degree, value) in &self.low_band_weights {
            fnv1a_update(&mut hash, &[*degree]);
            fnv1a_update_f64(&mut hash, *value);
        }
        for (degree, value) in &self.high_band_weights {
            fnv1a_update(&mut hash, &[*degree]);
            fnv1a_update_f64(&mut hash, *value);
        }
        for value in &self.low_matrix {
            fnv1a_update_f64(&mut hash, *value);
        }
        for value in &self.high_matrix {
            fnv1a_update_f64(&mut hash, *value);
        }
        hash
    }
}

pub fn validate_order(order: u8) -> Result<(), DecoderSpecError> {
    if !(1..=7).contains(&order) {
        return Err(DecoderSpecError::OrderOutOfRange {
            order,
            min_order: 1,
            max_order: 7,
        });
    }
    Ok(())
}

pub fn compute_degree_weights(
    order: u8,
    mode: WeightingMode,
) -> Result<BTreeMap<u8, f64>, DecoderSpecError> {
    validate_order(order)?;
    let mut weights = BTreeMap::new();
    match mode {
        WeightingMode::Basic => {
            let mut n: u8 = 0;
            while n <= order {
                weights.insert(n, 1.0);
                n += 1;
            }
        }
        WeightingMode::MaxRe => {
            let x = max_re_theta_rad(order).cos();
            let mut n: u8 = 0;
            while n <= order {
                let w = legendre_p(n, x).max(0.0);
                weights.insert(n, sanitize_zero(w));
                n += 1;
            }
        }
        WeightingMode::InPhase => {
            let n_fact = factorial_u128(u32::from(order));
            let num = n_fact.saturating_mul(n_fact) as f64;
            let mut n: u8 = 0;
            while n <= order {
                let d1 = factorial_u128(u32::from(order.saturating_sub(n))) as f64;
                let d2 = factorial_u128(u32::from(order.saturating_add(n))) as f64;
                let w = if d1 > 0.0 && d2 > 0.0 {
                    num / (d1 * d2)
                } else {
                    0.0
                };
                weights.insert(n, sanitize_zero(w));
                n += 1;
            }
        }
    }
    Ok(weights)
}

fn resolve_profile_weights(
    order: u8,
    profile: &BandWeightProfile,
) -> Result<BTreeMap<u8, f64>, DecoderSpecError> {
    validate_order(order)?;
    match profile {
        BandWeightProfile::Preset(mode) => compute_degree_weights(order, *mode),
        BandWeightProfile::Custom(values) => {
            let needed = usize::from(order) + 1;
            if values.len() != needed {
                return Err(DecoderSpecError::CustomWeightLengthMismatch {
                    actual: values.len(),
                    needed,
                });
            }
            let mut map = BTreeMap::new();
            let mut n: u8 = 0;
            while usize::from(n) < needed {
                let v = require_finite(values[usize::from(n)], "custom_weight")?;
                if !(0.0..=4.0).contains(&v) {
                    return Err(DecoderSpecError::CustomWeightOutOfRange { degree: n });
                }
                map.insert(n, v);
                n += 1;
            }
            Ok(map)
        }
    }
}

pub fn estimate_re_from_weights(order: u8, weights: &BTreeMap<u8, f64>) -> f64 {
    let mut num = 0.0;
    let mut den = 0.0;
    let mut n: u8 = 0;
    while n <= order {
        let gn = weights.get(&n).copied().unwrap_or(0.0);
        let gn_next = if n < order {
            weights.get(&(n + 1)).copied().unwrap_or(0.0)
        } else {
            0.0
        };
        let deg_factor = 2.0 * n as f64 + 1.0;
        den += deg_factor * gn * gn;
        if n < order {
            num += 2.0 * (n as f64 + 1.0) * gn * gn_next;
        }
        n += 1;
    }
    if den <= 1e-18 {
        return 0.0;
    }
    sanitize_zero((num / den).clamp(0.0, 1.0))
}

pub fn estimate_rv_from_weights(order: u8, weights: &BTreeMap<u8, f64>) -> f64 {
    if order == 0 {
        return 0.0;
    }
    let g0 = weights.get(&0).copied().unwrap_or(0.0);
    let g1 = weights.get(&1).copied().unwrap_or(0.0);
    if g0.abs() <= 1e-18 {
        return 0.0;
    }
    sanitize_zero((g1 / g0).clamp(0.0, 1.0))
}

fn build_band_matrix(
    order: u8,
    normalization: HoaNormalization,
    speakers: &[&SpeakerDirection],
    degree_weights: &BTreeMap<u8, f64>,
    gain_norm: GainNormalizationMode,
) -> (Vec<f64>, DecoderBandMetrics) {
    let channel_count = channel_count_for_order(order);
    let speaker_count = speakers.len();
    let inv_speakers = if speaker_count > 0 {
        1.0 / speaker_count as f64
    } else {
        0.0
    };
    let mut matrix = vec![0.0_f64; speaker_count * channel_count];

    for (row, spk) in speakers.iter().enumerate() {
        let az_rad = spk.azimuth_deg.to_radians();
        let el_rad = spk.elevation_deg.to_radians();
        let row_offset = row * channel_count;
        let mut n: u8 = 0;
        while n <= order {
            let gn = degree_weights.get(&n).copied().unwrap_or(0.0);
            let mut m: i8 = -(n as i8);
            while m <= n as i8 {
                let acn = acn_index(n, m);
                let y = eval_real_sh(n, m, az_rad, el_rad, normalization);
                let coeff = sanitize_zero(inv_speakers * spk.gain_trim * gn * y);
                matrix[row_offset + acn] = coeff;
                m += 1;
            }
            n += 1;
        }
    }

    let scale = match gain_norm {
        GainNormalizationMode::None => 1.0,
        GainNormalizationMode::GlobalEnergy => {
            let energy: f64 = matrix.iter().map(|v| v * v).sum();
            if energy > 1e-18 {
                (1.0 / energy).sqrt()
            } else {
                1.0
            }
        }
        GainNormalizationMode::PreserveFrontOnAxis => {
            let mut front_sum = 0.0;
            for (row, spk) in speakers.iter().enumerate() {
                let az_rad = spk.azimuth_deg.to_radians();
                let el_rad = spk.elevation_deg.to_radians();
                let row_offset = row * channel_count;
                let mut dot = 0.0;
                let mut n: u8 = 0;
                while n <= order {
                    let mut m: i8 = -(n as i8);
                    while m <= n as i8 {
                        let acn = acn_index(n, m);
                        let front_sh = eval_real_sh(n, m, 0.0, 0.0, normalization);
                        dot += matrix[row_offset + acn] * front_sh;
                        m += 1;
                    }
                    n += 1;
                }
                let cos_front = az_rad.cos() * el_rad.cos();
                front_sum += dot * cos_front.max(0.0);
            }
            if front_sum.abs() > 1e-12 {
                1.0 / front_sum
            } else {
                1.0
            }
        }
    };

    if (scale - 1.0).abs() > 0.0 {
        for v in &mut matrix {
            *v = sanitize_zero(*v * scale);
        }
    }

    let energy_gain = sanitize_zero(matrix.iter().map(|v| v * v).sum::<f64>());
    let max_abs_coeff = sanitize_zero(matrix.iter().map(|v| v.abs()).fold(0.0_f64, f64::max));

    let mut total_front_energy = 0.0;
    let mut total_all_energy = 0.0;
    for (row, spk) in speakers.iter().enumerate() {
        let row_offset = row * channel_count;
        let mut resp = 0.0;
        let mut n: u8 = 0;
        while n <= order {
            let mut m: i8 = -(n as i8);
            while m <= n as i8 {
                let acn = acn_index(n, m);
                let front_sh = eval_real_sh(n, m, 0.0, 0.0, normalization);
                resp += matrix[row_offset + acn] * front_sh;
                m += 1;
            }
            n += 1;
        }
        let e = resp * resp;
        total_all_energy += e;
        if spk.azimuth_deg.abs() <= 90.0 {
            total_front_energy += e;
        }
    }
    let front_energy_ratio = if total_all_energy > 1e-18 {
        sanitize_zero((total_front_energy / total_all_energy).clamp(0.0, 1.0))
    } else {
        0.0
    };

    let metrics = DecoderBandMetrics {
        energy_gain,
        re_magnitude: estimate_re_from_weights(order, degree_weights),
        rv_magnitude: estimate_rv_from_weights(order, degree_weights),
        max_abs_coeff,
        front_energy_ratio,
    };
    (matrix, metrics)
}

pub fn build_dual_band_decoder_matrix(
    spec: &DualBandDecoderSpec,
) -> Result<DualBandDecoderMatrix, DecoderSpecError> {
    validate_order(spec.order)?;
    if spec.normalization == HoaNormalization::FuMa && spec.order > 3 {
        return Err(DecoderSpecError::FuMaOrderUnsupported { order: spec.order });
    }
    if spec.speakers.is_empty() {
        return Err(DecoderSpecError::EmptySpeakerLayout);
    }
    if spec.speakers.len() > 64 {
        return Err(DecoderSpecError::TooManySpeakers {
            speaker_count: spec.speakers.len(),
            max_allowed: 64,
        });
    }
    let min_required = 2;
    if spec.speakers.len() < min_required {
        return Err(DecoderSpecError::InsufficientSpeakers {
            speaker_count: spec.speakers.len(),
            min_required,
        });
    }

    let mut seen = BTreeSet::new();
    let mut ordered_speakers = Vec::with_capacity(spec.speakers.len());
    let mut speaker_order = Vec::with_capacity(spec.speakers.len());
    for (id, spk) in &spec.speakers {
        if *id != spk.speaker_id || !seen.insert(*id) {
            return Err(DecoderSpecError::DuplicateSpeakerId {
                speaker_id: spk.speaker_id,
            });
        }
        if !(-90.0..=90.0).contains(&spk.elevation_deg) {
            return Err(DecoderSpecError::ElevationOutOfRange {
                speaker_id: spk.speaker_id,
            });
        }
        ordered_speakers.push(spk);
        speaker_order.push(*id);
    }

    let low_band_weights = resolve_profile_weights(spec.order, &spec.low_band_profile)?;
    let high_band_weights = resolve_profile_weights(spec.order, &spec.high_band_profile)?;

    let (low_matrix, low_metrics) = build_band_matrix(
        spec.order,
        spec.normalization,
        &ordered_speakers,
        &low_band_weights,
        spec.gain_normalization,
    );
    let (high_matrix, high_metrics) = build_band_matrix(
        spec.order,
        spec.normalization,
        &ordered_speakers,
        &high_band_weights,
        spec.gain_normalization,
    );

    Ok(DualBandDecoderMatrix {
        order: spec.order,
        channel_count: channel_count_for_order(spec.order),
        speaker_order,
        normalization: spec.normalization,
        crossover_hz: spec.crossover.crossover_hz,
        low_band_weights,
        high_band_weights,
        low_matrix,
        high_matrix,
        low_metrics,
        high_metrics,
    })
}

pub fn preset_atmos_714_speakers() -> Result<BTreeMap<u16, SpeakerDirection>, DecoderSpecError> {
    let defs: [(u16, &str, f64, f64); 11] = [
        (1, "左主", 30.0, 0.0),
        (2, "右主", -30.0, 0.0),
        (3, "中置", 0.0, 0.0),
        (4, "左环绕", 100.0, 0.0),
        (5, "右环绕", -100.0, 0.0),
        (6, "左后环绕", 140.0, 0.0),
        (7, "右后环绕", -140.0, 0.0),
        (8, "左前顶", 45.0, 45.0),
        (9, "右前顶", -45.0, 45.0),
        (10, "左后顶", 135.0, 45.0),
        (11, "右后顶", -135.0, 45.0),
    ];
    let mut map = BTreeMap::new();
    for (id, label, az, el) in defs {
        map.insert(id, SpeakerDirection::new(id, label, az, el)?);
    }
    Ok(map)
}

pub fn preset_atmos_916_speakers() -> Result<BTreeMap<u16, SpeakerDirection>, DecoderSpecError> {
    let mut map = preset_atmos_714_speakers()?;
    let extras: [(u16, &str, f64, f64); 4] = [
        (12, "左宽", 60.0, 0.0),
        (13, "右宽", -60.0, 0.0),
        (14, "左中顶", 90.0, 45.0),
        (15, "右中顶", -90.0, 45.0),
    ];
    for (id, label, az, el) in extras {
        map.insert(id, SpeakerDirection::new(id, label, az, el)?);
    }
    Ok(map)
}

pub fn preset_cube_8_speakers() -> Result<BTreeMap<u16, SpeakerDirection>, DecoderSpecError> {
    let defs: [(u16, &str, f64, f64); 8] = [
        (1, "前左下", 45.0, -35.264),
        (2, "前右下", -45.0, -35.264),
        (3, "后左下", 135.0, -35.264),
        (4, "后右下", -135.0, -35.264),
        (5, "前左上", 45.0, 35.264),
        (6, "前右上", -45.0, 35.264),
        (7, "后左上", 135.0, 35.264),
        (8, "后右上", -135.0, 35.264),
    ];
    let mut map = BTreeMap::new();
    for (id, label, az, el) in defs {
        map.insert(id, SpeakerDirection::new(id, label, az, el)?);
    }
    Ok(map)
}

#[cfg(test)]
mod tests;
