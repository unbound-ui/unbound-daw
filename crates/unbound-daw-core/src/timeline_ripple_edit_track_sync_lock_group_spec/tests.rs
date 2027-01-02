use super::*;

fn sample_grid() -> MusicalGrid {
    let sr = SampleRate::new(48_000).ok();
    match sr {
        Some(rate) => match MusicalGrid::new(rate, 12_000, 480, 4) {
            Ok(g) => g,
            Err(_) => MusicalGrid {
                sample_rate: SampleRate(48_000),
                bpm_x100: 12_000,
                ppq: 480,
                beats_per_bar: 4,
            },
        },
        None => MusicalGrid {
            sample_rate: SampleRate(48_000),
            bpm_x100: 12_000,
            ppq: 480,
            beats_per_bar: 4,
        },
    }
}

fn tid(raw: &str) -> TrackId {
    match TrackId::new(raw) {
        Ok(v) => v,
        Err(_) => TrackId("invalid".to_string()),
    }
}

fn cid(raw: &str) -> ClipId {
    match ClipId::new(raw) {
        Ok(v) => v,
        Err(_) => ClipId("invalid".to_string()),
    }
}

fn gid(raw: &str) -> SyncLockGroupId {
    match SyncLockGroupId::new(raw) {
        Ok(v) => v,
        Err(_) => SyncLockGroupId("invalid".to_string()),
    }
}

fn mid(raw: &str) -> MarkerId {
    match MarkerId::new(raw) {
        Ok(v) => v,
        Err(_) => MarkerId("invalid".to_string()),
    }
}

fn lid(raw: &str) -> AutomationLaneId {
    match AutomationLaneId::new(raw) {
        Ok(v) => v,
        Err(_) => AutomationLaneId("invalid".to_string()),
    }
}

fn pid(raw: &str) -> AutomationPointId {
    match AutomationPointId::new(raw) {
        Ok(v) => v,
        Err(_) => AutomationPointId("invalid".to_string()),
    }
}

fn oid(raw: &str) -> EditOpId {
    match EditOpId::new(raw) {
        Ok(v) => v,
        Err(_) => EditOpId("invalid".to_string()),
    }
}

fn pos(v: i64) -> SamplePos {
    match SamplePos::new(v) {
        Ok(p) => p,
        Err(_) => SamplePos::zero(),
    }
}

fn range(start: i64, end: i64) -> TimeRange {
    match TimeRange::new(pos(start), pos(end)) {
        Ok(r) => r,
        Err(_) => TimeRange {
            start: SamplePos::zero(),
            end: SamplePos::zero(),
        },
    }
}

fn build_demo_project() -> TimelineRippleProject {
    let mut proj = TimelineRippleProject::new(sample_grid());
    let _ = proj.add_track(TrackSpec::new(tid("t1"), "主鼓左", TrackKind::Audio, 0));
    let _ = proj.add_track(TrackSpec::new(tid("t2"), "主鼓右", TrackKind::Audio, 1));
    let _ = proj.add_track(TrackSpec::new(tid("t3"), "贝斯", TrackKind::Audio, 2));
    let _ = proj.add_track(TrackSpec::new(tid("t4"), "人声", TrackKind::Audio, 3));

    let mut drum_group = SyncLockGroupSpec::new(gid("g_drums"), "鼓组同步");
    drum_group.member_tracks.insert(tid("t1"));
    drum_group.member_tracks.insert(tid("t2"));
    let _ = proj.add_group(drum_group);

    let _ = proj.add_clip(ClipSpec::new(
        cid("c1"),
        tid("t1"),
        "鼓头",
        ClipKind::Audio,
        range(0, 1000),
    ));
    let _ = proj.add_clip(ClipSpec::new(
        cid("c2"),
        tid("t1"),
        "鼓段A",
        ClipKind::Audio,
        range(2000, 4000),
    ));
    let _ = proj.add_clip(ClipSpec::new(
        cid("c3"),
        tid("t2"),
        "鼓右A",
        ClipKind::Audio,
        range(2000, 4000),
    ));
    let _ = proj.add_clip(ClipSpec::new(
        cid("c4"),
        tid("t3"),
        "贝斯A",
        ClipKind::Audio,
        range(2000, 5000),
    ));
    let _ = proj.add_clip(ClipSpec::new(
        cid("c5"),
        tid("t4"),
        "人声A",
        ClipKind::Audio,
        range(2500, 3500),
    ));
    proj
}

