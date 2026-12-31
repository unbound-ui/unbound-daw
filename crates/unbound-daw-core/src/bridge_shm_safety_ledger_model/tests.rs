use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::{
    BRIDGE_SHM_SAFETY_LEDGER_EXTRA_KEY, BridgeMemberKind, MaintenanceActionStatus,
    MemberSafetyRecord, SafetyLedgerError, StructuralConditionGrade, build_ledger_snapshot,
    classify_condition_grade, compute_snapshot_checksum, deserialize_from_extra_field,
    export_ledger_csv, fnv1a_64, serialize_to_extra_field, verify_snapshot_checksum,
};

fn make_record(
    member_id: &str,
    member_kind: BridgeMemberKind,
    cumulative_wire_breaks: u32,
    total_wires: u32,
    latest_b_value: f64,
    health_score: f64,
    condition_grade: StructuralConditionGrade,
    action_status: MaintenanceActionStatus,
) -> MemberSafetyRecord {
    MemberSafetyRecord {
        member_id: member_id.to_string(),
        member_kind,
        span_label: "主跨一号".to_string(),
        cumulative_wire_breaks,
        total_wires,
        latest_b_value,
        shear_crack_ratio: 0.18,
        health_score,
        condition_grade,
        action_status,
        updated_epoch_s: 1_735_600_000,
    }
}

#[test]
fn condition_grade_boundary_matrix() {
    assert_eq!(
        classify_condition_grade(92.0, 0.0, 1.85),
        Ok(StructuralConditionGrade::GradeOne)
    );
    assert_eq!(
        classify_condition_grade(85.0, 0.0, 1.60),
        Ok(StructuralConditionGrade::GradeOne)
    );
    assert_eq!(
        classify_condition_grade(84.9, 0.0, 1.60),
        Ok(StructuralConditionGrade::GradeTwo)
    );
    assert_eq!(
        classify_condition_grade(92.0, 0.005, 1.80),
        Ok(StructuralConditionGrade::GradeTwo)
    );
    assert_eq!(
        classify_condition_grade(90.0, 0.015, 1.75),
        Ok(StructuralConditionGrade::GradeThree)
    );
    assert_eq!(
        classify_condition_grade(69.5, 0.0, 1.75),
        Ok(StructuralConditionGrade::GradeThree)
    );
    assert_eq!(
        classify_condition_grade(90.0, 0.0, 1.35),
        Ok(StructuralConditionGrade::GradeThree)
    );
    assert_eq!(
        classify_condition_grade(90.0, 0.03, 1.75),
        Ok(StructuralConditionGrade::GradeFour)
    );
    assert_eq!(
        classify_condition_grade(54.0, 0.0, 1.75),
        Ok(StructuralConditionGrade::GradeFour)
    );
    assert_eq!(
        classify_condition_grade(90.0, 0.0, 1.05),
        Ok(StructuralConditionGrade::GradeFour)
    );
    assert_eq!(
        classify_condition_grade(90.0, 0.05, 1.75),
        Ok(StructuralConditionGrade::GradeFive)
    );
    assert_eq!(
        classify_condition_grade(39.0, 0.0, 1.75),
        Ok(StructuralConditionGrade::GradeFive)
    );
    assert_eq!(
        classify_condition_grade(90.0, 0.0, 0.85),
        Ok(StructuralConditionGrade::GradeFive)
    );

    assert_eq!(
        classify_condition_grade(-0.1, 0.0, 1.5),
        Err(SafetyLedgerError::InvalidHealthScore)
    );
    assert_eq!(
        classify_condition_grade(100.1, 0.0, 1.5),
        Err(SafetyLedgerError::InvalidHealthScore)
    );
    assert_eq!(
        classify_condition_grade(f64::NAN, 0.0, 1.5),
        Err(SafetyLedgerError::InvalidHealthScore)
    );
    assert_eq!(
        classify_condition_grade(80.0, -0.01, 1.5),
        Err(SafetyLedgerError::InvalidWireBreakRatio)
    );
    assert_eq!(
        classify_condition_grade(80.0, 1.01, 1.5),
        Err(SafetyLedgerError::InvalidWireBreakRatio)
    );
    assert_eq!(
        classify_condition_grade(80.0, f64::INFINITY, 1.5),
        Err(SafetyLedgerError::InvalidWireBreakRatio)
    );
}

