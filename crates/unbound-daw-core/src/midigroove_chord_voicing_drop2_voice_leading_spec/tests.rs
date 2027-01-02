use std::collections::BTreeMap;

use super::{
    ChordQuality, ChordSymbol, LowIntervalLimitRule, PitchClass, RangeConstraint,
    VoiceLeadingConfig, Voicing, VoicingError, VoicingLayout, apply_voicing_layout,
    audit_and_clamp_range, audit_low_interval_limits, build_close_voicing,
    solve_optimal_progression, solve_pairwise_voice_leading,
};

fn pc(value: u8) -> Result<PitchClass, String> {
    PitchClass::new(value).map_err(|err| err.to_string())
}

#[test]
fn test_triad_and_seventh_close_inversions() -> Result<(), String> {
    let c_maj = ChordSymbol::new(pc(0)?, ChordQuality::MajorTriad);
    let root_pos = build_close_voicing(&c_maj, 0, 60).map_err(|e| e.to_string())?;
    assert_eq!(root_pos.notes, vec![60, 64, 67]);

    let first_inv = build_close_voicing(&c_maj, 1, 60).map_err(|e| e.to_string())?;
    assert_eq!(first_inv.notes, vec![64, 67, 72]);

    let second_inv = build_close_voicing(&c_maj, 2, 60).map_err(|e| e.to_string())?;
    assert_eq!(second_inv.notes, vec![67, 72, 76]);

    let c_maj7 = ChordSymbol::new(pc(0)?, ChordQuality::Major7);
    let third_inv = build_close_voicing(&c_maj7, 3, 60).map_err(|e| e.to_string())?;
    assert_eq!(third_inv.notes, vec![71, 72, 76, 79]);
    Ok(())
}

#[test]
fn test_drop2_and_drop3_voicings() -> Result<(), String> {
    let c_maj7 = ChordSymbol::new(pc(0)?, ChordQuality::Major7);
    let drop2 =
        apply_voicing_layout(&c_maj7, VoicingLayout::Drop2, 0, 60).map_err(|e| e.to_string())?;
    assert_eq!(drop2.notes, vec![55, 60, 64, 71]);
    assert_eq!(drop2.layout, VoicingLayout::Drop2);

    let drop3 =
        apply_voicing_layout(&c_maj7, VoicingLayout::Drop3, 0, 60).map_err(|e| e.to_string())?;
    assert_eq!(drop3.notes, vec![52, 60, 67, 71]);
    assert_eq!(drop3.layout, VoicingLayout::Drop3);

    let triad = ChordSymbol::new(pc(0)?, ChordQuality::MajorTriad);
    let err = apply_voicing_layout(&triad, VoicingLayout::Drop2, 0, 60);
    assert!(matches!(
        err,
        Err(VoicingError::UnsupportedLayoutForChord {
            layout: VoicingLayout::Drop2,
            quality: ChordQuality::MajorTriad
        })
    ));
    Ok(())
}

#[test]
fn test_rootless_type_a_and_type_b_for_seventh_and_ninth() -> Result<(), String> {
    let d_min9 = ChordSymbol::new(pc(2)?, ChordQuality::Minor9);
    let type_a = apply_voicing_layout(&d_min9, VoicingLayout::RootlessA, 0, 48)
        .map_err(|e| e.to_string())?;
    assert_eq!(type_a.notes, vec![53, 57, 60, 64]);

    let g_dom9 = ChordSymbol::new(pc(7)?, ChordQuality::Dominant9);
    let type_b = apply_voicing_layout(&g_dom9, VoicingLayout::RootlessB, 0, 48)
        .map_err(|e| e.to_string())?;
    assert_eq!(type_b.notes, vec![65, 69, 71, 74]);

    let g_dom7b9 = ChordSymbol::new(pc(7)?, ChordQuality::Dominant7Flat9);
    let flat9_a = apply_voicing_layout(&g_dom7b9, VoicingLayout::RootlessA, 0, 48)
        .map_err(|e| e.to_string())?;
    assert_eq!(flat9_a.notes, vec![59, 62, 65, 68]);
    Ok(())
}

#[test]
fn test_low_interval_limit_audit_detects_muddy_voicing() -> Result<(), String> {
    let rules = LowIntervalLimitRule::standard_limits();
    let muddy = Voicing {
        notes: vec![36, 40, 43, 47],
        layout: VoicingLayout::Close,
        inversion: 0,
    };
    let violations = audit_low_interval_limits(&muddy, &rules);
    assert!(!violations.is_empty());
    assert!(
        violations
            .iter()
            .any(|v| v.message.contains("低音浊度越界"))
    );

    let clean = Voicing {
        notes: vec![48, 55, 64, 71],
        layout: VoicingLayout::Drop2,
        inversion: 0,
    };
    let clean_violations = audit_low_interval_limits(&clean, &rules);
    assert!(clean_violations.is_empty());
    Ok(())
}

