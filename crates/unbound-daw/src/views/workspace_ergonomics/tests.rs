use unbound_app::prelude::AppRuntime;
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw_core::workspace_ergonomics::{
    AdaptiveDensityPreset, CanvasSurface, GridDivision, PrimaryWorkspaceMode, SnapMode,
    WorkflowIslandView,
};
use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::workspace_ergonomics::copy::UI_COPY_CATALOG;
use crate::views::workspace_ergonomics::render::{
    WorkspaceErgonomicsHarnessApp, build_ergonomics_grid_canvas_commands,
};
use crate::views::workspace_ergonomics::state::WorkspaceErgonomicsState;
use crate::views::workspace_ergonomics::types::{
    ERGO_MAX_FRAME_PRIMITIVES, KEY_ERGO_DOCK_PANEL, KEY_ERGO_GESTURE_MATRIX, KEY_ERGO_GRID_CAPSULE,
    KEY_ERGO_MAIN_CANVAS, KEY_ERGO_MAIN_CANVAS_PANEL, KEY_ERGO_ROOT, KEY_ERGO_SIDE_PANEL,
    KEY_ERGO_STATUS_BAR, KEY_ERGO_TOP_TOOLBAR, KEY_ERGO_ZOOM_BAR, WorkspaceErgonomicsAction,
    WorkspaceErgonomicsPalette, WorkspaceErgonomicsTheme, WorkspaceErgonomicsViewportMetrics,
};

fn rects_overlap(a: Rect, b: Rect) -> bool {
    let a_right = a.origin.x + a.size.x;
    let a_bottom = a.origin.y + a.size.y;
    let b_right = b.origin.x + b.size.x;
    let b_bottom = b.origin.y + b.size.y;
    a.origin.x < b_right - 0.5
        && a_right > b.origin.x + 0.5
        && a.origin.y < b_bottom - 0.5
        && a_bottom > b.origin.y + 0.5
}

#[test]
fn ergonomics_state_actions_cover_grid_zoom_gestures_and_dock_switches() {
    let mut state = WorkspaceErgonomicsState::new(WorkspaceErgonomicsTheme::DarkStudio);
    assert!(state.resolved_grid().is_adaptive);
    assert_eq!(state.grid_config.snap_mode, SnapMode::Relative);

    assert!(
        state.apply_action(WorkspaceErgonomicsAction::SelectDensityPreset(
            AdaptiveDensityPreset::Fine
        ))
    );
    assert!(state.apply_action(WorkspaceErgonomicsAction::ToggleTriplet));
    assert!(state.grid_config.triplet);

    assert!(state.apply_action(WorkspaceErgonomicsAction::ToggleAdaptiveMode));
    assert!(!state.resolved_grid().is_adaptive);
    assert!(
        state.apply_action(WorkspaceErgonomicsAction::SelectFixedDivision(
            GridDivision::Sixteenth
        ))
    );
    assert_eq!(state.resolved_grid().division, GridDivision::Sixteenth);
    assert!(state.apply_action(WorkspaceErgonomicsAction::ToggleAdaptiveMode));
    assert!(state.resolved_grid().is_adaptive);

    assert!(state.apply_action(WorkspaceErgonomicsAction::CycleSnapMode));
    assert_eq!(state.grid_config.snap_mode, SnapMode::Off);
    assert!(state.apply_action(WorkspaceErgonomicsAction::SetSnapMode(SnapMode::Relative)));

    assert!(state.apply_action(WorkspaceErgonomicsAction::ZoomIn));
    assert!(state.apply_action(WorkspaceErgonomicsAction::ZoomToSelection));
    assert!(state.apply_action(WorkspaceErgonomicsAction::FitFullProject));
    assert!(state.apply_action(WorkspaceErgonomicsAction::ZoomUndo));
    assert!(state.apply_action(WorkspaceErgonomicsAction::ZoomRedo));

    assert!(state.apply_action(WorkspaceErgonomicsAction::SelectSurface(
        CanvasSurface::Mixer
    )));
    assert!(state.apply_action(WorkspaceErgonomicsAction::ToggleShiftModifier));
    assert!(state.apply_action(WorkspaceErgonomicsAction::ToggleCtrlModifier));
    assert!(!state.active_gesture_hints().is_empty());

    assert!(state.apply_action(WorkspaceErgonomicsAction::TogglePrimaryMode));
    assert_eq!(
        state.dock_registry.primary_mode,
        PrimaryWorkspaceMode::Session
    );
    assert!(
        state.apply_action(WorkspaceErgonomicsAction::ToggleDockView(
            WorkflowIslandView::StepSequencer
        ))
    );
    assert!(
        state
            .dock_registry
            .is_open(WorkflowIslandView::StepSequencer)
    );

    assert!(state.apply_action(WorkspaceErgonomicsAction::ToggleTheme));
    assert_eq!(state.visual_theme, WorkspaceErgonomicsTheme::LightStudio);
}

#[test]
fn ergonomics_palettes_meet_wcag_aa_and_aaa_contrast_targets() {
    for theme in WorkspaceErgonomicsTheme::ALL {
        let p = WorkspaceErgonomicsPalette::for_theme(theme);
        let primary_on_canvas = contrast_ratio(p.text_primary, p.canvas_bg);
        let secondary_on_canvas = contrast_ratio(p.text_secondary, p.canvas_bg);
        let accent_on_canvas = contrast_ratio(p.accent, p.canvas_bg);
        assert!(
            primary_on_canvas >= 7.0,
            "theme {theme:?} primary_on_canvas={primary_on_canvas:.2}"
        );
        assert!(
            secondary_on_canvas >= 4.5,
            "theme {theme:?} secondary_on_canvas={secondary_on_canvas:.2}"
        );
        assert!(
            accent_on_canvas >= 4.5,
            "theme {theme:?} accent_on_canvas={accent_on_canvas:.2}"
        );
    }
}

