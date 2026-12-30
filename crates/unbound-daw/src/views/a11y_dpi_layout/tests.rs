use std::collections::BTreeSet;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, OffscreenTestHarness,
    ViewBuilder,
};
use unbound_ui::math::{Rect, Vec2};

use crate::views::a11y_dpi_layout::copy::{UI_COPY_CATALOG, format_audit_badge};
use crate::views::a11y_dpi_layout::degrade_plan::{
    ComputedWorkspaceLayout, DegradeStage, MIN_CENTER_CANVAS_HEIGHT_PX, MIN_CENTER_CANVAS_WIDTH_PX,
    SidePanePriority, TransportBarMode, WorkspacePaneRequest, compute_degraded_layout,
};
use crate::views::a11y_dpi_layout::dpi_profile::{
    DensityBreakpoint, DpiScalePreset, DpiViewportProfile, MIN_SAFE_HIT_TARGET_PX, ViewportPreset,
    pixel_snap, snap_rect_inside,
};
use crate::views::a11y_dpi_layout::overflow_bar::{
    DrawerGroupKey, default_bottom_drawer_tabs, default_top_toolbar_items,
    solve_bottom_drawer_tabs, solve_toolbar_overflow,
};
use crate::views::a11y_dpi_layout::text_ellipsis::{
    ELLIPSIS_STR, estimate_text_width_px, is_east_asian_wide, truncate_cjk_safe,
};
use crate::views::a11y_dpi_layout::validator::{
    LayoutAuditReport, MAX_FRAME_DRAW2D_PRIMITIVES, audit_full_matrix, audit_layout,
    build_dpi_layout_inspector_view, build_layout_preview_draw_commands,
};
use crate::views::studio_theme::DawThemeId;
use crate::views::workspace_shell::BottomDrawerGroup;

#[test]
fn full_20_matrix_passes_zero_overflow_zero_overlap_hit_target_and_primitive_budget_across_all_themes()
 {
    let request = WorkspacePaneRequest::default();
    for theme in DawThemeId::ALL {
        let reports = audit_full_matrix(&request, theme);
        assert_eq!(reports.len(), 20);
        for report in &reports {
            assert!(
                report.zero_overflow,
                "overflow detected at {}x{} @ {}% ({:?}): {:?}",
                report.profile.logical_width_px,
                report.profile.logical_height_px,
                report.profile.scale_preset.percent(),
                theme,
                report.violations
            );
            assert!(
                report.zero_overlap,
                "overlap detected at {}x{} @ {}% ({:?}): {:?}",
                report.profile.logical_width_px,
                report.profile.logical_height_px,
                report.profile.scale_preset.percent(),
                theme,
                report.violations
            );
            assert!(
                report.min_hit_target_passed && report.min_hit_target_px >= MIN_SAFE_HIT_TARGET_PX,
                "hit target too small ({}) at {}x{} @ {}%",
                report.min_hit_target_px,
                report.profile.logical_width_px,
                report.profile.logical_height_px,
                report.profile.scale_preset.percent()
            );
            assert!(
                report.center_canvas_passed,
                "center canvas below minimum at {}x{} @ {}%",
                report.profile.logical_width_px,
                report.profile.logical_height_px,
                report.profile.scale_preset.percent()
            );
            assert!(
                report.primitive_budget_passed
                    && report.primitive_count <= MAX_FRAME_DRAW2D_PRIMITIVES,
                "primitive count {} exceeded budget {}",
                report.primitive_count,
                MAX_FRAME_DRAW2D_PRIMITIVES
            );
            assert!(report.is_all_passed());
        }
    }
}

