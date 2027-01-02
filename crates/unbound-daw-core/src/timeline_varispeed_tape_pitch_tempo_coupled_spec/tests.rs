use super::*;

#[test]
fn percent_ratio_round_trip() {
    for &pct in &[-50.0, -25.0, 0.0, 25.0, 50.0, 100.0] {
        let ratio = percent_to_ratio(pct).ok();
        assert!(ratio.is_some());
        if let Some(r) = ratio {
            let back = ratio_to_percent(r).ok();
            assert!(back.is_some());
            if let Some(p) = back {
                assert!((p - pct).abs() < 1e-9);
            }
        }
    }
}

#[test]
fn cents_and_semitones_coupled_octave() {
    let up = cents_to_ratio(1200.0).ok();
    assert_eq!(up, Some(2.0));
    let down = cents_to_ratio(-1200.0).ok();
    assert_eq!(down, Some(0.5));
    let unity = cents_to_ratio(0.0).ok();
    assert_eq!(unity, Some(1.0));
    let max_err = round_trip_max_error_cents(&[-1200.0, -700.0, -100.0, 0.0, 350.0, 1200.0]).ok();
    assert!(max_err.is_some());
    if let Some(err) = max_err {
        assert!(err < 1e-9);
    }
}

#[test]
fn bpm_conversion_matches_other_expressions() {
    let summary = convert_expression(
        VarispeedExpression::TargetBpm {
            base_bpm: 120.0,
            target_bpm: 240.0,
        },
        120.0,
    )
    .ok();
    assert!(summary.is_some());
    if let Some(s) = summary {
        assert!((s.speed_ratio - 2.0).abs() < 1e-9);
        assert!((s.percent - 100.0).abs() < 1e-9);
        assert!((s.cents - 1200.0).abs() < 1e-9);
        assert!((s.semitones - 12.0).abs() < 1e-9);
        assert!((s.target_bpm - 240.0).abs() < 1e-9);
    }
}

#[test]
fn speed_only_vs_speed_and_pitch_behavior() {
    let speed_only = evaluate_varispeed_state(
        VarispeedMode::SpeedOnly,
        VarispeedExpression::Percent(100.0),
    )
    .ok();
    let coupled = evaluate_varispeed_state(
        VarispeedMode::SpeedAndPitch,
        VarispeedExpression::Percent(100.0),
    )
    .ok();
    assert!(speed_only.is_some());
    assert!(coupled.is_some());
    if let (Some(a), Some(b)) = (speed_only, coupled) {
        assert!((a.speed_ratio - 2.0).abs() < 1e-9);
        assert!((a.effective_pitch_cents - 0.0).abs() < 1e-9);
        assert!((a.effective_pitch_ratio - 1.0).abs() < 1e-9);
        assert!((b.speed_ratio - 2.0).abs() < 1e-9);
        assert!((b.effective_pitch_cents - 1200.0).abs() < 1e-9);
        assert!((b.effective_pitch_ratio - 2.0).abs() < 1e-9);
    }
}

#[test]
fn effective_sample_rate_and_resampled_frames() {
    let state = evaluate_varispeed_state(
        VarispeedMode::SpeedAndPitch,
        VarispeedExpression::Semitones(-12.0),
    )
    .ok();
    assert!(state.is_some());
    if let Some(st) = state {
        let res = calculate_effective_sample_rate(48_000.0, 96_000, &st).ok();
        assert!(res.is_some());
        if let Some(r) = res {
            assert!((r.effective_sample_rate_hz - 24_000.0).abs() < 1e-9);
            assert!((r.pitch_ratio - 0.5).abs() < 1e-9);
            assert_eq!(r.resampled_frame_count, 192_000);
        }
    }
}

