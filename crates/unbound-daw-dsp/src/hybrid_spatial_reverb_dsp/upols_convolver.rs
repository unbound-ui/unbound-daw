use std::f64::consts::FRAC_PI_2;

use crate::smoother::{DENORMAL_FLUSH_THRESHOLD, flush_denormal};

use super::error::HybridReverbError;
use super::fft256::{
    CONVOLVER_BLOCK_FRAMES, CONVOLVER_FFT_SIZE, Complex64, Fft256Plan, HALF_SPECTRUM_BINS,
};

#[derive(Debug, Clone, PartialEq)]
pub struct UniformIrPartitionSet {
    pub sample_rate: u32,
    pub block_size: usize,
    pub fft_size: usize,
    pub partition_count: usize,
    pub bins_l_re: Vec<f32>,
    pub bins_l_im: Vec<f32>,
    pub bins_r_re: Vec<f32>,
    pub bins_r_im: Vec<f32>,
}

impl UniformIrPartitionSet {
    pub fn from_time_domain_ir(
        sample_rate: u32,
        ir_l: &[f32],
        ir_r: &[f32],
    ) -> Result<Self, HybridReverbError> {
        if sample_rate == 0 {
            return Err(HybridReverbError::InvalidSampleRate(sample_rate));
        }
        if ir_l.len() != ir_r.len() {
            return Err(HybridReverbError::ChannelLengthMismatch {
                left: ir_l.len(),
                right: ir_r.len(),
            });
        }
        for (idx, &v) in ir_l.iter().enumerate() {
            if !v.is_finite() {
                return Err(HybridReverbError::NonFiniteIrSample {
                    channel: "left",
                    index: idx,
                });
            }
        }
        for (idx, &v) in ir_r.iter().enumerate() {
            if !v.is_finite() {
                return Err(HybridReverbError::NonFiniteIrSample {
                    channel: "right",
                    index: idx,
                });
            }
        }

        let partition_count = if ir_l.is_empty() {
            1
        } else {
            ir_l.len().div_ceil(CONVOLVER_BLOCK_FRAMES)
        };
        let total_bins = partition_count * HALF_SPECTRUM_BINS;
        let mut bins_l_re = vec![0.0_f32; total_bins];
        let mut bins_l_im = vec![0.0_f32; total_bins];
        let mut bins_r_re = vec![0.0_f32; total_bins];
        let mut bins_r_im = vec![0.0_f32; total_bins];

        let plan = Fft256Plan::new();
        let mut time_buf = [0.0_f64; CONVOLVER_FFT_SIZE];
        let mut scratch = [Complex64::ZERO; CONVOLVER_FFT_SIZE];
        let mut half = [Complex64::ZERO; HALF_SPECTRUM_BINS];

        for p in 0..partition_count {
            let start = p * CONVOLVER_BLOCK_FRAMES;
            let end = (start + CONVOLVER_BLOCK_FRAMES).min(ir_l.len());
            let dst_offset = p * HALF_SPECTRUM_BINS;

            time_buf.fill(0.0);
            for (i, &s) in ir_l[start..end].iter().enumerate() {
                time_buf[i] = f64::from(s);
            }
            plan.forward_real_to_half(&time_buf, &mut scratch, &mut half);
            for b in 0..HALF_SPECTRUM_BINS {
                bins_l_re[dst_offset + b] = half[b].re as f32;
                bins_l_im[dst_offset + b] = half[b].im as f32;
            }

            time_buf.fill(0.0);
            for (i, &s) in ir_r[start..end].iter().enumerate() {
                time_buf[i] = f64::from(s);
            }
            plan.forward_real_to_half(&time_buf, &mut scratch, &mut half);
            for b in 0..HALF_SPECTRUM_BINS {
                bins_r_re[dst_offset + b] = half[b].re as f32;
                bins_r_im[dst_offset + b] = half[b].im as f32;
            }
        }

        Ok(Self {
            sample_rate,
            block_size: CONVOLVER_BLOCK_FRAMES,
            fft_size: CONVOLVER_FFT_SIZE,
            partition_count,
            bins_l_re,
            bins_l_im,
            bins_r_re,
            bins_r_im,
        })
    }

