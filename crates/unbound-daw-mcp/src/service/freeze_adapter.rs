use std::sync::Arc;

use unbound_daw_core::autosave::fnv1a_64;
use unbound_daw_core::freeze::{
    BounceInPlaceOptions, BounceTargetMode, StemTelemetryReport, TrackFreezeState,
};
use unbound_daw_core::id::{AudioAssetId, TrackId};
use unbound_daw_core::model::{Project, Track};
use unbound_daw_core::timebase::{RoundingMode, SampleFrame, SampleRate, Tick};
use unbound_daw_dsp::freeze::{
    BounceRenderConfig, FreezeRenderConfig, FreezeRenderError,
    MAX_NORMALIZE_PEAK_DBFS as DSP_MAX_NORM, MAX_TAIL_SECONDS as DSP_MAX_TAIL,
    MIN_NORMALIZE_PEAK_DBFS as DSP_MIN_NORM, compute_wav_sha256_hex, encode_stereo_f32_wav_bytes,
    render_bounce_in_place, render_track_freeze,
};
use unbound_daw_dsp::telemetry::{
    analyze_project_stems, analyze_track_stem, render_and_analyze_project_stems,
    sort_stem_freeze_recommendations,
};
use unbound_daw_dsp::{AudioAssetStore, DspNodeRegistry, RenderSeed, TempoIntegrator};

use crate::error::McpError;
use crate::telemetry_gate::DetailedAcousticReport;

pub(crate) const DEFAULT_FREEZE_TAIL_SECONDS: f32 = 2.0;
pub(crate) const MAX_FREEZE_TAIL_SECONDS: f32 = DSP_MAX_TAIL;
pub(crate) const MIN_NORMALIZE_PEAK_DBFS: f32 = DSP_MIN_NORM;
pub(crate) const MAX_NORMALIZE_PEAK_DBFS: f32 = DSP_MAX_NORM;
pub(crate) const DEFAULT_CPU_SAVING_THRESHOLD: f32 = 0.15;

const DEFAULT_FALLBACK_BAR_TICKS: u64 = 3_840;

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

fn map_freeze_render_error(err: FreezeRenderError) -> McpError {
    match err {
        FreezeRenderError::TrackNotFound { track_id } => {
            McpError::Bus(unbound_daw_core::bus::BusError::TrackNotFound(track_id))
        }
        FreezeRenderError::Dsp(dsp_err) => McpError::Dsp(dsp_err),
        other => McpError::TelemetryInvalid(other.to_string()),
    }
}

