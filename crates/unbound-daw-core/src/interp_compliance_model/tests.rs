use crate::interp_compliance_model::{
    BoothAcousticTelemetry, COMPLIANCE_CSV_HEADER, ComplianceSeverity,
    IEC_60914_MIN_CROSSTALK_ISOLATION_DB, INTERP_COMPLIANCE_SCHEMA_KEY,
    ISO_20108_MAX_RELAY_LATENCY_MS, ISO_20109_EXPOSURE_LIMIT_DBA_8H,
    ISO_20109_SHOCK_PEAK_LIMIT_DBSPL, InterpComplianceError, InterpComplianceModel,
    RECOMMENDED_SHIFT_DURATION_SECS, StandardClause, build_handover_entry,
    compute_exposure_dose_percent, evaluate_compliance, export_compliance_csv,
    export_extra_field_json, import_extra_field_json, refresh_handover_plan,
};
use std::fs;
use std::path::PathBuf;

fn sample_telemetry(booth_id: u8, interpreter_name: &str) -> BoothAcousticTelemetry {
    BoothAcousticTelemetry {
        booth_id,
        interpreter_name: interpreter_name.to_string(),
        leq_8h_dba: 79.0,
        max_peak_dbspl: 98.0,
        shock_events_suppressed: 2,
        active_shift_secs: 900,
        relay_hops: 1,
        end_to_end_latency_ms: 85.0,
        crosstalk_isolation_db: 76.5,
        snr_db: 68.0,
    }
}

fn sample_model() -> InterpComplianceModel {
    let mut model = InterpComplianceModel::new("session-m16r-001");
    model.booth_telemetry.insert(1, sample_telemetry(1, "张明"));
    model.booth_telemetry.insert(2, sample_telemetry(2, "李华"));
    model
}

#[test]
fn iso20109_dose_3db_exchange() {
    let dose_85 = match compute_exposure_dose_percent(85.0, ISO_20109_EXPOSURE_LIMIT_DBA_8H) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "85 dBA 剂量计算失败: {}", err);
            return;
        }
    };
    let dose_88 = match compute_exposure_dose_percent(88.0, ISO_20109_EXPOSURE_LIMIT_DBA_8H) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "88 dBA 剂量计算失败: {}", err);
            return;
        }
    };
    let dose_82 = match compute_exposure_dose_percent(82.0, ISO_20109_EXPOSURE_LIMIT_DBA_8H) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "82 dBA 剂量计算失败: {}", err);
            return;
        }
    };

    assert!((dose_85 - 100.0).abs() <= 1e-6);
    assert!((dose_88 - 200.0).abs() <= 1e-6);
    assert!((dose_82 - 50.0).abs() <= 1e-6);
    assert_eq!(INTERP_COMPLIANCE_SCHEMA_KEY, "interp_compliance_model_v1");

    let err = compute_exposure_dose_percent(f64::NAN, 85.0);
    assert!(matches!(
        err,
        Err(InterpComplianceError::InvalidThreshold(_))
    ));
}

#[test]
fn shock_peak_105_dbspl_violation() {
    let mut model = sample_model();
    let mut booth = sample_telemetry(1, "张明");
    booth.max_peak_dbspl = 105.1;
    booth.shock_events_suppressed = 4;
    model.booth_telemetry.insert(1, booth);

    let findings = match evaluate_compliance(&model) {
        Ok(items) => items,
        Err(err) => {
            assert!(false, "合规评估失败: {}", err);
            return;
        }
    };

    let shock = findings
        .iter()
        .find(|f| f.booth_id == 1 && f.clause == StandardClause::Iso20109AcousticShockPeak);
    match shock {
        Some(item) => {
            assert_eq!(item.severity, ComplianceSeverity::Violation);
            assert!((item.measured_value - 105.1).abs() <= 1e-6);
            assert!((item.limit_value - ISO_20109_SHOCK_PEAK_LIMIT_DBSPL).abs() <= 1e-6);
            assert!(item.summary_zh.contains("防声震"));
        }
        None => assert!(false, "未生成防声震峰值审查项"),
    }
}

#[test]
fn iso20108_120ms_latency_budget() {
    let mut model = sample_model();
    let mut booth = sample_telemetry(2, "李华");
    booth.relay_hops = 2;
    booth.end_to_end_latency_ms = 120.1;
    model.booth_telemetry.insert(2, booth);

    let findings = match evaluate_compliance(&model) {
        Ok(items) => items,
        Err(err) => {
            assert!(false, "延迟预算评估失败: {}", err);
            return;
        }
    };

    let latency = findings
        .iter()
        .find(|f| f.booth_id == 2 && f.clause == StandardClause::Iso20108RelayLatency);
    match latency {
        Some(item) => {
            assert_eq!(item.severity, ComplianceSeverity::Violation);
            assert!((item.measured_value - 120.1).abs() <= 1e-6);
            assert!((item.limit_value - ISO_20108_MAX_RELAY_LATENCY_MS).abs() <= 1e-6);
            assert!(item.summary_zh.contains("ISO 20108"));
        }
        None => assert!(false, "未生成中继延迟审查项"),
    }
}

#[test]
fn shift_30min_handover_alert() {
    let mut model = sample_model();
    let mut booth = sample_telemetry(1, "王芳");
    booth.active_shift_secs = RECOMMENDED_SHIFT_DURATION_SECS - 120;
    model.booth_telemetry.insert(1, booth);

    let entry = match build_handover_entry(&model, 1, "赵敏") {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "交接排班构建失败: {}", err);
            return;
        }
    };
    assert_eq!(entry.booth_id, 1);
    assert_eq!(entry.current_interpreter, "王芳");
    assert_eq!(entry.standby_interpreter, "赵敏");
    assert_eq!(entry.remaining_secs, 120);
    assert!(entry.handover_alert);

    let alerted = refresh_handover_plan(&mut model);
    assert_eq!(alerted, vec![1]);

    let missing = build_handover_entry(&model, 99, "备用译员");
    assert_eq!(
        missing,
        Err(InterpComplianceError::BoothTelemetryMissing(99))
    );
}

