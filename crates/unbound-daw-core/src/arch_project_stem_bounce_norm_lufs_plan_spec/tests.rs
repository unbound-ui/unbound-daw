use super::*;

fn sample_stem(id: &str, group: &str, lufs: f64, true_peak: f64) -> StemLoudnessMeasurement {
    StemLoudnessMeasurement {
        stem_id: String::from(id),
        display_name: format!("测试分轨-{id}"),
        group_id: String::from(group),
        role: StemRole::Music,
        channel_layout: ChannelLayout::Stereo,
        sample_rate_hz: 48000,
        duration_frames: 480000,
        integrated_lufs: lufs,
        short_term_max_lufs: lufs + 2.0,
        momentary_max_lufs: lufs + 3.5,
        true_peak_dbtp: true_peak,
        sample_peak_dbfs: true_peak - 0.3,
        loudness_range_lu: 6.5,
        gated_block_count: 100,
        is_silent: false,
    }
}

#[test]
fn preset_policies_validate_cleanly() {
    assert!(ebu_r128_broadcast_policy().validate().is_ok());
    assert!(streaming_music_policy().validate().is_ok());
    assert!(podcast_stereo_policy().validate().is_ok());
    assert!(podcast_mono_policy().validate().is_ok());
    assert!(film_stem_archive_policy().validate().is_ok());
}

#[test]
fn independent_mode_normalizes_and_enables_limiter_on_peak_overshoot() {
    let req = StemBounceNormPlanRequest {
        plan_id: String::from("plan-stream-001"),
        mode: NormalizationMode::IndependentPerStem,
        policy: streaming_music_policy(),
        output_format: OutputBitFormat::Wav24Bit,
        dither_mode: DitherMode::TriangularPdf,
        tail_frames: 48000,
        anchor_stem_id: None,
        require_pass2_verify: true,
        stems: vec![
            sample_stem("drums", "rhythm", -18.0, -3.5),
            sample_stem("vocal", "lead", -20.0, -2.0),
        ],
    };

    let plan = match build_stem_bounce_norm_plan(&req) {
        Ok(p) => p,
        Err(e) => return assert!(false, "意外错误: {e}"),
    };
    assert_eq!(plan.stats.total_stems, 2);
    assert_eq!(plan.stats.limited_stems, 2);
    assert_eq!(plan.tasks[0].stem_id, "drums");
    assert!(plan.tasks[0].limiter.enabled);
    assert!((plan.tasks[0].applied_gain_db - 4.0).abs() < 1.0e-6);
    assert!((plan.tasks[1].applied_gain_db - 6.0).abs() < 1.0e-6);
    assert!(audit_stem_norm_plan(&plan).passed);
}

#[test]
fn gain_clamp_mode_avoids_overshoot_without_limiter() {
    let req = StemBounceNormPlanRequest {
        plan_id: String::from("plan-archive-001"),
        mode: NormalizationMode::TwoPassTruePeakSafe,
        policy: film_stem_archive_policy(),
        output_format: OutputBitFormat::Wav32BitFloat,
        dither_mode: DitherMode::None,
        tail_frames: 0,
        anchor_stem_id: None,
        require_pass2_verify: false,
        stems: vec![sample_stem("sfx", "post", -30.0, -5.0)],
    };

    let plan = match build_stem_bounce_norm_plan(&req) {
        Ok(p) => p,
        Err(e) => return assert!(false, "意外错误: {e}"),
    };
    assert_eq!(plan.stats.clamped_stems, 1);
    assert_eq!(plan.stats.limited_stems, 0);
    let task = &plan.tasks[0];
    assert_eq!(task.disposition, StemDisposition::ClampedForPeak);
    assert!(!task.limiter.enabled);
    assert!((task.applied_gain_db - 3.0).abs() < 1.0e-6);
    assert!((task.predicted_true_peak_dbtp - (-2.0)).abs() < 1.0e-6);
    assert!(task.loudness_shortfall_lu > 2.9);
}

#[test]
fn reject_mode_returns_chinese_error_on_peak_overshoot() {
    let mut policy = ebu_r128_broadcast_policy();
    policy.protection_mode = TruePeakProtectionMode::RejectOnOvershoot;
    let req = StemBounceNormPlanRequest {
        plan_id: String::from("plan-strict-001"),
        mode: NormalizationMode::IndependentPerStem,
        policy,
        output_format: OutputBitFormat::Flac24Bit,
        dither_mode: DitherMode::None,
        tail_frames: 0,
        anchor_stem_id: None,
        require_pass2_verify: true,
        stems: vec![sample_stem("bass", "low", -30.0, -3.0)],
    };

    let err = match build_stem_bounce_norm_plan(&req) {
        Ok(_) => return assert!(false, "预期应当触发拒绝错误"),
        Err(e) => e,
    };
    assert!(err.message_zh().contains("拒绝"));
    assert!(matches!(
        err,
        StemNormPlanError::PeakOvershootRejected { .. }
    ));
}