#[test]
fn test_fixed_range_clamping_audit() -> Result<(), String> {
    let range = RangeConstraint::new(48, 72).map_err(|e| e.to_string())?;
    let wide = Voicing {
        notes: vec![36, 52, 64, 83],
        layout: VoicingLayout::Drop3,
        inversion: 0,
    };
    let report = audit_and_clamp_range(&wide, range).map_err(|e| e.to_string())?;
    assert!(!report.in_range);
    assert_eq!(report.out_of_range_notes, vec![36, 83]);
    assert!(
        report
            .clamped_voicing
            .notes
            .iter()
            .all(|&n| range.contains(n))
    );
    assert_eq!(report.clamped_voicing.notes, vec![48, 52, 64, 71]);
    assert!(!report.diagnostics.is_empty());
    Ok(())
}

#[test]
fn test_pairwise_voice_leading_minimizes_distance_and_penalizes_crossing() {
    let config = VoiceLeadingConfig::default_jazz();
    let prev = Voicing {
        notes: vec![53, 57, 60, 64],
        layout: VoicingLayout::RootlessA,
        inversion: 0,
    };
    let next = Voicing {
        notes: vec![53, 57, 59, 64],
        layout: VoicingLayout::RootlessB,
        inversion: 0,
    };
    let trans = solve_pairwise_voice_leading(&prev, &next, &config);
    assert_eq!(trans.total_semitone_distance, 1);
    assert_eq!(trans.voice_crossing_count, 0);
    assert_eq!(trans.common_tone_count, 3);
}

#[test]
fn test_dp_ii_v_i_optimal_progression_voice_leading() -> Result<(), String> {
    let progression = vec![
        ChordSymbol::new(pc(2)?, ChordQuality::Minor9),
        ChordSymbol::new(pc(7)?, ChordQuality::Dominant9),
        ChordSymbol::new(pc(0)?, ChordQuality::Major9),
    ];
    let mut config = VoiceLeadingConfig::default_jazz();
    config.allowed_layouts = vec![VoicingLayout::RootlessA, VoicingLayout::RootlessB];
    config.range = RangeConstraint::new(48, 76).map_err(|e| e.to_string())?;
    config.reject_low_interval_violations = true;

    let solution = solve_optimal_progression(&progression, &config).map_err(|e| e.to_string())?;
    assert_eq!(solution.voicings.len(), 3);
    assert_eq!(solution.transitions.len(), 2);
    assert_eq!(solution.total_low_interval_violations, 0);
    assert_eq!(solution.total_voice_crossings, 0);
    assert!(solution.total_semitone_distance <= 8);
    assert!(solution.summary_zh.contains("最优声部进行求解"));
    assert!(
        solution
            .per_chord_range_audits
            .iter()
            .all(|audit| audit.in_range)
    );
    Ok(())
}

#[test]
fn test_drop2_progression_with_strict_low_interval_enforcement() -> Result<(), String> {
    let progression = vec![
        ChordSymbol::new(pc(5)?, ChordQuality::Major7),
        ChordSymbol::new(pc(4)?, ChordQuality::Minor7),
        ChordSymbol::new(pc(2)?, ChordQuality::Minor7),
        ChordSymbol::new(pc(7)?, ChordQuality::Dominant7),
        ChordSymbol::new(pc(0)?, ChordQuality::Major7),
    ];
    let mut config = VoiceLeadingConfig::default_jazz();
    config.allowed_layouts = vec![VoicingLayout::Drop2];
    config.range = RangeConstraint::new(46, 84).map_err(|e| e.to_string())?;
    config.reject_low_interval_violations = true;

    let solution = solve_optimal_progression(&progression, &config).map_err(|e| e.to_string())?;
    assert_eq!(solution.voicings.len(), 5);
    assert!(
        solution
            .voicings
            .iter()
            .all(|v| v.layout == VoicingLayout::Drop2)
    );
    assert_eq!(solution.total_low_interval_violations, 0);
    assert_eq!(solution.total_voice_crossings, 0);
    Ok(())
}

#[test]
fn test_chinese_error_diagnostics_and_custom_lil_validation() {
    let invalid_pc = PitchClass::new(15);
    assert!(invalid_pc.is_err());
    if let Err(err) = invalid_pc {
        assert!(err.to_string().contains("无效音级编号"));
    }

    let invalid_range = RangeConstraint::new(80, 60);
    assert!(invalid_range.is_err());
    if let Err(err) = invalid_range {
        assert!(err.to_string().contains("无效音域范围"));
    }

    let mut bad_rules = BTreeMap::new();
    bad_rules.insert(15u8, 48u8);
    let custom_err = LowIntervalLimitRule::custom(bad_rules);
    assert!(custom_err.is_err());
    if let Err(err) = custom_err {
        assert!(err.to_string().contains("无效低音浊度规则"));
    }

    let config = VoiceLeadingConfig::default_jazz();
    let empty_err = solve_optimal_progression(&[], &config);
    assert!(matches!(empty_err, Err(VoicingError::EmptyProgression)));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("和弦进行列表为空"));
    }
}
