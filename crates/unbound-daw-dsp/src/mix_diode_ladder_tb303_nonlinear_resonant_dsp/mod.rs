#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI_F64: f64 = core::f64::consts::PI;
const LN_2_F64: f64 = core::f64::consts::LN_2;
const INV_LN_2_F64: f64 = core::f64::consts::LOG2_E;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_CUTOFF_HZ: f32 = 20.0;
const MAX_CUTOFF_HZ: f32 = 20_000.0;
const MIN_DRIVE: f32 = 0.25;
const MAX_DRIVE: f32 = 16.0;
const MIN_DECAY_MS: f32 = 15.0;
const MAX_DECAY_MS: f32 = 2_500.0;
const MIN_HPF_HZ: f32 = 40.0;
const MAX_HPF_HZ: f32 = 600.0;
const MIN_OUTPUT_GAIN_DB: f32 = -24.0;
const MAX_OUTPUT_GAIN_DB: f32 = 12.0;
const MAX_BLOCK_SIZE: usize = 16_384;
const MAX_NEWTON_ITERS: usize = 6;
const NEWTON_TOL: f64 = 1.0e-6;
const DENORMAL_FLOOR: f64 = 1.0e-24;
const MAX_FEEDBACK_K: f64 = 17.0;
const MAX_STATE_MAG: f64 = 16.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

#[inline]
fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_FLOOR { 0.0 } else { x }
}

#[inline]
fn sanitize_f32_count(x: f32, sanitized: &mut u64) -> f64 {
    if x.is_finite() {
        x as f64
    } else {
        *sanitized = sanitized.saturating_add(1);
        0.0
    }
}

#[inline]
fn sanitize_state(x: f64) -> f64 {
    if x.is_finite() {
        flush_denormal(clamp_f64(x, -MAX_STATE_MAG, MAX_STATE_MAG))
    } else {
        0.0
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut g = x;
    if g < 1.0 {
        g = 1.0;
    } else if g > 1.0e8 {
        g *= 0.5;
    }
    let mut i = 0usize;
    while i < 16 {
        let next = 0.5 * (g + x / g);
        if abs_f64(next - g) <= 1.0e-12 * (1.0 + g) {
            return next;
        }
        g = next;
        i += 1;
    }
    g
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x > 700.0 {
        return f64::INFINITY;
    }
    if x < -700.0 {
        return 0.0;
    }
    let kf = floor_f64(x * INV_LN_2_F64 + 0.5);
    let k = kf as i32;
    let r = x - kf * LN_2_F64;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1usize;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        if abs_f64(term) < 1.0e-15 {
            break;
        }
        n += 1;
    }
    let mut result = sum;
    if k > 0 {
        let mut i = 0i32;
        while i < k {
            result *= 2.0;
            i += 1;
        }
    } else if k < 0 {
        let mut i = 0i32;
        let abs_k = -k;
        while i < abs_k {
            result *= 0.5;
            i += 1;
        }
    }
    result
}

fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { 1.0 } else { -1.0 };
    }
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    if abs_f64(x) < 1.0e-5 {
        return x - (x * x * x) / 3.0;
    }
    let e2 = exp_f64(2.0 * abs_f64(x));
    let v = (e2 - 1.0) / (e2 + 1.0);
    if x < 0.0 { -v } else { v }
}

fn tanh_deriv_from_y(y: f64) -> f64 {
    let d = 1.0 - y * y;
    if d < 0.0 { 0.0 } else { d }
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (0.0, 1.0);
    }
    let two_pi = 2.0 * PI_F64;
    let mut r = x - floor_f64((x + PI_F64) / two_pi) * two_pi;
    let mut sign_cos = 1.0;
    if r > PI_F64 * 0.5 {
        r = PI_F64 - r;
        sign_cos = -1.0;
    } else if r < -PI_F64 * 0.5 {
        r = -PI_F64 - r;
        sign_cos = -1.0;
    }
    let r2 = r * r;
    let s = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5040.0 + r2 * (1.0 / 362_880.0 - r2 / 39_916_800.0)))));
    let c_raw = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0 + r2 * (-1.0 / 720.0 + r2 * (1.0 / 40_320.0 - r2 / 3_628_800.0))));
    (
        clamp_f64(s, -1.0, 1.0),
        clamp_f64(c_raw * sign_cos, -1.0, 1.0),
    )
}

