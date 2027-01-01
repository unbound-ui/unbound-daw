use std::collections::BTreeSet;

use super::{
    CapoSpec, FingeringCostWeights, FretboardConfig, InstrumentPreset, MuteKind, PlayingTechnique,
    ScoreEvent, ScoreNoteInput, SlideDirection, StringCourseSpec, TablatureDiagnosticCode,
    TablatureDiagnosticSeverity, TablatureSpecError, TechniqueEnforcementMode,
    build_state_snapshot, render_tablature_grid, solve_fingering_sequence, validate_assignments,
};

#[test]
fn test_presets_capo_and_pitch_range_validation() {
    let presets = [
        InstrumentPreset::GuitarStandard6,
        InstrumentPreset::GuitarDropD6,
        InstrumentPreset::GuitarDadgad6,
        InstrumentPreset::GuitarOpenG6,
        InstrumentPreset::GuitarSevenStringStandard,
        InstrumentPreset::BassStandard4,
        InstrumentPreset::BassStandard5,
        InstrumentPreset::UkuleleStandardC4,
        InstrumentPreset::UkuleleLowG4,
    ];

    for preset in presets {
        let cfg_res = FretboardConfig::from_preset(preset);
        assert!(cfg_res.is_ok());
        if let Ok(cfg) = cfg_res {
            assert!(!preset.label_zh().is_empty());
            let range_res = cfg.validate();
            assert!(range_res.is_ok());
            if let Ok(range) = range_res {
                assert!(range.lowest_playable_midi < range.highest_playable_midi);
                assert_eq!(range.per_string_ranges.len(), cfg.strings.len());
                if preset == InstrumentPreset::UkuleleStandardC4 {
                    assert!(range.is_reentrant);
                } else {
                    assert!(!range.is_reentrant);
                }
            }
        }
    }

    let custom_err = FretboardConfig::from_preset(InstrumentPreset::Custom);
    assert_eq!(
        custom_err,
        Err(TablatureSpecError::CustomPresetRequiresExplicitStrings)
    );
    if let Err(err) = custom_err {
        assert!(err.to_string().contains("自定义定弦"));
    }

    let guitar_res = FretboardConfig::from_preset(InstrumentPreset::GuitarStandard6);
    assert!(guitar_res.is_ok());
    if let Ok(guitar) = guitar_res {
        let with_capo_res = guitar.clone().with_capo(CapoSpec::full_bar(3));
        assert!(with_capo_res.is_ok());
        if let Ok(capo_cfg) = with_capo_res {
            assert_eq!(capo_cfg.effective_open_midi(6), Ok(43));
            assert_eq!(capo_cfg.effective_open_midi(1), Ok(67));
            let range_res = capo_cfg.validate();
            assert!(range_res.is_ok());
            if let Ok(range) = range_res {
                assert_eq!(range.lowest_playable_midi, 43);
                assert_eq!(range.highest_playable_midi, 88);
            }
            let cleared = capo_cfg.without_capo();
            assert_eq!(cleared.effective_open_midi(6), Ok(40));
        }

        let mut covered = BTreeSet::new();
        covered.insert(3);
        covered.insert(4);
        covered.insert(5);
        let partial_res = guitar.clone().with_capo(CapoSpec::partial(2, covered));
        assert!(partial_res.is_ok());
        if let Ok(partial_cfg) = partial_res {
            assert_eq!(partial_cfg.capo_fret_on(6), 0);
            assert_eq!(partial_cfg.capo_fret_on(5), 2);
            assert_eq!(partial_cfg.effective_open_midi(6), Ok(40));
            assert_eq!(partial_cfg.effective_open_midi(5), Ok(47));
        }

        let bad_capo = guitar.clone().with_capo(CapoSpec::full_bar(24));
        assert!(matches!(
            bad_capo,
            Err(TablatureSpecError::InvalidCapoFret { capo_fret: 24, .. })
        ));
        if let Err(e) = bad_capo {
            assert!(e.to_string().contains("变调夹品位无效"));
        }

        let empty_partial = guitar.with_capo(CapoSpec::partial(2, BTreeSet::new()));
        assert_eq!(
            empty_partial,
            Err(TablatureSpecError::EmptyPartialCapoStrings)
        );
    }

    let overflow_strings = vec![StringCourseSpec::new(1, 120, 24, false)];
    let custom_cfg_res = FretboardConfig::custom(overflow_strings, 4, true);
    assert!(custom_cfg_res.is_ok());
    if let Ok(custom_cfg) = custom_cfg_res {
        let overflow_err = custom_cfg.with_capo(CapoSpec::full_bar(10));
        assert!(matches!(
            overflow_err,
            Err(TablatureSpecError::CapoPitchOverflow { .. })
        ));
    }
}

