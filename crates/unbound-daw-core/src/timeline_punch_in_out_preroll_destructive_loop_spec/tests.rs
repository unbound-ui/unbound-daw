use super::*;

fn make_tempo(bpm: f64, num: u16, den: u16) -> TempoSpec {
    let ts = TimeSignature::new(num, den).ok().or(None);
    let ts_val = match ts {
        Some(v) => v,
        None => TimeSignature {
            numerator: 4,
            denominator: 4,
        },
    };
    match TempoSpec::new(bpm, ts_val) {
        Ok(v) => v,
        Err(_) => TempoSpec {
            bpm: 120.0,
            time_sig: ts_val,
        },
    }
}

fn make_engine(sr: u32, bpm: f64) -> PunchSessionEngine {
    let tempo = make_tempo(bpm, 4, 4);
    let cfg = SessionConfig::new(SampleRateHz(sr), tempo);
    let cfg_val = match cfg {
        Ok(v) => v,
        Err(_) => SessionConfig {
            sample_rate: SampleRateHz(48_000),
            tempo,
            block_size: 256,
            channel_count: 2,
            bit_depth: 24,
            punch_mode: PunchMode::AutoRange,
            pre_roll: PreRollConfig::default_spec(),
            post_roll: PostRollConfig::default_spec(),
            punch_range: None,
            loop_cycle: None,
            latency: LatencyCompensationSpec::default_spec(),
            monitoring: MonitoringSpec::default_spec(),
            max_undo_snapshots: 32,
        },
    };
    match PunchSessionEngine::new(SessionId(1), cfg_val) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化引擎失败: {}", err);
            loop {}
        }
    }
}

fn make_range(start: u64, end: u64) -> SampleRange {
    match SampleRange::new(SampleFrame(start), SampleFrame(end)) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "创建采样区间失败: {}", err);
            loop {}
        }
    }
}

fn make_region(id: u64, track_id: u64, start: u64, end: u64, locked: bool) -> AudioClipRegion {
    AudioClipRegion {
        id: RegionId(id),
        track_id: TrackId(track_id),
        take_id: None,
        timeline_range: make_range(start, end),
        source_offset: 0,
        gain_db: 0.0,
        fade_in_samples: 64,
        fade_out_samples: 64,
        fade_curve: CrossfadeCurve::EqualPower,
        muted: false,
        locked,
        pass_index: 0,
        is_destructive_slice: false,
        label: format!("Clip-{}", id),
    }
}

#[test]
fn test_sample_frame_and_range_ops() {
    let f = SampleFrame(100);
    assert_eq!(f.as_u64(), 100);
    assert_eq!(f.saturating_add(50), SampleFrame(150));
    assert_eq!(f.saturating_sub(120), SampleFrame(0));
    assert_eq!(f.checked_add(20), Some(SampleFrame(120)));
    assert_eq!(f.checked_sub(101), None);

    let r1 = make_range(100, 500);
    let r2 = make_range(300, 700);
    assert_eq!(r1.len(), 400);
    assert!(!r1.is_empty());
    assert!(r1.contains(SampleFrame(100)));
    assert!(!r1.contains(SampleFrame(500)));
    assert!(r1.contains_inclusive_end(SampleFrame(500)));
    assert!(r1.overlaps(r2));
    assert_eq!(r1.intersection(r2), Some(make_range(300, 500)));
    assert_eq!(r1.shift_left(50), make_range(50, 450));
    assert_eq!(r1.shift_right(100), make_range(200, 600));
    assert_eq!(r1.clamp_to(r2), Some(make_range(300, 500)));
    assert!(SampleRange::new(SampleFrame(500), SampleFrame(500)).is_err());
}

