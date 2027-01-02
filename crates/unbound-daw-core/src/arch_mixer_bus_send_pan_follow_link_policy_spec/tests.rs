use super::*;

fn approx_eq(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn new_policy() -> MixerBusSendPanPolicy {
    match MixerBusSendPanPolicy::new(4, 32) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化策略失败：{}", e);
            fallback_policy()
        }
    }
}

fn fallback_policy() -> MixerBusSendPanPolicy {
    loop {
        if let Ok(p) = MixerBusSendPanPolicy::new(1, 1) {
            return p;
        }
    }
}

fn must_ok<T, E: fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "断言结果应成功：{}", e);
            loop {}
        }
    }
}

#[test]
fn test_invalid_limits_rejected() {
    assert!(matches!(
        MixerBusSendPanPolicy::new(0, 10),
        Err(PolicyError::InvalidLimit(_))
    ));
    assert!(matches!(
        MixerBusSendPanPolicy::new(4, 0),
        Err(PolicyError::InvalidLimit(_))
    ));
}

#[test]
fn test_register_channel_and_validation() {
    let mut policy = new_policy();
    let ch = ChannelId(1);
    must_ok(policy.register_channel(
        ch,
        ChannelTopology::Mono,
        0.25,
        PanLaw::ConstantPowerMinus3dB,
    ));
    assert!(matches!(
        policy.register_channel(ch, ChannelTopology::Mono, 0.0, PanLaw::Linear),
        Err(PolicyError::ChannelAlreadyExists(id)) if id == ch
    ));
    assert!(matches!(
        policy.register_channel(ChannelId(2), ChannelTopology::Mono, 1.5, PanLaw::Linear),
        Err(PolicyError::InvalidPanValue { .. })
    ));
    assert!(matches!(
        policy.register_channel(
            ChannelId(3),
            ChannelTopology::Mono,
            f64::NAN,
            PanLaw::Linear
        ),
        Err(PolicyError::InvalidPanValue { .. })
    ));
    assert!(matches!(
        policy.register_channel(
            ChannelId(4),
            ChannelTopology::Mono,
            f64::INFINITY,
            PanLaw::Linear
        ),
        Err(PolicyError::InvalidPanValue { .. })
    ));
    let state = policy.channel_state(ch);
    assert!(state.is_some());
    if let Some(st) = state {
        assert_eq!(st.topology, ChannelTopology::Mono);
        assert!(approx_eq(st.main_pan, 0.25));
        assert_eq!(st.main_law, PanLaw::ConstantPowerMinus3dB);
    }
}

#[test]
fn test_mono_to_stereo_pan_laws() {
    let center_lin = must_ok(compute_mono_to_stereo_gains(0.0, PanLaw::Linear));
    assert!(approx_eq(center_lin.left, 0.5));
    assert!(approx_eq(center_lin.right, 0.5));

    let left_cp3 = must_ok(compute_mono_to_stereo_gains(
        -1.0,
        PanLaw::ConstantPowerMinus3dB,
    ));
    assert!(approx_eq(left_cp3.left, 1.0));
    assert!(approx_eq(left_cp3.right, 0.0));

    let right_cp3 = must_ok(compute_mono_to_stereo_gains(
        1.0,
        PanLaw::ConstantPowerMinus3dB,
    ));
    assert!(approx_eq(right_cp3.left, 0.0));
    assert!(approx_eq(right_cp3.right, 1.0));

    let center_cp3 = must_ok(compute_mono_to_stereo_gains(
        0.0,
        PanLaw::ConstantPowerMinus3dB,
    ));
    let energy = center_cp3.left * center_cp3.left + center_cp3.right * center_cp3.right;
    assert!(approx_eq(energy, 1.0));

    let center_cp45 = must_ok(compute_mono_to_stereo_gains(
        0.0,
        PanLaw::ConstantPowerMinus4_5dB,
    ));
    assert!(center_cp45.left > 0.5 && center_cp45.left < center_cp3.left);
    assert!(approx_eq(center_cp45.left, center_cp45.right));

    let center_cp6 = must_ok(compute_mono_to_stereo_gains(
        0.0,
        PanLaw::ConstantPowerMinus6dB,
    ));
    assert!(approx_eq(center_cp6.left, center_cp6.right));

    let converted_from_bal = must_ok(compute_mono_to_stereo_gains(0.0, PanLaw::BalanceZeroCenter));
    assert!(approx_eq(converted_from_bal.left, 0.5));
    assert!(approx_eq(converted_from_bal.right, 0.5));

    let converted_from_bal3 = must_ok(compute_mono_to_stereo_gains(0.0, PanLaw::BalanceMinus3dB));
    assert!(approx_eq(converted_from_bal3.left, center_cp3.left));
}

