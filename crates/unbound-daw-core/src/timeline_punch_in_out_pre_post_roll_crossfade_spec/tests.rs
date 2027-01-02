use super::*;
use std::collections::BTreeSet;

fn default_grid() -> MusicalTempoGrid {
    MusicalTempoGrid {
        sample_rate_hz: 48_000,
        bpm: 120.0,
        beats_per_bar: 4,
        beat_unit: 4,
    }
}

fn make_snapshot(
    take_index: u32,
    loop_round: u32,
    timeline: ResolvedPunchTimeline,
    schedule: PunchCrossfadeSchedule,
    status: TakeStatus,
    label: &str,
) -> PunchTakeSnapshot {
    let mut tags = BTreeSet::new();
    tags.insert(format!("round-{}", loop_round));
    PunchTakeSnapshot {
        take_index,
        loop_round,
        timeline,
        crossfade_schedule: schedule,
        monitor_mode: MonitorMode::AutoInput,
        status,
        label: label.to_string(),
        tags,
    }
}

#[test]
fn test_tempo_grid_validation_and_conversions() {
    assert!(MusicalTempoGrid::new(0, 120.0, 4, 4).is_err());
    assert!(MusicalTempoGrid::new(48_000, 0.0, 4, 4).is_err());
    assert!(MusicalTempoGrid::new(48_000, f64::NAN, 4, 4).is_err());
    assert!(MusicalTempoGrid::new(48_000, 120.0, 0, 4).is_err());
    assert!(MusicalTempoGrid::new(48_000, 120.0, 4, 3).is_err());

    let grid = default_grid();
    assert!((grid.samples_per_beat() - 24_000.0).abs() < 1e-6);
    assert!((grid.samples_per_bar() - 96_000.0).abs() < 1e-6);
    assert_eq!(grid.ms_to_samples(10.0), Ok(480));
    assert!((grid.samples_to_ms(480) - 10.0).abs() < 1e-6);
}

#[test]
fn test_resolve_punch_timeline_bars_and_zero_clamping() {
    let grid = default_grid();
    let spec = match PunchWindowSpec::new(
        48_000,
        192_000,
        RollDuration::Bars(1.0),
        RollDuration::Bars(0.5),
        Some(220_000),
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };

    let resolved = match ResolvedPunchTimeline::resolve(&spec, &grid) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };

    assert_eq!(resolved.transport_start_sample, 0);
    assert!(resolved.pre_roll_clamped_to_zero);
    assert_eq!(resolved.effective_pre_roll_samples, 48_000);
    assert_eq!(resolved.requested_pre_roll_samples, 96_000);
    assert_eq!(resolved.transport_end_sample, 220_000);
    assert!(resolved.post_roll_clamped_to_end);
    assert_eq!(resolved.effective_post_roll_samples, 28_000);
    assert_eq!(resolved.punch_length_samples, 144_000);

    assert_eq!(resolved.phase_at(0), RollPhase::PreRoll);
    assert_eq!(resolved.phase_at(48_000), RollPhase::Recording);
    assert_eq!(resolved.phase_at(192_000), RollPhase::PostRoll);
    assert_eq!(resolved.phase_at(220_000), RollPhase::Stopped);
}

#[test]
fn test_invalid_punch_range_and_roll_duration_errors_in_chinese() {
    let grid = default_grid();
    let err = PunchWindowSpec::new(
        10_000,
        10_000,
        RollDuration::Samples(0),
        RollDuration::Samples(0),
        None,
    );
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("插录区间无效"));
    }

    let neg_bars = PunchWindowSpec {
        punch_in_sample: 10_000,
        punch_out_sample: 20_000,
        pre_roll: RollDuration::Bars(-1.0),
        post_roll: RollDuration::Samples(0),
        timeline_end_sample: None,
    };
    let res = ResolvedPunchTimeline::resolve(&neg_bars, &grid);
    assert!(res.is_err());
    if let Err(e) = res {
        assert!(e.to_string().contains("预卷时长无效"));
    }
}

#[test]
fn test_monitor_state_machine_all_modes() {
    let grid = default_grid();
    let spec = match PunchWindowSpec::new(
        100_000,
        200_000,
        RollDuration::Samples(40_000),
        RollDuration::Samples(40_000),
        None,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    let timeline = match ResolvedPunchTimeline::resolve(&spec, &grid) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };

    let mut auto = MonitorStateMachine::new(MonitorMode::AutoInput);
    let stopped_armed = auto.evaluate_at_sample(&timeline, 0, false, true, false);
    assert_eq!(stopped_armed.next_source, MonitorSignalSource::LiveInput);

    let pre = auto.evaluate_at_sample(&timeline, 70_000, true, true, false);
    assert_eq!(pre.next_phase, RollPhase::PreRoll);
    assert_eq!(pre.next_source, MonitorSignalSource::TrackPlayback);
    assert!(pre.source_switched);

    let rec = auto.evaluate_at_sample(&timeline, 150_000, true, true, false);
    assert_eq!(rec.next_phase, RollPhase::Recording);
    assert_eq!(rec.next_source, MonitorSignalSource::LiveInput);
    assert!(rec.source_switched);

    let post = auto.evaluate_at_sample(&timeline, 210_000, true, true, false);
    assert_eq!(post.next_phase, RollPhase::PostRoll);
    assert_eq!(post.next_source, MonitorSignalSource::TrackPlayback);

    let mut tape = MonitorStateMachine::new(MonitorMode::TapeMachine);
    let tape_stopped = tape.evaluate_at_sample(&timeline, 0, false, true, false);
    assert_eq!(tape_stopped.next_source, MonitorSignalSource::TrackPlayback);
    let tape_rec = tape.evaluate_at_sample(&timeline, 150_000, true, true, false);
    assert_eq!(tape_rec.next_source, MonitorSignalSource::LiveInput);

    let mut input_only = MonitorStateMachine::new(MonitorMode::InputOnly);
    let io_pre = input_only.evaluate_at_sample(&timeline, 70_000, true, false, false);
    assert_eq!(io_pre.next_source, MonitorSignalSource::LiveInput);
    let io_post = input_only.evaluate_at_sample(&timeline, 210_000, true, false, false);
    assert_eq!(io_post.next_source, MonitorSignalSource::LiveInput);
}

