use core::error::Error;
use core::fmt;

const MAX_DELAY_SAMPLES: usize = 4096;
const MIN_DELAY_MS: f32 = 1.0;
const MAX_DELAY_MS: f32 = 35.0;
const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 96000.0;
const MIN_CROSSOVER_HZ: f32 = 40.0;
const MAX_CROSSOVER_HZ: f32 = 800.0;
const MAX_WIDTH: f32 = 2.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-24;
const ENERGY_EPSILON: f32 = 1.0e-12;
const PI_F32: f32 = core::f32::consts::PI;
const SAFETY_CEILING: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HaasDelayTarget {
    Right,
    Left,
    Symmetric,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HaasDelayError {
    InvalidSampleRate,
    InvalidDelayMs,
    InvalidCrossoverHz,
    InvalidWidth,
    InvalidMix,
    InvalidCorrelationFloor,
    InvalidOutputGain,
    InvalidSmoothingMs,
    DelayOutOfRange,
    BlockLengthMismatch,
}

impl HaasDelayError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须位于 8000 Hz 至 96000 Hz 之间且为有限数值",
            Self::InvalidDelayMs => "哈斯微延迟时间无效，必须位于 1.0 ms 至 35.0 ms 之间",
            Self::InvalidCrossoverHz => {
                "低频旁路分频频率无效，必须位于 40 Hz 至 800 Hz 之间且低于奈奎斯特频率"
            }
            Self::InvalidWidth => "立体声展宽系数无效，必须位于 0.0 至 2.0 之间",
            Self::InvalidMix => "干湿混合比无效，必须位于 0.0 至 1.0 之间",
            Self::InvalidCorrelationFloor => "相位相关性保护阈值无效，必须位于 -1.0 至 1.0 之间",
            Self::InvalidOutputGain => "输出增益无效，必须位于 0.0 至 4.0 之间",
            Self::InvalidSmoothingMs => "参数平滑时间无效，必须位于 0.1 ms 至 200.0 ms 之间",
            Self::DelayOutOfRange => "计算得到的延迟采样数超出定长栈上缓冲容量",
            Self::BlockLengthMismatch => "左右声道缓冲长度不一致",
        }
    }
}

impl fmt::Display for HaasDelayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for HaasDelayError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HaasDelayConfig {
    pub sample_rate_hz: f32,
    pub delay_ms: f32,
    pub target: HaasDelayTarget,
    pub low_bypass_enabled: bool,
    pub low_crossover_hz: f32,
    pub width: f32,
    pub mix: f32,
    pub output_gain: f32,
    pub anti_phase_protect: bool,
    pub correlation_floor: f32,
    pub smoothing_ms: f32,
    pub bypass: bool,
}

impl Default for HaasDelayConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48000.0,
            delay_ms: 12.0,
            target: HaasDelayTarget::Right,
            low_bypass_enabled: true,
            low_crossover_hz: 150.0,
            width: 1.0,
            mix: 0.75,
            output_gain: 1.0,
            anti_phase_protect: true,
            correlation_floor: 0.0,
            smoothing_ms: 15.0,
            bypass: false,
        }
    }
}

