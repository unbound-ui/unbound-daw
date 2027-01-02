use std::collections::BTreeMap;

use super::{
    BusArbitrationPolicy, ChannelKind, ChannelSpec, MainAudibilityReason, MonitorBusSource,
    SendRoute, SoloArbitrationError, SoloBusArbiter, SoloExclusivity, SoloMode, SoloRequest,
    TapPoint, db_to_linear, linear_to_db, normalize_f64, validate_policy,
};

fn track(
    id: &str,
    kind: ChannelKind,
    fader_db: f64,
    pan: f64,
    output_bus: Option<&str>,
) -> ChannelSpec {
    ChannelSpec {
        id: id.to_owned(),
        kind,
        muted: false,
        solo_safe: false,
        fader_db,
        pan,
        output_bus: output_bus.map(str::to_owned),
        sends: BTreeMap::new(),
    }
}

fn setup_basic_mixer() -> Result<SoloBusArbiter, SoloArbitrationError> {
    let mut arbiter = SoloBusArbiter::default_arbiter();
    arbiter.register_channel(track("master", ChannelKind::MasterBus, 0.0, 0.0, None))?;
    arbiter.register_channel(track(
        "drums_bus",
        ChannelKind::GroupBus,
        -2.0,
        0.0,
        Some("master"),
    ))?;
    arbiter.register_channel(track(
        "reverb_fx",
        ChannelKind::FxReturn,
        -6.0,
        0.0,
        Some("master"),
    ))?;
    let mut kick = track(
        "kick",
        ChannelKind::AudioTrack,
        -3.0,
        -0.1,
        Some("drums_bus"),
    );
    kick.sends.insert(
        "rev".to_owned(),
        SendRoute {
            target_bus: "reverb_fx".to_owned(),
            pre_fader: false,
            level_db: -10.0,
            muted: false,
        },
    );
    arbiter.register_channel(kick)?;
    arbiter.register_channel(track(
        "snare",
        ChannelKind::AudioTrack,
        -4.0,
        0.2,
        Some("drums_bus"),
    ))?;
    let mut click = track("click", ChannelKind::AudioTrack, -12.0, 0.0, Some("master"));
    click.solo_safe = true;
    arbiter.register_channel(click)?;
    Ok(arbiter)
}

#[test]
fn sip_mutes_unrelated_and_propagates_routes_and_solo_safe() {
    let mut arbiter = match setup_basic_mixer() {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let snap = match arbiter.request_solo(SoloRequest {
        channel_id: "kick".to_owned(),
        mode: SoloMode::Sip,
        requested_at_tick: 10,
        exclusive_override: None,
    }) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    assert_eq!(snap.active_listen_source, MonitorBusSource::MainProgram);
    assert!(snap.sip_muted_channels.contains("snare"));
    assert!(snap.implicit_unmuted_channels.contains("drums_bus"));
    assert!(snap.implicit_unmuted_channels.contains("reverb_fx"));
    assert!(snap.implicit_unmuted_channels.contains("master"));
    assert!(snap.solo_safe_protected_channels.contains("click"));

    let kick_dec = &snap.decisions["kick"];
    assert!(kick_dec.main_audible);
    assert_eq!(kick_dec.main_reason, MainAudibilityReason::SipActive);

    let snare_dec = &snap.decisions["snare"];
    assert!(!snare_dec.main_audible);
    assert_eq!(
        snare_dec.main_reason,
        MainAudibilityReason::SipImplicitMuted
    );

    let click_dec = &snap.decisions["click"];
    assert!(click_dec.main_audible);
    assert!(click_dec.is_solo_safe_protected);
    assert_eq!(click_dec.main_reason, MainAudibilityReason::SipSoloSafeKept);
}

#[test]
fn pfl_and_afl_priority_and_tap_points() {
    let mut policy = BusArbitrationPolicy::default();
    policy.pfl_trim_db = 3.0;
    policy.afl_trim_db = -1.5;
    policy.dim_main_db_during_listen = -12.0;

    let mut arbiter = match SoloBusArbiter::new(policy) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        arbiter
            .register_channel(track("master", ChannelKind::MasterBus, 0.0, 0.0, None))
            .is_ok()
    );
    assert!(
        arbiter
            .register_channel(track(
                "vocal",
                ChannelKind::AudioTrack,
                -5.0,
                0.4,
                Some("master")
            ))
            .is_ok()
    );
    assert!(
        arbiter
            .register_channel(track(
                "guitar",
                ChannelKind::AudioTrack,
                -8.0,
                -0.5,
                Some("master")
            ))
            .is_ok()
    );

    let snap_afl = match arbiter.request_solo(SoloRequest {
        channel_id: "vocal".to_owned(),
        mode: SoloMode::Afl,
        requested_at_tick: 1,
        exclusive_override: None,
    }) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(
        snap_afl.active_listen_source,
        MonitorBusSource::DimmedMainWithListen
    );
    assert_eq!(snap_afl.main_bus_dim_db, -12.0);
    assert_eq!(snap_afl.listen_bus_trim_db, -1.5);
    let vocal_dec = &snap_afl.decisions["vocal"];
    assert_eq!(vocal_dec.tap_point, TapPoint::PostFaderPostPanListen);
    assert_eq!(vocal_dec.effective_gain_db, -6.5);
    assert_eq!(vocal_dec.effective_pan, 0.4);
    assert_eq!(
        vocal_dec.main_reason,
        MainAudibilityReason::ListenBusActiveMainDimmed
    );

    let snap_pfl = match arbiter.request_solo(SoloRequest {
        channel_id: "guitar".to_owned(),
        mode: SoloMode::Pfl,
        requested_at_tick: 2,
        exclusive_override: None,
    }) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(snap_pfl.listen_bus_trim_db, 3.0);
    let guitar_dec = &snap_pfl.decisions["guitar"];
    assert_eq!(guitar_dec.tap_point, TapPoint::PreFaderPrePan);
    assert_eq!(guitar_dec.effective_gain_db, 3.0);
    assert_eq!(guitar_dec.effective_pan, 0.0);
}

