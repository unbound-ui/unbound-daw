use super::*;

fn sine_stereo_interleaved(
    sample_rate: u32,
    freq_hz: f64,
    amplitude: f64,
    duration_ms: u64,
) -> Vec<f64> {
    let frames = ((sample_rate as u128 * duration_ms as u128) / 1000) as usize;
    let mut out = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let t = i as f64 / sample_rate as f64;
        let s = amplitude * (2.0 * PI * freq_hz * t).sin();
        out.push(s);
        out.push(s);
    }
    out
}

fn synthetic_block(
    timestamp_ms: u64,
    duration_ms: u64,
    momentary_lufs: f64,
    short_term_lufs: f64,
    true_peak_dbtp: f64,
    sample_peak_dbfs: f64,
    left_lufs: f64,
    right_lufs: f64,
) -> LoudnessBlock {
    let mut channel_energies = BTreeMap::new();
    channel_energies.insert(ChannelRole::Left, lufs_to_mean_square(left_lufs));
    channel_energies.insert(ChannelRole::Right, lufs_to_mean_square(right_lufs));
    LoudnessBlock {
        timestamp_ms,
        duration_ms,
        momentary_lufs,
        short_term_lufs,
        block_energy: lufs_to_mean_square(momentary_lufs),
        true_peak_dbtp,
        sample_peak_dbfs,
        is_above_absolute_gate: momentary_lufs > ABSOLUTE_GATE_LUFS,
        channel_energies,
    }
}

#[test]
fn test_all_builtin_standards_validate() {
    let registry = ProfileRegistry::with_builtin_presets();
    assert!(!registry.is_empty());
    assert_eq!(registry.len(), LoudnessStandard::all_builtin().len());
    for key in registry.list_keys() {
        let profile = registry.get(&key);
        assert!(profile.is_ok());
        if let Ok(p) = profile {
            assert!(p.validate().is_ok());
            assert!(!p.name.is_empty());
            assert!(!p.standard.display_name_zh().is_empty());
            assert_eq!(p.standard.code_name(), key);
            assert!(p.integrated_lower_bound_lufs() < p.integrated_upper_bound_lufs());
            assert!(p.effective_limiter_ceiling_dbtp(0.1) <= p.max_true_peak_dbtp);
        }
    }
    let default_registry = ProfileRegistry::default();
    assert_eq!(default_registry.len(), registry.len());
}

#[test]
fn test_profile_registry_register_duplicate_and_strictest() {
    let mut registry = ProfileRegistry::with_builtin_presets();
    let custom = ComplianceProfile {
        name: "自定义广电母带".to_string(),
        standard: LoudnessStandard::Custom,
        target_integrated_lufs: -23.0,
        integrated_tolerance_lu: 0.5,
        max_true_peak_dbtp: -3.0,
        max_momentary_lufs: Some(-16.0),
        max_short_term_lufs: Some(-18.0),
        min_lra_lu: 3.0,
        max_lra_lu: 14.0,
        max_true_peak_overshoots: 0,
        require_dialnorm_alignment: true,
        expected_dialnorm_db: Some(-23.0),
        max_channel_balance_drift_db: 2.5,
    };
    assert!(registry.register("custom_strict", custom.clone()).is_ok());
    let dup = registry.register("custom_strict", custom);
    assert!(matches!(
        dup,
        Err(LoudnessComplianceError::DuplicateProfileName { .. })
    ));

    let missing = registry.get("nonexistent_preset");
    assert!(matches!(
        missing,
        Err(LoudnessComplianceError::UnknownProfilePreset { .. })
    ));

    let strictest = registry.find_strictest_true_peak_ceiling(&[
        "ebu_r128_broadcast",
        "atsc_a85_broadcast",
        "custom_strict",
    ]);
    assert_eq!(strictest, Ok(-3.0));
    assert!(registry.find_strictest_true_peak_ceiling(&[]).is_err());
}

