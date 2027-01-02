use super::*;

fn sample_media(id: u64, total_samples: u64, loopable: bool) -> SourceMediaExtent {
    match SourceMediaExtent::new(SourceMediaId(id), total_samples, 48_000, 2, loopable) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "{}", err);
            SourceMediaExtent {
                media_id: SourceMediaId(id),
                total_source_samples: total_samples,
                sample_rate_hz: 48_000,
                channel_count: 2,
                loopable,
            }
        }
    }
}

fn build_engine() -> SlipGainCrossfadeSpecEngine {
    let mut engine = SlipGainCrossfadeSpecEngine::default();
    assert!(
        engine
            .register_media(sample_media(1, 96_000, false))
            .is_ok()
    );
    assert!(engine.register_media(sample_media(2, 48_000, true)).is_ok());
    engine
}

#[test]
fn test_schema_and_labels_are_chinese() {
    assert_eq!(
        spec_schema_id(),
        "timeline_slip_edit_clip_gain_crossfade_spec_v1"
    );
    let (min_db, max_db) = default_gain_db_bounds();
    assert!((min_db - (-96.0)).abs() < 1e-9);
    assert!((max_db - 24.0).abs() < 1e-9);
    let (min_xf, max_xf) = default_crossfade_ms_bounds();
    assert!((min_xf - 2.0).abs() < 1e-9);
    assert!((max_xf - 2_000.0).abs() < 1e-9);
    let (min_lr, max_lr) = default_loop_ramp_ms_bounds();
    assert!((min_lr - 0.5).abs() < 1e-9);
    assert!((max_lr - 50.0).abs() < 1e-9);

    assert_eq!(
        SlipEditClampMode::ClampToSourceBounds.label_zh(),
        "源边界钳制"
    );
    assert_eq!(SlipEditClampMode::RejectOutOfBounds.label_zh(), "越界拒绝");
    assert_eq!(
        SlipEditClampMode::WrapWithinLoopRegion.label_zh(),
        "循环区回绕"
    );

    assert_eq!(
        SlipEnvelopeFollowMode::FollowAudioContent.label_zh(),
        "包络跟随音频内容"
    );
    assert_eq!(
        SlipEnvelopeFollowMode::LockToTimelineWindow.label_zh(),
        "包络锁定时间线窗口"
    );
    assert_eq!(
        SlipEnvelopeFollowMode::ScaleProportionalToWindow.label_zh(),
        "包络按窗口比例缩放"
    );

    assert_eq!(GainSegmentCurve::LinearDb.label_zh(), "分贝线性");
    assert_eq!(GainSegmentCurve::LinearAmplitude.label_zh(), "振幅线性");
    assert_eq!(GainSegmentCurve::SmoothSCurve.label_zh(), "平滑S曲线");
    assert_eq!(GainSegmentCurve::HoldStep.label_zh(), "阶跃保持");

    assert_eq!(CrossfadeCurveLaw::EqualPower.label_zh(), "等功率曲线");
    assert_eq!(CrossfadeCurveLaw::Linear.label_zh(), "线性曲线");
    assert_eq!(CrossfadeCurveLaw::SCurve.label_zh(), "S形余弦曲线");
    assert_eq!(
        CrossfadeCurveLaw::EqualPowerSCurve.label_zh(),
        "等功率S曲线"
    );

    assert_eq!(CrossfadeAlignment::CenteredOnSeam.label_zh(), "接缝居中");
    assert_eq!(CrossfadeAlignment::PreSeam.label_zh(), "接缝前倾");
    assert_eq!(CrossfadeAlignment::PostSeam.label_zh(), "接缝后倾");
    assert_eq!(
        CrossfadeAlignment::OverlapExact.label_zh(),
        "严格匹配重叠区"
    );

    assert_eq!(LoopRampShape::Linear.label_zh(), "线性斜坡");
    assert_eq!(LoopRampShape::RaisedCosine.label_zh(), "升余弦斜坡");
    assert_eq!(LoopRampShape::EqualPowerHalf.label_zh(), "半周期等功率斜坡");
}

