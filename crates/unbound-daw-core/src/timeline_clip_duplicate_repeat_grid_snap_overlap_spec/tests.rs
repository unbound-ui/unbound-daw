use super::{
    ClipId, GridResolution, OverlapPolicy, RepeatGridError, RepeatPlanRequest, RepeatStepMode,
    SnapMode, SourceAssetId, TailTruncatePolicy, TimeSignature, TimelineClip, TrackId,
    TrackLaneState, align_tick, apply_batch_repeat, apply_batch_repeat_with_undo,
    preview_batch_repeat, undo_repeat,
};

fn make_clip(id: u64, track_id: u64, start: u64, end: u64, nominal: u64) -> TimelineClip {
    TimelineClip {
        id: ClipId(id),
        track_id: TrackId(track_id),
        asset_id: SourceAssetId(100 + id),
        start_tick: start,
        end_tick: end,
        source_offset_ticks: 0,
        nominal_content_ticks: nominal,
        fade_in_ticks: 0,
        fade_out_ticks: 0,
        locked: false,
        muted: false,
        gain_milli_db: 0,
    }
}

fn base_request(track_id: u64, clip_ids: Vec<ClipId>, repeat_count: usize) -> RepeatPlanRequest {
    RepeatPlanRequest {
        track_id: TrackId(track_id),
        source_clip_ids: clip_ids,
        repeat_count,
        step_mode: RepeatStepMode::Contiguous,
        snap_mode: SnapMode::Absolute,
        grid: GridResolution::Off,
        overlap_policy: OverlapPolicy::OverwriteExisting,
        tail_policy: TailTruncatePolicy::PreserveFullTail,
        ppq: 960,
        time_signature: TimeSignature::default(),
    }
}