#[test]
fn test_profile_validation_errors_are_chinese() {
    let mut p = ComplianceProfile::from_standard(LoudnessStandard::EbuR128Broadcast);
    p.target_integrated_lufs = -1.0;
    let err = p.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("目标综合响度"));
    }

    p = ComplianceProfile::from_standard(LoudnessStandard::EbuR128Broadcast);
    p.max_true_peak_dbtp = 2.0;
    assert!(p.validate().is_err());

    p = ComplianceProfile::from_standard(LoudnessStandard::EbuR128Broadcast);
    p.min_lra_lu = 25.0;
    assert!(p.validate().is_err());

    p = ComplianceProfile::from_standard(LoudnessStandard::EbuR128Broadcast);
    p.max_momentary_lufs = Some(-30.0);
    assert!(p.validate().is_err());

    p = ComplianceProfile::from_standard(LoudnessStandard::EbuR128Broadcast);
    p.max_short_term_lufs = Some(-30.0);
    assert!(p.validate().is_err());

    p = ComplianceProfile::from_standard(LoudnessStandard::EbuR128Broadcast);
    p.expected_dialnorm_db = Some(-50.0);
    assert!(p.validate().is_err());

    p = ComplianceProfile::from_standard(LoudnessStandard::EbuR128Broadcast);
    p.max_channel_balance_drift_db = 0.1;
    assert!(p.validate().is_err());

    p = ComplianceProfile::from_standard(LoudnessStandard::EbuR128Broadcast);
    p.integrated_tolerance_lu = 10.0;
    assert!(p.validate().is_err());
}

#[test]
fn test_channel_roles_and_layouts() {
    assert!((ChannelRole::Left.bs1770_weight() - 1.0).abs() < 1e-9);
    assert!((ChannelRole::Lfe.bs1770_weight() - 0.0).abs() < 1e-9);
    assert!((ChannelRole::LeftSurround.bs1770_weight() - 1.41).abs() < 1e-9);
    assert!((ChannelRole::TopFrontRight.bs1770_weight() - 1.41).abs() < 1e-9);
    assert!(ChannelRole::Left.is_front_pair_member());
    assert!(!ChannelRole::Center.is_front_pair_member());
    assert!(!ChannelRole::Lfe.display_name_zh().is_empty());

    assert_eq!(ChannelLayout::Mono.channel_count(), 1);
    assert_eq!(ChannelLayout::Stereo.channel_count(), 2);
    assert_eq!(ChannelLayout::Surround51.channel_count(), 6);
    assert_eq!(ChannelLayout::Surround71.channel_count(), 8);
    assert_eq!(ChannelLayout::Atmos512.channel_count(), 8);
    assert!(ChannelLayout::Surround51.validate().is_ok());

    assert!(ChannelLayout::Custom(vec![]).validate().is_err());
    assert!(
        ChannelLayout::Custom(vec![ChannelRole::Lfe])
            .validate()
            .is_err()
    );
    assert!(
        ChannelLayout::Custom(vec![ChannelRole::Left, ChannelRole::Left])
            .validate()
            .is_err()
    );
}

#[test]
fn test_db_and_lufs_conversions() {
    assert!((dbfs_to_linear(0.0) - 1.0).abs() < 1e-9);
    assert!((linear_to_dbfs(1.0) - 0.0).abs() < 1e-9);
    assert!((linear_to_dbfs(0.5) - (-6.0205999)).abs() < 1e-4);
    assert_eq!(linear_to_dbfs(0.0), MIN_LOUDNESS_FLOOR_LUFS);
    assert_eq!(dbfs_to_linear(-200.0), 0.0);

    let lufs = -23.0;
    let ms = lufs_to_mean_square(lufs);
    let back = mean_square_to_lufs(ms);
    assert!((back - lufs).abs() < 1e-6);
    assert_eq!(mean_square_to_lufs(0.0), MIN_LOUDNESS_FLOOR_LUFS);
    assert_eq!(lufs_to_mean_square(-200.0), 0.0);
    assert!(ensure_finite(1.0, "ok").is_ok());
    assert!(ensure_finite(f64::NAN, "nan").is_err());
    assert!(ensure_finite(f64::INFINITY, "inf").is_err());
}

