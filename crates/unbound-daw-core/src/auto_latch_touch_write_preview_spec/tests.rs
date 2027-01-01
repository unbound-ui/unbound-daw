use super::{
    AutomationEngineConfig, AutomationEnvelope, AutomationEvent, AutomationMode,
    AutomationModeEngine, AutomationSpecError, AutomationWritePhase, BreakpointThinningConfig,
    GlideCurveKind, PreviewSandboxState, PunchTarget, TrimUnit, WriteDowngradePolicy,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn test_mode_metadata_and_validation_errors() {
    assert!(!AutomationMode::Off.reads_envelope());
    assert!(AutomationMode::Read.reads_envelope());
    assert!(!AutomationMode::Read.is_write_capable());
    assert!(AutomationMode::Touch.is_write_capable());
    assert!(AutomationMode::TrimLatch.is_trim());
    assert_eq!(AutomationMode::TrimTouch.label_zh(), "微调触碰");

    let mut bad_cfg = AutomationEngineConfig::default();
    bad_cfg.auto_match_time_ms = 60_001;
    let err = AutomationModeEngine::new(bad_cfg);
    assert_eq!(
        err,
        Err(AutomationSpecError::InvalidAutoMatchTime { ms: 60_001 })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("自动回归时间"));
    }

    let mut zero_ppq = AutomationEngineConfig::default();
    zero_ppq.ppq = 0;
    assert_eq!(
        AutomationModeEngine::new(zero_ppq),
        Err(AutomationSpecError::InvalidPpq)
    );

    let mut bad_bpm = AutomationEngineConfig::default();
    bad_bpm.tempo_bpm = 0.0;
    assert_eq!(
        AutomationModeEngine::new(bad_bpm),
        Err(AutomationSpecError::InvalidTempoBpm)
    );
}

#[test]
fn test_touch_mode_glide_return_linear_and_smoothstep() -> Result<(), AutomationSpecError> {
    let mut cfg = AutomationEngineConfig::default();
    cfg.ppq = 960;
    cfg.tempo_bpm = 120.0;
    cfg.auto_match_time_ms = 500;
    cfg.glide_curve = GlideCurveKind::Linear;

    let mut engine = AutomationModeEngine::new(cfg)?;
    engine.register_lane(
        "track1.volume",
        AutomationMode::Touch,
        TrimUnit::NormalizedDelta,
        0.2,
        0.0,
        1.0,
    )?;
    engine.set_base_point("track1.volume", 0, 0.2)?;
    engine.set_base_point("track1.volume", 10_000, 0.2)?;

    engine.handle_event(AutomationEvent::TransportStart { tick: 0 })?;
    assert_eq!(
        engine.lane("track1.volume")?.phase(),
        AutomationWritePhase::Armed
    );

    let down = engine.handle_event(AutomationEvent::TouchDown {
        parameter_id: "track1.volume".to_string(),
        tick: 1000,
        value: 0.8,
    })?;
    assert_eq!(down[0].current_phase, AutomationWritePhase::Writing);
    assert!(down[0].wrote_to_envelope);
    assert!(approx_eq(down[0].effective_value, 0.8, 1e-9));

    let up = engine.handle_event(AutomationEvent::TouchUp {
        parameter_id: "track1.volume".to_string(),
        tick: 2000,
    })?;
    assert_eq!(up[0].current_phase, AutomationWritePhase::GlidingBack);
    let glide_ticks = cfg.ms_to_ticks(500);
    assert_eq!(glide_ticks, 960);

    let mid = engine.handle_event(AutomationEvent::TransportAdvance {
        tick: 2000 + glide_ticks / 2,
    })?;
    assert_eq!(mid[0].current_phase, AutomationWritePhase::GlidingBack);
    assert!(mid[0].wrote_to_envelope);
    assert!(approx_eq(mid[0].effective_value, 0.5, 1e-6));

    let done = engine.handle_event(AutomationEvent::TransportAdvance {
        tick: 2000 + glide_ticks,
    })?;
    assert_eq!(done[0].current_phase, AutomationWritePhase::Armed);
    assert!(approx_eq(done[0].effective_value, 0.2, 1e-6));
    assert!(engine.lane("track1.volume")?.glide().is_none());

    Ok(())
}

