use super::{
    ChannelId, ChannelKind, ChannelStripSpec, FeedbackEdgeKind, MixerSendTapMatrix,
    MuteFollowPolicy, PanLaw, SendRouteSpec, SendSlotId, TapMatrixConfig, TapMatrixError, TapPoint,
};

fn make_channel(
    id: u32,
    name: &str,
    kind: ChannelKind,
    allow_incoming_sends: bool,
    direct_output: Option<u32>,
) -> ChannelStripSpec {
    ChannelStripSpec {
        id: ChannelId(id),
        name: name.to_string(),
        kind,
        insert_trim_db: 0.0,
        fader_db: 0.0,
        pan: 0.0,
        pan_law: PanLaw::EqualPowerMinus3dB,
        muted: false,
        solo: false,
        allow_incoming_sends,
        max_send_slots: 8,
        direct_output: direct_output.map(ChannelId),
    }
}

fn make_send(
    source: u32,
    slot: u16,
    destination: u32,
    tap_point: TapPoint,
    send_level_db: f64,
) -> SendRouteSpec {
    SendRouteSpec {
        source: ChannelId(source),
        slot: SendSlotId(slot),
        destination: ChannelId(destination),
        tap_point,
        send_level_db,
        send_pan: 0.0,
        follow_source_pan: false,
        mute_policy: MuteFollowPolicy::FollowChannelMute,
        enabled: true,
    }
}

fn build_basic_mixer() -> MixerSendTapMatrix {
    let mut matrix = MixerSendTapMatrix::with_default_config();
    let _ = matrix.register_channel(make_channel(
        100,
        "主输出",
        ChannelKind::Master,
        false,
        None,
    ));
    let _ = matrix.register_channel(make_channel(
        1,
        "人声",
        ChannelKind::Audio,
        false,
        Some(100),
    ));
    let _ = matrix.register_channel(make_channel(
        2,
        "混响辅助",
        ChannelKind::AuxBus,
        true,
        Some(100),
    ));
    let _ = matrix.register_channel(make_channel(
        3,
        "延迟辅助",
        ChannelKind::AuxBus,
        true,
        Some(100),
    ));
    let _ = matrix.register_channel(make_channel(
        4,
        "鼓组总线",
        ChannelKind::GroupBus,
        true,
        Some(100),
    ));
    matrix
}

#[test]
fn tap_point_stage_flags_and_masks() {
    assert_eq!(TapPoint::PreInsert.label_zh(), "插入前");
    assert_eq!(TapPoint::PreFader.label_zh(), "推子前");
    assert_eq!(TapPoint::PrePan.label_zh(), "声像前");
    assert_eq!(TapPoint::PostFader.label_zh(), "推子后");

    assert!(!TapPoint::PreInsert.follows_insert());
    assert!(!TapPoint::PreInsert.follows_fader());
    assert!(!TapPoint::PreInsert.follows_pan());
    assert_eq!(TapPoint::PreInsert.stage_mask(), 0b0001);

    assert!(TapPoint::PreFader.follows_insert());
    assert!(!TapPoint::PreFader.follows_fader());
    assert!(!TapPoint::PreFader.follows_pan());
    assert_eq!(TapPoint::PreFader.stage_mask(), 0b0011);

    assert!(TapPoint::PrePan.follows_insert());
    assert!(TapPoint::PrePan.follows_fader());
    assert!(!TapPoint::PrePan.follows_pan());
    assert_eq!(TapPoint::PrePan.stage_mask(), 0b0111);

    assert!(TapPoint::PostFader.follows_insert());
    assert!(TapPoint::PostFader.follows_fader());
    assert!(TapPoint::PostFader.follows_pan());
    assert_eq!(TapPoint::PostFader.stage_mask(), 0b1111);
}

#[test]
fn register_and_reject_invalid_channels() {
    let mut matrix = MixerSendTapMatrix::with_default_config();
    assert!(
        matrix
            .register_channel(make_channel(1, "吉他", ChannelKind::Audio, false, None))
            .is_ok()
    );
    assert_eq!(
        matrix.register_channel(make_channel(1, "重复", ChannelKind::Audio, false, None)),
        Err(TapMatrixError::DuplicateChannel(ChannelId(1)))
    );
    assert_eq!(
        matrix.register_channel(make_channel(2, "   ", ChannelKind::Audio, false, None)),
        Err(TapMatrixError::InvalidChannelName(ChannelId(2)))
    );
    let mut nan_ch = make_channel(3, "无效电平", ChannelKind::Audio, false, None);
    nan_ch.fader_db = f64::NAN;
    assert_eq!(
        matrix.register_channel(nan_ch),
        Err(TapMatrixError::NonFiniteParameter {
            channel: ChannelId(3),
            field: "推子电平",
        })
    );
    let mut range_ch = make_channel(4, "超限声像", ChannelKind::Audio, false, None);
    range_ch.pan = 1.5;
    assert_eq!(
        matrix.register_channel(range_ch),
        Err(TapMatrixError::ParameterOutOfRange {
            channel: ChannelId(4),
            field: "声像",
            value: 1.5,
            min: -1.0,
            max: 1.0,
        })
    );
    assert_eq!(
        matrix.register_channel(make_channel(
            100,
            "主总线",
            ChannelKind::Master,
            false,
            Some(1)
        )),
        Err(TapMatrixError::MasterCannotHaveDirectOutput {
            source: ChannelId(100)
        })
    );
    assert_eq!(
        matrix.register_channel(make_channel(5, "自环", ChannelKind::Audio, false, Some(5))),
        Err(TapMatrixError::SelfRouteForbidden {
            channel: ChannelId(5),
            kind: FeedbackEdgeKind::DirectOutput,
        })
    );
}

