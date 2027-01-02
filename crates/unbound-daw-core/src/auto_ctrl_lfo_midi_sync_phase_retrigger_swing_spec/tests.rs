use super::{
    LfoAuditEventKind, LfoEngine, LfoPolarity, LfoProfileRegistry, LfoRateMode, LfoSpecConfig,
    LfoSyncSpecError, LfoWaveform, MidiNoteRetriggerPolicy, RetriggerMode, SwingDutySpec,
    SyncDivision, evaluate_waveform, inverse_warp_phase, warp_phase_with_swing,
};

fn close_enough(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn tempo_sync_division_frequencies_match_bpm() {
    let q_hz = SyncDivision::Quarter.cycle_hz(12_000).ok().unwrap_or(0.0);
    assert!(close_enough(q_hz, 2.0, 1e-9));

    let e_hz = SyncDivision::Eighth.cycle_hz(12_000).ok().unwrap_or(0.0);
    assert!(close_enough(e_hz, 4.0, 1e-9));

    let trip_samples = SyncDivision::QuarterTriplet
        .cycle_samples(12_000, 48_000)
        .ok()
        .unwrap_or(0.0);
    assert!(close_enough(trip_samples, 16_000.0, 1e-6));

    assert!(SyncDivision::Whole.cycle_hz(1_500).is_err());
    assert!(SyncDivision::Quarter.cycle_samples(12_000, 4_000).is_err());
}

#[test]
fn swing_phase_warp_is_bijective_and_hits_midpoint() {
    for swing in [300u16, 500, 625, 700] {
        let mid = warp_phase_with_swing(f64::from(swing) / 1000.0, swing)
            .ok()
            .unwrap_or(-1.0);
        assert!(close_enough(mid, 0.5, 1e-9));

        for step in 0..20 {
            let raw = f64::from(step) / 20.0;
            let warped = warp_phase_with_swing(raw, swing).ok().unwrap_or(-1.0);
            let back = inverse_warp_phase(warped, swing).ok().unwrap_or(-1.0);
            assert!(close_enough(raw, back, 1e-9));
        }
    }
    assert!(matches!(
        warp_phase_with_swing(0.2, 200),
        Err(LfoSyncSpecError::InvalidSwingRatio { .. })
    ));
}

#[test]
fn waveform_duty_cycle_shapes_square_and_sine() {
    assert!(close_enough(
        evaluate_waveform(LfoWaveform::Square, 0.2, 300, 0.0)
            .ok()
            .unwrap_or(0.0),
        1.0,
        1e-9
    ));
    assert!(close_enough(
        evaluate_waveform(LfoWaveform::Square, 0.4, 300, 0.0)
            .ok()
            .unwrap_or(0.0),
        -1.0,
        1e-9
    ));
    assert!(close_enough(
        evaluate_waveform(LfoWaveform::Sine, 0.25, 250, 0.0)
            .ok()
            .unwrap_or(9.0),
        0.0,
        1e-9
    ));
    assert!(close_enough(
        evaluate_waveform(LfoWaveform::Triangle, 0.25, 500, 0.0)
            .ok()
            .unwrap_or(0.0),
        1.0,
        1e-9
    ));
    assert!(close_enough(
        evaluate_waveform(LfoWaveform::SawUp, 0.0, 500, 0.0)
            .ok()
            .unwrap_or(0.0),
        -1.0,
        1e-9
    ));
    assert!(close_enough(
        evaluate_waveform(LfoWaveform::SawDown, 0.0, 500, 0.0)
            .ok()
            .unwrap_or(0.0),
        1.0,
        1e-9
    ));
    assert!(evaluate_waveform(LfoWaveform::Square, 0.5, 990, 0.0).is_err());
}

#[test]
fn legato_retrigger_resets_only_on_first_note() {
    let mut cfg = LfoSpecConfig::default_synced_quarter(48_000, 12_000);
    cfg.phase_offset_permille = 250;
    cfg.retrigger = MidiNoteRetriggerPolicy::default_legato();
    let mut engine = match LfoEngine::new(cfg, 42) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let _ = engine.advance_to(0).ok();
    let f1 = engine.advance_to(12_000).ok();
    assert!(f1.is_some());
    assert!(close_enough(engine.phase(), 0.75, 1e-6));

    let reset_first = engine.process_note_on(12_000, 0, 60, 100, None).ok();
    assert_eq!(reset_first, Some(true));
    assert!(close_enough(engine.phase(), 0.25, 1e-9));

    let _ = engine.advance_to(18_000).ok();
    let reset_second = engine.process_note_on(18_000, 0, 64, 96, None).ok();
    assert_eq!(reset_second, Some(false));
    assert!(close_enough(engine.phase(), 0.5, 1e-6));

    let _ = engine.process_note_off(18_500, 0, 60).ok();
    let _ = engine.process_note_off(19_000, 0, 64).ok();
    assert_eq!(engine.held_note_count(), 0);

    let reset_after_release = engine.process_note_on(19_100, 0, 67, 110, None).ok();
    assert_eq!(reset_after_release, Some(true));
    assert!(close_enough(engine.phase(), 0.25, 1e-9));
}

#[test]
fn downbeat_and_polarity_alternate_retrigger_modes() {
    let mut cfg = LfoSpecConfig::default_synced_quarter(48_000, 12_000);
    cfg.retrigger.mode = RetriggerMode::DownbeatAligned;
    cfg.rate_mode = LfoRateMode::TempoSync {
        division: SyncDivision::Half,
        bpm_x100: 12_000,
    };
    let mut engine = match LfoEngine::new(cfg, 7) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let applied = engine.process_note_on(0, 0, 60, 100, Some(2.5)).ok();
    assert_eq!(applied, Some(true));
    assert!(close_enough(engine.phase(), 0.25, 1e-9));

    let mut alt_cfg = LfoSpecConfig::default_synced_quarter(48_000, 12_000);
    alt_cfg.retrigger.mode = RetriggerMode::PolarityAlternate;
    alt_cfg.phase_offset_permille = 100;
    let mut alt_engine = match LfoEngine::new(alt_cfg, 9) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let _ = alt_engine.process_note_on(0, 0, 60, 90, None).ok();
    assert!(close_enough(alt_engine.phase(), 0.1, 1e-9));
    let _ = alt_engine.process_note_on(100, 0, 62, 90, None).ok();
    assert!(close_enough(alt_engine.phase(), 0.6, 1e-9));
}

#[test]
fn sample_and_hold_updates_on_cycle_wrap_and_checks_monotonicity() {
    let mut cfg = LfoSpecConfig::default_synced_quarter(48_000, 12_000);
    cfg.waveform = LfoWaveform::SampleAndHold;
    cfg.polarity = LfoPolarity::Unipolar;
    cfg.smooth_ms = 0;
    let mut engine = match LfoEngine::new(cfg, 123_456) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let f0 = engine.advance_to(0).ok();
    let f1 = engine.advance_to(12_000).ok();
    let f2 = engine.advance_to(25_000).ok();
    assert!(f0.is_some() && f1.is_some() && f2.is_some());
    if let (Some(a), Some(b), Some(c)) = (f0, f1, f2) {
        assert!(!a.wrapped_cycle);
        assert!(!b.wrapped_cycle);
        assert!(close_enough(a.waveform_value, b.waveform_value, 1e-12));
        assert!(c.wrapped_cycle);
        assert!(c.modulation_output >= 0.0 && c.modulation_output <= 1.0);
    }
    assert!(matches!(
        engine.advance_to(24_000),
        Err(LfoSyncSpecError::NonMonotonicTimestamp { .. })
    ));
}

#[test]
fn profile_registry_enforces_lock_and_chinese_errors() {
    let mut reg = LfoProfileRegistry::new();
    let mut free_cfg = LfoSpecConfig::default_synced_quarter(48_000, 12_000);
    free_cfg.rate_mode = LfoRateMode::FreeHz { rate_mhz: 2_500 };
    free_cfg.swing_duty = SwingDutySpec {
        swing_permille: 600,
        duty_permille: 450,
    };
    assert!(
        reg.register(
            "lead_sync",
            LfoSpecConfig::default_synced_quarter(48_000, 12_000)
        )
        .is_ok()
    );
    assert!(reg.register("pad_free", free_cfg.clone()).is_ok());
    assert!(reg.register("lead_sync", free_cfg.clone()).is_err());
    assert!(reg.lock("lead_sync").is_ok());

    let err_msg = reg
        .remove("lead_sync")
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(err_msg.contains("锁定"));

    let summary = reg.summary();
    assert_eq!(summary.total_profiles, 2);
    assert_eq!(summary.locked_profiles, 1);
    assert_eq!(summary.tempo_sync_profiles, 1);
    assert_eq!(summary.free_hz_profiles, 1);

    assert!(reg.unlock("lead_sync").is_ok());
    assert!(reg.remove("lead_sync").is_ok());
    assert_eq!(reg.summary().total_profiles, 1);
}

#[test]
fn note_filter_and_audit_log_track_ignored_events() {
    let mut cfg = LfoSpecConfig::default_synced_quarter(48_000, 12_000);
    cfg.retrigger.channel_filter = Some(2);
    cfg.retrigger.min_note = 48;
    cfg.retrigger.max_note = 72;
    cfg.retrigger.min_velocity = 40;
    let mut engine = match LfoEngine::new(cfg, 1) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(
        engine.process_note_on(100, 0, 60, 100, None).ok(),
        Some(false)
    );
    assert_eq!(
        engine.process_note_on(200, 2, 60, 20, None).ok(),
        Some(false)
    );
    assert_eq!(
        engine.process_note_on(300, 2, 60, 90, None).ok(),
        Some(true)
    );
    assert!(engine.audit_events().iter().any(|ev| matches!(
        ev.kind,
        LfoAuditEventKind::RetriggerIgnoredFilter {
            channel: 0,
            note: 60
        }
    )));
    assert!(engine.audit_events().iter().any(|ev| matches!(
        ev.kind,
        LfoAuditEventKind::RetriggerApplied {
            channel: 2,
            note: 60,
            velocity: 90
        }
    )));
}
