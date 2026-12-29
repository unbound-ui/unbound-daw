use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc,
    ViewBuilder, ui_key,
};
use unbound_daw::views::timeline_nav::{
    KEY_TIMELINE_NAV_FIT_LOOP_BTN, KEY_TIMELINE_NAV_FIT_PROJECT_BTN,
    KEY_TIMELINE_NAV_RESUME_FOLLOW_BTN, KEY_TIMELINE_NAV_TRACK_IN_BTN,
    KEY_TIMELINE_NAV_TRACK_OUT_BTN, KEY_TIMELINE_NAV_ZOOM_IN_BTN, KEY_TIMELINE_NAV_ZOOM_OUT_BTN,
    PlayheadFollowMode, TimelineNavAction, TimelineNavState, TimelineNavViewProps, UI_COPY_CATALOG,
    apply_timeline_nav_action, begin_minimap_pointer_down, build_timeline_nav_bar,
    end_minimap_pointer_up, format_visible_bars_readout, format_zoom_readout,
    notify_manual_viewport_interaction, request_horizontal_zoom, step_smooth_zoom,
    update_minimap_pointer_move, update_playhead_follow,
};
use unbound_daw::views::viewmodel::{MAX_FRAME_PRIMITIVES_BUDGET, TimelineViewState};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{PPQ, Tick, TickDuration, TickRange};
use unbound_daw_dsp::build_demo_project;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

struct TimelineNavHarnessApp {
    initial_theme: ThemeKind,
    viewport_width: f32,
    viewport_height: f32,
    scale_factor: f32,
}

struct TimelineNavHarnessState {
    project: Project,
    timeline: TimelineViewState,
    nav: TimelineNavState,
    playhead_tick: u64,
    is_playing: bool,
    received_actions: Vec<TimelineNavAction>,
}

impl Application for TimelineNavHarnessApp {
    type State = TimelineNavHarnessState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        let mut project = (*build_demo_project().expect("demo project")).clone();
        project.loop_enabled = true;
        let loop_dur = TickDuration::new(PPQ * 8).expect("loop dur");
        let loop_region =
            TickRange::from_start_and_duration(Tick::new(PPQ * 4), loop_dur).expect("loop");
        project.loop_region = Some(loop_region);
        TimelineNavHarnessState {
            project,
            timeline: TimelineViewState::default(),
            nav: TimelineNavState::with_viewport(
                self.viewport_width,
                self.viewport_height,
                self.scale_factor,
                self.initial_theme,
            ),
            playhead_tick: PPQ * 6,
            is_playing: true,
            received_actions: Vec::new(),
        }
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let AppEvent::Theme { kind } = event {
            state.nav.theme = kind;
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        if let Some(action) = event.action::<TimelineNavAction>(ctx) {
            state.received_actions.push(action);
            let viewport_w = (self.viewport_width - 240.0).max(320.0);
            if apply_timeline_nav_action(
                &mut state.nav,
                &mut state.timeline,
                &state.project,
                state.playhead_tick,
                viewport_w,
                action,
            )
            .is_ok()
            {
                return EventOutcome::new(DirtyFlags::PAINT | DirtyFlags::LAYOUT);
            }
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let root_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(self.viewport_width))
            .height(Dim::px(self.viewport_height))
            .gap(4.0);
        let props = TimelineNavViewProps {
            project: &state.project,
            timeline: &state.timeline,
            playhead_tick: state.playhead_tick,
            is_playing: state.is_playing,
            timeline_viewport_width_px: (self.viewport_width - 240.0).max(320.0),
        };
        view.container(ui_key!("daw_m5_timeline_nav_test_root"), root_desc, |col| {
            build_timeline_nav_bar(&state.nav, &props, col);
        });
    }
}

#[test]
fn timeline_nav_renders_dark_and_light_across_hidpi_viewports() {
    let viewports = [(1280.0, 800.0, 1.5), (1024.0, 720.0, 1.5)];
    for (w, h, scale) in viewports {
        let mut runtime = AppRuntime::new(
            TimelineNavHarnessApp {
                initial_theme: ThemeKind::Dark,
                viewport_width: w,
                viewport_height: h,
                scale_factor: scale,
            },
            Vec2::new(w, h),
        );
        let dark_frame = runtime.frame(1.0 / 60.0);
        assert!(dark_frame.primitives > 0);
        assert!(dark_frame.primitives <= MAX_FRAME_PRIMITIVES_BUDGET);

        runtime.set_theme(ThemeKind::Light);
        runtime.invalidate();
        let light_frame = runtime.frame(1.0 / 60.0);
        assert!(light_frame.primitives > 0);
        assert!(light_frame.primitives <= MAX_FRAME_PRIMITIVES_BUDGET);
    }
}

