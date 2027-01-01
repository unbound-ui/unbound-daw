use super::{
    ActiveStringNote, ChokeConfig, GuitarVoicing, MidiEventKind, MidiStrummerSpec, StringFingering,
    StringTuning, StrumDirection, StrumMidiEvent, StrumStrokeRequest, StrumTimingConfig,
    StrummerError, TimingCurve, VelocityConfig, compute_events_fnv1a64, curve_offset_ticks,
    max_string_count, ms_to_ticks_rounded, order_strings_for_direction, ppq, sort_midi_events,
    ticks_to_ms_rounded, ticks_to_ms_x1000,
};

fn build_e_major_voicing() -> GuitarVoicing {
    let mut voicing =
        GuitarVoicing::from_frets(&[Some(0), Some(2), Some(2), Some(1), Some(0), Some(0)]);
    voicing.set_accent(0, true);
    voicing.set_accent(5, true);
    voicing
}

#[test]
fn ppq_and_string_limit_accessors_match_spec() {
    assert_eq!(ppq(), 960);
    assert_eq!(max_string_count(), 12);
}

#[test]
fn downstroke_upstroke_alternate_and_fingerstyle_ordering() {
    let Ok(tuning) = StringTuning::standard_guitar_6(0) else {
        assert!(false, "标准六弦定弦构建失败");
        return;
    };
    let voicing = build_e_major_voicing();
    let Ok(active) = voicing.active_string_notes(&tuning) else {
        assert!(false, "和弦声部解析失败");
        return;
    };

    let down: Vec<usize> = order_strings_for_direction(&active, StrumDirection::Downstroke)
        .iter()
        .map(|n| n.string_index)
        .collect();
    assert_eq!(down, vec![0, 1, 2, 3, 4, 5]);

    let up: Vec<usize> = order_strings_for_direction(&active, StrumDirection::Upstroke)
        .iter()
        .map(|n| n.string_index)
        .collect();
    assert_eq!(up, vec![5, 4, 3, 2, 1, 0]);

    let alt_even: Vec<usize> = order_strings_for_direction(
        &active,
        StrumDirection::Alternate {
            stroke_index: 0,
            start_with_downstroke: true,
        },
    )
    .iter()
    .map(|n| n.string_index)
    .collect();
    let alt_odd: Vec<usize> = order_strings_for_direction(
        &active,
        StrumDirection::Alternate {
            stroke_index: 1,
            start_with_downstroke: true,
        },
    )
    .iter()
    .map(|n| n.string_index)
    .collect();
    assert_eq!(alt_even, down);
    assert_eq!(alt_odd, up);

    let outside_in: Vec<usize> =
        order_strings_for_direction(&active, StrumDirection::FingerstyleOutsideIn)
            .iter()
            .map(|n| n.string_index)
            .collect();
    assert_eq!(outside_in, vec![0, 5, 1, 4, 2, 3]);

    let inside_out: Vec<usize> =
        order_strings_for_direction(&active, StrumDirection::FingerstyleInsideOut)
            .iter()
            .map(|n| n.string_index)
            .collect();
    assert_eq!(inside_out, vec![2, 3, 1, 4, 0, 5]);

    let chuck_up: Vec<usize> =
        order_strings_for_direction(&active, StrumDirection::MuteChuck { downstroke: false })
            .iter()
            .map(|n| n.string_index)
            .collect();
    assert_eq!(chuck_up, up);
}

#[test]
fn twelve_string_tuning_and_capo_validation() {
    let Ok(twelve) = StringTuning::twelve_string_guitar(2) else {
        assert!(false, "十二弦吉他定弦构建失败");
        return;
    };
    assert_eq!(twelve.string_count(), 12);
    assert_eq!(twelve.capo(), 2);
    assert_eq!(twelve.open_pitches().len(), 12);
    assert_eq!(twelve.resolve_pitch(0, 0), Ok(42));
    assert_eq!(twelve.resolve_pitch(1, 0), Ok(54));

    let too_many = StringTuning::from_open_pitches(vec![40; 13], 0);
    assert!(matches!(
        too_many,
        Err(StrummerError::TooManyStrings { count: 13, max: 12 })
    ));

    let empty = StringTuning::from_open_pitches(Vec::new(), 0);
    assert_eq!(empty, Err(StrummerError::EmptyTuning));

    let bad_capo = StringTuning::standard_guitar_6(25);
    assert!(matches!(
        bad_capo,
        Err(StrummerError::CapoOutOfRange { capo: 25, max: 24 })
    ));

    let bad_open = StringTuning::from_open_pitches(vec![40, 128], 0);
    assert!(matches!(
        bad_open,
        Err(StrummerError::OpenPitchOutOfRange {
            string_index: 1,
            pitch: 128
        })
    ));

    let Ok(high_tuning) = StringTuning::from_open_pitches(vec![110], 10) else {
        assert!(false, "高音定弦构建失败");
        return;
    };
    let overflow = high_tuning.resolve_pitch(0, 10);
    assert!(matches!(
        overflow,
        Err(StrummerError::ComputedPitchOutOfRange {
            string_index: 0,
            raw_pitch: 130,
            ..
        })
    ));
    if let Err(err) = overflow {
        assert!(err.to_string().contains("越界"));
    }

    let fret_err = high_tuning.resolve_pitch(0, 25);
    assert!(matches!(
        fret_err,
        Err(StrummerError::FretOutOfRange {
            string_index: 0,
            fret: 25,
            max_fret: 24
        })
    ));
}

