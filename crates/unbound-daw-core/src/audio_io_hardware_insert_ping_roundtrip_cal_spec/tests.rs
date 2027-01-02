use super::*;

fn analog_ep(device: &str, idx: u16, name: &str, lat: u32) -> HardwarePortEndpoint {
    HardwarePortEndpoint {
        device_id: device.to_string(),
        port_index: idx,
        port_name: name.to_string(),
        kind: PhysicalPortKind::AnalogBalancedLine,
        nominal_level: NominalOperatingLevel::Plus4Dbu,
        fixed_converter_latency_samples: lat,
    }
}

fn digital_ep(device: &str, idx: u16, name: &str, lat: u32) -> HardwarePortEndpoint {
    HardwarePortEndpoint {
        device_id: device.to_string(),
        port_index: idx,
        port_name: name.to_string(),
        kind: PhysicalPortKind::AesEbuDigital,
        nominal_level: NominalOperatingLevel::DigitalZeroDbfs,
        fixed_converter_latency_samples: lat,
    }
}

fn stereo_bus_pair(id: &str, send_base: u16, ret_base: u16) -> HardwareInsertPortPair {
    HardwareInsertPortPair {
        insert_id: id.to_string(),
        display_name: format!("母带压缩器 {}", id),
        topology: ChannelTopology::Stereo,
        send_ports: vec![
            analog_ep("rme-ufx", send_base, "Line Out L", 32),
            analog_ep("rme-ufx", send_base + 1, "Line Out R", 32),
        ],
        return_ports: vec![
            analog_ep("rme-ufx", ret_base, "Line In L", 28),
            analog_ep("rme-ufx", ret_base + 1, "Line In R", 28),
        ],
        nominal_headroom_db: 18.0,
        hardware_bypass_supported: true,
    }
}

fn mono_comp_pair(id: &str, send_idx: u16, ret_idx: u16) -> HardwareInsertPortPair {
    HardwareInsertPortPair {
        insert_id: id.to_string(),
        display_name: format!("单声道压缩 {}", id),
        topology: ChannelTopology::Mono,
        send_ports: vec![analog_ep("apollo-x8", send_idx, "Out 3", 24)],
        return_ports: vec![analog_ep("apollo-x8", ret_idx, "In 3", 20)],
        nominal_headroom_db: 18.0,
        hardware_bypass_supported: true,
    }
}

#[test]
fn test_port_pairing_validation_and_conflict_detection() {
    let mut reg = PortRoutingRegistry::new();
    let pair1 = stereo_bus_pair("ssl-bus", 3, 5);
    let Ok(fp1) = reg.register(pair1.clone()) else {
        assert!(false, "注册有效立体声硬件插入不应失败");
        return;
    };
    assert_eq!(fp1, pair1.pair_fingerprint());
    assert_eq!(pair1.nominal_converter_roundtrip_samples(), 60);
    assert_eq!(reg.len(), 1);
    assert!(!reg.is_empty());
    assert_eq!(reg.list_ids(), vec!["ssl-bus".to_string()]);

    let conflict_err = reg.register(stereo_bus_pair("neve-bus", 4, 7));
    assert!(matches!(
        conflict_err,
        Err(HardwareInsertCalError::PortConflict(_, 4, _))
    ));
    if let Err(err) = conflict_err {
        let msg = err.to_string();
        assert!(msg.contains("物理端口冲突"));
        assert!(msg.contains("ssl-bus"));
    }

    let bad_mixed = HardwareInsertPortPair {
        insert_id: "mixed-bad".to_string(),
        display_name: "跨域混配".to_string(),
        topology: ChannelTopology::Mono,
        send_ports: vec![analog_ep("dev", 1, "Out 1", 10)],
        return_ports: vec![digital_ep("dev", 2, "AES 1", 4)],
        nominal_headroom_db: 18.0,
        hardware_bypass_supported: false,
    };
    assert!(matches!(
        reg.register(bad_mixed),
        Err(HardwareInsertCalError::InvalidPortPair(_, _))
    ));

    let bad_digital = HardwarePortEndpoint {
        device_id: "dev".to_string(),
        port_index: 1,
        port_name: "AES".to_string(),
        kind: PhysicalPortKind::AesEbuDigital,
        nominal_level: NominalOperatingLevel::Plus4Dbu,
        fixed_converter_latency_samples: 4,
    };
    assert!(bad_digital.validate("aes-1", "发送").is_err());

    assert!(reg.unregister("ssl-bus").is_ok());
    assert!(reg.is_empty());
}

