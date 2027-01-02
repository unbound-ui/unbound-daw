use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

const MIN_SCALE_FACTOR: f64 = 0.5;
const MAX_SCALE_FACTOR: f64 = 4.0;
const MIN_SPLIT_RATIO: f64 = 0.05;
const MAX_SPLIT_RATIO: f64 = 0.95;
const DEFAULT_DIVIDER_THICKNESS: f64 = 4.0;
const DEFAULT_TITLE_BAR_VISIBLE_WIDTH: f64 = 120.0;
const DEFAULT_TITLE_BAR_VISIBLE_HEIGHT: f64 = 32.0;
const DEFAULT_WINDOW_MIN_WIDTH: f64 = 240.0;
const DEFAULT_WINDOW_MIN_HEIGHT: f64 = 160.0;
const DEFAULT_CASCADE_STEP: f64 = 28.0;
const MAX_SCREENSET_SLOT: u8 = 19;
const MAX_EVACUATION_HISTORY: usize = 256;
const MAX_TRANSITION_HISTORY: usize = 128;
const MAX_UNDO_DEPTH: usize = 32;
const CURRENT_SCHEMA_VERSION: u32 = 1;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DockingProfileError {
    InvalidGeometry(String),
    InvalidScale(String),
    InvalidRatio(String),
    MonitorNotFound(MonitorId),
    MonitorAlreadyExists(MonitorId),
    CannotDisconnectLastMonitor(MonitorId),
    PrimaryMonitorMissing,
    NodeNotFound(NodeId),
    NodeAlreadyExists(NodeId),
    NotALeafNode(NodeId),
    NotASplitNode(NodeId),
    PanelNotFound(PanelId),
    PanelAlreadyAssigned(PanelId),
    WindowNotFound(WindowId),
    WindowAlreadyExists(WindowId),
    InvalidTabIndex {
        node_id: NodeId,
        index: usize,
        len: usize,
    },
    EmptyTabList(NodeId),
    TreeIntegrityViolation(String),
    ConstraintViolation(String),
    ScreensetSlotOutOfRange(u8),
    ScreensetNotFound(ScreensetSlot),
    ScreensetLocked(ScreensetSlot),
    HotkeyConflict {
        slot: ScreensetSlot,
        binding: String,
    },
    EmptyUndoStack,
    EmptyRedoStack,
    SnapshotMismatch(String),
}

impl fmt::Display for DockingProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGeometry(msg) => write!(f, "几何尺寸无效: {msg}"),
            Self::InvalidScale(msg) => write!(f, "显示器缩放比例无效: {msg}"),
            Self::InvalidRatio(msg) => write!(f, "分割比例无效: {msg}"),
            Self::MonitorNotFound(id) => write!(f, "未找到显示器: {}", id.0),
            Self::MonitorAlreadyExists(id) => write!(f, "显示器已存在: {}", id.0),
            Self::CannotDisconnectLastMonitor(id) => {
                write!(f, "无法断开唯一已连接的显示器: {}", id.0)
            }
            Self::PrimaryMonitorMissing => write!(f, "当前拓扑缺少主显示器"),
            Self::NodeNotFound(id) => write!(f, "未找到停靠节点: {}", id.0),
            Self::NodeAlreadyExists(id) => write!(f, "停靠节点已存在: {}", id.0),
            Self::NotALeafNode(id) => write!(f, "节点并非叶子面板节点: {}", id.0),
            Self::NotASplitNode(id) => write!(f, "节点并非分割容器节点: {}", id.0),
            Self::PanelNotFound(id) => write!(f, "未找到面板: {}", id.0),
            Self::PanelAlreadyAssigned(id) => write!(f, "面板已分配到其他节点: {}", id.0),
            Self::WindowNotFound(id) => write!(f, "未找到窗口: {}", id.0),
            Self::WindowAlreadyExists(id) => write!(f, "窗口已存在: {}", id.0),
            Self::InvalidTabIndex {
                node_id,
                index,
                len,
            } => {
                write!(
                    f,
                    "节点 {} 的标签页索引越界: {} (总数 {})",
                    node_id.0, index, len
                )
            }
            Self::EmptyTabList(id) => write!(f, "叶子节点 {} 不允许没有标签页", id.0),
            Self::TreeIntegrityViolation(msg) => write!(f, "停靠树完整性校验失败: {msg}"),
            Self::ConstraintViolation(msg) => write!(f, "尺寸约束冲突: {msg}"),
            Self::ScreensetSlotOutOfRange(slot) => {
                write!(
                    f,
                    "屏幕集槽位超出范围: {slot} (有效范围 0..={MAX_SCREENSET_SLOT})"
                )
            }
            Self::ScreensetNotFound(slot) => write!(f, "未找到屏幕集槽位: {}", slot.0),
            Self::ScreensetLocked(slot) => {
                write!(f, "屏幕集槽位 {} 已锁定，禁止覆盖或删除", slot.0)
            }
            Self::HotkeyConflict { slot, binding } => {
                write!(f, "热键 {binding} 与槽位 {} 存在冲突", slot.0)
            }
            Self::EmptyUndoStack => write!(f, "屏幕集撤销历史为空"),
            Self::EmptyRedoStack => write!(f, "屏幕集重做历史为空"),
            Self::SnapshotMismatch(msg) => write!(f, "快照匹配失败: {msg}"),
        }
    }
}

impl std::error::Error for DockingProfileError {}

pub type ProfileResult<T> = Result<T, DockingProfileError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MonitorId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PanelId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WindowId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScreensetSlot(pub u8);

impl ScreensetSlot {
    pub fn new(slot: u8) -> ProfileResult<Self> {
        if slot > MAX_SCREENSET_SLOT {
            return Err(DockingProfileError::ScreensetSlotOutOfRange(slot));
        }
        Ok(Self(slot))
    }

