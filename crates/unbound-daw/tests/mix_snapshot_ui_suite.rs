#[path = "../src/views/mix_snapshot_ui/mod.rs"]
pub mod mix_snapshot_ui_root;

mod views {
    pub mod studio_theme {
        pub use unbound_daw::views::studio_theme::contrast;
        pub use unbound_daw::views::studio_theme::palette;
        pub use unbound_daw::views::studio_theme::ssot;
    }

    pub use crate::mix_snapshot_ui_root as mix_snapshot_ui;
}

use unbound_daw::views::studio_theme::contrast::contrast_ratio;
use unbound_daw::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::mix_snapshot_ui::copy::{
    COPY_ACTIVE_BADGE, COPY_DIFF_TITLE, COPY_EMPTY_SLOT, COPY_GRID_TITLE, COPY_MODIFIED_BADGE,
    COPY_MORPH_TITLE, COPY_SOURCE_LABEL, COPY_TARGET_BADGE, COPY_TARGET_LABEL, COPY_VIEW_SUBTITLE,
    COPY_VIEW_TITLE, DIFF_PARAM_NAMES_ZH, SNAPSHOT_SLOT_NAMES_ZH, UI_COPY_CATALOG,
    format_diff_count_zh, format_diff_param_zh, format_morph_percent_zh, format_slot_label_zh,
    theme_name_zh,
};
use crate::views::mix_snapshot_ui::{
    DIFF_PARAM_COUNT, MIX_SNAPSHOT_PRIMITIVE_BUDGET, MixSnapshotColors, MixSnapshotHit,
    MixSnapshotLayout, MixSnapshotPanelState, SNAPSHOT_COLS, SNAPSHOT_COUNT, SNAPSHOT_ROWS,
    SnapshotSlot, apply_mix_snapshot_pointer, hit_test_mix_snapshot_panel,
    render_mix_snapshot_panel,
};

const ALL_THEMES: [DawThemeId; 4] = [
    DawThemeId::Dark,
    DawThemeId::Light,
    DawThemeId::WarmAnalog,
    DawThemeId::HighContrast,
];

const STANDARD_RESOLUTIONS: [(f32, f32); 6] = [
    (320.0, 240.0),
    (480.0, 320.0),
    (640.0, 420.0),
    (1280.0, 720.0),
    (1920.0, 1080.0),
    (2560.0, 1080.0),
];

const TRADITIONAL_ONLY_CHARS: [char; 15] = [
    '網', '塊', '異', '數', '獨', '項', '體', '點', '換', '設', '預', '對', '調', '軌', '聲',
];

fn rect_center(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    if a.size.x <= 0.0 || a.size.y <= 0.0 || b.size.x <= 0.0 || b.size.y <= 0.0 {
        return false;
    }
    let eps = 0.05_f32;
    let ax2 = a.origin.x + a.size.x;
    let ay2 = a.origin.y + a.size.y;
    let bx2 = b.origin.x + b.size.x;
    let by2 = b.origin.y + b.size.y;
    a.origin.x + eps < bx2 && ax2 - eps > b.origin.x && a.origin.y + eps < by2 && ay2 - eps > b.origin.y
}

fn rect_contained_in(inner: Rect, outer: Rect) -> bool {
    if inner.size.x <= 0.0 || inner.size.y <= 0.0 {
        return true;
    }
    let tol = 0.5_f32;
    inner.origin.x >= outer.origin.x - tol
        && inner.origin.y >= outer.origin.y - tol
        && inner.origin.x + inner.size.x <= outer.origin.x + outer.size.x + tol
        && inner.origin.y + inner.size.y <= outer.origin.y + outer.size.y + tol
}

