use super::{
    AutoCrossfadePolicy, CompSnapshotId, CompingSpecError, CompingTrackSession, CrossfadeCurve,
    CrossfadeDegradation, SampleBlendInstruction, SampleRange, SeamAlignment, TakeClip, TakeClipId,
    TakeLaneId,
};

fn build_demo_session() -> Result<CompingTrackSession, CompingSpecError> {
    let mut session =
        CompingTrackSession::new("主唱拼轨轨", 48_000, AutoCrossfadePolicy::standard_48khz())?;
    session.add_lane(TakeLaneId(1), "第一遍录音", 1, 0)?;
    session.add_lane(TakeLaneId(2), "第二遍录音", 2, 1)?;
    session.add_lane(TakeLaneId(3), "第三遍录音", 3, 2)?;

    session.add_clip(TakeClip::new(
        TakeClipId(101),
        TakeLaneId(1),
        SampleRange::new(0, 48_000)?,
        52_000,
        2_000,
        0.0,
        "主唱第一遍整段",
    )?)?;
    session.add_clip(TakeClip::new(
        TakeClipId(201),
        TakeLaneId(2),
        SampleRange::new(0, 48_000)?,
        52_000,
        2_000,
        -1.5,
        "主唱第二遍整段",
    )?)?;
    session.add_clip(TakeClip::new(
        TakeClipId(301),
        TakeLaneId(3),
        SampleRange::new(0, 48_000)?,
        48_000,
        0,
        0.5,
        "主唱第三遍无余量段",
    )?)?;
    Ok(session)
}

