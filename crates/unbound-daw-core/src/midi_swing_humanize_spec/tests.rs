use super::{
    BPS_SCALE, DEFAULT_PPQ, HumanizeSettings, MidiNote, OverlapPolicy, QuantizeSettings,
    SplitMix64, SwingGrid, SwingHumanizeConfig, SwingHumanizeError, SwingTemplate,
    normalize_legacy_tick, process_notes,
};

fn note(
    id: u64,
    channel: u8,
    pitch: u8,
    start_tick: u64,
    duration_ticks: u64,
    velocity: u8,
) -> MidiNote {
    MidiNote {
        id,
        channel,
        pitch,
        start_tick,
        duration_ticks,
        velocity,
    }
}

#[test]
fn grid_ticks_at_default_ppq_960() -> Result<(), SwingHumanizeError> {
    assert_eq!(SwingGrid::Quarter.ticks(DEFAULT_PPQ)?, 960);
    assert_eq!(SwingGrid::QuarterTriplet.ticks(DEFAULT_PPQ)?, 640);
    assert_eq!(SwingGrid::Eighth.ticks(DEFAULT_PPQ)?, 480);
    assert_eq!(SwingGrid::EighthTriplet.ticks(DEFAULT_PPQ)?, 320);
    assert_eq!(SwingGrid::Sixteenth.ticks(DEFAULT_PPQ)?, 240);
    assert_eq!(SwingGrid::SixteenthTriplet.ticks(DEFAULT_PPQ)?, 160);
    assert_eq!(SwingGrid::ThirtySecond.ticks(DEFAULT_PPQ)?, 120);
    assert_eq!(SwingGrid::ThirtySecondTriplet.ticks(DEFAULT_PPQ)?, 80);
    assert_eq!(SwingGrid::SixtyFourth.ticks(DEFAULT_PPQ)?, 60);
    assert_eq!(SwingGrid::SixtyFourthTriplet.ticks(DEFAULT_PPQ)?, 40);
    Ok(())
}

#[test]
fn legacy_ppq_normalization_rounds_cleanly() -> Result<(), SwingHumanizeError> {
    assert_eq!(normalize_legacy_tick(480, 480)?, 960);
    assert_eq!(normalize_legacy_tick(120, 480)?, 240);
    assert_eq!(normalize_legacy_tick(-60, 480)?, -120);
    assert_eq!(normalize_legacy_tick(100, 300)?, 320);
    assert!(matches!(
        normalize_legacy_tick(100, 0),
        Err(SwingHumanizeError::InvalidLegacyPpq { ppq: 0 })
    ));
    Ok(())
}

#[test]
fn triplet_swing_16th_shifts_odd_steps_to_two_to_one() -> Result<(), SwingHumanizeError> {
    let config = SwingHumanizeConfig {
        ppq: DEFAULT_PPQ,
        template: SwingTemplate::swing_16th_triplet_feel(),
        quantize: QuantizeSettings {
            strength_bps: BPS_SCALE as u16,
            velocity_strength_bps: 0,
            window_ticks: None,
        },
        humanize: HumanizeSettings::default(),
        overlap_policy: OverlapPolicy::Preserve,
    };
    let input = [
        note(1, 0, 60, 0, 120, 90),
        note(2, 0, 60, 240, 120, 90),
        note(3, 0, 60, 480, 120, 90),
        note(4, 0, 60, 720, 120, 90),
    ];
    let result = process_notes(&input, &config)?;
    assert_eq!(result.notes[0].start_tick, 0);
    assert_eq!(result.notes[1].start_tick, 320);
    assert_eq!(result.notes[2].start_tick, 480);
    assert_eq!(result.notes[3].start_tick, 800);
    assert_eq!(result.summary.quantized_notes, 4);
    assert_eq!(result.summary.skipped_outside_window, 0);
    Ok(())
}

#[test]
fn eighth_triplet_feel_shifts_offbeats_accurately() -> Result<(), SwingHumanizeError> {
    let config = SwingHumanizeConfig {
        ppq: DEFAULT_PPQ,
        template: SwingTemplate::swing_8th_triplet_feel(),
        quantize: QuantizeSettings {
            strength_bps: BPS_SCALE as u16,
            velocity_strength_bps: BPS_SCALE as u16,
            window_ticks: None,
        },
        humanize: HumanizeSettings::default(),
        overlap_policy: OverlapPolicy::Preserve,
    };
    let input = [note(1, 0, 36, 0, 200, 100), note(2, 0, 38, 480, 200, 100)];
    let result = process_notes(&input, &config)?;
    assert_eq!(result.notes[0].start_tick, 0);
    assert_eq!(result.notes[0].velocity, 112);
    assert_eq!(result.notes[1].start_tick, 640);
    assert_eq!(result.notes[1].velocity, 92);
    Ok(())
}

#[test]
fn quantize_strength_and_window_filter_notes() -> Result<(), SwingHumanizeError> {
    let config = SwingHumanizeConfig {
        ppq: DEFAULT_PPQ,
        template: SwingTemplate::straight(),
        quantize: QuantizeSettings {
            strength_bps: 5_000,
            velocity_strength_bps: 0,
            window_ticks: Some(60),
        },
        humanize: HumanizeSettings::default(),
        overlap_policy: OverlapPolicy::Preserve,
    };
    let input = [note(1, 0, 64, 40, 120, 80), note(2, 0, 64, 340, 120, 80)];
    let result = process_notes(&input, &config)?;
    assert_eq!(result.notes[0].start_tick, 20);
    assert_eq!(result.notes[1].start_tick, 340);
    assert_eq!(result.summary.quantized_notes, 1);
    assert_eq!(result.summary.skipped_outside_window, 1);
    Ok(())
}

