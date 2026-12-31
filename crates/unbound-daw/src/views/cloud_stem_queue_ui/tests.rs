use crate::views::studio_theme::DawThemeId;

use super::copy::{
    UI_COPY_CATALOG, all_copy_entries, format_bandwidth_label, format_chunk_progress,
    format_retry_count,
};
use super::layout::{CloudStemQueueHitTarget, compute_layout, hit_test_queue_ui};
use super::render::{build_cloud_stem_queue_draw_list, render_cloud_stem_queue_with_stats};
use super::state::{
    CloudStemQueueAction, CloudStemQueuePalette, CloudStemQueueViewModel, MAX_DRAW2D_PRIMITIVES_W4,
    MAX_VISIBLE_QUEUE_ROWS, QueueFilterTab, apply_queue_action, sample_high_load_view_model,
};

#[test]
fn four_themes_render_with_distinct_tokens() {
    let mut canvas_colors = Vec::new();
    let mut text_colors = Vec::new();
    for theme_id in DawThemeId::ALL {
        let palette = CloudStemQueuePalette::for_theme(theme_id);
        canvas_colors.push(palette.canvas_bg);
        text_colors.push(palette.text_primary);
        let vm = sample_high_load_view_model(theme_id, 12);
        let (cmds, stats) = render_cloud_stem_queue_with_stats(&vm, 1280.0, 800.0);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_primitives);
        assert!(stats.total_primitives <= MAX_DRAW2D_PRIMITIVES_W4);
        assert!(stats.rendered_rows > 0);
    }
    assert_ne!(canvas_colors[0], canvas_colors[1]);
    assert_ne!(canvas_colors[0], canvas_colors[2]);
    assert_ne!(canvas_colors[0], canvas_colors[3]);
    assert_ne!(text_colors[0], text_colors[1]);
}

#[test]
fn high_load_128_rows_within_primitive_budget() {
    for theme_id in DawThemeId::ALL {
        let mut vm = sample_high_load_view_model(theme_id, 128);
        for tab in QueueFilterTab::ALL {
            vm.active_filter = tab;
            let (cmds, stats) = render_cloud_stem_queue_with_stats(&vm, 1440.0, 1200.0);
            assert!(cmds.len() <= MAX_DRAW2D_PRIMITIVES_W4);
            assert!(stats.total_primitives <= MAX_DRAW2D_PRIMITIVES_W4);
            assert!(stats.rendered_rows <= MAX_VISIBLE_QUEUE_ROWS);
        }
    }
}

