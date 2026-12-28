use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use unbound_daw_core::{
    BeatUnit, BpmMilli, FiniteF64, GainDb, LoadWarning, MidiClip, MidiNote, MidiPitch,
    MidiVelocity, NodeKindId, NodeSpec, NonEmptyString, Pan, ParamKey, ParamSpec, ParamValue,
    PatchGraph, PatchNode, PersistError, PortDirection, PortKind, PortName, PortSpec, Project,
    SCHEMA_VERSION_V1, StaticNodeRegistry, Tick, TickDuration, TimeSignature, Timebase, Track,
    decode_json, encode_envelope_json, encode_json, load_file, save_atomic,
};

fn build_registry() -> StaticNodeRegistry {
    let mut registry = StaticNodeRegistry::new();
    let mut params = BTreeMap::new();
    params.insert(
        ParamKey::new("gain").expect("key"),
        ParamSpec::Float {
            min: FiniteF64::new(0.0).expect("min"),
            max: FiniteF64::new(2.0).expect("max"),
            required: true,
        },
    );
    registry.register(NodeSpec {
        kind: NodeKindId::new("synth.out").expect("kind"),
        ports: vec![PortSpec {
            name: PortName::new("in").expect("port"),
            kind: PortKind::Audio,
            direction: PortDirection::Input,
        }],
        params,
    });
    registry
}

