use super::*;
use core::f64::consts::PI;

fn sample_stereo_route() -> HardwareInsertRoute {
    HardwareInsertRoute {
        insert_id: "hw-bus-comp-01".to_string(),
        name: "母带总线压缩器外部插入".to_string(),
        topology: InsertChannelTopology::StereoLinked,
        send_ports: vec![
            HardwarePortEndpoint {
                device_id: "lynx-aurora-n".to_string(),
                channel_index: 3,
                nominal_level_dbu: 4.0,
                label: "线路输出 3".to_string(),
            },
            HardwarePortEndpoint {
                device_id: "lynx-aurora-n".to_string(),
                channel_index: 4,
                nominal_level_dbu: 4.0,
                label: "线路输出 4".to_string(),
            },
        ],
        return_ports: vec![
            HardwarePortEndpoint {
                device_id: "lynx-aurora-n".to_string(),
                channel_index: 3,
                nominal_level_dbu: 4.0,
                label: "线路输入 3".to_string(),
            },
            HardwarePortEndpoint {
                device_id: "lynx-aurora-n".to_string(),
                channel_index: 4,
                nominal_level_dbu: 4.0,
                label: "线路输入 4".to_string(),
            },
        ],
        sample_rate_hz: 48_000,
        buffer_size_frames: 128,
        driver_reported_output_latency_samples: 144,
        driver_reported_input_latency_samples: 140,
        safety_offset_samples: 16,
    }
}

fn simulate_loopback_capture(
    stimulus: &[f64],
    total_len: usize,
    delay_samples: f64,
    gain: f64,
    noise_amp: f64,
) -> Vec<f64> {
    let mut out = vec![0.0_f64; total_len];
    let int_part = delay_samples.floor() as isize;
    let frac = delay_samples - delay_samples.floor();

    for (n, slot) in out.iter_mut().enumerate() {
        let mut val = 0.0_f64;
        for tap in -8isize..=8isize {
            let src_idx = (n as isize) - int_part - tap;
            if src_idx >= 0 && (src_idx as usize) < stimulus.len() {
                let x = frac - tap as f64;
                let sinc = if x.abs() < 1e-12 {
                    1.0
                } else {
                    (PI * x).sin() / (PI * x)
                };
                let win = 0.5 + 0.5 * (PI * x / 9.0).cos();
                val += stimulus[src_idx as usize] * sinc * win;
            }
        }
        let det_noise = ((n as f64 * 0.713_1 + 0.37).sin()) * noise_amp;
        *slot = val * gain + det_noise;
    }
    out
}

#[test]
fn route_validation_rejects_bad_topology_and_duplicate_ports() {
    let mut route = sample_stereo_route();
    assert!(route.validate().is_ok());

    route.send_ports[1].channel_index = 3;
    let dup_err = route.validate();
    assert!(matches!(
        dup_err,
        Err(HardwareInsertCalError::DuplicatePortAssignment { .. })
    ));
    if let Err(err) = dup_err {
        let msg = err.to_string();
        assert!(msg.contains("重复绑定"), "错误信息应为简体中文：{msg}");
    }

    let mut mono_mismatch = sample_stereo_route();
    mono_mismatch.topology = InsertChannelTopology::Mono;
    assert!(matches!(
        mono_mismatch.validate(),
        Err(HardwareInsertCalError::TopologyPortCountMismatch { .. })
    ));

    let mut bad_sr = sample_stereo_route();
    bad_sr.sample_rate_hz = 4_000;
    assert!(matches!(
        bad_sr.validate(),
        Err(HardwareInsertCalError::InvalidSampleRate { .. })
    ));
}

