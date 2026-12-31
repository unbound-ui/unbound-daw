use super::{
    AuditConfig, AuditError, ExemptionAllowlist, ExemptionEntry, GateExitDecision, RedlineAuditor,
    RedlineRuleKind, RuleSeverity, SourceFileInput, default_redline_rules, evaluate_gate_exit,
    validate_rule_table,
};

fn build_default_auditor() -> Result<RedlineAuditor, AuditError> {
    RedlineAuditor::with_defaults()
}

#[test]
fn default_rule_table_is_valid_and_complete() -> Result<(), AuditError> {
    let rules = default_redline_rules();
    validate_rule_table(&rules)?;
    assert_eq!(rules.len(), 9);
    assert!(rules.iter().any(|r| r.kind == RedlineRuleKind::Comment));
    assert!(
        rules
            .iter()
            .any(|r| r.kind == RedlineRuleKind::UnsafeKeyword)
    );
    assert!(
        rules
            .iter()
            .any(|r| r.kind == RedlineRuleKind::ExternKeyword)
    );
    assert!(rules.iter().any(|r| r.kind == RedlineRuleKind::HashMapType));
    assert!(rules.iter().any(|r| r.kind == RedlineRuleKind::UnwrapCall));
    assert!(rules.iter().any(|r| r.kind == RedlineRuleKind::ExpectCall));
    assert!(rules.iter().any(|r| r.kind == RedlineRuleKind::PanicMacro));
    assert!(rules.iter().any(|r| r.kind == RedlineRuleKind::GenKeyword));
    assert!(
        rules
            .iter()
            .any(|r| r.kind == RedlineRuleKind::RawRgbaColor)
    );
    Ok(())
}

#[test]
fn clean_file_passes_gate_with_zero_exit() -> Result<(), AuditError> {
    let auditor = build_default_auditor()?;
    let files = [SourceFileInput::new(
        "crates/demo/src/lib.rs",
        "pub fn add(a: i32, b: i32) -> i32 { a + b }\n",
    )];
    let report = auditor.audit(&files)?;
    assert_eq!(report.decision, GateExitDecision::Pass);
    assert_eq!(report.exit_code, 0);
    assert_eq!(report.summary.total_violations, 0);
    assert_eq!(report.summary.scanned_files, 1);
    assert!(report.format_chinese_summary().contains("通过"));
    Ok(())
}

#[test]
fn detects_all_nine_redline_categories() -> Result<(), AuditError> {
    let auditor = build_default_auditor()?;
    let line_comment = format!("{} forbidden note", concat!("/", "/"));
    let block_comment = format!("{} block {}", concat!("/", "*"), concat!("*", "/"));
    let line_unsafe = format!("pub {} fn f() {{}}", concat!("un", "safe"));
    let line_extern = format!("{} \"C\" fn g();", concat!("ex", "tern"));
    let line_hashmap = format!(
        "type M = std::collections::{}<u32, u32>;",
        concat!("Hash", "Map")
    );
    let line_unwrap = format!("let x = opt.{}();", concat!("un", "wrap"));
    let line_expect = format!("let y = opt.{}(\"msg\");", concat!("ex", "pect"));
    let line_panic = format!("{}(\"boom\");", concat!("pa", "nic", "!"));
    let line_gen = format!("let {} = 1u32;", concat!("g", "en"));
    let line_rgba = format!(
        "let c = {}(1, 2, 3, 4);",
        concat!("Draw2dColor", "::", "Rgba")
    );

    let source = [
        line_comment,
        block_comment,
        line_unsafe,
        line_extern,
        line_hashmap,
        line_unwrap,
        line_expect,
        line_panic,
        line_gen,
        line_rgba,
    ]
    .join("\n");

    let report = auditor.audit(&[SourceFileInput::new("crates/demo/src/bad.rs", source)])?;
    assert_eq!(report.decision, GateExitDecision::FailWithViolations);
    assert_eq!(report.exit_code, 1);
    assert_eq!(report.summary.total_violations, 10);
    assert_eq!(report.summary.blocker_count, 4);
    assert_eq!(report.summary.error_count, 6);
    assert_eq!(report.summary.warning_count, 0);
    Ok(())
}

#[test]
fn allowed_comment_prefixes_and_safety_continuations_pass() -> Result<(), AuditError> {
    let auditor = build_default_auditor()?;
    let safety = concat!("/", "/ ", "SAFETY: 边界已由调用方保证");
    let safety_cont = concat!("/", "/ ", "确保指针在有效生命周期内");
    let ui_ok = concat!("/", "/ ", "ui-copy-ok: 术语白名单");
    let spdx = concat!("/", "/ ", "SPDX-License-Identifier: Apache-2.0");
    let source = format!("    {safety}\n    {safety_cont}\n{ui_ok}\n{spdx}\n");
    let report = auditor.audit(&[SourceFileInput::new("crates/demo/src/ok.rs", source)])?;
    assert_eq!(report.summary.total_violations, 0);
    assert_eq!(report.decision, GateExitDecision::Pass);
    Ok(())
}

#[test]
fn string_literals_do_not_trigger_false_positives() -> Result<(), AuditError> {
    let auditor = build_default_auditor()?;
    let payload = format!(
        "{} {} {} {}",
        concat!("/", "/"),
        concat!("un", "safe"),
        concat!("Hash", "Map"),
        concat!("Draw2dColor", "::", "Rgba")
    );
    let source = format!("pub const TEXT: &str = \"{payload}\";\n");
    let report = auditor.audit(&[SourceFileInput::new("crates/demo/src/text.rs", source)])?;
    assert_eq!(report.summary.total_violations, 0);
    Ok(())
}

