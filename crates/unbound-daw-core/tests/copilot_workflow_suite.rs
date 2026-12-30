#[allow(dead_code, unused_imports)]
#[path = "../../unbound-daw-mcp/src/copilot_workflow/mod.rs"]
mod copilot_workflow;

use std::collections::BTreeMap;

use copilot_workflow::{
    AutoApproveAllGate, ConfirmationPolicy, CopilotWorkflowEngine, CopilotWorkflowError,
    CopilotWorkflowPlan, DeterministicMockExecutor, DryRunReport, EvalBenchSummary,
    MAX_WORKFLOW_STEPS, ParamFieldSpec, ParamFieldType, SchemaViolationKind,
    ScriptedConfirmationGate, StrictPolicyGate, ToolParamSchema, ToolSchemaRegistry,
    TrackContextSnapshot, WorkflowExecutionReport, WorkflowExecutionStatus, WorkflowPrecondition,
    WorkflowProjectContext, WorkflowRiskLevel, WorkflowStep, default_daw_eval_cases,
    run_offline_eval_bench, step_needs_confirmation,
};
use serde_json::json;

fn ensure(cond: bool, msg: &str) -> Result<(), String> {
    if cond { Ok(()) } else { Err(msg.to_string()) }
}

fn studio_context() -> WorkflowProjectContext {
    WorkflowProjectContext::new(12, 120.0, -1.5)
        .with_track(TrackContextSnapshot::new("trk_kick", "Kick").with_gain_db(-1.5))
        .with_track(TrackContextSnapshot::new("trk_bass", "Bass").with_gain_db(-2.0))
        .with_track(TrackContextSnapshot::new("trk_vocal", "Vocal").with_gain_db(0.0))
        .with_track(TrackContextSnapshot::new("trk_pad", "Pad").with_frozen(true))
}

#[test]
fn contract_default_registry_has_14_strict_schemas_and_risk_levels() -> Result<(), String> {
    let reg = ToolSchemaRegistry::default_daw_registry();
    let names = reg.registered_tool_names();
    ensure(
        names.len() == 14,
        "expected exactly 14 registered tool schemas",
    )?;

    let expected: [(&str, WorkflowRiskLevel); 14] = [
        ("daw_copilot_mix_diagnose", WorkflowRiskLevel::ReadOnly),
        ("daw_copilot_mix_propose", WorkflowRiskLevel::Mutating),
        ("daw_copilot_accomp_propose", WorkflowRiskLevel::Mutating),
        ("daw_copilot_sandbox_inspect", WorkflowRiskLevel::ReadOnly),
        ("daw_copilot_sandbox_audition", WorkflowRiskLevel::ReadOnly),
        (
            "daw_copilot_sandbox_commit_partial",
            WorkflowRiskLevel::Mutating,
        ),
        (
            "daw_copilot_sandbox_rollback",
            WorkflowRiskLevel::Destructive,
        ),
        ("daw_set_track_gain", WorkflowRiskLevel::Mutating),
        ("daw_set_track_pan", WorkflowRiskLevel::Mutating),
        ("daw_insert_fx_eq", WorkflowRiskLevel::Mutating),
        ("daw_remove_track", WorkflowRiskLevel::Destructive),
        ("daw_set_tempo", WorkflowRiskLevel::Mutating),
        ("daw_render_telemetry", WorkflowRiskLevel::ReadOnly),
        ("daw_export_master", WorkflowRiskLevel::Mutating),
    ];

    for (tool_name, expected_risk) in expected {
        let schema = reg
            .get(tool_name)
            .ok_or_else(|| format!("missing tool schema: {tool_name}"))?;
        ensure(
            !schema.additional_properties,
            &format!("schema {tool_name} must enforce additional_properties = false"),
        )?;
        ensure(
            schema.risk == expected_risk,
            &format!("risk mismatch for {tool_name}"),
        )?;
    }

    Ok(())
}

