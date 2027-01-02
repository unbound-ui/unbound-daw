use super::*;

#[test]
fn rational_beat_exact_arithmetic_and_ppq_roundtrip() -> Result<(), PolyrhythmGridError> {
    let a = RationalBeat::new(2, 6)?;
    assert_eq!(a.num(), 1);
    assert_eq!(a.den(), 3);
    assert!(a.is_positive());
    assert!(!a.is_zero());
    assert!(!a.is_negative());

    let b = RationalBeat::new(-4, -6)?;
    assert_eq!(b, RationalBeat::new(2, 3)?);

    let sum = a.checked_add(b)?;
    assert_eq!(sum, RationalBeat::one());
    assert_eq!(
        sum.checked_sub(RationalBeat::from_integer(1))?,
        RationalBeat::zero()
    );

    let neg = RationalBeat::new(-1, 4)?;
    assert!(neg.is_negative());
    let wrapped = neg.checked_rem_euclid(RationalBeat::one())?;
    assert_eq!(wrapped, RationalBeat::new(3, 4)?);

    let ppq = 960;
    let tick = RationalBeat::new(1, 3)?.to_ticks_rounded(ppq)?;
    assert_eq!(tick, 320);
    let back = RationalBeat::from_ticks(tick, ppq)?;
    assert_eq!(back, RationalBeat::new(1, 3)?);

    let (t480, rem) = RationalBeat::new(1, 7)?.to_ticks_with_remainder(480)?;
    assert_eq!(t480, 69);
    assert_eq!(rem, RationalBeat::new(-3, 7)?);
    Ok(())
}

#[test]
fn nested_tuplet_3_2_and_5_4_and_7_4_zero_cumulative_error() -> Result<(), PolyrhythmGridError> {
    let ratio_3_2 = TupletRatio::new(3, 2)?;
    let ratio_5_4 = TupletRatio::new(5, 4)?;
    let ratio_7_4 = TupletRatio::new(7, 4)?;
    assert_eq!(ratio_3_2.actual_notes(), 3);
    assert_eq!(ratio_3_2.normal_notes(), 2);

    let nested = NestedTupletSpec::new(RationalBeat::new(1, 2)?, vec![ratio_3_2, ratio_5_4])?;
    assert_eq!(nested.total_subdivisions()?, 15);
    assert_eq!(nested.effective_step()?, RationalBeat::new(4, 15)?);
    assert_eq!(nested.total_span()?, RationalBeat::from_integer(4));

    let points = nested.expand_points(RationalBeat::zero(), 480)?;
    assert_eq!(points.len(), 15);
    let last_point = match points.last() {
        Some(p) => p,
        None => return Err(PolyrhythmGridError::EmptyGrid),
    };
    let target_end_beat = nested.total_span()?.checked_sub(nested.effective_step()?)?;
    assert_eq!(last_point.exact_beat, target_end_beat);

    let delta_sum: i64 = points.iter().map(|p| p.step_tick_delta).sum();
    assert_eq!(
        delta_sum,
        last_point.quantized_tick - points[0].quantized_tick
    );

    for p in &points {
        assert!(p.sub_tick_error.num().abs() * 2 <= p.sub_tick_error.den());
    }

    let septuplet = NestedTupletSpec::new(RationalBeat::new(1, 4)?, vec![ratio_7_4])?;
    let sep_points = septuplet.expand_points(RationalBeat::from_integer(2), 480)?;
    assert_eq!(sep_points.len(), 7);
    assert_eq!(sep_points[0].quantized_tick, 960);
    let end_tick = RationalBeat::from_integer(3).to_ticks_rounded(480)?;
    let last_sep = match sep_points.last() {
        Some(p) => p,
        None => return Err(PolyrhythmGridError::EmptyGrid),
    };
    let tail_step = end_tick - last_sep.quantized_tick;
    let all_steps_sum: i64 = sep_points.iter().map(|p| p.step_tick_delta).sum::<i64>() + tail_step;
    assert_eq!(all_steps_sum, 480);
    Ok(())
}

#[test]
fn long_horizon_triplet_1000_bars_zero_drift() -> Result<(), PolyrhythmGridError> {
    let ppq = 480;
    let step = RationalBeat::new(1, 3)?;
    let bars = 1000_i128;
    let total_steps = bars * 3;
    let end_beat = step.checked_mul(RationalBeat::new(total_steps, 1)?)?;
    assert_eq!(end_beat, RationalBeat::from_integer(1000));
    let (end_tick, rem) = end_beat.to_ticks_with_remainder(ppq)?;
    assert_eq!(end_tick, 480_000);
    assert!(rem.is_zero());
    Ok(())
}

