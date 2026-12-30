use crate::BLOCK_FRAMES;
use crate::automation::{CompiledAutomationMatrix, CompiledParamTarget};
use crate::numeric_stability::FrameAnchoredClock;
use crate::plan::{ChannelBlockMeter, CompiledRenderPlan};

use super::AUTO_SUBBLOCK_FRAMES;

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

pub(super) fn has_bus_node_targets(automation: &CompiledAutomationMatrix, bus_idx: usize) -> bool {
    automation.targets.iter().any(|t| {
        matches!(
            t.target,
            CompiledParamTarget::BusNodeParam { bus_idx: bi, .. } if bi == bus_idx
        )
    })
}

pub(super) fn has_master_node_targets(automation: &CompiledAutomationMatrix) -> bool {
    automation
        .targets
        .iter()
        .any(|t| matches!(t.target, CompiledParamTarget::MasterNodeParam { .. }))
}

pub(super) fn apply_track_node_params(
    automation: &mut CompiledAutomationMatrix,
    track_idx: usize,
    track: &mut crate::plan::CompiledTrack,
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

pub(super) fn apply_bus_node_params(
    automation: &mut CompiledAutomationMatrix,
    bus_idx: usize,
    bus: &mut crate::plan::CompiledBus,
    sample_idx: usize,
) {
    let target_count = automation.targets.len();
    for t_idx in 0..target_count {
        if let CompiledParamTarget::BusNodeParam {
            bus_idx: bi,
            node_idx,
            param_hash,
        } = automation.targets[t_idx].target
            && bi == bus_idx
            && let Some(val) = automation.evaluate_target_at(t_idx, sample_idx)
        {
            bus.nodes[node_idx]
                .processor
                .set_float_param_by_hash(param_hash, val);
        }
    }
}

pub(super) fn apply_master_node_params(
    automation: &mut CompiledAutomationMatrix,
    master_fx: &mut crate::plan::CompiledFxChain,
    sample_idx: usize,
) {
    let target_count = automation.targets.len();
    for t_idx in 0..target_count {
        if let CompiledParamTarget::MasterNodeParam {
            node_idx,
            param_hash,
        } = automation.targets[t_idx].target
            && let Some(val) = automation.evaluate_target_at(t_idx, sample_idx)
        {
            master_fx.nodes[node_idx]
                .processor
                .set_float_param_by_hash(param_hash, val);
        }
    }
}

pub(super) fn render_tracks_paused_with_automation(
    plan: &mut CompiledRenderPlan,
    anchor_frame: u64,
) {
    let track_count = plan.tracks.len();
    for track_idx in 0..track_count {
        if has_track_node_targets(&plan.automation, track_idx) {
            let mut clock = FrameAnchoredClock::new(AUTO_SUBBLOCK_FRAMES, anchor_frame);
            clock.plan_block(BLOCK_FRAMES, |slice| {
                if slice.triggers_update || slice.block_offset == 0 {
                    apply_track_node_params(
                        &mut plan.automation,
                        track_idx,
                        &mut plan.tracks[track_idx],
                        slice.block_offset,
                    );
                }
                plan.tracks[track_idx].render_tail_only(slice.block_offset, slice.len);
            });
        } else {
            plan.tracks[track_idx].render_tail_only(0, BLOCK_FRAMES);
        }
    }
}

pub(super) fn render_tracks_playing_with_automation(
    plan: &mut CompiledRenderPlan,
    seg_start_frame: u64,
    block_offset: usize,
    seg_len: usize,
) {
    let track_count = plan.tracks.len();
    for track_idx in 0..track_count {
        if has_track_node_targets(&plan.automation, track_idx) {
            let mut clock = FrameAnchoredClock::new(AUTO_SUBBLOCK_FRAMES, seg_start_frame);
            clock.plan_block(seg_len, |slice| {
                let sample_idx = block_offset + slice.block_offset;
                if slice.triggers_update || slice.block_offset == 0 {
                    apply_track_node_params(
                        &mut plan.automation,
                        track_idx,
                        &mut plan.tracks[track_idx],
                        sample_idx,
                    );
                }
                plan.tracks[track_idx].render_segment(slice.abs_frame, sample_idx, slice.len);
            });
        } else {
            plan.tracks[track_idx].render_segment(seg_start_frame, block_offset, seg_len);
        }
    }
}

pub(super) fn measure_block_meter(
    id: u64,
    left: &[f64; BLOCK_FRAMES],
    right: &[f64; BLOCK_FRAMES],
) -> ChannelBlockMeter {
    let mut peak_l = 0.0_f64;
    let mut peak_r = 0.0_f64;
    let mut sq_l = 0.0_f64;
    let mut sq_r = 0.0_f64;
    let mut clipped = false;

    for i in 0..BLOCK_FRAMES {
        let l = left[i];
        let r = right[i];
        if l.is_finite() {
            let a = l.abs();
            if a > peak_l {
                peak_l = a;
            }
            if a >= 1.0 {
                clipped = true;
            }
            sq_l += l * l;
        }
        if r.is_finite() {
            let a = r.abs();
            if a > peak_r {
                peak_r = a;
            }
            if a >= 1.0 {
                clipped = true;
            }
            sq_r += r * r;
        }
    }

    let inv_n = 1.0 / (BLOCK_FRAMES as f64);
    ChannelBlockMeter {
        id,
        peak_l: peak_l as f32,
        peak_r: peak_r as f32,
        rms_l: (sq_l * inv_n).sqrt() as f32,
        rms_r: (sq_r * inv_n).sqrt() as f32,
        clipped,
    }
}
