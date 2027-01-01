#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const LN_10_F64: f64 = core::f64::consts::LN_10;
const SQRT_HALF_F64: f64 = core::f64::consts::FRAC_1_SQRT_2;
const DENORMAL_FLOOR_F64: f64 = 1.0e-24;
const DENORMAL_FLOOR_F32: f32 = 1.0e-20;
const EPS_F64: f64 = 1.0e-18;
const MIN_SAMPLE_RATE: f32 = 8_000.0;
const MAX_SAMPLE_RATE: f32 = 384_000.0;
const MIN_CUTOFF_HZ: f32 = 20.0;
const MAX_CUTOFF_HZ: f32 = 300.0;
const MIN_WIDTH_PERCENT: f32 = 0.0;
const MAX_WIDTH_PERCENT: f32 = 200.0;
const MIN_DYN_TARGET_HZ: f32 = 40.0;
const MAX_DYN_TARGET_HZ: f32 = 18_000.0;
const MIN_DYN_Q: f32 = 0.35;
const MAX_DYN_Q: f32 = 6.0;
const MAX_TRIM_DB: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatrixMode {
    PowerConserving,
    AmplitudeConserving,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossoverTopology {
    Butterworth,
    LinkwitzRiley,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlopeOrder {
    Slope6Db,
    Slope12Db,
    Slope24Db,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DynamicFilterShape {
    HighShelf,
    Peak,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonoMakerError {
    InvalidSampleRate,
    InvalidCutoffHz,
    CutoffAboveNyquist,
    InvalidMonoBlend,
    InvalidWidthPercent,
    InvalidCorrelationWindowMs,
    InvalidDynamicThresholdDb,
    InvalidDynamicRatio,
    InvalidDynamicMaxTrimDb,
    InvalidDynamicTargetHz,
    InvalidDynamicQ,
    InvalidAttackReleaseMs,
    InvalidLimiterCeilingDb,
    InvalidLimiterDriveDb,
    BufferLengthMismatch,
    EmptyBuffer,
}

impl MonoMakerError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 到 384000 Hz 之间且为有限值。",
            Self::InvalidCutoffHz => "椭圆低频交叉截止频率无效，必须在 20 Hz 到 300 Hz 之间。",
            Self::CutoffAboveNyquist => {
                "截止频率或动态目标频率必须严格低于奈奎斯特频率的 0.45 倍。"
            }
            Self::InvalidMonoBlend => "低频单声道化混合比例无效，必须在 0.0 到 1.0 之间。",
            Self::InvalidWidthPercent => "立体声宽度参数无效，必须在 0% 到 200% 之间。",
            Self::InvalidCorrelationWindowMs => {
                "相关性估计时间窗无效，必须在 5 ms 到 2000 ms 之间。"
            }
            Self::InvalidDynamicThresholdDb => "动态 M/S 阈值无效，必须在 -60 dB 到 0 dB 之间。",
            Self::InvalidDynamicRatio => "动态 M/S 比率无效，必须在 1.0 到 12.0 之间。",
            Self::InvalidDynamicMaxTrimDb => "动态 M/S 最大微调量无效，必须在 0 dB 到 12 dB 之间。",
            Self::InvalidDynamicTargetHz => {
                "动态 M/S 目标频率无效，必须在 40 Hz 到 18000 Hz 之间。"
            }
            Self::InvalidDynamicQ => "动态 M/S 品质因数无效，必须在 0.35 到 6.0 之间。",
            Self::InvalidAttackReleaseMs => {
                "动态包络起音或释放时间无效，必须在 0.5 ms 到 1000 ms 之间。"
            }
            Self::InvalidLimiterCeilingDb => "过载软限幅天花板无效，必须在 -24 dB 到 0 dB 之间。",
            Self::InvalidLimiterDriveDb => "过载软限幅驱动增益无效，必须在 0 dB 到 18 dB 之间。",
            Self::BufferLengthMismatch => "左右声道输入缓冲区长度不一致，无法执行立体声处理。",
            Self::EmptyBuffer => "输入音频缓冲区为空，无法执行批处理。",
        }
    }
}

impl fmt::Display for MonoMakerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl core::error::Error for MonoMakerError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MidSideFrame {
    pub mid: f32,
    pub side: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StereoFrame {
    pub left: f32,
    pub right: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MatrixConservationReport {
    pub input_energy: f64,
    pub ms_energy: f64,
    pub reconstructed_energy: f64,
    pub max_energy_error: f64,
    pub max_roundtrip_error: f64,
    pub mono_fold_side_peak: f64,
    pub energy_conserved: bool,
    pub mono_fold_compatible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockReport {
    pub frames_processed: usize,
    pub correlation: f32,
    pub mid_envelope_db: f32,
    pub side_envelope_db: f32,
    pub dynamic_side_trim_db: f32,
    pub dynamic_mid_trim_db: f32,
    pub peak_output_linear: f32,
    pub sanitized_samples: u64,
    pub limiter_engaged: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MidSideMonoMakerConfig {
    pub sample_rate: f32,
    pub matrix_mode: MatrixMode,
    pub topology: CrossoverTopology,
    pub slope: SlopeOrder,
    pub cutoff_hz: f32,
    pub phase_compensation: bool,
    pub mono_blend: f32,
    pub width_percent: f32,
    pub correlation_window_ms: f32,
    pub dynamic_enabled: bool,
    pub dynamic_shape: DynamicFilterShape,
    pub dynamic_target_hz: f32,
    pub dynamic_q: f32,
    pub dynamic_threshold_db: f32,
    pub dynamic_ratio: f32,
    pub dynamic_max_trim_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub limiter_enabled: bool,
    pub limiter_ceiling_db: f32,
    pub limiter_drive_db: f32,
}

impl Default for MidSideMonoMakerConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            matrix_mode: MatrixMode::PowerConserving,
            topology: CrossoverTopology::LinkwitzRiley,
            slope: SlopeOrder::Slope24Db,
            cutoff_hz: 110.0,
            phase_compensation: true,
            mono_blend: 1.0,
            width_percent: 100.0,
            correlation_window_ms: 80.0,
            dynamic_enabled: true,
            dynamic_shape: DynamicFilterShape::HighShelf,
            dynamic_target_hz: 2_500.0,
            dynamic_q: 0.70710677,
            dynamic_threshold_db: -18.0,
            dynamic_ratio: 2.5,
            dynamic_max_trim_db: 3.5,
            attack_ms: 12.0,
            release_ms: 120.0,
            limiter_enabled: true,
            limiter_ceiling_db: -0.3,
            limiter_drive_db: 0.0,
        }
    }
}

impl MidSideMonoMakerConfig {
    pub fn validate(&self) -> Result<(), MonoMakerError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(MonoMakerError::InvalidSampleRate);
        }
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz > MAX_CUTOFF_HZ
        {
            return Err(MonoMakerError::InvalidCutoffHz);
        }
        let max_safe_hz = self.sample_rate * 0.45;
        if self.cutoff_hz >= max_safe_hz {
            return Err(MonoMakerError::CutoffAboveNyquist);
        }
        if !self.mono_blend.is_finite() || self.mono_blend < 0.0 || self.mono_blend > 1.0 {
            return Err(MonoMakerError::InvalidMonoBlend);
        }
        if !self.width_percent.is_finite()
            || self.width_percent < MIN_WIDTH_PERCENT
            || self.width_percent > MAX_WIDTH_PERCENT
        {
            return Err(MonoMakerError::InvalidWidthPercent);
        }
        if !self.correlation_window_ms.is_finite()
            || self.correlation_window_ms < 5.0
            || self.correlation_window_ms > 2_000.0
        {
            return Err(MonoMakerError::InvalidCorrelationWindowMs);
        }
        if !self.dynamic_target_hz.is_finite()
            || self.dynamic_target_hz < MIN_DYN_TARGET_HZ
            || self.dynamic_target_hz > MAX_DYN_TARGET_HZ
        {
            return Err(MonoMakerError::InvalidDynamicTargetHz);
        }
        if self.dynamic_target_hz >= max_safe_hz {
            return Err(MonoMakerError::CutoffAboveNyquist);
        }
        if !self.dynamic_q.is_finite() || self.dynamic_q < MIN_DYN_Q || self.dynamic_q > MAX_DYN_Q {
            return Err(MonoMakerError::InvalidDynamicQ);
        }
        if !self.dynamic_threshold_db.is_finite()
            || self.dynamic_threshold_db < -60.0
            || self.dynamic_threshold_db > 0.0
        {
            return Err(MonoMakerError::InvalidDynamicThresholdDb);
        }
        if !self.dynamic_ratio.is_finite() || self.dynamic_ratio < 1.0 || self.dynamic_ratio > 12.0
        {
            return Err(MonoMakerError::InvalidDynamicRatio);
        }
        if !self.dynamic_max_trim_db.is_finite()
            || self.dynamic_max_trim_db < 0.0
            || self.dynamic_max_trim_db > MAX_TRIM_DB
        {
            return Err(MonoMakerError::InvalidDynamicMaxTrimDb);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < 0.5
            || self.attack_ms > 1_000.0
            || !self.release_ms.is_finite()
            || self.release_ms < 0.5
            || self.release_ms > 1_000.0
        {
            return Err(MonoMakerError::InvalidAttackReleaseMs);
        }
        if !self.limiter_ceiling_db.is_finite()
            || self.limiter_ceiling_db < -24.0
            || self.limiter_ceiling_db > 0.0
        {
            return Err(MonoMakerError::InvalidLimiterCeilingDb);
        }
        if !self.limiter_drive_db.is_finite()
            || self.limiter_drive_db < 0.0
            || self.limiter_drive_db > 18.0
        {
            return Err(MonoMakerError::InvalidLimiterDriveDb);
        }
        Ok(())
    }
}

pub fn sanitize_f32(x: f32) -> (f32, bool) {
    if !x.is_finite() {
        return (0.0, true);
    }
    if x.abs() < DENORMAL_FLOOR_F32 {
        return (0.0, x != 0.0);
    }
    (x, false)
}

fn sanitize_f64(x: f64) -> f64 {
    if !x.is_finite() || x.abs() < DENORMAL_FLOOR_F64 {
        0.0
    } else {
        x
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut g = x;
    if g > 1.0 {
        let mut s = g;
        let mut scale = 1.0;
        while s > 4.0 {
            s *= 0.25;
            scale *= 2.0;
        }
        g = (0.5 + 0.5 * s) * scale;
    } else if g < 0.25 {
        let mut s = g;
        let mut scale = 1.0;
        while s < 0.25 {
            s *= 4.0;
            scale *= 0.5;
        }
        g = (0.5 + 0.5 * s) * scale;
    }
    let mut i = 0;
    while i < 10 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

fn wrap_pi(mut x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > PI_F64 || x < -PI_F64 {
        let k = (x / TAU_F64) as i64;
        x -= (k as f64) * TAU_F64;
    }
    while x > PI_F64 {
        x -= TAU_F64;
    }
    while x < -PI_F64 {
        x += TAU_F64;
    }
    x
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let mut x = wrap_pi(angle);
    let mut sign_cos = 1.0;
    if x > PI_F64 * 0.5 {
        x = PI_F64 - x;
        sign_cos = -1.0;
    } else if x < -PI_F64 * 0.5 {
        x = -PI_F64 - x;
        sign_cos = -1.0;
    }
    let x2 = x * x;
    let sin_x = x
        * (1.0
            - x2 * (1.0 / 6.0
                - x2 * (1.0 / 120.0
                    - x2 * (1.0 / 5_040.0 - x2 * (1.0 / 362_880.0 - x2 * (1.0 / 39_916_800.0))))));
    let cos_x = sign_cos
        * (1.0
            - x2 * (0.5
                - x2 * (1.0 / 24.0
                    - x2 * (1.0 / 720.0 - x2 * (1.0 / 40_320.0 - x2 * (1.0 / 3_628_800.0))))));
    (sin_x, cos_x)
}

fn tan_f64(angle: f64) -> f64 {
    let (s, c) = sin_cos_f64(angle);
    if c.abs() < 1.0e-12 {
        if s >= 0.0 { 1.0e12 } else { -1.0e12 }
    } else {
        s / c
    }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return 1.0e304;
    }
    let abs_x = x.abs();
    let mut n = 0usize;
    let mut scaled = abs_x;
    while scaled > 0.5 {
        scaled *= 0.5;
        n += 1;
    }
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut k = 1usize;
    while k <= 18 {
        term *= scaled / (k as f64);
        sum += term;
        k += 1;
    }
    let mut i = 0usize;
    while i < n {
        sum *= sum;
        i += 1;
    }
    if x < 0.0 { 1.0 / sum } else { sum }
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -138.155_105_579_642_74;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i64;
    let frac = bits & 0x000f_ffff_ffff_ffff;
    let (m, e2) = if raw_exp == 0 {
        let scaled = x * (1u64 << 52) as f64;
        let sb = scaled.to_bits();
        let se = ((sb >> 52) & 0x7ff) as i64 - 1023 - 52;
        let sf = (sb & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
        (f64::from_bits(sf), se)
    } else {
        let mf = frac | 0x3ff0_0000_0000_0000;
        (f64::from_bits(mf), raw_exp - 1023)
    };
    let mut m_norm = m;
    let mut e_adj = e2;
    if m_norm > 1.414_213_562_373_095_1 {
        m_norm *= 0.5;
        e_adj += 1;
    }
    let y = (m_norm - 1.0) / (m_norm + 1.0);
    let y2 = y * y;
    let mut p = y;
    let mut sum = y;
    let mut k = 1usize;
    while k <= 12 {
        p *= y2;
        sum += p / ((2 * k + 1) as f64);
        k += 1;
    }
    2.0 * sum + (e_adj as f64) * core::f64::consts::LN_2
}

fn db_to_linear_f64(db: f64) -> f64 {
    exp_f64(db * (LN_10_F64 * 0.05))
}

fn linear_to_db_f64(lin: f64) -> f64 {
    if lin <= 1.0e-12 {
        -240.0
    } else {
        (20.0 / LN_10_F64) * ln_f64(lin)
    }
}

fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let e = exp_f64(-2.0 * x.abs());
    let val = (1.0 - e) / (1.0 + e);
    if x < 0.0 { -val } else { val }
}

pub fn encode_mid_side(left: f32, right: f32, mode: MatrixMode) -> MidSideFrame {
    let (l, _) = sanitize_f32(left);
    let (r, _) = sanitize_f32(right);
    let scale = match mode {
        MatrixMode::PowerConserving => SQRT_HALF_F64,
        MatrixMode::AmplitudeConserving => 0.5,
    };
    let mid = ((l as f64) + (r as f64)) * scale;
    let side = ((l as f64) - (r as f64)) * scale;
    MidSideFrame {
        mid: sanitize_f64(mid) as f32,
        side: sanitize_f64(side) as f32,
    }
}

pub fn decode_mid_side(mid: f32, side: f32, mode: MatrixMode) -> StereoFrame {
    let (m, _) = sanitize_f32(mid);
    let (s, _) = sanitize_f32(side);
    let scale = match mode {
        MatrixMode::PowerConserving => SQRT_HALF_F64,
        MatrixMode::AmplitudeConserving => 1.0,
    };
    let left = ((m as f64) + (s as f64)) * scale;
    let right = ((m as f64) - (s as f64)) * scale;
    StereoFrame {
        left: sanitize_f64(left) as f32,
        right: sanitize_f64(right) as f32,
    }
}

pub fn verify_matrix_conservation(
    left: &[f32],
    right: &[f32],
    mode: MatrixMode,
) -> Result<MatrixConservationReport, MonoMakerError> {
    if left.len() != right.len() {
        return Err(MonoMakerError::BufferLengthMismatch);
    }
    if left.is_empty() {
        return Err(MonoMakerError::EmptyBuffer);
    }
    let mut input_energy = 0.0;
    let mut ms_energy = 0.0;
    let mut reconstructed_energy = 0.0;
    let mut max_energy_error = 0.0;
    let mut max_roundtrip_error = 0.0;
    let mut mono_fold_side_peak = 0.0;

    let mut i = 0usize;
    while i < left.len() {
        let (l, _) = sanitize_f32(left[i]);
        let (r, _) = sanitize_f32(right[i]);
        let ld = l as f64;
        let rd = r as f64;
        let e_in = ld * ld + rd * rd;

        let ms = encode_mid_side(l, r, mode);
        let md = ms.mid as f64;
        let sd = ms.side as f64;
        let e_ms = md * md + sd * sd;

        let st = decode_mid_side(ms.mid, ms.side, mode);
        let out_l = st.left as f64;
        let out_r = st.right as f64;
        let e_out = out_l * out_l + out_r * out_r;

        input_energy += e_in;
        ms_energy += e_ms;
        reconstructed_energy += e_out;

        let e_err = match mode {
            MatrixMode::PowerConserving => (e_in - e_ms).abs(),
            MatrixMode::AmplitudeConserving => (e_in - 2.0 * e_ms).abs(),
        };
        if e_err > max_energy_error {
            max_energy_error = e_err;
        }
        let rt_l = (ld - out_l).abs();
        let rt_r = (rd - out_r).abs();
        let rt = if rt_l > rt_r { rt_l } else { rt_r };
        if rt > max_roundtrip_error {
            max_roundtrip_error = rt;
        }

        let mono_avg = 0.5 * (l + r);
        let fold_ms = encode_mid_side(mono_avg, mono_avg, mode);
        let fold_side = (fold_ms.side as f64).abs();
        if fold_side > mono_fold_side_peak {
            mono_fold_side_peak = fold_side;
        }
        i += 1;
    }

    let tol = 1.0e-5 * (1.0 + input_energy / (left.len() as f64));
    let energy_conserved = match mode {
        MatrixMode::PowerConserving => {
            max_energy_error <= tol && (input_energy - ms_energy).abs() <= tol * (left.len() as f64)
        }
        MatrixMode::AmplitudeConserving => {
            max_energy_error <= tol
                && (input_energy - 2.0 * ms_energy).abs() <= tol * (left.len() as f64)
        }
    };
    let mono_fold_compatible = mono_fold_side_peak <= 1.0e-6;

    Ok(MatrixConservationReport {
        input_energy,
        ms_energy,
        reconstructed_energy,
        max_energy_error,
        max_roundtrip_error,
        mono_fold_side_peak,
        energy_conserved,
        mono_fold_compatible,
    })
}

#[derive(Clone, Copy, Debug, Default)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_identity(&mut self) {
        self.b0 = 1.0;
        self.b1 = 0.0;
        self.b2 = 0.0;
        self.a1 = 0.0;
        self.a2 = 0.0;
    }

    fn set_first_order_hp(&mut self, cutoff_hz: f64, sample_rate: f64) {
        let k = tan_f64(PI_F64 * cutoff_hz / sample_rate);
        let norm = 1.0 / (1.0 + k);
        self.b0 = norm;
        self.b1 = -norm;
        self.b2 = 0.0;
        self.a1 = (k - 1.0) * norm;
        self.a2 = 0.0;
    }

    fn set_first_order_ap(&mut self, cutoff_hz: f64, sample_rate: f64) {
        let k = tan_f64(PI_F64 * cutoff_hz / sample_rate);
        let a = (k - 1.0) / (k + 1.0);
        self.b0 = a;
        self.b1 = 1.0;
        self.b2 = 0.0;
        self.a1 = a;
        self.a2 = 0.0;
    }

    fn set_high_pass(&mut self, cutoff_hz: f64, sample_rate: f64, q: f64) {
        let omega = TAU_F64 * cutoff_hz / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = 0.5 * (1.0 + cos_w) * inv_a0;
        self.b1 = -(1.0 + cos_w) * inv_a0;
        self.b2 = self.b0;
        self.a1 = -2.0 * cos_w * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_all_pass(&mut self, cutoff_hz: f64, sample_rate: f64, q: f64) {
        let omega = TAU_F64 * cutoff_hz / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = (1.0 - alpha) * inv_a0;
        self.b1 = -2.0 * cos_w * inv_a0;
        self.b2 = 1.0;
        self.a1 = -2.0 * cos_w * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_high_shelf(&mut self, freq_hz: f64, sample_rate: f64, q: f64, gain_db: f64) {
        if gain_db.abs() < 1.0e-4 {
            self.set_identity();
            return;
        }
        let a = exp_f64(gain_db * (LN_10_F64 * 0.025));
        let omega = TAU_F64 * freq_hz / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
        let a0 = (a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        self.b0 = a * ((a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha) * inv_a0;
        self.b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w) * inv_a0;
        self.b2 = a * ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha) * inv_a0;
        self.a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w) * inv_a0;
        self.a2 = ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha) * inv_a0;
    }

    fn set_peaking(&mut self, freq_hz: f64, sample_rate: f64, q: f64, gain_db: f64) {
        if gain_db.abs() < 1.0e-4 {
            self.set_identity();
            return;
        }
        let a = exp_f64(gain_db * (LN_10_F64 * 0.025));
        let omega = TAU_F64 * freq_hz / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha / a);
        self.b0 = (1.0 + alpha * a) * inv_a0;
        self.b1 = -2.0 * cos_w * inv_a0;
        self.b2 = (1.0 - alpha * a) * inv_a0;
        self.a1 = -2.0 * cos_w * inv_a0;
        self.a2 = (1.0 - alpha / a) * inv_a0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        self.z1 = sanitize_f64(self.b1 * input - self.a1 * out + self.z2);
        self.z2 = sanitize_f64(self.b2 * input - self.a2 * out);
        sanitize_f64(out)
    }
}

