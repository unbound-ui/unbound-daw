pub mod copy;
pub mod follow;
pub mod minimap;
pub mod state;
pub mod zoom;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{
    AppRuntime, Application, BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role,
    SegmentedDesc, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::model::Project;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;

use crate::views::viewmodel::DEFAULT_PIXELS_PER_TICK;

pub use copy::*;
pub use follow::*;
pub use minimap::*;
pub use state::*;
pub use zoom::*;

const fn timeline_nav_key(name: &str) -> u64 {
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

pub const KEY_TIMELINE_NAV_ROOT: u64 = timeline_nav_key("daw_timeline_nav_root");
pub const KEY_TIMELINE_NAV_CONTROLS_ROW: u64 = timeline_nav_key("daw_timeline_nav_controls_row");
pub const KEY_TIMELINE_NAV_TITLE: u64 = timeline_nav_key("daw_timeline_nav_title");
pub const KEY_TIMELINE_NAV_FOLLOW_LABEL: u64 = timeline_nav_key("daw_timeline_nav_follow_label");
pub const KEY_TIMELINE_NAV_FOLLOW_SEGMENTED: u64 =
    timeline_nav_key("daw_timeline_nav_follow_segmented");
pub const KEY_TIMELINE_NAV_PAUSED_BADGE: u64 = timeline_nav_key("daw_timeline_nav_paused_badge");
pub const KEY_TIMELINE_NAV_RESUME_FOLLOW_BTN: u64 =
    timeline_nav_key("daw_timeline_nav_resume_follow_btn");
pub const KEY_TIMELINE_NAV_ZOOM_OUT_BTN: u64 = timeline_nav_key("daw_timeline_nav_zoom_out_btn");
pub const KEY_TIMELINE_NAV_ZOOM_IN_BTN: u64 = timeline_nav_key("daw_timeline_nav_zoom_in_btn");
pub const KEY_TIMELINE_NAV_FIT_PROJECT_BTN: u64 =
    timeline_nav_key("daw_timeline_nav_fit_project_btn");
pub const KEY_TIMELINE_NAV_FIT_LOOP_BTN: u64 = timeline_nav_key("daw_timeline_nav_fit_loop_btn");
pub const KEY_TIMELINE_NAV_TRACK_HEIGHT_DOWN_BTN: u64 =
    timeline_nav_key("daw_timeline_nav_track_height_down_btn");
pub const KEY_TIMELINE_NAV_TRACK_HEIGHT_UP_BTN: u64 =
    timeline_nav_key("daw_timeline_nav_track_height_up_btn");
pub const KEY_TIMELINE_NAV_ZOOM_BADGE: u64 = timeline_nav_key("daw_timeline_nav_zoom_badge");
pub const KEY_TIMELINE_NAV_TRACK_HEIGHT_BADGE: u64 =
    timeline_nav_key("daw_timeline_nav_track_height_badge");
pub const KEY_TIMELINE_NAV_FOCUS_BADGE: u64 = timeline_nav_key("daw_timeline_nav_focus_badge");
pub const KEY_TIMELINE_NAV_MINIMAP_CANVAS: u64 =
    timeline_nav_key("daw_timeline_nav_minimap_canvas");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimelineNavViewportMetrics {
    pub viewport_width_px: f32,
    pub viewport_height_px: f32,
    pub scale_factor: f32,
    pub compact_layout: bool,
    pub minimap_size: Vec2,
    pub bar_height_px: f32,
}

impl TimelineNavViewportMetrics {
    pub fn from_viewport(width_px: f32, height_px: f32, scale_factor: f32) -> Self {
        let safe_w = if width_px.is_finite() {
            width_px.max(360.0)
        } else {
            1024.0
        };
        let safe_h = if height_px.is_finite() {
            height_px.max(240.0)
        } else {
            720.0
        };
        let safe_scale = if scale_factor.is_finite() && scale_factor > 0.0 {
            scale_factor
        } else {
            1.0
        };
        let compact_layout = safe_w < 1120.0;
        let minimap_w = (safe_w - 20.0).max(240.0);
        let minimap_h = if compact_layout { 34.0 } else { 42.0 };
        let bar_height_px = minimap_h + 36.0;
        Self {
            viewport_width_px: safe_w,
            viewport_height_px: safe_h,
            scale_factor: safe_scale,
            compact_layout,
            minimap_size: Vec2::new(minimap_w, minimap_h),
            bar_height_px,
        }
    }
}

pub fn apply_timeline_nav_action<A: Application>(
    state: &mut TimelineNavState,
    runtime: &mut AppRuntime<A>,
    action: TimelineNavAction,
) -> Result<bool, TimelineNavError> {
    let result = state.apply_action(action);
    if matches!(result, Ok(true)) || result.is_err() {
        runtime.invalidate();
    }
    result
}

pub fn build_timeline_nav_bar(
    project: &Project,
    state: &TimelineNavState,
    playhead_tick: u64,
    metrics: TimelineNavViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
        .gap(4.0);

    view.container(KEY_TIMELINE_NAV_ROOT, root_desc, |root| {
        let controls_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(if metrics.compact_layout { 4.0 } else { 6.0 });

        root.container(KEY_TIMELINE_NAV_CONTROLS_ROW, controls_desc, |row| {
            row.text(
                KEY_TIMELINE_NAV_TITLE,
                COPY_NAV_TITLE,
                TextStyle::sized(if metrics.compact_layout { 11.5 } else { 12.5 }),
            );

            if !metrics.compact_layout {
                row.text(
                    KEY_TIMELINE_NAV_FOLLOW_LABEL,
                    COPY_FOLLOW_SECTION_LABEL,
                    TextStyle::sized(11.5),
                );
            }

            let follow_seg = SegmentedDesc::new(
                Rect::ZERO,
                &[COPY_FOLLOW_SMOOTH, COPY_FOLLOW_PAGE_TURN, COPY_FOLLOW_OFF],
            )
            .with_selected(state.follow.mode.index());
            row.segmented_action(KEY_TIMELINE_NAV_FOLLOW_SEGMENTED, follow_seg, |idx| {
                TimelineNavAction::SetFollowMode(PlayheadFollowMode::from_index(idx))
            });
            row.declare_semantic(
                KEY_TIMELINE_NAV_FOLLOW_SEGMENTED,
                Role::RadioGroup,
                COPY_ACC_FOLLOW_SEGMENTED,
            );

            if state.follow.needs_resume_hint() {
                row.badge(
                    KEY_TIMELINE_NAV_PAUSED_BADGE,
                    BadgeDesc::label(COPY_FOLLOW_PAUSED_BADGE),
                );
                let resume_btn = ButtonDesc::new(Rect::ZERO, COPY_FOLLOW_RESUME_BTN)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(COPY_ACC_RESUME_FOLLOW);
                row.button_action(
                    KEY_TIMELINE_NAV_RESUME_FOLLOW_BTN,
                    resume_btn,
                    TimelineNavAction::ResumeFollow,
                );
                row.declare_semantic(
                    KEY_TIMELINE_NAV_RESUME_FOLLOW_BTN,
                    Role::Button,
                    COPY_ACC_RESUME_FOLLOW,
                );
            }

            let zoom_out_btn = ButtonDesc::new(Rect::ZERO, COPY_ZOOM_OUT_BTN)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_ACC_ZOOM_OUT);
            row.button_action(
                KEY_TIMELINE_NAV_ZOOM_OUT_BTN,
                zoom_out_btn,
                TimelineNavAction::ZoomOutStep,
            );
            row.declare_semantic(
                KEY_TIMELINE_NAV_ZOOM_OUT_BTN,
                Role::Button,
                COPY_ACC_ZOOM_OUT,
            );

            let zoom_in_btn = ButtonDesc::new(Rect::ZERO, COPY_ZOOM_IN_BTN)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_ACC_ZOOM_IN);
            row.button_action(
                KEY_TIMELINE_NAV_ZOOM_IN_BTN,
                zoom_in_btn,
                TimelineNavAction::ZoomInStep,
            );
            row.declare_semantic(KEY_TIMELINE_NAV_ZOOM_IN_BTN, Role::Button, COPY_ACC_ZOOM_IN);

            let project_end = compute_project_content_end_tick(project);
            let fit_project_btn = ButtonDesc::new(Rect::ZERO, COPY_FIT_PROJECT_BTN)
                .with_variant(ButtonVariant::Secondary)
                .compact()
                .with_accessible_name(COPY_ACC_FIT_PROJECT);
            row.button_action(
                KEY_TIMELINE_NAV_FIT_PROJECT_BTN,
                fit_project_btn,
                TimelineNavAction::FitToProject {
                    project_end_tick: project_end,
                },
            );
            row.declare_semantic(
                KEY_TIMELINE_NAV_FIT_PROJECT_BTN,
                Role::Button,
                COPY_ACC_FIT_PROJECT,
            );

            if let Some(loop_range) = project.loop_region {
                let fit_loop_btn = ButtonDesc::new(Rect::ZERO, COPY_FIT_LOOP_BTN)
                    .with_variant(ButtonVariant::Secondary)
                    .compact()
                    .with_accessible_name(COPY_ACC_FIT_LOOP);
                row.button_action(
                    KEY_TIMELINE_NAV_FIT_LOOP_BTN,
                    fit_loop_btn,
                    TimelineNavAction::FitToLoop {
                        loop_start_tick: loop_range.start().get(),
                        loop_end_tick: loop_range.end().get(),
                    },
                );
                row.declare_semantic(
                    KEY_TIMELINE_NAV_FIT_LOOP_BTN,
                    Role::Button,
                    COPY_ACC_FIT_LOOP,
                );
            }

            let track_down_btn = ButtonDesc::new(Rect::ZERO, COPY_TRACK_HEIGHT_DOWN_BTN)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_ACC_TRACK_HEIGHT_DOWN);
            row.button_action(
                KEY_TIMELINE_NAV_TRACK_HEIGHT_DOWN_BTN,
                track_down_btn,
                TimelineNavAction::TrackHeightStepDown,
            );
            row.declare_semantic(
                KEY_TIMELINE_NAV_TRACK_HEIGHT_DOWN_BTN,
                Role::Button,
                COPY_ACC_TRACK_HEIGHT_DOWN,
            );

            let track_up_btn = ButtonDesc::new(Rect::ZERO, COPY_TRACK_HEIGHT_UP_BTN)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_ACC_TRACK_HEIGHT_UP);
            row.button_action(
                KEY_TIMELINE_NAV_TRACK_HEIGHT_UP_BTN,
                track_up_btn,
                TimelineNavAction::TrackHeightStepUp,
            );
            row.declare_semantic(
                KEY_TIMELINE_NAV_TRACK_HEIGHT_UP_BTN,
                Role::Button,
                COPY_ACC_TRACK_HEIGHT_UP,
            );

            row.badge(
                KEY_TIMELINE_NAV_ZOOM_BADGE,
                BadgeDesc::label(format_zoom_percent(
                    state.viewport.pixels_per_tick,
                    DEFAULT_PIXELS_PER_TICK,
                )),
            );

            if !metrics.compact_layout {
                row.badge(
                    KEY_TIMELINE_NAV_TRACK_HEIGHT_BADGE,
                    BadgeDesc::label(format_track_height_badge(state.viewport.track_height_px)),
                );
                row.badge(
                    KEY_TIMELINE_NAV_FOCUS_BADGE,
                    BadgeDesc::label(format_focus_badge(
                        state.focused_target.index() + 1,
                        NavFocusTarget::ALL.len(),
                        state.focused_target.accessible_label(),
                    )),
                );
            }
        });

        let total_span = compute_project_overview_span_ticks(
            project,
            playhead_tick,
            state.viewport.visible_end_tick(),
        );
        if let Ok(geom) =
            MinimapGeometry::new(metrics.minimap_size.x, metrics.minimap_size.y, total_span)
        {
            let commands = build_minimap_draw_commands(
                project,
                &state.viewport,
                playhead_tick,
                &geom,
                state.is_dark_theme(),
                state.hovered_zone,
                state.drag.map(|d| d.mode),
            );
            root.canvas_draw_list(
                KEY_TIMELINE_NAV_MINIMAP_CANVAS,
                Some(metrics.minimap_size),
                commands,
            );
            root.declare_semantic(
                KEY_TIMELINE_NAV_MINIMAP_CANVAS,
                Role::Canvas,
                COPY_ACC_MINIMAP_CANVAS,
            );
        }
    });
    view.declare_semantic(KEY_TIMELINE_NAV_ROOT, Role::Group, COPY_ACC_NAV_ROOT);
}
