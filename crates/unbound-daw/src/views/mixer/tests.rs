use std::collections::BTreeMap;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc,
    ViewBuilder, ui_key,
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
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::meters::{TrackMeterReading, WorkspaceTelemetry};
use crate::views::mixer::{
    ChannelGrTelemetry, FX_KNOB_SIZE_PX, FX_SLOT_ROW_GAP_PX, FX_SLOT_ROW_HEIGHT_PX,
    GR_METER_MAX_DB, GR_METER_MIN_DB, MAX_MIXER_FX_SLOTS, MIXER_PANORAMA_MAX_FADER_HEIGHT_PX,
    MIXER_PANORAMA_MIN_FADER_HEIGHT_PX, MIXER_PANORAMA_STRIP_WIDTH_PX, MIXER_STRIP_WIDTH_PX,
    MixerLayoutMode, MixerPanoramaAction, MixerPanoramaProps, MixerSectionKind,
    MixerSectionVisibility, MixerViewState, SEND_BAR_HEIGHT_PX, SEND_BAR_WIDTH_PX,
    apply_fx_reorder, available_send_target_buses, begin_fx_drag,
    build_fx_drag_overlay_draw_commands, build_gr_meter_draw_commands, build_mixer_panorama_panel,
    build_panorama_strip_canvas_draw_commands, build_send_level_bar_draw_commands,
    build_standalone_gr_meter_draw_commands, build_wet_dry_knob_draw_commands,
    collect_track_fx_details, collect_track_send_slots, compute_fx_drop_index,
    compute_fx_drop_line_y, compute_mixer_strip_geometry, copy, detect_track_compressor_state,
    fader_db_to_y, fader_y_to_db, finish_fx_drag, format_gr_peak_readout, format_gr_readout,
    gr_db_to_norm, keyboard_move_fx_slot, next_send_tap, resolve_fx_reorder_target,
    resolve_track_gr_telemetry, resolve_track_route_label, step_wet_dry_ratio, update_fx_drag,
    wet_dry_drag_delta_to_ratio, wet_dry_ratio_to_percent,
};
use crate::views::studio_theme::ssot::{DawThemeId, tokens_for};