#[test]
fn test_dp_optimal_fingering_open_string_preference_and_same_string_exclusion() {
    let base_res = FretboardConfig::from_preset(InstrumentPreset::GuitarStandard6);
    assert!(base_res.is_ok());
    let Ok(base_cfg) = base_res else {
        return;
    };

    let events = vec![
        ScoreEvent::new(
            1,
            0,
            vec![
                ScoreNoteInput::new(101, 40, None, PlayingTechnique::Normal),
                ScoreNoteInput::new(102, 47, None, PlayingTechnique::Normal),
                ScoreNoteInput::new(103, 52, None, PlayingTechnique::Normal),
                ScoreNoteInput::new(104, 55, None, PlayingTechnique::Normal),
                ScoreNoteInput::new(105, 59, None, PlayingTechnique::Normal),
                ScoreNoteInput::new(106, 64, None, PlayingTechnique::Normal),
            ],
        ),
        ScoreEvent::new(
            2,
            480,
            vec![ScoreNoteInput::new(107, 55, None, PlayingTechnique::Normal)],
        ),
        ScoreEvent::new(
            3,
            960,
            vec![ScoreNoteInput::new(108, 59, None, PlayingTechnique::Normal)],
        ),
    ];

    let weights = FingeringCostWeights::default();
    let sol_open_res = solve_fingering_sequence(
        &base_cfg,
        &events,
        &weights,
        TechniqueEnforcementMode::Strict,
    );
    assert!(sol_open_res.is_ok());
    if let Ok(sol_open) = sol_open_res {
        assert_eq!(sol_open.assignments.len(), 3);
        let chord_strings: BTreeSet<u8> = sol_open.assignments[0]
            .notes
            .iter()
            .map(|n| n.position.string_number)
            .collect();
        assert_eq!(chord_strings.len(), 6);
        assert!(sol_open.open_string_notes >= 4);
        assert_eq!(sol_open.assignments[1].notes[0].position.string_number, 3);
        assert_eq!(sol_open.assignments[1].notes[0].position.relative_fret, 0);
        assert!(sol_open.diagnostics.is_empty());
    }

    let closed_cfg = base_cfg.clone().with_open_string_preference(false);
    let melodic_high = vec![
        ScoreEvent::new(
            10,
            0,
            vec![ScoreNoteInput::new(
                201,
                69,
                Some(1),
                PlayingTechnique::Normal,
            )],
        ),
        ScoreEvent::new(
            11,
            240,
            vec![ScoreNoteInput::new(202, 64, None, PlayingTechnique::Normal)],
        ),
    ];
    let shift_weights = FingeringCostWeights::minimal_shift_focused();
    let sol_closed_res = solve_fingering_sequence(
        &closed_cfg,
        &melodic_high,
        &shift_weights,
        TechniqueEnforcementMode::Strict,
    );
    assert!(sol_closed_res.is_ok());
    if let Ok(sol_closed) = sol_closed_res {
        let second_pos = sol_closed.assignments[1].notes[0].position;
        assert_eq!(second_pos.string_number, 2);
        assert_eq!(second_pos.relative_fret, 5);
        assert!(!second_pos.is_open);
    }

    let tight_cfg_res = base_cfg.with_max_hand_span(2);
    assert!(tight_cfg_res.is_ok());
    if let Ok(tight_cfg) = tight_cfg_res {
        let impossible_span_event = vec![ScoreEvent::new(
            20,
            0,
            vec![
                ScoreNoteInput::new(301, 41, Some(6), PlayingTechnique::Normal),
                ScoreNoteInput::new(302, 69, Some(1), PlayingTechnique::Normal),
            ],
        )];
        let span_err = solve_fingering_sequence(
            &tight_cfg,
            &impossible_span_event,
            &FingeringCostWeights::low_position_focused(),
            TechniqueEnforcementMode::Strict,
        );
        assert!(matches!(
            span_err,
            Err(TablatureSpecError::NoFeasibleVoicing { event_id: 20, .. })
        ));
    }
}

