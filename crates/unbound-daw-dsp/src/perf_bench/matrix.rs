use serde::{Deserialize, Serialize};
use unbound_daw_core::timebase::SampleFrame;

use crate::kernel::{BlockOutput, RenderKernel};
use crate::mastering_chain::MasteringPresetKind;
use crate::offline::OfflineRenderer;
use crate::plan::CompiledRenderPlan;
use crate::registry::DspNodeRegistry;
use crate::{BLOCK_FRAMES, RenderSeed};

use super::PerfBenchError;
use super::fixtures::{PerfBenchConfig, StressFixture, StressProfile, build_stress_fixture};
use super::gate::{
    BudgetTier, DEFAULT_PARITY_MAX_ABS_DIFF, DEFAULT_PARITY_MAX_RMS_DIFF, ParityMetrics,
    PerfBenchBudget, compute_stereo_parity,
};
use super::report::{MatrixScenarioEntry, PerfBenchMatrixReport};
use super::runner::{PerfBenchSession, run_benchmark_with_block_hook};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LadderTrackTier {
    Tracks16,
    Tracks32,
    Tracks64,
}

impl LadderTrackTier {
    pub const ALL: [Self; 3] = [Self::Tracks16, Self::Tracks32, Self::Tracks64];

    pub const fn profile(self) -> StressProfile {
        match self {
            Self::Tracks16 => StressProfile::Smoke16Mixed,
            Self::Tracks32 => StressProfile::Tracks32Mixed,
            Self::Tracks64 => StressProfile::Tracks64Mixed,
        }
    }

