#[path = "../src/views/ab_loudness_hud_ui/mod.rs"]
pub mod ab_loudness_hud_ui_root;

mod views {
    pub mod studio_theme {
        pub use unbound_daw::views::studio_theme::palette;
        pub use unbound_daw::views::studio_theme::ssot;
    }

    pub use crate::ab_loudness_hud_ui_root as ab_loudness_hud_ui;
}

use unbound_daw::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::ab_loudness_hud_ui::copy::{
    COPY_BTN_BYPASS, COPY_BTN_RESET, COPY_BTN_SWITCH_A, COPY_BTN_SWITCH_B, COPY_PANEL_TITLE,
    COPY_SECTION_COMPENSATION, COPY_SECTION_CONTROLS, COPY_SECTION_TABLE, UI_COPY_CATALOG,
    active_slot_label, compensation_status_label, format_loudness_value, format_range_value,
    format_signed_value, match_mode_label, match_toggle_label, row_kind_label, severity_label,
};
use crate::views::ab_loudness_hud_ui::{
    AB_COMPARISON_ROW_COUNT, AB_LOUDNESS_HUD_MAX_PRIMITIVES, ALIGNED_DELTA_THRESHOLD_DB,
    AbComparisonRowKind, AbLoudnessHudAction, AbLoudnessHudColors, AbLoudnessHudHitTarget,
    AbLoudnessHudLayout, AbLoudnessHudState, AbLoudnessHudView, AbMeasurementSnapshot, AbSlot,
    DEFAULT_MAX_COMPENSATION_DB, DeltaSeverity, LoudnessMatchMode, MILD_DELTA_THRESHOLD_DB,
    apply_ab_loudness_hud_action, build_ab_loudness_hud_commands, handle_hit, handle_pointer_click,
    hit_test, hit_test_viewport, normalize_viewport,
};

const TRADITIONAL_ONLY_CHARS: [char; 16] = [
    '網', '塊', '異', '數', '獨', '項', '體', '點', '換', '設', '預', '對', '調', '軌', '聲', '響',
];

fn rect_center(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

fn assert_approx(actual: f32, target: f32, tol: f32) {
    assert!(
        (actual - target).abs() <= tol,
        "target {target}, got {actual} (tol {tol})"
    );
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    if a.size.x <= 0.0 || a.size.y <= 0.0 || b.size.x <= 0.0 || b.size.y <= 0.0 {
        return false;
    }
    let eps = 0.05_f32;
    a.origin.x + eps < b.origin.x + b.size.x
        && a.origin.x + a.size.x - eps > b.origin.x
        && a.origin.y + eps < b.origin.y + b.size.y
        && a.origin.y + a.size.y - eps > b.origin.y
}

fn rect_contained_in(inner: Rect, outer: Rect) -> bool {
    let tol = 0.5_f32;
    inner.origin.x >= outer.origin.x - tol
        && inner.origin.y >= outer.origin.y - tol
        && inner.origin.x + inner.size.x <= outer.origin.x + outer.size.x + tol
        && inner.origin.y + inner.size.y <= outer.origin.y + outer.size.y + tol
}

#[test]
fn four_themes_match_studio_tokens_and_render_pairwise_distinct() {
    let state = AbLoudnessHudState::default();
    let mut rendered = Vec::with_capacity(DawThemeId::ALL.len());

    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let colors = AbLoudnessHudColors::for_theme(theme_id);
        assert_eq!(colors.theme_id, tokens.id);
        assert_eq!(colors.canvas_bg, tokens.surface.canvas);
        assert_eq!(colors.panel_bg, tokens.surface.panel);
        assert_eq!(colors.card_bg, tokens.surface.card);
        assert_eq!(colors.border_subtle, tokens.border.subtle);
        assert_eq!(colors.border_strong, tokens.border.strong);
        assert_eq!(colors.divider, tokens.border.divider);
        assert_eq!(colors.text_primary, tokens.text.primary);
        assert_eq!(colors.text_secondary, tokens.text.secondary);
        assert_eq!(colors.text_disabled, tokens.text.disabled);
        assert_eq!(colors.text_on_accent, tokens.text.on_accent);
        assert_eq!(colors.accent_primary, tokens.accent.primary);
        assert_eq!(colors.accent_soft, tokens.accent.soft);
        assert_eq!(colors.meter_track, tokens.acoustic_meter.track_bg);
        assert_eq!(colors.meter_off, tokens.acoustic_meter.segment_off);
        assert_eq!(colors.meter_green, tokens.acoustic_meter.green);
        assert_eq!(colors.meter_yellow, tokens.acoustic_meter.yellow);
        assert_eq!(colors.meter_red, tokens.acoustic_meter.red);
        assert_eq!(colors.status_success, tokens.status.success);
        assert_eq!(colors.status_warning, tokens.status.warning);
        assert_eq!(colors.status_error, tokens.status.error);
        assert_eq!(colors.lcd_bg, tokens.lcd.background);
        assert_eq!(colors.lcd_digits, tokens.lcd.primary_digits);

        let mut cmds = Vec::new();
        let stats = AbLoudnessHudView::render_with_stats(
            &mut cmds,
            Rect::new(0.0, 0.0, 960.0, 560.0),
            tokens,
            &state,
        );
        assert_eq!(cmds.len(), stats.total_primitives);
        assert!(stats.total_primitives > 40);
        assert!(stats.total_primitives <= AB_LOUDNESS_HUD_MAX_PRIMITIVES);
        assert!(stats.header_primitives > 0);
        assert!(stats.table_primitives > 0);
        assert!(stats.compensation_primitives > 0);
        assert!(stats.controls_primitives > 0);
        assert_eq!(
            stats.total_primitives,
            1 + stats.header_primitives
                + stats.table_primitives
                + stats.compensation_primitives
                + stats.controls_primitives
        );
        rendered.push(cmds);
    }

    for i in 0..rendered.len() {
        for j in (i + 1)..rendered.len() {
            assert_ne!(rendered[i], rendered[j]);
        }
    }
}