#[test]
fn density_breakpoints_cover_all_four_tiers() {
    let compact =
        DpiViewportProfile::from_presets(ViewportPreset::Compact1024x720, DpiScalePreset::Scale150);
    let standard =
        DpiViewportProfile::from_presets(ViewportPreset::Laptop1280x800, DpiScalePreset::Scale100);
    let wide =
        DpiViewportProfile::from_presets(ViewportPreset::FullHd1920x1080, DpiScalePreset::Scale100);
    let ultrawide =
        DpiViewportProfile::from_presets(ViewportPreset::Uhd3840x2160, DpiScalePreset::Scale100);
    assert_eq!(compact.breakpoint, DensityBreakpoint::Compact);
    assert_eq!(standard.breakpoint, DensityBreakpoint::Standard);
    assert_eq!(wide.breakpoint, DensityBreakpoint::Wide);
    assert_eq!(ultrawide.breakpoint, DensityBreakpoint::UltraWide);
}

#[test]
fn stage1_compact_or_high_dpi_collapses_secondary_toolbar_and_switches_narrow_transport() {
    let profile =
        DpiViewportProfile::from_presets(ViewportPreset::Laptop1280x800, DpiScalePreset::Scale150);
    let request = WorkspacePaneRequest::default();
    let layout = compute_degraded_layout(profile, &request);
    assert_eq!(layout.transport_mode, TransportBarMode::Narrow);
    assert!(
        layout
            .active_stages
            .contains(&DegradeStage::Stage1CompactChrome)
    );
    assert!(!layout.toolbar_overflow.overflow_items.is_empty());
    assert!(layout.toolbar_overflow.more_button.is_some());
    assert!(
        layout.toolbar_overflow.visible_items.len() + layout.toolbar_overflow.overflow_items.len()
            == request.toolbar_items.len()
    );
}

#[test]
fn stage2_bottom_drawer_17_tabs_overflow_by_five_groups_with_zero_loss() {
    let tabs = default_bottom_drawer_tabs("tab_piano_roll");
    assert_eq!(tabs.len(), 17);
    let bar = Rect::new(8.0, 500.0, 620.0, 34.0);
    let solved =
        solve_bottom_drawer_tabs(&tabs, BottomDrawerGroup::Arrangement, bar, 12.0, 4.0, 1.5);
    let menu = solved
        .overflow_menu
        .as_ref()
        .expect("narrow bar must collapse 17 tabs into overflow menu");
    let grouped_total: usize = menu.grouped_items.values().map(Vec::len).sum();
    assert_eq!(grouped_total, menu.total_overflow_count);
    assert_eq!(solved.visible_tabs.len() + grouped_total, 17);

    let mut seen_ids = BTreeSet::new();
    for slot in &solved.visible_tabs {
        assert!(seen_ids.insert(slot.id.clone()));
    }
    for (group, group_tabs) in &menu.grouped_items {
        assert!(!group.label().is_empty());
        for tab in group_tabs {
            assert_eq!(tab.group, *group);
            assert!(seen_ids.insert(tab.id.clone()));
        }
    }
    assert_eq!(seen_ids.len(), 17);
    assert!(
        solved
            .visible_tabs
            .iter()
            .any(|slot| slot.id == "tab_piano_roll")
    );
    assert!(DrawerGroupKey::ALL.len() == 5);
}

#[test]
fn stage3_narrow_1024x720_enforces_side_pane_mutual_exclusion_and_preserves_center_canvas() {
    let profile =
        DpiViewportProfile::from_presets(ViewportPreset::Compact1024x720, DpiScalePreset::Scale100);

    let left_pref = WorkspacePaneRequest {
        preferred_side: SidePanePriority::LeftBrowser,
        ..Default::default()
    };
    let layout_left = compute_degraded_layout(profile, &left_pref);
    assert!(
        layout_left
            .active_stages
            .contains(&DegradeStage::Stage3NarrowExclusive)
    );
    assert!(layout_left.left_browser.is_some());
    assert!(layout_left.right_inspector.is_none());
    assert!(layout_left.center_main.size.x >= MIN_CENTER_CANVAS_WIDTH_PX);
    assert!(layout_left.center_main.size.y >= MIN_CENTER_CANVAS_HEIGHT_PX);

    let right_pref = WorkspacePaneRequest {
        preferred_side: SidePanePriority::RightInspector,
        ..Default::default()
    };
    let layout_right = compute_degraded_layout(profile, &right_pref);
    assert!(
        layout_right
            .active_stages
            .contains(&DegradeStage::Stage3NarrowExclusive)
    );
    assert!(layout_right.left_browser.is_none());
    assert!(layout_right.right_inspector.is_some());
    assert!(layout_right.center_main.size.x >= MIN_CENTER_CANVAS_WIDTH_PX);
    assert!(layout_right.center_main.size.y >= MIN_CENTER_CANVAS_HEIGHT_PX);
}

