use std::collections::BTreeMap;
use std::sync::Arc;

use unbound_daw_core::automation::AutomationTarget;
use unbound_daw_core::bundle::sha256_hex;
use unbound_daw_core::freeze::{StemTelemetryReport, TrackFreezeState};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::{BusTarget, GainDb, Pan, Project, Track};
use unbound_daw_core::timebase::{RoundingMode, SampleFrame, SampleRate, Tick, TickRange};
use unbound_daw_dsp::{
    DspNodeRegistry, NODE_KIND_DRUM_KIT, NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_PARAMETRIC_EQ,
    NODE_KIND_FX_REVERB, NODE_KIND_FX_SOFT_LIMITER, NODE_KIND_FX_STEREO_CHORUS,
    NODE_KIND_FX_STEREO_DELAY, NODE_KIND_FX_STEREO_IMAGER, NODE_KIND_FX_SVF_FILTER,
    NODE_KIND_OUTPUT, NODE_KIND_SYNTH_BASS, NODE_KIND_SYNTH_LEAD, NODE_KIND_SYNTH_PAD,
    NODE_KIND_SYNTH_PLUCK, NODE_KIND_SYNTH_POLY, NODE_KIND_SYNTH_WIND, OfflineRenderer, RenderSeed,
    TempoIntegrator,
};

use crate::error::McpError;
use crate::telemetry_gate::{DetailedAcousticReport, analyze_stereo_detailed_report};

pub(crate) const DEFAULT_FREEZE_TAIL_SECONDS: f32 = 2.0;
pub(crate) const MAX_FREEZE_TAIL_SECONDS: f32 = 30.0;
pub(crate) const MIN_NORMALIZE_PEAK_DBFS: f32 = -60.0;
pub(crate) const MAX_NORMALIZE_PEAK_DBFS: f32 = 0.0;
pub(crate) const DEFAULT_CPU_SAVING_THRESHOLD: f32 = 0.15;

const DEFAULT_FALLBACK_BAR_TICKS: u64 = 3_840;
const SILENCE_WINDOW_FRAMES: usize = 2_048;
const SILENCE_THRESHOLD: f32 = 1e-5;
const FADE_OUT_FRAMES: usize = 64;
const STEM_AUTO_RECOMMEND_MIN_NODES: u32 = 3;
const STEM_AUTO_RECOMMEND_MIN_RATIO: f32 = 0.35;

#[derive(Debug, Clone, Copy)]
pub(crate) struct StemRenderParams {
    pub range_ticks: Option<(u64, u64)>,
    pub sample_rate: SampleRate,
    pub seed: RenderSeed,
    pub tail_seconds: f32,
    pub normalize_peak_dbfs: Option<f32>,
    pub max_duration_secs: f64,
}

#[derive(Debug, Clone)]
pub(crate) struct RenderedTrackStem {
    pub start_tick: u64,
    pub content_end_tick: u64,
    pub sample_rate: SampleRate,
    pub frame_count: u64,
    pub tail_frames: u64,
    pub sha256_hex: String,
    pub content_fnv1a_64: u64,
    pub acoustic_report: DetailedAcousticReport,
}

#[derive(Debug, Clone)]
pub(crate) struct StemAnalysisEntry {
    pub track_name: String,
    pub is_frozen: bool,
    pub tail_duration_secs: f32,
    pub report: StemTelemetryReport,
}