#[test]
fn test_identifier_and_time_validation() {
    assert!(TrackId::new("   ").is_err());
    assert!(ClipId::new("").is_err());
    assert!(SyncLockGroupId::new("").is_err());
    assert!(MarkerId::new("").is_err());
    assert!(AutomationLaneId::new("").is_err());
    assert!(AutomationPointId::new("").is_err());
    assert!(EditOpId::new("").is_err());
    assert!(SamplePos::new(-1).is_err());
    assert!(TimeRange::new(pos(500), pos(100)).is_err());
    assert!(SampleRate::new(0).is_err());
    assert!(SampleRate::new(900_000).is_err());

    let err = RippleEditError::TrackLocked("t1".to_string());
    assert!(err.to_string().contains("轨道已锁定"));
    assert!(err.to_string().contains("t1"));
}

#[test]
fn test_sample_rate_and_musical_grid() {
    let sr = SampleRate::new(48_000);
    assert!(sr.is_ok());
    if let Ok(rate) = sr {
        assert_eq!(rate.ms_to_samples(1000), 48_000);
        assert!((rate.samples_to_ms(24_000) - 500.0).abs() < 0.01);
        let grid = MusicalGrid::new(rate, 12_000, 480, 4);
        assert!(grid.is_ok());
        if let Ok(g) = grid {
            assert_eq!(g.snap_to_beat(pos(23_900)).value(), 24_000);
            assert_eq!(g.snap_to_bar(pos(95_000)).value(), 96_000);
            assert_eq!(g.snap_to_tick(pos(52)).value(), 50);
        }
    }
    assert!(MusicalGrid::new(SampleRate(48_000), 0, 480, 4).is_err());
    assert!(MusicalGrid::new(SampleRate(48_000), 12_000, 0, 4).is_err());
    assert!(MusicalGrid::new(SampleRate(48_000), 12_000, 480, 0).is_err());
}

#[test]
fn test_fade_adjustment_modes() {
    let fade = FadeSpec::new(600, 600, FadeCurve::EqualPower, FadeCurve::SCurve);
    assert!(fade.is_ok());
    if let Ok(f) = fade {
        assert!(f.validate_for_duration(1000).is_err());
        let dropped = f.adjust_for_duration(1000, CrossfadePreserveMode::Drop);
        assert_eq!(dropped.in_samples, 0);
        assert_eq!(dropped.out_samples, 0);
        let clamped = f.adjust_for_duration(1000, CrossfadePreserveMode::ClampToClipLength);
        assert!(clamped.in_samples + clamped.out_samples <= 1000);
        let scaled = f.adjust_for_duration(1000, CrossfadePreserveMode::ScaleProportionally);
        assert!(scaled.in_samples + scaled.out_samples <= 1000);
        let kept = f.adjust_for_duration(1000, CrossfadePreserveMode::PreserveDuration);
        assert_eq!(kept.in_samples, 600);
    }
}

