use super::{
    HalfDampCurve, PedalNoteKey, PedalThresholdConfig, PedalZone, ReleaseReason, RetriggerPolicy,
    SustainPedalEngine, SustainPedalError, SustainPedalEvent, VoiceSustainState,
    cc64_controller_number, classify_zone, compute_damping_ratio, default_ppq,
    effective_release_ticks, half_damp_lut_size, sample_half_damp_lut, scale_tick_from_ppq,
};

#[test]
fn defaults_match_core_timebase_and_cc64() {
    assert_eq!(default_ppq(), 960);
    assert_eq!(cc64_controller_number(), 64);
    assert_eq!(half_damp_lut_size(), 64);
}

#[test]
fn config_validation_rejects_bad_parameters() {
    let bad_order = PedalThresholdConfig {
        off_max: 96,
        full_min: 96,
        ..PedalThresholdConfig::default()
    };
    assert!(matches!(
        bad_order.validate(),
        Err(SustainPedalError::InvalidThresholdOrder { .. })
    ));

    let bad_hyst = PedalThresholdConfig {
        off_max: 30,
        full_min: 40,
        hysteresis: 5,
        ..PedalThresholdConfig::default()
    };
    assert!(matches!(
        bad_hyst.validate(),
        Err(SustainPedalError::InvalidHysteresis { .. })
    ));

    let bad_damp = PedalThresholdConfig {
        min_damping_ratio: 0.8,
        max_damping_ratio: 0.2,
        ..PedalThresholdConfig::default()
    };
    assert!(matches!(
        bad_damp.validate(),
        Err(SustainPedalError::InvalidDampingRange { .. })
    ));

    let bad_nan = PedalThresholdConfig {
        min_damping_ratio: f64::NAN,
        ..PedalThresholdConfig::default()
    };
    assert!(matches!(
        bad_nan.validate(),
        Err(SustainPedalError::NonFiniteNumber { .. })
    ));

    let bad_release = PedalThresholdConfig {
        release_fade_ticks: 0,
        ..PedalThresholdConfig::default()
    };
    assert!(matches!(
        bad_release.validate(),
        Err(SustainPedalError::InvalidReleaseTicks { .. })
    ));
}

#[test]
fn error_messages_are_chinese() {
    let err = SustainPedalError::InvalidChannel { channel: 20 };
    assert!(err.to_string().contains("MIDI 通道编号超出范围"));
    let err2 = SustainPedalError::InvalidCcNumber { cc_number: 67 };
    assert!(err2.to_string().contains("CC64"));
}

#[test]
fn zone_classification_applies_hysteresis() {
    let cfg = PedalThresholdConfig::default();
    assert_eq!(
        classify_zone(31, PedalZone::Released, &cfg),
        PedalZone::Released
    );
    assert_eq!(
        classify_zone(35, PedalZone::Released, &cfg),
        PedalZone::Released
    );
    assert_eq!(
        classify_zone(36, PedalZone::Released, &cfg),
        PedalZone::HalfDamper
    );
    assert_eq!(
        classify_zone(33, PedalZone::HalfDamper, &cfg),
        PedalZone::HalfDamper
    );
    assert_eq!(
        classify_zone(31, PedalZone::HalfDamper, &cfg),
        PedalZone::Released
    );
    assert_eq!(
        classify_zone(96, PedalZone::HalfDamper, &cfg),
        PedalZone::FullSustain
    );
    assert_eq!(
        classify_zone(92, PedalZone::FullSustain, &cfg),
        PedalZone::FullSustain
    );
    assert_eq!(
        classify_zone(91, PedalZone::FullSustain, &cfg),
        PedalZone::HalfDamper
    );
}

#[test]
fn damping_curves_monotonic_and_bounded() {
    for curve in [
        HalfDampCurve::Linear,
        HalfDampCurve::Quadratic,
        HalfDampCurve::SCurve,
    ] {
        let cfg = PedalThresholdConfig {
            curve,
            ..PedalThresholdConfig::default()
        };
        let mut prev = compute_damping_ratio(0, &cfg).ok();
        assert_eq!(prev, Some(1.0));
        for val in 1..=127u8 {
            let cur = compute_damping_ratio(val, &cfg).ok();
            assert!(cur <= prev, "val={val} cur={cur:?} prev={prev:?}");
            prev = cur;
        }
        assert_eq!(prev, Some(0.0));
    }
}

#[test]
fn half_damp_lut_matches_endpoints() {
    let cfg = PedalThresholdConfig::default();
    let lut = match sample_half_damp_lut(&cfg) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "lut failed: {e}");
            return;
        }
    };
    assert_eq!(lut[0], 1.0);
    assert_eq!(lut[half_damp_lut_size() - 1], 0.0);
}