#[test]
fn test_probe_stimulus_variants_and_config_validation() {
    let mls_cfg = ProbeConfig::default_mls(48_000);
    let Ok(mls) = mls_cfg.build_stimulus() else {
        assert!(false, "MLS 激励构建失败");
        return;
    };
    assert_eq!(mls.core_length, 255);
    assert_eq!(mls.samples.len(), 32 + 255 + 256);
    assert!(mls.energy > 10.0);
    assert!((mls.peak_dbfs - (-6.0)).abs() < 0.05);

    let dirac_cfg = ProbeConfig::default_dirac(96_000);
    let Ok(dirac) = dirac_cfg.build_stimulus() else {
        assert!(false, "狄拉克激励构建失败");
        return;
    };
    assert_eq!(dirac.core_length, 1);
    assert_eq!(dirac.peak_reference_index, 32);

    let mut sinc_cfg = ProbeConfig::default_dirac(48_000);
    sinc_cfg.kind = ProbeSignalKind::BandLimitedSincPulse {
        half_width_samples: 16,
    };
    let Ok(sinc) = sinc_cfg.build_stimulus() else {
        assert!(false, "Sinc 激励构建失败");
        return;
    };
    assert_eq!(sinc.core_length, 33);
    assert_eq!(sinc.peak_reference_index, 48);

    let mut sweep_cfg = ProbeConfig::default_dirac(48_000);
    sweep_cfg.kind = ProbeSignalKind::LogSineSweep {
        length_samples: 512,
        start_hz: 80.0,
        end_hz: 16_000.0,
    };
    let Ok(sweep) = sweep_cfg.build_stimulus() else {
        assert!(false, "对数扫频激励构建失败");
        return;
    };
    assert_eq!(sweep.core_length, 512);
    assert!(sweep.energy > 1.0);

    let mut bad_sr = ProbeConfig::default_mls(4_000);
    assert!(matches!(
        bad_sr.validate(),
        Err(HardwareInsertCalError::InvalidSampleRate(4_000))
    ));
    bad_sr.sample_rate_hz = 48_000;
    bad_sr.amplitude_dbfs = 0.0;
    assert!(matches!(
        bad_sr.validate(),
        Err(HardwareInsertCalError::InvalidProbeConfig(_))
    ));
}

#[test]
fn test_mls_cross_correlation_latency_and_sub_sample_estimation() {
    let mut cfg = ProbeConfig::default_mls(48_000);
    cfg.sub_sample_mode = SubSampleInterpolationMode::ParabolicThreePoint;
    let Ok(stim) = cfg.build_stimulus() else {
        assert!(false, "激励构建失败");
        return;
    };
    let sim_exact = simulate_hardware_loopback(
        &stim,
        &LoopbackSimulationParams {
            delay_samples: 317.0,
            gain_db: -2.0,
            invert_polarity: false,
            dc_offset: 0.015,
            noise_amplitude: 0.002,
            noise_seed: 42,
            extra_tail_samples: 512,
        },
    );
    let Ok(res) = CrossCorrelationAnalyzer::analyze_channel(0, &cfg, &stim, &sim_exact) else {
        assert!(false, "MLS 互相关测算失败");
        return;
    };
    assert_eq!(res.integer_lag_samples, 317);
    assert!((res.total_roundtrip_samples - 317.0).abs() < 0.08);
    assert!(res.signed_peak_correlation > 0.98);
    assert!(res.estimated_snr_db > 20.0);
    assert!((res.dc_offset - 0.015).abs() < 0.005);

    let mut sinc_cfg = ProbeConfig::default_dirac(48_000);
    sinc_cfg.kind = ProbeSignalKind::BandLimitedSincPulse {
        half_width_samples: 16,
    };
    sinc_cfg.sub_sample_mode = SubSampleInterpolationMode::CosinePeakFit;
    let Ok(sinc_stim) = sinc_cfg.build_stimulus() else {
        assert!(false, "Sinc 激励构建失败");
        return;
    };
    let sim_frac = simulate_hardware_loopback(
        &sinc_stim,
        &LoopbackSimulationParams {
            delay_samples: 145.35,
            gain_db: 0.0,
            invert_polarity: false,
            dc_offset: 0.0,
            noise_amplitude: 0.0,
            noise_seed: 1,
            extra_tail_samples: 256,
        },
    );
    let Ok(frac_res) =
        CrossCorrelationAnalyzer::analyze_channel(0, &sinc_cfg, &sinc_stim, &sim_frac)
    else {
        assert!(false, "亚样本互相关测算失败");
        return;
    };
    assert_eq!(frac_res.integer_lag_samples, 145);
    assert!((frac_res.total_roundtrip_samples - 145.35).abs() < 0.15);
}

