use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::{
    BRIDGE_SHM_SAFETY_LEDGER_EXTRA_KEY, BridgeMemberKind, MaintenanceActionStatus,
    MemberSafetyRecord, SafetyLedgerError, StructuralConditionGrade, build_ledger_snapshot,
    classify_condition_grade, compute_wire_break_ratio, deserialize_from_extra_field,
    export_ledger_csv, fnv1a_64, serialize_to_extra_field,
};

fn sample_record(
    member_id: &str,
    member_kind: BridgeMemberKind,
    health_score: f64,
    wire_counts: (u32, u32),
    latest_b_value: f64,
    condition_grade: StructuralConditionGrade,
    action_status: MaintenanceActionStatus,
) -> MemberSafetyRecord {
    MemberSafetyRecord {
        member_id: member_id.to_string(),
        member_kind,
        span_label: "主跨北塔侧".to_string(),
        cumulative_wire_breaks: wire_counts.0,
        total_wires: wire_counts.1,
        latest_b_value,
        shear_crack_ratio: 0.25,
        health_score,
        condition_grade,
        action_status,
        updated_epoch_s: 1_798_699_500,
    }
}

#[test]
fn condition_grade_boundary_matrix() {
    assert_eq!(
        classify_condition_grade(90.0, 0.0, 1.8),
        Ok(StructuralConditionGrade::GradeOne)
    );
    assert_eq!(
        classify_condition_grade(85.0, 0.0, 1.5),
        Ok(StructuralConditionGrade::GradeOne)
    );
    assert_eq!(
        classify_condition_grade(84.9, 0.0, 1.6),
        Ok(StructuralConditionGrade::GradeTwo)
    );
    assert_eq!(
        classify_condition_grade(92.0, 0.005, 1.6),
        Ok(StructuralConditionGrade::GradeTwo)
    );
    assert_eq!(
        classify_condition_grade(92.0, 0.015, 1.6),
        Ok(StructuralConditionGrade::GradeThree)
    );
    assert_eq!(
        classify_condition_grade(69.9, 0.0, 1.6),
        Ok(StructuralConditionGrade::GradeThree)
    );
    assert_eq!(
        classify_condition_grade(92.0, 0.0, 1.39),
        Ok(StructuralConditionGrade::GradeThree)
    );
    assert_eq!(
        classify_condition_grade(92.0, 0.03, 1.6),
        Ok(StructuralConditionGrade::GradeFour)
    );
    assert_eq!(
        classify_condition_grade(54.9, 0.0, 1.6),
        Ok(StructuralConditionGrade::GradeFour)
    );
    assert_eq!(
        classify_condition_grade(92.0, 0.0, 1.09),
        Ok(StructuralConditionGrade::GradeFour)
    );
    assert_eq!(
        classify_condition_grade(92.0, 0.05, 1.6),
        Ok(StructuralConditionGrade::GradeFive)
    );
    assert_eq!(
        classify_condition_grade(39.9, 0.0, 1.6),
        Ok(StructuralConditionGrade::GradeFive)
    );
    assert_eq!(
        classify_condition_grade(92.0, 0.0, 0.89),
        Ok(StructuralConditionGrade::GradeFive)
    );
    assert_eq!(
        classify_condition_grade(100.1, 0.0, 1.6),
        Err(SafetyLedgerError::InvalidHealthScore)
    );
    assert_eq!(
        classify_condition_grade(-0.1, 0.0, 1.6),
        Err(SafetyLedgerError::InvalidHealthScore)
    );
    assert_eq!(
        classify_condition_grade(f64::NAN, 0.0, 1.6),
        Err(SafetyLedgerError::InvalidHealthScore)
    );
    assert_eq!(
        classify_condition_grade(80.0, -0.01, 1.6),
        Err(SafetyLedgerError::InvalidWireBreakRatio)
    );
    assert_eq!(
        classify_condition_grade(80.0, 1.01, 1.6),
        Err(SafetyLedgerError::InvalidWireBreakRatio)
    );
    assert_eq!(
        classify_condition_grade(80.0, f64::INFINITY, 1.6),
        Err(SafetyLedgerError::InvalidWireBreakRatio)
    );
}

