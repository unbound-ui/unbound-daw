use unbound_ui::math::Rect;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::binaural_monitor_hud_ui::copy::UI_COPY_CATALOG;
use crate::views::binaural_monitor_hud_ui::render::render_binaural_monitor_hud_with_stats;
use crate::views::binaural_monitor_hud_ui::state::{
    BINAURAL_HUD_MAX_PRIMITIVES, BinauralMonitorHudAction, BinauralMonitorHudError,
    BinauralMonitorHudState, BinauralMonitorMode, ComplianceLevel, LoudnessComplianceState,
    MAX_ATMOS_TOTAL_CHANNELS, ReflectionQualityTier, SPATIAL_RT_BUDGET_TIERS, StageTimingUs,
    UnifiedBedLayout,
};
use crate::views::studio_theme::ssot::DawThemeId;

fn is_token_color(color: &Draw2dColor) -> bool {
    matches!(color, Draw2dColor::Token(_))
}

#[test]
fn rt_budget_table_matches_rfc_1702() {
    assert_eq!(SPATIAL_RT_BUDGET_TIERS.len(), 4);
    assert_eq!(SPATIAL_RT_BUDGET_TIERS[0].sample_rate_hz, 48_000);
    assert_eq!(SPATIAL_RT_BUDGET_TIERS[0].buffer_frames, 128);
    assert_eq!(SPATIAL_RT_BUDGET_TIERS[0].spatial_budget_us, 933);
    assert_eq!(SPATIAL_RT_BUDGET_TIERS[1].spatial_budget_us, 466);
    assert_eq!(SPATIAL_RT_BUDGET_TIERS[2].sample_rate_hz, 96_000);
    assert_eq!(SPATIAL_RT_BUDGET_TIERS[2].spatial_budget_us, 466);
    assert_eq!(SPATIAL_RT_BUDGET_TIERS[3].spatial_budget_us, 233);
}

#[test]
fn bed_layout_channel_limits_are_bounded() {
    let layouts = [
        UnifiedBedLayout::Stereo20,
        UnifiedBedLayout::Surround51,
        UnifiedBedLayout::Atmos712,
        UnifiedBedLayout::Atmos714,
        UnifiedBedLayout::Atmos914,
        UnifiedBedLayout::Atmos916,
    ];
    for layout in layouts {
        assert_eq!(
            layout.channel_count() + layout.max_dynamic_objects(),
            MAX_ATMOS_TOTAL_CHANNELS
        );
    }
    assert_eq!(UnifiedBedLayout::Atmos712.max_dynamic_objects(), 118);
}

#[test]
fn crossfeed_interlock_follows_monitor_mode() {
    let mut state = BinauralMonitorHudState::default();
    assert!(state.crossfeed_auto_bypassed);
    assert_eq!(state.interlock_compliance(), ComplianceLevel::Pass);

    state.apply_action(BinauralMonitorHudAction::SetMonitorMode(
        BinauralMonitorMode::StereoDownmix,
    ));
    assert!(!state.crossfeed_auto_bypassed);
    assert_eq!(state.interlock_compliance(), ComplianceLevel::Pass);

    state.apply_action(BinauralMonitorHudAction::SetMonitorMode(
        BinauralMonitorMode::BinauralHrtf,
    ));
    assert!(state.crossfeed_auto_bypassed);

    state.crossfeed_auto_bypassed = false;
    assert_eq!(state.interlock_compliance(), ComplianceLevel::Fail);
}

#[test]
fn adaptive_reflection_degrades_above_threshold() {
    let mut state = BinauralMonitorHudState::default();
    state.apply_action(BinauralMonitorHudAction::SelectBudgetTier(3));
    state.apply_action(BinauralMonitorHudAction::UpdateTiming(StageTimingUs {
        hrtf_us: 100,
        panner_us: 70,
        reflection_lfe_us: 40,
    }));
    assert_eq!(
        state.reflection_tier,
        ReflectionQualityTier::SimplifiedBilateral
    );
    assert_eq!(state.budget_compliance(), ComplianceLevel::Warning);
}

#[test]
fn validation_catches_channel_overflow_and_non_finite_values() {
    let mut state = BinauralMonitorHudState::default();
    state.apply_action(BinauralMonitorHudAction::SetActiveObjects(120));
    let err = state.validate();
    assert!(matches!(
        err,
        Err(BinauralMonitorHudError::ChannelBudgetExceeded { .. })
    ));

    state.apply_action(BinauralMonitorHudAction::SetActiveObjects(10));
    state.loudness = LoudnessComplianceState {
        integrated_lkfs: f32::NAN,
        true_peak_dbtp: -1.5,
    };
    let err2 = state.validate();
    assert!(matches!(
        err2,
        Err(BinauralMonitorHudError::NonFiniteMetric { .. })
    ));
}

#[test]
fn render_stays_within_budget_and_uses_only_token_colors() {
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    for theme_id in themes {
        let mut state = BinauralMonitorHudState::default();
        state.apply_action(BinauralMonitorHudAction::SetTheme(theme_id));
        let mut cmds = Vec::new();
        let rect = Rect::new(0.0, 0.0, 760.0, 460.0);
        let stats = render_binaural_monitor_hud_with_stats(&mut cmds, rect, &state);
        assert!(stats.total_primitives > 0);
        assert!(stats.total_primitives <= BINAURAL_HUD_MAX_PRIMITIVES);
        for cmd in &cmds {
            match cmd {
                Draw2dCommand::RoundedRect { fill, stroke, .. } => {
                    assert!(is_token_color(fill));
                    assert!(is_token_color(stroke));
                }
                Draw2dCommand::Rect { fill, stroke, .. } => {
                    assert!(is_token_color(fill));
                    assert!(is_token_color(stroke));
                }
                Draw2dCommand::Line { color, .. } => {
                    assert!(is_token_color(color));
                }
                Draw2dCommand::Circle { fill, stroke, .. } => {
                    assert!(is_token_color(fill));
                    assert!(is_token_color(stroke));
                }
                _ => {}
            }
        }
    }
}

#[test]
fn copy_catalog_is_non_empty_and_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
    }
}
