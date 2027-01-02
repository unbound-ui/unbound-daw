use super::*;

fn sample_ports() -> (BTreeSet<String>, BTreeMap<String, u16>) {
    let mut set = BTreeSet::new();
    let mut map = BTreeMap::new();
    set.insert("master:out_l".to_string());
    set.insert("master:out_r".to_string());
    map.insert("master:out_l".to_string(), 0);
    map.insert("master:out_r".to_string(), 1);
    (set, map)
}

fn default_session() -> Result<(FreewheelExportSession, BTreeMap<String, u16>), FreewheelError> {
    let cfg = FreewheelConfig::standard_offline(48_000, 256, 1_024);
    let (ports, port_map) = sample_ports();
    let session = FreewheelExportSession::new(cfg, ports)?;
    Ok((session, port_map))
}

#[test]
fn config_validation_rejects_invalid_values() {
    let mut bad_sr = FreewheelConfig::standard_offline(4_000, 256, 1_024);
    assert!(bad_sr.validate().is_err());
    bad_sr.sample_rate_hz = 48_000;
    assert!(bad_sr.validate().is_ok());

    let mut bad_block = bad_sr.clone();
    bad_block.block_frames = 300;
    assert!(bad_block.validate().is_err());

    let mut bad_frames = bad_sr.clone();
    bad_frames.total_export_frames = 0;
    assert!(bad_frames.validate().is_err());

    let mut bad_timeout = bad_sr.clone();
    bad_timeout.per_cycle_timeout_ms = bad_timeout.max_wall_timeout_ms + 1;
    assert!(bad_timeout.validate().is_err());

    let mut bad_stall = bad_sr.clone();
    bad_stall.max_stall_cycles = 0;
    assert!(bad_stall.validate().is_err());

    let mut bad_channels = bad_sr.clone();
    bad_channels.target_channel_count = 0;
    assert!(bad_channels.validate().is_err());

    let mut bad_overflow = bad_sr;
    bad_overflow.total_export_frames = u64::MAX;
    bad_overflow.drain_tail_frames = 1;
    assert!(bad_overflow.validate().is_err());
}

#[test]
fn full_happy_path_export_and_restore() {
    let Ok((mut session, port_map)) = default_session() else {
        assert!(false, "创建测试会话失败");
        return;
    };
    assert_eq!(session.phase(), FreewheelPhase::IdleRealtime);
    assert_eq!(session.callback_mode(), CallbackMode::Realtime);

    assert!(session.begin_prepare(100, port_map.clone()).is_ok());
    assert_eq!(session.phase(), FreewheelPhase::EnteringFreewheel);

    assert!(
        session
            .enter_freewheel(110, CallbackMode::FreewheelOffline)
            .is_ok()
    );
    assert_eq!(session.phase(), FreewheelPhase::Exporting);
    assert_eq!(session.callback_mode(), CallbackMode::FreewheelOffline);

    for i in 0..3_u64 {
        let act = session.step_cycle(CycleSample {
            cycle_index: i,
            wall_elapsed_ms: 120 + i * 10,
            cycle_duration_ms: 10,
            frames_rendered: 256,
            xrun_detected: false,
            buffer_underrun: false,
        });
        assert_eq!(act, Ok(WatchdogAction::Continue));
    }

    let trigger = session.step_cycle(CycleSample {
        cycle_index: 3,
        wall_elapsed_ms: 150,
        cycle_duration_ms: 10,
        frames_rendered: 256,
        xrun_detected: false,
        buffer_underrun: false,
    });
    assert_eq!(trigger, Ok(WatchdogAction::TriggerDrain));
    assert_eq!(session.phase(), FreewheelPhase::DrainingTail);

    let tail1 = session.step_cycle(CycleSample {
        cycle_index: 4,
        wall_elapsed_ms: 160,
        cycle_duration_ms: 10,
        frames_rendered: 256,
        xrun_detected: false,
        buffer_underrun: false,
    });
    assert_eq!(tail1, Ok(WatchdogAction::Continue));

    let tail2 = session.step_cycle(CycleSample {
        cycle_index: 5,
        wall_elapsed_ms: 170,
        cycle_duration_ms: 10,
        frames_rendered: 256,
        xrun_detected: false,
        buffer_underrun: false,
    });
    assert_eq!(tail2, Ok(WatchdogAction::TriggerDrain));

    assert!(session.begin_exit(180).is_ok());
    assert_eq!(session.phase(), FreewheelPhase::ExitingFreewheel);
    assert_eq!(session.callback_mode(), CallbackMode::RestoringRealtime);

    let report = session.complete_restore(200, CallbackMode::Realtime, &port_map);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.final_phase, FreewheelPhase::RestoredRealtime);
        assert_eq!(r.callback_mode, CallbackMode::Realtime);
        assert_eq!(r.total_rendered_frames, 1_024);
        assert_eq!(r.total_tail_frames_rendered, 512);
        assert_eq!(r.completed_cycles, 6);
        assert_eq!(r.port_count_saved, 2);
        assert!(r.speedup_ratio > 0.0);
        assert!(r.fault_reason.is_none());
    }
}

