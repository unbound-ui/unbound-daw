use super::{
    DiffChangeKind, GatePathTier, GateTierAuditReport, GateTierError, GateTierPolicy,
    LogicExemptionEntry, contains_forbidden_skip_marker, evaluate_changeset, match_glob_pattern,
    normalize_repo_path, parse_diff_range_spec, parse_name_status_lines,
};

fn check_eq<T: Eq + std::fmt::Debug>(actual: T, expected: T, label: &str) -> Result<(), String> {
    if actual == expected {
        Ok(())
    } else {
        Err(format!(
            "{label} 不匹配：实际={actual:?}，期望={expected:?}"
        ))
    }
}

fn check_true(cond: bool, msg: &str) -> Result<(), String> {
    if cond { Ok(()) } else { Err(msg.to_string()) }
}

#[test]
fn test_default_policy_validates_and_includes_shortcuts_exemption() -> Result<(), String> {
    let policy = GateTierPolicy::default_daw_policy();
    policy.validate().map_err(|e| e.to_string())?;
    let found = policy
        .exemptions
        .iter()
        .any(|e| e.path == "crates/unbound-daw/src/views/shortcuts.rs" && e.enabled);
    check_true(found, "默认策略应包含 views/shortcuts.rs 纯逻辑豁免条目")
}

#[test]
fn test_normalize_repo_path_and_rejections() -> Result<(), String> {
    let norm =
        normalize_repo_path(r".\crates\unbound-daw-core\src\lib.rs").map_err(|e| e.to_string())?;
    check_eq(
        norm,
        "crates/unbound-daw-core/src/lib.rs".to_string(),
        "路径归一化",
    )?;
    check_true(
        matches!(normalize_repo_path(""), Err(GateTierError::InvalidPath(_))),
        "空路径应被拒绝",
    )?;
    check_true(
        matches!(
            normalize_repo_path("../secret/file.rs"),
            Err(GateTierError::InvalidPath(_))
        ),
        "路径穿越应被拒绝",
    )?;
    check_true(
        matches!(
            normalize_repo_path("/etc/passwd"),
            Err(GateTierError::InvalidPath(_))
        ),
        "绝对路径应被拒绝",
    )
}

#[test]
fn test_three_dot_diff_range_enforcement() -> Result<(), String> {
    let (base, head) = parse_diff_range_spec("origin/main...HEAD").map_err(|e| e.to_string())?;
    check_eq(base, "origin/main".to_string(), "基线引用")?;
    check_eq(head, "HEAD".to_string(), "目标引用")?;
    check_true(
        matches!(
            parse_diff_range_spec("origin/main..HEAD"),
            Err(GateTierError::InvalidDiffRange(_))
        ),
        "两点差异语法应被拒绝",
    )?;
    check_true(
        matches!(
            parse_diff_range_spec("main..."),
            Err(GateTierError::InvalidDiffRange(_))
        ),
        "空目标引用应被拒绝",
    )?;
    check_true(
        matches!(
            parse_diff_range_spec("a...b...c"),
            Err(GateTierError::InvalidDiffRange(_))
        ),
        "多余三点分隔符应被拒绝",
    )
}

#[test]
fn test_parse_name_status_lines_with_rename() -> Result<(), String> {
    let raw = concat!(
        "A\tcrates/unbound-daw-core/src/new_spec.rs\n",
        "M\tcrates/unbound-daw-dsp/src/filter.rs\n",
        "R100\tcrates/unbound-daw/src/control/old.rs\tcrates/unbound-daw/src/app/bridge/new.rs\n",
    );
    let diff = parse_name_status_lines("main...feat/test", raw).map_err(|e| e.to_string())?;
    check_eq(diff.entries.len(), 3, "差异条目数量")?;
    check_eq(
        diff.entries[2].kind.clone(),
        DiffChangeKind::Renamed,
        "重命名类型",
    )?;
    check_eq(
        diff.entries[2].old_path.clone(),
        Some("crates/unbound-daw/src/control/old.rs".to_string()),
        "重命名旧路径",
    )?;
    check_eq(
        diff.entries[2].path.clone(),
        "crates/unbound-daw/src/app/bridge/new.rs".to_string(),
        "重命名新路径",
    )
}

