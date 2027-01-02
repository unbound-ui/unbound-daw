use super::*;

fn make_open_g_major_chord(
    chord_id: u64,
    start_tick: u64,
    bar_index: u32,
    base_note_id: u64,
    duration_ticks: u64,
    velocity: u8,
) -> ChordStrumInput {
    let pitches = [43_u8, 47, 50, 55, 59, 67];
    let mut notes = Vec::with_capacity(pitches.len());
    for (idx, &pitch) in pitches.iter().enumerate() {
        notes.push(ChordNoteInput {
            note_id: base_note_id + idx as u64,
            pitch,
            velocity,
            channel: 0,
            duration_ticks,
            string_index: Some((6 - idx) as u8),
        });
    }
    ChordStrumInput {
        chord_id,
        start_tick,
        bar_index,
        direction_override: None,
        mute_override: None,
        accent: false,
        notes,
    }
}

fn make_shuffled_chord(chord_id: u64, start_tick: u64, base_note_id: u64) -> ChordStrumInput {
    let pitches = [64_u8, 40, 59, 47, 55, 52];
    let mut notes = Vec::with_capacity(pitches.len());
    for (idx, &pitch) in pitches.iter().enumerate() {
        notes.push(ChordNoteInput {
            note_id: base_note_id + idx as u64,
            pitch,
            velocity: 96,
            channel: 0,
            duration_ticks: 480,
            string_index: None,
        });
    }
    ChordStrumInput {
        chord_id,
        start_tick,
        bar_index: 0,
        direction_override: None,
        mute_override: None,
        accent: false,
        notes,
    }
}

#[test]
fn downstroke_and_upstroke_pitch_ordering_and_alternation() -> Result<(), StrumSpecError> {
    let mut config = StrummingSpecConfig::default();
    config.direction_mode = DirectionAlternationMode::AlternateStartDown;
    config.delay_curve = DelayCurveConfig {
        spread: SpreadUnit::Ticks(60),
        curve: DelayCurveKind::Linear,
        tension: 1.0,
        upstroke_spread_scale: 0.80,
        proportional_to_string_gap: false,
    };

    let engine = StrummingSpecEngine::new(config)?;
    let chords = vec![
        make_shuffled_chord(1, 0, 100),
        make_shuffled_chord(2, 960, 200),
    ];

    let report = engine.render_sequence(&chords)?;
    assert_eq!(report.downstroke_count, 1);
    assert_eq!(report.upstroke_count, 1);
    assert_eq!(report.events.len(), 12);

    let first_pitches: Vec<u8> = report.events[0..6].iter().map(|e| e.pitch).collect();
    assert_eq!(first_pitches, vec![40, 47, 52, 55, 59, 64]);
    assert_eq!(report.events[0].direction, StrumDirection::Downstroke);
    assert_eq!(report.events[0].delay_offset_ticks, 0);
    assert_eq!(report.events[5].delay_offset_ticks, 60);

    let second_pitches: Vec<u8> = report.events[6..12].iter().map(|e| e.pitch).collect();
    assert_eq!(second_pitches, vec![64, 59, 55, 52, 47, 40]);
    assert_eq!(report.events[6].direction, StrumDirection::Upstroke);
    assert_eq!(report.events[6].delay_offset_ticks, 0);
    assert_eq!(report.events[11].delay_offset_ticks, 48);

    Ok(())
}

