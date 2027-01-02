use super::*;

#[test]
fn config_validation_accepts_default() {
    let config = SustainPedalSpecConfig::default();
    assert_eq!(config.validate(), Ok(()));
}

#[test]
fn config_validation_rejects_invalid_thresholds_and_hysteresis() {
    let mut bad_order = SustainPedalSpecConfig::default();
    bad_order.half_pedal_low = 64;
    bad_order.sustain_on_threshold = 64;
    let err = bad_order.validate().err();
    assert!(matches!(
        err,
        Some(SustainSpecError::InvalidThresholdOrder { .. })
    ));
    assert!(
        err.map(|e| e.to_string().contains("踏板阈值"))
            .unwrap_or(false)
    );

    let mut bad_hysteresis = SustainPedalSpecConfig::default();
    bad_hysteresis.hysteresis_margin = 16;
    assert!(matches!(
        bad_hysteresis.validate(),
        Err(SustainSpecError::InvalidHysteresis { .. })
    ));

    let mut bad_window = SustainPedalSpecConfig::default();
    bad_window.retrigger_catch_window_ticks = 0;
    assert!(matches!(
        bad_window.validate(),
        Err(SustainSpecError::InvalidWindowConfig { .. })
    ));

    let mut bad_voices = SustainPedalSpecConfig::default();
    bad_voices.max_same_pitch_voices = 0;
    assert!(matches!(
        bad_voices.validate(),
        Err(SustainSpecError::InvalidVoiceLimit { .. })
    ));
}

#[test]
fn hysteresis_prevents_cc64_boundary_jitter() {
    let config = SustainPedalSpecConfig::default();
    assert_eq!(config.classify_cc64(35, PedalZone::Up), PedalZone::Up);
    assert_eq!(
        config.classify_cc64(36, PedalZone::Up),
        PedalZone::HalfPedal
    );
    assert_eq!(
        config.classify_cc64(30, PedalZone::HalfPedal),
        PedalZone::HalfPedal
    );
    assert_eq!(
        config.classify_cc64(27, PedalZone::HalfPedal),
        PedalZone::Up
    );
    assert_eq!(
        config.classify_cc64(67, PedalZone::HalfPedal),
        PedalZone::HalfPedal
    );
    assert_eq!(
        config.classify_cc64(68, PedalZone::HalfPedal),
        PedalZone::Down
    );
    assert_eq!(config.classify_cc64(60, PedalZone::Down), PedalZone::Down);
    assert_eq!(
        config.classify_cc64(59, PedalZone::Down),
        PedalZone::HalfPedal
    );
    assert_eq!(config.classify_cc64(27, PedalZone::Down), PedalZone::Up);
}

#[test]
fn retrigger_catch_resustains_recently_released_note() {
    let mut engine = match SustainPedalRetriggerEngine::new(SustainPedalSpecConfig::default()) {
        Ok(engine) => engine,
        Err(err) => assert_unreachable_err(&err),
    };

    assert!(engine.handle_note_on(0, 60, 100, 10).is_ok());
    assert!(engine.handle_note_off(0, 60, 20).is_ok());
    let actions = engine.handle_cc64(0, 127, 80);
    assert!(actions.is_ok());
    let list = actions.unwrap_or_default();
    assert!(list.iter().any(|action| matches!(
        action,
        PedalAction::NoteCaughtByPedal { key, .. } if key.channel == 0 && key.pitch == 60
    )));
    assert_eq!(engine.metrics().total_caught_notes, 1);

    let audit = engine.audit();
    assert_eq!(audit.held_by_pedal_count, 1);
    assert!(!audit.is_clean_after_release);

    let release_actions = engine.handle_cc64(0, 0, 200).unwrap_or_default();
    assert!(release_actions.iter().any(|action| matches!(
        action,
        PedalAction::NoteReleased {
            reason: ReleaseReason::PedalReleased,
            ..
        }
    )));
    assert!(engine.audit().is_clean_after_release);
}

#[test]
fn retrigger_catch_ignores_expired_tail() {
    let mut engine = match SustainPedalRetriggerEngine::new(SustainPedalSpecConfig::default()) {
        Ok(engine) => engine,
        Err(err) => assert_unreachable_err(&err),
    };

    assert!(engine.handle_note_on(0, 64, 96, 0).is_ok());
    assert!(engine.handle_note_off(0, 64, 10).is_ok());
    let actions = engine.handle_cc64(0, 127, 200).unwrap_or_default();
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, PedalAction::NoteCaughtByPedal { .. }))
    );
    assert_eq!(engine.metrics().total_caught_notes, 0);
    assert_eq!(engine.active_voices().len(), 0);
}

