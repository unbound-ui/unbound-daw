use super::{
    AudioClipDescriptor, BridgeReason, ChannelLinkMode, ClipBoundaryPolicy, DiscardReason,
    EnvelopeDetectionMode, FadeCurveShape, FadePlacementMode, GateState, HysteresisGateConfig,
    MinActiveScope, MultiChannelAudioBuffer, MultiChannelZeroCrossStrategy, PadOverlapPolicy,
    ShortSegmentFadePolicy, StripOperationMode, StripSilenceError, StripSilenceSpec,
    ZeroCrossingPolicy, ZeroCrossingStatus, analyze_gate_envelope, apply_segment_fades_to_buffer,
    build_strip_silence_plan, dbfs_to_linear, evaluate_fade_gain, frames_to_ms, linear_to_dbfs,
    ms_to_frames, verify_plan_invariants,
};
use core::f64::consts::PI;

fn make_descriptor(
    clip_id: u64,
    track_id: u64,
    sample_rate_hz: u32,
    channel_count: usize,
    total_frames: usize,
) -> AudioClipDescriptor {
    AudioClipDescriptor {
        clip_id,
        track_id,
        clip_name: format!("clip_{}", clip_id),
        sample_rate_hz,
        channel_count,
        timeline_start_frame: 10_000,
        source_offset_frame: 2_000,
        total_frames,
    }
}

fn fill_sine(
    buf: &mut [f64],
    start: usize,
    end: usize,
    freq_hz: f64,
    amplitude: f64,
    sample_rate_hz: u32,
) {
    let clamped_end = end.min(buf.len());
    for (idx, slot) in buf.iter_mut().enumerate().take(clamped_end).skip(start) {
        let phase = 2.0 * PI * freq_hz * ((idx - start) as f64) / (sample_rate_hz as f64);
        *slot += amplitude * phase.sin();
    }
}

fn assert_chinese_error(err: &StripSilenceError, expected_fragment: &str) {
    let text = format!("{}", err);
    assert!(text.contains(expected_fragment), "实际错误：{}", text);
    assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
}

#[test]
fn config_validation_and_chinese_error_messages() {
    let mut spec = StripSilenceSpec::default();
    assert!(spec.validate(48_000).is_ok());

    if let Err(err) = spec.validate(4_000) {
        assert_chinese_error(&err, "采样率超出允许范围");
    } else {
        assert!(false, "低采样率必须被拒绝");
    }

    spec.gate.open_threshold_dbfs = -40.0;
    spec.gate.close_threshold_dbfs = -30.0;
    if let Err(err) = spec.validate(48_000) {
        assert_chinese_error(&err, "双阈值滞回关系非法");
    } else {
        assert!(false, "关闭阈值高于开启阈值必须报错");
    }

    spec = StripSilenceSpec::default();
    spec.zero_tolerance_linear = 1.5;
    if let Err(err) = spec.validate(48_000) {
        assert_chinese_error(&err, "过零点振幅容差");
    } else {
        assert!(false, "超界过零容差必须报错");
    }

    spec = StripSilenceSpec::default();
    spec.max_fade_coverage_ratio = 0.0;
    if let Err(err) = spec.validate(48_000) {
        assert_chinese_error(&err, "最大淡化占比上限");
    } else {
        assert!(false, "零淡化占比上限必须报错");
    }

    if let Err(err) = MultiChannelAudioBuffer::new(48_000, vec![vec![0.0; 10], vec![0.0; 12]]) {
        assert_chinese_error(&err, "采样帧长度不一致");
    } else {
        assert!(false, "声道长度不一致必须报错");
    }

    if let Err(err) = MultiChannelAudioBuffer::new(48_000, vec![vec![0.0, f64::INFINITY, 0.0]]) {
        assert_chinese_error(&err, "非有限浮点采样值");
    } else {
        assert!(false, "非有限样本必须报错");
    }

    assert!((linear_to_dbfs(dbfs_to_linear(-18.0)) - (-18.0)).abs() < 1.0e-6);
    assert!((frames_to_ms(ms_to_frames(25.0, 48_000), 48_000) - 25.0).abs() < 0.05);
}

