use super::params::{
    SPECDYN_FFT_SIZE, SPECDYN_MAX_EQ_NODES, SPECDYN_TELEMETRY_BINS, SPECDYN_TRANSIENT_BANDS,
};

pub const TELEMETRY_FLOOR_DB: f32 = -120.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectralDynamicsTelemetrySnapshot {
    pub main_spectrum_db: [f32; SPECDYN_TELEMETRY_BINS],
    pub sidechain_spectrum_db: [f32; SPECDYN_TELEMETRY_BINS],
    pub resonance_reduction_db: [f32; SPECDYN_TELEMETRY_BINS],
    pub eq_node_dynamic_gain_db: [f32; SPECDYN_MAX_EQ_NODES],
    pub transient_activity_db: [f32; SPECDYN_TRANSIENT_BANDS],
    pub sustain_activity_db: [f32; SPECDYN_TRANSIENT_BANDS],
    pub auto_gain_comp_db: f32,
    pub total_latency_samples: usize,
    pub peak_out_dbfs: f32,
}

impl Default for SpectralDynamicsTelemetrySnapshot {
    fn default() -> Self {
        Self {
            main_spectrum_db: [TELEMETRY_FLOOR_DB; SPECDYN_TELEMETRY_BINS],
            sidechain_spectrum_db: [TELEMETRY_FLOOR_DB; SPECDYN_TELEMETRY_BINS],
            resonance_reduction_db: [0.0; SPECDYN_TELEMETRY_BINS],
            eq_node_dynamic_gain_db: [0.0; SPECDYN_MAX_EQ_NODES],
            transient_activity_db: [0.0; SPECDYN_TRANSIENT_BANDS],
            sustain_activity_db: [0.0; SPECDYN_TRANSIENT_BANDS],
            auto_gain_comp_db: 0.0,
            total_latency_samples: SPECDYN_FFT_SIZE,
            peak_out_dbfs: TELEMETRY_FLOOR_DB,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LogBinMapper {
    ranges: [(usize, usize); SPECDYN_TELEMETRY_BINS],
}

impl LogBinMapper {
    pub fn new(sample_rate_hz: f64) -> Self {
        let mut ranges = [(1_usize, 2_usize); SPECDYN_TELEMETRY_BINS];
        let min_hz = 20.0_f64;
        let max_hz = (sample_rate_hz * 0.48).min(20_000.0).max(min_hz + 10.0);
        let ratio = max_hz / min_hz;
        let bin_hz = sample_rate_hz / (SPECDYN_FFT_SIZE as f64);
        let max_bin = SPECDYN_FFT_SIZE / 2;

        for (i, slot) in ranges.iter_mut().enumerate() {
            let f0 = min_hz * ratio.powf((i as f64) / (SPECDYN_TELEMETRY_BINS as f64));
            let f1 = min_hz * ratio.powf(((i + 1) as f64) / (SPECDYN_TELEMETRY_BINS as f64));
            let b0 = ((f0 / bin_hz).floor() as usize).clamp(1, max_bin);
            let b1 = ((f1 / bin_hz).ceil() as usize).clamp(b0 + 1, max_bin + 1);
            *slot = (b0, b1);
        }

        Self { ranges }
    }

    pub fn project_power_to_db(
        &self,
        bin_power: &[f64; SPECDYN_FFT_SIZE / 2 + 1],
        out_db: &mut [f32; SPECDYN_TELEMETRY_BINS],
    ) {
        for (idx, &(start, end)) in self.ranges.iter().enumerate() {
            let mut sum = 0.0_f64;
            let mut count = 0_usize;
            for k in start..end {
                if k < bin_power.len() {
                    sum += bin_power[k];
                    count += 1;
                }
            }
            let avg = if count > 0 { sum / (count as f64) } else { 0.0 };
            let db = if avg > 1e-12 {
                (10.0 * avg.log10()).clamp(TELEMETRY_FLOOR_DB as f64, 12.0) as f32
            } else {
                TELEMETRY_FLOOR_DB
            };
            out_db[idx] = db;
        }
    }

    pub fn project_min_db(
        &self,
        bin_db: &[f64; SPECDYN_FFT_SIZE / 2 + 1],
        out_db: &mut [f32; SPECDYN_TELEMETRY_BINS],
    ) {
        for (idx, &(start, end)) in self.ranges.iter().enumerate() {
            let mut min_val = 0.0_f64;
            for k in start..end {
                if k < bin_db.len() && bin_db[k] < min_val {
                    min_val = bin_db[k];
                }
            }
            out_db[idx] = min_val.clamp(-24.0, 0.0) as f32;
        }
    }
}
