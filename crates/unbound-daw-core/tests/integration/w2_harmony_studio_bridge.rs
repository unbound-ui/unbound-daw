use unbound_daw_core::NonEmptyString;
use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::harmony_assistant::{
    ChordQuality, HarmonyChord, VoiceLeadingConfig, count_parallel_intervals, solve_progression,
};
use unbound_daw_core::harmony_studio_bridge::{
    HARMONY_STUDIO_EXTENSION_KEY, HarmonyStudioBridgeError, build_midi_clip_from_harmony_pad,
    export_harmony_to_chord_track_v1, harmony_assistant_health_check,
    import_chord_track_v1_into_harmony, load_project_harmony_assistant, render_pad_audition_notes,
    showcase_harmony_assistant_state, store_project_harmony_assistant,
};
use unbound_daw_core::id::{ClipId, TransactionId};
use unbound_daw_core::midi_fx::PitchClass;
use unbound_daw_core::model::{MidiVelocity, Project};
use unbound_daw_core::patch::{NodeKindId, NodeRegistry, NodeSpec};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TimeSignature, Timebase,
};

struct EmptyRegistry;

impl NodeRegistry for EmptyRegistry {
    fn lookup(&self, _kind: &NodeKindId) -> Option<&NodeSpec> {
        None
    }
}

fn default_timebase() -> Timebase {
    Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    )
}

#[test]
fn w2_harmony_persistence_checksum_and_transaction_bus_undo_redo() {
    let project = Project::new(
        NonEmptyString::new("和声工作台核心测试").expect("project name"),
        default_timebase(),
    );
    let history = HistoryConfig::new(32).expect("history");
    let registry = EmptyRegistry;
    let mut bus = TransactionBus::new(project, history, &registry).expect("bus");
    let state = showcase_harmony_assistant_state();

    let tx = Transaction {
        id: TransactionId::new(1001),
        actor: Actor::Human,
        label: NonEmptyString::new("写入和声编配状态").expect("label"),
        commands: vec![Command::SetHarmonyAssistantState {
            state: Some(Box::new(state.clone())),
        }],
    };
    bus.dispatch(tx, &registry).expect("commit harmony state");

    let health = harmony_assistant_health_check(&bus.snapshot());
    assert!(health.present);
    assert!(health.checksum_valid);
    assert_eq!(health.schema_version, Some(1));
    assert_eq!(health.timeline_event_count, state.timeline_chords.len());
    assert_eq!(
        load_project_harmony_assistant(&bus.snapshot()).expect("load"),
        Some(state.clone())
    );

    let _ = bus.undo().expect("undo");
    assert!(
        load_project_harmony_assistant(&bus.snapshot())
            .expect("load after undo")
            .is_none()
    );

    let _ = bus.redo().expect("redo");
    assert_eq!(
        load_project_harmony_assistant(&bus.snapshot()).expect("load after redo"),
        Some(state.clone())
    );

    let mut tampered = (*bus.snapshot()).clone();
    if let Some(serde_json::Value::Object(map)) =
        tampered.extra_fields.get_mut(HARMONY_STUDIO_EXTENSION_KEY)
    {
        map.insert("checksum_fnv1a64".to_string(), serde_json::json!(42_u64));
    }
    let err = load_project_harmony_assistant(&tampered).expect_err("tampered checksum must fail");
    assert!(matches!(
        err,
        HarmonyStudioBridgeError::ChecksumMismatch { .. }
    ));
    let tampered_health = harmony_assistant_health_check(&tampered);
    assert!(tampered_health.present);
    assert!(!tampered_health.checksum_valid);
}

#[test]
fn w2_harmony_chord_track_v1_bidirectional_adapter_and_pad_clip_builder() {
    let mut project = Project::new(
        NonEmptyString::new("和弦轨互操作测试").expect("project name"),
        default_timebase(),
    );
    let state = showcase_harmony_assistant_state();
    store_project_harmony_assistant(&mut project, &state).expect("store");

    let exported = export_harmony_to_chord_track_v1(&mut project, &state).expect("export");
    assert_eq!(exported, state.timeline_chords.len());

    let imported = import_chord_track_v1_into_harmony(&project)
        .expect("import")
        .expect("snapshot present");
    assert_eq!(imported.len(), state.timeline_chords.len());
    for (orig, imp) in state.timeline_chords.iter().zip(imported.iter()) {
        assert_eq!(orig.chord.root, imp.chord.root);
        assert_eq!(orig.chord.quality, imp.chord.quality);
    }

    let vel = MidiVelocity::new(100).expect("velocity");
    let dur_2 = TickDuration::new(PPQ * 2).expect("dur 2");
    let dur_4 = TickDuration::new(PPQ * 4).expect("dur 4");
    let (notes, solved) =
        render_pad_audition_notes(&state, 0, Tick::new(0), dur_2, vel, None).expect("audition");
    assert!(!notes.is_empty());
    assert!(solved.voicing.len() >= 3);

    let clip =
        build_midi_clip_from_harmony_pad(&state, ClipId::new(9), 0, Tick::new(0), dur_4, vel)
            .expect("clip");
    assert!(!clip.notes.is_empty());
}

#[test]
fn w2_harmony_voice_leading_zero_parallel_fifths_and_octaves_regression() {
    let cfg = VoiceLeadingConfig::default();
    let progression = [
        HarmonyChord::new(PitchClass::C, ChordQuality::Major),
        HarmonyChord::new(PitchClass::G, ChordQuality::Major),
        HarmonyChord::new(PitchClass::A, ChordQuality::Minor),
        HarmonyChord::new(PitchClass::F, ChordQuality::Major),
        HarmonyChord::new(PitchClass::D, ChordQuality::Minor),
        HarmonyChord::new(PitchClass::G, ChordQuality::Dominant7),
        HarmonyChord::new(PitchClass::C, ChordQuality::Major),
    ];
    let results = solve_progression(&progression, None, &cfg);
    assert_eq!(results.len(), progression.len());
    for pair in results.windows(2) {
        let (p5, p8) = count_parallel_intervals(&pair[0].voicing, &pair[1].voicing);
        assert_eq!(
            p5, 0,
            "voice leading produced parallel fifths between {:?} and {:?}",
            pair[0].voicing, pair[1].voicing
        );
        assert_eq!(
            p8, 0,
            "voice leading produced parallel octaves between {:?} and {:?}",
            pair[0].voicing, pair[1].voicing
        );
    }
}
