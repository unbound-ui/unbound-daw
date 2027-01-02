use super::*;

fn sample_route(id: &str, input: u16) -> DirectMonitorRoute {
    DirectMonitorRoute {
        route_id: id.to_string(),
        input_channel: input,
        output_left: 0,
        output_right: 1,
        gain_db: 0.0,
        pan: 0.0,
        pan_law: PanLaw::EqualPower3Db,
        mode: DirectMonitorMode::AutoRecordArmed,
        muted: false,
        phase_inverted: false,
        record_armed: true,
        latency_bypass: false,
        bypass_reason: BypassReason::None,
        software_latency_samples: 256,
    }
}

fn nominal_transport() -> TransportSnapshot {
    TransportSnapshot {
        is_playing: false,
        is_recording: false,
        sample_rate_hz: 48_000,
        expected_sample_rate_hz: 48_000,
        driver_healthy: true,
    }
}

#[test]
fn validate_caps_and_sample_rate_reject_invalid_values() -> Result<(), String> {
    let mut bad_caps = AsioHardwareCaps::default();
    bad_caps.input_channel_count = 0;
    assert!(validate_caps(&bad_caps).is_err());

    let mut bad_out = AsioHardwareCaps::default();
    bad_out.output_channel_count = 1;
    assert!(validate_caps(&bad_out).is_err());

    let mut bad_gain = AsioHardwareCaps::default();
    bad_gain.min_gain_db = 6.0;
    bad_gain.max_gain_db = 0.0;
    assert!(validate_caps(&bad_gain).is_err());

    assert!(validate_sample_rate(4_000).is_err());
    assert!(validate_sample_rate(48_000).is_ok());
    Ok(())
}

#[test]
fn pan_laws_and_gain_conversions_are_consistent() -> Result<(), String> {
    let (l_lin, r_lin) = compute_pan_gains(0.0, PanLaw::Linear).map_err(|e| e.to_string())?;
    assert!((l_lin - 0.5).abs() < 1e-6);
    assert!((r_lin - 0.5).abs() < 1e-6);

    let (l_eq, r_eq) = compute_pan_gains(0.0, PanLaw::EqualPower3Db).map_err(|e| e.to_string())?;
    assert!((l_eq * l_eq + r_eq * r_eq - 1.0).abs() < 1e-6);

    let (l_6, r_6) = compute_pan_gains(0.0, PanLaw::EqualPower6Db).map_err(|e| e.to_string())?;
    assert!((l_6 - 0.5).abs() < 1e-6);
    assert!((r_6 - 0.5).abs() < 1e-6);

    let g =
        compute_stereo_gain(-6.0, -1.0, PanLaw::Linear, false, true).map_err(|e| e.to_string())?;
    assert!(g.left_linear < 0.0);
    assert!(g.right_linear.abs() < 1e-9);

    let muted = compute_stereo_gain(0.0, 0.0, PanLaw::EqualPower3Db, true, false)
        .map_err(|e| e.to_string())?;
    assert!(muted.left_linear.abs() < 1e-9);
    assert!(muted.right_linear.abs() < 1e-9);

    let lin = db_to_linear(6.0);
    assert!((linear_to_db(lin) - 6.0).abs() < 1e-4);
    Ok(())
}

#[test]
fn router_enforces_unique_inputs_and_hardware_caps() -> Result<(), String> {
    let mut caps = AsioHardwareCaps::default();
    caps.supports_input_gain = false;
    caps.supports_stereo_pan = false;
    caps.supports_phase_invert = false;
    let mut router = DirectMonitorRouter::new(caps).map_err(|e| e.to_string())?;

    let mut r1 = sample_route("vocal", 0);
    router.add_route(r1.clone()).map_err(|e| e.to_string())?;
    assert_eq!(router.route_count(), 1);
    assert!(router.active_input_channels().contains(&0));

    let dup_input = sample_route("guitar", 0);
    assert!(router.add_route(dup_input).is_err());

    assert!(router.set_gain_db("vocal", -3.0).is_err());
    assert!(router.set_pan("vocal", 0.5).is_err());
    assert!(router.set_phase_inverted("vocal", true).is_err());

    r1.route_id = "bad-pair".to_string();
    r1.input_channel = 1;
    r1.output_left = 2;
    r1.output_right = 2;
    assert!(router.add_route(r1).is_err());
    Ok(())
}