#[test]
fn test_special_techniques_strict_and_diagnostic_validation() {
    let cfg_res = FretboardConfig::from_preset(InstrumentPreset::GuitarStandard6);
    assert!(cfg_res.is_ok());
    let Ok(cfg) = cfg_res else {
        return;
    };

    let valid_legato = vec![
        ScoreEvent::new(
            1,
            0,
            vec![ScoreNoteInput::new(
                1,
                57,
                Some(3),
                PlayingTechnique::Normal,
            )],
        ),
        ScoreEvent::new(
            2,
            240,
            vec![ScoreNoteInput::new(2, 59, None, PlayingTechnique::HammerOn)],
        ),
        ScoreEvent::new(
            3,
            480,
            vec![ScoreNoteInput::new(3, 57, None, PlayingTechnique::PullOff)],
        ),
        ScoreEvent::new(
            4,
            720,
            vec![ScoreNoteInput::new(
                4,
                62,
                None,
                PlayingTechnique::Slide {
                    direction: SlideDirection::Up,
                },
            )],
        ),
        ScoreEvent::new(
            5,
            960,
            vec![ScoreNoteInput::new(
                5,
                60,
                None,
                PlayingTechnique::Slide {
                    direction: SlideDirection::Down,
                },
            )],
        ),
        ScoreEvent::new(
            6,
            1200,
            vec![ScoreNoteInput::new(
                6,
                62,
                None,
                PlayingTechnique::Slide {
                    direction: SlideDirection::Auto,
                },
            )],
        ),
        ScoreEvent::new(
            7,
            1440,
            vec![ScoreNoteInput::new(
                7,
                62,
                Some(3),
                PlayingTechnique::Bend { quarter_tones: 4 },
            )],
        ),
        ScoreEvent::new(
            8,
            1680,
            vec![ScoreNoteInput::new(
                8,
                57,
                Some(3),
                PlayingTechnique::Mute {
                    kind: MuteKind::PalmMute,
                },
            )],
        ),
        ScoreEvent::new(
            9,
            1920,
            vec![ScoreNoteInput::new(
                9,
                57,
                Some(3),
                PlayingTechnique::Mute {
                    kind: MuteKind::DeadNote,
                },
            )],
        ),
    ];

    let sol_res = solve_fingering_sequence(
        &cfg,
        &valid_legato,
        &FingeringCostWeights::balanced(),
        TechniqueEnforcementMode::Strict,
    );
    assert!(sol_res.is_ok());
    if let Ok(sol) = sol_res {
        for idx in 0..6 {
            assert_eq!(sol.assignments[idx].notes[0].position.string_number, 3);
        }
        assert!(sol.diagnostics.is_empty());
        let grid_res = render_tablature_grid(&cfg, &sol);
        assert!(grid_res.is_ok());
        if let Ok(grid) = grid_res {
            assert!(grid.contains("S03|"));
            assert!(grid.contains("h"));
            assert!(grid.contains("p"));
            assert!(grid.contains("s"));
            assert!(grid.contains("b"));
            assert!(grid.contains("m"));
            assert!(grid.contains("x"));
        }
    }

    let bad_hammer_direction = vec![
        ScoreEvent::new(
            1,
            0,
            vec![ScoreNoteInput::new(
                11,
                59,
                Some(3),
                PlayingTechnique::Normal,
            )],
        ),
        ScoreEvent::new(
            2,
            240,
            vec![ScoreNoteInput::new(
                12,
                57,
                Some(3),
                PlayingTechnique::HammerOn,
            )],
        ),
    ];
    let strict_err = solve_fingering_sequence(
        &cfg,
        &bad_hammer_direction,
        &FingeringCostWeights::balanced(),
        TechniqueEnforcementMode::Strict,
    );
    assert!(matches!(
        strict_err,
        Err(TablatureSpecError::NoFeasibleSequenceTransition { event_id: 2, .. })
    ));

    let fallback_res = solve_fingering_sequence(
        &cfg,
        &bad_hammer_direction,
        &FingeringCostWeights::balanced(),
        TechniqueEnforcementMode::DiagnosticFallback,
    );
    assert!(fallback_res.is_ok());
    if let Ok(fallback) = fallback_res {
        assert!(
            fallback
                .diagnostics
                .iter()
                .any(|d| d.code == TablatureDiagnosticCode::InvalidHammerOn
                    && d.severity == TablatureDiagnosticSeverity::Error)
        );
    }

    let open_bend = vec![ScoreEvent::new(
        1,
        0,
        vec![ScoreNoteInput::new(
            21,
            40,
            Some(6),
            PlayingTechnique::Bend { quarter_tones: 2 },
        )],
    )];
    let open_bend_err = solve_fingering_sequence(
        &cfg,
        &open_bend,
        &FingeringCostWeights::balanced(),
        TechniqueEnforcementMode::Strict,
    );
    assert!(matches!(
        open_bend_err,
        Err(TablatureSpecError::InvalidTechniqueRule {
            event_id: 1,
            note_id: 21,
            ..
        })
    ));

    let bad_bend_amount = vec![ScoreEvent::new(
        1,
        0,
        vec![ScoreNoteInput::new(
            22,
            60,
            Some(3),
            PlayingTechnique::Bend { quarter_tones: 12 },
        )],
    )];
    let bend_amount_err = solve_fingering_sequence(
        &cfg,
        &bad_bend_amount,
        &FingeringCostWeights::balanced(),
        TechniqueEnforcementMode::Strict,
    );
    assert!(matches!(
        bend_amount_err,
        Err(TablatureSpecError::InvalidTechniqueRule {
            event_id: 1,
            note_id: 22,
            ..
        })
    ));
}

