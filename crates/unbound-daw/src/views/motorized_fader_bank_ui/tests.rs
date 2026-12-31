use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::motorized_fader_bank_ui::copy::{UI_COPY_CATALOG, format_fader_db_zh};
use crate::views::motorized_fader_bank_ui::render::build_fader_bank_commands;
use crate::views::motorized_fader_bank_ui::state::{
    FADER_14BIT_MAX, FADER_BANK_PRIMITIVE_BUDGET, FaderBankHitKind, default_demo_state,
    estimate_fader_bank_primitives, fader_14bit_to_norm, fader_norm_to_14bit,
    hit_test_fader_bank, layout_fader_bank_hit_rects,
};
use crate::views::studio_theme::DawThemeId;

fn has_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

fn is_token_color(color: Draw2dColor) -> bool {
    matches!(color, Draw2dColor::Token(_))
}

#[test]
fn budget_constant_matches_spec() {
    assert_eq!(FADER_BANK_PRIMITIVE_BUDGET, 1150);
}

#[test]
fn estimated_primitives_match_emitted_commands_exactly() {
    let mut state = default_demo_state();
    let bounds = (0.0, 0.0, 960.0, 420.0);

    let budget_demo = estimate_fader_bank_primitives(&state);
    let cmds_demo = build_fader_bank_commands(&state, bounds, DawThemeId::Dark);
    assert_eq!(budget_demo.estimated_primitives, cmds_demo.len());
    assert!(budget_demo.is_within_budget());

    state.show_target_ghost = false;
    for strip in &mut state.strips {
        strip.touch_locked = false;
        strip.feedback_pending = false;
    }
    let budget_min = estimate_fader_bank_primitives(&state);
    let cmds_min = build_fader_bank_commands(&state, bounds, DawThemeId::Light);
    assert_eq!(budget_min.estimated_primitives, cmds_min.len());
    assert!(budget_min.is_within_budget());

    state.show_target_ghost = true;
    for strip in &mut state.strips {
        strip.touch_locked = true;
        strip.feedback_pending = true;
    }
    let budget_max = estimate_fader_bank_primitives(&state);
    let cmds_max = build_fader_bank_commands(&state, bounds, DawThemeId::HighContrast);
    assert_eq!(budget_max.estimated_primitives, cmds_max.len());
    assert!(budget_max.is_within_budget());
}

#[test]
fn all_four_themes_render_within_budget_and_use_tokens_only() {
    let state = default_demo_state();
    let bounds = (16.0, 24.0, 1024.0, 460.0);

    for theme_id in DawThemeId::ALL {
        let cmds = build_fader_bank_commands(&state, bounds, theme_id);
        assert!(cmds.len() <= FADER_BANK_PRIMITIVE_BUDGET);
        for cmd in &cmds {
            match cmd {
                Draw2dCommand::Rect { fill, stroke, .. }
                | Draw2dCommand::RoundedRect { fill, stroke, .. }
                | Draw2dCommand::Circle { fill, stroke, .. } => {
                    assert!(is_token_color(*fill));
                    assert!(is_token_color(*stroke));
                }
                Draw2dCommand::Line { color, .. } | Draw2dCommand::Text { color, .. } => {
                    assert!(is_token_color(*color));
                }
                _ => {}
            }
        }
    }
}

#[test]
fn hit_rects_cover_all_strips_without_leaving_bounds() {
    let state = default_demo_state();
    let bounds = (10.0, 20.0, 960.0, 420.0);
    let rects = layout_fader_bank_hit_rects(&state, bounds);
    assert_eq!(rects.len(), 56);

    for rect in &rects {
        assert!(rect.w > 0.0);
        assert!(rect.h > 0.0);
        assert!(rect.x >= bounds.0 - 0.5);
        assert!(rect.y >= bounds.1 - 0.5);
        assert!(rect.x + rect.w <= bounds.0 + bounds.2 + 0.5);
        assert!(rect.y + rect.h <= bounds.1 + bounds.3 + 0.5);

        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.5;
        let hit = hit_test_fader_bank(&state, bounds, cx, cy);
        assert_eq!(hit, Some((rect.strip_index, rect.kind)));
    }

    let mute_count = rects
        .iter()
        .filter(|r| r.kind == FaderBankHitKind::MuteButton)
        .count();
    assert_eq!(mute_count, 8);
}

#[test]
fn fader_norm_conversions_clamp_safely() {
    assert_eq!(fader_14bit_to_norm(0), 0.0);
    assert_eq!(fader_14bit_to_norm(FADER_14BIT_MAX), 1.0);
    assert_eq!(fader_14bit_to_norm(u16::MAX), 1.0);
    assert_eq!(fader_norm_to_14bit(-0.5), 0);
    assert_eq!(fader_norm_to_14bit(1.5), FADER_14BIT_MAX);
    assert_eq!(fader_norm_to_14bit(f32::NAN), 0);
    assert_eq!(fader_norm_to_14bit(0.5), 8_192);
}

#[test]
fn copy_catalog_is_non_empty_and_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(has_cjk(entry));
    }
    let neg_inf = format_fader_db_zh(0);
    assert!(has_cjk(&neg_inf));
}
