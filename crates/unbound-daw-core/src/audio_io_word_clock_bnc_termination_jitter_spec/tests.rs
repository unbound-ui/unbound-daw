use super::*;

fn make_device(
    id: &str,
    role: ClockNodeRole,
    termination: TerminationState,
    mode: WordClockMode,
    rate_hz: u32,
    jitter_ps: f64,
) -> ClockDeviceSpec {
    ClockDeviceSpec {
        id: id.to_string(),
        label: id.to_string(),
        role,
        termination,
        input_mode: mode,
        output_mode: mode,
        target_rate_hz: rate_hz,
        intrinsic_jitter_ps: jitter_ps,
        pll_lock_range_ppm: 50.0,
        accepts_base_rate_sync: true,
    }
}

fn make_link(
    from: &str,
    to: &str,
    length_m: f64,
    impedance: f64,
    mode: WordClockMode,
) -> ClockLinkSpec {
    ClockLinkSpec {
        from_id: from.to_string(),
        to_id: to.to_string(),
        cable_length_m: length_m,
        cable_impedance_ohm: impedance,
        mode,
    }
}

#[test]
fn star_distributor_valid_75ohm_passes() -> Result<(), WordClockError> {
    let spec = ClockTopologySpec {
        topology_kind: ClockTopologyKind::StarDistributor,
        target_sample_rate_hz: 96_000,
        devices: vec![
            make_device(
                "master",
                ClockNodeRole::Master,
                TerminationState::HighZ,
                WordClockMode::WordClock1x,
                96_000,
                12.0,
            ),
            make_device(
                "dist",
                ClockNodeRole::Distributor,
                TerminationState::Internal75Ohm,
                WordClockMode::WordClock1x,
                96_000,
                18.0,
            ),
            make_device(
                "adc_a",
                ClockNodeRole::Follower,
                TerminationState::Internal75Ohm,
                WordClockMode::WordClock1x,
                96_000,
                25.0,
            ),
            make_device(
                "dac_b",
                ClockNodeRole::Follower,
                TerminationState::External75OhmStub,
                WordClockMode::WordClock1x,
                96_000,
                22.0,
            ),
        ],
        links: vec![
            make_link("master", "dist", 2.0, 75.0, WordClockMode::WordClock1x),
            make_link("dist", "adc_a", 5.0, 75.0, WordClockMode::WordClock1x),
            make_link("dist", "dac_b", 6.0, 75.0, WordClockMode::WordClock1x),
        ],
        budget: JitterBudgetConfig::default(),
    };

    let report = validate_clock_topology(&spec)?;
    assert!(report.is_valid);
    assert_eq!(report.error_count(), 0);
    assert_eq!(report.warning_count(), 0);
    assert_eq!(report.master_id.as_deref(), Some("master"));
    assert!(report.max_propagation_delay_ns > 39.0 && report.max_propagation_delay_ns < 42.0);
    Ok(())
}

#[test]
fn star_missing_and_double_termination_detected() -> Result<(), WordClockError> {
    let spec = ClockTopologySpec {
        topology_kind: ClockTopologyKind::StarDistributor,
        target_sample_rate_hz: 48_000,
        devices: vec![
            make_device(
                "m",
                ClockNodeRole::Master,
                TerminationState::HighZ,
                WordClockMode::WordClock1x,
                48_000,
                10.0,
            ),
            make_device(
                "a",
                ClockNodeRole::Follower,
                TerminationState::HighZ,
                WordClockMode::WordClock1x,
                48_000,
                15.0,
            ),
            make_device(
                "b",
                ClockNodeRole::Follower,
                TerminationState::Double75Ohm,
                WordClockMode::WordClock1x,
                48_000,
                15.0,
            ),
        ],
        links: vec![
            make_link("m", "a", 3.0, 75.0, WordClockMode::WordClock1x),
            make_link("m", "b", 3.0, 75.0, WordClockMode::WordClock1x),
        ],
        budget: JitterBudgetConfig::default(),
    };

    let report = validate_clock_topology(&spec)?;
    assert!(!report.is_valid);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::MissingTermination)
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::DoubleTermination)
    );
    Ok(())
}