#[test]
fn test_single_track_ripple_expands_sync_lock_group() {
    let mut proj = build_demo_project();
    let mut req =
        RippleEditRequest::insert_gap(oid("op1"), pos(1500), 500, RippleScope::SingleTrack);
    req.target_track = Some(tid("t1"));

    let res = proj.apply_ripple_edit(&req);
    assert!(res.is_ok());
    if let Ok(committed) = res {
        assert_eq!(committed.plan.resolved_tracks.len(), 2);
        assert_eq!(committed.plan.total_shifted_clips, 2);
        assert_eq!(committed.plan.max_drift_samples, 0);
        assert_eq!(
            proj.clips.get(&cid("c1")).map(|c| c.range.start.value()),
            Some(0)
        );
        assert_eq!(
            proj.clips.get(&cid("c2")).map(|c| c.range.start.value()),
            Some(2500)
        );
        assert_eq!(
            proj.clips.get(&cid("c3")).map(|c| c.range.start.value()),
            Some(2500)
        );
        assert_eq!(
            proj.clips.get(&cid("c4")).map(|c| c.range.start.value()),
            Some(2000)
        );
    }
}

#[test]
fn test_single_track_without_sync_lock_expansion() {
    let mut proj = build_demo_project();
    let mut req =
        RippleEditRequest::insert_gap(oid("op2"), pos(1500), 500, RippleScope::SingleTrack);
    req.target_track = Some(tid("t1"));
    req.config.respect_sync_lock_groups = false;

    let res = proj.apply_ripple_edit(&req);
    assert!(res.is_ok());
    assert_eq!(
        proj.clips.get(&cid("c2")).map(|c| c.range.start.value()),
        Some(2500)
    );
    assert_eq!(
        proj.clips.get(&cid("c3")).map(|c| c.range.start.value()),
        Some(2000)
    );
}

#[test]
fn test_all_tracks_ripple_insert_and_undo_redo() {
    let mut proj = build_demo_project();
    let req = RippleEditRequest::insert_gap(oid("op3"), pos(1500), 1000, RippleScope::AllTracks);
    let res = proj.apply_ripple_edit(&req);
    assert!(res.is_ok());
    assert_eq!(
        proj.clips.get(&cid("c2")).map(|c| c.range.start.value()),
        Some(3000)
    );
    assert_eq!(
        proj.clips.get(&cid("c3")).map(|c| c.range.start.value()),
        Some(3000)
    );
    assert_eq!(
        proj.clips.get(&cid("c4")).map(|c| c.range.start.value()),
        Some(3000)
    );
    assert_eq!(
        proj.clips.get(&cid("c5")).map(|c| c.range.start.value()),
        Some(3500)
    );
    assert_eq!(proj.version, 1);

    assert!(proj.undo().is_ok());
    assert_eq!(proj.version, 0);
    assert_eq!(
        proj.clips.get(&cid("c2")).map(|c| c.range.start.value()),
        Some(2000)
    );
    assert!(proj.redo().is_ok());
    assert_eq!(proj.version, 1);
    assert_eq!(
        proj.clips.get(&cid("c5")).map(|c| c.range.start.value()),
        Some(3500)
    );
}

#[test]
fn test_split_and_shift_intersecting_clip() {
    let mut proj = build_demo_project();
    let mut req =
        RippleEditRequest::insert_gap(oid("op4"), pos(3000), 500, RippleScope::SingleTrack);
    req.target_track = Some(tid("t3"));
    req.config.split_policy = SplitPolicy::SplitAndShiftTail;

    let res = proj.apply_ripple_edit(&req);
    assert!(res.is_ok());
    if let Ok(committed) = res {
        assert_eq!(committed.plan.total_split_clips, 1);
        assert_eq!(
            proj.clips.get(&cid("c4")).map(|c| c.range.end.value()),
            Some(3000)
        );
        let tail = proj
            .clips
            .values()
            .find(|c| c.id.as_str().starts_with("c4_tail_"));
        assert!(tail.is_some());
        if let Some(t) = tail {
            assert_eq!(t.range.start.value(), 3500);
            assert_eq!(t.range.end.value(), 5500);
        }
    }
}

#[test]
fn test_reject_split_blocks_commit() {
    let mut proj = build_demo_project();
    let mut req =
        RippleEditRequest::insert_gap(oid("op5"), pos(3000), 500, RippleScope::SingleTrack);
    req.target_track = Some(tid("t3"));
    req.config.split_policy = SplitPolicy::RejectSplit;

    let res = proj.apply_ripple_edit(&req);
    assert!(matches!(res, Err(RippleEditError::SplitClipBlocked(_))));
}

