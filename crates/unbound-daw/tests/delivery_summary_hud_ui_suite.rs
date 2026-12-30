mod views {
    #[path = "../src/views/delivery_summary_hud_ui/mod.rs"]
    pub mod delivery_summary_hud_ui;
    pub use unbound_daw::views::studio_theme;
}

use std::collections::BTreeSet;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::delivery_summary_hud_ui::copy::{
    COPY_EMPTY_CHECKS, COPY_EMPTY_FORMATS, COPY_FOOTER_HINT, COPY_HUD_SUBTITLE, COPY_HUD_TITLE,
    COPY_LABEL_OVERFLOW, COPY_LABEL_REMAINING, COPY_SECTION_ARCHIVE, COPY_SECTION_CHECKS,
    COPY_SECTION_FORMATS, COPY_SELECTED_BADGE, archive_tier_label, check_kind_label,
    check_status_label, delivery_verdict_label, format_budget_detail, format_budget_headline,
    format_category_label, format_check_counter, format_check_summary, format_file_count,
    format_ratio_percent, format_size_bytes, hud_theme_label,
};
use crate::views::delivery_summary_hud_ui::{
    ArchiveBudgetTier, CheckStatus, DELIVERY_SUMMARY_HUD_MAX_PRIMITIVES, DeliveryFormatKind,
    DeliverySummaryHudPalette, DeliverySummaryHudState, DeliveryVerdict, FormatManifestCard,
    HudHitTarget, KEY_DELIVERY_SUMMARY_ARCHIVE_BAR, KEY_DELIVERY_SUMMARY_HUD_CANVAS,
    KEY_DELIVERY_SUMMARY_HUD_ROOT, KEY_DELIVERY_SUMMARY_THEME_PILL, MAX_FORMAT_CARDS,
    MAX_VERIFICATION_LIGHTS, UI_COPY_CATALOG, VerificationCheckKind, VerificationLight,
    apply_delivery_summary_pointer, build_delivery_summary_hud_commands,
    compute_delivery_summary_hud_layout, hit_test_delivery_summary_hud,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

const ALL_FORMATS: [DeliveryFormatKind; MAX_FORMAT_CARDS] = [
    DeliveryFormatKind::LosslessWav,
    DeliveryFormatKind::CompressedFlac,
    DeliveryFormatKind::StreamingMp3,
    DeliveryFormatKind::StreamingAac,
    DeliveryFormatKind::MasterDdp,
    DeliveryFormatKind::StemBundle,
];

const ALL_CHECKS: [VerificationCheckKind; MAX_VERIFICATION_LIGHTS] = [
    VerificationCheckKind::FileIntegrity,
    VerificationCheckKind::LoudnessPeak,
    VerificationCheckKind::SampleRateSpec,
    VerificationCheckKind::NamingConvention,
    VerificationCheckKind::ChecksumHash,
    VerificationCheckKind::ArchivePackage,
];

const ALL_STATUSES: [CheckStatus; 4] = [
    CheckStatus::Passed,
    CheckStatus::Warning,
    CheckStatus::Failed,
    CheckStatus::Pending,
];

const ALL_VERDICTS: [DeliveryVerdict; 4] = [
    DeliveryVerdict::Ready,
    DeliveryVerdict::Caution,
    DeliveryVerdict::Blocked,
    DeliveryVerdict::InProgress,
];

const ALL_TIERS: [ArchiveBudgetTier; 4] = [
    ArchiveBudgetTier::Comfortable,
    ArchiveBudgetTier::Elevated,
    ArchiveBudgetTier::Critical,
    ArchiveBudgetTier::Exceeded,
];

const TRADITIONAL_ONLY_CHARS: [char; 16] = [
    '網', '塊', '異', '數', '獨', '項', '體', '點', '換', '設', '預', '對', '調', '軌', '聲', '響',
];

fn linear_channel(c: u8) -> f64 {
    let s = c as f64 / 255.0;
    if s <= 0.03928 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

fn relative_luminance(c: Rgba8) -> f64 {
    0.2126 * linear_channel(c.r) + 0.7152 * linear_channel(c.g) + 0.0722 * linear_channel(c.b)
}

fn contrast_ratio(a: Rgba8, b: Rgba8) -> f64 {
    let l1 = relative_luminance(a);
    let l2 = relative_luminance(b);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

fn rect_center(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

fn rect_is_finite(rect: Rect) -> bool {
    rect.origin.x.is_finite()
        && rect.origin.y.is_finite()
        && rect.size.x.is_finite()
        && rect.size.y.is_finite()
        && rect.size.x >= 0.0
        && rect.size.y >= 0.0
}

fn collect_texts(cmds: &[Draw2dCommand]) -> Vec<&str> {
    let mut out = Vec::new();
    for cmd in cmds {
        if let Draw2dCommand::Text { text, .. } = cmd {
            out.push(text.as_str());
        }
    }
    out
}

fn assert_all_primitives_finite(cmds: &[Draw2dCommand]) {
    for cmd in cmds {
        match cmd {
            Draw2dCommand::Rect {
                rect,
                stroke_width,
                opacity,
                ..
            } => {
                assert!(rect_is_finite(*rect));
                assert!(stroke_width.is_finite());
                assert!(opacity.is_finite());
            }
            Draw2dCommand::RoundedRect {
                rect,
                radii,
                stroke_width,
                opacity,
                ..
            } => {
                assert!(rect_is_finite(*rect));
                assert!(radii.iter().all(|r| r.is_finite()));
                assert!(stroke_width.is_finite());
                assert!(opacity.is_finite());
            }
            Draw2dCommand::Circle {
                center,
                radius,
                stroke_width,
                opacity,
                ..
            } => {
                assert!(center.x.is_finite() && center.y.is_finite());
                assert!(radius.is_finite() && *radius >= 0.0);
                assert!(stroke_width.is_finite());
                assert!(opacity.is_finite());
            }
            Draw2dCommand::Line {
                start,
                end,
                width,
                opacity,
                ..
            } => {
                assert!(start.x.is_finite() && start.y.is_finite());
                assert!(end.x.is_finite() && end.y.is_finite());
                assert!(width.is_finite() && *width >= 0.0);
                assert!(opacity.is_finite());
            }
            Draw2dCommand::Text {
                bounds,
                font_size,
                opacity,
                ..
            } => {
                assert!(rect_is_finite(*bounds));
                assert!(font_size.is_finite() && *font_size > 0.0);
                assert!(opacity.is_finite());
            }
            _ => {}
        }
    }
}

#[test]
fn suite_keys_are_nonzero_and_unique() {
    let keys = [
        KEY_DELIVERY_SUMMARY_HUD_ROOT,
        KEY_DELIVERY_SUMMARY_HUD_CANVAS,
        KEY_DELIVERY_SUMMARY_THEME_PILL,
        KEY_DELIVERY_SUMMARY_ARCHIVE_BAR,
    ];
    let mut set = BTreeSet::new();
    for key in keys {
        assert_ne!(key, 0);
        assert!(set.insert(key));
    }
}

#[test]
fn suite_four_themes_tokens_contrast_and_render_budget() {
    let bounds = Rect::new(Vec2::new(0.0, 0.0), Vec2::new(840.0, 540.0));
    let mut distinct_panels = BTreeSet::new();

    for theme in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme);
        let palette = DeliverySummaryHudPalette::from_theme(theme);
        assert_eq!(palette.canvas, tokens.surface.canvas);
        assert_eq!(palette.panel, tokens.surface.panel);
        assert_eq!(palette.card, tokens.surface.card);
        assert_eq!(palette.overlay, tokens.surface.overlay);
        assert_eq!(palette.text_primary, tokens.text.primary);
        assert_eq!(palette.text_secondary, tokens.text.secondary);
        assert_eq!(palette.text_disabled, tokens.text.disabled);
        assert_eq!(palette.text_on_accent, tokens.text.on_accent);
        assert_eq!(palette.border_subtle, tokens.border.subtle);
        assert_eq!(palette.border_strong, tokens.border.strong);
        assert_eq!(palette.border_control, tokens.border.control_border);
        assert_eq!(palette.divider, tokens.border.divider);
        assert_eq!(palette.focus_ring, tokens.border.focus_ring);
        assert_eq!(palette.accent_primary, tokens.accent.primary);
        assert_eq!(palette.accent_soft, tokens.accent.soft);
        assert_eq!(palette.selection_fill, tokens.accent.selection_fill);
        assert_eq!(palette.selection_border, tokens.accent.selection_border);
        assert_eq!(palette.success, tokens.status.success);
        assert_eq!(palette.success_soft, tokens.status.success_soft);
        assert_eq!(palette.warning, tokens.status.warning);
        assert_eq!(palette.warning_soft, tokens.status.warning_soft);
        assert_eq!(palette.error, tokens.status.error);
        assert_eq!(palette.error_soft, tokens.status.error_soft);
        assert_eq!(palette.meter_bg, tokens.acoustic_meter.track_bg);
        assert_eq!(palette.segment_off, tokens.acoustic_meter.segment_off);

        for (idx, kind) in ALL_FORMATS.iter().enumerate() {
            assert_eq!(palette.format_accent(*kind), tokens.tracks[idx].accent_bar);
        }

        distinct_panels.insert((palette.panel.r, palette.panel.g, palette.panel.b, palette.panel.a));

        let min_ratio = theme.min_body_contrast_ratio();
        assert!(contrast_ratio(palette.text_primary, palette.panel) >= min_ratio);
        assert!(contrast_ratio(palette.text_primary, palette.card) >= min_ratio);

        let mut state = DeliverySummaryHudState::sample_default();
        state.set_theme(theme);
        let cmds = build_delivery_summary_hud_commands(&state, bounds);
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= DELIVERY_SUMMARY_HUD_MAX_PRIMITIVES);
        assert_all_primitives_finite(&cmds);

        let texts = collect_texts(&cmds);
        assert!(texts.contains(&hud_theme_label(theme)));
        assert!(texts.contains(&COPY_HUD_TITLE));
        assert!(texts.contains(&COPY_HUD_SUBTITLE));
    }

    assert_eq!(distinct_panels.len(), DawThemeId::ALL.len());
}

#[test]
fn suite_palette_semantic_mappings_match_tokens() {
    for theme in DawThemeId::ALL {
        let p = DeliverySummaryHudPalette::from_theme(theme);
        assert_eq!(p.status_color(CheckStatus::Passed), p.success);
        assert_eq!(p.status_color(CheckStatus::Warning), p.warning);
        assert_eq!(p.status_color(CheckStatus::Failed), p.error);
        assert_eq!(p.status_color(CheckStatus::Pending), p.text_disabled);

        assert_eq!(p.status_soft_color(CheckStatus::Passed), p.success_soft);
        assert_eq!(p.status_soft_color(CheckStatus::Warning), p.warning_soft);
        assert_eq!(p.status_soft_color(CheckStatus::Failed), p.error_soft);
        assert_eq!(p.status_soft_color(CheckStatus::Pending), p.overlay);

        assert_eq!(p.verdict_color(DeliveryVerdict::Ready), p.success);
        assert_eq!(p.verdict_color(DeliveryVerdict::Caution), p.warning);
        assert_eq!(p.verdict_color(DeliveryVerdict::Blocked), p.error);
        assert_eq!(p.verdict_color(DeliveryVerdict::InProgress), p.accent_primary);

        assert_eq!(p.verdict_soft_color(DeliveryVerdict::Ready), p.success_soft);
        assert_eq!(p.verdict_soft_color(DeliveryVerdict::Caution), p.warning_soft);
        assert_eq!(p.verdict_soft_color(DeliveryVerdict::Blocked), p.error_soft);
        assert_eq!(p.verdict_soft_color(DeliveryVerdict::InProgress), p.accent_soft);

        assert_eq!(p.tier_color(ArchiveBudgetTier::Comfortable), p.success);
        assert_eq!(p.tier_color(ArchiveBudgetTier::Elevated), p.warning);
        assert_eq!(p.tier_color(ArchiveBudgetTier::Critical), p.error);
        assert_eq!(p.tier_color(ArchiveBudgetTier::Exceeded), p.error);
    }
}

#[test]
fn suite_theme_cycle_and_theme_pill_interaction() {
    let mut state = DeliverySummaryHudState::sample_default();
    let bounds = Rect::new(Vec2::new(0.0, 0.0), Vec2::new(820.0, 520.0));
    let start = state.active_theme;

    let mut seen = BTreeSet::new();
    seen.insert(hud_theme_label(start));
    for _ in 0..4 {
        let next = state.cycle_theme();
        seen.insert(hud_theme_label(next));
    }
    assert_eq!(seen.len(), 4);
    assert_eq!(state.active_theme, start);

    let layout = compute_delivery_summary_hud_layout(&state, bounds);
    let hit = apply_delivery_summary_pointer(&mut state, bounds, rect_center(layout.theme_pill), false);
    assert_eq!(hit, Some(HudHitTarget::ThemePill));
    assert_eq!(state.active_theme, start);
    assert_eq!(state.hovered_card_index, None);

    let click_hit = apply_delivery_summary_pointer(&mut state, bounds, rect_center(layout.theme_pill), true);
    assert_eq!(click_hit, Some(HudHitTarget::ThemePill));
    assert_eq!(state.active_theme, start.next());
}

#[test]
fn suite_six_format_manifest_cards_math_and_selection() {
    assert_eq!(MAX_FORMAT_CARDS, 6);
    let mut state = DeliverySummaryHudState::default();
    assert_eq!(state.active_cards().len(), MAX_FORMAT_CARDS);

    for (idx, expected_kind) in ALL_FORMATS.iter().enumerate() {
        assert_eq!(state.cards[idx].kind, *expected_kind);
    }

    let zero_raw = FormatManifestCard::new(
        DeliveryFormatKind::LosslessWav,
        "48 kHz / 24 bit",
        0,
        0,
        120,
        CheckStatus::Pending,
    );
    assert_eq!(zero_raw.compression_ratio(), 0.0);

    let inflated = FormatManifestCard::new(
        DeliveryFormatKind::StreamingMp3,
        "44.1 kHz / 320 kbps",
        2,
        100,
        500,
        CheckStatus::Warning,
    );
    assert!((inflated.compression_ratio() - 2.0).abs() < 1e-6);

    let half = FormatManifestCard::new(
        DeliveryFormatKind::CompressedFlac,
        "48 kHz / 24 bit",
        4,
        1000,
        500,
        CheckStatus::Passed,
    );
    assert!((half.compression_ratio() - 0.5).abs() < 1e-6);

    let mut share_sum = 0.0_f32;
    for idx in 0..MAX_FORMAT_CARDS {
        let share = state.card_share(idx);
        assert!(share > 0.0 && share < 1.0);
        share_sum += share;
    }
    assert!((share_sum - 1.0).abs() < 1e-4);
    assert_eq!(state.card_share(MAX_FORMAT_CARDS), 0.0);

    state.select_card(Some(4));
    assert_eq!(state.selected_card_index, Some(4));
    for idx in 0..MAX_FORMAT_CARDS {
        assert_eq!(state.cards[idx].selected, idx == 4);
    }

    state.select_card(Some(99));
    assert_eq!(state.selected_card_index, None);
    assert!(state.cards.iter().all(|c| !c.selected));

    state.set_hover_card(Some(3));
    assert_eq!(state.hovered_card_index, Some(3));
    for idx in 0..MAX_FORMAT_CARDS {
        assert_eq!(state.cards[idx].hovered, idx == 3);
    }

    state.set_hover_card(Some(MAX_FORMAT_CARDS + 1));
    assert_eq!(state.hovered_card_index, None);
    assert!(state.cards.iter().all(|c| !c.hovered));

    let bounds = Rect::new(Vec2::new(0.0, 0.0), Vec2::new(820.0, 520.0));
    let layout = compute_delivery_summary_hud_layout(&state, bounds);
    assert_eq!(layout.card_count, MAX_FORMAT_CARDS);

    for idx in 0..MAX_FORMAT_CARDS {
        let center = rect_center(layout.card_rects[idx]);
        let hover = apply_delivery_summary_pointer(&mut state, bounds, center, false);
        assert_eq!(hover, Some(HudHitTarget::FormatCard(idx)));
        assert_eq!(state.hovered_card_index, Some(idx));

        let click = apply_delivery_summary_pointer(&mut state, bounds, center, true);
        assert_eq!(click, Some(HudHitTarget::FormatCard(idx)));
        assert_eq!(state.selected_card_index, Some(idx));
    }

    let cmds = build_delivery_summary_hud_commands(&state, bounds);
    let texts = collect_texts(&cmds);
    for kind in ALL_FORMATS {
        assert!(texts.contains(&format_category_label(kind)));
    }
    assert!(texts.iter().any(|t| t.contains(COPY_SELECTED_BADGE)));
}

#[test]
fn suite_layout_adapts_columns_between_wide_and_narrow_bounds() {
    let state = DeliverySummaryHudState::sample_default();

    let wide = compute_delivery_summary_hud_layout(
        &state,
        Rect::new(Vec2::new(0.0, 0.0), Vec2::new(820.0, 520.0)),
    );
    assert!((wide.card_rects[0].origin.y - wide.card_rects[1].origin.y).abs() < 1e-3);
    assert!((wide.card_rects[1].origin.y - wide.card_rects[2].origin.y).abs() < 1e-3);
    assert!(wide.card_rects[3].origin.y > wide.card_rects[0].origin.y);

    let narrow = compute_delivery_summary_hud_layout(
        &state,
        Rect::new(Vec2::new(0.0, 0.0), Vec2::new(480.0, 520.0)),
    );
    assert!((narrow.card_rects[0].origin.y - narrow.card_rects[1].origin.y).abs() < 1e-3);
    assert!(narrow.card_rects[2].origin.y > narrow.card_rects[0].origin.y);
    assert!((narrow.light_rects[0].origin.y - narrow.light_rects[1].origin.y).abs() < 1e-3);
    assert!(narrow.light_rects[2].origin.y > narrow.light_rects[0].origin.y);
}

#[test]
fn suite_verification_lights_aggregation_verdicts_and_hit_testing() {
    assert_eq!(MAX_VERIFICATION_LIGHTS, 6);
    let mut state = DeliverySummaryHudState::sample_default();
    assert_eq!(state.active_checks().len(), MAX_VERIFICATION_LIGHTS);

    for (idx, expected_kind) in ALL_CHECKS.iter().enumerate() {
        assert_eq!(state.checks[idx].kind, *expected_kind);
    }

    assert_eq!(state.check_counts(), (5, 1, 0, 0));
    assert_eq!(state.overall_verdict(), DeliveryVerdict::Caution);

    let bounds = Rect::new(Vec2::new(0.0, 0.0), Vec2::new(820.0, 520.0));
    let layout = compute_delivery_summary_hud_layout(&state, bounds);
    assert_eq!(layout.light_count, MAX_VERIFICATION_LIGHTS);

    for idx in 0..MAX_VERIFICATION_LIGHTS {
        let hit = hit_test_delivery_summary_hud(&state, bounds, rect_center(layout.light_rects[idx]));
        assert_eq!(hit, Some(HudHitTarget::CheckLight(idx)));
    }

    let prev_selected = state.selected_card_index;
    let light_hit = apply_delivery_summary_pointer(
        &mut state,
        bounds,
        rect_center(layout.light_rects[1]),
        true,
    );
    assert_eq!(light_hit, Some(HudHitTarget::CheckLight(1)));
    assert_eq!(state.selected_card_index, prev_selected);
    assert_eq!(state.hovered_card_index, None);

    state.checks[1].status = CheckStatus::Passed;
    state.set_budget_bytes(state.total_archived_bytes() * 2);
    assert_eq!(state.check_counts(), (6, 0, 0, 0));
    assert_eq!(state.overall_verdict(), DeliveryVerdict::Ready);

    state.set_budget_bytes(state.total_archived_bytes().saturating_sub(1));
    assert_eq!(state.budget_tier(), ArchiveBudgetTier::Exceeded);
    assert_eq!(state.overall_verdict(), DeliveryVerdict::Caution);

    state.checks[2].status = CheckStatus::Pending;
    assert_eq!(state.overall_verdict(), DeliveryVerdict::InProgress);

    state.checks[4].status = CheckStatus::Failed;
    assert_eq!(state.check_counts(), (4, 0, 1, 1));
    assert_eq!(state.overall_verdict(), DeliveryVerdict::Blocked);

    let cmds = build_delivery_summary_hud_commands(&state, bounds);
    let texts = collect_texts(&cmds);
    assert!(texts.contains(&delivery_verdict_label(DeliveryVerdict::Blocked)));
    assert!(texts.contains(&format_check_summary(4, 0, 1, 1)));
    for kind in ALL_CHECKS {
        let label = check_kind_label(kind);
        assert!(texts.iter().any(|t| t.contains(label)));
    }

    let circle_count = cmds
        .iter()
        .filter(|cmd| matches!(cmd, Draw2dCommand::Circle { .. }))
        .count();
    assert_eq!(circle_count, 1 + MAX_FORMAT_CARDS + MAX_VERIFICATION_LIGHTS * 2);

    let custom_light = VerificationLight::new(VerificationCheckKind::ChecksumHash, CheckStatus::Passed, 12, 12);
    assert_eq!(custom_light.passed_items, custom_light.total_items);
}

#[test]
fn suite_archive_segmented_bar_tiers_and_overflow_marker() {
    let mut state = DeliverySummaryHudState::sample_default();
    let total = state.total_archived_bytes();
    let raw = state.total_raw_bytes();
    assert!(total > 0);
    assert!(raw > total);
    assert_eq!(state.total_file_count(), 145);

    let expected_ratio = (total as f64 / raw as f64) as f32;
    assert!((state.overall_compression_ratio() - expected_ratio).abs() < 1e-4);

    let bounds = Rect::new(Vec2::new(0.0, 0.0), Vec2::new(820.0, 520.0));
    let layout = compute_delivery_summary_hud_layout(&state, bounds);
    assert_eq!(
        hit_test_delivery_summary_hud(&state, bounds, rect_center(layout.archive_bar_rect)),
        Some(HudHitTarget::ArchiveBar)
    );

    state.set_budget_bytes(total * 2);
    assert_eq!(state.budget_tier(), ArchiveBudgetTier::Comfortable);
    let ok_cmds = build_delivery_summary_hud_commands(&state, bounds);
    assert!(
        !ok_cmds
            .iter()
            .any(|cmd| matches!(cmd, Draw2dCommand::Line { .. }))
    );

    state.set_budget_bytes((total as f64 / 0.80) as u64);
    assert_eq!(state.budget_tier(), ArchiveBudgetTier::Elevated);

    state.set_budget_bytes((total as f64 / 0.95) as u64);
    assert_eq!(state.budget_tier(), ArchiveBudgetTier::Critical);

    state.set_budget_bytes(total.saturating_sub(100));
    assert_eq!(state.budget_tier(), ArchiveBudgetTier::Exceeded);

    let over_cmds = build_delivery_summary_hud_commands(&state, bounds);
    let bar = layout.archive_bar_rect;
    let bar_segments: Vec<Rect> = over_cmds
        .iter()
        .filter_map(|cmd| match cmd {
            Draw2dCommand::Rect { rect, .. } => {
                let inside_y = rect.origin.y >= bar.origin.y
                    && rect.origin.y + rect.size.y <= bar.origin.y + bar.size.y;
                let inside_x = rect.origin.x >= bar.origin.x - 0.5
                    && rect.origin.x + rect.size.x <= bar.origin.x + bar.size.x + 0.5;
                if inside_x && inside_y {
                    Some(*rect)
                } else {
                    None
                }
            }
            _ => None,
        })
        .collect();
    assert_eq!(bar_segments.len(), MAX_FORMAT_CARDS);

    let mut prev_right = bar.origin.x;
    for seg in &bar_segments {
        assert!(seg.origin.x >= prev_right - 0.5);
        assert!(seg.size.x >= 1.5);
        prev_right = seg.origin.x + seg.size.x;
    }

    let overflow_lines: Vec<f32> = over_cmds
        .iter()
        .filter_map(|cmd| match cmd {
            Draw2dCommand::Line { start, end, .. } => {
                assert!((start.x - end.x).abs() < 1e-3);
                assert!(start.y < bar.origin.y);
                assert!(end.y > bar.origin.y + bar.size.y);
                Some(start.x)
            }
            _ => None,
        })
        .collect();
    assert_eq!(overflow_lines.len(), 1);
    assert!(overflow_lines[0] >= bar.origin.x && overflow_lines[0] <= bar.origin.x + bar.size.x);

    state.set_budget_bytes(0);
    assert_eq!(state.budget_utilization(), 1.0);
    assert_eq!(state.budget_tier(), ArchiveBudgetTier::Exceeded);
}

#[test]
fn suite_empty_state_and_sanitized_bounds() {
    let empty = DeliverySummaryHudState::empty(DawThemeId::WarmAnalog);
    assert_eq!(empty.total_raw_bytes(), 0);
    assert_eq!(empty.total_archived_bytes(), 0);
    assert_eq!(empty.total_file_count(), 0);
    assert_eq!(empty.overall_compression_ratio(), 0.0);
    assert_eq!(empty.card_share(0), 0.0);
    assert_eq!(empty.check_counts(), (0, 0, 0, 0));
    assert_eq!(empty.overall_verdict(), DeliveryVerdict::InProgress);

    let mut empty_zero_budget = empty.clone();
    empty_zero_budget.set_budget_bytes(0);
    assert_eq!(empty_zero_budget.budget_utilization(), 0.0);
    assert_eq!(empty_zero_budget.budget_tier(), ArchiveBudgetTier::Comfortable);

    let bad_bounds = Rect::new(
        Vec2::new(f32::NAN, f32::NEG_INFINITY),
        Vec2::new(-5.0, f32::INFINITY),
    );
    let layout = compute_delivery_summary_hud_layout(&empty, bad_bounds);
    assert!(rect_is_finite(layout.root));
    assert!(layout.root.size.x >= 320.0);
    assert!(layout.root.size.y >= 300.0);

    let cmds = build_delivery_summary_hud_commands(&empty, bad_bounds);
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= DELIVERY_SUMMARY_HUD_MAX_PRIMITIVES);
    assert_all_primitives_finite(&cmds);

    let texts = collect_texts(&cmds);
    assert!(texts.contains(&COPY_EMPTY_FORMATS));
    assert!(texts.contains(&COPY_EMPTY_CHECKS));
    assert!(texts.contains(&COPY_SECTION_FORMATS));
    assert!(texts.contains(&COPY_SECTION_CHECKS));
    assert!(texts.contains(&COPY_SECTION_ARCHIVE));
    assert!(texts.contains(&COPY_FOOTER_HINT));

    assert!(hit_test_delivery_summary_hud(&empty, bad_bounds, Vec2::new(f32::NAN, 10.0)).is_none());
    assert!(hit_test_delivery_summary_hud(&empty, bad_bounds, Vec2::new(10.0, f32::INFINITY)).is_none());
    assert!(hit_test_delivery_summary_hud(&empty, bad_bounds, Vec2::new(-100.0, -100.0)).is_none());
}

