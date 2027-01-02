use super::{
    BarHeadProtectionPolicy, DeterministicRng, HumanizeConfig, HumanizeError, MidiNoteEvent,
    apply_humanize, is_in_bar_head_window, preview_note_delta, replay_matches, revert_humanize,
    revert_single_note,
};

fn sample_notes() -> Vec<MidiNoteEvent> {
    vec![
        MidiNoteEvent {
            note_id: 1,
            channel: 0,
            pitch: 60,
            start_tick: 0,
            duration_ticks: 480,
            velocity: 100,
        },
        MidiNoteEvent {
            note_id: 2,
            channel: 0,
            pitch: 64,
            start_tick: 480,
            duration_ticks: 480,
            velocity: 92,
        },
        MidiNoteEvent {
            note_id: 3,
            channel: 1,
            pitch: 67,
            start_tick: 960,
            duration_ticks: 240,
            velocity: 125,
        },
        MidiNoteEvent {
            note_id: 4,
            channel: 1,
            pitch: 72,
            start_tick: 1440,
            duration_ticks: 360,
            velocity: 2,
        },
        MidiNoteEvent {
            note_id: 5,
            channel: 0,
            pitch: 62,
            start_tick: 1920,
            duration_ticks: 480,
            velocity: 108,
        },
    ]
}

#[test]
fn deterministic_rng_reproduces_identical_sequence() {
    let mut a = DeterministicRng::from_seed(0xCAFE_BABE_1234_5678);
    let mut b = DeterministicRng::from_seed(0xCAFE_BABE_1234_5678);
    for _ in 0..64 {
        assert_eq!(a.next_u64(), b.next_u64());
    }
    assert_eq!(a.state(), b.state());
}

#[test]
fn approx_gaussian_is_centered_and_bounded() {
    let mut rng = DeterministicRng::from_seed(42);
    let samples = 4000_usize;
    let mut sum = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    for _ in 0..samples {
        let x = rng.next_approx_gaussian();
        assert!((-6.0..=6.0).contains(&x));
        sum += x;
        sum_sq += x * x;
    }
    let mean = sum / (samples as f64);
    let variance = (sum_sq / (samples as f64)) - mean * mean;
    assert!(mean.abs() < 0.08);
    assert!((0.85..=1.15).contains(&variance));
}

#[test]
fn different_seeds_produce_distinct_humanized_output() {
    let notes = sample_notes();
    let cfg_a = HumanizeConfig::expressive_groove(1001);
    let cfg_b = HumanizeConfig::expressive_groove(2002);
    let res_a = apply_humanize(&notes, &cfg_a);
    let res_b = apply_humanize(&notes, &cfg_b);
    assert!(res_a.is_ok());
    assert!(res_b.is_ok());
    if let (Ok(a), Ok(b)) = (res_a, res_b) {
        assert_ne!(a.notes, b.notes);
        assert!(replay_matches(&notes, &cfg_a, &a).is_ok_and(|ok| ok));
    }
}

#[test]
fn strict_bar_head_protection_locks_downbeat_timing() {
    let notes = sample_notes();
    let mut cfg = HumanizeConfig::expressive_groove(77);
    cfg.bar_head_policy = BarHeadProtectionPolicy::strict();
    let res = apply_humanize(&notes, &cfg);
    assert!(res.is_ok());
    if let Ok(result) = res {
        assert_eq!(result.notes[0].start_tick, 0);
        assert_eq!(result.notes[4].start_tick, 1920);
        if let Some(d1) = result.snapshot.deltas.get(&1) {
            assert!(d1.bar_head_protected);
            assert_eq!(d1.timing_offset_ticks, 0);
        } else {
            assert!(result.snapshot.deltas.contains_key(&1));
        }
        if let Some(d5) = result.snapshot.deltas.get(&5) {
            assert!(d5.bar_head_protected);
            assert_eq!(d5.timing_offset_ticks, 0);
        } else {
            assert!(result.snapshot.deltas.contains_key(&5));
        }
    }
}

#[test]
fn bar_head_window_checks_both_sides_of_boundary() {
    assert!(is_in_bar_head_window(0, 1920, 16));
    assert!(is_in_bar_head_window(16, 1920, 16));
    assert!(is_in_bar_head_window(1904, 1920, 16));
    assert!(is_in_bar_head_window(1920, 1920, 16));
    assert!(!is_in_bar_head_window(17, 1920, 16));
    assert!(!is_in_bar_head_window(960, 1920, 16));
    assert!(!is_in_bar_head_window(0, 0, 16));
}

