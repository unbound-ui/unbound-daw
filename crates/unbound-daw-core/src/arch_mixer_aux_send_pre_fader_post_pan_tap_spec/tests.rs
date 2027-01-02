use super::*;

fn sample_snapshot() -> ChannelSignalSnapshot {
    ChannelSignalSnapshot {
        pre_insert: StereoFrame {
            left: 1.0,
            right: 1.0,
        },
        pre_fader: StereoFrame {
            left: 0.8,
            right: 0.8,
        },
        post_fader: StereoFrame {
            left: 0.4,
            right: 0.4,
        },
        post_pan: StereoFrame {
            left: 0.28,
            right: 0.28,
        },
        fader_gain_db: -6.0,
        pan_position: 0.0,
        channel_muted: false,
        insert_bypassed: false,
    }
}

fn base_slot(slot_id: &str, tap_point: AuxSendTapPoint) -> AuxSendSlotSpec {
    AuxSendSlotSpec {
        slot_id: slot_id.to_string(),
        channel_id: "ch-vocal".to_string(),
        bus_id: "bus-reverb".to_string(),
        tap_point,
        send_level_db: 0.0,
        send_pan: 0.0,
        pan_law: PanLaw::EqualPowerMinus3Db,
        follow_channel_mute: tap_point.default_follow_mute(),
        enabled: true,
        compensation: AuxSendCompensationConfig::disabled(AuxSendTapPoint::PreFader),
        switch_ramp_samples: 128,
    }
}

#[test]
fn test_register_and_reject_duplicate_slot() {
    let mut reg = MixerAuxSendTapRegistry::new();
    let slot = base_slot("send-1", AuxSendTapPoint::PreFader);
    assert!(reg.register_slot(slot.clone()).is_ok());
    let err = reg.register_slot(slot);
    assert!(matches!(err, Err(AuxSendSpecError::DuplicateSendSlot(_))));
}

#[test]
fn test_select_tap_respects_insert_bypass() {
    let mut snap = sample_snapshot();
    snap.insert_bypassed = true;
    let frame = select_tap_frame(AuxSendTapPoint::PreFader, &snap);
    assert!(frame.is_ok());
    assert_eq!(frame.ok(), Some(snap.pre_insert));
}

#[test]
fn test_switch_tap_with_center_pan_compensation() {
    let mut reg = MixerAuxSendTapRegistry::new();
    let mut slot = base_slot("send-post-pan", AuxSendTapPoint::PreFader);
    slot.compensation = AuxSendCompensationConfig {
        policy: GainCompensationPolicy::NormalizeCenterPan,
        max_boost_db: 12.0,
        max_cut_db: -12.0,
        reference_tap: AuxSendTapPoint::PreFader,
    };
    assert!(reg.register_slot(slot).is_ok());
    let snap = sample_snapshot();
    let tr = reg.switch_tap_point("send-post-pan", AuxSendTapPoint::PostPan, &snap);
    assert!(tr.is_ok());
    if let Ok(t) = tr {
        assert_eq!(t.from_tap, AuxSendTapPoint::PreFader);
        assert_eq!(t.to_tap, AuxSendTapPoint::PostPan);
        assert!((t.applied_compensation_db - 3.010299956639812).abs() < 1e-6);
        assert!(t.requires_crossfade);
    }
    assert_eq!(reg.audit_log().len(), 1);
}

#[test]
fn test_switch_tap_with_match_reference_compensation() {
    let mut reg = MixerAuxSendTapRegistry::new();
    let mut slot = base_slot("send-ref", AuxSendTapPoint::PreFader);
    slot.compensation = AuxSendCompensationConfig {
        policy: GainCompensationPolicy::MatchReferenceTap,
        max_boost_db: 18.0,
        max_cut_db: -18.0,
        reference_tap: AuxSendTapPoint::PreFader,
    };
    assert!(reg.register_slot(slot).is_ok());
    let snap = sample_snapshot();
    let eval = reg.switch_tap_point("send-ref", AuxSendTapPoint::PostFader, &snap);
    assert!(eval.is_ok());
    if let Ok(t) = eval {
        assert!((t.applied_compensation_db - 6.020599913279624).abs() < 1e-4);
    }
}

#[test]
fn test_compensation_clamped_to_limits() {
    let cfg = AuxSendCompensationConfig {
        policy: GainCompensationPolicy::MatchReferenceTap,
        max_boost_db: 3.0,
        max_cut_db: -3.0,
        reference_tap: AuxSendTapPoint::PreInsert,
    };
    assert_eq!(clamp_compensation_db(10.0, &cfg).ok(), Some(3.0));
    assert_eq!(clamp_compensation_db(-10.0, &cfg).ok(), Some(-3.0));
}

