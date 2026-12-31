use super::{
    CueBusConfig, CueBusOutputMode, CueMonitorError, CueMonitorMatrixSpec, CueSendRoute,
    CueSourceChannel, HearingSafetyLimiterConfig, TalkbackDuckConfig, TapPoint,
};

fn build_demo_matrix() -> Result<CueMonitorMatrixSpec, CueMonitorError> {
    let mut matrix = CueMonitorMatrixSpec::new(TalkbackDuckConfig::default())?;
    matrix.add_source(CueSourceChannel {
        id: 1,
        name: "主唱麦克风".to_string(),
        channel_fader_db_x10: -60,
        channel_muted: false,
        default_tap: TapPoint::PreFader,
    })?;
    matrix.add_source(CueSourceChannel {
        id: 2,
        name: "节奏吉他".to_string(),
        channel_fader_db_x10: -30,
        channel_muted: true,
        default_tap: TapPoint::PostFader,
    })?;
    matrix.add_bus(CueBusConfig {
        id: 10,
        name: "主唱返听耳机".to_string(),
        output_mode: CueBusOutputMode::Stereo,
        master_gain_db_x10: 0,
        master_muted: false,
        talkback_receive: true,
        safety_limiter: HearingSafetyLimiterConfig::default(),
    })?;
    matrix.add_bus(CueBusConfig {
        id: 20,
        name: "鼓手返听单声道".to_string(),
        output_mode: CueBusOutputMode::MonoSum,
        master_gain_db_x10: -20,
        master_muted: false,
        talkback_receive: false,
        safety_limiter: HearingSafetyLimiterConfig {
            ceiling_db_x10: -30,
            overload_dim_db_x10: 50,
            ..HearingSafetyLimiterConfig::default()
        },
    })?;
    Ok(matrix)
}

#[test]
fn pre_and_post_fader_switching_works() -> Result<(), CueMonitorError> {
    let mut matrix = build_demo_matrix()?;
    matrix.upsert_send(CueSendRoute {
        source_id: 1,
        bus_id: 10,
        tap_point: TapPoint::PreFader,
        send_gain_db_x10: 0,
        pan: -10,
        muted: false,
    })?;
    let pre = matrix.compute_effective_send_gain_db_x10(1, 10, false, true, 0)?;
    assert_eq!(pre, Some(0));

    matrix.set_send_tap_point(1, 10, TapPoint::PostFader)?;
    let post = matrix.compute_effective_send_gain_db_x10(1, 10, false, true, 0)?;
    assert_eq!(post, Some(-60));

    matrix.upsert_send(CueSendRoute {
        source_id: 2,
        bus_id: 10,
        tap_point: TapPoint::PostFader,
        send_gain_db_x10: 0,
        pan: 25,
        muted: false,
    })?;
    let muted_post = matrix.compute_effective_send_gain_db_x10(2, 10, false, true, 0)?;
    assert_eq!(muted_post, None);

    matrix.set_send_tap_point(2, 10, TapPoint::PreFader)?;
    let muted_pre = matrix.compute_effective_send_gain_db_x10(2, 10, false, true, 0)?;
    assert_eq!(muted_pre, Some(0));
    Ok(())
}

