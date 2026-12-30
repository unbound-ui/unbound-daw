use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::spectral_repair_canvas_ui::copy::{
    UI_COPY_CATALOG, format_db_signed, format_freq_hz_zh, format_time_secs_zh,
};
use crate::views::spectral_repair_canvas_ui::render::{
    KEY_SPECTRAL_REPAIR_CANVAS_ROOT, KEY_SPECTRAL_REPAIR_CANVAS_SURFACE,
    build_spectral_repair_canvas, build_spectral_repair_canvas_commands_with_stats,
};
use crate::views::spectral_repair_canvas_ui::state::{
    PointerPhase, SPECTRAL_REPAIR_CANVAS_MAX_PRIMITIVES, SpectralCanvasHitTarget,
    SpectralCanvasLayout, SpectralRepairCanvasAction, SpectralRepairCanvasState, SpectralToolKind,
    SpectrogramPreviewMode, apply_spectral_repair_canvas_action, freq_to_y, handle_pointer_event,
    hit_test_spectral_repair_canvas, y_to_freq,
};
use crate::views::spectral_repair_canvas_ui::theme_bridge::SpectralRepairCanvasTheme;
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn module_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("spectral_repair_canvas_ui")
}

#[test]
fn source_hygiene_guard() {
    let dir = module_dir();
    let files = [
        "mod.rs",
        "copy.rs",
        "theme_bridge.rs",
        "state.rs",
        "spectrogram_grid.rs",
        "selection_tools.rs",
        "render.rs",
        "tests.rs",
    ];

    let universal_forbidden = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("un", "safe "),
        concat!("ex", "tern "),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("Draw2dColor", "::Rgba"),
        concat!("from_", "rgba"),
        concat!("Rgba8::", "new("),
        concat!("Rgba8::", "rgb("),
    ];

    let prod_forbidden = [
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pa", "nic!("),
        concat!("to", "do!("),
        concat!("unimp", "lemented!("),
    ];

    for file in files {
        let path = dir.join(file);
        let text = std::fs::read_to_string(&path).expect("failed to read module source file");
        for needle in universal_forbidden {
            assert!(
                !text.contains(needle),
                "forbidden token '{}' found in {}",
                needle,
                file
            );
        }
        if file != "tests.rs" {
            for needle in prod_forbidden {
                assert!(
                    !text.contains(needle),
                    "forbidden prod token '{}' found in {}",
                    needle,
                    file
                );
            }
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden_jargon = [
        "TODO",
        "FIXME",
        "Widget",
        "Rect",
        "ViewBuilder",
        "Draw2d",
        "Spectrogram",
        "Heatmap",
        "Bypass",
        "Undo",
        "Redo",
    ];
    for entry in UI_COPY_CATALOG {
        let has_cjk = entry
            .chars()
            .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c));
        assert!(has_cjk, "copy entry missing Chinese characters: {}", entry);
        for jargon in forbidden_jargon {
            assert!(
                !entry.contains(jargon),
                "copy entry '{}' contains forbidden jargon '{}'",
                entry,
                jargon
            );
        }
    }
    assert_eq!(format_freq_hz_zh(f32::NAN), "0赫兹");
    assert_eq!(format_freq_hz_zh(2000.0), "2千赫");
    assert_eq!(format_time_secs_zh(f32::INFINITY), "0.0秒");
    assert_eq!(format_db_signed(f32::NAN), "0.0 dB");
    assert_eq!(format_db_signed(3.4), "+3.4 dB");
    assert_eq!(format_db_signed(-6.5), "-6.5 dB");
}

