use super::{
    BackingRedundancyError, BackingTrackRedundancyEngine, ContinuityProbeFrame, DeckHealth,
    DeckRole, EnginePhase, FadeCurve, MuteState, RedundancySpecConfig, SwitchPolicy, SwitchReason,
    compute_crossfade_gains, compute_mute_gain, decode_config_line, encode_config_line,
};

fn build_engine(
    policy: SwitchPolicy,
) -> Result<BackingTrackRedundancyEngine, BackingRedundancyError> {
    let mut cfg = RedundancySpecConfig::default_for_track("song-01-backing")?;
    cfg.switch_policy = policy;
    BackingTrackRedundancyEngine::new(cfg)
}

#[test]
fn config_validation_accepts_defaults_and_rejects_invalid_values()
-> Result<(), BackingRedundancyError> {
    let cfg = RedundancySpecConfig::default_for_track("main-backing-a")?;
    cfg.validate()?;
    assert_eq!(cfg.crossfade_samples(), 384);
    assert_eq!(cfg.mute_fade_samples(), 576);
    assert_eq!(cfg.continuity_hold_samples(), 2_400);

    let empty = RedundancySpecConfig::default_for_track("");
    assert!(matches!(
        empty,
        Err(BackingRedundancyError::InvalidTrackId { .. })
    ));

    let pipe = RedundancySpecConfig::default_for_track("bad|id");
    assert!(matches!(
        pipe,
        Err(BackingRedundancyError::InvalidTrackId { .. })
    ));

    let mut bad_sr = cfg.clone();
    bad_sr.sample_rate_hz = 22_050;
    assert!(matches!(
        bad_sr.validate(),
        Err(BackingRedundancyError::InvalidSampleRate { .. })
    ));

    let mut bad_fade = cfg.clone();
    bad_fade.crossfade_ms = f64::NAN;
    assert!(matches!(
        bad_fade.validate(),
        Err(BackingRedundancyError::InvalidFadeDuration { .. })
    ));

    let mut bad_drift = cfg;
    bad_drift.max_sync_drift_samples = 0;
    assert!(matches!(
        bad_drift.validate(),
        Err(BackingRedundancyError::InvalidSyncDrift { .. })
    ));
    Ok(())
}

#[test]
fn equal_power_crossfade_preserves_energy() -> Result<(), BackingRedundancyError> {
    let mid = compute_crossfade_gains(0.5, FadeCurve::EqualPower)?;
    let energy = mid.primary_gain * mid.primary_gain + mid.standby_gain * mid.standby_gain;
    assert!((energy - 1.0).abs() < 1e-9);

    let start = compute_crossfade_gains(0.0, FadeCurve::EqualPower)?;
    assert!((start.primary_gain - 1.0).abs() < 1e-9);
    assert!(start.standby_gain.abs() < 1e-9);

    let end = compute_crossfade_gains(1.0, FadeCurve::EqualPower)?;
    assert!(end.primary_gain.abs() < 1e-9);
    assert!((end.standby_gain - 1.0).abs() < 1e-9);

    let nan_err = compute_crossfade_gains(f64::NAN, FadeCurve::Linear);
    assert!(matches!(
        nan_err,
        Err(BackingRedundancyError::InvalidSignalSample { .. })
    ));
    Ok(())
}

#[test]
fn mute_gain_curves_are_monotonic() -> Result<(), BackingRedundancyError> {
    let mut prev_down = 1.0;
    let mut prev_up = 0.0;
    for step in 0..=10 {
        let p = f64::from(step) / 10.0;
        let down = compute_mute_gain(p, FadeCurve::SCurve, true)?;
        let up = compute_mute_gain(p, FadeCurve::SCurve, false)?;
        assert!(down <= prev_down + 1e-12);
        assert!(up >= prev_up - 1e-12);
        prev_down = down;
        prev_up = up;
    }
    Ok(())
}

#[test]
fn auto_failover_switches_on_pilot_loss_and_completes_crossfade()
-> Result<(), BackingRedundancyError> {
    let mut engine = build_engine(SwitchPolicy::AutoOnFault)?;
    let half_hold = engine.config().continuity_hold_samples() / 2;

    let warning = engine.ingest_probe(
        ContinuityProbeFrame {
            deck: DeckRole::Primary,
            sample_index: 1000,
            pilot_level_dbfs: -80.0,
            audio_rms_dbfs: -20.0,
            sync_offset_samples: 2,
        },
        half_hold,
    )?;
    assert!(warning.is_none());
    assert_eq!(engine.deck_health(DeckRole::Primary), DeckHealth::Warning);

    let decision = engine.ingest_probe(
        ContinuityProbeFrame {
            deck: DeckRole::Primary,
            sample_index: 2200,
            pilot_level_dbfs: -80.0,
            audio_rms_dbfs: -20.0,
            sync_offset_samples: 2,
        },
        half_hold,
    )?;
    assert!(
        matches!(decision, Some(d) if d.to_deck == DeckRole::Standby && d.reason == SwitchReason::PilotToneLost && !d.requires_confirmation)
    );
    assert_eq!(engine.phase(), EnginePhase::Crossfading);

    engine.advance_samples(engine.config().crossfade_samples() / 2)?;
    let mid_gains = engine.current_gains();
    let mid_energy = mid_gains.primary_gain * mid_gains.primary_gain
        + mid_gains.standby_gain * mid_gains.standby_gain;
    assert!((mid_energy - 1.0).abs() < 1e-4);

    engine.advance_samples(engine.config().crossfade_samples())?;
    assert_eq!(engine.active_deck(), DeckRole::Standby);
    assert_eq!(engine.phase(), EnginePhase::StandbyActive);
    assert_eq!(engine.audit_records().len(), 1);
    Ok(())
}