#[test]
fn talkback_ducking_and_budget_enforcement() -> Result<(), CueMonitorError> {
    let mut matrix = build_demo_matrix()?;
    matrix.upsert_send(CueSendRoute {
        source_id: 1,
        bus_id: 10,
        tap_point: TapPoint::PreFader,
        send_gain_db_x10: 0,
        pan: 0,
        muted: false,
    })?;
    matrix.upsert_send(CueSendRoute {
        source_id: 1,
        bus_id: 20,
        tap_point: TapPoint::PreFader,
        send_gain_db_x10: 0,
        pan: 0,
        muted: false,
    })?;

    let ducked = matrix.compute_effective_send_gain_db_x10(1, 10, true, true, 60)?;
    assert_eq!(ducked, Some(-180));

    let no_rx = matrix.compute_effective_send_gain_db_x10(1, 20, true, true, 60)?;
    assert_eq!(no_rx, Some(-50));

    let err = matrix.evaluate_talkback_duck_db_x10(10, true, true, 180);
    assert!(matches!(
        err,
        Err(CueMonitorError::DuckBudgetExceeded {
            effective_db_x10: 300,
            max_budget_db_x10: 240,
        })
    ));

    matrix.update_talkback(TalkbackDuckConfig {
        bypass_on_playback_stop: true,
        priority_target_buses: vec![10],
        ..TalkbackDuckConfig::default()
    })?;
    let stopped = matrix.evaluate_talkback_duck_db_x10(10, true, false, 0)?;
    assert_eq!(stopped, 0);
    Ok(())
}

#[test]
fn hearing_safety_limiter_and_overload_dim() -> Result<(), CueMonitorError> {
    let mut matrix = build_demo_matrix()?;
    matrix.upsert_send(CueSendRoute {
        source_id: 1,
        bus_id: 20,
        tap_point: TapPoint::PreFader,
        send_gain_db_x10: 100,
        pan: 0,
        muted: false,
    })?;
    let snap = matrix.evaluate_bus_snapshot(20, false, true, 0)?;
    assert_eq!(snap.active_send_count, 1);
    assert_eq!(snap.pre_fader_count, 1);
    assert_eq!(snap.post_fader_count, 0);
    assert_eq!(snap.raw_peak_estimate_db_x10, 50);
    assert!(snap.limiter_engaged);
    assert_eq!(snap.limiter_reduction_db_x10, 80);
    assert!(snap.safety_budget_exceeded);
    assert_eq!(snap.limited_output_db_x10, -80);

    let all = matrix.evaluate_all_snapshots(false, true, 0)?;
    assert_eq!(all.len(), 2);
    Ok(())
}

#[test]
fn chinese_error_messages_and_validation() -> Result<(), CueMonitorError> {
    let err_duck = CueMonitorMatrixSpec::new(TalkbackDuckConfig {
        attenuation_db_x10: 10,
        ..TalkbackDuckConfig::default()
    });
    match err_duck {
        Err(err) => assert!(err.to_string().contains("对讲闪避衰减量")),
        Ok(_) => return Err(CueMonitorError::InvalidName),
    }

    let mut matrix = build_demo_matrix()?;
    let err_dup = matrix.add_bus(CueBusConfig {
        id: 10,
        name: "重复总线".to_string(),
        output_mode: CueBusOutputMode::Stereo,
        master_gain_db_x10: 0,
        master_muted: false,
        talkback_receive: true,
        safety_limiter: HearingSafetyLimiterConfig::default(),
    });
    match err_dup {
        Err(err) => assert!(err.to_string().contains("重复")),
        Ok(_) => return Err(CueMonitorError::InvalidName),
    }

    let err_ceil = matrix.add_bus(CueBusConfig {
        id: 30,
        name: "非法阈值".to_string(),
        output_mode: CueBusOutputMode::DualMono,
        master_gain_db_x10: 0,
        master_muted: false,
        talkback_receive: true,
        safety_limiter: HearingSafetyLimiterConfig {
            ceiling_db_x10: 0,
            ..HearingSafetyLimiterConfig::default()
        },
    });
    match err_ceil {
        Err(err) => assert!(err.to_string().contains("听力安全限幅阈值")),
        Ok(_) => return Err(CueMonitorError::InvalidName),
    }

    matrix.set_bus_master_gain(10, -30)?;
    matrix.set_bus_muted(10, true)?;
    matrix.validate_all()?;
    assert_eq!(matrix.sources().len(), 2);
    assert_eq!(matrix.buses().len(), 2);
    assert_eq!(matrix.routes().len(), 0);
    Ok(())
}
