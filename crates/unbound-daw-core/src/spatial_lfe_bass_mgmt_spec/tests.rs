use super::{
    BassChannelMode, BassMgmtConfig, BassMgmtError, BassMgmtRoutingPlan, BassMgmtSession,
    BedLayout, BiquadCoeffs, ConfigChangeKind, CrossoverSlope, LfeGainPreset, Lr4CrossoverSpec,
    Polarity, SpeakerChannel, SubDelaySpec,
};

#[test]
fn bed_layout_counts_and_lfe_flags() {
    let cases = [
        (BedLayout::Stereo20, 2, false),
        (BedLayout::Surround51, 6, true),
        (BedLayout::Atmos712, 10, true),
        (BedLayout::Atmos714, 12, true),
        (BedLayout::Atmos914, 14, true),
        (BedLayout::Atmos916, 16, true),
    ];
    for (layout, expected_len, expected_lfe) in cases {
        assert_eq!(layout.channel_count(), expected_len);
        assert_eq!(layout.has_lfe(), expected_lfe);
        assert!(!layout.label().is_empty());
        assert_eq!(
            layout.channels().contains(&SpeakerChannel::Lfe),
            expected_lfe
        );
    }
    assert!(SpeakerChannel::Ltf.is_height());
    assert!(SpeakerChannel::Rtm.is_height());
    assert!(!SpeakerChannel::Lw.is_height());
    assert!(SpeakerChannel::Lfe.is_lfe());
    assert_eq!(SpeakerChannel::Lfe.code(), "LFE");
    assert_eq!(SpeakerChannel::Rw.code(), "Rw");
}

#[test]
fn crossover_slope_metrics() {
    assert_eq!(CrossoverSlope::Lr2_12dB.order(), 2);
    assert_eq!(CrossoverSlope::Lr2_12dB.db_per_octave(), 12);
    assert_eq!(CrossoverSlope::Lr2_12dB.section_count(), 1);
    assert_eq!(CrossoverSlope::Lr2_12dB.phase_shift_deg_at_cutoff(), 180.0);

    assert_eq!(CrossoverSlope::Bw3_18dB.order(), 3);
    assert_eq!(CrossoverSlope::Bw3_18dB.db_per_octave(), 18);
    assert_eq!(CrossoverSlope::Bw3_18dB.section_count(), 2);
    assert_eq!(CrossoverSlope::Bw3_18dB.phase_shift_deg_at_cutoff(), 270.0);

    assert_eq!(CrossoverSlope::Lr4_24dB.order(), 4);
    assert_eq!(CrossoverSlope::Lr4_24dB.db_per_octave(), 24);
    assert_eq!(CrossoverSlope::Lr4_24dB.section_count(), 2);
    assert_eq!(CrossoverSlope::Lr4_24dB.phase_shift_deg_at_cutoff(), 360.0);

    assert_eq!(CrossoverSlope::Lr8_48dB.order(), 8);
    assert_eq!(CrossoverSlope::Lr8_48dB.db_per_octave(), 48);
    assert_eq!(CrossoverSlope::Lr8_48dB.section_count(), 4);
    assert_eq!(CrossoverSlope::Lr8_48dB.phase_shift_deg_at_cutoff(), 720.0);
}

#[test]
fn lr4_crossover_flat_summation_and_biquad_processing() {
    let spec = match Lr4CrossoverSpec::new(80.0, 48_000) {
        Ok(s) => s,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误: {err}");
            return;
        }
    };
    let lp = spec.lowpass_coeffs();
    let hp = spec.highpass_coeffs();
    assert!((lp.magnitude_db(80.0, 48_000) - (-3.01)).abs() < 0.05);
    assert!((hp.magnitude_db(80.0, 48_000) - (-3.01)).abs() < 0.05);
    for freq in [20.0, 40.0, 80.0, 160.0, 1000.0, 8000.0] {
        assert!(spec.sum_magnitude_db(freq).abs() < 0.05);
    }
    let mut z1 = 0.0;
    let mut z2 = 0.0;
    let y0 = lp.process_sample(1.0, &mut z1, &mut z2);
    assert!(y0.is_finite() && y0 > 0.0);
    assert!(BiquadCoeffs::butterworth_lowpass(80.0, 48_000, 0.0).is_err());
    assert!(BiquadCoeffs::butterworth_highpass(80.0, 48_000, -1.0).is_err());
}