#[test]
fn contract_valid_payloads_pass_for_every_registered_tool() -> Result<(), String> {
    let reg = ToolSchemaRegistry::default_daw_registry();
    let samples = [
        (
            "daw_copilot_mix_diagnose",
            json!({"target_lufs": -14.0, "focus_tracks": ["trk_kick", "trk_bass"]}),
        ),
        (
            "daw_copilot_mix_propose",
            json!({"sandbox_slot": "proposal_a", "target_lufs": -14.0, "expected_revision": 12}),
        ),
        (
            "daw_copilot_accomp_propose",
            json!({"style": "jazz", "bars": 16, "seed": 7, "sandbox_slot": "proposal_b", "expected_revision": 12}),
        ),
        (
            "daw_copilot_sandbox_inspect",
            json!({"sandbox_slot": "proposal_a"}),
        ),
        (
            "daw_copilot_sandbox_audition",
            json!({"sandbox_slot": "baseline"}),
        ),
        (
            "daw_copilot_sandbox_commit_partial",
            json!({"sandbox_slot": "proposal_c", "selected_track_ids": ["trk_bass"], "allow_gate_warning": false, "expected_revision": 12}),
        ),
        (
            "daw_copilot_sandbox_rollback",
            json!({"reason": "user cancelled", "expected_revision": 12}),
        ),
        (
            "daw_set_track_gain",
            json!({"track_id": "trk_kick", "gain_db": -3.0}),
        ),
        (
            "daw_set_track_pan",
            json!({"track_id": "trk_vocal", "pan": 0.25}),
        ),
        (
            "daw_insert_fx_eq",
            json!({"track_id": "trk_bass", "freq_hz": 120.0, "gain_db": -2.0, "q": 1.5}),
        ),
        ("daw_remove_track", json!({"track_id": "trk_bass"})),
        ("daw_set_tempo", json!({"tempo_bpm": 124.0})),
        ("daw_render_telemetry", json!({"window_secs": 4.0})),
        (
            "daw_export_master",
            json!({"format": "wav_24bit", "target_lufs": -14.0}),
        ),
    ];

    for (tool_name, args) in samples {
        reg.validate(tool_name, &args)
            .map_err(|v| format!("expected valid args for {tool_name}, got: {v:?}"))?;
    }

    Ok(())
}

#[test]
fn contract_custom_schema_registration_supports_object_fields() -> Result<(), String> {
    let mut reg = ToolSchemaRegistry::new();
    let custom = ToolParamSchema::strict("custom_meta_tool", WorkflowRiskLevel::ReadOnly)
        .with_field(
            "payload",
            ParamFieldSpec {
                field_type: ParamFieldType::Object,
                required: true,
                min_number: None,
                max_number: None,
                min_int: None,
                max_int: None,
                non_empty_string: false,
                max_string_len: None,
                allowed_values: Vec::new(),
                max_array_len: None,
            },
        );
    reg.register(custom);

    reg.validate("custom_meta_tool", &json!({"payload": {"k": "v"}}))
        .map_err(|v| format!("object payload should pass: {v:?}"))?;

    let Err(violations) = reg.validate("custom_meta_tool", &json!({"payload": "not_obj"})) else {
        return Err("string payload for object field must fail".to_string());
    };
    ensure(
        violations
            .iter()
            .any(|v| v.kind == SchemaViolationKind::TypeMismatch),
        "expected TypeMismatch for non-object field value",
    )
}

