use super::{
    ClipId, DragMarkerRequest, ElasticAlgorithmKind, ElasticAlgorithmProfile, ElasticWarpError,
    FormantPreservationConfig, GridSpec, GroupId, MarkerDragMode, MarkerId, MarkerOrigin,
    PhaseLockedGroup, PhaseLockedTrackEntry, QuantizePolicy, RatioClampMode, ResampleSegmentKind,
    StretchRatioLimits, StretchSeverity, SubSegmentKind, TrackId, TransientMarker,
    TransientProtectionPolicy, WarpMarker, WarpMarkerTable, build_resample_plan,
    split_segment_with_transient_protection,
};

fn assert_near(actual: f64, target: f64, tol: f64) -> Result<(), String> {
    if (actual - target).abs() <= tol {
        Ok(())
    } else {
        Err(format!(
            "数值偏差超限：实际 {:.6}，期望 {:.6}，容差 {:.6}",
            actual, target, tol
        ))
    }
}

fn ok_or_fail<T, E: std::fmt::Display>(res: Result<T, E>) -> Result<T, String> {
    match res {
        Ok(v) => Ok(v),
        Err(e) => Err(format!("预期成功但返回错误：{}", e)),
    }
}

#[test]
fn warp_marker_table_monotonicity_and_bidirectional_mapping() -> Result<(), String> {
    let limits = StretchRatioLimits::default();
    let mut table = ok_or_fail(WarpMarkerTable::new_unity(
        ClipId(10),
        48_000,
        96_000,
        10_000,
        limits,
    ))?;
    assert_eq!(table.marker_count(), 2);

    let inserted = ok_or_fail(table.insert_marker_at_source(
        MarkerId(3),
        48_000,
        MarkerOrigin::TransientAuto,
        8_500,
        "第二拍军鼓",
    ))?;
    assert_eq!(inserted.timeline_frame, 58_000);

    let dup_id = table.insert_marker(WarpMarker::new(
        MarkerId(3),
        24_000,
        34_000,
        MarkerOrigin::UserManual,
        false,
        0,
        "重复编号",
    ));
    assert!(matches!(
        dup_id,
        Err(ElasticWarpError::DuplicateMarkerId { .. })
    ));

    let crossing = table.insert_marker(WarpMarker::new(
        MarkerId(4),
        24_000,
        60_000,
        MarkerOrigin::UserManual,
        false,
        0,
        "穿越锚点",
    ));
    assert!(matches!(
        crossing,
        Err(ElasticWarpError::NonMonotonicTimelineOrder { .. })
    ));

    let oob = table.insert_marker(WarpMarker::new(
        MarkerId(5),
        100_000,
        110_000,
        MarkerOrigin::UserManual,
        false,
        0,
        "越界锚点",
    ));
    assert!(matches!(
        oob,
        Err(ElasticWarpError::MarkerSourceOutOfBounds { .. })
    ));

    let _ = ok_or_fail(table.drag_marker(DragMarkerRequest {
        marker_id: MarkerId(3),
        new_timeline_frame: 70_000,
        mode: MarkerDragMode::AnchorNeighbors,
        clamp_mode: RatioClampMode::RejectOnHardLimit,
    }))?;

    let t_mid = ok_or_fail(table.map_source_to_timeline(24_000.0))?;
    assert_near(t_mid, 40_000.0, 1e-6)?;
    let s_back = ok_or_fail(table.map_timeline_to_source(t_mid))?;
    assert_near(s_back, 24_000.0, 1e-6)?;

    let t_second_half = ok_or_fail(table.map_source_to_timeline(72_000.0))?;
    assert_near(t_second_half, 88_000.0, 1e-6)?;
    let s_second_back = ok_or_fail(table.map_timeline_to_source(t_second_half))?;
    assert_near(s_second_back, 72_000.0, 1e-6)?;

    assert!(matches!(
        table.map_source_to_timeline(-1.0),
        Err(ElasticWarpError::CoordinateOutOfRange { .. })
    ));
    assert!(matches!(
        table.remove_marker(MarkerId(1)),
        Err(ElasticWarpError::BoundaryMarkerProtected { .. })
    ));
    Ok(())
}

