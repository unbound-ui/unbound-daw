use super::{
    ChordQuality, ChordSymbol, ChordToneRole, LowIntervalLimitPolicy, PitchClass, PitchRange,
    StrumCurve, StrumDirection, StrumSpec, TensionAlteration, VelocityCurve, VoiceLeadingConfig,
    VoicingError, VoicingStyle, apply_voicing_transform, build_close_voicing, build_voicing,
    count_common_tones, expand_strum_events, l1_voice_leading_distance,
    render_progression_strum_timeline, solve_progression_voice_leading,
};

fn default_strum_spec(direction: StrumDirection, curve: StrumCurve) -> StrumSpec {
    StrumSpec {
        direction,
        total_spread_ticks: 60,
        timing_curve: curve,
        velocity_curve: VelocityCurve {
            start_velocity: 84,
            end_velocity: 102,
            accent_bass_bonus: 4,
            accent_top_bonus: 6,
        },
        gate_ticks: 480,
        trim_to_chord_end: true,
        ppq: 480,
        bpm_x100: 12000,
    }
}

#[test]
fn chord_tone_formulas_cover_triads_sevenths_extended_and_alterations() {
    let c_maj13 = ChordSymbol::new(PitchClass::from_semitone(0), ChordQuality::Major13)
        .with_alteration(TensionAlteration::Sharp11)
        .with_alteration(TensionAlteration::Omit5);
    let roles = c_maj13.tone_roles();
    assert_eq!(roles.get(&ChordToneRole::Root), Some(&0));
    assert_eq!(roles.get(&ChordToneRole::Third), Some(&4));
    assert_eq!(roles.get(&ChordToneRole::Fifth), None);
    assert_eq!(roles.get(&ChordToneRole::Seventh), Some(&11));
    assert_eq!(roles.get(&ChordToneRole::Ninth), Some(&14));
    assert_eq!(roles.get(&ChordToneRole::Eleventh), Some(&18));
    assert_eq!(roles.get(&ChordToneRole::Thirteenth), Some(&21));

    let g7_alt = ChordSymbol::new(PitchClass::from_semitone(7), ChordQuality::Altered7)
        .with_bass(PitchClass::from_semitone(1));
    assert_eq!(g7_alt.root.symbol(), "G");
    assert_eq!(g7_alt.semitone_offsets(), vec![0, 4, 6, 10, 15, 20]);
    assert!(
        g7_alt
            .pitch_classes()
            .contains(&PitchClass::from_semitone(1))
    );

    let d_min9 = ChordSymbol::new(PitchClass::from_semitone(2), ChordQuality::Minor9)
        .with_alteration(TensionAlteration::OmitRoot);
    assert_eq!(d_min9.semitone_offsets(), vec![3, 7, 10, 14]);
}

#[test]
fn drop2_drop3_drop24_and_open_voicing_transforms_are_exact() -> Result<(), VoicingError> {
    let cmaj7 = ChordSymbol::new(PitchClass::from_semitone(0), ChordQuality::Major7);
    let close = build_close_voicing(&cmaj7, 4, 0)?;
    assert_eq!(close, vec![60, 64, 67, 71]);

    let drop2 = apply_voicing_transform(&close, VoicingStyle::Drop2)?;
    assert_eq!(drop2, vec![55, 60, 64, 71]);

    let drop3 = apply_voicing_transform(&close, VoicingStyle::Drop3)?;
    assert_eq!(drop3, vec![52, 60, 67, 71]);

    let drop24 = apply_voicing_transform(&close, VoicingStyle::Drop2And4)?;
    assert_eq!(drop24, vec![48, 55, 64, 71]);

    let open = apply_voicing_transform(&close, VoicingStyle::OpenSpread)?;
    assert_eq!(open, vec![60, 67, 76, 83]);
    Ok(())
}

#[test]
fn bill_evans_rootless_ab_ii_v_i_yields_minimal_semitone_motion() -> Result<(), VoicingError> {
    let dm9 = ChordSymbol::new(PitchClass::from_semitone(2), ChordQuality::Minor9);
    let g13 = ChordSymbol::new(PitchClass::from_semitone(7), ChordQuality::Dominant13);
    let cmaj9 = ChordSymbol::new(PitchClass::from_semitone(0), ChordQuality::Major9);

    let dm9_a = build_voicing(&dm9, VoicingStyle::RootlessTypeA, 3, 0)?;
    let g13_b = build_voicing(&g13, VoicingStyle::RootlessTypeB, 2, 0)?;
    let cmaj9_a = build_voicing(&cmaj9, VoicingStyle::RootlessTypeA, 3, 0)?;

    assert_eq!(dm9_a, vec![53, 57, 60, 64]);
    assert_eq!(g13_b, vec![53, 57, 59, 64]);
    assert_eq!(cmaj9_a, vec![52, 55, 59, 62]);
    assert_eq!(l1_voice_leading_distance(&dm9_a, &g13_b), 1);
    assert_eq!(count_common_tones(&dm9_a, &g13_b), 3);
    assert_eq!(l1_voice_leading_distance(&g13_b, &cmaj9_a), 5);
    Ok(())
}

