use super::*;

fn sample_clip(
    id: u64,
    start: u64,
    len: u64,
    source_start: u64,
    source_total: u64,
) -> Result<AudioClipSpan, SnapOffsetError> {
    AudioClipSpan::new(
        ClipId(id),
        TrackId(1),
        start,
        len,
        source_start,
        source_total,
    )
}

#[test]
fn manual_anchor_set_reset_and_undo_redo() -> Result<(), SnapOffsetError> {
    let mut reg = ClipSnapOffsetRegistry::new();
    reg.insert_clip(sample_clip(1, 1000, 4800, 500, 10_000)?)?;

    let res = reg.set_manual_anchor(ClipId(1), 1200, String::from("鼓点击打"))?;
    assert_eq!(res.previous_offset_ticks, 0);
    assert_eq!(res.new_offset_ticks, 1200);
    assert_eq!(res.anchor_timeline_tick, 2200);
    assert_eq!(res.new_origin, AnchorOriginKind::ManualOffset);

    let reset = reg.reset_anchor_to_head(ClipId(1))?;
    assert_eq!(reset.new_offset_ticks, 0);
    assert_eq!(reset.anchor_timeline_tick, 1000);

    reg.undo_last()?;
    assert_eq!(
        reg.get_clip(ClipId(1)).map(|c| c.anchor.offset_ticks),
        Some(1200)
    );
    reg.undo_last()?;
    assert_eq!(
        reg.get_clip(ClipId(1)).map(|c| c.anchor.offset_ticks),
        Some(0)
    );
    reg.redo_last()?;
    assert_eq!(
        reg.get_clip(ClipId(1)).map(|c| c.anchor.offset_ticks),
        Some(1200)
    );
    Ok(())
}

#[test]
fn transient_auto_snap_and_nearest_selection() -> Result<(), SnapOffsetError> {
    let mut reg = ClipSnapOffsetRegistry::new();
    reg.insert_clip(sample_clip(2, 0, 2000, 0, 4000)?)?;
    reg.add_transient(
        ClipId(2),
        TransientMarker {
            id: TransientMarkerId(10),
            offset_ticks: 300,
            strength_bp: 6000,
            confidence_bp: 7500,
            zero_crossing_aligned: true,
        },
    )?;
    reg.add_transient(
        ClipId(2),
        TransientMarker {
            id: TransientMarkerId(11),
            offset_ticks: 960,
            strength_bp: 9200,
            confidence_bp: 8800,
            zero_crossing_aligned: true,
        },
    )?;

    let strongest = reg.auto_snap_anchor_to_strongest_transient(ClipId(2), 7000, 7000)?;
    assert_eq!(strongest.linked_transient, Some(TransientMarkerId(11)));
    assert_eq!(strongest.new_offset_ticks, 960);

    let nearest = reg.snap_anchor_to_nearest_transient(ClipId(2), 340, 80)?;
    assert_eq!(nearest.linked_transient, Some(TransientMarkerId(10)));
    assert_eq!(nearest.new_offset_ticks, 300);

    let err = reg.snap_anchor_to_nearest_transient(ClipId(2), 1500, 50);
    assert_eq!(
        err,
        Err(SnapOffsetError::NoMatchingTransient { clip_id: 2 })
    );
    Ok(())
}

#[test]
fn trim_head_preserves_or_clamps_anchor() -> Result<(), SnapOffsetError> {
    let mut reg = ClipSnapOffsetRegistry::new();
    reg.insert_clip(sample_clip(3, 1000, 2000, 1000, 5000)?)?;
    reg.set_manual_anchor(ClipId(3), 800, String::from("起拍瞬态"))?;

    let keep = reg.trim_clip_edge(
        ClipId(3),
        TrimEdge::Head,
        400,
        TrimAnchorPolicy::ClampToClipBounds,
    )?;
    assert_eq!(keep.new_start_tick, 1400);
    assert_eq!(keep.new_length_ticks, 1600);
    assert_eq!(keep.new_anchor_offset_ticks, 400);
    assert!(!keep.anchor_timeline_shifted);
    assert!(!keep.clamped_to_bounds);

    let reject = reg.trim_clip_edge(
        ClipId(3),
        TrimEdge::Head,
        600,
        TrimAnchorPolicy::RejectOutOfBounds,
    );
    assert_eq!(
        reject,
        Err(SnapOffsetError::TrimWouldCutAnchor {
            clip_id: 3,
            edge: TrimEdge::Head,
        })
    );

    let clamped = reg.trim_clip_edge(
        ClipId(3),
        TrimEdge::Head,
        600,
        TrimAnchorPolicy::ClampToClipBounds,
    )?;
    assert_eq!(clamped.new_anchor_offset_ticks, 0);
    assert!(clamped.clamped_to_bounds);
    assert!(clamped.anchor_timeline_shifted);
    assert!(!clamped.warnings_zh.is_empty());
    Ok(())
}

