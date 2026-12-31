use super::*;

#[test]
fn test_grid_step_count_and_ppq_normalization() -> Result<(), DrumGrooveError> {
    assert_eq!(GridStepCount::from_usize(16)?, GridStepCount::Steps16);
    assert_eq!(GridStepCount::from_usize(32)?, GridStepCount::Steps32);
    assert_eq!(GridStepCount::Steps16.step_ticks(), 240);
    assert_eq!(GridStepCount::Steps32.step_ticks(), 120);
    assert_eq!(
        GridStepCount::from_usize(12),
        Err(DrumGrooveError::InvalidStepCount { actual: 12 })
    );

    assert_eq!(normalize_tick_to_ppq(480, 480)?, 960);
    assert_eq!(normalize_tick_to_ppq(-240, 480)?, -480);
    assert_eq!(normalize_tick_to_ppq(960, 960)?, 960);
    assert_eq!(
        normalize_tick_to_ppq(100, 0),
        Err(DrumGrooveError::InvalidPpq { ppq: 0 })
    );
    Ok(())
}

#[test]
fn test_sixteenth_swing_offset_calculation() -> Result<(), DrumGrooveError> {
    assert_eq!(
        sixteenth_swing_offset_ticks(0, GridStepCount::Steps16, 620, 10_000)?,
        0
    );
    assert_eq!(
        sixteenth_swing_offset_ticks(1, GridStepCount::Steps16, 500, 10_000)?,
        0
    );
    assert_eq!(
        sixteenth_swing_offset_ticks(1, GridStepCount::Steps16, 600, 10_000)?,
        48
    );
    assert_eq!(
        sixteenth_swing_offset_ticks(1, GridStepCount::Steps16, 600, 5_000)?,
        24
    );
    assert_eq!(
        sixteenth_swing_offset_ticks(2, GridStepCount::Steps32, 600, 10_000)?,
        48
    );
    assert_eq!(
        sixteenth_swing_offset_ticks(3, GridStepCount::Steps32, 600, 10_000)?,
        48
    );
    assert_eq!(
        sixteenth_swing_offset_ticks(4, GridStepCount::Steps32, 600, 10_000)?,
        0
    );
    assert!(matches!(
        sixteenth_swing_offset_ticks(1, GridStepCount::Steps16, 499, 10_000),
        Err(DrumGrooveError::SwingOutOfRange {
            swing_permille: 499
        })
    ));
    assert!(matches!(
        sixteenth_swing_offset_ticks(16, GridStepCount::Steps16, 580, 10_000),
        Err(DrumGrooveError::StepOutOfBounds {
            step_index: 16,
            total_steps: 16
        })
    ));
    Ok(())
}

#[test]
fn test_deterministic_hash_and_repeatability() -> Result<(), DrumGrooveError> {
    let h1 = fnv1a_hash64(b"unbound-daw-drum-groove");
    let h2 = fnv1a_hash64(b"unbound-daw-drum-groove");
    let h3 = fnv1a_hash64(b"unbound-daw-drum-groovf");
    assert_eq!(h1, h2);
    assert_ne!(h1, h3);

    assert_eq!(splitmix64(42), splitmix64(42));
    assert_ne!(splitmix64(42), splitmix64(43));

    let spec = preset_classic_swing_16th(0x2026_1231_0000_0015);
    let (hits_a, summary_a) = resolve_groove_grid(&spec, 2)?;
    let (hits_b, summary_b) = resolve_groove_grid(&spec, 2)?;
    assert_eq!(hits_a, hits_b);
    assert_eq!(summary_a, summary_b);
    assert_eq!(
        spec.fingerprint(),
        preset_classic_swing_16th(0x2026_1231_0000_0015).fingerprint()
    );
    assert_ne!(
        spec.fingerprint(),
        preset_classic_swing_16th(0x2026_1231_0000_0016).fingerprint()
    );
    assert!(summary_a.primary_hits > 0);
    assert!(summary_a.total_hits == hits_a.len());
    Ok(())
}