fn build_rich_mixer_project() -> (Project, TrackId, BusId, BusId) {
    let mut project = (*build_demo_project().expect("demo project")).clone();
    project.buses.clear();
    let track_id = *project.tracks.keys().next().expect("first track");
    let bus_reverb = BusId::new(901);
    let bus_delay = BusId::new(902);
    let bus_parallel = BusId::new(903);

    for (bus_id, name) in [
        (bus_reverb, "大厅混响"),
        (bus_delay, "立体声延迟"),
        (bus_parallel, "并联压缩总线"),
    ] {
        let out_node = PatchNode {
            id: PatchNodeId::new(bus_id.get() * 10),
            kind: NodeKindId::new(NODE_KIND_OUTPUT).expect("output kind"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        };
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
                fx_chain: PatchGraph::new(out_node),
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let track = project.tracks.get_mut(&track_id).expect("track mut");
    track.sends.clear();
    track.sends.insert(
        SendId::new(501),
        BusSend {
            id: SendId::new(501),
            target_bus: bus_reverb,
            gain_db: GainDb::new(-8.5).expect("send gain"),
            tap: SendTap::PostFader,
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );
    track.sends.insert(
        SendId::new(502),
        BusSend {
            id: SendId::new(502),
            target_bus: bus_delay,
            gain_db: GainDb::new(-14.0).expect("send gain"),
            tap: SendTap::PreFader,
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );

    let fx_kinds = [
        (NODE_KIND_FX_PARAMETRIC_EQ, 1.0_f64, false),
        (NODE_KIND_FX_COMPRESSOR, 0.75_f64, false),
        (NODE_KIND_FX_STEREO_DELAY, 0.40_f64, false),
        (NODE_KIND_FX_REVERB, 0.30_f64, true),
        (NODE_KIND_FX_SVF_FILTER, 0.85_f64, false),
        (NODE_KIND_FX_SOFT_LIMITER, 1.0_f64, false),
        (NODE_KIND_FX_STEREO_CHORUS, 0.55_f64, false),
        (NODE_KIND_FX_STEREO_IMAGER, 0.65_f64, false),
    ];
    for (idx, (kind, mix, bypass)) in fx_kinds.into_iter().enumerate() {
        let node_id = PatchNodeId::new(7000 + idx as u64);
        let mut params = BTreeMap::new();
        params.insert(
            ParamKey::new("dry_wet").expect("param key"),
            ParamValue::Float(FiniteF64::new(mix).expect("finite")),
        );
        track.patch.nodes.insert(
            node_id,
            PatchNode {
                id: node_id,
                kind: NodeKindId::new(kind).expect("kind"),
                bypass,
                params,
                extra_fields: BTreeMap::new(),
            },
        );
    }

    (project, track_id, bus_reverb, bus_parallel)
}

#[test]
fn strip_geometry_compact_and_panorama_fold_bounds() {
    let compact = compute_mixer_strip_geometry(
        MixerLayoutMode::Compact,
        MixerSectionVisibility::compact_default(),
        2,
        1,
        520.0,
    );
    assert_eq!(compact.strip_width_px, MIXER_STRIP_WIDTH_PX);
    assert_eq!(compact.fader_height_px, 72.0);
    assert!(!compact.show_gr_bar_in_canvas);

    let pano_all = compute_mixer_strip_geometry(
        MixerLayoutMode::Panorama,
        MixerSectionVisibility::default(),
        8,
        4,
        680.0,
    );
    assert_eq!(pano_all.strip_width_px, MIXER_PANORAMA_STRIP_WIDTH_PX);
    assert!(pano_all.fader_height_px >= MIXER_PANORAMA_MIN_FADER_HEIGHT_PX);
    assert!(pano_all.fader_height_px <= MIXER_PANORAMA_MAX_FADER_HEIGHT_PX);
    assert!(pano_all.show_gr_bar_in_canvas);

    let pano_folded = compute_mixer_strip_geometry(
        MixerLayoutMode::Panorama,
        MixerSectionVisibility {
            show_fx_inserts: false,
            show_send_matrix: false,
            show_dynamics_routing: false,
        },
        8,
        4,
        680.0,
    );
    assert!(pano_folded.fader_height_px > pano_all.fader_height_px);
    assert_eq!(
        pano_folded.fader_height_px,
        MIXER_PANORAMA_MAX_FADER_HEIGHT_PX
    );
}

#[test]
fn fader_y_and_wet_dry_math_roundtrip() {
    for db in [-60.0, -24.0, -12.0, -6.0, 0.0, 3.0, 6.0] {
        let y = fader_db_to_y(db, 10.0, 200.0);
        let back = fader_y_to_db(y, 10.0, 200.0);
        assert!((back - db).abs() < 0.05);
    }

    assert_eq!(wet_dry_ratio_to_percent(0.0), 0);
    assert_eq!(wet_dry_ratio_to_percent(0.354), 35);
    assert_eq!(wet_dry_ratio_to_percent(1.0), 100);
    assert_eq!(wet_dry_ratio_to_percent(f32::NAN), 100);

    assert!((step_wet_dry_ratio(0.5, 1.0, false) - 0.55).abs() < 1e-5);
    assert!((step_wet_dry_ratio(0.5, 1.0, true) - 0.51).abs() < 1e-5);
    assert_eq!(step_wet_dry_ratio(0.98, 2.0, false), 1.0);
    assert_eq!(step_wet_dry_ratio(0.02, -2.0, false), 0.0);

    let dragged_up = wet_dry_drag_delta_to_ratio(0.4, -60.0, 120.0, false);
    assert!((dragged_up - 0.9).abs() < 1e-5);
    let dragged_fine = wet_dry_drag_delta_to_ratio(0.4, -60.0, 120.0, true);
    assert!((dragged_fine - 0.525).abs() < 1e-5);
}

#[test]
fn send_matrix_collect_available_and_draw_commands() {
    let (project, track_id, _bus_reverb, bus_parallel) = build_rich_mixer_project();
    let track = &project.tracks[&track_id];

    let sends = collect_track_send_slots(track, &project.buses);
    assert_eq!(sends.len(), 2);
    assert_eq!(sends[0].target_bus_name, "大厅混响");
    assert_eq!(sends[0].tap, SendTap::PostFader);
    assert_eq!(sends[1].target_bus_name, "立体声延迟");
    assert_eq!(sends[1].tap, SendTap::PreFader);
    assert_eq!(next_send_tap(SendTap::PreFader), SendTap::PostFader);
    assert_eq!(next_send_tap(SendTap::PostFader), SendTap::PreFader);

    let available = available_send_target_buses(track, &project.buses);
    assert_eq!(available.len(), 1);
    assert_eq!(available[0].0, bus_parallel);
    assert_eq!(available[0].1, "并联压缩总线");

    assert_eq!(
        resolve_track_route_label(track, &project.buses),
        "去向 主输出"
    );

    let pre_cmds = build_send_level_bar_draw_commands(
        -6.0,
        true,
        SendTap::PreFader,
        SEND_BAR_WIDTH_PX,
        SEND_BAR_HEIGHT_PX,
        true,
    );
    let post_cmds = build_send_level_bar_draw_commands(
        -6.0,
        true,
        SendTap::PostFader,
        SEND_BAR_WIDTH_PX,
        SEND_BAR_HEIGHT_PX,
        false,
    );
    assert!(pre_cmds.len() >= 4);
    assert!(post_cmds.len() >= 4);
}

#[test]
fn fx_drag_drop_target_reorder_and_keyboard_fallback() {
    let (project, track_id, _, _) = build_rich_mixer_project();
    let track = &project.tracks[&track_id];
    let slots = collect_track_fx_details(track);
    assert_eq!(slots.len(), MAX_MIXER_FX_SLOTS);
    assert_eq!(slots.len(), 8);

    let top = 10.0;
    let pitch = FX_SLOT_ROW_HEIGHT_PX + FX_SLOT_ROW_GAP_PX;
    assert_eq!(
        compute_fx_drop_index(top - 5.0, top, FX_SLOT_ROW_HEIGHT_PX, FX_SLOT_ROW_GAP_PX, 8),
        0
    );
    assert_eq!(
        compute_fx_drop_index(
            top + pitch * 3.1,
            top,
            FX_SLOT_ROW_HEIGHT_PX,
            FX_SLOT_ROW_GAP_PX,
            8
        ),
        3
    );
    assert_eq!(
        compute_fx_drop_index(
            top + pitch * 20.0,
            top,
            FX_SLOT_ROW_HEIGHT_PX,
            FX_SLOT_ROW_GAP_PX,
            8
        ),
        8
    );
    assert_eq!(
        compute_fx_drop_line_y(0, top, FX_SLOT_ROW_HEIGHT_PX, FX_SLOT_ROW_GAP_PX),
        top
    );
    assert!(
        compute_fx_drop_line_y(2, top, FX_SLOT_ROW_HEIGHT_PX, FX_SLOT_ROW_GAP_PX) > top + pitch
    );

    assert_eq!(resolve_fx_reorder_target(2, 2, 8), None);
    assert_eq!(resolve_fx_reorder_target(2, 3, 8), None);
    assert_eq!(resolve_fx_reorder_target(2, 0, 8), Some(0));
    assert_eq!(resolve_fx_reorder_target(2, 6, 8), Some(5));

    let mut drag = begin_fx_drag(track_id, &slots, 1, top + pitch).expect("begin drag");
    update_fx_drag(
        &mut drag,
        top + pitch * 5.2,
        top,
        FX_SLOT_ROW_HEIGHT_PX,
        FX_SLOT_ROW_GAP_PX,
        slots.len(),
    );
    let overlay_cmds = build_fx_drag_overlay_draw_commands(
        &drag,
        Rect::new(0.0, top, 152.0, pitch * 8.0),
        FX_SLOT_ROW_HEIGHT_PX,
        FX_SLOT_ROW_GAP_PX,
        true,
    );
    assert!(overlay_cmds.len() >= 5);

    let evt = finish_fx_drag(drag, slots.len()).expect("reorder event");
    assert_eq!(evt.from_index, 1);
    assert_eq!(evt.to_index, 4);

    let mut ids: Vec<PatchNodeId> = slots.iter().map(|s| s.node_id).collect();
    let moved_id = ids[1];
    assert!(apply_fx_reorder(&mut ids, evt.from_index, evt.to_index));
    assert_eq!(ids[4], moved_id);

    assert!(keyboard_move_fx_slot(track_id, &slots, 0, -1).is_none());
    assert!(keyboard_move_fx_slot(track_id, &slots, 7, 1).is_none());
    let kb_down = keyboard_move_fx_slot(track_id, &slots, 0, 1).expect("kb down");
    assert_eq!(kb_down.from_index, 0);
    assert_eq!(kb_down.to_index, 1);

    let knob_active = build_wet_dry_knob_draw_commands(0.65, false, FX_KNOB_SIZE_PX, true);
    let knob_bypassed = build_wet_dry_knob_draw_commands(0.0, true, 32.0, false);
    assert!(knob_active.len() >= 4);
    assert!(knob_bypassed.len() >= 3);
}

#[test]
fn gr_meter_range_peak_hold_and_silent_states() {
    assert_eq!(gr_db_to_norm(GR_METER_MAX_DB), 0.0);
    assert!((gr_db_to_norm(-12.0) - 0.5).abs() < 1e-5);
    assert_eq!(gr_db_to_norm(GR_METER_MIN_DB), 1.0);
    assert_eq!(gr_db_to_norm(-40.0), 1.0);
    assert_eq!(gr_db_to_norm(3.0), 0.0);

    let mut gr = ChannelGrTelemetry::from_sample(-4.0, true, false);
    assert!(gr.is_active());
    assert_eq!(format_gr_readout(gr), "-4.0 dB");
    gr.update_peak_hold(-14.5, 0.5);
    assert_eq!(gr.peak_hold_db, -14.5);
    assert_eq!(format_gr_peak_readout(gr), "-14.5 dB");

    gr.update_peak_hold(-2.0, 1.5);
    assert!((gr.peak_hold_db - -13.0).abs() < 1e-5);

    gr.reset_peak_hold();
    assert_eq!(gr.peak_hold_db, -2.0);

    let inactive = ChannelGrTelemetry::inactive();
    assert!(!inactive.is_active());
    assert_eq!(inactive.normalized_depth(), 0.0);
    assert_eq!(format_gr_readout(inactive), copy::COPY_MIXER_GR_IDLE);

    let bypassed = ChannelGrTelemetry::from_sample(-10.0, true, true);
    assert!(!bypassed.is_active());
    assert_eq!(bypassed.normalized_depth(), 0.0);
    assert_eq!(format_gr_readout(bypassed), copy::COPY_MIXER_GR_BYPASSED);

    let mut active_cmds = Vec::new();
    build_gr_meter_draw_commands(gr, Rect::new(0.0, 0.0, 12.0, 160.0), true, &mut active_cmds);
    let mut silent_cmds = Vec::new();
    build_gr_meter_draw_commands(
        inactive,
        Rect::new(0.0, 0.0, 12.0, 160.0),
        true,
        &mut silent_cmds,
    );
    assert!(active_cmds.len() > silent_cmds.len());

    let standalone_dark = build_standalone_gr_meter_draw_commands(gr, 120.0, 48.0, true);
    let standalone_light = build_standalone_gr_meter_draw_commands(bypassed, 120.0, 48.0, false);
    assert!(standalone_dark.len() > standalone_light.len());

    let (project, track_id, _, _) = build_rich_mixer_project();
    let track = &project.tracks[&track_id];
    let (present, is_bypassed) = detect_track_compressor_state(track);
    assert!(present);
    assert!(!is_bypassed);
    let resolved = resolve_track_gr_telemetry(
        track,
        Some(ChannelGrTelemetry::from_sample(-9.0, true, false)),
    );
    assert!(resolved.is_active());
    assert_eq!(resolved.gain_reduction_db, -9.0);
}

#[test]
fn mixer_view_state_action_transitions() {
    let mut state = MixerViewState::default();
    assert_eq!(state.mode, MixerLayoutMode::Compact);
    assert!(state.apply_view_action(&MixerPanoramaAction::SetLayoutMode(
        MixerLayoutMode::Panorama
    )));
    assert_eq!(state.mode, MixerLayoutMode::Panorama);

    assert!(state.apply_view_action(&MixerPanoramaAction::ToggleSection(
        MixerSectionKind::SendMatrix
    )));
    assert!(!state.sections.show_send_matrix);

    let tid = TrackId::new(1);
    state.update_channel_gr(tid, -11.0, 0.5, true, false);
    state.update_channel_gr(tid, -3.0, 0.5, true, false);
    assert!(state.channel_gr[&tid].peak_hold_db < -9.0);
    assert!(state.apply_view_action(&MixerPanoramaAction::ResetChannelGrPeak { track_id: tid }));
    assert_eq!(state.channel_gr[&tid].peak_hold_db, -3.0);
}

struct MixerPanoramaHarnessApp {
    initial_theme: ThemeKind,
    initial_mode: MixerLayoutMode,
    viewport_height: f32,
}

struct MixerPanoramaHarnessState {
    project: Project,
    telemetry: WorkspaceTelemetry,
    mixer_state: MixerViewState,
    viewport_height: f32,
    theme: ThemeKind,
    received_actions: Vec<MixerPanoramaAction>,
}

impl Application for MixerPanoramaHarnessApp {
    type State = MixerPanoramaHarnessState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        let (project, track_id, _, _) = build_rich_mixer_project();
        let telemetry = WorkspaceTelemetry {
            track_meters: vec![TrackMeterReading {
                track_id: track_id.get(),
                peak_l: 0.72,
                peak_r: 0.68,
                rms_l: 0.45,
                rms_r: 0.42,
                clipped: false,
            }],
            ..WorkspaceTelemetry::default()
        };
        let mut mixer_state = if self.initial_mode == MixerLayoutMode::Panorama {
            MixerViewState::panorama()
        } else {
            MixerViewState::default()
        };
        mixer_state.update_channel_gr(track_id, -7.5, 0.2, true, false);
        mixer_state.master_gr = ChannelGrTelemetry::from_sample(-3.2, true, false);
        let slots = collect_track_fx_details(&project.tracks[&track_id]);
        mixer_state.active_fx_drag = begin_fx_drag(track_id, &slots, 0, 72.0);
        MixerPanoramaHarnessState {
            project,
            telemetry,
            mixer_state,
            viewport_height: self.viewport_height,
            theme: self.initial_theme,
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
            state.theme = kind;
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        if let Some(action) = event.action::<MixerPanoramaAction>(ctx) {
            state.mixer_state.apply_view_action(&action);
            state.received_actions.push(action);
            return EventOutcome::new(DirtyFlags::PAINT | DirtyFlags::LAYOUT);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let is_dark = state.theme == ThemeKind::Dark;
        let root_desc = RawNodeDesc::container()
            .width(Dim::percent(100.0))
            .height(Dim::percent(100.0));
        view.container(ui_key!("daw_mixer_harness_root"), root_desc, |root| {
            let props = MixerPanoramaProps {
                project: &state.project,
                telemetry: &state.telemetry,
                master_peak_l: 0.62,
                master_peak_r: 0.58,
                diff_overlay: None,
                state: &state.mixer_state,
                viewport_height_px: state.viewport_height,
                is_dark,
            };
            build_mixer_panorama_panel(&props, root);
        });
    }
}

#[test]
fn offscreen_panorama_and_compact_render_dark_and_light_cleanly() {
    for mode in [MixerLayoutMode::Panorama, MixerLayoutMode::Compact] {
        let app = MixerPanoramaHarnessApp {
            initial_theme: ThemeKind::Dark,
            initial_mode: mode,
            viewport_height: 720.0,
        };
        let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 720.0));
        assert!(runtime.frame(1.0 / 60.0).primitives > 0);
        runtime.set_theme(ThemeKind::Light);
        assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    }

    let app = MixerPanoramaHarnessApp {
        initial_theme: ThemeKind::Dark,
        initial_mode: MixerLayoutMode::Panorama,
        viewport_height: 720.0,
    };
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 720.0));
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);

    for key in [
        ui_key!("daw_mixer_pano_mode_btn"),
        ui_key!("daw_mixer_pano_sec_fx"),
        ui_key!("daw_mixer_pano_sec_send"),
        ui_key!("daw_mixer_pano_sec_dyn"),
    ] {
        runtime.dispatch(AppEvent::Click {
            node: key,
            pos: Vec2::ZERO,
            count: 1,
        });
        runtime.invalidate();
        assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    }

    assert_eq!(runtime.state().mixer_state.mode, MixerLayoutMode::Compact);
    assert!(!runtime.state().mixer_state.sections.show_fx_inserts);
    assert!(!runtime.state().mixer_state.sections.show_send_matrix);
    assert!(!runtime.state().mixer_state.sections.show_dynamics_routing);
    assert_eq!(runtime.state().received_actions.len(), 4);
}

