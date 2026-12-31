use std::collections::BTreeMap;

use super::{
    BranchCondition, ConditionOp, FixedStepSlotTable, JumpRule, MacroExecutionMode, MacroStep,
    UndoGroupAction, WORKFLOW_MACRO_MAX_STEPS, WORKFLOW_MACRO_MAX_UNDO_DEPTH,
    WORKFLOW_MACRO_SCHEMA_VERSION, WorkflowMacro, WorkflowMacroError, WorkflowMacroSpec,
    build_workflow_envelope, checksum_hex, decode_envelope_json, decode_workflow_json,
    encode_envelope_canonical_json, encode_workflow_canonical_json, validate_workflow_macro,
};

fn make_step(
    slot_index: usize,
    label: &str,
    command_id: &str,
    undo_action: UndoGroupAction,
    next_slot: Option<usize>,
    conditional_jumps: Vec<JumpRule>,
) -> MacroStep {
    MacroStep {
        slot_index,
        label: label.to_string(),
        command_id: command_id.to_string(),
        params: BTreeMap::new(),
        enabled: true,
        undo_action,
        next_slot,
        conditional_jumps,
    }
}

fn make_spec(mode: MacroExecutionMode, entry_slot: usize) -> WorkflowMacroSpec {
    WorkflowMacroSpec {
        macro_id: "macro_bounce_master".to_string(),
        name: "导出母带宏".to_string(),
        mode,
        entry_slot,
        metadata: BTreeMap::new(),
    }
}

fn make_condition(key: &str, op: ConditionOp, operand: &str) -> BranchCondition {
    BranchCondition {
        key: key.to_string(),
        op,
        operand: operand.to_string(),
    }
}

#[test]
fn fixed_slot_table_capacity_and_operations() {
    let mut table = FixedStepSlotTable::new();
    assert_eq!(table.capacity(), WORKFLOW_MACRO_MAX_STEPS);
    assert_eq!(table.occupied_count(), 0);
    assert_eq!(table.free_count(), WORKFLOW_MACRO_MAX_STEPS);

    let step = make_step(0, "准备工程", "project.prepare", UndoGroupAction::None, None, Vec::new());
    assert!(table.insert(step.clone()).is_ok());
    assert_eq!(table.occupied_count(), 1);
    assert_eq!(table.free_count(), WORKFLOW_MACRO_MAX_STEPS - 1);
    assert!(table.contains(0));
    assert_eq!(table.get(0), Ok(&step));
    assert_eq!(
        table.insert(step.clone()),
        Err(WorkflowMacroError::StepSlotOccupied { index: 0 })
    );
    assert_eq!(
        table.get(WORKFLOW_MACRO_MAX_STEPS),
        Err(WorkflowMacroError::InvalidSlotIndex {
            index: WORKFLOW_MACRO_MAX_STEPS,
            max: WORKFLOW_MACRO_MAX_STEPS,
        })
    );
    assert_eq!(table.remove(0), Ok(step));
    assert_eq!(
        table.remove(0),
        Err(WorkflowMacroError::StepSlotEmpty { index: 0 })
    );
}

#[test]
fn valid_sequence_with_nested_undo_groups() {
    let workflow = WorkflowMacro {
        spec: make_spec(MacroExecutionMode::Sequence, 0),
        steps: vec![
            make_step(
                0,
                "开始总组",
                "undo.open_outer",
                UndoGroupAction::Begin {
                    group_name: "outer".to_string(),
                },
                Some(1),
                Vec::new(),
            ),
            make_step(
                1,
                "原子归一化",
                "audio.normalize",
                UndoGroupAction::Atomic {
                    group_name: "normalize".to_string(),
                },
                Some(2),
                Vec::new(),
            ),
            make_step(
                2,
                "结束总组",
                "undo.close_outer",
                UndoGroupAction::End {
                    group_name: "outer".to_string(),
                },
                None,
                Vec::new(),
            ),
        ],
    };

    let report = validate_workflow_macro(&workflow);
    assert!(report.is_ok());
    if let Ok(ok_report) = report {
        assert_eq!(ok_report.step_count, 3);
        assert_eq!(ok_report.edge_count, 2);
        assert_eq!(ok_report.execution_order, vec![0, 1, 2]);
        assert_eq!(ok_report.reachable_slots, vec![0, 1, 2]);
        assert!(ok_report.unreachable_slots.is_empty());
        assert_eq!(ok_report.undo_spans.len(), 2);
        assert_eq!(ok_report.max_undo_depth, 2);
    }
}

#[test]
fn rejects_conditional_jump_in_sequence_mode() {
    let workflow = WorkflowMacro {
        spec: make_spec(MacroExecutionMode::Sequence, 0),
        steps: vec![
            make_step(
                0,
                "检测峰值",
                "meter.peak",
                UndoGroupAction::None,
                None,
                vec![JumpRule {
                    condition: make_condition("peak_db", ConditionOp::GreaterThan, "-1.0"),
                    target_slot: 1,
                }],
            ),
            make_step(1, "限幅处理", "fx.limiter", UndoGroupAction::None, None, Vec::new()),
        ],
    };

    assert!(matches!(
        validate_workflow_macro(&workflow),
        Err(WorkflowMacroError::InvalidJumpTarget {
            from: 0,
            target: 1,
            ..
        })
    ));
}