#[test]
fn test_delete_range_closes_and_trims() {
    let mut proj = build_demo_project();
    let req = RippleEditRequest::delete_range(oid("op6"), pos(1000), 1000, RippleScope::AllTracks);
    let res = proj.apply_ripple_edit(&req);
    assert!(res.is_ok());
    assert_eq!(
        proj.clips.get(&cid("c2")).map(|c| c.range.start.value()),
        Some(1000)
    );
    assert_eq!(
        proj.clips.get(&cid("c3")).map(|c| c.range.start.value()),
        Some(1000)
    );
    assert_eq!(
        proj.clips.get(&cid("c4")).map(|c| c.range.start.value()),
        Some(1000)
    );
    assert_eq!(
        proj.clips.get(&cid("c5")).map(|c| c.range.start.value()),
        Some(1500)
    );
}

#[test]
fn test_delete_range_removes_contained_clip() {
    let mut proj = build_demo_project();
    let mut req =
        RippleEditRequest::delete_range(oid("op7"), pos(2400), 1200, RippleScope::SingleTrack);
    req.target_track = Some(tid("t4"));
    let res = proj.apply_ripple_edit(&req);
    assert!(res.is_ok());
    assert!(!proj.clips.contains_key(&cid("c5")));
}

#[test]
fn test_delete_range_trims_middle_of_spanning_clip() {
    let mut proj = build_demo_project();
    let mut req =
        RippleEditRequest::delete_range(oid("op8"), pos(2500), 1000, RippleScope::SingleTrack);
    req.target_track = Some(tid("t3"));
    let res = proj.apply_ripple_edit(&req);
    assert!(res.is_ok());
    assert_eq!(
        proj.clips.get(&cid("c4")).map(|c| c.range.duration()),
        Some(2000)
    );
}

#[test]
fn test_locked_track_blocks_or_skips() {
    let mut proj = build_demo_project();
    if let Some(t) = proj.tracks.get_mut(&tid("t2")) {
        t.edit_locked = true;
    }

    let mut req_abort =
        RippleEditRequest::insert_gap(oid("op9"), pos(1500), 500, RippleScope::SyncLockGroup);
    req_abort.target_group = Some(gid("g_drums"));
    req_abort.config.conflict_policy = ConflictResolution::Abort;
    assert!(matches!(
        proj.apply_ripple_edit(&req_abort),
        Err(RippleEditError::TrackLocked(_))
    ));

    let mut req_skip = req_abort;
    req_skip.op_id = oid("op10");
    req_skip.config.conflict_policy = ConflictResolution::SkipLocked;
    if let Some(g) = proj.groups.get_mut(&gid("g_drums")) {
        g.strict_boundary_check = false;
    }
    let res = proj.apply_ripple_edit(&req_skip);
    assert!(res.is_ok());
    assert_eq!(
        proj.clips.get(&cid("c2")).map(|c| c.range.start.value()),
        Some(2500)
    );
    assert_eq!(
        proj.clips.get(&cid("c3")).map(|c| c.range.start.value()),
        Some(2000)
    );
}

#[test]
fn test_locked_group_blocks_edit() {
    let mut proj = build_demo_project();
    if let Some(g) = proj.groups.get_mut(&gid("g_drums")) {
        g.locked = true;
    }
    let mut req =
        RippleEditRequest::insert_gap(oid("op11"), pos(1500), 500, RippleScope::SyncLockGroup);
    req.target_group = Some(gid("g_drums"));
    assert!(matches!(
        proj.apply_ripple_edit(&req),
        Err(RippleEditError::GroupLocked(_))
    ));
}

