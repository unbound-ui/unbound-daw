pub mod copy;
pub mod follow;
pub mod minimap;
pub mod state;
pub mod zoom;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, SegmentedDesc, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::model::Project;
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;

use crate::views::tracks::is_dark_theme;
use crate::views::viewmodel::TimelineViewState;

pub use copy::{
    COPY_FIT_LOOP, COPY_FIT_LOOP_ACC, COPY_FIT_PROJECT, COPY_FIT_PROJECT_ACC,
    COPY_FOLLOW_GROUP_ACC, COPY_FOLLOW_OFF, COPY_FOLLOW_PAGE, COPY_FOLLOW_PAUSED_HINT,
    COPY_FOLLOW_SMOOTH, COPY_MINIMAP_ACCESSIBLE, COPY_NAV_PANEL_TITLE, COPY_NAV_ROOT_ACC,
    COPY_RESUME_FOLLOW, COPY_RESUME_FOLLOW_ACC, COPY_STATUS_FIT_LOOP, COPY_STATUS_FIT_PROJECT,
    COPY_STATUS_FOLLOW_PAUSED, COPY_STATUS_FOLLOW_RESUMED, COPY_STATUS_JUMPED,
    COPY_STATUS_MODE_OFF, COPY_STATUS_MODE_PAGE, COPY_STATUS_MODE_SMOOTH, COPY_STATUS_NO_LOOP,
    COPY_STATUS_READY, COPY_STATUS_ZOOM_UPDATED, COPY_THEME_DARK, COPY_THEME_LIGHT,
    COPY_TRACK_ZOOM_IN, COPY_TRACK_ZOOM_IN_ACC, COPY_TRACK_ZOOM_OUT, COPY_TRACK_ZOOM_OUT_ACC,
    COPY_ZOOM_IN, COPY_ZOOM_IN_ACC, COPY_ZOOM_OUT, COPY_ZOOM_OUT_ACC, UI_COPY_CATALOG,
    format_visible_bars_readout, format_zoom_readout,
};
pub use follow::{
    FollowUpdateOutcome, notify_manual_viewport_interaction, resume_playhead_follow,
    update_playhead_follow,
};
pub use minimap::{
    MinimapLensGeometry, begin_minimap_pointer_down, build_minimap_draw_commands,
    compute_minimap_lens_geometry, end_minimap_pointer_up, hit_test_minimap,
    minimap_background_color, minimap_border_color, minimap_lens_border_color,
    minimap_lens_fill_color, minimap_lens_handle_color, minimap_loop_band_color,
    minimap_playhead_color, minimap_x_to_tick, tick_to_minimap_x, update_minimap_pointer_move,
};
pub use state::{
    COMPACT_VIEWPORT_WIDTH_PX, DEFAULT_MIN_PROJECT_SPAN_TICKS, DEFAULT_SMOOTH_ANCHOR_RATIO,
    DEFAULT_TRACK_ZOOM_STEP_FACTOR, DEFAULT_ZOOM_DAMPING_LAMBDA, DEFAULT_ZOOM_STEP_FACTOR,
    KEY_TIMELINE_NAV_FIT_LOOP_BTN, KEY_TIMELINE_NAV_FIT_PROJECT_BTN,
    KEY_TIMELINE_NAV_FOLLOW_SEGMENTED, KEY_TIMELINE_NAV_MINIMAP_CANVAS,
    KEY_TIMELINE_NAV_RANGE_BADGE, KEY_TIMELINE_NAV_RESUME_FOLLOW_BTN, KEY_TIMELINE_NAV_ROOT,
    KEY_TIMELINE_NAV_STATUS_BADGE, KEY_TIMELINE_NAV_TOOLBAR, KEY_TIMELINE_NAV_TRACK_IN_BTN,
    KEY_TIMELINE_NAV_TRACK_OUT_BTN, KEY_TIMELINE_NAV_ZOOM_BADGE, KEY_TIMELINE_NAV_ZOOM_IN_BTN,
    KEY_TIMELINE_NAV_ZOOM_OUT_BTN, MAX_TRACK_HEIGHT_PX, MIN_TRACK_HEIGHT_PX,
    MINIMAP_COMPACT_HEIGHT_PX, MINIMAP_DEFAULT_HEIGHT_PX, MINIMAP_HANDLE_HIT_WIDTH_PX,
    MINIMAP_MIN_LENS_WIDTH_PX, MinimapDragMode, MinimapDragState, MinimapHitTarget,
    PlayheadFollowMode, SmoothZoomState, TimelineNavAction, TimelineNavError, TimelineNavState,
    TimelineNavViewportMetrics, timeline_nav_key,
};
pub use zoom::{
    anchor_scroll_x_for_zoom, anchor_scroll_y_for_zoom, clamp_pixels_per_tick,
    clamp_track_height_px, compute_project_span_ticks, fit_to_loop, fit_to_project,
    request_horizontal_zoom, request_vertical_zoom, step_smooth_zoom,
};