#[derive(Clone, Copy, Debug)]
struct EnvelopeFollower {
    attack_coeff: f64,
    release_coeff: f64,
    state_sq: f64,
}

impl EnvelopeFollower {
    fn new(sample_rate: f64, attack_ms: f64, release_ms: f64) -> Self {
        let mut follower = Self {
            attack_coeff: 0.0,
            release_coeff: 0.0,
            state_sq: 0.0,
        };
        follower.update(sample_rate, attack_ms, release_ms);
        follower
    }

    fn update(&mut self, sample_rate: f64, attack_ms: f64, release_ms: f64) {
        let atk_s = attack_ms * 0.001;
        let rel_s = release_ms * 0.001;
        self.attack_coeff = exp_f64(-1.0 / (sample_rate * atk_s));
        self.release_coeff = exp_f64(-1.0 / (sample_rate * rel_s));
    }

    fn reset(&mut self) {
        self.state_sq = 0.0;
    }

    fn process(&mut self, sample: f64) -> f64 {
        let sq = sample * sample;
        let c = if sq > self.state_sq {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.state_sq = sanitize_f64(c * self.state_sq + (1.0 - c) * sq);
        sqrt_f64(self.state_sq)
    }

    fn current_db(&self) -> f64 {
        linear_to_db_f64(sqrt_f64(self.state_sq))
    }
}

#[derive(Clone, Copy, Debug)]
struct CorrelationEstimator {
    alpha: f64,
    cov_lr: f64,
    var_l: f64,
    var_r: f64,
    last_corr: f64,
}

impl CorrelationEstimator {
    fn new(sample_rate: f64, window_ms: f64) -> Self {
        let mut est = Self {
            alpha: 0.0,
            cov_lr: 0.0,
            var_l: 0.0,
            var_r: 0.0,
            last_corr: 0.0,
        };
        est.update(sample_rate, window_ms);
        est
    }