#[test]
fn bounds_reject_out_of_range_gain_pan_eq_tempo_and_bars() -> Result<(), String> {
    let reg = ToolSchemaRegistry::default_daw_registry();

    reg.validate(
        "daw_set_track_gain",
        &json!({"track_id": "t", "gain_db": -96.0}),
    )
    .map_err(|e| format!("min gain_db should pass: {e:?}"))?;
    reg.validate(
        "daw_set_track_gain",
        &json!({"track_id": "t", "gain_db": 12.0}),
    )
    .map_err(|e| format!("max gain_db should pass: {e:?}"))?;
    reg.validate("daw_set_track_pan", &json!({"track_id": "t", "pan": -1.0}))
        .map_err(|e| format!("min pan should pass: {e:?}"))?;
    reg.validate("daw_set_track_pan", &json!({"track_id": "t", "pan": 1.0}))
        .map_err(|e| format!("max pan should pass: {e:?}"))?;
    reg.validate(
        "daw_insert_fx_eq",
        &json!({"track_id": "t", "freq_hz": 20.0, "gain_db": -18.0, "q": 0.2}),
    )
    .map_err(|e| format!("min eq bounds should pass: {e:?}"))?;
    reg.validate(
        "daw_insert_fx_eq",
        &json!({"track_id": "t", "freq_hz": 20000.0, "gain_db": 12.0, "q": 12.0}),
    )
    .map_err(|e| format!("max eq bounds should pass: {e:?}"))?;
    reg.validate("daw_set_tempo", &json!({"tempo_bpm": 20.0}))
        .map_err(|e| format!("min tempo should pass: {e:?}"))?;
    reg.validate("daw_set_tempo", &json!({"tempo_bpm": 300.0}))
        .map_err(|e| format!("max tempo should pass: {e:?}"))?;
    reg.validate("daw_render_telemetry", &json!({"window_secs": 0.5}))
        .map_err(|e| format!("min window should pass: {e:?}"))?;
    reg.validate("daw_render_telemetry", &json!({"window_secs": 30.0}))
        .map_err(|e| format!("max window should pass: {e:?}"))?;

    let bad_cases = [
        (
            "daw_set_track_gain",
            json!({"track_id": "t", "gain_db": -96.01}),
        ),
        (
            "daw_set_track_gain",
            json!({"track_id": "t", "gain_db": 12.01}),
        ),
        ("daw_set_track_pan", json!({"track_id": "t", "pan": -1.01})),
        ("daw_set_track_pan", json!({"track_id": "t", "pan": 1.01})),
        (
            "daw_insert_fx_eq",
            json!({"track_id": "t", "freq_hz": 19.9, "gain_db": 0.0, "q": 1.0}),
        ),
        (
            "daw_insert_fx_eq",
            json!({"track_id": "t", "freq_hz": 20000.1, "gain_db": 0.0, "q": 1.0}),
        ),
        (
            "daw_insert_fx_eq",
            json!({"track_id": "t", "freq_hz": 1000.0, "gain_db": -18.1, "q": 1.0}),
        ),
        (
            "daw_insert_fx_eq",
            json!({"track_id": "t", "freq_hz": 1000.0, "gain_db": 12.1, "q": 1.0}),
        ),
        (
            "daw_insert_fx_eq",
            json!({"track_id": "t", "freq_hz": 1000.0, "gain_db": 0.0, "q": 0.19}),
        ),
        (
            "daw_insert_fx_eq",
            json!({"track_id": "t", "freq_hz": 1000.0, "gain_db": 0.0, "q": 12.01}),
        ),
        ("daw_set_tempo", json!({"tempo_bpm": 19.99})),
        ("daw_set_tempo", json!({"tempo_bpm": 300.01})),
        ("daw_render_telemetry", json!({"window_secs": 0.49})),
        ("daw_render_telemetry", json!({"window_secs": 30.01})),
        (
            "daw_copilot_accomp_propose",
            json!({"style": "lofi", "bars": 0, "seed": 1, "sandbox_slot": "proposal_a"}),
        ),
        (
            "daw_copilot_accomp_propose",
            json!({"style": "lofi", "bars": 65, "seed": 1, "sandbox_slot": "proposal_a"}),
        ),
        (
            "daw_copilot_accomp_propose",
            json!({"style": "lofi", "bars": 8, "seed": -1, "sandbox_slot": "proposal_a"}),
        ),
        (
            "daw_export_master",
            json!({"format": "flac", "target_lufs": -24.1}),
        ),
        (
            "daw_export_master",
            json!({"format": "flac", "target_lufs": -5.9}),
        ),
    ];

    for (tool_name, args) in bad_cases {
        let Err(violations) = reg.validate(tool_name, &args) else {
            return Err(format!("expected OutOfRange for {tool_name} args={args}"));
        };
        ensure(
            violations
                .iter()
                .any(|v| v.kind == SchemaViolationKind::OutOfRange),
            &format!("expected OutOfRange violation for {tool_name}"),
        )?;
    }

    Ok(())
}