#[test]
fn all_four_themes_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let theme = SpectralRepairCanvasTheme::from_theme_id(theme_id);
        let min_body = theme_id.min_body_contrast_ratio();

        assert!(
            contrast_ratio(theme.text_primary, theme.panel_bg) >= min_body,
            "{:?}: text_primary on panel_bg below {}",
            theme_id,
            min_body
        );
        assert!(
            contrast_ratio(theme.text_primary, theme.card_bg) >= min_body,
            "{:?}: text_primary on card_bg below {}",
            theme_id,
            min_body
        );
        assert!(
            contrast_ratio(theme.text_primary, theme.canvas_bg) >= min_body,
            "{:?}: text_primary on canvas_bg below {}",
            theme_id,
            min_body
        );
        assert!(
            contrast_ratio(theme.lcd_digits, theme.lcd_bg) >= 4.5,
            "{:?}: lcd_digits on lcd_bg below 4.5",
            theme_id
        );
        assert!(
            contrast_ratio(theme.accent_primary, theme.canvas_bg) >= 3.0,
            "{:?}: accent_primary on canvas_bg below 3.0",
            theme_id
        );
        assert!(
            contrast_ratio(theme.selection_stroke, theme.canvas_bg) >= 3.0,
            "{:?}: selection_stroke on canvas_bg below 3.0",
            theme_id
        );
        assert!(
            contrast_ratio(theme.diff_hot, theme.canvas_bg) >= 3.0,
            "{:?}: diff_hot on canvas_bg below 3.0",
            theme_id
        );
    }
}

fn assert_point_in_bounds(x: f32, y: f32, w: f32, h: f32) {
    assert!(
        x.is_finite() && y.is_finite(),
        "non-finite point ({}, {})",
        x,
        y
    );
    assert!(
        x >= -0.01 && x <= w + 0.01,
        "x out of bounds: {} not in [0, {}]",
        x,
        w
    );
    assert!(
        y >= -0.01 && y <= h + 0.01,
        "y out of bounds: {} not in [0, {}]",
        y,
        h
    );
}

#[test]
fn full_load_primitive_budget_four_themes_two_viewports() {
    let viewports = [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)];
    for theme_id in DawThemeId::ALL {
        let state = SpectralRepairCanvasState::studio_showcase(theme_id);
        for (w, h) in viewports {
            let (cmds, stats) = build_spectral_repair_canvas_commands_with_stats(&state, w, h);
            assert!(
                stats.total_primitives <= SPECTRAL_REPAIR_CANVAS_MAX_PRIMITIVES,
                "{:?} {}x{} exceeded primitive budget: {}",
                theme_id,
                w,
                h,
                stats.total_primitives
            );
            assert_eq!(stats.total_primitives, cmds.len());
            assert!(stats.heatmap_primitives > 0);
            for cmd in cmds {
                match cmd {
                    Draw2dCommand::RoundedRect { rect, .. } => {
                        assert_point_in_bounds(rect.origin.x, rect.origin.y, w, h);
                        assert_point_in_bounds(
                            rect.origin.x + rect.size.x,
                            rect.origin.y + rect.size.y,
                            w,
                            h,
                        );
                    }
                    Draw2dCommand::Line { start, end, .. } => {
                        assert_point_in_bounds(start.x, start.y, w, h);
                        assert_point_in_bounds(end.x, end.y, w, h);
                    }
                    Draw2dCommand::Circle { center, .. } => {
                        assert_point_in_bounds(center.x, center.y, w, h);
                    }
                    Draw2dCommand::Text { bounds, .. } => {
                        assert_point_in_bounds(bounds.origin.x, bounds.origin.y, w, h);
                    }
                    _ => {}
                }
            }
        }
    }
}