#[test]
fn test_glob_matching_rules() -> Result<(), String> {
    check_true(
        match_glob_pattern(
            concat!("crates/unbound-daw-core/", "**"),
            "crates/unbound-daw-core/src/lib.rs",
        ),
        "递归通配应匹配嵌套路径",
    )?;
    check_true(
        match_glob_pattern(
            concat!("crates/unbound-daw/src/", "*.rs"),
            "crates/unbound-daw/src/main.rs",
        ),
        "单层通配应匹配直接子文件",
    )?;
    check_true(
        !match_glob_pattern(
            concat!("crates/unbound-daw/src/", "*.rs"),
            "crates/unbound-daw/src/views/mod.rs",
        ),
        "单层通配不应匹配更深目录",
    )?;
    check_true(
        match_glob_pattern("*.md", "README.md"),
        "根扩展名通配应匹配根文档",
    )?;
    check_true(
        !match_glob_pattern("*.md", "docs/design.md"),
        "根扩展名通配不应匹配子目录文档",
    )
}

#[test]
fn test_non_ui_changeset_skips_visual_gate() -> Result<(), String> {
    let policy = GateTierPolicy::default_daw_policy();
    let raw = concat!(
        "A\tcrates/unbound-daw-core/src/ci_gate_tier_spec/mod.rs\n",
        "M\tcrates/unbound-daw-dsp/src/compressor.rs\n",
        "M\tcrates/unbound-daw-audio/src/device.rs\n",
        "M\tcrates/unbound-daw/src/views/shortcuts.rs\n",
    );
    let diff = parse_name_status_lines("main...feat/qa-ci-w2", raw).map_err(|e| e.to_string())?;
    let report = evaluate_changeset(&policy, &diff, &["feat(core): 新增分级模型"])
        .map_err(|e| e.to_string())?;
    check_true(
        !report.visual_gate_required,
        "纯非界面与已豁免路径不应触发视觉门禁",
    )?;
    check_eq(report.total_files, 4, "总文件数")?;
    check_eq(
        report.exempted_logic_paths,
        vec!["crates/unbound-daw/src/views/shortcuts.rs".to_string()],
        "已豁免纯逻辑路径列表",
    )?;
    check_true(report.matched_ui_paths.is_empty(), "不应有未豁免界面路径")?;
    check_true(
        report.tier_counts.get("core") == Some(&2),
        "核心层应包含 core 文件与被豁免的 shortcuts.rs",
    )?;
    check_true(
        report.tier_counts.get("dsp") == Some(&1),
        "数字信号处理层计数应为 1",
    )?;
    check_true(
        report.tier_counts.get("bridge") == Some(&1),
        "桥接层计数应为 1",
    )
}

#[test]
fn test_mixed_ui_and_exempt_changeset_requires_visual_gate() -> Result<(), String> {
    let policy = GateTierPolicy::default_daw_policy();
    let raw = concat!(
        "M\tcrates/unbound-daw/src/views/shortcuts.rs\n",
        "M\tcrates/unbound-daw/src/views/meters.rs\n",
    );
    let diff = parse_name_status_lines("main...feat/meters-ui", raw).map_err(|e| e.to_string())?;
    let report = evaluate_changeset(&policy, &diff, &[]).map_err(|e| e.to_string())?;
    check_true(
        report.visual_gate_required,
        "包含未豁免界面文件时必须触发视觉门禁",
    )?;
    check_eq(
        report.matched_ui_paths,
        vec!["crates/unbound-daw/src/views/meters.rs".to_string()],
        "触发视觉门禁的界面路径",
    )?;
    check_eq(
        report.exempted_logic_paths,
        vec!["crates/unbound-daw/src/views/shortcuts.rs".to_string()],
        "豁免路径列表",
    )
}

#[test]
fn test_bridge_under_app_beats_ui_wildcard() -> Result<(), String> {
    let policy = GateTierPolicy::default_daw_policy();
    let raw = "M\tcrates/unbound-daw/src/app/bridge/audio_sync.rs\n";
    let diff = parse_name_status_lines("main...feat/bridge", raw).map_err(|e| e.to_string())?;
    let report = evaluate_changeset(&policy, &diff, &[]).map_err(|e| e.to_string())?;
    check_true(!report.visual_gate_required, "纯桥接子模块不应触发视觉门禁")?;
    check_eq(
        report.classified_files[0].effective_tier,
        GatePathTier::Bridge,
        "桥接子模块有效分级",
    )
}

