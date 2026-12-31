use core::error::Error;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
const MAX_DECAY: f32 = 0.985;
const MAX_DAMPING: f32 = 0.98;
const MAX_DIFFUSION: f32 = 0.85;
const MAX_PITCH_SEMITONES: f32 = 24.0;
const MAX_MOD_RATE_HZ: f32 = 5.0;
const MAX_MOD_DEPTH_SAMPLES: f32 = 32.0;
const MIN_LOW_CUT_HZ: f32 = 20.0;
const MAX_LOW_CUT_HZ: f32 = 1_000.0;
const PRE_DELAY_BUFFER_LEN: usize = 2_048;
const GRAIN_BUFFER_LEN: usize = 2_048;
const MIN_GRAIN_SIZE: usize = 64;
const MAX_GRAIN_SIZE: usize = GRAIN_BUFFER_LEN / 2;
const ALLPASS_LEN_A: usize = 256;
const ALLPASS_LEN_B: usize = 384;
const FDN_LEN_0: usize = 1_601;
const FDN_LEN_1: usize = 1_973;
const FDN_LEN_2: usize = 2_411;
const FDN_LEN_3: usize = 2_897;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const TAU_F32: f32 = core::f32::consts::TAU;
const PI_F32: f32 = core::f32::consts::PI;
const LN2_F32: f32 = core::f32::consts::LN_2;
const SAT_THRESHOLD: f32 = 1.5;

#[inline]
fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn sanitize_f32(x: f32) -> f32 {
    if !x.is_finite() || abs_f32(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

#[inline]
fn floor_f32(x: f32) -> f32 {
    let truncated = x as i32;
    let truncated_f = truncated as f32;
    if truncated_f > x {
        truncated_f - 1.0
    } else {
        truncated_f
    }
}

#[inline]
fn wrap_phase_unit(phase: f32) -> f32 {
    let p = phase - floor_f32(phase);
    if p >= 1.0 { 0.0 } else { p }
}

#[inline]
fn sin_unit(phase: f32) -> f32 {
    let p = wrap_phase_unit(phase);
    let x = if p <= 0.5 {
        p * TAU_F32 - PI_F32 * 0.5
    } else {
        (1.0 - p) * TAU_F32 - PI_F32 * 0.5
    };
    let shifted = if p <= 0.5 {
        x + PI_F32 * 0.5
    } else {
        -(x + PI_F32 * 0.5)
    };
    let y = if shifted > PI_F32 * 0.5 {
        PI_F32 - shifted
    } else if shifted < -PI_F32 * 0.5 {
        -PI_F32 - shifted
    } else {
        shifted
    };
    let y2 = y * y;
    let s = y * (1.0 + y2 * (-1.0 / 6.0 + y2 * (1.0 / 120.0 + y2 * (-1.0 / 5040.0))));
    clamp_f32(s, -1.0, 1.0)
}

#[inline]
fn cos_unit(phase: f32) -> f32 {
    sin_unit(phase + 0.25)
}

#[inline]
fn hann_window(phase: f32) -> f32 {
    let w = 0.5 * (1.0 - cos_unit(phase));
    clamp_f32(w, 0.0, 1.0)
}

#[inline]
fn exp_approx(x: f32) -> f32 {
    let xc = clamp_f32(x, -20.0, 20.0);
    let k_f = floor_f32(xc / LN2_F32 + 0.5);
    let r = xc - k_f * LN2_F32;
    let r2 = r * r;
    let poly = 1.0 + r + r2 * 0.5 + r2 * r * (1.0 / 6.0) + r2 * r2 * (1.0 / 24.0);
    let k = k_f as i32;
    let mut scale = 1.0_f32;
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
    poly * scale
}

#[inline]
fn pow2_approx(x: f32) -> f32 {
    exp_approx(x * LN2_F32)
}

#[inline]
fn soft_saturate(x: f32) -> (f32, bool) {
    let clean = sanitize_f32(x);
    let abs_x = abs_f32(clean);
    if abs_x <= SAT_THRESHOLD {
        let shaped = clean / (1.0 + 0.12 * abs_x * abs_x);
        (shaped, false)
    } else {
        let clamped = clamp_f32(clean, -6.0, 6.0);
        let c2 = clamped * clamped;
        let shaped = clamped * (27.0 + c2) / (27.0 + 9.0 * c2);
        (clamp_f32(shaped, -1.0, 1.0), true)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShimmerReverbError {
    InvalidSampleRate { sample_rate_hz: f32 },
    InvalidParameter { name: &'static str, value: f32 },
    InvalidBufferLength { left_len: usize, right_len: usize },
}

impl fmt::Display for ShimmerReverbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{sample_rate_hz} Hz，允许范围为 8000 至 192000 Hz"
                )
            }
            Self::InvalidParameter { name, value } => {
                write!(f, "参数 {name} 取值无效：{value}")
            }
            Self::InvalidBufferLength {
                left_len,
                right_len,
            } => {
                write!(
                    f,
                    "左右声道缓冲长度不一致：左声道 {left_len}，右声道 {right_len}"
                )
            }
        }
    }
}

