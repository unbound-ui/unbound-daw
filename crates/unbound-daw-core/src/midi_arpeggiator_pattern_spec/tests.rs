use super::{
    ArpDirection, ArpInputNote, ArpPatternConfig, ArpPatternError, ArpRate, OctaveExpansion,
    build_arpeggiator_pattern, compute_gate_ticks, compute_step_tick, expand_note_pool, order_pool,
    ppq_ticks, validate_input_notes,
};

fn c_major_triad() -> Vec<ArpInputNote> {
    vec![
        ArpInputNote {
            midi_note: 64,
            velocity: 90,
        },
        ArpInputNote {
            midi_note: 60,
            velocity: 100,
        },
        ArpInputNote {
            midi_note: 67,
            velocity: 85,
        },
    ]
}

#[test]
fn ppq_and_rate_ticks_align_with_960() {
    assert_eq!(ppq_ticks(), 960);
    assert_eq!(ArpRate::Quarter.step_ticks(), 960);
    assert_eq!(ArpRate::Eighth.step_ticks(), 480);
    assert_eq!(ArpRate::EighthTriplet.step_ticks(), 320);
    assert_eq!(ArpRate::Sixteenth.step_ticks(), 240);
    assert_eq!(ArpRate::SixteenthTriplet.step_ticks(), 160);
    assert_eq!(ArpRate::ThirtySecond.step_ticks(), 120);

    assert_eq!(ArpRate::Quarter.label_zh(), "四分音符");
    assert_eq!(ArpRate::Eighth.label_zh(), "八分音符");
    assert_eq!(ArpRate::EighthTriplet.label_zh(), "八分三连音");
    assert_eq!(ArpRate::Sixteenth.label_zh(), "十六分音符");
    assert_eq!(ArpRate::SixteenthTriplet.label_zh(), "十六分三连音");
    assert_eq!(ArpRate::ThirtySecond.label_zh(), "三十二分音符");

    assert_eq!(ArpDirection::Up.label_zh(), "上行");
    assert_eq!(ArpDirection::Down.label_zh(), "下行");
    assert_eq!(ArpDirection::Converge.label_zh(), "向心收敛");
    assert_eq!(ArpDirection::Random.label_zh(), "随机");
}

#[test]
fn up_down_converge_patterns_produce_expected_order() {
    let notes = c_major_triad();
    let mut cfg = ArpPatternConfig::default_config();
    cfg.step_count = 6;

    let Ok((up_events, summary)) = build_arpeggiator_pattern(&notes, &cfg) else {
        assert!(false);
        return;
    };
    let up_pitches: Vec<u8> = up_events.iter().map(|e| e.midi_note).collect();
    assert_eq!(up_pitches, vec![60, 64, 67, 60, 64, 67]);
    assert_eq!(summary.total_steps, 6);
    assert_eq!(summary.expanded_pool_len, 3);
    assert_eq!(summary.min_note, 60);
    assert_eq!(summary.max_note, 67);
    assert_eq!(summary.total_span_ticks, 1440);

    cfg.direction = ArpDirection::Down;
    let Ok((down_events, _)) = build_arpeggiator_pattern(&notes, &cfg) else {
        assert!(false);
        return;
    };
    let down_pitches: Vec<u8> = down_events.iter().map(|e| e.midi_note).collect();
    assert_eq!(down_pitches, vec![67, 64, 60, 67, 64, 60]);

    let four_notes = vec![
        ArpInputNote {
            midi_note: 60,
            velocity: 100,
        },
        ArpInputNote {
            midi_note: 64,
            velocity: 100,
        },
        ArpInputNote {
            midi_note: 67,
            velocity: 100,
        },
        ArpInputNote {
            midi_note: 71,
            velocity: 100,
        },
    ];
    cfg.direction = ArpDirection::Converge;
    cfg.step_count = 4;
    let Ok((conv_events, _)) = build_arpeggiator_pattern(&four_notes, &cfg) else {
        assert!(false);
        return;
    };
    let conv_pitches: Vec<u8> = conv_events.iter().map(|e| e.midi_note).collect();
    assert_eq!(conv_pitches, vec![60, 71, 64, 67]);
}

#[test]
fn random_direction_is_deterministic_for_same_seed() {
    let notes = c_major_triad();
    let mut cfg = ArpPatternConfig::default_config();
    cfg.direction = ArpDirection::Random;
    cfg.octave_span = 2;
    cfg.step_count = 16;
    cfg.seed = 42;

    let Ok((first, _)) = build_arpeggiator_pattern(&notes, &cfg) else {
        assert!(false);
        return;
    };
    let Ok((second, _)) = build_arpeggiator_pattern(&notes, &cfg) else {
        assert!(false);
        return;
    };
    assert_eq!(first, second);

    cfg.seed = 99;
    let Ok((third, _)) = build_arpeggiator_pattern(&notes, &cfg) else {
        assert!(false);
        return;
    };
    assert_ne!(first, third);
}

