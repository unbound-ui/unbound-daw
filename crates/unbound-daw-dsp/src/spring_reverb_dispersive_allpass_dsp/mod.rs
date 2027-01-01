use core::error::Error;
use core::f64::consts::{FRAC_PI_2, LN_2, PI, TAU};
use core::fmt::{Display, Formatter, Result as FmtResult};

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_STAGE_COUNT: usize = 2;
const MAX_STAGE_COUNT: usize = 24;
const MAX_ALLPASS_COEFF_ABS: f64 = 0.99;
const MIN_SPRING_DELAY_MS: f64 = 1.0;
const MAX_SPRING_DELAY_MS: f64 = 60.0;
const MAX_DECAY_FEEDBACK: f64 = 0.985;
const MIN_DAMPING_HZ: f64 = 200.0;
const MAX_DAMPING_NYQUIST_RATIO: f64 = 0.45;
const MIN_HIGHPASS_HZ: f64 = 20.0;
const MAX_HIGHPASS_HZ: f64 = 2_000.0;
const MIN_DRIVE_DB: f64 = -24.0;
const MAX_DRIVE_DB: f64 = 24.0;
const MAX_CROSS_COUPLING: f64 = 0.85;
const MAX_MOD_RATE_HZ: f64 = 10.0;
const MAX_MOD_DEPTH_MS: f64 = 3.0;
const MAX_PRE_DELAY_MS: f64 = 80.0;
const MAX_SPRING_DELAY_SAMPLES: usize = 8_192;
const MAX_PRE_DELAY_SAMPLES: usize = 4_096;
const DENORMAL_FLOOR_F64: f64 = 1.0e-30;
const DENORMAL_FLOOR_F32: f32 = 1.0e-20;
const LN_10_DIV_20: f64 = 0.115_129_254_649_702_29;
const RIGHT_SPRING_DELAY_RATIO: f64 = 1.137;
const RIGHT_COEFF_OFFSET: f64 = 0.035;
const MIN_FEEDBACK_CLAMP: f64 = -4.0;
const MAX_FEEDBACK_CLAMP: f64 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpringDispersiveError {
    InvalidSampleRate,
    InvalidStageCount,
    InvalidAllpassCoefficient,
    InvalidDispersionSpread,
    InvalidDelayMs,
    InvalidDecayFeedback,
    InvalidDampingHz,
    InvalidHighpassHz,
    InvalidDriveDb,
    InvalidCrossCoupling,
    InvalidModRateHz,
    InvalidModDepthMs,
    InvalidMix,
    InvalidPreDelayMs,
    InvalidBufferLength,
}

impl SpringDispersiveError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidStageCount => "色散全通级联级数必须在 2 至 24 之间",
            Self::InvalidAllpassCoefficient => "全通色散系数必须为有限数值且绝对值小于 0.99",
            Self::InvalidDispersionSpread => "色散分布跨度必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidDelayMs => "弹簧延迟时间必须为有限正数且位于 1.0 ms 至 60.0 ms 之间",
            Self::InvalidDecayFeedback => "衰减反馈系数必须为有限数值且位于 0.0 至 0.985 之间",
            Self::InvalidDampingHz => "高频阻尼截止频率必须为有限正数且不超过采样率的 0.45 倍",
            Self::InvalidHighpassHz => "输入低切截止频率必须为有限正数且位于 20 Hz 至 2000 Hz 之间",
            Self::InvalidDriveDb => "弹簧驱动增益必须为有限数值且位于 -24 dB 至 +24 dB 之间",
            Self::InvalidCrossCoupling => "双弹簧交叉耦合系数必须为有限数值且位于 0.0 至 0.85 之间",
            Self::InvalidModRateHz => "延迟调制速率必须为有限非负数且不超过 10 Hz",
            Self::InvalidModDepthMs => "延迟调制深度必须为有限非负数且不超过 3.0 ms",
            Self::InvalidMix => "干湿混合比必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidPreDelayMs => "预延迟时间必须为有限非负数且不超过 80.0 ms",
            Self::InvalidBufferLength => "立体声输入与输出切片长度必须完全一致",
        }
    }
}

impl Display for SpringDispersiveError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.write_str(self.message_zh())
    }
}

