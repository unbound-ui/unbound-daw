#![cfg_attr(not(test), no_std)]

use core::f32::consts::TAU;
use core::fmt;

const REF_SAMPLE_RATE: f32 = 29761.0;
const MIN_SAMPLE_RATE: f32 = 8000.0;
const MAX_SAMPLE_RATE: f32 = 192000.0;
const MAX_PRE_DELAY_MS: f32 = 50.0;
const MAX_MOD_RATE_HZ: f32 = 8.0;
const MAX_MOD_DEPTH: f32 = 16.0;
const MAX_OUTPUT_GAIN: f32 = 4.0;
const MIN_SIZE_SCALE: f32 = 0.25;
const MAX_SIZE_SCALE: f32 = 1.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const OUTPUT_TAP_SCALE: f32 = 0.6;

const PRE_DELAY_CAP: usize = 2400;
const ID1_CAP: usize = 256;
const ID2_CAP: usize = 192;
const ID3_CAP: usize = 640;
const ID4_CAP: usize = 512;
const DD1_L_CAP: usize = 1152;
const D1_L_CAP: usize = 7200;
const DD2_L_CAP: usize = 2944;
const D2_L_CAP: usize = 6016;
const DD1_R_CAP: usize = 1536;
const D1_R_CAP: usize = 6848;
const DD2_R_CAP: usize = 4352;
const D2_R_CAP: usize = 5120;

const REF_ID1: f32 = 142.0;
const REF_ID2: f32 = 107.0;
const REF_ID3: f32 = 379.0;
const REF_ID4: f32 = 277.0;
const REF_DD1_L: f32 = 672.0;
const REF_D1_L: f32 = 4453.0;
const REF_DD2_L: f32 = 1800.0;
const REF_D2_L: f32 = 3720.0;
const REF_DD1_R: f32 = 908.0;
const REF_D1_R: f32 = 4217.0;
const REF_DD2_R: f32 = 2656.0;
const REF_D2_R: f32 = 3163.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlateError {
    InvalidSampleRate,
    InvalidPreDelayMs,
    InvalidBandwidth,
    InvalidDamping,
    InvalidDecay,
    InvalidInputDiffusion,
    InvalidDecayDiffusion,
    InvalidModRateHz,
    InvalidModDepth,
    InvalidMix,
    InvalidOutputGain,
    InvalidSizeScale,
    NonFiniteInput,
    BufferLengthMismatch,
    EmptyBlock,
}

impl PlateError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是有限值且位于 8000 Hz 至 192000 Hz 之间",
            Self::InvalidPreDelayMs => "预延迟必须是有限值且位于 0 ms 至 50 ms 之间",
            Self::InvalidBandwidth => "输入带宽系数必须是有限值且位于 0.0 至 1.0 之间",
            Self::InvalidDamping => "高频阻尼系数必须是有限值且位于 0.0 至 0.99 之间",
            Self::InvalidDecay => "衰减系数必须是有限值且位于 0.0 至 0.99 之间",
            Self::InvalidInputDiffusion => "输入扩散系数必须是有限值且位于 0.0 至 0.95 之间",
            Self::InvalidDecayDiffusion => "混响箱扩散系数必须是有限值且位于 0.0 至 0.95 之间",
            Self::InvalidModRateHz => "调制频率必须是有限值且位于 0.0 Hz 至 8.0 Hz 之间",
            Self::InvalidModDepth => "调制深度必须是有限值且位于 0.0 至 16.0 采样点之间",
            Self::InvalidMix => "干湿比必须是有限值且位于 0.0 至 1.0 之间",
            Self::InvalidOutputGain => "输出增益必须是有限值且位于 0.0 至 4.0 之间",
            Self::InvalidSizeScale => "箱体尺寸缩放系数必须是有限值且位于 0.25 至 1.0 之间",
            Self::NonFiniteInput => "输入音频包含非有限数值（NaN 或无穷大）",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
            Self::EmptyBlock => "音频处理块或交织缓冲区为空",
        }
    }
}

