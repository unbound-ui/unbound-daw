use super::*;

fn sample_format(
    sample_rate_hz: u32,
    bit_depth: u16,
    channel_count: u16,
    seconds: u64,
) -> AudioFormatSpec {
    AudioFormatSpec {
        sample_rate_hz,
        bit_depth,
        channel_count,
        frame_count: u64::from(sample_rate_hz) * seconds,
    }
}

fn compliant_ebu_master() -> DeliveryAsset {
    DeliveryAsset {
        asset_id: String::from("master-001"),
        display_name: String::from("主母带立体声"),
        role: DeliveryAssetRole::Master,
        format: sample_format(48_000, 24, 2, 120),
        metrics: LoudnessMetrics {
            integrated_lufs: -23.0,
            true_peak_dbtp: -1.5,
            loudness_range_lu: 8.5,
            max_short_term_lufs: Some(-19.2),
            max_momentary_lufs: Some(-16.0),
            head_silence_ms: 250.0,
            tail_silence_ms: 800.0,
            dc_offset_linear: 0.0001,
            is_all_silent: false,
        },
    }
}

fn compliant_stem(asset_id: &str, name: &str, category: StemCategory, lufs: f64) -> DeliveryAsset {
    DeliveryAsset {
        asset_id: String::from(asset_id),
        display_name: String::from(name),
        role: DeliveryAssetRole::Stem(category),
        format: sample_format(48_000, 24, 2, 120),
        metrics: LoudnessMetrics {
            integrated_lufs: lufs,
            true_peak_dbtp: -3.2,
            loudness_range_lu: 10.0,
            max_short_term_lufs: Some(-20.0),
            max_momentary_lufs: Some(-17.5),
            head_silence_ms: 250.0,
            tail_silence_ms: 800.0,
            dc_offset_linear: 0.0002,
            is_all_silent: false,
        },
    }
}

#[test]
fn ebu_r128_master_passes_all_checks() {
    let checker = match DeliveryLoudnessChecker::for_target(DeliveryTarget::EbuR128) {
        Ok(c) => c,
        Err(err) => {
            assert_eq!("", err.to_string());
            return;
        }
    };
    let asset = compliant_ebu_master();
    let report = match checker.check_asset(&asset) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!("", err.to_string());
            return;
        }
    };
    assert!(report.passed);
    assert_eq!(report.error_count, 0);
    assert_eq!(report.warning_count, 0);
    assert!(report.findings.is_empty());
    assert!(report.gain_recommendation.is_some());
    assert_eq!(checker.profile().target, DeliveryTarget::EbuR128);
}

#[test]
fn atsc_a85_detects_true_peak_and_loudness_violations() {
    let checker = match DeliveryLoudnessChecker::for_target(DeliveryTarget::AtscA85) {
        Ok(c) => c,
        Err(err) => {
            assert_eq!("", err.to_string());
            return;
        }
    };
    let mut asset = compliant_ebu_master();
    asset.metrics.integrated_lufs = -20.5;
    asset.metrics.true_peak_dbtp = -1.2;
    asset.metrics.loudness_range_lu = 22.0;
    asset.metrics.max_short_term_lufs = Some(-16.5);

    let report = match checker.check_asset(&asset) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!("", err.to_string());
            return;
        }
    };
    assert!(!report.passed);
    assert_eq!(report.error_count, 4);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.rule == CheckRuleCode::IntegratedLoudness && f.message.contains("偏高"))
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.rule == CheckRuleCode::TruePeakCeiling && f.message.contains("真峰值"))
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.rule == CheckRuleCode::LoudnessRange && f.message.contains("动态起伏过大"))
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.rule == CheckRuleCode::ShortTermMaxLoudness)
    );
}

