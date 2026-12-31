use unbound_ui::widgets::Draw2dCommand;

use crate::views::plugin_sandbox_host_ui::copy::{UI_COPY_CATALOG, copy_text};
use crate::views::plugin_sandbox_host_ui::render::{
    SandboxHostThemeColors, build_sandbox_host_commands_with_stats,
    build_sandbox_host_layout_metrics, hit_test_sandbox_host,
};
use crate::views::plugin_sandbox_host_ui::state::{
    HostSlotStatusBadge, PluginSandboxHostAction, PluginSandboxHostUiState,
    SANDBOX_HOST_PRIMITIVE_BUDGET, SandboxHostLayout, apply_sandbox_host_action,
    sample_sixteen_slot_state, visible_slots,
};
use crate::views::studio_theme::ssot::DawThemeId;

fn check_transparent_borders_use_token_none(cmds: &[Draw2dCommand]) -> bool {
    let mut found_token_none = false;
    for cmd in cmds {
        if let Draw2dCommand::RoundedRect {
            stroke,
            stroke_width,
            ..
        } = cmd
            && *stroke_width == 0.0
        {
            if format!("{stroke:?}") != "Token(Token(0))" && !format!("{stroke:?}").contains("NONE")
            {
                return false;
            }
            found_token_none = true;
        }
    }
    found_token_none
}

fn check_module_sources_zero_literal_rgba() -> bool {
    let forbidden = ["Draw2dColor", "::", "Rgba"].concat();
    let sources = [
        include_str!("mod.rs"),
        include_str!("copy.rs"),
        include_str!("state.rs"),
        include_str!("render.rs"),
        include_str!("tests.rs"),
    ];
    sources.iter().all(|src| !src.contains(&forbidden))
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

#[test]
fn test_all_four_themes_render_within_budget_and_zero_rgba() {
    assert!(check_module_sources_zero_literal_rgba());
    let state = sample_sixteen_slot_state();
    for theme in DawThemeId::ALL {
        let (cmds, stats) = build_sandbox_host_commands_with_stats(&state, theme, 1280.0, 800.0);
        assert!(stats.total_primitives > 0);
        assert_eq!(cmds.len(), stats.total_primitives);
        assert!(stats.total_primitives <= SANDBOX_HOST_PRIMITIVE_BUDGET);
        assert!(check_transparent_borders_use_token_none(&cmds));
    }
}

#[test]
fn test_ui_copy_catalog_non_empty_and_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let banned_english = [
        "TODO", "TBD", "Plugin", "Bypass", "Fault", "Latency", "Filter",
    ];
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.is_empty());
        assert!(contains_cjk(value));
        assert!(!value.chars().any(|c| c.is_ascii_alphabetic()));
        for banned in banned_english {
            assert!(!value.contains(banned));
        }
    }
    assert!(!copy_text("title").is_empty());
}

#[test]
fn test_sixteen_slots_and_fault_filter_metrics_within_budget() {
    let mut state = sample_sixteen_slot_state();
    let full_count = build_sandbox_host_layout_metrics(&state, 1280.0, 800.0);
    assert!(full_count <= SANDBOX_HOST_PRIMITIVE_BUDGET);
    assert!(full_count > 100);

    state.filter_faults_only = true;
    let filtered = visible_slots(&state);
    assert_eq!(filtered.len(), 3);
    let filtered_count = build_sandbox_host_layout_metrics(&state, 1280.0, 800.0);
    assert!(filtered_count <= SANDBOX_HOST_PRIMITIVE_BUDGET);
    assert!(filtered_count < full_count);
}

#[test]
fn test_select_slot_action_updates_selection() {
    let mut state = sample_sixteen_slot_state();
    assert_eq!(state.selected_slot, Some(0));
    let changed = apply_sandbox_host_action(
        &mut state,
        PluginSandboxHostAction::SelectSlot { slot_index: 5 },
    );
    assert!(changed);
    assert_eq!(state.selected_slot, Some(5));

    let unchanged = apply_sandbox_host_action(
        &mut state,
        PluginSandboxHostAction::SelectSlot { slot_index: 5 },
    );
    assert!(!unchanged);

    let missing = apply_sandbox_host_action(
        &mut state,
        PluginSandboxHostAction::SelectSlot { slot_index: 999 },
    );
    assert!(!missing);
}

#[test]
fn test_toggle_safe_bypass_action() {
    let mut state = sample_sixteen_slot_state();
    let changed_on = apply_sandbox_host_action(
        &mut state,
        PluginSandboxHostAction::ToggleSafeBypass { slot_index: 0 },
    );
    assert!(changed_on);
    assert_eq!(state.slots[0].status, HostSlotStatusBadge::SafeBypass);

    let changed_off = apply_sandbox_host_action(
        &mut state,
        PluginSandboxHostAction::ToggleSafeBypass { slot_index: 0 },
    );
    assert!(changed_off);
    assert_eq!(state.slots[0].status, HostSlotStatusBadge::Active);

    let faulted_rejected = apply_sandbox_host_action(
        &mut state,
        PluginSandboxHostAction::ToggleSafeBypass { slot_index: 6 },
    );
    assert!(!faulted_rejected);
    assert_eq!(state.slots[6].status, HostSlotStatusBadge::FaultIsolated);
}