#[test]
fn drop_d_and_voicing_mutations_validate_indices() {
    let Ok(drop_d) = StringTuning::drop_d_guitar_6(0) else {
        assert!(false, "降 D 定弦构建失败");
        return;
    };
    assert_eq!(drop_d.resolve_pitch(0, 0), Ok(38));

    let mut voicing = GuitarVoicing::default();
    voicing.set_string(0, StringFingering::Muted);
    voicing.set_accent(0, true);
    voicing.set_accent(0, false);
    assert!(voicing.accent_strings().is_empty());
    assert_eq!(voicing.string_states().len(), 1);
    assert_eq!(
        voicing.active_string_notes(&drop_d),
        Err(StrummerError::EmptyVoicing)
    );

    voicing.set_string(9, StringFingering::Fretted(2));
    assert!(matches!(
        voicing.active_string_notes(&drop_d),
        Err(StrummerError::StringIndexOutOfRange {
            string_index: 9,
            string_count: 6
        })
    ));
}

#[test]
fn timing_curves_monotonicity_and_acceleration_shape() {
    let spread = 240;
    let total = 6;

    let linear: Vec<u32> = (0..total)
        .map(|i| curve_offset_ticks(i, total, spread, TimingCurve::Linear))
        .collect();
    assert_eq!(linear, vec![0, 48, 96, 144, 192, 240]);

    let accel: Vec<u32> = (0..total)
        .map(|i| curve_offset_ticks(i, total, spread, TimingCurve::Accelerando))
        .collect();
    assert_eq!(accel[0], 0);
    assert_eq!(accel[total - 1], spread);
    let accel_deltas: Vec<u32> = accel.windows(2).map(|w| w[1] - w[0]).collect();
    for pair in accel_deltas.windows(2) {
        assert!(pair[0] >= pair[1], "加速曲线相邻间距应单调递减");
    }

    let decel: Vec<u32> = (0..total)
        .map(|i| curve_offset_ticks(i, total, spread, TimingCurve::Decelerando))
        .collect();
    assert_eq!(decel[0], 0);
    assert_eq!(decel[total - 1], spread);
    let decel_deltas: Vec<u32> = decel.windows(2).map(|w| w[1] - w[0]).collect();
    for pair in decel_deltas.windows(2) {
        assert!(pair[0] <= pair[1], "减速曲线相邻间距应单调递增");
    }

    let swing: Vec<u32> = (0..total)
        .map(|i| curve_offset_ticks(i, total, spread, TimingCurve::Swing { ratio_bps: 6_667 }))
        .collect();
    assert_eq!(swing[0], 0);
    assert_eq!(swing[total - 1], spread);
    for pair in swing.windows(2) {
        assert!(pair[1] > pair[0], "摇摆曲线必须严格单调递增");
    }
    let swing_deltas: Vec<u32> = swing.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(swing_deltas[0] > swing_deltas[1]);
    assert!(swing_deltas[2] > swing_deltas[3]);
}

#[test]
fn ticks_and_ms_bidirectional_conversion_and_spread_clamping() {
    let Ok(us_quarter) = ticks_to_ms_x1000(960, 12_000) else {
        assert!(false, "四分音符微秒换算失败");
        return;
    };
    assert_eq!(us_quarter, 500_000);

    let Ok(ms_quarter) = ticks_to_ms_rounded(960, 12_000) else {
        assert!(false, "四分音符毫秒换算失败");
        return;
    };
    assert_eq!(ms_quarter, 500);

    let Ok(ticks_back) = ms_to_ticks_rounded(500, 12_000) else {
        assert!(false, "毫秒反算刻数失败");
        return;
    };
    assert_eq!(ticks_back, 960);

    assert!(matches!(
        ticks_to_ms_rounded(960, 100),
        Err(StrummerError::InvalidTempoBpm { bpm_x100: 100 })
    ));
    assert!(matches!(
        ms_to_ticks_rounded(100, 50_000),
        Err(StrummerError::InvalidTempoBpm { bpm_x100: 50_000 })
    ));

    let timing = StrumTimingConfig {
        spread_ticks: 1_200,
        min_spread_ticks: 40,
        max_spread_ticks: 300,
        ..StrumTimingConfig::default()
    };
    assert_eq!(timing.clamped_spread_ticks(), Ok(300));
}

