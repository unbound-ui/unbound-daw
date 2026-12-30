use std::f64::consts::FRAC_PI_2;

use crate::smoother::flush_denormal;

use super::CabConvolverError;
use super::fft::{CAB_BLOCK_SIZE, CAB_FFT_SIZE, CAB_SPECTRUM_BINS, CabRadix2Fft, Complex};

pub const MAX_PARTITIONS: usize = 192;
pub const MAX_IR_SAMPLES: usize = MAX_PARTITIONS * CAB_BLOCK_SIZE;
pub const HOT_SWAP_CROSSFADE_SAMPLES: usize = 64;

#[derive(Debug, Clone)]
pub struct PartitionedIrSpectrum {
    active_partitions: usize,
    bins: Vec<Complex>,
    sample_rate_hz: u32,
    ir_len_samples: usize,
}

impl PartitionedIrSpectrum {
    pub fn from_mono_ir(
        ir: &[f64],
        sample_rate_hz: u32,
        max_partitions: usize,
    ) -> Result<Self, CabConvolverError> {
        if !(8_000..=192_000).contains(&sample_rate_hz) {
            return Err(CabConvolverError::InvalidSampleRate(sample_rate_hz));
        }
        if max_partitions == 0 || max_partitions > MAX_PARTITIONS {
            return Err(CabConvolverError::InvalidPartitionCount(max_partitions));
        }
        if ir.is_empty() {
            return Err(CabConvolverError::EmptyIr);
        }
        let max_samples = max_partitions * CAB_BLOCK_SIZE;
        if ir.len() > max_samples {
            return Err(CabConvolverError::IrTooLong {
                actual_samples: ir.len(),
                max_samples,
            });
        }
        for (index, &sample) in ir.iter().enumerate() {
            if !sample.is_finite() {
                return Err(CabConvolverError::NonFiniteSample { index });
            }
        }

        let fft = CabRadix2Fft::new(CAB_FFT_SIZE)?;
        let active_partitions = ir.len().div_ceil(CAB_BLOCK_SIZE);
        let mut bins = vec![Complex::ZERO; active_partitions * CAB_SPECTRUM_BINS];
        let mut time_buf = [0.0f64; CAB_FFT_SIZE];
        let mut scratch = [Complex::ZERO; CAB_FFT_SIZE];

        for partition in 0..active_partitions {
            time_buf.fill(0.0);
            let start = partition * CAB_BLOCK_SIZE;
            let end = (start + CAB_BLOCK_SIZE).min(ir.len());
            time_buf[..(end - start)].copy_from_slice(&ir[start..end]);

            let bin_offset = partition * CAB_SPECTRUM_BINS;
            fft.real_forward_into(
                &time_buf,
                &mut scratch,
                &mut bins[bin_offset..bin_offset + CAB_SPECTRUM_BINS],
            );
        }

        Ok(Self {
            active_partitions,
            bins,
            sample_rate_hz,
            ir_len_samples: ir.len(),
        })
    }

    pub fn from_mono_ir_f32(
        ir: &[f32],
        sample_rate_hz: u32,
        max_partitions: usize,
    ) -> Result<Self, CabConvolverError> {
        let mut ir_f64 = Vec::with_capacity(ir.len());
        for (index, &sample) in ir.iter().enumerate() {
            let v = f64::from(sample);
            if !v.is_finite() {
                return Err(CabConvolverError::NonFiniteSample { index });
            }
            ir_f64.push(v);
        }
        Self::from_mono_ir(&ir_f64, sample_rate_hz, max_partitions)
    }

    pub fn active_partitions(&self) -> usize {
        self.active_partitions
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn ir_len_samples(&self) -> usize {
        self.ir_len_samples
    }

    pub(crate) fn bins(&self) -> &[Complex] {
        &self.bins
    }
}

#[derive(Debug, Clone)]
struct IrSlot {
    active_partitions: usize,
    bins: Vec<Complex>,
}

impl IrSlot {
    fn new(max_partitions: usize) -> Self {
        Self {
            active_partitions: 0,
            bins: vec![Complex::ZERO; max_partitions * CAB_SPECTRUM_BINS],
        }
    }

