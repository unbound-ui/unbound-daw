#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f32::consts::PI;
use core::fmt;

const MAX_DELAY_SAMPLES: usize = 2048;
const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const MAX_RATE_HZ: f32 = 20.0;
const MAX_DEPTH_MS: f32 = 20.0;
const MIN_BASE_DELAY_MS: f32 = 0.2;
const MAX_BASE_DELAY_MS: f32 = 30.0;
const MAX_FEEDBACK_ABS: f32 = 0.95;
const MIN_CUTOFF_HZ: f32 = 200.0;
const MAX_WIDTH: f32 = 2.0;
const MAX_DRIVE: f32 = 4.0;
const BUFFER_HEADROOM_SAMPLES: f32 = 8.0;
const DENORMAL_FLOOR: f32 = 1.0e-20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DelayInterpMode {
    Linear,
    Allpass,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChorusError {
    InvalidSampleRate,
    InvalidRateHz,
    InvalidDepthMs,
    InvalidBaseDelayMs,
    InvalidFeedback,
    InvalidMix,
    InvalidCutoffHz,
    InvalidPhaseOffset,
    InvalidStereoWidth,
    InvalidDrive,
    BufferLengthMismatch,
}

impl ChorusError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于有效范围内",
            Self::InvalidRateHz => "调制频率必须为有限非负数且处于有效范围内",
            Self::InvalidDepthMs => "调制深度必须为有限非负数且处于有效范围内",
            Self::InvalidBaseDelayMs => "基础延迟必须为有限正数且加上调制深度后不超过缓冲上限",
            Self::InvalidFeedback => "反馈系数必须为有限值且绝对值不超过上限",
            Self::InvalidMix => "干湿比必须为有限值且处于零到一之间",
            Self::InvalidCutoffHz => "抗混叠低通截止频率必须大于下限且低于奈奎斯特上限",
            Self::InvalidPhaseOffset => "双相相位偏移必须为有限值且处于零到一之间",
            Self::InvalidStereoWidth => "立体声宽度必须为有限值且处于零到二之间",
            Self::InvalidDrive => "模拟饱和驱动量必须为有限非负数且不超过上限",
            Self::BufferLengthMismatch => "输入与输出通道缓冲区长度必须一致且大于零",
        }
    }
}

impl fmt::Display for ChorusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for ChorusError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BbdChorusParams {
    pub sample_rate_hz: f32,
    pub rate_hz: f32,
    pub depth_ms: f32,
    pub base_delay_ms: f32,
    pub phase_offset: f32,
    pub feedback: f32,
    pub mix: f32,
    pub cutoff_hz: f32,
    pub stereo_width: f32,
    pub drive: f32,
    pub interp_mode: DelayInterpMode,
    pub bypass: bool,
}

impl Default for BbdChorusParams {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            rate_hz: 0.65,
            depth_ms: 2.2,
            base_delay_ms: 7.5,
            phase_offset: 0.25,
            feedback: 0.15,
            mix: 0.5,
            cutoff_hz: 5_500.0,
            stereo_width: 1.0,
            drive: 0.2,
            interp_mode: DelayInterpMode::Allpass,
            bypass: false,
        }
    }
}