#[test]
fn ergonomics_ui_copy_is_natural_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "expected natural Chinese UI copy: {entry}"
        );
    }
}

#[test]
fn ergonomics_draw_commands_and_frame_primitives_stay_under_budget() {
    for (w, h) in [(1_280.0_f32, 800.0_f32), (1_024.0_f32, 720.0_f32)] {
        let metrics = WorkspaceErgonomicsViewportMetrics::from_viewport(w, h, 1.5);
        let state = WorkspaceErgonomicsState::new(WorkspaceErgonomicsTheme::DarkStudio);
        let cmds = build_ergonomics_grid_canvas_commands(&state, metrics.canvas_size);
        assert!(!cmds.is_empty());

        let app = WorkspaceErgonomicsHarnessApp::new(state, w, h, 1.5);
        let mut runtime = AppRuntime::new(app, Vec2::new(w, h));
        let frame = runtime.frame(0.0);
        assert!(frame.primitives > 0);
        assert!(
            frame.primitives < ERGO_MAX_FRAME_PRIMITIVES,
            "viewport {w}x{h} primitives={} exceeded {}",
            frame.primitives,
            ERGO_MAX_FRAME_PRIMITIVES
        );
    }
}

#[test]
fn ergonomics_offscreen_render_dual_themes_and_responsive_viewports() {
    let capture_dir =
        std::env::var_os("WORKSPACE_ERGONOMICS_CAPTURE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &capture_dir {
        std::fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        (
            "ergonomics_1280x800_dark",
            1280u32,
            800u32,
            1.5_f32,
            WorkspaceErgonomicsTheme::DarkStudio,
        ),
        (
            "ergonomics_1280x800_light",
            1280u32,
            800u32,
            1.5_f32,
            WorkspaceErgonomicsTheme::LightStudio,
        ),
        (
            "ergonomics_1024x720_dark",
            1024u32,
            720u32,
            1.5_f32,
            WorkspaceErgonomicsTheme::DarkStudio,
        ),
        (
            "ergonomics_1024x720_light",
            1024u32,
            720u32,
            1.5_f32,
            WorkspaceErgonomicsTheme::LightStudio,
        ),
    ];

    let mut dark_1280 = None;
    for (name, w, h, scale, visual_theme) in cases {
        let state = WorkspaceErgonomicsState::new(visual_theme);
        let app = WorkspaceErgonomicsHarnessApp::new(state, w as f32, h as f32, scale);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
            return;
        };
        harness.runtime_mut().set_theme(visual_theme.theme_kind());
        let img = harness.render_frame(0.0).expect("render offscreen frame");

        let root_rect = harness
            .runtime_mut()
            .widget_rect(KEY_ERGO_ROOT)
            .expect("root rect");
        let toolbar_rect = harness
            .runtime_mut()
            .widget_rect(KEY_ERGO_TOP_TOOLBAR)
            .expect("toolbar rect");
        let grid_capsule_rect = harness
            .runtime_mut()
            .widget_rect(KEY_ERGO_GRID_CAPSULE)
            .expect("grid capsule rect");
        let zoom_bar_rect = harness
            .runtime_mut()
            .widget_rect(KEY_ERGO_ZOOM_BAR)
            .expect("zoom bar rect");
        let canvas_panel_rect = harness
            .runtime_mut()
            .widget_rect(KEY_ERGO_MAIN_CANVAS_PANEL)
            .expect("canvas panel rect");
        let canvas_rect = harness
            .runtime_mut()
            .widget_rect(KEY_ERGO_MAIN_CANVAS)
            .expect("canvas rect");
        let side_panel_rect = harness
            .runtime_mut()
            .widget_rect(KEY_ERGO_SIDE_PANEL)
            .expect("side panel rect");
        let dock_panel_rect = harness
            .runtime_mut()
            .widget_rect(KEY_ERGO_DOCK_PANEL)
            .expect("dock panel rect");
        let gesture_rect = harness
            .runtime_mut()
            .widget_rect(KEY_ERGO_GESTURE_MATRIX)
            .expect("gesture matrix rect");
        let status_rect = harness
            .runtime_mut()
            .widget_rect(KEY_ERGO_STATUS_BAR)
            .expect("status bar rect");

        assert!(root_rect.size.x >= 1000.0);
        assert!(toolbar_rect.size.y >= 44.0);
        assert!(grid_capsule_rect.size.x >= 240.0);
        assert!(zoom_bar_rect.size.x >= 200.0);
        assert!(canvas_rect.size.x >= 460.0);
        assert!(canvas_rect.size.y >= 260.0);
        assert!(side_panel_rect.size.x >= 300.0);
        assert!(status_rect.size.y >= 34.0);

        assert!(!rects_overlap(toolbar_rect, canvas_panel_rect));
        assert!(!rects_overlap(toolbar_rect, side_panel_rect));
        assert!(!rects_overlap(canvas_panel_rect, side_panel_rect));
        assert!(!rects_overlap(dock_panel_rect, gesture_rect));
        assert!(!rects_overlap(canvas_panel_rect, status_rect));
        assert!(!rects_overlap(side_panel_rect, status_rect));

        let full_rect = Rect::new(0.0, 0.0, w as f32, h as f32);
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save screenshot png");
        }

        if name == "ergonomics_1280x800_dark" {
            dark_1280 = Some(img);
        } else if name == "ergonomics_1280x800_light"
            && let Some(ref dark_img) = dark_1280
        {
            assert!(img.diff_region_ratio(dark_img, full_rect, 4) > 0.05);
        }
    }
}
