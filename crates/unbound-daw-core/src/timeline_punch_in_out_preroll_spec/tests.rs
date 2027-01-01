use super::{
    AbortReason, MonitorMode, MonitorSource, PrerollBoundaryPolicy, PunchMode, PunchPhase,
    PunchPrerollFsm, PunchSpecError, PunchTimelineConfig, TransitionEventKind,
    build_monitor_schedule, compute_seam_crossfade_plan, resolve_monitor_source,
};
use std::collections::BTreeSet;

fn base_config() -> PunchTimelineConfig {
    PunchTimelineConfig {
        sample_rate_hz: 48_000,
        timeline_length_frames: 480_000,
        punch_in_frame: 96_000,
        punch_out_frame: 192_000,
        preroll_frames: 48_000,
        postroll_frames: 24_000,
        count_in_frames: 12_000,
        latency_compensation_frames: 256,
        pre_handle_ms: 25.0,
        post_handle_ms: 25.0,
        crossfade_ms: 10.0,
        boundary_policy: PrerollBoundaryPolicy::ClampToZero,
        punch_mode: PunchMode::AutoPunch,
        monitor_mode: MonitorMode::AutoInput,
        monitor_preroll_live: false,
        monitor_postroll_live: false,
    }
}

#[test]
fn validates_config_and_reports_chinese_errors() {
    let cfg = base_config();
    assert!(cfg.validate().is_ok());

    let bad_sr = PunchTimelineConfig {
        sample_rate_hz: 1_000,
        ..cfg
    };
    assert!(
        bad_sr
            .validate()
            .err()
            .is_some_and(|e| e.to_string().contains("采样率"))
    );

    let bad_range = PunchTimelineConfig {
        punch_in_frame: 192_000,
        punch_out_frame: 192_000,
        ..cfg
    };
    assert!(
        bad_range
            .validate()
            .err()
            .is_some_and(|e| e.to_string().contains("打孔区间无效"))
    );

    let bad_fade = PunchTimelineConfig {
        crossfade_ms: f64::NAN,
        ..cfg
    };
    assert!(
        bad_fade
            .validate()
            .err()
            .is_some_and(|e| e.to_string().contains("交叉淡化"))
    );

    let strict_underflow = PunchTimelineConfig {
        punch_in_frame: 10_000,
        preroll_frames: 20_000,
        boundary_policy: PrerollBoundaryPolicy::StrictReject,
        ..cfg
    };
    assert!(
        strict_underflow
            .compute_window()
            .err()
            .is_some_and(|e| e.to_string().contains("预卷长度"))
    );
}

#[test]
fn window_layout_handles_clamping_and_latency_offset() -> Result<(), PunchSpecError> {
    let cfg = base_config();
    let layout = cfg.compute_window()?;
    assert_eq!(layout.preroll_start_frame, 48_000);
    assert_eq!(layout.count_in_start_frame, 36_000);
    assert_eq!(layout.postroll_end_frame, 216_000);
    assert_eq!(layout.punch_duration_frames(), 96_000);
    assert_eq!(layout.preroll_duration_frames(), 48_000);
    assert_eq!(layout.postroll_duration_frames(), 24_000);
    assert_eq!(layout.capture_start_frame, 96_000 - 1_200 - 256);
    assert_eq!(layout.capture_end_frame, 192_000 + 1_200);
    assert!(!layout.preroll_clamped);
    assert!(!layout.count_in_clamped);

    assert_eq!(layout.classify_frame(40_000), PunchPhase::CountIn);
    assert_eq!(layout.classify_frame(60_000), PunchPhase::PreRoll);
    assert_eq!(layout.classify_frame(100_000), PunchPhase::Recording);
    assert_eq!(layout.classify_frame(200_000), PunchPhase::PostRoll);
    assert_eq!(layout.classify_frame(220_000), PunchPhase::Committed);

    let clamped = PunchTimelineConfig {
        punch_in_frame: 10_000,
        preroll_frames: 20_000,
        count_in_frames: 5_000,
        boundary_policy: PrerollBoundaryPolicy::ClampToZero,
        ..cfg
    }
    .compute_window()?;
    assert_eq!(clamped.preroll_start_frame, 0);
    assert_eq!(clamped.count_in_start_frame, 0);
    assert!(clamped.preroll_clamped);
    assert!(clamped.count_in_clamped);
    Ok(())
}

