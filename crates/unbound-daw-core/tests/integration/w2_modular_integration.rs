use std::collections::BTreeMap;

use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::model::Project;
use unbound_daw_core::modular_patch_graph::{
    CableId, MODULAR_CV_EXTENSION_KEY, MODULAR_ISOLATED_SIBLING_KEYS, ModularPatch, ModuleId,
    ModuleInstance, PatchCable, PortDirection, PortSpec, RackPosition, SignalDomain,
    load_project_modular_patch, modular_cv_extension_descriptor, modular_cv_health_check,
};
use unbound_daw_core::patch::{NodeKindId, NodeRegistry, NodeSpec, NonEmptyString};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

struct EmptyRegistry;

impl NodeRegistry for EmptyRegistry {
    fn lookup(&self, _kind: &NodeKindId) -> Option<&NodeSpec> {
        None
    }
}

fn default_timebase() -> Timebase {
    Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("time sig"),
    )
}

fn sample_valid_patch() -> ModularPatch {
    let mut patch = ModularPatch::new();
    let mut vco_ports = BTreeMap::new();
    vco_ports.insert(
        "out".to_string(),
        PortSpec {
            id: "out".to_string(),
            name: "主输出".to_string(),
            direction: PortDirection::Output,
            domain: SignalDomain::Audio,
            default_value: 0.0,
        },
    );
    let mut vco_params = BTreeMap::new();
    vco_params.insert("freq".to_string(), 0.5);
    patch.modules.insert(
        ModuleId(1),
        ModuleInstance {
            id: ModuleId(1),
            module_type: "vco".to_string(),
            display_name: "主振荡器".to_string(),
            position: RackPosition {
                row: 0,
                hp_offset: 0,
                hp_width: 12,
            },
            ports: vco_ports,
            params: vco_params,
            bypassed: false,
        },
    );

    let mut sink_ports = BTreeMap::new();
    sink_ports.insert(
        "in".to_string(),
        PortSpec {
            id: "in".to_string(),
            name: "音频输入".to_string(),
            direction: PortDirection::Input,
            domain: SignalDomain::Audio,
            default_value: 0.0,
        },
    );
    patch.modules.insert(
        ModuleId(2),
        ModuleInstance {
            id: ModuleId(2),
            module_type: "output_sink".to_string(),
            display_name: "主输出总线".to_string(),
            position: RackPosition {
                row: 0,
                hp_offset: 12,
                hp_width: 10,
            },
            ports: sink_ports,
            params: BTreeMap::new(),
            bypassed: false,
        },
    );

    patch.cables.insert(
        CableId(10),
        PatchCable {
            id: CableId(10),
            source_module: ModuleId(1),
            source_port: "out".to_string(),
            target_module: ModuleId(2),
            target_port: "in".to_string(),
            attenuverter: 0.85,
            explicit_feedback_delay: false,
            muted: false,
        },
    );
    patch
}

#[test]
fn w2_modular_persistence_and_undo_redo_cycle() {
    let project = Project::new(
        NonEmptyString::new("模块化总装测试").expect("name"),
        default_timebase(),
    );
    let history = HistoryConfig::new(32).expect("history");
    let registry = EmptyRegistry;
    let mut bus = TransactionBus::new(project, history, &registry).expect("bus");

    let patch = sample_valid_patch();
    let tx = Transaction {
        id: TransactionId::new(1001),
        actor: Actor::Human,
        label: NonEmptyString::new("写入模块化补丁").expect("label"),
        commands: vec![Command::SetModularPatch {
            patch: Some(Box::new(patch.clone())),
        }],
    };
    bus.dispatch(tx, &registry).expect("commit modular patch");

    let snap = bus.snapshot();
    assert!(snap.extra_fields.contains_key(MODULAR_CV_EXTENSION_KEY));
    let loaded = load_project_modular_patch(&snap, true)
        .expect("load modular patch")
        .expect("patch must exist");
    assert_eq!(loaded.modules.len(), 2);
    assert_eq!(loaded.cables.len(), 1);

    bus.undo().expect("undo modular patch");
    let after_undo = bus.snapshot();
    assert!(
        load_project_modular_patch(&after_undo, true)
            .expect("load after undo")
            .is_none()
    );

    bus.redo().expect("redo modular patch");
    let after_redo = bus.snapshot();
    let reloaded = load_project_modular_patch(&after_redo, true)
        .expect("load after redo")
        .expect("patch restored after redo");
    assert_eq!(reloaded.modules.len(), 2);
    assert_eq!(reloaded.cables.len(), 1);
}

#[test]
fn w2_modular_rejects_invalid_patch_and_verifies_extension_isolation() {
    let mut project = Project::new(
        NonEmptyString::new("扩展隔离验证").expect("name"),
        default_timebase(),
    );
    for sibling in MODULAR_ISOLATED_SIBLING_KEYS {
        project
            .extra_fields
            .insert((*sibling).to_string(), serde_json::json!({ "ok": true }));
    }

    let desc = modular_cv_extension_descriptor();
    assert_eq!(desc.extension_key, MODULAR_CV_EXTENSION_KEY);
    let health_empty = modular_cv_health_check(&project);
    assert!(!health_empty.present);
    assert!(health_empty.checksum_valid);
    assert!(health_empty.plan_valid);
    assert!(health_empty.diagnostic.is_none());
    assert_eq!(
        health_empty.coexisting_other_keys.len(),
        MODULAR_ISOLATED_SIBLING_KEYS.len()
    );

    let history = HistoryConfig::new(16).expect("history");
    let registry = EmptyRegistry;
    let mut bus = TransactionBus::new(project, history, &registry).expect("bus");

    let mut invalid_patch = sample_valid_patch();
    invalid_patch.cables.insert(
        CableId(99),
        PatchCable {
            id: CableId(99),
            source_module: ModuleId(999),
            source_port: "missing".to_string(),
            target_module: ModuleId(2),
            target_port: "in".to_string(),
            attenuverter: 1.0,
            explicit_feedback_delay: false,
            muted: false,
        },
    );
    let bad_tx = Transaction {
        id: TransactionId::new(1002),
        actor: Actor::Human,
        label: NonEmptyString::new("无效跳线测试").expect("label"),
        commands: vec![Command::SetModularPatch {
            patch: Some(Box::new(invalid_patch)),
        }],
    };
    let err = bus
        .dispatch(bad_tx, &registry)
        .expect_err("invalid patch must fail");
    assert!(matches!(err, BusError::InvalidModularPatch(_)));

    let good_tx = Transaction {
        id: TransactionId::new(1003),
        actor: Actor::Human,
        label: NonEmptyString::new("写入有效补丁").expect("label"),
        commands: vec![Command::SetModularPatch {
            patch: Some(Box::new(sample_valid_patch())),
        }],
    };
    bus.dispatch(good_tx, &registry)
        .expect("commit valid patch");
    let health = modular_cv_health_check(&bus.snapshot());
    assert!(health.present);
    assert!(health.checksum_valid);
    assert!(health.plan_valid);
    assert_eq!(health.module_count, 2);
    assert_eq!(health.cable_count, 1);
    assert!(health.diagnostic.is_none());
    assert_eq!(
        health.coexisting_other_keys.len(),
        MODULAR_ISOLATED_SIBLING_KEYS.len()
    );
}
