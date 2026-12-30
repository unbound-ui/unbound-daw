use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::film_timecode::ALL_FILM_FRAME_RATES;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::film_timeline_ruler_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::film_timeline_ruler_ui::hitpoint_lane::{
    hitpoint_flag_rect, push_hitpoint_lane_commands,
};
use crate::views::film_timeline_ruler_ui::ruler_lane::push_ruler_and_header_commands;
use crate::views::film_timeline_ruler_ui::state::{
    FilmTimelineLayoutMetrics, FilmTimelineRenderStats, FilmTimelineRulerAction,
    FilmTimelineRulerState,
};
use crate::views::film_timeline_ruler_ui::streamer_punch_bar::push_streamer_punch_bar_commands;
use crate::views::film_timeline_ruler_ui::theme_bridge::FilmTimelineColors;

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

pub const KEY_FILM_TIMELINE_ROOT: u64 = canvas_key("daw_film_timeline_ruler_root");
pub const KEY_FILM_TIMELINE_CANVAS: u64 = canvas_key("daw_film_timeline_ruler_canvas");

#[must_use]
pub fn build_film_timeline_ruler_draw_commands(
    state: &FilmTimelineRulerState,
    width_px: f32,
    height_px: f32,
) -> (Vec<Draw2dCommand>, FilmTimelineRenderStats) {
    let metrics = FilmTimelineLayoutMetrics::compute(width_px, height_px);
    let colors = FilmTimelineColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(512);

    let ruler_primitives = push_ruler_and_header_commands(state, &metrics, &colors, &mut cmds);
    let hitpoint_primitives = push_hitpoint_lane_commands(state, &metrics, &colors, &mut cmds);
    let streamer_primitives = push_streamer_punch_bar_commands(state, &metrics, &colors, &mut cmds);

    let stats = FilmTimelineRenderStats {
        total_primitives: cmds.len(),
        ruler_primitives,
        hitpoint_primitives,
        streamer_primitives,
    };
    (cmds, stats)
}

pub fn build_film_timeline_ruler_view(
    state: &FilmTimelineRulerState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> FilmTimelineRenderStats {
    let metrics = FilmTimelineLayoutMetrics::compute(width_px, height_px);
    let colors = FilmTimelineColors::for_theme(state.theme_id);
    let (cmds, stats) =
        build_film_timeline_ruler_draw_commands(state, metrics.width, metrics.height);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width))
        .height(Dim::px(metrics.height))
        .fill_rgba(colors.panel_bg.to_rgba_array());

    view.container(KEY_FILM_TIMELINE_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_FILM_TIMELINE_CANVAS,
            Some(Vec2::new(metrics.width, metrics.height)),
            cmds,
        );
        root.declare_semantic(KEY_FILM_TIMELINE_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_FILM_TIMELINE_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats
}

#[must_use]
pub fn hit_test_film_timeline_ruler(
    state: &FilmTimelineRulerState,
    width_px: f32,
    height_px: f32,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<FilmTimelineRulerAction> {
    if !pointer_x.is_finite() || !pointer_y.is_finite() {
        return None;
    }
    let metrics = FilmTimelineLayoutMetrics::compute(width_px, height_px);

    if rect_contains(metrics.offset_dec_btn, pointer_x, pointer_y) {
        return Some(FilmTimelineRulerAction::AdjustFrameOffset(-1));
    }
    if rect_contains(metrics.offset_inc_btn, pointer_x, pointer_y) {
        return Some(FilmTimelineRulerAction::AdjustFrameOffset(1));
    }
    if rect_contains(metrics.subframe_btn, pointer_x, pointer_y) {
        return Some(FilmTimelineRulerAction::ToggleSubframeMode);
    }
    if rect_contains(metrics.ltc_btn, pointer_x, pointer_y) {
        return Some(FilmTimelineRulerAction::ToggleLtcLock(!state.ltc_locked));
    }
    if rect_contains(metrics.add_hitpoint_btn, pointer_x, pointer_y) {
        return Some(FilmTimelineRulerAction::AddHitPointAtPlayhead);
    }

    for (idx, rate) in ALL_FILM_FRAME_RATES.iter().copied().enumerate() {
        if rect_contains(metrics.rate_chip_rects[idx], pointer_x, pointer_y) {
            return Some(FilmTimelineRulerAction::SelectFrameRate(rate));
        }
    }

    if rect_contains(metrics.streamer_toggle_btn, pointer_x, pointer_y) {
        return Some(FilmTimelineRulerAction::ToggleStreamer(
            !state.streamer_enabled,
        ));
    }
    if rect_contains(metrics.punch_toggle_btn, pointer_x, pointer_y) {
        return Some(FilmTimelineRulerAction::TogglePunch(!state.punch_enabled));
    }

    let ruler_timeline = Rect::new(
        metrics.timeline_x,
        metrics.ruler_rect.origin.y,
        metrics.timeline_w,
        metrics.ruler_rect.size.y,
    );
    if rect_contains(ruler_timeline, pointer_x, pointer_y) {
        let frame = metrics.x_to_frame(state, pointer_x);
        return Some(FilmTimelineRulerAction::SeekPlayheadFrame(frame));
    }

    let visible = state.visible_hitpoints_sorted();
    for (idx, hp) in visible.iter().enumerate().rev() {
        let flag = hitpoint_flag_rect(state, &metrics, hp, idx, visible.len());
        if rect_contains(flag, pointer_x, pointer_y) {
            return Some(FilmTimelineRulerAction::SelectHitPoint(hp.id.clone()));
        }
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
