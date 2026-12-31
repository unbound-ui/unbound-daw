use unbound_ui::math::Vec2;

use crate::views::offline_review_bundle_ui::copy::{UI_COPY_CATALOG, all_catalog_entries};
use crate::views::offline_review_bundle_ui::layout::{
    compute_offline_review_layout, hit_test_offline_review,
};
use crate::views::offline_review_bundle_ui::render::{
    build_offline_review_bundle_commands_with_stats, build_offline_review_bundle_draw_list,
};
use crate::views::offline_review_bundle_ui::state::{
    COMBINED_CLOUDSTEM_BUDGET_LIMIT, COMBINED_CLOUDSTEM_HARD_CEILING, MAX_DRAW2D_PRIMITIVES_W5,
    MAX_VISIBLE_ANNOTATION_ROWS, OfflineReviewAction, OfflineReviewBundleViewModel,
    OfflineReviewColors, ReviewFilterStatus, W4_BUDGET_REFERENCE_PRIMITIVES,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

#[test]
fn all_four_themes_render_within_budget_and_differ() {
    let mut canvas_colors = Vec::new();
    for theme in DawThemeId::ALL {
        let vm = OfflineReviewBundleViewModel::build_sample_bundle(theme, 128);
        let (cmds, stats) = build_offline_review_bundle_commands_with_stats(&vm, 1280.0, 720.0, 0);
        assert_eq!(cmds.len(), stats.total_primitives);
        assert!(stats.total_primitives > 0);
        assert!(stats.total_primitives <= MAX_DRAW2D_PRIMITIVES_W5);
        assert!(
            W4_BUDGET_REFERENCE_PRIMITIVES + MAX_DRAW2D_PRIMITIVES_W5
                <= COMBINED_CLOUDSTEM_BUDGET_LIMIT
        );
        assert!(COMBINED_CLOUDSTEM_BUDGET_LIMIT <= COMBINED_CLOUDSTEM_HARD_CEILING);
        canvas_colors.push(OfflineReviewColors::for_theme(theme).canvas_bg);
    }
    assert_ne!(canvas_colors[0], canvas_colors[1]);
    assert_ne!(canvas_colors[0], canvas_colors[2]);
    assert_ne!(canvas_colors[0], canvas_colors[3]);
    assert_ne!(canvas_colors[1], canvas_colors[3]);
}

#[test]
fn high_load_128_annotations_respects_virtualization_and_budget() {
    let vm = OfflineReviewBundleViewModel::build_sample_bundle(DawThemeId::Dark, 128);
    let (cmds, stats) = build_offline_review_bundle_commands_with_stats(&vm, 1920.0, 1080.0, 0);
    assert_eq!(stats.rendered_rows, MAX_VISIBLE_ANNOTATION_ROWS);
    assert!(cmds.len() <= MAX_DRAW2D_PRIMITIVES_W5);
    assert_eq!(vm.page_count(), 8);
}

#[test]
fn empty_bundle_renders_empty_state_cleanly() {
    let vm = OfflineReviewBundleViewModel::build_sample_bundle(DawThemeId::Light, 0);
    let (cmds, stats) = build_offline_review_bundle_commands_with_stats(&vm, 1280.0, 720.0, 0);
    assert_eq!(stats.rendered_rows, 0);
    assert!(cmds.len() <= MAX_DRAW2D_PRIMITIVES_W5);
    assert_eq!(vm.page_count(), 1);
}

#[test]
fn copy_catalog_entries_are_non_empty_simplified_chinese() {
    for entry in all_catalog_entries() {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        );
    }
    assert_eq!(UI_COPY_CATALOG.tab_open, "待处理");
    assert_eq!(UI_COPY_CATALOG.tab_resolved, "已解决");
}

#[test]
fn status_filters_partition_annotations_deterministically() {
    let mut vm = OfflineReviewBundleViewModel::build_sample_bundle(DawThemeId::Dark, 128);
    let mut sum = 0usize;
    for filter in [
        ReviewFilterStatus::Open,
        ReviewFilterStatus::Acknowledged,
        ReviewFilterStatus::Resolved,
        ReviewFilterStatus::Rejected,
    ] {
        assert!(vm.apply_action(OfflineReviewAction::SelectFilter(filter)));
        sum += vm.filtered_indices().len();
    }
    assert_eq!(sum, vm.rows.len());
}