#[test]
fn velocity_tilt_accent_and_mute_chuck_scaling() {
    let vel_cfg = VelocityConfig {
        base_velocity: 90,
        velocity_tilt: -20,
        accent_boost: 15,
        mute_chuck_velocity_scale_bps: 6_000,
    };
    assert_eq!(vel_cfg.compute_step_velocity(0, 5, false, false), Ok(90));
    assert_eq!(vel_cfg.compute_step_velocity(4, 5, false, false), Ok(70));
    assert_eq!(vel_cfg.compute_step_velocity(0, 5, true, false), Ok(105));
    assert_eq!(vel_cfg.compute_step_velocity(0, 5, false, true), Ok(54));

    let bad_vel = VelocityConfig {
        base_velocity: 0,
        ..VelocityConfig::default()
    };
    assert!(matches!(
        bad_vel.validate(),
        Err(StrummerError::InvalidVelocity { velocity: 0 })
    ));
}

#[test]
fn choke_all_strings_off_and_note_off_before_note_on_same_tick() {
    let Ok(tuning) = StringTuning::standard_guitar_6(0) else {
        assert!(false, "定弦初始化失败");
        return;
    };
    let timing = StrumTimingConfig {
        spread_ticks: 60,
        note_duration_ticks: 960,
        mute_chuck_duration_ticks: 30,
        jitter_max_ticks: 0,
        ..StrumTimingConfig::default()
    };
    let velocity = VelocityConfig::default();
    let Ok(spec) = MidiStrummerSpec::new(tuning, timing, velocity) else {
        assert!(false, "扫弦规范构建失败");
        return;
    };
    let voicing = build_e_major_voicing();
    let strokes = vec![
        StrumStrokeRequest {
            start_tick: 0,
            voicing: voicing.clone(),
            direction: StrumDirection::Downstroke,
            choke: ChokeConfig {
                choke_tick: None,
                all_strings_off_on_next_strum: true,
            },
        },
        StrumStrokeRequest {
            start_tick: 480,
            voicing: voicing.clone(),
            direction: StrumDirection::Upstroke,
            choke: ChokeConfig {
                choke_tick: Some(720),
                all_strings_off_on_next_strum: false,
            },
        },
        StrumStrokeRequest {
            start_tick: 960,
            voicing,
            direction: StrumDirection::MuteChuck { downstroke: true },
            choke: ChokeConfig::default(),
        },
    ];

    let Ok(plan) = spec.render_strum_pattern(&strokes, true) else {
        assert!(false, "扫弦织体渲染失败");
        return;
    };
    assert_eq!(plan.effective_spread_ticks, 60);
    assert_eq!(plan.events.len(), 36);

    let tick_480_events: Vec<&StrumMidiEvent> =
        plan.events.iter().filter(|e| e.tick == 480).collect();
    assert!(!tick_480_events.is_empty());
    let mut seen_note_on = false;
    for ev in tick_480_events {
        match ev.kind {
            MidiEventKind::NoteOff => {
                assert!(!seen_note_on, "同一刻内 NoteOff 必须严格排在 NoteOn 之前");
            }
            MidiEventKind::NoteOn => {
                seen_note_on = true;
            }
        }
    }
    assert!(seen_note_on);

    let stroke_two_offs: Vec<&StrumMidiEvent> = plan
        .events
        .iter()
        .filter(|e| e.kind == MidiEventKind::NoteOff && e.tick > 480 && e.tick <= 720)
        .collect();
    assert_eq!(stroke_two_offs.len(), 6);
    for ev in stroke_two_offs {
        assert_eq!(ev.tick, 720);
    }

    let chuck_on_ticks: Vec<u64> = plan
        .events
        .iter()
        .filter(|e| e.kind == MidiEventKind::NoteOn && e.tick >= 960)
        .map(|e| e.tick)
        .collect();
    let chuck_off_ticks: Vec<u64> = plan
        .events
        .iter()
        .filter(|e| e.kind == MidiEventKind::NoteOff && e.tick >= 960)
        .map(|e| e.tick)
        .collect();
    assert_eq!(chuck_on_ticks.len(), 6);
    assert_eq!(chuck_off_ticks.len(), 6);
    for (&on_t, &off_t) in chuck_on_ticks.iter().zip(chuck_off_ticks.iter()) {
        assert_eq!(off_t - on_t, 30);
    }
}