#[test]
fn retrigger_ignore_mode_never_catches_tail() {
    let mut config = SustainPedalSpecConfig::default();
    config.retrigger_mode = RetriggerMode::Ignore;
    let mut engine = match SustainPedalRetriggerEngine::new(config) {
        Ok(engine) => engine,
        Err(err) => assert_unreachable_err(&err),
    };

    assert!(engine.handle_note_on(0, 67, 100, 0).is_ok());
    assert!(engine.handle_note_off(0, 67, 10).is_ok());
    let actions = engine.handle_cc64(0, 127, 30).unwrap_or_default();
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, PedalAction::NoteCaughtByPedal { .. }))
    );
    assert_eq!(engine.metrics().total_caught_notes, 0);
}

#[test]
fn same_pitch_retrigger_crossfade_steals_and_fades_old_voice() {
    let mut engine = match SustainPedalRetriggerEngine::new(SustainPedalSpecConfig::default()) {
        Ok(engine) => engine,
        Err(err) => assert_unreachable_err(&err),
    };

    assert!(engine.handle_cc64(0, 127, 0).is_ok());
    assert!(engine.handle_note_on(0, 60, 90, 10).is_ok());
    assert!(engine.handle_note_off(0, 60, 20).is_ok());

    let retrigger_actions = engine.handle_note_on(0, 60, 110, 40).unwrap_or_default();
    assert!(retrigger_actions.iter().any(|action| matches!(
        action,
        PedalAction::NoteStolenByRetrigger {
            old_voice_id: 1,
            new_voice_id: 2,
            policy: SamePitchStealPolicy::CrossfadeSteal,
            ..
        }
    )));
    assert_eq!(engine.metrics().total_same_pitch_steals, 1);
    assert_eq!(engine.active_voices().len(), 2);

    assert!(engine.advance_to(44).is_ok());
    assert_eq!(engine.active_voices().len(), 1);
    assert!(engine.active_voices().contains_key(&2));
}

#[test]
fn same_pitch_allow_overlap_steals_only_when_limit_reached() {
    let mut config = SustainPedalSpecConfig::default();
    config.same_pitch_policy = SamePitchStealPolicy::AllowOverlap;
    config.max_same_pitch_voices = 2;
    let mut engine = match SustainPedalRetriggerEngine::new(config) {
        Ok(engine) => engine,
        Err(err) => assert_unreachable_err(&err),
    };

    assert!(engine.handle_cc64(0, 127, 0).is_ok());
    assert!(engine.handle_note_on(0, 62, 80, 10).is_ok());
    assert!(engine.handle_note_off(0, 62, 15).is_ok());
    assert!(engine.handle_note_on(0, 62, 90, 20).is_ok());
    assert_eq!(engine.metrics().total_same_pitch_steals, 0);

    let third = engine.handle_note_on(0, 62, 100, 30).unwrap_or_default();
    assert!(third.iter().any(|action| matches!(
        action,
        PedalAction::NoteStolenByRetrigger {
            old_voice_id: 1,
            new_voice_id: 3,
            policy: SamePitchStealPolicy::AllowOverlap,
            ..
        }
    )));
    assert_eq!(engine.metrics().total_same_pitch_steals, 1);
}

#[test]
fn half_pedal_damping_and_timeout_prevent_stuck_notes() {
    let mut config = SustainPedalSpecConfig::default();
    config.max_half_pedal_ticks = 100;
    let mut engine = match SustainPedalRetriggerEngine::new(config) {
        Ok(engine) => engine,
        Err(err) => assert_unreachable_err(&err),
    };

    assert!(engine.handle_cc64(1, 127, 0).is_ok());
    assert!(engine.handle_note_on(1, 72, 100, 5).is_ok());
    assert!(engine.handle_note_off(1, 72, 10).is_ok());

    let damp_actions = engine.handle_cc64(1, 48, 20).unwrap_or_default();
    assert_eq!(engine.channel_zone(1), Ok(PedalZone::HalfPedal));
    assert!(
        damp_actions
            .iter()
            .any(|action| matches!(action, PedalAction::NoteEnteredHalfPedal { .. }))
    );

    let timeout_actions = engine.advance_to(120).unwrap_or_default();
    assert!(timeout_actions.iter().any(|action| matches!(
        action,
        PedalAction::StuckNoteRecovered {
            reason: ReleaseReason::HalfPedalTimeout,
            ..
        }
    )));
    assert_eq!(engine.active_voices().len(), 0);
    assert_eq!(engine.metrics().total_half_pedal_releases, 1);
    assert_eq!(engine.metrics().total_stuck_note_recoveries, 1);
}

