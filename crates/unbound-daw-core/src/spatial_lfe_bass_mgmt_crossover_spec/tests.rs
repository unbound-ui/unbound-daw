use super::{
    BassManagementConfig, BassMgmtChannelConfig, BassMgmtError, BassMgmtErrorKind, ChannelRole,
    CrossoverSpec, CrossoverTopology, LfeGainCompensationMode, LfeMonitoringSpec,
    RedirectSummingStage, SpeakerSize, SurroundLayout, audit_bass_management_batch,
    build_bass_management_plan, compute_lowpass_magnitude_db,
    compute_redirect_summing_attenuation_db, db_to_linear, linear_to_db, validate_crossover_spec,
    validate_lfe_monitoring_spec, verify_lfe_compensation_balance,
};

#[test]
fn layout_channel_counts_and_lfe_presence() {
    assert_eq!(SurroundLayout::Stereo20.channel_count(), 2);
    assert!(!SurroundLayout::Stereo20.has_lfe());
    assert_eq!(SurroundLayout::Surround51.channel_count(), 6);
    assert!(SurroundLayout::Surround51.has_lfe());
    assert_eq!(SurroundLayout::Atmos712.channel_count(), 10);
    assert_eq!(SurroundLayout::Atmos714.channel_count(), 12);
    assert_eq!(SurroundLayout::Atmos914.channel_count(), 14);
    assert_eq!(SurroundLayout::Atmos916.channel_count(), 16);
}

#[test]
fn standard_714_bass_management_plan_balances_plus_10db_lfe() {
    let cfg = BassManagementConfig::default_for_layout(SurroundLayout::Atmos714, 48_000.0);
    let plan = match build_bass_management_plan(&cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "unexpected error: {e}");
            return;
        }
    };
    assert_eq!(plan.active_redirect_channels.len(), 11);
    assert!(plan.large_bypass_channels.is_empty());
    assert!((plan.lfe_effective_gain_db - 10.0).abs() < 1e-6);
    assert!((plan.redirect_bus_gain_db + 10.0).abs() < 1e-6);
    assert!(verify_lfe_compensation_balance(&plan, cfg.summing_stage, 1e-6).is_ok());

    let c_route = match plan.routes.get(&ChannelRole::C) {
        Some(r) => r,
        None => {
            assert!(false, "missing C route");
            return;
        }
    };
    assert!(c_route.highpass_to_self);
    assert!(c_route.lowpass_to_sub);
    assert!((c_route.crossover_hz - 80.0).abs() < 1e-6);

    let lfe_route = match plan.routes.get(&ChannelRole::Lfe) {
        Some(r) => r,
        None => {
            assert!(false, "missing LFE route");
            return;
        }
    };
    assert!(!lfe_route.highpass_to_self);
    assert!(!lfe_route.lowpass_to_sub);
}

#[test]
fn post_boost_summing_stage_uses_unity_redirect_gain() {
    let mut cfg = BassManagementConfig::default_for_layout(SurroundLayout::Surround51, 48_000.0);
    cfg.summing_stage = RedirectSummingStage::PostLfePlus10Boost;
    let plan = match build_bass_management_plan(&cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "unexpected error: {e}");
            return;
        }
    };
    assert!((plan.redirect_bus_gain_db - 0.0).abs() < 1e-6);
    assert!(verify_lfe_compensation_balance(&plan, cfg.summing_stage, 1e-6).is_ok());
    let atten = compute_redirect_summing_attenuation_db(
        RedirectSummingStage::PostLfePlus10Boost,
        &cfg.lfe_spec,
    );
    assert_eq!(atten, Ok(0.0));
}

#[test]
fn crossover_and_lfe_lowpass_validation_rejects_invalid_inputs() {
    let mut bad_freq = CrossoverSpec::standard_80hz(48_000.0);
    bad_freq.frequency_hz = 250.0;
    assert_eq!(
        validate_crossover_spec(&bad_freq).err().map(|e| e.kind()),
        Some(BassMgmtErrorKind::CrossoverOutOfRange)
    );

    let mut bad_lfe = CrossoverSpec::standard_80hz(48_000.0);
    bad_lfe.lfe_lowpass_hz = 180.0;
    assert_eq!(
        validate_crossover_spec(&bad_lfe).err().map(|e| e.kind()),
        Some(BassMgmtErrorKind::LfeLowpassOutOfRange)
    );

    let mut nan_freq = CrossoverSpec::standard_80hz(48_000.0);
    nan_freq.frequency_hz = f64::NAN;
    assert_eq!(
        validate_crossover_spec(&nan_freq).err().map(|e| e.kind()),
        Some(BassMgmtErrorKind::NonFiniteValue)
    );

    let mut bad_sr = CrossoverSpec::standard_80hz(4_000.0);
    bad_sr.frequency_hz = 80.0;
    assert_eq!(
        validate_crossover_spec(&bad_sr).err().map(|e| e.kind()),
        Some(BassMgmtErrorKind::InvalidSampleRate)
    );
}