#[test]
fn wire_break_ratio_validation() {
    assert_eq!(compute_wire_break_ratio(0, 0), Ok(0.0));
    assert_eq!(
        compute_wire_break_ratio(1, 0),
        Err(SafetyLedgerError::InvalidWireBreakRatio)
    );
    assert_eq!(
        compute_wire_break_ratio(101, 100),
        Err(SafetyLedgerError::InvalidWireBreakRatio)
    );
    assert_eq!(compute_wire_break_ratio(3, 200), Ok(0.015));
}

#[test]
fn open_alert_closure_accounting() -> Result<(), SafetyLedgerError> {
    let records = vec![
        sample_record(
            "SC-N01",
            BridgeMemberKind::StayCable,
            92.0,
            (0, 200),
            1.9,
            StructuralConditionGrade::GradeOne,
            MaintenanceActionStatus::Scheduled,
        ),
        sample_record(
            "SC-N02",
            BridgeMemberKind::StayCable,
            78.0,
            (1, 200),
            1.5,
            StructuralConditionGrade::GradeTwo,
            MaintenanceActionStatus::InProgress,
        ),
        sample_record(
            "SC-N03",
            BridgeMemberKind::StayCable,
            66.0,
            (3, 200),
            1.3,
            StructuralConditionGrade::GradeThree,
            MaintenanceActionStatus::Scheduled,
        ),
        sample_record(
            "MG-01",
            BridgeMemberKind::MainGirder,
            64.0,
            (0, 0),
            1.25,
            StructuralConditionGrade::GradeThree,
            MaintenanceActionStatus::VerifiedClosed,
        ),
        sample_record(
            "SC-N04",
            BridgeMemberKind::StayCable,
            51.0,
            (6, 200),
            1.0,
            StructuralConditionGrade::GradeFour,
            MaintenanceActionStatus::InProgress,
        ),
        sample_record(
            "PY-01",
            BridgeMemberKind::Pylon,
            36.0,
            (0, 0),
            0.85,
            StructuralConditionGrade::GradeFive,
            MaintenanceActionStatus::Deferred,
        ),
    ];

    let snapshot = build_ledger_snapshot("长江某斜拉桥", records)?;
    assert_eq!(snapshot.open_alert_count, 3);
    assert_eq!(
        snapshot
            .grade_counts
            .get(&StructuralConditionGrade::GradeOne),
        Some(&1)
    );
    assert_eq!(
        snapshot
            .grade_counts
            .get(&StructuralConditionGrade::GradeTwo),
        Some(&1)
    );
    assert_eq!(
        snapshot
            .grade_counts
            .get(&StructuralConditionGrade::GradeThree),
        Some(&2)
    );
    assert_eq!(
        snapshot
            .grade_counts
            .get(&StructuralConditionGrade::GradeFour),
        Some(&1)
    );
    assert_eq!(
        snapshot
            .grade_counts
            .get(&StructuralConditionGrade::GradeFive),
        Some(&1)
    );
    let expected_mean = (92.0 + 78.0 + 66.0 + 64.0 + 51.0 + 36.0) / 6.0;
    assert!((snapshot.mean_health_score - expected_mean).abs() <= 1.0e-9);
    let expected_checksum = fnv1a_64(format!("长江某斜拉桥:6:{expected_mean:.3}").as_bytes());
    assert_eq!(snapshot.checksum_fnv1a64, expected_checksum);
    Ok(())
}

#[test]
fn ledger_rejects_empty_duplicate_and_invalid_score() {
    assert_eq!(
        build_ledger_snapshot("测试桥", Vec::new()),
        Err(SafetyLedgerError::EmptyLedger)
    );
    let rec_a = sample_record(
        "AN-01",
        BridgeMemberKind::Anchorage,
        88.0,
        (0, 0),
        1.7,
        StructuralConditionGrade::GradeOne,
        MaintenanceActionStatus::VerifiedClosed,
    );
    let rec_b = rec_a.clone();
    assert_eq!(
        build_ledger_snapshot("测试桥", vec![rec_a, rec_b]),
        Err(SafetyLedgerError::DuplicateMemberId)
    );
    let bad_score = sample_record(
        "DS-01",
        BridgeMemberKind::DeckSlab,
        120.0,
        (0, 0),
        1.7,
        StructuralConditionGrade::GradeOne,
        MaintenanceActionStatus::Scheduled,
    );
    assert_eq!(
        build_ledger_snapshot("测试桥", vec![bad_score]),
        Err(SafetyLedgerError::InvalidHealthScore)
    );
}

