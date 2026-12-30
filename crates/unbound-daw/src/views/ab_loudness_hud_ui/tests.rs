use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

use super::*;

#[test]
fn all_four_themes_render_distinctly_within_budget() {
    let state = AbLoudnessHudState::default();
    let mut first_cmds = None;
    let mut distinct_count = 0usize;

    for theme_id in DawThemeId::ALL {
        let mut cmds = Vec::new();
        let stats = AbLoudnessHudView::render_with_stats(
            &mut cmds,
            Rect::new(0.0, 0.0, 960.0, 560.0),
            StudioThemeTokens::for_theme(theme_id),
            &state,
        );
        assert!(stats.total_primitives > 40);
        assert!(stats.total_primitives <= AB_LOUDNESS_HUD_MAX_PRIMITIVES);
        assert_eq!(cmds.len(), stats.total_primitives);

        if let Some(prev) = &first_cmds {
            if prev != &cmds {
                distinct_count += 1;
            }
        } else {
            first_cmds = Some(cmds);
        }
    }

    assert_eq!(distinct_count, 3);
}

#[test]
fn responsive_viewports_stay_within_primitive_budget() {
    let state = AbLoudnessHudState::default();
    for (w, h) in [(640.0_f32, 460.0_f32), (1280.0, 720.0), (2560.0, 1440.0)] {
        let cmds = build_ab_loudness_hud_commands(&state, Vec2::new(w, h), DawThemeId::Dark);
        assert!(cmds.len() > 40);
        assert!(cmds.len() <= AB_LOUDNESS_HUD_MAX_PRIMITIVES);
    }
}

#[test]
fn delta_table_computes_exact_b_minus_a_and_severity() {
    let state = AbLoudnessHudState::default();
    let rows = state.delta_rows();
    assert_eq!(rows.len(), AB_COMPARISON_ROW_COUNT);

    let integrated = rows[0];
    assert_eq!(integrated.kind, AbComparisonRowKind::Integrated);
    assert!((integrated.delta_b_minus_a - (-2.6)).abs() < 0.001);
    assert_eq!(integrated.severity, DeltaSeverity::LargeOffset);

    let lra = rows[4];
    assert_eq!(lra.kind, AbComparisonRowKind::LoudnessRange);
    assert!((lra.delta_b_minus_a - 1.4).abs() < 0.001);
    assert_eq!(lra.severity, DeltaSeverity::MildDrift);

    assert_eq!(DeltaSeverity::from_delta(0.2), DeltaSeverity::Aligned);
    assert_eq!(DeltaSeverity::from_delta(-0.5), DeltaSeverity::Aligned);
    assert_eq!(DeltaSeverity::from_delta(1.5), DeltaSeverity::MildDrift);
    assert_eq!(DeltaSeverity::from_delta(-2.1), DeltaSeverity::LargeOffset);
    assert_eq!(DeltaSeverity::from_delta(f32::NAN), DeltaSeverity::Aligned);
}

#[test]
fn compensation_gain_respects_slot_mode_clamp_and_bypass() {
    let mut state = AbLoudnessHudState::default();
    assert!((state.effective_compensation_gain_db() - 0.0).abs() < 0.001);

    apply_ab_loudness_hud_action(&mut state, AbLoudnessHudAction::SelectSlot(AbSlot::SlotB));
    assert!((state.effective_compensation_gain_db() - 2.6).abs() < 0.001);
    assert!(!state.is_compensation_clamped());

    apply_ab_loudness_hud_action(&mut state, AbLoudnessHudAction::SetManualOffsetDb(11.0));
    assert!((state.effective_compensation_gain_db() - 12.0).abs() < 0.001);
    assert!(state.is_compensation_clamped());

    apply_ab_loudness_hud_action(&mut state, AbLoudnessHudAction::SetMatchEnabled(false));
    assert!((state.effective_compensation_gain_db() - 0.0).abs() < 0.001);
    assert!(!state.is_compensation_clamped());

    apply_ab_loudness_hud_action(&mut state, AbLoudnessHudAction::ToggleMatch);
    assert!(state.match_enabled);

    state.match_mode = LoudnessMatchMode::Bypassed;
    assert!((state.effective_compensation_gain_db() - 0.0).abs() < 0.001);
}

