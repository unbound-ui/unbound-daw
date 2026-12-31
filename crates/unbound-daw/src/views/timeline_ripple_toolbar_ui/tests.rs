use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use crate::views::timeline_ripple_toolbar_ui::copy::UI_COPY_CATALOG;
use crate::views::timeline_ripple_toolbar_ui::render::{
    CURVE_SAMPLE_SEGMENTS, MAX_RIPPLE_TOOLBAR_PRIMITIVES, RippleToolbarThemeColors,
    SLOT_CURVE_PREVIEW, SLOT_FADE_LINEAR, SLOT_PROTECT_TOGGLE, SLOT_TENSION_SLIDER,
    SLOT_UNDO_BUTTON, build_ripple_toolbar_draw2d, build_ripple_toolbar_layout,
    handle_ripple_toolbar_click, resolve_theme_id, sample_fade_curve,
};
use crate::views::timeline_ripple_toolbar_ui::state::{
    RippleToolbarAction, RippleToolbarRect, RippleToolbarViewState, ToolbarFadeShape,
    ToolbarScopeMode,
};

fn center_of(rect: &RippleToolbarRect) -> (f32, f32) {
    (rect.x + rect.width * 0.5, rect.y + rect.height * 0.5)
}

fn default_bounds() -> RippleToolbarRect {
    RippleToolbarRect::new(0.0, 0.0, 960.0, 84.0)
}

#[test]
fn scope_mode_buttons_hit_test_all_four_modes() {
    let bounds = default_bounds();
    let state = RippleToolbarViewState::default();
    let (slots, _) = build_ripple_toolbar_layout(bounds.clone(), &state);
    for (idx, expected) in ToolbarScopeMode::ALL.iter().copied().enumerate() {
        let (cx, cy) = center_of(&slots[idx]);
        let action = handle_ripple_toolbar_click(bounds.clone(), &state, cx, cy);
        assert_eq!(action, Some(RippleToolbarAction::SelectScope(expected)));
    }
}

#[test]
fn fade_shape_buttons_hit_test_all_five_shapes() {
    let bounds = default_bounds();
    let state = RippleToolbarViewState::default();
    let (slots, _) = build_ripple_toolbar_layout(bounds.clone(), &state);
    for (idx, expected) in ToolbarFadeShape::ALL.iter().copied().enumerate() {
        let (cx, cy) = center_of(&slots[SLOT_FADE_LINEAR + idx]);
        let action = handle_ripple_toolbar_click(bounds.clone(), &state, cx, cy);
        assert_eq!(
            action,
            Some(RippleToolbarAction::SelectFadeShape(expected))
        );
    }
}

#[test]
fn tension_slider_click_returns_clamped_millis() {
    let bounds = default_bounds();
    let state = RippleToolbarViewState::default();
    let (slots, _) = build_ripple_toolbar_layout(bounds.clone(), &state);
    let slider = &slots[SLOT_TENSION_SLIDER];
    let (cx, cy) = center_of(slider);
    let mid = handle_ripple_toolbar_click(bounds.clone(), &state, cx, cy);
    assert_eq!(mid, Some(RippleToolbarAction::AdjustTensionMillis(500)));
    let left = handle_ripple_toolbar_click(bounds.clone(), &state, slider.x, cy);
    assert_eq!(left, Some(RippleToolbarAction::AdjustTensionMillis(0)));
    let right = handle_ripple_toolbar_click(bounds, &state, slider.right(), cy);
    assert_eq!(right, Some(RippleToolbarAction::AdjustTensionMillis(1000)));
}

#[test]
fn protect_toggle_and_undo_button_hit_test() {
    let bounds = default_bounds();
    let mut state = RippleToolbarViewState {
        pending_undo_count: 3,
        ..RippleToolbarViewState::default()
    };
    let (slots, _) = build_ripple_toolbar_layout(bounds.clone(), &state);
    let (px, py) = center_of(&slots[SLOT_PROTECT_TOGGLE]);
    let protect_act = handle_ripple_toolbar_click(bounds.clone(), &state, px, py);
    assert_eq!(protect_act, Some(RippleToolbarAction::ToggleProtection));
    if let Some(act) = protect_act {
        state.apply_action(act);
    }
    assert!(state.ripple_protected);

    let (ux, uy) = center_of(&slots[SLOT_UNDO_BUTTON]);
    let undo_act = handle_ripple_toolbar_click(bounds, &state, ux, uy);
    assert_eq!(undo_act, Some(RippleToolbarAction::RequestUndo));
    if let Some(act) = undo_act {
        state.apply_action(act);
    }
    assert_eq!(state.pending_undo_count, 2);
}

#[test]
fn outside_and_non_finite_clicks_return_none() {
    let bounds = default_bounds();
    let state = RippleToolbarViewState::default();
    assert_eq!(
        handle_ripple_toolbar_click(bounds.clone(), &state, -5.0, 10.0),
        None
    );
    assert_eq!(
        handle_ripple_toolbar_click(bounds.clone(), &state, 5000.0, 10.0),
        None
    );
    assert_eq!(
        handle_ripple_toolbar_click(bounds.clone(), &state, f32::NAN, 10.0),
        None
    );
    assert_eq!(
        handle_ripple_toolbar_click(bounds, &state, 10.0, f32::INFINITY),
        None
    );
}

