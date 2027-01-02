use super::*;

fn sample_notes(count: usize) -> Vec<RawNoteEvent> {
    let mut notes = Vec::with_capacity(count);
    let mut i = 0_usize;
    while i < count {
        notes.push(RawNoteEvent {
            note_id: (i as u64) + 1,
            step_index: (i % 16) as u32,
            note_on_tick: 960 + (i as u64) * 240,
            duration_ticks: 220,
            velocity: 96,
            pitch: 60 + ((i % 12) as u8),
        });
        i += 1;
    }
    notes
}

#[test]
fn default_spec_is_valid() {
    let spec = HumanizeSeedSpec::default();
    assert_eq!(spec.validate(), Ok(()));
}

#[test]
fn deterministic_same_seed_bitwise_equal() {
    let spec = HumanizeSeedSpec::default();
    let notes = sample_notes(64);
    let r1 = evaluate_humanize_batch(&spec, &notes);
    let r2 = evaluate_humanize_batch(&spec, &notes);
    assert!(r1.is_ok());
    assert_eq!(r1, r2);
}

#[test]
fn different_seed_produces_different_offsets() {
    let spec_a = HumanizeSeedSpec::default();
    let mut spec_b = spec_a.clone();
    spec_b.seed = spec_a.seed.wrapping_add(1);
    let notes = sample_notes(32);
    let Ok(ra) = evaluate_humanize_batch(&spec_a, &notes) else {
        assert!(false);
        return;
    };
    let Ok(rb) = evaluate_humanize_batch(&spec_b, &notes) else {
        assert!(false);
        return;
    };
    let mut diff_count = 0_usize;
    for (a, b) in ra.notes.iter().zip(rb.notes.iter()) {
        if a.timing_offset_ticks != b.timing_offset_ticks || a.velocity_offset != b.velocity_offset
        {
            diff_count += 1;
        }
    }
    assert!(diff_count > 0);
}

#[test]
fn bounds_verification_passes_for_both_distributions() {
    let notes = sample_notes(512);
    for mode in [
        HumanizeDistributionMode::TruncatedGaussian,
        HumanizeDistributionMode::IrwinHallApprox,
    ] {
        let mut spec = HumanizeSeedSpec::default();
        spec.distribution = mode;
        spec.timing_sigma_ticks = 14.0;
        spec.timing_bound_ticks = 20;
        spec.velocity_sigma = 10.0;
        spec.velocity_bound = 15;
        let Ok(report) = evaluate_humanize_batch(&spec, &notes) else {
            assert!(false);
            return;
        };
        assert_eq!(verify_batch_bounds(&spec, &report), Ok(()));
        assert!(report.stats.std_timing_offset_ticks > 1.0);
        assert!(report.stats.std_velocity_offset > 1.0);
        assert!(report.stats.mean_timing_offset_ticks.abs() < 6.0);
    }
}

#[test]
fn velocity_min_max_range_enforced() {
    let mut spec = HumanizeSeedSpec::default();
    spec.velocity_sigma = 25.0;
    spec.velocity_bound = 35;
    spec.velocity_min = 40;
    spec.velocity_max = 110;
    let notes = vec![
        RawNoteEvent {
            note_id: 1,
            step_index: 0,
            note_on_tick: 960,
            duration_ticks: 240,
            velocity: 42,
            pitch: 60,
        },
        RawNoteEvent {
            note_id: 2,
            step_index: 1,
            note_on_tick: 1200,
            duration_ticks: 240,
            velocity: 108,
            pitch: 64,
        },
    ];
    let Ok(report) = evaluate_humanize_batch(&spec, &notes) else {
        assert!(false);
        return;
    };
    assert_eq!(verify_batch_bounds(&spec, &report), Ok(()));
    for ev in &report.notes {
        assert!(ev.humanized_velocity >= 40 && ev.humanized_velocity <= 110);
    }
}

