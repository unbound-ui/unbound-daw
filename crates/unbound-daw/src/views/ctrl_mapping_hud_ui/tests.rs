use unbound_ui::math::Vec2;

use crate::views::ctrl_mapping_hud_ui::copy::{CtrlMappingHudError, UI_COPY_CATALOG};
use crate::views::ctrl_mapping_hud_ui::render::{
    build_ctrl_mapping_hud_commands_with_stats, handle_pointer_event,
};
use crate::views::ctrl_mapping_hud_ui::state::{
    AutomationMode, CTRL_MAPPING_HUD_MAX_PRIMITIVES, CtrlMappingHudAction, CtrlMappingHudLayout,
    CtrlMappingHudState, CurveShapeKind, FeedbackStatus, LearnPhase, PointerPhase, TakeoverMode,
    apply_hud_action, detect_mapping_conflicts, evaluate_curve, evaluate_macro_range,
    sanitize_norm,
};
use crate::views::studio_theme::ssot::DawThemeId;

#[test]
fn ui_copy_catalog_is_non_empty_and_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
    assert!(
        CtrlMappingHudError::InvalidChannel
            .message_zh()
            .contains("通道")
    );
    assert!(
        CtrlMappingHudError::InvalidMacroSlot
            .message_zh()
            .contains("宏控")
    );
    assert!(
        CtrlMappingHudError::EmptyBinding
            .message_zh()
            .contains("绑定")
    );
    assert!(
        CtrlMappingHudError::BankBoundary
            .message_zh()
            .contains("边界")
    );
}

#[test]
fn all_four_themes_render_within_primitive_budget() {
    let state = CtrlMappingHudState::default();
    let viewport = Vec2::new(1120.0, 560.0);
    for theme_id in DawThemeId::ALL {
        let (cmds, stats) = build_ctrl_mapping_hud_commands_with_stats(&state, viewport, theme_id);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_primitives);
        assert!(stats.total_primitives <= CTRL_MAPPING_HUD_MAX_PRIMITIVES);
        assert!(stats.header_primitives > 0);
        assert!(stats.mode_bar_primitives > 0);
        assert!(stats.telemetry_primitives > 0);
        assert!(stats.channel_table_primitives > 0);
        assert!(stats.macro_panel_primitives > 0);
        assert!(stats.footer_primitives > 0);
    }
}

#[test]
fn automation_mode_and_touch_actions_update_state() {
    let mut state = CtrlMappingHudState::default();
    assert_eq!(state.automation_mode, AutomationMode::Touch);

    let changed = apply_hud_action(
        &mut state,
        CtrlMappingHudAction::SetAutomationMode(AutomationMode::Latch),
    );
    assert_eq!(changed, Ok(true));
    assert_eq!(state.automation_mode, AutomationMode::Latch);

    let same = apply_hud_action(
        &mut state,
        CtrlMappingHudAction::SetAutomationMode(AutomationMode::Latch),
    );
    assert_eq!(same, Ok(false));

    let touch_on = apply_hud_action(
        &mut state,
        CtrlMappingHudAction::SetChannelTouch {
            channel_index: 1,
            touched: true,
        },
    );
    assert_eq!(touch_on, Ok(true));
    assert_eq!(
        state.channels[1].feedback_status,
        FeedbackStatus::TouchSuppressed
    );

    let value_update = apply_hud_action(
        &mut state,
        CtrlMappingHudAction::SetChannelValue {
            channel_index: 1,
            value_norm: 0.88,
        },
    );
    assert_eq!(value_update, Ok(true));
    assert!((state.channels[1].value_norm - 0.88).abs() < 1.0e-6);
    assert_eq!(state.telemetry.inbound_events, 1);

    let mode_update = apply_hud_action(
        &mut state,
        CtrlMappingHudAction::SetTakeoverMode {
            channel_index: 2,
            mode: TakeoverMode::ValueScaling,
        },
    );
    assert_eq!(mode_update, Ok(true));
    assert_eq!(state.channels[2].takeover, TakeoverMode::ValueScaling);
}

