use std::f64::consts::PI;

use crate::{DeterministicRng, RenderSeed};

use super::denormal_guard::{GuardedDcBlocker, sanitize_and_flush_f32, sanitize_and_flush_f64};
use super::frame_anchored_clock::{
    AUTO_SUBBLOCK_FRAMES, FrameAnchoredClock, FrameAnchoredSmoother,
};
use super::nan_firewall::{FirewallMode, NodeFirewall};

pub const DEFAULT_F32_PARITY_TOLERANCE: f64 = 1e-6;
pub const DEFAULT_F64_PARITY_TOLERANCE: f64 = 1e-12;
pub const STANDARD_RT_BLOCK_SIZES: [usize; 4] = [32, 64, 128, 256];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChunkSchedule {
    Fixed(usize),
    RandomMixed {
        min_frames: usize,
        max_frames: usize,
        seed: u64,
    },
    Explicit(Vec<usize>),
}

impl ChunkSchedule {
    pub fn label(&self) -> String {
        match self {
            Self::Fixed(size) => format!("fixed_{size}"),
            Self::RandomMixed {
                min_frames,
                max_frames,
                seed,
            } => format!("random_{min_frames}_{max_frames}_seed_{seed}"),
            Self::Explicit(sizes) => format!("explicit_len_{}", sizes.len()),
        }
    }

