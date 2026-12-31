use unbound_ui::math::Vec2;

use crate::views::loudness_compliance_hud_ui::copy::{UI_COPY_CATALOG, platform_label};
use crate::views::loudness_compliance_hud_ui::layout::{HudHitTarget, HudLayout, hit_test_hud};
use crate::views::loudness_compliance_hud_ui::render::build_loudness_compliance_hud_commands_with_stats;
use crate::views::loudness_compliance_hud_ui::state::{
    ComplianceFilter, ComplianceVerdict, HudDensityMode, LoudnessComplianceAction,
    LoudnessComplianceHudState, LoudnessPreflightMetrics, PLATFORM_COUNT, PRIMITIVE_BUDGET_CAP,
    StreamingPlatformTarget, apply_loudness_compliance_action, evaluate_platform,
};
use crate::views::loudness_compliance_hud_ui::theme_bridge::{
    LoudnessComplianceColors, contrast_ratio,
};
use crate::views::studio_theme::ssot::DawThemeId;

const ALL_THEMES: [DawThemeId; 4] = [
    DawThemeId::Dark,
    DawThemeId::Light,
    DawThemeId::WarmAnalog,
    DawThemeId::HighContrast,
];

#[test]
fn primitive_budget_under_cap_all_themes_and_viewports() {
    let viewports = [
        Vec2::new(1280.0, 720.0),
        Vec2::new(1920.0, 1080.0),
        Vec2::new(3840.0, 2160.0),
    ];
    let state = LoudnessComplianceHudState::default();
    for theme in ALL_THEMES {
        for vp in viewports {
            let (cmds, stats) =
                build_loudness_compliance_hud_commands_with_stats(&state, vp, theme);
            assert!(!cmds.is_empty());
            assert_eq!(cmds.len(), stats.total_primitives);
            assert!(stats.total_primitives <= PRIMITIVE_BUDGET_CAP);
        }
    }
}

#[test]
fn compact_mode_uses_fewer_primitives_than_expanded() {
    let vp = Vec2::new(1280.0, 720.0);
    let mut state = LoudnessComplianceHudState::default();
    let (_, expanded_stats) =
        build_loudness_compliance_hud_commands_with_stats(&state, vp, DawThemeId::Dark);
    apply_loudness_compliance_action(&mut state, LoudnessComplianceAction::ToggleDensity);
    assert_eq!(state.density_mode, HudDensityMode::Compact);
    let (_, compact_stats) =
        build_loudness_compliance_hud_commands_with_stats(&state, vp, DawThemeId::Dark);
    assert!(compact_stats.total_primitives < expanded_stats.total_primitives);
    assert!(compact_stats.total_primitives <= PRIMITIVE_BUDGET_CAP);
}

#[test]
fn all_four_themes_produce_distinct_backgrounds_and_readable_text() {
    let canvases: Vec<_> = ALL_THEMES
        .iter()
        .map(|t| LoudnessComplianceColors::for_theme(*t).canvas_bg)
        .collect();
    for i in 0..canvases.len() {
        for j in (i + 1)..canvases.len() {
            assert_ne!(canvases[i], canvases[j]);
        }
    }
    for theme in ALL_THEMES {
        let c = LoudnessComplianceColors::for_theme(theme);
        assert!(contrast_ratio(c.text_primary, c.panel_bg) >= 4.0);
    }
}

#[test]
fn eight_platform_targets_are_all_evaluated() {
    let state = LoudnessComplianceHudState::default();
    assert_eq!(state.evaluations.len(), PLATFORM_COUNT);
    for target in StreamingPlatformTarget::ALL {
        assert!(state.evaluations.contains_key(&target.index()));
        assert!(!platform_label(target).is_empty());
    }
}

#[test]
fn clipping_and_excess_true_peak_trigger_failed_verdict() {
    let metrics = LoudnessPreflightMetrics {
        integrated_lufs: -8.0,
        true_peak_dbtp: 0.4,
        clipped_samples: 12,
        ..LoudnessPreflightMetrics::default()
    };
    let eval = evaluate_platform(StreamingPlatformTarget::AppleMusicSoundCheck, &metrics);
    assert!(eval.dynamic_penalty_applied);
    assert_eq!(eval.verdict, ComplianceVerdict::Failed);
}

#[test]
fn non_finite_and_isp_metrics_trigger_warning_safely() {
    let metrics = LoudnessPreflightMetrics {
        integrated_lufs: f32::NAN,
        true_peak_dbtp: -3.5,
        lra_lu: 7.0,
        clipped_samples: 0,
        intersample_peak_events: 4,
        sanitized_non_finite_count: 2,
        ..LoudnessPreflightMetrics::default()
    };
    let eval = evaluate_platform(StreamingPlatformTarget::YouTubeMusic, &metrics);
    assert!(eval.gain_adjustment_db.is_finite());
    assert!(eval.projected_true_peak_dbtp.is_finite());
    assert!(eval.passes_true_peak);
    assert_eq!(eval.verdict, ComplianceVerdict::Warning);
}

