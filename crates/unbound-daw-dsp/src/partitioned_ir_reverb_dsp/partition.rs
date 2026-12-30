use serde::{Deserialize, Serialize};
use unbound_daw_core::acoustic_ir_synthesizer::TrueStereoIrBuffer;
use unbound_daw_core::convolution_reverb_studio::IrChannelTopology;

use crate::BLOCK_FRAMES;
use crate::partitioned_ir_reverb_dsp::error::{
    MAX_SAMPLE_RATE_HZ, MIN_SAMPLE_RATE_HZ, PartitionedReverbError,
};
use crate::partitioned_ir_reverb_dsp::fft::{Complex64, Radix2FftPlan};

pub const STAGE_COUNT: usize = 4;
pub const HEAD_BLOCK_SIZE: usize = BLOCK_FRAMES;
pub const STAGE_BLOCK_SIZES: [usize; STAGE_COUNT] = [HEAD_BLOCK_SIZE, 512, 2_048, 8_192];
pub const STAGE_OFFSETS: [usize; STAGE_COUNT] = [0, 512, 2_048, 8_192];
pub const STAGE_MAX_FIXED_PARTITIONS: [usize; STAGE_COUNT] = [4, 3, 3, usize::MAX];
pub const MAX_SUPPORTED_IR_FRAMES: usize = 960_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartitionPlan {
    pub head_block_size: usize,
    pub stage_block_sizes: [usize; STAGE_COUNT],
    pub stage_partition_counts: [usize; STAGE_COUNT],
    pub total_frames: usize,
}

impl PartitionPlan {
    #[must_use]
    pub fn from_ir_frames(total_frames: usize) -> Self {
        let mut counts = [0_usize; STAGE_COUNT];
        for stage in 0..STAGE_COUNT {
            let offset = STAGE_OFFSETS[stage];
            if total_frames <= offset {
                counts[stage] = 0;
                continue;
            }
            let remaining = total_frames - offset;
            let block_size = STAGE_BLOCK_SIZES[stage];
            let needed = remaining.div_ceil(block_size);
            counts[stage] = needed.min(STAGE_MAX_FIXED_PARTITIONS[stage]);
        }
        Self {
            head_block_size: HEAD_BLOCK_SIZE,
            stage_block_sizes: STAGE_BLOCK_SIZES,
            stage_partition_counts: counts,
            total_frames,
        }
    }

    #[must_use]
    pub const fn stage_fft_size(stage: usize) -> usize {
        STAGE_BLOCK_SIZES[stage] * 2
    }

    #[must_use]
    pub const fn stage_half_bins(stage: usize) -> usize {
        STAGE_BLOCK_SIZES[stage] + 1
    }
}

#[derive(Debug, Clone)]
pub(crate) struct StageIrSpectra {
    pub(crate) partition_count: usize,
    pub(crate) half_bins: usize,
    pub(crate) ll: Vec<Complex64>,
    pub(crate) lr: Vec<Complex64>,
    pub(crate) rl: Vec<Complex64>,
    pub(crate) rr: Vec<Complex64>,
}

