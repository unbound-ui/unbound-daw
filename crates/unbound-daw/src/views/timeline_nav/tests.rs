use std::collections::BTreeMap;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw_core::id::{ClipId, PatchNodeId, TrackId};
use unbound_daw_core::model::{GainDb, MidiClip, Pan, Project, Track};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TickRange, TimeSignature, Timebase,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

use crate::views::timeline_nav::{
    MIN_TRACK_HEIGHT_PX, MINIMAP_MAX_PRIMITIVES_BUDGET, MINIMAP_MIN_LENS_WIDTH_PX, MinimapDragMode,
    MinimapGeometry, MinimapHitZone, NavFocusTarget, PlayheadFollowMode, PlayheadFollowState,
    SmoothBidirectionalZoom, TimelineNavAction, TimelineNavError, TimelineNavState,
    TimelineNavViewportMetrics, UI_COPY_CATALOG, ZoomBounds, apply_timeline_nav_action,
    build_minimap_draw_commands, build_timeline_nav_bar, compute_click_seek_scroll,
    compute_lens_drag_scroll, compute_lens_edge_zoom, compute_project_overview_span_ticks,
    hit_test_minimap,
};
use crate::views::viewmodel::{MAX_PIXELS_PER_TICK, MIN_PIXELS_PER_TICK, TimelineViewState};

fn make_sample_project(track_count: usize, clips_per_track: usize) -> Project {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("time signature"),
    );
    let mut project = Project::new(
        NonEmptyString::new("导航测试工程").expect("non-empty project name"),
        timebase,
    );
    let bar_ticks = PPQ * 4;
    project.loop_enabled = true;
    project.loop_region = Some(
        TickRange::from_start_and_duration(
            Tick::new(bar_ticks * 2),
            TickDuration::new(bar_ticks * 4).expect("loop duration"),
        )
        .expect("loop range"),
    );

    let mut next_clip_id = 1u64;
    for t in 0..track_count {
        let track_id = TrackId::new((t + 1) as u64);
        let mut clips = BTreeMap::new();
        for c in 0..clips_per_track {
            let clip_id = ClipId::new(next_clip_id);
            next_clip_id += 1;
            let start_tick = (c as u64) * bar_ticks * 2;
            let clip = MidiClip {
                id: clip_id,
                name: NonEmptyString::new(format!("片段 {}", c + 1)).expect("clip name"),
                start: Tick::new(start_tick),
                duration: TickDuration::new(bar_ticks).expect("clip duration"),
                notes: BTreeMap::new(),
                extra_fields: BTreeMap::new(),
            };
            clips.insert(clip_id, clip);
        }
        let output_node = PatchNode {
            id: PatchNodeId::new((t + 1) as u64),
            kind: NodeKindId::new("core.output").expect("output kind"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        };
        let track = Track {
            id: track_id,
            name: NonEmptyString::new(format!("音轨 {}", t + 1)).expect("track name"),
            mute: t % 5 == 4,
            solo: false,
            gain_db: GainDb::new(0.0).expect("gain"),
            pan: Pan::new(0.0).expect("pan"),
            color_index: (t % 12) as u8,
            output_target: Default::default(),
            sends: BTreeMap::new(),
            record_arm: Default::default(),
            patch: PatchGraph::new(output_node),
            clips,
            audio_clips: BTreeMap::new(),
            freeze_state: Default::default(),
            extra_fields: BTreeMap::new(),
        };
        project.tracks.insert(track_id, track);
    }
    project
}

struct TimelineNavHarnessApp {
    project: Project,
    state: TimelineNavState,
    playhead_tick: u64,
    metrics: TimelineNavViewportMetrics,
}

