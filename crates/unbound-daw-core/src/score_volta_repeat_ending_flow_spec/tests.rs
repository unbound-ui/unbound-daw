use super::{
    AnchorMark, AnchorMarkKind, BarlineRepeatKind, FlowConfig, FlowDiagnosticCode,
    FlowDiagnosticSeverity, JumpDirective, JumpDirectiveKind, MeasureNode, RepeatAfterJumpPolicy,
    VoltaBracket, VoltaFlowError, VoltaFlowSpec, VoltaStatus, compute_fingerprint,
    format_volta_label,
};

#[test]
fn simple_repeat_and_volta_one_two_expansion() -> Result<(), Box<dyn std::error::Error>> {
    let mut spec = VoltaFlowSpec::with_default_config();
    spec.set_uniform_measures(5, 480)?;
    spec.set_measure_repeat(1, BarlineRepeatKind::Start, 2)?;
    spec.set_measure_repeat(3, BarlineRepeatKind::End, 2)?;
    spec.add_volta(VoltaBracket::new(1, 3, 3, vec![1], VoltaStatus::Closed))?;
    spec.add_volta(VoltaBracket::new(2, 4, 4, vec![2], VoltaStatus::Open))?;

    let report = spec.expand()?;
    assert_eq!(report.measure_sequence(), vec![1, 2, 3, 1, 2, 4, 5]);
    assert_eq!(report.total_ticks, 7 * 480);
    assert_eq!(report.total_jumps, 0);
    assert!(!report.has_errors());
    assert_eq!(report.measure_visit_counts.get(&1).copied(), Some(2));
    assert_eq!(report.measure_visit_counts.get(&3).copied(), Some(1));
    assert_eq!(report.measure_visit_counts.get(&4).copied(), Some(1));
    let compact = spec.format_sequence_compact(&report);
    assert!(compact.contains("3[第1遍]"));
    assert!(compact.contains("4[第2遍]"));
    let fp2 = compute_fingerprint(&report.steps, report.total_ticks);
    assert_eq!(report.fingerprint_fnv1a64, fp2);
    Ok(())
}

#[test]
fn multi_ending_volta_nth_bracket_expansion() -> Result<(), Box<dyn std::error::Error>> {
    let mut spec = VoltaFlowSpec::with_default_config();
    spec.set_uniform_measures(6, 240)?;
    spec.set_measure_repeat(1, BarlineRepeatKind::Start, 2)?;
    spec.set_measure_repeat(3, BarlineRepeatKind::End, 3)?;
    spec.add_volta(VoltaBracket::new(10, 3, 3, vec![1, 2], VoltaStatus::Closed))?;
    spec.add_volta(VoltaBracket::new(
        11,
        4,
        4,
        vec![3],
        VoltaStatus::Discontinued,
    ))?;

    let report = spec.expand()?;
    assert_eq!(
        report.measure_sequence(),
        vec![1, 2, 3, 1, 2, 3, 1, 2, 4, 5, 6]
    );
    assert_eq!(format_volta_label(&[2, 1]), "1., 2.");
    assert_eq!(VoltaStatus::Discontinued.label_zh(), "中断房子括号");
    assert_eq!(spec.audit_stack_balance()?, 1);
    Ok(())
}

#[test]
fn ds_al_coda_with_skip_repeats_policy() -> Result<(), Box<dyn std::error::Error>> {
    let mut spec = VoltaFlowSpec::with_default_config();
    spec.set_uniform_measures(6, 100)?;
    spec.set_measure_repeat(2, BarlineRepeatKind::Start, 2)?;
    spec.set_measure_repeat(3, BarlineRepeatKind::End, 2)?;
    spec.add_anchor(AnchorMark::new(2, AnchorMarkKind::Segno, "S1"))?;
    spec.add_anchor(AnchorMark::new(5, AnchorMarkKind::Coda, "C1"))?;
    spec.add_jump(JumpDirective::new(
        3,
        JumpDirectiveKind::ToCoda,
        "C1",
        RepeatAfterJumpPolicy::SkipRepeats,
    ))?;
    spec.add_jump(JumpDirective::new(
        4,
        JumpDirectiveKind::DalSegnoAlCoda,
        "S1",
        RepeatAfterJumpPolicy::SkipRepeats,
    ))?;

    let report = spec.expand()?;
    assert_eq!(
        report.measure_sequence(),
        vec![1, 2, 3, 2, 3, 4, 2, 3, 5, 6]
    );
    assert_eq!(report.total_jumps, 2);
    assert_eq!(report.max_jump_depth_reached, 1);
    assert!(!report.has_errors());
    assert_eq!(report.warning_count(), 0);
    Ok(())
}

