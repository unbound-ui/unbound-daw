use core::error::Error;
use core::fmt;

const BASE_SAMPLE_RATE_HZ: f32 = 29_761.0;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 48_000.0;
const MAX_PRE_DELAY_MS: f32 = 100.0;
const MAX_DECAY: f32 = 0.999;
const MAX_MOD_RATE_HZ: f32 = 10.0;
const MAX_MOD_DEPTH_SAMPLES: f32 = 32.0;
const MAX_OUTPUT_GAIN: f32 = 4.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const OUTPUT_TAP_SCALE: f32 = 0.6;
const INPUT_INJECTION_GAIN: f32 = 0.5;
const MAX_MOD_MARGIN: usize = 36;

const MAX_PRE_DELAY_LEN: usize = 4_804;
const MAX_IN_AP1_LEN: usize = 236;
const MAX_IN_AP2_LEN: usize = 180;
const MAX_IN_AP3_LEN: usize = 618;
const MAX_IN_AP4_LEN: usize = 454;

const MAX_TANK_A_MOD_AP_LEN: usize = 1_126;
const MAX_TANK_A_DELAY1_LEN: usize = 7_190;
const MAX_TANK_A_AP2_LEN: usize = 2_910;
const MAX_TANK_A_DELAY2_LEN: usize = 6_008;

const MAX_TANK_B_MOD_AP_LEN: usize = 1_508;
const MAX_TANK_B_DELAY1_LEN: usize = 6_810;
const MAX_TANK_B_AP2_LEN: usize = 4_292;
const MAX_TANK_B_DELAY2_LEN: usize = 5_110;

const BASE_IN_AP1: f32 = 142.0;
const BASE_IN_AP2: f32 = 107.0;
const BASE_IN_AP3: f32 = 379.0;
const BASE_IN_AP4: f32 = 277.0;

const BASE_TANK_A_MOD_AP: f32 = 672.0;
const BASE_TANK_A_DELAY1: f32 = 4_453.0;
const BASE_TANK_A_AP2: f32 = 1_800.0;
const BASE_TANK_A_DELAY2: f32 = 3_720.0;

const BASE_TANK_B_MOD_AP: f32 = 908.0;
const BASE_TANK_B_DELAY1: f32 = 4_217.0;
const BASE_TANK_B_AP2: f32 = 2_656.0;
const BASE_TANK_B_DELAY2: f32 = 3_163.0;

const BASE_TAP_L_B1_A: f32 = 266.0;
const BASE_TAP_L_B1_B: f32 = 2_974.0;
const BASE_TAP_L_B2: f32 = 1_913.0;
const BASE_TAP_L_B3: f32 = 1_996.0;
const BASE_TAP_L_A1: f32 = 1_990.0;
const BASE_TAP_L_A2: f32 = 187.0;
const BASE_TAP_L_A3: f32 = 1_066.0;

const BASE_TAP_R_A1_A: f32 = 353.0;
const BASE_TAP_R_A1_B: f32 = 3_627.0;
const BASE_TAP_R_A2: f32 = 1_228.0;
const BASE_TAP_R_A3: f32 = 2_673.0;
const BASE_TAP_R_B1: f32 = 2_111.0;
const BASE_TAP_R_B2: f32 = 335.0;
const BASE_TAP_R_B3: f32 = 121.0;

const PI: f32 = core::f32::consts::PI;
const FRAC_PI_2: f32 = core::f32::consts::FRAC_PI_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlateReverbError {
    InvalidSampleRate,
    InvalidPreDelay,
    InvalidBandwidth,
    InvalidInputDiffusion1,
    InvalidInputDiffusion2,
    InvalidDecayDiffusion1,
    InvalidDecayDiffusion2,
    InvalidDecay,
    InvalidDamping,
    InvalidModRate,
    InvalidModDepth,
    InvalidMix,
    InvalidOutputGain,
    LengthMismatch,
}