#[test]
fn test_tempo_time_signature_and_beat_position() {
    let ts = TimeSignature::new(4, 4);
    assert!(ts.is_ok());
    assert!(TimeSignature::new(0, 4).is_err());
    assert!(TimeSignature::new(4, 3).is_err());

    let tempo = make_tempo(120.0, 4, 4);
    assert!(TempoSpec::new(10.0, tempo.time_sig).is_err());
    assert!(TempoSpec::new(f64::NAN, tempo.time_sig).is_err());

    let sr = SampleRateHz(48_000);
    assert!(sr.is_standard());
    assert!(!SampleRateHz(32_000).is_standard());
    assert!(SampleRateHz(4_000).validate().is_err());

    let spb_bar = tempo.samples_per_bar(sr);
    let spb_beat = tempo.samples_per_beat(sr);
    assert_eq!(spb_bar, Ok(96_000));
    assert_eq!(spb_beat, Ok(24_000));

    let pos = BeatPosition::new(2, 3, 480, tempo.time_sig);
    assert!(pos.is_ok());
    if let Ok(p) = pos {
        assert_eq!(p.to_sample_frame(tempo, sr), Ok(SampleFrame(156_000)));
    }
    assert!(BeatPosition::new(0, 1, 0, tempo.time_sig).is_err());
    assert!(BeatPosition::new(1, 5, 0, tempo.time_sig).is_err());
    assert!(BeatPosition::new(1, 1, 960, tempo.time_sig).is_err());

    assert_eq!(bars_to_samples(2, tempo, sr), Ok(192_000));
    assert_eq!(samples_to_seconds(48_000, sr), Ok(1.0));
}

#[test]
fn test_enum_labels_and_predicates() {
    assert_eq!(TransportState::Stopped.label_zh(), "已停止");
    assert!(!TransportState::Stopped.is_rolling());
    assert!(TransportState::Recording.is_rolling());
    assert!(TransportState::Recording.is_capturing());
    assert!(!TransportState::Paused.is_rolling());

    assert!(PunchMode::AutoRange.requires_range());
    assert!(!PunchMode::Manual.requires_range());
    assert!(PunchMode::QuickPunch.keeps_preroll_buffer());
    assert_eq!(PunchMode::OnTheFly.label_zh(), "即时动态穿插");

    assert!(LoopRecordMode::DestructiveOverwrite.is_destructive());
    assert!(LoopRecordMode::ReplaceRange.is_destructive());
    assert!(!LoopRecordMode::NonDestructiveTakes.is_destructive());
    assert!(LoopRecordMode::SmartCompLane.stacks_takes());
    assert_eq!(LoopRecordMode::SoundOnSoundOverdub.label_zh(), "叠录保留");

    assert_eq!(InputMonitorMode::AutoInput.label_zh(), "自动输入切换");
    assert_eq!(MonitorSignalSource::BlendedCue.label_zh(), "混合返听");
    assert_eq!(
        BufferOverflowPolicy::ExpandEmergency.label_zh(),
        "应急扩容缓冲"
    );
    assert_eq!(
        DestructivePolicy::AllowWithSnapshot.label_zh(),
        "允许覆盖并保留快照"
    );
    assert_eq!(PunchTransitionPhase::ActiveCapture.label_zh(), "持续录入");
    assert_eq!(CaptureFailureReason::DiskSlow.label_zh(), "磁盘写入过慢");
    assert_eq!(PunchEventKind::LoopWrapped.label_zh(), "循环回绕换轮");
}

#[test]
fn test_crossfade_curves_and_plan() {
    for curve in [
        CrossfadeCurve::Linear,
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::SCurve,
        CrossfadeCurve::Logarithmic,
        CrossfadeCurve::Exponential,
    ] {
        assert!(!curve.label_zh().is_empty());
        let start = curve.evaluate(0.0);
        let end = curve.evaluate(1.0);
        assert!(start.abs() < 1e-6);
        assert!((end - 1.0).abs() < 1e-6);
        let (out_mid, in_mid) = curve.evaluate_pair(0.5);
        assert!(out_mid > 0.0 && in_mid > 0.0);
        if curve == CrossfadeCurve::EqualPower {
            let energy = out_mid * out_mid + in_mid * in_mid;
            assert!((energy - 1.0).abs() < 1e-9);
        }
    }

    let plan = CrossfadePlan {
        in_start: SampleFrame(1_000),
        in_end: SampleFrame(1_256),
        out_start: SampleFrame(4_744),
        out_end: SampleFrame(5_000),
        curve: CrossfadeCurve::EqualPower,
        zero_crossing_adjusted: true,
    };
    assert_eq!(plan.in_len(), 256);
    assert_eq!(plan.out_len(), 256);
    assert_eq!(plan.preview_in_weights(0).len(), 0);
    assert_eq!(plan.preview_in_weights(5).len(), 5);
}