#[test]
fn test_media_and_time_conversions() {
    let media = sample_media(10, 48_000, false);
    assert!((media.duration_ms() - 1000.0).abs() < 1e-6);
    assert_eq!(ms_to_samples(10.0, 48_000), Ok(480));
    assert!((samples_to_ms(480, 48_000) - 10.0).abs() < 1e-6);
    assert_eq!(samples_to_ms(480, 0), 0.0);
    assert!(SourceMediaExtent::new(SourceMediaId(11), 100, 100, 2, false).is_err());
    assert!(SourceMediaExtent::new(SourceMediaId(12), 100, 48_000, 0, false).is_err());
    assert!(SourceMediaExtent::new(SourceMediaId(13), 0, 48_000, 2, false).is_err());
    assert!(ms_to_samples(-1.0, 48_000).is_err());
    assert!(ms_to_samples(f64::NAN, 48_000).is_err());
    assert!(ms_to_samples(10.0, 100).is_err());

    assert_eq!(db_to_linear(-96.0), 0.0);
    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-9);
    assert!((db_to_linear(-6.020599913279624) - 0.5).abs() < 1e-6);
    assert_eq!(linear_to_db(0.0), -96.0);
    assert!((linear_to_db(1.0) - 0.0).abs() < 1e-9);
}

