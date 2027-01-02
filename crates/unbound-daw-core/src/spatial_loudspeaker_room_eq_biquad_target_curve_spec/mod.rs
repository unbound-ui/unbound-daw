use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoomEqSpecError {
    InvalidSampleRate(String),
    InvalidParameter(String),
    InvalidChannel(String),
    InvalidResponse(String),
    InvalidTargetCurve(String),
    InvalidBiquad(String),
    UnstableFilter(String),
    MissingChannel(String),
}

impl fmt::Display for RoomEqSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(msg) => write!(f, "采样率无效：{msg}"),
            Self::InvalidParameter(msg) => write!(f, "参数无效：{msg}"),
            Self::InvalidChannel(msg) => write!(f, "监听声道无效：{msg}"),
            Self::InvalidResponse(msg) => write!(f, "频响数据无效：{msg}"),
            Self::InvalidTargetCurve(msg) => write!(f, "目标曲线无效：{msg}"),
            Self::InvalidBiquad(msg) => write!(f, "双二阶滤波器参数无效：{msg}"),
            Self::UnstableFilter(msg) => write!(f, "双二阶滤波器不稳定：{msg}"),
            Self::MissingChannel(msg) => write!(f, "缺少监听声道数据：{msg}"),
        }
    }
}

impl std::error::Error for RoomEqSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonitorChannel {
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftRear,
    RightRear,
    LeftTopFront,
    RightTopFront,
    LeftTopRear,
    RightTopRear,
}

