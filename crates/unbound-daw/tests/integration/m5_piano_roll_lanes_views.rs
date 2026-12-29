use std::collections::BTreeSet;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc,
    ViewBuilder, ui_key,
};
use unbound_daw::views::piano_roll_lanes::*;
use unbound_daw::views::viewmodel::PianoRollViewState;
use unbound_daw_core::bus::{HistoryConfig, TransactionBus};
use unbound_daw_core::id::{AutomationPointId, ClipId, NoteId, TrackId};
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
                .find(|c| c.notes.len() >= 2)
                .map(|c| (t.id, c.id))
        })
        .expect("demo clip");
    let bus = TransactionBus::new(project, HistoryConfig::new(64).expect("history"), &registry)
        .expect("init bus");
    (bus, registry, track_id, clip_id)
}

struct LanesPanelHarnessApp {
    initial_theme: ThemeKind,
    viewport_width: f32,
    scale_factor: f32,
    start_in_stack: bool,
}

struct LanesPanelHarnessState {
    bus: TransactionBus,
    registry: DspNodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    selected_notes: BTreeSet<NoteId>,
    piano_state: PianoRollViewState,
    lanes: MultiChannelExprState,
    received_actions: Vec<MultiChannelExprAction>,
}

impl Application for LanesPanelHarnessApp {
    type State = LanesPanelHarnessState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        let (bus, registry, track_id, clip_id) = demo_bus_and_first_clip();
        let mut lanes = MultiChannelExprState::with_viewport(
            self.viewport_width,
            self.scale_factor,
            self.initial_theme,
        );
        if self.start_in_stack {
            lanes.display_mode = LaneDisplayMode::MultiStack;
            lanes.slot_mut(ExprLaneKind::ModWheelCc1).visible_in_stack = true;
            lanes.slot_mut(ExprLaneKind::SustainCc64).visible_in_stack = true;
        }
        LanesPanelHarnessState {
            bus,
            registry,
            track_id,
            clip_id,
            selected_notes: BTreeSet::new(),
            piano_state: PianoRollViewState::default(),
            lanes,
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
            state.lanes.theme = kind;
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        if let Some(action) = event.action::<MultiChannelExprAction>(ctx) {
            state.received_actions.push(action.clone());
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
        let props = MultiChannelExprViewProps {
            project: &project,
            track_id: Some(state.track_id),
            clip,
            selected_notes: &state.selected_notes,
            can_undo: state.bus.can_undo(),
            can_redo: state.bus.can_redo(),
            view_state: &state.piano_state,
            playhead_tick: 480,
            time_sig_numerator: 4,
            panel_width: (self.viewport_width - 16.0).max(320.0),
        };
        let root_desc = RawNodeDesc::container()
            .width(Dim::px(self.viewport_width))
            .height(Dim::px(900.0))
            .gap(6.0);
        view.container(ui_key!("daw_m5_lanes_test_root"), root_desc, |col| {
            build_multi_channel_expr_panel(&state.lanes, &props, col);
        });
    }
}

#[test]
fn velocity_ramp_batch_draw_ghost_preview_scale_reset_and_undo_redo() {
    let (mut bus, registry, track_id, clip_id) = demo_bus_and_first_clip();
    let selected_notes = BTreeSet::new();
    let mut state = MultiChannelExprState::default();

    let original_notes = bus.snapshot().tracks[&track_id].clips[&clip_id]
        .notes
        .clone();
    let clip_dur = bus.snapshot().tracks[&track_id].clips[&clip_id]
        .duration
        .get();

    state.apply_ui_action(&MultiChannelExprAction::SelectTool(LaneEditTool::Ramp));
    state.apply_ui_action(&MultiChannelExprAction::SelectRampCurve(
        RampCurveShape::ConvexCrescendo,
    ));
    state.begin_velocity_ramp(0, 32);
    state.update_velocity_ramp(clip_dur, 124);

    let snap_before = bus.snapshot();
    let stems = collect_velocity_stems(
        snap_before.tracks[&track_id].clips.get(&clip_id),
        &selected_notes,
        None,
        state.ramp_draft.as_ref(),
    );
    assert!(!stems.is_empty());
    assert!(stems.iter().all(|s| s.ghost_velocity.is_some()));

    let cmds = build_velocity_lane_draw_commands(
        &stems,
        &PianoRollViewState::default(),
        state.ramp_draft.as_ref(),
        Some(MarqueeSelectionRect {
            lane: ExprLaneKind::Velocity,
            start_tick: 0,
            end_tick: 960,
            min_norm: 0.2,
            max_norm: 0.8,
        }),
        480,
        0,
        4,
        960.0,
        120.0,
        true,
        512,
    );
    assert!(
        cmds.iter()
            .any(|c| matches!(c, Draw2dCommand::Polyline { .. }))
    );

    assert!(
        state
            .execute_action_on_bus(
                &mut bus,
                &registry,
                track_id,
                clip_id,
                &selected_notes,
                &MultiChannelExprAction::ApplyVelocityRamp,
            )
            .expect("apply ramp")
    );
    assert!(state.ramp_draft.is_none());

    let after_ramp = bus.snapshot().tracks[&track_id].clips[&clip_id]
        .notes
        .clone();
    assert_ne!(after_ramp, original_notes);

    let _ = commit_velocity_draw(&mut bus, &registry, track_id, clip_id, 0, 118)
        .expect("single draw");
    let _ = state
        .execute_action_on_bus(
            &mut bus,
            &registry,
            track_id,
            clip_id,
            &selected_notes,
            &MultiChannelExprAction::ScaleSelectedValues(0.85),
        )
        .expect("scale velocity");
    let _ = state
        .execute_action_on_bus(
            &mut bus,
            &registry,
            track_id,
            clip_id,
            &selected_notes,
            &MultiChannelExprAction::ResetActiveLane,
        )
        .expect("reset velocity");
    for note in bus.snapshot().tracks[&track_id].clips[&clip_id]
        .notes
        .values()
    {
        assert_eq!(note.velocity.get(), LANE_VELOCITY_DEFAULT as u8);
    }

    while bus.can_undo() {
        assert!(
            state
                .execute_action_on_bus(
                    &mut bus,
                    &registry,
                    track_id,
                    clip_id,
                    &selected_notes,
                    &MultiChannelExprAction::Undo,
                )
                .expect("undo")
        );
    }
    assert_eq!(
        bus.snapshot().tracks[&track_id].clips[&clip_id].notes,
        original_notes
    );

    assert!(
        state
            .execute_action_on_bus(
                &mut bus,
                &registry,
                track_id,
                clip_id,
                &selected_notes,
                &MultiChannelExprAction::Redo,
            )
            .expect("redo")
    );
    assert_eq!(
        bus.snapshot().tracks[&track_id].clips[&clip_id].notes,
        after_ramp
    );
}

#[test]
fn cc_curves_pitch_bend_mod_wheel_sustain_freehand_tension_erase_and_reset_zero() {
    let (mut bus, registry, track_id, clip_id) = demo_bus_and_first_clip();
    let selected_notes = BTreeSet::new();
    let mut state = MultiChannelExprState::default();

    assert!(
        commit_cc_point_upsert(
            &mut bus,
            &registry,
            track_id,
            clip_id,
            ExprLaneKind::PitchBend,
            0,
            4096,
            0.0,
        )
        .expect("pb pt1")
        .is_some()
    );
    assert!(
        commit_cc_point_upsert(
            &mut bus,
            &registry,
            track_id,
            clip_id,
            ExprLaneKind::PitchBend,
            960,
            -3072,
            0.0,
        )
        .expect("pb pt2")
        .is_some()
    );

    let snap = bus.snapshot();
    let pb_pts = collect_cc_points(
        &snap,
        track_id,
        snap.tracks[&track_id].clips.get(&clip_id),
        ExprLaneKind::PitchBend,
        &BTreeSet::new(),
        None,
    );
    assert_eq!(pb_pts.len(), 2);
    assert!((pb_pts[0].value - 4096).abs() <= 2);
    assert!((pb_pts[1].value + 3072).abs() <= 2);

    let first_id = AutomationPointId::new(pb_pts[0].id_raw);
    assert!(
        commit_cc_segment_tension(
            &mut bus,
            &registry,
            track_id,
            clip_id,
            ExprLaneKind::PitchBend,
            first_id,
            0.65,
        )
        .expect("tension")
        .is_some()
    );

    let snap_t = bus.snapshot();
    let pb_t = collect_cc_points(
        &snap_t,
        track_id,
        snap_t.tracks[&track_id].clips.get(&clip_id),
        ExprLaneKind::PitchBend,
        &BTreeSet::new(),
        None,
    );
    assert!((pb_t[0].tension - 0.65).abs() < 1e-3);

    assert!(
        state
            .execute_action_on_bus(
                &mut bus,
                &registry,
                track_id,
                clip_id,
                &selected_notes,
                &MultiChannelExprAction::ResetPitchBendToZero,
            )
            .expect("pb reset zero")
    );
    let snap_zero = bus.snapshot();
    let pb_zero = collect_cc_points(
        &snap_zero,
        track_id,
        snap_zero.tracks[&track_id].clips.get(&clip_id),
        ExprLaneKind::PitchBend,
        &BTreeSet::new(),
        None,
    );
    assert!(pb_zero.iter().all(|p| p.value == LANE_PITCH_BEND_CENTER));

    let mut raw_stroke = Vec::new();
    for i in 0..=30_u64 {
        raw_stroke.push((i * 32, ((i * 4).min(127)) as i32));
    }
    assert!(
        commit_cc_freehand_stroke(
            &mut bus,
            &registry,
            track_id,
            clip_id,
            ExprLaneKind::ModWheelCc1,
            &raw_stroke,
            24.0,
            2.5,
        )
        .expect("mod freehand")
        .is_some()
    );
    let snap_mod = bus.snapshot();
    let mod_pts = collect_cc_points(
        &snap_mod,
        track_id,
        snap_mod.tracks[&track_id].clips.get(&clip_id),
        ExprLaneKind::ModWheelCc1,
        &BTreeSet::new(),
        None,
    );
    assert!(mod_pts.len() >= 2 && mod_pts.len() <= 8);

    assert!(
        commit_cc_erase_in_range(
            &mut bus,
            &registry,
            track_id,
            clip_id,
            ExprLaneKind::ModWheelCc1,
            0,
            2000,
        )
        .expect("mod erase")
        .is_some()
    );
    let snap_mod_empty = bus.snapshot();
    assert!(
        collect_cc_points(
            &snap_mod_empty,
            track_id,
            snap_mod_empty.tracks[&track_id].clips.get(&clip_id),
            ExprLaneKind::ModWheelCc1,
            &BTreeSet::new(),
            None,
        )
        .is_empty()
    );

    assert!(
        commit_cc_point_upsert(
            &mut bus,
            &registry,
            track_id,
            clip_id,
            ExprLaneKind::SustainCc64,
            0,
            127,
            0.0,
        )
        .expect("sus on")
        .is_some()
    );
    assert!(
        commit_cc_point_upsert(
            &mut bus,
            &registry,
            track_id,
            clip_id,
            ExprLaneKind::SustainCc64,
            960,
            0,
            0.0,
        )
        .expect("sus off")
        .is_some()
    );
    let snap_sus = bus.snapshot();
    let sus_pts = collect_cc_points(
        &snap_sus,
        track_id,
        snap_sus.tracks[&track_id].clips.get(&clip_id),
        ExprLaneKind::SustainCc64,
        &BTreeSet::new(),
        None,
    );
    assert_eq!(sus_pts.len(), 2);
    let sus_cmds = build_cc_lane_draw_commands(
        ExprLaneKind::SustainCc64,
        &sus_pts,
        &PianoRollViewState::default(),
        false,
        2.0,
        None,
        None,
        480,
        0,
        4,
        960.0,
        108.0,
        true,
        512,
    );
    assert!(
        sus_cmds
            .iter()
            .any(|c| matches!(c, Draw2dCommand::Polyline { .. }))
    );
}

#[test]
fn multi_channel_lanes_dark_light_hidpi_render_and_interactive_clicks() {
    let mut runtime = AppRuntime::new(
        LanesPanelHarnessApp {
            initial_theme: ThemeKind::Dark,
            viewport_width: 1440.0,
            scale_factor: 1.0,
            start_in_stack: true,
        },
        Vec2::new(1440.0, 900.0),
    );
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    assert_eq!(runtime.state().lanes.visible_lanes().len(), 4);

    runtime.set_theme(ThemeKind::Light);
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);

