#[path = "../src/workflow_macro_model/mod.rs"]
mod workflow_macro_model;

use std::collections::BTreeMap;

use workflow_macro_model::{
    BranchCondition, ConditionOp, FixedStepSlotTable, JumpRule, MacroExecutionMode, MacroStep,
    UndoGroupAction, WORKFLOW_MACRO_MAX_EDGES, WORKFLOW_MACRO_MAX_LABEL_LEN,
    WORKFLOW_MACRO_MAX_META_ENTRIES, WORKFLOW_MACRO_MAX_PARAMS, WORKFLOW_MACRO_MAX_STEPS,
    WORKFLOW_MACRO_MAX_UNDO_DEPTH, WORKFLOW_MACRO_SCHEMA_VERSION, WorkflowMacro,
    WorkflowMacroError, WorkflowMacroSpec, build_workflow_envelope, canonicalize_workflow,
    checksum_hex, decode_envelope_json, decode_workflow_json, encode_envelope_canonical_json,
    encode_workflow_canonical_json, hash_workflow_fnv1a64, validate_workflow_macro,
};

fn build_spec(macro_id: &str, name: &str, mode: MacroExecutionMode, entry_slot: usize) -> WorkflowMacroSpec {
    WorkflowMacroSpec {
        macro_id: macro_id.to_string(),
        name: name.to_string(),
        mode,
        entry_slot,
        metadata: BTreeMap::new(),
    }
}

