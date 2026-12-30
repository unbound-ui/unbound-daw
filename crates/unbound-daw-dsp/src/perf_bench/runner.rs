use std::sync::Arc;
use std::time::Instant;

use unbound_daw_core::timebase::SampleFrame;

use crate::kernel::{BlockOutput, RenderKernel};
use crate::mastering_chain::{MasteringChain, SidechainSource};
use crate::plan::CompiledRenderPlan;
use crate::registry::DspNodeRegistry;
use crate::sampler_matrix::{CompiledSamplerMatrix, SamplerMatrixEngine, SamplerNoteEvent};
use crate::simd_kernels::{
    BENCH_BLOCK_FRAMES, BENCH_SAMPLE_RATE_HZ, BENCH_TRACK_COUNT, Bench64TrackConfig,
    Bench64TrackReport, run_64track_benchmark,
};
use crate::stretch::ElasticStretchEngine;
use crate::telemetry::analyze_stereo_slices_detailed;
use crate::{BLOCK_FRAMES, RenderSeed};

use super::PerfBenchError;
use super::fixtures::{StressFixture, SubsystemTrackCounts};
use super::gate::{PerfBenchBudget, compute_stereo_parity, evaluate_perf_gate};
use super::report::{
    AcousticSummary, BlockTimingStats, HotspotCategory, HotspotEntry, PerfBenchReport,
};

struct SamplerRunnerSlot {
    engine: SamplerMatrixEngine,
    staging: BlockOutput,
    staging_pos: usize,
    staging_avail: usize,
    event_cursor: usize,
    gain_linear: f32,
}

struct StretchRunnerSlot {
    engine: ElasticStretchEngine,
    source_left: Arc<[f32]>,
    source_right: Arc<[f32]>,
    gain_linear: f32,
}

pub struct PerfBenchSession {
    block_frames: usize,
    plan: CompiledRenderPlan,
    kernel: RenderKernel,
    kernel_staging: BlockOutput,
    kernel_staging_pos: usize,
    kernel_staging_avail: usize,
    samplers: Vec<SamplerRunnerSlot>,
    sampler_events: Vec<SamplerNoteEvent>,
    stretches: Vec<StretchRunnerSlot>,
    mastering: MasteringChain,
    mix_l: Vec<f32>,
    mix_r: Vec<f32>,
    key_l: Vec<f32>,
    key_r: Vec<f32>,
    scratch_l: Vec<f32>,
    scratch_r: Vec<f32>,
    subsystem_us: [f64; 4],
    rendered_blocks: usize,
    rendered_frames: usize,
}

impl PerfBenchSession {
    pub fn prepare(fixture: &StressFixture) -> Result<Self, PerfBenchError> {
        let block_frames = fixture.config.block_frames;
        let sample_rate = fixture.config.sample_rate()?;
        let registry = DspNodeRegistry::new();
        let plan = CompiledRenderPlan::compile_with_assets(
            &fixture.project,
            sample_rate,
            fixture.config.seed,
            &registry,
            &fixture.assets,
        )?;
        let kernel = RenderKernel::new(SampleFrame::new(0));

        let sampler_count = fixture.sampler_patches.len().max(1);
        let sampler_gain = (0.28 / (sampler_count as f64).sqrt()) as f32;
        let mut samplers = Vec::with_capacity(fixture.sampler_patches.len());
        for (idx, patch) in fixture.sampler_patches.iter().enumerate() {
            let derived_seed =
                RenderSeed::new(fixture.config.seed.get().wrapping_add((idx as u64) + 1));
            let compiled =
                CompiledSamplerMatrix::compile(patch, sample_rate, &fixture.assets, derived_seed)?;
            samplers.push(SamplerRunnerSlot {
                engine: SamplerMatrixEngine::new(compiled),
                staging: BlockOutput::zeroed(),
                staging_pos: 0,
                staging_avail: 0,
                event_cursor: 0,
                gain_linear: sampler_gain,
            });
        }

        let mut stretches = Vec::with_capacity(fixture.stretch_fixtures.len());
        for item in &fixture.stretch_fixtures {
            let engine =
                ElasticStretchEngine::new(item.config, item.warp_map.clone(), &item.transients)?;
            stretches.push(StretchRunnerSlot {
                engine,
                source_left: Arc::clone(&item.source_left),
                source_right: Arc::clone(&item.source_right),
                gain_linear: item.gain_linear,
            });
        }

        let mut mastering =
            MasteringChain::from_preset(fixture.config.mastering_preset, sample_rate)?;
        mastering.set_sidechain_source(SidechainSource::External);

        Ok(Self {
            block_frames,
            plan,
            kernel,
            kernel_staging: BlockOutput::zeroed(),
            kernel_staging_pos: 0,
            kernel_staging_avail: 0,
            samplers,
            sampler_events: fixture.sampler_events.clone(),
            stretches,
            mastering,
            mix_l: vec![0.0_f32; block_frames],
            mix_r: vec![0.0_f32; block_frames],
            key_l: vec![0.0_f32; block_frames],
            key_r: vec![0.0_f32; block_frames],
            scratch_l: vec![0.0_f32; block_frames],
            scratch_r: vec![0.0_f32; block_frames],
            subsystem_us: [0.0; 4],
            rendered_blocks: 0,
            rendered_frames: 0,
        })
    }

