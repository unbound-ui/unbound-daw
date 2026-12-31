use super::*;

#[test]
fn recommended_presets_validate_for_all_layouts() {
    for layout in [
        SpeakerLayout::Surround21,
        SpeakerLayout::Surround51,
        SpeakerLayout::Atmos714,
    ] {
        let spec = BassMgmtSpec::recommended_preset(layout, 48_000);
        let report = spec.validate();
        assert!(report.is_ok());
        if let Ok(r) = report {
            assert_eq!(r.redirected_channel_count, layout.main_channel_count());
            assert!(r.has_active_lfe);
            assert!(r.is_clip_safe);
            assert_eq!(r.recommended_trim_db, 0.0);
        }
    }
}

#[test]
fn linkwitz_riley_pivot_response_is_minus_six_db() {
    let crossover = LinkwitzRileyCrossoverSpec::recommended(48_000);
    assert!(crossover.is_recommended_reference());

    let lp = crossover.magnitude_response_db(80.0, false);
    let hp = crossover.magnitude_response_db(80.0, true);
    assert!(lp.is_ok());
    assert!(hp.is_ok());
    if let (Ok(lp_db), Ok(hp_db)) = (lp, hp) {
        let expected = -6.020_599_913_279_624;
        assert!((lp_db - expected).abs() < 1e-4);
        assert!((hp_db - expected).abs() < 1e-4);
        let sum_linear = db_to_linear(lp_db) + db_to_linear(hp_db);
        assert!((linear_to_db(sum_linear)).abs() < 1e-4);
    }
}

#[test]
fn linkwitz_riley_rejects_invalid_pivot_and_sample_rate() {
    let low_pivot = LinkwitzRileyCrossoverSpec {
        pivot_hz: 20.0,
        ..LinkwitzRileyCrossoverSpec::recommended(48_000)
    };
    let err = low_pivot.validate();
    assert!(matches!(
        err,
        Err(BassMgmtError::CrossoverOutOfRange { .. })
    ));
    if let Err(e) = err {
        assert!(e.message_zh().contains("分频支点频率"));
    }

    let high_pivot = LinkwitzRileyCrossoverSpec {
        pivot_hz: 240.0,
        ..LinkwitzRileyCrossoverSpec::recommended(48_000)
    };
    assert!(matches!(
        high_pivot.validate(),
        Err(BassMgmtError::CrossoverOutOfRange { .. })
    ));

    let bad_rate = LinkwitzRileyCrossoverSpec::recommended(8_000);
    assert!(matches!(
        bad_rate.validate(),
        Err(BassMgmtError::InvalidSampleRate { .. })
    ));

    let nan_pivot = LinkwitzRileyCrossoverSpec {
        pivot_hz: f64::NAN,
        ..LinkwitzRileyCrossoverSpec::recommended(48_000)
    };
    assert!(matches!(
        nan_pivot.validate(),
        Err(BassMgmtError::NonFiniteParameter { .. })
    ));
}

#[test]
fn lfe_low_pass_validation() {
    let too_high = LinkwitzRileyCrossoverSpec {
        lfe_low_pass_enabled: true,
        lfe_low_pass_hz: 180.0,
        ..LinkwitzRileyCrossoverSpec::recommended(96_000)
    };
    assert!(matches!(
        too_high.validate(),
        Err(BassMgmtError::LfeLowPassOutOfRange { .. })
    ));

    let disabled = LinkwitzRileyCrossoverSpec {
        lfe_low_pass_enabled: false,
        lfe_low_pass_hz: 250.0,
        ..LinkwitzRileyCrossoverSpec::recommended(96_000)
    };
    assert!(disabled.validate().is_ok());
}

