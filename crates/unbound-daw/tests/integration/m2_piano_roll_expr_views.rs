use std::collections::BTreeSet;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc,
    ViewBuilder, ui_key,
};
use unbound_daw::views::piano_roll_expr::*;
use unbound_daw::views::viewmodel::PianoRollViewState;
use unbound_daw_core::bus::{HistoryConfig, TransactionBus};
use unbound_daw_core::id::{ClipId, NoteId, TrackId};
use unbound_daw_dsp::{DspNodeRegistry, build_demo_project};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dCommand;

fn demo_bus_and_first_clip() -> (TransactionBus, DspNodeRegistry, TrackId, ClipId) {
    let project = (*build_demo_project().expect("demo project")).clone();
    let registry = DspNodeRegistry::new();
    let (track_id, clip_id) = project
        .tracks
        .values()
        .find_map(|t| {
            t.clips
                .values()
                .find(|c| !c.notes.is_empty())
                .map(|c| (t.id, c.id))
        })
        .expect("demo clip");
    let bus = TransactionBus::new(project, HistoryConfig::new(64).expect("history"), &registry)
        .expect("init bus");
    (bus, registry, track_id, clip_id)
}

struct ExprPanelHarnessApp {
    initial_theme: ThemeKind,
    viewport_width: f32,
    scale_factor: f32,
}

struct ExprPanelHarnessState {
    bus: TransactionBus,
    registry: DspNodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    selected_notes: BTreeSet<NoteId>,
    piano_state: PianoRollViewState,
    expr: PianoRollExprState,
    received_actions: Vec<PianoRollExprAction>,
}