#[test]
fn octave_expansion_deduplicates_and_checks_overflow() {
    let dup_notes = vec![
        ArpInputNote {
            midi_note: 60,
            velocity: 70,
        },
        ArpInputNote {
            midi_note: 60,
            velocity: 110,
        },
    ];
    let Ok(asc) = expand_note_pool(&dup_notes, 2, OctaveExpansion::Ascending) else {
        assert!(false);
        return;
    };
    assert_eq!(asc.len(), 2);
    assert_eq!(asc[0].0.midi_note, 60);
    assert_eq!(asc[0].0.velocity, 110);
    assert_eq!(asc[0].1, 0);
    assert_eq!(asc[1].0.midi_note, 72);
    assert_eq!(asc[1].1, 1);

    let Ok(desc) = expand_note_pool(&dup_notes, 2, OctaveExpansion::Descending) else {
        assert!(false);
        return;
    };
    assert_eq!(desc[0].0.midi_note, 72);
    assert_eq!(desc[0].1, 1);
    assert_eq!(desc[1].0.midi_note, 60);
    assert_eq!(desc[1].1, 0);

    let ordered_down = order_pool(&asc, ArpDirection::Down);
    assert_eq!(ordered_down[0].0.midi_note, 72);
    assert_eq!(ordered_down[1].0.midi_note, 60);

    let high = vec![ArpInputNote {
        midi_note: 120,
        velocity: 100,
    }];
    let Err(err) = expand_note_pool(&high, 2, OctaveExpansion::Ascending) else {
        assert!(false);
        return;
    };
    assert_eq!(
        err,
        ArpPatternError::PitchOverflow {
            base_note: 120,
            octave_offset: 1,
        }
    );
    assert!(err.to_string().contains("八度移调后音高溢出"));
}

#[test]
fn swing_and_gate_calculations_handle_retrigger_and_legato() {
    assert_eq!(compute_step_tick(100, 0, 240, 6000), 100);
    assert_eq!(compute_step_tick(100, 1, 240, 5000), 340);
    assert_eq!(compute_step_tick(100, 1, 240, 7500), 460);

    assert_eq!(compute_gate_ticks(240, 5000, true), 120);
    assert_eq!(compute_gate_ticks(240, 15000, true), 240);
    assert_eq!(compute_gate_ticks(240, 15000, false), 360);
    assert_eq!(compute_gate_ticks(240, 100, true), 2);
}

#[test]
fn validation_errors_return_simplified_chinese_messages() {
    let Err(empty_err) = validate_input_notes(&[]) else {
        assert!(false);
        return;
    };
    assert_eq!(empty_err, ArpPatternError::EmptyNotes);
    assert_eq!(empty_err.to_string(), "琶音音符列表不能为空");

    let too_many: Vec<ArpInputNote> = (0..33)
        .map(|i| ArpInputNote {
            midi_note: i,
            velocity: 100,
        })
        .collect();
    let Err(many_err) = validate_input_notes(&too_many) else {
        assert!(false);
        return;
    };
    assert!(many_err.to_string().contains("超出上限"));

    let Err(bad_note) = validate_input_notes(&[ArpInputNote {
        midi_note: 128,
        velocity: 100,
    }]) else {
        assert!(false);
        return;
    };
    assert!(bad_note.to_string().contains("MIDI 音高"));

    let Err(bad_vel) = validate_input_notes(&[ArpInputNote {
        midi_note: 60,
        velocity: 0,
    }]) else {
        assert!(false);
        return;
    };
    assert!(bad_vel.to_string().contains("MIDI 力度"));

    let mut cfg = ArpPatternConfig::default_config();
    cfg.octave_span = 5;
    assert_eq!(
        cfg.validate()
            .err()
            .map(|e| e.to_string().contains("八度跨度")),
        Some(true)
    );

    cfg = ArpPatternConfig::default_config();
    cfg.gate_bps = 50;
    assert_eq!(
        cfg.validate()
            .err()
            .map(|e| e.to_string().contains("门限比例")),
        Some(true)
    );

    cfg = ArpPatternConfig::default_config();
    cfg.swing_bps = 8000;
    assert_eq!(
        cfg.validate()
            .err()
            .map(|e| e.to_string().contains("摇摆比例")),
        Some(true)
    );

    cfg = ArpPatternConfig::default_config();
    cfg.step_count = 0;
    assert_eq!(
        cfg.validate()
            .err()
            .map(|e| e.to_string().contains("步进总数")),
        Some(true)
    );

    assert_eq!(
        expand_note_pool(&c_major_triad(), 0, OctaveExpansion::Ascending)
            .err()
            .is_some(),
        true
    );
}