#[test]
fn grid_beat_synced_and_bar_reset_alternation() -> Result<(), StrumSpecError> {
    let mut config = StrummingSpecConfig::default();
    config.direction_mode = DirectionAlternationMode::GridBeatSynced {
        subdivision_ticks: 480,
        down_on_even_slot: true,
    };
    let engine = StrummingSpecEngine::new(config)?;

    let chords = vec![
        make_open_g_major_chord(1, 0, 0, 10, 400, 90),
        make_open_g_major_chord(2, 480, 0, 20, 400, 90),
        make_open_g_major_chord(3, 960, 0, 30, 400, 90),
        make_open_g_major_chord(4, 1440, 0, 40, 400, 90),
    ];

    let report = engine.render_sequence(&chords)?;
    assert_eq!(report.chord_summaries.len(), 4);
    assert_eq!(
        report.chord_summaries[0].direction,
        StrumDirection::Downstroke
    );
    assert_eq!(
        report.chord_summaries[1].direction,
        StrumDirection::Upstroke
    );
    assert_eq!(
        report.chord_summaries[2].direction,
        StrumDirection::Downstroke
    );
    assert_eq!(
        report.chord_summaries[3].direction,
        StrumDirection::Upstroke
    );

    let mut reset_cfg = StrummingSpecConfig::default();
    reset_cfg.direction_mode = DirectionAlternationMode::AlternateStartDown;
    reset_cfg.reset_alternation_per_bar = true;
    let reset_engine = StrummingSpecEngine::new(reset_cfg)?;
    let bar_chords = vec![
        make_open_g_major_chord(10, 0, 0, 100, 400, 90),
        make_open_g_major_chord(11, 960, 0, 110, 400, 90),
        make_open_g_major_chord(12, 1920, 0, 120, 400, 90),
        make_open_g_major_chord(13, 3840, 1, 130, 400, 90),
    ];
    let reset_report = reset_engine.render_sequence(&bar_chords)?;
    assert_eq!(
        reset_report.chord_summaries[2].direction,
        StrumDirection::Downstroke
    );
    assert_eq!(
        reset_report.chord_summaries[3].direction,
        StrumDirection::Downstroke
    );
    Ok(())
}

#[test]
fn delay_curves_monotonicity_and_shape_characteristics() {
    let curves = [
        DelayCurveKind::Linear,
        DelayCurveKind::Accelerating,
        DelayCurveKind::Decelerating,
        DelayCurveKind::SCurve,
        DelayCurveKind::Exponential,
    ];
    for curve in curves {
        assert_eq!(evaluate_delay_curve(curve, 0.0, 1.5), 0.0);
        assert_eq!(evaluate_delay_curve(curve, 1.0, 1.5), 1.0);
        let mut prev = 0.0;
        for step in 1..=20 {
            let t = step as f64 / 20.0;
            let val = evaluate_delay_curve(curve, t, 1.5);
            assert!(val >= prev);
            assert!(val <= 1.0);
            prev = val;
        }
    }

    let mid_linear = evaluate_delay_curve(DelayCurveKind::Linear, 0.5, 1.5);
    let mid_accel = evaluate_delay_curve(DelayCurveKind::Accelerating, 0.5, 1.5);
    let mid_decel = evaluate_delay_curve(DelayCurveKind::Decelerating, 0.5, 1.5);
    let mid_exp = evaluate_delay_curve(DelayCurveKind::Exponential, 0.5, 1.5);
    let mid_scurve = evaluate_delay_curve(DelayCurveKind::SCurve, 0.5, 1.5);

    assert!((mid_linear - 0.5).abs() < 1.0e-9);
    assert!(mid_accel < 0.5);
    assert!(mid_decel > 0.5);
    assert!(mid_exp < 0.5);
    assert!((mid_scurve - 0.5).abs() < 1.0e-6);
}