#[test]
fn deterministic_jitter_and_fnv1a64_replay_consistency() {
    let Ok(tuning) = StringTuning::twelve_string_guitar(0) else {
        assert!(false, "十二弦定弦初始化失败");
        return;
    };
    let timing = StrumTimingConfig {
        spread_ticks: 120,
        curve: TimingCurve::Accelerando,
        jitter_max_ticks: 8,
        seed: 0x1234_5678_9abc_def0,
        ..StrumTimingConfig::default()
    };
    let Ok(spec) = MidiStrummerSpec::new(tuning, timing, VelocityConfig::default()) else {
        assert!(false, "规范初始化失败");
        return;
    };
    let voicing = GuitarVoicing::from_frets(&[
        Some(0),
        Some(0),
        Some(2),
        Some(2),
        Some(2),
        Some(2),
        Some(1),
        Some(1),
        Some(0),
        Some(0),
        Some(0),
        Some(0),
    ]);
    let choke = ChokeConfig {
        choke_tick: Some(1_440),
        all_strings_off_on_next_strum: false,
    };
    let Ok(first) = spec.render_single_strum(480, &voicing, StrumDirection::Downstroke, &choke)
    else {
        assert!(false, "首次渲染失败");
        return;
    };
    let Ok(second) = spec.render_single_strum(480, &voicing, StrumDirection::Downstroke, &choke)
    else {
        assert!(false, "二次渲染失败");
        return;
    };
    assert_eq!(first, second);
    assert_eq!(first.digest_fnv1a64, compute_events_fnv1a64(&first.events));
    assert_ne!(first.digest_fnv1a64, 0);
    assert!(
        first
            .active_strings_by_pitch
            .get(&64)
            .is_some_and(|s| s.len() == 3)
    );

    let mut alt_timing = timing;
    alt_timing.seed = 0xfeed_face_cafe_beef;
    let Ok(alt_spec) = MidiStrummerSpec::new(spec.tuning.clone(), alt_timing, spec.velocity) else {
        assert!(false, "替换种子规范构建失败");
        return;
    };
    let Ok(third) = alt_spec.render_single_strum(480, &voicing, StrumDirection::Downstroke, &choke)
    else {
        assert!(false, "替换种子渲染失败");
        return;
    };
    assert_ne!(first.digest_fnv1a64, third.digest_fnv1a64);
}

#[test]
fn error_messages_are_simplified_chinese_and_sort_helper_works() {
    let Ok(tuning) = StringTuning::standard_guitar_6(0) else {
        assert!(false, "定弦初始化失败");
        return;
    };
    let Ok(spec) = MidiStrummerSpec::new(
        tuning,
        StrumTimingConfig::default(),
        VelocityConfig::default(),
    ) else {
        assert!(false, "规范初始化失败");
        return;
    };
    let voicing = build_e_major_voicing();
    let bad_choke = spec.render_single_strum(
        500,
        &voicing,
        StrumDirection::Downstroke,
        &ChokeConfig {
            choke_tick: Some(400),
            all_strings_off_on_next_strum: false,
        },
    );
    assert!(matches!(
        bad_choke,
        Err(StrummerError::InvalidChokeTick {
            choke_tick: 400,
            strum_start_tick: 500
        })
    ));
    if let Err(err) = bad_choke {
        assert!(err.to_string().contains("切弦止音时刻"));
    }

    let mut raw_events = vec![
        StrumMidiEvent {
            tick: 100,
            kind: MidiEventKind::NoteOn,
            string_index: 0,
            pitch: 40,
            velocity: 96,
        },
        StrumMidiEvent {
            tick: 100,
            kind: MidiEventKind::NoteOff,
            string_index: 0,
            pitch: 40,
            velocity: 0,
        },
    ];
    sort_midi_events(&mut raw_events);
    assert_eq!(raw_events[0].kind, MidiEventKind::NoteOff);
    assert_eq!(raw_events[1].kind, MidiEventKind::NoteOn);

    let dummy = ActiveStringNote {
        string_index: 0,
        fret: 0,
        midi_pitch: 40,
        is_accent: false,
    };
    assert_eq!(
        order_strings_for_direction(&[dummy], StrumDirection::FingerstyleInsideOut),
        vec![dummy]
    );
}
