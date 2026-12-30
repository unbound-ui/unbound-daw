use super::*;

fn sample_macro(id: &str, name: &str) -> WorkflowMacro {
    let mut step_a = MacroStep::new("step_a", "transport.stop");
    step_a.label = "停止传输".to_string();
    step_a
        .params
        .insert("force".to_string(), MacroParamValue::Bool(true));

    let mut step_b = MacroStep::new("step_b", "mixer.normalize");
    step_b.depends_on.push("step_a".to_string());
    step_b
        .params
        .insert("target_db".to_string(), MacroParamValue::Float(-1.0));

    let mut macro_def = WorkflowMacro::new(MacroId(id.to_string()), name);
    macro_def.description = "标准混音整理宏".to_string();
    macro_def.scope = MacroScope::Mixer;
    macro_def.guards.push(MacroGuard::RequiresStoppedTransport);
    macro_def.steps.push(step_b);
    macro_def.steps.push(step_a);
    macro_def
}

#[test]
fn crud_and_atomic_undo_redo() {
    let mut lib = WorkflowMacroLibrary::new();
    assert!(lib.is_empty());

    let m1 = sample_macro("mix.clean", "混音整理");
    let digest = lib.insert_macro(m1);
    assert!(digest.is_ok());
    assert_eq!(lib.len(), 1);
    assert!(lib.can_undo());
    assert!(!lib.can_redo());

    let toggle = lib.set_macro_enabled(&MacroId("mix.clean".to_string()), false);
    assert!(toggle.is_ok());
    assert_eq!(
        lib.get_macro(&MacroId("mix.clean".to_string()))
            .map(|m| m.enabled),
        Some(false)
    );

    assert_eq!(lib.undo(), Ok(true));
    assert_eq!(
        lib.get_macro(&MacroId("mix.clean".to_string()))
            .map(|m| m.enabled),
        Some(true)
    );
    assert!(lib.can_redo());

    assert_eq!(lib.redo(), Ok(true));
    assert_eq!(
        lib.get_macro(&MacroId("mix.clean".to_string()))
            .map(|m| m.enabled),
        Some(false)
    );

    let removed = lib.remove_macro(&MacroId("mix.clean".to_string()));
    assert!(removed.is_ok());
    assert!(lib.is_empty());

    assert_eq!(lib.undo(), Ok(true));
    assert_eq!(lib.len(), 1);
}

#[test]
fn failed_insert_is_atomic() {
    let mut lib = WorkflowMacroLibrary::new();
    assert!(lib.insert_macro(sample_macro("ok.one", "有效宏")).is_ok());
    let before = lib.compute_digest_hex();
    let history_before = lib.history_depth();

    let mut invalid = sample_macro("bad.nan", "非法浮点宏");
    invalid.steps[0]
        .params
        .insert("gain".to_string(), MacroParamValue::Float(f64::NAN));
    let err = lib.insert_macro(invalid);
    assert!(matches!(
        err,
        Err(WorkflowMacroError::NonFiniteFloatParam { .. })
    ));
    assert_eq!(lib.len(), 1);
    assert_eq!(lib.compute_digest_hex(), before);
    assert_eq!(lib.history_depth(), history_before);
}

#[test]
fn rejects_non_finite_float_params() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut macro_def = sample_macro("float.check", "浮点校验");
        macro_def.steps[0]
            .params
            .insert("ratio".to_string(), MacroParamValue::Float(bad));
        assert!(matches!(
            validate_macro(&macro_def),
            Err(WorkflowMacroError::NonFiniteFloatParam { .. })
        ));
    }
}

#[test]
fn step_dag_topological_order_and_cycle_rejection() {
    let macro_def = sample_macro("dag.ok", "依赖排序");
    let order = macro_def.topological_step_order();
    assert_eq!(order, Ok(vec![1, 0]));

    let mut cyclic = WorkflowMacro::new(MacroId("dag.cycle".to_string()), "环路宏");
    let mut s1 = MacroStep::new("s1", "cmd.one");
    s1.depends_on.push("s2".to_string());
    let mut s2 = MacroStep::new("s2", "cmd.two");
    s2.depends_on.push("s1".to_string());
    cyclic.steps.push(s1);
    cyclic.steps.push(s2);
    assert!(matches!(
        validate_macro(&cyclic),
        Err(WorkflowMacroError::StepDagCycle { .. })
    ));
}

#[test]
fn rejects_missing_self_and_duplicate_step_dependencies() {
    let mut m_self = WorkflowMacro::new(MacroId("dep.self".to_string()), "自依赖");
    let mut s = MacroStep::new("s1", "cmd.one");
    s.depends_on.push("s1".to_string());
    m_self.steps.push(s);
    assert!(matches!(
        validate_macro(&m_self),
        Err(WorkflowMacroError::SelfDependency { .. })
    ));

    let mut m_missing = WorkflowMacro::new(MacroId("dep.missing".to_string()), "缺失依赖");
    let mut s2 = MacroStep::new("s1", "cmd.one");
    s2.depends_on.push("s99".to_string());
    m_missing.steps.push(s2);
    assert!(matches!(
        validate_macro(&m_missing),
        Err(WorkflowMacroError::MissingDependency { .. })
    ));

    let mut m_dup = WorkflowMacro::new(MacroId("dep.dup".to_string()), "重复依赖");
    m_dup.steps.push(MacroStep::new("s0", "cmd.zero"));
    let mut s3 = MacroStep::new("s1", "cmd.one");
    s3.depends_on.push("s0".to_string());
    s3.depends_on.push("s0".to_string());
    m_dup.steps.push(s3);
    assert!(matches!(
        validate_macro(&m_dup),
        Err(WorkflowMacroError::DuplicateDependency { .. })
    ));
}

