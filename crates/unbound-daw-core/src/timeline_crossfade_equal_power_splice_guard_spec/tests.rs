use super::*;

fn sample_clip(
    clip_id: &str,
    track_id: &str,
    start: u64,
    end: u64,
    head_handle: u64,
    tail_handle: u64,
) -> TimelineAudioClip {
    TimelineAudioClip {
        clip_id: clip_id.to_string(),
        track_id: track_id.to_string(),
        timeline_start_sample: start,
        timeline_end_sample: end,
        head_handle_samples: head_handle,
        tail_handle_samples: tail_handle,
        start_boundary_amplitude: 0.0,
        end_boundary_amplitude: 0.0,
        tail_preview_samples: vec![0.25, 0.5, 0.25, -0.25, -0.5, -0.25],
        head_preview_samples: vec![0.25, 0.5, 0.25, -0.25, -0.5, -0.25],
    }
}

#[test]
fn equal_power_curve_preserves_unit_power_sum() -> Result<(), String> {
    let curve = CrossfadeCurveKind::EqualPower;
    let checkpoints = [0.0, 0.125, 0.25, 0.5, 0.75, 0.875, 1.0];
    for t in checkpoints {
        let power = curve.power_sum_at(t).map_err(|e| e.to_string())?;
        assert!((power - 1.0).abs() <= equal_power_tolerance());
    }
    let mid = curve.evaluate_gains(0.5).map_err(|e| e.to_string())?;
    assert!((mid.fade_out_gain - mid.fade_in_gain).abs() <= equal_power_tolerance());
    assert!(mid.power_deviation_db().abs() <= 1.0e-5);
    Ok(())
}

#[test]
fn linear_scurve_and_asymmetric_curves_match_expected_shapes() -> Result<(), String> {
    let linear_mid = CrossfadeCurveKind::Linear
        .evaluate_gains(0.5)
        .map_err(|e| e.to_string())?;
    assert!((linear_mid.amplitude_sum() - 1.0).abs() <= equal_power_tolerance());
    assert!((linear_mid.power_sum() - 0.5).abs() <= equal_power_tolerance());

    let scurve_mid = CrossfadeCurveKind::SCurve
        .evaluate_gains(0.5)
        .map_err(|e| e.to_string())?;
    assert!((scurve_mid.fade_out_gain - 0.5).abs() <= equal_power_tolerance());
    assert!((scurve_mid.fade_in_gain - 0.5).abs() <= equal_power_tolerance());
    let scurve_quarter = CrossfadeCurveKind::SCurve
        .evaluate_gains(0.25)
        .map_err(|e| e.to_string())?;
    assert!(scurve_quarter.fade_in_gain < 0.25);

    let asym = CrossfadeCurveKind::LogExpAsymmetric {
        out_exponent: 2.0,
        in_exponent: 0.5,
    };
    let asym_mid = asym.evaluate_gains(0.5).map_err(|e| e.to_string())?;
    assert!((asym_mid.fade_out_gain - 0.25).abs() <= equal_power_tolerance());
    assert!((asym_mid.fade_in_gain - 0.5_f64.sqrt()).abs() <= equal_power_tolerance());
    assert_eq!(asym.label_zh(), "对数指数不对称");
    Ok(())
}

#[test]
fn invalid_curve_and_progress_return_chinese_errors() {
    let bad_curve = CrossfadeCurveKind::LogExpAsymmetric {
        out_exponent: 0.1,
        in_exponent: 1.0,
    };
    match bad_curve.validate() {
        Err(err) => {
            let msg = err.to_string();
            assert!(msg.contains("交叉淡化曲线参数无效"));
            assert!(msg.contains("淡出指数"));
        }
        Ok(()) => assert!(false),
    }

    match CrossfadeCurveKind::EqualPower.evaluate_gains(1.5) {
        Err(err) => {
            let msg = err.to_string();
            assert!(msg.contains("归一化进度值"));
        }
        Ok(_) => assert!(false),
    }
}

