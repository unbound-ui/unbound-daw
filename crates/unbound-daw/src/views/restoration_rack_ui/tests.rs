use std::path::PathBuf;

use unbound_app::prelude::Rect;
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::restoration_rack_ui::RestorationRackHarnessApp;
use crate::views::restoration_rack_ui::copy::{
    UI_COPY_CATALOG, format_activity_count_zh, format_db_signed, format_norm_percent_zh,
    format_percent_zh, format_reduction_db,
};
use crate::views::restoration_rack_ui::render::{
    KEY_RESTORATION_RACK_ROOT, KEY_RESTORATION_RACK_SURFACE,
    build_restoration_rack_commands_with_stats,
};
use crate::views::restoration_rack_ui::state::{
    FingerprintCapturePhase, PointerPhase, RESTORATION_RACK_MAX_PRIMITIVES, RestorationRackAction,
    RestorationRackHitTarget, RestorationRackLayout, RestorationRackUiState,
    SPECTRAL_WORKBENCH_COMBINED_MAX_PRIMITIVES, apply_restoration_rack_action,
    handle_pointer_event, hit_test_restoration_rack,
};
use crate::views::restoration_rack_ui::theme_bridge::RestorationRackTheme;
use crate::views::spectral_repair_canvas_ui::{
    SpectralRepairCanvasState, build_spectral_repair_canvas_commands_with_stats,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn module_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("restoration_rack_ui")
}