#[test]
fn bounds_reject_empty_string_overlong_string_overlong_array_and_type_mismatches()
-> Result<(), String> {
    let reg = ToolSchemaRegistry::default_daw_registry();

    let Err(empty_err) = reg.validate(
        "daw_set_track_gain",
        &json!({"track_id": "   ", "gain_db": 0.0}),
    ) else {
        return Err("whitespace track_id must be rejected".to_string());
    };
    ensure(
        empty_err
            .iter()
            .any(|v| v.kind == SchemaViolationKind::EmptyString),
        "expected EmptyString violation",
    )?;

    let long_id = "x".repeat(129);
    let Err(long_err) = reg.validate(
        "daw_set_track_gain",
        &json!({"track_id": long_id, "gain_db": 0.0}),
    ) else {
        return Err("overlong track_id must be rejected".to_string());
    };
    ensure(
        long_err
            .iter()
            .any(|v| v.kind == SchemaViolationKind::StringTooLong),
        "expected StringTooLong violation",
    )?;

    let too_many_tracks: Vec<String> = (0..33).map(|i| format!("trk_{i}")).collect();
    let Err(arr_err) = reg.validate(
        "daw_copilot_mix_diagnose",
        &json!({"focus_tracks": too_many_tracks}),
    ) else {
        return Err("overlong focus_tracks must be rejected".to_string());
    };
    ensure(
        arr_err
            .iter()
            .any(|v| v.kind == SchemaViolationKind::ArrayTooLong),
        "expected ArrayTooLong violation",
    )?;

    let too_many_selected: Vec<String> = (0..65).map(|i| format!("trk_{i}")).collect();
    let Err(sel_err) = reg.validate(
        "daw_copilot_sandbox_commit_partial",
        &json!({"sandbox_slot": "proposal_a", "selected_track_ids": too_many_selected}),
    ) else {
        return Err("overlong selected_track_ids must be rejected".to_string());
    };
    ensure(
        sel_err
            .iter()
            .any(|v| v.kind == SchemaViolationKind::ArrayTooLong),
        "expected ArrayTooLong violation for selected_track_ids",
    )?;

    let mismatch_cases = [
        (
            "daw_set_track_gain",
            json!({"track_id": 42, "gain_db": 0.0}),
        ),
        (
            "daw_set_track_gain",
            json!({"track_id": "t", "gain_db": "loud"}),
        ),
        (
            "daw_copilot_accomp_propose",
            json!({"style": "pop", "bars": 4.5, "seed": 1, "sandbox_slot": "proposal_a"}),
        ),
        (
            "daw_copilot_sandbox_commit_partial",
            json!({"sandbox_slot": "proposal_a", "allow_gate_warning": "yes"}),
        ),
        (
            "daw_copilot_mix_diagnose",
            json!({"focus_tracks": "trk_kick"}),
        ),
    ];

    for (tool_name, args) in mismatch_cases {
        let Err(violations) = reg.validate(tool_name, &args) else {
            return Err(format!("expected TypeMismatch for {tool_name} args={args}"));
        };
        ensure(
            violations
                .iter()
                .any(|v| v.kind == SchemaViolationKind::TypeMismatch),
            &format!("expected TypeMismatch violation for {tool_name}"),
        )?;
    }

    Ok(())
}

#[test]
fn plan_validation_max_steps_boundary_and_unknown_dependency() -> Result<(), String> {
    let mut exact_max = CopilotWorkflowPlan::new(
        "plan_exact_32",
        "exact max steps",
        ConfirmationPolicy::AutoApproveReadOnly,
    );
    for i in 0..MAX_WORKFLOW_STEPS {
        exact_max = exact_max.with_step(WorkflowStep::new(
            &format!("s_{i}"),
            "diagnose",
            "daw_copilot_mix_diagnose",
            json!({}),
            WorkflowRiskLevel::ReadOnly,
        ));
    }
    exact_max
        .validate_structure()
        .map_err(|e| format!("exactly {MAX_WORKFLOW_STEPS} steps must pass: {e}"))?;

    let unknown_dep = CopilotWorkflowPlan::new(
        "plan_unknown_dep",
        "unknown dep",
        ConfirmationPolicy::AutoApproveReadOnly,
    )
    .with_step(
        WorkflowStep::new(
            "s1",
            "diagnose",
            "daw_copilot_mix_diagnose",
            json!({}),
            WorkflowRiskLevel::ReadOnly,
        )
        .with_dependency("missing_step"),
    );

    ensure(
        matches!(
            unknown_dep.validate_structure(),
            Err(CopilotWorkflowError::UnknownDependency { .. })
        ),
        "unknown dependency must be rejected",
    )
}

