use super::*;

fn sample_album_tracks() -> Vec<AlbumTrackLoudnessInput> {
    vec![
        AlbumTrackLoudnessInput {
            track_index: 1,
            track_id: "trk_01".to_string(),
            title: "序曲".to_string(),
            integrated_lufs: -15.5,
            true_peak_dbtp: -1.8,
            short_term_max_lufs: -10.5,
            loudness_range_lu: 9.2,
            duration_ms: 180_000,
            intended_offset_lu: -1.5,
        },
        AlbumTrackLoudnessInput {
            track_index: 2,
            track_id: "trk_02".to_string(),
            title: "主打歌".to_string(),
            integrated_lufs: -14.0,
            true_peak_dbtp: -1.1,
            short_term_max_lufs: -8.8,
            loudness_range_lu: 7.4,
            duration_ms: 210_000,
            intended_offset_lu: 0.0,
        },
        AlbumTrackLoudnessInput {
            track_index: 3,
            track_id: "trk_03".to_string(),
            title: "尾声".to_string(),
            integrated_lufs: -16.0,
            true_peak_dbtp: -2.5,
            short_term_max_lufs: -11.2,
            loudness_range_lu: 10.1,
            duration_ms: 150_000,
            intended_offset_lu: -2.0,
        },
    ]
}

#[test]
fn builtin_registry_contains_all_platforms_and_validates() -> Result<(), BatchLoudnessNormError> {
    let registry = LoudnessPlatformProfile::builtin_registry();
    assert_eq!(registry.len(), BUILTIN_PLATFORM_COUNT);
    assert!(registry.contains_key("spotify"));
    assert!(registry.contains_key("apple_music"));
    assert!(registry.contains_key("ebu_r128"));
    assert!(registry.contains_key("atsc_a85"));
    assert!(registry.contains_key("netflix"));
    assert!(registry.contains_key("douyin"));
    assert!(registry.contains_key("bilibili"));
    assert!(registry.contains_key("cd_master"));
    for profile in registry.values() {
        profile.validate()?;
    }
    Ok(())
}

#[test]
fn album_relative_balance_and_anchor_strategies() -> Result<(), BatchLoudnessNormError> {
    let tracks = sample_album_tracks();
    let spec_weighted = BatchLoudnessNormSpec {
        album_id: "alb_demo_01".to_string(),
        anchor_strategy: AlbumAnchorStrategy::DurationWeightedPowerMean,
        true_peak_policy: TruePeakPolicy::ClampGain,
        balance_trim_limit_db: 6.0,
        tracks: tracks.clone(),
        platforms: vec![LoudnessPlatformProfile::spotify()],
    };
    let report_w = spec_weighted.evaluate()?;
    assert_eq!(report_w.album_metrics.track_count, 3);
    assert_eq!(report_w.album_metrics.total_duration_ms, 540_000);
    assert_eq!(report_w.album_metrics.loudest_track_id, "trk_02");
    assert_eq!(report_w.album_metrics.quietest_track_id, "trk_03");
    assert!((report_w.album_metrics.loudness_spread_lu - 2.0).abs() < 1e-6);

    let spec_peak = BatchLoudnessNormSpec {
        album_id: "alb_demo_01".to_string(),
        anchor_strategy: AlbumAnchorStrategy::PeakEnergyTrack,
        true_peak_policy: TruePeakPolicy::ClampGain,
        balance_trim_limit_db: 6.0,
        tracks: tracks.clone(),
        platforms: vec![LoudnessPlatformProfile::spotify()],
    };
    let report_p = spec_peak.evaluate()?;
    assert!((report_p.album_metrics.anchor_lufs - (-14.0)).abs() < 1e-6);
    if let Some(bal) = report_p.album_metrics.per_track_balance.get("trk_03") {
        assert!((bal.relative_to_album_lu - (-2.0)).abs() < 1e-6);
        assert!(bal.balance_error_lu.abs() < 1e-6);
    } else {
        return Err(BatchLoudnessNormError::EmptyTracks);
    }

    let spec_manual = BatchLoudnessNormSpec {
        album_id: "alb_demo_01".to_string(),
        anchor_strategy: AlbumAnchorStrategy::ManualAnchor { lufs: -15.0 },
        true_peak_policy: TruePeakPolicy::ClampGain,
        balance_trim_limit_db: 6.0,
        tracks,
        platforms: vec![LoudnessPlatformProfile::apple_music()],
    };
    let report_m = spec_manual.evaluate()?;
    assert!((report_m.album_metrics.anchor_lufs - (-15.0)).abs() < 1e-6);
    Ok(())
}

