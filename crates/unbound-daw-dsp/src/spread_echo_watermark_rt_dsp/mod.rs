pub mod detector;
pub mod embedder;
pub mod guard;

#[cfg(test)]
mod tests;

pub use detector::BlindWatermarkDetector;
pub use embedder::SpreadEchoWatermarkEmbedder;
pub use guard::DemoGuardInjector;

use serde::{Deserialize, Serialize};

pub(crate) const MAX_ECHO_DELAY_SAMPLES: usize = 512;
pub(crate) const ECHO_RING_CAPACITY: usize = 1024;
pub(crate) const ECHO_RING_MASK: usize = ECHO_RING_CAPACITY - 1;
pub(crate) const MIN_CHIP_LEN: usize = 16;
pub(crate) const MAX_CHIP_LEN: usize = 2048;
pub(crate) const PN_WEIGHT_RATIO: f32 = 0.72;
pub(crate) const ECHO_WEIGHT_RATIO: f32 = 0.55;
pub(crate) const TOTAL_WEIGHT_SQ_SUM: f32 =
    PN_WEIGHT_RATIO * PN_WEIGHT_RATIO + ECHO_WEIGHT_RATIO * ECHO_WEIGHT_RATIO;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WatermarkDspConfig {
    pub sample_rate_hz: f32,
    pub strength_db: f32,
    pub echo_delay_zero_samples: usize,
    pub echo_delay_one_samples: usize,
    pub chip_len: usize,
    pub seed: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WatermarkDetectionMetrics {
    pub decoded_bit: u8,
    pub correlation_score: f32,
    pub estimated_snr_db: f32,
    pub confidence_ratio: f32,
    pub frame_locked: bool,
}

pub(crate) fn sanitize_sample_rate(sample_rate_hz: f32) -> f32 {
    if sample_rate_hz.is_finite() && sample_rate_hz >= 8_000.0 {
        sample_rate_hz.min(384_000.0)
    } else {
        48_000.0
    }
}

pub(crate) fn db_to_linear(db: f32) -> f32 {
    if db.is_finite() {
        10.0_f32.powf(db * 0.05)
    } else {
        0.0
    }
}

pub(crate) fn flush_denormal_f32(sample: f32) -> f32 {
    if !sample.is_finite() || sample.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        sample
    }
}

pub(crate) fn resolve_chip_len(chip_len: usize) -> usize {
    chip_len.clamp(MIN_CHIP_LEN, MAX_CHIP_LEN)
}

pub(crate) fn resolve_echo_delays(delay_zero: usize, delay_one: usize) -> (usize, usize) {
    let d0 = delay_zero.clamp(1, MAX_ECHO_DELAY_SAMPLES);
    let mut d1 = delay_one.clamp(1, MAX_ECHO_DELAY_SAMPLES);
    if d1 == d0 {
        d1 = if d0 + 16 <= MAX_ECHO_DELAY_SAMPLES {
            d0 + 16
        } else {
            d0.saturating_sub(16).max(1)
        };
    }
    (d0, d1)
}

pub(crate) fn fill_pn_sequence(seed: u64, chip_len: usize, out: &mut [f32; MAX_CHIP_LEN]) {
    let mut state = seed ^ 0x9E37_79B9_7F4A_7C15;
    let len = chip_len.min(MAX_CHIP_LEN);
    for slot in out.iter_mut().take(len) {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        *slot = if (z & 1) == 1 { 1.0 } else { -1.0 };
    }
}