#[test]
fn test_stereo_balance_conversion() {
    let unity_center = must_ok(compute_stereo_balance_frame(0.0, PanLaw::BalanceZeroCenter));
    assert!(approx_eq(unity_center.left_to_left, 1.0));
    assert!(approx_eq(unity_center.right_to_right, 1.0));
    assert!(approx_eq(unity_center.center_attenuation_db, 0.0));

    let unity_left = must_ok(compute_stereo_balance_frame(
        -0.5,
        PanLaw::BalanceZeroCenter,
    ));
    assert!(approx_eq(unity_left.left_to_left, 1.0));
    assert!(approx_eq(unity_left.right_to_right, 0.5));

    let unity_right = must_ok(compute_stereo_balance_frame(0.4, PanLaw::BalanceZeroCenter));
    assert!(approx_eq(unity_right.left_to_left, 0.6));
    assert!(approx_eq(unity_right.right_to_right, 1.0));

    let bal3_center = must_ok(compute_stereo_balance_frame(
        0.0,
        PanLaw::ConstantPowerMinus3dB,
    ));
    assert!(approx_eq(bal3_center.left_to_left, 1.0));
    assert!(approx_eq(bal3_center.right_to_right, 1.0));
    assert!(approx_eq(bal3_center.center_attenuation_db, -3.0));

    assert_eq!(
        PanLaw::Linear.convert_for_topology(ChannelTopology::Stereo),
        PanLaw::BalanceZeroCenter
    );
    assert_eq!(
        PanLaw::BalanceMinus3dB.convert_for_topology(ChannelTopology::Mono),
        PanLaw::ConstantPowerMinus3dB
    );
    assert!(PanLaw::BalanceMinus3dB.is_balance_law());
    assert!(!PanLaw::Linear.is_balance_law());
}

#[test]
fn test_follow_main_absolute_and_inverted() {
    let mut policy = new_policy();
    let ch = ChannelId(10);
    must_ok(policy.register_channel(
        ch,
        ChannelTopology::Mono,
        -0.3,
        PanLaw::ConstantPowerMinus3dB,
    ));

    let k_abs = SendRoutingKey::new(ch, SendSlotId(1), BusId(100));
    let k_inv = SendRoutingKey::new(ch, SendSlotId(2), BusId(101));

    let r_abs = must_ok(policy.register_send(
        k_abs,
        SendPanLinkMode::FollowMainAbsolute,
        0.5,
        0.4,
        PanLaw::ConstantPowerMinus3dB,
        OffsetOverflowPolicy::Clamp,
        UnlinkSnapshotPolicy::FreezeCurrentEffective,
        RelinkOffsetPolicy::PreserveDelta,
    ));
    assert!(approx_eq(r_abs.effective_pan, -0.3));
    assert!(approx_eq(r_abs.stored_offset, 0.0));
    assert_eq!(r_abs.conversion, ConversionDirection::MonoToStereo);

    let r_inv = must_ok(policy.register_send(
        k_inv,
        SendPanLinkMode::FollowMainInverted,
        0.0,
        0.2,
        PanLaw::ConstantPowerMinus3dB,
        OffsetOverflowPolicy::Clamp,
        UnlinkSnapshotPolicy::FreezeCurrentEffective,
        RelinkOffsetPolicy::PreserveDelta,
    ));
    assert!(approx_eq(r_inv.effective_pan, 0.5));

    let updates = must_ok(policy.set_main_pan(ch, 0.6));
    assert_eq!(updates.len(), 2);
    let abs_after = must_ok(policy.resolve_send(k_abs));
    let inv_after = must_ok(policy.resolve_send(k_inv));
    assert!(approx_eq(abs_after.effective_pan, 0.6));
    assert!(approx_eq(inv_after.effective_pan, -0.4));
}