    fn update(&mut self, sample_rate: f64, window_ms: f64) {
        let tau = window_ms * 0.001;
        self.alpha = exp_f64(-1.0 / (sample_rate * tau));
    }

    fn reset(&mut self) {
        self.cov_lr = 0.0;
        self.var_l = 0.0;
        self.var_r = 0.0;
        self.last_corr = 0.0;
    }

    fn process(&mut self, left: f64, right: f64) -> f64 {
        let a = self.alpha;
        let b = 1.0 - a;
        self.cov_lr = sanitize_f64(a * self.cov_lr + b * left * right);
        self.var_l = sanitize_f64(a * self.var_l + b * left * left);
        self.var_r = sanitize_f64(a * self.var_r + b * right * right);
        let denom = sqrt_f64(self.var_l * self.var_r);
        if denom <= EPS_F64 {
            self.last_corr = 0.0;
        } else {
            let mut corr = self.cov_lr / denom;
            if corr > 1.0 {
                corr = 1.0;
            } else if corr < -1.0 {
                corr = -1.0;
            }
            self.last_corr = corr;
        }
        self.last_corr
    }
}

#[derive(Clone, Debug)]
pub struct MidSideEllipticMonoMaker {
    config: MidSideMonoMakerConfig,
    side_hp_1: Biquad,
    side_hp_2: Biquad,
    mid_ap_1: Biquad,
    mid_ap_2: Biquad,
    dyn_side_eq: Biquad,
    dyn_mid_eq: Biquad,
    mid_env: EnvelopeFollower,
    side_env: EnvelopeFollower,
    correlation: CorrelationEstimator,
    last_side_trim_db: f64,
    last_mid_trim_db: f64,
    limiter_ceiling_lin: f64,
    limiter_drive_lin: f64,
    sanitized_samples: u64,
    sample_counter: u32,
}

impl MidSideEllipticMonoMaker {
    pub fn new(config: MidSideMonoMakerConfig) -> Result<Self, MonoMakerError> {
        config.validate()?;
        let sr = config.sample_rate as f64;
        let mut dsp = Self {
            config,
            side_hp_1: Biquad::default(),
            side_hp_2: Biquad::default(),
            mid_ap_1: Biquad::default(),
            mid_ap_2: Biquad::default(),
            dyn_side_eq: Biquad::default(),
            dyn_mid_eq: Biquad::default(),
            mid_env: EnvelopeFollower::new(sr, config.attack_ms as f64, config.release_ms as f64),
            side_env: EnvelopeFollower::new(sr, config.attack_ms as f64, config.release_ms as f64),
            correlation: CorrelationEstimator::new(sr, config.correlation_window_ms as f64),
            last_side_trim_db: 0.0,
            last_mid_trim_db: 0.0,
            limiter_ceiling_lin: db_to_linear_f64(config.limiter_ceiling_db as f64),
            limiter_drive_lin: db_to_linear_f64(config.limiter_drive_db as f64),
            sanitized_samples: 0,
            sample_counter: 0,
        };
        dsp.reconfigure_filters();
        Ok(dsp)
    }