#[test]
fn test_zero_crossing_and_region_split() {
    let wave = [-0.5_f32, -0.2, 0.1, 0.4, 0.2, -0.05, -0.3];
    let zc = find_nearest_zero_crossing(&wave, 2, 3);
    assert_eq!(zc, Some(2));
    assert_eq!(find_nearest_zero_crossing(&[0.5], 0, 2), None);
    assert_eq!(find_nearest_zero_crossing(&wave, 99, 2), None);

    let orig = make_region(10, 1, 1_000, 5_000, false);
    let mut counter = 100_u64;
    let mut next_id = || {
        let id = RegionId(counter);
        counter += 1;
        id
    };
    let pieces = split_region_around_range(&orig, make_range(2_000, 3_000), &mut next_id);
    assert_eq!(pieces.len(), 2);
    assert_eq!(pieces[0].timeline_range, make_range(1_000, 2_000));
    assert_eq!(pieces[1].timeline_range, make_range(3_000, 5_000));
    assert_eq!(pieces[1].source_offset, 2_000);

    let untouched = split_region_around_range(&orig, make_range(6_000, 7_000), &mut next_id);
    assert_eq!(untouched.len(), 1);
}

#[test]
fn test_preroll_ring_buffer_policies() {
    assert!(PreRollRingBuffer::new(0).is_err());
    let mut rb = match PreRollRingBuffer::new(4) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "创建缓冲失败: {}", err);
            loop {}
        }
    };
    assert!(rb.is_empty());
    assert_eq!(rb.capacity(), 4);

    let w1 = rb.push_samples(
        &[1.0, 2.0, 3.0],
        BufferOverflowPolicy::DropOldest,
        TrackId(1),
    );
    assert_eq!(w1, Ok(3));
    assert_eq!(rb.len(), 3);
    assert!((rb.utilization_ratio() - 0.75).abs() < 1e-6);

    let w2 = rb.push_samples(
        &[4.0, 5.0, 6.0],
        BufferOverflowPolicy::DropOldest,
        TrackId(1),
    );
    assert_eq!(w2, Ok(3));
    assert_eq!(rb.overflow_count(), 1);
    assert_eq!(rb.dropped_samples(), 2);
    assert_eq!(rb.read_recent(4), vec![3.0, 4.0, 5.0, 6.0]);

    let abort = rb.push_samples(&[7.0], BufferOverflowPolicy::AbortCapture, TrackId(1));
    assert!(matches!(abort, Err(SpecError::BufferOverflowAbort { .. })));

    let expand = rb.push_samples(
        &[7.0, 8.0, 9.0],
        BufferOverflowPolicy::ExpandEmergency,
        TrackId(1),
    );
    assert_eq!(expand, Ok(3));
    assert!(rb.capacity() >= 8);

    rb.clear();
    assert!(rb.is_empty());
}

#[test]
fn test_config_validation_and_chinese_errors() {
    let tempo = make_tempo(120.0, 4, 4);
    let mut cfg = match SessionConfig::new(SampleRateHz(48_000), tempo) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "创建配置失败: {}", err);
            loop {}
        }
    };
    cfg.block_size = 300;
    assert!(matches!(
        cfg.validate(),
        Err(SpecError::InvalidBlockSize { .. })
    ));
    cfg.block_size = 256;
    cfg.channel_count = 0;
    assert!(matches!(
        cfg.validate(),
        Err(SpecError::InvalidChannelCount { .. })
    ));
    cfg.channel_count = 2;
    cfg.bit_depth = 8;
    assert!(matches!(
        cfg.validate(),
        Err(SpecError::InvalidBitDepth { .. })
    ));
    cfg.bit_depth = 24;
    assert!(cfg.validate().is_ok());

    let bad_pr = PunchRangeSpec {
        enabled: true,
        range: make_range(0, 100),
        guard_margin_samples: 0,
        crossfade_in_samples: 80,
        crossfade_out_samples: 10,
        crossfade_curve: CrossfadeCurve::Linear,
        snap_to_zero_crossing: false,
        zero_crossing_window: 0,
    };
    assert!(bad_pr.validate().is_err());

    let mut bad_lc = LoopCycleSpec::new(make_range(0, 1000));
    bad_lc.record_mode = LoopRecordMode::DestructiveOverwrite;
    bad_lc.destructive_policy = DestructivePolicy::Forbid;
    assert!(matches!(
        bad_lc.validate(),
        Err(SpecError::DestructiveForbidden { .. })
    ));

    let err = SpecError::LatencyExceedsPreRoll {
        latency: 512,
        preroll: 256,
    };
    let text = format!("{}", err);
    assert!(text.contains("E_LATENCY_GT_PREROLL"));
    assert!(text.contains("延迟补偿"));
}

