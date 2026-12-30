use crate::adaptive_transition_planner::error::TransitionPlannerError;
use crate::adaptive_transition_planner::sync_resolver::ms_to_samples;
use serde::{Deserialize, Serialize};

pub const FADE_CURVE_EQUAL_POWER_COS_SIN: u8 = 0;
pub const FADE_CURVE_LINEAR: u8 = 1;
pub const FADE_CURVE_LOGARITHMIC: u8 = 2;
pub const FADE_CURVE_S_CURVE: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PlannerFadeConfig {
    pub source_fade_out_ms: f64,
    pub source_fade_offset_ms: f64,
    pub dest_fade_in_ms: f64,
    pub dest_fade_offset_ms: f64,
    pub curve_code: u8,
    pub play_source_post_exit: bool,
    pub play_dest_pre_entry: bool,
}

impl Default for PlannerFadeConfig {
    fn default() -> Self {
        Self {
            source_fade_out_ms: 120.0,
            source_fade_offset_ms: 0.0,
            dest_fade_in_ms: 120.0,
            dest_fade_offset_ms: 0.0,
            curve_code: FADE_CURVE_EQUAL_POWER_COS_SIN,
            play_source_post_exit: true,
            play_dest_pre_entry: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PlannedFadeWindow {
    pub start_sample: u64,
    pub end_sample: u64,
    pub curve_code: u8,
}

pub fn validate_fade_config(
    fade: &PlannerFadeConfig,
    sample_rate_hz: u32,
) -> Result<(), TransitionPlannerError> {
    if fade.curve_code > FADE_CURVE_S_CURVE {
        return Err(TransitionPlannerError::InvalidFadeCurveCode {
            code: fade.curve_code,
        });
    }
    let _ = ms_to_samples(
        fade.source_fade_out_ms,
        sample_rate_hz,
        "source_fade_out_ms",
    )?;
    let _ = ms_to_samples(
        fade.source_fade_offset_ms,
        sample_rate_hz,
        "source_fade_offset_ms",
    )?;
    let _ = ms_to_samples(fade.dest_fade_in_ms, sample_rate_hz, "dest_fade_in_ms")?;
    let _ = ms_to_samples(
        fade.dest_fade_offset_ms,
        sample_rate_hz,
        "dest_fade_offset_ms",
    )?;
    Ok(())
}

pub fn plan_source_fade_out_window(
    timeline_sync_sample: u64,
    source_sync_sample_in_seg: u64,
    source_total_samples: u64,
    fade: &PlannerFadeConfig,
    sample_rate_hz: u32,
) -> Result<PlannedFadeWindow, TransitionPlannerError> {
    validate_fade_config(fade, sample_rate_hz)?;
    let fade_out_len = ms_to_samples(
        fade.source_fade_out_ms,
        sample_rate_hz,
        "source_fade_out_ms",
    )?;
    let fade_out_offset = ms_to_samples(
        fade.source_fade_offset_ms,
        sample_rate_hz,
        "source_fade_offset_ms",
    )?;

    if fade.play_source_post_exit {
        let available_post_exit = source_total_samples.saturating_sub(source_sync_sample_in_seg);
        let max_end = timeline_sync_sample.saturating_add(available_post_exit);
        let start_sample =
            timeline_sync_sample.saturating_add(fade_out_offset.min(available_post_exit));
        let end_sample = start_sample.saturating_add(fade_out_len).min(max_end);
        Ok(PlannedFadeWindow {
            start_sample,
            end_sample,
            curve_code: fade.curve_code,
        })
    } else {
        let end_sample = timeline_sync_sample;
        let start_sample = end_sample.saturating_sub(fade_out_len);
        Ok(PlannedFadeWindow {
            start_sample,
            end_sample,
            curve_code: fade.curve_code,
        })
    }
}

pub fn plan_dest_fade_in_window(
    dest_entry_align_sample: u64,
    dest_entry_sample_in_seg: u64,
    dest_total_samples: u64,
    fade: &PlannerFadeConfig,
    sample_rate_hz: u32,
) -> Result<(u64, PlannedFadeWindow), TransitionPlannerError> {
    validate_fade_config(fade, sample_rate_hz)?;
    let fade_in_len = ms_to_samples(fade.dest_fade_in_ms, sample_rate_hz, "dest_fade_in_ms")?;
    let fade_in_offset = ms_to_samples(
        fade.dest_fade_offset_ms,
        sample_rate_hz,
        "dest_fade_offset_ms",
    )?;

    if fade.play_dest_pre_entry {
        let pre_entry_start = dest_entry_align_sample.saturating_sub(dest_entry_sample_in_seg);
        let max_end = pre_entry_start.saturating_add(dest_total_samples);
        let start_sample = pre_entry_start.saturating_add(fade_in_offset.min(dest_total_samples));
        let end_sample = start_sample.saturating_add(fade_in_len).min(max_end);
        Ok((
            pre_entry_start,
            PlannedFadeWindow {
                start_sample,
                end_sample,
                curve_code: fade.curve_code,
            },
        ))
    } else {
        let available = dest_total_samples.saturating_sub(dest_entry_sample_in_seg);
        let pre_entry_start = dest_entry_align_sample;
        let max_end = pre_entry_start.saturating_add(available);
        let start_sample = pre_entry_start.saturating_add(fade_in_offset.min(available));
        let end_sample = start_sample.saturating_add(fade_in_len).min(max_end);
        Ok((
            pre_entry_start,
            PlannedFadeWindow {
                start_sample,
                end_sample,
                curve_code: fade.curve_code,
            },
        ))
    }
}