    let click_keys = [
        lane_resize_inc_key(ExprLaneKind::Velocity),
        lane_resize_dec_key(ExprLaneKind::Velocity),
        KEY_LANES_SUSTAIN_MODE_BTN,
        lane_collapse_key(ExprLaneKind::ModWheelCc1),
        lane_maximize_key(ExprLaneKind::PitchBend),
        lane_maximize_key(ExprLaneKind::PitchBend),
        KEY_LANES_SCALE_DOWN_BTN,
        KEY_LANES_SCALE_UP_BTN,
        KEY_LANES_RESET_BTN,
        KEY_LANES_UNDO_BTN,
        KEY_LANES_REDO_BTN,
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

    assert!(runtime.state().lanes.slot(ExprLaneKind::SustainCc64).sustain_smooth_curve);
    assert_eq!(runtime.state().received_actions.len(), click_keys.len());

    let mut narrow_runtime = AppRuntime::new(
        LanesPanelHarnessApp {
            initial_theme: ThemeKind::Dark,
            viewport_width: 1280.0,
            scale_factor: 1.5,
            start_in_stack: false,
        },
        Vec2::new(1280.0, 800.0),
    );
    assert!(narrow_runtime.frame(1.0 / 60.0).primitives > 0);
    assert!(narrow_runtime.state().lanes.is_narrow_viewport());
}

#[test]
fn piano_roll_lanes_ui_copy_has_zero_internal_engineering_jargon() {
    let banned = "ADR,MCP,RPC,SHA-256,DSP,Epoch,Wave,Bridge,Issue,PR,DTO,PPQ,Vulkan,FFI,unbound-ui,Revision,TransactionBus,LockFree,PatchGraph,ViewBuilder";
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(banned.split(',').all(|term| !entry.contains(term)));
    }
}
