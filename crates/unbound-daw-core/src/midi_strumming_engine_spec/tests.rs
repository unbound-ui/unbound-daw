use super::{
    GateAlignmentMode, InstrumentProfile, ResolvedStrumDirection, StrumConfig, StrumDirection,
    StrumInputNote, StrumTimeCurve, StrummingError, build_strum_plan, build_strum_sequence,
};

fn sample_guitar_chord() -> Vec<StrumInputNote> {
    vec![
        StrumInputNote {
            pitch: 40,
            velocity: 100,
            start_tick: 0,
            duration_ticks: 960,
        },
        StrumInputNote {
            pitch: 47,
            velocity: 100,
            start_tick: 0,
            duration_ticks: 960,
        },
        StrumInputNote {
            pitch: 52,
            velocity: 100,
            start_tick: 0,
            duration_ticks: 960,
        },
        StrumInputNote {
            pitch: 56,
            velocity: 100,
            start_tick: 0,
            duration_ticks: 960,
        },
        StrumInputNote {
            pitch: 59,
            velocity: 100,
            start_tick: 0,
            duration_ticks: 960,
        },
        StrumInputNote {
            pitch: 64,
            velocity: 100,
            start_tick: 0,
            duration_ticks: 960,
        },
    ]
}

#[test]
fn down_strum_linear_delays_and_velocity_decay() {
    let chord = sample_guitar_chord();
    let config = StrumConfig {
        profile: InstrumentProfile::Guitar,
        direction: StrumDirection::Down,
        curve: StrumTimeCurve::Linear,
        spread_ticks: 100,
        velocity_decay_per_string: 0.1,
        min_velocity: 20,
        gate_alignment: GateAlignmentMode::AlignToLatestNoteEnd,
        alternating_start_up: false,
    };

    let plan = match build_strum_plan(&chord, &config, 0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };

    assert_eq!(plan.direction_used, ResolvedStrumDirection::Down);
    assert_eq!(plan.notes.len(), 6);
    assert_eq!(plan.notes[0].pitch, 40);
    assert_eq!(plan.notes[0].delay_ticks, 0);
    assert_eq!(plan.notes[5].pitch, 64);
    assert_eq!(plan.notes[5].delay_ticks, 100);
    assert_eq!(plan.max_delay_ticks, 100);
    assert_eq!(plan.chord_end_tick, 960);

    for idx in 1..plan.notes.len() {
        assert!(plan.notes[idx].start_tick > plan.notes[idx - 1].start_tick);
        assert!(plan.notes[idx].velocity <= plan.notes[idx - 1].velocity);
        assert_eq!(
            plan.notes[idx].start_tick + plan.notes[idx].duration_ticks,
            960
        );
    }
}

#[test]
fn up_strum_reverses_string_order() {
    let chord = sample_guitar_chord();
    let mut config = StrumConfig::guitar_default();
    config.direction = StrumDirection::Up;
    config.spread_ticks = 120;

    let plan = match build_strum_plan(&chord, &config, 0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };

    assert_eq!(plan.direction_used, ResolvedStrumDirection::Up);
    assert_eq!(plan.notes[0].pitch, 64);
    assert_eq!(plan.notes[5].pitch, 40);
    assert_eq!(plan.notes[0].delay_ticks, 0);
    assert_eq!(plan.notes[5].delay_ticks, 120);
}

#[test]
fn alternating_sequence_switches_direction() {
    let chord = sample_guitar_chord();
    let mut config = StrumConfig::guitar_default();
    config.direction = StrumDirection::Alternating;
    config.alternating_start_up = false;

    let plans = match build_strum_sequence(&[chord.clone(), chord.clone(), chord], &config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };

    assert_eq!(plans.len(), 3);
    assert_eq!(plans[0].direction_used, ResolvedStrumDirection::Down);
    assert_eq!(plans[1].direction_used, ResolvedStrumDirection::Up);
    assert_eq!(plans[2].direction_used, ResolvedStrumDirection::Down);
}

