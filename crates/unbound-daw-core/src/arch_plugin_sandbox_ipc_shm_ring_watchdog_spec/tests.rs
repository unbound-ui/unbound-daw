use super::*;

fn sample_layout(id: &str) -> ShmRingLayoutSpec {
    match ShmRingLayoutSpec::new(id, RingChannelKind::AudioOutput, 64, 512, 128, 48, 64) {
        Ok(layout) => layout,
        Err(err) => {
            assert!(false, "构建测试布局失败: {err}");
            ShmRingLayoutSpec {
                channel_id: String::new(),
                kind: RingChannelKind::AudioOutput,
                slot_count: 4,
                slot_payload_bytes: 64,
                header_bytes: 64,
                max_in_flight_slots: 2,
                alignment_bytes: 64,
            }
        }
    }
}

fn sample_snapshot(
    write_index: u64,
    read_index: u64,
    dropped_frames: u64,
    overrun_count: u64,
    underrun_count: u64,
    last_heartbeat_ms: u64,
    sequence_epoch: u64,
) -> RingCursorSnapshot {
    RingCursorSnapshot {
        write_index,
        read_index,
        dropped_frames,
        overrun_count,
        underrun_count,
        last_heartbeat_ms,
        sequence_epoch,
    }
}

#[test]
fn layout_validation_and_size_calculation() {
    let layout = sample_layout("plugin.eq.out");
    assert!(layout.is_power_of_two_slots());
    assert_eq!(layout.total_data_bytes(), Ok(32_768));
    assert_eq!(layout.total_region_bytes(), Ok(32_896));
    assert_eq!(layout.kind.label_zh(), "音频输出");

    assert_eq!(
        ShmRingLayoutSpec::new("  bad  ", RingChannelKind::AudioInput, 64, 512, 128, 48, 64),
        Err(WatchdogError::InvalidChannelId)
    );
    assert_eq!(
        ShmRingLayoutSpec::new("c1", RingChannelKind::AudioInput, 60, 512, 128, 48, 64),
        Err(WatchdogError::InvalidSlotCount(60))
    );
    assert_eq!(
        ShmRingLayoutSpec::new("c1", RingChannelKind::AudioInput, 64, 500, 128, 48, 64),
        Err(WatchdogError::InvalidSlotPayload(500))
    );
    assert_eq!(
        ShmRingLayoutSpec::new("c1", RingChannelKind::AudioInput, 64, 512, 128, 48, 48),
        Err(WatchdogError::InvalidAlignment(48))
    );
    assert_eq!(
        ShmRingLayoutSpec::new("c1", RingChannelKind::AudioInput, 64, 512, 32, 48, 64),
        Err(WatchdogError::InvalidHeaderSize(32))
    );
    assert_eq!(
        ShmRingLayoutSpec::new("c1", RingChannelKind::AudioInput, 64, 512, 128, 64, 64),
        Err(WatchdogError::InvalidInFlightLimit(64, 64))
    );
}

#[test]
fn cursor_snapshot_metrics_and_errors() {
    let snap = sample_snapshot(32, 16, 2, 1, 0, 1_000, 0);
    assert_eq!(snap.available_to_read(), Ok(16));
    assert_eq!(snap.available_to_write(64), Ok(48));
    assert_eq!(snap.fill_ratio_ppm(64), Ok(250_000));

    let bad_order = sample_snapshot(10, 20, 0, 0, 0, 1_000, 0);
    assert!(matches!(
        bad_order.available_to_read(),
        Err(WatchdogError::CursorRollback(_, 20, 10))
    ));

    let overflow = sample_snapshot(100, 10, 0, 0, 0, 1_000, 0);
    assert_eq!(
        overflow.available_to_write(64),
        Err(WatchdogError::SlotCapacityExceeded(90, 64))
    );
}

#[test]
fn policy_validation_rejects_zero_values() {
    let mut policy = WatchdogPolicy::default_realtime();
    assert!(policy.validate().is_ok());

    policy.stall_timeout_ms = 0;
    assert!(matches!(
        policy.validate(),
        Err(WatchdogError::InvalidPolicyTimeout("stall_timeout_ms", 0))
    ));

    policy = WatchdogPolicy::default_realtime();
    policy.warning_fill_ppm = 1_000_001;
    assert_eq!(
        policy.validate(),
        Err(WatchdogError::InvalidPolicyThreshold(1_000_001))
    );

    policy = WatchdogPolicy::default_realtime();
    policy.max_recovery_attempts = 0;
    assert_eq!(
        policy.validate(),
        Err(WatchdogError::InvalidMaxRecoveryAttempts(0))
    );
}