#[test]
fn macro_reverse_range_and_invert_work() {
    let mut state = CtrlMappingHudState::default();
    let slot = &state.macros[2];
    let mapped_initial = evaluate_macro_range(slot);
    assert!(mapped_initial < 0.85 && mapped_initial > 0.15);

    let inverted = apply_hud_action(&mut state, CtrlMappingHudAction::InvertMacroRange(2));
    assert_eq!(inverted, Ok(true));
    assert!(state.macros[2].range_start < state.macros[2].range_end);

    let set_val = apply_hud_action(
        &mut state,
        CtrlMappingHudAction::SetMacroValue {
            slot_index: 2,
            value_norm: 1.0,
        },
    );
    assert_eq!(set_val, Ok(true));
    assert!((evaluate_macro_range(&state.macros[2]) - 0.85).abs() < 1.0e-5);
}

#[test]
fn curve_evaluation_handles_non_finite_and_subnormal() {
    assert_eq!(sanitize_norm(f32::NAN), 0.0);
    assert_eq!(sanitize_norm(f32::INFINITY), 0.0);
    assert_eq!(sanitize_norm(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_norm(1.0e-30), 0.0);
    assert_eq!(sanitize_norm(1.5), 1.0);

    for kind in CurveShapeKind::ALL {
        let lo = evaluate_curve(kind, f32::NAN);
        let mid = evaluate_curve(kind, 0.5);
        let hi = evaluate_curve(kind, 2.0);
        assert!(lo.is_finite() && (0.0..=1.0).contains(&lo));
        assert!(mid.is_finite() && (0.0..=1.0).contains(&mid));
        assert!(hi.is_finite() && (0.0..=1.0).contains(&hi));
    }
}

#[test]
fn deterministic_conflict_detection_flags_duplicate_sources() {
    let mut state = CtrlMappingHudState::default();
    assert_eq!(state.conflict_pair_count(), 0);

    state.channels[3].midi_channel = state.channels[0].midi_channel;
    state.channels[3].address = state.channels[0].address.clone();
    state.refresh_conflict_flags();

    let conflicts = detect_mapping_conflicts(&state.channels);
    assert_eq!(conflicts.len(), 1);
    assert!(state.channels[0].has_conflict);
    assert!(state.channels[3].has_conflict);
}

#[test]
fn learn_phase_and_bank_boundaries_validate_errors() {
    let mut state = CtrlMappingHudState::default();
    assert_eq!(
        apply_hud_action(&mut state, CtrlMappingHudAction::ConfirmLearn),
        Err(CtrlMappingHudError::EmptyBinding)
    );
    assert_eq!(
        apply_hud_action(&mut state, CtrlMappingHudAction::BankPrev),
        Err(CtrlMappingHudError::BankBoundary)
    );
    assert_eq!(
        apply_hud_action(&mut state, CtrlMappingHudAction::BankNext),
        Err(CtrlMappingHudError::BankBoundary)
    );
    assert_eq!(
        apply_hud_action(&mut state, CtrlMappingHudAction::ToggleLearn),
        Ok(true)
    );
    assert_eq!(state.learn_phase, LearnPhase::Listening);
    assert_eq!(
        apply_hud_action(&mut state, CtrlMappingHudAction::CancelLearn),
        Ok(true)
    );
    assert_eq!(state.learn_phase, LearnPhase::Idle);
}

#[test]
fn pointer_hit_testing_dispatches_mode_and_selection_actions() {
    let viewport = Vec2::new(1120.0, 560.0);
    let layout = CtrlMappingHudLayout::compute(viewport);
    let touch_btn = layout.mode_btn_rects[2];
    let hit_mode = handle_pointer_event(
        viewport,
        Vec2::new(touch_btn.origin.x + 8.0, touch_btn.origin.y + 8.0),
        PointerPhase::Down,
        0,
    );
    assert_eq!(
        hit_mode,
        Some(CtrlMappingHudAction::SetAutomationMode(
            AutomationMode::Touch
        ))
    );

    let row2 = layout.channel_row_rects[2];
    let hit_row = handle_pointer_event(
        viewport,
        Vec2::new(row2.origin.x + 12.0, row2.origin.y + 6.0),
        PointerPhase::Down,
        0,
    );
    assert_eq!(hit_row, Some(CtrlMappingHudAction::SelectChannel(2)));

    let miss_up = handle_pointer_event(
        viewport,
        Vec2::new(row2.origin.x + 12.0, row2.origin.y + 6.0),
        PointerPhase::Up,
        0,
    );
    assert!(miss_up.is_none());
}
