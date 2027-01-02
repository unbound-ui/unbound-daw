use super::{
    KeyDetectorChannelMode, KeyFilterBandSpec, KeyFilterMode, KeyFilterSlope, ListenRouteTarget,
    ListenTransitionPhase, SidechainKeyFilterConfig, SidechainListenBusSpec,
    SidechainListenRouteState, SidechainSourceKind, SidechainSpecError, compute_crossfade_gains,
    crossfade_samples,
};

fn sample_route(
    route_id: &str,
    src: &str,
    dst: &str,
    exclusive: bool,
    listen: bool,
) -> SidechainListenRouteState {
    SidechainListenRouteState {
        route_id: route_id.to_owned(),
        source_plugin_id: src.to_owned(),
        target_plugin_id: dst.to_owned(),
        source_kind: SidechainSourceKind::TrackPostFader,
        active_target: if listen {
            ListenRouteTarget::SidechainListenBus
        } else {
            ListenRouteTarget::MainMix
        },
        listen_enabled: listen,
        exclusive_solo_group: exclusive,
        listen_trim_db: 0.0,
        crossfade_ms: 12.0,
        transition_phase: if listen {
            ListenTransitionPhase::MonitorKey
        } else {
            ListenTransitionPhase::Idle
        },
        delay_compensation_samples: 64,
    }
}

#[test]
fn default_vocal_deess_passes_validation_and_has_expected_order() {
    let cfg = match SidechainKeyFilterConfig::default_vocal_deess(48_000) {
        Ok(c) => c,
        Err(e) => return assert_eq!(format!("{e}"), ""),
    };
    assert!(cfg.validate().is_ok());
    assert_eq!(cfg.effective_order(), 9);
    assert_eq!(cfg.nyquist_limit_hz(), 21_600.0);
    assert_eq!(KeyFilterSlope::Slope24DbPerOct.label_zh(), "24分贝/倍频程");
    assert_eq!(KeyFilterMode::BandPass.label_zh(), "带通");
}

#[test]
fn default_kick_bass_duck_attenuates_high_frequencies() {
    let cfg = match SidechainKeyFilterConfig::default_kick_bass_duck(48_000) {
        Ok(c) => c,
        Err(e) => return assert_eq!(format!("{e}"), ""),
    };
    let low_db = match cfg.evaluate_magnitude_db(80.0) {
        Ok(v) => v,
        Err(e) => return assert_eq!(format!("{e}"), ""),
    };
    let high_db = match cfg.evaluate_magnitude_db(6_000.0) {
        Ok(v) => v,
        Err(e) => return assert_eq!(format!("{e}"), ""),
    };
    assert!(low_db > high_db + 20.0);
}

