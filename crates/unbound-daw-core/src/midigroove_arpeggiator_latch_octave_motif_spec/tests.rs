use super::*;

fn sample_triad() -> Vec<HeldNote> {
    vec![
        HeldNote {
            pitch: 64,
            velocity: 96,
            channel: 0,
            press_order: 2,
            press_tick: 120,
        },
        HeldNote {
            pitch: 60,
            velocity: 100,
            channel: 0,
            press_order: 1,
            press_tick: 0,
        },
        HeldNote {
            pitch: 67,
            velocity: 92,
            channel: 0,
            press_order: 3,
            press_tick: 240,
        },
    ]
}

#[test]
fn test_ppq_scaling_and_divisions() -> Result<(), ArpLatchError> {
    assert_eq!(internal_ppq(), 960);
    assert_eq!(scale_tick_to_ppq960(480, 480)?, 960);
    assert_eq!(scale_tick_to_ppq960(240, 480)?, 480);
    assert_eq!(scale_tick_to_ppq960(1, 3)?, 320);
    assert!(scale_tick_to_ppq960(100, 0).is_err());

    assert_eq!(StepDivision::Quarter.ticks_ppq960(), 960);
    assert_eq!(StepDivision::Eighth.ticks_ppq960(), 480);
    assert_eq!(StepDivision::Sixteenth.ticks_ppq960(), 240);
    assert_eq!(StepDivision::EighthTriplet.ticks_ppq960(), 320);
    Ok(())
}

#[test]
fn test_latch_hold_replace_and_accumulate() -> Result<(), ArpLatchError> {
    let mut engine = LatchEngine::new(LatchMode::HoldReplace);
    assert_eq!(engine.phase(), LatchPhase::Idle);

    assert_eq!(engine.note_on(60, 100, 0, 0)?, LatchPhase::TrackingLive);
    assert_eq!(engine.note_on(64, 90, 0, 10)?, LatchPhase::TrackingLive);
    assert_eq!(engine.note_off(60, 20)?, LatchPhase::TrackingLive);
    assert_eq!(engine.note_off(64, 30)?, LatchPhase::LatchedHolding);
    assert_eq!(engine.active_note_count(), 2);

    assert_eq!(engine.note_on(67, 110, 0, 40)?, LatchPhase::TrackingLive);
    let pitches: Vec<u8> = engine.snapshot_notes().iter().map(|n| n.pitch).collect();
    assert_eq!(pitches, vec![67]);

    engine.set_mode(LatchMode::HoldAccumulate);
    assert_eq!(engine.note_off(67, 50)?, LatchPhase::LatchedHolding);
    assert_eq!(engine.note_on(72, 100, 0, 60)?, LatchPhase::TrackingLive);
    let acc_pitches: Vec<u8> = engine.snapshot_notes().iter().map(|n| n.pitch).collect();
    assert_eq!(acc_pitches, vec![67, 72]);

    assert_eq!(engine.note_off(72, 70)?, LatchPhase::LatchedHolding);
    assert_eq!(engine.clear_latched(), LatchPhase::Idle);
    assert_eq!(engine.active_note_count(), 0);
    Ok(())
}

#[test]
fn test_latch_sustain_pedal_and_auto_bar_reset() -> Result<(), ArpLatchError> {
    let mut engine = LatchEngine::new(LatchMode::SustainPedalLatch);
    engine.note_on(60, 95, 0, 0)?;
    assert_eq!(
        engine.set_sustain_pedal(true, 10)?,
        LatchPhase::TrackingLive
    );
    assert_eq!(engine.note_off(60, 20)?, LatchPhase::PedalLatched);
    assert!(engine.is_pedal_down());
    assert_eq!(engine.active_note_count(), 1);
    assert_eq!(engine.set_sustain_pedal(false, 30)?, LatchPhase::Idle);
    assert_eq!(engine.active_note_count(), 0);

    let mut auto_bar = LatchEngine::new(LatchMode::AutoBarReset).with_bar_ticks(3840);
    auto_bar.note_on(62, 100, 0, 100)?;
    assert_eq!(auto_bar.note_off(62, 200)?, LatchPhase::LatchedHolding);
    assert_eq!(auto_bar.set_sustain_pedal(false, 3900)?, LatchPhase::Idle);
    assert_eq!(auto_bar.active_note_count(), 0);
    Ok(())
}

#[test]
fn test_latch_validation_and_timestamp_regression() {
    let mut engine = LatchEngine::new(LatchMode::HoldReplace);
    assert_eq!(
        engine.note_on(128, 100, 0, 0),
        Err(ArpLatchError::InvalidPitch { pitch: 128 })
    );
    assert_eq!(
        engine.note_on(60, 130, 0, 0),
        Err(ArpLatchError::InvalidVelocity { velocity: 130 })
    );
    assert_eq!(
        engine.note_on(60, 100, 16, 0),
        Err(ArpLatchError::InvalidChannel { channel: 16 })
    );
    assert!(engine.note_on(60, 100, 0, 100).is_ok());
    assert_eq!(
        engine.note_off(60, 50),
        Err(ArpLatchError::TimestampRegression {
            previous: 100,
            current: 50
        })
    );
    let err = ArpLatchError::EmptyNotePool;
    assert!(err.message_zh().contains("音符池为空"));
    assert_eq!(err.to_string(), err.message_zh());
}

