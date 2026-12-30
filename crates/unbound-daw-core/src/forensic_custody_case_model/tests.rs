use std::fs;
use std::path::Path;

use crate::forensic_custody_case_model::{
    CustodyActionKind, EnhancementRecipeSnapshot, FORENSIC_CUSTODY_SCHEMA_KEY,
    FORENSIC_CUSTODY_SCHEMA_VERSION, ForensicCustodyError, ForensicVerificationStatus,
    append_custody_event, audit_custody_chain, compute_custody_plan_checksum,
    compute_ledger_link_hash, default_forensic_custody_case_plan, deserialize_custody_plan,
    export_custody_court_csv, serialize_custody_plan,
};

fn build_sample_plan()
-> Result<crate::forensic_custody_case_model::ForensicCustodyCasePlan, ForensicCustodyError> {
    let mut plan = default_forensic_custody_case_plan("CASE-2026-0042", "声像司法鉴定中心", "张衡");
    let digest = match plan.exhibits.get("EX-001") {
        Some(ex) => ex.original_payload_fnv1a_64,
        None => return Err(ForensicCustodyError::InvalidExhibitCount),
    };

    append_custody_event(
        &mut plan,
        "EX-001",
        1_700_000_100,
        "OP-1001",
        CustodyActionKind::ExhibitIngested,
        "完成一号检材登记并锁定只读属性",
        digest,
        None,
    )?;
    append_custody_event(
        &mut plan,
        "EX-001",
        1_700_000_200,
        "OP-1002",
        CustodyActionKind::WorkingCopyDerived,
        "派生只读分析工作副本",
        digest,
        None,
    )?;
    append_custody_event(
        &mut plan,
        "EX-001",
        1_700_000_300,
        "OP-1002",
        CustodyActionKind::FilterRecipeApplied,
        "应用五十赫兹工频陷波与语音带通滤波",
        digest,
        Some(EnhancementRecipeSnapshot {
            nominal_grid_hz: 50,
            notch_harmonics: 4,
            notch_depth_db: -36.0,
            bandpass_low_hz: 300.0,
            bandpass_high_hz: 3400.0,
            presence_boost_db: 3.0,
        }),
    )?;
    append_custody_event(
        &mut plan,
        "EX-001",
        1_700_000_400,
        "OP-1003",
        CustodyActionKind::CustodyTransferred,
        "移交主检人复核",
        digest,
        None,
    )?;
    append_custody_event(
        &mut plan,
        "EX-001",
        1_700_000_500,
        "OP-1001",
        CustodyActionKind::HashVerified,
        "复核检材摘要与原始登记值一致",
        digest,
        None,
    )?;

    Ok(plan)
}

#[test]
fn chain_integrity_and_tamper_detection() -> Result<(), ForensicCustodyError> {
    let plan = build_sample_plan()?;
    let report = audit_custody_chain(&plan)?;
    assert!(report.chain_intact);
    assert!(report.all_originals_read_only);
    assert_eq!(report.total_exhibits, 1);
    assert_eq!(report.total_events, 5);
    assert_eq!(report.first_broken_seq, None);
    assert_eq!(report.status, ForensicVerificationStatus::VerifiedIntact);

    let mut tampered_summary = plan.clone();
    if let Some(mid) = tampered_summary.ledger.get_mut(2) {
        mid.summary_zh = "被篡改的滤波记录摘要".to_string();
    }
    assert_eq!(
        audit_custody_chain(&tampered_summary),
        Err(ForensicCustodyError::ChainLinkBroken { seq_index: 2 })
    );

    let mut tampered_payload_rehashed = plan.clone();
    let fake_digest = 0xdead_beef_cafe_babe_u64;
    if let Some(mid) = tampered_payload_rehashed.ledger.get_mut(2) {
        mid.observed_payload_fnv1a_64 = fake_digest;
        mid.link_hash = compute_ledger_link_hash(mid);
    }
    let new_link = match tampered_payload_rehashed.ledger.get(2) {
        Some(ev) => ev.link_hash,
        None => return Err(ForensicCustodyError::LedgerCapacityExceeded),
    };
    let mut prev = new_link;
    for ev in tampered_payload_rehashed.ledger.iter_mut().skip(3) {
        ev.prev_link_hash = prev;
        ev.link_hash = compute_ledger_link_hash(ev);
        prev = ev.link_hash;
    }
    let expected_digest = match tampered_payload_rehashed.exhibits.get("EX-001") {
        Some(ex) => ex.original_payload_fnv1a_64,
        None => return Err(ForensicCustodyError::InvalidExhibitCount),
    };
    assert_eq!(
        audit_custody_chain(&tampered_payload_rehashed),
        Err(ForensicCustodyError::ExhibitHashMismatch {
            exhibit_id: "EX-001".to_string(),
            expected: expected_digest,
            actual: fake_digest,
        })
    );

    Ok(())
}