#[test]
fn ms_to_ticks_precision_and_proportional_string_gap() -> Result<(), StrumSpecError> {
    let ticks_120 = ms_to_ticks_rounded(25.0, 120_000)?;
    assert_eq!(ticks_120, 48);
    let ticks_60 = ms_to_ticks_rounded(25.0, 60_000)?;
    assert_eq!(ticks_60, 24);
    assert_eq!(spec_ppq(), 960);

    let mut config = StrummingSpecConfig::default();
    config.direction_mode = DirectionAlternationMode::AlwaysDown;
    config.delay_curve = DelayCurveConfig {
        spread: SpreadUnit::Ticks(100),
        curve: DelayCurveKind::Linear,
        tension: 1.0,
        upstroke_spread_scale: 1.0,
        proportional_to_string_gap: true,
    };

    let chord = ChordStrumInput {
        chord_id: 1,
        start_tick: 0,
        bar_index: 0,
        direction_override: None,
        mute_override: None,
        accent: false,
        notes: vec![
            ChordNoteInput {
                note_id: 1,
                pitch: 40,
                velocity: 90,
                channel: 0,
                duration_ticks: 480,
                string_index: Some(6),
            },
            ChordNoteInput {
                note_id: 2,
                pitch: 44,
                velocity: 90,
                channel: 0,
                duration_ticks: 480,
                string_index: Some(5),
            },
            ChordNoteInput {
                note_id: 3,
                pitch: 60,
                velocity: 90,
                channel: 0,
                duration_ticks: 480,
                string_index: Some(1),
            },
        ],
    };

    let engine = StrummingSpecEngine::new(config)?;
    let report = engine.render_sequence(&[chord])?;
    assert_eq!(report.events[0].delay_offset_ticks, 0);
    assert_eq!(report.events[1].delay_offset_ticks, 20);
    assert_eq!(report.events[2].delay_offset_ticks, 100);
    Ok(())
}

#[test]
fn velocity_decay_slope_and_upstroke_attenuation() -> Result<(), StrumSpecError> {
    let mut config = StrummingSpecConfig::default();
    config.direction_mode = DirectionAlternationMode::AlternateStartDown;
    config.velocity_slope = VelocitySlopeConfig {
        mode: VelocitySlopeMode::LinearDecay,
        slope_ratio: 0.30,
        first_string_accent_delta: 8,
        upstroke_velocity_scale: 0.80,
        accent_step_boost: 10,
        min_velocity: 15,
        max_velocity: 127,
    };

    let engine = StrummingSpecEngine::new(config)?;
    let chords = vec![
        make_open_g_major_chord(1, 0, 0, 10, 480, 100),
        make_open_g_major_chord(2, 960, 0, 20, 480, 100),
    ];
    let report = engine.render_sequence(&chords)?;

    let down_vels: Vec<u8> = report.events[0..6]
        .iter()
        .map(|e| e.final_velocity)
        .collect();
    for pair in down_vels.windows(2) {
        assert!(pair[0] >= pair[1]);
    }
    assert!(down_vels[0] > down_vels[5]);

    let up_first_vel = report.events[6].final_velocity;
    assert!(up_first_vel < down_vels[0]);
    Ok(())
}

#[test]
fn palm_and_chuck_mute_unified_release_and_damping_cc() -> Result<(), StrumSpecError> {
    let mut config = StrummingSpecConfig::default();
    config.direction_mode = DirectionAlternationMode::CustomPattern;
    config.custom_pattern = vec![
        DirectionPatternStep::DownAccent,
        DirectionPatternStep::MuteChuckUp,
        DirectionPatternStep::Rest,
        DirectionPatternStep::Down,
    ];
    config.delay_curve.spread = SpreadUnit::Ticks(30);
    config.mute_release = MuteReleaseSpec::default();

    let engine = StrummingSpecEngine::new(config)?;
    let mut c3 = make_open_g_major_chord(4, 1920, 0, 40, 960, 100);
    c3.mute_override = Some(MuteArticulationKind::PalmMute);

    let chords = vec![
        make_open_g_major_chord(1, 0, 0, 10, 960, 100),
        make_open_g_major_chord(2, 480, 0, 20, 960, 100),
        make_open_g_major_chord(3, 960, 0, 30, 960, 100),
        c3,
    ];

    let report = engine.render_sequence(&chords)?;
    assert_eq!(report.chord_summaries.len(), 4);
    assert!(report.chord_summaries[2].skipped_rest);
    assert_eq!(report.muted_chord_count, 2);
    assert_eq!(report.mute_controls.len(), 2);
    assert_eq!(
        report.mute_controls[0].mute_kind,
        MuteArticulationKind::ChuckMute
    );
    assert_eq!(
        report.mute_controls[1].mute_kind,
        MuteArticulationKind::PalmMute
    );

    let chuck_events: Vec<&StrummedNoteEvent> =
        report.events.iter().filter(|e| e.chord_id == 2).collect();
    assert_eq!(chuck_events.len(), 6);
    let unified_end = chuck_events[0].final_end_tick;
    for ev in &chuck_events {
        assert_eq!(ev.final_end_tick, unified_end);
        assert!(ev.final_duration_ticks <= 90);
        assert_eq!(ev.mute_kind, MuteArticulationKind::ChuckMute);
    }
    Ok(())
}