#[test]
fn test_synchronous_averaging_and_signal_fault_guards() {
    let cfg = ProbeConfig::default_mls(48_000);
    let Ok(stim) = cfg.build_stimulus() else {
        assert!(false, "激励构建失败");
        return;
    };
    let mut noisy_runs = Vec::new();
    for seed in 1_u64..=8_u64 {
        noisy_runs.push(simulate_hardware_loopback(
            &stim,
            &LoopbackSimulationParams {
                delay_samples: 204.0,
                gain_db: -3.0,
                invert_polarity: false,
                dc_offset: 0.0,
                noise_amplitude: 0.08,
                noise_seed: seed * 1009,
                extra_tail_samples: 300,
            },
        ));
    }
    let Ok(avg) = CrossCorrelationAnalyzer::average_captures(&noisy_runs) else {
        assert!(false, "同步平均失败");
        return;
    };
    let Ok(res) = CrossCorrelationAnalyzer::analyze_channel(0, &cfg, &stim, &avg) else {
        assert!(false, "平均后互相关分析失败");
        return;
    };
    assert_eq!(res.integer_lag_samples, 204);
    assert!(res.abs_peak_correlation > 0.90);

    let mut clipped = avg.clone();
    clipped[10] = 1.05;
    assert!(matches!(
        CrossCorrelationAnalyzer::analyze_channel(0, &cfg, &stim, &clipped),
        Err(HardwareInsertCalError::ReturnSignalClipped(0, _, _))
    ));

    let quiet = vec![1.0e-5; avg.len()];
    assert!(matches!(
        CrossCorrelationAnalyzer::analyze_channel(0, &cfg, &stim, &quiet),
        Err(HardwareInsertCalError::ReturnSignalTooWeak(0, _, _))
    ));

    let mut nan_buf = avg;
    nan_buf[5] = f64::NAN;
    assert!(matches!(
        CrossCorrelationAnalyzer::analyze_channel(0, &cfg, &stim, &nan_buf),
        Err(HardwareInsertCalError::SignalContainsNonFinite(0, 5))
    ));
}

#[test]
fn test_polarity_inversion_and_stereo_phase_coherence_rejection() {
    let mut engine = HardwareInsertCalibrationEngine::new();
    assert!(
        engine
            .register_insert_pair(stereo_bus_pair("distressor-st", 1, 1))
            .is_ok()
    );
    let cfg = ProbeConfig::default_mls(48_000);
    let Ok(stim) = engine.prepare_probe("distressor-st", &cfg) else {
        assert!(false, "探测准备失败");
        return;
    };
    assert_eq!(
        engine.phase_of("distressor-st"),
        Some(CalibrationPhase::StimulusArmed)
    );

    let left_inv = simulate_hardware_loopback(
        &stim,
        &LoopbackSimulationParams {
            delay_samples: 256.0,
            gain_db: -4.0,
            invert_polarity: true,
            ..LoopbackSimulationParams::default()
        },
    );
    let right_inv = simulate_hardware_loopback(
        &stim,
        &LoopbackSimulationParams {
            delay_samples: 256.0,
            gain_db: -4.0,
            invert_polarity: true,
            ..LoopbackSimulationParams::default()
        },
    );
    let gain_pol = GainStagingPolicy::default();
    let pdc_pol = PdcWritePolicy::default();
    let Ok(report) = engine.analyze_loopback_capture(
        "distressor-st",
        &cfg,
        &stim,
        &[left_inv.clone(), right_inv],
        &gain_pol,
        &pdc_pol,
    ) else {
        assert!(false, "双通道同反相校准应成功并给出反相建议");
        return;
    };
    assert_eq!(
        report.phase_reports[0].verdict,
        PolarityVerdict::Inverted180Deg
    );
    assert_eq!(
        report.phase_reports[1].verdict,
        PolarityVerdict::Inverted180Deg
    );
    assert_eq!(
        report.proposed_pdc_entry.apply_polarity_invert,
        vec![true, true]
    );
    assert!((report.proposed_pdc_entry.return_trim_db[0] - 4.0).abs() < 0.15);

    let right_normal = simulate_hardware_loopback(
        &stim,
        &LoopbackSimulationParams {
            delay_samples: 256.0,
            gain_db: -4.0,
            invert_polarity: false,
            ..LoopbackSimulationParams::default()
        },
    );
    let mismatch = engine.analyze_loopback_capture(
        "distressor-st",
        &cfg,
        &stim,
        &[left_inv.clone(), right_normal],
        &gain_pol,
        &pdc_pol,
    );
    assert!(matches!(
        mismatch,
        Err(HardwareInsertCalError::StereoPolarityMismatch(
            PolarityVerdict::Inverted180Deg,
            PolarityVerdict::NormalInPhase
        ))
    ));
    assert_eq!(
        engine.phase_of("distressor-st"),
        Some(CalibrationPhase::Faulted)
    );

    let right_skewed = simulate_hardware_loopback(
        &stim,
        &LoopbackSimulationParams {
            delay_samples: 263.0,
            gain_db: -4.0,
            invert_polarity: true,
            ..LoopbackSimulationParams::default()
        },
    );
    let skew_err = engine.analyze_loopback_capture(
        "distressor-st",
        &cfg,
        &stim,
        &[left_inv, right_skewed],
        &gain_pol,
        &pdc_pol,
    );
    assert!(matches!(
        skew_err,
        Err(HardwareInsertCalError::StereoSkewExceeded(_, _))
    ));
}

