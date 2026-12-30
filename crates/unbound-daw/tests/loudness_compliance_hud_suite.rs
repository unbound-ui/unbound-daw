use std::collections::BTreeSet;

use unbound_daw::views::loudness_compliance_hud_ui::copy::{
    COPY_BADGE_EMPTY_FILTER, COPY_BADGE_PENALTY, COPY_VERDICT_FAILED, COPY_VERDICT_WARNING,
    UI_COPY_CATALOG, density_label, filter_label, format_count_label, format_db_delta,
    format_dbtp, format_dc_offset, format_lra, format_lufs, format_silence_ms,
    format_summary_badge, platform_label, verdict_label,
};
use unbound_daw::views::loudness_compliance_hud_ui::layout::{HudHitTarget, HudLayout, hit_test_hud};
use unbound_daw::views::loudness_compliance_hud_ui::render::{
    KEY_LOUDNESS_COMPLIANCE_CANVAS, KEY_LOUDNESS_COMPLIANCE_ROOT,
    build_loudness_compliance_hud_commands, build_loudness_compliance_hud_commands_with_stats,
};
use unbound_daw::views::loudness_compliance_hud_ui::state::{
    ComplianceFilter, ComplianceVerdict, HudDensityMode, LoudnessComplianceAction,
    LoudnessComplianceHudState, LoudnessPreflightMetrics, PLATFORM_COUNT, PRIMITIVE_BUDGET_CAP,
    StreamingPlatformTarget, apply_loudness_compliance_action, evaluate_all_platforms,
    evaluate_platform,
};
use unbound_daw::views::loudness_compliance_hud_ui::theme_bridge::{
    LoudnessComplianceColors, contrast_ratio,
};
use unbound_daw::views::studio_theme::preset::StudioThemeId;
use unbound_daw::views::studio_theme::ssot::DawThemeId;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

const ALL_THEMES: [DawThemeId; 4] = [
    DawThemeId::Dark,
    DawThemeId::Light,
    DawThemeId::WarmAnalog,
    DawThemeId::HighContrast,
];

const ALL_STUDIO_THEMES: [StudioThemeId; 4] = [
    StudioThemeId::Dark,
    StudioThemeId::Light,
    StudioThemeId::WarmAnalog,
    StudioThemeId::HighContrast,
];

const ALL_FILTERS: [ComplianceFilter; 4] = [
    ComplianceFilter::All,
    ComplianceFilter::Passed,
    ComplianceFilter::Warning,
    ComplianceFilter::Failed,
];

const FORBIDDEN_LEAK_TERMS: [&str; 17] = [
    "PR #",
    "Issue #",
    "ADR-",
    "crates/",
    "src/",
    ".rs",
    "TODO",
    "FIXME",
    "panic",
    "unwrap",
    "HashMap",
    "HashSet",
    "Draw2d",
    "Rust",
    "Cargo",
    "NaN",
    "infinity",
];

fn rect_is_finite(rect: Rect) -> bool {
    rect.origin.x.is_finite()
        && rect.origin.y.is_finite()
        && rect.size.x.is_finite()
        && rect.size.y.is_finite()
        && rect.size.x >= 0.0
        && rect.size.y >= 0.0
}

fn rect_center(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

fn has_cjk_char(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

fn assert_no_leaked_dev_copy(text: &str) {
    let lower = text.to_lowercase();
    for term in FORBIDDEN_LEAK_TERMS {
        assert!(!text.contains(term), "leaked term {term} in copy: {text}");
        if term == "NaN" || term == "infinity" {
            assert!(
                !lower.contains(&term.to_lowercase()),
                "leaked non-finite token {term} in copy: {text}"
            );
        }
    }
}

fn assert_commands_finite(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
                assert!(rect_is_finite(*rect));
            }
            Draw2dCommand::Text { bounds, text, .. } => {
                assert!(rect_is_finite(*bounds));
                assert!(!text.trim().is_empty());
                assert_no_leaked_dev_copy(text);
            }
            Draw2dCommand::Line { start, end, .. } => {
                assert!(start.x.is_finite() && start.y.is_finite());
                assert!(end.x.is_finite() && end.y.is_finite());
            }
            _ => {}
        }
    }
}