#[test]
fn suite_copy_catalog_and_formatters_are_simplified_chinese() {
    assert!(UI_COPY_CATALOG.len() >= 48);
    let mut unique = BTreeSet::new();
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(unique.insert(*entry));
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
        assert!(entry.chars().any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch)));
        assert!(!entry.chars().any(|ch| TRADITIONAL_ONLY_CHARS.contains(&ch)));
    }

    for kind in ALL_FORMATS {
        assert!(unique.contains(format_category_label(kind)));
    }
    for kind in ALL_CHECKS {
        assert!(unique.contains(check_kind_label(kind)));
    }
    for status in ALL_STATUSES {
        assert!(unique.contains(check_status_label(status)));
    }
    for verdict in ALL_VERDICTS {
        assert!(unique.contains(delivery_verdict_label(verdict)));
    }
    for tier in ALL_TIERS {
        assert!(unique.contains(archive_tier_label(tier)));
    }
    for theme in DawThemeId::ALL {
        assert!(unique.contains(hud_theme_label(theme)));
    }

    assert_eq!(format_size_bytes(512), "512 字节");
    assert!(format_size_bytes(2048).contains("千字节"));
    assert!(format_size_bytes(5 * 1024 * 1024).contains("兆字节"));
    assert!(format_size_bytes(2 * 1024 * 1024 * 1024).contains("吉字节"));

    assert_eq!(format_ratio_percent(f32::NAN), "0%");
    assert_eq!(format_ratio_percent(f32::INFINITY), "0%");
    assert_eq!(format_ratio_percent(-0.5), "0%");
    assert_eq!(format_ratio_percent(0.625), "63%");
    assert_eq!(format_ratio_percent(15.0), "999%");

    assert_eq!(format_file_count(12), "12 个文件");
    assert_eq!(format_check_counter(5, 6), "5/6");

    let headline = format_budget_headline(1024, 2048, ArchiveBudgetTier::Comfortable);
    assert!(headline.contains(archive_tier_label(ArchiveBudgetTier::Comfortable)));

    let remain_detail = format_budget_detail(1024, 2048, 0.5, 12);
    assert!(remain_detail.contains(COPY_LABEL_REMAINING));
    assert!(remain_detail.contains("50%"));

    let over_detail = format_budget_detail(4096, 2048, 0.8, 12);
    assert!(over_detail.contains(COPY_LABEL_OVERFLOW));
    assert!(over_detail.contains("80%"));

    let summary = format_check_summary(4, 1, 1, 0);
    assert!(summary.contains(check_status_label(CheckStatus::Passed)));
    assert!(summary.contains(check_status_label(CheckStatus::Warning)));
    assert!(summary.contains(check_status_label(CheckStatus::Failed)));
    assert!(summary.contains(check_status_label(CheckStatus::Pending)));
}