#[test]
fn test_deterministic_snapshot_reentrant_ukulele_and_warnings() {
    let uke_res = FretboardConfig::from_preset(InstrumentPreset::UkuleleStandardC4);
    assert!(uke_res.is_ok());
    let Ok(uke_cfg) = uke_res else {
        return;
    };

    let events = vec![
        ScoreEvent::new(
            1,
            0,
            vec![
                ScoreNoteInput::new(1, 60, None, PlayingTechnique::Normal),
                ScoreNoteInput::new(2, 64, None, PlayingTechnique::Normal),
                ScoreNoteInput::new(3, 67, None, PlayingTechnique::Normal),
                ScoreNoteInput::new(4, 72, None, PlayingTechnique::Normal),
            ],
        ),
        ScoreEvent::new(
            2,
            480,
            vec![ScoreNoteInput::new(
                5,
                61,
                Some(3),
                PlayingTechnique::Bend { quarter_tones: 4 },
            )],
        ),
        ScoreEvent::new(
            3,
            960,
            vec![ScoreNoteInput::new(
                6,
                60,
                Some(3),
                PlayingTechnique::Mute {
                    kind: MuteKind::DeadNote,
                },
            )],
        ),
    ];

    let sol1_res = solve_fingering_sequence(
        &uke_cfg,
        &events,
        &FingeringCostWeights::balanced(),
        TechniqueEnforcementMode::Strict,
    );
    let sol2_res = solve_fingering_sequence(
        &uke_cfg,
        &events,
        &FingeringCostWeights::balanced(),
        TechniqueEnforcementMode::Strict,
    );
    assert!(sol1_res.is_ok());
    assert!(sol2_res.is_ok());
    if let (Ok(sol1), Ok(sol2)) = (sol1_res, sol2_res) {
        assert_eq!(sol1, sol2);
        let snap1_res = build_state_snapshot(&uke_cfg, &sol1);
        let snap2_res = build_state_snapshot(&uke_cfg, &sol2);
        assert!(snap1_res.is_ok());
        assert!(snap2_res.is_ok());
        if let (Ok(snap1), Ok(snap2)) = (snap1_res, snap2_res) {
            assert_eq!(snap1, snap2);
            assert_eq!(snap1.fingerprint_fnv1a64, snap2.fingerprint_fnv1a64);
            assert!(snap1.summary_zh.contains("六线谱指法诊断报告"));
            assert!(snap1.summary_zh.contains("四弦标准尤克里里"));
            assert_eq!(snap1.event_count, 3);
            assert_eq!(snap1.note_count, 6);
            assert!(snap1.warning_count >= 2);
            assert_eq!(snap1.error_count, 0);
            assert!(
                sol1.diagnostics
                    .iter()
                    .any(|d| d.code == TablatureDiagnosticCode::ReentrantTuningNotice
                        && d.severity == TablatureDiagnosticSeverity::Info
                        && d.severity.label_zh() == "提示")
            );
            assert!(
                sol1.diagnostics
                    .iter()
                    .any(|d| d.code == TablatureDiagnosticCode::ExtremeBendTension
                        && d.severity == TablatureDiagnosticSeverity::Warning
                        && d.severity.label_zh() == "警告")
            );
            assert!(
                sol1.diagnostics
                    .iter()
                    .any(|d| d.code == TablatureDiagnosticCode::OpenDeadNoteWarning)
            );
        }
    }
}

