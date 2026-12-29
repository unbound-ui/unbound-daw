use std::collections::BTreeMap;

use unbound_daw_core::id::{ClipId, TrackId};
use unbound_daw_core::model::MidiClip;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{PPQ, Tick, TickDuration, TickRange};
use unbound_daw_dsp::build_demo_project;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::views::timeline_nav::{
    MAX_TRACK_HEIGHT_PX, MIN_TRACK_HEIGHT_PX, MinimapHitTarget, PlayheadFollowMode,
    TimelineNavAction, TimelineNavError, TimelineNavState, apply_timeline_nav_action,
    begin_minimap_pointer_down, build_minimap_draw_commands, compute_minimap_lens_geometry,
    end_minimap_pointer_up, fit_to_loop, fit_to_project, hit_test_minimap,
    minimap_background_color, minimap_border_color, minimap_lens_border_color,
    minimap_lens_fill_color, minimap_lens_handle_color, minimap_loop_band_color,
    minimap_playhead_color, notify_manual_viewport_interaction, request_horizontal_zoom,
    request_vertical_zoom, resume_playhead_follow, step_smooth_zoom, update_minimap_pointer_move,
    update_playhead_follow,
};
use crate::views::viewmodel::{
    MAX_FRAME_PRIMITIVES_BUDGET, MAX_PIXELS_PER_TICK, MIN_PIXELS_PER_TICK, TimelineViewState,
};

#[test]
fn pointer_anchored_smooth_zoom_horizontal_and_vertical_keeps_anchor_within_one_pixel() {
    let mut nav = TimelineNavState::default();
    let mut timeline = TimelineViewState {
        pixels_per_tick: 0.08,
        track_height_px: 56.0,
        scroll_x_ticks: PPQ * 8,
        scroll_y_px: 120.0,
        ..TimelineViewState::default()
    };

    let anchor_x = 320.0;
    let anchor_y = 90.0;
    let anchor_tick_before = timeline.x_to_tick(anchor_x);
    let anchor_track_pos_before = (timeline.scroll_y_px + anchor_y) / timeline.track_height_px;

    request_horizontal_zoom(&mut nav, &timeline, 2.0, anchor_x).expect("valid horizontal zoom");
    request_vertical_zoom(&mut nav, &timeline, 1.5, anchor_y).expect("valid vertical zoom");
    assert!(nav.smooth_zoom.is_animating());

    for _ in 0..40 {
        let _ = step_smooth_zoom(&mut nav, &mut timeline, 1.0 / 60.0).expect("step zoom");
        let x_now = timeline.tick_to_x(anchor_tick_before);
        assert!((x_now - anchor_x).abs() <= 1.0);
        let y_now = anchor_track_pos_before * timeline.track_height_px - timeline.scroll_y_px;
        assert!((y_now - anchor_y).abs() <= 1.0);
    }

    assert!((timeline.pixels_per_tick - 0.16).abs() < 0.005);
    assert!((timeline.track_height_px - 84.0).abs() < 0.5);
}

#[test]
fn zoom_and_fit_fail_fast_on_invalid_inputs_and_clamp_bounds() {
    let mut nav = TimelineNavState::default();
    let mut timeline = TimelineViewState::default();
    let mut project = (*build_demo_project().expect("demo project")).clone();

    assert!(matches!(
        request_horizontal_zoom(&mut nav, &timeline, f32::NAN, 100.0),
        Err(TimelineNavError::InvalidZoomFactor { .. })
    ));
    assert!(matches!(
        request_horizontal_zoom(&mut nav, &timeline, 0.0, 100.0),
        Err(TimelineNavError::InvalidZoomFactor { .. })
    ));
    assert!(matches!(
        request_vertical_zoom(&mut nav, &timeline, -1.0, 50.0),
        Err(TimelineNavError::InvalidZoomFactor { .. })
    ));
    assert!(matches!(
        step_smooth_zoom(&mut nav, &mut timeline, -0.1),
        Err(TimelineNavError::InvalidDeltaTime { .. })
    ));

    request_horizontal_zoom(&mut nav, &timeline, 1000.0, 100.0).expect("clamp max");
    for _ in 0..60 {
        let _ = step_smooth_zoom(&mut nav, &mut timeline, 1.0 / 30.0).expect("step");
    }
    assert!((timeline.pixels_per_tick - MAX_PIXELS_PER_TICK).abs() < 0.001);

    request_vertical_zoom(&mut nav, &timeline, 0.001, 20.0).expect("clamp min track");
    for _ in 0..60 {
        let _ = step_smooth_zoom(&mut nav, &mut timeline, 1.0 / 30.0).expect("step");
    }
    assert!((timeline.track_height_px - MIN_TRACK_HEIGHT_PX).abs() < 0.1);

    request_vertical_zoom(&mut nav, &timeline, 1000.0, 20.0).expect("clamp max track");
    for _ in 0..60 {
        let _ = step_smooth_zoom(&mut nav, &mut timeline, 1.0 / 30.0).expect("step");
    }
    assert!((timeline.track_height_px - MAX_TRACK_HEIGHT_PX).abs() < 0.1);

    fit_to_project(&mut nav, &mut timeline, &project, 960.0).expect("fit project");
    assert_eq!(timeline.scroll_x_ticks, 0);
    assert!(timeline.pixels_per_tick >= MIN_PIXELS_PER_TICK);
    assert!(timeline.pixels_per_tick <= MAX_PIXELS_PER_TICK);

    project.loop_region = None;
    assert!(matches!(
        fit_to_loop(&mut nav, &mut timeline, &project, 960.0),
        Err(TimelineNavError::LoopRegionUnavailable)
    ));

    let loop_dur = TickDuration::new(PPQ * 8).expect("loop dur");
    let loop_region =
        TickRange::from_start_and_duration(Tick::new(PPQ * 4), loop_dur).expect("loop");
    project.loop_region = Some(loop_region);
    project.loop_enabled = true;
    fit_to_loop(&mut nav, &mut timeline, &project, 960.0).expect("fit loop");
    assert!(timeline.scroll_x_ticks <= PPQ * 4);
}

