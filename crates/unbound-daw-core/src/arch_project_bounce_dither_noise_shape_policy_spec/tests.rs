use std::collections::BTreeMap;

use super::{
    AuditSeverity, BitDepth, BounceContext, BounceStage, ChannelDitherState, DitherAlgorithm,
    DitherGainStage, DitherNoiseShapePolicy, DitherPolicyError, NoiseShapingCurve, OverflowPolicy,
    PolicyRegistry, audit_bounce_policy, calculate_channel_seed, format_plan_summary_zh,
    plan_batch_bounces, resolve_bounce_policy,
};

#[test]
fn test_bit_depth_and_builtin_registry() {
    assert!(!BitDepth::Int16.requires_dither_from(BitDepth::Int16));
    assert!(BitDepth::Int16.requires_dither_from(BitDepth::Int24));
    assert!(BitDepth::Int24.requires_dither_from(BitDepth::Float32));
    assert!(!BitDepth::Float32.requires_dither_from(BitDepth::Float64));
    assert!((BitDepth::Int16.dynamic_range_db() - 96.33).abs() < 0.01);
    assert_eq!(BitDepth::Int24.bits(), 24);
    assert_eq!(BitDepth::Int16.label_zh(), "16 位整数");

    let mut reg = PolicyRegistry::with_builtin_presets();
    assert_eq!(reg.names().len(), 5);
    assert!(reg.get("cd-master-16bit").is_ok());
    assert_eq!(
        reg.get("missing-preset"),
        Err(DitherPolicyError::PresetNotFound(String::from(
            "missing-preset"
        )))
    );

    let dup = DitherNoiseShapePolicy::preset_cd_master_16bit();
    assert_eq!(
        reg.register(dup),
        Err(DitherPolicyError::DuplicatePresetName(String::from(
            "cd-master-16bit"
        )))
    );
}

#[test]
fn test_transparent_and_upconvert_bypass() {
    let policy = DitherNoiseShapePolicy::preset_cd_master_16bit();
    let ctx = BounceContext::new(
        BitDepth::Int16,
        BitDepth::Int24,
        48_000,
        2,
        BounceStage::ArchiveLossless,
    );
    let plan = resolve_bounce_policy(&ctx, &policy);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert!(!p.dither_enabled);
        assert!(p.bypassed_due_to_transparency);
        assert_eq!(p.effective_algorithm, DitherAlgorithm::None);
        assert_eq!(p.effective_shaping, NoiseShapingCurve::None);
        assert_eq!(p.effective_level_lsb, 0.0);
        assert!(p.policy_fingerprint.starts_with("bds-v1:"));
        assert!(format_plan_summary_zh(&p).contains("已旁路"));
    }
}

#[test]
fn test_pre_limiter_and_double_dither_guards() {
    let mut bad_stage = DitherNoiseShapePolicy::preset_cd_master_16bit();
    bad_stage.stage_placement = DitherGainStage::PreLimiter;
    let ctx = BounceContext::new(
        BitDepth::Float32,
        BitDepth::Int16,
        44_100,
        2,
        BounceStage::MasterFinalDelivery,
    );
    let err = resolve_bounce_policy(&ctx, &bad_stage);
    assert_eq!(err, Err(DitherPolicyError::InvalidStagePlacement));
    if let Err(e) = err {
        assert!(e.to_string().contains("限幅器前"));
    }

    let strict_policy = DitherNoiseShapePolicy::preset_cd_master_16bit();
    let mut chained_ctx = ctx.clone();
    chained_ctx.is_chained_bounce = true;
    assert_eq!(
        resolve_bounce_policy(&chained_ctx, &strict_policy),
        Err(DitherPolicyError::DoubleDitherForbidden)
    );

    let bypass_policy = DitherNoiseShapePolicy::preset_streaming_24bit();
    let res = resolve_bounce_policy(&chained_ctx, &bypass_policy);
    assert!(res.is_ok());
    if let Ok(p) = res {
        assert!(!p.dither_enabled);
        assert!(p.bypassed_due_to_prior_dither);
        assert!(p.warning_count() >= 1);
    }
}