#[test]
fn stretch_ratio_limits_warning_and_hard_clamp() -> Result<(), String> {
    let limits = ok_or_fail(StretchRatioLimits::new(0.25, 0.50, 2.00, 4.00))?;

    let normal = ok_or_fail(limits.classify_and_clamp(1.25))?;
    assert_eq!(normal.severity, StretchSeverity::Normal);
    assert!(!normal.clamped);
    assert_near(normal.effective_ratio, 1.25, 1e-9)?;

    let warn_comp = ok_or_fail(limits.classify_and_clamp(0.40))?;
    assert_eq!(warn_comp.severity, StretchSeverity::WarningCompression);
    assert!(!warn_comp.clamped);

    let warn_exp = ok_or_fail(limits.classify_and_clamp(2.50))?;
    assert_eq!(warn_exp.severity, StretchSeverity::WarningExpansion);
    assert!(!warn_exp.clamped);

    let clamp_comp = ok_or_fail(limits.classify_and_clamp(0.10))?;
    assert_eq!(clamp_comp.severity, StretchSeverity::HardClampedCompression);
    assert!(clamp_comp.clamped);
    assert_near(clamp_comp.effective_ratio, 0.25, 1e-9)?;

    let clamp_exp = ok_or_fail(limits.classify_and_clamp(6.00))?;
    assert_eq!(clamp_exp.severity, StretchSeverity::HardClampedExpansion);
    assert!(clamp_exp.clamped);
    assert_near(clamp_exp.effective_ratio, 4.00, 1e-9)?;

    assert!(matches!(
        StretchRatioLimits::new(0.60, 0.50, 2.00, 4.00),
        Err(ElasticWarpError::InvalidStretchRatioLimits { .. })
    ));
    Ok(())
}

#[test]
fn five_elastic_algorithms_and_formant_preservation() -> Result<(), String> {
    let kinds = [
        ElasticAlgorithmKind::Polyphonic,
        ElasticAlgorithmKind::Rhythmic,
        ElasticAlgorithmKind::Monophonic,
        ElasticAlgorithmKind::Varispeed,
        ElasticAlgorithmKind::XFormOffline,
    ];
    for kind in kinds {
        let profile = ElasticAlgorithmProfile::from_kind(kind);
        ok_or_fail(profile.validate())?;
        ok_or_fail(kind.recommended_ratio_limits().validate())?;
        assert!(profile.overlap_factor() >= 2.0);
        assert!(!kind.display_name_zh().is_empty());
    }

    let varispeed = ElasticAlgorithmProfile::varispeed();
    let down_octave = ok_or_fail(varispeed.effective_pitch_shift_semitones(2.0))?;
    assert_near(down_octave, -12.0, 1e-6)?;
    let up_octave = ok_or_fail(varispeed.effective_pitch_shift_semitones(0.5))?;
    assert_near(up_octave, 12.0, 1e-6)?;

    let mut invalid_varispeed = varispeed;
    invalid_varispeed.formant = FormantPreservationConfig::standard_vocal();
    assert!(matches!(
        invalid_varispeed.validate(),
        Err(ElasticWarpError::InvalidAlgorithmConfig { .. })
    ));

    let mut invalid_xform = ElasticAlgorithmProfile::xform_offline();
    invalid_xform.offline_only = false;
    assert!(matches!(
        invalid_xform.validate(),
        Err(ElasticWarpError::InvalidAlgorithmConfig { .. })
    ));

    let mut invalid_poly = ElasticAlgorithmProfile::polyphonic();
    invalid_poly.window_size_frames = 3_000;
    assert!(matches!(
        invalid_poly.validate(),
        Err(ElasticWarpError::InvalidAlgorithmConfig { .. })
    ));
    Ok(())
}