#[test]
fn responsive_viewports_normalize_and_stay_within_budget() {
    let state = AbLoudnessHudState::default();
    let viewports = [
        (320.0_f32, 200.0_f32, 640.0_f32, 460.0_f32),
        (640.0, 460.0, 640.0, 460.0),
        (960.0, 560.0, 960.0, 560.0),
        (1280.0, 720.0, 1280.0, 720.0),
        (1920.0, 1080.0, 1920.0, 1080.0),
        (2560.0, 1440.0, 2560.0, 1440.0),
    ];

    for (w, h, exp_w, exp_h) in viewports {
        let normalized = normalize_viewport(Vec2::new(w, h));
        assert_approx(normalized.origin.x, 0.0, 0.001);
        assert_approx(normalized.origin.y, 0.0, 0.001);
        assert_approx(normalized.size.x, exp_w, 0.001);
        assert_approx(normalized.size.y, exp_h, 0.001);

        let cmds = build_ab_loudness_hud_commands(&state, Vec2::new(w, h), DawThemeId::Dark);
        assert!(cmds.len() > 40);
        assert!(cmds.len() <= AB_LOUDNESS_HUD_MAX_PRIMITIVES);
    }
}

#[test]
fn delta_rows_severity_thresholds_and_non_finite_sanitization() {
    let state = AbLoudnessHudState::default();
    let rows = state.delta_rows();
    assert_eq!(rows.len(), AB_COMPARISON_ROW_COUNT);

    let want_kinds = AbComparisonRowKind::ALL;
    for (idx, row) in rows.iter().enumerate() {
        assert_eq!(row.kind, want_kinds[idx]);
        let a = state.slot_a.value_for(row.kind);
        let b = state.slot_b.value_for(row.kind);
        assert_approx(row.slot_a_value, a, 0.001);
        assert_approx(row.slot_b_value, b, 0.001);
        assert_approx(row.delta_b_minus_a, b - a, 0.001);
        assert_eq!(row.severity, DeltaSeverity::from_delta(b - a));
    }

    assert_eq!(state.overall_delta_severity(), DeltaSeverity::LargeOffset);

    assert_eq!(DeltaSeverity::from_delta(0.0), DeltaSeverity::Aligned);
    assert_eq!(
        DeltaSeverity::from_delta(ALIGNED_DELTA_THRESHOLD_DB),
        DeltaSeverity::Aligned
    );
    assert_eq!(
        DeltaSeverity::from_delta(-ALIGNED_DELTA_THRESHOLD_DB),
        DeltaSeverity::Aligned
    );
    assert_eq!(
        DeltaSeverity::from_delta(ALIGNED_DELTA_THRESHOLD_DB + 0.01),
        DeltaSeverity::MildDrift
    );
    assert_eq!(
        DeltaSeverity::from_delta(-MILD_DELTA_THRESHOLD_DB),
        DeltaSeverity::MildDrift
    );
    assert_eq!(
        DeltaSeverity::from_delta(MILD_DELTA_THRESHOLD_DB + 0.01),
        DeltaSeverity::LargeOffset
    );
    assert_eq!(
        DeltaSeverity::from_delta(-MILD_DELTA_THRESHOLD_DB - 0.01),
        DeltaSeverity::LargeOffset
    );
    assert_eq!(DeltaSeverity::from_delta(f32::NAN), DeltaSeverity::Aligned);
    assert_eq!(
        DeltaSeverity::from_delta(f32::INFINITY),
        DeltaSeverity::Aligned
    );
    assert_eq!(
        DeltaSeverity::from_delta(f32::NEG_INFINITY),
        DeltaSeverity::Aligned
    );

    let mut dirty = state;
    dirty.slot_a = AbMeasurementSnapshot {
        integrated_lufs: f32::NAN,
        short_term_lufs: f32::INFINITY,
        momentary_lufs: -15.0,
        true_peak_dbtp: -1.0,
        loudness_range_lu: 5.0,
        crest_factor_db: 10.0,
    };
    dirty.slot_b = AbMeasurementSnapshot {
        integrated_lufs: -14.8,
        short_term_lufs: f32::NEG_INFINITY,
        momentary_lufs: f32::NAN,
        true_peak_dbtp: -1.2,
        loudness_range_lu: 5.2,
        crest_factor_db: 10.1,
    };
    let dirty_rows = dirty.delta_rows();
    for row in dirty_rows {
        assert!(row.slot_a_value.is_finite());
        assert!(row.slot_b_value.is_finite());
        assert!(row.delta_b_minus_a.is_finite());
    }
    assert_approx(dirty_rows[0].slot_a_value, 0.0, 0.001);
    assert_approx(dirty_rows[0].delta_b_minus_a, -14.8, 0.001);
    assert_eq!(dirty.overall_delta_severity(), DeltaSeverity::LargeOffset);
}

