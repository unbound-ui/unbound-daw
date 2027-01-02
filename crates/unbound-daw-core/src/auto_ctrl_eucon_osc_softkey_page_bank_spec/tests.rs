use super::*;

fn sample_channels(count: usize) -> Vec<ChannelDescriptor> {
    let mut channels = Vec::with_capacity(count);
    for i in 0..count {
        let id = (i + 1) as u64;
        let kind = match i % 4 {
            0 => TrackKind::Audio,
            1 => TrackKind::Midi,
            2 => TrackKind::Instrument,
            _ => TrackKind::Bus,
        };
        let mut ch = ChannelDescriptor::new(id, format!("轨道{}", i + 1), kind, i);
        ch.group_id = Some(((i / 4) + 1) as u32);
        channels.push(ch);
    }
    channels
}

#[test]
fn protocol_and_surface_defaults_are_consistent() {
    assert!(ConsoleProtocol::EuCon.supports_eucon());
    assert!(!ConsoleProtocol::EuCon.supports_osc());
    assert!(ConsoleProtocol::OscUdp.supports_osc());
    assert!(ConsoleProtocol::OscTcp.supports_osc());
    assert!(ConsoleProtocol::HybridBridge.supports_eucon());
    assert!(ConsoleProtocol::HybridBridge.supports_osc());
    assert_eq!(ConsoleProtocol::all_mask(), 0b1111);

    assert_eq!(
        HardwareSurfaceModel::AvidS1.default_bank_width(),
        ChannelBankWidth::Strips8
    );
    assert_eq!(
        HardwareSurfaceModel::AvidS3.default_bank_width(),
        ChannelBankWidth::Strips16
    );
    assert_eq!(
        HardwareSurfaceModel::AvidS6.default_bank_width(),
        ChannelBankWidth::Strips24
    );
    assert_eq!(
        HardwareSurfaceModel::OscTablet16.default_bank_width(),
        ChannelBankWidth::Strips16
    );
    assert_eq!(ChannelBankWidth::from_u16(8), Ok(ChannelBankWidth::Strips8));
    assert_eq!(
        ChannelBankWidth::from_u16(16),
        Ok(ChannelBankWidth::Strips16)
    );
    assert_eq!(
        ChannelBankWidth::from_u16(24),
        Ok(ChannelBankWidth::Strips24)
    );
    assert_eq!(
        ChannelBankWidth::from_u16(32),
        Ok(ChannelBankWidth::Strips32)
    );
    assert!(matches!(
        ChannelBankWidth::from_u16(12),
        Err(SoftkeyPageBankError::InvalidBankWidth(12))
    ));
}

#[test]
fn rgb_color_math_and_hex_format() {
    let a = RgbColor::new(100, 120, 140);
    let b = RgbColor::new(105, 118, 142);
    assert_eq!(a.manhattan_distance(b), 9);
    assert_eq!(RgbColor::red().to_hex(), "#EB3030");
    assert_eq!(RgbColor::white().scaled(128).r, 128);
    assert_eq!(RgbColor::off().to_hex(), "#000000");
}

