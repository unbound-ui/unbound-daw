use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::edl_foley_marker_ui::copy::{
    UI_COPY_CATALOG, format_alignment_summary_zh, format_marker_count_zh, format_overflow_zh,
    marker_filter_label_zh,
};
use crate::views::edl_foley_marker_ui::layout::{
    EdlFoleyColors, EdlFoleyLayoutMetrics, build_edl_foley_draw_commands,
    build_edl_foley_layout_budget, hit_test_edl_foley_panel,
};
use crate::views::edl_foley_marker_ui::state::{
    ConformRowSummary, EDL_FOLEY_MARKER_PRIMITIVE_BUDGET, EdlFoleyPanelAction,
    EdlFoleyPanelSnapshot, FoleyMarkerRowSummary, MarkerFilterKind, aligned_conform_count,
    apply_edl_foley_action, confirmed_marker_count, filtered_markers, unaligned_conform_count,
};
use crate::views::studio_theme::DawThemeId;

fn sample_snapshot(conform_count: usize, marker_count: usize) -> EdlFoleyPanelSnapshot {
    let layers = ["脚步", "衣物", "道具", "撞击", "自定义"];
    let conform_rows = (0..conform_count)
        .map(|idx| ConformRowSummary {
            event_no: (idx + 1) as u32,
            clip_name: format!("场次镜头_{:03}", idx + 1),
            src_tc: format!("01:{:02}:{:02}:00", (idx / 60) % 60, idx % 60),
            rec_tc: format!("01:{:02}:{:02}:00", (idx / 60) % 60, idx % 60),
            change_label_zh: if idx % 3 == 0 {
                String::from("滑移")
            } else {
                String::from("对齐")
            },
            aligned: idx % 3 != 0,
        })
        .collect();

    let marker_rows = (0..marker_count)
        .map(|idx| FoleyMarkerRowSummary {
            marker_id: (idx + 1) as u64,
            tc: format!("01:{:02}:{:02}:{:02}", (idx / 60) % 60, idx % 60, idx % 24),
            layer_label_zh: String::from(layers[idx % layers.len()]),
            ucs_category: format!("拟音编码-{:03}", idx % 100),
            confirmed: idx % 2 == 0,
        })
        .collect();

    EdlFoleyPanelSnapshot {
        doc_title: String::from("第一卷锁画场记"),
        format_label_zh: String::from("剪辑表"),
        filter: MarkerFilterKind::All,
        conform_rows,
        marker_rows,
        dry_run_ready: false,
    }
}

#[test]
fn large_list_budget_stays_within_limit() {
    let snapshot = sample_snapshot(1000, 1000);
    for (w, h) in [(1280, 720), (1920, 1080), (3840, 2160)] {
        let report = build_edl_foley_layout_budget(&snapshot, w, h);
        assert!(report.within_budget);
        assert_eq!(report.budget_limit, EDL_FOLEY_MARKER_PRIMITIVE_BUDGET);
        assert!(report.total_primitives <= EDL_FOLEY_MARKER_PRIMITIVE_BUDGET);
        assert!(report.total_primitives > 0);
    }
}

#[test]
fn empty_snapshot_renders_safely_within_budget() {
    let snapshot = EdlFoleyPanelSnapshot::default();
    let report = build_edl_foley_layout_budget(&snapshot, 1280, 720);
    assert!(report.within_budget);
    assert!(report.total_primitives > 0);
    assert!(report.total_primitives <= EDL_FOLEY_MARKER_PRIMITIVE_BUDGET);
}

#[test]
fn filter_switching_is_deterministic() {
    let mut snapshot = sample_snapshot(4, 15);
    assert_eq!(filtered_markers(&snapshot).len(), 15);

    assert!(apply_edl_foley_action(
        &mut snapshot,
        EdlFoleyPanelAction::SetFilter(MarkerFilterKind::Footsteps)
    ));
    assert!(!apply_edl_foley_action(
        &mut snapshot,
        EdlFoleyPanelAction::SetFilter(MarkerFilterKind::Footsteps)
    ));
    assert_eq!(filtered_markers(&snapshot).len(), 3);

    assert!(apply_edl_foley_action(
        &mut snapshot,
        EdlFoleyPanelAction::SetFilter(MarkerFilterKind::UnconfirmedOnly)
    ));
    let unconfirmed = filtered_markers(&snapshot);
    assert!(!unconfirmed.is_empty());
    assert!(unconfirmed.iter().all(|row| !row.confirmed));
}

#[test]
fn confirm_marker_updates_state_once() {
    let mut snapshot = sample_snapshot(2, 6);
    let target_id = 2;
    let before = confirmed_marker_count(&snapshot);
    assert!(apply_edl_foley_action(
        &mut snapshot,
        EdlFoleyPanelAction::ConfirmMarker(target_id)
    ));
    assert_eq!(confirmed_marker_count(&snapshot), before + 1);
    assert!(!apply_edl_foley_action(
        &mut snapshot,
        EdlFoleyPanelAction::ConfirmMarker(target_id)
    ));
}

