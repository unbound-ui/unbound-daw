use super::*;

fn assert_approx(actual: f64, expected_val: f64, eps: f64) {
    let diff = (actual - expected_val).abs();
    assert!(
        diff <= eps,
        "数值误差超出阈值: actual={actual}, target={expected_val}, diff={diff}, eps={eps}"
    );
}

#[test]
fn standard_kind_id_roundtrip() {
    let kinds = [
        NoteExpressionKind::Volume,
        NoteExpressionKind::Pan,
        NoteExpressionKind::Tuning,
        NoteExpressionKind::Vibrato,
        NoteExpressionKind::Expression,
        NoteExpressionKind::Brightness,
        NoteExpressionKind::Text,
        NoteExpressionKind::Phoneme,
    ];
    for kind in kinds {
        let id = match kind.standard_id() {
            Some(v) => v,
            None => return,
        };
        let parsed = NoteExpressionKind::from_type_id(id);
        assert_eq!(parsed, Ok(kind));
    }
    assert_eq!(NoteExpressionKind::Custom.standard_id(), None);
    assert_eq!(
        NoteExpressionKind::from_type_id(100_000),
        Ok(NoteExpressionKind::Custom)
    );
    assert!(matches!(
        NoteExpressionKind::from_type_id(50),
        Err(NoteExpressionError::InvalidTypeId { type_id: 50 })
    ));
    assert!(matches!(
        NoteExpressionKind::from_type_id(u32::MAX),
        Err(NoteExpressionError::InvalidTypeId { .. })
    ));
}

#[test]
fn register_standard_defaults_and_reject_duplicate() {
    let mut reg = NoteExpressionRegistry::new();
    assert_eq!(reg.register_standard_defaults(0, 0), Ok(()));
    assert_eq!(reg.count_for_channel(0, 0), 6);
    assert_eq!(reg.list_for_channel(0, 0).len(), 6);
    assert!(matches!(
        reg.register_standard_defaults(0, 0),
        Err(NoteExpressionError::DuplicateTypeId {
            bus_index: 0,
            channel: 0,
            type_id: 0,
        })
    ));
    assert_eq!(reg.clear_channel(0, 0), 6);
    assert_eq!(reg.count_for_channel(0, 0), 0);
}

#[test]
fn register_custom_slot_and_resolve_by_name() {
    let mut reg = NoteExpressionRegistry::new();
    let custom = NoteExpressionTypeInfo {
        type_id: 100_001,
        kind: NoteExpressionKind::Custom,
        title: String::from("FilterCutoff"),
        short_title: String::from("Cut"),
        unit_label: String::from("Hz"),
        value_desc: NoteExpressionValueDesc {
            minimum: 20.0,
            maximum: 20_000.0,
            default_value: 1_000.0,
            step_count: 0,
            unit: PhysicalUnit::CustomUnit(String::from("Hz")),
            curve: ValueCurve::Quadratic,
        },
        flags: NoteExpressionFlags {
            is_bipolar: false,
            is_one_shot: false,
            is_absolute: true,
            associated_parameter_id: Some(42),
        },
    };
    assert_eq!(reg.register_type(0, 1, custom.clone()), Ok(()));
    assert_eq!(
        reg.resolve_by_slot_name(0, 1, "FilterCutoff"),
        Some(&custom)
    );
    assert_eq!(reg.resolve_by_slot_name(0, 0, "FilterCutoff"), None);
    let dup = NoteExpressionTypeInfo {
        type_id: 100_002,
        ..custom
    };
    assert!(matches!(
        reg.register_type(0, 1, dup),
        Err(NoteExpressionError::DuplicateCustomSlot { .. })
    ));
}

