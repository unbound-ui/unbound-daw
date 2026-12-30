use unbound_daw_core::broadcast_loudness_spec::{
    BROADCAST_LOUDNESS_QC_EXTENSION_KEY, BroadcastLoudnessConfig, LoudnessStandardId,
    MasterMetadata, QcCertificate,
};
use unbound_daw_core::broadcast_loudness_studio_bridge::{
    broadcast_loudness_health_check, compute_broadcast_loudness_checksum,
    evaluate_config_penalties, generate_config_qc_certificate,
    load_project_broadcast_loudness_config, project_broadcast_loudness_checksum,
    save_project_broadcast_loudness_config, showcase_broadcast_loudness_config,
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
    let name = NonEmptyString::new("BroadcastLoudnessW2CoreTest").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn broadcast_loudness_config_roundtrip_fnv1a_and_health_check() {
    let mut project = make_test_project();
    let empty_health = broadcast_loudness_health_check(&project);
    assert!(empty_health.valid);
    assert!(!empty_health.present_in_project);

    let cfg = showcase_broadcast_loudness_config();
    let cs1 = save_project_broadcast_loudness_config(&mut project, &cfg).expect("save config");
    let cs2 = compute_broadcast_loudness_checksum(&cfg).expect("compute checksum");
    assert_ne!(cs1, 0);
    assert_eq!(cs1, cs2);
    assert!(
        project
            .extra_fields
            .contains_key(BROADCAST_LOUDNESS_QC_EXTENSION_KEY)
    );

    let loaded = load_project_broadcast_loudness_config(&project)
        .expect("load config")
        .expect("config present");
    assert_eq!(loaded, cfg);

    let stored_cs = project_broadcast_loudness_checksum(&project)
        .expect("checksum query")
        .expect("checksum present");
    assert_eq!(stored_cs, cs1);

    let health = broadcast_loudness_health_check(&project);
    assert!(health.valid);
    assert!(health.present_in_project);
    assert_eq!(health.fnv1a_checksum, cs1);
    assert_eq!(health.primary_standard_code, "ebu_r128");
    assert_eq!(health.comparison_count, 9);

    project.extra_fields.insert(
        BROADCAST_LOUDNESS_QC_EXTENSION_KEY.to_owned(),
        serde_json::json!({ "schema_version": 999 }),
    );
    let corrupted_health = broadcast_loudness_health_check(&project);
    assert!(!corrupted_health.valid);
    assert!(corrupted_health.error_message.is_some());
}

#[test]
fn transaction_bus_set_broadcast_loudness_undo_redo_and_validation() {
    let project = make_test_project();
    let reg = EmptyRegistry;
    let history = HistoryConfig::new(16).expect("history config");
    let mut bus = TransactionBus::new(project, history, &reg).expect("bus");

    let cfg_a = showcase_broadcast_loudness_config();
    let mut cfg_b = cfg_a.clone();
    cfg_b.primary_standard = LoudnessStandardId::AtscA85;
    cfg_b.limiter_ceiling_dbtp = -2.0;
    cfg_b.norm_audition_enabled = true;

    let tx1 = Transaction {
        id: TransactionId::new(1),
        actor: Actor::Human,
        label: NonEmptyString::new("设置广播响度初始配置").expect("label"),
        commands: vec![Command::SetBroadcastLoudnessConfig {
            config: Some(Box::new(cfg_a.clone())),
        }],
    };
    let _ = bus.dispatch(tx1, &reg).expect("commit cfg_a");
    assert_eq!(
        load_project_broadcast_loudness_config(&bus.snapshot()).expect("load a"),
        Some(cfg_a.clone())
    );

    let tx2 = Transaction {
        id: TransactionId::new(2),
        actor: Actor::Human,
        label: NonEmptyString::new("切换北美电视标准与归一化试听").expect("label"),
        commands: vec![Command::SetBroadcastLoudnessConfig {
            config: Some(Box::new(cfg_b.clone())),
        }],
    };
    let _ = bus.dispatch(tx2, &reg).expect("commit cfg_b");
    assert_eq!(
        load_project_broadcast_loudness_config(&bus.snapshot()).expect("load b"),
        Some(cfg_b.clone())
    );

    let _ = bus.undo().expect("undo to cfg_a");
    assert_eq!(
        load_project_broadcast_loudness_config(&bus.snapshot()).expect("after undo 1"),
        Some(cfg_a.clone())
    );

    let _ = bus.undo().expect("undo to empty");
    assert_eq!(
        load_project_broadcast_loudness_config(&bus.snapshot()).expect("after undo 2"),
        None
    );

    let _ = bus.redo().expect("redo to cfg_a");
    assert_eq!(
        load_project_broadcast_loudness_config(&bus.snapshot()).expect("after redo 1"),
        Some(cfg_a)
    );

    let invalid = BroadcastLoudnessConfig {
        limiter_ceiling_dbtp: 5.0,
        ..BroadcastLoudnessConfig::default()
    };
    let bad_tx = Transaction {
        id: TransactionId::new(3),
        actor: Actor::Human,
        label: NonEmptyString::new("拒绝超限真峰值上限").expect("label"),
        commands: vec![Command::SetBroadcastLoudnessConfig {
            config: Some(Box::new(invalid)),
        }],
    };
    let err = bus
        .dispatch(bad_tx, &reg)
        .expect_err("invalid ceiling must fail");
    assert!(matches!(err, BusError::InvalidBroadcastLoudnessConfig(_)));
}

#[test]
fn penalty_matrix_and_qc_certificate_deterministic_verification() {
    let cfg = showcase_broadcast_loudness_config();
    let matrix = evaluate_config_penalties(&cfg).expect("penalty matrix");
    assert_eq!(matrix.evaluations.len(), 9);

    let meta = MasterMetadata {
        project_title: "母带合规验收".to_owned(),
        track_title: "主轨母带".to_owned(),
        artist: "测试工程师".to_owned(),
        isrc: None,
        sample_rate_hz: 48_000,
        bit_depth: 24,
        channel_count: 2,
        duration_ms: 180_000,
        timestamp_utc: "2026-12-30T12:00:00Z".to_owned(),
    };
    let cert = generate_config_qc_certificate(&cfg, meta).expect("generate cert");
    assert!(cert.verify_checksum().expect("verify checksum"));
    let json = cert.to_deterministic_json().expect("deterministic json");
    let parsed = QcCertificate::from_verified_json(&json).expect("verified json parse");
    assert_eq!(parsed.fnv1a_checksum_hex, cert.fnv1a_checksum_hex);
    let csv = cert.to_deterministic_csv();
    assert!(QcCertificate::verify_csv_checksum(&csv).expect("verify csv checksum"));
}