#[test]
fn test_k_weighting_filter_48k_and_44k() -> Result<(), LoudnessComplianceError> {
    let mut f48 = KWeightingFilter::new(48_000, 2)?;
    assert_eq!(f48.sample_rate_hz(), 48_000);
    let (s1, s2) = f48.coeffs();
    assert!(s1.b0.is_finite() && s2.b0.is_finite());
    let y0 = f48.process_sample(0, 0.25)?;
    assert!(y0.is_finite());
    f48.reset();
    let y1 = f48.process_sample(0, 0.25)?;
    assert!((y0 - y1).abs() < 1e-12);
    assert!(f48.process_sample(5, 0.1).is_err());
    assert!(f48.process_sample(0, f64::NAN).is_err());

    let mut f44 = KWeightingFilter::new(44_100, 1)?;
    let mut max_out = 0.0_f64;
    for i in 0..4410 {
        let s = 0.1 * (2.0 * PI * 1000.0 * i as f64 / 44_100.0).sin();
        let out = f44.process_sample(0, s)?;
        if out.abs() > max_out {
            max_out = out.abs();
        }
    }
    assert!(max_out > 0.09);

    assert!(KWeightingFilter::new(4_000, 2).is_err());
    assert!(KWeightingFilter::new(48_000, 0).is_err());
    Ok(())
}

#[test]
fn test_true_peak_estimator_detects_intersample_peak() -> Result<(), LoudnessComplianceError> {
    let est = TruePeakEstimator::new(4)?;
    assert_eq!(est.oversampling_factor(), 4);
    assert!(TruePeakEstimator::new(3).is_err());

    let empty = est.estimate_peak_linear(&[])?;
    assert_eq!(empty, 0.0);

    let signal = vec![0.0, 0.9, 0.9, -0.9, -0.9, 0.9, 0.9, -0.9, -0.9, 0.0];
    let tp_lin = est.estimate_peak_linear(&signal)?;
    let tp_db = est.estimate_peak_dbtp(&signal)?;
    assert!(tp_lin >= 0.9);
    assert!(tp_db >= linear_to_dbfs(0.9));
    assert!(est.estimate_peak_linear(&[f64::NAN]).is_err());
    Ok(())
}

#[test]
fn test_meter_config_validation() {
    let cfg = LoudnessMeterConfig::default();
    assert!(cfg.validate().is_ok());
    assert_eq!(cfg.ms_to_frames(100), 4_800);

    let mut bad = cfg.clone();
    bad.sample_rate_hz = 100;
    assert!(bad.validate().is_err());

    bad = cfg.clone();
    bad.momentary_window_ms = 0;
    assert!(bad.validate().is_err());

    bad = cfg.clone();
    bad.short_term_window_ms = 100;
    assert!(bad.validate().is_err());

    bad = cfg.clone();
    bad.hop_ms = 500;
    assert!(bad.validate().is_err());

    bad = cfg.clone();
    bad.oversampling_factor = 16;
    assert!(bad.validate().is_err());

    bad = cfg.clone();
    bad.lra_low_percentile = 80.0;
    bad.lra_high_percentile = 20.0;
    assert!(bad.validate().is_err());

    bad = cfg;
    bad.max_blocks = 0;
    assert!(bad.validate().is_err());
}

#[test]
fn test_histogram_percentiles() {
    let mut h = LoudnessHistogram::new();
    assert_eq!(h.percentile(50.0), None);
    for i in 0..100 {
        h.record(-30.0 + (i as f64) * 0.1);
    }
    h.record(f64::NAN);
    h.record(-200.0);
    assert_eq!(h.total_samples(), 100);
    assert!(!h.bins().is_empty());
    let p10 = h.percentile(10.0).unwrap_or(-99.0);
    let p95 = h.percentile(95.0).unwrap_or(-99.0);
    assert!(p95 > p10);
}