#[test]
fn valid_dag_conditional_branch_and_canonical_json_roundtrip() {
    let mut params_a = BTreeMap::new();
    params_a.insert("threshold".to_string(), "-1.0".to_string());
    params_a.insert("ceiling".to_string(), "-0.3".to_string());

    let mut meta_a = BTreeMap::new();
    meta_a.insert("author".to_string(), "unbound".to_string());
    meta_a.insert("category".to_string(), "mastering".to_string());

    let mut meta_b = BTreeMap::new();
    meta_b.insert("category".to_string(), "mastering".to_string());
    meta_b.insert("author".to_string(), "unbound".to_string());

    let step0 = MacroStep {
        slot_index: 0,
        label: "检测响度".to_string(),
        command_id: "loudness.scan".to_string(),
        params: params_a,
        enabled: true,
        undo_action: UndoGroupAction::None,
        next_slot: Some(2),
        conditional_jumps: vec![JumpRule {
            condition: make_condition("lufs", ConditionOp::GreaterThan, "-14.0"),
            target_slot: 1,
        }],
    };
    let step1 = make_step(1, "挂载限幅器", "fx.limit", UndoGroupAction::None, Some(2), Vec::new());
    let step2 = make_step(2, "导出文件", "export.wav", UndoGroupAction::None, None, Vec::new());

    let workflow_a = WorkflowMacro {
        spec: WorkflowMacroSpec {
            macro_id: "dag_master".to_string(),
            name: "条件母带流程".to_string(),
            mode: MacroExecutionMode::Dag,
            entry_slot: 0,
            metadata: meta_a,
        },
        steps: vec![step2.clone(), step0.clone(), step1.clone()],
    };
    let workflow_b = WorkflowMacro {
        spec: WorkflowMacroSpec {
            macro_id: "dag_master".to_string(),
            name: "条件母带流程".to_string(),
            mode: MacroExecutionMode::Dag,
            entry_slot: 0,
            metadata: meta_b,
        },
        steps: vec![step0, step1, step2],
    };

    let json_a = encode_workflow_canonical_json(&workflow_a);
    let json_b = encode_workflow_canonical_json(&workflow_b);
    assert_eq!(json_a, json_b);
    assert_eq!(checksum_hex(&workflow_a), checksum_hex(&workflow_b));

    if let Ok(raw) = json_a {
        let decoded = decode_workflow_json(&raw);
        assert!(decoded.is_ok());
        if let Ok(wf) = decoded {
            assert_eq!(wf.steps.iter().map(|s| s.slot_index).collect::<Vec<_>>(), vec![0, 1, 2]);
        }
    }

    let envelope = build_workflow_envelope(&workflow_a);
    assert!(envelope.is_ok());
    if let Ok(env) = envelope {
        assert_eq!(env.schema_version, WORKFLOW_MACRO_SCHEMA_VERSION);
        let encoded_env = encode_envelope_canonical_json(&env);
        assert!(encoded_env.is_ok());
        if let Ok(raw_env) = encoded_env {
            let decoded_env = decode_envelope_json(&raw_env);
            assert_eq!(decoded_env, Ok(env));
        }
    }
}

#[test]
fn detects_cycle_and_self_loop() {
    let self_loop = WorkflowMacro {
        spec: make_spec(MacroExecutionMode::Dag, 0),
        steps: vec![make_step(0, "自循环", "noop", UndoGroupAction::None, Some(0), Vec::new())],
    };
    assert_eq!(
        validate_workflow_macro(&self_loop),
        Err(WorkflowMacroError::SelfLoopNotAllowed { slot: 0 })
    );

    let cycle = WorkflowMacro {
        spec: make_spec(MacroExecutionMode::Dag, 0),
        steps: vec![
            make_step(0, "步骤零", "cmd.a", UndoGroupAction::None, Some(1), Vec::new()),
            make_step(1, "步骤一", "cmd.b", UndoGroupAction::None, Some(0), Vec::new()),
        ],
    };
    assert_eq!(
        validate_workflow_macro(&cycle),
        Err(WorkflowMacroError::CycleDetected { slot: 0 })
    );
}

