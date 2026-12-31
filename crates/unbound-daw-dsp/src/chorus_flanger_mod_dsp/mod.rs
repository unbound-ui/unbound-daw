use core::f32::consts::{FRAC_PI_2, PI, TAU};
use core::fmt;

pub const MAX_DELAY_SAMPLES: usize = 4096;
pub const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
pub const MAX_VOICES: usize = 4;
pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const MIN_BASE_DELAY_MS: f32 = 0.1;
pub const MAX_BASE_DELAY_MS: f32 = 40.0;
pub const MIN_DEPTH_MS: f32 = 0.0;
pub const MAX_DEPTH_MS: f32 = 25.0;
pub const MIN_RATE_HZ: f32 = 0.01;
pub const MAX_RATE_HZ: f32 = 20.0;
pub const MAX_FEEDBACK_ABS: f32 = 0.95;
pub const MIN_OUTPUT_DRIVE: f32 = 0.1;
pub const MAX_OUTPUT_DRIVE: f32 = 4.0;
pub const MAX_THROUGH_ZERO_OFFSET_MS: f32 = 10.0;
pub const DENORMAL_THRESHOLD: f32 = 1.0e-20;
pub const MIN_READ_DELAY_SAMPLES: f32 = 2.0;
pub const MAX_READ_DELAY_SAMPLES: f32 = (MAX_DELAY_SAMPLES - 4) as f32;
const DC_BLOCK_R: f32 = 0.995;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModulationMode {
    Chorus,
    Flanger,
    Vibrato,
}

impl ModulationMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Chorus => "合唱",
            Self::Flanger => "镶边",
            Self::Vibrato => "颤音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    Cosine,
}

impl LfoWaveform {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Sine => "正弦波",
            Self::Triangle => "三角波",
            Self::Cosine => "余弦波",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChorusFlangerError {
    InvalidSampleRate,
    InvalidBaseDelayMs,
    InvalidDepthMs,
    InvalidRateHz,
    InvalidFeedback,
    InvalidMix,
    InvalidStereoSpread,
    InvalidStereoPhaseOffset,
    InvalidVoiceCount,
    InvalidOutputDrive,
    InvalidThroughZeroOffsetMs,
    DelayCapacityExceeded,
    ChannelLengthMismatch,
}

impl ChorusFlangerError {
    pub const fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间且为有限数值",
            Self::InvalidBaseDelayMs => "基础延迟无效，必须在 0.1 ms 至 40.0 ms 之间且为有限数值",
            Self::InvalidDepthMs => "调制深度无效，必须在 0.0 ms 至 25.0 ms 之间且为有限数值",
            Self::InvalidRateHz => "调制速率无效，必须在 0.01 Hz 至 20.0 Hz 之间且为有限数值",
            Self::InvalidFeedback => "反馈系数无效，必须在 -0.95 至 0.95 之间且为有限数值",
            Self::InvalidMix => "干湿混合比无效，必须在 0.0 至 1.0 之间且为有限数值",
            Self::InvalidStereoSpread => "立体声宽度无效，必须在 0.0 至 1.0 之间且为有限数值",
            Self::InvalidStereoPhaseOffset => {
                "立体声相位偏移无效，必须在 -π 至 π 弧度之间且为有限数值"
            }
            Self::InvalidVoiceCount => "声部数量无效，必须在 1 至 4 之间",
            Self::InvalidOutputDrive => "输出驱动增益无效，必须在 0.1 至 4.0 之间且为有限数值",
            Self::InvalidThroughZeroOffsetMs => {
                "过零延迟偏移无效，必须在 0.0 ms 至 10.0 ms 之间且为有限数值"
            }
            Self::DelayCapacityExceeded => "所需最大延迟样本数超出定长延迟线容量",
            Self::ChannelLengthMismatch => "左右声道缓冲长度不一致，无法执行立体声块处理",
        }
    }
}