#[test]
fn manual_confirm_policy_queues_then_confirms_switch() -> Result<(), BackingRedundancyError> {
    let mut engine = build_engine(SwitchPolicy::ManualConfirm)?;
    let hold = engine.config().continuity_hold_samples();

    let decision = engine.ingest_probe(
        ContinuityProbeFrame {
            deck: DeckRole::Primary,
            sample_index: 4000,
            pilot_level_dbfs: -18.0,
            audio_rms_dbfs: -12.0,
            sync_offset_samples: 64,
        },
        hold,
    )?;
    assert!(
        matches!(decision, Some(d) if d.requires_confirmation && d.reason == SwitchReason::ClockDriftFault)
    );
    assert_eq!(engine.pending_manual_target(), Some(DeckRole::Standby));
    assert_eq!(engine.active_deck(), DeckRole::Primary);

    let confirmed = engine.confirm_pending_switch(4200)?;
    assert_eq!(confirmed.to_deck, DeckRole::Standby);
    engine.advance_samples(engine.config().crossfade_samples())?;
    assert_eq!(engine.active_deck(), DeckRole::Standby);
    assert!(engine.pending_manual_target().is_none());
    Ok(())
}

#[test]
fn locked_primary_rejects_switch_to_standby() -> Result<(), BackingRedundancyError> {
    let mut engine = build_engine(SwitchPolicy::LockedPrimary)?;
    let err = engine.request_manual_switch(DeckRole::Standby, 500);
    assert!(matches!(err, Err(BackingRedundancyError::SwitchLocked)));
    assert_eq!(engine.active_deck(), DeckRole::Primary);
    Ok(())
}

#[test]
fn both_decks_lost_enters_emergency_mute() -> Result<(), BackingRedundancyError> {
    let mut engine = build_engine(SwitchPolicy::AutoOnFault)?;
    let hold = engine.config().continuity_hold_samples();

    let _ = engine.ingest_probe(
        ContinuityProbeFrame {
            deck: DeckRole::Primary,
            sample_index: 1000,
            pilot_level_dbfs: -90.0,
            audio_rms_dbfs: -90.0,
            sync_offset_samples: 0,
        },
        hold,
    )?;

    let both = engine.ingest_probe(
        ContinuityProbeFrame {
            deck: DeckRole::Standby,
            sample_index: 2000,
            pilot_level_dbfs: -90.0,
            audio_rms_dbfs: -90.0,
            sync_offset_samples: 0,
        },
        hold,
    );
    assert!(matches!(both, Err(BackingRedundancyError::BothDecksLost)));
    assert_eq!(engine.phase(), EnginePhase::EmergencyMuted);
    assert_eq!(engine.mute_state(), MuteState::FadingToMute);

    engine.advance_samples(engine.config().mute_fade_samples())?;
    assert_eq!(engine.mute_state(), MuteState::Muted);
    let gains = engine.current_gains();
    assert!(gains.primary_gain.abs() < 1e-12);
    assert!(gains.standby_gain.abs() < 1e-12);
    Ok(())
}

#[test]
fn sync_alignment_delta_checks_budget() -> Result<(), BackingRedundancyError> {
    let engine = build_engine(SwitchPolicy::AutoOnFault)?;
    let ok_report = engine.sync_alignment_delta(10_000, 10_012)?;
    assert!(ok_report.standby_leads);
    assert_eq!(ok_report.drift_samples, 12);
    assert!(ok_report.within_budget);

    let err = engine.sync_alignment_delta(10_000, 10_100);
    assert!(matches!(
        err,
        Err(BackingRedundancyError::ClockDriftExceeded {
            drift_samples: 100,
            max_allowed: 16
        })
    ));
    Ok(())
}

#[test]
fn config_line_codec_round_trips_and_validates_errors() -> Result<(), BackingRedundancyError> {
    let cfg = RedundancySpecConfig::default_for_track("encore-track-09")?;
    let encoded = encode_config_line(&cfg)?;
    let decoded = decode_config_line(&encoded)?;
    assert_eq!(decoded, cfg);

    let bad = decode_config_line("wrong_tag|only|three");
    assert!(matches!(
        bad,
        Err(BackingRedundancyError::InvalidCodecFormat { .. })
    ));
    Ok(())
}

#[test]
fn error_messages_are_chinese() {
    let msg = BackingRedundancyError::StandbyUnavailable.to_string();
    assert!(msg.contains("备用音轨"));
    let drift_msg = BackingRedundancyError::ClockDriftExceeded {
        drift_samples: 20,
        max_allowed: 16,
    }
    .to_string();
    assert!(drift_msg.contains("同步偏差"));
}
