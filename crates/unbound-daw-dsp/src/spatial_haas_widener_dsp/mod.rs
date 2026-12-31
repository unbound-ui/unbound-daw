#[cfg(test)]
mod tests;

use core::error::Error;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 192_000.0;
const MIN_DELAY_MS: f64 = 0.0;
const MAX_DELAY_MS: f64 = 40.0;
const DEFAULT_DELAY_MS: f64 = 12.0;
const MIN_WIDTH: f64 = 0.0;
const MAX_WIDTH: f64 = 2.0;
const DEFAULT_WIDTH: f64 = 1.0;
const MIN_MIX: f64 = 0.0;
const MAX_MIX: f64 = 1.0;
const DEFAULT_MIX: f64 = 1.0;
const MIN_TRIM_DB: f64 = -12.0;
const MAX_TRIM_DB: f64 = 12.0;
const MIN_MONO_BASS_HZ: f64 = 20.0;
const MAX_MONO_BASS_HZ: f64 = 500.0;
const DEFAULT_MONO_BASS_HZ: f64 = 120.0;
const MIN_LPF_HZ: f64 = 500.0;
const MAX_LPF_HZ: f64 = 20_000.0;
const DEFAULT_LPF_HZ: f64 = 16_000.0;
const DEFAULT_SMOOTH_MS: f64 = 5.0;
const TELEMETRY_SMOOTH_MS: f64 = 50.0;
const DELAY_CAPACITY: usize = 8_192;
const DELAY_MASK: usize = DELAY_CAPACITY - 1;
const FTZ_THRESHOLD_F32: f32 = 1e-20;
const SAFETY_CEILING_F32: f32 = 7.943_282;
const TWO_PI: f64 = 6.283_185_307_179_586;
const LN_10_OVER_20: f64 = 0.115_129_254_649_702_29;
const EPS_CORR: f64 = 1e-12;

pub fn min_sample_rate_hz() -> f64 {
    MIN_SAMPLE_RATE_HZ
}

pub fn max_sample_rate_hz() -> f64 {
    MAX_SAMPLE_RATE_HZ
}

pub fn max_delay_ms() -> f64 {
    MAX_DELAY_MS
}

pub fn max_delay_capacity() -> usize {
    DELAY_CAPACITY
}

pub fn min_width() -> f64 {
    MIN_WIDTH
}

