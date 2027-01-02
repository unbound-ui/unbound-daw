use super::{
    BusId, ChannelState, MixerSendGraph, NodeId, Polarity, SendPolicy, SendSlotConfig,
    SendSpecError, SendTapPoint, TrackId, db_to_linear, equal_power_pan,
};

fn build_basic_graph() -> MixerSendGraph {
    let mut g = MixerSendGraph::with_default_policy();
    let mut t1 = ChannelState::track(1);
    t1.input_level_db = -3.0;
    t1.post_insert_level_db = -6.0;
    t1.fader_gain_db = -4.0;
    t1.channel_pan = 0.25;
    assert!(g.register_channel(t1).is_ok());

    let b1 = ChannelState::bus(10);
    let b2 = ChannelState::bus(20);
    let b3 = ChannelState::bus(30);
    let m = ChannelState::master();

    assert!(g.register_channel(b1).is_ok());
    assert!(g.register_channel(b2).is_ok());
    assert!(g.register_channel(b3).is_ok());
    assert!(g.register_channel(m).is_ok());
    assert!(g.set_bus_output(BusId(10), NodeId::Master).is_ok());
    g
}

#[test]
fn tap_points_follow_fader_and_mute_rules() {
    let mut g = build_basic_graph();
    let track = NodeId::Track(TrackId(1));

    let mut s_pre_ins = SendSlotConfig::new(0, BusId(10), SendTapPoint::PreInsert);
    s_pre_ins.send_gain_db = 0.0;
    let mut s_pre_fad = SendSlotConfig::new(1, BusId(20), SendTapPoint::PreFader);
    s_pre_fad.send_gain_db = 0.0;
    let mut s_post_fad = SendSlotConfig::new(2, BusId(30), SendTapPoint::PostFader);
    s_post_fad.send_gain_db = -2.0;

    assert!(g.add_or_replace_send(track, s_pre_ins).is_ok());
    assert!(g.add_or_replace_send(track, s_pre_fad).is_ok());
    assert!(g.add_or_replace_send(track, s_post_fad).is_ok());

    let eval0 = g.evaluate_send(track, 0).ok();
    assert!(eval0.is_some());
    if let Some(res) = eval0 {
        assert!((res.source_level_db - (-3.0)).abs() < 1e-4);
        assert!(res.active);
    }

    let eval1 = g.evaluate_send(track, 1).ok();
    assert!(eval1.is_some());
    if let Some(res) = eval1 {
        assert!((res.source_level_db - (-6.0)).abs() < 1e-4);
        assert!(res.active);
    }

    let eval2 = g.evaluate_send(track, 2).ok();
    assert!(eval2.is_some());
    if let Some(res) = eval2 {
        assert!((res.source_level_db - (-10.0)).abs() < 1e-4);
        assert!((res.effective_gain_db - (-12.0)).abs() < 1e-4);
        assert!(res.active);
    }

    let mut muted_t1 = ChannelState::track(1);
    muted_t1.input_level_db = -3.0;
    muted_t1.post_insert_level_db = -6.0;
    muted_t1.fader_gain_db = -4.0;
    muted_t1.channel_muted = true;
    assert!(g.register_channel(muted_t1).is_ok());

    if let Ok(res) = g.evaluate_send(track, 0) {
        assert!(res.active);
        assert!(!res.muted_by_channel);
    }
    if let Ok(res) = g.evaluate_send(track, 1) {
        assert!(res.active);
        assert!(!res.muted_by_channel);
    }
    if let Ok(res) = g.evaluate_send(track, 2) {
        assert!(!res.active);
        assert!(res.muted_by_channel);
        assert!((res.effective_linear_gain - 0.0).abs() < 1e-6);
    }
}

#[test]
fn post_pan_combines_channel_and_send_pan_and_polarity() {
    let mut g = build_basic_graph();
    let track = NodeId::Track(TrackId(1));

    let mut cfg = SendSlotConfig::new(0, BusId(10), SendTapPoint::PostPan);
    cfg.send_pan = 0.5;
    cfg.polarity = Polarity::Inverted;
    assert!(g.add_or_replace_send(track, cfg).is_ok());

    let res = g.evaluate_send(track, 0);
    assert!(res.is_ok());
    if let Ok(eval) = res {
        assert!((eval.polarity_sign - (-1.0)).abs() < 1e-6);
        assert!(eval.effective_linear_gain < 0.0);
        let (l, r) = equal_power_pan(0.75);
        let expected_l = eval.effective_linear_gain * l;
        let expected_r = eval.effective_linear_gain * r;
        assert!((eval.left_linear_gain - expected_l).abs() < 1e-5);
        assert!((eval.right_linear_gain - expected_r).abs() < 1e-5);
    }
}