#[test]
fn test_auto_punch_preroll_and_postroll_lifecycle() {
    let mut engine = make_engine(48_000, 120.0);
    assert_eq!(engine.session_id(), SessionId(1));
    assert!(engine.register_track(TrackId(1), "主唱", "In 1").is_ok());
    assert!(engine.register_track(TrackId(1), "重复", "In 1").is_err());
    assert!(engine.arm_track(TrackId(1), true).is_ok());

    let mut pre = PreRollConfig::default_spec();
    pre.count_in_bars = 1;
    pre.duration_bars = 1;
    pre.ring_buffer_samples = 1_024;
    assert!(engine.set_pre_roll(pre).is_ok());

    let mut post = PostRollConfig::default_spec();
    post.duration_bars = 0;
    post.extra_samples = 1_000;
    post.auto_stop_after_post_roll = true;
    engine.set_post_roll(post);

    let mut lat = LatencyCompensationSpec::default_spec();
    lat.round_trip_latency_samples = 200;
    lat.plugin_pdc_samples = 50;
    engine.set_latency_compensation(lat);

    let punch = PunchRangeSpec::new(make_range(100_000, 110_000));
    assert!(engine.set_punch_range(Some(punch)).is_ok());
    assert_eq!(
        engine.compensated_punch_range(),
        Ok(make_range(99_750, 109_750))
    );
    assert_eq!(engine.effective_preroll_samples(), Ok(96_000));
    assert_eq!(engine.effective_postroll_samples(), Ok(1_000));
    assert!(engine.compute_crossfade_plan().is_ok());

    assert!(
        engine
            .push_preroll_audio(TrackId(1), &[0.1, 0.2, 0.3, 0.4])
            .is_ok()
    );
    assert!(engine.begin_transport(SampleFrame(0)).is_ok());
    assert_eq!(engine.transport_state(), TransportState::CountIn);

    let o1 = engine.advance_block(96_000, -12.0, -24.0);
    assert!(o1.is_ok());
    assert_eq!(engine.transport_state(), TransportState::PreRoll);

    let o2 = engine.advance_block(96_000, -10.0, -20.0);
    assert!(o2.is_ok());
    if let Ok(out) = o2 {
        assert!(out.punched_in);
    }
    assert_eq!(engine.transport_state(), TransportState::Recording);
    assert_eq!(
        engine.evaluate_monitor_source(TrackId(1), SampleFrame(100_500)),
        Ok(MonitorSignalSource::LiveInput)
    );

    let o3 = engine.advance_block(10_500, -6.0, -16.0);
    assert!(o3.is_ok());
    if let Ok(out) = o3 {
        assert!(out.punched_out);
        assert_eq!(out.committed_takes.len(), 1);
    }
    assert_eq!(engine.transport_state(), TransportState::PostRoll);

    let o4 = engine.advance_block(2_000, -18.0, -30.0);
    assert!(o4.is_ok());
    assert_eq!(engine.transport_state(), TransportState::Stopped);

    let takes = engine.active_takes_for_track(TrackId(1));
    assert!(takes.is_ok());
    if let Ok(list) = takes {
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].preroll_backfill_samples, 4);
        assert_eq!(list[0].postroll_tail_samples, 1_000);
        assert!(list[0].committed);
    }
    assert!(!engine.events().is_empty());
}

