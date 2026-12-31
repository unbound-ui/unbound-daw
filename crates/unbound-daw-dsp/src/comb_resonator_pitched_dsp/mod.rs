#[cfg(test)]
mod tests;

const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384000.0;
const MIN_PITCH_HZ: f32 = 20.0;
const MAX_PITCH_HZ: f32 = 12000.0;
const MIN_MIDI_NOTE: f32 = 0.0;
const MAX_MIDI_NOTE: f32 = 127.0;
const MAX_FEEDBACK_ABS: f32 = 0.995;
const MAX_DRIVE: f32 = 4.0;
const MAX_OUTPUT_GAIN: f32 = 4.0;
const MIN_DECAY_MS: f32 = 1.0;
const MAX_DECAY_MS: f32 = 30000.0;
const MIN_SMOOTHING_MS: f32 = 0.0;
const MAX_SMOOTHING_MS: f32 = 500.0;
const MIN_DELAY_SAMPLES: f32 = 2.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const DC_BLOCK_COEFF: f32 = 0.995;
const LOG2_10: f32 = 3.321928;
const LN_2: f32 = 0.6931472;
const A4_HZ: f32 = 440.0;
const A4_MIDI: f32 = 69.0;
const MAX_STEREO_DETUNE_CENTS: f32 = 50.0;
const DEFAULT_DELAY_CAPACITY: usize = 4096;

pub type DefaultPitchedCombResonator = PitchedCombResonator<DEFAULT_DELAY_CAPACITY>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombResonatorError {
    InvalidSampleRate,
    InvalidPitchHz,
    InvalidMidiNote,
    InvalidFeedback,
    InvalidDamping,
    InvalidMix,
    InvalidDrive,
    InvalidStereoSpread,
    InvalidOutputGain,
    InvalidDecayMs,
    InvalidSmoothingMs,
    DelayOutOfRange,
    BufferLengthMismatch,
}

impl CombResonatorError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为有限数值且位于 8000 至 384000 赫兹之间",
            Self::InvalidPitchHz => "基频无效，必须为有限数值且位于 20 至 12000 赫兹之间",
            Self::InvalidMidiNote => "音符编号无效，必须为有限数值且位于 0 至 127 之间",
            Self::InvalidFeedback => "反馈系数无效，必须为有限数值且位于 -0.995 至 0.995 之间",
            Self::InvalidDamping => "阻尼系数无效，必须为有限数值且位于 0 至 1 之间",
            Self::InvalidMix => "干湿比无效，必须为有限数值且位于 0 至 1 之间",
            Self::InvalidDrive => "反馈激励无效，必须为有限数值且位于 0 至 4 之间",
            Self::InvalidStereoSpread => "立体声展宽无效，必须为有限数值且位于 -1 至 1 之间",
            Self::InvalidOutputGain => "输出增益无效，必须为有限数值且位于 0 至 4 之间",
            Self::InvalidDecayMs => "衰减时间无效，必须为有限数值且位于 1 至 30000 毫秒之间",
            Self::InvalidSmoothingMs => "平滑时间无效，必须为有限数值且位于 0 至 500 毫秒之间",
            Self::DelayOutOfRange => "目标延迟长度超出零堆分配缓冲区容量范围",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
        }
    }
}