#[test]
fn ppq_scaling_and_release_ticks() {
    assert_eq!(scale_tick_from_ppq(480, 480, 960), Ok(960));
    assert_eq!(scale_tick_from_ppq(240, 480, 960), Ok(480));
    assert!(matches!(
        scale_tick_from_ppq(100, 0, 960),
        Err(SustainPedalError::InvalidPpq { .. })
    ));

    let full_damp_ticks = effective_release_ticks(120, 1.0);
    let zero_damp_ticks = effective_release_ticks(120, 0.0);
    assert_eq!(full_damp_ticks, Ok(120));
    assert_eq!(zero_damp_ticks, Ok(480));
}

#[test]
fn full_sustain_hold_half_damp_and_release_flow() {
    let cfg = PedalThresholdConfig::default();
    let mut engine = match SustainPedalEngine::new(cfg) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "engine init failed: {e}");
            return;
        }
    };
    let ev_on = match SustainPedalEvent::new(0, 0, 120) {
        Ok(ev) => ev,
        Err(e) => {
            assert!(false, "event failed: {e}");
            return;
        }
    };
    assert!(engine.process_cc64(ev_on).is_ok());
    assert!(engine.note_on(10, 0, 60, 100).is_ok());
    assert!(engine.note_off(100, 0, 60).is_ok());

    let key = match PedalNoteKey::new(0, 60) {
        Ok(k) => k,
        Err(e) => {
            assert!(false, "key failed: {e}");
            return;
        }
    };
    assert_eq!(
        engine.voice(key).map(|v| v.state),
        Some(VoiceSustainState::SustainedByPedal)
    );
    assert!(engine.collect_sustained_notes(0).contains(&60));

    let ev_half = match SustainPedalEvent::new(200, 0, 64) {
        Ok(ev) => ev,
        Err(e) => {
            assert!(false, "event failed: {e}");
            return;
        }
    };
    assert!(engine.process_cc64(ev_half).is_ok());
    assert_eq!(
        engine.voice(key).map(|v| v.state),
        Some(VoiceSustainState::HalfDamped)
    );

    let ev_rel = match SustainPedalEvent::new(300, 0, 10) {
        Ok(ev) => ev,
        Err(e) => {
            assert!(false, "event failed: {e}");
            return;
        }
    };
    assert!(engine.process_cc64(ev_rel).is_ok());
    assert_eq!(
        engine.voice(key).map(|v| v.state),
        Some(VoiceSustainState::Releasing)
    );

    let releases = engine.drain_releases();
    assert_eq!(releases.len(), 1);
    assert_eq!(releases[0].reason, ReleaseReason::PedalReleased);

    let pruned = engine.prune_released_before(500);
    assert_eq!(pruned, 1);
    assert!(engine.voice(key).is_none());
}

#[test]
fn same_note_retrigger_policies() {
    let key = match PedalNoteKey::new(0, 64) {
        Ok(k) => k,
        Err(e) => {
            assert!(false, "key failed: {e}");
            return;
        }
    };

    let mut hold_engine = match SustainPedalEngine::new(PedalThresholdConfig {
        retrigger_policy: RetriggerPolicy::HoldPrevious,
        ..PedalThresholdConfig::default()
    }) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "init failed: {e}");
            return;
        }
    };
    let ev = match SustainPedalEvent::new(0, 0, 127) {
        Ok(ev) => ev,
        Err(e) => {
            assert!(false, "ev failed: {e}");
            return;
        }
    };
    assert!(hold_engine.process_cc64(ev).is_ok());
    assert!(hold_engine.note_on(10, 0, 64, 90).is_ok());
    assert!(hold_engine.note_off(50, 0, 64).is_ok());
    assert!(hold_engine.note_on(80, 0, 64, 110).is_ok());
    assert_eq!(hold_engine.voice(key).map(|v| v.retrigger_count), Some(1));
    assert!(hold_engine.drain_releases().is_empty());

    let mut cut_engine = match SustainPedalEngine::new(PedalThresholdConfig {
        retrigger_policy: RetriggerPolicy::CutAndRestart,
        ..PedalThresholdConfig::default()
    }) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "init failed: {e}");
            return;
        }
    };
    assert!(cut_engine.process_cc64(ev).is_ok());
    assert!(cut_engine.note_on(10, 0, 64, 90).is_ok());
    assert!(cut_engine.note_off(50, 0, 64).is_ok());
    assert!(cut_engine.note_on(80, 0, 64, 110).is_ok());
    let cuts = cut_engine.drain_releases();
    assert_eq!(cuts.len(), 1);
    assert_eq!(cuts[0].reason, ReleaseReason::RetriggerCut);
}

#[test]
fn rejects_backward_tick_and_all_notes_off() {
    let mut engine = match SustainPedalEngine::new(PedalThresholdConfig::default()) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "init failed: {e}");
            return;
        }
    };
    assert!(engine.note_on(100, 1, 60, 100).is_ok());
    assert!(matches!(
        engine.note_on(50, 1, 62, 100),
        Err(SustainPedalError::InvalidTickOrder { .. })
    ));
    let actions = match engine.all_notes_off(120, 1) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "all_notes_off failed: {e}");
            return;
        }
    };
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].reason, ReleaseReason::AllNotesOff);
    assert_eq!(engine.summary().releasing_voices, 1);
}