#[test]
fn test_touch_mode_retouch_interrupts_glide_and_zero_match_time() -> Result<(), AutomationSpecError>
{
    let mut cfg = AutomationEngineConfig::default();
    cfg.auto_match_time_ms = 500;
    cfg.glide_curve = GlideCurveKind::EaseOutCubic;

    let mut engine = AutomationModeEngine::new(cfg)?;
    engine.register_lane(
        "pan",
        AutomationMode::Touch,
        TrimUnit::NormalizedDelta,
        0.0,
        -1.0,
        1.0,
    )?;
    engine.set_base_point("pan", 0, 0.0)?;
    engine.set_base_point("pan", 5000, 0.0)?;

    engine.handle_event(AutomationEvent::TransportStart { tick: 0 })?;
    engine.handle_event(AutomationEvent::TouchDown {
        parameter_id: "pan".to_string(),
        tick: 500,
        value: 0.9,
    })?;
    engine.handle_event(AutomationEvent::TouchUp {
        parameter_id: "pan".to_string(),
        tick: 1000,
    })?;
    assert_eq!(
        engine.lane("pan")?.phase(),
        AutomationWritePhase::GlidingBack
    );

    let retouch = engine.handle_event(AutomationEvent::TouchDown {
        parameter_id: "pan".to_string(),
        tick: 1200,
        value: -0.6,
    })?;
    assert_eq!(retouch[0].current_phase, AutomationWritePhase::Writing);
    assert!(engine.lane("pan")?.glide().is_none());
    assert!(approx_eq(retouch[0].effective_value, -0.6, 1e-9));

    let mut instant_cfg = AutomationEngineConfig::default();
    instant_cfg.auto_match_time_ms = 0;
    let mut instant_engine = AutomationModeEngine::new(instant_cfg)?;
    instant_engine.register_lane(
        "cutoff",
        AutomationMode::Touch,
        TrimUnit::NormalizedDelta,
        0.3,
        0.0,
        1.0,
    )?;
    instant_engine.set_base_point("cutoff", 0, 0.3)?;
    instant_engine.handle_event(AutomationEvent::TransportStart { tick: 0 })?;
    instant_engine.handle_event(AutomationEvent::TouchDown {
        parameter_id: "cutoff".to_string(),
        tick: 100,
        value: 0.9,
    })?;
    let instant_up = instant_engine.handle_event(AutomationEvent::TouchUp {
        parameter_id: "cutoff".to_string(),
        tick: 200,
    })?;
    assert_eq!(instant_up[0].current_phase, AutomationWritePhase::Armed);
    assert!(instant_up[0].wrote_to_envelope);
    assert!(approx_eq(instant_up[0].effective_value, 0.3, 1e-9));

    Ok(())
}

#[test]
fn test_latch_mode_holds_until_stop_or_manual_release() -> Result<(), AutomationSpecError> {
    let mut engine = AutomationModeEngine::new(AutomationEngineConfig::default())?;
    engine.register_lane(
        "send_a",
        AutomationMode::Latch,
        TrimUnit::NormalizedDelta,
        0.1,
        0.0,
        1.0,
    )?;
    engine.set_base_point("send_a", 0, 0.1)?;

    engine.handle_event(AutomationEvent::TransportStart { tick: 0 })?;
    engine.handle_event(AutomationEvent::TouchDown {
        parameter_id: "send_a".to_string(),
        tick: 480,
        value: 0.75,
    })?;
    let up = engine.handle_event(AutomationEvent::TouchUp {
        parameter_id: "send_a".to_string(),
        tick: 960,
    })?;
    assert_eq!(up[0].current_phase, AutomationWritePhase::Latched);

    let adv = engine.handle_event(AutomationEvent::TransportAdvance { tick: 1920 })?;
    assert_eq!(adv[0].current_phase, AutomationWritePhase::Latched);
    assert!(adv[0].wrote_to_envelope);
    assert!(approx_eq(adv[0].effective_value, 0.75, 1e-9));

    let rel = engine.handle_event(AutomationEvent::ReleaseLatch {
        parameter_id: "send_a".to_string(),
        tick: 2400,
    })?;
    assert_eq!(rel[0].current_phase, AutomationWritePhase::Armed);
    assert!(approx_eq(rel[0].effective_value, 0.1, 1e-9));

    engine.handle_event(AutomationEvent::TouchDown {
        parameter_id: "send_a".to_string(),
        tick: 2880,
        value: 0.65,
    })?;
    engine.handle_event(AutomationEvent::TouchUp {
        parameter_id: "send_a".to_string(),
        tick: 3000,
    })?;
    let stop = engine.handle_event(AutomationEvent::TransportStop { tick: 3600 })?;
    assert_eq!(stop[0].current_phase, AutomationWritePhase::Idle);
    assert!(stop[0].wrote_to_envelope);
    assert!(approx_eq(
        engine.lane("send_a")?.envelope().evaluate(3600),
        0.65,
        1e-9
    ));

    Ok(())
}

