use std::f64::consts::PI;

pub const CALIBRATION_TONE_FREQ_HZ: f64 = 440.0;
pub const CALIBRATION_TONE_LEVEL_DBFS: f64 = -12.0;
pub const CALIBRATION_TONE_DEFAULT_DURATION_MS: u32 = 450;
pub const CALIBRATION_TONE_FADE_MS: u32 = 15;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CalibrationToneMeasurement {
    pub peak_linear: f32,
    pub rms_linear: f32,
    pub peak_dbfs: f64,
    pub estimated_freq_hz: f64,
    pub non_silent: bool,
    pub rendered_frames: usize,
}

#[derive(Debug, Clone)]
pub struct CalibrationToneGenerator {
    sample_rate_hz: u32,
    frequency_hz: f64,
    amplitude_linear: f64,
    phase: f64,
    rendered_frames: u64,
    total_frames: u64,
    fade_frames: u64,
    active: bool,
    last_peak_linear: f32,
}

impl Default for CalibrationToneGenerator {
    fn default() -> Self {
        Self::new(48_000)
    }
}

impl CalibrationToneGenerator {
    pub fn new(sample_rate_hz: u32) -> Self {
        let amplitude_linear = 10.0_f64.powf(CALIBRATION_TONE_LEVEL_DBFS / 20.0);
        Self {
            sample_rate_hz: sample_rate_hz.max(1),
            frequency_hz: CALIBRATION_TONE_FREQ_HZ,
            amplitude_linear,
            phase: 0.0,
            rendered_frames: 0,
            total_frames: 0,
            fade_frames: 0,
            active: false,
            last_peak_linear: 0.0,
        }
    }

    pub fn trigger(&mut self, sample_rate_hz: u32, duration_ms: u32) {
        let sr = sample_rate_hz.max(1);
        let dur_ms = duration_ms.clamp(40, 5_000);
        let total = (u64::from(sr) * u64::from(dur_ms)) / 1_000;
        let fade = ((u64::from(sr) * u64::from(CALIBRATION_TONE_FADE_MS)) / 1_000).min(total / 2);
        self.sample_rate_hz = sr;
        self.phase = 0.0;
        self.rendered_frames = 0;
        self.total_frames = total.max(1);
        self.fade_frames = fade;
        self.active = true;
        self.last_peak_linear = 0.0;
    }