#[test]
fn compensation_gain_modes_clamping_limits_and_bypass() {
    let mut state = AbLoudnessHudState::default();
    assert_approx(state.raw_compensation_gain_db(), 0.0, 0.001);
    assert_approx(state.effective_compensation_gain_db(), 0.0, 0.001);
    assert!(!state.is_compensation_clamped());
    assert_approx(state.compensation_bar_ratio(), 0.5, 0.001);

    apply_ab_loudness_hud_action(&mut state, AbLoudnessHudAction::SelectSlot(AbSlot::SlotB));
    assert_approx(state.raw_compensation_gain_db(), 2.6, 0.001);
    assert_approx(state.effective_compensation_gain_db(), 2.6, 0.001);
    assert!(!state.is_compensation_clamped());
    assert!(state.compensation_bar_ratio() > 0.5);

    apply_ab_loudness_hud_action(&mut state, AbLoudnessHudAction::SetManualOffsetDb(11.0));
    assert_approx(state.manual_offset_db, 11.0, 0.001);
    assert_approx(state.raw_compensation_gain_db(), 13.6, 0.001);
    assert_approx(
        state.effective_compensation_gain_db(),
        DEFAULT_MAX_COMPENSATION_DB,
        0.001,
    );
    assert!(state.is_compensation_clamped());
    assert_approx(state.compensation_bar_ratio(), 1.0, 0.001);

    apply_ab_loudness_hud_action(&mut state, AbLoudnessHudAction::SetManualOffsetDb(-25.0));
    assert_approx(state.manual_offset_db, -DEFAULT_MAX_COMPENSATION_DB, 0.001);
    assert_approx(state.raw_compensation_gain_db(), -9.4, 0.001);
    assert_approx(state.effective_compensation_gain_db(), -9.4, 0.001);
    assert!(!state.is_compensation_clamped());

    apply_ab_loudness_hud_action(&mut state, AbLoudnessHudAction::SetManualOffsetDb(f32::NAN));
    assert_approx(state.manual_offset_db, 0.0, 0.001);

    state.max_compensation_db = 0.5;
    assert_approx(
        state.safe_max_compensation_db(),
        DEFAULT_MAX_COMPENSATION_DB,
        0.001,
    );
    state.max_compensation_db = f32::NAN;
    assert_approx(
        state.safe_max_compensation_db(),
        DEFAULT_MAX_COMPENSATION_DB,
        0.001,
    );
    state.max_compensation_db = 6.0;
    assert_approx(state.safe_max_compensation_db(), 6.0, 0.001);
    apply_ab_loudness_hud_action(&mut state, AbLoudnessHudAction::SetManualOffsetDb(-6.0));
    assert_approx(state.effective_compensation_gain_db(), -3.4, 0.001);

    state.slot_a.integrated_lufs = -10.0;
    state.slot_b.integrated_lufs = -22.0;
    state.manual_offset_db = 0.0;
    state.match_mode = LoudnessMatchMode::LockedA;
    assert_approx(state.raw_compensation_gain_db(), 12.0, 0.001);
    assert_approx(state.effective_compensation_gain_db(), 6.0, 0.001);
    assert!(state.is_compensation_clamped());
    assert_approx(state.compensation_bar_ratio(), 1.0, 0.001);

    state.match_mode = LoudnessMatchMode::LockedB;
    assert_approx(state.raw_compensation_gain_db(), -12.0, 0.001);
    assert_approx(state.effective_compensation_gain_db(), -6.0, 0.001);
    assert!(state.is_compensation_clamped());
    assert_approx(state.compensation_bar_ratio(), 0.0, 0.001);

    apply_ab_loudness_hud_action(&mut state, AbLoudnessHudAction::SetMatchEnabled(false));
    assert_approx(state.effective_compensation_gain_db(), 0.0, 0.001);
    assert!(!state.is_compensation_clamped());
    assert_approx(state.compensation_bar_ratio(), 0.5, 0.001);

    state.match_mode = LoudnessMatchMode::Bypassed;
    assert_approx(state.raw_compensation_gain_db(), 0.0, 0.001);
    assert_approx(state.effective_compensation_gain_db(), 0.0, 0.001);
    assert!(!state.is_compensation_clamped());

    apply_ab_loudness_hud_action(&mut state, AbLoudnessHudAction::ToggleMatch);
    assert!(state.match_enabled);
    assert_eq!(state.match_mode, LoudnessMatchMode::Matched);

    state.match_mode = LoudnessMatchMode::Bypassed;
    state.match_enabled = false;
    apply_ab_loudness_hud_action(&mut state, AbLoudnessHudAction::SetMatchEnabled(true));
    assert!(state.match_enabled);
    assert_eq!(state.match_mode, LoudnessMatchMode::Matched);
}

