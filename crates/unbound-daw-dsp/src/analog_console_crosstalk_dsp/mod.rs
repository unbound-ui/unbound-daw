use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384000.0;
const MIN_ISOLATION_DB: f32 = 12.0;
const MAX_ISOLATION_DB: f32 = 120.0;
const MIN_FREQ_HZ: f32 = 20.0;
const MAX_FREQ_RATIO: f32 = 0.45;
const MIN_FLUX_COUPLING: f32 = 0.0;
const MAX_FLUX_COUPLING: f32 = 1.0;
const MIN_FLUX_SATURATION: f32 = 0.0;
const MAX_FLUX_SATURATION: f32 = 4.0;
const MIN_MIX: f32 = 0.0;
const MAX_MIX: f32 = 1.0;
const MIN_SMOOTH_MS: f32 = 0.0;
const MAX_SMOOTH_MS: f32 = 500.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const PI: f32 = core::f32::consts::PI;
const TAU: f32 = core::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrosstalkTopology {
    CapacitiveHighFreq,
    InductiveMidHigh,
    FlatBusLeak,
}

impl CrosstalkTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CapacitiveHighFreq => "电容高频串扰",
            Self::InductiveMidHigh => "电感中高频耦合",
            Self::FlatBusLeak => "平坦母线泄露",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CrosstalkError {
    InvalidSampleRate,
    InvalidIsolationDb,
    InvalidCrossoverFreq,
    InvalidFluxCoupling,
    InvalidFluxSaturation,
    InvalidMix,
    InvalidSmoothingMs,
    InvalidPolarity,
    NonFiniteParameter,
}

impl CrosstalkError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出有效范围（8000 至 384000 赫兹）",
            Self::InvalidIsolationDb => "通道隔离度超出有效范围（12 至 120 分贝）",
            Self::InvalidCrossoverFreq => "串扰滤波频率超出有效范围",
            Self::InvalidFluxCoupling => "母线磁通耦合系数超出有效范围（0.0 至 1.0）",
            Self::InvalidFluxSaturation => "磁通饱和驱动超出有效范围（0.0 至 4.0）",
            Self::InvalidMix => "干湿比超出有效范围（0.0 至 1.0）",
            Self::InvalidSmoothingMs => "参数平滑时间超出有效范围（0 至 500 毫秒）",
            Self::InvalidPolarity => "极性配置无效",
            Self::NonFiniteParameter => "参数包含非有限浮点数",
        }
    }
}

impl fmt::Display for CrosstalkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrosstalkConfig {
    pub sample_rate_hz: f32,
    pub isolation_db: f32,
    pub left_to_right_trim_db: f32,
    pub right_to_left_trim_db: f32,
    pub topology: CrosstalkTopology,
    pub corner_freq_hz: f32,
    pub flux_coupling: f32,
    pub flux_saturation: f32,
    pub invert_bleed_polarity: bool,
    pub smoothing_ms: f32,
    pub mix: f32,
    pub bypassed: bool,
}