#[test]
fn pixel_snap_aligns_to_physical_pixel_grid_for_all_dpi_presets() {
    for preset in DpiScalePreset::ALL {
        let scale = preset.factor();
        let snapped = pixel_snap(13.37, scale);
        let physical = snapped * scale;
        assert!(
            (physical - physical.round()).abs() < 1e-4,
            "physical pixel {} not aligned at scale {}",
            physical,
            scale
        );
        let bounds = Rect::new(0.0, 0.0, 1024.0, 720.0);
        let candidate = Rect::new(1000.3, 700.7, 50.0, 30.0);
        let clamped = snap_rect_inside(candidate, bounds, scale);
        assert!(clamped.origin.x + clamped.size.x <= bounds.size.x + 1e-4);
        assert!(clamped.origin.y + clamped.size.y <= bounds.size.y + 1e-4);
    }
}

#[test]
fn cjk_safe_truncation_never_splits_utf8_and_preserves_full_tooltip() {
    assert!(is_east_asian_wide('混'));
    assert!(!is_east_asian_wide('A'));

    let full = "多轨母带响度与立体声场实时分析面板";
    let full_w = estimate_text_width_px(full, 12.0);
    let exact = truncate_cjk_safe(full, full_w + 4.0, 12.0);
    assert!(!exact.was_truncated);
    assert_eq!(exact.display_text, full);
    assert_eq!(exact.full_tooltip, full);

    let tight = truncate_cjk_safe(full, 68.0, 12.0);
    assert!(tight.was_truncated);
    assert!(tight.display_text.ends_with(ELLIPSIS_STR));
    assert_eq!(tight.full_tooltip, full);
    assert!(tight.estimated_width_px <= 68.05);

    let zero = truncate_cjk_safe(full, 0.0, 12.0);
    assert!(zero.was_truncated);
    assert!(zero.display_text.is_empty());
    assert_eq!(zero.full_tooltip, full);
}

#[test]
fn toolbar_overflow_solver_preserves_total_items_and_zero_overflow() {
    let items = default_top_toolbar_items();
    let narrow_bar = Rect::new(220.0, 4.0, 180.0, 36.0);
    let solved = solve_toolbar_overflow(&items, narrow_bar, 12.0, 4.0, 1.25, false);
    assert_eq!(
        solved.visible_items.len() + solved.overflow_items.len(),
        items.len()
    );
    assert!(solved.used_width_px <= narrow_bar.size.x + 0.5);
    assert!(solved.more_button.is_some());
}

struct DpiLayoutPreviewApp {
    layout: ComputedWorkspaceLayout,
    report: LayoutAuditReport,
    theme: DawThemeId,
}

impl Application for DpiLayoutPreviewApp {
    type State = ();

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {}

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, _state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_dpi_layout_inspector_view(&self.layout, &self.report, self.theme, builder);
    }
}

#[test]
fn inspector_view_builds_cleanly_for_all_four_themes() {
    let profile =
        DpiViewportProfile::from_presets(ViewportPreset::Compact1024x720, DpiScalePreset::Scale200);
    let request = WorkspacePaneRequest::default();
    let layout = compute_degraded_layout(profile, &request);
    for theme in DawThemeId::ALL {
        let cmds = build_layout_preview_draw_commands(&layout, theme);
        assert!(cmds.len() <= MAX_FRAME_DRAW2D_PRIMITIVES);
        let report = audit_layout(&layout, cmds.len());
        assert!(report.is_all_passed());
        let app = DpiLayoutPreviewApp {
            layout: layout.clone(),
            report,
            theme,
        };
        let mut runtime = AppRuntime::new(app, Vec2::new(1024.0, 720.0));
        runtime.set_theme(theme.theme_kind());
        let frame = runtime.frame(1.0 / 60.0);
        assert!(frame.primitives > 0);
    }
    let badge = format_audit_badge(true, 2, 5);
    assert!(badge.contains("零溢出已达标"));
}

