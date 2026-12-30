pub mod dock_tree;
pub mod floating;
pub mod persistence;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use dock_tree::{
    DEFAULT_SPLIT_RATIO_MILLI, DockNode, DockRect, MAX_SPLIT_RATIO_MILLI, MIN_SPLIT_RATIO_MILLI,
    PaneId, SplitAxis, resolve_dock_rects,
};
pub use floating::{
    FloatingWindowMode, FloatingWindowState, MIN_FLOATING_HEIGHT_PX, MIN_FLOATING_WIDTH_PX,
    MonitorDescriptor, MonitorId,
};
pub use persistence::{
    STUDIO_WINDOW_LAYOUT_EXTENSION_KEY, STUDIO_WINDOW_LAYOUT_SCHEMA_VERSION, WindowLayoutEnvelope,
    build_layout_envelope, compute_layout_checksum_hex, compute_layout_checksum_u64,
    decode_layout_envelope_value, decode_layout_json, encode_layout_json,
    load_window_layout_from_project, save_window_layout_to_project,
};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum WindowLayoutError {
    #[error("invalid monitor descriptor {monitor_id}: {reason}")]
    InvalidMonitor { monitor_id: u16, reason: String },
    #[error("monitor not found: {monitor_id}")]
    MonitorNotFound { monitor_id: u16 },
    #[error("invalid dock tree: {reason}")]
    InvalidDockTree { reason: String },
    #[error("invalid floating window {window_id}: {reason}")]
    InvalidFloatingWindow { window_id: u32, reason: String },
    #[error("floating window not found: {window_id}")]
    FloatingWindowNotFound { window_id: u32 },
    #[error("missing schema_version in studio window layout payload")]
    MissingSchemaVersion,
    #[error(
        "unsupported studio window layout schema_version {found} (max supported: {max_supported})"
    )]
    UnsupportedSchemaVersion { found: u32, max_supported: u32 },
    #[error("studio window layout checksum mismatch: expected {expected}, got {actual}")]
    ChecksumMismatch { expected: String, actual: String },
    #[error("studio window layout serialization failed: {message}")]
    Serialization { message: String },
    #[error("studio window layout deserialization failed: {message}")]
    Deserialization { message: String },
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum WindowLayoutPresetKind {
    #[default]
    SingleScreenCompact,
    DualScreenMixAndStudio,
    TripleScreenMastering,
    FloatingInspector,
}

impl WindowLayoutPresetKind {
    pub const ALL: [Self; 4] = [
        Self::SingleScreenCompact,
        Self::DualScreenMixAndStudio,
        Self::TripleScreenMastering,
        Self::FloatingInspector,
    ];

    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::SingleScreenCompact => "single_screen_compact",
            Self::DualScreenMixAndStudio => "dual_screen_mix_and_studio",
            Self::TripleScreenMastering => "triple_screen_mastering",
            Self::FloatingInspector => "floating_inspector",
        }
    }

    #[must_use]
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::SingleScreenCompact => "单屏紧凑停靠",
            Self::DualScreenMixAndStudio => "双屏混音与工作室",
            Self::TripleScreenMastering => "三屏母带工作台",
            Self::FloatingInspector => "浮动检视窗模式",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowLayoutState {
    pub active_preset: WindowLayoutPresetKind,
    pub monitors: BTreeMap<MonitorId, MonitorDescriptor>,
    pub screen_docks: BTreeMap<MonitorId, DockNode>,
    pub floating_windows: BTreeMap<u32, FloatingWindowState>,
    pub active_studio_id: Option<String>,
    pub pinned_studio_ids: BTreeSet<String>,
    pub next_window_id: u32,
    pub revision: u64,
}

impl Default for WindowLayoutState {
    fn default() -> Self {
        Self::from_preset(WindowLayoutPresetKind::SingleScreenCompact)
    }
}