#[test]
fn gentle_push_downbeat_never_moves_early() {
    let notes = vec![MidiNoteEvent {
        note_id: 99,
        channel: 0,
        pitch: 36,
        start_tick: 1920,
        duration_ticks: 240,
        velocity: 110,
    }];
    for seed in 0..64 {
        let mut cfg = HumanizeConfig::expressive_groove(seed);
        cfg.bar_head_policy = BarHeadProtectionPolicy::gentle_push();
        let delta = preview_note_delta(&notes[0], &cfg);
        assert!(delta.is_ok());
        if let Ok(d) = delta {
            assert!(d.bar_head_protected);
            assert!((0..=4).contains(&d.timing_offset_ticks));
        }
    }
}

#[test]
fn velocity_stays_strictly_clamped_within_midi_bounds() {
    let notes = vec![
        MidiNoteEvent {
            note_id: 10,
            channel: 0,
            pitch: 60,
            start_tick: 480,
            duration_ticks: 240,
            velocity: 1,
        },
        MidiNoteEvent {
            note_id: 11,
            channel: 0,
            pitch: 64,
            start_tick: 960,
            duration_ticks: 240,
            velocity: 127,
        },
    ];
    for seed in 0..80 {
        let cfg = HumanizeConfig::expressive_groove(seed);
        let res = apply_humanize(&notes, &cfg);
        assert!(res.is_ok());
        if let Ok(r) = res {
            for note in &r.notes {
                assert!((cfg.min_velocity..=cfg.max_velocity).contains(&note.velocity));
                assert!((1..=127).contains(&note.velocity));
            }
        }
    }
}

#[test]
fn protected_channels_and_note_ids_remain_untouched() {
    let notes = sample_notes();
    let mut cfg = HumanizeConfig::expressive_groove(31415);
    cfg.protected_note_ids.insert(2);
    cfg.protected_channels.insert(1);
    let res = apply_humanize(&notes, &cfg);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.notes[1], notes[1]);
        assert_eq!(r.notes[2], notes[2]);
        assert_eq!(r.notes[3], notes[3]);
        assert!(r.stats.protected_notes >= 3);
    }
}

#[test]
fn non_destructive_revert_restores_exact_original_notes() {
    let notes = sample_notes();
    let cfg = HumanizeConfig::expressive_groove(8888);
    let res = apply_humanize(&notes, &cfg);
    assert!(res.is_ok());
    if let Ok(r) = res {
        let restored = revert_humanize(&r.notes, &r.snapshot);
        assert_eq!(restored, Ok(notes.clone()));
        let single = revert_single_note(&r.notes[2], &r.snapshot);
        assert_eq!(single, Ok(notes[2]));
    }
}

#[test]
fn note_scoped_seed_keeps_other_notes_invariant_when_reordered() {
    let notes = sample_notes();
    let mut reversed = notes.clone();
    reversed.reverse();
    let cfg = HumanizeConfig::expressive_groove(555);
    let res_fwd = apply_humanize(&notes, &cfg);
    let res_rev = apply_humanize(&reversed, &cfg);
    assert!(res_fwd.is_ok());
    assert!(res_rev.is_ok());
    if let (Ok(fwd), Ok(rev)) = (res_fwd, res_rev) {
        assert_eq!(fwd.snapshot.deltas, rev.snapshot.deltas);
    }
}

#[test]
fn validation_rejects_invalid_configs_and_notes() {
    let mut bad_ppq = HumanizeConfig::gentle_default(1);
    bad_ppq.ppq = 0;
    assert_eq!(bad_ppq.validate(), Err(HumanizeError::InvalidPpq(0)));

    let mut bad_range = HumanizeConfig::gentle_default(1);
    bad_range.min_velocity = 0;
    assert_eq!(
        bad_range.validate(),
        Err(HumanizeError::InvalidVelocityRange {
            min_velocity: 0,
            max_velocity: 127
        })
    );

    let mut bad_strength = HumanizeConfig::gentle_default(1);
    bad_strength.strength = 1.5;
    assert_eq!(
        bad_strength.validate(),
        Err(HumanizeError::InvalidStrength { strength: 1.5 })
    );

    let notes = vec![MidiNoteEvent {
        note_id: 7,
        channel: 0,
        pitch: 60,
        start_tick: 100,
        duration_ticks: 0,
        velocity: 90,
    }];
    let cfg = HumanizeConfig::gentle_default(1);
    assert_eq!(
        apply_humanize(&notes, &cfg),
        Err(HumanizeError::InvalidNoteDuration {
            note_id: 7,
            duration_ticks: 0
        })
    );
}
