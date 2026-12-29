use std::collections::BTreeSet;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc,
    ViewBuilder, ui_key,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::views::piano_roll_lanes::{
    ExprLaneChannel, ExprLaneTool, LaneViewMode, MultiChannelExprState, PianoRollLanesAction,
    PianoRollLanesViewProps, RampCurvature, build_piano_roll_lanes_panel, collect_cc_curve_points,
    commit_cc_point, commit_freehand_cc_stroke, commit_segment_tension,
};
use unbound_daw::views::viewmodel::PianoRollViewState;
use unbound_daw_core::bus::{HistoryConfig, TransactionBus};
use unbound_daw_core::id::{ClipId, NoteId, TrackId};
use unbound_daw_dsp::{DspNodeRegistry, build_demo_project};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

fn demo_bus_and_clip() -> (TransactionBus, DspNodeRegistry, TrackId, ClipId) {
    let project = (*build_demo_project().expect("demo project")).clone();
    let registry = DspNodeRegistry::new();
    let (track_id, clip_id) = project
        .tracks
        .values()
        .find_map(|t| {
            t.clips
                .values()
                .find(|c| c.notes.len() >= 2)
                .map(|c| (t.id, c.id))
        })
        .expect("demo clip");
    let bus = TransactionBus::new(project, HistoryConfig::new(64).expect("history"), &registry)
        .expect("init bus");
    (bus, registry, track_id, clip_id)
}

struct LanesHarnessApp {
    initial_theme: ThemeKind,
    viewport_width: f32,
    viewport_height: f32,
    scale_factor: f32,
}

struct LanesHarnessState {
    bus: TransactionBus,
    registry: DspNodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    selected_notes: BTreeSet<NoteId>,
    piano_state: PianoRollViewState,
    lanes: MultiChannelExprState,
    dispatched: Vec<PianoRollLanesAction>,
}

