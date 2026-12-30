use serde_json::json;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::dj_deck_model::{
    CrossfaderCurve, DJ_STEM_EXTRA_FIELD_KEY, DJ_STEM_SCHEMA_VERSION, DeckSlot, DjStemStudioState,
    MAX_DJ_DECKS, StemKind, compute_dj_stem_fingerprint_fnv1a64,
};
use unbound_daw_core::dj_stem_studio_bridge::{
    dj_stem_health_check, evaluate_studio_harmonic_pair, load_project_dj_stem_state,
    plan_studio_transition, project_dj_stem_fingerprint, save_project_dj_stem_state,
    showcase_dj_stem_studio_state, solve_studio_deck_sync,
};
use unbound_daw_core::dj_sync_harmonic_planner::{
    CamelotKey, CamelotMode, SyncMode, TransitionStyle,
};
use unbound_daw_core::id::TransactionId;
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
    let name = NonEmptyString::new("DjStemBridgeTest").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(128_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn persistence_fnv1a_planner_sync_and_transitions_roundtrip() {
    let mut project = make_test_project();
    project
        .extra_fields
        .insert("sibling_ext_v1".to_owned(), json!({"keep": true}));

    let state = showcase_dj_stem_studio_state();
    let fp1 = save_project_dj_stem_state(&mut project, &state).expect("save dj stem state");
    let fp2 = project_dj_stem_fingerprint(&project).expect("fingerprint dj stem state");
    assert_eq!(fp1, fp2);
    assert_ne!(fp1, 0);
    assert_eq!(fp1, compute_dj_stem_fingerprint_fnv1a64(&state));

    let reloaded = load_project_dj_stem_state(&project).expect("reload dj stem state");
    assert_eq!(reloaded, state);
    assert_eq!(
        project.extra_fields.get("sibling_ext_v1"),
        Some(&json!({"keep": true}))
    );

    let health = dj_stem_health_check(&project);
    assert!(health.valid);
    assert!(health.present_in_project);
    assert_eq!(health.extra_key, DJ_STEM_EXTRA_FIELD_KEY);
    assert_eq!(health.schema_version, DJ_STEM_SCHEMA_VERSION);
    assert_eq!(health.deck_count, MAX_DJ_DECKS);
    assert_eq!(health.fingerprint_fnv1a64, fp1);

    let sync_sol = solve_studio_deck_sync(&reloaded, DeckSlot::B, SyncMode::PhaseLock, 48_000)
        .expect("solve deck B sync");
    assert!((sync_sol.playback_rate_ratio - 1.0).abs() < 0.08);
    assert_eq!(sync_sol.octave_fold_factor, 1.0);

    let key_a = CamelotKey::new(8, CamelotMode::MinorA).expect("8A");
    let key_b = CamelotKey::new(9, CamelotMode::MinorA).expect("9A");
    let harmonic = evaluate_studio_harmonic_pair(key_a, key_b);
    assert_eq!(harmonic.score_0_to_100, 95);

    let bass_swap = plan_studio_transition(&reloaded, TransitionStyle::BassSwap, 16, 0, 48_000)
        .expect("plan bass swap");
    assert!(!bass_swap.keyframes.is_empty());
    let stem_drop =
        plan_studio_transition(&reloaded, TransitionStyle::StemAcapellaDrop, 16, 0, 48_000)
            .expect("plan stem drop");
    assert!(!stem_drop.keyframes.is_empty());
}

#[test]
fn bus_set_dj_stem_state_undo_redo_and_validation() {
    let project = make_test_project();
    let reg = EmptyRegistry;
    let history = HistoryConfig::new(16).expect("history config");
    let mut bus = TransactionBus::new(project, history, &reg).expect("transaction bus");

    let mut studio_state = showcase_dj_stem_studio_state();
    studio_state.crossfader_position = 0.75;
    studio_state.crossfader_curve = CrossfaderCurve::FastCutScratch;
    if let Some(deck_a) = studio_state.decks.get_mut(&DeckSlot::A)
        && let Some(vocals) = deck_a.mixer.stems.get_mut(&StemKind::Vocals)
    {
        vocals.kill = true;
    }

    let tx = Transaction {
        id: TransactionId::new(1),
        actor: Actor::Human,
        label: NonEmptyString::new("更新 DJ 分轨演出工作室状态").expect("label"),
        commands: vec![Command::SetDjStemState {
            state: Some(Box::new(studio_state.clone())),
        }],
    };
    let _ = bus.dispatch(tx, &reg).expect("commit dj stem state");
    let after_commit = load_project_dj_stem_state(&bus.snapshot()).expect("load after commit");
    assert_eq!(after_commit, studio_state);

    let _ = bus.undo().expect("undo dj stem state");
    assert!(
        !bus.snapshot()
            .extra_fields
            .contains_key(DJ_STEM_EXTRA_FIELD_KEY)
    );

    let _ = bus.redo().expect("redo dj stem state");
    let after_redo = load_project_dj_stem_state(&bus.snapshot()).expect("load after redo");
    assert_eq!(after_redo, studio_state);

    let invalid_state = DjStemStudioState {
        master_bpm_milli: 10_000,
        ..Default::default()
    };
    let bad_tx = Transaction {
        id: TransactionId::new(2),
        actor: Actor::Human,
        label: NonEmptyString::new("非法 DJ 分轨状态").expect("label"),
        commands: vec![Command::SetDjStemState {
            state: Some(Box::new(invalid_state)),
        }],
    };
    let err = bus
        .dispatch(bad_tx, &reg)
        .expect_err("must reject invalid bpm");
    assert!(matches!(err, BusError::InvalidDjStemState(_)));
}