impl BbdChorusParams {
    pub fn validate(&self) -> Result<(), ChorusError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ChorusError::InvalidSampleRate);
        }
        if !self.rate_hz.is_finite() || self.rate_hz < 0.0 || self.rate_hz > MAX_RATE_HZ {
            return Err(ChorusError::InvalidRateHz);
        }
        if !self.depth_ms.is_finite() || self.depth_ms < 0.0 || self.depth_ms > MAX_DEPTH_MS {
            return Err(ChorusError::InvalidDepthMs);
        }
        let max_total_samples = (self.base_delay_ms + self.depth_ms) * self.sample_rate_hz * 0.001;
        let buffer_limit = (MAX_DELAY_SAMPLES as f32) - BUFFER_HEADROOM_SAMPLES;
        if !self.base_delay_ms.is_finite()
            || self.base_delay_ms < MIN_BASE_DELAY_MS
            || self.base_delay_ms > MAX_BASE_DELAY_MS
            || !max_total_samples.is_finite()
            || max_total_samples >= buffer_limit
        {
            return Err(ChorusError::InvalidBaseDelayMs);
        }
        if !self.feedback.is_finite() || self.feedback.abs() > MAX_FEEDBACK_ABS {
            return Err(ChorusError::InvalidFeedback);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(ChorusError::InvalidMix);
        }
        let max_cutoff = self.sample_rate_hz * 0.45;
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz > max_cutoff
        {
            return Err(ChorusError::InvalidCutoffHz);
        }
        if !self.phase_offset.is_finite() || self.phase_offset < 0.0 || self.phase_offset > 1.0 {
            return Err(ChorusError::InvalidPhaseOffset);
        }
        if !self.stereo_width.is_finite()
            || self.stereo_width < 0.0
            || self.stereo_width > MAX_WIDTH
        {
            return Err(ChorusError::InvalidStereoWidth);
        }
        if !self.drive.is_finite() || self.drive < 0.0 || self.drive > MAX_DRIVE {
            return Err(ChorusError::InvalidDrive);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
struct DualPhaseTriLfo {
    phase: f32,
}

impl DualPhaseTriLfo {
    fn new() -> Self {
        Self { phase: 0.0 }
    }

    fn reset(&mut self) {
        self.phase = 0.0;
    }

    fn wrap_unit(p: f32) -> f32 {
        let mut out = p - (p as i32) as f32;
        if out < 0.0 {
            out += 1.0;
        }
        if out >= 1.0 {
            out -= 1.0;
        }
        out
    }

    fn tri_wave(p: f32) -> f32 {
        let w = Self::wrap_unit(p);
        if w < 0.25 {
            4.0 * w
        } else if w < 0.75 {
            2.0 - 4.0 * w
        } else {
            4.0 * w - 4.0
        }
    }

    fn tick_pair(&mut self, inc: f32, phase_offset: f32) -> (f32, f32) {
        let left = Self::tri_wave(self.phase);
        let right = Self::tri_wave(self.phase + phase_offset);
        self.phase = Self::wrap_unit(self.phase + inc);
        (left, right)
    }
}

#[derive(Clone, Copy, Debug)]
struct AntiAliasLowpass {
    coeff: f32,
    z1: f32,
    z2: f32,
}

impl AntiAliasLowpass {
    fn new(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let mut filter = Self {
            coeff: 0.5,
            z1: 0.0,
            z2: 0.0,
        };
        filter.update_coeff(cutoff_hz, sample_rate_hz);
        filter
    }

    fn update_coeff(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        let norm = (PI * cutoff_hz / sample_rate_hz).clamp(0.0005, 1.42);
        let n2 = norm * norm;
        let tan_approx = norm * (15.0 - n2) / (15.0 - 6.0 * n2);
        let g = tan_approx / (1.0 + tan_approx);
        self.coeff = g.clamp(0.0005, 0.99);
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let mut y1 = self.z1 + self.coeff * (input - self.z1);
        if y1.abs() < DENORMAL_FLOOR {
            y1 = 0.0;
        }
        self.z1 = y1;
        let mut y2 = self.z2 + self.coeff * (y1 - self.z2);
        if y2.abs() < DENORMAL_FLOOR {
            y2 = 0.0;
        }
        self.z2 = y2;
        y2
    }
}

#[derive(Clone, Copy, Debug)]
struct BbdDelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
    allpass_x_prev: f32,
    allpass_y_prev: f32,
}

impl BbdDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
            allpass_x_prev: 0.0,
            allpass_y_prev: 0.0,
        }
    }

    fn reset(&mut self) {
        for slot in self.buffer.iter_mut() {
            *slot = 0.0;
        }
        self.write_pos = 0;
        self.allpass_x_prev = 0.0;
        self.allpass_y_prev = 0.0;
    }

    fn write(&mut self, sample: f32) {
        let clean = if sample.is_finite() && sample.abs() >= DENORMAL_FLOOR {
            sample
        } else {
            0.0
        };
        self.buffer[self.write_pos] = clean;
        self.write_pos = (self.write_pos + 1) & DELAY_MASK;
    }

    fn read_at_offset(&self, offset: usize) -> f32 {
        let idx = self.write_pos.wrapping_sub(offset) & DELAY_MASK;
        self.buffer[idx]
    }

    fn read(&mut self, delay_samples: f32, mode: DelayInterpMode) -> f32 {
        let max_delay = (MAX_DELAY_SAMPLES as f32) - 4.0;
        let clamped = delay_samples.clamp(1.0, max_delay);
        let int_delay = clamped as usize;
        let frac = (clamped - (int_delay as f32)).clamp(0.0, 0.999_99);
        let s0 = self.read_at_offset(int_delay);
        let s1 = self.read_at_offset(int_delay + 1);
        match mode {
            DelayInterpMode::Linear => s0 + frac * (s1 - s0),
            DelayInterpMode::Allpass => {
                let coeff = (1.0 - frac) / (1.0 + frac);
                let mut y = coeff * (s0 - self.allpass_y_prev) + self.allpass_x_prev;
                if !y.is_finite() || y.abs() < DENORMAL_FLOOR {
                    y = 0.0;
                }
                self.allpass_x_prev = s0;
                self.allpass_y_prev = y;
                y
            }
        }
    }
}