    pub fn config(&self) -> &MidSideMonoMakerConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: MidSideMonoMakerConfig) -> Result<(), MonoMakerError> {
        config.validate()?;
        self.config = config;
        self.reconfigure_filters();
        Ok(())
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f32) -> Result<(), MonoMakerError> {
        let mut next = self.config;
        next.cutoff_hz = cutoff_hz;
        next.validate()?;
        self.config.cutoff_hz = cutoff_hz;
        self.reconfigure_crossover();
        Ok(())
    }

    pub fn set_width_percent(&mut self, width_percent: f32) -> Result<(), MonoMakerError> {
        let mut next = self.config;
        next.width_percent = width_percent;
        next.validate()?;
        self.config.width_percent = width_percent;
        Ok(())
    }

    pub fn set_mono_blend(&mut self, mono_blend: f32) -> Result<(), MonoMakerError> {
        let mut next = self.config;
        next.mono_blend = mono_blend;
        next.validate()?;
        self.config.mono_blend = mono_blend;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.side_hp_1.reset();
        self.side_hp_2.reset();
        self.mid_ap_1.reset();
        self.mid_ap_2.reset();
        self.dyn_side_eq.reset();
        self.dyn_mid_eq.reset();
        self.mid_env.reset();
        self.side_env.reset();
        self.correlation.reset();
        self.last_side_trim_db = 0.0;
        self.last_mid_trim_db = 0.0;
        self.sanitized_samples = 0;
        self.sample_counter = 0;
    }