#[test]
fn test_gain_staging_trim_headroom_and_out_of_range() {
    let cfg = ProbeConfig::default_mls(48_000);
    let Ok(stim) = cfg.build_stimulus() else {
        assert!(false, "激励构建失败");
        return;
    };
    let ch_l = simulate_hardware_loopback(
        &stim,
        &LoopbackSimulationParams {
            delay_samples: 180.0,
            gain_db: -6.0,
            ..LoopbackSimulationParams::default()
        },
    );
    let ch_r = simulate_hardware_loopback(
        &stim,
        &LoopbackSimulationParams {
            delay_samples: 180.0,
            gain_db: -5.5,
            ..LoopbackSimulationParams::default()
        },
    );
    let Ok(c_l) = CrossCorrelationAnalyzer::analyze_channel(0, &cfg, &stim, &ch_l) else {
        assert!(false, "左声道分析失败");
        return;
    };
    let Ok(c_r) = CrossCorrelationAnalyzer::analyze_channel(1, &cfg, &stim, &ch_r) else {
        assert!(false, "右声道分析失败");
        return;
    };
    let policy = GainStagingPolicy::default();
    let Ok(eval) =
        GainStagingAnalyzer::evaluate(&stim, &[c_l, c_r], ChannelTopology::Stereo, &policy)
    else {
        assert!(false, "增益级评估失败");
        return;
    };
    assert_eq!(eval.overall_status, GainStagingStatus::TrimRequired);
    assert!(!eval.imbalance_exceeded);
    assert!((eval.stereo_imbalance_db - 0.5).abs() < 0.1);
    assert!(eval.linked_trim_db.is_some_and(|v| (v - 5.75).abs() < 0.15));

    let ch_huge = simulate_hardware_loopback(
        &stim,
        &LoopbackSimulationParams {
            delay_samples: 180.0,
            gain_db: -21.0,
            ..LoopbackSimulationParams::default()
        },
    );
    let Ok(c_huge) = CrossCorrelationAnalyzer::analyze_channel(0, &cfg, &stim, &ch_huge) else {
        assert!(false, "大衰减通道分析失败");
        return;
    };
    assert!(matches!(
        GainStagingAnalyzer::evaluate(&stim, &[c_huge], ChannelTopology::Mono, &policy),
        Err(HardwareInsertCalError::GainMismatchOutOfRange(0, _, _))
    ));
}

