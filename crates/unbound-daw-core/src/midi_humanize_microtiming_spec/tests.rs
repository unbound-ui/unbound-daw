use super::{
    BeatAccentTier, BeatVelocityWeights, HumanizeMicrotimingConfig, HumanizeMicrotimingError,
    JitterDistribution, MidiNoteEvent, classify_beat_tier, humanize_notes_microtiming,
};

fn sample_notes() -> Vec<MidiNoteEvent> {
    vec![
        MidiNoteEvent {
            note_id: 1,
            channel: 0,
            pitch: 60,
            start_tick: 0,
            duration_ticks: 900,
            velocity: 96,
        },
        MidiNoteEvent {
            note_id: 2,
            channel: 0,
            pitch: 60,
            start_tick: 480,
            duration_ticks: 480,
            velocity: 96,
        },
        MidiNoteEvent {
            note_id: 3,
            channel: 0,
            pitch: 60,
            start_tick: 960,
            duration_ticks: 480,
            velocity: 96,
        },
        MidiNoteEvent {
            note_id: 4,
            channel: 0,
            pitch: 64,
            start_tick: 1_920,
            duration_ticks: 480,
            velocity: 96,
        },
    ]
}

#[test]
fn deterministic_output_and_seed_sensitivity() -> Result<(), String> {
    let notes = sample_notes();
    let cfg_a = HumanizeMicrotimingConfig {
        seed: 42,
        ..HumanizeMicrotimingConfig::default()
    };
    let cfg_b = HumanizeMicrotimingConfig {
        seed: 42,
        ..HumanizeMicrotimingConfig::default()
    };
    let cfg_c = HumanizeMicrotimingConfig {
        seed: 43,
        ..HumanizeMicrotimingConfig::default()
    };

    let rep_a = humanize_notes_microtiming(&notes, &cfg_a).map_err(|e| e.to_string())?;
    let rep_b = humanize_notes_microtiming(&notes, &cfg_b).map_err(|e| e.to_string())?;
    let rep_c = humanize_notes_microtiming(&notes, &cfg_c).map_err(|e| e.to_string())?;

    assert_eq!(rep_a, rep_b);
    assert_ne!(rep_a.digest_fnv1a64, rep_c.digest_fnv1a64);
    Ok(())
}

#[test]
fn offset_window_bounds_and_tick_floor_clamping() -> Result<(), String> {
    let notes = vec![
        MidiNoteEvent {
            note_id: 10,
            channel: 0,
            pitch: 36,
            start_tick: 0,
            duration_ticks: 240,
            velocity: 100,
        },
        MidiNoteEvent {
            note_id: 11,
            channel: 0,
            pitch: 38,
            start_tick: 960,
            duration_ticks: 240,
            velocity: 100,
        },
        MidiNoteEvent {
            note_id: 12,
            channel: 0,
            pitch: 42,
            start_tick: 1_440,
            duration_ticks: 240,
            velocity: 100,
        },
    ];
    let cfg = HumanizeMicrotimingConfig {
        seed: 777,
        max_early_ticks: 15,
        max_late_ticks: 20,
        swing_bps: 6_200,
        distribution: JitterDistribution::Uniform,
        ..HumanizeMicrotimingConfig::default()
    };
    let rep = humanize_notes_microtiming(&notes, &cfg).map_err(|e| e.to_string())?;
    for rec in &rep.notes {
        assert!(rec.applied_offset_ticks >= -cfg.max_early_ticks);
        assert!(rec.applied_offset_ticks <= cfg.max_late_ticks);
        assert_eq!(
            rec.start_tick as i64 - rec.original_start_tick as i64,
            rec.applied_offset_ticks
        );
    }
    Ok(())
}