#[test]
fn determinism_fingerprint_diamond_dag_and_duplicate_dep_dedup() -> Result<(), String> {
    let build_plan = |tempo: f64| {
        CopilotWorkflowPlan::new(
            "plan_diamond",
            "diamond dag",
            ConfirmationPolicy::ConfirmDestructiveOnly,
        )
        .with_expected_revision(12)
        .with_step(WorkflowStep::new(
            "s0",
            "diagnose",
            "daw_copilot_mix_diagnose",
            json!({}),
            WorkflowRiskLevel::ReadOnly,
        ))
        .with_step(
            WorkflowStep::new(
                "s1",
                "tempo",
                "daw_set_tempo",
                json!({"tempo_bpm": tempo}),
                WorkflowRiskLevel::Mutating,
            )
            .with_dependency("s0")
            .with_dependency("s0"),
        )
        .with_step(
            WorkflowStep::new(
                "s2",
                "pan",
                "daw_set_track_pan",
                json!({"track_id": "trk_vocal", "pan": 0.0}),
                WorkflowRiskLevel::Mutating,
            )
            .with_dependency("s0"),
        )
        .with_step(
            WorkflowStep::new(
                "s3",
                "telemetry",
                "daw_render_telemetry",
                json!({"window_secs": 2.0}),
                WorkflowRiskLevel::ReadOnly,
            )
            .with_dependency("s1")
            .with_dependency("s2"),
        )
    };

    let p_a = build_plan(120.0);
    let p_b = build_plan(120.0);
    let p_c = build_plan(125.0);

    ensure(
        p_a.canonical_fingerprint() == p_b.canonical_fingerprint(),
        "identical plans must share canonical fingerprint",
    )?;
    ensure(
        p_a.canonical_fingerprint() != p_c.canonical_fingerprint(),
        "different step arguments must change canonical fingerprint",
    )?;
    ensure(
        p_a.effective_risk() == WorkflowRiskLevel::Mutating,
        "effective risk must equal max step risk",
    )?;

    let order = p_a
        .topological_order()
        .map_err(|e| format!("topological order failed: {e}"))?;
    let ids: Vec<&str> = order
        .iter()
        .map(|&idx| p_a.steps[idx].step_id.as_str())
        .collect();
    ensure(
        ids == vec!["s0", "s1", "s2", "s3"],
        "diamond DAG with duplicate edge must produce deterministic order",
    )
}

#[test]
fn determinism_dry_run_execute_and_serde_roundtrip() -> Result<(), String> {
    let plan = CopilotWorkflowPlan::new(
        "plan_det_exec",
        "deterministic execution",
        ConfirmationPolicy::ConfirmDestructiveOnly,
    )
    .with_expected_revision(12)
    .with_idempotency_key("idem_det_exec")
    .with_step(WorkflowStep::new(
        "s1",
        "diagnose",
        "daw_copilot_mix_diagnose",
        json!({"target_lufs": -14.0}),
        WorkflowRiskLevel::ReadOnly,
    ))
    .with_step(
        WorkflowStep::new(
            "s2",
            "gain",
            "daw_set_track_gain",
            json!({"track_id": "trk_bass", "gain_db": -3.0}),
            WorkflowRiskLevel::Mutating,
        )
        .with_dependency("s1"),
    );

    let plan_json =
        serde_json::to_string(&plan).map_err(|e| format!("plan serialize failed: {e}"))?;
    let plan_decoded: CopilotWorkflowPlan =
        serde_json::from_str(&plan_json).map_err(|e| format!("plan deserialize failed: {e}"))?;
    ensure(plan == plan_decoded, "plan JSON roundtrip mismatch")?;

    let engine = CopilotWorkflowEngine::default();
    let ctx = studio_context();
    let dry1 = engine
        .dry_run(&plan, &ctx, &StrictPolicyGate)
        .map_err(|e| format!("dry_run 1 failed: {e}"))?;
    let dry2 = engine
        .dry_run(&plan, &ctx, &StrictPolicyGate)
        .map_err(|e| format!("dry_run 2 failed: {e}"))?;
    ensure(dry1 == dry2, "dry_run must be deterministic")?;

    let dry_json =
        serde_json::to_string(&dry1).map_err(|e| format!("dry_run serialize failed: {e}"))?;
    let dry_decoded: DryRunReport =
        serde_json::from_str(&dry_json).map_err(|e| format!("dry_run deserialize failed: {e}"))?;
    ensure(dry1 == dry_decoded, "DryRunReport JSON roundtrip mismatch")?;

    let mut eng1 = CopilotWorkflowEngine::default();
    let mut ctx1 = studio_context();
    let mut ex1 = DeterministicMockExecutor::new();
    let rep1 = eng1
        .execute(&plan, &mut ctx1, &mut ex1, &AutoApproveAllGate)
        .map_err(|e| format!("execute 1 failed: {e}"))?;

    let mut eng2 = CopilotWorkflowEngine::default();
    let mut ctx2 = studio_context();
    let mut ex2 = DeterministicMockExecutor::new();
    let rep2 = eng2
        .execute(&plan, &mut ctx2, &mut ex2, &AutoApproveAllGate)
        .map_err(|e| format!("execute 2 failed: {e}"))?;

    ensure(
        rep1 == rep2,
        "fresh executions must produce identical reports",
    )?;
    ensure(
        ctx1 == ctx2,
        "fresh executions must produce identical contexts",
    )?;

    let rep_json =
        serde_json::to_string(&rep1).map_err(|e| format!("report serialize failed: {e}"))?;
    let rep_decoded: WorkflowExecutionReport =
        serde_json::from_str(&rep_json).map_err(|e| format!("report deserialize failed: {e}"))?;
    ensure(
        rep1 == rep_decoded,
        "WorkflowExecutionReport JSON roundtrip mismatch",
    )?;

    let summary = run_offline_eval_bench();
    let eval_json =
        serde_json::to_string(&summary).map_err(|e| format!("eval serialize failed: {e}"))?;
    let eval_decoded: EvalBenchSummary =
        serde_json::from_str(&eval_json).map_err(|e| format!("eval deserialize failed: {e}"))?;
    ensure(
        summary == eval_decoded,
        "EvalBenchSummary JSON roundtrip mismatch",
    )?;
    ensure(
        default_daw_eval_cases().len() == summary.total_cases,
        "eval bench case count mismatch",
    )
}