    pub fn materialize(&self, total_frames: usize) -> Vec<usize> {
        let mut chunks = Vec::new();
        let mut rendered = 0_usize;
        match self {
            Self::Fixed(size) => {
                let step = (*size).max(1);
                while rendered < total_frames {
                    let next = (total_frames - rendered).min(step);
                    chunks.push(next);
                    rendered += next;
                }
            }
            Self::RandomMixed {
                min_frames,
                max_frames,
                seed,
            } => {
                let lo = (*min_frames).max(1);
                let hi = (*max_frames).max(lo);
                let span = (hi - lo + 1) as u64;
                let mut rng = DeterministicRng::from_seed(RenderSeed::new(*seed));
                while rendered < total_frames {
                    let chosen = lo + (rng.next_u64() % span) as usize;
                    let next = (total_frames - rendered).min(chosen);
                    chunks.push(next);
                    rendered += next;
                }
            }
            Self::Explicit(pattern) => {
                let mut idx = 0_usize;
                while rendered < total_frames {
                    let raw = if pattern.is_empty() {
                        128
                    } else {
                        pattern[idx % pattern.len()].max(1)
                    };
                    let next = (total_frames - rendered).min(raw);
                    chunks.push(next);
                    rendered += next;
                    idx += 1;
                }
            }
        }
        chunks
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParityMetrics {
    pub schedule_name: String,
    pub total_frames: usize,
    pub max_abs_diff: f64,
    pub rms_diff: f64,
    pub worst_frame: usize,
    pub tolerance: f64,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParitySuiteReport {
    pub results: Vec<ParityMetrics>,
}

impl ParitySuiteReport {
    pub fn all_passed(&self) -> bool {
        !self.results.is_empty() && self.results.iter().all(|item| item.passed)
    }

    pub fn worst_max_abs_diff(&self) -> f64 {
        let mut worst = 0.0_f64;
        for item in &self.results {
            if item.max_abs_diff > worst {
                worst = item.max_abs_diff;
            }
        }
        worst
    }
}

pub trait DeterministicProcessor {
    fn reset(&mut self);
    fn process_block(&mut self, abs_frame: u64, out_l: &mut [f64], out_r: &mut [f64]);
}

pub fn compare_stereo_buffers(
    schedule_name: String,
    ref_l: &[f64],
    ref_r: &[f64],
    test_l: &[f64],
    test_r: &[f64],
    tolerance: f64,
) -> ParityMetrics {
    let total_frames = ref_l
        .len()
        .min(ref_r.len())
        .min(test_l.len())
        .min(test_r.len());
    let mut max_abs_diff = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let mut worst_frame = 0_usize;

    for i in 0..total_frames {
        let dl = (ref_l[i] - test_l[i]).abs();
        let dr = (ref_r[i] - test_r[i]).abs();
        let d = dl.max(dr);
        if d > max_abs_diff || !d.is_finite() {
            max_abs_diff = d;
            worst_frame = i;
        }
        sum_sq += dl * dl + dr * dr;
    }

    let rms_diff = if total_frames > 0 {
        (sum_sq / ((total_frames * 2) as f64)).sqrt()
    } else {
        0.0
    };
    let passed = max_abs_diff.is_finite() && max_abs_diff <= tolerance;

    ParityMetrics {
        schedule_name,
        total_frames,
        max_abs_diff,
        rms_diff,
        worst_frame,
        tolerance,
        passed,
    }
}

pub fn render_with_chunks<P: DeterministicProcessor>(
    processor: &mut P,
    chunks: &[usize],
    out_l: &mut [f64],
    out_r: &mut [f64],
) {
    let mut cursor = 0_usize;
    let limit = out_l.len().min(out_r.len());
    for &chunk_len in chunks {
        if cursor >= limit {
            break;
        }
        let len = chunk_len.min(limit - cursor);
        if len == 0 {
            continue;
        }
        processor.process_block(
            cursor as u64,
            &mut out_l[cursor..cursor + len],
            &mut out_r[cursor..cursor + len],
        );
        cursor += len;
    }
}

pub fn verify_processor_parity<F, P>(
    mut factory: F,
    total_frames: usize,
    offline_block_frames: usize,
    schedules: &[ChunkSchedule],
    tolerance: f64,
) -> ParitySuiteReport
where
    F: FnMut() -> P,
    P: DeterministicProcessor,
{
    let offline_chunks =
        ChunkSchedule::Fixed(offline_block_frames.max(1)).materialize(total_frames);
    let mut ref_l = vec![0.0_f64; total_frames];
    let mut ref_r = vec![0.0_f64; total_frames];
    let mut offline_proc = factory();
    offline_proc.reset();
    render_with_chunks(&mut offline_proc, &offline_chunks, &mut ref_l, &mut ref_r);

    let mut results = Vec::with_capacity(schedules.len());
    let mut test_l = vec![0.0_f64; total_frames];
    let mut test_r = vec![0.0_f64; total_frames];

    for schedule in schedules {
        let chunks = schedule.materialize(total_frames);
        test_l.fill(0.0);
        test_r.fill(0.0);
        let mut rt_proc = factory();
        rt_proc.reset();
        render_with_chunks(&mut rt_proc, &chunks, &mut test_l, &mut test_r);
        let metrics = compare_stereo_buffers(
            schedule.label(),
            &ref_l,
            &ref_r,
            &test_l,
            &test_r,
            tolerance,
        );
        results.push(metrics);
    }

    ParitySuiteReport { results }
}

#[derive(Debug, Clone)]
pub struct FrameAnchoredReferencePipeline {
    sample_rate_hz: f64,
    quantize_output_f32: bool,
    clock: FrameAnchoredClock,
    gain_smoother: FrameAnchoredSmoother,
    cutoff_smoother: FrameAnchoredSmoother,
    lp_state_l: f64,
    lp_state_r: f64,
    dc_blocker: GuardedDcBlocker,
    firewall: NodeFirewall,
}

impl FrameAnchoredReferencePipeline {
    pub fn new(sample_rate_hz: f64, quantize_output_f32: bool) -> Self {
        let sr = sample_rate_hz.max(8_000.0);
        Self {
            sample_rate_hz: sr,
            quantize_output_f32,
            clock: FrameAnchoredClock::new(AUTO_SUBBLOCK_FRAMES, 0),
            gain_smoother: FrameAnchoredSmoother::new(0.5, 12.0, sr),
            cutoff_smoother: FrameAnchoredSmoother::new(1_800.0, 18.0, sr),
            lp_state_l: 0.0,
            lp_state_r: 0.0,
            dc_blocker: GuardedDcBlocker::new(sr, 20.0),
            firewall: NodeFirewall::new(1, FirewallMode::SanitizeAndClamp { ceiling: 1.0 }, false),
        }
    }

    fn evaluate_gain_automation(&self, anchor_frame: u64) -> f64 {
        let t = (anchor_frame as f64) / self.sample_rate_hz;
        0.55 + 0.35 * (2.0 * PI * 1.75 * t).sin()
    }

    fn evaluate_cutoff_automation(&self, anchor_frame: u64) -> f64 {
        let t = (anchor_frame as f64) / self.sample_rate_hz;
        2_400.0 + 1_600.0 * (2.0 * PI * 0.85 * t).cos()
    }
}

impl DeterministicProcessor for FrameAnchoredReferencePipeline {
    fn reset(&mut self) {
        self.clock.seek(0);
        self.gain_smoother.reset(0.5);
        self.cutoff_smoother.reset(1_800.0);
        self.lp_state_l = 0.0;
        self.lp_state_r = 0.0;
        self.dc_blocker.reset();
        self.firewall.reset_stats();
    }

    fn process_block(&mut self, abs_frame: u64, out_l: &mut [f64], out_r: &mut [f64]) {
        let block_len = out_l.len().min(out_r.len());
        if self.clock.current_frame() != abs_frame {
            self.clock.seek(abs_frame);
        }
        let sr = self.sample_rate_hz;
        let quantize_f32 = self.quantize_output_f32;
        let mut clock = self.clock;
        clock.plan_block(block_len, |slice| {
            if slice.triggers_update {
                let target_gain = self.evaluate_gain_automation(slice.anchor_frame);
                let target_cutoff = self.evaluate_cutoff_automation(slice.anchor_frame);
                self.gain_smoother.set_target(target_gain);
                self.cutoff_smoother.set_target(target_cutoff);
            }
            for local in 0..slice.len {
                let frame = slice.abs_frame + (local as u64);
                let t = (frame as f64) / sr;
                let src_l =
                    0.6 * (2.0 * PI * 220.0 * t).sin() + 0.25 * (2.0 * PI * 660.0 * t).sin();
                let src_r =
                    0.6 * (2.0 * PI * 330.0 * t).cos() + 0.25 * (2.0 * PI * 880.0 * t).sin();

                let gain = self.gain_smoother.next_sample();
                let cutoff = self.cutoff_smoother.next_sample().clamp(100.0, sr * 0.4);
                let alpha = (2.0 * PI * cutoff / sr).clamp(0.001, 0.99);

                self.lp_state_l = sanitize_and_flush_f64(
                    self.lp_state_l + alpha * (src_l * gain - self.lp_state_l),
                );
                self.lp_state_r = sanitize_and_flush_f64(
                    self.lp_state_r + alpha * (src_r * gain - self.lp_state_r),
                );

                let (dc_l, dc_r) = self
                    .dc_blocker
                    .process_sample(self.lp_state_l, self.lp_state_r);
                let idx = slice.block_offset + local;
                if quantize_f32 {
                    out_l[idx] = f64::from(sanitize_and_flush_f32(dc_l as f32));
                    out_r[idx] = f64::from(sanitize_and_flush_f32(dc_r as f32));
                } else {
                    out_l[idx] = dc_l;
                    out_r[idx] = dc_r;
                }
            }
        });
        self.clock = clock;
        let _ = self.firewall.guard_stereo_in_place(
            abs_frame,
            &mut out_l[..block_len],
            &mut out_r[..block_len],
        );
    }
}
