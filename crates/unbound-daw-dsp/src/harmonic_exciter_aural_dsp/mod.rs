use core::fmt;

const PI: f32 = core::f32::consts::PI;
const TAU: f32 = core::f32::consts::TAU;
const LN_2: f32 = core::f32::consts::LN_2;
const LN_10: f32 = core::f32::consts::LN_10;
const INV_LN_2: f32 = core::f32::consts::LOG2_E;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const EPSILON_FLOOR: f32 = 1.0e-12;
const DC_BLOCK_POLE: f32 = 0.995;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_DRIVE_DB: f32 = 0.0;
const MAX_DRIVE_DB: f32 = 24.0;
const MIN_TRIM_DB: f32 = -24.0;
const MAX_TRIM_DB: f32 = 24.0;
const MIN_Q: f32 = 0.3;
const MAX_Q: f32 = 8.0;
const MIN_TILT_DB: f32 = -12.0;
const MAX_TILT_DB: f32 = 12.0;
const MIN_TIME_MS: f32 = 0.1;
const MAX_TIME_MS: f32 = 500.0;
const MIN_CROSSOVER_HZ: f32 = 200.0;
const MIN_POST_HP_HZ: f32 = 20.0;
const MIN_POST_LP_HZ: f32 = 1_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
const DEFAULT_CROSSOVER_HZ: f32 = 3_200.0;
const DEFAULT_Q: f32 = 0.707_106_77;
const DEFAULT_DRIVE_DB: f32 = 6.0;
const DEFAULT_BALANCE: f32 = 0.45;
const DEFAULT_MIX: f32 = 0.30;
const DEFAULT_POST_HP_HZ: f32 = 1_800.0;
const DEFAULT_POST_LP_HZ: f32 = 18_000.0;
const DEFAULT_TILT_DB: f32 = 1.5;
const DEFAULT_ATTACK_MS: f32 = 5.0;
const DEFAULT_RELEASE_MS: f32 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExciterError {
    InvalidSampleRate,
    InvalidDrive,
    InvalidFrequency,
    InvalidMix,
    InvalidHarmonicBalance,
    InvalidOutputTrim,
    InvalidQ,
    InvalidTilt,
    InvalidAttackRelease,
    BufferLengthMismatch,
    NonFiniteInput,
}

impl fmt::Display for ExciterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 至 384000 Hz 之间",
            Self::InvalidDrive => "激励驱动量必须为有限值且位于 0.0 至 24.0 dB 之间",
            Self::InvalidFrequency => "分频或滤波频率必须为有限值且处于有效奈奎斯特范围内",
            Self::InvalidMix => "干湿比必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidHarmonicBalance => "偶奇次谐波平衡参数必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidOutputTrim => "输出增益微调必须为有限值且位于 -24.0 至 24.0 dB 之间",
            Self::InvalidQ => "滤波器品质因数必须为有限值且位于 0.3 至 8.0 之间",
            Self::InvalidTilt => "空气感倾斜参数必须为有限值且位于 -12.0 至 12.0 dB 之间",
            Self::InvalidAttackRelease => "动态包络时间常数必须为有限值且位于 0.1 至 500.0 ms 之间",
            Self::BufferLengthMismatch => "左右声道音频缓冲区长度不一致",
            Self::NonFiniteInput => "输入音频样本包含非有限浮点值",
        };
        f.write_str(msg)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ExciterMode {
    WarmEven,
    AirOdd,
    #[default]
    HybridDual,
    FullWaveRect,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExciterParams {
    pub sample_rate_hz: f32,
    pub crossover_hz: f32,
    pub crossover_q: f32,
    pub drive_db: f32,
    pub harmonic_balance: f32,
    pub mix: f32,
    pub output_trim_db: f32,
    pub post_highpass_hz: f32,
    pub post_lowpass_hz: f32,
    pub air_tilt_db: f32,
    pub dynamic_attack_ms: f32,
    pub dynamic_release_ms: f32,
    pub mode: ExciterMode,
    pub dynamic_gate_enabled: bool,
    pub bypass: bool,
    pub oversample_2x: bool,
    pub phase_invert_wet: bool,
}

impl Default for ExciterParams {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            crossover_hz: DEFAULT_CROSSOVER_HZ,
            crossover_q: DEFAULT_Q,
            drive_db: DEFAULT_DRIVE_DB,
            harmonic_balance: DEFAULT_BALANCE,
            mix: DEFAULT_MIX,
            output_trim_db: 0.0,
            post_highpass_hz: DEFAULT_POST_HP_HZ,
            post_lowpass_hz: DEFAULT_POST_LP_HZ,
            air_tilt_db: DEFAULT_TILT_DB,
            dynamic_attack_ms: DEFAULT_ATTACK_MS,
            dynamic_release_ms: DEFAULT_RELEASE_MS,
            mode: ExciterMode::HybridDual,
            dynamic_gate_enabled: true,
            bypass: false,
            oversample_2x: true,
            phase_invert_wet: false,
        }
    }
}

