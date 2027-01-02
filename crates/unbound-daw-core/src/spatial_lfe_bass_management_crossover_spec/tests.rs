use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn canonical_spec_accessors_match_expected_bounds() {
    assert!(approx_eq(min_crossover_hz(), 40.0, 1.0e-9));
    assert!(approx_eq(max_crossover_hz(), 200.0, 1.0e-9));
    assert!(approx_eq(default_crossover_hz(), 80.0, 1.0e-9));
    assert!(approx_eq(lfe_brickwall_lpf_hz(), 120.0, 1.0e-9));
    assert!(approx_eq(lfe_calibration_gain_db(), 10.0, 1.0e-9));
    assert!(approx_eq(lr4_slope_db_per_oct(), 24.0, 1.0e-9));
    assert!(approx_eq(max_sub_headroom_ceiling_dbfs(), -0.1, 1.0e-9));
    assert_eq!(min_sample_rate_hz(), 44_100);
    assert_eq!(max_sample_rate_hz(), 192_000);
    assert!(approx_eq(coherent_phase_tolerance_deg(), 15.0, 1.0e-9));
    assert!(approx_eq(max_group_delay_mismatch_ms(), 5.0, 1.0e-9));
}

#[test]
fn speaker_layouts_define_exact_channel_counts_and_roles() {
    assert_eq!(SpeakerLayout::Surround51.total_channel_count(), 6);
    assert_eq!(SpeakerLayout::Surround71.total_channel_count(), 8);
    assert_eq!(SpeakerLayout::Atmos714.total_channel_count(), 12);
    assert_eq!(SpeakerLayout::Surround51.non_lfe_channels().len(), 5);
    assert_eq!(SpeakerLayout::Surround71.non_lfe_channels().len(), 7);
    assert_eq!(SpeakerLayout::Atmos714.non_lfe_channels().len(), 11);
    assert!(!SpeakerLayout::Surround51.has_height_channels());
    assert!(!SpeakerLayout::Surround71.has_height_channels());
    assert!(SpeakerLayout::Atmos714.has_height_channels());
    assert!(SpeakerLayout::Atmos714.contains_channel(ChannelRole::TopRearRight));
    assert!(!SpeakerLayout::Surround51.contains_channel(ChannelRole::RearLeft));
    assert!(ChannelRole::Lfe.is_lfe());
    assert!(ChannelRole::FrontLeft.is_front());
    assert!(ChannelRole::SideRight.is_surround());
    assert!(ChannelRole::TopFrontLeft.is_height());
    assert_eq!(ChannelRole::Lfe.code(), "LFE");
    assert_eq!(ChannelRole::TopRearLeft.display_name_zh(), "左后天空");
}

#[test]
fn standard_profiles_build_and_validate_across_all_layouts() {
    for layout in [
        SpeakerLayout::Surround51,
        SpeakerLayout::Surround71,
        SpeakerLayout::Atmos714,
    ] {
        let profile = BassManagementProfile::new_standard("test-layout", layout, 48_000).ok();
        assert!(profile.is_some());
        if let Some(p) = profile {
            assert!(p.validate().is_ok());
            assert_eq!(p.channels.len(), layout.total_channel_count());
            assert_eq!(
                p.small_channel_roles().len(),
                layout.non_lfe_channels().len()
            );
            assert!(p.large_channel_roles().is_empty());
        }
    }
}

#[test]
fn profile_rejects_invalid_name_and_sample_rate() {
    let bad_name = BassManagementProfile::new_standard("   ", SpeakerLayout::Surround51, 48_000);
    assert_eq!(
        bad_name.err(),
        Some(BassManagementError::InvalidProfileName)
    );

    let low_sr = BassManagementProfile::new_standard("sr-low", SpeakerLayout::Surround51, 32_000);
    assert_eq!(
        low_sr.err(),
        Some(BassManagementError::InvalidSampleRate(32_000))
    );

    let high_sr =
        BassManagementProfile::new_standard("sr-high", SpeakerLayout::Surround51, 384_000);
    assert_eq!(
        high_sr.err(),
        Some(BassManagementError::InvalidSampleRate(384_000))
    );
}

