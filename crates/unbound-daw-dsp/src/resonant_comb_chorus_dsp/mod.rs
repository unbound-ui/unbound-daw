use core::f32::consts::PI;
use core::fmt;

const MAX_DELAY_SAMPLES: usize = 4096;
const MAX_ALLPASS_DELAY_SAMPLES: usize = 1024;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const MIN_BASE_DELAY_MS: f32 = 0.5;
const MAX_BASE_DELAY_MS: f32 = 40.0;
const MAX_DEPTH_MS: f32 = 20.0;
const MIN_RATE_HZ: f32 = 0.02;
const MAX_RATE_HZ: f32 = 12.0;
const MAX_FEEDBACK: f32 = 0.95;
const MAX_DAMPING: f32 = 0.98;
const MAX_DIFFUSION: f32 = 0.95;
const MAX_STEREO_PHASE_DEG: f32 = 180.0;
const MIN_TRIM_DB: f32 = -24.0;
const MAX_TRIM_DB: f32 = 12.0;
const DENORMAL_FLOOR: f32 = 1.0e-20;
const SAFETY_KNEE: f32 = 0.98;
const SAFETY_CEIL: f32 = 1.05;

const AP_LEN_L0: usize = 149;
const AP_LEN_L1: usize = 337;
const AP_LEN_R0: usize = 173;
const AP_LEN_R1: usize = 379;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CombChorusMode {
    #[default]
    ClassicChorus,
    ResonantComb,
    ThroughZeroPhase,
    DiffuseEnsemble,
}

impl CombChorusMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClassicChorus => "经典立体声合唱",
            Self::ResonantComb => "谐振梳状调制",
            Self::ThroughZeroPhase => "过零相位扫频",
            Self::DiffuseEnsemble => "扩散合奏声场",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResonantCombChorusError {
    InvalidSampleRate,
    InvalidBaseDelayMs,
    InvalidDepthMs,
    InvalidRateHz,
    InvalidFeedback,
    InvalidDamping,
    InvalidDiffusion,
    InvalidStereoPhaseDeg,
    InvalidMix,
    InvalidOutputTrimDb,
    NonFiniteInput,
    BufferLengthMismatch,
    EmptyBuffer,
}

impl ResonantCombChorusError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，允许范围为 8000 Hz 至 192000 Hz",
            Self::InvalidBaseDelayMs => "基础延迟无效，允许范围为 0.5 ms 至 40.0 ms",
            Self::InvalidDepthMs => "调制深度无效，允许范围为 0.0 ms 至 20.0 ms",
            Self::InvalidRateHz => "调制速率无效，允许范围为 0.02 Hz 至 12.0 Hz",
            Self::InvalidFeedback => "谐振反馈无效，允许范围为 -0.95 至 0.95",
            Self::InvalidDamping => "高频阻尼无效，允许范围为 0.0 至 0.98",
            Self::InvalidDiffusion => "相位扩散无效，允许范围为 0.0 至 0.95",
            Self::InvalidStereoPhaseDeg => "立体声相位差无效，允许范围为 0° 至 180°",
            Self::InvalidMix => "干湿混合比无效，允许范围为 0.0 至 1.0",
            Self::InvalidOutputTrimDb => "输出微调增益无效，允许范围为 -24.0 dB 至 12.0 dB",
            Self::NonFiniteInput => "输入音频缓冲包含非有限浮点采样值",
            Self::BufferLengthMismatch => "声道缓冲长度不一致，无法完成立体声处理",
            Self::EmptyBuffer => "输入音频缓冲为空，无法执行调制处理",
        }
    }
}

impl fmt::Display for ResonantCombChorusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResonantCombChorusConfig {
    pub sample_rate_hz: f32,
    pub mode: CombChorusMode,
    pub base_delay_ms: f32,
    pub depth_ms: f32,
    pub rate_hz: f32,
    pub feedback: f32,
    pub damping: f32,
    pub diffusion: f32,
    pub stereo_phase_deg: f32,
    pub mix: f32,
    pub output_trim_db: f32,
}

