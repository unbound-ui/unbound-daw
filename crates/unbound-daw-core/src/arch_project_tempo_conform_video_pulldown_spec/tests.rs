use super::*;

#[test]
fn test_exact_rational_rate_and_pull_inference() -> Result<(), PulldownSpecError> {
    let pull_down =
        PullMode::infer_from_frame_rates(VideoFrameRate::Fps24, VideoFrameRate::Fps23976)?;
    assert_eq!(pull_down, PullMode::NtscPullDown01);
    assert_eq!(pull_down.speed_ratio()?, RationalRate::new(1_000, 1_001)?);
    assert_eq!(
        pull_down.duration_ratio()?,
        RationalRate::new(1_001, 1_000)?
    );

    let pull_up =
        PullMode::infer_from_frame_rates(VideoFrameRate::Fps23976, VideoFrameRate::Fps24)?;
    assert_eq!(pull_up, PullMode::NtscPullUp01);
    assert_eq!(pull_up.speed_ratio()?, RationalRate::new(1_001, 1_000)?);

    let pal_up = PullMode::infer_from_frame_rates(VideoFrameRate::Fps24, VideoFrameRate::Fps25)?;
    assert_eq!(pal_up, PullMode::PalFilmPullUp4);
    assert_eq!(pal_up.speed_ratio()?, RationalRate::new(25, 24)?);

    let pal_down = PullMode::infer_from_frame_rates(VideoFrameRate::Fps25, VideoFrameRate::Fps24)?;
    assert_eq!(pal_down, PullMode::PalFilmPullDown4);
    assert_eq!(pal_down.speed_ratio()?, RationalRate::new(24, 25)?);

    let ntsc_to_pal =
        PullMode::infer_from_frame_rates(VideoFrameRate::Fps23976, VideoFrameRate::Fps25)?;
    assert_eq!(ntsc_to_pal, PullMode::PalNtscPullUp409);
    assert_eq!(ntsc_to_pal.speed_ratio()?, RationalRate::new(1_001, 960)?);

    let pal_to_ntsc =
        PullMode::infer_from_frame_rates(VideoFrameRate::Fps25, VideoFrameRate::Fps23976)?;
    assert_eq!(pal_to_ntsc, PullMode::PalNtscPullDown409);
    assert_eq!(pal_to_ntsc.speed_ratio()?, RationalRate::new(960, 1_001)?);

    let composed = ntsc_to_pal.compose(pal_to_ntsc)?;
    assert_eq!(composed, PullMode::None);
    assert!(composed.speed_ratio()?.is_unity());
    assert_eq!(ntsc_to_pal.inverse()?, pal_to_ntsc);
    Ok(())
}