#[test]
fn guardrail_true_peak_thresholds_for_commit_and_master_export() -> Result<(), String> {
    let commit_plan = CopilotWorkflowPlan::new(
        "plan_commit_gate",
        "commit gate",
        ConfirmationPolicy::ConfirmDestructiveOnly,
    )
    .with_step(WorkflowStep::new(
        "s1",
        "partial commit",
        "daw_copilot_sandbox_commit_partial",
        json!({"sandbox_slot": "proposal_a", "allow_gate_warning": false}),
        WorkflowRiskLevel::Mutating,
    ));

    let mut eng = CopilotWorkflowEngine::default();
    let mut ex = DeterministicMockExecutor::new();
    let mut hot_commit_ctx = WorkflowProjectContext::new(1, 120.0, -0.05);
    let hot_commit = eng.execute(
        &commit_plan,
        &mut hot_commit_ctx,
        &mut ex,
        &AutoApproveAllGate,
    );
    ensure(
        matches!(
            hot_commit,
            Err(CopilotWorkflowError::SafetyBoundaryBlocked { ref rule, .. })
                if rule == "ACOUSTIC_TRUE_PEAK_HARD_GATE"
        ),
        "sandbox commit above -0.1 dBTP must be blocked",
    )?;

    let mut edge_commit_ctx = WorkflowProjectContext::new(1, 120.0, -0.1);
    eng.execute(
        &commit_plan,
        &mut edge_commit_ctx,
        &mut ex,
        &AutoApproveAllGate,
    )
    .map_err(|e| format!("sandbox commit at -0.1 dBTP should pass: {e}"))?;

    let export_plan = CopilotWorkflowPlan::new(
        "plan_export_gate",
        "export gate",
        ConfirmationPolicy::ConfirmDestructiveOnly,
    )
    .with_step(WorkflowStep::new(
        "s1",
        "export master",
        "daw_export_master",
        json!({"format": "wav_32f", "target_lufs": -14.0}),
        WorkflowRiskLevel::Mutating,
    ));

    let mut hot_export_ctx = WorkflowProjectContext::new(1, 120.0, -0.25);
    let hot_export = eng.execute(
        &export_plan,
        &mut hot_export_ctx,
        &mut ex,
        &AutoApproveAllGate,
    );
    ensure(
        matches!(
            hot_export,
            Err(CopilotWorkflowError::SafetyBoundaryBlocked { ref rule, .. })
                if rule == "MASTER_EXPORT_HEADROOM_GATE"
        ),
        "master export above -0.3 dBTP must be blocked",
    )?;

    let mut edge_export_ctx = WorkflowProjectContext::new(1, 120.0, -0.3);
    eng.execute(
        &export_plan,
        &mut edge_export_ctx,
        &mut ex,
        &AutoApproveAllGate,
    )
    .map_err(|e| format!("master export at -0.3 dBTP should pass: {e}"))?;

    Ok(())
}

#[test]
fn guardrail_frozen_track_violation_rolls_back_earlier_steps() -> Result<(), String> {
    let mut eng = CopilotWorkflowEngine::default();
    let mut ctx = studio_context();
    let initial = ctx.clone();
    let mut ex = DeterministicMockExecutor::new();

    let plan = CopilotWorkflowPlan::new(
        "plan_frozen_rollback",
        "frozen rollback",
        ConfirmationPolicy::ConfirmDestructiveOnly,
    )
    .with_step(WorkflowStep::new(
        "s1_tempo",
        "change tempo",
        "daw_set_tempo",
        json!({"tempo_bpm": 128.0}),
        WorkflowRiskLevel::Mutating,
    ))
    .with_step(
        WorkflowStep::new(
            "s2_frozen",
            "write frozen track",
            "daw_set_track_gain",
            json!({"track_id": "trk_pad", "gain_db": -6.0}),
            WorkflowRiskLevel::Mutating,
        )
        .with_dependency("s1_tempo"),
    );

    let outcome = eng.execute(&plan, &mut ctx, &mut ex, &AutoApproveAllGate);
    ensure(
        matches!(
            outcome,
            Err(CopilotWorkflowError::SafetyBoundaryBlocked { ref rule, .. })
                if rule == "FROZEN_TRACK_WRITE_PROTECT"
        ),
        "frozen track write must trigger FROZEN_TRACK_WRITE_PROTECT",
    )?;
    ensure(ctx == initial, "context must be restored after rollback")
}