#[test]
fn alignment_rules_split_symmetric_pre_post_and_weighted() -> Result<(), String> {
    assert_eq!(
        CrossfadeAlignment::Symmetric
            .split_lengths(101)
            .map_err(|e| e.to_string())?,
        (50, 51)
    );
    assert_eq!(
        CrossfadeAlignment::PreSplice
            .split_lengths(240)
            .map_err(|e| e.to_string())?,
        (240, 0)
    );
    assert_eq!(
        CrossfadeAlignment::PostSplice
            .split_lengths(240)
            .map_err(|e| e.to_string())?,
        (0, 240)
    );
    assert_eq!(
        CrossfadeAlignment::Weighted { pre_ratio: 0.25 }
            .split_lengths(400)
            .map_err(|e| e.to_string())?,
        (100, 300)
    );
    assert!(
        CrossfadeAlignment::Weighted { pre_ratio: -0.1 }
            .validate()
            .is_err()
    );
    Ok(())
}

#[test]
fn handle_shortage_auto_shrink_scales_proportionally() -> Result<(), String> {
    let outgoing = sample_clip("clip_a", "track_1", 0, 10_000, 500, 400);
    let incoming = sample_clip("clip_b", "track_1", 10_000, 20_000, 100, 500);
    let request = SpliceCrossfadeRequest {
        splice_id: "sp_shrink".to_string(),
        track_id: "track_1".to_string(),
        outgoing_clip_id: "clip_a".to_string(),
        incoming_clip_id: "clip_b".to_string(),
        requested_length_samples: 800,
        curve: CrossfadeCurveKind::EqualPower,
        alignment: CrossfadeAlignment::Symmetric,
    };
    let config = SpliceGuardConfig::default_spec();
    let span = resolve_single_splice(&request, &outgoing, &incoming, &config)
        .map_err(|e| e.to_string())?;

    assert_eq!(span.pre_samples, 100);
    assert_eq!(span.post_samples, 100);
    assert_eq!(span.start_sample, 9_900);
    assert_eq!(span.end_sample, 10_100);
    assert_eq!(
        span.handle_outcome,
        HandleAdjustmentOutcome::ShrunkToMargin {
            requested_samples: 800,
            resolved_samples: 200,
            limiting_side: MarginLimitingSide::IncomingHeadHandle,
        }
    );
    assert!(
        span.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::HandleMarginAdjusted)
    );
    Ok(())
}

#[test]
fn handle_shortage_asymmetric_shift_preserves_total_length() -> Result<(), String> {
    let outgoing = sample_clip("clip_a", "track_1", 0, 10_000, 500, 900);
    let incoming = sample_clip("clip_b", "track_1", 10_000, 20_000, 100, 500);
    let request = SpliceCrossfadeRequest {
        splice_id: "sp_shift".to_string(),
        track_id: "track_1".to_string(),
        outgoing_clip_id: "clip_a".to_string(),
        incoming_clip_id: "clip_b".to_string(),
        requested_length_samples: 800,
        curve: CrossfadeCurveKind::EqualPower,
        alignment: CrossfadeAlignment::Symmetric,
    };
    let mut config = SpliceGuardConfig::default_spec();
    config.handle_policy = HandleShortagePolicy::AsymmetricShift;
    let span = resolve_single_splice(&request, &outgoing, &incoming, &config)
        .map_err(|e| e.to_string())?;

    assert_eq!(span.pre_samples, 100);
    assert_eq!(span.post_samples, 700);
    assert_eq!(span.total_samples(), 800);
    assert_eq!(
        span.handle_outcome,
        HandleAdjustmentOutcome::ShiftedToPreserveLength {
            pre_samples: 100,
            post_samples: 700,
        }
    );
    Ok(())
}

