use super::{
    AsioBufferConfig, AsioCallbackKind, AsioClockSourceDescriptor, AsioClockSourceKind,
    AsioDriverLifecycleState, AsioMessageDecision, AsioMessageSelector, AsioResetController,
    AsioResetDisposition, AsioResetError, AsioResetReason,
};

fn default_buffer_config() -> AsioBufferConfig {
    AsioBufferConfig {
        min_size: 64,
        max_size: 2048,
        preferred_size: 256,
        granularity: -1,
        current_size: 256,
        input_channels: 8,
        output_channels: 8,
    }
}

fn default_internal_clock() -> AsioClockSourceDescriptor {
    AsioClockSourceDescriptor {
        index: 0,
        associated_channel: 0,
        associated_group: 0,
        is_current: true,
        kind: AsioClockSourceKind::Internal,
        name: String::from("内部时钟"),
        nominal_rate_hz: 48_000,
        locked: true,
    }
}

fn build_running_controller() -> Result<AsioResetController, AsioResetError> {
    let mut ctrl =
        AsioResetController::new(48_000, default_buffer_config(), default_internal_clock())?;
    ctrl.initialize()?;
    ctrl.prepare_buffers(default_buffer_config())?;
    ctrl.start()?;
    Ok(ctrl)
}

#[test]
fn test_selector_mapping_and_support() {
    assert_eq!(
        AsioMessageSelector::from_raw(3),
        AsioMessageSelector::ResetRequest
    );
    assert!(AsioMessageSelector::ResetRequest.is_supported_by_host());
    assert!(AsioMessageSelector::BufferSizeChange.is_supported_by_host());
    assert!(AsioMessageSelector::ResyncRequest.is_supported_by_host());
    assert!(!AsioMessageSelector::Unknown(999).is_supported_by_host());
}

#[test]
fn test_lifecycle_and_buffer_switch_reentrancy_block() -> Result<(), AsioResetError> {
    let mut ctrl = build_running_controller()?;
    ctrl.enter_buffer_switch(0, true)?;

    let stop_err = ctrl.stop();
    assert!(matches!(
        stop_err,
        Err(AsioResetError::ReentrantCallBlocked {
            active_callback: AsioCallbackKind::BufferSwitchTimeInfo,
            attempted_action: "ASIOStop",
        })
    ));

    let dispose_err = ctrl.dispose_buffers();
    assert!(matches!(
        dispose_err,
        Err(AsioResetError::ReentrantCallBlocked {
            active_callback: AsioCallbackKind::BufferSwitchTimeInfo,
            attempted_action: "ASIODisposeBuffers",
        })
    ));

    let panel_err = ctrl.open_control_panel();
    assert!(matches!(
        panel_err,
        Err(AsioResetError::ReentrantCallBlocked { .. })
    ));

    let overflow_err = ctrl.enter_buffer_switch(1, false);
    assert!(matches!(
        overflow_err,
        Err(AsioResetError::CallbackDepthOverflow { depth: 2 })
    ));

    ctrl.exit_buffer_switch()?;
    assert_eq!(ctrl.status_snapshot().callback_depth, 0);
    assert!(ctrl.status_snapshot().telemetry.reentrant_calls_blocked >= 4);
    Ok(())
}

#[test]
fn test_reset_request_deferred_from_rt_and_coalesced() -> Result<(), AsioResetError> {
    let mut ctrl = build_running_controller()?;
    ctrl.enter_buffer_switch(1, false)?;

    let decision = ctrl.handle_asio_message(AsioMessageSelector::ResetRequest, 0, 1_000)?;
    assert!(matches!(
        decision,
        AsioMessageDecision::ResetDisposition(AsioResetDisposition::DeferredFromRealtime {
            reset_epoch: 1,
            reason_count: 1,
        })
    ));

    let second = ctrl.handle_asio_message(AsioMessageSelector::BufferSizeChange, 0, 1_005)?;
    assert!(matches!(
        second,
        AsioMessageDecision::ResetDisposition(AsioResetDisposition::DeferredFromRealtime {
            reset_epoch: 1,
            reason_count: 2,
        })
    ));

    ctrl.exit_buffer_switch()?;
    let report = ctrl.execute_pending_reset(1_200, Some(96_000), Some(512))?;
    assert_eq!(report.executed_epoch, 1);
    assert_eq!(report.new_sample_rate_hz, 96_000);
    assert_eq!(report.new_buffer_size, 512);
    assert!(
        report
            .reasons
            .contains(&AsioResetReason::ControlPanelChange)
    );
    assert!(report.reasons.contains(&AsioResetReason::BufferSizeChange));
    assert!(report.restarted_stream);
    assert_eq!(
        ctrl.status_snapshot().lifecycle,
        AsioDriverLifecycleState::Running
    );
    Ok(())
}