fn collect_rendered_texts(commands: &[Draw2dCommand]) -> Vec<&str> {
    let mut texts = Vec::new();
    for cmd in commands {
        if let Draw2dCommand::Text { text, .. } = cmd {
            texts.push(text.as_str());
        }
    }
    texts
}

fn over_limit_metrics() -> LoudnessPreflightMetrics {
    LoudnessPreflightMetrics {
        integrated_lufs: -8.0,
        short_term_max_lufs: -6.2,
        momentary_max_lufs: -5.1,
        true_peak_dbtp: 0.4,
        lra_lu: 3.2,
        dc_offset_max_abs: 0.02,
        clipped_samples: 12,
        intersample_peak_events: 5,
        head_silence_ms: 2500,
        tail_silence_ms: 5000,
        sanitized_non_finite_count: 1,
    }
}

fn warning_only_metrics() -> LoudnessPreflightMetrics {
    LoudnessPreflightMetrics {
        integrated_lufs: f32::NAN,
        short_term_max_lufs: -12.0,
        momentary_max_lufs: -10.0,
        true_peak_dbtp: -3.5,
        lra_lu: 7.0,
        dc_offset_max_abs: 0.0002,
        clipped_samples: 0,
        intersample_peak_events: 4,
        head_silence_ms: 300,
        tail_silence_ms: 1200,
        sanitized_non_finite_count: 2,
    }
}

#[test]
fn four_themes_primitive_budget_contrast_and_geometry() {
    assert_eq!(PRIMITIVE_BUDGET_CAP, 950);
    assert_ne!(KEY_LOUDNESS_COMPLIANCE_ROOT, 0);
    assert_ne!(KEY_LOUDNESS_COMPLIANCE_CANVAS, 0);
    assert_ne!(KEY_LOUDNESS_COMPLIANCE_ROOT, KEY_LOUDNESS_COMPLIANCE_CANVAS);

    let viewports = [
        Vec2::new(1280.0, 720.0),
        Vec2::new(1920.0, 1080.0),
        Vec2::new(3840.0, 2160.0),
    ];

    let default_state = LoudnessComplianceHudState::default();
    let mut alert_state = LoudnessComplianceHudState::default();
    apply_loudness_compliance_action(
        &mut alert_state,
        LoudnessComplianceAction::UpdateMetrics(over_limit_metrics()),
    );

    let mut canvases = Vec::with_capacity(ALL_THEMES.len());
    for (idx, theme) in ALL_THEMES.iter().copied().enumerate() {
        let colors = LoudnessComplianceColors::for_theme(theme);
        let studio_colors = LoudnessComplianceColors::for_studio_theme(ALL_STUDIO_THEMES[idx]);
        assert_eq!(colors.theme_id, studio_colors.theme_id);
        assert_eq!(colors.canvas_bg, studio_colors.canvas_bg);
        assert!(contrast_ratio(colors.text_primary, colors.panel_bg) >= 4.0);
        canvases.push(colors.canvas_bg);

        for vp in viewports {
            let (expanded_cmds, expanded_stats) =
                build_loudness_compliance_hud_commands_with_stats(&default_state, vp, theme);
            assert!(!expanded_cmds.is_empty());
            assert_eq!(expanded_cmds.len(), expanded_stats.total_primitives);
            assert!(expanded_stats.total_primitives <= PRIMITIVE_BUDGET_CAP);
            assert_commands_finite(&expanded_cmds);

            let section_sum = 1
                + expanded_stats.header_primitives
                + expanded_stats.metrics_primitives
                + expanded_stats.platform_table_primitives
                + expanded_stats.diagnostics_primitives
                + expanded_stats.normalization_primitives;
            assert!(expanded_stats.total_primitives <= section_sum);
            if expanded_stats.total_primitives < PRIMITIVE_BUDGET_CAP {
                assert_eq!(expanded_stats.total_primitives, section_sum);
            }

            let plain_cmds = build_loudness_compliance_hud_commands(&default_state, vp, theme);
            assert_eq!(plain_cmds.len(), expanded_cmds.len());

            let (alert_cmds, alert_stats) =
                build_loudness_compliance_hud_commands_with_stats(&alert_state, vp, theme);
            assert_eq!(alert_cmds.len(), alert_stats.total_primitives);
            assert!(alert_stats.total_primitives <= PRIMITIVE_BUDGET_CAP);
            assert_commands_finite(&alert_cmds);
        }

        let mut compact_state = default_state.clone();
        apply_loudness_compliance_action(
            &mut compact_state,
            LoudnessComplianceAction::ToggleDensity,
        );
        let (_, expanded_stats) = build_loudness_compliance_hud_commands_with_stats(
            &default_state,
            viewports[0],
            theme,
        );
        let (compact_cmds, compact_stats) = build_loudness_compliance_hud_commands_with_stats(
            &compact_state,
            viewports[0],
            theme,
        );
        assert!(compact_stats.total_primitives < expanded_stats.total_primitives);
        assert!(compact_stats.total_primitives <= PRIMITIVE_BUDGET_CAP);
        assert_commands_finite(&compact_cmds);
    }

    for i in 0..canvases.len() {
        for j in (i + 1)..canvases.len() {
            assert_ne!(canvases[i], canvases[j]);
        }
    }
}

