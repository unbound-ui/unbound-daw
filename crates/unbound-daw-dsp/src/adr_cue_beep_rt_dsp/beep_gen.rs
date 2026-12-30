use core::f64::consts::{PI, TAU};

use super::types::{
    AdrBeepConfig, AdrDspError, CueBeepKind, DEFAULT_BEEP_FREQ_HZ, flush_denormal_f32,
    validate_sample_rate,
};

pub struct AdrCueBeepGenerator {
    sample_rate_hz: f32,
    base_freq_hz: f32,
    duration_samples: u64,
    ramp_samples: u64,
    gain_linear: f32,
    phase_rad: f64,
    phase_inc_rad: f64,
    elapsed_samples: u64,
    active_duration_samples: u64,
    active_ramp_samples: u64,
    active: bool,
}

impl AdrCueBeepGenerator {
    pub fn new(cfg: AdrBeepConfig) -> Result<Self, AdrDspError> {
        let sample_rate_hz = validate_sample_rate(cfg.sample_rate_hz)?;
        if !cfg.tone_freq_hz.is_finite()
            || cfg.tone_freq_hz <= 0.0
            || cfg.tone_freq_hz >= sample_rate_hz * 0.5
        {
            return Err(AdrDspError::InvalidToneFrequency);
        }
        if !cfg.beep_duration_ms.is_finite() || cfg.beep_duration_ms <= 0.0 {
            return Err(AdrDspError::InvalidDuration);
        }

        let gain_linear = if cfg.gain_linear.is_finite() {
            cfg.gain_linear.clamp(0.0, 4.0)
        } else {
            0.0
        };
        let duration_samples = ((f64::from(cfg.beep_duration_ms) * 0.001)
            * f64::from(sample_rate_hz))
        .round()
        .max(1.0) as u64;
        let ramp_ms = if cfg.ramp_ms.is_finite() {
            cfg.ramp_ms.max(0.0)
        } else {
            0.0
        };
        let ramp_samples =
            ((f64::from(ramp_ms) * 0.001) * f64::from(sample_rate_hz)).round() as u64;
        let phase_inc_rad = TAU * f64::from(cfg.tone_freq_hz) / f64::from(sample_rate_hz);

        Ok(Self {
            sample_rate_hz,
            base_freq_hz: cfg.tone_freq_hz,
            duration_samples,
            ramp_samples,
            gain_linear,
            phase_rad: 0.0,
            phase_inc_rad,
            elapsed_samples: 0,
            active_duration_samples: duration_samples,
            active_ramp_samples: ramp_samples.min(duration_samples / 2),
            active: false,
        })
    }

    pub fn reset(&mut self) {
        self.phase_rad = 0.0;
        self.elapsed_samples = 0;
        self.active = false;
    }

    pub fn trigger(&mut self, kind: CueBeepKind) {
        let freq_hz = match kind {
            CueBeepKind::Countdown => self.base_freq_hz,
            CueBeepKind::RecordIn => (self.base_freq_hz * 1.5).min(self.sample_rate_hz * 0.45),
            CueBeepKind::TwoPop => DEFAULT_BEEP_FREQ_HZ.min(self.sample_rate_hz * 0.45),
        };
        self.phase_rad = 0.0;
        self.phase_inc_rad = TAU * f64::from(freq_hz) / f64::from(self.sample_rate_hz);
        self.elapsed_samples = 0;
        self.active_duration_samples = self.duration_samples;
        self.active_ramp_samples = self.ramp_samples.min(self.active_duration_samples / 2);
        self.active = true;
    }

    pub fn is_playing(&self) -> bool {
        self.active
    }

    pub fn render_add(&mut self, out_mono: &mut [f32]) {
        if !self.active {
            return;
        }
        let duration = self.active_duration_samples;
        let ramp = self.active_ramp_samples;
        let gain = f64::from(self.gain_linear);

        for sample in out_mono.iter_mut() {
            if self.elapsed_samples >= duration {
                self.active = false;
                break;
            }
            let env = Self::envelope_at(self.elapsed_samples, duration, ramp);
            let value = (self.phase_rad.sin() * env * gain) as f32;
            *sample = flush_denormal_f32(*sample + value);

            self.phase_rad += self.phase_inc_rad;
            if self.phase_rad >= TAU {
                self.phase_rad -= TAU;
            }
            self.elapsed_samples += 1;
        }

        if self.elapsed_samples >= duration {
            self.active = false;
        }
    }

    #[inline]
    fn envelope_at(elapsed: u64, duration: u64, ramp: u64) -> f64 {
        if ramp == 0 || duration <= 1 {
            return 1.0;
        }
        if elapsed < ramp {
            let t = (elapsed as f64) / (ramp as f64);
            return 0.5 - 0.5 * (PI * t).cos();
        }
        let remaining = duration - 1 - elapsed;
        if remaining < ramp {
            let t = (remaining as f64) / (ramp as f64);
            return 0.5 - 0.5 * (PI * t).cos();
        }
        1.0
    }
}