impl ExciterParams {
    pub fn validate(&self) -> Result<(), ExciterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ExciterError::InvalidSampleRate);
        }
        let max_freq = self.sample_rate_hz * 0.45;
        let max_lp_freq = self.sample_rate_hz * 0.48;
        if !self.crossover_hz.is_finite()
            || self.crossover_hz < MIN_CROSSOVER_HZ
            || self.crossover_hz > max_freq
        {
            return Err(ExciterError::InvalidFrequency);
        }
        if !self.post_highpass_hz.is_finite()
            || self.post_highpass_hz < MIN_POST_HP_HZ
            || self.post_highpass_hz > max_freq
        {
            return Err(ExciterError::InvalidFrequency);
        }
        if !self.post_lowpass_hz.is_finite()
            || self.post_lowpass_hz < MIN_POST_LP_HZ.min(max_lp_freq)
            || self.post_lowpass_hz > max_lp_freq
            || self.post_lowpass_hz <= self.post_highpass_hz
        {
            return Err(ExciterError::InvalidFrequency);
        }
        if !self.crossover_q.is_finite() || self.crossover_q < MIN_Q || self.crossover_q > MAX_Q {
            return Err(ExciterError::InvalidQ);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(ExciterError::InvalidDrive);
        }
        if !self.harmonic_balance.is_finite()
            || self.harmonic_balance < 0.0
            || self.harmonic_balance > 1.0
        {
            return Err(ExciterError::InvalidHarmonicBalance);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(ExciterError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(ExciterError::InvalidOutputTrim);
        }
        if !self.air_tilt_db.is_finite()
            || self.air_tilt_db < MIN_TILT_DB
            || self.air_tilt_db > MAX_TILT_DB
        {
            return Err(ExciterError::InvalidTilt);
        }
        if !self.dynamic_attack_ms.is_finite()
            || self.dynamic_attack_ms < MIN_TIME_MS
            || self.dynamic_attack_ms > MAX_TIME_MS
            || !self.dynamic_release_ms.is_finite()
            || self.dynamic_release_ms < MIN_TIME_MS
            || self.dynamic_release_ms > MAX_TIME_MS
        {
            return Err(ExciterError::InvalidAttackRelease);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ExciterTelemetry {
    pub input_peak: f32,
    pub excited_peak: f32,
    pub output_peak: f32,
    pub harmonic_rms_sum: f64,
    pub sample_count: u64,
    pub dynamic_activity: f32,
    pub non_finite_guarded: u64,
}

impl ExciterTelemetry {
    pub fn harmonic_rms(&self) -> f32 {
        if self.sample_count == 0 {
            return 0.0;
        }
        let mean_sq = self.harmonic_rms_sum / (self.sample_count as f64);
        core_sqrt_f32(mean_sq as f32)
    }
}

#[inline]
pub fn flush_denormal(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

#[inline]
pub fn core_sqrt_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y
}

#[inline]
pub fn core_exp_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = x.clamp(-80.0, 80.0);
    let k_float = clamped * INV_LN_2;
    let k = floor_i32(k_float + 0.5);
    let r = clamped - (k as f32) * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let poly = 1.0 + r + 0.5 * r2 + r3 * 0.166_666_67 + r4 * 0.041_666_668 + r5 * 0.008_333_334;
    scale_pow2_f32(poly, k)
}

#[inline]
pub fn core_ln_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return -80.0;
    }
    let bits = x.to_bits();
    let exp_unbiased = ((bits >> 23) & 0xff) as i32 - 127;
    let mant_bits = (bits & 0x007f_ffff) | 0x3f80_0000;
    let m = f32::from_bits(mant_bits);
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let series = y * (1.0 + y2 * (0.333_333_34 + y2 * (0.2 + y2 * 0.142_857_15)));
    2.0 * series + (exp_unbiased as f32) * LN_2
}

