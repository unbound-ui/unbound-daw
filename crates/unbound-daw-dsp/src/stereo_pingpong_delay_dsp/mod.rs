use core::f32::consts::PI;
use core::fmt;

const MAX_TAPS: usize = 4;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MAX_FEEDBACK: f32 = 0.98;
const MAX_STEREO_WIDTH: f32 = 2.0;
const MIN_TEMPO_BPM: f32 = 20.0;
const MAX_TEMPO_BPM: f32 = 400.0;
const MAX_MOD_RATE_HZ: f32 = 20.0;
const MAX_MOD_DEPTH_MS: f32 = 25.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-18;
const TWO_PI: f32 = 2.0 * PI;
const HALF_PI: f32 = 0.5 * PI;
const QUARTER_PI: f32 = 0.25 * PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PingPongDelayError {
    InvalidSampleRate,
    InvalidDelayCapacity,
    InvalidTapIndex,
    InvalidTapTime,
    InvalidTapGain,
    InvalidTapPan,
    InvalidFeedback,
    InvalidCrossFeed,
    InvalidFilterCutoff,
    InvalidMix,
    InvalidStereoWidth,
    InvalidModulation,
    InvalidInputLength,
    InvalidTempoBpm,
    InvalidBeatDivision,
    ZeroActiveTaps,
}

impl PingPongDelayError {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidDelayCapacity => "延迟缓冲区容量必须至少为 4 个采样点",
            Self::InvalidTapIndex => "抽头索引超出允许范围",
            Self::InvalidTapTime => "抽头延迟时间必须为有限正数且未超出缓冲容量",
            Self::InvalidTapGain => "抽头增益必须为有限数值且处于 0.0 至 1.0 之间",
            Self::InvalidTapPan => "抽头声像必须为有限数值且处于 -1.0 至 1.0 之间",
            Self::InvalidFeedback => "反馈系数必须为有限数值且处于 0.0 至 0.98 之间",
            Self::InvalidCrossFeed => "交叉反馈系数必须为有限数值且处于 0.0 至 1.0 之间",
            Self::InvalidFilterCutoff => "滤波器截止频率必须为有限正数且低于奈奎斯特频率",
            Self::InvalidMix => "干湿混合比例必须为有限数值且处于 0.0 至 1.0 之间",
            Self::InvalidStereoWidth => "立体声宽度必须为有限数值且处于 0.0 至 2.0 之间",
            Self::InvalidModulation => "调制速率或深度必须为有限数值且处于有效范围内",
            Self::InvalidInputLength => "左右声道输入或输出切片长度必须一致",
            Self::InvalidTempoBpm => "速度 BPM 必须为有限数值且处于 20.0 至 400.0 之间",
            Self::InvalidBeatDivision => "节拍时值分子与分母必须大于 0",
            Self::ZeroActiveTaps => "至少需要启用一个有效抽头",
        }
    }
}