#[test]
fn transient_protection_window_splitting_and_shrink_budget() -> Result<(), String> {
    let limits = StretchRatioLimits::default();
    let policy = TransientProtectionPolicy {
        enabled: true,
        min_strength_bps: 4_000,
        default_pre_attack_ms: 2.0,
        default_attack_hold_ms: 10.0,
        max_protected_fraction_bps: 6_000,
        crossfade_frames: 64,
    };
    let transients = vec![
        TransientMarker {
            source_frame: 10_000,
            strength_bps: 9_000,
            pre_attack_frames: Some(100),
            attack_hold_frames: Some(900),
        },
        TransientMarker {
            source_frame: 10_500,
            strength_bps: 8_000,
            pre_attack_frames: Some(100),
            attack_hold_frames: Some(900),
        },
        TransientMarker {
            source_frame: 30_000,
            strength_bps: 2_000,
            pre_attack_frames: Some(100),
            attack_hold_frames: Some(500),
        },
    ];

    let split = ok_or_fail(split_segment_with_transient_protection(
        0,
        0,
        48_000,
        0.0,
        72_000.0,
        48_000,
        &limits,
        &transients,
        &policy,
    ))?;

    assert!(!split.protection_shrunk);
    assert_eq!(split.protected_source_frames, 1_500);
    assert_eq!(split.body_source_frames, 46_500);
    assert_near(split.body_stretch_ratio, 70_500.0 / 46_500.0, 1e-6)?;

    let mut total_src = 0_u64;
    let mut total_tl = 0.0_f64;
    let mut saw_protected = false;
    for seg in &split.sub_segments {
        total_src += seg.source_end_frame - seg.source_start_frame;
        total_tl += seg.timeline_end_frame - seg.timeline_start_frame;
        if seg.kind == SubSegmentKind::ProtectedTransientAttack {
            saw_protected = true;
            assert_near(seg.local_stretch_ratio, 1.0, 1e-9)?;
        }
    }
    assert!(saw_protected);
    assert_eq!(total_src, 48_000);
    assert_near(total_tl, 72_000.0, 1e-6)?;

    let heavy_transients = vec![TransientMarker {
        source_frame: 5_000,
        strength_bps: 9_500,
        pre_attack_frames: Some(4_000),
        attack_hold_frames: Some(30_000),
    }];
    let compressed_split = ok_or_fail(split_segment_with_transient_protection(
        1,
        0,
        48_000,
        0.0,
        14_400.0,
        48_000,
        &limits,
        &heavy_transients,
        &policy,
    ))?;
    assert!(compressed_split.protection_shrunk);
    assert!(compressed_split.body_stretch_ratio >= limits.hard_min_ratio - 1e-6);
    Ok(())
}

