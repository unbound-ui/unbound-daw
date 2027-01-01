use super::{
    ExposureBudgetSpec, HearingAlertLevel, HearingLimiterSpec, IemBusSpec, InputSendSpec,
    LiveMonitorIemError, MonitorChannelMode, SendTapPoint, TalkbackDuckingSpec,
    apply_talkback_ducking, build_monitor_rig_plan, compute_bus_mix_summary,
    compute_limiter_gain_reduction_db, db_to_linear, evaluate_exposure_alert, linear_to_db,
    process_stereo_frame, validate_bus_spec,
};

fn default_limiter() -> HearingLimiterSpec {
    HearingLimiterSpec {
        ceiling_db: -3.0,
        true_peak_limit_db: -1.0,
        attack_ms: 0.5,
        release_ms: 80.0,
        lookahead_ms: 2.0,
        stereo_linked: true,
    }
}

fn default_exposure() -> ExposureBudgetSpec {
    ExposureBudgetSpec {
        warning_db: 85.0,
        trip_db: 100.0,
        max_duration_min: 120.0,
        current_sustained_db: 78.0,
        accumulated_min: 30.0,
    }
}

fn default_ducking(active: bool) -> TalkbackDuckingSpec {
    TalkbackDuckingSpec {
        enabled: true,
        duck_depth_db: 12.0,
        hold_ms: 250.0,
        release_ms: 300.0,
        active,
    }
}

fn sample_send(id: &str, gain_db: f64, pan: f64, is_talkback: bool) -> InputSendSpec {
    InputSendSpec {
        source_id: id.to_owned(),
        label: id.to_owned(),
        tap_point: SendTapPoint::PreFader,
        gain_db,
        pan,
        muted: false,
        solo: false,
        stereo_linked: false,
        is_talkback,
    }
}

fn sample_bus(bus_id: &str, sends: Vec<InputSendSpec>) -> IemBusSpec {
    IemBusSpec {
        bus_id: bus_id.to_owned(),
        performer_label: "主唱".to_owned(),
        channel_mode: MonitorChannelMode::Stereo,
        master_trim_db: 0.0,
        limiter: default_limiter(),
        exposure: default_exposure(),
        ducking: default_ducking(false),
        sends,
    }
}

#[test]
fn db_and_linear_round_trip() {
    let lin = db_to_linear(-6.0);
    let back = linear_to_db(lin);
    assert!((back + 6.0).abs() < 1e-6);
    assert_eq!(db_to_linear(-140.0), 0.0);
    assert_eq!(linear_to_db(0.0), -120.0);
}

#[test]
fn labels_are_simplified_chinese() {
    assert_eq!(MonitorChannelMode::Mono.label_zh(), "单声道耳返");
    assert_eq!(MonitorChannelMode::Stereo.label_zh(), "立体声耳返");
    assert_eq!(MonitorChannelMode::DualMono.label_zh(), "双单声道耳返");
    assert_eq!(SendTapPoint::PreFader.label_zh(), "推子前");
    assert_eq!(SendTapPoint::PostFader.label_zh(), "推子后");
    assert_eq!(SendTapPoint::PostEq.label_zh(), "均衡后");
    assert_eq!(HearingAlertLevel::Safe.label_zh(), "安全");
    assert_eq!(HearingAlertLevel::Warning.label_zh(), "预警");
    assert_eq!(HearingAlertLevel::Critical.label_zh(), "高危限幅");
    assert_eq!(HearingAlertLevel::Muted.label_zh(), "保护静音");
}

#[test]
fn valid_stereo_mix_sums_without_limiting() {
    let bus = sample_bus(
        "iem_vox",
        vec![
            sample_send("vocal", -12.0, 0.0, false),
            sample_send("guitar_l", -15.0, -1.0, false),
        ],
    );
    let summary = compute_bus_mix_summary(&bus);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.active_send_count, 2);
        assert_eq!(s.gain_reduction_db, 0.0);
        assert_eq!(s.alert_level, HearingAlertLevel::Safe);
        assert!(s.summed_left_db > s.summed_right_db);
    }
}

#[test]
fn solo_and_mute_filter_active_sends() {
    let mut s1 = sample_send("vocal", -6.0, 0.0, false);
    s1.solo = true;
    let s2 = sample_send("drums", 0.0, 0.0, false);
    let mut s3 = sample_send("click", -3.0, 0.0, false);
    s3.solo = true;
    s3.muted = true;
    let bus = sample_bus("iem_solo", vec![s1, s2, s3]);
    let summary = compute_bus_mix_summary(&bus);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert!(s.solo_active);
        assert_eq!(s.active_send_count, 1);
    }
}

#[test]
fn talkback_ducking_attenuates_non_talkback_only() {
    let duck = default_ducking(true);
    let music = apply_talkback_ducking(-6.0, false, &duck, "iem_1");
    let tb = apply_talkback_ducking(-6.0, true, &duck, "iem_1");
    assert_eq!(music, Ok(-18.0));
    assert_eq!(tb, Ok(-6.0));
}

