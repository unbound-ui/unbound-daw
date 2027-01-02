use super::*;

#[test]
fn default_51_plan_is_valid_and_deterministic() -> Result<(), LfeBassMgmtError> {
    let config = LfeBassManagementConfig::default_for_layout(BedLayoutKind::Surround51, 48_000);
    let plan_a = build_lfe_bass_management_plan(&config)?;
    let plan_b = build_lfe_bass_management_plan(&config)?;
    assert_eq!(plan_a, plan_b);
    assert_eq!(plan_a.routes.len(), 5);
    assert_eq!(plan_a.lfe_lpf_active_hz, Some(120.0));
    assert!((plan_a.lfe_direct_linear - 1.0).abs() < 1e-12);
    assert_eq!(plan_a.sub_polarity_sign, 1.0);
    assert!(plan_a.headroom_warning);
    assert!(plan_a.attenuation_scale_linear < 1.0);
    Ok(())
}

#[test]
fn all_bed_layouts_have_expected_channel_counts() {
    assert_eq!(BedLayoutKind::Stereo20.channel_count(), 2);
    assert!(!BedLayoutKind::Stereo20.has_lfe());
    assert_eq!(BedLayoutKind::Surround51.channel_count(), 6);
    assert_eq!(BedLayoutKind::Atmos712.channel_count(), 10);
    assert_eq!(BedLayoutKind::Atmos714.channel_count(), 12);
    assert_eq!(BedLayoutKind::Atmos914.channel_count(), 14);
    assert_eq!(BedLayoutKind::Atmos916.channel_count(), 16);
    assert!(BedLayoutKind::Atmos916.contains(SpeakerChannelId::Lw));
    assert!(BedLayoutKind::Atmos916.contains(SpeakerChannelId::Rtm));
}

#[test]
fn lr24_and_lr48_sum_flat_at_crossover() {
    for &topology in &[
        CrossoverTopology::LinkwitzRiley24,
        CrossoverTopology::LinkwitzRiley48,
    ] {
        let at_fc = evaluate_sum_flatness_error_db(80.0, 80.0, topology);
        assert!(at_fc.abs() < 1e-6);
        let lp_at_fc = crossover_magnitude_db_at(80.0, 80.0, topology, false);
        let hp_at_fc = crossover_magnitude_db_at(80.0, 80.0, topology, true);
        assert!((lp_at_fc - (-6.020_599_913_279_624)).abs() < 1e-6);
        assert!((hp_at_fc - (-6.020_599_913_279_624)).abs() < 1e-6);
    }
}

#[test]
fn butterworth_power_sum_is_flat_at_crossover() {
    let at_fc = evaluate_sum_flatness_error_db(80.0, 80.0, CrossoverTopology::Butterworth24);
    assert!(at_fc.abs() < 1e-6);
    assert!(!CrossoverTopology::Butterworth12.is_phase_coherent_sum());
    assert!(!CrossoverTopology::Butterworth24.is_phase_coherent_sum());
}

#[test]
fn cinema_plus_10db_applies_exact_gain_and_trim() -> Result<(), LfeBassMgmtError> {
    let mut config = LfeBassManagementConfig::default_for_layout(BedLayoutKind::Atmos714, 96_000);
    config.lfe_gain_standard = LfePlaybackGainStandard::CinemaPlus10Db;
    config.lfe_trim_db = -2.0;
    let plan = build_lfe_bass_management_plan(&config)?;
    let expected = db_to_linear(8.0);
    assert!((plan.lfe_direct_linear - expected).abs() < 1e-9);
    let warnings = audit_bass_management_config(&config);
    assert!(warnings.iter().any(|w| w.contains("+10 dB")));
    Ok(())
}