#[test]
fn stimulus_synthesis_all_four_waveforms_normalized_and_finite() {
    let kinds = [
        PingStimulusKind::DiracImpulse,
        PingStimulusKind::BandLimitedSincPulse,
        PingStimulusKind::LogSweptSineBurst,
        PingStimulusKind::MaximumLengthBurst,
    ];
    for kind in kinds {
        let cfg = PingStimulusConfig {
            kind,
            amplitude_dbfs: -6.0,
            pulse_length_samples: 63,
            ..PingStimulusConfig::default()
        };
        let wave = match synthesize_ping_stimulus(&cfg, 48_000) {
            Ok(w) => w,
            Err(err) => {
                assert!(false, "激励脉冲生成失败：{err}");
                Vec::new()
            }
        };
        assert_eq!(wave.len(), 63);
        let peak = wave.iter().fold(0.0_f64, |acc, v| acc.max(v.abs()));
        let target_peak = cfg.amplitude_linear();
        assert!(
            (peak - target_peak).abs() < 1e-6,
            "波形 {} 峰值应精确归一化",
            kind.label_zh()
        );
        assert!(wave.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn integer_and_fractional_roundtrip_delay_measured_with_sub_sample_precision() {
    let cfg = PingStimulusConfig::default();
    let stimulus = match synthesize_ping_stimulus(&cfg, 48_000) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "生成脉冲失败：{err}");
            Vec::new()
        }
    };
    let true_delay = 342.35_f64;
    let captured = simulate_loopback_capture(&stimulus, 1_024, true_delay, 0.92, 1e-5);
    let measurement = match measure_single_ping_roundtrip(0, &stimulus, &captured, &cfg, 128, 768) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "单次往返测量失败：{err}");
            return;
        }
    };

    assert_eq!(measurement.integer_lag_samples, 342);
    assert!(
        (measurement.total_roundtrip_samples - true_delay).abs() < 0.08,
        "子采样插值误差过大：测得 {:.4}，真值 {:.4}",
        measurement.total_roundtrip_samples,
        true_delay
    );
    assert_eq!(measurement.polarity, PolarityState::Normal);
    assert!(measurement.normalized_confidence > 0.85);
    assert!(measurement.snr_db > 40.0);
    assert!(!measurement.clipped);
    assert!(!measurement.sustained_feedback_detected);
}

#[test]
fn polarity_inversion_detected_accurately_for_180_degree_hardware() {
    let cfg = PingStimulusConfig::default();
    let stimulus = match synthesize_ping_stimulus(&cfg, 48_000) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "生成脉冲失败：{err}");
            Vec::new()
        }
    };
    let captured = simulate_loopback_capture(&stimulus, 1_024, 315.0, -0.85, 1e-5);
    let measurement = match measure_single_ping_roundtrip(1, &stimulus, &captured, &cfg, 128, 600) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "反相回环测量失败：{err}");
            return;
        }
    };

    assert_eq!(measurement.polarity, PolarityState::Inverted);
    assert!(measurement.signed_correlation < -0.95);
    assert!((measurement.total_roundtrip_samples - 315.0).abs() < 0.05);
}

#[test]
fn open_loop_silence_and_non_finite_capture_rejected_with_chinese_errors() {
    let cfg = PingStimulusConfig::default();
    let stimulus = match synthesize_ping_stimulus(&cfg, 48_000) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "生成脉冲失败：{err}");
            Vec::new()
        }
    };
    let silent = vec![1e-7_f64; 1_024];
    let silent_res = measure_single_ping_roundtrip(0, &stimulus, &silent, &cfg, 128, 600);
    assert!(matches!(
        silent_res,
        Err(HardwareInsertCalError::OpenLoopOrSilentReturn { .. })
    ));
    if let Err(err) = silent_res {
        assert!(err.to_string().contains("未检测到有效硬件回环信号"));
    }

    let mut poisoned = simulate_loopback_capture(&stimulus, 1_024, 300.0, 0.8, 1e-5);
    poisoned[256] = f64::NAN;
    let nan_res = measure_single_ping_roundtrip(0, &stimulus, &poisoned, &cfg, 128, 600);
    assert!(matches!(
        nan_res,
        Err(HardwareInsertCalError::NonFiniteSignalDetected {
            channel_index: 0,
            sample_index: 256
        })
    ));
}

#[test]
fn multi_ping_aggregator_rejects_outlier_and_classifies_health_grade() {
    let base_trial = |lag: f64, clipped: bool| SinglePingTrialMeasurement {
        channel_index: 0,
        integer_lag_samples: lag.round() as usize,
        fractional_offset_samples: lag - lag.round(),
        total_roundtrip_samples: lag,
        signed_correlation: 0.99,
        normalized_confidence: 0.99,
        polarity: PolarityState::Normal,
        return_peak_dbfs: if clipped { -0.001 } else { -6.5 },
        noise_floor_dbfs: -90.0,
        snr_db: 72.0,
        clipped,
        sustained_feedback_detected: false,
    };

    let trials = vec![
        base_trial(320.20, false),
        base_trial(320.25, false),
        base_trial(320.18, false),
        base_trial(320.22, false),
        base_trial(412.00, false),
    ];

    let summary = match aggregate_channel_trials(0, &trials, 1.5) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "多脉冲聚合失败：{err}");
            return;
        }
    };
    assert_eq!(summary.total_trials, 5);
    assert_eq!(summary.retained_trials, 4);
    assert_eq!(summary.rejected_outliers, 1);
    assert!((summary.trimmed_mean_roundtrip_samples - 320.2125).abs() < 1e-3);
    assert!(summary.jitter_stddev_samples < 0.05);
    assert_eq!(
        summary.health_grade,
        LoopbackHealthGrade::AcceptableWithWarning
    );
    assert!(summary.warnings.iter().any(|w| w.contains("离群")));
}