#[test]
fn test_partial_group_selection_atomicity() {
    let mut proj = build_demo_project();
    let mut req =
        RippleEditRequest::insert_gap(oid("op12"), pos(1500), 500, RippleScope::SelectedTracks);
    req.selected_tracks.insert(tid("t1"));
    req.config.strict_group_atomicity = true;
    req.config.conflict_policy = ConflictResolution::Abort;
    let res = proj.apply_ripple_edit(&req);
    assert!(matches!(
        res,
        Err(RippleEditError::PartialGroupSelection(_))
    ));
}

#[test]
fn test_markers_and_automation_follow_ripple() {
    let mut proj = build_demo_project();
    let mut m = MarkerSpec::new(mid("m1"), "副歌", MarkerKind::Section, pos(2000));
    m.end_position = Some(pos(3000));
    m.group_id = Some(gid("g_drums"));
    assert!(proj.add_marker(m).is_ok());

    let lane = AutomationLaneSpec::new(lid("l1"), tid("t1"), "音量", -60.0, 12.0);
    assert!(lane.is_ok());
    if let Ok(mut ln) = lane {
        if let Ok(p1) = AutomationPoint::new(pid("p1"), pos(500), -3.0, AutomationCurve::Linear) {
            assert!(ln.add_point(p1).is_ok());
        }
        if let Ok(p2) = AutomationPoint::new(pid("p2"), pos(2500), 0.0, AutomationCurve::Linear) {
            assert!(ln.add_point(p2).is_ok());
        }
        assert!(proj.add_automation_lane(ln).is_ok());
    }

    let mut req =
        RippleEditRequest::insert_gap(oid("op13"), pos(1500), 500, RippleScope::SyncLockGroup);
    req.target_group = Some(gid("g_drums"));
    let res = proj.apply_ripple_edit(&req);
    assert!(res.is_ok());
    if let Ok(committed) = res {
        assert_eq!(committed.plan.total_shifted_markers, 1);
        assert_eq!(committed.plan.total_shifted_points, 1);
        assert_eq!(
            proj.markers.get(&mid("m1")).map(|m| m.position.value()),
            Some(2500)
        );
        assert_eq!(
            proj.markers
                .get(&mid("m1"))
                .and_then(|m| m.end_position.map(|p| p.value())),
            Some(3500)
        );
        let p1_pos = proj
            .lanes
            .get(&lid("l1"))
            .and_then(|l| l.points.get(&pid("p1")))
            .map(|p| p.position.value());
        let p2_pos = proj
            .lanes
            .get(&lid("l1"))
            .and_then(|l| l.points.get(&pid("p2")))
            .map(|p| p.position.value());
        assert_eq!(p1_pos, Some(500));
        assert_eq!(p2_pos, Some(3000));
    }
}

#[test]
fn test_automation_delete_in_range() {
    let mut proj = build_demo_project();
    if let Ok(mut ln) = AutomationLaneSpec::new(lid("l2"), tid("t1"), "声像", -1.0, 1.0) {
        if let Ok(p1) = AutomationPoint::new(pid("pa"), pos(1800), 0.2, AutomationCurve::Hold) {
            let _ = ln.add_point(p1);
        }
        if let Ok(p2) = AutomationPoint::new(pid("pb"), pos(3000), -0.5, AutomationCurve::Linear) {
            let _ = ln.add_point(p2);
        }
        let _ = proj.add_automation_lane(ln);
    }

    let mut req =
        RippleEditRequest::delete_range(oid("op14"), pos(1500), 1000, RippleScope::AllTracks);
    req.config.automation_policy = AutomationFollowPolicy::DeleteInRangeAndClose;
    let res = proj.apply_ripple_edit(&req);
    assert!(res.is_ok());
    if let Some(ln) = proj.lanes.get(&lid("l2")) {
        assert!(!ln.points.contains_key(&pid("pa")));
        assert_eq!(
            ln.points.get(&pid("pb")).map(|p| p.position.value()),
            Some(2000)
        );
    }
}