#[test]
fn lfe_plus_10db_calibration_checks() {
    let std_cal = LfeCalibrationSpec::standard_plus_10db();
    assert!(std_cal.validate().is_ok());
    assert!((std_cal.effective_gain_db() - 10.0).abs() < 1e-9);
    assert!((std_cal.effective_gain_linear() - 3.162_277_660_168_379_5).abs() < 1e-6);

    let drifted = LfeCalibrationSpec {
        fine_trim_db: 1.5,
        ..LfeCalibrationSpec::standard_plus_10db()
    };
    let err = drifted.validate();
    assert!(matches!(
        err,
        Err(BassMgmtError::LfeCalibrationMismatch { .. })
    ));
    if let Err(e) = err {
        assert!(e.message_zh().contains("LFE 监听校准增益偏离标准"));
    }

    let over_limit = LfeCalibrationSpec {
        fine_trim_db: 4.0,
        strict_calibration_check: false,
        ..LfeCalibrationSpec::standard_plus_10db()
    };
    assert!(matches!(
        over_limit.validate(),
        Err(BassMgmtError::LfeGainOutOfRange { .. })
    ));
}

#[test]
fn routing_validation_for_21_51_714() {
    let mut table_51 = BassRoutingTable::default_for_layout(SpeakerLayout::Surround51);
    assert!(table_51.validate().is_ok());

    table_51.routes.remove(&BassChannelId::C);
    assert!(matches!(
        table_51.validate(),
        Err(BassMgmtError::MissingChannelRoute {
            channel: BassChannelId::C,
            layout: SpeakerLayout::Surround51
        })
    ));

    let mut table_21 = BassRoutingTable::default_for_layout(SpeakerLayout::Surround21);
    table_21.routes.insert(
        BassChannelId::Ltf,
        ChannelRouteRule {
            channel: BassChannelId::Ltf,
            target: BassRouteTarget::RedirectToSubwoofer,
            send_trim_db: 0.0,
        },
    );
    assert!(matches!(
        table_21.validate(),
        Err(BassMgmtError::UnexpectedChannelForLayout {
            channel: BassChannelId::Ltf,
            layout: SpeakerLayout::Surround21
        })
    ));

    let mut bad_lfe = BassRoutingTable::default_for_layout(SpeakerLayout::Atmos714);
    bad_lfe.routes.insert(
        BassChannelId::Lfe,
        ChannelRouteRule {
            channel: BassChannelId::Lfe,
            target: BassRouteTarget::MainSpeaker,
            send_trim_db: 0.0,
        },
    );
    assert!(matches!(
        bad_lfe.validate(),
        Err(BassMgmtError::InvalidLfeRouteTarget {
            target: BassRouteTarget::MainSpeaker
        })
    ));

    let mut bad_main = BassRoutingTable::default_for_layout(SpeakerLayout::Atmos714);
    bad_main.routes.insert(
        BassChannelId::L,
        ChannelRouteRule {
            channel: BassChannelId::L,
            target: BassRouteTarget::LfeDirectToSubwoofer,
            send_trim_db: 0.0,
        },
    );
    assert!(matches!(
        bad_main.validate(),
        Err(BassMgmtError::InvalidMainRouteTarget {
            channel: BassChannelId::L,
            target: BassRouteTarget::LfeDirectToSubwoofer
        })
    ));
}

#[test]
fn summing_budget_detects_clip_and_allows_auto_trim() {
    let routing = BassRoutingTable::default_for_layout(SpeakerLayout::Atmos714);
    let cal = LfeCalibrationSpec::standard_plus_10db();
    let hot_budget = LowFreqSummingBudget {
        summing_mode: SummingMode::CoherentInPhase,
        correlation_rho: 1.0,
        main_nominal_peak_dbfs: -6.0,
        lfe_nominal_peak_dbfs: -6.0,
        ceiling_dbfs: -0.1,
        auto_trim_enabled: false,
    };

    let err = hot_budget.evaluate(&routing, &cal);
    assert!(matches!(
        err,
        Err(BassMgmtError::SubwooferSummingClip { .. })
    ));
    if let Err(e) = err {
        assert!(e.message_zh().contains("超出安全上限"));
    }

    let auto_trim_budget = LowFreqSummingBudget {
        auto_trim_enabled: true,
        ..hot_budget
    };
    let report = auto_trim_budget.evaluate(&routing, &cal);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.is_clip_safe);
        assert!(r.recommended_trim_db > 0.0);
        assert!(r.headroom_margin_db < 0.0);
    }
}

