use super::{
    BundleBuildMetadata, DiagnosticBundleError, DiagnosticBundlePipeline,
    DiagnosticBundlePipelineConfig, LogRecord, LogSeverity, PatternKind, QuotaBudgetConfig,
    RawSegmentInput, RedactionAction, RedactionEngine, RedactionEngineConfig, RedactionRule,
    SegmentCollectionPolicy, SegmentKind, SegmentTrimStatus, SensitiveCategory, TruncationMode,
    apply_quota_budget, collect_and_format_segments, decode_manifest_text, encode_manifest_text,
    fnv1a_64, fnv1a_64_hex, format_audit_report_zh, verify_bundle_integrity,
};

fn make_metadata() -> BundleBuildMetadata {
    BundleBuildMetadata {
        bundle_id: String::from("diag-20270102-001"),
        created_at_ms: 1_798_864_000_000,
        app_version: String::from("0.9.4-beta"),
        platform_tag: String::from("windows-x86_64"),
    }
}

fn make_sample_inputs() -> Vec<RawSegmentInput> {
    let mut crash = RawSegmentInput::new(SegmentKind::CrashDump, "crash_handler", 1000);
    crash.records.push(
        LogRecord::new(
            2,
            1002,
            LogSeverity::Fatal,
            "signal",
            "访问违例位于 C:\\Users\\zhangsan\\Documents\\UnboundDAW\\Projects\\demo.udaw",
        )
        .with_attr("license", "ABCD-1234-EF56-7890")
        .with_attr("user_mail", "zhangsan@studio.example.com"),
    );
    crash.records.push(LogRecord::new(
        1,
        1001,
        LogSeverity::Debug,
        "signal",
        "低级别调试日志应被默认策略过滤",
    ));
    crash.raw_lines.push(String::from(
        "stack_frame_0: /Users/alice_dev/Library/Audio/Plug-Ins/VST3/Synth.vst3",
    ));

    let mut hw = RawSegmentInput::new(SegmentKind::SystemHardware, "sys_probe", 1000);
    hw.raw_lines
        .push(String::from("cpu=AMD Ryzen 9 7950X cores=16"));
    hw.raw_lines.push(String::from(
        "audio_driver=ASIO4ALL buffer=128 sample_rate=48000",
    ));
    hw.raw_lines.push(String::from(
        "local_endpoint=127.0.0.1 remote=192.168.10.42",
    ));

    let mut audio = RawSegmentInput::new(SegmentKind::AudioEngineLog, "dsp_worker", 1005);
    audio.records.push(
        LogRecord::new(
            10,
            1004,
            LogSeverity::Warn,
            "mixer",
            "检测到 xrun，回调耗时超限，token=sk_live_998877665544",
        )
        .with_attr("host_path", "/home/bob_engineer/sessions/mix1"),
    );

    let mut telemetry = RawSegmentInput::new(SegmentKind::TelemetryMetrics, "metrics", 1010);
    for idx in 0..20 {
        telemetry.raw_lines.push(format!(
            "metric_tick_{:02}: dsp_load_pct={} mem_mb={}",
            idx,
            30 + idx,
            512 + idx * 4
        ));
    }

    vec![crash, hw, audio, telemetry]
}