#[test]
fn softkey_page_validation_and_conflict_detection() {
    assert!(matches!(
        SoftkeyPageLayout::new(1, "   ", SoftkeyPageCategory::Transport, 2, 4),
        Err(SoftkeyPageBankError::EmptyPageName)
    ));
    assert!(matches!(
        SoftkeyPageLayout::new(1, "走带", SoftkeyPageCategory::Transport, 0, 4),
        Err(SoftkeyPageBankError::InvalidPageDimensions { rows: 0, cols: 4 })
    ));

    let page_res = SoftkeyPageLayout::new(1, "测试页", SoftkeyPageCategory::Custom, 2, 4);
    assert!(page_res.is_ok());
    let Ok(mut page) = page_res else { return };

    let slot1 = SoftkeySlotBinding::new(
        1,
        SoftkeyZone::TopStrip,
        0,
        0,
        "播放",
        "开始播放",
        SoftkeyAction::TransportPlay,
    );
    assert!(page.add_slot(slot1.clone()).is_ok());
    assert!(matches!(
        page.add_slot(slot1),
        Err(SoftkeyPageBankError::DuplicateSlotId {
            page_id: 1,
            slot_id: 1
        })
    ));

    let pos_conflict = SoftkeySlotBinding::new(
        2,
        SoftkeyZone::TopStrip,
        0,
        0,
        "停止",
        "停止播放",
        SoftkeyAction::TransportStop,
    );
    assert!(matches!(
        page.add_slot(pos_conflict),
        Err(SoftkeyPageBankError::SlotPositionConflict {
            page_id: 1,
            existing_slot_id: 1,
            ..
        })
    ));

    let oob = SoftkeySlotBinding::new(
        3,
        SoftkeyZone::TopStrip,
        2,
        0,
        "越界",
        "越界按钮",
        SoftkeyAction::TransportStop,
    );
    assert!(matches!(
        page.add_slot(oob),
        Err(SoftkeyPageBankError::SlotOutOfBounds {
            page_id: 1,
            row: 2,
            col: 0,
            max_rows: 2,
            max_cols: 4
        })
    ));

    let bad_radio = SoftkeySlotBinding::new(
        4,
        SoftkeyZone::TopStrip,
        1,
        0,
        "单选",
        "缺少组编号",
        SoftkeyAction::SetAutomationMode { mode_code: 1 },
    )
    .with_trigger_mode(SoftkeyTriggerMode::RadioGroup);
    assert!(matches!(
        page.add_slot(bad_radio),
        Err(SoftkeyPageBankError::RadioGroupRequired {
            page_id: 1,
            slot_id: 4
        })
    ));

    let bad_osc = SoftkeySlotBinding::new(
        5,
        SoftkeyZone::TopStrip,
        1,
        1,
        "坏地址",
        "无效 OSC",
        SoftkeyAction::OscAddressTrigger {
            address: "daw/bad path".to_string(),
            arg_value: 1,
        },
    );
    assert!(matches!(
        page.add_slot(bad_osc),
        Err(SoftkeyPageBankError::InvalidOscAddress(_))
    ));

    let bad_eucon = SoftkeySlotBinding::new(
        6,
        SoftkeyZone::TopStrip,
        1,
        2,
        "零命令",
        "无效 EuCon",
        SoftkeyAction::EuConCommand { command_id: 0 },
    );
    assert!(matches!(
        page.add_slot(bad_eucon),
        Err(SoftkeyPageBankError::InvalidEuConCommand(_))
    ));

    assert!(page.lock_slot(1).is_ok());
    assert!(matches!(
        page.remove_slot(1),
        Err(SoftkeyPageBankError::SlotLocked {
            page_id: 1,
            slot_id: 1
        })
    ));
    page.unlock_slot(1);
    assert!(page.remove_slot(1).is_ok());
}

#[test]
fn softkey_page_navigation_inheritance_and_history() {
    let set_res = build_standard_eucon_page_set(HardwareSurfaceModel::AvidS3);
    assert!(set_res.is_ok());
    let Ok(mut set) = set_res else { return };

    assert_eq!(set.active_page_id, Some(1));
    assert_eq!(set.next_page(), Ok(2));
    assert_eq!(set.next_page(), Ok(3));
    assert_eq!(set.next_page(), Ok(1));
    assert_eq!(set.prev_page(), Ok(3));
    assert_eq!(set.go_back(), Ok(1));
    assert_eq!(set.jump_to_category(SoftkeyPageCategory::Automation), Ok(3));

    let effective_res = set.resolve_effective_slots(2);
    assert!(effective_res.is_ok());
    let Ok(effective) = effective_res else { return };
    assert!(effective.contains_key(&1));
    assert!(effective.contains_key(&21));

    set.page_locked = true;
    assert!(matches!(
        set.jump_to_page(1),
        Err(SoftkeyPageBankError::PageLocked(3))
    ));
    set.page_locked = false;
    assert_eq!(set.jump_to_page(1), Ok(1));
}

