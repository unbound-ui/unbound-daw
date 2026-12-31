use unbound_ui::math::{Rect, Vec2};

use crate::views::mix_snapshot_ui::copy::{UI_COPY_CATALOG, format_morph_percent_zh, theme_name_zh};
use crate::views::mix_snapshot_ui::{
    DIFF_PARAM_COUNT, MIX_SNAPSHOT_PRIMITIVE_BUDGET, MixSnapshotColors, MixSnapshotHit,
    MixSnapshotLayout, MixSnapshotPanelState, SNAPSHOT_COUNT, apply_mix_snapshot_pointer,
    hit_test_mix_snapshot_panel, render_mix_snapshot_panel,
};
use crate::views::studio_theme::ssot::DawThemeId;

const ALL_THEMES: [DawThemeId; 4] = [
    DawThemeId::Dark,
    DawThemeId::Light,
    DawThemeId::WarmAnalog,
    DawThemeId::HighContrast,
];

#[test]
fn renders_all_four_themes_within_budget() {
    let bounds = Rect::new(0.0, 0.0, 640.0, 420.0);
    let state = MixSnapshotPanelState::default();
    for theme in ALL_THEMES {
        let mut draw = Vec::new();
        let report = render_mix_snapshot_panel(&mut draw, bounds, &state, theme);
        assert!(report.total_primitives > 0);
        assert!(report.chrome_primitives > 0);
        assert!(report.grid_primitives > 0);
        assert!(report.morph_primitives > 0);
        assert!(report.diff_primitives > 0);
        assert!(report.total_primitives <= MIX_SNAPSHOT_PRIMITIVE_BUDGET);
        assert_eq!(draw.len(), report.total_primitives);
    }
}

#[test]
fn colors_audit_contrast_across_four_themes() {
    for theme in ALL_THEMES {
        let colors = MixSnapshotColors::for_theme(theme);
        assert!(colors.audit_contrast());
        assert!(!theme_name_zh(theme).is_empty());
    }
}

#[test]
fn sanitizes_nan_and_out_of_bounds_state() {
    let mut state = MixSnapshotPanelState::default();
    state.active_slot = 99;
    state.target_slot = 123;
    state.morph = f32::NAN;
    state.slots[0].param_diffs[0] = f32::INFINITY;
    state.slots[1].param_diffs[2] = -3.0;

    let clean = state.sanitized();
    assert!(clean.active_slot < SNAPSHOT_COUNT);
    assert!(clean.target_slot < SNAPSHOT_COUNT);
    assert!((clean.morph - 0.0).abs() <= f32::EPSILON);
    assert!((clean.slots[0].param_diffs[0] - 0.0).abs() <= f32::EPSILON);
    assert!((clean.slots[1].param_diffs[2] - 0.0).abs() <= f32::EPSILON);
}

#[test]
fn zero_bounds_produces_no_draw_commands() {
    let state = MixSnapshotPanelState::default();
    let mut draw = Vec::new();
    let report = render_mix_snapshot_panel(
        &mut draw,
        Rect::new(0.0, 0.0, 0.0, 0.0),
        &state,
        DawThemeId::Dark,
    );
    assert_eq!(report.total_primitives, 0);
    assert!(draw.is_empty());
}

#[test]
fn degenerate_bounds_do_not_hit_morph_thumb() {
    let state = MixSnapshotPanelState::default();
    let cases = [
        Rect::new(0.0, 0.0, 0.0, 0.0),
        Rect::new(10.0, 20.0, 0.0, 0.0),
        Rect::new(0.0, 0.0, -5.0, 100.0),
        Rect::new(0.0, 0.0, 100.0, 0.0),
        Rect::new(0.0, 0.0, f32::NAN, 100.0),
    ];
    for bounds in cases {
        let layout = MixSnapshotLayout::compute(bounds, &state);
        assert!(layout.morph_thumb_rect.size.x <= 0.0);
        assert!(layout.morph_thumb_rect.size.y <= 0.0);
        assert!(layout.morph_track_rect.size.x <= 0.0);
        assert!(layout.morph_track_rect.size.y <= 0.0);
        assert_eq!(
            hit_test_mix_snapshot_panel(bounds, Vec2::new(bounds.origin.x, bounds.origin.y), &state),
            None
        );
        assert_eq!(
            hit_test_mix_snapshot_panel(bounds, Vec2::new(0.0, 0.0), &state),
            None
        );
    }
}