#[test]
fn test_rate_limited_reset_request() -> Result<(), AsioResetError> {
    let mut ctrl = build_running_controller()?;
    ctrl.set_min_reset_interval_ms(200);

    let first = ctrl.request_reset(AsioResetReason::ManualHostReset, 1_000)?;
    assert!(matches!(
        first,
        AsioResetDisposition::ScheduledOnControlThread {
            reset_epoch: 1,
            reason_count: 1,
        }
    ));
    let _ = ctrl.execute_pending_reset(1_000, None, Some(128))?;

    let second = ctrl.request_reset(AsioResetReason::BufferSizeChange, 1_050)?;
    assert!(matches!(
        second,
        AsioResetDisposition::RateLimitedDeferred {
            reset_epoch: 2,
            remaining_ms: 150,
        }
    ));
    assert_eq!(ctrl.status_snapshot().telemetry.resets_rate_limited, 1);
    Ok(())
}

#[test]
fn test_clock_source_switch_triggers_reset_when_rate_differs() -> Result<(), AsioResetError> {
    let mut ctrl = build_running_controller()?;
    ctrl.register_clock_source(AsioClockSourceDescriptor {
        index: 1,
        associated_channel: 0,
        associated_group: 0,
        is_current: false,
        kind: AsioClockSourceKind::WordClock,
        name: String::from("外部字时钟 96k"),
        nominal_rate_hz: 96_000,
        locked: true,
    })?;

    let switched = ctrl.switch_clock_source(1, 2_000)?;
    assert_eq!(switched.previous_index, 0);
    assert_eq!(switched.new_index, 1);
    assert!(switched.target_locked);
    assert!(matches!(
        switched.reset_disposition,
        Some(AsioResetDisposition::ScheduledOnControlThread { .. })
    ));
    assert_eq!(ctrl.status_snapshot().active_clock_index, 1);
    Ok(())
}

#[test]
fn test_buffer_size_constraints_and_chinese_errors() {
    let cfg = default_buffer_config();
    let err = cfg.validate_size(192);
    assert!(err.is_err());
    if let Err(error) = err {
        let msg = error.to_string();
        assert!(msg.contains("缓冲区大小"));
    }

    let linear_cfg = AsioBufferConfig {
        min_size: 64,
        max_size: 512,
        preferred_size: 128,
        granularity: 64,
        current_size: 128,
        input_channels: 2,
        output_channels: 2,
    };
    assert!(linear_cfg.validate().is_ok());
    assert!(linear_cfg.validate_size(192).is_ok());
    assert!(linear_cfg.validate_size(150).is_err());
}

#[test]
fn test_control_panel_and_shutdown_flow() -> Result<(), AsioResetError> {
    let mut ctrl = build_running_controller()?;
    ctrl.open_control_panel()?;
    assert!(matches!(
        ctrl.open_control_panel(),
        Err(AsioResetError::ControlPanelAlreadyOpen)
    ));
    ctrl.close_control_panel(3_000, true)?;
    assert!(
        ctrl.status_snapshot()
            .pending_reasons
            .contains(&AsioResetReason::ControlPanelChange)
    );

    let _ = ctrl.execute_pending_reset(3_000, None, None)?;
    ctrl.stop()?;
    ctrl.dispose_buffers()?;
    ctrl.shutdown()?;
    assert_eq!(
        ctrl.status_snapshot().lifecycle,
        AsioDriverLifecycleState::Idle
    );
    Ok(())
}

#[test]
fn test_latencies_and_message_notifications() -> Result<(), AsioResetError> {
    let mut ctrl = build_running_controller()?;
    let snap = ctrl.update_latencies(128, 160)?;
    assert_eq!(snap.total_roundtrip_frames(), 288);
    assert!((snap.roundtrip_ms() - 6.0).abs() < 1e-6);

    assert_eq!(
        ctrl.handle_asio_message(AsioMessageSelector::LatenciesChanged, 0, 4_000)?,
        AsioMessageDecision::LatencyRefreshRequired
    );
    assert_eq!(
        ctrl.handle_asio_message(AsioMessageSelector::Overload, 0, 4_010)?,
        AsioMessageDecision::OverloadRecorded
    );
    assert_eq!(
        ctrl.handle_asio_message(AsioMessageSelector::EngineVersion, 0, 4_020)?,
        AsioMessageDecision::Acknowledge(2)
    );
    let telemetry = ctrl.status_snapshot().telemetry;
    assert_eq!(telemetry.latency_changes, 1);
    assert_eq!(telemetry.overload_events, 1);
    Ok(())
}