#[test]
fn accelerating_curve_front_loads_delays_for_harp() {
    let chord = sample_guitar_chord();
    let config = StrumConfig::harp_default();

    let plan = match build_strum_plan(&chord, &config, 0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };

    assert_eq!(config.profile, InstrumentProfile::Harp);
    let first_gap = plan.notes[1].delay_ticks - plan.notes[0].delay_ticks;
    let last_gap = plan.notes[5].delay_ticks - plan.notes[4].delay_ticks;
    assert!(first_gap > last_gap);
    assert_eq!(plan.max_delay_ticks, config.spread_ticks);
}

#[test]
fn preserve_duration_and_clip_end_alignment() {
    let chord = vec![
        StrumInputNote {
            pitch: 48,
            velocity: 90,
            start_tick: 100,
            duration_ticks: 400,
        },
        StrumInputNote {
            pitch: 55,
            velocity: 90,
            start_tick: 100,
            duration_ticks: 400,
        },
    ];

    let mut preserve_cfg = StrumConfig::guitar_default();
    preserve_cfg.direction = StrumDirection::Down;
    preserve_cfg.spread_ticks = 60;
    preserve_cfg.gate_alignment = GateAlignmentMode::PreserveDuration;

    let preserve_plan = match build_strum_plan(&chord, &preserve_cfg, 0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };

    assert_eq!(preserve_plan.notes[0].duration_ticks, 400);
    assert_eq!(preserve_plan.notes[1].duration_ticks, 400);
    assert_eq!(preserve_plan.chord_end_tick, 560);

    let mut clip_cfg = preserve_cfg;
    clip_cfg.gate_alignment = GateAlignmentMode::AlignToClipEnd { clip_end_tick: 300 };

    let clip_plan = match build_strum_plan(&chord, &clip_cfg, 0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };

    assert_eq!(clip_plan.notes[0].duration_ticks, 200);
    assert_eq!(clip_plan.notes[1].duration_ticks, 140);
    assert_eq!(clip_plan.chord_end_tick, 300);
}

#[test]
fn validation_rejects_out_of_bounds_inputs_with_chinese_messages() {
    let config = StrumConfig::guitar_default();
    let empty_err = build_strum_plan(&[], &config, 0).err();
    assert_eq!(empty_err, Some(StrummingError::EmptyNoteList));
    if let Some(err) = empty_err {
        assert!(err.to_string().contains("不能为空"));
    }

    let bad_pitch = [StrumInputNote {
        pitch: 128,
        velocity: 80,
        start_tick: 0,
        duration_ticks: 240,
    }];
    let pitch_err = build_strum_plan(&bad_pitch, &config, 0).err();
    assert_eq!(
        pitch_err,
        Some(StrummingError::PitchOutOfRange { pitch: 128 })
    );
    if let Some(err) = pitch_err {
        assert!(err.to_string().contains("音高超出"));
    }

    let bad_velocity = [StrumInputNote {
        pitch: 60,
        velocity: 0,
        start_tick: 0,
        duration_ticks: 240,
    }];
    let vel_err = build_strum_plan(&bad_velocity, &config, 0).err();
    assert_eq!(
        vel_err,
        Some(StrummingError::VelocityOutOfRange { velocity: 0 })
    );

    let mut bad_curve = config.clone();
    bad_curve.curve = StrumTimeCurve::Accelerating { exponent: 0.5 };
    let valid_note = [StrumInputNote {
        pitch: 60,
        velocity: 80,
        start_tick: 0,
        duration_ticks: 240,
    }];
    assert_eq!(
        build_strum_plan(&valid_note, &bad_curve, 0).err(),
        Some(StrummingError::InvalidCurveExponent { exponent: 0.5 })
    );

    let mut bad_clip = config;
    bad_clip.gate_alignment = GateAlignmentMode::AlignToClipEnd { clip_end_tick: 50 };
    let late_note = [StrumInputNote {
        pitch: 60,
        velocity: 80,
        start_tick: 100,
        duration_ticks: 240,
    }];
    assert!(matches!(
        build_strum_plan(&late_note, &bad_clip, 0),
        Err(StrummingError::ClipEndBeforeNoteStart { .. })
    ));
}
