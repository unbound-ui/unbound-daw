use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_CUTOFF_HZ: f32 = 150.0;
const MAX_CUTOFF_HZ: f32 = 4_000.0;
const MAX_ITD_US: f32 = 1_000.0;
const MAX_SPEAKER_ANGLE_DEG: f32 = 90.0;
const MAX_SHELF_BOOST_DB: f32 = 6.0;
const MAX_OUTPUT_GAIN: f32 = 2.0;
const MAX_DELAY_SAMPLES: usize = 512;
const DEFAULT_HEAD_RADIUS_M: f32 = 0.0875;
const DEFAULT_SPEED_OF_SOUND_MPS: f32 = 343.0;
const PI_F64: f64 = core::f64::consts::PI;
const TWO_PI_F64: f64 = 2.0 * core::f64::consts::PI;
const HALF_PI_F64: f64 = core::f64::consts::FRAC_PI_2;
const LN2_F64: f64 = core::f64::consts::LN_2;
const LN10_F64: f64 = core::f64::consts::LN_10;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const DEFAULT_SMOOTH_MS: f64 = 5.0;
const DEFAULT_SHELF_HZ: f64 = 2_000.0;
const DEFAULT_SHELF_SLOPE: f64 = 0.7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfeedPreset {
    ChuMoy,
    JanMeier,
    StudioReference,
    WideStage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfeedError {
    InvalidSampleRate,
    InvalidCrossfeedLevel,
    InvalidCutoffFrequency,
    InvalidItd,
    InvalidSpeakerAngle,
    InvalidShelfBoost,
    InvalidOutputGain,
    InvalidWetMix,
    InvalidHeadGeometry,
    InvalidBufferLength,
    NonFiniteSample,
}

impl CrossfeedError {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 384000 赫兹之间",
            Self::InvalidCrossfeedLevel => "串扰强度无效，必须在 0 至 1 之间",
            Self::InvalidCutoffFrequency => "截止频率无效，必须为有限正数且低于奈奎斯特安全上限",
            Self::InvalidItd => "耳间延迟无效，必须在 0 至 1000 微秒之间",
            Self::InvalidSpeakerAngle => "扬声器夹角无效，必须在 0 至 90 度之间",
            Self::InvalidShelfBoost => "高频补偿增益无效，必须在 0 至 6 分贝之间",
            Self::InvalidOutputGain => "输出增益无效，必须在 0 至 2 之间",
            Self::InvalidWetMix => "干湿比无效，必须在 0 至 1 之间",
            Self::InvalidHeadGeometry => "头围半径或声速参数无效，必须为有限正数",
            Self::InvalidBufferLength => "音频缓冲区长度不匹配",
            Self::NonFiniteSample => "检测到非有限音频采样值",
        }
    }
}

impl fmt::Display for CrossfeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl core::error::Error for CrossfeedError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfeedConfig {
    pub sample_rate_hz: f32,
    pub crossfeed_level: f32,
    pub cutoff_hz: f32,
    pub itd_us: f32,
    pub speaker_angle_deg: f32,
    pub high_shelf_boost_db: f32,
    pub output_gain: f32,
    pub wet_mix: f32,
    pub bypass: bool,
}