#[test]
fn monitor_schedule_and_source_resolution() -> Result<(), PunchSpecError> {
    assert_eq!(
        resolve_monitor_source(
            MonitorMode::AutoInput,
            PunchPhase::PreRoll,
            true,
            true,
            false
        ),
        MonitorSource::Blended
    );
    assert_eq!(
        resolve_monitor_source(
            MonitorMode::AutoInput,
            PunchPhase::Recording,
            true,
            false,
            false
        ),
        MonitorSource::LiveInput
    );
    assert_eq!(
        resolve_monitor_source(MonitorMode::Off, PunchPhase::Recording, true, false, false),
        MonitorSource::Muted
    );
    assert_eq!(
        resolve_monitor_source(
            MonitorMode::InputAlways,
            PunchPhase::Idle,
            false,
            false,
            false
        ),
        MonitorSource::Playback
    );

    let mut armed = BTreeSet::new();
    armed.insert(1);
    armed.insert(3);
    let plan = build_monitor_schedule(&base_config(), &[3, 2, 1], &armed)?;
    assert!(plan.skipped_unarmed_tracks.contains(&2));
    assert!(!plan.skipped_unarmed_tracks.contains(&1));
    assert!(
        plan.events
            .windows(2)
            .all(|pair| (pair[0].frame, pair[0].track_id) <= (pair[1].frame, pair[1].track_id))
    );
    assert!(
        plan.events
            .iter()
            .any(|ev| ev.track_id == 1 && ev.kind == TransitionEventKind::SwitchToLiveInput)
    );
    assert!(
        plan.events
            .iter()
            .any(|ev| ev.track_id == 3 && ev.kind == TransitionEventKind::SwitchToPlayback)
    );
    Ok(())
}

#[test]
fn seam_crossfade_clamps_to_segment_bounds() -> Result<(), PunchSpecError> {
    let layout = base_config().compute_window()?;
    let normal = compute_seam_crossfade_plan(&layout, 24_000, 24_000)?;
    assert_eq!(normal.entry_frames, 480);
    assert_eq!(normal.exit_frames, 480);
    assert!(!normal.clamped_entry);
    assert!(!normal.clamped_exit);

    let tight = compute_seam_crossfade_plan(&layout, 120, 200)?;
    assert_eq!(tight.entry_frames, 120);
    assert_eq!(tight.exit_frames, 200);
    assert!(tight.clamped_entry);
    assert!(tight.clamped_exit);

    assert_eq!(
        compute_seam_crossfade_plan(&layout, 0, 200),
        Err(PunchSpecError::InvalidSegmentLength)
    );
    Ok(())
}

#[test]
fn auto_punch_fsm_lifecycle_and_backward_guard() -> Result<(), PunchSpecError> {
    let mut fsm = PunchPrerollFsm::new(base_config())?;
    assert_eq!(fsm.start(36_000).err(), Some(PunchSpecError::NoArmedTrack));

    fsm.set_track_armed(10, true)?;
    let (phase, _) = fsm.start(36_000)?;
    assert_eq!(phase, PunchPhase::CountIn);
    assert_eq!(
        fsm.set_punch_mode(PunchMode::ManualPunch),
        Err(PunchSpecError::ModeSwitchWhileActive)
    );

    let (p_pre, _) = fsm.advance_to(48_000)?;
    assert_eq!(p_pre, PunchPhase::PreRoll);

    let (p_rec, rec_events) = fsm.advance_to(96_000)?;
    assert_eq!(p_rec, PunchPhase::Recording);
    assert!(
        rec_events
            .iter()
            .any(|ev| ev.kind == TransitionEventKind::SwitchToLiveInput)
    );
    assert_eq!(
        fsm.tracks().get(&10).map(|entry| entry.active_source),
        Some(MonitorSource::LiveInput)
    );

    assert!(fsm.advance_to(95_000).is_err());

    let (p_post, post_events) = fsm.advance_to(192_000)?;
    assert_eq!(p_post, PunchPhase::PostRoll);
    assert_eq!(fsm.provisional_segments().len(), 1);
    assert!(
        post_events
            .iter()
            .any(|ev| ev.kind == TransitionEventKind::SwitchToPlayback)
    );

    let (p_done, _) = fsm.advance_to(216_000)?;
    assert_eq!(p_done, PunchPhase::Committed);
    assert_eq!(fsm.committed_segments().len(), 1);
    assert_eq!(fsm.committed_segments()[0].duration_frames(), 96_000);
    assert_eq!(
        fsm.transition_history(),
        &[
            PunchPhase::Idle,
            PunchPhase::CountIn,
            PunchPhase::PreRoll,
            PunchPhase::Recording,
            PunchPhase::PostRoll,
            PunchPhase::Committed,
        ]
    );
    Ok(())
}