#[test]
fn test_pdc_commit_rollback_allpass_and_sample_rate_invalidation() {
    let mut engine = HardwareInsertCalibrationEngine::new();
    assert!(
        engine
            .register_insert_pair(mono_comp_pair("la2a", 3, 3))
            .is_ok()
    );
    let mut cfg = ProbeConfig::default_dirac(48_000);
    cfg.kind = ProbeSignalKind::BandLimitedSincPulse {
        half_width_samples: 16,
    };
    let Ok(stim) = engine.prepare_probe("la2a", &cfg) else {
        assert!(false, "探测准备失败");
        return;
    };
    let cap1 = simulate_hardware_loopback(
        &stim,
        &LoopbackSimulationParams {
            delay_samples: 312.4,
            gain_db: 0.0,
            ..LoopbackSimulationParams::default()
        },
    );
    let mut pdc_pol = PdcWritePolicy::default();
    pdc_pol.rounding_mode = PdcRoundingMode::SubSampleWithAllpassResidual;
    pdc_pol.driver_reported_roundtrip_samples = 128;
    pdc_pol.subtract_driver_reported_latency = true;

    let Ok(rep1) = engine.analyze_loopback_capture(
        "la2a",
        &cfg,
        &stim,
        &[cap1],
        &GainStagingPolicy::default(),
        &pdc_pol,
    ) else {
        assert!(false, "首次校准分析失败");
        return;
    };
    assert_eq!(rep1.proposed_pdc_entry.committed_pdc_samples, 184);
    assert!(
        rep1.proposed_pdc_entry
            .allpass_spec
            .as_ref()
            .is_some_and(|ap| ap.stable && ap.phase_error_deg_at_1khz < 1.0)
    );

    let Ok(d1) = engine.commit_calibration_to_pdc("la2a") else {
        assert!(false, "首次提交 PDC 失败");
        return;
    };
    assert_eq!(d1.new_pdc_samples, 184);
    assert_eq!(d1.revision, 1);
    assert!(d1.requires_audio_graph_rebalance);
    assert_eq!(engine.phase_of("la2a"), Some(CalibrationPhase::Committed));

    let cap2 = simulate_hardware_loopback(
        &stim,
        &LoopbackSimulationParams {
            delay_samples: 400.0,
            gain_db: 0.0,
            ..LoopbackSimulationParams::default()
        },
    );
    assert!(
        engine
            .analyze_loopback_capture(
                "la2a",
                &cfg,
                &stim,
                &[cap2],
                &GainStagingPolicy::default(),
                &pdc_pol
            )
            .is_ok()
    );
    let Ok(d2) = engine.commit_calibration_to_pdc("la2a") else {
        assert!(false, "二次提交 PDC 失败");
        return;
    };
    assert_eq!(d2.new_pdc_samples, 272);
    assert_eq!(d2.revision, 2);
    assert_eq!(d2.delta_samples, 88);

    let Ok(rb) = engine.rollback_pdc("la2a") else {
        assert!(false, "回滚 PDC 失败");
        return;
    };
    assert_eq!(rb.new_pdc_samples, 184);
    assert_eq!(rb.revision, 1);
    assert!(engine.ledger().ledger_fingerprint() != 0);
    assert_eq!(engine.ledger().total_pdc_samples(), 184);

    let Ok(stale) = engine.handle_sample_rate_change(96_000) else {
        assert!(false, "采样率变更失效处理失败");
        return;
    };
    assert_eq!(stale, vec!["la2a".to_string()]);
    assert_eq!(
        engine.phase_of("la2a"),
        Some(CalibrationPhase::StaleSampleRateChanged)
    );
    assert!(engine.system_summary_zh().contains("待重校 1 路"));
}

#[test]
fn test_multi_run_jitter_stability_and_chinese_errors() {
    let Ok(solid) = evaluate_multi_run_stability(
        &[256.01, 256.00, 256.02, 256.00],
        &[
            PolarityVerdict::NormalInPhase,
            PolarityVerdict::NormalInPhase,
            PolarityVerdict::NormalInPhase,
            PolarityVerdict::NormalInPhase,
        ],
    ) else {
        assert!(false, "稳定度评估失败");
        return;
    };
    assert_eq!(solid.verdict, JitterStabilityVerdict::RockSolid);
    assert!(solid.polarity_consistent);
    assert!(solid.summary_zh.contains("时钟锁定稳定"));

    let Ok(unstable) = evaluate_multi_run_stability(
        &[256.0, 259.5, 255.0],
        &[
            PolarityVerdict::NormalInPhase,
            PolarityVerdict::Inverted180Deg,
            PolarityVerdict::NormalInPhase,
        ],
    ) else {
        assert!(false, "不稳定评估失败");
        return;
    };
    assert_eq!(unstable.verdict, JitterStabilityVerdict::UnstableAbort);
    assert!(!unstable.polarity_consistent);

    let err = HardwareInsertCalError::CalibrationSessionNotReady(
        "bus-1".to_string(),
        CalibrationPhase::Idle,
    );
    let msg = err.to_string();
    assert!(msg.contains("空闲未校准"));
    assert!(msg.contains("PDC"));
}
