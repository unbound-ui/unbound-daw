#[cfg(test)]
mod tests;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
const MIN_DISPERSION_STAGES: usize = 4;
const MAX_DISPERSION_STAGES: usize = 32;
const DEFAULT_DISPERSION_STAGES: usize = 16;
const MAX_PREDELAY_SAMPLES: usize = 4_096;
const MAX_TANK_DELAY_SAMPLES: usize = 8_192;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const SAFETY_CLIP_LIMIT: f32 = 4.0;
const MIN_ALLPASS_COEFF: f32 = -0.85;
const MAX_ALLPASS_COEFF: f32 = 0.85;
const MAX_FEEDBACK_GAIN: f32 = 0.96;
const MIN_HIGHPASS_HZ: f32 = 20.0;
const MAX_HIGHPASS_HZ: f32 = 1_200.0;
const DEFAULT_HIGHPASS_HZ: f32 = 120.0;
const MIN_DAMPING_HZ: f32 = 400.0;
const MAX_DAMPING_HZ: f32 = 18_000.0;
const DEFAULT_DAMPING_HZ: f32 = 3_800.0;
const MIN_SMOOTHING_MS: f32 = 0.5;
const MAX_SMOOTHING_MS: f32 = 250.0;
const DEFAULT_SMOOTHING_MS: f32 = 15.0;
const MIN_PREDELAY_MS: f32 = 0.0;
const MAX_PREDELAY_MS: f32 = 80.0;
const DEFAULT_PREDELAY_MS: f32 = 8.0;
const MIN_DRIVE: f32 = 0.0;
const MAX_DRIVE: f32 = 1.0;
const DEFAULT_DRIVE: f32 = 0.15;
const MIN_DECAY_SECONDS: f32 = 0.1;
const MAX_DECAY_SECONDS: f32 = 12.0;
const DEFAULT_DECAY_SECONDS: f32 = 2.4;
const DEFAULT_DISPERSION: f32 = 0.62;
const DEFAULT_MIX: f32 = 0.35;
const DEFAULT_WIDTH: f32 = 0.75;
const DEFAULT_CROSS_COUPLING: f32 = 0.22;
const MIN_OUTPUT_GAIN: f32 = 0.0;
const MAX_OUTPUT_GAIN: f32 = 2.0;
const DEFAULT_OUTPUT_GAIN: f32 = 1.0;
const TANK_DELAY_MS_LEFT: f32 = 37.3;
const TANK_DELAY_MS_RIGHT: f32 = 43.7;
const DEFAULT_MOD_RATE_HZ: f32 = 0.37;
const MAX_MOD_RATE_HZ: f32 = 5.0;
const DEFAULT_MOD_DEPTH_SAMPLES: f32 = 6.0;
const MAX_MOD_DEPTH_SAMPLES: f32 = 24.0;
const RIGHT_TANK_COEFF_OFFSET: f32 = 0.035;
const STAGE_SPREAD_FACTOR: f32 = 0.14;
const TAIL_ACTIVE_THRESHOLD: f32 = 1.0e-5;
const ENERGY_SMOOTH_COEFF: f32 = 0.995;
const TWO_PI: f64 = 6.283_185_307_179_586;
const PI: f64 = 3.141_592_653_589_793;
const HALF_PI: f64 = 1.570_796_326_794_896_6;
const LN2: f64 = 0.693_147_180_559_945_3;
const INV_LN2: f64 = 1.442_695_040_888_963_4;
const LN_1000: f64 = 6.907_755_278_982_137;
const MIN_EXP_ARG: f64 = -100.0;
const MAX_EXP_ARG: f64 = 20.0;
const F64_EXP_BIAS: i64 = 1_023;
const F64_MANTISSA_BITS: u32 = 52;
const SAT_DRIVE_SCALE: f32 = 3.0;
const WET_NORMALIZE_GAIN: f32 = 0.707_106_77;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpringReverbError {
    InvalidSampleRate,
    InvalidStageCount,
    InvalidHighpassFrequency,
    InvalidDampingFrequency,
    InvalidDecaySeconds,
    InvalidDispersionAmount,
    InvalidPreDelayMs,
    InvalidMix,
    InvalidWidth,
    InvalidDrive,
    InvalidSmoothingMs,
    InvalidOutputGain,
    InvalidCrossCoupling,
    InvalidModulation,
    NonFiniteParameter,
    BufferLengthMismatch,
    ChannelBufferTooShort,
}

