use super::*;

fn pages(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|s| (*s).to_string()).collect()
}

fn make_engine() -> Result<TouchOscFeedbackEngine, TouchOscError> {
    let cfg = TouchOscFeedbackConfig::new(20, 0.01, 100, 2, 16)?;
    let mut engine = TouchOscFeedbackEngine::new(cfg);
    engine.register_control(
        OscControlSpec::new(
            "/mixer/fader1".to_string(),
            "mixer".to_string(),
            None,
            false,
        )?,
        ControlValue::Float(0.0),
    )?;
    engine.register_control(
        OscControlSpec::new(
            "/mixer/fader2".to_string(),
            "mixer".to_string(),
            Some(0.05),
            false,
        )?,
        ControlValue::Float(0.0),
    )?;
    engine.register_control(
        OscControlSpec::new("/mixer/mute1".to_string(), "mixer".to_string(), None, true)?,
        ControlValue::Toggle(false),
    )?;
    engine.register_control(
        OscControlSpec::new("/fx/mix".to_string(), "fx".to_string(), None, false)?,
        ControlValue::Float(0.25),
    )?;
    Ok(engine)
}

#[test]
fn config_validation_rejects_invalid_values() {
    assert_eq!(
        TouchOscFeedbackConfig::new(0, 0.01, 80, 8, 64),
        Err(TouchOscError::InvalidFrameRate { fps: 0 })
    );
    assert_eq!(
        TouchOscFeedbackConfig::new(30, -0.1, 80, 8, 64),
        Err(TouchOscError::InvalidDeadband { value: -0.1 })
    );
    assert!(matches!(
        TouchOscFeedbackConfig::new(30, f64::NAN, 80, 8, 64),
        Err(TouchOscError::InvalidDeadband { value }) if value.is_nan()
    ));
    assert_eq!(
        TouchOscFeedbackConfig::new(30, 0.01, 0, 8, 64),
        Err(TouchOscError::InvalidEchoWindow { window_ms: 0 })
    );
    assert_eq!(
        TouchOscFeedbackConfig::new(30, 0.01, 80, 0, 64),
        Err(TouchOscError::InvalidBatchLimit { limit: 0 })
    );
    assert_eq!(
        TouchOscFeedbackConfig::new(30, 0.01, 80, 8, 0),
        Err(TouchOscError::InvalidQueueCapacity { capacity: 0 })
    );
}

#[test]
fn page_subscription_filters_unrelated_clients() -> Result<(), TouchOscError> {
    let mut engine = make_engine()?;
    engine.register_client("ipad_a", pages(&["mixer"]))?;
    engine.register_client("phone_b", pages(&["fx"]))?;
    let _ = engine.drain_snapshot_queue(10)?;
    let _ = engine.drain_snapshot_queue(20)?;

    let out = engine.publish_host_state("/fx/mix", ControlValue::Float(0.8), 100)?;
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].client_id, "phone_b");
    assert_eq!(out[0].reason, FeedbackReason::DeltaUpdate);
    assert_eq!(engine.stats().filtered_by_page, 1);
    Ok(())
}

#[test]
fn deadband_and_throttle_control_update_frequency() -> Result<(), TouchOscError> {
    let mut engine = make_engine()?;
    engine.register_client("ipad_a", pages(&["mixer"]))?;
    let _ = engine.drain_snapshot_queue(0)?;
    let _ = engine.drain_snapshot_queue(1)?;

    let tiny = engine.publish_host_state("/mixer/fader1", ControlValue::Float(0.009), 100)?;
    assert!(tiny.is_empty());
    assert_eq!(engine.stats().suppressed_by_deadband, 1);

    let big = engine.publish_host_state("/mixer/fader1", ControlValue::Float(0.20), 100)?;
    assert_eq!(big.len(), 1);

    let throttled = engine.publish_host_state("/mixer/fader1", ControlValue::Float(0.50), 120)?;
    assert!(throttled.is_empty());
    assert_eq!(engine.stats().throttled_by_rate_limit, 1);

    let allowed = engine.publish_host_state("/mixer/fader1", ControlValue::Float(0.50), 150)?;
    assert_eq!(allowed.len(), 1);
    assert_eq!(allowed[0].value, ControlValue::Float(0.50));

    let custom_deadband_suppressed =
        engine.publish_host_state("/mixer/fader2", ControlValue::Float(0.04), 200)?;
    assert!(custom_deadband_suppressed.is_empty());
    assert_eq!(engine.stats().suppressed_by_deadband, 2);
    Ok(())
}

