use std::f64::consts::FRAC_PI_2;

use super::config::{DEFAULT_CROSSFADE_SAMPLES, clamp_crossfade_samples, sanitize_sample_f64};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqualPowerLoopCrossfader {
    length_samples: usize,
    cursor: usize,
    active: bool,
}

impl Default for EqualPowerLoopCrossfader {
    fn default() -> Self {
        Self::new(DEFAULT_CROSSFADE_SAMPLES)
    }
}

impl EqualPowerLoopCrossfader {
    pub const fn new(length_samples: usize) -> Self {
        Self {
            length_samples: clamp_crossfade_samples(length_samples),
            cursor: 0,
            active: false,
        }
    }

    pub fn start(&mut self, length_samples: usize) {
        self.length_samples = clamp_crossfade_samples(length_samples);
        self.cursor = 0;
        self.active = true;
    }

    pub fn reset(&mut self) {
        self.cursor = 0;
        self.active = false;
    }

    pub const fn is_active(&self) -> bool {
        self.active
    }

    pub const fn length_samples(&self) -> usize {
        self.length_samples
    }

    pub const fn remaining_samples(&self) -> usize {
        if !self.active {
            0
        } else {
            self.length_samples.saturating_sub(self.cursor)
        }
    }

    pub fn progress(&self) -> f64 {
        if !self.active || self.length_samples == 0 {
            1.0
        } else {
            ((self.cursor as f64) / (self.length_samples as f64)).clamp(0.0, 1.0)
        }
    }

    #[inline]
    pub fn gains_at(u: f64) -> (f64, f64) {
        let clamped = if u.is_finite() {
            u.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let angle = FRAC_PI_2 * clamped;
        (angle.cos(), angle.sin())
    }

    #[inline]
    pub fn next_gains(&mut self) -> (f64, f64) {
        if !self.active || self.length_samples == 0 {
            return (0.0, 1.0);
        }
        let u = (self.cursor as f64) / (self.length_samples as f64);
        let gains = Self::gains_at(u);
        self.cursor = self.cursor.saturating_add(1);
        if self.cursor >= self.length_samples {
            self.active = false;
        }
        gains
    }

    #[inline]
    pub fn mix_stereo(
        &mut self,
        out_l: f64,
        out_r: f64,
        in_l: f64,
        in_r: f64,
        anomaly_counter: &mut u64,
    ) -> (f64, f64) {
        let (g_out, g_in) = self.next_gains();
        let clean_out_l = sanitize_sample_f64(out_l, anomaly_counter);
        let clean_out_r = sanitize_sample_f64(out_r, anomaly_counter);
        let clean_in_l = sanitize_sample_f64(in_l, anomaly_counter);
        let clean_in_r = sanitize_sample_f64(in_r, anomaly_counter);
        let mixed_l = sanitize_sample_f64(clean_out_l * g_out + clean_in_l * g_in, anomaly_counter);
        let mixed_r = sanitize_sample_f64(clean_out_r * g_out + clean_in_r * g_in, anomaly_counter);
        (mixed_l, mixed_r)
    }
}

#[inline]
pub const fn compute_legato_start_frame(
    source_loop_offset: u64,
    dest_loop_start: u64,
    dest_loop_length: u64,
) -> u64 {
    if dest_loop_length == 0 {
        dest_loop_start
    } else {
        dest_loop_start.saturating_add(source_loop_offset % dest_loop_length)
    }
}