#[test]
fn test_error_cases_and_manual_assignment_diagnostics() {
    let cfg_res = FretboardConfig::from_preset(InstrumentPreset::GuitarStandard6);
    assert!(cfg_res.is_ok());
    let Ok(cfg) = cfg_res else {
        return;
    };

    assert_eq!(
        solve_fingering_sequence(
            &cfg,
            &[],
            &FingeringCostWeights::balanced(),
            TechniqueEnforcementMode::Strict
        ),
        Err(TablatureSpecError::EmptyEventSequence)
    );

    let non_mono = vec![
        ScoreEvent::new(
            1,
            500,
            vec![ScoreNoteInput::new(1, 50, None, PlayingTechnique::Normal)],
        ),
        ScoreEvent::new(
            2,
            400,
            vec![ScoreNoteInput::new(2, 52, None, PlayingTechnique::Normal)],
        ),
    ];
    assert!(matches!(
        solve_fingering_sequence(
            &cfg,
            &non_mono,
            &FingeringCostWeights::balanced(),
            TechniqueEnforcementMode::Strict
        ),
        Err(TablatureSpecError::NonMonotonicTick {
            event_id: 2,
            prev_tick: 500,
            current_tick: 400,
        })
    ));

    let out_of_range = vec![ScoreEvent::new(
        1,
        0,
        vec![ScoreNoteInput::new(1, 30, None, PlayingTechnique::Normal)],
    )];
    assert!(matches!(
        solve_fingering_sequence(
            &cfg,
            &out_of_range,
            &FingeringCostWeights::balanced(),
            TechniqueEnforcementMode::Strict
        ),
        Err(TablatureSpecError::NoteOutOfRange {
            event_id: 1,
            note_id: 1,
            midi_pitch: 30,
            ..
        })
    ));

    let pref_mismatch = vec![ScoreEvent::new(
        1,
        0,
        vec![ScoreNoteInput::new(
            1,
            40,
            Some(1),
            PlayingTechnique::Normal,
        )],
    )];
    assert!(matches!(
        solve_fingering_sequence(
            &cfg,
            &pref_mismatch,
            &FingeringCostWeights::balanced(),
            TechniqueEnforcementMode::Strict
        ),
        Err(TablatureSpecError::PreferredStringCannotPlayPitch {
            event_id: 1,
            note_id: 1,
            string_number: 1,
            midi_pitch: 40,
        })
    ));

    let wound_bend = vec![ScoreEvent::new(
        1,
        0,
        vec![ScoreNoteInput::new(
            1,
            55,
            Some(4),
            PlayingTechnique::Bend { quarter_tones: 6 },
        )],
    )];
    let wound_sol_res = solve_fingering_sequence(
        &cfg,
        &wound_bend,
        &FingeringCostWeights::balanced(),
        TechniqueEnforcementMode::Strict,
    );
    assert!(wound_sol_res.is_ok());
    if let Ok(wound_sol) = wound_sol_res {
        let diags = validate_assignments(&cfg, &wound_sol.assignments);
        assert!(
            diags
                .iter()
                .any(|d| d.code == TablatureDiagnosticCode::WoundStringHeavyBend)
        );
    }

    let dup_strings = vec![
        StringCourseSpec::new(1, 64, 24, false),
        StringCourseSpec::new(1, 59, 24, false),
    ];
    assert!(matches!(
        FretboardConfig::custom(dup_strings, 4, true),
        Err(TablatureSpecError::DuplicateStringNumber { string_number: 1 })
    ));

    let bad_frets = vec![StringCourseSpec::new(1, 64, 5, false)];
    assert!(matches!(
        FretboardConfig::custom(bad_frets, 4, true),
        Err(TablatureSpecError::InvalidFretCount {
            string_number: 1,
            max_fret: 5
        })
    ));

    let bad_span = vec![StringCourseSpec::new(1, 64, 24, false)];
    assert!(matches!(
        FretboardConfig::custom(bad_span, 0, true),
        Err(TablatureSpecError::InvalidHandSpan { span: 0 })
    ));
}