    pub const fn block_frames(&self) -> usize {
        self.block_frames
    }

    pub const fn rendered_blocks(&self) -> usize {
        self.rendered_blocks
    }

    pub const fn rendered_frames(&self) -> usize {
        self.rendered_frames
    }

    pub const fn subsystem_timings_us(&self) -> [f64; 4] {
        self.subsystem_us
    }

    pub fn render_next_block(
        &mut self,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), PerfBenchError> {
        let len = self.block_frames;
        if out_l.len() != len || out_r.len() != len {
            return Err(PerfBenchError::OutputBufferLengthMismatch {
                left: out_l.len(),
                right: out_r.len(),
                expected: len,
            });
        }

        self.mix_l[..len].fill(0.0);
        self.mix_r[..len].fill(0.0);
        self.key_l[..len].fill(0.0);
        self.key_r[..len].fill(0.0);

        let t0 = Instant::now();
        let mut produced = 0usize;
        while produced < len {
            if self.kernel_staging_avail == 0 {
                self.kernel
                    .process_block(&mut self.plan, true, &[], &mut self.kernel_staging);
                self.kernel_staging_pos = 0;
                self.kernel_staging_avail = BLOCK_FRAMES;
            }
            let take = (len - produced).min(self.kernel_staging_avail);
            let dst_end = produced + take;
            let src_end = self.kernel_staging_pos + take;
            self.mix_l[produced..dst_end]
                .copy_from_slice(&self.kernel_staging.left[self.kernel_staging_pos..src_end]);
            self.mix_r[produced..dst_end]
                .copy_from_slice(&self.kernel_staging.right[self.kernel_staging_pos..src_end]);
            self.kernel_staging_pos = src_end;
            self.kernel_staging_avail -= take;
            produced = dst_end;
        }
        self.subsystem_us[0] += t0.elapsed().as_secs_f64() * 1_000_000.0;

        let t1 = Instant::now();
        for slot in &mut self.samplers {
            let mut s_produced = 0usize;
            while s_produced < len {
                if slot.staging_avail == 0 {
                    let block_start = slot.engine.current_frame();
                    let block_end = block_start.saturating_add(BLOCK_FRAMES as u64);
                    let start_idx = slot.event_cursor;
                    while slot.event_cursor < self.sampler_events.len()
                        && self.sampler_events[slot.event_cursor].sample_frame < block_end
                    {
                        slot.event_cursor += 1;
                    }
                    let slice = &self.sampler_events[start_idx..slot.event_cursor];
                    slot.engine.process_block(slice, &mut slot.staging);
                    slot.staging_pos = 0;
                    slot.staging_avail = BLOCK_FRAMES;
                }
                let take = (len - s_produced).min(slot.staging_avail);
                let gain = slot.gain_linear;
                for i in 0..take {
                    let sl = slot.staging.left[slot.staging_pos + i] * gain;
                    let sr = slot.staging.right[slot.staging_pos + i] * gain;
                    self.mix_l[s_produced + i] += sl;
                    self.mix_r[s_produced + i] += sr;
                    self.key_l[s_produced + i] += sl;
                    self.key_r[s_produced + i] += sr;
                }
                slot.staging_pos += take;
                slot.staging_avail -= take;
                s_produced += take;
            }
        }
        self.subsystem_us[1] += t1.elapsed().as_secs_f64() * 1_000_000.0;

        let t2 = Instant::now();
        for slot in &mut self.stretches {
            slot.engine.render_block(
                &slot.source_left,
                &slot.source_right,
                &mut self.scratch_l[..len],
                &mut self.scratch_r[..len],
            );
            let gain = slot.gain_linear;
            for i in 0..len {
                self.mix_l[i] += self.scratch_l[i] * gain;
                self.mix_r[i] += self.scratch_r[i] * gain;
            }
        }
        self.subsystem_us[2] += t2.elapsed().as_secs_f64() * 1_000_000.0;

        let t3 = Instant::now();
        self.mastering.process_block_f32(
            &self.mix_l[..len],
            &self.mix_r[..len],
            Some((&self.key_l[..len], &self.key_r[..len])),
            out_l,
            out_r,
        )?;
        self.subsystem_us[3] += t3.elapsed().as_secs_f64() * 1_000_000.0;

        self.rendered_blocks += 1;
        self.rendered_frames += len;
        Ok(())
    }
}