    pub fn sanitized_samples(&self) -> u64 {
        self.sanitized_samples
    }

    pub fn correlation(&self) -> f32 {
        self.correlation.last_corr as f32
    }

    pub fn mid_envelope_db(&self) -> f32 {
        self.mid_env.current_db() as f32
    }

    pub fn side_envelope_db(&self) -> f32 {
        self.side_env.current_db() as f32
    }

    pub fn dynamic_side_trim_db(&self) -> f32 {
        self.last_side_trim_db as f32
    }

    pub fn dynamic_mid_trim_db(&self) -> f32 {
        self.last_mid_trim_db as f32
    }

    fn reconfigure_filters(&mut self) {
        let sr = self.config.sample_rate as f64;
        self.mid_env.update(
            sr,
            self.config.attack_ms as f64,
            self.config.release_ms as f64,
        );
        self.side_env.update(
            sr,
            self.config.attack_ms as f64,
            self.config.release_ms as f64,
        );
        self.correlation
            .update(sr, self.config.correlation_window_ms as f64);
        self.limiter_ceiling_lin = db_to_linear_f64(self.config.limiter_ceiling_db as f64);
        self.limiter_drive_lin = db_to_linear_f64(self.config.limiter_drive_db as f64);
        self.reconfigure_crossover();
        self.update_dynamic_filters();
    }