#[test]
fn test_crossfade_curve_math_invariants() -> Result<(), CompingSpecError> {
    for &t in &[0.0, 0.25, 0.5, 0.75, 1.0] {
        let ep = CrossfadeCurve::EqualPower.evaluate_gains(t)?;
        assert!((ep.energy_sum - 1.0).abs() < 1e-12);
        let sc = CrossfadeCurve::SCurve.evaluate_gains(t)?;
        assert!((sc.amplitude_sum - 1.0).abs() < 1e-12);
        let lin = CrossfadeCurve::Linear.evaluate_gains(t)?;
        assert!((lin.amplitude_sum - 1.0).abs() < 1e-12);
    }

    let ep_mid = CrossfadeCurve::EqualPower.evaluate_gains(0.5)?;
    assert!((ep_mid.fade_out_gain - ep_mid.fade_in_gain).abs() < 1e-12);
    assert!((ep_mid.fade_out_gain - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12);

    let sc_quarter = CrossfadeCurve::SCurve.evaluate_gains(0.25)?;
    let lin_quarter = CrossfadeCurve::Linear.evaluate_gains(0.25)?;
    assert!(sc_quarter.fade_in_gain < lin_quarter.fade_in_gain);

    assert_eq!(
        CrossfadeCurve::EqualPower.evaluate_gains(-0.01),
        Err(CompingSpecError::InvalidNormalizedProgress)
    );
    assert_eq!(
        CrossfadeCurve::SCurve.evaluate_gains(1.01),
        Err(CompingSpecError::InvalidNormalizedProgress)
    );
    assert_eq!(
        CrossfadeCurve::Linear.evaluate_gains(f64::NAN),
        Err(CompingSpecError::InvalidNormalizedProgress)
    );
    assert_eq!(CrossfadeCurve::EqualPower.label_zh(), "等功率曲线");
    assert_eq!(CrossfadeCurve::SCurve.label_zh(), "平滑双弯曲线");
    assert_eq!(CrossfadeCurve::Linear.label_zh(), "线性曲线");
    Ok(())
}

#[test]
fn test_selection_carving_splitting_and_coalescing() -> Result<(), CompingSpecError> {
    let mut session = build_demo_session()?;
    let _r1 = session.promote_selection(
        TakeLaneId(1),
        TakeClipId(101),
        SampleRange::new(0, 30_000)?,
        None,
    )?;
    let _r2 = session.promote_selection(
        TakeLaneId(2),
        TakeClipId(201),
        SampleRange::new(10_000, 20_000)?,
        Some(CrossfadeCurve::SCurve),
    )?;

    assert_eq!(session.selections().len(), 3);
    let plan = session.flatten_active_comp()?;
    assert_eq!(plan.segments.len(), 3);
    assert_eq!(
        plan.segments[0].timeline_range,
        SampleRange::new(0, 10_000)?
    );
    assert_eq!(plan.segments[0].lane_id, TakeLaneId(1));
    assert_eq!(
        plan.segments[1].timeline_range,
        SampleRange::new(10_000, 20_000)?
    );
    assert_eq!(plan.segments[1].lane_id, TakeLaneId(2));
    assert_eq!(
        plan.segments[2].timeline_range,
        SampleRange::new(20_000, 30_000)?
    );
    assert_eq!(plan.segments[2].lane_id, TakeLaneId(1));
    assert_eq!(plan.total_covered_samples, 30_000);
    assert_eq!(plan.seams.len(), 2);
    assert_eq!(plan.seams[0].effective_curve, Some(CrossfadeCurve::SCurve));
    assert_eq!(plan.seams[1].effective_curve, Some(CrossfadeCurve::SCurve));

    let middle_id = plan.segments[1].source_region_id;
    let switched_clip = session.switch_region_lane(middle_id, TakeLaneId(1))?;
    assert_eq!(switched_clip, TakeClipId(101));

    let plan_same_clip = session.flatten_active_comp()?;
    assert_eq!(plan_same_clip.seams.len(), 2);
    assert_eq!(
        plan_same_clip.seams[0].degradation,
        CrossfadeDegradation::ContinuousSameClipNoFade
    );

    let cleared = session.clear_selection_range(SampleRange::new(12_000, 18_000)?)?;
    assert_eq!(cleared, 1);
    let plan_with_gap = session.flatten_active_comp()?;
    assert_eq!(plan_with_gap.gaps, vec![SampleRange::new(12_000, 18_000)?]);
    assert_eq!(plan_with_gap.total_gap_samples, 6_000);

    let _fill_back = session.promote_selection(
        TakeLaneId(1),
        TakeClipId(101),
        SampleRange::new(12_000, 18_000)?,
        None,
    )?;
    let _reset_all = session.promote_selection(
        TakeLaneId(1),
        TakeClipId(101),
        SampleRange::new(10_000, 20_000)?,
        None,
    )?;
    let merged = session.coalesce_adjacent_selections();
    assert_eq!(merged, 2);
    assert_eq!(session.selections().len(), 1);
    Ok(())
}

#[test]
fn test_handle_shortfall_asymmetric_shift_and_linear_downgrade() -> Result<(), CompingSpecError> {
    let mut session = CompingTrackSession::new(
        "吉他拼轨轨",
        48_000,
        AutoCrossfadePolicy {
            enabled: true,
            default_curve: CrossfadeCurve::EqualPower,
            alignment: SeamAlignment::Centered,
            target_length_samples: 400,
            min_effective_samples: 64,
            max_region_fraction_bps: 5_000,
            allow_handle_degradation: true,
        },
    )?;
    session.add_lane(TakeLaneId(1), "吉他第一遍", 1, 0)?;
    session.add_lane(TakeLaneId(2), "吉他第二遍", 2, 1)?;
    session.add_lane(TakeLaneId(3), "吉他第三遍", 3, 2)?;

    session.add_clip(TakeClip::new(
        TakeClipId(1),
        TakeLaneId(1),
        SampleRange::new(0, 10_000)?,
        11_000,
        0,
        0.0,
        "左段带足额尾余量",
    )?)?;
    session.add_clip(TakeClip::new(
        TakeClipId(2),
        TakeLaneId(2),
        SampleRange::new(10_000, 20_000)?,
        10_040,
        40,
        0.0,
        "中段仅四十采样头余量且无尾余量",
    )?)?;
    session.add_clip(TakeClip::new(
        TakeClipId(3),
        TakeLaneId(3),
        SampleRange::new(20_000, 30_000)?,
        10_020,
        20,
        0.0,
        "右段仅二十采样头余量",
    )?)?;

    session.promote_selection(
        TakeLaneId(1),
        TakeClipId(1),
        SampleRange::new(0, 10_000)?,
        None,
    )?;
    session.promote_selection(
        TakeLaneId(2),
        TakeClipId(2),
        SampleRange::new(10_000, 20_000)?,
        None,
    )?;
    session.promote_selection(
        TakeLaneId(3),
        TakeClipId(3),
        SampleRange::new(20_000, 30_000)?,
        None,
    )?;

    let plan = session.flatten_active_comp()?;
    assert_eq!(plan.seams.len(), 2);

    let seam0 = &plan.seams[0];
    assert_eq!(seam0.pre_seam_samples, 40);
    assert_eq!(seam0.post_seam_samples, 360);
    assert_eq!(
        seam0.effective_range,
        Some(SampleRange::new(9_960, 10_360)?)
    );
    assert_eq!(seam0.effective_curve, Some(CrossfadeCurve::EqualPower));
    assert_eq!(seam0.degradation, CrossfadeDegradation::AsymmetricShifted);

    let seam1 = &plan.seams[1];
    assert_eq!(seam1.pre_seam_samples, 20);
    assert_eq!(seam1.post_seam_samples, 0);
    assert_eq!(
        seam1.effective_range,
        Some(SampleRange::new(19_980, 20_000)?)
    );
    assert_eq!(seam1.effective_curve, Some(CrossfadeCurve::Linear));
    assert_eq!(
        seam1.degradation,
        CrossfadeDegradation::DowngradedToLinearShortWindow
    );
    assert_eq!(plan.degraded_seam_count, 2);
    assert_eq!(plan.hard_cut_seam_count, 0);
    Ok(())
}

#[test]
fn test_handle_exhaustion_hard_cut_and_strict_policy() -> Result<(), CompingSpecError> {
    let mut session =
        CompingTrackSession::new("鼓组拼轨轨", 48_000, AutoCrossfadePolicy::standard_48khz())?;
    session.add_lane(TakeLaneId(1), "鼓组第一遍", 1, 0)?;
    session.add_lane(TakeLaneId(2), "鼓组第二遍", 2, 1)?;

    session.add_clip(TakeClip::new(
        TakeClipId(11),
        TakeLaneId(1),
        SampleRange::new(0, 5_000)?,
        5_000,
        0,
        0.0,
        "鼓组无尾余量",
    )?)?;
    session.add_clip(TakeClip::new(
        TakeClipId(22),
        TakeLaneId(2),
        SampleRange::new(5_000, 10_000)?,
        5_000,
        0,
        0.0,
        "鼓组无头余量",
    )?)?;

    session.promote_selection(
        TakeLaneId(1),
        TakeClipId(11),
        SampleRange::new(0, 5_000)?,
        None,
    )?;
    session.promote_selection(
        TakeLaneId(2),
        TakeClipId(22),
        SampleRange::new(5_000, 10_000)?,
        None,
    )?;

    let plan = session.flatten_active_comp()?;
    assert_eq!(plan.seams.len(), 1);
    assert_eq!(plan.seams[0].effective_range, None);
    assert_eq!(plan.seams[0].effective_curve, None);
    assert_eq!(
        plan.seams[0].degradation,
        CrossfadeDegradation::FallbackHardCutZeroCrossingHint
    );
    assert_eq!(plan.hard_cut_seam_count, 1);

    let strict_policy = AutoCrossfadePolicy {
        allow_handle_degradation: false,
        ..AutoCrossfadePolicy::standard_48khz()
    };
    session.set_crossfade_policy(strict_policy)?;
    let strict_plan = session.flatten_active_comp()?;
    assert_eq!(
        strict_plan.seams[0].degradation,
        CrossfadeDegradation::FallbackHardCutZeroCrossingHint
    );
    assert!(strict_plan.seams[0].diagnostic_zh.contains("禁止降级"));
    Ok(())
}

#[test]
fn test_region_length_cap_prevents_seam_collision() -> Result<(), CompingSpecError> {
    let mut session = CompingTrackSession::new(
        "短句拼轨轨",
        48_000,
        AutoCrossfadePolicy {
            enabled: true,
            default_curve: CrossfadeCurve::EqualPower,
            alignment: SeamAlignment::Centered,
            target_length_samples: 600,
            min_effective_samples: 32,
            max_region_fraction_bps: 5_000,
            allow_handle_degradation: true,
        },
    )?;
    session.add_lane(TakeLaneId(1), "第一遍", 1, 0)?;
    session.add_lane(TakeLaneId(2), "第二遍", 2, 1)?;
    session.add_clip(TakeClip::new(
        TakeClipId(1),
        TakeLaneId(1),
        SampleRange::new(0, 10_000)?,
        14_000,
        2_000,
        0.0,
        "第一遍素材",
    )?)?;
    session.add_clip(TakeClip::new(
        TakeClipId(2),
        TakeLaneId(2),
        SampleRange::new(0, 10_000)?,
        14_000,
        2_000,
        0.0,
        "第二遍素材",
    )?)?;

    session.promote_selection(
        TakeLaneId(1),
        TakeClipId(1),
        SampleRange::new(1_000, 4_000)?,
        None,
    )?;
    session.promote_selection(
        TakeLaneId(2),
        TakeClipId(2),
        SampleRange::new(4_000, 4_200)?,
        None,
    )?;
    session.promote_selection(
        TakeLaneId(1),
        TakeClipId(1),
        SampleRange::new(4_200, 7_000)?,
        None,
    )?;

    let plan = session.flatten_active_comp()?;
    assert_eq!(plan.seams.len(), 2);
    let left_seam = plan.seams[0].effective_range;
    let right_seam = plan.seams[1].effective_range;
    assert!(left_seam.is_some());
    assert!(right_seam.is_some());
    if let (Some(w0), Some(w1)) = (left_seam, right_seam) {
        assert!(w0.end_sample <= w1.start_sample);
        assert_eq!(w0.end_sample, 4_100);
        assert_eq!(w1.start_sample, 4_100);
    }
    Ok(())
}

#[test]
fn test_snapshot_lifecycle_switching_and_diff() -> Result<(), CompingSpecError> {
    let mut session = build_demo_session()?;
    let r_left = session.promote_selection(
        TakeLaneId(1),
        TakeClipId(101),
        SampleRange::new(0, 24_000)?,
        None,
    )?;
    let r_right = session.promote_selection(
        TakeLaneId(2),
        TakeClipId(201),
        SampleRange::new(24_000, 48_000)?,
        None,
    )?;

    let snap_a = session.create_snapshot("主唱版本甲", "情绪自然版本")?;
    assert_eq!(session.active_snapshot_id(), Some(snap_a));
    assert!(!session.has_unsaved_changes());

    session.nudge_seam(r_left, r_right, 20_000)?;
    assert!(session.has_unsaved_changes());
    session.set_crossfade_policy(AutoCrossfadePolicy {
        default_curve: CrossfadeCurve::SCurve,
        ..AutoCrossfadePolicy::standard_48khz()
    })?;
    let snap_b = session.create_snapshot("主唱版本乙", "提前切入第二遍")?;

    let diff = session.diff_snapshots(snap_a, snap_b)?;
    assert_eq!(diff.from_region_count, 2);
    assert_eq!(diff.to_region_count, 2);
    assert_eq!(diff.from_covered_samples, 48_000);
    assert_eq!(diff.to_covered_samples, 48_000);
    assert_eq!(diff.unchanged_region_count, 0);
    assert_eq!(diff.changed_region_count, 4);

    let snap_copy = session.duplicate_snapshot(snap_a, "主唱版本甲备份")?;
    let switch_report = session.switch_snapshot(snap_a)?;
    assert_eq!(switch_report.previous_snapshot_id, Some(snap_b));
    assert_eq!(switch_report.active_snapshot_id, snap_a);
    assert_eq!(switch_report.restored_region_count, 2);
    assert!(!switch_report.had_unsaved_changes);
    assert_eq!(
        session.crossfade_policy().default_curve,
        CrossfadeCurve::EqualPower
    );

    assert_eq!(
        session.delete_snapshot(snap_a),
        Err(CompingSpecError::CannotDeleteActiveSnapshot {
            snapshot_id: snap_a
        })
    );
    session.delete_snapshot(snap_copy)?;
    assert_eq!(
        session.switch_snapshot(CompSnapshotId(999)),
        Err(CompingSpecError::SnapshotNotFound {
            snapshot_id: CompSnapshotId(999)
        })
    );
    Ok(())
}

#[test]
fn test_sample_blend_instruction_and_summary() -> Result<(), CompingSpecError> {
    let mut session = build_demo_session()?;
    session.promote_selection(
        TakeLaneId(1),
        TakeClipId(101),
        SampleRange::new(0, 10_000)?,
        None,
    )?;
    session.promote_selection(
        TakeLaneId(2),
        TakeClipId(201),
        SampleRange::new(10_000, 20_000)?,
        None,
    )?;

    let plan = session.flatten_active_comp()?;
    let single = plan.sample_blend_at(500)?;
    match single {
        Some(SampleBlendInstruction::SingleClip {
            clip_id,
            source_sample,
            linear_gain,
        }) => {
            assert_eq!(clip_id, TakeClipId(101));
            assert_eq!(source_sample, 2_500);
            assert!((linear_gain - 1.0).abs() < 1e-12);
        }
        other => {
            assert!(other.is_none(), "预期返回单片段采样指令");
        }
    }

    let blended = plan.sample_blend_at(10_000)?;
    assert!(matches!(
        blended,
        Some(SampleBlendInstruction::Crossfade {
            left_clip_id: TakeClipId(101),
            right_clip_id: TakeClipId(201),
            curve: CrossfadeCurve::EqualPower,
            ..
        })
    ));

    let outside = plan.sample_blend_at(30_000)?;
    assert!(outside.is_none());

    let summary = plan.summary_zh();
    assert!(summary.contains("主唱拼轨轨"));
    assert!(summary.contains("有效片段 2 段"));
    assert!(summary.contains("接缝 1 处"));
    Ok(())
}

#[test]
fn test_validation_and_error_messages_in_simplified_chinese() -> Result<(), CompingSpecError> {
    let err_sr = CompingTrackSession::new("测试轨", 0, AutoCrossfadePolicy::standard_48khz());
    assert!(err_sr.is_err());
    if let Err(err) = err_sr {
        assert!(err.to_string().contains("采样率无效"));
    }

    let bad_policy = AutoCrossfadePolicy {
        max_region_fraction_bps: 6_000,
        ..AutoCrossfadePolicy::standard_48khz()
    };
    let err_policy = bad_policy.validate();
    assert!(err_policy.is_err());
    if let Err(err) = err_policy {
        assert!(err.to_string().contains("万分之五千"));
    }

    let mut session = build_demo_session()?;
    session.set_lane_locked(TakeLaneId(1), true)?;
    let err_lock = session.set_clip_muted(TakeLaneId(1), TakeClipId(101), true);
    assert_eq!(
        err_lock,
        Err(CompingSpecError::LaneLocked {
            lane_id: TakeLaneId(1)
        })
    );

    session.set_lane_locked(TakeLaneId(1), false)?;
    session.set_clip_muted(TakeLaneId(1), TakeClipId(101), true)?;
    let err_mute = session.promote_selection(
        TakeLaneId(1),
        TakeClipId(101),
        SampleRange::new(0, 1_000)?,
        None,
    );
    assert_eq!(
        err_mute,
        Err(CompingSpecError::ClipMuted {
            clip_id: TakeClipId(101)
        })
    );

    session.set_crossfade_policy(AutoCrossfadePolicy::disabled())?;
    session.promote_selection(
        TakeLaneId(2),
        TakeClipId(201),
        SampleRange::new(0, 10_000)?,
        None,
    )?;
    session.promote_selection(
        TakeLaneId(3),
        TakeClipId(301),
        SampleRange::new(10_000, 20_000)?,
        None,
    )?;
    let disabled_plan = session.flatten_active_comp()?;
    assert_eq!(
        disabled_plan.seams[0].degradation,
        CrossfadeDegradation::DisabledByPolicy
    );
    Ok(())
}
