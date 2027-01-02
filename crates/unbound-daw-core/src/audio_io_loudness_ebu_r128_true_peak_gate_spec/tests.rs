use super::*;

fn sine_sample(sample_rate_hz: u32, freq_hz: f64, amplitude: f64, frame_idx: u64) -> f64 {
    let t = frame_idx as f64 / f64::from(sample_rate_hz);
    amplitude * (2.0 * PI * freq_hz * t).sin()
}

fn make_block(idx: usize, lufs: f64) -> LoudnessBlock {
    let mean_square_weighted = 10.0_f64.powf((lufs + 0.691) / 10.0);
    LoudnessBlock {
        block_index: idx,
        start_sample: (idx as u64) * 4800,
        end_sample: (idx as u64 + 1) * 4800,
        mean_square_weighted,
        loudness_lufs: lufs,
        passed_absolute_gate: false,
        passed_relative_gate: false,
    }
}

#[test]
fn test_config_validation_rejects_invalid_params() {
    let bad_sr = GateConfig::ebu_r128_default(4000, vec![ChannelRole::FrontLeft]);
    assert_eq!(
        bad_sr.err(),
        Some(LoudnessGateError::InvalidSampleRate {
            sample_rate_hz: 4000
        })
    );

    let bad_ch = GateConfig::ebu_r128_default(48_000, Vec::new());
    assert_eq!(
        bad_ch.err(),
        Some(LoudnessGateError::InvalidChannelCount { channel_count: 0 })
    );

    let mut bad_win = match GateConfig::ebu_r128_default(48_000, vec![ChannelRole::FrontLeft]) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    bad_win.momentary_window_ms = 0;
    assert_eq!(
        bad_win.validate().err(),
        Some(LoudnessGateError::InvalidWindowSpec {
            field: "momentary_window_ms",
            value: 0
        })
    );

    bad_win.momentary_window_ms = 400;
    bad_win.lra_low_percentile = 0.95;
    bad_win.lra_high_percentile = 0.10;
    assert_eq!(
        bad_win.validate().err(),
        Some(LoudnessGateError::InvalidPercentileBounds {
            low: 0.95,
            high: 0.10
        })
    );
}

#[test]
fn test_k_weighting_coefficients_48k_and_44k1() {
    let stage_48 = KWeightingStage::for_sample_rate(48_000);
    assert!(stage_48.is_ok());
    if let Ok(s) = stage_48 {
        assert!((s.pre_filter.b0 - 1.53512485958697).abs() < 1.0e-12);
        assert!((s.rlb_filter.b0 - 1.0).abs() < 1.0e-12);
    }

    let stage_44 = KWeightingStage::for_sample_rate(44_100);
    assert!(stage_44.is_ok());
    if let Ok(s) = stage_44 {
        assert!(s.pre_filter.b0.is_finite());
        assert!(s.rlb_filter.a1.is_finite());
    }
}

#[test]
fn test_channel_weights_match_bs1770() {
    assert!((ChannelRole::FrontLeft.bs1770_weight() - 1.0).abs() < 1.0e-12);
    assert!((ChannelRole::FrontRight.bs1770_weight() - 1.0).abs() < 1.0e-12);
    assert!((ChannelRole::Center.bs1770_weight() - 1.0).abs() < 1.0e-12);
    assert!((ChannelRole::Lfe.bs1770_weight() - 0.0).abs() < 1.0e-12);
    assert!((ChannelRole::SurroundLeft.bs1770_weight() - 1.41).abs() < 1.0e-12);
    assert!((ChannelRole::SurroundRight.bs1770_weight() - 1.41).abs() < 1.0e-12);
    assert_eq!(ChannelRole::Lfe.label(), "LFE");
    assert_eq!(fir_phase_count(), 4);
}

#[test]
fn test_dual_gated_integration_filters_silence_and_quiet_blocks() {
    let mut blocks = vec![
        make_block(0, -78.0),
        make_block(1, -35.0),
        make_block(2, -18.0),
        make_block(3, -17.0),
        make_block(4, -19.0),
    ];

    let result = compute_dual_gated_integrated(&mut blocks, -70.0, -10.0);
    assert_eq!(result.total_blocks, 5);
    assert_eq!(result.absolute_gated_blocks, 4);
    assert_eq!(result.relative_gated_blocks, 3);
    assert!(!blocks[0].passed_absolute_gate);
    assert!(blocks[1].passed_absolute_gate);
    assert!(!blocks[1].passed_relative_gate);
    assert!(blocks[2].passed_relative_gate);
    assert!(blocks[3].passed_relative_gate);
    assert!(blocks[4].passed_relative_gate);

    if let Some(integrated) = result.integrated_lufs {
        assert!((integrated - (-17.92)).abs() < 0.25);
    } else {
        assert!(result.integrated_lufs.is_some());
    }
}

#[test]
fn test_loudness_range_percentiles_and_relative_gate() {
    let mut blocks = Vec::new();
    for idx in 0..10 {
        blocks.push(make_block(idx, -24.0 + idx as f64));
    }
    blocks.push(make_block(10, -75.0));

    let lra_res = compute_loudness_range(&mut blocks, -70.0, -20.0, 0.10, 0.95);
    assert!(lra_res.is_ok());
    if let Ok(res) = lra_res {
        assert_eq!(res.absolute_gated_blocks, 10);
        assert_eq!(res.relative_gated_blocks, 10);
        if let Some(lra) = res.lra_lu {
            assert!((lra - 7.65).abs() < 0.15);
        } else {
            assert!(res.lra_lu.is_some());
        }
    }
}