impl PlateReverbError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是有限值且位于 8000 至 48000 Hz 之间",
            Self::InvalidPreDelay => "预延迟时间必须是有限值且位于 0 至 100 毫秒之间",
            Self::InvalidBandwidth => "输入带宽系数必须是有限值且位于 0 至 1 之间",
            Self::InvalidInputDiffusion1 => "输入一级扩散系数必须是有限值且位于 0 至 0.99 之间",
            Self::InvalidInputDiffusion2 => "输入二级扩散系数必须是有限值且位于 0 至 0.99 之间",
            Self::InvalidDecayDiffusion1 => "衰减一级扩散系数必须是有限值且位于 0 至 0.99 之间",
            Self::InvalidDecayDiffusion2 => "衰减二级扩散系数必须是有限值且位于 0 至 0.99 之间",
            Self::InvalidDecay => "衰减系数必须是有限值且位于 0 至 0.999 之间",
            Self::InvalidDamping => "高频阻尼系数必须是有限值且位于 0 至 1 之间",
            Self::InvalidModRate => "调制频率必须是有限值且位于 0 至 10 Hz 之间",
            Self::InvalidModDepth => "调制深度必须是有限值且位于 0 至 32 采样点之间",
            Self::InvalidMix => "干湿比必须是有限值且位于 0 至 1 之间",
            Self::InvalidOutputGain => "输出增益必须是有限值且位于 0 至 4 之间",
            Self::LengthMismatch => "输入与输出缓冲区长度不一致",
        }
    }
}

impl fmt::Display for PlateReverbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for PlateReverbError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlateReverbConfig {
    pub sample_rate_hz: f32,
    pub pre_delay_ms: f32,
    pub bandwidth: f32,
    pub input_diffusion_1: f32,
    pub input_diffusion_2: f32,
    pub decay_diffusion_1: f32,
    pub decay_diffusion_2: f32,
    pub decay: f32,
    pub damping: f32,
    pub mod_rate_hz: f32,
    pub mod_depth_samples: f32,
    pub mix: f32,
    pub output_gain: f32,
    pub bypass: bool,
}

