use std::collections::BTreeSet;

use super::{
    EuconBankSwitchMode, EuconDispatchOutcome, EuconFocusContext, EuconLedPattern, EuconLedState,
    EuconMacroSpec, EuconMacroStep, EuconMacroStepKind, EuconModifierState, EuconPageSwitchMode,
    EuconSoftkeyAction, EuconSoftkeyBank, EuconSoftkeyBinding, EuconSoftkeyDispatcher,
    EuconSoftkeyLedColor, EuconSoftkeyPage, EuconSoftkeySpecError, EuconSurfaceProfile,
};

fn led(
    color: EuconSoftkeyLedColor,
    brightness: u8,
) -> Result<EuconLedState, EuconSoftkeySpecError> {
    EuconLedState::solid(color, brightness)
}

fn build_sample_dispatcher() -> Result<EuconSoftkeyDispatcher, EuconSoftkeySpecError> {
    let mut dispatcher = EuconSoftkeyDispatcher::new("s3-main", EuconSurfaceProfile::AvidS3)?;

    let mut bank_mix = EuconSoftkeyBank::new("bank_mix", "混音页库")?;
    let mut page_main =
        EuconSoftkeyPage::new("page_main", "主混音", 8, Some(EuconFocusContext::Mixer))?;

    page_main.insert_binding(EuconSoftkeyBinding {
        slot_index: 0,
        key_id: "key_mute".to_string(),
        label: "静音切换".to_string(),
        short_label: "MUTE".to_string(),
        allowed_contexts: BTreeSet::from([EuconFocusContext::Track, EuconFocusContext::Mixer]),
        action: EuconSoftkeyAction::Command {
            command_id: "track.mute".to_string(),
            toggle: true,
        },
        shift_action: Some(EuconSoftkeyAction::Command {
            command_id: "track.mute_all".to_string(),
            toggle: false,
        }),
        idle_led: led(EuconSoftkeyLedColor::Amber, 40)?,
        active_led: led(EuconSoftkeyLedColor::Red, 100)?,
        disabled_led: EuconLedState::off(),
        enabled: true,
        locked: false,
    })?;

    page_main.insert_binding(EuconSoftkeyBinding {
        slot_index: 1,
        key_id: "key_macro_stem".to_string(),
        label: "分轨导出宏".to_string(),
        short_label: "STEM".to_string(),
        allowed_contexts: BTreeSet::from([EuconFocusContext::Mixer]),
        action: EuconSoftkeyAction::Macro {
            macro_id: "macro_export_stem".to_string(),
        },
        shift_action: None,
        idle_led: led(EuconSoftkeyLedColor::Cyan, 60)?,
        active_led: led(EuconSoftkeyLedColor::Green, 100)?,
        disabled_led: EuconLedState::off(),
        enabled: true,
        locked: false,
    })?;

    page_main.insert_binding(EuconSoftkeyBinding {
        slot_index: 2,
        key_id: "key_to_fx".to_string(),
        label: "进入插件页".to_string(),
        short_label: "FX".to_string(),
        allowed_contexts: BTreeSet::new(),
        action: EuconSoftkeyAction::SwitchPage {
            page_id: "page_fx".to_string(),
        },
        shift_action: None,
        idle_led: led(EuconSoftkeyLedColor::Blue, 50)?,
        active_led: led(EuconSoftkeyLedColor::White, 90)?,
        disabled_led: EuconLedState::off(),
        enabled: true,
        locked: false,
    })?;

    page_main.insert_binding(EuconSoftkeyBinding {
        slot_index: 3,
        key_id: "key_lock_toggle".to_string(),
        label: "锁定切换".to_string(),
        short_label: "LOCK".to_string(),
        allowed_contexts: BTreeSet::new(),
        action: EuconSoftkeyAction::ToggleLock,
        shift_action: None,
        idle_led: led(EuconSoftkeyLedColor::Amber, 30)?,
        active_led: led(EuconSoftkeyLedColor::Red, 90)?,
        disabled_led: EuconLedState::off(),
        enabled: true,
        locked: false,
    })?;

    let mut page_fx =
        EuconSoftkeyPage::new("page_fx", "插件控制", 8, Some(EuconFocusContext::Plugin))?;
    page_fx.insert_binding(EuconSoftkeyBinding {
        slot_index: 0,
        key_id: "key_bypass".to_string(),
        label: "插件旁通".to_string(),
        short_label: "BYP".to_string(),
        allowed_contexts: BTreeSet::from([EuconFocusContext::Plugin]),
        action: EuconSoftkeyAction::Command {
            command_id: "plugin.bypass".to_string(),
            toggle: true,
        },
        shift_action: None,
        idle_led: led(EuconSoftkeyLedColor::Green, 50)?,
        active_led: led(EuconSoftkeyLedColor::Amber, 100)?,
        disabled_led: EuconLedState::off(),
        enabled: true,
        locked: false,
    })?;

    bank_mix.add_page(page_main)?;
    bank_mix.add_page(page_fx)?;

    let mut bank_edit = EuconSoftkeyBank::new("bank_edit", "剪辑页库")?;
    let page_clip = EuconSoftkeyPage::new(
        "page_clip",
        "片段剪辑",
        8,
        Some(EuconFocusContext::ClipEditing),
    )?;
    bank_edit.add_page(page_clip)?;

    dispatcher.register_bank(bank_mix)?;
    dispatcher.register_bank(bank_edit)?;

    dispatcher.register_macro(EuconMacroSpec {
        macro_id: "macro_export_stem".to_string(),
        label: "导出分轨宏".to_string(),
        required_context: Some(EuconFocusContext::Mixer),
        priority: 80,
        timeout_ms: 15_000,
        steps: vec![
            EuconMacroStep {
                kind: EuconMacroStepKind::InvokeCommand {
                    command_id: "session.solo_selected".to_string(),
                },
                optional: false,
            },
            EuconMacroStep {
                kind: EuconMacroStepKind::DelayMs(250),
                optional: false,
            },
            EuconMacroStep {
                kind: EuconMacroStepKind::EmitFeedback {
                    message: "分轨导出已触发".to_string(),
                },
                optional: true,
            },
        ],
    })?;

    dispatcher.bind_context_auto_page(EuconFocusContext::Plugin, "bank_mix", "page_fx")?;
    dispatcher.bind_context_auto_page(EuconFocusContext::ClipEditing, "bank_edit", "page_clip")?;
    dispatcher.validate_all()?;
    Ok(dispatcher)
}

