use super::{
    ArbitrationRule, ConflictKind, ControlBindingSpec, ControlElementKind, ControlRuntimeState,
    DeadbandHysteresisSpec, FocusContext, MappingCurve, MappingError, MappingScope, ProtocolSource,
    SCHEMA_VERSION_V1, SurfaceMappingSpec, TargetParamRef, ValueMode, arbitrate_mappings,
    decode_relative_twos_complement, evaluate_control_input, export_deterministic_map, fnv1a_64,
    map_to_target_range, verify_export_digest,
};

fn base_binding(
    id: &str,
    bank: u16,
    kind: ControlElementKind,
    source: ProtocolSource,
    target_id: &str,
    scope: MappingScope,
) -> ControlBindingSpec {
    ControlBindingSpec {
        binding_id: String::from(id),
        bank_index: bank,
        is_pinned: false,
        element_kind: kind,
        source,
        target: TargetParamRef {
            target_id: String::from(target_id),
            scope,
            min_norm: 0.0,
            max_norm: 1.0,
        },
        value_mode: ValueMode::Absolute,
        curve: MappingCurve::Linear,
        deadband: DeadbandHysteresisSpec::default(),
        priority_hint: 0,
        context_tag: None,
        enabled: true,
    }
}

#[test]
fn validates_protocol_sources_and_chinese_errors() {
    let bad_cc = base_binding(
        "b_cc",
        0,
        ControlElementKind::Fader,
        ProtocolSource::MidiCc7 { channel: 16, cc: 7 },
        "track.1.volume",
        MappingScope::Track,
    );
    let err = super::validate_binding(&bad_cc);
    assert!(matches!(err, Err(MappingError::InvalidMidiChannel { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("通道号非法"));
    }

    let dup_cc14 = base_binding(
        "b_cc14",
        0,
        ControlElementKind::Fader,
        ProtocolSource::MidiCc14 {
            channel: 0,
            msb_cc: 7,
            lsb_cc: 7,
        },
        "track.1.volume",
        MappingScope::Track,
    );
    assert!(matches!(
        super::validate_binding(&dup_cc14),
        Err(MappingError::DuplicateMsbLsbCc { .. })
    ));

    let bad_osc = base_binding(
        "b_osc",
        0,
        ControlElementKind::Knob,
        ProtocolSource::OscAddress {
            address: String::from("track/1/pan"),
        },
        "track.1.pan",
        MappingScope::Track,
    );
    assert!(matches!(
        super::validate_binding(&bad_osc),
        Err(MappingError::InvalidOscAddress { .. })
    ));
}

#[test]
fn detects_source_and_target_conflicts_with_bank_and_focus_arbitration() -> Result<(), String> {
    let b_global = base_binding(
        "b_global",
        0,
        ControlElementKind::Knob,
        ProtocolSource::MidiNrpn14 {
            channel: 1,
            param_msb: 0,
            param_lsb: 12,
        },
        "master.filter_cutoff",
        MappingScope::Global,
    );
    let mut b_plugin = base_binding(
        "b_plugin",
        0,
        ControlElementKind::Knob,
        ProtocolSource::MidiNrpn14 {
            channel: 1,
            param_msb: 0,
            param_lsb: 12,
        },
        "plugin.eq.freq",
        MappingScope::PluginSlot,
    );
    b_plugin.context_tag = Some(String::from("eq_focus"));

    let b_bank1 = base_binding(
        "b_bank1",
        1,
        ControlElementKind::Fader,
        ProtocolSource::MidiCc7 { channel: 0, cc: 7 },
        "track.9.volume",
        MappingScope::Track,
    );
    let mut b_pinned = base_binding(
        "b_pinned",
        0,
        ControlElementKind::Fader,
        ProtocolSource::MidiCc7 { channel: 0, cc: 8 },
        "master.volume",
        MappingScope::Global,
    );
    b_pinned.is_pinned = true;

    let spec = SurfaceMappingSpec {
        schema_version: SCHEMA_VERSION_V1,
        surface_id: String::from("mcu-pro-8"),
        bindings: vec![b_global, b_plugin, b_bank1, b_pinned],
    };
    let focus = FocusContext {
        active_bank: 0,
        focused_scope: MappingScope::PluginSlot,
        focused_context_tag: Some(String::from("eq_focus")),
    };

    let report = arbitrate_mappings(&spec, &focus, ArbitrationRule::ContextFocusFirst)
        .map_err(|e| e.to_string())?;
    assert_eq!(report.conflicts.len(), 1);
    assert_eq!(
        report.conflicts[0].conflict_kind,
        ConflictKind::DuplicateHardwareSource
    );
    assert_eq!(report.conflicts[0].winner_id, "b_plugin");
    assert_eq!(report.suppressed_ids, vec![String::from("b_global")]);
    assert!(
        report
            .active_bindings
            .iter()
            .any(|b| b.binding_id == "b_plugin")
    );
    assert!(
        report
            .active_bindings
            .iter()
            .any(|b| b.binding_id == "b_pinned")
    );
    assert!(
        !report
            .active_bindings
            .iter()
            .any(|b| b.binding_id == "b_bank1")
    );
    Ok(())
}

#[test]
fn validates_pickup_latch_relative_2c_and_button_hysteresis() -> Result<(), String> {
    assert_eq!(decode_relative_twos_complement(0), 0);
    assert_eq!(decode_relative_twos_complement(64), 0);
    assert_eq!(decode_relative_twos_complement(3), 3);
    assert_eq!(decode_relative_twos_complement(125), -3);

    let mut pickup = base_binding(
        "fader_pickup",
        0,
        ControlElementKind::Fader,
        ProtocolSource::MidiCc7 { channel: 0, cc: 1 },
        "track.1.volume",
        MappingScope::Track,
    );
    pickup.value_mode = ValueMode::PickupLatch {
        pickup_window: 0.03,
    };
    let initial = ControlRuntimeState {
        latched: false,
        last_output_norm: 0.60,
        last_hardware_norm: Some(0.10),
        switch_engaged: false,
    };
    let blocked =
        evaluate_control_input(&pickup, initial, 0.30, None).map_err(|e| e.to_string())?;
    assert!(!blocked.applied);
    assert!(!blocked.next_state.latched);
    assert!((blocked.output_norm - 0.60).abs() < 1e-9);

    let acquired = evaluate_control_input(&pickup, blocked.next_state, 0.62, None)
        .map_err(|e| e.to_string())?;
    assert!(acquired.applied);
    assert!(acquired.pickup_acquired);
    assert!(acquired.next_state.latched);
    assert!((acquired.output_norm - 0.62).abs() < 1e-9);

    let mut rel = base_binding(
        "knob_rel",
        0,
        ControlElementKind::Knob,
        ProtocolSource::MidiCc7 { channel: 0, cc: 16 },
        "track.1.send_a",
        MappingScope::Track,
    );
    rel.value_mode = ValueMode::RelativeTwosComplement { step_scale: 0.02 };
    let rel_state = ControlRuntimeState {
        latched: true,
        last_output_norm: 0.50,
        last_hardware_norm: None,
        switch_engaged: false,
    };
    let rel_out =
        evaluate_control_input(&rel, rel_state, 0.0, Some(125)).map_err(|e| e.to_string())?;
    assert!(rel_out.applied);
    assert!((rel_out.output_norm - 0.44).abs() < 1e-9);

    let pad = base_binding(
        "pad_mute",
        0,
        ControlElementKind::Pad,
        ProtocolSource::OscAddress {
            address: String::from("/daw/pad/1"),
        },
        "track.1.mute",
        MappingScope::Track,
    );
    let p_state = ControlRuntimeState::default();
    let p1 = evaluate_control_input(&pad, p_state, 0.50, None).map_err(|e| e.to_string())?;
    assert!(!p1.next_state.switch_engaged);
    let p2 = evaluate_control_input(&pad, p1.next_state, 0.70, None).map_err(|e| e.to_string())?;
    assert!(p2.next_state.switch_engaged);
    let p3 = evaluate_control_input(&pad, p2.next_state, 0.40, None).map_err(|e| e.to_string())?;
    assert!(p3.next_state.switch_engaged);
    let p4 = evaluate_control_input(&pad, p3.next_state, 0.20, None).map_err(|e| e.to_string())?;
    assert!(!p4.next_state.switch_engaged);
    Ok(())
}

#[test]
fn handles_inverted_range_and_non_finite_sanitization() {
    let target = TargetParamRef {
        target_id: String::from("filter.resonance"),
        scope: MappingScope::PluginSlot,
        min_norm: 0.85,
        max_norm: 0.15,
    };
    let start = map_to_target_range(0.0, MappingCurve::Linear, &target);
    let end = map_to_target_range(1.0, MappingCurve::Linear, &target);
    let nan_val = map_to_target_range(f64::NAN, MappingCurve::SCurve, &target);
    assert!((start - 0.85).abs() < 1e-9);
    assert!((end - 0.15).abs() < 1e-9);
    assert!(nan_val.is_finite());
    assert!((nan_val - 0.85).abs() < 1e-9);
}

#[test]
fn exports_deterministic_btreemap_and_verifies_fnv1a64() -> Result<(), String> {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);

    let b1 = base_binding(
        "b_alpha",
        0,
        ControlElementKind::Fader,
        ProtocolSource::MidiCc14 {
            channel: 0,
            msb_cc: 1,
            lsb_cc: 33,
        },
        "track.1.volume",
        MappingScope::Track,
    );
    let b2 = base_binding(
        "b_beta",
        0,
        ControlElementKind::Button,
        ProtocolSource::OscAddress {
            address: String::from("/transport/play"),
        },
        "transport.play",
        MappingScope::Global,
    );
    let spec_ab = SurfaceMappingSpec {
        schema_version: SCHEMA_VERSION_V1,
        surface_id: String::from("studio-deck"),
        bindings: vec![b1.clone(), b2.clone()],
    };
    let spec_ba = SurfaceMappingSpec {
        schema_version: SCHEMA_VERSION_V1,
        surface_id: String::from("studio-deck"),
        bindings: vec![b2, b1],
    };
    let ctx = FocusContext::default();
    let ex_ab = export_deterministic_map(&spec_ab, &ctx, ArbitrationRule::ContextFocusFirst)
        .map_err(|e| e.to_string())?;
    let ex_ba = export_deterministic_map(&spec_ba, &ctx, ArbitrationRule::ContextFocusFirst)
        .map_err(|e| e.to_string())?;

    assert_eq!(ex_ab.canonical_payload, ex_ba.canonical_payload);
    assert_eq!(ex_ab.fnv1a_64_value, ex_ba.fnv1a_64_value);
    assert_eq!(ex_ab.fnv1a_64_hex, ex_ba.fnv1a_64_hex);
    verify_export_digest(&ex_ab).map_err(|e| e.to_string())?;

    let mut tampered = ex_ab;
    tampered.fnv1a_64_hex = String::from("0000000000000000");
    assert!(matches!(
        verify_export_digest(&tampered),
        Err(MappingError::DigestMismatch { .. })
    ));
    Ok(())
}

#[test]
fn rejects_invalid_deadband_and_hysteresis_bounds() {
    let mut bad = base_binding(
        "b_db",
        0,
        ControlElementKind::Knob,
        ProtocolSource::MidiCc7 { channel: 0, cc: 10 },
        "track.1.pan",
        MappingScope::Track,
    );
    bad.deadband.deadband_norm = 0.40;
    assert!(matches!(
        super::validate_binding(&bad),
        Err(MappingError::InvalidDeadbandParameter { .. })
    ));
    bad.deadband.deadband_norm = 0.05;
    bad.deadband.button_release_threshold = 0.70;
    bad.deadband.button_press_threshold = 0.60;
    assert!(matches!(
        super::validate_binding(&bad),
        Err(MappingError::InvalidButtonThresholds { .. })
    ));
}