#[test]
fn sub_delay_and_polarity_conversion() {
    let spec = match SubDelaySpec::new(10.0, 48_000, Polarity::Normal) {
        Ok(s) => s,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误: {err}");
            return;
        }
    };
    assert_eq!(spec.delay_samples(), 480);
    assert!((spec.exact_delay_samples() - 480.0).abs() < 1e-9);
    assert!((spec.phase_deg_at(100.0) - (-360.0)).abs() < 1e-6);

    let inv = match SubDelaySpec::new(5.0, 48_000, Polarity::Inverted) {
        Ok(s) => s,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误: {err}");
            return;
        }
    };
    assert_eq!(inv.polarity.sign(), -1.0);
    assert_eq!(inv.polarity.toggled(), Polarity::Normal);
    assert!((inv.phase_deg_at(100.0) - 0.0).abs() < 1e-6);
}

#[test]
fn routing_plan_digest_and_rt_budgets() {
    let mut cfg = match BassMgmtConfig::default_for_layout(BedLayout::Atmos714, 48_000) {
        Ok(c) => c,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误: {err}");
            return;
        }
    };
    cfg.channel_modes
        .insert(SpeakerChannel::L, BassChannelMode::Large);
    cfg.channel_modes
        .insert(SpeakerChannel::R, BassChannelMode::Large);
    cfg.lfe_gain_preset = LfeGainPreset::Plus10dB;

    let plan_a = match BassMgmtRoutingPlan::build(&cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误: {err}");
            return;
        }
    };
    let plan_b = match BassMgmtRoutingPlan::build(&cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误: {err}");
            return;
        }
    };
    assert_eq!(plan_a.digest_fnv1a64, plan_b.digest_fnv1a64);
    assert_eq!(plan_a.target_loudness_lkfs, -18.0);
    assert_eq!(plan_a.target_true_peak_dbtp, -1.0);
    assert!((plan_a.lfe_headroom_db - (-11.0)).abs() < 1e-9);
    assert!((LfeGainPreset::Plus10dB.linear_gain() - 10.0_f64.powf(0.5)).abs() < 1e-9);
    assert!((LfeGainPreset::Zero.linear_gain() - 1.0).abs() < 1e-9);

    assert_eq!(plan_a.redirected_channels().len(), 10);
    assert_eq!(plan_a.highpassed_channels().len(), 9);
    assert_eq!(
        BassMgmtRoutingPlan::rt_budget_limit_us(48_000, 128),
        Some(203.0)
    );
    assert_eq!(
        BassMgmtRoutingPlan::rt_budget_limit_us(48_000, 64),
        Some(101.0)
    );
    assert_eq!(
        BassMgmtRoutingPlan::rt_budget_limit_us(96_000, 128),
        Some(101.0)
    );
    assert_eq!(
        BassMgmtRoutingPlan::rt_budget_limit_us(96_000, 64),
        Some(50.0)
    );
    assert_eq!(plan_a.fits_rt_budget(128), Ok(true));
    assert!(plan_a.fits_rt_budget(256).is_err());
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let err_sr = BassMgmtConfig::default_for_layout(BedLayout::Surround51, 32_000).err();
    assert!(matches!(
        err_sr,
        Some(BassMgmtError::InvalidSampleRate(32_000))
    ));
    if let Some(err) = err_sr {
        assert!(err.to_string().contains("不支持的采样率"));
    }

    let mut cfg = match BassMgmtConfig::default_for_layout(BedLayout::Stereo20, 48_000) {
        Ok(c) => c,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误: {err}");
            return;
        }
    };
    cfg.crossover_hz = 250.0;
    assert!(matches!(
        cfg.validate(),
        Err(BassMgmtError::InvalidCutoffHz { .. })
    ));

    cfg.crossover_hz = 80.0;
    cfg.lfe_lowpass_hz = 150.0;
    assert!(matches!(
        cfg.validate(),
        Err(BassMgmtError::InvalidLfeLowPassHz { .. })
    ));

    cfg.lfe_lowpass_hz = 120.0;
    cfg.lfe_gain_preset = LfeGainPreset::Custom(40.0);
    assert!(matches!(
        cfg.validate(),
        Err(BassMgmtError::InvalidGainDb(_))
    ));

    cfg.lfe_gain_preset = LfeGainPreset::Zero;
    cfg.sub_delay_ms = 99.0;
    assert!(matches!(
        cfg.validate(),
        Err(BassMgmtError::InvalidSubDelayMs(_))
    ));

    cfg.sub_delay_ms = 0.0;
    cfg.channel_modes
        .insert(SpeakerChannel::Lfe, BassChannelMode::LfeOnly);
    assert!(matches!(
        cfg.validate(),
        Err(BassMgmtError::UnsupportedChannelForLayout { .. })
    ));

    let mut cfg51 = match BassMgmtConfig::default_for_layout(BedLayout::Surround51, 48_000) {
        Ok(c) => c,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误: {err}");
            return;
        }
    };
    cfg51
        .channel_modes
        .insert(SpeakerChannel::Lfe, BassChannelMode::Small);
    assert!(matches!(
        cfg51.validate(),
        Err(BassMgmtError::LfeModeMismatch { .. })
    ));

    let nyq = BiquadCoeffs::butterworth_lowpass(25_000.0, 48_000, 0.707);
    assert!(matches!(nyq, Err(BassMgmtError::NyquistExceeded { .. })));

    let err_cap = BassMgmtSession::new(
        BassMgmtConfig {
            layout: BedLayout::Stereo20,
            sample_rate_hz: 48_000,
            crossover_hz: 80.0,
            slope: CrossoverSlope::Lr4_24dB,
            lfe_lowpass_hz: 120.0,
            lfe_gain_preset: LfeGainPreset::Zero,
            sub_delay_ms: 0.0,
            sub_polarity: Polarity::Normal,
            channel_modes: Default::default(),
        },
        0,
    );
    assert!(matches!(
        err_cap,
        Err(BassMgmtError::InvalidHistoryCapacity)
    ));
}