fn assert_approx(actual: f32, expected: f32, tol: f32) {
    assert!((actual - expected).abs() <= tol);
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

#[test]
fn state_machine_defaults_and_diff_aggregation() {
    assert_eq!(SNAPSHOT_COLS * SNAPSHOT_ROWS, SNAPSHOT_COUNT);
    assert_eq!(SNAPSHOT_COUNT, 8);
    assert_eq!(DIFF_PARAM_COUNT, 6);

    let state = MixSnapshotPanelState::default();
    assert_eq!(state.theme_id, DawThemeId::Dark);
    assert_eq!(state.active_slot, 0);
    assert_eq!(state.target_slot, 2);
    assert_approx(state.morph, 0.35, 1e-6);
    assert_eq!(state.total_diff_count(), 10);
    assert!(!state.slot_has_diff(0));
    assert!(state.slot_has_diff(1));
    assert!(state.slot_has_diff(2));
    assert!(state.slot_has_diff(3));
    assert!(state.slot_has_diff(4));
    assert!(!state.slot_has_diff(5));
    assert!(!state.slot_has_diff(6));
    assert!(!state.slot_has_diff(7));
    assert!(!state.slot_has_diff(SNAPSHOT_COUNT));
}

#[test]
fn state_machine_sanitizes_invalid_values_and_clamps_bounds() {
    let mut state = MixSnapshotPanelState::default();
    state.active_slot = 17;
    state.target_slot = 26;
    state.morph = f32::NAN;
    state.slots[0].param_diffs = [f32::INFINITY, f32::NEG_INFINITY, f32::NAN, -0.8, 2.5, 0.4];

    let clean = state.sanitized();
    assert_eq!(clean.active_slot, 17 % SNAPSHOT_COUNT);
    assert_eq!(clean.target_slot, 26 % SNAPSHOT_COUNT);
    assert_approx(clean.morph, 0.0, 1e-6);
    assert_approx(clean.slots[0].param_diffs[0], 0.0, 1e-6);
    assert_approx(clean.slots[0].param_diffs[1], 0.0, 1e-6);
    assert_approx(clean.slots[0].param_diffs[2], 0.0, 1e-6);
    assert_approx(clean.slots[0].param_diffs[3], 0.0, 1e-6);
    assert_approx(clean.slots[0].param_diffs[4], 1.0, 1e-6);
    assert_approx(clean.slots[0].param_diffs[5], 0.4, 1e-6);

    let mut s = MixSnapshotPanelState::default();
    s.select_active(SNAPSHOT_COUNT);
    assert_eq!(s.active_slot, 0);
    s.select_target(SNAPSHOT_COUNT + 5);
    assert_eq!(s.target_slot, 2);
    s.select_active(4);
    s.select_target(1);
    assert_eq!(s.active_slot, 4);
    assert_eq!(s.target_slot, 1);

    s.set_morph(-1.2);
    assert_approx(s.morph, 0.0, 1e-6);
    s.set_morph(2.4);
    assert_approx(s.morph, 1.0, 1e-6);
    s.set_morph(f32::INFINITY);
    assert_approx(s.morph, 0.0, 1e-6);
    s.set_morph(f32::NEG_INFINITY);
    assert_approx(s.morph, 0.0, 1e-6);
    s.set_morph(f32::NAN);
    assert_approx(s.morph, 0.0, 1e-6);
}

#[test]
fn state_machine_slot_has_diff_threshold_and_blended_interpolation() {
    let empty = SnapshotSlot::default();
    assert!(!empty.has_diff());

    let counted = SnapshotSlot {
        occupied: true,
        diff_count: 1,
        param_diffs: [0.0; DIFF_PARAM_COUNT],
    };
    assert!(counted.has_diff());

    let below_threshold = SnapshotSlot {
        occupied: true,
        diff_count: 0,
        param_diffs: [0.01, f32::NAN, f32::INFINITY, 0.0, -0.5, 0.005],
    };
    assert!(!below_threshold.has_diff());

    let above_threshold = SnapshotSlot {
        occupied: true,
        diff_count: 0,
        param_diffs: [0.0, 0.0, 0.0, 0.011, 0.0, 0.0],
    };
    assert!(above_threshold.has_diff());

    let mut state = MixSnapshotPanelState::default();
    state.select_active(0);
    state.select_target(2);

    state.set_morph(0.0);
    assert_approx(state.blended_diff(0), 0.0, 1e-6);
    assert_approx(state.blended_diff(DIFF_PARAM_COUNT), 0.0, 1e-6);

    state.set_morph(0.5);
    assert_approx(state.blended_diff(0), 0.41, 1e-5);
    assert_approx(state.blended_diff(1), 0.24, 1e-5);
    assert_approx(state.blended_diff(2), 0.10, 1e-5);
    assert_approx(state.blended_diff(3), 0.0, 1e-5);
    assert_approx(state.blended_diff(4), 0.325, 1e-5);
    assert_approx(state.blended_diff(5), 0.275, 1e-5);

    state.set_morph(1.0);
    assert_approx(state.blended_diff(0), 0.82, 1e-5);

    state.select_active(2);
    state.select_target(0);
    state.set_morph(0.5);
    assert_approx(state.blended_diff(0), 0.41, 1e-5);
}

#[test]
fn state_machine_pointer_switching_and_isolation() {
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let mut state = MixSnapshotPanelState::default();
    state.morph = 0.2;
    let initial_target = state.target_slot;
    let layout = MixSnapshotLayout::compute(bounds, &state);

    let slot_hit = apply_mix_snapshot_pointer(bounds, rect_center(layout.slot_rects[5]), &mut state);
    assert_eq!(slot_hit, Some(MixSnapshotHit::SnapshotSlot(5)));
    assert_eq!(state.active_slot, 5);
    assert_eq!(state.target_slot, initial_target);

    let after_slot = state;
    let thumb_hit =
        apply_mix_snapshot_pointer(bounds, rect_center(layout.morph_thumb_rect), &mut state);
    assert_eq!(thumb_hit, Some(MixSnapshotHit::MorphThumb));
    assert_eq!(state, after_slot);

    let diff_hit =
        apply_mix_snapshot_pointer(bounds, rect_center(layout.diff_bar_rects[2]), &mut state);
    assert_eq!(diff_hit, Some(MixSnapshotHit::DiffIndicator(2)));
    assert_eq!(state, after_slot);

    let track_probe = Vec2::new(
        layout.morph_track_rect.origin.x + layout.morph_track_rect.size.x * 0.8,
        layout.morph_track_rect.origin.y + layout.morph_track_rect.size.y * 0.5,
    );
    let track_hit = apply_mix_snapshot_pointer(bounds, track_probe, &mut state);
    assert!(matches!(track_hit, Some(MixSnapshotHit::MorphTrack { .. })));
    assert_approx(state.morph, 0.8, 0.01);

    let after_track = state;
    assert_eq!(
        apply_mix_snapshot_pointer(bounds, Vec2::new(f32::NAN, 100.0), &mut state),
        None
    );
    assert_eq!(
        apply_mix_snapshot_pointer(bounds, Vec2::new(100.0, f32::INFINITY), &mut state),
        None
    );
    assert_eq!(
        apply_mix_snapshot_pointer(bounds, Vec2::new(5000.0, 5000.0), &mut state),
        None
    );
    assert_eq!(state, after_track);
}

#[test]
fn four_theme_tokens_match_ssot_and_pass_contrast_audit() {
    for theme in ALL_THEMES {
        let tokens = StudioThemeTokens::for_theme(theme);
        let colors = MixSnapshotColors::for_theme(theme);

        assert_eq!(colors.theme_id, theme);
        assert_eq!(colors.canvas_bg, tokens.surface.canvas);
        assert_eq!(colors.panel_bg, tokens.surface.panel);
        assert_eq!(colors.card_bg, tokens.surface.card);
        assert_eq!(colors.overlay_bg, tokens.surface.overlay);
        assert_eq!(colors.text_primary, tokens.text.primary);
        assert_eq!(colors.text_secondary, tokens.text.secondary);
        assert_eq!(colors.text_disabled, tokens.text.disabled);
        assert_eq!(colors.text_on_accent, tokens.text.on_accent);
        assert_eq!(colors.border_subtle, tokens.border.subtle);
        assert_eq!(colors.border_strong, tokens.border.strong);
        assert_eq!(colors.border_control, tokens.border.control_border);
        assert_eq!(colors.focus_ring, tokens.border.focus_ring);
        assert_eq!(colors.accent_primary, tokens.accent.primary);
        assert_eq!(colors.accent_soft, tokens.accent.soft);
        assert_eq!(colors.selection_fill, tokens.accent.selection_fill);
        assert_eq!(colors.selection_border, tokens.accent.selection_border);
        assert_eq!(colors.status_success, tokens.status.success);
        assert_eq!(colors.status_warning, tokens.status.warning);
        assert_eq!(colors.status_diff, tokens.status.collab_diff);
        assert_eq!(colors.status_diff_soft, tokens.status.collab_diff_soft);
        assert_eq!(colors.meter_track_bg, tokens.acoustic_meter.track_bg);
        assert_eq!(colors.meter_green, tokens.acoustic_meter.green);
        assert_eq!(colors.meter_yellow, tokens.acoustic_meter.yellow);
        assert_eq!(colors.meter_red, tokens.acoustic_meter.red);

        assert!(colors.audit_contrast());
        let readable_on_accent = colors.best_readable_text_on(colors.accent_primary);
        assert!(
            contrast_ratio(readable_on_accent, colors.accent_primary)
                >= theme.min_body_contrast_ratio()
        );

        assert_eq!(colors.diff_severity_color(f32::NAN), colors.meter_green);
        assert_eq!(colors.diff_severity_color(-0.2), colors.meter_green);
        assert_eq!(colors.diff_severity_color(0.0), colors.meter_green);
        assert_eq!(colors.diff_severity_color(0.24), colors.meter_green);
        assert_eq!(colors.diff_severity_color(0.25), colors.meter_yellow);
        assert_eq!(colors.diff_severity_color(0.64), colors.meter_yellow);
        assert_eq!(colors.diff_severity_color(0.65), colors.meter_red);
        assert_eq!(colors.diff_severity_color(1.5), colors.meter_red);
    }

    let dark = MixSnapshotColors::for_theme(DawThemeId::Dark);
    let light = MixSnapshotColors::for_theme(DawThemeId::Light);
    let warm = MixSnapshotColors::for_theme(DawThemeId::WarmAnalog);
    let hc = MixSnapshotColors::for_theme(DawThemeId::HighContrast);
    assert_ne!(dark.canvas_bg, light.canvas_bg);
    assert_ne!(dark.canvas_bg, warm.canvas_bg);
    assert_ne!(dark.canvas_bg, hc.canvas_bg);
    assert_ne!(light.canvas_bg, warm.canvas_bg);
}

#[test]
fn render_report_accounts_for_all_primitives_across_themes() {
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let state = MixSnapshotPanelState::default();

    for theme in ALL_THEMES {
        let mut draw = Vec::new();
        let report = render_mix_snapshot_panel(&mut draw, bounds, &state, theme);
        let summed = report.chrome_primitives
            + report.grid_primitives
            + report.morph_primitives
            + report.diff_primitives;
        assert_eq!(report.total_primitives, summed);
        assert_eq!(draw.len(), report.total_primitives);
        assert!(report.total_primitives <= MIX_SNAPSHOT_PRIMITIVE_BUDGET);
        assert!(report.chrome_primitives > 0);
        assert!(report.grid_primitives > 0);
        assert!(report.morph_primitives > 0);
        assert!(report.diff_primitives > 0);
    }
}

#[test]
fn layout_is_non_overlapping_and_contained_across_resolutions() {
    let state = MixSnapshotPanelState::default();

    for (w, h) in STANDARD_RESOLUTIONS {
        let bounds = Rect::new(16.0, 24.0, w, h);
        let layout = MixSnapshotLayout::compute(bounds, &state);
        assert_eq!(layout.root_rect, bounds);

        let sections = [
            layout.header_rect,
            layout.grid_rect,
            layout.morph_panel_rect,
            layout.diff_panel_rect,
        ];
        for section in sections {
            assert!(rect_contained_in(section, layout.root_rect));
        }
        let mut i = 0usize;
        while i < sections.len() {
            let mut j = i + 1;
            while j < sections.len() {
                assert!(!rects_overlap(sections[i], sections[j]));
                j += 1;
            }
            i += 1;
        }

        let mut s_i = 0usize;
        while s_i < SNAPSHOT_COUNT {
            assert!(rect_contained_in(layout.slot_rects[s_i], layout.grid_rect));
            let mut s_j = s_i + 1;
            while s_j < SNAPSHOT_COUNT {
                assert!(!rects_overlap(layout.slot_rects[s_i], layout.slot_rects[s_j]));
                s_j += 1;
            }
            s_i += 1;
        }

        let mut d_i = 0usize;
        while d_i < DIFF_PARAM_COUNT {
            assert!(rect_contained_in(layout.diff_bar_rects[d_i], layout.diff_panel_rect));
            let mut d_j = d_i + 1;
            while d_j < DIFF_PARAM_COUNT {
                assert!(!rects_overlap(
                    layout.diff_bar_rects[d_i],
                    layout.diff_bar_rects[d_j]
                ));
                d_j += 1;
            }
            d_i += 1;
        }

        assert!(rect_contained_in(layout.morph_track_rect, layout.morph_panel_rect));
        assert!(rect_contained_in(layout.morph_thumb_rect, layout.morph_panel_rect));

        let mut draw = Vec::new();
        let report = render_mix_snapshot_panel(&mut draw, bounds, &state, DawThemeId::Dark);
        assert!(report.total_primitives > 0);
        assert!(report.total_primitives <= MIX_SNAPSHOT_PRIMITIVE_BUDGET);
    }
}

#[test]
fn morph_thumb_progresses_monotonically_within_track() {
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let steps = [0.0_f32, 0.25, 0.5, 0.75, 1.0];
    let mut prev_x: Option<f32> = None;

    for norm in steps {
        let mut state = MixSnapshotPanelState::default();
        state.set_morph(norm);
        let layout = MixSnapshotLayout::compute(bounds, &state);
        assert!(layout.morph_thumb_rect.origin.x >= layout.morph_track_rect.origin.x - 0.5);
        assert!(
            layout.morph_thumb_rect.origin.x + layout.morph_thumb_rect.size.x
                <= layout.morph_track_rect.origin.x + layout.morph_track_rect.size.x + 0.5
        );
        if let Some(last_x) = prev_x {
            assert!(layout.morph_thumb_rect.origin.x > last_x);
        }
        prev_x = Some(layout.morph_thumb_rect.origin.x);
    }
}

#[test]
fn degenerate_and_non_finite_bounds_are_safe() {
    let state = MixSnapshotPanelState::default();
    let bad_bounds = [
        Rect::new(0.0, 0.0, 0.0, 0.0),
        Rect::new(10.0, 10.0, -200.0, 100.0),
        Rect::new(f32::NAN, 0.0, f32::INFINITY, f32::NEG_INFINITY),
    ];

    for bounds in bad_bounds {
        let mut draw = Vec::new();
        let report = render_mix_snapshot_panel(&mut draw, bounds, &state, DawThemeId::Dark);
        assert_eq!(report.total_primitives, 0);
        assert!(draw.is_empty());
        assert_eq!(
            hit_test_mix_snapshot_panel(bounds, Vec2::new(100.0, 100.0), &state),
            None
        );
        assert_eq!(
            hit_test_mix_snapshot_panel(bounds, Vec2::new(f32::NAN, 0.0), &state),
            None
        );
    }
}

#[test]
fn simplified_chinese_copy_catalog_and_formatters_are_valid() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let mut idx = 0usize;
    while idx < UI_COPY_CATALOG.len() {
        let entry = UI_COPY_CATALOG[idx];
        assert!(!entry.trim().is_empty());
        assert_eq!(entry, entry.trim());
        assert!(contains_cjk(entry));
        for ch in entry.chars() {
            assert!(!TRADITIONAL_ONLY_CHARS.contains(&ch));
        }
        let mut other = idx + 1;
        while other < UI_COPY_CATALOG.len() {
            assert_ne!(entry, UI_COPY_CATALOG[other]);
            other += 1;
        }
        idx += 1;
    }

    assert_eq!(SNAPSHOT_SLOT_NAMES_ZH.len(), SNAPSHOT_COUNT);
    for slot_idx in 0..(SNAPSHOT_COUNT * 2) {
        let label = format_slot_label_zh(slot_idx);
        assert!(contains_cjk(label));
        assert_eq!(label, SNAPSHOT_SLOT_NAMES_ZH[slot_idx % SNAPSHOT_COUNT]);
    }

    assert_eq!(DIFF_PARAM_NAMES_ZH.len(), DIFF_PARAM_COUNT);
    for param_idx in 0..(DIFF_PARAM_COUNT * 2) {
        let label = format_diff_param_zh(param_idx);
        assert!(contains_cjk(label));
        assert_eq!(label, DIFF_PARAM_NAMES_ZH[param_idx % DIFF_PARAM_COUNT]);
    }

    let mut theme_names = [""; 4];
    for (i, theme) in ALL_THEMES.iter().enumerate() {
        let name = theme_name_zh(*theme);
        assert!(contains_cjk(name));
        assert!(UI_COPY_CATALOG.contains(&name));
        theme_names[i] = name;
    }
    let mut ti = 0usize;
    while ti < theme_names.len() {
        let mut tj = ti + 1;
        while tj < theme_names.len() {
            assert_ne!(theme_names[ti], theme_names[tj]);
            tj += 1;
        }
        ti += 1;
    }

    assert_eq!(format_morph_percent_zh(0.0), "0%");
    assert_eq!(format_morph_percent_zh(0.35), "35%");
    assert_eq!(format_morph_percent_zh(0.5), "50%");
    assert_eq!(format_morph_percent_zh(1.0), "100%");
    assert_eq!(format_morph_percent_zh(-0.4), "0%");
    assert_eq!(format_morph_percent_zh(1.8), "100%");
    assert_eq!(format_morph_percent_zh(f32::NAN), "0%");
    assert_eq!(format_morph_percent_zh(f32::INFINITY), "0%");

    assert_eq!(format_diff_count_zh(0), "0 项差异");
    assert_eq!(format_diff_count_zh(10), "10 项差异");

    let required_constants = [
        COPY_VIEW_TITLE,
        COPY_VIEW_SUBTITLE,
        COPY_GRID_TITLE,
        COPY_MORPH_TITLE,
        COPY_DIFF_TITLE,
        COPY_SOURCE_LABEL,
        COPY_TARGET_LABEL,
        COPY_EMPTY_SLOT,
        COPY_ACTIVE_BADGE,
        COPY_TARGET_BADGE,
        COPY_MODIFIED_BADGE,
    ];
    for text in required_constants {
        assert!(UI_COPY_CATALOG.contains(&text));
    }
}

