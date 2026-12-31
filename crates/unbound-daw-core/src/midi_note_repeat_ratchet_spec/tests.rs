use super::*;

fn sample_note(duration_ticks: u64) -> SourceMidiNote {
    SourceMidiNote {
        start_tick: 960,
        duration_ticks,
        channel: 0,
        pitch: 36,
        velocity: 100,
    }
}

#[test]
fn beat_division_ticks_match_ppq_960() -> Result<(), NoteRepeatSpecError> {
    assert_eq!(BeatDivision::Whole.ticks(960)?, 3840);
    assert_eq!(BeatDivision::Half.ticks(960)?, 1920);
    assert_eq!(BeatDivision::Quarter.ticks(960)?, 960);
    assert_eq!(BeatDivision::Eighth.ticks(960)?, 480);
    assert_eq!(BeatDivision::Sixteenth.ticks(960)?, 240);
    assert_eq!(BeatDivision::ThirtySecond.ticks(960)?, 120);
    assert_eq!(BeatDivision::SixtyFourth.ticks(960)?, 60);
    assert_eq!(BeatDivision::QuarterTriplet.ticks(960)?, 640);
    assert_eq!(BeatDivision::EighthTriplet.ticks(960)?, 320);
    assert_eq!(BeatDivision::SixteenthTriplet.ticks(960)?, 160);
    assert_eq!(BeatDivision::ThirtySecondTriplet.ticks(960)?, 80);
    assert!(BeatDivision::SixteenthTriplet.is_triplet());
    assert!(!BeatDivision::Sixteenth.is_triplet());
    Ok(())
}

#[test]
fn expand_note_repeat_applies_accents_and_preserves_total_span() -> Result<(), NoteRepeatSpecError>
{
    let note = sample_note(1000);
    let config = NoteRepeatConfig {
        division: BeatDivision::Sixteenth,
        accent: AccentRule {
            accent_every: 4,
            accent_velocity_delta: 20,
            secondary_every: 2,
            secondary_velocity_delta: 6,
            velocity_floor: 20,
            velocity_ceil: 118,
        },
        gate: GatePolicy {
            gate_percent: 50.0,
            min_gate_percent: 10.0,
            max_gate_percent: 100.0,
            min_duration_ticks: 1,
            prevent_overlap: true,
        },
        ..NoteRepeatConfig::default()
    };

    let report = expand_note_repeat(&note, &config)?;
    assert_eq!(report.notes.len(), 5);
    assert_eq!(report.total_span_ticks, 1000);
    assert!(!report.was_gate_clamped);
    assert_eq!(report.notes[0].velocity, 118);
    assert!(report.notes[0].is_accented);
    assert_eq!(report.notes[0].duration_ticks, 120);
    assert_eq!(report.notes[1].velocity, 100);
    assert!(!report.notes[1].is_accented);
    assert_eq!(report.notes[2].velocity, 106);
    assert_eq!(report.notes[4].start_tick, 1920);
    assert_eq!(report.notes[4].step_span_ticks, 40);
    assert_eq!(report.notes[4].duration_ticks, 20);
    Ok(())
}

#[test]
fn expand_ratchet_accelerating_and_decelerating_are_monotonic() -> Result<(), NoteRepeatSpecError> {
    let note = sample_note(960);

    let accel = expand_ratchet(
        &note,
        &RatchetConfig {
            count: 5,
            curve: RatchetCurve::Accelerating { factor: 4.0 },
            ..RatchetConfig::default()
        },
    )?;
    assert_eq!(accel.notes.len(), 5);
    assert_eq!(accel.total_span_ticks, 960);
    let accel_sum: u64 = accel.notes.iter().map(|item| item.step_span_ticks).sum();
    assert_eq!(accel_sum, 960);
    assert!(accel.notes[0].step_span_ticks > accel.notes[4].step_span_ticks);
    for pair in accel.notes.windows(2) {
        assert!(pair[0].start_tick < pair[1].start_tick);
        assert!(pair[0].step_span_ticks >= pair[1].step_span_ticks);
    }

    let decel = expand_ratchet(
        &note,
        &RatchetConfig {
            count: 5,
            curve: RatchetCurve::Decelerating { factor: 4.0 },
            ..RatchetConfig::default()
        },
    )?;
    assert_eq!(decel.notes.len(), 5);
    assert_eq!(decel.total_span_ticks, 960);
    assert!(decel.notes[0].step_span_ticks < decel.notes[4].step_span_ticks);
    for pair in decel.notes.windows(2) {
        assert!(pair[0].start_tick < pair[1].start_tick);
        assert!(pair[0].step_span_ticks <= pair[1].step_span_ticks);
    }
    Ok(())
}

