#[cfg(test)]
mod tests;

use core::error::Error;
use core::fmt;

const BASE_SAMPLE_RATE: f32 = 29_761.0;
const MIN_SAMPLE_RATE: f32 = 8_000.0;
const MAX_SAMPLE_RATE: f32 = 48_000.0;
const MAX_PRE_DELAY_MS: f32 = 250.0;
const MAX_MOD_RATE_HZ: f32 = 10.0;
const MAX_MOD_DEPTH_SAMPLES: f32 = 16.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const OUTPUT_TAP_GAIN: f32 = 0.6;
const TAU_F32: f32 = core::f32::consts::TAU;

const PRE_DELAY_CAP: usize = 12_008;
const IN_AP1_CAP: usize = 236;
const IN_AP2_CAP: usize = 180;
const IN_AP3_CAP: usize = 620;
const IN_AP4_CAP: usize = 456;

const TANK_A_MOD_AP_CAP: usize = 1_152;
const TANK_A_DELAY1_CAP: usize = 7_196;
const TANK_A_AP2_CAP: usize = 2_912;
const TANK_A_DELAY2_CAP: usize = 6_016;

const TANK_B_MOD_AP_CAP: usize = 1_536;
const TANK_B_DELAY1_CAP: usize = 6_816;
const TANK_B_AP2_CAP: usize = 4_296;
const TANK_B_DELAY2_CAP: usize = 5_116;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PlateReverbError {
    InvalidSampleRate,
    InvalidPreDelay,
    PreDelayExceedsBuffer,
    InvalidBandwidth,
    InvalidInputDiffusion,
    InvalidDecayDiffusion,
    InvalidDecay,
    InvalidDamping,
    InvalidMix,
    InvalidModulation,
    InvalidStereoWidth,
    InvalidOutputGain,
    BufferLengthMismatch,
}

impl PlateReverbError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限数值且位于 8000 Hz 至 48000 Hz 之间",
            Self::InvalidPreDelay => "预延迟时间必须为有限数值且位于 0 ms 至 250 ms 之间",
            Self::PreDelayExceedsBuffer => "当前采样率下预延迟长度超出定长缓冲区容量",
            Self::InvalidBandwidth => "输入带宽系数必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidInputDiffusion => "输入扩散系数必须为有限数值且位于 0.0 至 0.99 之间",
            Self::InvalidDecayDiffusion => "衰减扩散系数必须为有限数值且位于 0.0 至 0.99 之间",
            Self::InvalidDecay => "衰减系数必须为有限数值且位于 0.0 至 0.999 之间",
            Self::InvalidDamping => "高频阻尼系数必须为有限数值且位于 0.0 至 0.999 之间",
            Self::InvalidMix => "干湿比参数必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidModulation => {
                "调制速率必须位于 0.0 至 10.0 Hz 且深度位于 0.0 至 16.0 采样之间"
            }
            Self::InvalidStereoWidth => "立体声宽度必须为有限数值且位于 0.0 至 2.0 之间",
            Self::InvalidOutputGain => "输出增益必须为有限数值且位于 0.0 至 4.0 之间",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
        }
    }
}

impl fmt::Display for PlateReverbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for PlateReverbError {}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct PlateReverbParams {
    pub pre_delay_ms: f32,
    pub bandwidth: f32,
    pub input_diffusion_1: f32,
    pub input_diffusion_2: f32,
    pub decay: f32,
    pub decay_diffusion_1: f32,
    pub decay_diffusion_2: f32,
    pub damping: f32,
    pub mod_rate_hz: f32,
    pub mod_depth_samples: f32,
    pub stereo_width: f32,
    pub wet: f32,
    pub dry: f32,
    pub output_gain: f32,
}

impl Default for PlateReverbParams {
    fn default() -> Self {
        Self {
            pre_delay_ms: 12.0,
            bandwidth: 0.9995,
            input_diffusion_1: 0.75,
            input_diffusion_2: 0.625,
            decay: 0.50,
            decay_diffusion_1: 0.70,
            decay_diffusion_2: 0.50,
            damping: 0.0005,
            mod_rate_hz: 0.55,
            mod_depth_samples: 12.0,
            stereo_width: 1.0,
            wet: 0.35,
            dry: 0.85,
            output_gain: 1.0,
        }
    }
}