#[test]
fn true_peak_policies_strict_clamp_and_limiter() -> Result<(), BatchLoudnessNormError> {
    let tracks = vec![AlbumTrackLoudnessInput {
        track_index: 1,
        track_id: "hot_trk".to_string(),
        title: "高动态测试曲".to_string(),
        integrated_lufs: -18.0,
        true_peak_dbtp: -1.5,
        short_term_max_lufs: -12.0,
        loudness_range_lu: 9.0,
        duration_ms: 200_000,
        intended_offset_lu: 0.0,
    }];
    let profile = LoudnessPlatformProfile::spotify();

    let strict_spec = BatchLoudnessNormSpec {
        album_id: "tp_test".to_string(),
        anchor_strategy: AlbumAnchorStrategy::PeakEnergyTrack,
        true_peak_policy: TruePeakPolicy::StrictReject,
        balance_trim_limit_db: 6.0,
        tracks: tracks.clone(),
        platforms: vec![profile.clone()],
    };
    let strict_report = strict_spec.evaluate()?;
    if let Some(p) = strict_report.platform_reports.get("spotify") {
        assert_eq!(p.overall_status, ComplianceStatus::FailTruePeak);
        assert_eq!(p.fail_count, 1);
    } else {
        return Err(BatchLoudnessNormError::EmptyPlatforms);
    }

    let clamp_spec = BatchLoudnessNormSpec {
        album_id: "tp_test".to_string(),
        anchor_strategy: AlbumAnchorStrategy::PeakEnergyTrack,
        true_peak_policy: TruePeakPolicy::ClampGain,
        balance_trim_limit_db: 6.0,
        tracks: tracks.clone(),
        platforms: vec![profile.clone()],
    };
    let clamp_report = clamp_spec.evaluate()?;
    if let Some(p) = clamp_report.platform_reports.get("spotify") {
        assert_eq!(p.overall_status, ComplianceStatus::PassPeakLimited);
        assert_eq!(p.warning_count, 1);
        assert!((p.album_applied_gain_db - 0.5).abs() < 1e-6);
        assert!((p.album_projected_true_peak_dbtp - (-1.0)).abs() < 1e-6);
    } else {
        return Err(BatchLoudnessNormError::EmptyPlatforms);
    }

    let limiter_spec = BatchLoudnessNormSpec {
        album_id: "tp_test".to_string(),
        anchor_strategy: AlbumAnchorStrategy::PeakEnergyTrack,
        true_peak_policy: TruePeakPolicy::RequireLimiter {
            max_limiter_gr_tenths_db: 40,
        },
        balance_trim_limit_db: 6.0,
        tracks,
        platforms: vec![profile],
    };
    let limiter_report = limiter_spec.evaluate()?;
    if let Some(p) = limiter_report.platform_reports.get("spotify") {
        assert_eq!(p.overall_status, ComplianceStatus::PassWithLimiter);
        assert_eq!(p.warning_count, 1);
        if let Some(tr) = p.track_results.get("hot_trk") {
            assert!((tr.headroom.required_limiter_gr_db - 3.5).abs() < 1e-6);
        } else {
            return Err(BatchLoudnessNormError::EmptyTracks);
        }
    } else {
        return Err(BatchLoudnessNormError::EmptyPlatforms);
    }
    Ok(())
}

