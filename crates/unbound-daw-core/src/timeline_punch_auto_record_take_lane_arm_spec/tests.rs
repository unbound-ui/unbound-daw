use super::{
    AutoPunchCoordinator, AutoPunchError, InputMonitorMode, MonitorSwitchTrigger, PunchState,
    PunchWindowSpec, TakeLanePolicy, TrackId, effective_input_monitor,
};

fn build_sample_window() -> PunchWindowSpec {
    let mut window = PunchWindowSpec::new(960, 2880, 9600);
    window.pre_roll_ticks = 480;
    window.post_roll_ticks = 480;
    window
}

#[test]
fn window_validation_rejects_invalid_bounds() {
    let equal_bounds = PunchWindowSpec::new(960, 960, 9600);
    assert_eq!(
        equal_bounds.validate(),
        Err(AutoPunchError::InvalidPunchRange {
            punch_in: 960,
            punch_out: 960,
        })
    );

    let too_short = PunchWindowSpec::new(960, 1000, 9600);
    assert_eq!(
        too_short.validate(),
        Err(AutoPunchError::PunchRangeTooShort {
            duration_ticks: 40,
            min_duration_ticks: 120,
        })
    );

    let exceeds = PunchWindowSpec::new(960, 10000, 9600);
    assert_eq!(
        exceeds.validate(),
        Err(AutoPunchError::PunchOutExceedsTimeline {
            punch_out: 10000,
            timeline_end: 9600,
        })
    );

    let mut bad_pre = build_sample_window();
    bad_pre.pre_roll_ticks = bad_pre.max_roll_ticks + 1;
    assert_eq!(
        bad_pre.validate(),
        Err(AutoPunchError::InvalidPreRoll {
            pre_roll_ticks: bad_pre.max_roll_ticks + 1,
            max_pre_roll_ticks: bad_pre.max_roll_ticks,
        })
    );

    let mut bad_post = build_sample_window();
    bad_post.post_roll_ticks = bad_post.max_roll_ticks + 1;
    assert_eq!(
        bad_post.validate(),
        Err(AutoPunchError::InvalidPostRoll {
            post_roll_ticks: bad_post.max_roll_ticks + 1,
            max_post_roll_ticks: bad_post.max_roll_ticks,
        })
    );
}

#[test]
fn window_roll_boundaries_handle_overflow_and_underflow() {
    let mut window = PunchWindowSpec::new(100, 500, 600);
    window.pre_roll_ticks = 200;
    assert_eq!(
        window.pre_roll_start_tick(),
        Err(AutoPunchError::TickUnderflow)
    );

    let mut overflow_window = PunchWindowSpec::new(100, u64::MAX - 10, u64::MAX);
    overflow_window.post_roll_ticks = 100;
    assert_eq!(
        overflow_window.post_roll_end_tick(),
        Err(AutoPunchError::TickOverflow)
    );

    let clamped = PunchWindowSpec {
        punch_in_tick: 480,
        punch_out_tick: 900,
        pre_roll_ticks: 240,
        post_roll_ticks: 500,
        min_punch_duration_ticks: 120,
        max_roll_ticks: 1000,
        timeline_end_tick: 1000,
    };
    assert_eq!(clamped.pre_roll_start_tick(), Ok(240));
    assert_eq!(clamped.post_roll_end_tick(), Ok(1000));
    assert_eq!(clamped.duration_ticks(), 420);
}

#[test]
fn auto_punch_creates_new_take_lane_per_pass_and_switches_monitor() {
    let mut coordinator = match AutoPunchCoordinator::new(build_sample_window()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    let track_id = TrackId(1);
    assert!(
        coordinator
            .register_track(
                track_id,
                String::from("主唱"),
                TakeLanePolicy::CreateNewLanePerPass,
                InputMonitorMode::Auto,
            )
            .is_ok()
    );

    let arm_res = match coordinator.set_track_arm(track_id, true) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "武装失败：{err}");
            return;
        }
    };
    assert_eq!(arm_res.state, PunchState::ArmedIdle);
    assert!(arm_res.input_live);

    let start_res = match coordinator.start_transport(480) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "启动失败：{err}");
            return;
        }
    };
    assert_eq!(start_res.len(), 1);
    assert_eq!(start_res[0].state, PunchState::PreRoll);
    assert!(!start_res[0].input_live);

    let enter_res = match coordinator.advance_playhead(960) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "进入穿入点失败：{err}");
            return;
        }
    };
    assert_eq!(enter_res[0].state, PunchState::Recording);
    assert!(enter_res[0].input_live);
    let first_lane = enter_res[0].created_lane_id;
    assert!(first_lane.is_some());

    let exit_res = match coordinator.advance_playhead(2880) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "离开穿出点失败：{err}");
            return;
        }
    };
    assert_eq!(exit_res[0].state, PunchState::PostRoll);
    assert!(!exit_res[0].input_live);

    assert!(coordinator.stop_transport().is_ok());
    assert!(coordinator.start_transport(480).is_ok());
    let second_enter = match coordinator.advance_playhead(1200) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "第二次穿入失败：{err}");
            return;
        }
    };
    assert_eq!(second_enter[0].state, PunchState::Recording);
    let second_lane = second_enter[0].created_lane_id;
    assert!(second_lane.is_some());
    assert_ne!(first_lane, second_lane);

    let Some(track) = coordinator.track(track_id) else {
        assert!(false, "找不到轨道状态");
        return;
    };
    assert_eq!(track.take_lanes.len(), 2);
    if let (Some(l1), Some(l2)) = (first_lane, second_lane) {
        assert_eq!(track.take_lanes.get(&l1).map(|r| r.active), Some(false));
        assert_eq!(track.take_lanes.get(&l2).map(|r| r.active), Some(true));
    }

    let logs = coordinator.monitor_logs();
    assert!(
        logs.iter()
            .any(|entry| entry.trigger == MonitorSwitchTrigger::PunchInEntered)
    );
    assert!(
        logs.iter()
            .any(|entry| entry.trigger == MonitorSwitchTrigger::PunchOutExited)
    );
}