#[test]
fn dc_al_fine_stops_at_fine_after_jump() -> Result<(), Box<dyn std::error::Error>> {
    let mut spec = VoltaFlowSpec::with_default_config();
    spec.set_uniform_measures(5, 120)?;
    spec.add_anchor(AnchorMark::new(2, AnchorMarkKind::Fine, "Fine"))?;
    spec.add_jump(JumpDirective::new(
        5,
        JumpDirectiveKind::DaCapoAlFine,
        "",
        RepeatAfterJumpPolicy::SkipRepeats,
    ))?;

    let report = spec.expand()?;
    assert_eq!(report.measure_sequence(), vec![1, 2, 3, 4, 5, 1, 2]);
    assert_eq!(report.total_jumps, 1);
    assert_eq!(report.total_ticks, 7 * 120);
    Ok(())
}

#[test]
fn loop_detection_and_step_limit_errors() -> Result<(), Box<dyn std::error::Error>> {
    let config = FlowConfig {
        max_expanded_steps: 20,
        max_repeat_stack_depth: 4,
        max_jump_stack_depth: 4,
        max_measure_visits: 3,
        allow_implicit_start_repeat: false,
        default_repeat_after_jump: RepeatAfterJumpPolicy::SkipRepeats,
    };
    let mut spec = VoltaFlowSpec::new(config)?;
    spec.set_uniform_measures(2, 100)?;
    spec.add_anchor(AnchorMark::new(1, AnchorMarkKind::Custom, "A"))?;
    spec.add_jump(
        JumpDirective::new(
            2,
            JumpDirectiveKind::JumpToMark,
            "A",
            RepeatAfterJumpPolicy::ReplayRepeats,
        )
        .with_trigger(1, 10),
    )?;

    let err = spec.expand().err();
    match err {
        Some(VoltaFlowError::LoopDetected { measure, .. }) => {
            assert_eq!(measure, 1);
        }
        other => assert!(false, "预期死循环错误，实际为 {:?}", other),
    }

    let step_config = FlowConfig {
        max_expanded_steps: 2,
        max_measure_visits: 10,
        ..FlowConfig::default()
    };
    let mut spec2 = VoltaFlowSpec::new(step_config)?;
    spec2.set_uniform_measures(4, 100)?;
    let err2 = spec2.expand().err();
    match err2 {
        Some(VoltaFlowError::MaxStepsExceeded { limit }) => {
            assert_eq!(limit, 2);
        }
        other => assert!(false, "预期超步数错误，实际为 {:?}", other),
    }
    Ok(())
}

#[test]
fn validation_rejects_invalid_volta_and_unmatched_barlines()
-> Result<(), Box<dyn std::error::Error>> {
    let mut spec = VoltaFlowSpec::with_default_config();
    spec.set_uniform_measures(4, 100)?;
    let res_empty = spec.add_volta(VoltaBracket::new(1, 2, 2, vec![], VoltaStatus::Closed));
    assert!(matches!(
        res_empty,
        Err(VoltaFlowError::EmptyVoltaPasses { id: 1 })
    ));

    let res_zero = spec.add_volta(VoltaBracket::new(2, 2, 2, vec![0], VoltaStatus::Closed));
    assert!(matches!(
        res_zero,
        Err(VoltaFlowError::InvalidVoltaPassNumber { id: 2, pass: 0 })
    ));

    let res_dup = spec.add_volta(VoltaBracket::new(3, 2, 2, vec![1, 1], VoltaStatus::Closed));
    assert!(matches!(
        res_dup,
        Err(VoltaFlowError::DuplicateVoltaPass { id: 3, pass: 1 })
    ));

    spec.add_volta(VoltaBracket::new(4, 2, 3, vec![1], VoltaStatus::Closed))?;
    let res_overlap = spec.add_volta(VoltaBracket::new(5, 3, 4, vec![2], VoltaStatus::Closed));
    assert!(matches!(
        res_overlap,
        Err(VoltaFlowError::OverlappingVoltaBrackets {
            first_id: 4,
            second_id: 5
        })
    ));

    let strict_cfg = FlowConfig {
        allow_implicit_start_repeat: false,
        ..FlowConfig::default()
    };
    let mut strict_spec = VoltaFlowSpec::new(strict_cfg)?;
    strict_spec.add_measure(MeasureNode::new(1, 100))?;
    strict_spec.add_measure(MeasureNode::new(2, 100).with_repeat(BarlineRepeatKind::End, 2))?;
    assert!(matches!(
        strict_spec.audit_stack_balance(),
        Err(VoltaFlowError::UnmatchedRepeatEnd { measure: 2 })
    ));
    let diags = strict_spec.validate_structure();
    assert!(diags.iter().any(|d| {
        d.severity == FlowDiagnosticSeverity::Error
            && d.code == FlowDiagnosticCode::UnmatchedRepeatEnd
    }));
    Ok(())
}