#[test]
fn minimap_hit_test_jump_pan_resize_and_primitive_budget_guard() {
    let mut project = (*build_demo_project().expect("demo project")).clone();
    let first_tid: TrackId = *project.tracks.keys().next().expect("track");
    if let Some(track) = project.tracks.get_mut(&first_tid) {
        for i in 0..2500u64 {
            let cid = ClipId::new(10_000 + i);
            track.clips.insert(
                cid,
                MidiClip {
                    id: cid,
                    name: NonEmptyString::new("测试片段").expect("name"),
                    start: Tick::new(i * (PPQ / 2)),
                    duration: TickDuration::new(PPQ / 4).expect("dur"),
                    notes: BTreeMap::new(),
                    extra_fields: BTreeMap::new(),
                },
            );
        }
    }

    let mut nav = TimelineNavState::with_viewport(1280.0, 800.0, 1.5, ThemeKind::Dark);
    let mut timeline = TimelineViewState {
        pixels_per_tick: 0.12,
        scroll_x_ticks: PPQ * 4,
        ..TimelineViewState::default()
    };
    let minimap_size = Vec2::new(1000.0, 44.0);
    let cmds = build_minimap_draw_commands(&project, &timeline, PPQ * 6, 800.0, minimap_size, true);
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= MAX_FRAME_PRIMITIVES_BUDGET);

    let geom = compute_minimap_lens_geometry(&project, &timeline, 800.0, minimap_size);
    assert_eq!(
        hit_test_minimap(
            &geom,
            Vec2::new(
                geom.left_handle_rect.origin.x + 1.0,
                geom.lens_rect.origin.y + 4.0
            )
        ),
        MinimapHitTarget::LeftHandle
    );
    assert_eq!(
        hit_test_minimap(
            &geom,
            Vec2::new(
                geom.right_handle_rect.origin.x + 1.0,
                geom.lens_rect.origin.y + 4.0
            )
        ),
        MinimapHitTarget::RightHandle
    );
    assert_eq!(
        hit_test_minimap(
            &geom,
            Vec2::new(
                geom.lens_rect.origin.x + geom.lens_rect.size.x * 0.5,
                geom.lens_rect.origin.y + 4.0
            )
        ),
        MinimapHitTarget::LensBody
    );

    let hit = begin_minimap_pointer_down(
        &mut nav,
        &mut timeline,
        &project,
        800.0,
        minimap_size,
        Vec2::new(750.0, 20.0),
        true,
    )
    .expect("click background");
    assert_eq!(hit, MinimapHitTarget::Background);
    assert!(nav.is_follow_temporarily_paused());
    let jumped_scroll = timeline.scroll_x_ticks;
    assert!(jumped_scroll > PPQ * 4);

    update_minimap_pointer_move(
        &mut nav,
        &mut timeline,
        &project,
        800.0,
        minimap_size,
        Vec2::new(820.0, 20.0),
    )
    .expect("pan drag");
    assert!(timeline.scroll_x_ticks >= jumped_scroll);
    assert!(end_minimap_pointer_up(&mut nav));

    let geom2 = compute_minimap_lens_geometry(&project, &timeline, 800.0, minimap_size);
    let ppt_before = timeline.pixels_per_tick;
    let right_hit = begin_minimap_pointer_down(
        &mut nav,
        &mut timeline,
        &project,
        800.0,
        minimap_size,
        Vec2::new(
            geom2.right_handle_rect.origin.x + 1.0,
            geom2.lens_rect.origin.y + 5.0,
        ),
        false,
    )
    .expect("right handle");
    assert_eq!(right_hit, MinimapHitTarget::RightHandle);
    update_minimap_pointer_move(
        &mut nav,
        &mut timeline,
        &project,
        800.0,
        minimap_size,
        Vec2::new(geom2.right_handle_rect.origin.x + 80.0, 12.0),
    )
    .expect("resize right");
    assert!(timeline.pixels_per_tick < ppt_before);
    assert!(end_minimap_pointer_up(&mut nav));
}