#[test]
fn lfe_channel_cannot_be_configured_as_small() {
    let mut profile =
        match BassManagementProfile::new_standard("lfe-guard", SpeakerLayout::Surround51, 48_000) {
            Ok(p) => p,
            Err(_) => return,
        };
    let res = profile.set_channel_size(ChannelRole::Lfe, SpeakerSize::Small);
    assert_eq!(res.err(), Some(BassManagementError::LfeCannotBeSmall));
}

#[test]
fn crossover_bounds_enforce_40hz_to_200hz() {
    let mut profile =
        match BassManagementProfile::new_standard("xo-bounds", SpeakerLayout::Surround71, 48_000) {
            Ok(p) => p,
            Err(_) => return,
        };
    assert!(profile.set_all_non_lfe_crossover_hz(40.0).is_ok());
    assert!(profile.set_all_non_lfe_crossover_hz(200.0).is_ok());
    assert_eq!(
        profile.set_all_non_lfe_crossover_hz(39.9).err(),
        Some(BassManagementError::InvalidCrossoverFrequency {
            channel: None,
            freq_hz: 39.9,
        })
    );
    assert_eq!(
        profile
            .set_channel_crossover_hz(ChannelRole::Center, 200.5)
            .err(),
        Some(BassManagementError::InvalidCrossoverFrequency {
            channel: Some(ChannelRole::Center),
            freq_hz: 200.5,
        })
    );
    assert_eq!(
        profile
            .set_channel_crossover_hz(ChannelRole::TopFrontLeft, 80.0)
            .err(),
        Some(BassManagementError::UnexpectedChannelForLayout {
            layout: SpeakerLayout::Surround71,
            channel: ChannelRole::TopFrontLeft,
        })
    );
}

#[test]
fn lfe_brickwall_and_plus_10db_calibration_constraints_hold() {
    let mut lfe = LfeBusConfig::default();
    assert!(lfe.validate().is_ok());
    assert!(approx_eq(lfe.effective_in_band_gain_db(), 10.0, 1.0e-6));

    lfe.lpf_cutoff_hz = 121.0;
    assert_eq!(
        lfe.validate().err(),
        Some(BassManagementError::InvalidLfeCutoffFrequency(121.0))
    );

    lfe.lpf_cutoff_hz = 120.0;
    lfe.filter_order = 5;
    assert_eq!(
        lfe.validate().err(),
        Some(BassManagementError::InvalidLfeFilterOrder(5))
    );

    lfe.filter_order = 8;
    lfe.calibration_gain_db = 0.0;
    assert_eq!(
        lfe.validate().err(),
        Some(BassManagementError::InvalidCalibrationGain {
            mode: LfeCalibrationMode::InBandPlus10dB,
            gain_db: 0.0,
        })
    );

    lfe.calibration_mode = LfeCalibrationMode::Off;
    assert!(lfe.validate().is_ok());
    lfe.enabled = false;
    assert!(lfe.effective_in_band_gain_db() <= -200.0);
}

#[test]
fn linkwitz_riley_4_sum_is_flat_and_minus_6db_at_crossover() {
    let pair = match LinkwitzRiley4FilterPair::design(80.0, 48_000) {
        Ok(p) => p,
        Err(_) => return,
    };
    let lp_db = match pair.lowpass_magnitude_db(80.0) {
        Ok(v) => v,
        Err(_) => return,
    };
    let hp_db = match pair.highpass_magnitude_db(80.0) {
        Ok(v) => v,
        Err(_) => return,
    };
    let sum_db = match pair.summed_magnitude_db(80.0) {
        Ok(v) => v,
        Err(_) => return,
    };
    let phase_diff = match pair.phase_difference_deg(80.0) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(approx_eq(lp_db, -6.02, 0.15));
    assert!(approx_eq(hp_db, -6.02, 0.15));
    assert!(approx_eq(sum_db, 0.0, 0.15));
    assert!(phase_diff.abs() < 1.0);

    for freq in [30.0, 60.0, 80.0, 120.0, 300.0] {
        let s = match pair.summed_magnitude_db(freq) {
            Ok(v) => v,
            Err(_) => return,
        };
        assert!(approx_eq(s, 0.0, 0.25));
    }

    let gd = match pair.estimate_group_delay_ms(80.0) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(gd > 0.0 && gd < 20.0);
}