#[test]
fn self_send_and_feedback_cycles_are_blocked() {
    let mut g = build_basic_graph();
    let b1 = NodeId::Bus(BusId(10));
    let b2 = NodeId::Bus(BusId(20));
    let b3 = NodeId::Bus(BusId(30));

    let self_cfg = SendSlotConfig::new(0, BusId(10), SendTapPoint::PostFader);
    assert!(matches!(
        g.add_or_replace_send(b1, self_cfg),
        Err(SendSpecError::SelfSendForbidden { .. })
    ));

    let c12 = SendSlotConfig::new(0, BusId(20), SendTapPoint::PostFader);
    assert!(g.add_or_replace_send(b1, c12).is_ok());

    let c23 = SendSlotConfig::new(0, BusId(30), SendTapPoint::PostFader);
    assert!(g.add_or_replace_send(b2, c23).is_ok());

    let c31 = SendSlotConfig::new(0, BusId(10), SendTapPoint::PostFader);
    let err = g.add_or_replace_send(b3, c31);
    assert!(matches!(
        err,
        Err(SendSpecError::FeedbackLoopDetected { .. })
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("环路"));
    }

    assert!(g.detect_feedback_cycle().is_none());
    assert!(g.would_create_cycle(b3, b1).is_some());
}

#[test]
fn bus_output_cycle_is_rejected_and_rolled_back() {
    let mut g = build_basic_graph();
    let b1 = NodeId::Bus(BusId(10));
    let b2 = BusId(20);

    let c12 = SendSlotConfig::new(0, b2, SendTapPoint::PreFader);
    assert!(g.add_or_replace_send(b1, c12).is_ok());

    let err = g.set_bus_output(b2, b1);
    assert!(matches!(
        err,
        Err(SendSpecError::FeedbackLoopDetected { .. })
    ));
    assert!(g.detect_feedback_cycle().is_none());
}

#[test]
fn diamond_dag_is_allowed_and_topologically_ordered() {
    let mut g = build_basic_graph();
    let t1 = NodeId::Track(TrackId(1));
    let b1 = NodeId::Bus(BusId(10));
    let b2 = NodeId::Bus(BusId(20));
    let b3 = NodeId::Bus(BusId(30));

    assert!(
        g.add_or_replace_send(
            t1,
            SendSlotConfig::new(0, BusId(10), SendTapPoint::PostFader)
        )
        .is_ok()
    );
    assert!(
        g.add_or_replace_send(
            t1,
            SendSlotConfig::new(1, BusId(20), SendTapPoint::PostFader)
        )
        .is_ok()
    );
    assert!(
        g.add_or_replace_send(
            b1,
            SendSlotConfig::new(0, BusId(30), SendTapPoint::PreFader)
        )
        .is_ok()
    );
    assert!(
        g.add_or_replace_send(
            b2,
            SendSlotConfig::new(0, BusId(30), SendTapPoint::PreFader)
        )
        .is_ok()
    );

    let order = g.topological_order();
    assert!(order.is_ok());
    if let Ok(nodes) = order {
        let pos_t1 = nodes.iter().position(|n| *n == t1);
        let pos_b1 = nodes.iter().position(|n| *n == b1);
        let pos_b2 = nodes.iter().position(|n| *n == b2);
        let pos_b3 = nodes.iter().position(|n| *n == b3);
        assert!(pos_t1 < pos_b1 && pos_t1 < pos_b2);
        assert!(pos_b1 < pos_b3 && pos_b2 < pos_b3);
    }
}