#[test]
fn test_full_pipeline_redaction_quota_and_integrity() {
    let config = DiagnosticBundlePipelineConfig::standard(16_384, 0x55aa_1234);
    let pipeline = match DiagnosticBundlePipeline::new(config) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化流水线失败：{}", err);
            return;
        }
    };
    let artifact = match pipeline.build(&make_metadata(), &make_sample_inputs()) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "构建诊断包失败：{}", err);
            return;
        }
    };

    assert!(verify_bundle_integrity(&artifact).is_ok());
    assert!(artifact.redaction_audit.residual_scan_passed);
    assert!(artifact.redaction_audit.total_redactions >= 6);

    let crash_content = match artifact.segments.get(&SegmentKind::CrashDump) {
        Some(seg) => seg.content.as_str(),
        None => {
            assert!(false, "缺少崩溃转储分段");
            return;
        }
    };
    assert!(!crash_content.contains("zhangsan"));
    assert!(!crash_content.contains("alice_dev"));
    assert!(!crash_content.contains("ABCD-1234-EF56-7890"));
    assert!(crash_content.contains("<WIN_USER>:"));
    assert!(crash_content.contains("<POSIX_USER>:"));
    assert!(crash_content.contains("<EMAIL>:"));
    assert!(!crash_content.contains("低级别调试日志应被默认策略过滤"));

    let hw_content = match artifact.segments.get(&SegmentKind::SystemHardware) {
        Some(seg) => seg.content.as_str(),
        None => {
            assert!(false, "缺少系统硬件分段");
            return;
        }
    };
    assert!(hw_content.contains("127.0.0.1"));
    assert!(!hw_content.contains("192.168.10.42"));
    assert!(hw_content.contains("[已脱敏:IP]"));

    let audio_content = match artifact.segments.get(&SegmentKind::AudioEngineLog) {
        Some(seg) => seg.content.as_str(),
        None => {
            assert!(false, "缺少音频引擎分段");
            return;
        }
    };
    assert!(!audio_content.contains("sk_live_998877665544"));
    assert!(!audio_content.contains("bob_engineer"));
    assert!(audio_content.contains("[已脱敏:密钥]"));

    let report = format_audit_report_zh(&artifact);
    assert!(report.contains("诊断包审计报告"));
    assert!(report.contains("二次泄漏复核：通过"));
    assert!(report.contains(&artifact.manifest.manifest_checksum_hex));
}

#[test]
fn test_pseudonym_determinism_and_partial_mask() {
    let engine = match RedactionEngine::new(RedactionEngineConfig::standard(0x9988_7766)) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建脱敏引擎失败：{}", err);
            return;
        }
    };
    let (line1, m1) = engine.redact_line(
        SegmentKind::PluginHostLog,
        0,
        "load C:\\Users\\studio_master\\Plugins\\Eq.vst3 key=WXYZ-9012-MN34-PQ56",
    );
    let (line2, m2) = engine.redact_line(
        SegmentKind::AudioEngineLog,
        3,
        "crash at C:/Users/studio_master/Projects/song.udaw",
    );
    assert_eq!(m1.len(), 2);
    assert_eq!(m2.len(), 1);
    assert!(line1.contains("WXYZ****PQ56"));
    assert!(!line2.contains("studio_master"));
    assert_eq!(
        SensitiveCategory::WindowsUserPath.code(),
        "windows_user_path"
    );
    assert_eq!(m1[0].replacement_preview, m2[0].replacement_preview);
}

#[test]
fn test_custom_hostname_literal_rule() {
    let mut cfg = RedactionEngineConfig::standard(42);
    cfg.rules.push(RedactionRule {
        rule_id: String::from("custom_hostname"),
        category: SensitiveCategory::HostMachineName,
        pattern: PatternKind::LiteralExact {
            needle: String::from("STUDIO-PC-09"),
            case_insensitive: true,
        },
        action: RedactionAction::ReplaceWithTag,
        replacement_tag: String::from("[已脱敏:主机名]"),
        enabled: true,
        priority: 99,
    });
    let engine = match RedactionEngine::new(cfg) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建自定义脱敏引擎失败：{}", err);
            return;
        }
    };
    let (out, matches) = engine.redact_line(
        SegmentKind::SystemHardware,
        0,
        "host=studio-pc-09 backup=STUDIO-PC-09",
    );
    assert_eq!(matches.len(), 2);
    assert_eq!(out, "host=[已脱敏:主机名] backup=[已脱敏:主机名]");
}