impl HaasDelayConfig {
    pub fn validate(&self) -> Result<(), HaasDelayError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(HaasDelayError::InvalidSampleRate);
        }
        if !self.delay_ms.is_finite()
            || self.delay_ms < MIN_DELAY_MS
            || self.delay_ms > MAX_DELAY_MS
        {
            return Err(HaasDelayError::InvalidDelayMs);
        }
        let max_fc = (self.sample_rate_hz * 0.45).min(MAX_CROSSOVER_HZ);
        if !self.low_crossover_hz.is_finite()
            || self.low_crossover_hz < MIN_CROSSOVER_HZ
            || self.low_crossover_hz > max_fc
        {
            return Err(HaasDelayError::InvalidCrossoverHz);
        }
        if !self.width.is_finite() || self.width < 0.0 || self.width > MAX_WIDTH {
            return Err(HaasDelayError::InvalidWidth);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(HaasDelayError::InvalidMix);
        }
        if !self.output_gain.is_finite()
            || self.output_gain < 0.0
            || self.output_gain > SAFETY_CEILING
        {
            return Err(HaasDelayError::InvalidOutputGain);
        }
        if !self.correlation_floor.is_finite()
            || self.correlation_floor < -1.0
            || self.correlation_floor > 1.0
        {
            return Err(HaasDelayError::InvalidCorrelationFloor);
        }
        if !self.smoothing_ms.is_finite() || self.smoothing_ms < 0.1 || self.smoothing_ms > 200.0 {
            return Err(HaasDelayError::InvalidSmoothingMs);
        }
        let delay_samples = self.delay_ms * 0.001 * self.sample_rate_hz;
        if !delay_samples.is_finite() || delay_samples > (MAX_DELAY_SAMPLES - 4) as f32 {
            return Err(HaasDelayError::DelayOutOfRange);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HaasTelemetry {
    pub correlation: f32,
    pub protection_factor: f32,
    pub effective_delay_samples_left: f32,
    pub effective_delay_samples_right: f32,
    pub output_peak: f32,
    pub phase_alert: bool,
    pub protection_active_frames: u64,
    pub sanitized_samples: u64,
}

impl Default for HaasTelemetry {
    fn default() -> Self {
        Self {
            correlation: 1.0,
            protection_factor: 1.0,
            effective_delay_samples_left: 0.0,
            effective_delay_samples_right: 0.0,
            output_peak: 0.0,
            phase_alert: false,
            protection_active_frames: 0,
            sanitized_samples: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct FractionalDelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
}

impl FractionalDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer = [0.0; MAX_DELAY_SAMPLES];
        self.write_pos = 0;
    }

    fn push(&mut self, sample: f32) {
        self.buffer[self.write_pos] = flush_denormal(sample);
        self.write_pos = (self.write_pos + 1) & (MAX_DELAY_SAMPLES - 1);
    }

    fn read_fractional(&self, delay_samples: f32) -> f32 {
        let clamped = delay_samples.clamp(0.0, (MAX_DELAY_SAMPLES - 4) as f32);
        let base_idx = floor_nonneg_usize(clamped);
        let frac = clamped - base_idx as f32;
        if base_idx == 0 && frac <= 1.0e-6 {
            let newest = self.write_pos.wrapping_sub(1) & (MAX_DELAY_SAMPLES - 1);
            return self.buffer[newest];
        }
        let i0 = self.write_pos.wrapping_sub(base_idx + 1) & (MAX_DELAY_SAMPLES - 1);
        let i1 = i0.wrapping_sub(1) & (MAX_DELAY_SAMPLES - 1);
        if base_idx < 1 || base_idx >= MAX_DELAY_SAMPLES - 3 {
            let s0 = self.buffer[i0];
            let s1 = self.buffer[i1];
            return flush_denormal(s0 + (s1 - s0) * frac);
        }
        let im1 = i0.wrapping_add(1) & (MAX_DELAY_SAMPLES - 1);
        let i2 = i1.wrapping_sub(1) & (MAX_DELAY_SAMPLES - 1);
        let ym1 = self.buffer[im1];
        let y0 = self.buffer[i0];
        let y1 = self.buffer[i1];
        let y2 = self.buffer[i2];
        let c0 = y0;
        let c1 = 0.5 * (y1 - ym1);
        let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
        let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
        flush_denormal(((c3 * frac + c2) * frac + c1) * frac + c0)
    }
}

#[derive(Clone, Copy, Debug)]
struct OnePoleLowpass {
    state: f32,
}

impl OnePoleLowpass {
    fn new() -> Self {
        Self { state: 0.0 }
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, input: f32, coeff: f32) -> f32 {
        let next = self.state + coeff * (input - self.state);
        self.state = flush_denormal(next);
        self.state
    }
}

#[derive(Clone, Copy, Debug)]
struct CorrelationTracker {
    p_lr: f32,
    p_ll: f32,
    p_rr: f32,
}

impl CorrelationTracker {
    fn new() -> Self {
        Self {
            p_lr: 0.0,
            p_ll: 0.0,
            p_rr: 0.0,
        }
    }

    fn reset(&mut self) {
        self.p_lr = 0.0;
        self.p_ll = 0.0;
        self.p_rr = 0.0;
    }

    fn update(&mut self, left: f32, right: f32, coeff: f32) -> f32 {
        self.p_lr = flush_denormal(self.p_lr + coeff * (left * right - self.p_lr));
        self.p_ll = flush_denormal(self.p_ll + coeff * (left * left - self.p_ll));
        self.p_rr = flush_denormal(self.p_rr + coeff * (right * right - self.p_rr));
        let denom_sq = self.p_ll * self.p_rr;
        if denom_sq <= ENERGY_EPSILON * ENERGY_EPSILON {
            return 1.0;
        }
        let corr = self.p_lr / sqrt_nonneg_f32(denom_sq);
        if corr.is_finite() {
            corr.clamp(-1.0, 1.0)
        } else {
            1.0
        }
    }
}

#[derive(Clone, Debug)]
pub struct StereoImagerHaasDelay {
    config: HaasDelayConfig,
    delay_left: FractionalDelayLine,
    delay_right: FractionalDelayLine,
    low_left: OnePoleLowpass,
    low_right: OnePoleLowpass,
    tracker: CorrelationTracker,
    current_delay_left: f32,
    current_delay_right: f32,
    current_width: f32,
    current_mix: f32,
    current_gain: f32,
    current_protect: f32,
    smooth_coeff: f32,
    crossover_coeff: f32,
    corr_coeff: f32,
    telemetry: HaasTelemetry,
}

impl StereoImagerHaasDelay {
    pub fn new(config: HaasDelayConfig) -> Result<Self, HaasDelayError> {
        config.validate()?;
        let (target_left, target_right) = target_delay_samples(&config);
        let smooth_coeff = one_pole_coeff_ms(config.smoothing_ms, config.sample_rate_hz);
        let crossover_coeff = one_pole_coeff_hz(config.low_crossover_hz, config.sample_rate_hz);
        let corr_coeff = one_pole_coeff_ms(30.0, config.sample_rate_hz);
        let mut telemetry = HaasTelemetry::default();
        telemetry.effective_delay_samples_left = target_left;
        telemetry.effective_delay_samples_right = target_right;
        Ok(Self {
            config,
            delay_left: FractionalDelayLine::new(),
            delay_right: FractionalDelayLine::new(),
            low_left: OnePoleLowpass::new(),
            low_right: OnePoleLowpass::new(),
            tracker: CorrelationTracker::new(),
            current_delay_left: target_left,
            current_delay_right: target_right,
            current_width: config.width,
            current_mix: config.mix,
            current_gain: config.output_gain,
            current_protect: 1.0,
            smooth_coeff,
            crossover_coeff,
            corr_coeff,
            telemetry,
        })
    }

    pub fn config(&self) -> &HaasDelayConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: HaasDelayConfig) -> Result<(), HaasDelayError> {
        config.validate()?;
        self.smooth_coeff = one_pole_coeff_ms(config.smoothing_ms, config.sample_rate_hz);
        self.crossover_coeff = one_pole_coeff_hz(config.low_crossover_hz, config.sample_rate_hz);
        self.corr_coeff = one_pole_coeff_ms(30.0, config.sample_rate_hz);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.delay_left.reset();
        self.delay_right.reset();
        self.low_left.reset();
        self.low_right.reset();
        self.tracker.reset();
        let (target_left, target_right) = target_delay_samples(&self.config);
        self.current_delay_left = target_left;
        self.current_delay_right = target_right;
        self.current_width = self.config.width;
        self.current_mix = self.config.mix;
        self.current_gain = self.config.output_gain;
        self.current_protect = 1.0;
        self.telemetry = HaasTelemetry {
            correlation: 1.0,
            protection_factor: 1.0,
            effective_delay_samples_left: target_left,
            effective_delay_samples_right: target_right,
            output_peak: 0.0,
            phase_alert: false,
            protection_active_frames: 0,
            sanitized_samples: 0,
        };
    }

    pub fn telemetry(&self) -> HaasTelemetry {
        self.telemetry
    }

    pub fn process_frame(&mut self, in_left: f32, in_right: f32) -> (f32, f32) {
        let (dry_l, bad_l) = sanitize_sample(in_left);
        let (dry_r, bad_r) = sanitize_sample(in_right);
        if bad_l {
            self.telemetry.sanitized_samples = self.telemetry.sanitized_samples.saturating_add(1);
        }
        if bad_r {
            self.telemetry.sanitized_samples = self.telemetry.sanitized_samples.saturating_add(1);
        }
        if self.config.bypass {
            let peak = abs_f32(dry_l).max(abs_f32(dry_r));
            if peak > self.telemetry.output_peak {
                self.telemetry.output_peak = peak;
            }
            return (dry_l, dry_r);
        }

        let (target_l, target_r) = target_delay_samples(&self.config);
        self.current_delay_left += self.smooth_coeff * (target_l - self.current_delay_left);
        self.current_delay_right += self.smooth_coeff * (target_r - self.current_delay_right);
        self.current_width += self.smooth_coeff * (self.config.width - self.current_width);
        self.current_mix += self.smooth_coeff * (self.config.mix - self.current_mix);
        self.current_gain += self.smooth_coeff * (self.config.output_gain - self.current_gain);

        let (low_mono, high_l, high_r) = if self.config.low_bypass_enabled {
            let lp_l = self.low_left.process(dry_l, self.crossover_coeff);
            let lp_r = self.low_right.process(dry_r, self.crossover_coeff);
            (0.5 * (lp_l + lp_r), dry_l - lp_l, dry_r - lp_r)
        } else {
            (0.0, dry_l, dry_r)
        };

        self.delay_left.push(high_l);
        self.delay_right.push(high_r);

        let delayed_l = self.delay_left.read_fractional(self.current_delay_left);
        let delayed_r = self.delay_right.read_fractional(self.current_delay_right);

        let raw_corr = self.tracker.update(delayed_l, delayed_r, self.corr_coeff);
        let (target_protect, alert) =
            if self.config.anti_phase_protect && raw_corr < self.config.correlation_floor {
                let span = (self.config.correlation_floor + 1.0).max(0.05);
                let deficit = (self.config.correlation_floor - raw_corr).clamp(0.0, span);
                let factor = (1.0 - deficit / span).clamp(0.0, 1.0);
                (factor, true)
            } else {
                (1.0, false)
            };

        self.current_protect += self.smooth_coeff * (target_protect - self.current_protect);
        if alert {
            self.telemetry.protection_active_frames =
                self.telemetry.protection_active_frames.saturating_add(1);
        }

        let mid = 0.5 * (delayed_l + delayed_r);
        let side = 0.5 * (delayed_l - delayed_r);
        let eff_width = self.current_width * self.current_protect;
        let widened_l = mid + side * eff_width;
        let widened_r = mid - side * eff_width;

        let dry_high_mid = 0.5 * (high_l + high_r);
        let safe_l = dry_high_mid + (widened_l - dry_high_mid) * self.current_protect;
        let safe_r = dry_high_mid + (widened_r - dry_high_mid) * self.current_protect;

        let wet_l = low_mono + safe_l;
        let wet_r = low_mono + safe_r;

        let out_l = clamp_output((dry_l + (wet_l - dry_l) * self.current_mix) * self.current_gain);
        let out_r = clamp_output((dry_r + (wet_r - dry_r) * self.current_mix) * self.current_gain);

        let peak = abs_f32(out_l).max(abs_f32(out_r));
        if peak > self.telemetry.output_peak {
            self.telemetry.output_peak = peak;
        }
        self.telemetry.correlation = raw_corr;
        self.telemetry.protection_factor = self.current_protect;
        self.telemetry.effective_delay_samples_left = self.current_delay_left;
        self.telemetry.effective_delay_samples_right = self.current_delay_right;
        self.telemetry.phase_alert = alert;

        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), HaasDelayError> {
        if left.len() != right.len() {
            return Err(HaasDelayError::BlockLengthMismatch);
        }
        for idx in 0..left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
        }
        Ok(())
    }
}

