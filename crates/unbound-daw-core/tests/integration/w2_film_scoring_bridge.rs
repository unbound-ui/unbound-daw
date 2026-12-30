use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::film_scoring_studio_bridge::{
    FILM_STUDIO_CHECKSUM_KEY, FilmScoringBridgeError, FilmScoringExtensionHealth,
    compute_film_scoring_fnv1a, decode_film_scoring_studio_value, encode_film_scoring_studio_value,
    export_studio_csv, export_studio_edl, export_studio_markdown, film_scoring_health_check,
    load_from_extra_fields, set_studio_frame_rate, showcase_film_scoring_studio_state,
    solve_studio_tempo_candidates, store_project_film_scoring_optional,
};
use unbound_daw_core::film_timecode::{
    ALL_FILM_FRAME_RATES, FILM_SCORING_EXTENSION_KEY, FilmFrameRate, decode_film_scoring_value,
};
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
    let name = NonEmptyString::new("FilmScoringCoreW2").expect("valid name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn film_scoring_v1_persistence_roundtrip_w1_compat_and_fnv1a_tamper_detection() {
    let mut project = make_test_project();
    assert_eq!(
        film_scoring_health_check(&project),
        FilmScoringExtensionHealth::Absent
    );

    let state = showcase_film_scoring_studio_state();
    let expected_hash = compute_film_scoring_fnv1a(&state).expect("compute fnv1a");
    assert_ne!(expected_hash, 0);

    store_project_film_scoring_optional(&mut project, Some(&state)).expect("store state");
    assert!(
        project
            .extra_fields
            .contains_key(FILM_SCORING_EXTENSION_KEY)
    );

    let raw_value = project
        .extra_fields
        .get(FILM_SCORING_EXTENSION_KEY)
        .expect("extension present");
    let w1_settings = decode_film_scoring_value(raw_value).expect("w1 decode compatible");
    assert_eq!(w1_settings.frame_rate, state.settings.frame_rate);

    let decoded = load_from_extra_fields(&project.extra_fields)
        .expect("load studio state")
        .expect("some state");
    assert_eq!(decoded, state);

    let json = serde_json::to_string(&project).expect("serialize project");
    let project_from_json: Project = serde_json::from_str(&json).expect("deserialize project");
    match film_scoring_health_check(&project_from_json) {
        FilmScoringExtensionHealth::Valid {
            checksum_fnv1a,
            hitpoint_count,
            cue_count,
        } => {
            assert_eq!(checksum_fnv1a, expected_hash);
            assert_eq!(hitpoint_count, state.hitpoints.len());
            assert_eq!(cue_count, state.cue_sheet.entries.len());
        }
        other => panic!("expected Valid health, got {other:?}"),
    }

    let mut tampered = encode_film_scoring_studio_value(&state).expect("encode value");
    if let Some(ext) = tampered
        .get_mut("extensions")
        .and_then(|v| v.as_object_mut())
    {
        ext.insert(
            FILM_STUDIO_CHECKSUM_KEY.to_string(),
            serde_json::json!("000000000000dead"),
        );
    }
    let err = decode_film_scoring_studio_value(&tampered).expect_err("tampered checksum fails");
    assert!(matches!(
        err,
        FilmScoringBridgeError::ChecksumMismatch { .. }
    ));

    project
        .extra_fields
        .insert(FILM_SCORING_EXTENSION_KEY.to_string(), tampered);
    assert!(matches!(
        film_scoring_health_check(&project),
        FilmScoringExtensionHealth::Corrupted { .. }
    ));
}

#[test]
fn transaction_bus_commit_undo_redo_and_invalid_state_rejection() {
    let history_cfg = HistoryConfig::new(64).expect("history config");
    let registry = EmptyRegistry;
    let mut bus = TransactionBus::new(make_test_project(), history_cfg, &registry).expect("bus");
    let mut state_a = showcase_film_scoring_studio_state();
    state_a.active_bpm = 118.0;
    let mut state_b = state_a.clone();
    set_studio_frame_rate(&mut state_b, FilmFrameRate::Fps29_97Drop).expect("set 29.97 DF");
    state_b.active_bpm = 128.0;

    let tx1 = Transaction {
        id: TransactionId::new(101),
        actor: Actor::Human,
        label: NonEmptyString::new("设置初始影视配乐配置").expect("label"),
        commands: vec![Command::SetFilmScoringStudioState {
            state: Some(Box::new(state_a.clone())),
        }],
    };
    bus.dispatch(tx1, &registry).expect("commit tx1");
    let loaded_1 = load_from_extra_fields(&bus.snapshot().extra_fields)
        .expect("load 1")
        .expect("some 1");
    assert_eq!(loaded_1, state_a);

    let tx2 = Transaction {
        id: TransactionId::new(102),
        actor: Actor::Human,
        label: NonEmptyString::new("切换 29.97 丢帧与 128 拍/分").expect("label"),
        commands: vec![Command::SetFilmScoringStudioState {
            state: Some(Box::new(state_b.clone())),
        }],
    };
    bus.dispatch(tx2, &registry).expect("commit tx2");
    let loaded_2 = load_from_extra_fields(&bus.snapshot().extra_fields)
        .expect("load 2")
        .expect("some 2");
    assert_eq!(loaded_2, state_b);

    bus.undo().expect("undo tx2");
    let after_undo_2 = load_from_extra_fields(&bus.snapshot().extra_fields)
        .expect("load after undo 2")
        .expect("some after undo 2");
    assert_eq!(after_undo_2, state_a);

    bus.undo().expect("undo tx1");
    assert!(
        load_from_extra_fields(&bus.snapshot().extra_fields)
            .expect("load after undo 1")
            .is_none()
    );

    bus.redo().expect("redo tx1");
    bus.redo().expect("redo tx2");
    let after_redo_2 = load_from_extra_fields(&bus.snapshot().extra_fields)
        .expect("load after redo 2")
        .expect("some after redo 2");
    assert_eq!(after_redo_2, state_b);

    let mut invalid_state = state_b.clone();
    invalid_state.active_bpm = f64::NAN;
    let tx_bad = Transaction {
        id: TransactionId::new(103),
        actor: Actor::Human,
        label: NonEmptyString::new("非法速度测试").expect("label"),
        commands: vec![Command::SetFilmScoringStudioState {
            state: Some(Box::new(invalid_state)),
        }],
    };
    let err = bus
        .dispatch(tx_bad, &registry)
        .expect_err("invalid state rejected");
    assert!(matches!(err, BusError::InvalidFilmScoringStudioState(_)));
}

#[test]
fn all_frame_rates_solver_and_edl_csv_markdown_exports() {
    let mut state = showcase_film_scoring_studio_state();
    for rate in ALL_FILM_FRAME_RATES {
        set_studio_frame_rate(&mut state, rate).expect("set rate");
        let candidates = solve_studio_tempo_candidates(&state).expect("solve candidates");
        assert!(!candidates.is_empty());
        assert!(candidates[0].bpm.is_finite());
    }

    let edl = export_studio_edl(&state).expect("export edl");
    let csv = export_studio_csv(&state).expect("export csv");
    let md = export_studio_markdown(&state).expect("export markdown");
    assert!(edl.contains("TITLE:"));
    assert!(csv.contains(','));
    assert!(md.contains('|'));
}
