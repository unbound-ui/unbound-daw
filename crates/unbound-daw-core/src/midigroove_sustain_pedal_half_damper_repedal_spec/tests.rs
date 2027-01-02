use super::{
    HalfDamperConfig, PedalPolarity, PedalZone, SpecError, SustainPedalEngine, VoiceState,
};

#[test]
fn zone_partition_covers_cc64_0_to_127() -> Result<(), SpecError> {
    let engine = SustainPedalEngine::new(HalfDamperConfig::default_piano())?;

    let dry_low = engine.evaluate_cc(0)?;
    assert_eq!(dry_low.zone, PedalZone::Dry);
    assert!((dry_low.damping_factor - 1.0).abs() < 1e-9);
    assert!((dry_low.sustain_factor - 0.0).abs() < 1e-9);

    let dry_edge = engine.evaluate_cc(31)?;
    assert_eq!(dry_edge.zone, PedalZone::Dry);

    let half_start = engine.evaluate_cc(32)?;
    let half_mid = engine.evaluate_cc(64)?;
    let half_end = engine.evaluate_cc(95)?;
    assert_eq!(half_start.zone, PedalZone::HalfDamper);
    assert_eq!(half_mid.zone, PedalZone::HalfDamper);
    assert_eq!(half_end.zone, PedalZone::HalfDamper);
    assert!(half_start.damping_factor > half_mid.damping_factor);
    assert!(half_mid.damping_factor > half_end.damping_factor);
    assert!(half_start.decay_rate_per_sec > half_mid.decay_rate_per_sec);
    assert!(half_mid.decay_rate_per_sec > half_end.decay_rate_per_sec);

    let full_edge = engine.evaluate_cc(96)?;
    let full_max = engine.evaluate_cc(127)?;
    assert_eq!(full_edge.zone, PedalZone::FullSustain);
    assert_eq!(full_max.zone, PedalZone::FullSustain);
    assert!((full_max.damping_factor - 0.0).abs() < 1e-9);
    assert!((full_max.sustain_factor - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn invalid_cc_and_config_return_chinese_errors() {
    let mut cfg = HalfDamperConfig::default_piano();
    cfg.dry_max_cc = 96;
    cfg.full_sustain_min_cc = 96;
    let err = match SustainPedalEngine::new(cfg) {
        Ok(_) => return,
        Err(e) => e,
    };
    assert!(err.to_string().contains("踏板分区阈值无效"));

    let engine = match SustainPedalEngine::new(HalfDamperConfig::default_piano()) {
        Ok(e) => e,
        Err(_) => return,
    };
    let cc_err = match engine.evaluate_cc(128) {
        Ok(_) => return,
        Err(e) => e,
    };
    assert_eq!(cc_err, SpecError::CcOutOfRange { value: 128 });
    assert!(cc_err.to_string().contains("超出合法范围"));
}

#[test]
fn repedal_catch_favors_bass_and_recent_release() -> Result<(), SpecError> {
    let engine = SustainPedalEngine::new(HalfDamperConfig::default_piano())?;

    let bass = engine.compute_repedal_catch(36, 0.8, 25.0, 0.9)?;
    let treble = engine.compute_repedal_catch(96, 0.8, 25.0, 0.9)?;
    assert!(bass.caught);
    assert!(treble.caught);
    assert!(bass.catch_coefficient > treble.catch_coefficient);
    assert!(bass.residual_energy_after > treble.residual_energy_after);

    let late = engine.compute_repedal_catch(36, 0.8, 250.0, 0.9)?;
    assert!(!late.caught);
    assert!((late.catch_coefficient - 0.0).abs() < 1e-9);

    let quiet = engine.compute_repedal_catch(36, 0.01, 10.0, 0.9)?;
    assert!(!quiet.caught);
    Ok(())
}

#[test]
fn repedal_flow_transitions_releasing_voice_to_caught() -> Result<(), SpecError> {
    let mut engine = SustainPedalEngine::new(HalfDamperConfig::default_piano())?;
    engine.note_on(0.0, 48, 110)?;
    engine.note_off(100.0, 48)?;
    assert_eq!(
        engine.voice(48).map(|v| v.state),
        Some(VoiceState::Releasing)
    );

    let (reading, catches) = engine.apply_cc(120.0, 115)?;
    assert_eq!(reading.zone, PedalZone::FullSustain);
    assert_eq!(catches.len(), 1);
    assert!(catches[0].caught);
    let voice = match engine.voice(48) {
        Some(v) => v,
        None => return Err(SpecError::UnknownVoice { pitch: 48 }),
    };
    assert_eq!(voice.state, VoiceState::Caught);
    assert_eq!(voice.repedal_catch_count, 1);
    assert!(voice.energy > 0.0);
    Ok(())
}

#[test]
fn same_pitch_retrigger_prevents_voice_stacking() -> Result<(), SpecError> {
    let mut engine = SustainPedalEngine::new(HalfDamperConfig::default_piano())?;
    let first = engine.note_on(0.0, 60, 100)?;
    assert!(!first.replaced_existing);
    assert_eq!(first.active_layers, 1);
    assert_eq!(first.attenuated_velocity, 100);

    let second = engine.note_on(5.0, 60, 100)?;
    assert!(second.replaced_existing);
    assert_eq!(second.active_layers, 1);
    assert_eq!(second.retrigger_count, 1);
    assert!(second.attenuated_velocity < 100);
    assert_eq!(engine.active_voice_count(), 1);
    assert!(engine.suppressed_pitches().contains(&60));
    Ok(())
}

#[test]
fn polarity_inversion_detection_and_normalization() -> Result<(), SpecError> {
    let mut engine = SustainPedalEngine::new(HalfDamperConfig::default_piano())?;
    for _ in 0..8 {
        engine.record_polarity_sample(false, 127)?;
    }
    let report = engine.check_polarity();
    assert_eq!(report.configured, PedalPolarity::Normal);
    assert!(report.suspected_inversion);
    assert_eq!(report.recommended, PedalPolarity::Inverted);

    let applied = engine.apply_recommended_polarity()?;
    assert!(applied.suspected_inversion);
    assert_eq!(engine.config().polarity, PedalPolarity::Inverted);

    let resting = engine.evaluate_cc(127)?;
    assert_eq!(resting.effective_cc, 0);
    assert_eq!(resting.zone, PedalZone::Dry);

    let pressed = engine.evaluate_cc(0)?;
    assert_eq!(pressed.effective_cc, 127);
    assert_eq!(pressed.zone, PedalZone::FullSustain);
    Ok(())
}

#[test]
fn time_regression_is_rejected() -> Result<(), SpecError> {
    let mut engine = SustainPedalEngine::new(HalfDamperConfig::default_piano())?;
    engine.advance_time(50.0)?;
    let err = match engine.advance_time(40.0) {
        Ok(()) => return Ok(()),
        Err(e) => e,
    };
    assert_eq!(
        err,
        SpecError::TimeRegression {
            current_ms: 40.0,
            previous_ms: 50.0
        }
    );
    assert!(err.to_string().contains("时间"));
    Ok(())
}
