use unbound_ui::math::Vec2;

use crate::views::aoip_clock_jitter_hud_ui::copy::UI_COPY_CATALOG;
use crate::views::aoip_clock_jitter_hud_ui::render::{
    build_clock_jitter_hud_commands, build_clock_jitter_hud_commands_with_budget,
    handle_redundancy_click,
};
use crate::views::aoip_clock_jitter_hud_ui::state::{
    AOIP_CLOCK_JITTER_HUD_PRIMITIVE_BUDGET, AoipClockJitterHudLayout, AoipClockJitterHudState,
    JitterHistogramBar, PtpBadgeStatus, RedundancyControlAction, RedundancySwitchMode,
    estimate_clock_jitter_hud_primitives, format_ptp_status_zh,
};
use crate::views::studio_theme::ssot::DawThemeId;

#[test]
fn ptp_status_labels_are_simplified_chinese_and_non_empty() {
    let statuses = [
        PtpBadgeStatus::Locked,
        PtpBadgeStatus::Acquiring,
        PtpBadgeStatus::Holdover,
        PtpBadgeStatus::FreeRun,
        PtpBadgeStatus::Fault,
    ];
    for status in statuses {
        let label = format_ptp_status_zh(status);
        assert!(!label.is_empty());
        assert!(label.chars().any(|ch| ch >= '\u{4E00}' && ch <= '\u{9FFF}'));
    }
}

#[test]
fn ui_copy_catalog_is_100_percent_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.is_empty());
        assert!(entry.chars().any(|ch| ch >= '\u{4E00}' && ch <= '\u{9FFF}'));
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn default_state_stays_within_primitive_budget() {
    let state = AoipClockJitterHudState::sample_locked();
    let estimate = estimate_clock_jitter_hud_primitives(&state);
    assert_eq!(estimate.max_primitives, AOIP_CLOCK_JITTER_HUD_PRIMITIVE_BUDGET);
    assert!(estimate.within_budget());

    let (cmds, actual) = build_clock_jitter_hud_commands_with_budget(
        &state,
        Vec2::new(920.0, 580.0),
        DawThemeId::Dark,
    );
    assert_eq!(cmds.len(), actual.estimated_primitives);
    assert!(actual.within_budget());
    assert!(cmds.len() <= AOIP_CLOCK_JITTER_HUD_PRIMITIVE_BUDGET);
}

#[test]
fn stressed_history_and_histogram_still_respect_budget() {
    let mut state = AoipClockJitterHudState::sample_locked();
    state.drift_history_ppb = (0..500).map(|i| (i % 120) - 60).collect();
    state.latency_histogram = (0..40)
        .map(|i| JitterHistogramBar {
            bucket_label_ms: "1.0",
            count: (i + 1) * 10,
        })
        .collect();

    let estimate = estimate_clock_jitter_hud_primitives(&state);
    assert!(estimate.within_budget());

    let cmds = build_clock_jitter_hud_commands(&state, Vec2::new(1280.0, 720.0), DawThemeId::Light);
    assert!(cmds.len() <= AOIP_CLOCK_JITTER_HUD_PRIMITIVE_BUDGET);
}

#[test]
fn all_four_studio_themes_render_successfully() {
    let state = AoipClockJitterHudState::sample_locked();
    for theme in DawThemeId::ALL {
        let cmds = build_clock_jitter_hud_commands(&state, Vec2::new(960.0, 600.0), theme);
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= AOIP_CLOCK_JITTER_HUD_PRIMITIVE_BUDGET);
    }
}

#[test]
fn empty_and_zero_bounds_do_not_panic() {
    let state = AoipClockJitterHudState {
        ptp_domain: 127,
        ptp_status: PtpBadgeStatus::Fault,
        grandmaster_label: String::new(),
        offset_ns: 0,
        drift_history_ppb: Vec::new(),
        jitter_depth_packets: 0,
        jitter_target_packets: 0,
        jitter_max_packets: 0,
        packet_loss_permille: 1000,
        duplicate_merged_count: 0,
        primary_link_up: false,
        secondary_link_up: false,
        failover_mode_label_zh: RedundancySwitchMode::LockPrimary.label_zh(),
        latency_histogram: Vec::new(),
    };
    let cmds = build_clock_jitter_hud_commands(
        &state,
        Vec2::new(f32::NAN, f32::INFINITY),
        DawThemeId::HighContrast,
    );
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= AOIP_CLOCK_JITTER_HUD_PRIMITIVE_BUDGET);
}

#[test]
fn redundancy_mode_buttons_hit_test_deterministically() {
    let state = AoipClockJitterHudState::sample_locked();
    let viewport = Vec2::new(920.0, 580.0);
    let layout = AoipClockJitterHudLayout::compute(viewport);
    for (idx, mode) in RedundancySwitchMode::ALL.iter().enumerate() {
        let rect = layout.mode_button_rects[idx];
        let center = Vec2::new(
            rect.origin.x + rect.size.x * 0.5,
            rect.origin.y + rect.size.y * 0.5,
        );
        assert_eq!(
            handle_redundancy_click(&state, viewport, center),
            Some(RedundancyControlAction::SwitchMode(*mode))
        );
    }
    assert_eq!(
        handle_redundancy_click(&state, viewport, Vec2::new(2.0, 2.0)),
        None
    );
}