#[test]
fn tail_alignment_policies_preserve_shift_align_and_clamp() -> Result<(), StrumSpecError> {
    let chord1 = make_open_g_major_chord(1, 0, 0, 10, 400, 95);
    let chord2 = make_open_g_major_chord(2, 300, 0, 20, 400, 95);

    let mut preserve_cfg = StrummingSpecConfig::default();
    preserve_cfg.direction_mode = DirectionAlternationMode::AlwaysDown;
    preserve_cfg.delay_curve.spread = SpreadUnit::Ticks(50);
    preserve_cfg.tail_alignment = TailAlignmentPolicy::PreserveOriginalEnd;
    preserve_cfg.overlap_protection.enable_same_pitch_guard = false;
    preserve_cfg.overlap_protection.enable_same_string_guard = false;
    let preserve_rep =
        StrummingSpecEngine::new(preserve_cfg)?.render_sequence(&[chord1.clone()])?;
    for ev in &preserve_rep.events {
        assert_eq!(ev.final_end_tick, 400);
    }

    let mut shift_cfg = StrummingSpecConfig::default();
    shift_cfg.direction_mode = DirectionAlternationMode::AlwaysDown;
    shift_cfg.delay_curve.spread = SpreadUnit::Ticks(50);
    shift_cfg.tail_alignment = TailAlignmentPolicy::ShiftEndWithStart;
    let shift_rep = StrummingSpecEngine::new(shift_cfg)?.render_sequence(&[chord1.clone()])?;
    for ev in &shift_rep.events {
        assert_eq!(ev.final_duration_ticks, 400);
    }
    assert_eq!(shift_rep.events[5].final_end_tick, 450);

    let mut align_cfg = StrummingSpecConfig::default();
    align_cfg.direction_mode = DirectionAlternationMode::AlwaysDown;
    align_cfg.delay_curve.spread = SpreadUnit::Ticks(50);
    align_cfg.tail_alignment = TailAlignmentPolicy::AlignToLatestStringEnd;
    let align_rep = StrummingSpecEngine::new(align_cfg)?.render_sequence(&[chord1.clone()])?;
    for ev in &align_rep.events {
        assert_eq!(ev.final_end_tick, 450);
    }

    let mut clamp_cfg = StrummingSpecConfig::default();
    clamp_cfg.direction_mode = DirectionAlternationMode::AlwaysDown;
    clamp_cfg.delay_curve.spread = SpreadUnit::Ticks(50);
    clamp_cfg.tail_alignment = TailAlignmentPolicy::ClampToNextStrum;
    clamp_cfg.overlap_protection.guard_gap_ticks = 20;
    let clamp_rep = StrummingSpecEngine::new(clamp_cfg)?.render_sequence(&[chord1, chord2])?;
    for ev in &clamp_rep.events[0..6] {
        assert!(ev.final_end_tick <= 280);
    }
    Ok(())
}

