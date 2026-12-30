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

    pub const SIMD_PARITY_MAX_ABS_DIFF: f64 = 1e-5;

    pub fn run_simd_kernels_bench(
        config: Bench64TrackConfig,
    ) -> Result<Bench64TrackReport, PerfBenchError> {
        if config.track_count == 0 {
            return Err(PerfBenchError::InvalidBudget {
                field: "simd_track_count",
                value: 0.0,
            });
        }
        if config.block_frames == 0 {
            return Err(PerfBenchError::InvalidBudget {
                field: "simd_block_frames",
                value: 0.0,
            });
        }
        if config.blocks == 0 {
            return Err(PerfBenchError::InvalidBlockCount { block_count: 0 });
        }
        if !config.sample_rate_hz.is_finite() || config.sample_rate_hz <= 0.0 {
            return Err(PerfBenchError::InvalidBudget {
                field: "simd_sample_rate_hz",
                value: config.sample_rate_hz,
            });
        }
        run_64track_benchmark(config).ok_or(PerfBenchError::InvalidBudget {
            field: "simd_kernels",
            value: 0.0,
        })
    }

    pub fn verify_simd_kernels_parity(
        report: &Bench64TrackReport,
        max_abs_diff_limit: f64,
    ) -> Result<(), PerfBenchError> {
        if !max_abs_diff_limit.is_finite() || max_abs_diff_limit <= 0.0 {
            return Err(PerfBenchError::InvalidBudget {
                field: "simd_max_abs_diff_limit",
                value: max_abs_diff_limit,
            });
        }
        let throughput_metrics = [
            ("simd_audio_duration_us", report.audio_duration_us),
            ("simd_scalar_elapsed_us", report.scalar_elapsed_us),
            ("simd_elapsed_us", report.simd_elapsed_us),
            ("simd_scalar_rtf", report.scalar_rtf),
            ("simd_rtf", report.simd_rtf),
        ];
        for (field, value) in throughput_metrics {
            if !value.is_finite() || value <= 0.0 {
                return Err(PerfBenchError::InvalidBudget { field, value });
            }
        }
        if !report.rtf_improvement_pct.is_finite() {
            return Err(PerfBenchError::InvalidBudget {
                field: "simd_rtf_improvement_pct",
                value: report.rtf_improvement_pct,
            });
        }
        let parity_metrics = [
            ("simd_max_abs_diff", report.max_abs_diff),
            ("simd_synth_max_abs_diff", report.synth_max_abs_diff),
            ("simd_eq_max_abs_diff", report.eq_max_abs_diff),
            ("simd_comp_max_abs_diff", report.comp_max_abs_diff),
            ("simd_mod_max_abs_diff", report.mod_max_abs_diff),
            ("simd_limiter_max_abs_diff", report.limiter_max_abs_diff),
        ];
        for (field, value) in parity_metrics {
            if !value.is_finite() || value < 0.0 || value >= max_abs_diff_limit {
                return Err(PerfBenchError::InvalidBudget { field, value });
            }
        }
        Ok(())
    }

    pub fn run_default_simd_kernels_gate() -> Result<Bench64TrackReport, PerfBenchError> {
        let config = Bench64TrackConfig {
            track_count: BENCH_TRACK_COUNT,
            block_frames: BENCH_BLOCK_FRAMES,
            blocks: 16,
            sample_rate_hz: BENCH_SAMPLE_RATE_HZ,
        };
        let report = Self::run_simd_kernels_bench(config)?;
        Self::verify_simd_kernels_parity(&report, Self::SIMD_PARITY_MAX_ABS_DIFF)?;
        Ok(report)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_report() -> Bench64TrackReport {
        Bench64TrackReport {
            scalar_elapsed_us: 1_000.0,
            simd_elapsed_us: 400.0,
            audio_duration_us: 20_000.0,
            scalar_rtf: 0.05,
            simd_rtf: 0.02,
            rtf_improvement_pct: 60.0,
            max_abs_diff: 1e-7,
            synth_max_abs_diff: 1e-7,
            eq_max_abs_diff: 2e-7,
            comp_max_abs_diff: 3e-7,
            mod_max_abs_diff: 4e-7,
            limiter_max_abs_diff: 1e-7,
        }
    }

    #[test]
    fn simd_kernels_bench_compares_throughput_and_parity() {
        let report = match PerfBenchSession::run_default_simd_kernels_gate() {
            Ok(report) => report,
            Err(err) => panic!("simd_kernels gate failed: {err}"),
        };
        assert!(report.audio_duration_us > 0.0);
        assert!(report.scalar_elapsed_us > 0.0);
        assert!(report.simd_elapsed_us > 0.0);
        assert!(report.scalar_rtf > 0.0);
        assert!(report.simd_rtf > 0.0);
        assert!(
            report.simd_elapsed_us < report.scalar_elapsed_us,
            "expected simd elapsed ({:.2} us) < scalar elapsed ({:.2} us)",
            report.simd_elapsed_us,
            report.scalar_elapsed_us
        );
        assert!(report.rtf_improvement_pct > 0.0);
        assert!(report.max_abs_diff < PerfBenchSession::SIMD_PARITY_MAX_ABS_DIFF);
        assert!(report.synth_max_abs_diff < PerfBenchSession::SIMD_PARITY_MAX_ABS_DIFF);
        assert!(report.eq_max_abs_diff < PerfBenchSession::SIMD_PARITY_MAX_ABS_DIFF);
        assert!(report.comp_max_abs_diff < PerfBenchSession::SIMD_PARITY_MAX_ABS_DIFF);
        assert!(report.mod_max_abs_diff < PerfBenchSession::SIMD_PARITY_MAX_ABS_DIFF);
        assert!(report.limiter_max_abs_diff < PerfBenchSession::SIMD_PARITY_MAX_ABS_DIFF);
    }

    #[test]
    fn simd_kernels_custom_track_count_matches_scalar() {
        let config = Bench64TrackConfig {
            track_count: 8,
            block_frames: BENCH_BLOCK_FRAMES,
            blocks: 8,
            sample_rate_hz: BENCH_SAMPLE_RATE_HZ,
        };
        let report = match PerfBenchSession::run_simd_kernels_bench(config) {
            Ok(report) => report,
            Err(err) => panic!("custom simd_kernels bench failed: {err}"),
        };
        if let Err(err) = PerfBenchSession::verify_simd_kernels_parity(
            &report,
            PerfBenchSession::SIMD_PARITY_MAX_ABS_DIFF,
        ) {
            panic!("custom parity failed: {err}; report={report:?}");
        }
    }

    #[test]
    fn simd_kernels_parity_rejects_excessive_error_and_invalid_inputs() {
        let ok_report = sample_report();
        assert!(
            PerfBenchSession::verify_simd_kernels_parity(
                &ok_report,
                PerfBenchSession::SIMD_PARITY_MAX_ABS_DIFF
            )
            .is_ok()
        );

        let mut bad_parity = ok_report;
        bad_parity.synth_max_abs_diff = 1e-4;
        assert!(
            PerfBenchSession::verify_simd_kernels_parity(
                &bad_parity,
                PerfBenchSession::SIMD_PARITY_MAX_ABS_DIFF
            )
            .is_err()
        );

        let mut bad_nan = ok_report;
        bad_nan.eq_max_abs_diff = f64::NAN;
        assert!(
            PerfBenchSession::verify_simd_kernels_parity(
                &bad_nan,
                PerfBenchSession::SIMD_PARITY_MAX_ABS_DIFF
            )
            .is_err()
        );

        assert!(PerfBenchSession::verify_simd_kernels_parity(&ok_report, 0.0).is_err());
        assert!(PerfBenchSession::verify_simd_kernels_parity(&ok_report, f64::NAN).is_err());

        let zero_tracks = Bench64TrackConfig {
            track_count: 0,
            ..Bench64TrackConfig::default()
        };
        assert!(PerfBenchSession::run_simd_kernels_bench(zero_tracks).is_err());

        let zero_blocks = Bench64TrackConfig {
            blocks: 0,
            ..Bench64TrackConfig::default()
        };
        assert!(PerfBenchSession::run_simd_kernels_bench(zero_blocks).is_err());
    }
}