impl Error for SpringDispersiveError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpringTankPreset {
    ShortVintage,
    ClassicMedium,
    LongSurf,
    DarkPlateHybrid,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringDispersiveConfig {
    pub sample_rate_hz: f64,
    pub stage_count: usize,
    pub allpass_coeff: f64,
    pub dispersion_spread: f64,
    pub spring_delay_ms: f64,
    pub decay_feedback: f64,
    pub damping_hz: f64,
    pub highpass_hz: f64,
    pub drive_db: f64,
    pub cross_coupling: f64,
    pub mod_rate_hz: f64,
    pub mod_depth_ms: f64,
    pub pre_delay_ms: f64,
    pub mix: f64,
    pub bypassed: bool,
}

impl Default for SpringDispersiveConfig {
    fn default() -> Self {
        Self::with_preset(SpringTankPreset::ClassicMedium, 48_000.0)
    }
}

impl SpringDispersiveConfig {
    pub fn with_preset(preset: SpringTankPreset, sample_rate_hz: f64) -> Self {
        let clamped_sr = if sample_rate_hz.is_finite()
            && (MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
        {
            sample_rate_hz
        } else {
            48_000.0
        };
        let max_damp = clamped_sr * MAX_DAMPING_NYQUIST_RATIO;
        match preset {
            SpringTankPreset::ShortVintage => Self {
                sample_rate_hz: clamped_sr,
                stage_count: 8,
                allpass_coeff: 0.66,
                dispersion_spread: 0.35,
                spring_delay_ms: 17.5,
                decay_feedback: 0.62,
                damping_hz: 3_600.0_f64.min(max_damp),
                highpass_hz: 190.0,
                drive_db: 4.5,
                cross_coupling: 0.20,
                mod_rate_hz: 0.45,
                mod_depth_ms: 0.22,
                pre_delay_ms: 4.0,
                mix: 0.30,
                bypassed: false,
            },
            SpringTankPreset::ClassicMedium => Self {
                sample_rate_hz: clamped_sr,
                stage_count: 12,
                allpass_coeff: 0.72,
                dispersion_spread: 0.45,
                spring_delay_ms: 28.0,
                decay_feedback: 0.76,
                damping_hz: 4_200.0_f64.min(max_damp),
                highpass_hz: 140.0,
                drive_db: 3.0,
                cross_coupling: 0.28,
                mod_rate_hz: 0.65,
                mod_depth_ms: 0.35,
                pre_delay_ms: 8.0,
                mix: 0.35,
                bypassed: false,
            },
            SpringTankPreset::LongSurf => Self {
                sample_rate_hz: clamped_sr,
                stage_count: 20,
                allpass_coeff: 0.80,
                dispersion_spread: 0.65,
                spring_delay_ms: 43.0,
                decay_feedback: 0.86,
                damping_hz: 5_800.0_f64.min(max_damp),
                highpass_hz: 110.0,
                drive_db: 5.5,
                cross_coupling: 0.38,
                mod_rate_hz: 0.90,
                mod_depth_ms: 0.55,
                pre_delay_ms: 14.0,
                mix: 0.45,
                bypassed: false,
            },
            SpringTankPreset::DarkPlateHybrid => Self {
                sample_rate_hz: clamped_sr,
                stage_count: 16,
                allpass_coeff: 0.58,
                dispersion_spread: 0.55,
                spring_delay_ms: 34.0,
                decay_feedback: 0.82,
                damping_hz: 2_100.0_f64.min(max_damp),
                highpass_hz: 160.0,
                drive_db: 1.5,
                cross_coupling: 0.48,
                mod_rate_hz: 0.35,
                mod_depth_ms: 0.40,
                pre_delay_ms: 12.0,
                mix: 0.38,
                bypassed: false,
            },
        }
    }

    pub fn validate(&self) -> Result<(), SpringDispersiveError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(SpringDispersiveError::InvalidSampleRate);
        }
        if self.stage_count < MIN_STAGE_COUNT || self.stage_count > MAX_STAGE_COUNT {
            return Err(SpringDispersiveError::InvalidStageCount);
        }
        if !self.allpass_coeff.is_finite() || self.allpass_coeff.abs() >= MAX_ALLPASS_COEFF_ABS {
            return Err(SpringDispersiveError::InvalidAllpassCoefficient);
        }
        if !self.dispersion_spread.is_finite()
            || self.dispersion_spread < 0.0
            || self.dispersion_spread > 1.0
        {
            return Err(SpringDispersiveError::InvalidDispersionSpread);
        }
        if !self.spring_delay_ms.is_finite()
            || self.spring_delay_ms < MIN_SPRING_DELAY_MS
            || self.spring_delay_ms > MAX_SPRING_DELAY_MS
        {
            return Err(SpringDispersiveError::InvalidDelayMs);
        }
        if !self.decay_feedback.is_finite()
            || self.decay_feedback < 0.0
            || self.decay_feedback > MAX_DECAY_FEEDBACK
        {
            return Err(SpringDispersiveError::InvalidDecayFeedback);
        }
        let max_damping = self.sample_rate_hz * MAX_DAMPING_NYQUIST_RATIO;
        if !self.damping_hz.is_finite()
            || self.damping_hz < MIN_DAMPING_HZ
            || self.damping_hz > max_damping
        {
            return Err(SpringDispersiveError::InvalidDampingHz);
        }
        if !self.highpass_hz.is_finite()
            || self.highpass_hz < MIN_HIGHPASS_HZ
            || self.highpass_hz > MAX_HIGHPASS_HZ
        {
            return Err(SpringDispersiveError::InvalidHighpassHz);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(SpringDispersiveError::InvalidDriveDb);
        }
        if !self.cross_coupling.is_finite()
            || self.cross_coupling < 0.0
            || self.cross_coupling > MAX_CROSS_COUPLING
        {
            return Err(SpringDispersiveError::InvalidCrossCoupling);
        }
        if !self.mod_rate_hz.is_finite()
            || self.mod_rate_hz < 0.0
            || self.mod_rate_hz > MAX_MOD_RATE_HZ
        {
            return Err(SpringDispersiveError::InvalidModRateHz);
        }
        if !self.mod_depth_ms.is_finite()
            || self.mod_depth_ms < 0.0
            || self.mod_depth_ms > MAX_MOD_DEPTH_MS
        {
            return Err(SpringDispersiveError::InvalidModDepthMs);
        }
        if !self.pre_delay_ms.is_finite()
            || self.pre_delay_ms < 0.0
            || self.pre_delay_ms > MAX_PRE_DELAY_MS
        {
            return Err(SpringDispersiveError::InvalidPreDelayMs);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(SpringDispersiveError::InvalidMix);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpringReverbTelemetry {
    pub wet_peak_l: f32,
    pub wet_peak_r: f32,
    pub feedback_energy: f32,
    pub active_delay_samples_l: f32,
    pub active_delay_samples_r: f32,
    pub lfo_phase: f32,
    pub processed_frames: u64,
}

#[derive(Clone, Copy, Debug)]
struct FirstOrderAllpass {
    coeff: f64,
    state: f64,
}

impl FirstOrderAllpass {
    fn new(coeff: f64) -> Self {
        Self { coeff, state: 0.0 }
    }

    fn set_coeff(&mut self, coeff: f64) {
        self.coeff = coeff.clamp(-0.989, 0.989);
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = sanitize_f64(-self.coeff * input + self.state);
        self.state = sanitize_f64(input + self.coeff * out);
        out
    }
}

#[derive(Clone, Copy, Debug)]
struct DispersiveAllpassCascade {
    stages: [FirstOrderAllpass; MAX_STAGE_COUNT],
    active_count: usize,
}

impl DispersiveAllpassCascade {
    fn new() -> Self {
        Self {
            stages: [FirstOrderAllpass::new(0.0); MAX_STAGE_COUNT],
            active_count: 12,
        }
    }

    fn configure(&mut self, stage_count: usize, base_coeff: f64, spread: f64, channel_offset: f64) {
        let count = stage_count.clamp(MIN_STAGE_COUNT, MAX_STAGE_COUNT);
        self.active_count = count;
        let denom = if count > 1 { (count - 1) as f64 } else { 1.0 };
        let mut idx = 0usize;
        while idx < MAX_STAGE_COUNT {
            if idx < count {
                let norm = (idx as f64) / denom;
                let centered = (norm - 0.5) * 2.0;
                let stage_coeff =
                    (base_coeff + spread * 0.22 * centered + channel_offset).clamp(-0.985, 0.985);
                self.stages[idx].set_coeff(stage_coeff);
            } else {
                self.stages[idx].set_coeff(0.0);
                self.stages[idx].reset();
            }
            idx += 1;
        }
    }

    fn reset(&mut self) {
        let mut idx = 0usize;
        while idx < MAX_STAGE_COUNT {
            self.stages[idx].reset();
            idx += 1;
        }
    }

    fn process(&mut self, input: f64) -> f64 {
        let mut sig = input;
        let mut idx = 0usize;
        while idx < self.active_count {
            sig = self.stages[idx].process(sig);
            idx += 1;
        }
        sig
    }
}

#[derive(Clone, Copy, Debug)]
struct OnePoleFilter {
    alpha: f64,
    z1: f64,
}

impl OnePoleFilter {
    fn new() -> Self {
        Self {
            alpha: 0.1,
            z1: 0.0,
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let ratio = (TAU * cutoff_hz / sample_rate_hz).clamp(1.0e-5, FRAC_PI_2);
        self.alpha = (1.0 - approx_exp(-ratio)).clamp(0.0, 1.0);
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
    }

    fn process_lowpass(&mut self, input: f64) -> f64 {
        self.z1 = sanitize_f64(self.z1 + self.alpha * (input - self.z1));
        self.z1
    }

    fn process_highpass(&mut self, input: f64) -> f64 {
        let lp = self.process_lowpass(input);
        sanitize_f64(input - lp)
    }
}

#[derive(Clone, Copy, Debug)]
struct FixedSpringDelay {
    buffer: [f32; MAX_SPRING_DELAY_SAMPLES],
    write_pos: usize,
}

impl FixedSpringDelay {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_SPRING_DELAY_SAMPLES],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        let mut idx = 0usize;
        while idx < MAX_SPRING_DELAY_SAMPLES {
            self.buffer[idx] = 0.0;
            idx += 1;
        }
        self.write_pos = 0;
    }

    fn write(&mut self, sample: f64) {
        self.buffer[self.write_pos] = sanitize_sample(sample as f32);
        self.write_pos = (self.write_pos + 1) & (MAX_SPRING_DELAY_SAMPLES - 1);
    }

    fn read_linear(&self, delay_samples: f64) -> f64 {
        let max_delay = (MAX_SPRING_DELAY_SAMPLES - 2) as f64;
        let clamped = delay_samples.clamp(1.0, max_delay);
        let int_part = clamped as usize;
        let frac = clamped - (int_part as f64);
        let mask = MAX_SPRING_DELAY_SAMPLES - 1;
        let idx0 = self.write_pos.wrapping_sub(int_part) & mask;
        let idx1 = idx0.wrapping_sub(1) & mask;
        let s0 = self.buffer[idx0] as f64;
        let s1 = self.buffer[idx1] as f64;
        s0 + frac * (s1 - s0)
    }
}

#[derive(Clone, Copy, Debug)]
struct FixedPreDelay {
    buffer: [f32; MAX_PRE_DELAY_SAMPLES],
    write_pos: usize,
}

impl FixedPreDelay {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_PRE_DELAY_SAMPLES],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        let mut idx = 0usize;
        while idx < MAX_PRE_DELAY_SAMPLES {
            self.buffer[idx] = 0.0;
            idx += 1;
        }
        self.write_pos = 0;
    }

