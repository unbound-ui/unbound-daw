#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = 3.141_592_653_589_793_238_46;
const TAU: f64 = 6.283_185_307_179_586_476_92;
const FRAC_PI_2: f64 = 1.570_796_326_794_896_619_23;
const FRAC_PI_4: f64 = 0.785_398_163_397_448_309_62;
const LN_2: f64 = 0.693_147_180_559_945_309_42;
const LN_10: f64 = 2.302_585_092_994_045_684_02;
const LOG10_E: f64 = 0.434_294_481_903_251_827_65;
const SQRT_2: f64 = 1.414_213_562_373_095_048_80;
const FRAC_1_SQRT_2: f64 = 0.707_106_781_186_547_524_40;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_PIVOT_HZ: f64 = 80.0;
const MAX_PIVOT_HZ: f64 = 12_000.0;
const MIN_TILT_DB: f64 = -18.0;
const MAX_TILT_DB: f64 = 18.0;
const MIN_TILT_Q: f64 = 0.30;
const MAX_TILT_Q: f64 = 1.50;
const MIN_BASS_HZ: f64 = 25.0;
const MAX_BASS_HZ: f64 = 800.0;
const MIN_TREBLE_HZ: f64 = 1_200.0;
const MAX_TREBLE_HZ: f64 = 18_000.0;
const MIN_SHELF_DB: f64 = -15.0;
const MAX_SHELF_DB: f64 = 15.0;
const MIN_BAXANDALL_Q: f64 = 0.30;
const MAX_BAXANDALL_Q: f64 = 1.00;
const MIN_SUB_HP_HZ: f64 = 8.0;
const MAX_SUB_HP_HZ: f64 = 180.0;
const MIN_ULTRA_LP_HZ: f64 = 8_000.0;
const MAX_ULTRA_LP_HZ: f64 = 24_000.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 24.0;
const MAX_SMOOTHING_MS: f64 = 500.0;
const DENORMAL_FLOOR: f64 = 1.0e-24;
const ZERO_DB_EPSILON: f64 = 1.0e-9;
const SMOOTH_SNAP_EPSILON: f64 = 1.0e-12;
const NYQUIST_SAFETY_RATIO: f64 = 0.475;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TiltBaxandallError {
    InvalidSampleRate,
    InvalidPivotFrequency,
    InvalidTiltGain,
    InvalidTiltQ,
    InvalidBassFrequency,
    InvalidBassGain,
    InvalidTrebleFrequency,
    InvalidTrebleGain,
    InvalidBaxandallQ,
    InvalidSubHpFrequency,
    InvalidUltraLpFrequency,
    InvalidOutputTrim,
    InvalidSmoothingMs,
    InvalidBufferLength,
    InvalidEvaluationFrequency,
}