#[test]
fn guardrail_confirmation_policies_and_destructive_flag() -> Result<(), String> {
    let ro = WorkflowStep::new(
        "r",
        "r",
        "daw_copilot_mix_diagnose",
        json!({}),
        WorkflowRiskLevel::ReadOnly,
    );
    let mu = WorkflowStep::new(
        "m",
        "m",
        "daw_set_tempo",
        json!({"tempo_bpm": 120.0}),
        WorkflowRiskLevel::Mutating,
    );
    let de = WorkflowStep::new(
        "d",
        "d",
        "daw_remove_track",
        json!({"track_id": "trk_bass"}),
        WorkflowRiskLevel::Destructive,
    );

    ensure(
        !step_needs_confirmation(&ro, ConfirmationPolicy::AutoApproveReadOnly),
        "AutoApproveReadOnly ro",
    )?;
    ensure(
        step_needs_confirmation(&mu, ConfirmationPolicy::AutoApproveReadOnly),
        "AutoApproveReadOnly mu",
    )?;
    ensure(
        step_needs_confirmation(&de, ConfirmationPolicy::AutoApproveReadOnly),
        "AutoApproveReadOnly de",
    )?;

    ensure(
        !step_needs_confirmation(&ro, ConfirmationPolicy::ConfirmMutatingAndDestructive),
        "ConfirmMutatingAndDestructive ro",
    )?;
    ensure(
        step_needs_confirmation(&mu, ConfirmationPolicy::ConfirmMutatingAndDestructive),
        "ConfirmMutatingAndDestructive mu",
    )?;
    ensure(
        step_needs_confirmation(&de, ConfirmationPolicy::ConfirmMutatingAndDestructive),
        "ConfirmMutatingAndDestructive de",
    )?;

    ensure(
        !step_needs_confirmation(&ro, ConfirmationPolicy::ConfirmDestructiveOnly),
        "ConfirmDestructiveOnly ro",
    )?;
    ensure(
        !step_needs_confirmation(&mu, ConfirmationPolicy::ConfirmDestructiveOnly),
        "ConfirmDestructiveOnly mu",
    )?;
    ensure(
        step_needs_confirmation(&de, ConfirmationPolicy::ConfirmDestructiveOnly),
        "ConfirmDestructiveOnly de",
    )?;

    ensure(
        step_needs_confirmation(&ro, ConfirmationPolicy::ConfirmEveryStep),
        "ConfirmEveryStep ro",
    )?;
    ensure(
        step_needs_confirmation(&mu, ConfirmationPolicy::ConfirmEveryStep),
        "ConfirmEveryStep mu",
    )?;
    ensure(
        step_needs_confirmation(&de, ConfirmationPolicy::ConfirmEveryStep),
        "ConfirmEveryStep de",
    )?;

    let mut eng = CopilotWorkflowEngine::default();
    let mut ctx = studio_context();
    let mut ex = DeterministicMockExecutor::new();
    let bypass_plan = CopilotWorkflowPlan::new(
        "plan_bypass_rollback",
        "bypass destructive confirm",
        ConfirmationPolicy::ConfirmDestructiveOnly,
    )
    .with_step(
        WorkflowStep::new(
            "s1",
            "sandbox rollback",
            "daw_copilot_sandbox_rollback",
            json!({"reason": "bypass"}),
            WorkflowRiskLevel::Destructive,
        )
        .with_confirmation(false),
    );
    let outcome = eng.execute(&bypass_plan, &mut ctx, &mut ex, &AutoApproveAllGate);
    ensure(
        matches!(
            outcome,
            Err(CopilotWorkflowError::SafetyBoundaryBlocked { ref rule, .. })
                if rule == "DESTRUCTIVE_CONFIRMATION_MANDATORY"
        ),
        "destructive step without requires_confirmation must be blocked",
    )
}

