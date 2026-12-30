use crate::views::hardware_surface_ui::layout::HardwareSurfaceLayout;
use crate::views::hardware_surface_ui::state::{
    CalibrationStep, HardwareSurfaceUiCommand, HardwareSurfaceUiSnapshot, HardwareUiProtocolTab,
    SMOOTHING_MAX_MS, SMOOTHING_MIN_MS,
};
use unbound_ui::math::Rect;

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x.is_finite()
        && y.is_finite()
        && x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

pub fn handle_pointer_down_impl(
    state: &mut HardwareSurfaceUiSnapshot,
    x: f32,
    y: f32,
    viewport_w: f32,
    viewport_h: f32,
) -> Option<HardwareSurfaceUiCommand> {
    if !x.is_finite() || !y.is_finite() || !viewport_w.is_finite() || !viewport_h.is_finite() {
        return None;
    }
    if x < 0.0 || y < 0.0 || x > viewport_w || y > viewport_h {
        return None;
    }

    let layout = HardwareSurfaceLayout::compute(viewport_w, viewport_h);

    let tabs = [
        HardwareUiProtocolTab::Mcu,
        HardwareUiProtocolTab::Hui,
        HardwareUiProtocolTab::Osc11,
    ];
    for (idx, rect) in layout.tab_rects.iter().enumerate() {
        if rect_contains(*rect, x, y) {
            let tab = tabs[idx];
            state.active_tab = tab;
            return Some(HardwareSurfaceUiCommand::SelectProtocolTab(tab));
        }
    }

    if rect_contains(layout.bank_prev_rect, x, y) {
        state.bank_offset = state.bank_offset.saturating_sub(8);
        return Some(HardwareSurfaceUiCommand::ShiftBank(-8));
    }

    if rect_contains(layout.bank_next_rect, x, y) {
        state.bank_offset = state.bank_offset.saturating_add(8);
        return Some(HardwareSurfaceUiCommand::ShiftBank(8));
    }

    if rect_contains(layout.calibration_start_rect, x, y) {
        state.calibration_step = CalibrationStep::CaptureBottomMin;
        return Some(HardwareSurfaceUiCommand::StartCalibration {
            strip_index: state.selected_strip,
        });
    }

    if rect_contains(layout.calibration_min_rect, x, y) {
        state.calibration_step = CalibrationStep::CaptureUnity0dB;
        return Some(HardwareSurfaceUiCommand::CaptureCalibrationPoint {
            strip_index: state.selected_strip,
            step: CalibrationStep::CaptureBottomMin,
        });
    }

    if rect_contains(layout.calibration_unity_rect, x, y) {
        state.calibration_step = CalibrationStep::CaptureTopMax;
        return Some(HardwareSurfaceUiCommand::CaptureCalibrationPoint {
            strip_index: state.selected_strip,
            step: CalibrationStep::CaptureUnity0dB,
        });
    }

    if rect_contains(layout.calibration_max_rect, x, y) {
        state.calibration_step = CalibrationStep::Verified;
        if let Some(strip) = state
            .strips
            .iter_mut()
            .find(|row| row.strip_index == state.selected_strip)
        {
            strip.calibrated = true;
        }
        return Some(HardwareSurfaceUiCommand::CaptureCalibrationPoint {
            strip_index: state.selected_strip,
            step: CalibrationStep::CaptureTopMax,
        });
    }

    if rect_contains(layout.calibration_sweep_rect, x, y) {
        return Some(HardwareSurfaceUiCommand::TriggerFaderSweepTest);
    }

    if rect_contains(layout.smoothing_slider_rect, x, y) {
        let ratio = ((x - layout.smoothing_slider_rect.origin.x)
            / layout.smoothing_slider_rect.size.x.max(1.0))
        .clamp(0.0, 1.0);
        let ms = SMOOTHING_MIN_MS + ratio * (SMOOTHING_MAX_MS - SMOOTHING_MIN_MS);
        state.smoothing_time_ms = ms;
        return Some(HardwareSurfaceUiCommand::SetSmoothingTimeMs(ms));
    }

    for (idx, rect) in layout.takeover_mode_rects.iter().enumerate() {
        if rect_contains(*rect, x, y) {
            let mode = idx as u8;
            state.takeover_mode_index = mode;
            return Some(HardwareSurfaceUiCommand::SetTakeoverMode(mode));
        }
    }

    for (idx, rect) in layout.strip_rects.iter().enumerate() {
        if rect_contains(*rect, x, y) {
            let strip_idx = idx as u8;
            state.selected_strip = strip_idx;
            return Some(HardwareSurfaceUiCommand::SelectStrip(strip_idx));
        }
    }

    None
}