impl fmt::Display for TiltBaxandallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 384000 赫兹之间且为有限数值",
            Self::InvalidPivotFrequency => {
                "倾斜均衡枢轴频率无效，必须在允许范围且低于奈奎斯特安全上限"
            }
            Self::InvalidTiltGain => "倾斜均衡增益无效，必须在负 18 至正 18 分贝之间",
            Self::InvalidTiltQ => "倾斜均衡品质因数无效，必须在 0.30 至 1.50 之间",
            Self::InvalidBassFrequency => {
                "低频搁架拐点频率无效，必须在允许范围且低于奈奎斯特安全上限"
            }
            Self::InvalidBassGain => "低频搁架增益无效，必须在负 15 至正 15 分贝之间",
            Self::InvalidTrebleFrequency => {
                "高频搁架拐点频率无效，必须在允许范围且低于奈奎斯特安全上限"
            }
            Self::InvalidTrebleGain => "高频搁架增益无效，必须在负 15 至正 15 分贝之间",
            Self::InvalidBaxandallQ => "巴克桑达尔搁架品质因数无效，必须在 0.30 至 1.00 之间",
            Self::InvalidSubHpFrequency => {
                "亚低频高通保护频率无效，必须在允许范围且低于奈奎斯特安全上限"
            }
            Self::InvalidUltraLpFrequency => {
                "超高频低通保护频率无效，必须在允许范围且低于奈奎斯特安全上限"
            }
            Self::InvalidOutputTrim => "输出微调增益无效，必须在负 24 至正 24 分贝之间",
            Self::InvalidSmoothingMs => "系数平滑时间无效，必须在 0 至 500 毫秒之间",
            Self::InvalidBufferLength => {
                "音频缓冲区长度无效，左右声道长度必须一致且交错缓冲区必须为偶数"
            }
            Self::InvalidEvaluationFrequency => "频响评估频率无效，必须大于 0 且低于奈奎斯特频率",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TiltOrder {
    FirstOrder,
    SecondOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterTopology {
    Tdf2,
    Svf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelMode {
    Stereo,
    MidSide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BalancePreset {
    FlatBypass,
    WarmMastering,
    AiryPresence,
    BroadcastClarity,
    VinylGentleTilt,
    MidFocusSideAir,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelBandParams {
    pub tilt_db: f64,
    pub pivot_hz: f64,
    pub tilt_order: TiltOrder,
    pub tilt_q: f64,
    pub bass_db: f64,
    pub bass_freq_hz: f64,
    pub treble_db: f64,
    pub treble_freq_hz: f64,
    pub baxandall_q: f64,
    pub sub_hp_enabled: bool,
    pub sub_hp_freq_hz: f64,
    pub ultra_lp_enabled: bool,
    pub ultra_lp_freq_hz: f64,
    pub output_trim_db: f64,
}

fn chk(v: f64, lo: f64, hi: f64, err: TiltBaxandallError) -> Result<(), TiltBaxandallError> {
    if v.is_finite() && v >= lo && v <= hi {
        Ok(())
    } else {
        Err(err)
    }
}

impl ChannelBandParams {
    pub fn flat() -> Self {
        Self {
            tilt_db: 0.0,
            pivot_hz: 1_000.0,
            tilt_order: TiltOrder::FirstOrder,
            tilt_q: FRAC_1_SQRT_2,
            bass_db: 0.0,
            bass_freq_hz: 120.0,
            treble_db: 0.0,
            treble_freq_hz: 6_000.0,
            baxandall_q: 0.55,
            sub_hp_enabled: false,
            sub_hp_freq_hz: 24.0,
            ultra_lp_enabled: false,
            ultra_lp_freq_hz: 20_000.0,
            output_trim_db: 0.0,
        }
    }

    pub fn is_unity_bypass(&self) -> bool {
        abs_f64(self.tilt_db) <= ZERO_DB_EPSILON
            && abs_f64(self.bass_db) <= ZERO_DB_EPSILON
            && abs_f64(self.treble_db) <= ZERO_DB_EPSILON
            && abs_f64(self.output_trim_db) <= ZERO_DB_EPSILON
            && !self.sub_hp_enabled
            && !self.ultra_lp_enabled
    }

    pub fn validate(&self, fs: f64) -> Result<(), TiltBaxandallError> {
        use TiltBaxandallError as E;
        let n = fs * NYQUIST_SAFETY_RATIO;
        let c = chk;
        c(
            self.pivot_hz,
            MIN_PIVOT_HZ,
            MAX_PIVOT_HZ.min(n),
            E::InvalidPivotFrequency,
        )?;
        c(self.tilt_db, MIN_TILT_DB, MAX_TILT_DB, E::InvalidTiltGain)?;
        c(self.tilt_q, MIN_TILT_Q, MAX_TILT_Q, E::InvalidTiltQ)?;
        c(
            self.bass_freq_hz,
            MIN_BASS_HZ,
            MAX_BASS_HZ.min(n),
            E::InvalidBassFrequency,
        )?;
        c(self.bass_db, MIN_SHELF_DB, MAX_SHELF_DB, E::InvalidBassGain)?;
        c(
            self.treble_freq_hz,
            MIN_TREBLE_HZ,
            MAX_TREBLE_HZ.min(n),
            E::InvalidTrebleFrequency,
        )?;
        c(
            self.treble_db,
            MIN_SHELF_DB,
            MAX_SHELF_DB,
            E::InvalidTrebleGain,
        )?;
        c(
            self.baxandall_q,
            MIN_BAXANDALL_Q,
            MAX_BAXANDALL_Q,
            E::InvalidBaxandallQ,
        )?;
        c(
            self.sub_hp_freq_hz,
            MIN_SUB_HP_HZ,
            MAX_SUB_HP_HZ.min(n),
            E::InvalidSubHpFrequency,
        )?;
        c(
            self.output_trim_db,
            MIN_TRIM_DB,
            MAX_TRIM_DB,
            E::InvalidOutputTrim,
        )?;
        let lp = self.ultra_lp_freq_hz;
        let ok = if self.ultra_lp_enabled {
            lp.is_finite() && lp >= MIN_ULTRA_LP_HZ && lp <= MAX_ULTRA_LP_HZ.min(n)
        } else {
            lp.is_finite() && lp > 0.0
        };
        if ok {
            Ok(())
        } else {
            Err(E::InvalidUltraLpFrequency)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TiltBaxandallConfig {
    pub sample_rate_hz: f64,
    pub topology: FilterTopology,
    pub channel_mode: ChannelMode,
    pub link_channels: bool,
    pub bypass: bool,
    pub smoothing_ms: f64,
    pub primary: ChannelBandParams,
    pub secondary: ChannelBandParams,
}

impl TiltBaxandallConfig {
    pub fn default_for_sample_rate(sample_rate_hz: f64) -> Self {
        let mut band = ChannelBandParams::flat();
        let safe_lp = 20_000.0_f64.min(sample_rate_hz * 0.45);
        if safe_lp >= MIN_ULTRA_LP_HZ {
            band.ultra_lp_freq_hz = safe_lp;
        }
        Self {
            sample_rate_hz,
            topology: FilterTopology::Svf,
            channel_mode: ChannelMode::Stereo,
            link_channels: true,
            bypass: false,
            smoothing_ms: 12.0,
            primary: band,
            secondary: band,
        }
    }

    pub fn from_preset(fs: f64, preset: BalancePreset) -> Self {
        let mut cfg = Self::default_for_sample_rate(fs);
        let lp = 20_000.0_f64.min(fs * 0.44);
        let lp_on = lp >= MIN_ULTRA_LP_HZ;
        let (p, s) = (&mut cfg.primary, &mut cfg.secondary);
        match preset {
            BalancePreset::FlatBypass => {}
            BalancePreset::WarmMastering => {
                (p.tilt_db, p.pivot_hz, p.bass_db, p.bass_freq_hz) = (-1.8, 900.0, 1.2, 95.0);
                (p.treble_db, p.treble_freq_hz, p.baxandall_q) = (0.6, 8_500.0, 0.50);
                (p.sub_hp_enabled, p.sub_hp_freq_hz) = (true, 22.0);
                (p.ultra_lp_enabled, p.ultra_lp_freq_hz) = (lp_on, MIN_ULTRA_LP_HZ.max(lp));
            }
            BalancePreset::AiryPresence => {
                (p.tilt_db, p.pivot_hz) = (2.4, 1_100.0);
                (p.tilt_order, p.tilt_q) = (TiltOrder::SecondOrder, 0.65);
                (p.bass_db, p.bass_freq_hz) = (0.8, 80.0);
                (p.treble_db, p.treble_freq_hz) = (1.5, 7_200.0);
            }
            BalancePreset::BroadcastClarity => {
                cfg.topology = FilterTopology::Tdf2;
                (p.tilt_db, p.pivot_hz, p.bass_db, p.bass_freq_hz) = (3.0, 850.0, -1.5, 140.0);
                (p.treble_db, p.treble_freq_hz) = (1.0, 5_000.0);
                (p.sub_hp_enabled, p.sub_hp_freq_hz) = (true, 45.0);
            }
            BalancePreset::VinylGentleTilt => {
                (p.tilt_db, p.pivot_hz, p.bass_db, p.bass_freq_hz) = (-1.2, 1_250.0, 0.5, 110.0);
                (p.treble_db, p.treble_freq_hz) = (-0.8, 9_000.0);
                (p.sub_hp_enabled, p.sub_hp_freq_hz) = (true, 28.0);
                let lp_hz = MIN_ULTRA_LP_HZ.max(18_500.0_f64.min(lp));
                (p.ultra_lp_enabled, p.ultra_lp_freq_hz) = (lp_on, lp_hz);
            }
            BalancePreset::MidFocusSideAir => {
                (cfg.channel_mode, cfg.link_channels) = (ChannelMode::MidSide, false);
                (p.tilt_db, p.pivot_hz, p.bass_db, p.bass_freq_hz) = (-0.8, 750.0, 1.4, 90.0);
                (p.sub_hp_enabled, p.sub_hp_freq_hz) = (true, 20.0);
                (s.tilt_db, s.pivot_hz, s.tilt_order) = (2.8, 1_400.0, TiltOrder::SecondOrder);
                (s.treble_db, s.treble_freq_hz) = (2.0, 6_500.0);
                (s.sub_hp_enabled, s.sub_hp_freq_hz) = (true, 95.0);
            }
        }
        if cfg.link_channels {
            cfg.secondary = cfg.primary;
        }
        cfg
    }

    pub fn validate(&self) -> Result<(), TiltBaxandallError> {
        chk(
            self.sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            TiltBaxandallError::InvalidSampleRate,
        )?;
        chk(
            self.smoothing_ms,
            0.0,
            MAX_SMOOTHING_MS,
            TiltBaxandallError::InvalidSmoothingMs,
        )?;
        self.primary.validate(self.sample_rate_hz)?;
        if !self.link_channels {
            self.secondary.validate(self.sample_rate_hz)?;
        }
        Ok(())
    }

    pub fn effective_secondary(&self) -> ChannelBandParams {
        if self.link_channels {
            self.primary
        } else {
            self.secondary
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelMeterSnapshot {
    pub input_peak_l: f32,
    pub input_peak_r: f32,
    pub output_peak_l: f32,
    pub output_peak_r: f32,
    pub processed_frames: u64,
    pub is_effective_bypass: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrequencyPointResponse {
    pub freq_hz: f64,
    pub magnitude_linear: f64,
    pub magnitude_db: f64,
    pub phase_rad: f64,
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_FLOOR { 0.0 } else { x }
}

fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) >= 4_503_599_627_370_496.0 {
        return x;
    }
    let t = (x as i64) as f64;
    if x < t { t - 1.0 } else { t }
}

pub fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) as i64) - 1023;
    let half_exp = if exp >= 0 { exp / 2 } else { (exp - 1) / 2 };
    let mut y =
        f64::from_bits((((half_exp + 1023) as u64) << 52) | ((bits & 0x000f_ffff_ffff_ffff) >> 1));
    for _ in 0..6 {
        y = 0.5 * (y + x / y);
    }
    y
}

pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_negative() { 0.0 } else { x };
    }
    if x < -708.0 {
        return 0.0;
    }
    if x > 709.0 {
        return f64::MAX;
    }
    let k_float = floor_f64(x / LN_2 + 0.5);
    let r = x - k_float * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    for n in 1..=14 {
        term *= r / (n as f64);
        sum += term;
    }
    let scale_exp = (k_float as i64) + 1023;
    if scale_exp <= 0 {
        0.0
    } else {
        sum * f64::from_bits((scale_exp as u64) << 52)
    }
}

pub fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -1.0e30;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) as i64) - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52));
    if m > SQRT_2 {
        m *= 0.5;
        exp += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut pow_u = u;
    let mut sum = 0.0;
    for idx in 0..10 {
        sum += pow_u / ((2 * idx + 1) as f64);
        pow_u *= u2;
    }
    2.0 * sum + (exp as f64) * LN_2
}