#[test]
fn polyrhythm_lcm_convergence_and_cross_accents() -> Result<(), PolyrhythmGridError> {
    let v3 = PolyrhythmVoiceSpec::new(
        "triplet_lead",
        3,
        RationalBeat::new(3, 2)?,
        RationalBeat::zero(),
        AccentTemplate::new(vec![1000, 600, 500])?,
    )?;
    let v4 = PolyrhythmVoiceSpec::new(
        "quarter_pulse",
        4,
        RationalBeat::from_integer(2),
        RationalBeat::zero(),
        AccentTemplate::new(vec![900, 400, 700, 400])?,
    )?;
    assert_eq!(v3.voice_id(), "triplet_lead");
    assert_eq!(v4.pulses(), 4);

    let spec = PolyrhythmGridSpec::new(vec![v3, v4])?;
    let analysis = spec.build_cycle_analysis(RationalBeat::zero(), 480)?;

    assert_eq!(analysis.convergence_span, RationalBeat::from_integer(6));
    assert_eq!(
        analysis.voice_cycles_per_convergence.get("triplet_lead"),
        Some(&4)
    );
    assert_eq!(
        analysis.voice_cycles_per_convergence.get("quarter_pulse"),
        Some(&3)
    );
    assert_eq!(analysis.grid_slots.len(), 12);
    assert_eq!(analysis.cross_accents.len(), 12);

    let first_cross = match analysis.cross_accents.first() {
        Some(c) => c,
        None => return Err(PolyrhythmGridError::EmptyGrid),
    };
    assert_eq!(first_cross.exact_beat, RationalBeat::zero());
    assert_eq!(first_cross.quantized_tick, 0);
    assert_eq!(first_cross.peak_accent_permille, 1000);
    assert_eq!(first_cross.mean_accent_permille, 950);
    assert!(first_cross.voices.contains("triplet_lead"));
    assert!(first_cross.voices.contains("quarter_pulse"));
    Ok(())
}

#[test]
fn polyrhythm_phase_rotation_and_accent_wrapping() -> Result<(), PolyrhythmGridError> {
    let shifted = PolyrhythmVoiceSpec::new(
        "clave",
        4,
        RationalBeat::from_integer(4),
        RationalBeat::new(-1, 2)?,
        AccentTemplate::new(vec![1000, 500])?,
    )?;
    assert_eq!(shifted.phase_rotation(), RationalBeat::new(7, 2)?);

    let steady = PolyrhythmVoiceSpec::new(
        "kick",
        4,
        RationalBeat::from_integer(4),
        RationalBeat::zero(),
        AccentTemplate::uniform(800)?,
    )?;

    let spec = PolyrhythmGridSpec::new(vec![shifted, steady])?;
    let analysis = spec.build_cycle_analysis(RationalBeat::zero(), 480)?;

    assert_eq!(analysis.convergence_span, RationalBeat::from_integer(4));
    assert_eq!(analysis.cross_accents.len(), 0);
    assert_eq!(analysis.grid_slots.len(), 8);

    let half_beat = RationalBeat::new(1, 2)?;
    let half_beat_slot = analysis
        .grid_slots
        .iter()
        .find(|s| s.exact_beat == half_beat);
    let slot = match half_beat_slot {
        Some(s) => s,
        None => return Err(PolyrhythmGridError::EmptyGrid),
    };
    assert_eq!(slot.quantized_tick, 240);
    assert_eq!(slot.voice_accents.get("clave"), Some(&500));
    Ok(())
}