#[test]
fn extra_field_roundtrip_fnv1a64() -> Result<(), Box<dyn std::error::Error>> {
    let records = vec![
        sample_record(
            "SC-S01",
            BridgeMemberKind::StayCable,
            82.5,
            (1, 240),
            1.6,
            StructuralConditionGrade::GradeTwo,
            MaintenanceActionStatus::Scheduled,
        ),
        sample_record(
            "SC-S02",
            BridgeMemberKind::StayCable,
            50.0,
            (8, 240),
            1.02,
            StructuralConditionGrade::GradeFour,
            MaintenanceActionStatus::InProgress,
        ),
    ];
    let snapshot = build_ledger_snapshot("跨海斜拉桥", records)?;
    let mut extra_fields = BTreeMap::new();
    let written_checksum = serialize_to_extra_field(&mut extra_fields, &snapshot)?;
    let raw = extra_fields
        .get(BRIDGE_SHM_SAFETY_LEDGER_EXTRA_KEY)
        .ok_or("缺少序列化字段")?;
    assert_eq!(written_checksum, fnv1a_64(raw.as_bytes()));

    let restored = deserialize_from_extra_field(&extra_fields)?.ok_or("反序列化为空")?;
    assert_eq!(restored.0, snapshot);
    assert_eq!(restored.1, written_checksum);

    let reserialized = serde_json::to_string(&restored.0)?;
    assert_eq!(reserialized, *raw);
    assert_eq!(fnv1a_64(reserialized.as_bytes()), written_checksum);

    let csv_a = export_ledger_csv(&snapshot);
    let csv_b = export_ledger_csv(&restored.0);
    assert_eq!(fnv1a_64(csv_a.as_bytes()), fnv1a_64(csv_b.as_bytes()));
    assert!(csv_a.starts_with("member_id,member_kind,span_label,"));
    Ok(())
}

#[test]
fn error_messages_pure_zh() {
    let errors = [
        SafetyLedgerError::EmptyLedger,
        SafetyLedgerError::DuplicateMemberId,
        SafetyLedgerError::InvalidWireBreakRatio,
        SafetyLedgerError::InvalidHealthScore,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.chars().any(|ch| ch.is_ascii_alphabetic()));
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

#[test]
fn source_hygiene_guard() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("bridge_shm_safety_ledger_model");
    let entries = fs::read_dir(&dir)?;

    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_tr = ["trans", "mute"].concat();
    let kw_hm = ["Hash", "Map"].concat();
    let kw_hs = ["Hash", "Set"].concat();
    let kw_uw = [".un", "wrap("].concat();
    let kw_ex = [".ex", "pect("].concat();
    let kw_pn = ["pan", "ic!("].concat();
    let kw_td = ["to", "do!("].concat();
    let kw_ui = ["unimple", "mented!("].concat();
    let forbidden_tokens = [
        &slash_slash,
        &slash_star,
        &star_slash,
        &kw_u,
        &kw_e,
        &kw_tr,
        &kw_hm,
        &kw_hs,
        &kw_uw,
        &kw_ex,
        &kw_pn,
        &kw_td,
        &kw_ui,
    ];
    let kw_gen = ["g", "en"].concat();

    let mut checked = 0usize;
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let content = fs::read_to_string(&path)?;
        checked += 1;
        for token in forbidden_tokens {
            assert!(
                !content.contains(token.as_str()),
                "文件 {:?} 触发红线禁用词: {}",
                path,
                token
            );
        }
        let has_gen_ident = content
            .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
            .any(|word| word == kw_gen.as_str());
        assert!(!has_gen_ident, "文件 {:?} 触发保留字 {}", path, kw_gen);
    }
    assert!(checked >= 5);
    Ok(())
}