#[test]
fn enum_labels_and_errors_are_simplified_chinese() {
    let labels = vec![
        BarlineRepeatKind::None.to_string(),
        BarlineRepeatKind::Start.to_string(),
        BarlineRepeatKind::End.to_string(),
        BarlineRepeatKind::StartAndEnd.to_string(),
        VoltaStatus::Closed.to_string(),
        VoltaStatus::Open.to_string(),
        VoltaStatus::Discontinued.to_string(),
        AnchorMarkKind::Segno.to_string(),
        AnchorMarkKind::Coda.to_string(),
        AnchorMarkKind::Fine.to_string(),
        AnchorMarkKind::Custom.to_string(),
        JumpDirectiveKind::DaCapo.to_string(),
        JumpDirectiveKind::DalSegnoAlCoda.to_string(),
        RepeatAfterJumpPolicy::PlayLastEndingOnly.to_string(),
        FlowDiagnosticSeverity::Warning.to_string(),
        FlowDiagnosticCode::LoopDetected.to_string(),
        VoltaFlowError::EmptyScore.to_string(),
    ];
    for text in labels {
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
    assert!(JumpDirectiveKind::DaCapoAlFine.is_backward_jump());
    assert!(JumpDirectiveKind::DaCapoAlFine.activates_fine());
    assert!(JumpDirectiveKind::DalSegnoAlCoda.activates_coda());
    assert!(!JumpDirectiveKind::ToCoda.is_backward_jump());
}

#[test]
fn jump_stack_overflow_and_missing_anchor_diagnostics() -> Result<(), Box<dyn std::error::Error>> {
    let mut spec = VoltaFlowSpec::with_default_config();
    spec.set_uniform_measures(3, 100)?;
    spec.add_jump(JumpDirective::new(
        3,
        JumpDirectiveKind::DalSegno,
        "MISSING",
        RepeatAfterJumpPolicy::SkipRepeats,
    ))?;
    let diags = spec.validate_structure();
    assert!(
        diags
            .iter()
            .any(|d| d.code == FlowDiagnosticCode::MissingAnchorTarget)
    );
    assert!(matches!(
        spec.expand(),
        Err(VoltaFlowError::MissingAnchorTarget { .. })
    ));

    let tight_jump_cfg = FlowConfig {
        max_jump_stack_depth: 1,
        ..FlowConfig::default()
    };
    let mut spec2 = VoltaFlowSpec::new(tight_jump_cfg)?;
    spec2.set_uniform_measures(3, 100)?;
    spec2.add_anchor(AnchorMark::new(1, AnchorMarkKind::Custom, "START"))?;
    spec2.add_jump(
        JumpDirective::new(
            2,
            JumpDirectiveKind::JumpToMark,
            "START",
            RepeatAfterJumpPolicy::SkipRepeats,
        )
        .with_trigger(1, 3),
    )?;
    assert!(matches!(
        spec2.expand(),
        Err(VoltaFlowError::JumpStackOverflow { depth: 2, limit: 1 })
    ));
    Ok(())
}
