use super::*;

fn cid(raw: &str) -> Result<ChannelId, SoloBusError> {
    ChannelId::new(raw)
}

fn build_standard_mixer() -> Result<MixerSoloBusEngine, SoloBusError> {
    let mut engine = MixerSoloBusEngine::new(SoloMode::Sip, SoloSelectionMode::Latch);

    let master_id = cid("master")?;
    let drums_bus_id = cid("bus_drums")?;
    let kick_id = cid("ch_kick")?;
    let snare_id = cid("ch_snare")?;
    let vocal_id = cid("ch_vocal")?;
    let guitar_id = cid("ch_guitar")?;
    let reverb_id = cid("fx_reverb")?;
    let delay_id = cid("fx_delay")?;
    let click_id = cid("ch_click")?;

    engine.register_channel(MixerChannelConfig::new(
        master_id.clone(),
        "主输出",
        ChannelKind::Master,
    ))?;

    let mut drums_bus =
        MixerChannelConfig::new(drums_bus_id.clone(), "鼓组母线", ChannelKind::GroupBus);
    drums_bus.output_bus = Some(master_id.clone());
    engine.register_channel(drums_bus)?;

    let mut reverb = MixerChannelConfig::new(reverb_id.clone(), "混响返回", ChannelKind::FxReturn);
    reverb.output_bus = Some(master_id.clone());
    reverb.solo_safe = SoloSafePolicy::Enabled;
    engine.register_channel(reverb)?;

    let mut delay = MixerChannelConfig::new(delay_id.clone(), "延迟返回", ChannelKind::FxReturn);
    delay.output_bus = Some(master_id.clone());
    engine.register_channel(delay)?;

    let mut click = MixerChannelConfig::new(click_id, "节拍器", ChannelKind::Metronome);
    click.output_bus = Some(master_id.clone());
    click.solo_safe = SoloSafePolicy::Enabled;
    engine.register_channel(click)?;

    let mut kick = MixerChannelConfig::new(kick_id, "底鼓", ChannelKind::Audio);
    kick.output_bus = Some(drums_bus_id.clone());
    engine.register_channel(kick)?;

    let mut snare = MixerChannelConfig::new(snare_id, "军鼓", ChannelKind::Audio);
    snare.output_bus = Some(drums_bus_id);
    snare.fx_sends.insert(delay_id, 0.4);
    engine.register_channel(snare)?;

    let mut vocal = MixerChannelConfig::new(vocal_id, "人声", ChannelKind::Audio);
    vocal.output_bus = Some(master_id.clone());
    vocal.fx_sends.insert(reverb_id, 0.6);
    engine.register_channel(vocal)?;

    let mut guitar = MixerChannelConfig::new(guitar_id, "吉他", ChannelKind::Audio);
    guitar.output_bus = Some(master_id);
    engine.register_channel(guitar)?;

    Ok(engine)
}

#[test]
fn sip_mutes_non_solo_channels_and_protects_bus_fx_and_solo_safe() -> Result<(), SoloBusError> {
    let mut engine = build_standard_mixer()?;
    let snare_id = cid("ch_snare")?;
    let kick_id = cid("ch_kick")?;
    let guitar_id = cid("ch_guitar")?;
    let bus_id = cid("bus_drums")?;
    let delay_id = cid("fx_delay")?;
    let reverb_id = cid("fx_reverb")?;
    let click_id = cid("ch_click")?;
    let master_id = cid("master")?;

    engine.toggle_solo(&snare_id)?;
    let eval = engine.evaluate();

    assert!(eval.sip_muting_active);
    assert!(!eval.listen_bus.active);
    assert_eq!(eval.listen_bus.tap_point, ListenTapPoint::None);

    let Some(snare) = eval.channels.get(&snare_id) else {
        return Err(SoloBusError::ChannelNotFound {
            id: snare_id.to_string(),
        });
    };
    assert!(snare.explicit_solo);
    assert!(!snare.implicit_sip_muted);
    assert!(snare.main_mix_audible);

    let Some(kick) = eval.channels.get(&kick_id) else {
        return Err(SoloBusError::ChannelNotFound {
            id: kick_id.to_string(),
        });
    };
    assert!(kick.implicit_sip_muted);
    assert!(kick.effective_muted);
    assert!(!kick.main_mix_audible);

    let Some(guitar) = eval.channels.get(&guitar_id) else {
        return Err(SoloBusError::ChannelNotFound {
            id: guitar_id.to_string(),
        });
    };
    assert!(guitar.implicit_sip_muted);

    let Some(bus) = eval.channels.get(&bus_id) else {
        return Err(SoloBusError::ChannelNotFound {
            id: bus_id.to_string(),
        });
    };
    assert!(bus.bus_path_protected);
    assert!(!bus.implicit_sip_muted);
    assert!(bus.main_mix_audible);

    let Some(delay) = eval.channels.get(&delay_id) else {
        return Err(SoloBusError::ChannelNotFound {
            id: delay_id.to_string(),
        });
    };
    assert!(delay.fx_return_protected);
    assert!(!delay.implicit_sip_muted);
    assert!(delay.main_mix_audible);

    let Some(reverb) = eval.channels.get(&reverb_id) else {
        return Err(SoloBusError::ChannelNotFound {
            id: reverb_id.to_string(),
        });
    };
    assert!(reverb.solo_safe);
    assert!(!reverb.implicit_sip_muted);
    assert!(reverb.main_mix_audible);

    let Some(click) = eval.channels.get(&click_id) else {
        return Err(SoloBusError::ChannelNotFound {
            id: click_id.to_string(),
        });
    };
    assert!(click.solo_safe);
    assert!(!click.implicit_sip_muted);

    let Some(master) = eval.channels.get(&master_id) else {
        return Err(SoloBusError::ChannelNotFound {
            id: master_id.to_string(),
        });
    };
    assert!(!master.implicit_sip_muted);
    assert!(master.main_mix_audible);

    Ok(())
}