fn build_sample_project() -> Project {
    let tb = Timebase::new(
        BpmMilli::new(124_500).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    let mut project = Project::new(NonEmptyString::new("Persistence Demo").expect("name"), tb);
    let track_id = project.id_allocator.allocate_track().expect("track");
    let node_id = project.id_allocator.allocate_patch_node().expect("node");
    let clip_id = project.id_allocator.allocate_clip().expect("clip");
    let note_id = project.id_allocator.allocate_note().expect("note");

    let mut params = BTreeMap::new();
    params.insert(
        ParamKey::new("gain").expect("key"),
        ParamValue::Float(FiniteF64::new(1.0).expect("v")),
    );
    let patch = PatchGraph::new(PatchNode {
        id: node_id,
        kind: NodeKindId::new("synth.out").expect("kind"),
        bypass: false,
        params,
        extra_fields: BTreeMap::new(),
    });

    let mut notes = BTreeMap::new();
    notes.insert(
        note_id,
        MidiNote {
            id: note_id,
            start_offset: Tick::new(0),
            duration: TickDuration::new(480).expect("dur"),
            pitch: MidiPitch::new(60).expect("pitch"),
            velocity: MidiVelocity::new(110).expect("vel"),
            extra_fields: BTreeMap::new(),
        },
    );

    let mut clips = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new("Main").expect("name"),
            start: Tick::new(0),
            duration: TickDuration::new(1920).expect("dur"),
            notes,
            extra_fields: BTreeMap::new(),
        },
    );

    project.tracks.insert(
        track_id,
        Track {
            id: track_id,
            name: NonEmptyString::new("Synth").expect("name"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(-1.5).expect("gain"),
            pan: Pan::new(0.25).expect("pan"),
            color_index: 0,
            output_target: unbound_daw_core::model::BusTarget::Master,
            sends: std::collections::BTreeMap::new(),
            record_arm: Default::default(),
            patch,
            clips,
            audio_clips: BTreeMap::new(),
            freeze_state: Default::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    project
}

fn unique_temp_dir(prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("{prefix}_{}_{nanos}", std::process::id()));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn persistence_canonical_roundtrip_and_schema_version_enforcement() {
    let registry = build_registry();
    let project = build_sample_project();

    let encoded = encode_json(&project).expect("encode");
    let loaded = decode_json(&encoded, &registry).expect("decode");
    assert_eq!(loaded.project, project);
    assert!(loaded.warnings.is_empty());

    let re_encoded = encode_json(&loaded.project).expect("re-encode");
    assert_eq!(encoded, re_encoded);

    let missing_version = r#"{"project":{}}"#;
    let err_missing = decode_json(missing_version, &registry).expect_err("missing version");
    assert!(matches!(
        err_missing,
        PersistError::UnsupportedSchemaVersion {
            found: None,
            supported: SCHEMA_VERSION_V1,
        }
    ));

    let wrong_version = r#"{"schema_version":2,"project":{}}"#;
    let err_wrong = decode_json(wrong_version, &registry).expect_err("wrong version");
    assert!(matches!(
        err_wrong,
        PersistError::UnsupportedSchemaVersion {
            found: Some(2),
            supported: SCHEMA_VERSION_V1,
        }
    ));
}

#[test]
fn persistence_preserves_unknown_fields_losslessly_and_sorts_warnings() {
    let registry = build_registry();
    let project = build_sample_project();
    let base_json = encode_json(&project).expect("encode");
    let mut value: serde_json::Value = serde_json::from_str(&base_json).expect("parse");

    value["future_envelope_flag"] = serde_json::json!(true);
    value["project"]["z_future_project_meta"] = serde_json::json!({"tag": "v2"});
    value["project"]["tracks"]["1"]["track_color_hex"] = serde_json::json!("#FF8800");
    value["project"]["tracks"]["1"]["patch"]["nodes"]["2"]["ui_pos"] =
        serde_json::json!([120, 240]);
    value["project"]["tracks"]["1"]["clips"]["3"]["notes"]["4"]["micro_tune_cents"] =
        serde_json::json!(7);

    let injected_json = serde_json::to_string_pretty(&value).expect("serialize");
    let loaded = decode_json(&injected_json, &registry).expect("decode with unknown fields");

    let expected_warnings = vec![
        LoadWarning::UnknownField {
            path: "$".to_owned(),
            key: "future_envelope_flag".to_owned(),
        },
        LoadWarning::UnknownField {
            path: "$.project".to_owned(),
            key: "z_future_project_meta".to_owned(),
        },
        LoadWarning::UnknownField {
            path: "$.project.tracks.1".to_owned(),
            key: "track_color_hex".to_owned(),
        },
        LoadWarning::UnknownField {
            path: "$.project.tracks.1.clips.3.notes.4".to_owned(),
            key: "micro_tune_cents".to_owned(),
        },
        LoadWarning::UnknownField {
            path: "$.project.tracks.1.patch.nodes.2".to_owned(),
            key: "ui_pos".to_owned(),
        },
    ];
    assert_eq!(loaded.warnings, expected_warnings);

    let saved_envelope = loaded.into_envelope();
    let roundtrip_json = encode_envelope_json(&saved_envelope).expect("re-encode envelope");
    let roundtrip_value: serde_json::Value =
        serde_json::from_str(&roundtrip_json).expect("re-parse");
    assert_eq!(roundtrip_value, value);
}

#[test]
fn persistence_atomic_write_leaves_no_temp_files_and_cleans_up_on_error() {
    let registry = build_registry();
    let project = build_sample_project();
    let dir = unique_temp_dir("unbound_daw_persist");
    let target = dir.join("song.udaw.json");

    save_atomic(&target, &project).expect("atomic save");
    let loaded = load_file(&target, &registry).expect("load file");
    assert_eq!(loaded.project, project);

    let entries: Vec<String> = fs::read_dir(&dir)
        .expect("read dir")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(entries, vec!["song.udaw.json".to_owned()]);

    let missing_dir_target = dir.join("nonexistent_subdir").join("song.udaw.json");
    let err = save_atomic(&missing_dir_target, &project).expect_err("must fail on missing dir");
    assert!(matches!(err, PersistError::AtomicWrite { .. }));

    let target_is_dir = dir.join("occupied_dir");
    fs::create_dir(&target_is_dir).expect("create dir");
    let err_dir = save_atomic(&target_is_dir, &project).expect_err("rename over dir must fail");
    assert!(matches!(err_dir, PersistError::AtomicWrite { .. }));

    let lingering_tmps: Vec<String> = fs::read_dir(&dir)
        .expect("read dir")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains(".tmp."))
        .collect();
    assert!(lingering_tmps.is_empty());

    let _ = fs::remove_dir_all(&dir);
}