#[test]
fn lfe_brickwall_chain_achieves_required_stopband_attenuation() {
    let chain = match LfeBrickwallFilterChain::design(120.0, 8, 48_000) {
        Ok(c) => c,
        Err(_) => return,
    };
    assert!(chain.meets_brickwall_stopband().unwrap_or(false));
    let passband_db = chain.magnitude_db(40.0).unwrap_or(-99.0);
    let stopband_240_db = chain.stopband_attenuation_db(240.0).unwrap_or(0.0);
    assert!(passband_db > -0.5);
    assert!(stopband_240_db >= 40.0);

    let invalid = LfeBrickwallFilterChain::design(150.0, 8, 48_000);
    assert_eq!(
        invalid.err(),
        Some(BassManagementError::InvalidLfeCutoffFrequency(150.0))
    );
}

#[test]
fn routing_table_handles_large_small_lfe_and_double_bass() {
    let mut profile = match BassManagementProfile::new_standard(
        "routing-test",
        SpeakerLayout::Surround51,
        48_000,
    ) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert!(
        profile
            .set_channel_size(ChannelRole::FrontLeft, SpeakerSize::Large)
            .is_ok()
    );
    assert!(
        profile
            .set_channel_size(ChannelRole::FrontRight, SpeakerSize::Large)
            .is_ok()
    );
    if let Some(fl) = profile.channels.get_mut(&ChannelRole::FrontLeft) {
        fl.double_bass_enabled = true;
    }

    let table = profile.build_routing_table();
    assert_eq!(table.len(), 6);
    assert_eq!(
        table.get(&ChannelRole::FrontLeft).map(|d| d.target),
        Some(RoutingTarget::SubAndMainDoubleBass)
    );
    assert_eq!(
        table.get(&ChannelRole::FrontRight).map(|d| d.target),
        Some(RoutingTarget::DirectMainOnly)
    );
    assert_eq!(
        table.get(&ChannelRole::Center).map(|d| d.target),
        Some(RoutingTarget::CrossoverSplit)
    );
    assert_eq!(
        table.get(&ChannelRole::Lfe).map(|d| d.target),
        Some(RoutingTarget::LfeDedicatedSub)
    );
}

#[test]
fn phase_coherence_detects_alignment_drift_cancellation_and_inversion() {
    let mut profile = match BassManagementProfile::new_standard(
        "phase-test",
        SpeakerLayout::Surround51,
        48_000,
    ) {
        Ok(p) => p,
        Err(_) => return,
    };
    let aligned = evaluate_phase_coherence(&profile, 80.0);
    assert_eq!(
        aligned.ok().map(|r| r.risk_level),
        Some(PhaseRiskLevel::Aligned)
    );

    profile.subwoofer.phase_deg = 40.0;
    let drift = evaluate_phase_coherence(&profile, 80.0);
    assert_eq!(
        drift.ok().map(|r| r.risk_level),
        Some(PhaseRiskLevel::MildDrift)
    );

    profile.subwoofer.phase_deg = 120.0;
    let cancel = evaluate_phase_coherence(&profile, 80.0);
    assert_eq!(
        cancel.ok().map(|r| r.risk_level),
        Some(PhaseRiskLevel::SevereCancellation)
    );

    profile.subwoofer.phase_deg = 0.0;
    profile.lfe.polarity = PolarityState::Inverted;
    let inv = evaluate_phase_coherence(&profile, 80.0);
    assert_eq!(
        inv.ok().map(|r| r.risk_level),
        Some(PhaseRiskLevel::PolarityInverted)
    );
}

#[test]
fn headroom_budget_computes_overload_and_recommended_trim() {
    let mut profile =
        match BassManagementProfile::new_standard("headroom-test", SpeakerLayout::Atmos714, 48_000)
        {
            Ok(p) => p,
            Err(_) => return,
        };
    profile.reference_signal_dbfs = -12.0;
    profile.summing_mode = SummingMode::VoltageCoherent;

    let report = match calculate_headroom_budget(&profile) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(report.small_channel_count, 11);
    assert!(report.combined_coherent_dbfs > report.combined_uncorrelated_dbfs);
    assert_eq!(report.severity, HeadroomSeverity::CriticalClip);
    assert!(report.recommended_trim_db < 0.0);

    profile.reference_signal_dbfs = -30.0;
    profile.summing_mode = SummingMode::PowerUncorrelated;
    let safe = match calculate_headroom_budget(&profile) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(safe.severity, HeadroomSeverity::Nominal);
    assert!(approx_eq(safe.recommended_trim_db, 0.0, 1.0e-9));
}