    pub const fn track_count(self) -> usize {
        self.profile().track_count()
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Tracks16 => "ladder_16_tracks",
            Self::Tracks32 => "ladder_32_tracks",
            Self::Tracks64 => "ladder_64_tracks",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CommercialScenarioId {
    S1Mix64,
    S2Synth32,
    S3HiRes96,
    S4LiveEdit,
    S5Telemetry,
    S6Ui60Fps,
}

impl CommercialScenarioId {
    pub const ALL: [Self; 6] = [
        Self::S1Mix64,
        Self::S2Synth32,
        Self::S3HiRes96,
        Self::S4LiveEdit,
        Self::S5Telemetry,
        Self::S6Ui60Fps,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::S1Mix64 => "S1-Mix64",
            Self::S2Synth32 => "S2-Synth32",
            Self::S3HiRes96 => "S3-HiRes96",
            Self::S4LiveEdit => "S4-LiveEdit",
            Self::S5Telemetry => "S5-Telemetry",
            Self::S6Ui60Fps => "S6-UI60fps",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MatrixRunMode {
    CiSmoke,
    FullSoak,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CommercialScenarioSpec {
    pub id: CommercialScenarioId,
    pub title: &'static str,
    pub profile: StressProfile,
    pub sample_rate_hz: u32,
    pub block_frames: usize,
    pub ci_smoke_blocks: usize,
    pub full_soak_blocks: usize,
    pub mastering_preset: MasteringPresetKind,
    pub ui_frame_p95_budget_ms: Option<f64>,
    pub ui_max_primitives: Option<usize>,
}

impl CommercialScenarioSpec {
    pub const fn block_count_for(self, mode: MatrixRunMode) -> usize {
        match mode {
            MatrixRunMode::CiSmoke => self.ci_smoke_blocks,
            MatrixRunMode::FullSoak => self.full_soak_blocks,
        }
    }
}

pub const fn commercial_scenario_spec(id: CommercialScenarioId) -> CommercialScenarioSpec {
    match id {
        CommercialScenarioId::S1Mix64 => CommercialScenarioSpec {
            id,
            title: "64-track commercial mix bus and mastering stress",
            profile: StressProfile::Tracks64Mixed,
            sample_rate_hz: 48_000,
            block_frames: 128,
            ci_smoke_blocks: 16,
            full_soak_blocks: 256,
            mastering_preset: MasteringPresetKind::StreamingBalanced,
            ui_frame_p95_budget_ms: None,
            ui_max_primitives: None,
        },
        CommercialScenarioId::S2Synth32 => CommercialScenarioSpec {
            id,
            title: "32-track dense synth polyphony and FX stress",
            profile: StressProfile::Tracks32Mixed,
            sample_rate_hz: 48_000,
            block_frames: 128,
            ci_smoke_blocks: 16,
            full_soak_blocks: 256,
            mastering_preset: MasteringPresetKind::StreamingBalanced,
            ui_frame_p95_budget_ms: None,
            ui_max_primitives: None,
        },
        CommercialScenarioId::S3HiRes96 => CommercialScenarioSpec {
            id,
            title: "32-track 96 kHz high-sample-rate precision stress",
            profile: StressProfile::Tracks32Mixed,
            sample_rate_hz: 96_000,
            block_frames: 256,
            ci_smoke_blocks: 16,
            full_soak_blocks: 256,
            mastering_preset: MasteringPresetKind::StreamingBalanced,
            ui_frame_p95_budget_ms: None,
            ui_max_primitives: None,
        },
        CommercialScenarioId::S4LiveEdit => CommercialScenarioSpec {
            id,
            title: "64-track live playback and parameter automation stress",
            profile: StressProfile::Tracks64Mixed,
            sample_rate_hz: 48_000,
            block_frames: 128,
            ci_smoke_blocks: 16,
            full_soak_blocks: 256,
            mastering_preset: MasteringPresetKind::WarmTape,
            ui_frame_p95_budget_ms: None,
            ui_max_primitives: None,
        },
        CommercialScenarioId::S5Telemetry => CommercialScenarioSpec {
            id,
            title: "64-track 96 kHz zero-alloc telemetry soak",
            profile: StressProfile::Tracks64Mixed,
            sample_rate_hz: 96_000,
            block_frames: 256,
            ci_smoke_blocks: 16,
            full_soak_blocks: 256,
            mastering_preset: MasteringPresetKind::StreamingBalanced,
            ui_frame_p95_budget_ms: None,
            ui_max_primitives: None,
        },
        CommercialScenarioId::S6Ui60Fps => CommercialScenarioSpec {
            id,
            title: "64-track 60fps UI telemetry budget envelope",
            profile: StressProfile::Tracks64Mixed,
            sample_rate_hz: 48_000,
            block_frames: 128,
            ci_smoke_blocks: 16,
            full_soak_blocks: 128,
            mastering_preset: MasteringPresetKind::StreamingBalanced,
            ui_frame_p95_budget_ms: Some(8.0),
            ui_max_primitives: Some(2_800),
        },
    }
}

pub fn all_commercial_scenarios() -> Vec<CommercialScenarioSpec> {
    CommercialScenarioId::ALL
        .into_iter()
        .map(commercial_scenario_spec)
        .collect()
}

pub fn verify_kernel_vs_offline_parity(
    fixture: &StressFixture,
) -> Result<ParityMetrics, PerfBenchError> {
    fixture.config.validate()?;
    let sample_rate = fixture.config.sample_rate()?;
    let total_frames = fixture.config.total_frames();
    let registry = DspNodeRegistry::new();

    let offline = OfflineRenderer::render_buffer_with_assets(
        &fixture.project,
        sample_rate,
        fixture.config.seed,
        SampleFrame::new(0),
        SampleFrame::new(total_frames as u64),
        &registry,
        &fixture.assets,
    )?;

    let mut plan = CompiledRenderPlan::compile_with_assets(
        &fixture.project,
        sample_rate,
        fixture.config.seed,
        &registry,
        &fixture.assets,
    )?;
    let mut kernel = RenderKernel::new(SampleFrame::new(0));
    let mut staging = BlockOutput::zeroed();
    let mut staging_pos = 0usize;
    let mut staging_avail = 0usize;

    let mut chunked_left = Vec::with_capacity(total_frames);
    let mut chunked_right = Vec::with_capacity(total_frames);
    let chunk_len = fixture.config.block_frames;
    let mut produced_total = 0usize;

    while produced_total < total_frames {
        let target = (total_frames - produced_total).min(chunk_len);
        let mut produced_chunk = 0usize;
        while produced_chunk < target {
            if staging_avail == 0 {
                kernel.process_block(&mut plan, true, &[], &mut staging);
                staging_pos = 0;
                staging_avail = BLOCK_FRAMES;
            }
            let take = (target - produced_chunk).min(staging_avail);
            let src_end = staging_pos + take;
            chunked_left.extend_from_slice(&staging.left[staging_pos..src_end]);
            chunked_right.extend_from_slice(&staging.right[staging_pos..src_end]);
            staging_pos = src_end;
            staging_avail -= take;
            produced_chunk += take;
        }
        produced_total += target;
    }

    let all_finite = offline.left.iter().all(|v| v.is_finite())
        && offline.right.iter().all(|v| v.is_finite())
        && chunked_left.iter().all(|v| v.is_finite())
        && chunked_right.iter().all(|v| v.is_finite());

    let mut parity = compute_stereo_parity(
        &offline.left,
        &offline.right,
        &chunked_left,
        &chunked_right,
        DEFAULT_PARITY_MAX_ABS_DIFF,
        DEFAULT_PARITY_MAX_RMS_DIFF,
    );
    if !all_finite {
        parity.passed = false;
    }
    Ok(parity)
}

pub fn run_commercial_scenario(
    id: CommercialScenarioId,
    mode: MatrixRunMode,
    tier: BudgetTier,
    seed: RenderSeed,
) -> Result<MatrixScenarioEntry, PerfBenchError> {
    run_commercial_scenario_with_block_hook(id, mode, tier, seed, |session, out_l, out_r| {
        session.render_next_block(out_l, out_r)
    })
}

pub fn run_commercial_scenario_with_block_hook<F>(
    id: CommercialScenarioId,
    mode: MatrixRunMode,
    tier: BudgetTier,
    seed: RenderSeed,
    mut render_hook: F,
) -> Result<MatrixScenarioEntry, PerfBenchError>
where
    F: FnMut(&mut PerfBenchSession, &mut [f32], &mut [f32]) -> Result<(), PerfBenchError>,
{
    let spec = commercial_scenario_spec(id);
    let config = PerfBenchConfig::new(
        spec.profile,
        spec.sample_rate_hz,
        spec.block_frames,
        spec.block_count_for(mode),
        seed,
        spec.mastering_preset,
    )?;
    let fixture = build_stress_fixture(config)?;
    let budget =
        PerfBenchBudget::for_tier(tier, spec.profile, spec.sample_rate_hz, spec.block_frames);
    let report = run_benchmark_with_block_hook(&fixture, &budget, &mut render_hook)?;

    Ok(MatrixScenarioEntry {
        scenario_id: spec.id.as_str().to_string(),
        title: spec.title.to_string(),
        tier,
        report,
        kernel_offline_parity: None,
    })
}

pub fn run_ladder_matrix(
    sample_rate_hz: u32,
    block_frames: usize,
    block_count: usize,
    tier: BudgetTier,
    seed: RenderSeed,
) -> Result<PerfBenchMatrixReport, PerfBenchError> {
    run_ladder_matrix_with_block_hook(
        sample_rate_hz,
        block_frames,
        block_count,
        tier,
        seed,
        |session, out_l, out_r| session.render_next_block(out_l, out_r),
    )
}

pub fn run_ladder_matrix_with_block_hook<F>(
    sample_rate_hz: u32,
    block_frames: usize,
    block_count: usize,
    tier: BudgetTier,
    seed: RenderSeed,
    mut render_hook: F,
) -> Result<PerfBenchMatrixReport, PerfBenchError>
where
    F: FnMut(&mut PerfBenchSession, &mut [f32], &mut [f32]) -> Result<(), PerfBenchError>,
{
    let mut entries = Vec::with_capacity(LadderTrackTier::ALL.len());
    for ladder in LadderTrackTier::ALL {
        let profile = ladder.profile();
        let config = PerfBenchConfig::new(
            profile,
            sample_rate_hz,
            block_frames,
            block_count,
            seed,
            MasteringPresetKind::StreamingBalanced,
        )?;
        let fixture = build_stress_fixture(config)?;
        let budget = PerfBenchBudget::for_tier(tier, profile, sample_rate_hz, block_frames);
        let report = run_benchmark_with_block_hook(&fixture, &budget, &mut render_hook)?;
        entries.push(MatrixScenarioEntry {
            scenario_id: ladder.as_str().to_string(),
            title: format!("{}-track commercial ladder", ladder.track_count()),
            tier,
            report,
            kernel_offline_parity: None,
        });
    }
    Ok(PerfBenchMatrixReport::from_entries(seed.get(), entries))
}
