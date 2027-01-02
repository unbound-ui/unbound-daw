use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

const MAX_NFC_ORDER: u8 = 7;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_SPEED_OF_SOUND_MPS: f64 = 250.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 400.0;
const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const MIN_RADIUS_M: f64 = 0.05;
const MAX_RADIUS_M: f64 = 1_000.0;
const MAX_BASS_BOOST_DB: f64 = 36.0;
const DENORMAL_FLOOR: f64 = 1.0e-20;
const ROOT_MAX_ITERATIONS: usize = 400;
const ROOT_TOLERANCE: f64 = 1.0e-11;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum NfcHoaSpecError {
    InvalidOrder {
        order: u8,
        max_order: u8,
    },
    NonFiniteParameter {
        field: &'static str,
    },
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidSpeedOfSound {
        speed_of_sound_mps: f64,
    },
    InvalidDistance {
        field: &'static str,
        value_m: f64,
    },
    InvalidChannelIndex {
        order: u8,
        channel_index: usize,
        max_channels: usize,
    },
    InvalidBassBoostLimitDb {
        limit_db: f64,
    },
    UnstableSection {
        order: u8,
        section_index: usize,
    },
    RootSolverDidNotConverge {
        order: u8,
    },
    InvalidProfileId {
        profile_id: String,
    },
    ProfileNotFound {
        profile_id: String,
    },
}

impl NfcHoaSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidOrder { .. } => "Ambisonics 阶数超出支持范围（0 至 7 阶）",
            Self::NonFiniteParameter { .. } => "参数包含非法数值（NaN 或无穷大）",
            Self::InvalidSampleRate { .. } => {
                "采样率必须为有限正数且处于 8000 至 384000 赫兹范围内"
            }
            Self::InvalidSpeedOfSound { .. } => "声速必须为有限正数且处于 250 至 400 米每秒范围内",
            Self::InvalidDistance { .. } => "声源或参考球面距离必须位于 0.05 至 1000 米范围内",
            Self::InvalidChannelIndex { .. } => "ACN 声道索引超出当前阶数允许的通道总数",
            Self::InvalidBassBoostLimitDb { .. } => "低频增益上限必须为有限非负数且不超过 36 分贝",
            Self::UnstableSection { .. } => "生成的近场补偿滤波器节不满足稳定性判据",
            Self::RootSolverDidNotConverge { .. } => "反向贝塞尔多项式求根未能在限定迭代次数内收敛",
            Self::InvalidProfileId { .. } => "近场补偿配置标识不能为空且只能包含合法字符",
            Self::ProfileNotFound { .. } => "未找到指定的近场补偿配置",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComplexF64 {
    pub re: f64,
    pub im: f64,
}

impl ComplexF64 {
    pub fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    pub fn from_real(re: f64) -> Self {
        Self { re, im: 0.0 }
    }

    pub fn add(self, other: Self) -> Self {
        Self {
            re: self.re + other.re,
            im: self.im + other.im,
        }
    }

    pub fn sub(self, other: Self) -> Self {
        Self {
            re: self.re - other.re,
            im: self.im - other.im,
        }
    }

    pub fn mul(self, other: Self) -> Self {
        Self {
            re: self.re * other.re - self.im * other.im,
            im: self.re * other.im + self.im * other.re,
        }
    }

    pub fn div(self, other: Self) -> Self {
        let denom = other.re * other.re + other.im * other.im;
        if denom == 0.0 || !denom.is_finite() {
            return Self::new(0.0, 0.0);
        }
        Self {
            re: (self.re * other.re + self.im * other.im) / denom,
            im: (self.im * other.re - self.re * other.im) / denom,
        }
    }

    pub fn abs_sq(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }

