use super::config::{DENORMAL_FLOOR, FaultDiagBlockMetrics, flush_state, sanitize_sample};

#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct BlockStatsAccumulator {
    count: u64,
    sum_x: f64,
    sum_x2: f64,
    peak: f32,
    impact_event_count: u32,
    sanitized_sample_count: u32,
}

impl BlockStatsAccumulator {
    #[inline]
    pub(crate) fn push(&mut self, sample: f32, was_sanitized: bool, impact_triggered: bool) {
        let value = f64::from(sample);
        self.count = self.count.saturating_add(1);
        self.sum_x += value;
        self.sum_x2 += value * value;
        let abs_sample = sample.abs();
        if abs_sample > self.peak {
            self.peak = abs_sample;
        }
        if was_sanitized {
            self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
        }
        if impact_triggered {
            self.impact_event_count = self.impact_event_count.saturating_add(1);
        }
    }

    pub(crate) fn finalize(self, raw_input: &[f32]) -> FaultDiagBlockMetrics {
        if self.count == 0 {
            return FaultDiagBlockMetrics::default();
        }
        let inv_n = 1.0 / (self.count as f64);
        let rms_f64 = (self.sum_x2 * inv_n).max(0.0).sqrt();
        let rms_linear = flush_state(rms_f64 as f32);
        let peak_linear = flush_state(self.peak);
        let rms_dbfs = 20.0 * rms_linear.max(DENORMAL_FLOOR).log10();
        let crest_factor = if rms_linear > DENORMAL_FLOOR {
            flush_state(peak_linear / rms_linear)
        } else {
            0.0
        };

        let mean = self.sum_x * inv_n;
        let mut m2 = 0.0_f64;
        let mut m4 = 0.0_f64;
        for &raw in raw_input {
            let (clean, _) = sanitize_sample(raw);
            let d = f64::from(clean) - mean;
            let d2 = d * d;
            m2 += d2;
            m4 += d2 * d2;
        }
        let variance = m2 * inv_n;
        let floor_var = f64::from(DENORMAL_FLOOR) * f64::from(DENORMAL_FLOOR);
        let kurtosis = if variance > floor_var {
            flush_state(((m4 * inv_n) / (variance * variance)) as f32)
        } else {
            0.0
        };

        FaultDiagBlockMetrics {
            rms_linear,
            rms_dbfs: if rms_dbfs.is_finite() {
                rms_dbfs
            } else {
                20.0 * DENORMAL_FLOOR.log10()
            },
            peak_linear,
            crest_factor,
            kurtosis,
            impact_event_count: self.impact_event_count,
            sanitized_sample_count: self.sanitized_sample_count,
        }
    }
}
