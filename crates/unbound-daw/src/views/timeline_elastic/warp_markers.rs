use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::timeline_elastic::copy::format_warp_ratio_badge;
use crate::views::timeline_elastic::{
    ElasticClipOverlayModel, ElasticOverlayError, WarpAnchorPoint,
};
use crate::views::viewmodel::TimelineViewState;

pub const MIN_WARP_LOCAL_RATIO: f32 = 0.50;
pub const MAX_WARP_LOCAL_RATIO: f32 = 2.00;
pub const RECOMMENDED_MIN_RATIO: f32 = 0.75;
pub const RECOMMENDED_MAX_RATIO: f32 = 1.50;
pub const WARP_ANCHOR_MARKER_HALF_W: f32 = 5.0;
pub const WARP_ANCHOR_MARKER_H: f32 = 10.0;
pub const RATIO_BADGE_HEIGHT_PX: f32 = 16.0;
pub const RATIO_BADGE_MIN_WIDTH_PX: f32 = 44.0;
pub const RATIO_BADGE_GAP_PX: f32 = 4.0;

#[derive(Debug, Clone, PartialEq)]
pub struct WarpRatioBadgeLayout {
    pub anchor_id: u32,
    pub ratio: f32,
    pub text: String,
    pub rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpDragPreviewResult {
    pub anchor_id: u32,
    pub snapped_target_tick: u64,
    pub local_ratio: f32,
    pub snapped_to_grid: bool,
}

pub fn snap_warp_tick_to_grid(
    raw_tick: u64,
    view_state: &TimelineViewState,
    snap_enabled: bool,
) -> (u64, bool) {
    if snap_enabled && view_state.snap_enabled {
        let snapped = view_state.snap_tick(raw_tick);
        (snapped, true)
    } else {
        (raw_tick, false)
    }
}

pub fn compute_anchor_local_ratio(
    anchors: &[WarpAnchorPoint],
    index: usize,
    clip_start_tick: u64,
    clip_duration_ticks: u64,
) -> Option<f32> {
    let curr = anchors.get(index)?;
    let (prev_src, prev_dst) = if index > 0 {
        let prev = anchors[index - 1];
        (prev.source_tick, prev.target_tick)
    } else {
        (0, clip_start_tick)
    };
    let src_span = curr.source_tick.saturating_sub(prev_src);
    let dst_span = curr.target_tick.saturating_sub(prev_dst);
    if src_span > 0 && dst_span > 0 {
        return Some(src_span as f32 / dst_span as f32);
    }
    if clip_duration_ticks == 0 {
        return None;
    }
    let next_src = anchors
        .get(index + 1)
        .map_or(clip_duration_ticks, |a| a.source_tick);
    let next_dst = anchors
        .get(index + 1)
        .map_or(clip_start_tick.saturating_add(clip_duration_ticks), |a| {
            a.target_tick
        });
    let rem_src = next_src.saturating_sub(curr.source_tick);
    let rem_dst = next_dst.saturating_sub(curr.target_tick);
    if rem_src > 0 && rem_dst > 0 {
        Some(rem_src as f32 / rem_dst as f32)
    } else {
        None
    }
}

pub fn preview_warp_anchor_drag(
    model: &ElasticClipOverlayModel,
    anchor_id: u32,
    raw_target_tick: u64,
    view_state: &TimelineViewState,
    snap_enabled: bool,
) -> Result<WarpDragPreviewResult, ElasticOverlayError> {
    let idx = model
        .warp_anchors
        .iter()
        .position(|a| a.id == anchor_id)
        .ok_or(ElasticOverlayError::WarpAnchorNotFound(anchor_id))?;

    let (candidate_tick, did_snap) =
        snap_warp_tick_to_grid(raw_target_tick, view_state, snap_enabled);
    let clip_end = model
        .clip_start_tick
        .saturating_add(model.clip_duration_ticks);
    if candidate_tick <= model.clip_start_tick || candidate_tick >= clip_end {
        return Err(ElasticOverlayError::WarpAnchorOutOfBounds {
            anchor_id,
            target_tick: candidate_tick,
            clip_start_tick: model.clip_start_tick,
            clip_end_tick: clip_end,
        });
    }

    if idx > 0 && candidate_tick <= model.warp_anchors[idx - 1].target_tick {
        return Err(ElasticOverlayError::WarpAnchorsNotMonotonic);
    }
    if idx + 1 < model.warp_anchors.len()
        && candidate_tick >= model.warp_anchors[idx + 1].target_tick
    {
        return Err(ElasticOverlayError::WarpAnchorsNotMonotonic);
    }

    let mut preview_anchors = model.warp_anchors.clone();
    preview_anchors[idx].target_tick = candidate_tick;

    let left_ratio = compute_anchor_local_ratio(
        &preview_anchors,
        idx,
        model.clip_start_tick,
        model.clip_duration_ticks,
    )
    .ok_or(ElasticOverlayError::StretchRatioOutOfRange {
        anchor_id,
        ratio: 0.0,
        min: MIN_WARP_LOCAL_RATIO,
        max: MAX_WARP_LOCAL_RATIO,
    })?;
    validate_local_ratio(anchor_id, left_ratio)?;

    if idx + 1 < preview_anchors.len() {
        let right_ratio = compute_anchor_local_ratio(
            &preview_anchors,
            idx + 1,
            model.clip_start_tick,
            model.clip_duration_ticks,
        )
        .ok_or(ElasticOverlayError::StretchRatioOutOfRange {
            anchor_id: preview_anchors[idx + 1].id,
            ratio: 0.0,
            min: MIN_WARP_LOCAL_RATIO,
            max: MAX_WARP_LOCAL_RATIO,
        })?;
        validate_local_ratio(preview_anchors[idx + 1].id, right_ratio)?;
    } else {
        let tail_src = model
            .clip_duration_ticks
            .saturating_sub(preview_anchors[idx].source_tick);
        let tail_dst = clip_end.saturating_sub(candidate_tick);
        if tail_src > 0 && tail_dst > 0 {
            let tail_ratio = tail_src as f32 / tail_dst as f32;
            validate_local_ratio(anchor_id, tail_ratio)?;
        }
    }

    Ok(WarpDragPreviewResult {
        anchor_id,
        snapped_target_tick: candidate_tick,
        local_ratio: left_ratio,
        snapped_to_grid: did_snap,
    })
}

fn validate_local_ratio(anchor_id: u32, ratio: f32) -> Result<(), ElasticOverlayError> {
    if !ratio.is_finite() || !(MIN_WARP_LOCAL_RATIO..=MAX_WARP_LOCAL_RATIO).contains(&ratio) {
        return Err(ElasticOverlayError::StretchRatioOutOfRange {
            anchor_id,
            ratio,
            min: MIN_WARP_LOCAL_RATIO,
            max: MAX_WARP_LOCAL_RATIO,
        });
    }
    Ok(())
}

pub fn layout_warp_ratio_badges(
    model: &ElasticClipOverlayModel,
    clip_rect: Rect,
    view_state: &TimelineViewState,
    scale_factor: f32,
) -> Vec<WarpRatioBadgeLayout> {
    let mut badges = Vec::new();
    if clip_rect.size.x < RATIO_BADGE_MIN_WIDTH_PX + 4.0
        || clip_rect.size.y < RATIO_BADGE_HEIGHT_PX + 12.0
    {
        return badges;
    }

    let safe_scale = scale_factor.clamp(1.0, 3.0);
    let badge_w = (RATIO_BADGE_MIN_WIDTH_PX * (1.0 + (safe_scale - 1.0) * 0.15)).ceil();
    let badge_h = RATIO_BADGE_HEIGHT_PX;
    let badge_y = clip_rect.origin.y + WARP_ANCHOR_MARKER_H + 3.0;
    let min_x = clip_rect.origin.x + 2.0;
    let clip_right = clip_rect.origin.x + clip_rect.size.x;
    let max_x = clip_right - badge_w - 2.0;
    if max_x < min_x {
        return badges;
    }

    let mut occupied_right = f32::NEG_INFINITY;
    for (idx, anchor) in model.warp_anchors.iter().enumerate() {
        let Some(ratio) = compute_anchor_local_ratio(
            &model.warp_anchors,
            idx,
            model.clip_start_tick,
            model.clip_duration_ticks,
        ) else {
            continue;
        };
        let center_x = view_state.tick_to_x(anchor.target_tick);
        if center_x < clip_rect.origin.x || center_x > clip_right {
            continue;
        }
        let x = (center_x - badge_w * 0.5).clamp(min_x, max_x);
        if x < occupied_right + RATIO_BADGE_GAP_PX {
            continue;
        }
        occupied_right = x + badge_w;
        badges.push(WarpRatioBadgeLayout {
            anchor_id: anchor.id,
            ratio,
            text: format_warp_ratio_badge(ratio),
            rect: Rect::new(x, badge_y, badge_w, badge_h),
        });
    }
    badges
}

pub fn transient_line_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([148, 163, 184, 128])
    } else {
        Draw2dColor::Rgba([71, 85, 105, 122])
    }
}