impl Application for LanesHarnessApp {
    type State = LanesHarnessState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        let (bus, registry, track_id, clip_id) = demo_bus_and_clip();
        LanesHarnessState {
            bus,
            registry,
            track_id,
            clip_id,
            selected_notes: BTreeSet::new(),
            piano_state: PianoRollViewState::default(),
            lanes: MultiChannelExprState::with_viewport(
                self.viewport_width,
                self.scale_factor,
                self.initial_theme,
            ),
            dispatched: Vec::new(),
        }
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let AppEvent::Theme { kind } = event {
            state.lanes.theme = kind;
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        if let Some(action) = event.action::<PianoRollLanesAction>(ctx) {
            state.dispatched.push(action.clone());
            let changed = state
                .lanes
                .execute_action_on_bus(
                    &mut state.bus,
                    &state.registry,
                    state.track_id,
                    state.clip_id,
                    &state.selected_notes,
                    &action,
                )
                .expect("execute lanes action");
            if changed {
                return EventOutcome::new(DirtyFlags::PAINT | DirtyFlags::LAYOUT);
            }
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let project = state.bus.snapshot();
        let clip = project
            .tracks
            .get(&state.track_id)
            .and_then(|t| t.clips.get(&state.clip_id));
        let props = PianoRollLanesViewProps {
            project: &project,
            track_id: state.track_id,
            clip,
            selected_notes: &state.selected_notes,
            can_undo: state.bus.can_undo(),
            can_redo: state.bus.can_redo(),
            view_state: &state.piano_state,
            playhead_tick: 480,
            time_sig_numerator: 4,
            canvas_size: Vec2::new(self.viewport_width - 32.0, self.viewport_height - 72.0),
        };
        let host = RawNodeDesc::container()
            .width(Dim::px(self.viewport_width))
            .height(Dim::px(self.viewport_height));
        view.container(ui_key!("lanes_test_host"), host, |root| {
            build_piano_roll_lanes_panel(&state.lanes, &props, root);
        });
    }
}

fn seed_rich_multi_channel_state(st: &mut LanesHarnessState) {
    let track_id = st.track_id;
    let clip_id = st.clip_id;
    st.lanes.view_mode = LaneViewMode::Stacked;
    st.lanes.active_tool = ExprLaneTool::Ramp;
    st.lanes.ramp_curvature = RampCurvature::CrescendoConvex;
    st.lanes
        .set_channel_visible(ExprLaneChannel::Velocity, true);
    st.lanes
        .set_channel_visible(ExprLaneChannel::PitchBend, true);
    st.lanes
        .set_channel_visible(ExprLaneChannel::ModWheelCc1, true);
    st.lanes
        .set_channel_visible(ExprLaneChannel::SustainCc64, true);
    st.lanes.begin_velocity_ramp(0, 34);
    st.lanes.update_velocity_ramp(1920, 122);

    for (tick, val, tension) in [
        (0_u64, 0_i32, 0.45_f32),
        (480, 5600, -0.35),
        (960, -4800, 0.3),
        (1440, 2400, 0.0),
        (1920, 0, 0.0),
    ] {
        let _ = commit_cc_point(
            &mut st.bus,
            &st.registry,
            track_id,
            clip_id,
            ExprLaneChannel::PitchBend,
            tick,
            val,
            tension,
        );
    }

    for (tick, val, tension) in [
        (0_u64, 18_i32, 0.5_f32),
        (640, 114, -0.4),
        (1280, 64, 0.35),
        (1920, 108, 0.0),
    ] {
        let _ = commit_cc_point(
            &mut st.bus,
            &st.registry,
            track_id,
            clip_id,
            ExprLaneChannel::ModWheelCc1,
            tick,
            val,
            tension,
        );
    }

    for (tick, val, tension) in [
        (0_u64, 0_i32, 0.0_f32),
        (240, 127, 0.0),
        (960, 127, -0.35),
        (1200, 12, 0.0),
        (1440, 118, 0.0),
        (1920, 0, 0.0),
    ] {
        let _ = commit_cc_point(
            &mut st.bus,
            &st.registry,
            track_id,
            clip_id,
            ExprLaneChannel::SustainCc64,
            tick,
            val,
            tension,
        );
    }
}

#[test]
fn m5_lanes_stacked_and_single_mode_renders_in_dark_and_light_themes() {
    for (theme, width, scale) in [
        (ThemeKind::Dark, 1280.0_f32, 1.0_f32),
        (ThemeKind::Light, 1024.0_f32, 1.5_f32),
    ] {
        let app = LanesHarnessApp {
            initial_theme: theme,
            viewport_width: width,
            viewport_height: 480.0,
            scale_factor: scale,
        };
        let mut rt = AppRuntime::new(app, Vec2::new(width, 480.0));
        rt.state_mut()
            .lanes
            .set_channel_visible(ExprLaneChannel::ModWheelCc1, true);
        rt.state_mut()
            .lanes
            .set_channel_visible(ExprLaneChannel::SustainCc64, true);

        let frame = rt.frame(1.0 / 60.0);
        assert!(frame.primitives > 0);
        assert_eq!(rt.state().lanes.visible_channels().len(), 4);

        rt.state_mut().lanes.view_mode = LaneViewMode::Single;
        rt.state_mut().lanes.active_channel = ExprLaneChannel::SustainCc64;
        let single_frame = rt.frame(1.0 / 60.0);
        assert!(single_frame.primitives > 0);
        assert_eq!(
            rt.state().lanes.visible_channels(),
            vec![ExprLaneChannel::SustainCc64]
        );
    }
}

#[test]
fn m5_lanes_interactive_ramp_and_cc_workflow_roundtrip() {
    let app = LanesHarnessApp {
        initial_theme: ThemeKind::Dark,
        viewport_width: 1280.0,
        viewport_height: 480.0,
        scale_factor: 1.0,
    };
    let mut rt = AppRuntime::new(app, Vec2::new(1280.0, 480.0));

    let (track_id, clip_id) = (rt.state().track_id, rt.state().clip_id);
    rt.state_mut().lanes.active_tool = ExprLaneTool::Ramp;
    rt.state_mut().lanes.ramp_curvature = RampCurvature::CrescendoConvex;
    rt.state_mut().lanes.begin_velocity_ramp(0, 36);
    rt.state_mut().lanes.update_velocity_ramp(100_000, 124);

    let changed = {
        let st = rt.state_mut();
        st.lanes
            .execute_action_on_bus(
                &mut st.bus,
                &st.registry,
                track_id,
                clip_id,
                &BTreeSet::new(),
                &PianoRollLanesAction::ApplyVelocityRamp,
            )
            .expect("apply ramp")
    };
    assert!(changed);
    assert!(rt.state().bus.can_undo());

    let stroke: Vec<(u64, i32)> = (0..=12).map(|i| (i * 80, (i * 10) as i32)).collect();
    {
        let st = rt.state_mut();
        commit_freehand_cc_stroke(
            &mut st.bus,
            &st.registry,
            track_id,
            clip_id,
            ExprLaneChannel::ModWheelCc1,
            &stroke,
            0.015,
        )
        .expect("commit mod wheel");
        let proj = st.bus.snapshot();
        let pts = collect_cc_curve_points(
            &proj,
            track_id,
            proj.tracks[&track_id].clips.get(&clip_id),
            ExprLaneChannel::ModWheelCc1,
            &BTreeSet::new(),
            None,
        );
        assert!(pts.len() >= 2);
        commit_segment_tension(
            &mut st.bus,
            &st.registry,
            track_id,
            clip_id,
            ExprLaneChannel::ModWheelCc1,
            pts[0].point_id,
            0.45,
        )
        .expect("commit tension");
    }

    assert!(rt.frame(1.0 / 60.0).primitives > 0);
}

#[test]
fn m5_lanes_offscreen_render_dark_and_light() {
    let app = LanesHarnessApp {
        initial_theme: ThemeKind::Dark,
        viewport_width: 1280.0,
        viewport_height: 480.0,
        scale_factor: 1.0,
    };
    let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 480) else {
        return;
    };
    seed_rich_multi_channel_state(harness.runtime_mut().state_mut());
    let dark_img = harness.render_frame(0.0).expect("render dark lanes");
    let full = Rect::new(0.0, 0.0, 1280.0, 480.0);
    assert!(!dark_img.region_is_uniform(full));

    harness.runtime_mut().set_theme(ThemeKind::Light);
    harness.runtime_mut().state_mut().lanes.theme = ThemeKind::Light;
    let light_img = harness
        .render_frame(1.0 / 60.0)
        .expect("render light lanes");
    assert!(!light_img.region_is_uniform(full));
    assert!(light_img.diff_region_ratio(&dark_img, full, 4) > 0.01);

    if let Ok(dir) = std::env::var("UNBOUND_LANES_CAPTURE_DIR") {
        let out_dir = PathBuf::from(dir);
        std::fs::create_dir_all(&out_dir).expect("create capture dir");
        dark_img
            .save_png(out_dir.join("piano_roll_lanes_dark.png"))
            .expect("save dark png");
        light_img
            .save_png(out_dir.join("piano_roll_lanes_light.png"))
            .expect("save light png");
    }
}