#[inline]
pub fn core_pow10_f32(x: f32) -> f32 {
    core_exp_f32(x * LN_10)
}

#[inline]
pub fn core_sin_cos_f32(angle: f32) -> (f32, f32) {
    if !angle.is_finite() {
        return (0.0, 1.0);
    }
    let wraps = floor_i32(angle / TAU + 0.5) as f32;
    let mut x = angle - wraps * TAU;
    let mut sign_cos = 1.0;
    if x > PI * 0.5 {
        x = PI - x;
        sign_cos = -1.0;
    } else if x < -PI * 0.5 {
        x = -PI - x;
        sign_cos = -1.0;
    }
    let x2 = x * x;
    let sin_val = x
        * (1.0
            + x2 * (-0.166_666_67
                + x2 * (0.008_333_334 + x2 * (-0.000_198_412_7 + x2 * 0.000_002_755_731_9))));
    let cos_val = sign_cos
        * (1.0
            + x2 * (-0.5 + x2 * (0.041_666_668 - x2 * (0.001_388_888_9 - x2 * 0.000_024_801_587))));
    (sin_val, cos_val)
}

#[inline]
pub fn core_tanh_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let xc = x.clamp(-10.0, 10.0);
    if xc.abs() < 3.0 {
        let x2 = xc * xc;
        let num = xc * (945.0 + x2 * (105.0 + x2));
        let den = 945.0 + x2 * (420.0 + x2 * 15.0);
        num / den
    } else {
        let e = core_exp_f32(-2.0 * xc.abs());
        let mag = (1.0 - e) / (1.0 + e);
        mag.copysign(xc)
    }
}

#[inline]
pub fn db_to_lin(db: f32) -> f32 {
    if !db.is_finite() {
        return 1.0;
    }
    core_pow10_f32(db * 0.05)
}

#[inline]
pub fn lin_to_db(lin: f32) -> f32 {
    let safe = lin.abs().max(EPSILON_FLOOR);
    20.0 * core_ln_f32(safe) / LN_10
}

#[inline]
fn floor_i32(x: f32) -> i32 {
    let t = x as i32;
    if (t as f32) > x { t - 1 } else { t }
}

#[inline]
fn scale_pow2_f32(val: f32, exp: i32) -> f32 {
    let clamped_exp = exp.clamp(-126, 126);
    let factor_bits = ((clamped_exp + 127) as u32) << 23;
    val * f32::from_bits(factor_bits)
}