pub fn max_width() -> f64 {
    MAX_WIDTH
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HaasWidenerError {
    InvalidSampleRate,
    InvalidDelayMs,
    InvalidWidth,
    InvalidMix,
    InvalidTrimDb,
    InvalidMonoCutoffHz,
    InvalidLpfCutoffHz,
    BufferLengthMismatch,
}

impl HaasWidenerError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限值且位于 8000 Hz 至 192000 Hz 之间",
            Self::InvalidDelayMs => "哈斯延迟时间无效：必须为有限值且位于 0 ms 至 40 ms 之间",
            Self::InvalidWidth => "立体声宽度参数无效：必须为有限值且位于 0.0 至 2.0 之间",
            Self::InvalidMix => "干湿比参数无效：必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidTrimDb => "延迟声道补偿增益无效：必须为有限值且位于 -12 dB 至 12 dB 之间",
            Self::InvalidMonoCutoffHz => {
                "低频单声道分频频率无效：必须为有限值、位于 20 Hz 至 500 Hz 且低于奈奎斯特频率"
            }
            Self::InvalidLpfCutoffHz => {
                "延迟支路低通频率无效：必须为有限值、位于 500 Hz 至 20000 Hz 且低于奈奎斯特频率"
            }
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for HaasWidenerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for HaasWidenerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HaasDelayedSide {
    Right,
    Left,
    Dual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HaasPolarity {
    Normal,
    InvertDelayed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HaasMode {
    Direct,
    MidSideSafe,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HaasWidenerConfig {
    pub sample_rate_hz: f64,
    pub delay_ms: f64,
    pub width: f64,
    pub mix: f64,
    pub delayed_side: HaasDelayedSide,
    pub delayed_trim_db: f64,
    pub mono_bass_cutoff_hz: f64,
    pub mono_bass_enabled: bool,
    pub delayed_lpf_cutoff_hz: f64,
    pub polarity: HaasPolarity,
    pub mode: HaasMode,
}

impl HaasWidenerConfig {
    pub fn default_for_sample_rate(sample_rate_hz: f64) -> Self {
        let nyquist = if sample_rate_hz.is_finite() && sample_rate_hz > 0.0 {
            sample_rate_hz * 0.45
        } else {
            DEFAULT_LPF_HZ
        };
        let lpf = if DEFAULT_LPF_HZ < nyquist {
            DEFAULT_LPF_HZ
        } else {
            nyquist.clamp(MIN_LPF_HZ, MAX_LPF_HZ)
        };
        Self {
            sample_rate_hz,
            delay_ms: DEFAULT_DELAY_MS,
            width: DEFAULT_WIDTH,
            mix: DEFAULT_MIX,
            delayed_side: HaasDelayedSide::Right,
            delayed_trim_db: 0.0,
            mono_bass_cutoff_hz: DEFAULT_MONO_BASS_HZ,
            mono_bass_enabled: true,
            delayed_lpf_cutoff_hz: lpf,
            polarity: HaasPolarity::Normal,
            mode: HaasMode::MidSideSafe,
        }
    }

    pub fn validate(&self) -> Result<(), HaasWidenerError> {
        if !self.sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz)
        {
            return Err(HaasWidenerError::InvalidSampleRate);
        }
        if !self.delay_ms.is_finite() || !(MIN_DELAY_MS..=MAX_DELAY_MS).contains(&self.delay_ms) {
            return Err(HaasWidenerError::InvalidDelayMs);
        }
        if !self.width.is_finite() || !(MIN_WIDTH..=MAX_WIDTH).contains(&self.width) {
            return Err(HaasWidenerError::InvalidWidth);
        }
        if !self.mix.is_finite() || !(MIN_MIX..=MAX_MIX).contains(&self.mix) {
            return Err(HaasWidenerError::InvalidMix);
        }
        if !self.delayed_trim_db.is_finite()
            || !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&self.delayed_trim_db)
        {
            return Err(HaasWidenerError::InvalidTrimDb);
        }
        let nyquist = self.sample_rate_hz * 0.5;
        if !self.mono_bass_cutoff_hz.is_finite()
            || !(MIN_MONO_BASS_HZ..=MAX_MONO_BASS_HZ).contains(&self.mono_bass_cutoff_hz)
            || self.mono_bass_cutoff_hz >= nyquist
        {
            return Err(HaasWidenerError::InvalidMonoCutoffHz);
        }
        if !self.delayed_lpf_cutoff_hz.is_finite()
            || !(MIN_LPF_HZ..=MAX_LPF_HZ).contains(&self.delayed_lpf_cutoff_hz)
            || self.delayed_lpf_cutoff_hz >= nyquist
        {
            return Err(HaasWidenerError::InvalidLpfCutoffHz);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HaasWidenerTelemetry {
    pub correlation: f32,
    pub input_rms_l: f32,
    pub input_rms_r: f32,
    pub output_rms_l: f32,
    pub output_rms_r: f32,
    pub mid_rms: f32,
    pub side_rms: f32,
    pub peak_l: f32,
    pub peak_r: f32,
    pub effective_delay_samples: f64,
    pub mono_collapse_warning: bool,
    pub non_finite_sanitized_count: u64,
    pub processed_frames: u64,
}

#[derive(Clone, Copy)]
struct FixedDelayLine {
    buf: [f32; DELAY_CAPACITY],
    write_idx: usize,
}

impl FixedDelayLine {
    fn new() -> Self {
        Self {
            buf: [0.0; DELAY_CAPACITY],
            write_idx: 0,
        }
    }

    fn reset(&mut self) {
        self.buf = [0.0; DELAY_CAPACITY];
        self.write_idx = 0;
    }

    fn push(&mut self, sample: f32) {
        self.buf[self.write_idx] = sample;
        self.write_idx = (self.write_idx + 1) & DELAY_MASK;
    }

    fn read_lagrange4(&self, delay_samples: f64) -> f32 {
        let max_delay = (DELAY_CAPACITY - 4) as f64;
        let clamped = delay_samples.clamp(0.0, max_delay);
        let int_part = floor_nonneg_usize(clamped);
        let frac = clamped - int_part as f64;
        if frac < 1e-9 && int_part == 0 {
            let latest = (self.write_idx.wrapping_sub(1)) & DELAY_MASK;
            return self.buf[latest];
        }
        let base = self.write_idx.wrapping_sub(1 + int_part);
        let y_m1 = self.buf[base.wrapping_add(1) & DELAY_MASK] as f64;
        let y0 = self.buf[base & DELAY_MASK] as f64;
        let y1 = self.buf[base.wrapping_sub(1) & DELAY_MASK] as f64;
        let y2 = self.buf[base.wrapping_sub(2) & DELAY_MASK] as f64;
        let c0 = (frac * (frac - 1.0) * (frac - 2.0)) * (-1.0 / 6.0);
        let c1 = ((frac + 1.0) * (frac - 1.0) * (frac - 2.0)) * 0.5;
        let c2 = ((frac + 1.0) * frac * (frac - 2.0)) * (-0.5);
        let c3 = ((frac + 1.0) * frac * (frac - 1.0)) * (1.0 / 6.0);
        flush_denormal_f32((c0 * y_m1 + c1 * y0 + c2 * y1 + c3 * y2) as f32)
    }
}

#[derive(Clone, Copy)]
struct OnePoleState {
    z1: f64,
}

impl OnePoleState {
    fn new() -> Self {
        Self { z1: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
    }

    fn process_lp(&mut self, input: f64, alpha: f64) -> f64 {
        self.z1 += alpha * (input - self.z1);
        if self.z1.abs() < 1e-20 {
            self.z1 = 0.0;
        }
        self.z1
    }
}

#[derive(Clone, Copy)]
struct ParamSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl ParamSmoother {
    fn new(initial: f64, sample_rate_hz: f64, tau_ms: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: smoothing_coeff(sample_rate_hz, tau_ms),
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    fn set_tau(&mut self, sample_rate_hz: f64, tau_ms: f64) {
        self.coeff = smoothing_coeff(sample_rate_hz, tau_ms);
    }

    fn next(&mut self) -> f64 {
        self.current += self.coeff * (self.target - self.current);
        if (self.target - self.current).abs() < 1e-12 {
            self.current = self.target;
        }
        self.current
    }
}

pub struct HaasWidenerProcessor {
    config: HaasWidenerConfig,
    delay_l: FixedDelayLine,
    delay_r: FixedDelayLine,
    bass_lp_l: OnePoleState,
    bass_lp_r: OnePoleState,
    damp_lp_l: OnePoleState,
    damp_lp_r: OnePoleState,
    delay_samples_sm: ParamSmoother,
    width_sm: ParamSmoother,
    mix_sm: ParamSmoother,
    trim_lin_sm: ParamSmoother,
    bass_alpha_sm: ParamSmoother,
    damp_alpha_sm: ParamSmoother,
    telem_coeff: f64,
    acc_in_l2: f64,
    acc_in_r2: f64,
    acc_out_l2: f64,
    acc_out_r2: f64,
    acc_lr: f64,
    acc_mid2: f64,
    acc_side2: f64,
    telemetry: HaasWidenerTelemetry,
}

impl HaasWidenerProcessor {
    pub fn new(config: HaasWidenerConfig) -> Result<Self, HaasWidenerError> {
        config.validate()?;
        let delay_samples = ms_to_samples(config.delay_ms, config.sample_rate_hz);
        let trim_lin = db_to_linear(config.delayed_trim_db);
        let bass_alpha = one_pole_alpha(config.mono_bass_cutoff_hz, config.sample_rate_hz);
        let damp_alpha = one_pole_alpha(config.delayed_lpf_cutoff_hz, config.sample_rate_hz);
        let telem_coeff = smoothing_coeff(config.sample_rate_hz, TELEMETRY_SMOOTH_MS);
        let mut telemetry = HaasWidenerTelemetry::default();
        telemetry.effective_delay_samples = delay_samples;
        Ok(Self {
            config,
            delay_l: FixedDelayLine::new(),
            delay_r: FixedDelayLine::new(),
            bass_lp_l: OnePoleState::new(),
            bass_lp_r: OnePoleState::new(),
            damp_lp_l: OnePoleState::new(),
            damp_lp_r: OnePoleState::new(),
            delay_samples_sm: ParamSmoother::new(
                delay_samples,
                config.sample_rate_hz,
                DEFAULT_SMOOTH_MS,
            ),
            width_sm: ParamSmoother::new(config.width, config.sample_rate_hz, DEFAULT_SMOOTH_MS),
            mix_sm: ParamSmoother::new(config.mix, config.sample_rate_hz, DEFAULT_SMOOTH_MS),
            trim_lin_sm: ParamSmoother::new(trim_lin, config.sample_rate_hz, DEFAULT_SMOOTH_MS),
            bass_alpha_sm: ParamSmoother::new(bass_alpha, config.sample_rate_hz, DEFAULT_SMOOTH_MS),
            damp_alpha_sm: ParamSmoother::new(damp_alpha, config.sample_rate_hz, DEFAULT_SMOOTH_MS),
            telem_coeff,
            acc_in_l2: 0.0,
            acc_in_r2: 0.0,
            acc_out_l2: 0.0,
            acc_out_r2: 0.0,
            acc_lr: 0.0,
            acc_mid2: 0.0,
            acc_side2: 0.0,
            telemetry,
        })
    }

    pub fn config(&self) -> HaasWidenerConfig {
        self.config
    }

    pub fn set_config(&mut self, config: HaasWidenerConfig) -> Result<(), HaasWidenerError> {
        config.validate()?;
        let sr_changed = (config.sample_rate_hz - self.config.sample_rate_hz).abs() > 1e-6;
        self.config = config;
        let delay_samples = ms_to_samples(config.delay_ms, config.sample_rate_hz);
        let trim_lin = db_to_linear(config.delayed_trim_db);
        let bass_alpha = one_pole_alpha(config.mono_bass_cutoff_hz, config.sample_rate_hz);
        let damp_alpha = one_pole_alpha(config.delayed_lpf_cutoff_hz, config.sample_rate_hz);
        if sr_changed {
            self.delay_l.reset();
            self.delay_r.reset();
            self.bass_lp_l.reset();
            self.bass_lp_r.reset();
            self.damp_lp_l.reset();
            self.damp_lp_r.reset();
            self.delay_samples_sm
                .set_tau(config.sample_rate_hz, DEFAULT_SMOOTH_MS);
            self.width_sm
                .set_tau(config.sample_rate_hz, DEFAULT_SMOOTH_MS);
            self.mix_sm
                .set_tau(config.sample_rate_hz, DEFAULT_SMOOTH_MS);
            self.trim_lin_sm
                .set_tau(config.sample_rate_hz, DEFAULT_SMOOTH_MS);
            self.bass_alpha_sm
                .set_tau(config.sample_rate_hz, DEFAULT_SMOOTH_MS);
            self.damp_alpha_sm
                .set_tau(config.sample_rate_hz, DEFAULT_SMOOTH_MS);
            self.delay_samples_sm.snap(delay_samples);
            self.width_sm.snap(config.width);
            self.mix_sm.snap(config.mix);
            self.trim_lin_sm.snap(trim_lin);
            self.bass_alpha_sm.snap(bass_alpha);
            self.damp_alpha_sm.snap(damp_alpha);
            self.telem_coeff = smoothing_coeff(config.sample_rate_hz, TELEMETRY_SMOOTH_MS);
        } else {
            self.delay_samples_sm.set_target(delay_samples);
            self.width_sm.set_target(config.width);
            self.mix_sm.set_target(config.mix);
            self.trim_lin_sm.set_target(trim_lin);
            self.bass_alpha_sm.set_target(bass_alpha);
            self.damp_alpha_sm.set_target(damp_alpha);
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.delay_l.reset();
        self.delay_r.reset();
        self.bass_lp_l.reset();
        self.bass_lp_r.reset();
        self.damp_lp_l.reset();
        self.damp_lp_r.reset();
        let delay_samples = ms_to_samples(self.config.delay_ms, self.config.sample_rate_hz);
        self.delay_samples_sm.snap(delay_samples);
        self.width_sm.snap(self.config.width);
        self.mix_sm.snap(self.config.mix);
        self.trim_lin_sm
            .snap(db_to_linear(self.config.delayed_trim_db));
        self.bass_alpha_sm.snap(one_pole_alpha(
            self.config.mono_bass_cutoff_hz,
            self.config.sample_rate_hz,
        ));
        self.damp_alpha_sm.snap(one_pole_alpha(
            self.config.delayed_lpf_cutoff_hz,
            self.config.sample_rate_hz,
        ));
        self.acc_in_l2 = 0.0;
        self.acc_in_r2 = 0.0;
        self.acc_out_l2 = 0.0;
        self.acc_out_r2 = 0.0;
        self.acc_lr = 0.0;
        self.acc_mid2 = 0.0;
        self.acc_side2 = 0.0;
        self.telemetry = HaasWidenerTelemetry {
            effective_delay_samples: delay_samples,
            ..HaasWidenerTelemetry::default()
        };
    }

    pub fn telemetry(&self) -> HaasWidenerTelemetry {
        self.telemetry
    }

    pub fn effective_delay_samples(&self) -> f64 {
        self.delay_samples_sm.current
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = self.sanitize_input(left) as f64;
        let in_r = self.sanitize_input(right) as f64;

        let delay_samples = self.delay_samples_sm.next();
        let width = self.width_sm.next();
        let mix = self.mix_sm.next();
        let trim_lin = self.trim_lin_sm.next();
        let bass_alpha = self.bass_alpha_sm.next();
        let damp_alpha = self.damp_alpha_sm.next();
        let pol_sign = match self.config.polarity {
            HaasPolarity::Normal => 1.0,
            HaasPolarity::InvertDelayed => -1.0,
        };

        let (mono_low, high_l, high_r) = if self.config.mono_bass_enabled {
            let low_l = self.bass_lp_l.process_lp(in_l, bass_alpha);
            let low_r = self.bass_lp_r.process_lp(in_r, bass_alpha);
            (0.5 * (low_l + low_r), in_l - low_l, in_r - low_r)
        } else {
            (0.0, in_l, in_r)
        };

        self.delay_l.push(high_l as f32);
        self.delay_r.push(high_r as f32);

        let (haas_l, haas_r) = match self.config.delayed_side {
            HaasDelayedSide::Right => {
                let raw_r = self.delay_r.read_lagrange4(delay_samples) as f64;
                let damped_r = self.damp_lp_r.process_lp(raw_r, damp_alpha);
                (high_l, damped_r * trim_lin * pol_sign)
            }
            HaasDelayedSide::Left => {
                let raw_l = self.delay_l.read_lagrange4(delay_samples) as f64;
                let damped_l = self.damp_lp_l.process_lp(raw_l, damp_alpha);
                (damped_l * trim_lin * pol_sign, high_r)
            }
            HaasDelayedSide::Dual => {
                let raw_l = self.delay_l.read_lagrange4(delay_samples * 0.5) as f64;
                let raw_r = self.delay_r.read_lagrange4(delay_samples) as f64;
                let damped_l = self.damp_lp_l.process_lp(raw_l, damp_alpha);
                let damped_r = self.damp_lp_r.process_lp(raw_r, damp_alpha);
                (
                    damped_l * trim_lin * pol_sign,
                    damped_r * trim_lin * pol_sign,
                )
            }
        };

        let (mid_high, side_high) = match self.config.mode {
            HaasMode::Direct => (0.5 * (haas_l + haas_r), 0.5 * (haas_l - haas_r)),
            HaasMode::MidSideSafe => (0.5 * (high_l + high_r), 0.5 * (haas_l - haas_r)),
        };

        let scaled_side = side_high * width;
        let wet_l = mono_low + mid_high + scaled_side;
        let wet_r = mono_low + mid_high - scaled_side;

        let out_l = clamp_output_f32((in_l + mix * (wet_l - in_l)) as f32);
        let out_r = clamp_output_f32((in_r + mix * (wet_r - in_r)) as f32);

        self.update_telemetry(in_l, in_r, out_l as f64, out_r as f64, delay_samples);
        (out_l, out_r)
    }

    pub fn process_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), HaasWidenerError> {
        if left.len() != right.len() {
            return Err(HaasWidenerError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < left.len() {
            let (ol, or) = self.process_frame(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
            i += 1;
        }
        Ok(())
    }

    pub fn process_interleaved(&mut self, interleaved: &mut [f32]) -> Result<(), HaasWidenerError> {
        if !interleaved.len().is_multiple_of(2) {
            return Err(HaasWidenerError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < interleaved.len() {
            let (ol, or) = self.process_frame(interleaved[i], interleaved[i + 1]);
            interleaved[i] = ol;
            interleaved[i + 1] = or;
            i += 2;
        }
        Ok(())
    }

    fn sanitize_input(&mut self, sample: f32) -> f32 {
        if !sample.is_finite() {
            self.telemetry.non_finite_sanitized_count =
                self.telemetry.non_finite_sanitized_count.saturating_add(1);
            return 0.0;
        }
        flush_denormal_f32(sample)
    }

    fn update_telemetry(
        &mut self,
        in_l: f64,
        in_r: f64,
        out_l: f64,
        out_r: f64,
        delay_samples: f64,
    ) {
        let c = self.telem_coeff;
        self.acc_in_l2 += c * (in_l * in_l - self.acc_in_l2);
        self.acc_in_r2 += c * (in_r * in_r - self.acc_in_r2);
        self.acc_out_l2 += c * (out_l * out_l - self.acc_out_l2);
        self.acc_out_r2 += c * (out_r * out_r - self.acc_out_r2);
        self.acc_lr += c * (out_l * out_r - self.acc_lr);
        let mid = 0.5 * (out_l + out_r);
        let side = 0.5 * (out_l - out_r);
        self.acc_mid2 += c * (mid * mid - self.acc_mid2);
        self.acc_side2 += c * (side * side - self.acc_side2);

        let denom = sqrt_nonneg_f64(self.acc_out_l2 * self.acc_out_r2 + EPS_CORR);
        let corr = (self.acc_lr / denom).clamp(-1.0, 1.0);
        let peak_l = out_l.abs() as f32;
        let peak_r = out_r.abs() as f32;

        self.telemetry.correlation = corr as f32;
        self.telemetry.input_rms_l = sqrt_nonneg_f64(self.acc_in_l2) as f32;
        self.telemetry.input_rms_r = sqrt_nonneg_f64(self.acc_in_r2) as f32;
        self.telemetry.output_rms_l = sqrt_nonneg_f64(self.acc_out_l2) as f32;
        self.telemetry.output_rms_r = sqrt_nonneg_f64(self.acc_out_r2) as f32;
        self.telemetry.mid_rms = sqrt_nonneg_f64(self.acc_mid2) as f32;
        self.telemetry.side_rms = sqrt_nonneg_f64(self.acc_side2) as f32;
        if peak_l > self.telemetry.peak_l {
            self.telemetry.peak_l = peak_l;
        }
        if peak_r > self.telemetry.peak_r {
            self.telemetry.peak_r = peak_r;
        }
        self.telemetry.effective_delay_samples = delay_samples;
        self.telemetry.mono_collapse_warning = corr < 0.0;
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
    }
}

fn flush_denormal_f32(x: f32) -> f32 {
    if x.abs() < FTZ_THRESHOLD_F32 { 0.0 } else { x }
}

fn clamp_output_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    flush_denormal_f32(x.clamp(-SAFETY_CEILING_F32, SAFETY_CEILING_F32))
}

fn ms_to_samples(ms: f64, sample_rate_hz: f64) -> f64 {
    let raw = ms * 0.001 * sample_rate_hz;
    raw.clamp(0.0, (DELAY_CAPACITY - 4) as f64)
}

fn smoothing_coeff(sample_rate_hz: f64, tau_ms: f64) -> f64 {
    let tau_samples = (tau_ms * 0.001 * sample_rate_hz).max(1.0);
    (1.0 - exp_f64(-1.0 / tau_samples)).clamp(0.0, 1.0)
}

fn one_pole_alpha(cutoff_hz: f64, sample_rate_hz: f64) -> f64 {
    let omega = TWO_PI * cutoff_hz / sample_rate_hz;
    (1.0 - exp_f64(-omega)).clamp(0.0, 1.0)
}

fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * LN_10_OVER_20)
}

fn floor_nonneg_usize(x: f64) -> usize {
    if !x.is_finite() || x <= 0.0 {
        return 0;
    }
    x as usize
}

fn sqrt_nonneg_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut guess = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut iter = 0;
    while iter < 24 {
        let next = 0.5 * (guess + x / guess);
        if (next - guess).abs() <= 1e-15 * next {
            return next;
        }
        guess = next;
        iter += 1;
    }
    guess
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x < 0.0 { 0.0 } else { 1.0 };
    }
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return 1e304;
    }
    let mut scaled = x;
    let mut halvings: u32 = 0;
    while scaled.abs() > 0.5 && halvings < 12 {
        scaled *= 0.5;
        halvings += 1;
    }
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut k = 1u32;
    while k <= 18 {
        term *= scaled / (k as f64);
        sum += term;
        k += 1;
    }
    let mut i = 0u32;
    while i < halvings {
        sum *= sum;
        i += 1;
    }
    sum
}