impl fmt::Display for ChorusFlangerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for ChorusFlangerError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChorusFlangerConfig {
    pub mode: ModulationMode,
    pub waveform: LfoWaveform,
    pub base_delay_ms: f32,
    pub depth_ms: f32,
    pub rate_hz: f32,
    pub feedback: f32,
    pub mix: f32,
    pub stereo_spread: f32,
    pub stereo_phase_offset_rad: f32,
    pub voice_count: u8,
    pub invert_feedback: bool,
    pub through_zero: bool,
    pub through_zero_offset_ms: f32,
    pub output_drive: f32,
    pub dry_wet_equal_power: bool,
}

impl Default for ChorusFlangerConfig {
    fn default() -> Self {
        Self::chorus_default()
    }
}

impl ChorusFlangerConfig {
    pub const fn chorus_default() -> Self {
        Self {
            mode: ModulationMode::Chorus,
            waveform: LfoWaveform::Sine,
            base_delay_ms: 14.0,
            depth_ms: 4.5,
            rate_hz: 0.75,
            feedback: 0.22,
            mix: 0.45,
            stereo_spread: 0.85,
            stereo_phase_offset_rad: FRAC_PI_2,
            voice_count: 4,
            invert_feedback: false,
            through_zero: false,
            through_zero_offset_ms: 0.0,
            output_drive: 1.0,
            dry_wet_equal_power: true,
        }
    }

    pub const fn flanger_default() -> Self {
        Self {
            mode: ModulationMode::Flanger,
            waveform: LfoWaveform::Triangle,
            base_delay_ms: 2.6,
            depth_ms: 1.8,
            rate_hz: 0.35,
            feedback: 0.68,
            mix: 0.5,
            stereo_spread: 0.9,
            stereo_phase_offset_rad: FRAC_PI_2,
            voice_count: 2,
            invert_feedback: false,
            through_zero: false,
            through_zero_offset_ms: 0.0,
            output_drive: 1.0,
            dry_wet_equal_power: false,
        }
    }

    pub const fn through_zero_flanger() -> Self {
        Self {
            mode: ModulationMode::Flanger,
            waveform: LfoWaveform::Sine,
            base_delay_ms: 4.0,
            depth_ms: 2.2,
            rate_hz: 0.28,
            feedback: 0.55,
            mix: 0.5,
            stereo_spread: 1.0,
            stereo_phase_offset_rad: FRAC_PI_2,
            voice_count: 2,
            invert_feedback: true,
            through_zero: true,
            through_zero_offset_ms: 4.0,
            output_drive: 1.0,
            dry_wet_equal_power: false,
        }
    }

    pub const fn vibrato_default() -> Self {
        Self {
            mode: ModulationMode::Vibrato,
            waveform: LfoWaveform::Sine,
            base_delay_ms: 6.0,
            depth_ms: 2.0,
            rate_hz: 4.5,
            feedback: 0.0,
            mix: 1.0,
            stereo_spread: 0.75,
            stereo_phase_offset_rad: FRAC_PI_2,
            voice_count: 1,
            invert_feedback: false,
            through_zero: false,
            through_zero_offset_ms: 0.0,
            output_drive: 1.0,
            dry_wet_equal_power: false,
        }
    }