#[test]
fn test_loudness_meter_interleaved_and_stream_match() -> Result<(), LoudnessComplianceError> {
    let cfg = LoudnessMeterConfig::new_default(48_000, ChannelLayout::Stereo);
    let mut meter = LoudnessMeter::new(cfg.clone())?;
    assert_eq!(meter.config().sample_rate_hz, 48_000);

    let samples = sine_stereo_interleaved(48_000, 1_000.0, 0.1, 1_000);
    let meas = meter.measure_interleaved(&samples)?;
    assert!(meas.integrated_lufs > -25.0 && meas.integrated_lufs < -12.0);
    assert!(meas.total_blocks >= 8);
    assert!(meas.gated_blocks > 0);
    assert!(meas.front_balance_drift_db().unwrap_or(99.0) < 0.01);

    let mut stream = LoudnessStreamMeter::new(cfg)?;
    for chunk in samples.chunks_exact(2) {
        stream.push_frame(chunk)?;
    }
    assert_eq!(stream.buffered_frames(), samples.len() / 2);
    let stream_meas = stream.finalize()?;
    assert!((stream_meas.integrated_lufs - meas.integrated_lufs).abs() < 1e-6);
    stream.reset();
    assert_eq!(stream.buffered_frames(), 0);

    assert!(meter.measure_interleaved(&[]).is_err());
    assert!(meter.measure_interleaved(&[0.0, 0.0, 0.0]).is_err());
    assert!(
        meter
            .measure_planar(&[vec![0.0; 10], vec![0.0; 5]])
            .is_err()
    );
    assert!(meter.measure_planar(&[vec![0.0; 10]]).is_err());
    assert!(meter.measure_planar(&[vec![], vec![]]).is_err());
    Ok(())
}

#[test]
fn test_audit_compliant_vs_non_compliant_and_merging() -> Result<(), LoudnessComplianceError> {
    let cfg = LoudnessMeterConfig::default();
    let ebu = ComplianceProfile::from_standard(LoudnessStandard::EbuR128Broadcast);

    let mut ok_blocks = Vec::new();
    for i in 0..20 {
        let lufs = -26.0 + (i % 6) as f64;
        ok_blocks.push(synthetic_block(
            i * 100,
            100,
            lufs,
            lufs,
            -2.5,
            -2.8,
            lufs,
            lufs,
        ));
    }
    let ok_meas = LoudnessMeter::measure_from_blocks(&cfg, ok_blocks)?;
    let ok_report = audit_measurement(&ebu, &ok_meas, 250)?;
    assert_eq!(ok_report.verdict, ComplianceVerdict::Compliant);
    assert!(ok_report.delivery_score >= 95.0);
    assert!(ok_report.failed_checks.is_empty());

    let mut bad_blocks = Vec::new();
    for i in 0..20 {
        let tp = if (3..=5).contains(&i) || (7..=8).contains(&i) {
            0.4
        } else {
            -2.0
        };
        let mom = if (3..=6).contains(&i) { -12.0 } else { -19.0 };
        let st = if (2..=9).contains(&i) { -16.0 } else { -20.0 };
        bad_blocks.push(synthetic_block(
            i * 100,
            100,
            mom,
            st,
            tp,
            -0.5,
            -18.0,
            -25.0,
        ));
    }
    let bad_meas = LoudnessMeter::measure_from_blocks(&cfg, bad_blocks)?;
    let bad_report = audit_measurement(&ebu, &bad_meas, 250)?;
    assert_eq!(bad_report.verdict, ComplianceVerdict::NonCompliant);
    assert!(bad_report.delivery_score < 60.0);
    assert!(!bad_report.violations.is_empty());
    assert!(
        bad_report
            .violation_counts_by_kind
            .contains_key(&ViolationKind::TruePeakExceeded)
    );
    assert!(
        bad_report
            .violation_counts_by_kind
            .contains_key(&ViolationKind::ChannelBalanceDrift)
    );

    let in_range = filter_violations_in_range(&bad_report, 200, 900)?;
    assert!(!in_range.is_empty());
    assert!(filter_violations_in_range(&bad_report, 900, 200).is_err());

    let text = format_audit_report_text(&bad_report);
    assert!(text.contains("不合规"));
    assert!(text.contains("真峰值"));
    let csv = format_compliance_csv_rows(&bad_report);
    assert!(csv.starts_with("id,severity,kind,start_tc,end_tc"));

    let delta = compare_audit_reports(&bad_report, &ok_report);
    assert!(delta.resolved_violations > 0);
    assert!(delta.score_delta > 0.0);
    Ok(())
}