#[test]
fn supervisor_register_duplicate_and_capacity() {
    assert!(matches!(
        RingWatchdogSupervisor::new(0),
        Err(WatchdogError::InvalidSupervisorCapacity(0))
    ));
    let mut sup = match RingWatchdogSupervisor::new(2) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "初始化监督器失败: {err}");
            return;
        }
    };
    let policy = WatchdogPolicy::default_realtime();
    assert!(
        sup.register_channel(sample_layout("ch.a"), policy, 100)
            .is_ok()
    );
    assert_eq!(
        sup.register_channel(sample_layout("ch.a"), policy, 100),
        Err(WatchdogError::DuplicateChannel(String::from("ch.a")))
    );
    assert!(
        sup.register_channel(sample_layout("ch.b"), policy, 100)
            .is_ok()
    );
    assert_eq!(
        sup.register_channel(sample_layout("ch.c"), policy, 100),
        Err(WatchdogError::SupervisorCapacityReached(2))
    );
    assert!(sup.remove_channel("ch.b").is_ok());
    assert!(
        sup.register_channel(sample_layout("ch.c"), policy, 100)
            .is_ok()
    );
}

#[test]
fn lag_warning_and_healthy_recovery() {
    let mut sup = match RingWatchdogSupervisor::new(4) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "初始化监督器失败: {err}");
            return;
        }
    };
    let policy = WatchdogPolicy::default_realtime();
    assert!(
        sup.register_channel(sample_layout("ch.eq"), policy, 0)
            .is_ok()
    );

    let high_fill = sample_snapshot(50, 0, 0, 0, 0, 20, 0);
    assert_eq!(
        sup.sample_cursor("ch.eq", high_fill, 20),
        Ok(SandboxRecoveryAction::EmitAlert)
    );
    assert_eq!(sup.channel_state("ch.eq"), Some(WatchdogState::LagWarning));

    let normal = sample_snapshot(60, 50, 0, 0, 0, 40, 0);
    assert_eq!(
        sup.sample_cursor("ch.eq", normal, 40),
        Ok(SandboxRecoveryAction::None)
    );
    assert_eq!(sup.channel_state("ch.eq"), Some(WatchdogState::Healthy));
}

#[test]
fn consecutive_overruns_and_underruns_trigger_actions() {
    let mut sup = match RingWatchdogSupervisor::new(4) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "初始化监督器失败: {err}");
            return;
        }
    };
    let mut policy = WatchdogPolicy::default_realtime();
    policy.max_consecutive_overruns = 2;
    policy.max_consecutive_underruns = 2;
    assert!(
        sup.register_channel(sample_layout("ch.io"), policy, 0)
            .is_ok()
    );

    assert_eq!(
        sup.sample_cursor("ch.io", sample_snapshot(10, 8, 1, 1, 0, 10, 0), 10),
        Ok(SandboxRecoveryAction::None)
    );
    assert_eq!(
        sup.sample_cursor("ch.io", sample_snapshot(12, 10, 2, 2, 0, 20, 0), 20),
        Ok(SandboxRecoveryAction::DrainStaleSlots)
    );
    assert_eq!(
        sup.channel_state("ch.io"),
        Some(WatchdogState::OverrunFault)
    );

    assert_eq!(
        sup.sample_cursor("ch.io", sample_snapshot(14, 14, 2, 2, 1, 30, 0), 30),
        Ok(SandboxRecoveryAction::None)
    );
    assert_eq!(
        sup.sample_cursor("ch.io", sample_snapshot(16, 16, 2, 2, 2, 40, 0), 40),
        Ok(SandboxRecoveryAction::SoftResetCursors)
    );
    assert_eq!(
        sup.channel_state("ch.io"),
        Some(WatchdogState::UnderrunFault)
    );
}

#[test]
fn tick_stall_and_heartbeat_timeout_and_quarantine_flow() {
    let mut sup = match RingWatchdogSupervisor::new(4) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "初始化监督器失败: {err}");
            return;
        }
    };
    let mut policy = WatchdogPolicy::default_realtime();
    policy.stall_timeout_ms = 50;
    policy.heartbeat_timeout_ms = 100;
    policy.max_recovery_attempts = 1;
    policy.cooldown_ms = 500;
    policy.auto_bypass_on_quarantine = true;
    assert!(
        sup.register_channel(sample_layout("ch.rev"), policy, 0)
            .is_ok()
    );

    assert_eq!(
        sup.sample_cursor("ch.rev", sample_snapshot(16, 8, 0, 0, 0, 10, 0), 10),
        Ok(SandboxRecoveryAction::None)
    );

    let events_stall = match sup.tick(65) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "巡检停滞失败: {err}");
            return;
        }
    };
    assert_eq!(
        events_stall,
        vec![(
            String::from("ch.rev"),
            WatchdogState::Stalled,
            SandboxRecoveryAction::SoftResetCursors
        )]
    );

    let events_hb = match sup.tick(120) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "巡检心跳超时失败: {err}");
            return;
        }
    };
    assert_eq!(
        events_hb,
        vec![(
            String::from("ch.rev"),
            WatchdogState::HeartbeatTimeout,
            SandboxRecoveryAction::RestartWorker
        )]
    );

    assert_eq!(
        sup.begin_recovery("ch.rev", 130),
        Ok(SandboxRecoveryAction::RestartWorker)
    );
    assert_eq!(sup.channel_state("ch.rev"), Some(WatchdogState::Recovering));
    assert!(sup.complete_recovery("ch.rev", 140).is_ok());
    assert_eq!(sup.channel_state("ch.rev"), Some(WatchdogState::Healthy));
    let entry = sup.channel_entry("ch.rev");
    assert_eq!(entry.map(|e| e.last_cursor.sequence_epoch), Some(1));
}

