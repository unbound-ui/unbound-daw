use unbound_daw_core::analog_filterbank_model::{
    ANAFILT_EXTRA_FIELD_KEY, AbSlot, AnalogFilterModelError, AnalogFilterbankStudioState,
    FilterCircuitModel, FilterRoutingTopology,
};
use unbound_daw_core::analog_filterbank_planner::{
    COMMERCIAL_ANAFILT_PRESETS, PLANNER_MOD_PREVIEW_POINTS, PLANNER_RESPONSE_BINS,
};
use unbound_daw_core::analog_filterbank_studio_bridge::{
    analog_filterbank_health_check, apply_commercial_preset_to_studio,
    evaluate_studio_response_128, load_project_analog_filterbank_state,
    load_project_analog_filterbank_state_with_fallback, predict_studio_modulation_preview_64,
    project_analog_filterbank_checksum, save_project_analog_filterbank_state,
    showcase_analog_filterbank_studio_state,
};
use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{NodeKindId, NodeRegistry, NodeSpec, NonEmptyString};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

struct EmptyRegistry;

impl NodeRegistry for EmptyRegistry {
    fn lookup(&self, _kind: &NodeKindId) -> Option<&NodeSpec> {
        None
    }
}

fn make_test_project() -> Project {
    let name = NonEmptyString::new("AnalogFilterbankW2CoreTest").expect("project name");
    let tb = Timebase::new(
        BpmMilli::new(124_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn persistence_fnv1a_roundtrip_and_tamper_fallback() {
    let mut project = make_test_project();
    let state = showcase_analog_filterbank_studio_state();

    let checksum = save_project_analog_filterbank_state(&mut project, &state)
        .expect("save analog filterbank state");
    assert_ne!(checksum, 0);
    assert!(project.extra_fields.contains_key(ANAFILT_EXTRA_FIELD_KEY));

    let loaded = load_project_analog_filterbank_state(&project)
        .expect("load analog filterbank state")
        .expect("state present");
    assert_eq!(loaded, state);

    let check = project_analog_filterbank_checksum(&project)
        .expect("checksum")
        .expect("present");
    assert_eq!(check, checksum);

    let health = analog_filterbank_health_check(&project);
    assert!(health.valid);
    assert!(health.present_in_project);
    assert_eq!(health.enabled_node_count, 4);
    assert_eq!(health.fnv1a_checksum, checksum);

    if let Some(val) = project.extra_fields.get_mut(ANAFILT_EXTRA_FIELD_KEY)
        && let Some(obj) = val.as_object_mut()
    {
        obj.insert(
            "fnv1a_checksum".to_owned(),
            serde_json::json!(checksum.wrapping_add(1)),
        );
    }

    let err = load_project_analog_filterbank_state(&project).expect_err("tampered checksum fails");
    assert!(matches!(
        err,
        AnalogFilterModelError::ChecksumMismatch { .. }
    ));

    let (fallback, fallback_err) = load_project_analog_filterbank_state_with_fallback(&project);
    assert_eq!(fallback, AnalogFilterbankStudioState::default());
    assert!(matches!(
        fallback_err,
        Some(AnalogFilterModelError::ChecksumMismatch { .. })
    ));

    let broken_health = analog_filterbank_health_check(&project);
    assert!(!broken_health.valid);
    assert!(broken_health.error_message.is_some());
}

#[test]
fn transaction_bus_undo_redo_and_validation_reject() {
    let project = make_test_project();
    let reg = EmptyRegistry;
    let history = HistoryConfig::new(16).expect("history config");
    let mut bus = TransactionBus::new(project, history, &reg).expect("bus");

    let initial = showcase_analog_filterbank_studio_state();
    let tx1 = Transaction {
        id: TransactionId::new(1),
        actor: Actor::Human,
        label: NonEmptyString::new("设置模拟滤波器组初始状态").expect("label"),
        commands: vec![Command::SetAnalogFilterbankState {
            state: Some(Box::new(initial.clone())),
        }],
    };
    let _ = bus.dispatch(tx1, &reg).expect("commit initial");
    assert_eq!(
        load_project_analog_filterbank_state(&bus.snapshot()).expect("load"),
        Some(initial.clone())
    );

    let mut updated = initial.clone();
    updated.switch_slot(AbSlot::SlotB);
    updated.active_engine_mut().routing = FilterRoutingTopology::MidSideMatrix;
    updated.active_engine_mut().nodes[0].circuit = FilterCircuitModel::TripleFormantVowel;
    let tx2 = Transaction {
        id: TransactionId::new(2),
        actor: Actor::Human,
        label: NonEmptyString::new("切换槽位乙与元音共振峰").expect("label"),
        commands: vec![Command::SetAnalogFilterbankState {
            state: Some(Box::new(updated.clone())),
        }],
    };
    let _ = bus.dispatch(tx2, &reg).expect("commit updated");
    assert_eq!(
        load_project_analog_filterbank_state(&bus.snapshot()).expect("load updated"),
        Some(updated.clone())
    );

    let _ = bus.undo().expect("undo to initial");
    assert_eq!(
        load_project_analog_filterbank_state(&bus.snapshot()).expect("load after undo"),
        Some(initial.clone())
    );

    let _ = bus.redo().expect("redo to updated");
    assert_eq!(
        load_project_analog_filterbank_state(&bus.snapshot()).expect("load after redo"),
        Some(updated)
    );

    let mut invalid = initial;
    invalid.slot_a.nodes[0].cutoff_hz = f32::NAN;
    let bad_tx = Transaction {
        id: TransactionId::new(3),
        actor: Actor::Human,
        label: NonEmptyString::new("拒绝非有限截止频率").expect("label"),
        commands: vec![Command::SetAnalogFilterbankState {
            state: Some(Box::new(invalid)),
        }],
    };
    let err = bus.dispatch(bad_tx, &reg).expect_err("nan state rejected");
    assert!(matches!(err, BusError::InvalidAnalogFilterbankState(_)));
}

#[test]
fn planner_bridge_128_bin_response_and_all_24_presets() {
    let mut state = showcase_analog_filterbank_studio_state();
    for sr in [44_100.0, 48_000.0] {
        let plan = evaluate_studio_response_128(&state, sr);
        assert_eq!(plan.freqs_hz.len(), PLANNER_RESPONSE_BINS);
        assert!(plan.combined_mag_db.iter().all(|v| v.is_finite()));
        assert!(plan.combined_phase_rad.iter().all(|v| v.is_finite()));
    }

    let preview = predict_studio_modulation_preview_64(&state);
    assert_eq!(preview.len(), PLANNER_MOD_PREVIEW_POINTS);
    assert!(
        preview
            .iter()
            .all(|v| v.is_finite() && (-1.0..=1.0).contains(v))
    );

    for preset in COMMERCIAL_ANAFILT_PRESETS {
        assert!(apply_commercial_preset_to_studio(&mut state, preset.id));
        state.validate().expect("preset produces valid state");
        let plan = evaluate_studio_response_128(&state, 48_000.0);
        assert!(plan.combined_mag_db.iter().all(|v| v.is_finite()));
    }
    assert!(!apply_commercial_preset_to_studio(&mut state, 9_999));
}