#[test]
fn streaming_platforms_multi_target_matrix_evaluates_independently() {
    let master = DeliveryAsset {
        asset_id: String::from("master-stream"),
        display_name: String::from("流媒体母带"),
        role: DeliveryAssetRole::Master,
        format: sample_format(44_100, 24, 2, 180),
        metrics: LoudnessMetrics {
            integrated_lufs: -14.2,
            true_peak_dbtp: -1.4,
            loudness_range_lu: 7.5,
            max_short_term_lufs: None,
            max_momentary_lufs: None,
            head_silence_ms: 120.0,
            tail_silence_ms: 450.0,
            dc_offset_linear: 0.0001,
            is_all_silent: false,
        },
    };
    let package = DeliveryPackage {
        package_id: String::from("pkg-stream-01"),
        project_name: String::from("夏日单曲"),
        assets: vec![master],
    };

    let targets = [
        DeliveryTarget::Spotify,
        DeliveryTarget::AppleMusic,
        DeliveryTarget::YouTube,
        DeliveryTarget::Tidal,
        DeliveryTarget::AmazonMusic,
        DeliveryTarget::NetEaseCloudMusic,
        DeliveryTarget::QqMusic,
    ];

    let matrix = match DeliveryLoudnessChecker::check_package_across_targets(&package, &targets) {
        Ok(m) => m,
        Err(err) => {
            assert_eq!("", err.to_string());
            return;
        }
    };
    assert_eq!(matrix.len(), 7);
    assert!(matrix[&DeliveryTarget::Spotify].passed);
    assert!(matrix[&DeliveryTarget::YouTube].passed);
    assert!(matrix[&DeliveryTarget::Tidal].passed);
    assert!(matrix[&DeliveryTarget::NetEaseCloudMusic].passed);
    assert!(matrix[&DeliveryTarget::QqMusic].passed);
    assert!(!matrix[&DeliveryTarget::AppleMusic].passed);
    assert!(!matrix[&DeliveryTarget::AmazonMusic].passed);
}

#[test]
fn silence_edges_dc_offset_and_all_silent_checks_trigger_properly() {
    let checker = match DeliveryLoudnessChecker::for_target(DeliveryTarget::Spotify) {
        Ok(c) => c,
        Err(err) => {
            assert_eq!("", err.to_string());
            return;
        }
    };
    let mut asset = compliant_ebu_master();
    asset.metrics.integrated_lufs = -14.0;
    asset.metrics.true_peak_dbtp = -1.1;
    asset.metrics.head_silence_ms = 10.0;
    asset.metrics.tail_silence_ms = 50.0;
    asset.metrics.dc_offset_linear = -0.005;

    let report = match checker.check_asset(&asset) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!("", err.to_string());
            return;
        }
    };
    assert!(!report.passed);
    assert!(report.findings.iter().any(|f| {
        f.rule == CheckRuleCode::HeadSilenceDuration && f.severity == FindingSeverity::Error
    }));
    assert!(report.findings.iter().any(|f| {
        f.rule == CheckRuleCode::TailSilenceDuration && f.severity == FindingSeverity::Error
    }));
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.rule == CheckRuleCode::DcOffset && f.severity == FindingSeverity::Error)
    );
    assert!(report.findings.iter().any(|f| {
        f.rule == CheckRuleCode::TruePeakCeiling && f.severity == FindingSeverity::Warning
    }));

    let mut long_silence = compliant_ebu_master();
    long_silence.metrics.integrated_lufs = -14.0;
    long_silence.metrics.true_peak_dbtp = -2.0;
    long_silence.metrics.head_silence_ms = 3_000.0;
    long_silence.metrics.tail_silence_ms = 6_500.0;
    let long_report = match checker.check_asset(&long_silence) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!("", err.to_string());
            return;
        }
    };
    assert!(long_report.passed);
    assert_eq!(long_report.warning_count, 2);

    let mut silent_asset = compliant_ebu_master();
    silent_asset.metrics.is_all_silent = true;
    let silent_report = match checker.check_asset(&silent_asset) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!("", err.to_string());
            return;
        }
    };
    assert!(!silent_report.passed);
    assert!(silent_report.findings.iter().any(|f| {
        f.rule == CheckRuleCode::FullTrackSilence && f.severity == FindingSeverity::Error
    }));
    assert!(silent_report.gain_recommendation.is_none());
}