#[test]
fn diagnostics_thresholds_detect_dc_and_silence_violations() {
    let mut state = LoudnessComplianceHudState::default();
    assert!(!state.dc_offset_exceeded());
    assert!(!state.head_silence_exceeded());
    assert!(!state.tail_silence_exceeded());

    let bad = LoudnessPreflightMetrics {
        dc_offset_max_abs: 0.02,
        head_silence_ms: 2500,
        tail_silence_ms: 5000,
        ..LoudnessPreflightMetrics::default()
    };
    apply_loudness_compliance_action(&mut state, LoudnessComplianceAction::UpdateMetrics(bad));
    assert!(state.dc_offset_exceeded());
    assert!(state.head_silence_exceeded());
    assert!(state.tail_silence_exceeded());
}

#[test]
fn filter_and_selection_actions_update_state_deterministically() {
    let mut state = LoudnessComplianceHudState::default();
    apply_loudness_compliance_action(
        &mut state,
        LoudnessComplianceAction::SelectPlatform(StreamingPlatformTarget::EbuR128Broadcast),
    );
    assert_eq!(
        state.selected_platform,
        StreamingPlatformTarget::EbuR128Broadcast
    );
    apply_loudness_compliance_action(&mut state, LoudnessComplianceAction::CycleNextPlatform);
    assert_eq!(
        state.selected_platform,
        StreamingPlatformTarget::AtscA85Broadcast
    );
    apply_loudness_compliance_action(
        &mut state,
        LoudnessComplianceAction::SetFilter(ComplianceFilter::Passed),
    );
    assert!(
        state
            .filtered_evaluations()
            .iter()
            .all(|e| e.verdict == ComplianceVerdict::Passed)
    );
}

#[test]
fn hit_testing_resolves_controls_and_rejects_nan() {
    let layout = HudLayout::compute(Vec2::new(1280.0, 720.0), HudDensityMode::Expanded);
    assert_eq!(hit_test_hud(&layout, Vec2::new(f32::NAN, 10.0)), None);
    assert_eq!(hit_test_hud(&layout, Vec2::new(10.0, f32::INFINITY)), None);

    let d_center = Vec2::new(
        layout.density_button_rect.origin.x + 10.0,
        layout.density_button_rect.origin.y + 10.0,
    );
    assert_eq!(
        hit_test_hud(&layout, d_center),
        Some(HudHitTarget::DensityToggle)
    );

    let r_center = Vec2::new(
        layout.reset_button_rect.origin.x + 10.0,
        layout.reset_button_rect.origin.y + 10.0,
    );
    assert_eq!(
        hit_test_hud(&layout, r_center),
        Some(HudHitTarget::ResetButton)
    );

    let row0 = Vec2::new(
        layout.platform_row_rects[0].origin.x + 12.0,
        layout.platform_row_rects[0].origin.y + 8.0,
    );
    assert_eq!(
        hit_test_hud(&layout, row0),
        Some(HudHitTarget::PlatformRow(
            StreamingPlatformTarget::SpotifyStandard
        ))
    );
}

#[test]
fn simplified_chinese_copy_catalog_is_complete_and_non_empty() {
    assert!(UI_COPY_CATALOG.len() >= 30);
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        );
    }
}

#[test]
fn reset_action_preserves_selected_theme() {
    let mut state = LoudnessComplianceHudState::default();
    apply_loudness_compliance_action(
        &mut state,
        LoudnessComplianceAction::SetTheme(DawThemeId::WarmAnalog),
    );
    apply_loudness_compliance_action(
        &mut state,
        LoudnessComplianceAction::SetFilter(ComplianceFilter::Failed),
    );
    apply_loudness_compliance_action(&mut state, LoudnessComplianceAction::ResetDefault);
    assert_eq!(state.theme_id, DawThemeId::WarmAnalog);
    assert_eq!(state.filter, ComplianceFilter::All);
}

#[test]
fn source_files_satisfy_static_hygiene_redlines() {
    let sources = [
        include_str!("mod.rs"),
        include_str!("copy.rs"),
        include_str!("theme_bridge.rs"),
        include_str!("state.rs"),
        include_str!("layout.rs"),
        include_str!("render.rs"),
    ];
    let forbidden = [
        "unsafe ",
        "extern ",
        "HashMap",
        "HashSet",
        "Draw2dColor::Rgba",
        "unwrap(",
        "expect(",
        "panic!",
        "todo!",
        "unimplemented!",
        "//",
        "/*",
    ];
    for src in sources {
        for pat in forbidden {
            assert!(!src.contains(pat));
        }
    }
}