#[test]
fn test_slip_edit_clamp_and_reject_boundaries() {
    let mut engine = build_engine();
    let clip = TimelineClipSpan::new(
        TimelineClipId(1),
        TrackLaneId(1),
        SourceMediaId(1),
        10_000,
        24_000,
        12_000,
    );
    assert!(engine.insert_clip(clip).is_ok());

    let reject_res = engine.apply_slip_edit(SlipEditRequest {
        clip_id: TimelineClipId(1),
        requested_delta_samples: -20_000,
        clamp_mode: SlipEditClampMode::RejectOutOfBounds,
        envelope_mode: SlipEnvelopeFollowMode::LockToTimelineWindow,
    });
    assert!(matches!(
        reject_res,
        Err(SlipGainCrossfadeError::SlipOffsetOutOfBounds {
            min_offset: 0,
            max_offset: 72_000,
            ..
        })
    ));

    let clamp_left = engine.apply_slip_edit(SlipEditRequest {
        clip_id: TimelineClipId(1),
        requested_delta_samples: -20_000,
        clamp_mode: SlipEditClampMode::ClampToSourceBounds,
        envelope_mode: SlipEnvelopeFollowMode::LockToTimelineWindow,
    });
    let receipt_left = match clamp_left {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(receipt_left.slip_outcome.next_source_offset_samples, 0);
    assert_eq!(receipt_left.slip_outcome.applied_delta_samples, -12_000);
    assert!(receipt_left.slip_outcome.clamped);
    assert!(!receipt_left.slip_outcome.wrapped);
    assert_eq!(receipt_left.slip_outcome.remaining_left_handle_samples, 0);
    assert_eq!(
        receipt_left.slip_outcome.remaining_right_handle_samples,
        72_000
    );

    let clamp_right = engine.apply_slip_edit(SlipEditRequest {
        clip_id: TimelineClipId(1),
        requested_delta_samples: 100_000,
        clamp_mode: SlipEditClampMode::ClampToSourceBounds,
        envelope_mode: SlipEnvelopeFollowMode::LockToTimelineWindow,
    });
    let receipt_right = match clamp_right {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(
        receipt_right.slip_outcome.next_source_offset_samples,
        72_000
    );
    assert_eq!(receipt_right.slip_outcome.applied_delta_samples, 72_000);
    assert!(receipt_right.slip_outcome.clamped);
    assert_eq!(
        receipt_right.slip_outcome.remaining_left_handle_samples,
        72_000
    );
    assert_eq!(receipt_right.slip_outcome.remaining_right_handle_samples, 0);
}

#[test]
fn test_slip_envelope_follow_vs_lock_modes() {
    let mut engine = build_engine();
    let clip = TimelineClipSpan::new(
        TimelineClipId(2),
        TrackLaneId(1),
        SourceMediaId(1),
        0,
        20_000,
        10_000,
    );
    assert!(engine.insert_clip(clip).is_ok());

    let n1 = match ClipGainNode::new(EnvelopeNodeId(1), 2_000, -6.0, GainSegmentCurve::LinearDb) {
        Ok(n) => n,
        Err(_) => return,
    };
    let n2 = match ClipGainNode::new(
        EnvelopeNodeId(2),
        10_000,
        6.0,
        GainSegmentCurve::SmoothSCurve,
    ) {
        Ok(n) => n,
        Err(_) => return,
    };
    let n3 = match ClipGainNode::new(
        EnvelopeNodeId(3),
        18_000,
        0.0,
        GainSegmentCurve::LinearAmplitude,
    ) {
        Ok(n) => n,
        Err(_) => return,
    };
    assert!(engine.upsert_clip_gain_node(TimelineClipId(2), n1).is_ok());
    assert!(engine.upsert_clip_gain_node(TimelineClipId(2), n2).is_ok());
    assert!(engine.upsert_clip_gain_node(TimelineClipId(2), n3).is_ok());
    assert!(
        engine
            .set_clip_static_trim_db(TimelineClipId(2), -2.0)
            .is_ok()
    );

    let follow_res = engine.apply_slip_edit(SlipEditRequest {
        clip_id: TimelineClipId(2),
        requested_delta_samples: 4_000,
        clamp_mode: SlipEditClampMode::ClampToSourceBounds,
        envelope_mode: SlipEnvelopeFollowMode::FollowAudioContent,
    });
    let follow_receipt = match follow_res {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(
        follow_receipt
            .slip_outcome
            .envelope_shift
            .clipped_left_nodes,
        1
    );
    assert_eq!(
        follow_receipt
            .slip_outcome
            .envelope_shift
            .synthesized_boundary_nodes,
        1
    );
    assert_eq!(
        follow_receipt.slip_outcome.envelope_shift.preserved_nodes,
        2
    );

    let updated = match engine.clip(TimelineClipId(2)) {
        Some(c) => c,
        None => return,
    };
    assert!(updated.gain_envelope.nodes.contains_key(&0));
    assert!(updated.gain_envelope.nodes.contains_key(&6_000));
    assert!(updated.gain_envelope.nodes.contains_key(&14_000));
    assert!((updated.gain_envelope.evaluate_envelope_only_db(0) - (-3.0)).abs() < 1e-6);
    assert!((updated.gain_envelope.peak_gain_db() - 4.0).abs() < 1e-6);
    assert!((updated.gain_envelope.min_gain_db() - (-5.0)).abs() < 1e-6);

    let lock_res = engine.apply_slip_edit(SlipEditRequest {
        clip_id: TimelineClipId(2),
        requested_delta_samples: 2_000,
        clamp_mode: SlipEditClampMode::ClampToSourceBounds,
        envelope_mode: SlipEnvelopeFollowMode::LockToTimelineWindow,
    });
    assert!(lock_res.is_ok());
    let locked_clip = match engine.clip(TimelineClipId(2)) {
        Some(c) => c,
        None => return,
    };
    assert!(locked_clip.gain_envelope.nodes.contains_key(&6_000));
    assert!(locked_clip.gain_envelope.nodes.contains_key(&14_000));

    let removed = engine.remove_clip_gain_node(TimelineClipId(2), 14_000);
    assert!(matches!(removed, Ok(Some(_))));
}

#[test]
fn test_equal_power_linear_and_scurve_crossfade_laws() {
    for curve in [
        CrossfadeCurveLaw::EqualPower,
        CrossfadeCurveLaw::EqualPowerSCurve,
    ] {
        assert!(curve.is_equal_power());
        let max_dev = measure_equal_power_max_deviation(curve, 256);
        assert!(max_dev <= 1e-5);
        let mid = match evaluate_crossfade_pair(curve, 0.5) {
            Ok(p) => p,
            Err(_) => return,
        };
        assert!((mid.power_sum - 1.0).abs() <= 1e-12);
    }

    let lin_mid = match evaluate_crossfade_pair(CrossfadeCurveLaw::Linear, 0.5) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert!((lin_mid.voltage_sum - 1.0).abs() <= 1e-12);
    assert!((lin_mid.outgoing_gain - 0.5).abs() <= 1e-12);
    assert!((lin_mid.incoming_gain - 0.5).abs() <= 1e-12);

    let s_mid = match evaluate_crossfade_pair(CrossfadeCurveLaw::SCurve, 0.5) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert!((s_mid.voltage_sum - 1.0).abs() <= 1e-12);
    assert!(evaluate_crossfade_pair(CrossfadeCurveLaw::Linear, -0.1).is_err());
    assert!(evaluate_crossfade_pair(CrossfadeCurveLaw::Linear, 1.1).is_err());
    assert!(evaluate_crossfade_pair(CrossfadeCurveLaw::Linear, f64::NAN).is_err());
}

#[test]
fn test_adjacent_overlap_and_touching_crossfade_recompute() {
    let mut engine = build_engine();
    let clip_a = TimelineClipSpan::new(
        TimelineClipId(10),
        TrackLaneId(3),
        SourceMediaId(1),
        0,
        10_000,
        10_000,
    );
    let clip_b = TimelineClipSpan::new(
        TimelineClipId(11),
        TrackLaneId(3),
        SourceMediaId(1),
        8_000,
        10_000,
        10_000,
    );
    let clip_c = TimelineClipSpan::new(
        TimelineClipId(12),
        TrackLaneId(3),
        SourceMediaId(1),
        18_000,
        10_000,
        10_000,
    );
    assert!(engine.insert_clip(clip_a).is_ok());
    assert!(engine.insert_clip(clip_b).is_ok());
    let report = match engine.insert_clip(clip_c) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(report.seams.len(), 2);
    let seam_vec: Vec<&CrossfadeSeamPlan> = report.seams.values().collect();
    assert_eq!(seam_vec[0].start_samples, 8_000);
    assert_eq!(seam_vec[0].end_samples, 10_000);
    assert_eq!(seam_vec[0].duration_samples, 2_000);
    assert_eq!(seam_vec[1].start_samples, 17_760);
    assert_eq!(seam_vec[1].end_samples, 18_240);
    assert_eq!(seam_vec[1].duration_samples, 480);

    let gain_a = match engine.evaluate_composite_gain_at(TimelineClipId(10), 9_000) {
        Ok(g) => g,
        Err(_) => return,
    };
    let gain_b = match engine.evaluate_composite_gain_at(TimelineClipId(11), 9_000) {
        Ok(g) => g,
        Err(_) => return,
    };
    let power_sum = gain_a.crossfade_linear * gain_a.crossfade_linear
        + gain_b.crossfade_linear * gain_b.crossfade_linear;
    assert!((power_sum - 1.0).abs() <= 1e-5);

    let audit = engine.audit_track_invariants(TrackLaneId(3));
    assert!(audit.passed);
    assert_eq!(audit.clip_count, 3);
    assert_eq!(audit.seam_count, 2);
    assert!(audit.all_crossfades_non_colliding);
    assert!(audit.max_equal_power_deviation <= 1e-5);
}

#[test]
fn test_loop_wrap_slip_and_anticlick_ramp_plan() {
    let mut engine = build_engine();
    let mut looped = TimelineClipSpan::new(
        TimelineClipId(20),
        TrackLaneId(5),
        SourceMediaId(2),
        1_000,
        24_000,
        4_000,
    );
    looped.loop_enabled = true;
    looped.loop_start_source_samples = 4_000;
    looped.loop_length_source_samples = 8_000;
    looped.fade_in = ClipEdgeFadeSpec {
        duration_samples: 240,
        curve: CrossfadeCurveLaw::SCurve,
    };
    looped.fade_out = ClipEdgeFadeSpec {
        duration_samples: 240,
        curve: CrossfadeCurveLaw::EqualPower,
    };

    assert!(engine.insert_clip(looped).is_ok());
    let plan = match engine.loop_ramp_plan(TimelineClipId(20)) {
        Some(p) => p.clone(),
        None => {
            assert!(false, "循环片段必须生成防爆音斜坡计划");
            return;
        }
    };
    assert_eq!(plan.ramp_samples, 144);
    assert!(!plan.clamped_by_loop_fraction);
    assert_eq!(plan.crossing_timeline_positions, vec![9_000, 17_000]);
    assert!(plan.requires_declick_for_step);

    let at_crossing = match engine.evaluate_composite_gain_at(TimelineClipId(20), 9_000) {
        Ok(g) => g,
        Err(_) => return,
    };
    assert!(at_crossing.loop_ramp_linear.abs() <= 1e-12);

    let away_from_crossing = match engine.evaluate_composite_gain_at(TimelineClipId(20), 12_000) {
        Ok(g) => g,
        Err(_) => return,
    };
    assert!((away_from_crossing.loop_ramp_linear - 1.0).abs() <= 1e-12);

    let wrapped_receipt = match engine.apply_slip_edit(SlipEditRequest {
        clip_id: TimelineClipId(20),
        requested_delta_samples: -1_000,
        clamp_mode: SlipEditClampMode::WrapWithinLoopRegion,
        envelope_mode: SlipEnvelopeFollowMode::ScaleProportionalToWindow,
    }) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(wrapped_receipt.slip_outcome.wrapped);
    assert_eq!(
        wrapped_receipt.slip_outcome.next_source_offset_samples,
        11_000
    );

    let audit = engine.audit_track_invariants(TrackLaneId(5));
    assert!(audit.passed);
    assert_eq!(audit.looped_clip_count, 1);
}

#[test]
fn test_error_display_and_policy_updates() {
    let mut engine = build_engine();
    let mut locked_clip = TimelineClipSpan::new(
        TimelineClipId(30),
        TrackLaneId(8),
        SourceMediaId(1),
        0,
        4_800,
        0,
    );
    locked_clip.locked = true;
    assert!(engine.insert_clip(locked_clip).is_ok());

    let lock_err = engine.apply_slip_edit(SlipEditRequest {
        clip_id: TimelineClipId(30),
        requested_delta_samples: 100,
        clamp_mode: SlipEditClampMode::ClampToSourceBounds,
        envelope_mode: SlipEnvelopeFollowMode::LockToTimelineWindow,
    });
    match lock_err {
        Err(err) => assert!(err.to_string().contains("锁定")),
        Ok(_) => assert!(false, "锁定片段不应允许滑动"),
    }

    let mut bad_policy = CrossfadePolicyConfig::default();
    bad_policy.max_clip_ratio = 0.8;
    assert!(engine.set_crossfade_policy(bad_policy).is_err());

    let mut good_policy = CrossfadePolicyConfig::default();
    good_policy.default_curve = CrossfadeCurveLaw::EqualPowerSCurve;
    good_policy.alignment = CrossfadeAlignment::CenteredOnSeam;
    assert!(engine.set_crossfade_policy(good_policy).is_ok());
    assert_eq!(
        engine.crossfade_policy().default_curve,
        CrossfadeCurveLaw::EqualPowerSCurve
    );

    let mut good_loop = LoopAntiClickConfig::default();
    good_loop.shape = LoopRampShape::EqualPowerHalf;
    good_loop.ramp_duration_ms = 5.0;
    assert!(engine.set_loop_config(good_loop).is_ok());
    assert_eq!(engine.loop_config().shape, LoopRampShape::EqualPowerHalf);
    assert!(engine.revision() >= 4);

    assert!(engine.remove_clip(TimelineClipId(30)).is_ok());
    assert!(engine.track_seams(TrackLaneId(8)).is_some());
}
