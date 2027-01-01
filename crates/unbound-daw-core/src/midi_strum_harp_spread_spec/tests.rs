use super::{
    HarpSpreadConfig, HarpSpreadError, InputNote, InstrumentStyle, SpreadCurve, SpreadDirection,
    compute_deterministic_jitter, evaluate_spread_curve, ms_to_samples, ms_to_ticks,
    order_note_indices, plan_harp_strum_spread, validate_notes,
};

fn sample_chord() -> Vec<InputNote> {
    vec![
        InputNote {
            pitch: 64,
            velocity: 96,
            duration_ticks: 960,
            string_index: None,
        },
        InputNote {
            pitch: 48,
            velocity: 104,
            duration_ticks: 960,
            string_index: None,
        },
        InputNote {
            pitch: 60,
            velocity: 100,
            duration_ticks: 960,
            string_index: None,
        },
        InputNote {
            pitch: 67,
            velocity: 92,
            duration_ticks: 960,
            string_index: None,
        },
    ]
}

#[test]
fn validates_empty_and_out_of_range_inputs() {
    let empty: Vec<InputNote> = Vec::new();
    assert_eq!(validate_notes(&empty), Err(HarpSpreadError::EmptyNotes));

    let bad_pitch = [InputNote {
        pitch: 128,
        velocity: 80,
        duration_ticks: 480,
        string_index: None,
    }];
    assert_eq!(
        validate_notes(&bad_pitch),
        Err(HarpSpreadError::InvalidPitch)
    );

    let zero_vel = [InputNote {
        pitch: 60,
        velocity: 0,
        duration_ticks: 480,
        string_index: None,
    }];
    assert_eq!(
        validate_notes(&zero_vel),
        Err(HarpSpreadError::InvalidVelocity)
    );

    let zero_dur = [InputNote {
        pitch: 60,
        velocity: 80,
        duration_ticks: 0,
        string_index: None,
    }];
    assert_eq!(
        validate_notes(&zero_dur),
        Err(HarpSpreadError::InvalidDuration)
    );

    let too_many: Vec<InputNote> = (0..65)
        .map(|idx| InputNote {
            pitch: (idx % 120) as u8,
            velocity: 90,
            duration_ticks: 240,
            string_index: None,
        })
        .collect();
    assert_eq!(
        validate_notes(&too_many),
        Err(HarpSpreadError::TooManyNotes)
    );
}

#[test]
fn error_messages_are_chinese() {
    let errors = [
        HarpSpreadError::EmptyNotes,
        HarpSpreadError::TooManyNotes,
        HarpSpreadError::InvalidPitch,
        HarpSpreadError::InvalidVelocity,
        HarpSpreadError::InvalidDuration,
        HarpSpreadError::InvalidSpreadMs,
        HarpSpreadError::InvalidTempoBpm,
        HarpSpreadError::InvalidPpq,
        HarpSpreadError::InvalidSampleRate,
        HarpSpreadError::InvalidVelocityTaper,
        HarpSpreadError::InvalidHumanizeAmount,
        HarpSpreadError::InvalidCurveGamma,
        HarpSpreadError::InvalidAnchorOffset,
        HarpSpreadError::InvalidCurvePosition,
        HarpSpreadError::NumericOverflow,
    ];
    for err in errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().all(|ch| !ch.is_ascii_alphabetic()));
    }
}

#[test]
fn orders_indices_for_all_directions() {
    let chord = sample_chord();
    assert_eq!(
        order_note_indices(&chord, SpreadDirection::Upward),
        vec![1, 2, 0, 3]
    );
    assert_eq!(
        order_note_indices(&chord, SpreadDirection::Downward),
        vec![3, 0, 2, 1]
    );
    assert_eq!(
        order_note_indices(&chord, SpreadDirection::CenterOutward),
        vec![2, 0, 1, 3]
    );
    assert_eq!(
        order_note_indices(&chord, SpreadDirection::EdgesInward),
        vec![1, 3, 2, 0]
    );
    assert_eq!(
        order_note_indices(&chord, SpreadDirection::Alternating),
        vec![1, 0, 2, 3]
    );
}