    pub fn index(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalPoint {
    pub x: f64,
    pub y: f64,
}

impl LogicalPoint {
    pub fn new(x: f64, y: f64) -> ProfileResult<Self> {
        if !x.is_finite() || !y.is_finite() {
            return Err(DockingProfileError::InvalidGeometry(
                "逻辑坐标必须为有限数值".to_string(),
            ));
        }
        Ok(Self { x, y })
    }

    pub fn distance_to(self, other: Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        (dx * dx + dy * dy).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalSize {
    pub width: f64,
    pub height: f64,
}

impl LogicalSize {
    pub fn new(width: f64, height: f64) -> ProfileResult<Self> {
        if !width.is_finite() || !height.is_finite() {
            return Err(DockingProfileError::InvalidGeometry(
                "逻辑尺寸必须为有限数值".to_string(),
            ));
        }
        if width < 0.0 || height < 0.0 {
            return Err(DockingProfileError::InvalidGeometry(
                "逻辑尺寸不能为负数".to_string(),
            ));
        }
        Ok(Self { width, height })
    }

    pub fn area(self) -> f64 {
        self.width * self.height
    }

    pub fn clamp_min(self, min_size: Self) -> Self {
        Self {
            width: self.width.max(min_size.width),
            height: self.height.max(min_size.height),
        }
    }

    pub fn clamp_range(self, min_size: Self, max_size: Option<Self>) -> Self {
        let mut w = self.width.max(min_size.width);
        let mut h = self.height.max(min_size.height);
        if let Some(max_s) = max_size {
            if max_s.width >= min_size.width {
                w = w.min(max_s.width);
            }
            if max_s.height >= min_size.height {
                h = h.min(max_s.height);
            }
        }
        Self {
            width: w,
            height: h,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl LogicalRect {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> ProfileResult<Self> {
        if !x.is_finite() || !y.is_finite() || !width.is_finite() || !height.is_finite() {
            return Err(DockingProfileError::InvalidGeometry(
                "逻辑矩形字段必须为有限数值".to_string(),
            ));
        }
        if width < 0.0 || height < 0.0 {
            return Err(DockingProfileError::InvalidGeometry(
                "逻辑矩形宽高不能为负数".to_string(),
            ));
        }
        Ok(Self {
            x,
            y,
            width,
            height,
        })
    }

    pub fn right(self) -> f64 {
        self.x + self.width
    }

    pub fn bottom(self) -> f64 {
        self.y + self.height
    }

    pub fn origin(self) -> LogicalPoint {
        LogicalPoint {
            x: self.x,
            y: self.y,
        }
    }

    pub fn center(self) -> LogicalPoint {
        LogicalPoint {
            x: self.x + self.width * 0.5,
            y: self.y + self.height * 0.5,
        }
    }

    pub fn size(self) -> LogicalSize {
        LogicalSize {
            width: self.width,
            height: self.height,
        }
    }

    pub fn area(self) -> f64 {
        self.width * self.height
    }

    pub fn contains_point(self, pt: LogicalPoint) -> bool {
        pt.x >= self.x && pt.x <= self.right() && pt.y >= self.y && pt.y <= self.bottom()
    }

    pub fn contains_rect(self, inner: Self) -> bool {
        inner.x >= self.x
            && inner.y >= self.y
            && inner.right() <= self.right()
            && inner.bottom() <= self.bottom()
    }

    pub fn intersection(self, other: Self) -> Option<Self> {
        let left = self.x.max(other.x);
        let top = self.y.max(other.y);
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        if right > left && bottom > top {
            Some(Self {
                x: left,
                y: top,
                width: right - left,
                height: bottom - top,
            })
        } else {
            None
        }
    }

    pub fn intersection_area(self, other: Self) -> f64 {
        match self.intersection(other) {
            Some(r) => r.area(),
            None => 0.0,
        }
    }

    pub fn rounded_to_int(self) -> Self {
        Self {
            x: self.x.round(),
            y: self.y.round(),
            width: self.width.round().max(0.0),
            height: self.height.round().max(0.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl PhysicalRect {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> ProfileResult<Self> {
        if width == 0 || height == 0 {
            return Err(DockingProfileError::InvalidGeometry(
                "物理矩形宽高必须大于零".to_string(),
            ));
        }
        Ok(Self {
            x,
            y,
            width,
            height,
        })
    }

    pub fn right(self) -> i64 {
        i64::from(self.x) + i64::from(self.width)
    }

    pub fn bottom(self) -> i64 {
        i64::from(self.y) + i64::from(self.height)
    }

    pub fn contains_rect(self, inner: Self) -> bool {
        i64::from(inner.x) >= i64::from(self.x)
            && i64::from(inner.y) >= i64::from(self.y)
            && inner.right() <= self.right()
            && inner.bottom() <= self.bottom()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorScale {
    pub dpi_x: f64,
    pub dpi_y: f64,
    pub scale_factor: f64,
}

impl MonitorScale {
    pub fn new(scale_factor: f64) -> ProfileResult<Self> {
        Self::from_dpi(scale_factor * 96.0, scale_factor * 96.0)
    }

    pub fn from_dpi(dpi_x: f64, dpi_y: f64) -> ProfileResult<Self> {
        if !dpi_x.is_finite() || !dpi_y.is_finite() || dpi_x <= 0.0 || dpi_y <= 0.0 {
            return Err(DockingProfileError::InvalidScale(
                "DPI 值必须为大于零的有限数值".to_string(),
            ));
        }
        let scale_factor = (dpi_x + dpi_y) * 0.5 / 96.0;
        if !(MIN_SCALE_FACTOR..=MAX_SCALE_FACTOR).contains(&scale_factor) {
            return Err(DockingProfileError::InvalidScale(format!(
                "缩放倍率 {scale_factor:.2} 超出允许范围 [{MIN_SCALE_FACTOR}, {MAX_SCALE_FACTOR}]"
            )));
        }
        Ok(Self {
            dpi_x,
            dpi_y,
            scale_factor,
        })
    }

    pub fn standard() -> Self {
        Self {
            dpi_x: 96.0,
            dpi_y: 96.0,
            scale_factor: 1.0,
        }
    }

    pub fn scale_x(self) -> f64 {
        self.dpi_x / 96.0
    }

    pub fn scale_y(self) -> f64 {
        self.dpi_y / 96.0
    }

    pub fn logical_to_physical(self, rect: LogicalRect, origin: PhysicalRect) -> PhysicalRect {
        let sx = self.scale_x();
        let sy = self.scale_y();
        let rel_x = (rect.x * sx).round() as i32;
        let rel_y = (rect.y * sy).round() as i32;
        let pw = (rect.width * sx).round().max(1.0) as u32;
        let ph = (rect.height * sy).round().max(1.0) as u32;
        PhysicalRect {
            x: origin.x.saturating_add(rel_x),
            y: origin.y.saturating_add(rel_y),
            width: pw,
            height: ph,
        }
    }

    pub fn physical_to_logical(self, rect: PhysicalRect, origin: PhysicalRect) -> LogicalRect {
        let sx = self.scale_x();
        let sy = self.scale_y();
        let rel_x = f64::from(rect.x.saturating_sub(origin.x));
        let rel_y = f64::from(rect.y.saturating_sub(origin.y));
        LogicalRect {
            x: rel_x / sx,
            y: rel_y / sy,
            width: f64::from(rect.width) / sx,
            height: f64::from(rect.height) / sy,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorOrientation {
    Landscape,
    Portrait,
    LandscapeFlipped,
    PortraitFlipped,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorProfile {
    pub id: MonitorId,
    pub name: String,
    pub is_primary: bool,
    pub connected: bool,
    pub physical_bounds: PhysicalRect,
    pub work_area: PhysicalRect,
    pub scale: MonitorScale,
    pub refresh_hz: u32,
    pub orientation: MonitorOrientation,
    pub color_depth_bits: u8,
}

impl MonitorProfile {
    pub fn logical_bounds(&self) -> LogicalRect {
        LogicalRect {
            x: 0.0,
            y: 0.0,
            width: f64::from(self.physical_bounds.width) / self.scale.scale_x(),
            height: f64::from(self.physical_bounds.height) / self.scale.scale_y(),
        }
    }

    pub fn logical_work_area(&self) -> LogicalRect {
        self.scale
            .physical_to_logical(self.work_area, self.physical_bounds)
    }

    pub fn validate(&self) -> ProfileResult<()> {
        if self.name.trim().is_empty() {
            return Err(DockingProfileError::InvalidGeometry(
                "显示器名称不能为空".to_string(),
            ));
        }
        if self.physical_bounds.width == 0 || self.physical_bounds.height == 0 {
            return Err(DockingProfileError::InvalidGeometry(
                "显示器物理尺寸必须大于零".to_string(),
            ));
        }
        if !self.physical_bounds.contains_rect(self.work_area) {
            return Err(DockingProfileError::InvalidGeometry(
                "显示器工作区矩形必须完全位于物理边界内".to_string(),
            ));
        }
        if self.refresh_hz == 0 {
            return Err(DockingProfileError::InvalidGeometry(
                "显示器刷新率必须大于零".to_string(),
            ));
        }
        let _ = MonitorScale::from_dpi(self.scale.dpi_x, self.scale.dpi_y)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClampPolicy {
    pub min_visible_title_bar_width: f64,
    pub min_visible_title_bar_height: f64,
    pub enforce_full_containment: bool,
    pub allow_shrink_to_work_area: bool,
    pub snap_threshold: f64,
}

impl ClampPolicy {
    pub fn strict_desktop() -> Self {
        Self {
            min_visible_title_bar_width: DEFAULT_TITLE_BAR_VISIBLE_WIDTH,
            min_visible_title_bar_height: DEFAULT_TITLE_BAR_VISIBLE_HEIGHT,
            enforce_full_containment: true,
            allow_shrink_to_work_area: true,
            snap_threshold: 12.0,
        }
    }

    pub fn loose_multi_monitor() -> Self {
        Self {
            min_visible_title_bar_width: DEFAULT_TITLE_BAR_VISIBLE_WIDTH,
            min_visible_title_bar_height: DEFAULT_TITLE_BAR_VISIBLE_HEIGHT,
            enforce_full_containment: false,
            allow_shrink_to_work_area: false,
            snap_threshold: 10.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapEdge {
    None,
    LeftHalf,
    RightHalf,
    TopHalf,
    BottomHalf,
    Maximize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorTopology {
    monitors: BTreeMap<MonitorId, MonitorProfile>,
    primary_id: Option<MonitorId>,
}

impl MonitorTopology {
    pub fn new() -> Self {
        Self {
            monitors: BTreeMap::new(),
            primary_id: None,
        }
    }

    pub fn add_monitor(&mut self, profile: MonitorProfile) -> ProfileResult<()> {
        profile.validate()?;
        if self.monitors.contains_key(&profile.id) {
            return Err(DockingProfileError::MonitorAlreadyExists(profile.id));
        }
        if profile.is_primary {
            if let Some(prev_primary) = self.primary_id
                && let Some(prev) = self.monitors.get_mut(&prev_primary)
            {
                prev.is_primary = false;
            }
            self.primary_id = Some(profile.id);
        } else if self.primary_id.is_none() && profile.connected {
            let mut updated = profile;
            updated.is_primary = true;
            let id = updated.id;
            self.monitors.insert(id, updated);
            self.primary_id = Some(id);
            return Ok(());
        }
        self.monitors.insert(profile.id, profile);
        Ok(())
    }

    pub fn get(&self, id: MonitorId) -> Option<&MonitorProfile> {
        self.monitors.get(&id)
    }

    pub fn get_mut(&mut self, id: MonitorId) -> Option<&mut MonitorProfile> {
        self.monitors.get_mut(&id)
    }

    pub fn monitors(&self) -> &BTreeMap<MonitorId, MonitorProfile> {
        &self.monitors
    }

    pub fn connected_monitors(&self) -> Vec<&MonitorProfile> {
        self.monitors.values().filter(|m| m.connected).collect()
    }

    pub fn connected_count(&self) -> usize {
        self.monitors.values().filter(|m| m.connected).count()
    }

    pub fn primary_id(&self) -> ProfileResult<MonitorId> {
        match self.primary_id {
            Some(id) => {
                if self.monitors.get(&id).is_some_and(|m| m.connected) {
                    Ok(id)
                } else {
                    Err(DockingProfileError::PrimaryMonitorMissing)
                }
            }
            None => Err(DockingProfileError::PrimaryMonitorMissing),
        }
    }

    pub fn primary_monitor(&self) -> ProfileResult<&MonitorProfile> {
        let id = self.primary_id()?;
        match self.monitors.get(&id) {
            Some(m) => Ok(m),
            None => Err(DockingProfileError::PrimaryMonitorMissing),
        }
    }

    pub fn set_primary(&mut self, id: MonitorId) -> ProfileResult<()> {
        let is_conn = match self.monitors.get(&id) {
            Some(m) => m.connected,
            None => return Err(DockingProfileError::MonitorNotFound(id)),
        };
        if !is_conn {
            return Err(DockingProfileError::InvalidGeometry(
                "不能将已断开的显示器设为主显示器".to_string(),
            ));
        }
        for monitor in self.monitors.values_mut() {
            monitor.is_primary = monitor.id == id;
        }
        self.primary_id = Some(id);
        Ok(())
    }

    pub fn mark_disconnected(&mut self, id: MonitorId) -> ProfileResult<Option<MonitorId>> {
        if !self.monitors.contains_key(&id) {
            return Err(DockingProfileError::MonitorNotFound(id));
        }
        let currently_connected = self.connected_count();
        if currently_connected <= 1 {
            return Err(DockingProfileError::CannotDisconnectLastMonitor(id));
        }
        if let Some(target) = self.monitors.get_mut(&id) {
            target.connected = false;
            target.is_primary = false;
        }
        if self.primary_id == Some(id) {
            let fallback = self.monitors.values().find(|m| m.connected).map(|m| m.id);
            if let Some(new_primary) = fallback {
                self.set_primary(new_primary)?;
                return Ok(Some(new_primary));
            }
            self.primary_id = None;
        }
        Ok(None)
    }

    pub fn mark_connected(&mut self, id: MonitorId) -> ProfileResult<()> {
        let exists = self.monitors.get_mut(&id);
        match exists {
            Some(monitor) => {
                monitor.connected = true;
                if self.primary_id.is_none() {
                    monitor.is_primary = true;
                    self.primary_id = Some(id);
                }
                Ok(())
            }
            None => Err(DockingProfileError::MonitorNotFound(id)),
        }
    }

    pub fn update_work_area(
        &mut self,
        id: MonitorId,
        new_work_area: PhysicalRect,
    ) -> ProfileResult<()> {
        let monitor = match self.monitors.get_mut(&id) {
            Some(m) => m,
            None => return Err(DockingProfileError::MonitorNotFound(id)),
        };
        if !monitor.physical_bounds.contains_rect(new_work_area) {
            return Err(DockingProfileError::InvalidGeometry(
                "新的工作区超出显示器物理边界".to_string(),
            ));
        }
        monitor.work_area = new_work_area;
        Ok(())
    }

    pub fn update_scale(&mut self, id: MonitorId, new_scale: MonitorScale) -> ProfileResult<()> {
        let _ = MonitorScale::from_dpi(new_scale.dpi_x, new_scale.dpi_y)?;
        let monitor = match self.monitors.get_mut(&id) {
            Some(m) => m,
            None => return Err(DockingProfileError::MonitorNotFound(id)),
        };
        monitor.scale = new_scale;
        Ok(())
    }

    pub fn topology_signature(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for (id, m) in &self.monitors {
            if !m.connected {
                continue;
            }
            hash = fnv_feed_u64(hash, id.0);
            hash = fnv_feed_u64(hash, u64::from(m.is_primary));
            hash = fnv_feed_i32(hash, m.physical_bounds.x);
            hash = fnv_feed_i32(hash, m.physical_bounds.y);
            hash = fnv_feed_u32(hash, m.physical_bounds.width);
            hash = fnv_feed_u32(hash, m.physical_bounds.height);
            hash = fnv_feed_u32(hash, (m.scale.scale_factor * 1000.0).round() as u32);
        }
        hash
    }

    pub fn find_best_monitor_for_logical_rect(
        &self,
        rect: LogicalRect,
        source_id: MonitorId,
    ) -> ProfileResult<MonitorId> {
        if let Some(m) = self.monitors.get(&source_id)
            && m.connected
            && m.logical_work_area().intersection_area(rect) > 0.0
        {
            return Ok(source_id);
        }
        let mut best_id: Option<MonitorId> = None;
        let mut best_area = 0.0_f64;
        for m in self.monitors.values().filter(|m| m.connected) {
            let area = m.logical_work_area().intersection_area(rect);
            if area > best_area {
                best_area = area;
                best_id = Some(m.id);
            }
        }
        if let Some(id) = best_id {
            return Ok(id);
        }
        let center = rect.center();
        let mut nearest_id: Option<MonitorId> = None;
        let mut nearest_dist = f64::MAX;
        for m in self.monitors.values().filter(|m| m.connected) {
            let dist = m.logical_work_area().center().distance_to(center);
            if dist < nearest_dist {
                nearest_dist = dist;
                nearest_id = Some(m.id);
            }
        }
        match nearest_id {
            Some(id) => Ok(id),
            None => self.primary_id(),
        }
    }

    pub fn cross_monitor_remap(
        &self,
        rect: LogicalRect,
        from_id: MonitorId,
        to_id: MonitorId,
        min_size: LogicalSize,
        policy: ClampPolicy,
    ) -> ProfileResult<LogicalRect> {
        let from_m = match self.monitors.get(&from_id) {
            Some(m) => m,
            None => return Err(DockingProfileError::MonitorNotFound(from_id)),
        };
        let to_m = match self.monitors.get(&to_id) {
            Some(m) => m,
            None => return Err(DockingProfileError::MonitorNotFound(to_id)),
        };
        let from_work = from_m.logical_work_area();
        let to_work = to_m.logical_work_area();
        let rel_x = if from_work.width > 0.0 {
            ((rect.x - from_work.x) / from_work.width).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let rel_y = if from_work.height > 0.0 {
            ((rect.y - from_work.y) / from_work.height).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mapped = LogicalRect {
            x: to_work.x + rel_x * to_work.width,
            y: to_work.y + rel_y * to_work.height,
            width: rect.width,
            height: rect.height,
        };
        Ok(clamp_rect_to_work_area(mapped, to_work, min_size, policy))
    }
}

impl Default for MonitorTopology {
    fn default() -> Self {
        Self::new()
    }
}

pub fn clamp_rect_to_work_area(
    rect: LogicalRect,
    work_area: LogicalRect,
    min_size: LogicalSize,
    policy: ClampPolicy,
) -> LogicalRect {
    let mut width = rect.width.max(min_size.width);
    let mut height = rect.height.max(min_size.height);
    if policy.allow_shrink_to_work_area {
        if work_area.width > 0.0 && width > work_area.width {
            width = work_area.width.max(min_size.width.min(work_area.width));
        }
        if work_area.height > 0.0 && height > work_area.height {
            height = work_area.height.max(min_size.height.min(work_area.height));
        }
    }
    let mut x = rect.x;
    let mut y = rect.y;
    if policy.enforce_full_containment {
        let max_x = (work_area.right() - width).max(work_area.x);
        let max_y = (work_area.bottom() - height).max(work_area.y);
        x = x.clamp(work_area.x, max_x);
        y = y.clamp(work_area.y, max_y);
    } else {
        let grab_w = policy.min_visible_title_bar_width.min(width).max(1.0);
        let grab_h = policy.min_visible_title_bar_height.min(height).max(1.0);
        let min_x = work_area.x - (width - grab_w);
        let max_x = work_area.right() - grab_w;
        let min_y = work_area.y;
        let max_y = (work_area.bottom() - grab_h).max(work_area.y);
        x = x.clamp(min_x, max_x.max(min_x));
        y = y.clamp(min_y, max_y);
    }
    LogicalRect {
        x,
        y,
        width,
        height,
    }
}

pub fn detect_snap_edge(rect: LogicalRect, work_area: LogicalRect, threshold: f64) -> SnapEdge {
    let t = threshold.max(0.0);
    let near_left = (rect.x - work_area.x).abs() <= t;
    let near_right = (rect.right() - work_area.right()).abs() <= t;
    let near_top = (rect.y - work_area.y).abs() <= t;
    let near_bottom = (rect.bottom() - work_area.bottom()).abs() <= t;
    if near_left && near_right && near_top && near_bottom {
        SnapEdge::Maximize
    } else if near_left && near_top && near_bottom {
        SnapEdge::LeftHalf
    } else if near_right && near_top && near_bottom {
        SnapEdge::RightHalf
    } else if near_top && near_left && near_right {
        SnapEdge::TopHalf
    } else if near_bottom && near_left && near_right {
        SnapEdge::BottomHalf
    } else {
        SnapEdge::None
    }
}

pub fn apply_snap_edge(
    work_area: LogicalRect,
    edge: SnapEdge,
    fallback: LogicalRect,
) -> LogicalRect {
    let half_w = work_area.width * 0.5;
    let half_h = work_area.height * 0.5;
    match edge {
        SnapEdge::None => fallback,
        SnapEdge::LeftHalf => LogicalRect {
            x: work_area.x,
            y: work_area.y,
            width: half_w,
            height: work_area.height,
        },
        SnapEdge::RightHalf => LogicalRect {
            x: work_area.x + half_w,
            y: work_area.y,
            width: half_w,
            height: work_area.height,
        },
        SnapEdge::TopHalf => LogicalRect {
            x: work_area.x,
            y: work_area.y,
            width: work_area.width,
            height: half_h,
        },
        SnapEdge::BottomHalf => LogicalRect {
            x: work_area.x,
            y: work_area.y + half_h,
            width: work_area.width,
            height: half_h,
        },
        SnapEdge::Maximize => work_area,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum PanelKind {
    Arranger,
    Mixer,
    PianoRoll,
    Inspector,
    Browser,
    AudioEditor,
    PluginRack,
    AutomationLanes,
    MeterBridge,
    TransportBar,
    VideoPreview,
    ConsoleLog,
    MarkerList,
    ScoreView,
    Sampler,
    Custom(String),
}

impl PanelKind {
    pub fn label_zh(&self) -> &str {
        match self {
            Self::Arranger => "编曲轨道视图",
            Self::Mixer => "调音台",
            Self::PianoRoll => "钢琴卷帘窗",
            Self::Inspector => "属性检查器",
            Self::Browser => "资源浏览器",
            Self::AudioEditor => "音频编辑器",
            Self::PluginRack => "插件机架",
            Self::AutomationLanes => "自动化包络",
            Self::MeterBridge => "电平表桥",
            Self::TransportBar => "走带控制栏",
            Self::VideoPreview => "视频预览",
            Self::ConsoleLog => "控制台日志",
            Self::MarkerList => "标记列表",
            Self::ScoreView => "乐谱视图",
            Self::Sampler => "采样器",
            Self::Custom(name) => name.as_str(),
        }
    }

    pub fn default_min_size(&self) -> LogicalSize {
        match self {
            Self::Arranger => LogicalSize {
                width: 420.0,
                height: 240.0,
            },
            Self::Mixer => LogicalSize {
                width: 320.0,
                height: 180.0,
            },
            Self::PianoRoll => LogicalSize {
                width: 360.0,
                height: 200.0,
            },
            Self::Inspector => LogicalSize {
                width: 180.0,
                height: 200.0,
            },
            Self::Browser => LogicalSize {
                width: 200.0,
                height: 200.0,
            },
            Self::AudioEditor => LogicalSize {
                width: 320.0,
                height: 180.0,
            },
            Self::PluginRack => LogicalSize {
                width: 220.0,
                height: 160.0,
            },
            Self::AutomationLanes => LogicalSize {
                width: 300.0,
                height: 120.0,
            },
            Self::MeterBridge => LogicalSize {
                width: 120.0,
                height: 160.0,
            },
            Self::TransportBar => LogicalSize {
                width: 360.0,
                height: 48.0,
            },
            Self::VideoPreview => LogicalSize {
                width: 240.0,
                height: 135.0,
            },
            Self::ConsoleLog => LogicalSize {
                width: 260.0,
                height: 100.0,
            },
            Self::MarkerList => LogicalSize {
                width: 180.0,
                height: 140.0,
            },
            Self::ScoreView => LogicalSize {
                width: 340.0,
                height: 220.0,
            },
            Self::Sampler => LogicalSize {
                width: 280.0,
                height: 180.0,
            },
            Self::Custom(_) => LogicalSize {
                width: 160.0,
                height: 120.0,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SizeConstraint {
    pub min_size: LogicalSize,
    pub max_size: Option<LogicalSize>,
    pub aspect_ratio_range: Option<(f64, f64)>,
    pub enforce_integer_logical: bool,
}

impl SizeConstraint {
    pub fn validate(&self) -> ProfileResult<()> {
        let _ = LogicalSize::new(self.min_size.width, self.min_size.height)?;
        if let Some(max_s) = self.max_size {
            let _ = LogicalSize::new(max_s.width, max_s.height)?;
            if max_s.width < self.min_size.width || max_s.height < self.min_size.height {
                return Err(DockingProfileError::ConstraintViolation(
                    "最大尺寸不能小于最小尺寸".to_string(),
                ));
            }
        }
        if let Some((min_ar, max_ar)) = self.aspect_ratio_range {
            if !min_ar.is_finite() || !max_ar.is_finite() || min_ar <= 0.0 || max_ar < min_ar {
                return Err(DockingProfileError::ConstraintViolation(
                    "宽高比约束区间无效".to_string(),
                ));
            }
        }
        Ok(())
    }

    pub fn apply(&self, size: LogicalSize) -> LogicalSize {
        let mut clamped = size.clamp_range(self.min_size, self.max_size);
        if let Some((min_ar, max_ar)) = self.aspect_ratio_range
            && clamped.height > 0.0
        {
            let ar = clamped.width / clamped.height;
            if ar < min_ar {
                clamped.width = (clamped.height * min_ar).max(self.min_size.width);
            } else if ar > max_ar {
                clamped.height = (clamped.width / max_ar).max(self.min_size.height);
            }
            clamped = clamped.clamp_range(self.min_size, self.max_size);
        }
        if self.enforce_integer_logical {
            clamped.width = clamped.width.round();
            clamped.height = clamped.height.round();
        }
        clamped
    }

    pub fn default_window() -> Self {
        Self {
            min_size: LogicalSize {
                width: DEFAULT_WINDOW_MIN_WIDTH,
                height: DEFAULT_WINDOW_MIN_HEIGHT,
            },
            max_size: None,
            aspect_ratio_range: None,
            enforce_integer_logical: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PanelDescriptor {
    pub id: PanelId,
    pub kind: PanelKind,
    pub title: String,
    pub constraint: SizeConstraint,
    pub closable: bool,
    pub detachable: bool,
    pub visible: bool,
}

impl PanelDescriptor {
    pub fn new(id: PanelId, kind: PanelKind, title: impl Into<String>) -> Self {
        let min_size = kind.default_min_size();
        Self {
            id,
            kind,
            title: title.into(),
            constraint: SizeConstraint {
                min_size,
                max_size: None,
                aspect_ratio_range: None,
                enforce_integer_logical: true,
            },
            closable: true,
            detachable: true,
            visible: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitAxis {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitDirection {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LeafData {
    pub panel_tabs: Vec<PanelId>,
    pub active_tab_index: usize,
    pub min_size: LogicalSize,
    pub preferred_size: LogicalSize,
    pub collapsible: bool,
    pub collapsed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SplitData {
    pub axis: SplitAxis,
    pub ratio: f64,
    pub first: NodeId,
    pub second: NodeId,
    pub divider_thickness: f64,
    pub locked: bool,
    pub min_first: f64,
    pub min_second: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DockNode {
    Leaf(LeafData),
    Split(SplitData),
}

#[derive(Debug, Clone, PartialEq)]
pub struct DockTree {
    root: NodeId,
    nodes: BTreeMap<NodeId, DockNode>,
    next_node_id: u64,
}

impl DockTree {
    pub fn with_single_leaf(
        root_id: NodeId,
        initial_panels: Vec<PanelId>,
        min_size: LogicalSize,
    ) -> ProfileResult<Self> {
        if initial_panels.is_empty() {
            return Err(DockingProfileError::EmptyTabList(root_id));
        }
        let mut unique = BTreeSet::new();
        for pid in &initial_panels {
            if !unique.insert(*pid) {
                return Err(DockingProfileError::PanelAlreadyAssigned(*pid));
            }
        }
        let leaf = LeafData {
            panel_tabs: initial_panels,
            active_tab_index: 0,
            min_size,
            preferred_size: min_size,
            collapsible: true,
            collapsed: false,
        };
        let mut nodes = BTreeMap::new();
        nodes.insert(root_id, DockNode::Leaf(leaf));
        Ok(Self {
            root: root_id,
            nodes,
            next_node_id: root_id.0.saturating_add(1),
        })
    }

    pub fn root(&self) -> NodeId {
        self.root
    }

    pub fn nodes(&self) -> &BTreeMap<NodeId, DockNode> {
        &self.nodes
    }

    pub fn node(&self, id: NodeId) -> Option<&DockNode> {
        self.nodes.get(&id)
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn leaf_count(&self) -> usize {
        self.nodes
            .values()
            .filter(|n| matches!(n, DockNode::Leaf(_)))
            .count()
    }

    pub fn split_count(&self) -> usize {
        self.nodes
            .values()
            .filter(|n| matches!(n, DockNode::Split(_)))
            .count()
    }

    pub fn allocate_node_id(&mut self) -> NodeId {
        let mut candidate = self.next_node_id;
        while self.nodes.contains_key(&NodeId(candidate)) {
            candidate = candidate.saturating_add(1);
        }
        self.next_node_id = candidate.saturating_add(1);
        NodeId(candidate)
    }

    pub fn find_panel_node(&self, panel_id: PanelId) -> Option<NodeId> {
        for (nid, node) in &self.nodes {
            if let DockNode::Leaf(leaf) = node
                && leaf.panel_tabs.contains(&panel_id)
            {
                return Some(*nid);
            }
        }
        None
    }

    pub fn all_assigned_panels(&self) -> BTreeSet<PanelId> {
        let mut set = BTreeSet::new();
        for node in self.nodes.values() {
            if let DockNode::Leaf(leaf) = node {
                for pid in &leaf.panel_tabs {
                    set.insert(*pid);
                }
            }
        }
        set
    }

    pub fn split_leaf(
        &mut self,
        target_leaf: NodeId,
        direction: SplitDirection,
        ratio: f64,
        new_panels: Vec<PanelId>,
        new_min_size: LogicalSize,
    ) -> ProfileResult<(NodeId, NodeId)> {
        if !ratio.is_finite() || !(MIN_SPLIT_RATIO..=MAX_SPLIT_RATIO).contains(&ratio) {
            return Err(DockingProfileError::InvalidRatio(format!(
                "分割比例 {ratio:.3} 超出允许范围 [{MIN_SPLIT_RATIO}, {MAX_SPLIT_RATIO}]"
            )));
        }
        if new_panels.is_empty() {
            return Err(DockingProfileError::EmptyTabList(target_leaf));
        }
        for pid in &new_panels {
            if self.find_panel_node(*pid).is_some() {
                return Err(DockingProfileError::PanelAlreadyAssigned(*pid));
            }
        }
        let existing_leaf = match self.nodes.get(&target_leaf) {
            Some(DockNode::Leaf(leaf)) => leaf.clone(),
            Some(DockNode::Split(_)) => return Err(DockingProfileError::NotALeafNode(target_leaf)),
            None => return Err(DockingProfileError::NodeNotFound(target_leaf)),
        };

        let existing_copy_id = self.allocate_node_id();
        let new_leaf_id = self.allocate_node_id();
        let new_leaf = LeafData {
            panel_tabs: new_panels,
            active_tab_index: 0,
            min_size: new_min_size,
            preferred_size: new_min_size,
            collapsible: true,
            collapsed: false,
        };
        let (axis, first, second, min_first, min_second) = match direction {
            SplitDirection::Left => (
                SplitAxis::Horizontal,
                new_leaf_id,
                existing_copy_id,
                new_min_size.width,
                existing_leaf.min_size.width,
            ),
            SplitDirection::Right => (
                SplitAxis::Horizontal,
                existing_copy_id,
                new_leaf_id,
                existing_leaf.min_size.width,
                new_min_size.width,
            ),
            SplitDirection::Top => (
                SplitAxis::Vertical,
                new_leaf_id,
                existing_copy_id,
                new_min_size.height,
                existing_leaf.min_size.height,
            ),
            SplitDirection::Bottom => (
                SplitAxis::Vertical,
                existing_copy_id,
                new_leaf_id,
                existing_leaf.min_size.height,
                new_min_size.height,
            ),
        };
        self.nodes
            .insert(existing_copy_id, DockNode::Leaf(existing_leaf));
        self.nodes.insert(new_leaf_id, DockNode::Leaf(new_leaf));
        self.nodes.insert(
            target_leaf,
            DockNode::Split(SplitData {
                axis,
                ratio,
                first,
                second,
                divider_thickness: DEFAULT_DIVIDER_THICKNESS,
                locked: false,
                min_first,
                min_second,
            }),
        );
        Ok((existing_copy_id, new_leaf_id))
    }

    pub fn add_tab_to_leaf(
        &mut self,
        leaf_id: NodeId,
        panel_id: PanelId,
        make_active: bool,
    ) -> ProfileResult<()> {
        if self.find_panel_node(panel_id).is_some() {
            return Err(DockingProfileError::PanelAlreadyAssigned(panel_id));
        }
        let leaf = match self.nodes.get_mut(&leaf_id) {
            Some(DockNode::Leaf(l)) => l,
            Some(DockNode::Split(_)) => return Err(DockingProfileError::NotALeafNode(leaf_id)),
            None => return Err(DockingProfileError::NodeNotFound(leaf_id)),
        };
        leaf.panel_tabs.push(panel_id);
        if make_active {
            leaf.active_tab_index = leaf.panel_tabs.len() - 1;
        }
        Ok(())
    }

    pub fn set_active_tab(&mut self, leaf_id: NodeId, index: usize) -> ProfileResult<()> {
        let leaf = match self.nodes.get_mut(&leaf_id) {
            Some(DockNode::Leaf(l)) => l,
            Some(DockNode::Split(_)) => return Err(DockingProfileError::NotALeafNode(leaf_id)),
            None => return Err(DockingProfileError::NodeNotFound(leaf_id)),
        };
        if index >= leaf.panel_tabs.len() {
            return Err(DockingProfileError::InvalidTabIndex {
                node_id: leaf_id,
                index,
                len: leaf.panel_tabs.len(),
            });
        }
        leaf.active_tab_index = index;
        Ok(())
    }

    pub fn reorder_tab(&mut self, leaf_id: NodeId, from: usize, to: usize) -> ProfileResult<()> {
        let leaf = match self.nodes.get_mut(&leaf_id) {
            Some(DockNode::Leaf(l)) => l,
            Some(DockNode::Split(_)) => return Err(DockingProfileError::NotALeafNode(leaf_id)),
            None => return Err(DockingProfileError::NodeNotFound(leaf_id)),
        };
        let len = leaf.panel_tabs.len();
        if from >= len {
            return Err(DockingProfileError::InvalidTabIndex {
                node_id: leaf_id,
                index: from,
                len,
            });
        }
        if to >= len {
            return Err(DockingProfileError::InvalidTabIndex {
                node_id: leaf_id,
                index: to,
                len,
            });
        }
        let item = leaf.panel_tabs.remove(from);
        leaf.panel_tabs.insert(to, item);
        leaf.active_tab_index = to;
        Ok(())
    }

    pub fn remove_panel(&mut self, panel_id: PanelId) -> ProfileResult<NodeId> {
        let leaf_id = match self.find_panel_node(panel_id) {
            Some(id) => id,
            None => return Err(DockingProfileError::PanelNotFound(panel_id)),
        };
        let becomes_empty = match self.nodes.get_mut(&leaf_id) {
            Some(DockNode::Leaf(leaf)) => {
                if let Some(pos) = leaf.panel_tabs.iter().position(|p| *p == panel_id) {
                    leaf.panel_tabs.remove(pos);
                }
                if leaf.panel_tabs.is_empty() {
                    true
                } else {
                    if leaf.active_tab_index >= leaf.panel_tabs.len() {
                        leaf.active_tab_index = leaf.panel_tabs.len() - 1;
                    }
                    false
                }
            }
            _ => return Err(DockingProfileError::NotALeafNode(leaf_id)),
        };
        if becomes_empty {
            self.collapse_empty_leaf(leaf_id)?;
        }
        Ok(leaf_id)
    }

    pub fn move_panel_to_leaf(
        &mut self,
        panel_id: PanelId,
        target_leaf: NodeId,
        make_active: bool,
    ) -> ProfileResult<()> {
        let source_leaf = match self.find_panel_node(panel_id) {
            Some(id) => id,
            None => return Err(DockingProfileError::PanelNotFound(panel_id)),
        };
        if source_leaf == target_leaf {
            if make_active
                && let Some(DockNode::Leaf(leaf)) = self.nodes.get_mut(&target_leaf)
                && let Some(idx) = leaf.panel_tabs.iter().position(|p| *p == panel_id)
            {
                leaf.active_tab_index = idx;
            }
            return Ok(());
        }
        match self.nodes.get(&target_leaf) {
            Some(DockNode::Leaf(_)) => {}
            Some(DockNode::Split(_)) => return Err(DockingProfileError::NotALeafNode(target_leaf)),
            None => return Err(DockingProfileError::NodeNotFound(target_leaf)),
        }
        let _ = self.remove_panel(panel_id)?;
        self.add_tab_to_leaf(target_leaf, panel_id, make_active)
    }

    fn find_parent(&self, child: NodeId) -> Option<(NodeId, bool)> {
        for (nid, node) in &self.nodes {
            if let DockNode::Split(split) = node {
                if split.first == child {
                    return Some((*nid, true));
                }
                if split.second == child {
                    return Some((*nid, false));
                }
            }
        }
        None
    }

    fn collapse_empty_leaf(&mut self, empty_leaf: NodeId) -> ProfileResult<()> {
        if self.root == empty_leaf {
            return Err(DockingProfileError::EmptyTabList(empty_leaf));
        }
        let (parent_id, is_first) = match self.find_parent(empty_leaf) {
            Some(pair) => pair,
            None => {
                return Err(DockingProfileError::TreeIntegrityViolation(
                    "无法定位空叶子节点的父节点".to_string(),
                ));
            }
        };
        let sibling_id = match self.nodes.get(&parent_id) {
            Some(DockNode::Split(split)) => {
                if is_first {
                    split.second
                } else {
                    split.first
                }
            }
            _ => return Err(DockingProfileError::NotASplitNode(parent_id)),
        };
        let sibling_node = match self.nodes.remove(&sibling_id) {
            Some(n) => n,
            None => return Err(DockingProfileError::NodeNotFound(sibling_id)),
        };
        self.nodes.remove(&empty_leaf);
        self.nodes.insert(parent_id, sibling_node);
        Ok(())
    }

    pub fn resize_split_ratio(
        &mut self,
        split_id: NodeId,
        requested_ratio: f64,
        container_span: f64,
    ) -> ProfileResult<f64> {
        if !requested_ratio.is_finite() {
            return Err(DockingProfileError::InvalidRatio(
                "请求比例必须为有限数值".to_string(),
            ));
        }
        let (axis, first, second, divider, locked) = match self.nodes.get(&split_id) {
            Some(DockNode::Split(s)) => (s.axis, s.first, s.second, s.divider_thickness, s.locked),
            Some(DockNode::Leaf(_)) => return Err(DockingProfileError::NotASplitNode(split_id)),
            None => return Err(DockingProfileError::NodeNotFound(split_id)),
        };
        if locked {
            return Err(DockingProfileError::ConstraintViolation(
                "该分割节点已锁定，不能调整比例".to_string(),
            ));
        }
        let first_min = self.compute_subtree_min_size(first)?;
        let second_min = self.compute_subtree_min_size(second)?;
        let (min_a, min_b) = match axis {
            SplitAxis::Horizontal => (first_min.width, second_min.width),
            SplitAxis::Vertical => (first_min.height, second_min.height),
        };
        let usable = (container_span - divider).max(1.0);
        let lower = (min_a / usable).clamp(MIN_SPLIT_RATIO, MAX_SPLIT_RATIO);
        let upper = (1.0 - min_b / usable).clamp(MIN_SPLIT_RATIO, MAX_SPLIT_RATIO);
        let clamped = if lower <= upper {
            requested_ratio.clamp(lower, upper)
        } else {
            (lower + upper) * 0.5
        };
        if let Some(DockNode::Split(s)) = self.nodes.get_mut(&split_id) {
            s.ratio = clamped;
            s.min_first = min_a;
            s.min_second = min_b;
        }
        Ok(clamped)
    }

    pub fn set_split_locked(&mut self, split_id: NodeId, locked: bool) -> ProfileResult<()> {
        match self.nodes.get_mut(&split_id) {
            Some(DockNode::Split(s)) => {
                s.locked = locked;
                Ok(())
            }
            Some(DockNode::Leaf(_)) => Err(DockingProfileError::NotASplitNode(split_id)),
            None => Err(DockingProfileError::NodeNotFound(split_id)),
        }
    }

    pub fn toggle_collapse_leaf(&mut self, leaf_id: NodeId) -> ProfileResult<bool> {
        let leaf = match self.nodes.get_mut(&leaf_id) {
            Some(DockNode::Leaf(l)) => l,
            Some(DockNode::Split(_)) => return Err(DockingProfileError::NotALeafNode(leaf_id)),
            None => return Err(DockingProfileError::NodeNotFound(leaf_id)),
        };
        if !leaf.collapsible {
            return Err(DockingProfileError::ConstraintViolation(
                "当前面板节点禁止折叠".to_string(),
            ));
        }
        leaf.collapsed = !leaf.collapsed;
        Ok(leaf.collapsed)
    }

    pub fn compute_subtree_min_size(&self, node_id: NodeId) -> ProfileResult<LogicalSize> {
        let mut visiting = BTreeSet::new();
        self.compute_subtree_min_size_inner(node_id, &mut visiting)
    }

    fn compute_subtree_min_size_inner(
        &self,
        node_id: NodeId,
        visiting: &mut BTreeSet<NodeId>,
    ) -> ProfileResult<LogicalSize> {
        if !visiting.insert(node_id) {
            return Err(DockingProfileError::TreeIntegrityViolation(format!(
                "检测到停靠树循环引用，节点 {}",
                node_id.0
            )));
        }
        let result = match self.nodes.get(&node_id) {
            Some(DockNode::Leaf(leaf)) => {
                if leaf.collapsed {
                    Ok(LogicalSize {
                        width: 28.0,
                        height: 28.0,
                    })
                } else {
                    Ok(leaf.min_size)
                }
            }
            Some(DockNode::Split(split)) => {
                let first_min = self.compute_subtree_min_size_inner(split.first, visiting)?;
                let second_min = self.compute_subtree_min_size_inner(split.second, visiting)?;
                let size = match split.axis {
                    SplitAxis::Horizontal => LogicalSize {
                        width: first_min.width + second_min.width + split.divider_thickness,
                        height: first_min.height.max(second_min.height),
                    },
                    SplitAxis::Vertical => LogicalSize {
                        width: first_min.width.max(second_min.width),
                        height: first_min.height + second_min.height + split.divider_thickness,
                    },
                };
                Ok(size)
            }
            None => Err(DockingProfileError::NodeNotFound(node_id)),
        };
        visiting.remove(&node_id);
        result
    }

    pub fn validate_integrity(&self) -> ProfileResult<()> {
        if !self.nodes.contains_key(&self.root) {
            return Err(DockingProfileError::TreeIntegrityViolation(
                "根节点不存在于节点表中".to_string(),
            ));
        }
        let mut visited = BTreeSet::new();
        let mut active_path = BTreeSet::new();
        let mut seen_panels = BTreeSet::new();
        self.validate_node_recursive(self.root, &mut visited, &mut active_path, &mut seen_panels)?;
        if visited.len() != self.nodes.len() {
            return Err(DockingProfileError::TreeIntegrityViolation(format!(
                "存在不可达孤立节点: 已访问 {} / 总计 {}",
                visited.len(),
                self.nodes.len()
            )));
        }
        Ok(())
    }

    fn validate_node_recursive(
        &self,
        node_id: NodeId,
        visited: &mut BTreeSet<NodeId>,
        active_path: &mut BTreeSet<NodeId>,
        seen_panels: &mut BTreeSet<PanelId>,
    ) -> ProfileResult<()> {
        if !active_path.insert(node_id) {
            return Err(DockingProfileError::TreeIntegrityViolation(format!(
                "检测到循环引用，节点 {}",
                node_id.0
            )));
        }
        if !visited.insert(node_id) {
            active_path.remove(&node_id);
            return Err(DockingProfileError::TreeIntegrityViolation(format!(
                "检测到共享子节点引用，节点 {}",
                node_id.0
            )));
        }
        let node = match self.nodes.get(&node_id) {
            Some(n) => n,
            None => {
                active_path.remove(&node_id);
                return Err(DockingProfileError::TreeIntegrityViolation(format!(
                    "引用了不存在的子节点 {}",
                    node_id.0
                )));
            }
        };
        match node {
            DockNode::Leaf(leaf) => {
                if leaf.panel_tabs.is_empty() {
                    active_path.remove(&node_id);
                    return Err(DockingProfileError::EmptyTabList(node_id));
                }
                if leaf.active_tab_index >= leaf.panel_tabs.len() {
                    active_path.remove(&node_id);
                    return Err(DockingProfileError::InvalidTabIndex {
                        node_id,
                        index: leaf.active_tab_index,
                        len: leaf.panel_tabs.len(),
                    });
                }
                for pid in &leaf.panel_tabs {
                    if !seen_panels.insert(*pid) {
                        active_path.remove(&node_id);
                        return Err(DockingProfileError::PanelAlreadyAssigned(*pid));
                    }
                }
            }
            DockNode::Split(split) => {
                if !split.ratio.is_finite() || split.ratio <= 0.0 || split.ratio >= 1.0 {
                    active_path.remove(&node_id);
                    return Err(DockingProfileError::InvalidRatio(format!(
                        "分割节点 {} 的比例 {} 非法",
                        node_id.0, split.ratio
                    )));
                }
                if split.divider_thickness < 0.0 || !split.divider_thickness.is_finite() {
                    active_path.remove(&node_id);
                    return Err(DockingProfileError::InvalidGeometry(format!(
                        "分割节点 {} 的分隔条厚度非法",
                        node_id.0
                    )));
                }
                self.validate_node_recursive(split.first, visited, active_path, seen_panels)?;
                self.validate_node_recursive(split.second, visited, active_path, seen_panels)?;
            }
        }
        active_path.remove(&node_id);
        Ok(())
    }

    pub fn compute_layout_rects(
        &self,
        root_bounds: LogicalRect,
    ) -> ProfileResult<(
        BTreeMap<NodeId, LogicalRect>,
        BTreeMap<PanelId, LogicalRect>,
    )> {
        self.validate_integrity()?;
        let mut node_rects = BTreeMap::new();
        let mut panel_rects = BTreeMap::new();
        self.layout_recursive(self.root, root_bounds, &mut node_rects, &mut panel_rects)?;
        Ok((node_rects, panel_rects))
    }

    fn layout_recursive(
        &self,
        node_id: NodeId,
        bounds: LogicalRect,
        node_rects: &mut BTreeMap<NodeId, LogicalRect>,
        panel_rects: &mut BTreeMap<PanelId, LogicalRect>,
    ) -> ProfileResult<()> {
        node_rects.insert(node_id, bounds);
        match self.nodes.get(&node_id) {
            Some(DockNode::Leaf(leaf)) => {
                for pid in &leaf.panel_tabs {
                    panel_rects.insert(*pid, bounds);
                }
                Ok(())
            }
            Some(DockNode::Split(split)) => {
                let first_min = self.compute_subtree_min_size(split.first)?;
                let second_min = self.compute_subtree_min_size(split.second)?;
                let div = split.divider_thickness.max(0.0);
                let (first_rect, second_rect) = match split.axis {
                    SplitAxis::Horizontal => {
                        let usable = (bounds.width - div).max(0.0);
                        let raw_first = usable * split.ratio;
                        let clamped_first = if first_min.width + second_min.width <= usable {
                            raw_first.clamp(first_min.width, usable - second_min.width)
                        } else {
                            let total_min = (first_min.width + second_min.width).max(1.0);
                            usable * (first_min.width / total_min)
                        };
                        let second_w = (usable - clamped_first).max(0.0);
                        (
                            LogicalRect {
                                x: bounds.x,
                                y: bounds.y,
                                width: clamped_first,
                                height: bounds.height,
                            },
                            LogicalRect {
                                x: bounds.x + clamped_first + div,
                                y: bounds.y,
                                width: second_w,
                                height: bounds.height,
                            },
                        )
                    }
                    SplitAxis::Vertical => {
                        let usable = (bounds.height - div).max(0.0);
                        let raw_first = usable * split.ratio;
                        let clamped_first = if first_min.height + second_min.height <= usable {
                            raw_first.clamp(first_min.height, usable - second_min.height)
                        } else {
                            let total_min = (first_min.height + second_min.height).max(1.0);
                            usable * (first_min.height / total_min)
                        };
                        let second_h = (usable - clamped_first).max(0.0);
                        (
                            LogicalRect {
                                x: bounds.x,
                                y: bounds.y,
                                width: bounds.width,
                                height: clamped_first,
                            },
                            LogicalRect {
                                x: bounds.x,
                                y: bounds.y + clamped_first + div,
                                width: bounds.width,
                                height: second_h,
                            },
                        )
                    }
                };
                self.layout_recursive(split.first, first_rect, node_rects, panel_rects)?;
                self.layout_recursive(split.second, second_rect, node_rects, panel_rects)?;
                Ok(())
            }
            None => Err(DockingProfileError::NodeNotFound(node_id)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowKind {
    MainWorkspace,
    FloatingPanel,
    DetachedPlugin,
    UtilityDialog,
    MeterOverlay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowState {
    Normal,
    Maximized,
    Minimized,
    Fullscreen,
    Evacuated,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindowPlacement {
    pub id: WindowId,
    pub title: String,
    pub kind: WindowKind,
    pub state: WindowState,
    pub bounds: LogicalRect,
    pub physical_bounds: PhysicalRect,
    pub monitor_id: MonitorId,
    pub pre_evacuation_monitor: Option<MonitorId>,
    pub pre_evacuation_bounds: Option<LogicalRect>,
    pub constraint: SizeConstraint,
    pub resizable: bool,
    pub pinned_on_top: bool,
    pub hosted_panels: Vec<PanelId>,
    pub z_order: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvacuationReason {
    MonitorDisconnected,
    WorkAreaShrunk,
    ScaleChanged,
    OutOfBoundsRecovery,
    PrimarySwitched,
    ScreensetMonitorMissing,
}

impl EvacuationReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MonitorDisconnected => "外接显示器已断开",
            Self::WorkAreaShrunk => "显示器工作区缩小",
            Self::ScaleChanged => "显示器缩放比例变化",
            Self::OutOfBoundsRecovery => "窗口越界自动恢复",
            Self::PrimarySwitched => "主显示器发生切换",
            Self::ScreensetMonitorMissing => "屏幕集目标显示器缺失",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvacuationRecord {
    pub seq: u64,
    pub window_id: WindowId,
    pub from_monitor: MonitorId,
    pub to_monitor: MonitorId,
    pub before_bounds: LogicalRect,
    pub after_bounds: LogicalRect,
    pub reason: EvacuationReason,
    pub size_clamped: bool,
    pub position_shifted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct HotkeyModifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

impl HotkeyModifiers {
    pub fn none() -> Self {
        Self {
            ctrl: false,
            shift: false,
            alt: false,
            meta: false,
        }
    }

    pub fn ctrl_shift() -> Self {
        Self {
            ctrl: true,
            shift: true,
            alt: false,
            meta: false,
        }
    }

    pub fn alt_only() -> Self {
        Self {
            ctrl: false,
            shift: false,
            alt: true,
            meta: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct HotkeyBinding {
    pub modifiers: HotkeyModifiers,
    pub key: String,
}

impl HotkeyBinding {
    pub fn new(modifiers: HotkeyModifiers, key: impl Into<String>) -> ProfileResult<Self> {
        let normalized = key.into().trim().to_ascii_uppercase();
        if normalized.is_empty() {
            return Err(DockingProfileError::ConstraintViolation(
                "热键按键名称不能为空".to_string(),
            ));
        }
        Ok(Self {
            modifiers,
            key: normalized,
        })
    }

    pub fn format_chord(&self) -> String {
        let mut parts = Vec::new();
        if self.modifiers.ctrl {
            parts.push("Ctrl");
        }
        if self.modifiers.shift {
            parts.push("Shift");
        }
        if self.modifiers.alt {
            parts.push("Alt");
        }
        if self.modifiers.meta {
            parts.push("Meta");
        }
        parts.push(self.key.as_str());
        parts.join("+")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScreensetSnapshot {
    pub slot: ScreensetSlot,
    pub name: String,
    pub description: String,
    pub locked: bool,
    pub hotkey: Option<HotkeyBinding>,
    pub dock_tree: DockTree,
    pub windows: BTreeMap<WindowId, WindowPlacement>,
    pub focused_window: Option<WindowId>,
    pub focused_panel: Option<PanelId>,
    pub monitor_signature: u64,
    pub captured_epoch: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScreensetTransition {
    pub seq: u64,
    pub from_slot: Option<ScreensetSlot>,
    pub to_slot: ScreensetSlot,
    pub triggered_by_hotkey: bool,
    pub evacuated_windows: usize,
    pub monitor_signature_changed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScreensetDiff {
    pub from_slot: ScreensetSlot,
    pub to_slot: ScreensetSlot,
    pub added_panels: Vec<PanelId>,
    pub removed_panels: Vec<PanelId>,
    pub added_windows: Vec<WindowId>,
    pub removed_windows: Vec<WindowId>,
    pub moved_windows: Vec<WindowId>,
    pub node_count_delta: isize,
    pub monitor_signature_changed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: String,
    pub message: String,
    pub target_id: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileHealthReport {
    pub fingerprint: u64,
    pub connected_monitors: usize,
    pub total_windows: usize,
    pub evacuated_windows: usize,
    pub total_panels: usize,
    pub dock_nodes: usize,
    pub screenset_count: usize,
    pub error_count: usize,
    pub warning_count: usize,
    pub diagnostics: Vec<ProfileDiagnostic>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkspaceDockingProfile {
    pub profile_id: String,
    pub display_name: String,
    pub schema_version: u32,
    pub monitor_topology: MonitorTopology,
    pub dock_tree: DockTree,
    pub windows: BTreeMap<WindowId, WindowPlacement>,
    pub panels: BTreeMap<PanelId, PanelDescriptor>,
    pub screensets: BTreeMap<ScreensetSlot, ScreensetSnapshot>,
    pub active_screenset: Option<ScreensetSlot>,
    pub focused_window: Option<WindowId>,
    pub focused_panel: Option<PanelId>,
    pub clamp_policy: ClampPolicy,
    pub evacuation_history: Vec<EvacuationRecord>,
    pub transition_history: Vec<ScreensetTransition>,
    undo_stack: Vec<ScreensetSlot>,
    redo_stack: Vec<ScreensetSlot>,
    epoch: u64,
    next_evacuation_seq: u64,
    next_transition_seq: u64,
}

impl WorkspaceDockingProfile {
    pub fn new(
        profile_id: impl Into<String>,
        display_name: impl Into<String>,
        monitor_topology: MonitorTopology,
        dock_tree: DockTree,
        clamp_policy: ClampPolicy,
    ) -> ProfileResult<Self> {
        dock_tree.validate_integrity()?;
        Ok(Self {
            profile_id: profile_id.into(),
            display_name: display_name.into(),
            schema_version: CURRENT_SCHEMA_VERSION,
            monitor_topology,
            dock_tree,
            windows: BTreeMap::new(),
            panels: BTreeMap::new(),
            screensets: BTreeMap::new(),
            active_screenset: None,
            focused_window: None,
            focused_panel: None,
            clamp_policy,
            evacuation_history: Vec::new(),
            transition_history: Vec::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            epoch: 1,
            next_evacuation_seq: 1,
            next_transition_seq: 1,
        })
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    fn bump_epoch(&mut self) {
        self.epoch = self.epoch.saturating_add(1);
    }

    pub fn register_panel(&mut self, descriptor: PanelDescriptor) -> ProfileResult<()> {
        descriptor.constraint.validate()?;
        self.panels.insert(descriptor.id, descriptor);
        self.bump_epoch();
        Ok(())
    }

    pub fn add_window(&mut self, mut placement: WindowPlacement) -> ProfileResult<()> {
        if self.windows.contains_key(&placement.id) {
            return Err(DockingProfileError::WindowAlreadyExists(placement.id));
        }
        placement.constraint.validate()?;
        let monitor = match self.monitor_topology.get(placement.monitor_id) {
            Some(m) => m,
            None => return Err(DockingProfileError::MonitorNotFound(placement.monitor_id)),
        };
        let work_area = monitor.logical_work_area();
        let constrained_size = placement.constraint.apply(placement.bounds.size());
        let adjusted_rect = LogicalRect {
            x: placement.bounds.x,
            y: placement.bounds.y,
            width: constrained_size.width,
            height: constrained_size.height,
        };
        placement.bounds = clamp_rect_to_work_area(
            adjusted_rect,
            work_area,
            placement.constraint.min_size,
            self.clamp_policy,
        );
        placement.physical_bounds = monitor
            .scale
            .logical_to_physical(placement.bounds, monitor.physical_bounds);
        let id = placement.id;
        self.windows.insert(id, placement);
        if self.focused_window.is_none() {
            self.focused_window = Some(id);
        }
        self.bump_epoch();
        Ok(())
    }

    pub fn move_window_to_monitor(
        &mut self,
        window_id: WindowId,
        target_monitor: MonitorId,
        desired_bounds: Option<LogicalRect>,
    ) -> ProfileResult<LogicalRect> {
        let (from_monitor, current_bounds, min_size, constraint) =
            match self.windows.get(&window_id) {
                Some(w) => (
                    w.monitor_id,
                    w.bounds,
                    w.constraint.min_size,
                    w.constraint.clone(),
                ),
                None => return Err(DockingProfileError::WindowNotFound(window_id)),
            };
        let target_is_connected = self
            .monitor_topology
            .get(target_monitor)
            .is_some_and(|m| m.connected);
        if !target_is_connected {
            return Err(DockingProfileError::MonitorNotFound(target_monitor));
        }
        let next_bounds = match desired_bounds {
            Some(rect) => {
                let target_m = match self.monitor_topology.get(target_monitor) {
                    Some(m) => m,
                    None => return Err(DockingProfileError::MonitorNotFound(target_monitor)),
                };
                let applied = constraint.apply(rect.size());
                let candidate = LogicalRect {
                    x: rect.x,
                    y: rect.y,
                    width: applied.width,
                    height: applied.height,
                };
                clamp_rect_to_work_area(
                    candidate,
                    target_m.logical_work_area(),
                    min_size,
                    self.clamp_policy,
                )
            }
            None => self.monitor_topology.cross_monitor_remap(
                current_bounds,
                from_monitor,
                target_monitor,
                min_size,
                self.clamp_policy,
            )?,
        };
        let physical = match self.monitor_topology.get(target_monitor) {
            Some(m) => m.scale.logical_to_physical(next_bounds, m.physical_bounds),
            None => return Err(DockingProfileError::MonitorNotFound(target_monitor)),
        };
        if let Some(w) = self.windows.get_mut(&window_id) {
            w.monitor_id = target_monitor;
            w.bounds = next_bounds;
            w.physical_bounds = physical;
            if w.state == WindowState::Evacuated {
                w.state = WindowState::Normal;
            }
        }
        self.bump_epoch();
        Ok(next_bounds)
    }

    pub fn disconnect_monitor(
        &mut self,
        monitor_id: MonitorId,
    ) -> ProfileResult<Vec<EvacuationRecord>> {
        let promoted = self.monitor_topology.mark_disconnected(monitor_id)?;
        let target_primary = self.monitor_topology.primary_id()?;
        let reason = if promoted.is_some() {
            EvacuationReason::PrimarySwitched
        } else {
            EvacuationReason::MonitorDisconnected
        };
        let affected_ids: Vec<WindowId> = self
            .windows
            .iter()
            .filter(|(_, w)| w.monitor_id == monitor_id)
            .map(|(id, _)| *id)
            .collect();
        let records = self.evacuate_windows_to_monitor(&affected_ids, target_primary, reason)?;
        self.bump_epoch();
        Ok(records)
    }

    pub fn reconnect_monitor(&mut self, monitor_id: MonitorId) -> ProfileResult<Vec<WindowId>> {
        self.monitor_topology.mark_connected(monitor_id)?;
        let target_m = match self.monitor_topology.get(monitor_id) {
            Some(m) => m.clone(),
            None => return Err(DockingProfileError::MonitorNotFound(monitor_id)),
        };
        let work_area = target_m.logical_work_area();
        let mut restored = Vec::new();
        for (wid, w) in &mut self.windows {
            if w.pre_evacuation_monitor == Some(monitor_id) {
                let desired = match w.pre_evacuation_bounds {
                    Some(b) => b,
                    None => w.bounds,
                };
                let applied = w.constraint.apply(desired.size());
                let clamped = clamp_rect_to_work_area(
                    LogicalRect {
                        x: desired.x,
                        y: desired.y,
                        width: applied.width,
                        height: applied.height,
                    },
                    work_area,
                    w.constraint.min_size,
                    self.clamp_policy,
                );
                w.monitor_id = monitor_id;
                w.bounds = clamped;
                w.physical_bounds = target_m
                    .scale
                    .logical_to_physical(clamped, target_m.physical_bounds);
                w.pre_evacuation_monitor = None;
                w.pre_evacuation_bounds = None;
                w.state = WindowState::Normal;
                restored.push(*wid);
            }
        }
        if !restored.is_empty() {
            self.bump_epoch();
        }
        Ok(restored)
    }

    pub fn apply_monitor_work_area_change(
        &mut self,
        monitor_id: MonitorId,
        new_work_area: PhysicalRect,
    ) -> ProfileResult<Vec<EvacuationRecord>> {
        self.monitor_topology
            .update_work_area(monitor_id, new_work_area)?;
        let target_m = match self.monitor_topology.get(monitor_id) {
            Some(m) => m.clone(),
            None => return Err(DockingProfileError::MonitorNotFound(monitor_id)),
        };
        let work_area = target_m.logical_work_area();
        let mut records = Vec::new();
        for w in self.windows.values_mut() {
            if w.monitor_id != monitor_id {
                continue;
            }
            let before = w.bounds;
            let after = clamp_rect_to_work_area(
                before,
                work_area,
                w.constraint.min_size,
                self.clamp_policy,
            );
            if after != before {
                w.bounds = after;
                w.physical_bounds = target_m
                    .scale
                    .logical_to_physical(after, target_m.physical_bounds);
                let rec = Self::build_evacuation_record_static(
                    w.id,
                    monitor_id,
                    monitor_id,
                    before,
                    after,
                    EvacuationReason::WorkAreaShrunk,
                );
                records.push(rec);
            }
        }
        for rec in &records {
            self.push_evacuation_record(rec.clone());
        }
        if !records.is_empty() {
            self.bump_epoch();
        }
        Ok(records)
    }

    pub fn apply_monitor_scale_change(
        &mut self,
        monitor_id: MonitorId,
        new_scale: MonitorScale,
    ) -> ProfileResult<Vec<EvacuationRecord>> {
        self.monitor_topology.update_scale(monitor_id, new_scale)?;
        let target_m = match self.monitor_topology.get(monitor_id) {
            Some(m) => m.clone(),
            None => return Err(DockingProfileError::MonitorNotFound(monitor_id)),
        };
        let work_area = target_m.logical_work_area();
        let mut records = Vec::new();
        for w in self.windows.values_mut() {
            if w.monitor_id != monitor_id {
                continue;
            }
            let before = w.bounds;
            let after = clamp_rect_to_work_area(
                before,
                work_area,
                w.constraint.min_size,
                self.clamp_policy,
            );
            w.bounds = after;
            w.physical_bounds = target_m
                .scale
                .logical_to_physical(after, target_m.physical_bounds);
            if after != before {
                let rec = Self::build_evacuation_record_static(
                    w.id,
                    monitor_id,
                    monitor_id,
                    before,
                    after,
                    EvacuationReason::ScaleChanged,
                );
                records.push(rec);
            }
        }
        for rec in &records {
            self.push_evacuation_record(rec.clone());
        }
        self.bump_epoch();
        Ok(records)
    }

    fn evacuate_windows_to_monitor(
        &mut self,
        window_ids: &[WindowId],
        target_monitor: MonitorId,
        reason: EvacuationReason,
    ) -> ProfileResult<Vec<EvacuationRecord>> {
        let target_m = match self.monitor_topology.get(target_monitor) {
            Some(m) => m.clone(),
            None => return Err(DockingProfileError::MonitorNotFound(target_monitor)),
        };
        let target_work = target_m.logical_work_area();
        let mut records = Vec::new();
        for (idx, wid) in window_ids.iter().enumerate() {
            let w = match self.windows.get_mut(wid) {
                Some(win) => win,
                None => continue,
            };
            let before_monitor = w.monitor_id;
            let before_bounds = w.bounds;
            if w.pre_evacuation_monitor.is_none() {
                w.pre_evacuation_monitor = Some(before_monitor);
                w.pre_evacuation_bounds = Some(before_bounds);
            }
            let offset = (idx as f64) * DEFAULT_CASCADE_STEP;
            let applied = w.constraint.apply(before_bounds.size());
            let candidate = LogicalRect {
                x: target_work.x + offset,
                y: target_work.y + offset,
                width: applied.width,
                height: applied.height,
            };
            let after_bounds = clamp_rect_to_work_area(
                candidate,
                target_work,
                w.constraint.min_size,
                self.clamp_policy,
            );
            w.monitor_id = target_monitor;
            w.bounds = after_bounds;
            w.physical_bounds = target_m
                .scale
                .logical_to_physical(after_bounds, target_m.physical_bounds);
            w.state = WindowState::Evacuated;
            let rec = EvacuationRecord {
                seq: 0,
                window_id: *wid,
                from_monitor: before_monitor,
                to_monitor: target_monitor,
                before_bounds,
                after_bounds,
                reason,
                size_clamped: (after_bounds.width - before_bounds.width).abs() > 0.5
                    || (after_bounds.height - before_bounds.height).abs() > 0.5,
                position_shifted: (after_bounds.x - before_bounds.x).abs() > 0.5
                    || (after_bounds.y - before_bounds.y).abs() > 0.5,
            };
            records.push(rec);
        }
        let mut numbered = Vec::with_capacity(records.len());
        for mut rec in records {
            rec.seq = self.next_evacuation_seq;
            self.next_evacuation_seq = self.next_evacuation_seq.saturating_add(1);
            self.push_evacuation_record(rec.clone());
            numbered.push(rec);
        }
        Ok(numbered)
    }

    fn build_evacuation_record_static(
        window_id: WindowId,
        from_monitor: MonitorId,
        to_monitor: MonitorId,
        before_bounds: LogicalRect,
        after_bounds: LogicalRect,
        reason: EvacuationReason,
    ) -> EvacuationRecord {
        EvacuationRecord {
            seq: 0,
            window_id,
            from_monitor,
            to_monitor,
            before_bounds,
            after_bounds,
            reason,
            size_clamped: (after_bounds.width - before_bounds.width).abs() > 0.5
                || (after_bounds.height - before_bounds.height).abs() > 0.5,
            position_shifted: (after_bounds.x - before_bounds.x).abs() > 0.5
                || (after_bounds.y - before_bounds.y).abs() > 0.5,
        }
    }

    fn push_evacuation_record(&mut self, mut rec: EvacuationRecord) {
        if rec.seq == 0 {
            rec.seq = self.next_evacuation_seq;
            self.next_evacuation_seq = self.next_evacuation_seq.saturating_add(1);
        }
        if self.evacuation_history.len() >= MAX_EVACUATION_HISTORY {
            self.evacuation_history.remove(0);
        }
        self.evacuation_history.push(rec);
    }

    fn push_transition_record(&mut self, rec: ScreensetTransition) {
        if self.transition_history.len() >= MAX_TRANSITION_HISTORY {
            self.transition_history.remove(0);
        }
        self.transition_history.push(rec);
    }

    pub fn capture_screenset(
        &mut self,
        slot: ScreensetSlot,
        name: impl Into<String>,
        description: impl Into<String>,
        hotkey: Option<HotkeyBinding>,
    ) -> ProfileResult<()> {
        if let Some(existing) = self.screensets.get(&slot)
            && existing.locked
        {
            return Err(DockingProfileError::ScreensetLocked(slot));
        }
        if let Some(ref binding) = hotkey {
            for (other_slot, snap) in &self.screensets {
                if *other_slot != slot && snap.hotkey.as_ref() == Some(binding) {
                    return Err(DockingProfileError::HotkeyConflict {
                        slot: *other_slot,
                        binding: binding.format_chord(),
                    });
                }
            }
        }
        let snapshot = ScreensetSnapshot {
            slot,
            name: name.into(),
            description: description.into(),
            locked: false,
            hotkey,
            dock_tree: self.dock_tree.clone(),
            windows: self.windows.clone(),
            focused_window: self.focused_window,
            focused_panel: self.focused_panel,
            monitor_signature: self.monitor_topology.topology_signature(),
            captured_epoch: self.epoch,
        };
        self.screensets.insert(slot, snapshot);
        self.active_screenset = Some(slot);
        self.bump_epoch();
        Ok(())
    }

    pub fn set_screenset_locked(&mut self, slot: ScreensetSlot, locked: bool) -> ProfileResult<()> {
        match self.screensets.get_mut(&slot) {
            Some(snap) => {
                snap.locked = locked;
                self.bump_epoch();
                Ok(())
            }
            None => Err(DockingProfileError::ScreensetNotFound(slot)),
        }
    }

    pub fn bind_screenset_hotkey(
        &mut self,
        slot: ScreensetSlot,
        hotkey: Option<HotkeyBinding>,
    ) -> ProfileResult<()> {
        if !self.screensets.contains_key(&slot) {
            return Err(DockingProfileError::ScreensetNotFound(slot));
        }
        if let Some(ref binding) = hotkey {
            for (other_slot, snap) in &self.screensets {
                if *other_slot != slot && snap.hotkey.as_ref() == Some(binding) {
                    return Err(DockingProfileError::HotkeyConflict {
                        slot: *other_slot,
                        binding: binding.format_chord(),
                    });
                }
            }
        }
        if let Some(snap) = self.screensets.get_mut(&slot) {
            snap.hotkey = hotkey;
        }
        self.bump_epoch();
        Ok(())
    }

    pub fn delete_screenset(&mut self, slot: ScreensetSlot) -> ProfileResult<()> {
        match self.screensets.get(&slot) {
            Some(snap) if snap.locked => return Err(DockingProfileError::ScreensetLocked(slot)),
            None => return Err(DockingProfileError::ScreensetNotFound(slot)),
            Some(_) => {}
        }
        self.screensets.remove(&slot);
        if self.active_screenset == Some(slot) {
            self.active_screenset = None;
        }
        self.undo_stack.retain(|s| *s != slot);
        self.redo_stack.retain(|s| *s != slot);
        self.bump_epoch();
        Ok(())
    }

    pub fn switch_screenset(
        &mut self,
        slot: ScreensetSlot,
        triggered_by_hotkey: bool,
    ) -> ProfileResult<Vec<EvacuationRecord>> {
        let snap = match self.screensets.get(&slot) {
            Some(s) => s.clone(),
            None => return Err(DockingProfileError::ScreensetNotFound(slot)),
        };
        snap.dock_tree.validate_integrity()?;
        let prev_slot = self.active_screenset;
        self.dock_tree = snap.dock_tree;
        self.windows = snap.windows;
        self.focused_window = snap.focused_window;
        self.focused_panel = snap.focused_panel;
        let current_sig = self.monitor_topology.topology_signature();
        let target_primary = self.monitor_topology.primary_id()?;
        let missing_windows: Vec<WindowId> = self
            .windows
            .iter()
            .filter(|(_, w)| {
                !self
                    .monitor_topology
                    .get(w.monitor_id)
                    .is_some_and(|m| m.connected)
            })
            .map(|(id, _)| *id)
            .collect();
        let evacuated = if missing_windows.is_empty() {
            Vec::new()
        } else {
            self.evacuate_windows_to_monitor(
                &missing_windows,
                target_primary,
                EvacuationReason::ScreensetMonitorMissing,
            )?
        };
        if let Some(prev) = prev_slot
            && prev != slot
        {
            if self.undo_stack.len() >= MAX_UNDO_DEPTH {
                self.undo_stack.remove(0);
            }
            self.undo_stack.push(prev);
            self.redo_stack.clear();
        }
        self.active_screenset = Some(slot);
        let transition = ScreensetTransition {
            seq: self.next_transition_seq,
            from_slot: prev_slot,
            to_slot: slot,
            triggered_by_hotkey,
            evacuated_windows: evacuated.len(),
            monitor_signature_changed: current_sig != snap.monitor_signature,
        };
        self.next_transition_seq = self.next_transition_seq.saturating_add(1);
        self.push_transition_record(transition);
        self.bump_epoch();
        Ok(evacuated)
    }

    pub fn dispatch_hotkey(
        &mut self,
        binding: &HotkeyBinding,
    ) -> ProfileResult<Option<ScreensetSlot>> {
        let matched = self
            .screensets
            .iter()
            .find(|(_, snap)| snap.hotkey.as_ref() == Some(binding))
            .map(|(slot, _)| *slot);
        if let Some(slot) = matched {
            let _ = self.switch_screenset(slot, true)?;
            return Ok(Some(slot));
        }
        Ok(None)
    }

    pub fn undo_screenset_switch(&mut self) -> ProfileResult<ScreensetSlot> {
        let prev = match self.undo_stack.pop() {
            Some(s) => s,
            None => return Err(DockingProfileError::EmptyUndoStack),
        };
        if let Some(curr) = self.active_screenset {
            self.redo_stack.push(curr);
        }
        let saved_redo = self.redo_stack.clone();
        let saved_undo = self.undo_stack.clone();
        let _ = self.switch_screenset(prev, false)?;
        self.undo_stack = saved_undo;
        self.redo_stack = saved_redo;
        Ok(prev)
    }

    pub fn redo_screenset_switch(&mut self) -> ProfileResult<ScreensetSlot> {
        let next = match self.redo_stack.pop() {
            Some(s) => s,
            None => return Err(DockingProfileError::EmptyRedoStack),
        };
        if let Some(curr) = self.active_screenset {
            self.undo_stack.push(curr);
        }
        let saved_redo = self.redo_stack.clone();
        let saved_undo = self.undo_stack.clone();
        let _ = self.switch_screenset(next, false)?;
        self.undo_stack = saved_undo;
        self.redo_stack = saved_redo;
        Ok(next)
    }

    pub fn cycle_screenset(&mut self, forward: bool) -> ProfileResult<Option<ScreensetSlot>> {
        let slots: Vec<ScreensetSlot> = self.screensets.keys().copied().collect();
        if slots.is_empty() {
            return Ok(None);
        }
        let next_idx = match self
            .active_screenset
            .and_then(|curr| slots.iter().position(|s| *s == curr))
        {
            Some(pos) if forward => (pos + 1) % slots.len(),
            Some(pos) => (pos + slots.len() - 1) % slots.len(),
            None => 0,
        };
        let target = slots[next_idx];
        let _ = self.switch_screenset(target, false)?;
        Ok(Some(target))
    }

    pub fn diff_screensets(
        &self,
        from_slot: ScreensetSlot,
        to_slot: ScreensetSlot,
    ) -> ProfileResult<ScreensetDiff> {
        let from_snap = match self.screensets.get(&from_slot) {
            Some(s) => s,
            None => return Err(DockingProfileError::ScreensetNotFound(from_slot)),
        };
        let to_snap = match self.screensets.get(&to_slot) {
            Some(s) => s,
            None => return Err(DockingProfileError::ScreensetNotFound(to_slot)),
        };
        let from_panels = from_snap.dock_tree.all_assigned_panels();
        let to_panels = to_snap.dock_tree.all_assigned_panels();
        let added_panels = to_panels.difference(&from_panels).copied().collect();
        let removed_panels = from_panels.difference(&to_panels).copied().collect();
        let from_wins: BTreeSet<WindowId> = from_snap.windows.keys().copied().collect();
        let to_wins: BTreeSet<WindowId> = to_snap.windows.keys().copied().collect();
        let added_windows = to_wins.difference(&from_wins).copied().collect();
        let removed_windows = from_wins.difference(&to_wins).copied().collect();
        let mut moved_windows = Vec::new();
        for wid in from_wins.intersection(&to_wins) {
            if let (Some(a), Some(b)) = (from_snap.windows.get(wid), to_snap.windows.get(wid))
                && (a.monitor_id != b.monitor_id || a.bounds != b.bounds)
            {
                moved_windows.push(*wid);
            }
        }
        Ok(ScreensetDiff {
            from_slot,
            to_slot,
            added_panels,
            removed_panels,
            added_windows,
            removed_windows,
            moved_windows,
            node_count_delta: to_snap.dock_tree.node_count() as isize
                - from_snap.dock_tree.node_count() as isize,
            monitor_signature_changed: from_snap.monitor_signature != to_snap.monitor_signature,
        })
    }

    pub fn validate_and_repair(&mut self, auto_repair: bool) -> ProfileHealthReport {
        let mut diagnostics = Vec::new();
        if let Err(err) = self.dock_tree.validate_integrity() {
            diagnostics.push(ProfileDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: "DOCK_TREE_INVALID".to_string(),
                message: err.to_string(),
                target_id: Some(self.dock_tree.root().0),
            });
        }
        if self.monitor_topology.connected_count() == 0 {
            diagnostics.push(ProfileDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: "NO_CONNECTED_MONITOR".to_string(),
                message: "当前没有任何已连接的显示器".to_string(),
                target_id: None,
            });
        } else if self.monitor_topology.primary_id().is_err() {
            diagnostics.push(ProfileDiagnostic {
                severity: DiagnosticSeverity::Warning,
                code: "PRIMARY_MISSING".to_string(),
                message: "缺少主显示器标记".to_string(),
                target_id: None,
            });
            if auto_repair
                && let Some(first_id) = self
                    .monitor_topology
                    .connected_monitors()
                    .first()
                    .map(|m| m.id)
            {
                let _ = self.monitor_topology.set_primary(first_id);
            }
        }
        let assigned_panels = self.dock_tree.all_assigned_panels();
        for pid in &assigned_panels {
            if !self.panels.contains_key(pid) {
                diagnostics.push(ProfileDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: "UNREGISTERED_PANEL".to_string(),
                    message: format!("停靠树引用了未注册面板 {}", pid.0),
                    target_id: Some(pid.0),
                });
            }
        }
        let fallback_primary = self.monitor_topology.primary_id().ok();
        let mut to_evacuate = Vec::new();
        for (wid, w) in &self.windows {
            let conn = self
                .monitor_topology
                .get(w.monitor_id)
                .is_some_and(|m| m.connected);
            if !conn {
                diagnostics.push(ProfileDiagnostic {
                    severity: DiagnosticSeverity::Error,
                    code: "WINDOW_ON_OFFLINE_MONITOR".to_string(),
                    message: format!("窗口 {} 仍停留在离线显示器 {}", wid.0, w.monitor_id.0),
                    target_id: Some(wid.0),
                });
                to_evacuate.push(*wid);
            } else if let Some(m) = self.monitor_topology.get(w.monitor_id) {
                let work = m.logical_work_area();
                if work.intersection_area(w.bounds) <= 0.0 {
                    diagnostics.push(ProfileDiagnostic {
                        severity: DiagnosticSeverity::Warning,
                        code: "WINDOW_OUT_OF_BOUNDS".to_string(),
                        message: format!("窗口 {} 完全位于显示器 {} 工作区之外", wid.0, m.id.0),
                        target_id: Some(wid.0),
                    });
                    if auto_repair {
                        to_evacuate.push(*wid);
                    }
                }
            }
        }
        if auto_repair
            && !to_evacuate.is_empty()
            && let Some(primary) = fallback_primary
        {
            let _ = self.evacuate_windows_to_monitor(
                &to_evacuate,
                primary,
                EvacuationReason::OutOfBoundsRecovery,
            );
        }
        let error_count = diagnostics
            .iter()
            .filter(|d| d.severity == DiagnosticSeverity::Error)
            .count();
        let warning_count = diagnostics
            .iter()
            .filter(|d| d.severity == DiagnosticSeverity::Warning)
            .count();
        let evacuated_windows = self
            .windows
            .values()
            .filter(|w| w.state == WindowState::Evacuated)
            .count();
        ProfileHealthReport {
            fingerprint: self.compute_fingerprint(),
            connected_monitors: self.monitor_topology.connected_count(),
            total_windows: self.windows.len(),
            evacuated_windows,
            total_panels: self.panels.len(),
            dock_nodes: self.dock_tree.node_count(),
            screenset_count: self.screensets.len(),
            error_count,
            warning_count,
            diagnostics,
        }
    }

    pub fn compute_fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv_feed_bytes(hash, self.profile_id.as_bytes());
        hash = fnv_feed_u32(hash, self.schema_version);
        hash = fnv_feed_u64(hash, self.monitor_topology.topology_signature());
        hash = fnv_feed_u64(hash, self.dock_tree.root().0);
        for (nid, node) in self.dock_tree.nodes() {
            hash = fnv_feed_u64(hash, nid.0);
            match node {
                DockNode::Leaf(leaf) => {
                    hash = fnv_feed_u64(hash, 1);
                    hash = fnv_feed_u64(hash, leaf.active_tab_index as u64);
                    hash = fnv_feed_u64(hash, u64::from(leaf.collapsed));
                    for pid in &leaf.panel_tabs {
                        hash = fnv_feed_u64(hash, pid.0);
                    }
                }
                DockNode::Split(split) => {
                    hash = fnv_feed_u64(hash, 2);
                    hash = fnv_feed_u64(hash, u64::from(split.axis == SplitAxis::Horizontal));
                    hash = fnv_feed_u64(hash, (split.ratio * 10_000.0).round() as u64);
                    hash = fnv_feed_u64(hash, split.first.0);
                    hash = fnv_feed_u64(hash, split.second.0);
                }
            }
        }
        for (wid, w) in &self.windows {
            hash = fnv_feed_u64(hash, wid.0);
            hash = fnv_feed_u64(hash, w.monitor_id.0);
            hash = fnv_feed_i32(hash, w.bounds.x.round() as i32);
            hash = fnv_feed_i32(hash, w.bounds.y.round() as i32);
            hash = fnv_feed_u32(hash, w.bounds.width.round().max(0.0) as u32);
            hash = fnv_feed_u32(hash, w.bounds.height.round().max(0.0) as u32);
        }
        hash
    }

    pub fn export_canonical_summary(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!("profile_id={}", self.profile_id));
        lines.push(format!("display_name={}", self.display_name));
        lines.push(format!("schema_version={}", self.schema_version));
        lines.push(format!("fingerprint={:016x}", self.compute_fingerprint()));
        lines.push(format!(
            "monitors_connected={}",
            self.monitor_topology.connected_count()
        ));
        lines.push(format!("dock_nodes={}", self.dock_tree.node_count()));
        lines.push(format!("windows={}", self.windows.len()));
        lines.push(format!("panels={}", self.panels.len()));
        lines.push(format!("screensets={}", self.screensets.len()));
        if let Some(slot) = self.active_screenset {
            lines.push(format!("active_screenset={}", slot.0));
        }
        lines.join("\n")
    }
}

fn fnv_feed_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_feed_u64(hash: u64, val: u64) -> u64 {
    fnv_feed_bytes(hash, &val.to_le_bytes())
}

fn fnv_feed_u32(hash: u64, val: u32) -> u64 {
    fnv_feed_bytes(hash, &val.to_le_bytes())
}

fn fnv_feed_i32(hash: u64, val: i32) -> u64 {
    fnv_feed_bytes(hash, &val.to_le_bytes())
}

pub fn build_default_single_monitor_profile() -> ProfileResult<WorkspaceDockingProfile> {
    let mut topology = MonitorTopology::new();
    let phys = PhysicalRect::new(0, 0, 1920, 1080)?;
    let work = PhysicalRect::new(0, 0, 1920, 1040)?;
    topology.add_monitor(MonitorProfile {
        id: MonitorId(1),
        name: "主显示器 1080p".to_string(),
        is_primary: true,
        connected: true,
        physical_bounds: phys,
        work_area: work,
        scale: MonitorScale::standard(),
        refresh_hz: 60,
        orientation: MonitorOrientation::Landscape,
        color_depth_bits: 8,
    })?;

    let mut tree = DockTree::with_single_leaf(
        NodeId(1),
        vec![PanelId(10)],
        LogicalSize {
            width: 420.0,
            height: 240.0,
        },
    )?;
    let (top_id, _) = tree.split_leaf(
        NodeId(1),
        SplitDirection::Bottom,
        0.65,
        vec![PanelId(20), PanelId(21)],
        LogicalSize {
            width: 320.0,
            height: 180.0,
        },
    )?;
    let _ = tree.split_leaf(
        top_id,
        SplitDirection::Left,
        0.2,
        vec![PanelId(30)],
        LogicalSize {
            width: 180.0,
            height: 200.0,
        },
    )?;

    let mut profile = WorkspaceDockingProfile::new(
        "daw-single-1080p",
        "单屏标准编曲工作区",
        topology,
        tree,
        ClampPolicy::strict_desktop(),
    )?;
    profile.register_panel(PanelDescriptor::new(
        PanelId(10),
        PanelKind::Arranger,
        "编曲主视图",
    ))?;
    profile.register_panel(PanelDescriptor::new(
        PanelId(20),
        PanelKind::Mixer,
        "主调音台",
    ))?;
    profile.register_panel(PanelDescriptor::new(
        PanelId(21),
        PanelKind::PianoRoll,
        "钢琴卷帘窗",
    ))?;
    profile.register_panel(PanelDescriptor::new(
        PanelId(30),
        PanelKind::Inspector,
        "轨道检查器",
    ))?;
    profile.add_window(WindowPlacement {
        id: WindowId(100),
        title: "Unbound-DAW 主窗口".to_string(),
        kind: WindowKind::MainWorkspace,
        state: WindowState::Normal,
        bounds: LogicalRect::new(0.0, 0.0, 1920.0, 1040.0)?,
        physical_bounds: work,
        monitor_id: MonitorId(1),
        pre_evacuation_monitor: None,
        pre_evacuation_bounds: None,
        constraint: SizeConstraint::default_window(),
        resizable: true,
        pinned_on_top: false,
        hosted_panels: vec![PanelId(10), PanelId(20), PanelId(21), PanelId(30)],
        z_order: 1,
    })?;
    profile.capture_screenset(
        ScreensetSlot::new(1)?,
        "编曲视图",
        "单屏默认编曲与检查器布局",
        Some(HotkeyBinding::new(HotkeyModifiers::alt_only(), "1")?),
    )?;
    Ok(profile)
}

pub fn build_default_dual_monitor_profile() -> ProfileResult<WorkspaceDockingProfile> {
    let mut topology = MonitorTopology::new();
    let main_phys = PhysicalRect::new(0, 0, 3840, 2160)?;
    let main_work = PhysicalRect::new(0, 0, 3840, 2080)?;
    let ext_phys = PhysicalRect::new(3840, 0, 2560, 1440)?;
    let ext_work = PhysicalRect::new(3840, 0, 2560, 1400)?;
    topology.add_monitor(MonitorProfile {
        id: MonitorId(1),
        name: "主屏 4K HiDPI".to_string(),
        is_primary: true,
        connected: true,
        physical_bounds: main_phys,
        work_area: main_work,
        scale: MonitorScale::new(2.0)?,
        refresh_hz: 60,
        orientation: MonitorOrientation::Landscape,
        color_depth_bits: 10,
    })?;
    topology.add_monitor(MonitorProfile {
        id: MonitorId(2),
        name: "副屏 2K 混音台".to_string(),
        is_primary: false,
        connected: true,
        physical_bounds: ext_phys,
        work_area: ext_work,
        scale: MonitorScale::new(1.25)?,
        refresh_hz: 120,
        orientation: MonitorOrientation::Landscape,
        color_depth_bits: 8,
    })?;

    let mut tree = DockTree::with_single_leaf(
        NodeId(1),
        vec![PanelId(10)],
        LogicalSize {
            width: 420.0,
            height: 240.0,
        },
    )?;
    let _ = tree.split_leaf(
        NodeId(1),
        SplitDirection::Right,
        0.78,
        vec![PanelId(40)],
        LogicalSize {
            width: 200.0,
            height: 200.0,
        },
    )?;

    let mut profile = WorkspaceDockingProfile::new(
        "daw-dual-hidpi",
        "双屏混音编曲工作区",
        topology,
        tree,
        ClampPolicy::strict_desktop(),
    )?;
    profile.register_panel(PanelDescriptor::new(
        PanelId(10),
        PanelKind::Arranger,
        "编曲主视图",
    ))?;
    profile.register_panel(PanelDescriptor::new(
        PanelId(40),
        PanelKind::Browser,
        "音色资源浏览器",
    ))?;
    profile.register_panel(PanelDescriptor::new(
        PanelId(20),
        PanelKind::Mixer,
        "独立调音台",
    ))?;
    profile.add_window(WindowPlacement {
        id: WindowId(100),
        title: "Unbound-DAW 主窗口".to_string(),
        kind: WindowKind::MainWorkspace,
        state: WindowState::Normal,
        bounds: LogicalRect::new(0.0, 0.0, 1920.0, 1040.0)?,
        physical_bounds: main_work,
        monitor_id: MonitorId(1),
        pre_evacuation_monitor: None,
        pre_evacuation_bounds: None,
        constraint: SizeConstraint::default_window(),
        resizable: true,
        pinned_on_top: false,
        hosted_panels: vec![PanelId(10), PanelId(40)],
        z_order: 1,
    })?;
    profile.add_window(WindowPlacement {
        id: WindowId(200),
        title: "独立调音台窗口".to_string(),
        kind: WindowKind::FloatingPanel,
        state: WindowState::Normal,
        bounds: LogicalRect::new(40.0, 40.0, 1600.0, 900.0)?,
        physical_bounds: PhysicalRect::new(3890, 50, 2000, 1125)?,
        monitor_id: MonitorId(2),
        pre_evacuation_monitor: None,
        pre_evacuation_bounds: None,
        constraint: SizeConstraint::default_window(),
        resizable: true,
        pinned_on_top: false,
        hosted_panels: vec![PanelId(20)],
        z_order: 2,
    })?;
    profile.capture_screenset(
        ScreensetSlot::new(1)?,
        "双屏混音",
        "主屏编曲 + 副屏调音台",
        Some(HotkeyBinding::new(HotkeyModifiers::alt_only(), "1")?),
    )?;
    Ok(profile)
}
