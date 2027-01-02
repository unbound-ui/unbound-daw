use super::*;

fn make_note(
    event_id: u64,
    pitch: u8,
    velocity: u8,
    start_tick: u64,
    duration_ticks: u64,
) -> MidiNoteEvent {
    MidiNoteEvent {
        event_id,
        channel: 0,
        pitch,
        velocity,
        start_tick,
        duration_ticks,
        source_id: event_id,
        tap_index: 0,
        is_dry: true,
    }
}

#[test]
fn delay_division_ticks_and_tempo_conversion_are_exact() {
    assert_eq!(EchoDelayDivision::Quarter.base_ticks(), Ok(960));
    assert_eq!(EchoDelayDivision::DottedEighth.base_ticks(), Ok(720));
    assert_eq!(EchoDelayDivision::Eighth.base_ticks(), Ok(480));
    assert_eq!(EchoDelayDivision::EighthTriplet.base_ticks(), Ok(320));
    assert_eq!(EchoDelayDivision::Sixteenth.base_ticks(), Ok(240));
    assert_eq!(EchoDelayDivision::SixteenthTriplet.base_ticks(), Ok(160));
    assert_eq!(EchoDelayDivision::ThirtySecond.base_ticks(), Ok(120));
    assert!(EchoDelayDivision::EighthTriplet.is_triplet());
    assert!(!EchoDelayDivision::Eighth.is_triplet());
    assert_eq!(EchoDelayDivision::Quarter.to_milliseconds(120_000), Ok(500));
    assert_eq!(EchoDelayDivision::Eighth.to_milliseconds(120_000), Ok(250));
    assert_eq!(
        EchoDelayDivision::Quarter.to_samples(120_000, 48_000),
        Ok(24_000)
    );
    assert_eq!(
        EchoDelayDivision::CustomTicks(0).base_ticks(),
        Err(NoteEchoError::InvalidCustomDivisionTicks { ticks: 0 })
    );
}

#[test]
fn config_validation_reports_chinese_errors() {
    let mut cfg = NoteEchoConfig::default_spec();
    cfg.velocity_decay_permille = 0;
    let err = cfg.validate().err();
    assert_eq!(
        err,
        Some(NoteEchoError::InvalidVelocityDecay { permille: 0 })
    );
    if let Some(e) = err {
        assert!(e.to_string().contains("力度衰减千分比无效"));
    }

    let mut cfg2 = NoteEchoConfig::default_spec();
    cfg2.max_polyphony = 0;
    assert_eq!(
        cfg2.validate(),
        Err(NoteEchoError::InvalidPolyphonyLimit {
            limit: 0,
            max_limit: 64
        })
    );

    let mut cfg3 = NoteEchoConfig::default_spec();
    cfg3.transpose = TransposeProgression::ScaleLocked {
        semitone_step: 2,
        scale_mask: 0,
        root_pc: 0,
    };
    assert_eq!(
        cfg3.validate(),
        Err(NoteEchoError::InvalidScaleMask { mask: 0 })
    );
}

#[test]
fn exponential_and_linear_velocity_decay_behave_deterministically() {
    let mut cfg = NoteEchoConfig::default_spec();
    cfg.velocity_decay_permille = 500;
    cfg.decay_mode = FeedbackDecayMode::Exponential;
    assert_eq!(cfg.tap_velocity(100, 0), 100);
    assert_eq!(cfg.tap_velocity(100, 1), 50);
    assert_eq!(cfg.tap_velocity(100, 2), 25);
    assert_eq!(cfg.tap_velocity(100, 3), 13);

    cfg.decay_mode = FeedbackDecayMode::Linear;
    cfg.velocity_decay_permille = 750;
    assert_eq!(cfg.tap_velocity(100, 1), 75);
    assert_eq!(cfg.tap_velocity(100, 2), 50);
    assert_eq!(cfg.tap_velocity(100, 4), 0);

    cfg.decay_mode = FeedbackDecayMode::SoftFloor;
    cfg.min_velocity = 20;
    cfg.velocity_decay_permille = 500;
    assert_eq!(cfg.tap_velocity(100, 1), 60);
    assert_eq!(cfg.tap_velocity(100, 2), 40);
}

#[test]
fn swing_delay_and_duration_scaling_work_as_specified() {
    let mut cfg = NoteEchoConfig::default_spec();
    cfg.division = EchoDelayDivision::Eighth;
    cfg.swing_percent = 60;
    cfg.duration_scale_permille = 800;
    assert_eq!(cfg.tap_delay_ticks(1), Ok(528));
    assert_eq!(cfg.tap_delay_ticks(2), Ok(960));
    assert_eq!(cfg.tap_delay_ticks(3), Ok(1488));
    assert_eq!(cfg.tap_duration_ticks(1000, 1), 800);
    assert_eq!(cfg.tap_duration_ticks(1000, 2), 640);
}