#[test]
fn test_batch_apply_atomic_rollback() {
    let mut proj = build_demo_project();
    let r1 = RippleEditRequest::insert_gap(oid("b1"), pos(1500), 500, RippleScope::AllTracks);
    let mut r2 = RippleEditRequest::insert_gap(oid("b2"), pos(3000), 500, RippleScope::SingleTrack);
    r2.target_track = Some(tid("t3"));
    r2.config.split_policy = SplitPolicy::RejectSplit;

    let res = proj.batch_apply(&[r1, r2]);
    assert!(res.is_err());
    assert_eq!(proj.version, 0);
    assert_eq!(
        proj.clips.get(&cid("c2")).map(|c| c.range.start.value()),
        Some(2000)
    );
}

#[test]
fn test_phase_baseline_and_diagnostics() {
    let proj = build_demo_project();
    let base = proj.capture_phase_baselines(&gid("g_drums"));
    assert!(base.is_ok());
    if let Ok(b) = base {
        let verified = proj.verify_phase_baselines(&gid("g_drums"), &b);
        assert!(verified.is_ok());
        if let Ok(list) = verified {
            assert!(list.iter().all(|e| e.within_tolerance));
        }
    }

    let val = proj.validate();
    assert!(val.is_ok());
    let diag = proj.diagnose();
    assert_eq!(diag.track_count, 4);
    assert_eq!(diag.group_count, 1);
    assert_eq!(diag.clip_count, 5);
    assert_eq!(diag.overlap_count, 0);

    let safe = proj.compute_common_safe_delta(
        &proj.tracks.keys().cloned().collect(),
        pos(1500),
        SampleDelta::new(-5000),
    );
    assert_eq!(safe.value(), -2000);
}

#[test]
fn test_dry_run_and_plan_summary() {
    let mut proj = build_demo_project();
    let mut req =
        RippleEditRequest::insert_gap(oid("dry1"), pos(1500), 400, RippleScope::AllTracks);
    req.config.dry_run = true;
    let res = proj.apply_ripple_edit(&req);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert!(!r.snapshot_taken);
        assert_eq!(proj.version, 0);
        let summary = proj.format_plan_summary(&r.plan);
        assert!(summary.contains("dry1"));
        assert!(summary.contains("可提交=true"));
    }
}

#[test]
fn test_group_membership_and_track_gap_audit() {
    let mut proj = build_demo_project();
    assert!(
        proj.assign_track_to_group(&tid("t3"), &gid("g_drums"))
            .is_ok()
    );
    assert_eq!(
        proj.tracks.get(&tid("t3")).and_then(|t| t.group_id.clone()),
        Some(gid("g_drums"))
    );
    assert!(proj.detach_track_from_group(&tid("t3")).is_ok());
    assert!(
        proj.tracks
            .get(&tid("t3"))
            .and_then(|t| t.group_id.clone())
            .is_none()
    );

    let gap_rep = proj.audit_track_gaps(&tid("t1"));
    assert!(gap_rep.is_ok());
    if let Ok(rep) = gap_rep {
        assert_eq!(rep.clip_count, 2);
        assert_eq!(rep.gaps.len(), 1);
        assert_eq!(rep.total_gap_samples, 1000);
        assert_eq!(rep.total_content_samples, 3000);
    }
}

#[test]
fn test_negative_boundary_clamp_to_zero() {
    let mut proj = build_demo_project();
    let mut req =
        RippleEditRequest::delete_range(oid("neg1"), pos(0), 2500, RippleScope::SingleTrack);
    req.target_track = Some(tid("t4"));
    req.config.conflict_policy = ConflictResolution::ClampToZero;
    let res = proj.apply_ripple_edit(&req);
    assert!(res.is_ok());
    assert_eq!(
        proj.clips.get(&cid("c5")).map(|c| c.range.start.value()),
        Some(0)
    );
    assert_eq!(
        proj.clips.get(&cid("c5")).map(|c| c.range.end.value()),
        Some(1000)
    );
}
