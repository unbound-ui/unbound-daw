use std::collections::BTreeMap;

use unbound_daw_core::id::{BusId, PatchNodeId, SendId, TrackId};
use unbound_daw_core::model::{BusKind, BusSend, BusTarget, GainDb, MixerBus, Pan, SendTap};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchGraph, PatchNode,
};
use unbound_daw_dsp::{
    NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_REVERB,
    NODE_KIND_FX_SOFT_LIMITER, NODE_KIND_FX_STEREO_CHORUS, NODE_KIND_FX_STEREO_DELAY,
    NODE_KIND_FX_STEREO_IMAGER, NODE_KIND_FX_SVF_FILTER, NODE_KIND_OUTPUT, build_demo_project,
};

use super::*;

#[test]
fn wet_dry_and_send_drag_math_stay_clamped_and_monotonic() {
    assert_eq!(clamp_wet_dry(f32::NAN), 1.0);
    assert_eq!(clamp_wet_dry(-0.5), 0.0);
    assert_eq!(clamp_wet_dry(1.8), 1.0);
    assert_eq!(wet_dry_to_percent(0.456), 46);
    assert!((step_wet_dry(0.5, 2.0, false) - 0.6).abs() < 1e-5);
    assert!((step_wet_dry(0.5, 2.0, true) - 0.52).abs() < 1e-5);

    let louder = send_drag_delta_to_db(-12.0, 24.0, 120.0);
    let quieter = send_drag_delta_to_db(-12.0, -24.0, 120.0);
    assert!(louder > -12.0);
    assert!(quieter < -12.0);
    assert_eq!(send_drag_delta_to_db(-12.0, f32::NAN, 120.0), -12.0);
}

#[test]
fn gr_meter_norm_peak_hold_and_idle_states_behave_correctly() {
    assert_eq!(gr_db_to_norm(0.0), 0.0);
    assert!((gr_db_to_norm(-12.0) - 0.5).abs() < 1e-5);
    assert_eq!(gr_db_to_norm(-24.0), 1.0);
    assert_eq!(gr_db_to_norm(-40.0), 1.0);
    assert_eq!(gr_db_to_norm(5.0), 0.0);

    let mut hold = GrPeakHoldState::default();
    hold.update(-10.0, 0.016);
    assert_eq!(hold.peak_hold_db, -10.0);
    hold.update(-2.0, 0.2);
    assert_eq!(hold.peak_hold_db, -10.0);
    hold.update(-2.0, 1.0);
    assert_eq!(hold.peak_hold_db, -10.0);
    hold.update(-2.0, 0.5);
    assert!(hold.peak_hold_db > -10.0 && hold.peak_hold_db <= -2.0);

    let idle = ChannelGrTelemetry::idle(TrackId::new(1));
    assert!(!idle.is_active());
    assert_eq!(idle.readout_text(), copy::COPY_GR_IDLE);
    let idle_cmds = build_gr_meter_draw_commands(&idle, 44.0, 48.0, true);

    let active = ChannelGrTelemetry::active(TrackId::new(1), -15.5, -18.0);
    assert!(active.is_active());
    assert_eq!(active.readout_text(), "-15.5 dB");
    let active_cmds = build_gr_meter_draw_commands(&active, 44.0, 48.0, true);
    assert!(active_cmds.len() > idle_cmds.len());
}

#[test]
fn fx_drag_reorder_drop_index_and_eight_slot_expansion() {
    assert_eq!(compute_fx_drop_index(0.0, 10.0, 28.0, 4), 0);
    assert_eq!(compute_fx_drop_index(42.0, 10.0, 28.0, 4), 1);
    assert_eq!(compute_fx_drop_index(200.0, 10.0, 28.0, 4), 3);

    let mut items = vec![10, 20, 30, 40];
    assert!(apply_fx_slot_reorder(&mut items, 0, 2));
    assert_eq!(items, vec![20, 30, 10, 40]);
    assert!(apply_fx_slot_reorder(&mut items, 3, 1));
    assert_eq!(items, vec![20, 40, 30, 10]);
    assert!(!apply_fx_slot_reorder(&mut items, 1, 1));
    assert!(!apply_fx_slot_reorder(&mut items, 9, 1));

    let mut project = (*build_demo_project().expect("demo project")).clone();
    let track_id = *project.tracks.keys().next().expect("track");
    let track = project.tracks.get_mut(&track_id).expect("track");
    let kinds = [
        NODE_KIND_FX_PARAMETRIC_EQ,
        NODE_KIND_FX_COMPRESSOR,
        NODE_KIND_FX_STEREO_DELAY,
        NODE_KIND_FX_REVERB,
        NODE_KIND_FX_SVF_FILTER,
        NODE_KIND_FX_SOFT_LIMITER,
        NODE_KIND_FX_STEREO_CHORUS,
        NODE_KIND_FX_STEREO_IMAGER,
        NODE_KIND_FX_PARAMETRIC_EQ,
    ];
    track
        .patch
        .nodes
        .retain(|_, n| !is_fx_node_kind(n.kind.as_str()));
    for (i, kind) in kinds.iter().enumerate() {
        let nid = PatchNodeId::new(900 + i as u64);
        let mut params = BTreeMap::new();
        params.insert(
            ParamKey::new("mix").expect("key"),
            ParamValue::Float(FiniteF64::new(0.25 + (i as f64) * 0.05).expect("float")),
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

    assert_eq!(collect_track_fx_slots(track).len(), MAX_MIXER_FX_SLOTS);
    let expanded = collect_expanded_track_fx_slots(track, None, &BTreeMap::new());
    assert_eq!(expanded.len(), MAX_EXPANDED_MIXER_FX_SLOTS);
    assert!((expanded[0].wet_dry - 0.25).abs() < 1e-4);
}

#[test]
fn send_matrix_resolves_bus_names_and_toggles_pre_post_tap() {
    let mut project = (*build_demo_project().expect("demo project")).clone();
    let track_id = *project.tracks.keys().next().expect("track");
    let bus_id = BusId::new(77);
    let out_node = PatchNode {
        id: PatchNodeId::new(500),
        kind: NodeKindId::new(NODE_KIND_OUTPUT).expect("out"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    };
    project.buses.insert(
        bus_id,
        MixerBus {
            id: bus_id,
            name: NonEmptyString::new("大厅混响").expect("name"),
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
    let track = project.tracks.get_mut(&track_id).expect("track");
    track.output_target = BusTarget::Bus(bus_id);
    track.sends.insert(
        SendId::new(10),
        BusSend {
            id: SendId::new(10),
            target_bus: bus_id,
            gain_db: GainDb::new(-9.0).expect("gain"),
            tap: SendTap::PreFader,
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );

    assert_eq!(
        resolve_output_target_label(&project, BusTarget::Master),
        copy::COPY_ROUTING_MASTER
    );
    assert_eq!(
        resolve_output_target_label(&project, BusTarget::Bus(bus_id)),
        "大厅混响"
    );

    let slots = collect_track_send_slots(&project, &project.tracks[&track_id]);
    assert_eq!(slots.len(), 1);
    assert_eq!(slots[0].target_bus_name, "大厅混响");
    assert_eq!(slots[0].tap, SendTap::PreFader);
    assert_eq!(toggle_send_tap(SendTap::PreFader), SendTap::PostFader);
    assert_eq!(toggle_send_tap(SendTap::PostFader), SendTap::PreFader);
}