#[test]
fn timing_underflow_policies_behave_correctly() {
    let mut spec = HumanizeSeedSpec::default();
    spec.timing_sigma_ticks = 0.0;
    spec.timing_bias_ticks = -40;
    spec.timing_bound_ticks = 60;
    spec.timing_clamp_policy = TimingClampPolicy::ClampZero;
    let note = RawNoteEvent {
        note_id: 7,
        step_index: 0,
        note_on_tick: 10,
        duration_ticks: 120,
        velocity: 80,
        pitch: 60,
    };
    let Ok((ev_clamp, _, _, clamped, _)) = evaluate_single_note(&spec, &note, 0.0, 0.0) else {
        assert!(false);
        return;
    };
    assert_eq!(ev_clamp.humanized_tick, 0);
    assert_eq!(ev_clamp.timing_offset_ticks, -10);
    assert!(clamped);

    spec.timing_clamp_policy = TimingClampPolicy::ReflectAtZero;
    let Ok((ev_reflect, _, _, _, _)) = evaluate_single_note(&spec, &note, 0.0, 0.0) else {
        assert!(false);
        return;
    };
    assert_eq!(ev_reflect.humanized_tick, 30);

    spec.timing_clamp_policy = TimingClampPolicy::RejectUnderflow;
    assert!(matches!(
        evaluate_single_note(&spec, &note, 0.0, 0.0),
        Err(HumanizeSpecError::TickUnderflow { note_id: 7, .. })
    ));
}

#[test]
fn ppq_scaling_round_trip_exact() {
    let scaled_960 = scale_offset_between_ppq(12, 480, 960);
    assert_eq!(scaled_960, Ok(24));
    let scaled_back = scale_offset_between_ppq(-24, 960, 480);
    assert_eq!(scaled_back, Ok(-12));
    assert!(matches!(
        scale_offset_between_ppq(10, 0, 960),
        Err(HumanizeSpecError::InvalidPpq { actual: 0 })
    ));
}

#[test]
fn rejects_duplicate_note_id_and_empty_batch() {
    let spec = HumanizeSeedSpec::default();
    assert_eq!(
        evaluate_humanize_batch(&spec, &[]),
        Err(HumanizeSpecError::EmptyNotes)
    );
    let dup = vec![
        RawNoteEvent {
            note_id: 99,
            step_index: 0,
            note_on_tick: 480,
            duration_ticks: 120,
            velocity: 80,
            pitch: 60,
        },
        RawNoteEvent {
            note_id: 99,
            step_index: 1,
            note_on_tick: 720,
            duration_ticks: 120,
            velocity: 84,
            pitch: 62,
        },
    ];
    assert_eq!(
        evaluate_humanize_batch(&spec, &dup),
        Err(HumanizeSpecError::DuplicateNoteId { note_id: 99 })
    );
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errs = [
        HumanizeSpecError::InvalidPpq { actual: 0 },
        HumanizeSpecError::TimingBoundOutOfRange {
            bound_ticks: 200,
            limit_ticks: 120,
        },
        HumanizeSpecError::VelocityBoundOutOfRange {
            bound_velocity: 80,
            limit_velocity: 40,
        },
        HumanizeSpecError::DuplicateNoteId { note_id: 3 },
        HumanizeSpecError::EmptyNotes,
    ];
    for err in errs {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
    }
}

#[test]
fn validation_rejects_out_of_range_parameters() {
    let mut spec = HumanizeSeedSpec::default();
    spec.timing_sigma_ticks = f64::NAN;
    assert!(matches!(
        spec.validate(),
        Err(HumanizeSpecError::TimingSigmaOutOfRange { .. })
    ));

    spec = HumanizeSeedSpec::default();
    spec.drift_decay = 0.99;
    assert!(matches!(
        spec.validate(),
        Err(HumanizeSpecError::InvalidDriftDecay { .. })
    ));

    spec = HumanizeSeedSpec::default();
    spec.velocity_min = 100;
    spec.velocity_max = 50;
    assert!(matches!(
        spec.validate(),
        Err(HumanizeSpecError::InvalidVelocityRange { .. })
    ));

    spec = HumanizeSeedSpec::default();
    spec.channel_tag = 16;
    assert!(matches!(
        spec.validate(),
        Err(HumanizeSpecError::InvalidChannelTag { channel_tag: 16 })
    ));
}