impl SpringReverbError {
    pub const fn as_str_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出允许范围，需在 8000 Hz 至 384000 Hz 之间",
            Self::InvalidStageCount => "全通色散级数超出允许范围，需在 4 至 32 级之间",
            Self::InvalidHighpassFrequency => "输入高通截止频率超出有效范围或高于奈奎斯特频率",
            Self::InvalidDampingFrequency => "阻尼低通截止频率超出有效范围或高于奈奎斯特频率",
            Self::InvalidDecaySeconds => "衰减时间超出允许范围，需在 0.1 秒至 12.0 秒之间",
            Self::InvalidDispersionAmount => "全通色散系数超出允许范围，需在 -0.85 至 0.85 之间",
            Self::InvalidPreDelayMs => "预延迟时间超出允许范围，需在 0.0 毫秒至 80.0 毫秒之间",
            Self::InvalidMix => "干湿混合比超出允许范围，需在 0.0 至 1.0 之间",
            Self::InvalidWidth => "立体声宽度超出允许范围，需在 0.0 至 1.0 之间",
            Self::InvalidDrive => "弹簧激励驱动超出允许范围，需在 0.0 至 1.0 之间",
            Self::InvalidSmoothingMs => {
                "参数平滑时间常数超出允许范围，需在 0.5 毫秒至 250.0 毫秒之间"
            }
            Self::InvalidOutputGain => "输出增益超出允许范围，需在 0.0 至 2.0 之间",
            Self::InvalidCrossCoupling => "双槽交叉耦合系数超出允许范围，需在 0.0 至 0.95 之间",
            Self::InvalidModulation => "调制速率或调制深度超出允许范围",
            Self::NonFiniteParameter => "参数包含非有限值（NaN 或无穷大）",
            Self::BufferLengthMismatch => "输入与输出声道缓冲区长度不一致",
            Self::ChannelBufferTooShort => "声道缓冲区长度为零或不足以完成处理",
        }
    }
}

impl core::fmt::Display for SpringReverbError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.as_str_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringReverbConfig {
    pub sample_rate_hz: f32,
    pub stage_count: usize,
    pub highpass_hz: f32,
    pub damping_hz: f32,
    pub decay_seconds: f32,
    pub dispersion: f32,
    pub pre_delay_ms: f32,
    pub mix: f32,
    pub width: f32,
    pub drive: f32,
    pub cross_coupling: f32,
    pub mod_rate_hz: f32,
    pub mod_depth_samples: f32,
    pub smoothing_ms: f32,
    pub output_gain: f32,
}

impl Default for SpringReverbConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            stage_count: DEFAULT_DISPERSION_STAGES,
            highpass_hz: DEFAULT_HIGHPASS_HZ,
            damping_hz: DEFAULT_DAMPING_HZ,
            decay_seconds: DEFAULT_DECAY_SECONDS,
            dispersion: DEFAULT_DISPERSION,
            pre_delay_ms: DEFAULT_PREDELAY_MS,
            mix: DEFAULT_MIX,
            width: DEFAULT_WIDTH,
            drive: DEFAULT_DRIVE,
            cross_coupling: DEFAULT_CROSS_COUPLING,
            mod_rate_hz: DEFAULT_MOD_RATE_HZ,
            mod_depth_samples: DEFAULT_MOD_DEPTH_SAMPLES,
            smoothing_ms: DEFAULT_SMOOTHING_MS,
            output_gain: DEFAULT_OUTPUT_GAIN,
        }
    }
}