#[test]
fn dry_run_export_requires_aligned_and_confirmed() {
    let mut snapshot = sample_snapshot(3, 4);
    assert!(!apply_edl_foley_action(
        &mut snapshot,
        EdlFoleyPanelAction::RunDryRunExport
    ));
    assert!(!snapshot.dry_run_ready);

    for row in &mut snapshot.conform_rows {
        row.aligned = true;
    }
    for row in &mut snapshot.marker_rows {
        row.confirmed = true;
    }
    assert!(apply_edl_foley_action(
        &mut snapshot,
        EdlFoleyPanelAction::RunDryRunExport
    ));
    assert!(snapshot.dry_run_ready);
}

#[test]
fn all_four_themes_render_distinct_palettes() {
    let mut backgrounds = Vec::new();
    for theme_id in DawThemeId::ALL {
        let colors = EdlFoleyColors::for_theme(theme_id);
        assert_eq!(colors.transparent, Draw2dColor::Token(Token::NONE));
        let cmds = build_edl_foley_draw_commands(&sample_snapshot(6, 6), theme_id, 1280, 720);
        assert!(cmds.len() <= EDL_FOLEY_MARKER_PRIMITIVE_BUDGET);
        backgrounds.push(colors.panel_bg);
    }
    assert_ne!(backgrounds[0], backgrounds[1]);
    assert_ne!(backgrounds[0], backgrounds[2]);
    assert_ne!(backgrounds[0], backgrounds[3]);
}

#[test]
fn copy_catalog_contains_only_simplified_chinese_entries() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(entry.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        assert!(!entry.chars().any(|c| c.is_ascii_alphabetic()));
    }
}

#[test]
fn format_helpers_produce_expected_chinese_strings() {
    assert_eq!(format_alignment_summary_zh(8, 2), "对齐 8 · 偏差 2");
    assert_eq!(format_marker_count_zh(12, 100), "显示 12 / 共 100 条");
    assert_eq!(format_overflow_zh(16, 1000), "已按视口裁剪显示 16 / 1000 条");
    for filter in MarkerFilterKind::ALL {
        assert!(!marker_filter_label_zh(filter).is_empty());
    }
}

#[test]
fn alignment_counters_match_rows() {
    let snapshot = sample_snapshot(10, 5);
    assert_eq!(aligned_conform_count(&snapshot), 6);
    assert_eq!(unaligned_conform_count(&snapshot), 4);
    assert_eq!(
        aligned_conform_count(&snapshot) + unaligned_conform_count(&snapshot),
        snapshot.conform_rows.len()
    );
}

#[test]
fn hit_test_filter_buttons_and_dry_run_export() {
    let snapshot = sample_snapshot(6, 6);
    let metrics = EdlFoleyLayoutMetrics::new(1280, 720);

    for (idx, expected) in MarkerFilterKind::ALL.iter().enumerate() {
        let rect = metrics.filter_button_rect(idx);
        let action = hit_test_edl_foley_panel(
            &snapshot,
            1280,
            720,
            rect.origin.x + rect.size.x * 0.5,
            rect.origin.y + rect.size.y * 0.5,
        );
        assert_eq!(action, Some(EdlFoleyPanelAction::SetFilter(*expected)));
    }

    let dry_rect = metrics.dry_run_button_rect;
    let dry_action = hit_test_edl_foley_panel(
        &snapshot,
        1280,
        720,
        dry_rect.origin.x + dry_rect.size.x * 0.5,
        dry_rect.origin.y + dry_rect.size.y * 0.5,
    );
    assert_eq!(dry_action, Some(EdlFoleyPanelAction::RunDryRunExport));
}

#[test]
fn hit_test_confirm_button_returns_expected_marker_id() {
    let snapshot = sample_snapshot(4, 5);
    let metrics = EdlFoleyLayoutMetrics::new(1280, 720);
    let rect = metrics.confirm_button_rect(1);
    let action = hit_test_edl_foley_panel(
        &snapshot,
        1280,
        720,
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    );
    assert_eq!(action, Some(EdlFoleyPanelAction::ConfirmMarker(2)));
}

#[test]
fn draw_commands_use_token_none_for_transparent_fills_and_strokes() {
    let snapshot = sample_snapshot(5, 5);
    let cmds = build_edl_foley_draw_commands(&snapshot, DawThemeId::Dark, 1280, 720);
    let transparent_count = cmds
        .iter()
        .filter(|cmd| match cmd {
            Draw2dCommand::RoundedRect { fill, stroke, .. } => {
                *fill == Draw2dColor::Token(Token::NONE)
                    || *stroke == Draw2dColor::Token(Token::NONE)
            }
            _ => false,
        })
        .count();
    assert!(transparent_count > 0);
}
