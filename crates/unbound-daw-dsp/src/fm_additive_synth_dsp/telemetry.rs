use crate::smoother::flush_denormal;

use super::plan_dto::{ADDITIVE_HARMONIC_COUNT, FM_OPERATOR_COUNT, LISSAJOUS_SCOPE_POINTS};

#[derive(Clone, Copy, Debug)]
pub struct FmAdditiveMeterSnapshot {
    pub active_voices: u8,
    pub peak_l: f32,
    pub peak_r: f32,
    pub operator_levels: [f32; FM_OPERATOR_COUNT],
    pub harmonic_live_amps: [f32; ADDITIVE_HARMONIC_COUNT],
    pub lissajous_x: [f32; LISSAJOUS_SCOPE_POINTS],
    pub lissajous_y: [f32; LISSAJOUS_SCOPE_POINTS],
}

impl Default for FmAdditiveMeterSnapshot {
    fn default() -> Self {
        Self {
            active_voices: 0,
            peak_l: 0.0,
            peak_r: 0.0,
            operator_levels: [0.0; FM_OPERATOR_COUNT],
            harmonic_live_amps: [0.0; ADDITIVE_HARMONIC_COUNT],
            lissajous_x: [0.0; LISSAJOUS_SCOPE_POINTS],
            lissajous_y: [0.0; LISSAJOUS_SCOPE_POINTS],
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TelemetryRecorder {
    snapshot: FmAdditiveMeterSnapshot,
    lissajous_write_idx: usize,
    lissajous_stride_counter: usize,
}

impl TelemetryRecorder {
    pub fn reset(&mut self) {
        self.snapshot = FmAdditiveMeterSnapshot::default();
        self.lissajous_write_idx = 0;
        self.lissajous_stride_counter = 0;
    }

    pub fn push_lissajous_sample(&mut self, l: f32, r: f32) {
        self.lissajous_stride_counter = self.lissajous_stride_counter.wrapping_add(1);
        if (self.lissajous_stride_counter & 1) == 0 {
            let idx = self.lissajous_write_idx;
            self.snapshot.lissajous_x[idx] = clean_f32(l);
            self.snapshot.lissajous_y[idx] = clean_f32(r);
            self.lissajous_write_idx = (idx + 1) % LISSAJOUS_SCOPE_POINTS;
        }
    }

    pub fn finish_block(
        &mut self,
        active_voices: u8,
        block_peak_l: f32,
        block_peak_r: f32,
        op_peaks: &[f32; FM_OPERATOR_COUNT],
        harmonic_amps: &[f32; ADDITIVE_HARMONIC_COUNT],
    ) {
        self.snapshot.active_voices = active_voices;
        self.snapshot.peak_l = clean_f32(block_peak_l.abs().min(8.0));
        self.snapshot.peak_r = clean_f32(block_peak_r.abs().min(8.0));
        for i in 0..FM_OPERATOR_COUNT {
            self.snapshot.operator_levels[i] = clean_f32(op_peaks[i].abs().min(8.0));
        }
        for i in 0..ADDITIVE_HARMONIC_COUNT {
            self.snapshot.harmonic_live_amps[i] = clean_f32(harmonic_amps[i].abs().min(4.0));
        }
    }

    pub fn snapshot(&self) -> FmAdditiveMeterSnapshot {
        self.snapshot
    }
}

#[inline]
fn clean_f32(v: f32) -> f32 {
    if v.is_finite() {
        flush_denormal(v as f64) as f32
    } else {
        0.0
    }
}