#[test]
fn hysteresis_gate_dual_threshold_attack_hold_release() {
    let sr = 10_000_u32;
    let total = 3_000_usize;
    let mut ch = vec![0.0_f64; total];
    fill_sine(&mut ch, 100, 115, 500.0, dbfs_to_linear(-18.0), sr);
    fill_sine(&mut ch, 400, 1000, 500.0, dbfs_to_linear(-18.0), sr);
    fill_sine(&mut ch, 1000, 1600, 500.0, dbfs_to_linear(-30.0), sr);
    fill_sine(&mut ch, 1600, 2600, 500.0, dbfs_to_linear(-55.0), sr);

    let Ok(buffer) = MultiChannelAudioBuffer::new(sr, vec![ch]) else {
        assert!(false, "构造测试音频缓冲失败");
        return;
    };
    let gate_cfg = HysteresisGateConfig {
        open_threshold_dbfs: -24.0,
        close_threshold_dbfs: -38.0,
        detection_mode: EnvelopeDetectionMode::RmsSlidingWindow,
        channel_link: ChannelLinkMode::PrimaryChannelOnly,
        rms_window_ms: 5.0,
        hybrid_peak_weight: 0.5,
        attack_confirm_ms: 4.0,
        hold_ms: 15.0,
        release_confirm_ms: 10.0,
        enable_dc_blocker: false,
        dc_blocker_r: 0.995,
    };
    assert!((gate_cfg.hysteresis_db() - 14.0).abs() < 1.0e-9);

    let Ok(trace) = analyze_gate_envelope(&buffer, &gate_cfg) else {
        assert!(false, "门限包络分析失败");
        return;
    };
    assert_eq!(trace.raw_active_spans.len(), 1);
    let span = &trace.raw_active_spans[0];
    assert!(span.start_frame >= 395 && span.start_frame <= 460);
    assert!(span.end_frame >= 1680 && span.end_frame <= 1850);
    assert!(
        trace
            .transitions
            .iter()
            .any(|t| t.to_state == GateState::AttackConfirming)
    );
    assert!(
        trace
            .transitions
            .iter()
            .any(|t| t.to_state == GateState::HoldPending)
    );
    assert!(
        trace
            .transitions
            .iter()
            .any(|t| t.to_state == GateState::ReleaseConfirming)
    );
}

#[test]
fn min_silence_bridging_and_min_active_glitch_discard() {
    let sr = 10_000_u32;
    let total = 5_000_usize;
    let mut ch = vec![0.0_f64; total];
    fill_sine(&mut ch, 200, 600, 440.0, dbfs_to_linear(-12.0), sr);
    fill_sine(&mut ch, 800, 1200, 440.0, dbfs_to_linear(-12.0), sr);
    fill_sine(&mut ch, 2400, 2500, 440.0, dbfs_to_linear(-12.0), sr);
    fill_sine(&mut ch, 3400, 4000, 440.0, dbfs_to_linear(-22.0), sr);

    let Ok(buffer) = MultiChannelAudioBuffer::new(sr, vec![ch]) else {
        assert!(false, "构造测试缓冲失败");
        return;
    };
    let desc = make_descriptor(101, 1, sr, 1, total);
    let mut spec = StripSilenceSpec::default();
    spec.gate.open_threshold_dbfs = -25.0;
    spec.gate.close_threshold_dbfs = -35.0;
    spec.gate.detection_mode = EnvelopeDetectionMode::PeakInstantaneous;
    spec.gate.attack_confirm_ms = 0.0;
    spec.gate.hold_ms = 5.0;
    spec.gate.release_confirm_ms = 0.0;
    spec.gate.enable_dc_blocker = false;
    spec.min_silence_ms = 50.0;
    spec.min_active_ms = 25.0;
    spec.min_active_scope = MinActiveScope::CoreActiveOnly;
    spec.min_peak_margin_db = 5.0;
    spec.pre_pad_ms = 0.0;
    spec.post_pad_ms = 0.0;
    spec.overlap_policy = PadOverlapPolicy::SplitAtMidpoint;
    spec.zero_crossing_policy = ZeroCrossingPolicy::Disabled;

    let Ok(plan) = build_strip_silence_plan(&desc, &buffer, &spec) else {
        assert!(false, "静音剥离规划构建失败");
        return;
    };
    assert!(verify_plan_invariants(&desc, &spec, &plan).is_ok());
    assert_eq!(plan.retained_segments.len(), 1);
    assert_eq!(plan.bridged_gaps.len(), 1);
    assert_eq!(plan.bridged_gaps[0].reason, BridgeReason::BelowMinSilence);
    assert_eq!(plan.discarded_glitches.len(), 2);
    assert_eq!(
        plan.discarded_glitches[0].reason,
        DiscardReason::BelowMinActiveDuration
    );
    assert_eq!(
        plan.discarded_glitches[1].reason,
        DiscardReason::BelowMinPeakMargin
    );
    assert_eq!(
        plan.audit
            .discard_counts_by_reason
            .get(&DiscardReason::BelowMinActiveDuration),
        Some(&1)
    );
    assert_eq!(
        plan.audit
            .bridge_counts_by_reason
            .get(&BridgeReason::BelowMinSilence),
        Some(&1)
    );
}