#[test]
fn handle_shortage_truncate_triggers_declick_and_strict_reject_errors() -> Result<(), String> {
    let outgoing = sample_clip("clip_a", "track_1", 0, 10_000, 500, 300);
    let incoming = sample_clip("clip_b", "track_1", 10_000, 20_000, 80, 500);
    let request = SpliceCrossfadeRequest {
        splice_id: "sp_trunc".to_string(),
        track_id: "track_1".to_string(),
        outgoing_clip_id: "clip_a".to_string(),
        incoming_clip_id: "clip_b".to_string(),
        requested_length_samples: 800,
        curve: CrossfadeCurveKind::EqualPower,
        alignment: CrossfadeAlignment::Symmetric,
    };

    let mut trunc_cfg = SpliceGuardConfig::default_spec();
    trunc_cfg.handle_policy = HandleShortagePolicy::TruncateToAvailable;
    let span = resolve_single_splice(&request, &outgoing, &incoming, &trunc_cfg)
        .map_err(|e| e.to_string())?;
    assert_eq!(span.pre_samples, 80);
    assert_eq!(span.post_samples, 300);
    assert!(span.declick.applied);
    assert!(
        span.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::HandleMarginTruncated)
    );
    assert!(
        span.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::DeclickMicroFadeInjected)
    );

    let mut strict_cfg = SpliceGuardConfig::default_spec();
    strict_cfg.handle_policy = HandleShortagePolicy::StrictReject;
    match resolve_single_splice(&request, &outgoing, &incoming, &strict_cfg) {
        Err(err) => assert!(err.to_string().contains("源素材句柄余量不足")),
        Ok(_) => assert!(false),
    }
    Ok(())
}

#[test]
fn butt_splice_auto_declick_protects_boundary_jump() -> Result<(), String> {
    let mut outgoing = sample_clip("clip_a", "track_1", 0, 4_800, 0, 0);
    let mut incoming = sample_clip("clip_b", "track_1", 4_800, 9_600, 0, 0);
    outgoing.end_boundary_amplitude = 0.42;
    incoming.start_boundary_amplitude = -0.31;

    let request = SpliceCrossfadeRequest {
        splice_id: "sp_butt".to_string(),
        track_id: "track_1".to_string(),
        outgoing_clip_id: "clip_a".to_string(),
        incoming_clip_id: "clip_b".to_string(),
        requested_length_samples: 0,
        curve: CrossfadeCurveKind::Linear,
        alignment: CrossfadeAlignment::Symmetric,
    };
    let config = SpliceGuardConfig::default_spec();
    let span = resolve_single_splice(&request, &outgoing, &incoming, &config)
        .map_err(|e| e.to_string())?;

    assert_eq!(
        span.handle_outcome,
        HandleAdjustmentOutcome::ButtSpliceProtected
    );
    assert!(span.declick.applied);
    assert_eq!(span.declick.fade_out_micro_samples, 120);
    assert_eq!(span.declick.fade_in_micro_samples, 120);
    assert!((span.declick.detected_boundary_jump - 0.73).abs() <= 1.0e-6);
    Ok(())
}

#[test]
fn phase_correlation_detects_in_phase_severe_anti_phase_and_silence() -> Result<(), String> {
    let cfg = PhaseCheckConfig::default_spec();
    let wave = [0.2, 0.6, 0.8, 0.4, -0.3, -0.7, -0.5, -0.1];
    let inverted: Vec<f64> = wave.iter().map(|v| -*v).collect();
    let silent = [0.0; 8];

    let in_phase = compute_phase_correlation(&wave, &wave, &cfg).map_err(|e| e.to_string())?;
    assert_eq!(in_phase.severity, PhaseSeverity::InPhase);
    assert!((in_phase.correlation - 1.0).abs() <= 1.0e-6);

    let anti_phase =
        compute_phase_correlation(&wave, &inverted, &cfg).map_err(|e| e.to_string())?;
    assert_eq!(anti_phase.severity, PhaseSeverity::SevereAntiPhase);
    assert!((anti_phase.correlation + 1.0).abs() <= 1.0e-6);
    assert!(anti_phase.recommended_action_zh.contains("严重反相抵消"));

    let silence_rep = compute_phase_correlation(&wave, &silent, &cfg).map_err(|e| e.to_string())?;
    assert_eq!(silence_rep.severity, PhaseSeverity::InsufficientSignal);
    Ok(())
}

