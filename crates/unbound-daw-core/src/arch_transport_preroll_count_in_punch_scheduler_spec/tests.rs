use super::{
    ArmedTrackState, CountInMode, CountInPattern, PostRollMode, PreRollMode, PunchMode, PunchRange,
    SchedulerCommand, SchedulerError, SchedulerPhase, TempoMap, TempoSegment, TimeSignature,
    TrackMonitorMode, TransportRequest, TransportSchedulerRegistry, build_schedule_plan,
};

fn sample_track(id: &str, armed: bool, mode: TrackMonitorMode, latency: u64) -> ArmedTrackState {
    match ArmedTrackState::new(id, armed, mode, latency, true, 48_000) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "创建测试轨道失败：{err}");
            ArmedTrackState {
                track_id: String::new(),
                armed: false,
                monitor_mode: TrackMonitorMode::Off,
                latency_samples: 0,
                allow_punch_override: false,
            }
        }
    }
}

fn default_tempo_map() -> TempoMap {
    match TempoMap::constant(48_000, 120.0, TimeSignature::common_time()) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "创建默认速度图失败：{err}");
            match TempoMap::constant(48_000, 120.0, TimeSignature::common_time()) {
                Ok(fallback) => fallback,
                Err(_) => loop {},
            }
        }
    }
}

#[test]
fn test_time_signature_and_tempo_map_validation() {
    let bad_ts = TimeSignature::new(0, 4);
    assert_eq!(bad_ts, Err(SchedulerError::InvalidTimeSignature(0, 4)));

    let bad_den = TimeSignature::new(3, 5);
    assert_eq!(bad_den, Err(SchedulerError::InvalidTimeSignature(3, 5)));

    let bad_sr = TempoMap::constant(4_000, 120.0, TimeSignature::common_time());
    assert_eq!(bad_sr, Err(SchedulerError::InvalidSampleRate(4_000)));

    let seg1 = TempoSegment::new(10_000, 120.0, TimeSignature::common_time());
    let seg2 = TempoSegment::new(10_000, 140.0, TimeSignature::common_time());
    if let (Ok(s1), Ok(s2)) = (seg1, seg2) {
        let res = TempoMap::new(48_000, vec![s1, s2]);
        assert_eq!(res, Err(SchedulerError::UnorderedTempoSegments));
    } else {
        assert!(false, "速度段构建应成功");
    }

    let tm = default_tempo_map();
    assert_eq!(tm.samples_for_beats(0, 1), 24_000);
    assert_eq!(tm.samples_for_bars(0, 1), 96_000);
}

#[test]
fn test_count_in_and_preroll_timeline_layout() {
    let tm = default_tempo_map();
    let tracks = vec![sample_track("vocal-1", true, TrackMonitorMode::Auto, 128)];
    let req = TransportRequest {
        record_enabled: true,
        start_sample: 192_000,
        stop_sample: Some(384_000),
        preroll: PreRollMode::Bars(1),
        count_in_bars: 1,
        count_in_mode: CountInMode::OnlyWhenRecording,
        count_in_pattern: CountInPattern::StandardAccent,
        punch_mode: PunchMode::Disabled,
        post_roll: PostRollMode::Beats(2),
        compensate_input_latency: true,
        metronome_during_preroll: true,
        ..TransportRequest::default()
    };

    let plan = match build_schedule_plan(&tm, &req, &tracks) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构建调度计划失败：{err}");
            return;
        }
    };

    assert_eq!(plan.count_in_samples, 96_000);
    assert_eq!(plan.preroll_samples, 96_000);
    assert_eq!(plan.post_roll_samples, 48_000);
    assert_eq!(plan.timeline_start_sample, 0);
    assert_eq!(plan.record_start_sample, Some(192_000));
    assert_eq!(plan.record_capture_start_sample, Some(191_872));
    assert_eq!(plan.phase_at(0), SchedulerPhase::CountIn);
    assert_eq!(plan.phase_at(96_000), SchedulerPhase::PreRoll);
    assert_eq!(plan.phase_at(192_000), SchedulerPhase::PunchInRecording);
    assert_eq!(plan.phase_at(384_000), SchedulerPhase::PostRoll);
    assert_eq!(plan.metronome_events.len(), 8);
    assert!(plan.metronome_events[0].is_accent);
    assert!(!plan.metronome_events[1].is_accent);

    let report = plan.audit();
    assert!(report.passed);
    assert_eq!(report.error_count, 0);
    assert!(plan.render_summary_zh().contains("走带调度摘要"));
}

