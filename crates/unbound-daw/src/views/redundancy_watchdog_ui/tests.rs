use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::redundancy_watchdog_ui::copy::UI_COPY_CATALOG;
use crate::views::redundancy_watchdog_ui::state::{
    FailoverEventSeverity, FailoverPolicyMode, HeartbeatSampleVm, MAX_HEARTBEAT_HISTORY,
    RedundancyWatchdogAction, RedundancyWatchdogState, WATCHDOG_MAX_FRAME_PRIMITIVES,
    WatchdogNodeHealth, WatchdogNodeRole, apply_watchdog_action, sanitize_non_negative_f32,
};
use crate::views::redundancy_watchdog_ui::theme_bridge::WatchdogColors;
use crate::views::redundancy_watchdog_ui::{
    RedundancyWatchdogView, build_redundancy_watchdog_commands,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[test]
fn all_four_themes_render_within_primitive_budget() {
    let state = RedundancyWatchdogState::default_live_rig();
    let rect = Rect::new(0.0, 0.0, 1280.0, 720.0);

    for theme_id in DawThemeId::ALL {
        let theme = StudioThemeTokens::for_theme(theme_id);
        let mut cmds = Vec::new();
        let stats = RedundancyWatchdogView::render_with_stats(&mut cmds, rect, theme, &state);
        assert!(stats.total_primitives > 0);
        assert!(stats.total_primitives <= WATCHDOG_MAX_FRAME_PRIMITIVES);
        assert_eq!(stats.total_primitives, cmds.len());
    }
}

#[test]
fn all_four_themes_produce_distinct_colors() {
    let palettes: Vec<WatchdogColors> = DawThemeId::ALL
        .iter()
        .copied()
        .map(WatchdogColors::for_theme)
        .collect();

    for i in 0..palettes.len() {
        for j in (i + 1)..palettes.len() {
            assert_ne!(palettes[i].canvas_bg, palettes[j].canvas_bg);
        }
    }
}

#[test]
fn render_full_stress_state_stays_under_950_primitives() {
    let mut state = RedundancyWatchdogState::default_live_rig();
    for i in 0..MAX_HEARTBEAT_HISTORY {
        state.push_heartbeat_sample(HeartbeatSampleVm {
            rtt_ms: 1.0 + (i as f32) * 0.2,
            cpu_pct: 40.0 + (i as f32),
            jitter_ms: 0.3,
            dropped: i % 5 == 0,
        });
    }
    for i in 0..16 {
        state.push_event(
            FailoverEventSeverity::Warning,
            "主机甲",
            "主机乙",
            2.4,
            format!("压测事件 {i}"),
        );
    }

    let cmds =
        build_redundancy_watchdog_commands(&state, Vec2::new(1440.0, 900.0), DawThemeId::Dark);
    assert!(cmds.len() <= WATCHDOG_MAX_FRAME_PRIMITIVES);
    assert!(cmds.len() > 20);
}

#[test]
fn manual_failover_swaps_primary_and_standby_roles() {
    let mut state = RedundancyWatchdogState::default_live_rig();
    assert_eq!(state.nodes[0].role, WatchdogNodeRole::Primary);
    assert_eq!(state.nodes[1].role, WatchdogNodeRole::HotStandby);

    let changed =
        apply_watchdog_action(&mut state, RedundancyWatchdogAction::TriggerManualFailover);
    assert!(changed);
    assert_eq!(state.nodes[0].role, WatchdogNodeRole::HotStandby);
    assert_eq!(state.nodes[1].role, WatchdogNodeRole::Primary);
    assert_eq!(state.switchover_count, 1);
    assert!(!state.failover_events.is_empty());
    assert_eq!(state.unacked_alert_count, 1);
}

#[test]
fn manual_failover_blocked_when_standby_offline() {
    let mut state = RedundancyWatchdogState::default_live_rig();
    let _ = apply_watchdog_action(
        &mut state,
        RedundancyWatchdogAction::SetNodeHealth {
            node_index: 1,
            health: WatchdogNodeHealth::Offline,
        },
    );
    let changed =
        apply_watchdog_action(&mut state, RedundancyWatchdogAction::TriggerManualFailover);
    assert!(!changed);
    assert_eq!(state.nodes[0].role, WatchdogNodeRole::Primary);
    assert_eq!(state.switchover_count, 0);
}

#[test]
fn select_node_clamps_to_valid_bounds() {
    let mut state = RedundancyWatchdogState::default_live_rig();
    let changed = apply_watchdog_action(&mut state, RedundancyWatchdogAction::SelectNode(99));
    assert!(changed);
    assert_eq!(state.selected_node_index, state.nodes.len() - 1);

    let unchanged = apply_watchdog_action(&mut state, RedundancyWatchdogAction::SelectNode(99));
    assert!(!unchanged);
}

#[test]
fn policy_cycle_and_auto_arm_toggle_update_state() {
    let mut state = RedundancyWatchdogState::default_live_rig();
    assert_eq!(state.policy, FailoverPolicyMode::Automatic);
    assert!(apply_watchdog_action(
        &mut state,
        RedundancyWatchdogAction::CyclePolicy
    ));
    assert_eq!(state.policy, FailoverPolicyMode::AssistedConfirm);
    assert!(apply_watchdog_action(
        &mut state,
        RedundancyWatchdogAction::CyclePolicy
    ));
    assert_eq!(state.policy, FailoverPolicyMode::ManualLocked);
    assert!(apply_watchdog_action(
        &mut state,
        RedundancyWatchdogAction::CyclePolicy
    ));
    assert_eq!(state.policy, FailoverPolicyMode::Automatic);

    assert!(state.auto_armed);
    assert!(apply_watchdog_action(
        &mut state,
        RedundancyWatchdogAction::ToggleAutoArm
    ));
    assert!(!state.auto_armed);
}

#[test]
fn heartbeat_sanitization_handles_non_finite_and_caps_history() {
    assert_eq!(sanitize_non_negative_f32(f32::NAN, 100.0), 0.0);
    assert_eq!(sanitize_non_negative_f32(f32::INFINITY, 100.0), 0.0);
    assert_eq!(sanitize_non_negative_f32(-5.0, 100.0), 0.0);
    assert_eq!(sanitize_non_negative_f32(250.0, 100.0), 100.0);

    let mut state = RedundancyWatchdogState::default_live_rig();
    for _ in 0..(MAX_HEARTBEAT_HISTORY + 10) {
        state.push_heartbeat_sample(HeartbeatSampleVm {
            rtt_ms: f32::NAN,
            cpu_pct: 150.0,
            jitter_ms: -2.0,
            dropped: false,
        });
    }
    assert_eq!(state.heartbeat_history.len(), MAX_HEARTBEAT_HISTORY);
    for sample in &state.heartbeat_history {
        assert_eq!(sample.rtt_ms, 0.0);
        assert_eq!(sample.cpu_pct, 100.0);
        assert_eq!(sample.jitter_ms, 0.0);
    }
}

#[test]
fn acknowledge_alerts_and_reset_counters() {
    let mut state = RedundancyWatchdogState::default_live_rig();
    state.nodes[0].buffer_underruns = 3;
    state.nodes[0].missed_heartbeats = 2;
    let _ = apply_watchdog_action(&mut state, RedundancyWatchdogAction::TriggerManualFailover);
    assert!(state.unacked_alert_count > 0);
    assert!(state.switchover_count > 0);

    assert!(apply_watchdog_action(
        &mut state,
        RedundancyWatchdogAction::AcknowledgeAlerts
    ));
    assert_eq!(state.unacked_alert_count, 0);
    assert!(!apply_watchdog_action(
        &mut state,
        RedundancyWatchdogAction::AcknowledgeAlerts
    ));

    assert!(apply_watchdog_action(
        &mut state,
        RedundancyWatchdogAction::ResetFailoverCounters
    ));
    assert_eq!(state.switchover_count, 0);
    assert_eq!(state.nodes[0].buffer_underruns, 0);
    assert_eq!(state.nodes[0].missed_heartbeats, 0);
}

#[test]
fn copy_catalog_is_non_empty_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        assert!(!entry.contains("ADR-"));
        assert!(!entry.contains("TODO"));
        assert!(!entry.contains("FIXME"));
    }
}

#[test]
fn render_commands_include_text_and_rounded_rects_in_compact_mode() {
    let mut state = RedundancyWatchdogState::default_live_rig();
    assert!(apply_watchdog_action(
        &mut state,
        RedundancyWatchdogAction::ToggleCompact
    ));
    assert!(state.compact);

    let cmds =
        build_redundancy_watchdog_commands(&state, Vec2::new(800.0, 520.0), DawThemeId::WarmAnalog);
    let mut has_rect = false;
    let mut has_text = false;
    for cmd in &cmds {
        match cmd {
            Draw2dCommand::RoundedRect { .. } => has_rect = true,
            Draw2dCommand::Text { .. } => has_text = true,
            _ => {}
        }
    }
    assert!(has_rect);
    assert!(has_text);
    assert!(cmds.len() <= WATCHDOG_MAX_FRAME_PRIMITIVES);
}