fn tan_f64(x: f64) -> f64 {
    let cx = clamp_f64(x, -1.52, 1.52);
    let (s, c) = sin_cos_f64(cx);
    if abs_f64(c) < 1.0e-7 {
        if s >= 0.0 { 1.0e7 } else { -1.0e7 }
    } else {
        s / c
    }
}

fn db_to_linear_f64(db: f64) -> f64 {
    exp_f64(db * LN_2_F64 * (1.0 / 6.020_599_913_279_624))
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Tb303FilterError {
    InvalidSampleRate,
    InvalidBlockSize,
    InvalidCutoff,
    InvalidResonance,
    InvalidDrive,
    InvalidEnvMod,
    InvalidAccent,
    InvalidDecayMs,
    InvalidFeedbackHpf,
    InvalidDryWet,
    InvalidOutputGain,
    BufferLengthMismatch,
    InvalidStereoSpread,
}

impl Tb303FilterError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间且为有限数值",
            Self::InvalidBlockSize => "音频块长度无效，必须在 1 至 16384 采样之间",
            Self::InvalidCutoff => "截止频率无效，必须在 20 Hz 至 20000 Hz 之间且为有限数值",
            Self::InvalidResonance => "谐振度无效，必须在 0.0 至 1.0 之间且为有限数值",
            Self::InvalidDrive => "输入驱动增益无效，必须在 0.25 至 16.0 之间且为有限数值",
            Self::InvalidEnvMod => "包络调制深度无效，必须在 0.0 至 1.0 之间且为有限数值",
            Self::InvalidAccent => "重音强度无效，必须在 0.0 至 1.0 之间且为有限数值",
            Self::InvalidDecayMs => "包络衰减时间无效，必须在 15 ms 至 2500 ms 之间且为有限数值",
            Self::InvalidFeedbackHpf => "反馈高通频率无效，必须在 40 Hz 至 600 Hz 之间且为有限数值",
            Self::InvalidDryWet => "干湿混合比无效，必须在 0.0 至 1.0 之间且为有限数值",
            Self::InvalidOutputGain => "输出增益无效，必须在 -24 dB 至 +12 dB 之间且为有限数值",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
            Self::InvalidStereoSpread => {
                "立体声截止频偏比例无效，必须在 0.0 至 0.25 之间且为有限数值"
            }
        }
    }
}

impl fmt::Display for Tb303FilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum OversamplingFactor {
    X1,
    X2,
    X4,
}

