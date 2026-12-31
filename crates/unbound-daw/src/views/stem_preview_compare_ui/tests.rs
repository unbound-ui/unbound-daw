use unbound_ui::widgets::Draw2dCommand;

use crate::views::stem_preview_compare_ui::{
    CompareSlotTab, MAX_PREVIEW_COMPARE_PRIMITIVES, MAX_VISIBLE_PREVIEW_REGIONS,
    MAX_VISIBLE_SNAPSHOT_ITEMS, PreviewRegionStrip, SnapshotIndicatorItem,
    StemPreviewCompareViewModel, UI_COPY_CATALOG, build_compare_commands, count_compare_primitives,
    render_stem_preview_compare,
};
use crate::views::studio_theme::DawThemeId;

fn sample_full_vm(region_count: usize, snapshot_count: usize) -> StemPreviewCompareViewModel {
    let region_strips = (0..region_count)
        .map(|idx| {
            let start = (idx as f32 * 0.05).min(0.85);
            let end = (start + 0.12).min(1.0);
            PreviewRegionStrip {
                region_id: idx as u64 + 1,
                start_ratio: start,
                end_ratio: end,
                gain_db: (idx as f32 - 8.0) * 1.5,
                muted: idx % 3 == 0,
                solo: idx % 3 == 1,
            }
        })
        .collect();
    let snapshots = (0..snapshot_count)
        .map(|idx| SnapshotIndicatorItem {
            snapshot_id: idx as u64 + 100,
            label: format!("快照 {}", idx + 1),
            is_current: idx == 0,
        })
        .collect();
    StemPreviewCompareViewModel {
        active_slot: CompareSlotTab::SlotA,
        can_undo: true,
        can_redo: true,
        region_strips,
        snapshots,
    }
}

#[test]
fn empty_vm_renders_within_budget() {
    let vm = StemPreviewCompareViewModel::default();
    let stats = render_stem_preview_compare(&vm, DawThemeId::Dark, 960.0, 640.0);
    assert_eq!(stats.rendered_regions, 0);
    assert_eq!(stats.rendered_snapshots, 0);
    assert_eq!(stats.theme_id, DawThemeId::Dark);
    assert!(stats.primitive_count > 0);
    assert!(stats.primitive_count <= MAX_PREVIEW_COMPARE_PRIMITIVES);
}

#[test]
fn full_load_stays_under_950_primitives() {
    let vm = sample_full_vm(MAX_VISIBLE_PREVIEW_REGIONS, MAX_VISIBLE_SNAPSHOT_ITEMS);
    let stats = render_stem_preview_compare(&vm, DawThemeId::Dark, 1024.0, 768.0);
    assert_eq!(stats.rendered_regions, MAX_VISIBLE_PREVIEW_REGIONS);
    assert_eq!(stats.rendered_snapshots, MAX_VISIBLE_SNAPSHOT_ITEMS);
    assert!(stats.primitive_count <= 950);
    assert!(stats.primitive_count <= MAX_PREVIEW_COMPARE_PRIMITIVES);
}

#[test]
fn overflow_load_truncates_to_visible_limits() {
    let vm = sample_full_vm(32, 16);
    let stats = render_stem_preview_compare(&vm, DawThemeId::Light, 1280.0, 800.0);
    assert_eq!(stats.rendered_regions, MAX_VISIBLE_PREVIEW_REGIONS);
    assert_eq!(stats.rendered_snapshots, MAX_VISIBLE_SNAPSHOT_ITEMS);
    assert!(stats.primitive_count <= MAX_PREVIEW_COMPARE_PRIMITIVES);
}

#[test]
fn all_four_themes_render_identically_in_budget() {
    let vm = sample_full_vm(8, 4);
    let base_count = count_compare_primitives(&vm);
    for theme_id in DawThemeId::ALL {
        let stats = render_stem_preview_compare(&vm, theme_id, 960.0, 720.0);
        assert_eq!(stats.theme_id, theme_id);
        assert_eq!(stats.primitive_count, base_count);
        assert!(stats.primitive_count <= MAX_PREVIEW_COMPARE_PRIMITIVES);
    }
}

#[test]
fn count_matches_render_stats_across_slots() {
    for slot in [
        CompareSlotTab::BypassDry,
        CompareSlotTab::SlotA,
        CompareSlotTab::SlotB,
    ] {
        let mut vm = sample_full_vm(6, 3);
        vm.active_slot = slot;
        let expected = count_compare_primitives(&vm);
        let stats = render_stem_preview_compare(&vm, DawThemeId::WarmAnalog, 960.0, 720.0);
        assert_eq!(stats.primitive_count, expected);
    }
}