    pub fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NfcFilterMode {
    DualRadiusCompensation,
    EncodingOnly,
    DecodingOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NfcNormalization {
    Sn3d,
    N3d,
    Fuma,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NfcHoaConfig {
    pub order: u8,
    pub sample_rate_hz: f64,
    pub speed_of_sound_mps: f64,
    pub source_radius_m: f64,
    pub reference_radius_m: f64,
    pub mode: NfcFilterMode,
    pub normalization: NfcNormalization,
    pub max_bass_boost_db: f64,
}

impl NfcHoaConfig {
    pub fn default_dual_radius(order: u8, sample_rate_hz: f64) -> Self {
        Self {
            order,
            sample_rate_hz,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            source_radius_m: 1.0,
            reference_radius_m: 2.0,
            mode: NfcFilterMode::DualRadiusCompensation,
            normalization: NfcNormalization::Sn3d,
            max_bass_boost_db: 24.0,
        }
    }

    pub fn validate(&self) -> Result<(), NfcHoaSpecError> {
        if self.order > MAX_NFC_ORDER {
            return Err(NfcHoaSpecError::InvalidOrder {
                order: self.order,
                max_order: MAX_NFC_ORDER,
            });
        }
        if !self.sample_rate_hz.is_finite() {
            return Err(NfcHoaSpecError::NonFiniteParameter {
                field: "sample_rate_hz",
            });
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(NfcHoaSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.speed_of_sound_mps.is_finite() {
            return Err(NfcHoaSpecError::NonFiniteParameter {
                field: "speed_of_sound_mps",
            });
        }
        if self.speed_of_sound_mps < MIN_SPEED_OF_SOUND_MPS
            || self.speed_of_sound_mps > MAX_SPEED_OF_SOUND_MPS
        {
            return Err(NfcHoaSpecError::InvalidSpeedOfSound {
                speed_of_sound_mps: self.speed_of_sound_mps,
            });
        }
        if !self.source_radius_m.is_finite() {
            return Err(NfcHoaSpecError::NonFiniteParameter {
                field: "source_radius_m",
            });
        }
        if self.source_radius_m < MIN_RADIUS_M || self.source_radius_m > MAX_RADIUS_M {
            return Err(NfcHoaSpecError::InvalidDistance {
                field: "source_radius_m",
                value_m: self.source_radius_m,
            });
        }
        if !self.reference_radius_m.is_finite() {
            return Err(NfcHoaSpecError::NonFiniteParameter {
                field: "reference_radius_m",
            });
        }
        if self.reference_radius_m < MIN_RADIUS_M || self.reference_radius_m > MAX_RADIUS_M {
            return Err(NfcHoaSpecError::InvalidDistance {
                field: "reference_radius_m",
                value_m: self.reference_radius_m,
            });
        }
        if !self.max_bass_boost_db.is_finite() {
            return Err(NfcHoaSpecError::NonFiniteParameter {
                field: "max_bass_boost_db",
            });
        }
        if self.max_bass_boost_db < 0.0 || self.max_bass_boost_db > MAX_BASS_BOOST_DB {
            return Err(NfcHoaSpecError::InvalidBassBoostLimitDb {
                limit_db: self.max_bass_boost_db,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadSection {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadSection {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn is_finite(&self) -> bool {
        self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite()
    }

    pub fn is_stable(&self) -> bool {
        if !self.is_finite() {
            return false;
        }
        if self.a2 == 0.0 {
            return self.a1.abs() < 1.0;
        }
        self.a2.abs() < 1.0 && (1.0 + self.a1 + self.a2) > 0.0 && (1.0 - self.a1 + self.a2) > 0.0
    }

    pub fn sanitized(&self) -> Self {
        Self {
            b0: sanitize_scalar(self.b0),
            b1: sanitize_scalar(self.b1),
            b2: sanitize_scalar(self.b2),
            a1: sanitize_scalar(self.a1),
            a2: sanitize_scalar(self.a2),
        }
    }

    pub fn frequency_response(&self, omega_rad: f64) -> ComplexF64 {
        let z1 = ComplexF64::new((-omega_rad).cos(), (-omega_rad).sin());
        let z2 = ComplexF64::new((-2.0 * omega_rad).cos(), (-2.0 * omega_rad).sin());
        let num = ComplexF64::from_real(self.b0)
            .add(z1.mul(ComplexF64::from_real(self.b1)))
            .add(z2.mul(ComplexF64::from_real(self.b2)));
        let den = ComplexF64::from_real(1.0)
            .add(z1.mul(ComplexF64::from_real(self.a1)))
            .add(z2.mul(ComplexF64::from_real(self.a2)));
        num.div(den)
    }

    pub fn magnitude_db(&self, omega_rad: f64) -> f64 {
        linear_to_db(self.frequency_response(omega_rad).abs())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrderFilterBank {
    pub order: u8,
    pub gain: f64,
    pub sections: Vec<BiquadSection>,
    pub shelf_limit_applied: bool,
    pub dc_gain_db: f64,
    pub nyquist_gain_db: f64,
}

impl OrderFilterBank {
    pub fn section_count(&self) -> usize {
        self.sections.len()
    }

    pub fn all_stable(&self) -> bool {
        self.gain.is_finite() && self.sections.iter().all(BiquadSection::is_stable)
    }

    pub fn frequency_response_at(&self, freq_hz: f64, sample_rate_hz: f64) -> ComplexF64 {
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let mut acc = ComplexF64::from_real(self.gain);
        for sec in &self.sections {
            acc = acc.mul(sec.frequency_response(omega));
        }
        acc
    }

    pub fn magnitude_db_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        linear_to_db(self.frequency_response_at(freq_hz, sample_rate_hz).abs())
    }

    pub fn phase_rad_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        self.frequency_response_at(freq_hz, sample_rate_hz).arg()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NfcHoaCoefficientSet {
    pub config: NfcHoaConfig,
    pub order_banks: BTreeMap<u8, OrderFilterBank>,
    pub channel_order_map: BTreeMap<usize, u8>,
    pub fingerprint_fnv1a64: u64,
}

impl NfcHoaCoefficientSet {
    pub fn channel_count(&self) -> usize {
        acn_channel_count(self.config.order)
    }

    pub fn bank_for_order(&self, order: u8) -> Result<&OrderFilterBank, NfcHoaSpecError> {
        self.order_banks
            .get(&order)
            .ok_or(NfcHoaSpecError::InvalidOrder {
                order,
                max_order: self.config.order,
            })
    }

    pub fn bank_for_channel(&self, acn_index: usize) -> Result<&OrderFilterBank, NfcHoaSpecError> {
        let max_channels = self.channel_count();
        let order = self.channel_order_map.get(&acn_index).copied().ok_or(
            NfcHoaSpecError::InvalidChannelIndex {
                order: self.config.order,
                channel_index: acn_index,
                max_channels,
            },
        )?;
        self.bank_for_order(order)
    }

    pub fn all_stable(&self) -> bool {
        self.order_banks.values().all(OrderFilterBank::all_stable)
    }

    pub fn verify_fingerprint(&self) -> bool {
        fnv1a_64_coefficients(&self.order_banks) == self.fingerprint_fnv1a64
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NfcFrequencyResponseSample {
    pub freq_hz: f64,
    pub magnitude_db: f64,
    pub phase_rad: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NfcHoaProfileEntry {
    pub profile_id: String,
    pub label_zh: String,
    pub config: NfcHoaConfig,
    pub tags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NfcHoaProfileCatalog {
    pub entries: BTreeMap<String, NfcHoaProfileEntry>,
}

impl NfcHoaProfileCatalog {
    pub fn new_default() -> Self {
        let mut entries = BTreeMap::new();
        let presets = [
            (
                "foa_near_1m_to_2m",
                "一阶近场补偿（1米至2米）",
                NfcHoaConfig {
                    order: 1,
                    sample_rate_hz: 48_000.0,
                    speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
                    source_radius_m: 1.0,
                    reference_radius_m: 2.0,
                    mode: NfcFilterMode::DualRadiusCompensation,
                    normalization: NfcNormalization::Sn3d,
                    max_bass_boost_db: 18.0,
                },
                "foa",
            ),
            (
                "hoa3_studio_1p5m_to_3m",
                "三阶录音室补偿（1.5米至3米）",
                NfcHoaConfig {
                    order: 3,
                    sample_rate_hz: 48_000.0,
                    speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
                    source_radius_m: 1.5,
                    reference_radius_m: 3.0,
                    mode: NfcFilterMode::DualRadiusCompensation,
                    normalization: NfcNormalization::Sn3d,
                    max_bass_boost_db: 24.0,
                },
                "hoa3",
            ),
            (
                "hoa5_far_decode_2p5m",
                "五阶球面解码补偿（2.5米）",
                NfcHoaConfig {
                    order: 5,
                    sample_rate_hz: 96_000.0,
                    speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
                    source_radius_m: 2.5,
                    reference_radius_m: 2.5,
                    mode: NfcFilterMode::DecodingOnly,
                    normalization: NfcNormalization::N3d,
                    max_bass_boost_db: 24.0,
                },
                "hoa5",
            ),
            (
                "hoa7_close_encode_0p8m",
                "七阶近场编码补偿（0.8米）",
                NfcHoaConfig {
                    order: 7,
                    sample_rate_hz: 96_000.0,
                    speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
                    source_radius_m: 0.8,
                    reference_radius_m: 2.0,
                    mode: NfcFilterMode::EncodingOnly,
                    normalization: NfcNormalization::Sn3d,
                    max_bass_boost_db: 24.0,
                },
                "hoa7",
            ),
        ];
        for (id, label_zh, config, tag) in presets {
            let mut tags = BTreeSet::new();
            tags.insert(tag.to_string());
            entries.insert(
                id.to_string(),
                NfcHoaProfileEntry {
                    profile_id: id.to_string(),
                    label_zh: label_zh.to_string(),
                    config,
                    tags,
                },
            );
        }
        Self { entries }
    }

    pub fn insert(&mut self, entry: NfcHoaProfileEntry) -> Result<(), NfcHoaSpecError> {
        validate_profile_id(&entry.profile_id)?;
        entry.config.validate()?;
        self.entries.insert(entry.profile_id.clone(), entry);
        Ok(())
    }

    pub fn get(&self, profile_id: &str) -> Result<&NfcHoaProfileEntry, NfcHoaSpecError> {
        self.entries
            .get(profile_id)
            .ok_or_else(|| NfcHoaSpecError::ProfileNotFound {
                profile_id: profile_id.to_string(),
            })
    }

    pub fn remove(&mut self, profile_id: &str) -> Result<NfcHoaProfileEntry, NfcHoaSpecError> {
        self.entries
            .remove(profile_id)
            .ok_or_else(|| NfcHoaSpecError::ProfileNotFound {
                profile_id: profile_id.to_string(),
            })
    }

    pub fn list_ids(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }

    pub fn synthesize_profile(
        &self,
        profile_id: &str,
    ) -> Result<NfcHoaCoefficientSet, NfcHoaSpecError> {
        let entry = self.get(profile_id)?;
        synthesize_nfc_hoa_coefficients(&entry.config)
    }
}

pub fn max_supported_order() -> u8 {
    MAX_NFC_ORDER
}

pub fn acn_channel_count(order: u8) -> usize {
    let n = usize::from(order) + 1;
    n * n
}

pub fn acn_to_order(acn_index: usize) -> u8 {
    let mut n = 0usize;
    while (n + 1) * (n + 1) <= acn_index {
        n += 1;
    }
    n.min(usize::from(u8::MAX)) as u8
}

pub fn compute_reverse_bessel_coeffs(order: u8) -> Result<Vec<f64>, NfcHoaSpecError> {
    if order > MAX_NFC_ORDER {
        return Err(NfcHoaSpecError::InvalidOrder {
            order,
            max_order: MAX_NFC_ORDER,
        });
    }
    let n = usize::from(order);
    let mut coeffs = Vec::with_capacity(n + 1);
    for k in 0..=n {
        let num = factorial_f64(2 * n - k);
        let den = 2.0_f64.powi((n - k) as i32) * factorial_f64(k) * factorial_f64(n - k);
        coeffs.push(num / den);
    }
    Ok(coeffs)
}

pub fn solve_reverse_bessel_roots(order: u8) -> Result<Vec<ComplexF64>, NfcHoaSpecError> {
    if order > MAX_NFC_ORDER {
        return Err(NfcHoaSpecError::InvalidOrder {
            order,
            max_order: MAX_NFC_ORDER,
        });
    }
    let n = usize::from(order);
    if n == 0 {
        return Ok(Vec::new());
    }
    if n == 1 {
        return Ok(vec![ComplexF64::from_real(-1.0)]);
    }
    let coeffs = compute_reverse_bessel_coeffs(order)?;
    let center = -(coeffs[n - 1] / (n as f64));
    let radius = coeffs[0].powf(1.0 / (n as f64)).max(1.0);
    let mut roots = Vec::with_capacity(n);
    for i in 0..n {
        let angle = (2.0 * PI * (i as f64) + 0.37) / (n as f64);
        roots.push(ComplexF64::new(
            center + radius * angle.cos(),
            radius * angle.sin(),
        ));
    }

    for _iter in 0..ROOT_MAX_ITERATIONS {
        let mut max_rel_step = 0.0_f64;
        for i in 0..n {
            let z = roots[i];
            let (p, dp) = eval_poly_and_deriv(&coeffs, z);
            if p.abs() <= 1.0e-12 * coeffs[0] || dp.abs_sq() <= 1.0e-30 {
                continue;
            }
            let ratio = p.div(dp);
            let mut sum = ComplexF64::new(0.0, 0.0);
            for (j, other) in roots.iter().enumerate() {
                if i != j {
                    let diff = z.sub(*other);
                    if diff.abs_sq() > 1.0e-30 {
                        sum = sum.add(ComplexF64::from_real(1.0).div(diff));
                    }
                }
            }
            let denom = ComplexF64::from_real(1.0).sub(ratio.mul(sum));
            let step = ratio.div(denom);
            let next = z.sub(step);
            max_rel_step = max_rel_step.max(step.abs() / (1.0 + z.abs()));
            roots[i] = next;
        }
        if max_rel_step <= ROOT_TOLERANCE {
            for r in &mut roots {
                if r.im.abs() < 1.0e-11 {
                    r.im = 0.0;
                }
            }
            roots.sort_by(|a, b| {
                a.re.partial_cmp(&b.re)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| {
                        a.im.abs()
                            .partial_cmp(&b.im.abs())
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .then_with(|| a.im.partial_cmp(&b.im).unwrap_or(std::cmp::Ordering::Equal))
            });
            return Ok(roots);
        }
    }
    Err(NfcHoaSpecError::RootSolverDidNotConverge { order })
}

pub fn synthesize_nfc_hoa_coefficients(
    config: &NfcHoaConfig,
) -> Result<NfcHoaCoefficientSet, NfcHoaSpecError> {
    config.validate()?;
    let k_bilinear = 2.0 * config.sample_rate_hz;
    let omega_s = config.speed_of_sound_mps / config.source_radius_m;
    let omega_r = config.speed_of_sound_mps / config.reference_radius_m;
    let max_linear_gain = db_to_linear(config.max_bass_boost_db);

    let mut order_banks = BTreeMap::new();
    for order in 0..=config.order {
        let bank = synthesize_order_bank(
            order,
            k_bilinear,
            omega_s,
            omega_r,
            max_linear_gain,
            config.mode,
            config.sample_rate_hz,
        )?;
        order_banks.insert(order, bank);
    }

    let channel_count = acn_channel_count(config.order);
    let mut channel_order_map = BTreeMap::new();
    for acn in 0..channel_count {
        channel_order_map.insert(acn, acn_to_order(acn));
    }

    let fingerprint_fnv1a64 = fnv1a_64_coefficients(&order_banks);
    Ok(NfcHoaCoefficientSet {
        config: *config,
        order_banks,
        channel_order_map,
        fingerprint_fnv1a64,
    })
}

pub fn sample_order_response(
    bank: &OrderFilterBank,
    sample_rate_hz: f64,
    freqs_hz: &[f64],
) -> Result<Vec<NfcFrequencyResponseSample>, NfcHoaSpecError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(NfcHoaSpecError::InvalidSampleRate { sample_rate_hz });
    }
    let mut out = Vec::with_capacity(freqs_hz.len());
    for &freq in freqs_hz {
        if !freq.is_finite() {
            return Err(NfcHoaSpecError::NonFiniteParameter { field: "freq_hz" });
        }
        let clamped_freq = freq.clamp(0.0, 0.5 * sample_rate_hz);
        let resp = bank.frequency_response_at(clamped_freq, sample_rate_hz);
        out.push(NfcFrequencyResponseSample {
            freq_hz: clamped_freq,
            magnitude_db: linear_to_db(resp.abs()),
            phase_rad: resp.arg(),
        });
    }
    Ok(out)
}

pub fn fnv1a_64_coefficients(order_banks: &BTreeMap<u8, OrderFilterBank>) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for (order, bank) in order_banks {
        hash = fnv1a_update_byte(hash, *order);
        hash = fnv1a_update_u64(hash, canonical_f64_bits(bank.gain));
        hash = fnv1a_update_byte(hash, u8::from(bank.shelf_limit_applied));
        hash = fnv1a_update_u64(hash, bank.sections.len() as u64);
        for sec in &bank.sections {
            hash = fnv1a_update_u64(hash, canonical_f64_bits(sec.b0));
            hash = fnv1a_update_u64(hash, canonical_f64_bits(sec.b1));
            hash = fnv1a_update_u64(hash, canonical_f64_bits(sec.b2));
            hash = fnv1a_update_u64(hash, canonical_f64_bits(sec.a1));
            hash = fnv1a_update_u64(hash, canonical_f64_bits(sec.a2));
        }
    }
    hash
}

fn synthesize_order_bank(
    order: u8,
    k_bilinear: f64,
    omega_s: f64,
    omega_r: f64,
    max_linear_gain: f64,
    mode: NfcFilterMode,
    sample_rate_hz: f64,
) -> Result<OrderFilterBank, NfcHoaSpecError> {
    if order == 0 {
        return Ok(OrderFilterBank {
            order: 0,
            gain: 1.0,
            sections: vec![BiquadSection::identity()],
            shelf_limit_applied: false,
            dc_gain_db: 0.0,
            nyquist_gain_db: 0.0,
        });
    }

    let n_f = f64::from(order);
    let per_pole_max = max_linear_gain.powf(1.0 / n_f).max(1.0);
    let (omega_zero, omega_pole, shelf_limit_applied) = match mode {
        NfcFilterMode::DualRadiusCompensation => {
            if omega_s > omega_r {
                let floor_pole = omega_s / per_pole_max;
                if omega_r < floor_pole {
                    (omega_s, floor_pole, true)
                } else {
                    (omega_s, omega_r, false)
                }
            } else {
                (omega_s, omega_r, false)
            }
        }
        NfcFilterMode::EncodingOnly => {
            let eff_pole = omega_s / per_pole_max;
            (omega_s, eff_pole, true)
        }
        NfcFilterMode::DecodingOnly => {
            let eff_zero = omega_r / per_pole_max;
            (eff_zero, omega_r, true)
        }
    };

    let roots = solve_reverse_bessel_roots(order)?;
    let (real_roots, complex_pairs) = partition_roots(&roots);

    let mut sections = Vec::with_capacity(real_roots.len() + complex_pairs.len());
    for root in real_roots {
        let alpha = -root.re;
        let pz = alpha * omega_zero;
        let pp = alpha * omega_pole;
        let sec = bilinear_first_order(k_bilinear, pz, pp).sanitized();
        let idx = sections.len();
        if !sec.is_stable() {
            return Err(NfcHoaSpecError::UnstableSection {
                order,
                section_index: idx,
            });
        }
        sections.push(sec);
    }

    for root in complex_pairs {
        let sigma = -root.re;
        let rho_sq = root.re * root.re + root.im * root.im;
        let sec = bilinear_second_order(
            k_bilinear,
            sigma * omega_zero,
            rho_sq * omega_zero * omega_zero,
            sigma * omega_pole,
            rho_sq * omega_pole * omega_pole,
        )
        .sanitized();
        let idx = sections.len();
        if !sec.is_stable() {
            return Err(NfcHoaSpecError::UnstableSection {
                order,
                section_index: idx,
            });
        }
        sections.push(sec);
    }

    let mut bank = OrderFilterBank {
        order,
        gain: 1.0,
        sections,
        shelf_limit_applied,
        dc_gain_db: 0.0,
        nyquist_gain_db: 0.0,
    };
    bank.dc_gain_db = bank.magnitude_db_at(0.0, sample_rate_hz);
    bank.nyquist_gain_db = bank.magnitude_db_at(0.5 * sample_rate_hz, sample_rate_hz);
    Ok(bank)
}

fn partition_roots(roots: &[ComplexF64]) -> (Vec<ComplexF64>, Vec<ComplexF64>) {
    let mut real_roots = Vec::new();
    let mut positive_complex = Vec::new();
    for root in roots {
        if root.im == 0.0 {
            real_roots.push(*root);
        } else if root.im > 0.0 {
            positive_complex.push(*root);
        }
    }
    (real_roots, positive_complex)
}

fn bilinear_first_order(k: f64, pz: f64, pp: f64) -> BiquadSection {
    let a0 = k + pp;
    BiquadSection {
        b0: (k + pz) / a0,
        b1: (pz - k) / a0,
        b2: 0.0,
        a1: (pp - k) / a0,
        a2: 0.0,
    }
}

fn bilinear_second_order(
    k: f64,
    sigma_z: f64,
    rho_z_sq: f64,
    sigma_p: f64,
    rho_p_sq: f64,
) -> BiquadSection {
    let k_sq = k * k;
    let a0 = k_sq + 2.0 * sigma_p * k + rho_p_sq;
    BiquadSection {
        b0: (k_sq + 2.0 * sigma_z * k + rho_z_sq) / a0,
        b1: (2.0 * rho_z_sq - 2.0 * k_sq) / a0,
        b2: (k_sq - 2.0 * sigma_z * k + rho_z_sq) / a0,
        a1: (2.0 * rho_p_sq - 2.0 * k_sq) / a0,
        a2: (k_sq - 2.0 * sigma_p * k + rho_p_sq) / a0,
    }
}

fn eval_poly_and_deriv(coeffs: &[f64], z: ComplexF64) -> (ComplexF64, ComplexF64) {
    let mut p = ComplexF64::new(0.0, 0.0);
    let mut dp = ComplexF64::new(0.0, 0.0);
    for &c in coeffs.iter().rev() {
        dp = dp.mul(z).add(p);
        p = p.mul(z).add(ComplexF64::from_real(c));
    }
    (p, dp)
}

fn factorial_f64(n: usize) -> f64 {
    let mut acc = 1.0_f64;
    for i in 2..=n {
        acc *= i as f64;
    }
    acc
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn linear_to_db(lin: f64) -> f64 {
    20.0 * lin.max(DENORMAL_FLOOR).log10()
}

fn sanitize_scalar(v: f64) -> f64 {
    if !v.is_finite() || v.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        v
    }
}

fn canonical_f64_bits(v: f64) -> u64 {
    if v == 0.0 {
        0.0_f64.to_bits()
    } else {
        v.to_bits()
    }
}

fn fnv1a_update_byte(hash: u64, b: u8) -> u64 {
    (hash ^ u64::from(b)).wrapping_mul(FNV1A_PRIME)
}

fn fnv1a_update_u64(mut hash: u64, val: u64) -> u64 {
    for b in val.to_le_bytes() {
        hash = fnv1a_update_byte(hash, b);
    }
    hash
}

fn validate_profile_id(profile_id: &str) -> Result<(), NfcHoaSpecError> {
    if profile_id.is_empty()
        || !profile_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.')
    {
        return Err(NfcHoaSpecError::InvalidProfileId {
            profile_id: profile_id.to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