    pub fn stop(&mut self) {
        self.active = false;
        self.rendered_frames = self.total_frames;
        self.last_peak_linear = 0.0;
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn frequency_hz(&self) -> f64 {
        self.frequency_hz
    }

    pub fn target_level_dbfs(&self) -> f64 {
        CALIBRATION_TONE_LEVEL_DBFS
    }

    pub fn last_peak_linear(&self) -> f32 {
        self.last_peak_linear
    }

    pub fn render_stereo_block(&mut self, left: &mut [f32], right: &mut [f32]) -> usize {
        let frames = left.len().min(right.len());
        if !self.active || frames == 0 {
            for sample in left.iter_mut().take(frames) {
                *sample = 0.0;
            }
            for sample in right.iter_mut().take(frames) {
                *sample = 0.0;
            }
            self.last_peak_linear = 0.0;
            return 0;
        }

        let phase_inc = 2.0 * PI * self.frequency_hz / f64::from(self.sample_rate_hz);
        let mut peak = 0.0_f32;
        let mut generated = 0_usize;

        for idx in 0..frames {
            if self.rendered_frames >= self.total_frames {
                left[idx] = 0.0;
                right[idx] = 0.0;
                continue;
            }
            let env = self.envelope_gain(self.rendered_frames);
            let sample = (self.phase.sin() * self.amplitude_linear * env) as f32;
            left[idx] = sample;
            right[idx] = sample;
            peak = peak.max(sample.abs());
            self.phase += phase_inc;
            if self.phase >= 2.0 * PI {
                self.phase -= 2.0 * PI;
            }
            self.rendered_frames += 1;
            generated += 1;
        }

        if self.rendered_frames >= self.total_frames {
            self.active = false;
        }
        self.last_peak_linear = peak;
        generated
    }

    pub fn render_interleaved_stereo(&mut self, interleaved: &mut [f32]) -> usize {
        let frames = interleaved.len() / 2;
        if !self.active || frames == 0 {
            for sample in interleaved.iter_mut() {
                *sample = 0.0;
            }
            self.last_peak_linear = 0.0;
            return 0;
        }

        let phase_inc = 2.0 * PI * self.frequency_hz / f64::from(self.sample_rate_hz);
        let mut peak = 0.0_f32;
        let mut generated = 0_usize;

        for frame in 0..frames {
            let base = frame * 2;
            if self.rendered_frames >= self.total_frames {
                interleaved[base] = 0.0;
                interleaved[base + 1] = 0.0;
                continue;
            }
            let env = self.envelope_gain(self.rendered_frames);
            let sample = (self.phase.sin() * self.amplitude_linear * env) as f32;
            interleaved[base] = sample;
            interleaved[base + 1] = sample;
            peak = peak.max(sample.abs());
            self.phase += phase_inc;
            if self.phase >= 2.0 * PI {
                self.phase -= 2.0 * PI;
            }
            self.rendered_frames += 1;
            generated += 1;
        }

        if self.rendered_frames >= self.total_frames {
            self.active = false;
        }
        self.last_peak_linear = peak;
        generated
    }

    fn envelope_gain(&self, frame_idx: u64) -> f64 {
        if self.fade_frames == 0 {
            return 1.0;
        }
        if frame_idx < self.fade_frames {
            let t = frame_idx as f64 / self.fade_frames as f64;
            return 0.5 * (1.0 - (PI * t).cos());
        }
        let remaining = self.total_frames.saturating_sub(frame_idx);
        if remaining <= self.fade_frames {
            let t = remaining.saturating_sub(1) as f64 / self.fade_frames as f64;
            return 0.5 * (1.0 - (PI * t).cos());
        }
        1.0
    }
}

pub fn measure_calibration_tone(
    samples: &[f32],
    sample_rate_hz: u32,
) -> CalibrationToneMeasurement {
    if samples.is_empty() || sample_rate_hz == 0 {
        return CalibrationToneMeasurement {
            peak_linear: 0.0,
            rms_linear: 0.0,
            peak_dbfs: -120.0,
            estimated_freq_hz: 0.0,
            non_silent: false,
            rendered_frames: 0,
        };
    }

    let mut peak = 0.0_f32;
    let mut sum_sq = 0.0_f64;
    let mut first_crossing: Option<f64> = None;
    let mut last_crossing: Option<f64> = None;
    let mut positive_crossings: u64 = 0;

    for (idx, &sample) in samples.iter().enumerate() {
        let abs = sample.abs();
        if abs > peak {
            peak = abs;
        }
        let s64 = f64::from(sample);
        sum_sq += s64 * s64;
        if idx > 0 {
            let prev = samples[idx - 1];
            if prev <= 0.0 && sample > 0.0 {
                let frac = if (sample - prev).abs() > f32::EPSILON {
                    f64::from(-prev) / f64::from(sample - prev)
                } else {
                    0.0
                };
                let exact_pos = (idx - 1) as f64 + frac;
                if first_crossing.is_none() {
                    first_crossing = Some(exact_pos);
                }
                last_crossing = Some(exact_pos);
                positive_crossings += 1;
            }
        }
    }

    let rms = (sum_sq / samples.len() as f64).sqrt() as f32;
    let peak_dbfs = if peak > 1e-6 {
        20.0 * f64::from(peak).log10()
    } else {
        -120.0
    };
    let estimated_freq_hz = match (first_crossing, last_crossing) {
        (Some(start), Some(end)) if positive_crossings >= 2 && end > start => {
            let cycles = (positive_crossings - 1) as f64;
            cycles * f64::from(sample_rate_hz) / (end - start)
        }
        _ => 0.0,
    };

    CalibrationToneMeasurement {
        peak_linear: peak,
        rms_linear: rms,
        peak_dbfs,
        estimated_freq_hz,
        non_silent: peak > 0.01 && rms > 0.005,
        rendered_frames: samples.len(),
    }
}