#[test]
fn test_pulled_sample_rates_ppm_and_pitch_cents() -> Result<(), PulldownSpecError> {
    let report_up = PulldownSpecEngine::compute_pulled_sample_rate(48_000, PullMode::NtscPullUp01)?;
    assert_eq!(
        report_up.effective_rate_exact,
        RationalRate::new(48_048, 1)?
    );
    assert_eq!(report_up.nearest_integer_hz, 48_048);
    assert!(report_up.fractional_residual_hz.abs() < 1e-12);
    assert!((report_up.ppm_deviation - 1_000.0).abs() < 1e-6);
    assert!((report_up.varispeed_pitch_shift_cents - 1.730_399).abs() < 0.005);

    let report_down =
        PulldownSpecEngine::compute_pulled_sample_rate(48_000, PullMode::NtscPullDown01)?;
    assert_eq!(
        report_down.effective_rate_exact,
        RationalRate::new(48_000_000, 1_001)?
    );
    assert_eq!(report_down.nearest_integer_hz, 47_952);
    assert!((report_down.ppm_deviation - (-999.000_999)).abs() < 0.01);
    assert!((report_down.varispeed_pitch_shift_cents - (-1.730_399)).abs() < 0.005);

    let report_pal =
        PulldownSpecEngine::compute_pulled_sample_rate(48_000, PullMode::PalFilmPullUp4)?;
    assert_eq!(
        report_pal.effective_rate_exact,
        RationalRate::new(50_000, 1)?
    );
    assert_eq!(report_pal.nearest_integer_hz, 50_000);
    assert!((report_pal.varispeed_pitch_shift_cents - 70.672_427).abs() < 0.005);

    let report_44k =
        PulldownSpecEngine::compute_pulled_sample_rate(44_100, PullMode::NtscPullUp01)?;
    assert_eq!(
        report_44k.effective_rate_exact,
        RationalRate::new(441_441, 10)?
    );
    assert_eq!(report_44k.nearest_integer_hz, 44_144);
    assert!((report_44k.fractional_residual_hz - 0.1).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_smpte_timecode_drop_frame_and_non_drop_frame_roundtrip() -> Result<(), PulldownSpecError> {
    let tc_before_drop = SmpteTimecode::new(0, 0, 59, 29, true, VideoFrameRate::Fps2997)?;
    let idx_before = tc_before_drop.to_frame_index(VideoFrameRate::Fps2997)?;
    assert_eq!(idx_before, 1_799);

    let tc_after_drop = SmpteTimecode::from_frame_index(
        idx_before + 1,
        VideoFrameRate::Fps2997,
        TimecodeMode::DropFrame,
    )?;
    assert_eq!(tc_after_drop.format_smpte(), "00:01:00;02");
    assert_eq!(
        tc_after_drop.to_frame_index(VideoFrameRate::Fps2997)?,
        1_800
    );

    let tc_10min = SmpteTimecode::new(0, 10, 0, 0, true, VideoFrameRate::Fps2997)?;
    let idx_10min = tc_10min.to_frame_index(VideoFrameRate::Fps2997)?;
    assert_eq!(idx_10min, 17_982);
    let back_10min = SmpteTimecode::from_frame_index(
        idx_10min,
        VideoFrameRate::Fps2997,
        TimecodeMode::DropFrame,
    )?;
    assert_eq!(back_10min, tc_10min);

    let tc_1h = SmpteTimecode::new(1, 0, 0, 0, true, VideoFrameRate::Fps2997)?;
    let idx_1h = tc_1h.to_frame_index(VideoFrameRate::Fps2997)?;
    assert_eq!(idx_1h, 107_892);
    let back_1h =
        SmpteTimecode::from_frame_index(idx_1h, VideoFrameRate::Fps2997, TimecodeMode::DropFrame)?;
    assert_eq!(back_1h, tc_1h);

    let tc_24 = SmpteTimecode::new(1, 15, 30, 12, false, VideoFrameRate::Fps24)?;
    let samples_24 = PulldownSpecEngine::timecode_to_samples(tc_24, VideoFrameRate::Fps24, 48_000)?;
    let tc_24_back = PulldownSpecEngine::samples_to_timecode(
        samples_24,
        VideoFrameRate::Fps24,
        48_000,
        TimecodeMode::NonDropFrame,
    )?;
    assert_eq!(tc_24_back, tc_24);
    Ok(())
}

#[test]
fn test_long_form_drift_audit_detection() -> Result<(), PulldownSpecError> {
    let compensated = PulldownSpecEngine::audit_long_form_drift(&DriftAuditConfig {
        source_fps: VideoFrameRate::Fps24,
        target_fps: VideoFrameRate::Fps23976,
        applied_pull: PullMode::NtscPullDown01,
        sample_rate_hz: 48_000,
        reel_duration_seconds: 3_600,
        max_allowed_drift_ms: 0.5,
        max_allowed_drift_samples: 24,
    })?;
    assert_eq!(compensated.residual_drift_samples, 0);
    assert_eq!(compensated.severity, DriftSeverity::WithinTolerance);
    assert_eq!(compensated.uncompensated_drift_samples, -172_800);
    assert!((compensated.uncompensated_drift_ms - (-3_600.0)).abs() < 1e-6);

    let uncompensated = PulldownSpecEngine::audit_long_form_drift(&DriftAuditConfig {
        source_fps: VideoFrameRate::Fps24,
        target_fps: VideoFrameRate::Fps23976,
        applied_pull: PullMode::None,
        sample_rate_hz: 48_000,
        reel_duration_seconds: 3_600,
        max_allowed_drift_ms: 0.5,
        max_allowed_drift_samples: 24,
    })?;
    assert_eq!(uncompensated.residual_drift_samples, -172_800);
    assert_eq!(
        uncompensated.severity,
        DriftSeverity::CriticalLipSyncFailure
    );
    assert!(uncompensated.summary.contains("超出声画口型同步红线"));
    Ok(())
}

#[test]
fn test_hardware_sync_compatibility_matrix() -> Result<(), PulldownSpecError> {
    let ok_hd = PulldownSpecEngine::evaluate_hardware_sync(
        VideoFrameRate::Fps24,
        VideoFrameRate::Fps23976,
        PullMode::NtscPullDown01,
        48_000,
        ClockSyncSource::TriLevelSyncHd,
    )?;
    assert_eq!(ok_hd.status, HardwareLockStatus::NativeHardwareLock);
    assert!(!ok_hd.requires_async_src);

    let pal_mismatch = PulldownSpecEngine::evaluate_hardware_sync(
        VideoFrameRate::Fps24,
        VideoFrameRate::Fps23976,
        PullMode::NtscPullDown01,
        48_000,
        ClockSyncSource::BlackBurstPal,
    )?;
    assert_eq!(pal_mismatch.status, HardwareLockStatus::ReferenceMismatch);
    assert!(pal_mismatch.requires_async_src);

    let pal_speedup = PulldownSpecEngine::evaluate_hardware_sync(
        VideoFrameRate::Fps24,
        VideoFrameRate::Fps25,
        PullMode::PalFilmPullUp4,
        48_000,
        ClockSyncSource::TriLevelSyncHd,
    )?;
    assert_eq!(pal_speedup.status, HardwareLockStatus::RequiresSoftwareSrc);
    assert!(pal_speedup.requires_async_src);

    let wc_mismatch = PulldownSpecEngine::evaluate_hardware_sync(
        VideoFrameRate::Fps24,
        VideoFrameRate::Fps24,
        PullMode::None,
        48_000,
        ClockSyncSource::WordClock44k1,
    )?;
    assert_eq!(wc_mismatch.status, HardwareLockStatus::ReferenceMismatch);
    Ok(())
}

#[test]
fn test_full_project_conform_plan_and_manifest_integrity() -> Result<(), PulldownSpecError> {
    let input = ConformProjectInput {
        project_name: String::from("星际航行_Reel01_混音母版"),
        source_fps: VideoFrameRate::Fps24,
        target_fps: VideoFrameRate::Fps25,
        pull_override: None,
        project_sample_rate_hz: 48_000,
        target_timecode_mode: TimecodeMode::NonDropFrame,
        sync_source: ClockSyncSource::TriLevelSyncHd,
        reel_duration_seconds: 1_200,
        max_allowed_drift_ms: 0.5,
        max_allowed_drift_samples: 24,
        tempo_map: vec![
            TempoMapPoint {
                point_id: String::from("T01"),
                sample_position: 0,
                bpm: 120.0,
                time_signature_num: 4,
                time_signature_den: 4,
                follow_video_pull: true,
            },
            TempoMapPoint {
                point_id: String::from("T02"),
                sample_position: 4_800_000,
                bpm: 96.0,
                time_signature_num: 3,
                time_signature_den: 4,
                follow_video_pull: false,
            },
        ],
        clips: vec![
            ConformClip {
                clip_id: String::from("CLIP_SCORE_01"),
                track_name: String::from("管弦配乐总线"),
                timebase: TrackTimebase::MusicalBeatBased,
                start_sample: 480_000,
                duration_samples: 2_400_000,
                source_sample_rate_hz: 48_000,
                strategy: AudioConformStrategy::VarispeedClockPull,
            },
            ConformClip {
                clip_id: String::from("CLIP_DX_01"),
                track_name: String::from("对白主轨"),
                timebase: TrackTimebase::LinearTimecodeLocked,
                start_sample: 960_000,
                duration_samples: 1_200_000,
                source_sample_rate_hz: 48_000,
                strategy: AudioConformStrategy::PitchPreservedTimeStretch,
            },
            ConformClip {
                clip_id: String::from("CLIP_SFX_01"),
                track_name: String::from("拟音点轨"),
                timebase: TrackTimebase::LinearTimecodeLocked,
                start_sample: 1_440_000,
                duration_samples: 48_000,
                source_sample_rate_hz: 48_000,
                strategy: AudioConformStrategy::TimecodeLockNoStretch,
            },
        ],
        cues: vec![
            ConformCuePoint {
                cue_id: String::from("CUE_01"),
                title: String::from("片头入画"),
                source_sample: 480_000,
                locked_to_picture: true,
            },
            ConformCuePoint {
                cue_id: String::from("CUE_02"),
                title: String::from("自由参考标记"),
                source_sample: 960_000,
                locked_to_picture: false,
            },
        ],
    };

    let plan = PulldownSpecEngine::build_conform_plan(&input)?;
    assert_eq!(plan.effective_pull, PullMode::PalFilmPullUp4);
    assert_eq!(plan.speed_ratio, RationalRate::new(25, 24)?);
    assert_eq!(plan.duration_ratio, RationalRate::new(24, 25)?);
    assert_eq!(plan.tempo_map.len(), 2);
    assert!((plan.tempo_map[0].target_bpm - 125.0).abs() < 1e-9);
    assert!((plan.tempo_map[1].target_bpm - 96.0).abs() < 1e-9);
    assert_eq!(plan.tempo_map[1].target_sample, 4_608_000);

    let score_clip = match plan.conformed_clips_by_id.get("CLIP_SCORE_01") {
        Some(c) => c,
        None => return Err(PulldownSpecError::EmptyProjectName),
    };
    assert_eq!(score_clip.target_start_sample, 460_800);
    assert_eq!(score_clip.target_duration_samples, 2_304_000);
    assert!(score_clip.effective_pitch_shift_cents > 70.0);
    assert!(plan.warnings.contains_key("W_MUSICAL_PITCH_CLIP_SCORE_01"));

    let dx_clip = match plan.conformed_clips_by_id.get("CLIP_DX_01") {
        Some(c) => c,
        None => return Err(PulldownSpecError::EmptyProjectName),
    };
    assert_eq!(dx_clip.target_duration_samples, 1_152_000);
    assert!((dx_clip.effective_pitch_shift_cents).abs() < 1e-12);

    let sfx_clip = match plan.conformed_clips_by_id.get("CLIP_SFX_01") {
        Some(c) => c,
        None => return Err(PulldownSpecError::EmptyProjectName),
    };
    assert_eq!(sfx_clip.target_start_sample, 1_382_400);
    assert_eq!(sfx_clip.target_duration_samples, 48_000);

    let plan_repeat = PulldownSpecEngine::build_conform_plan(&input)?;
    assert_eq!(plan.fingerprint, plan_repeat.fingerprint);

    let mut manifest = PulldownSpecEngine::export_manifest(&plan);
    manifest.verify_integrity()?;
    let summary = PulldownSpecEngine::render_chinese_summary(&plan);
    assert!(summary.contains("ARCH-W320"));
    assert!(summary.contains("星际航行_Reel01_混音母版"));

    manifest.clip_count += 1;
    let tamper_err = manifest.verify_integrity();
    assert!(matches!(
        tamper_err,
        Err(PulldownSpecError::ManifestIntegrityMismatch { .. })
    ));
    Ok(())
}

#[test]
fn test_round_trip_chain_cancellation() -> Result<(), PulldownSpecError> {
    let steps = vec![
        ConformChainStep {
            stage_label: String::from("院线母版转 NTSC 审片"),
            source_fps: VideoFrameRate::Fps24,
            target_fps: VideoFrameRate::Fps23976,
            pull_mode: PullMode::NtscPullDown01,
        },
        ConformChainStep {
            stage_label: String::from("NTSC 转欧洲 PAL 发行"),
            source_fps: VideoFrameRate::Fps23976,
            target_fps: VideoFrameRate::Fps25,
            pull_mode: PullMode::PalNtscPullUp409,
        },
        ConformChainStep {
            stage_label: String::from("PAL 还原回 24fps 院线母版"),
            source_fps: VideoFrameRate::Fps25,
            target_fps: VideoFrameRate::Fps24,
            pull_mode: PullMode::PalFilmPullDown4,
        },
    ];

    let report = PulldownSpecEngine::verify_round_trip_chain(&steps, 7_200, 48_000)?;
    assert_eq!(report.stage_count, 3);
    assert!(report.is_exact_lossless_cancel);
    assert!(report.net_speed_ratio.is_unity());
    assert_eq!(report.net_sample_delta, 0);
    assert!(report.cumulative_pitch_shift_cents.abs() < 1e-12);
    assert_eq!(report.stage_summaries.len(), 3);
    Ok(())
}

#[test]
fn test_chinese_error_diagnostics_and_guards() {
    let e1 = RationalRate::new(100, 0);
    assert!(matches!(e1, Err(PulldownSpecError::ZeroDenominator)));
    if let Err(err) = e1 {
        assert!(err.to_string().contains("分母不能为零"));
    }

    let e2 = SmpteTimecode::new(0, 1, 0, 0, true, VideoFrameRate::Fps2997);
    assert!(matches!(
        e2,
        Err(PulldownSpecError::DroppedFrameNumberForbidden { .. })
    ));
    if let Err(err) = e2 {
        assert!(err.to_string().contains("非法帧号"));
    }

    let e3 = SmpteTimecode::new(0, 0, 0, 0, true, VideoFrameRate::Fps24);
    assert!(matches!(
        e3,
        Err(PulldownSpecError::DropFrameNotSupported { .. })
    ));
    if let Err(err) = e3 {
        assert!(err.to_string().contains("不支持丢帧时间码"));
    }

    let e4 = PullMode::Custom {
        numerator: 5,
        denominator: 1,
    }
    .speed_ratio();
    assert!(matches!(
        e4,
        Err(PulldownSpecError::UnsupportedCustomRatio { .. })
    ));
    if let Err(err) = e4 {
        assert!(err.to_string().contains("超出允许范围"));
    }

    let e5 = PulldownSpecEngine::compute_pulled_sample_rate(4_000, PullMode::None);
    assert!(matches!(
        e5,
        Err(PulldownSpecError::InvalidSampleRate { .. })
    ));
    if let Err(err) = e5 {
        assert!(err.to_string().contains("超出支持范围"));
    }

    let e6 = PulldownSpecEngine::verify_round_trip_chain(&[], 60, 48_000);
    assert!(matches!(e6, Err(PulldownSpecError::EmptyConformChain)));
    if let Err(err) = e6 {
        assert!(err.to_string().contains("不能为空"));
    }
}