impl WindowLayoutState {
    #[must_use]
    pub fn from_preset(preset: WindowLayoutPresetKind) -> Self {
        let mut monitors = BTreeMap::new();
        let mut screen_docks = BTreeMap::new();
        let mut floating_windows = BTreeMap::new();
        let mut pinned_studio_ids = BTreeSet::new();
        pinned_studio_ids.insert("spatial_reverb_studio".to_owned());
        pinned_studio_ids.insert("modular_studio".to_owned());
        pinned_studio_ids.insert("tape_console_studio".to_owned());
        pinned_studio_ids.insert("control_surface_studio".to_owned());

        let m0 = MonitorId::new(0);
        monitors.insert(
            m0,
            MonitorDescriptor {
                id: m0,
                label_zh: "主显示器".to_owned(),
                origin_x: 0,
                origin_y: 0,
                width_px: 1920,
                height_px: 1080,
                scale_milli: 1000,
                is_primary: true,
            },
        );

        let mut next_window_id = 1_u32;

        match preset {
            WindowLayoutPresetKind::SingleScreenCompact => {
                screen_docks.insert(
                    m0,
                    DockNode::tab_group(
                        PaneId::new(1),
                        vec![
                            "spatial_reverb_studio".to_owned(),
                            "modular_studio".to_owned(),
                            "tape_console_studio".to_owned(),
                        ],
                        0,
                    ),
                );
            }
            WindowLayoutPresetKind::DualScreenMixAndStudio => {
                let m1 = MonitorId::new(1);
                monitors.insert(
                    m1,
                    MonitorDescriptor {
                        id: m1,
                        label_zh: "副显示器（工作室）".to_owned(),
                        origin_x: 1920,
                        origin_y: 0,
                        width_px: 1920,
                        height_px: 1080,
                        scale_milli: 1000,
                        is_primary: false,
                    },
                );
                screen_docks.insert(
                    m0,
                    DockNode::tab_group(
                        PaneId::new(1),
                        vec![
                            "tape_console_studio".to_owned(),
                            "control_surface_studio".to_owned(),
                        ],
                        0,
                    ),
                );
                screen_docks.insert(
                    m1,
                    DockNode::split(
                        SplitAxis::Horizontal,
                        550,
                        DockNode::tab_group(
                            PaneId::new(2),
                            vec!["spatial_reverb_studio".to_owned()],
                            0,
                        ),
                        DockNode::tab_group(PaneId::new(3), vec!["modular_studio".to_owned()], 0),
                    ),
                );
            }
            WindowLayoutPresetKind::TripleScreenMastering => {
                let m1 = MonitorId::new(1);
                let m2 = MonitorId::new(2);
                monitors.insert(
                    m1,
                    MonitorDescriptor {
                        id: m1,
                        label_zh: "副显示器（母带）".to_owned(),
                        origin_x: 1920,
                        origin_y: 0,
                        width_px: 2560,
                        height_px: 1440,
                        scale_milli: 1000,
                        is_primary: false,
                    },
                );
                monitors.insert(
                    m2,
                    MonitorDescriptor {
                        id: m2,
                        label_zh: "监测副屏（响度）".to_owned(),
                        origin_x: 4480,
                        origin_y: 0,
                        width_px: 1920,
                        height_px: 1080,
                        scale_milli: 1000,
                        is_primary: false,
                    },
                );
                screen_docks.insert(
                    m0,
                    DockNode::tab_group(PaneId::new(1), vec!["tape_console_studio".to_owned()], 0),
                );
                screen_docks.insert(
                    m1,
                    DockNode::split(
                        SplitAxis::Vertical,
                        500,
                        DockNode::tab_group(
                            PaneId::new(2),
                            vec!["mastering_rack_studio".to_owned()],
                            0,
                        ),
                        DockNode::tab_group(
                            PaneId::new(3),
                            vec!["spectral_dynamics_studio".to_owned()],
                            0,
                        ),
                    ),
                );
                screen_docks.insert(
                    m2,
                    DockNode::tab_group(
                        PaneId::new(4),
                        vec!["broadcast_loudness_studio".to_owned()],
                        0,
                    ),
                );
            }
            WindowLayoutPresetKind::FloatingInspector => {
                screen_docks.insert(
                    m0,
                    DockNode::tab_group(PaneId::new(1), vec!["modular_studio".to_owned()], 0),
                );
                floating_windows.insert(
                    1,
                    FloatingWindowState {
                        window_id: 1,
                        studio_id: "spatial_reverb_studio".to_owned(),
                        monitor_id: m0,
                        mode: FloatingWindowMode::Floating,
                        x: 160,
                        y: 120,
                        width_px: 1120,
                        height_px: 640,
                        z_index: 1,
                        always_on_top: true,
                    },
                );
                next_window_id = 2;
            }
        }

        Self {
            active_preset: preset,
            monitors,
            screen_docks,
            floating_windows,
            active_studio_id: Some("spatial_reverb_studio".to_owned()),
            pinned_studio_ids,
            next_window_id,
            revision: 1,
        }
    }

    pub fn validate(&self) -> Result<(), WindowLayoutError> {
        if self.monitors.is_empty() {
            return Err(WindowLayoutError::InvalidMonitor {
                monitor_id: 0,
                reason: "at least one monitor is required".to_owned(),
            });
        }
        for (id, desc) in &self.monitors {
            if *id != desc.id {
                return Err(WindowLayoutError::InvalidMonitor {
                    monitor_id: id.get(),
                    reason: "monitor key mismatch".to_owned(),
                });
            }
            desc.validate()?;
        }
        let mut seen_panes = BTreeSet::new();
        for (monitor_id, root) in &self.screen_docks {
            if !self.monitors.contains_key(monitor_id) {
                return Err(WindowLayoutError::MonitorNotFound {
                    monitor_id: monitor_id.get(),
                });
            }
            root.validate(&mut seen_panes)?;
        }
        for (win_id, win) in &self.floating_windows {
            if *win_id != win.window_id {
                return Err(WindowLayoutError::InvalidFloatingWindow {
                    window_id: *win_id,
                    reason: "window_id key mismatch".to_owned(),
                });
            }
            if !self.monitors.contains_key(&win.monitor_id) {
                return Err(WindowLayoutError::MonitorNotFound {
                    monitor_id: win.monitor_id.get(),
                });
            }
            win.validate()?;
        }
        Ok(())
    }

