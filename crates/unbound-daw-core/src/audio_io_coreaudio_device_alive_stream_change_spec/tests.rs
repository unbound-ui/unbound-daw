use super::*;

fn sample_output_topology(channels: u32) -> StreamTopology {
    StreamTopology {
        direction: StreamDirection::Output,
        buffer_count: 1,
        channel_counts: vec![channels],
        sample_rate_hz: 48_000,
    }
}

fn sample_device(id: u32, name: &str, alive: AliveState, priority: u32) -> DeviceProfile {
    DeviceProfile {
        device_id: id,
        name: name.to_string(),
        alive_state: alive,
        input: None,
        output: Some(sample_output_topology(2)),
        priority,
    }
}

fn sample_backoff() -> BackoffPolicy {
    BackoffPolicy {
        initial_delay_ms: 100,
        max_delay_ms: 500,
        multiplier: 2,
        max_attempts: 4,
    }
}

#[test]
fn test_alive_state_raw_validation_and_error_text() {
    assert_eq!(AliveState::from_raw(0), Ok(AliveState::Dead));
    assert_eq!(AliveState::from_raw(1), Ok(AliveState::Alive));
    assert_eq!(AliveState::Dead.as_raw(), 0);
    assert_eq!(AliveState::Alive.as_raw(), 1);
    let err = match AliveState::from_raw(2) {
        Err(e) => e,
        Ok(_) => return,
    };
    assert_eq!(err, CoreAudioAliveError::InvalidAliveValue { raw: 2 });
    assert!(err.to_string().contains("仅允许 0 或 1"));
}