impl SpringReverbConfig {
    pub fn validate(&self) -> Result<(), SpringReverbError> {
        let fields = [
            self.sample_rate_hz,
            self.highpass_hz,
            self.damping_hz,
            self.decay_seconds,
            self.dispersion,
            self.pre_delay_ms,
            self.mix,
            self.width,
            self.drive,
            self.cross_coupling,
            self.mod_rate_hz,
            self.mod_depth_samples,
            self.smoothing_ms,
            self.output_gain,
        ];
        for v in fields {
            if !v.is_finite() {
                return Err(SpringReverbError::NonFiniteParameter);
            }
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(SpringReverbError::InvalidSampleRate);
        }
        if self.stage_count < MIN_DISPERSION_STAGES || self.stage_count > MAX_DISPERSION_STAGES {
            return Err(SpringReverbError::InvalidStageCount);
        }
        let nyquist = self.sample_rate_hz * 0.49;
        if self.highpass_hz < MIN_HIGHPASS_HZ
            || self.highpass_hz > MAX_HIGHPASS_HZ
            || self.highpass_hz >= nyquist
        {
            return Err(SpringReverbError::InvalidHighpassFrequency);
        }
        if self.damping_hz < MIN_DAMPING_HZ
            || self.damping_hz > MAX_DAMPING_HZ
            || self.damping_hz >= nyquist
        {
            return Err(SpringReverbError::InvalidDampingFrequency);
        }
        if self.decay_seconds < MIN_DECAY_SECONDS || self.decay_seconds > MAX_DECAY_SECONDS {
            return Err(SpringReverbError::InvalidDecaySeconds);
        }
        if self.dispersion < MIN_ALLPASS_COEFF || self.dispersion > MAX_ALLPASS_COEFF {
            return Err(SpringReverbError::InvalidDispersionAmount);
        }
        if self.pre_delay_ms < MIN_PREDELAY_MS || self.pre_delay_ms > MAX_PREDELAY_MS {
            return Err(SpringReverbError::InvalidPreDelayMs);
        }
        if self.mix < 0.0 || self.mix > 1.0 {
            return Err(SpringReverbError::InvalidMix);
        }
        if self.width < 0.0 || self.width > 1.0 {
            return Err(SpringReverbError::InvalidWidth);
        }
        if self.drive < MIN_DRIVE || self.drive > MAX_DRIVE {
            return Err(SpringReverbError::InvalidDrive);
        }
        if self.cross_coupling < 0.0 || self.cross_coupling > 0.95 {
            return Err(SpringReverbError::InvalidCrossCoupling);
        }
        if self.mod_rate_hz < 0.0
            || self.mod_rate_hz > MAX_MOD_RATE_HZ
            || self.mod_depth_samples < 0.0
            || self.mod_depth_samples > MAX_MOD_DEPTH_SAMPLES
        {
            return Err(SpringReverbError::InvalidModulation);
        }
        if self.smoothing_ms < MIN_SMOOTHING_MS || self.smoothing_ms > MAX_SMOOTHING_MS {
            return Err(SpringReverbError::InvalidSmoothingMs);
        }
        if self.output_gain < MIN_OUTPUT_GAIN || self.output_gain > MAX_OUTPUT_GAIN {
            return Err(SpringReverbError::InvalidOutputGain);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SpringReverbTelemetry {
    pub input_peak: f32,
    pub wet_peak: f32,
    pub output_peak: f32,
    pub tail_energy_sq: f32,
    pub sanitized_event_count: u64,
    pub effective_feedback_left: f32,
    pub effective_feedback_right: f32,
    pub effective_dispersion: f32,
    pub is_tail_active: bool,
}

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
fn sanitize_sample(x: f32, sanitized_events: &mut u64) -> f32 {
    if !x.is_finite() {
        *sanitized_events = sanitized_events.saturating_add(1);
        return 0.0;
    }
    if abs_f32(x) < DENORMAL_THRESHOLD {
        return 0.0;
    }
    if x > SAFETY_CLIP_LIMIT {
        *sanitized_events = sanitized_events.saturating_add(1);
        return SAFETY_CLIP_LIMIT;
    }
    if x < -SAFETY_CLIP_LIMIT {
        *sanitized_events = sanitized_events.saturating_add(1);
        return -SAFETY_CLIP_LIMIT;
    }
    x
}

#[inline]
fn flush_denormal(x: f32) -> f32 {
    if !x.is_finite() || abs_f32(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn exp_f64(raw_x: f64) -> f64 {
    let x = if raw_x < MIN_EXP_ARG {
        MIN_EXP_ARG
    } else if raw_x > MAX_EXP_ARG {
        MAX_EXP_ARG
    } else {
        raw_x
    };
    let k_f = (x * INV_LN2) + if x >= 0.0 { 0.5 } else { -0.5 };
    let k = k_f as i64;
    let r = x - (k as f64) * LN2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r3 * r;
    let r5 = r4 * r;
    let r6 = r5 * r;
    let r7 = r6 * r;
    let poly = 1.0
        + r
        + r2 * 0.5
        + r3 * (1.0 / 6.0)
        + r4 * (1.0 / 24.0)
        + r5 * (1.0 / 120.0)
        + r6 * (1.0 / 720.0)
        + r7 * (1.0 / 5_040.0);
    let biased = k.saturating_add(F64_EXP_BIAS);
    if biased <= 0 {
        return 0.0;
    }
    let scale = f64::from_bits((biased as u64) << F64_MANTISSA_BITS);
    poly * scale
}

fn sin_f64(raw_angle: f64) -> f64 {
    let turns = (raw_angle / TWO_PI) as i64;
    let mut a = raw_angle - (turns as f64) * TWO_PI;
    if a > PI {
        a -= TWO_PI;
    } else if a < -PI {
        a += TWO_PI;
    }
    if a > HALF_PI {
        a = PI - a;
    } else if a < -HALF_PI {
        a = -PI - a;
    }
    let a2 = a * a;
    let a3 = a2 * a;
    let a5 = a3 * a2;
    let a7 = a5 * a2;
    let a9 = a7 * a2;
    a - a3 * (1.0 / 6.0) + a5 * (1.0 / 120.0) - a7 * (1.0 / 5_040.0) + a9 * (1.0 / 362_880.0)
}

#[inline]
fn soft_saturate(x: f32) -> f32 {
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
fn one_pole_coeff(freq_hz: f32, sample_rate_hz: f32) -> f32 {
    let clamped_sr = clamp_f32(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
    let clamped_fc = clamp_f32(freq_hz, 1.0, clamped_sr * 0.49);
    let c = exp_f64(-TWO_PI * (clamped_fc as f64) / (clamped_sr as f64)) as f32;
    clamp_f32(c, 0.0, 0.999_95)
}

#[inline]
fn smooth_coeff_from_ms(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let clamped_ms = clamp_f32(time_ms, MIN_SMOOTHING_MS, MAX_SMOOTHING_MS);
    let clamped_sr = clamp_f32(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
    let tau_samples = (clamped_ms as f64) * 0.001 * (clamped_sr as f64);
    let c = exp_f64(-1.0 / tau_samples) as f32;
    clamp_f32(c, 0.0, 0.999_99)
}

#[inline]
fn feedback_for_decay(delay_samples: f32, decay_seconds: f32, sample_rate_hz: f32) -> f32 {
    let clamped_decay = clamp_f32(decay_seconds, MIN_DECAY_SECONDS, MAX_DECAY_SECONDS);
    let clamped_sr = clamp_f32(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
    let delay_sec = (delay_samples / clamped_sr) as f64;
    let g = exp_f64(-LN_1000 * delay_sec / (clamped_decay as f64)) as f32;
    clamp_f32(g, 0.0, MAX_FEEDBACK_GAIN)
}

#[derive(Debug, Clone, Copy)]
struct ParamSmoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl ParamSmoother {
    const fn new(value: f32, coeff: f32) -> Self {
        Self {
            current: value,
            target: value,
            coeff,
        }
    }

    #[inline]
    fn set_target(&mut self, value: f32) {
        self.target = value;
    }

    #[inline]
    fn set_coeff(&mut self, coeff: f32) {
        self.coeff = coeff;
    }

    #[inline]
    fn snap(&mut self) {
        self.current = self.target;
    }

    #[inline]
    fn next(&mut self) -> f32 {
        let next = self.target + self.coeff * (self.current - self.target);
        self.current = flush_denormal(next);
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct FirstOrderHighpass {
    prev_x: f32,
    prev_y: f32,
    coeff: f32,
}

impl FirstOrderHighpass {
    const fn new(coeff: f32) -> Self {
        Self {
            prev_x: 0.0,
            prev_y: 0.0,
            coeff,
        }
    }

    #[inline]
    fn set_coeff(&mut self, coeff: f32) {
        self.coeff = clamp_f32(coeff, 0.0, 0.999_95);
    }

    #[inline]
    fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_y = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let gain = 0.5 * (1.0 + self.coeff);
        let y = gain * (x - self.prev_x) + self.coeff * self.prev_y;
        let clean_y = flush_denormal(y);
        self.prev_x = flush_denormal(x);
        self.prev_y = clean_y;
        clean_y
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowpass {
    state: f32,
    coeff: f32,
}

impl OnePoleLowpass {
    const fn new(coeff: f32) -> Self {
        Self { state: 0.0, coeff }
    }

    #[inline]
    fn set_coeff(&mut self, coeff: f32) {
        self.coeff = clamp_f32(coeff, 0.0, 0.999_95);
    }

    #[inline]
    fn reset(&mut self) {
        self.state = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = (1.0 - self.coeff) * x + self.coeff * self.state;
        let clean_y = flush_denormal(y);
        self.state = clean_y;
        clean_y
    }
}

#[derive(Debug, Clone, Copy)]
struct AllpassSection {
    state: f32,
}

impl AllpassSection {
    const fn new() -> Self {
        Self { state: 0.0 }
    }

    #[inline]
    fn reset(&mut self) {
        self.state = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f32, coeff: f32) -> f32 {
        let a = clamp_f32(coeff, MIN_ALLPASS_COEFF, MAX_ALLPASS_COEFF);
        let y = flush_denormal(a * x + self.state);
        self.state = flush_denormal(x - a * y);
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct AllpassChirpChain {
    sections: [AllpassSection; MAX_DISPERSION_STAGES],
    active_stages: usize,
    coeff_offset: f32,
}

impl AllpassChirpChain {
    const fn new(active_stages: usize, coeff_offset: f32) -> Self {
        Self {
            sections: [AllpassSection::new(); MAX_DISPERSION_STAGES],
            active_stages,
            coeff_offset,
        }
    }

    fn set_active_stages(&mut self, stages: usize) {
        self.active_stages = if stages < MIN_DISPERSION_STAGES {
            MIN_DISPERSION_STAGES
        } else if stages > MAX_DISPERSION_STAGES {
            MAX_DISPERSION_STAGES
        } else {
            stages
        };
    }

    fn reset(&mut self) {
        for section in &mut self.sections {
            section.reset();
        }
    }

    #[inline]
    fn process(&mut self, x: f32, base_coeff: f32) -> f32 {
        let mut signal = x;
        let count = self.active_stages;
        let denom = if count > 1 { (count - 1) as f32 } else { 1.0 };
        let mut i = 0;
        while i < count {
            let norm = (i as f32) / denom;
            let spread = (norm - 0.5) * STAGE_SPREAD_FACTOR;
            let stage_coeff = clamp_f32(
                base_coeff + self.coeff_offset + spread,
                MIN_ALLPASS_COEFF,
                MAX_ALLPASS_COEFF,
            );
            signal = self.sections[i].process(signal, stage_coeff);
            i += 1;
        }
        signal
    }
}

#[derive(Debug, Clone)]
struct FixedRingBuffer<const N: usize> {
    data: [f32; N],
    write_idx: usize,
}

impl<const N: usize> FixedRingBuffer<N> {
    const fn new() -> Self {
        Self {
            data: [0.0; N],
            write_idx: 0,
        }
    }

    fn reset(&mut self) {
        for sample in &mut self.data {
            *sample = 0.0;
        }
        self.write_idx = 0;
    }

    #[inline]
    fn write(&mut self, sample: f32) {
        self.data[self.write_idx] = flush_denormal(sample);
        self.write_idx += 1;
        if self.write_idx >= N {
            self.write_idx = 0;
        }
    }

    #[inline]
    fn read_int(&self, delay_samples: usize) -> f32 {
        let max_delay = N.saturating_sub(1);
        let d = if delay_samples > max_delay {
            max_delay
        } else {
            delay_samples
        };
        let idx = (self.write_idx + N - d) % N;
        self.data[idx]
    }

    #[inline]
    fn read_linear(&self, delay_samples: f32) -> f32 {
        let max_delay = N.saturating_sub(2) as f32;
        let d = clamp_f32(delay_samples, 1.0, max_delay);
        let int_part = d as usize;
        let frac = d - (int_part as f32);
        let idx0 = (self.write_idx + N - int_part) % N;
        let idx1 = if idx0 == 0 { N - 1 } else { idx0 - 1 };
        let s0 = self.data[idx0];
        let s1 = self.data[idx1];
        flush_denormal(s0 + frac * (s1 - s0))
    }
}

#[derive(Debug, Clone)]
struct SpringTankChannel {
    input_hp: FirstOrderHighpass,
    chirp_chain: AllpassChirpChain,
    tank_delay: FixedRingBuffer<MAX_TANK_DELAY_SAMPLES>,
    damping_lp: OnePoleLowpass,
    base_delay_samples: f32,
    feedback_state: f32,
    lfo_phase: f64,
}

impl SpringTankChannel {
    fn new(
        stage_count: usize,
        coeff_offset: f32,
        hp_coeff: f32,
        lp_coeff: f32,
        base_delay_samples: f32,
        initial_phase: f64,
    ) -> Self {
        Self {
            input_hp: FirstOrderHighpass::new(hp_coeff),
            chirp_chain: AllpassChirpChain::new(stage_count, coeff_offset),
            tank_delay: FixedRingBuffer::new(),
            damping_lp: OnePoleLowpass::new(lp_coeff),
            base_delay_samples: clamp_f32(
                base_delay_samples,
                8.0,
                (MAX_TANK_DELAY_SAMPLES - MAX_MOD_DEPTH_SAMPLES as usize - 4) as f32,
            ),
            feedback_state: 0.0,
            lfo_phase: initial_phase,
        }
    }

    fn reset(&mut self) {
        self.input_hp.reset();
        self.chirp_chain.reset();
        self.tank_delay.reset();
        self.damping_lp.reset();
        self.feedback_state = 0.0;
        self.lfo_phase = 0.0;
    }

    #[inline]
    fn read_feedback(
        &mut self,
        mod_rate_hz: f32,
        mod_depth_samples: f32,
        sample_rate_hz: f32,
    ) -> f32 {
        let phase_inc = TWO_PI * (mod_rate_hz as f64) / (sample_rate_hz as f64);
        self.lfo_phase += phase_inc;
        if self.lfo_phase >= TWO_PI {
            self.lfo_phase -= TWO_PI;
        }
        let lfo = sin_f64(self.lfo_phase) as f32;
        let mod_delay = self.base_delay_samples + lfo * mod_depth_samples;
        let delayed = self.tank_delay.read_linear(mod_delay);
        self.damping_lp.process(delayed)
    }

    #[inline]
    fn excite(
        &mut self,
        input_sample: f32,
        drive: f32,
        dispersion: f32,
        feedback_sample: f32,
        feedback_gain: f32,
        sanitized_events: &mut u64,
    ) -> f32 {
        let filtered_in = self.input_hp.process(input_sample);
        let drive_gain = 1.0 + drive * SAT_DRIVE_SCALE;
        let saturated_in = if drive > 0.0 {
            soft_saturate(filtered_in * drive_gain) / drive_gain
        } else {
            filtered_in
        };
        let tank_sum = saturated_in + feedback_sample * feedback_gain;
        let dispersed = self.chirp_chain.process(tank_sum, dispersion);
        let clean = sanitize_sample(dispersed, sanitized_events);
        self.tank_delay.write(clean);
        self.feedback_state = clean;
        clean
    }
}

#[derive(Debug, Clone)]
pub struct SpringReverbDispersionDsp {
    config: SpringReverbConfig,
    pre_delay_l: FixedRingBuffer<MAX_PREDELAY_SAMPLES>,
    pre_delay_r: FixedRingBuffer<MAX_PREDELAY_SAMPLES>,
    pre_delay_samples: usize,
    tank_l: SpringTankChannel,
    tank_r: SpringTankChannel,
    decay_smoother: ParamSmoother,
    damping_smoother: ParamSmoother,
    dispersion_smoother: ParamSmoother,
    highpass_smoother: ParamSmoother,
    mix_smoother: ParamSmoother,
    width_smoother: ParamSmoother,
    drive_smoother: ParamSmoother,
    cross_smoother: ParamSmoother,
    gain_smoother: ParamSmoother,
    telemetry: SpringReverbTelemetry,
}

impl SpringReverbDispersionDsp {
    pub fn new(config: SpringReverbConfig) -> Result<Self, SpringReverbError> {
        config.validate()?;
        let hp_coeff = one_pole_coeff(config.highpass_hz, config.sample_rate_hz);
        let lp_coeff = one_pole_coeff(config.damping_hz, config.sample_rate_hz);
        let smooth_coeff = smooth_coeff_from_ms(config.smoothing_ms, config.sample_rate_hz);
        let delay_l = compute_tank_delay_samples(TANK_DELAY_MS_LEFT, config.sample_rate_hz);
        let delay_r = compute_tank_delay_samples(TANK_DELAY_MS_RIGHT, config.sample_rate_hz);
        let pre_delay_samples =
            compute_predelay_samples(config.pre_delay_ms, config.sample_rate_hz);
        Ok(Self {
            config,
            pre_delay_l: FixedRingBuffer::new(),
            pre_delay_r: FixedRingBuffer::new(),
            pre_delay_samples,
            tank_l: SpringTankChannel::new(
                config.stage_count,
                0.0,
                hp_coeff,
                lp_coeff,
                delay_l,
                0.0,
            ),
            tank_r: SpringTankChannel::new(
                config.stage_count,
                RIGHT_TANK_COEFF_OFFSET,
                hp_coeff,
                lp_coeff,
                delay_r,
                HALF_PI,
            ),
            decay_smoother: ParamSmoother::new(config.decay_seconds, smooth_coeff),
            damping_smoother: ParamSmoother::new(config.damping_hz, smooth_coeff),
            dispersion_smoother: ParamSmoother::new(config.dispersion, smooth_coeff),
            highpass_smoother: ParamSmoother::new(config.highpass_hz, smooth_coeff),
            mix_smoother: ParamSmoother::new(config.mix, smooth_coeff),
            width_smoother: ParamSmoother::new(config.width, smooth_coeff),
            drive_smoother: ParamSmoother::new(config.drive, smooth_coeff),
            cross_smoother: ParamSmoother::new(config.cross_coupling, smooth_coeff),
            gain_smoother: ParamSmoother::new(config.output_gain, smooth_coeff),
            telemetry: SpringReverbTelemetry::default(),
        })
    }

    pub fn with_sample_rate(sample_rate_hz: f32) -> Result<Self, SpringReverbError> {
        let config = SpringReverbConfig {
            sample_rate_hz,
            ..SpringReverbConfig::default()
        };
        Self::new(config)
    }

    pub fn config(&self) -> SpringReverbConfig {
        self.config
    }

    pub fn stage_count(&self) -> usize {
        self.config.stage_count
    }

    pub fn set_config(&mut self, config: SpringReverbConfig) -> Result<(), SpringReverbError> {
        config.validate()?;
        let sr_changed = abs_f32(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-3;
        self.config = config;
        let smooth_coeff = smooth_coeff_from_ms(config.smoothing_ms, config.sample_rate_hz);
        self.decay_smoother.set_coeff(smooth_coeff);
        self.damping_smoother.set_coeff(smooth_coeff);
        self.dispersion_smoother.set_coeff(smooth_coeff);
        self.highpass_smoother.set_coeff(smooth_coeff);
        self.mix_smoother.set_coeff(smooth_coeff);
        self.width_smoother.set_coeff(smooth_coeff);
        self.drive_smoother.set_coeff(smooth_coeff);
        self.cross_smoother.set_coeff(smooth_coeff);
        self.gain_smoother.set_coeff(smooth_coeff);
        self.decay_smoother.set_target(config.decay_seconds);
        self.damping_smoother.set_target(config.damping_hz);
        self.dispersion_smoother.set_target(config.dispersion);
        self.highpass_smoother.set_target(config.highpass_hz);
        self.mix_smoother.set_target(config.mix);
        self.width_smoother.set_target(config.width);
        self.drive_smoother.set_target(config.drive);
        self.cross_smoother.set_target(config.cross_coupling);
        self.gain_smoother.set_target(config.output_gain);
        self.tank_l
            .chirp_chain
            .set_active_stages(config.stage_count);
        self.tank_r
            .chirp_chain
            .set_active_stages(config.stage_count);
        self.pre_delay_samples =
            compute_predelay_samples(config.pre_delay_ms, config.sample_rate_hz);
        if sr_changed {
            self.tank_l.base_delay_samples =
                compute_tank_delay_samples(TANK_DELAY_MS_LEFT, config.sample_rate_hz);
            self.tank_r.base_delay_samples =
                compute_tank_delay_samples(TANK_DELAY_MS_RIGHT, config.sample_rate_hz);
            self.reset();
        }
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), SpringReverbError> {
        if !mix.is_finite() {
            return Err(SpringReverbError::NonFiniteParameter);
        }
        if !(0.0..=1.0).contains(&mix) {
            return Err(SpringReverbError::InvalidMix);
        }
        self.config.mix = mix;
        self.mix_smoother.set_target(mix);
        Ok(())
    }

    pub fn set_decay_seconds(&mut self, decay_seconds: f32) -> Result<(), SpringReverbError> {
        if !decay_seconds.is_finite() {
            return Err(SpringReverbError::NonFiniteParameter);
        }
        if !(MIN_DECAY_SECONDS..=MAX_DECAY_SECONDS).contains(&decay_seconds) {
            return Err(SpringReverbError::InvalidDecaySeconds);
        }
        self.config.decay_seconds = decay_seconds;
        self.decay_smoother.set_target(decay_seconds);
        Ok(())
    }

    pub fn set_damping_hz(&mut self, damping_hz: f32) -> Result<(), SpringReverbError> {
        if !damping_hz.is_finite() {
            return Err(SpringReverbError::NonFiniteParameter);
        }
        let nyquist = self.config.sample_rate_hz * 0.49;
        if damping_hz < MIN_DAMPING_HZ || damping_hz > MAX_DAMPING_HZ || damping_hz >= nyquist {
            return Err(SpringReverbError::InvalidDampingFrequency);
        }
        self.config.damping_hz = damping_hz;
        self.damping_smoother.set_target(damping_hz);
        Ok(())
    }

    pub fn set_dispersion(&mut self, dispersion: f32) -> Result<(), SpringReverbError> {
        if !dispersion.is_finite() {
            return Err(SpringReverbError::NonFiniteParameter);
        }
        if !(MIN_ALLPASS_COEFF..=MAX_ALLPASS_COEFF).contains(&dispersion) {
            return Err(SpringReverbError::InvalidDispersionAmount);
        }
        self.config.dispersion = dispersion;
        self.dispersion_smoother.set_target(dispersion);
        Ok(())
    }

    pub fn set_highpass_hz(&mut self, highpass_hz: f32) -> Result<(), SpringReverbError> {
        if !highpass_hz.is_finite() {
            return Err(SpringReverbError::NonFiniteParameter);
        }
        let nyquist = self.config.sample_rate_hz * 0.49;
        if highpass_hz < MIN_HIGHPASS_HZ || highpass_hz > MAX_HIGHPASS_HZ || highpass_hz >= nyquist
        {
            return Err(SpringReverbError::InvalidHighpassFrequency);
        }
        self.config.highpass_hz = highpass_hz;
        self.highpass_smoother.set_target(highpass_hz);
        Ok(())
    }

    pub fn set_width(&mut self, width: f32) -> Result<(), SpringReverbError> {
        if !width.is_finite() {
            return Err(SpringReverbError::NonFiniteParameter);
        }
        if !(0.0..=1.0).contains(&width) {
            return Err(SpringReverbError::InvalidWidth);
        }
        self.config.width = width;
        self.width_smoother.set_target(width);
        Ok(())
    }

    pub fn set_drive(&mut self, drive: f32) -> Result<(), SpringReverbError> {
        if !drive.is_finite() {
            return Err(SpringReverbError::NonFiniteParameter);
        }
        if !(MIN_DRIVE..=MAX_DRIVE).contains(&drive) {
            return Err(SpringReverbError::InvalidDrive);
        }
        self.config.drive = drive;
        self.drive_smoother.set_target(drive);
        Ok(())
    }

    pub fn set_output_gain(&mut self, output_gain: f32) -> Result<(), SpringReverbError> {
        if !output_gain.is_finite() {
            return Err(SpringReverbError::NonFiniteParameter);
        }
        if !(MIN_OUTPUT_GAIN..=MAX_OUTPUT_GAIN).contains(&output_gain) {
            return Err(SpringReverbError::InvalidOutputGain);
        }
        self.config.output_gain = output_gain;
        self.gain_smoother.set_target(output_gain);
        Ok(())
    }

    pub fn snap_smoothers(&mut self) {
        self.decay_smoother.snap();
        self.damping_smoother.snap();
        self.dispersion_smoother.snap();
        self.highpass_smoother.snap();
        self.mix_smoother.snap();
        self.width_smoother.snap();
        self.drive_smoother.snap();
        self.cross_smoother.snap();
        self.gain_smoother.snap();
    }

    pub fn reset(&mut self) {
        self.pre_delay_l.reset();
        self.pre_delay_r.reset();
        self.tank_l.reset();
        self.tank_r.reset();
        self.tank_r.lfo_phase = HALF_PI;
        self.snap_smoothers();
        self.telemetry = SpringReverbTelemetry::default();
    }

    pub fn telemetry(&self) -> SpringReverbTelemetry {
        self.telemetry
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry.input_peak = 0.0;
        self.telemetry.wet_peak = 0.0;
        self.telemetry.output_peak = 0.0;
        self.telemetry.sanitized_event_count = 0;
    }

    #[inline]
    pub fn process_stereo_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let mut sanitized_events = self.telemetry.sanitized_event_count;
        let in_l = sanitize_sample(left, &mut sanitized_events);
        let in_r = sanitize_sample(right, &mut sanitized_events);

        let decay_s = self.decay_smoother.next();
        let damping_hz = self.damping_smoother.next();
        let dispersion = self.dispersion_smoother.next();
        let highpass_hz = self.highpass_smoother.next();
        let mix = self.mix_smoother.next();
        let width = self.width_smoother.next();
        let drive = self.drive_smoother.next();
        let cross = self.cross_smoother.next();
        let out_gain = self.gain_smoother.next();

        let hp_coeff = one_pole_coeff(highpass_hz, self.config.sample_rate_hz);
        let lp_coeff = one_pole_coeff(damping_hz, self.config.sample_rate_hz);
        self.tank_l.input_hp.set_coeff(hp_coeff);
        self.tank_r.input_hp.set_coeff(hp_coeff);
        self.tank_l.damping_lp.set_coeff(lp_coeff);
        self.tank_r.damping_lp.set_coeff(lp_coeff);

        self.pre_delay_l.write(in_l);
        self.pre_delay_r.write(in_r);
        let pre_l = if self.pre_delay_samples == 0 {
            in_l
        } else {
            self.pre_delay_l.read_int(self.pre_delay_samples)
        };
        let pre_r = if self.pre_delay_samples == 0 {
            in_r
        } else {
            self.pre_delay_r.read_int(self.pre_delay_samples)
        };

        let fb_raw_l = self.tank_l.read_feedback(
            self.config.mod_rate_hz,
            self.config.mod_depth_samples,
            self.config.sample_rate_hz,
        );
        let fb_raw_r = self.tank_r.read_feedback(
            self.config.mod_rate_hz,
            self.config.mod_depth_samples,
            self.config.sample_rate_hz,
        );
        let cross_l = fb_raw_l * (1.0 - cross) + fb_raw_r * cross;
        let cross_r = fb_raw_r * (1.0 - cross) + fb_raw_l * cross;

        let fb_gain_l = feedback_for_decay(
            self.tank_l.base_delay_samples,
            decay_s,
            self.config.sample_rate_hz,
        );
        let fb_gain_r = feedback_for_decay(
            self.tank_r.base_delay_samples,
            decay_s,
            self.config.sample_rate_hz,
        );

        let raw_wet_l = self.tank_l.excite(
            pre_l,
            drive,
            dispersion,
            cross_l,
            fb_gain_l,
            &mut sanitized_events,
        );
        let raw_wet_r = self.tank_r.excite(
            pre_r,
            drive,
            dispersion,
            cross_r,
            fb_gain_r,
            &mut sanitized_events,
        );

        let mid = 0.5 * (raw_wet_l + raw_wet_r);
        let side = 0.5 * (raw_wet_l - raw_wet_r) * width;
        let wet_l = (mid + side) * WET_NORMALIZE_GAIN;
        let wet_r = (mid - side) * WET_NORMALIZE_GAIN;

        let out_l = sanitize_sample(
            (in_l * (1.0 - mix) + wet_l * mix) * out_gain,
            &mut sanitized_events,
        );
        let out_r = sanitize_sample(
            (in_r * (1.0 - mix) + wet_r * mix) * out_gain,
            &mut sanitized_events,
        );

        let in_peak = max_f32(abs_f32(in_l), abs_f32(in_r));
        let wet_peak = max_f32(abs_f32(wet_l), abs_f32(wet_r));
        let out_peak = max_f32(abs_f32(out_l), abs_f32(out_r));
        let wet_energy = 0.5 * (wet_l * wet_l + wet_r * wet_r);
        let smoothed_energy = flush_denormal(
            ENERGY_SMOOTH_COEFF * self.telemetry.tail_energy_sq
                + (1.0 - ENERGY_SMOOTH_COEFF) * wet_energy,
        );

        if in_peak > self.telemetry.input_peak {
            self.telemetry.input_peak = in_peak;
        }
        if wet_peak > self.telemetry.wet_peak {
            self.telemetry.wet_peak = wet_peak;
        }
        if out_peak > self.telemetry.output_peak {
            self.telemetry.output_peak = out_peak;
        }
        self.telemetry.tail_energy_sq = smoothed_energy;
        self.telemetry.sanitized_event_count = sanitized_events;
        self.telemetry.effective_feedback_left = fb_gain_l;
        self.telemetry.effective_feedback_right = fb_gain_r;
        self.telemetry.effective_dispersion = dispersion;
        self.telemetry.is_tail_active =
            smoothed_energy > (TAIL_ACTIVE_THRESHOLD * TAIL_ACTIVE_THRESHOLD);

        (out_l, out_r)
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), SpringReverbError> {
        if left.len() != right.len() {
            return Err(SpringReverbError::BufferLengthMismatch);
        }
        if left.is_empty() {
            return Err(SpringReverbError::ChannelBufferTooShort);
        }
        let mut i = 0;
        while i < left.len() {
            let (out_l, out_r) = self.process_stereo_sample(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }

    pub fn process_stereo_buffers(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), SpringReverbError> {
        if in_l.len() != in_r.len() || in_l.len() != out_l.len() || in_l.len() != out_r.len() {
            return Err(SpringReverbError::BufferLengthMismatch);
        }
        if in_l.is_empty() {
            return Err(SpringReverbError::ChannelBufferTooShort);
        }
        let mut i = 0;
        while i < in_l.len() {
            let (y_l, y_r) = self.process_stereo_sample(in_l[i], in_r[i]);
            out_l[i] = y_l;
            out_r[i] = y_r;
            i += 1;
        }
        Ok(())
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            let (out_l, out_r) = self.process_stereo_sample(*sample, *sample);
            *sample = 0.5 * (out_l + out_r);
        }
    }
}

#[inline]
fn max_f32(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
}

#[inline]
fn compute_predelay_samples(pre_delay_ms: f32, sample_rate_hz: f32) -> usize {
    let raw = (pre_delay_ms * 0.001 * sample_rate_hz) as usize;
    if raw >= MAX_PREDELAY_SAMPLES {
        MAX_PREDELAY_SAMPLES - 1
    } else {
        raw
    }
}

#[inline]
fn compute_tank_delay_samples(delay_ms: f32, sample_rate_hz: f32) -> f32 {
    let max_safe = (MAX_TANK_DELAY_SAMPLES - MAX_MOD_DEPTH_SAMPLES as usize - 4) as f32;
    clamp_f32(delay_ms * 0.001 * sample_rate_hz, 16.0, max_safe)
}