#[test]
fn over_limit_alert_states_and_platform_evaluations() {
    assert_eq!(StreamingPlatformTarget::ALL.len(), PLATFORM_COUNT);
    assert_eq!(PLATFORM_COUNT, 8);

    let mut state = LoudnessComplianceHudState::default();
    assert_eq!(state.evaluations.len(), PLATFORM_COUNT);
    let (p0, w0, f0) = state.verdict_counts();
    assert_eq!(p0 + w0 + f0, PLATFORM_COUNT);
    assert!(!state.dc_offset_exceeded());
    assert!(!state.head_silence_exceeded());
    assert!(!state.tail_silence_exceeded());

    let bad = over_limit_metrics();
    apply_loudness_compliance_action(&mut state, LoudnessComplianceAction::UpdateMetrics(bad));
    assert!(state.dc_offset_exceeded());
    assert!(state.head_silence_exceeded());
    assert!(state.tail_silence_exceeded());

    let apple = evaluate_platform(StreamingPlatformTarget::AppleMusicSoundCheck, &bad);
    assert!(apple.dynamic_penalty_applied);
    assert!(!apple.passes_true_peak);
    assert_eq!(apple.verdict, ComplianceVerdict::Failed);

    let all_bad = evaluate_all_platforms(&bad);
    assert_eq!(all_bad.len(), PLATFORM_COUNT);
    for target in StreamingPlatformTarget::ALL {
        let eval = evaluate_platform(target, &bad);
        assert_eq!(eval.verdict, ComplianceVerdict::Failed);
        assert!(eval.gain_adjustment_db.is_finite());
        assert!(eval.projected_true_peak_dbtp.is_finite());
    }

    let failed_cmds = build_loudness_compliance_hud_commands(
        &state,
        Vec2::new(1280.0, 720.0),
        DawThemeId::Dark,
    );
    let failed_texts = collect_rendered_texts(&failed_cmds);
    assert!(failed_texts.iter().any(|t| t.contains(COPY_VERDICT_FAILED)));
    assert!(failed_texts.iter().any(|t| t.contains(COPY_BADGE_PENALTY)));

    let quiet = LoudnessPreflightMetrics {
        integrated_lufs: -26.0,
        true_peak_dbtp: -6.0,
        lra_lu: 8.0,
        clipped_samples: 0,
        intersample_peak_events: 0,
        sanitized_non_finite_count: 0,
        ..LoudnessPreflightMetrics::default()
    };
    let spotify_std = evaluate_platform(StreamingPlatformTarget::SpotifyStandard, &quiet);
    assert!(spotify_std.gain_adjustment_db > 0.0);
    let youtube = evaluate_platform(StreamingPlatformTarget::YouTubeMusic, &quiet);
    assert_eq!(youtube.gain_adjustment_db, 0.0);

    let warn = warning_only_metrics();
    apply_loudness_compliance_action(&mut state, LoudnessComplianceAction::UpdateMetrics(warn));
    let yt_warn = evaluate_platform(StreamingPlatformTarget::YouTubeMusic, &warn);
    assert!(yt_warn.gain_adjustment_db.is_finite());
    assert!(yt_warn.projected_true_peak_dbtp.is_finite());
    assert!(yt_warn.passes_true_peak);
    assert_eq!(yt_warn.verdict, ComplianceVerdict::Warning);
    assert!(!state.dc_offset_exceeded());
    assert!(!state.head_silence_exceeded());
    assert!(!state.tail_silence_exceeded());

    let warn_cmds = build_loudness_compliance_hud_commands(
        &state,
        Vec2::new(1280.0, 720.0),
        DawThemeId::Light,
    );
    let warn_texts = collect_rendered_texts(&warn_cmds);
    assert!(warn_texts.iter().any(|t| t.contains(COPY_VERDICT_WARNING)));

    let nan_dc = LoudnessPreflightMetrics {
        dc_offset_max_abs: f32::NAN,
        ..LoudnessPreflightMetrics::default()
    };
    apply_loudness_compliance_action(&mut state, LoudnessComplianceAction::UpdateMetrics(nan_dc));
    assert!(state.dc_offset_exceeded());
}