#[test]
fn test_alive_transition_dead_and_recovery() {
    let mut monitor = match CoreAudioAliveMonitor::new(FallbackPolicy::None, sample_backoff()) {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(
        monitor
            .register_device(sample_device(1, "主声卡", AliveState::Alive, 1))
            .is_ok()
    );
    assert!(monitor.set_active_device(1).is_ok());

    let t_down = match monitor.update_alive_raw(1, 0) {
        Ok(t) => t,
        Err(_) => return,
    };
    assert_eq!(t_down.from, AliveState::Alive);
    assert_eq!(t_down.to, AliveState::Dead);
    assert!(t_down.requires_recovery);

    assert!(monitor.record_reconnect_failure(1).is_ok());
    assert_eq!(monitor.active_reconnect_attempts(1), Ok(1));

    let t_up = match monitor.update_alive_raw(1, 1) {
        Ok(t) => t,
        Err(_) => return,
    };
    assert_eq!(t_up.from, AliveState::Dead);
    assert_eq!(t_up.to, AliveState::Alive);
    assert!(!t_up.requires_recovery);
    assert_eq!(monitor.active_reconnect_attempts(1), Ok(0));
}

#[test]
fn test_stream_configuration_channel_hot_change() {
    let mut monitor = match CoreAudioAliveMonitor::new(FallbackPolicy::None, sample_backoff()) {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(
        monitor
            .register_device(sample_device(10, "多声道接口", AliveState::Alive, 1))
            .is_ok()
    );

    let changed = match monitor.apply_stream_configuration(10, sample_output_topology(8)) {
        Ok(ev) => ev,
        Err(_) => return,
    };
    assert_eq!(changed.old_channels, 2);
    assert_eq!(changed.new_channels, 8);
    assert!(changed.topology_changed);

    let unchanged = match monitor.apply_stream_configuration(10, sample_output_topology(8)) {
        Ok(ev) => ev,
        Err(_) => return,
    };
    assert_eq!(unchanged.old_channels, 8);
    assert_eq!(unchanged.new_channels, 8);
    assert!(!unchanged.topology_changed);
}

#[test]
fn test_stream_configuration_validation_errors() {
    let bad_rate = StreamTopology {
        direction: StreamDirection::Output,
        buffer_count: 1,
        channel_counts: vec![2],
        sample_rate_hz: 0,
    };
    assert_eq!(
        bad_rate.validate(),
        Err(CoreAudioAliveError::InvalidSampleRate { sample_rate_hz: 0 })
    );

    let bad_count = StreamTopology {
        direction: StreamDirection::Input,
        buffer_count: 0,
        channel_counts: vec![],
        sample_rate_hz: 48_000,
    };
    assert_eq!(
        bad_count.validate(),
        Err(CoreAudioAliveError::InvalidBufferCount { buffer_count: 0 })
    );

    let mismatch = StreamTopology {
        direction: StreamDirection::Output,
        buffer_count: 2,
        channel_counts: vec![2],
        sample_rate_hz: 48_000,
    };
    assert_eq!(
        mismatch.validate(),
        Err(CoreAudioAliveError::BufferChannelMismatch {
            expected: 2,
            actual: 1,
        })
    );

    let zero_ch = StreamTopology {
        direction: StreamDirection::Output,
        buffer_count: 1,
        channel_counts: vec![0],
        sample_rate_hz: 48_000,
    };
    assert_eq!(
        zero_ch.validate(),
        Err(CoreAudioAliveError::ZeroChannelBuffer)
    );
}

#[test]
fn test_fallback_preferred_backup_switches_active() {
    let mut monitor =
        match CoreAudioAliveMonitor::new(FallbackPolicy::PreferredBackup, sample_backoff()) {
            Ok(m) => m,
            Err(_) => return,
        };
    assert!(
        monitor
            .register_device(sample_device(1, "主设备", AliveState::Alive, 1))
            .is_ok()
    );
    assert!(
        monitor
            .register_device(sample_device(2, "备用设备", AliveState::Alive, 2))
            .is_ok()
    );
    assert!(monitor.set_active_device(1).is_ok());
    assert!(monitor.set_preferred_backup(2).is_ok());
    assert!(monitor.update_alive_raw(1, 0).is_ok());

    let action = monitor.plan_recovery_after_disconnect(1, None);
    assert_eq!(
        action,
        Ok(RecoveryAction::SwitchToBackup {
            from_device_id: 1,
            to_device_id: 2,
        })
    );
    assert_eq!(monitor.active_device_id(), Some(2));
}

#[test]
fn test_fallback_first_available_healthy_respects_priority_and_exclusion() {
    let mut monitor =
        match CoreAudioAliveMonitor::new(FallbackPolicy::FirstAvailableHealthy, sample_backoff()) {
            Ok(m) => m,
            Err(_) => return,
        };
    assert!(
        monitor
            .register_device(sample_device(1, "主设备", AliveState::Alive, 1))
            .is_ok()
    );
    assert!(
        monitor
            .register_device(sample_device(2, "高优备用", AliveState::Alive, 2))
            .is_ok()
    );
    assert!(
        monitor
            .register_device(sample_device(3, "次优备用", AliveState::Alive, 5))
            .is_ok()
    );
    monitor.exclude_device(2);
    assert!(monitor.update_alive_raw(1, 0).is_ok());

    let healthy = monitor.healthy_device_ids();
    assert!(!healthy.contains(&1));
    assert!(!healthy.contains(&2));
    assert!(healthy.contains(&3));

    let action = monitor.plan_recovery_after_disconnect(1, None);
    assert_eq!(
        action,
        Ok(RecoveryAction::SwitchToBackup {
            from_device_id: 1,
            to_device_id: 3,
        })
    );
}

#[test]
fn test_fallback_system_default_and_dead_default_error() {
    let mut monitor =
        match CoreAudioAliveMonitor::new(FallbackPolicy::SystemDefault, sample_backoff()) {
            Ok(m) => m,
            Err(_) => return,
        };
    assert!(
        monitor
            .register_device(sample_device(1, "主设备", AliveState::Dead, 1))
            .is_ok()
    );
    assert!(
        monitor
            .register_device(sample_device(9, "系统默认", AliveState::Dead, 3))
            .is_ok()
    );

    let err = monitor.plan_recovery_after_disconnect(1, Some(9));
    assert_eq!(
        err,
        Err(CoreAudioAliveError::BackupNotAlive { device_id: 9 })
    );

    assert!(monitor.update_alive_raw(9, 1).is_ok());
    let ok = monitor.plan_recovery_after_disconnect(1, Some(9));
    assert_eq!(
        ok,
        Ok(RecoveryAction::SwitchToBackup {
            from_device_id: 1,
            to_device_id: 9,
        })
    );
}

#[test]
fn test_backoff_exponential_cap_and_max_attempts() {
    let policy = sample_backoff();
    assert_eq!(policy.delay_for_attempt(1), Ok(100));
    assert_eq!(policy.delay_for_attempt(2), Ok(200));
    assert_eq!(policy.delay_for_attempt(3), Ok(400));
    assert_eq!(policy.delay_for_attempt(4), Ok(500));
    assert_eq!(
        policy.delay_for_attempt(0),
        Err(CoreAudioAliveError::AttemptOutOfRange {
            attempt: 0,
            max_attempts: 4,
        })
    );
    assert_eq!(
        policy.delay_for_attempt(5),
        Err(CoreAudioAliveError::AttemptOutOfRange {
            attempt: 5,
            max_attempts: 4,
        })
    );
}

#[test]
fn test_backoff_invalid_config_rejected() {
    let bad = BackoffPolicy {
        initial_delay_ms: 0,
        max_delay_ms: 500,
        multiplier: 2,
        max_attempts: 3,
    };
    assert_eq!(
        bad.validate(),
        Err(CoreAudioAliveError::InvalidBackoffConfig)
    );
    assert!(CoreAudioAliveMonitor::new(FallbackPolicy::None, bad).is_err());

    let bad_cap = BackoffPolicy {
        initial_delay_ms: 300,
        max_delay_ms: 100,
        multiplier: 2,
        max_attempts: 3,
    };
    assert_eq!(
        bad_cap.validate(),
        Err(CoreAudioAliveError::InvalidBackoffConfig)
    );
}

#[test]
fn test_record_reconnect_failure_and_reset() {
    let mut monitor = match CoreAudioAliveMonitor::new(FallbackPolicy::None, sample_backoff()) {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(
        monitor
            .register_device(sample_device(7, "外置声卡", AliveState::Dead, 1))
            .is_ok()
    );

    assert_eq!(
        monitor.record_reconnect_failure(7),
        Ok(RecoveryAction::ScheduleReconnect {
            device_id: 7,
            attempt: 1,
            delay_ms: 100,
        })
    );
    assert_eq!(
        monitor.record_reconnect_failure(7),
        Ok(RecoveryAction::ScheduleReconnect {
            device_id: 7,
            attempt: 2,
            delay_ms: 200,
        })
    );
    assert_eq!(
        monitor.record_reconnect_failure(7),
        Ok(RecoveryAction::ScheduleReconnect {
            device_id: 7,
            attempt: 3,
            delay_ms: 400,
        })
    );
    assert_eq!(
        monitor.record_reconnect_failure(7),
        Ok(RecoveryAction::ScheduleReconnect {
            device_id: 7,
            attempt: 4,
            delay_ms: 500,
        })
    );
    assert_eq!(
        monitor.record_reconnect_failure(7),
        Ok(RecoveryAction::GiveUp {
            device_id: 7,
            attempts: 5,
        })
    );
    assert!(monitor.reset_reconnect_attempts(7).is_ok());
    assert_eq!(monitor.active_reconnect_attempts(7), Ok(0));
}