    fn reconfigure_crossover(&mut self) {
        let sr = self.config.sample_rate as f64;
        let fc = self.config.cutoff_hz as f64;
        match self.config.slope {
            SlopeOrder::Slope6Db => {
                self.side_hp_1.set_first_order_hp(fc, sr);
                self.side_hp_2.set_identity();
                if self.config.phase_compensation {
                    self.mid_ap_1.set_first_order_ap(fc, sr);
                } else {
                    self.mid_ap_1.set_identity();
                }
                self.mid_ap_2.set_identity();
            }
            SlopeOrder::Slope12Db => {
                let q = match self.config.topology {
                    CrossoverTopology::Butterworth => SQRT_HALF_F64,
                    CrossoverTopology::LinkwitzRiley => 0.5,
                };
                self.side_hp_1.set_high_pass(fc, sr, q);
                self.side_hp_2.set_identity();
                if self.config.phase_compensation {
                    self.mid_ap_1.set_all_pass(fc, sr, q);
                } else {
                    self.mid_ap_1.set_identity();
                }
                self.mid_ap_2.set_identity();
            }
            SlopeOrder::Slope24Db => {
                let (q1, q2) = match self.config.topology {
                    CrossoverTopology::Butterworth => {
                        (0.541_196_100_146_197, 1.306_562_964_876_376_6)
                    }
                    CrossoverTopology::LinkwitzRiley => (SQRT_HALF_F64, SQRT_HALF_F64),
                };
                self.side_hp_1.set_high_pass(fc, sr, q1);
                self.side_hp_2.set_high_pass(fc, sr, q2);
                if self.config.phase_compensation {
                    self.mid_ap_1.set_all_pass(fc, sr, q1);
                    self.mid_ap_2.set_all_pass(fc, sr, q2);
                } else {
                    self.mid_ap_1.set_identity();
                    self.mid_ap_2.set_identity();
                }
            }
        }
    }