#[test]
fn marker_drag_anchor_neighbors_vs_ripple_following() -> Result<(), String> {
    let limits = StretchRatioLimits::default();
    let mut table = ok_or_fail(WarpMarkerTable::new_unity(
        ClipId(20),
        48_000,
        96_000,
        0,
        limits,
    ))?;
    let _ = ok_or_fail(table.insert_marker_at_source(
        MarkerId(3),
        24_000,
        MarkerOrigin::UserManual,
        0,
        "M3",
    ))?;
    let _ = ok_or_fail(table.insert_marker_at_source(
        MarkerId(4),
        48_000,
        MarkerOrigin::UserManual,
        0,
        "M4",
    ))?;
    let _ = ok_or_fail(table.insert_marker_at_source(
        MarkerId(5),
        72_000,
        MarkerOrigin::UserManual,
        0,
        "M5",
    ))?;

    let reject_over = table.drag_marker(DragMarkerRequest {
        marker_id: MarkerId(3),
        new_timeline_frame: 2_000,
        mode: MarkerDragMode::AnchorNeighbors,
        clamp_mode: RatioClampMode::RejectOnHardLimit,
    });
    assert!(matches!(
        reject_over,
        Err(ElasticWarpError::StretchRatioOutOfHardLimits { .. })
    ));

    let clamped_anchor = ok_or_fail(table.drag_marker(DragMarkerRequest {
        marker_id: MarkerId(3),
        new_timeline_frame: 2_000,
        mode: MarkerDragMode::AnchorNeighbors,
        clamp_mode: RatioClampMode::ClampTimelineAndWarn,
    }))?;
    assert!(clamped_anchor.clamped_by_ratio_limit);
    assert_eq!(clamped_anchor.applied_timeline_frame, 6_000);
    assert_eq!(clamped_anchor.shifted_following_count, 0);

    let m4_before = match table.marker(MarkerId(4)) {
        Some(m) => m.timeline_frame,
        None => return Err(String::from("缺少锚点 4")),
    };
    assert_eq!(m4_before, 48_000);

    let ripple = ok_or_fail(table.drag_marker(DragMarkerRequest {
        marker_id: MarkerId(4),
        new_timeline_frame: 54_000,
        mode: MarkerDragMode::RippleFollowing,
        clamp_mode: RatioClampMode::RejectOnHardLimit,
    }))?;
    assert_eq!(ripple.delta_frames, 6_000);
    assert_eq!(ripple.shifted_following_count, 2);

    let m5_after = match table.marker(MarkerId(5)) {
        Some(m) => m.timeline_frame,
        None => return Err(String::from("缺少锚点 5")),
    };
    let m2_after = match table.marker(MarkerId(2)) {
        Some(m) => m.timeline_frame,
        None => return Err(String::from("缺少锚点 2")),
    };
    assert_eq!(m5_after, 78_000);
    assert_eq!(m2_after, 102_000);

    ok_or_fail(table.set_marker_locked(MarkerId(5), true))?;
    let locked_ripple = table.drag_marker(DragMarkerRequest {
        marker_id: MarkerId(4),
        new_timeline_frame: 52_000,
        mode: MarkerDragMode::RippleFollowing,
        clamp_mode: RatioClampMode::RejectOnHardLimit,
    });
    assert!(matches!(
        locked_ripple,
        Err(ElasticWarpError::MarkerLocked {
            marker_id: MarkerId(5)
        })
    ));
    Ok(())
}

#[test]
fn quantize_to_grid_strength_swing_exclude_and_clamp() -> Result<(), String> {
    let limits = StretchRatioLimits::default();
    let mut table = ok_or_fail(WarpMarkerTable::new_unity(
        ClipId(30),
        48_000,
        96_000,
        0,
        limits,
    ))?;
    let _ = ok_or_fail(table.insert_marker_at_source(
        MarkerId(3),
        24_000,
        MarkerOrigin::TransientAuto,
        9_000,
        "微偏反拍",
    ))?;
    let _ = ok_or_fail(table.insert_marker_at_source(
        MarkerId(4),
        48_000,
        MarkerOrigin::TransientAuto,
        9_000,
        "精准正拍",
    ))?;
    let _ = ok_or_fail(table.insert_marker_at_source(
        MarkerId(5),
        72_000,
        MarkerOrigin::TransientAuto,
        9_000,
        "大偏反拍",
    ))?;

    let _ = ok_or_fail(table.drag_marker(DragMarkerRequest {
        marker_id: MarkerId(3),
        new_timeline_frame: 25_000,
        mode: MarkerDragMode::AnchorNeighbors,
        clamp_mode: RatioClampMode::RejectOnHardLimit,
    }))?;
    let _ = ok_or_fail(table.drag_marker(DragMarkerRequest {
        marker_id: MarkerId(4),
        new_timeline_frame: 48_080,
        mode: MarkerDragMode::AnchorNeighbors,
        clamp_mode: RatioClampMode::RejectOnHardLimit,
    }))?;
    let _ = ok_or_fail(table.drag_marker(DragMarkerRequest {
        marker_id: MarkerId(5),
        new_timeline_frame: 75_000,
        mode: MarkerDragMode::AnchorNeighbors,
        clamp_mode: RatioClampMode::RejectOnHardLimit,
    }))?;

    let policy = QuantizePolicy {
        grid: GridSpec {
            origin_timeline_frame: 0,
            grid_interval_frames: 24_000,
            swing_bps: 1_000,
        },
        strength_bps: 5_000,
        max_capture_frames: Some(4_000),
        exclude_within_frames: 100,
        preserve_boundary_markers: true,
        skip_locked_markers: true,
        clamp_mode: RatioClampMode::ClampTimelineAndWarn,
    };

    let outcome = ok_or_fail(table.quantize_to_grid(&policy))?;
    assert_eq!(outcome.moved_count, 2);
    assert_eq!(outcome.skipped_count, 3);

    let m3 = match table.marker(MarkerId(3)) {
        Some(m) => m,
        None => return Err(String::from("缺少锚点 3")),
    };
    assert_eq!(m3.timeline_frame, 25_700);
    assert_eq!(m3.origin, MarkerOrigin::QuantizeAligned);

    let m4 = match table.marker(MarkerId(4)) {
        Some(m) => m,
        None => return Err(String::from("缺少锚点 4")),
    };
    assert_eq!(m4.timeline_frame, 48_080);
    Ok(())
}

