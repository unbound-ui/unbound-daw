use crate::views::hardware_surface_ui::copy::{
    UI_COPY_CATALOG, format_bank_range_zh, format_fader_db_zh,
};
use crate::views::hardware_surface_ui::layout::HardwareSurfaceLayout;
use crate::views::hardware_surface_ui::state::{
    CalibrationStep, HARDWARE_SURFACE_UI_MAX_PRIMITIVES, HardwareSurfaceUiCommand,
    HardwareSurfaceUiSnapshot, HardwareSurfaceView, HardwareUiProtocolTab,
};
use crate::views::hardware_surface_ui::theme_bridge::HardwareSurfaceColors;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn rect_center(rect: unbound_ui::math::Rect) -> (f32, f32) {
    (
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

#[test]
fn render_1280x720_respects_primitive_budget() {
    let view = HardwareSurfaceView::new(HardwareSurfaceUiSnapshot::default());
    let out = view.render_draw2d(DawThemeId::Dark, 1280.0, 720.0);
    assert!(out.primitive_count > 100);
    assert!(out.primitive_count <= HARDWARE_SURFACE_UI_MAX_PRIMITIVES);
    assert_eq!(out.primitive_count, out.commands.len());
}

#[test]
fn render_1920x1080_respects_primitive_budget() {
    let view = HardwareSurfaceView::new(HardwareSurfaceUiSnapshot::default());
    let out = view.render_draw2d(DawThemeId::Light, 1920.0, 1080.0);
    assert!(out.primitive_count > 100);
    assert!(out.primitive_count <= HARDWARE_SURFACE_UI_MAX_PRIMITIVES);
    assert_eq!(out.primitive_count, out.commands.len());
}

#[test]
fn render_non_finite_viewport_clamps_safely() {
    let view = HardwareSurfaceView::new(HardwareSurfaceUiSnapshot::default());
    let out = view.render_draw2d(DawThemeId::WarmAnalog, f32::NAN, f32::INFINITY);
    assert!(out.viewport_w >= 640.0);
    assert!(out.viewport_h >= 480.0);
    assert!(out.primitive_count <= HARDWARE_SURFACE_UI_MAX_PRIMITIVES);
}

#[test]
fn all_four_themes_map_from_ssot_tokens() {
    let view = HardwareSurfaceView::new(HardwareSurfaceUiSnapshot::default());
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let mut canvas_colors = Vec::new();
    for theme_id in themes {
        let colors = HardwareSurfaceColors::for_theme(theme_id);
        let tokens = StudioThemeTokens::for_theme(theme_id);
        assert_eq!(colors.canvas_bg, tokens.surface.canvas);
        assert_eq!(colors.panel_bg, tokens.surface.panel);
        assert_eq!(colors.accent_primary, tokens.accent.primary);
        assert_eq!(colors.text_primary, tokens.text.primary);
        let out = view.render_draw2d(theme_id, 1280.0, 720.0);
        assert_eq!(out.theme_id, theme_id);
        assert!(out.primitive_count <= HARDWARE_SURFACE_UI_MAX_PRIMITIVES);
        canvas_colors.push(colors.canvas_bg);
    }
    assert_ne!(canvas_colors[0], canvas_colors[1]);
    assert_ne!(canvas_colors[0], canvas_colors[2]);
    assert_ne!(canvas_colors[0], canvas_colors[3]);
}

#[test]
fn copy_catalog_is_non_empty_and_contains_chinese() {
    assert!(UI_COPY_CATALOG.len() >= 30);
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        let has_cjk_or_osc = entry
            .chars()
            .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
            || entry.contains("OSC");
        assert!(has_cjk_or_osc);
    }
}

#[test]
fn pointer_switches_protocol_tabs() {
    let mut view = HardwareSurfaceView::new(HardwareSurfaceUiSnapshot::default());
    let layout = HardwareSurfaceLayout::compute(1280.0, 720.0);

    let (x1, y1) = rect_center(layout.tab_rects[1]);
    assert_eq!(
        view.handle_pointer_down(x1, y1, 1280.0, 720.0),
        Some(HardwareSurfaceUiCommand::SelectProtocolTab(
            HardwareUiProtocolTab::Hui
        ))
    );
    assert_eq!(view.state.active_tab, HardwareUiProtocolTab::Hui);

    let (x2, y2) = rect_center(layout.tab_rects[2]);
    assert_eq!(
        view.handle_pointer_down(x2, y2, 1280.0, 720.0),
        Some(HardwareSurfaceUiCommand::SelectProtocolTab(
            HardwareUiProtocolTab::Osc11
        ))
    );
    assert_eq!(view.state.active_tab, HardwareUiProtocolTab::Osc11);

    let (x0, y0) = rect_center(layout.tab_rects[0]);
    assert_eq!(
        view.handle_pointer_down(x0, y0, 1280.0, 720.0),
        Some(HardwareSurfaceUiCommand::SelectProtocolTab(
            HardwareUiProtocolTab::Mcu
        ))
    );
    assert_eq!(view.state.active_tab, HardwareUiProtocolTab::Mcu);
}

#[test]
fn pointer_shifts_bank_with_saturating_lower_bound() {
    let mut view = HardwareSurfaceView::new(HardwareSurfaceUiSnapshot::default());
    let layout = HardwareSurfaceLayout::compute(1280.0, 720.0);

    let (px, py) = rect_center(layout.bank_prev_rect);
    assert_eq!(
        view.handle_pointer_down(px, py, 1280.0, 720.0),
        Some(HardwareSurfaceUiCommand::ShiftBank(-8))
    );
    assert_eq!(view.state.bank_offset, 0);

    let (nx, ny) = rect_center(layout.bank_next_rect);
    assert_eq!(
        view.handle_pointer_down(nx, ny, 1280.0, 720.0),
        Some(HardwareSurfaceUiCommand::ShiftBank(8))
    );
    assert_eq!(view.state.bank_offset, 8);
    assert_eq!(format_bank_range_zh(view.state.bank_offset), "第 09–16 轨");
}

#[test]
fn pointer_selects_all_eight_strips() {
    let mut view = HardwareSurfaceView::new(HardwareSurfaceUiSnapshot::default());
    let layout = HardwareSurfaceLayout::compute(1280.0, 720.0);
    for (idx, rect) in layout.strip_rects.iter().enumerate() {
        let (x, y) = rect_center(*rect);
        assert_eq!(
            view.handle_pointer_down(x, y, 1280.0, 720.0),
            Some(HardwareSurfaceUiCommand::SelectStrip(idx as u8))
        );
        assert_eq!(view.state.selected_strip, idx as u8);
    }
}

#[test]
fn calibration_flow_advances_and_marks_strip_calibrated() {
    let mut view = HardwareSurfaceView::new(HardwareSurfaceUiSnapshot::default());
    view.state.selected_strip = 5;
    view.state.strips[5].calibrated = false;
    let layout = HardwareSurfaceLayout::compute(1280.0, 720.0);

    let (sx, sy) = rect_center(layout.calibration_start_rect);
    assert_eq!(
        view.handle_pointer_down(sx, sy, 1280.0, 720.0),
        Some(HardwareSurfaceUiCommand::StartCalibration { strip_index: 5 })
    );
    assert_eq!(
        view.state.calibration_step,
        CalibrationStep::CaptureBottomMin
    );

    let (min_x, min_y) = rect_center(layout.calibration_min_rect);
    assert_eq!(
        view.handle_pointer_down(min_x, min_y, 1280.0, 720.0),
        Some(HardwareSurfaceUiCommand::CaptureCalibrationPoint {
            strip_index: 5,
            step: CalibrationStep::CaptureBottomMin
        })
    );
    assert_eq!(
        view.state.calibration_step,
        CalibrationStep::CaptureUnity0dB
    );

    let (ux, uy) = rect_center(layout.calibration_unity_rect);
    assert_eq!(
        view.handle_pointer_down(ux, uy, 1280.0, 720.0),
        Some(HardwareSurfaceUiCommand::CaptureCalibrationPoint {
            strip_index: 5,
            step: CalibrationStep::CaptureUnity0dB
        })
    );
    assert_eq!(view.state.calibration_step, CalibrationStep::CaptureTopMax);

    let (mx, my) = rect_center(layout.calibration_max_rect);
    assert_eq!(
        view.handle_pointer_down(mx, my, 1280.0, 720.0),
        Some(HardwareSurfaceUiCommand::CaptureCalibrationPoint {
            strip_index: 5,
            step: CalibrationStep::CaptureTopMax
        })
    );
    assert_eq!(view.state.calibration_step, CalibrationStep::Verified);
    assert!(view.state.strips[5].calibrated);
}

#[test]
fn pointer_triggers_fader_sweep_test() {
    let mut view = HardwareSurfaceView::new(HardwareSurfaceUiSnapshot::default());
    let layout = HardwareSurfaceLayout::compute(1280.0, 720.0);
    let (x, y) = rect_center(layout.calibration_sweep_rect);
    assert_eq!(
        view.handle_pointer_down(x, y, 1280.0, 720.0),
        Some(HardwareSurfaceUiCommand::TriggerFaderSweepTest)
    );
}

#[test]
fn pointer_sets_smoothing_time_within_range() {
    let mut view = HardwareSurfaceView::new(HardwareSurfaceUiSnapshot::default());
    let layout = HardwareSurfaceLayout::compute(1280.0, 720.0);
    let (cx, cy) = rect_center(layout.smoothing_slider_rect);
    let cmd = view.handle_pointer_down(cx, cy, 1280.0, 720.0);
    match cmd {
        Some(HardwareSurfaceUiCommand::SetSmoothingTimeMs(ms)) => {
            assert!(ms.is_finite());
            assert!(ms > 50.0 && ms < 70.0);
        }
        other => assert_eq!(
            other,
            Some(HardwareSurfaceUiCommand::SetSmoothingTimeMs(60.5))
        ),
    }
}

#[test]
fn pointer_sets_takeover_modes() {
    let mut view = HardwareSurfaceView::new(HardwareSurfaceUiSnapshot::default());
    let layout = HardwareSurfaceLayout::compute(1280.0, 720.0);
    for (idx, rect) in layout.takeover_mode_rects.iter().enumerate() {
        let (x, y) = rect_center(*rect);
        assert_eq!(
            view.handle_pointer_down(x, y, 1280.0, 720.0),
            Some(HardwareSurfaceUiCommand::SetTakeoverMode(idx as u8))
        );
        assert_eq!(view.state.takeover_mode_index, idx as u8);
    }
}

#[test]
fn out_of_bounds_and_non_finite_coordinates_return_none() {
    let mut view = HardwareSurfaceView::new(HardwareSurfaceUiSnapshot::default());
    assert_eq!(view.handle_pointer_down(-5.0, 10.0, 1280.0, 720.0), None);
    assert_eq!(view.handle_pointer_down(1400.0, 10.0, 1280.0, 720.0), None);
    assert_eq!(view.handle_pointer_down(10.0, 900.0, 1280.0, 720.0), None);
    assert_eq!(
        view.handle_pointer_down(f32::NAN, 10.0, 1280.0, 720.0),
        None
    );
    assert_eq!(
        view.handle_pointer_down(10.0, f32::INFINITY, 1280.0, 720.0),
        None
    );
}

#[test]
fn sync_snapshot_replaces_state_and_fader_db_formats_cleanly() {
    let mut view = HardwareSurfaceView::new(HardwareSurfaceUiSnapshot::default());
    let mut next = HardwareSurfaceUiSnapshot::default();
    next.active_tab = HardwareUiProtocolTab::Osc11;
    next.connected = false;
    next.hui_ping_rtt_ms = None;
    next.bank_offset = 16;
    view.sync_snapshot(next.clone());
    assert_eq!(view.state, next);
    assert_eq!(format_fader_db_zh(0.0), "-∞ dB");
    assert_eq!(format_fader_db_zh(0.75), "0.0 dB");
    assert_eq!(format_fader_db_zh(f32::NAN), "-∞ dB");
}