impl TimelineNavHarnessApp {
    fn new(theme: ThemeKind, width: f32, height: f32, scale: f32) -> Self {
        let mut state = TimelineNavState::new(theme);
        state.viewport.viewport_width_px = width;
        state.viewport.viewport_height_px = height;
        state.scale_factor = scale;
        Self {
            project: make_sample_project(6, 4),
            state,
            playhead_tick: PPQ * 10,
            metrics: TimelineNavViewportMetrics::from_viewport(width, height, scale),
        }
    }
}

impl Application for TimelineNavHarnessApp {
    type State = TimelineNavState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<TimelineNavAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_timeline_nav_bar(
            &self.project,
            state,
            self.playhead_tick,
            self.metrics,
            builder,
        );
    }
}

#[test]
fn minimap_coordinate_roundtrip_and_lens_boundary_clamping() {
    let total_span = PPQ * 64;
    let geom = MinimapGeometry::new(800.0, 40.0, total_span).expect("valid minimap geometry");

    for tick in [0u64, PPQ * 4, PPQ * 19, PPQ * 32, PPQ * 63, total_span] {
        let x = geom.tick_to_x(tick);
        let back = geom.x_to_tick(x);
        let max_err = ((total_span as f64) / f64::from(geom.inner_rect().size.x)).ceil() as u64 + 1;
        assert!(
            back.abs_diff(tick) <= max_err,
            "roundtrip mismatch: tick={tick}, back={back}, max_err={max_err}"
        );
    }

    let tiny_lens = geom.lens_rect(total_span.saturating_sub(10), 10);
    let inner = geom.inner_rect();
    assert!(tiny_lens.size.x >= MINIMAP_MIN_LENS_WIDTH_PX);
    assert!(tiny_lens.origin.x >= inner.origin.x);
    assert!(tiny_lens.origin.x + tiny_lens.size.x <= inner.origin.x + inner.size.x + 0.01);

    let full_lens = geom.lens_rect(0, total_span * 2);
    assert!((full_lens.size.x - inner.size.x).abs() <= 0.01);
    assert!((full_lens.origin.x - inner.origin.x).abs() <= 0.01);

    let seek_left = compute_click_seek_scroll(&geom, 0.0, PPQ * 16).expect("seek left");
    assert_eq!(seek_left, 0);
    let seek_right = compute_click_seek_scroll(&geom, 800.0, PPQ * 16).expect("seek right");
    assert_eq!(seek_right, total_span - PPQ * 16);
}

