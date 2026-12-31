use super::*;

fn sample_clean_master(target: SampleBitDepth) -> MasterBusMeasurement {
    MasterBusMeasurement {
        track_id: String::from("trk_01_main"),
        integrated_lufs: -14.0,
        short_term_max_lufs: -11.5,
        true_peak_dbtp: -1.2,
        loudness_range_lu: 8.5,
        dc_offset_abs: 0.0002,
        leading_silence_ms: 250.0,
        trailing_silence_ms: 600.0,
        duration_ms: 180_000.0,
        sample_rate_hz: 48_000,
        bit_depth_plan: BitDepthConversionPlan {
            source_depth: SampleBitDepth::Float32,
            target_depth: target,
            prior_dither_count: 0,
            stages: vec![DitherStage {
                from_depth: SampleBitDepth::Float32,
                to_depth: target,
                algorithm: DitherAlgorithm::Tpdf,
                noise_shaping_enabled: true,
                stage_label: String::from("final_quantize"),
            }],
        },
    }
}

fn sample_stem(id: &str, role: &str, lufs: f64, duration_ms: f64) -> StemMeasurement {
    StemMeasurement {
        stem_id: String::from(id),
        stem_role: String::from(role),
        integrated_lufs: lufs,
        short_term_max_lufs: lufs + 2.5,
        true_peak_dbtp: -3.0,
        loudness_range_lu: 7.0,
        dc_offset_abs: 0.0001,
        duration_ms,
        leading_silence_ms: 250.0,
        trailing_silence_ms: 600.0,
    }
}

#[test]
fn all_target_profiles_are_valid() {
    for target in DeliveryTargetKind::ALL {
        let profile = target.profile();
        assert_eq!(profile.validate(), Ok(()));
        assert!(!target.id().is_empty());
        assert!(!target.label_zh().is_empty());
    }
}

#[test]
fn clean_streaming_master_passes_and_verifies_digest() {
    let profile = DeliveryTargetKind::StreamingSpotifyStandard.profile();
    let master = sample_clean_master(SampleBitDepth::Int24);
    let stems = vec![
        sample_stem("stem_drums", "鼓组", -16.0, 180_000.0),
        sample_stem("stem_vocal", "人声", -15.5, 180_001.0),
        sample_stem("stem_bass", "贝斯", -17.0, 180_000.0),
    ];
    let policy = StemConsistencyPolicy::default();

    let report = match evaluate_master_bus_compliance(&profile, &master, &stems, &policy) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    assert_eq!(report.verdict, ComplianceVerdict::Pass);
    assert!(!report.release_blocked);
    assert_eq!(report.blocker_count, 0);
    assert_eq!(report.warning_count, 0);
    assert!(report.verify_digest());
    assert!(report.to_canonical_json().contains(&report.fnv1a64_hex));
}

#[test]
fn master_violations_trigger_structured_blockers_and_warnings() {
    let profile = DeliveryTargetKind::BroadcastEbuR128.profile();
    let mut master = sample_clean_master(SampleBitDepth::Int24);
    master.integrated_lufs = -18.5;
    master.short_term_max_lufs = -14.0;
    master.true_peak_dbtp = -0.2;
    master.loudness_range_lu = 2.0;
    master.dc_offset_abs = 0.005;
    master.leading_silence_ms = 20.0;
    master.trailing_silence_ms = 50.0;

    let report = match evaluate_master_bus_compliance(
        &profile,
        &master,
        &[],
        &StemConsistencyPolicy::default(),
    ) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    assert_eq!(report.verdict, ComplianceVerdict::Fail);
    assert!(report.release_blocked);
    assert!(report.blocker_count >= 3);
    assert!(report.warning_count >= 3);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|item| item.code == DiagnosticCode::IntegratedLufsOutOfRange)
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|item| item.code == DiagnosticCode::TruePeakExceeded)
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|item| item.code == DiagnosticCode::DcOffsetExceeded)
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|item| item.code == DiagnosticCode::ShortTermMaxExceeded)
    );
    assert!(report.verify_digest());
}