    #[must_use]
    pub fn normalized(&self) -> Self {
        let mut copy = self.clone();
        for win in copy.floating_windows.values_mut() {
            if let Some(monitor) = copy.monitors.get(&win.monitor_id) {
                win.clamp_to_monitor(monitor);
            }
        }
        copy
    }

    pub fn undock_studio(
        &mut self,
        studio_id: impl Into<String>,
        monitor_id: MonitorId,
        width_px: u32,
        height_px: u32,
    ) -> Result<u32, WindowLayoutError> {
        let monitor =
            self.monitors
                .get(&monitor_id)
                .cloned()
                .ok_or(WindowLayoutError::MonitorNotFound {
                    monitor_id: monitor_id.get(),
                })?;
        let studio = studio_id.into();
        if studio.trim().is_empty() {
            return Err(WindowLayoutError::InvalidFloatingWindow {
                window_id: self.next_window_id,
                reason: "studio_id must not be empty".to_owned(),
            });
        }
        let max_z = self
            .floating_windows
            .values()
            .map(|w| w.z_index)
            .max()
            .unwrap_or(0);
        let window_id = self.next_window_id;
        self.next_window_id = self.next_window_id.saturating_add(1);
        let mut win = FloatingWindowState {
            window_id,
            studio_id: studio.clone(),
            monitor_id,
            mode: FloatingWindowMode::Floating,
            x: monitor.origin_x + 64,
            y: monitor.origin_y + 48,
            width_px: width_px.max(MIN_FLOATING_WIDTH_PX),
            height_px: height_px.max(MIN_FLOATING_HEIGHT_PX),
            z_index: max_z.saturating_add(1),
            always_on_top: false,
        };
        win.clamp_to_monitor(&monitor);
        win.validate()?;
        self.floating_windows.insert(window_id, win);
        self.active_studio_id = Some(studio);
        self.revision = self.revision.saturating_add(1);
        Ok(window_id)
    }

    pub fn transition_window_mode(
        &mut self,
        window_id: u32,
        target_mode: FloatingWindowMode,
    ) -> Result<(), WindowLayoutError> {
        let win = self
            .floating_windows
            .get_mut(&window_id)
            .ok_or(WindowLayoutError::FloatingWindowNotFound { window_id })?;
        win.mode = target_mode;
        if target_mode == FloatingWindowMode::Maximized
            && let Some(monitor) = self.monitors.get(&win.monitor_id)
        {
            win.x = monitor.origin_x;
            win.y = monitor.origin_y;
            win.width_px = monitor.width_px;
            win.height_px = monitor.height_px;
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn redock_window(
        &mut self,
        window_id: u32,
        target_monitor: MonitorId,
    ) -> Result<String, WindowLayoutError> {
        if !self.monitors.contains_key(&target_monitor) {
            return Err(WindowLayoutError::MonitorNotFound {
                monitor_id: target_monitor.get(),
            });
        }
        let win = self
            .floating_windows
            .remove(&window_id)
            .ok_or(WindowLayoutError::FloatingWindowNotFound { window_id })?;
        let studio = win.studio_id;
        if let Some(dock) = self.screen_docks.get_mut(&target_monitor) {
            dock.insert_studio_into_first_tab_group(&studio);
        } else {
            let next_pane = self.allocate_next_pane_id();
            self.screen_docks.insert(
                target_monitor,
                DockNode::tab_group(next_pane, vec![studio.clone()], 0),
            );
        }
        self.active_studio_id = Some(studio.clone());
        self.revision = self.revision.saturating_add(1);
        Ok(studio)
    }

    pub fn move_window_to_monitor(
        &mut self,
        window_id: u32,
        target_monitor: MonitorId,
    ) -> Result<(), WindowLayoutError> {
        let monitor = self.monitors.get(&target_monitor).cloned().ok_or(
            WindowLayoutError::MonitorNotFound {
                monitor_id: target_monitor.get(),
            },
        )?;
        let win = self
            .floating_windows
            .get_mut(&window_id)
            .ok_or(WindowLayoutError::FloatingWindowNotFound { window_id })?;
        win.monitor_id = target_monitor;
        win.x = monitor.origin_x + 48;
        win.y = monitor.origin_y + 48;
        win.clamp_to_monitor(&monitor);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn bring_to_front(&mut self, window_id: u32) -> Result<u32, WindowLayoutError> {
        if !self.floating_windows.contains_key(&window_id) {
            return Err(WindowLayoutError::FloatingWindowNotFound { window_id });
        }
        let next_z = self
            .floating_windows
            .values()
            .map(|w| w.z_index)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        if let Some(win) = self.floating_windows.get_mut(&window_id) {
            win.z_index = next_z;
            self.active_studio_id = Some(win.studio_id.clone());
        }
        self.revision = self.revision.saturating_add(1);
        Ok(next_z)
    }

    #[must_use]
    pub fn allocate_next_pane_id(&self) -> PaneId {
        let mut max_id = 0_u32;
        for root in self.screen_docks.values() {
            max_id = max_id.max(root.max_pane_id());
        }
        PaneId::new(max_id.saturating_add(1))
    }
}
