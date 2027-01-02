use super::*;

#[test]
fn tuning_presets_and_fret_table_six_and_seven_strings() {
    let std6 = match GuitarTuning::from_preset(TuningPreset::Standard6, 22) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(std6.string_count(), 6);
    assert_eq!(std6.max_fret(), 22);
    assert_eq!(std6.pitch_at(0, 0), Ok(40));
    assert_eq!(std6.pitch_at(5, 12), Ok(76));
    let table6 = std6.fret_table();
    assert_eq!(table6.len(), 6);
    assert_eq!(table6.get(&0).map(Vec::len), Some(23));

    let drop_d = match GuitarTuning::from_preset(TuningPreset::DropD, 24) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(drop_d.pitch_at(0, 0), Ok(38));

    let std7 = match GuitarTuning::from_preset(TuningPreset::Standard7, 24) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(std7.string_count(), 7);
    assert_eq!(std7.pitch_at(0, 0), Ok(35));
    assert_eq!(std7.pitch_at(6, 0), Ok(64));

    let drop_a = match GuitarTuning::from_preset(TuningPreset::DropA, 24) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(drop_a.pitch_at(0, 0), Ok(33));

    let positions = match std6.positions_for_pitch_class(4, 0, 5) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(positions.iter().any(|c| c.string_index == 0 && c.fret == 0));
    assert!(positions.iter().any(|c| c.string_index == 5 && c.fret == 0));

    let midi_hits = match std6.positions_for_midi_note(55) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(midi_hits.iter().any(|c| c.string_index == 3 && c.fret == 0));
    assert!(midi_hits.iter().any(|c| c.string_index == 2 && c.fret == 5));
}

#[test]
fn tuning_validation_returns_chinese_errors() {
    let err_strings = GuitarTuning::custom("五弦", vec![40, 45, 50, 55, 59], 22);
    assert!(matches!(
        err_strings,
        Err(GuitarSpecError::InvalidStringCount { count: 5 })
    ));
    if let Err(err) = err_strings {
        assert!(err.to_string().contains("弦数"));
    }

    let err_fret = GuitarTuning::from_preset(TuningPreset::Standard6, 10);
    assert!(matches!(
        err_fret,
        Err(GuitarSpecError::InvalidMaxFret { max_fret: 10 })
    ));

    let std6 = match GuitarTuning::from_preset(TuningPreset::Standard6, 22) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(matches!(
        std6.pitch_at(6, 0),
        Err(GuitarSpecError::InvalidStringIndex { .. })
    ));
    assert!(matches!(
        std6.pitch_at(0, 23),
        Err(GuitarSpecError::InvalidFret { .. })
    ));
}

#[test]
fn solve_open_e_major_and_seven_string_minor_voicing() {
    let std6 = match GuitarTuning::from_preset(TuningPreset::Standard6, 22) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let e_major = match ChordTarget::from_intervals(4, &[0, 4, 7]) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let constraint = VoicingConstraint::standard(5);
    let best = match solve_best_voicing(&std6, &e_major, &constraint) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(best.played_count, 6);
    assert!(best.bass_matches_target);
    assert_eq!(best.lowest_midi_note % 12, 4);
    assert!(best.span <= 3);
    assert!(best.fretted_count <= 4);
    assert!(e_major.pitch_classes.is_subset(&best.covered_pitch_classes));

    let std7 = match GuitarTuning::from_preset(TuningPreset::Standard7, 24) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let b_minor = match ChordTarget::from_intervals(11, &[0, 3, 7]) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let c7 = VoicingConstraint {
        min_fret: 0,
        max_fret: 7,
        max_span: 4,
        max_fingers: 4,
        allow_open_strings: true,
        allow_muted_strings: true,
        require_all_pitch_classes: true,
        require_bass_match: true,
        min_active_strings: 4,
        max_candidates: 6,
        max_search_nodes: 200_000,
    };
    let list7 = match solve_voicings(&std7, &b_minor, &c7) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(!list7.is_empty());
    assert!(list7[0].span <= 4);
    assert_eq!(list7[0].lowest_midi_note % 12, 11);
}

#[test]
fn solve_voicing_barre_compact_disallows_open_strings() {
    let std6 = match GuitarTuning::from_preset(TuningPreset::Standard6, 22) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let g_major = match ChordTarget::from_intervals(7, &[0, 4, 7]) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let barre = VoicingConstraint::barre_compact(3, 6);
    let sol = match solve_best_voicing(&std6, &g_major, &barre) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(sol.open_count, 0);
    assert!(sol.min_fretted_fret.is_some_and(|f| f >= 3));
    assert!(sol.max_fretted_fret.is_some_and(|f| f <= 6));
    assert!(sol.span <= 3);
}

