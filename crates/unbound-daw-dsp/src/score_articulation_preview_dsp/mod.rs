use core::error::Error;
use core::fmt;

pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const SUBNORMAL_FLUSH_THRESHOLD: f32 = f32::MIN_POSITIVE;
pub const MAX_ARTICULATION_GAIN: f32 = 2.0;

const NORMAL_ATTACK_SECONDS: f32 = 0.004;
const NORMAL_RELEASE_SECONDS: f32 = 0.012;
const STACCATO_ATTACK_SECONDS: f32 = 0.002;
const STACCATO_RELEASE_SECONDS: f32 = 0.008;
const STACCATO_RATIO: f32 = 0.5;
const LEGATO_ATTACK_SECONDS: f32 = 0.008;
const LEGATO_RELEASE_SECONDS: f32 = 0.014;
const LEGATO_FLOOR_GAIN: f32 = 0.88;
const ACCENT_ATTACK_SECONDS: f32 = 0.0015;
const ACCENT_DECAY_SECONDS: f32 = 0.025;
const ACCENT_BOOST_GAIN: f32 = 1.38;
const SLUR_SMOOTH_SECONDS: f32 = 0.006;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScoreArticulationError {
    InvalidSampleRate,
    InvalidBufferLength,
    InvalidRampDuration,
    InvalidEventDuration,
}

impl fmt::Display for ScoreArticulationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 至 384000 Hz 之间",
            Self::InvalidBufferLength => "音频输入与输出缓冲长度不一致",
            Self::InvalidRampDuration => "力度渐强渐弱斜坡时长必须大于零",
            Self::InvalidEventDuration => "奏法包络音符时长必须大于零",
        };
        f.write_str(message)
    }
}

impl Error for ScoreArticulationError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DynamicMarking {
    Pianissimo,
    Piano,
    MezzoPiano,
    MezzoForte,
    Forte,
    Fortissimo,
}

impl DynamicMarking {
    pub const fn gain(self) -> f32 {
        match self {
            Self::Pianissimo => 0.125,
            Self::Piano => 0.25,
            Self::MezzoPiano => 0.40,
            Self::MezzoForte => 0.58,
            Self::Forte => 0.78,
            Self::Fortissimo => 1.0,
        }
    }