#[test]
fn test_recover_fault_action() {
    let mut state = sample_sixteen_slot_state();
    assert_eq!(state.slots[6].status, HostSlotStatusBadge::FaultIsolated);
    assert_eq!(state.slots[6].fault_count, 3);

    let recovered = apply_sandbox_host_action(
        &mut state,
        PluginSandboxHostAction::RecoverFault { slot_index: 6 },
    );
    assert!(recovered);
    assert_eq!(state.slots[6].status, HostSlotStatusBadge::Active);
    assert_eq!(state.slots[6].fault_count, 0);

    let active_noop = apply_sandbox_host_action(
        &mut state,
        PluginSandboxHostAction::RecoverFault { slot_index: 6 },
    );
    assert!(!active_noop);

    let incompatible_noop = apply_sandbox_host_action(
        &mut state,
        PluginSandboxHostAction::RecoverFault { slot_index: 15 },
    );
    assert!(!incompatible_noop);
}

#[test]
fn test_toggle_fault_filter_action() {
    let mut state = sample_sixteen_slot_state();
    assert!(!state.filter_faults_only);
    assert_eq!(visible_slots(&state).len(), 16);

    assert!(apply_sandbox_host_action(
        &mut state,
        PluginSandboxHostAction::ToggleFaultFilter
    ));
    assert!(state.filter_faults_only);
    assert_eq!(visible_slots(&state).len(), 3);

    assert!(apply_sandbox_host_action(
        &mut state,
        PluginSandboxHostAction::ToggleFaultFilter
    ));
    assert!(!state.filter_faults_only);
    assert_eq!(visible_slots(&state).len(), 16);
}

#[test]
fn test_hit_test_filter_and_card_buttons() {
    let state = sample_sixteen_slot_state();
    let layout = SandboxHostLayout::compute(&state, 1280.0, 800.0);

    let filter_action = hit_test_sandbox_host(
        &state,
        1280.0,
        800.0,
        layout.filter_btn_rect.origin.x + 8.0,
        layout.filter_btn_rect.origin.y + 8.0,
    );
    assert_eq!(
        filter_action,
        Some(PluginSandboxHostAction::ToggleFaultFilter)
    );

    let card = &layout.cards[0];
    let bypass_action = hit_test_sandbox_host(
        &state,
        1280.0,
        800.0,
        card.bypass_btn_rect.origin.x + 4.0,
        card.bypass_btn_rect.origin.y + 4.0,
    );
    assert_eq!(
        bypass_action,
        Some(PluginSandboxHostAction::ToggleSafeBypass {
            slot_index: card.slot_index
        })
    );

    let recover_action = hit_test_sandbox_host(
        &state,
        1280.0,
        800.0,
        card.recover_btn_rect.origin.x + 4.0,
        card.recover_btn_rect.origin.y + 4.0,
    );
    assert_eq!(
        recover_action,
        Some(PluginSandboxHostAction::RecoverFault {
            slot_index: card.slot_index
        })
    );

    let select_action = hit_test_sandbox_host(
        &state,
        1280.0,
        800.0,
        card.card_rect.origin.x + 12.0,
        card.card_rect.origin.y + 12.0,
    );
    assert_eq!(
        select_action,
        Some(PluginSandboxHostAction::SelectSlot {
            slot_index: card.slot_index
        })
    );
}

#[test]
fn test_empty_state_renders_cleanly_within_budget() {
    let state = PluginSandboxHostUiState {
        selected_slot: None,
        filter_faults_only: true,
        slots: Vec::new(),
    };
    let (cmds, stats) =
        build_sandbox_host_commands_with_stats(&state, DawThemeId::Light, 960.0, 640.0);
    assert!(stats.total_primitives > 0);
    assert!(stats.total_primitives <= SANDBOX_HOST_PRIMITIVE_BUDGET);
    assert!(check_transparent_borders_use_token_none(&cmds));
}

#[test]
fn test_theme_colors_use_distinct_studio_theme_tokens() {
    let dark = SandboxHostThemeColors::for_theme(DawThemeId::Dark);
    let light = SandboxHostThemeColors::for_theme(DawThemeId::Light);
    let warm = SandboxHostThemeColors::for_theme(DawThemeId::WarmAnalog);
    let hc = SandboxHostThemeColors::for_theme(DawThemeId::HighContrast);
    assert_ne!(dark.canvas_bg, light.canvas_bg);
    assert_ne!(dark.canvas_bg, warm.canvas_bg);
    assert_ne!(dark.border_subtle, hc.border_subtle);
    assert_eq!(dark.theme_id, DawThemeId::Dark);
    assert_eq!(light.theme_id, DawThemeId::Light);
    assert_eq!(warm.theme_id, DawThemeId::WarmAnalog);
    assert_eq!(hc.theme_id, DawThemeId::HighContrast);
}

#[test]
fn test_non_finite_viewport_and_cpu_values_safe() {
    let mut state = sample_sixteen_slot_state();
    state.slots[0].cpu_percent = f32::NAN;
    state.slots[1].cpu_percent = f32::INFINITY;
    let count = build_sandbox_host_layout_metrics(&state, f32::NAN, f32::INFINITY);
    assert!(count > 0);
    assert!(count <= SANDBOX_HOST_PRIMITIVE_BUDGET);
}