#[test]
fn evaluate_pre_insert_pre_fader_pre_pan_post_fader_gains() {
    let mut matrix = build_basic_mixer();
    let mut vocal = make_channel(10, "主唱", ChannelKind::Audio, false, Some(100));
    vocal.insert_trim_db = 6.0;
    vocal.fader_db = -6.0;
    vocal.pan = 1.0;
    vocal.pan_law = PanLaw::Linear;
    assert!(matrix.register_channel(vocal).is_ok());

    assert!(
        matrix
            .add_send(make_send(10, 0, 2, TapPoint::PreInsert, 0.0))
            .is_ok()
    );
    assert!(
        matrix
            .add_send(make_send(10, 1, 2, TapPoint::PreFader, 0.0))
            .is_ok()
    );
    assert!(
        matrix
            .add_send(make_send(10, 2, 2, TapPoint::PrePan, 0.0))
            .is_ok()
    );
    assert!(
        matrix
            .add_send(make_send(10, 3, 2, TapPoint::PostFader, 0.0))
            .is_ok()
    );

    let e0 = matrix.evaluate_send(ChannelId(10), SendSlotId(0));
    assert!(e0.is_ok());
    if let Ok(eval) = e0 {
        assert!((eval.effective_gain.left - 0.5).abs() < 1e-6);
        assert!((eval.effective_gain.right - 0.5).abs() < 1e-6);
        assert_eq!(eval.effective_pan, 0.0);
    }

    let e1 = matrix.evaluate_send(ChannelId(10), SendSlotId(1));
    assert!(e1.is_ok());
    if let Ok(eval) = e1 {
        let expected = 10.0_f64.powf(6.0 / 20.0) * 0.5;
        assert!((eval.effective_gain.left - expected).abs() < 1e-6);
        assert!((eval.effective_gain.right - expected).abs() < 1e-6);
    }

    let e2 = matrix.evaluate_send(ChannelId(10), SendSlotId(2));
    assert!(e2.is_ok());
    if let Ok(eval) = e2 {
        assert!((eval.effective_gain.left - 0.5).abs() < 1e-3);
        assert!((eval.effective_gain.right - 0.5).abs() < 1e-3);
        assert_eq!(eval.effective_pan, 0.0);
    }

    let e3 = matrix.evaluate_send(ChannelId(10), SendSlotId(3));
    assert!(e3.is_ok());
    if let Ok(eval) = e3 {
        assert!(eval.effective_gain.left.abs() < 1e-6);
        assert!((eval.effective_gain.right - 1.0).abs() < 1e-3);
        assert_eq!(eval.effective_pan, 1.0);
    }
}

#[test]
fn mute_policy_independent_vs_follow() {
    let mut matrix = build_basic_mixer();
    let mut cue_send = make_send(1, 0, 2, TapPoint::PreFader, 0.0);
    cue_send.mute_policy = MuteFollowPolicy::IndependentOfMute;
    let mut fx_send = make_send(1, 1, 3, TapPoint::PostFader, 0.0);
    fx_send.mute_policy = MuteFollowPolicy::FollowChannelMute;

    assert!(matrix.add_send(cue_send).is_ok());
    assert!(matrix.add_send(fx_send).is_ok());
    assert!(matrix.set_channel_muted(ChannelId(1), true).is_ok());

    let cue_eval = matrix.evaluate_send(ChannelId(1), SendSlotId(0));
    assert!(cue_eval.is_ok());
    if let Ok(eval) = cue_eval {
        assert!(!eval.is_silenced_by_mute);
        assert!(!eval.effective_gain.is_silent());
    }

    let fx_eval = matrix.evaluate_send(ChannelId(1), SendSlotId(1));
    assert!(fx_eval.is_ok());
    if let Ok(eval) = fx_eval {
        assert!(eval.is_silenced_by_mute);
        assert!(eval.effective_gain.is_silent());
    }
}

#[test]
fn reject_feedback_cycle_and_rollback() {
    let mut matrix = build_basic_mixer();
    assert!(
        matrix
            .add_send(make_send(2, 0, 3, TapPoint::PostFader, -3.0))
            .is_ok()
    );
    let cycle_res = matrix.add_send(make_send(3, 0, 2, TapPoint::PostFader, -3.0));
    match cycle_res {
        Err(TapMatrixError::FeedbackCycleDetected {
            cycle,
            contains_send,
        }) => {
            assert!(contains_send);
            assert_eq!(cycle, vec![ChannelId(2), ChannelId(3), ChannelId(2)]);
        }
        other => assert!(matches!(
            other,
            Err(TapMatrixError::FeedbackCycleDetected { .. })
        )),
    }
    assert_eq!(matrix.sends_count(), 1);
    assert!(matrix.detect_feedback_cycles().is_empty());
    assert!(matrix.would_create_cycle(ChannelId(3), ChannelId(2)));
    assert!(!matrix.would_create_cycle(ChannelId(1), ChannelId(2)));
}

