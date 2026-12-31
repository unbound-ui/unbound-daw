use super::*;

fn sample_note(
    note_id: u64,
    channel: u8,
    pitch: u8,
    velocity: u8,
    start_tick: u64,
    duration_ticks: u64,
) -> MidiNoteEvent {
    MidiNoteEvent {
        note_id,
        channel,
        pitch,
        velocity,
        start_tick,
        duration_ticks,
    }
}

#[test]
fn deterministic_prng_is_repeatable_and_handles_zero_seed() {
    for kind in [PrngKind::SplitMix64, PrngKind::Xorshift64Star] {
        let mut a = DeterministicRng::new(0, kind);
        let mut b = DeterministicRng::new(0, kind);
        let seq_a: Vec<u64> = (0..8).map(|_| a.next_u64()).collect();
        let seq_b: Vec<u64> = (0..8).map(|_| b.next_u64()).collect();
        assert_eq!(seq_a, seq_b);
        assert!(seq_a.iter().any(|&v| v != 0));
    }
}

#[test]
fn bounded_signed_offsets_respect_limits() {
    let mut rng = DeterministicRng::new(42, PrngKind::SplitMix64);
    for _ in 0..500 {
        let val = rng.next_signed_bounded(15);
        assert!(val >= -15 && val <= 15);
    }
    assert_eq!(rng.next_signed_bounded(0), 0);
}

#[test]
fn swing_straight_fifty_percent_is_identity() {
    let cfg = SwingConfig::default_straight();
    for tick in [0, 120, 240, 360, 480, 960, 1_440, 1_920] {
        assert_eq!(warp_tick_swing(tick, &cfg), Ok(tick));
        assert_eq!(restore_tick_swing(tick, &cfg), Ok(tick));
    }
}

#[test]
fn swing_warps_offbeat_forward_and_restores_reversibly() {
    let cfg = SwingConfig {
        ppq: 960,
        grid: SwingGrid::Sixteenth,
        swing_percent_milli: 66_000,
        strength_bps: 10_000,
    };
    let step = cfg.grid.step_ticks(cfg.ppq).unwrap_or(0);
    assert_eq!(step, 240);
    assert_eq!(warp_tick_swing(0, &cfg), Ok(0));
    let warped_offbeat = warp_tick_swing(240, &cfg).unwrap_or(0);
    assert!(warped_offbeat > 240);
    assert_eq!(restore_tick_swing(warped_offbeat, &cfg), Ok(240));
    assert_eq!(warp_tick_swing(480, &cfg), Ok(480));

    for tick in 0..1_920 {
        let warped = match warp_tick_swing(tick, &cfg) {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let restored = match restore_tick_swing(warped, &cfg) {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let diff = tick.abs_diff(restored);
        assert!(diff <= 1);
    }
}

#[test]
fn swing_strength_zero_disables_displacement() {
    let cfg = SwingConfig {
        ppq: 960,
        grid: SwingGrid::Eighth,
        swing_percent_milli: 70_000,
        strength_bps: 0,
    };
    for tick in [0, 240, 480, 720, 960] {
        assert_eq!(warp_tick_swing(tick, &cfg), Ok(tick));
    }
}

#[test]
fn humanize_note_clamps_timing_velocity_and_gate() {
    let cfg = HumanizeConfig {
        seed: 2026,
        rng_kind: PrngKind::Xorshift64Star,
        max_timing_ticks: 24,
        max_velocity_delta: 20,
        max_gate_ticks: 40,
        min_gate_ticks: 12,
        anti_overlap_gap_ticks: 2,
    };
    let note = sample_note(7, 0, 60, 120, 5, 20);
    let res_a = humanize_note(&note, &cfg, None);
    let res_b = humanize_note(&note, &cfg, None);
    assert_eq!(res_a, res_b);
    if let Ok(item) = res_a {
        assert!(item.timing_offset_ticks.abs() <= 24);
        assert!(item.velocity_offset.abs() <= 20);
        assert!(item.processed.velocity >= 1 && item.processed.velocity <= 127);
        assert!(item.processed.duration_ticks >= 12);
        assert!(item.gate_offset_ticks.abs() <= 40);
    } else {
        assert!(false);
    }
}

#[test]
fn trim_same_pitch_overlaps_resolves_conflicts_and_preserves_others() {
    let mut notes = vec![
        sample_note(1, 0, 60, 100, 0, 300),
        sample_note(2, 0, 60, 100, 240, 200),
        sample_note(3, 0, 64, 100, 100, 300),
        sample_note(4, 1, 60, 100, 50, 300),
    ];
    let err = validate_no_overlaps(&notes, 4);
    assert_eq!(err, Err(HumanizeSwingError::NoteOverlapDetected));

    let trimmed = trim_same_pitch_overlaps(&mut notes, 4, 16);
    assert_eq!(trimmed, Ok(1));
    assert_eq!(notes[0].duration_ticks, 236);
    assert_eq!(notes[2].duration_ticks, 300);
    assert_eq!(notes[3].duration_ticks, 300);
    assert_eq!(validate_no_overlaps(&notes, 4), Ok(()));
}

#[test]
fn process_sequence_combines_swing_humanize_and_overlap_trim() {
    let swing = SwingConfig::from_percent(960, SwingGrid::Sixteenth, 60, 10_000);
    assert!(swing.is_ok());
    let swing_cfg = match swing {
        Ok(cfg) => cfg,
        Err(_) => return,
    };
    let hum = HumanizeConfig::default_subtle(9_999);
    let notes = vec![
        sample_note(10, 0, 36, 100, 0, 250),
        sample_note(11, 0, 36, 95, 240, 220),
        sample_note(12, 0, 38, 110, 480, 240),
    ];
    let out_a = process_sequence(&notes, &hum, Some(&swing_cfg));
    let out_b = process_sequence(&notes, &hum, Some(&swing_cfg));
    assert_eq!(out_a, out_b);
    if let Ok(items) = out_a {
        assert_eq!(items.len(), 3);
        let processed: Vec<MidiNoteEvent> = items.iter().map(|i| i.processed).collect();
        assert_eq!(
            validate_no_overlaps(&processed, hum.anti_overlap_gap_ticks),
            Ok(())
        );
        assert!(items[1].swing_offset_ticks > 0);
    } else {
        assert!(false);
    }
}

#[test]
fn error_messages_are_non_empty_simplified_chinese() {
    let errors = [
        HumanizeSwingError::InvalidPpq,
        HumanizeSwingError::InvalidGridTicks,
        HumanizeSwingError::SwingPercentOutOfRange,
        HumanizeSwingError::SwingStrengthOutOfRange,
        HumanizeSwingError::TimingJitterOutOfRange,
        HumanizeSwingError::VelocityJitterOutOfRange,
        HumanizeSwingError::GateJitterOutOfRange,
        HumanizeSwingError::InvalidMinGateTicks,
        HumanizeSwingError::InvalidNoteDuration,
        HumanizeSwingError::InvalidNoteVelocity,
        HumanizeSwingError::InvalidNotePitch,
        HumanizeSwingError::InvalidNoteChannel,
        HumanizeSwingError::AntiOverlapGapOutOfRange,
        HumanizeSwingError::NoteOverlapDetected,
        HumanizeSwingError::TickOverflow,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .all(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}