#[test]
fn guardrail_all_preconditions_and_rollback_failure_path() -> Result<(), String> {
    let cases = [
        WorkflowPrecondition::MinTrackCount(10),
        WorkflowPrecondition::MaxTrackCount(1),
        WorkflowPrecondition::TrackExists("trk_nope".to_string()),
        WorkflowPrecondition::TrackNotFrozen("trk_pad".to_string()),
        WorkflowPrecondition::ExpectedRevision(999),
        WorkflowPrecondition::AcousticTruePeakBelowDb(-2.0),
        WorkflowPrecondition::StateFlagEquals {
            key: "sandbox_ready".to_string(),
            expected: true,
        },
    ];

    for (idx, pre) in cases.into_iter().enumerate() {
        let mut eng = CopilotWorkflowEngine::default();
        let mut ctx = studio_context();
        let initial = ctx.clone();
        let mut ex = DeterministicMockExecutor::new();
        let plan = CopilotWorkflowPlan::new(
            &format!("plan_pre_{idx}"),
            "precondition check",
            ConfirmationPolicy::ConfirmDestructiveOnly,
        )
        .with_step(
            WorkflowStep::new(
                "s1",
                "diagnose",
                "daw_copilot_mix_diagnose",
                json!({}),
                WorkflowRiskLevel::ReadOnly,
            )
            .with_precondition(pre),
        );

        let outcome = eng.execute(&plan, &mut ctx, &mut ex, &AutoApproveAllGate);
        ensure(
            matches!(
                outcome,
                Err(CopilotWorkflowError::PreconditionFailed { .. })
            ),
            &format!("precondition case {idx} must fail"),
        )?;
        ensure(
            ctx == initial,
            "context must remain untouched on precondition failure",
        )?;
    }

    let mut eng = CopilotWorkflowEngine::default();
    let mut ctx = studio_context();
    let mut ex = DeterministicMockExecutor::new()
        .fail_step("s2_fail")
        .fail_rollback("s1_tempo");

    let plan = CopilotWorkflowPlan::new(
        "plan_rb_fail",
        "rollback failure",
        ConfirmationPolicy::ConfirmDestructiveOnly,
    )
    .with_step(WorkflowStep::new(
        "s1_tempo",
        "change tempo",
        "daw_set_tempo",
        json!({"tempo_bpm": 130.0}),
        WorkflowRiskLevel::Mutating,
    ))
    .with_step(
        WorkflowStep::new(
            "s2_fail",
            "failing step",
            "daw_set_track_gain",
            json!({"track_id": "trk_kick", "gain_db": -2.0}),
            WorkflowRiskLevel::Mutating,
        )
        .with_dependency("s1_tempo"),
    );

    let outcome = eng.execute(&plan, &mut ctx, &mut ex, &AutoApproveAllGate);
    ensure(
        matches!(
            outcome,
            Err(CopilotWorkflowError::RollbackFailed { ref step_id, .. }) if step_id == "s1_tempo"
        ),
        "failed rollback must surface RollbackFailed",
    )
}

#[test]
fn guardrail_idempotency_replay_bypasses_stale_revision_check() -> Result<(), String> {
    let mut eng = CopilotWorkflowEngine::default();
    let mut ctx = studio_context();
    let mut ex = DeterministicMockExecutor::new();
    let gate = ScriptedConfirmationGate::new(BTreeMap::new());

    let plan = CopilotWorkflowPlan::new(
        "plan_idem_stale_rev",
        "idempotency after revision advance",
        ConfirmationPolicy::ConfirmDestructiveOnly,
    )
    .with_expected_revision(12)
    .with_idempotency_key("idem_stale_rev_key")
    .with_step(WorkflowStep::new(
        "s1",
        "set tempo",
        "daw_set_tempo",
        json!({"tempo_bpm": 122.0}),
        WorkflowRiskLevel::Mutating,
    ));

    let first = eng
        .execute(&plan, &mut ctx, &mut ex, &gate)
        .map_err(|e| format!("first run failed: {e}"))?;
    ensure(
        first.status == WorkflowExecutionStatus::Completed,
        "first execution must complete",
    )?;
    ensure(ctx.revision == 13, "revision must advance from 12 to 13")?;

    let replay = eng
        .execute(&plan, &mut ctx, &mut ex, &gate)
        .map_err(|e| format!("replay failed: {e}"))?;
    ensure(
        replay.status == WorkflowExecutionStatus::IdempotentReplay,
        "second execution must replay cached result",
    )?;
    ensure(
        replay.final_revision == first.final_revision,
        "replay must report original final revision",
    )?;
    ensure(ctx.revision == 13, "replay must not mutate revision again")
}