#[test]
fn actions_filter_selection_density_and_reset_transitions() {
    let mut state = LoudnessComplianceHudState::default();
    assert_eq!(state.density_mode, HudDensityMode::Expanded);

    apply_loudness_compliance_action(
        &mut state,
        LoudnessComplianceAction::SelectPlatform(StreamingPlatformTarget::AtscA85Broadcast),
    );
    assert_eq!(
        state.selected_platform,
        StreamingPlatformTarget::AtscA85Broadcast
    );
    if let Some(selected) = state.selected_evaluation() {
        assert_eq!(selected.target, StreamingPlatformTarget::AtscA85Broadcast);
    } else {
        assert!(state.selected_evaluation().is_some());
    }

    apply_loudness_compliance_action(&mut state, LoudnessComplianceAction::CycleNextPlatform);
    assert_eq!(
        state.selected_platform,
        StreamingPlatformTarget::SpotifyStandard
    );

    apply_loudness_compliance_action(
        &mut state,
        LoudnessComplianceAction::UpdateMetrics(over_limit_metrics()),
    );
    apply_loudness_compliance_action(
        &mut state,
        LoudnessComplianceAction::SetFilter(ComplianceFilter::Passed),
    );
    assert!(state.filtered_evaluations().is_empty());

    let empty_cmds = build_loudness_compliance_hud_commands(
        &state,
        Vec2::new(1280.0, 720.0),
        DawThemeId::Dark,
    );
    let empty_texts = collect_rendered_texts(&empty_cmds);
    assert!(
        empty_texts
            .iter()
            .any(|t| t.contains(COPY_BADGE_EMPTY_FILTER))
    );

    apply_loudness_compliance_action(
        &mut state,
        LoudnessComplianceAction::SetFilter(ComplianceFilter::Failed),
    );
    assert_eq!(state.filtered_evaluations().len(), PLATFORM_COUNT);
    assert!(
        state
            .filtered_evaluations()
            .iter()
            .all(|e| e.verdict == ComplianceVerdict::Failed)
    );

    apply_loudness_compliance_action(&mut state, LoudnessComplianceAction::ToggleDensity);
    assert_eq!(state.density_mode, HudDensityMode::Compact);
    apply_loudness_compliance_action(&mut state, LoudnessComplianceAction::ToggleDensity);
    assert_eq!(state.density_mode, HudDensityMode::Expanded);

    apply_loudness_compliance_action(
        &mut state,
        LoudnessComplianceAction::SetTheme(DawThemeId::WarmAnalog),
    );
    apply_loudness_compliance_action(&mut state, LoudnessComplianceAction::ResetDefault);
    assert_eq!(state.theme_id, DawThemeId::WarmAnalog);
    assert_eq!(state.filter, ComplianceFilter::All);
    assert_eq!(state.selected_platform, StreamingPlatformTarget::SpotifyStandard);
    assert!(!state.dc_offset_exceeded());
}

