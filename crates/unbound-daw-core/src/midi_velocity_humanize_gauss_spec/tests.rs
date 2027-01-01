use super::*;

fn sample_phrase() -> Vec<HumanizeNote> {
    vec![
        HumanizeNote {
            note_id: 1,
            channel: 0,
            pitch: 60,
            start_tick: 0,
            duration_ticks: 460,
            velocity: 92,
        },
        HumanizeNote {
            note_id: 2,
            channel: 0,
            pitch: 64,
            start_tick: 6,
            duration_ticks: 450,
            velocity: 88,
        },
        HumanizeNote {
            note_id: 3,
            channel: 0,
            pitch: 67,
            start_tick: 12,
            duration_ticks: 440,
            velocity: 86,
        },
        HumanizeNote {
            note_id: 4,
            channel: 0,
            pitch: 60,
            start_tick: 480,
            duration_ticks: 460,
            velocity: 90,
        },
        HumanizeNote {
            note_id: 5,
            channel: 0,
            pitch: 60,
            start_tick: 960,
            duration_ticks: 460,
            velocity: 84,
        },
    ]
}

#[test]
fn deterministic_prng_is_bit_reproducible() {
    let mut a = SplitMix64Rng::new(0x1234_5678_9ABC_DEF0);
    let mut b = SplitMix64Rng::new(0x1234_5678_9ABC_DEF0);
    for _ in 0..64 {
        assert_eq!(a.next_u64(), b.next_u64());
    }
    let mut c = SplitMix64Rng::new(0x0FED_CBA9_8765_4321);
    assert_ne!(a.next_u64(), c.next_u64());
}

#[test]
fn approx_gauss_respects_mean_and_clamp() {
    let mut rng = SplitMix64Rng::new(42);
    let sigma_clamp = 2.75;
    let count = 4_000_usize;
    let mut sum = 0.0_f64;
    let mut sq_sum = 0.0_f64;
    for _ in 0..count {
        let z = rng.next_approx_gauss_clamped(sigma_clamp);
        assert!(z.is_finite());
        assert!(z >= -sigma_clamp && z <= sigma_clamp);
        sum += z;
        sq_sum += z * z;
    }
    let mean = sum / (count as f64);
    let variance = sq_sum / (count as f64) - mean * mean;
    assert!(mean.abs() < 0.08);
    assert!(variance > 0.75 && variance < 1.25);
}

#[test]
fn same_seed_produces_identical_humanized_output() -> Result<(), HumanizeGaussError> {
    let notes = sample_phrase();
    let cfg = HumanizeGaussConfig::new(2027)?;
    let first = apply_velocity_humanize_gauss(&notes, &cfg)?;
    let second = apply_velocity_humanize_gauss(&notes, &cfg)?;
    assert_eq!(first, second);
    assert_eq!(first.summary.total_notes, notes.len());
    assert_eq!(first.summary.chord_groups, 3);
    Ok(())
}

#[test]
fn beat_accent_curve_emphasizes_strong_beats() -> Result<(), HumanizeGaussError> {
    let curve = BeatAccentCurve::four_four_16th(default_ppq())?;
    let downbeat = curve.weight_at_tick(0);
    let offbeat_16th = curve.weight_at_tick(240);
    let beat_three = curve.weight_at_tick(1920);
    let next_bar = curve.weight_at_tick(3840);
    assert!(downbeat > offbeat_16th);
    assert!(beat_three > offbeat_16th);
    assert!((downbeat - next_bar).abs() < 1e-12);
    Ok(())
}

#[test]
fn timing_bounds_clip_and_prevent_same_pitch_overlap() -> Result<(), HumanizeGaussError> {
    let notes = vec![
        HumanizeNote {
            note_id: 10,
            channel: 1,
            pitch: 62,
            start_tick: 0,
            duration_ticks: 240,
            velocity: 90,
        },
        HumanizeNote {
            note_id: 11,
            channel: 1,
            pitch: 62,
            start_tick: 245,
            duration_ticks: 240,
            velocity: 90,
        },
    ];
    let mut cfg = HumanizeGaussConfig::new(77)?;
    cfg.distribution.std_dev_ticks = 36.0;
    cfg.timing_bounds = TimingBoundsPolicy {
        clip_start_tick: 0,
        clip_end_tick: Some(500),
        min_duration_ticks: 20,
        prevent_same_pitch_overlap: true,
        min_gap_ticks: 5,
        max_abs_shift_ticks: 80,
    };
    let outcome = apply_velocity_humanize_gauss(&notes, &cfg)?;
    let n0 = outcome.notes[0];
    let n1 = outcome.notes[1];
    assert!(n0.end_tick() <= 500);
    assert!(n1.end_tick() <= 500);
    assert!(n0.end_tick() + 5 <= n1.start_tick);
    assert!(n0.duration_ticks >= 20 && n1.duration_ticks >= 20);
    Ok(())
}