impl Default for ResonantCombChorusConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            mode: CombChorusMode::ClassicChorus,
            base_delay_ms: 12.0,
            depth_ms: 4.5,
            rate_hz: 0.65,
            feedback: 0.38,
            damping: 0.35,
            diffusion: 0.45,
            stereo_phase_deg: 90.0,
            mix: 0.5,
            output_trim_db: 0.0,
        }
    }
}

impl ResonantCombChorusConfig {
    pub fn validate(&self) -> Result<(), ResonantCombChorusError> {
        if !in_range(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(ResonantCombChorusError::InvalidSampleRate);
        }
        if !in_range(self.base_delay_ms, MIN_BASE_DELAY_MS, MAX_BASE_DELAY_MS) {
            return Err(ResonantCombChorusError::InvalidBaseDelayMs);
        }
        if !in_range(self.depth_ms, 0.0, MAX_DEPTH_MS) {
            return Err(ResonantCombChorusError::InvalidDepthMs);
        }
        if !in_range(self.rate_hz, MIN_RATE_HZ, MAX_RATE_HZ) {
            return Err(ResonantCombChorusError::InvalidRateHz);
        }
        if !in_range(self.feedback, -MAX_FEEDBACK, MAX_FEEDBACK) {
            return Err(ResonantCombChorusError::InvalidFeedback);
        }
        if !in_range(self.damping, 0.0, MAX_DAMPING) {
            return Err(ResonantCombChorusError::InvalidDamping);
        }
        if !in_range(self.diffusion, 0.0, MAX_DIFFUSION) {
            return Err(ResonantCombChorusError::InvalidDiffusion);
        }
        if !in_range(self.stereo_phase_deg, 0.0, MAX_STEREO_PHASE_DEG) {
            return Err(ResonantCombChorusError::InvalidStereoPhaseDeg);
        }
        if !in_range(self.mix, 0.0, 1.0) {
            return Err(ResonantCombChorusError::InvalidMix);
        }
        if !in_range(self.output_trim_db, MIN_TRIM_DB, MAX_TRIM_DB) {
            return Err(ResonantCombChorusError::InvalidOutputTrimDb);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CombChorusTelemetry {
    pub processed_frames: u64,
    pub peak_left: f32,
    pub peak_right: f32,
    pub rms_left: f32,
    pub rms_right: f32,
    pub current_delay_left_ms: f32,
    pub current_delay_right_ms: f32,
    pub lfo_phase_norm: f32,
    pub feedback_energy: f32,
    pub dc_offset_left: f32,
    pub dc_offset_right: f32,
    pub limiter_engaged: bool,
}

#[derive(Clone, Copy, Debug)]
struct DelayLine<const N: usize> {
    buffer: [f32; N],
    write_pos: usize,
}

impl<const N: usize> DelayLine<N> {
    fn new() -> Self {
        Self {
            buffer: [0.0; N],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }

    fn push(&mut self, sample: f32) {
        self.buffer[self.write_pos] = flush_denormal(sample);
        self.write_pos = (self.write_pos + 1) % N;
    }

    fn read_cubic(&self, delay_samples: f32) -> f32 {
        let max_d = (N - 3) as f32;
        let d = clamp_f32(delay_samples, 1.0, max_d);
        let d_int = floor_f32(d) as usize;
        let frac = d - (d_int as f32);

        let idx_0 = (self.write_pos + N - d_int) % N;
        let idx_m1 = (idx_0 + 1) % N;
        let idx_1 = (idx_0 + N - 1) % N;
        let idx_2 = (idx_0 + N - 2) % N;

        let y0 = self.buffer[idx_m1];
        let y1 = self.buffer[idx_0];
        let y2 = self.buffer[idx_1];
        let y3 = self.buffer[idx_2];

        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);

        ((c3 * frac + c2) * frac + c1) * frac + c0
    }
}

#[derive(Clone, Copy, Debug)]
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

    fn process(&mut self, input: f32, damping: f32) -> f32 {
        let alpha = 1.0 - clamp_f32(damping, 0.0, MAX_DAMPING);
        self.state = flush_denormal(self.state + alpha * (input - self.state));
        self.state
    }
}

#[derive(Clone, Copy, Debug)]
struct DcBlocker {
    prev_in: f32,
    prev_out: f32,
}

impl DcBlocker {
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

    fn process(&mut self, input: f32) -> f32 {
        let out = flush_denormal(input - self.prev_in + 0.995 * self.prev_out);
        self.prev_in = input;
        self.prev_out = out;
        out
    }
}

#[derive(Clone, Copy, Debug)]
struct AllpassDiffuser {
    buffer: [f32; MAX_ALLPASS_DELAY_SAMPLES],
    write_pos: usize,
    delay_len: usize,
}

impl AllpassDiffuser {
    fn new(delay_len: usize) -> Self {
        let safe_len = delay_len.clamp(1, MAX_ALLPASS_DELAY_SAMPLES - 1);
        Self {
            buffer: [0.0; MAX_ALLPASS_DELAY_SAMPLES],
            write_pos: 0,
            delay_len: safe_len,
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }

    fn process(&mut self, input: f32, coeff: f32) -> f32 {
        let g = clamp_f32(coeff, 0.0, MAX_DIFFUSION);
        let read_pos = (self.write_pos + MAX_ALLPASS_DELAY_SAMPLES - self.delay_len)
            % MAX_ALLPASS_DELAY_SAMPLES;
        let delayed = self.buffer[read_pos];
        let v = flush_denormal(input + g * delayed);
        self.buffer[self.write_pos] = v;
        self.write_pos = (self.write_pos + 1) % MAX_ALLPASS_DELAY_SAMPLES;
        flush_denormal(delayed - g * v)
    }
}

#[derive(Clone, Debug)]
pub struct ResonantCombChorusProcessor {
    config: ResonantCombChorusConfig,
    trim_gain: f32,
    delay_left: DelayLine<MAX_DELAY_SAMPLES>,
    delay_right: DelayLine<MAX_DELAY_SAMPLES>,
    dry_ref_left: DelayLine<MAX_DELAY_SAMPLES>,
    dry_ref_right: DelayLine<MAX_DELAY_SAMPLES>,
    damp_left: OnePoleLowpass,
    damp_right: OnePoleLowpass,
    dc_left: DcBlocker,
    dc_right: DcBlocker,
    diff_l0: AllpassDiffuser,
    diff_l1: AllpassDiffuser,
    diff_r0: AllpassDiffuser,
    diff_r1: AllpassDiffuser,
    lfo_phase: f32,
    drift_phase: f32,
    feedback_left: f32,
    feedback_right: f32,
    telemetry: CombChorusTelemetry,
}

impl ResonantCombChorusProcessor {
    pub fn new(config: ResonantCombChorusConfig) -> Result<Self, ResonantCombChorusError> {
        config.validate()?;
        Ok(Self {
            trim_gain: db_to_linear(config.output_trim_db),
            config,
            delay_left: DelayLine::new(),
            delay_right: DelayLine::new(),
            dry_ref_left: DelayLine::new(),
            dry_ref_right: DelayLine::new(),
            damp_left: OnePoleLowpass::new(),
            damp_right: OnePoleLowpass::new(),
            dc_left: DcBlocker::new(),
            dc_right: DcBlocker::new(),
            diff_l0: AllpassDiffuser::new(AP_LEN_L0),
            diff_l1: AllpassDiffuser::new(AP_LEN_L1),
            diff_r0: AllpassDiffuser::new(AP_LEN_R0),
            diff_r1: AllpassDiffuser::new(AP_LEN_R1),
            lfo_phase: 0.0,
            drift_phase: 0.0,
            feedback_left: 0.0,
            feedback_right: 0.0,
            telemetry: CombChorusTelemetry::default(),
        })
    }

    pub fn set_config(
        &mut self,
        config: ResonantCombChorusConfig,
    ) -> Result<(), ResonantCombChorusError> {
        config.validate()?;
        self.config = config;
        self.trim_gain = db_to_linear(config.output_trim_db);
        Ok(())
    }

    pub fn config(&self) -> &ResonantCombChorusConfig {
        &self.config
    }

    pub fn telemetry(&self) -> CombChorusTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.delay_left.reset();
        self.delay_right.reset();
        self.dry_ref_left.reset();
        self.dry_ref_right.reset();
        self.damp_left.reset();
        self.damp_right.reset();
        self.dc_left.reset();
        self.dc_right.reset();
        self.diff_l0.reset();
        self.diff_l1.reset();
        self.diff_r0.reset();
        self.diff_r1.reset();
        self.lfo_phase = 0.0;
        self.drift_phase = 0.0;
        self.feedback_left = 0.0;
        self.feedback_right = 0.0;
        self.telemetry = CombChorusTelemetry::default();
    }

    pub fn process_sample(
        &mut self,
        left: f32,
        right: f32,
    ) -> Result<(f32, f32), ResonantCombChorusError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(ResonantCombChorusError::NonFiniteInput);
        }
        let (out_l, out_r, limiter_hit) = self.tick_frame(left, right);
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        self.telemetry.peak_left = abs_f32(out_l);
        self.telemetry.peak_right = abs_f32(out_r);
        self.telemetry.rms_left = abs_f32(out_l);
        self.telemetry.rms_right = abs_f32(out_r);
        self.telemetry.limiter_engaged = limiter_hit;
        Ok((out_l, out_r))
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<CombChorusTelemetry, ResonantCombChorusError> {
        if left.is_empty() || right.is_empty() {
            return Err(ResonantCombChorusError::EmptyBuffer);
        }
        if left.len() != right.len() {
            return Err(ResonantCombChorusError::BufferLengthMismatch);
        }
        for sample in left.iter().chain(right.iter()) {
            if !sample.is_finite() {
                return Err(ResonantCombChorusError::NonFiniteInput);
            }
        }

        let mut peak_l = 0.0_f32;
        let mut peak_r = 0.0_f32;
        let mut sum_sq_l = 0.0_f32;
        let mut sum_sq_r = 0.0_f32;
        let mut sum_l = 0.0_f32;
        let mut sum_r = 0.0_f32;
        let mut limiter_hit = false;

        for (l_slot, r_slot) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r, hit) = self.tick_frame(*l_slot, *r_slot);
            *l_slot = out_l;
            *r_slot = out_r;
            let al = abs_f32(out_l);
            let ar = abs_f32(out_r);
            if al > peak_l {
                peak_l = al;
            }
            if ar > peak_r {
                peak_r = ar;
            }
            sum_sq_l += out_l * out_l;
            sum_sq_r += out_r * out_r;
            sum_l += out_l;
            sum_r += out_r;
            limiter_hit |= hit;
        }