#[test]
fn evaluates_curves_and_boundaries() -> Result<(), HarpSpreadError> {
    assert_eq!(evaluate_spread_curve(0.0, SpreadCurve::Linear, 1.0)?, 0.0);
    assert_eq!(evaluate_spread_curve(1.0, SpreadCurve::Linear, 1.0)?, 1.0);
    assert_eq!(evaluate_spread_curve(0.5, SpreadCurve::Linear, 1.5)?, 0.5);
    let exp_mid = evaluate_spread_curve(0.5, SpreadCurve::Exponential, 2.0)?;
    let log_mid = evaluate_spread_curve(0.5, SpreadCurve::Logarithmic, 2.0)?;
    let s_mid = evaluate_spread_curve(0.5, SpreadCurve::SCurve, 1.0)?;
    assert!((exp_mid - 0.25).abs() < 1e-9);
    assert!((log_mid - 0.75).abs() < 1e-9);
    assert!((s_mid - 0.5).abs() < 1e-9);
    assert_eq!(
        evaluate_spread_curve(1.2, SpreadCurve::Linear, 1.0),
        Err(HarpSpreadError::InvalidCurvePosition)
    );
    assert_eq!(
        evaluate_spread_curve(0.5, SpreadCurve::Exponential, 0.1),
        Err(HarpSpreadError::InvalidCurveGamma)
    );
    Ok(())
}

#[test]
fn converts_ms_to_ticks_and_samples() -> Result<(), HarpSpreadError> {
    assert_eq!(ms_to_ticks(500.0, 120.0, 480)?, 480);
    assert_eq!(ms_to_samples(100.0, 48000)?, 4800);
    assert_eq!(
        ms_to_ticks(100.0, 10.0, 480),
        Err(HarpSpreadError::InvalidTempoBpm)
    );
    assert_eq!(
        ms_to_samples(100.0, 1000),
        Err(HarpSpreadError::InvalidSampleRate)
    );
    assert_eq!(
        ms_to_ticks(f64::NAN, 120.0, 480),
        Err(HarpSpreadError::NumericOverflow)
    );
    Ok(())
}

#[test]
fn jitter_is_deterministic_and_bounded() {
    let a = compute_deterministic_jitter(42, 3, 0.2);
    let b = compute_deterministic_jitter(42, 3, 0.2);
    let c = compute_deterministic_jitter(43, 3, 0.2);
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert!(a >= -0.2 && a <= 0.2);
    assert_eq!(compute_deterministic_jitter(42, 3, 0.0), 0.0);
}

#[test]
fn plans_concert_harp_spread_and_checksum_is_stable() -> Result<(), HarpSpreadError> {
    let chord = sample_chord();
    let cfg = HarpSpreadConfig::default_for_style(InstrumentStyle::ConcertHarp);
    let plan_a = plan_harp_strum_spread(&chord, &cfg)?;
    let plan_b = plan_harp_strum_spread(&chord, &cfg)?;

    assert_eq!(plan_a, plan_b);
    assert_eq!(plan_a.notes.len(), 4);
    assert_eq!(plan_a.notes[0].pitch, 48);
    assert_eq!(plan_a.notes[3].pitch, 67);
    assert!((plan_a.total_span_ms - cfg.total_spread_ms).abs() < 1e-9);
    assert!(plan_a.notes[3].duration_ticks < 960);
    assert!(plan_a.notes[0].onset_offset_samples == 0);
    assert!(plan_a.notes[3].onset_offset_samples > plan_a.notes[0].onset_offset_samples);
    Ok(())
}

#[test]
fn single_note_has_zero_span_and_respects_anchor_offset() -> Result<(), HarpSpreadError> {
    let single = [InputNote {
        pitch: 72,
        velocity: 88,
        duration_ticks: 480,
        string_index: Some(5),
    }];
    let mut cfg = HarpSpreadConfig::default_for_style(InstrumentStyle::PizzicatoStrings);
    cfg.anchor_offset_ms = -25.0;
    let plan = plan_harp_strum_spread(&single, &cfg)?;
    assert_eq!(plan.notes.len(), 1);
    assert_eq!(plan.total_span_ms, 0.0);
    assert!((plan.notes[0].onset_offset_ms - (-25.0)).abs() < 1e-9);
    assert!(plan.notes[0].onset_offset_ticks < 0);
    assert_eq!(plan.notes[0].duration_ticks, 480);
    Ok(())
}