impl OversamplingFactor {
    #[inline]
    pub fn factor(self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::X1 => "1 倍采样",
            Self::X2 => "2 倍过采样",
            Self::X4 => "4 倍过采样",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DiodeFilterMode {
    AcidLowpass,
    BandpassResonant,
    NotchCharacter,
    HighpassDrain,
}

impl DiodeFilterMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AcidLowpass => "经典酸性低通",
            Self::BandpassResonant => "谐振带通",
            Self::NotchCharacter => "二极管陷波",
            Self::HighpassDrain => "漏极高通",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Tb303FilterParams {
    pub cutoff_hz: f32,
    pub resonance: f32,
    pub drive: f32,
    pub env_mod: f32,
    pub accent: f32,
    pub decay_ms: f32,
    pub feedback_hpf_hz: f32,
    pub oversampling: OversamplingFactor,
    pub mode: DiodeFilterMode,
    pub dry_wet: f32,
    pub output_gain_db: f32,
}

impl Default for Tb303FilterParams {
    fn default() -> Self {
        Self {
            cutoff_hz: 620.0,
            resonance: 0.45,
            drive: 1.4,
            env_mod: 0.55,
            accent: 0.3,
            decay_ms: 280.0,
            feedback_hpf_hz: 150.0,
            oversampling: OversamplingFactor::X2,
            mode: DiodeFilterMode::AcidLowpass,
            dry_wet: 1.0,
            output_gain_db: 0.0,
        }
    }
}

impl Tb303FilterParams {
    pub fn validate(&self) -> Result<(), Tb303FilterError> {
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz > MAX_CUTOFF_HZ
        {
            return Err(Tb303FilterError::InvalidCutoff);
        }
        if !self.resonance.is_finite() || self.resonance < 0.0 || self.resonance > 1.0 {
            return Err(Tb303FilterError::InvalidResonance);
        }
        if !self.drive.is_finite() || self.drive < MIN_DRIVE || self.drive > MAX_DRIVE {
            return Err(Tb303FilterError::InvalidDrive);
        }
        if !self.env_mod.is_finite() || self.env_mod < 0.0 || self.env_mod > 1.0 {
            return Err(Tb303FilterError::InvalidEnvMod);
        }
        if !self.accent.is_finite() || self.accent < 0.0 || self.accent > 1.0 {
            return Err(Tb303FilterError::InvalidAccent);
        }
        if !self.decay_ms.is_finite()
            || self.decay_ms < MIN_DECAY_MS
            || self.decay_ms > MAX_DECAY_MS
        {
            return Err(Tb303FilterError::InvalidDecayMs);
        }
        if !self.feedback_hpf_hz.is_finite()
            || self.feedback_hpf_hz < MIN_HPF_HZ
            || self.feedback_hpf_hz > MAX_HPF_HZ
        {
            return Err(Tb303FilterError::InvalidFeedbackHpf);
        }
        if !self.dry_wet.is_finite() || self.dry_wet < 0.0 || self.dry_wet > 1.0 {
            return Err(Tb303FilterError::InvalidDryWet);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(Tb303FilterError::InvalidOutputGain);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Tb303Telemetry {
    pub peak_in: f32,
    pub peak_out: f32,
    pub max_stage_state: f32,
    pub dc_estimate: f32,
    pub effective_cutoff_hz: f32,
    pub solver_iterations_avg: f32,
    pub non_finite_sanitized_count: u64,
}

#[derive(Copy, Clone, Debug)]
struct ParamSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl ParamSmoother {
    fn new(initial: f64, sample_rate_hz: f64, time_ms: f64) -> Self {
        let mut s = Self {
            current: initial,
            target: initial,
            coeff: 0.0,
        };
        s.set_time(sample_rate_hz, time_ms);
        s
    }

    fn set_time(&mut self, sample_rate_hz: f64, time_ms: f64) {
        let tau = (time_ms * 0.001) * sample_rate_hz;
        if tau <= 1.0 {
            self.coeff = 0.0;
        } else {
            self.coeff = exp_f64(-1.0 / tau);
        }
    }

    #[inline]
    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    #[inline]
    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    #[inline]
    fn next(&mut self) -> f64 {
        self.current = flush_denormal(self.target + self.coeff * (self.current - self.target));
        self.current
    }
}

#[derive(Copy, Clone, Debug)]
struct Tb303Envelope {
    level: f64,
    accent_charge: f64,
    attack_remaining: usize,
    attack_step: f64,
    decay_coeff: f64,
    accent_decay_coeff: f64,
    sample_rate_hz: f64,
}

impl Tb303Envelope {
    fn new(sample_rate_hz: f64, decay_ms: f64) -> Self {
        let mut env = Self {
            level: 0.0,
            accent_charge: 0.0,
            attack_remaining: 0,
            attack_step: 0.0,
            decay_coeff: 0.999,
            accent_decay_coeff: 0.999,
            sample_rate_hz,
        };
        env.update_decay(sample_rate_hz, decay_ms);
        env
    }

    fn update_decay(&mut self, sample_rate_hz: f64, decay_ms: f64) {
        self.sample_rate_hz = sample_rate_hz;
        let samples = (decay_ms * 0.001) * sample_rate_hz;
        self.decay_coeff = if samples <= 1.0 {
            0.0
        } else {
            exp_f64(-4.605_170_185_988_092 / samples)
        };
        let accent_samples = 0.095 * sample_rate_hz;
        self.accent_decay_coeff = if accent_samples <= 1.0 {
            0.0
        } else {
            exp_f64(-1.0 / accent_samples)
        };
    }

    fn trigger(&mut self, accent_amount: f64, is_accented: bool) {
        let attack_samples = ((0.003 * self.sample_rate_hz) as usize).max(1);
        let peak = if is_accented {
            1.0 + 0.45 * clamp_f64(accent_amount, 0.0, 1.0)
        } else {
            1.0
        };
        self.attack_remaining = attack_samples;
        self.attack_step = (peak - self.level) / (attack_samples as f64);
        if is_accented {
            self.accent_charge = clamp_f64(
                self.accent_charge + 0.65 * clamp_f64(accent_amount, 0.0, 1.0),
                0.0,
                1.0,
            );
        }
    }

    fn reset(&mut self) {
        self.level = 0.0;
        self.accent_charge = 0.0;
        self.attack_remaining = 0;
        self.attack_step = 0.0;
    }

    #[inline]
    fn tick(&mut self) -> (f64, f64) {
        if self.attack_remaining > 0 {
            self.level += self.attack_step;
            self.attack_remaining -= 1;
        } else {
            self.level *= self.decay_coeff;
        }
        self.accent_charge *= self.accent_decay_coeff;
        self.level = flush_denormal(clamp_f64(self.level, 0.0, 1.6));
        self.accent_charge = flush_denormal(clamp_f64(self.accent_charge, 0.0, 1.0));
        (self.level, self.accent_charge)
    }
}

#[derive(Copy, Clone, Debug)]
struct DiodeLadderCore {
    s: [f64; 4],
    fb_hpf_z: f64,
    prev_input: f64,
    dc_blocker_x: f64,
    dc_blocker_y: f64,
    last_iters: usize,
}

impl DiodeLadderCore {
    fn new() -> Self {
        Self {
            s: [0.0; 4],
            fb_hpf_z: 0.0,
            prev_input: 0.0,
            dc_blocker_x: 0.0,
            dc_blocker_y: 0.0,
            last_iters: 1,
        }
    }

    fn reset(&mut self) {
        self.s = [0.0; 4];
        self.fb_hpf_z = 0.0;
        self.prev_input = 0.0;
        self.dc_blocker_x = 0.0;
        self.dc_blocker_y = 0.0;
        self.last_iters = 1;
    }

    fn step_diode_sub(
        &mut self,
        x_in: f64,
        g: f64,
        k_fb: f64,
        drive: f64,
        hpf_g: f64,
        mode: DiodeFilterMode,
    ) -> f64 {
        let driven = tanh_f64(x_in * drive);
        let g1 = clamp_f64(2.0 * g, 0.000_2, 0.99);
        let g_rest = clamp_f64(g, 0.000_1, 0.98);
        let a1 = g1 / (1.0 + g1);
        let a = g_rest / (1.0 + g_rest);
        let b1 = 1.0 / (1.0 + g1);
        let b = 1.0 / (1.0 + g_rest);
        let c4 = a1 * a * a * a;
        let fb_hpf_b = 1.0 / (1.0 + hpf_g);

        let y4_pred = c4 * driven
            + (a * a * a * b1) * self.s[0]
            + (a * a * b) * self.s[1]
            + (a * b) * self.s[2]
            + b * self.s[3];

        let mut u = driven - k_fb * (y4_pred - self.fb_hpf_z) * fb_hpf_b;
        let mut iter = 0usize;
        while iter < MAX_NEWTON_ITERS {
            let tu = tanh_f64(u);
            let s0_base = self.s[0];
            let s1_base = self.s[1];
            let s2_base = self.s[2];
            let s3_base = self.s[3];

            let y1 = a1 * tu + b1 * s0_base;
            let ty1 = tanh_f64(y1);
            let y2 = a * ty1 + b * s1_base;
            let ty2 = tanh_f64(y2);
            let y3 = a * ty2 + b * s2_base;
            let ty3 = tanh_f64(y3);
            let y4 = a * ty3 + b * s3_base;

            let fb_hp = (y4 - self.fb_hpf_z) * fb_hpf_b;
            let f_val = u + k_fb * fb_hp - driven;

            let dy1_du = a1 * tanh_deriv_from_y(tu);
            let dy2_du = a * tanh_deriv_from_y(ty1) * dy1_du;
            let dy3_du = a * tanh_deriv_from_y(ty2) * dy2_du;
            let dy4_du = a * tanh_deriv_from_y(ty3) * dy3_du;
            let df_du = 1.0 + k_fb * fb_hpf_b * dy4_du;

            let step = f_val / if df_du < 0.25 { 0.25 } else { df_du };
            u = clamp_f64(u - step, -8.0, 8.0);
            iter += 1;
            if abs_f64(step) < NEWTON_TOL {
                break;
            }
        }

        let tu = tanh_f64(u);
        let y1 = a1 * tu + b1 * self.s[0];
        let ty1 = tanh_f64(y1);
        let y2 = a * ty1 + b * self.s[1];
        let ty2 = tanh_f64(y2);
        let y3 = a * ty2 + b * self.s[2];
        let ty3 = tanh_f64(y3);
        let y4 = a * ty3 + b * self.s[3];

        self.s[0] = sanitize_state(2.0 * y1 - self.s[0]);
        self.s[1] = sanitize_state(2.0 * y2 - self.s[1]);
        self.s[2] = sanitize_state(2.0 * y3 - self.s[2]);
        self.s[3] = sanitize_state(2.0 * y4 - self.s[3]);

        let fb_lp = (hpf_g * y4 + self.fb_hpf_z) * fb_hpf_b;
        self.fb_hpf_z = sanitize_state(2.0 * fb_lp - self.fb_hpf_z);
        self.last_iters = iter;

        let raw_out = match mode {
            DiodeFilterMode::AcidLowpass => y4,
            DiodeFilterMode::BandpassResonant => 2.0 * (y2 - y4),
            DiodeFilterMode::NotchCharacter => tu - 1.6 * (y2 - y4),
            DiodeFilterMode::HighpassDrain => tu - 2.0 * y1 + y2,
        };

        let dc_out = raw_out - self.dc_blocker_x + 0.997_5 * self.dc_blocker_y;
        self.dc_blocker_x = sanitize_state(raw_out);
        self.dc_blocker_y = sanitize_state(dc_out);
        clamp_f64(dc_out, -4.0, 4.0)
    }

    #[inline]
    fn max_abs_state(&self) -> f64 {
        let mut m = abs_f64(self.s[0]);
        let mut i = 1usize;
        while i < 4 {
            let v = abs_f64(self.s[i]);
            if v > m {
                m = v;
            }
            i += 1;
        }
        m
    }
}

#[derive(Copy, Clone, Debug)]
pub struct Tb303DiodeLadderDsp {
    sample_rate_hz: f64,
    params: Tb303FilterParams,
    core: DiodeLadderCore,
    env: Tb303Envelope,
    cutoff_smoother: ParamSmoother,
    res_smoother: ParamSmoother,
    drive_smoother: ParamSmoother,
    mix_smoother: ParamSmoother,
    gain_smoother: ParamSmoother,
    last_telemetry: Tb303Telemetry,
}

impl Tb303DiodeLadderDsp {
    pub fn new(sample_rate_hz: f32, params: Tb303FilterParams) -> Result<Self, Tb303FilterError> {
        if !sample_rate_hz.is_finite()
            || sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(Tb303FilterError::InvalidSampleRate);
        }
        params.validate()?;
        let sr = sample_rate_hz as f64;
        let out_gain = db_to_linear_f64(params.output_gain_db as f64);
        Ok(Self {
            sample_rate_hz: sr,
            params,
            core: DiodeLadderCore::new(),
            env: Tb303Envelope::new(sr, params.decay_ms as f64),
            cutoff_smoother: ParamSmoother::new(params.cutoff_hz as f64, sr, 4.0),
            res_smoother: ParamSmoother::new(params.resonance as f64, sr, 4.0),
            drive_smoother: ParamSmoother::new(params.drive as f64, sr, 4.0),
            mix_smoother: ParamSmoother::new(params.dry_wet as f64, sr, 3.0),
            gain_smoother: ParamSmoother::new(out_gain, sr, 3.0),
            last_telemetry: Tb303Telemetry::default(),
        })
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate_hz as f32
    }

    pub fn effective_sample_rate(&self) -> f32 {
        (self.sample_rate_hz * (self.params.oversampling.factor() as f64)) as f32
    }

    pub fn params(&self) -> Tb303FilterParams {
        self.params
    }

    pub fn last_telemetry(&self) -> Tb303Telemetry {
        self.last_telemetry
    }

    pub fn set_params(&mut self, params: Tb303FilterParams) -> Result<(), Tb303FilterError> {
        params.validate()?;
        self.params = params;
        self.env
            .update_decay(self.sample_rate_hz, params.decay_ms as f64);
        self.cutoff_smoother.set_target(params.cutoff_hz as f64);
        self.res_smoother.set_target(params.resonance as f64);
        self.drive_smoother.set_target(params.drive as f64);
        self.mix_smoother.set_target(params.dry_wet as f64);
        self.gain_smoother
            .set_target(db_to_linear_f64(params.output_gain_db as f64));
        Ok(())
    }

    pub fn set_params_immediate(
        &mut self,
        params: Tb303FilterParams,
    ) -> Result<(), Tb303FilterError> {
        self.set_params(params)?;
        self.cutoff_smoother.snap(params.cutoff_hz as f64);
        self.res_smoother.snap(params.resonance as f64);
        self.drive_smoother.snap(params.drive as f64);
        self.mix_smoother.snap(params.dry_wet as f64);
        self.gain_smoother
            .snap(db_to_linear_f64(params.output_gain_db as f64));
        Ok(())
    }

    pub fn trigger_env(&mut self) {
        self.env.trigger(self.params.accent as f64, false);
    }

    pub fn trigger_accent_env(&mut self) {
        self.env.trigger(self.params.accent as f64, true);
    }

    pub fn reset(&mut self) {
        self.core.reset();
        self.env.reset();
        self.cutoff_smoother.snap(self.params.cutoff_hz as f64);
        self.res_smoother.snap(self.params.resonance as f64);
        self.drive_smoother.snap(self.params.drive as f64);
        self.mix_smoother.snap(self.params.dry_wet as f64);
        self.gain_smoother
            .snap(db_to_linear_f64(self.params.output_gain_db as f64));
        self.last_telemetry = Tb303Telemetry::default();
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let mut sanitized = 0u64;
        let x = sanitize_f32_count(input, &mut sanitized);
        let (out, eff_fc, iters) = self.process_sample_internal(x);
        self.last_telemetry = Tb303Telemetry {
            peak_in: abs_f32(if input.is_finite() { input } else { 0.0 }),
            peak_out: abs_f32(out),
            max_stage_state: self.core.max_abs_state() as f32,
            dc_estimate: self.core.dc_blocker_y as f32,
            effective_cutoff_hz: eff_fc as f32,
            solver_iterations_avg: iters as f32,
            non_finite_sanitized_count: self
                .last_telemetry
                .non_finite_sanitized_count
                .saturating_add(sanitized),
        };
        out
    }

    fn process_sample_internal(&mut self, x: f64) -> (f32, f64, usize) {
        let base_cutoff = self.cutoff_smoother.next();
        let base_res = self.res_smoother.next();
        let base_drive = self.drive_smoother.next();
        let wet_mix = clamp_f64(self.mix_smoother.next(), 0.0, 1.0);
        let out_gain = self.gain_smoother.next();
        let (env_lvl, acc_charge) = self.env.tick();

        let env_depth = self.params.env_mod as f64;
        let oct_boost = env_lvl * (0.25 + 4.25 * env_depth) + acc_charge * 1.15;
        let eff_cutoff = clamp_f64(
            base_cutoff * exp_f64(oct_boost * LN_2_F64),
            MIN_CUTOFF_HZ as f64,
            (self.sample_rate_hz * 0.45).min(MAX_CUTOFF_HZ as f64),
        );

        let eff_res = clamp_f64(base_res + acc_charge * 0.14, 0.0, 1.0);
        let res_shaped = eff_res * eff_res * 0.65 + eff_res * 0.35;
        let k_fb = res_shaped * MAX_FEEDBACK_K;
        let eff_drive = clamp_f64(base_drive * (1.0 + acc_charge * 0.45), 0.25, 24.0);

        let os = self.params.oversampling.factor();
        let fs_os = self.sample_rate_hz * (os as f64);
        let g = tan_f64(PI_F64 * eff_cutoff / fs_os);
        let hpf_g = tan_f64(PI_F64 * (self.params.feedback_hpf_hz as f64) / fs_os);

        let prev_x = self.core.prev_input;
        self.core.prev_input = sanitize_state(x);

        let mut acc_out = 0.0;
        let mut iter_sum = 0usize;
        let mut s_idx = 0usize;
        while s_idx < os {
            let frac = ((s_idx + 1) as f64) / (os as f64);
            let sub_x = prev_x + (x - prev_x) * frac;
            acc_out += self
                .core
                .step_diode_sub(sub_x, g, k_fb, eff_drive, hpf_g, self.params.mode);
            iter_sum += self.core.last_iters;
            s_idx += 1;
        }

        let wet = acc_out / (os as f64);
        let mixed = (x * (1.0 - wet_mix) + wet * wet_mix) * out_gain;
        let safe_out = if mixed.is_finite() {
            clamp_f64(mixed, -4.0, 4.0) as f32
        } else {
            0.0
        };
        (safe_out, eff_cutoff, iter_sum / os.max(1))
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<Tb303Telemetry, Tb303FilterError> {
        if input.is_empty() || input.len() > MAX_BLOCK_SIZE {
            return Err(Tb303FilterError::InvalidBlockSize);
        }
        if input.len() != output.len() {
            return Err(Tb303FilterError::BufferLengthMismatch);
        }

        let mut peak_in = 0.0f32;
        let mut peak_out = 0.0f32;
        let mut max_state = 0.0f64;
        let mut dc_acc = 0.0f64;
        let mut last_fc = self.params.cutoff_hz as f64;
        let mut iter_total = 0u64;
        let mut sanitized = 0u64;

        let mut i = 0usize;
        while i < input.len() {
            let raw = input[i];
            let x = sanitize_f32_count(raw, &mut sanitized);
            let ax = abs_f32(x as f32);
            if ax > peak_in {
                peak_in = ax;
            }
            let (y, eff_fc, iters) = self.process_sample_internal(x);
            output[i] = y;
            let ay = abs_f32(y);
            if ay > peak_out {
                peak_out = ay;
            }
            let st = self.core.max_abs_state();
            if st > max_state {
                max_state = st;
            }
            dc_acc += self.core.dc_blocker_y;
            last_fc = eff_fc;
            iter_total = iter_total.saturating_add(iters as u64);
            i += 1;
        }

        let n = input.len() as f32;
        let telemetry = Tb303Telemetry {
            peak_in,
            peak_out,
            max_stage_state: max_state as f32,
            dc_estimate: (dc_acc / (input.len() as f64)) as f32,
            effective_cutoff_hz: last_fc as f32,
            solver_iterations_avg: (iter_total as f32) / n,
            non_finite_sanitized_count: sanitized,
        };
        self.last_telemetry = telemetry;
        Ok(telemetry)
    }

    pub fn state_hash_fnv1a64(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        let mut i = 0usize;
        while i < 4 {
            for b in self.core.s[i].to_bits().to_le_bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(FNV_PRIME);
            }
            i += 1;
        }
        for b in self.core.fb_hpf_z.to_bits().to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(FNV_PRIME);
        }
        for b in self.env.level.to_bits().to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(FNV_PRIME);
        }
        for b in self.params.cutoff_hz.to_bits().to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(FNV_PRIME);
        }
        for b in self.params.resonance.to_bits().to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(FNV_PRIME);
        }
        h
    }
}