#[test]
fn continuous_strum_overlap_guard_prevents_note_truncation_and_collisions()
-> Result<(), StrumSpecError> {
    let mut config = StrummingSpecConfig::default();
    config.direction_mode = DirectionAlternationMode::AlternateStartDown;
    config.delay_curve.spread = SpreadUnit::Ticks(40);
    config.tail_alignment = TailAlignmentPolicy::ShiftEndWithStart;
    config.overlap_protection = OverlapProtectionPolicy {
        enable_same_pitch_guard: true,
        enable_same_string_guard: true,
        enable_chord_retrigger_guard: true,
        guard_gap_ticks: 20,
        min_note_duration_ticks: 30,
    };

    let c1 = make_open_g_major_chord(1, 0, 0, 100, 960, 100);
    let c2 = make_open_g_major_chord(2, 240, 0, 200, 960, 100);

    let engine = StrummingSpecEngine::new(config)?;
    let report = engine.render_sequence(&[c1, c2])?;

    assert!(report.chord_retrigger_fixes > 0 || report.pitch_overlap_fixes > 0);
    for ev in &report.events[0..6] {
        assert!(ev.final_duration_ticks >= 30);
        assert!(ev.final_end_tick <= 220);
        assert!(ev.trimmed_by_overlap_guard);
    }
    Ok(())
}

#[test]
fn deterministic_humanize_and_fnv1a_fingerprint_stability() -> Result<(), StrumSpecError> {
    let mut config = StrummingSpecConfig::default();
    config.humanize = HumanizeSpec {
        enabled: true,
        seed: 0x1234_5678_9abc_def0,
        timing_jitter_ticks: 8,
        velocity_jitter: 7,
    };
    let engine = StrummingSpecEngine::new(config.clone())?;
    let chords = vec![
        make_open_g_major_chord(1, 0, 0, 10, 480, 92),
        make_open_g_major_chord(2, 480, 0, 20, 480, 92),
    ];

    let rep_a = engine.render_sequence(&chords)?;
    let rep_b = engine.render_sequence(&chords)?;
    assert_eq!(rep_a.deterministic_hash, rep_b.deterministic_hash);
    assert_eq!(rep_a.events, rep_b.events);

    let mut alt_cfg = config;
    alt_cfg.humanize.seed = 0xfedc_ba98_7654_3210;
    let rep_c = StrummingSpecEngine::new(alt_cfg)?.render_sequence(&chords)?;
    assert_ne!(rep_a.deterministic_hash, rep_c.deterministic_hash);
    Ok(())
}