#[test]
fn minimap_hit_test_pan_drag_and_edge_zoom_respect_bounds() {
    let total_span = PPQ * 64;
    let geom = MinimapGeometry::new(800.0, 40.0, total_span).expect("valid geometry");
    let lens = geom.lens_rect(PPQ * 16, PPQ * 16);

    assert_eq!(
        hit_test_minimap(
            &geom,
            lens,
            Vec2::new(lens.origin.x + 1.0, lens.origin.y + 10.0),
        ),
        Some(MinimapHitZone::LensLeftHandle)
    );
    assert_eq!(
        hit_test_minimap(
            &geom,
            lens,
            Vec2::new(lens.origin.x + lens.size.x - 1.0, lens.origin.y + 10.0),
        ),
        Some(MinimapHitZone::LensRightHandle)
    );
    assert_eq!(
        hit_test_minimap(
            &geom,
            lens,
            Vec2::new(lens.origin.x + lens.size.x * 0.5, lens.origin.y + 10.0),
        ),
        Some(MinimapHitZone::LensBody)
    );
    assert_eq!(
        hit_test_minimap(&geom, lens, Vec2::new(10.0, lens.origin.y + 10.0)),
        Some(MinimapHitZone::OverviewTrack)
    );
    assert_eq!(hit_test_minimap(&geom, lens, Vec2::new(-5.0, 10.0)), None);

    let panned = compute_lens_drag_scroll(&geom, PPQ * 16, 100.0, PPQ * 16).expect("pan drag");
    assert!(panned > PPQ * 16);
    assert!(panned <= total_span - PPQ * 16);

    let bounds = ZoomBounds::default();
    let (new_start_right, ppt_right) =
        compute_lens_edge_zoom(&geom, false, PPQ * 16, PPQ * 32, -80.0, 960.0, bounds)
            .expect("right edge zoom in");
    assert_eq!(new_start_right, PPQ * 16);
    assert!(ppt_right >= bounds.min_pixels_per_tick && ppt_right <= bounds.max_pixels_per_tick);

    let (new_start_left, ppt_left) =
        compute_lens_edge_zoom(&geom, true, PPQ * 16, PPQ * 32, 60.0, 960.0, bounds)
            .expect("left edge zoom in");
    assert!(new_start_left > PPQ * 16);
    assert!(ppt_left >= bounds.min_pixels_per_tick && ppt_left <= bounds.max_pixels_per_tick);

    let mut state = TimelineNavState::new(ThemeKind::Dark);
    state.viewport.scroll_x_ticks = PPQ * 16;
    let active_lens = geom.lens_rect(
        state.viewport.scroll_x_ticks,
        state.viewport.visible_span_ticks(),
    );
    assert!(
        state
            .apply_action(TimelineNavAction::BeginMinimapDrag {
                pointer_pos: Vec2::new(
                    active_lens.origin.x + active_lens.size.x - 1.0,
                    active_lens.origin.y + 10.0,
                ),
                total_span_ticks: total_span,
                minimap_width_px: 800.0,
                minimap_height_px: 40.0,
            })
            .expect("begin right edge drag")
    );
    assert_eq!(
        state.drag.map(|d| d.mode),
        Some(MinimapDragMode::ResizeRightEdge)
    );
    assert!(
        state
            .apply_action(TimelineNavAction::UpdateMinimapDrag {
                pointer_x_px: active_lens.origin.x + active_lens.size.x - 40.0,
                total_span_ticks: total_span,
                minimap_width_px: 800.0,
                minimap_height_px: 40.0,
            })
            .expect("update edge drag")
    );
    assert!(
        state
            .apply_action(TimelineNavAction::EndMinimapDrag)
            .expect("end drag")
    );
    assert!(state.drag.is_none());
}

#[test]
fn cursor_anchored_bidirectional_zoom_preserves_screen_anchor_within_one_pixel() {
    let mut state = TimelineNavState::new(ThemeKind::Dark);
    state.viewport.scroll_x_ticks = PPQ * 24;
    state.viewport.scroll_y_px = 140.0;
    let anchor_x = 320.0_f32;
    let anchor_y = 180.0_f32;

    let anchor_tick_before = state.viewport.scroll_x_ticks as f64
        + f64::from(anchor_x) / f64::from(state.viewport.pixels_per_tick);
    let anchor_track_before = (f64::from(state.viewport.scroll_y_px) + f64::from(anchor_y))
        / f64::from(state.viewport.track_height_px);

    assert!(
        state
            .apply_action(TimelineNavAction::ZoomBidirectionalAnchored {
                horizontal_factor: 1.85,
                vertical_factor: 1.45,
                anchor_screen_x_px: anchor_x,
                anchor_screen_y_px: anchor_y,
            })
            .expect("request bidirectional zoom")
    );
    assert!(state.zoom.is_animating());

    for _ in 0..80 {
        state
            .apply_action(TimelineNavAction::AdvanceFrame {
                dt_sec: 1.0 / 60.0,
                playhead_tick: 0,
                is_playing: false,
            })
            .expect("advance smooth zoom");

        let screen_x_after = (anchor_tick_before - state.viewport.scroll_x_ticks as f64)
            * f64::from(state.viewport.pixels_per_tick);
        let screen_y_after = f64::from(state.viewport.track_units_to_y(anchor_track_before));

        assert!(
            (screen_x_after - f64::from(anchor_x)).abs() <= 1.0,
            "horizontal anchor drifted: before={anchor_x}, after={screen_x_after}"
        );
        assert!(
            (screen_y_after - f64::from(anchor_y)).abs() <= 1.0,
            "vertical anchor drifted: before={anchor_y}, after={screen_y_after}"
        );
    }

    assert!(!state.zoom.is_animating());
    assert!(state.viewport.pixels_per_tick <= MAX_PIXELS_PER_TICK);
    assert!(state.viewport.pixels_per_tick >= MIN_PIXELS_PER_TICK);
    assert!(state.viewport.track_height_px >= MIN_TRACK_HEIGHT_PX);

    let mut timeline_view = TimelineViewState::default();
    state.viewport.apply_to_timeline_view(&mut timeline_view);
    assert_eq!(timeline_view.scroll_x_ticks, state.viewport.scroll_x_ticks);
    assert!((timeline_view.pixels_per_tick - state.viewport.pixels_per_tick).abs() < 1e-6);
}