#[test]
fn test_strict_residual_leak_detection_blocks_when_rule_disabled() {
    let mut cfg = RedactionEngineConfig::standard(7);
    for rule in &mut cfg.rules {
        if rule.category == SensitiveCategory::EmailAddress {
            rule.enabled = false;
        }
    }
    cfg.strict_residual_scan = true;
    let engine = match RedactionEngine::new(cfg) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建脱敏引擎失败：{}", err);
            return;
        }
    };
    let mut seg = RawSegmentInput::new(SegmentKind::CrashDump, "crash", 10);
    seg.raw_lines
        .push(String::from("contact owner@example.org for details"));
    let mut hw = RawSegmentInput::new(SegmentKind::SystemHardware, "hw", 10);
    hw.raw_lines.push(String::from("os=linux"));
    let collected =
        match collect_and_format_segments(&[seg, hw], &SegmentCollectionPolicy::standard()) {
            Ok(c) => c,
            Err(err) => {
                assert!(false, "采集分段失败：{}", err);
                return;
            }
        };
    let res = engine.redact_segments(&collected);
    match res {
        Err(DiagnosticBundleError::ResidualSensitiveLeak {
            segment,
            line_index,
            category,
        }) => {
            assert_eq!(segment, SegmentKind::CrashDump);
            assert_eq!(line_index, 0);
            assert_eq!(category, SensitiveCategory::EmailAddress);
        }
        other => {
            assert!(false, "期望触发二次泄漏拦截，实际：{:?}", other);
        }
    }
}

#[test]
fn test_quota_budget_drops_optional_and_preserves_utf8_boundaries() {
    let mut crash = RawSegmentInput::new(SegmentKind::CrashDump, "crash", 100);
    crash.raw_lines.push(format!(
        "崩溃开头中文说明：{}",
        "音频缓冲区溢出诊断信息记录。".repeat(25)
    ));
    let mut hw = RawSegmentInput::new(SegmentKind::SystemHardware, "hw", 100);
    hw.raw_lines
        .push(String::from("设备概况：双声道声卡 48kHz"));
    let mut trace = RawSegmentInput::new(SegmentKind::UserActionTrace, "ui", 100);
    for idx in 0..40 {
        trace
            .raw_lines
            .push(format!("操作记录 {:02}：拖动混音器推子至 -3.5dB", idx));
    }

    let collected = match collect_and_format_segments(
        &[crash, hw, trace],
        &SegmentCollectionPolicy::standard(),
    ) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "采集失败：{}", err);
            return;
        }
    };

    let mut quota = QuotaBudgetConfig::standard(768);
    quota.manifest_reserve_bytes = 256;
    quota.per_segment_max_bytes.clear();
    quota
        .per_segment_min_bytes
        .insert(SegmentKind::CrashDump, 120);
    quota
        .per_segment_min_bytes
        .insert(SegmentKind::SystemHardware, 40);
    quota
        .segment_truncation_modes
        .insert(SegmentKind::CrashDump, TruncationMode::KeepHeadAndTail);

    let (trimmed, report) = match apply_quota_budget(&collected, &quota) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "预算裁剪失败：{}", err);
            return;
        }
    };

    assert!(report.final_total_bytes <= quota.available_content_bytes());
    assert!(report.saved_bytes > 0);
    let trace_seg = match trimmed.get(&SegmentKind::UserActionTrace) {
        Some(s) => s,
        None => {
            assert!(false, "缺少操作轨迹分段");
            return;
        }
    };
    assert_eq!(trace_seg.status, SegmentTrimStatus::DroppedForBudget);
    assert!(trace_seg.content.is_empty());

    let crash_seg = match trimmed.get(&SegmentKind::CrashDump) {
        Some(s) => s,
        None => {
            assert!(false, "缺少崩溃转储分段");
            return;
        }
    };
    assert_eq!(crash_seg.status, SegmentTrimStatus::Truncated);
    assert!(crash_seg.content.contains("按字节配额截断"));
    assert!(std::str::from_utf8(crash_seg.content.as_bytes()).is_ok());
}

#[test]
fn test_quota_budget_exceeded_error_in_chinese() {
    let mut crash = RawSegmentInput::new(SegmentKind::CrashDump, "crash", 10);
    crash.raw_lines.push("A".repeat(400));
    let mut hw = RawSegmentInput::new(SegmentKind::SystemHardware, "hw", 10);
    hw.raw_lines.push("B".repeat(400));
    let collected =
        match collect_and_format_segments(&[crash, hw], &SegmentCollectionPolicy::standard()) {
            Ok(c) => c,
            Err(err) => {
                assert!(false, "采集失败：{}", err);
                return;
            }
        };
    let mut quota = QuotaBudgetConfig::standard(600);
    quota.manifest_reserve_bytes = 256;
    quota.per_segment_max_bytes.clear();
    quota
        .per_segment_min_bytes
        .insert(SegmentKind::CrashDump, 250);
    quota
        .per_segment_min_bytes
        .insert(SegmentKind::SystemHardware, 250);

    match apply_quota_budget(&collected, &quota) {
        Err(err @ DiagnosticBundleError::BudgetExceeded { .. }) => {
            let msg = err.to_string();
            assert!(msg.contains("诊断包字节预算不足"));
        }
        other => {
            assert!(false, "期望触发预算不足错误，实际：{:?}", other);
        }
    }
}