#[test]
fn muted_and_solo_regions_emit_badge_commands() {
    let vm = StemPreviewCompareViewModel {
        active_slot: CompareSlotTab::SlotB,
        can_undo: false,
        can_redo: false,
        region_strips: vec![
            PreviewRegionStrip {
                region_id: 1,
                start_ratio: 0.1,
                end_ratio: 0.4,
                gain_db: 0.0,
                muted: true,
                solo: false,
            },
            PreviewRegionStrip {
                region_id: 2,
                start_ratio: 0.5,
                end_ratio: 0.9,
                gain_db: 3.5,
                muted: false,
                solo: true,
            },
        ],
        snapshots: Vec::new(),
    };
    let (cmds, rendered_regions, rendered_snapshots) =
        build_compare_commands(&vm, DawThemeId::HighContrast, 960.0, 640.0);
    assert_eq!(rendered_regions, 2);
    assert_eq!(rendered_snapshots, 0);
    let has_muted_text = cmds
        .iter()
        .any(|cmd| matches!(cmd, Draw2dCommand::Text { text, .. } if text == "静音"));
    let has_solo_text = cmds
        .iter()
        .any(|cmd| matches!(cmd, Draw2dCommand::Text { text, .. } if text == "独奏"));
    assert!(has_muted_text);
    assert!(has_solo_text);
}

#[test]
fn undo_redo_flags_preserve_primitive_count() {
    let mut vm = sample_full_vm(4, 2);
    vm.can_undo = false;
    vm.can_redo = false;
    let disabled_count = count_compare_primitives(&vm);
    vm.can_undo = true;
    vm.can_redo = true;
    let enabled_count = count_compare_primitives(&vm);
    assert_eq!(disabled_count, enabled_count);
}

#[test]
fn non_finite_inputs_produce_finite_geometry() {
    let vm = StemPreviewCompareViewModel {
        active_slot: CompareSlotTab::SlotA,
        can_undo: true,
        can_redo: false,
        region_strips: vec![PreviewRegionStrip {
            region_id: 99,
            start_ratio: f32::NAN,
            end_ratio: f32::INFINITY,
            gain_db: f32::NEG_INFINITY,
            muted: false,
            solo: false,
        }],
        snapshots: vec![SnapshotIndicatorItem {
            snapshot_id: 1,
            label: String::from("异常边界快照"),
            is_current: true,
        }],
    };
    let (cmds, _, _) = build_compare_commands(&vm, DawThemeId::Dark, f32::NAN, -100.0);
    for cmd in &cmds {
        if let Draw2dCommand::RoundedRect { rect, .. } = cmd {
            assert!(rect.origin.x.is_finite());
            assert!(rect.origin.y.is_finite());
            assert!(rect.width().is_finite());
            assert!(rect.height().is_finite());
        }
    }
}

#[test]
fn ui_copy_catalog_is_non_empty_and_clean() {
    let required_keys = [
        "title",
        "subtitle",
        "slot_dry",
        "slot_a",
        "slot_b",
        "btn_undo",
        "btn_redo",
        "btn_rollback",
        "badge_muted",
        "badge_solo",
        "empty_regions",
        "empty_snapshots",
    ];
    for key in required_keys {
        let found = UI_COPY_CATALOG.iter().find(|(k, _)| *k == key);
        assert!(found.is_some());
        if let Some((_, value)) = found {
            assert!(!value.trim().is_empty());
            assert!(value.chars().any(|ch| !ch.is_ascii()));
            assert!(!value.contains("TODO"));
            assert!(!value.contains("ADR-"));
            assert!(!value.contains("stem_preview_compare_ui"));
        }
    }
}

#[test]
fn joint_budget_headroom_matches_rfc_limit() {
    let w4_budget_limit = 1150;
    let vm = sample_full_vm(MAX_VISIBLE_PREVIEW_REGIONS, MAX_VISIBLE_SNAPSHOT_ITEMS);
    let w5_actual = count_compare_primitives(&vm);
    assert!(w5_actual <= MAX_PREVIEW_COMPARE_PRIMITIVES);
    assert!(w4_budget_limit + w5_actual <= 2100);
}