#[test]
fn layout_and_hit_testing_handle_boundaries_and_non_finite_inputs() {
    let clamped = HudLayout::compute(Vec2::new(120.0, 80.0), HudDensityMode::Compact);
    assert!(rect_is_finite(clamped.root_rect));
    assert!(clamped.root_rect.size.x >= 960.0);
    assert!(clamped.root_rect.size.y >= 600.0);

    let non_finite = HudLayout::compute(
        Vec2::new(f32::NAN, f32::INFINITY),
        HudDensityMode::Expanded,
    );
    assert!(rect_is_finite(non_finite.root_rect));
    assert!(rect_is_finite(non_finite.header_rect));
    assert!(rect_is_finite(non_finite.metrics_rect));
    assert!(rect_is_finite(non_finite.platform_table_rect));
    assert!(rect_is_finite(non_finite.diagnostics_rect));
    assert!(rect_is_finite(non_finite.normalization_rect));

    let layout = HudLayout::compute(Vec2::new(1280.0, 720.0), HudDensityMode::Expanded);
    assert_eq!(hit_test_hud(&layout, Vec2::new(f32::NAN, 12.0)), None);
    assert_eq!(hit_test_hud(&layout, Vec2::new(12.0, f32::NEG_INFINITY)), None);
    assert_eq!(hit_test_hud(&layout, Vec2::new(-50.0, -50.0)), None);

    assert_eq!(
        hit_test_hud(&layout, rect_center(layout.density_button_rect)),
        Some(HudHitTarget::DensityToggle)
    );
    assert_eq!(
        hit_test_hud(&layout, rect_center(layout.reset_button_rect)),
        Some(HudHitTarget::ResetButton)
    );

    for (idx, filter) in ALL_FILTERS.iter().copied().enumerate() {
        assert_eq!(
            hit_test_hud(&layout, rect_center(layout.filter_rects[idx])),
            Some(HudHitTarget::Filter(filter))
        );
    }

    for (idx, target) in StreamingPlatformTarget::ALL.iter().copied().enumerate() {
        assert_eq!(
            hit_test_hud(&layout, rect_center(layout.platform_row_rects[idx])),
            Some(HudHitTarget::PlatformRow(target))
        );
    }
}

#[test]
fn chinese_copy_catalog_and_rendered_texts_prevent_leaks() {
    assert!(UI_COPY_CATALOG.len() >= 30);
    let mut seen = BTreeSet::new();
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(has_cjk_char(entry));
        assert_no_leaked_dev_copy(entry);
        assert!(seen.insert(*entry), "duplicate copy entry: {entry}");
    }

    for target in StreamingPlatformTarget::ALL {
        let label = platform_label(target);
        assert!(has_cjk_char(label));
        assert_no_leaked_dev_copy(label);
    }
    for filter in ALL_FILTERS {
        let label = filter_label(filter);
        assert!(has_cjk_char(label));
        assert_no_leaked_dev_copy(label);
    }
    for verdict in [
        ComplianceVerdict::Passed,
        ComplianceVerdict::Warning,
        ComplianceVerdict::Failed,
    ] {
        let label = verdict_label(verdict);
        assert!(has_cjk_char(label));
        assert_no_leaked_dev_copy(label);
    }
    for mode in [HudDensityMode::Compact, HudDensityMode::Expanded] {
        let label = density_label(mode);
        assert!(has_cjk_char(label));
        assert_no_leaked_dev_copy(label);
    }

    let formatted_samples = [
        format_lufs(-14.0),
        format_lufs(f32::NAN),
        format_dbtp(-1.25),
        format_dbtp(f32::INFINITY),
        format_db_delta(-2.5),
        format_db_delta(f32::NEG_INFINITY),
        format_lra(7.4),
        format_lra(f32::NAN),
        format_silence_ms(420),
        format_count_label(3),
        format_dc_offset(0.00018),
        format_dc_offset(f32::NAN),
        format_summary_badge(5, 2, 1),
    ];
    for sample in formatted_samples {
        assert!(!sample.trim().is_empty());
        assert_no_leaked_dev_copy(&sample);
    }
    assert_eq!(format_lufs(f32::NAN), "无效数值");
    assert_eq!(format_dbtp(f32::INFINITY), "无效数值");
    assert_eq!(format_dc_offset(f32::NAN), "无效数值");

    let states = [
        LoudnessComplianceHudState::default(),
        {
            let mut s = LoudnessComplianceHudState::default();
            apply_loudness_compliance_action(
                &mut s,
                LoudnessComplianceAction::UpdateMetrics(over_limit_metrics()),
            );
            s
        },
        {
            let mut s = LoudnessComplianceHudState::default();
            apply_loudness_compliance_action(
                &mut s,
                LoudnessComplianceAction::UpdateMetrics(warning_only_metrics()),
            );
            s
        },
    ];
    for state in &states {
        for theme in ALL_THEMES {
            let cmds =
                build_loudness_compliance_hud_commands(state, Vec2::new(1280.0, 720.0), theme);
            for text in collect_rendered_texts(&cmds) {
                assert_no_leaked_dev_copy(text);
            }
        }
    }
}