pub fn warp_anchor_color(is_dark: bool, active: bool, in_recommended_range: bool) -> Draw2dColor {
    if !in_recommended_range {
        return if is_dark {
            Draw2dColor::Rgba([248, 113, 113, 250])
        } else {
            Draw2dColor::Rgba([220, 38, 38, 245])
        };
    }
    match (is_dark, active) {
        (true, true) => Draw2dColor::Rgba([52, 211, 153, 255]),
        (true, false) => Draw2dColor::Rgba([16, 185, 129, 235]),
        (false, true) => Draw2dColor::Rgba([5, 150, 105, 255]),
        (false, false) => Draw2dColor::Rgba([4, 120, 87, 230]),
    }
}

pub fn push_warp_overlay_commands(
    cmds: &mut Vec<Draw2dCommand>,
    model: &ElasticClipOverlayModel,
    clip_rect: Rect,
    view_state: &TimelineViewState,
    scale_factor: f32,
    is_dark: bool,
    active_anchor_id: Option<u32>,
) -> Vec<WarpRatioBadgeLayout> {
    if clip_rect.size.x <= 2.0 || clip_rect.size.y <= 6.0 {
        return Vec::new();
    }

    let clip_right = clip_rect.origin.x + clip_rect.size.x;
    let clip_bottom = clip_rect.origin.y + clip_rect.size.y;
    let transient_color = transient_line_color(is_dark);
    for &transient_offset in &model.transients_ticks {
        let abs_tick = model.clip_start_tick.saturating_add(transient_offset);
        let x = view_state.tick_to_x(abs_tick);
        if x <= clip_rect.origin.x + 1.0 || x >= clip_right - 1.0 {
            continue;
        }
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, clip_rect.origin.y + 4.0),
            end: Vec2::new(x, clip_bottom - 4.0),
            color: transient_color,
            width: 1.0,
            opacity: 0.78,
        });
    }

    let badges = layout_warp_ratio_badges(model, clip_rect, view_state, scale_factor);

    for (idx, anchor) in model.warp_anchors.iter().enumerate() {
        let x = view_state.tick_to_x(anchor.target_tick);
        if x <= clip_rect.origin.x + 1.0 || x >= clip_right - 1.0 {
            continue;
        }
        let ratio = compute_anchor_local_ratio(
            &model.warp_anchors,
            idx,
            model.clip_start_tick,
            model.clip_duration_ticks,
        )
        .unwrap_or(1.0);
        let in_recommended = (RECOMMENDED_MIN_RATIO..=RECOMMENDED_MAX_RATIO).contains(&ratio);
        let is_active = active_anchor_id == Some(anchor.id);
        let color = warp_anchor_color(is_dark, is_active, in_recommended);

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, clip_rect.origin.y + WARP_ANCHOR_MARKER_H),
            end: Vec2::new(x, clip_bottom - 2.0),
            color,
            width: if is_active { 2.0 } else { 1.4 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                x - WARP_ANCHOR_MARKER_HALF_W,
                clip_rect.origin.y + 1.0,
                WARP_ANCHOR_MARKER_HALF_W * 2.0,
                WARP_ANCHOR_MARKER_H,
            ),
            radii: [3.0; 4],
            fill: color,
            stroke: if is_dark {
                Draw2dColor::Rgba([15, 23, 42, 255])
            } else {
                Draw2dColor::Rgba([255, 255, 255, 255])
            },
            stroke_width: 1.1,
            opacity: 1.0,
        });
    }

    let badge_bg = if is_dark {
        Draw2dColor::Rgba([15, 23, 42, 224])
    } else {
        Draw2dColor::Rgba([255, 255, 255, 235])
    };
    let badge_border = if is_dark {
        Draw2dColor::Rgba([51, 65, 85, 220])
    } else {
        Draw2dColor::Rgba([148, 163, 184, 210])
    };
    for badge in &badges {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: badge.rect,
            radii: [4.0; 4],
            fill: badge_bg,
            stroke: badge_border,
            stroke_width: 0.9,
            opacity: 0.95,
        });
    }

    badges
}