pub fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

pub fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * LOG10_E
}

pub fn db_to_linear(db: f64) -> f64 {
    if abs_f64(db) <= ZERO_DB_EPSILON {
        1.0
    } else {
        pow10_f64(db * 0.05)
    }
}

pub fn linear_to_db(linear: f64) -> f64 {
    if linear <= 1.0e-15 {
        -300.0
    } else {
        20.0 * log10_f64(linear)
    }
}

pub fn sin_cos_f64(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (0.0, 1.0);
    }
    let q_float = floor_f64(x / FRAC_PI_2 + 0.5);
    let quadrant = (q_float as i64).rem_euclid(4);
    let r = x - q_float * FRAC_PI_2;
    let r2 = r * r;
    let sin_r = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5_040.0
                        + r2 * (1.0 / 362_880.0
                            + r2 * (-1.0 / 39_916_800.0 + r2 * (1.0 / 6_227_020_800.0)))))));
    let cos_r = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0
                + r2 * (-1.0 / 720.0
                    + r2 * (1.0 / 40_320.0
                        + r2 * (-1.0 / 3_628_800.0 + r2 * (1.0 / 479_001_600.0))))));
    match quadrant {
        0 => (sin_r, cos_r),
        1 => (cos_r, -sin_r),
        2 => (-sin_r, -cos_r),
        _ => (-cos_r, sin_r),
    }
}

