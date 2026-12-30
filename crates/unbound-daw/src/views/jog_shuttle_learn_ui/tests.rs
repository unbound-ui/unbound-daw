use unbound_ui::math::Rect;

use crate::views::jog_shuttle_learn_ui::copy::{
    COPY_HEARTBEAT_CONNECTED, COPY_HEARTBEAT_DISCONNECTED, COPY_HEARTBEAT_RECONNECTING,
    COPY_HEARTBEAT_TIMED_OUT, UI_COPY_CATALOG, format_heartbeat_badge_zh, format_rtt_ms_zh,
    format_shuttle_permille_zh, format_speed_ratio_zh, format_timecode_bytes,
    format_wheel_angle_zh,
};
use crate::views::jog_shuttle_learn_ui::render::build_jog_shuttle_learn_primitives;
use crate::views::jog_shuttle_learn_ui::state::{
    HeartbeatBadgeStatus, JOG_SHUTTLE_LEARN_PRIMITIVE_BUDGET, JogShuttleLearnPanelState,
    JogWheelViewState, LearnSlotRow, MAX_VISIBLE_LEARN_ROWS, estimate_jog_learn_primitives,
};
use crate::views::studio_theme::DawThemeId;

fn sample_row(slot_index: u16, has_conflict: bool, armed: bool) -> LearnSlotRow {
    LearnSlotRow {
        slot_index,
        target_label_zh: format!("音轨{slot_index} 音量"),
        binding_summary: format!("CC{} · 通道1", slot_index % 128),
        curve_label_zh: "线性",
        takeover_label_zh: "拾取",
        has_conflict,
        armed,
    }
}

fn sample_state(row_count: usize) -> JogShuttleLearnPanelState {
    let rows = (0..row_count)
        .map(|i| sample_row(i as u16 + 1, i == 1, i == 2))
        .collect();
    JogShuttleLearnPanelState {
        jog: JogWheelViewState {
            wheel_angle_millideg: 90_500,
            shuttle_ring_permille: 450,
            speed_ratio_permille: 1250,
            timecode_text: *b"01:02:03:14",
            heartbeat: HeartbeatBadgeStatus::Connected,
            rtt_ms: 6,
        },
        active_bank_label_zh: "主混音分组".to_string(),
        rows,
        learning_active: true,
    }
}

#[test]
fn heartbeat_badge_labels_are_simplified_chinese() {
    assert_eq!(
        format_heartbeat_badge_zh(HeartbeatBadgeStatus::Connected),
        COPY_HEARTBEAT_CONNECTED
    );
    assert_eq!(
        format_heartbeat_badge_zh(HeartbeatBadgeStatus::Reconnecting),
        COPY_HEARTBEAT_RECONNECTING
    );
    assert_eq!(
        format_heartbeat_badge_zh(HeartbeatBadgeStatus::TimedOut),
        COPY_HEARTBEAT_TIMED_OUT
    );
    assert_eq!(
        format_heartbeat_badge_zh(HeartbeatBadgeStatus::Disconnected),
        COPY_HEARTBEAT_DISCONNECTED
    );
}

#[test]
fn copy_catalog_contains_no_empty_entries() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.is_empty());
    }
}

#[test]
fn primitive_budget_holds_for_empty_typical_and_overflow_states() {
    let viewport = Rect::new(0.0, 0.0, 960.0, 640.0);
    for count in [0usize, 1, 8, MAX_VISIBLE_LEARN_ROWS, 48] {
        let state = sample_state(count);
        let budget = estimate_jog_learn_primitives(&state);
        assert_eq!(budget.max_primitives, JOG_SHUTTLE_LEARN_PRIMITIVE_BUDGET);
        assert!(budget.is_within_budget());
        let cmds = build_jog_shuttle_learn_primitives(&state, viewport, DawThemeId::Dark);
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= JOG_SHUTTLE_LEARN_PRIMITIVE_BUDGET);
        assert!(cmds.len() <= budget.estimated_primitives);
    }
}

#[test]
fn renders_consistently_across_all_four_themes() {
    let state = sample_state(6);
    let viewport = Rect::new(0.0, 0.0, 1024.0, 640.0);
    for theme in DawThemeId::ALL {
        let cmds = build_jog_shuttle_learn_primitives(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= JOG_SHUTTLE_LEARN_PRIMITIVE_BUDGET);
    }
}

#[test]
fn formatting_helpers_handle_boundaries() {
    assert_eq!(format_timecode_bytes(b"00:00:00:00"), "00:00:00:00");
    assert_eq!(format_timecode_bytes(&[0u8; 11]), "--:--:--:--");
    assert_eq!(format_wheel_angle_zh(-90_000), "270.0°");
    assert_eq!(format_shuttle_permille_zh(1500), "+100.0%");
    assert_eq!(format_shuttle_permille_zh(-1500), "-100.0%");
    assert_eq!(format_speed_ratio_zh(1500), "+1.50 倍");
    assert_eq!(format_rtt_ms_zh(HeartbeatBadgeStatus::Connected, 8), "8 毫秒");
    assert_eq!(format_rtt_ms_zh(HeartbeatBadgeStatus::TimedOut, 8), "响应超时");
}
