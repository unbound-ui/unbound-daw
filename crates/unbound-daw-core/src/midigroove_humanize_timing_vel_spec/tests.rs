use super::{
    DeterministicPrng, DistributionKind, HumanizeConfig, HumanizeError, MidiNoteEvent,
    OverlapPolicy, compute_timing_offset, compute_velocity_delta, humanize_notes,
    is_protected_downbeat, verify_no_same_pitch_overlap,
};

fn sample_notes() -> Vec<MidiNoteEvent> {
    vec![
        MidiNoteEvent {
            id: 1,
            channel: 0,
            pitch: 60,
            start_tick: 0,
            duration_ticks: 480,
            velocity: 100,
        },
        MidiNoteEvent {
            id: 2,
            channel: 0,
            pitch: 60,
            start_tick: 480,
            duration_ticks: 480,
            velocity: 92,
        },
        MidiNoteEvent {
            id: 3,
            channel: 0,
            pitch: 64,
            start_tick: 960,
            duration_ticks: 480,
            velocity: 88,
        },
        MidiNoteEvent {
            id: 4,
            channel: 1,
            pitch: 60,
            start_tick: 240,
            duration_ticks: 480,
            velocity: 105,
        },
    ]
}

#[test]
fn deterministic_output_is_identical_for_same_seed_and_order_independent() {
    let config = HumanizeConfig::default_with_seed(42, 480);
    let forward = sample_notes();
    let mut reversed = sample_notes();
    reversed.reverse();

    let report_a = humanize_notes(&forward, &config);
    let report_b = humanize_notes(&reversed, &config);
    assert_eq!(report_a, report_b);

    let report_diff = humanize_notes(&forward, &HumanizeConfig::default_with_seed(99, 480));
    assert_ne!(report_a, report_diff);
}

#[test]
fn downbeat_protection_keeps_bar_starts_aligned() {
    let mut config = HumanizeConfig::default_with_seed(7, 480);
    config.preserve_downbeat = true;
    config.quantize_guard_grid_ticks = 1920;

    assert!(is_protected_downbeat(0, &config));
    assert!(is_protected_downbeat(1920, &config));
    assert!(!is_protected_downbeat(480, &config));

    let mut prng = DeterministicPrng::new(7);
    let (offset, protected) = compute_timing_offset(&mut prng, &config, 0);
    assert_eq!(offset, 0);
    assert!(protected);
}

#[test]
fn overlap_guard_trim_previous_eliminates_same_pitch_collision() {
    let mut config = HumanizeConfig::default_with_seed(12345, 480);
    config.max_timing_offset_ticks = 20;
    config.min_overlap_gap_ticks = 10;
    config.overlap_policy = OverlapPolicy::TrimPrevious;
    config.preserve_downbeat = false;

    let overlapping = vec![
        MidiNoteEvent {
            id: 1,
            channel: 0,
            pitch: 60,
            start_tick: 100,
            duration_ticks: 480,
            velocity: 100,
        },
        MidiNoteEvent {
            id: 2,
            channel: 0,
            pitch: 60,
            start_tick: 500,
            duration_ticks: 300,
            velocity: 92,
        },
    ];

    let report = match humanize_notes(&overlapping, &config) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    let pure_notes: Vec<MidiNoteEvent> =
        report.notes.iter().map(|item| item.note.clone()).collect();
    let violations = verify_no_same_pitch_overlap(&pure_notes, config.min_overlap_gap_ticks);
    assert!(violations.is_empty());
    assert_eq!(report.stats.overlap_adjusted_count, 1);
    assert!(report.adjustments[0].trimmed_ticks > 0);
}

#[test]
fn overlap_guard_delay_next_preserves_previous_duration() {
    let mut config = HumanizeConfig::default_with_seed(2026, 480);
    config.max_timing_offset_ticks = 0;
    config.velocity_jitter = 0;
    config.min_overlap_gap_ticks = 12;
    config.overlap_policy = OverlapPolicy::DelayNext;
    config.preserve_downbeat = false;

    let notes = vec![
        MidiNoteEvent {
            id: 10,
            channel: 0,
            pitch: 60,
            start_tick: 100,
            duration_ticks: 400,
            velocity: 90,
        },
        MidiNoteEvent {
            id: 11,
            channel: 0,
            pitch: 60,
            start_tick: 450,
            duration_ticks: 200,
            velocity: 90,
        },
    ];

    let report = match humanize_notes(&notes, &config) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    assert_eq!(report.notes[0].note.duration_ticks, 400);
    assert_eq!(report.notes[1].note.start_tick, 512);
    assert_eq!(report.adjustments.len(), 1);
    assert_eq!(report.adjustments[0].delayed_ticks, 62);
}