#[test]
fn test_offset_overflow_policies() {
    let mut policy = new_policy();
    let ch = ChannelId(20);
    must_ok(policy.register_channel(ch, ChannelTopology::Stereo, 0.5, PanLaw::BalanceZeroCenter));

    let k_clamp = SendRoutingKey::new(ch, SendSlotId(1), BusId(200));
    let k_rebase = SendRoutingKey::new(ch, SendSlotId(2), BusId(201));
    let k_reject = SendRoutingKey::new(ch, SendSlotId(3), BusId(202));

    must_ok(policy.register_send(
        k_clamp,
        SendPanLinkMode::FollowMainWithOffset,
        0.0,
        0.4,
        PanLaw::BalanceZeroCenter,
        OffsetOverflowPolicy::Clamp,
        UnlinkSnapshotPolicy::FreezeCurrentEffective,
        RelinkOffsetPolicy::PreserveDelta,
    ));
    must_ok(policy.register_send(
        k_rebase,
        SendPanLinkMode::FollowMainWithOffset,
        0.0,
        0.4,
        PanLaw::BalanceZeroCenter,
        OffsetOverflowPolicy::RebaseOffset,
        UnlinkSnapshotPolicy::FreezeCurrentEffective,
        RelinkOffsetPolicy::PreserveDelta,
    ));
    must_ok(policy.register_send(
        k_reject,
        SendPanLinkMode::FollowMainWithOffset,
        0.0,
        0.4,
        PanLaw::BalanceZeroCenter,
        OffsetOverflowPolicy::RejectOutOfBounds,
        UnlinkSnapshotPolicy::FreezeCurrentEffective,
        RelinkOffsetPolicy::PreserveDelta,
    ));

    let err = policy.set_main_pan(ch, 0.8);
    assert!(matches!(err, Err(PolicyError::OffsetOutOfBounds { key, .. }) if key == k_reject));

    let ch_state = policy.channel_state(ch);
    assert!(ch_state.is_some());
    if let Some(st) = ch_state {
        assert!(approx_eq(st.main_pan, 0.5));
    }

    must_ok(policy.set_send_offset(k_reject, 0.0));
    must_ok(policy.set_main_pan(ch, 0.8));

    let r_clamp = must_ok(policy.resolve_send(k_clamp));
    assert!(approx_eq(r_clamp.effective_pan, 1.0));
    assert!(approx_eq(r_clamp.stored_offset, 0.4));
    assert!(r_clamp.clamped);

    let r_rebase = must_ok(policy.resolve_send(k_rebase));
    assert!(approx_eq(r_rebase.effective_pan, 1.0));
    assert!(approx_eq(r_rebase.stored_offset, 0.2));
}

