use super::*;

#[test]
fn test_chord_spec_building_triads_sevenths_ninths_and_tensions() {
    let cmaj7 = ChordSpec::new(PitchClass::C, ChordQuality::Major7);
    assert_eq!(cmaj7.effective_intervals(), vec![0, 4, 7, 11]);
    assert_eq!(cmaj7.format_symbol(), "Cmaj7");
    assert!(cmaj7.chinese_summary().contains("大七和弦"));

    let g7_ext = ChordSpec::new(PitchClass::G, ChordQuality::Dominant7)
        .with_tension(TensionKind::Natural9)
        .with_tension(TensionKind::Sharp11)
        .with_omit_fifth()
        .with_bass(PitchClass::F);
    assert_eq!(g7_ext.effective_intervals(), vec![0, 4, 10, 14, 18]);
    assert_eq!(g7_ext.format_symbol(), "G7(9,#11)/F");
    assert!(g7_ext.chinese_summary().contains("附加延伸音"));
    assert!(g7_ext.chinese_summary().contains("低音指定为F音"));

    let dsus4 = ChordSpec::new(PitchClass::D, ChordQuality::Sus4);
    assert_eq!(dsus4.effective_intervals(), vec![0, 5, 7]);
    assert_eq!(dsus4.format_symbol(), "Dsus4");
}

#[test]
fn test_chord_recognition_root_and_inversions() -> Result<(), VoicingSpecError> {
    let cmaj7_root = recognize_best_chord(&[48, 52, 55, 59])?;
    assert_eq!(cmaj7_root.root, PitchClass::C);
    assert_eq!(cmaj7_root.quality, ChordQuality::Major7);
    assert_eq!(cmaj7_root.inversion, 0);
    assert_eq!(cmaj7_root.symbol, "Cmaj7");
    assert!(cmaj7_root.confidence >= 900);
    assert!(cmaj7_root.chinese_description.contains("原位"));

    let cmaj7_first_inv = recognize_best_chord(&[52, 55, 59, 60])?;
    assert_eq!(cmaj7_first_inv.root, PitchClass::C);
    assert_eq!(cmaj7_first_inv.quality, ChordQuality::Major7);
    assert_eq!(cmaj7_first_inv.bass, PitchClass::E);
    assert_eq!(cmaj7_first_inv.inversion, 1);
    assert_eq!(cmaj7_first_inv.symbol, "Cmaj7/E");
    assert!(cmaj7_first_inv.chinese_description.contains("第一转位"));

    let dm9 = recognize_best_chord(&[50, 53, 57, 60, 64])?;
    assert_eq!(dm9.root, PitchClass::D);
    assert_eq!(dm9.quality, ChordQuality::Minor9);
    assert_eq!(dm9.symbol, "Dm9");
    Ok(())
}

#[test]
fn test_drop2_drop3_drop24_and_spread_layouts() -> Result<(), VoicingSpecError> {
    let close = vec![60, 64, 67, 71];

    let drop2 = apply_layout(&close, VoicingLayout::Drop2)?;
    assert_eq!(drop2, vec![55, 60, 64, 71]);

    let drop3 = apply_layout(&close, VoicingLayout::Drop3)?;
    assert_eq!(drop3, vec![52, 60, 67, 71]);

    let drop24 = apply_layout(&close, VoicingLayout::Drop2And4)?;
    assert_eq!(drop24, vec![48, 55, 64, 71]);

    let spread = apply_layout(&close, VoicingLayout::Spread)?;
    assert_eq!(spread[0], 48);
    assert!(spread[spread.len() - 1] >= 71);
    assert!(spread[spread.len() - 1] - spread[0] > close[3] - close[0]);

    let triad = vec![60, 64, 67];
    let drop3_err = apply_layout(&triad, VoicingLayout::Drop3);
    assert!(matches!(
        drop3_err,
        Err(VoicingSpecError::InsufficientVoices(
            VoicingLayout::Drop3,
            3,
            4
        ))
    ));
    Ok(())
}