pub(crate) fn render_track_pre_fader_stem(
    project: &Project,
    track_id: TrackId,
    params: StemRenderParams,
    registry: &DspNodeRegistry,
) -> Result<RenderedTrackStem, McpError> {
    let track = project
        .tracks
        .get(&track_id)
        .ok_or(unbound_daw_core::bus::BusError::TrackNotFound(track_id))?;

    let (start_tick, content_end_tick) =
        resolve_track_tick_range(project, track, params.range_ticks);
    let tick_range = TickRange::new(Tick::new(start_tick), Tick::new(content_end_tick))
        .map_err(|err| McpError::TelemetryInvalid(format!("invalid tick range: {err}")))?;

    let (start_sample, content_end_sample) =
        tick_range_to_samples(project, tick_range, params.sample_rate)?;
    let content_frames = content_end_sample
        .get()
        .saturating_sub(start_sample.get())
        .max(1);
    let max_tail_frames =
        (f64::from(params.tail_seconds) * f64::from(params.sample_rate.get())).ceil() as u64;
    let total_budget_frames = content_frames.saturating_add(max_tail_frames);
    let budget_duration_secs = (total_budget_frames as f64) / f64::from(params.sample_rate.get());
    if budget_duration_secs > params.max_duration_secs {
        return Err(McpError::TelemetryInvalid(format!(
            "render duration {budget_duration_secs:.3}s exceeds limit {:.3}s",
            params.max_duration_secs
        )));
    }

    let isolated = Arc::new(build_isolated_pre_fader_project(project, track));
    let render_end_sample = SampleFrame::new(start_sample.get() + total_budget_frames);
    let rendered = OfflineRenderer::render_buffer(
        &isolated,
        params.sample_rate,
        params.seed,
        start_sample,
        render_end_sample,
        registry,
    )?;

    let mut left = rendered.left;
    let mut right = rendered.right;
    let content_len = usize::try_from(content_frames).unwrap_or(left.len());
    let final_len = trim_tail_silence(&left, &right, content_len);
    left.truncate(final_len);
    right.truncate(final_len);

    if final_len > content_len {
        apply_linear_fade_out(&mut left, &mut right, FADE_OUT_FRAMES);
    }

    if let Some(target_db) = params.normalize_peak_dbfs {
        normalize_stereo_peak(&mut left, &mut right, target_db);
    }

    let frame_count = left.len().min(right.len()) as u64;
    let tail_frames = frame_count.saturating_sub(content_frames);
    let wav_bytes = encode_float32_stereo_wav_bytes(params.sample_rate.get(), &left, &right);
    let digest_hex = sha256_hex(&wav_bytes);
    let content_fnv1a_64 = fnv1a_64(&wav_bytes);
    let acoustic_report = analyze_stereo_detailed_report(&left, &right, params.sample_rate);

    Ok(RenderedTrackStem {
        start_tick,
        content_end_tick,
        sample_rate: params.sample_rate,
        frame_count,
        tail_frames,
        sha256_hex: digest_hex,
        content_fnv1a_64,
        acoustic_report,
    })
}

pub(crate) fn analyze_single_track_stem(
    project: &Project,
    track_id: TrackId,
    range_ticks: Option<(u64, u64)>,
    sample_rate: SampleRate,
    seed: RenderSeed,
    max_duration_secs: f64,
    registry: &DspNodeRegistry,
) -> Result<StemAnalysisEntry, McpError> {
    let track = project
        .tracks
        .get(&track_id)
        .ok_or(unbound_daw_core::bus::BusError::TrackNotFound(track_id))?;

    let stem = render_track_pre_fader_stem(
        project,
        track_id,
        StemRenderParams {
            range_ticks,
            sample_rate,
            seed,
            tail_seconds: DEFAULT_FREEZE_TAIL_SECONDS,
            normalize_peak_dbfs: None,
            max_duration_secs,
        },
        registry,
    )?;

    let is_frozen = matches!(track.freeze_state, TrackFreezeState::Frozen(_));
    let (active_dsp_nodes, estimated_cpu_saving_ratio) = estimate_track_dsp_load(track, is_frozen);
    let freeze_recommended = !is_frozen
        && active_dsp_nodes > 0
        && (active_dsp_nodes >= STEM_AUTO_RECOMMEND_MIN_NODES
            || estimated_cpu_saving_ratio >= STEM_AUTO_RECOMMEND_MIN_RATIO);
    let tail_duration_secs = (stem.tail_frames as f32) / (sample_rate.get() as f32);

    let report = StemTelemetryReport {
        track_id,
        rms_dbfs: stem.acoustic_report.core.rms_dbfs as f32,
        lufs_integrated: stem.acoustic_report.integrated_lufs as f32,
        true_peak_dbtp: stem.acoustic_report.true_peak_dbtp as f32,
        active_dsp_nodes,
        estimated_cpu_saving_ratio,
        freeze_recommended,
    };

    Ok(StemAnalysisEntry {
        track_name: track.name.as_str().to_string(),
        is_frozen,
        tail_duration_secs,
        report,
    })
}