#[test]
fn test_write_mode_overwrites_immediately_and_downgrades_on_stop() -> Result<(), AutomationSpecError>
{
    let mut cfg = AutomationEngineConfig::default();
    cfg.write_downgrade_policy = WriteDowngradePolicy::ToLatch;
    let mut engine = AutomationModeEngine::new(cfg)?;
    engine.register_lane(
        "master.gain",
        AutomationMode::Write,
        TrimUnit::NormalizedDelta,
        0.5,
        0.0,
        1.0,
    )?;
    engine.set_base_point("master.gain", 0, 0.9)?;

    let start = engine.handle_event(AutomationEvent::TransportStart { tick: 0 })?;
    assert_eq!(start[0].current_phase, AutomationWritePhase::Writing);
    assert!(start[0].wrote_to_envelope);
    assert!(approx_eq(start[0].effective_value, 0.5, 1e-9));

    engine.handle_event(AutomationEvent::FaderMove {
        parameter_id: "master.gain".to_string(),
        tick: 480,
        value: 0.4,
    })?;
    let stop = engine.handle_event(AutomationEvent::TransportStop { tick: 960 })?;
    assert!(stop[0].downgraded_from_write);
    assert_eq!(stop[0].current_mode, AutomationMode::Latch);
    assert_eq!(engine.lane("master.gain")?.downgrade_count(), 1);
    assert!(approx_eq(
        engine.lane("master.gain")?.envelope().evaluate(960),
        0.4,
        1e-9
    ));

    Ok(())
}

