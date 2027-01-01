use core::fmt;

const VOICE_COUNT: usize = 3;
const MAX_DELAY_SAMPLES: usize = 2048;
const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384000.0;
const MIN_BASE_DELAY_MS: f32 = 1.0;
const MAX_BASE_DELAY_MS: f32 = 25.0;
const MIN_DEPTH_MS: f32 = 0.0;
const MAX_DEPTH_MS: f32 = 12.0;
const MIN_SLOW_RATE_HZ: f32 = 0.05;
const MAX_SLOW_RATE_HZ: f32 = 5.0;
const MIN_FAST_RATE_HZ: f32 = 1.0;
const MAX_FAST_RATE_HZ: f32 = 12.0;
const MIN_UNIT: f32 = 0.0;
const MAX_UNIT: f32 = 1.0;
const MAX_FEEDBACK: f32 = 0.75;
const MIN_CUTOFF_HZ: f32 = 500.0;
const MAX_CUTOFF_HZ: f32 = 18000.0;
const MIN_HP_CUTOFF_HZ: f32 = 20.0;
const MAX_HP_CUTOFF_HZ: f32 = 600.0;
const MAX_BBD_DRIVE: f32 = 3.0;
const MAX_SMOOTH_MS: f32 = 500.0;
const MAX_NYQUIST_RATIO: f32 = 0.45;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const PI: f32 = core::f32::consts::PI;
const TAU: f32 = core::f32::consts::TAU;
const PHASE_STEP_120: f32 = TAU / 3.0;
const VOICE_GAIN_TRI: f32 = 0.57735026;
const VOICE_GAIN_DUAL: f32 = 0.70710677;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnsembleMode {
    TriEnsemble,
    WideDimension,
    DualVintage,
    VibratoOnly,
}

impl EnsembleMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TriEnsemble => "经典三声部合唱矩阵",
            Self::WideDimension => "宽声场维度合唱",
            Self::DualVintage => "复古双声部反相合唱",
            Self::VibratoOnly => "纯颤音相位调制",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChorusError {
    NonFiniteParameter,
    InvalidSampleRate,
    InvalidBaseDelayMs,
    InvalidDepthMs,
    DelayExceedsBuffer,
    InvalidSlowRateHz,
    InvalidFastRateHz,
    InvalidFastModDepth,
    InvalidStereoWidth,
    InvalidFeedback,
    InvalidBbdCutoffHz,
    InvalidHighPassHz,
    InvalidBbdDrive,
    InvalidPhaseOffsetDeg,
    InvalidSmoothingMs,
    InvalidMix,
}

impl ChorusError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::NonFiniteParameter => "参数包含非有限浮点数",
            Self::InvalidSampleRate => "采样率超出有效范围（8000 至 384000 赫兹）",
            Self::InvalidBaseDelayMs => "基准延迟时间超出有效范围（1.0 至 25.0 毫秒）",
            Self::InvalidDepthMs => "调制深度超出有效范围（0.0 至 12.0 毫秒）",
            Self::DelayExceedsBuffer => "基准延迟与调制深度之和超出缓冲区上限",
            Self::InvalidSlowRateHz => "慢速低频振荡器频率超出有效范围（0.05 至 5.0 赫兹）",
            Self::InvalidFastRateHz => "快速颤音振荡器频率超出有效范围（1.0 至 12.0 赫兹）",
            Self::InvalidFastModDepth => "快速颤音调制比例超出有效范围（0.0 至 1.0）",
            Self::InvalidStereoWidth => "立体声宽度超出有效范围（0.0 至 1.0）",
            Self::InvalidFeedback => "反馈系数超出有效范围（0.0 至 0.75）",
            Self::InvalidBbdCutoffHz => "斗链低通截止频率超出有效范围",
            Self::InvalidHighPassHz => "高通截止频率超出有效范围",
            Self::InvalidBbdDrive => "模拟饱和驱动超出有效范围（0.0 至 3.0）",
            Self::InvalidPhaseOffsetDeg => "相位偏移角度超出有效范围（-180 至 180 度）",
            Self::InvalidSmoothingMs => "参数平滑时间超出有效范围（0.0 至 500.0 毫秒）",
            Self::InvalidMix => "干湿比超出有效范围（0.0 至 1.0）",
        }
    }
}