#[test]
fn test_bank_and_page_switching_with_history() -> Result<(), EuconSoftkeySpecError> {
    let mut dispatcher = build_sample_dispatcher()?;
    assert_eq!(
        dispatcher.active_location(),
        ("bank_mix", "page_main", EuconFocusContext::Global)
    );

    let next_page = dispatcher.switch_page(EuconPageSwitchMode::Next, None)?;
    assert_eq!(next_page, "page_fx");
    assert_eq!(dispatcher.history().len(), 1);

    let wrapped_page = dispatcher.switch_page(EuconPageSwitchMode::WrapNext, None)?;
    assert_eq!(wrapped_page, "page_main");

    let (next_bank, first_page) = dispatcher.switch_bank(EuconBankSwitchMode::WrapNext, None)?;
    assert_eq!(next_bank, "bank_edit");
    assert_eq!(first_page, "page_clip");

    let (wrapped_bank, _) = dispatcher.switch_bank(EuconBankSwitchMode::WrapNext, None)?;
    assert_eq!(wrapped_bank, "bank_mix");

    let prev = dispatcher.go_back()?;
    assert_eq!(prev.bank_id, "bank_edit");
    assert_eq!(prev.page_id, "page_clip");
    Ok(())
}

#[test]
fn test_context_auto_page_and_macro_dispatch() -> Result<(), EuconSoftkeySpecError> {
    let mut dispatcher = build_sample_dispatcher()?;
    let switched = dispatcher.set_context(EuconFocusContext::Plugin)?;
    assert_eq!(
        switched,
        Some(("bank_mix".to_string(), "page_fx".to_string()))
    );

    let plugin_outcome = dispatcher.press_softkey(0, EuconModifierState::plain())?;
    assert_eq!(
        plugin_outcome,
        EuconDispatchOutcome::CommandDispatched {
            key_id: "key_bypass".to_string(),
            command_id: "plugin.bypass".to_string(),
            toggled: Some(true),
        }
    );

    dispatcher.set_context(EuconFocusContext::Mixer)?;
    dispatcher.switch_page(EuconPageSwitchMode::First, None)?;
    let macro_outcome = dispatcher.press_softkey(1, EuconModifierState::plain())?;
    match macro_outcome {
        EuconDispatchOutcome::MacroDispatched {
            macro_id,
            steps,
            total_delay_ms,
            priority,
            ..
        } => {
            assert_eq!(macro_id, "macro_export_stem");
            assert_eq!(steps.len(), 3);
            assert_eq!(total_delay_ms, 250);
            assert_eq!(priority, 80);
        }
        other => {
            return Err(EuconSoftkeySpecError::InvalidPageJumpTarget {
                target: format!("{:?}", other),
            });
        }
    }
    assert_eq!(dispatcher.audit_log().len(), 2);
    Ok(())
}