#[test]
fn test_preview_sandbox_isolation_and_punch_modes_with_thinning() -> Result<(), AutomationSpecError>
{
    let mut cfg = AutomationEngineConfig::default();
    cfg.exit_preview_after_punch = false;
    cfg.thinning = BreakpointThinningConfig {
        min_tick_gap: 20,
        value_epsilon: 0.005,
        collinear_epsilon: 0.002,
    };

    let mut engine = AutomationModeEngine::new(cfg)?;
    engine.register_lane(
        "eq.low",
        AutomationMode::Touch,
        TrimUnit::NormalizedDelta,
        0.2,
        0.0,
        1.0,
    )?;
    engine.set_base_point("eq.low", 0, 0.2)?;
    engine.set_base_point("eq.low", 500, 0.2)?;
    engine.set_base_point("eq.low", 1000, 0.2)?;
    engine.set_base_point("eq.low", 2000, 0.2)?;

    let captured = engine.enter_preview(true)?;
    assert_eq!(captured, 1);
    assert_eq!(engine.preview_state(), PreviewSandboxState::Capturing);

    engine.handle_event(AutomationEvent::TransportStart { tick: 0 })?;
    let mv = engine.handle_event(AutomationEvent::FaderMove {
        parameter_id: "eq.low".to_string(),
        tick: 600,
        value: 0.85,
    })?;
    assert!(mv[0].captured_in_preview);
    assert!(!mv[0].wrote_to_envelope);
    assert!(approx_eq(
        engine.effective_value("eq.low", 600)?,
        0.85,
        1e-9
    ));
    assert!(approx_eq(
        engine.lane("eq.low")?.envelope().evaluate(600),
        0.2,
        1e-9
    ));

    engine.suspend_preview()?;
    assert_eq!(engine.preview_state(), PreviewSandboxState::Suspended);
    assert!(approx_eq(engine.effective_value("eq.low", 600)?, 0.2, 1e-9));
    engine.resume_preview()?;
    assert!(approx_eq(
        engine.effective_value("eq.low", 600)?,
        0.85,
        1e-9
    ));

    let bad_sel = engine.punch_preview(
        PunchTarget::PunchToSelection {
            start_tick: 1200,
            end_tick: 1200,
        },
        true,
    );
    assert_eq!(
        bad_sel,
        Err(AutomationSpecError::InvalidSelectionRange {
            start_tick: 1200,
            end_tick: 1200
        })
    );

    let sel_summary = engine.punch_preview(
        PunchTarget::PunchToSelection {
            start_tick: 600,
            end_tick: 1400,
        },
        true,
    )?;
    assert!(!sel_summary.exited_preview);
    assert!(sel_summary.affected_parameters.contains("eq.low"));
    assert!(approx_eq(
        engine.lane("eq.low")?.envelope().evaluate(599),
        0.2,
        1e-9
    ));
    assert!(approx_eq(
        engine.lane("eq.low")?.envelope().evaluate(1000),
        0.85,
        1e-9
    ));
    assert!(approx_eq(
        engine.lane("eq.low")?.envelope().evaluate(1401),
        0.2,
        1e-9
    ));

    engine.handle_event(AutomationEvent::TouchDown {
        parameter_id: "eq.low".to_string(),
        tick: 1500,
        value: 0.6,
    })?;
    engine.punch_preview(PunchTarget::PunchToEnd { from_tick: 1500 }, true)?;
    assert!(approx_eq(
        engine.lane("eq.low")?.envelope().evaluate(1900),
        0.6,
        1e-9
    ));

    engine.handle_event(AutomationEvent::TouchDown {
        parameter_id: "eq.low".to_string(),
        tick: 1600,
        value: 0.42,
    })?;
    engine.punch_preview(PunchTarget::PunchToAll, true)?;
    assert_eq!(engine.lane("eq.low")?.envelope().len(), 1);
    assert!(approx_eq(
        engine.lane("eq.low")?.envelope().evaluate(0),
        0.42,
        1e-9
    ));

    engine.discard_preview();
    assert_eq!(engine.preview_state(), PreviewSandboxState::Inactive);
    assert_eq!(
        engine.punch_preview(PunchTarget::PunchToAll, true),
        Err(AutomationSpecError::PreviewNotActive)
    );

    Ok(())
}

