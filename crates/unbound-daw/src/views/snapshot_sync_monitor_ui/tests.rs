use unbound_ui::math::{Rect, Vec2};

use crate::views::snapshot_sync_monitor_ui::SnapshotSyncStudioView;
use crate::views::snapshot_sync_monitor_ui::copy::{
    COPY_LOCK_LOCKED, UI_COPY_CATALOG, format_count, format_signed_ms, format_signed_ppm,
    format_unsigned_ms,
};
use crate::views::snapshot_sync_monitor_ui::layout::SnapshotSyncLayout;
use crate::views::snapshot_sync_monitor_ui::state::{
    DiffDomainRowSnapshot, MAX_OFFSET_HISTORY_POINTS, SNAPSHOT_SYNC_STUDIO_MAX_PRIMITIVES,
    SnapshotSyncColors, SnapshotSyncTab, SnapshotSyncUiCommand, SnapshotSyncUiSnapshot,
    SyncMonitorSnapshot,
};
use crate::views::studio_theme::ssot::DawThemeId;

fn center_of(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

#[test]
fn primitive_budget_under_limit_all_tabs_1280x720() {
    let viewport = Vec2::new(1280.0, 720.0);
    for tab in SnapshotSyncTab::ALL {
        let mut snap = SnapshotSyncUiSnapshot::sample_seven_domains();
        snap.active_tab = tab;
        let view = SnapshotSyncStudioView::new(snap);
        let frame = view.render_draw2d(viewport, DawThemeId::Dark);
        assert!(frame.primitive_count > 0);
        assert!(frame.primitive_count <= SNAPSHOT_SYNC_STUDIO_MAX_PRIMITIVES);
        assert_eq!(frame.primitive_count, frame.commands.len());
    }
}

#[test]
fn primitive_budget_under_limit_all_tabs_1920x1080() {
    let viewport = Vec2::new(1920.0, 1080.0);
    for tab in SnapshotSyncTab::ALL {
        let mut snap = SnapshotSyncUiSnapshot::sample_seven_domains();
        snap.active_tab = tab;
        let view = SnapshotSyncStudioView::new(snap);
        let frame = view.render_draw2d(viewport, DawThemeId::Light);
        assert!(frame.primitive_count <= SNAPSHOT_SYNC_STUDIO_MAX_PRIMITIVES);
    }
}

#[test]
fn joint_primitive_budget_with_w4_ceiling_holds() {
    const W4_MAX_PRIMITIVES: usize = 1150;
    const JOINT_CEILING: usize = 2400;
    let combined = W4_MAX_PRIMITIVES + SNAPSHOT_SYNC_STUDIO_MAX_PRIMITIVES;
    assert_eq!(combined, 2100);
    const _: () = assert!(W4_MAX_PRIMITIVES + SNAPSHOT_SYNC_STUDIO_MAX_PRIMITIVES <= JOINT_CEILING);
}

#[test]
fn all_four_themes_render_distinct_surfaces() {
    let viewport = Vec2::new(1280.0, 720.0);
    let view = SnapshotSyncStudioView::new(SnapshotSyncUiSnapshot::sample_seven_domains());
    let mut colors = Vec::new();
    for theme_id in DawThemeId::ALL {
        let frame = view.render_draw2d(viewport, theme_id);
        assert_eq!(frame.theme_id, theme_id);
        assert!(frame.primitive_count <= SNAPSHOT_SYNC_STUDIO_MAX_PRIMITIVES);
        colors.push(SnapshotSyncColors::for_theme(theme_id).canvas_bg);
    }
    assert_ne!(colors[0], colors[1]);
    assert_ne!(colors[0], colors[2]);
    assert_ne!(colors[0], colors[3]);
}

#[test]
fn ui_copy_catalog_is_non_empty_and_simplified_chinese() {
    assert!(UI_COPY_CATALOG.len() >= 40);
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
    }
}