impl CrosstalkConfig {
    pub fn default_with_rate(sample_rate_hz: f32) -> Result<Self, CrosstalkError> {
        let cfg = Self {
            sample_rate_hz,
            isolation_db: 60.0,
            left_to_right_trim_db: 0.0,
            right_to_left_trim_db: 0.0,
            topology: CrosstalkTopology::CapacitiveHighFreq,
            corner_freq_hz: 1800.0,
            flux_coupling: 0.15,
            flux_saturation: 0.35,
            invert_bleed_polarity: false,
            smoothing_ms: 15.0,
            mix: 1.0,
            bypassed: false,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), CrosstalkError> {
        if !self.sample_rate_hz.is_finite()
            || !self.isolation_db.is_finite()
            || !self.left_to_right_trim_db.is_finite()
            || !self.right_to_left_trim_db.is_finite()
            || !self.corner_freq_hz.is_finite()
            || !self.flux_coupling.is_finite()
            || !self.flux_saturation.is_finite()
            || !self.smoothing_ms.is_finite()
            || !self.mix.is_finite()
        {
            return Err(CrosstalkError::NonFiniteParameter);
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(CrosstalkError::InvalidSampleRate);
        }
        if self.isolation_db < MIN_ISOLATION_DB || self.isolation_db > MAX_ISOLATION_DB {
            return Err(CrosstalkError::InvalidIsolationDb);
        }
        let eff_lr = self.isolation_db + self.left_to_right_trim_db;
        let eff_rl = self.isolation_db + self.right_to_left_trim_db;
        if eff_lr < MIN_ISOLATION_DB
            || eff_lr > MAX_ISOLATION_DB
            || eff_rl < MIN_ISOLATION_DB
            || eff_rl > MAX_ISOLATION_DB
        {
            return Err(CrosstalkError::InvalidIsolationDb);
        }
        let max_freq = self.sample_rate_hz * MAX_FREQ_RATIO;
        if self.corner_freq_hz < MIN_FREQ_HZ || self.corner_freq_hz > max_freq {
            return Err(CrosstalkError::InvalidCrossoverFreq);
        }
        if self.flux_coupling < MIN_FLUX_COUPLING || self.flux_coupling > MAX_FLUX_COUPLING {
            return Err(CrosstalkError::InvalidFluxCoupling);
        }
        if self.flux_saturation < MIN_FLUX_SATURATION || self.flux_saturation > MAX_FLUX_SATURATION
        {
            return Err(CrosstalkError::InvalidFluxSaturation);
        }
        if self.smoothing_ms < MIN_SMOOTH_MS || self.smoothing_ms > MAX_SMOOTH_MS {
            return Err(CrosstalkError::InvalidSmoothingMs);
        }
        if self.mix < MIN_MIX || self.mix > MAX_MIX {
            return Err(CrosstalkError::InvalidMix);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrosstalkTelemetry {
    pub frames_processed: u64,
    pub sanitized_samples: u64,
    pub effective_isolation_lr_db: f32,
    pub effective_isolation_rl_db: f32,
    pub flux_state: f32,
    pub peak_bleed_left: f32,
    pub peak_bleed_right: f32,
}

#[derive(Debug, Clone, Copy)]
struct OnePoleFilter {
    coeff: f32,
    state: f32,
}

impl OnePoleFilter {
    fn new(coeff: f32) -> Self {
        Self { coeff, state: 0.0 }
    }

    fn set_cutoff(&mut self, sample_rate_hz: f32, cutoff_hz: f32) {
        let omega = TAU * (cutoff_hz / sample_rate_hz);
        self.coeff = exp_approx(-omega);
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process_lp(&mut self, input: f32) -> f32 {
        let y = (1.0 - self.coeff) * input + self.coeff * self.state;
        self.state = flush_denormal(y);
        self.state
    }

    fn process_hp(&mut self, input: f32) -> f32 {
        let lp = self.process_lp(input);
        flush_denormal(input - lp)
    }
}

#[derive(Debug, Clone, Copy)]
struct ParamSmoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl ParamSmoother {
    fn new(initial: f32) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: 0.0,
        }
    }

    fn configure(&mut self, sample_rate_hz: f32, smoothing_ms: f32) {
        if smoothing_ms <= 0.0 {
            self.coeff = 0.0;
            self.current = self.target;
        } else {
            let tau_samples = sample_rate_hz * (smoothing_ms * 0.001);
            self.coeff = exp_approx(-1.0 / tau_samples);
        }
    }

    fn set_target(&mut self, target: f32) {
        self.target = target;
        if self.coeff <= 0.0 {
            self.current = target;
        }
    }

    fn next(&mut self) -> f32 {
        let y = self.target + self.coeff * (self.current - self.target);
        self.current = flush_denormal(y);
        self.current
    }

    fn snap(&mut self) {
        self.current = self.target;
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AnalogConsoleCrosstalkDsp {
    config: CrosstalkConfig,
    lr_gain: ParamSmoother,
    rl_gain: ParamSmoother,
    flux_gain: ParamSmoother,
    mix_smoother: ParamSmoother,
    bleed_filter_l: OnePoleFilter,
    bleed_filter_r: OnePoleFilter,
    flux_filter: OnePoleFilter,
    flux_bus_state: f32,
    frames_processed: u64,
    sanitized_samples: u64,
    peak_bleed_left: f32,
    peak_bleed_right: f32,
}

impl AnalogConsoleCrosstalkDsp {
    pub fn new(config: CrosstalkConfig) -> Result<Self, CrosstalkError> {
        config.validate()?;
        let gain_lr = db_to_linear(-(config.isolation_db + config.left_to_right_trim_db));
        let gain_rl = db_to_linear(-(config.isolation_db + config.right_to_left_trim_db));
        let mut lr_gain = ParamSmoother::new(gain_lr);
        let mut rl_gain = ParamSmoother::new(gain_rl);
        let mut flux_gain = ParamSmoother::new(config.flux_coupling);
        let mut mix_smoother = ParamSmoother::new(config.mix);
        lr_gain.configure(config.sample_rate_hz, config.smoothing_ms);
        rl_gain.configure(config.sample_rate_hz, config.smoothing_ms);
        flux_gain.configure(config.sample_rate_hz, config.smoothing_ms);
        mix_smoother.configure(config.sample_rate_hz, config.smoothing_ms);
        let mut bleed_filter_l = OnePoleFilter::new(0.0);
        let mut bleed_filter_r = OnePoleFilter::new(0.0);
        let mut flux_filter = OnePoleFilter::new(0.0);
        bleed_filter_l.set_cutoff(config.sample_rate_hz, config.corner_freq_hz);
        bleed_filter_r.set_cutoff(config.sample_rate_hz, config.corner_freq_hz);
        let flux_cutoff = clamp_f32(config.corner_freq_hz * 0.25, MIN_FREQ_HZ, 600.0);
        flux_filter.set_cutoff(config.sample_rate_hz, flux_cutoff);
        Ok(Self {
            config,
            lr_gain,
            rl_gain,
            flux_gain,
            mix_smoother,
            bleed_filter_l,
            bleed_filter_r,
            flux_filter,
            flux_bus_state: 0.0,
            frames_processed: 0,
            sanitized_samples: 0,
            peak_bleed_left: 0.0,
            peak_bleed_right: 0.0,
        })
    }

    pub fn config(&self) -> CrosstalkConfig {
        self.config
    }

    pub fn update_config(&mut self, config: CrosstalkConfig) -> Result<(), CrosstalkError> {
        config.validate()?;
        let gain_lr = db_to_linear(-(config.isolation_db + config.left_to_right_trim_db));
        let gain_rl = db_to_linear(-(config.isolation_db + config.right_to_left_trim_db));
        self.lr_gain
            .configure(config.sample_rate_hz, config.smoothing_ms);
        self.rl_gain
            .configure(config.sample_rate_hz, config.smoothing_ms);
        self.flux_gain
            .configure(config.sample_rate_hz, config.smoothing_ms);
        self.mix_smoother
            .configure(config.sample_rate_hz, config.smoothing_ms);
        self.lr_gain.set_target(gain_lr);
        self.rl_gain.set_target(gain_rl);
        self.flux_gain.set_target(config.flux_coupling);
        self.mix_smoother.set_target(config.mix);
        self.bleed_filter_l
            .set_cutoff(config.sample_rate_hz, config.corner_freq_hz);
        self.bleed_filter_r
            .set_cutoff(config.sample_rate_hz, config.corner_freq_hz);
        let flux_cutoff = clamp_f32(config.corner_freq_hz * 0.25, MIN_FREQ_HZ, 600.0);
        self.flux_filter
            .set_cutoff(config.sample_rate_hz, flux_cutoff);
        self.config = config;
        Ok(())
    }

    pub fn set_symmetric_isolation_db(&mut self, isolation_db: f32) -> Result<(), CrosstalkError> {
        let mut next = self.config;
        next.isolation_db = isolation_db;
        next.left_to_right_trim_db = 0.0;
        next.right_to_left_trim_db = 0.0;
        self.update_config(next)
    }

    pub fn snap_smoothing(&mut self) {
        self.lr_gain.snap();
        self.rl_gain.snap();
        self.flux_gain.snap();
        self.mix_smoother.snap();
    }

    pub fn reset(&mut self) {
        self.bleed_filter_l.reset();
        self.bleed_filter_r.reset();
        self.flux_filter.reset();
        self.flux_bus_state = 0.0;
        self.frames_processed = 0;
        self.sanitized_samples = 0;
        self.peak_bleed_left = 0.0;
        self.peak_bleed_right = 0.0;
        self.snap_smoothing();
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = self.sanitize_input(left);
        let in_r = self.sanitize_input(right);
        if self.config.bypassed {
            self.frames_processed = self.frames_processed.saturating_add(1);
            return (in_l, in_r);
        }
        let g_lr = self.lr_gain.next();
        let g_rl = self.rl_gain.next();
        let g_flux = self.flux_gain.next();
        let mix = self.mix_smoother.next();
        let polarity = if self.config.invert_bleed_polarity {
            -1.0
        } else {
            1.0
        };
        let shaped_l = match self.config.topology {
            CrosstalkTopology::CapacitiveHighFreq => self.bleed_filter_l.process_hp(in_l),
            CrosstalkTopology::InductiveMidHigh => {
                let hp = self.bleed_filter_l.process_hp(in_l);
                0.7 * hp + 0.3 * in_l
            }
            CrosstalkTopology::FlatBusLeak => in_l,
        };
        let shaped_r = match self.config.topology {
            CrosstalkTopology::CapacitiveHighFreq => self.bleed_filter_r.process_hp(in_r),
            CrosstalkTopology::InductiveMidHigh => {
                let hp = self.bleed_filter_r.process_hp(in_r);
                0.7 * hp + 0.3 * in_r
            }
            CrosstalkTopology::FlatBusLeak => in_r,
        };
        let mono_sum = 0.5 * (in_l + in_r);
        let flux_filtered = self.flux_filter.process_lp(mono_sum);
        let drive = 1.0 + self.config.flux_saturation;
        let flux_coupled = soft_tanh(flux_filtered * drive) * (g_flux * 0.01);
        self.flux_bus_state = flush_denormal(flux_coupled);
        let bleed_to_r = flush_denormal(polarity * (shaped_l * g_lr + flux_coupled));
        let bleed_to_l = flush_denormal(polarity * (shaped_r * g_rl + flux_coupled));
        let abs_bl = abs_f32(bleed_to_l);
        let abs_br = abs_f32(bleed_to_r);
        if abs_bl > self.peak_bleed_left {
            self.peak_bleed_left = abs_bl;
        }
        if abs_br > self.peak_bleed_right {
            self.peak_bleed_right = abs_br;
        }
        let wet_l = flush_denormal(in_l + bleed_to_l);
        let wet_r = flush_denormal(in_r + bleed_to_r);
        let out_l = flush_denormal(in_l + mix * (wet_l - in_l));
        let out_r = flush_denormal(in_r + mix * (wet_r - in_r));
        self.frames_processed = self.frames_processed.saturating_add(1);
        (out_l, out_r)
    }

    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32]) {
        let count = left.len().min(right.len());
        let mut idx = 0;
        while idx < count {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
    }

    pub fn telemetry(&self) -> CrosstalkTelemetry {
        CrosstalkTelemetry {
            frames_processed: self.frames_processed,
            sanitized_samples: self.sanitized_samples,
            effective_isolation_lr_db: self.config.isolation_db + self.config.left_to_right_trim_db,
            effective_isolation_rl_db: self.config.isolation_db + self.config.right_to_left_trim_db,
            flux_state: self.flux_bus_state,
            peak_bleed_left: self.peak_bleed_left,
            peak_bleed_right: self.peak_bleed_right,
        }
    }

    fn sanitize_input(&mut self, sample: f32) -> f32 {
        if !sample.is_finite() {
            self.sanitized_samples = self.sanitized_samples.saturating_add(1);
            return 0.0;
        }
        flush_denormal(sample)
    }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn flush_denormal(x: f32) -> f32 {
    if abs_f32(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn exp_approx(x: f32) -> f32 {
    let clamped = clamp_f32(x, -20.0, 20.0);
    let n = 6;
    let mut scaled = clamped / 64.0;
    let mut term = 1.0 + scaled + 0.5 * scaled * scaled + (scaled * scaled * scaled) / 6.0;
    let mut i = 0;
    while i < n {
        term *= term;
        i += 1;
    }
    scaled = term;
    scaled
}

fn db_to_linear(db: f32) -> f32 {
    const LN10_OVER_20: f32 = 0.115129255;
    exp_approx(db * LN10_OVER_20)
}

fn soft_tanh(x: f32) -> f32 {
    if x < -3.0 {
        -1.0
    } else if x > 3.0 {
        1.0
    } else {
        let x2 = x * x;
        x * (27.0 + x2) / (27.0 + 9.0 * x2)
    }
}

pub fn theoretical_bleed_ratio(isolation_db: f32) -> f32 {
    db_to_linear(-clamp_f32(isolation_db, MIN_ISOLATION_DB, MAX_ISOLATION_DB))
}

pub fn estimate_high_freq_gain_factor(
    sample_rate_hz: f32,
    corner_freq_hz: f32,
    freq_hz: f32,
) -> f32 {
    let wc = (corner_freq_hz / sample_rate_hz) * PI;
    let w = (freq_hz / sample_rate_hz) * PI;
    if wc <= 0.0 || w <= 0.0 {
        return 0.0;
    }
    let ratio = w / wc;
    let r2 = ratio * ratio;
    sqrt_approx(r2 / (1.0 + r2))
}

fn sqrt_approx(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut guess = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 8 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

#[cfg(test)]
mod tests;
