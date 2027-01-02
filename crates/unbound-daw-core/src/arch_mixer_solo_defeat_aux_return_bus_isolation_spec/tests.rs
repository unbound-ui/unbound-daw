use std::collections::BTreeMap;

use super::{
    AuxSendRoute, AuxSendTap, BusId, ChannelKind, ChannelStrip, IsolationVerdict, MonitorBusRoute,
    SoloClearScope, SoloDefeatConsole, SoloDefeatError, SoloDefeatState, SoloMode,
};

fn make_strip(id: u32, label: &str, bank_id: u16, kind: ChannelKind) -> ChannelStrip {
    ChannelStrip {
        id: BusId(id),
        label: label.to_string(),
        bank_id,
        kind,
        muted: false,
        soloed: false,
        solo_defeat: false,
        solo_safe_locked: false,
        fader_db_tenths: 0,
        aux_sends: BTreeMap::new(),
        feeds_master: true,
    }
}

fn setup_basic_console(mode: SoloMode) -> SoloDefeatConsole {
    let mut console = SoloDefeatConsole::new(mode);
    let _ = console.register_channel(make_strip(1, "主唱", 1, ChannelKind::Audio));
    let _ = console.register_channel(make_strip(2, "贝斯", 1, ChannelKind::Audio));
    let _ = console.register_channel(make_strip(3, "合成器", 2, ChannelKind::Instrument));
    let mut reverb = make_strip(100, "混响返回", 1, ChannelKind::AuxReturn);
    reverb.solo_defeat = true;
    reverb.solo_safe_locked = true;
    let _ = console.register_channel(reverb);
    let _ = console.register_channel(make_strip(200, "延迟返回", 2, ChannelKind::AuxReturn));
    let _ = console.register_channel(make_strip(900, "主输出", 0, ChannelKind::Master));

    let _ = console.set_aux_send(
        BusId(1),
        AuxSendRoute {
            target_aux_id: BusId(100),
            tap: AuxSendTap::PostFader,
            send_level_db_tenths: -60,
            enabled: true,
            follow_channel_mute: true,
        },
    );
    let _ = console.set_aux_send(
        BusId(2),
        AuxSendRoute {
            target_aux_id: BusId(100),
            tap: AuxSendTap::PostFader,
            send_level_db_tenths: -90,
            enabled: true,
            follow_channel_mute: true,
        },
    );
    console
}

#[test]
fn sip_solo_defeat_keeps_aux_return_open_and_blocks_other_post_sends() {
    let mut console = setup_basic_console(SoloMode::SoloInPlace);
    assert_eq!(console.current_state(), SoloDefeatState::Idle);

    let state = console.set_solo(BusId(1), true);
    assert_eq!(state, Ok(SoloDefeatState::SoloWithDefeat));

    let eval = match console.evaluate() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "评估失败：{}", err);
            return;
        }
    };

    assert!(eval.any_solo_active);
    assert!(eval.isolated_aux_return_ids.contains(&BusId(100)));
    assert!(eval.muted_by_solo_ids.contains(&BusId(2)));
    assert!(eval.muted_by_solo_ids.contains(&BusId(200)));

    let vocal = eval.channels.get(&BusId(1));
    assert!(vocal.is_some());
    if let Some(ev) = vocal {
        assert_eq!(ev.verdict, IsolationVerdict::ActiveUnmuted);
        assert!(ev.audible_on_main);
        assert!(ev.active_aux_sends.contains(&BusId(100)));
    }

    let bass = eval.channels.get(&BusId(2));
    assert!(bass.is_some());
    if let Some(ev) = bass {
        assert_eq!(ev.verdict, IsolationVerdict::MutedByOtherSolo);
        assert!(!ev.audible_on_main);
        assert!(ev.blocked_aux_sends.contains(&BusId(100)));
    }

    let reverb = eval.channels.get(&BusId(100));
    assert!(reverb.is_some());
    if let Some(ev) = reverb {
        assert_eq!(ev.verdict, IsolationVerdict::ActiveSoloDefeat);
        assert!(ev.audible_on_main);
        assert!(ev.contributed_to_aux_return);
    }
}

#[test]
fn pfl_mode_preserves_main_mix_and_routes_solo_to_pfl_bus() {
    let mut console = setup_basic_console(SoloMode::PreFaderListen);
    let _ = console.set_solo(BusId(1), true);
    let eval = match console.evaluate() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "评估失败：{}", err);
            return;
        }
    };

    if let Some(vocal) = eval.channels.get(&BusId(1)) {
        assert!(vocal.audible_on_main);
        assert_eq!(vocal.monitor_route, MonitorBusRoute::PflBus);
    }
    if let Some(bass) = eval.channels.get(&BusId(2)) {
        assert!(bass.audible_on_main);
        assert_eq!(bass.monitor_route, MonitorBusRoute::Muted);
    }
    if let Some(reverb) = eval.channels.get(&BusId(100)) {
        assert_eq!(reverb.verdict, IsolationVerdict::ActiveSoloDefeat);
        assert_eq!(reverb.monitor_route, MonitorBusRoute::PflBus);
    }
}