#[test]
fn softkey_radio_group_and_long_press_behavior() {
    let set_res = build_standard_eucon_page_set(HardwareSurfaceModel::AvidS3);
    assert!(set_res.is_ok());
    let Ok(mut set) = set_res else { return };
    assert_eq!(set.jump_to_page(3), Ok(3));

    let p1 = set.handle_press(31, 100);
    assert!(matches!(p1, Ok(Some(ref ev)) if ev.new_active_state));
    let p2 = set.handle_press(32, 200);
    assert!(matches!(p2, Ok(Some(ref ev)) if ev.new_active_state));
    if let Some(page) = set.active_page() {
        assert_eq!(page.slots.get(&31).map(|s| s.active_state), Some(false));
        assert_eq!(page.slots.get(&32).map(|s| s.active_state), Some(true));
    }

    let page_res = SoftkeyPageLayout::new(9, "双态页", SoftkeyPageCategory::Macros, 1, 2);
    assert!(page_res.is_ok());
    let Ok(mut dual_page) = page_res else { return };
    let slot = SoftkeySlotBinding::new(
        90,
        SoftkeyZone::MasterSection,
        0,
        0,
        "双态",
        "短按或长按",
        SoftkeyAction::InvokeMacro { macro_id: 10 },
    )
    .with_secondary_action(500, SoftkeyAction::InvokeMacro { macro_id: 20 });
    assert!(dual_page.add_slot(slot).is_ok());
    assert!(set.add_page(dual_page).is_ok());
    assert_eq!(set.jump_to_page(9), Ok(9));

    assert!(matches!(set.handle_press(90, 1000), Ok(None)));
    let short_ev = set.handle_release(90, 1300);
    assert!(matches!(
        short_ev,
        Ok(Some(SoftkeyDispatchEvent {
            action: SoftkeyAction::InvokeMacro { macro_id: 10 },
            is_long_press: false,
            ..
        }))
    ));

    assert!(matches!(set.handle_press(90, 2000), Ok(None)));
    let long_ev = set.handle_release(90, 2700);
    assert!(matches!(
        long_ev,
        Ok(Some(SoftkeyDispatchEvent {
            action: SoftkeyAction::InvokeMacro { macro_id: 20 },
            is_long_press: true,
            ..
        }))
    ));
}

#[test]
fn bank_paging_8_and_16_with_locked_strips() {
    let channels = sample_channels(24);
    let mut bank8 = BankWindowState::new(ChannelBankWidth::Strips8);
    assert_eq!(bank8.page_count(&channels), 3);

    assert!(
        bank8
            .lock_strip(&channels, 0, 24, StripLockMode::PinnedLeft, 10)
            .is_ok()
    );
    assert!(
        bank8
            .lock_strip(&channels, 7, 23, StripLockMode::PinnedRight, 10)
            .is_ok()
    );
    assert_eq!(bank8.unlocked_slot_count(), 6);
    assert_eq!(bank8.page_count(&channels), 4);

    assert!(matches!(
        bank8.lock_strip(&channels, 0, 1, StripLockMode::PinnedLeft, 11),
        Err(SoftkeyPageBankError::LockedStripConflict {
            strip_index: 0,
            existing_channel_id: 24
        })
    ));

    let strips_p0 = bank8.resolve_strips(&channels);
    assert_eq!(strips_p0.len(), 8);
    assert_eq!(strips_p0[0].channel_id, Some(24));
    assert!(strips_p0[0].is_locked);
    assert_eq!(strips_p0[1].channel_id, Some(1));
    assert_eq!(strips_p0[6].channel_id, Some(6));
    assert_eq!(strips_p0[7].channel_id, Some(23));
    assert!(strips_p0[7].is_locked);

    assert_eq!(
        bank8.navigate(&channels, BankNavigationMode::FullBankRight),
        Ok(6)
    );
    let strips_p1 = bank8.resolve_strips(&channels);
    assert_eq!(strips_p1[0].channel_id, Some(24));
    assert_eq!(strips_p1[1].channel_id, Some(7));
    assert_eq!(strips_p1[6].channel_id, Some(12));
    assert_eq!(strips_p1[7].channel_id, Some(23));

    assert_eq!(
        bank8.navigate(&channels, BankNavigationMode::FollowChannel(19)),
        Ok(13)
    );
    let strips_follow = bank8.resolve_strips(&channels);
    assert!(strips_follow.iter().any(|s| s.channel_id == Some(19)));

    bank8.set_bank_width(ChannelBankWidth::Strips16);
    assert_eq!(bank8.unlocked_slot_count(), 14);
    bank8.clamp_offset(&channels);
    let strips_16 = bank8.resolve_strips(&channels);
    assert_eq!(strips_16.len(), 16);
    assert_eq!(strips_16[0].channel_id, Some(24));
    assert_eq!(strips_16[7].channel_id, Some(23));
}

