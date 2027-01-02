use super::*;

fn build_standard_mixer() -> Result<MixerSoloEngine, MixerSoloError> {
    let mut engine = MixerSoloEngine::with_default_config();
    engine.register_channel(MixerChannelDescriptor::new(
        "master",
        "主输出",
        ChannelRole::MasterBus,
    ))?;
    engine.register_channel(
        MixerChannelDescriptor::new("drum_bus", "鼓组总线", ChannelRole::GroupBus)
            .with_output_bus("master")
            .with_fader_db(-1.5),
    )?;
    engine.register_channel(
        MixerChannelDescriptor::new("kick", "底鼓", ChannelRole::AudioTrack)
            .with_output_bus("drum_bus")
            .with_fader_db(-2.0),
    )?;
    engine.register_channel(
        MixerChannelDescriptor::new("snare", "军鼓", ChannelRole::AudioTrack)
            .with_output_bus("drum_bus")
            .with_fader_db(-3.0),
    )?;
    engine.register_channel(
        MixerChannelDescriptor::new("vocal", "人声主唱", ChannelRole::AudioTrack)
            .with_output_bus("master")
            .with_fader_db(-1.0),
    )?;
    engine.register_channel(
        MixerChannelDescriptor::new("click", "节拍器", ChannelRole::InstrumentTrack)
            .with_output_bus("master")
            .with_fader_db(-6.0),
    )?;
    engine.register_channel(
        MixerChannelDescriptor::new("fx_delay", "延迟效果返回", ChannelRole::FxReturn)
            .with_output_bus("master")
            .with_fader_db(-8.0),
    )?;
    engine.register_channel(
        MixerChannelDescriptor::new("fx_reverb", "混响效果返回", ChannelRole::FxReturn)
            .with_output_bus("master")
            .with_fader_db(-6.0),
    )?;
    engine.register_send(SendRoute::new(
        "send_vocal_delay",
        "vocal",
        "fx_delay",
        SendTapPoint::PostFader,
    ))?;
    engine.register_send(SendRoute::new(
        "send_delay_reverb",
        "fx_delay",
        "fx_reverb",
        SendTapPoint::PostFader,
    ))?;
    engine.register_send(SendRoute::new(
        "send_snare_reverb",
        "snare",
        "fx_reverb",
        SendTapPoint::PreFader,
    ))?;
    Ok(engine)
}

#[test]
fn test_exclusive_vs_additive_solo_modes() -> Result<(), String> {
    let mut engine = build_standard_mixer().map_err(|e| e.to_string())?;
    engine.set_selection_mode(SoloSelectionMode::Exclusive);

    let snap1 = engine.solo_channel("kick").map_err(|e| e.to_string())?;
    assert_eq!(snap1.active_solo_channels.len(), 1);
    assert!(snap1.active_solo_channels.contains("kick"));

    let snap2 = engine.solo_channel("vocal").map_err(|e| e.to_string())?;
    assert_eq!(snap2.active_solo_channels.len(), 1);
    assert!(snap2.active_solo_channels.contains("vocal"));
    assert!(!snap2.active_solo_channels.contains("kick"));

    engine.set_selection_mode(SoloSelectionMode::Additive);
    let snap3 = engine.solo_channel("kick").map_err(|e| e.to_string())?;
    assert_eq!(snap3.active_solo_channels.len(), 2);
    assert!(snap3.active_solo_channels.contains("vocal"));
    assert!(snap3.active_solo_channels.contains("kick"));

    let snap4 = engine.toggle_solo("kick").map_err(|e| e.to_string())?;
    assert_eq!(snap4.active_solo_channels.len(), 1);
    assert!(snap4.active_solo_channels.contains("vocal"));
    Ok(())
}

#[test]
fn test_solo_defeat_protects_channels_from_sip_mute() -> Result<(), String> {
    let mut engine = build_standard_mixer().map_err(|e| e.to_string())?;
    engine
        .set_solo_defeat("click", true)
        .map_err(|e| e.to_string())?;

    let snap = engine.solo_channel("kick").map_err(|e| e.to_string())?;
    let click_state = snap
        .channels
        .get("click")
        .ok_or_else(|| "缺少节拍器通道状态".to_string())?;
    assert!(click_state.solo_defeat_active);
    assert!(click_state.audible_on_main_mix);
    assert_eq!(
        click_state.effective_mute_reason,
        EffectiveMuteReason::NotMuted
    );
    assert_eq!(
        click_state.indicator_state,
        SoloIndicatorState::SoloDefeatProtected
    );

    let snare_state = snap
        .channels
        .get("snare")
        .ok_or_else(|| "缺少军鼓通道状态".to_string())?;
    assert!(!snare_state.audible_on_main_mix);
    assert_eq!(
        snare_state.effective_mute_reason,
        EffectiveMuteReason::SoloInPlaceMuted
    );

    let err = engine.set_solo_defeat("master", false);
    assert!(matches!(err, Err(MixerSoloError::SoloDefeatLocked { .. })));
    if let Err(error_val) = err {
        assert!(error_val.to_string().contains("已锁定独奏保护"));
    }
    Ok(())
}