#[test]
fn daisy_chain_termination_rules_enforced() -> Result<(), WordClockError> {
    let spec = ClockTopologySpec {
        topology_kind: ClockTopologyKind::DaisyChain,
        target_sample_rate_hz: 48_000,
        devices: vec![
            make_device(
                "m",
                ClockNodeRole::Master,
                TerminationState::HighZ,
                WordClockMode::WordClock1x,
                48_000,
                10.0,
            ),
            make_device(
                "mid",
                ClockNodeRole::Follower,
                TerminationState::Internal75Ohm,
                WordClockMode::WordClock1x,
                48_000,
                20.0,
            ),
            make_device(
                "tail",
                ClockNodeRole::Follower,
                TerminationState::HighZ,
                WordClockMode::WordClock1x,
                48_000,
                20.0,
            ),
        ],
        links: vec![
            make_link("m", "mid", 1.5, 75.0, WordClockMode::WordClock1x),
            make_link("mid", "tail", 1.5, 75.0, WordClockMode::WordClock1x),
        ],
        budget: JitterBudgetConfig::default(),
    };

    let report = validate_clock_topology(&spec)?;
    assert!(!report.is_valid);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::IntermediateTermination)
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::MissingTermination)
    );

    let valid_spec = ClockTopologySpec {
        topology_kind: ClockTopologyKind::DaisyChain,
        target_sample_rate_hz: 48_000,
        devices: vec![
            make_device(
                "m",
                ClockNodeRole::Master,
                TerminationState::HighZ,
                WordClockMode::WordClock1x,
                48_000,
                10.0,
            ),
            make_device(
                "mid",
                ClockNodeRole::Follower,
                TerminationState::HighZ,
                WordClockMode::WordClock1x,
                48_000,
                20.0,
            ),
            make_device(
                "tail",
                ClockNodeRole::Follower,
                TerminationState::Internal75Ohm,
                WordClockMode::WordClock1x,
                48_000,
                20.0,
            ),
        ],
        links: vec![
            make_link("m", "mid", 1.5, 75.0, WordClockMode::WordClock1x),
            make_link("mid", "tail", 1.5, 75.0, WordClockMode::WordClock1x),
        ],
        budget: JitterBudgetConfig::default(),
    };

    let valid_report = validate_clock_topology(&valid_spec)?;
    assert!(valid_report.is_valid);
    assert_eq!(valid_report.error_count(), 0);
    Ok(())
}

#[test]
fn base_rate_and_superclock_frequencies_match() -> Result<(), WordClockError> {
    assert_eq!(
        WordClockMode::WordClock1x.wire_frequency_hz(96_000)?,
        96_000
    );
    assert_eq!(WordClockMode::BaseRate.wire_frequency_hz(96_000)?, 48_000);
    assert_eq!(WordClockMode::BaseRate.wire_frequency_hz(176_400)?, 44_100);
    assert_eq!(
        WordClockMode::Superclock256x.wire_frequency_hz(44_100)?,
        11_289_600
    );
    assert_eq!(
        WordClockMode::Superclock256x.wire_frequency_hz(48_000)?,
        12_288_000
    );
    assert_eq!(
        WordClockMode::Superclock256x.ratio_to_sample_rate(96_000)?,
        (256, 2)
    );
    Ok(())
}