#[test]
fn package_consistency_catches_sample_rate_bit_depth_duration_and_loud_stem() {
    let checker = match DeliveryLoudnessChecker::for_target(DeliveryTarget::EbuR128) {
        Ok(c) => c,
        Err(err) => {
            assert_eq!("", err.to_string());
            return;
        }
    };

    let master = compliant_ebu_master();
    let mut bad_sr_stem = compliant_stem("stem-vox", "人声", StemCategory::Vocals, -26.0);
    bad_sr_stem.format.sample_rate_hz = 96_000;
    bad_sr_stem.format.frame_count = 96_000 * 120;

    let mut bad_bd_stem = compliant_stem("stem-drum", "鼓组", StemCategory::Drums, -25.0);
    bad_bd_stem.format.bit_depth = 32;

    let mut bad_dur_stem = compliant_stem("stem-bass", "贝斯", StemCategory::Bass, -21.0);
    bad_dur_stem.format.frame_count = 48_000 * 120 + 240;

    let package = DeliveryPackage {
        package_id: String::from("pkg-ebu-01"),
        project_name: String::from("纪录片配乐"),
        assets: vec![master, bad_sr_stem, bad_bd_stem, bad_dur_stem],
    };

    let report = match checker.check_package(&package) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!("", err.to_string());
            return;
        }
    };
    assert!(!report.passed);
    assert_eq!(report.total_assets, 4);
    assert!(
        report
            .rule_violation_counts
            .contains_key(&CheckRuleCode::PackageSampleRateConsistency)
    );
    assert!(
        report
            .rule_violation_counts
            .contains_key(&CheckRuleCode::PackageBitDepthConsistency)
    );
    assert!(
        report
            .rule_violation_counts
            .contains_key(&CheckRuleCode::PackageDurationAlignment)
    );
    assert!(report.package_findings.iter().any(|f| {
        f.rule == CheckRuleCode::StemLoudnessVsMaster && f.severity == FindingSeverity::Warning
    }));
    assert!(report.failed_asset_ids.contains("stem-vox"));
    assert!(report.failed_asset_ids.contains("stem-drum"));
    assert!(report.failed_asset_ids.contains("stem-bass"));
}

#[test]
fn package_missing_master_and_duplicate_ids_and_empty_package() {
    let checker = match DeliveryLoudnessChecker::for_target(DeliveryTarget::EbuR128) {
        Ok(c) => c,
        Err(err) => {
            assert_eq!("", err.to_string());
            return;
        }
    };

    let empty_pkg = DeliveryPackage {
        package_id: String::from("pkg-empty"),
        project_name: String::from("空包"),
        assets: Vec::new(),
    };
    let empty_err = checker.check_package(&empty_pkg);
    assert!(matches!(empty_err, Err(CheckerError::EmptyPackage)));

    let dup_pkg = DeliveryPackage {
        package_id: String::from("pkg-dup"),
        project_name: String::from("重复包"),
        assets: vec![compliant_ebu_master(), compliant_ebu_master()],
    };
    let dup_err = checker.check_package(&dup_pkg);
    assert!(matches!(
        dup_err,
        Err(CheckerError::DuplicateAssetId { .. })
    ));

    let no_master_pkg = DeliveryPackage {
        package_id: String::from("pkg-no-master"),
        project_name: String::from("仅分轨"),
        assets: vec![compliant_stem(
            "stem-1",
            "乐器",
            StemCategory::Instruments,
            -26.0,
        )],
    };
    let report = match checker.check_package(&no_master_pkg) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!("", err.to_string());
            return;
        }
    };
    assert!(!report.passed);
    assert!(
        report
            .package_findings
            .iter()
            .any(|f| f.rule == CheckRuleCode::PackageStructure)
    );
}