#[test]
fn phase_locked_multi_track_drum_group_sync_and_audit() -> Result<(), String> {
    let limits = ElasticAlgorithmKind::Rhythmic.recommended_ratio_limits();
    let mut master = ok_or_fail(WarpMarkerTable::new_unity(
        ClipId(100),
        48_000,
        96_000,
        0,
        limits,
    ))?;
    let _ = ok_or_fail(master.insert_marker_at_source(
        MarkerId(3),
        24_000,
        MarkerOrigin::TransientAuto,
        9_500,
        "底鼓",
    ))?;
    let _ = ok_or_fail(master.insert_marker_at_source(
        MarkerId(4),
        48_000,
        MarkerOrigin::TransientAuto,
        9_800,
        "军鼓",
    ))?;

    let mut group = ok_or_fail(PhaseLockedGroup::new(
        GroupId(1),
        "鼓组相位锁定编组",
        true,
        master,
        ElasticAlgorithmProfile::rhythmic(),
    ))?;

    ok_or_fail(group.add_member_track(PhaseLockedTrackEntry {
        track_id: TrackId(1),
        clip_id: ClipId(101),
        track_name: String::from("底鼓麦"),
        is_guide_track: true,
        clip_source_offset_frames: 0,
        source_total_frames: 96_000,
        algorithm_override: None,
    }))?;
    ok_or_fail(group.add_member_track(PhaseLockedTrackEntry {
        track_id: TrackId(2),
        clip_id: ClipId(102),
        track_name: String::from("军鼓麦"),
        is_guide_track: true,
        clip_source_offset_frames: 1_000,
        source_total_frames: 100_000,
        algorithm_override: None,
    }))?;
    ok_or_fail(group.add_member_track(PhaseLockedTrackEntry {
        track_id: TrackId(3),
        clip_id: ClipId(103),
        track_name: String::from("吊顶立体声"),
        is_guide_track: false,
        clip_source_offset_frames: 2_000,
        source_total_frames: 100_000,
        algorithm_override: Some(ElasticAlgorithmProfile::polyphonic()),
    }))?;

    let _ = ok_or_fail(group.drag_group_marker(DragMarkerRequest {
        marker_id: MarkerId(3),
        new_timeline_frame: 26_000,
        mode: MarkerDragMode::AnchorNeighbors,
        clamp_mode: RatioClampMode::RejectOnHardLimit,
    }))?;

    let audit = ok_or_fail(group.audit_phase_coherence())?;
    assert!(audit.coherent);
    assert_near(audit.max_phase_drift_frames, 0.0, 1e-9)?;
    assert_eq!(audit.checked_tracks, 3);

    let oh_table = match group.member_table(TrackId(3)) {
        Some(t) => t,
        None => return Err(String::from("缺少吊顶轨锚点表")),
    };
    let oh_m3 = match oh_table.marker(MarkerId(3)) {
        Some(m) => m,
        None => return Err(String::from("吊顶轨缺少锚点 3")),
    };
    assert_eq!(oh_m3.source_frame, 26_000);
    assert_eq!(oh_m3.timeline_frame, 26_000);

    let plans = ok_or_fail(group.build_group_resample_plans(
        &[TransientMarker {
            source_frame: 24_000,
            strength_bps: 9_500,
            pre_attack_frames: Some(96),
            attack_hold_frames: Some(480),
        }],
        &TransientProtectionPolicy::default(),
    ))?;
    assert_eq!(plans.len(), 3);

    let oh_mut = ok_or_fail(group.member_table_mut(TrackId(3)))?;
    let _ = ok_or_fail(oh_mut.drag_marker(DragMarkerRequest {
        marker_id: MarkerId(4),
        new_timeline_frame: 50_000,
        mode: MarkerDragMode::AnchorNeighbors,
        clamp_mode: RatioClampMode::RejectOnHardLimit,
    }))?;
    let broken_audit = ok_or_fail(group.audit_phase_coherence())?;
    assert!(!broken_audit.coherent);
    assert_near(broken_audit.max_phase_drift_frames, 2_000.0, 1e-6)?;
    Ok(())
}