#[test]
fn test_fx_return_transitive_and_direct_auto_unmute() -> Result<(), String> {
    let mut engine = build_standard_mixer().map_err(|e| e.to_string())?;
    let snap_transitive = engine.solo_channel("vocal").map_err(|e| e.to_string())?;
    assert!(snap_transitive.auto_unmuted_fx_returns.contains("fx_delay"));
    assert!(
        snap_transitive
            .auto_unmuted_fx_returns
            .contains("fx_reverb")
    );
    let reverb_state = snap_transitive
        .channels
        .get("fx_reverb")
        .ok_or_else(|| "缺少混响通道状态".to_string())?;
    assert!(reverb_state.audible_on_main_mix);
    assert!(reverb_state.auto_unmuted_fx_return);
    assert_eq!(
        reverb_state.indicator_state,
        SoloIndicatorState::AutoUnmutedFxReturn
    );
    assert!(reverb_state.linked_send_ids.contains("send_delay_reverb"));

    engine.set_fx_return_link_policy(FxReturnLinkPolicy::DirectSendsOnly);
    let snap_direct = engine.evaluate_routing();
    assert!(snap_direct.auto_unmuted_fx_returns.contains("fx_delay"));
    assert!(!snap_direct.auto_unmuted_fx_returns.contains("fx_reverb"));

    engine
        .set_send_enabled("send_vocal_delay", false)
        .map_err(|e| e.to_string())?;
    let snap_bypassed = engine.evaluate_routing();
    assert!(!snap_bypassed.auto_unmuted_fx_returns.contains("fx_delay"));
    Ok(())
}

#[test]
fn test_afl_and_pfl_dedicated_monitor_bus_switching() -> Result<(), String> {
    let mut cfg = MixerSoloConfig::default();
    cfg.monitor_bus_trim_db = -3.0;
    cfg.pfl_dim_main_mix_db = -18.0;
    cfg.pfl_mono_sum = true;
    let mut engine = MixerSoloEngine::new(cfg).map_err(|e| e.to_string())?;
    engine
        .register_channel(MixerChannelDescriptor::new(
            "master",
            "主输出",
            ChannelRole::MasterBus,
        ))
        .map_err(|e| e.to_string())?;
    engine
        .register_channel(
            MixerChannelDescriptor::new("vocal", "人声", ChannelRole::AudioTrack)
                .with_output_bus("master")
                .with_fader_db(-4.0),
        )
        .map_err(|e| e.to_string())?;
    engine
        .register_channel(
            MixerChannelDescriptor::new("guitar", "吉他", ChannelRole::AudioTrack)
                .with_output_bus("master")
                .with_fader_db(-5.0),
        )
        .map_err(|e| e.to_string())?;
    engine
        .register_channel(
            MixerChannelDescriptor::new("fx_hall", "大厅混响", ChannelRole::FxReturn)
                .with_output_bus("master")
                .with_fader_db(-6.0),
        )
        .map_err(|e| e.to_string())?;
    engine
        .register_send(SendRoute::new(
            "s1",
            "vocal",
            "fx_hall",
            SendTapPoint::PostFader,
        ))
        .map_err(|e| e.to_string())?;

    engine.solo_channel("vocal").map_err(|e| e.to_string())?;

    let afl = engine.set_solo_bus_mode(SoloBusMode::AfterFaderListen);
    assert!(afl.monitor_bus.active_solo_bus_monitoring);
    assert_eq!(afl.monitor_bus.main_mix_dim_db, -18.0);
    assert_eq!(afl.monitor_bus.tapped_channels.len(), 2);
    let guitar_afl = afl
        .channels
        .get("guitar")
        .ok_or_else(|| "缺少吉他通道状态".to_string())?;
    assert!(guitar_afl.audible_on_main_mix);
    assert!(!guitar_afl.routed_to_solo_bus);

    let vocal_afl_tap = afl
        .monitor_bus
        .tapped_channels
        .iter()
        .find(|t| t.channel_id == "vocal")
        .ok_or_else(|| "缺少人声 AFL 监听点".to_string())?;
    assert_eq!(vocal_afl_tap.tap_point, MonitorTapPoint::AfterFader);
    assert!((vocal_afl_tap.effective_gain_db - (-7.0)).abs() < 1e-9);
    assert!(!vocal_afl_tap.mono_sum);

    let pfl = engine.set_solo_bus_mode(SoloBusMode::PreFaderListen);
    assert!(pfl.monitor_bus.active_solo_bus_monitoring);
    assert_eq!(pfl.monitor_bus.tapped_channels.len(), 1);
    let vocal_pfl_tap = &pfl.monitor_bus.tapped_channels[0];
    assert_eq!(vocal_pfl_tap.channel_id, "vocal");
    assert_eq!(vocal_pfl_tap.tap_point, MonitorTapPoint::PreFader);
    assert!((vocal_pfl_tap.effective_gain_db - (-3.0)).abs() < 1e-9);
    assert!(vocal_pfl_tap.mono_sum);
    Ok(())
}