#[test]
fn gain_recommendation_flags_true_peak_limiter_requirement() {
    let checker = match DeliveryLoudnessChecker::for_target(DeliveryTarget::Spotify) {
        Ok(c) => c,
        Err(err) => {
            assert_eq!("", err.to_string());
            return;
        }
    };
    let mut asset = compliant_ebu_master();
    asset.metrics.integrated_lufs = -18.0;
    asset.metrics.true_peak_dbtp = -2.0;

    let report = match checker.check_asset(&asset) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!("", err.to_string());
            return;
        }
    };
    let rec = match report.gain_recommendation {
        Some(r) => r,
        None => {
            assert!(false);
            return;
        }
    };
    assert!((rec.recommended_gain_db - 4.0).abs() < 1e-6);
    assert!((rec.projected_true_peak_dbtp - 2.0).abs() < 1e-6);
    assert!(rec.requires_true_peak_limiter);
    assert!(rec.summary_zh.contains("真峰值限制器"));
}

#[test]
fn pcm_measurement_detects_head_tail_silence_dc_offset_and_true_peak() {
    let sr: u32 = 1_000;
    let total_frames: usize = 5_000;
    let channels: usize = 2;
    let mut samples = vec![0.0_f64; total_frames * channels];

    let dc = 0.01_f64;
    for f in 0..total_frames {
        let active = (500..4_200).contains(&f);
        let signal = if active {
            let amp = if f < 2_300 { 0.25 } else { 0.65 };
            let phase = 2.0 * std::f64::consts::PI * 100.0 * (f as f64) / (sr as f64);
            amp * phase.sin()
        } else {
            0.0
        };
        samples[f * channels] = signal + dc;
        samples[f * channels + 1] = signal;
    }

    let format = AudioFormatSpec {
        sample_rate_hz: sr,
        bit_depth: 24,
        channel_count: 2,
        frame_count: total_frames as u64,
    };

    let stats = match DeliveryLoudnessChecker::measure_pcm_interleaved(&samples, format, -35.0) {
        Ok(s) => s,
        Err(err) => {
            assert_eq!("", err.to_string());
            return;
        }
    };
    assert!(!stats.metrics.is_all_silent);
    assert!((stats.metrics.head_silence_ms - 500.0).abs() <= 15.0);
    assert!((stats.metrics.tail_silence_ms - 800.0).abs() <= 15.0);
    assert!((stats.channel_dc_offsets[0] - dc).abs() < 0.002);
    assert!(stats.channel_dc_offsets[1].abs() < 0.002);
    assert!((stats.metrics.dc_offset_linear - stats.channel_dc_offsets[0]).abs() < 1e-9);
    assert!(stats.metrics.true_peak_dbtp >= stats.sample_peak_dbfs - 1e-9);
    assert!(stats.metrics.loudness_range_lu > 0.0);
}

#[test]
fn pcm_measurement_handles_all_silent_and_invalid_buffers() {
    let format = AudioFormatSpec {
        sample_rate_hz: 1_000,
        bit_depth: 24,
        channel_count: 2,
        frame_count: 100,
    };
    let zeros = vec![0.0_f64; 200];
    let silent = match DeliveryLoudnessChecker::measure_pcm_interleaved(&zeros, format, -60.0) {
        Ok(s) => s,
        Err(err) => {
            assert_eq!("", err.to_string());
            return;
        }
    };
    assert!(silent.metrics.is_all_silent);
    assert!((silent.metrics.head_silence_ms - 100.0).abs() < 1e-6);

    let short = vec![0.0_f64; 10];
    assert!(matches!(
        DeliveryLoudnessChecker::measure_pcm_interleaved(&short, format, -60.0),
        Err(CheckerError::InvalidPcmBuffer { .. })
    ));

    let mut with_nan = vec![0.0_f64; 200];
    with_nan[5] = f64::NAN;
    assert!(matches!(
        DeliveryLoudnessChecker::measure_pcm_interleaved(&with_nan, format, -60.0),
        Err(CheckerError::InvalidPcmBuffer { .. })
    ));
}