impl PlateReverbParams {
    pub fn vocal_plate() -> Self {
        Self {
            pre_delay_ms: 28.0,
            bandwidth: 0.88,
            input_diffusion_1: 0.75,
            input_diffusion_2: 0.625,
            decay: 0.62,
            decay_diffusion_1: 0.70,
            decay_diffusion_2: 0.50,
            damping: 0.28,
            mod_rate_hz: 0.60,
            mod_depth_samples: 10.0,
            stereo_width: 1.15,
            wet: 0.38,
            dry: 0.90,
            output_gain: 1.0,
        }
    }

    pub fn drum_plate() -> Self {
        Self {
            pre_delay_ms: 4.0,
            bandwidth: 0.95,
            input_diffusion_1: 0.78,
            input_diffusion_2: 0.65,
            decay: 0.42,
            decay_diffusion_1: 0.72,
            decay_diffusion_2: 0.52,
            damping: 0.18,
            mod_rate_hz: 0.45,
            mod_depth_samples: 6.0,
            stereo_width: 1.0,
            wet: 0.30,
            dry: 0.95,
            output_gain: 1.0,
        }
    }

    pub fn bright_hall_plate() -> Self {
        Self {
            pre_delay_ms: 18.0,
            bandwidth: 0.99,
            input_diffusion_1: 0.74,
            input_diffusion_2: 0.61,
            decay: 0.78,
            decay_diffusion_1: 0.69,
            decay_diffusion_2: 0.51,
            damping: 0.08,
            mod_rate_hz: 0.50,
            mod_depth_samples: 14.0,
            stereo_width: 1.25,
            wet: 0.42,
            dry: 0.85,
            output_gain: 0.95,
        }
    }

    pub fn dark_vintage_plate() -> Self {
        Self {
            pre_delay_ms: 10.0,
            bandwidth: 0.55,
            input_diffusion_1: 0.72,
            input_diffusion_2: 0.60,
            decay: 0.68,
            decay_diffusion_1: 0.68,
            decay_diffusion_2: 0.48,
            damping: 0.58,
            mod_rate_hz: 0.35,
            mod_depth_samples: 8.0,
            stereo_width: 0.90,
            wet: 0.40,
            dry: 0.85,
            output_gain: 1.05,
        }
    }