#[test]
fn mixer_copy_catalog_has_zero_internal_jargon() {
    let banned_pairs = [
        ("A", "DR"),
        ("Iss", "ue"),
        ("P", "R"),
        ("unbound-", "ui"),
        ("Vul", "kan"),
        ("F", "FI"),
        ("M", "CP"),
        ("Consol", "idator"),
        ("Patch", "Graph"),
        ("View", "Builder"),
    ];
    let banned: Vec<String> = banned_pairs
        .into_iter()
        .map(|(a, b)| format!("{a}{b}"))
        .collect();
    assert!(!copy::UI_COPY_CATALOG.is_empty());
    for entry in copy::UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        for term in &banned {
            assert!(
                !entry.contains(term.as_str()),
                "forbidden term {term} in {entry}"
            );
        }
    }
}

#[test]
fn panorama_strip_canvas_contains_fader_meter_and_gr_commands() {
    let geom = compute_mixer_strip_geometry(
        MixerLayoutMode::Panorama,
        MixerSectionVisibility::default(),
        4,
        2,
        760.0,
    );
    let gr = ChannelGrTelemetry::from_sample(-14.0, true, false);
    let cmds = build_panorama_strip_canvas_draw_commands(
        0.75,
        0.65,
        -3.5,
        Some((-6.0, -3.5)),
        gr,
        tokens_for(DawThemeId::Dark).accent.primary.to_draw2d(),
        geom,
        true,
    );
    let has_line = cmds.iter().any(|c| matches!(c, Draw2dCommand::Line { .. }));
    let has_rect = cmds.iter().any(|c| matches!(c, Draw2dCommand::Rect { .. }));
    let has_rounded = cmds
        .iter()
        .any(|c| matches!(c, Draw2dCommand::RoundedRect { .. }));
    assert!(has_line && has_rect && has_rounded);
    assert!(cmds.len() >= 20);
}
