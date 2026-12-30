use unbound_daw_core::NonEmptyString;
use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::control_surface_model::{
    BindingTarget, CONTROL_SURFACE_EXTENSION_KEY, ConflictResolution, MappingSource,
    ParameterBinding, ResponseCurve, TakeoverMode,
};
use unbound_daw_core::control_surface_studio_bridge::{
    ControlSurfaceLoadStatus, decode_inbound_mcu_bytes, decode_inbound_osc_datagram,
    detect_state_conflicts, encode_outbound_mcu_fader, encode_outbound_mcu_lcd_lines,
    encode_outbound_osc_param, load_project_control_surface_or_fallback, resolve_state_conflict,
    route_osc_message_to_bindings, showcase_control_surface_state,
    store_project_control_surface_optional,
};
use unbound_daw_core::id::{TrackId, TransactionId};
use unbound_daw_core::mcu_osc_protocol::{McuFaderTarget, McuMessage, OscPacket};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{NodeKindId, NodeRegistry, NodeSpec};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

struct EmptyRegistry;

impl NodeRegistry for EmptyRegistry {
    fn lookup(&self, _kind: &NodeKindId) -> Option<&NodeSpec> {
        None
    }
}

fn make_test_project() -> Project {
    let name = NonEmptyString::new("ControlSurfaceW2Core").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn control_surface_persistence_fnv1a_and_tamper_fallback() {
    let mut project = make_test_project();
    let (default_state, status) = load_project_control_surface_or_fallback(&project);
    assert_eq!(status, ControlSurfaceLoadStatus::MissingUsingDefault);
    assert_eq!(default_state.bindings.len(), 6);

    let mut custom = showcase_control_surface_state();
    custom.preset_name = "混音棚八推子配置".to_owned();
    custom.bank.offset = 8;
    store_project_control_surface_optional(&mut project, Some(&custom)).expect("save state");
    assert!(
        project
            .extra_fields
            .contains_key(CONTROL_SURFACE_EXTENSION_KEY)
    );

    let (reloaded, loaded_status) = load_project_control_surface_or_fallback(&project);
    assert_eq!(loaded_status, ControlSurfaceLoadStatus::Loaded);
    assert_eq!(reloaded, custom);

    if let Some(val) = project.extra_fields.get_mut(CONTROL_SURFACE_EXTENSION_KEY)
        && let Some(obj) = val.as_object_mut()
    {
        obj.insert(
            "checksum_fnv1a_64".to_owned(),
            serde_json::json!("000000000000dead"),
        );
    }
    let (fallback, fb_status) = load_project_control_surface_or_fallback(&project);
    assert!(matches!(
        fb_status,
        ControlSurfaceLoadStatus::CorruptedFallback(_)
    ));
    assert_eq!(fallback, showcase_control_surface_state());

    store_project_control_surface_optional(&mut project, None).expect("clear state");
    assert!(
        !project
            .extra_fields
            .contains_key(CONTROL_SURFACE_EXTENSION_KEY)
    );
}

#[test]
fn control_surface_transaction_bus_undo_redo_roundtrip() {
    let history = HistoryConfig::new(32).expect("history");
    let registry = EmptyRegistry;
    let mut bus = TransactionBus::new(make_test_project(), history, &registry).expect("create bus");
    let mut custom = showcase_control_surface_state();
    custom.bank.offset = 8;

    let tx = Transaction {
        id: TransactionId::new(1001),
        actor: Actor::Human,
        label: NonEmptyString::new("UpdateControlSurface").expect("label"),
        commands: vec![Command::SetControlSurfaceState {
            state: Some(Box::new(custom.clone())),
        }],
    };
    bus.dispatch(tx, &registry)
        .expect("commit control surface state");
    let (after_commit, status) = load_project_control_surface_or_fallback(&bus.snapshot());
    assert_eq!(status, ControlSurfaceLoadStatus::Loaded);
    assert_eq!(after_commit.bank.offset, 8);

    bus.undo().expect("undo control surface state");
    let (_, after_undo_status) = load_project_control_surface_or_fallback(&bus.snapshot());
    assert_eq!(
        after_undo_status,
        ControlSurfaceLoadStatus::MissingUsingDefault
    );

    bus.redo().expect("redo control surface state");
    let (after_redo, after_redo_status) = load_project_control_surface_or_fallback(&bus.snapshot());
    assert_eq!(after_redo_status, ControlSurfaceLoadStatus::Loaded);
    assert_eq!(after_redo.bank.offset, 8);
}

#[test]
fn mcu_osc_protocol_loopback_routing_and_conflict_resolution() {
    let fader_bytes = encode_outbound_mcu_fader(0, 0.75).expect("encode mcu fader");
    let decoded = decode_inbound_mcu_bytes(&fader_bytes).expect("decode mcu stream");
    assert_eq!(decoded.len(), 1);
    match decoded[0] {
        McuMessage::Fader(msg) => {
            assert_eq!(msg.target, McuFaderTarget::Channel(0));
            assert!((msg.normalized_f64() - 0.75).abs() < 1e-3);
        }
        _ => panic!("expected fader message"),
    }

    let lcd_bytes = encode_outbound_mcu_lcd_lines(
        &["LEAD", "BASS", "DRUMS", "KEYS", "PAD", "FX1", "FX2", "BUS"],
        &[
            "-3.0dB", "-6.0dB", "0.0dB", "-4.5dB", "-9.0dB", "-12dB", "-12dB", "0.0dB",
        ],
    )
    .expect("encode mcu lcd");
    let decoded_lcd = decode_inbound_mcu_bytes(&lcd_bytes).expect("decode mcu lcd");
    assert_eq!(decoded_lcd.len(), 1);

    let mut state = showcase_control_surface_state();
    let osc_bytes =
        encode_outbound_osc_param("/mixer/strip/0/pan", 0.65).expect("encode osc datagram");
    let osc_pkt = decode_inbound_osc_datagram(&osc_bytes).expect("decode osc datagram");
    let OscPacket::Message(osc_msg) = osc_pkt else {
        panic!("expected osc message");
    };
    let routed = route_osc_message_to_bindings(&state, &osc_msg);
    assert_eq!(routed.len(), 1);
    assert_eq!(routed[0].binding_id, "bind_osc_strip_pan");
    assert!((routed[0].mapped_value - 0.65).abs() < 1e-5);

    state.bindings.insert(
        "bind_conflict_dup".to_owned(),
        ParameterBinding {
            id: "bind_conflict_dup".to_owned(),
            source: MappingSource::PitchBend14 { channel: 0 },
            target: BindingTarget::TrackMute {
                track_id: TrackId::new(9),
            },
            curve: ResponseCurve::Linear,
            takeover: TakeoverMode::PickUp,
            min_value: 0.0,
            max_value: 1.0,
            inverted: false,
            enabled: true,
        },
    );
    let conflicts = detect_state_conflicts(&state);
    assert!(!conflicts.is_empty());
    let first = &conflicts[0];
    resolve_state_conflict(
        &mut state,
        &ConflictResolution::KeepExisting {
            keep_binding_id: first.primary_binding_id.clone(),
            disable_binding_id: first.secondary_binding_id.clone(),
        },
    )
    .expect("resolve conflict");
    assert!(detect_state_conflicts(&state).is_empty());
}