#[test]
fn exclusive_mode_and_upstream_group_propagation() {
    let mut arbiter = match setup_basic_mixer() {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let snap = match arbiter.request_solo(SoloRequest {
        channel_id: "drums_bus".to_owned(),
        mode: SoloMode::Sip,
        requested_at_tick: 5,
        exclusive_override: None,
    }) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(snap.implicit_unmuted_channels.contains("kick"));
    assert!(snap.implicit_unmuted_channels.contains("snare"));
    assert!(snap.decisions["kick"].main_audible);
    assert!(snap.decisions["snare"].main_audible);

    let snap_ex = match arbiter.request_solo(SoloRequest {
        channel_id: "snare".to_owned(),
        mode: SoloMode::Sip,
        requested_at_tick: 6,
        exclusive_override: Some(SoloExclusivity::Exclusive),
    }) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(snap_ex.active_solo_channels.len(), 1);
    assert!(snap_ex.active_solo_channels.contains_key("snare"));
    assert!(snap_ex.sip_muted_channels.contains("kick"));
}

#[test]
fn recording_cancels_listen_buses_and_blocks_new_listen() {
    let mut arbiter = match setup_basic_mixer() {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        arbiter
            .request_solo(SoloRequest {
                channel_id: "kick".to_owned(),
                mode: SoloMode::Pfl,
                requested_at_tick: 1,
                exclusive_override: None,
            })
            .is_ok()
    );
    assert!(
        arbiter
            .request_solo(SoloRequest {
                channel_id: "snare".to_owned(),
                mode: SoloMode::Sip,
                requested_at_tick: 2,
                exclusive_override: None,
            })
            .is_ok()
    );

    let cancelled = arbiter.set_transport_recording(true, 3);
    assert_eq!(cancelled, vec!["kick".to_owned()]);
    assert!(arbiter.is_transport_recording());

    let err = arbiter.request_solo(SoloRequest {
        channel_id: "kick".to_owned(),
        mode: SoloMode::Afl,
        requested_at_tick: 4,
        exclusive_override: None,
    });
    assert!(matches!(
        err,
        Err(SoloArbitrationError::RecordModeBlocksListen(SoloMode::Afl))
    ));
    let msg = match err {
        Err(e) => e.to_string(),
        Ok(_) => String::new(),
    };
    assert!(msg.contains("录音状态"));
}

#[test]
fn validation_rejects_cycles_master_solo_and_bad_policy() {
    let mut bad_policy = BusArbitrationPolicy::default();
    bad_policy.priority_order = [SoloMode::Pfl, SoloMode::Pfl, SoloMode::Sip];
    let policy_err = validate_policy(&bad_policy);
    assert!(matches!(
        policy_err,
        Err(SoloArbitrationError::DuplicatePriorityMode(SoloMode::Pfl))
    ));

    let mut arbiter = match setup_basic_mixer() {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let master_err = arbiter.request_solo(SoloRequest {
        channel_id: "master".to_owned(),
        mode: SoloMode::Sip,
        requested_at_tick: 1,
        exclusive_override: None,
    });
    assert!(matches!(
        master_err,
        Err(SoloArbitrationError::MasterBusSoloForbidden(ref id)) if id == "master"
    ));

    let mut cycle_arbiter = SoloBusArbiter::default_arbiter();
    assert!(
        cycle_arbiter
            .register_channel(track(
                "bus_a",
                ChannelKind::GroupBus,
                0.0,
                0.0,
                Some("bus_b")
            ))
            .is_ok()
    );
    let cycle_err = cycle_arbiter.register_channel(track(
        "bus_b",
        ChannelKind::GroupBus,
        0.0,
        0.0,
        Some("bus_a"),
    ));
    assert!(matches!(
        cycle_err,
        Err(SoloArbitrationError::CycleDetected(_))
    ));
}

#[test]
fn gain_conversions_and_fingerprint_determinism() {
    assert_eq!(normalize_f64(-0.0), 0.0);
    assert!(normalize_f64(-0.0).is_sign_positive());

    let lin = match db_to_linear(-6.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!((lin - 0.501187).abs() < 1e-4);
    let back = match linear_to_db(lin) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!((back + 6.0).abs() < 1e-4);
    assert!(db_to_linear(f64::NAN).is_err());
    assert!(linear_to_db(-1.0).is_err());

    let mut a1 = match setup_basic_mixer() {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut a2 = match setup_basic_mixer() {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let s1 = match a1.request_solo(SoloRequest {
        channel_id: "kick".to_owned(),
        mode: SoloMode::Sip,
        requested_at_tick: 1,
        exclusive_override: None,
    }) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let s2 = match a2.request_solo(SoloRequest {
        channel_id: "kick".to_owned(),
        mode: SoloMode::Sip,
        requested_at_tick: 1,
        exclusive_override: None,
    }) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(s1.audit_fingerprint, s2.audit_fingerprint);
    let cleared = a1.clear_all_solo(2);
    assert!(cleared.active_solo_channels.is_empty());
    assert_eq!(cleared.active_listen_source, MonitorBusSource::MainProgram);
    assert!(!a1.audit_log().is_empty());
}