#[test]
fn slot_limits_duplicate_bus_and_parameter_validation() {
    let policy = SendPolicy {
        max_slots_per_node: 2,
        max_fanout_per_node: 1,
        min_send_db: -60.0,
        max_send_db: 6.0,
        min_fader_db: -60.0,
        max_fader_db: 6.0,
        silence_threshold_db: -50.0,
    };
    let mut g = MixerSendGraph::new(policy);
    assert!(g.register_channel(ChannelState::track(1)).is_ok());
    assert!(g.register_channel(ChannelState::bus(10)).is_ok());
    assert!(g.register_channel(ChannelState::bus(20)).is_ok());
    assert!(g.register_channel(ChannelState::master()).is_ok());

    let t1 = NodeId::Track(TrackId(1));

    let master_err = g.add_or_replace_send(
        NodeId::Master,
        SendSlotConfig::new(0, BusId(10), SendTapPoint::PostFader),
    );
    assert!(matches!(
        master_err,
        Err(SendSpecError::MasterSendForbidden)
    ));

    let oob_err = g.add_or_replace_send(
        t1,
        SendSlotConfig::new(2, BusId(10), SendTapPoint::PostFader),
    );
    assert!(matches!(
        oob_err,
        Err(SendSpecError::SlotIndexOutOfRange { .. })
    ));

    let mut bad_db = SendSlotConfig::new(0, BusId(10), SendTapPoint::PostFader);
    bad_db.send_gain_db = 10.0;
    assert!(matches!(
        g.add_or_replace_send(t1, bad_db),
        Err(SendSpecError::InvalidGainDb { .. })
    ));

    let mut bad_pan = SendSlotConfig::new(0, BusId(10), SendTapPoint::PostFader);
    bad_pan.send_pan = 1.5;
    assert!(matches!(
        g.add_or_replace_send(t1, bad_pan),
        Err(SendSpecError::InvalidPan { .. })
    ));

    let mut nan_cfg = SendSlotConfig::new(0, BusId(10), SendTapPoint::PostFader);
    nan_cfg.send_gain_db = f32::NAN;
    assert!(matches!(
        g.add_or_replace_send(t1, nan_cfg),
        Err(SendSpecError::NonFiniteParameter { .. })
    ));

    assert!(
        g.add_or_replace_send(
            t1,
            SendSlotConfig::new(0, BusId(10), SendTapPoint::PreInsert)
        )
        .is_ok()
    );

    let dup_err = g.add_or_replace_send(
        t1,
        SendSlotConfig::new(1, BusId(10), SendTapPoint::PostFader),
    );
    assert!(matches!(
        dup_err,
        Err(SendSpecError::TargetBusDuplicateInNode { .. })
    ));

    let fanout_err = g.add_or_replace_send(
        t1,
        SendSlotConfig::new(1, BusId(20), SendTapPoint::PostFader),
    );
    assert!(matches!(
        fanout_err,
        Err(SendSpecError::FanoutLimitExceeded { .. })
    ));
}

#[test]
fn update_remove_and_audit_summary_work() {
    let mut g = build_basic_graph();
    let t1 = NodeId::Track(TrackId(1));

    assert!(
        g.add_or_replace_send(
            t1,
            SendSlotConfig::new(0, BusId(10), SendTapPoint::PreInsert)
        )
        .is_ok()
    );
    assert!(
        g.add_or_replace_send(
            t1,
            SendSlotConfig::new(1, BusId(20), SendTapPoint::PreFader)
        )
        .is_ok()
    );
    assert!(g.set_tap_point(t1, 1, SendTapPoint::PostFader).is_ok());
    assert_eq!(
        g.get_send(t1, 1).map(|s| s.tap_point),
        Some(SendTapPoint::PostFader)
    );

    let summary = g.audit_graph();
    assert_eq!(summary.channel_count, 5);
    assert_eq!(summary.total_send_slots, 2);
    assert_eq!(summary.active_send_slots, 2);
    assert_eq!(summary.pre_insert_count, 1);
    assert_eq!(summary.pre_fader_count, 0);
    assert_eq!(summary.post_fader_count, 1);
    assert_eq!(summary.post_pan_count, 0);
    assert_eq!(summary.bus_output_edges, 1);
    assert!(!summary.has_cycle);

    let removed = g.remove_send(t1, 0);
    assert!(removed.is_ok());
    assert!(g.get_send(t1, 0).is_none());
    assert!((db_to_linear(-130.0, -120.0) - 0.0).abs() < 1e-6);
    assert!((db_to_linear(0.0, -120.0) - 1.0).abs() < 1e-6);
}