#[test]
fn open_alert_closure_accounting() {
    let records = vec![
        make_record(
            "SC-01",
            BridgeMemberKind::StayCable,
            0,
            120,
            1.8,
            94.0,
            StructuralConditionGrade::GradeOne,
            MaintenanceActionStatus::Deferred,
        ),
        make_record(
            "SC-02",
            BridgeMemberKind::StayCable,
            1,
            120,
            1.5,
            82.0,
            StructuralConditionGrade::GradeTwo,
            MaintenanceActionStatus::Scheduled,
        ),
        make_record(
            "SC-03",
            BridgeMemberKind::MainGirder,
            2,
            120,
            1.3,
            68.0,
            StructuralConditionGrade::GradeThree,
            MaintenanceActionStatus::Scheduled,
        ),
        make_record(
            "SC-04",
            BridgeMemberKind::Pylon,
            4,
            120,
            1.05,
            52.0,
            StructuralConditionGrade::GradeFour,
            MaintenanceActionStatus::InProgress,
        ),
        make_record(
            "SC-05",
            BridgeMemberKind::Anchorage,
            6,
            120,
            0.82,
            35.0,
            StructuralConditionGrade::GradeFive,
            MaintenanceActionStatus::VerifiedClosed,
        ),
        make_record(
            "SC-06",
            BridgeMemberKind::DeckSlab,
            5,
            120,
            0.95,
            48.0,
            StructuralConditionGrade::GradeFour,
            MaintenanceActionStatus::Deferred,
        ),
    ];

    let built = build_ledger_snapshot("长江斜拉桥", records);
    assert!(built.is_ok());
    if let Ok(snapshot) = built {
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
            Some(&1)
        );
        assert_eq!(
            snapshot
                .grade_counts
                .get(&StructuralConditionGrade::GradeFour),
            Some(&2)
        );
        assert_eq!(
            snapshot
                .grade_counts
                .get(&StructuralConditionGrade::GradeFive),
            Some(&1)
        );
        assert!((snapshot.mean_health_score - 63.166666666666664).abs() < 1e-6);
        assert!(verify_snapshot_checksum(&snapshot));
    }

    assert_eq!(
        build_ledger_snapshot("空台账桥", Vec::new()),
        Err(SafetyLedgerError::EmptyLedger)
    );
    let duplicate_records = vec![
        make_record(
            "DUP-01",
            BridgeMemberKind::StayCable,
            0,
            100,
            1.7,
            90.0,
            StructuralConditionGrade::GradeOne,
            MaintenanceActionStatus::Scheduled,
        ),
        make_record(
            "DUP-01",
            BridgeMemberKind::StayCable,
            1,
            100,
            1.6,
            88.0,
            StructuralConditionGrade::GradeTwo,
            MaintenanceActionStatus::Scheduled,
        ),
    ];
    assert_eq!(
        build_ledger_snapshot("重复构件桥", duplicate_records),
        Err(SafetyLedgerError::DuplicateMemberId)
    );
}

#[test]
fn extra_field_roundtrip_fnv1a64() {
    let records = vec![
        make_record(
            "SC-11",
            BridgeMemberKind::StayCable,
            2,
            127,
            1.25,
            66.5,
            StructuralConditionGrade::GradeThree,
            MaintenanceActionStatus::InProgress,
        ),
        make_record(
            "MG-02",
            BridgeMemberKind::MainGirder,
            0,
            80,
            1.92,
            95.0,
            StructuralConditionGrade::GradeOne,
            MaintenanceActionStatus::VerifiedClosed,
        ),
    ];
    let snapshot_res = build_ledger_snapshot("跨海主桥", records);
    assert!(snapshot_res.is_ok());
    if let Ok(snapshot) = snapshot_res {
        let mut extra_fields = BTreeMap::new();
        let write_res = serialize_to_extra_field(&mut extra_fields, &snapshot);
        assert!(write_res.is_ok());
        if let Ok(json_hash) = write_res {
            let raw_json = extra_fields.get(BRIDGE_SHM_SAFETY_LEDGER_EXTRA_KEY);
            assert!(raw_json.is_some());
            if let Some(raw) = raw_json {
                assert_eq!(fnv1a_64(raw.as_bytes()), json_hash);
            }
            let read_res = deserialize_from_extra_field(&extra_fields);
            assert!(read_res.is_ok());
            if let Ok(Some(restored)) = read_res {
                assert_eq!(restored, snapshot);
                assert_eq!(
                    restored.checksum_fnv1a64,
                    compute_snapshot_checksum(
                        &restored.bridge_name,
                        restored.records.len(),
                        restored.mean_health_score,
                    )
                );
                assert!(verify_snapshot_checksum(&restored));
            }
        }
        let csv_a = export_ledger_csv(&snapshot);
        let csv_b = export_ledger_csv(&snapshot);
        assert_eq!(fnv1a_64(csv_a.as_bytes()), fnv1a_64(csv_b.as_bytes()));
    }
}

#[test]
fn error_messages_pure_zh() {
    let errors = [
        SafetyLedgerError::EmptyLedger,
        SafetyLedgerError::DuplicateMemberId,
        SafetyLedgerError::InvalidWireBreakRatio,
        SafetyLedgerError::InvalidHealthScore,
    ];
    for err in &errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("bridge_shm_safety_ledger_model");
    let raw_forbidden_substrings = [
        ["/", "/"].concat(),
        ["/", "*"].concat(),
        ["*", "/"].concat(),
        ["un", "wrap"].concat(),
        ["pan", "ic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
    ];
    let forbidden_words = [
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["trans", "mute"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["ex", "pect"].concat(),
        ["g", "en"].concat(),
    ];

    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());
    let mut checked_files = 0usize;
    if let Ok(iter) = entries {
        for item in iter.flatten() {
            let path = item.path();
            if path.extension().and_then(|s| s.to_str()) != Some("rs") {
                continue;
            }
            let content = fs::read_to_string(&path);
            assert!(content.is_ok());
            if let Ok(text) = content {
                for token in &raw_forbidden_substrings {
                    assert!(
                        !text.contains(token.as_str()),
                        "文件 {:?} 命中禁用标记",
                        path.file_name()
                    );
                }
                for word in text.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
                    for forbidden in &forbidden_words {
                        assert_ne!(
                            word,
                            forbidden.as_str(),
                            "文件 {:?} 命中禁用标识",
                            path.file_name()
                        );
                    }
                }
                checked_files += 1;
            }
        }
    }
    assert!(checked_files >= 5);
}
