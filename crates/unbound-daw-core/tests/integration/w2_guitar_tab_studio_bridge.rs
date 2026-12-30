use std::collections::BTreeMap;

use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::guitar_fingering_tab::{
    FingeringStylePreset, decode_gp_style_tab, encode_gp_style_tab, export_ascii_tab,
    parse_ascii_tab,
};
use unbound_daw_core::guitar_fretboard_model::{
    GUITAR_TAB_STUDIO_EXTRA_KEY, GuitarTabStudioProjectState, GuitarTuningPreset,
    StringTuningProfile, factory_chord_voicings,
};
use unbound_daw_core::guitar_tab_studio_bridge::{
    guitar_tab_health_check, load_project_guitar_tab_optional, open_string_frequencies_hz,
    optimize_midi_clip_to_tab, store_project_guitar_tab_optional, sync_tab_metadata_with_notation,
    tab_document_to_midi_notes, to_tab_tuning_profile,
};
use unbound_daw_core::id::{ClipId, NoteId, TransactionId};
use unbound_daw_core::model::{MidiClip, MidiNote, MidiPitch, MidiVelocity, Project};
use unbound_daw_core::notation_model::NotationDocument;
use unbound_daw_core::patch::{NonEmptyString, StaticNodeRegistry};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TimeSignature, Timebase,
};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("吉他指板与六线谱测试工程".to_string()).expect("project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

fn make_demo_guitar_state() -> GuitarTabStudioProjectState {
    let mut state = GuitarTabStudioProjectState::default();
    let mut drop_d = StringTuningProfile::from_preset(GuitarTuningPreset::DropD);
    drop_d.capo_fret = 2;
    state.track_configs.insert("track_lead".to_string(), drop_d);
    state.track_configs.insert(
        "track_bass".to_string(),
        StringTuningProfile::from_preset(GuitarTuningPreset::BassFourStandard),
    );
    if let Some(voicing) = factory_chord_voicings().into_iter().next() {
        state.custom_voicings.insert(voicing.id.clone(), voicing);
    }
    state
}

fn make_demo_midi_clip() -> MidiClip {
    let mut notes = BTreeMap::new();
    let q = PPQ;
    let specs: [(u64, u64, u8); 6] = [
        (1, 0, 48),
        (2, 0, 52),
        (3, 0, 55),
        (4, q, 60),
        (5, q * 2, 62),
        (6, q * 3, 64),
    ];
    for (id, start, pitch) in specs {
        let note_id = NoteId::new(id);
        notes.insert(
            note_id,
            MidiNote {
                id: note_id,
                start_offset: Tick::new(start),
                duration: TickDuration::new(q).expect("non-zero tick duration"),
                pitch: MidiPitch::new(pitch).expect("valid midi pitch"),
                velocity: MidiVelocity::new(104).expect("valid midi velocity"),
                extra_fields: BTreeMap::new(),
            },
        );
    }
    MidiClip {
        id: ClipId::new(1),
        name: NonEmptyString::new("主奏吉他乐句".to_string()).expect("non-empty name"),
        start: Tick::new(0),
        duration: TickDuration::new(q * 4).expect("valid duration"),
        notes,
        extra_fields: BTreeMap::new(),
    }
}

#[test]
fn guitar_tab_persistence_roundtrip_coexistence_and_health_check() {
    let mut project = make_test_project();
    project.extra_fields.insert(
        "amp_pedalboard_v1".to_string(),
        serde_json::json!({ "schema_version": 1 }),
    );
    project.extra_fields.insert(
        "notation_studio_v1".to_string(),
        serde_json::json!({ "schema_version": 1 }),
    );

    let absent = guitar_tab_health_check(&project);
    assert!(!absent.present);
    assert!(absent.checksum_valid);
    assert_eq!(absent.extension_key, GUITAR_TAB_STUDIO_EXTRA_KEY);
    assert_eq!(absent.coexisting_other_keys.len(), 2);

    let state = make_demo_guitar_state();
    store_project_guitar_tab_optional(&mut project, Some(&state)).expect("store guitar state");

    let health = guitar_tab_health_check(&project);
    assert!(health.present);
    assert!(health.checksum_valid);
    assert_eq!(health.track_count, 2);
    assert_eq!(health.custom_voicing_count, 1);
    assert_ne!(health.checksum_fnv1a, 0);
    assert_eq!(health.coexisting_other_keys.len(), 2);

    let loaded = load_project_guitar_tab_optional(&project)
        .expect("load guitar state")
        .expect("state present");
    assert_eq!(loaded, state);

    let (count, freqs) = open_string_frequencies_hz(
        loaded
            .track_configs
            .get("track_lead")
            .expect("lead track tuning"),
    );
    assert_eq!(count, 6);
    assert!(freqs[0] > 70.0 && freqs[5] > 300.0);

    store_project_guitar_tab_optional(&mut project, None).expect("remove guitar state");
    assert!(
        load_project_guitar_tab_optional(&project)
            .expect("load after remove")
            .is_none()
    );
    assert!(project.extra_fields.contains_key("amp_pedalboard_v1"));
    assert!(project.extra_fields.contains_key("notation_studio_v1"));
}

#[test]
fn midi_clip_dp_fingering_tab_export_and_notation_sync_roundtrip() {
    let clip = make_demo_midi_clip();
    let tuning = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
    let (solution, mut tab_doc) = optimize_midi_clip_to_tab(
        &clip,
        &tuning,
        FingeringStylePreset::Balanced,
        120,
        "吉他主奏片段",
    )
    .expect("optimize midi clip to tab");

    assert!(solution.unplayable_event_ids.is_empty());
    assert!(solution.max_fret_span_used <= 4);
    assert_eq!(tab_doc.measures.len(), 1);
    assert_eq!(tab_doc.measures[0].beats.len(), 4);

    let ascii = export_ascii_tab(&tab_doc, 64);
    assert!(ascii.contains('|'));
    let parsed_ascii =
        parse_ascii_tab(&ascii, &to_tab_tuning_profile(&tuning)).expect("parse ascii tab");
    assert!(!parsed_ascii.measures.is_empty());

    let gp_payload = encode_gp_style_tab(&tab_doc).expect("encode gp style tab");
    let decoded_gp = decode_gp_style_tab(&gp_payload).expect("decode gp style tab");
    assert_eq!(decoded_gp.measures.len(), tab_doc.measures.len());

    let reconstructed_notes = tab_document_to_midi_notes(&tab_doc, &tuning);
    assert_eq!(reconstructed_notes.len(), clip.notes.len());
    let mut expected_pitches: Vec<u8> = clip.notes.values().map(|n| n.pitch.get()).collect();
    let mut actual_pitches: Vec<u8> = reconstructed_notes.iter().map(|n| n.pitch.get()).collect();
    expected_pitches.sort_unstable();
    actual_pitches.sort_unstable();
    assert_eq!(actual_pitches, expected_pitches);

    let notation = NotationDocument {
        title: "电吉他总谱".to_string(),
        ..Default::default()
    };
    let sync = sync_tab_metadata_with_notation(&mut tab_doc, &notation);
    assert_eq!(sync.measure_count, 1);
    assert_eq!(sync.capo_fret, 0);
}

#[test]
fn transaction_bus_guitar_tab_state_commit_undo_redo_and_validation() {
    let registry = StaticNodeRegistry::new();
    let history = HistoryConfig::new(64).expect("history config");
    let mut bus = TransactionBus::new(make_test_project(), history, &registry).expect("create bus");
    let state = make_demo_guitar_state();
    let tx = Transaction {
        id: TransactionId::new(1001),
        actor: Actor::Human,
        label: NonEmptyString::new("写入吉他工作台配置".to_string()).expect("label"),
        commands: vec![Command::SetGuitarTabStudioState {
            state: Some(Box::new(state.clone())),
        }],
    };
    bus.dispatch(tx, &registry).expect("commit guitar state");
    let snap_after_commit = bus.snapshot();
    assert_eq!(
        load_project_guitar_tab_optional(&snap_after_commit).expect("load"),
        Some(state.clone())
    );

    bus.undo().expect("undo guitar state");
    let snap_after_undo = bus.snapshot();
    assert!(
        load_project_guitar_tab_optional(&snap_after_undo)
            .expect("load after undo")
            .is_none()
    );

    bus.redo().expect("redo guitar state");
    let snap_after_redo = bus.snapshot();
    assert_eq!(
        load_project_guitar_tab_optional(&snap_after_redo).expect("load after redo"),
        Some(state)
    );

    let invalid = GuitarTabStudioProjectState {
        schema_version: 999,
        ..Default::default()
    };
    let bad_tx = Transaction {
        id: TransactionId::new(1002),
        actor: Actor::Human,
        label: NonEmptyString::new("非法版本测试".to_string()).expect("label"),
        commands: vec![Command::SetGuitarTabStudioState {
            state: Some(Box::new(invalid)),
        }],
    };
    let err = bus
        .dispatch(bad_tx, &registry)
        .expect_err("must reject invalid schema");
    assert!(matches!(err, BusError::InvalidGuitarTabStudioState(_)));
}