#[test]
fn hit_test_selects_all_three_tabs() {
    let viewport = Vec2::new(1280.0, 720.0);
    let layout = SnapshotSyncLayout::compute(viewport);
    let view = SnapshotSyncStudioView::new(SnapshotSyncUiSnapshot::sample_seven_domains());
    for (idx, expected_tab) in SnapshotSyncTab::ALL.iter().enumerate() {
        let cmd = view.handle_pointer_down(viewport, center_of(layout.tab_rects[idx]));
        assert_eq!(cmd, Some(SnapshotSyncUiCommand::SelectTab(*expected_tab)));
    }
}

#[test]
fn hit_test_triggers_swap_export_and_resync() {
    let viewport = Vec2::new(1280.0, 720.0);
    let layout = SnapshotSyncLayout::compute(viewport);
    let view = SnapshotSyncStudioView::new(SnapshotSyncUiSnapshot::sample_seven_domains());
    assert_eq!(
        view.handle_pointer_down(viewport, center_of(layout.swap_btn_rect)),
        Some(SnapshotSyncUiCommand::SwapBaseAndTarget)
    );
    assert_eq!(
        view.handle_pointer_down(viewport, center_of(layout.export_btn_rect)),
        Some(SnapshotSyncUiCommand::ExportPatchBundle)
    );
    assert_eq!(
        view.handle_pointer_down(viewport, center_of(layout.resync_btn_rect)),
        Some(SnapshotSyncUiCommand::TriggerManualResync)
    );
}

#[test]
fn patch_apply_blocked_when_gate_closed() {
    let viewport = Vec2::new(1280.0, 720.0);
    let layout = SnapshotSyncLayout::compute(viewport);
    let mut snap = SnapshotSyncUiSnapshot::sample_seven_domains();
    snap.can_apply_patch = false;
    snap.total_conflicts = 2;
    let view = SnapshotSyncStudioView::new(snap);
    assert_eq!(
        view.handle_pointer_down(viewport, center_of(layout.apply_btn_rect)),
        None
    );
}

#[test]
fn patch_apply_allowed_when_gate_open() {
    let viewport = Vec2::new(1280.0, 720.0);
    let layout = SnapshotSyncLayout::compute(viewport);
    let mut snap = SnapshotSyncUiSnapshot::sample_seven_domains();
    snap.can_apply_patch = true;
    let view = SnapshotSyncStudioView::new(snap);
    assert_eq!(
        view.handle_pointer_down(viewport, center_of(layout.apply_btn_rect)),
        Some(SnapshotSyncUiCommand::ApplyVerifiedPatch)
    );
}

#[test]
fn out_of_bounds_and_non_finite_pointers_return_none() {
    let viewport = Vec2::new(1280.0, 720.0);
    let view = SnapshotSyncStudioView::new(SnapshotSyncUiSnapshot::sample_seven_domains());
    assert_eq!(
        view.handle_pointer_down(viewport, Vec2::new(-10.0, 20.0)),
        None
    );
    assert_eq!(
        view.handle_pointer_down(viewport, Vec2::new(2000.0, 20.0)),
        None
    );
    assert_eq!(
        view.handle_pointer_down(viewport, Vec2::new(f32::NAN, 20.0)),
        None
    );
    assert_eq!(
        view.handle_pointer_down(viewport, Vec2::new(20.0, f32::INFINITY)),
        None
    );
}

