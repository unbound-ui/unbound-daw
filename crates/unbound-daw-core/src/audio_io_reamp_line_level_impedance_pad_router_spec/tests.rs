use super::*;

fn sample_route() -> ReampRouteConfig {
    ReampRouteConfig {
        route_id: "gtr-lead-reamp".to_string(),
        send_channel: 3,
        return_channel: 5,
        monitor_bus_channel: Some(1),
        nominal_send_level: SignalNominalLevel::ProPlus4Dbu,
        send_trim_db: 0.0,
        send_peak_dbfs: -6.0,
        interface_max_out_dbu: 18.0,
        drive_mode: OutputDriveMode::TransformerIsolated,
        box_topology: ReampBoxTopology::PassiveTransformer,
        pad_stage: PadStage::Minus20Db,
        target_amp_input_max_dbu: 6.0,
        impedance: ImpedanceProfile {
            source_ohm: 600.0,
            target_ohm: 1_000_000.0,
            capacitance_pf_per_m: 90.0,
            cable_length_m: 3.0,
        },
        ground_lift: GroundLiftMode::IsolatedTransformer,
        polarity: PhasePolarity::Normal,
        amp_load: AmpHeadLoadKind::ReactiveLoadBox,
        capture_path: CapturePathKind::DirectLoadLineOut,
        return_gain_db: 12.0,
        return_headroom_target_db: 6.0,
        estimated_return_peak_dbfs: -24.0,
        direct_monitoring_enabled: false,
        sample_rate_hz: 48_000,
        roundtrip_latency_samples: 128,
        mic_distance_cm: 0.0,
        di_blend_enabled: true,
    }
}

#[test]
fn nominal_levels_and_dbu_conversion_roundtrip() {
    assert!((SignalNominalLevel::ProPlus4Dbu.nominal_dbu() - 4.0).abs() < 1e-6);
    assert!((SignalNominalLevel::ConsumerMinus10Dbu.nominal_dbu() - (-7.78)).abs() < 1e-6);
    assert!((SignalNominalLevel::InstrumentHiZ.nominal_dbu() - (-20.0)).abs() < 1e-6);
    assert!((SignalNominalLevel::MicLevel.nominal_dbu() - (-50.0)).abs() < 1e-6);
    let vrms = dbu_to_vrms(4.0);
    assert!((vrms - 1.2276).abs() < 0.01);
    assert!((vrms_to_dbu(vrms) - 4.0).abs() < 1e-6);
    assert!(vrms_to_dbu(0.0).is_infinite());
}

#[test]
fn impedance_ratio_divider_and_cutoff_behave_accurately() {
    let ratio = compute_impedance_bridging_ratio(600.0, 1_000_000.0);
    assert!(ratio > 1000.0);
    assert_eq!(
        classify_impedance_match(600.0, 1_000_000.0),
        ImpedanceMatchStatus::Optimal
    );
    assert_eq!(
        classify_impedance_match(10_000.0, 60_000.0),
        ImpedanceMatchStatus::Acceptable
    );
    assert_eq!(
        classify_impedance_match(10_000.0, 10_000.0),
        ImpedanceMatchStatus::HighLoading
    );
    assert_eq!(
        classify_impedance_match(0.0, 10_000.0),
        ImpedanceMatchStatus::OpenMismatch
    );
    let loss_equal = compute_voltage_divider_loss_db(10_000.0, 10_000.0);
    assert!((loss_equal - (-6.0206)).abs() < 0.01);
    let cutoff = compute_cable_capacitance_cutoff_hz(600.0, 90.0, 3.0);
    assert!(cutoff > 900_000.0);
    assert!(compute_cable_capacitance_cutoff_hz(0.0, 90.0, 3.0).is_infinite());
}

#[test]
fn pad_recommendation_selects_expected_stage() {
    let off = recommend_pad_stage(-10.0, 6.0, 12.0);
    assert_eq!(off.selected_pad, PadStage::Off);
    let p10 = recommend_pad_stage(2.0, 6.0, 12.0);
    assert_eq!(p10.selected_pad, PadStage::Minus10Db);
    let p20 = recommend_pad_stage(12.0, 6.0, 12.0);
    assert_eq!(p20.selected_pad, PadStage::Minus20Db);
    let p30 = recommend_pad_stage(22.0, 6.0, 12.0);
    assert_eq!(p30.selected_pad, PadStage::Minus30Db);
    let custom = recommend_pad_stage(40.0, 6.0, 12.0);
    assert!(matches!(custom.selected_pad, PadStage::CustomDb(_)));
    assert!(custom.headroom_margin_db >= 11.9);
}

#[test]
fn evaluate_safe_route_produces_clean_report() {
    let cfg = sample_route();
    let report = evaluate_reamp_route(&cfg);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.route_id, "gtr-lead-reamp");
        assert!(r.safety.safe_to_engage);
        assert!(r.safety.warnings.is_empty());
        assert_eq!(r.impedance_status, ImpedanceMatchStatus::Optimal);
        assert_eq!(r.total_alignment_samples, 128);
        assert!((r.return_projected_peak_dbfs - (-12.0)).abs() < 1e-6);
        assert!(r.low_pass_cutoff_hz > 100_000.0);
    }
}

