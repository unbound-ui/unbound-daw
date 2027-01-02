#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_DELAY_SAMPLES: usize = 16_384;
const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const MIN_BASE_DELAY_MS: f32 = 2.0;
const MAX_BASE_DELAY_MS: f32 = 40.0;
const MIN_MOD_DEPTH_MS: f32 = 0.0;
const MAX_MOD_DEPTH_MS: f32 = 15.0;
const MIN_LFO_RATE_HZ: f32 = 0.05;
const MAX_LFO_RATE_HZ: f32 = 8.0;
const MIN_FEEDBACK: f32 = -0.85;
const MAX_FEEDBACK: f32 = 0.85;
const MIN_LOW_CUT_HZ: f32 = 20.0;
const MAX_LOW_CUT_HZ: f32 = 2_000.0;
const DENORMAL_FLOOR: f32 = 1.0e-20;
const PI: f32 = core::f32::consts::PI;
const TAU: f32 = core::f32::consts::TAU;
const ONE_THIRD: f32 = 1.0 / 3.0;
const TWO_THIRDS: f32 = 2.0 / 3.0;
const QUARTER: f32 = 0.25;
const INV_SQRT_3: f32 = 0.577_350_26;
const INV_SQRT_2: f32 = core::f32::consts::FRAC_1_SQRT_2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChorusError {
    InvalidSampleRate,
    InvalidBaseDelay,
    InvalidModDepth,
    InvalidLfoRate,
    InvalidFeedback,
    InvalidLowCutHz,
    InvalidWetMix,
    InvalidStereoSpread,
    InvalidCrossFeedback,
    InvalidFrameValue,
    ChannelLengthMismatch,
}

impl ChorusError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 192000 Hz 范围内且为有限数值",
            Self::InvalidBaseDelay => "基础延迟无效，必须在 2.0 至 40.0 ms 范围内且为有限数值",
            Self::InvalidModDepth => "调制深度无效，必须在 0.0 至 15.0 ms 范围内且为有限数值",
            Self::InvalidLfoRate => "低频振荡器速率无效，必须在 0.05 至 8.0 Hz 范围内且为有限数值",
            Self::InvalidFeedback => "反馈系数无效，必须在 -0.85 至 0.85 范围内且为有限数值",
            Self::InvalidLowCutHz => {
                "反馈低切截止频率无效，必须在 20 至 2000 Hz 范围内且低于奈奎斯特频率"
            }
            Self::InvalidWetMix => "干湿比无效，必须在 0.0 至 1.0 范围内且为有限数值",
            Self::InvalidStereoSpread => "立体声展宽无效，必须在 0.0 至 1.0 范围内且为有限数值",
            Self::InvalidCrossFeedback => "交叉反馈系数无效，必须在 0.0 至 1.0 范围内且为有限数值",
            Self::InvalidFrameValue => "输入音频采样点包含非有限数值（NaN 或无穷大）",
            Self::ChannelLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for ChorusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for ChorusError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoPhaseTopology {
    TriPhase120,
    Quadrature90,
    HybridTriQuad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    SoftTriangle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DelayInterpolation {
    Linear,
    CubicHermite,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChorusConfig {
    pub sample_rate_hz: f32,
    pub topology: LfoPhaseTopology,
    pub waveform: LfoWaveform,
    pub interpolation: DelayInterpolation,
    pub base_delay_ms: f32,
    pub mod_depth_ms: f32,
    pub lfo_rate_hz: f32,
    pub feedback: f32,
    pub low_cut_hz: f32,
    pub wet_mix: f32,
    pub stereo_spread: f32,
    pub cross_feedback: f32,
}

impl Default for ChorusConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            topology: LfoPhaseTopology::TriPhase120,
            waveform: LfoWaveform::Sine,
            interpolation: DelayInterpolation::CubicHermite,
            base_delay_ms: 14.0,
            mod_depth_ms: 4.5,
            lfo_rate_hz: 0.65,
            feedback: 0.25,
            low_cut_hz: 180.0,
            wet_mix: 0.5,
            stereo_spread: 0.85,
            cross_feedback: 0.2,
        }
    }
}