#[test]
fn overlap_guard_preserve_shortest_trims_then_delays_remainder() {
    let mut config = HumanizeConfig::default_with_seed(5, 480);
    config.max_timing_offset_ticks = 0;
    config.velocity_jitter = 0;
    config.min_overlap_gap_ticks = 10;
    config.min_note_duration_ticks = 50;
    config.overlap_policy = OverlapPolicy::PreserveShortest;
    config.preserve_downbeat = false;

    let notes = vec![
        MidiNoteEvent {
            id: 21,
            channel: 0,
            pitch: 62,
            start_tick: 100,
            duration_ticks: 80,
            velocity: 100,
        },
        MidiNoteEvent {
            id: 22,
            channel: 0,
            pitch: 62,
            start_tick: 120,
            duration_ticks: 100,
            velocity: 100,
        },
    ];

    let report = match humanize_notes(&notes, &config) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    assert_eq!(report.notes[0].note.duration_ticks, 50);
    assert_eq!(report.notes[1].note.start_tick, 160);
    assert_eq!(report.adjustments[0].trimmed_ticks, 30);
    assert_eq!(report.adjustments[0].delayed_ticks, 40);
}

#[test]
fn distribution_samples_stay_within_unit_bounds() {
    let mut prng = DeterministicPrng::new(0);
    for kind in [
        DistributionKind::Uniform,
        DistributionKind::Triangular,
        DistributionKind::GaussianApprox,
    ] {
        for _ in 0..256 {
            let value = prng.sample_distribution_bps(kind);
            assert!(value >= -10_000 && value <= 10_000);
        }
    }
}

#[test]
fn velocity_delta_respects_bounds_and_jitter_limit() {
    let mut config = HumanizeConfig::default_with_seed(88, 480);
    config.velocity_distribution = DistributionKind::Uniform;
    config.velocity_jitter = 20;
    config.min_velocity = 10;
    config.max_velocity = 115;

    let mut prng = DeterministicPrng::new(88);
    for _ in 0..200 {
        let (final_vel, delta) = compute_velocity_delta(&mut prng, &config, 110);
        assert!(final_vel >= config.min_velocity && final_vel <= config.max_velocity);
        assert!(delta >= -20 && delta <= 20);
    }
}

#[test]
fn validation_rejects_invalid_config_and_notes_with_chinese_messages() {
    let mut bad_cfg = HumanizeConfig::default_with_seed(1, 0);
    let err = bad_cfg.validate();
    assert_eq!(err, Err(HumanizeError::InvalidPpq { ppq: 0 }));
    if let Err(detail) = err {
        assert!(detail.to_string().contains("每四分音符刻度数"));
    }

    bad_cfg = HumanizeConfig::default_with_seed(1, 480);
    bad_cfg.min_velocity = 100;
    bad_cfg.max_velocity = 80;
    let err_vel = bad_cfg.validate();
    assert!(matches!(
        err_vel,
        Err(HumanizeError::InvalidVelocityRange { .. })
    ));

    let dup_notes = vec![
        MidiNoteEvent {
            id: 5,
            channel: 0,
            pitch: 60,
            start_tick: 0,
            duration_ticks: 120,
            velocity: 80,
        },
        MidiNoteEvent {
            id: 5,
            channel: 0,
            pitch: 62,
            start_tick: 120,
            duration_ticks: 120,
            velocity: 80,
        },
    ];
    let ok_cfg = HumanizeConfig::default_with_seed(1, 480);
    let dup_err = humanize_notes(&dup_notes, &ok_cfg);
    assert_eq!(dup_err, Err(HumanizeError::DuplicateNoteId { note_id: 5 }));
    if let Err(detail) = dup_err {
        assert!(detail.to_string().contains("重复编号"));
    }
}

#[test]
fn empty_input_returns_empty_report_and_zero_stats() {
    let config = HumanizeConfig::default_with_seed(303, 480);
    let report = match humanize_notes(&[], &config) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(report.notes.is_empty());
    assert!(report.adjustments.is_empty());
    assert_eq!(report.stats.note_count, 0);
    assert_eq!(report.stats.overlap_adjusted_count, 0);
}