#[test]
fn rendered_text_commands_emit_simplified_chinese_labels() {
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let state = MixSnapshotPanelState::default();
    let mut draw = Vec::new();
    let _report = render_mix_snapshot_panel(&mut draw, bounds, &state, DawThemeId::WarmAnalog);

    let mut texts = Vec::new();
    for cmd in &draw {
        if let Draw2dCommand::Text { text, .. } = cmd {
            texts.push(text.as_str());
        }
    }

    assert!(texts.contains(&COPY_VIEW_TITLE));
    assert!(texts.contains(&COPY_VIEW_SUBTITLE));
    assert!(texts.contains(&COPY_GRID_TITLE));
    assert!(texts.contains(&COPY_MORPH_TITLE));
    assert!(texts.contains(&COPY_DIFF_TITLE));
    assert!(texts.contains(&COPY_ACTIVE_BADGE));
    assert!(texts.contains(&COPY_TARGET_BADGE));
    assert!(texts.contains(&COPY_MODIFIED_BADGE));
    assert!(texts.contains(&COPY_EMPTY_SLOT));
    assert!(texts.contains(&theme_name_zh(DawThemeId::WarmAnalog)));

    for text in &texts {
        assert!(!text.trim().is_empty());
        for ch in text.chars() {
            assert!(!TRADITIONAL_ONLY_CHARS.contains(&ch));
        }
    }
}