#[test]
fn test_destructive_loop_overwrite_and_snapshot_undo() {
    let mut engine = make_engine(48_000, 120.0);
    assert!(engine.register_track(TrackId(2), "吉他", "In 2").is_ok());
    assert!(engine.arm_track(TrackId(2), true).is_ok());
    assert!(
        engine
            .insert_existing_region(make_region(1, 2, 0, 10_000, false))
            .is_ok()
    );

    let mut pre = PreRollConfig::default_spec();
    pre.enabled = false;
    pre.count_in_bars = 0;
    assert!(engine.set_pre_roll(pre).is_ok());
    let mut post = PostRollConfig::default_spec();
    post.enabled = false;
    engine.set_post_roll(post);
    engine.set_punch_mode(PunchMode::Manual);

    let mut lc = LoopCycleSpec::new(make_range(2_000, 6_000));
    lc.record_mode = LoopRecordMode::DestructiveOverwrite;
    lc.destructive_policy = DestructivePolicy::AllowWithSnapshot;
    lc.max_passes = 2;
    lc.preserve_preroll_on_wrap = false;
    assert!(engine.set_loop_cycle(Some(lc)).is_ok());

    assert!(engine.begin_transport(SampleFrame(2_000)).is_ok());
    assert!(engine.manual_punch_in().is_ok());

    let w1 = engine.advance_block(4_100, -5.0, -14.0);
    assert!(w1.is_ok());
    if let Ok(out) = w1 {
        assert!(out.wrapped_loop);
        assert!(out.punched_out);
        assert!(out.punched_in);
        assert_eq!(out.loop_pass, 2);
    }
    assert!(engine.total_overwritten_samples() > 0);
    assert!(engine.snapshot_count() >= 1);

    let w2 = engine.advance_block(4_100, -4.0, -12.0);
    assert!(w2.is_ok());
    if let Ok(out) = w2 {
        assert!(out.wrapped_loop);
        assert_eq!(out.transport_state, TransportState::Stopped);
    }

    let regions_after = engine.timeline_regions_for_track(TrackId(2));
    assert!(regions_after.is_ok());
    if let Ok(list) = regions_after {
        assert!(list.iter().any(|r| r.is_destructive_slice));
    }

    let undo1 = engine.undo_last_destructive_snapshot();
    assert!(undo1.is_ok());
    let undo2 = engine.undo_last_destructive_snapshot();
    assert!(undo2.is_ok());
    let restored = engine.timeline_regions_for_track(TrackId(2));
    assert!(restored.is_ok());
    if let Ok(list) = restored {
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, RegionId(1));
        assert_eq!(list[0].timeline_range, make_range(0, 10_000));
    }
    assert!(matches!(
        engine.undo_last_destructive_snapshot(),
        Err(SpecError::EmptySnapshotStack)
    ));
}