impl fmt::Display for PlateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlateConfig {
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
    pub size_scale: f32,
    pub mix: f32,
    pub output_gain: f32,
    pub freeze: bool,
    pub bypass: bool,
}

impl PlateConfig {
    pub fn dattorro_classic(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            pre_delay_ms: 12.0,
            bandwidth: 0.9995,
            input_diffusion_1: 0.750,
            input_diffusion_2: 0.625,
            decay_diffusion_1: 0.700,
            decay_diffusion_2: 0.500,
            decay: 0.500,
            damping: 0.0005,
            mod_rate_hz: 1.0,
            mod_depth_samples: 12.0,
            size_scale: 1.0,
            mix: 0.35,
            output_gain: 1.0,
            freeze: false,
            bypass: false,
        }
    }

    pub fn tight_plate(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            pre_delay_ms: 4.0,
            bandwidth: 0.92,
            input_diffusion_1: 0.750,
            input_diffusion_2: 0.625,
            decay_diffusion_1: 0.66,
            decay_diffusion_2: 0.45,
            decay: 0.32,
            damping: 0.25,
            mod_rate_hz: 1.2,
            mod_depth_samples: 6.0,
            size_scale: 0.65,
            mix: 0.28,
            output_gain: 1.0,
            freeze: false,
            bypass: false,
        }
    }

    pub fn lush_hall_plate(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            pre_delay_ms: 28.0,
            bandwidth: 0.85,
            input_diffusion_1: 0.750,
            input_diffusion_2: 0.625,
            decay_diffusion_1: 0.72,
            decay_diffusion_2: 0.52,
            decay: 0.78,
            damping: 0.18,
            mod_rate_hz: 0.65,
            mod_depth_samples: 14.0,
            size_scale: 1.0,
            mix: 0.45,
            output_gain: 1.0,
            freeze: false,
            bypass: false,
        }
    }

    pub fn validate(&self) -> Result<(), PlateError> {
        if !in_range(self.sample_rate_hz, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE) {
            return Err(PlateError::InvalidSampleRate);
        }
        if !in_range(self.pre_delay_ms, 0.0, MAX_PRE_DELAY_MS) {
            return Err(PlateError::InvalidPreDelayMs);
        }
        if !in_range(self.bandwidth, 0.0, 1.0) {
            return Err(PlateError::InvalidBandwidth);
        }
        if !in_range(self.damping, 0.0, 0.99) {
            return Err(PlateError::InvalidDamping);
        }
        if !in_range(self.decay, 0.0, 0.99) {
            return Err(PlateError::InvalidDecay);
        }
        if !in_range(self.input_diffusion_1, 0.0, 0.95)
            || !in_range(self.input_diffusion_2, 0.0, 0.95)
        {
            return Err(PlateError::InvalidInputDiffusion);
        }
        if !in_range(self.decay_diffusion_1, 0.0, 0.95)
            || !in_range(self.decay_diffusion_2, 0.0, 0.95)
        {
            return Err(PlateError::InvalidDecayDiffusion);
        }
        if !in_range(self.mod_rate_hz, 0.0, MAX_MOD_RATE_HZ) {
            return Err(PlateError::InvalidModRateHz);
        }
        if !in_range(self.mod_depth_samples, 0.0, MAX_MOD_DEPTH) {
            return Err(PlateError::InvalidModDepth);
        }
        if !in_range(self.mix, 0.0, 1.0) {
            return Err(PlateError::InvalidMix);
        }
        if !in_range(self.output_gain, 0.0, MAX_OUTPUT_GAIN) {
            return Err(PlateError::InvalidOutputGain);
        }
        if !in_range(self.size_scale, MIN_SIZE_SCALE, MAX_SIZE_SCALE) {
            return Err(PlateError::InvalidSizeScale);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct TankGeometry {
    pre_delay_samples: usize,
    id1_len: usize,
    id2_len: usize,
    id3_len: usize,
    id4_len: usize,
    dd1_l_len: usize,
    d1_l_len: usize,
    dd2_l_len: usize,
    d2_l_len: usize,
    dd1_r_len: usize,
    d1_r_len: usize,
    dd2_r_len: usize,
    d2_r_len: usize,
    l_taps: [usize; 7],
    r_taps: [usize; 7],
    effective_mod_depth: f32,
}

impl TankGeometry {
    fn from_config(cfg: &PlateConfig) -> Self {
        let ratio = (cfg.sample_rate_hz / REF_SAMPLE_RATE) * cfg.size_scale;
        let max_ratio_for_bufs = 3.0_f32;
        let clamped_ratio = clamp_f32(ratio, 0.1, max_ratio_for_bufs);

        let pre_delay_samples = clamp_usize(
            round_to_usize((cfg.pre_delay_ms * 0.001) * cfg.sample_rate_hz),
            0,
            PRE_DELAY_CAP - 1,
        );

        let id1_len = scale_len(REF_ID1, clamped_ratio, ID1_CAP - 1);
        let id2_len = scale_len(REF_ID2, clamped_ratio, ID2_CAP - 1);
        let id3_len = scale_len(REF_ID3, clamped_ratio, ID3_CAP - 1);
        let id4_len = scale_len(REF_ID4, clamped_ratio, ID4_CAP - 1);

        let mod_margin = 24usize;
        let dd1_l_len = scale_len(REF_DD1_L, clamped_ratio, DD1_L_CAP - mod_margin);
        let d1_l_len = scale_len(REF_D1_L, clamped_ratio, D1_L_CAP - 1);
        let dd2_l_len = scale_len(REF_DD2_L, clamped_ratio, DD2_L_CAP - 1);
        let d2_l_len = scale_len(REF_D2_L, clamped_ratio, D2_L_CAP - 1);

        let dd1_r_len = scale_len(REF_DD1_R, clamped_ratio, DD1_R_CAP - mod_margin);
        let d1_r_len = scale_len(REF_D1_R, clamped_ratio, D1_R_CAP - 1);
        let dd2_r_len = scale_len(REF_DD2_R, clamped_ratio, DD2_R_CAP - 1);
        let d2_r_len = scale_len(REF_D2_R, clamped_ratio, D2_R_CAP - 1);

        let l_taps = [
            scale_len(266.0, clamped_ratio, d1_r_len),
            scale_len(2974.0, clamped_ratio, d1_r_len),
            scale_len(1913.0, clamped_ratio, dd2_r_len),
            scale_len(1996.0, clamped_ratio, d2_r_len),
            scale_len(1990.0, clamped_ratio, d1_l_len),
            scale_len(187.0, clamped_ratio, dd2_l_len),
            scale_len(1066.0, clamped_ratio, d2_l_len),
        ];

        let r_taps = [
            scale_len(353.0, clamped_ratio, d1_l_len),
            scale_len(3627.0, clamped_ratio, d1_l_len),
            scale_len(1228.0, clamped_ratio, dd2_l_len),
            scale_len(2673.0, clamped_ratio, d2_l_len),
            scale_len(2111.0, clamped_ratio, d1_r_len),
            scale_len(335.0, clamped_ratio, dd2_r_len),
            scale_len(121.0, clamped_ratio, d2_r_len),
        ];

        let max_safe_mod = clamp_f32((dd1_l_len.min(dd1_r_len) as f32) * 0.25, 0.0, MAX_MOD_DEPTH);
        let effective_mod_depth = clamp_f32(cfg.mod_depth_samples, 0.0, max_safe_mod);

        Self {
            pre_delay_samples,
            id1_len,
            id2_len,
            id3_len,
            id4_len,
            dd1_l_len,
            d1_l_len,
            dd2_l_len,
            d2_l_len,
            dd1_r_len,
            d1_r_len,
            dd2_r_len,
            d2_r_len,
            l_taps,
            r_taps,
            effective_mod_depth,
        }
    }
}

#[derive(Debug, Clone)]
struct FixedDelayLine<const N: usize> {
    buffer: [f32; N],
    write_pos: usize,
}

impl<const N: usize> FixedDelayLine<N> {
    fn new() -> Self {
        Self {
            buffer: [0.0; N],
            write_pos: 0,
        }
    }

    fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }

    fn write(&mut self, sample: f32) {
        self.buffer[self.write_pos] = flush_denormal(sample);
        self.write_pos += 1;
        if self.write_pos >= N {
            self.write_pos = 0;
        }
    }

    fn read_tap(&self, delay_samples: usize) -> f32 {
        let clamped = delay_samples.min(N - 1);
        let idx = if self.write_pos >= clamped {
            self.write_pos - clamped
        } else {
            N + self.write_pos - clamped
        };
        self.buffer[idx]
    }

    fn read_interp(&self, delay_samples: f32) -> f32 {
        let max_delay = (N - 2) as f32;
        let d = clamp_f32(delay_samples, 0.0, max_delay);
        let int_part = d as usize;
        let frac = d - (int_part as f32);
        let y0 = self.read_tap(int_part);
        let y1 = self.read_tap(int_part + 1);
        y0 + frac * (y1 - y0)
    }

    fn energy(&self) -> f32 {
        let mut sum = 0.0_f32;
        for &s in &self.buffer {
            sum += s * s;
        }
        sum
    }
}

#[derive(Debug, Clone)]
struct AllpassDiffuser<const N: usize> {
    delay: FixedDelayLine<N>,
}

impl<const N: usize> AllpassDiffuser<N> {
    fn new() -> Self {
        Self {
            delay: FixedDelayLine::new(),
        }
    }

    fn clear(&mut self) {
        self.delay.clear();
    }

    fn process(&mut self, input: f32, delay_len: usize, gain: f32) -> f32 {
        let buf_out = self.delay.read_tap(delay_len);
        let node = flush_denormal(input - buf_out * gain);
        self.delay.write(node);
        flush_denormal(buf_out + node * gain)
    }

    fn process_modulated(&mut self, input: f32, delay_len: f32, gain: f32, invert: bool) -> f32 {
        let buf_out = self.delay.read_interp(delay_len);
        let g = if invert { -gain } else { gain };
        let node = flush_denormal(input - buf_out * g);
        self.delay.write(node);
        flush_denormal(buf_out + node * g)
    }

    fn read_tap(&self, delay_samples: usize) -> f32 {
        self.delay.read_tap(delay_samples)
    }

    fn energy(&self) -> f32 {
        self.delay.energy()
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowpass {
    state: f32,
}

impl OnePoleLowpass {
    fn new() -> Self {
        Self { state: 0.0 }
    }

    fn clear(&mut self) {
        self.state = 0.0;
    }

    fn process_bandwidth(&mut self, input: f32, bandwidth: f32) -> f32 {
        let y = flush_denormal(input * bandwidth + self.state * (1.0 - bandwidth));
        self.state = y;
        y
    }

    fn process_damping(&mut self, input: f32, damping: f32) -> f32 {
        let y = flush_denormal(input * (1.0 - damping) + self.state * damping);
        self.state = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct QuadratureLfo {
    phase: f32,
    phase_inc: f32,
}

impl QuadratureLfo {
    fn new(rate_hz: f32, sample_rate_hz: f32) -> Self {
        Self {
            phase: 0.0,
            phase_inc: rate_hz / sample_rate_hz,
        }
    }

    fn set_rate(&mut self, rate_hz: f32, sample_rate_hz: f32) {
        self.phase_inc = rate_hz / sample_rate_hz;
    }

    fn reset(&mut self) {
        self.phase = 0.0;
    }

    fn next_pair(&mut self) -> (f32, f32) {
        let s = fast_sin_tau(self.phase);
        let c_phase = if self.phase >= 0.75 {
            self.phase - 0.75
        } else {
            self.phase + 0.25
        };
        let c = fast_sin_tau(c_phase);
        self.phase += self.phase_inc;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        (s, c)
    }
}

#[derive(Debug, Clone)]
pub struct DattorroPlateReverb {
    config: PlateConfig,
    geom: TankGeometry,
    pre_delay: FixedDelayLine<PRE_DELAY_CAP>,
    input_bw: OnePoleLowpass,
    id1: AllpassDiffuser<ID1_CAP>,
    id2: AllpassDiffuser<ID2_CAP>,
    id3: AllpassDiffuser<ID3_CAP>,
    id4: AllpassDiffuser<ID4_CAP>,
    dd1_l: AllpassDiffuser<DD1_L_CAP>,
    d1_l: FixedDelayLine<D1_L_CAP>,
    damp_l: OnePoleLowpass,
    dd2_l: AllpassDiffuser<DD2_L_CAP>,
    d2_l: FixedDelayLine<D2_L_CAP>,
    dd1_r: AllpassDiffuser<DD1_R_CAP>,
    d1_r: FixedDelayLine<D1_R_CAP>,
    damp_r: OnePoleLowpass,
    dd2_r: AllpassDiffuser<DD2_R_CAP>,
    d2_r: FixedDelayLine<D2_R_CAP>,
    lfo: QuadratureLfo,
    feedback_l: f32,
    feedback_r: f32,
}

impl DattorroPlateReverb {
    pub fn new(config: PlateConfig) -> Result<Self, PlateError> {
        config.validate()?;
        let geom = TankGeometry::from_config(&config);
        let lfo = QuadratureLfo::new(config.mod_rate_hz, config.sample_rate_hz);
        Ok(Self {
            config,
            geom,
            pre_delay: FixedDelayLine::new(),
            input_bw: OnePoleLowpass::new(),
            id1: AllpassDiffuser::new(),
            id2: AllpassDiffuser::new(),
            id3: AllpassDiffuser::new(),
            id4: AllpassDiffuser::new(),
            dd1_l: AllpassDiffuser::new(),
            d1_l: FixedDelayLine::new(),
            damp_l: OnePoleLowpass::new(),
            dd2_l: AllpassDiffuser::new(),
            d2_l: FixedDelayLine::new(),
            dd1_r: AllpassDiffuser::new(),
            d1_r: FixedDelayLine::new(),
            damp_r: OnePoleLowpass::new(),
            dd2_r: AllpassDiffuser::new(),
            d2_r: FixedDelayLine::new(),
            lfo,
            feedback_l: 0.0,
            feedback_r: 0.0,
        })
    }

    pub fn reconfigure(&mut self, config: PlateConfig) -> Result<(), PlateError> {
        config.validate()?;
        self.geom = TankGeometry::from_config(&config);
        self.lfo.set_rate(config.mod_rate_hz, config.sample_rate_hz);
        self.config = config;
        Ok(())
    }

    pub fn config(&self) -> &PlateConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.pre_delay.clear();
        self.input_bw.clear();
        self.id1.clear();
        self.id2.clear();
        self.id3.clear();
        self.id4.clear();
        self.dd1_l.clear();
        self.d1_l.clear();
        self.damp_l.clear();
        self.dd2_l.clear();
        self.d2_l.clear();
        self.dd1_r.clear();
        self.d1_r.clear();
        self.damp_r.clear();
        self.dd2_r.clear();
        self.d2_r.clear();
        self.lfo.reset();
        self.feedback_l = 0.0;
        self.feedback_r = 0.0;
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);
        if self.config.bypass {
            return (dry_l, dry_r);
        }

        let mono_in = if self.config.freeze {
            0.0
        } else {
            0.5 * (dry_l + dry_r)
        };

        self.pre_delay.write(mono_in);
        let pre_out = if self.geom.pre_delay_samples == 0 {
            mono_in
        } else {
            self.pre_delay.read_tap(self.geom.pre_delay_samples)
        };

        let bw_out = self
            .input_bw
            .process_bandwidth(pre_out, self.config.bandwidth);

        let d1 = self
            .id1
            .process(bw_out, self.geom.id1_len, self.config.input_diffusion_1);
        let d2 = self
            .id2
            .process(d1, self.geom.id2_len, self.config.input_diffusion_1);
        let d3 = self
            .id3
            .process(d2, self.geom.id3_len, self.config.input_diffusion_2);
        let diffused = self
            .id4
            .process(d3, self.geom.id4_len, self.config.input_diffusion_2);

        let (lfo_sin, lfo_cos) = self.lfo.next_pair();
        let decay = if self.config.freeze {
            1.0
        } else {
            self.config.decay
        };
        let damping = if self.config.freeze {
            0.0
        } else {
            self.config.damping
        };

        let mod_l = (self.geom.dd1_l_len as f32) + lfo_sin * self.geom.effective_mod_depth;
        let mod_r = (self.geom.dd1_r_len as f32) + lfo_cos * self.geom.effective_mod_depth;

        let tank_in_l = flush_denormal(diffused + self.feedback_r * decay);
        let dd1_l_out =
            self.dd1_l
                .process_modulated(tank_in_l, mod_l, self.config.decay_diffusion_1, true);
        self.d1_l.write(dd1_l_out);
        let d1_l_out = self.d1_l.read_tap(self.geom.d1_l_len);
        let damp_l_out = self.damp_l.process_damping(d1_l_out, damping);
        let dd2_l_out = self.dd2_l.process(
            damp_l_out * decay,
            self.geom.dd2_l_len,
            self.config.decay_diffusion_2,
        );
        self.d2_l.write(dd2_l_out);
        let d2_l_out = self.d2_l.read_tap(self.geom.d2_l_len);

        let tank_in_r = flush_denormal(diffused + self.feedback_l * decay);
        let dd1_r_out =
            self.dd1_r
                .process_modulated(tank_in_r, mod_r, self.config.decay_diffusion_1, true);
        self.d1_r.write(dd1_r_out);
        let d1_r_out = self.d1_r.read_tap(self.geom.d1_r_len);
        let damp_r_out = self.damp_r.process_damping(d1_r_out, damping);
        let dd2_r_out = self.dd2_r.process(
            damp_r_out * decay,
            self.geom.dd2_r_len,
            self.config.decay_diffusion_2,
        );
        self.d2_r.write(dd2_r_out);
        let d2_r_out = self.d2_r.read_tap(self.geom.d2_r_len);

        self.feedback_l = flush_denormal(d2_l_out);
        self.feedback_r = flush_denormal(d2_r_out);

        let lt = &self.geom.l_taps;
        let rt = &self.geom.r_taps;

        let wet_l = (self.d1_r.read_tap(lt[0]) + self.d1_r.read_tap(lt[1])
            - self.dd2_r.read_tap(lt[2])
            + self.d2_r.read_tap(lt[3])
            - self.d1_l.read_tap(lt[4])
            - self.dd2_l.read_tap(lt[5])
            - self.d2_l.read_tap(lt[6]))
            * OUTPUT_TAP_SCALE;

        let wet_r = (self.d1_l.read_tap(rt[0]) + self.d1_l.read_tap(rt[1])
            - self.dd2_l.read_tap(rt[2])
            + self.d2_l.read_tap(rt[3])
            - self.d1_r.read_tap(rt[4])
            - self.dd2_r.read_tap(rt[5])
            - self.d2_r.read_tap(rt[6]))
            * OUTPUT_TAP_SCALE;

        let mix = self.config.mix;
        let dry_gain = 1.0 - mix;
        let gain = self.config.output_gain;

        let out_l = flush_denormal((dry_l * dry_gain + wet_l * mix) * gain);
        let out_r = flush_denormal((dry_r * dry_gain + wet_r * mix) * gain);
        (out_l, out_r)
    }

    pub fn process_frame_f64(&mut self, left: f64, right: f64) -> (f64, f64) {
        let (out_l, out_r) = self.process_frame(left as f32, right as f32);
        (out_l as f64, out_r as f64)
    }

    pub fn process_block_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), PlateError> {
        if left.is_empty() || right.is_empty() {
            return Err(PlateError::EmptyBlock);
        }
        if left.len() != right.len() {
            return Err(PlateError::BufferLengthMismatch);
        }
        for i in 0..left.len() {
            let (ol, or) = self.process_frame(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
        }
        Ok(())
    }

    pub fn process_block_checked(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), PlateError> {
        if left.is_empty() || right.is_empty() {
            return Err(PlateError::EmptyBlock);
        }
        if left.len() != right.len() {
            return Err(PlateError::BufferLengthMismatch);
        }
        for i in 0..left.len() {
            if !left[i].is_finite() || !right[i].is_finite() {
                return Err(PlateError::NonFiniteInput);
            }
        }
        for i in 0..left.len() {
            let (ol, or) = self.process_frame(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
        }
        Ok(())
    }

    pub fn process_stereo_interleaved(&mut self, frames: &mut [f32]) -> Result<(), PlateError> {
        if frames.is_empty() {
            return Err(PlateError::EmptyBlock);
        }
        if frames.len() % 2 != 0 {
            return Err(PlateError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < frames.len() {
            let (ol, or) = self.process_frame(frames[idx], frames[idx + 1]);
            frames[idx] = ol;
            frames[idx + 1] = or;
            idx += 2;
        }
        Ok(())
    }

    pub fn tank_energy(&self) -> f32 {
        self.d1_l.energy()
            + self.d2_l.energy()
            + self.d1_r.energy()
            + self.d2_r.energy()
            + self.dd1_l.energy()
            + self.dd2_l.energy()
            + self.dd1_r.energy()
            + self.dd2_r.energy()
    }

    pub fn is_quiescent(&self, threshold: f32) -> bool {
        let t = if threshold.is_finite() && threshold >= 0.0 {
            threshold
        } else {
            0.0
        };
        self.tank_energy() <= t
    }

    pub fn estimate_rt60_ms(&self) -> f32 {
        if self.config.freeze {
            return f32::INFINITY;
        }
        let d = clamp_f32(self.config.decay, 0.0, 0.999);
        if d <= 1.0e-6 {
            return 0.0;
        }
        let loop_samples = (self.geom.d1_l_len
            + self.geom.d2_l_len
            + self.geom.dd1_l_len
            + self.geom.dd2_l_len
            + self.geom.d1_r_len
            + self.geom.d2_r_len
            + self.geom.dd1_r_len
            + self.geom.dd2_r_len) as f32
            * 0.5;
        let loop_ms = (loop_samples / self.config.sample_rate_hz) * 1000.0;
        let neg_ln_d = approx_neg_ln_unit(d);
        if neg_ln_d <= 1.0e-6 {
            return f32::INFINITY;
        }
        let ln_1000 = 6.9077554_f32;
        loop_ms * (ln_1000 / neg_ln_d)
    }
}

fn in_range(v: f32, lo: f32, hi: f32) -> bool {
    v.is_finite() && v >= lo && v <= hi
}

fn clamp_f32(v: f32, lo: f32, hi: f32) -> f32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

fn clamp_usize(v: usize, lo: usize, hi: usize) -> usize {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

fn round_to_usize(v: f32) -> usize {
    if !v.is_finite() || v <= 0.0 {
        0
    } else {
        (v + 0.5) as usize
    }
}

fn scale_len(reference: f32, ratio: f32, max_len: usize) -> usize {
    let scaled = round_to_usize(reference * ratio);
    clamp_usize(scaled, 1, max_len)
}

fn flush_denormal(v: f32) -> f32 {
    if !v.is_finite() || v.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        v
    }
}

fn sanitize_sample(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

fn fast_sin_tau(phase_unit: f32) -> f32 {
    let x = phase_unit * TAU;
    let wrapped = if x > core::f32::consts::PI {
        x - TAU
    } else {
        x
    };
    let s = wrapped * (1.273_239_5 - 0.405_284_73 * wrapped.abs());
    s * (0.775 + 0.225 * s.abs())
}

fn approx_neg_ln_unit(x: f32) -> f32 {
    let clamped = clamp_f32(x, 1.0e-5, 0.99999);
    let t = (clamped - 1.0) / (clamped + 1.0);
    let t2 = t * t;
    let series = t * (1.0 + t2 * (0.333_333_34 + t2 * (0.2 + t2 * 0.142_857_15)));
    -2.0 * series
}

#[cfg(test)]
mod tests;