impl StageIrSpectra {
    pub(crate) fn empty(half_bins: usize) -> Self {
        Self {
            partition_count: 0,
            half_bins,
            ll: Vec::new(),
            lr: Vec::new(),
            rl: Vec::new(),
            rr: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PreparedIrPartitionSet {
    pub sample_rate: u32,
    pub topology: IrChannelTopology,
    pub plan: PartitionPlan,
    pub(crate) stages: [StageIrSpectra; STAGE_COUNT],
    pub(crate) head_time_ll: [f64; HEAD_BLOCK_SIZE],
    pub(crate) head_time_lr: [f64; HEAD_BLOCK_SIZE],
    pub(crate) head_time_rl: [f64; HEAD_BLOCK_SIZE],
    pub(crate) head_time_rr: [f64; HEAD_BLOCK_SIZE],
}

impl PreparedIrPartitionSet {
    pub fn build_from_ir(
        ir: &TrueStereoIrBuffer,
        topology: IrChannelTopology,
    ) -> Result<Self, PartitionedReverbError> {
        validate_ir_buffer(ir, topology)?;
        let plan = PartitionPlan::from_ir_frames(ir.frame_count);

        let mut head_time_ll = [0.0_f64; HEAD_BLOCK_SIZE];
        let mut head_time_lr = [0.0_f64; HEAD_BLOCK_SIZE];
        let mut head_time_rl = [0.0_f64; HEAD_BLOCK_SIZE];
        let mut head_time_rr = [0.0_f64; HEAD_BLOCK_SIZE];
        let head_copy = ir.frame_count.min(HEAD_BLOCK_SIZE);
        for i in 0..head_copy {
            head_time_ll[i] = f64::from(ir.ll[i]);
            match topology {
                IrChannelTopology::Mono => {
                    head_time_rr[i] = f64::from(ir.ll[i]);
                }
                IrChannelTopology::Stereo => {
                    head_time_rr[i] = f64::from(ir.rr[i]);
                }
                IrChannelTopology::TrueStereo4Ch => {
                    head_time_lr[i] = f64::from(ir.lr[i]);
                    head_time_rl[i] = f64::from(ir.rl[i]);
                    head_time_rr[i] = f64::from(ir.rr[i]);
                }
            }
        }

        let stage0 = build_stage_spectra(0, &plan, ir, topology)?;
        let stage1 = build_stage_spectra(1, &plan, ir, topology)?;
        let stage2 = build_stage_spectra(2, &plan, ir, topology)?;
        let stage3 = build_stage_spectra(3, &plan, ir, topology)?;

        Ok(Self {
            sample_rate: ir.sample_rate,
            topology,
            plan,
            stages: [stage0, stage1, stage2, stage3],
            head_time_ll,
            head_time_lr,
            head_time_rl,
            head_time_rr,
        })
    }
}

fn validate_ir_buffer(
    ir: &TrueStereoIrBuffer,
    topology: IrChannelTopology,
) -> Result<(), PartitionedReverbError> {
    if ir.sample_rate < MIN_SAMPLE_RATE_HZ || ir.sample_rate > MAX_SAMPLE_RATE_HZ {
        return Err(PartitionedReverbError::InvalidSampleRate(ir.sample_rate));
    }
    if ir.frame_count == 0 {
        return Err(PartitionedReverbError::InvalidIrBuffer(
            "frame_count must be > 0",
        ));
    }
    if ir.frame_count > MAX_SUPPORTED_IR_FRAMES {
        return Err(PartitionedReverbError::IrTooLong {
            frames: ir.frame_count,
            max_frames: MAX_SUPPORTED_IR_FRAMES,
        });
    }
    if ir.ll.len() != ir.frame_count
        || ir.lr.len() != ir.frame_count
        || ir.rl.len() != ir.frame_count
        || ir.rr.len() != ir.frame_count
    {
        return Err(PartitionedReverbError::InvalidIrBuffer(
            "channel lengths must match frame_count",
        ));
    }
    check_finite_channel(&ir.ll, "ll")?;
    match topology {
        IrChannelTopology::Mono => {}
        IrChannelTopology::Stereo => {
            check_finite_channel(&ir.rr, "rr")?;
        }
        IrChannelTopology::TrueStereo4Ch => {
            check_finite_channel(&ir.lr, "lr")?;
            check_finite_channel(&ir.rl, "rl")?;
            check_finite_channel(&ir.rr, "rr")?;
        }
    }
    Ok(())
}

fn check_finite_channel(
    samples: &[f32],
    channel: &'static str,
) -> Result<(), PartitionedReverbError> {
    for (index, &s) in samples.iter().enumerate() {
        if !s.is_finite() {
            return Err(PartitionedReverbError::NonFiniteIrSample { channel, index });
        }
    }
    Ok(())
}

fn build_stage_spectra(
    stage: usize,
    plan: &PartitionPlan,
    ir: &TrueStereoIrBuffer,
    topology: IrChannelTopology,
) -> Result<StageIrSpectra, PartitionedReverbError> {
    let partition_count = plan.stage_partition_counts[stage];
    let half_bins = PartitionPlan::stage_half_bins(stage);
    if partition_count == 0 {
        return Ok(StageIrSpectra::empty(half_bins));
    }

    let block_size = STAGE_BLOCK_SIZES[stage];
    let fft_size = block_size * 2;
    let base_offset = STAGE_OFFSETS[stage];
    let fft = Radix2FftPlan::new(fft_size)?;
    let mut time_buf = vec![0.0_f64; fft_size];
    let mut scratch = vec![Complex64::ZERO; fft_size];

    let total_bins = partition_count * half_bins;
    let mut ll = vec![Complex64::ZERO; total_bins];
    let mut lr = match topology {
        IrChannelTopology::TrueStereo4Ch => vec![Complex64::ZERO; total_bins],
        IrChannelTopology::Mono | IrChannelTopology::Stereo => Vec::new(),
    };
    let mut rl = match topology {
        IrChannelTopology::TrueStereo4Ch => vec![Complex64::ZERO; total_bins],
        IrChannelTopology::Mono | IrChannelTopology::Stereo => Vec::new(),
    };
    let mut rr = match topology {
        IrChannelTopology::Mono => Vec::new(),
        IrChannelTopology::Stereo | IrChannelTopology::TrueStereo4Ch => {
            vec![Complex64::ZERO; total_bins]
        }
    };

    for p in 0..partition_count {
        let start = base_offset + p * block_size;
        let end = (start + block_size).min(ir.frame_count);
        let spec_start = p * half_bins;
        let spec_end = spec_start + half_bins;

        transform_channel_partition(
            &ir.ll,
            start,
            end,
            &fft,
            &mut time_buf,
            &mut scratch,
            &mut ll[spec_start..spec_end],
        );

        match topology {
            IrChannelTopology::Mono => {}
            IrChannelTopology::Stereo => {
                transform_channel_partition(
                    &ir.rr,
                    start,
                    end,
                    &fft,
                    &mut time_buf,
                    &mut scratch,
                    &mut rr[spec_start..spec_end],
                );
            }
            IrChannelTopology::TrueStereo4Ch => {
                transform_channel_partition(
                    &ir.lr,
                    start,
                    end,
                    &fft,
                    &mut time_buf,
                    &mut scratch,
                    &mut lr[spec_start..spec_end],
                );
                transform_channel_partition(
                    &ir.rl,
                    start,
                    end,
                    &fft,
                    &mut time_buf,
                    &mut scratch,
                    &mut rl[spec_start..spec_end],
                );
                transform_channel_partition(
                    &ir.rr,
                    start,
                    end,
                    &fft,
                    &mut time_buf,
                    &mut scratch,
                    &mut rr[spec_start..spec_end],
                );
            }
        }
    }

    Ok(StageIrSpectra {
        partition_count,
        half_bins,
        ll,
        lr,
        rl,
        rr,
    })
}

fn transform_channel_partition(
    channel: &[f32],
    start: usize,
    end: usize,
    fft: &Radix2FftPlan,
    time_buf: &mut [f64],
    scratch: &mut [Complex64],
    out_half: &mut [Complex64],
) {
    time_buf.fill(0.0);
    if start < end && end <= channel.len() {
        for (dst, &src) in time_buf.iter_mut().zip(&channel[start..end]) {
            *dst = f64::from(src);
        }
    }
    fft.forward_real_to_half(time_buf, scratch, out_half);
}

pub fn convolve_direct_reference(
    ir: &TrueStereoIrBuffer,
    topology: IrChannelTopology,
    in_l: &[f32],
    in_r: &[f32],
) -> Result<(Vec<f32>, Vec<f32>), PartitionedReverbError> {
    validate_ir_buffer(ir, topology)?;
    let frames = in_l.len().min(in_r.len());
    if frames == 0 {
        return Err(PartitionedReverbError::InvalidRenderLength(0));
    }
    let ir_len = ir.frame_count;
    let mut out_l = vec![0.0_f32; frames];
    let mut out_r = vec![0.0_f32; frames];

    for n in 0..frames {
        let max_k = ir_len.min(n + 1);
        let mut acc_l = 0.0_f64;
        let mut acc_r = 0.0_f64;
        for k in 0..max_k {
            let xl = f64::from(in_l[n - k]);
            let xr = f64::from(in_r[n - k]);
            match topology {
                IrChannelTopology::Mono => {
                    let h = f64::from(ir.ll[k]);
                    acc_l += xl * h;
                    acc_r += xr * h;
                }
                IrChannelTopology::Stereo => {
                    acc_l += xl * f64::from(ir.ll[k]);
                    acc_r += xr * f64::from(ir.rr[k]);
                }
                IrChannelTopology::TrueStereo4Ch => {
                    acc_l += xl * f64::from(ir.ll[k]) + xr * f64::from(ir.rl[k]);
                    acc_r += xl * f64::from(ir.lr[k]) + xr * f64::from(ir.rr[k]);
                }
            }
        }
        out_l[n] = acc_l as f32;
        out_r[n] = acc_r as f32;
    }

    Ok((out_l, out_r))
}