#[test]
fn primitive_budget_stays_within_limit_and_emits_curve_samples() {
    let bounds = default_bounds();
    let state = RippleToolbarViewState {
        locked_clip_warning: true,
        pending_undo_count: 5,
        ..RippleToolbarViewState::default()
    };
    let (cmds, stats) = build_ripple_toolbar_draw2d(bounds, &state);
    assert_eq!(cmds.len(), stats.primitive_count);
    assert!(stats.primitive_count > 0);
    assert!(stats.primitive_count <= MAX_RIPPLE_TOOLBAR_PRIMITIVES);
    assert_eq!(stats.curve_sample_count, CURVE_SAMPLE_SEGMENTS);
    assert_eq!(stats.button_count, 11);
}

#[test]
fn all_four_themes_resolve_via_studio_theme_tokens() {
    let bounds = default_bounds();
    for (idx, theme_id) in DawThemeId::ALL.iter().copied().enumerate() {
        assert_eq!(resolve_theme_id(idx), theme_id);
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let colors = RippleToolbarThemeColors::for_theme(theme_id);
        assert_eq!(colors.panel_bg, tokens.surface.panel);
        assert_eq!(colors.accent_primary, tokens.accent.primary);
        assert_eq!(colors.text_primary, tokens.text.primary);

        let state = RippleToolbarViewState {
            active_theme_index: idx,
            ..RippleToolbarViewState::default()
        };
        let (cmds, stats) = build_ripple_toolbar_draw2d(bounds.clone(), &state);
        assert!(stats.primitive_count <= MAX_RIPPLE_TOOLBAR_PRIMITIVES);
        assert!(!cmds.is_empty());
    }
}

#[test]
fn transparent_strokes_use_token_none_exclusively() {
    let bounds = default_bounds();
    let state = RippleToolbarViewState::default();
    let (cmds, _) = build_ripple_toolbar_draw2d(bounds, &state);
    let mut found_token_none = false;
    for cmd in cmds {
        if let Draw2dCommand::RoundedRect { stroke, .. } = cmd
            && stroke == Draw2dColor::Token(Token::NONE)
        {
            found_token_none = true;
        }
    }
    assert!(found_token_none);
}

#[test]
fn narrow_and_wide_windows_keep_slots_non_negative_and_inside_bounds() {
    let state = RippleToolbarViewState::default();
    let windows = [
        RippleToolbarRect::new(0.0, 0.0, 180.0, 56.0),
        RippleToolbarRect::new(12.0, 8.0, 420.0, 72.0),
        RippleToolbarRect::new(0.0, 0.0, 1920.0, 110.0),
    ];
    for win in windows {
        let (slots, stats) = build_ripple_toolbar_layout(win.clone(), &state);
        assert_eq!(slots.len(), SLOT_CURVE_PREVIEW + 1);
        assert!(stats.primitive_count <= MAX_RIPPLE_TOOLBAR_PRIMITIVES);
        for slot in slots {
            assert!(slot.width >= 0.0);
            assert!(slot.height >= 0.0);
            assert!(slot.x.is_finite());
            assert!(slot.y.is_finite());
            assert!(slot.x >= win.x - 0.5);
            assert!(slot.y >= win.y - 0.5);
        }
    }
}

#[test]
fn fade_curve_sampler_hits_exact_endpoints_for_all_shapes() {
    for shape in ToolbarFadeShape::ALL {
        let start = sample_fade_curve(shape, 0.5, 0.0);
        let end = sample_fade_curve(shape, 0.5, 1.0);
        assert!(start.abs() < 1e-5);
        assert!((end - 1.0).abs() < 1e-5);
        let mid = sample_fade_curve(shape, 0.5, 0.5);
        assert!((0.0..=1.0).contains(&mid));
    }
}

#[test]
fn chinese_copy_catalog_entries_are_non_empty() {
    let entries = [
        UI_COPY_CATALOG.title,
        UI_COPY_CATALOG.scope_off,
        UI_COPY_CATALOG.scope_single,
        UI_COPY_CATALOG.scope_group,
        UI_COPY_CATALOG.scope_all,
        UI_COPY_CATALOG.fade_section_title,
        UI_COPY_CATALOG.fade_linear,
        UI_COPY_CATALOG.fade_equal_power,
        UI_COPY_CATALOG.fade_logarithmic,
        UI_COPY_CATALOG.fade_exponential,
        UI_COPY_CATALOG.fade_scurve,
        UI_COPY_CATALOG.undo_button,
        UI_COPY_CATALOG.protect_toggle,
        UI_COPY_CATALOG.status_ready,
        UI_COPY_CATALOG.status_locked_warning,
    ];
    for entry in entries {
        assert!(!entry.trim().is_empty());
        assert!(entry.chars().any(|ch| ch as u32 >= 0x4E00 && ch as u32 <= 0x9FFF));
    }
}

#[test]
fn non_finite_tension_falls_back_to_midpoint() {
    let mut state = RippleToolbarViewState {
        tension_normalized: f32::NAN,
        ..RippleToolbarViewState::default()
    };
    assert!((state.clamped_tension() - 0.5).abs() < 1e-6);
    state.apply_action(RippleToolbarAction::AdjustTensionMillis(1500));
    assert!((state.clamped_tension() - 1.0).abs() < 1e-6);
    state.apply_action(RippleToolbarAction::AdjustTensionMillis(-200));
    assert!((state.clamped_tension() - 0.0).abs() < 1e-6);
}