#[test]
fn hybrid_correlation_mode_bounds_and_monotonicity() {
    let routing = BassRoutingTable::default_for_layout(SpeakerLayout::Surround51);
    let cal = LfeCalibrationSpec::standard_plus_10db();

    let bad_rho = LowFreqSummingBudget {
        summing_mode: SummingMode::HybridCorrelation,
        correlation_rho: 1.2,
        ..LowFreqSummingBudget::conservative_default()
    };
    assert!(matches!(
        bad_rho.evaluate(&routing, &cal),
        Err(BassMgmtError::InvalidCorrelationFactor { .. })
    ));

    let low = LowFreqSummingBudget {
        summing_mode: SummingMode::HybridCorrelation,
        correlation_rho: 0.0,
        auto_trim_enabled: true,
        ..LowFreqSummingBudget::conservative_default()
    }
    .evaluate(&routing, &cal);
    let high = LowFreqSummingBudget {
        summing_mode: SummingMode::HybridCorrelation,
        correlation_rho: 1.0,
        auto_trim_enabled: true,
        ..LowFreqSummingBudget::conservative_default()
    }
    .evaluate(&routing, &cal);

    assert!(low.is_ok());
    assert!(high.is_ok());
    if let (Ok(r_low), Ok(r_high)) = (low, high) {
        assert!(r_high.estimated_sub_peak_dbfs > r_low.estimated_sub_peak_dbfs);
    }
}

#[test]
fn bypass_lfe_removes_lfe_contribution() {
    let mut routing = BassRoutingTable::default_for_layout(SpeakerLayout::Surround21);
    routing.routes.insert(
        BassChannelId::Lfe,
        ChannelRouteRule {
            channel: BassChannelId::Lfe,
            target: BassRouteTarget::Bypassed,
            send_trim_db: 0.0,
        },
    );
    let cal = LfeCalibrationSpec::standard_plus_10db();
    let budget = LowFreqSummingBudget::conservative_default();
    let report = budget.evaluate(&routing, &cal);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(!r.has_active_lfe);
        assert_eq!(r.lfe_linear_with_cal, 0.0);
        assert_eq!(r.redirected_channel_count, 2);
    }
}

#[test]
fn all_error_variants_format_in_chinese() {
    let errors = [
        BassMgmtError::InvalidSampleRate {
            sample_rate_hz: 11_025,
        },
        BassMgmtError::NonFiniteParameter {
            field_zh: "分频支点频率",
        },
        BassMgmtError::CrossoverOutOfRange {
            pivot_hz: 30.0,
            min_hz: 40.0,
            max_hz: 160.0,
        },
        BassMgmtError::CrossoverExceedsNyquist {
            pivot_hz: 160.0,
            safe_limit_hz: 150.0,
        },
        BassMgmtError::LfeLowPassOutOfRange {
            cutoff_hz: 200.0,
            min_hz: 60.0,
            max_hz: 120.0,
        },
        BassMgmtError::LfeGainOutOfRange {
            gain_db: 18.0,
            min_db: -24.0,
            max_db: 12.0,
        },
        BassMgmtError::LfeCalibrationMismatch {
            expected_db: 10.0,
            actual_db: 6.0,
            tolerance_db: 0.5,
        },
        BassMgmtError::MissingChannelRoute {
            channel: BassChannelId::Ls,
            layout: SpeakerLayout::Surround51,
        },
        BassMgmtError::UnexpectedChannelForLayout {
            channel: BassChannelId::Rtr,
            layout: SpeakerLayout::Surround51,
        },
        BassMgmtError::InvalidLfeRouteTarget {
            target: BassRouteTarget::BothMainAndSubwoofer,
        },
        BassMgmtError::InvalidMainRouteTarget {
            channel: BassChannelId::R,
            target: BassRouteTarget::LfeDirectToSubwoofer,
        },
        BassMgmtError::SendTrimOutOfRange {
            channel: BassChannelId::C,
            trim_db: 12.0,
        },
        BassMgmtError::InvalidCorrelationFactor { rho: -0.2 },
        BassMgmtError::SubwooferSummingClip {
            peak_dbfs: 3.5,
            ceiling_dbfs: -0.1,
            required_trim_db: 3.6,
        },
    ];

    for err in &errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
        assert_eq!(err.to_string(), msg);
    }
}