#[test]
fn strong_weak_beat_velocity_weighting_and_clamping() -> Result<(), String> {
    assert_eq!(classify_beat_tier(0, 960, 4), BeatAccentTier::Downbeat);
    assert_eq!(classify_beat_tier(960, 960, 4), BeatAccentTier::WeakBeat);
    assert_eq!(
        classify_beat_tier(1_920, 960, 4),
        BeatAccentTier::StrongBeat
    );
    assert_eq!(classify_beat_tier(480, 960, 4), BeatAccentTier::Offbeat);

    let notes = vec![
        MidiNoteEvent {
            note_id: 21,
            channel: 0,
            pitch: 60,
            start_tick: 0,
            duration_ticks: 200,
            velocity: 100,
        },
        MidiNoteEvent {
            note_id: 22,
            channel: 0,
            pitch: 60,
            start_tick: 1_920,
            duration_ticks: 200,
            velocity: 100,
        },
        MidiNoteEvent {
            note_id: 23,
            channel: 0,
            pitch: 60,
            start_tick: 960,
            duration_ticks: 200,
            velocity: 100,
        },
        MidiNoteEvent {
            note_id: 24,
            channel: 0,
            pitch: 60,
            start_tick: 480,
            duration_ticks: 200,
            velocity: 100,
        },
        MidiNoteEvent {
            note_id: 25,
            channel: 0,
            pitch: 60,
            start_tick: 3_840,
            duration_ticks: 200,
            velocity: 127,
        },
    ];
    let cfg = HumanizeMicrotimingConfig {
        max_early_ticks: 0,
        max_late_ticks: 0,
        max_velocity_jitter: 0,
        velocity_weights: BeatVelocityWeights {
            downbeat_bps: 12_000,
            strong_beat_bps: 10_500,
            weak_beat_bps: 9_000,
            offbeat_bps: 7_500,
        },
        ..HumanizeMicrotimingConfig::default()
    };
    let rep = humanize_notes_microtiming(&notes, &cfg).map_err(|e| e.to_string())?;
    let v_down = rep
        .notes
        .iter()
        .find(|n| n.note_id == 21)
        .map(|n| n.velocity)
        .ok_or_else(|| "缺少音符 21".to_string())?;
    let v_off = rep
        .notes
        .iter()
        .find(|n| n.note_id == 24)
        .map(|n| n.velocity)
        .ok_or_else(|| "缺少音符 24".to_string())?;
    let v_strong = rep
        .notes
        .iter()
        .find(|n| n.note_id == 22)
        .map(|n| n.velocity)
        .ok_or_else(|| "缺少音符 22".to_string())?;
    let v_weak = rep
        .notes
        .iter()
        .find(|n| n.note_id == 23)
        .map(|n| n.velocity)
        .ok_or_else(|| "缺少音符 23".to_string())?;
    let v_clamp = rep
        .notes
        .iter()
        .find(|n| n.note_id == 25)
        .map(|n| n.velocity)
        .ok_or_else(|| "缺少音符 25".to_string())?;
    assert_eq!(v_down, 120);
    assert_eq!(v_strong, 105);
    assert_eq!(v_weak, 90);
    assert_eq!(v_off, 75);
    assert_eq!(v_clamp, 127);
    assert_eq!(rep.velocity_clamped_count, 1);
    assert!(v_down > v_strong && v_strong > v_weak && v_weak > v_off);
    Ok(())
}

#[test]
fn same_pitch_overlap_trimming_enforces_gap_and_ignores_other_pitch() -> Result<(), String> {
    let notes = vec![
        MidiNoteEvent {
            note_id: 31,
            channel: 0,
            pitch: 60,
            start_tick: 0,
            duration_ticks: 600,
            velocity: 90,
        },
        MidiNoteEvent {
            note_id: 32,
            channel: 0,
            pitch: 60,
            start_tick: 480,
            duration_ticks: 600,
            velocity: 90,
        },
        MidiNoteEvent {
            note_id: 33,
            channel: 0,
            pitch: 62,
            start_tick: 120,
            duration_ticks: 900,
            velocity: 90,
        },
    ];
    let cfg = HumanizeMicrotimingConfig {
        max_early_ticks: 0,
        max_late_ticks: 0,
        max_velocity_jitter: 0,
        min_gap_ticks: 10,
        min_duration_ticks: 20,
        ..HumanizeMicrotimingConfig::default()
    };
    let rep = humanize_notes_microtiming(&notes, &cfg).map_err(|e| e.to_string())?;
    let n31 = rep
        .notes
        .iter()
        .find(|n| n.note_id == 31)
        .ok_or_else(|| "缺少音符 31".to_string())?;
    let n33 = rep
        .notes
        .iter()
        .find(|n| n.note_id == 33)
        .ok_or_else(|| "缺少音符 33".to_string())?;
    assert!(n31.overlap_trimmed);
    assert_eq!(n31.duration_ticks, 470);
    assert!(!n33.overlap_trimmed);
    assert_eq!(n33.duration_ticks, 900);
    assert_eq!(rep.overlap_trimmed_count, 1);
    assert_eq!(rep.unresolved_collision_count, 0);
    Ok(())
}

#[test]
fn validation_errors_return_simplified_chinese_messages() {
    let notes = sample_notes();
    let bad_ppq = HumanizeMicrotimingConfig {
        ppq: 0,
        ..HumanizeMicrotimingConfig::default()
    };
    assert!(matches!(
        humanize_notes_microtiming(&notes, &bad_ppq),
        Err(HumanizeMicrotimingError::InvalidPpq { ppq: 0 })
    ));

    let bad_window = HumanizeMicrotimingConfig {
        max_early_ticks: -1,
        ..HumanizeMicrotimingConfig::default()
    };
    assert!(matches!(
        humanize_notes_microtiming(&notes, &bad_window),
        Err(HumanizeMicrotimingError::InvalidEarlyLateWindow { .. })
    ));

    let bad_swing = HumanizeMicrotimingConfig {
        swing_bps: 4_000,
        ..HumanizeMicrotimingConfig::default()
    };
    assert!(matches!(
        humanize_notes_microtiming(&notes, &bad_swing),
        Err(HumanizeMicrotimingError::InvalidSwingRatio { .. })
    ));

    let dup_notes = vec![notes[0], notes[0]];
    let err_opt =
        humanize_notes_microtiming(&dup_notes, &HumanizeMicrotimingConfig::default()).err();
    assert!(matches!(
        err_opt,
        Some(HumanizeMicrotimingError::DuplicateNoteId { note_id: 1 })
    ));
    if let Some(err) = err_opt {
        assert!(err.to_string().contains("重复音符编号"));
    }
}