fn sanitize_sample(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

fn bbd_saturate(x: f32, drive: f32) -> f32 {
    if drive <= 0.0 {
        return x;
    }
    let gain = 1.0 + drive;
    let driven = x * gain;
    let shaped = if driven > 3.0 {
        1.0
    } else if driven < -3.0 {
        -1.0
    } else {
        let d2 = driven * driven;
        driven * (27.0 + d2) / (27.0 + 9.0 * d2)
    };
    let norm = 1.0 / (gain.clamp(1.0, 5.0));
    let dry_norm = 0.25 * driven * norm;
    let blended = 0.85 * shaped + 0.15 * dry_norm;
    blended.clamp(-1.0, 1.0)
}

#[derive(Clone, Copy, Debug)]
pub struct BbdChorusProcessor {
    params: BbdChorusParams,
    lfo: DualPhaseTriLfo,
    delay_l: BbdDelayLine,
    delay_r: BbdDelayLine,
    pre_lpf_l: AntiAliasLowpass,
    pre_lpf_r: AntiAliasLowpass,
    post_lpf_l: AntiAliasLowpass,
    post_lpf_r: AntiAliasLowpass,
    fb_l: f32,
    fb_r: f32,
}

impl BbdChorusProcessor {
    pub fn new(params: BbdChorusParams) -> Result<Self, ChorusError> {
        params.validate()?;
        Ok(Self {
            params,
            lfo: DualPhaseTriLfo::new(),
            delay_l: BbdDelayLine::new(),
            delay_r: BbdDelayLine::new(),
            pre_lpf_l: AntiAliasLowpass::new(params.cutoff_hz, params.sample_rate_hz),
            pre_lpf_r: AntiAliasLowpass::new(params.cutoff_hz, params.sample_rate_hz),
            post_lpf_l: AntiAliasLowpass::new(params.cutoff_hz, params.sample_rate_hz),
            post_lpf_r: AntiAliasLowpass::new(params.cutoff_hz, params.sample_rate_hz),
            fb_l: 0.0,
            fb_r: 0.0,
        })
    }

    pub fn params(&self) -> BbdChorusParams {
        self.params
    }

    pub fn set_params(&mut self, params: BbdChorusParams) -> Result<(), ChorusError> {
        params.validate()?;
        self.params = params;
        self.pre_lpf_l
            .update_coeff(params.cutoff_hz, params.sample_rate_hz);
        self.pre_lpf_r
            .update_coeff(params.cutoff_hz, params.sample_rate_hz);
        self.post_lpf_l
            .update_coeff(params.cutoff_hz, params.sample_rate_hz);
        self.post_lpf_r
            .update_coeff(params.cutoff_hz, params.sample_rate_hz);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.lfo.reset();
        self.delay_l.reset();
        self.delay_r.reset();
        self.pre_lpf_l.reset();
        self.pre_lpf_r.reset();
        self.post_lpf_l.reset();
        self.post_lpf_r.reset();
        self.fb_l = 0.0;
        self.fb_r = 0.0;
    }

    pub fn estimated_latency_samples(&self) -> f32 {
        self.params.base_delay_ms * self.params.sample_rate_hz * 0.001
    }

    pub fn current_lfo_phase(&self) -> f32 {
        self.lfo.phase
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);
        if self.params.bypass {
            return (dry_l, dry_r);
        }

        let inc = self.params.rate_hz / self.params.sample_rate_hz;
        let (lfo_l, lfo_r) = self.lfo.tick_pair(inc, self.params.phase_offset);
        let ms_to_samples = self.params.sample_rate_hz * 0.001;
        let delay_samples_l =
            (self.params.base_delay_ms + lfo_l * self.params.depth_ms) * ms_to_samples;
        let delay_samples_r =
            (self.params.base_delay_ms + lfo_r * self.params.depth_ms) * ms_to_samples;

        let raw_wet_l = self.delay_l.read(delay_samples_l, self.params.interp_mode);
        let raw_wet_r = self.delay_r.read(delay_samples_r, self.params.interp_mode);

        let filt_wet_l = self.post_lpf_l.process(raw_wet_l);
        let filt_wet_r = self.post_lpf_r.process(raw_wet_r);

        let mid = 0.5 * (filt_wet_l + filt_wet_r);
        let side = 0.5 * (filt_wet_l - filt_wet_r) * self.params.stereo_width;
        let wet_l = mid + side;
        let wet_r = mid - side;

        let write_in_l = bbd_saturate(dry_l + self.params.feedback * self.fb_l, self.params.drive);
        let write_in_r = bbd_saturate(dry_r + self.params.feedback * self.fb_r, self.params.drive);
        let aa_in_l = self.pre_lpf_l.process(write_in_l);
        let aa_in_r = self.pre_lpf_r.process(write_in_r);

        self.delay_l.write(aa_in_l);
        self.delay_r.write(aa_in_r);

        self.fb_l = filt_wet_l;
        self.fb_r = filt_wet_r;

        let wet_gain = self.params.mix;
        let dry_gain = 1.0 - wet_gain;
        (
            sanitize_sample(dry_l * dry_gain + wet_l * wet_gain),
            sanitize_sample(dry_r * dry_gain + wet_r * wet_gain),
        )
    }

    pub fn process_buffer(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), ChorusError> {
        let len = in_l.len();
        if len == 0 || in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(ChorusError::BufferLengthMismatch);
        }
        for i in 0..len {
            let (ol, or) = self.process_sample(in_l[i], in_r[i]);
            out_l[i] = ol;
            out_r[i] = or;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