#[test]
fn readonly_seal_and_monotonic_timestamp_guards() -> Result<(), ForensicCustodyError> {
    let mut plan = build_sample_plan()?;
    let digest = match plan.exhibits.get("EX-001") {
        Some(ex) => ex.original_payload_fnv1a_64,
        None => return Err(ForensicCustodyError::InvalidExhibitCount),
    };

    assert_eq!(
        append_custody_event(
            &mut plan,
            "EX-001",
            1_700_000_450,
            "OP-1001",
            CustodyActionKind::HashVerified,
            "时间倒退测试记录",
            digest,
            None,
        ),
        Err(ForensicCustodyError::NonMonotonicTimestamp { seq_index: 5 })
    );

    if let Some(ex) = plan.exhibits.get_mut("EX-001") {
        ex.read_only_locked = false;
    }
    assert_eq!(
        audit_custody_chain(&plan),
        Err(ForensicCustodyError::ExhibitReadOnlyViolation {
            exhibit_id: "EX-001".to_string(),
        })
    );
    assert_eq!(
        append_custody_event(
            &mut plan,
            "EX-001",
            1_700_000_600,
            "OP-1001",
            CustodyActionKind::HashVerified,
            "只读违规测试记录",
            digest,
            None,
        ),
        Err(ForensicCustodyError::ExhibitReadOnlyViolation {
            exhibit_id: "EX-001".to_string(),
        })
    );

    if let Some(ex) = plan.exhibits.get_mut("EX-001") {
        ex.read_only_locked = true;
    }
    append_custody_event(
        &mut plan,
        "EX-001",
        1_700_000_600,
        "OP-1001",
        CustodyActionKind::CourtReportSealed,
        "完成质证报告封存",
        digest,
        None,
    )?;
    assert!(plan.sealed);
    let sealed_report = audit_custody_chain(&plan)?;
    assert_eq!(
        sealed_report.status,
        ForensicVerificationStatus::SealedForCourt
    );

    assert_eq!(
        append_custody_event(
            &mut plan,
            "EX-001",
            1_700_000_700,
            "OP-1001",
            CustodyActionKind::HashVerified,
            "封存后禁止追加测试",
            digest,
            None,
        ),
        Err(ForensicCustodyError::CaseAlreadySealed)
    );

    Ok(())
}

#[test]
fn deterministic_codec_roundtrip_and_csv_export() -> Result<(), ForensicCustodyError> {
    assert_eq!(
        FORENSIC_CUSTODY_SCHEMA_KEY,
        "forensic_custody_case_model_v1"
    );
    assert_eq!(FORENSIC_CUSTODY_SCHEMA_VERSION, 1);

    let plan = build_sample_plan()?;
    let json_a = serialize_custody_plan(&plan)?;
    let json_b = serialize_custody_plan(&plan)?;
    assert_eq!(json_a, json_b);

    let decoded = deserialize_custody_plan(&json_a)?;
    assert_eq!(decoded, plan);
    assert_eq!(
        compute_custody_plan_checksum(&decoded),
        decoded.checksum_fnv1a_64
    );

    let tampered_json = json_a.replace("张衡", "李衡");
    let err = deserialize_custody_plan(&tampered_json);
    assert!(matches!(
        err,
        Err(ForensicCustodyError::ChecksumMismatch { .. })
    ));

    let mut bad_version = plan.clone();
    bad_version.schema_version = 99;
    assert_eq!(
        serialize_custody_plan(&bad_version),
        Err(ForensicCustodyError::UnsupportedSchemaVersion {
            expected: 1,
            actual: 99,
        })
    );

    let csv_a = export_custody_court_csv(&plan)?;
    let csv_b = export_custody_court_csv(&plan)?;
    assert_eq!(csv_a, csv_b);
    let lines: Vec<&str> = csv_a.lines().collect();
    assert_eq!(lines.len(), 6);
    assert!(csv_a.contains("原始检材登记"));
    assert!(csv_a.contains("应用非破坏性滤波配方"));

    Ok(())
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("forensic_custody_case_model");
    let files = ["mod.rs", "types.rs", "ledger.rs", "codec.rs", "tests.rs"];

    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let banned_mem = ["un", "safe"].concat();
    let banned_ffi = ["ex", "tern"].concat();
    let banned_map = ["Hash", "Map"].concat();
    let banned_set = ["Hash", "Set"].concat();
    let banned_uw = [".un", "wrap("].concat();
    let banned_ex = [".ex", "pect("].concat();
    let banned_pn = ["pan", "ic!"].concat();
    let banned_td = ["to", "do!"].concat();
    let banned_ui = ["unimple", "mented!"].concat();
    let banned_kw_patterns = [
        ["let ", "gen", " "].concat(),
        ["let ", "gen", ":"].concat(),
        ["let ", "gen", "="].concat(),
        ["fn ", "gen", "("].concat(),
    ];

    for file_name in files {
        let full_path = dir.join(file_name);
        let content = match fs::read_to_string(&full_path) {
            Ok(text) => text,
            Err(err) => {
                assert!(false, "读取源码失败: {file_name}: {err}");
                return;
            }
        };
        assert!(
            !content.contains(&slash_slash),
            "检测到单行注释: {file_name}"
        );
        assert!(!content.contains(&slash_star), "检测到块注释: {file_name}");
        assert!(
            !content.contains(&banned_mem),
            "检测到违禁关键词: {file_name}"
        );
        assert!(
            !content.contains(&banned_ffi),
            "检测到违禁关键词: {file_name}"
        );
        assert!(
            !content.contains(&banned_map),
            "检测到违禁集合: {file_name}"
        );
        assert!(
            !content.contains(&banned_set),
            "检测到违禁集合: {file_name}"
        );
        assert!(!content.contains(&banned_uw), "检测到违禁调用: {file_name}");
        assert!(!content.contains(&banned_ex), "检测到违禁调用: {file_name}");
        assert!(!content.contains(&banned_pn), "检测到违禁宏: {file_name}");
        assert!(!content.contains(&banned_td), "检测到违禁宏: {file_name}");
        assert!(!content.contains(&banned_ui), "检测到违禁宏: {file_name}");
        for pattern in &banned_kw_patterns {
            assert!(
                !content.contains(pattern),
                "检测到保留字标识符: {file_name}"
            );
        }
    }
}