#[test]
fn test_forbidden_skip_marker_rejected() -> Result<(), String> {
    let policy = GateTierPolicy::default_daw_policy();
    let raw = "M\tcrates/unbound-daw/src/views/meters.rs\n";
    let diff = parse_name_status_lines("main...feat/bad", raw).map_err(|e| e.to_string())?;
    let bad_marker = concat!("[skip-", "visual", ": reason]");
    check_true(
        contains_forbidden_skip_marker(bad_marker),
        "跳过标记探测函数应命中非法标记",
    )?;
    let res = evaluate_changeset(&policy, &diff, &[bad_marker]);
    check_true(
        matches!(res, Err(GateTierError::ForbiddenSkipMarker(_))),
        "存在非法跳过标记时必须报错拒绝",
    )
}

#[test]
fn test_invalid_policy_exemption_targeting_ui_rejected() -> Result<(), String> {
    let mut policy = GateTierPolicy::default_daw_policy();
    policy.exemptions.push(LogicExemptionEntry {
        path: "crates/unbound-daw/src/views/meters.rs".to_string(),
        tier_override: GatePathTier::Ui,
        rationale_zh: "无效豁免目标".to_string(),
        issue_ref: "#1703".to_string(),
        enabled: true,
    });
    check_true(
        matches!(policy.validate(), Err(GateTierError::InvalidPolicy(_))),
        "目标分级仍为界面层的豁免条目应被拒绝",
    )
}

#[test]
fn test_deterministic_report_and_json_round_trip() -> Result<(), String> {
    let policy = GateTierPolicy::default_daw_policy();
    let raw_a = concat!(
        "M\tcrates/unbound-daw/src/views/shortcuts.rs\n",
        "A\tcrates/unbound-daw-core/src/a.rs\n",
        "M\tcrates/unbound-daw/src/views/meters.rs\n",
    );
    let raw_b = concat!(
        "M\tcrates/unbound-daw/src/views/meters.rs\n",
        "M\tcrates/unbound-daw/src/views/shortcuts.rs\n",
        "A\tcrates/unbound-daw-core/src/a.rs\n",
    );
    let diff_a = parse_name_status_lines("main...feat/order", raw_a).map_err(|e| e.to_string())?;
    let diff_b = parse_name_status_lines("main...feat/order", raw_b).map_err(|e| e.to_string())?;
    let rep_a = evaluate_changeset(&policy, &diff_a, &[]).map_err(|e| e.to_string())?;
    let rep_b = evaluate_changeset(&policy, &diff_b, &[]).map_err(|e| e.to_string())?;
    check_eq(
        rep_a.to_json(),
        rep_b.to_json(),
        "不同输入顺序下的确定性 JSON",
    )?;
    check_eq(
        &rep_a.report_digest_hex,
        &rep_b.report_digest_hex,
        "不同输入顺序下的确定性摘要",
    )?;
    let encoded = rep_a.to_json();
    let decoded = GateTierAuditReport::from_json(&encoded).map_err(|e| e.to_string())?;
    check_eq(&decoded, &rep_a, "JSON 往返反序列化结果")?;
    check_true(decoded.verify_digest(), "摘要自校验应通过")
}

#[test]
fn test_malformed_json_and_tampered_digest_rejected() -> Result<(), String> {
    check_true(
        matches!(
            GateTierAuditReport::from_json("{invalid"),
            Err(GateTierError::JsonError(_))
        ),
        "畸形 JSON 应返回 JsonError",
    )?;
    let policy = GateTierPolicy::default_daw_policy();
    let raw = "A\tcrates/unbound-daw-core/src/a.rs\n";
    let diff = parse_name_status_lines("main...feat/tamper", raw).map_err(|e| e.to_string())?;
    let report = evaluate_changeset(&policy, &diff, &[]).map_err(|e| e.to_string())?;
    let tampered = report
        .to_json()
        .replace(&report.report_digest_hex, "0000000000000000");
    check_true(
        matches!(
            GateTierAuditReport::from_json(&tampered),
            Err(GateTierError::JsonError(_))
        ),
        "被篡改的摘要应被拒绝",
    )
}