#[test]
fn manual_quick_punch_and_abort_rollback_checksum() -> Result<(), PunchSpecError> {
    let cfg = PunchTimelineConfig {
        punch_mode: PunchMode::QuickPunch,
        count_in_frames: 0,
        ..base_config()
    };
    let mut fsm = PunchPrerollFsm::new(cfg)?;
    fsm.set_track_armed(5, true)?;

    let (p_pre, _) = fsm.start(48_000)?;
    assert_eq!(p_pre, PunchPhase::PreRoll);
    let (p_wait, _) = fsm.advance_to(96_000)?;
    assert_eq!(p_wait, PunchPhase::ArmedWaitingPunch);

    let _ = fsm.trigger_punch_in(100_000)?;
    assert_eq!(fsm.phase(), PunchPhase::Recording);
    let _ = fsm.trigger_punch_out(140_000)?;
    assert_eq!(fsm.phase(), PunchPhase::PostRoll);
    let _ = fsm.advance_to(216_000)?;
    assert_eq!(fsm.phase(), PunchPhase::Committed);

    let rev_before = fsm.revision();
    let checksum_before = fsm.state_checksum();
    fsm.reset()?;

    let _ = fsm.start(48_000)?;
    let _ = fsm.trigger_punch_in(70_000)?;
    let _ = fsm.trigger_punch_out(80_000)?;
    assert_eq!(fsm.provisional_segments().len(), 1);

    let report = fsm.abort(AbortReason::AudioUnderrun)?;
    assert_eq!(report.reason.label_zh(), "音频缓冲欠载");
    assert_eq!(report.discarded_segments, 1);
    assert_eq!(report.restored_revision, rev_before);
    assert_eq!(report.restored_checksum, checksum_before);
    assert!(report.checksum_matched);
    assert_eq!(fsm.phase(), PunchPhase::Aborted);
    assert_eq!(fsm.abort_count(), 1);
    assert_eq!(fsm.committed_segments().len(), 1);
    assert!(fsm.provisional_segments().is_empty());
    Ok(())
}

#[test]
fn all_label_helpers_return_chinese() {
    assert_eq!(PunchMode::AutoPunch.label_zh(), "自动打孔录入");
    assert_eq!(PunchMode::ManualPunch.label_zh(), "手动打孔录入");
    assert_eq!(PunchMode::QuickPunch.label_zh(), "快速打孔录入");
    assert_eq!(PunchMode::LoopPunch.label_zh(), "循环打孔录入");
    assert_eq!(PrerollBoundaryPolicy::ClampToZero.label_zh(), "钳位至零点");
    assert_eq!(
        PrerollBoundaryPolicy::StrictReject.label_zh(),
        "越界严格拒绝"
    );
    assert_eq!(MonitorMode::TapeStyle.label_zh(), "磁带机式监听");
    assert_eq!(MonitorMode::LowLatencyDirect.label_zh(), "低延迟直通监听");
    assert_eq!(TransitionEventKind::RollbackSession.label_zh(), "会话回滚");
    assert_eq!(AbortReason::DiskWriteError.label_zh(), "磁盘写入故障");
}