#[test]
fn layout_hit_test_and_pointer_click_state_transitions() {
    let viewport = Vec2::new(960.0, 560.0);
    let layout = AbLoudnessHudLayout::compute(normalize_viewport(viewport));
    let buttons = [
        (layout.slot_a_btn_rect, AbLoudnessHudHitTarget::SlotA),
        (layout.slot_b_btn_rect, AbLoudnessHudHitTarget::SlotB),
        (
            layout.match_toggle_btn_rect,
            AbLoudnessHudHitTarget::MatchToggle,
        ),
        (layout.bypass_btn_rect, AbLoudnessHudHitTarget::BypassToggle),
        (layout.reset_btn_rect, AbLoudnessHudHitTarget::Reset),
    ];

    for (rect, target) in buttons {
        assert!(rect_contained_in(rect, layout.root_rect));
        assert_eq!(hit_test(&layout, rect_center(rect)), Some(target));
        assert_eq!(
            hit_test_viewport(viewport, rect_center(rect)),
            Some(target)
        );
    }

    for i in 0..buttons.len() {
        for j in (i + 1)..buttons.len() {
            assert!(!rects_overlap(buttons[i].0, buttons[j].0));
        }
    }

    for (idx, row_rect) in layout.row_rects.iter().enumerate() {
        assert!(rect_contained_in(*row_rect, layout.table_rect));
        assert_eq!(
            hit_test(&layout, rect_center(*row_rect)),
            Some(AbLoudnessHudHitTarget::Row(idx))
        );
    }
    for i in 0..layout.row_rects.len() {
        for j in (i + 1)..layout.row_rects.len() {
            assert!(!rects_overlap(layout.row_rects[i], layout.row_rects[j]));
        }
    }

    let mut state = AbLoudnessHudState::default();
    let initial_count = state.last_action_count;
    assert_eq!(
        handle_pointer_click(&mut state, viewport, Vec2::new(-10.0, -10.0)),
        None
    );
    assert_eq!(
        handle_pointer_click(&mut state, viewport, Vec2::new(2000.0, 2000.0)),
        None
    );
    assert_eq!(state.last_action_count, initial_count);

    assert_eq!(
        handle_pointer_click(&mut state, viewport, rect_center(layout.slot_b_btn_rect)),
        Some(AbLoudnessHudHitTarget::SlotB)
    );
    assert_eq!(state.active_slot, AbSlot::SlotB);
    assert_eq!(state.active_slot.index(), 1);

    assert_eq!(
        handle_pointer_click(&mut state, viewport, rect_center(layout.slot_a_btn_rect)),
        Some(AbLoudnessHudHitTarget::SlotA)
    );
    assert_eq!(state.active_slot, AbSlot::SlotA);
    assert_eq!(state.active_slot.index(), 0);

    apply_ab_loudness_hud_action(&mut state, AbLoudnessHudAction::ToggleSlot);
    assert_eq!(state.active_slot, AbSlot::SlotB);

    assert_eq!(
        handle_pointer_click(
            &mut state,
            viewport,
            rect_center(layout.match_toggle_btn_rect)
        ),
        Some(AbLoudnessHudHitTarget::MatchToggle)
    );
    assert!(!state.match_enabled);

    assert_eq!(
        handle_pointer_click(
            &mut state,
            viewport,
            rect_center(layout.match_toggle_btn_rect)
        ),
        Some(AbLoudnessHudHitTarget::MatchToggle)
    );
    assert!(state.match_enabled);

    let want_modes = [
        (LoudnessMatchMode::LockedA, true),
        (LoudnessMatchMode::LockedB, true),
        (LoudnessMatchMode::Bypassed, false),
        (LoudnessMatchMode::Matched, true),
    ];
    for (mode, enabled) in want_modes {
        assert_eq!(
            handle_pointer_click(&mut state, viewport, rect_center(layout.bypass_btn_rect)),
            Some(AbLoudnessHudHitTarget::BypassToggle)
        );
        assert_eq!(state.match_mode, mode);
        assert_eq!(state.match_enabled, enabled);
    }

    assert_eq!(
        handle_pointer_click(&mut state, viewport, rect_center(layout.row_rects[4])),
        Some(AbLoudnessHudHitTarget::Row(4))
    );
    assert_eq!(state.selected_row, Some(4));

    let count_before_oob_row = state.last_action_count;
    apply_ab_loudness_hud_action(&mut state, AbLoudnessHudAction::SelectRow(99));
    assert_eq!(state.selected_row, Some(4));
    assert_eq!(state.last_action_count, count_before_oob_row + 1);

    let custom_a = AbMeasurementSnapshot {
        integrated_lufs: -11.0,
        short_term_lufs: -10.5,
        momentary_lufs: -9.8,
        true_peak_dbtp: -0.5,
        loudness_range_lu: 4.5,
        crest_factor_db: 9.2,
    };
    let custom_b = AbMeasurementSnapshot {
        integrated_lufs: -18.0,
        short_term_lufs: -17.2,
        momentary_lufs: -16.0,
        true_peak_dbtp: -3.2,
        loudness_range_lu: 8.1,
        crest_factor_db: 14.0,
    };
    apply_ab_loudness_hud_action(
        &mut state,
        AbLoudnessHudAction::UpdateMeasurements {
            slot_a: custom_a,
            slot_b: custom_b,
        },
    );
    assert_eq!(state.slot_a, custom_a);
    assert_eq!(state.slot_b, custom_b);
    apply_ab_loudness_hud_action(&mut state, AbLoudnessHudAction::SetManualOffsetDb(3.5));

    assert!(handle_hit(&mut state, AbLoudnessHudHitTarget::Reset));
    assert_eq!(state.slot_a, AbMeasurementSnapshot::zeroed());
    assert_eq!(state.slot_b, AbMeasurementSnapshot::zeroed());
    assert_approx(state.manual_offset_db, 0.0, 0.001);
    assert_eq!(state.selected_row, Some(0));

    let small_vp = Vec2::new(320.0, 200.0);
    let small_layout = AbLoudnessHudLayout::compute(normalize_viewport(small_vp));
    assert_eq!(
        handle_pointer_click(&mut state, small_vp, rect_center(small_layout.row_rects[2])),
        Some(AbLoudnessHudHitTarget::Row(2))
    );
    assert_eq!(state.selected_row, Some(2));
}