impl Application for ExprPanelHarnessApp {
    type State = ExprPanelHarnessState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        let (bus, registry, track_id, clip_id) = demo_bus_and_first_clip();
        ExprPanelHarnessState {
            bus,
            registry,
            track_id,
            clip_id,
            selected_notes: BTreeSet::new(),
            piano_state: PianoRollViewState::default(),
            expr: PianoRollExprState::with_viewport(
                self.viewport_width,
                self.scale_factor,
                self.initial_theme,
            ),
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
            state.expr.theme = kind;
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        if let Some(action) = event.action::<PianoRollExprAction>(ctx) {
            state.received_actions.push(action.clone());
            let changed = state
                .expr
                .execute_action_on_bus(
                    &mut state.bus,
                    &state.registry,
                    state.track_id,
                    state.clip_id,
                    &state.selected_notes,
                    &action,
                )
                .expect("execute expression action");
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
        let nodes = collect_expression_nodes(
            &project,
            state.track_id,
            clip,
            state.expr.active_lane,
            &state.selected_notes,
            &state.expr.selected_points,
        );
        let selected_count = if state.expr.active_lane == ExpressionLaneKind::Velocity {
            state.selected_notes.len()
        } else {
            state.expr.selected_points.len()
        };
        let props = PianoRollExprViewProps {
            clip,
            nodes: &nodes,
            selected_count,
            can_undo: state.bus.can_undo(),
            can_redo: state.bus.can_redo(),
            view_state: &state.piano_state,
            playhead_tick: 480,
            time_sig_numerator: 4,
            canvas_size: Vec2::new((self.viewport_width - 16.0).max(240.0), 120.0),
        };
        let root_desc = RawNodeDesc::container()
            .width(Dim::px(self.viewport_width))
            .height(Dim::px(800.0))
            .gap(6.0);
        view.container(ui_key!("daw_m2_expr_test_root"), root_desc, |col| {
            build_piano_roll_expr_panel(&state.expr, &props, col);
        });
    }
}

#[test]
fn piano_roll_expr_lanes_draw_scale_ramp_reset_and_undo_redo() {
    let (mut bus, registry, track_id, clip_id) = demo_bus_and_first_clip();
    let mut selected_notes = BTreeSet::new();
    let mut expr = PianoRollExprState::default();

    let lane_nodes = |bus: &TransactionBus,
                      lane: ExpressionLaneKind,
                      selected_notes: &BTreeSet<NoteId>,
                      expr: &PianoRollExprState| {
        let snap = bus.snapshot();
        collect_expression_nodes(
            &snap,
            track_id,
            snap.tracks[&track_id].clips.get(&clip_id),
            lane,
            selected_notes,
            &expr.selected_points,
        )
    };

    for lane in [
        ExpressionLaneKind::ModWheel,
        ExpressionLaneKind::Expression,
        ExpressionLaneKind::PitchBend,
    ] {
        assert!(expr.apply_ui_action(&PianoRollExprAction::SelectLane(lane)));
        let v1 = if lane.is_bipolar() { 4096 } else { 80 };
        let v2 = if lane.is_bipolar() { -2048 } else { 110 };

        commit_draw_expression_point(&mut bus, &registry, track_id, clip_id, lane, 0, v1)
            .expect("draw 1");
        commit_draw_expression_point(&mut bus, &registry, track_id, clip_id, lane, 960, v2)
            .expect("draw 2");

        let nodes = lane_nodes(&bus, lane, &selected_notes, &expr);
        assert_eq!(nodes.len(), 2);
        assert!((nodes[0].value - v1).abs() <= 2);
        assert!((nodes[1].value - v2).abs() <= 2);

        let snap = bus.snapshot();
        let marquee = ExpressionMarquee {
            start_tick: 0,
            end_tick: 1200,
            min_norm: 0.0,
            max_norm: 1.0,
        };
        assert_eq!(
            expr.select_in_marquee(&snap, track_id, clip_id, &mut selected_notes, marquee),
            2
        );

        let run = |expr: &mut PianoRollExprState,
                   bus: &mut TransactionBus,
                   action: PianoRollExprAction| {
            expr.execute_action_on_bus(bus, &registry, track_id, clip_id, &selected_notes, &action)
                .expect("bus op")
        };

        assert!(run(
            &mut expr,
            &mut bus,
            PianoRollExprAction::ScaleSelectedValues(0.5)
        ));
        assert!(
            lane_nodes(&bus, lane, &selected_notes, &expr)[0]
                .value
                .abs()
                < v1.abs()
        );

        expr.ramp_draft = Some(ExpressionRampDraft {
            start_tick: 0,
            end_tick: 960,
            start_value: lane.min_value(),
            end_value: lane.max_value(),
        });
        assert!(run(
            &mut expr,
            &mut bus,
            PianoRollExprAction::ApplyLinearRamp
        ));
        let ramped = lane_nodes(&bus, lane, &selected_notes, &expr);
        assert_eq!(ramped[0].value, lane.min_value());
        assert_eq!(ramped[1].value, lane.max_value());

        assert!(run(
            &mut expr,
            &mut bus,
            PianoRollExprAction::ResetActiveLane
        ));
        assert!(lane_nodes(&bus, lane, &selected_notes, &expr).is_empty());

        assert!(run(&mut expr, &mut bus, PianoRollExprAction::Undo));
        assert_eq!(lane_nodes(&bus, lane, &selected_notes, &expr).len(), 2);

        assert!(run(&mut expr, &mut bus, PianoRollExprAction::Redo));
        assert!(lane_nodes(&bus, lane, &selected_notes, &expr).is_empty());
    }
}

#[test]
fn piano_roll_expr_scale_snap_legato_humanize_and_velocity_undo() {
    let (mut bus, registry, track_id, clip_id) = demo_bus_and_first_clip();
    let selected_notes = BTreeSet::new();
    let mut expr = PianoRollExprState::default();
    expr.scale.root_pitch_class = 0;
    expr.scale.kind = MusicalScaleKind::PentatonicMajor;

    let before = bus.snapshot().tracks[&track_id].clips[&clip_id]
        .notes
        .clone();

    for action in [
        PianoRollExprAction::ApplyScaleSnap,
        PianoRollExprAction::ApplyLegato,
    ] {
        let _ = expr
            .execute_action_on_bus(
                &mut bus,
                &registry,
                track_id,
                clip_id,
                &selected_notes,
                &action,
            )
            .expect("note transform");
    }
    for note in bus.snapshot().tracks[&track_id].clips[&clip_id]
        .notes
        .values()
    {
        assert!(
            expr.scale
                .kind
                .is_pitch_in_scale(expr.scale.root_pitch_class, note.pitch.get())
        );
    }

    expr.humanize.timing_strength_pct = 60;
    expr.humanize.velocity_strength_pct = 50;
    assert!(
        expr.execute_action_on_bus(
            &mut bus,
            &registry,
            track_id,
            clip_id,
            &selected_notes,
            &PianoRollExprAction::ApplyHumanize,
        )
        .expect("humanize")
    );

    while bus.can_undo() {
        let _ = bus.undo().expect("undo");
    }
    assert_eq!(
        bus.snapshot().tracks[&track_id].clips[&clip_id].notes,
        before
    );
}

#[test]
fn piano_roll_expr_dark_light_hidpi_render_and_interactive_clicks() {
    let mut runtime = AppRuntime::new(
        ExprPanelHarnessApp {
            initial_theme: ThemeKind::Dark,
            viewport_width: 1280.0,
            scale_factor: 1.5,
        },
        Vec2::new(1280.0, 800.0),
    );
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    assert!(runtime.state().expr.is_narrow_viewport());

    runtime.set_theme(ThemeKind::Light);
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);