#[test]
fn clip_span_scaling_anchored_and_origin() {
    let span = ClipSampleSpan {
        start_sample: 4_000,
        end_sample: 12_000,
    };
    let anchored = scale_clip_sample_span(span, 2.0, true).ok();
    assert_eq!(
        anchored,
        Some(ScaledClipSpan {
            original_start_sample: 4_000,
            original_end_sample: 12_000,
            scaled_start_sample: 4_000,
            scaled_end_sample: 8_000,
            original_length_samples: 8_000,
            scaled_length_samples: 4_000,
        })
    );
    let origin = scale_clip_sample_span(span, 2.0, false).ok();
    assert_eq!(
        origin,
        Some(ScaledClipSpan {
            original_start_sample: 4_000,
            original_end_sample: 12_000,
            scaled_start_sample: 2_000,
            scaled_end_sample: 6_000,
            original_length_samples: 8_000,
            scaled_length_samples: 4_000,
        })
    );
}

#[test]
fn midi_retime_coupled_and_decoupled() {
    let notes = [
        MidiNoteEvent {
            note_id: 1,
            note: 60,
            velocity: 100,
            start_tick: 480,
            duration_ticks: 240,
        },
        MidiNoteEvent {
            note_id: 2,
            note: 64,
            velocity: 90,
            start_tick: 960,
            duration_ticks: 480,
        },
    ];
    let coupled = evaluate_varispeed_state(
        VarispeedMode::SpeedAndPitch,
        VarispeedExpression::Cents(1200.0),
    )
    .ok();
    assert!(coupled.is_some());
    if let Some(st) = coupled {
        let report = retime_midi_notes(&notes, &st).ok();
        assert!(report.is_some());
        if let Some(rep) = report {
            assert_eq!(rep.notes.len(), 2);
            assert_eq!(rep.notes[0].effective_note, 72);
            assert_eq!(rep.notes[0].start_tick, 240);
            assert_eq!(rep.notes[0].duration_ticks, 120);
            assert_eq!(rep.notes[1].effective_note, 76);
            assert_eq!(rep.pitch_histogram.get(&72), Some(&1));
            assert_eq!(rep.unique_effective_pitches.len(), 2);
        }
    }

    let speed_only =
        evaluate_varispeed_state(VarispeedMode::SpeedOnly, VarispeedExpression::Cents(1200.0)).ok();
    assert!(speed_only.is_some());
    if let Some(st) = speed_only {
        let report = retime_midi_notes(&notes, &st).ok();
        assert!(report.is_some());
        if let Some(rep) = report {
            assert_eq!(rep.notes[0].effective_note, 60);
            assert_eq!(rep.notes[0].start_tick, 240);
            assert_eq!(rep.notes[0].duration_ticks, 120);
        }
    }
}

#[test]
fn validation_rejects_out_of_range_and_non_finite() {
    assert!(matches!(
        percent_to_ratio(-51.0),
        Err(VarispeedError::PercentOutOfRange { .. })
    ));
    assert!(matches!(
        percent_to_ratio(f64::NAN),
        Err(VarispeedError::NonFiniteInput { .. })
    ));
    assert!(matches!(
        cents_to_ratio(1300.0),
        Err(VarispeedError::CentsOutOfRange { .. })
    ));
    assert!(matches!(
        bpm_to_ratio(0.0, 120.0),
        Err(VarispeedError::InvalidBpm { .. })
    ));
    assert!(matches!(
        scale_clip_sample_span(
            ClipSampleSpan {
                start_sample: 20,
                end_sample: 10
            },
            1.0,
            true
        ),
        Err(VarispeedError::InvalidClipSpan { .. })
    ));
    let state = evaluate_varispeed_state(
        VarispeedMode::SpeedAndPitch,
        VarispeedExpression::Cents(1200.0),
    )
    .ok();
    assert!(state.is_some());
    if let Some(st) = state {
        let high = [MidiNoteEvent {
            note_id: 9,
            note: 120,
            velocity: 100,
            start_tick: 0,
            duration_ticks: 100,
        }];
        assert!(matches!(
            retime_midi_notes(&high, &st),
            Err(VarispeedError::MidiPitchOutOfRange { .. })
        ));
    }
    let msg = VarispeedError::InvalidMidiDuration { duration_ticks: 0 }.to_string();
    assert!(msg.contains("MIDI"));
}