    fn load_from(&mut self, spectrum: &PartitionedIrSpectrum) {
        let count = spectrum.active_partitions() * CAB_SPECTRUM_BINS;
        self.bins[..count].copy_from_slice(&spectrum.bins()[..count]);
        self.active_partitions = spectrum.active_partitions();
    }
}

#[derive(Debug, Clone)]
pub struct PartitionedCabConvolver {
    max_partitions: usize,
    fft: CabRadix2Fft,
    prev_input: [f64; CAB_BLOCK_SIZE],
    time_in: [f64; CAB_FFT_SIZE],
    fft_scratch: [Complex; CAB_FFT_SIZE],
    accum_bins: [Complex; CAB_SPECTRUM_BINS],
    time_out_active: [f64; CAB_FFT_SIZE],
    time_out_pending: [f64; CAB_FFT_SIZE],
    f32_in_scratch: [f64; CAB_BLOCK_SIZE],
    f32_out_scratch: [f64; CAB_BLOCK_SIZE],
    fdl: Vec<Complex>,
    fdl_head: usize,
    slots: [IrSlot; 2],
    active_slot: usize,
    swap_pending: bool,
    crossfade_old: [f64; HOT_SWAP_CROSSFADE_SAMPLES],
    crossfade_new: [f64; HOT_SWAP_CROSSFADE_SAMPLES],
}

impl PartitionedCabConvolver {
    pub fn new(max_partitions: usize) -> Result<Self, CabConvolverError> {
        if max_partitions == 0 || max_partitions > MAX_PARTITIONS {
            return Err(CabConvolverError::InvalidPartitionCount(max_partitions));
        }

        let fft = CabRadix2Fft::new(CAB_FFT_SIZE)?;
        let mut crossfade_old = [0.0f64; HOT_SWAP_CROSSFADE_SAMPLES];
        let mut crossfade_new = [0.0f64; HOT_SWAP_CROSSFADE_SAMPLES];
        let denom = (HOT_SWAP_CROSSFADE_SAMPLES as f64) + 1.0;
        for i in 0..HOT_SWAP_CROSSFADE_SAMPLES {
            let t = ((i as f64) + 1.0) / denom;
            let angle = t * FRAC_PI_2;
            let (sin_v, cos_v) = angle.sin_cos();
            crossfade_old[i] = cos_v;
            crossfade_new[i] = sin_v;
        }

        Ok(Self {
            max_partitions,
            fft,
            prev_input: [0.0; CAB_BLOCK_SIZE],
            time_in: [0.0; CAB_FFT_SIZE],
            fft_scratch: [Complex::ZERO; CAB_FFT_SIZE],
            accum_bins: [Complex::ZERO; CAB_SPECTRUM_BINS],
            time_out_active: [0.0; CAB_FFT_SIZE],
            time_out_pending: [0.0; CAB_FFT_SIZE],
            f32_in_scratch: [0.0; CAB_BLOCK_SIZE],
            f32_out_scratch: [0.0; CAB_BLOCK_SIZE],
            fdl: vec![Complex::ZERO; max_partitions * CAB_SPECTRUM_BINS],
            fdl_head: 0,
            slots: [IrSlot::new(max_partitions), IrSlot::new(max_partitions)],
            active_slot: 0,
            swap_pending: false,
            crossfade_old,
            crossfade_new,
        })
    }

    pub fn max_partitions(&self) -> usize {
        self.max_partitions
    }

    pub fn active_partitions(&self) -> usize {
        self.slots[self.active_slot].active_partitions
    }

    pub fn latency_samples(&self) -> usize {
        0
    }