impl core::fmt::Display for CombResonatorError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CombPolarity {
    #[default]
    Positive,
    Negative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CombInterpolation {
    Linear,
    #[default]
    CubicHermite,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CombResonatorParams {
    pub pitch_hz: f32,
    pub feedback: f32,
    pub damping: f32,
    pub polarity: CombPolarity,
    pub interpolation: CombInterpolation,
    pub drive: f32,
    pub mix: f32,
    pub stereo_spread: f32,
    pub output_gain: f32,
    pub pitch_smoothing_ms: f32,
}

impl Default for CombResonatorParams {
    fn default() -> Self {
        Self {
            pitch_hz: 220.0,
            feedback: 0.72,
            damping: 0.35,
            polarity: CombPolarity::Positive,
            interpolation: CombInterpolation::CubicHermite,
            drive: 0.0,
            mix: 0.5,
            stereo_spread: 0.0,
            output_gain: 1.0,
            pitch_smoothing_ms: 5.0,
        }
    }
}

impl CombResonatorParams {
    pub fn validate(&self) -> Result<(), CombResonatorError> {
        validate_pitch_hz(self.pitch_hz)?;
        if !self.feedback.is_finite() || self.feedback.abs() > MAX_FEEDBACK_ABS {
            return Err(CombResonatorError::InvalidFeedback);
        }
        if !self.damping.is_finite() || !(0.0..=1.0).contains(&self.damping) {
            return Err(CombResonatorError::InvalidDamping);
        }
        if !self.mix.is_finite() || !(0.0..=1.0).contains(&self.mix) {
            return Err(CombResonatorError::InvalidMix);
        }
        if !self.drive.is_finite() || !(0.0..=MAX_DRIVE).contains(&self.drive) {
            return Err(CombResonatorError::InvalidDrive);
        }
        if !self.stereo_spread.is_finite() || !(-1.0..=1.0).contains(&self.stereo_spread) {
            return Err(CombResonatorError::InvalidStereoSpread);
        }
        if !self.output_gain.is_finite() || !(0.0..=MAX_OUTPUT_GAIN).contains(&self.output_gain) {
            return Err(CombResonatorError::InvalidOutputGain);
        }
        if !self.pitch_smoothing_ms.is_finite()
            || !(MIN_SMOOTHING_MS..=MAX_SMOOTHING_MS).contains(&self.pitch_smoothing_ms)
        {
            return Err(CombResonatorError::InvalidSmoothingMs);
        }
        Ok(())
    }

    pub fn with_midi_note(mut self, midi_note: f32) -> Result<Self, CombResonatorError> {
        self.pitch_hz = midi_note_to_hz(midi_note)?;
        Ok(self)
    }
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), CombResonatorError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(CombResonatorError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_pitch_hz(pitch_hz: f32) -> Result<(), CombResonatorError> {
    if !pitch_hz.is_finite() || !(MIN_PITCH_HZ..=MAX_PITCH_HZ).contains(&pitch_hz) {
        return Err(CombResonatorError::InvalidPitchHz);
    }
    Ok(())
}

fn flush_denormal(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn floor_f32(x: f32) -> f32 {
    let i = x as i32;
    let f = i as f32;
    if f > x { f - 1.0 } else { f }
}

fn exp2_f32(x: f32) -> f32 {
    let clamped = x.clamp(-120.0, 120.0);
    let k = floor_f32(clamped);
    let frac = clamped - k;
    let z = frac * LN_2;
    let z2 = z * z;
    let z3 = z2 * z;
    let z4 = z3 * z;
    let z5 = z4 * z;
    let poly = 1.0 + z + z2 * 0.5 + z3 * (1.0 / 6.0) + z4 * (1.0 / 24.0) + z5 * (1.0 / 120.0);
    let ki = k as i32;
    let exp_bits = ((ki + 127).clamp(1, 254) as u32) << 23;
    let scale = f32::from_bits(exp_bits);
    scale * poly
}

fn tanh_approx_f32(x: f32) -> f32 {
    let c = x.clamp(-3.0, 3.0);
    let c2 = c * c;
    c * (27.0 + c2) / (27.0 + 9.0 * c2)
}

pub fn midi_note_to_hz(midi_note: f32) -> Result<f32, CombResonatorError> {
    if !midi_note.is_finite() || !(MIN_MIDI_NOTE..=MAX_MIDI_NOTE).contains(&midi_note) {
        return Err(CombResonatorError::InvalidMidiNote);
    }
    let hz = A4_HZ * exp2_f32((midi_note - A4_MIDI) / 12.0);
    Ok(hz.clamp(MIN_PITCH_HZ, MAX_PITCH_HZ))
}

pub fn estimate_fundamental_delay_samples(
    sample_rate_hz: f32,
    pitch_hz: f32,
) -> Result<f32, CombResonatorError> {
    validate_sample_rate(sample_rate_hz)?;
    validate_pitch_hz(pitch_hz)?;
    let delay = sample_rate_hz / pitch_hz;
    if !delay.is_finite() || delay < MIN_DELAY_SAMPLES {
        return Err(CombResonatorError::DelayOutOfRange);
    }
    Ok(delay)
}

pub fn rt60_ms_to_feedback(
    delay_samples: f32,
    sample_rate_hz: f32,
    rt60_ms: f32,
) -> Result<f32, CombResonatorError> {
    validate_sample_rate(sample_rate_hz)?;
    if !delay_samples.is_finite() || delay_samples < MIN_DELAY_SAMPLES {
        return Err(CombResonatorError::DelayOutOfRange);
    }
    if !rt60_ms.is_finite() || !(MIN_DECAY_MS..=MAX_DECAY_MS).contains(&rt60_ms) {
        return Err(CombResonatorError::InvalidDecayMs);
    }
    let delay_secs = delay_samples / sample_rate_hz;
    let rt60_secs = rt60_ms * 0.001;
    let exponent = -3.0 * LOG2_10 * (delay_secs / rt60_secs);
    let gain = exp2_f32(exponent).clamp(0.0, MAX_FEEDBACK_ABS);
    Ok(gain)
}

#[derive(Debug, Clone)]
pub struct CombResonatorChannel<const MAX_DELAY_SAMPLES: usize> {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
    sample_rate_hz: f32,
    current_delay: f32,
    target_delay: f32,
    smoothing_coeff: f32,
    damp_state: f32,
    dc_prev_in: f32,
    dc_prev_out: f32,
}

impl<const MAX_DELAY_SAMPLES: usize> CombResonatorChannel<MAX_DELAY_SAMPLES> {
    pub fn new(sample_rate_hz: f32) -> Result<Self, CombResonatorError> {
        validate_sample_rate(sample_rate_hz)?;
        if MAX_DELAY_SAMPLES < 8 {
            return Err(CombResonatorError::DelayOutOfRange);
        }
        let max_valid = (MAX_DELAY_SAMPLES - 4) as f32;
        let initial_delay = (sample_rate_hz / 220.0).clamp(MIN_DELAY_SAMPLES, max_valid);
        Ok(Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
            sample_rate_hz,
            current_delay: initial_delay,
            target_delay: initial_delay,
            smoothing_coeff: 0.0,
            damp_state: 0.0,
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
        })
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
        self.damp_state = 0.0;
        self.dc_prev_in = 0.0;
        self.dc_prev_out = 0.0;
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), CombResonatorError> {
        validate_sample_rate(sample_rate_hz)?;
        let ratio = sample_rate_hz / self.sample_rate_hz;
        self.sample_rate_hz = sample_rate_hz;
        let max_valid = (MAX_DELAY_SAMPLES - 4) as f32;
        self.current_delay = (self.current_delay * ratio).clamp(MIN_DELAY_SAMPLES, max_valid);
        self.target_delay = (self.target_delay * ratio).clamp(MIN_DELAY_SAMPLES, max_valid);
        Ok(())
    }

    pub fn set_smoothing_ms(&mut self, smoothing_ms: f32) -> Result<(), CombResonatorError> {
        if !smoothing_ms.is_finite()
            || !(MIN_SMOOTHING_MS..=MAX_SMOOTHING_MS).contains(&smoothing_ms)
        {
            return Err(CombResonatorError::InvalidSmoothingMs);
        }
        if smoothing_ms <= 0.0 {
            self.smoothing_coeff = 0.0;
        } else {
            let tau_samples = smoothing_ms * 0.001 * self.sample_rate_hz;
            self.smoothing_coeff = exp2_f32(-1.0 / (tau_samples * LN_2)).clamp(0.0, 0.9999);
        }
        Ok(())
    }

    pub fn set_target_pitch_hz(&mut self, pitch_hz: f32) -> Result<(), CombResonatorError> {
        let delay = estimate_fundamental_delay_samples(self.sample_rate_hz, pitch_hz)?;
        let max_valid = (MAX_DELAY_SAMPLES - 4) as f32;
        if delay > max_valid {
            return Err(CombResonatorError::DelayOutOfRange);
        }
        self.target_delay = delay;
        Ok(())
    }

    pub fn set_delay_samples_immediate(&mut self, delay: f32) -> Result<(), CombResonatorError> {
        let max_valid = (MAX_DELAY_SAMPLES - 4) as f32;
        if !delay.is_finite() || delay < MIN_DELAY_SAMPLES || delay > max_valid {
            return Err(CombResonatorError::DelayOutOfRange);
        }
        self.current_delay = delay;
        self.target_delay = delay;
        Ok(())
    }

    pub fn current_delay_samples(&self) -> f32 {
        self.current_delay
    }

    pub fn target_delay_samples(&self) -> f32 {
        self.target_delay
    }

    fn read_at(&self, index: usize) -> f32 {
        self.buffer[index % MAX_DELAY_SAMPLES]
    }

    fn read_interpolated(&self, delay_samples: f32, mode: CombInterpolation) -> f32 {
        let max_valid = (MAX_DELAY_SAMPLES - 4) as f32;
        let clamped_delay = delay_samples.clamp(MIN_DELAY_SAMPLES, max_valid);
        let int_delay = floor_f32(clamped_delay) as usize;
        let frac = clamped_delay - int_delay as f32;
        let base_idx = (self.write_pos + MAX_DELAY_SAMPLES - int_delay) % MAX_DELAY_SAMPLES;

        match mode {
            CombInterpolation::Linear => {
                let s0 = self.read_at(base_idx);
                let s1 = self.read_at(base_idx + MAX_DELAY_SAMPLES - 1);
                s0 + (s1 - s0) * frac
            }
            CombInterpolation::CubicHermite => {
                let ym1 = self.read_at(base_idx + 1);
                let y0 = self.read_at(base_idx);
                let y1 = self.read_at(base_idx + MAX_DELAY_SAMPLES - 1);
                let y2 = self.read_at(base_idx + MAX_DELAY_SAMPLES - 2);
                let c0 = y0;
                let c1 = 0.5 * (y1 - ym1);
                let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
                let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
                ((c3 * frac + c2) * frac + c1) * frac + c0
            }
        }
    }

    pub fn process_sample(
        &mut self,
        input: f32,
        feedback: f32,
        damping: f32,
        polarity: CombPolarity,
        interpolation: CombInterpolation,
        drive: f32,
    ) -> f32 {
        let clean_in = flush_denormal(input);
        let fb_abs = feedback.clamp(-MAX_FEEDBACK_ABS, MAX_FEEDBACK_ABS);
        let damp = damping.clamp(0.0, 1.0);
        let drv = drive.clamp(0.0, MAX_DRIVE);

        self.current_delay = self.smoothing_coeff * self.current_delay
            + (1.0 - self.smoothing_coeff) * self.target_delay;

        let delayed = flush_denormal(self.read_interpolated(self.current_delay, interpolation));
        let damped = flush_denormal((1.0 - damp) * delayed + damp * self.damp_state);
        self.damp_state = damped;

        let polarity_sign = match polarity {
            CombPolarity::Positive => 1.0,
            CombPolarity::Negative => -1.0,
        };
        let shaped = if drv > 0.0 {
            let norm = tanh_approx_f32(1.0 + drv);
            tanh_approx_f32(damped * (1.0 + drv)) / norm.max(0.001)
        } else {
            damped
        };
        let raw_fb = clean_in + shaped * fb_abs * polarity_sign;
        let dc_out = flush_denormal(raw_fb - self.dc_prev_in + DC_BLOCK_COEFF * self.dc_prev_out);
        self.dc_prev_in = raw_fb;
        self.dc_prev_out = dc_out;

        self.buffer[self.write_pos] = dc_out.clamp(-8.0, 8.0);
        self.write_pos = (self.write_pos + 1) % MAX_DELAY_SAMPLES;

        delayed
    }
}

#[derive(Debug, Clone)]
pub struct PitchedCombResonator<const MAX_DELAY_SAMPLES: usize> {
    left: CombResonatorChannel<MAX_DELAY_SAMPLES>,
    right: CombResonatorChannel<MAX_DELAY_SAMPLES>,
    sample_rate_hz: f32,
    params: CombResonatorParams,
}

impl<const MAX_DELAY_SAMPLES: usize> PitchedCombResonator<MAX_DELAY_SAMPLES> {
    pub fn new(
        sample_rate_hz: f32,
        params: CombResonatorParams,
    ) -> Result<Self, CombResonatorError> {
        validate_sample_rate(sample_rate_hz)?;
        params.validate()?;
        let mut instance = Self {
            left: CombResonatorChannel::new(sample_rate_hz)?,
            right: CombResonatorChannel::new(sample_rate_hz)?,
            sample_rate_hz,
            params,
        };
        instance.apply_params_immediate(params)?;
        Ok(instance)
    }

    fn stereo_pitches(&self, params: CombResonatorParams) -> (f32, f32) {
        let cents = params.stereo_spread * MAX_STEREO_DETUNE_CENTS;
        let ratio = exp2_f32(cents / 1200.0);
        let left_hz = (params.pitch_hz / ratio).clamp(MIN_PITCH_HZ, MAX_PITCH_HZ);
        let right_hz = (params.pitch_hz * ratio).clamp(MIN_PITCH_HZ, MAX_PITCH_HZ);
        (left_hz, right_hz)
    }

    fn apply_params_immediate(
        &mut self,
        params: CombResonatorParams,
    ) -> Result<(), CombResonatorError> {
        let (left_hz, right_hz) = self.stereo_pitches(params);
        let left_delay = estimate_fundamental_delay_samples(self.sample_rate_hz, left_hz)?;
        let right_delay = estimate_fundamental_delay_samples(self.sample_rate_hz, right_hz)?;
        self.left.set_smoothing_ms(params.pitch_smoothing_ms)?;
        self.right.set_smoothing_ms(params.pitch_smoothing_ms)?;
        self.left.set_delay_samples_immediate(left_delay)?;
        self.right.set_delay_samples_immediate(right_delay)?;
        self.params = params;
        Ok(())
    }

    pub fn params(&self) -> CombResonatorParams {
        self.params
    }

    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn set_params(&mut self, params: CombResonatorParams) -> Result<(), CombResonatorError> {
        params.validate()?;
        let (left_hz, right_hz) = self.stereo_pitches(params);
        self.left.set_smoothing_ms(params.pitch_smoothing_ms)?;
        self.right.set_smoothing_ms(params.pitch_smoothing_ms)?;
        self.left.set_target_pitch_hz(left_hz)?;
        self.right.set_target_pitch_hz(right_hz)?;
        self.params = params;
        Ok(())
    }

    pub fn set_pitch_hz(&mut self, pitch_hz: f32) -> Result<(), CombResonatorError> {
        let mut next = self.params;
        next.pitch_hz = pitch_hz;
        self.set_params(next)
    }

    pub fn set_midi_note(&mut self, midi_note: f32) -> Result<(), CombResonatorError> {
        let pitch_hz = midi_note_to_hz(midi_note)?;
        self.set_pitch_hz(pitch_hz)
    }

    pub fn set_decay_ms(&mut self, decay_ms: f32) -> Result<(), CombResonatorError> {
        let delay = estimate_fundamental_delay_samples(self.sample_rate_hz, self.params.pitch_hz)?;
        let fb = rt60_ms_to_feedback(delay, self.sample_rate_hz, decay_ms)?;
        let mut next = self.params;
        next.feedback = fb;
        self.set_params(next)
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), CombResonatorError> {
        validate_sample_rate(sample_rate_hz)?;
        let (left_hz, right_hz) = self.stereo_pitches(self.params);
        let max_valid = (MAX_DELAY_SAMPLES - 4) as f32;
        let left_delay = estimate_fundamental_delay_samples(sample_rate_hz, left_hz)?;
        let right_delay = estimate_fundamental_delay_samples(sample_rate_hz, right_hz)?;
        if left_delay > max_valid || right_delay > max_valid {
            return Err(CombResonatorError::DelayOutOfRange);
        }
        self.sample_rate_hz = sample_rate_hz;
        self.left.set_sample_rate(sample_rate_hz)?;
        self.right.set_sample_rate(sample_rate_hz)?;
        self.left.set_smoothing_ms(self.params.pitch_smoothing_ms)?;
        self.right
            .set_smoothing_ms(self.params.pitch_smoothing_ms)?;
        self.left.set_target_pitch_hz(left_hz)?;
        self.right.set_target_pitch_hz(right_hz)?;
        Ok(())
    }

    pub fn process_frame(&mut self, in_left: f32, in_right: f32) -> (f32, f32) {
        let dry_l = flush_denormal(in_left);
        let dry_r = flush_denormal(in_right);
        let wet_l = self.left.process_sample(
            dry_l,
            self.params.feedback,
            self.params.damping,
            self.params.polarity,
            self.params.interpolation,
            self.params.drive,
        );
        let wet_r = self.right.process_sample(
            dry_r,
            self.params.feedback,
            self.params.damping,
            self.params.polarity,
            self.params.interpolation,
            self.params.drive,
        );
        let mix = self.params.mix;
        let gain = self.params.output_gain;
        let out_l = flush_denormal((dry_l * (1.0 - mix) + wet_l * mix) * gain);
        let out_r = flush_denormal((dry_r * (1.0 - mix) + wet_r * mix) * gain);
        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), CombResonatorError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(CombResonatorError::BufferLengthMismatch);
        }
        for i in 0..len {
            let (l, r) = self.process_frame(in_left[i], in_right[i]);
            out_left[i] = l;
            out_right[i] = r;
        }
        Ok(())
    }

    pub fn process_block_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), CombResonatorError> {
        let len = left.len();
        if right.len() != len {
            return Err(CombResonatorError::BufferLengthMismatch);
        }
        for i in 0..len {
            let (l, r) = self.process_frame(left[i], right[i]);
            left[i] = l;
            right[i] = r;
        }
        Ok(())
    }

    pub fn process_mono_in_place(&mut self, samples: &mut [f32]) {
        let mix = self.params.mix;
        let gain = self.params.output_gain;
        for sample in samples.iter_mut() {
            let dry = flush_denormal(*sample);
            let wet = self.left.process_sample(
                dry,
                self.params.feedback,
                self.params.damping,
                self.params.polarity,
                self.params.interpolation,
                self.params.drive,
            );
            *sample = flush_denormal((dry * (1.0 - mix) + wet * mix) * gain);
        }
    }
}