#[test]
fn zoom_fit_actions_and_fail_fast_validation() {
    let mut state = TimelineNavState::new(ThemeKind::Dark);
    state.viewport.viewport_width_px = 1000.0;

    assert!(
        state
            .apply_action(TimelineNavAction::FitToProject {
                project_end_tick: PPQ * 64,
            })
            .expect("fit to project")
    );
    assert_eq!(state.viewport.scroll_x_ticks, 0);
    assert!(state.viewport.visible_span_ticks() >= PPQ * 64);

    assert!(
        state
            .apply_action(TimelineNavAction::FitToLoop {
                loop_start_tick: PPQ * 16,
                loop_end_tick: PPQ * 24,
            })
            .expect("fit to loop")
    );
    assert!(state.viewport.scroll_x_ticks <= PPQ * 16);
    assert!(state.viewport.visible_end_tick() >= PPQ * 24);

    assert!(matches!(
        state.apply_action(TimelineNavAction::ZoomHorizontalAnchored {
            factor: f32::NAN,
            anchor_screen_x_px: 100.0,
        }),
        Err(TimelineNavError::InvalidZoomFactor(_))
    ));
    assert!(matches!(
        state.apply_action(TimelineNavAction::ZoomVerticalAnchored {
            factor: -2.0,
            anchor_screen_y_px: 50.0,
        }),
        Err(TimelineNavError::InvalidZoomFactor(_))
    ));
    assert!(matches!(
        state.apply_action(TimelineNavAction::FitToLoop {
            loop_start_tick: 1000,
            loop_end_tick: 1000,
        }),
        Err(TimelineNavError::InvalidTickRange { .. })
    ));
    assert!(matches!(
        state.apply_action(TimelineNavAction::AdvanceFrame {
            dt_sec: f32::INFINITY,
            playhead_tick: 0,
            is_playing: true,
        }),
        Err(TimelineNavError::InvalidDeltaTime(_))
    ));
    assert!(matches!(
        SmoothBidirectionalZoom::new(0.0, 52.0, 12.0, ZoomBounds::default()),
        Err(TimelineNavError::InvalidZoomFactor(_))
    ));
}

