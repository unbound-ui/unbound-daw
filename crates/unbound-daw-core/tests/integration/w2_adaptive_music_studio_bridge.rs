use unbound_daw_core::adaptive_music_model::{
    ADAPTIVE_MUSIC_EXTENSION_KEY, RtpcId, SegmentId, StateGroupId, StateValueId,
};
use unbound_daw_core::adaptive_music_studio_bridge::{
    AdaptiveMusicExtensionHealth, adaptive_music_health_check, audit_adaptive_music_document,
    default_adaptive_music_showcase_document, document_to_planner_snapshot,
    export_document_scenario_csv, export_document_scenario_json, load_project_adaptive_music,
    run_document_scenario_script, store_project_adaptive_music_optional,
};
use unbound_daw_core::adaptive_transition_planner::{
    ScenarioEventAction, ScenarioScriptEvent, verify_scenario_timeline_checksum,
};
use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{NonEmptyString, StaticNodeRegistry};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("M12 游戏交互动态音乐测试工程").expect("valid name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn adaptive_music_persistence_roundtrip_health_and_tamper_detection() {
    let mut project = make_test_project();
    assert_eq!(
        adaptive_music_health_check(&project),
        AdaptiveMusicExtensionHealth::Missing
    );
    assert!(
        load_project_adaptive_music(&project)
            .expect("load missing")
            .is_none()
    );

    let doc = default_adaptive_music_showcase_document().expect("build showcase doc");
    store_project_adaptive_music_optional(&mut project, Some(&doc)).expect("save doc");

    let health = adaptive_music_health_check(&project);
    assert!(matches!(
        health,
        AdaptiveMusicExtensionHealth::Valid {
            schema_version: 1,
            segment_count: 5,
            rtpc_count: 4,
            rule_count: 6,
            stinger_count: 2,
            ..
        }
    ));

    let loaded = load_project_adaptive_music(&project)
        .expect("load saved")
        .expect("doc present");
    assert_eq!(loaded, doc);

    if let Some(raw) = project.extra_fields.get_mut(ADAPTIVE_MUSIC_EXTENSION_KEY)
        && let Some(obj) = raw.as_object_mut()
    {
        obj.insert(
            "title_zh".to_string(),
            serde_json::Value::String("被篡改标题".to_string()),
        );
    }
    assert!(matches!(
        adaptive_music_health_check(&project),
        AdaptiveMusicExtensionHealth::Corrupted { .. }
    ));
    assert!(load_project_adaptive_music(&project).is_err());

    store_project_adaptive_music_optional(&mut project, None).expect("clear doc");
    assert_eq!(
        adaptive_music_health_check(&project),
        AdaptiveMusicExtensionHealth::Missing
    );
}