#[test]
fn empty_domain_rows_and_empty_history_render_safely() {
    let viewport = Vec2::new(1280.0, 720.0);
    let mut snap = SnapshotSyncUiSnapshot {
        active_tab: SnapshotSyncTab::MerkleDiffTree,
        base_snapshot_label: "基线".to_string(),
        target_snapshot_label: "目标".to_string(),
        merkle_root_short_hex: "00000000".to_string(),
        total_changed_entities: 0,
        total_conflicts: 0,
        domain_rows: Vec::new(),
        sync_monitor: SyncMonitorSnapshot {
            lock_state_label_zh: COPY_LOCK_LOCKED.to_string(),
            offset_ms: f32::NAN,
            rtt_ms: f32::INFINITY,
            drift_ppm: f32::NEG_INFINITY,
            hard_resync_count: 0,
            offset_history_ms: Vec::new(),
        },
        can_apply_patch: false,
    };
    let mut view = SnapshotSyncStudioView::new(snap.clone());
    let f1 = view.render_draw2d(viewport, DawThemeId::Dark);
    assert!(f1.primitive_count <= SNAPSHOT_SYNC_STUDIO_MAX_PRIMITIVES);

    snap.active_tab = SnapshotSyncTab::PlaybackSyncMonitor;
    view.sync_snapshot(snap);
    let f2 = view.render_draw2d(viewport, DawThemeId::WarmAnalog);
    assert!(f2.primitive_count <= SNAPSHOT_SYNC_STUDIO_MAX_PRIMITIVES);
}

#[test]
fn offset_history_with_non_finite_and_excess_points_clamped() {
    let viewport = Vec2::new(1280.0, 720.0);
    let mut snap = SnapshotSyncUiSnapshot::sample_seven_domains();
    snap.active_tab = SnapshotSyncTab::PlaybackSyncMonitor;
    snap.sync_monitor.offset_history_ms = (0..(MAX_OFFSET_HISTORY_POINTS + 16))
        .map(|i| {
            if i.is_multiple_of(5) {
                f32::NAN
            } else {
                i as f32 * 0.1
            }
        })
        .collect();
    let view = SnapshotSyncStudioView::new(snap);
    let frame = view.render_draw2d(viewport, DawThemeId::HighContrast);
    assert!(frame.primitive_count <= SNAPSHOT_SYNC_STUDIO_MAX_PRIMITIVES);
}

#[test]
fn conflict_row_renders_in_merkle_diff_tab() {
    let viewport = Vec2::new(1280.0, 720.0);
    let mut snap = SnapshotSyncUiSnapshot::sample_seven_domains();
    snap.total_conflicts = 1;
    snap.can_apply_patch = false;
    snap.domain_rows.push(DiffDomainRowSnapshot {
        domain_label_zh: "附加冲突域".to_string(),
        changed_count: 3,
        skipped_unchanged: false,
        conflict_count: 1,
        root_short_hex: "deadbeef".to_string(),
    });
    let view = SnapshotSyncStudioView::new(snap);
    let frame = view.render_draw2d(viewport, DawThemeId::Dark);
    assert!(frame.primitive_count <= SNAPSHOT_SYNC_STUDIO_MAX_PRIMITIVES);
}

#[test]
fn format_helpers_sanitize_non_finite_values() {
    assert!(format_signed_ms(f32::NAN).contains("0.00"));
    assert!(format_signed_ms(1.25).starts_with('+'));
    assert!(format_unsigned_ms(-3.0).contains("0.00"));
    assert!(format_signed_ppm(f32::INFINITY).contains("0.0"));
    assert!(format_signed_ppm(12.3).starts_with('+'));
    assert!(format_count(4).contains('4'));
}

#[test]
fn sample_has_seven_domains_and_four_skipped() {
    let snap = SnapshotSyncUiSnapshot::sample_seven_domains();
    assert_eq!(snap.domain_rows.len(), 7);
    assert_eq!(snap.skipped_domain_count(), 4);
    assert_eq!(
        snap.sync_monitor.offset_history_ms.len(),
        MAX_OFFSET_HISTORY_POINTS
    );
}

#[test]
fn source_hygiene_guard_for_module() {
    let sources = [
        include_str!("mod.rs"),
        include_str!("copy.rs"),
        include_str!("state.rs"),
        include_str!("layout.rs"),
        include_str!("render.rs"),
        include_str!("hit_test.rs"),
    ];
    let banned = [
        concat!("un", "safe "),
        concat!("ex", "tern "),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("Draw2dColor::", "Rgba"),
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
    ];
    for src in sources {
        for token in banned {
            assert!(!src.contains(token));
        }
    }
}
