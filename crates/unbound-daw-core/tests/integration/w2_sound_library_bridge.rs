use std::collections::BTreeSet;

use serde_json::json;
use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{NodeKindId, NodeRegistry, NodeSpec};
use unbound_daw_core::sample_feature_analyzer::FeatureAnalysisConfig;
use unbound_daw_core::sound_library_index::{
    LibraryQuery, RelinkCandidate, SOUND_LIBRARY_EXTRA_KEY, SampleId, SoundLibraryState,
};
use unbound_daw_core::sound_library_studio_bridge::{
    SampleIngestRequest, compute_sound_library_checksum, ingest_analyzed_sample,
    load_project_sound_library, load_project_sound_library_with_fallback,
    project_sound_library_checksum, save_project_sound_library, showcase_sound_library_state,
    sound_library_health_check,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_core::{NonEmptyString, TransactionId};

struct EmptyRegistry;

impl NodeRegistry for EmptyRegistry {
    fn lookup(&self, _kind: &NodeKindId) -> Option<&NodeSpec> {
        None
    }
}

fn make_test_project() -> Project {
    let name = NonEmptyString::new("SoundLibraryBridgeTest").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(124_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

fn synth_pulse_loop_pcm(sample_rate: u32, bpm: f32, seconds: f32) -> Vec<f32> {
    let frames = (sample_rate as f32 * seconds) as usize;
    let beat_frames = ((sample_rate as f32) * 60.0 / bpm).round().max(1.0) as usize;
    let mut pcm = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let pos_in_beat = i % beat_frames;
        let env = (-(pos_in_beat as f32) / (sample_rate as f32 * 0.045)).exp();
        let t = i as f32 / sample_rate as f32;
        let tone = (std::f32::consts::TAU * 220.0 * t).sin() * 0.55 * env
            + (std::f32::consts::TAU * 440.0 * t).sin() * 0.25 * env;
        pcm.push(tone);
        pcm.push(tone * 0.96);
    }
    pcm
}

#[test]
fn persistence_fnv1a_checksum_tamper_fallback_and_coexistence() {
    let mut project = make_test_project();
    project
        .extra_fields
        .insert("other_extension_v1".to_owned(), json!({"flag": true}));

    let state = showcase_sound_library_state();
    let checksum = save_project_sound_library(&mut project, &state).expect("save sound library");
    assert_ne!(checksum, 0);
    assert!(project.extra_fields.contains_key(SOUND_LIBRARY_EXTRA_KEY));
    assert!(project.extra_fields.contains_key("other_extension_v1"));

    let reloaded = load_project_sound_library(&project)
        .expect("load sound library")
        .expect("present");
    assert_eq!(reloaded.records.len(), state.records.len());
    assert_eq!(
        reloaded.smart_collections.len(),
        state.smart_collections.len()
    );
    assert_eq!(
        project_sound_library_checksum(&project).expect("checksum"),
        Some(checksum)
    );

    let health = sound_library_health_check(&project);
    assert!(health.valid);
    assert!(health.present_in_project);
    assert_eq!(health.fnv1a_checksum, checksum);
    assert_eq!(health.record_count, 12);
    assert_eq!(health.smart_collection_count, 4);
    assert_eq!(health.missing_count, 1);

    project.extra_fields.insert(
        SOUND_LIBRARY_EXTRA_KEY.to_owned(),
        json!({"schema_version": 999}),
    );
    let (fallback, err) = load_project_sound_library_with_fallback(&project);
    assert!(err.is_some());
    assert!(fallback.is_empty());
    let bad_health = sound_library_health_check(&project);
    assert!(!bad_health.valid);
    assert!(bad_health.error_message.is_some());
}

#[test]
fn feature_analyzer_ingest_query_smart_collection_and_relink() {
    let mut state = showcase_sound_library_state();
    let initial_len = state.len();
    let pcm = synth_pulse_loop_pcm(44_100, 120.0, 4.0);
    let cfg = FeatureAnalysisConfig::new(44_100, 2);

    let mut instruments = BTreeSet::new();
    instruments.insert("鼓组".to_owned());
    let mut genres = BTreeSet::new();
    genres.insert("电子舞曲".to_owned());
    let mut moods = BTreeSet::new();
    moods.insert("动感".to_owned());

    let ingested = ingest_analyzed_sample(
        &mut state,
        &SampleIngestRequest {
            relative_path: "drums/analyzed_120_pulse.wav",
            display_name: "自动分析脉动鼓组_120拍.wav",
            pcm: &pcm,
            config: &cfg,
            modified_epoch_ms: 1_767_100_000_000,
            instruments,
            genres,
            moods,
        },
    )
    .expect("ingest analyzed sample");

    assert_eq!(state.len(), initial_len + 1);
    assert!(ingested.features.integrated_lufs.is_finite());
    assert!(ingested.features.peak_dbfs.is_finite());
    let rec = state
        .get_record(ingested.sample_id)
        .expect("ingested record exists");
    assert_eq!(rec.content_hash, ingested.content_hash);
    assert!(rec.bpm.is_some());

    let q_res = state.query(&LibraryQuery {
        favorites_only: true,
        hide_missing: true,
        limit: 32,
        ..LibraryQuery::default()
    });
    assert!(q_res.total_matches >= 5);

    let sc_res = state
        .evaluate_smart_collection("sc_124_groove")
        .expect("evaluate smart collection");
    assert!(!sc_res.sample_ids.is_empty());

    let missing_entry = state
        .records
        .values()
        .find(|r| r.missing)
        .cloned()
        .expect("one missing showcase record");
    let relink_report = state.relink_missing(&[RelinkCandidate {
        relative_path: "restored/legacy_horn_122_dm.wav".to_owned(),
        content_hash: missing_entry.content_hash,
        file_size_bytes: missing_entry.file_size_bytes,
        modified_epoch_ms: missing_entry.modified_epoch_ms + 1_000,
        sample_rate_hz: missing_entry.sample_rate_hz,
        channels: missing_entry.channels,
        duration_ms: missing_entry.duration_ms,
    }]);
    assert_eq!(relink_report.relinked.len(), 1);
    assert!(
        !state
            .get_record(missing_entry.id)
            .expect("relinked")
            .missing
    );
}

#[test]
fn transaction_bus_set_sound_library_undo_redo_roundtrip() {
    let project = make_test_project();
    let reg = EmptyRegistry;
    let history = HistoryConfig::new(16).expect("history config");
    let mut bus = TransactionBus::new(project, history, &reg).expect("bus");
    assert!(
        load_project_sound_library(&bus.snapshot())
            .expect("initial load")
            .is_none()
    );

    let state_a = showcase_sound_library_state();
    let cs_a = compute_sound_library_checksum(&state_a).expect("checksum a");
    let tx1 = Transaction {
        id: TransactionId::new(1),
        actor: Actor::Human,
        label: NonEmptyString::new("设置音色库初始状态").expect("label"),
        commands: vec![Command::SetSoundLibraryState {
            state: Some(Box::new(state_a.clone())),
        }],
    };
    let _ = bus.dispatch(tx1, &reg).expect("commit state a");
    assert_eq!(
        project_sound_library_checksum(&bus.snapshot()).expect("cs a"),
        Some(cs_a)
    );

    let mut state_b = state_a;
    let _ = state_b.set_favorite(SampleId(1), false);
    let cs_b = compute_sound_library_checksum(&state_b).expect("checksum b");
    assert_ne!(cs_a, cs_b);
    let tx2 = Transaction {
        id: TransactionId::new(2),
        actor: Actor::Human,
        label: NonEmptyString::new("更新音色库收藏状态").expect("label"),
        commands: vec![Command::SetSoundLibraryState {
            state: Some(Box::new(state_b)),
        }],
    };
    let _ = bus.dispatch(tx2, &reg).expect("commit state b");
    assert_eq!(
        project_sound_library_checksum(&bus.snapshot()).expect("cs b"),
        Some(cs_b)
    );

    let _ = bus.undo().expect("undo to a");
    assert_eq!(
        project_sound_library_checksum(&bus.snapshot()).expect("cs after undo"),
        Some(cs_a)
    );
    let _ = bus.redo().expect("redo to b");
    assert_eq!(
        project_sound_library_checksum(&bus.snapshot()).expect("cs after redo"),
        Some(cs_b)
    );

    let mut invalid_state = SoundLibraryState::new();
    invalid_state.schema_version = 99;
    let bad_tx = Transaction {
        id: TransactionId::new(3),
        actor: Actor::Human,
        label: NonEmptyString::new("拒绝非法音色库版本").expect("label"),
        commands: vec![Command::SetSoundLibraryState {
            state: Some(Box::new(invalid_state)),
        }],
    };
    let err = bus
        .dispatch(bad_tx, &reg)
        .expect_err("invalid schema version must fail");
    assert!(matches!(err, BusError::InvalidSoundLibraryState(_)));
}
