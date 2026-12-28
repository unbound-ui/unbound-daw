use unbound_ui::math::{Rect, Vec2};

use crate::views::timeline_elastic::ElasticClipOverlayModel;
use crate::views::timeline_elastic::fade_handles::{
    CURVATURE_HANDLE_RADIUS_PX, FADE_HANDLE_RADIUS_PX, compute_fade_handle_geometry,
};
use crate::views::timeline_elastic::warp_markers::{
    WARP_ANCHOR_MARKER_H, WARP_ANCHOR_MARKER_HALF_W,
};
use crate::views::viewmodel::TimelineViewState;

pub const DEFAULT_ELASTIC_HIT_RADIUS_PX: f32 = 9.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElasticHitTarget {
    FadeInHandle,
    FadeOutHandle,
    FadeInCurveHandle,
    FadeOutCurveHandle,
    WarpAnchor(u32),
    TransientMarker(usize),
    CrossfadeRegion(usize),
}

fn distance_sq(a: Vec2, b: Vec2) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    dx * dx + dy * dy
}

fn point_in_rect(pt: Vec2, rect: Rect) -> bool {
    pt.x >= rect.origin.x
        && pt.x <= rect.origin.x + rect.size.x
        && pt.y >= rect.origin.y
        && pt.y <= rect.origin.y + rect.size.y
}

pub fn hit_test_elastic_overlay(
    model: &ElasticClipOverlayModel,
    clip_rect: Rect,
    view_state: &TimelineViewState,
    cursor: Vec2,
    hit_radius_px: f32,
) -> Option<ElasticHitTarget> {
    let r = hit_radius_px.max(4.0);
    let expanded = Rect::new(
        clip_rect.origin.x - r,
        clip_rect.origin.y - r,
        clip_rect.size.x + r * 2.0,
        clip_rect.size.y + r * 2.0,
    );
    if !point_in_rect(cursor, expanded) {
        return None;
    }

    let clip_right = clip_rect.origin.x + clip_rect.size.x;
    let clip_bottom = clip_rect.origin.y + clip_rect.size.y;
    let anchor_hit_r = r.max(WARP_ANCHOR_MARKER_HALF_W + 3.0);
    let mut best_anchor: Option<(u32, f32)> = None;
    for anchor in &model.warp_anchors {
        let x = view_state.tick_to_x(anchor.target_tick);
        if x < clip_rect.origin.x || x > clip_right {
            continue;
        }
        let head_center = Vec2::new(x, clip_rect.origin.y + WARP_ANCHOR_MARKER_H * 0.5 + 1.0);
        let d2 = distance_sq(cursor, head_center);
        let line_hit = (cursor.x - x).abs() <= anchor_hit_r * 0.55
            && cursor.y >= clip_rect.origin.y
            && cursor.y <= clip_bottom;
        if d2 <= anchor_hit_r * anchor_hit_r || line_hit {
            let score = d2.min((cursor.x - x).abs().powi(2));
            if best_anchor.is_none_or(|(_, prev)| score < prev) {
                best_anchor = Some((anchor.id, score));
            }
        }
    }
    if let Some((anchor_id, _)) = best_anchor {
        return Some(ElasticHitTarget::WarpAnchor(anchor_id));
    }

    let fade_geom = compute_fade_handle_geometry(model, clip_rect, view_state);
    let fade_r = r.max(FADE_HANDLE_RADIUS_PX + 2.0);
    let fade_r2 = fade_r * fade_r;
    let d_in = distance_sq(cursor, fade_geom.fade_in_handle);
    let d_out = distance_sq(cursor, fade_geom.fade_out_handle);
    if d_in <= fade_r2 || d_out <= fade_r2 {
        return if d_in <= d_out {
            Some(ElasticHitTarget::FadeInHandle)
        } else {
            Some(ElasticHitTarget::FadeOutHandle)
        };
    }

    let curve_r = r.max(CURVATURE_HANDLE_RADIUS_PX + 2.0);
    let curve_r2 = curve_r * curve_r;
    if let Some(pt) = fade_geom.fade_in_curve_handle
        && distance_sq(cursor, pt) <= curve_r2
    {
        return Some(ElasticHitTarget::FadeInCurveHandle);
    }
    if let Some(pt) = fade_geom.fade_out_curve_handle
        && distance_sq(cursor, pt) <= curve_r2
    {
        return Some(ElasticHitTarget::FadeOutCurveHandle);
    }

    if cursor.y >= clip_rect.origin.y && cursor.y <= clip_bottom {
        let transient_tol = (r * 0.5).max(3.5);
        for (idx, &offset) in model.transients_ticks.iter().enumerate() {
            let x = view_state.tick_to_x(model.clip_start_tick.saturating_add(offset));
            if (cursor.x - x).abs() <= transient_tol {
                return Some(ElasticHitTarget::TransientMarker(idx));
            }
        }

        for (idx, region) in model.crossfades.iter().enumerate() {
            let x0 = view_state
                .tick_to_x(region.start_tick)
                .clamp(clip_rect.origin.x, clip_right);
            let x1 = view_state
                .tick_to_x(region.end_tick)
                .clamp(clip_rect.origin.x, clip_right);
            if cursor.x >= x0 && cursor.x <= x1 && x1 > x0 {
                return Some(ElasticHitTarget::CrossfadeRegion(idx));
            }
        }
    }

    None
}