#[test]
fn test_inversions_and_voicing_generation_within_register() -> Result<(), VoicingSpecError> {
    let chord = ChordSpec::new(PitchClass::F, ChordQuality::Major7);
    let register = RegisterBounds::new(45, 76, 30)?;
    let mut cfg = VoicingConfig::default_for_layout(VoicingLayout::Drop2);
    cfg.register = register;
    cfg.inversion = 2;
    cfg.target_center_midi = 60;

    let voiced = build_voicing(&chord, &cfg)?;
    assert_eq!(voiced.layout, VoicingLayout::Drop2);
    assert_eq!(voiced.inversion, 2);
    assert_eq!(voiced.notes.len(), 4);
    assert!(voiced.notes.iter().all(|&n| (45..=76).contains(&n)));
    assert!(voiced.notes.windows(2).all(|w| w[0] < w[1]));

    let bad_inv_cfg = VoicingConfig {
        inversion: 6,
        ..cfg
    };
    let err = build_voicing(&chord, &bad_inv_cfg);
    assert!(matches!(
        err,
        Err(VoicingSpecError::InversionOutOfRange(6, 3))
    ));
    Ok(())
}

#[test]
fn test_parallel_fifths_and_octaves_detection() -> Result<(), VoicingSpecError> {
    let cfg = VoiceLeadingConfig::default();

    let tr_fifth = analyze_voice_leading(&[48, 55, 60], &[50, 57, 62], &cfg)?;
    let has_p5 = tr_fifth
        .violations
        .iter()
        .any(|v| v.kind == VoiceLeadingViolationKind::ParallelFifth);
    let has_p8 = tr_fifth
        .violations
        .iter()
        .any(|v| v.kind == VoiceLeadingViolationKind::ParallelOctave);
    assert!(has_p5);
    assert!(has_p8);
    assert!(tr_fifth.chinese_diagnosis.contains("约束提示"));
    for v in &tr_fifth.violations {
        assert!(!v.message.is_empty());
    }
    Ok(())
}

#[test]
fn test_voice_crossing_and_excessive_leap_detection() -> Result<(), VoicingSpecError> {
    let mut cfg = VoiceLeadingConfig::default();
    cfg.max_single_voice_leap = 5;

    let tr = analyze_voice_leading(&[48, 55, 60], &[57, 52, 69], &cfg)?;
    let has_crossing = tr
        .violations
        .iter()
        .any(|v| v.kind == VoiceLeadingViolationKind::VoiceCrossing);
    let has_leap = tr
        .violations
        .iter()
        .any(|v| v.kind == VoiceLeadingViolationKind::ExcessiveLeap);
    assert!(has_crossing);
    assert!(has_leap);
    assert_eq!(tr.max_voice_leap, 9);
    Ok(())
}

#[test]
fn test_common_tone_retention_and_smooth_step_optimization() -> Result<(), VoicingSpecError> {
    let cfg = VoiceLeadingConfig::default();
    let dm7_prev = vec![50, 53, 57, 60];
    let g7 = ChordSpec::new(PitchClass::G, ChordQuality::Dominant7);

    let (best_voicing, transition) = optimize_next_voicing(&dm7_prev, &g7, &cfg)?;
    assert_eq!(best_voicing.notes.len(), 4);
    assert!(transition.total_semitone_distance <= 8);
    assert!(!transition.common_tones_retained.is_empty());
    assert!(transition.violations.is_empty());
    assert!(transition.smoothness_score >= 700);
    assert!(transition.chinese_diagnosis.contains("声部进行平滑无违规"));
    Ok(())
}

#[test]
fn test_ii_v_i_progression_global_dp_optimization() -> Result<(), VoicingSpecError> {
    let progression_chords = vec![
        ChordSpec::new(PitchClass::D, ChordQuality::Minor7),
        ChordSpec::new(PitchClass::G, ChordQuality::Dominant7),
        ChordSpec::new(PitchClass::C, ChordQuality::Major7),
        ChordSpec::new(PitchClass::A, ChordQuality::Minor7),
    ];

    let cfg = VoiceLeadingConfig {
        register: RegisterBounds::new(40, 79, 31)?,
        allowed_layouts: vec![VoicingLayout::Close, VoicingLayout::Drop2],
        allowed_inversions: vec![0, 1, 2, 3],
        ..VoiceLeadingConfig::default()
    };

    let optimized = optimize_progression(&progression_chords, &cfg)?;
    assert_eq!(optimized.voicings.len(), 4);
    assert_eq!(optimized.transitions.len(), 3);
    assert!(optimized.total_semitone_distance <= 24);
    for v in &optimized.voicings {
        assert!(
            v.notes
                .iter()
                .all(|&n| n >= cfg.register.min_midi && n <= cfg.register.max_midi)
        );
    }
    for tr in &optimized.transitions {
        let forbidden = tr.violations.iter().any(|v| {
            matches!(
                v.kind,
                VoiceLeadingViolationKind::ParallelFifth
                    | VoiceLeadingViolationKind::ParallelOctave
                    | VoiceLeadingViolationKind::VoiceCrossing
            )
        });
        assert!(!forbidden);
    }
    Ok(())
}