    let click_keys = [
        KEY_EXPR_SCALE_HIGHLIGHT_BTN,
        KEY_EXPR_SCALE_SNAP_BTN,
        KEY_EXPR_SCALE_ROOT_NEXT_BTN,
        KEY_EXPR_SCALE_KIND_NEXT_BTN,
        KEY_EXPR_HUMANIZE_TIMING_INC_BTN,
        KEY_EXPR_HUMANIZE_VEL_INC_BTN,
        KEY_EXPR_SCALE_DOWN_BTN,
        KEY_EXPR_SCALE_UP_BTN,
        KEY_EXPR_RAMP_BTN,
        KEY_EXPR_APPLY_SCALE_BTN,
        KEY_EXPR_LEGATO_BTN,
        KEY_EXPR_HUMANIZE_APPLY_BTN,
        KEY_EXPR_RESET_LANE_BTN,
        KEY_EXPR_UNDO_BTN,
        KEY_EXPR_REDO_BTN,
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

    let state = runtime.state();
    assert!(!state.expr.scale.highlight_enabled);
    assert!(state.expr.scale.snap_enabled);
    assert_eq!(state.expr.scale.root_pitch_class, 1);
    assert_eq!(state.expr.scale.kind, MusicalScaleKind::NaturalMinor);
    assert_eq!(state.expr.humanize.timing_strength_pct, 40);
    assert_eq!(state.expr.humanize.velocity_strength_pct, 35);
    assert_eq!(state.received_actions.len(), click_keys.len());

    let piano_state = PianoRollViewState::default();
    let mut active_scale = state.expr.scale;
    active_scale.highlight_enabled = true;
    assert!(
        !build_scale_highlight_commands(&piano_state, active_scale, 56.0, 900.0, 360.0, true)
            .is_empty()
    );
    assert_ne!(
        expr_scale_highlight_color(true, true),
        expr_scale_highlight_color(false, true)
    );
    assert_ne!(
        expr_lane_accent_color(ExpressionLaneKind::PitchBend, true),
        expr_lane_accent_color(ExpressionLaneKind::PitchBend, false)
    );

    let curve_state = PianoRollExprState {
        active_lane: ExpressionLaneKind::PitchBend,
        active_tool: ExpressionEditTool::LinearRamp,
        ..PianoRollExprState::default()
    };
    let sample_nodes = collect_expression_nodes(
        &state.bus.snapshot(),
        state.track_id,
        state.bus.snapshot().tracks[&state.track_id]
            .clips
            .get(&state.clip_id),
        ExpressionLaneKind::Velocity,
        &state.selected_notes,
        &state.expr.selected_points,
    );
    let draw_cmds = build_expression_lane_draw_commands(
        &curve_state,
        &sample_nodes,
        &piano_state,
        480,
        0,
        4,
        960.0,
        112.0,
    );
    assert!(
        draw_cmds
            .iter()
            .any(|c| matches!(c, Draw2dCommand::Line { .. }))
    );
    assert!(
        hit_test_expression_node(
            &sample_nodes,
            &piano_state,
            960.0,
            112.0,
            Vec2::new(-50.0, 0.0),
            8.0
        )
        .is_none()
    );
    assert_eq!(
        y_to_lane_value(ExpressionLaneKind::ModWheel, 8.0, 112.0),
        127
    );
    assert_eq!(
        format_lane_value(ExpressionLaneKind::PitchBend, 1024),
        "+1024"
    );
    assert_eq!(format_scale_summary(0, MusicalScaleKind::Major), "C 大调");
    assert_eq!(format_strength_pct(150), "100%");
}

#[test]
fn piano_roll_expr_ui_copy_has_zero_internal_engineering_jargon() {
    let banned = "ADR,MCP,RPC,SHA-256,DSP,Epoch,Wave,Bridge,Issue,PR,DTO,PPQ,Vulkan,FFI,unbound-ui,Revision,TransactionBus,LockFree,PatchGraph,ViewBuilder";
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(banned.split(',').all(|term| !entry.contains(term)));
    }
}