#[test]
fn test_follow_channel_mute_behavior() {
    let mut reg = MixerAuxSendTapRegistry::new();
    let pre = base_slot("send-pre", AuxSendTapPoint::PreFader);
    let post = base_slot("send-post", AuxSendTapPoint::PostFader);
    assert!(reg.register_slot(pre).is_ok());
    assert!(reg.register_slot(post).is_ok());
    let mut snap = sample_snapshot();
    snap.channel_muted = true;
    let eval_pre = reg.evaluate_slot("send-pre", &snap);
    let eval_post = reg.evaluate_slot("send-post", &snap);
    assert!(eval_pre.is_ok());
    assert!(eval_post.is_ok());
    if let Ok(ep) = eval_pre {
        assert!(!ep.muted_by_policy);
        assert!(ep.output_frame.peak_abs() > 0.0);
    }
    if let Ok(ep) = eval_post {
        assert!(ep.muted_by_policy);
        assert_eq!(ep.output_frame, StereoFrame::silence());
    }
}

#[test]
fn test_pan_laws_center_values() {
    let lin0 = compute_pan_gains(0.0, PanLaw::Linear0Db);
    assert!(lin0.is_ok());
    if let Ok((l, r)) = lin0 {
        assert!((l - 1.0).abs() < 1e-6);
        assert!((r - 1.0).abs() < 1e-6);
    }
    let eq = compute_pan_gains(0.0, PanLaw::EqualPowerMinus3Db);
    assert!(eq.is_ok());
    if let Ok((l, r)) = eq {
        assert!((l - 0.70710678).abs() < 1e-6);
        assert!((r - 0.70710678).abs() < 1e-6);
    }
    let m6 = compute_pan_gains(0.0, PanLaw::Minus6Db);
    assert!(m6.is_ok());
    if let Ok((l, r)) = m6 {
        assert!((l - 0.5).abs() < 1e-6);
        assert!((r - 0.5).abs() < 1e-6);
    }
}

#[test]
fn test_perceived_loudness_compensation() {
    let mut slot = base_slot("send-loud", AuxSendTapPoint::PostPan);
    slot.compensation = AuxSendCompensationConfig {
        policy: GainCompensationPolicy::PreservePerceivedLoudness,
        max_boost_db: 12.0,
        max_cut_db: -12.0,
        reference_tap: AuxSendTapPoint::PreFader,
    };
    slot.pan_law = PanLaw::Minus6Db;
    let snap = sample_snapshot();
    let comp = compute_compensation_db(&slot, &snap);
    assert!(comp.is_ok());
    if let Ok(db) = comp {
        assert!((db - 6.020599913279624).abs() < 1e-4);
    }
}

#[test]
fn test_equal_power_switch_crossfade() {
    let a = StereoFrame {
        left: 1.0,
        right: 1.0,
    };
    let b = StereoFrame {
        left: 0.0,
        right: 0.0,
    };
    let mid = interpolate_switch_frame(a, b, 0.5);
    assert!(mid.is_ok());
    if let Ok(m) = mid {
        assert!((m.left - 0.70710678).abs() < 1e-6);
        assert!((m.right - 0.70710678).abs() < 1e-6);
    }
    assert!(matches!(
        interpolate_switch_frame(a, b, 1.5),
        Err(AuxSendSpecError::InvalidProgress(_))
    ));
}

#[test]
fn test_validation_errors_are_chinese() {
    let mut slot = base_slot(" ", AuxSendTapPoint::PreInsert);
    let err = slot.validate();
    assert!(matches!(err, Err(AuxSendSpecError::InvalidSendSlotId)));
    if let Err(e) = err {
        assert!(e.to_string().contains("槽位"));
    }
    slot.slot_id = "ok-1".to_string();
    slot.send_level_db = 40.0;
    let err2 = slot.validate();
    assert!(matches!(
        err2,
        Err(AuxSendSpecError::InvalidGainDbRange { .. })
    ));
    if let Err(e) = err2 {
        assert!(e.to_string().contains("增益"));
    }
}

#[test]
fn test_topology_summary_counts() {
    let mut reg = MixerAuxSendTapRegistry::new();
    let s1 = base_slot("s1", AuxSendTapPoint::PreInsert);
    let mut s2 = base_slot("s2", AuxSendTapPoint::PostPan);
    s2.bus_id = "bus-delay".to_string();
    let mut s3 = base_slot("s3", AuxSendTapPoint::PostPan);
    s3.enabled = false;
    assert!(reg.register_slot(s1).is_ok());
    assert!(reg.register_slot(s2).is_ok());
    assert!(reg.register_slot(s3).is_ok());
    let summary = reg.topology_summary();
    assert_eq!(summary.total_slots, 3);
    assert_eq!(summary.enabled_slots, 2);
    assert_eq!(summary.active_channels, 1);
    assert_eq!(summary.active_buses, 2);
    assert_eq!(summary.tap_counts.get(&AuxSendTapPoint::PostPan), Some(&2));
}