impl PlateReverbConfig {
    pub fn classic_plate(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            pre_delay_ms: 12.0,
            bandwidth: 0.9995,
            input_diffusion_1: 0.75,
            input_diffusion_2: 0.625,
            decay_diffusion_1: 0.7,
            decay_diffusion_2: 0.5,
            decay: 0.72,
            damping: 0.25,
            mod_rate_hz: 0.85,
            mod_depth_samples: 8.0,
            mix: 0.38,
            output_gain: 1.0,
            bypass: false,
        }
    }

    pub fn bright_vocal_plate(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            pre_delay_ms: 20.0,
            bandwidth: 0.98,
            input_diffusion_1: 0.76,
            input_diffusion_2: 0.64,
            decay_diffusion_1: 0.72,
            decay_diffusion_2: 0.52,
            decay: 0.62,
            damping: 0.12,
            mod_rate_hz: 1.1,
            mod_depth_samples: 6.0,
            mix: 0.32,
            output_gain: 1.0,
            bypass: false,
        }
    }

    pub fn dark_ambient_plate(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            pre_delay_ms: 35.0,
            bandwidth: 0.65,
            input_diffusion_1: 0.78,
            input_diffusion_2: 0.66,
            decay_diffusion_1: 0.74,
            decay_diffusion_2: 0.56,
            decay: 0.88,
            damping: 0.62,
            mod_rate_hz: 0.65,
            mod_depth_samples: 14.0,
            mix: 0.55,
            output_gain: 1.0,
            bypass: false,
        }
    }

    pub fn validate(&self) -> Result<(), PlateReverbError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(PlateReverbError::InvalidSampleRate);
        }
        if !self.pre_delay_ms.is_finite()
            || self.pre_delay_ms < 0.0
            || self.pre_delay_ms > MAX_PRE_DELAY_MS
        {
            return Err(PlateReverbError::InvalidPreDelay);
        }
        if !self.bandwidth.is_finite() || self.bandwidth < 0.0 || self.bandwidth > 1.0 {
            return Err(PlateReverbError::InvalidBandwidth);
        }
        if !self.input_diffusion_1.is_finite()
            || self.input_diffusion_1 < 0.0
            || self.input_diffusion_1 > 0.99
        {
            return Err(PlateReverbError::InvalidInputDiffusion1);
        }
        if !self.input_diffusion_2.is_finite()
            || self.input_diffusion_2 < 0.0
            || self.input_diffusion_2 > 0.99
        {
            return Err(PlateReverbError::InvalidInputDiffusion2);
        }
        if !self.decay_diffusion_1.is_finite()
            || self.decay_diffusion_1 < 0.0
            || self.decay_diffusion_1 > 0.99
        {
            return Err(PlateReverbError::InvalidDecayDiffusion1);
        }
        if !self.decay_diffusion_2.is_finite()
            || self.decay_diffusion_2 < 0.0
            || self.decay_diffusion_2 > 0.99
        {
            return Err(PlateReverbError::InvalidDecayDiffusion2);
        }
        if !self.decay.is_finite() || self.decay < 0.0 || self.decay > MAX_DECAY {
            return Err(PlateReverbError::InvalidDecay);
        }
        if !self.damping.is_finite() || self.damping < 0.0 || self.damping > 1.0 {
            return Err(PlateReverbError::InvalidDamping);
        }
        if !self.mod_rate_hz.is_finite()
            || self.mod_rate_hz < 0.0
            || self.mod_rate_hz > MAX_MOD_RATE_HZ
        {
            return Err(PlateReverbError::InvalidModRate);
        }
        if !self.mod_depth_samples.is_finite()
            || self.mod_depth_samples < 0.0
            || self.mod_depth_samples > MAX_MOD_DEPTH_SAMPLES
        {
            return Err(PlateReverbError::InvalidModDepth);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(PlateReverbError::InvalidMix);
        }
        if !self.output_gain.is_finite()
            || self.output_gain < 0.0
            || self.output_gain > MAX_OUTPUT_GAIN
        {
            return Err(PlateReverbError::InvalidOutputGain);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PlateReverbTelemetry {
    pub processed_frames: u64,
    pub non_finite_sanitized: u64,
    pub denormals_flushed: u64,
    pub peak_out_left: f32,
    pub peak_out_right: f32,
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowPass {
    state: f32,
}

impl OnePoleLowPass {
    const fn new() -> Self {
        Self { state: 0.0 }
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, input: f32, coeff: f32) -> f32 {
        let out = input * (1.0 - coeff) + self.state * coeff;
        self.state = flush_denormal(out);
        self.state
    }
}

#[derive(Debug, Clone, Copy)]
struct FixedDelayLine<const N: usize> {
    buffer: [f32; N],
    write_pos: usize,
    length: usize,
}

impl<const N: usize> FixedDelayLine<N> {
    const fn new(length: usize) -> Self {
        let clamped = if length == 0 {
            1
        } else if length >= N {
            N - 1
        } else {
            length
        };
        Self {
            buffer: [0.0; N],
            write_pos: 0,
            length: clamped,
        }
    }

    fn set_length(&mut self, length: usize) {
        self.length = length.clamp(1, N - 1);
    }

    fn reset(&mut self) {
        self.buffer = [0.0; N];
        self.write_pos = 0;
    }

    fn read_at(&self, delay: usize) -> f32 {
        let clamped = delay.min(N - 1);
        let read_pos = (self.write_pos + N - clamped) % N;
        self.buffer[read_pos]
    }

    fn write_and_advance(&mut self, value: f32) {
        self.buffer[self.write_pos] = flush_denormal(value);
        self.write_pos += 1;
        if self.write_pos >= N {
            self.write_pos = 0;
        }
    }

    fn process(&mut self, input: f32) -> f32 {
        let out = self.read_at(self.length);
        self.write_and_advance(input);
        out
    }

    fn process_with_delay(&mut self, input: f32, delay: usize) -> f32 {
        let out = self.read_at(delay);
        self.write_and_advance(input);
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct AllpassFilter<const N: usize> {
    delay: FixedDelayLine<N>,
}

impl<const N: usize> AllpassFilter<N> {
    const fn new(length: usize) -> Self {
        Self {
            delay: FixedDelayLine::new(length),
        }
    }

    fn set_length(&mut self, length: usize) {
        self.delay.set_length(length);
    }

    fn reset(&mut self) {
        self.delay.reset();
    }

    fn process(&mut self, input: f32, gain: f32) -> f32 {
        let delayed = self.delay.read_at(self.delay.length);
        let node = flush_denormal(input + delayed * gain);
        self.delay.write_and_advance(node);
        flush_denormal(delayed - node * gain)
    }

    fn process_inverted(&mut self, input: f32, gain: f32) -> f32 {
        let delayed = self.delay.read_at(self.delay.length);
        let node = flush_denormal(input - delayed * gain);
        self.delay.write_and_advance(node);
        flush_denormal(delayed + node * gain)
    }
}

#[derive(Debug, Clone, Copy)]
struct ModulatedAllpass<const N: usize> {
    buffer: [f32; N],
    write_pos: usize,
    base_delay: f32,
}

impl<const N: usize> ModulatedAllpass<N> {
    const fn new(base_delay: f32) -> Self {
        Self {
            buffer: [0.0; N],
            write_pos: 0,
            base_delay,
        }
    }

    fn set_base_delay(&mut self, base_delay: f32) {
        let max_valid = (N.saturating_sub(MAX_MOD_MARGIN)) as f32;
        self.base_delay = base_delay.clamp(2.0, max_valid);
    }

    fn reset(&mut self) {
        self.buffer = [0.0; N];
        self.write_pos = 0;
    }

    fn read_linear(&self, delay_samples: f32) -> f32 {
        let max_valid = (N - 2) as f32;
        let d = delay_samples.clamp(1.0, max_valid);
        let whole = d as usize;
        let frac = d - whole as f32;
        let idx0 = (self.write_pos + N - whole) % N;
        let idx1 = if idx0 == 0 { N - 1 } else { idx0 - 1 };
        let s0 = self.buffer[idx0];
        let s1 = self.buffer[idx1];
        s0 + (s1 - s0) * frac
    }

    fn process(&mut self, input: f32, gain: f32, mod_offset: f32) -> f32 {
        let delayed = self.read_linear(self.base_delay + mod_offset);
        let node = flush_denormal(input + delayed * gain);
        self.buffer[self.write_pos] = node;
        self.write_pos += 1;
        if self.write_pos >= N {
            self.write_pos = 0;
        }
        flush_denormal(delayed - node * gain)
    }
}

#[derive(Debug, Clone, Copy)]
struct OutputTaps {
    l_b1_a: usize,
    l_b1_b: usize,
    l_b2: usize,
    l_b3: usize,
    l_a1: usize,
    l_a2: usize,
    l_a3: usize,
    r_a1_a: usize,
    r_a1_b: usize,
    r_a2: usize,
    r_a3: usize,
    r_b1: usize,
    r_b2: usize,
    r_b3: usize,
}

impl OutputTaps {
    fn from_scale(scale: f32) -> Self {
        Self {
            l_b1_a: scale_len(BASE_TAP_L_B1_A, scale, MAX_TANK_B_DELAY1_LEN - 1),
            l_b1_b: scale_len(BASE_TAP_L_B1_B, scale, MAX_TANK_B_DELAY1_LEN - 1),
            l_b2: scale_len(BASE_TAP_L_B2, scale, MAX_TANK_B_AP2_LEN - 1),
            l_b3: scale_len(BASE_TAP_L_B3, scale, MAX_TANK_B_DELAY2_LEN - 1),
            l_a1: scale_len(BASE_TAP_L_A1, scale, MAX_TANK_A_DELAY1_LEN - 1),
            l_a2: scale_len(BASE_TAP_L_A2, scale, MAX_TANK_A_AP2_LEN - 1),
            l_a3: scale_len(BASE_TAP_L_A3, scale, MAX_TANK_A_DELAY2_LEN - 1),
            r_a1_a: scale_len(BASE_TAP_R_A1_A, scale, MAX_TANK_A_DELAY1_LEN - 1),
            r_a1_b: scale_len(BASE_TAP_R_A1_B, scale, MAX_TANK_A_DELAY1_LEN - 1),
            r_a2: scale_len(BASE_TAP_R_A2, scale, MAX_TANK_A_AP2_LEN - 1),
            r_a3: scale_len(BASE_TAP_R_A3, scale, MAX_TANK_A_DELAY2_LEN - 1),
            r_b1: scale_len(BASE_TAP_R_B1, scale, MAX_TANK_B_DELAY1_LEN - 1),
            r_b2: scale_len(BASE_TAP_R_B2, scale, MAX_TANK_B_AP2_LEN - 1),
            r_b3: scale_len(BASE_TAP_R_B3, scale, MAX_TANK_B_DELAY2_LEN - 1),
        }
    }
}

pub struct DattorroPlateReverb {
    config: PlateReverbConfig,
    telemetry: PlateReverbTelemetry,
    pre_delay_samples: usize,
    pre_delay: FixedDelayLine<MAX_PRE_DELAY_LEN>,
    bandwidth_filter: OnePoleLowPass,
    in_ap1: AllpassFilter<MAX_IN_AP1_LEN>,
    in_ap2: AllpassFilter<MAX_IN_AP2_LEN>,
    in_ap3: AllpassFilter<MAX_IN_AP3_LEN>,
    in_ap4: AllpassFilter<MAX_IN_AP4_LEN>,
    tank_a_mod_ap: ModulatedAllpass<MAX_TANK_A_MOD_AP_LEN>,
    tank_a_delay1: FixedDelayLine<MAX_TANK_A_DELAY1_LEN>,
    tank_a_damp: OnePoleLowPass,
    tank_a_ap2: AllpassFilter<MAX_TANK_A_AP2_LEN>,
    tank_a_delay2: FixedDelayLine<MAX_TANK_A_DELAY2_LEN>,
    tank_b_mod_ap: ModulatedAllpass<MAX_TANK_B_MOD_AP_LEN>,
    tank_b_delay1: FixedDelayLine<MAX_TANK_B_DELAY1_LEN>,
    tank_b_damp: OnePoleLowPass,
    tank_b_ap2: AllpassFilter<MAX_TANK_B_AP2_LEN>,
    tank_b_delay2: FixedDelayLine<MAX_TANK_B_DELAY2_LEN>,
    tank_a_feedback: f32,
    tank_b_feedback: f32,
    lfo_phase: f32,
    taps: OutputTaps,
}

impl DattorroPlateReverb {
    pub fn new(config: PlateReverbConfig) -> Result<Self, PlateReverbError> {
        config.validate()?;
        let scale = config.sample_rate_hz / BASE_SAMPLE_RATE_HZ;
        let pre_delay_samples =
            compute_pre_delay_samples(config.sample_rate_hz, config.pre_delay_ms);
        Ok(Self {
            config,
            telemetry: PlateReverbTelemetry::default(),
            pre_delay_samples,
            pre_delay: FixedDelayLine::new(pre_delay_samples.max(1)),
            bandwidth_filter: OnePoleLowPass::new(),
            in_ap1: AllpassFilter::new(scale_len(BASE_IN_AP1, scale, MAX_IN_AP1_LEN - 1)),
            in_ap2: AllpassFilter::new(scale_len(BASE_IN_AP2, scale, MAX_IN_AP2_LEN - 1)),
            in_ap3: AllpassFilter::new(scale_len(BASE_IN_AP3, scale, MAX_IN_AP3_LEN - 1)),
            in_ap4: AllpassFilter::new(scale_len(BASE_IN_AP4, scale, MAX_IN_AP4_LEN - 1)),
            tank_a_mod_ap: ModulatedAllpass::new(scale_f32(
                BASE_TANK_A_MOD_AP,
                scale,
                MAX_TANK_A_MOD_AP_LEN - MAX_MOD_MARGIN,
            )),
            tank_a_delay1: FixedDelayLine::new(scale_len(
                BASE_TANK_A_DELAY1,
                scale,
                MAX_TANK_A_DELAY1_LEN - 1,
            )),
            tank_a_damp: OnePoleLowPass::new(),
            tank_a_ap2: AllpassFilter::new(scale_len(
                BASE_TANK_A_AP2,
                scale,
                MAX_TANK_A_AP2_LEN - 1,
            )),
            tank_a_delay2: FixedDelayLine::new(scale_len(
                BASE_TANK_A_DELAY2,
                scale,
                MAX_TANK_A_DELAY2_LEN - 1,
            )),
            tank_b_mod_ap: ModulatedAllpass::new(scale_f32(
                BASE_TANK_B_MOD_AP,
                scale,
                MAX_TANK_B_MOD_AP_LEN - MAX_MOD_MARGIN,
            )),
            tank_b_delay1: FixedDelayLine::new(scale_len(
                BASE_TANK_B_DELAY1,
                scale,
                MAX_TANK_B_DELAY1_LEN - 1,
            )),
            tank_b_damp: OnePoleLowPass::new(),
            tank_b_ap2: AllpassFilter::new(scale_len(
                BASE_TANK_B_AP2,
                scale,
                MAX_TANK_B_AP2_LEN - 1,
            )),
            tank_b_delay2: FixedDelayLine::new(scale_len(
                BASE_TANK_B_DELAY2,
                scale,
                MAX_TANK_B_DELAY2_LEN - 1,
            )),
            tank_a_feedback: 0.0,
            tank_b_feedback: 0.0,
            lfo_phase: 0.0,
            taps: OutputTaps::from_scale(scale),
        })
    }

    pub fn config(&self) -> PlateReverbConfig {
        self.config
    }

    pub fn telemetry(&self) -> PlateReverbTelemetry {
        self.telemetry
    }

    pub fn set_config(&mut self, config: PlateReverbConfig) -> Result<(), PlateReverbError> {
        config.validate()?;
        let rate_changed = (config.sample_rate_hz - self.config.sample_rate_hz).abs() > 1.0e-3;
        self.config = config;
        self.pre_delay_samples =
            compute_pre_delay_samples(config.sample_rate_hz, config.pre_delay_ms);
        self.pre_delay.set_length(self.pre_delay_samples.max(1));
        if rate_changed {
            let scale = config.sample_rate_hz / BASE_SAMPLE_RATE_HZ;
            self.in_ap1
                .set_length(scale_len(BASE_IN_AP1, scale, MAX_IN_AP1_LEN - 1));
            self.in_ap2
                .set_length(scale_len(BASE_IN_AP2, scale, MAX_IN_AP2_LEN - 1));
            self.in_ap3
                .set_length(scale_len(BASE_IN_AP3, scale, MAX_IN_AP3_LEN - 1));
            self.in_ap4
                .set_length(scale_len(BASE_IN_AP4, scale, MAX_IN_AP4_LEN - 1));
            self.tank_a_mod_ap.set_base_delay(scale_f32(
                BASE_TANK_A_MOD_AP,
                scale,
                MAX_TANK_A_MOD_AP_LEN - MAX_MOD_MARGIN,
            ));
            self.tank_a_delay1.set_length(scale_len(
                BASE_TANK_A_DELAY1,
                scale,
                MAX_TANK_A_DELAY1_LEN - 1,
            ));
            self.tank_a_ap2
                .set_length(scale_len(BASE_TANK_A_AP2, scale, MAX_TANK_A_AP2_LEN - 1));
            self.tank_a_delay2.set_length(scale_len(
                BASE_TANK_A_DELAY2,
                scale,
                MAX_TANK_A_DELAY2_LEN - 1,
            ));
            self.tank_b_mod_ap.set_base_delay(scale_f32(
                BASE_TANK_B_MOD_AP,
                scale,
                MAX_TANK_B_MOD_AP_LEN - MAX_MOD_MARGIN,
            ));
            self.tank_b_delay1.set_length(scale_len(
                BASE_TANK_B_DELAY1,
                scale,
                MAX_TANK_B_DELAY1_LEN - 1,
            ));
            self.tank_b_ap2
                .set_length(scale_len(BASE_TANK_B_AP2, scale, MAX_TANK_B_AP2_LEN - 1));
            self.tank_b_delay2.set_length(scale_len(
                BASE_TANK_B_DELAY2,
                scale,
                MAX_TANK_B_DELAY2_LEN - 1,
            ));
            self.taps = OutputTaps::from_scale(scale);
            self.reset();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.pre_delay.reset();
        self.bandwidth_filter.reset();
        self.in_ap1.reset();
        self.in_ap2.reset();
        self.in_ap3.reset();
        self.in_ap4.reset();
        self.tank_a_mod_ap.reset();
        self.tank_a_delay1.reset();
        self.tank_a_damp.reset();
        self.tank_a_ap2.reset();
        self.tank_a_delay2.reset();
        self.tank_b_mod_ap.reset();
        self.tank_b_delay1.reset();
        self.tank_b_damp.reset();
        self.tank_b_ap2.reset();
        self.tank_b_delay2.reset();
        self.tank_a_feedback = 0.0;
        self.tank_b_feedback = 0.0;
        self.lfo_phase = 0.0;
        self.telemetry = PlateReverbTelemetry::default();
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = self.sanitize_input(left);
        let dry_r = self.sanitize_input(right);
        self.telemetry.processed_frames += 1;

        if self.config.bypass {
            self.update_peaks(dry_l, dry_r);
            return (dry_l, dry_r);
        }

        let mono_in = 0.5 * (dry_l + dry_r);
        let pre_delayed = if self.pre_delay_samples == 0 {
            mono_in
        } else {
            self.pre_delay
                .process_with_delay(mono_in, self.pre_delay_samples)
        };

        let bw_coeff = 1.0 - self.config.bandwidth;
        let filtered_in = self.bandwidth_filter.process(pre_delayed, bw_coeff);

        let d1 = self
            .in_ap1
            .process(filtered_in, self.config.input_diffusion_1);
        let d2 = self.in_ap2.process(d1, self.config.input_diffusion_1);
        let d3 = self.in_ap3.process(d2, self.config.input_diffusion_2);
        let diffused = self.in_ap4.process(d3, self.config.input_diffusion_2);

        let mod_a = sin_turns_f32(self.lfo_phase) * self.config.mod_depth_samples;
        let mod_b = cos_turns_f32(self.lfo_phase) * self.config.mod_depth_samples;
        self.lfo_phase += self.config.mod_rate_hz / self.config.sample_rate_hz;
        if self.lfo_phase >= 1.0 {
            self.lfo_phase -= 1.0;
        }

        let injected = diffused * INPUT_INJECTION_GAIN;
        let decay = self.config.decay;
        let damp = self.config.damping;
        let dd1 = self.config.decay_diffusion_1;
        let dd2 = self.config.decay_diffusion_2;

        let tank_a_in = injected + self.tank_b_feedback * decay;
        let tank_a_mod = self.tank_a_mod_ap.process(tank_a_in, dd1, mod_a);
        let tank_a_d1 = self.tank_a_delay1.process(tank_a_mod);
        let tank_a_damped = self.tank_a_damp.process(tank_a_d1, damp);
        let tank_a_ap = self.tank_a_ap2.process_inverted(tank_a_damped * decay, dd2);
        let tank_a_out = self.tank_a_delay2.process(tank_a_ap);

        let tank_b_in = injected + self.tank_a_feedback * decay;
        let tank_b_mod = self.tank_b_mod_ap.process(tank_b_in, dd1, mod_b);
        let tank_b_d1 = self.tank_b_delay1.process(tank_b_mod);
        let tank_b_damped = self.tank_b_damp.process(tank_b_d1, damp);
        let tank_b_ap = self.tank_b_ap2.process_inverted(tank_b_damped * decay, dd2);
        let tank_b_out = self.tank_b_delay2.process(tank_b_ap);

        self.tank_a_feedback = flush_denormal(tank_a_out);
        self.tank_b_feedback = flush_denormal(tank_b_out);

        let t = self.taps;
        let wet_l = (self.tank_b_delay1.read_at(t.l_b1_a) + self.tank_b_delay1.read_at(t.l_b1_b)
            - self.tank_b_ap2.delay.read_at(t.l_b2)
            + self.tank_b_delay2.read_at(t.l_b3)
            - self.tank_a_delay1.read_at(t.l_a1)
            - self.tank_a_ap2.delay.read_at(t.l_a2)
            - self.tank_a_delay2.read_at(t.l_a3))
            * OUTPUT_TAP_SCALE;

        let wet_r = (self.tank_a_delay1.read_at(t.r_a1_a) + self.tank_a_delay1.read_at(t.r_a1_b)
            - self.tank_a_ap2.delay.read_at(t.r_a2)
            + self.tank_a_delay2.read_at(t.r_a3)
            - self.tank_b_delay1.read_at(t.r_b1)
            - self.tank_b_ap2.delay.read_at(t.r_b2)
            - self.tank_b_delay2.read_at(t.r_b3))
            * OUTPUT_TAP_SCALE;

        let dry_mix = 1.0 - self.config.mix;
        let out_l = self
            .sanitize_output((dry_l * dry_mix + wet_l * self.config.mix) * self.config.output_gain);
        let out_r = self
            .sanitize_output((dry_r * dry_mix + wet_r * self.config.mix) * self.config.output_gain);
        self.update_peaks(out_l, out_r);
        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), PlateReverbError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(PlateReverbError::LengthMismatch);
        }
        for i in 0..len {
            let (l, r) = self.process_sample(in_left[i], in_right[i]);
            out_left[i] = l;
            out_right[i] = r;
        }
        Ok(())
    }

    pub fn process_interleaved_in_place(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<(), PlateReverbError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(PlateReverbError::LengthMismatch);
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let (l, r) = self.process_sample(buffer[idx], buffer[idx + 1]);
            buffer[idx] = l;
            buffer[idx + 1] = r;
            idx += 2;
        }
        Ok(())
    }

    fn sanitize_input(&mut self, value: f32) -> f32 {
        if !value.is_finite() {
            self.telemetry.non_finite_sanitized += 1;
            return 0.0;
        }
        if value != 0.0 && value.abs() < DENORMAL_THRESHOLD {
            self.telemetry.denormals_flushed += 1;
            return 0.0;
        }
        value
    }

    fn sanitize_output(&mut self, value: f32) -> f32 {
        if !value.is_finite() {
            self.telemetry.non_finite_sanitized += 1;
            return 0.0;
        }
        if value != 0.0 && value.abs() < DENORMAL_THRESHOLD {
            self.telemetry.denormals_flushed += 1;
            return 0.0;
        }
        value
    }

    fn update_peaks(&mut self, left: f32, right: f32) {
        let abs_l = left.abs();
        let abs_r = right.abs();
        if abs_l > self.telemetry.peak_out_left {
            self.telemetry.peak_out_left = abs_l;
        }
        if abs_r > self.telemetry.peak_out_right {
            self.telemetry.peak_out_right = abs_r;
        }
    }
}

fn flush_denormal(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn compute_pre_delay_samples(sample_rate_hz: f32, pre_delay_ms: f32) -> usize {
    let raw = (sample_rate_hz * pre_delay_ms * 0.001 + 0.5) as usize;
    raw.min(MAX_PRE_DELAY_LEN - 1)
}

fn scale_len(base: f32, scale: f32, max_len: usize) -> usize {
    let raw = (base * scale + 0.5) as usize;
    raw.clamp(1, max_len)
}

fn scale_f32(base: f32, scale: f32, max_len: usize) -> f32 {
    (base * scale).clamp(2.0, max_len as f32)
}

fn sin_turns_f32(turns: f32) -> f32 {
    let wrapped = turns - (turns as i32) as f32;
    let t = if wrapped < 0.0 {
        wrapped + 1.0
    } else {
        wrapped
    };
    let mut x = (t - 0.5) * 2.0 * PI;
    if x > FRAC_PI_2 {
        x = PI - x;
    } else if x < -FRAC_PI_2 {
        x = -PI - x;
    }
    let x2 = x * x;
    let x3 = x2 * x;
    let x5 = x3 * x2;
    let x7 = x5 * x2;
    -(x - x3 * (1.0 / 6.0) + x5 * (1.0 / 120.0) - x7 * (1.0 / 5040.0))
}

fn cos_turns_f32(turns: f32) -> f32 {
    sin_turns_f32(turns + 0.25)
}