#[test]
fn topological_order_and_unreachable_detection() {
    let mut matrix = build_basic_mixer();
    assert!(
        matrix
            .register_channel(make_channel(
                50,
                "孤立轨道",
                ChannelKind::Audio,
                false,
                None
            ))
            .is_ok()
    );
    assert!(
        matrix
            .add_send(make_send(1, 0, 2, TapPoint::PostFader, -6.0))
            .is_ok()
    );
    assert!(
        matrix
            .add_send(make_send(2, 0, 3, TapPoint::PostFader, -6.0))
            .is_ok()
    );

    let order_res = matrix.topological_process_order();
    assert!(order_res.is_ok());
    if let Ok(order) = order_res {
        let pos = |id: u32| order.iter().position(|c| c.0 == id);
        assert!(pos(1) < pos(2));
        assert!(pos(2) < pos(3));
        assert!(pos(3) < pos(100));
    }

    let unreachable = matrix.find_unreachable_from_master(ChannelId(100));
    assert!(unreachable.contains(&ChannelId(50)));
    assert!(!unreachable.contains(&ChannelId(1)));
    assert!(!unreachable.contains(&ChannelId(2)));
    assert!(!unreachable.contains(&ChannelId(3)));
}

#[test]
fn enforce_policy_and_chinese_error_messages() {
    let mut cfg = TapMatrixConfig::default();
    cfg.allow_pre_fader_mute_follow = false;
    cfg.allow_pre_insert_to_group = false;
    let mut matrix = MixerSendTapMatrix::new(cfg);
    assert!(
        matrix
            .register_channel(make_channel(
                100,
                "主输出",
                ChannelKind::Master,
                false,
                None
            ))
            .is_ok()
    );
    assert!(
        matrix
            .register_channel(make_channel(
                1,
                "贝斯",
                ChannelKind::Audio,
                false,
                Some(100)
            ))
            .is_ok()
    );
    assert!(
        matrix
            .register_channel(make_channel(
                4,
                "节奏组",
                ChannelKind::GroupBus,
                true,
                Some(100)
            ))
            .is_ok()
    );

    let err_group = matrix.add_send(make_send(1, 0, 4, TapPoint::PreInsert, 0.0));
    assert!(err_group.is_err());
    if let Err(err) = err_group {
        assert!(err.to_string().contains("插入前"));
    }

    let err_mute = matrix.add_send(make_send(1, 1, 4, TapPoint::PreFader, 0.0));
    assert!(err_mute.is_err());
    if let Err(err) = err_mute {
        assert!(err.to_string().contains("静音"));
    }

    let err_master = matrix.add_send(make_send(100, 0, 4, TapPoint::PostFader, 0.0));
    assert!(matches!(
        err_master,
        Err(TapMatrixError::MasterCannotSend { .. })
    ));
    if let Err(err) = err_master {
        assert!(err.to_string().contains("主输出总线"));
    }

    let err_disallowed = matrix.add_send(make_send(4, 0, 1, TapPoint::PostFader, 0.0));
    assert!(matches!(
        err_disallowed,
        Err(TapMatrixError::DestinationDisallowsSends { .. })
    ));

    let err_remove = matrix.remove_channel(ChannelId(100));
    assert!(matches!(
        err_remove,
        Err(TapMatrixError::ChannelStillReferenced { .. })
    ));
}

#[test]
fn stereo_bus_sum_and_matrix_rows() {
    let mut matrix = build_basic_mixer();
    assert!(
        matrix
            .add_send(make_send(1, 0, 2, TapPoint::PostFader, 0.0))
            .is_ok()
    );
    assert!(
        matrix
            .add_send(make_send(4, 0, 2, TapPoint::PrePan, 0.0))
            .is_ok()
    );
    let sum_res = matrix.evaluate_stereo_bus_contributions(ChannelId(2));
    assert!(sum_res.is_ok());
    if let Ok(sum) = sum_res {
        let single = std::f64::consts::FRAC_1_SQRT_2;
        assert!((sum.left - single * 2.0).abs() < 1e-6);
        assert!((sum.right - single * 2.0).abs() < 1e-6);
    }
    let rows = matrix.tap_matrix_rows();
    assert_eq!(rows.len(), 2);
    assert_eq!(matrix.incoming_sends(ChannelId(2)).len(), 2);
    assert_eq!(matrix.outgoing_sends(ChannelId(1)).len(), 1);
    let closure = matrix.build_dependency_closure(ChannelId(1));
    assert!(closure.contains(&ChannelId(1)));
    assert!(closure.contains(&ChannelId(2)));
    assert!(closure.contains(&ChannelId(100)));
}