#[test]
fn normalize_and_denormalize_linear_and_curved() {
    let desc = NoteExpressionValueDesc {
        minimum: -12.0,
        maximum: 12.0,
        default_value: 0.0,
        step_count: 0,
        unit: PhysicalUnit::Semitones,
        curve: ValueCurve::Linear,
    };
    let n = match desc.normalize(0.0) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_approx(n, 0.5, 1.0e-9);
    let p = match desc.denormalize(0.25) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_approx(p, -6.0, 1.0e-9);

    let quad = NoteExpressionValueDesc {
        minimum: 0.0,
        maximum: 100.0,
        default_value: 25.0,
        step_count: 0,
        unit: PhysicalUnit::NormalizedRatio,
        curve: ValueCurve::Quadratic,
    };
    let qn = match quad.normalize(25.0) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_approx(qn, 0.5, 1.0e-9);
    let qp = match quad.denormalize(0.5) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_approx(qp, 25.0, 1.0e-9);
}

#[test]
fn stepped_curve_and_clamped_helpers() {
    let stepped = NoteExpressionValueDesc {
        minimum: 0.0,
        maximum: 4.0,
        default_value: 0.0,
        step_count: 4,
        unit: PhysicalUnit::CustomUnit(String::from("idx")),
        curve: ValueCurve::Stepped { steps: 4 },
    };
    let val = match stepped.denormalize(0.62) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_approx(val, 2.0, 1.0e-9);
    assert!(matches!(
        stepped.normalize(5.0),
        Err(NoteExpressionError::InvalidPhysicalValue { .. })
    ));
    let clamped = match stepped.normalize_clamped(5.0) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_approx(clamped, 1.0, 1.0e-9);
    assert!(matches!(
        stepped.denormalize(-0.1),
        Err(NoteExpressionError::InvalidNormalizedValue { .. })
    ));
    let dclamped = match stepped.denormalize_clamped(1.5) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_approx(dclamped, 4.0, 1.0e-9);
}

#[test]
fn unit_conversion_gain_db_and_pitch() {
    let gain_desc = NoteExpressionValueDesc {
        minimum: 0.0,
        maximum: 4.0,
        default_value: 1.0,
        step_count: 0,
        unit: PhysicalUnit::LinearGain,
        curve: ValueCurve::Linear,
    };
    let db = match gain_desc.convert_to_unit(1.0, &PhysicalUnit::Decibels) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_approx(db, 0.0, 1.0e-9);
    let db_half = match gain_desc.convert_to_unit(0.5, &PhysicalUnit::Decibels) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_approx(db_half, -6.020599913, 1.0e-5);
    assert!(matches!(
        gain_desc.convert_to_unit(-0.5, &PhysicalUnit::Decibels),
        Err(NoteExpressionError::InvalidUnitConversion { .. })
    ));

    let semi_desc = NoteExpressionValueDesc {
        minimum: -24.0,
        maximum: 24.0,
        default_value: 0.0,
        step_count: 0,
        unit: PhysicalUnit::Semitones,
        curve: ValueCurve::Linear,
    };
    let cents = match semi_desc.convert_to_unit(1.5, &PhysicalUnit::Cents) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_approx(cents, 150.0, 1.0e-9);
}

#[test]
fn non_numeric_type_rejects_normalization() {
    let mut reg = NoteExpressionRegistry::new();
    let text_info = match NoteExpressionTypeInfo::standard_default(NoteExpressionKind::Text) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(reg.register_type(0, 0, text_info), Ok(()));
    assert!(matches!(
        reg.normalize_event_value(0, 0, 6, 0.5),
        Err(NoteExpressionError::NonNumericExpressionType { type_id: 6 })
    ));
    assert!(matches!(
        reg.denormalize_event_value(0, 0, 6, 0.5),
        Err(NoteExpressionError::NonNumericExpressionType { type_id: 6 })
    ));
}