#[test]
fn time_signature_and_grid_division_math() {
    let sig_4_4 = TimeSignature::new(4, 4);
    assert!(sig_4_4.is_ok());
    let sig = match sig_4_4 {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(sig.ticks_per_beat(960), Ok(960));
    assert_eq!(sig.ticks_per_bar(960), Ok(3840));
    assert_eq!(GridResolution::Off.division_ticks(960, sig), Ok(0));
    assert_eq!(GridResolution::Bar.division_ticks(960, sig), Ok(3840));
    assert_eq!(GridResolution::HalfBar.division_ticks(960, sig), Ok(1920));
    assert_eq!(GridResolution::Beat.division_ticks(960, sig), Ok(960));
    assert_eq!(GridResolution::Eighth.division_ticks(960, sig), Ok(480));
    assert_eq!(GridResolution::Sixteenth.division_ticks(960, sig), Ok(240));
    assert_eq!(
        GridResolution::TripletEighth.division_ticks(960, sig),
        Ok(320)
    );
    assert_eq!(
        GridResolution::CustomTicks(120).division_ticks(960, sig),
        Ok(120)
    );

    let sig_3_4 = TimeSignature::new(3, 4);
    assert!(sig_3_4.is_ok());
    if let Ok(s3) = sig_3_4 {
        assert_eq!(s3.ticks_per_bar(960), Ok(2880));
    }
    let sig_6_8 = TimeSignature::new(6, 8);
    assert!(sig_6_8.is_ok());
    if let Ok(s6) = sig_6_8 {
        assert_eq!(s6.ticks_per_beat(960), Ok(480));
        assert_eq!(s6.ticks_per_bar(960), Ok(2880));
    }

    assert!(matches!(
        TimeSignature::new(0, 4),
        Err(RepeatGridError::InvalidTimeSignature { .. })
    ));
    assert!(matches!(
        TimeSignature::new(4, 3),
        Err(RepeatGridError::InvalidTimeSignature { .. })
    ));
    assert!(matches!(
        GridResolution::CustomTicks(0).division_ticks(960, sig),
        Err(RepeatGridError::InvalidGridDivision)
    ));
}

#[test]
fn align_tick_modes_and_underflow() {
    let sig = TimeSignature::default();
    assert_eq!(
        align_tick(1000, 0, GridResolution::Beat, SnapMode::Absolute, 960, sig),
        Ok(960)
    );
    assert_eq!(
        align_tick(1500, 0, GridResolution::Beat, SnapMode::Absolute, 960, sig),
        Ok(1920)
    );
    assert_eq!(
        align_tick(1500, 0, GridResolution::Beat, SnapMode::Floor, 960, sig),
        Ok(960)
    );
    assert_eq!(
        align_tick(1000, 0, GridResolution::Beat, SnapMode::Ceil, 960, sig),
        Ok(1920)
    );
    assert_eq!(
        align_tick(
            1160,
            200,
            GridResolution::Beat,
            SnapMode::RelativeOffset,
            960,
            sig
        ),
        Ok(1160)
    );
    assert_eq!(
        align_tick(
            100,
            200,
            GridResolution::Beat,
            SnapMode::RelativeOffset,
            960,
            sig
        ),
        Err(RepeatGridError::TickUnderflow)
    );
}

#[test]
fn contiguous_batch_repeat_and_undo_roundtrip() {
    let mut track = TrackLaneState::new(TrackId(1));
    assert!(track.insert_clip(make_clip(1, 1, 0, 960, 960)).is_ok());
    let initial = track.clone();

    let req = base_request(1, vec![ClipId(1)], 3);
    let result = apply_batch_repeat_with_undo(&mut track, &req);
    assert!(result.is_ok());
    let (undo_snap, report) = match result {
        Ok(v) => v,
        Err(_) => return,
    };

    assert_eq!(report.created_clips.len(), 3);
    assert_eq!(track.clips.len(), 4);
    assert_eq!(report.created_clips[0].start_tick, 960);
    assert_eq!(report.created_clips[0].end_tick, 1920);
    assert_eq!(report.created_clips[1].start_tick, 1920);
    assert_eq!(report.created_clips[2].start_tick, 2880);
    assert_eq!(report.created_clips[2].end_tick, 3840);

    undo_repeat(&mut track, undo_snap);
    assert_eq!(track, initial);
}

#[test]
fn multi_clip_selection_preserves_relative_spacing() {
    let mut track = TrackLaneState::new(TrackId(1));
    assert!(track.insert_clip(make_clip(1, 1, 480, 960, 480)).is_ok());
    assert!(track.insert_clip(make_clip(2, 1, 1440, 1920, 480)).is_ok());

    let mut req = base_request(1, vec![ClipId(2), ClipId(1)], 2);
    req.step_mode = RepeatStepMode::BarStride { bars: 1 };
    let report = apply_batch_repeat(&mut track, &req);
    assert!(report.is_ok());
    let rep = match report {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(rep.created_clips.len(), 4);
    assert_eq!(rep.created_clips[0].start_tick, 4320);
    assert_eq!(rep.created_clips[1].start_tick, 5280);
    assert_eq!(rep.created_clips[2].start_tick, 8160);
    assert_eq!(rep.created_clips[3].start_tick, 9120);
}

#[test]
fn grid_aligned_repeat_snaps_to_bar_boundary() {
    let mut track = TrackLaneState::new(TrackId(1));
    assert!(track.insert_clip(make_clip(1, 1, 0, 1000, 1000)).is_ok());

    let mut req = base_request(1, vec![ClipId(1)], 2);
    req.step_mode = RepeatStepMode::GridAligned;
    req.grid = GridResolution::Bar;
    let report = apply_batch_repeat(&mut track, &req);
    assert!(report.is_ok());
    let rep = match report {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(rep.created_clips[0].start_tick, 3840);
    assert_eq!(rep.created_clips[1].start_tick, 7680);
}

#[test]
fn tail_truncation_policies_work_accurately() {
    let mut track = TrackLaneState::new(TrackId(1));
    assert!(track.insert_clip(make_clip(1, 1, 0, 2400, 960)).is_ok());

    let mut req = base_request(1, vec![ClipId(1)], 2);
    req.step_mode = RepeatStepMode::FixedStride { stride_ticks: 1920 };
    req.tail_policy = TailTruncatePolicy::TruncateToNextStart;
    req.overlap_policy = OverlapPolicy::AllowOverlap;

    let report = apply_batch_repeat(&mut track, &req);
    assert!(report.is_ok());
    let rep = match report {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(rep.created_clips[0].start_tick, 1920);
    assert_eq!(rep.created_clips[0].end_tick, 3840);
    assert_eq!(rep.created_clips[0].truncated_tail_ticks, 480);
    assert_eq!(rep.created_clips[1].start_tick, 3840);
    assert_eq!(rep.created_clips[1].end_tick, 6240);
    assert_eq!(rep.created_clips[1].truncated_tail_ticks, 0);

    let mut track2 = TrackLaneState::new(TrackId(2));
    assert!(track2.insert_clip(make_clip(1, 2, 1920, 7000, 960)).is_ok());
    let mut req2 = base_request(2, vec![ClipId(1)], 1);
    req2.step_mode = RepeatStepMode::FixedStride { stride_ticks: 1920 };
    req2.tail_policy = TailTruncatePolicy::TruncateToBarBoundary;
    let rep2 = apply_batch_repeat(&mut track2, &req2);
    assert!(rep2.is_ok());
    if let Ok(r2) = rep2 {
        assert_eq!(r2.created_clips[0].start_tick, 3840);
        assert_eq!(r2.created_clips[0].end_tick, 7680);
    }

    let mut track3 = TrackLaneState::new(TrackId(3));
    assert!(track3.insert_clip(make_clip(1, 3, 0, 2400, 960)).is_ok());
    let mut req3 = base_request(3, vec![ClipId(1)], 2);
    req3.step_mode = RepeatStepMode::FixedStride { stride_ticks: 1000 };
    req3.tail_policy = TailTruncatePolicy::TruncateWithFadeOut { fade_ticks: 600 };
    req3.overlap_policy = OverlapPolicy::AllowOverlap;
    let rep3 = apply_batch_repeat(&mut track3, &req3);
    assert!(rep3.is_ok());
    if let Ok(r3) = rep3 {
        assert_eq!(r3.created_clips[0].end_tick, 2000);
        assert_eq!(r3.created_clips[0].fade_out_ticks, 500);
    }

    let mut track4 = TrackLaneState::new(TrackId(4));
    assert!(track4.insert_clip(make_clip(1, 4, 0, 2400, 960)).is_ok());
    let mut req4 = base_request(4, vec![ClipId(1)], 1);
    req4.tail_policy = TailTruncatePolicy::FixedTailLimit {
        max_tail_ticks: 240,
    };
    let rep4 = apply_batch_repeat(&mut track4, &req4);
    assert!(rep4.is_ok());
    if let Ok(r4) = rep4 {
        assert_eq!(
            r4.created_clips[0].end_tick - r4.created_clips[0].start_tick,
            1200
        );
        assert_eq!(r4.created_clips[0].truncated_tail_ticks, 1200);
    }
}

#[test]
fn overlap_policies_overwrite_split_trim_crossfade_reject() {
    let mut track_overwrite = TrackLaneState::new(TrackId(1));
    assert!(
        track_overwrite
            .insert_clip(make_clip(1, 1, 0, 960, 960))
            .is_ok()
    );
    assert!(
        track_overwrite
            .insert_clip(make_clip(2, 1, 500, 3000, 2500))
            .is_ok()
    );
    let mut req_ow = base_request(1, vec![ClipId(1)], 1);
    req_ow.overlap_policy = OverlapPolicy::OverwriteExisting;
    let rep_ow = apply_batch_repeat(&mut track_overwrite, &req_ow);
    assert!(rep_ow.is_ok());
    if let Ok(r) = rep_ow {
        assert_eq!(r.total_overlap_resolved, 1);
        assert_eq!(r.trimmed_clips.len(), 1);
        assert_eq!(track_overwrite.clips.len(), 4);
    }

    let mut track_reject = TrackLaneState::new(TrackId(1));
    assert!(
        track_reject
            .insert_clip(make_clip(1, 1, 0, 960, 960))
            .is_ok()
    );
    assert!(
        track_reject
            .insert_clip(make_clip(2, 1, 1000, 2000, 1000))
            .is_ok()
    );
    let mut req_rj = base_request(1, vec![ClipId(1)], 1);
    req_rj.overlap_policy = OverlapPolicy::RejectOverlap;
    assert!(matches!(
        apply_batch_repeat(&mut track_reject, &req_rj),
        Err(RepeatGridError::OverlapRejected { .. })
    ));

    let mut track_trim_in = TrackLaneState::new(TrackId(1));
    assert!(
        track_trim_in
            .insert_clip(make_clip(1, 1, 0, 960, 960))
            .is_ok()
    );
    assert!(
        track_trim_in
            .insert_clip(make_clip(2, 1, 1500, 2500, 1000))
            .is_ok()
    );
    let mut req_ti = base_request(1, vec![ClipId(1)], 1);
    req_ti.overlap_policy = OverlapPolicy::TrimIncomingTail;
    let rep_ti = apply_batch_repeat(&mut track_trim_in, &req_ti);
    assert!(rep_ti.is_ok());
    if let Ok(r) = rep_ti {
        assert_eq!(r.created_clips[0].start_tick, 960);
        assert_eq!(r.created_clips[0].end_tick, 1500);
    }

    let mut track_xfade = TrackLaneState::new(TrackId(1));
    assert!(
        track_xfade
            .insert_clip(make_clip(1, 1, 0, 1200, 1200))
            .is_ok()
    );
    let mut req_xf = base_request(1, vec![ClipId(1)], 1);
    req_xf.step_mode = RepeatStepMode::FixedStride { stride_ticks: 1000 };
    req_xf.overlap_policy = OverlapPolicy::AutoCrossfade {
        crossfade_ticks: 500,
    };
    let rep_xf = apply_batch_repeat(&mut track_xfade, &req_xf);
    assert!(rep_xf.is_ok());
    if let Ok(r) = rep_xf {
        assert_eq!(r.seams.len(), 1);
        assert_eq!(r.seams[0].duration_ticks, 200);
    }
}

#[test]
fn preview_does_not_mutate_track_state() {
    let mut track = TrackLaneState::new(TrackId(1));
    assert!(track.insert_clip(make_clip(1, 1, 0, 960, 960)).is_ok());
    let before = track.clone();

    let req = base_request(1, vec![ClipId(1)], 4);
    let report = preview_batch_repeat(&track, &req);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.created_clips.len(), 4);
    }
    assert_eq!(track, before);
}

#[test]
fn validation_and_chinese_error_messages() {
    let mut track = TrackLaneState::new(TrackId(1));
    assert!(track.insert_clip(make_clip(1, 1, 0, 960, 960)).is_ok());

    let empty_req = base_request(1, Vec::new(), 1);
    let err = apply_batch_repeat(&mut track, &empty_req);
    assert!(matches!(err, Err(RepeatGridError::EmptySelection)));
    if let Err(e) = err {
        assert!(e.to_string().contains("未选择"));
    }

    let zero_count = base_request(1, vec![ClipId(1)], 0);
    let err2 = apply_batch_repeat(&mut track, &zero_count);
    assert!(matches!(
        err2,
        Err(RepeatGridError::InvalidRepeatCount { .. })
    ));
    if let Err(e) = err2 {
        assert!(e.to_string().contains("重复次数"));
    }

    let over_count = base_request(1, vec![ClipId(1)], 513);
    assert!(matches!(
        apply_batch_repeat(&mut track, &over_count),
        Err(RepeatGridError::InvalidRepeatCount { .. })
    ));

    track.locked = true;
    let locked_err = apply_batch_repeat(&mut track, &base_request(1, vec![ClipId(1)], 1));
    assert!(matches!(locked_err, Err(RepeatGridError::TrackLocked(_))));
    if let Err(e) = locked_err {
        assert!(e.to_string().contains("已锁定"));
    }
}