#[test]
fn test_unlink_relink_and_decoupled_snapshot_policies() {
    let mut policy = new_policy();
    let ch = ChannelId(30);
    must_ok(policy.register_channel(
        ch,
        ChannelTopology::Mono,
        0.2,
        PanLaw::ConstantPowerMinus3dB,
    ));

    let key = SendRoutingKey::new(ch, SendSlotId(1), BusId(300));
    must_ok(policy.register_send(
        key,
        SendPanLinkMode::FollowMainWithOffset,
        0.0,
        0.3,
        PanLaw::ConstantPowerMinus3dB,
        OffsetOverflowPolicy::Clamp,
        UnlinkSnapshotPolicy::FreezeCurrentEffective,
        RelinkOffsetPolicy::PreserveDelta,
    ));

    let snap = must_ok(policy.capture_decoupled_snapshot(key));
    assert!(approx_eq(snap.effective_pan, 0.5));

    let unlinked = must_ok(policy.switch_send_link_mode(key, SendPanLinkMode::Independent));
    assert_eq!(unlinked.link_mode, SendPanLinkMode::Independent);
    assert!(approx_eq(unlinked.effective_pan, 0.5));
    assert_eq!(policy.snapshots_for_send(key).len(), 2);

    must_ok(policy.set_main_pan(ch, -0.4));
    let still_frozen = must_ok(policy.resolve_send(key));
    assert!(approx_eq(still_frozen.effective_pan, 0.5));

    must_ok(policy.set_send_independent_pan(key, 0.1));
    let relinked =
        must_ok(policy.switch_send_link_mode(key, SendPanLinkMode::FollowMainWithOffset));
    assert!(approx_eq(relinked.stored_offset, 0.5));
    assert!(approx_eq(relinked.effective_pan, 0.1));

    let restored = must_ok(policy.restore_decoupled_snapshot(key, snap.id));
    assert_eq!(restored.link_mode, SendPanLinkMode::FollowMainWithOffset);
    assert!(approx_eq(restored.stored_offset, 0.3));
    assert!(approx_eq(restored.effective_pan, -0.1));
}

#[test]
fn test_unlink_restore_last_and_reset_center() {
    let mut policy = new_policy();
    let ch = ChannelId(40);
    must_ok(policy.register_channel(ch, ChannelTopology::Mono, 0.0, PanLaw::Linear));

    let k_restore = SendRoutingKey::new(ch, SendSlotId(1), BusId(400));
    let k_reset = SendRoutingKey::new(ch, SendSlotId(2), BusId(401));

    must_ok(policy.register_send(
        k_restore,
        SendPanLinkMode::Independent,
        -0.7,
        0.0,
        PanLaw::Linear,
        OffsetOverflowPolicy::Clamp,
        UnlinkSnapshotPolicy::RestoreLastSnapshot,
        RelinkOffsetPolicy::ResetOffsetToZero,
    ));
    must_ok(policy.capture_decoupled_snapshot(k_restore));
    must_ok(policy.switch_send_link_mode(k_restore, SendPanLinkMode::FollowMainWithOffset));
    must_ok(policy.set_main_pan(ch, 0.6));
    let unlinked_restore =
        must_ok(policy.switch_send_link_mode(k_restore, SendPanLinkMode::Independent));
    assert!(approx_eq(unlinked_restore.effective_pan, -0.7));

    must_ok(policy.register_send(
        k_reset,
        SendPanLinkMode::FollowMainAbsolute,
        0.0,
        0.0,
        PanLaw::Linear,
        OffsetOverflowPolicy::Clamp,
        UnlinkSnapshotPolicy::ResetToCenter,
        RelinkOffsetPolicy::RestorePriorOffset,
    ));
    let unlinked_reset =
        must_ok(policy.switch_send_link_mode(k_reset, SendPanLinkMode::Independent));
    assert!(approx_eq(unlinked_reset.effective_pan, 0.0));
}