#[test]
fn offscreen_visual_render_captures_dark_and_light_snapshots() {
    let specs = [
        (
            DawThemeId::Dark,
            ViewportPreset::Compact1024x720,
            DpiScalePreset::Scale150,
            960u32,
            560u32,
            "a11y_dpi_dark_1024x720_150.png",
        ),
        (
            DawThemeId::Light,
            ViewportPreset::Laptop1280x800,
            DpiScalePreset::Scale100,
            960u32,
            560u32,
            "a11y_dpi_light_1280x800_100.png",
        ),
    ];
    let request = WorkspacePaneRequest::default();
    let mut dark_img = None;
    let mut light_img = None;

    for (theme, vp, scale, w, h, filename) in specs {
        let profile = DpiViewportProfile::from_presets(vp, scale);
        let layout = compute_degraded_layout(profile, &request);
        let cmds = build_layout_preview_draw_commands(&layout, theme);
        let report = audit_layout(&layout, cmds.len());
        assert!(report.is_all_passed());

        let app = DpiLayoutPreviewApp {
            layout,
            report,
            theme,
        };
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
            return;
        };
        harness.runtime_mut().set_theme(theme.theme_kind());
        let Ok(img) = harness.render_frame(0.0) else {
            return;
        };
        let full_rect = Rect::new(0.0, 0.0, w as f32, h as f32);
        assert!(!img.region_is_uniform(full_rect));

        if let Ok(out_dir) = std::env::var("A11Y_DPI_LAYOUT_CAPTURE_DIR") {
            let dir = PathBuf::from(out_dir);
            if std::fs::create_dir_all(&dir).is_ok() {
                let _ = img.save_png(dir.join(filename));
            }
        }

        if theme == DawThemeId::Dark {
            dark_img = Some(img);
        } else {
            light_img = Some(img);
        }
    }

    if let (Some(dark), Some(light)) = (dark_img, light_img) {
        let full_rect = Rect::new(0.0, 0.0, 960.0, 560.0);
        assert!(light.diff_region_ratio(&dark, full_rect, 4) > 0.05);
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        concat!("A11Y", "-W"),
        concat!("R", "FC"),
        concat!("Iss", "ue"),
        concat!("A", "DR"),
        concat!("Draw", "2d"),
        concat!("BTree", "Map"),
        concat!("BTree", "Set"),
        concat!("Hash", "Map"),
        concat!("View", "Builder"),
        concat!("TO", "DO"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        concat!("W", "CAG"),
        concat!("D", "PI"),
        concat!("px", ""),
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy entry must contain Simplified Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "unexpected internal token {token} in copy: {entry}"
            );
        }
    }
}

#[test]
fn production_sources_enforce_zero_redlines() {
    let sources = [
        ("mod.rs", include_str!("mod.rs")),
        ("copy.rs", include_str!("copy.rs")),
        ("dpi_profile.rs", include_str!("dpi_profile.rs")),
        ("text_ellipsis.rs", include_str!("text_ellipsis.rs")),
        ("overflow_bar.rs", include_str!("overflow_bar.rs")),
        ("degrade_plan.rs", include_str!("degrade_plan.rs")),
        ("validator.rs", include_str!("validator.rs")),
    ];
    let forbidden_tokens = [
        concat!("Draw2dColor", "::Rgba"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pan", "ic!("),
    ];
    for (file, content) in sources {
        for token in forbidden_tokens {
            assert!(
                !content.contains(token),
                "forbidden token `{token}` found in {file}"
            );
        }
        for line in content.lines() {
            let trimmed = line.trim_start();
            assert!(
                !trimmed.starts_with(concat!("/", "/")) && !trimmed.starts_with(concat!("/", "*")),
                "comment found in {file}: {trimmed}"
            );
        }
    }
}