    fn compute_trim_db(&self, env_db: f64) -> f64 {
        let over = env_db - (self.config.dynamic_threshold_db as f64);
        if over <= 0.0 {
            return 0.0;
        }
        let ratio = self.config.dynamic_ratio as f64;
        let reduction = over * (1.0 - 1.0 / ratio);
        let max_trim = self.config.dynamic_max_trim_db as f64;
        if reduction > max_trim {
            -max_trim
        } else {
            -reduction
        }
    }

    fn update_dynamic_filters(&mut self) {
        if !self.config.dynamic_enabled {
            self.last_side_trim_db = 0.0;
            self.last_mid_trim_db = 0.0;
            self.dyn_side_eq.set_identity();
            self.dyn_mid_eq.set_identity();
            return;
        }
        let sr = self.config.sample_rate as f64;
        let target_hz = self.config.dynamic_target_hz as f64;
        let q = self.config.dynamic_q as f64;
        let side_db = self.side_env.current_db();
        let mid_db = self.mid_env.current_db();
        let side_trim = self.compute_trim_db(side_db);
        let mid_trim = -0.35 * side_trim.max(-(self.config.dynamic_max_trim_db as f64));
        let mid_trim_clamped = if mid_db > (self.config.dynamic_threshold_db as f64) {
            let m_red = self.compute_trim_db(mid_db) * 0.5;
            if m_red < mid_trim { m_red } else { mid_trim }
        } else {
            mid_trim
        };
        let max_trim = self.config.dynamic_max_trim_db as f64;
        let final_mid_trim = if mid_trim_clamped > max_trim {
            max_trim
        } else if mid_trim_clamped < -max_trim {
            -max_trim
        } else {
            mid_trim_clamped
        };
        self.last_side_trim_db = side_trim;
        self.last_mid_trim_db = final_mid_trim;
        match self.config.dynamic_shape {
            DynamicFilterShape::HighShelf => {
                self.dyn_side_eq.set_high_shelf(target_hz, sr, q, side_trim);
                self.dyn_mid_eq
                    .set_high_shelf(target_hz, sr, q, final_mid_trim);
            }
            DynamicFilterShape::Peak => {
                self.dyn_side_eq.set_peaking(target_hz, sr, q, side_trim);
                self.dyn_mid_eq
                    .set_peaking(target_hz, sr, q, final_mid_trim);
            }
        }
    }