    pub fn has_pending_swap(&self) -> bool {
        self.swap_pending
    }

    pub fn load_ir_immediate(
        &mut self,
        spectrum: &PartitionedIrSpectrum,
    ) -> Result<(), CabConvolverError> {
        if spectrum.active_partitions() > self.max_partitions {
            return Err(CabConvolverError::PartitionCapacityExceeded {
                actual: spectrum.active_partitions(),
                capacity: self.max_partitions,
            });
        }
        self.slots[self.active_slot].load_from(spectrum);
        self.swap_pending = false;
        Ok(())
    }

    pub fn stage_ir_hot_swap(
        &mut self,
        spectrum: &PartitionedIrSpectrum,
    ) -> Result<(), CabConvolverError> {
        if spectrum.active_partitions() > self.max_partitions {
            return Err(CabConvolverError::PartitionCapacityExceeded {
                actual: spectrum.active_partitions(),
                capacity: self.max_partitions,
            });
        }
        let pending_slot = 1 - self.active_slot;
        self.slots[pending_slot].load_from(spectrum);
        self.swap_pending = true;
        Ok(())
    }

    pub fn load_mono_ir_immediate(
        &mut self,
        ir: &[f64],
        sample_rate_hz: u32,
    ) -> Result<(), CabConvolverError> {
        let spectrum =
            PartitionedIrSpectrum::from_mono_ir(ir, sample_rate_hz, self.max_partitions)?;
        self.load_ir_immediate(&spectrum)
    }

    pub fn reset(&mut self) {
        self.prev_input.fill(0.0);
        self.time_in.fill(0.0);
        self.fft_scratch.fill(Complex::ZERO);
        self.accum_bins.fill(Complex::ZERO);
        self.time_out_active.fill(0.0);
        self.time_out_pending.fill(0.0);
        self.fdl.fill(Complex::ZERO);
        self.fdl_head = 0;
        self.swap_pending = false;
    }

    pub fn process_block_128(
        &mut self,
        input: &[f64; CAB_BLOCK_SIZE],
        output: &mut [f64; CAB_BLOCK_SIZE],
    ) {
        self.time_in[..CAB_BLOCK_SIZE].copy_from_slice(&self.prev_input);
        for i in 0..CAB_BLOCK_SIZE {
            let s = if input[i].is_finite() {
                flush_denormal(input[i])
            } else {
                0.0
            };
            self.time_in[CAB_BLOCK_SIZE + i] = s;
            self.prev_input[i] = s;
        }

        let fdl_offset = self.fdl_head * CAB_SPECTRUM_BINS;
        self.fft.real_forward_into(
            &self.time_in,
            &mut self.fft_scratch,
            &mut self.fdl[fdl_offset..fdl_offset + CAB_SPECTRUM_BINS],
        );

        let active_idx = self.active_slot;
        self.convolve_slot_to_active_out(active_idx);

        if self.swap_pending {
            let pending_idx = 1 - active_idx;
            self.convolve_slot_to_pending_out(pending_idx);

            for i in 0..HOT_SWAP_CROSSFADE_SAMPLES {
                let old_s = self.time_out_active[CAB_BLOCK_SIZE + i];
                let new_s = self.time_out_pending[CAB_BLOCK_SIZE + i];
                let mixed = old_s * self.crossfade_old[i] + new_s * self.crossfade_new[i];
                output[i] = flush_denormal(mixed);
            }
            for i in HOT_SWAP_CROSSFADE_SAMPLES..CAB_BLOCK_SIZE {
                output[i] = flush_denormal(self.time_out_pending[CAB_BLOCK_SIZE + i]);
            }

            self.active_slot = pending_idx;
            self.swap_pending = false;
        } else {
            for i in 0..CAB_BLOCK_SIZE {
                output[i] = flush_denormal(self.time_out_active[CAB_BLOCK_SIZE + i]);
            }
        }

        self.fdl_head += 1;
        if self.fdl_head == self.max_partitions {
            self.fdl_head = 0;
        }
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), CabConvolverError> {
        if input.len() != output.len() {
            return Err(CabConvolverError::BlockLengthMismatch {
                input_len: input.len(),
                output_len: output.len(),
            });
        }
        if !input.len().is_multiple_of(CAB_BLOCK_SIZE) {
            return Err(CabConvolverError::InvalidBlockLength(input.len()));
        }

        let mut offset = 0usize;
        while offset < input.len() {
            let mut in_block = [0.0f64; CAB_BLOCK_SIZE];
            let mut out_block = [0.0f64; CAB_BLOCK_SIZE];
            in_block.copy_from_slice(&input[offset..offset + CAB_BLOCK_SIZE]);
            self.process_block_128(&in_block, &mut out_block);
            output[offset..offset + CAB_BLOCK_SIZE].copy_from_slice(&out_block);
            offset += CAB_BLOCK_SIZE;
        }

        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), CabConvolverError> {
        if input.len() != output.len() {
            return Err(CabConvolverError::BlockLengthMismatch {
                input_len: input.len(),
                output_len: output.len(),
            });
        }
        if !input.len().is_multiple_of(CAB_BLOCK_SIZE) {
            return Err(CabConvolverError::InvalidBlockLength(input.len()));
        }

        let mut offset = 0usize;
        while offset < input.len() {
            for i in 0..CAB_BLOCK_SIZE {
                let v = input[offset + i];
                self.f32_in_scratch[i] = if v.is_finite() { f64::from(v) } else { 0.0 };
            }
            let in_block = self.f32_in_scratch;
            let mut out_block = [0.0f64; CAB_BLOCK_SIZE];
            self.process_block_128(&in_block, &mut out_block);
            self.f32_out_scratch = out_block;
            for i in 0..CAB_BLOCK_SIZE {
                output[offset + i] = self.f32_out_scratch[i] as f32;
            }
            offset += CAB_BLOCK_SIZE;
        }

        Ok(())
    }