#[test]
fn iec60914_crosstalk_and_non_finite_errors() {
    let mut model = sample_model();
    let mut booth = sample_telemetry(1, "张明");
    booth.crosstalk_isolation_db = IEC_60914_MIN_CROSSTALK_ISOLATION_DB - 2.5;
    model.booth_telemetry.insert(1, booth);

    let findings = match evaluate_compliance(&model) {
        Ok(items) => items,
        Err(err) => {
            assert!(false, "串扰评估失败: {}", err);
            return;
        }
    };
    let crosstalk = findings
        .iter()
        .find(|f| f.booth_id == 1 && f.clause == StandardClause::Iec60914CrosstalkIsolation);
    match crosstalk {
        Some(item) => assert_eq!(item.severity, ComplianceSeverity::Violation),
        None => assert!(false, "未生成串扰隔离审查项"),
    }

    let mut invalid_model = sample_model();
    if let Some(entry) = invalid_model.booth_telemetry.get_mut(&1) {
        entry.snr_db = f64::INFINITY;
    }
    let err = evaluate_compliance(&invalid_model);
    assert!(matches!(
        err,
        Err(InterpComplianceError::NonFiniteMetric { booth_id: 1, .. })
    ));
}

#[test]
fn csv_export_utf8_headers() {
    let model = sample_model();
    let csv = match export_compliance_csv(&model) {
        Ok(content) => content,
        Err(err) => {
            assert!(false, "CSV 导出失败: {}", err);
            return;
        }
    };
    assert!(csv.starts_with(COMPLIANCE_CSV_HEADER));
    assert_eq!(
        COMPLIANCE_CSV_HEADER,
        "译员间编号,译员姓名,8h等效声级_dBA,瞬态峰值_dBSPL,已抑制声震次数,本班时长_秒,中继跳数,端到端延迟_ms,串扰隔离度_dB,信噪比_dB\n"
    );

    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 3);
    let expected_cols = lines[0].split(',').count();
    assert_eq!(expected_cols, 10);
    for line in &lines {
        assert_eq!(line.split(',').count(), expected_cols);
    }
    assert!(lines[1].starts_with("1,张明,"));
    assert!(lines[2].starts_with("2,李华,"));
}

#[test]
fn fnv1a_64_codec_roundtrip() {
    let mut model = sample_model();
    if let Ok(entry) = build_handover_entry(&model, 1, "陈磊") {
        model.handover_plan.insert(1, entry);
    }

    let payload = match export_extra_field_json(&model) {
        Ok(json) => json,
        Err(err) => {
            assert!(false, "JSON 序列化失败: {}", err);
            return;
        }
    };

    let decoded = match import_extra_field_json(&payload) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "JSON 反序列化失败: {}", err);
            return;
        }
    };
    assert_eq!(decoded.audit_session_id, model.audit_session_id);
    assert_eq!(decoded.booth_telemetry, model.booth_telemetry);
    assert_eq!(decoded.handover_plan, model.handover_plan);
    assert_ne!(decoded.checksum_fnv1a_64, 0);

    let tampered = payload.replace("张明", "张伟");
    let err = import_extra_field_json(&tampered);
    assert!(matches!(
        err,
        Err(InterpComplianceError::ChecksumMismatch { .. })
    ));
}

fn is_ident_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn contains_word(haystack: &str, needle: &str) -> bool {
    let mut start = 0;
    while let Some(offset) = haystack[start..].find(needle) {
        let idx = start + offset;
        let end = idx + needle.len();
        let left_ok = haystack[..idx]
            .chars()
            .next_back()
            .map(|c| !is_ident_char(c))
            .unwrap_or(true);
        let right_ok = haystack[end..]
            .chars()
            .next()
            .map(|c| !is_ident_char(c))
            .unwrap_or(true);
        if left_ok && right_ok {
            return true;
        }
        start = idx + 1;
    }
    false
}

#[test]
fn source_hygiene_guard() {
    let module_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("interp_compliance_model");
    let entries = match fs::read_dir(&module_dir) {
        Ok(iter) => iter,
        Err(err) => {
            assert!(false, "无法读取模块目录: {}", err);
            return;
        }
    };

    let slash_comment = concat!("/", "/");
    let block_open = concat!("/", "*");
    let block_close = concat!("*", "/");
    let forbidden_tokens = [
        slash_comment,
        block_open,
        block_close,
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("trans", "mute"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
    ];
    let reserved_kw = concat!("g", "en");

    let mut file_count = 0usize;
    for entry in entries {
        let entry = match entry {
            Ok(item) => item,
            Err(err) => {
                assert!(false, "目录项读取失败: {}", err);
                return;
            }
        };
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        file_count += 1;
        let content = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) => {
                assert!(false, "源码读取失败 {:?}: {}", path, err);
                return;
            }
        };
        for token in forbidden_tokens {
            assert!(
                !content.contains(token),
                "文件 {:?} 命中禁用标记 {:?}",
                path,
                token
            );
        }
        assert!(
            !contains_word(&content, reserved_kw),
            "文件 {:?} 命中 Rust 2024 保留字 {}",
            path,
            reserved_kw
        );
    }
    assert!(file_count >= 6);
}