#[test]
fn copy_catalog_all_non_empty_simplified_chinese() {
    let entries = all_copy_entries();
    assert_eq!(entries.len(), 34);
    for entry in entries {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

#[test]
fn filter_tab_switching_and_empty_state() {
    let mut vm = CloudStemQueueViewModel::default();
    let (cmds, stats) = render_cloud_stem_queue_with_stats(&vm, 1024.0, 720.0);
    assert_eq!(stats.rendered_rows, 0);
    assert!(cmds.len() <= MAX_DRAW2D_PRIMITIVES_W4);
    assert!(apply_queue_action(
        &mut vm,
        CloudStemQueueAction::SelectFilter(QueueFilterTab::Failed)
    ));
    assert_eq!(vm.active_filter, QueueFilterTab::Failed);
    assert!(!apply_queue_action(
        &mut vm,
        CloudStemQueueAction::SelectFilter(QueueFilterTab::Failed)
    ));
}

#[test]
fn virtual_window_clamping_and_scroll_bounds() {
    let vm = sample_high_load_view_model(DawThemeId::Dark, 128);
    let head = vm.visible_window_indices(0, 12);
    assert_eq!(head.len(), 12);
    assert_eq!(head[0], 0);
    let tail = vm.visible_window_indices(999, 12);
    assert_eq!(tail.len(), 12);
    assert_eq!(tail[11], 127);
    let capped = vm.visible_window_indices(0, 50);
    assert_eq!(capped.len(), MAX_VISIBLE_QUEUE_ROWS);
}

#[test]
fn compact_standard_and_4k_viewports_valid() {
    let vm = sample_high_load_view_model(DawThemeId::WarmAnalog, 32);
    for (w, h) in [
        (320.0, 220.0),
        (1280.0, 720.0),
        (3840.0, 2160.0),
        (f32::NAN, -10.0),
    ] {
        let layout = compute_layout(w, h, vm.rows.len());
        assert!(layout.root_rect.size.x >= 360.0);
        assert!(layout.root_rect.size.y >= 260.0);
        assert!(
            layout.table_rect.origin.y >= layout.tab_bar_rect.origin.y + layout.tab_bar_rect.size.y
        );
        let cmds = build_cloud_stem_queue_draw_list(&vm, w, h);
        assert!(cmds.len() <= MAX_DRAW2D_PRIMITIVES_W4);
    }
}

#[test]
fn hit_test_tabs_rows_and_footer_actions() {
    let layout = compute_layout(1280.0, 800.0, 10);
    let tab_rect = layout.filter_tab_rects[2];
    assert_eq!(
        hit_test_queue_ui(&layout, tab_rect.origin.x + 8.0, tab_rect.origin.y + 8.0),
        Some(CloudStemQueueHitTarget::FilterTab(
            QueueFilterTab::Downloading
        ))
    );
    let row_rect = layout.row_rects[0];
    assert_eq!(
        hit_test_queue_ui(&layout, row_rect.origin.x + 12.0, row_rect.origin.y + 12.0),
        Some(CloudStemQueueHitTarget::Row(0))
    );
    let retry_rect = layout.action_rects[2];
    assert_eq!(
        hit_test_queue_ui(
            &layout,
            retry_rect.origin.x + 8.0,
            retry_rect.origin.y + 8.0
        ),
        Some(CloudStemQueueHitTarget::ActionRetry)
    );
    assert_eq!(hit_test_queue_ui(&layout, f32::NAN, 10.0), None);
}

#[test]
fn peak_alert_badge_counted_and_rendered() {
    let vm = sample_high_load_view_model(DawThemeId::HighContrast, 20);
    let (_cmds, stats) = render_cloud_stem_queue_with_stats(&vm, 1280.0, 960.0);
    assert!(stats.peak_alert_rows > 0);
}

#[test]
fn queue_action_state_transitions() {
    let mut vm = sample_high_load_view_model(DawThemeId::Dark, 6);
    assert!(apply_queue_action(
        &mut vm,
        CloudStemQueueAction::PauseTask(0)
    ));
    assert_eq!(vm.rows[0].status_label, UI_COPY_CATALOG.status_paused);
    assert!(apply_queue_action(
        &mut vm,
        CloudStemQueueAction::ResumeTask(0)
    ));
    assert_eq!(vm.rows[0].status_label, UI_COPY_CATALOG.status_uploading);
    assert!(apply_queue_action(
        &mut vm,
        CloudStemQueueAction::RetryTask(4)
    ));
    assert_eq!(vm.rows[4].status_label, UI_COPY_CATALOG.status_retrying);
    assert!(vm.rows[4].retry_attempts >= 1);
    assert!(apply_queue_action(
        &mut vm,
        CloudStemQueueAction::CancelTask(1)
    ));
    assert_eq!(vm.rows[1].status_label, UI_COPY_CATALOG.status_cancelled);
    assert!(apply_queue_action(
        &mut vm,
        CloudStemQueueAction::SwitchTheme(DawThemeId::Light)
    ));
    assert_eq!(vm.theme_id, DawThemeId::Light);
}

#[test]
fn bandwidth_and_chunk_formatters() {
    assert_eq!(format_bandwidth_label(512), "带宽 512 千位/秒");
    assert_eq!(format_bandwidth_label(12_800), "带宽 12.8 兆位/秒");
    assert_eq!(format_chunk_progress(32, 64, 150), "100% · 32/64 片");
    assert_eq!(format_retry_count(0), "首次传输");
    assert_eq!(format_retry_count(3), "已重试 3 次");
}

#[test]
fn source_hygiene_zero_forbidden_patterns() {
    let files = [
        include_str!("mod.rs"),
        include_str!("copy.rs"),
        include_str!("state.rs"),
        include_str!("layout.rs"),
        include_str!("render.rs"),
        include_str!("tests.rs"),
    ];
    let forbidden = [
        concat!("Draw2dColor::", "Rgba"),
        concat!("un", "safe"),
        concat!("ext", "ern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("unw", "rap("),
        concat!("exp", "ect("),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
        concat!("/", "/"),
        concat!("/", "*"),
    ];
    for source in files {
        for needle in forbidden {
            assert!(!source.contains(needle));
        }
    }
}
