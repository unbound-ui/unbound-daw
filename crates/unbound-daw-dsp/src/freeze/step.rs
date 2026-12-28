use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{RoundingMode, Tick, TimebaseError};

use crate::DspError;
use crate::automation::{CompiledAutomationMatrix, CompiledParamTarget};
use crate::plan::{CompiledRenderPlan, CompiledTrack};

use super::FreezeRenderError;

const AUTO_SUBBLOCK_FRAMES: usize = 8;

pub(super) fn resolve_content_frame_bounds(
    project: &Project,
    plan: &CompiledRenderPlan,
    track_idx: usize,
    track_id: TrackId,
    range_ticks: Option<(u64, u64)>,
) -> Result<(u64, u64), FreezeRenderError> {
    if let Some((start_tick, end_tick)) = range_ticks {
        let start_frame = plan
            .tempo_integrator
            .tick_to_sample(Tick::new(start_tick), RoundingMode::Nearest)
            .map_err(DspError::from)?
            .get();
        let raw_end = plan
            .tempo_integrator
            .tick_to_sample(Tick::new(end_tick), RoundingMode::Ceil)
            .map_err(DspError::from)?
            .get();
        let end_frame = raw_end.max(start_frame.saturating_add(1));
        return Ok((start_frame, end_frame));
    }

    let compiled_track = &plan.tracks[track_idx];
    let mut end_frame = 0_u64;

    if let Some(last_event) = compiled_track.events.last() {
        end_frame = end_frame.max(last_event.frame.saturating_add(1));
    }

    for clip in &compiled_track.audio_clips {
        end_frame = end_frame.max(clip.end_frame);
    }

    if let Some(frozen) = &compiled_track.frozen_bypass {
        end_frame = end_frame.max(frozen.frame_count);
    }

    if let Some(model_track) = project.tracks.get(&track_id) {
        for clip in model_track.clips.values() {
            let clip_end_tick = clip
                .start
                .checked_add(clip.duration)
                .ok_or(DspError::Timebase(TimebaseError::Overflow))?;
            let clip_end_frame = plan
                .tempo_integrator
                .tick_to_sample(clip_end_tick, RoundingMode::Ceil)
                .map_err(DspError::from)?
                .get();
            end_frame = end_frame.max(clip_end_frame);
        }
    }

    Ok((0, end_frame))
}

pub(super) fn has_track_node_targets(
    automation: &CompiledAutomationMatrix,
    track_idx: usize,
) -> bool {
    automation.targets.iter().any(|t| {
        matches!(
            t.target,
            CompiledParamTarget::TrackNodeParam { track_idx: ti, .. } if ti == track_idx
        )
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_content_step(
    plan: &mut CompiledRenderPlan,
    track_idx: usize,
    start_frame: u64,
    step: usize,
    sr_hz: f64,
    has_automation: bool,
    track_has_node_auto: bool,
    left_out: &mut Vec<f32>,
    right_out: &mut Vec<f32>,
) {
    if has_automation {
        for (i, frame_slot) in plan.automation.block_frames.iter_mut().enumerate() {
            let offset = i.min(step.saturating_sub(1)) as u64;
            *frame_slot = start_frame.saturating_add(offset);
        }
        plan.automation.prepare_modulators_with_tempo(
            &plan.tracks,
            sr_hz,
            true,
            &plan.tempo_integrator,
        );
    }

    if track_has_node_auto {
        let mut local = 0usize;
        while local < step {
            let sub_len = (step - local).min(AUTO_SUBBLOCK_FRAMES);
            apply_track_node_params(
                &mut plan.automation,
                track_idx,
                &mut plan.tracks[track_idx],
                local,
            );
            plan.tracks[track_idx].render_segment(
                start_frame.saturating_add(local as u64),
                local,
                sub_len,
            );
            local += sub_len;
        }
    } else {
        plan.tracks[track_idx].render_segment(start_frame, 0, step);
    }

    push_track_pre_fader_slice(&plan.tracks[track_idx], step, left_out, right_out);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_tail_step(
    plan: &mut CompiledRenderPlan,
    track_idx: usize,
    hold_frame: u64,
    step: usize,
    sr_hz: f64,
    has_automation: bool,
    track_has_node_auto: bool,
    left_out: &mut Vec<f32>,
    right_out: &mut Vec<f32>,
) {
    if has_automation {
        plan.automation.block_frames.fill(hold_frame);
        plan.automation.prepare_modulators_with_tempo(
            &plan.tracks,
            sr_hz,
            false,
            &plan.tempo_integrator,
        );
    }

    if track_has_node_auto {
        let mut local = 0usize;
        while local < step {
            let sub_len = (step - local).min(AUTO_SUBBLOCK_FRAMES);
            apply_track_node_params(
                &mut plan.automation,
                track_idx,
                &mut plan.tracks[track_idx],
                local,
            );
            plan.tracks[track_idx].render_tail_only(local, sub_len);
            local += sub_len;
        }
    } else {
        plan.tracks[track_idx].render_tail_only(0, step);
    }

    push_track_pre_fader_slice(&plan.tracks[track_idx], step, left_out, right_out);
}

fn push_track_pre_fader_slice(
    track: &CompiledTrack,
    step: usize,
    left_out: &mut Vec<f32>,
    right_out: &mut Vec<f32>,
) {
    let out_idx = track.output_buffer_idx;
    let src_l = &track.scratch_l[out_idx][..step];
    let src_r = &track.scratch_r[out_idx][..step];
    for i in 0..step {
        left_out.push(src_l[i] as f32);
        right_out.push(src_r[i] as f32);
    }
}

fn apply_track_node_params(
    automation: &mut CompiledAutomationMatrix,
    track_idx: usize,
    track: &mut CompiledTrack,
    sample_idx: usize,
) {
    let target_count = automation.targets.len();
    for t_idx in 0..target_count {
        if let CompiledParamTarget::TrackNodeParam {
            track_idx: ti,
            node_idx,
            param_hash,
        } = automation.targets[t_idx].target
            && ti == track_idx
            && let Some(val) = automation.evaluate_target_at(t_idx, sample_idx)
        {
            track.nodes[node_idx]
                .processor
                .set_float_param_by_hash(param_hash, val);
        }
    }
}