pub(crate) fn frames_to_ticks_ceil(
    project: &Project,
    sample_rate: SampleRate,
    start_tick: u64,
    frame_count: u64,
) -> Result<u64, McpError> {
    let start_sample = if let Some(tempo_map) = &project.tempo_map {
        let integrator = TempoIntegrator::compile(tempo_map.clone(), sample_rate)
            .map_err(|err| McpError::TelemetryInvalid(format!("invalid tempo map: {err}")))?;
        integrator
            .tick_to_sample(Tick::new(start_tick), RoundingMode::Nearest)
            .map_err(|err| McpError::TelemetryInvalid(format!("invalid tempo map: {err}")))?
    } else {
        project.timebase.tick_to_sample(
            Tick::new(start_tick),
            sample_rate,
            RoundingMode::Nearest,
        )?
    };
    let end_sample = SampleFrame::new(start_sample.get().saturating_add(frame_count));
    let end_tick = project
        .timebase
        .sample_to_tick(end_sample, sample_rate, RoundingMode::Ceil)?;
    Ok(end_tick.get().saturating_sub(start_tick).max(1))
}

fn estimate_track_dsp_load(track: &Track, is_frozen: bool) -> (u32, f32) {
    if is_frozen {
        return (0, 0.0);
    }
    let mut active_nodes = 0_u32;
    let mut total_weight = 0.0_f64;
    for node in track.patch.nodes.values() {
        if node.bypass || node.kind.as_str() == NODE_KIND_OUTPUT {
            continue;
        }
        active_nodes = active_nodes.saturating_add(1);
        total_weight += node_kind_cpu_weight(node.kind.as_str());
    }
    if active_nodes == 0 || total_weight <= 0.0 {
        return (0, 0.0);
    }
    let ratio = (total_weight / (total_weight + 1.0)).clamp(0.0, 0.95) as f32;
    (active_nodes, ratio)
}

fn node_kind_cpu_weight(kind: &str) -> f64 {
    match kind {
        NODE_KIND_OUTPUT => 0.0,
        NODE_KIND_SYNTH_PAD => 0.55,
        NODE_KIND_SYNTH_POLY => 0.50,
        NODE_KIND_FX_REVERB => 0.48,
        NODE_KIND_SYNTH_WIND => 0.45,
        NODE_KIND_SYNTH_PLUCK => 0.40,
        NODE_KIND_SYNTH_LEAD | NODE_KIND_DRUM_KIT => 0.38,
        NODE_KIND_SYNTH_BASS => 0.35,
        NODE_KIND_FX_STEREO_CHORUS => 0.28,
        NODE_KIND_FX_STEREO_DELAY => 0.25,
        NODE_KIND_FX_PARAMETRIC_EQ => 0.22,
        NODE_KIND_FX_COMPRESSOR => 0.20,
        NODE_KIND_FX_SVF_FILTER => 0.18,
        NODE_KIND_FX_SOFT_LIMITER => 0.16,
        NODE_KIND_FX_STEREO_IMAGER => 0.14,
        _ => 0.20,
    }
}

fn resolve_track_tick_range(
    project: &Project,
    track: &Track,
    range_ticks: Option<(u64, u64)>,
) -> (u64, u64) {
    if let Some((start, end)) = range_ticks {
        return (start, end);
    }
    let track_end = max_track_content_end_tick(track);
    if track_end > 0 {
        return (0, track_end);
    }
    let project_end = project
        .tracks
        .values()
        .map(max_track_content_end_tick)
        .max()
        .unwrap_or(0);
    if project_end > 0 {
        return (0, project_end);
    }
    (0, DEFAULT_FALLBACK_BAR_TICKS)
}

fn max_track_content_end_tick(track: &Track) -> u64 {
    let midi_end = track
        .clips
        .values()
        .map(|clip| clip.start.get().saturating_add(clip.duration.get()))
        .max()
        .unwrap_or(0);
    let audio_end = track
        .audio_clips
        .values()
        .map(|clip| clip.start.get().saturating_add(clip.duration.get()))
        .max()
        .unwrap_or(0);
    midi_end.max(audio_end)
}

fn tick_range_to_samples(
    project: &Project,
    tick_range: TickRange,
    sample_rate: SampleRate,
) -> Result<(SampleFrame, SampleFrame), McpError> {
    if let Some(tempo_map) = &project.tempo_map {
        let integrator = TempoIntegrator::compile(tempo_map.clone(), sample_rate)
            .map_err(|err| McpError::TelemetryInvalid(format!("invalid tempo map: {err}")))?;
        let start = integrator
            .tick_to_sample(tick_range.start(), RoundingMode::Nearest)
            .map_err(|err| McpError::TelemetryInvalid(format!("invalid tempo map: {err}")))?;
        let end = integrator
            .tick_to_sample(tick_range.end(), RoundingMode::Nearest)
            .map_err(|err| McpError::TelemetryInvalid(format!("invalid tempo map: {err}")))?;
        Ok((start, end))
    } else {
        let sample_range = project.timebase.tick_range_to_sample_range(
            tick_range,
            sample_rate,
            RoundingMode::Nearest,
        )?;
        Ok((sample_range.start(), sample_range.end()))
    }
}