#[test]
fn test_true_peak_violation_logging_and_compliance() {
    let mut config = match GateConfig::ebu_r128_default(
        48_000,
        vec![ChannelRole::FrontLeft, ChannelRole::FrontRight],
    ) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    config.max_violation_records = 128;

    let mut analyzer = match EbuR128GateAnalyzer::new(config, -1.0) {
        Ok(a) => a,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };

    let frames = 24_000u64;
    for idx in 0..frames {
        let amp = if (10_000..10_020).contains(&idx) {
            0.98
        } else {
            0.12
        };
        let s = sine_sample(48_000, 1000.0, amp, idx);
        let push_res = analyzer.push_frame(&[s, s]);
        assert!(push_res.is_ok());
    }

    let registry = TargetProfileRegistry::with_standard_profiles();
    let report = match analyzer.finalize(&registry) {
        Ok(r) => r,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };

    assert_eq!(report.total_frames, frames);
    assert!(!report.momentary_blocks.is_empty());
    assert!(report.true_peak.max_true_peak_dbtp > -0.5);
    assert!(report.true_peak.violation_count > 0);
    assert!(report.exceeded_channels.contains(&0));
    assert!(report.exceeded_channels.contains(&1));

    if let Some(ebu) = report.platform_reports.get("ebu_r128_broadcast") {
        assert_eq!(ebu.status, ComplianceStatus::NonCompliant);
        assert!(!ebu.violations.is_empty());
    } else {
        assert!(report.platform_reports.contains_key("ebu_r128_broadcast"));
    }
}

#[test]
fn test_max_violations_limit_enforced() {
    let mut config = match GateConfig::ebu_r128_default(48_000, vec![ChannelRole::FrontLeft]) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    config.max_violation_records = 2;

    let mut analyzer = match EbuR128GateAnalyzer::new(config, -1.0) {
        Ok(a) => a,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };

    let mut hit_limit = false;
    for _ in 0..10 {
        if let Err(err) = analyzer.push_frame(&[1.2]) {
            assert_eq!(err, LoudnessGateError::MaxViolationsExceeded { limit: 2 });
            assert!(err.to_string().contains("超标记录数量超过上限"));
            hit_limit = true;
            break;
        }
    }
    assert!(hit_limit);
}

#[test]
fn test_target_profile_registry_duplicate_and_unknown() {
    let mut registry = TargetProfileRegistry::with_standard_profiles();
    assert!(registry.profile_ids().len() >= 7);
    assert!(registry.get("streaming_spotify").is_ok());
    assert_eq!(
        registry.get("nonexistent").err(),
        Some(LoudnessGateError::UnknownTargetProfile {
            profile_id: String::from("nonexistent")
        })
    );

    let dup = PlatformTargetProfile {
        profile_id: String::from("streaming_spotify"),
        display_name: String::from("重复规范"),
        target_integrated_lufs: -14.0,
        tolerance_lu: 1.0,
        max_true_peak_dbtp: -1.0,
        min_lra_lu: None,
        max_lra_lu: None,
    };
    assert_eq!(
        registry.register(dup).err(),
        Some(LoudnessGateError::DuplicateTargetProfile {
            profile_id: String::from("streaming_spotify")
        })
    );
}

#[test]
fn test_analyzer_error_messages_are_chinese_and_reset_works() {
    let config = match GateConfig::ebu_r128_default(
        48_000,
        vec![ChannelRole::FrontLeft, ChannelRole::FrontRight],
    ) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };

    let mut analyzer = match EbuR128GateAnalyzer::new(config, -1.0) {
        Ok(a) => a,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };

    let mismatch = analyzer.push_frame(&[0.0]);
    assert!(mismatch.is_err());
    if let Err(err) = mismatch {
        assert!(err.to_string().contains("声道数不匹配"));
    }

    let non_finite = analyzer.push_frame(&[f64::NAN, 0.0]);
    assert!(non_finite.is_err());
    if let Err(err) = non_finite {
        assert!(err.to_string().contains("非有限"));
    }

    let interleaved_err = analyzer.push_interleaved(&[0.0, 0.0, 0.0]);
    assert!(interleaved_err.is_err());
    if let Err(err) = interleaved_err {
        assert!(err.to_string().contains("交错采样长度无效"));
    }

    let ok_interleaved = analyzer.push_interleaved(&[0.0, 0.0, 0.1, -0.1]);
    assert!(ok_interleaved.is_ok());

    analyzer.reset();
    let registry = TargetProfileRegistry::with_standard_profiles();
    let empty_report = analyzer.finalize(&registry);
    assert!(empty_report.is_ok());
    if let Ok(rep) = empty_report {
        assert_eq!(rep.total_frames, 0);
        assert!(rep.integrated.integrated_lufs.is_none());
        if let Some(ebu) = rep.platform_reports.get("ebu_r128_broadcast") {
            assert_eq!(ebu.status, ComplianceStatus::InsufficientProgram);
        }
    }
}
