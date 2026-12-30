use crate::ab_mix_compare_dsp::config::{
    AB_COMPARE_SLOT_COUNT, AbCompareDspError, MAX_PHASE_ALIGN_SAMPLES, PhaseAlignmentEstimate,
};

const RING_LEN: usize = MAX_PHASE_ALIGN_SAMPLES + 1;

struct StereoDelayLine {
    buf_l: Box<[f32; RING_LEN]>,
    buf_r: Box<[f32; RING_LEN]>,
    write_idx: usize,
}

impl StereoDelayLine {
    fn new() -> Self {
        Self {
            buf_l: Box::new([0.0; RING_LEN]),
            buf_r: Box::new([0.0; RING_LEN]),
            write_idx: 0,
        }
    }

    fn reset(&mut self) {
        self.buf_l.fill(0.0);
        self.buf_r.fill(0.0);
        self.write_idx = 0;
    }

    fn process_sample(
        &mut self,
        in_l: f32,
        in_r: f32,
        delay_samples: usize,
        invert: bool,
    ) -> (f32, f32) {
        let clamped_delay = delay_samples.min(MAX_PHASE_ALIGN_SAMPLES);
        self.buf_l[self.write_idx] = in_l;
        self.buf_r[self.write_idx] = in_r;

        let read_idx = (self.write_idx + RING_LEN - clamped_delay) % RING_LEN;
        let out_l = self.buf_l[read_idx];
        let out_r = self.buf_r[read_idx];
        self.write_idx = (self.write_idx + 1) % RING_LEN;

        if invert {
            (-out_l, -out_r)
        } else {
            (out_l, out_r)
        }
    }
}

pub struct SamplePhaseAligner {
    lines: [StereoDelayLine; AB_COMPARE_SLOT_COUNT],
}

impl Default for SamplePhaseAligner {
    fn default() -> Self {
        Self::new()
    }
}

impl SamplePhaseAligner {
    pub fn new() -> Self {
        Self {
            lines: [
                StereoDelayLine::new(),
                StereoDelayLine::new(),
                StereoDelayLine::new(),
            ],
        }
    }

    pub fn reset(&mut self) {
        for line in &mut self.lines {
            line.reset();
        }
    }

    pub fn process_slot(
        &mut self,
        slot: usize,
        in_l: f32,
        in_r: f32,
        delay_samples: usize,
        invert: bool,
    ) -> (f32, f32) {
        self.lines[slot].process_sample(in_l, in_r, delay_samples, invert)
    }
}

pub fn estimate_sample_delay_offset(
    ref_mono: &[f32],
    target_mono: &[f32],
    max_lag_samples: usize,
) -> Result<PhaseAlignmentEstimate, AbCompareDspError> {
    if ref_mono.is_empty() || target_mono.is_empty() {
        return Err(AbCompareDspError::EmptyBuffer);
    }
    let len = ref_mono.len().min(target_mono.len());
    let max_lag = max_lag_samples
        .min(MAX_PHASE_ALIGN_SAMPLES)
        .min(len.saturating_sub(1));

    let mut best_lag: i32 = 0;
    let mut best_abs_corr: f64 = -1.0;
    let mut best_signed_corr: f64 = 0.0;

    let max_lag_i32 = max_lag as i32;
    for lag in -max_lag_i32..=max_lag_i32 {
        let (ref_start, tgt_start, count) = if lag >= 0 {
            let l = lag as usize;
            (0usize, l, len.saturating_sub(l))
        } else {
            let l = (-lag) as usize;
            (l, 0usize, len.saturating_sub(l))
        };
        if count == 0 {
            continue;
        }
        let mut dot = 0.0_f64;
        let mut e_ref = 0.0_f64;
        let mut e_tgt = 0.0_f64;
        for i in 0..count {
            let a = f64::from(ref_mono[ref_start + i]);
            let b = f64::from(target_mono[tgt_start + i]);
            if a.is_finite() && b.is_finite() {
                dot += a * b;
                e_ref += a * a;
                e_tgt += b * b;
            }
        }
        let denom = (e_ref * e_tgt).sqrt();
        let corr = if denom > 1e-12 { dot / denom } else { 0.0 };
        let abs_corr = corr.abs();
        if abs_corr > best_abs_corr {
            best_abs_corr = abs_corr;
            best_signed_corr = corr;
            best_lag = lag;
        }
    }

    Ok(PhaseAlignmentEstimate {
        delay_samples: best_lag,
        inverted_polarity: best_signed_corr < 0.0,
        peak_correlation: best_abs_corr.clamp(0.0, 1.0),
    })
}