#[test]
fn slow_cycle_emits_warning_before_timeout() {
    let mut cfg = FreewheelConfig::standard_offline(48_000, 256, 1_024);
    cfg.per_cycle_timeout_ms = 100;
    cfg.max_wall_timeout_ms = 1_000;
    let (ports, port_map) = sample_ports();
    let Ok(mut session) = FreewheelExportSession::new(cfg, ports) else {
        assert!(false, "创建测试会话失败");
        return;
    };
    assert!(session.begin_prepare(0, port_map).is_ok());
    assert!(
        session
            .enter_freewheel(5, CallbackMode::FreewheelOffline)
            .is_ok()
    );

    let act = session.step_cycle(CycleSample {
        cycle_index: 0,
        wall_elapsed_ms: 90,
        cycle_duration_ms: 85,
        frames_rendered: 256,
        xrun_detected: true,
        buffer_underrun: false,
    });
    assert_eq!(act, Ok(WatchdogAction::WarnSlowCycle));
    assert_eq!(session.watchdog().slow_cycle_count, 1);
    assert_eq!(session.watchdog().xrun_count, 1);
}

#[test]
fn watchdog_triggers_on_single_cycle_timeout_and_flushes_partial() {
    let mut cfg = FreewheelConfig::standard_offline(48_000, 256, 4_096);
    cfg.per_cycle_timeout_ms = 50;
    cfg.max_wall_timeout_ms = 5_000;
    cfg.allow_partial_flush_on_abort = true;
    let (ports, port_map) = sample_ports();
    let Ok(mut session) = FreewheelExportSession::new(cfg, ports) else {
        assert!(false, "创建测试会话失败");
        return;
    };
    assert!(session.begin_prepare(0, port_map).is_ok());
    assert!(
        session
            .enter_freewheel(10, CallbackMode::FreewheelOffline)
            .is_ok()
    );

    assert_eq!(
        session.step_cycle(CycleSample {
            cycle_index: 0,
            wall_elapsed_ms: 20,
            cycle_duration_ms: 10,
            frames_rendered: 256,
            xrun_detected: false,
            buffer_underrun: false,
        }),
        Ok(WatchdogAction::Continue)
    );

    let act = session.step_cycle(CycleSample {
        cycle_index: 1,
        wall_elapsed_ms: 100,
        cycle_duration_ms: 60,
        frames_rendered: 256,
        xrun_detected: false,
        buffer_underrun: true,
    });
    assert_eq!(
        act,
        Ok(WatchdogAction::AbortAndRestore(
            FaultReason::SingleCycleTimeout
        ))
    );
    assert_eq!(session.phase(), FreewheelPhase::TimedOut);
    let rep = session.report();
    assert!(rep.partial_flush_performed);
    assert_eq!(rep.fault_reason, Some(FaultReason::SingleCycleTimeout));
    assert_eq!(rep.underrun_count, 1);
}

#[test]
fn watchdog_triggers_on_total_wall_timeout() {
    let mut cfg = FreewheelConfig::standard_offline(48_000, 256, 4_096);
    cfg.max_wall_timeout_ms = 200;
    cfg.per_cycle_timeout_ms = 100;
    let (ports, port_map) = sample_ports();
    let Ok(mut session) = FreewheelExportSession::new(cfg, ports) else {
        assert!(false, "创建测试会话失败");
        return;
    };
    assert!(session.begin_prepare(100, port_map).is_ok());
    assert!(
        session
            .enter_freewheel(120, CallbackMode::FreewheelOffline)
            .is_ok()
    );

    let act = session.step_cycle(CycleSample {
        cycle_index: 0,
        wall_elapsed_ms: 350,
        cycle_duration_ms: 20,
        frames_rendered: 256,
        xrun_detected: false,
        buffer_underrun: false,
    });
    assert_eq!(
        act,
        Ok(WatchdogAction::AbortAndRestore(
            FaultReason::TotalWallTimeout
        ))
    );
    assert_eq!(session.phase(), FreewheelPhase::TimedOut);
}