#[test]
fn chord_correlation_one_shares_identical_offsets() -> Result<(), HumanizeGaussError> {
    let notes = vec![
        HumanizeNote {
            note_id: 1,
            channel: 0,
            pitch: 60,
            start_tick: 960,
            duration_ticks: 400,
            velocity: 80,
        },
        HumanizeNote {
            note_id: 2,
            channel: 0,
            pitch: 64,
            start_tick: 960,
            duration_ticks: 400,
            velocity: 80,
        },
        HumanizeNote {
            note_id: 3,
            channel: 0,
            pitch: 67,
            start_tick: 960,
            duration_ticks: 400,
            velocity: 80,
        },
    ];
    let mut cfg = HumanizeGaussConfig::new(999)?;
    cfg.chord_correlation = ChordCorrelationConfig {
        window_ticks: 16,
        timing_correlation: 1.0,
        velocity_correlation: 1.0,
    };
    cfg.distribution.std_dev_ticks = 15.0;
    cfg.distribution.std_dev_velocity = 10.0;
    let outcome = apply_velocity_humanize_gauss(&notes, &cfg)?;
    assert_eq!(outcome.summary.chord_groups, 1);
    assert_eq!(outcome.notes[0].start_tick, outcome.notes[1].start_tick);
    assert_eq!(outcome.notes[1].start_tick, outcome.notes[2].start_tick);
    assert_eq!(outcome.notes[0].velocity, outcome.notes[1].velocity);
    assert_eq!(outcome.notes[1].velocity, outcome.notes[2].velocity);
    Ok(())
}

#[test]
fn session_undo_redo_and_restore_are_lossless() -> Result<(), HumanizeGaussError> {
    let original = sample_phrase();
    let mut session = HumanizeSession::new(original.clone(), 8)?;
    let cfg_a = HumanizeGaussConfig::new(101)?;
    let cfg_b = HumanizeGaussConfig::new(202)?;

    session.apply(&cfg_a)?;
    let after_a = session.current_notes().to_vec();
    assert_eq!(session.undo_depth(), 1);
    assert_eq!(session.redo_depth(), 0);

    session.apply(&cfg_b)?;
    let after_b = session.current_notes().to_vec();
    assert_eq!(session.undo_depth(), 2);

    assert!(session.undo());
    assert_eq!(session.current_notes(), after_a.as_slice());
    assert_eq!(session.redo_depth(), 1);

    assert!(session.undo());
    assert_eq!(session.current_notes(), original.as_slice());
    assert_eq!(session.redo_depth(), 2);
    assert!(!session.undo());

    assert!(session.redo());
    assert_eq!(session.current_notes(), after_a.as_slice());
    assert!(session.redo());
    assert_eq!(session.current_notes(), after_b.as_slice());
    assert!(!session.redo());

    session.restore_original();
    assert_eq!(session.current_notes(), session.original_notes());
    assert_eq!(session.current_notes(), original.as_slice());
    Ok(())
}

#[test]
fn errors_use_simplified_chinese_messages() {
    let err = BeatAccentCurve::custom(0, 4, 4, vec![1.0; 16]);
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("PPQ"));
        assert!(msg.contains("无效"));
    }

    let corr_err = ChordCorrelationConfig {
        window_ticks: 10,
        timing_correlation: 1.5,
        velocity_correlation: 0.5,
    }
    .validate();
    assert!(corr_err.is_err());
    if let Err(e) = corr_err {
        let msg = e.to_string();
        assert!(msg.contains("和弦偏移相关性参数"));
    }
}