#[test]
fn strum_down_up_mute_and_arpeggio_timing_and_velocity_curves() {
    let std6 = match GuitarTuning::from_preset(TuningPreset::Standard6, 22) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let e_major = match ChordTarget::from_intervals(4, &[0, 4, 7]) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let voicing = match solve_best_voicing(&std6, &e_major, &VoicingConstraint::standard(5)) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let down_spec = StrumSpec {
        pattern: StrumPattern::Down,
        total_spread_ticks: 120,
        base_duration_ticks: 480,
        base_velocity: 100,
        min_velocity: 20,
        max_velocity: 120,
        mute_gate_permille: 400,
        dead_mute_velocity_permille: 550,
        curve: VelocityCurve::LinearDecay {
            end_ratio_permille: 600,
        },
        skew_permille: 0,
    };
    let down = match schedule_strum_events(&voicing, 960, &down_spec) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(down.len(), 6);
    assert_eq!(down[0].string_index, 0);
    assert_eq!(down[5].string_index, 5);
    assert_eq!(down[0].onset_tick, 960);
    assert_eq!(down[5].onset_tick, 1080);
    assert!(down[0].velocity > down[5].velocity);

    let up_spec = StrumSpec {
        pattern: StrumPattern::Up,
        curve: VelocityCurve::ExponentialDecay {
            half_life_permille: 500,
            floor_permille: 300,
        },
        ..down_spec.clone()
    };
    let up = match schedule_strum_events(&voicing, 1440, &up_spec) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(up[0].string_index, 5);
    assert_eq!(up[5].string_index, 0);
    assert!(up[0].velocity > up[5].velocity);

    let pm_spec = StrumSpec {
        pattern: StrumPattern::PalmMuteDown,
        mute_gate_permille: 300,
        curve: VelocityCurve::ConcaveAccent {
            peak_ratio_permille: 1000,
            edge_ratio_permille: 600,
        },
        ..down_spec.clone()
    };
    let pm = match schedule_strum_events(&voicing, 0, &pm_spec) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(pm.iter().all(|n| n.muted && !n.dead_note));
    assert!(pm.iter().all(|n| n.duration_ticks == 144));
    assert!(pm[2].velocity >= pm[0].velocity);

    let dead_spec = StrumSpec {
        pattern: StrumPattern::DeadMuteDown,
        mute_gate_permille: 300,
        dead_mute_velocity_permille: 500,
        curve: VelocityCurve::ConvexDip {
            edge_ratio_permille: 1000,
            center_ratio_permille: 500,
        },
        ..down_spec
    };
    let dead = match schedule_strum_events(&voicing, 0, &dead_spec) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(dead.iter().all(|n| n.muted && n.dead_note));
    assert!(dead[0].velocity > dead[2].velocity);
}

#[test]
fn same_string_choke_policies_truncate_previous_voice() {
    let notes = vec![
        ScheduledNote {
            string_index: 0,
            fret: 0,
            midi_note: 40,
            onset_tick: 0,
            duration_ticks: 480,
            velocity: 100,
            stroke_order: 0,
            muted: false,
            dead_note: false,
        },
        ScheduledNote {
            string_index: 1,
            fret: 2,
            midi_note: 47,
            onset_tick: 20,
            duration_ticks: 480,
            velocity: 95,
            stroke_order: 1,
            muted: false,
            dead_note: false,
        },
        ScheduledNote {
            string_index: 0,
            fret: 3,
            midi_note: 43,
            onset_tick: 240,
            duration_ticks: 480,
            velocity: 105,
            stroke_order: 0,
            muted: false,
            dead_note: false,
        },
    ];

    let imm = match resolve_same_string_chokes(&notes, ChokePolicy::ImmediateCut) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(imm.chokes.len(), 1);
    assert_eq!(imm.notes[0].duration_ticks, 240);
    assert_eq!(imm.notes[1].duration_ticks, 480);
    assert_eq!(imm.chokes[0].truncated_ticks, 240);

    let pre = match resolve_same_string_chokes(&notes, ChokePolicy::PreCutGap { gap_ticks: 15 }) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(pre.chokes.len(), 1);
    assert_eq!(pre.notes[0].duration_ticks, 225);
    assert_eq!(pre.chokes[0].new_end_tick, 225);

    let xfade = match resolve_same_string_chokes(
        &notes,
        ChokePolicy::CrossFadeRelease { tail_ticks: 20 },
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(xfade.chokes.len(), 1);
    assert_eq!(xfade.notes[0].duration_ticks, 260);
    assert_eq!(xfade.chokes[0].new_end_tick, 260);
}

#[test]
fn choke_rejects_unsorted_events_and_invalid_policy() {
    let unsorted = vec![
        ScheduledNote {
            string_index: 0,
            fret: 0,
            midi_note: 40,
            onset_tick: 120,
            duration_ticks: 240,
            velocity: 90,
            stroke_order: 0,
            muted: false,
            dead_note: false,
        },
        ScheduledNote {
            string_index: 0,
            fret: 2,
            midi_note: 42,
            onset_tick: 60,
            duration_ticks: 240,
            velocity: 90,
            stroke_order: 1,
            muted: false,
            dead_note: false,
        },
    ];
    assert_eq!(
        resolve_same_string_chokes(&unsorted, ChokePolicy::ImmediateCut),
        Err(GuitarSpecError::UnsortedEvents)
    );
    assert!(matches!(
        resolve_same_string_chokes(&[], ChokePolicy::PreCutGap { gap_ticks: 1000 }),
        Err(GuitarSpecError::InvalidChokeConfig { .. })
    ));
}