#[test]
fn render_crossfade_window_mixes_and_validates_length() -> Result<(), String> {
    let outgoing = sample_clip("clip_a", "track_1", 0, 5_000, 100, 100);
    let incoming = sample_clip("clip_b", "track_1", 5_000, 10_000, 100, 100);
    let request = SpliceCrossfadeRequest {
        splice_id: "sp_mix".to_string(),
        track_id: "track_1".to_string(),
        outgoing_clip_id: "clip_a".to_string(),
        incoming_clip_id: "clip_b".to_string(),
        requested_length_samples: 5,
        curve: CrossfadeCurveKind::Linear,
        alignment: CrossfadeAlignment::Symmetric,
    };
    let config = SpliceGuardConfig::default_spec();
    let span = resolve_single_splice(&request, &outgoing, &incoming, &config)
        .map_err(|e| e.to_string())?;

    let rendered = span
        .render_crossfade_window(&[1.0, 1.0, 1.0, 1.0, 1.0], &[0.0, 0.0, 0.0, 0.0, 0.0])
        .map_err(|e| e.to_string())?;
    assert_eq!(rendered.len(), 5);
    assert!((rendered[0] - 1.0).abs() <= 1.0e-6);
    assert!((rendered[2] - 0.5).abs() <= 1.0e-6);
    assert!(rendered[4].abs() <= 1.0e-6);

    assert!(
        span.render_crossfade_window(&[1.0, 1.0], &[0.0, 0.0])
            .is_err()
    );
    Ok(())
}

#[test]
fn batch_audit_detects_crossfade_overlap_and_anti_phase_conflicts() -> Result<(), String> {
    let clip_1 = sample_clip("c1", "vocal", 0, 1_000, 500, 500);
    let mut clip_2 = sample_clip("c2", "vocal", 1_000, 1_500, 500, 500);
    clip_2.head_preview_samples = vec![-0.25, -0.5, -0.25, 0.25, 0.5, 0.25];
    let clip_3 = sample_clip("c3", "vocal", 1_500, 3_000, 500, 500);

    let req_1 = SpliceCrossfadeRequest {
        splice_id: "sp_1".to_string(),
        track_id: "vocal".to_string(),
        outgoing_clip_id: "c1".to_string(),
        incoming_clip_id: "c2".to_string(),
        requested_length_samples: 600,
        curve: CrossfadeCurveKind::EqualPower,
        alignment: CrossfadeAlignment::Symmetric,
    };
    let req_2 = SpliceCrossfadeRequest {
        splice_id: "sp_2".to_string(),
        track_id: "vocal".to_string(),
        outgoing_clip_id: "c2".to_string(),
        incoming_clip_id: "c3".to_string(),
        requested_length_samples: 600,
        curve: CrossfadeCurveKind::SCurve,
        alignment: CrossfadeAlignment::Symmetric,
    };

    let config = SpliceGuardConfig::default_spec();
    let report = audit_batch_splices(&[clip_1, clip_2, clip_3], &[req_1, req_2], &config)
        .map_err(|e| e.to_string())?;

    assert!(!report.render_safe);
    assert_eq!(report.overlap_conflicts.len(), 1);
    assert_eq!(report.overlap_conflicts[0].overlap_samples, 100);
    assert!(
        report.overlap_conflicts[0]
            .message_zh
            .contains("交叉淡化区间重叠")
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::PhaseCancellationCritical)
    );
    assert!(report.summary_zh.contains("存在阻塞风险"));

    let summary = report
        .track_summaries
        .get("vocal")
        .ok_or_else(|| "缺少轨道汇总".to_string())?;
    assert_eq!(summary.total_splices, 2);
    assert_eq!(summary.overlap_conflict_count, 1);
    assert_eq!(summary.anti_phase_warning_count, 1);
    Ok(())
}

