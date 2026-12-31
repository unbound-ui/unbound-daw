use unbound_ui::math::{Rect, Vec2};

use crate::views::mod_matrix_editor_ui::copy::{
    UI_COPY_CATALOG, format_budget_readout, format_page_indicator, format_signed_depth_percent,
};
use crate::views::mod_matrix_editor_ui::{
    MAX_MOD_MATRIX_SLOTS, MOD_MATRIX_EDITOR_MAX_PRIMITIVES, MOD_MATRIX_PAGE_SIZE,
    ModMatrixHitTarget, ModMatrixViewSnapshot, ModSlotFilter, build_sample_snapshot,
    depth_from_bar_point, hit_test, render_mod_matrix_editor, sanitize_depth, sanitize_viewport,
};
use crate::views::studio_theme::ssot::DawThemeId;

fn center_of(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

#[test]
fn empty_matrix_renders_within_budget() {
    let snapshot = ModMatrixViewSnapshot::default();
    let output = render_mod_matrix_editor(&snapshot, Vec2::new(1280.0, 720.0), DawThemeId::Dark);
    assert_eq!(output.visible_slot_count, 0);
    assert_eq!(output.total_pages, 1);
    assert_eq!(output.page_index, 0);
    assert_eq!(output.active_count, 0);
    assert_eq!(output.muted_count, 0);
    assert_eq!(output.primitive_count, output.commands.len());
    assert!(output.primitive_count <= MOD_MATRIX_EDITOR_MAX_PRIMITIVES);
}

#[test]
fn four_themes_by_two_viewports_within_primitive_budget() {
    let snapshot = build_sample_snapshot(MAX_MOD_MATRIX_SLOTS);
    let viewports = [Vec2::new(1280.0, 720.0), Vec2::new(960.0, 540.0)];
    let mut rendered_by_theme = Vec::with_capacity(DawThemeId::ALL.len());

    for theme_id in DawThemeId::ALL {
        for viewport in viewports {
            let output = render_mod_matrix_editor(&snapshot, viewport, theme_id);
            assert_eq!(output.visible_slot_count, MOD_MATRIX_PAGE_SIZE);
            assert_eq!(output.total_pages, 8);
            assert_eq!(output.primitive_count, output.commands.len());
            assert!(output.primitive_count <= MOD_MATRIX_EDITOR_MAX_PRIMITIVES);
            assert_eq!(output.theme_id, theme_id);
            if viewport == viewports[0] {
                rendered_by_theme.push(output.commands);
            }
        }
    }

    assert_eq!(rendered_by_theme.len(), 4);
    assert_ne!(rendered_by_theme[0], rendered_by_theme[1]);
    assert_ne!(rendered_by_theme[0], rendered_by_theme[2]);
    assert_ne!(rendered_by_theme[0], rendered_by_theme[3]);
}

#[test]
fn pagination_and_filtering_behave_deterministically() {
    let mut snapshot = build_sample_snapshot(MAX_MOD_MATRIX_SLOTS);
    snapshot.page_index = 999;
    let clamped = render_mod_matrix_editor(&snapshot, Vec2::new(1280.0, 720.0), DawThemeId::Dark);
    assert_eq!(clamped.total_pages, 8);
    assert_eq!(clamped.page_index, 7);
    assert_eq!(clamped.visible_slot_count, MOD_MATRIX_PAGE_SIZE);

    snapshot.filter = ModSlotFilter::ActiveOnly;
    snapshot.page_index = 0;
    let active_view =
        render_mod_matrix_editor(&snapshot, Vec2::new(1280.0, 720.0), DawThemeId::Light);
    assert_eq!(active_view.active_count, 51);
    assert_eq!(active_view.muted_count, 13);
    assert_eq!(active_view.total_pages, 7);

    snapshot.filter = ModSlotFilter::MutedOnly;
    let muted_view =
        render_mod_matrix_editor(&snapshot, Vec2::new(1280.0, 720.0), DawThemeId::WarmAnalog);
    assert_eq!(muted_view.total_pages, 2);
}

#[test]
fn hit_testing_covers_controls_and_slot_actions() {
    let snapshot = build_sample_snapshot(4);
    let output = render_mod_matrix_editor(
        &snapshot,
        Vec2::new(1280.0, 720.0),
        DawThemeId::HighContrast,
    );

    let target_cases = [
        ModMatrixHitTarget::FilterTab(ModSlotFilter::All),
        ModMatrixHitTarget::FilterTab(ModSlotFilter::ActiveOnly),
        ModMatrixHitTarget::FilterTab(ModSlotFilter::MutedOnly),
        ModMatrixHitTarget::ClearAll,
        ModMatrixHitTarget::ResetDefault,
        ModMatrixHitTarget::PrevPage,
        ModMatrixHitTarget::NextPage,
        ModMatrixHitTarget::ToggleMute(1),
        ModMatrixHitTarget::SourcePicker(1),
        ModMatrixHitTarget::TargetPicker(1),
        ModMatrixHitTarget::DepthBar(1),
        ModMatrixHitTarget::TogglePolarity(1),
        ModMatrixHitTarget::CycleCurve(1),
        ModMatrixHitTarget::ToggleInvert(1),
        ModMatrixHitTarget::RemoveSlot(1),
    ];

    for target in target_cases {
        let found = output.hit_regions.iter().find(|r| r.target == target);
        assert!(found.is_some());
        if let Some(region) = found {
            assert_eq!(
                hit_test(&output.hit_regions, center_of(region.rect)),
                Some(target)
            );
        }
    }

    assert_eq!(hit_test(&output.hit_regions, Vec2::new(-10.0, -10.0)), None);
    assert_eq!(
        hit_test(&output.hit_regions, Vec2::new(f32::NAN, 10.0)),
        None
    );
}

#[test]
fn depth_and_viewport_sanitization_guard_edge_values() {
    assert_eq!(sanitize_depth(f32::NAN), 0.0);
    assert_eq!(sanitize_depth(f32::INFINITY), 0.0);
    assert_eq!(sanitize_depth(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_depth(1.0e-30), 0.0);
    assert_eq!(sanitize_depth(2.5), 1.0);
    assert_eq!(sanitize_depth(-2.5), -1.0);
    assert_eq!(sanitize_depth(0.45), 0.45);

    let bar = Rect::new(100.0, 10.0, 200.0, 20.0);
    assert_eq!(depth_from_bar_point(bar, 100.0), Some(-1.0));
    assert_eq!(depth_from_bar_point(bar, 200.0), Some(0.0));
    assert_eq!(depth_from_bar_point(bar, 300.0), Some(1.0));
    assert_eq!(depth_from_bar_point(bar, 50.0), Some(-1.0));
    assert_eq!(depth_from_bar_point(bar, 500.0), Some(1.0));
    assert_eq!(depth_from_bar_point(bar, f32::NAN), None);

    let clamped_vp = sanitize_viewport(Vec2::new(f32::NAN, 10.0));
    assert!(clamped_vp.x >= 320.0);
    assert!(clamped_vp.y >= 240.0);

    assert_eq!(format_signed_depth_percent(0.5), "+50%");
    assert_eq!(format_signed_depth_percent(-0.25), "-25%");
    assert_eq!(format_signed_depth_percent(f32::NAN), "0%");
    assert_eq!(format_page_indicator(0, 0), "第 1/1 页");
    assert_eq!(format_budget_readout(120, 1150), "图元 120/1150");
}

#[test]
fn copy_catalog_is_simplified_chinese_only() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(contains_cjk(entry));
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn source_files_respect_redlines() {
    let files = [
        ("mod.rs", include_str!("mod.rs")),
        ("copy.rs", include_str!("copy.rs")),
        ("tests.rs", include_str!("tests.rs")),
    ];
    let forbidden = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("un", "wrap"),
        concat!("ex", "pect"),
        concat!("pan", "ic!"),
        concat!("Draw2dColor", "::Rgba"),
    ];
    for (name, content) in files {
        for needle in forbidden {
            assert!(!content.contains(needle), "{name} 包含禁用符号 {needle}");
        }
    }
}