#[test]
fn deterministic_btreemap_order_and_fnv1a64_digest() -> Result<(), BatchLoudnessNormError> {
    let tracks_a = sample_album_tracks();
    let mut tracks_b = sample_album_tracks();
    tracks_b.reverse();

    let platforms_a = vec![
        LoudnessPlatformProfile::spotify(),
        LoudnessPlatformProfile::ebu_r128(),
        LoudnessPlatformProfile::apple_music(),
    ];
    let mut platforms_b = platforms_a.clone();
    platforms_b.reverse();

    let report_a = BatchLoudnessNormSpec {
        album_id: "alb_det".to_string(),
        anchor_strategy: AlbumAnchorStrategy::DurationWeightedPowerMean,
        true_peak_policy: TruePeakPolicy::ClampGain,
        balance_trim_limit_db: 6.0,
        tracks: tracks_a,
        platforms: platforms_a,
    }
    .evaluate()?;

    let report_b = BatchLoudnessNormSpec {
        album_id: "alb_det".to_string(),
        anchor_strategy: AlbumAnchorStrategy::DurationWeightedPowerMean,
        true_peak_policy: TruePeakPolicy::ClampGain,
        balance_trim_limit_db: 6.0,
        tracks: tracks_b,
        platforms: platforms_b,
    }
    .evaluate()?;

    assert_eq!(report_a.fnv1a_64, report_b.fnv1a_64);
    assert_eq!(report_a.digest_hex, report_b.digest_hex);
    assert_eq!(report_a.fnv1a_64, report_a.recompute_digest());
    assert_eq!(report_a.to_canonical_text(), report_b.to_canonical_text());
    let keys: Vec<String> = report_a.platform_reports.keys().cloned().collect();
    assert_eq!(
        keys,
        vec![
            "apple_music".to_string(),
            "ebu_r128".to_string(),
            "spotify".to_string()
        ]
    );
    Ok(())
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() {
    let bad_album = BatchLoudnessNormSpec {
        album_id: "   ".to_string(),
        anchor_strategy: AlbumAnchorStrategy::PeakEnergyTrack,
        true_peak_policy: TruePeakPolicy::ClampGain,
        balance_trim_limit_db: 6.0,
        tracks: sample_album_tracks(),
        platforms: vec![LoudnessPlatformProfile::spotify()],
    };
    let err = bad_album.evaluate().err();
    assert!(matches!(err, Some(BatchLoudnessNormError::EmptyAlbumId)));
    if let Some(e) = err {
        assert!(e.to_string().contains("专辑"));
    }

    let mut dup_tracks = sample_album_tracks();
    dup_tracks[1].track_id = dup_tracks[0].track_id.clone();
    let dup_spec = BatchLoudnessNormSpec {
        album_id: "dup".to_string(),
        anchor_strategy: AlbumAnchorStrategy::PeakEnergyTrack,
        true_peak_policy: TruePeakPolicy::ClampGain,
        balance_trim_limit_db: 6.0,
        tracks: dup_tracks,
        platforms: vec![LoudnessPlatformProfile::spotify()],
    };
    let err_dup = dup_spec.evaluate().err();
    assert!(matches!(
        err_dup,
        Some(BatchLoudnessNormError::DuplicateTrackId { .. })
    ));
    if let Some(e) = err_dup {
        assert!(e.to_string().contains("重复"));
    }

    let mut nan_tracks = sample_album_tracks();
    nan_tracks[0].integrated_lufs = f64::NAN;
    let nan_spec = BatchLoudnessNormSpec {
        album_id: "nan".to_string(),
        anchor_strategy: AlbumAnchorStrategy::PeakEnergyTrack,
        true_peak_policy: TruePeakPolicy::ClampGain,
        balance_trim_limit_db: 6.0,
        tracks: nan_tracks,
        platforms: vec![LoudnessPlatformProfile::spotify()],
    };
    let err_nan = nan_spec.evaluate().err();
    assert!(matches!(
        err_nan,
        Some(BatchLoudnessNormError::NonFiniteMetric { .. })
    ));
    if let Some(e) = err_nan {
        assert!(e.to_string().contains("非有限"));
    }

    let bad_limiter = BatchLoudnessNormSpec {
        album_id: "lim".to_string(),
        anchor_strategy: AlbumAnchorStrategy::PeakEnergyTrack,
        true_peak_policy: TruePeakPolicy::RequireLimiter {
            max_limiter_gr_tenths_db: 200,
        },
        balance_trim_limit_db: 6.0,
        tracks: sample_album_tracks(),
        platforms: vec![LoudnessPlatformProfile::spotify()],
    };
    assert!(matches!(
        bad_limiter.evaluate().err(),
        Some(BatchLoudnessNormError::InvalidLimiterLimit { .. })
    ));
}

#[test]
fn lra_and_short_term_failures_are_reported() -> Result<(), BatchLoudnessNormError> {
    let tracks = vec![AlbumTrackLoudnessInput {
        track_index: 1,
        track_id: "wide_trk".to_string(),
        title: "超宽动态交响乐".to_string(),
        integrated_lufs: -23.0,
        true_peak_dbtp: -4.0,
        short_term_max_lufs: -15.0,
        loudness_range_lu: 22.0,
        duration_ms: 300_000,
        intended_offset_lu: 0.0,
    }];
    let report = BatchLoudnessNormSpec {
        album_id: "lra_test".to_string(),
        anchor_strategy: AlbumAnchorStrategy::PeakEnergyTrack,
        true_peak_policy: TruePeakPolicy::ClampGain,
        balance_trim_limit_db: 6.0,
        tracks,
        platforms: vec![LoudnessPlatformProfile::ebu_r128()],
    }
    .evaluate()?;

    if let Some(p) = report.platform_reports.get("ebu_r128") {
        assert_eq!(p.overall_status, ComplianceStatus::FailLoudnessRange);
        assert_eq!(p.fail_count, 1);
        if let Some(tr) = p.track_results.get("wide_trk") {
            assert!(tr.issues_zh.len() >= 2);
        } else {
            return Err(BatchLoudnessNormError::EmptyTracks);
        }
    } else {
        return Err(BatchLoudnessNormError::EmptyPlatforms);
    }
    Ok(())
}

#[test]
fn fnv1a_empty_and_zero_normalization() {
    assert_eq!(fnv1a_64_bytes(b""), FNV1A_64_OFFSET_BASIS);
    assert_eq!(normalize_zero(-0.0).to_bits(), 0.0_f64.to_bits());
}