fn build_isolated_pre_fader_project(project: &Project, track: &Track) -> Project {
    let mut isolated_track = track.clone();
    isolated_track.mute = false;
    isolated_track.solo = false;
    if let Ok(zero_db) = GainDb::new(0.0) {
        isolated_track.gain_db = zero_db;
    }
    if let Ok(center_pan) = Pan::new(0.0) {
        isolated_track.pan = center_pan;
    }
    isolated_track.output_target = BusTarget::Master;
    isolated_track.sends.clear();

    let mut tracks = BTreeMap::new();
    tracks.insert(isolated_track.id, isolated_track);

    let automation_lanes = project
        .automation_lanes
        .iter()
        .filter(|(_, lane)| {
            matches!(
                lane.target,
                AutomationTarget::TrackNodeParam { track_id, .. } if track_id == track.id
            )
        })
        .map(|(&id, lane)| (id, lane.clone()))
        .collect();

    let modulation_routes = project
        .modulation_routes
        .iter()
        .filter(|(_, route)| {
            matches!(
                route.target,
                AutomationTarget::TrackNodeParam { track_id, .. } if track_id == track.id
            )
        })
        .map(|(&id, route)| (id, route.clone()))
        .collect();

    Project {
        name: project.name.clone(),
        revision: project.revision,
        timebase: project.timebase,
        tempo_map: project.tempo_map.clone(),
        loop_enabled: false,
        loop_region: None,
        id_allocator: project.id_allocator.clone(),
        tracks,
        buses: BTreeMap::new(),
        master_fx: None,
        automation_lanes,
        modulators: project.modulators.clone(),
        modulation_routes,
        audio_assets: project.audio_assets.clone(),
        extra_fields: BTreeMap::new(),
    }
}

fn trim_tail_silence(left: &[f32], right: &[f32], content_frames: usize) -> usize {
    let total = left.len().min(right.len());
    let start = content_frames.min(total);
    if start >= total {
        return total;
    }
    let mut quiet_run = 0_usize;
    for idx in start..total {
        if left[idx].abs() <= SILENCE_THRESHOLD && right[idx].abs() <= SILENCE_THRESHOLD {
            quiet_run += 1;
            if quiet_run >= SILENCE_WINDOW_FRAMES {
                let silence_start = idx + 1 - quiet_run;
                return silence_start.max(start);
            }
        } else {
            quiet_run = 0;
        }
    }
    total
}

fn apply_linear_fade_out(left: &mut [f32], right: &mut [f32], fade_frames: usize) {
    let len = left.len().min(right.len());
    let actual_fade = fade_frames.min(len);
    if actual_fade == 0 {
        return;
    }
    let start = len - actual_fade;
    let denom = actual_fade as f32;
    for offset in 0..actual_fade {
        let gain = 1.0_f32 - ((offset + 1) as f32 / denom);
        left[start + offset] *= gain;
        right[start + offset] *= gain;
    }
}

fn normalize_stereo_peak(left: &mut [f32], right: &mut [f32], target_peak_dbfs: f32) {
    let peak = left
        .iter()
        .chain(right.iter())
        .fold(0.0_f64, |acc, &sample| acc.max(f64::from(sample).abs()));
    if peak <= 1e-9 {
        return;
    }
    let target_linear = 10.0_f64.powf(f64::from(target_peak_dbfs) / 20.0);
    let scale = (target_linear / peak) as f32;
    for sample in left.iter_mut() {
        *sample *= scale;
    }
    for sample in right.iter_mut() {
        *sample *= scale;
    }
}

fn encode_float32_stereo_wav_bytes(sample_rate: u32, left: &[f32], right: &[f32]) -> Vec<u8> {
    let frames = left.len().min(right.len());
    let data_bytes = (frames * 2 * 4) as u32;
    let riff_size = 36_u32.saturating_add(data_bytes);
    let byte_rate = sample_rate.saturating_mul(8);
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&3_u16.to_le_bytes());
    out.extend_from_slice(&2_u16.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&8_u16.to_le_bytes());
    out.extend_from_slice(&32_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for i in 0..frames {
        out.extend_from_slice(&left[i].to_le_bytes());
        out.extend_from_slice(&right[i].to_le_bytes());
    }
    out
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}
