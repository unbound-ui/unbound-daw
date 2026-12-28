use std::cmp::Ordering;
use std::sync::Arc;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use unbound_daw_core::freeze::TrackFreezeState;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{SampleFrame, SampleRate};
use unbound_daw_dsp::audio_clip::AudioAssetStore;
use unbound_daw_dsp::kernel::{BlockOutput, RenderKernel};
use unbound_daw_dsp::plan::CompiledRenderPlan;
use unbound_daw_dsp::registry::{DspNodeRegistry, NODE_KIND_OUTPUT};
use unbound_daw_dsp::telemetry::{
    analyze_stereo_slices_detailed, count_active_dsp_nodes, estimate_track_cpu_saving_ratio,
    node_kind_cpu_weight, recommend_track_freeze,
};
use unbound_daw_dsp::{BLOCK_FRAMES, RenderSeed};

use crate::error::McpError;

pub const DEFAULT_BUFFER_FRAMES: u32 = 256;
pub const DEFAULT_PROFILE_DURATION_SECS: f64 = 1.0;
pub const DEFAULT_STRESS_MULTIPLIER: u32 = 1;
pub const MAX_STRESS_MULTIPLIER: u32 = 16;
const STANDARD_BUFFER_SIZES: [u32; 6] = [64, 128, 256, 512, 1024, 2048];
const MAX_DURATION_SECS: f64 = 30.0;
const HOT_TRACK_SHARE_THRESHOLD_PCT: f64 = 25.0;
const SIMPLIFY_FX_MIN_NODES: u32 = 4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerfProfileOptions {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub duration_secs: f64,
    pub seed: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerfStressGateOptions {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub duration_secs: f64,
    pub track_multiplier: u32,
    pub seed: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackHotspotEntry {
    pub rank: usize,
    pub track_id: TrackId,
    pub track_name: String,
    pub is_frozen: bool,
    pub active_dsp_nodes: u32,
    pub cpu_weight: f64,
    pub cpu_share_pct: f64,
    pub estimated_track_us: f64,
    pub estimated_cpu_saving_ratio: f32,
    pub freeze_recommended: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PerfOptimizationKind {
    FreezeTrack,
    SimplifyFxChain,
    IncreaseBufferSize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PerfOptimizationHint {
    pub kind: PerfOptimizationKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_id: Option<TrackId>,
    pub severity: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimated_saving_ratio: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectPerfProfileReport {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub total_frames: usize,
    pub blocks_rendered: usize,
    pub audio_duration_ms: f64,
    pub total_render_ms: f64,
    pub realtime_factor: f64,
    pub budget_us: f64,
    pub mean_us: f64,
    pub p50_us: f64,
    pub p95_us: f64,
    pub p99_us: f64,
    pub max_us: f64,
    pub track_count: usize,
    pub frozen_track_count: usize,
    pub track_hotspots: Vec<TrackHotspotEntry>,
    pub recommendations: Vec<PerfOptimizationHint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PerfStressGateReport {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub track_multiplier: u32,
    pub effective_track_count: usize,
    pub blocks_rendered: usize,
    pub budget_us: f64,
    pub p50_us: f64,
    pub p95_us: f64,
    pub p99_us: f64,
    pub max_us: f64,
    pub realtime_factor: f64,
    pub realtime_ok: bool,
    pub nan_inf_count: u64,
    pub clip_sample_count: u64,
    pub true_peak_dbtp: f64,
    pub acoustic_ok: bool,
    pub suggested_buffer_frames: u32,
    pub passed: bool,
}

fn validate_buffer_frames(buffer_frames: u32) -> Result<(), McpError> {
    if !STANDARD_BUFFER_SIZES.contains(&buffer_frames) {
        return Err(McpError::invalid_field(
            "buffer_frames",
            format!("buffer_frames must be one of {STANDARD_BUFFER_SIZES:?}, got {buffer_frames}"),
        ));
    }
    Ok(())
}

fn validate_duration_secs(duration_secs: f64) -> Result<(), McpError> {
    if !duration_secs.is_finite() || duration_secs <= 0.0 || duration_secs > MAX_DURATION_SECS {
        return Err(McpError::invalid_field(
            "duration_secs",
            format!("duration_secs must be finite and in (0, {MAX_DURATION_SECS}]"),
        ));
    }
    Ok(())
}

pub fn percentile_us(samples: &[f64], percentile: f64) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let clamped = percentile.clamp(0.0, 100.0);
    let idx = ((clamped / 100.0) * (sorted.len().saturating_sub(1) as f64)).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn budget_us_for(buffer_frames: u32, sample_rate_hz: u32) -> f64 {
    (buffer_frames as f64 / sample_rate_hz as f64) * 1_000_000.0
}

fn suggest_buffer_frames(p99_us: f64, sample_rate_hz: u32) -> u32 {
    let required_us = p99_us * 1.25;
    for &size in &STANDARD_BUFFER_SIZES {
        if budget_us_for(size, sample_rate_hz) >= required_us {
            return size;
        }
    }
    *STANDARD_BUFFER_SIZES.last().unwrap_or(&2048)
}

fn compute_track_cpu_weight(project: &Project, track_id: TrackId) -> (bool, u32, f64, f32, bool) {
    let Some(track) = project.tracks.get(&track_id) else {
        return (false, 0, 0.0, 0.0, false);
    };
    let is_frozen = matches!(track.freeze_state, TrackFreezeState::Frozen(_));
    if is_frozen {
        return (true, 0, 0.0, 0.0, false);
    }
    let mut total_weight = 0.0_f64;
    for node in track.patch.nodes.values() {
        if !node.bypass && node.kind.as_str() != NODE_KIND_OUTPUT {
            total_weight += node_kind_cpu_weight(node.kind.as_str());
        }
    }
    let active_nodes = count_active_dsp_nodes(track);
    let saving_ratio = estimate_track_cpu_saving_ratio(track);
    let freeze_rec = recommend_track_freeze(track, active_nodes, saving_ratio);
    (false, active_nodes, total_weight, saving_ratio, freeze_rec)
}

struct ChunkedRenderResult {
    chunk_times_us: Vec<f64>,
    total_render_ms: f64,
    left: Vec<f32>,
    right: Vec<f32>,
}

fn render_chunked_timings(
    project: &Arc<Project>,
    sample_rate: SampleRate,
    buffer_frames: u32,
    total_frames: usize,
    seed: RenderSeed,
    registry: &DspNodeRegistry,
    capture_audio: bool,
) -> Result<ChunkedRenderResult, McpError> {
    let assets = AudioAssetStore::new();
    let mut plan =
        CompiledRenderPlan::compile_with_assets(project, sample_rate, seed, registry, &assets)?;
    let mut kernel = RenderKernel::new(SampleFrame::new(0));
    let mut block = BlockOutput::zeroed();
    let mut left = if capture_audio {
        Vec::with_capacity(total_frames)
    } else {
        Vec::new()
    };
    let mut right = if capture_audio {
        Vec::with_capacity(total_frames)
    } else {
        Vec::new()
    };

    let target_chunk = buffer_frames as usize;
    let mut chunk_times_us = Vec::with_capacity(total_frames.div_ceil(target_chunk.max(1)));
    let total_start = Instant::now();
    let mut rendered = 0usize;

    while rendered < total_frames {
        let chunk_end = (rendered + target_chunk).min(total_frames);
        let chunk_start = Instant::now();
        while rendered < chunk_end {
            kernel.process_block(&mut plan, true, &[], &mut block);
            let take = (chunk_end - rendered).min(BLOCK_FRAMES);
            if capture_audio {
                left.extend_from_slice(&block.left[..take]);
                right.extend_from_slice(&block.right[..take]);
            }
            rendered += take;
        }
        let elapsed_us = chunk_start.elapsed().as_secs_f64() * 1_000_000.0;
        chunk_times_us.push(elapsed_us);
    }

    let total_render_ms = total_start.elapsed().as_secs_f64() * 1_000.0;
    Ok(ChunkedRenderResult {
        chunk_times_us,
        total_render_ms,
        left,
        right,
    })
}

pub fn profile_project(
    project: &Arc<Project>,
    registry: &DspNodeRegistry,
    options: PerfProfileOptions,
) -> Result<ProjectPerfProfileReport, McpError> {
    let sample_rate = SampleRate::new(options.sample_rate_hz)?;
    validate_buffer_frames(options.buffer_frames)?;
    validate_duration_secs(options.duration_secs)?;

    let total_frames = (options.duration_secs * sample_rate.get() as f64).round() as usize;
    if total_frames == 0 {
        return Err(McpError::invalid_field(
            "duration_secs",
            "duration_secs must produce at least one sample frame",
        ));
    }

    let ChunkedRenderResult {
        chunk_times_us,
        total_render_ms,
        ..
    } = render_chunked_timings(
        project,
        sample_rate,
        options.buffer_frames,
        total_frames,
        RenderSeed::new(options.seed),
        registry,
        false,
    )?;

    let audio_duration_ms = (total_frames as f64 / sample_rate.get() as f64) * 1_000.0;
    let realtime_factor = if audio_duration_ms > 0.0 {
        total_render_ms / audio_duration_ms
    } else {
        0.0
    };
    let budget_us = budget_us_for(options.buffer_frames, sample_rate.get());
    let mean_us = if chunk_times_us.is_empty() {
        0.0
    } else {
        chunk_times_us.iter().sum::<f64>() / chunk_times_us.len() as f64
    };
    let p50_us = percentile_us(&chunk_times_us, 50.0);
    let p95_us = percentile_us(&chunk_times_us, 95.0);
    let p99_us = percentile_us(&chunk_times_us, 99.0);
    let max_us = chunk_times_us.iter().copied().fold(0.0_f64, f64::max);

    let mut raw_hotspots = Vec::with_capacity(project.tracks.len());
    let mut total_weight = 0.0_f64;
    let mut frozen_track_count = 0usize;

    for track in project.tracks.values() {
        let (is_frozen, active_dsp_nodes, cpu_weight, saving_ratio, freeze_recommended) =
            compute_track_cpu_weight(project, track.id);
        if is_frozen {
            frozen_track_count += 1;
        }
        total_weight += cpu_weight;
        raw_hotspots.push((
            track.id,
            track.name.as_str().to_string(),
            is_frozen,
            active_dsp_nodes,
            cpu_weight,
            saving_ratio,
            freeze_recommended,
        ));
    }

    raw_hotspots.sort_by(|a, b| {
        b.4.total_cmp(&a.4)
            .then_with(|| b.3.cmp(&a.3))
            .then_with(|| a.0.cmp(&b.0))
            .then(Ordering::Equal)
    });

    let mut track_hotspots = Vec::with_capacity(raw_hotspots.len());
    let mut recommendations = Vec::new();

    for (
        idx,
        (
            track_id,
            track_name,
            is_frozen,
            active_dsp_nodes,
            cpu_weight,
            saving_ratio,
            freeze_recommended,
        ),
    ) in raw_hotspots.into_iter().enumerate()
    {
        let cpu_share_pct = if total_weight > 0.0 {
            (cpu_weight / total_weight) * 100.0
        } else {
            0.0
        };
        let estimated_track_us = if total_weight > 0.0 {
            mean_us * (cpu_weight / total_weight)
        } else {
            0.0
        };

        if !is_frozen && (freeze_recommended || cpu_share_pct >= HOT_TRACK_SHARE_THRESHOLD_PCT) {
            recommendations.push(PerfOptimizationHint {
                kind: PerfOptimizationKind::FreezeTrack,
                track_id: Some(track_id),
                severity: if cpu_share_pct >= 40.0 {
                    "high".to_string()
                } else {
                    "medium".to_string()
                },
                message: format!(
                    "Track '{}' consumes {:.1}% estimated DSP weight ({} active nodes); freezing can save ~{:.0}% CPU.",
                    track_name,
                    cpu_share_pct,
                    active_dsp_nodes,
                    saving_ratio * 100.0
                ),
                estimated_saving_ratio: Some(saving_ratio),
            });
        }
        if !is_frozen && active_dsp_nodes >= SIMPLIFY_FX_MIN_NODES {
            recommendations.push(PerfOptimizationHint {
                kind: PerfOptimizationKind::SimplifyFxChain,
                track_id: Some(track_id),
                severity: "medium".to_string(),
                message: format!(
                    "Track '{}' has {} active DSP nodes; consider bypassing or consolidating effects.",
                    track_name, active_dsp_nodes
                ),
                estimated_saving_ratio: None,
            });
        }

        track_hotspots.push(TrackHotspotEntry {
            rank: idx + 1,
            track_id,
            track_name,
            is_frozen,
            active_dsp_nodes,
            cpu_weight,
            cpu_share_pct,
            estimated_track_us,
            estimated_cpu_saving_ratio: saving_ratio,
            freeze_recommended,
        });
    }

    if p99_us > budget_us {
        let suggested = suggest_buffer_frames(p99_us, sample_rate.get());
        recommendations.push(PerfOptimizationHint {
            kind: PerfOptimizationKind::IncreaseBufferSize,
            track_id: None,
            severity: "high".to_string(),
            message: format!(
                "Block p99 ({p99_us:.1} us) exceeds buffer budget ({budget_us:.1} us); suggest buffer_frames={suggested}."
            ),
            estimated_saving_ratio: None,
        });
    }

    Ok(ProjectPerfProfileReport {
        sample_rate_hz: sample_rate.get(),
        buffer_frames: options.buffer_frames,
        total_frames,
        blocks_rendered: chunk_times_us.len(),
        audio_duration_ms,
        total_render_ms,
        realtime_factor,
        budget_us,
        mean_us,
        p50_us,
        p95_us,
        p99_us,
        max_us,
        track_count: project.tracks.len(),
        frozen_track_count,
        track_hotspots,
        recommendations,
    })
}

fn expand_project_for_stress(
    project: &Project,
    track_multiplier: u32,
) -> Result<Arc<Project>, McpError> {
    if track_multiplier <= 1 {
        return Ok(Arc::new(project.clone()));
    }
    let mut cloned = project.clone();
    let base_tracks: Vec<_> = project.tracks.values().cloned().collect();
    for copy_idx in 1..track_multiplier {
        for base in &base_tracks {
            let new_track_id = cloned
                .id_allocator
                .allocate_track()
                .map_err(|err| McpError::Internal(err.to_string()))?;
            let mut track = base.clone();
            track.id = new_track_id;
            let new_name = format!("{} #{}", base.name.as_str(), copy_idx + 1);
            track.name = NonEmptyString::new(new_name)?;
            cloned.tracks.insert(new_track_id, track);
        }
    }
    Ok(Arc::new(cloned))
}

pub fn run_stress_gate(
    project: &Arc<Project>,
    registry: &DspNodeRegistry,
    options: PerfStressGateOptions,
) -> Result<PerfStressGateReport, McpError> {
    let sample_rate = SampleRate::new(options.sample_rate_hz)?;
    validate_buffer_frames(options.buffer_frames)?;
    validate_duration_secs(options.duration_secs)?;
    if options.track_multiplier == 0 || options.track_multiplier > MAX_STRESS_MULTIPLIER {
        return Err(McpError::invalid_field(
            "track_multiplier",
            format!("track_multiplier must be in 1..={MAX_STRESS_MULTIPLIER}"),
        ));
    }

    let total_frames = (options.duration_secs * sample_rate.get() as f64).round() as usize;
    if total_frames == 0 {
        return Err(McpError::invalid_field(
            "duration_secs",
            "duration_secs must produce at least one sample frame",
        ));
    }

    let stressed = expand_project_for_stress(project, options.track_multiplier)?;
    let ChunkedRenderResult {
        chunk_times_us,
        total_render_ms,
        left,
        right,
    } = render_chunked_timings(
        &stressed,
        sample_rate,
        options.buffer_frames,
        total_frames,
        RenderSeed::new(options.seed),
        registry,
        true,
    )?;

    let audio_duration_ms = (total_frames as f64 / sample_rate.get() as f64) * 1_000.0;
    let realtime_factor = if audio_duration_ms > 0.0 {
        total_render_ms / audio_duration_ms
    } else {
        0.0
    };
    let budget_us = budget_us_for(options.buffer_frames, sample_rate.get());
    let p50_us = percentile_us(&chunk_times_us, 50.0);
    let p95_us = percentile_us(&chunk_times_us, 95.0);
    let p99_us = percentile_us(&chunk_times_us, 99.0);
    let max_us = chunk_times_us.iter().copied().fold(0.0_f64, f64::max);

    let detailed = analyze_stereo_slices_detailed(&left, &right, sample_rate);
    let realtime_ok = p99_us <= budget_us;
    let acoustic_ok = detailed.core.nan_inf_count == 0
        && detailed.core.clip_sample_count == 0
        && detailed.true_peak_dbtp <= 0.0;
    let suggested_buffer_frames = suggest_buffer_frames(p99_us, sample_rate.get());
    let passed = realtime_ok && acoustic_ok;

    Ok(PerfStressGateReport {
        sample_rate_hz: sample_rate.get(),
        buffer_frames: options.buffer_frames,
        track_multiplier: options.track_multiplier,
        effective_track_count: stressed.tracks.len(),
        blocks_rendered: chunk_times_us.len(),
        budget_us,
        p50_us,
        p95_us,
        p99_us,
        max_us,
        realtime_factor,
        realtime_ok,
        nan_inf_count: detailed.core.nan_inf_count,
        clip_sample_count: detailed.core.clip_sample_count,
        true_peak_dbtp: detailed.true_peak_dbtp,
        acoustic_ok,
        suggested_buffer_frames,
        passed,
    })
}