    pub fn process_offline(&mut self, input: &[f64]) -> Vec<f64> {
        if input.is_empty() {
            return Vec::new();
        }
        let padded_len = input.len().div_ceil(CAB_BLOCK_SIZE) * CAB_BLOCK_SIZE;
        let mut output = vec![0.0f64; padded_len];
        let mut in_block = [0.0f64; CAB_BLOCK_SIZE];
        let mut out_block = [0.0f64; CAB_BLOCK_SIZE];

        let mut offset = 0usize;
        while offset < padded_len {
            in_block.fill(0.0);
            let avail = input.len().saturating_sub(offset).min(CAB_BLOCK_SIZE);
            if avail > 0 {
                in_block[..avail].copy_from_slice(&input[offset..offset + avail]);
            }
            self.process_block_128(&in_block, &mut out_block);
            output[offset..offset + CAB_BLOCK_SIZE].copy_from_slice(&out_block);
            offset += CAB_BLOCK_SIZE;
        }
        output.truncate(input.len());
        output
    }

    fn convolve_slot_to_active_out(&mut self, slot_idx: usize) {
        let active_parts = self.slots[slot_idx].active_partitions;
        if active_parts == 0 {
            self.time_out_active.fill(0.0);
            return;
        }

        self.accum_bins.fill(Complex::ZERO);
        let max_p = self.max_partitions;
        let head = self.fdl_head;
        let ir_bins = &self.slots[slot_idx].bins;

        for p in 0..active_parts {
            let fdl_idx = if head >= p {
                head - p
            } else {
                head + max_p - p
            };
            let fdl_base = fdl_idx * CAB_SPECTRUM_BINS;
            let ir_base = p * CAB_SPECTRUM_BINS;
            let x_slice = &self.fdl[fdl_base..fdl_base + CAB_SPECTRUM_BINS];
            let h_slice = &ir_bins[ir_base..ir_base + CAB_SPECTRUM_BINS];
            for k in 0..CAB_SPECTRUM_BINS {
                let prod = x_slice[k] * h_slice[k];
                self.accum_bins[k].re += prod.re;
                self.accum_bins[k].im += prod.im;
            }
        }

        self.fft.real_inverse_from(
            &self.accum_bins,
            &mut self.fft_scratch,
            &mut self.time_out_active,
        );
    }