#[test]
fn overwrite_and_append_policies_reuse_active_lane() {
    let mut coordinator = match AutoPunchCoordinator::new(build_sample_window()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    let overwrite_id = TrackId(10);
    let append_id = TrackId(20);
    assert!(
        coordinator
            .register_track(
                overwrite_id,
                String::from("吉他覆盖"),
                TakeLanePolicy::OverwriteExistingRange,
                InputMonitorMode::TapeStyle,
            )
            .is_ok()
    );
    assert!(
        coordinator
            .register_track(
                append_id,
                String::from("贝斯追加"),
                TakeLanePolicy::AppendToActiveLane,
                InputMonitorMode::InputOnly,
            )
            .is_ok()
    );
    assert!(coordinator.set_track_arm(overwrite_id, true).is_ok());
    assert!(coordinator.set_track_arm(append_id, true).is_ok());

    assert!(coordinator.start_transport(0).is_ok());
    assert!(coordinator.advance_playhead(960).is_ok());
    assert!(coordinator.stop_transport().is_ok());

    let mut wider = build_sample_window();
    wider.punch_out_tick = 3600;
    let rev = coordinator.revision();
    assert!(coordinator.set_window(wider, rev).is_ok());

    assert!(coordinator.start_transport(0).is_ok());
    assert!(coordinator.advance_playhead(1000).is_ok());
    assert!(coordinator.stop_transport().is_ok());

    let Some(ow) = coordinator.track(overwrite_id) else {
        assert!(false, "找不到覆盖轨道");
        return;
    };
    assert_eq!(ow.take_lanes.len(), 1);
    let Some(ow_lane) = ow.active_lane_id.and_then(|id| ow.take_lanes.get(&id)) else {
        assert!(false, "找不到覆盖层");
        return;
    };
    assert_eq!(ow_lane.punch_out_tick, 3600);

    let Some(ap) = coordinator.track(append_id) else {
        assert!(false, "找不到追加轨道");
        return;
    };
    assert_eq!(ap.take_lanes.len(), 1);
    let Some(ap_lane) = ap.active_lane_id.and_then(|id| ap.take_lanes.get(&id)) else {
        assert!(false, "找不到追加层");
        return;
    };
    assert_eq!(ap_lane.punch_out_tick, 3600);
}

#[test]
fn protected_track_and_take_lane_limit_are_enforced() {
    let mut coordinator = match AutoPunchCoordinator::new(build_sample_window()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    let track_id = TrackId(2);
    assert!(
        coordinator
            .register_track(
                track_id,
                String::from("鼓组"),
                TakeLanePolicy::CreateNewLanePerPass,
                InputMonitorMode::Auto,
            )
            .is_ok()
    );
    assert!(
        coordinator
            .set_track_protection(track_id, true, false)
            .is_ok()
    );
    assert_eq!(
        coordinator.set_track_arm(track_id, true),
        Err(AutoPunchError::TrackProtected(track_id))
    );

    assert!(
        coordinator
            .set_track_protection(track_id, false, false)
            .is_ok()
    );
    assert!(coordinator.set_track_max_take_lanes(track_id, 1).is_ok());
    assert!(coordinator.set_track_arm(track_id, true).is_ok());

    assert!(coordinator.start_transport(0).is_ok());
    assert!(coordinator.advance_playhead(1000).is_ok());
    assert!(coordinator.stop_transport().is_ok());

    assert!(coordinator.start_transport(0).is_ok());
    assert_eq!(
        coordinator.advance_playhead(1000),
        Err(AutoPunchError::TakeLaneLimitReached {
            track_id,
            max_lanes: 1,
        })
    );
}

#[test]
fn manual_monitor_lock_blocks_auto_switch_and_error_messages_are_chinese() {
    let mut coordinator = match AutoPunchCoordinator::new(build_sample_window()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    let track_id = TrackId(3);
    assert!(
        coordinator
            .register_track(
                track_id,
                String::from("合成器"),
                TakeLanePolicy::CreateNewLanePerPass,
                InputMonitorMode::Auto,
            )
            .is_ok()
    );
    assert!(
        coordinator
            .set_monitor_mode(track_id, InputMonitorMode::Off, true)
            .is_ok()
    );
    let err = coordinator.apply_auto_monitor_switch(track_id, InputMonitorMode::Auto);
    assert_eq!(err, Err(AutoPunchError::ManualMonitorLocked(track_id)));
    if let Err(detail) = err {
        assert!(detail.to_string().contains("手动锁定"));
    }

    assert!(coordinator.clear_manual_monitor_lock(track_id).is_ok());
    assert!(
        coordinator
            .apply_auto_monitor_switch(track_id, InputMonitorMode::Auto)
            .is_ok()
    );

    assert!(!effective_input_monitor(
        InputMonitorMode::Off,
        true,
        PunchState::Recording,
        true
    ));
    assert!(effective_input_monitor(
        InputMonitorMode::InputOnly,
        true,
        PunchState::PreRoll,
        true
    ));
    assert!(!effective_input_monitor(
        InputMonitorMode::InputOnly,
        false,
        PunchState::Recording,
        true
    ));
    assert!(!effective_input_monitor(
        InputMonitorMode::Auto,
        true,
        PunchState::PreRoll,
        true
    ));
    assert!(effective_input_monitor(
        InputMonitorMode::Auto,
        true,
        PunchState::ArmedIdle,
        false
    ));
}
