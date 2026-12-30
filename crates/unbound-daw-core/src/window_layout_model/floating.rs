use serde::{Deserialize, Serialize};

use super::WindowLayoutError;

pub const MIN_FLOATING_WIDTH_PX: u32 = 360;
pub const MIN_FLOATING_HEIGHT_PX: u32 = 240;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MonitorId(u16);

impl MonitorId {
    #[must_use]
    pub const fn new(raw: u16) -> Self {
        Self(raw)
    }

    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorDescriptor {
    pub id: MonitorId,
    pub label_zh: String,
    pub origin_x: i32,
    pub origin_y: i32,
    pub width_px: u32,
    pub height_px: u32,
    pub scale_milli: u32,
    pub is_primary: bool,
}

impl MonitorDescriptor {
    pub fn validate(&self) -> Result<(), WindowLayoutError> {
        if self.label_zh.trim().is_empty() {
            return Err(WindowLayoutError::InvalidMonitor {
                monitor_id: self.id.get(),
                reason: "label_zh must not be empty".to_owned(),
            });
        }
        if self.width_px < 640 || self.height_px < 480 {
            return Err(WindowLayoutError::InvalidMonitor {
                monitor_id: self.id.get(),
                reason: "monitor resolution must be at least 640x480".to_owned(),
            });
        }
        if self.scale_milli < 500 || self.scale_milli > 4000 {
            return Err(WindowLayoutError::InvalidMonitor {
                monitor_id: self.id.get(),
                reason: "scale_milli must be within 500..=4000".to_owned(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FloatingWindowMode {
    Docked,
    Floating,
    Minimized,
    Maximized,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FloatingWindowState {
    pub window_id: u32,
    pub studio_id: String,
    pub monitor_id: MonitorId,
    pub mode: FloatingWindowMode,
    pub x: i32,
    pub y: i32,
    pub width_px: u32,
    pub height_px: u32,
    pub z_index: u32,
    pub always_on_top: bool,
}

impl FloatingWindowState {
    pub fn validate(&self) -> Result<(), WindowLayoutError> {
        if self.window_id == 0 {
            return Err(WindowLayoutError::InvalidFloatingWindow {
                window_id: self.window_id,
                reason: "window_id must be non-zero".to_owned(),
            });
        }
        if self.studio_id.trim().is_empty() {
            return Err(WindowLayoutError::InvalidFloatingWindow {
                window_id: self.window_id,
                reason: "studio_id must not be empty".to_owned(),
            });
        }
        if self.width_px < MIN_FLOATING_WIDTH_PX || self.height_px < MIN_FLOATING_HEIGHT_PX {
            return Err(WindowLayoutError::InvalidFloatingWindow {
                window_id: self.window_id,
                reason: format!(
                    "floating window size {}x{} below minimum {}x{}",
                    self.width_px, self.height_px, MIN_FLOATING_WIDTH_PX, MIN_FLOATING_HEIGHT_PX
                ),
            });
        }
        Ok(())
    }

    pub fn clamp_to_monitor(&mut self, monitor: &MonitorDescriptor) {
        self.width_px = self.width_px.clamp(
            MIN_FLOATING_WIDTH_PX,
            monitor.width_px.max(MIN_FLOATING_WIDTH_PX),
        );
        self.height_px = self.height_px.clamp(
            MIN_FLOATING_HEIGHT_PX,
            monitor.height_px.max(MIN_FLOATING_HEIGHT_PX),
        );
        let max_x = monitor.origin_x.saturating_add(
            i32::try_from(monitor.width_px.saturating_sub(self.width_px)).unwrap_or(0),
        );
        let max_y = monitor.origin_y.saturating_add(
            i32::try_from(monitor.height_px.saturating_sub(self.height_px)).unwrap_or(0),
        );
        self.x = self.x.clamp(monitor.origin_x, max_x.max(monitor.origin_x));
        self.y = self.y.clamp(monitor.origin_y, max_y.max(monitor.origin_y));
    }
}