#[test]
fn test_zero_crossing_and_crossfade_scheduling() {
    let grid = default_grid();
    let spec = match PunchWindowSpec::new(
        50_000,
        100_000,
        RollDuration::Samples(10_000),
        RollDuration::Samples(10_000),
        Some(120_000),
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    let timeline = match ResolvedPunchTimeline::resolve(&spec, &grid) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };

    assert!(
        CrossfadeConfig::new(
            1.5,
            CrossfadeAlignment::Symmetric,
            CrossfadeCurve::EqualPower,
            32
        )
        .is_err()
    );
    assert!(
        CrossfadeConfig::new(
            25.0,
            CrossfadeAlignment::Symmetric,
            CrossfadeCurve::EqualPower,
            32
        )
        .is_err()
    );

    let cfg = match CrossfadeConfig::new(
        10.0,
        CrossfadeAlignment::Symmetric,
        CrossfadeCurve::EqualPower,
        8,
    ) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };

    let probe_in = [-0.5_f32, -0.3, -0.1, 0.2, 0.4, 0.6];
    let probe_out = [0.6_f32, 0.4, 0.0, -0.2, -0.4];
    let found_in = find_nearest_zero_crossing(&probe_in, 2, 4);
    assert_eq!(found_in, Some(3));
    let found_out = find_nearest_zero_crossing(&probe_out, 3, 4);
    assert_eq!(found_out, Some(2));

    let schedule = match schedule_boundary_crossfades(
        &timeline,
        &grid,
        &cfg,
        Some((&probe_in, 2)),
        Some((&probe_out, 3)),
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };

    assert_eq!(schedule.punch_in_fade.zero_crossing_offset_samples, 1);
    assert_eq!(schedule.punch_in_fade.snapped_sample, 50_001);
    assert_eq!(schedule.punch_in_fade.duration_samples, 480);
    assert_eq!(schedule.punch_in_fade.start_sample, 49_761);
    assert_eq!(schedule.punch_in_fade.end_sample, 50_241);

    assert_eq!(schedule.punch_out_fade.zero_crossing_offset_samples, -1);
    assert_eq!(schedule.punch_out_fade.snapped_sample, 99_999);

    let mid = schedule.punch_in_fade.start_sample + 240;
    if let Some((out_g, in_g)) = schedule.punch_in_fade.gains_at(mid) {
        assert!(((out_g * out_g + in_g * in_g) - 1.0).abs() < 1e-6);
    } else {
        assert!(false, "淡变中点应返回有效增益");
    }

    let pre_cfg = match CrossfadeConfig::new(
        5.0,
        CrossfadeAlignment::PreBoundary,
        CrossfadeCurve::RaisedCosine,
        0,
    ) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    let pre_sched = match schedule_boundary_crossfades(&timeline, &grid, &pre_cfg, None, None) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert_eq!(pre_sched.punch_in_fade.end_sample, 50_000);
    assert_eq!(pre_sched.punch_in_fade.duration_samples, 240);
}

#[test]
fn test_loop_punch_ledger_snapshot_retention_and_activation() {
    let grid = default_grid();
    let spec = match PunchWindowSpec::new(
        10_000,
        30_000,
        RollDuration::Samples(2_000),
        RollDuration::Samples(2_000),
        None,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    let timeline = match ResolvedPunchTimeline::resolve(&spec, &grid) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    let cfg = match CrossfadeConfig::new(
        4.0,
        CrossfadeAlignment::Symmetric,
        CrossfadeCurve::Linear,
        0,
    ) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    let sched = match schedule_boundary_crossfades(&timeline, &grid, &cfg, None, None) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };

    assert!(LoopPunchLedger::new(0).is_err());
    let mut ledger = match LoopPunchLedger::new(2) {
        Ok(l) => l,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };

    let t1 = make_snapshot(1, 1, timeline, sched, TakeStatus::Active, "主唱第一轮");
    let t2 = make_snapshot(2, 2, timeline, sched, TakeStatus::Active, "主唱第二轮");
    let t3 = make_snapshot(3, 3, timeline, sched, TakeStatus::Active, "主唱第三轮");

    assert_eq!(ledger.record_snapshot(t1), Ok(None));
    assert_eq!(ledger.record_snapshot(t2), Ok(None));
    assert_eq!(ledger.active_take_index(), Some(2));
    assert_eq!(ledger.record_snapshot(t3), Ok(Some(1)));
    assert_eq!(ledger.len(), 2);
    assert_eq!(ledger.active_take_index(), Some(3));
    assert!(ledger.snapshot(1).is_none());

    assert_eq!(ledger.activate_take(2), Ok(()));
    assert_eq!(ledger.active_take_index(), Some(2));
    if let Some(snap3) = ledger.snapshot(3) {
        assert_eq!(snap3.status, TakeStatus::Archived);
    } else {
        assert!(false, "快照 3 应仍被保留");
    }

    let grouped = ledger.snapshots_by_round();
    assert_eq!(grouped.get(&2), Some(&vec![2]));
    assert_eq!(grouped.get(&3), Some(&vec![3]));
}