pub struct TimelineNavViewProps<'a> {
    pub project: &'a Project,
    pub timeline: &'a TimelineViewState,
    pub playhead_tick: u64,
    pub is_playing: bool,
    pub timeline_viewport_width_px: f32,
}

pub fn apply_timeline_nav_action(
    nav: &mut TimelineNavState,
    timeline: &mut TimelineViewState,
    project: &Project,
    playhead_tick: u64,
    timeline_viewport_width_px: f32,
    action: TimelineNavAction,
) -> Result<bool, TimelineNavError> {
    let center_x = (timeline_viewport_width_px * 0.5).max(0.0);
    let center_y = (nav.viewport_height * 0.25).max(0.0);
    match action {
        TimelineNavAction::ZoomInHorizontal => {
            request_horizontal_zoom(nav, timeline, DEFAULT_ZOOM_STEP_FACTOR, center_x)?;
            step_smooth_zoom(nav, timeline, 0.25)?;
            Ok(true)
        }
        TimelineNavAction::ZoomOutHorizontal => {
            request_horizontal_zoom(nav, timeline, 1.0 / DEFAULT_ZOOM_STEP_FACTOR, center_x)?;
            step_smooth_zoom(nav, timeline, 0.25)?;
            Ok(true)
        }
        TimelineNavAction::ZoomInVertical => {
            request_vertical_zoom(nav, timeline, DEFAULT_TRACK_ZOOM_STEP_FACTOR, center_y)?;
            step_smooth_zoom(nav, timeline, 0.25)?;
            Ok(true)
        }
        TimelineNavAction::ZoomOutVertical => {
            request_vertical_zoom(
                nav,
                timeline,
                1.0 / DEFAULT_TRACK_ZOOM_STEP_FACTOR,
                center_y,
            )?;
            step_smooth_zoom(nav, timeline, 0.25)?;
            Ok(true)
        }
        TimelineNavAction::FitToProject => {
            fit_to_project(nav, timeline, project, timeline_viewport_width_px)?;
            Ok(true)
        }
        TimelineNavAction::FitToLoop => {
            fit_to_loop(nav, timeline, project, timeline_viewport_width_px)?;
            Ok(true)
        }
        TimelineNavAction::SetFollowModeIndex(idx) => {
            nav.set_follow_mode(PlayheadFollowMode::from_index(idx));
            Ok(true)
        }
        TimelineNavAction::ResumeFollow => {
            resume_playhead_follow(nav, timeline, playhead_tick, timeline_viewport_width_px)
        }
    }
}