#[test]
fn echo_suppression_blocks_sender_only_until_window_expires() -> Result<(), TouchOscError> {
    let mut engine = make_engine()?;
    engine.register_client("ipad_a", pages(&["mixer"]))?;
    engine.register_client("ipad_b", pages(&["mixer"]))?;
    let _ = engine.drain_snapshot_queue(0)?;
    let _ = engine.drain_snapshot_queue(1)?;

    engine.receive_client_input(
        "ipad_a",
        "/mixer/fader1",
        ControlValue::Float(0.4),
        100,
        false,
    )?;
    let during_touch = engine.publish_host_state("/mixer/fader1", ControlValue::Float(0.6), 300)?;
    assert_eq!(during_touch.len(), 1);
    assert_eq!(during_touch[0].client_id, "ipad_b");
    assert_eq!(engine.stats().suppressed_by_echo, 1);

    engine.receive_client_input(
        "ipad_a",
        "/mixer/fader1",
        ControlValue::Float(0.6),
        350,
        true,
    )?;
    let inside_window =
        engine.publish_host_state("/mixer/fader1", ControlValue::Float(0.9), 400)?;
    assert_eq!(inside_window.len(), 1);
    assert_eq!(inside_window[0].client_id, "ipad_b");
    assert_eq!(engine.stats().suppressed_by_echo, 2);

    let synced = engine.flush_echo_expired(450)?;
    assert_eq!(synced.len(), 1);
    assert_eq!(synced[0].client_id, "ipad_a");
    assert_eq!(synced[0].value, ControlValue::Float(0.9));
    assert_eq!(synced[0].reason, FeedbackReason::EchoReleaseSync);
    Ok(())
}

#[test]
fn page_switch_enqueues_batched_snapshot_and_prunes_old_pages() -> Result<(), TouchOscError> {
    let mut engine = make_engine()?;
    let enqueued = engine.register_client("ipad_a", pages(&["mixer"]))?;
    assert_eq!(enqueued, 3);
    assert_eq!(engine.pending_snapshot_len("ipad_a")?, 3);

    let batch1 = engine.drain_snapshot_queue(10)?;
    assert_eq!(batch1.len(), 2);
    assert_eq!(batch1[0].reason, FeedbackReason::PageSnapshot);
    assert_eq!(engine.pending_snapshot_len("ipad_a")?, 1);

    let switched = engine.set_client_pages("ipad_a", pages(&["fx"]), 20)?;
    assert_eq!(switched, 1);
    assert_eq!(engine.pending_snapshot_len("ipad_a")?, 1);

    let batch2 = engine.drain_snapshot_queue(30)?;
    assert_eq!(batch2.len(), 1);
    assert_eq!(batch2[0].page, "fx");
    assert_eq!(batch2[0].address, "/fx/mix");
    assert_eq!(batch2[0].value, ControlValue::Float(0.25));
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_non_monotonic_timestamp_rejected() -> Result<(), TouchOscError> {
    let mut engine = make_engine()?;
    engine.register_client("ipad_a", pages(&["mixer"]))?;
    let _ = engine.drain_snapshot_queue(100)?;
    let err = engine.publish_host_state("/mixer/fader1", ControlValue::Float(0.5), 50);
    assert_eq!(
        err,
        Err(TouchOscError::NonMonotonicTimestamp {
            previous_ms: 100,
            current_ms: 50,
        })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("时间戳必须单调不减"));
    }

    let nan_err = engine.publish_host_state("/mixer/fader1", ControlValue::Float(f64::NAN), 120);
    assert!(matches!(
        nan_err,
        Err(TouchOscError::InvalidFloatValue { .. })
    ));
    Ok(())
}