impl MonitorChannel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "左前置",
            Self::Right => "右前置",
            Self::Center => "中置",
            Self::Lfe => "低频效果",
            Self::LeftSurround => "左环绕",
            Self::RightSurround => "右环绕",
            Self::LeftRear => "左后环绕",
            Self::RightRear => "右后环绕",
            Self::LeftTopFront => "左前上方",
            Self::RightTopFront => "右前上方",
            Self::LeftTopRear => "左后上方",
            Self::RightTopRear => "右后上方",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FreqResponsePoint {
    pub freq_hz: f64,
    pub mag_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SmoothingMode {
    None,
    OctaveFraction {
        denominator: u8,
    },
    VariableBassTreble {
        low_denom: u8,
        high_denom: u8,
        split_hz: f64,
    },
}

impl SmoothingMode {
    pub fn validate(&self) -> Result<(), RoomEqSpecError> {
        match *self {
            Self::None => Ok(()),
            Self::OctaveFraction { denominator } => {
                if !matches!(denominator, 1 | 2 | 3 | 6 | 12 | 24 | 48) {
                    return Err(RoomEqSpecError::InvalidParameter(
                        "倍频程平滑分母仅支持 1、2、3、6、12、24、48".to_string(),
                    ));
                }
                Ok(())
            }
            Self::VariableBassTreble {
                low_denom,
                high_denom,
                split_hz,
            } => {
                if !matches!(low_denom, 1 | 2 | 3 | 6 | 12 | 24 | 48)
                    || !matches!(high_denom, 1 | 2 | 3 | 6 | 12 | 24 | 48)
                {
                    return Err(RoomEqSpecError::InvalidParameter(
                        "分段平滑分母仅支持 1、2、3、6、12、24、48".to_string(),
                    ));
                }
                if !split_hz.is_finite() || split_hz <= 20.0 || split_hz >= 20000.0 {
                    return Err(RoomEqSpecError::InvalidParameter(
                        "分段平滑分界频率必须位于 20 Hz 至 20000 Hz 之间".to_string(),
                    ));
                }
                Ok(())
            }
        }
    }

    fn half_bandwidth_octaves(&self, freq_hz: f64) -> f64 {
        match *self {
            Self::None => 0.0,
            Self::OctaveFraction { denominator } => 0.5 / f64::from(denominator),
            Self::VariableBassTreble {
                low_denom,
                high_denom,
                split_hz,
            } => {
                let d = if freq_hz < split_hz {
                    low_denom
                } else {
                    high_denom
                };
                0.5 / f64::from(d)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelMeasurement {
    pub channel: MonitorChannel,
    pub points: Vec<FreqResponsePoint>,
}

impl ChannelMeasurement {
    pub fn validate(&self) -> Result<(), RoomEqSpecError> {
        validate_response_points(&self.points)
    }
}

fn validate_response_points(points: &[FreqResponsePoint]) -> Result<(), RoomEqSpecError> {
    if points.len() < 2 {
        return Err(RoomEqSpecError::InvalidResponse(
            "频响测量点数量不能少于 2 个".to_string(),
        ));
    }
    let mut prev_freq = 0.0;
    for (idx, pt) in points.iter().enumerate() {
        if !pt.freq_hz.is_finite() || pt.freq_hz <= 0.0 {
            return Err(RoomEqSpecError::InvalidResponse(format!(
                "第 {idx} 个测量点频率必须为正的有限值"
            )));
        }
        if !pt.mag_db.is_finite() {
            return Err(RoomEqSpecError::InvalidResponse(format!(
                "第 {idx} 个测量点幅值必须为有限分贝值"
            )));
        }
        if idx > 0 && pt.freq_hz <= prev_freq {
            return Err(RoomEqSpecError::InvalidResponse(
                "频响测量点频率必须严格递增".to_string(),
            ));
        }
        prev_freq = pt.freq_hz;
    }
    Ok(())
}

pub fn smooth_frequency_response(
    points: &[FreqResponsePoint],
    mode: &SmoothingMode,
) -> Result<Vec<FreqResponsePoint>, RoomEqSpecError> {
    validate_response_points(points)?;
    mode.validate()?;
    if matches!(mode, SmoothingMode::None) {
        return Ok(points.to_vec());
    }
    let mut smoothed = Vec::with_capacity(points.len());
    for pt in points {
        let half_oct = mode.half_bandwidth_octaves(pt.freq_hz);
        let ratio = 2.0_f64.powf(half_oct);
        let low_f = pt.freq_hz / ratio;
        let high_f = pt.freq_hz * ratio;
        let mut power_sum = 0.0;
        let mut weight_sum = 0.0;
        let log_center = pt.freq_hz.ln();
        let sigma = (ratio.ln() * 0.6).max(1.0e-6);
        for candidate in points {
            if candidate.freq_hz < low_f || candidate.freq_hz > high_f {
                continue;
            }
            let dist = candidate.freq_hz.ln() - log_center;
            let w = (-0.5 * (dist / sigma) * (dist / sigma)).exp();
            let linear_power = 10.0_f64.powf(candidate.mag_db / 10.0);
            power_sum += w * linear_power;
            weight_sum += w;
        }
        let avg_db = if weight_sum > 0.0 && power_sum > 0.0 {
            10.0 * (power_sum / weight_sum).log10()
        } else {
            pt.mag_db
        };
        smoothed.push(FreqResponsePoint {
            freq_hz: pt.freq_hz,
            mag_db: avg_db,
        });
    }
    Ok(smoothed)
}

#[derive(Debug, Clone, PartialEq)]
pub enum TargetCurvePreset {
    Flat {
        ref_level_db: f64,
    },
    XCurve {
        ref_level_db: f64,
        knee_hz: f64,
        slope_db_per_octave: f64,
    },
    BkHouseCurve {
        ref_level_db: f64,
        tilt_db_per_decade: f64,
        bass_shelf_db: f64,
        bass_corner_hz: f64,
    },
    Custom {
        points: Vec<FreqResponsePoint>,
    },
}

impl TargetCurvePreset {
    pub fn smpte_x_curve(ref_level_db: f64) -> Self {
        Self::XCurve {
            ref_level_db,
            knee_hz: 2000.0,
            slope_db_per_octave: -3.0,
        }
    }

    pub fn bk_default(ref_level_db: f64) -> Self {
        Self::BkHouseCurve {
            ref_level_db,
            tilt_db_per_decade: -1.5,
            bass_shelf_db: 2.5,
            bass_corner_hz: 120.0,
        }
    }

    pub fn validate(&self) -> Result<(), RoomEqSpecError> {
        match self {
            Self::Flat { ref_level_db } => {
                if !ref_level_db.is_finite() {
                    return Err(RoomEqSpecError::InvalidTargetCurve(
                        "平直目标曲线基准电平必须为有限值".to_string(),
                    ));
                }
                Ok(())
            }
            Self::XCurve {
                ref_level_db,
                knee_hz,
                slope_db_per_octave,
            } => {
                if !ref_level_db.is_finite() {
                    return Err(RoomEqSpecError::InvalidTargetCurve(
                        "X-Curve 基准电平必须为有限值".to_string(),
                    ));
                }
                if !knee_hz.is_finite() || *knee_hz <= 200.0 || *knee_hz >= 16000.0 {
                    return Err(RoomEqSpecError::InvalidTargetCurve(
                        "X-Curve 拐点频率必须位于 200 Hz 至 16000 Hz 之间".to_string(),
                    ));
                }
                if !slope_db_per_octave.is_finite()
                    || *slope_db_per_octave > 0.0
                    || *slope_db_per_octave < -12.0
                {
                    return Err(RoomEqSpecError::InvalidTargetCurve(
                        "X-Curve 滚降斜率必须位于 -12 至 0 dB/倍频程之间".to_string(),
                    ));
                }
                Ok(())
            }
            Self::BkHouseCurve {
                ref_level_db,
                tilt_db_per_decade,
                bass_shelf_db,
                bass_corner_hz,
            } => {
                if !ref_level_db.is_finite() {
                    return Err(RoomEqSpecError::InvalidTargetCurve(
                        "B&K 目标曲线基准电平必须为有限值".to_string(),
                    ));
                }
                if !tilt_db_per_decade.is_finite()
                    || *tilt_db_per_decade > 0.0
                    || *tilt_db_per_decade < -10.0
                {
                    return Err(RoomEqSpecError::InvalidTargetCurve(
                        "B&K 目标曲线倾斜斜率必须位于 -10 至 0 dB/十倍频之间".to_string(),
                    ));
                }
                if !bass_shelf_db.is_finite() || *bass_shelf_db < -6.0 || *bass_shelf_db > 12.0 {
                    return Err(RoomEqSpecError::InvalidTargetCurve(
                        "B&K 低频搁架抬升必须位于 -6 至 12 dB 之间".to_string(),
                    ));
                }
                if !bass_corner_hz.is_finite() || *bass_corner_hz < 20.0 || *bass_corner_hz > 500.0
                {
                    return Err(RoomEqSpecError::InvalidTargetCurve(
                        "B&K 低频转角频率必须位于 20 Hz 至 500 Hz 之间".to_string(),
                    ));
                }
                Ok(())
            }
            Self::Custom { points } => validate_response_points(points).map_err(|_| {
                RoomEqSpecError::InvalidTargetCurve(
                    "自定义目标曲线控制点至少需要 2 个且频率严格递增".to_string(),
                )
            }),
        }
    }

    pub fn eval_db(&self, freq_hz: f64) -> Result<f64, RoomEqSpecError> {
        self.validate()?;
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return Err(RoomEqSpecError::InvalidParameter(
                "评估频率必须为正的有限值".to_string(),
            ));
        }
        match self {
            Self::Flat { ref_level_db } => Ok(*ref_level_db),
            Self::XCurve {
                ref_level_db,
                knee_hz,
                slope_db_per_octave,
            } => {
                if freq_hz <= *knee_hz {
                    Ok(*ref_level_db)
                } else {
                    let octaves = (freq_hz / *knee_hz).log2();
                    let extra = if freq_hz > 10000.0 {
                        (freq_hz / 10000.0).log2() * (*slope_db_per_octave)
                    } else {
                        0.0
                    };
                    Ok(*ref_level_db + octaves * (*slope_db_per_octave) + extra)
                }
            }
            Self::BkHouseCurve {
                ref_level_db,
                tilt_db_per_decade,
                bass_shelf_db,
                bass_corner_hz,
            } => {
                let decades = (freq_hz / 1000.0).log10();
                let tilt = decades * (*tilt_db_per_decade);
                let ratio = freq_hz / *bass_corner_hz;
                let shelf = *bass_shelf_db / (1.0 + ratio * ratio);
                Ok(*ref_level_db + tilt + shelf)
            }
            Self::Custom { points } => Ok(interpolate_log_db(points, freq_hz)),
        }
    }
}

fn interpolate_log_db(points: &[FreqResponsePoint], freq_hz: f64) -> f64 {
    if freq_hz <= points[0].freq_hz {
        return points[0].mag_db;
    }
    let last_idx = points.len() - 1;
    if freq_hz >= points[last_idx].freq_hz {
        return points[last_idx].mag_db;
    }
    let log_f = freq_hz.ln();
    for pair in points.windows(2) {
        let a = pair[0];
        let b = pair[1];
        if freq_hz >= a.freq_hz && freq_hz <= b.freq_hz {
            let t = (log_f - a.freq_hz.ln()) / (b.freq_hz.ln() - a.freq_hz.ln());
            return a.mag_db + t * (b.mag_db - a.mag_db);
        }
    }
    points[last_idx].mag_db
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetDeviationReport {
    pub channel: MonitorChannel,
    pub rms_error_db: f64,
    pub max_peak_error_db: f64,
    pub max_dip_error_db: f64,
    pub mean_signed_error_db: f64,
    pub max_abs_error_hz: f64,
    pub point_errors_db: Vec<FreqResponsePoint>,
}

pub fn evaluate_target_deviation(
    channel: MonitorChannel,
    measured: &[FreqResponsePoint],
    target: &TargetCurvePreset,
) -> Result<TargetDeviationReport, RoomEqSpecError> {
    validate_response_points(measured)?;
    target.validate()?;
    let mut sq_sum = 0.0;
    let mut signed_sum = 0.0;
    let mut max_peak = f64::NEG_INFINITY;
    let mut max_dip = f64::INFINITY;
    let mut max_abs = -1.0;
    let mut max_abs_hz = measured[0].freq_hz;
    let mut point_errors = Vec::with_capacity(measured.len());
    for pt in measured {
        let target_db = target.eval_db(pt.freq_hz)?;
        let err = pt.mag_db - target_db;
        sq_sum += err * err;
        signed_sum += err;
        if err > max_peak {
            max_peak = err;
        }
        if err < max_dip {
            max_dip = err;
        }
        if err.abs() > max_abs {
            max_abs = err.abs();
            max_abs_hz = pt.freq_hz;
        }
        point_errors.push(FreqResponsePoint {
            freq_hz: pt.freq_hz,
            mag_db: err,
        });
    }
    let count = measured.len() as f64;
    Ok(TargetDeviationReport {
        channel,
        rms_error_db: (sq_sum / count).sqrt(),
        max_peak_error_db: max_peak,
        max_dip_error_db: max_dip,
        mean_signed_error_db: signed_sum / count,
        max_abs_error_hz: max_abs_hz,
        point_errors_db: point_errors,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoostProtectionPolicy {
    pub max_boost_db: f64,
    pub max_cut_db: f64,
    pub min_eq_freq_hz: f64,
    pub max_eq_freq_hz: f64,
    pub protect_lf_boost_below_hz: f64,
    pub lf_max_boost_db: f64,
}

impl BoostProtectionPolicy {
    pub fn default_studio() -> Self {
        Self {
            max_boost_db: 6.0,
            max_cut_db: -12.0,
            min_eq_freq_hz: 20.0,
            max_eq_freq_hz: 20000.0,
            protect_lf_boost_below_hz: 60.0,
            lf_max_boost_db: 3.0,
        }
    }

    pub fn validate(&self) -> Result<(), RoomEqSpecError> {
        if !self.max_boost_db.is_finite() || self.max_boost_db < 0.0 || self.max_boost_db > 18.0 {
            return Err(RoomEqSpecError::InvalidParameter(
                "最大提升上限必须位于 0 至 18 dB 之间".to_string(),
            ));
        }
        if !self.max_cut_db.is_finite() || self.max_cut_db > 0.0 || self.max_cut_db < -30.0 {
            return Err(RoomEqSpecError::InvalidParameter(
                "最大衰减下限必须位于 -30 至 0 dB 之间".to_string(),
            ));
        }
        if !self.min_eq_freq_hz.is_finite()
            || !self.max_eq_freq_hz.is_finite()
            || self.min_eq_freq_hz <= 0.0
            || self.max_eq_freq_hz <= self.min_eq_freq_hz
        {
            return Err(RoomEqSpecError::InvalidParameter(
                "均衡频率范围无效，上限必须大于下限且均为正值".to_string(),
            ));
        }
        if !self.protect_lf_boost_below_hz.is_finite() || self.protect_lf_boost_below_hz < 0.0 {
            return Err(RoomEqSpecError::InvalidParameter(
                "低频保护截止频率必须为非负有限值".to_string(),
            ));
        }
        if !self.lf_max_boost_db.is_finite()
            || self.lf_max_boost_db < 0.0
            || self.lf_max_boost_db > self.max_boost_db
        {
            return Err(RoomEqSpecError::InvalidParameter(
                "低频最大提升上限必须位于 0 至全局最大提升上限之间".to_string(),
            ));
        }
        Ok(())
    }

    pub fn clamp_gain(
        &self,
        freq_hz: f64,
        requested_gain_db: f64,
    ) -> Result<ClampedGainResult, RoomEqSpecError> {
        self.validate()?;
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return Err(RoomEqSpecError::InvalidParameter(
                "频段中心频率必须为正的有限值".to_string(),
            ));
        }
        if !requested_gain_db.is_finite() {
            return Err(RoomEqSpecError::InvalidParameter(
                "请求增益必须为有限值".to_string(),
            ));
        }
        if freq_hz < self.min_eq_freq_hz || freq_hz > self.max_eq_freq_hz {
            return Ok(ClampedGainResult {
                requested_db: requested_gain_db,
                applied_db: 0.0,
                boost_clamped: requested_gain_db > 0.0,
                cut_clamped: requested_gain_db < 0.0,
                out_of_band: true,
            });
        }
        let effective_max_boost = if freq_hz < self.protect_lf_boost_below_hz {
            self.lf_max_boost_db
        } else {
            self.max_boost_db
        };
        if requested_gain_db > effective_max_boost {
            return Ok(ClampedGainResult {
                requested_db: requested_gain_db,
                applied_db: effective_max_boost,
                boost_clamped: true,
                cut_clamped: false,
                out_of_band: false,
            });
        }
        if requested_gain_db < self.max_cut_db {
            return Ok(ClampedGainResult {
                requested_db: requested_gain_db,
                applied_db: self.max_cut_db,
                boost_clamped: false,
                cut_clamped: true,
                out_of_band: false,
            });
        }
        Ok(ClampedGainResult {
            requested_db: requested_gain_db,
            applied_db: requested_gain_db,
            boost_clamped: false,
            cut_clamped: false,
            out_of_band: false,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClampedGainResult {
    pub requested_db: f64,
    pub applied_db: f64,
    pub boost_clamped: bool,
    pub cut_clamped: bool,
    pub out_of_band: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BiquadFilterKind {
    Peaking,
    LowShelf,
    HighShelf,
    LowPass,
    HighPass,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadBandSpec {
    pub kind: BiquadFilterKind,
    pub freq_hz: f64,
    pub gain_db: f64,
    pub q: f64,
}

impl BiquadBandSpec {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), RoomEqSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        let nyquist = sample_rate_hz * 0.5;
        if !self.freq_hz.is_finite() || self.freq_hz <= 0.0 || self.freq_hz >= nyquist {
            return Err(RoomEqSpecError::InvalidBiquad(
                "滤波器中心频率必须严格位于 0 与奈奎斯特频率之间".to_string(),
            ));
        }
        if !self.gain_db.is_finite() || self.gain_db.abs() > 36.0 {
            return Err(RoomEqSpecError::InvalidBiquad(
                "滤波器增益绝对值不能超过 36 dB".to_string(),
            ));
        }
        if !self.q.is_finite() || self.q <= 0.05 || self.q > 30.0 {
            return Err(RoomEqSpecError::InvalidBiquad(
                "滤波器 Q 值必须位于 0.05 至 30.0 之间".to_string(),
            ));
        }
        Ok(())
    }
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), RoomEqSpecError> {
    if !sample_rate_hz.is_finite() || sample_rate_hz < 8000.0 || sample_rate_hz > 384000.0 {
        return Err(RoomEqSpecError::InvalidSampleRate(
            "采样率必须位于 8000 Hz 至 384000 Hz 之间".to_string(),
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadStabilityReport {
    pub is_stable: bool,
    pub is_finite: bool,
    pub jury_c1_ok: bool,
    pub jury_c2_ok: bool,
    pub jury_c3_ok: bool,
    pub max_pole_radius: f64,
    pub stability_margin: f64,
}

impl BiquadCoeffs {
    pub fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn from_band(spec: &BiquadBandSpec, sample_rate_hz: f64) -> Result<Self, RoomEqSpecError> {
        spec.validate(sample_rate_hz)?;
        let omega = 2.0 * PI * spec.freq_hz / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * spec.q);
        let a_lin = 10.0_f64.powf(spec.gain_db / 40.0);
        let (b0, b1, b2, a0, a1, a2) = match spec.kind {
            BiquadFilterKind::Peaking => (
                1.0 + alpha * a_lin,
                -2.0 * cos_w,
                1.0 - alpha * a_lin,
                1.0 + alpha / a_lin,
                -2.0 * cos_w,
                1.0 - alpha / a_lin,
            ),
            BiquadFilterKind::LowShelf => {
                let two_sqrt_a_alpha = 2.0 * a_lin.sqrt() * alpha;
                (
                    a_lin * ((a_lin + 1.0) - (a_lin - 1.0) * cos_w + two_sqrt_a_alpha),
                    2.0 * a_lin * ((a_lin - 1.0) - (a_lin + 1.0) * cos_w),
                    a_lin * ((a_lin + 1.0) - (a_lin - 1.0) * cos_w - two_sqrt_a_alpha),
                    (a_lin + 1.0) + (a_lin - 1.0) * cos_w + two_sqrt_a_alpha,
                    -2.0 * ((a_lin - 1.0) + (a_lin + 1.0) * cos_w),
                    (a_lin + 1.0) + (a_lin - 1.0) * cos_w - two_sqrt_a_alpha,
                )
            }
            BiquadFilterKind::HighShelf => {
                let two_sqrt_a_alpha = 2.0 * a_lin.sqrt() * alpha;
                (
                    a_lin * ((a_lin + 1.0) + (a_lin - 1.0) * cos_w + two_sqrt_a_alpha),
                    -2.0 * a_lin * ((a_lin - 1.0) + (a_lin + 1.0) * cos_w),
                    a_lin * ((a_lin + 1.0) + (a_lin - 1.0) * cos_w - two_sqrt_a_alpha),
                    (a_lin + 1.0) - (a_lin - 1.0) * cos_w + two_sqrt_a_alpha,
                    2.0 * ((a_lin - 1.0) - (a_lin + 1.0) * cos_w),
                    (a_lin + 1.0) - (a_lin - 1.0) * cos_w - two_sqrt_a_alpha,
                )
            }
            BiquadFilterKind::LowPass => (
                (1.0 - cos_w) * 0.5,
                1.0 - cos_w,
                (1.0 - cos_w) * 0.5,
                1.0 + alpha,
                -2.0 * cos_w,
                1.0 - alpha,
            ),
            BiquadFilterKind::HighPass => (
                (1.0 + cos_w) * 0.5,
                -(1.0 + cos_w),
                (1.0 + cos_w) * 0.5,
                1.0 + alpha,
                -2.0 * cos_w,
                1.0 - alpha,
            ),
        };
        if !a0.is_finite() || a0.abs() < 1.0e-12 {
            return Err(RoomEqSpecError::InvalidBiquad(
                "双二阶分母归一化系数 a0 接近零或非有限值".to_string(),
            ));
        }
        let coeffs = Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        };
        coeffs.validate_stable()?;
        Ok(coeffs)
    }

    pub fn stability_report(&self) -> BiquadStabilityReport {
        let is_finite = self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite();
        if !is_finite {
            return BiquadStabilityReport {
                is_stable: false,
                is_finite: false,
                jury_c1_ok: false,
                jury_c2_ok: false,
                jury_c3_ok: false,
                max_pole_radius: f64::INFINITY,
                stability_margin: f64::NEG_INFINITY,
            };
        }
        let jury_c1_ok = self.a2.abs() < 1.0;
        let jury_c2_ok = 1.0 + self.a1 + self.a2 > 0.0;
        let jury_c3_ok = 1.0 - self.a1 + self.a2 > 0.0;
        let disc = self.a1 * self.a1 - 4.0 * self.a2;
        let max_pole_radius = if disc <= 0.0 {
            self.a2.abs().sqrt()
        } else {
            let s = disc.sqrt();
            let r1 = ((-self.a1 + s) * 0.5).abs();
            let r2 = ((-self.a1 - s) * 0.5).abs();
            r1.max(r2)
        };
        let stability_margin = 1.0 - max_pole_radius;
        let is_stable = jury_c1_ok && jury_c2_ok && jury_c3_ok && max_pole_radius < 1.0;
        BiquadStabilityReport {
            is_stable,
            is_finite: true,
            jury_c1_ok,
            jury_c2_ok,
            jury_c3_ok,
            max_pole_radius,
            stability_margin,
        }
    }

    pub fn validate_stable(&self) -> Result<BiquadStabilityReport, RoomEqSpecError> {
        let report = self.stability_report();
        if !report.is_finite {
            return Err(RoomEqSpecError::UnstableFilter(
                "双二阶系数包含 NaN 或无穷大".to_string(),
            ));
        }
        if !report.is_stable {
            return Err(RoomEqSpecError::UnstableFilter(format!(
                "极点半径 {:.6} 超出单位圆或未通过朱利稳定性判据",
                report.max_pole_radius
            )));
        }
        Ok(report)
    }

    fn eval_complex(
        &self,
        freq_hz: f64,
        sample_rate_hz: f64,
    ) -> Result<(f64, f64), RoomEqSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        if !freq_hz.is_finite() || freq_hz < 0.0 || freq_hz > sample_rate_hz * 0.5 {
            return Err(RoomEqSpecError::InvalidParameter(
                "频响评估频率超出有效奈奎斯特范围".to_string(),
            ));
        }
        let w = 2.0 * PI * freq_hz / sample_rate_hz;
        let c1 = w.cos();
        let s1 = -w.sin();
        let c2 = (2.0 * w).cos();
        let s2 = -(2.0 * w).sin();
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = self.b1 * s1 + self.b2 * s2;
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = self.a1 * s1 + self.a2 * s2;
        let den_sq = den_re * den_re + den_im * den_im;
        if den_sq <= 1.0e-24 {
            return Err(RoomEqSpecError::UnstableFilter(
                "目标频点分母响应接近零，存在极点共振发散".to_string(),
            ));
        }
        let re = (num_re * den_re + num_im * den_im) / den_sq;
        let im = (num_im * den_re - num_re * den_im) / den_sq;
        Ok((re, im))
    }

    pub fn eval_mag_db(&self, freq_hz: f64, sample_rate_hz: f64) -> Result<f64, RoomEqSpecError> {
        let (re, im) = self.eval_complex(freq_hz, sample_rate_hz)?;
        let mag = (re * re + im * im).sqrt().max(1.0e-12);
        Ok(20.0 * mag.log10())
    }

    pub fn eval_phase_rad(
        &self,
        freq_hz: f64,
        sample_rate_hz: f64,
    ) -> Result<f64, RoomEqSpecError> {
        let (re, im) = self.eval_complex(freq_hz, sample_rate_hz)?;
        Ok(im.atan2(re))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BiquadCascade {
    pub sample_rate_hz: f64,
    pub stages: Vec<BiquadCoeffs>,
    pub band_specs: Vec<BiquadBandSpec>,
}

impl BiquadCascade {
    pub fn from_bands(
        sample_rate_hz: f64,
        band_specs: Vec<BiquadBandSpec>,
    ) -> Result<Self, RoomEqSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        let mut stages = Vec::with_capacity(band_specs.len());
        for spec in &band_specs {
            let coeffs = BiquadCoeffs::from_band(spec, sample_rate_hz)?;
            stages.push(coeffs);
        }
        Ok(Self {
            sample_rate_hz,
            stages,
            band_specs,
        })
    }

    pub fn validate_all_stable(&self) -> Result<Vec<BiquadStabilityReport>, RoomEqSpecError> {
        let mut reports = Vec::with_capacity(self.stages.len());
        for stage in &self.stages {
            reports.push(stage.validate_stable()?);
        }
        Ok(reports)
    }

    pub fn eval_mag_db(&self, freq_hz: f64) -> Result<f64, RoomEqSpecError> {
        let mut total_db = 0.0;
        for stage in &self.stages {
            total_db += stage.eval_mag_db(freq_hz, self.sample_rate_hz)?;
        }
        Ok(total_db)
    }

    pub fn peak_boost_db(&self, eval_freqs_hz: &[f64]) -> Result<(f64, f64), RoomEqSpecError> {
        if eval_freqs_hz.is_empty() {
            return Err(RoomEqSpecError::InvalidParameter(
                "峰值评估频率网格不能为空".to_string(),
            ));
        }
        let mut best_db = f64::NEG_INFINITY;
        let mut best_hz = eval_freqs_hz[0];
        for &f in eval_freqs_hz {
            let db = self.eval_mag_db(f)?;
            if db > best_db {
                best_db = db;
                best_hz = f;
            }
        }
        Ok((best_db.max(0.0), best_hz))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroupHeadroomCompensation {
    pub ceiling_db: f64,
    pub per_channel_peak_boost_db: BTreeMap<MonitorChannel, f64>,
    pub worst_channel: MonitorChannel,
    pub worst_peak_boost_db: f64,
    pub global_trim_db: f64,
    pub global_trim_linear: f64,
    pub post_trim_max_peak_db: f64,
}

pub fn compute_group_headroom(
    cascades: &BTreeMap<MonitorChannel, BiquadCascade>,
    eval_freqs_hz: &[f64],
    ceiling_db: f64,
) -> Result<GroupHeadroomCompensation, RoomEqSpecError> {
    if cascades.is_empty() {
        return Err(RoomEqSpecError::MissingChannel(
            "整组余量补偿至少需要一个监听声道".to_string(),
        ));
    }
    if eval_freqs_hz.is_empty() {
        return Err(RoomEqSpecError::InvalidParameter(
            "整组余量评估频率网格不能为空".to_string(),
        ));
    }
    if !ceiling_db.is_finite() || ceiling_db > 0.0 || ceiling_db < -24.0 {
        return Err(RoomEqSpecError::InvalidParameter(
            "目标余量天花板必须位于 -24 至 0 dB 之间".to_string(),
        ));
    }
    let mut per_channel_peak = BTreeMap::new();
    let mut worst_channel: Option<MonitorChannel> = None;
    let mut worst_peak_db = f64::NEG_INFINITY;
    for (&ch, cascade) in cascades {
        let (peak_db, _) = cascade.peak_boost_db(eval_freqs_hz)?;
        per_channel_peak.insert(ch, peak_db);
        if peak_db > worst_peak_db {
            worst_peak_db = peak_db;
            worst_channel = Some(ch);
        }
    }
    let selected_worst = match worst_channel {
        Some(ch) => ch,
        None => {
            return Err(RoomEqSpecError::MissingChannel(
                "未能确定整组最大提升声道".to_string(),
            ));
        }
    };
    let required_trim = ceiling_db - worst_peak_db;
    let global_trim_db = required_trim.min(0.0);
    let global_trim_linear = 10.0_f64.powf(global_trim_db / 20.0);
    let post_trim_max_peak_db = worst_peak_db + global_trim_db;
    Ok(GroupHeadroomCompensation {
        ceiling_db,
        per_channel_peak_boost_db: per_channel_peak,
        worst_channel: selected_worst,
        worst_peak_boost_db: worst_peak_db,
        global_trim_db,
        global_trim_linear,
        post_trim_max_peak_db,
    })
}

pub fn build_log_frequency_grid(
    min_hz: f64,
    max_hz: f64,
    count: usize,
) -> Result<Vec<f64>, RoomEqSpecError> {
    if !min_hz.is_finite() || !max_hz.is_finite() || min_hz <= 0.0 || max_hz <= min_hz {
        return Err(RoomEqSpecError::InvalidParameter(
            "对数频率网格上下界必须为正且上限大于下限".to_string(),
        ));
    }
    if count < 2 {
        return Err(RoomEqSpecError::InvalidParameter(
            "对数频率网格点数不能少于 2 个".to_string(),
        ));
    }
    let log_min = min_hz.ln();
    let log_max = max_hz.ln();
    let step = (log_max - log_min) / (count - 1) as f64;
    let mut freqs = Vec::with_capacity(count);
    for idx in 0..count {
        freqs.push((log_min + step * idx as f64).exp());
    }
    Ok(freqs)
}

pub fn design_correction_bands(
    deviation: &TargetDeviationReport,
    center_freqs_hz: &[f64],
    q: f64,
) -> Result<Vec<BiquadBandSpec>, RoomEqSpecError> {
    validate_response_points(&deviation.point_errors_db)?;
    if center_freqs_hz.is_empty() {
        return Err(RoomEqSpecError::InvalidParameter(
            "校正频段中心频率列表不能为空".to_string(),
        ));
    }
    if !q.is_finite() || q <= 0.05 || q > 30.0 {
        return Err(RoomEqSpecError::InvalidParameter(
            "校正频段 Q 值必须位于 0.05 至 30.0 之间".to_string(),
        ));
    }
    let mut bands = Vec::with_capacity(center_freqs_hz.len());
    for &freq_hz in center_freqs_hz {
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return Err(RoomEqSpecError::InvalidParameter(
                "校正频段中心频率必须为正的有限值".to_string(),
            ));
        }
        let err_db = interpolate_log_db(&deviation.point_errors_db, freq_hz);
        bands.push(BiquadBandSpec {
            kind: BiquadFilterKind::Peaking,
            freq_hz,
            gain_db: -err_db,
            q,
        });
    }
    Ok(bands)
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomEqCalibrationSpec {
    pub sample_rate_hz: f64,
    pub smoothing: SmoothingMode,
    pub target_curve: TargetCurvePreset,
    pub protection: BoostProtectionPolicy,
    pub ceiling_db: f64,
    pub eval_freqs_hz: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelCalibrationResult {
    pub channel: MonitorChannel,
    pub smoothed_response: Vec<FreqResponsePoint>,
    pub deviation_before: TargetDeviationReport,
    pub deviation_after: TargetDeviationReport,
    pub raw_bands: Vec<BiquadBandSpec>,
    pub protected_bands: Vec<BiquadBandSpec>,
    pub clamped_band_count: usize,
    pub cascade: BiquadCascade,
    pub stability_reports: Vec<BiquadStabilityReport>,
    pub peak_boost_db: f64,
    pub peak_boost_freq_hz: f64,
    pub trim_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomEqCalibrationReport {
    pub channels: BTreeMap<MonitorChannel, ChannelCalibrationResult>,
    pub headroom: GroupHeadroomCompensation,
    pub all_stable: bool,
    pub all_boosts_protected: bool,
}

pub fn calibrate_room_eq(
    spec: &RoomEqCalibrationSpec,
    measurements: &[ChannelMeasurement],
    band_centers_hz: &[f64],
    band_q: f64,
) -> Result<RoomEqCalibrationReport, RoomEqSpecError> {
    validate_sample_rate(spec.sample_rate_hz)?;
    spec.smoothing.validate()?;
    spec.target_curve.validate()?;
    spec.protection.validate()?;
    if measurements.is_empty() {
        return Err(RoomEqSpecError::MissingChannel(
            "校准输入缺少监听声道测量数据".to_string(),
        ));
    }
    if spec.eval_freqs_hz.is_empty() {
        return Err(RoomEqSpecError::InvalidParameter(
            "评估频率网格不能为空".to_string(),
        ));
    }
    let mut seen = BTreeSet::new();
    let mut cascades = BTreeMap::new();
    let mut intermediate = BTreeMap::new();
    let mut all_stable = true;
    let mut all_boosts_protected = true;

    for m in measurements {
        if !seen.insert(m.channel) {
            return Err(RoomEqSpecError::InvalidChannel(format!(
                "监听声道 {} 存在重复测量数据",
                m.channel.label()
            )));
        }
        let smoothed = smooth_frequency_response(&m.points, &spec.smoothing)?;
        let dev_before = evaluate_target_deviation(m.channel, &smoothed, &spec.target_curve)?;
        let raw_bands = design_correction_bands(&dev_before, band_centers_hz, band_q)?;
        let mut protected_bands = Vec::with_capacity(raw_bands.len());
        let mut clamped_count = 0usize;
        for b in &raw_bands {
            let clamped = spec.protection.clamp_gain(b.freq_hz, b.gain_db)?;
            if clamped.boost_clamped || clamped.cut_clamped || clamped.out_of_band {
                clamped_count += 1;
            }
            let max_allowed = if b.freq_hz < spec.protection.protect_lf_boost_below_hz {
                spec.protection.lf_max_boost_db
            } else {
                spec.protection.max_boost_db
            };
            if clamped.applied_db > max_allowed + 1.0e-9 {
                all_boosts_protected = false;
            }
            protected_bands.push(BiquadBandSpec {
                kind: b.kind,
                freq_hz: b.freq_hz,
                gain_db: clamped.applied_db,
                q: b.q,
            });
        }
        let cascade = BiquadCascade::from_bands(spec.sample_rate_hz, protected_bands.clone())?;
        let stability_reports = cascade.validate_all_stable()?;
        if stability_reports.iter().any(|r| !r.is_stable) {
            all_stable = false;
        }
        let (peak_boost_db, peak_boost_freq_hz) = cascade.peak_boost_db(&spec.eval_freqs_hz)?;
        let mut corrected = Vec::with_capacity(smoothed.len());
        for pt in &smoothed {
            let eq_db = cascade.eval_mag_db(pt.freq_hz)?;
            corrected.push(FreqResponsePoint {
                freq_hz: pt.freq_hz,
                mag_db: pt.mag_db + eq_db,
            });
        }
        let dev_after = evaluate_target_deviation(m.channel, &corrected, &spec.target_curve)?;
        cascades.insert(m.channel, cascade.clone());
        intermediate.insert(
            m.channel,
            (
                smoothed,
                dev_before,
                dev_after,
                raw_bands,
                protected_bands,
                clamped_count,
                cascade,
                stability_reports,
                peak_boost_db,
                peak_boost_freq_hz,
            ),
        );
    }

    let headroom = compute_group_headroom(&cascades, &spec.eval_freqs_hz, spec.ceiling_db)?;
    let mut channels = BTreeMap::new();
    for (
        channel,
        (
            smoothed_response,
            deviation_before,
            deviation_after,
            raw_bands,
            protected_bands,
            clamped_band_count,
            cascade,
            stability_reports,
            peak_boost_db,
            peak_boost_freq_hz,
        ),
    ) in intermediate
    {
        channels.insert(
            channel,
            ChannelCalibrationResult {
                channel,
                smoothed_response,
                deviation_before,
                deviation_after,
                raw_bands,
                protected_bands,
                clamped_band_count,
                cascade,
                stability_reports,
                peak_boost_db,
                peak_boost_freq_hz,
                trim_db: headroom.global_trim_db,
            },
        );
    }

    Ok(RoomEqCalibrationReport {
        channels,
        headroom,
        all_stable,
        all_boosts_protected,
    })
}

#[cfg(test)]
mod tests;