#[test]
fn deterministic_prng_humanize_reproduces_identical_digest() -> Result<(), SwingHumanizeError> {
    let config_a = SwingHumanizeConfig {
        ppq: DEFAULT_PPQ,
        template: SwingTemplate::swing_16th_58(),
        quantize: QuantizeSettings::default(),
        humanize: HumanizeSettings {
            seed: 42_027,
            timing_jitter_ticks: 18,
            velocity_jitter: 12,
            duration_jitter_ticks: 10,
            timing_bias_ticks: 4,
            enabled: true,
        },
        overlap_policy: OverlapPolicy::default(),
    };
    let config_b = SwingHumanizeConfig {
        humanize: HumanizeSettings {
            seed: 99_999,
            ..config_a.humanize
        },
        ..config_a.clone()
    };
    let input = [
        note(10, 0, 60, 0, 220, 96),
        note(11, 0, 64, 240, 220, 88),
        note(12, 0, 67, 480, 220, 100),
        note(13, 0, 72, 720, 220, 84),
    ];
    let run1 = process_notes(&input, &config_a)?;
    let run2 = process_notes(&input, &config_a)?;
    let run3 = process_notes(&input, &config_b)?;

    assert_eq!(run1.notes, run2.notes);
    assert_eq!(run1.summary.digest_fnv1a64, run2.summary.digest_fnv1a64);
    assert_eq!(run1.summary.digest_hex, run2.summary.digest_hex);
    assert_eq!(run1.summary.digest_hex.len(), 16);
    assert_ne!(run1.summary.digest_fnv1a64, run3.summary.digest_fnv1a64);
    Ok(())
}

#[test]
fn overlap_elimination_truncates_same_channel_and_pitch_only() -> Result<(), SwingHumanizeError> {
    let config = SwingHumanizeConfig {
        ppq: DEFAULT_PPQ,
        template: SwingTemplate::straight(),
        quantize: QuantizeSettings {
            strength_bps: 0,
            velocity_strength_bps: 0,
            window_ticks: None,
        },
        humanize: HumanizeSettings::default(),
        overlap_policy: OverlapPolicy::Truncate {
            min_duration_ticks: 10,
            min_gap_ticks: 20,
        },
    };
    let input = [
        note(1, 0, 60, 0, 400, 90),
        note(2, 0, 60, 240, 200, 90),
        note(3, 1, 60, 100, 400, 90),
        note(4, 0, 64, 120, 400, 90),
    ];
    let result = process_notes(&input, &config)?;
    let n1 = result.notes.iter().find(|n| n.id == 1);
    let n3 = result.notes.iter().find(|n| n.id == 3);
    let n4 = result.notes.iter().find(|n| n.id == 4);
    assert_eq!(n1.map(|n| n.duration_ticks), Some(220));
    assert_eq!(n3.map(|n| n.duration_ticks), Some(400));
    assert_eq!(n4.map(|n| n.duration_ticks), Some(400));
    assert_eq!(result.summary.overlap_trimmed_notes, 1);
    assert_eq!(result.summary.total_trimmed_ticks, 180);
    Ok(())
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_messages() {
    let bad_ppq = SwingHumanizeConfig {
        ppq: 0,
        ..SwingHumanizeConfig::default()
    };
    let err = match bad_ppq.validate() {
        Err(e) => e,
        Ok(()) => return assert!(false),
    };
    assert!(err.to_string().contains("PPQ"));

    let bad_ratio = SwingHumanizeConfig {
        template: SwingTemplate {
            pair_ratio_bps: 9_000,
            ..SwingTemplate::straight()
        },
        ..SwingHumanizeConfig::default()
    };
    let err = match bad_ratio.validate() {
        Err(e) => e,
        Ok(()) => return assert!(false),
    };
    assert!(err.to_string().contains("摇摆比例"));

    let bad_vel = note(7, 0, 60, 0, 120, 0);
    let err = match bad_vel.validate() {
        Err(e) => e,
        Ok(()) => return assert!(false),
    };
    assert!(err.to_string().contains("力度无效"));
}

#[test]
fn splitmix64_stays_within_bounds() {
    let mut rng = SplitMix64::new(12345);
    for _ in 0..256 {
        let val = rng.next_signed_range(16);
        assert!((-16..=16).contains(&val));
    }
}

#[test]
fn laid_back_pocket_applies_step_micro_offsets() -> Result<(), SwingHumanizeError> {
    let config = SwingHumanizeConfig {
        ppq: DEFAULT_PPQ,
        template: SwingTemplate::laid_back_pocket(),
        quantize: QuantizeSettings {
            strength_bps: BPS_SCALE as u16,
            velocity_strength_bps: BPS_SCALE as u16,
            window_ticks: None,
        },
        humanize: HumanizeSettings::default(),
        overlap_policy: OverlapPolicy::Preserve,
    };
    let input = [note(1, 0, 60, 0, 100, 90), note(2, 0, 60, 480, 100, 90)];
    let result = process_notes(&input, &config)?;
    assert_eq!(result.notes[0].start_tick, 0);
    assert_eq!(result.notes[1].start_tick, 492);
    assert_eq!(result.notes[0].velocity, 100);
    assert_eq!(result.notes[1].velocity, 86);
    Ok(())
}
