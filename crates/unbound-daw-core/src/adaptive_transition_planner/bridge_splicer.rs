use crate::adaptive_transition_planner::error::TransitionPlannerError;
use crate::adaptive_transition_planner::fade_window::{
    PlannedFadeWindow, PlannerFadeConfig, plan_dest_fade_in_window, plan_source_fade_out_window,
};
use crate::adaptive_transition_planner::graph_audit::PlannerSegmentSummary;
use crate::adaptive_transition_planner::sync_resolver::{
    SYNC_POLICY_CUSTOM_CUE, beat_duration_ticks, resolve_next_sync_tick, ticks_to_samples,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransitionPlanRequest {
    pub source: PlannerSegmentSummary,
    pub destination: PlannerSegmentSummary,
    pub bridge: Option<PlannerSegmentSummary>,
    pub now_tick: u64,
    pub timeline_origin_sample: u64,
    pub sample_rate_hz: u32,
    pub sync_policy_code: u8,
    pub grid_ticks: u64,
    pub target_custom_cue_tag: Option<u32>,
    pub fade: PlannerFadeConfig,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlannedSegmentTransition {
    pub source_segment_id: u32,
    pub dest_segment_id: u32,
    pub bridge_segment_id: Option<u32>,
    pub sync_tick: u64,
    pub sync_sample: u64,
    pub source_fade_out: PlannedFadeWindow,
    pub dest_pre_entry_start_sample: u64,
    pub dest_fade_in: PlannedFadeWindow,
    pub bridge_entry_sample: Option<u64>,
    pub bridge_exit_sample: Option<u64>,
}

pub fn validate_segment_summary(
    segment: &PlannerSegmentSummary,
) -> Result<(), TransitionPlannerError> {
    if segment.bpm_milli == 0 {
        return Err(TransitionPlannerError::InvalidBpmMilli {
            bpm_milli: segment.bpm_milli,
        });
    }
    let _ = beat_duration_ticks(segment.beats_per_bar, segment.beat_unit_den)?;
    if segment.entry_cue_tick >= segment.exit_cue_tick
        || segment.exit_cue_tick > segment.total_length_ticks
    {
        return Err(TransitionPlannerError::InvalidSegmentBounds {
            segment_id: segment.segment_id,
            entry_cue_tick: segment.entry_cue_tick,
            exit_cue_tick: segment.exit_cue_tick,
            total_length_ticks: segment.total_length_ticks,
        });
    }
    Ok(())
}

pub fn splice_bridge_span(
    bridge: &PlannerSegmentSummary,
    sync_sample: u64,
    sample_rate_hz: u32,
) -> Result<(u64, u64), TransitionPlannerError> {
    validate_segment_summary(bridge).map_err(|err| {
        TransitionPlannerError::InvalidBridgeSegment {
            bridge_segment_id: bridge.segment_id,
            reason_zh: err.to_string(),
        }
    })?;
    let body_ticks = bridge.exit_cue_tick - bridge.entry_cue_tick;
    let body_samples = ticks_to_samples(body_ticks, bridge.bpm_milli, sample_rate_hz)?;
    if body_samples == 0 {
        return Err(TransitionPlannerError::InvalidBridgeSegment {
            bridge_segment_id: bridge.segment_id,
            reason_zh: String::from("桥段主体采样时长为零"),
        });
    }
    let bridge_exit_sample = sync_sample.checked_add(body_samples).ok_or(
        TransitionPlannerError::ArithmeticOverflow {
            context: "bridge_exit_sample",
        },
    )?;
    Ok((sync_sample, bridge_exit_sample))
}

pub fn plan_horizontal_transition(
    req: &TransitionPlanRequest,
) -> Result<PlannedSegmentTransition, TransitionPlannerError> {
    if req.sample_rate_hz == 0 {
        return Err(TransitionPlannerError::InvalidSampleRate {
            sample_rate_hz: req.sample_rate_hz,
        });
    }
    validate_segment_summary(&req.source)?;
    validate_segment_summary(&req.destination)?;

    let custom_cue_ticks: Vec<u64> = if req.sync_policy_code == SYNC_POLICY_CUSTOM_CUE {
        match req.target_custom_cue_tag {
            Some(tag) => req
                .source
                .custom_cues
                .iter()
                .filter(|cue| cue.cue_tag_id == tag)
                .map(|cue| cue.tick)
                .collect(),
            None => req.source.custom_cues.iter().map(|cue| cue.tick).collect(),
        }
    } else {
        Vec::new()
    };

    let sync_tick = resolve_next_sync_tick(
        req.now_tick,
        req.source.entry_cue_tick,
        req.source.exit_cue_tick,
        req.source.beats_per_bar,
        req.source.beat_unit_den,
        req.sync_policy_code,
        req.grid_ticks,
        &custom_cue_ticks,
    )?;

    let source_sync_sample_in_seg =
        ticks_to_samples(sync_tick, req.source.bpm_milli, req.sample_rate_hz)?;
    let source_total_samples = ticks_to_samples(
        req.source.total_length_ticks,
        req.source.bpm_milli,
        req.sample_rate_hz,
    )?;
    let sync_sample = req
        .timeline_origin_sample
        .checked_add(source_sync_sample_in_seg)
        .ok_or(TransitionPlannerError::ArithmeticOverflow {
            context: "sync_sample",
        })?;

    let source_fade_out = plan_source_fade_out_window(
        sync_sample,
        source_sync_sample_in_seg,
        source_total_samples,
        &req.fade,
        req.sample_rate_hz,
    )?;

    let (bridge_segment_id, bridge_entry_sample, bridge_exit_sample, dest_align_sample) =
        match &req.bridge {
            Some(bridge_seg) => {
                let (entry_sample, exit_sample) =
                    splice_bridge_span(bridge_seg, sync_sample, req.sample_rate_hz)?;
                (
                    Some(bridge_seg.segment_id),
                    Some(entry_sample),
                    Some(exit_sample),
                    exit_sample,
                )
            }
            None => (None, None, None, sync_sample),
        };

    let dest_entry_sample = ticks_to_samples(
        req.destination.entry_cue_tick,
        req.destination.bpm_milli,
        req.sample_rate_hz,
    )?;
    let dest_total_samples = ticks_to_samples(
        req.destination.total_length_ticks,
        req.destination.bpm_milli,
        req.sample_rate_hz,
    )?;
    let (dest_pre_entry_start_sample, dest_fade_in) = plan_dest_fade_in_window(
        dest_align_sample,
        dest_entry_sample,
        dest_total_samples,
        &req.fade,
        req.sample_rate_hz,
    )?;

    Ok(PlannedSegmentTransition {
        source_segment_id: req.source.segment_id,
        dest_segment_id: req.destination.segment_id,
        bridge_segment_id,
        sync_tick,
        sync_sample,
        source_fade_out,
        dest_pre_entry_start_sample,
        dest_fade_in,
        bridge_entry_sample,
        bridge_exit_sample,
    })
}
