use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const MIN_DIPOLE_ANGLE_DEG: f64 = 10.0;
const MAX_DIPOLE_ANGLE_DEG: f64 = 60.0;
const MIN_EAR_SPACING_M: f64 = 0.08;
const MAX_EAR_SPACING_M: f64 = 0.35;
const MIN_SPEAKER_DISTANCE_M: f64 = 0.25;
const MAX_SPEAKER_DISTANCE_M: f64 = 10.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_SOUND_SPEED_MPS: f64 = 300.0;
const MAX_SOUND_SPEED_MPS: f64 = 380.0;
const MAX_ROLLOFF_ORDER: u32 = 8;
const EPSILON_FLOOR: f64 = 1e-12;
const SAMPLES_PER_BAND: usize = 9;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XtcSpecError {
    InvalidSampleRate(String),
    InvalidSpeedOfSound(String),
    InvalidEarSpacing(String),
    InvalidSpeakerDistance(String),
    SpeakerAngleOutOfRange(String),
    InvalidHeadOffset(String),
    InvalidRegularization(String),
    InvalidFrequencyRange(String),
    InvalidTolerance(String),
    InvalidBandSpec(String),
    NonFiniteInput(String),
}

impl fmt::Display for XtcSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(msg) => write!(f, "采样率参数无效：{msg}"),
            Self::InvalidSpeedOfSound(msg) => write!(f, "声速参数无效：{msg}"),
            Self::InvalidEarSpacing(msg) => write!(f, "双耳间距参数无效：{msg}"),
            Self::InvalidSpeakerDistance(msg) => write!(f, "扬声器距离参数无效：{msg}"),
            Self::SpeakerAngleOutOfRange(msg) => write!(f, "扬声器夹角超出偶极子范围：{msg}"),
            Self::InvalidHeadOffset(msg) => write!(f, "头部偏离参数无效：{msg}"),
            Self::InvalidRegularization(msg) => write!(f, "正则化参数无效：{msg}"),
            Self::InvalidFrequencyRange(msg) => write!(f, "频率范围参数无效：{msg}"),
            Self::InvalidTolerance(msg) => write!(f, "甜点区容差参数无效：{msg}"),
            Self::InvalidBandSpec(msg) => write!(f, "频段规范参数无效：{msg}"),
            Self::NonFiniteInput(msg) => write!(f, "输入包含非有限数值：{msg}"),
        }
    }
}

impl Error for XtcSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ComplexVal {
    re: f64,
    im: f64,
}

impl ComplexVal {
    fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    fn from_polar(radius: f64, angle_rad: f64) -> Self {
        Self {
            re: radius * angle_rad.cos(),
            im: radius * angle_rad.sin(),
        }
    }

    fn conj(self) -> Self {
        Self {
            re: self.re,
            im: -self.im,
        }
    }