#[test]
fn voice_leading_optimizer_minimizes_ii_v_i_drop2_l1_distance() -> Result<(), VoicingError> {
    let progression = vec![
        ChordSymbol::new(PitchClass::from_semitone(2), ChordQuality::Minor7),
        ChordSymbol::new(PitchClass::from_semitone(7), ChordQuality::Dominant7),
        ChordSymbol::new(PitchClass::from_semitone(0), ChordQuality::Major7),
    ];

    let config = VoiceLeadingConfig::jazz_default(VoicingStyle::Drop2)?;
    let solution = solve_progression_voice_leading(&progression, &config)?;

    assert_eq!(solution.steps.len(), 3);
    for step in &solution.steps {
        assert!(config.range.contains_all(&step.midi_notes));
        assert!(step.low_interval_violations.is_empty());
    }

    let naive_dm7 = build_voicing(&progression[0], VoicingStyle::Drop2, 4, 0)?;
    let naive_g7 = build_voicing(&progression[1], VoicingStyle::Drop2, 4, 0)?;
    let naive_cmaj7 = build_voicing(&progression[2], VoicingStyle::Drop2, 4, 0)?;
    let naive_total = l1_voice_leading_distance(&naive_dm7, &naive_g7)
        + l1_voice_leading_distance(&naive_g7, &naive_cmaj7);

    assert!(solution.total_l1_distance < naive_total);
    assert!(solution.total_l1_distance <= 10);
    assert!(solution.total_common_tones >= 2);
    Ok(())
}

#[test]
fn low_interval_limit_detects_muddy_bass_and_blocks_narrow_low_range() -> Result<(), VoicingError> {
    let policy = LowIntervalLimitPolicy::standard_jazz();
    let muddy = vec![36, 40, 43, 47];
    let violations = policy.check_voicing(&muddy);
    assert!(!violations.is_empty());
    assert_eq!(violations[0].lower_note, 36);
    assert_eq!(violations[0].interval_semitones, 4);
    assert_eq!(violations[0].min_allowed_lower_note, 46);

    let clean = vec![52, 60, 67, 71];
    assert!(policy.check_voicing(&clean).is_empty());

    let progression = vec![ChordSymbol::new(
        PitchClass::from_semitone(0),
        ChordQuality::Major7,
    )];
    let strict_low_range = PitchRange::new(36, 50)?;
    let config = VoiceLeadingConfig {
        range: strict_low_range,
        preferred_center_midi: 42,
        style: VoicingStyle::Close,
        allow_rootless_ab_switch: false,
        low_interval_policy: policy,
        reject_low_interval_violations: true,
        low_interval_penalty: 24,
        center_gravity_weight: 1,
        parallel_perfect_penalty: 4,
    };

    let err = solve_progression_voice_leading(&progression, &config);
    assert!(matches!(
        err,
        Err(VoicingError::NoValidVoicingInRange {
            chord_index: 0,
            blocked_by_low_interval_limit: true,
            ..
        })
    ));
    if let Err(reason) = err {
        let msg = reason.to_string();
        assert!(msg.contains("低音避浑浊间隔限制"));
    }
    Ok(())
}