#[test]
fn max_sustain_hold_timeout_recovers_long_held_notes() {
    let mut config = SustainPedalSpecConfig::default();
    config.max_sustain_hold_ticks = 500;
    let mut engine = match SustainPedalRetriggerEngine::new(config) {
        Ok(engine) => engine,
        Err(err) => assert_unreachable_err(&err),
    };

    assert!(engine.handle_cc64(0, 127, 0).is_ok());
    assert!(engine.handle_note_on(0, 48, 88, 10).is_ok());
    assert!(engine.handle_note_off(0, 48, 20).is_ok());

    let recovered = engine.advance_to(520).unwrap_or_default();
    assert!(recovered.iter().any(|action| matches!(
        action,
        PedalAction::StuckNoteRecovered {
            reason: ReleaseReason::MaxSustainHoldTimeout,
            ..
        }
    )));
    assert_eq!(engine.active_voices().len(), 0);
    assert_eq!(engine.metrics().total_stuck_note_recoveries, 1);
}

#[test]
fn note_on_velocity_zero_and_all_notes_off_work_deterministically() {
    let mut engine = match SustainPedalRetriggerEngine::new(SustainPedalSpecConfig::default()) {
        Ok(engine) => engine,
        Err(err) => assert_unreachable_err(&err),
    };

    assert!(engine.handle_cc64(2, 127, 0).is_ok());
    assert!(engine.handle_note_on(2, 55, 100, 10).is_ok());
    let off_actions = engine.handle_note_on(2, 55, 0, 20).unwrap_or_default();
    assert!(
        off_actions
            .iter()
            .any(|action| matches!(action, PedalAction::NoteHeldByPedal { .. }))
    );

    let panic_actions = engine.all_notes_off(Some(2), 30).unwrap_or_default();
    assert!(panic_actions.iter().any(|action| matches!(
        action,
        PedalAction::NoteReleased {
            reason: ReleaseReason::AllNotesOffPanic,
            ..
        }
    )));
    assert!(engine.audit().is_clean_after_release);
    assert_eq!(engine.metrics().total_panic_releases, 1);
    assert!(engine.render_summary_zh().contains("延音踏板状态"));
}

#[test]
fn validation_errors_return_simplified_chinese_messages() {
    let mut engine = match SustainPedalRetriggerEngine::new(SustainPedalSpecConfig::default()) {
        Ok(engine) => engine,
        Err(err) => assert_unreachable_err(&err),
    };

    assert!(matches!(
        engine.handle_note_on(16, 60, 100, 0),
        Err(SustainSpecError::InvalidChannel(16))
    ));
    assert!(matches!(
        engine.handle_note_on(0, 128, 100, 0),
        Err(SustainSpecError::InvalidPitch(128))
    ));
    assert!(matches!(
        engine.handle_note_on(0, 60, 128, 0),
        Err(SustainSpecError::InvalidVelocity(128))
    ));
    assert!(matches!(
        engine.handle_cc64(0, 128, 0),
        Err(SustainSpecError::InvalidCcValue(128))
    ));
    assert!(engine.advance_to(10).is_ok());
    assert!(matches!(
        engine.advance_to(9),
        Err(SustainSpecError::InvalidTickOrder {
            current: 10,
            incoming: 9
        })
    ));
}

#[test]
fn polyphony_limit_steals_lowest_priority_voice() {
    let mut config = SustainPedalSpecConfig::default();
    config.max_active_voices = 3;
    config.max_same_pitch_voices = 1;
    let mut engine = match SustainPedalRetriggerEngine::new(config) {
        Ok(engine) => engine,
        Err(err) => assert_unreachable_err(&err),
    };

    assert!(engine.handle_note_on(0, 60, 100, 1).is_ok());
    assert!(engine.handle_note_on(0, 62, 100, 2).is_ok());
    assert!(engine.handle_note_on(0, 64, 100, 3).is_ok());
    assert!(engine.handle_note_off(0, 60, 4).is_ok());

    let overflow_actions = engine.handle_note_on(0, 65, 100, 5).unwrap_or_default();
    assert!(overflow_actions.iter().any(|action| matches!(
        action,
        PedalAction::NoteReleased {
            voice_id: 1,
            reason: ReleaseReason::PolyphonyLimitSteal,
            ..
        }
    )));
    assert_eq!(engine.active_voices().len(), 3);
    assert_eq!(engine.metrics().total_polyphony_steals, 1);
}

fn assert_unreachable_err(err: &SustainSpecError) -> ! {
    assert_eq!(err.to_string(), "");
    loop {}
}