#[test]
fn clock_mode_and_family_mismatch_detected() -> Result<(), WordClockError> {
    let mut bad_follower = make_device(
        "legacy",
        ClockNodeRole::Follower,
        TerminationState::Internal75Ohm,
        WordClockMode::BaseRate,
        44_100,
        20.0,
    );
    bad_follower.accepts_base_rate_sync = false;

    let spec = ClockTopologySpec {
        topology_kind: ClockTopologyKind::StarDistributor,
        target_sample_rate_hz: 96_000,
        devices: vec![
            make_device(
                "m",
                ClockNodeRole::Master,
                TerminationState::HighZ,
                WordClockMode::Superclock256x,
                96_000,
                10.0,
            ),
            bad_follower,
        ],
        links: vec![make_link("m", "legacy", 2.0, 75.0, WordClockMode::BaseRate)],
        budget: JitterBudgetConfig::default(),
    };

    let report = validate_clock_topology(&spec)?;
    assert!(!report.is_valid);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ClockModeMismatch)
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ClockFamilyMismatch)
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::UnsupportedBaseRateSync)
    );
    Ok(())
}

#[test]
fn clock_loop_cycle_detected() -> Result<(), WordClockError> {
    let spec = ClockTopologySpec {
        topology_kind: ClockTopologyKind::DaisyChain,
        target_sample_rate_hz: 48_000,
        devices: vec![
            make_device(
                "m",
                ClockNodeRole::Master,
                TerminationState::HighZ,
                WordClockMode::WordClock1x,
                48_000,
                10.0,
            ),
            make_device(
                "a",
                ClockNodeRole::Follower,
                TerminationState::HighZ,
                WordClockMode::WordClock1x,
                48_000,
                10.0,
            ),
            make_device(
                "b",
                ClockNodeRole::Follower,
                TerminationState::HighZ,
                WordClockMode::WordClock1x,
                48_000,
                10.0,
            ),
        ],
        links: vec![
            make_link("m", "a", 1.0, 75.0, WordClockMode::WordClock1x),
            make_link("a", "b", 1.0, 75.0, WordClockMode::WordClock1x),
            make_link("b", "a", 1.0, 75.0, WordClockMode::WordClock1x),
        ],
        budget: JitterBudgetConfig::default(),
    };

    let report = validate_clock_topology(&spec)?;
    assert!(!report.is_valid);
    assert_eq!(report.detected_cycles.len(), 1);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ClockLoopDetected)
    );
    Ok(())
}

#[test]
fn jitter_budget_and_impedance_warning_triggered() -> Result<(), WordClockError> {
    let spec = ClockTopologySpec {
        topology_kind: ClockTopologyKind::StarDistributor,
        target_sample_rate_hz: 48_000,
        devices: vec![
            make_device(
                "m",
                ClockNodeRole::Master,
                TerminationState::HighZ,
                WordClockMode::WordClock1x,
                48_000,
                420.0,
            ),
            make_device(
                "f",
                ClockNodeRole::Follower,
                TerminationState::Internal75Ohm,
                WordClockMode::WordClock1x,
                48_000,
                350.0,
            ),
        ],
        links: vec![make_link("m", "f", 40.0, 50.0, WordClockMode::WordClock1x)],
        budget: JitterBudgetConfig::default(),
    };

    let report = validate_clock_topology(&spec)?;
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::CableImpedanceMismatch)
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::CableTooLong)
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::JitterWarning)
    );
    Ok(())
}

#[test]
fn invalid_inputs_return_chinese_errors() {
    let err = WordClockMode::WordClock1x.wire_frequency_hz(45_000);
    assert!(matches!(
        err,
        Err(WordClockError::UnsupportedSampleRate { rate_hz: 45_000 })
    ));
    if let Err(e) = err {
        let msg = format!("{}", e);
        assert!(msg.contains("不支持"));
    }

    let empty_spec = ClockTopologySpec {
        topology_kind: ClockTopologyKind::StarDistributor,
        target_sample_rate_hz: 48_000,
        devices: Vec::new(),
        links: Vec::new(),
        budget: JitterBudgetConfig::default(),
    };
    let empty_err = validate_clock_topology(&empty_spec);
    assert!(matches!(empty_err, Err(WordClockError::EmptyDeviceList)));
}