#[test]
fn test_locked_region_and_comp_selection_and_audit() {
    let mut engine = make_engine(48_000, 120.0);
    assert!(engine.register_track(TrackId(3), "贝斯", "In 3").is_ok());
    assert!(engine.arm_track(TrackId(3), true).is_ok());
    assert!(
        engine
            .set_track_monitor_mode(TrackId(3), InputMonitorMode::TapeMachineStyle)
            .is_ok()
    );
    assert!(
        engine
            .insert_existing_region(make_region(9, 3, 1_000, 5_000, true))
            .is_ok()
    );

    let mut pre = PreRollConfig::default_spec();
    pre.enabled = false;
    pre.count_in_bars = 0;
    assert!(engine.set_pre_roll(pre).is_ok());
    engine.set_punch_mode(PunchMode::Manual);

    let mut lc = LoopCycleSpec::new(make_range(2_000, 4_000));
    lc.record_mode = LoopRecordMode::ReplaceRange;
    lc.destructive_policy = DestructivePolicy::AllowWithSnapshot;
    assert!(engine.set_loop_cycle(Some(lc)).is_ok());
    assert!(engine.begin_transport(SampleFrame(2_000)).is_ok());
    assert!(matches!(
        engine.manual_punch_in(),
        Err(SpecError::RegionLocked { .. })
    ));
    assert!(
        engine
            .abort_capture(CaptureFailureReason::CancelledByUser)
            .is_ok()
    );

    let mut lc_nd = LoopCycleSpec::new(make_range(2_000, 4_000));
    lc_nd.record_mode = LoopRecordMode::NonDestructiveTakes;
    assert!(engine.set_loop_cycle(Some(lc_nd)).is_ok());
    assert!(engine.begin_transport(SampleFrame(2_000)).is_ok());
    assert!(engine.manual_punch_in().is_ok());
    assert!(engine.advance_block(1_000, -8.0, -18.0).is_ok());
    let out1 = engine.manual_punch_out();
    assert!(out1.is_ok());
    let take_id = match out1 {
        Ok(list) => list[0],
        Err(_) => TakeId(0),
    };
    assert!(engine.stop_transport().is_ok());

    let comp = engine.apply_comp_selection(
        TrackId(3),
        vec![CompSelection {
            take_id,
            range: make_range(2_000, 2_800),
            crossfade_samples: 64,
            curve: CrossfadeCurve::SCurve,
        }],
    );
    assert!(comp.is_ok());

    let overlap_comp = engine.apply_comp_selection(
        TrackId(3),
        vec![
            CompSelection {
                take_id,
                range: make_range(2_000, 2_600),
                crossfade_samples: 32,
                curve: CrossfadeCurve::Linear,
            },
            CompSelection {
                take_id,
                range: make_range(2_400, 2_900),
                crossfade_samples: 32,
                curve: CrossfadeCurve::Linear,
            },
        ],
    );
    assert!(matches!(
        overlap_comp,
        Err(SpecError::CompSelectionOverlap { .. })
    ));

    let report = engine.build_audit_report();
    assert!(report.valid);
    assert_eq!(report.total_takes, 1);
    assert_eq!(report.armed_track_count, 1);

    let summary = engine.export_state_summary();
    assert_eq!(summary.get("session_id").map(String::as_str), Some("1"));
    assert_eq!(summary.get("total_takes").map(String::as_str), Some("1"));
}

#[test]
fn test_monitor_sources_and_short_tail_discard() {
    let mut engine = make_engine(48_000, 120.0);
    assert!(engine.register_track(TrackId(4), "钢琴", "In 4").is_ok());
    assert!(engine.arm_track(TrackId(4), true).is_ok());
    assert!(
        engine
            .set_track_monitor_mode(TrackId(4), InputMonitorMode::Off)
            .is_ok()
    );
    assert_eq!(
        engine.evaluate_monitor_source(TrackId(4), SampleFrame(0)),
        Ok(MonitorSignalSource::Muted)
    );
    assert!(
        engine
            .set_track_monitor_mode(TrackId(4), InputMonitorMode::AlwaysOn)
            .is_ok()
    );
    assert_eq!(
        engine.evaluate_monitor_source(TrackId(4), SampleFrame(0)),
        Ok(MonitorSignalSource::LiveInput)
    );
    assert!(
        engine
            .set_track_monitor_mode(TrackId(4), InputMonitorMode::AutoInput)
            .is_ok()
    );
    assert!(engine.arm_track(TrackId(4), false).is_ok());
    assert_eq!(
        engine.evaluate_monitor_source(TrackId(4), SampleFrame(0)),
        Ok(MonitorSignalSource::TimelinePlayback)
    );
    assert!(engine.arm_track(TrackId(4), true).is_ok());

    let mut pre = PreRollConfig::default_spec();
    pre.enabled = false;
    pre.count_in_bars = 0;
    assert!(engine.set_pre_roll(pre).is_ok());
    engine.set_punch_mode(PunchMode::Manual);
    let mut lc = LoopCycleSpec::new(make_range(0, 10_000));
    lc.discard_short_tail_ratio = 0.25;
    lc.max_passes = 4;
    assert!(engine.set_loop_cycle(Some(lc)).is_ok());
    assert!(engine.begin_transport(SampleFrame(0)).is_ok());
    assert!(engine.manual_punch_in().is_ok());
    assert!(engine.advance_block(10_000, -7.0, -15.0).is_ok());
    assert!(engine.advance_block(100, -7.0, -15.0).is_ok());
    let stopped = engine.stop_transport();
    assert_eq!(stopped, Ok(Vec::new()));
    let all_takes = engine.active_takes_for_track(TrackId(4));
    assert!(all_takes.is_ok());
    if let Ok(list) = all_takes {
        assert_eq!(list.len(), 1);
        assert!(!list[0].discarded);
        assert!(list[0].committed);
    }
}
