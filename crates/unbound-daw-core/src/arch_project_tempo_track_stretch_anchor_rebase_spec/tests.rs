use super::*;

fn build_standard_clip(
    clip_id: u64,
    timebase_mode: ClipTimebaseMode,
    algorithm: StretchAlgorithmProfile,
    tempo: &TempoTrack,
    sample_rate_hz: u32,
    policies: &[AnchorPinPolicy],
    ticks: &[u64],
    confidences: &[u16],
) -> Result<AudioClipStretchMap, AnchorRebaseError> {
    let mut anchors = Vec::with_capacity(ticks.len());
    for idx in 0..ticks.len() {
        let src_sample = (idx as u64) * (sample_rate_hz as u64 / 2);
        let anchor = StretchAnchor::new(
            (idx as u64) + 1,
            src_sample,
            ticks[idx],
            tempo,
            sample_rate_hz,
            policies[idx],
            false,
            confidences[idx],
            format!("瞬态点{}", idx + 1),
        )?;
        anchors.push(anchor);
    }
    let start_tick = ticks[0];
    let end_tick = ticks[ticks.len() - 1];
    Ok(AudioClipStretchMap {
        clip_id,
        track_id: 10,
        clip_name: format!("主鼓轨片段_{clip_id}"),
        timebase_mode,
        algorithm,
        source_total_samples: (ticks.len() as u64) * (sample_rate_hz as u64),
        clip_start_tick: start_tick,
        clip_end_tick: end_tick,
        clip_start_sec: tempo.tick_to_seconds(start_tick),
        clip_end_sec: tempo.tick_to_seconds(end_tick),
        anchors,
    })
}

#[test]
fn test_tempo_curve_integration_and_inversion_roundtrip() -> Result<(), AnchorRebaseError> {
    let ppq = standard_ppq();
    let track = TempoTrack::new(
        ppq,
        vec![
            TempoNode::new(0, 120.0, TempoCurveKind::Step)?,
            TempoNode::new(4 * ppq, 120.0, TempoCurveKind::LinearRamp)?,
            TempoNode::new(8 * ppq, 160.0, TempoCurveKind::ExponentialRamp)?,
            TempoNode::new(12 * ppq, 100.0, TempoCurveKind::SCurveSmooth)?,
            TempoNode::new(16 * ppq, 140.0, TempoCurveKind::Step)?,
        ],
    )?;

    let sec_at_4 = track.tick_to_seconds(4 * ppq);
    assert!((sec_at_4 - 2.0).abs() < 1e-9);

    let probe_ticks = [
        0,
        2 * ppq,
        4 * ppq,
        5 * ppq + 240,
        8 * ppq,
        10 * ppq + 480,
        12 * ppq,
        14 * ppq + 120,
        16 * ppq,
        20 * ppq,
    ];
    for &tk in &probe_ticks {
        let sec = track.tick_to_seconds(tk);
        let back_tk = track.seconds_to_tick(sec)?;
        let diff = tk.abs_diff(back_tk);
        assert!(diff <= 1);
    }

    let mid_linear = track.bpm_at_tick(6 * ppq);
    assert!((mid_linear - 140.0).abs() < 1e-6);
    assert_eq!(TempoCurveKind::LinearRamp.label_zh(), "线性渐变");
    assert_eq!(TempoCurveKind::SCurveSmooth.label_zh(), "S型平滑渐变");
    Ok(())
}

