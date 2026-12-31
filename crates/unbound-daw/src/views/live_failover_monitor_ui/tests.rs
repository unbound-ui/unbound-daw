use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::live_failover_monitor_ui::copy::{UI_COPY_CATALOG, copy_text};
use crate::views::live_failover_monitor_ui::render::{
    render_live_failover_monitor_scene, render_live_failover_monitor_with_tokens,
};
use crate::views::live_failover_monitor_ui::state::{
    Draw2dScene, FailoverEventSeverity, FailoverEventVm, FailoverHudAction, FailoverLinkState,
    LIVE_FAILOVER_HUD_MAX_PRIMITIVES, LiveFailoverMonitorVm, MachineHealthStatus, MachineRole,
    TransitionMode, TransitionSampleVm,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn sample_vm() -> LiveFailoverMonitorVm {
    let mut vm = LiveFailoverMonitorVm {
        stage_name: "主舞台".to_string(),
        setlist_cue: "开场曲第一段".to_string(),
        link_state: FailoverLinkState::Synchronized,
        transition_mode: TransitionMode::AutoHotStandby,
        lock_guard_active: false,
        armed_for_switchover: true,
        last_switchover_ms: 2.1,
        switchover_count: 1,
        sync_progress_norm: 0.96,
        alert_threshold_ms: 8.0,
        unacknowledged_alerts: 1,
        ..LiveFailoverMonitorVm::default()
    };
    vm.timeline.push(TransitionSampleVm {
        heartbeat_ms: 1.4,
        drift_us: 10.0,
        failover_active: false,
    });
    vm.timeline.push(TransitionSampleVm {
        heartbeat_ms: 9.2,
        drift_us: 45.0,
        failover_active: false,
    });
    vm.timeline.push(TransitionSampleVm {
        heartbeat_ms: 12.6,
        drift_us: 120.0,
        failover_active: true,
    });
    vm.push_event(FailoverEventVm {
        timecode: "00:12:04:10".to_string(),
        summary: "检测到备机链路短暂抖动".to_string(),
        severity: FailoverEventSeverity::Warning,
    });
    vm
}

#[test]
fn copy_catalog_is_non_empty_and_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for &(key, val) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!val.is_empty());
        assert!(val.chars().all(|ch| !ch.is_ascii_alphabetic()));
        assert!(
            val.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        assert_eq!(copy_text(key), val);
    }
}

#[test]
fn render_all_themes_within_budget_and_distinct() {
    let vm = sample_vm();
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let mut scenes = Vec::new();
    for theme_id in DawThemeId::ALL {
        let mut scene = Draw2dScene::new();
        let stats = render_live_failover_monitor_scene(&mut scene, &vm, bounds, theme_id);
        assert!(stats.within_budget);
        assert!(stats.primitive_count > 0);
        assert!(stats.primitive_count <= LIVE_FAILOVER_HUD_MAX_PRIMITIVES);
        assert_eq!(stats.rendered_timeline_points, 3);
        assert_eq!(stats.rendered_events, 1);
        scenes.push(scene);
    }
    for i in 0..scenes.len() {
        for j in (i + 1)..scenes.len() {
            assert_ne!(scenes[i].commands(), scenes[j].commands());
        }
    }
}

#[test]
fn state_actions_lock_guard_switchover_and_ack() {
    let mut vm = sample_vm();
    assert!(vm.apply_action(FailoverHudAction::ToggleLockGuard));
    assert!(vm.lock_guard_active);
    assert!(!vm.apply_action(FailoverHudAction::TriggerManualSwitchover));
    assert_eq!(vm.link_state, FailoverLinkState::Synchronized);

    assert!(vm.apply_action(FailoverHudAction::ToggleLockGuard));
    assert!(!vm.lock_guard_active);
    assert!(vm.apply_action(FailoverHudAction::TriggerManualSwitchover));
    assert_eq!(vm.link_state, FailoverLinkState::FailedOver);
    assert_eq!(vm.primary.role, MachineRole::Standby);
    assert_eq!(vm.standby.role, MachineRole::Primary);
    assert!(vm.primary.muted);
    assert!(!vm.standby.muted);
    assert!(vm.has_critical_alert());

    assert!(vm.apply_action(FailoverHudAction::SwitchBackToPrimary));
    assert_eq!(vm.link_state, FailoverLinkState::Synchronized);
    assert_eq!(vm.primary.role, MachineRole::Primary);
    assert_eq!(vm.standby.role, MachineRole::Standby);

    assert!(vm.apply_action(FailoverHudAction::RunDryRunCheck));
    assert!(vm.apply_action(FailoverHudAction::AcknowledgeAlerts));
    assert_eq!(vm.unacknowledged_alerts, 0);
}

#[test]
fn sanitizes_non_finite_metrics_and_empty_collections() {
    let mut vm = LiveFailoverMonitorVm::default();
    vm.primary.cpu_load_norm = f32::NAN;
    vm.primary.audio_buffer_norm = 4.2;
    vm.primary.packet_loss_norm = -0.5;
    vm.primary.heartbeat_ms = f32::INFINITY;
    vm.primary.status = MachineHealthStatus::Warning;
    assert_eq!(vm.primary.clamped_cpu(), 0.0);
    assert_eq!(vm.primary.clamped_buffer(), 1.0);
    assert_eq!(vm.primary.clamped_packet_loss(), 0.0);
    assert_eq!(vm.primary.sanitized_heartbeat_ms(), 999.9);
    assert!(vm.has_warning_alert());

    let mut scene = Draw2dScene::new();
    let tokens = StudioThemeTokens::for_theme(DawThemeId::Dark);
    let stats = render_live_failover_monitor_with_tokens(
        &mut scene,
        &vm,
        Rect::new(0.0, 0.0, 0.0, 0.0),
        DawThemeId::Dark,
        tokens,
    );
    assert!(stats.within_budget);
    assert_eq!(stats.rendered_events, 0);
    assert_eq!(stats.rendered_timeline_points, 0);
}

#[test]
fn rendered_rects_stay_within_outer_bounds() {
    let vm = sample_vm();
    let bounds = Rect::new(20.0, 10.0, 1280.0, 720.0);
    let mut scene = Draw2dScene::new();
    let stats = render_live_failover_monitor_scene(&mut scene, &vm, bounds, DawThemeId::Dark);
    assert!(stats.within_budget);
    let right = bounds.origin.x + bounds.size.x + 1.0;
    let bottom = bounds.origin.y + bounds.size.y + 1.0;
    for cmd in scene.commands() {
        let rect_opt = match cmd {
            Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
                Some(*rect)
            }
            Draw2dCommand::Text { bounds: tb, .. } => Some(*tb),
            _ => None,
        };
        if let Some(rect) = rect_opt {
            assert!(rect.origin.x >= bounds.origin.x - 1.0);
            assert!(rect.origin.y >= bounds.origin.y - 1.0);
            assert!(rect.origin.x + rect.size.x <= right);
            assert!(rect.origin.y + rect.size.y <= bottom);
        }
    }
}