pub fn build_timeline_nav_bar(
    nav: &TimelineNavState,
    props: &TimelineNavViewProps<'_>,
    view: &mut ViewBuilder<'_>,
) {
    let metrics = nav.metrics();
    let dark = is_dark_theme(nav.theme);
    let pad_x = if metrics.compact { 6.0 } else { 10.0 };
    let pad_y = if metrics.compact { 4.0 } else { 6.0 };
    let gap = if metrics.compact { 4.0 } else { 6.0 };

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(pad_x, pad_y, pad_x, pad_y))
        .gap(gap);

    view.container(KEY_TIMELINE_NAV_ROOT, root_desc, |root| {
        let toolbar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_SUNKEN.raw())
            .padding(Edges::ltrb(6.0, 3.0, 6.0, 3.0))
            .gap(gap);
        root.container(KEY_TIMELINE_NAV_TOOLBAR, toolbar_desc, |bar| {
            bar.text(
                timeline_nav_key("daw_timeline_nav_title"),
                COPY_NAV_PANEL_TITLE,
                TextStyle::sized(if metrics.compact { 12.0 } else { 13.0 }),
            );

            let (vis_start, vis_end) = props
                .timeline
                .visible_tick_range(props.timeline_viewport_width_px);
            let sig_num = props.project.timebase.time_signature().numerator();
            bar.badge(
                KEY_TIMELINE_NAV_RANGE_BADGE,
                BadgeDesc::label(format_visible_bars_readout(vis_start, vis_end, sig_num)),
            );

            if !metrics.compact {
                bar.badge(
                    KEY_TIMELINE_NAV_ZOOM_BADGE,
                    BadgeDesc::label(format_zoom_readout(
                        props.timeline.pixels_per_tick,
                        props.timeline.track_height_px,
                    )),
                );
            }

            let zoom_out_btn = ButtonDesc::new(Rect::ZERO, COPY_ZOOM_OUT)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_ZOOM_OUT_ACC);
            bar.button_action(
                KEY_TIMELINE_NAV_ZOOM_OUT_BTN,
                zoom_out_btn,
                TimelineNavAction::ZoomOutHorizontal,
            );
            bar.declare_semantic(
                KEY_TIMELINE_NAV_ZOOM_OUT_BTN,
                Role::Button,
                COPY_ZOOM_OUT_ACC,
            );

            let zoom_in_btn = ButtonDesc::new(Rect::ZERO, COPY_ZOOM_IN)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_ZOOM_IN_ACC);
            bar.button_action(
                KEY_TIMELINE_NAV_ZOOM_IN_BTN,
                zoom_in_btn,
                TimelineNavAction::ZoomInHorizontal,
            );
            bar.declare_semantic(KEY_TIMELINE_NAV_ZOOM_IN_BTN, Role::Button, COPY_ZOOM_IN_ACC);

            let track_out_btn = ButtonDesc::new(Rect::ZERO, COPY_TRACK_ZOOM_OUT)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_TRACK_ZOOM_OUT_ACC);
            bar.button_action(
                KEY_TIMELINE_NAV_TRACK_OUT_BTN,
                track_out_btn,
                TimelineNavAction::ZoomOutVertical,
            );
            bar.declare_semantic(
                KEY_TIMELINE_NAV_TRACK_OUT_BTN,
                Role::Button,
                COPY_TRACK_ZOOM_OUT_ACC,
            );

            let track_in_btn = ButtonDesc::new(Rect::ZERO, COPY_TRACK_ZOOM_IN)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_TRACK_ZOOM_IN_ACC);
            bar.button_action(
                KEY_TIMELINE_NAV_TRACK_IN_BTN,
                track_in_btn,
                TimelineNavAction::ZoomInVertical,
            );
            bar.declare_semantic(
                KEY_TIMELINE_NAV_TRACK_IN_BTN,
                Role::Button,
                COPY_TRACK_ZOOM_IN_ACC,
            );

            let fit_project_btn = ButtonDesc::new(Rect::ZERO, COPY_FIT_PROJECT)
                .with_variant(ButtonVariant::Secondary)
                .compact()
                .with_accessible_name(COPY_FIT_PROJECT_ACC);
            bar.button_action(
                KEY_TIMELINE_NAV_FIT_PROJECT_BTN,
                fit_project_btn,
                TimelineNavAction::FitToProject,
            );
            bar.declare_semantic(
                KEY_TIMELINE_NAV_FIT_PROJECT_BTN,
                Role::Button,
                COPY_FIT_PROJECT_ACC,
            );

            let fit_loop_btn = ButtonDesc::new(Rect::ZERO, COPY_FIT_LOOP)
                .with_variant(ButtonVariant::Secondary)
                .compact()
                .with_accessible_name(COPY_FIT_LOOP_ACC);
            bar.button_action(
                KEY_TIMELINE_NAV_FIT_LOOP_BTN,
                fit_loop_btn,
                TimelineNavAction::FitToLoop,
            );
            bar.declare_semantic(
                KEY_TIMELINE_NAV_FIT_LOOP_BTN,
                Role::Button,
                COPY_FIT_LOOP_ACC,
            );

            let follow_seg = SegmentedDesc::new(
                Rect::ZERO,
                &[COPY_FOLLOW_SMOOTH, COPY_FOLLOW_PAGE, COPY_FOLLOW_OFF],
            )
            .with_selected(nav.follow_mode.to_index());
            bar.segmented_action(
                KEY_TIMELINE_NAV_FOLLOW_SEGMENTED,
                follow_seg,
                TimelineNavAction::SetFollowModeIndex,
            );
            bar.declare_semantic(
                KEY_TIMELINE_NAV_FOLLOW_SEGMENTED,
                Role::RadioGroup,
                COPY_FOLLOW_GROUP_ACC,
            );

            if nav.is_follow_temporarily_paused() {
                let resume_btn = ButtonDesc::new(Rect::ZERO, COPY_RESUME_FOLLOW)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(COPY_RESUME_FOLLOW_ACC);
                bar.button_action(
                    KEY_TIMELINE_NAV_RESUME_FOLLOW_BTN,
                    resume_btn,
                    TimelineNavAction::ResumeFollow,
                );
                bar.declare_semantic(
                    KEY_TIMELINE_NAV_RESUME_FOLLOW_BTN,
                    Role::Button,
                    COPY_RESUME_FOLLOW_ACC,
                );
            } else if !metrics.compact {
                bar.badge(
                    KEY_TIMELINE_NAV_STATUS_BADGE,
                    BadgeDesc::label(if props.is_playing {
                        nav.follow_mode.label()
                    } else {
                        nav.status_message.as_str()
                    }),
                );
            }
        });

        let minimap_cmds = build_minimap_draw_commands(
            props.project,
            props.timeline,
            props.playhead_tick,
            props.timeline_viewport_width_px,
            metrics.minimap_size,
            dark,
        );
        root.canvas_draw_list(
            KEY_TIMELINE_NAV_MINIMAP_CANVAS,
            Some(metrics.minimap_size),
            minimap_cmds,
        );
        root.declare_semantic(
            KEY_TIMELINE_NAV_MINIMAP_CANVAS,
            Role::Canvas,
            COPY_MINIMAP_ACCESSIBLE,
        );
    });
    view.declare_semantic(KEY_TIMELINE_NAV_ROOT, Role::Group, COPY_NAV_ROOT_ACC);
}