fn placeholder_asset_id(project: &Project) -> AudioAssetId {
    let mut alloc = project.id_allocator.clone();
    alloc
        .allocate_audio_asset()
        .unwrap_or_else(|_| AudioAssetId::new(1))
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

fn check_budget_duration(
    frame_count: u64,
    sample_rate: SampleRate,
    max_duration_secs: f64,
) -> Result<(), McpError> {
    let duration_secs = (frame_count as f64) / f64::from(sample_rate.get());
    if duration_secs > max_duration_secs {
        return Err(McpError::TelemetryInvalid(format!(
            "render duration {duration_secs:.3}s exceeds limit {max_duration_secs:.3}s"
        )));
    }
    Ok(())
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

    let project_arc = Arc::new(project.clone());
    let assets = AudioAssetStore::new();
    let asset_id = placeholder_asset_id(project);

    let (left, right, tail_frames, acoustic_report, wav_bytes, sha256_hex) =
        if params.range_ticks.is_none() && params.normalize_peak_dbfs.is_none() {
            let mut cfg = FreezeRenderConfig::new(asset_id);
            cfg.sample_rate = params.sample_rate;
            cfg.seed = params.seed;
            cfg.tail_seconds = params.tail_seconds;
            cfg.enforce_acoustic_gate = false;
            let out = render_track_freeze(&project_arc, track_id, &cfg, registry, &assets)
                .map_err(map_freeze_render_error)?;
            (
                out.left,
                out.right,
                out.asset_meta.tail_frames,
                out.acoustic_report,
                out.wav_bytes,
                out.asset_meta.sha256_hex,
            )
        } else {
            let mut cfg = BounceRenderConfig::new(asset_id);
            cfg.sample_rate = params.sample_rate;
            cfg.seed = params.seed;
            cfg.enforce_acoustic_gate = false;
            let options = BounceInPlaceOptions {
                track_id,
                range_ticks: params.range_ticks,
                tail_seconds: params.tail_seconds,
                target_mode: BounceTargetMode::ReplaceClipsInPlace,
                normalize_peak_dbfs: params.normalize_peak_dbfs,
            };
            let out = render_bounce_in_place(&project_arc, &options, &cfg, registry, &assets)
                .map_err(map_freeze_render_error)?;
            (
                out.left,
                out.right,
                out.tail_frames,
                out.acoustic_report,
                out.wav_bytes,
                out.asset_meta.sha256_hex,
            )
        };

    let frame_count = left.len().min(right.len()) as u64;
    check_budget_duration(frame_count, params.sample_rate, params.max_duration_secs)?;
    let verified_wav = if wav_bytes.is_empty() {
        encode_stereo_f32_wav_bytes(params.sample_rate, &left, &right)
            .map_err(map_freeze_render_error)?
    } else {
        wav_bytes
    };
    let digest_hex = if sha256_hex.is_empty() {
        compute_wav_sha256_hex(&verified_wav)
    } else {
        sha256_hex
    };
    let content_fnv1a_64 = fnv1a_64(&verified_wav);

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

    let project_arc = Arc::new(project.clone());
    let assets = AudioAssetStore::new();
    let asset_id = placeholder_asset_id(project);
    let mut cfg = BounceRenderConfig::new(asset_id);
    cfg.sample_rate = sample_rate;
    cfg.seed = seed;
    cfg.enforce_acoustic_gate = false;
    let options = BounceInPlaceOptions {
        track_id,
        range_ticks,
        tail_seconds: DEFAULT_FREEZE_TAIL_SECONDS,
        target_mode: BounceTargetMode::ReplaceClipsInPlace,
        normalize_peak_dbfs: None,
    };
    let out = render_bounce_in_place(&project_arc, &options, &cfg, registry, &assets)
        .map_err(map_freeze_render_error)?;
    let frame_count = out.left.len().min(out.right.len()) as u64;
    check_budget_duration(frame_count, sample_rate, max_duration_secs)?;

    let report = analyze_track_stem(track, &out.left, &out.right, sample_rate);
    let is_frozen = matches!(track.freeze_state, TrackFreezeState::Frozen(_));
    let tail_duration_secs = (out.tail_frames as f32) / (sample_rate.get() as f32);

    Ok(StemAnalysisEntry {
        track_name: track.name.as_str().to_string(),
        is_frozen,
        tail_duration_secs,
        report,
    })
}

pub(crate) fn sort_analysis_recommendations(entries: &mut [StemTelemetryReport]) {
    sort_stem_freeze_recommendations(entries);
}

#[allow(dead_code)]
pub(crate) fn analyze_all_project_stems(
    project: &Arc<Project>,
    sample_rate: SampleRate,
    seed: RenderSeed,
    start: SampleFrame,
    end: SampleFrame,
    registry: &DspNodeRegistry,
) -> Result<Vec<StemTelemetryReport>, McpError> {
    let assets = AudioAssetStore::new();
    let mut reports =
        render_and_analyze_project_stems(project, sample_rate, seed, start, end, registry, &assets)
            .map_err(McpError::Dsp)?;
    let _ = analyze_project_stems(project, &std::collections::BTreeMap::new(), sample_rate);
    sort_stem_freeze_recommendations(&mut reports);
    Ok(reports)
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