    pub fn validate(&self, max_partitions: usize) -> Result<(), HybridReverbError> {
        if self.sample_rate == 0 {
            return Err(HybridReverbError::InvalidSampleRate(self.sample_rate));
        }
        if self.block_size != CONVOLVER_BLOCK_FRAMES {
            return Err(HybridReverbError::InvalidBlockSize {
                expected: CONVOLVER_BLOCK_FRAMES,
                actual: self.block_size,
            });
        }
        if self.fft_size != CONVOLVER_FFT_SIZE {
            return Err(HybridReverbError::InvalidFftSize {
                expected: CONVOLVER_FFT_SIZE,
                actual: self.fft_size,
            });
        }
        if self.partition_count > max_partitions {
            return Err(HybridReverbError::PartitionCountExceedsCapacity {
                requested: self.partition_count,
                capacity: max_partitions,
            });
        }
        let expected = self.partition_count * HALF_SPECTRUM_BINS;
        for actual in [
            self.bins_l_re.len(),
            self.bins_l_im.len(),
            self.bins_r_re.len(),
            self.bins_r_im.len(),
        ] {
            if actual != expected {
                return Err(HybridReverbError::InvalidPartitionSpectrumLen { expected, actual });
            }
        }
        for (idx, (&re, &im)) in self.bins_l_re.iter().zip(self.bins_l_im.iter()).enumerate() {
            if !re.is_finite() || !im.is_finite() {
                return Err(HybridReverbError::NonFiniteIrSample {
                    channel: "left",
                    index: idx,
                });
            }
        }
        for (idx, (&re, &im)) in self.bins_r_re.iter().zip(self.bins_r_im.iter()).enumerate() {
            if !re.is_finite() || !im.is_finite() {
                return Err(HybridReverbError::NonFiniteIrSample {
                    channel: "right",
                    index: idx,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct UpolsSlot {
    bins_l: Vec<Complex64>,
    bins_r: Vec<Complex64>,
    active_partitions: usize,
}

impl UpolsSlot {
    fn new(max_partitions: usize) -> Self {
        let len = max_partitions * HALF_SPECTRUM_BINS;
        Self {
            bins_l: vec![Complex64::ZERO; len],
            bins_r: vec![Complex64::ZERO; len],
            active_partitions: 0,
        }
    }

    fn load_from(&mut self, set: &UniformIrPartitionSet) {
        let used = set.partition_count * HALF_SPECTRUM_BINS;
        for i in 0..used {
            self.bins_l[i] = Complex64::new(
                flush_denormal(f64::from(set.bins_l_re[i])),
                flush_denormal(f64::from(set.bins_l_im[i])),
            );
            self.bins_r[i] = Complex64::new(
                flush_denormal(f64::from(set.bins_r_re[i])),
                flush_denormal(f64::from(set.bins_r_im[i])),
            );
        }
        self.active_partitions = set.partition_count;
    }
}

#[derive(Debug, Clone)]
pub struct UpolsConvolver {
    plan: Fft256Plan,
    max_partitions: usize,
    fdl_l: Vec<[Complex64; HALF_SPECTRUM_BINS]>,
    fdl_r: Vec<[Complex64; HALF_SPECTRUM_BINS]>,
    fdl_head: usize,
    prev_in_l: [f64; CONVOLVER_BLOCK_FRAMES],
    prev_in_r: [f64; CONVOLVER_BLOCK_FRAMES],
    active_slot: UpolsSlot,
    pending_slot: UpolsSlot,
    crossfade_active: bool,
    crossfade_total_frames: usize,
    crossfade_elapsed_frames: usize,
    time_buf: [f64; CONVOLVER_FFT_SIZE],
    fft_scratch: [Complex64; CONVOLVER_FFT_SIZE],
    acc_l: [Complex64; HALF_SPECTRUM_BINS],
    acc_r: [Complex64; HALF_SPECTRUM_BINS],
    active_out_l: [f64; CONVOLVER_BLOCK_FRAMES],
    active_out_r: [f64; CONVOLVER_BLOCK_FRAMES],
    pending_out_l: [f64; CONVOLVER_BLOCK_FRAMES],
    pending_out_r: [f64; CONVOLVER_BLOCK_FRAMES],
}

impl UpolsConvolver {
    pub fn new(max_partitions: usize) -> Result<Self, HybridReverbError> {
        if max_partitions == 0 {
            return Err(HybridReverbError::InvalidMaxPartitions(max_partitions));
        }
        Ok(Self {
            plan: Fft256Plan::new(),
            max_partitions,
            fdl_l: vec![[Complex64::ZERO; HALF_SPECTRUM_BINS]; max_partitions],
            fdl_r: vec![[Complex64::ZERO; HALF_SPECTRUM_BINS]; max_partitions],
            fdl_head: 0,
            prev_in_l: [0.0; CONVOLVER_BLOCK_FRAMES],
            prev_in_r: [0.0; CONVOLVER_BLOCK_FRAMES],
            active_slot: UpolsSlot::new(max_partitions),
            pending_slot: UpolsSlot::new(max_partitions),
            crossfade_active: false,
            crossfade_total_frames: 0,
            crossfade_elapsed_frames: 0,
            time_buf: [0.0; CONVOLVER_FFT_SIZE],
            fft_scratch: [Complex64::ZERO; CONVOLVER_FFT_SIZE],
            acc_l: [Complex64::ZERO; HALF_SPECTRUM_BINS],
            acc_r: [Complex64::ZERO; HALF_SPECTRUM_BINS],
            active_out_l: [0.0; CONVOLVER_BLOCK_FRAMES],
            active_out_r: [0.0; CONVOLVER_BLOCK_FRAMES],
            pending_out_l: [0.0; CONVOLVER_BLOCK_FRAMES],
            pending_out_r: [0.0; CONVOLVER_BLOCK_FRAMES],
        })
    }

    pub fn reset(&mut self) {
        for frame in &mut self.fdl_l {
            frame.fill(Complex64::ZERO);
        }
        for frame in &mut self.fdl_r {
            frame.fill(Complex64::ZERO);
        }
        self.fdl_head = 0;
        self.prev_in_l.fill(0.0);
        self.prev_in_r.fill(0.0);
        self.time_buf.fill(0.0);
        self.fft_scratch.fill(Complex64::ZERO);
        self.acc_l.fill(Complex64::ZERO);
        self.acc_r.fill(Complex64::ZERO);
        self.active_out_l.fill(0.0);
        self.active_out_r.fill(0.0);
        self.pending_out_l.fill(0.0);
        self.pending_out_r.fill(0.0);
        if self.crossfade_active {
            std::mem::swap(&mut self.active_slot, &mut self.pending_slot);
            self.crossfade_active = false;
            self.crossfade_elapsed_frames = self.crossfade_total_frames;
        }
    }

    pub fn stage_partition_set(
        &mut self,
        next: &UniformIrPartitionSet,
        crossfade_frames: usize,
    ) -> Result<(), HybridReverbError> {
        next.validate(self.max_partitions)?;
        if crossfade_frames == 0 {
            self.active_slot.load_from(next);
            self.crossfade_active = false;
            self.crossfade_total_frames = 0;
            self.crossfade_elapsed_frames = 0;
        } else {
            self.pending_slot.load_from(next);
            self.crossfade_active = true;
            self.crossfade_total_frames = crossfade_frames;
            self.crossfade_elapsed_frames = 0;
        }
        Ok(())
    }

    pub fn active_partitions(&self) -> usize {
        if self.crossfade_active {
            self.active_slot
                .active_partitions
                .max(self.pending_slot.active_partitions)
        } else {
            self.active_slot.active_partitions
        }
    }

    pub fn crossfade_progress(&self) -> f32 {
        if !self.crossfade_active || self.crossfade_total_frames == 0 {
            1.0
        } else {
            ((self.crossfade_elapsed_frames as f64) / (self.crossfade_total_frames as f64))
                .clamp(0.0, 1.0) as f32
        }
    }

    pub fn process_block_128(
        &mut self,
        in_l: &[f64; CONVOLVER_BLOCK_FRAMES],
        in_r: &[f64; CONVOLVER_BLOCK_FRAMES],
        out_l: &mut [f64; CONVOLVER_BLOCK_FRAMES],
        out_r: &mut [f64; CONVOLVER_BLOCK_FRAMES],
    ) {
        for i in 0..CONVOLVER_BLOCK_FRAMES {
            self.time_buf[i] = self.prev_in_l[i];
            let s = if in_l[i].is_finite() {
                flush_denormal(in_l[i])
            } else {
                0.0
            };
            self.time_buf[CONVOLVER_BLOCK_FRAMES + i] = s;
            self.prev_in_l[i] = s;
        }
        self.plan.forward_real_to_half(
            &self.time_buf,
            &mut self.fft_scratch,
            &mut self.fdl_l[self.fdl_head],
        );
        flush_spectrum(&mut self.fdl_l[self.fdl_head]);

        for i in 0..CONVOLVER_BLOCK_FRAMES {
            self.time_buf[i] = self.prev_in_r[i];
            let s = if in_r[i].is_finite() {
                flush_denormal(in_r[i])
            } else {
                0.0
            };
            self.time_buf[CONVOLVER_BLOCK_FRAMES + i] = s;
            self.prev_in_r[i] = s;
        }
        self.plan.forward_real_to_half(
            &self.time_buf,
            &mut self.fft_scratch,
            &mut self.fdl_r[self.fdl_head],
        );
        flush_spectrum(&mut self.fdl_r[self.fdl_head]);

        convolve_slot(
            &self.plan,
            &self.fdl_l,
            &self.fdl_r,
            self.fdl_head,
            self.max_partitions,
            &self.active_slot,
            &mut self.acc_l,
            &mut self.acc_r,
            &mut self.fft_scratch,
            &mut self.time_buf,
            &mut self.active_out_l,
            &mut self.active_out_r,
        );

        if self.crossfade_active {
            convolve_slot(
                &self.plan,
                &self.fdl_l,
                &self.fdl_r,
                self.fdl_head,
                self.max_partitions,
                &self.pending_slot,
                &mut self.acc_l,
                &mut self.acc_r,
                &mut self.fft_scratch,
                &mut self.time_buf,
                &mut self.pending_out_l,
                &mut self.pending_out_r,
            );

            let total = self.crossfade_total_frames.max(1) as f64;
            for i in 0..CONVOLVER_BLOCK_FRAMES {
                let next_elapsed =
                    (self.crossfade_elapsed_frames + 1).min(self.crossfade_total_frames);
                self.crossfade_elapsed_frames = next_elapsed;
                let t = (next_elapsed as f64 / total).clamp(0.0, 1.0);
                let (g_new, g_old) = (t * FRAC_PI_2).sin_cos();
                out_l[i] =
                    flush_denormal(self.active_out_l[i] * g_old + self.pending_out_l[i] * g_new);
                out_r[i] =
                    flush_denormal(self.active_out_r[i] * g_old + self.pending_out_r[i] * g_new);
            }

            if self.crossfade_elapsed_frames >= self.crossfade_total_frames {
                std::mem::swap(&mut self.active_slot, &mut self.pending_slot);
                self.crossfade_active = false;
            }
        } else {
            out_l.copy_from_slice(&self.active_out_l);
            out_r.copy_from_slice(&self.active_out_r);
        }

        self.fdl_head = (self.fdl_head + 1) % self.max_partitions;
    }

    pub fn all_states_denormal_free(&self) -> bool {
        for &v in self
            .prev_in_l
            .iter()
            .chain(self.prev_in_r.iter())
            .chain(self.active_out_l.iter())
            .chain(self.active_out_r.iter())
            .chain(self.pending_out_l.iter())
            .chain(self.pending_out_r.iter())
            .chain(self.time_buf.iter())
        {
            if !is_clean_f64(v) {
                return false;
            }
        }
        for frame in self.fdl_l.iter().chain(self.fdl_r.iter()) {
            for c in frame {
                if !is_clean_f64(c.re) || !is_clean_f64(c.im) {
                    return false;
                }
            }
        }
        for c in self.acc_l.iter().chain(self.acc_r.iter()) {
            if !is_clean_f64(c.re) || !is_clean_f64(c.im) {
                return false;
            }
        }
        true
    }
}

#[allow(clippy::too_many_arguments)]
fn convolve_slot(
    plan: &Fft256Plan,
    fdl_l: &[[Complex64; HALF_SPECTRUM_BINS]],
    fdl_r: &[[Complex64; HALF_SPECTRUM_BINS]],
    fdl_head: usize,
    max_partitions: usize,
    slot: &UpolsSlot,
    acc_l: &mut [Complex64; HALF_SPECTRUM_BINS],
    acc_r: &mut [Complex64; HALF_SPECTRUM_BINS],
    fft_scratch: &mut [Complex64; CONVOLVER_FFT_SIZE],
    time_buf: &mut [f64; CONVOLVER_FFT_SIZE],
    out_l: &mut [f64; CONVOLVER_BLOCK_FRAMES],
    out_r: &mut [f64; CONVOLVER_BLOCK_FRAMES],
) {
    if slot.active_partitions == 0 {
        out_l.fill(0.0);
        out_r.fill(0.0);
        return;
    }

    acc_l.fill(Complex64::ZERO);
    acc_r.fill(Complex64::ZERO);

    for p in 0..slot.active_partitions {
        let fdl_idx = (fdl_head + max_partitions - p) % max_partitions;
        let ir_offset = p * HALF_SPECTRUM_BINS;
        let xl = &fdl_l[fdl_idx];
        let xr = &fdl_r[fdl_idx];
        let hl = &slot.bins_l[ir_offset..ir_offset + HALF_SPECTRUM_BINS];
        let hr = &slot.bins_r[ir_offset..ir_offset + HALF_SPECTRUM_BINS];

        for b in 0..HALF_SPECTRUM_BINS {
            acc_l[b] = acc_l[b] + xl[b] * hl[b];
            acc_r[b] = acc_r[b] + xr[b] * hr[b];
        }
    }
    flush_spectrum(acc_l);
    flush_spectrum(acc_r);

    plan.inverse_half_to_real(acc_l, fft_scratch, time_buf);
    for (dst, &src) in out_l
        .iter_mut()
        .zip(time_buf[CONVOLVER_BLOCK_FRAMES..CONVOLVER_FFT_SIZE].iter())
    {
        *dst = if src.is_finite() {
            flush_denormal(src)
        } else {
            0.0
        };
    }

    plan.inverse_half_to_real(acc_r, fft_scratch, time_buf);
    for (dst, &src) in out_r
        .iter_mut()
        .zip(time_buf[CONVOLVER_BLOCK_FRAMES..CONVOLVER_FFT_SIZE].iter())
    {
        *dst = if src.is_finite() {
            flush_denormal(src)
        } else {
            0.0
        };
    }
}

#[inline]
fn flush_spectrum(bins: &mut [Complex64; HALF_SPECTRUM_BINS]) {
    for c in bins.iter_mut() {
        c.re = if c.re.is_finite() {
            flush_denormal(c.re)
        } else {
            0.0
        };
        c.im = if c.im.is_finite() {
            flush_denormal(c.im)
        } else {
            0.0
        };
    }
}

#[inline]
fn is_clean_f64(v: f64) -> bool {
    v.is_finite() && (v == 0.0 || v.abs() >= DENORMAL_FLUSH_THRESHOLD)
}

pub fn convolve_direct_reference(input: &[f32], ir: &[f32]) -> Vec<f64> {
    let mut out = vec![0.0_f64; input.len()];
    for (n, dst) in out.iter_mut().enumerate() {
        let mut sum = 0.0_f64;
        let max_k = ir.len().min(n + 1);
        for k in 0..max_k {
            sum += f64::from(input[n - k]) * f64::from(ir[k]);
        }
        *dst = sum;
    }
    out
}