impl CrossfeedConfig {
    pub fn from_preset(
        preset: CrossfeedPreset,
        sample_rate_hz: f32,
    ) -> Result<Self, CrossfeedError> {
        let cfg = match preset {
            CrossfeedPreset::ChuMoy => Self {
                sample_rate_hz,
                crossfeed_level: 0.5,
                cutoff_hz: 700.0,
                itd_us: 260.0,
                speaker_angle_deg: 30.0,
                high_shelf_boost_db: 1.5,
                output_gain: 1.0,
                wet_mix: 1.0,
                bypass: false,
            },
            CrossfeedPreset::JanMeier => Self {
                sample_rate_hz,
                crossfeed_level: 0.34,
                cutoff_hz: 650.0,
                itd_us: 280.0,
                speaker_angle_deg: 30.0,
                high_shelf_boost_db: 1.0,
                output_gain: 1.0,
                wet_mix: 1.0,
                bypass: false,
            },
            CrossfeedPreset::StudioReference => Self {
                sample_rate_hz,
                crossfeed_level: 0.42,
                cutoff_hz: 900.0,
                itd_us: 220.0,
                speaker_angle_deg: 30.0,
                high_shelf_boost_db: 0.5,
                output_gain: 1.0,
                wet_mix: 1.0,
                bypass: false,
            },
            CrossfeedPreset::WideStage => Self {
                sample_rate_hz,
                crossfeed_level: 0.38,
                cutoff_hz: 800.0,
                itd_us: 320.0,
                speaker_angle_deg: 45.0,
                high_shelf_boost_db: 1.2,
                output_gain: 1.0,
                wet_mix: 1.0,
                bypass: false,
            },
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), CrossfeedError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(CrossfeedError::InvalidSampleRate);
        }
        if !self.crossfeed_level.is_finite()
            || self.crossfeed_level < 0.0
            || self.crossfeed_level > 1.0
        {
            return Err(CrossfeedError::InvalidCrossfeedLevel);
        }
        let nyquist_guard = self.sample_rate_hz * 0.45;
        let max_cutoff = if MAX_CUTOFF_HZ < nyquist_guard {
            MAX_CUTOFF_HZ
        } else {
            nyquist_guard
        };
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz > max_cutoff
        {
            return Err(CrossfeedError::InvalidCutoffFrequency);
        }
        if !self.itd_us.is_finite() || self.itd_us < 0.0 || self.itd_us > MAX_ITD_US {
            return Err(CrossfeedError::InvalidItd);
        }
        if !self.speaker_angle_deg.is_finite()
            || self.speaker_angle_deg < 0.0
            || self.speaker_angle_deg > MAX_SPEAKER_ANGLE_DEG
        {
            return Err(CrossfeedError::InvalidSpeakerAngle);
        }
        if !self.high_shelf_boost_db.is_finite()
            || self.high_shelf_boost_db < 0.0
            || self.high_shelf_boost_db > MAX_SHELF_BOOST_DB
        {
            return Err(CrossfeedError::InvalidShelfBoost);
        }
        if !self.output_gain.is_finite()
            || self.output_gain < 0.0
            || self.output_gain > MAX_OUTPUT_GAIN
        {
            return Err(CrossfeedError::InvalidOutputGain);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(CrossfeedError::InvalidWetMix);
        }
        Ok(())
    }

    pub fn default_head_radius_m() -> f32 {
        DEFAULT_HEAD_RADIUS_M
    }

    pub fn default_speed_of_sound_mps() -> f32 {
        DEFAULT_SPEED_OF_SOUND_MPS
    }

    pub fn woodworth_itd_us(
        speaker_angle_deg: f32,
        head_radius_m: f32,
        speed_of_sound_mps: f32,
    ) -> Result<f32, CrossfeedError> {
        if !speaker_angle_deg.is_finite()
            || speaker_angle_deg < 0.0
            || speaker_angle_deg > MAX_SPEAKER_ANGLE_DEG
        {
            return Err(CrossfeedError::InvalidSpeakerAngle);
        }
        if !head_radius_m.is_finite()
            || head_radius_m <= 0.0
            || !speed_of_sound_mps.is_finite()
            || speed_of_sound_mps <= 0.0
        {
            return Err(CrossfeedError::InvalidHeadGeometry);
        }
        let theta = (speaker_angle_deg as f64) * PI_F64 / 180.0;
        let itd_sec =
            ((head_radius_m as f64) / (speed_of_sound_mps as f64)) * (theta + core_sin(theta));
        let itd_us = (itd_sec * 1_000_000.0) as f32;
        if !itd_us.is_finite() || itd_us > MAX_ITD_US {
            return Err(CrossfeedError::InvalidItd);
        }
        Ok(itd_us)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CrossfeedTelemetry {
    pub frames_processed: u64,
    pub effective_itd_samples: f32,
    pub peak_left: f32,
    pub peak_right: f32,
    pub crossfeed_energy_ratio: f32,
    pub non_finite_sanitized: u64,
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowpass {
    alpha: f64,
    z1: f64,
}

impl OnePoleLowpass {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let mut s = Self {
            alpha: 1.0,
            z1: 0.0,
        };
        s.set_cutoff(cutoff_hz, sample_rate_hz);
        s
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let clamped = clamp_f64(cutoff_hz, 20.0, sample_rate_hz * 0.45);
        let x = -TWO_PI_F64 * clamped / sample_rate_hz;
        self.alpha = clamp_f64(1.0 - core_exp(x), 0.0, 1.0);
    }

    fn process(&mut self, input: f64) -> f64 {
        self.z1 += self.alpha * (input - self.z1);
        if abs_f64(self.z1) < DENORMAL_THRESHOLD {
            self.z1 = 0.0;
        }
        self.z1
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct HighShelfBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl HighShelfBiquad {
    fn new(freq_hz: f64, gain_db: f64, sample_rate_hz: f64) -> Self {
        let mut s = Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        };
        s.set_params(freq_hz, gain_db, sample_rate_hz);
        s
    }

    fn set_params(&mut self, freq_hz: f64, gain_db: f64, sample_rate_hz: f64) {
        if abs_f64(gain_db) < 1.0e-6 {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }
        let clamped_freq = clamp_f64(freq_hz, 20.0, sample_rate_hz * 0.45);
        let a = core_pow10(gain_db / 40.0);
        let w0 = TWO_PI_F64 * clamped_freq / sample_rate_hz;
        let cos_w0 = core_cos(w0);
        let sin_w0 = core_sin(w0);
        let alpha = (sin_w0 * 0.5) * core_sqrt(2.0 / DEFAULT_SHELF_SLOPE);
        let two_sqrt_a_alpha = 2.0 * core_sqrt(a) * alpha;
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        if abs_f64(a0) < 1.0e-12 {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }
        let inv_a0 = 1.0 / a0;
        self.b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha) * inv_a0;
        self.b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0) * inv_a0;
        self.b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0;
        self.a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0) * inv_a0;
        self.a2 = ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        let next_z1 = self.b1 * input - self.a1 * out + self.z2;
        let next_z2 = self.b2 * input - self.a2 * out;
        self.z1 = if abs_f64(next_z1) < DENORMAL_THRESHOLD {
            0.0
        } else {
            next_z1
        };
        self.z2 = if abs_f64(next_z2) < DENORMAL_THRESHOLD {
            0.0
        } else {
            next_z2
        };
        out
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, smooth_ms: f64, sample_rate_hz: f64) -> Self {
        let mut s = Self {
            current: initial,
            target: initial,
            coeff: 1.0,
        };
        s.set_time(smooth_ms, sample_rate_hz);
        s
    }

    fn set_time(&mut self, smooth_ms: f64, sample_rate_hz: f64) {
        let samples = (smooth_ms * 0.001) * sample_rate_hz;
        if samples <= 1.0 {
            self.coeff = 1.0;
        } else {
            self.coeff = clamp_f64(1.0 - core_exp(-1.0 / samples), 0.0, 1.0);
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    fn next(&mut self) -> f64 {
        self.current += self.coeff * (self.target - self.current);
        if abs_f64(self.target - self.current) < 1.0e-9 {
            self.current = self.target;
        }
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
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
        let mut i = 0;
        while i < MAX_DELAY_SAMPLES {
            self.buffer[i] = 0.0;
            i += 1;
        }
        self.write_pos = 0;
    }

    fn push(&mut self, sample: f32) {
        self.buffer[self.write_pos] = sample;
        self.write_pos += 1;
        if self.write_pos >= MAX_DELAY_SAMPLES {
            self.write_pos = 0;
        }
    }

    fn read_fractional(&self, delay_samples: f64) -> f64 {
        let max_d = (MAX_DELAY_SAMPLES - 3) as f64;
        let d = clamp_f64(delay_samples, 0.0, max_d);
        let d_int = d as usize;
        let frac = d - (d_int as f64);
        let newest = if self.write_pos == 0 {
            MAX_DELAY_SAMPLES - 1
        } else {
            self.write_pos - 1
        };
        let i1 = wrap_back(newest, d_int);
        if d_int == 0 && frac < 1.0e-9 {
            return self.buffer[i1] as f64;
        }
        let i0 = if d_int == 0 {
            i1
        } else {
            wrap_back(newest, d_int - 1)
        };
        let i2 = wrap_back(newest, d_int + 1);
        let i3 = wrap_back(newest, d_int + 2);
        let y0 = self.buffer[i0] as f64;
        let y1 = self.buffer[i1] as f64;
        let y2 = self.buffer[i2] as f64;
        let y3 = self.buffer[i3] as f64;
        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        ((c3 * frac + c2) * frac + c1) * frac + c0
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BinauralCrossfeedProcessor {
    config: CrossfeedConfig,
    delay_left: FractionalDelayLine,
    delay_right: FractionalDelayLine,
    lp_left_to_right: OnePoleLowpass,
    lp_right_to_left: OnePoleLowpass,
    shelf_left: HighShelfBiquad,
    shelf_right: HighShelfBiquad,
    crossfeed_smoother: OnePoleSmoother,
    itd_samples_smoother: OnePoleSmoother,
    gain_smoother: OnePoleSmoother,
    wet_smoother: OnePoleSmoother,
    telemetry: CrossfeedTelemetry,
    energy_cross_acc: f64,
    energy_total_acc: f64,
}

impl BinauralCrossfeedProcessor {
    pub fn new(config: CrossfeedConfig) -> Result<Self, CrossfeedError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        let itd_samples = Self::compute_itd_samples(&config);
        Ok(Self {
            config,
            delay_left: FractionalDelayLine::new(),
            delay_right: FractionalDelayLine::new(),
            lp_left_to_right: OnePoleLowpass::new(config.cutoff_hz as f64, sr),
            lp_right_to_left: OnePoleLowpass::new(config.cutoff_hz as f64, sr),
            shelf_left: HighShelfBiquad::new(
                DEFAULT_SHELF_HZ,
                config.high_shelf_boost_db as f64,
                sr,
            ),
            shelf_right: HighShelfBiquad::new(
                DEFAULT_SHELF_HZ,
                config.high_shelf_boost_db as f64,
                sr,
            ),
            crossfeed_smoother: OnePoleSmoother::new(
                config.crossfeed_level as f64,
                DEFAULT_SMOOTH_MS,
                sr,
            ),
            itd_samples_smoother: OnePoleSmoother::new(itd_samples, DEFAULT_SMOOTH_MS, sr),
            gain_smoother: OnePoleSmoother::new(config.output_gain as f64, DEFAULT_SMOOTH_MS, sr),
            wet_smoother: OnePoleSmoother::new(config.wet_mix as f64, DEFAULT_SMOOTH_MS, sr),
            telemetry: CrossfeedTelemetry::default(),
            energy_cross_acc: 0.0,
            energy_total_acc: 0.0,
        })
    }

    pub fn from_preset(
        preset: CrossfeedPreset,
        sample_rate_hz: f32,
    ) -> Result<Self, CrossfeedError> {
        let cfg = CrossfeedConfig::from_preset(preset, sample_rate_hz)?;
        Self::new(cfg)
    }

    pub fn config(&self) -> CrossfeedConfig {
        self.config
    }

    pub fn set_config(&mut self, config: CrossfeedConfig) -> Result<(), CrossfeedError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        let sample_rate_changed =
            abs_f32(self.config.sample_rate_hz - config.sample_rate_hz) > 1.0e-3;
        self.config = config;
        self.lp_left_to_right
            .set_cutoff(config.cutoff_hz as f64, sr);
        self.lp_right_to_left
            .set_cutoff(config.cutoff_hz as f64, sr);
        self.shelf_left
            .set_params(DEFAULT_SHELF_HZ, config.high_shelf_boost_db as f64, sr);
        self.shelf_right
            .set_params(DEFAULT_SHELF_HZ, config.high_shelf_boost_db as f64, sr);
        let itd_samples = Self::compute_itd_samples(&config);
        if sample_rate_changed {
            self.crossfeed_smoother.set_time(DEFAULT_SMOOTH_MS, sr);
            self.itd_samples_smoother.set_time(DEFAULT_SMOOTH_MS, sr);
            self.gain_smoother.set_time(DEFAULT_SMOOTH_MS, sr);
            self.wet_smoother.set_time(DEFAULT_SMOOTH_MS, sr);
            self.delay_left.reset();
            self.delay_right.reset();
            self.lp_left_to_right.reset();
            self.lp_right_to_left.reset();
            self.shelf_left.reset();
            self.shelf_right.reset();
            self.itd_samples_smoother.snap(itd_samples);
        } else {
            self.itd_samples_smoother.set_target(itd_samples);
        }
        self.crossfeed_smoother
            .set_target(config.crossfeed_level as f64);
        self.gain_smoother.set_target(config.output_gain as f64);
        self.wet_smoother.set_target(config.wet_mix as f64);
        Ok(())
    }

    pub fn set_preset(&mut self, preset: CrossfeedPreset) -> Result<(), CrossfeedError> {
        let cfg = CrossfeedConfig::from_preset(preset, self.config.sample_rate_hz)?;
        self.set_config(cfg)
    }

    pub fn reset(&mut self) {
        self.delay_left.reset();
        self.delay_right.reset();
        self.lp_left_to_right.reset();
        self.lp_right_to_left.reset();
        self.shelf_left.reset();
        self.shelf_right.reset();
        self.crossfeed_smoother
            .snap(self.config.crossfeed_level as f64);
        self.itd_samples_smoother
            .snap(Self::compute_itd_samples(&self.config));
        self.gain_smoother.snap(self.config.output_gain as f64);
        self.wet_smoother.snap(self.config.wet_mix as f64);
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = if left.is_finite() {
            left
        } else {
            self.telemetry.non_finite_sanitized =
                self.telemetry.non_finite_sanitized.saturating_add(1);
            0.0
        };
        let in_r = if right.is_finite() {
            right
        } else {
            self.telemetry.non_finite_sanitized =
                self.telemetry.non_finite_sanitized.saturating_add(1);
            0.0
        };

        let cf = self.crossfeed_smoother.next();
        let itd_samples = self.itd_samples_smoother.next();
        let gain = self.gain_smoother.next();
        let wet = self.wet_smoother.next();

        self.delay_left.push(in_l);
        self.delay_right.push(in_r);

        let delayed_l = self.delay_left.read_fractional(itd_samples);
        let delayed_r = self.delay_right.read_fractional(itd_samples);

        let cross_to_r = self.lp_left_to_right.process(delayed_l) * (0.5 * cf);
        let cross_to_l = self.lp_right_to_left.process(delayed_r) * (0.5 * cf);

        let direct_gain = 1.0 - 0.5 * cf;
        let wet_l = self
            .shelf_left
            .process((in_l as f64) * direct_gain + cross_to_l);
        let wet_r = self
            .shelf_right
            .process((in_r as f64) * direct_gain + cross_to_r);

        let (out_l_f64, out_r_f64) = if self.config.bypass {
            (in_l as f64, in_r as f64)
        } else {
            let dry = 1.0 - wet;
            (
                ((in_l as f64) * dry + wet_l * wet) * gain,
                ((in_r as f64) * dry + wet_r * wet) * gain,
            )
        };

        let out_l = if out_l_f64.is_finite() {
            out_l_f64 as f32
        } else {
            self.telemetry.non_finite_sanitized =
                self.telemetry.non_finite_sanitized.saturating_add(1);
            0.0
        };
        let out_r = if out_r_f64.is_finite() {
            out_r_f64 as f32
        } else {
            self.telemetry.non_finite_sanitized =
                self.telemetry.non_finite_sanitized.saturating_add(1);
            0.0
        };

        self.telemetry.frames_processed = self.telemetry.frames_processed.saturating_add(1);
        self.telemetry.effective_itd_samples = itd_samples as f32;
        let abs_l = abs_f32(out_l);
        let abs_r = abs_f32(out_r);
        if abs_l > self.telemetry.peak_left {
            self.telemetry.peak_left = abs_l;
        }
        if abs_r > self.telemetry.peak_right {
            self.telemetry.peak_right = abs_r;
        }
        self.energy_cross_acc += cross_to_l * cross_to_l + cross_to_r * cross_to_r;
        self.energy_total_acc += (in_l as f64) * (in_l as f64) + (in_r as f64) * (in_r as f64);
        if self.energy_total_acc > 1.0e-18 {
            self.telemetry.crossfeed_energy_ratio =
                (self.energy_cross_acc / self.energy_total_acc) as f32;
        }

        (out_l, out_r)
    }

    pub fn process_stereo_slices(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), CrossfeedError> {
        if left.len() != right.len() {
            return Err(CrossfeedError::InvalidBufferLength);
        }
        let mut i = 0;
        while i < left.len() {
            let (ol, or) = self.process_sample(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
            i += 1;
        }
        Ok(())
    }

    pub fn process_interleaved(&mut self, buffer: &mut [f32]) -> Result<(), CrossfeedError> {
        if buffer.len() % 2 != 0 {
            return Err(CrossfeedError::InvalidBufferLength);
        }
        let mut i = 0;
        while i < buffer.len() {
            let (ol, or) = self.process_sample(buffer[i], buffer[i + 1]);
            buffer[i] = ol;
            buffer[i + 1] = or;
            i += 2;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> CrossfeedTelemetry {
        self.telemetry
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = CrossfeedTelemetry::default();
        self.energy_cross_acc = 0.0;
        self.energy_total_acc = 0.0;
    }

    fn compute_itd_samples(config: &CrossfeedConfig) -> f64 {
        let angle_scale = core_sin((config.speaker_angle_deg as f64) * PI_F64 / 180.0)
            / core_sin(30.0 * PI_F64 / 180.0);
        let scaled_factor = clamp_f64(angle_scale, 0.0, 2.0);
        let base_us = (config.itd_us as f64) * (0.5 + 0.5 * scaled_factor);
        let clamped_us = clamp_f64(base_us, 0.0, MAX_ITD_US as f64);
        clamped_us * 1.0e-6 * (config.sample_rate_hz as f64)
    }
}

fn wrap_back(newest: usize, back: usize) -> usize {
    if back <= newest {
        newest - back
    } else {
        newest + MAX_DELAY_SAMPLES - back
    }
}

fn clamp_f64(v: f64, lo: f64, hi: f64) -> f64 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

fn abs_f64(v: f64) -> f64 {
    if v < 0.0 { -v } else { v }
}

fn abs_f32(v: f32) -> f32 {
    if v < 0.0 { -v } else { v }
}

fn floor_f64(x: f64) -> f64 {
    let t = (x as i64) as f64;
    if x < t { t - 1.0 } else { t }
}

fn core_sqrt(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut g = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 16 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

fn core_sin(x: f64) -> f64 {
    let k = floor_f64((x + PI_F64) / TWO_PI_F64);
    let mut r = x - k * TWO_PI_F64;
    if r > HALF_PI_F64 {
        r = PI_F64 - r;
    } else if r < -HALF_PI_F64 {
        r = -PI_F64 - r;
    }
    let r2 = r * r;
    let mut term = r;
    let mut sum = r;
    let mut n = 1;
    while n <= 9 {
        let denom = ((2 * n) * (2 * n + 1)) as f64;
        term = -term * r2 / denom;
        sum += term;
        n += 1;
    }
    sum
}

fn core_cos(x: f64) -> f64 {
    core_sin(x + HALF_PI_F64)
}

fn core_exp(x: f64) -> f64 {
    let xc = clamp_f64(x, -80.0, 80.0);
    let k_f = floor_f64(xc / LN2_F64 + 0.5);
    let r = xc - k_f * LN2_F64;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term = term * r / (n as f64);
        sum += term;
        n += 1;
    }
    let k = k_f as i32;
    let mut scale = 1.0;
    if k >= 0 {
        let mut i = 0;
        while i < k {
            scale *= 2.0;
            i += 1;
        }
    } else {
        let mut i = 0;
        let limit = -k;
        while i < limit {
            scale *= 0.5;
            i += 1;
        }
    }
    sum * scale
}

fn core_pow10(x: f64) -> f64 {
    core_exp(x * LN10_F64)
}

#[cfg(test)]
mod tests;