#[test]
fn pre_post_pad_and_overlap_resolution_policies() {
    let sr = 10_000_u32;
    let total = 4_000_usize;
    let mut ch = vec![0.0_f64; total];
    fill_sine(&mut ch, 150, 550, 400.0, 0.5, sr);
    fill_sine(&mut ch, 950, 1350, 400.0, 0.5, sr);

    let Ok(buffer) = MultiChannelAudioBuffer::new(sr, vec![ch]) else {
        assert!(false, "构造测试缓冲失败");
        return;
    };
    let desc = make_descriptor(202, 2, sr, 1, total);
    let mut spec = StripSilenceSpec::default();
    spec.gate.open_threshold_dbfs = -24.0;
    spec.gate.close_threshold_dbfs = -34.0;
    spec.gate.detection_mode = EnvelopeDetectionMode::PeakInstantaneous;
    spec.gate.attack_confirm_ms = 0.0;
    spec.gate.hold_ms = 4.0;
    spec.gate.release_confirm_ms = 0.0;
    spec.gate.enable_dc_blocker = false;
    spec.min_silence_ms = 20.0;
    spec.min_active_ms = 10.0;
    spec.boundary_policy = ClipBoundaryPolicy::PreserveSourceBounds;
    spec.pre_pad_ms = 20.0;
    spec.post_pad_ms = 30.0;
    spec.merge_gap_threshold_ms = 5.0;
    spec.crossfade_overlap_ms = 10.0;
    spec.zero_crossing_policy = ZeroCrossingPolicy::Disabled;

    let Ok(plan_merge) = build_strip_silence_plan(&desc, &buffer, &spec) else {
        assert!(false, "合并策略规划失败");
        return;
    };
    assert_eq!(plan_merge.retained_segments.len(), 1);
    assert!(
        plan_merge
            .bridged_gaps
            .iter()
            .any(|g| g.reason == BridgeReason::PadOverlapMerged)
    );

    spec.overlap_policy = PadOverlapPolicy::SplitAtMidpoint;
    let Ok(plan_mid) = build_strip_silence_plan(&desc, &buffer, &spec) else {
        assert!(false, "中点切分策略规划失败");
        return;
    };
    assert_eq!(plan_mid.retained_segments.len(), 2);
    assert_eq!(
        plan_mid.retained_segments[0].local_end_frame,
        plan_mid.retained_segments[1].local_start_frame
    );

    spec.overlap_policy = PadOverlapPolicy::TrimProportionally;
    let Ok(plan_prop) = build_strip_silence_plan(&desc, &buffer, &spec) else {
        assert!(false, "比例裁剪策略规划失败");
        return;
    };
    assert_eq!(plan_prop.retained_segments.len(), 2);
    assert!(
        plan_prop.retained_segments[0].post_pad_applied_frames
            > plan_prop.retained_segments[1].pre_pad_applied_frames
    );

    spec.overlap_policy = PadOverlapPolicy::AllowOverlapForCrossfade;
    let Ok(plan_xfade) = build_strip_silence_plan(&desc, &buffer, &spec) else {
        assert!(false, "交叉淡化重叠策略规划失败");
        return;
    };
    assert_eq!(plan_xfade.retained_segments.len(), 2);
    let overlap = plan_xfade.retained_segments[0].local_end_frame
        - plan_xfade.retained_segments[1].local_start_frame;
    assert!(overlap > 0 && overlap <= ms_to_frames(10.0, sr));
    assert!(verify_plan_invariants(&desc, &spec, &plan_xfade).is_ok());

    spec.boundary_policy = ClipBoundaryPolicy::KeepLeadingSilence;
    let Ok(plan_lead) = build_strip_silence_plan(&desc, &buffer, &spec) else {
        assert!(false, "保留前导静音策略规划失败");
        return;
    };
    assert_eq!(plan_lead.retained_segments[0].local_start_frame, 0);
}