#[test]
fn lfe_send_phase_inversion_and_polarity_flip_work() -> Result<(), LfeBassMgmtError> {
    let mut config = LfeBassManagementConfig::default_for_layout(BedLayoutKind::Surround51, 48_000);
    config.channel_policies.insert(
        SpeakerChannelId::C,
        ChannelBassMgmtPolicy::large(SpeakerChannelId::C),
    );
    config.channel_sends.insert(
        SpeakerChannelId::C,
        ChannelLfeSendConfig {
            channel: SpeakerChannelId::C,
            send_enabled: true,
            send_gain_db: -6.0,
            pre_fader: true,
            phase_inverted: true,
        },
    );
    config.sub_polarity_inverted = true;
    let plan = build_lfe_bass_management_plan(&config)?;
    assert_eq!(plan.sub_polarity_sign, -1.0);
    assert!(plan.lfe_direct_linear < 0.0);
    let center = plan.routes.get(&SpeakerChannelId::C);
    assert!(center.is_some());
    if let Some(route) = center {
        assert!(route.lfe_send_linear < 0.0);
        assert!(route.combined_sub_linear > 0.0);
        assert!(route.lfe_send_pre_fader);
    }
    Ok(())
}

#[test]
fn stereo_layout_rejects_lfe_routing_and_allows_passthrough() -> Result<(), LfeBassMgmtError> {
    let clean = LfeBassManagementConfig::default_for_layout(BedLayoutKind::Stereo20, 48_000);
    let plan = build_lfe_bass_management_plan(&clean)?;
    assert_eq!(plan.lfe_direct_linear, 0.0);
    assert_eq!(plan.lfe_lpf_active_hz, None);

    let mut invalid = clean;
    invalid.channel_sends.insert(
        SpeakerChannelId::L,
        ChannelLfeSendConfig::enabled(SpeakerChannelId::L, 0.0, false),
    );
    let err = build_lfe_bass_management_plan(&invalid);
    assert_eq!(err, Err(LfeBassMgmtError::StereoLayoutHasNoLfeChannel));
    if let Err(e) = err {
        assert!(e.message_zh().contains("立体声 2.0"));
    }
    Ok(())
}

#[test]
fn validation_rejects_invalid_params_with_chinese_messages() {
    let mut bad_sr = LfeBassManagementConfig::default_for_layout(BedLayoutKind::Surround51, 22_050);
    assert!(matches!(
        build_lfe_bass_management_plan(&bad_sr),
        Err(LfeBassMgmtError::UnsupportedSampleRate { .. })
    ));

    bad_sr.sample_rate_hz = 48_000;
    bad_sr.global_crossover_hz = f64::NAN;
    assert!(matches!(
        build_lfe_bass_management_plan(&bad_sr),
        Err(LfeBassMgmtError::NonFiniteParameter { .. })
    ));

    bad_sr.global_crossover_hz = 30.0;
    assert!(matches!(
        build_lfe_bass_management_plan(&bad_sr),
        Err(LfeBassMgmtError::CrossoverOutOfRange { .. })
    ));

    bad_sr.global_crossover_hz = 80.0;
    bad_sr.lfe_lpf_hz = 250.0;
    assert!(matches!(
        build_lfe_bass_management_plan(&bad_sr),
        Err(LfeBassMgmtError::LfeLpfOutOfRange { .. })
    ));

    bad_sr.lfe_lpf_hz = 120.0;
    bad_sr.channel_sends.insert(
        SpeakerChannelId::Lfe,
        ChannelLfeSendConfig::disabled(SpeakerChannelId::Lfe),
    );
    assert_eq!(
        build_lfe_bass_management_plan(&bad_sr),
        Err(LfeBassMgmtError::LfeCannotRedirectToSelf)
    );
}