impl Error for ShimmerReverbError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShimmerReverbConfig {
    pub sample_rate_hz: f32,
    pub decay: f32,
    pub damping: f32,
    pub shimmer_amount: f32,
    pub pitch_semitones: f32,
    pub grain_size_samples: usize,
    pub pre_delay_samples: usize,
    pub diffusion: f32,
    pub mod_rate_hz: f32,
    pub mod_depth_samples: f32,
    pub low_cut_hz: f32,
    pub mix: f32,
}

impl Default for ShimmerReverbConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            decay: 0.78,
            damping: 0.38,
            shimmer_amount: 0.55,
            pitch_semitones: 12.0,
            grain_size_samples: 1_024,
            pre_delay_samples: 480,
            diffusion: 0.62,
            mod_rate_hz: 0.35,
            mod_depth_samples: 6.0,
            low_cut_hz: 120.0,
            mix: 0.45,
        }
    }
}

impl ShimmerReverbConfig {
    pub fn validate(&self) -> Result<(), ShimmerReverbError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ShimmerReverbError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.decay.is_finite() || self.decay < 0.0 || self.decay > MAX_DECAY {
            return Err(ShimmerReverbError::InvalidParameter {
                name: "衰减系数",
                value: self.decay,
            });
        }
        if !self.damping.is_finite() || self.damping < 0.0 || self.damping > MAX_DAMPING {
            return Err(ShimmerReverbError::InvalidParameter {
                name: "高频阻尼",
                value: self.damping,
            });
        }
        if !self.shimmer_amount.is_finite()
            || self.shimmer_amount < 0.0
            || self.shimmer_amount > 1.0
        {
            return Err(ShimmerReverbError::InvalidParameter {
                name: "升八度比例",
                value: self.shimmer_amount,
            });
        }
        if !self.pitch_semitones.is_finite()
            || self.pitch_semitones < -MAX_PITCH_SEMITONES
            || self.pitch_semitones > MAX_PITCH_SEMITONES
        {
            return Err(ShimmerReverbError::InvalidParameter {
                name: "移调半音数",
                value: self.pitch_semitones,
            });
        }
        if self.grain_size_samples < MIN_GRAIN_SIZE || self.grain_size_samples > MAX_GRAIN_SIZE {
            return Err(ShimmerReverbError::InvalidParameter {
                name: "颗粒窗口长度",
                value: self.grain_size_samples as f32,
            });
        }
        if self.pre_delay_samples >= PRE_DELAY_BUFFER_LEN {
            return Err(ShimmerReverbError::InvalidParameter {
                name: "预延迟采样数",
                value: self.pre_delay_samples as f32,
            });
        }
        if !self.diffusion.is_finite() || self.diffusion < 0.0 || self.diffusion > MAX_DIFFUSION {
            return Err(ShimmerReverbError::InvalidParameter {
                name: "扩散系数",
                value: self.diffusion,
            });
        }
        if !self.mod_rate_hz.is_finite()
            || self.mod_rate_hz < 0.0
            || self.mod_rate_hz > MAX_MOD_RATE_HZ
        {
            return Err(ShimmerReverbError::InvalidParameter {
                name: "调制频率",
                value: self.mod_rate_hz,
            });
        }
        if !self.mod_depth_samples.is_finite()
            || self.mod_depth_samples < 0.0
            || self.mod_depth_samples > MAX_MOD_DEPTH_SAMPLES
        {
            return Err(ShimmerReverbError::InvalidParameter {
                name: "调制深度",
                value: self.mod_depth_samples,
            });
        }
        if !self.low_cut_hz.is_finite()
            || self.low_cut_hz < MIN_LOW_CUT_HZ
            || self.low_cut_hz > MAX_LOW_CUT_HZ
        {
            return Err(ShimmerReverbError::InvalidParameter {
                name: "低切频率",
                value: self.low_cut_hz,
            });
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(ShimmerReverbError::InvalidParameter {
                name: "干湿混合比",
                value: self.mix,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ShimmerReverbTelemetry {
    pub input_peak: f32,
    pub output_peak: f32,
    pub feedback_energy: f32,
    pub shimmer_peak: f32,
    pub processed_frames: u64,
    pub saturated_samples: u64,
}

#[derive(Clone)]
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

    fn reset(&mut self) {
        self.buffer = [0.0; N];
        self.write_pos = 0;
    }

    #[inline]
    fn push(&mut self, sample: f32) {
        self.buffer[self.write_pos] = sanitize_f32(sample);
        self.write_pos = (self.write_pos + 1) % N;
    }

    #[inline]
    fn read_int(&self, delay_samples: usize) -> f32 {
        let d = delay_samples.min(N - 1);
        let idx = (self.write_pos + N - d) % N;
        self.buffer[idx]
    }

    #[inline]
    fn read_linear(&self, delay_samples: f32) -> f32 {
        let max_d = (N - 2) as f32;
        let d = clamp_f32(delay_samples, 1.0, max_d);
        let base_f = floor_f32(d);
        let frac = d - base_f;
        let base = base_f as usize;
        let idx0 = (self.write_pos + N - base) % N;
        let idx1 = if idx0 == 0 { N - 1 } else { idx0 - 1 };
        let s0 = self.buffer[idx0];
        let s1 = self.buffer[idx1];
        s0 + (s1 - s0) * frac
    }
}

#[derive(Clone)]
struct AllpassSection<const N: usize> {
    delay: FixedDelayLine<N>,
}

impl<const N: usize> AllpassSection<N> {
    fn new() -> Self {
        Self {
            delay: FixedDelayLine::new(),
        }
    }

    fn reset(&mut self) {
        self.delay.reset();
    }

    #[inline]
    fn process(&mut self, input: f32, gain: f32) -> f32 {
        let delayed = self.delay.read_int(N - 1);
        let g = clamp_f32(gain, 0.0, 0.85);
        let next = sanitize_f32(input + g * delayed);
        self.delay.push(next);
        sanitize_f32(delayed - g * next)
    }
}

#[derive(Clone, Copy)]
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

    #[inline]
    fn process(&mut self, input: f32, coeff: f32) -> f32 {
        let c = clamp_f32(coeff, 0.0, 0.99);
        self.state = sanitize_f32((1.0 - c) * input + c * self.state);
        self.state
    }
}

#[derive(Clone, Copy)]
struct OnePoleHighpass {
    prev_in: f32,
    prev_out: f32,
}

impl OnePoleHighpass {
    fn new() -> Self {
        Self {
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f32, coeff: f32) -> f32 {
        let c = clamp_f32(coeff, 0.0, 0.999);
        let out = sanitize_f32(c * (self.prev_out + input - self.prev_in));
        self.prev_in = sanitize_f32(input);
        self.prev_out = out;
        out
    }
}

#[derive(Clone)]
struct GranularPitchShifter {
    buffer: FixedDelayLine<GRAIN_BUFFER_LEN>,
    phase: f32,
}

impl GranularPitchShifter {
    fn new() -> Self {
        Self {
            buffer: FixedDelayLine::new(),
            phase: 0.0,
        }
    }

    fn reset(&mut self) {
        self.buffer.reset();
        self.phase = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f32, pitch_ratio: f32, grain_size: usize) -> f32 {
        self.buffer.push(input);
        let window_len = grain_size.clamp(MIN_GRAIN_SIZE, MAX_GRAIN_SIZE) as f32;
        let step = (1.0 - pitch_ratio) / window_len;
        self.phase = wrap_phase_unit(self.phase + step);

        let p0 = self.phase;
        let p1 = wrap_phase_unit(self.phase + 0.5);

        let delay0 = 2.0 + p0 * window_len;
        let delay1 = 2.0 + p1 * window_len;

        let g0 = self.buffer.read_linear(delay0) * hann_window(p0);
        let g1 = self.buffer.read_linear(delay1) * hann_window(p1);
        sanitize_f32(g0 + g1)
    }
}

#[derive(Clone)]
struct FdnTank4 {
    line0: FixedDelayLine<FDN_LEN_0>,
    line1: FixedDelayLine<FDN_LEN_1>,
    line2: FixedDelayLine<FDN_LEN_2>,
    line3: FixedDelayLine<FDN_LEN_3>,
    damp: [OnePoleLowpass; 4],
    low_cut: [OnePoleHighpass; 4],
    lfo_phase: f32,
}

impl FdnTank4 {
    fn new() -> Self {
        Self {
            line0: FixedDelayLine::new(),
            line1: FixedDelayLine::new(),
            line2: FixedDelayLine::new(),
            line3: FixedDelayLine::new(),
            damp: [OnePoleLowpass::new(); 4],
            low_cut: [OnePoleHighpass::new(); 4],
            lfo_phase: 0.0,
        }
    }

    fn reset(&mut self) {
        self.line0.reset();
        self.line1.reset();
        self.line2.reset();
        self.line3.reset();
        for filter in &mut self.damp {
            filter.reset();
        }
        for filter in &mut self.low_cut {
            filter.reset();
        }
        self.lfo_phase = 0.0;
    }

    #[inline]
    fn read_outputs(&mut self, mod_rate_hz: f32, mod_depth: f32, sample_rate_hz: f32) -> [f32; 4] {
        self.lfo_phase = wrap_phase_unit(self.lfo_phase + mod_rate_hz / sample_rate_hz);
        let m0 = sin_unit(self.lfo_phase) * mod_depth;
        let m1 = cos_unit(self.lfo_phase) * mod_depth;
        let m2 = sin_unit(self.lfo_phase + 0.37) * mod_depth;
        let m3 = cos_unit(self.lfo_phase + 0.61) * mod_depth;

        let d0 = (FDN_LEN_0 as f32 - 40.0) + m0;
        let d1 = (FDN_LEN_1 as f32 - 40.0) + m1;
        let d2 = (FDN_LEN_2 as f32 - 40.0) + m2;
        let d3 = (FDN_LEN_3 as f32 - 40.0) + m3;

        [
            self.line0.read_linear(d0),
            self.line1.read_linear(d1),
            self.line2.read_linear(d2),
            self.line3.read_linear(d3),
        ]
    }

    #[inline]
    fn write_mixed(
        &mut self,
        taps: [f32; 4],
        inject_l: f32,
        inject_r: f32,
        decay: f32,
        damping: f32,
        low_cut_coeff: f32,
    ) -> (f32, u64) {
        let sum_all = taps[0] + taps[1] + taps[2] + taps[3];
        let mut mixed = [
            0.5 * (taps[0] + taps[1] + taps[2] + taps[3]),
            0.5 * (taps[0] - taps[1] + taps[2] - taps[3]),
            0.5 * (taps[0] + taps[1] - taps[2] - taps[3]),
            0.5 * (taps[0] - taps[1] - taps[2] + taps[3]),
        ];
        let mut sat_count = 0_u64;
        let injections = [inject_l, inject_r, inject_l * 0.707, inject_r * 0.707];
        for i in 0..4 {
            let damped = self.damp[i].process(mixed[i], damping);
            let cut = self.low_cut[i].process(damped, low_cut_coeff);
            let fb = cut * decay + injections[i];
            let (sat, saturated) = soft_saturate(fb);
            if saturated {
                sat_count += 1;
            }
            mixed[i] = sat;
        }
        self.line0.push(mixed[0]);
        self.line1.push(mixed[1]);
        self.line2.push(mixed[2]);
        self.line3.push(mixed[3]);
        (sanitize_f32(sum_all * 0.25), sat_count)
    }
}

#[derive(Clone)]
pub struct ShimmerPitchReverb {
    config: ShimmerReverbConfig,
    pitch_ratio: f32,
    low_cut_coeff: f32,
    pre_delay_l: FixedDelayLine<PRE_DELAY_BUFFER_LEN>,
    pre_delay_r: FixedDelayLine<PRE_DELAY_BUFFER_LEN>,
    allpass_l_a: AllpassSection<ALLPASS_LEN_A>,
    allpass_l_b: AllpassSection<ALLPASS_LEN_B>,
    allpass_r_a: AllpassSection<ALLPASS_LEN_A>,
    allpass_r_b: AllpassSection<ALLPASS_LEN_B>,
    shifter_l: GranularPitchShifter,
    shifter_r: GranularPitchShifter,
    tank: FdnTank4,
    telemetry: ShimmerReverbTelemetry,
}

impl ShimmerPitchReverb {
    pub fn new(config: ShimmerReverbConfig) -> Result<Self, ShimmerReverbError> {
        config.validate()?;
        let pitch_ratio = pow2_approx(config.pitch_semitones / 12.0);
        let low_cut_coeff = exp_approx(-TAU_F32 * config.low_cut_hz / config.sample_rate_hz);
        Ok(Self {
            config,
            pitch_ratio,
            low_cut_coeff,
            pre_delay_l: FixedDelayLine::new(),
            pre_delay_r: FixedDelayLine::new(),
            allpass_l_a: AllpassSection::new(),
            allpass_l_b: AllpassSection::new(),
            allpass_r_a: AllpassSection::new(),
            allpass_r_b: AllpassSection::new(),
            shifter_l: GranularPitchShifter::new(),
            shifter_r: GranularPitchShifter::new(),
            tank: FdnTank4::new(),
            telemetry: ShimmerReverbTelemetry::default(),
        })
    }

    pub fn config(&self) -> ShimmerReverbConfig {
        self.config
    }

    pub fn set_config(&mut self, config: ShimmerReverbConfig) -> Result<(), ShimmerReverbError> {
        config.validate()?;
        self.config = config;
        self.pitch_ratio = pow2_approx(config.pitch_semitones / 12.0);
        self.low_cut_coeff = exp_approx(-TAU_F32 * config.low_cut_hz / config.sample_rate_hz);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.pre_delay_l.reset();
        self.pre_delay_r.reset();
        self.allpass_l_a.reset();
        self.allpass_l_b.reset();
        self.allpass_r_a.reset();
        self.allpass_r_b.reset();
        self.shifter_l.reset();
        self.shifter_r.reset();
        self.tank.reset();
        self.telemetry = ShimmerReverbTelemetry::default();
    }

    pub fn telemetry(&self) -> ShimmerReverbTelemetry {
        self.telemetry
    }

    #[inline]
    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_f32(left);
        let in_r = sanitize_f32(right);
        let in_peak = abs_f32(in_l).max(abs_f32(in_r));

        self.pre_delay_l.push(in_l);
        self.pre_delay_r.push(in_r);

        let delayed_l = if self.config.pre_delay_samples == 0 {
            in_l
        } else {
            self.pre_delay_l.read_int(self.config.pre_delay_samples)
        };
        let delayed_r = if self.config.pre_delay_samples == 0 {
            in_r
        } else {
            self.pre_delay_r.read_int(self.config.pre_delay_samples)
        };

        let diff_l = self.allpass_l_b.process(
            self.allpass_l_a.process(delayed_l, self.config.diffusion),
            self.config.diffusion * 0.85,
        );
        let diff_r = self.allpass_r_b.process(
            self.allpass_r_a.process(delayed_r, self.config.diffusion),
            self.config.diffusion * 0.85,
        );

        let taps = self.tank.read_outputs(
            self.config.mod_rate_hz,
            self.config.mod_depth_samples,
            self.config.sample_rate_hz,
        );

        let wet_tap_l = 0.5 * (taps[0] - taps[1] + taps[2] - taps[3]);
        let wet_tap_r = 0.5 * (taps[0] + taps[1] - taps[2] - taps[3]);

        let shimmer_in_l = sanitize_f32(0.5 * (wet_tap_l + diff_l * 0.5));
        let shimmer_in_r = sanitize_f32(0.5 * (wet_tap_r + diff_r * 0.5));
        let shifted_l = self.shifter_l.process(
            shimmer_in_l,
            self.pitch_ratio,
            self.config.grain_size_samples,
        );
        let shifted_r = self.shifter_r.process(
            shimmer_in_r,
            self.pitch_ratio,
            self.config.grain_size_samples,
        );

        let shimmer_peak = abs_f32(shifted_l).max(abs_f32(shifted_r));
        let inject_l = sanitize_f32(
            diff_l * (1.0 - self.config.shimmer_amount * 0.35)
                + shifted_r * self.config.shimmer_amount * 0.65,
        );
        let inject_r = sanitize_f32(
            diff_r * (1.0 - self.config.shimmer_amount * 0.35)
                + shifted_l * self.config.shimmer_amount * 0.65,
        );

        let (fb_energy, sat_count) = self.tank.write_mixed(
            taps,
            inject_l,
            inject_r,
            self.config.decay,
            self.config.damping,
            self.low_cut_coeff,
        );

        let wet_l = sanitize_f32(0.55 * wet_tap_l + 0.45 * shifted_l * self.config.shimmer_amount);
        let wet_r = sanitize_f32(0.55 * wet_tap_r + 0.45 * shifted_r * self.config.shimmer_amount);

        let out_l = sanitize_f32(in_l * (1.0 - self.config.mix) + wet_l * self.config.mix);
        let out_r = sanitize_f32(in_r * (1.0 - self.config.mix) + wet_r * self.config.mix);
        let out_peak = abs_f32(out_l).max(abs_f32(out_r));

        self.telemetry.input_peak = self.telemetry.input_peak.max(in_peak);
        self.telemetry.output_peak = self.telemetry.output_peak.max(out_peak);
        self.telemetry.shimmer_peak = self.telemetry.shimmer_peak.max(shimmer_peak);
        self.telemetry.feedback_energy = abs_f32(fb_energy);
        self.telemetry.processed_frames += 1;
        self.telemetry.saturated_samples += sat_count;

        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<ShimmerReverbTelemetry, ShimmerReverbError> {
        if left.len() != right.len() {
            return Err(ShimmerReverbError::InvalidBufferLength {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        for i in 0..left.len() {
            let (out_l, out_r) = self.process_sample(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
        }
        Ok(self.telemetry)
    }
}

#[cfg(test)]
mod tests;