#[derive(Copy, Clone, Debug)]
pub struct Tb303DiodeLadderStereoDsp {
    left: Tb303DiodeLadderDsp,
    right: Tb303DiodeLadderDsp,
    cutoff_spread: f32,
}

impl Tb303DiodeLadderStereoDsp {
    pub fn new(
        sample_rate_hz: f32,
        params: Tb303FilterParams,
        cutoff_spread: f32,
    ) -> Result<Self, Tb303FilterError> {
        if !cutoff_spread.is_finite() || cutoff_spread < 0.0 || cutoff_spread > 0.25 {
            return Err(Tb303FilterError::InvalidStereoSpread);
        }
        let mut p_left = params;
        let mut p_right = params;
        let spread = cutoff_spread;
        p_left.cutoff_hz = clamp_f32(
            params.cutoff_hz * (1.0 - spread),
            MIN_CUTOFF_HZ,
            MAX_CUTOFF_HZ,
        );
        p_right.cutoff_hz = clamp_f32(
            params.cutoff_hz * (1.0 + spread),
            MIN_CUTOFF_HZ,
            MAX_CUTOFF_HZ,
        );
        let left = Tb303DiodeLadderDsp::new(sample_rate_hz, p_left)?;
        let right = Tb303DiodeLadderDsp::new(sample_rate_hz, p_right)?;
        Ok(Self {
            left,
            right,
            cutoff_spread: spread,
        })
    }