#[test]
fn anchored_mode_shifts_all_stems_by_anchor_gain() {
    let req = StemBounceNormPlanRequest {
        plan_id: String::from("plan-anchor-001"),
        mode: NormalizationMode::ReferenceTrackAnchored,
        policy: ebu_r128_broadcast_policy(),
        output_format: OutputBitFormat::Wav24Bit,
        dither_mode: DitherMode::None,
        tail_frames: 0,
        anchor_stem_id: Some(String::from("master_ref")),
        require_pass2_verify: true,
        stems: vec![
            sample_stem("master_ref", "bus", -25.0, -8.0),
            sample_stem("gtr", "inst", -31.0, -12.0),
            sample_stem("keys", "inst", -29.0, -10.0),
        ],
    };

    let plan = match build_stem_bounce_norm_plan(&req) {
        Ok(p) => p,
        Err(e) => return assert!(false, "意外错误: {e}"),
    };
    for task in &plan.tasks {
        assert!((task.applied_gain_db - 2.0).abs() < 1.0e-6);
    }
    assert!(audit_stem_norm_plan(&plan).passed);
}

#[test]
fn group_relative_mode_preserves_balance_and_skips_silent_stems() {
    let mut silent = sample_stem("spare", "music", -95.0, -90.0);
    silent.is_silent = true;
    silent.gated_block_count = 0;

    let req = StemBounceNormPlanRequest {
        plan_id: String::from("plan-group-001"),
        mode: NormalizationMode::UnifiedGroupRelative,
        policy: ebu_r128_broadcast_policy(),
        output_format: OutputBitFormat::Aiff24Bit,
        dither_mode: DitherMode::None,
        tail_frames: 12000,
        anchor_stem_id: None,
        require_pass2_verify: true,
        stems: vec![
            sample_stem("pad", "music", -26.0, -14.0),
            sample_stem("lead", "music", -26.0, -12.0),
            silent,
        ],
    };

    let plan = match build_stem_bounce_norm_plan(&req) {
        Ok(p) => p,
        Err(e) => return assert!(false, "意外错误: {e}"),
    };
    assert_eq!(plan.stats.silent_stems, 1);
    assert_eq!(plan.groups.len(), 1);
    let grp = match plan.groups.get("music") {
        Some(g) => g,
        None => return assert!(false, "缺少 music 分组汇总"),
    };
    assert_eq!(grp.stem_count, 3);
    assert_eq!(grp.active_stem_count, 2);
    assert!((grp.energy_sum_lufs - (-22.9897)).abs() < 0.01);
}

#[test]
fn invalid_dither_and_duplicate_ids_return_chinese_errors() {
    let bad_dither = StemBounceNormPlanRequest {
        plan_id: String::from("plan-err-1"),
        mode: NormalizationMode::Disabled,
        policy: streaming_music_policy(),
        output_format: OutputBitFormat::Wav32BitFloat,
        dither_mode: DitherMode::NoiseShaped,
        tail_frames: 0,
        anchor_stem_id: None,
        require_pass2_verify: false,
        stems: vec![sample_stem("a", "g", -18.0, -4.0)],
    };
    let err1 = match build_stem_bounce_norm_plan(&bad_dither) {
        Ok(_) => return assert!(false, "预期抖动校验失败"),
        Err(e) => e,
    };
    assert!(err1.message_zh().contains("浮点"));

    let dup_req = StemBounceNormPlanRequest {
        plan_id: String::from("plan-err-2"),
        mode: NormalizationMode::Disabled,
        policy: streaming_music_policy(),
        output_format: OutputBitFormat::Wav24Bit,
        dither_mode: DitherMode::None,
        tail_frames: 0,
        anchor_stem_id: None,
        require_pass2_verify: false,
        stems: vec![
            sample_stem("dup", "g", -18.0, -4.0),
            sample_stem("dup", "g", -19.0, -5.0),
        ],
    };
    let err2 = match build_stem_bounce_norm_plan(&dup_req) {
        Ok(_) => return assert!(false, "预期重复分轨标识校验失败"),
        Err(e) => e,
    };
    assert!(err2.message_zh().contains("重复"));
}

#[test]
fn pass2_verification_and_fingerprint_tamper_detection() {
    let req = StemBounceNormPlanRequest {
        plan_id: String::from("plan-verify-001"),
        mode: NormalizationMode::IndependentPerStem,
        policy: podcast_stereo_policy(),
        output_format: OutputBitFormat::Wav24Bit,
        dither_mode: DitherMode::None,
        tail_frames: 0,
        anchor_stem_id: None,
        require_pass2_verify: true,
        stems: vec![sample_stem("host", "voice", -18.0, -6.0)],
    };
    let mut plan = match build_stem_bounce_norm_plan(&req) {
        Ok(p) => p,
        Err(e) => return assert!(false, "意外错误: {e}"),
    };

    let ok_report = match verify_pass2_results(
        &plan,
        &[Pass2StemResult {
            stem_id: String::from("host"),
            measured_lufs: -16.1,
            measured_true_peak_dbtp: -4.0,
            measured_lra_lu: 6.2,
            clipped_samples: 0,
        }],
    ) {
        Ok(r) => r,
        Err(e) => return assert!(false, "意外错误: {e}"),
    };
    assert!(ok_report.passed);
    assert!(ok_report.fingerprint_valid);

    let clip_report = match verify_pass2_results(
        &plan,
        &[Pass2StemResult {
            stem_id: String::from("host"),
            measured_lufs: -15.0,
            measured_true_peak_dbtp: 0.1,
            measured_lra_lu: 6.2,
            clipped_samples: 4,
        }],
    ) {
        Ok(r) => r,
        Err(e) => return assert!(false, "意外错误: {e}"),
    };
    assert!(!clip_report.passed);
    assert_eq!(clip_report.error_count, 2);

    plan.plan_fingerprint ^= 1;
    let tampered = audit_stem_norm_plan(&plan);
    assert!(!tampered.passed);
    assert!(!tampered.fingerprint_valid);
}