    pub fn validate(&self) -> Result<(), PlateReverbError> {
        if !in_range_inclusive(self.pre_delay_ms, 0.0, MAX_PRE_DELAY_MS) {
            return Err(PlateReverbError::InvalidPreDelay);
        }
        if !in_range_inclusive(self.bandwidth, 0.0, 1.0) {
            return Err(PlateReverbError::InvalidBandwidth);
        }
        if !in_range_inclusive(self.input_diffusion_1, 0.0, 0.99)
            || !in_range_inclusive(self.input_diffusion_2, 0.0, 0.99)
        {
            return Err(PlateReverbError::InvalidInputDiffusion);
        }
        if !in_range_inclusive(self.decay_diffusion_1, 0.0, 0.99)
            || !in_range_inclusive(self.decay_diffusion_2, 0.0, 0.99)
        {
            return Err(PlateReverbError::InvalidDecayDiffusion);
        }
        if !in_range_inclusive(self.decay, 0.0, 0.999) {
            return Err(PlateReverbError::InvalidDecay);
        }
        if !in_range_inclusive(self.damping, 0.0, 0.999) {
            return Err(PlateReverbError::InvalidDamping);
        }
        if !in_range_inclusive(self.mod_rate_hz, 0.0, MAX_MOD_RATE_HZ)
            || !in_range_inclusive(self.mod_depth_samples, 0.0, MAX_MOD_DEPTH_SAMPLES)
        {
            return Err(PlateReverbError::InvalidModulation);
        }
        if !in_range_inclusive(self.stereo_width, 0.0, 2.0) {
            return Err(PlateReverbError::InvalidStereoWidth);
        }
        if !in_range_inclusive(self.wet, 0.0, 1.0) || !in_range_inclusive(self.dry, 0.0, 1.0) {
            return Err(PlateReverbError::InvalidMix);
        }
        if !in_range_inclusive(self.output_gain, 0.0, 4.0) {
            return Err(PlateReverbError::InvalidOutputGain);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct PlateReverbTelemetry {
    pub processed_frames: u64,
    pub sanitized_non_finite_count: u64,
    pub peak_wet: f32,
    pub tank_energy_a: f32,
    pub tank_energy_b: f32,
}

impl Default for PlateReverbTelemetry {
    fn default() -> Self {
        Self {
            processed_frames: 0,
            sanitized_non_finite_count: 0,
            peak_wet: 0.0,
            tank_energy_a: 0.0,
            tank_energy_b: 0.0,
        }
    }
}

#[derive(Clone, Debug)]
struct DelayLine<const N: usize> {
    buf: [f32; N],
    write_pos: usize,
}

impl<const N: usize> DelayLine<N> {
    fn new() -> Self {
        Self {
            buf: [0.0; N],
            write_pos: 0,
        }
    }

    fn clear(&mut self) {
        self.buf = [0.0; N];
        self.write_pos = 0;
    }

    fn push(&mut self, sample: f32) {
        self.buf[self.write_pos] = flush_denormal(sample);
        self.write_pos += 1;
        if self.write_pos >= N {
            self.write_pos = 0;
        }
    }

    fn read_int(&self, delay: usize) -> f32 {
        let clamped = if delay >= N {
            N - 1
        } else if delay == 0 {
            1
        } else {
            delay
        };
        let idx = if self.write_pos >= clamped {
            self.write_pos - clamped
        } else {
            N + self.write_pos - clamped
        };
        self.buf[idx]
    }

    fn read_linear(&self, delay_samples: f32) -> f32 {
        let max_d = (N.saturating_sub(2)) as f32;
        let d = clamp_f32(delay_samples, 1.0, max_d);
        let d_floor = d as usize;
        let frac = d - d_floor as f32;
        let s0 = self.read_int(d_floor);
        let s1 = self.read_int(d_floor + 1);
        s0 + (s1 - s0) * frac
    }
}

#[derive(Clone, Copy, Debug)]
struct ScaledTopology {
    pre_delay: usize,
    in_ap1: usize,
    in_ap2: usize,
    in_ap3: usize,
    in_ap4: usize,
    tank_a_mod_ap: usize,
    tank_a_delay1: usize,
    tank_a_ap2: usize,
    tank_a_delay2: usize,
    tank_b_mod_ap: usize,
    tank_b_delay1: usize,
    tank_b_ap2: usize,
    tank_b_delay2: usize,
    tap_l_b1_a: usize,
    tap_l_b1_b: usize,
    tap_l_b2_ap: usize,
    tap_l_b2_d: usize,
    tap_l_a1: usize,
    tap_l_a2_ap: usize,
    tap_l_a2_d: usize,
    tap_r_a1_a: usize,
    tap_r_a1_b: usize,
    tap_r_a2_ap: usize,
    tap_r_a2_d: usize,
    tap_r_b1: usize,
    tap_r_b2_ap: usize,
    tap_r_b2_d: usize,
    scale: f32,
}

impl ScaledTopology {
    fn from_sample_rate(sample_rate: f32, pre_delay_ms: f32) -> Result<Self, PlateReverbError> {
        let scale = sample_rate / BASE_SAMPLE_RATE;
        let pre_delay = round_usize(sample_rate * pre_delay_ms * 0.001);
        if pre_delay >= PRE_DELAY_CAP {
            return Err(PlateReverbError::PreDelayExceedsBuffer);
        }
        Ok(Self {
            pre_delay,
            in_ap1: scale_len(142.0, scale, IN_AP1_CAP),
            in_ap2: scale_len(107.0, scale, IN_AP2_CAP),
            in_ap3: scale_len(379.0, scale, IN_AP3_CAP),
            in_ap4: scale_len(277.0, scale, IN_AP4_CAP),
            tank_a_mod_ap: scale_len(672.0, scale, TANK_A_MOD_AP_CAP.saturating_sub(32)),
            tank_a_delay1: scale_len(4_453.0, scale, TANK_A_DELAY1_CAP),
            tank_a_ap2: scale_len(1_800.0, scale, TANK_A_AP2_CAP),
            tank_a_delay2: scale_len(3_720.0, scale, TANK_A_DELAY2_CAP),
            tank_b_mod_ap: scale_len(908.0, scale, TANK_B_MOD_AP_CAP.saturating_sub(32)),
            tank_b_delay1: scale_len(4_217.0, scale, TANK_B_DELAY1_CAP),
            tank_b_ap2: scale_len(2_656.0, scale, TANK_B_AP2_CAP),
            tank_b_delay2: scale_len(3_163.0, scale, TANK_B_DELAY2_CAP),
            tap_l_b1_a: scale_len(266.0, scale, TANK_B_DELAY1_CAP),
            tap_l_b1_b: scale_len(2_974.0, scale, TANK_B_DELAY1_CAP),
            tap_l_b2_ap: scale_len(1_913.0, scale, TANK_B_AP2_CAP),
            tap_l_b2_d: scale_len(1_996.0, scale, TANK_B_DELAY2_CAP),
            tap_l_a1: scale_len(1_990.0, scale, TANK_A_DELAY1_CAP),
            tap_l_a2_ap: scale_len(187.0, scale, TANK_A_AP2_CAP),
            tap_l_a2_d: scale_len(1_066.0, scale, TANK_A_DELAY2_CAP),
            tap_r_a1_a: scale_len(353.0, scale, TANK_A_DELAY1_CAP),
            tap_r_a1_b: scale_len(3_627.0, scale, TANK_A_DELAY1_CAP),
            tap_r_a2_ap: scale_len(1_228.0, scale, TANK_A_AP2_CAP),
            tap_r_a2_d: scale_len(2_673.0, scale, TANK_A_DELAY2_CAP),
            tap_r_b1: scale_len(2_111.0, scale, TANK_B_DELAY1_CAP),
            tap_r_b2_ap: scale_len(335.0, scale, TANK_B_AP2_CAP),
            tap_r_b2_d: scale_len(121.0, scale, TANK_B_DELAY2_CAP),
            scale,
        })
    }
}

#[derive(Clone, Debug)]
pub struct PlateReverbDattorro {
    sample_rate: f32,
    params: PlateReverbParams,
    topo: ScaledTopology,
    pre_delay: DelayLine<PRE_DELAY_CAP>,
    in_lp_state: f32,
    in_ap1: DelayLine<IN_AP1_CAP>,
    in_ap2: DelayLine<IN_AP2_CAP>,
    in_ap3: DelayLine<IN_AP3_CAP>,
    in_ap4: DelayLine<IN_AP4_CAP>,
    tank_a_mod_ap: DelayLine<TANK_A_MOD_AP_CAP>,
    tank_a_delay1: DelayLine<TANK_A_DELAY1_CAP>,
    tank_a_damp_state: f32,
    tank_a_ap2: DelayLine<TANK_A_AP2_CAP>,
    tank_a_delay2: DelayLine<TANK_A_DELAY2_CAP>,
    tank_b_mod_ap: DelayLine<TANK_B_MOD_AP_CAP>,
    tank_b_delay1: DelayLine<TANK_B_DELAY1_CAP>,
    tank_b_damp_state: f32,
    tank_b_ap2: DelayLine<TANK_B_AP2_CAP>,
    tank_b_delay2: DelayLine<TANK_B_DELAY2_CAP>,
    tank_a_out: f32,
    tank_b_out: f32,
    lfo_phase: f32,
    telemetry: PlateReverbTelemetry,
}

impl PlateReverbDattorro {
    pub fn new(sample_rate: f32, params: PlateReverbParams) -> Result<Self, PlateReverbError> {
        validate_sample_rate(sample_rate)?;
        params.validate()?;
        let topo = ScaledTopology::from_sample_rate(sample_rate, params.pre_delay_ms)?;
        Ok(Self {
            sample_rate,
            params,
            topo,
            pre_delay: DelayLine::new(),
            in_lp_state: 0.0,
            in_ap1: DelayLine::new(),
            in_ap2: DelayLine::new(),
            in_ap3: DelayLine::new(),
            in_ap4: DelayLine::new(),
            tank_a_mod_ap: DelayLine::new(),
            tank_a_delay1: DelayLine::new(),
            tank_a_damp_state: 0.0,
            tank_a_ap2: DelayLine::new(),
            tank_a_delay2: DelayLine::new(),
            tank_b_mod_ap: DelayLine::new(),
            tank_b_delay1: DelayLine::new(),
            tank_b_damp_state: 0.0,
            tank_b_ap2: DelayLine::new(),
            tank_b_delay2: DelayLine::new(),
            tank_a_out: 0.0,
            tank_b_out: 0.0,
            lfo_phase: 0.0,
            telemetry: PlateReverbTelemetry::default(),
        })
    }

    pub fn with_defaults(sample_rate: f32) -> Result<Self, PlateReverbError> {
        Self::new(sample_rate, PlateReverbParams::default())
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    pub fn params(&self) -> PlateReverbParams {
        self.params
    }

    pub fn telemetry(&self) -> PlateReverbTelemetry {
        self.telemetry
    }

    pub fn set_params(&mut self, params: PlateReverbParams) -> Result<(), PlateReverbError> {
        params.validate()?;
        let topo = ScaledTopology::from_sample_rate(self.sample_rate, params.pre_delay_ms)?;
        self.params = params;
        self.topo = topo;
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) -> Result<(), PlateReverbError> {
        validate_sample_rate(sample_rate)?;
        let topo = ScaledTopology::from_sample_rate(sample_rate, self.params.pre_delay_ms)?;
        self.sample_rate = sample_rate;
        self.topo = topo;
        self.reset();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.pre_delay.clear();
        self.in_lp_state = 0.0;
        self.in_ap1.clear();
        self.in_ap2.clear();
        self.in_ap3.clear();
        self.in_ap4.clear();
        self.tank_a_mod_ap.clear();
        self.tank_a_delay1.clear();
        self.tank_a_damp_state = 0.0;
        self.tank_a_ap2.clear();
        self.tank_a_delay2.clear();
        self.tank_b_mod_ap.clear();
        self.tank_b_delay1.clear();
        self.tank_b_damp_state = 0.0;
        self.tank_b_ap2.clear();
        self.tank_b_delay2.clear();
        self.tank_a_out = 0.0;
        self.tank_b_out = 0.0;
        self.lfo_phase = 0.0;
        self.telemetry = PlateReverbTelemetry::default();
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let safe_l = sanitize_sample(left, &mut self.telemetry.sanitized_non_finite_count);
        let safe_r = sanitize_sample(right, &mut self.telemetry.sanitized_non_finite_count);

        let mono_in = 0.5 * (safe_l + safe_r);
        let delayed_in = if self.topo.pre_delay == 0 {
            mono_in
        } else {
            let out = self.pre_delay.read_int(self.topo.pre_delay);
            self.pre_delay.push(mono_in);
            out
        };

        self.in_lp_state = flush_denormal(
            self.in_lp_state + self.params.bandwidth * (delayed_in - self.in_lp_state),
        );

        let d1 = process_allpass(
            &mut self.in_ap1,
            self.topo.in_ap1,
            self.in_lp_state,
            self.params.input_diffusion_1,
        );
        let d2 = process_allpass(
            &mut self.in_ap2,
            self.topo.in_ap2,
            d1,
            self.params.input_diffusion_1,
        );
        let d3 = process_allpass(
            &mut self.in_ap3,
            self.topo.in_ap3,
            d2,
            self.params.input_diffusion_2,
        );
        let diffused = process_allpass(
            &mut self.in_ap4,
            self.topo.in_ap4,
            d3,
            self.params.input_diffusion_2,
        );

        let lfo_a = sin_unit_phase(self.lfo_phase);
        let lfo_b = cos_unit_phase(self.lfo_phase);
        self.lfo_phase += self.params.mod_rate_hz / self.sample_rate;
        if self.lfo_phase >= 1.0 {
            self.lfo_phase -= 1.0;
        }
        let excursion = self.params.mod_depth_samples * self.topo.scale;

        let decay = self.params.decay;
        let damp = self.params.damping;
        let one_minus_damp = 1.0 - damp;

        let tank_a_in = diffused + decay * self.tank_b_out;
        let tank_a_mod_delay = self.topo.tank_a_mod_ap as f32 + lfo_a * excursion;
        let tank_a_1 = process_mod_allpass(
            &mut self.tank_a_mod_ap,
            tank_a_mod_delay,
            tank_a_in,
            -self.params.decay_diffusion_1,
        );
        let a_del1_out = self.tank_a_delay1.read_int(self.topo.tank_a_delay1);
        self.tank_a_delay1.push(tank_a_1);
        self.tank_a_damp_state =
            flush_denormal(a_del1_out * one_minus_damp + self.tank_a_damp_state * damp);
        let a_after_damp = self.tank_a_damp_state * decay;
        let a_ap2_out = process_allpass(
            &mut self.tank_a_ap2,
            self.topo.tank_a_ap2,
            a_after_damp,
            self.params.decay_diffusion_2,
        );
        let a_del2_out = self.tank_a_delay2.read_int(self.topo.tank_a_delay2);
        self.tank_a_delay2.push(a_ap2_out);
        let new_tank_a_out = flush_denormal(a_del2_out);

        let tank_b_in = diffused + decay * self.tank_a_out;
        let tank_b_mod_delay = self.topo.tank_b_mod_ap as f32 + lfo_b * excursion;
        let tank_b_1 = process_mod_allpass(
            &mut self.tank_b_mod_ap,
            tank_b_mod_delay,
            tank_b_in,
            -self.params.decay_diffusion_1,
        );
        let b_del1_out = self.tank_b_delay1.read_int(self.topo.tank_b_delay1);
        self.tank_b_delay1.push(tank_b_1);
        self.tank_b_damp_state =
            flush_denormal(b_del1_out * one_minus_damp + self.tank_b_damp_state * damp);
        let b_after_damp = self.tank_b_damp_state * decay;
        let b_ap2_out = process_allpass(
            &mut self.tank_b_ap2,
            self.topo.tank_b_ap2,
            b_after_damp,
            self.params.decay_diffusion_2,
        );
        let b_del2_out = self.tank_b_delay2.read_int(self.topo.tank_b_delay2);
        self.tank_b_delay2.push(b_ap2_out);
        let new_tank_b_out = flush_denormal(b_del2_out);

        self.tank_a_out = new_tank_a_out;
        self.tank_b_out = new_tank_b_out;

        let raw_wet_l = OUTPUT_TAP_GAIN
            * (self.tank_b_delay1.read_int(self.topo.tap_l_b1_a)
                + self.tank_b_delay1.read_int(self.topo.tap_l_b1_b)
                - self.tank_b_ap2.read_int(self.topo.tap_l_b2_ap)
                + self.tank_b_delay2.read_int(self.topo.tap_l_b2_d)
                - self.tank_a_delay1.read_int(self.topo.tap_l_a1)
                - self.tank_a_ap2.read_int(self.topo.tap_l_a2_ap)
                - self.tank_a_delay2.read_int(self.topo.tap_l_a2_d));

        let raw_wet_r = OUTPUT_TAP_GAIN
            * (self.tank_a_delay1.read_int(self.topo.tap_r_a1_a)
                + self.tank_a_delay1.read_int(self.topo.tap_r_a1_b)
                - self.tank_a_ap2.read_int(self.topo.tap_r_a2_ap)
                + self.tank_a_delay2.read_int(self.topo.tap_r_a2_d)
                - self.tank_b_delay1.read_int(self.topo.tap_r_b1)
                - self.tank_b_ap2.read_int(self.topo.tap_r_b2_ap)
                - self.tank_b_delay2.read_int(self.topo.tap_r_b2_d));

        let mid = 0.5 * (raw_wet_l + raw_wet_r);
        let side = 0.5 * (raw_wet_l - raw_wet_r) * self.params.stereo_width;
        let wet_l = flush_denormal(mid + side);
        let wet_r = flush_denormal(mid - side);

        let wet_abs = max_f32(abs_f32(wet_l), abs_f32(wet_r));
        if wet_abs > self.telemetry.peak_wet {
            self.telemetry.peak_wet = wet_abs;
        }
        self.telemetry.tank_energy_a = self.tank_a_out * self.tank_a_out;
        self.telemetry.tank_energy_b = self.tank_b_out * self.tank_b_out;
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        let out_l = (safe_l * self.params.dry + wet_l * self.params.wet) * self.params.output_gain;
        let out_r = (safe_r * self.params.dry + wet_r * self.params.wet) * self.params.output_gain;
        (flush_denormal(out_l), flush_denormal(out_r))
    }

    pub fn process_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), PlateReverbError> {
        let len = in_l.len();
        if in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(PlateReverbError::BufferLengthMismatch);
        }
        for i in 0..len {
            let (l, r) = self.process_sample(in_l[i], in_r[i]);
            out_l[i] = l;
            out_r[i] = r;
        }
        Ok(())
    }

    pub fn process_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), PlateReverbError> {
        if left.len() != right.len() {
            return Err(PlateReverbError::BufferLengthMismatch);
        }
        for i in 0..left.len() {
            let (l, r) = self.process_sample(left[i], right[i]);
            left[i] = l;
            right[i] = r;
        }
        Ok(())
    }
}

fn process_allpass<const N: usize>(
    delay: &mut DelayLine<N>,
    length: usize,
    input: f32,
    coeff: f32,
) -> f32 {
    let delayed = delay.read_int(length);
    let inner = input - coeff * delayed;
    delay.push(inner);
    flush_denormal(delayed + coeff * inner)
}

fn process_mod_allpass<const N: usize>(
    delay: &mut DelayLine<N>,
    delay_samples: f32,
    input: f32,
    coeff: f32,
) -> f32 {
    let delayed = delay.read_linear(delay_samples);
    let inner = input - coeff * delayed;
    delay.push(inner);
    flush_denormal(delayed + coeff * inner)
}

fn validate_sample_rate(sample_rate: f32) -> Result<(), PlateReverbError> {
    if !in_range_inclusive(sample_rate, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE) {
        return Err(PlateReverbError::InvalidSampleRate);
    }
    Ok(())
}

fn in_range_inclusive(value: f32, min: f32, max: f32) -> bool {
    value.is_finite() && value >= min && value <= max
}

fn clamp_f32(value: f32, min: f32, max: f32) -> f32 {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

fn abs_f32(value: f32) -> f32 {
    if value < 0.0 { -value } else { value }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

fn flush_denormal(value: f32) -> f32 {
    if !value.is_finite() || abs_f32(value) < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn sanitize_sample(value: f32, counter: &mut u64) -> f32 {
    if value.is_finite() {
        value
    } else {
        *counter = counter.saturating_add(1);
        0.0
    }
}

fn round_usize(value: f32) -> usize {
    if !value.is_finite() || value <= 0.0 {
        0
    } else {
        (value + 0.5) as usize
    }
}

fn scale_len(base: f32, scale: f32, cap: usize) -> usize {
    let raw = round_usize(base * scale);
    let max_valid = cap.saturating_sub(2);
    if raw == 0 {
        1
    } else if raw > max_valid {
        max_valid
    } else {
        raw
    }
}

fn sin_unit_phase(phase: f32) -> f32 {
    let wrapped = phase - (phase as i32) as f32;
    let p = if wrapped < 0.0 {
        wrapped + 1.0
    } else {
        wrapped
    };
    let angle = p * TAU_F32 - core::f32::consts::PI;
    let x = -angle;
    let x2 = x * x;
    let x3 = x2 * x;
    let x5 = x3 * x2;
    let x7 = x5 * x2;
    let x9 = x7 * x2;
    let y = x - x3 / 6.0 + x5 / 120.0 - x7 / 5_040.0 + x9 / 362_880.0;
    clamp_f32(y, -1.0, 1.0)
}

fn cos_unit_phase(phase: f32) -> f32 {
    sin_unit_phase(phase + 0.25)
}
