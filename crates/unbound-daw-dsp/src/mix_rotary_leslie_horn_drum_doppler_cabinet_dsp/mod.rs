#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f32 = core::f32::consts::PI;
const TAU: f32 = core::f32::consts::TAU;
const HALF_PI: f32 = core::f32::consts::FRAC_PI_2;
const LN2: f32 = core::f32::consts::LN_2;
const INV_LN2: f32 = core::f32::consts::LOG2_E;
const LN10: f32 = core::f32::consts::LN_10;
const INV_LN10: f32 = 0.434_294_48;
const SQRT2: f32 = core::f32::consts::SQRT_2;
const SPEED_OF_SOUND_MPS: f32 = 343.0;
const MIN_SAMPLE_RATE: f32 = 8_000.0;
const MAX_SAMPLE_RATE: f32 = 192_000.0;
const MIN_CROSSOVER_HZ: f32 = 250.0;
const MAX_CROSSOVER_HZ: f32 = 2_400.0;
const MAX_ROTOR_HZ: f32 = 16.0;
const MAX_TIME_CONSTANT_SEC: f32 = 25.0;
const MIN_TIME_CONSTANT_SEC: f32 = 0.05;
const MAX_DELAY_SAMPLES: usize = 2_048;
const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MAX_BLOCK_SAMPLES: usize = 1_024;
const EARLY_TAP_COUNT: usize = 4;
const CABINET_MODE_COUNT: usize = 4;
const DIFFUSION_STAGE_COUNT: usize = 2;
const TELEMETRY_HISTORY_LEN: usize = 16;
const OVERSAMPLE_FACTOR: usize = 2;
const MAX_MIC_DISTANCE_M: f32 = 3.0;
const MIN_MIC_DISTANCE_M: f32 = 0.08;
const MAX_DRIVE_DB: f32 = 36.0;
const MIN_OUTPUT_GAIN_DB: f32 = -48.0;
const MAX_OUTPUT_GAIN_DB: f32 = 18.0;
const MIN_BALANCE_DB: f32 = -24.0;
const MAX_BALANCE_DB: f32 = 24.0;
const MAX_STEREO_WIDTH: f32 = 2.0;
const MIN_DB_FLOOR: f32 = -120.0;
const EPSILON_F32: f32 = 1.0e-7;
const DENORMAL_GUARD: f32 = 1.0e-20;

#[inline]
fn is_finite_f32(x: f32) -> bool {
    (x.to_bits() & 0x7f80_0000) != 0x7f80_0000
}

#[inline]
fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

#[inline]
fn min_f32(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

#[inline]
fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

#[inline]
fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if !is_finite_f32(x) {
        return lo;
    }
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn sanitize_sample(x: f32) -> f32 {
    if !is_finite_f32(x) {
        0.0
    } else if abs_f32(x) < DENORMAL_GUARD {
        0.0
    } else {
        clamp_f32(x, -16.0, 16.0)
    }
}

#[inline]
fn floor_f32(x: f32) -> f32 {
    if !is_finite_f32(x) {
        return 0.0;
    }
    let truncated = x as i64 as f32;
    if truncated > x {
        truncated - 1.0
    } else {
        truncated
    }
}

#[inline]
fn wrap_phase_tau(phase: f32) -> f32 {
    if !is_finite_f32(phase) {
        return 0.0;
    }
    let cycles = floor_f32(phase / TAU);
    let mut wrapped = phase - cycles * TAU;
    if wrapped >= TAU {
        wrapped -= TAU;
    } else if wrapped < 0.0 {
        wrapped += TAU;
    }
    wrapped
}

#[inline]
fn wrap_phase_signed(phase: f32) -> f32 {
    let mut w = wrap_phase_tau(phase);
    if w > PI {
        w -= TAU;
    }
    w
}

#[inline]
fn sqrt_f32(x: f32) -> f32 {
    if !is_finite_f32(x) || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let half_bits = 0x1fc0_0000u32.wrapping_add(bits >> 1);
    let mut y = f32::from_bits(half_bits);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    max_f32(y, 0.0)
}

#[inline]
fn sin_poly_half_pi(x: f32) -> f32 {
    let x2 = x * x;
    let c3 = -0.166_666_67;
    let c5 = 0.008_333_334;
    let c7 = -0.000_198_412_7;
    let c9 = 0.000_002_755_731_9;
    x * (1.0 + x2 * (c3 + x2 * (c5 + x2 * (c7 + x2 * c9))))
}

#[inline]
fn cos_poly_half_pi(x: f32) -> f32 {
    let x2 = x * x;
    let c2 = -0.5;
    let c4 = 0.041_666_668;
    let c6 = -0.001_388_888_9;
    let c8 = 0.000_024_801_587;
    let c10 = -0.000_000_275_573_19;
    1.0 + x2 * (c2 + x2 * (c4 + x2 * (c6 + x2 * (c8 + x2 * c10))))
}

#[inline]
fn sincos_f32(angle: f32) -> (f32, f32) {
    let a = wrap_phase_signed(angle);
    if a > HALF_PI {
        let r = PI - a;
        (sin_poly_half_pi(r), -cos_poly_half_pi(r))
    } else if a < -HALF_PI {
        let r = -PI - a;
        (sin_poly_half_pi(r), -cos_poly_half_pi(r))
    } else {
        (sin_poly_half_pi(a), cos_poly_half_pi(a))
    }
}

#[inline]
fn sin_f32(angle: f32) -> f32 {
    sincos_f32(angle).0
}

#[cfg(test)]
#[inline]
fn cos_f32(angle: f32) -> f32 {
    sincos_f32(angle).1
}

#[cfg(test)]
#[inline]
fn tan_f32(angle: f32) -> f32 {
    let (s, c) = sincos_f32(angle);
    if abs_f32(c) < EPSILON_F32 {
        if s >= 0.0 { 1.0e6 } else { -1.0e6 }
    } else {
        s / c
    }
}

#[inline]
fn exp2_f32(x: f32) -> f32 {
    if !is_finite_f32(x) {
        return 1.0;
    }
    let xc = clamp_f32(x, -120.0, 120.0);
    let k = floor_f32(xc);
    let f = xc - k;
    let p = 1.0
        + f * (0.693_147_2
            + f * (0.240_226_5
                + f * (0.055_504_11 + f * (0.009_618_13 + f * (0.001_333_36 + f * 0.000_154_04)))));
    let exp_bits = ((k as i32) + 127) as u32;
    let scale = f32::from_bits(exp_bits << 23);
    p * scale
}

#[inline]
fn exp_f32(x: f32) -> f32 {
    exp2_f32(x * INV_LN2)
}

#[inline]
fn ln_f32(x: f32) -> f32 {
    if !is_finite_f32(x) || x <= 0.0 {
        return -80.0;
    }
    let bits = x.to_bits();
    let e = (((bits >> 23) & 0xff) as i32) - 127;
    let m_bits = (bits & 0x007f_ffff) | 0x3f80_0000;
    let m = f32::from_bits(m_bits);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let series = 2.0
        * t
        * (1.0 + t2 * (0.333_333_34 + t2 * (0.2 + t2 * (0.142_857_15 + t2 * 0.111_111_11))));
    (e as f32) * LN2 + series
}

#[inline]
fn log10_f32(x: f32) -> f32 {
    ln_f32(x) * INV_LN10
}

#[inline]
fn pow_f32(base: f32, exponent: f32) -> f32 {
    if base <= 0.0 || !is_finite_f32(base) || !is_finite_f32(exponent) {
        return 0.0;
    }
    exp_f32(exponent * ln_f32(base))
}

#[inline]
fn db_to_gain(db: f32) -> f32 {
    if !is_finite_f32(db) {
        return 1.0;
    }
    exp_f32(clamp_f32(db, MIN_DB_FLOOR, 48.0) * (LN10 * 0.05))
}

#[inline]
fn gain_to_db(gain: f32) -> f32 {
    let g = abs_f32(gain);
    if g <= 1.0e-6 {
        MIN_DB_FLOOR
    } else {
        max_f32(20.0 * log10_f32(g), MIN_DB_FLOOR)
    }
}

#[inline]
fn tanh_f32(x: f32) -> f32 {
    let xc = clamp_f32(x, -12.0, 12.0);
    if xc > 4.0 {
        return 1.0;
    }
    if xc < -4.0 {
        return -1.0;
    }
    let x2 = xc * xc;
    let num = xc * (135_135.0 + x2 * (17_325.0 + x2 * (378.0 + x2)));
    let den = 135_135.0 + x2 * (62_370.0 + x2 * (3_150.0 + x2 * 28.0));
    clamp_f32(num / den, -1.0, 1.0)
}

#[inline]
fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn lagrange4_interp(y0: f32, y1: f32, y2: f32, y3: f32, frac: f32) -> f32 {
    let f = clamp_f32(frac, 0.0, 1.0);
    let fp1 = f + 1.0;
    let fm1 = f - 1.0;
    let fm2 = f - 2.0;
    let w0 = -(f * fm1 * fm2) * (1.0 / 6.0);
    let w1 = (fp1 * fm1 * fm2) * 0.5;
    let w2 = -(fp1 * f * fm2) * 0.5;
    let w3 = (fp1 * f * fm1) * (1.0 / 6.0);
    y0 * w0 + y1 * w1 + y2 * w2 + y3 * w3
}

#[inline]
fn smooth_step(edge0: f32, edge1: f32, x: f32) -> f32 {
    let span = edge1 - edge0;
    if abs_f32(span) < EPSILON_F32 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = clamp_f32((x - edge0) / span, 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotaryError {
    InvalidSampleRate,
    InvalidCrossoverFreq,
    InvalidRotorSpeed,
    InvalidAcceleration,
    InvalidDopplerDepth,
    InvalidMicGeometry,
    InvalidCabinetResonance,
    InvalidDriveAmount,
    InvalidStereoWidth,
    InvalidDryWetMix,
    InvalidBlockSize,
    NonFiniteInput,
    InvalidOutputGain,
    InvalidBalance,
}

impl RotaryError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出允许范围（8000 至 192000 Hz）",
            Self::InvalidCrossoverFreq => "分频频率超出允许范围（250 至 2400 Hz）",
            Self::InvalidRotorSpeed => "转子转速参数无效或超出物理上限",
            Self::InvalidAcceleration => "转子加减速时间常数超出允许范围",
            Self::InvalidDopplerDepth => "多普勒调制深度必须在 0.0 至 2.0 之间",
            Self::InvalidMicGeometry => "麦克风拾音距离或方位角几何参数无效",
            Self::InvalidCabinetResonance => "箱体共振频率或品质因数参数无效",
            Self::InvalidDriveAmount => "电子管前级激励增益必须在 0 至 36 dB 之间",
            Self::InvalidStereoWidth => "立体声宽度必须在 0.0 至 2.0 之间",
            Self::InvalidDryWetMix => "干湿比混合系数必须在 0.0 至 1.0 之间",
            Self::InvalidBlockSize => "处理块长度不一致或超出最大缓冲上限",
            Self::NonFiniteInput => "输入音频采样包含非有限数值（NaN 或 Inf）",
            Self::InvalidOutputGain => "输出增益超出允许范围（-48 至 +18 dB）",
            Self::InvalidBalance => "高低音转子平衡增益超出允许范围（-24 至 +24 dB）",
        }
    }
}