#[test]
fn dry_wet_alignment_plan_computes_pdc_thiran_coeff_and_comb_risk() {
    let route = sample_stereo_route();
    let ch0 = ChannelCalibrationSummary {
        channel_index: 0,
        total_trials: 5,
        retained_trials: 5,
        rejected_outliers: 0,
        median_roundtrip_samples: 332.4,
        trimmed_mean_roundtrip_samples: 332.4,
        jitter_stddev_samples: 0.03,
        max_spread_samples: 0.08,
        mean_confidence: 0.995,
        mean_snr_db: 68.0,
        polarity: PolarityState::Normal,
        any_clipped: false,
        any_feedback: false,
        health_grade: LoopbackHealthGrade::Optimal,
        warnings: Vec::new(),
    };
    let ch1 = ChannelCalibrationSummary {
        channel_index: 1,
        trimmed_mean_roundtrip_samples: 332.6,
        median_roundtrip_samples: 332.6,
        polarity: PolarityState::Inverted,
        ..ch0.clone()
    };

    let plan = match build_dry_wet_phase_alignment_plan(
        &route,
        &[ch0, ch1],
        PdcCompensationMode::IntegerPlusFractionalAllpass,
        StereoAlignmentPolicy::LockToMaxChannelWithDeltaTrim,
        None,
    ) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "相位对齐计划构建失败：{err}");
            return;
        }
    };

    assert_eq!(plan.pdc_report_samples, 332);
    assert_eq!(plan.driver_reported_roundtrip_samples, 300);
    assert!((plan.residual_external_latency_samples - 32.5).abs() < 1e-6);
    assert!((plan.inter_channel_skew_samples - 0.2).abs() < 1e-6);
    assert!(plan.skew_warning.is_none());
    assert_eq!(plan.comb_filter_risk_level, CombFilterRiskLevel::Negligible);
    assert!(!plan.channel_specs[0].invert_return_polarity);
    assert!(plan.channel_specs[1].invert_return_polarity);
    assert!((plan.channel_specs[0].fractional_allpass_delay_samples - 0.4).abs() < 1e-6);
    let ref_coeff = compute_thiran_first_order_coeff(0.4);
    assert!((plan.channel_specs[0].thiran_allpass_coeff - ref_coeff).abs() < 1e-9);
}

#[test]
fn dry_wet_alignment_preview_eliminates_phase_cancellation_on_inverted_delay() {
    let n = 1_024usize;
    let mut dry = vec![0.0_f64; n];
    for (i, slot) in dry.iter_mut().enumerate() {
        *slot = (2.0 * PI * 440.0 * i as f64 / 48_000.0).sin() * 0.5;
    }
    let delay = 200usize;
    let mut wet_return = vec![0.0_f64; n];
    for i in delay..n {
        wet_return[i] = -dry[i - delay];
    }

    let spec = ChannelPhaseAlignmentSpec {
        channel_index: 0,
        measured_roundtrip_samples: delay as f64,
        integer_dry_delay_samples: delay as u32,
        fractional_allpass_delay_samples: 0.0,
        thiran_allpass_coeff: 1.0,
        invert_return_polarity: true,
        residual_phase_error_samples: 0.0,
        phase_error_deg_1khz: 0.0,
        phase_error_deg_10khz: 0.0,
        comb_notch_first_hz: None,
    };

    let mixed = match apply_dry_wet_alignment_preview(&dry, &wet_return, &spec, 0.5) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "干湿混合预览失败：{err}");
            return;
        }
    };

    let mut max_err = 0.0_f64;
    for i in (delay + 16)..n {
        let target = dry[i - delay];
        let diff = (mixed[i] - target).abs();
        if diff > max_err {
            max_err = diff;
        }
    }
    assert!(
        max_err < 1e-12,
        "相位对齐与反相补偿后干湿混合应完全同相叠加，当前最大误差 {max_err}"
    );
}