#[test]
fn monitor_bypass_overrides_solo_monitoring_and_restores_cleanly() {
    let mut console = setup_basic_console(SoloMode::SoloInPlace);
    let _ = console.set_solo(BusId(1), true);
    assert_eq!(
        console.set_monitor_bypass(true),
        Ok(SoloDefeatState::MonitorBypassed)
    );

    let bypassed_eval = match console.evaluate() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "旁通评估失败：{}", err);
            return;
        }
    };
    if let Some(bass) = bypassed_eval.channels.get(&BusId(2)) {
        assert_eq!(bass.verdict, IsolationVerdict::MonitorBypassed);
        assert!(bass.audible_on_main);
        assert!(bass.audible_on_monitor);
        assert_eq!(bass.monitor_route, MonitorBusRoute::MainMix);
    }

    assert_eq!(
        console.set_monitor_bypass(false),
        Ok(SoloDefeatState::SoloWithDefeat)
    );
    let restored_eval = match console.evaluate() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "恢复评估失败：{}", err);
            return;
        }
    };
    assert!(restored_eval.muted_by_solo_ids.contains(&BusId(2)));
}

#[test]
fn clear_solo_scopes_and_snapshot_restore() {
    let mut console = setup_basic_console(SoloMode::SoloInPlace);
    let _ = console.set_solo(BusId(1), true);
    let _ = console.set_solo(BusId(3), true);
    let _ = console.set_selected(BusId(3), true);

    assert_eq!(console.clear_solo(SoloClearScope::SelectedOnly), Ok(1));
    let after_sel = match console.evaluate() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "评估失败：{}", err);
            return;
        }
    };
    assert_eq!(after_sel.active_solo_count, 1);

    assert_eq!(console.clear_solo(SoloClearScope::CurrentBank(1)), Ok(1));
    assert_eq!(console.current_state(), SoloDefeatState::Idle);

    assert_eq!(
        console.restore_last_snapshot(),
        Ok(SoloDefeatState::SoloWithDefeat)
    );
    assert_eq!(
        console.restore_last_snapshot(),
        Ok(SoloDefeatState::SoloWithDefeat)
    );
    assert_eq!(
        console.restore_last_snapshot(),
        Err(SoloDefeatError::EmptyUndoStack)
    );
}

#[test]
fn master_solo_and_invalid_routing_are_rejected() {
    let mut console = setup_basic_console(SoloMode::SoloInPlace);
    assert_eq!(
        console.set_solo(BusId(900), true),
        Err(SoloDefeatError::MasterCannotBeSoloed { channel_id: 900 })
    );
    assert_eq!(
        console.set_aux_send(
            BusId(1),
            AuxSendRoute {
                target_aux_id: BusId(1),
                tap: AuxSendTap::PreFader,
                send_level_db_tenths: 0,
                enabled: true,
                follow_channel_mute: true,
            },
        ),
        Err(SoloDefeatError::SelfRoutingCycle { channel_id: 1 })
    );
    assert_eq!(
        console.set_aux_send(
            BusId(1),
            AuxSendRoute {
                target_aux_id: BusId(2),
                tap: AuxSendTap::PostFader,
                send_level_db_tenths: 0,
                enabled: true,
                follow_channel_mute: true,
            },
        ),
        Err(SoloDefeatError::InvalidAuxSendTarget {
            source_id: 1,
            target_id: 2,
        })
    );
}

#[test]
fn solo_safe_lock_blocks_accidental_defeat_disable() {
    let mut console = setup_basic_console(SoloMode::SoloInPlace);
    let err = console.set_solo_defeat(BusId(100), false);
    assert!(matches!(
        err,
        Err(SoloDefeatError::StateTransitionRejected { .. })
    ));
}

#[test]
fn dim_attenuation_applies_to_non_bypassed_main_monitor() {
    let mut console = setup_basic_console(SoloMode::SoloInPlace);
    assert_eq!(console.set_dim(true, -180), Ok(()));
    let eval = match console.evaluate() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "衰减评估失败：{}", err);
            return;
        }
    };
    if let Some(vocal) = eval.channels.get(&BusId(1)) {
        assert_eq!(vocal.monitor_route, MonitorBusRoute::DimmedMain);
        assert_eq!(vocal.effective_gain_db_tenths, Some(-180));
    }
    let _ = console.set_monitor_bypass(true);
    let bypass_eval = match console.evaluate() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "旁通评估失败：{}", err);
            return;
        }
    };
    if let Some(vocal) = bypass_eval.channels.get(&BusId(1)) {
        assert_eq!(vocal.monitor_route, MonitorBusRoute::MainMix);
        assert_eq!(vocal.effective_gain_db_tenths, Some(0));
    }
}

#[test]
fn audit_log_records_state_transitions() {
    let mut console = setup_basic_console(SoloMode::SoloInPlace);
    let _ = console.set_solo(BusId(1), true);
    let _ = console.set_mode(SoloMode::AfterFaderListen);
    let _ = console.set_monitor_bypass(true);
    let _ = console.clear_solo(SoloClearScope::AllChannels);
    assert_eq!(console.audit_log().len(), 4);
    assert_eq!(console.audit_log()[0].step, 1);
    assert_eq!(console.audit_log()[3].solo_count_after, 0);
}