#[test]
fn sip_soloing_group_bus_protects_member_channels_and_their_fx() -> Result<(), SoloBusError> {
    let mut engine = build_standard_mixer()?;
    let bus_id = cid("bus_drums")?;
    let kick_id = cid("ch_kick")?;
    let snare_id = cid("ch_snare")?;
    let delay_id = cid("fx_delay")?;
    let guitar_id = cid("ch_guitar")?;

    engine.toggle_solo(&bus_id)?;
    let eval = engine.evaluate();

    let Some(kick) = eval.channels.get(&kick_id) else {
        return Err(SoloBusError::ChannelNotFound {
            id: kick_id.to_string(),
        });
    };
    assert!(kick.group_member_protected);
    assert!(!kick.implicit_sip_muted);
    assert!(kick.main_mix_audible);

    let Some(snare) = eval.channels.get(&snare_id) else {
        return Err(SoloBusError::ChannelNotFound {
            id: snare_id.to_string(),
        });
    };
    assert!(snare.group_member_protected);
    assert!(!snare.implicit_sip_muted);

    let Some(delay) = eval.channels.get(&delay_id) else {
        return Err(SoloBusError::ChannelNotFound {
            id: delay_id.to_string(),
        });
    };
    assert!(delay.fx_return_protected);
    assert!(!delay.implicit_sip_muted);

    let Some(guitar) = eval.channels.get(&guitar_id) else {
        return Err(SoloBusError::ChannelNotFound {
            id: guitar_id.to_string(),
        });
    };
    assert!(guitar.implicit_sip_muted);

    Ok(())
}

#[test]
fn afl_and_pfl_are_non_destructive_and_differ_on_mute_and_fader() -> Result<(), SoloBusError> {
    let mut engine = build_standard_mixer()?;
    let vocal_id = cid("ch_vocal")?;
    let guitar_id = cid("ch_guitar")?;

    engine.set_user_mute(&vocal_id, true)?;
    engine.set_fader_db(&vocal_id, -96.0)?;
    engine.toggle_solo(&vocal_id)?;

    engine.set_solo_mode(SoloMode::Afl);
    let afl = engine.evaluate();
    assert!(!afl.sip_muting_active);
    assert!(afl.listen_bus.active);
    assert_eq!(afl.listen_bus.tap_point, ListenTapPoint::AfterFader);
    assert_eq!(afl.listen_bus.dim_main_mix_db, -12.0);

    let Some(guitar_afl) = afl.channels.get(&guitar_id) else {
        return Err(SoloBusError::ChannelNotFound {
            id: guitar_id.to_string(),
        });
    };
    assert!(!guitar_afl.implicit_sip_muted);
    assert!(guitar_afl.main_mix_audible);

    let Some(vocal_afl) = afl.channels.get(&vocal_id) else {
        return Err(SoloBusError::ChannelNotFound {
            id: vocal_id.to_string(),
        });
    };
    assert_eq!(vocal_afl.monitor_route, MonitorBusRoute::ListenBus);
    assert_eq!(vocal_afl.listen_tap, ListenTapPoint::AfterFader);
    assert!(!vocal_afl.listen_bus_audible);

    engine.set_solo_mode(SoloMode::Pfl);
    let pfl = engine.evaluate();
    assert!(!pfl.sip_muting_active);
    assert!(pfl.listen_bus.active);
    assert_eq!(pfl.listen_bus.tap_point, ListenTapPoint::PreFader);

    let Some(vocal_pfl) = pfl.channels.get(&vocal_id) else {
        return Err(SoloBusError::ChannelNotFound {
            id: vocal_id.to_string(),
        });
    };
    assert_eq!(vocal_pfl.monitor_route, MonitorBusRoute::ListenBus);
    assert_eq!(vocal_pfl.listen_tap, ListenTapPoint::PreFader);
    assert!(vocal_pfl.listen_bus_audible);
    assert!(!vocal_pfl.main_mix_audible);

    Ok(())
}