    fn convolve_slot_to_pending_out(&mut self, slot_idx: usize) {
        let active_parts = self.slots[slot_idx].active_partitions;
        if active_parts == 0 {
            self.time_out_pending.fill(0.0);
            return;
        }

        self.accum_bins.fill(Complex::ZERO);
        let max_p = self.max_partitions;
        let head = self.fdl_head;
        let ir_bins = &self.slots[slot_idx].bins;

        for p in 0..active_parts {
            let fdl_idx = if head >= p {
                head - p
            } else {
                head + max_p - p
            };
            let fdl_base = fdl_idx * CAB_SPECTRUM_BINS;
            let ir_base = p * CAB_SPECTRUM_BINS;
            let x_slice = &self.fdl[fdl_base..fdl_base + CAB_SPECTRUM_BINS];
            let h_slice = &ir_bins[ir_base..ir_base + CAB_SPECTRUM_BINS];
            for k in 0..CAB_SPECTRUM_BINS {
                let prod = x_slice[k] * h_slice[k];
                self.accum_bins[k].re += prod.re;
                self.accum_bins[k].im += prod.im;
            }
        }

        self.fft.real_inverse_from(
            &self.accum_bins,
            &mut self.fft_scratch,
            &mut self.time_out_pending,
        );
    }
}

#[derive(Debug, Clone)]
pub struct StereoPartitionedCabConvolver {
    left: PartitionedCabConvolver,
    right: PartitionedCabConvolver,
}

impl StereoPartitionedCabConvolver {
    pub fn new(max_partitions: usize) -> Result<Self, CabConvolverError> {
        Ok(Self {
            left: PartitionedCabConvolver::new(max_partitions)?,
            right: PartitionedCabConvolver::new(max_partitions)?,
        })
    }

    pub fn latency_samples(&self) -> usize {
        0
    }

    pub fn load_mono_spectrum_immediate(
        &mut self,
        spectrum: &PartitionedIrSpectrum,
    ) -> Result<(), CabConvolverError> {
        self.left.load_ir_immediate(spectrum)?;
        self.right.load_ir_immediate(spectrum)
    }

    pub fn load_stereo_spectrum_immediate(
        &mut self,
        left_spectrum: &PartitionedIrSpectrum,
        right_spectrum: &PartitionedIrSpectrum,
    ) -> Result<(), CabConvolverError> {
        self.left.load_ir_immediate(left_spectrum)?;
        self.right.load_ir_immediate(right_spectrum)
    }

    pub fn stage_mono_spectrum_hot_swap(
        &mut self,
        spectrum: &PartitionedIrSpectrum,
    ) -> Result<(), CabConvolverError> {
        self.left.stage_ir_hot_swap(spectrum)?;
        self.right.stage_ir_hot_swap(spectrum)
    }

    pub fn stage_stereo_spectrum_hot_swap(
        &mut self,
        left_spectrum: &PartitionedIrSpectrum,
        right_spectrum: &PartitionedIrSpectrum,
    ) -> Result<(), CabConvolverError> {
        self.left.stage_ir_hot_swap(left_spectrum)?;
        self.right.stage_ir_hot_swap(right_spectrum)
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_stereo_block(
        &mut self,
        in_left: &[f64],
        in_right: &[f64],
        out_left: &mut [f64],
        out_right: &mut [f64],
    ) -> Result<(), CabConvolverError> {
        self.left.process_block(in_left, out_left)?;
        self.right.process_block(in_right, out_right)
    }
}