#[test]
fn router_evaluates_direct_vs_bypass_and_latency_saved() -> Result<(), String> {
    let mut router =
        DirectMonitorRouter::new(AsioHardwareCaps::default()).map_err(|e| e.to_string())?;
    router
        .add_route(sample_route("ch1", 0))
        .map_err(|e| e.to_string())?;

    let t = nominal_transport();
    let eval = router
        .evaluate_route("ch1", &t)
        .map_err(|e| e.to_string())?;
    assert!(eval.hardware_active);
    assert!(!eval.software_path_active);
    assert_eq!(eval.effective_bypass_reason, BypassReason::None);
    assert_eq!(eval.effective_latency_samples, 16);
    assert_eq!(eval.latency_saved_samples, 240);
    assert!((eval.latency_saved_ms - 5.0).abs() < 1e-6);

    assert!(
        router
            .set_latency_bypass("ch1", true, BypassReason::None)
            .is_err()
    );
    router
        .set_latency_bypass("ch1", true, BypassReason::SoftwareFxMonitoring)
        .map_err(|e| e.to_string())?;
    let eval_byp = router
        .evaluate_route("ch1", &t)
        .map_err(|e| e.to_string())?;
    assert!(!eval_byp.hardware_active);
    assert!(eval_byp.software_path_active);
    assert_eq!(
        eval_byp.effective_bypass_reason,
        BypassReason::SoftwareFxMonitoring
    );
    assert_eq!(eval_byp.latency_saved_samples, 0);

    router
        .set_latency_bypass("ch1", false, BypassReason::None)
        .map_err(|e| e.to_string())?;
    let mut sr_mismatch = t.clone();
    sr_mismatch.sample_rate_hz = 44_100;
    let eval_sr = router
        .evaluate_route("ch1", &sr_mismatch)
        .map_err(|e| e.to_string())?;
    assert!(!eval_sr.hardware_active);
    assert_eq!(
        eval_sr.effective_bypass_reason,
        BypassReason::SampleRateMismatch
    );
    Ok(())
}

#[test]
fn mode_transitions_and_audit_log_work_cleanly() -> Result<(), String> {
    let mut router =
        DirectMonitorRouter::new(AsioHardwareCaps::default()).map_err(|e| e.to_string())?;
    let mut route = sample_route("bass", 2);
    route.mode = DirectMonitorMode::PlaybackPausedOnly;
    router.add_route(route).map_err(|e| e.to_string())?;

    let mut playing = nominal_transport();
    playing.is_playing = true;
    let eval_play = router
        .evaluate_route("bass", &playing)
        .map_err(|e| e.to_string())?;
    assert!(!eval_play.hardware_active);
    assert!(!eval_play.software_path_active);

    playing.is_recording = true;
    let eval_rec = router
        .evaluate_route("bass", &playing)
        .map_err(|e| e.to_string())?;
    assert!(eval_rec.hardware_active);

    let sig = router.route_signature();
    assert!(sig.contains("bass:2-0:1"));
    assert!(!router.audit_log().is_empty());

    let removed = router.remove_route("bass").map_err(|e| e.to_string())?;
    assert_eq!(removed.input_channel, 2);
    assert_eq!(router.route_count(), 0);
    router.clear_audit_log();
    assert!(router.audit_log().is_empty());
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese_and_non_empty() {
    let errs = [
        MonitoringError::InvalidInputChannel("通道 99".to_string()),
        MonitoringError::InvalidOutputPair("(0, 0)".to_string()),
        MonitoringError::DuplicateRoute("dup".to_string()),
        MonitoringError::GainOutOfRange("+30 dB".to_string()),
        MonitoringError::PanOutOfRange("2.0".to_string()),
        MonitoringError::InvalidLatencyBudget("0 Hz".to_string()),
        MonitoringError::RouteNotFound("missing".to_string()),
        MonitoringError::CapabilityUnsupported("pan".to_string()),
        MonitoringError::ChannelMismatch("L=R".to_string()),
        MonitoringError::InvalidStateTransition("invalid".to_string()),
    ];
    for e in errs {
        let msg = e.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
