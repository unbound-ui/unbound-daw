use super::*;

fn sample_em_voicing() -> Result<GuitarVoicing, StrumVoicingError> {
    GuitarVoicing::new(vec![
        GuitarStringNote {
            string_index: 0,
            midi_note: 40,
            velocity_bias: 4,
            muted: false,
        },
        GuitarStringNote {
            string_index: 1,
            midi_note: 47,
            velocity_bias: 2,
            muted: false,
        },
        GuitarStringNote {
            string_index: 2,
            midi_note: 52,
            velocity_bias: 0,
            muted: false,
        },
        GuitarStringNote {
            string_index: 3,
            midi_note: 55,
            velocity_bias: 0,
            muted: false,
        },
        GuitarStringNote {
            string_index: 4,
            midi_note: 59,
            velocity_bias: -2,
            muted: false,
        },
        GuitarStringNote {
            string_index: 5,
            midi_note: 64,
            velocity_bias: -4,
            muted: false,
        },
    ])
}

fn default_timing() -> StrumTimingSpec {
    StrumTimingSpec {
        spread_ticks: 120,
        direction: StrumDirection::Down,
        curve: StrumCurveShape::Linear,
        accel_bps: 0,
        humanize_ticks_max: 0,
        humanize_velocity_max: 0,
        deterministic_seed: 42,
    }
}

fn default_picking() -> AlternatePickingSpec {
    AlternatePickingSpec {
        base_velocity: 100,
        upstroke_decay_bps: 1_500,
        per_string_decay_bps: 600,
        ghost_velocity_scale_bps: 3_500,
        palm_mute_decay_bps: 3_000,
        accent_boost_bps: 1_200,
        floor_velocity: 12,
        ceil_velocity: 127,
    }
}

#[test]
fn ppq_matches_timebase_baseline() {
    assert_eq!(ppq_baseline(), 960);
}

#[test]
fn ticks_to_micros_exact_at_120_bpm() -> Result<(), StrumVoicingError> {
    assert_eq!(ticks_to_micros(960, 120_000)?, 500_000);
    assert_eq!(ticks_to_micros(480, 120_000)?, 250_000);
    assert_eq!(ticks_to_micros(1920, 60_000)?, 2_000_000);
    Ok(())
}

#[test]
fn ticks_to_micros_rejects_out_of_range_bpm() {
    assert_eq!(
        ticks_to_micros(960, 19_999),
        Err(StrumVoicingError::BpmOutOfRange { bpm_milli: 19_999 })
    );
    assert_eq!(
        ticks_to_micros(960, 400_001),
        Err(StrumVoicingError::BpmOutOfRange { bpm_milli: 400_001 })
    );
}

#[test]
fn voicing_validation_rejects_invalid_inputs() {
    assert_eq!(
        GuitarVoicing::new(vec![]),
        Err(StrumVoicingError::EmptyVoicing)
    );
    let dup = GuitarVoicing::new(vec![
        GuitarStringNote {
            string_index: 2,
            midi_note: 50,
            velocity_bias: 0,
            muted: false,
        },
        GuitarStringNote {
            string_index: 2,
            midi_note: 55,
            velocity_bias: 0,
            muted: false,
        },
    ]);
    assert_eq!(
        dup,
        Err(StrumVoicingError::DuplicateStringIndex { string_index: 2 })
    );
    let bad_note = GuitarVoicing::new(vec![GuitarStringNote {
        string_index: 0,
        midi_note: 128,
        velocity_bias: 0,
        muted: false,
    }]);
    assert_eq!(
        bad_note,
        Err(StrumVoicingError::NoteOutOfRange { midi_note: 128 })
    );
}

#[test]
fn ordered_indices_cover_all_directions() -> Result<(), StrumVoicingError> {
    let voicing = sample_em_voicing()?;
    assert_eq!(voicing.pitch_span_semitones(), 24);
    assert_eq!(
        voicing.ordered_indices(StrumDirection::Down),
        vec![0, 1, 2, 3, 4, 5]
    );
    assert_eq!(
        voicing.ordered_indices(StrumDirection::Up),
        vec![5, 4, 3, 2, 1, 0]
    );
    assert_eq!(
        voicing.ordered_indices(StrumDirection::CenterOut),
        vec![3, 2, 4, 1, 5, 0]
    );
    assert_eq!(
        voicing.ordered_indices(StrumDirection::EdgesIn),
        vec![0, 5, 1, 4, 2, 3]
    );
    Ok(())
}

