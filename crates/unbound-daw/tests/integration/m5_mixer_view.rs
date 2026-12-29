use std::collections::BTreeMap;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw::views::meters::{TrackMeterReading, WorkspaceTelemetry};
use unbound_daw::views::mixer::{
    ChannelGrTelemetry, FX_SLOT_ROW_HEIGHT_PX, FxDragState, FxInsertAction,
    KEY_MIXER_MODE_COMPACT_BTN, KEY_MIXER_MODE_EXPANDED_BTN, KEY_MIXER_SCROLL_LEFT_BTN,
    KEY_MIXER_SCROLL_RIGHT_BTN, KEY_MIXER_TOGGLE_DYNAMICS_BTN, KEY_MIXER_TOGGLE_FX_BTN,
    KEY_MIXER_TOGGLE_SENDS_BTN, MAX_EXPANDED_MIXER_FX_SLOTS, MAX_MIXER_FX_SLOTS, MixerViewMode,
    MixerViewState, MixerViewportMetrics, MixerWorkspaceAction, SendMatrixAction, UI_COPY_CATALOG,
    build_fx_drag_overlay_commands, build_gr_meter_draw_commands, build_mixer_workspace_view,
    build_send_level_bar_commands, build_wet_dry_knob_commands, collect_expanded_track_fx_slots,
    collect_track_fx_slots, collect_track_send_slots, compute_fx_drop_index, fx_slot_key,
    send_slot_key, track_strip_key,
};
use unbound_daw_core::id::{BusId, PatchNodeId, SendId, TrackId};
use unbound_daw_core::model::{
    BusKind, BusSend, BusTarget, GainDb, MixerBus, Pan, Project, SendTap,
};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchGraph, PatchNode,
};
use unbound_daw_dsp::{
    NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_REVERB,
    NODE_KIND_FX_SOFT_LIMITER, NODE_KIND_FX_STEREO_CHORUS, NODE_KIND_FX_STEREO_DELAY,
    NODE_KIND_FX_STEREO_IMAGER, NODE_KIND_FX_SVF_FILTER, NODE_KIND_OUTPUT, build_demo_project,
};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dCommand;