#[test]
fn delay_alignment_recommendation_aligns_all_channels() {
    let mut profile = match BassManagementProfile::new_standard(
        "delay-test",
        SpeakerLayout::Surround51,
        48_000,
    ) {
        Ok(p) => p,
        Err(_) => return,
    };
    if let Some(c) = profile.channels.get_mut(&ChannelRole::Center) {
        c.delay_ms = 2.0;
    }
    profile.lfe.delay_ms = 6.0;
    profile.subwoofer.delay_ms = 3.0;

    let rec = match recommend_delay_alignment(&profile) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(approx_eq(rec.target_delay_ms, 9.0, 1.0e-6));
    assert!(approx_eq(rec.lfe_delay_ms, 6.0, 1.0e-6));
    assert_eq!(rec.per_channel_delay_ms.len(), 5);
    assert!(approx_eq(
        *rec.per_channel_delay_ms
            .get(&ChannelRole::Center)
            .unwrap_or(&0.0),
        9.0,
        1.0e-6
    ));
}

#[test]
fn compliance_audit_reports_clean_and_violation_cases() {
    let clean = match BassManagementPresetKind::DolbyAtmos714Reference.build(48_000) {
        Ok(p) => p,
        Err(_) => return,
    };
    let clean_report = match audit_bass_management_profile(&clean) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(clean_report.error_count, 0);
    assert_eq!(clean_report.status, ComplianceStatus::Compliant);

    let mut bad = clean;
    bad.topology = CrossoverTopology::Butterworth2;
    bad.subwoofer.limiter_enabled = false;
    bad.lfe.polarity = PolarityState::Inverted;
    let bad_report = match audit_bass_management_profile(&bad) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(bad_report.status, ComplianceStatus::Rejected);
    assert!(bad_report.error_count >= 1);
    assert!(bad_report.warning_count >= 3);
}

#[test]
fn registry_supports_crud_mute_and_batch_audit() {
    let mut reg = BassManagementRegistry::new();
    assert!(reg.is_empty());

    let p1 = match BassManagementPresetKind::Cinema51Small80Hz.build(48_000) {
        Ok(p) => p,
        Err(_) => return,
    };
    let p2 = match BassManagementPresetKind::Music71LargeFronts.build(96_000) {
        Ok(p) => p,
        Err(_) => return,
    };
    let name1 = p1.name.clone();
    assert!(reg.register(p1.clone()).is_ok());
    assert_eq!(
        reg.register(p1).err(),
        Some(BassManagementError::DuplicateProfileName(name1.clone()))
    );
    assert!(reg.register(p2).is_ok());
    assert_eq!(reg.len(), 2);

    reg.set_channel_muted(ChannelRole::Lfe, true);
    assert!(reg.is_channel_muted(ChannelRole::Lfe));
    reg.set_channel_muted(ChannelRole::Lfe, false);
    assert!(!reg.is_channel_muted(ChannelRole::Lfe));

    let audits = match reg.audit_all() {
        Ok(a) => a,
        Err(_) => return,
    };
    assert_eq!(audits.len(), 2);
    assert!(reg.get(&name1).is_ok());
    assert!(reg.remove(&name1).is_ok());
    assert_eq!(
        reg.get(&name1).err(),
        Some(BassManagementError::ProfileNotFound(name1))
    );
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errs = [
        BassManagementError::InvalidProfileName,
        BassManagementError::InvalidSampleRate(22_050),
        BassManagementError::InvalidLfeCutoffFrequency(180.0),
        BassManagementError::LfeCannotBeSmall,
        BassManagementError::InvalidFilterDenominator,
    ];
    for err in errs {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

#[test]
fn preset_builders_cover_all_five_reference_presets() {
    for preset in [
        BassManagementPresetKind::DolbyAtmos714Reference,
        BassManagementPresetKind::Cinema51Small80Hz,
        BassManagementPresetKind::Music71LargeFronts,
        BassManagementPresetKind::Broadcast51Compact,
        BassManagementPresetKind::SmallStudio714Tight,
    ] {
        let built = match preset.build(48_000) {
            Ok(p) => p,
            Err(_) => return,
        };
        assert!(built.validate().is_ok());
    }
}