#[test]
fn test_beat_locked_vs_time_locked_vs_source_ratio_rebase() -> Result<(), AnchorRebaseError> {
    let ppq = standard_ppq();
    let sr = 48_000;
    let old_tempo = TempoTrack::constant(120.0)?;
    let new_tempo = TempoTrack::constant(60.0)?;

    let clip = build_standard_clip(
        101,
        ClipTimebaseMode::MusicalBeats,
        StretchAlgorithmProfile::ElastiquePro,
        &old_tempo,
        sr,
        &[
            AnchorPinPolicy::BeatLocked,
            AnchorPinPolicy::TimeLocked,
            AnchorPinPolicy::SourceRatioLocked,
            AnchorPinPolicy::BeatLocked,
        ],
        &[0, ppq, 2 * ppq, 4 * ppq],
        &[9000, 8500, 8000, 9500],
    )?;

    let mut ws = ProjectTempoAnchorWorkspace::new(sr, old_tempo, RebasePolicy::studio_default())?;
    ws.register_clip(clip)?;
    let plan = ws.commit_tempo_rebase(new_tempo, 0, "全局减速至 60 BPM")?;
    let report = match plan.clip_reports.get(&101) {
        Some(r) => r,
        None => return Err(AnchorRebaseError::ClipNotFound { clip_id: 101 }),
    };

    assert!(report.affected_by_tempo_change);
    let anchors = &report.rebased_clip.anchors;
    assert_eq!(anchors[0].musical_tick, 0);
    assert!((anchors[0].timeline_sec - 0.0).abs() < 1e-9);

    assert!((anchors[1].timeline_sec - 0.5).abs() < 1e-9);
    assert_eq!(anchors[1].musical_tick, ppq / 2);

    assert!((anchors[2].timeline_sec - (4.0 * (2.0 / 3.0))).abs() < 1e-6);

    assert_eq!(anchors[3].musical_tick, 4 * ppq);
    assert!((anchors[3].timeline_sec - 4.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_transient_magnet_snap_and_lock_protection() -> Result<(), AnchorRebaseError> {
    let ppq = standard_ppq();
    let sr = 48_000;
    let old_tempo = TempoTrack::constant(120.0)?;
    let new_tempo = TempoTrack::constant(130.0)?;

    let mut clip = build_standard_clip(
        202,
        ClipTimebaseMode::MusicalBeats,
        StretchAlgorithmProfile::PercussiveSlice,
        &old_tempo,
        sr,
        &[
            AnchorPinPolicy::BeatLocked,
            AnchorPinPolicy::TransientMagnetSnap,
            AnchorPinPolicy::TransientMagnetSnap,
            AnchorPinPolicy::BeatLocked,
        ],
        &[0, ppq + 25, 2 * ppq - 30, 4 * ppq],
        &[9500, 9200, 9100, 9500],
    )?;
    clip.anchors[2].locked = true;

    let mut policy = RebasePolicy::studio_default();
    policy.grid_quantize = GridQuantizeSpec::sixteenth_note_snap(50, 10_000)?;
    let mut ws = ProjectTempoAnchorWorkspace::new(sr, old_tempo, policy)?;
    ws.register_clip(clip)?;

    let plan = ws.preview_tempo_rebase(&new_tempo)?;
    assert_eq!(plan.total_anchors_snapped, 1);
    let report = match plan.clip_reports.get(&202) {
        Some(r) => r,
        None => return Err(AnchorRebaseError::ClipNotFound { clip_id: 202 }),
    };
    assert_eq!(report.rebased_clip.anchors[1].musical_tick, ppq);
    assert_eq!(report.rebased_clip.anchors[2].musical_tick, 2 * ppq - 30);
    Ok(())
}

#[test]
fn test_ratio_clamp_modes_strict_vs_clamp_vs_flag() -> Result<(), AnchorRebaseError> {
    let ppq = standard_ppq();
    let sr = 48_000;
    let old_tempo = TempoTrack::constant(120.0)?;
    let extreme_slow = TempoTrack::constant(24.0)?;

    let clip = build_standard_clip(
        303,
        ClipTimebaseMode::MusicalBeats,
        StretchAlgorithmProfile::PercussiveSlice,
        &old_tempo,
        sr,
        &[AnchorPinPolicy::BeatLocked, AnchorPinPolicy::BeatLocked],
        &[0, ppq],
        &[9000, 9000],
    )?;

    let mut ws_strict =
        ProjectTempoAnchorWorkspace::new(sr, old_tempo.clone(), RebasePolicy::strict_mastering())?;
    ws_strict.register_clip(clip.clone())?;
    let strict_res = ws_strict.preview_tempo_rebase(&extreme_slow);
    assert!(matches!(
        strict_res,
        Err(AnchorRebaseError::StretchRatioOutOfBounds { clip_id: 303, .. })
    ));

    let mut clamp_policy = RebasePolicy::studio_default();
    clamp_policy.ratio_clamp_mode = RatioClampMode::ClampAndWarn;
    let mut ws_clamp = ProjectTempoAnchorWorkspace::new(sr, old_tempo.clone(), clamp_policy)?;
    ws_clamp.register_clip(clip.clone())?;
    let clamp_plan = ws_clamp.preview_tempo_rebase(&extreme_slow)?;
    assert_eq!(clamp_plan.total_anchors_clamped, 1);
    assert_eq!(
        clamp_plan
            .warning_counts
            .get(&RebaseWarningKind::StretchRatioClampedToLimit)
            .copied(),
        Some(1)
    );
    let clamp_rep = match clamp_plan.clip_reports.get(&303) {
        Some(r) => r,
        None => return Err(AnchorRebaseError::ClipNotFound { clip_id: 303 }),
    };
    assert!((clamp_rep.max_stretch_ratio - 2.5).abs() < 1e-6);

    let mut ws_flag =
        ProjectTempoAnchorWorkspace::new(sr, old_tempo, RebasePolicy::studio_default())?;
    ws_flag.register_clip(clip)?;
    let flag_plan = ws_flag.preview_tempo_rebase(&extreme_slow)?;
    assert_eq!(flag_plan.total_anchors_clamped, 0);
    assert_eq!(
        flag_plan
            .warning_counts
            .get(&RebaseWarningKind::StretchRatioExceedsHardLimit)
            .copied(),
        Some(1)
    );
    Ok(())
}

#[test]
fn test_anchor_collapse_strategies_reject_gap_and_merge() -> Result<(), AnchorRebaseError> {
    let ppq = standard_ppq();
    let sr = 48_000;
    let old_tempo = TempoTrack::constant(120.0)?;
    let fast_tempo = TempoTrack::constant(300.0)?;

    let clip = build_standard_clip(
        404,
        ClipTimebaseMode::MusicalBeats,
        StretchAlgorithmProfile::TapeVarispeed,
        &old_tempo,
        sr,
        &[
            AnchorPinPolicy::TimeLocked,
            AnchorPinPolicy::BeatLocked,
            AnchorPinPolicy::BeatLocked,
        ],
        &[0, ppq, 4 * ppq],
        &[9500, 4000, 9200],
    )?;

    let mut clip_inverted = clip.clone();
    clip_inverted.anchors[0].timeline_sec = 0.25;
    clip_inverted.anchors[0].musical_tick = ppq / 2;
    clip_inverted.anchors[0].timeline_sample = 12_000;

    let mut p_reject = RebasePolicy::studio_default();
    p_reject.collapse_strategy = AnchorCollapseStrategy::StrictReject;
    let mut ws_reject = ProjectTempoAnchorWorkspace::new(sr, old_tempo.clone(), p_reject)?;
    ws_reject.register_clip(clip_inverted.clone())?;
    assert!(matches!(
        ws_reject.preview_tempo_rebase(&fast_tempo),
        Err(AnchorRebaseError::AnchorCollapseViolation { clip_id: 404, .. })
    ));

    let mut p_gap = RebasePolicy::studio_default();
    p_gap.collapse_strategy = AnchorCollapseStrategy::EnforceMinGap;
    p_gap.min_anchor_gap_samples = 240;
    let mut ws_gap = ProjectTempoAnchorWorkspace::new(sr, old_tempo.clone(), p_gap)?;
    ws_gap.register_clip(clip_inverted.clone())?;
    let gap_plan = ws_gap.preview_tempo_rebase(&fast_tempo)?;
    let gap_rep = match gap_plan.clip_reports.get(&404) {
        Some(r) => r,
        None => return Err(AnchorRebaseError::ClipNotFound { clip_id: 404 }),
    };
    assert_eq!(gap_rep.rebased_clip.anchors.len(), 3);
    assert!(
        gap_rep.rebased_clip.anchors[1].timeline_sec > gap_rep.rebased_clip.anchors[0].timeline_sec
    );

    let mut p_merge = RebasePolicy::studio_default();
    p_merge.collapse_strategy = AnchorCollapseStrategy::MergeLowerConfidence;
    let mut ws_merge = ProjectTempoAnchorWorkspace::new(sr, old_tempo, p_merge)?;
    ws_merge.register_clip(clip_inverted)?;
    let merge_plan = ws_merge.preview_tempo_rebase(&fast_tempo)?;
    assert_eq!(merge_plan.total_anchors_merged, 1);
    let merge_rep = match merge_plan.clip_reports.get(&404) {
        Some(r) => r,
        None => return Err(AnchorRebaseError::ClipNotFound { clip_id: 404 }),
    };
    assert_eq!(merge_rep.rebased_clip.anchors.len(), 2);
    assert_eq!(merge_rep.rebased_clip.anchors[0].anchor_id, 1);
    assert_eq!(merge_rep.rebased_clip.anchors[1].anchor_id, 3);
    Ok(())
}

#[test]
fn test_linear_and_hybrid_clip_timebase_modes() -> Result<(), AnchorRebaseError> {
    let ppq = standard_ppq();
    let sr = 48_000;
    let old_tempo = TempoTrack::constant(120.0)?;
    let new_tempo = TempoTrack::constant(180.0)?;

    let linear_clip = build_standard_clip(
        501,
        ClipTimebaseMode::LinearTime,
        StretchAlgorithmProfile::ElastiquePro,
        &old_tempo,
        sr,
        &[AnchorPinPolicy::BeatLocked, AnchorPinPolicy::BeatLocked],
        &[0, 2 * ppq],
        &[9000, 9000],
    )?;

    let hybrid_clip = build_standard_clip(
        502,
        ClipTimebaseMode::HybridBoundaryLocked,
        StretchAlgorithmProfile::ElastiquePro,
        &old_tempo,
        sr,
        &[
            AnchorPinPolicy::TimeLocked,
            AnchorPinPolicy::BeatLocked,
            AnchorPinPolicy::TimeLocked,
        ],
        &[0, ppq, 2 * ppq],
        &[9000, 9000, 9000],
    )?;

    let mut ws = ProjectTempoAnchorWorkspace::new(sr, old_tempo, RebasePolicy::studio_default())?;
    ws.register_clip(linear_clip)?;
    ws.register_clip(hybrid_clip)?;
    let plan = ws.preview_tempo_rebase(&new_tempo)?;

    let lin_rep = match plan.clip_reports.get(&501) {
        Some(r) => r,
        None => return Err(AnchorRebaseError::ClipNotFound { clip_id: 501 }),
    };
    assert!((lin_rep.new_clip_end_sec - 1.0).abs() < 1e-9);
    assert_eq!(lin_rep.rebased_clip.anchors[1].musical_tick, 3 * ppq);

    let hyb_rep = match plan.clip_reports.get(&502) {
        Some(r) => r,
        None => return Err(AnchorRebaseError::ClipNotFound { clip_id: 502 }),
    };
    assert!((hyb_rep.new_clip_end_sec - 1.0).abs() < 1e-9);
    assert!((hyb_rep.rebased_clip.anchors[1].timeline_sec - (1.0 / 3.0)).abs() < 1e-6);
    Ok(())
}

#[test]
fn test_workspace_commit_optimistic_lock_undo_redo_and_fingerprint() -> Result<(), AnchorRebaseError>
{
    let ppq = standard_ppq();
    let sr = 48_000;
    let t0 = TempoTrack::constant(120.0)?;
    let t1 = t0.upsert_node(TempoNode::new(4 * ppq, 144.0, TempoCurveKind::LinearRamp)?)?;
    let t2 = t1.scale_all_bpm(0.9)?;

    let clip = build_standard_clip(
        601,
        ClipTimebaseMode::MusicalBeats,
        StretchAlgorithmProfile::ElastiqueEfficient,
        &t0,
        sr,
        &[
            AnchorPinPolicy::BeatLocked,
            AnchorPinPolicy::BeatLocked,
            AnchorPinPolicy::BeatLocked,
        ],
        &[0, 4 * ppq, 8 * ppq],
        &[8000, 8500, 9000],
    )?;

    let mut ws = ProjectTempoAnchorWorkspace::new(sr, t0, RebasePolicy::studio_default())?;
    ws.register_clip(clip)?;
    let fp0 = ws.compute_fingerprint();

    let conflict = ws.commit_tempo_rebase(t1.clone(), 99, "错误基线提交");
    assert!(matches!(
        conflict,
        Err(AnchorRebaseError::RevisionConflict {
            base_revision: 99,
            current_revision: 0
        })
    ));

    let plan1 = ws.commit_tempo_rebase(t1, 0, "第 2 小节提速至 144 BPM")?;
    let fp1 = ws.compute_fingerprint();
    assert_ne!(fp0, fp1);
    assert_eq!(ws.revision(), 1);
    assert!(plan1.render_summary_zh().contains("变速轨重定位计划"));

    ws.commit_tempo_rebase(t2, 1, "全局按 0.9 比例缩放")?;
    let fp2 = ws.compute_fingerprint();
    assert_ne!(fp1, fp2);
    assert_eq!(ws.revision(), 2);
    assert_eq!(ws.audit_log().len(), 2);

    assert_eq!(ws.undo()?, 1);
    assert_eq!(ws.compute_fingerprint(), fp1);
    assert_eq!(ws.undo()?, 0);
    assert_eq!(ws.compute_fingerprint(), fp0);
    assert!(matches!(ws.undo(), Err(AnchorRebaseError::UndoStackEmpty)));

    assert_eq!(ws.redo()?, 1);
    assert_eq!(ws.compute_fingerprint(), fp1);
    assert_eq!(ws.redo()?, 2);
    assert_eq!(ws.compute_fingerprint(), fp2);
    assert!(matches!(ws.redo(), Err(AnchorRebaseError::RedoStackEmpty)));
    Ok(())
}

#[test]
fn test_incremental_diff_and_zh_error_messages() -> Result<(), AnchorRebaseError> {
    let ppq = standard_ppq();
    let sr = 48_000;
    let base = TempoTrack::constant(120.0)?;
    let edited = base.upsert_node(TempoNode::new(8 * ppq, 150.0, TempoCurveKind::Step)?)?;

    let early_clip = build_standard_clip(
        701,
        ClipTimebaseMode::MusicalBeats,
        StretchAlgorithmProfile::ElastiquePro,
        &base,
        sr,
        &[AnchorPinPolicy::BeatLocked, AnchorPinPolicy::BeatLocked],
        &[0, 4 * ppq],
        &[9000, 9000],
    )?;
    let late_clip = build_standard_clip(
        702,
        ClipTimebaseMode::MusicalBeats,
        StretchAlgorithmProfile::ElastiquePro,
        &base,
        sr,
        &[AnchorPinPolicy::BeatLocked, AnchorPinPolicy::BeatLocked],
        &[8 * ppq, 12 * ppq],
        &[9000, 9000],
    )?;

    let mut ws =
        ProjectTempoAnchorWorkspace::new(sr, base.clone(), RebasePolicy::studio_default())?;
    ws.register_clip(early_clip)?;
    ws.register_clip(late_clip)?;

    let plan = ws.preview_tempo_rebase(&edited)?;
    assert!(plan.change_span.has_changes());
    assert_eq!(plan.change_span.first_changed_tick, Some(8 * ppq));
    assert!(!plan.clip_reports[&701].affected_by_tempo_change);
    assert!(plan.clip_reports[&702].affected_by_tempo_change);

    let err_bpm = TempoNode::new(0, 5.0, TempoCurveKind::Step);
    match err_bpm {
        Err(e) => assert!(e.to_string().contains("超出允许范围")),
        Ok(_) => return Err(AnchorRebaseError::EmptyTempoTrack),
    }

    let err_remove = base.remove_node_at_tick(0);
    match err_remove {
        Err(e) => assert!(e.to_string().contains("禁止删除")),
        Ok(_) => return Err(AnchorRebaseError::EmptyTempoTrack),
    }

    let err_sr = ProjectTempoAnchorWorkspace::new(100, base, RebasePolicy::studio_default());
    match err_sr {
        Err(e) => assert!(e.to_string().contains("采样率")),
        Ok(_) => return Err(AnchorRebaseError::EmptyTempoTrack),
    }

    assert_eq!(min_supported_bpm(), 20.0);
    assert_eq!(max_supported_bpm(), 999.0);
    Ok(())
}