#[test]
fn xor_and_latch_selection_modes_and_clear_all_solo() -> Result<(), SoloBusError> {
    let mut engine = build_standard_mixer()?;
    let vocal_id = cid("ch_vocal")?;
    let guitar_id = cid("ch_guitar")?;
    let kick_id = cid("ch_kick")?;

    engine.set_user_mute(&guitar_id, true)?;
    engine.set_selection_mode(SoloSelectionMode::Xor);

    assert!(engine.toggle_solo(&vocal_id)?);
    assert_eq!(engine.soloed_ids().len(), 1);
    assert!(engine.soloed_ids().contains(&vocal_id));

    assert!(engine.toggle_solo(&kick_id)?);
    assert_eq!(engine.soloed_ids().len(), 1);
    assert!(engine.soloed_ids().contains(&kick_id));
    assert!(!engine.soloed_ids().contains(&vocal_id));

    assert!(!engine.toggle_solo(&kick_id)?);
    assert!(engine.soloed_ids().is_empty());

    engine.set_selection_mode(SoloSelectionMode::Latch);
    assert!(engine.toggle_solo(&vocal_id)?);
    assert!(engine.toggle_solo(&kick_id)?);
    assert_eq!(engine.soloed_ids().len(), 2);

    let outcome = engine.clear_all_solo();
    assert_eq!(
        outcome,
        ClearSoloOutcome::Cleared {
            restored_count: 2,
            prior_solo_ids: vec!["ch_kick".to_string(), "ch_vocal".to_string()],
        }
    );
    assert_eq!(engine.clear_all_solo(), ClearSoloOutcome::AlreadyClear);

    let eval = engine.evaluate();
    assert!(!eval.any_solo_active);
    let Some(guitar) = eval.channels.get(&guitar_id) else {
        return Err(SoloBusError::ChannelNotFound {
            id: guitar_id.to_string(),
        });
    };
    assert!(guitar.user_muted);
    assert!(!guitar.implicit_sip_muted);
    assert!(guitar.effective_muted);

    let Some(vocal) = eval.channels.get(&vocal_id) else {
        return Err(SoloBusError::ChannelNotFound {
            id: vocal_id.to_string(),
        });
    };
    assert!(!vocal.user_muted);
    assert!(!vocal.implicit_sip_muted);
    assert!(vocal.main_mix_audible);

    Ok(())
}

#[test]
fn validation_errors_and_chinese_messages_and_snapshot_restore() -> Result<(), SoloBusError> {
    let mut engine = build_standard_mixer()?;
    let master_id = cid("master")?;
    let bus_id = cid("bus_drums")?;
    let kick_id = cid("ch_kick")?;
    let guitar_id = cid("ch_guitar")?;

    let empty_err = ChannelId::new("   ");
    assert!(matches!(empty_err, Err(SoloBusError::EmptyChannelId)));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("不能为空"));
    }

    let master_solo = engine.toggle_solo(&master_id);
    assert!(matches!(
        master_solo,
        Err(SoloBusError::MasterCannotBeSoloed { .. })
    ));
    if let Err(err) = master_solo {
        assert!(err.to_string().contains("主母线不允许执行独奏"));
    }

    let master_route = engine.connect_output(&master_id, Some(bus_id.clone()));
    assert!(matches!(
        master_route,
        Err(SoloBusError::MasterCannotBeRouted { .. })
    ));

    let bad_fx = engine.set_fx_send(&kick_id, &guitar_id, 0.5);
    assert!(matches!(
        bad_fx,
        Err(SoloBusError::TargetNotFxReturn { .. })
    ));

    let bad_send = engine.set_fx_send(&kick_id, &cid("fx_reverb")?, 1.5);
    assert!(matches!(
        bad_send,
        Err(SoloBusError::InvalidSendLevel { .. })
    ));

    let no_snap = engine.restore_last_snapshot();
    assert!(matches!(no_snap, Err(SoloBusError::NoSnapshotAvailable)));

    engine.set_user_mute(&guitar_id, true)?;
    engine.toggle_solo(&kick_id)?;
    engine.set_user_mute(&guitar_id, false)?;
    engine.set_solo_mode(SoloMode::Pfl);

    let restored = engine.restore_last_snapshot()?;
    assert_eq!(restored.solo_mode, SoloMode::Sip);
    assert!(!restored.any_solo_active);
    let Some(guitar) = restored.channels.get(&guitar_id) else {
        return Err(SoloBusError::ChannelNotFound {
            id: guitar_id.to_string(),
        });
    };
    assert!(guitar.user_muted);

    Ok(())
}

#[test]
fn solo_safe_channel_still_respects_explicit_user_mute() -> Result<(), SoloBusError> {
    let mut engine = build_standard_mixer()?;
    let click_id = cid("ch_click")?;
    let kick_id = cid("ch_kick")?;

    engine.set_user_mute(&click_id, true)?;
    engine.toggle_solo(&kick_id)?;

    let eval = engine.evaluate();
    let Some(click) = eval.channels.get(&click_id) else {
        return Err(SoloBusError::ChannelNotFound {
            id: click_id.to_string(),
        });
    };
    assert!(click.solo_safe);
    assert!(!click.implicit_sip_muted);
    assert!(click.user_muted);
    assert!(click.effective_muted);
    assert!(!click.main_mix_audible);

    Ok(())
}