fn target_delay_samples(config: &HaasDelayConfig) -> (f32, f32) {
    let base = (config.delay_ms * 0.001 * config.sample_rate_hz)
        .clamp(0.0, (MAX_DELAY_SAMPLES - 4) as f32);
    match config.target {
        HaasDelayTarget::Right => (0.0, base),
        HaasDelayTarget::Left => (base, 0.0),
        HaasDelayTarget::Symmetric => (base * 0.5, base * 0.5),
    }
}

fn sanitize_sample(value: f32) -> (f32, bool) {
    if !value.is_finite() {
        return (0.0, true);
    }
    (flush_denormal(value), false)
}

fn flush_denormal(value: f32) -> f32 {
    if abs_f32(value) < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn clamp_output(value: f32) -> f32 {
    if !value.is_finite() {
        0.0
    } else {
        flush_denormal(value.clamp(-SAFETY_CEILING, SAFETY_CEILING))
    }
}

fn abs_f32(value: f32) -> f32 {
    if value < 0.0 { -value } else { value }
}

fn floor_nonneg_usize(value: f32) -> usize {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    if value >= (MAX_DELAY_SAMPLES - 1) as f32 {
        return MAX_DELAY_SAMPLES - 1;
    }
    value as usize
}

fn one_pole_coeff_hz(freq_hz: f32, sample_rate_hz: f32) -> f32 {
    let omega = 2.0 * PI_F32 * freq_hz / sample_rate_hz;
    (1.0 - exp_f32(-omega)).clamp(0.0001, 1.0)
}

fn one_pole_coeff_ms(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let tau = (time_ms * 0.001).max(0.0001);
    let step = -1.0 / (tau * sample_rate_hz);
    (1.0 - exp_f32(step)).clamp(0.0001, 1.0)
}

fn exp_f32(x: f32) -> f32 {
    let clamped = x.clamp(-20.0, 20.0);
    let mut term = 1.0_f32;
    let mut sum = 1.0_f32;
    let mut n = 1_u32;
    while n <= 16 {
        term *= clamped / n as f32;
        sum += term;
        n += 1;
    }
    if clamped < -6.0 {
        let half = exp_f32(clamped * 0.5);
        return half * half;
    }
    if sum < 0.0 { 0.0 } else { sum }
}

fn sqrt_nonneg_f32(value: f32) -> f32 {
    if !value.is_finite() || value <= 0.0 {
        return 0.0;
    }
    let mut guess = if value >= 1.0 { value * 0.5 } else { 1.0 };
    let mut iter = 0_u8;
    while iter < 12 {
        guess = 0.5 * (guess + value / guess);
        iter += 1;
    }
    guess
}