#[test]
fn test_batch_audit_and_dialnorm_alignment() -> Result<(), LoudnessComplianceError> {
    let cfg = LoudnessMeterConfig::default();
    let mut blocks = Vec::new();
    for i in 0..10 {
        blocks.push(synthetic_block(
            i * 100,
            100,
            -18.0,
            -18.0,
            -1.2,
            -1.5,
            -18.0,
            -18.0,
        ));
    }
    let meas = LoudnessMeter::measure_from_blocks(&cfg, blocks)?;

    let mut profiles = BTreeMap::new();
    profiles.insert(
        "atsc".to_string(),
        ComplianceProfile::from_standard(LoudnessStandard::AtscA85Broadcast),
    );
    profiles.insert(
        "spotify".to_string(),
        ComplianceProfile::from_standard(LoudnessStandard::SpotifyStreaming),
    );
    let reports = batch_audit(&profiles, &meas, 250)?;
    assert_eq!(reports.len(), 2);
    if let Some(atsc) = reports.get("atsc") {
        assert!(
            atsc.violation_counts_by_kind
                .contains_key(&ViolationKind::InvalidDialnormOffset)
        );
    }
    Ok(())
}

#[test]
fn test_normalization_advice_and_limiter_spec_validation() -> Result<(), LoudnessComplianceError> {
    let cfg = LoudnessMeterConfig::default();
    let ebu = ComplianceProfile::from_standard(LoudnessStandard::EbuR128Broadcast);

    let quiet_blocks = vec![synthetic_block(
        0, 100, -30.0, -30.0, -15.0, -15.0, -30.0, -30.0,
    )];
    let quiet_meas = LoudnessMeter::measure_from_blocks(&cfg, quiet_blocks)?;
    let advice_linear = build_normalization_advice(&ebu, &quiet_meas)?;
    assert_eq!(advice_linear.mode, GainAdjustmentMode::LinearGainOnly);
    assert!(advice_linear.safe_for_single_pass);
    let spec_linear = build_export_limiter_spec(&ebu, &advice_linear)?;
    assert_eq!(spec_linear.topology, LimiterTopology::BrickwallTruePeak);
    assert!(validate_limiter_against_profile(&spec_linear, &ebu, &advice_linear)?.is_compliant);

    let hot_blocks = vec![synthetic_block(
        0, 100, -28.0, -28.0, -2.0, -2.0, -28.0, -28.0,
    )];
    let hot_meas = LoudnessMeter::measure_from_blocks(&cfg, hot_blocks)?;
    let advice_lim = build_normalization_advice(&ebu, &hot_meas)?;
    assert_eq!(advice_lim.mode, GainAdjustmentMode::GainWithTruePeakLimiter);
    let spec_lim = build_export_limiter_spec(&ebu, &advice_lim)?;
    assert_eq!(spec_lim.topology, LimiterTopology::LookaheadDualStage);

    let extreme_blocks = vec![synthetic_block(
        0, 100, -36.0, -36.0, -2.0, -2.0, -36.0, -36.0,
    )];
    let extreme_meas = LoudnessMeter::measure_from_blocks(&cfg, extreme_blocks)?;
    let advice_two = build_normalization_advice(&ebu, &extreme_meas)?;
    assert_eq!(advice_two.mode, GainAdjustmentMode::TwoPassDynamicNormalize);
    assert!(!advice_two.safe_for_single_pass);
    let spec_two = build_export_limiter_spec(&ebu, &advice_two)?;
    assert_eq!(spec_two.topology, LimiterTopology::BroadcastMultibandSafety);
    let check_two = validate_limiter_against_profile(&spec_two, &ebu, &advice_two)?;
    assert!(!check_two.is_compliant);

    let mut bad_spec = spec_linear.clone();
    bad_spec.ceiling_dbtp = 0.0;
    bad_spec.auto_makeup_disabled = false;
    bad_spec.oversampling_factor = 2;
    let check_bad = validate_limiter_against_profile(&bad_spec, &ebu, &advice_linear)?;
    assert!(!check_bad.is_compliant);
    assert!(check_bad.issues_zh.len() >= 3);

    bad_spec.target_bit_depth = 12;
    assert!(bad_spec.validate().is_err());
    Ok(())
}

