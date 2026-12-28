use std::sync::Arc;

use unbound_daw_core::freeze::{BounceInPlaceOptions, FreezeAssetMeta};
use unbound_daw_core::id::{AudioAssetId, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::SampleRate;

use crate::audio_clip::AudioAssetStore;
use crate::plan::CompiledRenderPlan;
use crate::registry::DspNodeRegistry;
use crate::telemetry::{AcousticGatePolicy, ExportAcousticSummary, analyze_stereo_slices_detailed};
use crate::{BLOCK_FRAMES, DspError, RenderSeed};

use super::step::{
    has_track_node_targets, render_content_step, render_tail_step, resolve_content_frame_bounds,
};
use super::tail::{append_truncated_tail_with_fadeout, apply_peak_normalization};
use super::wav_codec::{compute_wav_sha256_hex, encode_stereo_f32_wav_bytes};
use super::{
    BounceRenderConfig, BounceRenderOutput, FREEZE_RENDER_BLOCK_FRAMES, FREEZE_STEREO_CHANNELS,
    FreezeRenderConfig, FreezeRenderError, FreezeRenderOutput, MAX_NORMALIZE_PEAK_DBFS,
    MAX_TAIL_SECONDS, MIN_NORMALIZE_PEAK_DBFS,
};

struct IsolatedTrackRender {
    start_frame: u64,
    content_frames: u64,
    tail_frames: u64,
    left: Vec<f32>,
    right: Vec<f32>,
}

pub fn render_track_freeze(
    project: &Arc<Project>,
    track_id: TrackId,
    config: &FreezeRenderConfig,
    registry: &DspNodeRegistry,
    assets: &AudioAssetStore,
) -> Result<FreezeRenderOutput, FreezeRenderError> {
    validate_tail_seconds(config.tail_seconds)?;
    config.acoustic_policy.validate()?;

    let rendered = render_isolated_track_pre_fader(
        project,
        track_id,
        config.sample_rate,
        config.seed,
        None,
        config.tail_seconds,
        registry,
        assets,
    )?;

    let (wav_bytes, asset_meta, acoustic_report, acoustic_verdict, acoustic_summary) =
        finalize_rendered_audio(
            &rendered.left,
            &rendered.right,
            rendered.tail_frames,
            config.sample_rate,
            config.asset_id,
            project.revision.get(),
            &config.acoustic_policy,
            config.enforce_acoustic_gate,
        )?;

    Ok(FreezeRenderOutput {
        sample_rate: config.sample_rate,
        left: rendered.left,
        right: rendered.right,
        wav_bytes,
        asset_meta,
        acoustic_report,
        acoustic_verdict,
        acoustic_summary,
    })
}

pub fn render_bounce_in_place(
    project: &Arc<Project>,
    options: &BounceInPlaceOptions,
    config: &BounceRenderConfig,
    registry: &DspNodeRegistry,
    assets: &AudioAssetStore,
) -> Result<BounceRenderOutput, FreezeRenderError> {
    validate_tail_seconds(options.tail_seconds)?;
    if let Some((start, end)) = options.range_ticks
        && start >= end
    {
        return Err(FreezeRenderError::InvalidRangeTicks { start, end });
    }
    if let Some(target_dbfs) = options.normalize_peak_dbfs
        && (!target_dbfs.is_finite()
            || !(MIN_NORMALIZE_PEAK_DBFS..=MAX_NORMALIZE_PEAK_DBFS).contains(&target_dbfs))
    {
        return Err(FreezeRenderError::InvalidNormalizePeakDbfs { target_dbfs });
    }
    config.acoustic_policy.validate()?;

    let mut rendered = render_isolated_track_pre_fader(
        project,
        options.track_id,
        config.sample_rate,
        config.seed,
        options.range_ticks,
        options.tail_seconds,
        registry,
        assets,
    )?;

    let applied_gain_linear = match options.normalize_peak_dbfs {
        Some(target_dbfs) => {
            apply_peak_normalization(&mut rendered.left, &mut rendered.right, target_dbfs)
        }
        None => 1.0,
    };

    let (wav_bytes, asset_meta, acoustic_report, acoustic_verdict, acoustic_summary) =
        finalize_rendered_audio(
            &rendered.left,
            &rendered.right,
            rendered.tail_frames,
            config.sample_rate,
            config.asset_id,
            project.revision.get(),
            &config.acoustic_policy,
            config.enforce_acoustic_gate,
        )?;

    Ok(BounceRenderOutput {
        sample_rate: config.sample_rate,
        start_frame: rendered.start_frame,
        content_frames: rendered.content_frames,
        tail_frames: rendered.tail_frames,
        left: rendered.left,
        right: rendered.right,
        wav_bytes,
        asset_meta,
        applied_gain_linear,
        acoustic_report,
        acoustic_verdict,
        acoustic_summary,
    })
}

#[allow(clippy::too_many_arguments)]
fn finalize_rendered_audio(
    left: &[f32],
    right: &[f32],
    tail_frames: u64,
    sample_rate: SampleRate,
    asset_id: AudioAssetId,
    source_revision: u64,
    policy: &AcousticGatePolicy,
    enforce_gate: bool,
) -> Result<
    (
        Vec<u8>,
        FreezeAssetMeta,
        crate::DetailedAcousticReport,
        crate::AcousticGateVerdict,
        ExportAcousticSummary,
    ),
    FreezeRenderError,
> {
    let acoustic_report = analyze_stereo_slices_detailed(left, right, sample_rate);
    let acoustic_verdict = policy.evaluate(&acoustic_report);
    let acoustic_summary =
        ExportAcousticSummary::from_detailed_report(&acoustic_report, &acoustic_verdict);

    if enforce_gate && !acoustic_verdict.passed() {
        return Err(FreezeRenderError::AcousticGateRejected {
            findings: acoustic_verdict.findings,
        });
    }

    let wav_bytes = encode_stereo_f32_wav_bytes(sample_rate, left, right)?;
    let sha256_hex = compute_wav_sha256_hex(&wav_bytes);
    let frame_count = left.len().min(right.len()) as u64;
    let clamped_tail = tail_frames.min(frame_count);

    let asset_meta = FreezeAssetMeta {
        asset_id,
        sha256_hex,
        sample_rate: sample_rate.get(),
        channels: FREEZE_STEREO_CHANNELS,
        frame_count,
        tail_frames: clamped_tail,
        source_revision,
    };

    Ok((
        wav_bytes,
        asset_meta,
        acoustic_report,
        acoustic_verdict,
        acoustic_summary,
    ))
}

#[allow(clippy::too_many_arguments)]
fn render_isolated_track_pre_fader(
    project: &Arc<Project>,
    track_id: TrackId,
    sample_rate: SampleRate,
    seed: RenderSeed,
    range_ticks: Option<(u64, u64)>,
    tail_seconds: f32,
    registry: &DspNodeRegistry,
    assets: &AudioAssetStore,
) -> Result<IsolatedTrackRender, FreezeRenderError> {
    if !project.tracks.contains_key(&track_id) {
        return Err(FreezeRenderError::TrackNotFound { track_id });
    }

    let mut plan =
        CompiledRenderPlan::compile_with_assets(project, sample_rate, seed, registry, assets)?;
    let track_idx = plan
        .tracks
        .iter()
        .position(|t| t.id == track_id)
        .ok_or(FreezeRenderError::TrackNotFound { track_id })?;

    let (start_frame, content_end_frame) =
        resolve_content_frame_bounds(project, &plan, track_idx, track_id, range_ticks)?;
    let content_frames_u64 = content_end_frame.saturating_sub(start_frame);
    let content_frames =
        usize::try_from(content_frames_u64).map_err(|_| DspError::InvalidRenderRange {
            start: start_frame,
            end: content_end_frame,
        })?;

    let max_tail_frames_u64 = if tail_seconds > 0.0 {
        (f64::from(tail_seconds) * f64::from(sample_rate.get())).ceil() as u64
    } else {
        0
    };
    let max_tail_frames = usize::try_from(max_tail_frames_u64)
        .map_err(|_| FreezeRenderError::InvalidTailSeconds { tail_seconds })?;

    let has_automation = !plan.automation.is_empty();
    let track_has_node_auto = has_automation && has_track_node_targets(&plan.automation, track_idx);
    let sr_hz = f64::from(sample_rate.get());

    let mut left = Vec::with_capacity(content_frames.saturating_add(max_tail_frames));
    let mut right = Vec::with_capacity(content_frames.saturating_add(max_tail_frames));

    let mut cursor = start_frame;
    while cursor < content_end_frame {
        let outer_remaining = (content_end_frame - cursor) as usize;
        let mut outer_todo = outer_remaining.min(FREEZE_RENDER_BLOCK_FRAMES);
        while outer_todo > 0 {
            let step = outer_todo.min(BLOCK_FRAMES);
            render_content_step(
                &mut plan,
                track_idx,
                cursor,
                step,
                sr_hz,
                has_automation,
                track_has_node_auto,
                &mut left,
                &mut right,
            );
            cursor = cursor.saturating_add(step as u64);
            outer_todo -= step;
        }
    }

    let tail_frames = if max_tail_frames > 0 {
        plan.tracks[track_idx].release_sequence_notes();
        if has_automation {
            plan.automation.release_all_adsr();
        }
        let mut tail_left = Vec::with_capacity(max_tail_frames);
        let mut tail_right = Vec::with_capacity(max_tail_frames);
        let mut tail_rendered = 0usize;
        while tail_rendered < max_tail_frames {
            let outer_remaining = max_tail_frames - tail_rendered;
            let mut outer_todo = outer_remaining.min(FREEZE_RENDER_BLOCK_FRAMES);
            while outer_todo > 0 {
                let step = outer_todo.min(BLOCK_FRAMES);
                render_tail_step(
                    &mut plan,
                    track_idx,
                    content_end_frame,
                    step,
                    sr_hz,
                    has_automation,
                    track_has_node_auto,
                    &mut tail_left,
                    &mut tail_right,
                );
                tail_rendered += step;
                outer_todo -= step;
            }
        }
        append_truncated_tail_with_fadeout(&tail_left, &tail_right, &mut left, &mut right)
    } else {
        0
    };

    if left.is_empty() {
        left.resize(BLOCK_FRAMES, 0.0_f32);
        right.resize(BLOCK_FRAMES, 0.0_f32);
    }

    Ok(IsolatedTrackRender {
        start_frame,
        content_frames: content_frames_u64,
        tail_frames,
        left,
        right,
    })
}

fn validate_tail_seconds(tail_seconds: f32) -> Result<(), FreezeRenderError> {
    if !tail_seconds.is_finite() || !(0.0..=MAX_TAIL_SECONDS).contains(&tail_seconds) {
        return Err(FreezeRenderError::InvalidTailSeconds { tail_seconds });
    }
    Ok(())
}