#[test]
fn test_expand_octave_directions_and_out_of_range() -> Result<(), ArpLatchError> {
    let notes = sample_triad();
    let mut cfg = builtin_preset(PresetKind::ClassicSixteenthUp);
    cfg.octave_span = 2;
    cfg.direction = ArpDirection::Up;
    cfg.octave_mode = OctaveMode::SequentialUp;
    let up = expand_octave_sequence(&notes, &cfg)?;
    let up_pitches: Vec<u8> = up.iter().map(|e| e.pitch).collect();
    assert_eq!(up_pitches, vec![60, 64, 67, 72, 76, 79]);

    cfg.direction = ArpDirection::OrderPressed;
    cfg.octave_span = 1;
    let pressed = expand_octave_sequence(&notes, &cfg)?;
    let pressed_pitches: Vec<u8> = pressed.iter().map(|e| e.pitch).collect();
    assert_eq!(pressed_pitches, vec![60, 64, 67]);

    let high_note = vec![HeldNote {
        pitch: 124,
        velocity: 100,
        channel: 0,
        press_order: 1,
        press_tick: 0,
    }];
    cfg.octave_span = 2;
    cfg.out_of_range = OutOfRangePolicy::Reject;
    assert!(expand_octave_sequence(&high_note, &cfg).is_err());

    cfg.out_of_range = OutOfRangePolicy::Clamp;
    let clamped = expand_octave_sequence(&high_note, &cfg)?;
    assert_eq!(clamped[1].pitch, 127);

    cfg.out_of_range = OutOfRangePolicy::FoldOctave;
    let folded = expand_octave_sequence(&high_note, &cfg)?;
    assert_eq!(folded[1].pitch, 124);
    Ok(())
}

#[test]
fn test_generate_motif_plan_presets_and_audit() -> Result<(), ArpLatchError> {
    let notes = sample_triad();
    let presets = [
        PresetKind::ClassicSixteenthUp,
        PresetKind::SynthwaveLatchBounce,
        PresetKind::AmbientOctaveShimmer,
        PresetKind::AcidRatchetSixteenth,
        PresetKind::TranceTripletPingPong,
    ];
    for kind in presets {
        let cfg = builtin_preset(kind);
        cfg.validate()?;
        let plan = generate_for_bars(&notes, &cfg, 0, 2, 4)?;
        assert!(!plan.notes.is_empty());
        let report = audit_motif_plan(&plan);
        assert!(
            report.is_valid,
            "预设 {:?} 审计失败: {:?}",
            kind, report.issues_zh
        );
        assert!(report.monotonic_starts);
        assert_eq!(report.fingerprint, plan.fingerprint);
        let plan_again = generate_for_bars(&notes, &cfg, 0, 2, 4)?;
        assert_eq!(plan.fingerprint, plan_again.fingerprint);
    }
    Ok(())
}

#[test]
fn test_ratchet_tie_rest_and_swing() -> Result<(), ArpLatchError> {
    let notes = sample_triad();
    let mut cfg = builtin_preset(PresetKind::ClassicSixteenthUp);
    cfg.octave_span = 1;
    cfg.swing = SwingConfig::triplet_feel();
    cfg.motif = MotifPattern {
        steps: vec![
            MotifStep::accent(),
            MotifStep::tie(),
            MotifStep::rest(),
            MotifStep::ratchet(3),
        ],
    };
    let plan = generate_motif_plan(&notes, &cfg, 480, 4)?;
    assert_eq!(plan.rest_steps, 1);
    assert_eq!(plan.tie_steps, 1);
    assert_eq!(plan.notes.len(), 4);
    assert!(plan.notes[0].is_accent);
    assert_eq!(plan.notes[1].ratchet_total, 3);
    assert_eq!(plan.notes[2].ratchet_index, 1);
    assert_eq!(plan.notes[3].ratchet_index, 2);
    assert!(plan.notes[1].start_tick > 480 + 3 * 240);
    let report = audit_motif_plan(&plan);
    assert!(report.is_valid);
    assert_eq!(report.ratchet_notes, 3);
    Ok(())
}

#[test]
fn test_mono_legato_prevents_overlaps() -> Result<(), ArpLatchError> {
    let notes = sample_triad();
    let mut cfg = builtin_preset(PresetKind::ClassicSixteenthUp);
    cfg.overlap_policy = OverlapPolicy::MonoLegato;
    cfg.global_gate_permille = 1800;
    cfg.motif = MotifPattern::uniform(MotifStep::normal(), 4);
    let plan = generate_motif_plan(&notes, &cfg, 0, 8)?;
    for pair in plan.notes.windows(2) {
        let end = pair[0].start_tick.saturating_add(pair[0].duration_ticks);
        assert!(end <= pair[1].start_tick);
    }
    let report = audit_motif_plan(&plan);
    assert!(report.is_valid);
    assert_eq!(report.same_pitch_overlaps, 0);
    Ok(())
}