#[test]
fn hit_tests_slots_morph_and_diff_bars() {
    let bounds = Rect::new(0.0, 0.0, 640.0, 420.0);
    let mut state = MixSnapshotPanelState::default();
    state.morph = 0.2;
    let layout = MixSnapshotLayout::compute(bounds, &state);

    let slot_rect = layout.slot_rects[2];
    let slot_center = Vec2::new(
        slot_rect.origin.x + slot_rect.size.x * 0.5,
        slot_rect.origin.y + slot_rect.size.y * 0.5,
    );
    assert_eq!(
        hit_test_mix_snapshot_panel(bounds, slot_center, &state),
        Some(MixSnapshotHit::SnapshotSlot(2))
    );

    let thumb_rect = layout.morph_thumb_rect;
    let thumb_center = Vec2::new(
        thumb_rect.origin.x + thumb_rect.size.x * 0.5,
        thumb_rect.origin.y + thumb_rect.size.y * 0.5,
    );
    assert_eq!(
        hit_test_mix_snapshot_panel(bounds, thumb_center, &state),
        Some(MixSnapshotHit::MorphThumb)
    );

    let track_rect = layout.morph_track_rect;
    let track_right = Vec2::new(
        track_rect.origin.x + track_rect.size.x * 0.9,
        track_rect.origin.y + track_rect.size.y * 0.5,
    );
    let track_hit = hit_test_mix_snapshot_panel(bounds, track_right, &state);
    assert!(matches!(track_hit, Some(MixSnapshotHit::MorphTrack { .. })));

    let bar_rect = layout.diff_bar_rects[DIFF_PARAM_COUNT - 1];
    let bar_center = Vec2::new(
        bar_rect.origin.x + bar_rect.size.x * 0.5,
        bar_rect.origin.y + bar_rect.size.y * 0.5,
    );
    assert_eq!(
        hit_test_mix_snapshot_panel(bounds, bar_center, &state),
        Some(MixSnapshotHit::DiffIndicator(DIFF_PARAM_COUNT - 1))
    );

    assert_eq!(
        hit_test_mix_snapshot_panel(bounds, Vec2::new(f32::NAN, 10.0), &state),
        None
    );
    assert_eq!(
        hit_test_mix_snapshot_panel(bounds, Vec2::new(-20.0, -20.0), &state),
        None
    );
}

#[test]
fn pointer_interaction_updates_active_slot_and_morph() {
    let bounds = Rect::new(0.0, 0.0, 640.0, 420.0);
    let mut state = MixSnapshotPanelState::default();
    state.morph = 0.0;
    let layout = MixSnapshotLayout::compute(bounds, &state);

    let slot_rect = layout.slot_rects[3];
    let slot_pt = Vec2::new(
        slot_rect.origin.x + slot_rect.size.x * 0.5,
        slot_rect.origin.y + slot_rect.size.y * 0.5,
    );
    let hit = apply_mix_snapshot_pointer(bounds, slot_pt, &mut state);
    assert_eq!(hit, Some(MixSnapshotHit::SnapshotSlot(3)));
    assert_eq!(state.active_slot, 3);

    let track_rect = layout.morph_track_rect;
    let track_pt = Vec2::new(
        track_rect.origin.x + track_rect.size.x * 0.75,
        track_rect.origin.y + track_rect.size.y * 0.5,
    );
    let track_hit = apply_mix_snapshot_pointer(bounds, track_pt, &mut state);
    assert!(matches!(track_hit, Some(MixSnapshotHit::MorphTrack { .. })));
    assert!(state.morph > 0.7);
}

#[test]
fn ui_copy_catalog_is_non_empty_and_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(entry.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
    assert_eq!(format_morph_percent_zh(0.5), "50%");
}