#[test]
fn stem_consistency_detects_spread_drift_and_peak_violations() {
    let profile = DeliveryTargetKind::StreamingAppleMusic.profile();
    let mut master = sample_clean_master(SampleBitDepth::Int24);
    master.integrated_lufs = -16.0;
    master.short_term_max_lufs = -12.5;
    let stems = vec![
        sample_stem("stem_a", "主唱", -14.0, 180_000.0),
        sample_stem("stem_b", "合成器", -26.0, 180_012.0),
    ];
    let mut stems_mut = stems;
    stems_mut[1].true_peak_dbtp = -0.1;
    stems_mut[1].dc_offset_abs = 0.01;

    let policy = StemConsistencyPolicy {
        max_integrated_spread_lu: 5.0,
        max_master_delta_lu: 8.0,
        max_duration_drift_ms: 4.0,
        require_non_empty_stems: true,
    };

    let report = match evaluate_master_bus_compliance(&profile, &master, &stems_mut, &policy) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    assert_eq!(report.verdict, ComplianceVerdict::Fail);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|item| item.code == DiagnosticCode::StemSpreadExceeded)
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|item| item.code == DiagnosticCode::StemMasterDeltaExceeded)
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|item| item.code == DiagnosticCode::StemDurationDriftExceeded)
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|item| item.code == DiagnosticCode::StemTruePeakExceeded)
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|item| item.code == DiagnosticCode::StemDcOffsetExceeded)
    );
}

#[test]
fn dither_policy_blocks_double_dither_missing_16bit_tpdf_and_bad_cd_depth() {
    let double_plan = BitDepthConversionPlan {
        source_depth: SampleBitDepth::Float32,
        target_depth: SampleBitDepth::Int16,
        prior_dither_count: 1,
        stages: vec![DitherStage {
            from_depth: SampleBitDepth::Float32,
            to_depth: SampleBitDepth::Int16,
            algorithm: DitherAlgorithm::Tpdf,
            noise_shaping_enabled: false,
            stage_label: String::from("bounce_16"),
        }],
    };
    let mut diags = Vec::new();
    evaluate_dither_policy(
        DeliveryTargetKind::PhysicalRedBookCd,
        &double_plan,
        "trk_cd",
        &mut diags,
    );
    assert!(
        diags
            .iter()
            .any(|item| item.code == DiagnosticCode::DoubleDitherDetected)
    );

    let no_dither_16 = BitDepthConversionPlan {
        source_depth: SampleBitDepth::Float32,
        target_depth: SampleBitDepth::Int16,
        prior_dither_count: 0,
        stages: vec![DitherStage {
            from_depth: SampleBitDepth::Float32,
            to_depth: SampleBitDepth::Int16,
            algorithm: DitherAlgorithm::None,
            noise_shaping_enabled: false,
            stage_label: String::from("truncate_16"),
        }],
    };
    diags.clear();
    evaluate_dither_policy(
        DeliveryTargetKind::PhysicalRedBookCd,
        &no_dither_16,
        "trk_cd",
        &mut diags,
    );
    assert!(
        diags
            .iter()
            .any(|item| item.code == DiagnosticCode::MissingTpdfDitherFor16Bit)
    );

    let wrong_cd_depth = BitDepthConversionPlan {
        source_depth: SampleBitDepth::Float32,
        target_depth: SampleBitDepth::Int24,
        prior_dither_count: 0,
        stages: vec![DitherStage {
            from_depth: SampleBitDepth::Float32,
            to_depth: SampleBitDepth::Int24,
            algorithm: DitherAlgorithm::Tpdf,
            noise_shaping_enabled: false,
            stage_label: String::from("export_24"),
        }],
    };
    diags.clear();
    evaluate_dither_policy(
        DeliveryTargetKind::PhysicalRedBookCd,
        &wrong_cd_depth,
        "trk_cd",
        &mut diags,
    );
    assert!(
        diags
            .iter()
            .any(|item| item.code == DiagnosticCode::IncompatibleTargetBitDepth)
    );
}