fn build_rich_mixer_project() -> (Project, TrackId, BusId, SendId) {
    let mut project = (*build_demo_project().expect("demo project")).clone();
    let mut alloc = project.id_allocator.clone();

    let bus_reverb = BusId::new(alloc.allocate_bus().expect("bus id").get());
    let bus_delay = BusId::new(alloc.allocate_bus().expect("bus id 2").get());
    for (bus_id, name) in [(bus_reverb, "大厅混响"), (bus_delay, "立体声延迟")] {
        let out_id = alloc.allocate_patch_node().expect("out node");
        project.buses.insert(
            bus_id,
            MixerBus {
                id: bus_id,
                name: NonEmptyString::new(name).expect("bus name"),
                kind: BusKind::Return,
                mute: false,
                solo: false,
                gain_db: GainDb::new(0.0).expect("gain"),
                pan: Pan::new(0.0).expect("pan"),
                output_target: BusTarget::Master,
                fx_chain: PatchGraph::new(PatchNode {
                    id: out_id,
                    kind: NodeKindId::new(NODE_KIND_OUTPUT).expect("out kind"),
                    bypass: false,
                    params: BTreeMap::new(),
                    extra_fields: BTreeMap::new(),
                }),
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let first_track_id = *project.tracks.keys().next().expect("first track");
    let send_id = SendId::new(alloc.allocate_send().expect("send id").get());
    let track = project.tracks.get_mut(&first_track_id).expect("track");
    track.output_target = BusTarget::Bus(bus_reverb);
    track.sends.insert(
        send_id,
        BusSend {
            id: send_id,
            target_bus: bus_reverb,
            gain_db: GainDb::new(-8.0).expect("send gain"),
            tap: SendTap::PostFader,
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );

    let fx_kinds = [
        NODE_KIND_FX_PARAMETRIC_EQ,
        NODE_KIND_FX_COMPRESSOR,
        NODE_KIND_FX_STEREO_DELAY,
        NODE_KIND_FX_REVERB,
        NODE_KIND_FX_SVF_FILTER,
        NODE_KIND_FX_SOFT_LIMITER,
        NODE_KIND_FX_STEREO_CHORUS,
        NODE_KIND_FX_STEREO_IMAGER,
    ];
    for (idx, kind) in fx_kinds.iter().enumerate() {
        let nid = alloc.allocate_patch_node().expect("fx node id");
        let mut params = BTreeMap::new();
        params.insert(
            ParamKey::new("mix").expect("mix key"),
            ParamValue::Float(FiniteF64::new(0.5 + (idx as f64) * 0.05).expect("mix val")),
        );
        track.patch.nodes.insert(
            nid,
            PatchNode {
                id: nid,
                kind: NodeKindId::new(*kind).expect("kind"),
                bypass: false,
                params,
                extra_fields: BTreeMap::new(),
            },
        );
    }
    project.id_allocator = alloc;
    let _ = bus_delay;
    (project, first_track_id, bus_reverb, send_id)
}

struct MixerHarnessApp {
    initial_theme: ThemeKind,
    viewport_width: f32,
    viewport_height: f32,
    scale_factor: f32,
}

struct MixerHarnessState {
    project: Project,
    telemetry: WorkspaceTelemetry,
    view_state: MixerViewState,
    received_actions: Vec<MixerWorkspaceAction>,
    primary_track_id: TrackId,
    primary_send_id: SendId,
}

impl MixerHarnessApp {
    fn new(theme: ThemeKind, width: f32, height: f32, scale_factor: f32) -> Self {
        Self {
            initial_theme: theme,
            viewport_width: width,
            viewport_height: height,
            scale_factor,
        }
    }
}

impl Application for MixerHarnessApp {
    type State = MixerHarnessState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        let (project, primary_track_id, _bus_id, primary_send_id) = build_rich_mixer_project();
        let mut telemetry = WorkspaceTelemetry::default();
        for &tid in project.tracks.keys() {
            telemetry.track_meters.push(TrackMeterReading {
                track_id: tid.get(),
                peak_l: 0.62,
                peak_r: 0.58,
                rms_l: 0.42,
                rms_r: 0.39,
                clipped: false,
            });
        }
        let mut view_state = MixerViewState {
            theme: self.initial_theme,
            ..MixerViewState::default()
        };
        view_state
            .gr_telemetry
            .set_channel(ChannelGrTelemetry::active(primary_track_id, -7.5, -11.0));
        MixerHarnessState {
            project,
            telemetry,
            view_state,
            received_actions: Vec::new(),
            primary_track_id,
            primary_send_id,
        }
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let AppEvent::Theme { kind } = event {
            state.view_state.theme = kind;
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        if let Some(action) = event.action::<MixerWorkspaceAction>(ctx) {
            state.received_actions.push(action.clone());
            let metrics = MixerViewportMetrics::from_viewport(
                self.viewport_width,
                self.viewport_height,
                self.scale_factor,
                state.view_state.mode,
            );
            let _ = state
                .view_state
                .apply_action(&action, &state.project, metrics);
            match action {
                MixerWorkspaceAction::ToggleTrackMute { track_id } => {
                    if let Some(track) = state.project.tracks.get_mut(&track_id) {
                        track.mute = !track.mute;
                    }
                }
                MixerWorkspaceAction::ToggleTrackSolo { track_id } => {
                    if let Some(track) = state.project.tracks.get_mut(&track_id) {
                        track.solo = !track.solo;
                    }
                }
                MixerWorkspaceAction::ToggleTrackRecordArm { track_id } => {
                    if let Some(track) = state.project.tracks.get_mut(&track_id) {
                        track.record_arm.armed = !track.record_arm.armed;
                    }
                }
                MixerWorkspaceAction::ResetTrackGainDb { track_id } => {
                    if let Some(track) = state.project.tracks.get_mut(&track_id) {
                        track.gain_db = GainDb::new(0.0).expect("0 db");
                    }
                }
                MixerWorkspaceAction::Send(SendMatrixAction::ToggleSendTap {
                    track_id,
                    send_id,
                    next_tap,
                }) => {
                    if let Some(track) = state.project.tracks.get_mut(&track_id)
                        && let Some(send) = track.sends.get_mut(&send_id)
                    {
                        send.tap = next_tap;
                    }
                }
                MixerWorkspaceAction::Send(SendMatrixAction::ToggleSendEnabled {
                    track_id,
                    send_id,
                }) => {
                    if let Some(track) = state.project.tracks.get_mut(&track_id)
                        && let Some(send) = track.sends.get_mut(&send_id)
                    {
                        send.enabled = !send.enabled;
                    }
                }
                MixerWorkspaceAction::Send(SendMatrixAction::SetSendGainDb {
                    track_id,
                    send_id,
                    gain_db,
                }) => {
                    if let Some(track) = state.project.tracks.get_mut(&track_id)
                        && let Some(send) = track.sends.get_mut(&send_id)
                        && let Ok(val) = GainDb::new(gain_db)
                    {
                        send.gain_db = val;
                    }
                }
                MixerWorkspaceAction::Fx(FxInsertAction::ToggleBypass { track_id, node_id }) => {
                    if let Some(track) = state.project.tracks.get_mut(&track_id)
                        && let Some(node) = track.patch.nodes.get_mut(&node_id)
                    {
                        node.bypass = !node.bypass;
                    }
                }
                _ => {}
            }
            return EventOutcome::new(DirtyFlags::PAINT | DirtyFlags::LAYOUT);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let metrics = MixerViewportMetrics::from_viewport(
            self.viewport_width,
            self.viewport_height,
            self.scale_factor,
            state.view_state.mode,
        );
        build_mixer_workspace_view(
            &state.project,
            &state.telemetry,
            0.72,
            0.68,
            None,
            &state.view_state,
            metrics,
            view,
        );
    }
}

#[test]
fn panoramic_mixer_renders_in_dark_light_and_narrow_hidpi_viewports() {
    let mut runtime = AppRuntime::new(
        MixerHarnessApp::new(ThemeKind::Dark, 1440.0, 900.0, 1.0),
        Vec2::new(1440.0, 900.0),
    );
    let dark_report = runtime.frame(1.0 / 60.0);
    assert!(dark_report.primitives > 0);

    runtime.set_theme(ThemeKind::Light);
    let light_report = runtime.frame(1.0 / 60.0);
    assert!(light_report.primitives > 0);

    let mut narrow_runtime = AppRuntime::new(
        MixerHarnessApp::new(ThemeKind::Dark, 960.0, 620.0, 1.5),
        Vec2::new(960.0, 620.0),
    );
    let narrow_report = narrow_runtime.frame(1.0 / 60.0);
    assert!(narrow_report.primitives > 0);
}

#[test]
fn panoramic_mixer_mode_sections_sends_fx_reorder_and_controls_work() {
    let mut runtime = AppRuntime::new(
        MixerHarnessApp::new(ThemeKind::Dark, 1440.0, 900.0, 1.0),
        Vec2::new(1440.0, 900.0),
    );
    let _ = runtime.frame(1.0 / 60.0);

    let track_id = runtime.state().primary_track_id;
    let send_id = runtime.state().primary_send_id;

    let initial_slots = collect_expanded_track_fx_slots(
        &runtime.state().project.tracks[&track_id],
        None,
        &runtime.state().view_state.fx_wet_dry_overrides,
    );
    assert_eq!(initial_slots.len(), MAX_EXPANDED_MIXER_FX_SLOTS);
    assert_eq!(
        collect_track_fx_slots(&runtime.state().project.tracks[&track_id]).len(),
        MAX_MIXER_FX_SLOTS
    );
    let first_fx_id = initial_slots[0].node_id;
    let second_fx_id = initial_slots[1].node_id;

    let keys = [
        send_slot_key("daw_mix_send_tap", track_id, send_id),
        send_slot_key("daw_mix_send_inc", track_id, send_id),
        fx_slot_key("daw_mix_exp_fx_dn", track_id, first_fx_id),
        fx_slot_key("daw_mix_exp_fx_wet_dec", track_id, first_fx_id),
        fx_slot_key("daw_mix_exp_fx_byp", track_id, second_fx_id),
        track_strip_key("daw_mix_exp_mute", track_id),
        track_strip_key("daw_mix_exp_solo", track_id),
        track_strip_key("daw_mix_exp_rec", track_id),
        KEY_MIXER_TOGGLE_SENDS_BTN,
        KEY_MIXER_TOGGLE_DYNAMICS_BTN,
        KEY_MIXER_TOGGLE_FX_BTN,
        KEY_MIXER_MODE_COMPACT_BTN,
        KEY_MIXER_MODE_EXPANDED_BTN,
        KEY_MIXER_SCROLL_RIGHT_BTN,
        KEY_MIXER_SCROLL_LEFT_BTN,
    ];
    for key in keys {
        runtime.dispatch(AppEvent::Click {
            node: key,
            pos: Vec2::ZERO,
            count: 1,
        });
        let _ = runtime.frame(1.0 / 60.0);
    }

    let state = runtime.state();
    let track = &state.project.tracks[&track_id];
    assert!(track.mute);
    assert!(track.solo);
    assert!(track.record_arm.armed);
    assert_eq!(track.sends[&send_id].tap, SendTap::PreFader);
    assert_eq!(track.sends[&send_id].gain_db.get(), -7.0);
    assert!(track.patch.nodes[&second_fx_id].bypass);
    assert_eq!(state.view_state.mode, MixerViewMode::Expanded);
    assert!(!state.view_state.sections.fx_inserts);
    assert!(!state.view_state.sections.send_matrix);
    assert!(!state.view_state.sections.dynamics_routing);

    let reordered = collect_expanded_track_fx_slots(
        track,
        state
            .view_state
            .fx_slot_orders
            .get(&track_id)
            .map(Vec::as_slice),
        &state.view_state.fx_wet_dry_overrides,
    );
    assert_eq!(reordered[0].node_id, second_fx_id);
    assert_eq!(reordered[1].node_id, first_fx_id);
    assert!(
        state
            .view_state
            .fx_wet_dry_overrides
            .contains_key(&first_fx_id)
    );

    let send_slots = collect_track_send_slots(&state.project, track);
    assert_eq!(send_slots.len(), 1);
    assert_eq!(send_slots[0].target_bus_name, "大厅混响");
}

#[test]
fn fx_drag_overlay_wet_dry_knob_send_bar_and_gr_meter_draw_commands_are_valid() {
    let drag = FxDragState {
        track_id: TrackId::new(1),
        source_index: 0,
        node_id: PatchNodeId::new(42),
        hover_index: 3,
        pointer_y: 84.0,
    };
    assert_eq!(
        compute_fx_drop_index(84.0, 0.0, FX_SLOT_ROW_HEIGHT_PX, 8),
        3
    );

    let overlay_cmds = build_fx_drag_overlay_commands(8, &drag, "压缩", 148.0, 28.0, true);
    assert!(overlay_cmds.len() >= 3);
    assert!(
        overlay_cmds
            .iter()
            .any(|c| matches!(c, Draw2dCommand::Line { .. }))
    );

    let knob_cmds = build_wet_dry_knob_commands(0.65, false, 18.0, true);
    assert!(knob_cmds.len() >= 3);

    let send_pre_cmds =
        build_send_level_bar_commands(-6.0, true, SendTap::PreFader, 144.0, 10.0, true);
    let send_post_cmds =
        build_send_level_bar_commands(-6.0, true, SendTap::PostFader, 144.0, 10.0, false);
    assert_eq!(send_pre_cmds.len(), 3);
    assert_eq!(send_post_cmds.len(), 3);

    let gr_idle = ChannelGrTelemetry::idle(TrackId::new(1));
    let gr_active = ChannelGrTelemetry::active(TrackId::new(1), -14.0, -18.5);
    let idle_cmds = build_gr_meter_draw_commands(&gr_idle, 44.0, 48.0, true);
    let active_cmds = build_gr_meter_draw_commands(&gr_active, 44.0, 48.0, true);
    assert!(active_cmds.len() > idle_cmds.len());
}

#[test]
fn mixer_ui_copy_has_zero_internal_engineering_jargon() {
    let banned_terms = [
        "ADR",
        "Issue",
        "PR",
        "unbound-ui",
        "unbound-webview",
        "Vulkan",
        "FFI",
        "MCP",
        "Consolidator",
        "PatchGraph",
        "BpmMilli",
        "SampleFrame",
        "PPQ",
        "EngineSnapshot",
        "ViewBuilder",
        "OffscreenTestHarness",
        "Lavapipe",
        "WinVDD",
        "DSP",
        "RPC",
        "DTO",
    ];
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        for term in banned_terms {
            assert!(
                !entry.contains(term),
                "forbidden engineering term '{term}' found in mixer ui copy '{entry}'"
            );
        }
    }
}