#[test]
fn limiter_engages_and_escalates_alert() {
    let bus = sample_bus(
        "iem_hot",
        vec![
            sample_send("lead", 9.0, 0.0, false),
            sample_send("synth", 9.0, 0.0, false),
        ],
    );
    let summary = compute_bus_mix_summary(&bus);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert!(s.gain_reduction_db > 6.0);
        assert_eq!(s.alert_level, HearingAlertLevel::Critical);
        assert!((s.post_limiter_left_db - (-3.0)).abs() < 1e-6);
    }
}

#[test]
fn exposure_budget_triggers_warning_and_mute() {
    let mut exp = default_exposure();
    exp.current_sustained_db = 88.0;
    let warn = evaluate_exposure_alert(&exp, "iem_1");
    assert!(warn.is_ok());
    if let Ok((lvl, ratio)) = warn {
        assert_eq!(lvl, HearingAlertLevel::Warning);
        assert!((ratio - 0.25).abs() < 1e-6);
    }

    exp.current_sustained_db = 101.0;
    let mut bus = sample_bus("iem_1", vec![sample_send("vox", -12.0, 0.0, false)]);
    bus.exposure = exp;
    let summary = compute_bus_mix_summary(&bus);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.alert_level, HearingAlertLevel::Muted);
        assert_eq!(s.post_limiter_left_db, -120.0);
        assert_eq!(s.post_limiter_right_db, -120.0);
    }
}

#[test]
fn stereo_linked_frame_preserves_balance() {
    let limiter = default_limiter();
    let res = process_stereo_frame("iem_1", 1.2, 0.6, &limiter);
    assert!(res.is_ok());
    if let Ok(out) = res {
        assert!(out.clamped);
        assert!(out.gain_reduction_db > 0.0);
        assert!((out.left / out.right - 2.0).abs() < 1e-6);
        assert!(out.left <= db_to_linear(-3.0) + 1e-6);
    }
}

#[test]
fn unlinked_frame_clamps_independently() {
    let mut limiter = default_limiter();
    limiter.stereo_linked = false;
    let res = process_stereo_frame("iem_1", 1.2, 0.2, &limiter);
    assert!(res.is_ok());
    if let Ok(out) = res {
        assert!(out.clamped);
        assert!((out.right - 0.2).abs() < 1e-6);
        assert!(out.left <= db_to_linear(-3.0) + 1e-6);
    }
}

#[test]
fn validation_rejects_invalid_inputs_in_chinese() {
    let empty = sample_bus("   ", vec![sample_send("vox", -6.0, 0.0, false)]);
    assert!(matches!(
        validate_bus_spec(&empty),
        Err(LiveMonitorIemError::EmptyIdentifier { .. })
    ));

    let dup_send = sample_bus(
        "iem_dup",
        vec![
            sample_send("vox", -6.0, 0.0, false),
            sample_send("vox", -3.0, 0.0, false),
        ],
    );
    let err = validate_bus_spec(&dup_send);
    assert!(matches!(
        err,
        Err(LiveMonitorIemError::DuplicateSourceId { .. })
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("重复发送源"));
    }

    let mut bad_limiter = default_limiter();
    bad_limiter.ceiling_db = -0.5;
    bad_limiter.true_peak_limit_db = -2.0;
    assert!(matches!(
        compute_limiter_gain_reduction_db(0.0, &bad_limiter),
        Err(LiveMonitorIemError::InvalidLimiterSpec { .. })
    ));

    let bad_frame = process_stereo_frame("iem_1", f64::NAN, 0.0, &default_limiter());
    assert!(matches!(
        bad_frame,
        Err(LiveMonitorIemError::InvalidSampleFrame { .. })
    ));
}

#[test]
fn rig_plan_is_order_independent_and_rejects_duplicate_bus() {
    let a = sample_bus("iem_a", vec![sample_send("vox", -12.0, -0.2, false)]);
    let mut b = sample_bus("iem_b", vec![sample_send("bass", -10.0, 0.3, false)]);
    b.channel_mode = MonitorChannelMode::Mono;

    let plan1 = build_monitor_rig_plan(&[a.clone(), b.clone()]);
    let plan2 = build_monitor_rig_plan(&[b, a.clone()]);
    assert!(plan1.is_ok() && plan2.is_ok());
    if let (Ok(p1), Ok(p2)) = (plan1, plan2) {
        assert_eq!(p1.digest_fnv1a64, p2.digest_fnv1a64);
        assert_eq!(p1.bus_summaries.len(), 2);
    }

    let dup = build_monitor_rig_plan(&[a.clone(), a]);
    assert!(matches!(
        dup,
        Err(LiveMonitorIemError::DuplicateBusId { .. })
    ));
}