    pub fn validate(&self, sample_rate_hz: f32) -> Result<(), ChorusFlangerError> {
        if !sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
        {
            return Err(ChorusFlangerError::InvalidSampleRate);
        }
        if !self.base_delay_ms.is_finite()
            || !(MIN_BASE_DELAY_MS..=MAX_BASE_DELAY_MS).contains(&self.base_delay_ms)
        {
            return Err(ChorusFlangerError::InvalidBaseDelayMs);
        }
        if !self.depth_ms.is_finite() || !(MIN_DEPTH_MS..=MAX_DEPTH_MS).contains(&self.depth_ms) {
            return Err(ChorusFlangerError::InvalidDepthMs);
        }
        if !self.rate_hz.is_finite() || !(MIN_RATE_HZ..=MAX_RATE_HZ).contains(&self.rate_hz) {
            return Err(ChorusFlangerError::InvalidRateHz);
        }
        if !self.feedback.is_finite()
            || !(-MAX_FEEDBACK_ABS..=MAX_FEEDBACK_ABS).contains(&self.feedback)
        {
            return Err(ChorusFlangerError::InvalidFeedback);
        }
        if !self.mix.is_finite() || !(0.0..=1.0).contains(&self.mix) {
            return Err(ChorusFlangerError::InvalidMix);
        }
        if !self.stereo_spread.is_finite() || !(0.0..=1.0).contains(&self.stereo_spread) {
            return Err(ChorusFlangerError::InvalidStereoSpread);
        }
        if !self.stereo_phase_offset_rad.is_finite()
            || !(-PI..=PI).contains(&self.stereo_phase_offset_rad)
        {
            return Err(ChorusFlangerError::InvalidStereoPhaseOffset);
        }
        if self.voice_count == 0 || usize::from(self.voice_count) > MAX_VOICES {
            return Err(ChorusFlangerError::InvalidVoiceCount);
        }
        if !self.output_drive.is_finite()
            || !(MIN_OUTPUT_DRIVE..=MAX_OUTPUT_DRIVE).contains(&self.output_drive)
        {
            return Err(ChorusFlangerError::InvalidOutputDrive);
        }
        if !self.through_zero_offset_ms.is_finite()
            || !(0.0..=MAX_THROUGH_ZERO_OFFSET_MS).contains(&self.through_zero_offset_ms)
        {
            return Err(ChorusFlangerError::InvalidThroughZeroOffsetMs);
        }
        let max_mod_ms = self.base_delay_ms + self.depth_ms;
        let max_ref_ms = if self.through_zero {
            self.through_zero_offset_ms
        } else {
            0.0
        };
        let required_ms = if max_mod_ms > max_ref_ms {
            max_mod_ms
        } else {
            max_ref_ms
        };
        let required_samples = required_ms * 0.001 * sample_rate_hz;
        if !required_samples.is_finite() || required_samples > MAX_READ_DELAY_SAMPLES {
            return Err(ChorusFlangerError::DelayCapacityExceeded);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ChorusFlangerTelemetry {
    pub left_lfo: f32,
    pub right_lfo: f32,
    pub left_delay_samples: f32,
    pub right_delay_samples: f32,
    pub feedback_peak: f32,
    pub output_peak: f32,
    pub sanitized_event_count: u64,
    pub processed_frames: u64,
}

#[inline]
pub fn sanitize_sample(x: f32) -> (f32, bool) {
    if !x.is_finite() {
        return (0.0, true);
    }
    if x.abs() < DENORMAL_THRESHOLD {
        return (0.0, x != 0.0);
    }
    (x, false)
}

#[inline]
pub fn soft_limit(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 3.0 {
        return 1.0;
    }
    if x <= -3.0 {
        return -1.0;
    }
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}

#[inline]
pub fn wrap_unit_phase(phase: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    let mut p = phase - (phase as i32 as f32);
    if p < 0.0 {
        p += 1.0;
    }
    if p >= 1.0 {
        p -= 1.0;
    }
    p
}

#[inline]
pub fn sin_approx(radians: f32) -> f32 {
    if !radians.is_finite() {
        return 0.0;
    }
    let turns = radians / TAU;
    let wrapped = wrap_unit_phase(turns);
    let mut x = wrapped * TAU;
    if x > PI {
        x -= TAU;
    }
    if x > FRAC_PI_2 {
        x = PI - x;
    } else if x < -FRAC_PI_2 {
        x = -PI - x;
    }
    let x2 = x * x;
    let poly = 1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 * (1.0 / 5040.0)));
    (x * poly).clamp(-1.0, 1.0)
}

#[inline]
pub fn cos_approx(radians: f32) -> f32 {
    sin_approx(radians + FRAC_PI_2)
}

#[inline]
pub fn triangle_from_phase(phase_turns: f32) -> f32 {
    let p = wrap_unit_phase(phase_turns);
    if p < 0.25 {
        p * 4.0
    } else if p < 0.75 {
        2.0 - p * 4.0
    } else {
        p * 4.0 - 4.0
    }
}

#[inline]
pub fn eval_lfo(phase_turns: f32, waveform: LfoWaveform) -> f32 {
    let p = wrap_unit_phase(phase_turns);
    match waveform {
        LfoWaveform::Sine => sin_approx(p * TAU),
        LfoWaveform::Cosine => cos_approx(p * TAU),
        LfoWaveform::Triangle => triangle_from_phase(p),
    }
}

#[inline]
pub fn sqrt_approx(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut guess = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    guess = 0.5 * (guess + x / guess);
    guess = 0.5 * (guess + x / guess);
    guess = 0.5 * (guess + x / guess);
    guess
}

#[derive(Debug, Clone)]
pub struct FixedDelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
}