#[test]
fn interactive_hit_testing_and_state_machine() {
    let mut state = SpectralRepairCanvasState::studio_showcase(DawThemeId::Dark);
    let layout = SpectralCanvasLayout::compute(1280.0, 800.0);

    let tool_rect = layout.tool_rects[2];
    let hit = hit_test_spectral_repair_canvas(
        &layout,
        tool_rect.origin.x + 8.0,
        tool_rect.origin.y + 8.0,
    );
    assert_eq!(
        hit,
        SpectralCanvasHitTarget::ToolButton(SpectralToolKind::HarmonicComb)
    );

    let action = handle_pointer_event(
        &mut state,
        &layout,
        PointerPhase::Down,
        tool_rect.origin.x + 8.0,
        tool_rect.origin.y + 8.0,
    );
    assert_eq!(
        action,
        Some(SpectralRepairCanvasAction::SelectTool(
            SpectralToolKind::HarmonicComb
        ))
    );
    assert_eq!(state.active_tool, SpectralToolKind::HarmonicComb);

    let p_orig = layout.preview_rects[1];
    handle_pointer_event(
        &mut state,
        &layout,
        PointerPhase::Down,
        p_orig.origin.x + 8.0,
        p_orig.origin.y + 8.0,
    );
    assert_eq!(state.preview_mode, SpectrogramPreviewMode::Original);

    let p_diff = layout.preview_rects[2];
    handle_pointer_event(
        &mut state,
        &layout,
        PointerPhase::Down,
        p_diff.origin.x + 8.0,
        p_diff.origin.y + 8.0,
    );
    assert_eq!(
        state.preview_mode,
        SpectrogramPreviewMode::DifferenceHeatmap
    );

    let before_enabled = state.stack_rows[0].enabled;
    let row0 = layout.stack_row_rects[0];
    handle_pointer_event(
        &mut state,
        &layout,
        PointerPhase::Down,
        row0.origin.x + 12.0,
        row0.origin.y + 12.0,
    );
    assert_ne!(state.stack_rows[0].enabled, before_enabled);

    let before_applied = state.applied_count;
    apply_spectral_repair_canvas_action(&mut state, SpectralRepairCanvasAction::ApplyRepair);
    assert_eq!(state.applied_count, before_applied + 1);
    apply_spectral_repair_canvas_action(&mut state, SpectralRepairCanvasAction::Undo);
    assert_eq!(state.applied_count, before_applied);
    apply_spectral_repair_canvas_action(&mut state, SpectralRepairCanvasAction::Redo);
    assert_eq!(state.applied_count, before_applied + 1);

    let nan_action = handle_pointer_event(
        &mut state,
        &layout,
        PointerPhase::Down,
        f32::NAN,
        f32::INFINITY,
    );
    assert!(nan_action.is_none());
    let (cmds_nan, _) = build_spectral_repair_canvas_commands_with_stats(&state, f32::NAN, -50.0);
    assert!(!cmds_nan.is_empty());

    let y = freq_to_y(1_000.0, state.min_freq_hz, state.max_freq_hz, layout.plot);
    let f = y_to_freq(y, state.min_freq_hz, state.max_freq_hz, layout.plot);
    assert!((f - 1_000.0).abs() < 2.0, "expected ~1000 Hz, got {}", f);
}

struct SpectralRepairCanvasHarnessApp {
    state: SpectralRepairCanvasState,
    viewport: Vec2,
}

impl Application for SpectralRepairCanvasHarnessApp {
    type State = SpectralRepairCanvasState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_spectral_repair_canvas(state, self.viewport.x, self.viewport.y, builder);
    }
}

#[test]
fn offscreen_four_themes_render_snapshot() {
    let width: u32 = 1280;
    let height: u32 = 800;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let capture_dir = std::env::var_os("SPECTRAL_REPAIR_SNAPSHOT_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        let _ = std::fs::create_dir_all(dir);
    }
    let cases = [
        ("spectral_repair_dark_1280x800", DawThemeId::Dark),
        ("spectral_repair_light_1280x800", DawThemeId::Light),
        (
            "spectral_repair_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
        ),
        (
            "spectral_repair_high_contrast_1280x800",
            DawThemeId::HighContrast,
        ),
    ];
    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = SpectralRepairCanvasState::studio_showcase(theme_id);
        let app = SpectralRepairCanvasHarnessApp {
            state,
            viewport: Vec2::new(width as f32, height as f32),
        };
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render spectral repair canvas");
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SPECTRAL_REPAIR_CANVAS_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SPECTRAL_REPAIR_CANVAS_SURFACE)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));
        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save spectral repair canvas png");
        }
        rendered.push(img);
    }
    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}