#[test]
fn row_selection_and_status_actions_update_counts() {
    let mut vm = OfflineReviewBundleViewModel::build_sample_bundle(DawThemeId::WarmAnalog, 8);
    let initial_open = vm.open_count;
    let initial_resolved = vm.resolved_count;
    assert_eq!(vm.selected_row_index(), Some(0));
    assert!(!vm.apply_action(OfflineReviewAction::SelectRow(0)));
    assert!(vm.apply_action(OfflineReviewAction::SelectRow(1)));
    assert_eq!(vm.selected_row_index(), Some(1));
    assert!(vm.apply_action(OfflineReviewAction::SelectRow(0)));
    assert_eq!(vm.selected_row_index(), Some(0));
    assert!(vm.apply_action(OfflineReviewAction::ResolveSelected));
    assert_eq!(vm.rows[0].status_label, UI_COPY_CATALOG.tab_resolved);
    assert_eq!(vm.open_count, initial_open.saturating_sub(1));
    assert_eq!(vm.resolved_count, initial_resolved + 1);
    assert!(vm.apply_action(OfflineReviewAction::AcknowledgeSelected));
    assert_eq!(vm.rows[0].status_label, UI_COPY_CATALOG.tab_acknowledged);
    assert!(vm.apply_action(OfflineReviewAction::RejectSelected));
    assert_eq!(vm.rows[0].status_label, UI_COPY_CATALOG.tab_rejected);
}

#[test]
fn pagination_clamps_out_of_range_page_indices() {
    let vm = OfflineReviewBundleViewModel::build_sample_bundle(DawThemeId::Dark, 40);
    assert_eq!(vm.page_count(), 3);
    let last_page = vm.visible_slice_indices(99);
    assert_eq!(last_page.len(), 8);
    assert_eq!(last_page.first().copied(), Some(32));
    assert_eq!(last_page.last().copied(), Some(39));
}

#[test]
fn hit_testing_covers_tabs_rows_actions_and_rejects_invalid_points() {
    let vm = OfflineReviewBundleViewModel::build_sample_bundle(DawThemeId::Dark, 24);
    let layout = compute_offline_review_layout(1280.0, 720.0);
    let visible = vm.visible_slice_indices(0);

    let tab2 = layout.tab_rects[2];
    let hit_tab = hit_test_offline_review(
        &layout,
        &visible,
        Vec2::new(tab2.origin.x + 8.0, tab2.origin.y + 8.0),
    );
    assert_eq!(
        hit_tab,
        Some(OfflineReviewAction::SelectFilter(
            ReviewFilterStatus::Acknowledged
        ))
    );

    let row1 = layout.row_rects[1];
    let hit_row = hit_test_offline_review(
        &layout,
        &visible,
        Vec2::new(row1.origin.x + 20.0, row1.origin.y + 8.0),
    );
    assert_eq!(hit_row, Some(OfflineReviewAction::SelectRow(1)));

    let export = layout.action_export_rect;
    let hit_export = hit_test_offline_review(
        &layout,
        &visible,
        Vec2::new(export.origin.x + 12.0, export.origin.y + 12.0),
    );
    assert_eq!(hit_export, Some(OfflineReviewAction::ExportBundle));

    assert_eq!(
        hit_test_offline_review(&layout, &visible, Vec2::new(f32::NAN, 10.0)),
        None
    );
    assert_eq!(
        hit_test_offline_review(&layout, &visible, Vec2::new(-10.0, -10.0)),
        None
    );
}

#[test]
fn responsive_viewports_keep_valid_geometry_and_budget() {
    let vm = OfflineReviewBundleViewModel::build_sample_bundle(DawThemeId::HighContrast, 64);
    for (w, h) in [(800.0, 520.0), (1280.0, 720.0), (3840.0, 2160.0)] {
        let layout = compute_offline_review_layout(w, h);
        assert!(layout.table_rect.size.x > 100.0);
        assert!(layout.table_rect.size.y > 40.0);
        let cmds = build_offline_review_bundle_draw_list(&vm, w, h);
        assert!(cmds.len() <= MAX_DRAW2D_PRIMITIVES_W5);
    }
}

#[test]
fn primary_text_contrast_meets_wcag_aa_across_all_themes() {
    for theme in DawThemeId::ALL {
        let colors = OfflineReviewColors::for_theme(theme);
        assert!(contrast_ratio(colors.text_primary, colors.panel_bg) >= 4.5);
        assert!(contrast_ratio(colors.text_primary, colors.card_bg) >= 4.5);
    }
}

#[test]
fn source_directory_respects_redlines() {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views/offline_review_bundle_ui");
    let forbidden = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("Draw2dColor::", "Rgba"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
        concat!("/", "/"),
        concat!("/", "*"),
    ];
    let entries = std::fs::read_dir(dir).ok();
    assert!(entries.is_some());
    if let Some(iter) = entries {
        for entry in iter.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("rs")
                && let Ok(content) = std::fs::read_to_string(&path)
            {
                for token in forbidden {
                    assert!(
                        !content.contains(token),
                        "forbidden token detected in {}: {}",
                        path.display(),
                        token
                    );
                }
            }
        }
    }
}