#[test]
fn test_clear_all_recall_and_suspend_fsm() -> Result<(), String> {
    let mut engine = build_standard_mixer().map_err(|e| e.to_string())?;
    assert_eq!(engine.fsm_state(), ClearSoloFsmState::Idle);

    engine
        .batch_set_solos(&["kick", "vocal"])
        .map_err(|e| e.to_string())?;
    assert_eq!(engine.fsm_state(), ClearSoloFsmState::SoloActive);

    let suspended = engine.suspend_solo_mode();
    assert_eq!(suspended.fsm_state, ClearSoloFsmState::Suspended);
    assert!(suspended.active_solo_channels.is_empty());

    let resumed = engine.resume_solo_mode();
    assert_eq!(resumed.fsm_state, ClearSoloFsmState::SoloActive);
    assert_eq!(resumed.active_solo_channels.len(), 2);

    let cleared = engine.clear_all_solos();
    assert_eq!(cleared.fsm_state, ClearSoloFsmState::ClearedRecallReady);
    assert!(cleared.active_solo_channels.is_empty());
    assert_eq!(cleared.recall_solo_channels.len(), 2);

    let recalled = engine.recall_last_solos().map_err(|e| e.to_string())?;
    assert_eq!(recalled.fsm_state, ClearSoloFsmState::SoloActive);
    assert!(recalled.active_solo_channels.contains("kick"));
    assert!(recalled.active_solo_channels.contains("vocal"));

    engine.clear_all_solos();
    engine.discard_solo_recall();
    assert_eq!(engine.fsm_state(), ClearSoloFsmState::Idle);
    assert!(matches!(
        engine.recall_last_solos(),
        Err(MixerSoloError::NoSoloRecallAvailable)
    ));
    Ok(())
}

#[test]
fn test_group_bus_upstream_and_downstream_propagation_and_user_mute() -> Result<(), String> {
    let mut engine = build_standard_mixer().map_err(|e| e.to_string())?;
    let snap_group = engine.solo_channel("drum_bus").map_err(|e| e.to_string())?;
    assert!(snap_group.auto_unmuted_upstream_members.contains("kick"));
    assert!(snap_group.auto_unmuted_upstream_members.contains("snare"));
    assert!(snap_group.auto_unmuted_buses.contains("master"));
    assert!(snap_group.auto_unmuted_fx_returns.contains("fx_reverb"));

    engine.clear_all_solos();
    engine
        .set_user_mute("kick", true)
        .map_err(|e| e.to_string())?;
    let snap_override = engine.solo_channel("kick").map_err(|e| e.to_string())?;
    let kick_override = snap_override
        .channels
        .get("kick")
        .ok_or_else(|| "缺少底鼓状态".to_string())?;
    assert!(kick_override.audible_on_main_mix);

    engine.set_mute_interaction_policy(SoloMuteInteractionPolicy::UserMutePreservedUnderSolo);
    let snap_preserved = engine.evaluate_routing();
    let kick_preserved = snap_preserved
        .channels
        .get("kick")
        .ok_or_else(|| "缺少底鼓状态".to_string())?;
    assert!(!kick_preserved.audible_on_main_mix);
    assert_eq!(
        kick_preserved.effective_mute_reason,
        EffectiveMuteReason::UserMuted
    );
    Ok(())
}

#[test]
fn test_snapshot_roundtrip_validation_and_chinese_errors() -> Result<(), String> {
    let mut engine = build_standard_mixer().map_err(|e| e.to_string())?;
    engine.solo_channel("vocal").map_err(|e| e.to_string())?;
    let before = engine.evaluate_routing();
    let snapshot = engine.export_snapshot();

    engine.clear_all_solos();
    let restored = engine
        .restore_snapshot(&snapshot)
        .map_err(|e| e.to_string())?;
    assert_eq!(before.fingerprint, restored.fingerprint);

    let mut tampered = snapshot;
    tampered.checksum = "solo-snap-v1:0000000000000000".to_string();
    let err = engine.restore_snapshot(&tampered);
    assert!(matches!(
        err,
        Err(MixerSoloError::SnapshotChecksumMismatch { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("校验失败"));
    }

    let role_err = engine.solo_channel("master");
    assert!(matches!(
        role_err,
        Err(MixerSoloError::SoloNotAllowedForRole { .. })
    ));
    if let Err(e) = role_err {
        assert!(e.to_string().contains("主输出总线"));
    }

    let cycle_err = engine.register_send(SendRoute::new(
        "bad_cycle",
        "fx_reverb",
        "fx_delay",
        SendTapPoint::PostFader,
    ));
    assert!(matches!(
        cycle_err,
        Err(MixerSoloError::SendCycleDetected { .. })
    ));
    if let Err(e) = cycle_err {
        assert!(e.to_string().contains("环路"));
    }

    let batch_err = engine.batch_set_solos(&["kick", "nonexistent"]);
    assert!(matches!(
        batch_err,
        Err(MixerSoloError::ChannelNotFound { .. })
    ));
    assert!(engine.active_solo_channels().contains("vocal"));
    assert!(!engine.active_solo_channels().contains("kick"));
    Ok(())
}