#[test]
fn trim_tail_follow_and_reset_policies() -> Result<(), SnapOffsetError> {
    let mut reg = ClipSnapOffsetRegistry::new();
    reg.insert_clip(sample_clip(4, 500, 1000, 0, 2000)?)?;
    reg.set_manual_anchor(ClipId(4), 900, String::from("尾音强拍"))?;

    let reset = reg.trim_clip_edge(
        ClipId(4),
        TrimEdge::Tail,
        -300,
        TrimAnchorPolicy::ResetToHeadOnOutOfBounds,
    )?;
    assert_eq!(reset.new_length_ticks, 700);
    assert_eq!(reset.new_anchor_offset_ticks, 0);
    assert!(reset.reset_to_head);

    reg.undo_last()?;
    let follow = reg.trim_clip_edge(
        ClipId(4),
        TrimEdge::Tail,
        -200,
        TrimAnchorPolicy::FollowShiftCompensate,
    )?;
    assert_eq!(follow.new_length_ticks, 800);
    assert_eq!(follow.new_anchor_offset_ticks, 800);
    assert!(follow.clamped_to_bounds);
    Ok(())
}

#[test]
fn grid_alignment_uses_anchor_and_clamps_negative_start() -> Result<(), SnapOffsetError> {
    let mut reg = ClipSnapOffsetRegistry::new();
    reg.insert_clip(sample_clip(5, 300, 1200, 0, 2000)?)?;
    reg.set_manual_anchor(ClipId(5), 250, String::from("反拍同步"))?;

    let res = reg.align_clip_to_grid(ClipId(5), GridSpec::absolute(480))?;
    assert_eq!(res.anchor_before_tick, 550);
    assert_eq!(res.grid_target_tick, 480);
    assert_eq!(res.new_start_tick, 230);
    assert_eq!(res.anchor_after_tick, 480);
    assert!(!res.clamped_to_zero);

    reg.insert_clip(sample_clip(6, 50, 1000, 0, 2000)?)?;
    reg.set_manual_anchor(ClipId(6), 400, String::from("前导呼吸"))?;
    let clamped = reg.align_clip_to_grid(
        ClipId(6),
        GridSpec {
            division_ticks: 480,
            grid_offset_ticks: 0,
            mode: GridSnapMode::AbsoluteGrid,
            tie_breaker: SnapTieBreaker::Floor,
            magnetic_radius_ticks: None,
        },
    )?;
    assert_eq!(clamped.grid_target_tick, 0);
    assert_eq!(clamped.new_start_tick, 0);
    assert!(clamped.clamped_to_zero);
    Ok(())
}

#[test]
fn batch_align_skips_locked_tracks_and_magnetic_radius_works() -> Result<(), SnapOffsetError> {
    let mut reg = ClipSnapOffsetRegistry::new();
    reg.insert_clip(sample_clip(7, 100, 960, 0, 2000)?)?;
    let mut locked_clip = sample_clip(8, 120, 960, 0, 2000)?;
    locked_clip.track_id = TrackId(2);
    reg.insert_clip(locked_clip)?;
    reg.set_track_locked(TrackId(2), true);

    let report = reg.align_clips_batch(
        &[ClipId(7), ClipId(8)],
        GridSpec {
            division_ticks: 480,
            grid_offset_ticks: 0,
            mode: GridSnapMode::AbsoluteGrid,
            tie_breaker: SnapTieBreaker::Nearest,
            magnetic_radius_ticks: Some(120),
        },
    )?;
    assert_eq!(report.total_clips, 2);
    assert_eq!(report.skipped_locked_clips, 1);
    assert_eq!(report.aligned_clips, 1);
    assert_eq!(reg.get_clip(ClipId(7)).map(|c| c.start_tick), Some(0));
    assert_eq!(reg.get_clip(ClipId(8)).map(|c| c.start_tick), Some(120));

    assert_eq!(
        compute_grid_target(
            200,
            GridSpec {
                division_ticks: 480,
                grid_offset_ticks: 0,
                mode: GridSnapMode::AbsoluteGrid,
                tie_breaker: SnapTieBreaker::Nearest,
                magnetic_radius_ticks: Some(50),
            }
        )?,
        200
    );
    Ok(())
}

#[test]
fn split_clip_transfers_anchor_and_transients() -> Result<(), SnapOffsetError> {
    let mut reg = ClipSnapOffsetRegistry::new();
    reg.insert_clip(sample_clip(9, 1000, 2000, 0, 4000)?)?;
    reg.add_transient(
        ClipId(9),
        TransientMarker {
            id: TransientMarkerId(1),
            offset_ticks: 1300,
            strength_bp: 9000,
            confidence_bp: 9000,
            zero_crossing_aligned: true,
        },
    )?;
    reg.set_anchor_to_transient(ClipId(9), TransientMarkerId(1))?;

    let split = reg.split_clip_at_tick(ClipId(9), ClipId(10), 2000)?;
    assert!(!split.anchor_placed_in_left);
    assert_eq!(split.left_anchor_offset_ticks, 0);
    assert_eq!(split.right_anchor_offset_ticks, 300);
    assert_eq!(
        reg.get_clip(ClipId(10))
            .and_then(|c| c.anchor.linked_transient),
        Some(TransientMarkerId(1))
    );
    Ok(())
}

#[test]
fn chinese_error_messages_and_lock_guards() -> Result<(), SnapOffsetError> {
    let mut reg = ClipSnapOffsetRegistry::new();
    reg.insert_clip(sample_clip(11, 0, 1000, 0, 2000)?)?;
    reg.set_anchor_locked(ClipId(11), true)?;

    let err = reg.set_manual_anchor(ClipId(11), 200, String::from("尝试覆盖"));
    assert_eq!(err, Err(SnapOffsetError::AnchorLocked(11)));
    let msg = match err {
        Ok(_) => String::new(),
        Err(e) => e.to_string(),
    };
    assert!(msg.contains("已锁定"));
    assert!(GridSpec::absolute(0).validate().is_err());
    Ok(())
}
