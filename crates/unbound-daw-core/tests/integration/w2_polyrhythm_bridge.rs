use unbound_daw_core::NonEmptyString;
use unbound_daw_core::algorithmic_polyrhythm_model::{
    AlgorithmicPolyrhythmStudioState, EXTRA_FIELD_KEY, MarkovOrder, ScaleMode, VariationSlotId,
};
use unbound_daw_core::id::ClipId;
use unbound_daw_core::model::Project;
use unbound_daw_core::polyrhythm_studio_bridge::{
    bake_studio_to_midi_clip, load_or_default_polyrhythm_project, plan_studio_bars,
    save_and_verify_polyrhythm_project,
};
use unbound_daw_core::tempo_map::TempoMap;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("PolyrhythmW2Core").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(124_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn project_persistence_roundtrip_and_fnv1a_digest() {
    let mut project = make_test_project();
    let mut state = AlgorithmicPolyrhythmStudioState {
        master_seed: 0x504F_4C59_2026_0001,
        active_slot: VariationSlotId::B,
        ..AlgorithmicPolyrhythmStudioState::default()
    };
    state.scale.mode = ScaleMode::Dorian;
    state.scale.enabled = true;
    if let Some(lane0) = state.lanes.first_mut() {
        lane0.euclidean.steps = 16;
        lane0.euclidean.pulses = 7;
        lane0.euclidean.rotation = 3;
        lane0.markov.order = MarkovOrder::SecondOrder;
        lane0.markov.temperature = 1.35;
    }

    let digest = save_and_verify_polyrhythm_project(&mut project, &state)
        .expect("save and verify polyrhythm project");
    assert!(project.extra_fields.contains_key(EXTRA_FIELD_KEY));

    let reloaded = load_or_default_polyrhythm_project(&project).expect("reload studio state");
    assert_eq!(reloaded.master_seed, 0x504F_4C59_2026_0001);
    assert_eq!(reloaded.active_slot, VariationSlotId::B);
    assert_eq!(
        reloaded.canonical_state_fingerprint().expect("fingerprint"),
        digest
    );
}

fn make_tempo_map(bpm_milli: u32) -> TempoMap {
    TempoMap::constant(Timebase::new(
        BpmMilli::new(bpm_milli).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    ))
}

#[test]
fn solver_planning_and_offline_midi_clip_baking() {
    let state = AlgorithmicPolyrhythmStudioState::default();
    let tempo_map = make_tempo_map(124_000);

    let session_a = plan_studio_bars(&state, 0, 3, &tempo_map).expect("plan 4 bars");
    let session_b = plan_studio_bars(&state, 0, 3, &tempo_map).expect("re-plan 4 bars");
    assert_eq!(session_a.events_fingerprint, session_b.events_fingerprint);
    assert!(!session_a.patterns.is_empty());
    assert!(!session_a.baked_events.is_empty());
    assert!(session_a.compiled_table.lane_count > 0);

    let clip =
        bake_studio_to_midi_clip(&state, ClipId::new(101), "复节奏测试片段", 0, 4, &tempo_map)
            .expect("bake studio to midi clip");
    assert_eq!(clip.id, ClipId::new(101));
    assert_eq!(clip.name.as_str(), "复节奏测试片段");
    assert!(!clip.notes.is_empty());
    for note in clip.notes.values() {
        assert!(note.pitch.get() <= 127);
        assert!(note.velocity.get() >= 1);
    }
}

#[test]
fn variation_slot_and_seed_change_produces_distinct_fingerprint() {
    let tempo_map = make_tempo_map(120_000);
    let state_a = AlgorithmicPolyrhythmStudioState {
        master_seed: 0x1111_2222_3333_4444,
        ..AlgorithmicPolyrhythmStudioState::default()
    };
    let mut state_b = state_a.clone();
    state_b.master_seed = 0xAAAA_BBBB_CCCC_DDDD;
    state_b.active_slot = VariationSlotId::C;

    let session_a = plan_studio_bars(&state_a, 0, 1, &tempo_map).expect("plan state a");
    let session_b = plan_studio_bars(&state_b, 0, 1, &tempo_map).expect("plan state b");
    assert!(!session_a.baked_events.is_empty());
    assert!(!session_b.baked_events.is_empty());
    assert_ne!(
        state_a.canonical_state_fingerprint().expect("fp a"),
        state_b.canonical_state_fingerprint().expect("fp b")
    );
}