#[test]
fn test_apply_gain_and_limit_plus_pipeline() -> Result<(), LoudnessComplianceError> {
    let cfg = LoudnessMeterConfig::new_default(48_000, ChannelLayout::Stereo);
    let ebu = ComplianceProfile::from_standard(LoudnessStandard::EbuR128Broadcast);
    let pipeline = ExportCompliancePipeline::new(cfg, ebu)?.with_merge_gap_ms(200);

    let loud_samples = sine_stereo_interleaved(48_000, 1_000.0, 0.85, 800);
    let (processed, result) = pipeline.run_interleaved(&loud_samples)?;
    assert_eq!(processed.len(), loud_samples.len());
    assert!(result.pre_audit.integrated_lufs > result.post_audit.integrated_lufs);
    assert!(result.limiter_stats.peak_after_dbtp <= -1.0);
    assert!(result.limiter_stats.total_samples == loud_samples.len());
    assert!(result.is_delivery_ready || result.post_audit.verdict != ComplianceVerdict::Compliant);

    let spec = ExportLimiterSpec {
        topology: LimiterTopology::BrickwallTruePeak,
        ceiling_dbtp: -1.5,
        lookahead_ms: 2.0,
        attack_ms: 0.1,
        release_ms: 100.0,
        hold_ms: 2.0,
        oversampling_factor: 4,
        auto_makeup_disabled: true,
        max_allowed_gr_db: 6.0,
        stereo_link_percent: 100.0,
        isp_guard_margin_db: 0.1,
        dither_recommended: true,
        target_bit_depth: 24,
    };
    let (limited, stats) = apply_gain_and_true_peak_limit(&loud_samples, 2, 6.0, &spec)?;
    assert_eq!(limited.len(), loud_samples.len());
    assert!(stats.max_gain_reduction_db > 0.0);
    assert!(stats.limited_sample_count > 0);
    assert!(stats.peak_after_dbtp <= -1.49);

    assert!(apply_gain_and_true_peak_limit(&[], 2, 0.0, &spec).is_err());
    assert!(apply_gain_and_true_peak_limit(&[0.1, 0.2], 0, 0.0, &spec).is_err());
    assert!(apply_gain_and_true_peak_limit(&[0.1, 0.2, 0.3], 2, 0.0, &spec).is_err());
    assert!(apply_gain_and_true_peak_limit(&[0.1, 0.2], 2, 100.0, &spec).is_err());
    Ok(())
}

#[test]
fn test_timecode_formatting_and_error_display_variants() {
    assert_eq!(format_timecode_ms(0), "00:00:00.000");
    assert_eq!(format_timecode_ms(3_723_456), "01:02:03.456");

    let errs = vec![
        LoudnessComplianceError::InvalidSampleRate { sample_rate_hz: 1 },
        LoudnessComplianceError::InvalidChannelLayout {
            reason: "测试".to_string(),
        },
        LoudnessComplianceError::EmptyAudioBuffer,
        LoudnessComplianceError::MismatchedChannelSamples {
            expected: 10,
            actual: 8,
            channel_index: 1,
        },
        LoudnessComplianceError::InvalidInterleavedLength {
            length: 3,
            channels: 2,
        },
        LoudnessComplianceError::InvalidTimingParameter {
            name: "hop_ms".to_string(),
            value_ms: 0,
        },
        LoudnessComplianceError::InvalidOversamplingFactor { factor: 3 },
        LoudnessComplianceError::InvalidProfileParameter {
            name: "p".to_string(),
            value: 1.0,
            reason: "测试".to_string(),
        },
        LoudnessComplianceError::InvalidLimiterParameter {
            name: "l".to_string(),
            value: 1.0,
            reason: "测试".to_string(),
        },
        LoudnessComplianceError::NonFiniteNumericValue {
            context: "测试".to_string(),
        },
        LoudnessComplianceError::UnknownProfilePreset {
            name: "x".to_string(),
        },
        LoudnessComplianceError::DuplicateProfileName {
            name: "x".to_string(),
        },
        LoudnessComplianceError::InvalidTimeRange {
            start_ms: 5,
            end_ms: 1,
        },
        LoudnessComplianceError::BlockBudgetExceeded {
            actual: 10,
            max_allowed: 5,
        },
        LoudnessComplianceError::EmptyBlockSeries,
        LoudnessComplianceError::InvalidPercentileRange {
            low: 90.0,
            high: 10.0,
        },
        LoudnessComplianceError::UnsupportedBitDepth { bit_depth: 12 },
        LoudnessComplianceError::InvalidGainValue { gain_db: 99.0 },
    ];
    for e in errs {
        assert!(!e.to_string().is_empty());
    }
    assert!(LoudnessMeter::measure_from_blocks(&LoudnessMeterConfig::default(), vec![]).is_err());
}