#[test]
fn enforces_step_and_library_capacity_bounds() {
    let mut too_many_steps = WorkflowMacro::new(MacroId("steps.cap".to_string()), "步骤超限");
    for i in 0..=MAX_STEPS_PER_MACRO {
        too_many_steps
            .steps
            .push(MacroStep::new(format!("s{i}"), "cmd.noop"));
    }
    assert!(matches!(
        validate_macro(&too_many_steps),
        Err(WorkflowMacroError::StepCountExceeded { .. })
    ));

    let mut lib = WorkflowMacroLibrary::new();
    for i in 0..MAX_MACROS_PER_LIBRARY {
        let m = WorkflowMacro::new(MacroId(format!("m.{i}")), format!("宏 {i}"));
        assert!(lib.insert_macro(m).is_ok());
    }
    let overflow = WorkflowMacro::new(MacroId("m.overflow".to_string()), "溢出宏");
    assert!(matches!(
        lib.insert_macro(overflow),
        Err(WorkflowMacroError::LibraryCapacityExceeded { .. })
    ));
}

#[test]
fn detects_inter_macro_cycles_and_call_depth_limit() {
    let mut lib = WorkflowMacroLibrary::new();
    let mut a = WorkflowMacro::new(MacroId("a".to_string()), "宏 A");
    a.steps.push(MacroStep::new("s1", "macro.call:b"));
    assert!(lib.insert_macro(a).is_ok());

    let mut b = WorkflowMacro::new(MacroId("b".to_string()), "宏 B");
    b.steps.push(MacroStep::new("s1", "macro.call:a"));
    assert!(matches!(
        lib.insert_macro(b),
        Err(WorkflowMacroError::MacroCallCycle { .. })
    ));

    let mut deep_lib = WorkflowMacroLibrary::new();
    for depth in 0..=MAX_CALL_DEPTH {
        let mut m = WorkflowMacro::new(MacroId(format!("d{depth}")), format!("深度 {depth}"));
        if depth < MAX_CALL_DEPTH {
            m.steps
                .push(MacroStep::new("call", format!("macro.call:d{}", depth + 1)));
        }
        let res = deep_lib.insert_macro(m);
        if depth < MAX_CALL_DEPTH {
            assert!(res.is_ok());
        } else {
            assert!(matches!(
                res,
                Err(WorkflowMacroError::CallDepthExceeded { .. })
            ));
        }
    }
}

#[test]
fn canonical_json_digest_and_storage_envelope_roundtrip() {
    let mut lib_a = WorkflowMacroLibrary::new();
    assert!(lib_a.insert_macro(sample_macro("z.last", "末位")).is_ok());
    assert!(lib_a.insert_macro(sample_macro("a.first", "首位")).is_ok());

    let mut lib_b = WorkflowMacroLibrary::new();
    assert!(lib_b.insert_macro(sample_macro("a.first", "首位")).is_ok());
    assert!(lib_b.insert_macro(sample_macro("z.last", "末位")).is_ok());

    assert_eq!(lib_a.compute_digest_hex(), lib_b.compute_digest_hex());
    let json_a = lib_a.to_json();
    let json_b = lib_b.to_json();
    assert_eq!(json_a, json_b);

    assert!(json_a.is_ok());
    if let Ok(encoded) = json_a {
        let decoded = from_json(&encoded);
        assert!(decoded.is_ok());
        assert_eq!(
            decoded
                .as_ref()
                .ok()
                .and_then(|l| l.compute_digest_hex().ok()),
            lib_a.compute_digest_hex().ok()
        );
    }

    let envelope = to_storage_envelope(&lib_a);
    assert!(envelope.is_ok());
    if let Ok(env) = envelope {
        assert!(env.contains_key(WORKFLOW_MACRO_STORAGE_KEY));
        let restored = from_storage_envelope(&env);
        assert!(restored.is_ok());
        assert_eq!(
            restored.ok().and_then(|l| l.compute_digest_hex().ok()),
            lib_a.compute_digest_hex().ok()
        );
    }
}

#[test]
fn rejects_tampered_digest_and_wrong_schema() {
    let mut lib = WorkflowMacroLibrary::new();
    assert!(
        lib.insert_macro(sample_macro("check.sum", "摘要测试"))
            .is_ok()
    );
    let raw_res = lib.to_json();
    assert!(raw_res.is_ok());
    if let Ok(raw) = raw_res {
        let tampered = raw.replace("摘要测试", "篡改内容");
        assert!(matches!(
            from_json(&tampered),
            Err(WorkflowMacroError::DigestMismatch { .. })
        ));
    }

    let wrong_schema = r#"{"schema_version":99,"macros":{}}"#;
    assert!(matches!(
        from_json(wrong_schema),
        Err(WorkflowMacroError::UnsupportedSchemaVersion {
            found: 99,
            expected: 1
        })
    ));
}