#[test]
fn validates_undo_group_errors_and_depth_limit() {
    let unclosed = WorkflowMacro {
        spec: make_spec(MacroExecutionMode::Sequence, 0),
        steps: vec![make_step(
            0,
            "开启组",
            "cmd.a",
            UndoGroupAction::Begin {
                group_name: "g1".to_string(),
            },
            None,
            Vec::new(),
        )],
    };
    assert_eq!(
        validate_workflow_macro(&unclosed),
        Err(WorkflowMacroError::UnclosedUndoGroup { open_count: 1 })
    );

    let underflow = WorkflowMacro {
        spec: make_spec(MacroExecutionMode::Sequence, 0),
        steps: vec![make_step(
            0,
            "多关闭",
            "cmd.a",
            UndoGroupAction::End {
                group_name: "g1".to_string(),
            },
            None,
            Vec::new(),
        )],
    };
    assert_eq!(
        validate_workflow_macro(&underflow),
        Err(WorkflowMacroError::UndoGroupUnderflow { slot: 0 })
    );

    let mismatch = WorkflowMacro {
        spec: make_spec(MacroExecutionMode::Sequence, 0),
        steps: vec![
            make_step(
                0,
                "开甲",
                "cmd.a",
                UndoGroupAction::Begin {
                    group_name: "甲".to_string(),
                },
                Some(1),
                Vec::new(),
            ),
            make_step(
                1,
                "关乙",
                "cmd.b",
                UndoGroupAction::End {
                    group_name: "乙".to_string(),
                },
                None,
                Vec::new(),
            ),
        ],
    };
    assert_eq!(
        validate_workflow_macro(&mismatch),
        Err(WorkflowMacroError::UndoGroupMismatch {
            slot: 1,
            open_group: "甲".to_string(),
            close_group: "乙".to_string(),
        })
    );

    let mut deep_steps = Vec::new();
    for i in 0..=WORKFLOW_MACRO_MAX_UNDO_DEPTH {
        let next = if i < WORKFLOW_MACRO_MAX_UNDO_DEPTH {
            Some(i + 1)
        } else {
            None
        };
        deep_steps.push(make_step(
            i,
            "深层开启",
            "cmd.deep",
            UndoGroupAction::Begin {
                group_name: format!("g{i}"),
            },
            next,
            Vec::new(),
        ));
    }
    let deep = WorkflowMacro {
        spec: make_spec(MacroExecutionMode::Sequence, 0),
        steps: deep_steps,
    };
    assert_eq!(
        validate_workflow_macro(&deep),
        Err(WorkflowMacroError::UndoDepthExceeded {
            slot: WORKFLOW_MACRO_MAX_UNDO_DEPTH,
            depth: WORKFLOW_MACRO_MAX_UNDO_DEPTH + 1,
            max: WORKFLOW_MACRO_MAX_UNDO_DEPTH,
        })
    );
}

#[test]
fn rejects_undo_boundary_cross_jump() {
    let workflow = WorkflowMacro {
        spec: make_spec(MacroExecutionMode::Dag, 0),
        steps: vec![
            make_step(
                0,
                "进入组",
                "cmd.begin",
                UndoGroupAction::Begin {
                    group_name: "grp".to_string(),
                },
                Some(1),
                vec![JumpRule {
                    condition: make_condition("skip", ConditionOp::IsTrue, "true"),
                    target_slot: 2,
                }],
            ),
            make_step(
                1,
                "闭合组",
                "cmd.end",
                UndoGroupAction::End {
                    group_name: "grp".to_string(),
                },
                Some(2),
                Vec::new(),
            ),
            make_step(2, "组外收尾", "cmd.done", UndoGroupAction::None, None, Vec::new()),
        ],
    };

    assert_eq!(
        validate_workflow_macro(&workflow),
        Err(WorkflowMacroError::UndoBoundaryCrossed { from: 0, to: 2 })
    );
}

#[test]
fn envelope_rejects_bad_schema_and_checksum() {
    let bad_missing = r#"{"checksum_hex":"0000000000000000","workflow":{}}"#;
    assert_eq!(
        decode_envelope_json(bad_missing),
        Err(WorkflowMacroError::MissingSchemaVersion)
    );

    let bad_version = r#"{"schema_version":99,"checksum_hex":"0000000000000000","workflow":{}}"#;
    assert_eq!(
        decode_envelope_json(bad_version),
        Err(WorkflowMacroError::UnsupportedSchemaVersion {
            found: 99,
            max_supported: WORKFLOW_MACRO_SCHEMA_VERSION,
        })
    );

    let workflow = WorkflowMacro {
        spec: make_spec(MacroExecutionMode::Sequence, 0),
        steps: vec![make_step(0, "单步", "cmd.one", UndoGroupAction::None, None, Vec::new())],
    };
    let env = build_workflow_envelope(&workflow);
    assert!(env.is_ok());
    if let Ok(mut ok_env) = env {
        let original = ok_env.checksum_hex.clone();
        ok_env.checksum_hex = "deadbeefdeadbeef".to_string();
        if let Ok(raw) = encode_envelope_canonical_json(&ok_env) {
            assert_eq!(
                decode_envelope_json(&raw),
                Err(WorkflowMacroError::ChecksumMismatch {
                    want: "deadbeefdeadbeef".to_string(),
                    got: original,
                })
            );
        }
    }
}