#[test]
fn pure_chinese_copy_catalog_helpers_and_rendered_texts() {
    assert_eq!(UI_COPY_CATALOG.len(), 46);
    for (idx, entry) in UI_COPY_CATALOG.iter().enumerate() {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
        for bad in TRADITIONAL_ONLY_CHARS {
            assert!(!entry.contains(bad), "entry {entry} contains {bad}");
        }
        for other in UI_COPY_CATALOG.iter().skip(idx + 1) {
            assert_ne!(entry, other);
        }
    }

    assert!(UI_COPY_CATALOG.contains(&active_slot_label(AbSlot::SlotA)));
    assert!(UI_COPY_CATALOG.contains(&active_slot_label(AbSlot::SlotB)));
    for mode in LoudnessMatchMode::ALL {
        assert!(UI_COPY_CATALOG.contains(&match_mode_label(mode)));
    }
    for severity in [
        DeltaSeverity::Aligned,
        DeltaSeverity::MildDrift,
        DeltaSeverity::LargeOffset,
    ] {
        assert!(UI_COPY_CATALOG.contains(&severity_label(severity)));
    }
    for kind in AbComparisonRowKind::ALL {
        assert!(UI_COPY_CATALOG.contains(&row_kind_label(kind)));
    }
    assert!(UI_COPY_CATALOG.contains(&match_toggle_label(true)));
    assert!(UI_COPY_CATALOG.contains(&match_toggle_label(false)));
    assert!(UI_COPY_CATALOG.contains(&compensation_status_label(false, false)));
    assert!(UI_COPY_CATALOG.contains(&compensation_status_label(true, false)));
    assert!(UI_COPY_CATALOG.contains(&compensation_status_label(true, true)));

    let formatted = [
        format_signed_value(2.5),
        format_signed_value(-1.3),
        format_signed_value(f32::NAN),
        format_loudness_value(-14.2),
        format_loudness_value(f32::INFINITY),
        format_range_value(6.4),
        format_range_value(-3.0),
        format_range_value(f32::NAN),
    ];
    for text in formatted {
        assert!(
            text.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
        assert!(!text.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
    assert_eq!(format_range_value(-3.0), format_range_value(0.0));

    let state = AbLoudnessHudState::default();
    let cmds = build_ab_loudness_hud_commands(&state, Vec2::new(960.0, 560.0), DawThemeId::Dark);
    let mut rendered_texts = Vec::new();
    for cmd in &cmds {
        if let Draw2dCommand::Text { text, .. } = cmd {
            rendered_texts.push(text.as_str());
        }
    }
    assert!(!rendered_texts.is_empty());
    for required in [
        COPY_PANEL_TITLE,
        COPY_SECTION_TABLE,
        COPY_SECTION_COMPENSATION,
        COPY_SECTION_CONTROLS,
        COPY_BTN_SWITCH_A,
        COPY_BTN_SWITCH_B,
        COPY_BTN_BYPASS,
        COPY_BTN_RESET,
    ] {
        assert!(
            rendered_texts.iter().any(|t| t.contains(required)),
            "missing rendered text {required}"
        );
    }
}

#[test]
fn suite_source_respects_static_redlines() {
    let source = include_str!("ab_loudness_hud_ui_suite.rs");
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
    for pattern in &forbidden {
        assert!(!source.contains(pattern.as_str()));
    }
}