pub fn tan_f64(x: f64) -> f64 {
    let (s, c) = sin_cos_f64(x);
    if abs_f64(c) < 1.0e-15 {
        if s >= 0.0 { 1.0e15 } else { -1.0e15 }
    } else {
        s / c
    }
}

fn atan_unit_f64(z: f64) -> f64 {
    let z2 = z * z;
    let mut term = z;
    let mut sum = 0.0;
    let mut sign = 1.0;
    for idx in 0..13 {
        sum += sign * term / ((2 * idx + 1) as f64);
        term *= z2;
        sign = -sign;
    }
    sum
}

pub fn atan2_f64(y: f64, x: f64) -> f64 {
    if abs_f64(x) < 1.0e-18 && abs_f64(y) < 1.0e-18 {
        return 0.0;
    }
    let (ax, ay) = (abs_f64(x), abs_f64(y));
    let reduce = |r: f64| {
        if r > 0.414_213_562_373_095_05 {
            FRAC_PI_4 + atan_unit_f64((r - 1.0) / (r + 1.0))
        } else {
            atan_unit_f64(r)
        }
    };
    let mut angle = if ay <= ax {
        reduce(ay / ax)
    } else {
        FRAC_PI_2 - reduce(ax / ay)
    };
    if x < 0.0 {
        angle = PI - angle;
    }
    if y < 0.0 { -angle } else { angle }
}

fn c_mul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

fn c_div(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let d = b.0 * b.0 + b.1 * b.1;
    if d < 1.0e-30 {
        (1.0, 0.0)
    } else {
        ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d)
    }
}

fn biquad_identity() -> [f64; 5] {
    [1.0, 0.0, 0.0, 0.0, 0.0]
}

fn biquad_first_order_tilt(pivot_hz: f64, tilt_db: f64, fs: f64) -> [f64; 5] {
    if abs_f64(tilt_db) <= ZERO_DB_EPSILON {
        return biquad_identity();
    }
    let a = pow10_f64(tilt_db * 0.025);
    let k = tan_f64(PI * pivot_hz / fs);
    let n = 1.0 / (1.0 + a * k);
    [(a + k) * n, (k - a) * n, 0.0, (a * k - 1.0) * n, 0.0]
}

fn biquad_second_order_tilt(pivot_hz: f64, tilt_db: f64, q: f64, fs: f64) -> [f64; 5] {
    if abs_f64(tilt_db) <= ZERO_DB_EPSILON {
        return biquad_identity();
    }
    let a = pow10_f64(tilt_db * 0.025);
    let k = tan_f64(PI * pivot_hz / fs);
    let k2 = k * k;
    let m = sqrt_f64(a) * k / q;
    let n = 1.0 / (1.0 + m + a * k2);
    [
        (a + m + k2) * n,
        2.0 * (k2 - a) * n,
        (a - m + k2) * n,
        2.0 * (a * k2 - 1.0) * n,
        (1.0 - m + a * k2) * n,
    ]
}

fn biquad_shelf(freq_hz: f64, gain_db: f64, q: f64, fs: f64, high: bool) -> [f64; 5] {
    if abs_f64(gain_db) <= ZERO_DB_EPSILON {
        return biquad_identity();
    }
    let a = pow10_f64(gain_db * 0.025);
    let k = tan_f64(PI * freq_hz / fs);
    let k2 = k * k;
    let m = sqrt_f64(a) * k / q;
    if high {
        let n = 1.0 / (1.0 + m + a * k2);
        let b0 = a * (a + m + k2) * n;
        let b1 = a * 2.0 * (k2 - a) * n;
        let b2 = a * (a - m + k2) * n;
        [b0, b1, b2, 2.0 * (a * k2 - 1.0) * n, (1.0 - m + a * k2) * n]
    } else {
        let n = 1.0 / (a + m + k2);
        let b0 = a * (1.0 + m + a * k2) * n;
        let b1 = a * 2.0 * (a * k2 - 1.0) * n;
        let b2 = a * (1.0 - m + a * k2) * n;
        [b0, b1, b2, 2.0 * (k2 - a) * n, (a - m + k2) * n]
    }
}

fn biquad_first_order_pass(freq_hz: f64, fs: f64, hp: bool) -> [f64; 5] {
    let k = tan_f64(PI * freq_hz / fs);
    let n = 1.0 / (1.0 + k);
    let a1 = (k - 1.0) * n;
    if hp {
        [n, -n, 0.0, a1, 0.0]
    } else {
        [k * n, k * n, 0.0, a1, 0.0]
    }
}