    fn apply_soft_limiter(&self, sample: f64) -> (f64, bool) {
        if !self.config.limiter_enabled {
            return (sample, false);
        }
        let driven = sample * self.limiter_drive_lin;
        let ceil = self.limiter_ceiling_lin;
        if ceil <= EPS_F64 {
            return (0.0, true);
        }
        let normalized = driven / ceil;
        let limited = ceil * tanh_f64(normalized);
        let engaged = driven.abs() > ceil * 0.92;
        (sanitize_f64(limited), engaged)
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> StereoFrame {
        let (clean_l, bad_l) = sanitize_f32(left);
        let (clean_r, bad_r) = sanitize_f32(right);
        if bad_l {
            self.sanitized_samples = self.sanitized_samples.saturating_add(1);
        }
        if bad_r {
            self.sanitized_samples = self.sanitized_samples.saturating_add(1);
        }

        let ms = encode_mid_side(clean_l, clean_r, self.config.matrix_mode);
        let mid_in = ms.mid as f64;
        let side_in = ms.side as f64;

        let side_hp_stage1 = self.side_hp_1.process(side_in);
        let side_hp = self.side_hp_2.process(side_hp_stage1);
        let blend = self.config.mono_blend as f64;
        let side_blended = side_in * (1.0 - blend) + side_hp * blend;

        let mid_comp_stage1 = self.mid_ap_1.process(mid_in);
        let mid_comp = self.mid_ap_2.process(mid_comp_stage1);

        let _ = self.mid_env.process(mid_comp);
        let _ = self.side_env.process(side_blended);

        self.sample_counter = self.sample_counter.wrapping_add(1);
        if self.config.dynamic_enabled && (self.sample_counter & 15) == 0 {
            self.update_dynamic_filters();
        }

        let mid_eq = if self.config.dynamic_enabled {
            self.dyn_mid_eq.process(mid_comp)
        } else {
            mid_comp
        };
        let side_eq = if self.config.dynamic_enabled {
            self.dyn_side_eq.process(side_blended)
        } else {
            side_blended
        };

        let width = (self.config.width_percent as f64) * 0.01;
        let side_scaled = side_eq * width;

        let decoded = decode_mid_side(mid_eq as f32, side_scaled as f32, self.config.matrix_mode);
        let (out_l_raw, _) = self.apply_soft_limiter(decoded.left as f64);
        let (out_r_raw, _) = self.apply_soft_limiter(decoded.right as f64);

        let (out_l, _) = sanitize_f32(out_l_raw as f32);
        let (out_r, _) = sanitize_f32(out_r_raw as f32);

        let _ = self.correlation.process(out_l as f64, out_r as f64);

        StereoFrame {
            left: out_l,
            right: out_r,
        }
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<BlockReport, MonoMakerError> {
        if left.len() != right.len() {
            return Err(MonoMakerError::BufferLengthMismatch);
        }
        if left.is_empty() {
            return Err(MonoMakerError::EmptyBuffer);
        }
        let start_sanitized = self.sanitized_samples;
        let mut peak_output_linear = 0.0f32;
        let mut limiter_engaged = false;

        let mut i = 0usize;
        while i < left.len() {
            let out = self.process_sample(left[i], right[i]);
            left[i] = out.left;
            right[i] = out.right;
            let abs_l = out.left.abs();
            let abs_r = out.right.abs();
            let p = if abs_l > abs_r { abs_l } else { abs_r };
            if p > peak_output_linear {
                peak_output_linear = p;
            }
            if self.config.limiter_enabled && p >= (self.limiter_ceiling_lin as f32) * 0.90 {
                limiter_engaged = true;
            }
            i += 1;
        }

        Ok(BlockReport {
            frames_processed: left.len(),
            correlation: self.correlation(),
            mid_envelope_db: self.mid_envelope_db(),
            side_envelope_db: self.side_envelope_db(),
            dynamic_side_trim_db: self.dynamic_side_trim_db(),
            dynamic_mid_trim_db: self.dynamic_mid_trim_db(),
            peak_output_linear,
            sanitized_samples: self.sanitized_samples.saturating_sub(start_sanitized),
            limiter_engaged,
        })
    }
}

#[cfg(test)]
mod tests;