#[test]
fn transpose_progression_and_pitch_boundary_policies() {
    let mut cfg = NoteEchoConfig::default_spec();
    cfg.transpose = TransposeProgression::ConstantStep { semitones: 7 };
    cfg.pitch_boundary = PitchBoundaryPolicy::Clamp;
    assert_eq!(cfg.tap_pitch(120, 1), Some(127));
    assert_eq!(cfg.tap_pitch(120, 2), Some(127));

    cfg.pitch_boundary = PitchBoundaryPolicy::DropOutOfRange;
    assert_eq!(cfg.tap_pitch(120, 1), Some(127));
    assert_eq!(cfg.tap_pitch(120, 2), None);

    cfg.pitch_boundary = PitchBoundaryPolicy::WrapOctave;
    assert_eq!(cfg.tap_pitch(122, 1), Some(117));

    cfg.transpose = TransposeProgression::PingPongOctave {
        step_semitones: 5,
        max_span: 10,
    };
    cfg.pitch_boundary = PitchBoundaryPolicy::Clamp;
    assert_eq!(cfg.tap_pitch(60, 1), Some(65));
    assert_eq!(cfg.tap_pitch(60, 2), Some(70));
    assert_eq!(cfg.tap_pitch(60, 3), Some(65));

    let c_major_mask: u16 = 0b1010_1011_0101;
    cfg.transpose = TransposeProgression::ScaleLocked {
        semitone_step: 1,
        scale_mask: c_major_mask,
        root_pc: 0,
    };
    assert_eq!(cfg.tap_pitch(60, 1), Some(62));
}

#[test]
fn polyphony_guard_steals_quietest_and_never_exceeds_limit() {
    let mut cfg = NoteEchoConfig::default_spec();
    cfg.division = EchoDelayDivision::Sixteenth;
    cfg.max_taps = 6;
    cfg.velocity_decay_permille = 850;
    cfg.max_polyphony = 4;
    cfg.polyphony_policy = PolyphonyGuardPolicy::StealQuietest;
    cfg.include_dry = true;

    let input = vec![
        make_note(1, 60, 110, 0, 2400),
        make_note(2, 64, 100, 0, 2400),
        make_note(3, 67, 90, 0, 2400),
    ];

    let result = render_note_echo_sequence(&input, &cfg);
    assert!(result.is_ok());
    if let Ok(rendered) = result {
        assert!(rendered.stats.peak_polyphony <= 4);
        assert!(compute_peak_polyphony(&rendered.events) <= 4);
        assert!(rendered.stats.stolen_voice_count > 0);
        assert!(rendered.stats.echo_count > 0);
    }
}

#[test]
fn polyphony_guard_reject_new_drops_overflow_voices() {
    let mut cfg = NoteEchoConfig::default_spec();
    cfg.division = EchoDelayDivision::Sixteenth;
    cfg.max_taps = 5;
    cfg.velocity_decay_permille = 800;
    cfg.max_polyphony = 3;
    cfg.polyphony_policy = PolyphonyGuardPolicy::RejectNew;

    let input = vec![
        make_note(1, 60, 110, 0, 2000),
        make_note(2, 64, 100, 0, 2000),
    ];

    let result = render_note_echo_sequence(&input, &cfg);
    assert!(result.is_ok());
    if let Ok(rendered) = result {
        assert_eq!(compute_peak_polyphony(&rendered.events), 3);
        assert!(rendered.stats.dropped_polyphony_count > 0);
    }
}

#[test]
fn engine_prunes_finished_voices_and_tracks_channels() {
    let mut cfg = NoteEchoConfig::default_spec();
    cfg.division = EchoDelayDivision::Quarter;
    cfg.max_taps = 2;
    cfg.feedback_channel_offset = 1;
    let mut engine = match NoteEchoEngine::new(cfg) {
        Ok(eng) => eng,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };

    let input = vec![make_note(10, 62, 100, 0, 2400)];
    let rendered = engine.process_notes(&input);
    assert!(rendered.is_ok());
    assert_eq!(engine.active_voice_count(), 3);
    assert_eq!(engine.channel_voice_counts().get(&0), Some(&1));
    assert_eq!(engine.channel_voice_counts().get(&1), Some(&2));
    assert_eq!(engine.active_pitch_set().len(), 2);

    let removed = engine.prune_finished_at(2500);
    assert_eq!(removed, 1);
    assert_eq!(engine.active_voice_count(), 2);
}

#[test]
fn render_is_deterministic_across_repeated_runs() {
    let mut cfg = NoteEchoConfig::default_spec();
    cfg.division = EchoDelayDivision::Eighth;
    cfg.max_taps = 5;
    cfg.velocity_decay_permille = 720;
    cfg.transpose = TransposeProgression::Alternating {
        up_semitones: 12,
        down_semitones: -5,
    };
    cfg.polyphony_policy = PolyphonyGuardPolicy::StealOldest;
    cfg.max_polyphony = 6;

    let input = vec![
        make_note(1, 60, 100, 0, 960),
        make_note(2, 67, 92, 240, 960),
    ];

    let first = render_note_echo_sequence(&input, &cfg);
    let second = render_note_echo_sequence(&input, &cfg);
    assert_eq!(first, second);
}