#[test]
fn timeline_nav_buttons_and_resume_follow_flow_end_to_end() {
    let mut runtime = AppRuntime::new(
        TimelineNavHarnessApp {
            initial_theme: ThemeKind::Dark,
            viewport_width: 1280.0,
            viewport_height: 800.0,
            scale_factor: 1.5,
        },
        Vec2::new(1280.0, 800.0),
    );
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);

    let click_keys = [
        KEY_TIMELINE_NAV_ZOOM_IN_BTN,
        KEY_TIMELINE_NAV_ZOOM_OUT_BTN,
        KEY_TIMELINE_NAV_TRACK_IN_BTN,
        KEY_TIMELINE_NAV_TRACK_OUT_BTN,
        KEY_TIMELINE_NAV_FIT_PROJECT_BTN,
        KEY_TIMELINE_NAV_FIT_LOOP_BTN,
    ];
    for key in click_keys {
        runtime.dispatch(AppEvent::Click {
            node: key,
            pos: Vec2::ZERO,
            count: 1,
        });
        runtime.invalidate();
        assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    }
    assert_eq!(runtime.state().received_actions.len(), click_keys.len());

    {
        let st = runtime.state_mut();
        assert!(notify_manual_viewport_interaction(&mut st.nav, true));
        assert!(st.nav.is_follow_temporarily_paused());
    }
    runtime.invalidate();
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);

    runtime.dispatch(AppEvent::Click {
        node: KEY_TIMELINE_NAV_RESUME_FOLLOW_BTN,
        pos: Vec2::ZERO,
        count: 1,
    });
    runtime.invalidate();
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    assert!(!runtime.state().nav.is_follow_temporarily_paused());
}

#[test]
fn timeline_nav_minimap_zoom_and_follow_integration() {
    let mut project = (*build_demo_project().expect("demo project")).clone();
    project.loop_enabled = true;
    let loop_dur = TickDuration::new(PPQ * 8).expect("loop dur");
    let loop_region =
        TickRange::from_start_and_duration(Tick::new(PPQ * 4), loop_dur).expect("loop");
    project.loop_region = Some(loop_region);
    let mut nav = TimelineNavState::with_viewport(1280.0, 800.0, 1.5, ThemeKind::Dark);
    let mut timeline = TimelineViewState {
        pixels_per_tick: 0.1,
        scroll_x_ticks: PPQ * 2,
        ..TimelineViewState::default()
    };

    let anchor_x = 260.0;
    let anchor_tick = timeline.x_to_tick(anchor_x);
    request_horizontal_zoom(&mut nav, &timeline, 1.8, anchor_x).expect("zoom");
    for _ in 0..30 {
        let _ = step_smooth_zoom(&mut nav, &mut timeline, 1.0 / 60.0).expect("step");
        assert!((timeline.tick_to_x(anchor_tick) - anchor_x).abs() <= 1.0);
    }

    let minimap_size = nav.metrics().minimap_size;
    let _ = begin_minimap_pointer_down(
        &mut nav,
        &mut timeline,
        &project,
        960.0,
        minimap_size,
        Vec2::new(minimap_size.x * 0.65, 16.0),
        true,
    )
    .expect("minimap down");
    assert!(nav.is_follow_temporarily_paused());
    let _ = update_minimap_pointer_move(
        &mut nav,
        &mut timeline,
        &project,
        960.0,
        minimap_size,
        Vec2::new(minimap_size.x * 0.72, 16.0),
    )
    .expect("minimap drag");
    assert!(end_minimap_pointer_up(&mut nav));

    nav.set_follow_mode(PlayheadFollowMode::PageTurn);
    let out = update_playhead_follow(&mut nav, &mut timeline, PPQ * 40, true, 960.0, 1.0 / 60.0)
        .expect("page turn");
    assert!(out.changed);
}

#[test]
fn timeline_nav_ui_copy_has_zero_engineering_jargon() {
    let banned = [
        concat!("A", "DR"),
        concat!("M", "CP"),
        concat!("R", "PC"),
        concat!("D", "SP"),
        concat!("Iss", "ue"),
        concat!("P", "R"),
        concat!("P", "PQ"),
        concat!("Vul", "kan"),
        concat!("F", "FI"),
        concat!("unbound", "-ui"),
        concat!("Patch", "Graph"),
        concat!("View", "Builder"),
        concat!("Bpm", "Milli"),
        concat!("Sample", "Frame"),
        concat!("Engine", "Snapshot"),
        concat!("Offscreen", "TestHarness"),
        concat!("Lava", "pipe"),
        concat!("Win", "VDD"),
    ];
    let dynamic_samples = [
        format_zoom_readout(0.06, 52.0),
        format_zoom_readout(0.18, 84.0),
        format_visible_bars_readout(0, PPQ * 32, 4),
    ];
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG
        .iter()
        .copied()
        .chain(dynamic_samples.iter().map(String::as_str))
    {
        assert!(!entry.trim().is_empty());
        for term in banned {
            assert!(!entry.contains(term), "发现禁用词 {} 于 {}", term, entry);
        }
    }
}