#[test]
fn zero_crossing_alignment_mono_and_multichannel() {
    let sr = 48_000_u32;
    let total = 24_000_usize;
    let mut left = vec![0.0_f64; total];
    let mut right = vec![0.0_f64; total];
    fill_sine(&mut left, 4_000, 14_000, 200.0, 0.7, sr);
    fill_sine(&mut right, 4_000, 14_000, 200.0, -0.7, sr);

    let Ok(buffer) = MultiChannelAudioBuffer::new(sr, vec![left, right]) else {
        assert!(false, "构造立体声测试缓冲失败");
        return;
    };
    let desc = make_descriptor(303, 3, sr, 2, total);
    let mut spec = StripSilenceSpec::default();
    spec.gate.detection_mode = EnvelopeDetectionMode::PeakInstantaneous;
    spec.gate.open_threshold_dbfs = -20.0;
    spec.gate.close_threshold_dbfs = -30.0;
    spec.gate.attack_confirm_ms = 0.0;
    spec.gate.hold_ms = 5.0;
    spec.gate.release_confirm_ms = 0.0;
    spec.gate.enable_dc_blocker = false;
    spec.pre_pad_ms = 1.5;
    spec.post_pad_ms = 1.5;
    spec.zero_crossing_policy = ZeroCrossingPolicy::OutwardExpandOnly;
    spec.multichannel_zc_strategy = MultiChannelZeroCrossStrategy::MinimumCombinedAmplitude;
    spec.zero_crossing_window_ms = 5.0;
    spec.zero_tolerance_linear = 0.02;

    let Ok(plan) = build_strip_silence_plan(&desc, &buffer, &spec) else {
        assert!(false, "过零点对齐规划失败");
        return;
    };
    assert_eq!(plan.retained_segments.len(), 1);
    let seg = &plan.retained_segments[0];
    assert!(seg.zero_cross_start.offset_frames <= 0);
    assert!(seg.zero_cross_end.offset_frames >= 0);
    assert!(matches!(
        seg.zero_cross_start.status,
        ZeroCrossingStatus::AlignedExact | ZeroCrossingStatus::AlignedMinAmplitude
    ));
    assert!(seg.zero_cross_start.boundary_max_abs <= 0.02);
    assert!(verify_plan_invariants(&desc, &spec, &plan).is_ok());

    spec.zero_crossing_policy = ZeroCrossingPolicy::RisingEdgeOnly;
    spec.multichannel_zc_strategy = MultiChannelZeroCrossStrategy::PrimaryChannelZero;
    let Ok(plan_rise) = build_strip_silence_plan(&desc, &buffer, &spec) else {
        assert!(false, "上升沿过零点规划失败");
        return;
    };
    assert_eq!(plan_rise.retained_segments.len(), 1);
    assert!(verify_plan_invariants(&desc, &spec, &plan_rise).is_ok());
}

#[test]
fn auto_fade_curves_placement_and_short_segment_clamping() {
    let shapes = [
        FadeCurveShape::Linear,
        FadeCurveShape::EqualPowerSinCos,
        FadeCurveShape::Logarithmic,
        FadeCurveShape::Exponential,
        FadeCurveShape::SCurveHann,
        FadeCurveShape::QuarterSine,
    ];
    for shape in shapes {
        assert!(evaluate_fade_gain(shape, 0.0).abs() < 1.0e-12);
        assert!((evaluate_fade_gain(shape, 1.0) - 1.0).abs() < 1.0e-12);
        let mut prev = 0.0_f64;
        for step in 1..=20 {
            let g = evaluate_fade_gain(shape, (step as f64) / 20.0);
            assert!(g >= prev - 1.0e-12 && g <= 1.0 + 1.0e-12);
            prev = g;
        }
    }

    let sr = 10_000_u32;
    let total = 2_000_usize;
    let mut ch = vec![0.0_f64; total];
    fill_sine(&mut ch, 500, 700, 500.0, 0.6, sr);
    let Ok(buffer) = MultiChannelAudioBuffer::new(sr, vec![ch]) else {
        assert!(false, "构造短片段缓冲失败");
        return;
    };
    let desc = make_descriptor(404, 4, sr, 1, total);

    let mut spec = StripSilenceSpec::default();
    spec.gate.detection_mode = EnvelopeDetectionMode::PeakInstantaneous;
    spec.gate.open_threshold_dbfs = -20.0;
    spec.gate.close_threshold_dbfs = -30.0;
    spec.gate.attack_confirm_ms = 0.0;
    spec.gate.hold_ms = 3.0;
    spec.gate.release_confirm_ms = 0.0;
    spec.gate.enable_dc_blocker = false;
    spec.min_active_ms = 5.0;
    spec.pre_pad_ms = 5.0;
    spec.post_pad_ms = 5.0;
    spec.zero_crossing_policy = ZeroCrossingPolicy::Disabled;
    spec.fade_in_ms = 40.0;
    spec.fade_out_ms = 40.0;
    spec.short_segment_fade_policy = ShortSegmentFadePolicy::ProportionalScale;
    spec.max_fade_coverage_ratio = 0.8;

    let Ok(plan) = build_strip_silence_plan(&desc, &buffer, &spec) else {
        assert!(false, "短片段淡化规划失败");
        return;
    };
    let seg = &plan.retained_segments[0];
    assert!(seg.fade_in.was_clamped && seg.fade_out.was_clamped);
    assert!(seg.fade_in.applied_frames + seg.fade_out.applied_frames <= seg.duration_frames());
    let Ok(rendered) = apply_segment_fades_to_buffer(&buffer, seg) else {
        assert!(false, "应用淡入淡出缓冲渲染失败");
        return;
    };
    assert!(rendered[0][0].abs() < 1.0e-12);
    assert!(rendered[0][rendered[0].len() - 1].abs() < 1.0e-12);

    spec.fade_placement = FadePlacementMode::InsidePadZoneOnly;
    let Ok(plan_pad) = build_strip_silence_plan(&desc, &buffer, &spec) else {
        assert!(false, "仅缓冲内淡化规划失败");
        return;
    };
    let seg_pad = &plan_pad.retained_segments[0];
    assert!(seg_pad.fade_in.applied_frames <= seg_pad.pre_pad_applied_frames);
    assert!(seg_pad.fade_out.applied_frames <= seg_pad.post_pad_applied_frames);

    spec.fade_placement = FadePlacementMode::InsideSegmentBounds;
    spec.short_segment_fade_policy = ShortSegmentFadePolicy::PrioritizeFadeOut;
    let Ok(plan_prio) = build_strip_silence_plan(&desc, &buffer, &spec) else {
        assert!(false, "淡出优先规划失败");
        return;
    };
    assert!(
        plan_prio.retained_segments[0].fade_out.applied_frames
            >= plan_prio.retained_segments[0].fade_in.applied_frames
    );
}