#[test]
fn strum_delay_curves_are_monotonic() -> Result<(), StrumVoicingError> {
    let mut timing = default_timing();
    let curves = [
        StrumCurveShape::Linear,
        StrumCurveShape::Accelerating,
        StrumCurveShape::Decelerating,
        StrumCurveShape::SCurve,
    ];
    for curve in curves {
        timing.curve = curve;
        let mut prev = 0_u64;
        for idx in 0..6 {
            let d = compute_strum_delay_ticks(idx, 6, &timing)?;
            assert!(d >= prev);
            prev = d;
        }
        assert_eq!(compute_strum_delay_ticks(0, 6, &timing)?, 0);
        assert_eq!(compute_strum_delay_ticks(5, 6, &timing)?, 120);
    }
    timing.curve = StrumCurveShape::Accelerating;
    let mid_accel = compute_strum_delay_ticks(2, 6, &timing)?;
    timing.curve = StrumCurveShape::Decelerating;
    let mid_decel = compute_strum_delay_ticks(2, 6, &timing)?;
    assert!(mid_accel < mid_decel);
    Ok(())
}

#[test]
fn alternate_picking_velocity_decay_ordering() -> Result<(), StrumVoicingError> {
    let picking = default_picking();
    let down = compute_picked_velocity(PickStroke::Down, 0, 0, false, &picking)?;
    let up = compute_picked_velocity(PickStroke::Up, 0, 0, false, &picking)?;
    let thumb = compute_picked_velocity(PickStroke::Thumb, 0, 0, false, &picking)?;
    let ghost = compute_picked_velocity(PickStroke::Ghost, 0, 0, false, &picking)?;
    let mute = compute_picked_velocity(PickStroke::PalmMute, 0, 0, false, &picking)?;
    let accent = compute_picked_velocity(PickStroke::Down, 0, 0, true, &picking)?;
    assert!(accent > down);
    assert!(down > thumb);
    assert!(thumb > up);
    assert!(up > mute);
    assert!(mute > ghost);
    let step0 = compute_picked_velocity(PickStroke::Down, 0, 0, false, &picking)?;
    let step3 = compute_picked_velocity(PickStroke::Down, 3, 0, false, &picking)?;
    assert!(step0 > step3);
    Ok(())
}

#[test]
fn render_strum_chord_is_deterministic_with_humanize() -> Result<(), StrumVoicingError> {
    let voicing = sample_em_voicing()?;
    let mut timing = default_timing();
    timing.humanize_ticks_max = 8;
    timing.humanize_velocity_max = 6;
    timing.deterministic_seed = 0x1234_5678_9ABC_DEF0;
    let picking = default_picking();
    let run_a = render_strum_chord(
        &voicing,
        960,
        480,
        PickStroke::Down,
        true,
        &timing,
        &picking,
    )?;
    let run_b = render_strum_chord(
        &voicing,
        960,
        480,
        PickStroke::Down,
        true,
        &timing,
        &picking,
    )?;
    assert_eq!(run_a, run_b);
    assert_eq!(run_a.len(), 6);
    Ok(())
}

#[test]
fn render_alternate_pick_pattern_and_summary() -> Result<(), StrumVoicingError> {
    let voicing = sample_em_voicing()?;
    let timing = default_timing();
    let picking = default_picking();
    let pattern = [
        StrumPatternStep {
            offset_ticks: 0,
            duration_ticks: 480,
            stroke: PickStroke::Down,
            accented: true,
            spread_override_ticks: Some(90),
        },
        StrumPatternStep {
            offset_ticks: 480,
            duration_ticks: 240,
            stroke: PickStroke::Up,
            accented: false,
            spread_override_ticks: Some(60),
        },
        StrumPatternStep {
            offset_ticks: 720,
            duration_ticks: 240,
            stroke: PickStroke::Ghost,
            accented: false,
            spread_override_ticks: None,
        },
    ];
    let events = render_alternate_pick_pattern(&voicing, 0, &pattern, &timing, &picking)?;
    assert_eq!(events.len(), 18);
    assert_eq!(events[0].string_index, 0);
    assert_eq!(events[6].string_index, 5);
    let summary = summarize_strum_events(&events);
    assert_eq!(summary.event_count, 18);
    assert_eq!(summary.min_delay_ticks, 0);
    assert_eq!(summary.max_delay_ticks, 120);
    assert_eq!(summary.total_spread_ticks, 120);
    assert_eq!(summary.muted_count, 0);
    assert!(summary.max_velocity > summary.min_velocity);
    assert!(summary.avg_velocity_milli > 0);
    Ok(())
}

#[test]
fn chinese_error_messages_and_empty_summary() {
    let err = StrumVoicingError::EmptyVoicing;
    assert_eq!(format!("{err}"), "和弦指法音符列表不能为空");
    let err2 = StrumVoicingError::SpreadOutOfRange {
        spread_ticks: 1200,
        max_ticks: 960,
    };
    assert!(format!("{err2}").contains("扫弦展宽"));
    let empty = summarize_strum_events(&[]);
    assert_eq!(empty.event_count, 0);
    assert_eq!(empty.avg_velocity_milli, 0);
}