#[test]
fn custom_profile_validation_and_strict_warning_mode() {
    let mut bad_profile = DeliverySpecProfile::for_target(DeliveryTarget::Custom);
    bad_profile.min_lra_lu = 20.0;
    bad_profile.max_lra_lu = 10.0;
    let err = DeliveryLoudnessChecker::new(bad_profile);
    assert!(matches!(err, Err(CheckerError::InvalidProfile { .. })));

    let mut strict_profile = DeliverySpecProfile::for_target(DeliveryTarget::Custom);
    strict_profile.treat_warnings_as_errors = true;
    strict_profile.max_momentary_lufs = Some(-12.0);
    let checker = match DeliveryLoudnessChecker::new(strict_profile) {
        Ok(c) => c,
        Err(err) => {
            assert_eq!("", err.to_string());
            return;
        }
    };

    let mut asset = compliant_ebu_master();
    asset.metrics.integrated_lufs = -14.0;
    asset.metrics.true_peak_dbtp = -1.1;
    asset.metrics.max_momentary_lufs = Some(-10.0);
    asset.metrics.loudness_range_lu = 1.5;

    let report = match checker.check_asset(&asset) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!("", err.to_string());
            return;
        }
    };
    assert!(!report.passed);
    assert!(report.warning_count >= 2);
    assert!(report.findings.iter().any(|f| {
        f.rule == CheckRuleCode::MomentaryMaxLoudness && f.severity == FindingSeverity::Error
    }));
    assert!(report.findings.iter().any(|f| {
        f.rule == CheckRuleCode::LoudnessRange && f.severity == FindingSeverity::Warning
    }));
}

#[test]
fn format_and_metric_validation_errors_use_simplified_chinese() {
    let checker = match DeliveryLoudnessChecker::for_target(DeliveryTarget::EbuR128) {
        Ok(c) => c,
        Err(err) => {
            assert_eq!("", err.to_string());
            return;
        }
    };

    let mut bad_format_asset = compliant_ebu_master();
    bad_format_asset.format.sample_rate_hz = 44_100;
    bad_format_asset.format.bit_depth = 16;
    bad_format_asset.format.channel_count = 8;
    let report = match checker.check_asset(&bad_format_asset) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!("", err.to_string());
            return;
        }
    };
    assert!(!report.passed);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.rule == CheckRuleCode::SampleRateAllowed)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.rule == CheckRuleCode::BitDepthAllowed)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.rule == CheckRuleCode::ChannelCountAllowed)
    );

    let mut nan_asset = compliant_ebu_master();
    nan_asset.metrics.integrated_lufs = f64::NAN;
    let err = checker.check_asset(&nan_asset);
    assert!(matches!(err, Err(CheckerError::InvalidMetric { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("音频测量指标"));
    }

    let mut bad_dc_asset = compliant_ebu_master();
    bad_dc_asset.metrics.dc_offset_linear = 1.5;
    assert!(matches!(
        checker.check_asset(&bad_dc_asset),
        Err(CheckerError::InvalidMetric { .. })
    ));

    let mut zero_sr = compliant_ebu_master();
    zero_sr.format.sample_rate_hz = 0;
    assert!(matches!(
        checker.check_asset(&zero_sr),
        Err(CheckerError::InvalidFormat { .. })
    ));
}

#[test]
fn target_profiles_and_role_labels_are_complete() {
    let profile = DeliveryTarget::AppleMusic.default_profile();
    assert!((profile.target_integrated_lufs - (-16.0)).abs() < 1e-6);
    assert_eq!(DeliveryAssetRole::InstrumentalMaster.label_zh(), "伴奏母带");
    assert_eq!(
        DeliveryAssetRole::Stem(StemCategory::Fx).label_zh(),
        "音效分轨"
    );
    assert_eq!(
        DeliveryAssetRole::Stem(StemCategory::Dialogue).label_zh(),
        "对白分轨"
    );
    assert_eq!(
        DeliveryAssetRole::Stem(StemCategory::MusicAndEffects).label_zh(),
        "音乐与音效分轨"
    );
    assert_eq!(
        DeliveryAssetRole::Stem(StemCategory::Other).label_zh(),
        "其他分轨"
    );
}
