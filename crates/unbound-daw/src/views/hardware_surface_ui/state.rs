use unbound_ui::widgets::Draw2dCommand;

use crate::views::hardware_surface_ui::copy::{COPY_DEFAULT_TRACK_NAMES, format_fader_db_zh};
use crate::views::hardware_surface_ui::hit_test::handle_pointer_down_impl;
use crate::views::hardware_surface_ui::render::render_draw2d_frame;
use crate::views::studio_theme::ssot::DawThemeId;

pub const HARDWARE_SURFACE_UI_MAX_PRIMITIVES: usize = 1150;
pub const HARDWARE_SURFACE_STRIP_COUNT: usize = 8;
pub const SMOOTHING_MIN_MS: f32 = 1.0;
pub const SMOOTHING_MAX_MS: f32 = 120.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HardwareUiProtocolTab {
    Mcu,
    Hui,
    Osc11,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrationStep {
    Idle,
    CaptureBottomMin,
    CaptureUnity0dB,
    CaptureTopMax,
    Verified,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StripMappingRowSnapshot {
    pub strip_index: u8,
    pub scribble_upper: String,
    pub scribble_lower: String,
    pub mapped_track_name: String,
    pub fader_normalized: f32,
    pub touched: bool,
    pub mute_led: bool,
    pub solo_led: bool,
    pub rec_led: bool,
    pub calibrated: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HardwareSurfaceUiSnapshot {
    pub active_tab: HardwareUiProtocolTab,
    pub connected: bool,
    pub hui_ping_rtt_ms: Option<u32>,
    pub bank_offset: u16,
    pub smoothing_time_ms: f32,
    pub takeover_mode_index: u8,
    pub calibration_step: CalibrationStep,
    pub selected_strip: u8,
    pub strips: Vec<StripMappingRowSnapshot>,
}

impl Default for HardwareSurfaceUiSnapshot {
    fn default() -> Self {
        let mut strips = Vec::with_capacity(HARDWARE_SURFACE_STRIP_COUNT);
        let levels: [f32; HARDWARE_SURFACE_STRIP_COUNT] =
            [0.75, 0.68, 0.72, 0.58, 0.52, 0.64, 0.80, 0.45];
        for (idx, name) in COPY_DEFAULT_TRACK_NAMES.iter().enumerate() {
            let level = levels[idx];
            strips.push(StripMappingRowSnapshot {
                strip_index: idx as u8,
                scribble_upper: (*name).to_string(),
                scribble_lower: format_fader_db_zh(level),
                mapped_track_name: (*name).to_string(),
                fader_normalized: level,
                touched: false,
                mute_led: false,
                solo_led: false,
                rec_led: idx == 6,
                calibrated: idx < 4,
            });
        }
        Self {
            active_tab: HardwareUiProtocolTab::Mcu,
            connected: true,
            hui_ping_rtt_ms: Some(12),
            bank_offset: 0,
            smoothing_time_ms: 20.0,
            takeover_mode_index: 1,
            calibration_step: CalibrationStep::Idle,
            selected_strip: 0,
            strips,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum HardwareSurfaceUiCommand {
    SelectProtocolTab(HardwareUiProtocolTab),
    ShiftBank(i8),
    SelectStrip(u8),
    StartCalibration {
        strip_index: u8,
    },
    CaptureCalibrationPoint {
        strip_index: u8,
        step: CalibrationStep,
    },
    SetSmoothingTimeMs(f32),
    SetTakeoverMode(u8),
    TriggerFaderSweepTest,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Draw2dFrameOutput {
    pub theme_id: DawThemeId,
    pub viewport_w: f32,
    pub viewport_h: f32,
    pub primitive_count: usize,
    pub commands: Vec<Draw2dCommand>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HardwareSurfaceView {
    pub state: HardwareSurfaceUiSnapshot,
}

impl HardwareSurfaceView {
    #[must_use]
    pub fn new(initial: HardwareSurfaceUiSnapshot) -> Self {
        Self { state: initial }
    }

    pub fn sync_snapshot(&mut self, snapshot: HardwareSurfaceUiSnapshot) {
        self.state = snapshot;
    }

    #[must_use]
    pub fn render_draw2d(
        &self,
        theme_id: DawThemeId,
        viewport_w: f32,
        viewport_h: f32,
    ) -> Draw2dFrameOutput {
        render_draw2d_frame(&self.state, theme_id, viewport_w, viewport_h)
    }

    pub fn handle_pointer_down(
        &mut self,
        x: f32,
        y: f32,
        viewport_w: f32,
        viewport_h: f32,
    ) -> Option<HardwareSurfaceUiCommand> {
        handle_pointer_down_impl(&mut self.state, x, y, viewport_w, viewport_h)
    }
}