impl ChorusConfig {
    pub fn validate(&self) -> Result<(), ChorusError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ChorusError::InvalidSampleRate);
        }
        if !self.base_delay_ms.is_finite()
            || self.base_delay_ms < MIN_BASE_DELAY_MS
            || self.base_delay_ms > MAX_BASE_DELAY_MS
        {
            return Err(ChorusError::InvalidBaseDelay);
        }
        if !self.mod_depth_ms.is_finite()
            || self.mod_depth_ms < MIN_MOD_DEPTH_MS
            || self.mod_depth_ms > MAX_MOD_DEPTH_MS
        {
            return Err(ChorusError::InvalidModDepth);
        }
        if !self.lfo_rate_hz.is_finite()
            || self.lfo_rate_hz < MIN_LFO_RATE_HZ
            || self.lfo_rate_hz > MAX_LFO_RATE_HZ
        {
            return Err(ChorusError::InvalidLfoRate);
        }
        if !self.feedback.is_finite()
            || self.feedback < MIN_FEEDBACK
            || self.feedback > MAX_FEEDBACK
        {
            return Err(ChorusError::InvalidFeedback);
        }
        let nyquist = self.sample_rate_hz * 0.49;
        if !self.low_cut_hz.is_finite()
            || self.low_cut_hz < MIN_LOW_CUT_HZ
            || self.low_cut_hz > MAX_LOW_CUT_HZ
            || self.low_cut_hz >= nyquist
        {
            return Err(ChorusError::InvalidLowCutHz);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(ChorusError::InvalidWetMix);
        }
        if !self.stereo_spread.is_finite() || self.stereo_spread < 0.0 || self.stereo_spread > 1.0 {
            return Err(ChorusError::InvalidStereoSpread);
        }
        if !self.cross_feedback.is_finite()
            || self.cross_feedback < 0.0
            || self.cross_feedback > 1.0
        {
            return Err(ChorusError::InvalidCrossFeedback);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChorusFrame {
    pub left: f32,
    pub right: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LfoPhaseSnapshot {
    pub base_phase_rad: f32,
    pub tri_taps: [f32; 3],
    pub quad_sin: f32,
    pub quad_cos: f32,
    pub effective_delay_l_ms: f32,
    pub effective_delay_r_ms: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChorusDiagnostics {
    pub processed_frames: u64,
    pub peak_input: f32,
    pub peak_wet: f32,
    pub peak_output: f32,
    pub low_cut_rms_sq: f32,
    pub feedback_rms_sq: f32,
    pub active_lfo_phase_rad: f32,
    pub max_delay_samples_used: f32,
}

impl Default for ChorusDiagnostics {
    fn default() -> Self {
        Self {
            processed_frames: 0,
            peak_input: 0.0,
            peak_wet: 0.0,
            peak_output: 0.0,
            low_cut_rms_sq: 0.0,
            feedback_rms_sq: 0.0,
            active_lfo_phase_rad: 0.0,
            max_delay_samples_used: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct OnePoleHighPass {
    alpha: f32,
    prev_x: f32,
    prev_y: f32,
}

impl OnePoleHighPass {
    fn new(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let alpha = Self::compute_alpha(cutoff_hz, sample_rate_hz);
        Self {
            alpha,
            prev_x: 0.0,
            prev_y: 0.0,
        }
    }

    fn compute_alpha(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
        let omega = PI * cutoff_hz / sample_rate_hz;
        let clamped_omega = omega.clamp(0.0001, 1.2);
        let t = tan_small_core(clamped_omega);
        (1.0 / (1.0 + t)).clamp(0.0, 0.9999)
    }

    fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        self.alpha = Self::compute_alpha(cutoff_hz, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_y = 0.0;
    }

    fn process(&mut self, x: f32) -> f32 {
        let mut y = self.alpha * (self.prev_y + x - self.prev_x);
        if y.abs() < DENORMAL_FLOOR {
            y = 0.0;
        }
        self.prev_x = x;
        self.prev_y = y;
        y
    }
}

#[derive(Clone, Copy, Debug)]
struct DelayBuffer {
    data: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
}

impl DelayBuffer {
    fn new() -> Self {
        Self {
            data: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        self.data.fill(0.0);
        self.write_pos = 0;
    }

    fn write(&mut self, sample: f32) {
        self.data[self.write_pos] = sample;
        self.write_pos = (self.write_pos + 1) & DELAY_MASK;
    }

    fn read_linear(&self, delay_samples: f32) -> f32 {
        let max_d = (MAX_DELAY_SAMPLES - 4) as f32;
        let d = delay_samples.clamp(1.0, max_d);
        let int_d = d as usize;
        let frac = d - int_d as f32;
        let idx0 = (self.write_pos + MAX_DELAY_SAMPLES - int_d) & DELAY_MASK;
        let idx1 = (idx0 + MAX_DELAY_SAMPLES - 1) & DELAY_MASK;
        let s0 = self.data[idx0];
        let s1 = self.data[idx1];
        s0 + (s1 - s0) * frac
    }

    fn read_cubic_hermite(&self, delay_samples: f32) -> f32 {
        let max_d = (MAX_DELAY_SAMPLES - 4) as f32;
        let d = delay_samples.clamp(2.0, max_d);
        let int_d = d as usize;
        let frac = d - int_d as f32;
        let idx_m1 = (self.write_pos + MAX_DELAY_SAMPLES - int_d + 1) & DELAY_MASK;
        let idx_0 = (self.write_pos + MAX_DELAY_SAMPLES - int_d) & DELAY_MASK;
        let idx_1 = (idx_0 + MAX_DELAY_SAMPLES - 1) & DELAY_MASK;
        let idx_2 = (idx_1 + MAX_DELAY_SAMPLES - 1) & DELAY_MASK;
        let xm1 = self.data[idx_m1];
        let x0 = self.data[idx_0];
        let x1 = self.data[idx_1];
        let x2 = self.data[idx_2];
        let c0 = x0;
        let c1 = 0.5 * (x1 - xm1);
        let c2 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
        let c3 = 0.5 * (x2 - xm1) + 1.5 * (x0 - x1);
        ((c3 * frac + c2) * frac + c1) * frac + c0
    }

    fn read(&self, delay_samples: f32, mode: DelayInterpolation) -> f32 {
        match mode {
            DelayInterpolation::Linear => self.read_linear(delay_samples),
            DelayInterpolation::CubicHermite => self.read_cubic_hermite(delay_samples),
        }
    }
}

pub struct StereoTriQuadChorus {
    config: ChorusConfig,
    delay_l: DelayBuffer,
    delay_r: DelayBuffer,
    hpf_l: OnePoleHighPass,
    hpf_r: OnePoleHighPass,
    lfo_phase_turns: f32,
    lfo_inc_turns: f32,
    fb_state_l: f32,
    fb_state_r: f32,
    last_delay_l_ms: f32,
    last_delay_r_ms: f32,
    diagnostics: ChorusDiagnostics,
}

impl StereoTriQuadChorus {
    pub fn new(config: ChorusConfig) -> Result<Self, ChorusError> {
        config.validate()?;
        let lfo_inc_turns = config.lfo_rate_hz / config.sample_rate_hz;
        Ok(Self {
            hpf_l: OnePoleHighPass::new(config.low_cut_hz, config.sample_rate_hz),
            hpf_r: OnePoleHighPass::new(config.low_cut_hz, config.sample_rate_hz),
            delay_l: DelayBuffer::new(),
            delay_r: DelayBuffer::new(),
            lfo_phase_turns: 0.0,
            lfo_inc_turns,
            fb_state_l: 0.0,
            fb_state_r: 0.0,
            last_delay_l_ms: config.base_delay_ms,
            last_delay_r_ms: config.base_delay_ms,
            diagnostics: ChorusDiagnostics::default(),
            config,
        })
    }

    pub fn config(&self) -> &ChorusConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: ChorusConfig) -> Result<(), ChorusError> {
        config.validate()?;
        self.lfo_inc_turns = config.lfo_rate_hz / config.sample_rate_hz;
        self.hpf_l
            .set_cutoff(config.low_cut_hz, config.sample_rate_hz);
        self.hpf_r
            .set_cutoff(config.low_cut_hz, config.sample_rate_hz);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.delay_l.reset();
        self.delay_r.reset();
        self.hpf_l.reset();
        self.hpf_r.reset();
        self.lfo_phase_turns = 0.0;
        self.fb_state_l = 0.0;
        self.fb_state_r = 0.0;
        self.last_delay_l_ms = self.config.base_delay_ms;
        self.last_delay_r_ms = self.config.base_delay_ms;
        self.diagnostics = ChorusDiagnostics::default();
    }

    pub fn reset_diagnostics(&mut self) {
        self.diagnostics = ChorusDiagnostics::default();
    }

    pub fn diagnostics(&self) -> ChorusDiagnostics {
        self.diagnostics
    }

    pub fn snapshot_lfo(&self) -> LfoPhaseSnapshot {
        let p0 = wrap_turns(self.lfo_phase_turns);
        let p1 = wrap_turns(p0 + ONE_THIRD);
        let p2 = wrap_turns(p0 + TWO_THIRDS);
        let q_sin = eval_waveform(p0, self.config.waveform);
        let q_cos = eval_waveform(wrap_turns(p0 + QUARTER), self.config.waveform);
        LfoPhaseSnapshot {
            base_phase_rad: p0 * TAU,
            tri_taps: [
                eval_waveform(p0, self.config.waveform),
                eval_waveform(p1, self.config.waveform),
                eval_waveform(p2, self.config.waveform),
            ],
            quad_sin: q_sin,
            quad_cos: q_cos,
            effective_delay_l_ms: self.last_delay_l_ms,
            effective_delay_r_ms: self.last_delay_r_ms,
        }
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> Result<ChorusFrame, ChorusError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(ChorusError::InvalidFrameValue);
        }

        let sr = self.config.sample_rate_hz;
        let ms_to_samples = sr * 0.001;
        let base_ms = self.config.base_delay_ms;
        let depth_ms = self.config.mod_depth_ms;
        let spread = self.config.stereo_spread;
        let mode = self.config.interpolation;

        let p0 = wrap_turns(self.lfo_phase_turns);
        let lfo_t0 = eval_waveform(p0, self.config.waveform);
        let lfo_t1 = eval_waveform(wrap_turns(p0 + ONE_THIRD), self.config.waveform);
        let lfo_t2 = eval_waveform(wrap_turns(p0 + TWO_THIRDS), self.config.waveform);
        let lfo_q0 = lfo_t0;
        let lfo_q1 = eval_waveform(wrap_turns(p0 + QUARTER), self.config.waveform);

        let fb_raw_l = self.fb_state_l * (1.0 - self.config.cross_feedback)
            + self.fb_state_r * self.config.cross_feedback;
        let fb_raw_r = self.fb_state_r * (1.0 - self.config.cross_feedback)
            + self.fb_state_l * self.config.cross_feedback;

        let fb_cut_l = self.hpf_l.process(fb_raw_l);
        let fb_cut_r = self.hpf_r.process(fb_raw_r);

        let write_l = soft_clip_core(left + fb_cut_l * self.config.feedback);
        let write_r = soft_clip_core(right + fb_cut_r * self.config.feedback);

        self.delay_l.write(write_l);
        self.delay_r.write(write_r);

        let (wet_l, wet_r, d_l_ms, d_r_ms) = match self.config.topology {
            LfoPhaseTopology::TriPhase120 => {
                let d0_ms = (base_ms + depth_ms * lfo_t0).max(0.5);
                let d1_ms = (base_ms + depth_ms * lfo_t1).max(0.5);
                let d2_ms = (base_ms + depth_ms * lfo_t2).max(0.5);

                let y0 = self.delay_l.read(d0_ms * ms_to_samples, mode);
                let y1_l = self.delay_l.read(d1_ms * ms_to_samples, mode);
                let y1_r = self.delay_r.read(d1_ms * ms_to_samples, mode);
                let y2 = self.delay_r.read(d2_ms * ms_to_samples, mode);

                let mid_l = 0.5 * (y1_l + y1_r);
                let pan_main = 0.5 + 0.5 * spread;
                let pan_bleed = 0.5 - 0.5 * spread;
                let out_l = (y0 * pan_main + y2 * pan_bleed + mid_l * 0.5) * INV_SQRT_3;
                let out_r = (y2 * pan_main + y0 * pan_bleed + mid_l * 0.5) * INV_SQRT_3;
                (out_l, out_r, d0_ms, d2_ms)
            }
            LfoPhaseTopology::Quadrature90 => {
                let d_l_ms = (base_ms + depth_ms * lfo_q0).max(0.5);
                let d_r_ms = (base_ms + depth_ms * lfo_q1 * (0.2 + 0.8 * spread)).max(0.5);
                let y_l = self.delay_l.read(d_l_ms * ms_to_samples, mode);
                let y_r = self.delay_r.read(d_r_ms * ms_to_samples, mode);
                let cross = 0.5 * (1.0 - spread);
                let out_l = y_l * (1.0 - cross) + y_r * cross;
                let out_r = y_r * (1.0 - cross) + y_l * cross;
                (out_l, out_r, d_l_ms, d_r_ms)
            }
            LfoPhaseTopology::HybridTriQuad => {
                let d0_ms = (base_ms + depth_ms * lfo_t0).max(0.5);
                let d1_ms = (base_ms + depth_ms * lfo_t1).max(0.5);
                let d2_ms = (base_ms + depth_ms * lfo_t2).max(0.5);
                let dq_l_ms = (base_ms + depth_ms * lfo_q0 * 0.75).max(0.5);
                let dq_r_ms = (base_ms + depth_ms * lfo_q1 * 0.75).max(0.5);

                let tri_l = (self.delay_l.read(d0_ms * ms_to_samples, mode)
                    + self.delay_l.read(d1_ms * ms_to_samples, mode) * (1.0 - spread * 0.4))
                    * 0.5;
                let tri_r = (self.delay_r.read(d2_ms * ms_to_samples, mode)
                    + self.delay_r.read(d1_ms * ms_to_samples, mode) * (1.0 - spread * 0.4))
                    * 0.5;
                let quad_l = self.delay_l.read(dq_l_ms * ms_to_samples, mode);
                let quad_r = self.delay_r.read(dq_r_ms * ms_to_samples, mode);

                let out_l = (tri_l + quad_l) * INV_SQRT_2;
                let out_r = (tri_r + quad_r) * INV_SQRT_2;
                (
                    out_l,
                    out_r,
                    (d0_ms + dq_l_ms) * 0.5,
                    (d2_ms + dq_r_ms) * 0.5,
                )
            }
        };

        self.fb_state_l = wet_l;
        self.fb_state_r = wet_r;
        self.last_delay_l_ms = d_l_ms;
        self.last_delay_r_ms = d_r_ms;

        let mix = self.config.wet_mix;
        let dry = 1.0 - mix;
        let out_l = left * dry + wet_l * mix;
        let out_r = right * dry + wet_r * mix;

        let in_peak = left.abs().max(right.abs());
        let wet_peak = wet_l.abs().max(wet_r.abs());
        let out_peak = out_l.abs().max(out_r.abs());
        let max_d_samples = d_l_ms.max(d_r_ms) * ms_to_samples;

        self.diagnostics.processed_frames = self.diagnostics.processed_frames.saturating_add(1);
        if in_peak > self.diagnostics.peak_input {
            self.diagnostics.peak_input = in_peak;
        }
        if wet_peak > self.diagnostics.peak_wet {
            self.diagnostics.peak_wet = wet_peak;
        }
        if out_peak > self.diagnostics.peak_output {
            self.diagnostics.peak_output = out_peak;
        }
        if max_d_samples > self.diagnostics.max_delay_samples_used {
            self.diagnostics.max_delay_samples_used = max_d_samples;
        }
        let raw_sq = 0.5 * (fb_raw_l * fb_raw_l + fb_raw_r * fb_raw_r);
        let cut_sq = 0.5 * (fb_cut_l * fb_cut_l + fb_cut_r * fb_cut_r);
        self.diagnostics.feedback_rms_sq += (raw_sq - self.diagnostics.feedback_rms_sq) * 0.01;
        self.diagnostics.low_cut_rms_sq += (cut_sq - self.diagnostics.low_cut_rms_sq) * 0.01;
        self.diagnostics.active_lfo_phase_rad = p0 * TAU;

        self.lfo_phase_turns = wrap_turns(self.lfo_phase_turns + self.lfo_inc_turns);

        Ok(ChorusFrame {
            left: out_l,
            right: out_r,
        })
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), ChorusError> {
        if left.len() != right.len() {
            return Err(ChorusError::ChannelLengthMismatch);
        }
        for i in 0..left.len() {
            let out = self.process_sample(left[i], right[i])?;
            left[i] = out.left;
            right[i] = out.right;
        }
        Ok(())
    }
}

pub fn sin_turns_core(turns: f32) -> f32 {
    let t = wrap_turns(turns);
    let mut x = t * TAU;
    if x > PI {
        x -= TAU;
    }
    let sign = if x > PI * 0.5 {
        x = PI - x;
        1.0
    } else if x < -PI * 0.5 {
        x = -PI - x;
        1.0
    } else {
        1.0
    };
    let x2 = x * x;
    let p = x * (1.0 - x2 * (0.166_666_67 - x2 * (0.008_333_334 - x2 * 0.000_198_412_7)));
    (sign * p).clamp(-1.0, 1.0)
}

pub fn cos_turns_core(turns: f32) -> f32 {
    sin_turns_core(turns + QUARTER)
}

pub fn soft_clip_core(x: f32) -> f32 {
    let c = x.clamp(-3.0, 3.0);
    let x2 = c * c;
    c * (27.0 + x2) / (27.0 + 9.0 * x2)
}

fn wrap_turns(turns: f32) -> f32 {
    let truncated = turns as i32;
    let mut frac = turns - truncated as f32;
    if frac < 0.0 {
        frac += 1.0;
    }
    if frac >= 1.0 {
        frac -= 1.0;
    }
    frac
}

fn triangle_turns_core(turns: f32) -> f32 {
    let t = wrap_turns(turns);
    if t < 0.25 {
        t * 4.0
    } else if t < 0.75 {
        2.0 - t * 4.0
    } else {
        t * 4.0 - 4.0
    }
}

fn eval_waveform(turns: f32, waveform: LfoWaveform) -> f32 {
    match waveform {
        LfoWaveform::Sine => sin_turns_core(turns),
        LfoWaveform::Triangle => triangle_turns_core(turns),
        LfoWaveform::SoftTriangle => 0.6 * triangle_turns_core(turns) + 0.4 * sin_turns_core(turns),
    }
}

fn tan_small_core(x: f32) -> f32 {
    let x2 = x * x;
    let x3 = x2 * x;
    let x5 = x3 * x2;
    x + x3 * 0.333_333_34 + x5 * 0.133_333_34
}

#[cfg(test)]
mod tests;