#[test]
fn playhead_follow_modes_manual_pause_and_resume_work_correctly() {
    let mut nav = TimelineNavState::default();
    let mut timeline = TimelineViewState {
        pixels_per_tick: 0.1,
        scroll_x_ticks: 0,
        ..TimelineViewState::default()
    };

    nav.set_follow_mode(PlayheadFollowMode::SmoothScroll);
    let out = update_playhead_follow(&mut nav, &mut timeline, PPQ * 10, true, 800.0, 1.0 / 30.0)
        .expect("smooth follow");
    assert!(out.changed);
    assert!(timeline.scroll_x_ticks > 0);

    assert!(notify_manual_viewport_interaction(&mut nav, true));
    assert!(nav.is_follow_temporarily_paused());
    let frozen_scroll = timeline.scroll_x_ticks;
    let paused_out =
        update_playhead_follow(&mut nav, &mut timeline, PPQ * 20, true, 800.0, 1.0 / 30.0)
            .expect("paused follow");
    assert!(!paused_out.changed);
    assert_eq!(timeline.scroll_x_ticks, frozen_scroll);

    assert!(resume_playhead_follow(&mut nav, &mut timeline, PPQ * 20, 800.0).expect("resume"));
    assert!(!nav.is_follow_temporarily_paused());
    assert!(timeline.scroll_x_ticks > frozen_scroll);

    nav.set_follow_mode(PlayheadFollowMode::PageTurn);
    timeline.scroll_x_ticks = 0;
    let stay = update_playhead_follow(&mut nav, &mut timeline, 3000, true, 800.0, 1.0 / 60.0)
        .expect("inside page");
    assert!(!stay.changed);
    let turned = update_playhead_follow(&mut nav, &mut timeline, 8500, true, 800.0, 1.0 / 60.0)
        .expect("turn page");
    assert!(turned.changed);
    assert!(timeline.scroll_x_ticks >= 7500);

    nav.set_follow_mode(PlayheadFollowMode::Off);
    let off_scroll = timeline.scroll_x_ticks;
    let off_out = update_playhead_follow(&mut nav, &mut timeline, 20_000, true, 800.0, 1.0 / 60.0)
        .expect("off");
    assert!(!off_out.changed);
    assert_eq!(timeline.scroll_x_ticks, off_scroll);
}

#[test]
fn dual_theme_palette_and_actions_update_state() {
    assert_ne!(
        minimap_background_color(true),
        minimap_background_color(false)
    );
    assert_ne!(minimap_border_color(true), minimap_border_color(false));
    assert_ne!(
        minimap_loop_band_color(true),
        minimap_loop_band_color(false)
    );
    assert_ne!(
        minimap_lens_fill_color(true),
        minimap_lens_fill_color(false)
    );
    assert_ne!(
        minimap_lens_border_color(true),
        minimap_lens_border_color(false)
    );
    assert_ne!(
        minimap_lens_handle_color(true),
        minimap_lens_handle_color(false)
    );
    assert_ne!(minimap_playhead_color(true), minimap_playhead_color(false));

    let project = (*build_demo_project().expect("demo project")).clone();
    let mut nav = TimelineNavState::default();
    let mut timeline = TimelineViewState::default();
    let ppt0 = timeline.pixels_per_tick;
    let th0 = timeline.track_height_px;

    assert!(
        apply_timeline_nav_action(
            &mut nav,
            &mut timeline,
            &project,
            PPQ * 2,
            900.0,
            TimelineNavAction::ZoomInHorizontal
        )
        .expect("zoom in h")
    );
    assert!(timeline.pixels_per_tick > ppt0);

    assert!(
        apply_timeline_nav_action(
            &mut nav,
            &mut timeline,
            &project,
            PPQ * 2,
            900.0,
            TimelineNavAction::ZoomInVertical
        )
        .expect("zoom in v")
    );
    assert!(timeline.track_height_px > th0);

    assert!(
        apply_timeline_nav_action(
            &mut nav,
            &mut timeline,
            &project,
            PPQ * 2,
            900.0,
            TimelineNavAction::SetFollowModeIndex(1)
        )
        .expect("set page turn")
    );
    assert_eq!(nav.follow_mode, PlayheadFollowMode::PageTurn);
}