#[test]
fn hit_test_covers_all_buttons_rows_and_misses_outside() {
    let viewport = Vec2::new(960.0, 560.0);
    let layout = AbLoudnessHudLayout::compute(normalize_viewport(viewport));
    let center = |r: Rect| Vec2::new(r.origin.x + r.size.x * 0.5, r.origin.y + r.size.y * 0.5);

    assert_eq!(
        hit_test(&layout, center(layout.slot_a_btn_rect)),
        Some(AbLoudnessHudHitTarget::SlotA)
    );
    assert_eq!(
        hit_test(&layout, center(layout.slot_b_btn_rect)),
        Some(AbLoudnessHudHitTarget::SlotB)
    );
    assert_eq!(
        hit_test(&layout, center(layout.match_toggle_btn_rect)),
        Some(AbLoudnessHudHitTarget::MatchToggle)
    );
    assert_eq!(
        hit_test(&layout, center(layout.bypass_btn_rect)),
        Some(AbLoudnessHudHitTarget::BypassToggle)
    );
    assert_eq!(
        hit_test(&layout, center(layout.reset_btn_rect)),
        Some(AbLoudnessHudHitTarget::Reset)
    );

    for (idx, row_rect) in layout.row_rects.iter().enumerate() {
        assert_eq!(
            hit_test(&layout, center(*row_rect)),
            Some(AbLoudnessHudHitTarget::Row(idx))
        );
    }

    assert_eq!(hit_test(&layout, Vec2::new(-5.0, -5.0)), None);
    assert_eq!(hit_test(&layout, Vec2::new(2000.0, 2000.0)), None);
}

#[test]
fn pointer_clicks_mutate_state_correctly() {
    let viewport = Vec2::new(960.0, 560.0);
    let layout = AbLoudnessHudLayout::compute(normalize_viewport(viewport));
    let center = |r: Rect| Vec2::new(r.origin.x + r.size.x * 0.5, r.origin.y + r.size.y * 0.5);
    let mut state = AbLoudnessHudState::default();

    assert_eq!(
        handle_pointer_click(&mut state, viewport, center(layout.slot_b_btn_rect)),
        Some(AbLoudnessHudHitTarget::SlotB)
    );
    assert_eq!(state.active_slot, AbSlot::SlotB);

    assert_eq!(
        handle_pointer_click(&mut state, viewport, center(layout.row_rects[3])),
        Some(AbLoudnessHudHitTarget::Row(3))
    );
    assert_eq!(state.selected_row, Some(3));

    assert_eq!(
        handle_pointer_click(&mut state, viewport, center(layout.match_toggle_btn_rect)),
        Some(AbLoudnessHudHitTarget::MatchToggle)
    );
    assert!(!state.match_enabled);

    assert_eq!(
        handle_pointer_click(&mut state, viewport, center(layout.reset_btn_rect)),
        Some(AbLoudnessHudHitTarget::Reset)
    );
    assert_eq!(state.selected_row, Some(0));
    assert!((state.manual_offset_db - 0.0).abs() < 0.001);
    assert!(state.last_action_count >= 4);
}

#[test]
fn copy_catalog_is_non_empty_and_simplified_chinese_only() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(entry.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)));
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn source_files_respect_zero_redline_rules() {
    let sources = [
        ("copy.rs", include_str!("copy.rs")),
        ("mod.rs", include_str!("mod.rs")),
        ("tests.rs", include_str!("tests.rs")),
    ];

    let forbidden = [
        ["/", "/"].concat(),
        ["/", "*"].concat(),
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap"].concat(),
        ["ex", "pect"].concat(),
        ["pa", "nic!"].concat(),
        ["Draw2dColor", "::", "Rgba"].concat(),
    ];

    for (name, content) in sources {
        for pattern in &forbidden {
            assert!(
                !content.contains(pattern.as_str()),
                "{name} contains forbidden pattern {pattern}"
            );
        }
    }
}