#[test]
fn lfe_redirect_and_stereo_redirect_are_forbidden() {
    let mut cfg = BassManagementConfig::default_for_layout(SurroundLayout::Surround51, 48_000.0);
    if let Some(lfe) = cfg.channels.get_mut(&ChannelRole::Lfe) {
        lfe.redirect_enabled = true;
    }
    assert_eq!(
        build_bass_management_plan(&cfg),
        Err(BassMgmtError::LfeRedirectForbidden)
    );

    let stereo = BassManagementConfig::default_for_layout(SurroundLayout::Stereo20, 48_000.0);
    assert_eq!(
        build_bass_management_plan(&stereo),
        Err(BassMgmtError::StereoNoLfeTarget)
    );
}

#[test]
fn large_speakers_bypass_redirection_and_deterministic_fingerprint() {
    let mut cfg1 = BassManagementConfig::default_for_layout(SurroundLayout::Surround51, 48_000.0);
    cfg1.channels.insert(
        ChannelRole::L,
        BassMgmtChannelConfig::large_full_range(ChannelRole::L),
    );
    cfg1.channels.insert(
        ChannelRole::R,
        BassMgmtChannelConfig::large_full_range(ChannelRole::R),
    );
    let plan1 = match build_bass_management_plan(&cfg1) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "unexpected error: {e}");
            return;
        }
    };
    let plan2 = match build_bass_management_plan(&cfg1) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "unexpected error: {e}");
            return;
        }
    };
    assert_eq!(plan1.active_redirect_channels.len(), 3);
    assert!(plan1.large_bypass_channels.contains(&ChannelRole::L));
    assert!(plan1.large_bypass_channels.contains(&ChannelRole::R));
    assert_eq!(plan1.fingerprint_fnv1a64, plan2.fingerprint_fnv1a64);
}

#[test]
fn analytic_crossover_magnitude_and_db_conversions() {
    let lr4_at_fc =
        match compute_lowpass_magnitude_db(80.0, 80.0, CrossoverTopology::LinkwitzRiley4) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "unexpected error: {e}");
                return;
            }
        };
    assert!((lr4_at_fc + 6.0205999).abs() < 1e-4);

    let bw2_at_fc = match compute_lowpass_magnitude_db(80.0, 80.0, CrossoverTopology::Butterworth2)
    {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "unexpected error: {e}");
            return;
        }
    };
    assert!((bw2_at_fc + 3.0102999).abs() < 1e-4);

    let lin = match db_to_linear(-10.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "unexpected error: {e}");
            return;
        }
    };
    assert!((lin - 0.316227766).abs() < 1e-6);
    let back_db = match linear_to_db(lin) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "unexpected error: {e}");
            return;
        }
    };
    assert!((back_db + 10.0).abs() < 1e-5);
}

#[test]
fn batch_audit_and_lfe_monitoring_validation() {
    let ok_cfg = BassManagementConfig::default_for_layout(SurroundLayout::Atmos916, 96_000.0);
    let mut bad_cfg =
        BassManagementConfig::default_for_layout(SurroundLayout::Surround51, 48_000.0);
    bad_cfg.lfe_spec = LfeMonitoringSpec {
        mode: LfeGainCompensationMode::CustomTrimDb(20.0),
        headroom_trim_db: 0.0,
        limiter_ceiling_dbfs: -1.0,
        sub_alignment_delay_ms: 0.0,
    };
    assert_eq!(
        validate_lfe_monitoring_spec(&bad_cfg.lfe_spec)
            .err()
            .map(|e| e.kind()),
        Some(BassMgmtErrorKind::CompensationOutOfRange)
    );

    let mut bad_trim_cfg =
        BassManagementConfig::default_for_layout(SurroundLayout::Surround51, 48_000.0);
    if let Some(c) = bad_trim_cfg.channels.get_mut(&ChannelRole::C) {
        c.size = SpeakerSize::Small;
        c.redirect_trim_db = -30.0;
    }

    let report = audit_bass_management_batch(&[ok_cfg, bad_cfg, bad_trim_cfg]);
    assert_eq!(report.total_configs, 3);
    assert_eq!(report.passed_configs, 1);
    assert_eq!(report.failed_configs, 2);
    assert_eq!(
        report
            .error_counts
            .get(&BassMgmtErrorKind::CompensationOutOfRange),
        Some(&1)
    );
    assert_eq!(
        report.error_counts.get(&BassMgmtErrorKind::TrimOutOfRange),
        Some(&1)
    );
    for (_, err) in &report.failures {
        assert!(!err.message_zh().is_empty());
        assert_eq!(err.to_string(), err.message_zh());
    }
}