#[test]
fn dc_blocker_envelope_modes_and_mute_in_place_audit() {
    let sr = 10_000_u32;
    let total = 5_000_usize;
    let mut left = vec![0.35_f64; total];
    let mut right = vec![0.35_f64; total];
    fill_sine(&mut left, 800, 1600, 600.0, 0.5, sr);
    fill_sine(&mut right, 800, 1600, 600.0, 0.4, sr);
    fill_sine(&mut left, 3200, 4000, 600.0, 0.5, sr);
    fill_sine(&mut right, 3200, 4000, 600.0, 0.4, sr);

    let Ok(buffer) = MultiChannelAudioBuffer::new(sr, vec![left, right]) else {
        assert!(false, "构造直流偏置立体声缓冲失败");
        return;
    };
    let desc = make_descriptor(505, 5, sr, 2, total);
    let mut spec = StripSilenceSpec::default();
    spec.gate.open_threshold_dbfs = -20.0;
    spec.gate.close_threshold_dbfs = -28.0;
    spec.gate.detection_mode = EnvelopeDetectionMode::HybridPeakRms;
    spec.gate.channel_link = ChannelLinkMode::MidSideCenterWeighted;
    spec.gate.rms_window_ms = 10.0;
    spec.gate.attack_confirm_ms = 2.0;
    spec.gate.hold_ms = 10.0;
    spec.gate.release_confirm_ms = 10.0;
    spec.gate.enable_dc_blocker = true;
    spec.gate.dc_blocker_r = 0.99;
    spec.min_silence_ms = 40.0;
    spec.min_active_ms = 20.0;
    spec.operation_mode = StripOperationMode::SplitAndMuteSilence;
    spec.pre_pad_ms = 5.0;
    spec.post_pad_ms = 5.0;
    spec.zero_crossing_policy = ZeroCrossingPolicy::Disabled;

    let Ok(plan) = build_strip_silence_plan(&desc, &buffer, &spec) else {
        assert!(false, "静音就地静音模式规划失败");
        return;
    };
    assert!(verify_plan_invariants(&desc, &spec, &plan).is_ok());
    assert_eq!(plan.retained_segments.len(), 2);
    assert_eq!(plan.stripped_silences.len(), 3);
    assert!(plan.stripped_silences.iter().all(|r| r.muted_in_place));
    assert!(!plan.split_markers.is_empty());
    assert_eq!(
        plan.audit.retained_total_frames + plan.audit.stripped_total_frames,
        total
    );
    assert!(plan.audit.silence_reduction_ratio > 0.4);
}