#[test]
fn bank_navigation_errors_when_all_strips_locked_or_hidden() {
    let channels = sample_channels(10);
    let mut bank = BankWindowState::new(ChannelBankWidth::Strips8);
    for i in 0..8u16 {
        assert!(
            bank.lock_strip(
                &channels,
                i,
                (i + 1) as u64,
                StripLockMode::AnchoredAbsolute,
                1
            )
            .is_ok()
        );
    }
    assert!(matches!(
        bank.navigate(&channels, BankNavigationMode::FullBankRight),
        Err(SoftkeyPageBankError::TooManyLockedStrips {
            locked: 8,
            bank_width: 8
        })
    ));

    let mut bank2 = BankWindowState::new(ChannelBankWidth::Strips8);
    bank2.hidden_channel_ids.insert(3);
    assert!(matches!(
        bank2.lock_strip(&channels, 0, 3, StripLockMode::PinnedLeft, 1),
        Err(SoftkeyPageBankError::ChannelHidden(3))
    ));
}

#[test]
fn oled_truncation_handles_ascii_and_cjk_boundaries() {
    assert_eq!(truncate_oled_text("主唱人声轨道", 8), "主唱人声");
    assert_eq!(truncate_oled_text("VocalsLead", 6), "Vocals");
    assert_eq!(truncate_oled_text("A主唱", 4), "A主");
    assert_eq!(truncate_oled_text("任意", 0), "");
}

#[test]
fn feedback_diff_engine_suppresses_coalesces_and_throttles() {
    let policy = FeedbackThrottlePolicy {
        led_min_interval_ms: 50,
        oled_min_interval_ms: 100,
        max_burst_packets: 2,
        color_delta_threshold: 10,
        coalesce_same_target: true,
    };
    let eng_res = SurfaceFeedbackDiffEngine::new(7, ConsoleProtocol::OscUdp, 8, policy);
    assert!(eng_res.is_ok());
    let Ok(mut engine) = eng_res else { return };

    let target_led = FeedbackTarget::StripLed { strip_index: 0 };
    engine.stage_led(
        target_led,
        LedFeedbackState {
            color: RgbColor::new(100, 100, 100),
            mode: LedColorMode::Solid,
            brightness: 200,
            dirty_revision: 1,
        },
    );
    let p1 = engine.flush(1000);
    assert_eq!(p1.len(), 1);
    assert_eq!(p1[0].osc_address, "/daw/surface/7/strip/0/led");
    assert_eq!(p1[0].eucon_command, "EUCON:7:STR:0:LED");

    engine.stage_led(
        target_led,
        LedFeedbackState {
            color: RgbColor::new(102, 102, 102),
            mode: LedColorMode::Solid,
            brightness: 200,
            dirty_revision: 2,
        },
    );
    assert_eq!(engine.metrics.suppressed_unchanged, 1);
    assert_eq!(engine.pending_count(), 0);

    engine.stage_led(
        target_led,
        LedFeedbackState {
            color: RgbColor::new(200, 100, 100),
            mode: LedColorMode::Solid,
            brightness: 200,
            dirty_revision: 3,
        },
    );
    engine.stage_led(
        target_led,
        LedFeedbackState {
            color: RgbColor::new(220, 40, 40),
            mode: LedColorMode::Pulse,
            brightness: 255,
            dirty_revision: 4,
        },
    );
    assert_eq!(engine.metrics.coalesced_updates, 1);

    let throttled = engine.flush(1020);
    assert!(throttled.is_empty());
    assert!(engine.metrics.throttled_deferred >= 1);

    let emitted = engine.flush(1060);
    assert_eq!(emitted.len(), 1);
    assert_eq!(emitted[0].led.map(|l| l.mode), Some(LedColorMode::Pulse));

    let keyframes = engine.force_full_refresh(1200);
    assert_eq!(keyframes.len(), 1);
    assert!(keyframes[0].is_keyframe);
    assert_eq!(engine.metrics.keyframes_emitted, 1);
}