#[test]
fn watchdog_triggers_on_stall_cycles() {
    let mut cfg = FreewheelConfig::standard_offline(48_000, 256, 4_096);
    cfg.max_stall_cycles = 2;
    let (ports, port_map) = sample_ports();
    let Ok(mut session) = FreewheelExportSession::new(cfg, ports) else {
        assert!(false, "创建测试会话失败");
        return;
    };
    assert!(session.begin_prepare(0, port_map).is_ok());
    assert!(
        session
            .enter_freewheel(10, CallbackMode::FreewheelOffline)
            .is_ok()
    );

    let s0 = session.step_cycle(CycleSample {
        cycle_index: 0,
        wall_elapsed_ms: 20,
        cycle_duration_ms: 10,
        frames_rendered: 0,
        xrun_detected: false,
        buffer_underrun: false,
    });
    assert_eq!(s0, Ok(WatchdogAction::Continue));

    let s1 = session.step_cycle(CycleSample {
        cycle_index: 1,
        wall_elapsed_ms: 30,
        cycle_duration_ms: 10,
        frames_rendered: 0,
        xrun_detected: false,
        buffer_underrun: false,
    });
    assert_eq!(
        s1,
        Ok(WatchdogAction::AbortAndRestore(
            FaultReason::StallCyclesExceeded
        ))
    );
    assert_eq!(session.phase(), FreewheelPhase::TimedOut);
}

#[test]
fn mode_mismatch_and_port_drift_fault_safely() {
    let Ok((mut s1, port_map)) = default_session() else {
        assert!(false, "创建测试会话失败");
        return;
    };
    assert!(s1.begin_prepare(0, port_map.clone()).is_ok());
    let err = s1.enter_freewheel(5, CallbackMode::Realtime);
    assert!(matches!(
        err,
        Err(FreewheelError::CallbackModeMismatch { .. })
    ));
    assert_eq!(s1.phase(), FreewheelPhase::Faulted);

    let Ok((mut s2, port_map2)) = default_session() else {
        assert!(false, "创建测试会话失败");
        return;
    };
    assert!(s2.begin_prepare(0, port_map2.clone()).is_ok());
    assert!(
        s2.enter_freewheel(5, CallbackMode::FreewheelOffline)
            .is_ok()
    );
    assert!(s2.begin_exit(10).is_ok());
    let mut drifted = port_map2;
    drifted.insert("master:out_l".to_string(), 9);
    let drift_err = s2.complete_restore(20, CallbackMode::Realtime, &drifted);
    assert!(matches!(
        drift_err,
        Err(FreewheelError::PortSnapshotMismatch(_))
    ));
    assert_eq!(s2.phase(), FreewheelPhase::Faulted);
}

#[test]
fn restore_timeout_and_non_monotonic_clock_rejected() {
    let mut cfg = FreewheelConfig::standard_offline(48_000, 256, 512);
    cfg.restore_timeout_ms = 50;
    let (ports, port_map) = sample_ports();
    let Ok(mut session) = FreewheelExportSession::new(cfg, ports) else {
        assert!(false, "创建测试会话失败");
        return;
    };
    assert!(session.begin_prepare(10, port_map.clone()).is_ok());
    assert!(
        session
            .enter_freewheel(20, CallbackMode::FreewheelOffline)
            .is_ok()
    );
    assert!(session.begin_exit(30).is_ok());
    let err = session.complete_restore(100, CallbackMode::Realtime, &port_map);
    assert!(matches!(
        err,
        Err(FreewheelError::WatchdogFault(FaultReason::RestoreTimeout))
    ));
    assert_eq!(session.phase(), FreewheelPhase::TimedOut);

    let Ok((mut s2, port_map2)) = default_session() else {
        assert!(false, "创建测试会话失败");
        return;
    };
    assert!(s2.begin_prepare(50, port_map2).is_ok());
    let clock_err = s2.enter_freewheel(40, CallbackMode::FreewheelOffline);
    assert!(matches!(
        clock_err,
        Err(FreewheelError::NonMonotonicClock { .. })
    ));
}

#[test]
fn helper_math_and_error_display_are_chinese() {
    assert_eq!(estimate_export_duration_ms(48_000, 48_000), 1_000);
    assert_eq!(estimate_export_duration_ms(0, 48_000), 0);
    assert_eq!(estimate_export_duration_ms(1_000, 0), 0);
    assert!((compute_speedup_ratio(48_000, 48_000, 250) - 4.0).abs() < 1e-9);
    assert_eq!(compute_speedup_ratio(48_000, 48_000, 0), 0.0);

    let msg = FreewheelError::EmptyPortSet.to_string();
    assert!(msg.contains("端口"));
}

#[test]
fn unknown_port_and_empty_ports_rejected() {
    let cfg = FreewheelConfig::standard_offline(48_000, 256, 1_024);
    let empty_ports = BTreeSet::new();
    assert!(matches!(
        FreewheelExportSession::new(cfg.clone(), empty_ports),
        Err(FreewheelError::EmptyPortSet)
    ));

    let (ports, mut port_map) = sample_ports();
    let Ok(mut session) = FreewheelExportSession::new(cfg, ports) else {
        assert!(false, "创建测试会话失败");
        return;
    };
    port_map.insert("ghost:out".to_string(), 7);
    assert!(matches!(
        session.begin_prepare(0, port_map),
        Err(FreewheelError::UnknownPort(_))
    ));
}
