use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonitorOrientation {
    Landscape,
    Portrait,
    LandscapeFlipped,
    PortraitFlipped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PhysicalRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl PhysicalRect {
    pub fn right(self) -> i64 {
        i64::from(self.x) + i64::from(self.width)
    }

    pub fn bottom(self) -> i64 {
        i64::from(self.y) + i64::from(self.height)
    }

    pub fn contains_point(self, px: i32, py: i32) -> bool {
        let x = i64::from(px);
        let y = i64::from(py);
        x >= i64::from(self.x) && x < self.right() && y >= i64::from(self.y) && y < self.bottom()
    }

    pub fn intersection_area(self, other: Self) -> u64 {
        let left = i64::from(self.x).max(i64::from(other.x));
        let top = i64::from(self.y).max(i64::from(other.y));
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        if right <= left || bottom <= top {
            0
        } else {
            ((right - left) as u64).saturating_mul((bottom - top) as u64)
        }
    }

    pub fn to_logical(self, scale_bps: u32) -> LogicalRect {
        let safe_bps = scale_bps.max(1);
        LogicalRect {
            x: div_round_i64(
                i64::from(self.x).saturating_mul(10_000),
                i64::from(safe_bps),
            ),
            y: div_round_i64(
                i64::from(self.y).saturating_mul(10_000),
                i64::from(safe_bps),
            ),
            width: scale_u32(self.width, 10_000, safe_bps),
            height: scale_u32(self.height, 10_000, safe_bps),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LogicalRect {
    pub x: i64,
    pub y: i64,
    pub width: u32,
    pub height: u32,
}

impl LogicalRect {
    pub fn to_physical(self, scale_bps: u32) -> PhysicalRect {
        let px = div_round_i64(self.x.saturating_mul(i64::from(scale_bps)), 10_000);
        let py = div_round_i64(self.y.saturating_mul(i64::from(scale_bps)), 10_000);
        PhysicalRect {
            x: clamp_i64_to_i32(px),
            y: clamp_i64_to_i32(py),
            width: scale_u32(self.width, scale_bps, 10_000),
            height: scale_u32(self.height, scale_bps, 10_000),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorProfile {
    pub id: String,
    pub display_name: String,
    pub edid_fingerprint: String,
    pub is_primary: bool,
    pub bounds_px: PhysicalRect,
    pub work_area_px: PhysicalRect,
    pub scale_bps: u32,
    pub orientation: MonitorOrientation,
}

impl MonitorProfile {
    pub fn work_area_logical(&self) -> LogicalRect {
        self.work_area_px.to_logical(self.scale_bps)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorTopology {
    pub primary_id: String,
    pub monitors: BTreeMap<String, MonitorProfile>,
}

impl MonitorTopology {
    pub fn new(primary_id: String, profiles: Vec<MonitorProfile>) -> Result<Self, RestoreError> {
        let mut monitors = BTreeMap::new();
        for profile in profiles {
            if profile.id.trim().is_empty() {
                return Err(RestoreError::InvalidTopology(
                    "显示器标识不能为空".to_string(),
                ));
            }
            if monitors.contains_key(&profile.id) {
                return Err(RestoreError::InvalidTopology(format!(
                    "存在重复的显示器标识: {}",
                    profile.id
                )));
            }
            monitors.insert(profile.id.clone(), profile);
        }
        let topology = Self {
            primary_id,
            monitors,
        };
        topology.validate()?;
        Ok(topology)
    }

    pub fn validate(&self) -> Result<(), RestoreError> {
        if self.monitors.is_empty() {
            return Err(RestoreError::InvalidTopology(
                "显示器拓扑不能为空".to_string(),
            ));
        }
        if !self.monitors.contains_key(&self.primary_id) {
            return Err(RestoreError::InvalidTopology(format!(
                "主显示器标识不存在: {}",
                self.primary_id
            )));
        }
        let mut primary_count = 0usize;
        for (key, profile) in &self.monitors {
            if key != &profile.id {
                return Err(RestoreError::InvalidTopology(format!(
                    "显示器索引键与标识不一致: {}",
                    key
                )));
            }
            if profile.scale_bps < 5_000 || profile.scale_bps > 40_000 {
                return Err(RestoreError::InvalidTopology(format!(
                    "显示器缩放比例超出允许范围 [5000, 40000]: {} -> {}",
                    profile.id, profile.scale_bps
                )));
            }
            if profile.bounds_px.width == 0 || profile.bounds_px.height == 0 {
                return Err(RestoreError::InvalidTopology(format!(
                    "显示器物理分辨率必须大于零: {}",
                    profile.id
                )));
            }
            if profile.work_area_px.width == 0 || profile.work_area_px.height == 0 {
                return Err(RestoreError::InvalidTopology(format!(
                    "显示器可用工作区必须大于零: {}",
                    profile.id
                )));
            }
            if profile.work_area_px.intersection_area(profile.bounds_px) == 0 {
                return Err(RestoreError::InvalidTopology(format!(
                    "显示器工作区与物理边界无交集: {}",
                    profile.id
                )));
            }
            if profile.is_primary {
                primary_count += 1;
            }
        }
        if primary_count > 1 {
            return Err(RestoreError::InvalidTopology(
                "显示器拓扑中不能存在多个主显示器".to_string(),
            ));
        }
        Ok(())
    }

    pub fn primary(&self) -> Result<&MonitorProfile, RestoreError> {
        self.monitors.get(&self.primary_id).ok_or_else(|| {
            RestoreError::InvalidTopology(format!("主显示器不存在: {}", self.primary_id))
        })
    }

    pub fn virtual_bounds(&self) -> Option<PhysicalRect> {
        let mut iter = self.monitors.values();
        let first = iter.next()?;
        let mut min_x = i64::from(first.bounds_px.x);
        let mut min_y = i64::from(first.bounds_px.y);
        let mut max_x = first.bounds_px.right();
        let mut max_y = first.bounds_px.bottom();
        for profile in iter {
            min_x = min_x.min(i64::from(profile.bounds_px.x));
            min_y = min_y.min(i64::from(profile.bounds_px.y));
            max_x = max_x.max(profile.bounds_px.right());
            max_y = max_y.max(profile.bounds_px.bottom());
        }
        let width = (max_x - min_x).clamp(0, i64::from(u32::MAX)) as u32;
        let height = (max_y - min_y).clamp(0, i64::from(u32::MAX)) as u32;
        Some(PhysicalRect {
            x: clamp_i64_to_i32(min_x),
            y: clamp_i64_to_i32(min_y),
            width,
            height,
        })
    }

    pub fn monitor_at_point(&self, px: i32, py: i32) -> Option<&MonitorProfile> {
        self.monitors
            .values()
            .find(|m| m.bounds_px.contains_point(px, py))
    }

    pub fn fingerprint(&self) -> String {
        let mut parts = Vec::with_capacity(self.monitors.len());
        for m in self.monitors.values() {
            parts.push(format!(
                "{}:{}@{}x{}+{}+{}:{}",
                m.id,
                m.edid_fingerprint,
                m.bounds_px.width,
                m.bounds_px.height,
                m.bounds_px.x,
                m.bounds_px.y,
                m.scale_bps
            ));
        }
        format!("primary={}|{}", self.primary_id, parts.join(";"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DockZone {
    Left,
    Right,
    Top,
    Bottom,
    Center,
    Floating,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SplitAxis {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PanelRestorePolicy {
    PreservePosition,
    SnapToPrimary,
    CollapseToDrawer,
    ForceVisible,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockedPanelState {
    pub panel_id: String,
    pub zone: DockZone,
    pub tab_group_id: String,
    pub tab_order: u32,
    pub preferred_logical_size: (u32, u32),
    pub min_logical_size: (u32, u32),
    pub max_logical_size: Option<(u32, u32)>,
    pub collapsed: bool,
    pub visible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FloatingWindowState {
    pub panel_id: String,
    pub saved_monitor_id: String,
    pub saved_edid_fingerprint: String,
    pub saved_scale_bps: u32,
    pub logical_rect: LogicalRect,
    pub min_logical_size: (u32, u32),
    pub max_logical_size: Option<(u32, u32)>,
    pub z_order: u32,
    pub always_on_top: bool,
    pub is_minimized: bool,
    pub is_maximized: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitRatioSpec {
    pub split_id: String,
    pub axis: SplitAxis,
    pub ratio_bps: u32,
    pub first_min_logical: u32,
    pub second_min_logical: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockLayoutSnapshot {
    pub schema_version: u32,
    pub profile_name: String,
    pub saved_topology_fingerprint: String,
    pub primary_scale_bps: u32,
    pub docked_panels: BTreeMap<String, DockedPanelState>,
    pub floating_windows: BTreeMap<String, FloatingWindowState>,
    pub splits: BTreeMap<String, SplitRatioSpec>,
}

impl DockLayoutSnapshot {
    pub fn validate(&self) -> Result<(), RestoreError> {
        if self.schema_version != 1 {
            return Err(RestoreError::UnsupportedSchemaVersion(self.schema_version));
        }
        if self.profile_name.trim().is_empty() {
            return Err(RestoreError::InvalidSnapshot(
                "布局配置名称不能为空".to_string(),
            ));
        }
        if self.primary_scale_bps < 5_000 || self.primary_scale_bps > 40_000 {
            return Err(RestoreError::InvalidSnapshot(format!(
                "快照主缩放比例无效: {}",
                self.primary_scale_bps
            )));
        }
        for (key, panel) in &self.docked_panels {
            if key != &panel.panel_id || panel.panel_id.trim().is_empty() {
                return Err(RestoreError::InvalidSnapshot(format!(
                    "停靠面板标识无效或索引不一致: {}",
                    key
                )));
            }
            if let Some((max_w, max_h)) = panel.max_logical_size
                && (max_w < panel.min_logical_size.0 || max_h < panel.min_logical_size.1)
            {
                return Err(RestoreError::InvalidSnapshot(format!(
                    "停靠面板最大尺寸小于最小尺寸: {}",
                    panel.panel_id
                )));
            }
        }
        for (key, win) in &self.floating_windows {
            if key != &win.panel_id || win.panel_id.trim().is_empty() {
                return Err(RestoreError::InvalidSnapshot(format!(
                    "浮动窗口标识无效或索引不一致: {}",
                    key
                )));
            }
            if win.saved_scale_bps < 5_000 || win.saved_scale_bps > 40_000 {
                return Err(RestoreError::InvalidSnapshot(format!(
                    "浮动窗口保存缩放比例无效: {} -> {}",
                    win.panel_id, win.saved_scale_bps
                )));
            }
            if win.logical_rect.width == 0 || win.logical_rect.height == 0 {
                return Err(RestoreError::InvalidSnapshot(format!(
                    "浮动窗口逻辑尺寸必须大于零: {}",
                    win.panel_id
                )));
            }
            if let Some((max_w, max_h)) = win.max_logical_size
                && (max_w < win.min_logical_size.0 || max_h < win.min_logical_size.1)
            {
                return Err(RestoreError::InvalidSnapshot(format!(
                    "浮动窗口最大尺寸小于最小尺寸: {}",
                    win.panel_id
                )));
            }
        }
        for (key, split) in &self.splits {
            if key != &split.split_id || split.split_id.trim().is_empty() {
                return Err(RestoreError::InvalidSnapshot(format!(
                    "分割条标识无效或索引不一致: {}",
                    key
                )));
            }
            if split.ratio_bps > 10_000 {
                return Err(RestoreError::InvalidSnapshot(format!(
                    "分割比例超出允许范围 [0, 10000]: {} -> {}",
                    split.split_id, split.ratio_bps
                )));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestoreMode {
    Exact,
    BestFitFallback,
    SingleMonitorCompact,
    SafePrimaryOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TitleBarGuardConfig {
    pub min_visible_width_logical: u32,
    pub min_visible_height_logical: u32,
    pub edge_margin_logical: u32,
}

impl Default for TitleBarGuardConfig {
    fn default() -> Self {
        Self {
            min_visible_width_logical: 160,
            min_visible_height_logical: 36,
            edge_margin_logical: 8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestorePolicy {
    pub mode: RestoreMode,
    pub allow_dpi_rescaling: bool,
    pub enforce_min_titlebar_visibility: bool,
    pub allow_edid_rebind: bool,
    pub compact_collapse_zones: BTreeSet<DockZone>,
    pub panel_overrides: BTreeMap<String, PanelRestorePolicy>,
    pub titlebar_guard: TitleBarGuardConfig,
}

impl Default for RestorePolicy {
    fn default() -> Self {
        let mut compact_collapse_zones = BTreeSet::new();
        compact_collapse_zones.insert(DockZone::Left);
        compact_collapse_zones.insert(DockZone::Right);
        Self {
            mode: RestoreMode::BestFitFallback,
            allow_dpi_rescaling: true,
            enforce_min_titlebar_visibility: true,
            allow_edid_rebind: true,
            compact_collapse_zones,
            panel_overrides: BTreeMap::new(),
            titlebar_guard: TitleBarGuardConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RestoreDiagnosticCode {
    MonitorMissingRebound,
    MonitorReboundByEdid,
    DpiRescaled,
    ClampedToWorkArea,
    TitleBarRecovered,
    SplitRatioClamped,
    MinSizeEnforced,
    MaxSizeEnforced,
    CollapsedOnCompact,
    DuplicateTabOrderNormalized,
    ForcedVisibleByPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreDiagnostic {
    pub code: RestoreDiagnosticCode,
    pub target_id: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoredFloatingWindow {
    pub panel_id: String,
    pub target_monitor_id: String,
    pub target_scale_bps: u32,
    pub physical_rect: PhysicalRect,
    pub logical_rect: LogicalRect,
    pub was_rebound: bool,
    pub was_rescaled: bool,
    pub was_clamped: bool,
    pub z_order: u32,
    pub always_on_top: bool,
    pub is_minimized: bool,
    pub is_maximized: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoredDockedPanel {
    pub panel_id: String,
    pub zone: DockZone,
    pub tab_group_id: String,
    pub tab_order: u32,
    pub logical_size: (u32, u32),
    pub physical_size: (u32, u32),
    pub collapsed: bool,
    pub visible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoredSplitRatio {
    pub split_id: String,
    pub axis: SplitAxis,
    pub ratio_bps: u32,
    pub clamped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreResult {
    pub applied_mode: RestoreMode,
    pub target_topology_fingerprint: String,
    pub docked_panels: BTreeMap<String, RestoredDockedPanel>,
    pub floating_windows: BTreeMap<String, RestoredFloatingWindow>,
    pub splits: BTreeMap<String, RestoredSplitRatio>,
    pub diagnostics: Vec<RestoreDiagnostic>,
    pub rebound_count: usize,
    pub rescaled_count: usize,
    pub clamped_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreDiffSummary {
    pub moved_floating_panels: BTreeSet<String>,
    pub resized_floating_panels: BTreeSet<String>,
    pub changed_splits: BTreeSet<String>,
    pub changed_dock_states: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestoreError {
    InvalidTopology(String),
    InvalidSnapshot(String),
    UnsupportedSchemaVersion(u32),
    ExactMonitorUnavailable(String),
}

impl fmt::Display for RestoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTopology(msg) => write!(f, "显示器拓扑无效: {}", msg),
            Self::InvalidSnapshot(msg) => write!(f, "布局快照无效: {}", msg),
            Self::UnsupportedSchemaVersion(v) => write!(f, "不支持的布局快照版本: {}", v),
            Self::ExactMonitorUnavailable(id) => {
                write!(f, "精确恢复模式下目标显示器不可用: {}", id)
            }
        }
    }
}

impl std::error::Error for RestoreError {}

pub struct RestoreEngine;

impl RestoreEngine {
    pub fn restore(
        snapshot: &DockLayoutSnapshot,
        topology: &MonitorTopology,
        policy: &RestorePolicy,
    ) -> Result<RestoreResult, RestoreError> {
        topology.validate()?;
        snapshot.validate()?;
        let primary = topology.primary()?;
        let mut diagnostics = Vec::new();
        let mut rebound_count = 0usize;
        let mut rescaled_count = 0usize;
        let mut clamped_count = 0usize;

        let mut floating_windows = BTreeMap::new();
        for (panel_id, win) in &snapshot.floating_windows {
            let override_policy = policy.panel_overrides.get(panel_id).copied();
            let (target_monitor, was_rebound, rebind_code) =
                resolve_target_monitor(win, topology, primary, policy, override_policy)?;
            if was_rebound {
                rebound_count += 1;
                if let Some(code) = rebind_code {
                    let message = match code {
                        RestoreDiagnosticCode::MonitorReboundByEdid => {
                            format!(
                                "浮动窗口 {} 原显示器 {} 缺失，已按 EDID 指纹重绑至 {}",
                                panel_id, win.saved_monitor_id, target_monitor.id
                            )
                        }
                        _ => format!(
                            "浮动窗口 {} 原显示器 {} 缺失，已重绑至 {}",
                            panel_id, win.saved_monitor_id, target_monitor.id
                        ),
                    };
                    diagnostics.push(RestoreDiagnostic {
                        code,
                        target_id: panel_id.clone(),
                        message,
                    });
                }
            }

            let target_scale_bps = target_monitor.scale_bps;
            let mut was_rescaled = false;
            if policy.allow_dpi_rescaling && target_scale_bps != win.saved_scale_bps {
                was_rescaled = true;
                rescaled_count += 1;
                diagnostics.push(RestoreDiagnostic {
                    code: RestoreDiagnosticCode::DpiRescaled,
                    target_id: panel_id.clone(),
                    message: format!(
                        "浮动窗口 {} 缩放比例由 {} bps 调整为 {} bps",
                        panel_id, win.saved_scale_bps, target_scale_bps
                    ),
                });
            }

            let effective_scale_bps = if policy.allow_dpi_rescaling {
                target_scale_bps
            } else {
                win.saved_scale_bps
            };

            let mut logical_w = win.logical_rect.width.max(win.min_logical_size.0.max(1));
            let mut logical_h = win.logical_rect.height.max(win.min_logical_size.1.max(1));
            if logical_w > win.logical_rect.width || logical_h > win.logical_rect.height {
                diagnostics.push(RestoreDiagnostic {
                    code: RestoreDiagnosticCode::MinSizeEnforced,
                    target_id: panel_id.clone(),
                    message: format!(
                        "浮动窗口 {} 已按最小逻辑尺寸修正为 {}x{}",
                        panel_id, logical_w, logical_h
                    ),
                });
            }
            if let Some((max_w, max_h)) = win.max_logical_size {
                let before_w = logical_w;
                let before_h = logical_h;
                logical_w = logical_w.min(max_w.max(1));
                logical_h = logical_h.min(max_h.max(1));
                if logical_w < before_w || logical_h < before_h {
                    diagnostics.push(RestoreDiagnostic {
                        code: RestoreDiagnosticCode::MaxSizeEnforced,
                        target_id: panel_id.clone(),
                        message: format!(
                            "浮动窗口 {} 已按最大逻辑尺寸限制为 {}x{}",
                            panel_id, logical_w, logical_h
                        ),
                    });
                }
            }

            let desired_logical = LogicalRect {
                x: win.logical_rect.x,
                y: win.logical_rect.y,
                width: logical_w,
                height: logical_h,
            };

            let raw_physical = if win.is_maximized {
                target_monitor.work_area_px
            } else if was_rebound {
                let work_log = target_monitor.work_area_logical();
                let centered_x = work_log.x
                    + i64::from(work_log.width.saturating_sub(desired_logical.width)) / 2;
                let centered_y = work_log.y
                    + i64::from(work_log.height.saturating_sub(desired_logical.height)) / 2;
                LogicalRect {
                    x: centered_x,
                    y: centered_y,
                    width: desired_logical.width,
                    height: desired_logical.height,
                }
                .to_physical(effective_scale_bps)
            } else {
                desired_logical.to_physical(effective_scale_bps)
            };

            let (final_physical, was_clamped, titlebar_recovered) = clamp_to_work_area(
                raw_physical,
                target_monitor.work_area_px,
                target_scale_bps,
                policy,
            );
            if was_clamped {
                clamped_count += 1;
                diagnostics.push(RestoreDiagnostic {
                    code: RestoreDiagnosticCode::ClampedToWorkArea,
                    target_id: panel_id.clone(),
                    message: format!(
                        "浮动窗口 {} 已收敛至显示器 {} 工作区内",
                        panel_id, target_monitor.id
                    ),
                });
            }
            if titlebar_recovered {
                diagnostics.push(RestoreDiagnostic {
                    code: RestoreDiagnosticCode::TitleBarRecovered,
                    target_id: panel_id.clone(),
                    message: format!("浮动窗口 {} 标题栏区域已恢复至可拖拽范围", panel_id),
                });
            }

            let final_logical = final_physical.to_logical(target_scale_bps);
            floating_windows.insert(
                panel_id.clone(),
                RestoredFloatingWindow {
                    panel_id: panel_id.clone(),
                    target_monitor_id: target_monitor.id.clone(),
                    target_scale_bps,
                    physical_rect: final_physical,
                    logical_rect: final_logical,
                    was_rebound,
                    was_rescaled,
                    was_clamped,
                    z_order: win.z_order,
                    always_on_top: win.always_on_top,
                    is_minimized: win.is_minimized,
                    is_maximized: win.is_maximized,
                },
            );
        }

        let docked_panels = restore_docked_panels(
            &snapshot.docked_panels,
            primary.scale_bps,
            policy,
            &mut diagnostics,
        );
        let splits = restore_splits(
            &snapshot.splits,
            primary.work_area_logical(),
            &mut diagnostics,
        );

        Ok(RestoreResult {
            applied_mode: policy.mode,
            target_topology_fingerprint: topology.fingerprint(),
            docked_panels,
            floating_windows,
            splits,
            diagnostics,
            rebound_count,
            rescaled_count,
            clamped_count,
        })
    }

    pub fn compare_results(before: &RestoreResult, after: &RestoreResult) -> RestoreDiffSummary {
        let mut moved_floating_panels = BTreeSet::new();
        let mut resized_floating_panels = BTreeSet::new();
        let all_floating_keys: BTreeSet<&String> = before
            .floating_windows
            .keys()
            .chain(after.floating_windows.keys())
            .collect();
        for key in all_floating_keys {
            match (
                before.floating_windows.get(key),
                after.floating_windows.get(key),
            ) {
                (Some(a), Some(b)) => {
                    if a.target_monitor_id != b.target_monitor_id
                        || a.physical_rect.x != b.physical_rect.x
                        || a.physical_rect.y != b.physical_rect.y
                    {
                        moved_floating_panels.insert(key.clone());
                    }
                    if a.physical_rect.width != b.physical_rect.width
                        || a.physical_rect.height != b.physical_rect.height
                    {
                        resized_floating_panels.insert(key.clone());
                    }
                }
                _ => {
                    moved_floating_panels.insert(key.clone());
                }
            }
        }

        let mut changed_splits = BTreeSet::new();
        let all_split_keys: BTreeSet<&String> =
            before.splits.keys().chain(after.splits.keys()).collect();
        for key in all_split_keys {
            if before.splits.get(key) != after.splits.get(key) {
                changed_splits.insert(key.clone());
            }
        }

        let mut changed_dock_states = BTreeSet::new();
        let all_dock_keys: BTreeSet<&String> = before
            .docked_panels
            .keys()
            .chain(after.docked_panels.keys())
            .collect();
        for key in all_dock_keys {
            if before.docked_panels.get(key) != after.docked_panels.get(key) {
                changed_dock_states.insert(key.clone());
            }
        }

        RestoreDiffSummary {
            moved_floating_panels,
            resized_floating_panels,
            changed_splits,
            changed_dock_states,
        }
    }
}

fn resolve_target_monitor<'a>(
    win: &FloatingWindowState,
    topology: &'a MonitorTopology,
    primary: &'a MonitorProfile,
    policy: &RestorePolicy,
    override_policy: Option<PanelRestorePolicy>,
) -> Result<(&'a MonitorProfile, bool, Option<RestoreDiagnosticCode>), RestoreError> {
    if policy.mode == RestoreMode::SafePrimaryOnly
        || override_policy == Some(PanelRestorePolicy::SnapToPrimary)
    {
        let rebound = win.saved_monitor_id != primary.id;
        let code = if rebound {
            Some(RestoreDiagnosticCode::MonitorMissingRebound)
        } else {
            None
        };
        return Ok((primary, rebound, code));
    }

    if let Some(exact) = topology.monitors.get(&win.saved_monitor_id) {
        return Ok((exact, false, None));
    }

    if policy.mode == RestoreMode::Exact {
        return Err(RestoreError::ExactMonitorUnavailable(
            win.saved_monitor_id.clone(),
        ));
    }

    if policy.allow_edid_rebind
        && !win.saved_edid_fingerprint.trim().is_empty()
        && let Some(by_edid) = topology
            .monitors
            .values()
            .find(|m| m.edid_fingerprint == win.saved_edid_fingerprint)
    {
        return Ok((
            by_edid,
            true,
            Some(RestoreDiagnosticCode::MonitorReboundByEdid),
        ));
    }

    Ok((
        primary,
        true,
        Some(RestoreDiagnosticCode::MonitorMissingRebound),
    ))
}

fn clamp_to_work_area(
    rect: PhysicalRect,
    work_area: PhysicalRect,
    scale_bps: u32,
    policy: &RestorePolicy,
) -> (PhysicalRect, bool, bool) {
    let margin_px = scale_u32(policy.titlebar_guard.edge_margin_logical, scale_bps, 10_000) as i64;
    let max_w = work_area.width.max(1);
    let max_h = work_area.height.max(1);
    let mut width = rect.width.min(max_w);
    let mut height = rect.height.min(max_h);
    let mut clamped = width != rect.width || height != rect.height;

    let min_vis_w = scale_u32(
        policy.titlebar_guard.min_visible_width_logical,
        scale_bps,
        10_000,
    )
    .min(width);
    let min_vis_h = scale_u32(
        policy.titlebar_guard.min_visible_height_logical,
        scale_bps,
        10_000,
    )
    .min(height);

    let mut x = i64::from(rect.x);
    let mut y = i64::from(rect.y);
    let wa_left = i64::from(work_area.x);
    let wa_top = i64::from(work_area.y);
    let wa_right = work_area.right();
    let wa_bottom = work_area.bottom();
    let mut titlebar_recovered = false;

    if policy.enforce_min_titlebar_visibility {
        let min_x = wa_left - i64::from(width) + i64::from(min_vis_w);
        let max_x = wa_right - i64::from(min_vis_w);
        let min_y = wa_top;
        let max_y = wa_bottom - i64::from(min_vis_h);
        if x < min_x || x > max_x || y < min_y || y > max_y {
            titlebar_recovered = true;
            clamped = true;
        }
        x = x.clamp(min_x, max_x.max(min_x));
        y = y.clamp(min_y, max_y.max(min_y));
    }

    let safe_left = (wa_left + margin_px).min(wa_right - i64::from(width));
    let safe_right = (wa_right - margin_px - i64::from(width)).max(wa_left);
    let safe_top = (wa_top + margin_px).min(wa_bottom - i64::from(height));
    let safe_bottom = (wa_bottom - margin_px - i64::from(height)).max(wa_top);

    let bounded_x = x.clamp(wa_left.max(safe_left.min(x)), wa_right - i64::from(width));
    let bounded_y = y.clamp(wa_top.max(safe_top.min(y)), wa_bottom - i64::from(height));

    let final_x = if safe_left <= safe_right {
        x.clamp(wa_left, wa_right - i64::from(width))
    } else {
        bounded_x
    };
    let final_y = if safe_top <= safe_bottom {
        y.clamp(wa_top, wa_bottom - i64::from(height))
    } else {
        bounded_y
    };

    if final_x != i64::from(rect.x) || final_y != i64::from(rect.y) {
        clamped = true;
    }

    width = width.min(max_w);
    height = height.min(max_h);

    (
        PhysicalRect {
            x: clamp_i64_to_i32(final_x),
            y: clamp_i64_to_i32(final_y),
            width,
            height,
        },
        clamped,
        titlebar_recovered,
    )
}

fn restore_docked_panels(
    source: &BTreeMap<String, DockedPanelState>,
    primary_scale_bps: u32,
    policy: &RestorePolicy,
    diagnostics: &mut Vec<RestoreDiagnostic>,
) -> BTreeMap<String, RestoredDockedPanel> {
    let mut result = BTreeMap::new();
    let mut groups: BTreeMap<String, Vec<(u32, String)>> = BTreeMap::new();

    for (panel_id, panel) in source {
        groups
            .entry(panel.tab_group_id.clone())
            .or_default()
            .push((panel.tab_order, panel_id.clone()));
    }

    let mut normalized_orders = BTreeMap::new();
    for (group_id, mut entries) in groups {
        entries.sort();
        let mut seen = BTreeSet::new();
        let mut has_dup = false;
        for (order, _) in &entries {
            if !seen.insert(*order) {
                has_dup = true;
            }
        }
        if has_dup {
            diagnostics.push(RestoreDiagnostic {
                code: RestoreDiagnosticCode::DuplicateTabOrderNormalized,
                target_id: group_id.clone(),
                message: format!("标签组 {} 存在重复顺序号，已按字典序重排", group_id),
            });
        }
        for (idx, (_, panel_id)) in entries.into_iter().enumerate() {
            normalized_orders.insert(panel_id, idx as u32);
        }
    }

    for (panel_id, panel) in source {
        let mut log_w = panel
            .preferred_logical_size
            .0
            .max(panel.min_logical_size.0.max(1));
        let mut log_h = panel
            .preferred_logical_size
            .1
            .max(panel.min_logical_size.1.max(1));
        if let Some((max_w, max_h)) = panel.max_logical_size {
            log_w = log_w.min(max_w.max(1));
            log_h = log_h.min(max_h.max(1));
        }

        let mut collapsed = panel.collapsed;
        let mut visible = panel.visible;
        let override_policy = policy.panel_overrides.get(panel_id).copied();

        if policy.mode == RestoreMode::SingleMonitorCompact
            && policy.compact_collapse_zones.contains(&panel.zone)
            && !collapsed
        {
            collapsed = true;
            diagnostics.push(RestoreDiagnostic {
                code: RestoreDiagnosticCode::CollapsedOnCompact,
                target_id: panel_id.clone(),
                message: format!("单屏紧凑模式下已折叠停靠面板 {}", panel_id),
            });
        }

        if override_policy == Some(PanelRestorePolicy::CollapseToDrawer) {
            collapsed = true;
        } else if override_policy == Some(PanelRestorePolicy::ForceVisible) {
            collapsed = false;
            visible = true;
            diagnostics.push(RestoreDiagnostic {
                code: RestoreDiagnosticCode::ForcedVisibleByPolicy,
                target_id: panel_id.clone(),
                message: format!("已按策略强制展开停靠面板 {}", panel_id),
            });
        }

        let tab_order = normalized_orders
            .get(panel_id)
            .copied()
            .unwrap_or(panel.tab_order);
        let physical_size = (
            scale_u32(log_w, primary_scale_bps, 10_000),
            scale_u32(log_h, primary_scale_bps, 10_000),
        );

        result.insert(
            panel_id.clone(),
            RestoredDockedPanel {
                panel_id: panel_id.clone(),
                zone: panel.zone,
                tab_group_id: panel.tab_group_id.clone(),
                tab_order,
                logical_size: (log_w, log_h),
                physical_size,
                collapsed,
                visible,
            },
        );
    }

    result
}

fn restore_splits(
    source: &BTreeMap<String, SplitRatioSpec>,
    primary_work_area_logical: LogicalRect,
    diagnostics: &mut Vec<RestoreDiagnostic>,
) -> BTreeMap<String, RestoredSplitRatio> {
    let mut result = BTreeMap::new();
    for (split_id, split) in source {
        let total = match split.axis {
            SplitAxis::Horizontal => primary_work_area_logical.width.max(1),
            SplitAxis::Vertical => primary_work_area_logical.height.max(1),
        };
        let min_first_bps = scale_u32(split.first_min_logical, 10_000, total).min(10_000);
        let min_second_bps = scale_u32(split.second_min_logical, 10_000, total).min(10_000);
        let max_first_bps = 10_000u32.saturating_sub(min_second_bps);
        let (final_ratio, clamped) = if min_first_bps > max_first_bps {
            (5_000, split.ratio_bps != 5_000)
        } else {
            let r = split.ratio_bps.clamp(min_first_bps, max_first_bps);
            (r, r != split.ratio_bps)
        };
        if clamped {
            diagnostics.push(RestoreDiagnostic {
                code: RestoreDiagnosticCode::SplitRatioClamped,
                target_id: split_id.clone(),
                message: format!(
                    "分割条 {} 比例已由 {} bps 收敛为 {} bps",
                    split_id, split.ratio_bps, final_ratio
                ),
            });
        }
        result.insert(
            split_id.clone(),
            RestoredSplitRatio {
                split_id: split_id.clone(),
                axis: split.axis,
                ratio_bps: final_ratio,
                clamped,
            },
        );
    }
    result
}

fn scale_u32(value: u32, num: u32, den: u32) -> u32 {
    if den == 0 {
        return value;
    }
    let prod = u64::from(value).saturating_mul(u64::from(num));
    let rounded = prod.saturating_add(u64::from(den) / 2) / u64::from(den);
    rounded.min(u64::from(u32::MAX)) as u32
}

fn div_round_i64(num: i64, den: i64) -> i64 {
    if den == 0 {
        return num;
    }
    if num >= 0 {
        (num.saturating_add(den / 2)) / den
    } else {
        (num.saturating_sub(den / 2)) / den
    }
}

fn clamp_i64_to_i32(value: i64) -> i32 {
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

#[cfg(test)]
mod tests;
