use unbound_ui::math::{Rect, Vec2};

use crate::views::delivery_summary_hud_ui::{
    ArchiveBudgetTier, CheckStatus, DELIVERY_SUMMARY_HUD_MAX_PRIMITIVES, DeliverySummaryHudPalette,
    DeliverySummaryHudState, DeliveryVerdict, HudHitTarget, MAX_FORMAT_CARDS,
    MAX_VERIFICATION_LIGHTS, UI_COPY_CATALOG, apply_delivery_summary_pointer,
    build_delivery_summary_hud_commands, compute_delivery_summary_hud_layout,
    hit_test_delivery_summary_hud,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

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

#[test]
fn all_four_themes_render_within_primitive_budget() {
    let bounds = Rect::new(Vec2::new(0.0, 0.0), Vec2::new(820.0, 520.0));
    for theme in DawThemeId::ALL {
        let mut state = DeliverySummaryHudState::sample_default();
        state.set_theme(theme);
        let cmds = build_delivery_summary_hud_commands(&state, bounds);
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= DELIVERY_SUMMARY_HUD_MAX_PRIMITIVES);
        let tokens = StudioThemeTokens::for_theme(theme);
        let palette = DeliverySummaryHudPalette::from_theme(theme);
        assert_eq!(palette.panel, tokens.surface.panel);
        assert_eq!(palette.card, tokens.surface.card);
        assert_eq!(palette.text_primary, tokens.text.primary);
    }
}

#[test]
fn primary_text_meets_wcag_contrast_across_all_themes() {
    for theme in DawThemeId::ALL {
        let palette = DeliverySummaryHudPalette::from_theme(theme);
        let min_ratio = theme.min_body_contrast_ratio();
        assert!(contrast_ratio(palette.text_primary, palette.panel) >= min_ratio);
        assert!(contrast_ratio(palette.text_primary, palette.card) >= min_ratio);
    }
}

#[test]
fn empty_state_renders_safely() {
    let state = DeliverySummaryHudState::empty(DawThemeId::Dark);
    assert_eq!(state.total_archived_bytes(), 0);
    assert_eq!(state.total_file_count(), 0);
    assert_eq!(state.overall_verdict(), DeliveryVerdict::InProgress);
    let bounds = Rect::new(Vec2::new(0.0, 0.0), Vec2::new(640.0, 420.0));
    let cmds = build_delivery_summary_hud_commands(&state, bounds);
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= DELIVERY_SUMMARY_HUD_MAX_PRIMITIVES);
}

#[test]
fn nan_and_zero_bounds_are_sanitized() {
    let state = DeliverySummaryHudState::sample_default();
    let bad_bounds = Rect::new(Vec2::new(f32::NAN, -10.0), Vec2::new(0.0, f32::INFINITY));
    let layout = compute_delivery_summary_hud_layout(&state, bad_bounds);
    assert!(layout.root.origin.x.is_finite());
    assert!(layout.root.size.x >= 320.0);
    assert!(layout.root.size.y >= 300.0);
    let cmds = build_delivery_summary_hud_commands(&state, bad_bounds);
    assert!(!cmds.is_empty());
    assert!(hit_test_delivery_summary_hud(&state, bad_bounds, Vec2::new(f32::NAN, 12.0)).is_none());
}

#[test]
fn card_shares_and_budget_tiers_behave_accurately() {
    let mut state = DeliverySummaryHudState::sample_default();
    assert_eq!(state.active_cards().len(), MAX_FORMAT_CARDS);
    assert_eq!(state.active_checks().len(), MAX_VERIFICATION_LIGHTS);
    let mut share_sum = 0.0_f32;
    for idx in 0..MAX_FORMAT_CARDS {
        share_sum += state.card_share(idx);
    }
    assert!((share_sum - 1.0).abs() < 0.01);

    let total = state.total_archived_bytes();
    state.set_budget_bytes(total * 2);
    assert_eq!(state.budget_tier(), ArchiveBudgetTier::Comfortable);
    state.set_budget_bytes((total as f64 / 0.80) as u64);
    assert_eq!(state.budget_tier(), ArchiveBudgetTier::Elevated);
    state.set_budget_bytes((total as f64 / 0.95) as u64);
    assert_eq!(state.budget_tier(), ArchiveBudgetTier::Critical);
    state.set_budget_bytes(total.saturating_sub(1));
    assert_eq!(state.budget_tier(), ArchiveBudgetTier::Exceeded);
}

#[test]
fn verification_verdict_aggregates_statuses() {
    let mut state = DeliverySummaryHudState::sample_default();
    assert_eq!(state.overall_verdict(), DeliveryVerdict::Caution);

    state.checks[1].status = CheckStatus::Passed;
    state.set_budget_bytes(state.total_archived_bytes() * 2);
    assert_eq!(state.overall_verdict(), DeliveryVerdict::Ready);

    state.checks[2].status = CheckStatus::Pending;
    assert_eq!(state.overall_verdict(), DeliveryVerdict::InProgress);

    state.checks[3].status = CheckStatus::Failed;
    assert_eq!(state.overall_verdict(), DeliveryVerdict::Blocked);
}

#[test]
fn pointer_hit_testing_selects_cards_and_cycles_themes() {
    let mut state = DeliverySummaryHudState::sample_default();
    let bounds = Rect::new(Vec2::new(0.0, 0.0), Vec2::new(820.0, 520.0));
    let layout = compute_delivery_summary_hud_layout(&state, bounds);

    let card_center = Vec2::new(
        layout.card_rects[2].origin.x + layout.card_rects[2].size.x * 0.5,
        layout.card_rects[2].origin.y + layout.card_rects[2].size.y * 0.5,
    );
    let hit = apply_delivery_summary_pointer(&mut state, bounds, card_center, true);
    assert_eq!(hit, Some(HudHitTarget::FormatCard(2)));
    assert_eq!(state.selected_card_index, Some(2));
    assert!(state.cards[2].selected);
    assert!(!state.cards[0].selected);

    let theme_center = Vec2::new(
        layout.theme_pill.origin.x + layout.theme_pill.size.x * 0.5,
        layout.theme_pill.origin.y + layout.theme_pill.size.y * 0.5,
    );
    let prev = state.active_theme;
    let theme_hit = apply_delivery_summary_pointer(&mut state, bounds, theme_center, true);
    assert_eq!(theme_hit, Some(HudHitTarget::ThemePill));
    assert_eq!(state.active_theme, prev.next());

    let bar_center = Vec2::new(
        layout.archive_bar_rect.origin.x + layout.archive_bar_rect.size.x * 0.5,
        layout.archive_bar_rect.origin.y + layout.archive_bar_rect.size.y * 0.5,
    );
    assert_eq!(
        hit_test_delivery_summary_hud(&state, bounds, bar_center),
        Some(HudHitTarget::ArchiveBar)
    );
}

#[test]
fn copy_catalog_is_complete_and_simplified_chinese() {
    assert!(UI_COPY_CATALOG.len() >= 40);
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
        assert!(entry.chars().any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch)));
    }
}