    fn norm_sq(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    fn abs(self) -> f64 {
        self.norm_sq().sqrt()
    }

    fn add(self, other: Self) -> Self {
        Self {
            re: self.re + other.re,
            im: self.im + other.im,
        }
    }

    fn sub(self, other: Self) -> Self {
        Self {
            re: self.re - other.re,
            im: self.im - other.im,
        }
    }

    fn mul(self, other: Self) -> Self {
        Self {
            re: self.re * other.re - self.im * other.im,
            im: self.re * other.im + self.im * other.re,
        }
    }

    fn scale(self, factor: f64) -> Self {
        Self {
            re: self.re * factor,
            im: self.im * factor,
        }
    }

    fn div(self, other: Self) -> Self {
        let denom = other.norm_sq().max(EPSILON_FLOOR);
        let num = self.mul(other.conj());
        num.scale(1.0 / denom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Matrix2x2 {
    a00: ComplexVal,
    a01: ComplexVal,
    a10: ComplexVal,
    a11: ComplexVal,
}

impl Matrix2x2 {
    fn mul(self, rhs: Self) -> Self {
        Self {
            a00: self.a00.mul(rhs.a00).add(self.a01.mul(rhs.a10)),
            a01: self.a00.mul(rhs.a01).add(self.a01.mul(rhs.a11)),
            a10: self.a10.mul(rhs.a00).add(self.a11.mul(rhs.a10)),
            a11: self.a10.mul(rhs.a01).add(self.a11.mul(rhs.a11)),
        }
    }

    fn hermitian(self) -> Self {
        Self {
            a00: self.a00.conj(),
            a01: self.a10.conj(),
            a10: self.a01.conj(),
            a11: self.a11.conj(),
        }
    }

    fn add_diagonal(self, value: f64) -> Self {
        Self {
            a00: self.a00.add(ComplexVal::new(value, 0.0)),
            a01: self.a01,
            a10: self.a10,
            a11: self.a11.add(ComplexVal::new(value, 0.0)),
        }
    }

    fn inverse(self) -> Self {
        let det = self.a00.mul(self.a11).sub(self.a01.mul(self.a10));
        let inv_det = ComplexVal::new(1.0, 0.0).div(det);
        Self {
            a00: self.a11.mul(inv_det),
            a01: self.a01.scale(-1.0).mul(inv_det),
            a10: self.a10.scale(-1.0).mul(inv_det),
            a11: self.a00.mul(inv_det),
        }
    }

    fn frobenius_norm(self) -> f64 {
        (self.a00.norm_sq() + self.a01.norm_sq() + self.a10.norm_sq() + self.a11.norm_sq()).sqrt()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DipoleGeometryConfig {
    pub ear_spacing_m: f64,
    pub speaker_distance_m: f64,
    pub speaker_span_angle_deg: f64,
    pub sample_rate_hz: f64,
    pub speed_of_sound_mps: f64,
}

impl Default for DipoleGeometryConfig {
    fn default() -> Self {
        Self {
            ear_spacing_m: 0.18,
            speaker_distance_m: 1.0,
            speaker_span_angle_deg: 20.0,
            sample_rate_hz: 48_000.0,
            speed_of_sound_mps: 343.0,
        }
    }
}

impl DipoleGeometryConfig {
    pub fn validate(&self) -> Result<(), XtcSpecError> {
        ensure_finite(self.ear_spacing_m, "双耳间距")?;
        ensure_finite(self.speaker_distance_m, "扬声器距离")?;
        ensure_finite(self.speaker_span_angle_deg, "扬声器夹角")?;
        ensure_finite(self.sample_rate_hz, "采样率")?;
        ensure_finite(self.speed_of_sound_mps, "声速")?;

        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(XtcSpecError::InvalidSampleRate(format!(
                "采样率 {:.1} Hz 不在允许区间 [{:.0}, {:.0}] Hz 内",
                self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            )));
        }
        if self.speed_of_sound_mps < MIN_SOUND_SPEED_MPS
            || self.speed_of_sound_mps > MAX_SOUND_SPEED_MPS
        {
            return Err(XtcSpecError::InvalidSpeedOfSound(format!(
                "声速 {:.2} m/s 不在允许区间 [{:.0}, {:.0}] m/s 内",
                self.speed_of_sound_mps, MIN_SOUND_SPEED_MPS, MAX_SOUND_SPEED_MPS
            )));
        }
        if self.ear_spacing_m < MIN_EAR_SPACING_M || self.ear_spacing_m > MAX_EAR_SPACING_M {
            return Err(XtcSpecError::InvalidEarSpacing(format!(
                "双耳间距 {:.3} m 不在允许区间 [{:.2}, {:.2}] m 内",
                self.ear_spacing_m, MIN_EAR_SPACING_M, MAX_EAR_SPACING_M
            )));
        }
        if self.speaker_distance_m < MIN_SPEAKER_DISTANCE_M
            || self.speaker_distance_m > MAX_SPEAKER_DISTANCE_M
        {
            return Err(XtcSpecError::InvalidSpeakerDistance(format!(
                "扬声器距离 {:.3} m 不在允许区间 [{:.2}, {:.2}] m 内",
                self.speaker_distance_m, MIN_SPEAKER_DISTANCE_M, MAX_SPEAKER_DISTANCE_M
            )));
        }
        if self.speaker_span_angle_deg < MIN_DIPOLE_ANGLE_DEG
            || self.speaker_span_angle_deg > MAX_DIPOLE_ANGLE_DEG
        {
            return Err(XtcSpecError::SpeakerAngleOutOfRange(format!(
                "夹角 {:.2}° 必须位于 [{:.0}°, {:.0}°] 立体声偶极子区间内",
                self.speaker_span_angle_deg, MIN_DIPOLE_ANGLE_DEG, MAX_DIPOLE_ANGLE_DEG
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HeadPoseOffset {
    pub lateral_offset_m: f64,
    pub axial_offset_m: f64,
    pub yaw_deg: f64,
}

impl HeadPoseOffset {
    pub fn validate(&self) -> Result<(), XtcSpecError> {
        ensure_finite(self.lateral_offset_m, "横向偏移")?;
        ensure_finite(self.axial_offset_m, "纵向偏移")?;
        ensure_finite(self.yaw_deg, "偏航角")?;
        if self.lateral_offset_m.abs() > 1.0 || self.axial_offset_m.abs() > 1.0 {
            return Err(XtcSpecError::InvalidHeadOffset(
                "头部平移偏移绝对值不能超过 1.0 m".to_string(),
            ));
        }
        if self.yaw_deg.abs() > 90.0 {
            return Err(XtcSpecError::InvalidHeadOffset(
                "头部偏航角绝对值不能超过 90.0°".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DipolePathDelays {
    pub ipsi_left_distance_m: f64,
    pub contra_left_distance_m: f64,
    pub ipsi_right_distance_m: f64,
    pub contra_right_distance_m: f64,
    pub left_path_diff_m: f64,
    pub right_path_diff_m: f64,
    pub left_delay_sec: f64,
    pub right_delay_sec: f64,
    pub left_delay_samples: f64,
    pub right_delay_samples: f64,
    pub left_integer_delay_samples: i64,
    pub left_fractional_delay_samples: f64,
    pub right_integer_delay_samples: i64,
    pub right_fractional_delay_samples: f64,
    pub left_attenuation_ratio: f64,
    pub right_attenuation_ratio: f64,
    pub ringing_freq_hz: f64,
}

pub fn compute_dipole_path_delays(
    geometry: &DipoleGeometryConfig,
    offset: &HeadPoseOffset,
) -> Result<DipolePathDelays, XtcSpecError> {
    geometry.validate()?;
    offset.validate()?;

    let half_angle_rad = (geometry.speaker_span_angle_deg * 0.5) * PI / 180.0;
    let spk_x = geometry.speaker_distance_m * half_angle_rad.sin();
    let spk_y = geometry.speaker_distance_m * half_angle_rad.cos();

    let spk_left = (-spk_x, spk_y);
    let spk_right = (spk_x, spk_y);

    let half_ear = geometry.ear_spacing_m * 0.5;
    let yaw_rad = offset.yaw_deg * PI / 180.0;
    let cos_y = yaw_rad.cos();
    let sin_y = yaw_rad.sin();

    let ear_left = (
        offset.lateral_offset_m - half_ear * cos_y,
        offset.axial_offset_m + half_ear * sin_y,
    );
    let ear_right = (
        offset.lateral_offset_m + half_ear * cos_y,
        offset.axial_offset_m - half_ear * sin_y,
    );

    let d_ll = euclidean_dist(spk_left, ear_left);
    let d_lr = euclidean_dist(spk_left, ear_right);
    let d_rr = euclidean_dist(spk_right, ear_right);
    let d_rl = euclidean_dist(spk_right, ear_left);

    let left_path_diff_m = d_lr - d_ll;
    let right_path_diff_m = d_rl - d_rr;

    let left_delay_sec = left_path_diff_m / geometry.speed_of_sound_mps;
    let right_delay_sec = right_path_diff_m / geometry.speed_of_sound_mps;

    let left_delay_samples = left_delay_sec * geometry.sample_rate_hz;
    let right_delay_samples = right_delay_sec * geometry.sample_rate_hz;

    let left_integer_delay_samples = left_delay_samples.floor() as i64;
    let left_fractional_delay_samples = left_delay_samples - (left_integer_delay_samples as f64);
    let right_integer_delay_samples = right_delay_samples.floor() as i64;
    let right_fractional_delay_samples = right_delay_samples - (right_integer_delay_samples as f64);

    let left_attenuation_ratio = (d_ll / d_lr.max(EPSILON_FLOOR)).clamp(0.0, 1.0);
    let right_attenuation_ratio = (d_rr / d_rl.max(EPSILON_FLOOR)).clamp(0.0, 1.0);

    let avg_abs_diff = ((left_path_diff_m.abs() + right_path_diff_m.abs()) * 0.5).max(1e-6);
    let ringing_freq_hz = geometry.speed_of_sound_mps / (2.0 * avg_abs_diff);

    Ok(DipolePathDelays {
        ipsi_left_distance_m: d_ll,
        contra_left_distance_m: d_lr,
        ipsi_right_distance_m: d_rr,
        contra_right_distance_m: d_rl,
        left_path_diff_m,
        right_path_diff_m,
        left_delay_sec,
        right_delay_sec,
        left_delay_samples,
        right_delay_samples,
        left_integer_delay_samples,
        left_fractional_delay_samples,
        right_integer_delay_samples,
        right_fractional_delay_samples,
        left_attenuation_ratio,
        right_attenuation_ratio,
        ringing_freq_hz,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct TikhonovRegularizationConfig {
    pub low_freq_corner_hz: f64,
    pub high_freq_corner_hz: f64,
    pub mid_band_beta: f64,
    pub low_band_beta_max: f64,
    pub high_band_beta_max: f64,
    pub low_rolloff_order: u32,
    pub high_rolloff_order: u32,
    pub max_boost_db: f64,
}

impl Default for TikhonovRegularizationConfig {
    fn default() -> Self {
        Self {
            low_freq_corner_hz: 160.0,
            high_freq_corner_hz: 6_500.0,
            mid_band_beta: 0.02,
            low_band_beta_max: 0.85,
            high_band_beta_max: 0.90,
            low_rolloff_order: 2,
            high_rolloff_order: 2,
            max_boost_db: 12.0,
        }
    }
}

impl TikhonovRegularizationConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), XtcSpecError> {
        ensure_finite(sample_rate_hz, "采样率")?;
        ensure_finite(self.low_freq_corner_hz, "低频滚降转角频率")?;
        ensure_finite(self.high_freq_corner_hz, "高频滚降转角频率")?;
        ensure_finite(self.mid_band_beta, "中频正则化系数")?;
        ensure_finite(self.low_band_beta_max, "低频最大正则化增量")?;
        ensure_finite(self.high_band_beta_max, "高频最大正则化增量")?;
        ensure_finite(self.max_boost_db, "最大增益上限")?;

        let nyquist = sample_rate_hz * 0.5;
        if self.low_freq_corner_hz <= 0.0
            || self.high_freq_corner_hz <= self.low_freq_corner_hz
            || self.high_freq_corner_hz >= nyquist
        {
            return Err(XtcSpecError::InvalidFrequencyRange(format!(
                "滚降转角频率必须满足 0 < {:.1} Hz < {:.1} Hz < {:.1} Hz (奈奎斯特)",
                self.low_freq_corner_hz, self.high_freq_corner_hz, nyquist
            )));
        }
        if self.mid_band_beta < 0.0 || self.low_band_beta_max < 0.0 || self.high_band_beta_max < 0.0
        {
            return Err(XtcSpecError::InvalidRegularization(
                "正则化系数不能为负数".to_string(),
            ));
        }
        if self.mid_band_beta == 0.0
            && self.low_band_beta_max == 0.0
            && self.high_band_beta_max == 0.0
        {
            return Err(XtcSpecError::InvalidRegularization(
                "正则化系数不能全为零，否则存在奇异增益爆炸风险".to_string(),
            ));
        }
        if self.low_rolloff_order == 0
            || self.low_rolloff_order > MAX_ROLLOFF_ORDER
            || self.high_rolloff_order == 0
            || self.high_rolloff_order > MAX_ROLLOFF_ORDER
        {
            return Err(XtcSpecError::InvalidRegularization(format!(
                "滚降阶数必须位于 [1, {MAX_ROLLOFF_ORDER}] 区间内"
            )));
        }
        if self.max_boost_db <= 0.0 || self.max_boost_db > 30.0 {
            return Err(XtcSpecError::InvalidRegularization(format!(
                "最大增益护栏上限 {:.2} dB 必须位于 (0, 30] dB 区间内",
                self.max_boost_db
            )));
        }
        Ok(())
    }

    pub fn beta_at_frequency(&self, freq_hz: f64) -> f64 {
        let f = freq_hz.max(1.0);
        let low_ratio = f / self.low_freq_corner_hz;
        let high_ratio = self.high_freq_corner_hz / f;
        let low_weight = 1.0 / (1.0 + low_ratio.powi((self.low_rolloff_order * 2) as i32));
        let high_weight = 1.0 / (1.0 + high_ratio.powi((self.high_rolloff_order * 2) as i32));
        self.mid_band_beta
            + self.low_band_beta_max * low_weight
            + self.high_band_beta_max * high_weight
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrequencyPointResponse {
    pub freq_hz: f64,
    pub beta: f64,
    pub raw_boost_db: f64,
    pub clamped_boost_db: f64,
    pub gain_guard_triggered: bool,
    pub gain_scale_factor: f64,
    pub suppression_db: f64,
}

pub fn evaluate_frequency_point(
    delays: &DipolePathDelays,
    reg: &TikhonovRegularizationConfig,
    sample_rate_hz: f64,
    freq_hz: f64,
) -> Result<FrequencyPointResponse, XtcSpecError> {
    reg.validate(sample_rate_hz)?;
    ensure_finite(freq_hz, "评估频率")?;
    let nyquist = sample_rate_hz * 0.5;
    if freq_hz <= 0.0 || freq_hz >= nyquist {
        return Err(XtcSpecError::InvalidFrequencyRange(format!(
            "评估频率 {:.2} Hz 必须位于 (0, {:.1}) Hz 区间内",
            freq_hz, nyquist
        )));
    }

    let omega = 2.0 * PI * freq_hz;
    let beta = reg.beta_at_frequency(freq_hz);

    let shadow_factor = 1.0 / (1.0 + (freq_hz / 4_500.0).powi(2)).sqrt();
    let g_l = delays.left_attenuation_ratio * (0.35 + 0.65 * shadow_factor);
    let g_r = delays.right_attenuation_ratio * (0.35 + 0.65 * shadow_factor);

    let plant = Matrix2x2 {
        a00: ComplexVal::new(1.0, 0.0),
        a01: ComplexVal::from_polar(g_r, -omega * delays.right_delay_sec),
        a10: ComplexVal::from_polar(g_l, -omega * delays.left_delay_sec),
        a11: ComplexVal::new(1.0, 0.0),
    };

    let plant_h = plant.hermitian();
    let normal_eq = plant_h.mul(plant).add_diagonal(beta);
    let filter_raw = normal_eq.inverse().mul(plant_h);

    let norm_gain = (filter_raw.frobenius_norm() / 2.0_f64.sqrt()).max(EPSILON_FLOOR);
    let raw_boost_db = 20.0 * norm_gain.log10();

    let gain_guard_triggered = raw_boost_db > reg.max_boost_db;
    let clamped_boost_db = raw_boost_db.min(reg.max_boost_db);
    let gain_scale_factor = if gain_guard_triggered {
        10.0_f64.powf((reg.max_boost_db - raw_boost_db) / 20.0)
    } else {
        1.0
    };

    let product = plant.mul(filter_raw);
    let ipsi_avg = (product.a00.abs() + product.a11.abs()) * 0.5;
    let contra_avg = ((product.a01.abs() + product.a10.abs()) * 0.5).max(EPSILON_FLOOR);
    let suppression_db = (20.0 * (ipsi_avg / contra_avg).log10()).max(0.0);

    Ok(FrequencyPointResponse {
        freq_hz,
        beta,
        raw_boost_db,
        clamped_boost_db,
        gain_guard_triggered,
        gain_scale_factor,
        suppression_db,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SweetSpotAlertLevel {
    Optimal,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SweetSpotTolerance {
    pub max_lateral_warn_m: f64,
    pub max_lateral_critical_m: f64,
    pub max_axial_warn_m: f64,
    pub max_axial_critical_m: f64,
    pub max_yaw_warn_deg: f64,
    pub max_yaw_critical_deg: f64,
    pub max_delay_drift_warn_samples: f64,
    pub max_delay_drift_critical_samples: f64,
}

impl Default for SweetSpotTolerance {
    fn default() -> Self {
        Self {
            max_lateral_warn_m: 0.03,
            max_lateral_critical_m: 0.07,
            max_axial_warn_m: 0.08,
            max_axial_critical_m: 0.20,
            max_yaw_warn_deg: 8.0,
            max_yaw_critical_deg: 18.0,
            max_delay_drift_warn_samples: 0.75,
            max_delay_drift_critical_samples: 2.0,
        }
    }
}

impl SweetSpotTolerance {
    pub fn validate(&self) -> Result<(), XtcSpecError> {
        ensure_finite(self.max_lateral_warn_m, "横向告警阈值")?;
        ensure_finite(self.max_lateral_critical_m, "横向严重阈值")?;
        ensure_finite(self.max_axial_warn_m, "纵向告警阈值")?;
        ensure_finite(self.max_axial_critical_m, "纵向严重阈值")?;
        ensure_finite(self.max_yaw_warn_deg, "偏航角告警阈值")?;
        ensure_finite(self.max_yaw_critical_deg, "偏航角严重阈值")?;
        ensure_finite(self.max_delay_drift_warn_samples, "延迟漂移告警阈值")?;
        ensure_finite(self.max_delay_drift_critical_samples, "延迟漂移严重阈值")?;

        if self.max_lateral_warn_m <= 0.0 || self.max_lateral_critical_m < self.max_lateral_warn_m {
            return Err(XtcSpecError::InvalidTolerance(
                "横向偏移阈值须满足 0 < 告警 <= 严重".to_string(),
            ));
        }
        if self.max_axial_warn_m <= 0.0 || self.max_axial_critical_m < self.max_axial_warn_m {
            return Err(XtcSpecError::InvalidTolerance(
                "纵向偏移阈值须满足 0 < 告警 <= 严重".to_string(),
            ));
        }
        if self.max_yaw_warn_deg <= 0.0 || self.max_yaw_critical_deg < self.max_yaw_warn_deg {
            return Err(XtcSpecError::InvalidTolerance(
                "偏航角阈值须满足 0 < 告警 <= 严重".to_string(),
            ));
        }
        if self.max_delay_drift_warn_samples <= 0.0
            || self.max_delay_drift_critical_samples < self.max_delay_drift_warn_samples
        {
            return Err(XtcSpecError::InvalidTolerance(
                "采样延迟漂移阈值须满足 0 < 告警 <= 严重".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SweetSpotDeviationReport {
    pub level: SweetSpotAlertLevel,
    pub nominal_delays: DipolePathDelays,
    pub offset_delays: DipolePathDelays,
    pub left_delay_drift_samples: f64,
    pub right_delay_drift_samples: f64,
    pub max_abs_delay_drift_samples: f64,
    pub alerts: Vec<String>,
}

pub fn evaluate_sweet_spot_deviation(
    geometry: &DipoleGeometryConfig,
    offset: &HeadPoseOffset,
    tolerance: &SweetSpotTolerance,
) -> Result<SweetSpotDeviationReport, XtcSpecError> {
    tolerance.validate()?;
    let nominal_delays = compute_dipole_path_delays(geometry, &HeadPoseOffset::default())?;
    let offset_delays = compute_dipole_path_delays(geometry, offset)?;

    let left_delay_drift_samples =
        offset_delays.left_delay_samples - nominal_delays.left_delay_samples;
    let right_delay_drift_samples =
        offset_delays.right_delay_samples - nominal_delays.right_delay_samples;
    let max_abs_delay_drift_samples = left_delay_drift_samples
        .abs()
        .max(right_delay_drift_samples.abs());

    let mut level = SweetSpotAlertLevel::Optimal;
    let mut alerts = Vec::new();

    if offset.lateral_offset_m.abs() >= tolerance.max_lateral_critical_m {
        level = SweetSpotAlertLevel::Critical;
        alerts.push(format!(
            "严重：头部横向偏移 {:.3} m 超过临界阈值 {:.3} m，串扰抵消可能失效",
            offset.lateral_offset_m.abs(),
            tolerance.max_lateral_critical_m
        ));
    } else if offset.lateral_offset_m.abs() >= tolerance.max_lateral_warn_m {
        level = promote_level(level, SweetSpotAlertLevel::Warning);
        alerts.push(format!(
            "告警：头部横向偏移 {:.3} m 超过告警阈值 {:.3} m",
            offset.lateral_offset_m.abs(),
            tolerance.max_lateral_warn_m
        ));
    }

    if offset.axial_offset_m.abs() >= tolerance.max_axial_critical_m {
        level = SweetSpotAlertLevel::Critical;
        alerts.push(format!(
            "严重：头部纵向偏移 {:.3} m 超过临界阈值 {:.3} m",
            offset.axial_offset_m.abs(),
            tolerance.max_axial_critical_m
        ));
    } else if offset.axial_offset_m.abs() >= tolerance.max_axial_warn_m {
        level = promote_level(level, SweetSpotAlertLevel::Warning);
        alerts.push(format!(
            "告警：头部纵向偏移 {:.3} m 超过告警阈值 {:.3} m",
            offset.axial_offset_m.abs(),
            tolerance.max_axial_warn_m
        ));
    }

    if offset.yaw_deg.abs() >= tolerance.max_yaw_critical_deg {
        level = SweetSpotAlertLevel::Critical;
        alerts.push(format!(
            "严重：头部偏航角 {:.2}° 超过临界阈值 {:.2}°",
            offset.yaw_deg.abs(),
            tolerance.max_yaw_critical_deg
        ));
    } else if offset.yaw_deg.abs() >= tolerance.max_yaw_warn_deg {
        level = promote_level(level, SweetSpotAlertLevel::Warning);
        alerts.push(format!(
            "告警：头部偏航角 {:.2}° 超过告警阈值 {:.2}°",
            offset.yaw_deg.abs(),
            tolerance.max_yaw_warn_deg
        ));
    }

    if max_abs_delay_drift_samples >= tolerance.max_delay_drift_critical_samples {
        level = SweetSpotAlertLevel::Critical;
        alerts.push(format!(
            "严重：双耳延迟漂移 {:.3} 采样超过临界阈值 {:.3} 采样",
            max_abs_delay_drift_samples, tolerance.max_delay_drift_critical_samples
        ));
    } else if max_abs_delay_drift_samples >= tolerance.max_delay_drift_warn_samples {
        level = promote_level(level, SweetSpotAlertLevel::Warning);
        alerts.push(format!(
            "告警：双耳延迟漂移 {:.3} 采样超过告警阈值 {:.3} 采样",
            max_abs_delay_drift_samples, tolerance.max_delay_drift_warn_samples
        ));
    }

    Ok(SweetSpotDeviationReport {
        level,
        nominal_delays,
        offset_delays,
        left_delay_drift_samples,
        right_delay_drift_samples,
        max_abs_delay_drift_samples,
        alerts,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrequencyBandSpec {
    pub label: String,
    pub low_hz: f64,
    pub high_hz: f64,
    pub target_suppression_db: f64,
}

impl FrequencyBandSpec {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), XtcSpecError> {
        ensure_finite(sample_rate_hz, "采样率")?;
        ensure_finite(self.low_hz, "频段下限")?;
        ensure_finite(self.high_hz, "频段上限")?;
        ensure_finite(self.target_suppression_db, "目标串扰抑制深度")?;

        if self.label.trim().is_empty() {
            return Err(XtcSpecError::InvalidBandSpec(
                "频段名称不能为空".to_string(),
            ));
        }
        let nyquist = sample_rate_hz * 0.5;
        if self.low_hz <= 0.0 || self.high_hz <= self.low_hz || self.high_hz >= nyquist {
            return Err(XtcSpecError::InvalidFrequencyRange(format!(
                "频段 {} 范围 [{:.1}, {:.1}] Hz 必须在 (0, {:.1}) Hz 内",
                self.label, self.low_hz, self.high_hz, nyquist
            )));
        }
        if self.target_suppression_db < 0.0 {
            return Err(XtcSpecError::InvalidBandSpec(format!(
                "频段 {} 目标抑制深度不能为负数",
                self.label
            )));
        }
        Ok(())
    }
}

pub fn default_dipole_assessment_bands() -> Vec<FrequencyBandSpec> {
    vec![
        FrequencyBandSpec {
            label: "01_超低频".to_string(),
            low_hz: 40.0,
            high_hz: 120.0,
            target_suppression_db: 0.5,
        },
        FrequencyBandSpec {
            label: "02_低中频".to_string(),
            low_hz: 120.0,
            high_hz: 500.0,
            target_suppression_db: 4.0,
        },
        FrequencyBandSpec {
            label: "03_核心中频".to_string(),
            low_hz: 500.0,
            high_hz: 3_000.0,
            target_suppression_db: 12.0,
        },
        FrequencyBandSpec {
            label: "04_中高频".to_string(),
            low_hz: 3_000.0,
            high_hz: 7_000.0,
            target_suppression_db: 6.0,
        },
        FrequencyBandSpec {
            label: "05_极高频".to_string(),
            low_hz: 7_000.0,
            high_hz: 16_000.0,
            target_suppression_db: 1.0,
        },
    ]
}

#[derive(Debug, Clone, PartialEq)]
pub struct BandSuppressionMetric {
    pub band_label: String,
    pub low_hz: f64,
    pub high_hz: f64,
    pub center_hz: f64,
    pub mean_suppression_db: f64,
    pub min_suppression_db: f64,
    pub max_suppression_db: f64,
    pub max_raw_boost_db: f64,
    pub max_clamped_boost_db: f64,
    pub peak_beta: f64,
    pub gain_guard_triggered: bool,
    pub meets_target: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct XtcEvaluationReport {
    pub geometry: DipoleGeometryConfig,
    pub delays: DipolePathDelays,
    pub ringing_freq_hz: f64,
    pub sweet_spot: SweetSpotDeviationReport,
    pub band_metrics: BTreeMap<String, BandSuppressionMetric>,
    pub passing_bands: BTreeSet<String>,
    pub failing_bands: BTreeSet<String>,
    pub overall_mean_suppression_db: f64,
    pub global_max_raw_boost_db: f64,
    pub global_max_clamped_boost_db: f64,
    pub any_gain_guard_triggered: bool,
    pub summary_lines: Vec<String>,
}

pub fn build_xtc_evaluation_report(
    geometry: &DipoleGeometryConfig,
    offset: &HeadPoseOffset,
    tolerance: &SweetSpotTolerance,
    regularization: &TikhonovRegularizationConfig,
    bands: &[FrequencyBandSpec],
) -> Result<XtcEvaluationReport, XtcSpecError> {
    if bands.is_empty() {
        return Err(XtcSpecError::InvalidBandSpec(
            "至少需要一个评估频段".to_string(),
        ));
    }
    regularization.validate(geometry.sample_rate_hz)?;
    let sweet_spot = evaluate_sweet_spot_deviation(geometry, offset, tolerance)?;
    let delays = sweet_spot.offset_delays.clone();

    let mut band_metrics = BTreeMap::new();
    let mut passing_bands = BTreeSet::new();
    let mut failing_bands = BTreeSet::new();

    let mut sum_mean_suppression = 0.0;
    let mut global_max_raw_boost_db = f64::NEG_INFINITY;
    let mut global_max_clamped_boost_db = f64::NEG_INFINITY;
    let mut any_gain_guard_triggered = false;

    for band in bands {
        band.validate(geometry.sample_rate_hz)?;
        if band_metrics.contains_key(&band.label) {
            return Err(XtcSpecError::InvalidBandSpec(format!(
                "频段名称重复：{}",
                band.label
            )));
        }

        let log_lo = band.low_hz.ln();
        let log_hi = band.high_hz.ln();
        let mut sum_sup = 0.0;
        let mut min_sup = f64::INFINITY;
        let mut max_sup = f64::NEG_INFINITY;
        let mut max_raw_boost = f64::NEG_INFINITY;
        let mut max_clamped_boost = f64::NEG_INFINITY;
        let mut peak_beta = 0.0_f64;
        let mut band_guard_triggered = false;

        for idx in 0..SAMPLES_PER_BAND {
            let t = (idx as f64) / ((SAMPLES_PER_BAND - 1) as f64);
            let freq = (log_lo + (log_hi - log_lo) * t).exp();
            let point =
                evaluate_frequency_point(&delays, regularization, geometry.sample_rate_hz, freq)?;
            sum_sup += point.suppression_db;
            min_sup = min_sup.min(point.suppression_db);
            max_sup = max_sup.max(point.suppression_db);
            max_raw_boost = max_raw_boost.max(point.raw_boost_db);
            max_clamped_boost = max_clamped_boost.max(point.clamped_boost_db);
            peak_beta = peak_beta.max(point.beta);
            if point.gain_guard_triggered {
                band_guard_triggered = true;
            }
        }

        let mean_suppression_db = sum_sup / (SAMPLES_PER_BAND as f64);
        let meets_target = mean_suppression_db >= band.target_suppression_db;
        let center_hz = (band.low_hz * band.high_hz).sqrt();

        if meets_target {
            passing_bands.insert(band.label.clone());
        } else {
            failing_bands.insert(band.label.clone());
        }

        sum_mean_suppression += mean_suppression_db;
        global_max_raw_boost_db = global_max_raw_boost_db.max(max_raw_boost);
        global_max_clamped_boost_db = global_max_clamped_boost_db.max(max_clamped_boost);
        if band_guard_triggered {
            any_gain_guard_triggered = true;
        }

        band_metrics.insert(
            band.label.clone(),
            BandSuppressionMetric {
                band_label: band.label.clone(),
                low_hz: band.low_hz,
                high_hz: band.high_hz,
                center_hz,
                mean_suppression_db,
                min_suppression_db: min_sup,
                max_suppression_db: max_sup,
                max_raw_boost_db: max_raw_boost,
                max_clamped_boost_db: max_clamped_boost,
                peak_beta,
                gain_guard_triggered: band_guard_triggered,
                meets_target,
            },
        );
    }

    let overall_mean_suppression_db = sum_mean_suppression / (band_metrics.len() as f64);
    let mut summary_lines = vec![
        format!(
            "偶极子夹角 {:.1}°，双耳间距 {:.3} m，扬声器距离 {:.2} m，振铃频率 {:.1} Hz",
            geometry.speaker_span_angle_deg,
            geometry.ear_spacing_m,
            geometry.speaker_distance_m,
            delays.ringing_freq_hz
        ),
        format!(
            "采样延迟：左声道 {:.3} 采样，右声道 {:.3} 采样；最大漂移 {:.3} 采样",
            delays.left_delay_samples,
            delays.right_delay_samples,
            sweet_spot.max_abs_delay_drift_samples
        ),
        format!(
            "频段通过：{}/{}，全局平均抑制 {:.2} dB，峰值增益护栏上限 {:.2} dB",
            passing_bands.len(),
            band_metrics.len(),
            overall_mean_suppression_db,
            regularization.max_boost_db
        ),
    ];

    if any_gain_guard_triggered {
        summary_lines.push("已触发增益爆炸护栏，系统已自动执行幅值限幅".to_string());
    }

    for alert in &sweet_spot.alerts {
        summary_lines.push(alert.clone());
    }

    Ok(XtcEvaluationReport {
        geometry: geometry.clone(),
        ringing_freq_hz: delays.ringing_freq_hz,
        delays,
        sweet_spot,
        band_metrics,
        passing_bands,
        failing_bands,
        overall_mean_suppression_db,
        global_max_raw_boost_db,
        global_max_clamped_boost_db,
        any_gain_guard_triggered,
        summary_lines,
    })
}

fn euclidean_dist(a: (f64, f64), b: (f64, f64)) -> f64 {
    let dx = a.0 - b.0;
    let dy = a.1 - b.1;
    (dx * dx + dy * dy).sqrt()
}

fn ensure_finite(value: f64, label: &str) -> Result<(), XtcSpecError> {
    if !value.is_finite() {
        return Err(XtcSpecError::NonFiniteInput(format!(
            "{label} 包含 NaN 或无穷大数值"
        )));
    }
    Ok(())
}

fn promote_level(current: SweetSpotAlertLevel, next: SweetSpotAlertLevel) -> SweetSpotAlertLevel {
    match (current, next) {
        (SweetSpotAlertLevel::Critical, _) | (_, SweetSpotAlertLevel::Critical) => {
            SweetSpotAlertLevel::Critical
        }
        (SweetSpotAlertLevel::Warning, _) | (_, SweetSpotAlertLevel::Warning) => {
            SweetSpotAlertLevel::Warning
        }
        _ => SweetSpotAlertLevel::Optimal,
    }
}

#[cfg(test)]
mod tests;