        let inv_n = 1.0 / (left.len() as f32);
        self.telemetry.processed_frames = self
            .telemetry
            .processed_frames
            .saturating_add(left.len() as u64);
        self.telemetry.peak_left = peak_l;
        self.telemetry.peak_right = peak_r;
        self.telemetry.rms_left = sqrt_approx(sum_sq_l * inv_n);
        self.telemetry.rms_right = sqrt_approx(sum_sq_r * inv_n);
        self.telemetry.dc_offset_left = sum_l * inv_n;
        self.telemetry.dc_offset_right = sum_r * inv_n;
        self.telemetry.limiter_engaged = limiter_hit;
        Ok(self.telemetry)
    }

    pub fn process_mono_to_stereo(
        &mut self,
        input: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<CombChorusTelemetry, ResonantCombChorusError> {
        if input.is_empty() || left_out.is_empty() || right_out.is_empty() {
            return Err(ResonantCombChorusError::EmptyBuffer);
        }
        if input.len() != left_out.len() || input.len() != right_out.len() {
            return Err(ResonantCombChorusError::BufferLengthMismatch);
        }
        for sample in input.iter() {
            if !sample.is_finite() {
                return Err(ResonantCombChorusError::NonFiniteInput);
            }
        }
        left_out.copy_from_slice(input);
        right_out.copy_from_slice(input);
        self.process_stereo_block(left_out, right_out)
    }

    fn tick_frame(&mut self, in_l: f32, in_r: f32) -> (f32, f32, bool) {
        let sr = self.config.sample_rate_hz;
        let phase_offset = self.config.stereo_phase_deg / 360.0;

        let lfo_l = sin_turns(self.lfo_phase);
        let lfo_r = sin_turns(wrap_unit(self.lfo_phase + phase_offset));

        let (mod_l, mod_r, fb_scale, diff_scale, use_dry_ref) = match self.config.mode {
            CombChorusMode::ClassicChorus => (lfo_l, lfo_r, 1.0, 0.85, false),
            CombChorusMode::ResonantComb => (
                0.75 * lfo_l + 0.25 * cos_turns(self.lfo_phase),
                0.75 * lfo_r + 0.25 * cos_turns(wrap_unit(self.lfo_phase + phase_offset)),
                1.0,
                0.65,
                false,
            ),
            CombChorusMode::ThroughZeroPhase => (lfo_l, lfo_r, 0.72, 0.9, true),
            CombChorusMode::DiffuseEnsemble => {
                let d_l = sin_turns(self.drift_phase);
                let d_r = cos_turns(self.drift_phase);
                (
                    0.7 * lfo_l + 0.3 * d_l,
                    0.7 * lfo_r + 0.3 * d_r,
                    0.85,
                    1.0,
                    false,
                )
            }
        };

        let base_ms = self.config.base_delay_ms;
        let depth_ms = self.config.depth_ms;
        let max_delay_ms = ((MAX_DELAY_SAMPLES - 4) as f32) * 1000.0 / sr;

        let delay_l_ms = clamp_f32(base_ms + depth_ms * mod_l, 0.25, max_delay_ms);
        let delay_r_ms = clamp_f32(base_ms + depth_ms * mod_r, 0.25, max_delay_ms);
        let delay_l_smp = delay_l_ms * sr * 0.001;
        let delay_r_smp = delay_r_ms * sr * 0.001;

        let effective_fb = clamp_f32(self.config.feedback * fb_scale, -MAX_FEEDBACK, MAX_FEEDBACK);
        let effective_diff = clamp_f32(self.config.diffusion * diff_scale, 0.0, MAX_DIFFUSION);

        let write_l = tanh_soft(in_l + effective_fb * self.feedback_left);
        let write_r = tanh_soft(in_r + effective_fb * self.feedback_right);
        self.delay_left.push(write_l);
        self.delay_right.push(write_r);

        let wet_raw_l = self.delay_left.read_cubic(delay_l_smp);
        let wet_raw_r = self.delay_right.read_cubic(delay_r_smp);

        let diff_l = self.diff_l1.process(
            self.diff_l0.process(wet_raw_l, effective_diff),
            effective_diff * 0.8,
        );
        let diff_r = self.diff_r1.process(
            self.diff_r0.process(wet_raw_r, effective_diff),
            effective_diff * 0.8,
        );

        let fb_src_l = self
            .dc_left
            .process(self.damp_left.process(diff_l, self.config.damping));
        let fb_src_r = self
            .dc_right
            .process(self.damp_right.process(diff_r, self.config.damping));
        let cross_feed = 0.12 * effective_diff;
        self.feedback_left = flush_denormal((1.0 - cross_feed) * fb_src_l + cross_feed * fb_src_r);
        self.feedback_right = flush_denormal((1.0 - cross_feed) * fb_src_r + cross_feed * fb_src_l);

        let (dry_l, dry_r) = if use_dry_ref {
            self.dry_ref_left.push(in_l);
            self.dry_ref_right.push(in_r);
            let ref_smp = clamp_f32(base_ms, 0.25, max_delay_ms) * sr * 0.001;
            (
                self.dry_ref_left.read_cubic(ref_smp),
                self.dry_ref_right.read_cubic(ref_smp),
            )
        } else {
            (in_l, in_r)
        };

        let mix = self.config.mix;
        let (dry_gain, wet_gain) = if mix <= 0.0 {
            (1.0, 0.0)
        } else if mix >= 1.0 {
            (0.0, 1.0)
        } else {
            (cos_turns(mix * 0.25), sin_turns(mix * 0.25))
        };

        let mixed_l = (dry_gain * dry_l + wet_gain * diff_l) * self.trim_gain;
        let mixed_r = (dry_gain * dry_r + wet_gain * diff_r) * self.trim_gain;

        let (out_l, hit_l) = safety_limit(mixed_l);
        let (out_r, hit_r) = safety_limit(mixed_r);

        self.lfo_phase = wrap_unit(self.lfo_phase + self.config.rate_hz / sr);
        self.drift_phase = wrap_unit(self.drift_phase + (self.config.rate_hz * 0.37) / sr);

        self.telemetry.current_delay_left_ms = delay_l_ms;
        self.telemetry.current_delay_right_ms = delay_r_ms;
        self.telemetry.lfo_phase_norm = self.lfo_phase;
        self.telemetry.feedback_energy = 0.5
            * (self.feedback_left * self.feedback_left + self.feedback_right * self.feedback_right);

        (out_l, out_r, hit_l || hit_r)
    }
}