impl fmt::Display for RotaryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeedMode {
    Stop,
    Chorale,
    Tremolo,
    BrakeHold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CabinetModel {
    Classic122,
    Classic147,
    Compact145,
    StudioClean,
    VintageRock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicPolarPattern {
    Omni,
    Cardioid,
    Supercardioid,
    FigureEight,
}

impl MicPolarPattern {
    #[inline]
    fn gain_for_cos_angle(self, cos_angle: f32) -> f32 {
        let c = clamp_f32(cos_angle, -1.0, 1.0);
        match self {
            Self::Omni => 1.0,
            Self::Cardioid => 0.5 + 0.5 * c,
            Self::Supercardioid => abs_f32(0.37 + 0.63 * c),
            Self::FigureEight => abs_f32(c),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossoverSlope {
    Lr12,
    Lr24,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrakePosition {
    Free,
    FrontCenter,
    RearAxis,
    SideLeft,
    SideRight,
}

impl BrakePosition {
    fn target_angle_rad(self) -> Option<f32> {
        match self {
            Self::Free => None,
            Self::FrontCenter => Some(0.0),
            Self::RearAxis => Some(PI),
            Self::SideLeft => Some(-HALF_PI),
            Self::SideRight => Some(HALF_PI),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotorParams {
    pub slow_hz: f32,
    pub fast_hz: f32,
    pub spin_up_sec: f32,
    pub spin_down_sec: f32,
    pub brake_sec: f32,
    pub radius_m: f32,
    pub inertia_factor: f32,
    pub friction_torque: f32,
    pub flutter_depth: f32,
    pub flutter_rate_hz: f32,
    pub directivity_focus: f32,
    pub am_depth: f32,
}

impl RotorParams {
    pub fn validate(&self) -> Result<(), RotaryError> {
        if !is_finite_f32(self.slow_hz)
            || !is_finite_f32(self.fast_hz)
            || self.slow_hz < 0.0
            || self.fast_hz < 0.0
            || self.slow_hz > MAX_ROTOR_HZ
            || self.fast_hz > MAX_ROTOR_HZ
            || self.fast_hz < self.slow_hz
        {
            return Err(RotaryError::InvalidRotorSpeed);
        }
        if !is_finite_f32(self.spin_up_sec)
            || !is_finite_f32(self.spin_down_sec)
            || !is_finite_f32(self.brake_sec)
            || self.spin_up_sec < MIN_TIME_CONSTANT_SEC
            || self.spin_up_sec > MAX_TIME_CONSTANT_SEC
            || self.spin_down_sec < MIN_TIME_CONSTANT_SEC
            || self.spin_down_sec > MAX_TIME_CONSTANT_SEC
            || self.brake_sec < MIN_TIME_CONSTANT_SEC
            || self.brake_sec > MAX_TIME_CONSTANT_SEC
        {
            return Err(RotaryError::InvalidAcceleration);
        }
        if !is_finite_f32(self.radius_m) || self.radius_m < 0.01 || self.radius_m > 0.6 {
            return Err(RotaryError::InvalidMicGeometry);
        }
        if !is_finite_f32(self.inertia_factor)
            || self.inertia_factor < 0.2
            || self.inertia_factor > 5.0
            || !is_finite_f32(self.friction_torque)
            || self.friction_torque < 0.0
            || self.friction_torque > 2.0
        {
            return Err(RotaryError::InvalidAcceleration);
        }
        if !is_finite_f32(self.flutter_depth)
            || self.flutter_depth < 0.0
            || self.flutter_depth > 0.2
            || !is_finite_f32(self.flutter_rate_hz)
            || self.flutter_rate_hz < 0.0
            || self.flutter_rate_hz > 12.0
        {
            return Err(RotaryError::InvalidRotorSpeed);
        }
        if !is_finite_f32(self.directivity_focus)
            || self.directivity_focus < 0.25
            || self.directivity_focus > 6.0
            || !is_finite_f32(self.am_depth)
            || self.am_depth < 0.0
            || self.am_depth > 1.0
        {
            return Err(RotaryError::InvalidDopplerDepth);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MicPairConfig {
    pub left_azimuth_rad: f32,
    pub right_azimuth_rad: f32,
    pub distance_m: f32,
    pub height_offset_m: f32,
    pub pattern: MicPolarPattern,
    pub air_absorption: f32,
    pub proximity_boost_db: f32,
    pub invert_right_polarity: bool,
}

impl MicPairConfig {
    pub fn validate(&self) -> Result<(), RotaryError> {
        if !is_finite_f32(self.left_azimuth_rad) || !is_finite_f32(self.right_azimuth_rad) {
            return Err(RotaryError::InvalidMicGeometry);
        }
        if !is_finite_f32(self.distance_m)
            || self.distance_m < MIN_MIC_DISTANCE_M
            || self.distance_m > MAX_MIC_DISTANCE_M
        {
            return Err(RotaryError::InvalidMicGeometry);
        }
        if !is_finite_f32(self.height_offset_m) || abs_f32(self.height_offset_m) > 1.5 {
            return Err(RotaryError::InvalidMicGeometry);
        }
        if !is_finite_f32(self.air_absorption)
            || self.air_absorption < 0.0
            || self.air_absorption > 1.0
            || !is_finite_f32(self.proximity_boost_db)
            || self.proximity_boost_db < 0.0
            || self.proximity_boost_db > 12.0
        {
            return Err(RotaryError::InvalidMicGeometry);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CabinetModeSpec {
    pub freq_hz: f32,
    pub q: f32,
    pub gain_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CabinetConfig {
    pub model: CabinetModel,
    pub modes: [CabinetModeSpec; CABINET_MODE_COUNT],
    pub reflection_mix: f32,
    pub wall_damping: f32,
    pub diffusion_gain: f32,
    pub low_cut_hz: f32,
    pub high_cut_hz: f32,
}

impl CabinetConfig {
    pub fn validate(&self, sample_rate: f32) -> Result<(), RotaryError> {
        let nyquist = sample_rate * 0.45;
        for mode in &self.modes {
            if !is_finite_f32(mode.freq_hz)
                || mode.freq_hz < 40.0
                || mode.freq_hz >= nyquist
                || !is_finite_f32(mode.q)
                || mode.q < 0.3
                || mode.q > 18.0
                || !is_finite_f32(mode.gain_db)
                || mode.gain_db < -18.0
                || mode.gain_db > 18.0
            {
                return Err(RotaryError::InvalidCabinetResonance);
            }
        }
        if !is_finite_f32(self.reflection_mix)
            || self.reflection_mix < 0.0
            || self.reflection_mix > 1.0
            || !is_finite_f32(self.wall_damping)
            || self.wall_damping < 0.0
            || self.wall_damping > 0.98
            || !is_finite_f32(self.diffusion_gain)
            || self.diffusion_gain < 0.0
            || self.diffusion_gain > 0.85
        {
            return Err(RotaryError::InvalidCabinetResonance);
        }
        if !is_finite_f32(self.low_cut_hz)
            || self.low_cut_hz < 20.0
            || self.low_cut_hz > 400.0
            || !is_finite_f32(self.high_cut_hz)
            || self.high_cut_hz < 1_500.0
            || self.high_cut_hz > nyquist.max(2_000.0)
        {
            return Err(RotaryError::InvalidCabinetResonance);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TubePreampConfig {
    pub enabled: bool,
    pub drive_db: f32,
    pub asymmetry: f32,
    pub sag_amount: f32,
    pub tone_tilt_db: f32,
    pub output_trim_db: f32,
}

impl TubePreampConfig {
    pub fn validate(&self) -> Result<(), RotaryError> {
        if !is_finite_f32(self.drive_db) || self.drive_db < 0.0 || self.drive_db > MAX_DRIVE_DB {
            return Err(RotaryError::InvalidDriveAmount);
        }
        if !is_finite_f32(self.asymmetry)
            || self.asymmetry < 0.0
            || self.asymmetry > 1.0
            || !is_finite_f32(self.sag_amount)
            || self.sag_amount < 0.0
            || self.sag_amount > 1.0
        {
            return Err(RotaryError::InvalidDriveAmount);
        }
        if !is_finite_f32(self.tone_tilt_db)
            || self.tone_tilt_db < -12.0
            || self.tone_tilt_db > 12.0
            || !is_finite_f32(self.output_trim_db)
            || self.output_trim_db < MIN_OUTPUT_GAIN_DB
            || self.output_trim_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(RotaryError::InvalidOutputGain);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotaryConfig {
    pub sample_rate: f32,
    pub crossover_freq_hz: f32,
    pub crossover_slope: CrossoverSlope,
    pub horn: RotorParams,
    pub drum: RotorParams,
    pub horn_mics: MicPairConfig,
    pub drum_mics: MicPairConfig,
    pub cabinet: CabinetConfig,
    pub preamp: TubePreampConfig,
    pub speed_mode: SpeedMode,
    pub brake_position: BrakePosition,
    pub doppler_depth: f32,
    pub horn_drum_balance_db: f32,
    pub stereo_width: f32,
    pub dry_wet_mix: f32,
    pub output_gain_db: f32,
    pub bypass: bool,
}

impl RotaryConfig {
    pub fn validate(&self) -> Result<(), RotaryError> {
        if !is_finite_f32(self.sample_rate)
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(RotaryError::InvalidSampleRate);
        }
        let max_xo = min_f32(MAX_CROSSOVER_HZ, self.sample_rate * 0.35);
        if !is_finite_f32(self.crossover_freq_hz)
            || self.crossover_freq_hz < MIN_CROSSOVER_HZ
            || self.crossover_freq_hz > max_xo
        {
            return Err(RotaryError::InvalidCrossoverFreq);
        }
        self.horn.validate()?;
        self.drum.validate()?;
        self.horn_mics.validate()?;
        self.drum_mics.validate()?;
        self.cabinet.validate(self.sample_rate)?;
        self.preamp.validate()?;
        if !is_finite_f32(self.doppler_depth)
            || self.doppler_depth < 0.0
            || self.doppler_depth > 2.0
        {
            return Err(RotaryError::InvalidDopplerDepth);
        }
        if !is_finite_f32(self.horn_drum_balance_db)
            || self.horn_drum_balance_db < MIN_BALANCE_DB
            || self.horn_drum_balance_db > MAX_BALANCE_DB
        {
            return Err(RotaryError::InvalidBalance);
        }
        if !is_finite_f32(self.stereo_width)
            || self.stereo_width < 0.0
            || self.stereo_width > MAX_STEREO_WIDTH
        {
            return Err(RotaryError::InvalidStereoWidth);
        }
        if !is_finite_f32(self.dry_wet_mix) || self.dry_wet_mix < 0.0 || self.dry_wet_mix > 1.0 {
            return Err(RotaryError::InvalidDryWetMix);
        }
        if !is_finite_f32(self.output_gain_db)
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(RotaryError::InvalidOutputGain);
        }
        Ok(())
    }
}

pub struct RotaryPresetLibrary;

impl RotaryPresetLibrary {
    pub fn all_models() -> [CabinetModel; 5] {
        [
            CabinetModel::Classic122,
            CabinetModel::Classic147,
            CabinetModel::Compact145,
            CabinetModel::StudioClean,
            CabinetModel::VintageRock,
        ]
    }

    pub fn model_name(model: CabinetModel) -> &'static str {
        match model {
            CabinetModel::Classic122 => "经典木箱 122",
            CabinetModel::Classic147 => "明亮舞台 147",
            CabinetModel::Compact145 => "紧凑箱体 145",
            CabinetModel::StudioClean => "录音室纯净箱体",
            CabinetModel::VintageRock => "复古摇滚过载箱体",
        }
    }

    pub fn preset_config(
        sample_rate: f32,
        model: CabinetModel,
    ) -> Result<RotaryConfig, RotaryError> {
        let base_horn = RotorParams {
            slow_hz: 0.78,
            fast_hz: 6.80,
            spin_up_sec: 0.92,
            spin_down_sec: 1.55,
            brake_sec: 0.78,
            radius_m: 0.18,
            inertia_factor: 1.0,
            friction_torque: 0.12,
            flutter_depth: 0.014,
            flutter_rate_hz: 1.9,
            directivity_focus: 2.35,
            am_depth: 0.62,
        };
        let base_drum = RotorParams {
            slow_hz: 0.62,
            fast_hz: 5.75,
            spin_up_sec: 4.80,
            spin_down_sec: 6.20,
            brake_sec: 2.40,
            radius_m: 0.24,
            inertia_factor: 1.95,
            friction_torque: 0.18,
            flutter_depth: 0.010,
            flutter_rate_hz: 1.25,
            directivity_focus: 1.35,
            am_depth: 0.44,
        };
        let base_horn_mics = MicPairConfig {
            left_azimuth_rad: -0.92,
            right_azimuth_rad: 0.92,
            distance_m: 0.48,
            height_offset_m: 0.04,
            pattern: MicPolarPattern::Cardioid,
            air_absorption: 0.32,
            proximity_boost_db: 1.8,
            invert_right_polarity: false,
        };
        let base_drum_mics = MicPairConfig {
            left_azimuth_rad: -0.78,
            right_azimuth_rad: 0.78,
            distance_m: 0.56,
            height_offset_m: -0.05,
            pattern: MicPolarPattern::Cardioid,
            air_absorption: 0.22,
            proximity_boost_db: 2.4,
            invert_right_polarity: false,
        };
        let cfg = match model {
            CabinetModel::Classic122 => RotaryConfig {
                sample_rate,
                crossover_freq_hz: 800.0,
                crossover_slope: CrossoverSlope::Lr24,
                horn: base_horn,
                drum: base_drum,
                horn_mics: base_horn_mics,
                drum_mics: base_drum_mics,
                cabinet: CabinetConfig {
                    model,
                    modes: [
                        CabinetModeSpec {
                            freq_hz: 138.0,
                            q: 2.2,
                            gain_db: 2.4,
                        },
                        CabinetModeSpec {
                            freq_hz: 310.0,
                            q: 2.6,
                            gain_db: 1.8,
                        },
                        CabinetModeSpec {
                            freq_hz: 960.0,
                            q: 1.8,
                            gain_db: 1.2,
                        },
                        CabinetModeSpec {
                            freq_hz: 2_250.0,
                            q: 1.4,
                            gain_db: -1.6,
                        },
                    ],
                    reflection_mix: 0.26,
                    wall_damping: 0.44,
                    diffusion_gain: 0.48,
                    low_cut_hz: 42.0,
                    high_cut_hz: 6_800.0,
                },
                preamp: TubePreampConfig {
                    enabled: true,
                    drive_db: 7.5,
                    asymmetry: 0.24,
                    sag_amount: 0.28,
                    tone_tilt_db: -0.6,
                    output_trim_db: -2.0,
                },
                speed_mode: SpeedMode::Chorale,
                brake_position: BrakePosition::FrontCenter,
                doppler_depth: 1.0,
                horn_drum_balance_db: 0.5,
                stereo_width: 1.08,
                dry_wet_mix: 1.0,
                output_gain_db: 0.0,
                bypass: false,
            },
            CabinetModel::Classic147 => RotaryConfig {
                sample_rate,
                crossover_freq_hz: 880.0,
                crossover_slope: CrossoverSlope::Lr24,
                horn: RotorParams {
                    fast_hz: 7.05,
                    spin_up_sec: 0.78,
                    directivity_focus: 2.7,
                    am_depth: 0.68,
                    ..base_horn
                },
                drum: RotorParams {
                    fast_hz: 6.0,
                    spin_up_sec: 4.1,
                    spin_down_sec: 5.5,
                    ..base_drum
                },
                horn_mics: MicPairConfig {
                    distance_m: 0.42,
                    left_azimuth_rad: -1.04,
                    right_azimuth_rad: 1.04,
                    ..base_horn_mics
                },
                drum_mics: base_drum_mics,
                cabinet: CabinetConfig {
                    model,
                    modes: [
                        CabinetModeSpec {
                            freq_hz: 152.0,
                            q: 2.0,
                            gain_db: 1.8,
                        },
                        CabinetModeSpec {
                            freq_hz: 365.0,
                            q: 2.4,
                            gain_db: 1.4,
                        },
                        CabinetModeSpec {
                            freq_hz: 1_180.0,
                            q: 1.7,
                            gain_db: 2.1,
                        },
                        CabinetModeSpec {
                            freq_hz: 2_900.0,
                            q: 1.3,
                            gain_db: 0.8,
                        },
                    ],
                    reflection_mix: 0.22,
                    wall_damping: 0.36,
                    diffusion_gain: 0.45,
                    low_cut_hz: 46.0,
                    high_cut_hz: 8_200.0,
                },
                preamp: TubePreampConfig {
                    enabled: true,
                    drive_db: 9.5,
                    asymmetry: 0.32,
                    sag_amount: 0.22,
                    tone_tilt_db: 1.2,
                    output_trim_db: -2.8,
                },
                speed_mode: SpeedMode::Chorale,
                brake_position: BrakePosition::FrontCenter,
                doppler_depth: 1.12,
                horn_drum_balance_db: 1.6,
                stereo_width: 1.18,
                dry_wet_mix: 1.0,
                output_gain_db: 0.0,
                bypass: false,
            },
            CabinetModel::Compact145 => RotaryConfig {
                sample_rate,
                crossover_freq_hz: 920.0,
                crossover_slope: CrossoverSlope::Lr12,
                horn: RotorParams {
                    slow_hz: 0.86,
                    fast_hz: 7.2,
                    spin_up_sec: 0.72,
                    spin_down_sec: 1.25,
                    radius_m: 0.15,
                    ..base_horn
                },
                drum: RotorParams {
                    slow_hz: 0.68,
                    fast_hz: 6.1,
                    spin_up_sec: 3.4,
                    spin_down_sec: 4.5,
                    radius_m: 0.20,
                    inertia_factor: 1.45,
                    ..base_drum
                },
                horn_mics: MicPairConfig {
                    distance_m: 0.36,
                    proximity_boost_db: 2.6,
                    ..base_horn_mics
                },
                drum_mics: MicPairConfig {
                    distance_m: 0.40,
                    proximity_boost_db: 3.1,
                    ..base_drum_mics
                },
                cabinet: CabinetConfig {
                    model,
                    modes: [
                        CabinetModeSpec {
                            freq_hz: 175.0,
                            q: 2.6,
                            gain_db: 2.9,
                        },
                        CabinetModeSpec {
                            freq_hz: 440.0,
                            q: 2.8,
                            gain_db: 2.0,
                        },
                        CabinetModeSpec {
                            freq_hz: 1_050.0,
                            q: 2.0,
                            gain_db: 1.5,
                        },
                        CabinetModeSpec {
                            freq_hz: 2_600.0,
                            q: 1.5,
                            gain_db: -0.8,
                        },
                    ],
                    reflection_mix: 0.32,
                    wall_damping: 0.48,
                    diffusion_gain: 0.52,
                    low_cut_hz: 58.0,
                    high_cut_hz: 6_400.0,
                },
                preamp: TubePreampConfig {
                    enabled: true,
                    drive_db: 11.0,
                    asymmetry: 0.36,
                    sag_amount: 0.34,
                    tone_tilt_db: 0.4,
                    output_trim_db: -3.2,
                },
                speed_mode: SpeedMode::Chorale,
                brake_position: BrakePosition::Free,
                doppler_depth: 0.92,
                horn_drum_balance_db: 0.2,
                stereo_width: 0.96,
                dry_wet_mix: 1.0,
                output_gain_db: 0.0,
                bypass: false,
            },
            CabinetModel::StudioClean => RotaryConfig {
                sample_rate,
                crossover_freq_hz: 760.0,
                crossover_slope: CrossoverSlope::Lr24,
                horn: RotorParams {
                    flutter_depth: 0.004,
                    directivity_focus: 2.0,
                    am_depth: 0.50,
                    ..base_horn
                },
                drum: RotorParams {
                    flutter_depth: 0.003,
                    am_depth: 0.36,
                    ..base_drum
                },
                horn_mics: MicPairConfig {
                    pattern: MicPolarPattern::Omni,
                    distance_m: 0.72,
                    air_absorption: 0.14,
                    proximity_boost_db: 0.4,
                    ..base_horn_mics
                },
                drum_mics: MicPairConfig {
                    pattern: MicPolarPattern::Omni,
                    distance_m: 0.80,
                    air_absorption: 0.12,
                    proximity_boost_db: 0.6,
                    ..base_drum_mics
                },
                cabinet: CabinetConfig {
                    model,
                    modes: [
                        CabinetModeSpec {
                            freq_hz: 120.0,
                            q: 1.6,
                            gain_db: 0.8,
                        },
                        CabinetModeSpec {
                            freq_hz: 320.0,
                            q: 1.8,
                            gain_db: 0.4,
                        },
                        CabinetModeSpec {
                            freq_hz: 1_100.0,
                            q: 1.5,
                            gain_db: 0.3,
                        },
                        CabinetModeSpec {
                            freq_hz: 3_400.0,
                            q: 1.2,
                            gain_db: 0.2,
                        },
                    ],
                    reflection_mix: 0.14,
                    wall_damping: 0.28,
                    diffusion_gain: 0.36,
                    low_cut_hz: 30.0,
                    high_cut_hz: min_f32(12_000.0, sample_rate * 0.42),
                },
                preamp: TubePreampConfig {
                    enabled: false,
                    drive_db: 2.0,
                    asymmetry: 0.08,
                    sag_amount: 0.06,
                    tone_tilt_db: 0.0,
                    output_trim_db: 0.0,
                },
                speed_mode: SpeedMode::Chorale,
                brake_position: BrakePosition::FrontCenter,
                doppler_depth: 0.88,
                horn_drum_balance_db: 0.0,
                stereo_width: 1.24,
                dry_wet_mix: 1.0,
                output_gain_db: 0.0,
                bypass: false,
            },
            CabinetModel::VintageRock => RotaryConfig {
                sample_rate,
                crossover_freq_hz: 720.0,
                crossover_slope: CrossoverSlope::Lr12,
                horn: RotorParams {
                    slow_hz: 0.84,
                    fast_hz: 6.95,
                    spin_up_sec: 0.82,
                    spin_down_sec: 1.38,
                    radius_m: 0.19,
                    flutter_depth: 0.022,
                    directivity_focus: 2.85,
                    am_depth: 0.72,
                    ..base_horn
                },
                drum: RotorParams {
                    slow_hz: 0.66,
                    fast_hz: 5.9,
                    spin_up_sec: 3.9,
                    spin_down_sec: 5.2,
                    radius_m: 0.25,
                    flutter_depth: 0.016,
                    ..base_drum
                },
                horn_mics: MicPairConfig {
                    pattern: MicPolarPattern::Supercardioid,
                    distance_m: 0.34,
                    proximity_boost_db: 3.5,
                    ..base_horn_mics
                },
                drum_mics: MicPairConfig {
                    pattern: MicPolarPattern::Cardioid,
                    distance_m: 0.44,
                    proximity_boost_db: 4.0,
                    ..base_drum_mics
                },
                cabinet: CabinetConfig {
                    model,
                    modes: [
                        CabinetModeSpec {
                            freq_hz: 145.0,
                            q: 2.8,
                            gain_db: 3.5,
                        },
                        CabinetModeSpec {
                            freq_hz: 390.0,
                            q: 2.2,
                            gain_db: 2.6,
                        },
                        CabinetModeSpec {
                            freq_hz: 1_260.0,
                            q: 2.1,
                            gain_db: 2.8,
                        },
                        CabinetModeSpec {
                            freq_hz: 2_450.0,
                            q: 1.8,
                            gain_db: -2.0,
                        },
                    ],
                    reflection_mix: 0.30,
                    wall_damping: 0.52,
                    diffusion_gain: 0.56,
                    low_cut_hz: 50.0,
                    high_cut_hz: 5_600.0,
                },
                preamp: TubePreampConfig {
                    enabled: true,
                    drive_db: 18.5,
                    asymmetry: 0.48,
                    sag_amount: 0.46,
                    tone_tilt_db: 1.8,
                    output_trim_db: -6.5,
                },
                speed_mode: SpeedMode::Tremolo,
                brake_position: BrakePosition::FrontCenter,
                doppler_depth: 1.25,
                horn_drum_balance_db: 1.2,
                stereo_width: 1.15,
                dry_wet_mix: 1.0,
                output_gain_db: 0.0,
                bypass: false,
            },
        };
        cfg.validate()?;
        Ok(cfg)
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    value: f32,
    coeff: f32,
}

impl OnePoleSmoother {
    fn new(initial: f32, sample_rate: f32, time_sec: f32) -> Self {
        let mut s = Self {
            value: initial,
            coeff: 1.0,
        };
        s.set_time(sample_rate, time_sec);
        s
    }

    fn set_time(&mut self, sample_rate: f32, time_sec: f32) {
        let sr = max_f32(sample_rate, MIN_SAMPLE_RATE);
        let t = max_f32(time_sec, 0.000_2);
        self.coeff = clamp_f32(1.0 - exp_f32(-1.0 / (sr * t)), 0.0, 1.0);
    }

    fn snap(&mut self, target: f32) {
        self.value = target;
    }

    #[inline]
    fn next(&mut self, target: f32) -> f32 {
        self.value += (target - self.value) * self.coeff;
        self.value
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    r: f32,
    x1: f32,
    y1: f32,
}

impl DcBlocker {
    fn new(sample_rate: f32, cutoff_hz: f32) -> Self {
        let sr = max_f32(sample_rate, MIN_SAMPLE_RATE);
        let fc = clamp_f32(cutoff_hz, 5.0, 80.0);
        let r = clamp_f32(1.0 - (TAU * fc / sr), 0.90, 0.9999);
        Self {
            r,
            x1: 0.0,
            y1: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = x - self.x1 + self.r * self.y1;
        self.x1 = x;
        self.y1 = sanitize_sample(y);
        self.y1
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadFilter {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl BiquadFilter {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_lowpass(&mut self, sample_rate: f32, freq_hz: f32, q: f32) {
        let fc = clamp_f32(freq_hz, 20.0, sample_rate * 0.45);
        let qv = max_f32(q, 0.1);
        let w0 = TAU * fc / sample_rate;
        let (sin_w, cos_w) = sincos_f32(w0);
        let alpha = sin_w / (2.0 * qv);
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = ((1.0 - cos_w) * 0.5) * inv_a0;
        self.b1 = (1.0 - cos_w) * inv_a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_highpass(&mut self, sample_rate: f32, freq_hz: f32, q: f32) {
        let fc = clamp_f32(freq_hz, 20.0, sample_rate * 0.45);
        let qv = max_f32(q, 0.1);
        let w0 = TAU * fc / sample_rate;
        let (sin_w, cos_w) = sincos_f32(w0);
        let alpha = sin_w / (2.0 * qv);
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = ((1.0 + cos_w) * 0.5) * inv_a0;
        self.b1 = -(1.0 + cos_w) * inv_a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_peaking(&mut self, sample_rate: f32, freq_hz: f32, q: f32, gain_db: f32) {
        let fc = clamp_f32(freq_hz, 20.0, sample_rate * 0.45);
        let qv = max_f32(q, 0.2);
        let a = pow_f32(10.0, clamp_f32(gain_db, -24.0, 24.0) * 0.025);
        let w0 = TAU * fc / sample_rate;
        let (sin_w, cos_w) = sincos_f32(w0);
        let alpha = sin_w / (2.0 * qv);
        let inv_a0 = 1.0 / (1.0 + alpha / a);
        self.b0 = (1.0 + alpha * a) * inv_a0;
        self.b1 = (-2.0 * cos_w) * inv_a0;
        self.b2 = (1.0 - alpha * a) * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha / a) * inv_a0;
    }

    fn set_low_shelf(&mut self, sample_rate: f32, freq_hz: f32, gain_db: f32) {
        let fc = clamp_f32(freq_hz, 20.0, sample_rate * 0.45);
        let a = pow_f32(10.0, clamp_f32(gain_db, -24.0, 24.0) * 0.025);
        let w0 = TAU * fc / sample_rate;
        let (sin_w, cos_w) = sincos_f32(w0);
        let alpha = sin_w * 0.5 * SQRT2;
        let two_sqrt_a_alpha = 2.0 * sqrt_f32(a) * alpha;
        let inv_a0 = 1.0 / ((a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha);
        self.b0 = (a * ((a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha)) * inv_a0;
        self.b1 = (2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w)) * inv_a0;
        self.b2 = (a * ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha)) * inv_a0;
        self.a1 = (-2.0 * ((a - 1.0) + (a + 1.0) * cos_w)) * inv_a0;
        self.a2 = ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha) * inv_a0;
    }

    fn set_high_shelf(&mut self, sample_rate: f32, freq_hz: f32, gain_db: f32) {
        let fc = clamp_f32(freq_hz, 20.0, sample_rate * 0.45);
        let a = pow_f32(10.0, clamp_f32(gain_db, -24.0, 24.0) * 0.025);
        let w0 = TAU * fc / sample_rate;
        let (sin_w, cos_w) = sincos_f32(w0);
        let alpha = sin_w * 0.5 * SQRT2;
        let two_sqrt_a_alpha = 2.0 * sqrt_f32(a) * alpha;
        let inv_a0 = 1.0 / ((a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha);
        self.b0 = (a * ((a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha)) * inv_a0;
        self.b1 = (-2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w)) * inv_a0;
        self.b2 = (a * ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha)) * inv_a0;
        self.a1 = (2.0 * ((a - 1.0) - (a + 1.0) * cos_w)) * inv_a0;
        self.a2 = ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha) * inv_a0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        let next_z1 = self.b1 * x - self.a1 * y + self.z2;
        let next_z2 = self.b2 * x - self.a2 * y;
        self.z1 = sanitize_sample(next_z1);
        self.z2 = sanitize_sample(next_z2);
        sanitize_sample(y)
    }
}

#[derive(Debug, Clone, Copy)]
struct LinkwitzRileyCrossover {
    slope: CrossoverSlope,
    lp1: BiquadFilter,
    lp2: BiquadFilter,
    hp1: BiquadFilter,
    hp2: BiquadFilter,
}

impl LinkwitzRileyCrossover {
    fn new(sample_rate: f32, freq_hz: f32, slope: CrossoverSlope) -> Self {
        let mut xo = Self {
            slope,
            lp1: BiquadFilter::identity(),
            lp2: BiquadFilter::identity(),
            hp1: BiquadFilter::identity(),
            hp2: BiquadFilter::identity(),
        };
        xo.configure(sample_rate, freq_hz, slope);
        xo
    }

    fn configure(&mut self, sample_rate: f32, freq_hz: f32, slope: CrossoverSlope) {
        self.slope = slope;
        let q = match slope {
            CrossoverSlope::Lr12 => 0.5,
            CrossoverSlope::Lr24 => core::f32::consts::FRAC_1_SQRT_2,
        };
        self.lp1.set_lowpass(sample_rate, freq_hz, q);
        self.lp2.set_lowpass(sample_rate, freq_hz, q);
        self.hp1.set_highpass(sample_rate, freq_hz, q);
        self.hp2.set_highpass(sample_rate, freq_hz, q);
    }

    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    #[inline]
    fn split(&mut self, input: f32) -> (f32, f32) {
        match self.slope {
            CrossoverSlope::Lr12 => {
                let low = self.lp1.process(input);
                let high = self.hp1.process(input);
                (low, high)
            }
            CrossoverSlope::Lr24 => {
                let low = self.lp2.process(self.lp1.process(input));
                let high = self.hp2.process(self.hp1.process(input));
                (low, high)
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowpass {
    z: f32,
}

impl OnePoleLowpass {
    fn new() -> Self {
        Self { z: 0.0 }
    }

    fn reset(&mut self) {
        self.z = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f32, coeff: f32) -> f32 {
        self.z += (x - self.z) * clamp_f32(coeff, 0.001, 1.0);
        self.z = sanitize_sample(self.z);
        self.z
    }
}

#[derive(Debug, Clone, Copy)]
struct AllpassStage {
    buffer: [f32; 64],
    write_idx: usize,
    delay_len: usize,
    gain: f32,
}

impl AllpassStage {
    fn new(delay_len: usize, gain: f32) -> Self {
        let len = delay_len.clamp(4, 63);
        Self {
            buffer: [0.0; 64],
            write_idx: 0,
            delay_len: len,
            gain: clamp_f32(gain, -0.85, 0.85),
        }
    }

    fn set_gain(&mut self, gain: f32) {
        self.gain = clamp_f32(gain, -0.85, 0.85);
    }

    fn reset(&mut self) {
        self.buffer = [0.0; 64];
        self.write_idx = 0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let read_idx = (self.write_idx + 64 - self.delay_len) & 63;
        let delayed = self.buffer[read_idx];
        let v = sanitize_sample(x + self.gain * delayed);
        self.buffer[self.write_idx] = v;
        self.write_idx = (self.write_idx + 1) & 63;
        sanitize_sample(delayed - self.gain * v)
    }
}

#[derive(Debug, Clone, Copy)]
struct TubePreampStage {
    config: TubePreampConfig,
    dc_blocker: DcBlocker,
    tilt_low: BiquadFilter,
    tilt_high: BiquadFilter,
    aa_filter: BiquadFilter,
    sag_env: f32,
    sag_attack: f32,
    sag_release: f32,
    prev_sample: f32,
    last_sag_reduction_db: f32,
}

impl TubePreampStage {
    fn new(sample_rate: f32, config: TubePreampConfig) -> Self {
        let mut stage = Self {
            config,
            dc_blocker: DcBlocker::new(sample_rate, 18.0),
            tilt_low: BiquadFilter::identity(),
            tilt_high: BiquadFilter::identity(),
            aa_filter: BiquadFilter::identity(),
            sag_env: 0.0,
            sag_attack: 0.01,
            sag_release: 0.001,
            prev_sample: 0.0,
            last_sag_reduction_db: 0.0,
        };
        stage.configure(sample_rate, config);
        stage
    }

    fn configure(&mut self, sample_rate: f32, config: TubePreampConfig) {
        self.config = config;
        let os_sr = sample_rate * (OVERSAMPLE_FACTOR as f32);
        self.dc_blocker = DcBlocker::new(sample_rate, 18.0);
        self.tilt_low
            .set_low_shelf(sample_rate, 420.0, -config.tone_tilt_db * 0.5);
        self.tilt_high
            .set_high_shelf(sample_rate, 1_800.0, config.tone_tilt_db * 0.5);
        self.aa_filter
            .set_lowpass(os_sr, min_f32(sample_rate * 0.42, 18_000.0), 0.707);
        self.sag_attack = clamp_f32(1.0 - exp_f32(-1.0 / (os_sr * 0.008)), 0.0005, 0.2);
        self.sag_release = clamp_f32(1.0 - exp_f32(-1.0 / (os_sr * 0.140)), 0.0001, 0.05);
    }

    fn reset(&mut self) {
        self.dc_blocker.reset();
        self.tilt_low.reset();
        self.tilt_high.reset();
        self.aa_filter.reset();
        self.sag_env = 0.0;
        self.prev_sample = 0.0;
        self.last_sag_reduction_db = 0.0;
    }

    #[inline]
    fn shape_triode(&mut self, x: f32, drive_gain: f32) -> f32 {
        let abs_x = abs_f32(x * drive_gain);
        let coeff = if abs_x > self.sag_env {
            self.sag_attack
        } else {
            self.sag_release
        };
        self.sag_env += (abs_x - self.sag_env) * coeff;
        let sag_factor = 1.0 / (1.0 + self.config.sag_amount * self.sag_env * 0.45);
        self.last_sag_reduction_db = gain_to_db(sag_factor);
        let bias = self.config.asymmetry * 0.35;
        let driven = (x * drive_gain * sag_factor) + bias;
        let shaped = tanh_f32(driven) - tanh_f32(bias);
        let second_harm = 0.12 * self.config.asymmetry * shaped * shaped;
        sanitize_sample(shaped + second_harm)
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        if !self.config.enabled {
            self.last_sag_reduction_db = 0.0;
            return input;
        }
        let drive_gain = db_to_gain(self.config.drive_db);
        let trim_gain = db_to_gain(self.config.output_trim_db);
        let mid = 0.5 * (self.prev_sample + input);
        self.prev_sample = input;
        let s0 = self.shape_triode(mid, drive_gain);
        let s1 = self.shape_triode(input, drive_gain);
        let _ = self.aa_filter.process(s0);
        let decimated = self.aa_filter.process(s1);
        let dc_free = self.dc_blocker.process(decimated);
        let tilted = self.tilt_high.process(self.tilt_low.process(dc_free));
        sanitize_sample(tilted * trim_gain)
    }
}

#[derive(Debug, Clone, Copy)]
struct RotorKinematics {
    params: RotorParams,
    angle_rad: f32,
    omega_rad_s: f32,
    alpha_rad_s2: f32,
    flutter_phase: f32,
    target_hz: f32,
    brake_target_rad: Option<f32>,
    is_braking: bool,
}

impl RotorKinematics {
    fn new(params: RotorParams, initial_hz: f32) -> Self {
        Self {
            params,
            angle_rad: 0.0,
            omega_rad_s: initial_hz * TAU,
            alpha_rad_s2: 0.0,
            flutter_phase: 0.0,
            target_hz: initial_hz,
            brake_target_rad: None,
            is_braking: false,
        }
    }

    fn set_params(&mut self, params: RotorParams) {
        self.params = params;
    }

    fn reset(&mut self, initial_hz: f32) {
        self.angle_rad = 0.0;
        self.omega_rad_s = initial_hz * TAU;
        self.alpha_rad_s2 = 0.0;
        self.flutter_phase = 0.0;
        self.target_hz = initial_hz;
        self.is_braking = false;
    }

    fn apply_mode(&mut self, mode: SpeedMode, brake_pos: BrakePosition) {
        match mode {
            SpeedMode::Stop => {
                self.target_hz = 0.0;
                self.brake_target_rad = None;
                self.is_braking = true;
            }
            SpeedMode::Chorale => {
                self.target_hz = self.params.slow_hz;
                self.brake_target_rad = None;
                self.is_braking = false;
            }
            SpeedMode::Tremolo => {
                self.target_hz = self.params.fast_hz;
                self.brake_target_rad = None;
                self.is_braking = false;
            }
            SpeedMode::BrakeHold => {
                self.target_hz = 0.0;
                self.brake_target_rad = brake_pos.target_angle_rad();
                self.is_braking = true;
            }
        }
    }

    #[inline]
    fn step(&mut self, dt: f32) -> (f32, f32) {
        let target_omega = self.target_hz * TAU;
        let inertia = max_f32(self.params.inertia_factor, 0.2);

        if self.is_braking {
            if let Some(target_angle) = self.brake_target_rad {
                if self.omega_rad_s < 2.2 {
                    let err = wrap_phase_signed(target_angle - self.angle_rad);
                    let kp = 16.0 / self.params.brake_sec;
                    let kd = 6.5 / self.params.brake_sec;
                    self.alpha_rad_s2 = (kp * err - kd * self.omega_rad_s) / inertia;
                    self.omega_rad_s += self.alpha_rad_s2 * dt;
                    if abs_f32(err) < 0.015 && abs_f32(self.omega_rad_s) < 0.05 {
                        self.omega_rad_s = 0.0;
                        self.alpha_rad_s2 = 0.0;
                        self.angle_rad = wrap_phase_tau(target_angle);
                    } else {
                        self.angle_rad = wrap_phase_tau(self.angle_rad + self.omega_rad_s * dt);
                    }
                    return (self.angle_rad, self.omega_rad_s * self.params.radius_m);
                }
            }
            let brake_tau = max_f32(self.params.brake_sec, MIN_TIME_CONSTANT_SEC);
            let drag = self.omega_rad_s / brake_tau;
            let coulomb =
                self.params.friction_torque * (if self.omega_rad_s > 0.01 { 1.0 } else { 0.0 });
            self.alpha_rad_s2 = -(drag + coulomb) / inertia;
            self.omega_rad_s = max_f32(0.0, self.omega_rad_s + self.alpha_rad_s2 * dt);
        } else {
            let err = target_omega - self.omega_rad_s;
            let tau_sec = if err >= 0.0 {
                self.params.spin_up_sec
            } else {
                self.params.spin_down_sec
            };
            let inv_tau = 1.0 / max_f32(tau_sec, MIN_TIME_CONSTANT_SEC);
            let motor_torque = err * inv_tau * 3.0;
            let static_loss = if abs_f32(err) < 0.05 {
                0.0
            } else if err < 0.0 {
                -self.params.friction_torque * 0.25
            } else {
                0.0
            };
            self.alpha_rad_s2 = (motor_torque + static_loss) / inertia;
            self.omega_rad_s = clamp_f32(
                self.omega_rad_s + self.alpha_rad_s2 * dt,
                0.0,
                MAX_ROTOR_HZ * TAU,
            );
        }

        self.flutter_phase =
            wrap_phase_tau(self.flutter_phase + self.params.flutter_rate_hz * TAU * dt);
        let speed_norm = clamp_f32(
            self.omega_rad_s / max_f32(self.params.fast_hz * TAU, 1.0),
            0.0,
            1.0,
        );
        let flutter = sin_f32(self.flutter_phase) * self.params.flutter_depth * speed_norm;
        let effective_omega = max_f32(0.0, self.omega_rad_s * (1.0 + flutter));
        self.angle_rad = wrap_phase_tau(self.angle_rad + effective_omega * dt);
        let tangential_vel = effective_omega * self.params.radius_m;
        (self.angle_rad, tangential_vel)
    }

    #[inline]
    fn rpm(&self) -> f32 {
        (self.omega_rad_s / TAU) * 60.0
    }

    #[inline]
    fn freq_hz(&self) -> f32 {
        self.omega_rad_s / TAU
    }
}

#[derive(Debug, Clone)]
struct DopplerDelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_idx: usize,
}

impl DopplerDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_idx: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer = [0.0; MAX_DELAY_SAMPLES];
        self.write_idx = 0;
    }

    #[inline]
    fn push(&mut self, sample: f32) {
        self.buffer[self.write_idx] = sanitize_sample(sample);
        self.write_idx = (self.write_idx + 1) & DELAY_MASK;
    }

    #[inline]
    fn read_fractional(&self, delay_samples: f32) -> f32 {
        let clamped = clamp_f32(delay_samples, 2.0, (MAX_DELAY_SAMPLES - 4) as f32);
        let int_delay = floor_f32(clamped) as usize;
        let frac = clamped - floor_f32(clamped);
        let base = (self.write_idx + MAX_DELAY_SAMPLES - int_delay) & DELAY_MASK;
        let y0 = self.buffer[(base + MAX_DELAY_SAMPLES - 1) & DELAY_MASK];
        let y1 = self.buffer[base];
        let y2 = self.buffer[(base + 1) & DELAY_MASK];
        let y3 = self.buffer[(base + 2) & DELAY_MASK];
        sanitize_sample(lagrange4_interp(y0, y1, y2, y3, frac))
    }
}

#[derive(Debug, Clone, Copy)]
struct CabinetResonator {
    modes: [BiquadFilter; CABINET_MODE_COUNT],
    low_cut: BiquadFilter,
    high_cut: BiquadFilter,
    diffusers_l: [AllpassStage; DIFFUSION_STAGE_COUNT],
    diffusers_r: [AllpassStage; DIFFUSION_STAGE_COUNT],
    early_buf: [f32; 512],
    early_idx: usize,
    tap_delays: [usize; EARLY_TAP_COUNT],
    tap_gains: [f32; EARLY_TAP_COUNT],
    reflection_mix: f32,
    wall_damping: f32,
    damping_lp: OnePoleLowpass,
}

impl CabinetResonator {
    fn new(sample_rate: f32, config: CabinetConfig) -> Self {
        let mut res = Self {
            modes: [BiquadFilter::identity(); CABINET_MODE_COUNT],
            low_cut: BiquadFilter::identity(),
            high_cut: BiquadFilter::identity(),
            diffusers_l: [AllpassStage::new(19, 0.45), AllpassStage::new(37, 0.38)],
            diffusers_r: [AllpassStage::new(23, 0.45), AllpassStage::new(41, 0.38)],
            early_buf: [0.0; 512],
            early_idx: 0,
            tap_delays: [47, 113, 197, 293],
            tap_gains: [0.34, 0.25, 0.18, 0.13],
            reflection_mix: config.reflection_mix,
            wall_damping: config.wall_damping,
            damping_lp: OnePoleLowpass::new(),
        };
        res.configure(sample_rate, config);
        res
    }

    fn configure(&mut self, sample_rate: f32, config: CabinetConfig) {
        self.reflection_mix = config.reflection_mix;
        self.wall_damping = config.wall_damping;
        for (i, spec) in config.modes.iter().enumerate() {
            self.modes[i].set_peaking(sample_rate, spec.freq_hz, spec.q, spec.gain_db);
        }
        self.low_cut
            .set_highpass(sample_rate, config.low_cut_hz, 0.707);
        self.high_cut
            .set_lowpass(sample_rate, config.high_cut_hz, 0.707);
        let g0 = clamp_f32(config.diffusion_gain, 0.0, 0.85);
        let g1 = clamp_f32(config.diffusion_gain * 0.82, 0.0, 0.85);
        self.diffusers_l[0].set_gain(g0);
        self.diffusers_l[1].set_gain(g1);
        self.diffusers_r[0].set_gain(g0);
        self.diffusers_r[1].set_gain(g1);
        let scale = clamp_f32(sample_rate / 48_000.0, 0.25, 1.5);
        self.tap_delays = [
            ((47.0 * scale) as usize).clamp(8, 500),
            ((113.0 * scale) as usize).clamp(16, 500),
            ((197.0 * scale) as usize).clamp(24, 500),
            ((293.0 * scale) as usize).clamp(32, 500),
        ];
    }

    fn reset(&mut self) {
        for mode in &mut self.modes {
            mode.reset();
        }
        self.low_cut.reset();
        self.high_cut.reset();
        for d in &mut self.diffusers_l {
            d.reset();
        }
        for d in &mut self.diffusers_r {
            d.reset();
        }
        self.early_buf = [0.0; 512];
        self.early_idx = 0;
        self.damping_lp.reset();
    }

    #[inline]
    fn process_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let mono_in = 0.5 * (left + right);
        let damped_mono = self
            .damping_lp
            .process(mono_in, 1.0 - self.wall_damping * 0.75);
        self.early_buf[self.early_idx] = damped_mono;

        let mut refl_l = 0.0;
        let mut refl_r = 0.0;
        for i in 0..EARLY_TAP_COUNT {
            let rd = (self.early_idx + 512 - self.tap_delays[i]) & 511;
            let tap_val = self.early_buf[rd] * self.tap_gains[i];
            if (i & 1) == 0 {
                refl_l += tap_val;
                refl_r -= tap_val * 0.35;
            } else {
                refl_r += tap_val;
                refl_l -= tap_val * 0.35;
            }
        }
        self.early_idx = (self.early_idx + 1) & 511;

        let base_mid = mono_in;
        let mut resonated = base_mid;
        for mode in &mut self.modes {
            resonated = mode.process(resonated);
        }
        let modal_delta = (resonated - base_mid) * 0.85;

        let dl0 = self.diffusers_l[0].process(refl_l);
        let dl = self.diffusers_l[1].process(dl0);
        let dr0 = self.diffusers_r[0].process(refl_r);
        let dr = self.diffusers_r[1].process(dr0);

        let out_l = left + modal_delta + dl * self.reflection_mix;
        let out_r = right + modal_delta + dr * self.reflection_mix;
        let filtered_l = self.high_cut.process(self.low_cut.process(out_l));
        let filtered_r = self.high_cut.process(self.low_cut.process(out_r));
        (sanitize_sample(filtered_l), sanitize_sample(filtered_r))
    }
}

#[derive(Debug, Clone, Copy)]
struct MicAcousticResult {
    delay_samples: f32,
    directivity_gain: f32,
    air_lp_coeff: f32,
    proximity_gain: f32,
    doppler_ratio: f32,
}

#[inline]
fn compute_mic_acoustics(
    sample_rate: f32,
    rotor_angle: f32,
    rotor_radius_m: f32,
    tangential_vel: f32,
    directivity_focus: f32,
    am_depth: f32,
    mic_azimuth_rad: f32,
    mic_distance_m: f32,
    height_offset_m: f32,
    pattern: MicPolarPattern,
    air_absorption: f32,
    proximity_boost_db: f32,
    doppler_depth: f32,
) -> MicAcousticResult {
    let (sin_r, cos_r) = sincos_f32(rotor_angle);
    let (sin_m, cos_m) = sincos_f32(mic_azimuth_rad);
    let rx = rotor_radius_m * sin_r;
    let ry = rotor_radius_m * cos_r;
    let mx = mic_distance_m * sin_m;
    let my = mic_distance_m * cos_m;
    let dx = mx - rx;
    let dy = my - ry;
    let dz = height_offset_m;
    let dist = max_f32(sqrt_f32(dx * dx + dy * dy + dz * dz), 0.05);

    let inv_dist = 1.0 / dist;
    let ux = dx * inv_dist;
    let uy = dy * inv_dist;
    let tx = cos_r;
    let ty = -sin_r;
    let radial_vel = (tx * ux + ty * uy) * tangential_vel * doppler_depth;
    let doppler_ratio = clamp_f32(
        SPEED_OF_SOUND_MPS / max_f32(SPEED_OF_SOUND_MPS - radial_vel, 120.0),
        0.85,
        1.18,
    );

    let cos_beam = clamp_f32(sin_r * sin_m + cos_r * cos_m, -1.0, 1.0);
    let beam_norm = max_f32(0.5 + 0.5 * cos_beam, 0.0);
    let lobe = pow_f32(beam_norm, directivity_focus);
    let polar_gain = pattern.gain_for_cos_angle(cos_beam * 0.5 + 0.5);
    let am_gain = lerp_f32(1.0, 0.30 + 0.70 * lobe, am_depth) * lerp_f32(0.72, 1.0, polar_gain);
    let inv_sq = clamp_f32(mic_distance_m / dist, 0.45, 1.65);

    let base_delay_sec = dist / SPEED_OF_SOUND_MPS;
    let scaled_delay_sec = base_delay_sec * clamp_f32(doppler_depth, 0.0, 2.0) + 0.000_8;
    let delay_samples = clamp_f32(
        scaled_delay_sec * sample_rate,
        4.0,
        (MAX_DELAY_SAMPLES - 8) as f32,
    );

    let air_factor = clamp_f32(
        1.0 - air_absorption * (dist / max_f32(mic_distance_m + rotor_radius_m, 0.25)) * 0.42,
        0.12,
        1.0,
    );
    let prox_factor = smooth_step(
        mic_distance_m + rotor_radius_m,
        max_f32(mic_distance_m - rotor_radius_m, 0.05),
        dist,
    );
    let proximity_gain = db_to_gain(proximity_boost_db * prox_factor * 0.35);

    MicAcousticResult {
        delay_samples,
        directivity_gain: am_gain * inv_sq,
        air_lp_coeff: air_factor,
        proximity_gain,
        doppler_ratio,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotaryTelemetry {
    pub horn_rpm: f32,
    pub drum_rpm: f32,
    pub horn_hz: f32,
    pub drum_hz: f32,
    pub horn_angle_rad: f32,
    pub drum_angle_rad: f32,
    pub horn_doppler_cents: f32,
    pub drum_doppler_cents: f32,
    pub peak_left_db: f32,
    pub peak_right_db: f32,
    pub rms_left_db: f32,
    pub rms_right_db: f32,
    pub preamp_sag_db: f32,
    pub horn_energy_ratio: f32,
    pub clipped: bool,
    pub frames_processed: u64,
}

impl RotaryTelemetry {
    fn empty() -> Self {
        Self {
            horn_rpm: 0.0,
            drum_rpm: 0.0,
            horn_hz: 0.0,
            drum_hz: 0.0,
            horn_angle_rad: 0.0,
            drum_angle_rad: 0.0,
            horn_doppler_cents: 0.0,
            drum_doppler_cents: 0.0,
            peak_left_db: MIN_DB_FLOOR,
            peak_right_db: MIN_DB_FLOOR,
            rms_left_db: MIN_DB_FLOOR,
            rms_right_db: MIN_DB_FLOOR,
            preamp_sag_db: 0.0,
            horn_energy_ratio: 0.5,
            clipped: false,
            frames_processed: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TelemetrySnapshot {
    pub recent_horn_rpm: [f32; TELEMETRY_HISTORY_LEN],
    pub recent_drum_rpm: [f32; TELEMETRY_HISTORY_LEN],
    pub count: usize,
    pub write_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiagnosticReport {
    pub model: CabinetModel,
    pub model_name: &'static str,
    pub speed_mode: SpeedMode,
    pub sample_rate: f32,
    pub crossover_freq_hz: f32,
    pub telemetry: RotaryTelemetry,
}

pub struct RotaryLeslieEngine {
    config: RotaryConfig,
    crossover: LinkwitzRileyCrossover,
    preamp: TubePreampStage,
    horn_rotor: RotorKinematics,
    drum_rotor: RotorKinematics,
    horn_delay: DopplerDelayLine,
    drum_delay: DopplerDelayLine,
    horn_air_l: OnePoleLowpass,
    horn_air_r: OnePoleLowpass,
    drum_air_l: OnePoleLowpass,
    drum_air_r: OnePoleLowpass,
    cabinet: CabinetResonator,
    dry_wet_smoother: OnePoleSmoother,
    output_gain_smoother: OnePoleSmoother,
    width_smoother: OnePoleSmoother,
    balance_smoother: OnePoleSmoother,
    peak_l: f32,
    peak_r: f32,
    rms_sq_l: f32,
    rms_sq_r: f32,
    horn_energy_sq: f32,
    drum_energy_sq: f32,
    clipped: bool,
    frames_processed: u64,
    last_horn_ratio: f32,
    last_drum_ratio: f32,
    history_horn_rpm: [f32; TELEMETRY_HISTORY_LEN],
    history_drum_rpm: [f32; TELEMETRY_HISTORY_LEN],
    history_count: usize,
    history_write_idx: usize,
    history_decim_counter: u32,
}

impl RotaryLeslieEngine {
    pub fn new(config: RotaryConfig) -> Result<Self, RotaryError> {
        config.validate()?;
        let init_horn_hz = match config.speed_mode {
            SpeedMode::Stop | SpeedMode::BrakeHold => 0.0,
            SpeedMode::Chorale => config.horn.slow_hz,
            SpeedMode::Tremolo => config.horn.fast_hz,
        };
        let init_drum_hz = match config.speed_mode {
            SpeedMode::Stop | SpeedMode::BrakeHold => 0.0,
            SpeedMode::Chorale => config.drum.slow_hz,
            SpeedMode::Tremolo => config.drum.fast_hz,
        };
        let mut horn_rotor = RotorKinematics::new(config.horn, init_horn_hz);
        let mut drum_rotor = RotorKinematics::new(config.drum, init_drum_hz);
        horn_rotor.apply_mode(config.speed_mode, config.brake_position);
        drum_rotor.apply_mode(config.speed_mode, config.brake_position);

        Ok(Self {
            crossover: LinkwitzRileyCrossover::new(
                config.sample_rate,
                config.crossover_freq_hz,
                config.crossover_slope,
            ),
            preamp: TubePreampStage::new(config.sample_rate, config.preamp),
            horn_rotor,
            drum_rotor,
            horn_delay: DopplerDelayLine::new(),
            drum_delay: DopplerDelayLine::new(),
            horn_air_l: OnePoleLowpass::new(),
            horn_air_r: OnePoleLowpass::new(),
            drum_air_l: OnePoleLowpass::new(),
            drum_air_r: OnePoleLowpass::new(),
            cabinet: CabinetResonator::new(config.sample_rate, config.cabinet),
            dry_wet_smoother: OnePoleSmoother::new(config.dry_wet_mix, config.sample_rate, 0.012),
            output_gain_smoother: OnePoleSmoother::new(
                db_to_gain(config.output_gain_db),
                config.sample_rate,
                0.015,
            ),
            width_smoother: OnePoleSmoother::new(config.stereo_width, config.sample_rate, 0.015),
            balance_smoother: OnePoleSmoother::new(
                db_to_gain(config.horn_drum_balance_db),
                config.sample_rate,
                0.015,
            ),
            config,
            peak_l: 0.0,
            peak_r: 0.0,
            rms_sq_l: 0.0,
            rms_sq_r: 0.0,
            horn_energy_sq: 0.0,
            drum_energy_sq: 0.0,
            clipped: false,
            frames_processed: 0,
            last_horn_ratio: 1.0,
            last_drum_ratio: 1.0,
            history_horn_rpm: [0.0; TELEMETRY_HISTORY_LEN],
            history_drum_rpm: [0.0; TELEMETRY_HISTORY_LEN],
            history_count: 0,
            history_write_idx: 0,
            history_decim_counter: 0,
        })
    }

    pub fn from_preset(sample_rate: f32, model: CabinetModel) -> Result<Self, RotaryError> {
        let cfg = RotaryPresetLibrary::preset_config(sample_rate, model)?;
        Self::new(cfg)
    }

    pub fn reset(&mut self) {
        self.crossover.reset();
        self.preamp.reset();
        let init_horn_hz = match self.config.speed_mode {
            SpeedMode::Stop | SpeedMode::BrakeHold => 0.0,
            SpeedMode::Chorale => self.config.horn.slow_hz,
            SpeedMode::Tremolo => self.config.horn.fast_hz,
        };
        let init_drum_hz = match self.config.speed_mode {
            SpeedMode::Stop | SpeedMode::BrakeHold => 0.0,
            SpeedMode::Chorale => self.config.drum.slow_hz,
            SpeedMode::Tremolo => self.config.drum.fast_hz,
        };
        self.horn_rotor.reset(init_horn_hz);
        self.drum_rotor.reset(init_drum_hz);
        self.horn_rotor
            .apply_mode(self.config.speed_mode, self.config.brake_position);
        self.drum_rotor
            .apply_mode(self.config.speed_mode, self.config.brake_position);
        self.horn_delay.reset();
        self.drum_delay.reset();
        self.horn_air_l.reset();
        self.horn_air_r.reset();
        self.drum_air_l.reset();
        self.drum_air_r.reset();
        self.cabinet.reset();
        self.dry_wet_smoother.snap(self.config.dry_wet_mix);
        self.output_gain_smoother
            .snap(db_to_gain(self.config.output_gain_db));
        self.width_smoother.snap(self.config.stereo_width);
        self.balance_smoother
            .snap(db_to_gain(self.config.horn_drum_balance_db));
        self.peak_l = 0.0;
        self.peak_r = 0.0;
        self.rms_sq_l = 0.0;
        self.rms_sq_r = 0.0;
        self.horn_energy_sq = 0.0;
        self.drum_energy_sq = 0.0;
        self.clipped = false;
        self.frames_processed = 0;
        self.last_horn_ratio = 1.0;
        self.last_drum_ratio = 1.0;
        self.history_horn_rpm = [0.0; TELEMETRY_HISTORY_LEN];
        self.history_drum_rpm = [0.0; TELEMETRY_HISTORY_LEN];
        self.history_count = 0;
        self.history_write_idx = 0;
        self.history_decim_counter = 0;
    }

    pub fn set_config(&mut self, config: RotaryConfig) -> Result<(), RotaryError> {
        config.validate()?;
        self.crossover.configure(
            config.sample_rate,
            config.crossover_freq_hz,
            config.crossover_slope,
        );
        self.preamp.configure(config.sample_rate, config.preamp);
        self.horn_rotor.set_params(config.horn);
        self.drum_rotor.set_params(config.drum);
        self.horn_rotor
            .apply_mode(config.speed_mode, config.brake_position);
        self.drum_rotor
            .apply_mode(config.speed_mode, config.brake_position);
        self.cabinet.configure(config.sample_rate, config.cabinet);
        self.dry_wet_smoother.set_time(config.sample_rate, 0.012);
        self.output_gain_smoother
            .set_time(config.sample_rate, 0.015);
        self.width_smoother.set_time(config.sample_rate, 0.015);
        self.balance_smoother.set_time(config.sample_rate, 0.015);
        self.config = config;
        Ok(())
    }

    pub fn config(&self) -> &RotaryConfig {
        &self.config
    }

    pub fn set_speed_mode(&mut self, mode: SpeedMode) {
        self.config.speed_mode = mode;
        self.horn_rotor.apply_mode(mode, self.config.brake_position);
        self.drum_rotor.apply_mode(mode, self.config.brake_position);
    }

    pub fn toggle_fast_slow(&mut self) {
        let next = match self.config.speed_mode {
            SpeedMode::Tremolo => SpeedMode::Chorale,
            SpeedMode::Chorale | SpeedMode::Stop | SpeedMode::BrakeHold => SpeedMode::Tremolo,
        };
        self.set_speed_mode(next);
    }

    pub fn set_brake_position(&mut self, pos: BrakePosition) {
        self.config.brake_position = pos;
        if self.config.speed_mode == SpeedMode::BrakeHold {
            self.horn_rotor.apply_mode(SpeedMode::BrakeHold, pos);
            self.drum_rotor.apply_mode(SpeedMode::BrakeHold, pos);
        }
    }

    pub fn set_dry_wet(&mut self, mix: f32) -> Result<(), RotaryError> {
        if !is_finite_f32(mix) || mix < 0.0 || mix > 1.0 {
            return Err(RotaryError::InvalidDryWetMix);
        }
        self.config.dry_wet_mix = mix;
        Ok(())
    }

    pub fn set_output_gain_db(&mut self, db: f32) -> Result<(), RotaryError> {
        if !is_finite_f32(db) || db < MIN_OUTPUT_GAIN_DB || db > MAX_OUTPUT_GAIN_DB {
            return Err(RotaryError::InvalidOutputGain);
        }
        self.config.output_gain_db = db;
        Ok(())
    }

    pub fn set_drive_db(&mut self, drive_db: f32) -> Result<(), RotaryError> {
        if !is_finite_f32(drive_db) || drive_db < 0.0 || drive_db > MAX_DRIVE_DB {
            return Err(RotaryError::InvalidDriveAmount);
        }
        self.config.preamp.drive_db = drive_db;
        self.config.preamp.enabled = drive_db > 0.05;
        self.preamp
            .configure(self.config.sample_rate, self.config.preamp);
        Ok(())
    }

    pub fn set_doppler_depth(&mut self, depth: f32) -> Result<(), RotaryError> {
        if !is_finite_f32(depth) || depth < 0.0 || depth > 2.0 {
            return Err(RotaryError::InvalidDopplerDepth);
        }
        self.config.doppler_depth = depth;
        Ok(())
    }

    pub fn set_stereo_width(&mut self, width: f32) -> Result<(), RotaryError> {
        if !is_finite_f32(width) || width < 0.0 || width > MAX_STEREO_WIDTH {
            return Err(RotaryError::InvalidStereoWidth);
        }
        self.config.stereo_width = width;
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn horn_rpm(&self) -> f32 {
        self.horn_rotor.rpm()
    }

    pub fn drum_rpm(&self) -> f32 {
        self.drum_rotor.rpm()
    }

    pub fn horn_angle_rad(&self) -> f32 {
        self.horn_rotor.angle_rad
    }

    pub fn drum_angle_rad(&self) -> f32 {
        self.drum_rotor.angle_rad
    }

    pub fn telemetry(&self) -> RotaryTelemetry {
        if self.frames_processed == 0 {
            return RotaryTelemetry::empty();
        }
        let horn_cents = 1_200.0 * log10_f32(max_f32(self.last_horn_ratio, 0.01)) / log10_f32(2.0);
        let drum_cents = 1_200.0 * log10_f32(max_f32(self.last_drum_ratio, 0.01)) / log10_f32(2.0);
        let total_e = max_f32(self.horn_energy_sq + self.drum_energy_sq, 1.0e-12);
        RotaryTelemetry {
            horn_rpm: self.horn_rotor.rpm(),
            drum_rpm: self.drum_rotor.rpm(),
            horn_hz: self.horn_rotor.freq_hz(),
            drum_hz: self.drum_rotor.freq_hz(),
            horn_angle_rad: self.horn_rotor.angle_rad,
            drum_angle_rad: self.drum_rotor.angle_rad,
            horn_doppler_cents: horn_cents,
            drum_doppler_cents: drum_cents,
            peak_left_db: gain_to_db(self.peak_l),
            peak_right_db: gain_to_db(self.peak_r),
            rms_left_db: gain_to_db(sqrt_f32(self.rms_sq_l)),
            rms_right_db: gain_to_db(sqrt_f32(self.rms_sq_r)),
            preamp_sag_db: self.preamp.last_sag_reduction_db,
            horn_energy_ratio: clamp_f32(self.horn_energy_sq / total_e, 0.0, 1.0),
            clipped: self.clipped,
            frames_processed: self.frames_processed,
        }
    }

    pub fn telemetry_history(&self) -> TelemetrySnapshot {
        TelemetrySnapshot {
            recent_horn_rpm: self.history_horn_rpm,
            recent_drum_rpm: self.history_drum_rpm,
            count: self.history_count,
            write_index: self.history_write_idx,
        }
    }

    pub fn diagnostic_snapshot(&self) -> DiagnosticReport {
        DiagnosticReport {
            model: self.config.cabinet.model,
            model_name: RotaryPresetLibrary::model_name(self.config.cabinet.model),
            speed_mode: self.config.speed_mode,
            sample_rate: self.config.sample_rate,
            crossover_freq_hz: self.config.crossover_freq_hz,
            telemetry: self.telemetry(),
        }
    }

    #[inline]
    fn record_history(&mut self) {
        let interval = max_f32(self.config.sample_rate * 0.025, 64.0) as u32;
        self.history_decim_counter = self.history_decim_counter.wrapping_add(1);
        if self.history_decim_counter >= interval {
            self.history_decim_counter = 0;
            self.history_horn_rpm[self.history_write_idx] = self.horn_rotor.rpm();
            self.history_drum_rpm[self.history_write_idx] = self.drum_rotor.rpm();
            self.history_write_idx = (self.history_write_idx + 1) % TELEMETRY_HISTORY_LEN;
            if self.history_count < TELEMETRY_HISTORY_LEN {
                self.history_count += 1;
            }
        }
    }

    #[inline]
    fn update_meters(&mut self, out_l: f32, out_r: f32, horn_e: f32, drum_e: f32) {
        let al = abs_f32(out_l);
        let ar = abs_f32(out_r);
        self.peak_l = max_f32(self.peak_l * 0.9995, al);
        self.peak_r = max_f32(self.peak_r * 0.9995, ar);
        let alpha = 0.002;
        self.rms_sq_l += (out_l * out_l - self.rms_sq_l) * alpha;
        self.rms_sq_r += (out_r * out_r - self.rms_sq_r) * alpha;
        self.horn_energy_sq += (horn_e * horn_e - self.horn_energy_sq) * alpha;
        self.drum_energy_sq += (drum_e * drum_e - self.drum_energy_sq) * alpha;
        if al > 1.0 || ar > 1.0 {
            self.clipped = true;
        }
        self.frames_processed = self.frames_processed.wrapping_add(1);
        self.record_history();
    }

    pub fn process_sample_stereo(
        &mut self,
        left: f32,
        right: f32,
    ) -> Result<(f32, f32), RotaryError> {
        if !is_finite_f32(left) || !is_finite_f32(right) {
            return Err(RotaryError::NonFiniteInput);
        }
        if self.config.bypass {
            self.update_meters(left, right, 0.0, 0.0);
            return Ok((left, right));
        }

        let dt = 1.0 / self.config.sample_rate;
        let mono = 0.5 * (left + right);
        let driven = self.preamp.process(mono);
        let (low_band, high_band) = self.crossover.split(driven);

        self.horn_delay.push(high_band);
        self.drum_delay.push(low_band);

        let (horn_angle, horn_vel) = self.horn_rotor.step(dt);
        let (drum_angle, drum_vel) = self.drum_rotor.step(dt);

        let horn_l_ac = compute_mic_acoustics(
            self.config.sample_rate,
            horn_angle,
            self.config.horn.radius_m,
            horn_vel,
            self.config.horn.directivity_focus,
            self.config.horn.am_depth,
            self.config.horn_mics.left_azimuth_rad,
            self.config.horn_mics.distance_m,
            self.config.horn_mics.height_offset_m,
            self.config.horn_mics.pattern,
            self.config.horn_mics.air_absorption,
            self.config.horn_mics.proximity_boost_db,
            self.config.doppler_depth,
        );
        let horn_r_ac = compute_mic_acoustics(
            self.config.sample_rate,
            horn_angle,
            self.config.horn.radius_m,
            horn_vel,
            self.config.horn.directivity_focus,
            self.config.horn.am_depth,
            self.config.horn_mics.right_azimuth_rad,
            self.config.horn_mics.distance_m,
            self.config.horn_mics.height_offset_m,
            self.config.horn_mics.pattern,
            self.config.horn_mics.air_absorption,
            self.config.horn_mics.proximity_boost_db,
            self.config.doppler_depth,
        );
        let drum_l_ac = compute_mic_acoustics(
            self.config.sample_rate,
            drum_angle,
            self.config.drum.radius_m,
            drum_vel,
            self.config.drum.directivity_focus,
            self.config.drum.am_depth,
            self.config.drum_mics.left_azimuth_rad,
            self.config.drum_mics.distance_m,
            self.config.drum_mics.height_offset_m,
            self.config.drum_mics.pattern,
            self.config.drum_mics.air_absorption,
            self.config.drum_mics.proximity_boost_db,
            self.config.doppler_depth,
        );
        let drum_r_ac = compute_mic_acoustics(
            self.config.sample_rate,
            drum_angle,
            self.config.drum.radius_m,
            drum_vel,
            self.config.drum.directivity_focus,
            self.config.drum.am_depth,
            self.config.drum_mics.right_azimuth_rad,
            self.config.drum_mics.distance_m,
            self.config.drum_mics.height_offset_m,
            self.config.drum_mics.pattern,
            self.config.drum_mics.air_absorption,
            self.config.drum_mics.proximity_boost_db,
            self.config.doppler_depth,
        );

        self.last_horn_ratio = 0.5 * (horn_l_ac.doppler_ratio + horn_r_ac.doppler_ratio);
        self.last_drum_ratio = 0.5 * (drum_l_ac.doppler_ratio + drum_r_ac.doppler_ratio);

        let horn_raw_l = self.horn_delay.read_fractional(horn_l_ac.delay_samples);
        let horn_raw_r = self.horn_delay.read_fractional(horn_r_ac.delay_samples);
        let horn_pol_r = if self.config.horn_mics.invert_right_polarity {
            -1.0
        } else {
            1.0
        };
        let horn_l = self.horn_air_l.process(horn_raw_l, horn_l_ac.air_lp_coeff)
            * horn_l_ac.directivity_gain
            * horn_l_ac.proximity_gain;
        let horn_r = self.horn_air_r.process(horn_raw_r, horn_r_ac.air_lp_coeff)
            * horn_r_ac.directivity_gain
            * horn_r_ac.proximity_gain
            * horn_pol_r;

        let drum_raw_l = self.drum_delay.read_fractional(drum_l_ac.delay_samples);
        let drum_raw_r = self.drum_delay.read_fractional(drum_r_ac.delay_samples);
        let drum_pol_r = if self.config.drum_mics.invert_right_polarity {
            -1.0
        } else {
            1.0
        };
        let drum_l = self.drum_air_l.process(drum_raw_l, drum_l_ac.air_lp_coeff)
            * drum_l_ac.directivity_gain
            * drum_l_ac.proximity_gain;
        let drum_r = self.drum_air_r.process(drum_raw_r, drum_r_ac.air_lp_coeff)
            * drum_r_ac.directivity_gain
            * drum_r_ac.proximity_gain
            * drum_pol_r;

        let bal = self
            .balance_smoother
            .next(db_to_gain(self.config.horn_drum_balance_db));
        let wet_sum_l = horn_l * bal + drum_l;
        let wet_sum_r = horn_r * bal + drum_r;

        let (cab_l, cab_r) = self.cabinet.process_stereo(wet_sum_l, wet_sum_r);

        let width = self.width_smoother.next(self.config.stereo_width);
        let mid = 0.5 * (cab_l + cab_r);
        let side = 0.5 * (cab_l - cab_r) * width;
        let wide_l = mid + side;
        let wide_r = mid - side;

        let mix = self.dry_wet_smoother.next(self.config.dry_wet_mix);
        let gain = self
            .output_gain_smoother
            .next(db_to_gain(self.config.output_gain_db));
        let out_l = sanitize_sample(lerp_f32(left, wide_l, mix) * gain);
        let out_r = sanitize_sample(lerp_f32(right, wide_r, mix) * gain);

        let horn_e = 0.5 * (abs_f32(horn_l * bal) + abs_f32(horn_r * bal));
        let drum_e = 0.5 * (abs_f32(drum_l) + abs_f32(drum_r));
        self.update_meters(out_l, out_r, horn_e, drum_e);
        Ok((out_l, out_r))
    }

    pub fn process_sample_mono(&mut self, input: f32) -> Result<(f32, f32), RotaryError> {
        self.process_sample_stereo(input, input)
    }

    pub fn process_block_stereo(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<usize, RotaryError> {
        let len = in_left.len();
        if len != in_right.len() || len != out_left.len() || len != out_right.len() {
            return Err(RotaryError::InvalidBlockSize);
        }
        if len > MAX_BLOCK_SAMPLES {
            return Err(RotaryError::InvalidBlockSize);
        }
        for i in 0..len {
            let (l, r) = self.process_sample_stereo(in_left[i], in_right[i])?;
            out_left[i] = l;
            out_right[i] = r;
        }
        Ok(len)
    }

    pub fn process_block_mono_to_stereo(
        &mut self,
        input: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<usize, RotaryError> {
        let len = input.len();
        if len != out_left.len() || len != out_right.len() || len > MAX_BLOCK_SAMPLES {
            return Err(RotaryError::InvalidBlockSize);
        }
        for i in 0..len {
            let (l, r) = self.process_sample_mono(input[i])?;
            out_left[i] = l;
            out_right[i] = r;
        }
        Ok(len)
    }

    pub fn process_interleaved_stereo(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<usize, RotaryError> {
        if input.len() != output.len() || (input.len() & 1) != 0 {
            return Err(RotaryError::InvalidBlockSize);
        }
        let frames = input.len() / 2;
        if frames > MAX_BLOCK_SAMPLES {
            return Err(RotaryError::InvalidBlockSize);
        }
        for i in 0..frames {
            let base = i * 2;
            let (l, r) = self.process_sample_stereo(input[base], input[base + 1])?;
            output[base] = l;
            output[base + 1] = r;
        }
        Ok(frames)
    }
}

#[cfg(test)]
mod tests;