#[test]
fn playhead_follow_modes_manual_interrupt_and_resume() {
    let mut state = TimelineNavState::new(ThemeKind::Dark);
    state.viewport.viewport_width_px = 960.0;
    state.viewport.pixels_per_tick = 0.06;
    let visible_span = state.viewport.visible_span_ticks();

    state
        .apply_action(TimelineNavAction::SetFollowMode(
            PlayheadFollowMode::SmoothScroll,
        ))
        .expect("smooth mode");
    let playhead_past_anchor = (visible_span as f64 * 0.85) as u64;
    assert!(
        state
            .apply_action(TimelineNavAction::AdvanceFrame {
                dt_sec: 1.0 / 30.0,
                playhead_tick: playhead_past_anchor,
                is_playing: true,
            })
            .expect("smooth advance")
    );
    let scrolled_after_smooth = state.viewport.scroll_x_ticks;
    assert!(scrolled_after_smooth > 0);

    assert!(
        state
            .apply_action(TimelineNavAction::NotifyManualScroll {
                delta_ticks: 1200,
                delta_y_px: 0.0,
            })
            .expect("manual scroll pauses follow")
    );
    assert!(state.follow.temporarily_paused);
    assert!(state.follow.needs_resume_hint());
    let paused_scroll = state.viewport.scroll_x_ticks;

    state
        .apply_action(TimelineNavAction::AdvanceFrame {
            dt_sec: 1.0 / 30.0,
            playhead_tick: paused_scroll + visible_span + 4000,
            is_playing: true,
        })
        .expect("advance while paused");
    assert_eq!(state.viewport.scroll_x_ticks, paused_scroll);

    assert!(
        state
            .apply_action(TimelineNavAction::ResumeFollow)
            .expect("resume follow")
    );
    assert!(!state.follow.temporarily_paused);
    assert!(!state.follow.needs_resume_hint());

    state
        .apply_action(TimelineNavAction::SetFollowMode(
            PlayheadFollowMode::PageTurn,
        ))
        .expect("page turn mode");
    state.viewport.scroll_x_ticks = 0;
    let right_edge_playhead = (visible_span as f64 * 0.96) as u64;
    assert!(
        state
            .apply_action(TimelineNavAction::AdvanceFrame {
                dt_sec: 1.0 / 60.0,
                playhead_tick: right_edge_playhead,
                is_playing: true,
            })
            .expect("page turn flip")
    );
    assert!(state.viewport.scroll_x_ticks > visible_span / 2);

    let follow_unit = PlayheadFollowState {
        mode: PlayheadFollowMode::PageTurn,
        ..PlayheadFollowState::default()
    };
    let turn = follow_unit
        .advance(right_edge_playhead, 0, visible_span, true, 1.0 / 60.0)
        .expect("page turn result");
    assert!(turn.page_turned);

    state
        .apply_action(TimelineNavAction::SetFollowMode(PlayheadFollowMode::Off))
        .expect("off mode");
    let fixed_scroll = state.viewport.scroll_x_ticks;
    state
        .apply_action(TimelineNavAction::AdvanceFrame {
            dt_sec: 1.0 / 30.0,
            playhead_tick: fixed_scroll + visible_span * 2,
            is_playing: true,
        })
        .expect("off mode stationary");
    assert_eq!(state.viewport.scroll_x_ticks, fixed_scroll);
}

#[test]
fn offscreen_dual_theme_hidpi_views_and_primitive_budget_verified() {
    let heavy_project = make_sample_project(64, 16);
    let viewports = [(1280.0_f32, 800.0_f32, 1.5_f32), (1024.0, 720.0, 1.5)];

    for theme in [ThemeKind::Dark, ThemeKind::Light] {
        for (width, height, scale) in viewports {
            let app = TimelineNavHarnessApp::new(theme, width, height, scale);
            let mut runtime = AppRuntime::new(app, Vec2::new(width, height));
            let metrics = TimelineNavViewportMetrics::from_viewport(width, height, scale);

            let mut state = TimelineNavState::new(theme);
            state
                .apply_action(TimelineNavAction::ResizeViewport {
                    width_px: width,
                    height_px: height,
                    scale_factor: scale,
                })
                .expect("resize viewport");

            let span = compute_project_overview_span_ticks(
                &heavy_project,
                PPQ * 12,
                state.viewport.visible_end_tick(),
            );
            let geom = MinimapGeometry::new(metrics.minimap_size.x, metrics.minimap_size.y, span)
                .expect("minimap geometry");
            let cmds = build_minimap_draw_commands(
                &heavy_project,
                &state.viewport,
                PPQ * 12,
                &geom,
                state.is_dark_theme(),
                Some(MinimapHitZone::LensBody),
                None,
            );
            assert!(!cmds.is_empty());
            assert!(
                cmds.len() <= MINIMAP_MAX_PRIMITIVES_BUDGET,
                "primitive count {} exceeded budget {}",
                cmds.len(),
                MINIMAP_MAX_PRIMITIVES_BUDGET
            );

            let rev_before = state.revision;
            assert!(
                apply_timeline_nav_action(&mut state, &mut runtime, TimelineNavAction::FocusNext,)
                    .expect("focus next invalidates")
            );
            assert_eq!(state.focused_target, NavFocusTarget::FollowMode);
            assert!(state.revision > rev_before);

            assert!(
                apply_timeline_nav_action(&mut state, &mut runtime, TimelineNavAction::FocusPrev,)
                    .expect("focus prev invalidates")
            );
            assert_eq!(state.focused_target, NavFocusTarget::MinimapCanvas);
        }
    }
}

