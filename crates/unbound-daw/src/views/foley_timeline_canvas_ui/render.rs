use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::foley_timeline_canvas_ui::composite_preview::push_composite_preview_commands;
use crate::views::foley_timeline_canvas_ui::copy::{
    COPY_ACC_TIMELINE_CANVAS, COPY_ACC_TIMELINE_ROOT,
};
use crate::views::foley_timeline_canvas_ui::layer_lanes::{
    push_layer_lanes_commands, push_ruler_and_anchor_commands,
};
use crate::views::foley_timeline_canvas_ui::state::{
    FOLEY_LAYER_COUNT, FOLEY_MIN_DURATION_MS, FOLEY_OFFSET_MAX_MS, FOLEY_OFFSET_MIN_MS,
    FoleyTimelineCanvasAction, FoleyTimelineCanvasState, FoleyTimelineLayoutMetrics,
    FoleyTimelineRenderStats, sanitize_finite,
};
use crate::views::foley_timeline_canvas_ui::theme_bridge::FoleyTimelineColors;

const fn canvas_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_FOLEY_TIMELINE_ROOT: u64 = canvas_key("daw_foley_timeline_canvas_root");
pub const KEY_FOLEY_TIMELINE_CANVAS: u64 = canvas_key("daw_foley_timeline_canvas_draw");

#[must_use]
pub fn build_foley_timeline_canvas_draw_commands(
    state: &FoleyTimelineCanvasState,
    width_px: f32,
    height_px: f32,
) -> (Vec<Draw2dCommand>, FoleyTimelineRenderStats) {
    let metrics = FoleyTimelineLayoutMetrics::compute(width_px, height_px);
    let colors = FoleyTimelineColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(512);

    let ruler_primitives = push_ruler_and_anchor_commands(state, &metrics, &colors, &mut cmds);
    let layers_primitives = push_layer_lanes_commands(state, &metrics, &colors, &mut cmds);
    let composite_primitives = push_composite_preview_commands(state, &metrics, &colors, &mut cmds);

    let stats = FoleyTimelineRenderStats {
        total_primitives: cmds.len(),
        ruler_primitives,
        layers_primitives,
        composite_primitives,
    };
    (cmds, stats)
}

pub fn build_foley_timeline_canvas_view(
    state: &FoleyTimelineCanvasState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> FoleyTimelineRenderStats {
    let metrics = FoleyTimelineLayoutMetrics::compute(width_px, height_px);
    let colors = FoleyTimelineColors::for_theme(state.theme_id);
    let (cmds, stats) =
        build_foley_timeline_canvas_draw_commands(state, metrics.width, metrics.height);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width))
        .height(Dim::px(metrics.height))
        .fill_rgba(colors.panel_bg.to_rgba_array());

    view.container(KEY_FOLEY_TIMELINE_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_FOLEY_TIMELINE_CANVAS,
            Some(Vec2::new(metrics.width, metrics.height)),
            cmds,
        );
        root.declare_semantic(KEY_FOLEY_TIMELINE_ROOT, Role::Group, COPY_ACC_TIMELINE_ROOT);
        root.declare_semantic(
            KEY_FOLEY_TIMELINE_CANVAS,
            Role::Group,
            COPY_ACC_TIMELINE_CANVAS,
        );
    });

    stats
}

#[must_use]
pub fn hit_test_foley_timeline_canvas(
    state: &FoleyTimelineCanvasState,
    width_px: f32,
    height_px: f32,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<FoleyTimelineCanvasAction> {
    if !pointer_x.is_finite() || !pointer_y.is_finite() {
        return None;
    }
    let metrics = FoleyTimelineLayoutMetrics::compute(width_px, height_px);

    if rect_contains(metrics.snap_btn_rect, pointer_x, pointer_y) {
        return Some(FoleyTimelineCanvasAction::ToggleTransientSnap(
            !state.transient_snap_enabled,
        ));
    }

    if rect_contains(metrics.audition_btn_rect, pointer_x, pointer_y) {
        return Some(FoleyTimelineCanvasAction::TriggerAuditionComposite);
    }

    for lane_idx in 0..FOLEY_LAYER_COUNT {
        let geom = metrics.lanes[lane_idx];
        let layer_id = lane_idx as u8;

        if rect_contains(geom.solo_btn, pointer_x, pointer_y) {
            return Some(FoleyTimelineCanvasAction::ToggleLayerSolo(layer_id));
        }
        if rect_contains(geom.mute_btn, pointer_x, pointer_y) {
            return Some(FoleyTimelineCanvasAction::ToggleLayerMute(layer_id));
        }
        if rect_contains(geom.polarity_btn, pointer_x, pointer_y) {
            return Some(FoleyTimelineCanvasAction::ToggleLayerPolarity(layer_id));
        }
        if rect_contains(geom.align_btn, pointer_x, pointer_y) {
            return Some(FoleyTimelineCanvasAction::AutoAlignLayerPhase(layer_id));
        }

        let fade_in_rect = metrics.fade_in_handle_rect(state, lane_idx);
        if rect_contains(fade_in_rect, pointer_x, pointer_y) {
            let clip = metrics.clip_rect(state, lane_idx);
            let dur = sanitize_finite(state.layers[lane_idx].duration_ms, 120.0)
                .max(FOLEY_MIN_DURATION_MS);
            let frac = ((pointer_x - clip.origin.x) / clip.size.x.max(1.0)).clamp(0.0, 0.5);
            return Some(FoleyTimelineCanvasAction::DragLayerFadeMs {
                layer_index: layer_id,
                is_fade_in: true,
                duration_ms: frac * dur,
            });
        }

        let fade_out_rect = metrics.fade_out_handle_rect(state, lane_idx);
        if rect_contains(fade_out_rect, pointer_x, pointer_y) {
            let clip = metrics.clip_rect(state, lane_idx);
            let dur = sanitize_finite(state.layers[lane_idx].duration_ms, 120.0)
                .max(FOLEY_MIN_DURATION_MS);
            let frac =
                ((clip.origin.x + clip.size.x - pointer_x) / clip.size.x.max(1.0)).clamp(0.0, 0.5);
            return Some(FoleyTimelineCanvasAction::DragLayerFadeMs {
                layer_index: layer_id,
                is_fade_in: false,
                duration_ms: frac * dur,
            });
        }

        let clip = metrics.clip_rect(state, lane_idx);
        if rect_contains(clip, pointer_x, pointer_y) {
            let pointer_ms = metrics.x_to_ms(state, pointer_x);
            let next_offset =
                (pointer_ms - state.anchor_ms).clamp(FOLEY_OFFSET_MIN_MS, FOLEY_OFFSET_MAX_MS);
            return Some(FoleyTimelineCanvasAction::DragLayerOffsetMs {
                layer_index: layer_id,
                offset_ms: next_offset,
            });
        }

        if rect_contains(geom.row_rect, pointer_x, pointer_y) {
            return Some(FoleyTimelineCanvasAction::SelectLayer(layer_id));
        }
    }

    if rect_contains(metrics.composite_wave_rect, pointer_x, pointer_y) {
        return Some(FoleyTimelineCanvasAction::TriggerAuditionComposite);
    }

    None
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