impl Default for FixedDelayLine {
    fn default() -> Self {
        Self::new()
    }
}

impl FixedDelayLine {
    pub const fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
        }
    }

    pub fn reset(&mut self) {
        self.buffer = [0.0; MAX_DELAY_SAMPLES];
        self.write_pos = 0;
    }

    #[inline]
    pub fn push(&mut self, sample: f32) {
        let (clean, _) = sanitize_sample(sample);
        self.buffer[self.write_pos] = clean;
        self.write_pos = (self.write_pos + 1) & DELAY_MASK;
    }

    #[inline]
    pub fn read_lagrange4(&self, delay_samples: f32) -> f32 {
        let safe_delay = if delay_samples.is_finite() {
            delay_samples.clamp(MIN_READ_DELAY_SAMPLES, MAX_READ_DELAY_SAMPLES)
        } else {
            MIN_READ_DELAY_SAMPLES
        };
        let int_delay = safe_delay as usize;
        let frac = safe_delay - int_delay as f32;
        let base = self.write_pos.wrapping_sub(int_delay);
        let y0 = self.buffer[base.wrapping_add(1) & DELAY_MASK];
        let y1 = self.buffer[base & DELAY_MASK];
        let y2 = self.buffer[base.wrapping_sub(1) & DELAY_MASK];
        let y3 = self.buffer[base.wrapping_sub(2) & DELAY_MASK];

        let dp1 = frac + 1.0;
        let dm1 = frac - 1.0;
        let dm2 = frac - 2.0;

        let c0 = (-frac * dm1 * dm2) * (1.0 / 6.0);
        let c1 = (dp1 * dm1 * dm2) * 0.5;
        let c2 = (-dp1 * frac * dm2) * 0.5;
        let c3 = (dp1 * frac * dm1) * (1.0 / 6.0);

        let value = c0 * y0 + c1 * y1 + c2 * y2 + c3 * y3;
        let (clean, _) = sanitize_sample(value);
        clean
    }
}

#[derive(Debug, Clone, Copy)]
pub struct QuadratureLfo {
    phase: f32,
    phase_inc: f32,
}

impl Default for QuadratureLfo {
    fn default() -> Self {
        Self::new()
    }
}