#[test]
fn production_only_rules_skip_test_files_by_default() -> Result<(), AuditError> {
    let auditor = build_default_auditor()?;
    let line_unwrap = format!("let x = opt.{}();", concat!("un", "wrap"));
    let line_panic = format!("{}(\"err\");", concat!("pa", "nic", "!"));
    let source = format!("{line_unwrap}\n{line_panic}\n");

    let test_report = auditor.audit(&[SourceFileInput::new(
        "crates/demo/src/tests.rs",
        source.clone(),
    )])?;
    assert_eq!(test_report.summary.total_violations, 0);

    let mut strict_cfg = AuditConfig::strict_default();
    strict_cfg.scan_tests_for_prod_rules = true;
    let strict_auditor = RedlineAuditor::new(
        default_redline_rules(),
        ExemptionAllowlist::empty(),
        strict_cfg,
    )?;
    let strict_report =
        strict_auditor.audit(&[SourceFileInput::new("crates/demo/src/tests.rs", source)])?;
    assert_eq!(strict_report.summary.total_violations, 2);
    Ok(())
}

#[test]
fn allowlist_exempts_matching_path_and_rule_deterministically() -> Result<(), AuditError> {
    let allowlist = ExemptionAllowlist::new(vec![ExemptionEntry {
        path_prefix: "crates/ffi_bridge".to_string(),
        rule_id: "RL-EXTERN-001".to_string(),
        owner: "音频底层组".to_string(),
        reason: "对接平台系统音频驱动 ABI".to_string(),
        ticket: Some("#1703".to_string()),
    }])?;
    let auditor = RedlineAuditor::new(
        default_redline_rules(),
        allowlist,
        AuditConfig::strict_default(),
    )?;
    let source = format!("{} \"C\" fn init_driver();\n", concat!("ex", "tern"));
    let report = auditor.audit(&[SourceFileInput::new("crates/ffi_bridge/src/sys.rs", source)])?;
    assert_eq!(report.summary.total_violations, 0);
    assert_eq!(report.summary.exempted_count, 1);
    assert_eq!(report.decision, GateExitDecision::Pass);
    Ok(())
}

#[test]
fn allowlist_rejects_missing_owner_or_reason_with_chinese_error() {
    let err = ExemptionAllowlist::new(vec![ExemptionEntry {
        path_prefix: "crates/demo".to_string(),
        rule_id: "*".to_string(),
        owner: "   ".to_string(),
        reason: "临时".to_string(),
        ticket: None,
    }]);
    assert!(matches!(err, Err(AuditError::EmptyExemptionOwner { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("责任人"));
    }

    let err_reason = ExemptionAllowlist::new(vec![ExemptionEntry {
        path_prefix: "crates/demo".to_string(),
        rule_id: "*".to_string(),
        owner: "测试组".to_string(),
        reason: "".to_string(),
        ticket: None,
    }]);
    assert!(matches!(
        err_reason,
        Err(AuditError::EmptyExemptionReason { .. })
    ));
    if let Err(e) = err_reason {
        assert!(e.to_string().contains("豁免原因"));
    }
}

#[test]
fn json_export_is_deterministic_regardless_of_input_order() -> Result<(), AuditError> {
    let auditor = build_default_auditor()?;
    let a = SourceFileInput::new(
        "crates/z/src/a.rs",
        format!("let x = opt.{}();\n", concat!("un", "wrap")),
    );
    let b = SourceFileInput::new(
        "crates/a/src/b.rs",
        format!(
            "let c = {}(0, 0, 0, 255);\n",
            concat!("Draw2dColor", "::", "Rgba")
        ),
    );
    let r1 = auditor.audit(&[a.clone(), b.clone()])?;
    let r2 = auditor.audit(&[b, a])?;
    assert_eq!(r1.to_deterministic_json(), r2.to_deterministic_json());
    assert!(r1.to_deterministic_json().contains("\"schema_version\":1"));
    assert!(
        r1.to_deterministic_json()
            .contains("\"decision\":\"fail_with_violations\"")
    );
    assert!(r1.violations[0].path < r1.violations[1].path);
    Ok(())
}

#[test]
fn gate_exit_decision_covers_warning_policy() {
    assert_eq!(evaluate_gate_exit(0, 0, 0, false), GateExitDecision::Pass);
    assert_eq!(evaluate_gate_exit(0, 0, 3, false), GateExitDecision::Pass);
    assert_eq!(
        evaluate_gate_exit(0, 0, 3, true),
        GateExitDecision::FailWithWarnings
    );
    assert_eq!(GateExitDecision::FailWithWarnings.exit_code(), 2);
    assert_eq!(
        evaluate_gate_exit(0, 1, 0, false),
        GateExitDecision::FailWithViolations
    );
    assert_eq!(
        evaluate_gate_exit(1, 0, 0, false),
        GateExitDecision::FailWithViolations
    );
    assert_eq!(RuleSeverity::Blocker.label_zh(), "阻断");
}

#[test]
fn rejects_invalid_and_empty_paths_in_chinese() -> Result<(), AuditError> {
    let auditor = build_default_auditor()?;
    let err_empty = auditor.audit(&[SourceFileInput::new("  ", "pub fn ok() {}")]);
    assert!(matches!(err_empty, Err(AuditError::EmptyFilePath)));
    if let Err(e) = err_empty {
        assert!(e.to_string().contains("不能为空"));
    }

    let err_parent = auditor.audit(&[SourceFileInput::new("../escape.rs", "pub fn ok() {}")]);
    assert!(matches!(err_parent, Err(AuditError::InvalidPath { .. })));
    if let Err(e) = err_parent {
        assert!(e.to_string().contains("非法"));
    }
    Ok(())
}