#[test]
fn evaluate_route_flags_safety_hazards_and_warnings() {
    let mut cfg = sample_route();
    cfg.amp_load = AmpHeadLoadKind::OpenCircuit;
    cfg.direct_monitoring_enabled = true;
    cfg.ground_lift = GroundLiftMode::Connected;
    cfg.box_topology = ReampBoxTopology::ActiveBuffered;
    cfg.drive_mode = OutputDriveMode::UnbalancedLine;
    cfg.impedance.source_ohm = 10_000.0;
    cfg.impedance.target_ohm = 10_000.0;
    cfg.impedance.cable_length_m = 10.0;
    cfg.pad_stage = PadStage::Off;
    cfg.return_gain_db = 24.0;
    cfg.polarity = PhasePolarity::Inverted;
    cfg.mic_distance_cm = 15.0;

    let report = evaluate_reamp_route(&cfg);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(!r.safety.safe_to_engage);
        assert!(r.safety.risk_score >= 90);
        assert!(
            r.safety
                .warnings
                .contains(&ReampWarning::TubeAmpNoLoadHazard)
        );
        assert!(
            r.safety
                .warnings
                .contains(&ReampWarning::FeedbackLoopDetected)
        );
        assert!(
            r.safety
                .warnings
                .contains(&ReampWarning::ImpedanceLoadingToneLoss)
        );
        assert!(r.safety.warnings.contains(&ReampWarning::GroundLoopHumRisk));
        assert!(
            r.safety
                .warnings
                .contains(&ReampWarning::OutputClipHeadroomLow)
        );
        assert!(
            r.safety
                .warnings
                .contains(&ReampWarning::ReturnClipHeadroomLow)
        );
        assert!(
            r.safety
                .warnings
                .contains(&ReampWarning::PhaseCancellationRisk)
        );
        assert!(
            r.safety
                .warnings
                .contains(&ReampWarning::LongUnbalancedCableRun)
        );
        assert!(r.acoustic_delay_samples > 0);
    }
}

#[test]
fn validation_rejects_invalid_parameters_with_chinese_messages() {
    let mut bad = sample_route();
    bad.route_id = "   ".to_string();
    assert_eq!(validate_route_config(&bad), Err(ReampError::EmptyRouteId));
    assert!(format!("{}", ReampError::EmptyRouteId).contains("不能为空"));

    bad = sample_route();
    bad.send_channel = 0;
    assert_eq!(
        validate_route_config(&bad),
        Err(ReampError::InvalidChannelNumber)
    );

    bad = sample_route();
    bad.return_channel = bad.send_channel;
    assert_eq!(
        validate_route_config(&bad),
        Err(ReampError::DuplicateSendReturnChannel)
    );

    bad = sample_route();
    bad.sample_rate_hz = 22_050;
    assert_eq!(
        validate_route_config(&bad),
        Err(ReampError::InvalidSampleRate)
    );

    bad = sample_route();
    bad.send_trim_db = f64::NAN;
    assert!(matches!(
        validate_route_config(&bad),
        Err(ReampError::NonFiniteParameter {
            field: "send_trim_db"
        })
    ));

    bad = sample_route();
    bad.impedance.source_ohm = 0.0;
    assert!(matches!(
        validate_route_config(&bad),
        Err(ReampError::InvalidImpedance {
            field: "source_ohm",
            ..
        })
    ));

    bad = sample_route();
    bad.impedance.cable_length_m = 500.0;
    assert!(matches!(
        validate_route_config(&bad),
        Err(ReampError::InvalidCableLength { .. })
    ));

    bad = sample_route();
    bad.pad_stage = PadStage::CustomDb(80.0);
    assert!(matches!(
        validate_route_config(&bad),
        Err(ReampError::InvalidPadAttenuation { .. })
    ));

    bad = sample_route();
    bad.mic_distance_cm = -1.0;
    assert!(matches!(
        validate_route_config(&bad),
        Err(ReampError::InvalidMicDistance { .. })
    ));

    bad = sample_route();
    bad.send_trim_db = 40.0;
    assert!(matches!(
        validate_route_config(&bad),
        Err(ReampError::InvalidSendTrim { .. })
    ));

    bad = sample_route();
    bad.return_gain_db = 90.0;
    assert!(matches!(
        validate_route_config(&bad),
        Err(ReampError::InvalidReturnGain { .. })
    ));
}

#[test]
fn router_spec_registry_alignment_and_gain_planning() {
    let mut spec = ReampRouterSpec::new();
    let mut route = sample_route();
    route.mic_distance_cm = 17.15;
    route.capture_path = CapturePathKind::MicOnCabinet;
    route.amp_load = AmpHeadLoadKind::SpeakerCabinet;

    assert!(spec.register_route(route.clone()).is_ok());
    assert_eq!(spec.route_count(), 1);
    assert!(spec.active_send_channels().contains(&3));
    assert!(spec.active_return_channels().contains(&5));

    assert!(matches!(
        spec.register_route(route.clone()),
        Err(ReampError::DuplicateRouteId { .. })
    ));

    let mut no_load_route = sample_route();
    no_load_route.route_id = "no-load-open-head".to_string();
    no_load_route.amp_load = AmpHeadLoadKind::OpenCircuit;
    assert_eq!(
        spec.register_route(no_load_route),
        Err(ReampError::UnsafeNoLoadRoute)
    );

    let gain = spec.plan_safe_return_gain_db("gtr-lead-reamp");
    assert_eq!(gain, Ok(18.0));

    let align = spec.compute_di_phase_alignment_samples("gtr-lead-reamp");
    assert_eq!(align, Ok(152));

    let all = spec.evaluate_all();
    assert!(all.is_ok());
    if let Ok(map) = all {
        assert_eq!(map.len(), 1);
    }

    assert!(spec.remove_route("gtr-lead-reamp").is_ok());
    assert_eq!(spec.route_count(), 0);
    assert!(spec.active_send_channels().is_empty());
    assert!(spec.active_return_channels().is_empty());
    assert!(matches!(
        spec.evaluate_route("gtr-lead-reamp"),
        Err(ReampError::RouteNotFound { .. })
    ));
}