#[test]
fn session_history_is_bounded_and_updates_digest() {
    let cfg = match BassMgmtConfig::default_for_layout(BedLayout::Surround51, 48_000) {
        Ok(c) => c,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误: {err}");
            return;
        }
    };
    let mut session = match BassMgmtSession::new(cfg, 3) {
        Ok(s) => s,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误: {err}");
            return;
        }
    };
    let d0 = session.plan().digest_fnv1a64;
    assert_eq!(session.config().crossover_hz, 80.0);

    assert!(session.set_crossover_hz(100.0).is_ok());
    assert!(
        session
            .set_channel_mode(SpeakerChannel::C, BassChannelMode::Large)
            .is_ok()
    );
    assert!(session.set_lfe_gain_preset(LfeGainPreset::Plus10dB).is_ok());
    assert_eq!(session.toggle_sub_polarity(), Ok(Polarity::Inverted));

    assert_ne!(session.plan().digest_fnv1a64, d0);
    assert_eq!(session.history().len(), 3);
    let seqs: Vec<u64> = session.history().iter().map(|e| e.seq).collect();
    assert_eq!(seqs, vec![2, 3, 4]);
    assert!(matches!(
        session.history().back().map(|e| &e.kind),
        Some(ConfigChangeKind::SubPolarityToggled {
            from: Polarity::Normal,
            to: Polarity::Inverted
        })
    ));

    session.clear_history();
    assert!(session.history().is_empty());
}