#[derive(Clone, Copy, Debug, Default)]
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
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_highpass(&mut self, sample_rate_hz: f32, freq_hz: f32, q: f32) {
        let w0 = TAU * (freq_hz / sample_rate_hz).clamp(0.000_1, 0.48);
        let (sin_w0, cos_w0) = core_sin_cos_f32(w0);
        let alpha = sin_w0 / (2.0 * q.max(MIN_Q));
        let inv_a0 = 1.0 / (1.0 + alpha);
        let half = (1.0 + cos_w0) * 0.5;
        self.b0 = half * inv_a0;
        self.b1 = -(1.0 + cos_w0) * inv_a0;
        self.b2 = half * inv_a0;
        self.a1 = -2.0 * cos_w0 * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_lowpass(&mut self, sample_rate_hz: f32, freq_hz: f32, q: f32) {
        let w0 = TAU * (freq_hz / sample_rate_hz).clamp(0.000_1, 0.48);
        let (sin_w0, cos_w0) = core_sin_cos_f32(w0);
        let alpha = sin_w0 / (2.0 * q.max(MIN_Q));
        let inv_a0 = 1.0 / (1.0 + alpha);
        let half = (1.0 - cos_w0) * 0.5;
        self.b0 = half * inv_a0;
        self.b1 = (1.0 - cos_w0) * inv_a0;
        self.b2 = half * inv_a0;
        self.a1 = -2.0 * cos_w0 * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_high_shelf(&mut self, sample_rate_hz: f32, freq_hz: f32, gain_db: f32) {
        let a = core_pow10_f32(gain_db * 0.025);
        let w0 = TAU * (freq_hz / sample_rate_hz).clamp(0.000_1, 0.48);
        let (sin_w0, cos_w0) = core_sin_cos_f32(w0);
        let sqrt_a = core_sqrt_f32(a);
        let alpha = sin_w0 * 0.5 * core_sqrt_f32(2.0);
        let two_sqrt_a_alpha = 2.0 * sqrt_a * alpha;
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0.max(EPSILON_FLOOR);
        self.b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha) * inv_a0;
        self.b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0) * inv_a0;
        self.b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0;
        self.a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0) * inv_a0;
        self.a2 = ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0;
    }

    #[inline]
    fn process_sample(&mut self, input: f32) -> f32 {
        let out = self.b0 * input + self.z1;
        self.z1 = flush_denormal(self.b1 * input - self.a1 * out + self.z2);
        self.z2 = flush_denormal(self.b2 * input - self.a2 * out);
        flush_denormal(out)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct DcBlocker {
    prev_x: f32,
    prev_y: f32,
}

impl DcBlocker {
    fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_y = 0.0;
    }

    #[inline]
    fn process_sample(&mut self, input: f32) -> f32 {
        let y = input - self.prev_x + DC_BLOCK_POLE * self.prev_y;
        self.prev_x = flush_denormal(input);
        self.prev_y = flush_denormal(y);
        self.prev_y
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct OnePoleSmoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl OnePoleSmoother {
    fn new(initial: f32, sample_rate_hz: f32, time_ms: f32) -> Self {
        let mut s = Self {
            current: initial,
            target: initial,
            coeff: 0.0,
        };
        s.set_time(sample_rate_hz, time_ms);
        s
    }

    fn set_time(&mut self, sample_rate_hz: f32, time_ms: f32) {
        let tau_sec = (time_ms * 0.001).max(0.000_05);
        self.coeff = core_exp_f32(-1.0 / (sample_rate_hz * tau_sec));
    }

    fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    fn snap(&mut self, value: f32) {
        self.current = value;
        self.target = value;
    }

    #[inline]
    fn next(&mut self) -> f32 {
        self.current = flush_denormal(self.target + self.coeff * (self.current - self.target));
        self.current
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct EnvelopeFollower {
    env: f32,
    attack_coeff: f32,
    release_coeff: f32,
}

impl EnvelopeFollower {
    fn reset(&mut self) {
        self.env = 0.0;
    }

    fn set_times(&mut self, sample_rate_hz: f32, attack_ms: f32, release_ms: f32) {
        let att_sec = (attack_ms * 0.001).max(0.000_1);
        let rel_sec = (release_ms * 0.001).max(0.000_1);
        self.attack_coeff = core_exp_f32(-1.0 / (sample_rate_hz * att_sec));
        self.release_coeff = core_exp_f32(-1.0 / (sample_rate_hz * rel_sec));
    }

    #[inline]
    fn process_sample(&mut self, input: f32) -> f32 {
        let rect = input.abs();
        let coeff = if rect > self.env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env = flush_denormal(rect + coeff * (self.env - rect));
        self.env
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct ExciterChannelState {
    pre_hp: BiquadFilter,
    post_hp: BiquadFilter,
    post_lp: BiquadFilter,
    air_shelf: BiquadFilter,
    os_lp_up: BiquadFilter,
    os_lp_down: BiquadFilter,
    dc_blocker: DcBlocker,
    envelope: EnvelopeFollower,
    prev_hp_sample: f32,
}

impl ExciterChannelState {
    fn reset(&mut self) {
        self.pre_hp.reset();
        self.post_hp.reset();
        self.post_lp.reset();
        self.air_shelf.reset();
        self.os_lp_up.reset();
        self.os_lp_down.reset();
        self.dc_blocker.reset();
        self.envelope.reset();
        self.prev_hp_sample = 0.0;
    }

    fn configure(&mut self, params: &ExciterParams) {
        let sr = params.sample_rate_hz;
        self.pre_hp
            .set_highpass(sr, params.crossover_hz, params.crossover_q);
        self.post_hp
            .set_highpass(sr, params.post_highpass_hz, DEFAULT_Q);
        self.post_lp
            .set_lowpass(sr, params.post_lowpass_hz, DEFAULT_Q);
        self.air_shelf
            .set_high_shelf(sr, params.crossover_hz.max(4_000.0), params.air_tilt_db);
        let os_sr = sr * 2.0;
        let os_cutoff = (sr * 0.44).clamp(1_000.0, os_sr * 0.44);
        self.os_lp_up.set_lowpass(os_sr, os_cutoff, DEFAULT_Q);
        self.os_lp_down.set_lowpass(os_sr, os_cutoff, DEFAULT_Q);
        self.envelope
            .set_times(sr, params.dynamic_attack_ms, params.dynamic_release_ms);
    }

    #[inline]
    fn shape_nonlinear(x: f32, mode: ExciterMode, drive: f32, balance: f32) -> f32 {
        let driven = x * drive;
        match mode {
            ExciterMode::WarmEven => {
                let bias = 0.35;
                core_tanh_f32(driven + bias) - core_tanh_f32(bias)
            }
            ExciterMode::AirOdd => {
                let t = core_tanh_f32(driven);
                let cubic = (driven - (driven * driven * driven) * 0.14).clamp(-1.2, 1.2);
                0.7 * t + 0.3 * cubic
            }
            ExciterMode::HybridDual => {
                let bias = 0.30;
                let even = core_tanh_f32(driven + bias) - core_tanh_f32(bias);
                let odd = core_tanh_f32(driven);
                even * (1.0 - balance) + odd * balance
            }
            ExciterMode::FullWaveRect => {
                let rect = driven.abs();
                core_tanh_f32(rect * 1.15)
            }
        }
    }

    #[inline]
    fn process_sample(
        &mut self,
        input: f32,
        params: &ExciterParams,
        drive_lin: f32,
        mix: f32,
        output_trim_lin: f32,
    ) -> (f32, f32, f32) {
        let hp = self.pre_hp.process_sample(input);
        let env = self.envelope.process_sample(hp);
        let dyn_gain = if params.dynamic_gate_enabled {
            let normalized = (env / 0.04).clamp(0.0, 1.0);
            normalized * (2.0 - normalized)
        } else {
            1.0
        };

        let shaped = if params.oversample_2x {
            let mid = 0.5 * (self.prev_hp_sample + hp);
            self.prev_hp_sample = hp;
            let u0 = self.os_lp_up.process_sample(mid);
            let s0 = Self::shape_nonlinear(u0, params.mode, drive_lin, params.harmonic_balance);
            let d0 = self.os_lp_down.process_sample(s0);
            let u1 = self.os_lp_up.process_sample(hp);
            let s1 = Self::shape_nonlinear(u1, params.mode, drive_lin, params.harmonic_balance);
            let d1 = self.os_lp_down.process_sample(s1);
            0.5 * (d0 + d1)
        } else {
            self.prev_hp_sample = hp;
            Self::shape_nonlinear(hp, params.mode, drive_lin, params.harmonic_balance)
        };

        let dc_clean = self.dc_blocker.process_sample(shaped);
        let band_hp = self.post_hp.process_sample(dc_clean);
        let band_lp = self.post_lp.process_sample(band_hp);
        let tilted = self.air_shelf.process_sample(band_lp);
        let phase_sign = if params.phase_invert_wet { -1.0 } else { 1.0 };
        let wet = flush_denormal(tilted * dyn_gain * phase_sign);
        let mixed = (input + wet * mix) * output_trim_lin;
        (flush_denormal(mixed), wet, dyn_gain)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AuralHarmonicExciter {
    params: ExciterParams,
    channels: [ExciterChannelState; 2],
    drive_smoother: OnePoleSmoother,
    mix_smoother: OnePoleSmoother,
    trim_smoother: OnePoleSmoother,
    telemetry: ExciterTelemetry,
}

impl AuralHarmonicExciter {
    pub fn new(params: ExciterParams) -> Result<Self, ExciterError> {
        params.validate()?;
        let mut left = ExciterChannelState::default();
        let mut right = ExciterChannelState::default();
        left.configure(&params);
        right.configure(&params);
        let drive_lin = db_to_lin(params.drive_db);
        let trim_lin = db_to_lin(params.output_trim_db);
        Ok(Self {
            drive_smoother: OnePoleSmoother::new(drive_lin, params.sample_rate_hz, 8.0),
            mix_smoother: OnePoleSmoother::new(params.mix, params.sample_rate_hz, 8.0),
            trim_smoother: OnePoleSmoother::new(trim_lin, params.sample_rate_hz, 8.0),
            channels: [left, right],
            params,
            telemetry: ExciterTelemetry::default(),
        })
    }

    pub fn update_params(&mut self, params: ExciterParams) -> Result<(), ExciterError> {
        params.validate()?;
        self.channels[0].configure(&params);
        self.channels[1].configure(&params);
        self.drive_smoother.set_time(params.sample_rate_hz, 8.0);
        self.mix_smoother.set_time(params.sample_rate_hz, 8.0);
        self.trim_smoother.set_time(params.sample_rate_hz, 8.0);
        self.drive_smoother.set_target(db_to_lin(params.drive_db));
        self.mix_smoother.set_target(params.mix);
        self.trim_smoother
            .set_target(db_to_lin(params.output_trim_db));
        self.params = params;
        Ok(())
    }

    pub fn snap_smoothers(&mut self) {
        self.drive_smoother.snap(db_to_lin(self.params.drive_db));
        self.mix_smoother.snap(self.params.mix);
        self.trim_smoother
            .snap(db_to_lin(self.params.output_trim_db));
    }

    pub fn params(&self) -> ExciterParams {
        self.params
    }

    pub fn telemetry(&self) -> ExciterTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.channels[0].reset();
        self.channels[1].reset();
        self.snap_smoothers();
        self.telemetry = ExciterTelemetry::default();
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = ExciterTelemetry::default();
    }

    pub fn latency_samples(&self) -> usize {
        if self.params.oversample_2x { 1 } else { 0 }
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let drive_lin = self.drive_smoother.next();
        let mix = self.mix_smoother.next();
        let trim_lin = self.trim_smoother.next();
        let safe_in = if input.is_finite() {
            input
        } else {
            self.telemetry.non_finite_guarded = self.telemetry.non_finite_guarded.saturating_add(1);
            0.0
        };
        if self.params.bypass {
            let out = flush_denormal(safe_in);
            self.update_telemetry(safe_in, 0.0, out, 0.0);
            return out;
        }
        let (out, wet, activity) =
            self.channels[0].process_sample(safe_in, &self.params, drive_lin, mix, trim_lin);
        self.update_telemetry(safe_in, wet, out, activity);
        out
    }

    pub fn process_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let drive_lin = self.drive_smoother.next();
        let mix = self.mix_smoother.next();
        let trim_lin = self.trim_smoother.next();
        let safe_l = if left.is_finite() {
            left
        } else {
            self.telemetry.non_finite_guarded = self.telemetry.non_finite_guarded.saturating_add(1);
            0.0
        };
        let safe_r = if right.is_finite() {
            right
        } else {
            self.telemetry.non_finite_guarded = self.telemetry.non_finite_guarded.saturating_add(1);
            0.0
        };
        if self.params.bypass {
            let out_l = flush_denormal(safe_l);
            let out_r = flush_denormal(safe_r);
            let in_pk = safe_l.abs().max(safe_r.abs());
            let out_pk = out_l.abs().max(out_r.abs());
            self.update_telemetry(in_pk, 0.0, out_pk, 0.0);
            return (out_l, out_r);
        }
        let (out_l, wet_l, act_l) =
            self.channels[0].process_sample(safe_l, &self.params, drive_lin, mix, trim_lin);
        let (out_r, wet_r, act_r) =
            self.channels[1].process_sample(safe_r, &self.params, drive_lin, mix, trim_lin);
        let in_pk = safe_l.abs().max(safe_r.abs());
        let wet_pk = wet_l.abs().max(wet_r.abs());
        let out_pk = out_l.abs().max(out_r.abs());
        self.update_telemetry(in_pk, wet_pk, out_pk, act_l.max(act_r));
        (out_l, out_r)
    }

    pub fn process_block_mono(&mut self, samples: &mut [f32]) {
        for s in samples.iter_mut() {
            *s = self.process_sample_mono(*s);
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), ExciterError> {
        if left.len() != right.len() {
            return Err(ExciterError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_stereo(*l, *r);
            *l = ol;
            *r = or;
        }
        Ok(())
    }

    #[inline]
    fn update_telemetry(&mut self, input_abs: f32, wet_abs: f32, output_abs: f32, activity: f32) {
        let in_pk = input_abs.abs();
        let w_pk = wet_abs.abs();
        let out_pk = output_abs.abs();
        if in_pk > self.telemetry.input_peak {
            self.telemetry.input_peak = in_pk;
        }
        if w_pk > self.telemetry.excited_peak {
            self.telemetry.excited_peak = w_pk;
        }
        if out_pk > self.telemetry.output_peak {
            self.telemetry.output_peak = out_pk;
        }
        let wf = w_pk as f64;
        self.telemetry.harmonic_rms_sum += wf * wf;
        self.telemetry.sample_count = self.telemetry.sample_count.saturating_add(1);
        self.telemetry.dynamic_activity = activity;
    }
}

#[cfg(test)]
mod tests;
