use super::params::{
    DSP_PRPD_CHARGE_BINS, DSP_PRPD_PHASE_BINS, PdPulseEvent, sanitize_sample, wrap_phase_deg,
};

#[derive(Debug, Clone)]
pub struct PrpdAccumulator {
    grid: [u32; DSP_PRPD_PHASE_BINS * DSP_PRPD_CHARGE_BINS],
    peak_apparent_charge_pc: f32,
    positive_half_peak_pc: f32,
    negative_half_peak_pc: f32,
    total_pulses: u64,
    total_samples: u64,
    last_pulse: PdPulseEvent,
}

impl Default for PrpdAccumulator {
    fn default() -> Self {
        Self {
            grid: [0; DSP_PRPD_PHASE_BINS * DSP_PRPD_CHARGE_BINS],
            peak_apparent_charge_pc: 0.0,
            positive_half_peak_pc: 0.0,
            negative_half_peak_pc: 0.0,
            total_pulses: 0,
            total_samples: 0,
            last_pulse: PdPulseEvent::default(),
        }
    }
}

impl PrpdAccumulator {
    pub fn reset(&mut self) {
        self.grid = [0; DSP_PRPD_PHASE_BINS * DSP_PRPD_CHARGE_BINS];
        self.peak_apparent_charge_pc = 0.0;
        self.positive_half_peak_pc = 0.0;
        self.negative_half_peak_pc = 0.0;
        self.total_pulses = 0;
        self.total_samples = 0;
        self.last_pulse = PdPulseEvent::default();
    }

    #[inline]
    pub fn record_sample(&mut self) {
        self.total_samples = self.total_samples.saturating_add(1);
    }

    #[inline]
    pub fn record_pulse(&mut self, event: PdPulseEvent, max_charge_pc: f32) {
        let phase = wrap_phase_deg(event.phase_deg);
        let charge = sanitize_sample(event.apparent_charge_pc).max(0.0);
        let max_q = max_charge_pc.max(1.0);

        let phase_bin = ((phase / 360.0) * (DSP_PRPD_PHASE_BINS as f32))
            .floor()
            .clamp(0.0, (DSP_PRPD_PHASE_BINS - 1) as f32) as usize;
        let charge_norm = (charge / max_q).clamp(0.0, 1.0);
        let charge_bin = (charge_norm * ((DSP_PRPD_CHARGE_BINS - 1) as f32))
            .floor()
            .clamp(0.0, (DSP_PRPD_CHARGE_BINS - 1) as f32) as usize;

        let idx = phase_bin * DSP_PRPD_CHARGE_BINS + charge_bin;
        self.grid[idx] = self.grid[idx].saturating_add(1);

        if charge > self.peak_apparent_charge_pc {
            self.peak_apparent_charge_pc = charge;
        }
        if phase < 180.0 {
            if charge > self.positive_half_peak_pc {
                self.positive_half_peak_pc = charge;
            }
        } else if charge > self.negative_half_peak_pc {
            self.negative_half_peak_pc = charge;
        }

        self.total_pulses = self.total_pulses.saturating_add(1);
        self.last_pulse = PdPulseEvent {
            phase_deg: phase,
            apparent_charge_pc: charge,
            peak_mv: sanitize_sample(event.peak_mv),
            energy_ratio: sanitize_sample(event.energy_ratio),
            sensor_index: event.sensor_index,
        };
    }

    pub fn grid(&self) -> [u32; DSP_PRPD_PHASE_BINS * DSP_PRPD_CHARGE_BINS] {
        self.grid
    }

    pub fn peak_apparent_charge_pc(&self) -> f32 {
        self.peak_apparent_charge_pc
    }

    pub fn positive_half_peak_pc(&self) -> f32 {
        self.positive_half_peak_pc
    }

    pub fn negative_half_peak_pc(&self) -> f32 {
        self.negative_half_peak_pc
    }

    pub fn last_pulse(&self) -> PdPulseEvent {
        self.last_pulse
    }

    pub fn pulse_rate_pps(&self, sample_rate_hz: f32) -> f32 {
        if self.total_samples == 0 || !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return 0.0;
        }
        let duration_s = (self.total_samples as f64) / (sample_rate_hz as f64);
        sanitize_sample(((self.total_pulses as f64) / duration_s) as f32)
    }
}