#[test]
fn factory_preset_registry_audit_and_crud_operations() -> Result<(), StrumSpecError> {
    let mut registry = StrummingPresetRegistry::with_factory_presets();
    assert_eq!(registry.len(), 6);
    assert!(!registry.is_empty());

    let audit = registry.audit_all();
    assert!(audit.is_all_compliant());
    assert_eq!(audit.total_presets, 6);
    assert_eq!(audit.compliant_keys.len(), 6);
    assert!(audit.failed_entries.is_empty());

    for key in registry.keys() {
        let cfg = registry.get(&key)?.clone();
        let engine = StrummingSpecEngine::new(cfg)?;
        let chords = vec![
            make_open_g_major_chord(1, 0, 0, 10, 480, 96),
            make_open_g_major_chord(2, 480, 0, 20, 480, 96),
        ];
        let report = engine.render_sequence(&chords)?;
        assert!(!report.events.is_empty());
    }

    let custom_cfg = StrummingPresetId::AcousticFolkDownUp.build_config();
    registry.register("custom_fingerstyle_strum", custom_cfg.clone())?;
    assert_eq!(registry.len(), 7);

    let dup_err = registry.register("custom_fingerstyle_strum", custom_cfg.clone());
    assert!(matches!(
        dup_err,
        Err(StrumSpecError::DuplicatePresetKey { .. })
    ));

    registry.upsert("custom_fingerstyle_strum", custom_cfg)?;
    let removed = registry.remove("custom_fingerstyle_strum")?;
    assert_eq!(removed.max_strings, 6);
    assert_eq!(registry.len(), 6);
    Ok(())
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_messages() {
    let mut bad_bpm = StrummingSpecConfig::default();
    bad_bpm.bpm_milli = 5_000;
    let bpm_err = bad_bpm.validate();
    assert!(matches!(bpm_err, Err(StrumSpecError::InvalidBpm { .. })));
    if let Err(err) = bpm_err {
        assert!(err.to_string().contains("曲速"));
    }

    let mut bad_spread = StrummingSpecConfig::default();
    bad_spread.delay_curve.spread = SpreadUnit::Milliseconds(f64::NAN);
    let spread_err = bad_spread.validate();
    assert!(matches!(
        spread_err,
        Err(StrumSpecError::InvalidSpreadMs { .. })
    ));

    let mut bad_pattern = StrummingSpecConfig::default();
    bad_pattern.direction_mode = DirectionAlternationMode::CustomPattern;
    bad_pattern.custom_pattern.clear();
    assert!(matches!(
        bad_pattern.validate(),
        Err(StrumSpecError::EmptyDirectionPattern)
    ));

    let mut bad_vel = StrummingSpecConfig::default();
    bad_vel.velocity_slope.min_velocity = 110;
    bad_vel.velocity_slope.max_velocity = 80;
    assert!(matches!(
        bad_vel.validate(),
        Err(StrumSpecError::InvalidVelocityBounds { .. })
    ));

    let engine_res = StrummingSpecEngine::new(StrummingSpecConfig::default());
    assert!(engine_res.is_ok());
    if let Ok(engine) = engine_res {
        let unsorted = vec![
            make_open_g_major_chord(1, 960, 0, 10, 480, 90),
            make_open_g_major_chord(2, 480, 0, 20, 480, 90),
        ];
        let sort_err = engine.render_sequence(&unsorted);
        assert!(matches!(
            sort_err,
            Err(StrumSpecError::UnsortedChordSequence { .. })
        ));
        if let Err(err) = sort_err {
            assert!(err.to_string().contains("升序"));
        }

        let dup_id_chord = ChordStrumInput {
            chord_id: 9,
            start_tick: 0,
            bar_index: 0,
            direction_override: None,
            mute_override: None,
            accent: false,
            notes: vec![
                ChordNoteInput {
                    note_id: 77,
                    pitch: 48,
                    velocity: 90,
                    channel: 0,
                    duration_ticks: 240,
                    string_index: Some(6),
                },
                ChordNoteInput {
                    note_id: 77,
                    pitch: 52,
                    velocity: 90,
                    channel: 0,
                    duration_ticks: 240,
                    string_index: Some(5),
                },
            ],
        };
        assert!(matches!(
            engine.render_sequence(&[dup_id_chord]),
            Err(StrumSpecError::DuplicateNoteId { note_id: 77 })
        ));
    }
}

#[test]
fn delay_exceeding_original_duration_triggers_min_duration_guard() -> Result<(), StrumSpecError> {
    let mut config = StrummingSpecConfig::default();
    config.direction_mode = DirectionAlternationMode::AlwaysDown;
    config.delay_curve.spread = SpreadUnit::Ticks(120);
    config.tail_alignment = TailAlignmentPolicy::PreserveOriginalEnd;
    config.overlap_protection.min_note_duration_ticks = 30;

    let short_chord = make_open_g_major_chord(1, 0, 0, 10, 60, 90);
    let engine = StrummingSpecEngine::new(config)?;
    let report = engine.render_sequence(&[short_chord])?;

    assert!(report.min_duration_clamps > 0);
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.kind == StrumWarningKind::DelayExceededOriginalDuration)
    );
    for ev in &report.events {
        assert!(ev.final_duration_ticks >= 30);
    }
    assert_eq!(
        StrumDirection::Downstroke.opposite(),
        StrumDirection::Upstroke
    );
    assert_eq!(StrumDirection::Downstroke.label_zh(), "下扫");
    assert_eq!(StrumDirection::Upstroke.label_zh(), "上扫");
    assert_eq!(MuteArticulationKind::PalmMute.label_zh(), "手掌闷音");
    assert_eq!(
        StrummingPresetId::FunkySixteenthChuck.display_name_zh(),
        "放克十六分切音制音律动"
    );
    assert_eq!(max_supported_strings(), 12);
    assert_eq!(max_strum_spread_ticks(), 960);
    assert!((max_strum_spread_ms() - 250.0).abs() < 1.0e-9);
    Ok(())
}
