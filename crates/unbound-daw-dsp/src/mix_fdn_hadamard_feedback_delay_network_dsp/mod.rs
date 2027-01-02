#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const CHANNEL_COUNT: usize = 8;
const MAX_DELAY_SAMPLES: usize = 4096;
const MIN_DELAY_SAMPLES: usize = 64;
const MAX_PRE_DELAY_SAMPLES: usize = 2048;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
const MIN_RT60_SECONDS: f64 = 0.05;
const MAX_RT60_SECONDS: f64 = 30.0;
const MIN_HF_DAMPING_RATIO: f64 = 0.05;
const MAX_HF_DAMPING_RATIO: f64 = 1.0;
const MIN_ROOM_SIZE: f64 = 0.25;
const MAX_ROOM_SIZE: f64 = 1.35;
const MAX_PRE_DELAY_MS: f64 = 250.0;
const MIN_OUTPUT_GAIN_DB: f64 = -48.0;
const MAX_OUTPUT_GAIN_DB: f64 = 24.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const INV_SQRT_8_F64: f64 = 0.35355339059327379;
const INV_SQRT_8_F32: f32 = 0.35355338;
const LN_2_F64: f64 = 0.6931471805599453;
const LN_10_F64: f64 = 2.302585092994046;
const PI_F64: f64 = 3.141592653589793;
const BASE_DELAYS_48K: [usize; CHANNEL_COUNT] = [1087, 1283, 1511, 1777, 1987, 2267, 2557, 2897];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FdnError {
    InvalidSampleRate,
    InvalidRt60,
    InvalidHfDampingRatio,
    InvalidRoomSize,
    InvalidPreDelayMs,
    InvalidMix,
    InvalidStereoWidth,
    InvalidInputLowPassHz,
    InvalidInputHighPassHz,
    InvalidOutputGainDb,
    InvalidDelayLength,
    NonFiniteInput,
    MismatchedBufferLength,
}

impl fmt::Display for FdnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => {
                f.write_str("采样率无效：必须为 8000 Hz 至 384000 Hz 之间的有限数值")
            }
            Self::InvalidRt60 => {
                f.write_str("RT60 混响时间无效：必须为 0.05 秒至 30.0 秒之间的有限数值")
            }
            Self::InvalidHfDampingRatio => {
                f.write_str("高频阻尼衰减比例无效：必须为 0.05 至 1.0 之间的有限数值")
            }
            Self::InvalidRoomSize => {
                f.write_str("房间尺寸系数无效：必须为 0.25 至 1.35 之间的有限数值")
            }
            Self::InvalidPreDelayMs => {
                f.write_str("预延迟时间无效：必须为 0.0 ms 至 250.0 ms 之间的有限数值")
            }
            Self::InvalidMix => f.write_str("干湿比无效：必须为 0.0 至 1.0 之间的有限数值"),
            Self::InvalidStereoWidth => {
                f.write_str("立体声宽度无效：必须为 0.0 至 2.0 之间的有限数值")
            }
            Self::InvalidInputLowPassHz => {
                f.write_str("输入低通截止频率无效：必须大于 20 Hz 且小于奈奎斯特频率")
            }
            Self::InvalidInputHighPassHz => {
                f.write_str("输入高通截止频率无效：必须大于等于 5 Hz 且低于低通截止频率")
            }
            Self::InvalidOutputGainDb => {
                f.write_str("输出增益无效：必须为 -48.0 dB 至 +24.0 dB 之间的有限数值")
            }
            Self::InvalidDelayLength => f.write_str("延迟线长度无效：超出可支持的栈上定长缓冲范围"),
            Self::NonFiniteInput => f.write_str("检测到非有限音频输入采样（NaN 或无穷大）"),
            Self::MismatchedBufferLength => f.write_str("输入与输出缓冲区长度不一致"),
        }
    }
}