#[test]
fn batch_audit_passes_clean_multi_track_session() -> Result<(), String> {
    let v1 = sample_clip("v1", "track_a", 0, 10_000, 1_000, 1_000);
    let v2 = sample_clip("v2", "track_a", 10_000, 20_000, 1_000, 1_000);
    let d1 = sample_clip("d1", "track_b", 0, 10_000, 1_000, 1_000);
    let d2 = sample_clip("d2", "track_b", 10_000, 20_000, 1_000, 1_000);

    let r1 = SpliceCrossfadeRequest {
        splice_id: "sp_a".to_string(),
        track_id: "track_a".to_string(),
        outgoing_clip_id: "v1".to_string(),
        incoming_clip_id: "v2".to_string(),
        requested_length_samples: 480,
        curve: CrossfadeCurveKind::EqualPower,
        alignment: CrossfadeAlignment::Symmetric,
    };
    let r2 = SpliceCrossfadeRequest {
        splice_id: "sp_b".to_string(),
        track_id: "track_b".to_string(),
        outgoing_clip_id: "d1".to_string(),
        incoming_clip_id: "d2".to_string(),
        requested_length_samples: 480,
        curve: CrossfadeCurveKind::Linear,
        alignment: CrossfadeAlignment::PostSplice,
    };

    let report = audit_batch_splices(
        &[v1, v2, d1, d2],
        &[r1, r2],
        &SpliceGuardConfig::default_spec(),
    )
    .map_err(|e| e.to_string())?;

    assert!(report.render_safe);
    assert!(report.overlap_conflicts.is_empty());
    assert_eq!(report.affected_tracks.len(), 2);
    assert_eq!(report.curve_distribution.get("正余弦等功率"), Some(&1));
    assert_eq!(report.curve_distribution.get("线性等增益"), Some(&1));
    assert!(report.summary_zh.contains("渲染安全状态：通过"));
    Ok(())
}

#[test]
fn non_adjacent_or_mismatched_track_clips_are_rejected() {
    let c1 = sample_clip("c1", "track_1", 0, 1_000, 200, 200);
    let c2 = sample_clip("c2", "track_1", 1_200, 2_000, 200, 200);
    let c3 = sample_clip("c3", "track_2", 1_000, 2_000, 200, 200);
    let cfg = SpliceGuardConfig::default_spec();

    let gap_req = SpliceCrossfadeRequest {
        splice_id: "sp_gap".to_string(),
        track_id: "track_1".to_string(),
        outgoing_clip_id: "c1".to_string(),
        incoming_clip_id: "c2".to_string(),
        requested_length_samples: 100,
        curve: CrossfadeCurveKind::EqualPower,
        alignment: CrossfadeAlignment::Symmetric,
    };
    match resolve_single_splice(&gap_req, &c1, &c2, &cfg) {
        Err(err) => assert!(err.to_string().contains("未首尾相邻")),
        Ok(_) => assert!(false),
    }

    let mismatch_req = SpliceCrossfadeRequest {
        splice_id: "sp_trk".to_string(),
        track_id: "track_1".to_string(),
        outgoing_clip_id: "c1".to_string(),
        incoming_clip_id: "c3".to_string(),
        requested_length_samples: 100,
        curve: CrossfadeCurveKind::EqualPower,
        alignment: CrossfadeAlignment::Symmetric,
    };
    match resolve_single_splice(&mismatch_req, &c1, &c3, &cfg) {
        Err(err) => assert!(err.to_string().contains("轨道不一致")),
        Ok(_) => assert!(false),
    }
}