pub fn render_offline_reference(
    fixture: &StressFixture,
) -> Result<(Vec<f32>, Vec<f32>), PerfBenchError> {
    let total_frames = fixture.config.total_frames();
    let mut offline_fixture = fixture.clone();
    offline_fixture.config.block_frames = BLOCK_FRAMES;
    let blocks = total_frames.div_ceil(BLOCK_FRAMES);
    offline_fixture.config.block_count = blocks;

    let mut session = PerfBenchSession::prepare(&offline_fixture)?;
    let mut left = Vec::with_capacity(total_frames);
    let mut right = Vec::with_capacity(total_frames);
    let mut block_l = [0.0_f32; BLOCK_FRAMES];
    let mut block_r = [0.0_f32; BLOCK_FRAMES];

    let mut remaining = total_frames;
    while remaining > 0 {
        session.render_next_block(&mut block_l, &mut block_r)?;
        let take = remaining.min(BLOCK_FRAMES);
        left.extend_from_slice(&block_l[..take]);
        right.extend_from_slice(&block_r[..take]);
        remaining -= take;
    }

    Ok((left, right))
}

pub fn run_benchmark(
    fixture: &StressFixture,
    budget: &PerfBenchBudget,
) -> Result<PerfBenchReport, PerfBenchError> {
    run_benchmark_with_block_hook(fixture, budget, |session, out_l, out_r| {
        session.render_next_block(out_l, out_r)
    })
}

pub fn run_benchmark_with_block_hook<F>(
    fixture: &StressFixture,
    budget: &PerfBenchBudget,
    mut render_hook: F,
) -> Result<PerfBenchReport, PerfBenchError>
where
    F: FnMut(&mut PerfBenchSession, &mut [f32], &mut [f32]) -> Result<(), PerfBenchError>,
{
    fixture.config.validate()?;
    budget.validate()?;

    let sample_rate = fixture.config.sample_rate()?;
    let block_frames = fixture.config.block_frames;
    let block_count = fixture.config.block_count;
    let total_frames = fixture.config.total_frames();

    let (ref_left, ref_right) = render_offline_reference(fixture)?;

    let mut session = PerfBenchSession::prepare(fixture)?;
    let mut rt_left = vec![0.0_f32; total_frames];
    let mut rt_right = vec![0.0_f32; total_frames];
    let mut block_us = vec![0.0_f64; block_count];

    for (block_idx, slot_us) in block_us.iter_mut().enumerate() {
        let start = block_idx * block_frames;
        let end = start + block_frames;
        let t_start = Instant::now();
        render_hook(
            &mut session,
            &mut rt_left[start..end],
            &mut rt_right[start..end],
        )?;
        *slot_us = t_start.elapsed().as_secs_f64() * 1_000_000.0;
    }

    let timings = compute_timing_stats(&block_us, block_frames, fixture.config.sample_rate_hz);
    let hotspots = build_hotspots(
        session.subsystem_timings_us(),
        block_count,
        fixture.subsystem_counts,
        fixture.config.profile.track_count(),
    );
    let parity = compute_stereo_parity(
        &ref_left,
        &ref_right,
        &rt_left,
        &rt_right,
        budget.max_parity_abs_diff,
        budget.max_parity_rms_diff,
    );
    let detailed = analyze_stereo_slices_detailed(&rt_left, &rt_right, sample_rate);
    let gate = evaluate_perf_gate(&timings, &parity, &detailed, budget);

    let acoustic = AcousticSummary {
        frame_count: detailed.core.frame_count,
        rms_dbfs: detailed.core.rms_dbfs,
        peak_dbfs: detailed.core.peak_dbfs,
        true_peak_dbtp: detailed.true_peak_dbtp,
        integrated_lufs: detailed.integrated_lufs,
        dc_offset_l: detailed.core.dc_offset_l,
        dc_offset_r: detailed.core.dc_offset_r,
        nan_inf_count: detailed.core.nan_inf_count,
        clip_sample_count: detailed.core.clip_sample_count,
        passed: gate.acoustic_verdict.passed(),
    };

    Ok(PerfBenchReport {
        schema_version: 1,
        profile: fixture.config.profile,
        sample_rate_hz: fixture.config.sample_rate_hz,
        block_frames,
        block_count,
        seed: fixture.config.seed.get(),
        track_count: fixture.config.profile.track_count(),
        subsystem_counts: fixture.subsystem_counts,
        timings,
        hotspots,
        parity,
        acoustic,
        gate,
    })
}