#[test]
fn test_auto_punch_with_preroll_from_punch_in() {
    let tm = default_tempo_map();
    let tracks = vec![
        sample_track("gtr-1", true, TrackMonitorMode::TapeStyle, 256),
        sample_track("bass-1", false, TrackMonitorMode::InputOnly, 0),
    ];
    let punch = match PunchRange::new(288_000, 384_000, 1_024, 2_048) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "创建穿插录区间失败：{err}");
            return;
        }
    };
    let req = TransportRequest {
        record_enabled: true,
        start_sample: 96_000,
        stop_sample: Some(480_000),
        preroll: PreRollMode::Bars(1),
        count_in_bars: 1,
        count_in_mode: CountInMode::AdaptiveToPunch,
        punch_mode: PunchMode::PrePostRollPunch,
        punch_range: Some(punch),
        post_roll: PostRollMode::Seconds(1.0),
        preroll_from_punch_in: true,
        ..TransportRequest::default()
    };

    let plan = match build_schedule_plan(&tm, &req, &tracks) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构建自动穿插计划失败：{err}");
            return;
        }
    };

    assert_eq!(plan.count_in_samples, 0);
    assert_eq!(plan.playback_anchor_sample, 288_000);
    assert_eq!(plan.timeline_start_sample, 192_000);
    assert_eq!(plan.record_start_sample, Some(288_000));
    assert_eq!(plan.record_end_sample, Some(384_000));
    assert_eq!(plan.record_capture_start_sample, Some(287_744));

    let mon_preroll = plan.active_monitoring_tracks(192_000);
    assert!(!mon_preroll.contains("gtr-1"));
    assert!(mon_preroll.contains("bass-1"));

    let mon_punch = plan.active_monitoring_tracks(288_000);
    assert!(mon_punch.contains("gtr-1"));
    assert!(mon_punch.contains("bass-1"));
}

#[test]
fn test_block_slicer_emits_ordered_sample_accurate_events() {
    let tm = default_tempo_map();
    let tracks = vec![sample_track("vox", true, TrackMonitorMode::Auto, 64)];
    let punch = match PunchRange::new(96_000, 144_000, 512, 512) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "创建穿插录区间失败：{err}");
            return;
        }
    };
    let req = TransportRequest {
        record_enabled: true,
        start_sample: 96_000,
        stop_sample: Some(192_000),
        preroll: PreRollMode::Beats(1),
        count_in_bars: 0,
        punch_mode: PunchMode::ManualRange,
        punch_range: Some(punch),
        compensate_input_latency: true,
        ..TransportRequest::default()
    };

    let plan = match build_schedule_plan(&tm, &req, &tracks) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构建调度计划失败：{err}");
            return;
        }
    };

    let cmds = match plan.slice_block(95_800, 512) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "切片块事件失败：{err}");
            return;
        }
    };

    let mut saw_start_rec = false;
    let mut saw_phase = false;
    let mut saw_click = false;
    for cmd in &cmds {
        match cmd {
            SchedulerCommand::StartRecording {
                offset_in_block,
                crossfade_in_samples,
                latency_compensated_samples,
            } => {
                saw_start_rec = true;
                assert_eq!(*offset_in_block, 136);
                assert_eq!(*crossfade_in_samples, 512);
                assert_eq!(*latency_compensated_samples, 64);
            }
            SchedulerCommand::PhaseTransition {
                offset_in_block,
                from,
                to,
            } => {
                saw_phase = true;
                assert_eq!(*offset_in_block, 200);
                assert_eq!(*from, SchedulerPhase::PreRoll);
                assert_eq!(*to, SchedulerPhase::PunchInRecording);
            }
            SchedulerCommand::MetronomeClick { .. } => {
                saw_click = true;
            }
            SchedulerCommand::StopRecording { .. }
            | SchedulerCommand::UpdateTrackMonitor { .. }
            | SchedulerCommand::LoopJump { .. } => {}
        }
    }
    assert!(saw_start_rec);
    assert!(saw_phase);
    assert!(!saw_click);
}