#[test]
fn multi_console_focus_sync_offline_and_reconnect() {
    let mut coord = MultiConsoleCoordinator::new(5000);
    for ch in sample_channels(20) {
        assert!(coord.add_channel(ch).is_ok());
    }

    let c1_res = ConsoleInstance::new(
        1,
        "主控台 S3",
        ConsoleProtocol::EuCon,
        HardwareSurfaceModel::AvidS3,
        1,
        FocusSyncScope::BidirectionalLocked,
        FeedbackThrottlePolicy::default(),
        100,
    );
    let c2_res = ConsoleInstance::new(
        2,
        "副控台 OSC8",
        ConsoleProtocol::OscUdp,
        HardwareSurfaceModel::OscTablet8,
        1,
        FocusSyncScope::BankFollowsSelectedTrack,
        FeedbackThrottlePolicy::default(),
        100,
    );
    let c3_res = ConsoleInstance::new(
        3,
        "独立控台 S1",
        ConsoleProtocol::EuCon,
        HardwareSurfaceModel::AvidS1,
        1,
        FocusSyncScope::Independent,
        FeedbackThrottlePolicy::default(),
        100,
    );
    assert!(c1_res.is_ok() && c2_res.is_ok() && c3_res.is_ok());
    let (Ok(c1), Ok(c2), Ok(c3)) = (c1_res, c2_res, c3_res) else {
        return;
    };
    assert!(coord.register_console(c1).is_ok());
    assert!(coord.register_console(c2).is_ok());
    assert!(coord.register_console(c3).is_ok());

    let evs = coord.select_channel_from_console(1, 18, 200);
    assert!(evs.is_ok());
    assert_eq!(
        coord.consoles.get(&1).and_then(|c| c.focused_channel_id),
        Some(18)
    );
    assert_eq!(
        coord.consoles.get(&2).and_then(|c| c.focused_channel_id),
        Some(18)
    );
    assert_eq!(
        coord.consoles.get(&3).and_then(|c| c.focused_channel_id),
        None
    );
    assert_eq!(
        coord.consoles.get(&2).map(|c| c.bank_state.bank_offset),
        Some(10)
    );
    assert!(coord.detect_focus_drift().is_empty());

    assert!(coord.heartbeat(1, 6000).is_ok());
    assert!(coord.heartbeat(3, 6000).is_ok());
    let stale = coord.mark_stale_consoles(6000);
    assert_eq!(stale.len(), 1);
    assert_eq!(stale[0].target_console_id, 2);
    assert!(matches!(
        coord.select_channel_from_console(2, 5, 6100),
        Err(SoftkeyPageBankError::ConsoleOffline(2))
    ));

    let flushed = coord.flush_console_feedback(1, 6200);
    assert!(flushed.is_ok());
    let reconn = coord.reconnect_console(2, 6500);
    assert!(reconn.is_ok());
    let snap = coord.diagnostic_snapshot();
    assert_eq!(snap.total_consoles, 3);
    assert_eq!(snap.connected_consoles, 3);
    assert!(snap.total_emitted_packets > 0);
}