#[test]
fn invalid_pitch_range_and_style_constraints_return_simplified_chinese_errors() {
    let inverted = PitchRange::new(72, 60);
    assert!(matches!(
        inverted,
        Err(VoicingError::InvalidPitchRange { .. })
    ));
    if let Err(err) = inverted {
        assert!(err.to_string().contains("音域下限不能高于音域上限"));
    }

    let overflow = PitchRange::new(60, 128);
    assert!(matches!(
        overflow,
        Err(VoicingError::InvalidPitchRange { .. })
    ));
    if let Err(err) = overflow {
        assert!(err.to_string().contains("合法 MIDI 范围"));
    }

    let triad = ChordSymbol::new(PitchClass::from_semitone(0), ChordQuality::MajorTriad);
    let drop2_triad = build_voicing(&triad, VoicingStyle::Drop2, 4, 0);
    assert!(matches!(
        drop2_triad,
        Err(VoicingError::InsufficientNotesForStyle {
            style: VoicingStyle::Drop2,
            required: 4,
            actual: 3,
        })
    ));
    if let Err(err) = drop2_triad {
        assert!(err.to_string().contains("至少需要 4 个音符"));
    }

    let bad_inv = build_close_voicing(&triad, 4, 5);
    assert!(matches!(
        bad_inv,
        Err(VoicingError::InvalidInversion { .. })
    ));
    if let Err(err) = bad_inv {
        assert!(err.to_string().contains("非法转位序号"));
    }
}

#[test]
fn strum_spread_expands_down_up_timing_curves_and_velocity_gradients() -> Result<(), VoicingError> {
    let voicing = vec![55, 60, 64, 71];
    let down_spec = default_strum_spec(StrumDirection::Down, StrumCurve::EaseIn);
    let down_events = expand_strum_events(&voicing, 960, 0, &down_spec)?;

    assert_eq!(down_events.len(), 4);
    assert_eq!(down_events[0].midi_note, 55);
    assert_eq!(down_events[3].midi_note, 71);
    assert_eq!(down_events[0].offset_ticks, 0);
    assert_eq!(down_events[3].offset_ticks, 60);
    assert!(down_events[1].offset_ticks < 20);
    assert_eq!(down_events[0].start_tick, 960);
    assert_eq!(down_events[3].start_tick, 1020);
    assert_eq!(down_events[3].duration_ticks, 420);
    assert_eq!(down_events[0].velocity, 88);
    assert_eq!(down_events[3].velocity, 108);

    let up_spec = default_strum_spec(StrumDirection::Up, StrumCurve::EaseOut);
    let up_events = expand_strum_events(&voicing, 1440, 1, &up_spec)?;
    assert_eq!(up_events[0].midi_note, 71);
    assert_eq!(up_events[3].midi_note, 55);
    assert!(up_events[1].offset_ticks > 20);
    assert!((up_events[3].offset_ms - 62.5).abs() < 0.01);
    Ok(())
}

#[test]
fn progression_pipeline_supports_alternate_inside_out_and_rootless_ab_switching()
-> Result<(), VoicingError> {
    let progression = vec![
        ChordSymbol::new(PitchClass::from_semitone(2), ChordQuality::Minor9),
        ChordSymbol::new(PitchClass::from_semitone(7), ChordQuality::Dominant13),
        ChordSymbol::new(PitchClass::from_semitone(0), ChordQuality::Major9),
    ];
    let config = VoiceLeadingConfig::jazz_default(VoicingStyle::RootlessTypeA)?;
    let solution = solve_progression_voice_leading(&progression, &config)?;
    assert!(solution.total_l1_distance <= 8);

    let alt_spec = default_strum_spec(
        StrumDirection::AlternateDownFirst,
        StrumCurve::HumanizedSCurve,
    );
    let timeline = render_progression_strum_timeline(&solution, 480, &alt_spec)?;
    assert_eq!(timeline.len(), 3);
    let bar0 = timeline.get(&0);
    let bar1 = timeline.get(&1);
    assert!(bar0.is_some());
    assert!(bar1.is_some());
    if let (Some(b0), Some(b1)) = (bar0, bar1) {
        assert!(b0[0].midi_note < b0[b0.len() - 1].midi_note);
        assert!(b1[0].midi_note > b1[b1.len() - 1].midi_note);
    }

    let inside_out_spec = default_strum_spec(StrumDirection::InsideOut, StrumCurve::Linear);
    let io_events = expand_strum_events(&[55, 60, 64, 71], 0, 0, &inside_out_spec)?;
    assert_eq!(io_events[0].midi_note, 64);
    assert_eq!(io_events[1].midi_note, 60);

    let bad_spec = StrumSpec {
        total_spread_ticks: 500,
        ..default_strum_spec(StrumDirection::OutsideIn, StrumCurve::Linear)
    };
    let err = expand_strum_events(&[55, 60, 64, 71], 0, 0, &bad_spec);
    assert!(matches!(
        err,
        Err(VoicingError::InvalidStrumParameter { .. })
    ));
    if let Err(reason) = err {
        assert!(reason.to_string().contains("扫弦总展宽必须小于和弦时值"));
    }
    Ok(())
}