#[test]
fn test_ghost_note_probability_and_velocity_bounds() -> Result<(), DrumGrooveError> {
    let mut spec = DrumGrooveGridSpec::new("幽灵音测试", GridStepCount::Steps16, 550, 99);
    let mut snare = DrumLaneSpec::new("军鼓", DrumVoice::Snare);
    snare.ghost_probability_bps = 10_000;
    snare.ghost_min_velocity = 24;
    snare.ghost_max_velocity = 36;
    snare.steps = vec![DrumStepCell::primary(4, 100, AccentLevel::Accent)];
    spec.lanes = vec![snare];

    let (hits, summary) = resolve_groove_grid(&spec, 1)?;
    assert_eq!(summary.primary_hits, 1);
    assert_eq!(summary.ghost_hits, 15);
    assert_eq!(summary.total_hits, 16);
    for hit in hits {
        if hit.is_ghost {
            assert!((24..=36).contains(&hit.velocity));
        } else {
            assert_eq!(hit.step_index, 4);
            assert_eq!(hit.velocity, 114);
        }
    }

    let vel = map_ghost_velocity(123456, 20, 40)?;
    assert!((20..=40).contains(&vel));
    assert!(matches!(
        map_ghost_velocity(12, 50, 40),
        Err(DrumGrooveError::InvalidGhostVelocityRange { .. })
    ));
    Ok(())
}

#[test]
fn test_funk_32nd_preset_and_chinese_error_messages() -> Result<(), DrumGrooveError> {
    let spec = preset_funk_ghost_32nd(777);
    let (hits, summary) = resolve_groove_grid(&spec, 2)?;
    assert_eq!(summary.bars, 2);
    assert!(!hits.is_empty());
    for pair in hits.windows(2) {
        assert!(pair[0].tick <= pair[1].tick);
    }

    let msg_swing = DrumGrooveError::SwingOutOfRange {
        swing_permille: 800,
    }
    .to_string();
    assert!(msg_swing.contains("摇摆系数越界"));
    assert!(msg_swing.contains("800"));

    let msg_steps = DrumGrooveError::InvalidStepCount { actual: 24 }.to_string();
    assert!(msg_steps.contains("步进数量无效"));

    let mut invalid = DrumGrooveGridSpec::new("非法测试", GridStepCount::Steps16, 560, 1);
    let mut lane = DrumLaneSpec::new("  ", DrumVoice::Kick);
    lane.steps = vec![DrumStepCell::primary(0, 100, AccentLevel::Normal)];
    invalid.lanes = vec![lane];
    assert_eq!(
        resolve_groove_grid(&invalid, 1),
        Err(DrumGrooveError::EmptyLaneLabel)
    );

    let mut dup_spec = DrumGrooveGridSpec::new("重复测试", GridStepCount::Steps16, 560, 1);
    let mut dup_lane = DrumLaneSpec::new("底鼓", DrumVoice::Kick);
    dup_lane.steps = vec![
        DrumStepCell::primary(0, 100, AccentLevel::Normal),
        DrumStepCell::primary(0, 90, AccentLevel::Normal),
    ];
    dup_spec.lanes = vec![dup_lane];
    assert_eq!(
        resolve_groove_grid(&dup_spec, 1),
        Err(DrumGrooveError::DuplicateStepHit {
            step_index: 0,
            midi_note: 36
        })
    );
    Ok(())
}

#[test]
fn test_per_instrument_offset_and_accent_boost() -> Result<(), DrumGrooveError> {
    let mut spec = DrumGrooveGridSpec::new("偏移与重音", GridStepCount::Steps16, 500, 1);
    let mut snare = DrumLaneSpec::new("军鼓", DrumVoice::Snare);
    snare.timing_offset_ticks = 15;
    snare.accent_boost = 10;
    snare.steps = vec![DrumStepCell::primary(4, 90, AccentLevel::Accent)];
    spec.lanes = vec![snare];

    let (hits, _) = resolve_groove_grid(&spec, 1)?;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].tick, 4 * SIXTEENTH_TICKS + 15);
    assert_eq!(hits[0].velocity, 114);
    assert_eq!(hits[0].swing_shift_ticks, 0);
    Ok(())
}