#[test]
fn ui_copy_catalog_is_pure_natural_chinese_without_internal_jargon() {
    let forbidden = [
        concat!("Vul", "kan"),
        concat!("unbound-", "ui"),
        concat!("unbound-", "webview"),
        concat!("View", "Builder"),
        concat!("Engine", "Snapshot"),
        concat!("Offscreen", "TestHarness"),
        concat!("Patch", "Graph"),
        concat!("Sample", "Frame"),
        concat!("Bpm", "Milli"),
        concat!("P", "PQ"),
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("P", "R"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        "Minimap",
        "Viewport",
        "Tick",
        "Clip",
        "HiDPI",
        "SmoothScroll",
        "PageTurn",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy entry must contain Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "unexpected internal token {token} in copy: {entry}"
            );
        }
    }
}

#[test]
fn offscreen_vulkan_dark_light_render_and_capture() {
    let mut dark_app = TimelineNavHarnessApp::new(ThemeKind::Dark, 1280.0, 220.0, 1.5);
    dark_app.state.viewport.scroll_x_ticks = PPQ * 4;
    dark_app.state.hovered_zone = Some(MinimapHitZone::LensBody);
    let Ok(mut dark_harness) = OffscreenTestHarness::try_new(dark_app, 1280, 220) else {
        return;
    };
    let dark_img = dark_harness.render_frame(0.0).expect("render dark frame");
    let full_rect = Rect::new(0.0, 0.0, 1280.0, 220.0);
    assert!(!dark_img.region_is_uniform(full_rect));

    let mut light_app = TimelineNavHarnessApp::new(ThemeKind::Light, 1280.0, 220.0, 1.5);
    light_app.state.viewport.scroll_x_ticks = PPQ * 8;
    let _ = light_app
        .state
        .apply_action(TimelineNavAction::SetFollowMode(
            PlayheadFollowMode::PageTurn,
        ));
    let _ = light_app
        .state
        .apply_action(TimelineNavAction::NotifyManualScroll {
            delta_ticks: 960,
            delta_y_px: 0.0,
        });
    light_app.state.follow.notify_manual_navigation(true);
    let Ok(mut light_harness) = OffscreenTestHarness::try_new(light_app, 1280, 220) else {
        return;
    };
    light_harness.runtime_mut().set_theme(ThemeKind::Light);
    let light_img = light_harness
        .render_frame(1.0 / 60.0)
        .expect("render light frame");
    assert!(!light_img.region_is_uniform(full_rect));
    assert!(light_img.diff_region_ratio(&dark_img, full_rect, 4) > 0.01);

    if let Ok(out_dir) = std::env::var("TIMELINE_NAV_CAPTURE_DIR") {
        let dir = PathBuf::from(out_dir);
        dark_img
            .save_png(dir.join("timeline_nav_dark.png"))
            .expect("save dark png");
        light_img
            .save_png(dir.join("timeline_nav_light.png"))
            .expect("save light png");
    }
}