    fn process(&mut self, sample: f64, delay_samples: usize) -> f64 {
        let mask = MAX_PRE_DELAY_SAMPLES - 1;
        let clamped = delay_samples.min(MAX_PRE_DELAY_SAMPLES - 1);
        self.buffer[self.write_pos] = sanitize_sample(sample as f32);
        let out = if clamped == 0 {
            sample
        } else {
            let read_pos = self.write_pos.wrapping_sub(clamped) & mask;
            self.buffer[read_pos] as f64
        };
        self.write_pos = (self.write_pos + 1) & mask;
        out
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SpringReverbDispersiveDsp {
    config: SpringDispersiveConfig,
    drive_gain: f64,
    base_delay_l_samples: f64,
    base_delay_r_samples: f64,
    mod_depth_samples: f64,
    pre_delay_samples: usize,
    lfo_inc: f64,
    lfo_phase: f64,
    feedback_state_l: f64,
    feedback_state_r: f64,
    hp_l: OnePoleFilter,
    hp_r: OnePoleFilter,
    damp_l: OnePoleFilter,
    damp_r: OnePoleFilter,
    cascade_l: DispersiveAllpassCascade,
    cascade_r: DispersiveAllpassCascade,
    delay_l: FixedSpringDelay,
    delay_r: FixedSpringDelay,
    pre_delay_l: FixedPreDelay,
    pre_delay_r: FixedPreDelay,
    telemetry: SpringReverbTelemetry,
}

impl SpringReverbDispersiveDsp {
    pub fn new(config: SpringDispersiveConfig) -> Result<Self, SpringDispersiveError> {
        config.validate()?;
        let mut instance = Self {
            config,
            drive_gain: 1.0,
            base_delay_l_samples: 0.0,
            base_delay_r_samples: 0.0,
            mod_depth_samples: 0.0,
            pre_delay_samples: 0,
            lfo_inc: 0.0,
            lfo_phase: 0.0,
            feedback_state_l: 0.0,
            feedback_state_r: 0.0,
            hp_l: OnePoleFilter::new(),
            hp_r: OnePoleFilter::new(),
            damp_l: OnePoleFilter::new(),
            damp_r: OnePoleFilter::new(),
            cascade_l: DispersiveAllpassCascade::new(),
            cascade_r: DispersiveAllpassCascade::new(),
            delay_l: FixedSpringDelay::new(),
            delay_r: FixedSpringDelay::new(),
            pre_delay_l: FixedPreDelay::new(),
            pre_delay_r: FixedPreDelay::new(),
            telemetry: SpringReverbTelemetry::default(),
        };
        instance.recompute_derived();
        Ok(instance)
    }

    pub fn config(&self) -> SpringDispersiveConfig {
        self.config
    }

    pub fn set_config(
        &mut self,
        config: SpringDispersiveConfig,
    ) -> Result<(), SpringDispersiveError> {
        config.validate()?;
        self.config = config;
        self.recompute_derived();
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f64) -> Result<(), SpringDispersiveError> {
        if !mix.is_finite() || !(0.0..=1.0).contains(&mix) {
            return Err(SpringDispersiveError::InvalidMix);
        }
        self.config.mix = mix;
        Ok(())
    }

    pub fn set_decay_feedback(&mut self, decay_feedback: f64) -> Result<(), SpringDispersiveError> {
        if !decay_feedback.is_finite() || !(0.0..=MAX_DECAY_FEEDBACK).contains(&decay_feedback) {
            return Err(SpringDispersiveError::InvalidDecayFeedback);
        }
        self.config.decay_feedback = decay_feedback;
        Ok(())
    }

    pub fn set_damping_hz(&mut self, damping_hz: f64) -> Result<(), SpringDispersiveError> {
        let max_damping = self.config.sample_rate_hz * MAX_DAMPING_NYQUIST_RATIO;
        if !damping_hz.is_finite() || damping_hz < MIN_DAMPING_HZ || damping_hz > max_damping {
            return Err(SpringDispersiveError::InvalidDampingHz);
        }
        self.config.damping_hz = damping_hz;
        self.damp_l
            .set_cutoff(damping_hz, self.config.sample_rate_hz);
        self.damp_r
            .set_cutoff(damping_hz, self.config.sample_rate_hz);
        Ok(())
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.config.bypassed = bypassed;
    }

    pub fn reset(&mut self) {
        self.lfo_phase = 0.0;
        self.feedback_state_l = 0.0;
        self.feedback_state_r = 0.0;
        self.hp_l.reset();
        self.hp_r.reset();
        self.damp_l.reset();
        self.damp_r.reset();
        self.cascade_l.reset();
        self.cascade_r.reset();
        self.delay_l.reset();
        self.delay_r.reset();
        self.pre_delay_l.reset();
        self.pre_delay_r.reset();
        self.telemetry = SpringReverbTelemetry::default();
    }

    pub fn telemetry(&self) -> SpringReverbTelemetry {
        self.telemetry
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let clean_l = sanitize_sample(left) as f64;
        let clean_r = sanitize_sample(right) as f64;
        if self.config.bypassed {
            self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
            return (clean_l as f32, clean_r as f32);
        }

        let mod_l = approx_sin(self.lfo_phase);
        let mod_r = approx_cos(self.lfo_phase);
        self.lfo_phase += self.lfo_inc;
        if self.lfo_phase >= TAU {
            self.lfo_phase -= TAU;
        }

        let delay_samples_l = (self.base_delay_l_samples + self.mod_depth_samples * mod_l)
            .clamp(2.0, (MAX_SPRING_DELAY_SAMPLES - 2) as f64);
        let delay_samples_r = (self.base_delay_r_samples + self.mod_depth_samples * mod_r)
            .clamp(2.0, (MAX_SPRING_DELAY_SAMPLES - 2) as f64);

        let pre_l = self.pre_delay_l.process(clean_l, self.pre_delay_samples);
        let pre_r = self.pre_delay_r.process(clean_r, self.pre_delay_samples);

        let exc_l = approx_tanh(self.hp_l.process_highpass(pre_l) * self.drive_gain);
        let exc_r = approx_tanh(self.hp_r.process_highpass(pre_r) * self.drive_gain);

        let coupling = self.config.cross_coupling;
        let fb = self.config.decay_feedback;
        let tank_in_l = exc_l
            + fb * (self.feedback_state_l * (1.0 - coupling) + self.feedback_state_r * coupling);
        let tank_in_r = exc_r
            + fb * (self.feedback_state_r * (1.0 - coupling) + self.feedback_state_l * coupling);

        let disp_l = self.cascade_l.process(tank_in_l);
        let disp_r = self.cascade_r.process(tank_in_r);

        let soft_l = approx_tanh(disp_l).clamp(MIN_FEEDBACK_CLAMP, MAX_FEEDBACK_CLAMP);
        let soft_r = approx_tanh(disp_r).clamp(MIN_FEEDBACK_CLAMP, MAX_FEEDBACK_CLAMP);

        self.delay_l.write(soft_l);
        self.delay_r.write(soft_r);

        let delayed_l = self.delay_l.read_linear(delay_samples_l);
        let delayed_r = self.delay_r.read_linear(delay_samples_r);

        let damped_l = self.damp_l.process_lowpass(delayed_l);
        let damped_r = self.damp_r.process_lowpass(delayed_r);

        self.feedback_state_l = sanitize_f64(damped_l);
        self.feedback_state_r = sanitize_f64(damped_r);

        let wet_l = sanitize_sample(self.feedback_state_l as f32);
        let wet_r = sanitize_sample(self.feedback_state_r as f32);

        let mix = self.config.mix;
        let out_l = sanitize_sample(((1.0 - mix) * clean_l + mix * (wet_l as f64)) as f32);
        let out_r = sanitize_sample(((1.0 - mix) * clean_r + mix * (wet_r as f64)) as f32);

        let abs_l = wet_l.abs();
        let abs_r = wet_r.abs();
        if abs_l > self.telemetry.wet_peak_l {
            self.telemetry.wet_peak_l = abs_l;
        }
        if abs_r > self.telemetry.wet_peak_r {
            self.telemetry.wet_peak_r = abs_r;
        }
        self.telemetry.feedback_energy = sanitize_sample(
            (0.5 * (self.feedback_state_l * self.feedback_state_l
                + self.feedback_state_r * self.feedback_state_r)) as f32,
        );
        self.telemetry.active_delay_samples_l = delay_samples_l as f32;
        self.telemetry.active_delay_samples_r = delay_samples_r as f32;
        self.telemetry.lfo_phase = self.lfo_phase as f32;
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        (out_l, out_r)
    }

    pub fn process_mono(&mut self, input: f32) -> f32 {
        let (out_l, out_r) = self.process_frame(input, input);
        sanitize_sample(0.5 * (out_l + out_r))
    }

    pub fn process_stereo(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), SpringDispersiveError> {
        let len = in_l.len();
        if in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(SpringDispersiveError::InvalidBufferLength);
        }
        let mut idx = 0usize;
        while idx < len {
            let (l, r) = self.process_frame(in_l[idx], in_r[idx]);
            out_l[idx] = l;
            out_r[idx] = r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), SpringDispersiveError> {
        let len = left.len();
        if right.len() != len {
            return Err(SpringDispersiveError::InvalidBufferLength);
        }
        let mut idx = 0usize;
        while idx < len {
            let (l, r) = self.process_frame(left[idx], right[idx]);
            left[idx] = l;
            right[idx] = r;
            idx += 1;
        }
        Ok(())
    }

    fn recompute_derived(&mut self) {
        let sr = self.config.sample_rate_hz;
        self.drive_gain = approx_exp(self.config.drive_db * LN_10_DIV_20);
        self.base_delay_l_samples = (self.config.spring_delay_ms * 0.001 * sr)
            .clamp(2.0, (MAX_SPRING_DELAY_SAMPLES - 2) as f64);
        self.base_delay_r_samples = (self.base_delay_l_samples * RIGHT_SPRING_DELAY_RATIO)
            .clamp(2.0, (MAX_SPRING_DELAY_SAMPLES - 2) as f64);
        self.mod_depth_samples = self.config.mod_depth_ms * 0.001 * sr;
        self.pre_delay_samples =
            ((self.config.pre_delay_ms * 0.001 * sr) as usize).min(MAX_PRE_DELAY_SAMPLES - 1);
        self.lfo_inc = TAU * self.config.mod_rate_hz / sr;
        self.hp_l.set_cutoff(self.config.highpass_hz, sr);
        self.hp_r.set_cutoff(self.config.highpass_hz, sr);
        self.damp_l.set_cutoff(self.config.damping_hz, sr);
        self.damp_r.set_cutoff(self.config.damping_hz, sr);
        self.cascade_l.configure(
            self.config.stage_count,
            self.config.allpass_coeff,
            self.config.dispersion_spread,
            0.0,
        );
        self.cascade_r.configure(
            self.config.stage_count,
            self.config.allpass_coeff,
            self.config.dispersion_spread,
            RIGHT_COEFF_OFFSET,
        );
    }
}

fn sanitize_sample(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < DENORMAL_FLOOR_F32 {
        0.0
    } else {
        x
    }
}

fn sanitize_f64(x: f64) -> f64 {
    if !x.is_finite() || x.abs() < DENORMAL_FLOOR_F64 {
        0.0
    } else {
        x
    }
}

fn wrap_pi(mut x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let turns = (x / TAU) as i64;
    x -= (turns as f64) * TAU;
    if x > PI {
        x -= TAU;
    } else if x < -PI {
        x += TAU;
    }
    x
}

fn approx_sin(x: f64) -> f64 {
    let mut r = wrap_pi(x);
    if r > FRAC_PI_2 {
        r = PI - r;
    } else if r < -FRAC_PI_2 {
        r = -PI - r;
    }
    let r2 = r * r;
    r * (1.0 + r2 * (-1.0 / 6.0 + r2 * (1.0 / 120.0 + r2 * (-1.0 / 5_040.0 + r2 / 362_880.0))))
}

fn approx_cos(x: f64) -> f64 {
    approx_sin(x + FRAC_PI_2)
}

fn approx_exp(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = x.clamp(-60.0, 60.0);
    let k_float = clamped / LN_2;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i32
    } else {
        (k_float - 0.5) as i32
    };
    let r = clamped - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1usize;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let mut scale = 1.0;
    if k > 0 {
        let mut i = 0;
        while i < k {
            scale *= 2.0;
            i += 1;
        }
    } else if k < 0 {
        let mut i = 0;
        while i < -k {
            scale *= 0.5;
            i += 1;
        }
    }
    sum * scale
}

fn approx_tanh(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 10.0 {
        return 1.0;
    }
    if x <= -10.0 {
        return -1.0;
    }
    let e2x = approx_exp(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

#[cfg(test)]
mod tests;