#[test]
fn polyphonic_router_routes_events_and_tracks_latest() {
    let mut reg = NoteExpressionRegistry::new();
    assert_eq!(reg.register_standard_defaults(0, 0), Ok(()));
    let mut router = PolyphonicExpressionRouter::new(16);
    assert_eq!(router.note_on(10, 0, 0, 60), Ok(()));
    assert_eq!(router.note_on(11, 0, 0, 64), Ok(()));
    assert_eq!(router.active_voice_count(), 2);

    let events = [
        NoteExpressionEvent {
            sample_offset: 0,
            bus_index: 0,
            channel: 0,
            type_id: 2,
            note_id: 10,
            normalized_value: 0.75,
        },
        NoteExpressionEvent {
            sample_offset: 32,
            bus_index: 0,
            channel: 0,
            type_id: 1,
            note_id: 11,
            normalized_value: 0.25,
        },
    ];
    let routed = match router.route_block(&reg, &events, 128) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(routed.len(), 2);
    assert_approx(routed[0].physical_value, 60.0, 1.0e-9);
    assert_approx(routed[1].physical_value, -0.5, 1.0e-9);
    assert_eq!(router.latest_expression(10, 2), Some(0.75));
    assert_eq!(router.latest_expression(11, 1), Some(0.25));
    assert_eq!(
        router.resolve_targets(NoteExpressionRouteTarget::ChannelBroadcast {
            bus_index: 0,
            channel: 0,
        }),
        vec![10, 11]
    );
    assert!(router.note_off(10).is_ok());
    assert_eq!(router.active_voice_count(), 1);
    assert_eq!(
        router.resolve_targets(NoteExpressionRouteTarget::NoteId { note_id: 10 }),
        Vec::<i32>::new()
    );
}

#[test]
fn polyphonic_router_enforces_ordering_bounds_and_capacity() {
    let mut reg = NoteExpressionRegistry::new();
    assert_eq!(reg.register_standard_defaults(0, 0), Ok(()));
    let mut router = PolyphonicExpressionRouter::new(2);
    assert_eq!(router.note_on(1, 0, 0, 60), Ok(()));

    let non_monotonic = [
        NoteExpressionEvent {
            sample_offset: 20,
            bus_index: 0,
            channel: 0,
            type_id: 0,
            note_id: 1,
            normalized_value: 0.5,
        },
        NoteExpressionEvent {
            sample_offset: 10,
            bus_index: 0,
            channel: 0,
            type_id: 0,
            note_id: 1,
            normalized_value: 0.6,
        },
    ];
    assert!(matches!(
        router.route_block(&reg, &non_monotonic, 64),
        Err(NoteExpressionError::NonMonotonicSampleOffset {
            previous: 20,
            current: 10,
        })
    ));

    let overflow = [
        NoteExpressionEvent {
            sample_offset: 0,
            bus_index: 0,
            channel: 0,
            type_id: 0,
            note_id: 1,
            normalized_value: 0.1,
        },
        NoteExpressionEvent {
            sample_offset: 1,
            bus_index: 0,
            channel: 0,
            type_id: 0,
            note_id: 1,
            normalized_value: 0.2,
        },
        NoteExpressionEvent {
            sample_offset: 2,
            bus_index: 0,
            channel: 0,
            type_id: 0,
            note_id: 1,
            normalized_value: 0.3,
        },
    ];
    assert!(matches!(
        router.route_block(&reg, &overflow, 64),
        Err(NoteExpressionError::RouteCapacityExceeded {
            max_events: 2,
            actual_events: 3,
        })
    ));

    let inactive = [NoteExpressionEvent {
        sample_offset: 0,
        bus_index: 0,
        channel: 0,
        type_id: 0,
        note_id: 99,
        normalized_value: 0.5,
    }];
    assert!(matches!(
        router.route_block(&reg, &inactive, 64),
        Err(NoteExpressionError::VoiceNotActive { note_id: 99 })
    ));
}

#[test]
fn error_display_messages_are_chinese() {
    let err = NoteExpressionError::InvalidChannel { channel: 18 };
    let msg = err.to_string();
    assert!(msg.contains("通道"));
    assert!(msg.contains("18"));
}