    pub fn trigger_env(&mut self) {
        self.left.trigger_env();
        self.right.trigger_env();
    }

    pub fn trigger_accent_env(&mut self) {
        self.left.trigger_accent_env();
        self.right.trigger_accent_env();
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn cutoff_spread(&self) -> f32 {
        self.cutoff_spread
    }

    pub fn set_params(&mut self, params: Tb303FilterParams) -> Result<(), Tb303FilterError> {
        params.validate()?;
        let mut p_left = params;
        let mut p_right = params;
        let spread = self.cutoff_spread;
        p_left.cutoff_hz = clamp_f32(
            params.cutoff_hz * (1.0 - spread),
            MIN_CUTOFF_HZ,
            MAX_CUTOFF_HZ,
        );
        p_right.cutoff_hz = clamp_f32(
            params.cutoff_hz * (1.0 + spread),
            MIN_CUTOFF_HZ,
            MAX_CUTOFF_HZ,
        );
        self.left.set_params(p_left)?;
        self.right.set_params(p_right)?;
        Ok(())
    }

    pub fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(Tb303Telemetry, Tb303Telemetry), Tb303FilterError> {
        if in_l.len() != in_r.len() || in_l.len() != out_l.len() || in_l.len() != out_r.len() {
            return Err(Tb303FilterError::BufferLengthMismatch);
        }
        let tl = self.left.process_block(in_l, out_l)?;
        let tr = self.right.process_block(in_r, out_r)?;
        Ok((tl, tr))
    }
}

pub fn rms_f32(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0f64;
    let mut i = 0usize;
    while i < samples.len() {
        let v = if samples[i].is_finite() {
            samples[i] as f64
        } else {
            0.0
        };
        sum += v * v;
        i += 1;
    }
    sqrt_f64(sum / (samples.len() as f64)) as f32
}

#[cfg(test)]
mod tests;