fn biquad_second_order_pass(freq_hz: f64, q: f64, fs: f64, hp: bool) -> [f64; 5] {
    let k = tan_f64(PI * freq_hz / fs);
    let k2 = k * k;
    let iq = 1.0 / q;
    let n = 1.0 / (1.0 + k * iq + k2);
    let (a1, a2) = (2.0 * (k2 - 1.0) * n, (1.0 - k * iq + k2) * n);
    if hp {
        [n, -2.0 * n, n, a1, a2]
    } else {
        [k2 * n, 2.0 * k2 * n, k2 * n, a1, a2]
    }
}

fn biquad_eval_z(c: &[f64; 5], omega: f64) -> (f64, f64) {
    let (s1, c1) = sin_cos_f64(omega);
    let z1 = (c1, -s1);
    let z2 = c_mul(z1, z1);
    let num = (c[0] + c[1] * z1.0 + c[2] * z2.0, c[1] * z1.1 + c[2] * z2.1);
    let den = (1.0 + c[3] * z1.0 + c[4] * z2.0, c[3] * z1.1 + c[4] * z2.1);
    c_div(num, den)
}

fn svf_identity() -> [f64; 5] {
    [0.05, SQRT_2, 1.0, 0.0, 0.0]
}

fn svf_second_order_tilt(pivot_hz: f64, tilt_db: f64, q: f64, fs: f64) -> [f64; 5] {
    if abs_f64(tilt_db) <= ZERO_DB_EPSILON {
        return svf_identity();
    }
    let a = pow10_f64(tilt_db * 0.025);
    let k = 1.0 / q;
    [
        tan_f64(PI * pivot_hz / fs) * sqrt_f64(a),
        k,
        a,
        k * (1.0 - a),
        (1.0 / a) - a,
    ]
}

fn svf_shelf(freq_hz: f64, gain_db: f64, q: f64, fs: f64, high: bool) -> [f64; 5] {
    if abs_f64(gain_db) <= ZERO_DB_EPSILON {
        return svf_identity();
    }
    let a = pow10_f64(gain_db * 0.025);
    let k = 1.0 / q;
    let base_g = tan_f64(PI * freq_hz / fs);
    if high {
        [
            base_g * sqrt_f64(a),
            k,
            a * a,
            k * (1.0 - a) * a,
            1.0 - a * a,
        ]
    } else {
        [base_g / sqrt_f64(a), k, 1.0, k * (a - 1.0), a * a - 1.0]
    }
}

fn svf_second_order_pass(freq_hz: f64, q: f64, fs: f64, highpass: bool) -> [f64; 5] {
    let (g, k) = (tan_f64(PI * freq_hz / fs), 1.0 / q);
    if highpass {
        [g, k, 1.0, -k, -1.0]
    } else {
        [g, k, 0.0, 0.0, 1.0]
    }
}

fn tpt_identity() -> [f64; 3] {
    [0.05, 1.0, 1.0]
}

fn tpt_first_order_tilt(pivot_hz: f64, tilt_db: f64, fs: f64) -> [f64; 3] {
    if abs_f64(tilt_db) <= ZERO_DB_EPSILON {
        return tpt_identity();
    }
    let a = pow10_f64(tilt_db * 0.025);
    [tan_f64(PI * pivot_hz / fs) * a, 1.0 / a, a]
}

fn tpt_first_order_pass(freq_hz: f64, fs: f64, highpass: bool) -> [f64; 3] {
    let g = tan_f64(PI * freq_hz / fs);
    if highpass {
        [g, 0.0, 1.0]
    } else {
        [g, 1.0, 0.0]
    }
}

fn smooth_scalar(current: &mut f64, target: f64, alpha: f64) {
    let diff = target - *current;
    if abs_f64(diff) <= SMOOTH_SNAP_EPSILON || alpha >= 1.0 {
        *current = target;
    } else {
        *current += alpha * diff;
    }
}

#[derive(Debug, Clone, Copy)]
struct SmoothedCoeffs<const N: usize> {
    current: [f64; N],
    target: [f64; N],
}

impl<const N: usize> SmoothedCoeffs<N> {
    fn new(init: [f64; N]) -> Self {
        Self {
            current: init,
            target: init,
        }
    }

    fn snap(&mut self) {
        self.current = self.target;
    }

    fn is_settled(&self) -> bool {
        for i in 0..N {
            if abs_f64(self.current[i] - self.target[i]) > SMOOTH_SNAP_EPSILON {
                return false;
            }
        }
        true
    }