#[test]
fn dither_chain_discontinuity_and_upsample_warning_are_reported() {
    let plan = BitDepthConversionPlan {
        source_depth: SampleBitDepth::Float32,
        target_depth: SampleBitDepth::Int24,
        prior_dither_count: 0,
        stages: vec![DitherStage {
            from_depth: SampleBitDepth::Float64,
            to_depth: SampleBitDepth::Float64,
            algorithm: DitherAlgorithm::Tpdf,
            noise_shaping_enabled: false,
            stage_label: String::from("mismatched_stage"),
        }],
    };
    let mut diags = Vec::new();
    evaluate_dither_policy(
        DeliveryTargetKind::StreamingYouTube,
        &plan,
        "trk_yt",
        &mut diags,
    );
    assert!(
        diags
            .iter()
            .any(|item| item.code == DiagnosticCode::DitherChainDiscontinuous)
    );
    assert!(
        diags
            .iter()
            .any(|item| item.code == DiagnosticCode::UnnecessaryDitherOnUpsample)
    );
}

#[test]
fn digest_is_deterministic_and_detects_tampering() {
    let profile = DeliveryTargetKind::PodcastStereo.profile();
    let mut master = sample_clean_master(SampleBitDepth::Int24);
    master.integrated_lufs = -16.0;
    master.short_term_max_lufs = -12.5;
    let stems = vec![
        sample_stem("stem_host", "主播", -16.2, 180_000.0),
        sample_stem("stem_guest", "嘉宾", -16.8, 180_000.0),
    ];
    let policy = StemConsistencyPolicy::default();

    let first = evaluate_master_bus_compliance(&profile, &master, &stems, &policy);
    let second = evaluate_master_bus_compliance(&profile, &master, &stems, &policy);
    let (r1, r2) = match (first, second) {
        (Ok(a), Ok(b)) => (a, b),
        _ => {
            assert!(false);
            return;
        }
    };
    assert_eq!(r1.fnv1a64_digest, r2.fnv1a64_digest);
    assert_eq!(r1.canonical_payload(), r2.canonical_payload());
    assert!(r1.verify_digest());

    let mut tampered = r1.clone();
    tampered.warning_count = 99;
    assert!(!tampered.verify_digest());
}

#[test]
fn error_messages_are_chinese_and_reject_invalid_inputs() {
    let profile = DeliveryTargetKind::PodcastMono.profile();
    let mut master = sample_clean_master(SampleBitDepth::Int24);
    master.integrated_lufs = f64::NAN;
    let err =
        evaluate_master_bus_compliance(&profile, &master, &[], &StemConsistencyPolicy::default());
    assert_eq!(
        err.err().map(|item| item.to_string()),
        Some(String::from(
            "指标 母带积分响度 包含非有限数值（NaN 或 Inf）"
        ))
    );

    master.integrated_lufs = -19.0;
    master.sample_rate_hz = 0;
    let err_sr =
        evaluate_master_bus_compliance(&profile, &master, &[], &StemConsistencyPolicy::default());
    assert_eq!(
        err_sr.err().map(|item| item.to_string()),
        Some(String::from("非法采样率：0 Hz"))
    );

    master.sample_rate_hz = 48_000;
    let dup = vec![
        sample_stem("dup", "A", -19.0, 180_000.0),
        sample_stem("dup", "B", -19.0, 180_000.0),
    ];
    let err_dup =
        evaluate_master_bus_compliance(&profile, &master, &dup, &StemConsistencyPolicy::default());
    assert_eq!(
        err_dup.err().map(|item| item.to_string()),
        Some(String::from("存在重复的分轨标识：dup"))
    );
}

#[test]
fn verdict_severity_roundtrip_is_lossless() {
    for verdict in [
        ComplianceVerdict::Pass,
        ComplianceVerdict::Warn,
        ComplianceVerdict::Fail,
    ] {
        let sev = verdict.to_severity();
        assert_eq!(ComplianceVerdict::from_severity(sev), verdict);
        assert_eq!(verdict.blocks_release(), verdict == ComplianceVerdict::Fail);
    }
}