#[test]
fn test_shift_modifier_and_led_feedback() -> Result<(), EuconSoftkeySpecError> {
    let mut dispatcher = build_sample_dispatcher()?;
    dispatcher.set_context(EuconFocusContext::Mixer)?;

    let before = dispatcher.render_led_frame(EuconModifierState::plain())?;
    let slot0_before = before
        .slots
        .get(&0)
        .ok_or(EuconSoftkeySpecError::SlotOutOfRange {
            slot_index: 0,
            page_slots: 8,
        })?;
    assert_eq!(slot0_before.led.color, EuconSoftkeyLedColor::Amber);
    assert!(!slot0_before.toggled);

    let outcome = dispatcher.press_softkey(0, EuconModifierState::plain())?;
    assert_eq!(
        outcome,
        EuconDispatchOutcome::CommandDispatched {
            key_id: "key_mute".to_string(),
            command_id: "track.mute".to_string(),
            toggled: Some(true),
        }
    );

    let after = dispatcher.render_led_frame(EuconModifierState::plain())?;
    let slot0_after = after
        .slots
        .get(&0)
        .ok_or(EuconSoftkeySpecError::SlotOutOfRange {
            slot_index: 0,
            page_slots: 8,
        })?;
    assert_eq!(slot0_after.led.color, EuconSoftkeyLedColor::Red);
    assert!(slot0_after.toggled);

    let shift_outcome = dispatcher.press_softkey(0, EuconModifierState::with_shift())?;
    assert_eq!(
        shift_outcome,
        EuconDispatchOutcome::CommandDispatched {
            key_id: "key_mute".to_string(),
            command_id: "track.mute_all".to_string(),
            toggled: None,
        }
    );

    let override_state = EuconLedState::new(
        EuconSoftkeyLedColor::Magenta,
        EuconLedPattern::FastBlink,
        95,
    )?;
    dispatcher.set_led_override("bank_mix", "page_main", 0, override_state)?;
    let frame_override = dispatcher.render_led_frame(EuconModifierState::plain())?;
    let slot0_override =
        frame_override
            .slots
            .get(&0)
            .ok_or(EuconSoftkeySpecError::SlotOutOfRange {
                slot_index: 0,
                page_slots: 8,
            })?;
    assert_eq!(slot0_override.led, override_state);
    assert!(dispatcher.clear_led_override("bank_mix", "page_main", 0));
    Ok(())
}

#[test]
fn test_lock_offline_and_context_guards() -> Result<(), EuconSoftkeySpecError> {
    let mut dispatcher = build_sample_dispatcher()?;
    dispatcher.set_context(EuconFocusContext::Global)?;
    let err = dispatcher.press_softkey(1, EuconModifierState::plain());
    assert!(matches!(
        err,
        Err(EuconSoftkeySpecError::ContextMismatch { .. })
    ));

    let locked = dispatcher.press_softkey(3, EuconModifierState::plain())?;
    assert_eq!(
        locked,
        EuconDispatchOutcome::LockToggled {
            key_id: "key_lock_toggle".to_string(),
            locked: true,
        }
    );
    let unlocked = dispatcher.press_softkey(3, EuconModifierState::plain())?;
    assert_eq!(
        unlocked,
        EuconDispatchOutcome::LockToggled {
            key_id: "key_lock_toggle".to_string(),
            locked: false,
        }
    );

    dispatcher.set_online(false);
    let offline_err = dispatcher.press_softkey(0, EuconModifierState::plain());
    assert!(matches!(
        offline_err,
        Err(EuconSoftkeySpecError::SurfaceOffline(_))
    ));
    let offline_frame = dispatcher.render_led_frame(EuconModifierState::plain())?;
    let slot0_offline =
        offline_frame
            .slots
            .get(&0)
            .ok_or(EuconSoftkeySpecError::SlotOutOfRange {
                slot_index: 0,
                page_slots: 8,
            })?;
    assert!(!slot0_offline.available);
    assert_eq!(slot0_offline.led.color, EuconSoftkeyLedColor::Off);
    Ok(())
}

#[test]
fn test_validation_rejects_invalid_specs() -> Result<(), EuconSoftkeySpecError> {
    assert!(matches!(
        EuconLedState::solid(EuconSoftkeyLedColor::Green, 120),
        Err(EuconSoftkeySpecError::InvalidLedBrightness(120))
    ));
    assert!(matches!(
        EuconSoftkeyPage::new("bad page", "非法页", 8, None),
        Err(EuconSoftkeySpecError::InvalidId(_))
    ));
    assert!(matches!(
        EuconSoftkeyPage::new("p1", "超槽位页", 30, None),
        Err(EuconSoftkeySpecError::InvalidSurfaceSlots(30))
    ));

    let mut dispatcher = EuconSoftkeyDispatcher::new("s6-main", EuconSurfaceProfile::AvidS6)?;
    assert!(matches!(
        dispatcher.validate_all(),
        Err(EuconSoftkeySpecError::EmptyBankSet)
    ));
    assert!(matches!(
        dispatcher.go_back(),
        Err(EuconSoftkeySpecError::EmptyNavigationHistory)
    ));
    let empty_macro = EuconMacroSpec {
        macro_id: "m_empty".to_string(),
        label: "空宏".to_string(),
        required_context: None,
        priority: 10,
        timeout_ms: 1000,
        steps: Vec::new(),
    };
    assert!(matches!(
        dispatcher.register_macro(empty_macro),
        Err(EuconSoftkeySpecError::EmptyMacroSteps(_))
    ));
    Ok(())
}