    pub const fn db_approx(self) -> f32 {
        match self {
            Self::Pianissimo => -18.0,
            Self::Piano => -12.0,
            Self::MezzoPiano => -8.0,
            Self::MezzoForte => -4.7,
            Self::Forte => -2.2,
            Self::Fortissimo => 0.0,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Pianissimo => "pp",
            Self::Piano => "p",
            Self::MezzoPiano => "mp",
            Self::MezzoForte => "mf",
            Self::Forte => "f",
            Self::Fortissimo => "ff",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RampShape {
    Linear,
    ExponentialSmooth,
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DynamicRampCommand {
    pub start_marking: DynamicMarking,
    pub target_marking: DynamicMarking,
    pub duration_samples: u64,
    pub shape: RampShape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArticulationKind {
    Normal,
    Staccato,
    Legato,
    Accent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArticulationEvent {
    pub kind: ArticulationKind,
    pub start_sample: u64,
    pub duration_samples: u64,
    pub slur_from_previous: bool,
    pub slur_to_next: bool,
    pub tied_continuation: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArticulationBlockStats {
    pub sample_position: u64,
    pub current_dynamic_gain: f32,
    pub current_envelope_gain: f32,
    pub peak_abs: f32,
    pub sanitized_count: u64,
    pub subnormal_flushed_count: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct ScoreArticulationPreviewEngine {
    sample_rate_hz: f32,
    sample_position: u64,
    dynamic_start_gain: f32,
    dynamic_target_gain: f32,
    dynamic_current_gain: f32,
    dynamic_ramp_elapsed: u64,
    dynamic_ramp_duration: u64,
    dynamic_ramp_shape: RampShape,
    current_envelope_gain: f32,
    slur_smoothing_coeff: f32,
    normal_attack_samples: f32,
    normal_release_samples: f32,
    staccato_attack_samples: f32,
    staccato_release_samples: f32,
    legato_attack_samples: f32,
    legato_release_samples: f32,
    accent_attack_samples: f32,
    accent_decay_samples: f32,
    prev_note_slurred_out: bool,
}

impl ScoreArticulationPreviewEngine {
    pub fn new(
        sample_rate_hz: f32,
        initial_dynamic: DynamicMarking,
    ) -> Result<Self, ScoreArticulationError> {
        if !sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
        {
            return Err(ScoreArticulationError::InvalidSampleRate);
        }
        let initial_gain = initial_dynamic.gain();
        let slur_tau_samples = (sample_rate_hz * SLUR_SMOOTH_SECONDS).max(1.0);
        let slur_smoothing_coeff = (-1.0_f32 / slur_tau_samples).exp().clamp(0.0, 0.999_9);

        Ok(Self {
            sample_rate_hz,
            sample_position: 0,
            dynamic_start_gain: initial_gain,
            dynamic_target_gain: initial_gain,
            dynamic_current_gain: initial_gain,
            dynamic_ramp_elapsed: 0,
            dynamic_ramp_duration: 0,
            dynamic_ramp_shape: RampShape::Linear,
            current_envelope_gain: 0.0,
            slur_smoothing_coeff,
            normal_attack_samples: (sample_rate_hz * NORMAL_ATTACK_SECONDS).max(1.0),
            normal_release_samples: (sample_rate_hz * NORMAL_RELEASE_SECONDS).max(1.0),
            staccato_attack_samples: (sample_rate_hz * STACCATO_ATTACK_SECONDS).max(1.0),
            staccato_release_samples: (sample_rate_hz * STACCATO_RELEASE_SECONDS).max(1.0),
            legato_attack_samples: (sample_rate_hz * LEGATO_ATTACK_SECONDS).max(1.0),
            legato_release_samples: (sample_rate_hz * LEGATO_RELEASE_SECONDS).max(1.0),
            accent_attack_samples: (sample_rate_hz * ACCENT_ATTACK_SECONDS).max(1.0),
            accent_decay_samples: (sample_rate_hz * ACCENT_DECAY_SECONDS).max(1.0),
            prev_note_slurred_out: false,
        })
    }

    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    pub fn sample_position(&self) -> u64 {
        self.sample_position
    }

    pub fn current_dynamic_gain(&self) -> f32 {
        self.dynamic_current_gain
    }

    pub fn current_envelope_gain(&self) -> f32 {
        self.current_envelope_gain
    }

    pub fn set_dynamic_immediate(&mut self, marking: DynamicMarking) {
        let gain = marking.gain();
        self.dynamic_start_gain = gain;
        self.dynamic_target_gain = gain;
        self.dynamic_current_gain = gain;
        self.dynamic_ramp_elapsed = 0;
        self.dynamic_ramp_duration = 0;
    }

    pub fn schedule_dynamic_ramp(
        &mut self,
        command: DynamicRampCommand,
    ) -> Result<(), ScoreArticulationError> {
        if command.duration_samples == 0 {
            return Err(ScoreArticulationError::InvalidRampDuration);
        }
        let start_gain = command.start_marking.gain();
        let target_gain = command.target_marking.gain();
        self.dynamic_start_gain = start_gain;
        self.dynamic_target_gain = target_gain;
        self.dynamic_current_gain = start_gain;
        self.dynamic_ramp_elapsed = 0;
        self.dynamic_ramp_duration = command.duration_samples;
        self.dynamic_ramp_shape = command.shape;
        Ok(())
    }

    pub fn reset(&mut self, initial_dynamic: DynamicMarking) {
        self.sample_position = 0;
        self.current_envelope_gain = 0.0;
        self.prev_note_slurred_out = false;
        self.set_dynamic_immediate(initial_dynamic);
    }

    pub fn seek_sample(&mut self, sample_position: u64) {
        self.sample_position = sample_position;
        self.current_envelope_gain = 0.0;
        self.prev_note_slurred_out = false;
    }

    pub fn sanitize_sample(
        sample: f32,
        sanitized_count: &mut u64,
        subnormal_flushed_count: &mut u64,
    ) -> f32 {
        if !sample.is_finite() {
            *sanitized_count = sanitized_count.saturating_add(1);
            return 0.0;
        }
        if sample != 0.0 && sample.abs() < SUBNORMAL_FLUSH_THRESHOLD {
            *subnormal_flushed_count = subnormal_flushed_count.saturating_add(1);
            return 0.0;
        }
        let clamped = sample.clamp(-MAX_ARTICULATION_GAIN, MAX_ARTICULATION_GAIN);
        if clamped != sample {
            *sanitized_count = sanitized_count.saturating_add(1);
        }
        clamped
    }

    pub fn compute_sample_envelope(
        &mut self,
        event: Option<ArticulationEvent>,
        sample_pos: u64,
    ) -> f32 {
        let Some(evt) = event else {
            self.current_envelope_gain = flush_tiny(self.current_envelope_gain * 0.995);
            return self.current_envelope_gain;
        };

        if evt.duration_samples == 0 || sample_pos < evt.start_sample {
            self.current_envelope_gain = 0.0;
            return 0.0;
        }

        let elapsed = sample_pos.saturating_sub(evt.start_sample);
        let raw_target = match evt.kind {
            ArticulationKind::Normal => {
                if elapsed >= evt.duration_samples {
                    0.0
                } else {
                    let remaining = evt.duration_samples.saturating_sub(elapsed);
                    let attack = if evt.tied_continuation {
                        1.0
                    } else {
                        (elapsed as f32 / self.normal_attack_samples).clamp(0.0, 1.0)
                    };
                    let release = if evt.slur_to_next {
                        1.0
                    } else {
                        (remaining as f32 / self.normal_release_samples).clamp(0.0, 1.0)
                    };
                    attack.min(release)
                }
            }
            ArticulationKind::Staccato => {
                let effective =
                    ((evt.duration_samples as f64) * f64::from(STACCATO_RATIO)).max(1.0) as u64;
                if elapsed >= effective {
                    0.0
                } else {
                    let remaining = effective.saturating_sub(elapsed);
                    let attack = (elapsed as f32 / self.staccato_attack_samples).clamp(0.0, 1.0);
                    let release =
                        (remaining as f32 / self.staccato_release_samples).clamp(0.0, 1.0);
                    attack.min(release)
                }
            }
            ArticulationKind::Legato => {
                if elapsed >= evt.duration_samples {
                    if evt.slur_to_next {
                        LEGATO_FLOOR_GAIN
                    } else {
                        0.0
                    }
                } else {
                    let remaining = evt.duration_samples.saturating_sub(elapsed);
                    let connected_in = evt.slur_from_previous
                        || evt.tied_continuation
                        || self.prev_note_slurred_out;
                    let attack = if connected_in {
                        let ramp = (elapsed as f32 / self.legato_attack_samples).clamp(0.0, 1.0);
                        LEGATO_FLOOR_GAIN + (1.0 - LEGATO_FLOOR_GAIN) * ramp
                    } else {
                        (elapsed as f32 / self.legato_attack_samples).clamp(0.0, 1.0)
                    };
                    let release = if evt.slur_to_next {
                        let ramp = (remaining as f32 / self.legato_release_samples).clamp(0.0, 1.0);
                        LEGATO_FLOOR_GAIN + (1.0 - LEGATO_FLOOR_GAIN) * ramp
                    } else {
                        (remaining as f32 / self.legato_release_samples).clamp(0.0, 1.0)
                    };
                    attack.min(release)
                }
            }
            ArticulationKind::Accent => {
                if elapsed >= evt.duration_samples {
                    0.0
                } else {
                    let remaining = evt.duration_samples.saturating_sub(elapsed);
                    let attack = if evt.tied_continuation {
                        1.0
                    } else {
                        (elapsed as f32 / self.accent_attack_samples).clamp(0.0, 1.0)
                    };
                    let decay_t = (elapsed as f32 / self.accent_decay_samples).clamp(0.0, 1.0);
                    let boost = ACCENT_BOOST_GAIN + (1.0 - ACCENT_BOOST_GAIN) * decay_t;
                    let release = if evt.slur_to_next {
                        1.0
                    } else {
                        (remaining as f32 / self.normal_release_samples).clamp(0.0, 1.0)
                    };
                    (attack * boost).min(release * ACCENT_BOOST_GAIN)
                }
            }
        };

        let smoothed = if evt.slur_from_previous || evt.slur_to_next || evt.tied_continuation {
            let coeff = self.slur_smoothing_coeff;
            coeff * self.current_envelope_gain + (1.0 - coeff) * raw_target
        } else {
            raw_target
        };

        self.current_envelope_gain = flush_tiny(smoothed.clamp(0.0, MAX_ARTICULATION_GAIN));
        if elapsed.saturating_add(1) >= evt.duration_samples {
            self.prev_note_slurred_out = evt.slur_to_next;
        }
        self.current_envelope_gain
    }

    pub fn process_mono_no_alloc(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        event: Option<ArticulationEvent>,
    ) -> Result<ArticulationBlockStats, ScoreArticulationError> {
        if input.len() != output.len() {
            return Err(ScoreArticulationError::InvalidBufferLength);
        }
        if let Some(evt) = event
            && evt.duration_samples == 0
        {
            return Err(ScoreArticulationError::InvalidEventDuration);
        }

        let mut peak_abs = 0.0_f32;
        let mut sanitized_count = 0_u64;
        let mut subnormal_flushed_count = 0_u64;

        for (in_sample, out_sample) in input.iter().zip(output.iter_mut()) {
            let dyn_gain = self.advance_dynamic_gain();
            let env_gain = self.compute_sample_envelope(event, self.sample_position);
            let clean_in = Self::sanitize_sample(
                *in_sample,
                &mut sanitized_count,
                &mut subnormal_flushed_count,
            );
            let shaped = clean_in * dyn_gain * env_gain;
            let clean_out =
                Self::sanitize_sample(shaped, &mut sanitized_count, &mut subnormal_flushed_count);
            let abs = clean_out.abs();
            if abs > peak_abs {
                peak_abs = abs;
            }
            *out_sample = clean_out;
            self.sample_position = self.sample_position.saturating_add(1);
        }

        Ok(ArticulationBlockStats {
            sample_position: self.sample_position,
            current_dynamic_gain: self.dynamic_current_gain,
            current_envelope_gain: self.current_envelope_gain,
            peak_abs,
            sanitized_count,
            subnormal_flushed_count,
        })
    }

    pub fn process_stereo_no_alloc(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
        event: Option<ArticulationEvent>,
    ) -> Result<ArticulationBlockStats, ScoreArticulationError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(ScoreArticulationError::InvalidBufferLength);
        }
        if let Some(evt) = event
            && evt.duration_samples == 0
        {
            return Err(ScoreArticulationError::InvalidEventDuration);
        }

        let mut peak_abs = 0.0_f32;
        let mut sanitized_count = 0_u64;
        let mut subnormal_flushed_count = 0_u64;

        for idx in 0..len {
            let dyn_gain = self.advance_dynamic_gain();
            let env_gain = self.compute_sample_envelope(event, self.sample_position);
            let clean_l = Self::sanitize_sample(
                in_left[idx],
                &mut sanitized_count,
                &mut subnormal_flushed_count,
            );
            let clean_r = Self::sanitize_sample(
                in_right[idx],
                &mut sanitized_count,
                &mut subnormal_flushed_count,
            );
            let out_l = Self::sanitize_sample(
                clean_l * dyn_gain * env_gain,
                &mut sanitized_count,
                &mut subnormal_flushed_count,
            );
            let out_r = Self::sanitize_sample(
                clean_r * dyn_gain * env_gain,
                &mut sanitized_count,
                &mut subnormal_flushed_count,
            );
            let abs_l = out_l.abs();
            let abs_r = out_r.abs();
            if abs_l > peak_abs {
                peak_abs = abs_l;
            }
            if abs_r > peak_abs {
                peak_abs = abs_r;
            }
            out_left[idx] = out_l;
            out_right[idx] = out_r;
            self.sample_position = self.sample_position.saturating_add(1);
        }

        Ok(ArticulationBlockStats {
            sample_position: self.sample_position,
            current_dynamic_gain: self.dynamic_current_gain,
            current_envelope_gain: self.current_envelope_gain,
            peak_abs,
            sanitized_count,
            subnormal_flushed_count,
        })
    }

    fn advance_dynamic_gain(&mut self) -> f32 {
        if self.dynamic_ramp_duration == 0 {
            return self.dynamic_current_gain;
        }
        let elapsed = self.dynamic_ramp_elapsed.min(self.dynamic_ramp_duration);
        let t = (elapsed as f64 / self.dynamic_ramp_duration as f64).clamp(0.0, 1.0);
        let curved = match self.dynamic_ramp_shape {
            RampShape::Linear => t,
            RampShape::ExponentialSmooth => {
                let inv = 1.0 - t;
                1.0 - inv * inv
            }
            RampShape::SCurve => t * t * (3.0 - 2.0 * t),
        };
        let start = f64::from(self.dynamic_start_gain);
        let target = f64::from(self.dynamic_target_gain);
        let interpolated = (start + (target - start) * curved) as f32;
        self.dynamic_current_gain = flush_tiny(interpolated.clamp(0.0, MAX_ARTICULATION_GAIN));

        if self.dynamic_ramp_elapsed >= self.dynamic_ramp_duration {
            self.dynamic_ramp_duration = 0;
            self.dynamic_current_gain = self.dynamic_target_gain;
        } else {
            self.dynamic_ramp_elapsed = self.dynamic_ramp_elapsed.saturating_add(1);
        }
        self.dynamic_current_gain
    }
}

fn flush_tiny(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < SUBNORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        value
    }
}

#[cfg(test)]
mod tests;