#[test]
fn source_hygiene_guard() {
    let dir = module_dir();
    let files = [
        "mod.rs",
        "copy.rs",
        "theme_bridge.rs",
        "state.rs",
        "module_cards.rs",
        "fingerprint_bar.rs",
        "history_chain_panel.rs",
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
        "De-Click",
        "De-Clip",
        "De-Hum",
        "MMSE",
        "STFT",
        "Bypass",
        "Undo",
        "Redo",
        "REPAIR-W5",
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
    assert_eq!(format_db_signed(f32::NAN), "0.0分贝");
    assert_eq!(format_db_signed(12.4), "+12.4分贝");
    assert_eq!(format_db_signed(-4.2), "-4.2分贝");
    assert_eq!(format_reduction_db(f32::INFINITY), "0.0分贝");
    assert_eq!(format_reduction_db(8.5), "-8.5分贝");
    assert_eq!(format_percent_zh(96.4), "96%");
    assert_eq!(format_norm_percent_zh(0.75), "75%");
    assert_eq!(format_activity_count_zh(12), "已修复 12处");
}

#[test]
fn combined_primitive_budget_constants_guard() {
    const SPECTRAL_REPAIR_CANVAS_SPEC_BUDGET: usize = 1350;
    const {
        assert!(RESTORATION_RACK_MAX_PRIMITIVES <= 1000);
        assert!(
            SPECTRAL_REPAIR_CANVAS_SPEC_BUDGET + RESTORATION_RACK_MAX_PRIMITIVES
                <= SPECTRAL_WORKBENCH_COMBINED_MAX_PRIMITIVES
        );
        assert!(SPECTRAL_WORKBENCH_COMBINED_MAX_PRIMITIVES == 2400);
    }

    for theme_id in DawThemeId::ALL {
        let canvas_state = SpectralRepairCanvasState::studio_showcase(theme_id);
        let (_, canvas_stats) =
            build_spectral_repair_canvas_commands_with_stats(&canvas_state, 1280.0, 800.0);
        let rack_state = RestorationRackUiState::studio_showcase(theme_id);
        let (_, rack_stats) =
            build_restoration_rack_commands_with_stats(&rack_state, 1280.0, 800.0);
        assert!(
            canvas_stats.total_primitives + rack_stats.total_primitives
                <= SPECTRAL_WORKBENCH_COMBINED_MAX_PRIMITIVES,
            "{:?}: combined primitives {} + {} exceeded {}",
            theme_id,
            canvas_stats.total_primitives,
            rack_stats.total_primitives,
            SPECTRAL_WORKBENCH_COMBINED_MAX_PRIMITIVES
        );
    }
}

#[test]
fn all_four_themes_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let theme = RestorationRackTheme::from_theme_id(theme_id);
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
            contrast_ratio(theme.meter_high, theme.track_bg) >= 3.0,
            "{:?}: meter_high on track_bg below 3.0",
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
    let viewports = [(1280.0_f32, 800.0_f32), (960.0_f32, 640.0_f32)];
    for theme_id in DawThemeId::ALL {
        let state = RestorationRackUiState::studio_showcase(theme_id);
        for (w, h) in viewports {
            let (cmds, stats) = build_restoration_rack_commands_with_stats(&state, w, h);
            assert!(
                stats.total_primitives <= RESTORATION_RACK_MAX_PRIMITIVES,
                "{:?} {}x{} exceeded primitive budget: {}",
                theme_id,
                w,
                h,
                stats.total_primitives
            );
            assert_eq!(stats.total_primitives, cmds.len());
            assert!(stats.rack_primitives > 0);
            assert!(stats.fingerprint_primitives > 0);
            assert!(stats.history_primitives > 0);
            assert!(stats.rack_primitives <= 380);
            assert!(stats.fingerprint_primitives <= 140);
            assert!(stats.history_primitives <= 360);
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
    let mut state = RestorationRackUiState::studio_showcase(DawThemeId::Dark);
    let layout = RestorationRackLayout::compute(1280.0, 800.0);

    let toggle0 = layout.module_cards[0].toggle_btn;
    let hit = hit_test_restoration_rack(&layout, toggle0.origin.x + 8.0, toggle0.origin.y + 8.0);
    assert_eq!(hit, RestorationRackHitTarget::ModuleToggle(0));
    let act = handle_pointer_event(
        &mut state,
        &layout,
        PointerPhase::Down,
        toggle0.origin.x + 8.0,
        toggle0.origin.y + 8.0,
    );
    assert_eq!(act, Some(RestorationRackAction::ToggleModule(0)));
    assert!(!state.modules[0].enabled);

    let slider1 = layout.module_cards[1].primary_slider;
    let drag_x = slider1.origin.x + slider1.size.x * 0.25;
    let drag_y = slider1.origin.y + 4.0;
    let act_slider = handle_pointer_event(&mut state, &layout, PointerPhase::Move, drag_x, drag_y);
    assert!(matches!(
        act_slider,
        Some(RestorationRackAction::SetModuleParam {
            module_index: 1,
            param_slot: 0,
            ..
        })
    ));
    assert!((state.modules[1].primary_param_norm - 0.25).abs() < 0.05);

    let learn_btn = layout.fingerprint_learn_btn;
    let act_start = handle_pointer_event(
        &mut state,
        &layout,
        PointerPhase::Down,
        learn_btn.origin.x + 10.0,
        learn_btn.origin.y + 10.0,
    );
    assert_eq!(
        act_start,
        Some(RestorationRackAction::StartNoiseFingerprintLearn)
    );
    assert_eq!(state.fingerprint_phase, FingerprintCapturePhase::Learning);

    let act_stop = handle_pointer_event(
        &mut state,
        &layout,
        PointerPhase::Down,
        learn_btn.origin.x + 10.0,
        learn_btn.origin.y + 10.0,
    );
    assert_eq!(
        act_stop,
        Some(RestorationRackAction::StopNoiseFingerprintLearn)
    );
    assert_eq!(state.fingerprint_phase, FingerprintCapturePhase::Ready);

    let clear_btn = layout.fingerprint_clear_btn;
    let act_clear = handle_pointer_event(
        &mut state,
        &layout,
        PointerPhase::Down,
        clear_btn.origin.x + 10.0,
        clear_btn.origin.y + 10.0,
    );
    assert_eq!(
        act_clear,
        Some(RestorationRackAction::ClearNoiseFingerprint)
    );
    assert_eq!(state.fingerprint_phase, FingerprintCapturePhase::Idle);
    assert_eq!(state.fingerprint_progress, 0.0);

    let pill2 = layout.preset_rects[2];
    let act_preset = handle_pointer_event(
        &mut state,
        &layout,
        PointerPhase::Down,
        pill2.origin.x + 10.0,
        pill2.origin.y + 10.0,
    );
    assert_eq!(
        act_preset,
        Some(RestorationRackAction::SelectChainPreset(2))
    );
    assert_eq!(state.active_preset_name_zh, state.preset_names_zh[2]);

    let before_rows = state.history_rows.len();
    let run_btn = layout.run_batch_btn;
    let act_batch = handle_pointer_event(
        &mut state,
        &layout,
        PointerPhase::Down,
        run_btn.origin.x + 10.0,
        run_btn.origin.y + 10.0,
    );
    assert_eq!(act_batch, Some(RestorationRackAction::RunBatchChain));
    assert_eq!(state.history_rows.len(), before_rows + 1);
    assert!(state.can_undo);
    assert!(!state.can_redo);

    let undo_btn = layout.undo_btn;
    let act_undo = handle_pointer_event(
        &mut state,
        &layout,
        PointerPhase::Down,
        undo_btn.origin.x + 10.0,
        undo_btn.origin.y + 10.0,
    );
    assert_eq!(act_undo, Some(RestorationRackAction::UndoRepair));
    assert!(state.can_redo);

    let redo_btn = layout.redo_btn;
    let act_redo = handle_pointer_event(
        &mut state,
        &layout,
        PointerPhase::Down,
        redo_btn.origin.x + 10.0,
        redo_btn.origin.y + 10.0,
    );
    assert_eq!(act_redo, Some(RestorationRackAction::RedoRepair));
    assert!(!state.can_redo);

    apply_restoration_rack_action(&mut state, RestorationRackAction::JumpHistoryStep(2));
    assert_eq!(state.current_history_index(), Some(2));
    assert!(state.can_undo);
    assert!(state.can_redo);

    let nan_act = handle_pointer_event(
        &mut state,
        &layout,
        PointerPhase::Down,
        f32::NAN,
        f32::INFINITY,
    );
    assert!(nan_act.is_none());
    let (cmds_nan, _) = build_restoration_rack_commands_with_stats(&state, f32::NAN, -100.0);
    assert!(!cmds_nan.is_empty());
}

#[test]
fn offscreen_four_themes_render_snapshot() {
    let width: u32 = 1280;
    let height: u32 = 800;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let capture_dir = std::env::var_os("RESTORATION_RACK_SNAPSHOT_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        let _ = std::fs::create_dir_all(dir);
    }
    let cases = [
        ("restoration_rack_dark_1280x800", DawThemeId::Dark),
        ("restoration_rack_light_1280x800", DawThemeId::Light),
        (
            "restoration_rack_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
        ),
        (
            "restoration_rack_high_contrast_1280x800",
            DawThemeId::HighContrast,
        ),
    ];
    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let app = RestorationRackHarnessApp::showcase(theme_id, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render restoration rack panel");
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_RESTORATION_RACK_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_RESTORATION_RACK_SURFACE)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));
        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save restoration rack png");
        }
        rendered.push(img);
    }
    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}