#[test]
fn validation_rejects_channel_outside_layout_and_delay_overflow() {
    let mut config = LfeBassManagementConfig::default_for_layout(BedLayoutKind::Surround51, 48_000);
    config.channel_sends.insert(
        SpeakerChannelId::Lw,
        ChannelLfeSendConfig::disabled(SpeakerChannelId::Lw),
    );
    assert!(matches!(
        build_lfe_bass_management_plan(&config),
        Err(LfeBassMgmtError::ChannelNotInLayout { .. })
    ));

    config.channel_sends.remove(&SpeakerChannelId::Lw);
    config.channel_policies.insert(
        SpeakerChannelId::L,
        ChannelBassMgmtPolicy {
            channel: SpeakerChannelId::L,
            size_mode: SpeakerSizeMode::Small,
            crossover_hz: 80.0,
            redirect_gain_db: 0.0,
            delay_compensation_ms: 80.0,
        },
    );
    assert!(matches!(
        build_lfe_bass_management_plan(&config),
        Err(LfeBassMgmtError::DelayOutOfRange { .. })
    ));
}

#[test]
fn biquad_coefficients_are_finite_and_normalized() {
    let lp = biquad_lowpass_coeffs(80.0, SQRT_HALF, 48_000);
    let hp = biquad_highpass_coeffs(80.0, SQRT_HALF, 48_000);
    assert!(lp.b0.is_finite() && lp.b1.is_finite() && lp.b2.is_finite());
    assert!(lp.a1.is_finite() && lp.a2.is_finite());
    assert!(hp.b0.is_finite() && hp.b1.is_finite() && hp.b2.is_finite());
    assert!(hp.a1.is_finite() && hp.a2.is_finite());
    assert!((lp.b0 - lp.b2).abs() < 1e-12);
    assert!((lp.b1 - 2.0 * lp.b0).abs() < 1e-12);
    assert!((hp.b0 - hp.b2).abs() < 1e-12);
    assert!((hp.b1 + 2.0 * hp.b0).abs() < 1e-12);
}

#[test]
fn bypass_and_solo_lfe_behave_as_specified() -> Result<(), LfeBassMgmtError> {
    let mut solo_cfg = LfeBassManagementConfig::default_for_layout(BedLayoutKind::Atmos916, 48_000);
    solo_cfg.solo_lfe_only = true;
    let solo_plan = build_lfe_bass_management_plan(&solo_cfg)?;
    assert!(solo_plan.routes.values().all(|r| !r.main_path_active));

    let mut bypass_cfg = solo_cfg;
    bypass_cfg.bypass_all = true;
    let bypass_plan = build_lfe_bass_management_plan(&bypass_cfg)?;
    assert_eq!(bypass_plan.lfe_lpf_active_hz, None);
    assert!(bypass_plan.routes.values().all(|r| r.main_hpf_hz.is_none()));
    assert!(
        bypass_plan
            .routes
            .values()
            .all(|r| r.combined_sub_linear == 0.0)
    );
    Ok(())
}

#[test]
fn sanitize_flushes_nan_inf_and_denormals() {
    assert_eq!(sanitize_f64(f64::NAN), 0.0);
    assert_eq!(sanitize_f64(f64::INFINITY), 0.0);
    assert_eq!(sanitize_f64(f64::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_f64(1e-25), 0.0);
    assert_eq!(sanitize_f64(-0.0), 0.0);
    assert_eq!(sanitize_f64(0.5), 0.5);
}

#[test]
fn delay_samples_match_sample_rate() -> Result<(), LfeBassMgmtError> {
    let mut config = LfeBassManagementConfig::default_for_layout(BedLayoutKind::Surround51, 48_000);
    config.channel_policies.insert(
        SpeakerChannelId::Ls,
        ChannelBassMgmtPolicy {
            channel: SpeakerChannelId::Ls,
            size_mode: SpeakerSizeMode::Small,
            crossover_hz: 80.0,
            redirect_gain_db: 0.0,
            delay_compensation_ms: 10.0,
        },
    );
    let plan = build_lfe_bass_management_plan(&config)?;
    let ls = plan.routes.get(&SpeakerChannelId::Ls);
    assert!(ls.is_some());
    if let Some(route) = ls {
        assert_eq!(route.main_delay_samples, 480);
        assert_eq!(route.sub_delay_samples, 480);
        assert!(route.group_delay_ms > 0.0);
    }
    Ok(())
}