#[test]
fn heartbeat_and_recovery_error_paths_in_chinese() {
    let mut sup = match RingWatchdogSupervisor::new(2) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "初始化监督器失败: {err}");
            return;
        }
    };
    let policy = WatchdogPolicy::default_realtime();
    assert!(
        sup.register_channel(sample_layout("ch.cmp"), policy, 100)
            .is_ok()
    );
    assert!(sup.report_heartbeat("ch.cmp", 150).is_ok());
    let err = sup.report_heartbeat("ch.cmp", 120);
    assert!(matches!(
        err,
        Err(WatchdogError::InvalidTimestampRegression(150, 120))
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("单调时间戳发生回退"));
    }

    let missing = sup.begin_recovery("ch.none", 200);
    assert!(matches!(missing, Err(WatchdogError::UnknownChannel(_))));
    if let Err(e) = missing {
        assert!(e.to_string().contains("未找到指定的环形缓冲通道"));
    }

    let not_allowed = sup.begin_recovery("ch.cmp", 200);
    assert!(matches!(
        not_allowed,
        Err(WatchdogError::RecoveryNotAllowed(_, WatchdogState::Healthy))
    ));
    if let Err(e) = not_allowed {
        assert!(e.to_string().contains("不允许启动恢复流程"));
    }
}

#[test]
fn summary_report_aggregates_all_channels() {
    let mut sup = match RingWatchdogSupervisor::new(8) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "初始化监督器失败: {err}");
            return;
        }
    };
    let policy = WatchdogPolicy::default_realtime();
    assert!(
        sup.register_channel(sample_layout("ch.1"), policy, 0)
            .is_ok()
    );
    assert!(
        sup.register_channel(sample_layout("ch.2"), policy, 0)
            .is_ok()
    );
    assert!(
        sup.register_channel(sample_layout("ch.3"), policy, 0)
            .is_ok()
    );

    assert!(
        sup.sample_cursor("ch.1", sample_snapshot(20, 10, 3, 1, 2, 10, 0), 10)
            .is_ok()
    );
    assert!(
        sup.sample_cursor("ch.2", sample_snapshot(55, 0, 1, 0, 0, 10, 0), 10)
            .is_ok()
    );
    assert!(sup.tick(300).is_ok());

    let report = match sup.summary_report() {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "生成汇总报告失败: {err}");
            return;
        }
    };
    assert_eq!(report.total_channels, 3);
    assert_eq!(report.fault_count, 3);
    assert_eq!(report.healthy_count, 0);
    assert_eq!(report.warning_count, 0);
    assert_eq!(report.quarantined_count, 0);
    assert_eq!(report.recovering_count, 0);
    assert_eq!(report.total_region_bytes, 3 * 32_896);
    assert_eq!(report.total_dropped_frames, 4);
    assert_eq!(report.total_overruns, 1);
    assert_eq!(report.total_underruns, 2);
}

#[test]
fn cursor_rollback_and_epoch_advance_are_handled() {
    let mut sup = match RingWatchdogSupervisor::new(2) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "初始化监督器失败: {err}");
            return;
        }
    };
    let policy = WatchdogPolicy::default_realtime();
    assert!(
        sup.register_channel(sample_layout("ch.ep"), policy, 0)
            .is_ok()
    );
    assert!(
        sup.sample_cursor("ch.ep", sample_snapshot(30, 20, 0, 0, 0, 10, 0), 10)
            .is_ok()
    );
    assert!(matches!(
        sup.sample_cursor("ch.ep", sample_snapshot(25, 20, 0, 0, 0, 20, 0), 20),
        Err(WatchdogError::CursorRollback(_, 30, 25))
    ));
    assert!(matches!(
        sup.sample_cursor("ch.ep", sample_snapshot(35, 19, 0, 0, 0, 20, 0), 20),
        Err(WatchdogError::CursorRollback(_, 20, 19))
    ));
    assert_eq!(
        sup.sample_cursor("ch.ep", sample_snapshot(4, 2, 0, 0, 0, 30, 1), 30),
        Ok(SandboxRecoveryAction::None)
    );
}