#[test]
fn test_velocity_layering_and_micro_strum_offsets() -> Result<(), VoicingSpecError> {
    let chord = ChordSpec::new(PitchClass::C, ChordQuality::Major9);
    let mut cfg = VoicingConfig::default_for_layout(VoicingLayout::Drop2);
    cfg.target_center_midi = 62;
    let voicing = build_voicing(&chord, &cfg)?;

    let vel_cfg = VelocityLayerConfig {
        deterministic_variation_depth: 0,
        ..VelocityLayerConfig::default()
    };
    let strum_down = StrumConfig {
        direction: StrumDirection::Down,
        curve: StrumCurve::Linear,
        total_spread_ticks: 32,
        ppq: 480,
        bpm: 120.0,
    };

    let events_down = apply_velocity_and_strum(&voicing, 0, &vel_cfg, &strum_down)?;
    assert_eq!(events_down.len(), voicing.notes.len());
    assert_eq!(events_down[0].role, VoiceRole::Bass);
    assert_eq!(
        events_down[events_down.len() - 1].role,
        VoiceRole::TopMelody
    );
    assert!(events_down[events_down.len() - 1].velocity > events_down[1].velocity);
    assert_eq!(events_down[0].tick_offset, 0);
    assert_eq!(events_down[events_down.len() - 1].tick_offset, 32);
    assert!(
        events_down
            .windows(2)
            .all(|w| w[0].tick_offset <= w[1].tick_offset)
    );

    let strum_up = StrumConfig {
        direction: StrumDirection::Up,
        ..strum_down
    };
    let events_up = apply_velocity_and_strum(&voicing, 0, &vel_cfg, &strum_up)?;
    assert_eq!(events_up[0].tick_offset, 32);
    assert_eq!(events_up[events_up.len() - 1].tick_offset, 0);

    let strum_alt_odd = StrumConfig {
        direction: StrumDirection::Alternating,
        ..strum_up
    };
    let events_alt = apply_velocity_and_strum(&voicing, 1, &vel_cfg, &strum_alt_odd)?;
    assert_eq!(events_alt[0].tick_offset, 32);
    Ok(())
}

#[test]
fn test_harmonic_analysis_report_completeness_and_chinese_output() -> Result<(), VoicingSpecError> {
    let chords = vec![
        ChordSpec::new(PitchClass::F, ChordQuality::Major7),
        ChordSpec::new(PitchClass::E, ChordQuality::Minor7),
        ChordSpec::new(PitchClass::D, ChordQuality::Minor7),
        ChordSpec::new(PitchClass::C, ChordQuality::Major7),
    ];
    let vl_cfg = VoiceLeadingConfig::default();
    let optimized = optimize_progression(&chords, &vl_cfg)?;
    let vel_cfg = VelocityLayerConfig::default();
    let strum_cfg = StrumConfig::default();

    let report = build_harmonic_analysis_report(&optimized, &vel_cfg, &strum_cfg)?;
    assert_eq!(report.steps.len(), 4);
    assert!(report.steps[0].transition_from_prev.is_none());
    assert!(report.steps[1].transition_from_prev.is_some());
    assert!(report.lowest_midi_used <= report.highest_midi_used);
    assert!((0.0..=1.0).contains(&report.common_tone_retention_ratio));
    assert!(report.chinese_summary.contains("共分析 4 个和弦"));
    assert!(report.chinese_summary.contains("平滑度"));
    assert!(!report.chinese_recommendations.is_empty());
    Ok(())
}

