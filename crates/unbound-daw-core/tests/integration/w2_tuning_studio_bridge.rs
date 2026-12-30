use unbound_daw_core::NonEmptyString;
use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{NodeKindId, NodeRegistry, NodeSpec};
use unbound_daw_core::scala_exchange::decode_mts_bulk_dump_sysex;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_core::tuning_studio_bridge::{
    TuningSystemLoadStatus, allocate_mpe_microtonal_note, compute_project_tuning_table,
    compute_tuning_state_fnv1a64, default_mpe_microtonal_allocator, export_tuning_state_to_kbm,
    export_tuning_state_to_scl, export_tuning_table_to_mts_bulk_sysex, import_kbm_into_state,
    import_scl_into_state, load_project_tuning_system_with_status, recommended_mpe_range_for_table,
    save_project_tuning_system_verified, scala_doc_to_scale_definition,
    scale_definition_to_scala_doc, showcase_tuning_system_state, table_to_freq_array,
};
use unbound_daw_core::tuning_system::{
    BuiltinTuningPresetId, ReferencePitchPreset, TUNING_SYSTEM_EXTENSION_KEY, TuningSystemState,
    builtin_tuning_preset, builtin_tuning_presets,
};

struct EmptyRegistry;

impl NodeRegistry for EmptyRegistry {
    fn lookup(&self, _kind: &NodeKindId) -> Option<&NodeSpec> {
        None
    }
}

fn make_test_project() -> Project {
    let name = NonEmptyString::new("TuningStudioW2Core").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn tuning_system_persistence_fnv1a_checksum_and_tamper_fallback() {
    let mut project = make_test_project();
    let (default_state, missing_status) = load_project_tuning_system_with_status(&project);
    assert_eq!(missing_status, TuningSystemLoadStatus::MissingUsingDefault);
    assert_eq!(default_state, TuningSystemState::standard_12tet());

    let showcase = showcase_tuning_system_state();
    let checksum = save_project_tuning_system_verified(&mut project, &showcase).unwrap();
    assert_eq!(checksum, compute_tuning_state_fnv1a64(&showcase).unwrap());

    let (loaded, status) = load_project_tuning_system_with_status(&project);
    assert_eq!(status, TuningSystemLoadStatus::Loaded);
    assert_eq!(loaded, showcase);

    if let Some(entry) = project.extra_fields.get_mut(TUNING_SYSTEM_EXTENSION_KEY)
        && let Some(obj) = entry.as_object_mut()
    {
        obj.insert(
            "checksum_fnv1a64".to_owned(),
            serde_json::Value::String("0000000000000000".to_owned()),
        );
    }
    let (fallback, corrupted_status) = load_project_tuning_system_with_status(&project);
    assert!(matches!(
        corrupted_status,
        TuningSystemLoadStatus::CorruptedFallback(_)
    ));
    assert_eq!(fallback, TuningSystemState::standard_12tet());
}

#[test]
fn scala_scl_kbm_mts_and_mpe_end_to_end_roundtrip() {
    let presets = builtin_tuning_presets();
    assert!(presets.len() >= 24);

    let mut state = showcase_tuning_system_state();
    let table_before = compute_project_tuning_table(&state).unwrap();

    let scl_doc = scale_definition_to_scala_doc(&state.active_scale).unwrap();
    let converted_back =
        scala_doc_to_scale_definition("roundtrip_sanfen", "三分损益往返", &scl_doc).unwrap();
    assert_eq!(
        converted_back.degrees.len(),
        state.active_scale.degrees.len()
    );
    for idx in 1..=converted_back.degrees.len() {
        let diff = (converted_back.degree_cents(idx).unwrap()
            - state.active_scale.degree_cents(idx).unwrap())
        .abs();
        assert!(diff <= 1e-6, "scl roundtrip cent diff {diff}");
    }

    let scl_text = export_tuning_state_to_scl(&state).unwrap();
    let kbm_text = export_tuning_state_to_kbm(&state).unwrap();
    let table_after_scl =
        import_scl_into_state(&mut state, "imported_sanfen", "导入三分损益", &scl_text).unwrap();
    let table_after_kbm = import_kbm_into_state(&mut state, &kbm_text).unwrap();
    for key in 0_u8..=127 {
        let diff_scl = (table_before.freq_hz(key) - table_after_scl.freq_hz(key)).abs();
        let diff_kbm = (table_before.freq_hz(key) - table_after_kbm.freq_hz(key)).abs();
        assert!(diff_scl <= 1e-6);
        assert!(diff_kbm <= 1e-6);
    }

    let sysex = export_tuning_table_to_mts_bulk_sysex(&table_before, 0, 0, "SanfenSunyi").unwrap();
    let (decoded_name, decoded_freqs) = decode_mts_bulk_dump_sysex(&sysex).unwrap();
    assert!(decoded_name.starts_with("SanfenSunyi"));
    let orig_freqs = table_to_freq_array(&table_before);
    for key in 12..=108 {
        let cent_err = (1200.0 * (decoded_freqs[key] / orig_freqs[key]).log2()).abs();
        assert!(cent_err <= 0.01, "MTS cent error {cent_err} at key {key}");
    }

    let bend_range = recommended_mpe_range_for_table(&table_before);
    let mut allocator = default_mpe_microtonal_allocator().unwrap();
    for key in [60_u8, 64, 67, 71] {
        let alloc =
            allocate_mpe_microtonal_note(&mut allocator, &table_before, key, bend_range).unwrap();
        assert!(alloc.midi_channel >= 1 && alloc.midi_channel <= 15);
        assert!(alloc.residual_error_cents.abs() <= 0.5);
    }
}

#[test]
fn tuning_system_transaction_bus_undo_redo_roundtrip() {
    let history = HistoryConfig::new(32).expect("history");
    let registry = EmptyRegistry;
    let mut bus = TransactionBus::new(make_test_project(), history, &registry).expect("create bus");

    let first = showcase_tuning_system_state();
    let mut second = first.clone();
    second.active_scale = builtin_tuning_preset(BuiltinTuningPresetId::Edo31);
    second.reference_pitch = ReferencePitchPreset::Verdi432;
    second.keyboard_map.reference_freq_hz = 432.0;

    let tx1 = Transaction {
        id: TransactionId::new(2001),
        actor: Actor::Human,
        label: NonEmptyString::new("SetTuningSystemFirst").expect("label"),
        commands: vec![Command::SetTuningSystemState {
            state: Some(Box::new(first.clone())),
        }],
    };
    bus.dispatch(tx1, &registry).expect("commit tx1");

    let (loaded1, status1) = load_project_tuning_system_with_status(&bus.snapshot());
    assert_eq!(status1, TuningSystemLoadStatus::Loaded);
    assert_eq!(loaded1, first);

    let tx2 = Transaction {
        id: TransactionId::new(2002),
        actor: Actor::Human,
        label: NonEmptyString::new("SetTuningSystemSecond").expect("label"),
        commands: vec![Command::SetTuningSystemState {
            state: Some(Box::new(second.clone())),
        }],
    };
    bus.dispatch(tx2, &registry).expect("commit tx2");
    assert_eq!(
        load_project_tuning_system_with_status(&bus.snapshot()).0,
        second
    );

    bus.undo().expect("undo tx2");
    assert_eq!(
        load_project_tuning_system_with_status(&bus.snapshot()).0,
        first
    );

    bus.redo().expect("redo tx2");
    assert_eq!(
        load_project_tuning_system_with_status(&bus.snapshot()).0,
        second
    );
}
