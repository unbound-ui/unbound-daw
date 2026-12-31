use super::params::{DSP_MAX_SENSORS, DSP_TDOA_HISTORY_LEN, PdPulseEvent, sanitize_sample};

#[derive(Debug, Clone, Copy)]
pub struct ChannelPulseDetector {
    envelope_mv: f32,
    noise_floor_mv: f32,
    refractory_remaining: usize,
    holding: bool,
    hold_remaining: usize,
    hold_peak_mv: f32,
    hold_peak_phase_deg: f32,
    channel_peak_mv: f32,
}

impl Default for ChannelPulseDetector {
    fn default() -> Self {
        Self {
            envelope_mv: 0.0,
            noise_floor_mv: 0.0,
            refractory_remaining: 0,
            holding: false,
            hold_remaining: 0,
            hold_peak_mv: 0.0,
            hold_peak_phase_deg: 0.0,
            channel_peak_mv: 0.0,
        }
    }
}

impl ChannelPulseDetector {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn noise_floor_mv(&self) -> f32 {
        self.noise_floor_mv
    }

    pub fn channel_peak_mv(&self) -> f32 {
        self.channel_peak_mv
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn process_sample(
        &mut self,
        sample_mv: f32,
        phase_deg: f32,
        sensor_index: u8,
        noise_gate_mv: f32,
        calibration_pc_per_mv: f32,
        min_sep_samples: usize,
        decay_factor: f32,
    ) -> Option<PdPulseEvent> {
        let abs_val = sanitize_sample(sample_mv).abs();

        if abs_val >= self.envelope_mv {
            self.envelope_mv = abs_val;
        } else {
            self.envelope_mv = sanitize_sample(self.envelope_mv * decay_factor);
        }

        if abs_val >= self.channel_peak_mv {
            self.channel_peak_mv = abs_val;
        }

        if abs_val <= self.noise_floor_mv {
            self.noise_floor_mv = sanitize_sample(self.noise_floor_mv * 0.995 + abs_val * 0.005);
        } else if abs_val <= noise_gate_mv {
            self.noise_floor_mv = sanitize_sample(self.noise_floor_mv * 0.999 + abs_val * 0.001);
        }

        if self.refractory_remaining > 0 {
            self.refractory_remaining -= 1;
        }

        let hold_window = (min_sep_samples / 6).clamp(1, 32);

        if self.holding {
            if abs_val > self.hold_peak_mv {
                self.hold_peak_mv = abs_val;
                self.hold_peak_phase_deg = phase_deg;
            }
            if self.hold_remaining > 0 {
                self.hold_remaining -= 1;
                return None;
            }
            self.holding = false;
            self.refractory_remaining = min_sep_samples.saturating_sub(hold_window);
            let apparent_charge_pc = sanitize_sample(self.hold_peak_mv * calibration_pc_per_mv);
            let denom = self.noise_floor_mv.max(1.0e-3);
            let energy_ratio = sanitize_sample(self.hold_peak_mv / denom);
            return Some(PdPulseEvent {
                phase_deg: self.hold_peak_phase_deg,
                apparent_charge_pc,
                peak_mv: self.hold_peak_mv,
                energy_ratio,
                sensor_index,
            });
        }

        if self.refractory_remaining == 0 && abs_val >= noise_gate_mv && abs_val > 0.0 {
            self.holding = true;
            self.hold_remaining = hold_window;
            self.hold_peak_mv = abs_val;
            self.hold_peak_phase_deg = phase_deg;
        }

        None
    }
}

#[derive(Debug, Clone)]
pub struct TdoaHistoryRing {
    buffers: [[f32; DSP_TDOA_HISTORY_LEN]; DSP_MAX_SENSORS],
    write_pos: usize,
    filled: usize,
    last_tdoa_us: [f32; DSP_MAX_SENSORS],
}

impl Default for TdoaHistoryRing {
    fn default() -> Self {
        Self {
            buffers: [[0.0; DSP_TDOA_HISTORY_LEN]; DSP_MAX_SENSORS],
            write_pos: 0,
            filled: 0,
            last_tdoa_us: [0.0; DSP_MAX_SENSORS],
        }
    }
}

impl TdoaHistoryRing {
    pub fn reset(&mut self) {
        self.buffers = [[0.0; DSP_TDOA_HISTORY_LEN]; DSP_MAX_SENSORS];
        self.write_pos = 0;
        self.filled = 0;
        self.last_tdoa_us = [0.0; DSP_MAX_SENSORS];
    }

    #[inline]
    pub fn push_frame(&mut self, frame: [f32; DSP_MAX_SENSORS]) {
        for (ch, val) in frame.iter().enumerate() {
            self.buffers[ch][self.write_pos] = sanitize_sample(*val).abs();
        }
        self.write_pos = (self.write_pos + 1) % DSP_TDOA_HISTORY_LEN;
        if self.filled < DSP_TDOA_HISTORY_LEN {
            self.filled += 1;
        }
    }

    pub fn last_tdoa_us(&self) -> [f32; DSP_MAX_SENSORS] {
        self.last_tdoa_us
    }

    pub fn estimate_delays(&mut self, sample_rate_hz: f32, active_channels: usize) {
        self.last_tdoa_us[0] = 0.0;
        let channels = active_channels.min(DSP_MAX_SENSORS);
        if channels <= 1 || self.filled < 16 || !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0
        {
            return;
        }

        let len = self.filled;
        let base = if self.filled == DSP_TDOA_HISTORY_LEN {
            self.write_pos
        } else {
            0
        };

        let mut ref_energy = 0.0_f64;
        for i in 0..len {
            let idx = (base + i) % DSP_TDOA_HISTORY_LEN;
            let v = self.buffers[0][idx] as f64;
            ref_energy += v * v;
        }
        if ref_energy <= 1.0e-12 {
            return;
        }

        let max_lag = (len / 2).min(96) as isize;
        let us_per_sample = 1_000_000.0_f64 / (sample_rate_hz as f64);

        for ch in 1..channels {
            let mut ch_energy = 0.0_f64;
            for i in 0..len {
                let idx = (base + i) % DSP_TDOA_HISTORY_LEN;
                let v = self.buffers[ch][idx] as f64;
                ch_energy += v * v;
            }
            if ch_energy <= 1.0e-12 {
                continue;
            }

            let mut best_lag = 0_isize;
            let mut best_corr = -1.0_f64;

            for lag in -max_lag..=max_lag {
                let mut acc = 0.0_f64;
                for i in 0..len {
                    let j = (i as isize) + lag;
                    if j < 0 || j >= (len as isize) {
                        continue;
                    }
                    let idx_ref = (base + i) % DSP_TDOA_HISTORY_LEN;
                    let idx_ch = (base + (j as usize)) % DSP_TDOA_HISTORY_LEN;
                    acc += (self.buffers[0][idx_ref] as f64) * (self.buffers[ch][idx_ch] as f64);
                }
                if acc > best_corr {
                    best_corr = acc;
                    best_lag = lag;
                }
            }

            let norm = (ref_energy * ch_energy).sqrt();
            if norm > 0.0 && best_corr > norm * 0.25 {
                let delay_us = (best_lag as f64) * us_per_sample;
                self.last_tdoa_us[ch] = sanitize_sample(delay_us as f32);
            }
        }
    }
}