impl fmt::Display for ChorusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChorusConfig {
    pub sample_rate_hz: f32,
    pub mode: EnsembleMode,
    pub base_delay_ms: f32,
    pub depth_ms: f32,
    pub slow_rate_hz: f32,
    pub fast_rate_hz: f32,
    pub fast_mod_depth: f32,
    pub stereo_width: f32,
    pub feedback: f32,
    pub bbd_cutoff_hz: f32,
    pub hp_cutoff_hz: f32,
    pub bbd_drive: f32,
    pub phase_offset_deg: f32,
    pub invert_wet_polarity: bool,
    pub smoothing_ms: f32,
    pub mix: f32,
    pub bypassed: bool,
}

impl ChorusConfig {
    pub fn default_with_rate(sample_rate_hz: f32) -> Result<Self, ChorusError> {
        let cfg = Self {
            sample_rate_hz,
            mode: EnsembleMode::TriEnsemble,
            base_delay_ms: 6.5,
            depth_ms: 2.8,
            slow_rate_hz: 0.65,
            fast_rate_hz: 5.4,
            fast_mod_depth: 0.22,
            stereo_width: 0.85,
            feedback: 0.12,
            bbd_cutoff_hz: 6800.0,
            hp_cutoff_hz: 90.0,
            bbd_drive: 0.35,
            phase_offset_deg: 0.0,
            invert_wet_polarity: false,
            smoothing_ms: 15.0,
            mix: 0.5,
            bypassed: false,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), ChorusError> {
        if !self.sample_rate_hz.is_finite()
            || !self.base_delay_ms.is_finite()
            || !self.depth_ms.is_finite()
            || !self.slow_rate_hz.is_finite()
            || !self.fast_rate_hz.is_finite()
            || !self.fast_mod_depth.is_finite()
            || !self.stereo_width.is_finite()
            || !self.feedback.is_finite()
            || !self.bbd_cutoff_hz.is_finite()
            || !self.hp_cutoff_hz.is_finite()
            || !self.bbd_drive.is_finite()
            || !self.phase_offset_deg.is_finite()
            || !self.smoothing_ms.is_finite()
            || !self.mix.is_finite()
        {
            return Err(ChorusError::NonFiniteParameter);
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(ChorusError::InvalidSampleRate);
        }
        if self.base_delay_ms < MIN_BASE_DELAY_MS || self.base_delay_ms > MAX_BASE_DELAY_MS {
            return Err(ChorusError::InvalidBaseDelayMs);
        }
        if self.depth_ms < MIN_DEPTH_MS || self.depth_ms > MAX_DEPTH_MS {
            return Err(ChorusError::InvalidDepthMs);
        }
        let max_buffer_ms = (MAX_DELAY_SAMPLES - 4) as f32 * 1000.0 / self.sample_rate_hz;
        let max_needed_ms = self.base_delay_ms + self.depth_ms;
        if max_needed_ms > max_buffer_ms {
            return Err(ChorusError::DelayExceedsBuffer);
        }
        if self.base_delay_ms - self.depth_ms < 0.2 {
            return Err(ChorusError::DelayExceedsBuffer);
        }
        if self.slow_rate_hz < MIN_SLOW_RATE_HZ || self.slow_rate_hz > MAX_SLOW_RATE_HZ {
            return Err(ChorusError::InvalidSlowRateHz);
        }
        if self.fast_rate_hz < MIN_FAST_RATE_HZ || self.fast_rate_hz > MAX_FAST_RATE_HZ {
            return Err(ChorusError::InvalidFastRateHz);
        }
        if self.fast_mod_depth < MIN_UNIT || self.fast_mod_depth > MAX_UNIT {
            return Err(ChorusError::InvalidFastModDepth);
        }
        if self.stereo_width < MIN_UNIT || self.stereo_width > MAX_UNIT {
            return Err(ChorusError::InvalidStereoWidth);
        }
        if self.feedback < MIN_UNIT || self.feedback > MAX_FEEDBACK {
            return Err(ChorusError::InvalidFeedback);
        }
        let nyquist_limit = self.sample_rate_hz * MAX_NYQUIST_RATIO;
        let lp_limit = if nyquist_limit < MAX_CUTOFF_HZ {
            nyquist_limit
        } else {
            MAX_CUTOFF_HZ
        };
        if self.bbd_cutoff_hz < MIN_CUTOFF_HZ || self.bbd_cutoff_hz > lp_limit {
            return Err(ChorusError::InvalidBbdCutoffHz);
        }
        let hp_limit = if nyquist_limit < MAX_HP_CUTOFF_HZ {
            nyquist_limit
        } else {
            MAX_HP_CUTOFF_HZ
        };
        if self.hp_cutoff_hz < MIN_HP_CUTOFF_HZ || self.hp_cutoff_hz > hp_limit {
            return Err(ChorusError::InvalidHighPassHz);
        }
        if self.bbd_drive < MIN_UNIT || self.bbd_drive > MAX_BBD_DRIVE {
            return Err(ChorusError::InvalidBbdDrive);
        }
        if self.phase_offset_deg < -180.0 || self.phase_offset_deg > 180.0 {
            return Err(ChorusError::InvalidPhaseOffsetDeg);
        }
        if self.smoothing_ms < MIN_UNIT || self.smoothing_ms > MAX_SMOOTH_MS {
            return Err(ChorusError::InvalidSmoothingMs);
        }
        if self.mix < MIN_UNIT || self.mix > MAX_UNIT {
            return Err(ChorusError::InvalidMix);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChorusTelemetry {
    pub frames_processed: u64,
    pub sanitized_samples: u64,
    pub slow_lfo_phases_rad: [f32; VOICE_COUNT],
    pub fast_lfo_phases_rad: [f32; VOICE_COUNT],
    pub effective_delay_ms: [f32; VOICE_COUNT],
    pub peak_wet_left: f32,
    pub peak_wet_right: f32,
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

#[derive(Clone, Copy)]
struct DelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
}

impl DelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        let mut idx = 0;
        while idx < MAX_DELAY_SAMPLES {
            self.buffer[idx] = 0.0;
            idx += 1;
        }
        self.write_pos = 0;
    }

    fn write(&mut self, sample: f32) {
        self.buffer[self.write_pos] = flush_denormal(sample);
        self.write_pos += 1;
        if self.write_pos >= MAX_DELAY_SAMPLES {
            self.write_pos = 0;
        }
    }

    fn read_cubic(&self, delay_samples: f32) -> f32 {
        let max_delay = (MAX_DELAY_SAMPLES - 3) as f32;
        let d = clamp_f32(delay_samples, 1.0, max_delay);
        let d_int = d as usize;
        let frac = d - d_int as f32;
        let base = (self.write_pos + MAX_DELAY_SAMPLES - d_int) % MAX_DELAY_SAMPLES;
        let i0 = (base + 1) % MAX_DELAY_SAMPLES;
        let i1 = base;
        let i2 = (base + MAX_DELAY_SAMPLES - 1) % MAX_DELAY_SAMPLES;
        let i3 = (base + MAX_DELAY_SAMPLES - 2) % MAX_DELAY_SAMPLES;
        let y0 = self.buffer[i0];
        let y1 = self.buffer[i1];
        let y2 = self.buffer[i2];
        let y3 = self.buffer[i3];
        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        flush_denormal(((c3 * frac + c2) * frac + c1) * frac + c0)
    }
}

pub struct VintageChorusEnsembleDsp {
    config: ChorusConfig,
    delay_lines: [DelayLine; VOICE_COUNT],
    voice_feedback: [f32; VOICE_COUNT],
    lp_filters: [OnePoleFilter; VOICE_COUNT],
    hp_filters: [OnePoleFilter; VOICE_COUNT],
    slow_phase: f32,
    fast_phase: f32,
    last_slow_phases: [f32; VOICE_COUNT],
    last_fast_phases: [f32; VOICE_COUNT],
    last_delay_ms: [f32; VOICE_COUNT],
    depth_smoother: ParamSmoother,
    width_smoother: ParamSmoother,
    feedback_smoother: ParamSmoother,
    mix_smoother: ParamSmoother,
    frames_processed: u64,
    sanitized_samples: u64,
    peak_wet_left: f32,
    peak_wet_right: f32,
}

impl VintageChorusEnsembleDsp {
    pub fn new(config: ChorusConfig) -> Result<Self, ChorusError> {
        config.validate()?;
        let mut lp_filters = [OnePoleFilter::new(); VOICE_COUNT];
        let mut hp_filters = [OnePoleFilter::new(); VOICE_COUNT];
        let mut idx = 0;
        while idx < VOICE_COUNT {
            lp_filters[idx].set_cutoff(config.sample_rate_hz, config.bbd_cutoff_hz);
            hp_filters[idx].set_cutoff(config.sample_rate_hz, config.hp_cutoff_hz);
            idx += 1;
        }
        let mut depth_smoother = ParamSmoother::new(config.depth_ms);
        let mut width_smoother = ParamSmoother::new(config.stereo_width);
        let mut feedback_smoother = ParamSmoother::new(config.feedback);
        let mut mix_smoother = ParamSmoother::new(config.mix);
        depth_smoother.configure(config.sample_rate_hz, config.smoothing_ms);
        width_smoother.configure(config.sample_rate_hz, config.smoothing_ms);
        feedback_smoother.configure(config.sample_rate_hz, config.smoothing_ms);
        mix_smoother.configure(config.sample_rate_hz, config.smoothing_ms);
        Ok(Self {
            config,
            delay_lines: [DelayLine::new(); VOICE_COUNT],
            voice_feedback: [0.0; VOICE_COUNT],
            lp_filters,
            hp_filters,
            slow_phase: 0.0,
            fast_phase: 0.0,
            last_slow_phases: [0.0, PHASE_STEP_120, PHASE_STEP_120 * 2.0],
            last_fast_phases: [0.0, PHASE_STEP_120, PHASE_STEP_120 * 2.0],
            last_delay_ms: [config.base_delay_ms; VOICE_COUNT],
            depth_smoother,
            width_smoother,
            feedback_smoother,
            mix_smoother,
            frames_processed: 0,
            sanitized_samples: 0,
            peak_wet_left: 0.0,
            peak_wet_right: 0.0,
        })
    }

    pub fn config(&self) -> ChorusConfig {
        self.config
    }

    pub fn update_config(&mut self, config: ChorusConfig) -> Result<(), ChorusError> {
        config.validate()?;
        let mut idx = 0;
        while idx < VOICE_COUNT {
            self.lp_filters[idx].set_cutoff(config.sample_rate_hz, config.bbd_cutoff_hz);
            self.hp_filters[idx].set_cutoff(config.sample_rate_hz, config.hp_cutoff_hz);
            idx += 1;
        }
        self.depth_smoother
            .configure(config.sample_rate_hz, config.smoothing_ms);
        self.width_smoother
            .configure(config.sample_rate_hz, config.smoothing_ms);
        self.feedback_smoother
            .configure(config.sample_rate_hz, config.smoothing_ms);
        self.mix_smoother
            .configure(config.sample_rate_hz, config.smoothing_ms);
        self.depth_smoother.set_target(config.depth_ms);
        self.width_smoother.set_target(config.stereo_width);
        self.feedback_smoother.set_target(config.feedback);
        self.mix_smoother.set_target(config.mix);
        self.config = config;
        Ok(())
    }

    pub fn snap_smoothing(&mut self) {
        self.depth_smoother.snap();
        self.width_smoother.snap();
        self.feedback_smoother.snap();
        self.mix_smoother.snap();
    }

    pub fn reset(&mut self) {
        let mut idx = 0;
        while idx < VOICE_COUNT {
            self.delay_lines[idx].reset();
            self.voice_feedback[idx] = 0.0;
            self.lp_filters[idx].reset();
            self.hp_filters[idx].reset();
            self.last_delay_ms[idx] = self.config.base_delay_ms;
            idx += 1;
        }
        self.slow_phase = 0.0;
        self.fast_phase = 0.0;
        self.last_slow_phases = [0.0, PHASE_STEP_120, PHASE_STEP_120 * 2.0];
        self.last_fast_phases = [0.0, PHASE_STEP_120, PHASE_STEP_120 * 2.0];
        self.frames_processed = 0;
        self.sanitized_samples = 0;
        self.peak_wet_left = 0.0;
        self.peak_wet_right = 0.0;
        self.snap_smoothing();
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = self.sanitize_input(left);
        let in_r = self.sanitize_input(right);
        if self.config.bypassed {
            self.frames_processed = self.frames_processed.saturating_add(1);
            return (in_l, in_r);
        }
        let depth_ms = self.depth_smoother.next();
        let width = self.width_smoother.next();
        let fb = self.feedback_smoother.next();
        let mix = self.mix_smoother.next();
        let sr = self.config.sample_rate_hz;
        let ms_to_samples = sr * 0.001;
        let phase_bias = self.config.phase_offset_deg * (PI / 180.0);
        let drive = 1.0 + self.config.bbd_drive;
        let polarity = if self.config.invert_wet_polarity {
            -1.0
        } else {
            1.0
        };
        let voice_inputs = [in_l, 0.5 * (in_l + in_r), in_r];
        let mut voices = [0.0; VOICE_COUNT];
        let fast_mix = self.config.fast_mod_depth;
        let slow_mix = 1.0 - fast_mix * 0.5;
        let mut idx = 0;
        while idx < VOICE_COUNT {
            let voice_offset = match self.config.mode {
                EnsembleMode::DualVintage => {
                    if idx == 0 {
                        0.0
                    } else if idx == 1 {
                        PI
                    } else {
                        0.0
                    }
                }
                _ => PHASE_STEP_120 * idx as f32,
            };
            let s_phase = wrap_phase(self.slow_phase + voice_offset + phase_bias);
            let f_phase = wrap_phase(self.fast_phase + voice_offset * 1.15 - phase_bias);
            self.last_slow_phases[idx] = s_phase;
            self.last_fast_phases[idx] = f_phase;
            let lfo_val = slow_mix * sin_approx(s_phase) + fast_mix * 0.5 * sin_approx(f_phase);
            let mod_delay_ms = clamp_f32(self.config.base_delay_ms + depth_ms * lfo_val, 0.2, 40.0);
            self.last_delay_ms[idx] = mod_delay_ms;
            let delay_samples = mod_delay_ms * ms_to_samples;
            let write_sample = flush_denormal(voice_inputs[idx] + self.voice_feedback[idx] * fb);
            self.delay_lines[idx].write(write_sample);
            let raw_delayed = self.delay_lines[idx].read_cubic(delay_samples);
            let shaped_lp = self.lp_filters[idx].process_lp(raw_delayed);
            let shaped_hp = self.hp_filters[idx].process_hp(shaped_lp);
            let saturated = if self.config.bbd_drive > 0.0 {
                soft_tanh(shaped_hp * drive) / soft_tanh(drive)
            } else {
                shaped_hp
            };
            self.voice_feedback[idx] = flush_denormal(saturated);
            voices[idx] = flush_denormal(saturated);
            idx += 1;
        }
        let (mat_l, mat_r) = match self.config.mode {
            EnsembleMode::TriEnsemble => (
                (voices[0] * 0.92 + voices[1] * 0.58 + voices[2] * 0.22) * VOICE_GAIN_TRI,
                (voices[0] * 0.22 + voices[1] * 0.58 + voices[2] * 0.92) * VOICE_GAIN_TRI,
            ),
            EnsembleMode::WideDimension => (
                (voices[0] - voices[2] * 0.45 + voices[1] * 0.5) * VOICE_GAIN_TRI,
                (voices[2] - voices[0] * 0.45 + voices[1] * 0.5) * VOICE_GAIN_TRI,
            ),
            EnsembleMode::DualVintage => (voices[0] * VOICE_GAIN_DUAL, voices[1] * VOICE_GAIN_DUAL),
            EnsembleMode::VibratoOnly => (
                (voices[0] * 0.8 + voices[1] * 0.4) * VOICE_GAIN_DUAL,
                (voices[2] * 0.8 + voices[1] * 0.4) * VOICE_GAIN_DUAL,
            ),
        };
        let mid = 0.5 * (mat_l + mat_r);
        let side = 0.5 * (mat_l - mat_r) * width;
        let wet_l = flush_denormal(polarity * (mid + side));
        let wet_r = flush_denormal(polarity * (mid - side));
        let abs_wl = abs_f32(wet_l);
        let abs_wr = abs_f32(wet_r);
        if abs_wl > self.peak_wet_left {
            self.peak_wet_left = abs_wl;
        }
        if abs_wr > self.peak_wet_right {
            self.peak_wet_right = abs_wr;
        }
        let (out_l, out_r) = match self.config.mode {
            EnsembleMode::VibratoOnly => (wet_l, wet_r),
            _ => (
                flush_denormal(in_l + mix * (wet_l - in_l)),
                flush_denormal(in_r + mix * (wet_r - in_r)),
            ),
        };
        self.slow_phase = wrap_phase(self.slow_phase + TAU * self.config.slow_rate_hz / sr);
        self.fast_phase = wrap_phase(self.fast_phase + TAU * self.config.fast_rate_hz / sr);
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

    pub fn telemetry(&self) -> ChorusTelemetry {
        ChorusTelemetry {
            frames_processed: self.frames_processed,
            sanitized_samples: self.sanitized_samples,
            slow_lfo_phases_rad: self.last_slow_phases,
            fast_lfo_phases_rad: self.last_fast_phases,
            effective_delay_ms: self.last_delay_ms,
            peak_wet_left: self.peak_wet_left,
            peak_wet_right: self.peak_wet_right,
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

pub fn theoretical_phase_offsets_deg() -> [f32; VOICE_COUNT] {
    [0.0, 120.0, 240.0]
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

fn wrap_phase(phase: f32) -> f32 {
    let mut p = phase;
    while p >= TAU {
        p -= TAU;
    }
    while p < 0.0 {
        p += TAU;
    }
    p
}

fn sin_approx(phase: f32) -> f32 {
    let mut x = wrap_phase(phase);
    if x > PI {
        x -= TAU;
    }
    let y = 1.2732395 * x - 0.40528473 * x * abs_f32(x);
    0.225 * (y * abs_f32(y) - y) + y
}

fn exp_approx(x: f32) -> f32 {
    let clamped = clamp_f32(x, -20.0, 20.0);
    let scaled = clamped / 64.0;
    let mut term = 1.0 + scaled + 0.5 * scaled * scaled + (scaled * scaled * scaled) / 6.0;
    let mut idx = 0;
    while idx < 6 {
        term *= term;
        idx += 1;
    }
    term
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

#[cfg(test)]
mod tests;