#[test]
fn test_error_handling_and_simplified_chinese_diagnostics() {
    let empty_rec = recognize_chord(&[]);
    assert!(matches!(empty_rec, Err(VoicingSpecError::EmptyInput(_))));
    if let Err(err) = empty_rec {
        assert!(err.to_string().contains("不能为空"));
    }

    let out_of_range = recognize_chord(&[60, 128]);
    assert!(matches!(
        out_of_range,
        Err(VoicingSpecError::MidiNoteOutOfRange(128))
    ));
    if let Err(err) = out_of_range {
        assert!(err.to_string().contains("超出合法范围"));
    }

    let bad_register = RegisterBounds::new(72, 60, 24);
    assert!(matches!(
        bad_register,
        Err(VoicingSpecError::InvalidRegisterBounds(72, 60))
    ));
    if let Err(err) = bad_register {
        assert!(err.to_string().contains("音域边界无效"));
    }

    let bad_vel = VelocityLayerConfig {
        min_velocity: 100,
        max_velocity: 80,
        ..VelocityLayerConfig::default()
    };
    let vel_err = bad_vel.validate();
    assert!(matches!(
        vel_err,
        Err(VoicingSpecError::InvalidVelocityRange(100, 80))
    ));
    if let Err(err) = vel_err {
        assert!(err.to_string().contains("力度分层范围无效"));
    }

    let bad_strum = StrumConfig {
        bpm: 0.0,
        ..StrumConfig::default()
    };
    let strum_err = bad_strum.validate();
    assert!(matches!(
        strum_err,
        Err(VoicingSpecError::InvalidStrumConfig(_))
    ));
    if let Err(err) = strum_err {
        assert!(err.to_string().contains("微扫弦配置无效"));
    }

    let empty_prog = optimize_progression(&[], &VoiceLeadingConfig::default());
    assert!(matches!(empty_prog, Err(VoicingSpecError::EmptyInput(_))));
    if let Err(err) = empty_prog {
        assert!(err.to_string().contains("不能为空"));
    }
}

#[test]
fn test_determinism_of_optimization_and_velocity_variation() -> Result<(), VoicingSpecError> {
    let chords = vec![
        ChordSpec::new(PitchClass::C, ChordQuality::Major7),
        ChordSpec::new(PitchClass::A, ChordQuality::Minor7),
        ChordSpec::new(PitchClass::D, ChordQuality::Minor9),
        ChordSpec::new(PitchClass::G, ChordQuality::Dominant13),
    ];
    let vl_cfg = VoiceLeadingConfig::default();
    let vel_cfg = VelocityLayerConfig::default();
    let strum_cfg = StrumConfig {
        direction: StrumDirection::Alternating,
        curve: StrumCurve::Decelerating,
        total_spread_ticks: 28,
        ppq: 480,
        bpm: 112.0,
    };

    let run_a = optimize_progression(&chords, &vl_cfg)?;
    let run_b = optimize_progression(&chords, &vl_cfg)?;
    assert_eq!(run_a, run_b);

    let report_a = build_harmonic_analysis_report(&run_a, &vel_cfg, &strum_cfg)?;
    let report_b = build_harmonic_analysis_report(&run_b, &vel_cfg, &strum_cfg)?;
    assert_eq!(report_a, report_b);
    Ok(())
}

#[test]
fn test_hidden_parallels_and_register_violation_diagnostics() -> Result<(), VoicingSpecError> {
    let mut cfg = VoiceLeadingConfig::default();
    cfg.forbid_hidden_parallels = true;
    cfg.register = RegisterBounds::new(48, 72, 24)?;

    let tr = analyze_voice_leading(&[48, 55, 64], &[50, 58, 74], &cfg)?;
    let has_out_of_reg = tr
        .violations
        .iter()
        .any(|v| v.kind == VoiceLeadingViolationKind::OutOfRegister);
    assert!(has_out_of_reg);

    let tr_hidden = analyze_voice_leading(&[48, 55, 62], &[53, 57, 65], &cfg)?;
    let has_hidden = tr_hidden
        .violations
        .iter()
        .any(|v| v.kind == VoiceLeadingViolationKind::HiddenParallel);
    assert!(has_hidden);
    Ok(())
}