#[test]
fn gate_percentage_clamping_handles_overlap_and_bounds() -> Result<(), NoteRepeatSpecError> {
    let overlap_policy = GatePolicy {
        gate_percent: 160.0,
        min_gate_percent: 10.0,
        max_gate_percent: 180.0,
        min_duration_ticks: 1,
        prevent_overlap: true,
    };
    let (clamped, changed) = clamp_gate_percent(&overlap_policy)?;
    assert!((clamped - 100.0).abs() < 1e-9);
    assert!(changed);

    let legato_policy = GatePolicy {
        gate_percent: 130.0,
        min_gate_percent: 10.0,
        max_gate_percent: 150.0,
        min_duration_ticks: 1,
        prevent_overlap: false,
    };
    let (legato_clamped, legato_changed) = clamp_gate_percent(&legato_policy)?;
    assert!((legato_clamped - 130.0).abs() < 1e-9);
    assert!(!legato_changed);

    let low_policy = GatePolicy {
        gate_percent: 2.0,
        min_gate_percent: 15.0,
        max_gate_percent: 90.0,
        min_duration_ticks: 1,
        prevent_overlap: true,
    };
    let (low_clamped, low_changed) = clamp_gate_percent(&low_policy)?;
    assert!((low_clamped - 15.0).abs() < 1e-9);
    assert!(low_changed);
    Ok(())
}

#[test]
fn expansion_limits_protect_against_dos() {
    let huge_note = sample_note(960_000);
    let repeat_err = expand_note_repeat(
        &huge_note,
        &NoteRepeatConfig {
            division: BeatDivision::SixtyFourth,
            max_expansions: 512,
            ..NoteRepeatConfig::default()
        },
    );
    assert_eq!(repeat_err, Err(NoteRepeatSpecError::ExpansionLimitExceeded));

    let ratchet_err = expand_ratchet(
        &sample_note(960),
        &RatchetConfig {
            count: 64,
            max_expansions: 32,
            ..RatchetConfig::default()
        },
    );
    assert_eq!(
        ratchet_err,
        Err(NoteRepeatSpecError::ExpansionLimitExceeded)
    );

    let invalid_limit_err = expand_ratchet(
        &sample_note(960),
        &RatchetConfig {
            count: 4,
            max_expansions: 5000,
            ..RatchetConfig::default()
        },
    );
    assert_eq!(
        invalid_limit_err,
        Err(NoteRepeatSpecError::InvalidMaxExpansionLimit)
    );
}

#[test]
fn validation_errors_return_chinese_messages() {
    let cases = [
        NoteRepeatSpecError::InvalidChannel,
        NoteRepeatSpecError::InvalidPitch,
        NoteRepeatSpecError::InvalidVelocity,
        NoteRepeatSpecError::InvalidSourceDuration,
        NoteRepeatSpecError::InvalidPpq,
        NoteRepeatSpecError::InvalidDivisionResolution,
        NoteRepeatSpecError::InvalidAccentBounds,
        NoteRepeatSpecError::InvalidGatePolicy,
        NoteRepeatSpecError::InvalidRatchetCount,
        NoteRepeatSpecError::InvalidRatchetFactor,
        NoteRepeatSpecError::RatchetDurationTooShort,
        NoteRepeatSpecError::InvalidMaxExpansionLimit,
        NoteRepeatSpecError::ExpansionLimitExceeded,
    ];
    for err in cases {
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        assert_eq!(err.to_string(), msg);
    }
}

#[test]
fn invalid_inputs_are_rejected() {
    let bad_channel = SourceMidiNote {
        channel: 16,
        ..sample_note(960)
    };
    assert_eq!(
        expand_note_repeat(&bad_channel, &NoteRepeatConfig::default()),
        Err(NoteRepeatSpecError::InvalidChannel)
    );

    let bad_factor = RatchetConfig {
        count: 4,
        curve: RatchetCurve::Accelerating { factor: f64::NAN },
        ..RatchetConfig::default()
    };
    assert_eq!(
        expand_ratchet(&sample_note(960), &bad_factor),
        Err(NoteRepeatSpecError::InvalidRatchetFactor)
    );

    let too_short = RatchetConfig {
        count: 8,
        curve: RatchetCurve::Uniform,
        ..RatchetConfig::default()
    };
    assert_eq!(
        expand_ratchet(&sample_note(4), &too_short),
        Err(NoteRepeatSpecError::RatchetDurationTooShort)
    );

    assert_eq!(
        BeatDivision::QuarterTriplet.ticks(100),
        Err(NoteRepeatSpecError::InvalidDivisionResolution)
    );
}