fn build_step(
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

fn build_jump(key: &str, op: ConditionOp, operand: &str, target_slot: usize) -> JumpRule {
    JumpRule {
        condition: BranchCondition {
            key: key.to_string(),
            op,
            operand: operand.to_string(),
        },
        target_slot,
    }
}

fn reference_fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn has_cjk(text: &str) -> bool {
    text.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

#[test]
fn conditional_jump_undo_boundary_allows_aligned_targets() {
    let workflow_begin_target = WorkflowMacro {
        spec: build_spec("wf_begin_aligned", "对齐开启组跳转", MacroExecutionMode::Dag, 0),
        steps: vec![
            build_step(
                0,
                "入口判断",
                "check.flag",
                UndoGroupAction::None,
                Some(2),
                vec![build_jump("need_group", ConditionOp::IsTrue, "true", 1)],
            ),
            build_step(
                1,
                "开启分组",
                "undo.begin",
                UndoGroupAction::Begin {
                    group_name: "batch".to_string(),
                },
                Some(3),
                Vec::new(),
            ),
            build_step(2, "前置准备", "prep.run", UndoGroupAction::None, Some(1), Vec::new()),
            build_step(
                3,
                "闭合分组",
                "undo.end",
                UndoGroupAction::End {
                    group_name: "batch".to_string(),
                },
                None,
                Vec::new(),
            ),
        ],
    };

    let report_begin = validate_workflow_macro(&workflow_begin_target);
    assert!(report_begin.is_ok());
    if let Ok(report) = report_begin {
        assert_eq!(report.execution_order, vec![0, 2, 1, 3]);
        assert_eq!(report.max_undo_depth, 1);
        assert_eq!(report.undo_spans.len(), 1);
        assert_eq!(report.undo_spans[0].start_slot, 1);
        assert_eq!(report.undo_spans[0].end_slot, 3);
    }

    let workflow_inside_group = WorkflowMacro {
        spec: build_spec("wf_inside_aligned", "组内同深度跳转", MacroExecutionMode::Dag, 0),
        steps: vec![
            build_step(
                0,
                "开启主组",
                "undo.begin",
                UndoGroupAction::Begin {
                    group_name: "main_grp".to_string(),
                },
                Some(1),
                vec![
                    build_jump("fast_atomic", ConditionOp::Equals, "1", 2),
                    build_jump("skip_all", ConditionOp::IsFalse, "false", 3),
                ],
            ),
            build_step(1, "常规处理", "audio.gain", UndoGroupAction::None, Some(2), Vec::new()),
            build_step(
                2,
                "原子限幅",
                "fx.limit",
                UndoGroupAction::Atomic {
                    group_name: "limit_atom".to_string(),
                },
                Some(3),
                Vec::new(),
            ),
            build_step(
                3,
                "闭合主组",
                "undo.end",
                UndoGroupAction::End {
                    group_name: "main_grp".to_string(),
                },
                None,
                Vec::new(),
            ),
        ],
    };

    let report_inside = validate_workflow_macro(&workflow_inside_group);
    assert!(report_inside.is_ok());
    if let Ok(report) = report_inside {
        assert_eq!(report.step_count, 4);
        assert_eq!(report.edge_count, 5);
        assert_eq!(report.max_undo_depth, 2);
        assert_eq!(report.undo_spans.len(), 2);
    }

    let workflow_skip_atomic = WorkflowMacro {
        spec: build_spec("wf_skip_atomic", "跳过原子步骤", MacroExecutionMode::Dag, 0),
        steps: vec![
            build_step(
                0,
                "检测静音",
                "meter.silence",
                UndoGroupAction::None,
                Some(1),
                vec![build_jump("is_silent", ConditionOp::IsTrue, "true", 2)],
            ),
            build_step(
                1,
                "原子归一化",
                "audio.norm",
                UndoGroupAction::Atomic {
                    group_name: "norm".to_string(),
                },
                Some(2),
                Vec::new(),
            ),
            build_step(2, "收尾导出", "export.wav", UndoGroupAction::None, None, Vec::new()),
        ],
    };
    assert!(validate_workflow_macro(&workflow_skip_atomic).is_ok());
}

#[test]
fn conditional_jump_undo_boundary_rejects_cross_depth_jumps() {
    let jump_out = WorkflowMacro {
        spec: build_spec("wf_jump_out", "越界跳出分组", MacroExecutionMode::Dag, 0),
        steps: vec![
            build_step(
                0,
                "开启分组",
                "undo.begin",
                UndoGroupAction::Begin {
                    group_name: "outer".to_string(),
                },
                Some(1),
                vec![build_jump("abort", ConditionOp::IsTrue, "true", 2)],
            ),
            build_step(
                1,
                "闭合分组",
                "undo.end",
                UndoGroupAction::End {
                    group_name: "outer".to_string(),
                },
                Some(2),
                Vec::new(),
            ),
            build_step(2, "外部步骤", "done.ok", UndoGroupAction::None, None, Vec::new()),
        ],
    };
    assert_eq!(
        validate_workflow_macro(&jump_out),
        Err(WorkflowMacroError::UndoBoundaryCrossed { from: 0, to: 2 })
    );

    let jump_in = WorkflowMacro {
        spec: build_spec("wf_jump_in", "越界跳入分组", MacroExecutionMode::Dag, 0),
        steps: vec![
            build_step(
                0,
                "入口分流",
                "route.check",
                UndoGroupAction::None,
                Some(1),
                vec![build_jump("bypass_begin", ConditionOp::Exists, "", 2)],
            ),
            build_step(
                1,
                "开启分组",
                "undo.begin",
                UndoGroupAction::Begin {
                    group_name: "grp".to_string(),
                },
                Some(2),
                Vec::new(),
            ),
            build_step(2, "组内核心", "core.exec", UndoGroupAction::None, Some(3), Vec::new()),
            build_step(
                3,
                "闭合分组",
                "undo.end",
                UndoGroupAction::End {
                    group_name: "grp".to_string(),
                },
                None,
                Vec::new(),
            ),
        ],
    };
    assert_eq!(
        validate_workflow_macro(&jump_in),
        Err(WorkflowMacroError::UndoBoundaryCrossed { from: 0, to: 2 })
    );

    let jump_to_end_from_outside = WorkflowMacro {
        spec: build_spec("wf_jump_end", "外部跳至闭合点", MacroExecutionMode::Dag, 0),
        steps: vec![
            build_step(
                0,
                "外部分流",
                "route.out",
                UndoGroupAction::None,
                Some(1),
                vec![build_jump("jump_close", ConditionOp::NotEquals, "0", 2)],
            ),
            build_step(
                1,
                "开启分组",
                "undo.begin",
                UndoGroupAction::Begin {
                    group_name: "grp".to_string(),
                },
                Some(2),
                Vec::new(),
            ),
            build_step(
                2,
                "闭合分组",
                "undo.end",
                UndoGroupAction::End {
                    group_name: "grp".to_string(),
                },
                None,
                Vec::new(),
            ),
        ],
    };
    assert_eq!(
        validate_workflow_macro(&jump_to_end_from_outside),
        Err(WorkflowMacroError::UndoBoundaryCrossed { from: 0, to: 2 })
    );

    let nested_cross = WorkflowMacro {
        spec: build_spec("wf_nested_cross", "嵌套跨层跳转", MacroExecutionMode::Dag, 0),
        steps: vec![
            build_step(
                0,
                "外层开启",
                "undo.outer_begin",
                UndoGroupAction::Begin {
                    group_name: "outer".to_string(),
                },
                Some(1),
                Vec::new(),
            ),
            build_step(
                1,
                "内层开启",
                "undo.inner_begin",
                UndoGroupAction::Begin {
                    group_name: "inner".to_string(),
                },
                Some(2),
                vec![build_jump("escape_inner", ConditionOp::LessThan, "0", 3)],
            ),
            build_step(
                2,
                "内层闭合",
                "undo.inner_end",
                UndoGroupAction::End {
                    group_name: "inner".to_string(),
                },
                Some(3),
                Vec::new(),
            ),
            build_step(3, "外层节点", "outer.step", UndoGroupAction::None, Some(4), Vec::new()),
            build_step(
                4,
                "外层闭合",
                "undo.outer_end",
                UndoGroupAction::End {
                    group_name: "outer".to_string(),
                },
                None,
                Vec::new(),
            ),
        ],
    };
    assert_eq!(
        validate_workflow_macro(&nested_cross),
        Err(WorkflowMacroError::UndoBoundaryCrossed { from: 1, to: 3 })
    );
}

#[test]
fn btreemap_canonical_json_is_deterministic_and_roundtrips() {
    let mut meta_forward = BTreeMap::new();
    meta_forward.insert("alpha".to_string(), "1".to_string());
    meta_forward.insert("beta".to_string(), "2".to_string());
    meta_forward.insert("zeta".to_string(), "中文字段".to_string());

    let mut meta_reverse = BTreeMap::new();
    meta_reverse.insert("zeta".to_string(), "中文字段".to_string());
    meta_reverse.insert("beta".to_string(), "2".to_string());
    meta_reverse.insert("alpha".to_string(), "1".to_string());

    let mut params_a = BTreeMap::new();
    params_a.insert("a_gain".to_string(), "-3.5".to_string());
    params_a.insert("m_mode".to_string(), "true_peak".to_string());
    params_a.insert("z_note".to_string(), "母带".to_string());

    let mut params_b = BTreeMap::new();
    params_b.insert("z_note".to_string(), "母带".to_string());
    params_b.insert("m_mode".to_string(), "true_peak".to_string());
    params_b.insert("a_gain".to_string(), "-3.5".to_string());

    let ops = [
        ConditionOp::Equals,
        ConditionOp::NotEquals,
        ConditionOp::GreaterThan,
        ConditionOp::LessThan,
        ConditionOp::IsTrue,
        ConditionOp::IsFalse,
        ConditionOp::Exists,
    ];
    let mut jumps = Vec::new();
    for (idx, op) in ops.iter().enumerate() {
        jumps.push(build_jump(&format!("k{idx}"), *op, "val", 12));
    }
    let single_jump = vec![jumps[0].clone()];

    let s0_a = MacroStep {
        slot_index: 0,
        label: "入口检测".to_string(),
        command_id: "scan.init".to_string(),
        params: params_a,
        enabled: true,
        undo_action: UndoGroupAction::None,
        next_slot: Some(3),
        conditional_jumps: single_jump.clone(),
    };
    let s0_b = MacroStep {
        params: params_b,
        ..s0_a.clone()
    };
    let s3 = build_step(3, "中段处理", "dsp.eq", UndoGroupAction::None, Some(7), Vec::new());
    let mut s7 = build_step(
        7,
        "禁用步骤",
        "dsp.bypass",
        UndoGroupAction::Atomic {
            group_name: "atom".to_string(),
        },
        Some(12),
        Vec::new(),
    );
    s7.enabled = false;
    let s12 = build_step(12, "最终导出", "export.flac", UndoGroupAction::None, None, Vec::new());

    let wf_unordered = WorkflowMacro {
        spec: WorkflowMacroSpec {
            macro_id: "macro_canon".to_string(),
            name: "规范化往返测试".to_string(),
            mode: MacroExecutionMode::Dag,
            entry_slot: 0,
            metadata: meta_reverse,
        },
        steps: vec![s12.clone(), s3.clone(), s7.clone(), s0_b],
    };

    let wf_ordered = WorkflowMacro {
        spec: WorkflowMacroSpec {
            macro_id: "macro_canon".to_string(),
            name: "规范化往返测试".to_string(),
            mode: MacroExecutionMode::Dag,
            entry_slot: 0,
            metadata: meta_forward,
        },
        steps: vec![s0_a, s3, s7, s12],
    };

    let json_1 = encode_workflow_canonical_json(&wf_unordered);
    let json_2 = encode_workflow_canonical_json(&wf_ordered);
    assert!(json_1.is_ok());
    assert_eq!(json_1, json_2);

    if let Ok(raw) = json_1 {
        let pos_alpha = raw.find("\"alpha\"");
        let pos_beta = raw.find("\"beta\"");
        let pos_zeta = raw.find("\"zeta\"");
        assert!(pos_alpha < pos_beta && pos_beta < pos_zeta);

        let pos_gain = raw.find("\"a_gain\"");
        let pos_mode = raw.find("\"m_mode\"");
        let pos_note = raw.find("\"z_note\"");
        assert!(pos_gain < pos_mode && pos_mode < pos_note);

        let decoded = decode_workflow_json(&raw);
        assert!(decoded.is_ok());
        if let Ok(wf) = decoded {
            let slots: Vec<usize> = wf.steps.iter().map(|step| step.slot_index).collect();
            assert_eq!(slots, vec![0, 3, 7, 12]);
            assert!(!wf.steps[2].enabled);
            assert_eq!(encode_workflow_canonical_json(&wf), Ok(raw));
        }
    }

    let mut condition_wf = wf_ordered.clone();
    condition_wf.steps[0].conditional_jumps = ops
        .iter()
        .enumerate()
        .map(|(idx, op)| build_jump(&format!("c{idx}"), *op, "x", 12))
        .collect();
    let cond_json = encode_workflow_canonical_json(&condition_wf);
    assert!(cond_json.is_ok());
    if let Ok(raw_cond) = cond_json {
        let back = serde_json::from_str::<WorkflowMacro>(&raw_cond);
        assert!(back.is_ok());
        if let Ok(parsed) = back {
            let parsed_ops: Vec<ConditionOp> = parsed.steps[0]
                .conditional_jumps
                .iter()
                .map(|rule| rule.condition.op)
                .collect();
            assert_eq!(parsed_ops, ops.to_vec());
        }
    }
}

#[test]
fn fnv1a_envelope_matches_reference_and_detects_tampering() {
    let mut wf_a = WorkflowMacro {
        spec: build_spec("wf_fnv", "校验封套测试", MacroExecutionMode::Dag, 0),
        steps: vec![
            build_step(5, "终点", "export.wav", UndoGroupAction::None, None, Vec::new()),
            build_step(0, "起点", "project.open", UndoGroupAction::None, Some(5), Vec::new()),
        ],
    };
    wf_a.spec.metadata.insert("z_key".to_string(), "尾".to_string());
    wf_a.spec.metadata.insert("a_key".to_string(), "头".to_string());

    let mut wf_b = WorkflowMacro {
        spec: build_spec("wf_fnv", "校验封套测试", MacroExecutionMode::Dag, 0),
        steps: vec![
            build_step(0, "起点", "project.open", UndoGroupAction::None, Some(5), Vec::new()),
            build_step(5, "终点", "export.wav", UndoGroupAction::None, None, Vec::new()),
        ],
    };
    wf_b.spec.metadata.insert("a_key".to_string(), "头".to_string());
    wf_b.spec.metadata.insert("z_key".to_string(), "尾".to_string());

    let canonical_json = encode_workflow_canonical_json(&wf_a);
    assert!(canonical_json.is_ok());
    let actual_hash = hash_workflow_fnv1a64(&wf_a);
    let actual_hex = checksum_hex(&wf_a);
    assert_eq!(actual_hash, hash_workflow_fnv1a64(&wf_b));
    assert_eq!(actual_hex, checksum_hex(&wf_b));

    if let (Ok(raw), Ok(hash), Ok(hex)) = (canonical_json, actual_hash, actual_hex.clone()) {
        let expected = reference_fnv1a64(raw.as_bytes());
        assert_eq!(hash, expected);
        assert_eq!(hex, format!("{expected:016x}"));
        assert_eq!(hex.len(), 16);
    }

    let mut wf_mutated = wf_b.clone();
    wf_mutated.steps[1].label = "终点已改".to_string();
    assert_ne!(checksum_hex(&wf_mutated), actual_hex);

    let env_a = build_workflow_envelope(&wf_a);
    let env_b = build_workflow_envelope(&wf_b);
    assert!(env_a.is_ok());
    assert_eq!(env_a, env_b);

    if let Ok(env) = env_a {
        assert_eq!(env.schema_version, WORKFLOW_MACRO_SCHEMA_VERSION);
        let encoded = encode_envelope_canonical_json(&env);
        assert!(encoded.is_ok());
        if let Ok(raw_env) = encoded {
            assert_eq!(decode_envelope_json(&raw_env), Ok(env.clone()));

            let tampered_payload = raw_env.replace("project.open", "project.evil");
            let tampered_res = decode_envelope_json(&tampered_payload);
            assert!(matches!(
                tampered_res,
                Err(WorkflowMacroError::ChecksumMismatch { .. })
            ));
        }

        let mut bad_sum = env.clone();
        bad_sum.checksum_hex = "0123456789abcdef".to_string();
        if let Ok(raw_bad) = encode_envelope_canonical_json(&bad_sum) {
            assert_eq!(
                decode_envelope_json(&raw_bad),
                Err(WorkflowMacroError::ChecksumMismatch {
                    want: "0123456789abcdef".to_string(),
                    got: env.checksum_hex,
                })
            );
        }
    }

    assert_eq!(
        decode_envelope_json(r#"{"checksum_hex":"0000000000000000","workflow":{}}"#),
        Err(WorkflowMacroError::MissingSchemaVersion)
    );
    assert_eq!(
        decode_envelope_json(r#"{"schema_version":"1","checksum_hex":"0000000000000000","workflow":{}}"#),
        Err(WorkflowMacroError::MissingSchemaVersion)
    );
    assert_eq!(
        decode_envelope_json(r#"{"schema_version":0,"checksum_hex":"0000000000000000","workflow":{}}"#),
        Err(WorkflowMacroError::UnsupportedSchemaVersion {
            found: 0,
            max_supported: WORKFLOW_MACRO_SCHEMA_VERSION,
        })
    );
    assert_eq!(
        decode_envelope_json(r#"{"schema_version":2,"checksum_hex":"0000000000000000","workflow":{}}"#),
        Err(WorkflowMacroError::UnsupportedSchemaVersion {
            found: 2,
            max_supported: WORKFLOW_MACRO_SCHEMA_VERSION,
        })
    );
    assert_eq!(
        decode_envelope_json(r#"{"schema_version":5000000000,"checksum_hex":"0000000000000000","workflow":{}}"#),
        Err(WorkflowMacroError::UnsupportedSchemaVersion {
            found: u32::MAX,
            max_supported: WORKFLOW_MACRO_SCHEMA_VERSION,
        })
    );
    assert!(matches!(
        decode_envelope_json("{invalid"),
        Err(WorkflowMacroError::Deserialization { .. })
    ));
}

#[test]
fn reachability_limits_and_duplicate_edge_validation() {
    let wf_island = WorkflowMacro {
        spec: build_spec("wf_island", "孤立步骤可达性", MacroExecutionMode::Dag, 5),
        steps: vec![
            build_step(5, "入口", "cmd.entry", UndoGroupAction::None, Some(8), Vec::new()),
            build_step(8, "后续", "cmd.next", UndoGroupAction::None, None, Vec::new()),
            build_step(2, "孤岛甲", "cmd.a", UndoGroupAction::None, Some(9), Vec::new()),
            build_step(9, "孤岛乙", "cmd.b", UndoGroupAction::None, None, Vec::new()),
        ],
    };
    let report = validate_workflow_macro(&wf_island);
    assert!(report.is_ok());
    if let Ok(ok) = report {
        assert_eq!(ok.reachable_slots, vec![5, 8]);
        assert_eq!(ok.unreachable_slots, vec![2, 9]);
    }

    let dup_edge = WorkflowMacro {
        spec: build_spec("wf_dup_edge", "重复连线", MacroExecutionMode::Dag, 0),
        steps: vec![
            build_step(
                0,
                "重复",
                "cmd.a",
                UndoGroupAction::None,
                Some(1),
                vec![build_jump("dup", ConditionOp::IsTrue, "true", 1)],
            ),
            build_step(1, "终点", "cmd.b", UndoGroupAction::None, None, Vec::new()),
        ],
    };
    assert_eq!(
        validate_workflow_macro(&dup_edge),
        Err(WorkflowMacroError::DuplicateEdge { from: 0, to: 1 })
    );

    let mut max_steps = Vec::new();
    for i in 0..WORKFLOW_MACRO_MAX_STEPS {
        let next = if i + 1 < WORKFLOW_MACRO_MAX_STEPS {
            Some(i + 1)
        } else {
            None
        };
        max_steps.push(build_step(i, "步骤", "cmd.step", UndoGroupAction::None, next, Vec::new()));
    }
    let wf_max = WorkflowMacro {
        spec: build_spec("wf_max", "满槽位测试", MacroExecutionMode::Sequence, 0),
        steps: max_steps.clone(),
    };
    assert!(validate_workflow_macro(&wf_max).is_ok());

    let canonical = canonicalize_workflow(&wf_max);
    assert!(canonical.is_ok());
    if let Ok(c) = canonical {
        assert_eq!(c.steps.len(), WORKFLOW_MACRO_MAX_STEPS);
    }

    max_steps.push(build_step(0, "溢出", "cmd.over", UndoGroupAction::None, None, Vec::new()));
    assert_eq!(
        FixedStepSlotTable::from_steps(&max_steps),
        Err(WorkflowMacroError::TooManySteps {
            count: WORKFLOW_MACRO_MAX_STEPS + 1,
            max: WORKFLOW_MACRO_MAX_STEPS,
        })
    );

    let mut wf_meta = WorkflowMacro {
        spec: build_spec("wf_meta", "元数据上限", MacroExecutionMode::Sequence, 0),
        steps: vec![build_step(0, "单步", "cmd.one", UndoGroupAction::None, None, Vec::new())],
    };
    for i in 0..=WORKFLOW_MACRO_MAX_META_ENTRIES {
        wf_meta.spec.metadata.insert(format!("k{i}"), "v".to_string());
    }
    assert_eq!(
        validate_workflow_macro(&wf_meta),
        Err(WorkflowMacroError::TooManyMetaEntries {
            count: WORKFLOW_MACRO_MAX_META_ENTRIES + 1,
            max: WORKFLOW_MACRO_MAX_META_ENTRIES,
        })
    );

    let mut step_params = build_step(0, "参数上限", "cmd.one", UndoGroupAction::None, None, Vec::new());
    for i in 0..=WORKFLOW_MACRO_MAX_PARAMS {
        step_params.params.insert(format!("p{i}"), "v".to_string());
    }
    let wf_params = WorkflowMacro {
        spec: build_spec("wf_params", "参数超限测试", MacroExecutionMode::Sequence, 0),
        steps: vec![step_params],
    };
    assert_eq!(
        validate_workflow_macro(&wf_params),
        Err(WorkflowMacroError::TooManyParams {
            step_index: 0,
            count: WORKFLOW_MACRO_MAX_PARAMS + 1,
            max: WORKFLOW_MACRO_MAX_PARAMS,
        })
    );

    let mut edge_steps = Vec::new();
    for i in 0..20 {
        let mut jumps = Vec::new();
        for target in (i + 1)..20 {
            jumps.push(build_jump(&format!("e{i}_{target}"), ConditionOp::Exists, "", target));
        }
        edge_steps.push(build_step(i, "多连线", "cmd.fan", UndoGroupAction::None, None, jumps));
    }
    let wf_edges = WorkflowMacro {
        spec: build_spec("wf_edges", "连线超限", MacroExecutionMode::Dag, 0),
        steps: edge_steps,
    };
    assert!(matches!(
        validate_workflow_macro(&wf_edges),
        Err(WorkflowMacroError::TooManyEdges {
            max: WORKFLOW_MACRO_MAX_EDGES,
            ..
        })
    ));

    let empty_wf = WorkflowMacro {
        spec: build_spec("wf_empty", "空流程", MacroExecutionMode::Sequence, 0),
        steps: Vec::new(),
    };
    assert_eq!(
        validate_workflow_macro(&empty_wf),
        Err(WorkflowMacroError::EmptyWorkflow)
    );

    let over_label = "标".repeat(WORKFLOW_MACRO_MAX_LABEL_LEN + 1);
    let bad_label_wf = WorkflowMacro {
        spec: build_spec("wf_label", "标签超长", MacroExecutionMode::Sequence, 0),
        steps: vec![build_step(0, &over_label, "cmd.one", UndoGroupAction::None, None, Vec::new())],
    };
    assert!(matches!(
        validate_workflow_macro(&bad_label_wf),
        Err(WorkflowMacroError::InvalidLabel { index: 0, .. })
    ));

    let bad_cond_wf = WorkflowMacro {
        spec: build_spec("wf_cond", "条件键为空", MacroExecutionMode::Dag, 0),
        steps: vec![
            build_step(
                0,
                "入口",
                "cmd.one",
                UndoGroupAction::None,
                None,
                vec![build_jump("   ", ConditionOp::IsTrue, "true", 1)],
            ),
            build_step(1, "终点", "cmd.two", UndoGroupAction::None, None, Vec::new()),
        ],
    };
    assert!(matches!(
        validate_workflow_macro(&bad_cond_wf),
        Err(WorkflowMacroError::InvalidConditionKey { index: 0, .. })
    ));

    let bad_undo_name_wf = WorkflowMacro {
        spec: build_spec("wf_undo_name", "分组名为空", MacroExecutionMode::Sequence, 0),
        steps: vec![build_step(
            0,
            "入口",
            "cmd.one",
            UndoGroupAction::Atomic {
                group_name: " ".to_string(),
            },
            None,
            Vec::new(),
        )],
    };
    assert!(matches!(
        validate_workflow_macro(&bad_undo_name_wf),
        Err(WorkflowMacroError::InvalidUndoGroupName { slot: 0, .. })
    ));

    let dup_slot = FixedStepSlotTable::from_steps(&[
        build_step(2, "甲", "cmd.a", UndoGroupAction::None, None, Vec::new()),
        build_step(2, "乙", "cmd.b", UndoGroupAction::None, None, Vec::new()),
    ]);
    assert_eq!(dup_slot, Err(WorkflowMacroError::DuplicateSlotIndex { index: 2 }));
}

#[test]
fn all_error_messages_are_simplified_chinese() {
    let samples = vec![
        WorkflowMacroError::InvalidMacroId {
            reason: "不能为空".to_string(),
        },
        WorkflowMacroError::InvalidMacroName {
            reason: "不能为空".to_string(),
        },
        WorkflowMacroError::EmptyWorkflow,
        WorkflowMacroError::TooManySteps { count: 65, max: 64 },
        WorkflowMacroError::TooManyEdges { count: 129, max: 128 },
        WorkflowMacroError::TooManyMetaEntries { count: 33, max: 32 },
        WorkflowMacroError::TooManyParams {
            step_index: 0,
            count: 17,
            max: 16,
        },
        WorkflowMacroError::InvalidSlotIndex { index: 64, max: 64 },
        WorkflowMacroError::DuplicateSlotIndex { index: 1 },
        WorkflowMacroError::StepSlotOccupied { index: 1 },
        WorkflowMacroError::StepSlotEmpty { index: 1 },
        WorkflowMacroError::InvalidLabel {
            index: 0,
            reason: "不能为空".to_string(),
        },
        WorkflowMacroError::InvalidCommandId {
            index: 0,
            reason: "不能为空".to_string(),
        },
        WorkflowMacroError::InvalidConditionKey {
            index: 0,
            reason: "不能为空".to_string(),
        },
        WorkflowMacroError::InvalidJumpTarget {
            from: 0,
            target: 2,
            reason: "目标槽位为空".to_string(),
        },
        WorkflowMacroError::SelfLoopNotAllowed { slot: 0 },
        WorkflowMacroError::DuplicateEdge { from: 0, to: 1 },
        WorkflowMacroError::CycleDetected { slot: 0 },
        WorkflowMacroError::UndoDepthExceeded {
            slot: 8,
            depth: 9,
            max: WORKFLOW_MACRO_MAX_UNDO_DEPTH,
        },
        WorkflowMacroError::UndoGroupUnderflow { slot: 0 },
        WorkflowMacroError::UnclosedUndoGroup { open_count: 1 },
        WorkflowMacroError::UndoGroupMismatch {
            slot: 1,
            open_group: "甲".to_string(),
            close_group: "乙".to_string(),
        },
        WorkflowMacroError::InvalidUndoGroupName {
            slot: 0,
            reason: "不能为空".to_string(),
        },
        WorkflowMacroError::UndoBoundaryCrossed { from: 0, to: 2 },
        WorkflowMacroError::MissingSchemaVersion,
        WorkflowMacroError::UnsupportedSchemaVersion {
            found: 2,
            max_supported: WORKFLOW_MACRO_SCHEMA_VERSION,
        },
        WorkflowMacroError::ChecksumMismatch {
            want: "aaaa".to_string(),
            got: "bbbb".to_string(),
        },
        WorkflowMacroError::Serialization {
            message: "模拟".to_string(),
        },
        WorkflowMacroError::Deserialization {
            message: "模拟".to_string(),
        },
    ];

    assert_eq!(samples.len(), 29);

    let traditional_only = [
        '無', '為', '錯', '誤', '連', '線', '檢', '測', '閉', '劃', '標', '識', '組', '數',
        '個', '與', '應', '實', '際', '當', '體', '對', '開', '啟', '進', '驗', '構', '異',
    ];

    for err in samples {
        let msg = err.to_string();
        assert!(!msg.trim().is_empty());
        assert!(has_cjk(&msg), "错误文案缺少中文：{msg}");
        for ch in traditional_only {
            assert!(!msg.contains(ch), "错误文案包含繁体字 {ch}：{msg}");
        }
    }
}