#[test]
fn calibration_session_state_machine_enforces_valid_transitions() {
    let mut fsm = match CalibrationSessionMachine::new("hw-eq-02") {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "创建状态机失败：{err}");
            return;
        }
    };
    assert_eq!(fsm.state(), CalibrationSessionState::Idle);
    assert!(
        fsm.transition_to(CalibrationSessionState::Calibrated, "非法跳过")
            .is_err()
    );

    assert!(
        fsm.transition_to(CalibrationSessionState::Armed, "用户启动标定")
            .is_ok()
    );
    assert!(
        fsm.transition_to(CalibrationSessionState::EmittingPing, "发射第 1 组脉冲")
            .is_ok()
    );
    assert!(
        fsm.transition_to(CalibrationSessionState::CapturingReturn, "采集回环音频")
            .is_ok()
    );
    assert!(
        fsm.transition_to(CalibrationSessionState::Analyzing, "计算互相关峰值")
            .is_ok()
    );
    assert!(
        fsm.transition_to(CalibrationSessionState::Calibrated, "标定通过并生效")
            .is_ok()
    );
    assert_eq!(fsm.state(), CalibrationSessionState::Calibrated);
    assert_eq!(fsm.transition_log().len(), 6);

    assert!(
        fsm.transition_to(CalibrationSessionState::Faulted, "硬件断线")
            .is_ok()
    );
    assert_eq!(fsm.last_fault_reason(), Some("硬件断线"));
    assert!(
        fsm.transition_to(CalibrationSessionState::Idle, "复位会话")
            .is_ok()
    );
    assert!(fsm.last_fault_reason().is_none());
}

#[test]
fn registry_lock_session_invalidation_and_drift_audit_behave_deterministically() {
    let route = sample_stereo_route();
    let cfg = PingStimulusConfig::default();
    let ch0 = ChannelCalibrationSummary {
        channel_index: 0,
        total_trials: 5,
        retained_trials: 5,
        rejected_outliers: 0,
        median_roundtrip_samples: 310.0,
        trimmed_mean_roundtrip_samples: 310.0,
        jitter_stddev_samples: 0.02,
        max_spread_samples: 0.05,
        mean_confidence: 0.99,
        mean_snr_db: 70.0,
        polarity: PolarityState::Normal,
        any_clipped: false,
        any_feedback: false,
        health_grade: LoopbackHealthGrade::Optimal,
        warnings: Vec::new(),
    };
    let ch1 = ChannelCalibrationSummary {
        channel_index: 1,
        ..ch0.clone()
    };
    let plan = match build_dry_wet_phase_alignment_plan(
        &route,
        &[ch0.clone(), ch1.clone()],
        PdcCompensationMode::IntegerPlusFractionalAllpass,
        StereoAlignmentPolicy::AverageLinkedChannels,
        None,
    ) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构建对齐计划失败：{err}");
            return;
        }
    };

    let profile = HardwareInsertCalibrationProfile {
        route: route.clone(),
        stimulus_config: cfg,
        channel_summaries: vec![ch0.clone(), ch1.clone()],
        alignment_plan: plan,
        calibrated_epoch_ms: 1_798_850_000_000,
        locked: false,
    };

    let report_text = profile.format_diagnostic_report();
    assert!(report_text.contains("母带总线压缩器外部插入"));
    assert!(report_text.contains("综合健康等级"));

    let mut reg = HardwareInsertCalibrationRegistry::new();
    assert!(reg.upsert_profile(profile.clone()).is_ok());
    assert_eq!(reg.profile_count(), 1);
    assert!(reg.set_locked("hw-bus-comp-01", true).is_ok());
    assert!(matches!(
        reg.upsert_profile(profile),
        Err(HardwareInsertCalError::ProfileLocked { .. })
    ));

    let compat_ok = reg.audit_session_compatibility(48_000, 128);
    assert!(compat_ok.compatible_insert_ids.contains("hw-bus-comp-01"));
    assert!(compat_ok.invalidated_insert_ids.is_empty());

    let compat_bad_sr = reg.audit_session_compatibility(96_000, 128);
    assert!(compat_bad_sr.compatible_insert_ids.is_empty());
    assert!(
        compat_bad_sr
            .invalidated_insert_ids
            .contains_key("hw-bus-comp-01")
    );

    let shifted_ch0 = ChannelCalibrationSummary {
        trimmed_mean_roundtrip_samples: 315.5,
        ..ch0.clone()
    };
    let drift = match reg.audit_latency_drift("hw-bus-comp-01", &[shifted_ch0, ch1.clone()]) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "漂移审计失败：{err}");
            return;
        }
    };
    assert_eq!(drift.severity, DriftSeverity::MajorShift);
    assert!(drift.summary_zh.contains("显著延迟跳变"));

    let flipped_ch0 = ChannelCalibrationSummary {
        polarity: PolarityState::Inverted,
        ..ch0
    };
    let flip_drift = match reg.audit_latency_drift("hw-bus-comp-01", &[flipped_ch0, ch1]) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "极性漂移审计失败：{err}");
            return;
        }
    };
    assert_eq!(flip_drift.severity, DriftSeverity::PolarityChanged);
    assert!(flip_drift.polarity_changed);
}