#[test]
fn resample_plan_export_and_chinese_error_messages() -> Result<(), String> {
    let limits = StretchRatioLimits::default();
    let mut table = ok_or_fail(WarpMarkerTable::new_unity(
        ClipId(55),
        48_000,
        48_000,
        0,
        limits,
    ))?;
    let _ = ok_or_fail(table.insert_marker_at_source(
        MarkerId(3),
        24_000,
        MarkerOrigin::TransientAuto,
        9_000,
        "中点瞬态",
    ))?;
    let _ = ok_or_fail(table.drag_marker(DragMarkerRequest {
        marker_id: MarkerId(3),
        new_timeline_frame: 36_000,
        mode: MarkerDragMode::RippleFollowing,
        clamp_mode: RatioClampMode::RejectOnHardLimit,
    }))?;

    let transients = vec![TransientMarker {
        source_frame: 12_000,
        strength_bps: 8_500,
        pre_attack_frames: Some(100),
        attack_hold_frames: Some(500),
    }];

    let rhythmic_plan = ok_or_fail(build_resample_plan(
        &table,
        &ElasticAlgorithmProfile::rhythmic(),
        &transients,
        &TransientProtectionPolicy::default(),
        Some(TrackId(7)),
    ))?;
    assert_eq!(rhythmic_plan.protected_transient_frames, 600);
    assert!(!rhythmic_plan.offline_required);
    assert!(
        rhythmic_plan
            .segments
            .iter()
            .any(|s| s.kind == ResampleSegmentKind::TransientProtectedUnity)
    );
    assert!(
        rhythmic_plan
            .segments
            .iter()
            .any(|s| s.kind == ResampleSegmentKind::UnityPassThrough)
    );
    let summary_lines = rhythmic_plan.export_summary_lines();
    assert!(summary_lines.len() >= 4);
    assert!(summary_lines[0].contains("弹性音频重采样计划"));

    let varispeed_plan = ok_or_fail(build_resample_plan(
        &table,
        &ElasticAlgorithmProfile::varispeed(),
        &transients,
        &TransientProtectionPolicy::default(),
        None,
    ))?;
    assert_eq!(varispeed_plan.protected_transient_frames, 0);
    assert!(
        varispeed_plan
            .segments
            .iter()
            .any(|s| s.kind == ResampleSegmentKind::VarispeedResample)
    );

    let xform_plan = ok_or_fail(build_resample_plan(
        &table,
        &ElasticAlgorithmProfile::xform_offline(),
        &transients,
        &TransientProtectionPolicy::default(),
        None,
    ))?;
    assert!(xform_plan.offline_required);

    let sample_errors = [
        ElasticWarpError::InvalidSampleRate {
            sample_rate_hz: 100,
        },
        ElasticWarpError::EmptySourceClip,
        ElasticWarpError::InsufficientMarkers { count: 1 },
        ElasticWarpError::DuplicateMarkerId {
            marker_id: MarkerId(1),
        },
        ElasticWarpError::MarkerNotFound {
            marker_id: MarkerId(99),
        },
        ElasticWarpError::EmptyPhaseLockedGroup {
            group_id: GroupId(2),
        },
    ];
    for err in sample_errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
    Ok(())
}
