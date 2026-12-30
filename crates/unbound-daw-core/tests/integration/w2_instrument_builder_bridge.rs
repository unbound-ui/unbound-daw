use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::instrument_builder::{
    INSTRUMENT_BUILDER_EXTENSION_KEY, InstrumentBuilderDocument, ZoneId, export_sfz_v2,
    parse_sfz_v2,
};
use unbound_daw_core::instrument_builder_studio_bridge::{
    compute_instrument_builder_checksum, instrument_builder_health_check,
    load_project_instrument_builder, load_project_instrument_builder_with_fallback,
    project_instrument_builder_checksum, save_project_instrument_builder,
    showcase_instrument_builder_document,
};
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
    let name = NonEmptyString::new("InstrumentBuilderW2CoreTest").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn instrument_builder_roundtrip_fnv1a_sfz_and_health_check() {
    let mut project = make_test_project();
    let empty_health = instrument_builder_health_check(&project);
    assert!(empty_health.valid);
    assert!(!empty_health.present_in_project);

    let doc = showcase_instrument_builder_document();
    let cs1 = save_project_instrument_builder(&mut project, &doc).expect("save doc");
    let cs2 = compute_instrument_builder_checksum(&doc).expect("checksum");
    assert_ne!(cs1, 0);
    assert_eq!(cs1, cs2);
    assert!(
        project
            .extra_fields
            .contains_key(INSTRUMENT_BUILDER_EXTENSION_KEY)
    );

    let loaded = load_project_instrument_builder(&project)
        .expect("load doc")
        .expect("doc present");
    assert_eq!(loaded, doc);

    let stored_cs = project_instrument_builder_checksum(&project)
        .expect("checksum query")
        .expect("checksum present");
    assert_eq!(stored_cs, cs1);

    let health = instrument_builder_health_check(&project);
    assert!(health.valid);
    assert!(health.present_in_project);
    assert_eq!(health.zone_count, doc.zones.len());
    assert_eq!(health.keyswitch_group_count, doc.keyswitch_groups.len());
    assert_eq!(health.fnv1a_checksum, cs1);
    assert!(!health.content_sha256.is_empty());

    let sfz_a = export_sfz_v2(&doc).expect("export sfz a");
    let sfz_b = export_sfz_v2(&doc).expect("export sfz b");
    assert_eq!(sfz_a, sfz_b);
    let parsed = parse_sfz_v2(&sfz_a).expect("parse sfz");
    assert_eq!(parsed.zones.len(), doc.zones.len());
}

#[test]
fn transaction_bus_commit_undo_redo_and_invalid_document_rejection() {
    let project = make_test_project();
    let registry = EmptyRegistry;
    let history = HistoryConfig::new(16).expect("history config");
    let mut bus = TransactionBus::new(project, history, &registry).expect("transaction bus");

    let doc = showcase_instrument_builder_document();
    let tx1 = Transaction {
        id: TransactionId::new(1),
        actor: Actor::Human,
        label: NonEmptyString::new("保存多采样乐器制作工坊文档").expect("label"),
        commands: vec![Command::SetInstrumentBuilderDocument {
            document: Some(Box::new(doc.clone())),
        }],
    };
    let _ = bus.dispatch(tx1, &registry).expect("commit doc");

    let after_commit = load_project_instrument_builder(&bus.snapshot())
        .expect("load after commit")
        .expect("doc present");
    assert_eq!(after_commit, doc);

    let mut modified = doc.clone();
    modified.batch_adjust_tuning(&[ZoneId(1), ZoneId(2)], 7);
    let tx2 = Transaction {
        id: TransactionId::new(2),
        actor: Actor::Human,
        label: NonEmptyString::new("批量微调键区音分").expect("label"),
        commands: vec![Command::SetInstrumentBuilderDocument {
            document: Some(Box::new(modified.clone())),
        }],
    };
    let _ = bus.dispatch(tx2, &registry).expect("commit modified");
    assert_eq!(
        load_project_instrument_builder(&bus.snapshot())
            .expect("load modified")
            .expect("present"),
        modified
    );

    let _ = bus.undo().expect("undo tx2");
    assert_eq!(
        load_project_instrument_builder(&bus.snapshot())
            .expect("load after undo")
            .expect("present"),
        doc
    );

    let _ = bus.redo().expect("redo tx2");
    assert_eq!(
        load_project_instrument_builder(&bus.snapshot())
            .expect("load after redo")
            .expect("present"),
        modified
    );

    let invalid_doc = InstrumentBuilderDocument {
        schema_version: 999,
        ..Default::default()
    };
    let bad_tx = Transaction {
        id: TransactionId::new(3),
        actor: Actor::Human,
        label: NonEmptyString::new("非法版本号测试").expect("label"),
        commands: vec![Command::SetInstrumentBuilderDocument {
            document: Some(Box::new(invalid_doc)),
        }],
    };
    let err = bus
        .dispatch(bad_tx, &registry)
        .expect_err("reject invalid schema");
    assert!(matches!(err, BusError::InvalidInstrumentBuilderDocument(_)));
}

#[test]
fn corrupted_extra_field_falls_back_cleanly() {
    let mut project = make_test_project();
    project.extra_fields.insert(
        INSTRUMENT_BUILDER_EXTENSION_KEY.to_owned(),
        serde_json::json!({ "broken": true }),
    );
    let (fallback_doc, err) = load_project_instrument_builder_with_fallback(&project);
    assert!(err.is_some());
    assert_eq!(fallback_doc, InstrumentBuilderDocument::default());
    let report = instrument_builder_health_check(&project);
    assert!(!report.valid);
    assert!(report.present_in_project);
    assert!(report.error_message.is_some());
}