impl Error for FdnError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FdnPreset {
    TightRoom,
    WarmStudio,
    ConcertHall,
    Cathedral,
    BrightPlate,
    DarkChamber,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FdnConfig {
    pub sample_rate_hz: f64,
    pub rt60_seconds: f64,
    pub hf_damping_ratio: f64,
    pub room_size: f64,
    pub pre_delay_ms: f64,
    pub mix: f64,
    pub stereo_width: f64,
    pub input_low_pass_hz: f64,
    pub input_high_pass_hz: f64,
    pub output_gain_db: f64,
    pub strict_finite_input: bool,
    pub dc_blocker_enabled: bool,
}

impl Default for FdnConfig {
    fn default() -> Self {
        Self::default_studio()
    }
}

impl FdnConfig {
    pub fn default_studio() -> Self {
        Self {
            sample_rate_hz: 48000.0,
            rt60_seconds: 1.8,
            hf_damping_ratio: 0.45,
            room_size: 1.0,
            pre_delay_ms: 14.0,
            mix: 0.35,
            stereo_width: 1.0,
            input_low_pass_hz: 11000.0,
            input_high_pass_hz: 80.0,
            output_gain_db: 0.0,
            strict_finite_input: false,
            dc_blocker_enabled: true,
        }
    }

    pub fn from_preset(preset: FdnPreset, sample_rate_hz: f64) -> Self {
        let max_lp = (sample_rate_hz * 0.45).max(200.0);
        let (rt60, damping, room, pre_delay, mix, width, lp, hp, gain_db) = match preset {
            FdnPreset::TightRoom => (0.55, 0.55, 0.55, 4.0, 0.25, 0.85, 9500.0, 110.0, 0.0),
            FdnPreset::WarmStudio => (1.6, 0.42, 0.88, 12.0, 0.32, 1.0, 8200.0, 90.0, 0.0),
            FdnPreset::ConcertHall => (2.8, 0.38, 1.15, 22.0, 0.42, 1.25, 10500.0, 65.0, -1.0),
            FdnPreset::Cathedral => (5.5, 0.28, 1.32, 30.0, 0.5, 1.4, 7200.0, 55.0, -2.0),
            FdnPreset::BrightPlate => (2.2, 0.78, 0.78, 6.0, 0.38, 1.15, 14500.0, 160.0, -0.5),
            FdnPreset::DarkChamber => (2.4, 0.22, 1.05, 18.0, 0.4, 0.95, 4800.0, 75.0, 0.0),
        };
        let clamped_lp = clamp_f64(lp, 100.0, max_lp);
        let clamped_hp = clamp_f64(hp, 5.0, (clamped_lp * 0.5).max(5.0));
        Self {
            sample_rate_hz,
            rt60_seconds: rt60,
            hf_damping_ratio: damping,
            room_size: room,
            pre_delay_ms: pre_delay,
            mix,
            stereo_width: width,
            input_low_pass_hz: clamped_lp,
            input_high_pass_hz: clamped_hp,
            output_gain_db: gain_db,
            strict_finite_input: false,
            dc_blocker_enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), FdnError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(FdnError::InvalidSampleRate);
        }
        if !self.rt60_seconds.is_finite()
            || self.rt60_seconds < MIN_RT60_SECONDS
            || self.rt60_seconds > MAX_RT60_SECONDS
        {
            return Err(FdnError::InvalidRt60);
        }
        if !self.hf_damping_ratio.is_finite()
            || self.hf_damping_ratio < MIN_HF_DAMPING_RATIO
            || self.hf_damping_ratio > MAX_HF_DAMPING_RATIO
        {
            return Err(FdnError::InvalidHfDampingRatio);
        }
        if !self.room_size.is_finite()
            || self.room_size < MIN_ROOM_SIZE
            || self.room_size > MAX_ROOM_SIZE
        {
            return Err(FdnError::InvalidRoomSize);
        }
        if !self.pre_delay_ms.is_finite()
            || self.pre_delay_ms < 0.0
            || self.pre_delay_ms > MAX_PRE_DELAY_MS
        {
            return Err(FdnError::InvalidPreDelayMs);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(FdnError::InvalidMix);
        }
        if !self.stereo_width.is_finite() || self.stereo_width < 0.0 || self.stereo_width > 2.0 {
            return Err(FdnError::InvalidStereoWidth);
        }
        let nyquist = self.sample_rate_hz * 0.5;
        if !self.input_low_pass_hz.is_finite()
            || self.input_low_pass_hz <= 20.0
            || self.input_low_pass_hz >= nyquist
        {
            return Err(FdnError::InvalidInputLowPassHz);
        }
        if !self.input_high_pass_hz.is_finite()
            || self.input_high_pass_hz < 5.0
            || self.input_high_pass_hz >= self.input_low_pass_hz
        {
            return Err(FdnError::InvalidInputHighPassHz);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(FdnError::InvalidOutputGainDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelCoefficients {
    pub delay_samples: usize,
    pub dc_gain: f32,
    pub nyquist_gain: f32,
    pub damping_pole: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FdnTelemetry {
    pub frames_processed: u64,
    pub sanitized_samples: u64,
    pub denormals_flushed: u64,
    pub peak_output_abs: f32,
    pub energy_sum_sq: f64,
    pub clipped_samples: u64,
}

#[derive(Debug, Clone, Copy)]
struct DelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
    delay_samples: usize,
}

impl DelayLine {
    fn new(delay_samples: usize) -> Self {
        let clamped = delay_samples.clamp(1, MAX_DELAY_SAMPLES - 1);
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
            delay_samples: clamped,
        }
    }

    fn set_delay_samples(&mut self, delay_samples: usize) {
        self.delay_samples = delay_samples.clamp(1, MAX_DELAY_SAMPLES - 1);
    }

    fn clear(&mut self) {
        let mut i = 0;
        while i < MAX_DELAY_SAMPLES {
            self.buffer[i] = 0.0;
            i += 1;
        }
        self.write_pos = 0;
    }

    fn read(&self) -> f32 {
        let read_pos =
            (self.write_pos + MAX_DELAY_SAMPLES - self.delay_samples) % MAX_DELAY_SAMPLES;
        self.buffer[read_pos]
    }

    fn push(&mut self, sample: f32) {
        self.buffer[self.write_pos] = sample;
        self.write_pos += 1;
        if self.write_pos >= MAX_DELAY_SAMPLES {
            self.write_pos = 0;
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct PreDelayLine {
    buffer: [f32; MAX_PRE_DELAY_SAMPLES],
    write_pos: usize,
    delay_samples: usize,
}

impl PreDelayLine {
    fn new(delay_samples: usize) -> Self {
        let clamped = delay_samples.min(MAX_PRE_DELAY_SAMPLES - 1);
        Self {
            buffer: [0.0; MAX_PRE_DELAY_SAMPLES],
            write_pos: 0,
            delay_samples: clamped,
        }
    }

    fn set_delay_samples(&mut self, delay_samples: usize) {
        self.delay_samples = delay_samples.min(MAX_PRE_DELAY_SAMPLES - 1);
    }

    fn clear(&mut self) {
        let mut i = 0;
        while i < MAX_PRE_DELAY_SAMPLES {
            self.buffer[i] = 0.0;
            i += 1;
        }
        self.write_pos = 0;
    }

    fn process(&mut self, input: f32) -> f32 {
        if self.delay_samples == 0 {
            return input;
        }
        let read_pos =
            (self.write_pos + MAX_PRE_DELAY_SAMPLES - self.delay_samples) % MAX_PRE_DELAY_SAMPLES;
        let out = self.buffer[read_pos];
        self.buffer[self.write_pos] = input;
        self.write_pos += 1;
        if self.write_pos >= MAX_PRE_DELAY_SAMPLES {
            self.write_pos = 0;
        }
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct AbsorptiveFilter {
    dc_gain: f32,
    pole: f32,
    state: f32,
}

impl AbsorptiveFilter {
    fn new(dc_gain: f32, pole: f32) -> Self {
        Self {
            dc_gain,
            pole,
            state: 0.0,
        }
    }

    fn set_coeffs(&mut self, dc_gain: f32, pole: f32) {
        self.dc_gain = dc_gain;
        self.pole = pole;
    }

    fn clear(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, input: f32) -> (f32, bool) {
        let scale = 1.0 - self.pole;
        let y = self.dc_gain * (scale * input) + self.pole * self.state;
        let (clean, flushed) = flush_denormal_flag(y);
        self.state = clean;
        (clean, flushed)
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowPass {
    alpha: f32,
    state: f32,
}

impl OnePoleLowPass {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let alpha = one_pole_alpha(cutoff_hz, sample_rate_hz);
        Self { alpha, state: 0.0 }
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        self.alpha = one_pole_alpha(cutoff_hz, sample_rate_hz);
    }

    fn clear(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, input: f32) -> (f32, bool) {
        let y = self.alpha * input + (1.0 - self.alpha) * self.state;
        let (clean, flushed) = flush_denormal_flag(y);
        self.state = clean;
        (clean, flushed)
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHighPass {
    coeff: f32,
    prev_in: f32,
    prev_out: f32,
}

impl OnePoleHighPass {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let coeff = high_pass_coeff(cutoff_hz, sample_rate_hz);
        Self {
            coeff,
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        self.coeff = high_pass_coeff(cutoff_hz, sample_rate_hz);
    }

    fn clear(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f32) -> (f32, bool) {
        let y = self.coeff * (self.prev_out + input - self.prev_in);
        let (clean, flushed) = flush_denormal_flag(y);
        self.prev_in = input;
        self.prev_out = clean;
        (clean, flushed)
    }
}

#[derive(Debug, Clone)]
pub struct FdnHadamardReverb {
    config: FdnConfig,
    delay_lines: [DelayLine; CHANNEL_COUNT],
    filters: [AbsorptiveFilter; CHANNEL_COUNT],
    coeffs: [ChannelCoefficients; CHANNEL_COUNT],
    pre_delay_left: PreDelayLine,
    pre_delay_right: PreDelayLine,
    in_lp_left: OnePoleLowPass,
    in_lp_right: OnePoleLowPass,
    in_hp_left: OnePoleHighPass,
    in_hp_right: OnePoleHighPass,
    dc_block_left: OnePoleHighPass,
    dc_block_right: OnePoleHighPass,
    output_gain_linear: f32,
    telemetry: FdnTelemetry,
}

impl FdnHadamardReverb {
    pub fn new(config: FdnConfig) -> Result<Self, FdnError> {
        config.validate()?;
        let delays = compute_coprime_delays(config.sample_rate_hz, config.room_size);
        let mut coeffs = [ChannelCoefficients {
            delay_samples: MIN_DELAY_SAMPLES,
            dc_gain: 0.0,
            nyquist_gain: 0.0,
            damping_pole: 0.0,
        }; CHANNEL_COUNT];
        let mut delay_lines = [DelayLine::new(MIN_DELAY_SAMPLES); CHANNEL_COUNT];
        let mut filters = [AbsorptiveFilter::new(0.0, 0.0); CHANNEL_COUNT];

        let mut i = 0;
        while i < CHANNEL_COUNT {
            let c = compute_rt60_channel_coeffs(
                delays[i],
                config.sample_rate_hz,
                config.rt60_seconds,
                config.hf_damping_ratio,
            )?;
            coeffs[i] = c;
            delay_lines[i] = DelayLine::new(delays[i]);
            filters[i] = AbsorptiveFilter::new(c.dc_gain, c.damping_pole);
            i += 1;
        }

        let pre_delay_samples = ms_to_samples(config.pre_delay_ms, config.sample_rate_hz)
            .min(MAX_PRE_DELAY_SAMPLES - 1);
        let output_gain_linear = db_to_linear(config.output_gain_db) as f32;

        Ok(Self {
            config,
            delay_lines,
            filters,
            coeffs,
            pre_delay_left: PreDelayLine::new(pre_delay_samples),
            pre_delay_right: PreDelayLine::new(pre_delay_samples),
            in_lp_left: OnePoleLowPass::new(config.input_low_pass_hz, config.sample_rate_hz),
            in_lp_right: OnePoleLowPass::new(config.input_low_pass_hz, config.sample_rate_hz),
            in_hp_left: OnePoleHighPass::new(config.input_high_pass_hz, config.sample_rate_hz),
            in_hp_right: OnePoleHighPass::new(config.input_high_pass_hz, config.sample_rate_hz),
            dc_block_left: OnePoleHighPass::new(15.0, config.sample_rate_hz),
            dc_block_right: OnePoleHighPass::new(15.0, config.sample_rate_hz),
            output_gain_linear,
            telemetry: FdnTelemetry::default(),
        })
    }

    pub fn from_preset(preset: FdnPreset, sample_rate_hz: f64) -> Result<Self, FdnError> {
        let cfg = FdnConfig::from_preset(preset, sample_rate_hz);
        Self::new(cfg)
    }

    pub fn set_config(&mut self, config: FdnConfig) -> Result<(), FdnError> {
        config.validate()?;
        let delays = compute_coprime_delays(config.sample_rate_hz, config.room_size);
        let mut i = 0;
        while i < CHANNEL_COUNT {
            let c = compute_rt60_channel_coeffs(
                delays[i],
                config.sample_rate_hz,
                config.rt60_seconds,
                config.hf_damping_ratio,
            )?;
            self.coeffs[i] = c;
            self.delay_lines[i].set_delay_samples(delays[i]);
            self.filters[i].set_coeffs(c.dc_gain, c.damping_pole);
            i += 1;
        }
        let pre_delay_samples = ms_to_samples(config.pre_delay_ms, config.sample_rate_hz)
            .min(MAX_PRE_DELAY_SAMPLES - 1);
        self.pre_delay_left.set_delay_samples(pre_delay_samples);
        self.pre_delay_right.set_delay_samples(pre_delay_samples);
        self.in_lp_left
            .set_cutoff(config.input_low_pass_hz, config.sample_rate_hz);
        self.in_lp_right
            .set_cutoff(config.input_low_pass_hz, config.sample_rate_hz);
        self.in_hp_left
            .set_cutoff(config.input_high_pass_hz, config.sample_rate_hz);
        self.in_hp_right
            .set_cutoff(config.input_high_pass_hz, config.sample_rate_hz);
        self.dc_block_left.set_cutoff(15.0, config.sample_rate_hz);
        self.dc_block_right.set_cutoff(15.0, config.sample_rate_hz);
        self.output_gain_linear = db_to_linear(config.output_gain_db) as f32;
        self.config = config;
        Ok(())
    }

    pub fn config(&self) -> FdnConfig {
        self.config
    }

    pub fn channel_coefficients(&self) -> [ChannelCoefficients; CHANNEL_COUNT] {
        self.coeffs
    }

    pub fn delay_lengths(&self) -> [usize; CHANNEL_COUNT] {
        let mut out = [0usize; CHANNEL_COUNT];
        let mut i = 0;
        while i < CHANNEL_COUNT {
            out[i] = self.coeffs[i].delay_samples;
            i += 1;
        }
        out
    }

    pub fn telemetry(&self) -> FdnTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        let mut i = 0;
        while i < CHANNEL_COUNT {
            self.delay_lines[i].clear();
            self.filters[i].clear();
            i += 1;
        }
        self.pre_delay_left.clear();
        self.pre_delay_right.clear();
        self.in_lp_left.clear();
        self.in_lp_right.clear();
        self.in_hp_left.clear();
        self.in_hp_right.clear();
        self.dc_block_left.clear();
        self.dc_block_right.clear();
        self.telemetry = FdnTelemetry::default();
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> Result<(f32, f32), FdnError> {
        let (dry_l, bad_l) = sanitize_f32(left);
        let (dry_r, bad_r) = sanitize_f32(right);
        if self.config.strict_finite_input && (bad_l || bad_r) {
            return Err(FdnError::NonFiniteInput);
        }
        if bad_l {
            self.telemetry.sanitized_samples += 1;
        }
        if bad_r {
            self.telemetry.sanitized_samples += 1;
        }

        let (hp_l, f0) = self.in_hp_left.process(dry_l);
        let (hp_r, f1) = self.in_hp_right.process(dry_r);
        let (lp_l, f2) = self.in_lp_left.process(hp_l);
        let (lp_r, f3) = self.in_lp_right.process(hp_r);
        if f0 {
            self.telemetry.denormals_flushed += 1;
        }
        if f1 {
            self.telemetry.denormals_flushed += 1;
        }
        if f2 {
            self.telemetry.denormals_flushed += 1;
        }
        if f3 {
            self.telemetry.denormals_flushed += 1;
        }

        let inj_l = self.pre_delay_left.process(lp_l);
        let inj_r = self.pre_delay_right.process(lp_r);

        let mut tapped = [0.0f32; CHANNEL_COUNT];
        let mut i = 0;
        while i < CHANNEL_COUNT {
            let (filtered, flushed) = self.filters[i].process(self.delay_lines[i].read());
            if flushed {
                self.telemetry.denormals_flushed += 1;
            }
            tapped[i] = filtered;
            i += 1;
        }

        let mut wet_l = (tapped[0] + tapped[2] + tapped[4] + tapped[6]) * 0.5;
        let mut wet_r = (tapped[1] + tapped[3] + tapped[5] + tapped[7]) * 0.5;

        if self.config.dc_blocker_enabled {
            let (dl, f_dl) = self.dc_block_left.process(wet_l);
            let (dr, f_dr) = self.dc_block_right.process(wet_r);
            if f_dl {
                self.telemetry.denormals_flushed += 1;
            }
            if f_dr {
                self.telemetry.denormals_flushed += 1;
            }
            wet_l = dl;
            wet_r = dr;
        }

        let mid = 0.5 * (wet_l + wet_r);
        let side = 0.5 * (wet_l - wet_r) * (self.config.stereo_width as f32);
        let spread_l = mid + side;
        let spread_r = mid - side;

        let mut mixed = tapped;
        fwht_8_normalized_f32(&mut mixed);

        let inj_scale = INV_SQRT_8_F32 * 1.4142135;
        let inputs = [
            inj_l * inj_scale,
            inj_r * inj_scale,
            -inj_l * inj_scale,
            -inj_r * inj_scale,
            inj_l * inj_scale,
            -inj_r * inj_scale,
            -inj_l * inj_scale,
            inj_r * inj_scale,
        ];

        i = 0;
        while i < CHANNEL_COUNT {
            let (clean, flushed) = flush_denormal_flag(mixed[i] + inputs[i]);
            if flushed {
                self.telemetry.denormals_flushed += 1;
            }
            self.delay_lines[i].push(clean);
            i += 1;
        }

        let mix = self.config.mix as f32;
        let dry_gain = 1.0 - mix;
        let mut out_l = (dry_l * dry_gain + spread_l * mix) * self.output_gain_linear;
        let mut out_r = (dry_r * dry_gain + spread_r * mix) * self.output_gain_linear;

        let (ol, fl) = sanitize_f32(out_l);
        let (or, fr) = sanitize_f32(out_r);
        out_l = ol;
        out_r = or;
        if fl {
            self.telemetry.sanitized_samples += 1;
        }
        if fr {
            self.telemetry.sanitized_samples += 1;
        }

        let abs_l = out_l.abs();
        let abs_r = out_r.abs();
        if abs_l > self.telemetry.peak_output_abs {
            self.telemetry.peak_output_abs = abs_l;
        }
        if abs_r > self.telemetry.peak_output_abs {
            self.telemetry.peak_output_abs = abs_r;
        }
        if abs_l > 1.0 {
            self.telemetry.clipped_samples += 1;
        }
        if abs_r > 1.0 {
            self.telemetry.clipped_samples += 1;
        }
        self.telemetry.energy_sum_sq +=
            (out_l as f64) * (out_l as f64) + (out_r as f64) * (out_r as f64);
        self.telemetry.frames_processed += 1;

        Ok((out_l, out_r))
    }

    pub fn process_stereo_buffer(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), FdnError> {
        if left.len() != right.len() {
            return Err(FdnError::MismatchedBufferLength);
        }
        let mut i = 0;
        while i < left.len() {
            let (out_l, out_r) = self.process_frame(left[i], right[i])?;
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }

    pub fn process_mono_to_stereo(
        &mut self,
        input: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), FdnError> {
        if input.len() != out_left.len() || input.len() != out_right.len() {
            return Err(FdnError::MismatchedBufferLength);
        }
        let mut i = 0;
        while i < input.len() {
            let (l, r) = self.process_frame(input[i], input[i])?;
            out_left[i] = l;
            out_right[i] = r;
            i += 1;
        }
        Ok(())
    }
}

pub fn fwht_8_normalized_f32(values: &mut [f32; CHANNEL_COUNT]) {
    let mut i = 0;
    while i < CHANNEL_COUNT {
        let a = values[i];
        let b = values[i + 1];
        values[i] = a + b;
        values[i + 1] = a - b;
        i += 2;
    }
    i = 0;
    while i < CHANNEL_COUNT {
        let a0 = values[i];
        let b0 = values[i + 2];
        values[i] = a0 + b0;
        values[i + 2] = a0 - b0;
        let a1 = values[i + 1];
        let b1 = values[i + 3];
        values[i + 1] = a1 + b1;
        values[i + 3] = a1 - b1;
        i += 4;
    }
    let mut j = 0;
    while j < 4 {
        let a = values[j];
        let b = values[j + 4];
        values[j] = (a + b) * INV_SQRT_8_F32;
        values[j + 4] = (a - b) * INV_SQRT_8_F32;
        j += 1;
    }
}

pub fn fwht_8_normalized_f64(values: &mut [f64; CHANNEL_COUNT]) {
    let mut i = 0;
    while i < CHANNEL_COUNT {
        let a = values[i];
        let b = values[i + 1];
        values[i] = a + b;
        values[i + 1] = a - b;
        i += 2;
    }
    i = 0;
    while i < CHANNEL_COUNT {
        let a0 = values[i];
        let b0 = values[i + 2];
        values[i] = a0 + b0;
        values[i + 2] = a0 - b0;
        let a1 = values[i + 1];
        let b1 = values[i + 3];
        values[i + 1] = a1 + b1;
        values[i + 3] = a1 - b1;
        i += 4;
    }
    let mut j = 0;
    while j < 4 {
        let a = values[j];
        let b = values[j + 4];
        values[j] = (a + b) * INV_SQRT_8_F64;
        values[j + 4] = (a - b) * INV_SQRT_8_F64;
        j += 1;
    }
}

pub fn hadamard_8_entry(row: usize, col: usize) -> f64 {
    let parity = ((row & col) & 7).count_ones() & 1;
    if parity == 0 {
        INV_SQRT_8_F64
    } else {
        -INV_SQRT_8_F64
    }
}

pub fn compute_rt60_channel_coeffs(
    delay_samples: usize,
    sample_rate_hz: f64,
    rt60_seconds: f64,
    hf_damping_ratio: f64,
) -> Result<ChannelCoefficients, FdnError> {
    if delay_samples == 0 || delay_samples >= MAX_DELAY_SAMPLES {
        return Err(FdnError::InvalidDelayLength);
    }
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(FdnError::InvalidSampleRate);
    }
    if !rt60_seconds.is_finite()
        || rt60_seconds < MIN_RT60_SECONDS
        || rt60_seconds > MAX_RT60_SECONDS
    {
        return Err(FdnError::InvalidRt60);
    }
    if !hf_damping_ratio.is_finite()
        || hf_damping_ratio < MIN_HF_DAMPING_RATIO
        || hf_damping_ratio > MAX_HF_DAMPING_RATIO
    {
        return Err(FdnError::InvalidHfDampingRatio);
    }

    let delay_sec = (delay_samples as f64) / sample_rate_hz;
    let dc_gain = clamp_f64(pow10_f64(-3.0 * delay_sec / rt60_seconds), 0.0, 0.999999);
    let rt60_nyq = (rt60_seconds * hf_damping_ratio).max(0.01);
    let nyquist_gain = clamp_f64(pow10_f64(-3.0 * delay_sec / rt60_nyq), 0.0, dc_gain);
    let ratio = if dc_gain > 1.0e-12 {
        clamp_f64(nyquist_gain / dc_gain, 0.001, 1.0)
    } else {
        1.0
    };
    let damping_pole = clamp_f64((1.0 - ratio) / (1.0 + ratio), 0.0, 0.999);

    Ok(ChannelCoefficients {
        delay_samples,
        dc_gain: dc_gain as f32,
        nyquist_gain: nyquist_gain as f32,
        damping_pole: damping_pole as f32,
    })
}

pub fn verify_delay_lines_coprime(delays: &[usize; CHANNEL_COUNT]) -> bool {
    let mut i = 0;
    while i < CHANNEL_COUNT {
        if delays[i] == 0 {
            return false;
        }
        let mut j = i + 1;
        while j < CHANNEL_COUNT {
            if delays[i] == delays[j] || gcd_usize(delays[i], delays[j]) != 1 {
                return false;
            }
            j += 1;
        }
        i += 1;
    }
    true
}

pub fn compute_coprime_delays(sample_rate_hz: f64, room_size: f64) -> [usize; CHANNEL_COUNT] {
    let sr_scale = clamp_f64(sample_rate_hz / 48000.0, 0.25, 2.0);
    let size_scale = clamp_f64(room_size, MIN_ROOM_SIZE, MAX_ROOM_SIZE);
    let total_scale = sr_scale * size_scale;
    let mut out = [MIN_DELAY_SAMPLES; CHANNEL_COUNT];
    let max_usable = MAX_DELAY_SAMPLES - 2;
    let mut i = 0;
    while i < CHANNEL_COUNT {
        let raw = ((BASE_DELAYS_48K[i] as f64) * total_scale + 0.5) as usize;
        let target = raw.clamp(MIN_DELAY_SAMPLES, max_usable);
        let chosen = nearest_unused_prime(target, MIN_DELAY_SAMPLES, max_usable, &out, i);
        out[i] = chosen;
        i += 1;
    }
    out
}

fn nearest_unused_prime(
    target: usize,
    min_v: usize,
    max_v: usize,
    used: &[usize; CHANNEL_COUNT],
    used_len: usize,
) -> usize {
    let mut offset = 0;
    while offset < max_v {
        if target + offset <= max_v {
            let cand = target + offset;
            if is_prime_usize(cand) && !contains_usize(used, used_len, cand) {
                return cand;
            }
        }
        if offset > 0 && target >= min_v + offset {
            let cand = target - offset;
            if is_prime_usize(cand) && !contains_usize(used, used_len, cand) {
                return cand;
            }
        }
        offset += 1;
    }
    target.clamp(min_v, max_v)
}

fn contains_usize(arr: &[usize; CHANNEL_COUNT], len: usize, val: usize) -> bool {
    let mut i = 0;
    while i < len {
        if arr[i] == val {
            return true;
        }
        i += 1;
    }
    false
}

fn is_prime_usize(n: usize) -> bool {
    if n < 2 {
        return false;
    }
    if n == 2 || n == 3 {
        return true;
    }
    if n.is_multiple_of(2) || n.is_multiple_of(3) {
        return false;
    }
    let mut d = 5;
    while d * d <= n {
        if n.is_multiple_of(d) || n.is_multiple_of(d + 2) {
            return false;
        }
        d += 6;
    }
    true
}

fn gcd_usize(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn sanitize_f32(x: f32) -> (f32, bool) {
    if x.is_finite() {
        (x, false)
    } else {
        (0.0, true)
    }
}

fn flush_denormal_flag(x: f32) -> (f32, bool) {
    if x != 0.0 && x.abs() < DENORMAL_THRESHOLD {
        (0.0, true)
    } else {
        (x, false)
    }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn ms_to_samples(ms: f64, sample_rate_hz: f64) -> usize {
    let raw = ms * 0.001 * sample_rate_hz;
    if !raw.is_finite() || raw <= 0.0 {
        return 0;
    }
    (raw + 0.5) as usize
}

fn one_pole_alpha(cutoff_hz: f64, sample_rate_hz: f64) -> f32 {
    let ratio = clamp_f64(cutoff_hz / sample_rate_hz, 1.0e-6, 0.49);
    let coeff = 1.0 - exp_f64(-2.0 * PI_F64 * ratio);
    clamp_f64(coeff, 0.0, 1.0) as f32
}

fn high_pass_coeff(cutoff_hz: f64, sample_rate_hz: f64) -> f32 {
    let ratio = clamp_f64(cutoff_hz / sample_rate_hz, 1.0e-6, 0.49);
    let coeff = exp_f64(-2.0 * PI_F64 * ratio);
    clamp_f64(coeff, 0.0, 0.99995) as f32
}

fn db_to_linear(db: f64) -> f64 {
    pow10_f64(db / 20.0)
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10_F64)
}

fn exp_f64(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -745.0 {
        return 0.0;
    }
    let raw_k = x / LN_2_F64;
    let k = if raw_k >= 0.0 {
        (raw_k + 0.5) as i32
    } else {
        (raw_k - 0.5) as i32
    };
    let kf = k as f64;
    let r = x - kf * LN_2_F64;

    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 24 {
        term *= r / (n as f64);
        sum += term;
        if term.abs() < 1.0e-16 {
            break;
        }
        n += 1;
    }

    scale_pow2_f64(sum, k)
}

fn scale_pow2_f64(mut val: f64, mut exp: i32) -> f64 {
    while exp > 0 {
        let step = if exp > 30 { 30 } else { exp };
        val *= (1u64 << (step as u32)) as f64;
        exp -= step;
    }
    while exp < 0 {
        let step = if -exp > 30 { 30 } else { -exp };
        val /= (1u64 << (step as u32)) as f64;
        exp += step;
    }
    val
}

#[cfg(test)]
mod tests;