impl QuadratureLfo {
    pub const fn new() -> Self {
        Self {
            phase: 0.0,
            phase_inc: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    pub fn set_rate(&mut self, rate_hz: f32, sample_rate_hz: f32) {
        if rate_hz.is_finite() && sample_rate_hz.is_finite() && sample_rate_hz > 0.0 {
            self.phase_inc = (rate_hz / sample_rate_hz).clamp(0.0, 0.5);
        } else {
            self.phase_inc = 0.0;
        }
    }

    pub fn phase(&self) -> f32 {
        self.phase
    }

    #[inline]
    pub fn tick_quadrature(&mut self, waveform: LfoWaveform) -> [f32; MAX_VOICES] {
        let p = self.phase;
        let out = [
            eval_lfo(p, waveform),
            eval_lfo(p + 0.25, waveform),
            eval_lfo(p + 0.5, waveform),
            eval_lfo(p + 0.75, waveform),
        ];
        self.phase = wrap_unit_phase(p + self.phase_inc);
        out
    }

    #[inline]
    pub fn sample_at(&self, phase_offset_turns: f32, waveform: LfoWaveform) -> f32 {
        eval_lfo(self.phase + phase_offset_turns, waveform)
    }
}

#[derive(Debug, Clone)]
pub struct StereoChorusFlangerDsp {
    sample_rate_hz: f32,
    config: ChorusFlangerConfig,
    delay_left: FixedDelayLine,
    delay_right: FixedDelayLine,
    dry_delay_left: FixedDelayLine,
    dry_delay_right: FixedDelayLine,
    lfo: QuadratureLfo,
    fb_left: f32,
    fb_right: f32,
    dc_x_left: f32,
    dc_y_left: f32,
    dc_x_right: f32,
    dc_y_right: f32,
    telemetry: ChorusFlangerTelemetry,
}

impl StereoChorusFlangerDsp {
    pub fn new(
        sample_rate_hz: f32,
        config: ChorusFlangerConfig,
    ) -> Result<Self, ChorusFlangerError> {
        config.validate(sample_rate_hz)?;
        let mut lfo = QuadratureLfo::new();
        lfo.set_rate(config.rate_hz, sample_rate_hz);
        Ok(Self {
            sample_rate_hz,
            config,
            delay_left: FixedDelayLine::new(),
            delay_right: FixedDelayLine::new(),
            dry_delay_left: FixedDelayLine::new(),
            dry_delay_right: FixedDelayLine::new(),
            lfo,
            fb_left: 0.0,
            fb_right: 0.0,
            dc_x_left: 0.0,
            dc_y_left: 0.0,
            dc_x_right: 0.0,
            dc_y_right: 0.0,
            telemetry: ChorusFlangerTelemetry::default(),
        })
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), ChorusFlangerError> {
        self.config.validate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        self.lfo.set_rate(self.config.rate_hz, sample_rate_hz);
        self.reset();
        Ok(())
    }

    pub fn set_config(&mut self, config: ChorusFlangerConfig) -> Result<(), ChorusFlangerError> {
        config.validate(self.sample_rate_hz)?;
        self.config = config;
        self.lfo.set_rate(config.rate_hz, self.sample_rate_hz);
        Ok(())
    }

    pub fn config(&self) -> ChorusFlangerConfig {
        self.config
    }

    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    pub fn telemetry(&self) -> ChorusFlangerTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.delay_left.reset();
        self.delay_right.reset();
        self.dry_delay_left.reset();
        self.dry_delay_right.reset();
        self.lfo.reset();
        self.fb_left = 0.0;
        self.fb_right = 0.0;
        self.dc_x_left = 0.0;
        self.dc_y_left = 0.0;
        self.dc_x_right = 0.0;
        self.dc_y_right = 0.0;
        self.telemetry = ChorusFlangerTelemetry::default();
    }

    #[inline]
    pub fn process_frame(&mut self, in_left: f32, in_right: f32) -> (f32, f32) {
        let (x_l, san_l) = sanitize_sample(in_left);
        let (x_r, san_r) = sanitize_sample(in_right);
        if san_l {
            self.telemetry.sanitized_event_count =
                self.telemetry.sanitized_event_count.saturating_add(1);
        }
        if san_r {
            self.telemetry.sanitized_event_count =
                self.telemetry.sanitized_event_count.saturating_add(1);
        }

        let ms_to_samples = self.sample_rate_hz * 0.001;
        let base_samples = self.config.base_delay_ms * ms_to_samples;
        let depth_samples = self.config.depth_ms * ms_to_samples;
        let phase_offset_turns =
            (self.config.stereo_phase_offset_rad / TAU) * self.config.stereo_spread;
        let voices = usize::from(self.config.voice_count.clamp(1, MAX_VOICES as u8));
        let inv_voices = 1.0 / (voices as f32);

        let base_phase = self.lfo.phase();
        let quad = self.lfo.tick_quadrature(self.config.waveform);

        let fb_sign = if self.config.invert_feedback {
            -1.0
        } else {
            1.0
        };
        let fb_gain = self
            .config
            .feedback
            .clamp(-MAX_FEEDBACK_ABS, MAX_FEEDBACK_ABS)
            * fb_sign;

        let drive_l = soft_limit(x_l + self.fb_left * fb_gain);
        let drive_r = soft_limit(x_r + self.fb_right * fb_gain);
        self.delay_left.push(drive_l);
        self.delay_right.push(drive_r);
        self.dry_delay_left.push(x_l);
        self.dry_delay_right.push(x_r);

        let mut wet_l = 0.0;
        let mut wet_r = 0.0;
        let mut first_delay_l = MIN_READ_DELAY_SAMPLES;
        let mut first_delay_r = MIN_READ_DELAY_SAMPLES;
        let mut first_lfo_r = quad[0];

        for voice_idx in 0..voices {
            let lfo_l = quad[voice_idx];
            let voice_offset_turns = (voice_idx as f32) * 0.25 + phase_offset_turns;
            let lfo_r = eval_lfo(base_phase + voice_offset_turns, self.config.waveform);

            let delay_l = (base_samples + depth_samples * lfo_l)
                .clamp(MIN_READ_DELAY_SAMPLES, MAX_READ_DELAY_SAMPLES);
            let delay_r = (base_samples + depth_samples * lfo_r)
                .clamp(MIN_READ_DELAY_SAMPLES, MAX_READ_DELAY_SAMPLES);

            if voice_idx == 0 {
                first_delay_l = delay_l;
                first_delay_r = delay_r;
                first_lfo_r = lfo_r;
            }

            wet_l += self.delay_left.read_lagrange4(delay_l);
            wet_r += self.delay_right.read_lagrange4(delay_r);
        }

        wet_l *= inv_voices;
        wet_r *= inv_voices;

        let dc_out_l = wet_l - self.dc_x_left + DC_BLOCK_R * self.dc_y_left;
        self.dc_x_left = wet_l;
        let (clean_dc_l, _) = sanitize_sample(dc_out_l);
        self.dc_y_left = clean_dc_l;

        let dc_out_r = wet_r - self.dc_x_right + DC_BLOCK_R * self.dc_y_right;
        self.dc_x_right = wet_r;
        let (clean_dc_r, _) = sanitize_sample(dc_out_r);
        self.dc_y_right = clean_dc_r;

        self.fb_left = soft_limit(self.dc_y_left);
        self.fb_right = soft_limit(self.dc_y_right);

        let fb_peak = self.fb_left.abs().max(self.fb_right.abs());
        if fb_peak > self.telemetry.feedback_peak {
            self.telemetry.feedback_peak = fb_peak;
        }

        let (dry_l, dry_r) = if self.config.through_zero {
            let tz_samples = (self.config.through_zero_offset_ms * ms_to_samples)
                .clamp(MIN_READ_DELAY_SAMPLES, MAX_READ_DELAY_SAMPLES);
            (
                self.dry_delay_left.read_lagrange4(tz_samples),
                self.dry_delay_right.read_lagrange4(tz_samples),
            )
        } else {
            (x_l, x_r)
        };

        let mix = self.config.mix.clamp(0.0, 1.0);
        let (dry_gain, wet_gain) = match self.config.mode {
            ModulationMode::Vibrato => (0.0, 1.0),
            ModulationMode::Chorus | ModulationMode::Flanger => {
                if self.config.dry_wet_equal_power {
                    (sqrt_approx(1.0 - mix), sqrt_approx(mix))
                } else {
                    (1.0 - mix, mix)
                }
            }
        };

        let raw_out_l = (dry_l * dry_gain + wet_l * wet_gain) * self.config.output_drive;
        let raw_out_r = (dry_r * dry_gain + wet_r * wet_gain) * self.config.output_drive;

        let (out_l, san_out_l) = sanitize_sample(soft_limit(raw_out_l));
        let (out_r, san_out_r) = sanitize_sample(soft_limit(raw_out_r));
        if san_out_l {
            self.telemetry.sanitized_event_count =
                self.telemetry.sanitized_event_count.saturating_add(1);
        }
        if san_out_r {
            self.telemetry.sanitized_event_count =
                self.telemetry.sanitized_event_count.saturating_add(1);
        }

        let out_peak = out_l.abs().max(out_r.abs());
        if out_peak > self.telemetry.output_peak {
            self.telemetry.output_peak = out_peak;
        }

        self.telemetry.left_lfo = quad[0];
        self.telemetry.right_lfo = first_lfo_r;
        self.telemetry.left_delay_samples = first_delay_l;
        self.telemetry.right_delay_samples = first_delay_r;
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), ChorusFlangerError> {
        if left.len() != right.len() {
            return Err(ChorusFlangerError::ChannelLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