fn compute_timing_stats(
    samples_us: &[f64],
    block_frames: usize,
    sample_rate_hz: u32,
) -> BlockTimingStats {
    let block_count = samples_us.len();
    let mut sorted = samples_us.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));

    let total_render_us: f64 = sorted.iter().copied().sum();
    let mean_us = if block_count > 0 {
        total_render_us / (block_count as f64)
    } else {
        0.0
    };
    let min_us = sorted.first().copied().unwrap_or(0.0);
    let max_us = sorted.last().copied().unwrap_or(0.0);
    let p50_us = percentile_sorted(&sorted, 0.50);
    let p95_us = percentile_sorted(&sorted, 0.95);
    let p99_us = percentile_sorted(&sorted, 0.99);

    let total_frames = (block_count * block_frames) as f64;
    let audio_duration_us = (total_frames / f64::from(sample_rate_hz)) * 1_000_000.0;
    let rtf = if audio_duration_us > 0.0 {
        total_render_us / audio_duration_us
    } else {
        0.0
    };

    BlockTimingStats {
        block_count,
        block_frames,
        min_us,
        p50_us,
        p95_us,
        p99_us,
        max_us,
        mean_us,
        total_render_us,
        audio_duration_us,
        rtf,
    }
}

fn percentile_sorted(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = (((sorted.len() - 1) as f64) * q.clamp(0.0, 1.0)).ceil() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn build_hotspots(
    subsystem_us: [f64; 4],
    block_count: usize,
    counts: SubsystemTrackCounts,
    track_count: usize,
) -> Vec<HotspotEntry> {
    let total_us: f64 = subsystem_us.iter().copied().sum();
    let denom = if total_us > 0.0 { total_us } else { 1.0 };
    let blocks = block_count.max(1) as f64;

    let specs = [
        (
            "synth_and_group_bus_kernel",
            HotspotCategory::SynthAndGroupBus,
            track_count.max(1),
            subsystem_us[0],
        ),
        (
            "sampler_matrix_voices",
            HotspotCategory::SamplerMatrix,
            counts.sampler_matrices.max(1),
            subsystem_us[1],
        ),
        (
            "elastic_stretch_engines",
            HotspotCategory::ElasticStretch,
            counts.elastic_stretch_engines.max(1),
            subsystem_us[2],
        ),
        (
            "mastering_chain_dyn_eq_sc_limiter",
            HotspotCategory::MasteringChain,
            1usize,
            subsystem_us[3],
        ),
    ];

    let mut entries: Vec<HotspotEntry> = specs
        .into_iter()
        .map(|(name, category, count, us)| HotspotEntry {
            name: name.to_string(),
            category,
            track_or_instance_count: count,
            total_us: us,
            per_block_avg_us: us / blocks,
            per_track_est_us: us / (blocks * (count as f64)),
            share_percent: (us / denom) * 100.0,
        })
        .collect();

    entries.sort_by(|a, b| {
        b.share_percent
            .total_cmp(&a.share_percent)
            .then_with(|| a.name.cmp(&b.name))
    });
    entries
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rtf64TrackGateReport {
    pub bench: Bench64TrackReport,
    pub min_improvement_pct: f64,
    pub max_abs_diff_limit: f64,
    pub parity_passed: bool,
    pub improvement_passed: bool,
    pub passed: bool,
}

pub fn run_64track_rtf_regression_gate(
    blocks: usize,
    min_improvement_pct: f64,
) -> Result<Rtf64TrackGateReport, PerfBenchError> {
    if blocks == 0 {
        return Err(PerfBenchError::InvalidBlockCount { block_count: 0 });
    }
    let cfg = Bench64TrackConfig {
        track_count: BENCH_TRACK_COUNT,
        block_frames: BENCH_BLOCK_FRAMES,
        blocks,
        sample_rate_hz: BENCH_SAMPLE_RATE_HZ,
    };
    let bench = run_64track_benchmark(cfg).ok_or(PerfBenchError::InvalidBudget {
        field: "simd_64track_benchmark",
        value: min_improvement_pct,
    })?;
    let max_abs_diff_limit = 1e-6_f64;
    let parity_passed = bench.max_abs_diff <= max_abs_diff_limit
        && bench.synth_max_abs_diff <= max_abs_diff_limit
        && bench.eq_max_abs_diff <= max_abs_diff_limit
        && bench.comp_max_abs_diff <= max_abs_diff_limit
        && bench.mod_max_abs_diff <= max_abs_diff_limit
        && bench.limiter_max_abs_diff <= max_abs_diff_limit;
    let improvement_passed = bench.rtf_improvement_pct >= min_improvement_pct;
    Ok(Rtf64TrackGateReport {
        bench,
        min_improvement_pct,
        max_abs_diff_limit,
        parity_passed,
        improvement_passed,
        passed: parity_passed && improvement_passed,
    })
}