impl fmt::Display for PingPongDelayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl core::error::Error for PingPongDelayError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelayMode {
    StereoParallel,
    PingPong,
    CrossReverse,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DelayTapConfig {
    pub enabled: bool,
    pub delay_ms: f32,
    pub gain: f32,
    pub pan: f32,
}

impl DelayTapConfig {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            delay_ms: 1.0,
            gain: 0.0,
            pan: 0.0,
        }
    }

    pub fn new(delay_ms: f32, gain: f32, pan: f32) -> Result<Self, PingPongDelayError> {
        if !delay_ms.is_finite() || delay_ms <= 0.0 {
            return Err(PingPongDelayError::InvalidTapTime);
        }
        if !gain.is_finite() || !(0.0..=1.0).contains(&gain) {
            return Err(PingPongDelayError::InvalidTapGain);
        }
        if !pan.is_finite() || !(-1.0..=1.0).contains(&pan) {
            return Err(PingPongDelayError::InvalidTapPan);
        }
        Ok(Self {
            enabled: true,
            delay_ms,
            gain,
            pan,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PingPongDelayConfig {
    pub mode: DelayMode,
    pub feedback: f32,
    pub cross_feed: f32,
    pub low_pass_hz: f32,
    pub high_pass_hz: f32,
    pub stereo_width: f32,
    pub mix: f32,
    pub mod_rate_hz: f32,
    pub mod_depth_ms: f32,
    pub mono_input_sum: bool,
    pub taps: [DelayTapConfig; MAX_TAPS],
}

impl PingPongDelayConfig {
    pub fn default_with_time(delay_ms: f32) -> Result<Self, PingPongDelayError> {
        let tap0 = DelayTapConfig::new(delay_ms, 1.0, 0.0)?;
        Ok(Self {
            mode: DelayMode::PingPong,
            feedback: 0.45,
            cross_feed: 1.0,
            low_pass_hz: 6_500.0,
            high_pass_hz: 120.0,
            stereo_width: 1.0,
            mix: 0.35,
            mod_rate_hz: 0.4,
            mod_depth_ms: 0.0,
            mono_input_sum: true,
            taps: [
                tap0,
                DelayTapConfig::disabled(),
                DelayTapConfig::disabled(),
                DelayTapConfig::disabled(),
            ],
        })
    }

    pub fn validate(
        &self,
        sample_rate_hz: f32,
        max_delay_samples: usize,
    ) -> Result<(), PingPongDelayError> {
        validate_sample_rate(sample_rate_hz)?;
        if max_delay_samples < 4 {
            return Err(PingPongDelayError::InvalidDelayCapacity);
        }
        if !self.feedback.is_finite() || !(0.0..=MAX_FEEDBACK).contains(&self.feedback) {
            return Err(PingPongDelayError::InvalidFeedback);
        }
        if !self.cross_feed.is_finite() || !(0.0..=1.0).contains(&self.cross_feed) {
            return Err(PingPongDelayError::InvalidCrossFeed);
        }
        let nyquist = 0.5 * sample_rate_hz;
        if !self.low_pass_hz.is_finite() || self.low_pass_hz <= 0.0 || self.low_pass_hz >= nyquist {
            return Err(PingPongDelayError::InvalidFilterCutoff);
        }
        if !self.high_pass_hz.is_finite()
            || self.high_pass_hz <= 0.0
            || self.high_pass_hz >= nyquist
            || self.high_pass_hz >= self.low_pass_hz
        {
            return Err(PingPongDelayError::InvalidFilterCutoff);
        }
        if !self.stereo_width.is_finite() || !(0.0..=MAX_STEREO_WIDTH).contains(&self.stereo_width)
        {
            return Err(PingPongDelayError::InvalidStereoWidth);
        }
        if !self.mix.is_finite() || !(0.0..=1.0).contains(&self.mix) {
            return Err(PingPongDelayError::InvalidMix);
        }
        if !self.mod_rate_hz.is_finite() || !(0.0..=MAX_MOD_RATE_HZ).contains(&self.mod_rate_hz) {
            return Err(PingPongDelayError::InvalidModulation);
        }
        if !self.mod_depth_ms.is_finite() || !(0.0..=MAX_MOD_DEPTH_MS).contains(&self.mod_depth_ms)
        {
            return Err(PingPongDelayError::InvalidModulation);
        }
        let max_ms = ((max_delay_samples.saturating_sub(3)) as f32) * 1_000.0 / sample_rate_hz;
        let mut active_count = 0_usize;
        for tap in &self.taps {
            if !tap.enabled {
                continue;
            }
            active_count += 1;
            if !tap.delay_ms.is_finite()
                || tap.delay_ms <= 0.0
                || tap.delay_ms + self.mod_depth_ms > max_ms
            {
                return Err(PingPongDelayError::InvalidTapTime);
            }
            if !tap.gain.is_finite() || !(0.0..=1.0).contains(&tap.gain) {
                return Err(PingPongDelayError::InvalidTapGain);
            }
            if !tap.pan.is_finite() || !(-1.0..=1.0).contains(&tap.pan) {
                return Err(PingPongDelayError::InvalidTapPan);
            }
        }
        if active_count == 0 {
            return Err(PingPongDelayError::ZeroActiveTaps);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PingPongTelemetry {
    pub peak_out_l: f32,
    pub peak_out_r: f32,
    pub peak_wet: f32,
    pub energy_out: f32,
    pub active_taps: usize,
    pub non_finite_clamped: u32,
}

impl PingPongTelemetry {
    pub fn zero() -> Self {
        Self {
            peak_out_l: 0.0,
            peak_out_r: 0.0,
            peak_wet: 0.0,
            energy_out: 0.0,
            active_taps: 0,
            non_finite_clamped: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleFilter {
    coeff: f32,
    state: f32,
}

impl OnePoleFilter {
    fn new() -> Self {
        Self {
            coeff: 0.0,
            state: 0.0,
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        let exponent = -TWO_PI * cutoff_hz / sample_rate_hz;
        self.coeff = exp_neg_approx(-exponent).clamp(0.0, 0.999_9);
    }

    fn process_low_pass(&mut self, input: f32) -> f32 {
        self.state = flush_denormal(input * (1.0 - self.coeff) + self.state * self.coeff);
        self.state
    }

    fn process_high_pass(&mut self, input: f32) -> f32 {
        let lp = self.process_low_pass(input);
        flush_denormal(input - lp)
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct CachedTap {
    enabled: bool,
    delay_samples: f32,
    gain_l: f32,
    gain_r: f32,
    fb_gain: f32,
}

impl CachedTap {
    fn disabled() -> Self {
        Self {
            enabled: false,
            delay_samples: 1.0,
            gain_l: 0.0,
            gain_r: 0.0,
            fb_gain: 0.0,
        }
    }
}

pub struct StereoPingPongDelay<const MAX_DELAY_SAMPLES: usize> {
    sample_rate_hz: f32,
    buf_l: [f32; MAX_DELAY_SAMPLES],
    buf_r: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
    config: PingPongDelayConfig,
    cached_taps: [CachedTap; MAX_TAPS],
    active_tap_count: usize,
    lp_l: OnePoleFilter,
    lp_r: OnePoleFilter,
    hp_l: OnePoleFilter,
    hp_r: OnePoleFilter,
    lfo_phase: f32,
    lfo_inc: f32,
    mod_depth_samples: f32,
    non_finite_clamped: u32,
}

impl<const MAX_DELAY_SAMPLES: usize> StereoPingPongDelay<MAX_DELAY_SAMPLES> {
    pub fn max_taps() -> usize {
        MAX_TAPS
    }

    pub fn capacity_samples() -> usize {
        MAX_DELAY_SAMPLES
    }

    pub fn new(
        sample_rate_hz: f32,
        config: PingPongDelayConfig,
    ) -> Result<Self, PingPongDelayError> {
        config.validate(sample_rate_hz, MAX_DELAY_SAMPLES)?;
        let mut instance = Self {
            sample_rate_hz,
            buf_l: [0.0; MAX_DELAY_SAMPLES],
            buf_r: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
            config,
            cached_taps: [CachedTap::disabled(); MAX_TAPS],
            active_tap_count: 0,
            lp_l: OnePoleFilter::new(),
            lp_r: OnePoleFilter::new(),
            hp_l: OnePoleFilter::new(),
            hp_r: OnePoleFilter::new(),
            lfo_phase: 0.0,
            lfo_inc: 0.0,
            mod_depth_samples: 0.0,
            non_finite_clamped: 0,
        };
        instance.recompute_derived();
        Ok(instance)
    }

    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    pub fn config(&self) -> PingPongDelayConfig {
        self.config
    }

    pub fn set_config(&mut self, config: PingPongDelayConfig) -> Result<(), PingPongDelayError> {
        config.validate(self.sample_rate_hz, MAX_DELAY_SAMPLES)?;
        self.config = config;
        self.recompute_derived();
        Ok(())
    }

    pub fn set_tap(&mut self, index: usize, tap: DelayTapConfig) -> Result<(), PingPongDelayError> {
        if index >= MAX_TAPS {
            return Err(PingPongDelayError::InvalidTapIndex);
        }
        let mut next = self.config;
        next.taps[index] = tap;
        self.set_config(next)
    }

    pub fn set_mode(&mut self, mode: DelayMode) {
        self.config.mode = mode;
    }

    pub fn reset(&mut self) {
        self.clear_tail();
        self.lfo_phase = 0.0;
        self.non_finite_clamped = 0;
    }

    pub fn clear_tail(&mut self) {
        for sample in &mut self.buf_l {
            *sample = 0.0;
        }
        for sample in &mut self.buf_r {
            *sample = 0.0;
        }
        self.write_pos = 0;
        self.lp_l.reset();
        self.lp_r.reset();
        self.hp_l.reset();
        self.hp_r.reset();
    }

    pub fn max_delay_ms(&self) -> f32 {
        ((MAX_DELAY_SAMPLES.saturating_sub(3)) as f32) * 1_000.0 / self.sample_rate_hz
    }

    pub fn process_sample(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let dry_l = self.sanitize_input(in_l);
        let dry_r = self.sanitize_input(in_r);

        let lfo_l = sin_approx(self.lfo_phase);
        let lfo_r = sin_approx(self.lfo_phase + HALF_PI);
        self.lfo_phase += self.lfo_inc;
        if self.lfo_phase >= TWO_PI {
            self.lfo_phase -= TWO_PI;
        }

        let mod_l = lfo_l * self.mod_depth_samples;
        let mod_r = lfo_r * self.mod_depth_samples;

        let mut tap_wet_l = 0.0_f32;
        let mut tap_wet_r = 0.0_f32;
        let mut fb_sum_l = 0.0_f32;
        let mut fb_sum_r = 0.0_f32;

        for tap in &self.cached_taps {
            if !tap.enabled {
                continue;
            }
            let d_l = (tap.delay_samples + mod_l).clamp(1.0, (MAX_DELAY_SAMPLES - 3) as f32);
            let d_r = (tap.delay_samples + mod_r).clamp(1.0, (MAX_DELAY_SAMPLES - 3) as f32);
            let s_l = read_hermite(&self.buf_l, self.write_pos, d_l);
            let s_r = read_hermite(&self.buf_r, self.write_pos, d_r);
            tap_wet_l += s_l * tap.gain_l;
            tap_wet_r += s_r * tap.gain_r;
            fb_sum_l += s_l * tap.fb_gain;
            fb_sum_r += s_r * tap.fb_gain;
        }

        let (routed_l, routed_r) = match self.config.mode {
            DelayMode::StereoParallel => (fb_sum_l, fb_sum_r),
            DelayMode::PingPong => {
                let c = self.config.cross_feed;
                let direct = 1.0 - c;
                (
                    direct * fb_sum_l + c * fb_sum_r,
                    direct * fb_sum_r + c * fb_sum_l,
                )
            }
            DelayMode::CrossReverse => {
                let c = self.config.cross_feed;
                let direct = 1.0 - c;
                (
                    direct * fb_sum_l - c * fb_sum_r,
                    direct * fb_sum_r - c * fb_sum_l,
                )
            }
        };

        let filtered_l = self
            .hp_l
            .process_high_pass(self.lp_l.process_low_pass(routed_l));
        let filtered_r = self
            .hp_r
            .process_high_pass(self.lp_r.process_low_pass(routed_r));

        let (inj_l, inj_r) =
            if self.config.mono_input_sum && matches!(self.config.mode, DelayMode::PingPong) {
                (0.5 * (dry_l + dry_r), 0.0)
            } else {
                (dry_l, dry_r)
            };

        let write_l = flush_denormal(soft_clip_tanh(inj_l + filtered_l * self.config.feedback));
        let write_r = flush_denormal(soft_clip_tanh(inj_r + filtered_r * self.config.feedback));

        self.buf_l[self.write_pos] = write_l;
        self.buf_r[self.write_pos] = write_r;
        self.write_pos += 1;
        if self.write_pos >= MAX_DELAY_SAMPLES {
            self.write_pos = 0;
        }

        let mid = 0.5 * (tap_wet_l + tap_wet_r);
        let side = 0.5 * (tap_wet_l - tap_wet_r) * self.config.stereo_width;
        let wet_l = mid + side;
        let wet_r = mid - side;

        let dry_gain = 1.0 - self.config.mix;
        let wet_gain = self.config.mix;
        let out_l = flush_denormal(dry_l * dry_gain + wet_l * wet_gain);
        let out_r = flush_denormal(dry_r * dry_gain + wet_r * wet_gain);
        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<PingPongTelemetry, PingPongDelayError> {
        let len = in_l.len();
        if in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(PingPongDelayError::InvalidInputLength);
        }
        let mut telemetry = PingPongTelemetry::zero();
        telemetry.active_taps = self.active_tap_count;
        let start_clamped = self.non_finite_clamped;
        for i in 0..len {
            let (l, r) = self.process_sample(in_l[i], in_r[i]);
            out_l[i] = l;
            out_r[i] = r;
            let al = l.abs();
            let ar = r.abs();
            if al > telemetry.peak_out_l {
                telemetry.peak_out_l = al;
            }
            if ar > telemetry.peak_out_r {
                telemetry.peak_out_r = ar;
            }
            let wet_est = (l - in_l[i] * (1.0 - self.config.mix))
                .abs()
                .max((r - in_r[i] * (1.0 - self.config.mix)).abs());
            if wet_est > telemetry.peak_wet {
                telemetry.peak_wet = wet_est;
            }
            telemetry.energy_out += l * l + r * r;
        }
        telemetry.non_finite_clamped = self.non_finite_clamped.wrapping_sub(start_clamped);
        Ok(telemetry)
    }

    fn sanitize_input(&mut self, value: f32) -> f32 {
        if value.is_finite() {
            flush_denormal(value)
        } else {
            self.non_finite_clamped = self.non_finite_clamped.saturating_add(1);
            0.0
        }
    }

    fn recompute_derived(&mut self) {
        self.lp_l
            .set_cutoff(self.config.low_pass_hz, self.sample_rate_hz);
        self.lp_r
            .set_cutoff(self.config.low_pass_hz, self.sample_rate_hz);
        self.hp_l
            .set_cutoff(self.config.high_pass_hz, self.sample_rate_hz);
        self.hp_r
            .set_cutoff(self.config.high_pass_hz, self.sample_rate_hz);
        self.lfo_inc = TWO_PI * self.config.mod_rate_hz / self.sample_rate_hz;
        self.mod_depth_samples = self.config.mod_depth_ms * self.sample_rate_hz * 0.001;

        let mut active_gain_sum = 0.0_f32;
        let mut active_count = 0_usize;
        for tap in &self.config.taps {
            if tap.enabled {
                active_gain_sum += tap.gain;
                active_count += 1;
            }
        }
        let norm = if active_gain_sum > 1.0 {
            1.0 / active_gain_sum
        } else {
            1.0
        };
        self.active_tap_count = active_count;

        for (i, tap) in self.config.taps.iter().enumerate() {
            if !tap.enabled {
                self.cached_taps[i] = CachedTap::disabled();
                continue;
            }
            let angle = (tap.pan + 1.0) * QUARTER_PI;
            let pan_l = cos_approx(angle);
            let pan_r = sin_approx(angle);
            let delay_samples = (tap.delay_ms * self.sample_rate_hz * 0.001)
                .clamp(1.0, (MAX_DELAY_SAMPLES - 3) as f32);
            self.cached_taps[i] = CachedTap {
                enabled: true,
                delay_samples,
                gain_l: tap.gain * pan_l * 1.414_213_5,
                gain_r: tap.gain * pan_r * 1.414_213_5,
                fb_gain: tap.gain * norm,
            };
        }
    }
}

pub fn tempo_sync_delay_ms(
    bpm: f32,
    beat_num: u32,
    beat_den: u32,
    dotted: bool,
    triplet: bool,
) -> Result<f32, PingPongDelayError> {
    if !bpm.is_finite() || !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&bpm) {
        return Err(PingPongDelayError::InvalidTempoBpm);
    }
    if beat_num == 0 || beat_den == 0 {
        return Err(PingPongDelayError::InvalidBeatDivision);
    }
    let quarter_ms = 60_000.0 / bpm;
    let ratio = (beat_num as f32) / (beat_den as f32) * 4.0;
    let mut ms = quarter_ms * ratio;
    if dotted {
        ms *= 1.5;
    }
    if triplet {
        ms *= 2.0 / 3.0;
    }
    if !ms.is_finite() || ms <= 0.0 {
        return Err(PingPongDelayError::InvalidTapTime);
    }
    Ok(ms)
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), PingPongDelayError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(PingPongDelayError::InvalidSampleRate);
    }
    Ok(())
}

fn flush_denormal(x: f32) -> f32 {
    if x.abs() < DENORMAL_THRESHOLD { 0.0 } else { x }
}

fn soft_clip_tanh(x: f32) -> f32 {
    if x <= -3.0 {
        return -1.0;
    }
    if x >= 3.0 {
        return 1.0;
    }
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}

fn sin_approx(x: f32) -> f32 {
    let mut a = x;
    if a < 0.0 {
        let turns = ((-a) / TWO_PI) as u32 + 1;
        a += (turns as f32) * TWO_PI;
    } else if a >= TWO_PI {
        let turns = (a / TWO_PI) as u32;
        a -= (turns as f32) * TWO_PI;
    }
    let sign = if a > PI {
        a -= PI;
        -1.0
    } else {
        1.0
    };
    if a > HALF_PI {
        a = PI - a;
    }
    let a2 = a * a;
    let poly = a * (1.0 + a2 * (-1.0 / 6.0 + a2 * (1.0 / 120.0 - a2 / 5_040.0)));
    sign * poly
}

fn cos_approx(x: f32) -> f32 {
    sin_approx(x + HALF_PI)
}

fn exp_neg_approx(u: f32) -> f32 {
    if u <= 0.0 {
        return 1.0;
    }
    if u >= 12.0 {
        return 0.0;
    }
    let t = u * 0.125;
    let t2 = t * t;
    let e = (1.0 - 0.5 * t + t2 * (1.0 / 12.0)) / (1.0 + 0.5 * t + t2 * (1.0 / 12.0));
    let e2 = e * e;
    let e4 = e2 * e2;
    e4 * e4
}

fn read_hermite<const N: usize>(buf: &[f32; N], write_pos: usize, delay_samples: f32) -> f32 {
    let d_int = delay_samples as usize;
    let frac = delay_samples - (d_int as f32);
    let idx1 = (write_pos + N - d_int) % N;
    let idx0 = (idx1 + 1) % N;
    let idx2 = (idx1 + N - 1) % N;
    let idx3 = (idx2 + N - 1) % N;

    let y0 = buf[idx0];
    let y1 = buf[idx1];
    let y2 = buf[idx2];
    let y3 = buf[idx3];

    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * frac + c2) * frac + c1) * frac + c0
}

#[cfg(test)]
mod tests;
