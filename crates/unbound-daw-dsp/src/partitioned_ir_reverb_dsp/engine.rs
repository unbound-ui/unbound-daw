use std::f64::consts::FRAC_PI_2;

use serde::{Deserialize, Serialize};
use unbound_daw_core::convolution_reverb_studio::{IrChannelTopology, ReverbSendModParams};

use crate::partitioned_ir_reverb_dsp::error::{
    MAX_MAX_IR_SECONDS, MAX_SAMPLE_RATE_HZ, MIN_MAX_IR_SECONDS, MIN_SAMPLE_RATE_HZ,
    PartitionedReverbError,
};
use crate::partitioned_ir_reverb_dsp::fft::{Complex64, Radix2FftPlan};
use crate::partitioned_ir_reverb_dsp::partition::{
    HEAD_BLOCK_SIZE, MAX_SUPPORTED_IR_FRAMES, PartitionPlan, PreparedIrPartitionSet,
    STAGE_BLOCK_SIZES, STAGE_COUNT,
};
use crate::partitioned_ir_reverb_dsp::post_fx::{
    WetModulationChain, linear_to_db_f32, sanitize_f32, sanitize_f64,
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ReverbTelemetrySnapshot {
    pub wet_peak_l_db: f32,
    pub wet_peak_r_db: f32,
    pub ducking_gain_reduction_db: f32,
    pub active_crossfade_norm: f32,
    pub active_ir_frames: usize,
    pub cpu_load_pct: f32,
}

impl Default for ReverbTelemetrySnapshot {
    fn default() -> Self {
        Self {
            wet_peak_l_db: -120.0,
            wet_peak_r_db: -120.0,
            ducking_gain_reduction_db: 0.0,
            active_crossfade_norm: 0.0,
            active_ir_frames: 0,
            cpu_load_pct: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
struct StageFdl {
    block_size: usize,
    half_bins: usize,
    capacity: usize,
    fft: Radix2FftPlan,
    fdl_l: Vec<Complex64>,
    fdl_r: Vec<Complex64>,
    fdl_head: usize,
    input_overlap_l: Vec<f64>,
    input_overlap_r: Vec<f64>,
    accum_pos: usize,
    scratch_fft: Vec<Complex64>,
    scratch_spec_l: Vec<Complex64>,
    scratch_spec_r: Vec<Complex64>,
    scratch_time: Vec<f64>,
}

impl StageFdl {
    fn new(stage: usize, max_partitions: usize) -> Result<Self, PartitionedReverbError> {
        let block_size = STAGE_BLOCK_SIZES[stage];
        let fft_size = block_size * 2;
        let half_bins = block_size + 1;
        let capacity = max_partitions.max(1);
        let fft = Radix2FftPlan::new(fft_size)?;
        let total_bins = capacity * half_bins;

        Ok(Self {
            block_size,
            half_bins,
            capacity,
            fft,
            fdl_l: vec![Complex64::ZERO; total_bins],
            fdl_r: vec![Complex64::ZERO; total_bins],
            fdl_head: 0,
            input_overlap_l: vec![0.0; fft_size],
            input_overlap_r: vec![0.0; fft_size],
            accum_pos: 0,
            scratch_fft: vec![Complex64::ZERO; fft_size],
            scratch_spec_l: vec![Complex64::ZERO; half_bins],
            scratch_spec_r: vec![Complex64::ZERO; half_bins],
            scratch_time: vec![0.0; fft_size],
        })
    }

    fn reset(&mut self) {
        self.fdl_l.fill(Complex64::ZERO);
        self.fdl_r.fill(Complex64::ZERO);
        self.fdl_head = 0;
        self.input_overlap_l.fill(0.0);
        self.input_overlap_r.fill(0.0);
        self.accum_pos = 0;
        self.scratch_fft.fill(Complex64::ZERO);
        self.scratch_spec_l.fill(Complex64::ZERO);
        self.scratch_spec_r.fill(Complex64::ZERO);
        self.scratch_time.fill(0.0);
    }

    fn push_current_overlap(&mut self) {
        self.fdl_head = (self.fdl_head + 1) % self.capacity;
        let start = self.fdl_head * self.half_bins;
        let end = start + self.half_bins;
        self.fft.forward_real_to_half(
            &self.input_overlap_l,
            &mut self.scratch_fft,
            &mut self.fdl_l[start..end],
        );
        self.fft.forward_real_to_half(
            &self.input_overlap_r,
            &mut self.scratch_fft,
            &mut self.fdl_r[start..end],
        );
    }

    fn convolve_slot_partitions(
        &mut self,
        ir: &PreparedIrPartitionSet,
        stage: usize,
        start_partition: usize,
        fdl_delay_bias: usize,
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) {
        let ir_stage = &ir.stages[stage];
        let count = ir_stage.partition_count.min(self.capacity);
        if count <= start_partition || ir_stage.half_bins != self.half_bins {
            out_l.fill(0.0);
            out_r.fill(0.0);
            return;
        }

        self.scratch_spec_l.fill(Complex64::ZERO);
        self.scratch_spec_r.fill(Complex64::ZERO);

        for p in start_partition..count {
            let fdl_delay = p - fdl_delay_bias;
            if fdl_delay >= self.capacity {
                continue;
            }
            let fdl_idx = (self.fdl_head + self.capacity - fdl_delay) % self.capacity;
            let fdl_start = fdl_idx * self.half_bins;
            let fdl_end = fdl_start + self.half_bins;
            let xl = &self.fdl_l[fdl_start..fdl_end];
            let xr = &self.fdl_r[fdl_start..fdl_end];

            let p_start = p * self.half_bins;
            let p_end = p_start + self.half_bins;
            if p_end > ir_stage.ll.len() {
                continue;
            }
            let h_ll = &ir_stage.ll[p_start..p_end];

            match ir.topology {
                IrChannelTopology::Mono => {
                    for k in 0..self.half_bins {
                        self.scratch_spec_l[k].mac(xl[k], h_ll[k]);
                        self.scratch_spec_r[k].mac(xr[k], h_ll[k]);
                    }
                }
                IrChannelTopology::Stereo => {
                    if p_end > ir_stage.rr.len() {
                        continue;
                    }
                    let h_rr = &ir_stage.rr[p_start..p_end];
                    for k in 0..self.half_bins {
                        self.scratch_spec_l[k].mac(xl[k], h_ll[k]);
                        self.scratch_spec_r[k].mac(xr[k], h_rr[k]);
                    }
                }
                IrChannelTopology::TrueStereo4Ch => {
                    if p_end > ir_stage.lr.len()
                        || p_end > ir_stage.rl.len()
                        || p_end > ir_stage.rr.len()
                    {
                        continue;
                    }
                    let h_lr = &ir_stage.lr[p_start..p_end];
                    let h_rl = &ir_stage.rl[p_start..p_end];
                    let h_rr = &ir_stage.rr[p_start..p_end];
                    for k in 0..self.half_bins {
                        self.scratch_spec_l[k].mac(xl[k], h_ll[k]);
                        self.scratch_spec_l[k].mac(xr[k], h_rl[k]);
                        self.scratch_spec_r[k].mac(xl[k], h_lr[k]);
                        self.scratch_spec_r[k].mac(xr[k], h_rr[k]);
                    }
                }
            }
        }

        self.fft.inverse_half_to_real(
            &self.scratch_spec_l,
            &mut self.scratch_fft,
            &mut self.scratch_time,
        );
        let b = self.block_size;
        out_l[..b].copy_from_slice(&self.scratch_time[b..(2 * b)]);

        self.fft.inverse_half_to_real(
            &self.scratch_spec_r,
            &mut self.scratch_fft,
            &mut self.scratch_time,
        );
        out_r[..b].copy_from_slice(&self.scratch_time[b..(2 * b)]);
    }
}

#[derive(Debug, Clone)]
struct SlotStageOutputs {
    out_l: [Vec<f64>; STAGE_COUNT],
    out_r: [Vec<f64>; STAGE_COUNT],
}

impl SlotStageOutputs {
    fn new() -> Self {
        Self {
            out_l: [
                vec![0.0; STAGE_BLOCK_SIZES[0]],
                vec![0.0; STAGE_BLOCK_SIZES[1]],
                vec![0.0; STAGE_BLOCK_SIZES[2]],
                vec![0.0; STAGE_BLOCK_SIZES[3]],
            ],
            out_r: [
                vec![0.0; STAGE_BLOCK_SIZES[0]],
                vec![0.0; STAGE_BLOCK_SIZES[1]],
                vec![0.0; STAGE_BLOCK_SIZES[2]],
                vec![0.0; STAGE_BLOCK_SIZES[3]],
            ],
        }
    }

    fn reset(&mut self) {
        for s in 0..STAGE_COUNT {
            self.out_l[s].fill(0.0);
            self.out_r[s].fill(0.0);
        }
    }
}

#[derive(Debug, Clone)]
pub struct PartitionedIrReverbEngine {
    sample_rate: u32,
    max_ir_frames: usize,
    stages: [StageFdl; STAGE_COUNT],
    slots: [Option<PreparedIrPartitionSet>; 2],
    slot_outputs: [SlotStageOutputs; 2],
    active_slot: Option<usize>,
    incoming_slot: Option<usize>,
    crossfade_pos: usize,
    crossfade_len: usize,
    sample_counter: u64,
    post_fx: WetModulationChain,
    telemetry: ReverbTelemetrySnapshot,
}

impl PartitionedIrReverbEngine {
    pub fn new(sample_rate: u32, max_ir_seconds: f32) -> Result<Self, PartitionedReverbError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate) {
            return Err(PartitionedReverbError::InvalidSampleRate(sample_rate));
        }
        if !max_ir_seconds.is_finite()
            || !(MIN_MAX_IR_SECONDS..=MAX_MAX_IR_SECONDS).contains(&max_ir_seconds)
        {
            return Err(PartitionedReverbError::InvalidMaxIrSeconds(max_ir_seconds));
        }

        let requested_frames = ((f64::from(sample_rate) * f64::from(max_ir_seconds)).ceil()
            as usize)
            .max(HEAD_BLOCK_SIZE);
        let max_ir_frames = requested_frames.min(MAX_SUPPORTED_IR_FRAMES);
        let max_plan = PartitionPlan::from_ir_frames(max_ir_frames);

        let stage0 = StageFdl::new(0, max_plan.stage_partition_counts[0].max(1))?;
        let stage1 = StageFdl::new(1, max_plan.stage_partition_counts[1].max(1))?;
        let stage2 = StageFdl::new(2, max_plan.stage_partition_counts[2].max(1))?;
        let stage3 = StageFdl::new(3, max_plan.stage_partition_counts[3].max(1))?;

        Ok(Self {
            sample_rate,
            max_ir_frames,
            stages: [stage0, stage1, stage2, stage3],
            slots: [None, None],
            slot_outputs: [SlotStageOutputs::new(), SlotStageOutputs::new()],
            active_slot: None,
            incoming_slot: None,
            crossfade_pos: 0,
            crossfade_len: 0,
            sample_counter: 0,
            post_fx: WetModulationChain::new(sample_rate),
            telemetry: ReverbTelemetrySnapshot::default(),
        })
    }

    #[must_use]
    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    #[must_use]
    pub const fn max_ir_frames(&self) -> usize {
        self.max_ir_frames
    }

    #[must_use]
    pub fn active_plan(&self) -> Option<PartitionPlan> {
        let slot_idx = self.incoming_slot.or(self.active_slot)?;
        self.slots[slot_idx].as_ref().map(|ir| ir.plan)
    }

    pub fn try_stage_next_ir(
        &mut self,
        next_ir: PreparedIrPartitionSet,
        crossfade_ms: f32,
    ) -> Result<(), PartitionedReverbError> {
        if next_ir.sample_rate != self.sample_rate {
            return Err(PartitionedReverbError::SampleRateMismatch {
                engine_sr: self.sample_rate,
                ir_sr: next_ir.sample_rate,
            });
        }
        if next_ir.plan.total_frames > self.max_ir_frames {
            return Err(PartitionedReverbError::IrTooLong {
                frames: next_ir.plan.total_frames,
                max_frames: self.max_ir_frames,
            });
        }
        self.stage_next_ir(next_ir, crossfade_ms);
        Ok(())
    }

    pub fn stage_next_ir(&mut self, next_ir: PreparedIrPartitionSet, crossfade_ms: f32) {
        let safe_ms = if crossfade_ms.is_finite() {
            crossfade_ms.clamp(0.0, 2_000.0)
        } else {
            0.0
        };
        let fade_samples =
            ((f64::from(safe_ms) * 0.001 * f64::from(self.sample_rate)).round()) as usize;

        match self.active_slot {
            None => {
                self.slots[0] = Some(next_ir);
                self.active_slot = Some(0);
                self.incoming_slot = None;
                self.crossfade_pos = 0;
                self.crossfade_len = 0;
                self.prime_slot_outputs(0);
            }
            Some(current_idx) => {
                let target_idx = 1 - current_idx;
                self.slots[target_idx] = Some(next_ir);
                self.prime_slot_outputs(target_idx);
                if fade_samples == 0 {
                    self.active_slot = Some(target_idx);
                    self.incoming_slot = None;
                    self.crossfade_pos = 0;
                    self.crossfade_len = 0;
                } else {
                    self.incoming_slot = Some(target_idx);
                    self.crossfade_pos = 0;
                    self.crossfade_len = fade_samples;
                }
            }
        }
        self.update_static_telemetry();
    }

    pub fn set_mod_params(&mut self, params: &ReverbSendModParams) {
        self.post_fx.set_params(params);
        self.update_static_telemetry();
    }

    pub fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
        self.slot_outputs[0].reset();
        self.slot_outputs[1].reset();
        if let Some(inc) = self.incoming_slot {
            self.active_slot = Some(inc);
            self.incoming_slot = None;
        }
        self.crossfade_pos = 0;
        self.crossfade_len = 0;
        self.sample_counter = 0;
        self.post_fx.reset();
        self.telemetry.wet_peak_l_db = -120.0;
        self.telemetry.wet_peak_r_db = -120.0;
        self.telemetry.ducking_gain_reduction_db = 0.0;
        self.telemetry.active_crossfade_norm = 0.0;
        self.update_static_telemetry();
    }

    #[must_use]
    pub fn telemetry_snapshot(&self) -> ReverbTelemetrySnapshot {
        self.telemetry
    }

    pub fn process_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let frames = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        if frames == 0 {
            return;
        }

        let mut wet_peak_l = 0.0_f64;
        let mut wet_peak_r = 0.0_f64;
        let mut offset = 0_usize;

        while offset < frames {
            let head_pos = (self.sample_counter as usize) % HEAD_BLOCK_SIZE;
            let remaining = frames - offset;
            if head_pos == 0 && remaining >= HEAD_BLOCK_SIZE {
                self.process_aligned_head_block(
                    &in_l[offset..offset + HEAD_BLOCK_SIZE],
                    &in_r[offset..offset + HEAD_BLOCK_SIZE],
                    &mut out_l[offset..offset + HEAD_BLOCK_SIZE],
                    &mut out_r[offset..offset + HEAD_BLOCK_SIZE],
                    &mut wet_peak_l,
                    &mut wet_peak_r,
                );
                offset += HEAD_BLOCK_SIZE;
            } else {
                let chunk = (HEAD_BLOCK_SIZE - head_pos).min(remaining);
                self.process_unaligned_head_chunk(
                    head_pos,
                    &in_l[offset..offset + chunk],
                    &in_r[offset..offset + chunk],
                    &mut out_l[offset..offset + chunk],
                    &mut out_r[offset..offset + chunk],
                    &mut wet_peak_l,
                    &mut wet_peak_r,
                );
                offset += chunk;
            }
        }

        self.telemetry.wet_peak_l_db = linear_to_db_f32(wet_peak_l);
        self.telemetry.wet_peak_r_db = linear_to_db_f32(wet_peak_r);
        self.telemetry.ducking_gain_reduction_db = self.post_fx.ducking_gain_reduction_db();
        self.telemetry.active_crossfade_norm =
            if self.incoming_slot.is_some() && self.crossfade_len > 0 {
                ((self.crossfade_pos as f64) / (self.crossfade_len as f64)).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };
        self.update_static_telemetry();
    }

    fn process_aligned_head_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        wet_peak_l: &mut f64,
        wet_peak_r: &mut f64,
    ) {
        for i in 0..HEAD_BLOCK_SIZE {
            self.stages[0].input_overlap_l[HEAD_BLOCK_SIZE + i] = sanitize_f64(f64::from(in_l[i]));
            self.stages[0].input_overlap_r[HEAD_BLOCK_SIZE + i] = sanitize_f64(f64::from(in_r[i]));
        }

        self.stages[0].push_current_overlap();

        if let Some(a_idx) = self.active_slot {
            self.convolve_stage_for_slot(0, a_idx, 0, 0);
        }
        if let Some(b_idx) = self.incoming_slot {
            self.convolve_stage_for_slot(0, b_idx, 0, 0);
        }

        for i in 0..HEAD_BLOCK_SIZE {
            let global_n = (self.sample_counter as usize) + i;
            let dry_l = self.stages[0].input_overlap_l[HEAD_BLOCK_SIZE + i];
            let dry_r = self.stages[0].input_overlap_r[HEAD_BLOCK_SIZE + i];

            let (wet_l, wet_r) = self.mix_slots_at_sample(i, global_n, false);
            let (ol, or, post_wl, post_wr) =
                self.post_fx.process_sample(dry_l, dry_r, wet_l, wet_r);

            *wet_peak_l = wet_peak_l.max(post_wl.abs());
            *wet_peak_r = wet_peak_r.max(post_wr.abs());
            out_l[i] = sanitize_f32(ol as f32);
            out_r[i] = sanitize_f32(or as f32);
        }

        self.sample_counter += HEAD_BLOCK_SIZE as u64;
        self.push_head_block_to_tail_stages();
        self.stages[0]
            .input_overlap_l
            .copy_within(HEAD_BLOCK_SIZE..(2 * HEAD_BLOCK_SIZE), 0);
        self.stages[0]
            .input_overlap_r
            .copy_within(HEAD_BLOCK_SIZE..(2 * HEAD_BLOCK_SIZE), 0);
    }

    #[allow(clippy::too_many_arguments)]
    fn process_unaligned_head_chunk(
        &mut self,
        head_pos: usize,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        wet_peak_l: &mut f64,
        wet_peak_r: &mut f64,
    ) {
        if head_pos == 0 {
            if let Some(a_idx) = self.active_slot {
                self.convolve_stage_for_slot(0, a_idx, 1, 1);
            }
            if let Some(b_idx) = self.incoming_slot {
                self.convolve_stage_for_slot(0, b_idx, 1, 1);
            }
        }

        let chunk = in_l.len();
        for i in 0..chunk {
            let pos = head_pos + i;
            let global_n = (self.sample_counter as usize) + i;
            let dry_l = sanitize_f64(f64::from(in_l[i]));
            let dry_r = sanitize_f64(f64::from(in_r[i]));

            self.stages[0].input_overlap_l[HEAD_BLOCK_SIZE + pos] = dry_l;
            self.stages[0].input_overlap_r[HEAD_BLOCK_SIZE + pos] = dry_r;

            let (wet_l, wet_r) = self.mix_slots_at_sample(pos, global_n, true);
            let (ol, or, post_wl, post_wr) =
                self.post_fx.process_sample(dry_l, dry_r, wet_l, wet_r);

            *wet_peak_l = wet_peak_l.max(post_wl.abs());
            *wet_peak_r = wet_peak_r.max(post_wr.abs());
            out_l[i] = sanitize_f32(ol as f32);
            out_r[i] = sanitize_f32(or as f32);
        }

        self.sample_counter += chunk as u64;
        if head_pos + chunk == HEAD_BLOCK_SIZE {
            self.stages[0].push_current_overlap();
            self.push_head_block_to_tail_stages();
            self.stages[0]
                .input_overlap_l
                .copy_within(HEAD_BLOCK_SIZE..(2 * HEAD_BLOCK_SIZE), 0);
            self.stages[0]
                .input_overlap_r
                .copy_within(HEAD_BLOCK_SIZE..(2 * HEAD_BLOCK_SIZE), 0);
        }
    }

    fn mix_slots_at_sample(
        &mut self,
        head_idx: usize,
        global_n: usize,
        add_direct_head_p0: bool,
    ) -> (f64, f64) {
        let Some(a_idx) = self.active_slot else {
            return (0.0, 0.0);
        };
        let (a_l, a_r) = self.sum_slot_stages(a_idx, head_idx, global_n, add_direct_head_p0);

        let Some(b_idx) = self.incoming_slot else {
            return (a_l, a_r);
        };
        let (b_l, b_r) = self.sum_slot_stages(b_idx, head_idx, global_n, add_direct_head_p0);

        if self.crossfade_len == 0 {
            self.active_slot = Some(b_idx);
            self.incoming_slot = None;
            return (b_l, b_r);
        }

        let u = ((self.crossfade_pos as f64) / (self.crossfade_len as f64)).clamp(0.0, 1.0);
        let angle = u * FRAC_PI_2;
        let g_out = angle.cos();
        let g_in = angle.sin();
        let mixed_l = a_l * g_out + b_l * g_in;
        let mixed_r = a_r * g_out + b_r * g_in;

        self.crossfade_pos += 1;
        if self.crossfade_pos >= self.crossfade_len {
            self.active_slot = Some(b_idx);
            self.incoming_slot = None;
            self.crossfade_pos = 0;
            self.crossfade_len = 0;
        }
        (mixed_l, mixed_r)
    }

    fn sum_slot_stages(
        &self,
        slot_idx: usize,
        head_idx: usize,
        global_n: usize,
        add_direct_head_p0: bool,
    ) -> (f64, f64) {
        let outs = &self.slot_outputs[slot_idx];
        let mut wl = outs.out_l[0][head_idx]
            + outs.out_l[1][global_n % STAGE_BLOCK_SIZES[1]]
            + outs.out_l[2][global_n % STAGE_BLOCK_SIZES[2]]
            + outs.out_l[3][global_n % STAGE_BLOCK_SIZES[3]];
        let mut wr = outs.out_r[0][head_idx]
            + outs.out_r[1][global_n % STAGE_BLOCK_SIZES[1]]
            + outs.out_r[2][global_n % STAGE_BLOCK_SIZES[2]]
            + outs.out_r[3][global_n % STAGE_BLOCK_SIZES[3]];

        if add_direct_head_p0 && let Some(ir) = self.slots[slot_idx].as_ref() {
            let base = HEAD_BLOCK_SIZE + head_idx;
            let in_l = &self.stages[0].input_overlap_l;
            let in_r = &self.stages[0].input_overlap_r;
            match ir.topology {
                IrChannelTopology::Mono => {
                    for k in 0..HEAD_BLOCK_SIZE {
                        let h = ir.head_time_ll[k];
                        wl += in_l[base - k] * h;
                        wr += in_r[base - k] * h;
                    }
                }
                IrChannelTopology::Stereo => {
                    for k in 0..HEAD_BLOCK_SIZE {
                        wl += in_l[base - k] * ir.head_time_ll[k];
                        wr += in_r[base - k] * ir.head_time_rr[k];
                    }
                }
                IrChannelTopology::TrueStereo4Ch => {
                    for k in 0..HEAD_BLOCK_SIZE {
                        let xl = in_l[base - k];
                        let xr = in_r[base - k];
                        wl += xl * ir.head_time_ll[k] + xr * ir.head_time_rl[k];
                        wr += xl * ir.head_time_lr[k] + xr * ir.head_time_rr[k];
                    }
                }
            }
        }

        (wl, wr)
    }

    fn push_head_block_to_tail_stages(&mut self) {
        for s in 1..STAGE_COUNT {
            let b = STAGE_BLOCK_SIZES[s];
            let dst_start = b + self.stages[s].accum_pos;
            let dst_end = dst_start + HEAD_BLOCK_SIZE;
            let (head_slice, tail_slice) = self.stages.split_at_mut(s);
            let head_in_l = &head_slice[0].input_overlap_l[HEAD_BLOCK_SIZE..(2 * HEAD_BLOCK_SIZE)];
            let head_in_r = &head_slice[0].input_overlap_r[HEAD_BLOCK_SIZE..(2 * HEAD_BLOCK_SIZE)];
            tail_slice[0].input_overlap_l[dst_start..dst_end].copy_from_slice(head_in_l);
            tail_slice[0].input_overlap_r[dst_start..dst_end].copy_from_slice(head_in_r);
            tail_slice[0].accum_pos += HEAD_BLOCK_SIZE;

            if tail_slice[0].accum_pos == b {
                tail_slice[0].push_current_overlap();
                tail_slice[0].input_overlap_l.copy_within(b..(2 * b), 0);
                tail_slice[0].input_overlap_r.copy_within(b..(2 * b), 0);
                tail_slice[0].accum_pos = 0;

                if let Some(a_idx) = self.active_slot {
                    self.convolve_stage_for_slot(s, a_idx, 0, 0);
                }
                if let Some(b_idx) = self.incoming_slot {
                    self.convolve_stage_for_slot(s, b_idx, 0, 0);
                }
            }
        }
    }

    fn prime_slot_outputs(&mut self, slot_idx: usize) {
        self.slot_outputs[slot_idx].reset();
        let head_pos = (self.sample_counter as usize) % HEAD_BLOCK_SIZE;
        if head_pos != 0 {
            self.convolve_stage_for_slot(0, slot_idx, 1, 1);
        }
        for (s, &block_size) in STAGE_BLOCK_SIZES.iter().enumerate().skip(1) {
            if self.sample_counter >= block_size as u64 {
                self.convolve_stage_for_slot(s, slot_idx, 0, 0);
            }
        }
    }

    fn convolve_stage_for_slot(
        &mut self,
        stage: usize,
        slot_idx: usize,
        start_partition: usize,
        fdl_delay_bias: usize,
    ) {
        let Some(ir) = self.slots[slot_idx].as_ref() else {
            self.slot_outputs[slot_idx].out_l[stage].fill(0.0);
            self.slot_outputs[slot_idx].out_r[stage].fill(0.0);
            return;
        };
        let outs = &mut self.slot_outputs[slot_idx];
        self.stages[stage].convolve_slot_partitions(
            ir,
            stage,
            start_partition,
            fdl_delay_bias,
            &mut outs.out_l[stage],
            &mut outs.out_r[stage],
        );
    }

    fn update_static_telemetry(&mut self) {
        let active_ir = self
            .incoming_slot
            .or(self.active_slot)
            .and_then(|idx| self.slots[idx].as_ref());
        let Some(ir) = active_ir else {
            self.telemetry.active_ir_frames = 0;
            self.telemetry.cpu_load_pct = 0.0;
            return;
        };
        self.telemetry.active_ir_frames = ir.plan.total_frames;

        let ch_mul = match ir.topology {
            IrChannelTopology::Mono => 1.0_f64,
            IrChannelTopology::Stereo => 1.35_f64,
            IrChannelTopology::TrueStereo4Ch => 2.0_f64,
        };
        let mut weighted_ops = 0.0_f64;
        for s in 0..STAGE_COUNT {
            let p = ir.plan.stage_partition_counts[s] as f64;
            let rate_scale = (HEAD_BLOCK_SIZE as f64) / (STAGE_BLOCK_SIZES[s] as f64);
            weighted_ops += p * (STAGE_BLOCK_SIZES[s] as f64) * rate_scale;
        }
        let crossfade_mul = if self.incoming_slot.is_some() {
            1.6
        } else {
            1.0
        };
        let fx_overhead = if self.post_fx.is_mod_active() {
            0.8
        } else {
            0.0
        } + if self.post_fx.is_shimmer_active() {
            1.5
        } else {
            0.0
        };
        let sr_scale = f64::from(self.sample_rate) / 48_000.0;
        let load = (weighted_ops * 0.0008 * ch_mul * crossfade_mul * sr_scale) + fx_overhead;
        self.telemetry.cpu_load_pct = load.clamp(0.1, 100.0) as f32;
    }
}