fn in_range(value: f32, min: f32, max: f32) -> bool {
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

fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

fn floor_f32(x: f32) -> f32 {
    let i = x as i32;
    if (i as f32) > x {
        (i - 1) as f32
    } else {
        i as f32
    }
}

fn wrap_unit(x: f32) -> f32 {
    let w = x - floor_f32(x);
    if w >= 1.0 {
        w - 1.0
    } else if w < 0.0 {
        w + 1.0
    } else {
        w
    }
}

fn flush_denormal(x: f32) -> f32 {
    if abs_f32(x) < DENORMAL_FLOOR { 0.0 } else { x }
}

fn sin_turns(turns: f32) -> f32 {
    let t = wrap_unit(turns);
    let x = if t <= 0.5 {
        t * 2.0 * PI
    } else {
        (t - 1.0) * 2.0 * PI
    };
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let ax = abs_f32(x);
    let r = if ax > PI * 0.5 { PI - ax } else { ax };
    let r2 = r * r;
    let s = r
        * (1.0
            + r2 * (-0.166_666_67
                + r2 * (0.008_333_334 + r2 * (-0.000_198_412_7 + r2 * 2.755_731_9e-6))));
    sign * s
}

fn cos_turns(turns: f32) -> f32 {
    sin_turns(turns + 0.25)
}

fn tanh_soft(x: f32) -> f32 {
    let c = clamp_f32(x, -3.0, 3.0);
    let c2 = c * c;
    c * (27.0 + c2) / (27.0 + 9.0 * c2)
}

fn safety_limit(x: f32) -> (f32, bool) {
    let ax = abs_f32(x);
    if ax <= SAFETY_KNEE {
        (x, false)
    } else {
        let sign = if x < 0.0 { -1.0 } else { 1.0 };
        let over = ax - SAFETY_KNEE;
        let headroom = SAFETY_CEIL - SAFETY_KNEE;
        let shaped = SAFETY_KNEE + headroom * tanh_soft(over / headroom);
        (sign * shaped, true)
    }
}

fn sqrt_approx(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = f32::from_bits(0x1fbd_1df5 + (x.to_bits() >> 1));
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g
}

fn db_to_linear(db: f32) -> f32 {
    let exp2_arg = db * (1.0 / 6.020_599_9);
    let k = floor_f32(exp2_arg);
    let f = exp2_arg - k;
    let p = 1.0
        + f * (0.693_147_2
            + f * (0.240_226_5 + f * (0.055_504_11 + f * (0.009_618_13 + f * 0.001_333_36))));
    let ki = clamp_f32(k, -120.0, 120.0) as i32;
    let pow2_k = f32::from_bits(((ki + 127) as u32) << 23);
    p * pow2_k
}

#[cfg(test)]
mod tests;