    fn step(&mut self, alpha: f64) {
        for i in 0..N {
            smooth_scalar(&mut self.current[i], self.target[i], alpha);
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadStage {
    coeffs: SmoothedCoeffs<5>,
    z1: f64,
    z2: f64,
}

impl BiquadStage {
    fn identity() -> Self {
        Self {
            coeffs: SmoothedCoeffs::new(biquad_identity()),
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
        self.coeffs.snap();
    }

    fn process(&mut self, x: f64, alpha: f64) -> f64 {
        self.coeffs.step(alpha);
        let c = &self.coeffs.current;
        let y = c[0] * x + self.z1;
        self.z1 = flush_denormal(c[1] * x - c[3] * y + self.z2);
        self.z2 = flush_denormal(c[2] * x - c[4] * y);
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct SvfStage {
    coeffs: SmoothedCoeffs<5>,
    ic1eq: f64,
    ic2eq: f64,
}

impl SvfStage {
    fn identity() -> Self {
        Self {
            coeffs: SmoothedCoeffs::new(svf_identity()),
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
        self.coeffs.snap();
    }

    fn process(&mut self, v0: f64, alpha: f64) -> f64 {
        self.coeffs.step(alpha);
        let c = &self.coeffs.current;
        let g = c[0];
        let a1 = 1.0 / (1.0 + g * (g + c[1]));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = v0 - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = flush_denormal(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_denormal(2.0 * v2 - self.ic2eq);
        c[2] * v0 + c[3] * v1 + c[4] * v2
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleTptStage {
    coeffs: SmoothedCoeffs<3>,
    s: f64,
}

impl OnePoleTptStage {
    fn identity() -> Self {
        Self {
            coeffs: SmoothedCoeffs::new(tpt_identity()),
            s: 0.0,
        }
    }

    fn reset(&mut self) {
        self.s = 0.0;
        self.coeffs.snap();
    }

    fn process(&mut self, x: f64, alpha: f64) -> f64 {
        self.coeffs.step(alpha);
        let c = &self.coeffs.current;
        let v = (x - self.s) * (c[0] / (1.0 + c[0]));
        let y_lp = v + self.s;
        self.s = flush_denormal(y_lp + v);
        c[1] * y_lp + c[2] * (x - y_lp)
    }
}

#[derive(Debug, Clone, Copy)]
struct MonoChannelChain {
    biquads: [BiquadStage; 7],
    tpts: [OnePoleTptStage; 3],
    svfs: [SvfStage; 5],
    trim_current: f64,
    trim_target: f64,
    tilt_order: TiltOrder,
    unity_bypass_target: bool,
}

impl MonoChannelChain {
    fn new(params: &ChannelBandParams, fs: f64) -> Self {
        let mut chain = Self {
            biquads: [BiquadStage::identity(); 7],
            tpts: [OnePoleTptStage::identity(); 3],
            svfs: [SvfStage::identity(); 5],
            trim_current: 1.0,
            trim_target: 1.0,
            tilt_order: params.tilt_order,
            unity_bypass_target: params.is_unity_bypass(),
        };
        chain.update_targets(params, fs);
        chain.snap_smoothing();
        chain
    }

    fn set_protection_stage(&mut self, on: bool, f: f64, fs: f64, hp: bool) {
        let (b1, b2, t, s) = if hp { (0, 1, 0, 0) } else { (5, 6, 2, 4) };
        self.biquads[b1].coeffs.target = if on {
            biquad_first_order_pass(f, fs, hp)
        } else {
            biquad_identity()
        };
        self.biquads[b2].coeffs.target = if on {
            biquad_second_order_pass(f, 1.0, fs, hp)
        } else {
            biquad_identity()
        };
        self.tpts[t].coeffs.target = if on {
            tpt_first_order_pass(f, fs, hp)
        } else {
            tpt_identity()
        };
        self.svfs[s].coeffs.target = if on {
            svf_second_order_pass(f, 1.0, fs, hp)
        } else {
            svf_identity()
        };
    }

    fn update_targets(&mut self, p: &ChannelBandParams, fs: f64) {
        self.tilt_order = p.tilt_order;
        self.unity_bypass_target = p.is_unity_bypass();
        self.trim_target = db_to_linear(p.output_trim_db);
        self.set_protection_stage(p.sub_hp_enabled, p.sub_hp_freq_hz, fs, true);
        self.set_protection_stage(p.ultra_lp_enabled, p.ultra_lp_freq_hz, fs, false);

        match p.tilt_order {
            TiltOrder::FirstOrder => {
                self.biquads[2].coeffs.target = biquad_first_order_tilt(p.pivot_hz, p.tilt_db, fs);
                self.tpts[1].coeffs.target = tpt_first_order_tilt(p.pivot_hz, p.tilt_db, fs);
                self.svfs[1].coeffs.target = svf_identity();
            }
            TiltOrder::SecondOrder => {
                self.biquads[2].coeffs.target =
                    biquad_second_order_tilt(p.pivot_hz, p.tilt_db, p.tilt_q, fs);
                self.tpts[1].coeffs.target = tpt_identity();
                self.svfs[1].coeffs.target =
                    svf_second_order_tilt(p.pivot_hz, p.tilt_db, p.tilt_q, fs);
            }
        }

        self.biquads[3].coeffs.target =
            biquad_shelf(p.bass_freq_hz, p.bass_db, p.baxandall_q, fs, false);
        self.svfs[2].coeffs.target = svf_shelf(p.bass_freq_hz, p.bass_db, p.baxandall_q, fs, false);
        self.biquads[4].coeffs.target =
            biquad_shelf(p.treble_freq_hz, p.treble_db, p.baxandall_q, fs, true);
        self.svfs[3].coeffs.target =
            svf_shelf(p.treble_freq_hz, p.treble_db, p.baxandall_q, fs, true);
    }

    fn snap_smoothing(&mut self) {
        self.biquads.iter_mut().for_each(|b| b.coeffs.snap());
        self.tpts.iter_mut().for_each(|t| t.coeffs.snap());
        self.svfs.iter_mut().for_each(|s| s.coeffs.snap());
        self.trim_current = self.trim_target;
    }

    fn reset(&mut self) {
        self.biquads.iter_mut().for_each(BiquadStage::reset);
        self.tpts.iter_mut().for_each(OnePoleTptStage::reset);
        self.svfs.iter_mut().for_each(SvfStage::reset);
        self.trim_current = self.trim_target;
    }

    fn is_settled_unity(&self, topology: FilterTopology) -> bool {
        if !self.unity_bypass_target
            || abs_f64(self.trim_current - self.trim_target) > SMOOTH_SNAP_EPSILON
        {
            return false;
        }
        match topology {
            FilterTopology::Tdf2 => self.biquads.iter().all(|b| b.coeffs.is_settled()),
            FilterTopology::Svf => {
                self.tpts.iter().all(|t| t.coeffs.is_settled())
                    && self.svfs.iter().all(|s| s.coeffs.is_settled())
            }
        }
    }

    fn process_sample(&mut self, input: f64, topology: FilterTopology, alpha: f64) -> f64 {
        smooth_scalar(&mut self.trim_current, self.trim_target, alpha);
        if self.is_settled_unity(topology) {
            return input;
        }
        let filtered = match topology {
            FilterTopology::Tdf2 => {
                let mut x = input;
                for b in &mut self.biquads {
                    x = b.process(x, alpha);
                }
                x
            }
            FilterTopology::Svf => {
                let mut x = self.tpts[0].process(input, alpha);
                x = self.svfs[0].process(x, alpha);
                x = match self.tilt_order {
                    TiltOrder::FirstOrder => self.tpts[1].process(x, alpha),
                    TiltOrder::SecondOrder => self.svfs[1].process(x, alpha),
                };
                x = self.svfs[2].process(x, alpha);
                x = self.svfs[3].process(x, alpha);
                x = self.tpts[2].process(x, alpha);
                self.svfs[4].process(x, alpha)
            }
        };
        filtered * self.trim_current
    }

    fn evaluate_target_response(&self, freq_hz: f64, fs: f64) -> FrequencyPointResponse {
        let omega = TAU * freq_hz / fs;
        let mut total = (1.0, 0.0);
        for b in &self.biquads {
            total = c_mul(total, biquad_eval_z(&b.coeffs.target, omega));
        }
        total = (total.0 * self.trim_target, total.1 * self.trim_target);
        let mag = sqrt_f64(total.0 * total.0 + total.1 * total.1);
        FrequencyPointResponse {
            freq_hz,
            magnitude_linear: mag,
            magnitude_db: linear_to_db(mag),
            phase_rad: atan2_f64(total.1, total.0),
        }
    }
}

fn compute_smoothing_alpha(smoothing_ms: f64, fs: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let tau = (smoothing_ms * 0.001) * fs;
    if tau <= 1.0e-6 {
        1.0
    } else {
        1.0 - exp_f64(-1.0 / tau)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TiltBaxandallProcessor {
    config: TiltBaxandallConfig,
    primary_chain: MonoChannelChain,
    secondary_chain: MonoChannelChain,
    smoothing_alpha: f64,
    input_peak_l: f32,
    input_peak_r: f32,
    output_peak_l: f32,
    output_peak_r: f32,
    processed_frames: u64,
}

impl TiltBaxandallProcessor {
    pub fn new(config: TiltBaxandallConfig) -> Result<Self, TiltBaxandallError> {
        config.validate()?;
        let sec = config.effective_secondary();
        Ok(Self {
            primary_chain: MonoChannelChain::new(&config.primary, config.sample_rate_hz),
            secondary_chain: MonoChannelChain::new(&sec, config.sample_rate_hz),
            smoothing_alpha: compute_smoothing_alpha(config.smoothing_ms, config.sample_rate_hz),
            config,
            input_peak_l: 0.0,
            input_peak_r: 0.0,
            output_peak_l: 0.0,
            output_peak_r: 0.0,
            processed_frames: 0,
        })
    }

    pub fn from_preset(fs: f64, preset: BalancePreset) -> Result<Self, TiltBaxandallError> {
        Self::new(TiltBaxandallConfig::from_preset(fs, preset))
    }

    pub fn config(&self) -> &TiltBaxandallConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: TiltBaxandallConfig) -> Result<(), TiltBaxandallError> {
        config.validate()?;
        let need_reset = abs_f64(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-9
            || config.topology != self.config.topology;
        self.config = config;
        self.smoothing_alpha =
            compute_smoothing_alpha(self.config.smoothing_ms, self.config.sample_rate_hz);
        let sec = self.config.effective_secondary();
        self.primary_chain
            .update_targets(&self.config.primary, self.config.sample_rate_hz);
        self.secondary_chain
            .update_targets(&sec, self.config.sample_rate_hz);
        if need_reset {
            self.primary_chain.reset();
            self.secondary_chain.reset();
        }
        Ok(())
    }

    fn update_linked_params<F: Fn(&mut ChannelBandParams)>(
        &mut self,
        f: F,
    ) -> Result<(), TiltBaxandallError> {
        let mut next = self.config;
        f(&mut next.primary);
        if next.link_channels {
            f(&mut next.secondary);
        }
        self.set_config(next)
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn set_channel_mode(&mut self, mode: ChannelMode) {
        if self.config.channel_mode != mode {
            self.config.channel_mode = mode;
            self.primary_chain.reset();
            self.secondary_chain.reset();
        }
    }

    pub fn set_topology(&mut self, topology: FilterTopology) {
        if self.config.topology != topology {
            self.config.topology = topology;
            self.primary_chain.reset();
            self.secondary_chain.reset();
        }
    }

    pub fn set_tilt(&mut self, tilt_db: f64, pivot_hz: f64) -> Result<(), TiltBaxandallError> {
        self.update_linked_params(|p| {
            p.tilt_db = tilt_db;
            p.pivot_hz = pivot_hz;
        })
    }

    pub fn set_baxandall(
        &mut self,
        bass_db: f64,
        treble_db: f64,
    ) -> Result<(), TiltBaxandallError> {
        self.update_linked_params(|p| {
            p.bass_db = bass_db;
            p.treble_db = treble_db;
        })
    }

    pub fn set_protection_filters(
        &mut self,
        sub_hp_enabled: bool,
        sub_hp_freq_hz: f64,
        ultra_lp_enabled: bool,
        ultra_lp_freq_hz: f64,
    ) -> Result<(), TiltBaxandallError> {
        self.update_linked_params(|p| {
            p.sub_hp_enabled = sub_hp_enabled;
            p.sub_hp_freq_hz = sub_hp_freq_hz;
            p.ultra_lp_enabled = ultra_lp_enabled;
            p.ultra_lp_freq_hz = ultra_lp_freq_hz;
        })
    }

    pub fn snap_smoothing(&mut self) {
        self.primary_chain.snap_smoothing();
        self.secondary_chain.snap_smoothing();
    }

    pub fn reset(&mut self) {
        self.primary_chain.reset();
        self.secondary_chain.reset();
        self.reset_meters();
    }

    pub fn reset_meters(&mut self) {
        self.input_peak_l = 0.0;
        self.input_peak_r = 0.0;
        self.output_peak_l = 0.0;
        self.output_peak_r = 0.0;
        self.processed_frames = 0;
    }

    pub fn is_effective_bypass(&self) -> bool {
        self.config.bypass
            || (self.primary_chain.is_settled_unity(self.config.topology)
                && self.secondary_chain.is_settled_unity(self.config.topology))
    }

    pub fn meter_snapshot(&self) -> ChannelMeterSnapshot {
        ChannelMeterSnapshot {
            input_peak_l: self.input_peak_l,
            input_peak_r: self.input_peak_r,
            output_peak_l: self.output_peak_l,
            output_peak_r: self.output_peak_r,
            processed_frames: self.processed_frames,
            is_effective_bypass: self.is_effective_bypass(),
        }
    }

    pub fn evaluate_channel_response(
        &self,
        secondary: bool,
        freq_hz: f64,
    ) -> Result<FrequencyPointResponse, TiltBaxandallError> {
        if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= self.config.sample_rate_hz * 0.5 {
            return Err(TiltBaxandallError::InvalidEvaluationFrequency);
        }
        if self.config.bypass {
            return Ok(FrequencyPointResponse {
                freq_hz,
                magnitude_linear: 1.0,
                magnitude_db: 0.0,
                phase_rad: 0.0,
            });
        }
        let chain = if secondary {
            &self.secondary_chain
        } else {
            &self.primary_chain
        };
        Ok(chain.evaluate_target_response(freq_hz, self.config.sample_rate_hz))
    }

    pub fn process_frame_f64(&mut self, left: f64, right: f64) -> (f64, f64) {
        let in_l = if left.is_finite() { left } else { 0.0 };
        let in_r = if right.is_finite() { right } else { 0.0 };
        self.input_peak_l = self.input_peak_l.max(abs_f32(in_l as f32));
        self.input_peak_r = self.input_peak_r.max(abs_f32(in_r as f32));
        self.processed_frames = self.processed_frames.saturating_add(1);

        if self.is_effective_bypass() {
            self.output_peak_l = self.output_peak_l.max(abs_f32(in_l as f32));
            self.output_peak_r = self.output_peak_r.max(abs_f32(in_r as f32));
            return (in_l, in_r);
        }

        let (topology, alpha) = (self.config.topology, self.smoothing_alpha);
        let (out_l, out_r) = match self.config.channel_mode {
            ChannelMode::Stereo => (
                self.primary_chain.process_sample(in_l, topology, alpha),
                self.secondary_chain.process_sample(in_r, topology, alpha),
            ),
            ChannelMode::MidSide => {
                let mid = 0.5 * (in_l + in_r);
                let side = 0.5 * (in_l - in_r);
                let pm = self.primary_chain.process_sample(mid, topology, alpha);
                let ps = self.secondary_chain.process_sample(side, topology, alpha);
                (pm + ps, pm - ps)
            }
        };

        self.output_peak_l = self.output_peak_l.max(abs_f32(out_l as f32));
        self.output_peak_r = self.output_peak_r.max(abs_f32(out_r as f32));
        (out_l, out_r)
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (out_l, out_r) = self.process_frame_f64(left as f64, right as f64);
        (out_l as f32, out_r as f32)
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TiltBaxandallError> {
        if left.len() != right.len() {
            return Err(TiltBaxandallError::InvalidBufferLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            (*l, *r) = self.process_frame(*l, *r);
        }
        Ok(())
    }

    pub fn process_interleaved_in_place(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<(), TiltBaxandallError> {
        if !interleaved.len().is_multiple_of(2) {
            return Err(TiltBaxandallError::InvalidBufferLength);
        }
        for pair in interleaved.chunks_exact_mut(2) {
            (pair[0], pair[1]) = self.process_frame(pair[0], pair[1]);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