#[test]
fn invalid_cutoff_order_and_duplicate_band_are_rejected_in_chinese() {
    let mut cfg = match SidechainKeyFilterConfig::default_vocal_deess(48_000) {
        Ok(c) => c,
        Err(e) => return assert_eq!(format!("{e}"), ""),
    };
    cfg.high_pass_hz = Some(8_000.0);
    cfg.low_pass_hz = Some(4_000.0);
    let err = cfg.validate();
    assert!(matches!(
        err,
        Err(SidechainSpecError::InvalidCutoffOrder { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("高通截止频率"));
    }

    cfg.high_pass_hz = Some(200.0);
    cfg.low_pass_hz = Some(10_000.0);
    cfg.bands.push(KeyFilterBandSpec {
        band_id: "deess-focus".to_owned(),
        mode: KeyFilterMode::HighPass,
        frequency_hz: 1_000.0,
        q_factor: 0.707,
        slope: KeyFilterSlope::Slope12DbPerOct,
        gain_db: 0.0,
        enabled: true,
    });
    assert!(matches!(
        cfg.validate(),
        Err(SidechainSpecError::DuplicateBandId { .. })
    ));
}

#[test]
fn detector_matrix_modes_compute_expected_channels() {
    let mut cfg = match SidechainKeyFilterConfig::default_vocal_deess(48_000) {
        Ok(c) => c,
        Err(e) => return assert_eq!(format!("{e}"), ""),
    };
    cfg.pre_gain_db = 0.0;
    cfg.detector_mode = KeyDetectorChannelMode::SideOnly;
    let (sl, sr) = cfg.apply_detector_matrix(1.0, -1.0);
    assert!((sl - 1.0).abs() < 1.0e-6);
    assert!((sr - 1.0).abs() < 1.0e-6);

    cfg.detector_mode = KeyDetectorChannelMode::MonoSum;
    let (ml, mr) = cfg.apply_detector_matrix(0.8, 0.2);
    assert!((ml - 0.5).abs() < 1.0e-6);
    assert!((mr - 0.5).abs() < 1.0e-6);
}

#[test]
fn response_grid_rejects_empty_and_returns_matching_points() {
    let cfg = match SidechainKeyFilterConfig::default_vocal_deess(48_000) {
        Ok(c) => c,
        Err(e) => return assert_eq!(format!("{e}"), ""),
    };
    assert!(matches!(
        cfg.evaluate_response_grid(&[]),
        Err(SidechainSpecError::EmptyFrequencyGrid)
    ));
    let pts = match cfg.evaluate_response_grid(&[100.0, 1_000.0, 6_800.0]) {
        Ok(v) => v,
        Err(e) => return assert_eq!(format!("{e}"), ""),
    };
    assert_eq!(pts.len(), 3);
    assert!(pts[2].magnitude_db > pts[0].magnitude_db);
}

#[test]
fn listen_bus_prevents_self_loop_and_feedback_cycles() {
    let mut bus = match SidechainListenBusSpec::new("sc-listen-main", 2, 10.0, -1.0) {
        Ok(b) => b,
        Err(e) => return assert_eq!(format!("{e}"), ""),
    };
    assert!(matches!(
        bus.register_route(sample_route("r-self", "comp-a", "comp-a", true, false)),
        Err(SidechainSpecError::SelfSidechainRouting { .. })
    ));
    assert!(
        bus.register_route(sample_route("r1", "kick", "bass-comp", false, false))
            .is_ok()
    );
    assert!(
        bus.register_route(sample_route("r2", "bass-comp", "pad-comp", false, false))
            .is_ok()
    );
    let cycle_err = bus.register_route(sample_route("r3", "pad-comp", "kick", false, false));
    assert!(matches!(
        cycle_err,
        Err(SidechainSpecError::FeedbackCycleDetected { .. })
    ));
    assert!(!bus.detect_cycle());
}

#[test]
fn exclusive_solo_and_concurrency_limit_work_correctly() {
    let mut bus = match SidechainListenBusSpec::new("sc-listen-solo", 1, 15.0, -0.5) {
        Ok(b) => b,
        Err(e) => return assert_eq!(format!("{e}"), ""),
    };
    assert!(
        bus.register_route(sample_route("r1", "vocal", "deesser", false, true))
            .is_ok()
    );
    assert!(matches!(
        bus.register_route(sample_route("r2", "snare", "reverb-duck", false, true)),
        Err(SidechainSpecError::ListenLimitExceeded { .. })
    ));
    assert!(
        bus.register_route(sample_route("r3", "kick", "bass-duck", true, true))
            .is_ok()
    );
    assert_eq!(bus.active_listen_ids.len(), 1);
    assert!(bus.active_listen_ids.contains("r3"));

    let audit = bus.audit();
    assert_eq!(audit.total_routes, 2);
    assert_eq!(audit.active_listen_count, 1);
    assert_eq!(audit.max_delay_compensation_samples, 64);
    assert!(!audit.has_feedback_cycle);
}

#[test]
fn transition_state_machine_and_equal_power_crossfade() {
    let mut bus = match SidechainListenBusSpec::new("sc-listen-xfade", 2, 10.0, -1.0) {
        Ok(b) => b,
        Err(e) => return assert_eq!(format!("{e}"), ""),
    };
    assert!(
        bus.register_route(sample_route("r1", "kick", "bass", true, false))
            .is_ok()
    );
    assert_eq!(
        bus.set_listen_enabled("r1", true),
        Ok(ListenTransitionPhase::FadeOutMain)
    );
    assert_eq!(
        bus.advance_transition("r1"),
        Ok(ListenTransitionPhase::MonitorKey)
    );
    assert_eq!(
        bus.set_listen_enabled("r1", false),
        Ok(ListenTransitionPhase::FadeInMain)
    );
    assert_eq!(
        bus.advance_transition("r1"),
        Ok(ListenTransitionPhase::Idle)
    );

    let (main_g, key_g) = compute_crossfade_gains(0.5);
    assert!((main_g * main_g + key_g * key_g - 1.0).abs() < 1.0e-9);
    assert_eq!(crossfade_samples(10.0, 48_000), Ok(480));
}

#[test]
fn unregister_and_clear_listeners_keep_topology_consistent() {
    let mut bus = match SidechainListenBusSpec::new("sc-listen-clean", 3, 8.0, -1.0) {
        Ok(b) => b,
        Err(e) => return assert_eq!(format!("{e}"), ""),
    };
    assert!(
        bus.register_route(sample_route("r1", "a", "b", false, true))
            .is_ok()
    );
    assert!(
        bus.register_route(sample_route("r2", "b", "c", false, true))
            .is_ok()
    );
    assert_eq!(bus.clear_all_listeners(), 2);
    assert!(bus.active_listen_ids.is_empty());
    assert!(bus.unregister_route("r1").is_ok());
    assert!(!bus.would_create_cycle("b", "a"));
    assert!(matches!(
        bus.unregister_route("missing"),
        Err(SidechainSpecError::RouteNotFound { .. })
    ));
}