#[test]
fn test_trim_normalized_and_db_commit_with_rollback() -> Result<(), AutomationSpecError> {
    let mut engine = AutomationModeEngine::new(AutomationEngineConfig::default())?;
    engine.register_lane(
        "bus.level",
        AutomationMode::TrimLatch,
        TrimUnit::DecibelDelta,
        0.5,
        0.0,
        1.0,
    )?;
    engine.set_base_point("bus.level", 0, 0.5)?;
    engine.set_base_point("bus.level", 2000, 0.5)?;

    engine.handle_event(AutomationEvent::TransportStart { tick: 0 })?;
    let td = engine.handle_event(AutomationEvent::TouchDown {
        parameter_id: "bus.level".to_string(),
        tick: 500,
        value: -6.020599913279624,
    })?;
    assert!(td[0].wrote_to_trim);
    assert!(!td[0].wrote_to_envelope);
    assert!(approx_eq(td[0].effective_value, 0.25, 1e-4));

    engine.handle_event(AutomationEvent::TouchUp {
        parameter_id: "bus.level".to_string(),
        tick: 1000,
    })?;
    let adv = engine.handle_event(AutomationEvent::TransportAdvance { tick: 1500 })?;
    assert_eq!(adv[0].current_phase, AutomationWritePhase::Latched);
    assert!(approx_eq(adv[0].effective_value, 0.25, 1e-4));

    engine.handle_event(AutomationEvent::TransportStop { tick: 1500 })?;
    let tx = engine.commit_trim_transaction("bus.level", false)?;
    assert_eq!(tx.affected_start_tick, 500);
    assert_eq!(tx.affected_end_tick, 1500);
    assert!(engine.lane("bus.level")?.trim_layer().is_empty());
    assert!(approx_eq(
        engine.lane("bus.level")?.envelope().evaluate(1000),
        0.25,
        1e-4
    ));
    assert!(approx_eq(
        engine.lane("bus.level")?.envelope().evaluate(0),
        0.5,
        1e-4
    ));

    engine.rollback_trim_transaction(&tx)?;
    assert!(approx_eq(
        engine.lane("bus.level")?.envelope().evaluate(1000),
        0.5,
        1e-6
    ));

    engine.register_lane(
        "filter.res",
        AutomationMode::TrimTouch,
        TrimUnit::NormalizedDelta,
        0.4,
        0.0,
        1.0,
    )?;
    engine.set_base_point("filter.res", 0, 0.4)?;
    engine.set_base_point("filter.res", 4000, 0.4)?;
    engine.handle_event(AutomationEvent::TransportStart { tick: 0 })?;
    engine.handle_event(AutomationEvent::TouchDown {
        parameter_id: "filter.res".to_string(),
        tick: 500,
        value: 0.3,
    })?;
    assert!(approx_eq(
        engine.effective_value("filter.res", 500)?,
        0.7,
        1e-9
    ));
    engine.handle_event(AutomationEvent::TouchUp {
        parameter_id: "filter.res".to_string(),
        tick: 1000,
    })?;
    let glide_end = 1000
        + engine
            .config()
            .ms_to_ticks(engine.config().auto_match_time_ms);
    engine.handle_event(AutomationEvent::TransportAdvance { tick: glide_end })?;
    assert_eq!(
        engine.lane("filter.res")?.phase(),
        AutomationWritePhase::Armed
    );
    assert!(approx_eq(
        engine.effective_value("filter.res", glide_end)?,
        0.4,
        1e-6
    ));
    let norm_tx = engine.commit_trim_transaction("filter.res", true)?;
    assert!(approx_eq(
        engine.lane("filter.res")?.envelope().evaluate(500),
        0.7,
        1e-6
    ));
    assert!(norm_tx.merged_point_count >= 2);

    Ok(())
}

#[test]
fn test_envelope_thinning_and_error_guards() -> Result<(), AutomationSpecError> {
    let mut env = AutomationEnvelope::new(0.0, 0.0, 1.0)?;
    env.set_point(0, 0.0)?;
    env.set_point(100, 0.25)?;
    env.set_point(200, 0.5)?;
    env.set_point(300, 0.75)?;
    env.set_point(400, 1.0)?;

    let removed = env.thin_breakpoints(&BreakpointThinningConfig::default())?;
    assert_eq!(removed, 3);
    assert_eq!(env.len(), 2);

    let mut engine = AutomationModeEngine::new(AutomationEngineConfig::default())?;
    assert_eq!(
        engine.handle_event(AutomationEvent::TransportAdvance { tick: 100 }),
        Err(AutomationSpecError::TransportNotRunning)
    );
    engine.register_lane(
        "aux",
        AutomationMode::Read,
        TrimUnit::NormalizedDelta,
        0.5,
        0.0,
        1.0,
    )?;
    engine.handle_event(AutomationEvent::TransportStart { tick: 500 })?;
    assert_eq!(
        engine.handle_event(AutomationEvent::TransportAdvance { tick: 400 }),
        Err(AutomationSpecError::InvalidTickOrder {
            current: 500,
            next: 400
        })
    );
    assert_eq!(
        engine.commit_trim_transaction("aux", false),
        Err(AutomationSpecError::TrimModeRequired)
    );
    engine.set_lane_mode("aux", AutomationMode::TrimLatch)?;
    assert_eq!(
        engine.commit_trim_transaction("aux", false),
        Err(AutomationSpecError::TrimBufferEmpty)
    );

    Ok(())
}