#[test]
fn adaptive_music_w1_to_w2_audit_and_deterministic_scenario_export() {
    let doc = default_adaptive_music_showcase_document().expect("build showcase doc");
    let snapshot = document_to_planner_snapshot(&doc);
    assert_eq!(snapshot.initial_segment_id, Some(1));
    assert_eq!(snapshot.segments.len(), 5);
    assert_eq!(snapshot.rules.len(), 6);
    assert_eq!(snapshot.stingers.len(), 2);

    let diagnostics = audit_adaptive_music_document(&doc);
    assert!(
        diagnostics.is_empty(),
        "showcase topology should have zero diagnostics, got: {:?}",
        diagnostics
    );

    let resolved = doc.resolve_target_segment(
        &std::collections::BTreeMap::from([(StateGroupId(1), StateValueId(3))]),
        &std::collections::BTreeMap::new(),
    );
    assert_eq!(resolved, Some(SegmentId(3)));

    let rtpc_spec = doc.rtpc_params.get(&RtpcId(1)).expect("rtpc 1");
    let layer = &doc
        .segments
        .get(&SegmentId(1))
        .expect("seg 1")
        .vertical_layers[1];
    let binding = layer.rtpc_binding.as_ref().expect("rtpc binding");
    let eval_gain =
        unbound_daw_core::adaptive_music_model::AdaptiveMusicDocument::evaluate_rtpc_curve(
            binding, 50.0, rtpc_spec,
        )
        .expect("eval curve");
    assert!((eval_gain - 0.68).abs() < 1e-9);

    let events = vec![
        ScenarioScriptEvent {
            time_samples: 4_800,
            action: ScenarioEventAction::SetRtpc {
                rtpc_id: 1,
                value: 78.0,
            },
            note_zh: "提升战斗烈度".to_string(),
        },
        ScenarioScriptEvent {
            time_samples: 12_000,
            action: ScenarioEventAction::SetState {
                group_id: 1,
                value_id: 3,
            },
            note_zh: "切入遭遇战状态".to_string(),
        },
        ScenarioScriptEvent {
            time_samples: 24_000,
            action: ScenarioEventAction::TriggerStinger { stinger_id: 1 },
            note_zh: "触发暴击提示音".to_string(),
        },
        ScenarioScriptEvent {
            time_samples: 48_000,
            action: ScenarioEventAction::SetState {
                group_id: 1,
                value_id: 4,
            },
            note_zh: "切入首领战状态".to_string(),
        },
    ];

    let timeline_a =
        run_document_scenario_script(&doc, &events, 48_000, 192_000).expect("run scenario a");
    let timeline_b =
        run_document_scenario_script(&doc, &events, 48_000, 192_000).expect("run scenario b");
    assert_eq!(timeline_a, timeline_b);
    assert!(verify_scenario_timeline_checksum(&timeline_a).expect("verify checksum"));
    assert!(!timeline_a.transitions.is_empty());
    assert!(!timeline_a.records.is_empty());

    let json_a = export_document_scenario_json(&timeline_a).expect("export json a");
    let json_b = export_document_scenario_json(&timeline_b).expect("export json b");
    assert_eq!(json_a, json_b);

    let csv_a = export_document_scenario_csv(&timeline_a);
    let csv_b = export_document_scenario_csv(&timeline_b);
    assert_eq!(csv_a, csv_b);
    assert!(csv_a.contains("sequence_index"));
}

#[test]
fn adaptive_music_transaction_bus_commit_undo_redo() {
    let registry = StaticNodeRegistry::default();
    let history = HistoryConfig::new(64).expect("history config");
    let mut bus = TransactionBus::new(make_test_project(), history, &registry).expect("create bus");
    let mut doc = default_adaptive_music_showcase_document().expect("showcase doc");
    let tx1 = Transaction {
        id: TransactionId::new(1001),
        actor: Actor::Human,
        label: NonEmptyString::new("写入交互动态音乐工程").expect("label"),
        commands: vec![Command::SetAdaptiveMusicStudioState {
            state: Some(Box::new(doc.clone())),
        }],
    };
    bus.dispatch(tx1, &registry).expect("commit tx1");
    assert_eq!(
        load_project_adaptive_music(&bus.snapshot()).expect("load 1"),
        Some(doc.clone())
    );

    doc.title_zh = "首领战终极修订版".to_string();
    doc.refresh_checksum().expect("refresh checksum");
    let tx2 = Transaction {
        id: TransactionId::new(1002),
        actor: Actor::Human,
        label: NonEmptyString::new("更新交互动态音乐标题").expect("label"),
        commands: vec![Command::SetAdaptiveMusicStudioState {
            state: Some(Box::new(doc.clone())),
        }],
    };
    bus.dispatch(tx2, &registry).expect("commit tx2");
    assert_eq!(
        load_project_adaptive_music(&bus.snapshot())
            .expect("load 2")
            .expect("present")
            .title_zh,
        "首领战终极修订版"
    );

    bus.undo().expect("undo tx2");
    assert_eq!(
        load_project_adaptive_music(&bus.snapshot())
            .expect("load undo")
            .expect("present")
            .title_zh,
        "商业级游戏交互动态音乐工程"
    );

    bus.redo().expect("redo tx2");
    assert_eq!(
        load_project_adaptive_music(&bus.snapshot())
            .expect("load redo")
            .expect("present")
            .title_zh,
        "首领战终极修订版"
    );
}