#[test]
fn test_subdivided_count_in_and_error_guards() {
    let tm = default_tempo_map();
    let tracks = vec![sample_track("keys", true, TrackMonitorMode::Auto, 0)];

    let missing_punch = TransportRequest {
        record_enabled: true,
        punch_mode: PunchMode::ManualRange,
        punch_range: None,
        ..TransportRequest::default()
    };
    assert_eq!(
        build_schedule_plan(&tm, &missing_punch, &tracks),
        Err(SchedulerError::MissingPunchRange)
    );

    let no_armed = vec![sample_track("keys", false, TrackMonitorMode::Off, 0)];
    let rec_req = TransportRequest {
        record_enabled: true,
        ..TransportRequest::default()
    };
    assert_eq!(
        build_schedule_plan(&tm, &rec_req, &no_armed),
        Err(SchedulerError::NoArmedTracksForRecord)
    );

    let bad_cf = PunchRange::new(1000, 1500, 300, 300);
    assert_eq!(bad_cf, Err(SchedulerError::CrossfadeTooLong(600, 500)));

    let sub_req = TransportRequest {
        record_enabled: false,
        start_sample: 96_000,
        count_in_bars: 1,
        count_in_mode: CountInMode::AlwaysOnPlay,
        count_in_pattern: CountInPattern::SubdividedEighths,
        ..TransportRequest::default()
    };
    let plan = match build_schedule_plan(&tm, &sub_req, &tracks) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "细分预备拍构建失败：{err}");
            return;
        }
    };
    assert_eq!(plan.metronome_events.len(), 8);
    assert_eq!(
        plan.metronome_events
            .iter()
            .filter(|e| e.is_subdivision)
            .count(),
        4
    );
}

#[test]
fn test_registry_and_deterministic_fingerprint() {
    let tm = default_tempo_map();
    let tracks = vec![sample_track("drum", true, TrackMonitorMode::Auto, 32)];
    let req = TransportRequest {
        record_enabled: true,
        start_sample: 96_000,
        stop_sample: Some(192_000),
        preroll: PreRollMode::Beats(2),
        count_in_bars: 1,
        ..TransportRequest::default()
    };

    let p1 = match build_schedule_plan(&tm, &req, &tracks) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "计划一构建失败：{err}");
            return;
        }
    };
    let p2 = match build_schedule_plan(&tm, &req, &tracks) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "计划二构建失败：{err}");
            return;
        }
    };
    assert_eq!(p1.fingerprint_fnv1a64, p2.fingerprint_fnv1a64);

    let mut reg = TransportSchedulerRegistry::new();
    assert!(reg.is_empty());
    assert!(reg.insert("默认人声录唱", p1).is_ok());
    assert_eq!(reg.len(), 1);
    assert_eq!(reg.set_pinned("默认人声录唱", true), Ok(()));
    assert_eq!(reg.pinned_names(), vec!["默认人声录唱".to_string()]);
    assert_eq!(reg.preset_names(), vec!["默认人声录唱".to_string()]);
    assert!(reg.remove("默认人声录唱").is_ok());
    assert!(reg.is_empty());
}