#[test]
fn test_manifest_roundtrip_and_tamper_detection() {
    let config = DiagnosticBundlePipelineConfig::standard(16_384, 12345);
    let pipeline = match DiagnosticBundlePipeline::new(config) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };
    let mut artifact = match pipeline.build(&make_metadata(), &make_sample_inputs()) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "构建失败：{}", err);
            return;
        }
    };

    let encoded = encode_manifest_text(&artifact.manifest);
    let decoded = match decode_manifest_text(&encoded) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "清单解码失败：{}", err);
            return;
        }
    };
    assert_eq!(decoded, artifact.manifest);

    let tampered_text = encoded.replace("diag-20270102-001", "diag-tampered-999");
    match decode_manifest_text(&tampered_text) {
        Err(DiagnosticBundleError::IntegrityMismatch { target, .. }) => {
            assert_eq!(target, "manifest_checksum");
        }
        other => {
            assert!(false, "期望检测到清单篡改，实际：{:?}", other);
        }
    }

    if let Some(hw) = artifact.segments.get_mut(&SegmentKind::SystemHardware) {
        hw.content.push_str("\ntampered_line");
    }
    match verify_bundle_integrity(&artifact) {
        Err(DiagnosticBundleError::IntegrityMismatch { target, .. }) => {
            assert_eq!(target, "system_hardware.byte_size");
        }
        other => {
            assert!(false, "期望检测到分段字节篡改，实际：{:?}", other);
        }
    }
}

#[test]
fn test_validation_errors_and_collection_edge_cases() {
    let empty_policy = SegmentCollectionPolicy {
        enabled_segments: std::collections::BTreeSet::new(),
        ..SegmentCollectionPolicy::standard()
    };
    match empty_policy.validate() {
        Err(err) => assert!(err.to_string().contains("至少需要启用一个诊断分段")),
        Ok(()) => assert!(false, "空启用分段集合应报错"),
    }

    let dup_inputs = vec![
        RawSegmentInput::new(SegmentKind::CrashDump, "c1", 1),
        RawSegmentInput::new(SegmentKind::CrashDump, "c2", 2),
    ];
    match collect_and_format_segments(&dup_inputs, &SegmentCollectionPolicy::standard()) {
        Err(DiagnosticBundleError::DuplicateSegment { segment }) => {
            assert_eq!(segment, SegmentKind::CrashDump);
        }
        other => assert!(false, "重复分段应报错，实际：{:?}", other),
    }

    let only_crash = vec![RawSegmentInput::new(SegmentKind::CrashDump, "c1", 1)];
    match collect_and_format_segments(&only_crash, &SegmentCollectionPolicy::standard()) {
        Err(DiagnosticBundleError::MissingMandatorySegment { segment }) => {
            assert_eq!(segment, SegmentKind::SystemHardware);
        }
        other => assert!(false, "缺少必需分段应报错，实际：{:?}", other),
    }

    let mut bad_rules = RedactionEngineConfig::standard(1);
    bad_rules.rules.push(bad_rules.rules[0].clone());
    match RedactionEngine::new(bad_rules) {
        Err(DiagnosticBundleError::DuplicateRuleId { rule_id }) => {
            assert_eq!(rule_id, "builtin_win_user_path");
        }
        other => assert!(false, "重复规则 ID 应报错，实际：{:?}", other),
    }

    let h1 = fnv1a_64(b"unbound-daw");
    let h2 = fnv1a_64(b"unbound-daw");
    assert_eq!(h1, h2);
    assert_eq!(fnv1a_64_hex(b"unbound-daw").len(), 16);
}