#[test]
fn test_topology_and_law_updates_plus_batch_switch() {
    let mut policy = new_policy();
    let ch = ChannelId(50);
    must_ok(policy.register_channel(ch, ChannelTopology::Mono, 0.2, PanLaw::Linear));
    let k1 = SendRoutingKey::new(ch, SendSlotId(1), BusId(500));
    let k2 = SendRoutingKey::new(ch, SendSlotId(2), BusId(501));

    must_ok(policy.register_send(
        k1,
        SendPanLinkMode::FollowMainAbsolute,
        0.0,
        0.0,
        PanLaw::Linear,
        OffsetOverflowPolicy::Clamp,
        UnlinkSnapshotPolicy::FreezeCurrentEffective,
        RelinkOffsetPolicy::PreserveDelta,
    ));
    must_ok(policy.register_send(
        k2,
        SendPanLinkMode::FollowMainWithOffset,
        0.0,
        -0.5,
        PanLaw::ConstantPowerMinus3dB,
        OffsetOverflowPolicy::Clamp,
        UnlinkSnapshotPolicy::FreezeCurrentEffective,
        RelinkOffsetPolicy::PreserveDelta,
    ));

    let topo_res = must_ok(policy.set_channel_topology(ch, ChannelTopology::Stereo));
    assert_eq!(topo_res.len(), 2);
    for item in &topo_res {
        assert_eq!(item.conversion, ConversionDirection::StereoBalance);
        assert!(item.stereo_balance.is_some());
        assert!(item.mono_gains.is_none());
    }

    must_ok(policy.set_channel_pan_law(ch, PanLaw::BalanceMinus3dB));
    let law_res = must_ok(policy.set_send_pan_law(k1, PanLaw::BalanceMinus3dB));
    assert_eq!(law_res.effective_law, PanLaw::BalanceMinus3dB);

    let batch = must_ok(policy.batch_switch_channel_mode(ch, SendPanLinkMode::Independent));
    assert_eq!(batch.len(), 2);
    for item in batch {
        assert_eq!(item.link_mode, SendPanLinkMode::Independent);
    }
    assert!(matches!(
        policy.switch_send_link_mode(k1, SendPanLinkMode::Independent),
        Ok(_)
    ));
}

#[test]
fn test_error_paths_and_snapshot_cap() {
    let mut policy = must_ok(MixerBusSendPanPolicy::new(2, 4));
    let ch = ChannelId(60);
    let key = SendRoutingKey::new(ch, SendSlotId(1), BusId(600));

    assert!(matches!(
        policy.set_main_pan(ch, 0.0),
        Err(PolicyError::ChannelNotFound(id)) if id == ch
    ));
    assert!(matches!(
        policy.register_send(
            key,
            SendPanLinkMode::Independent,
            0.0,
            0.0,
            PanLaw::Linear,
            OffsetOverflowPolicy::Clamp,
            UnlinkSnapshotPolicy::FreezeCurrentEffective,
            RelinkOffsetPolicy::PreserveDelta,
        ),
        Err(PolicyError::ChannelNotFound(id)) if id == ch
    ));

    must_ok(policy.register_channel(ch, ChannelTopology::Mono, 0.0, PanLaw::Linear));
    must_ok(policy.register_send(
        key,
        SendPanLinkMode::Independent,
        0.1,
        0.0,
        PanLaw::Linear,
        OffsetOverflowPolicy::Clamp,
        UnlinkSnapshotPolicy::FreezeCurrentEffective,
        RelinkOffsetPolicy::PreserveDelta,
    ));

    assert!(matches!(
        policy.set_send_offset(key, 0.2),
        Err(PolicyError::IndependentModeRejectsOffset(k)) if k == key
    ));
    assert!(matches!(
        policy.set_send_offset(key, 2.5),
        Err(PolicyError::InvalidOffsetValue { .. })
    ));
    assert!(matches!(
        policy.restore_decoupled_snapshot(key, SnapshotId(999)),
        Err(PolicyError::SnapshotNotFound { .. })
    ));

    let s1 = must_ok(policy.capture_decoupled_snapshot(key));
    let _s2 = must_ok(policy.capture_decoupled_snapshot(key));
    let s3 = must_ok(policy.capture_decoupled_snapshot(key));
    assert_eq!(policy.snapshots_for_send(key).len(), 2);
    assert!(matches!(
        policy.restore_decoupled_snapshot(key, s1.id),
        Err(PolicyError::SnapshotNotFound { .. })
    ));
    assert!(policy.restore_decoupled_snapshot(key, s3.id).is_ok());

    must_ok(policy.switch_send_link_mode(key, SendPanLinkMode::FollowMainAbsolute));
    assert!(matches!(
        policy.set_send_independent_pan(key, 0.3),
        Err(PolicyError::FollowModeRejectsDirectPan(k)) if k == key
    ));
    assert!(policy.audit_entries().len() <= 4);

    let err_msg = format!(
        "{}",
        PolicyError::SendNotFound(SendRoutingKey::new(ch, SendSlotId(9), BusId(9)))
    );
    assert!(err_msg.contains("未找到发送路由"));
}