#[test]
fn test_true_peak_headroom_and_audit_severity() {
    let mut ctx = BounceContext::new(
        BitDepth::Float32,
        BitDepth::Int16,
        44_100,
        2,
        BounceStage::MasterFinalDelivery,
    );
    ctx.true_peak_dbtp = Some(-0.05);

    let auto_policy = DitherNoiseShapePolicy::preset_cd_master_16bit();
    let report = audit_bounce_policy(&ctx, &auto_policy);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.passed);
        assert_eq!(r.critical_count, 0);
        assert!(r.plan.safety_headroom_db < -0.2);
        assert!(r.plan.safety_headroom_linear < 1.0);
    }

    let mut strict_policy = DitherNoiseShapePolicy::preset_conservative_tpdf();
    strict_policy.overflow = OverflowPolicy::SaturateClamp;
    let report_clip = audit_bounce_policy(&ctx, &strict_policy);
    assert!(report_clip.is_ok());
    if let Ok(r) = report_clip {
        assert!(!r.passed);
        assert!(r.critical_count >= 1);
        assert!(
            r.findings
                .iter()
                .any(|f| f.severity == AuditSeverity::Critical && f.code == "TRUE_PEAK_CLIP_RISK")
        );
    }
}

#[test]
fn test_high_sample_rate_shaping_and_decorrelation() {
    let mut policy = DitherNoiseShapePolicy::preset_cd_master_16bit();
    policy.shaping = NoiseShapingCurve::AggressiveMastering;
    policy.channel_decorrelation = false;

    let ctx = BounceContext::new(
        BitDepth::Float32,
        BitDepth::Int16,
        96_000,
        2,
        BounceStage::StemExportForMixing,
    );

    let res = resolve_bounce_policy(&ctx, &policy);
    assert!(res.is_ok());
    if let Ok(p) = res {
        let codes: Vec<&str> = p.findings.iter().map(|f| f.code.as_str()).collect();
        assert!(codes.contains(&"HIGH_SR_AGGRESSIVE_SHAPING"));
        assert!(codes.contains(&"STAGE_SHAPING_MISMATCH"));
        assert!(codes.contains(&"CHANNEL_CORRELATED_DITHER"));
        assert_eq!(p.channel_seed(0), p.channel_seed(1));
    }

    let s0 = calculate_channel_seed(42, 0, 0x9e37_79b9_7f4a_7c15, true);
    let s1 = calculate_channel_seed(42, 1, 0x9e37_79b9_7f4a_7c15, true);
    assert_ne!(s0, s1);
}

#[test]
fn test_deterministic_quantize_block_and_reset() {
    let policy = DitherNoiseShapePolicy::preset_cd_master_16bit();
    let ctx = BounceContext::new(
        BitDepth::Float32,
        BitDepth::Int16,
        44_100,
        2,
        BounceStage::MasterFinalDelivery,
    );
    let plan = resolve_bounce_policy(&ctx, &policy);
    assert!(plan.is_ok());
    let Ok(plan) = plan else {
        return;
    };

    let input: Vec<f64> = (0..64).map(|i| (i as f64 * 0.13).sin() * 0.25).collect();
    let mut out_a = vec![0.0; input.len()];
    let mut out_b = vec![0.0; input.len()];
    let mut out_r = vec![0.0; input.len()];

    let st_l = ChannelDitherState::for_plan(&plan, 0);
    let st_r = ChannelDitherState::for_plan(&plan, 1);
    assert!(st_l.is_ok());
    assert!(st_r.is_ok());
    let (Ok(mut ch0), Ok(mut ch1)) = (st_l, st_r) else {
        return;
    };

    let stats_a = ch0.quantize_block(&input, &mut out_a, &plan);
    assert!(stats_a.is_ok());
    ch0.reset();
    let stats_b = ch0.quantize_block(&input, &mut out_b, &plan);
    assert!(stats_b.is_ok());
    assert_eq!(out_a, out_b);

    let stats_r = ch1.quantize_block(&input, &mut out_r, &plan);
    assert!(stats_r.is_ok());
    assert_ne!(out_a, out_r);

    if let Ok(st) = stats_a {
        assert_eq!(st.sample_count, 64);
        assert_eq!(st.clipped_count, 0);
        assert!(st.rms_error_lsb > 0.0);
        assert!(st.max_abs_error_lsb < 4.0);
    }

    let invalid_ch = ChannelDitherState::for_plan(&plan, 2);
    assert!(matches!(
        invalid_ch,
        Err(DitherPolicyError::InvalidChannelIndex { .. })
    ));

    let mut short_out = vec![0.0; 8];
    assert!(matches!(
        ch0.quantize_block(&input, &mut short_out, &plan),
        Err(DitherPolicyError::BlockLengthMismatch { .. })
    ));
}