#[test]
fn magnetic_quantize_strength_and_human_groove_preserve() -> Result<(), PolyrhythmGridError> {
    let v3 = PolyrhythmVoiceSpec::new(
        "poly_3",
        3,
        RationalBeat::from_integer(1),
        RationalBeat::zero(),
        AccentTemplate::new(vec![1000, 600, 600])?,
    )?;
    let v4 = PolyrhythmVoiceSpec::new(
        "poly_4",
        4,
        RationalBeat::from_integer(1),
        RationalBeat::zero(),
        AccentTemplate::new(vec![950, 500, 750, 500])?,
    )?;
    let analysis =
        PolyrhythmGridSpec::new(vec![v3, v4])?.build_cycle_analysis(RationalBeat::zero(), 480)?;

    let events = vec![
        MidiNoteEvent {
            event_id: 1,
            note: 60,
            velocity: 80,
            onset_tick: 10,
            duration_ticks: 120,
        },
        MidiNoteEvent {
            event_id: 2,
            note: 64,
            velocity: 90,
            onset_tick: 170,
            duration_ticks: 120,
        },
        MidiNoteEvent {
            event_id: 3,
            note: 67,
            velocity: 70,
            onset_tick: 210,
            duration_ticks: 100,
        },
    ];

    let hard_cfg = GrooveQuantizeConfig::new(1000, 0, 0, Some(20), true)?;
    assert_eq!(hard_cfg.quantize_strength_permille(), 1000);
    assert_eq!(hard_cfg.groove_preserve_permille(), 0);
    assert!(hard_cfg.preserve_duration());

    let hard_report = quantize_midi_events_to_grid(&events, &analysis.grid_slots, hard_cfg)?;
    assert_eq!(hard_report.captured_count, 2);
    assert_eq!(hard_report.events[0].applied_onset_tick, 0);
    assert_eq!(hard_report.events[0].preserved_micro_offset_ticks, 0);
    assert_eq!(hard_report.events[1].target_grid_tick, 160);
    assert_eq!(hard_report.events[1].applied_onset_tick, 160);
    assert!(!hard_report.events[2].captured_by_magnet);
    assert_eq!(hard_report.events[2].applied_onset_tick, 210);

    let groove_cfg = GrooveQuantizeConfig::new(1000, 300, 500, None, false)?;
    let groove_report = quantize_midi_events_to_grid(&events, &analysis.grid_slots, groove_cfg)?;
    assert_eq!(groove_report.captured_count, 3);
    assert_eq!(groove_report.events[0].applied_onset_tick, 3);
    assert_eq!(groove_report.events[0].preserved_micro_offset_ticks, 3);
    assert_eq!(groove_report.events[0].applied_duration_ticks, 127);
    assert!(groove_report.events[0].adjusted_velocity > 80);
    assert!(groove_report.mean_abs_shift_ticks_x100 > 0);
    assert!(groove_report.max_abs_preserved_offset_ticks >= 3);
    Ok(())
}

#[test]
fn invalid_ratios_and_parameters_return_chinese_errors() {
    let cases: Vec<Result<(), PolyrhythmGridError>> = vec![
        RationalBeat::new(1, 0).map(|_| ()),
        TupletRatio::new(0, 2).map(|_| ()),
        TupletRatio::new(3, 0).map(|_| ()),
        TupletRatio::new(5000, 4).map(|_| ()),
        NestedTupletSpec::new(RationalBeat::one(), vec![]).map(|_| ()),
        RationalBeat::one().to_ticks_rounded(0).map(|_| ()),
        AccentTemplate::new(vec![]).map(|_| ()),
        AccentTemplate::new(vec![1001]).map(|_| ()),
        PolyrhythmVoiceSpec::new(
            "  ",
            3,
            RationalBeat::one(),
            RationalBeat::zero(),
            AccentTemplate {
                weights_permille: vec![800],
            },
        )
        .map(|_| ()),
        PolyrhythmVoiceSpec::new(
            "声部一",
            0,
            RationalBeat::one(),
            RationalBeat::zero(),
            AccentTemplate {
                weights_permille: vec![800],
            },
        )
        .map(|_| ()),
        PolyrhythmVoiceSpec::new(
            "声部一",
            3,
            RationalBeat::zero(),
            RationalBeat::zero(),
            AccentTemplate {
                weights_permille: vec![800],
            },
        )
        .map(|_| ()),
        PolyrhythmGridSpec::new(vec![]).map(|_| ()),
        GrooveQuantizeConfig::new(1200, 0, 0, None, true).map(|_| ()),
        GrooveQuantizeConfig::new(500, 1200, 0, None, true).map(|_| ()),
        GrooveQuantizeConfig::new(500, 200, 1200, None, true).map(|_| ()),
        GrooveQuantizeConfig::new(500, 200, 100, Some(-5), true).map(|_| ()),
        quantize_midi_events_to_grid(
            &[],
            &[],
            GrooveQuantizeConfig {
                quantize_strength_permille: 500,
                groove_preserve_permille: 0,
                accent_velocity_influence_permille: 0,
                magnetic_window_ticks: None,
                preserve_duration: true,
            },
        )
        .map(|_| ()),
    ];

    for case in cases {
        assert!(case.is_err());
        if let Err(err) = case {
            let msg = err.to_string();
            assert!(!msg.is_empty());
            assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
            assert!(!msg.chars().any(|c| c.is_ascii_alphabetic()));
        }
    }
}

#[test]
fn duplicate_voice_id_rejected_with_chinese_message() -> Result<(), PolyrhythmGridError> {
    let v1 = PolyrhythmVoiceSpec::new(
        "snare",
        3,
        RationalBeat::one(),
        RationalBeat::zero(),
        AccentTemplate::uniform(800)?,
    )?;
    let v2 = PolyrhythmVoiceSpec::new(
        "snare",
        4,
        RationalBeat::one(),
        RationalBeat::zero(),
        AccentTemplate::uniform(700)?,
    )?;
    let res = PolyrhythmGridSpec::new(vec![v1, v2]);
    assert!(matches!(res, Err(PolyrhythmGridError::DuplicateVoiceId(_))));
    if let Err(err) = res {
        assert!(err.to_string().contains("重复声部标识"));
    }
    Ok(())
}