#[test]
fn test_overflow_wrap_forbidden_and_clamp() {
    let mut policy = DitherNoiseShapePolicy::preset_archive_transparent();
    policy.overflow = OverflowPolicy::WrapForbiddenError;
    let ctx = BounceContext::new(
        BitDepth::Float32,
        BitDepth::Int16,
        48_000,
        1,
        BounceStage::ArchiveLossless,
    );
    let plan = resolve_bounce_policy(&ctx, &policy);
    assert!(plan.is_ok());
    let Ok(plan) = plan else {
        return;
    };
    let st = ChannelDitherState::for_plan(&plan, 0);
    assert!(st.is_ok());
    let Ok(mut ch) = st else {
        return;
    };
    let res = ch.quantize_sample(1.5, &plan, 3);
    assert_eq!(
        res,
        Err(DitherPolicyError::OverflowDetected {
            channel_index: 0,
            sample_index: 3
        })
    );

    let mut clamp_policy = policy;
    clamp_policy.overflow = OverflowPolicy::SaturateClamp;
    let clamp_plan = resolve_bounce_policy(&ctx, &clamp_policy);
    assert!(clamp_plan.is_ok());
    let Ok(clamp_plan) = clamp_plan else {
        return;
    };
    let clamped = ch.quantize_sample(1.5, &clamp_plan, 0);
    assert!(clamped.is_ok());
    if let Ok((val, clipped, _)) = clamped {
        assert!(clipped);
        assert!(val < 1.0 && val > 0.9999);
    }
}

#[test]
fn test_batch_bounce_planning_and_validation_errors() {
    let policy = DitherNoiseShapePolicy::preset_cd_master_16bit();
    let mut jobs = BTreeMap::new();
    jobs.insert(
        String::from("01-master-16"),
        BounceContext::new(
            BitDepth::Float32,
            BitDepth::Int16,
            44_100,
            2,
            BounceStage::MasterFinalDelivery,
        ),
    );
    jobs.insert(
        String::from("02-archive-32f"),
        BounceContext::new(
            BitDepth::Float32,
            BitDepth::Float32,
            48_000,
            2,
            BounceStage::ArchiveLossless,
        ),
    );
    let mut chained = BounceContext::new(
        BitDepth::Int24,
        BitDepth::Int16,
        44_100,
        2,
        BounceStage::MasterFinalDelivery,
    );
    chained.is_chained_bounce = true;
    jobs.insert(String::from("03-double-dither"), chained);

    let summary = plan_batch_bounces(&jobs, &policy);
    assert_eq!(summary.plans.len(), 2);
    assert_eq!(summary.failed_jobs.len(), 1);
    assert!(summary.bypassed_jobs.contains("02-archive-32f"));
    assert!(summary.failed_jobs.contains_key("03-double-dither"));

    let bad_sr = BounceContext::new(
        BitDepth::Float32,
        BitDepth::Int16,
        1_000,
        2,
        BounceStage::MasterFinalDelivery,
    );
    assert_eq!(
        resolve_bounce_policy(&bad_sr, &policy),
        Err(DitherPolicyError::InvalidSampleRate(1_000))
    );
    let bad_ch = BounceContext::new(
        BitDepth::Float32,
        BitDepth::Int16,
        44_100,
        0,
        BounceStage::MasterFinalDelivery,
    );
    assert_eq!(
        resolve_bounce_policy(&bad_ch, &policy),
        Err(DitherPolicyError::InvalidChannelCount(0))
    );
    let mut bad_lvl = policy.clone();
    bad_lvl.level_lsb = 3.0;
    assert!(matches!(
        resolve_bounce_policy(&jobs["01-master-16"], &bad_lvl),
        Err(DitherPolicyError::InvalidDitherLevel(_))
    ));
}
