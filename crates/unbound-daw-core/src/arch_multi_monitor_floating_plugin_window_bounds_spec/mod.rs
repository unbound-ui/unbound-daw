use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const MIN_DPI_MILLI: u32 = 500;
const MAX_DPI_MILLI: u32 = 4000;
const DEFAULT_DPI_MILLI: u32 = 1000;
const BPS_SCALE: u32 = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoundsError {
    InvalidGeometry(String),
    InvalidScale(String),
    EmptyMonitorSet,
    DuplicateMonitorId(u64),
    DuplicateWindowId(u64),
    MonitorNotFound(u64),
    WindowNotFound(u64),
    PolicyInvalid(String),
    SnapshotNotFound(u64),
    SnapshotCorrupted(String),
    ChecksumMismatch { actual: u64, stored: u64 },
    LimitExceeded(String),
}

impl fmt::Display for BoundsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGeometry(msg) => write!(f, "几何参数无效：{msg}"),
            Self::InvalidScale(msg) => write!(f, "缩放比例无效：{msg}"),
            Self::EmptyMonitorSet => write!(f, "显示器拓扑不能为空"),
            Self::DuplicateMonitorId(id) => write!(f, "显示器编号重复：{id}"),
            Self::DuplicateWindowId(id) => write!(f, "插件窗口编号重复：{id}"),
            Self::MonitorNotFound(id) => write!(f, "未找到显示器：{id}"),
            Self::WindowNotFound(id) => write!(f, "未找到插件窗口：{id}"),
            Self::PolicyInvalid(msg) => write!(f, "边界钳位策略无效：{msg}"),
            Self::SnapshotNotFound(id) => write!(f, "未找到拓扑快照：{id}"),
            Self::SnapshotCorrupted(msg) => write!(f, "布局快照数据损坏：{msg}"),
            Self::ChecksumMismatch { actual, stored } => {
                write!(f, "校验和不一致：实际={actual:016x}，记录={stored:016x}")
            }
            Self::LimitExceeded(msg) => write!(f, "超出规范上限：{msg}"),
        }
    }
}

impl std::error::Error for BoundsError {}

pub type BoundsResult<T> = Result<T, BoundsError>;

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_i32(hash: u64, value: i32) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_u32(hash: u64, value: u32) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_str(hash: u64, value: &str) -> u64 {
    let h = fnv1a_u64(hash, value.len() as u64);
    fnv1a_bytes(h, value.as_bytes())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MonitorId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WindowId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginSlotId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointPx {
    pub x: i32,
    pub y: i32,
}

impl PointPx {
    pub fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub fn manhattan_distance(self, other: Self) -> u64 {
        let dx = i64::from(self.x) - i64::from(other.x);
        let dy = i64::from(self.y) - i64::from(other.y);
        dx.unsigned_abs().saturating_add(dy.unsigned_abs())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizePx {
    pub width: u32,
    pub height: u32,
}

impl SizePx {
    pub fn new(width: u32, height: u32) -> BoundsResult<Self> {
        if width == 0 || height == 0 {
            return Err(BoundsError::InvalidGeometry(format!(
                "尺寸宽高必须大于零：宽={width}，高={height}"
            )));
        }
        Ok(Self { width, height })
    }

    pub fn area(self) -> u64 {
        u64::from(self.width).saturating_mul(u64::from(self.height))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdgeInsets {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

impl EdgeInsets {
    pub fn zero() -> Self {
        Self {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        }
    }

    pub fn uniform(px: u32) -> Self {
        Self {
            left: px,
            top: px,
            right: px,
            bottom: px,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RectPx {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl RectPx {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> BoundsResult<Self> {
        if width == 0 || height == 0 {
            return Err(BoundsError::InvalidGeometry(format!(
                "矩形宽高必须大于零：宽={width}，高={height}"
            )));
        }
        let right = i64::from(x) + i64::from(width);
        let bottom = i64::from(y) + i64::from(height);
        if right > i64::from(i32::MAX) || bottom > i64::from(i32::MAX) {
            return Err(BoundsError::InvalidGeometry(format!(
                "矩形右边界或底边界超出坐标范围：right={right}，bottom={bottom}"
            )));
        }
        Ok(Self {
            x,
            y,
            width,
            height,
        })
    }

    pub fn left(self) -> i64 {
        i64::from(self.x)
    }

    pub fn top(self) -> i64 {
        i64::from(self.y)
    }

    pub fn right(self) -> i64 {
        i64::from(self.x) + i64::from(self.width)
    }

    pub fn bottom(self) -> i64 {
        i64::from(self.y) + i64::from(self.height)
    }

    pub fn area(self) -> u64 {
        u64::from(self.width).saturating_mul(u64::from(self.height))
    }

    pub fn center(self) -> PointPx {
        let cx = i64::from(self.x) + i64::from(self.width) / 2;
        let cy = i64::from(self.y) + i64::from(self.height) / 2;
        PointPx {
            x: cx.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
            y: cy.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        }
    }

    pub fn contains_point(self, pt: PointPx) -> bool {
        let px = i64::from(pt.x);
        let py = i64::from(pt.y);
        px >= self.left() && px < self.right() && py >= self.top() && py < self.bottom()
    }

    pub fn contains_rect(self, inner: Self) -> bool {
        inner.left() >= self.left()
            && inner.top() >= self.top()
            && inner.right() <= self.right()
            && inner.bottom() <= self.bottom()
    }

    pub fn inset_by(self, insets: EdgeInsets) -> BoundsResult<Self> {
        let horiz = u64::from(insets.left) + u64::from(insets.right);
        let vert = u64::from(insets.top) + u64::from(insets.bottom);
        if horiz >= u64::from(self.width) || vert >= u64::from(self.height) {
            return Err(BoundsError::InvalidGeometry(
                "内边距大于或等于矩形尺寸".to_string(),
            ));
        }
        let nx = i64::from(self.x) + i64::from(insets.left);
        let ny = i64::from(self.y) + i64::from(insets.top);
        let nw = self.width - insets.left - insets.right;
        let nh = self.height - insets.top - insets.bottom;
        Self::new(nx as i32, ny as i32, nw, nh)
    }

    pub fn intersection(self, other: Self) -> Option<Self> {
        let l = self.left().max(other.left());
        let t = self.top().max(other.top());
        let r = self.right().min(other.right());
        let b = self.bottom().min(other.bottom());
        if r <= l || b <= t {
            return None;
        }
        Some(Self {
            x: l as i32,
            y: t as i32,
            width: (r - l) as u32,
            height: (b - t) as u32,
        })
    }

    pub fn intersection_area(self, other: Self) -> u64 {
        self.intersection(other).map_or(0, Self::area)
    }

    pub fn overlap_ratio_bps(self, container: Self) -> u32 {
        let self_area = self.area();
        if self_area == 0 {
            return 0;
        }
        let inter = self.intersection_area(container);
        let ratio = (u128::from(inter) * u128::from(BPS_SCALE)) / u128::from(self_area);
        ratio.min(u128::from(BPS_SCALE)) as u32
    }

    pub fn union(self, other: Self) -> Self {
        let l = self.left().min(other.left());
        let t = self.top().min(other.top());
        let r = self.right().max(other.right());
        let b = self.bottom().max(other.bottom());
        Self {
            x: l as i32,
            y: t as i32,
            width: (r - l).min(i64::from(u32::MAX)) as u32,
            height: (b - t).min(i64::from(u32::MAX)) as u32,
        }
    }

    pub fn distance_to_point(self, pt: PointPx) -> u64 {
        let px = i64::from(pt.x);
        let py = i64::from(pt.y);
        let dx = if px < self.left() {
            self.left() - px
        } else if px > self.right() {
            px - self.right()
        } else {
            0
        };
        let dy = if py < self.top() {
            self.top() - py
        } else if py > self.bottom() {
            py - self.bottom()
        } else {
            0
        };
        dx.unsigned_abs().saturating_add(dy.unsigned_abs())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DpiScale {
    milli: u32,
}

impl DpiScale {
    pub fn from_milli(milli: u32) -> BoundsResult<Self> {
        if !(MIN_DPI_MILLI..=MAX_DPI_MILLI).contains(&milli) {
            return Err(BoundsError::InvalidScale(format!(
                "DPI 缩放比例必须在 {MIN_DPI_MILLI}..={MAX_DPI_MILLI} 千分比之间，实际={milli}"
            )));
        }
        Ok(Self { milli })
    }

    pub fn standard() -> Self {
        Self {
            milli: DEFAULT_DPI_MILLI,
        }
    }

    pub fn milli(self) -> u32 {
        self.milli
    }

    pub fn rescale_dim(self, value: u32, target: Self) -> u32 {
        if self.milli == target.milli {
            return value;
        }
        let numerator = u128::from(value) * u128::from(target.milli) + u128::from(self.milli / 2);
        let scaled = numerator / u128::from(self.milli);
        scaled.clamp(1, u128::from(u32::MAX)) as u32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorOrientation {
    Landscape,
    Portrait,
    LandscapeFlipped,
    PortraitFlipped,
}

impl MonitorOrientation {
    fn as_code(self) -> u8 {
        match self {
            Self::Landscape => 0,
            Self::Portrait => 1,
            Self::LandscapeFlipped => 2,
            Self::PortraitFlipped => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorDescriptor {
    pub id: MonitorId,
    pub name: String,
    pub is_primary: bool,
    pub bounds: RectPx,
    pub work_area: RectPx,
    pub scale: DpiScale,
    pub refresh_hz: u32,
    pub orientation: MonitorOrientation,
    pub connected: bool,
}

impl MonitorDescriptor {
    pub fn validate(&self) -> BoundsResult<()> {
        if self.name.trim().is_empty() {
            return Err(BoundsError::InvalidGeometry(
                "显示器名称不能为空".to_string(),
            ));
        }
        if !self.bounds.contains_rect(self.work_area) {
            return Err(BoundsError::InvalidGeometry(format!(
                "显示器 {} 的工作区必须完全位于物理边界内",
                self.id.0
            )));
        }
        if self.refresh_hz == 0 || self.refresh_hz > 1000 {
            return Err(BoundsError::InvalidGeometry(format!(
                "显示器 {} 的刷新率超出合理范围：{}",
                self.id.0, self.refresh_hz
            )));
        }
        Ok(())
    }

    fn hash_into(&self, mut hash: u64) -> u64 {
        hash = fnv1a_u64(hash, self.id.0);
        hash = fnv1a_str(hash, &self.name);
        hash = fnv1a_u32(hash, u32::from(self.is_primary));
        hash = fnv1a_i32(hash, self.bounds.x);
        hash = fnv1a_i32(hash, self.bounds.y);
        hash = fnv1a_u32(hash, self.bounds.width);
        hash = fnv1a_u32(hash, self.bounds.height);
        hash = fnv1a_i32(hash, self.work_area.x);
        hash = fnv1a_i32(hash, self.work_area.y);
        hash = fnv1a_u32(hash, self.work_area.width);
        hash = fnv1a_u32(hash, self.work_area.height);
        hash = fnv1a_u32(hash, self.scale.milli());
        hash = fnv1a_u32(hash, self.refresh_hz);
        hash = fnv1a_bytes(
            hash,
            &[self.orientation.as_code(), u8::from(self.connected)],
        );
        hash
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorTopology {
    monitors: BTreeMap<MonitorId, MonitorDescriptor>,
}

impl MonitorTopology {
    pub fn from_monitors(list: Vec<MonitorDescriptor>) -> BoundsResult<Self> {
        if list.is_empty() {
            return Err(BoundsError::EmptyMonitorSet);
        }
        let mut monitors = BTreeMap::new();
        let mut primary_count = 0usize;
        for m in list {
            m.validate()?;
            if m.connected && m.is_primary {
                primary_count += 1;
            }
            if monitors.contains_key(&m.id) {
                return Err(BoundsError::DuplicateMonitorId(m.id.0));
            }
            monitors.insert(m.id, m);
        }
        if !monitors.values().any(|m| m.connected) {
            return Err(BoundsError::EmptyMonitorSet);
        }
        if primary_count > 1 {
            return Err(BoundsError::InvalidGeometry(
                "同一拓扑中只能存在一个主显示器".to_string(),
            ));
        }
        Ok(Self { monitors })
    }

    pub fn get(&self, id: MonitorId) -> Option<&MonitorDescriptor> {
        self.monitors.get(&id)
    }

    pub fn connected_monitors(&self) -> Vec<&MonitorDescriptor> {
        self.monitors.values().filter(|m| m.connected).collect()
    }

    pub fn primary_monitor(&self) -> BoundsResult<&MonitorDescriptor> {
        if let Some(primary) = self.monitors.values().find(|m| m.connected && m.is_primary) {
            return Ok(primary);
        }
        self.monitors
            .values()
            .find(|m| m.connected)
            .ok_or(BoundsError::EmptyMonitorSet)
    }

    pub fn virtual_bounding_box(&self) -> BoundsResult<RectPx> {
        let mut iter = self.monitors.values().filter(|m| m.connected);
        let first = iter.next().ok_or(BoundsError::EmptyMonitorSet)?;
        let mut acc = first.bounds;
        for m in iter {
            acc = acc.union(m.bounds);
        }
        Ok(acc)
    }

    pub fn find_monitor_by_point(&self, pt: PointPx) -> Option<&MonitorDescriptor> {
        self.monitors
            .values()
            .find(|m| m.connected && m.bounds.contains_point(pt))
    }

    pub fn nearest_monitor_to_point(&self, pt: PointPx) -> BoundsResult<&MonitorDescriptor> {
        self.monitors
            .values()
            .filter(|m| m.connected)
            .min_by_key(|m| (m.work_area.distance_to_point(pt), !m.is_primary, m.id.0))
            .ok_or(BoundsError::EmptyMonitorSet)
    }

    pub fn best_monitor_for_rect(&self, rect: RectPx) -> BoundsResult<(&MonitorDescriptor, u32)> {
        let mut best: Option<(&MonitorDescriptor, u32)> = None;
        for m in self.monitors.values().filter(|m| m.connected) {
            let ratio = rect.overlap_ratio_bps(m.work_area);
            match best {
                None => best = Some((m, ratio)),
                Some((curr, curr_ratio)) => {
                    if ratio > curr_ratio
                        || (ratio == curr_ratio && m.is_primary && !curr.is_primary)
                        || (ratio == curr_ratio
                            && m.is_primary == curr.is_primary
                            && m.id.0 < curr.id.0)
                    {
                        best = Some((m, ratio));
                    }
                }
            }
        }
        best.ok_or(BoundsError::EmptyMonitorSet)
    }

    pub fn topology_fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for m in self.monitors.values().filter(|m| m.connected) {
            hash = m.hash_into(hash);
        }
        hash
    }

    pub fn connect_or_update(&mut self, mut desc: MonitorDescriptor) -> BoundsResult<()> {
        desc.validate()?;
        desc.connected = true;
        if desc.is_primary {
            for m in self.monitors.values_mut() {
                if m.id != desc.id {
                    m.is_primary = false;
                }
            }
        }
        self.monitors.insert(desc.id, desc);
        Ok(())
    }

    pub fn disconnect(&mut self, id: MonitorId) -> BoundsResult<()> {
        let connected_count = self.monitors.values().filter(|m| m.connected).count();
        let target = self
            .monitors
            .get(&id)
            .ok_or(BoundsError::MonitorNotFound(id.0))?;
        if !target.connected {
            return Ok(());
        }
        if connected_count <= 1 {
            return Err(BoundsError::EmptyMonitorSet);
        }
        let was_primary = target.is_primary;
        if let Some(m) = self.monitors.get_mut(&id) {
            m.connected = false;
            m.is_primary = false;
        }
        if was_primary && let Some(fallback) = self.monitors.values_mut().find(|m| m.connected) {
            fallback.is_primary = true;
        }
        Ok(())
    }

    pub fn set_primary(&mut self, id: MonitorId) -> BoundsResult<()> {
        let target = self
            .monitors
            .get(&id)
            .ok_or(BoundsError::MonitorNotFound(id.0))?;
        if !target.connected {
            return Err(BoundsError::MonitorNotFound(id.0));
        }
        for m in self.monitors.values_mut() {
            m.is_primary = m.id == id;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowCategory {
    Effect,
    Instrument,
    Analyzer,
    Mixer,
    Utility,
    Dialog,
}

impl WindowCategory {
    fn as_code(self) -> u8 {
        match self {
            Self::Effect => 0,
            Self::Instrument => 1,
            Self::Analyzer => 2,
            Self::Mixer => 3,
            Self::Utility => 4,
            Self::Dialog => 5,
        }
    }

    fn from_code(code: u8) -> BoundsResult<Self> {
        match code {
            0 => Ok(Self::Effect),
            1 => Ok(Self::Instrument),
            2 => Ok(Self::Analyzer),
            3 => Ok(Self::Mixer),
            4 => Ok(Self::Utility),
            5 => Ok(Self::Dialog),
            _ => Err(BoundsError::SnapshotCorrupted(format!(
                "未知的窗口分类编码：{code}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeCapability {
    Fixed,
    AspectLocked,
    Free,
}

impl ResizeCapability {
    fn as_code(self) -> u8 {
        match self {
            Self::Fixed => 0,
            Self::AspectLocked => 1,
            Self::Free => 2,
        }
    }

    fn from_code(code: u8) -> BoundsResult<Self> {
        match code {
            0 => Ok(Self::Fixed),
            1 => Ok(Self::AspectLocked),
            2 => Ok(Self::Free),
            _ => Err(BoundsError::SnapshotCorrupted(format!(
                "未知的缩放模式编码：{code}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowPinMode {
    Floating,
    AlwaysOnTop,
    DockedFallback,
}

impl WindowPinMode {
    fn as_code(self) -> u8 {
        match self {
            Self::Floating => 0,
            Self::AlwaysOnTop => 1,
            Self::DockedFallback => 2,
        }
    }

    fn from_code(code: u8) -> BoundsResult<Self> {
        match code {
            0 => Ok(Self::Floating),
            1 => Ok(Self::AlwaysOnTop),
            2 => Ok(Self::DockedFallback),
            _ => Err(BoundsError::SnapshotCorrupted(format!(
                "未知的窗口固定模式编码：{code}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowConstraints {
    pub min_size: SizePx,
    pub max_size: Option<SizePx>,
    pub aspect_num: u32,
    pub aspect_den: u32,
    pub resize_cap: ResizeCapability,
    pub title_bar_height: u32,
    pub min_visible_width: u32,
    pub min_visible_height: u32,
}

impl WindowConstraints {
    pub fn validate(&self) -> BoundsResult<()> {
        if self.min_size.width == 0 || self.min_size.height == 0 {
            return Err(BoundsError::InvalidGeometry(
                "窗口最小尺寸必须大于零".to_string(),
            ));
        }
        if let Some(max_s) = self.max_size
            && (max_s.width < self.min_size.width || max_s.height < self.min_size.height)
        {
            return Err(BoundsError::InvalidGeometry(
                "窗口最大尺寸不能小于最小尺寸".to_string(),
            ));
        }
        if self.resize_cap == ResizeCapability::AspectLocked
            && (self.aspect_num == 0 || self.aspect_den == 0)
        {
            return Err(BoundsError::InvalidGeometry(
                "锁定宽高比时分子与分母必须大于零".to_string(),
            ));
        }
        if self.title_bar_height == 0 {
            return Err(BoundsError::InvalidGeometry(
                "窗口标题栏高度必须大于零".to_string(),
            ));
        }
        if self.min_visible_width == 0 || self.min_visible_height == 0 {
            return Err(BoundsError::InvalidGeometry(
                "窗口最小可见抓取区域必须大于零".to_string(),
            ));
        }
        Ok(())
    }

    pub fn enforce_aspect(self, mut width: u32, mut height: u32) -> (u32, u32) {
        if self.resize_cap != ResizeCapability::AspectLocked
            || self.aspect_num == 0
            || self.aspect_den == 0
        {
            return (width, height);
        }
        let target_h = (u128::from(width) * u128::from(self.aspect_den)
            + u128::from(self.aspect_num / 2))
            / u128::from(self.aspect_num);
        if target_h <= u128::from(height) {
            height = target_h.max(1) as u32;
        } else {
            let target_w = (u128::from(height) * u128::from(self.aspect_num)
                + u128::from(self.aspect_den / 2))
                / u128::from(self.aspect_den);
            width = target_w.max(1) as u32;
        }
        (width, height)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FloatingWindowState {
    pub id: WindowId,
    pub plugin_slot: PluginSlotId,
    pub title: String,
    pub category: WindowCategory,
    pub rect: RectPx,
    pub constraints: WindowConstraints,
    pub preferred_monitor: Option<MonitorId>,
    pub last_monitor: MonitorId,
    pub pin_mode: WindowPinMode,
    pub visible: bool,
    pub z_order: u32,
    pub dpi_scale: DpiScale,
    pub is_minimized: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClampPolicy {
    pub edge_margin_px: u32,
    pub min_title_bar_visible_px: u32,
    pub min_grab_width_px: u32,
    pub min_overlap_ratio_bps: u32,
    pub allow_shrink_to_work_area: bool,
    pub allow_cross_monitor_span: bool,
    pub snap_threshold_px: u32,
    pub cascade_step_x: i32,
    pub cascade_step_y: i32,
    pub restore_on_reconnect: bool,
    pub max_windows: usize,
}

impl ClampPolicy {
    pub fn recommended() -> Self {
        Self {
            edge_margin_px: 8,
            min_title_bar_visible_px: 24,
            min_grab_width_px: 96,
            min_overlap_ratio_bps: 2500,
            allow_shrink_to_work_area: true,
            allow_cross_monitor_span: false,
            snap_threshold_px: 12,
            cascade_step_x: 32,
            cascade_step_y: 36,
            restore_on_reconnect: true,
            max_windows: 256,
        }
    }

    pub fn validate(&self) -> BoundsResult<()> {
        if self.min_title_bar_visible_px == 0 {
            return Err(BoundsError::PolicyInvalid(
                "最小可见标题栏高度必须大于零".to_string(),
            ));
        }
        if self.min_grab_width_px == 0 {
            return Err(BoundsError::PolicyInvalid(
                "最小可抓取宽度必须大于零".to_string(),
            ));
        }
        if self.min_overlap_ratio_bps > BPS_SCALE {
            return Err(BoundsError::PolicyInvalid(
                "最小重叠比例不能超过一万基点".to_string(),
            ));
        }
        if self.cascade_step_x <= 0 || self.cascade_step_y <= 0 {
            return Err(BoundsError::PolicyInvalid(
                "层叠偏移步长必须为正数".to_string(),
            ));
        }
        if self.max_windows == 0 {
            return Err(BoundsError::PolicyInvalid(
                "最大窗口数量必须大于零".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClampAdjustmentReason {
    MovedIntoWorkArea,
    TitleBarRecovered,
    ShrunkToFitMonitor,
    ExpandedToMinSize,
    AspectRatioEnforced,
    MigratedDpiScale,
    EvacuatedFromDisconnectedMonitor,
    SnappedToEdge,
    CascadeSeparated,
    RestoredFromSnapshot,
    FallbackToPrimary,
}

impl ClampAdjustmentReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MovedIntoWorkArea => "移回工作区",
            Self::TitleBarRecovered => "恢复标题栏可见",
            Self::ShrunkToFitMonitor => "缩小以适应显示器",
            Self::ExpandedToMinSize => "放大至最小尺寸",
            Self::AspectRatioEnforced => "校正锁定宽高比",
            Self::MigratedDpiScale => "迁移缩放比例",
            Self::EvacuatedFromDisconnectedMonitor => "从断开显示器迁出",
            Self::SnappedToEdge => "边缘磁吸对齐",
            Self::CascadeSeparated => "层叠避让重排",
            Self::RestoredFromSnapshot => "从拓扑快照恢复",
            Self::FallbackToPrimary => "回退至主显示器",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClampOutcome {
    pub window_id: WindowId,
    pub previous_rect: RectPx,
    pub next_rect: RectPx,
    pub previous_monitor: MonitorId,
    pub next_monitor: MonitorId,
    pub previous_scale: DpiScale,
    pub next_scale: DpiScale,
    pub reasons: Vec<ClampAdjustmentReason>,
    pub changed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotplugEvent {
    MonitorConnected(MonitorDescriptor),
    MonitorDisconnected(MonitorId),
    WorkAreaChanged {
        id: MonitorId,
        work_area: RectPx,
    },
    ScaleChanged {
        id: MonitorId,
        scale: DpiScale,
    },
    PrimaryChanged(MonitorId),
    BoundsChanged {
        id: MonitorId,
        bounds: RectPx,
        work_area: RectPx,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReflowPlan {
    pub event_label: String,
    pub topology_checksum: u64,
    pub outcomes: Vec<ClampOutcome>,
    pub evacuated_count: usize,
    pub restored_count: usize,
    pub dpi_migrated_count: usize,
    pub moved_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedWindowPlacement {
    pub rect: RectPx,
    pub monitor_id: MonitorId,
    pub scale: DpiScale,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub sequence: u64,
    pub window_id: Option<WindowId>,
    pub monitor_id: Option<MonitorId>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthAuditReport {
    pub total_windows: usize,
    pub visible_windows: usize,
    pub out_of_bounds_windows: Vec<WindowId>,
    pub occluded_titlebars: Vec<WindowId>,
    pub dpi_mismatches: Vec<WindowId>,
    pub overlapping_titlebars: Vec<(WindowId, WindowId)>,
    pub duplicate_z_orders: Vec<u32>,
    pub summary: String,
}

impl HealthAuditReport {
    pub fn is_healthy(&self) -> bool {
        self.out_of_bounds_windows.is_empty()
            && self.occluded_titlebars.is_empty()
            && self.dpi_mismatches.is_empty()
            && self.overlapping_titlebars.is_empty()
            && self.duplicate_z_orders.is_empty()
    }
}

pub fn scale_rect_for_dpi(
    rect: RectPx,
    from_scale: DpiScale,
    to_scale: DpiScale,
    constraints: WindowConstraints,
) -> RectPx {
    if from_scale == to_scale {
        return rect;
    }
    let mut w = from_scale.rescale_dim(rect.width, to_scale);
    let mut h = from_scale.rescale_dim(rect.height, to_scale);
    if constraints.resize_cap == ResizeCapability::Fixed {
        w = constraints.min_size.width;
        h = constraints.min_size.height;
    } else {
        w = w.max(constraints.min_size.width);
        h = h.max(constraints.min_size.height);
        if let Some(max_s) = constraints.max_size {
            w = w.min(max_s.width);
            h = h.min(max_s.height);
        }
        let (aw, ah) = constraints.enforce_aspect(w, h);
        w = aw;
        h = ah;
    }
    let right_limit = (i64::from(i32::MAX) - i64::from(rect.x)).max(1) as u64;
    let bottom_limit = (i64::from(i32::MAX) - i64::from(rect.y)).max(1) as u64;
    w = w.min(right_limit.min(u64::from(u32::MAX)) as u32).max(1);
    h = h.min(bottom_limit.min(u64::from(u32::MAX)) as u32).max(1);
    RectPx {
        x: rect.x,
        y: rect.y,
        width: w,
        height: h,
    }
}

pub fn apply_magnetic_snap(rect: RectPx, work_area: RectPx, threshold_px: u32) -> (RectPx, bool) {
    if threshold_px == 0 {
        return (rect, false);
    }
    let t = i64::from(threshold_px);
    let mut nx = rect.left();
    let mut ny = rect.top();
    let mut snapped = false;

    if (nx - work_area.left()).abs() <= t {
        nx = work_area.left();
        snapped = true;
    } else if (rect.right() - work_area.right()).abs() <= t && rect.width <= work_area.width {
        nx = work_area.right() - i64::from(rect.width);
        snapped = true;
    }

    if (ny - work_area.top()).abs() <= t {
        ny = work_area.top();
        snapped = true;
    } else if (rect.bottom() - work_area.bottom()).abs() <= t && rect.height <= work_area.height {
        ny = work_area.bottom() - i64::from(rect.height);
        snapped = true;
    }

    let next = RectPx {
        x: nx as i32,
        y: ny as i32,
        width: rect.width,
        height: rect.height,
    };
    (next, snapped && next != rect)
}

pub fn clamp_rect_to_work_area(
    rect: RectPx,
    work_area: RectPx,
    constraints: WindowConstraints,
    policy: &ClampPolicy,
) -> (RectPx, Vec<ClampAdjustmentReason>) {
    let mut reasons = Vec::new();
    let mut w = rect.width;
    let mut h = rect.height;

    let safe_area = match work_area.inset_by(EdgeInsets::uniform(policy.edge_margin_px)) {
        Ok(r) => r,
        Err(_) => work_area,
    };

    if w < constraints.min_size.width || h < constraints.min_size.height {
        w = w.max(constraints.min_size.width);
        h = h.max(constraints.min_size.height);
        reasons.push(ClampAdjustmentReason::ExpandedToMinSize);
    }

    if let Some(max_s) = constraints.max_size {
        w = w.min(max_s.width);
        h = h.min(max_s.height);
    }

    if policy.allow_shrink_to_work_area && constraints.resize_cap != ResizeCapability::Fixed {
        let max_w = safe_area
            .width
            .max(constraints.min_visible_width.min(safe_area.width));
        let max_h = safe_area
            .height
            .max(constraints.min_visible_height.min(safe_area.height));
        if w > max_w || h > max_h {
            w = w.min(max_w);
            h = h.min(max_h);
            if constraints.resize_cap == ResizeCapability::AspectLocked {
                let (aw, ah) = constraints.enforce_aspect(w, h);
                w = aw;
                h = ah;
                reasons.push(ClampAdjustmentReason::AspectRatioEnforced);
            }
            reasons.push(ClampAdjustmentReason::ShrunkToFitMonitor);
        }
    } else if constraints.resize_cap == ResizeCapability::AspectLocked {
        let (aw, ah) = constraints.enforce_aspect(w, h);
        if aw != w || ah != h {
            w = aw;
            h = ah;
            reasons.push(ClampAdjustmentReason::AspectRatioEnforced);
        }
    }

    w = w.max(1);
    h = h.max(1);

    let mut nx = rect.left();
    let mut ny = rect.top();
    let min_vis_y = policy
        .min_title_bar_visible_px
        .min(constraints.title_bar_height)
        .min(safe_area.height);
    let min_vis_x = policy.min_grab_width_px.min(w).min(safe_area.width);

    if w <= safe_area.width {
        if nx < safe_area.left() {
            nx = safe_area.left();
            reasons.push(ClampAdjustmentReason::MovedIntoWorkArea);
        } else if nx + i64::from(w) > safe_area.right() {
            nx = safe_area.right() - i64::from(w);
            reasons.push(ClampAdjustmentReason::MovedIntoWorkArea);
        }
    } else {
        let min_x = safe_area.left() - i64::from(w) + i64::from(min_vis_x);
        let max_x = safe_area.right() - i64::from(min_vis_x);
        if nx < min_x {
            nx = min_x;
            reasons.push(ClampAdjustmentReason::MovedIntoWorkArea);
        } else if nx > max_x {
            nx = max_x;
            reasons.push(ClampAdjustmentReason::MovedIntoWorkArea);
        }
    }

    if ny < safe_area.top() {
        ny = safe_area.top();
        reasons.push(ClampAdjustmentReason::TitleBarRecovered);
    } else if h <= safe_area.height {
        if ny + i64::from(h) > safe_area.bottom() {
            ny = safe_area.bottom() - i64::from(h);
            reasons.push(ClampAdjustmentReason::MovedIntoWorkArea);
        }
    } else {
        let max_y = safe_area.bottom() - i64::from(min_vis_y);
        if ny > max_y {
            ny = max_y;
            reasons.push(ClampAdjustmentReason::TitleBarRecovered);
        }
    }

    let mut next = RectPx {
        x: nx.clamp(i64::from(i32::MIN), i64::from(i32::MAX) - i64::from(w)) as i32,
        y: ny.clamp(i64::from(i32::MIN), i64::from(i32::MAX) - i64::from(h)) as i32,
        width: w,
        height: h,
    };

    let (snapped_rect, did_snap) = apply_magnetic_snap(next, safe_area, policy.snap_threshold_px);
    if did_snap {
        next = snapped_rect;
        reasons.push(ClampAdjustmentReason::SnappedToEdge);
    }

    reasons.sort();
    reasons.dedup();
    (next, reasons)
}

fn title_bar_rect(rect: RectPx, title_bar_height: u32) -> RectPx {
    RectPx {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: title_bar_height.min(rect.height).max(1),
    }
}

pub struct WindowBoundsManager {
    topology: MonitorTopology,
    windows: BTreeMap<WindowId, FloatingWindowState>,
    policy: ClampPolicy,
    snapshots: BTreeMap<u64, BTreeMap<WindowId, SavedWindowPlacement>>,
    audit_log: Vec<AuditEntry>,
    next_audit_seq: u64,
}

impl WindowBoundsManager {
    pub fn new(topology: MonitorTopology, policy: ClampPolicy) -> BoundsResult<Self> {
        policy.validate()?;
        Ok(Self {
            topology,
            windows: BTreeMap::new(),
            policy,
            snapshots: BTreeMap::new(),
            audit_log: Vec::new(),
            next_audit_seq: 1,
        })
    }

    pub fn topology(&self) -> &MonitorTopology {
        &self.topology
    }

    pub fn policy(&self) -> &ClampPolicy {
        &self.policy
    }

    pub fn windows(&self) -> &BTreeMap<WindowId, FloatingWindowState> {
        &self.windows
    }

    pub fn audit_log(&self) -> &[AuditEntry] {
        &self.audit_log
    }

    fn record_audit(
        &mut self,
        window_id: Option<WindowId>,
        monitor_id: Option<MonitorId>,
        message: String,
    ) {
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push(AuditEntry {
            sequence: seq,
            window_id,
            monitor_id,
            message,
        });
    }

    pub fn register_window(&mut self, mut win: FloatingWindowState) -> BoundsResult<ClampOutcome> {
        if self.windows.len() >= self.policy.max_windows {
            return Err(BoundsError::LimitExceeded(format!(
                "浮动插件窗口数量已达上限：{}",
                self.policy.max_windows
            )));
        }
        if self.windows.contains_key(&win.id) {
            return Err(BoundsError::DuplicateWindowId(win.id.0));
        }
        win.constraints.validate()?;
        let outcome = self.clamp_single_window(&mut win, false)?;
        let win_id = win.id;
        let mon_id = win.last_monitor;
        self.windows.insert(win_id, win);
        self.record_audit(
            Some(win_id),
            Some(mon_id),
            format!("注册插件窗口 {} 并完成初始边界钳位", win_id.0),
        );
        Ok(outcome)
    }

    pub fn unregister_window(&mut self, id: WindowId) -> BoundsResult<FloatingWindowState> {
        let removed = self
            .windows
            .remove(&id)
            .ok_or(BoundsError::WindowNotFound(id.0))?;
        self.record_audit(
            Some(id),
            Some(removed.last_monitor),
            format!("注销插件窗口 {}", id.0),
        );
        Ok(removed)
    }

    pub fn move_window(&mut self, id: WindowId, new_rect: RectPx) -> BoundsResult<ClampOutcome> {
        let mut win = self
            .windows
            .get(&id)
            .cloned()
            .ok_or(BoundsError::WindowNotFound(id.0))?;
        win.rect = new_rect;
        let outcome = self.clamp_single_window(&mut win, false)?;
        self.windows.insert(id, win);
        Ok(outcome)
    }

    fn choose_monitor_for_window(
        &self,
        win: &FloatingWindowState,
    ) -> BoundsResult<(MonitorId, Vec<ClampAdjustmentReason>)> {
        let mut extra = Vec::new();
        let (best, overlap_bps) = self.topology.best_monitor_for_rect(win.rect)?;
        if overlap_bps >= self.policy.min_overlap_ratio_bps {
            return Ok((best.id, extra));
        }
        if let Some(last) = self.topology.get(win.last_monitor)
            && last.connected
        {
            return Ok((last.id, extra));
        }
        if let Some(pref) = win.preferred_monitor
            && let Some(pref_mon) = self.topology.get(pref)
            && pref_mon.connected
        {
            extra.push(ClampAdjustmentReason::EvacuatedFromDisconnectedMonitor);
            return Ok((pref_mon.id, extra));
        }
        if self
            .topology
            .get(win.last_monitor)
            .is_some_and(|m| !m.connected)
        {
            extra.push(ClampAdjustmentReason::EvacuatedFromDisconnectedMonitor);
        }
        if overlap_bps == 0 {
            let primary = self.topology.primary_monitor()?;
            extra.push(ClampAdjustmentReason::FallbackToPrimary);
            return Ok((primary.id, extra));
        }
        let nearest = self.topology.nearest_monitor_to_point(win.rect.center())?;
        Ok((nearest.id, extra))
    }

    fn clamp_single_window(
        &self,
        win: &mut FloatingWindowState,
        is_restore: bool,
    ) -> BoundsResult<ClampOutcome> {
        let prev_rect = win.rect;
        let prev_mon = win.last_monitor;
        let prev_scale = win.dpi_scale;

        let (target_mon_id, mut reasons) = self.choose_monitor_for_window(win)?;
        if is_restore {
            reasons.push(ClampAdjustmentReason::RestoredFromSnapshot);
        }
        let target_mon = self
            .topology
            .get(target_mon_id)
            .ok_or(BoundsError::MonitorNotFound(target_mon_id.0))?;

        let mut working_rect = win.rect;
        if win.dpi_scale != target_mon.scale {
            working_rect = scale_rect_for_dpi(
                working_rect,
                win.dpi_scale,
                target_mon.scale,
                win.constraints,
            );
            win.dpi_scale = target_mon.scale;
            reasons.push(ClampAdjustmentReason::MigratedDpiScale);
        }

        let (clamped_rect, mut clamp_reasons) = if self.policy.allow_cross_monitor_span {
            let vbox = self.topology.virtual_bounding_box()?;
            clamp_rect_to_work_area(working_rect, vbox, win.constraints, &self.policy)
        } else {
            clamp_rect_to_work_area(
                working_rect,
                target_mon.work_area,
                win.constraints,
                &self.policy,
            )
        };
        reasons.append(&mut clamp_reasons);
        reasons.sort();
        reasons.dedup();

        win.rect = clamped_rect;
        win.last_monitor = target_mon_id;

        let changed =
            prev_rect != win.rect || prev_mon != win.last_monitor || prev_scale != win.dpi_scale;
        Ok(ClampOutcome {
            window_id: win.id,
            previous_rect: prev_rect,
            next_rect: win.rect,
            previous_monitor: prev_mon,
            next_monitor: win.last_monitor,
            previous_scale: prev_scale,
            next_scale: win.dpi_scale,
            reasons,
            changed,
        })
    }

    pub fn save_layout_snapshot(&mut self) -> u64 {
        let fp = self.topology.topology_fingerprint();
        let mut placements = BTreeMap::new();
        for (id, win) in &self.windows {
            placements.insert(
                *id,
                SavedWindowPlacement {
                    rect: win.rect,
                    monitor_id: win.last_monitor,
                    scale: win.dpi_scale,
                },
            );
        }
        self.snapshots.insert(fp, placements);
        self.record_audit(
            None,
            None,
            format!("保存拓扑快照 {:016x}（窗口数={}）", fp, self.windows.len()),
        );
        fp
    }

    pub fn restore_layout_snapshot(&mut self, fingerprint: u64) -> BoundsResult<Vec<ClampOutcome>> {
        let saved = self
            .snapshots
            .get(&fingerprint)
            .cloned()
            .ok_or(BoundsError::SnapshotNotFound(fingerprint))?;
        let mut outcomes = Vec::new();
        let ids: Vec<WindowId> = self.windows.keys().copied().collect();
        for id in ids {
            if let Some(placement) = saved.get(&id)
                && let Some(mut win) = self.windows.get(&id).cloned()
            {
                if self
                    .topology
                    .get(placement.monitor_id)
                    .is_some_and(|m| m.connected)
                {
                    win.rect = placement.rect;
                    win.last_monitor = placement.monitor_id;
                    win.dpi_scale = placement.scale;
                    let outcome = self.clamp_single_window(&mut win, true)?;
                    self.windows.insert(id, win);
                    outcomes.push(outcome);
                }
            }
        }
        self.record_audit(
            None,
            None,
            format!(
                "从拓扑快照 {:016x} 恢复 {} 个窗口",
                fingerprint,
                outcomes.len()
            ),
        );
        Ok(outcomes)
    }

    pub fn clamp_all(&mut self) -> BoundsResult<Vec<ClampOutcome>> {
        let ids: Vec<WindowId> = self.windows.keys().copied().collect();
        let mut outcomes = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(mut win) = self.windows.get(&id).cloned() {
                let outcome = self.clamp_single_window(&mut win, false)?;
                self.windows.insert(id, win);
                outcomes.push(outcome);
            }
        }
        Ok(outcomes)
    }

    pub fn apply_hotplug_event(&mut self, event: HotplugEvent) -> BoundsResult<ReflowPlan> {
        let mut restored_count = 0usize;
        let event_label = match event {
            HotplugEvent::MonitorConnected(desc) => {
                let id = desc.id;
                let name = desc.name.clone();
                self.topology.connect_or_update(desc)?;
                format!("显示器已连接：{name}（编号 {}）", id.0)
            }
            HotplugEvent::MonitorDisconnected(id) => {
                self.save_layout_snapshot();
                self.topology.disconnect(id)?;
                format!("显示器已断开：编号 {}", id.0)
            }
            HotplugEvent::WorkAreaChanged { id, work_area } => {
                let mon = self
                    .topology
                    .get(id)
                    .cloned()
                    .ok_or(BoundsError::MonitorNotFound(id.0))?;
                let mut updated = mon;
                updated.work_area = work_area;
                updated.validate()?;
                self.topology.connect_or_update(updated)?;
                format!("显示器工作区变更：编号 {}", id.0)
            }
            HotplugEvent::ScaleChanged { id, scale } => {
                let mon = self
                    .topology
                    .get(id)
                    .cloned()
                    .ok_or(BoundsError::MonitorNotFound(id.0))?;
                let mut updated = mon;
                updated.scale = scale;
                updated.validate()?;
                self.topology.connect_or_update(updated)?;
                format!("显示器缩放变更：编号 {} -> {}‰", id.0, scale.milli())
            }
            HotplugEvent::PrimaryChanged(id) => {
                self.topology.set_primary(id)?;
                format!("主显示器切换：编号 {}", id.0)
            }
            HotplugEvent::BoundsChanged {
                id,
                bounds,
                work_area,
            } => {
                let mon = self
                    .topology
                    .get(id)
                    .cloned()
                    .ok_or(BoundsError::MonitorNotFound(id.0))?;
                let mut updated = mon;
                updated.bounds = bounds;
                updated.work_area = work_area;
                updated.validate()?;
                self.topology.connect_or_update(updated)?;
                format!("显示器几何边界变更：编号 {}", id.0)
            }
        };

        let fp = self.topology.topology_fingerprint();
        let outcomes = if self.policy.restore_on_reconnect && self.snapshots.contains_key(&fp) {
            let r = self.restore_layout_snapshot(fp)?;
            restored_count = r.len();
            r
        } else {
            self.clamp_all()?
        };

        let evacuated_count = outcomes
            .iter()
            .filter(|o| {
                o.reasons
                    .contains(&ClampAdjustmentReason::EvacuatedFromDisconnectedMonitor)
            })
            .count();
        let dpi_migrated_count = outcomes
            .iter()
            .filter(|o| o.reasons.contains(&ClampAdjustmentReason::MigratedDpiScale))
            .count();
        let moved_count = outcomes.iter().filter(|o| o.changed).count();

        self.record_audit(None, None, event_label.clone());

        Ok(ReflowPlan {
            event_label,
            topology_checksum: fp,
            outcomes,
            evacuated_count,
            restored_count,
            dpi_migrated_count,
            moved_count,
        })
    }

    pub fn cascade_windows_on_monitor(
        &mut self,
        monitor_id: MonitorId,
    ) -> BoundsResult<Vec<ClampOutcome>> {
        let mon = self
            .topology
            .get(monitor_id)
            .cloned()
            .ok_or(BoundsError::MonitorNotFound(monitor_id.0))?;
        if !mon.connected {
            return Err(BoundsError::MonitorNotFound(monitor_id.0));
        }
        let safe = match mon
            .work_area
            .inset_by(EdgeInsets::uniform(self.policy.edge_margin_px))
        {
            Ok(r) => r,
            Err(_) => mon.work_area,
        };
        let ids: Vec<WindowId> = self
            .windows
            .values()
            .filter(|w| w.visible && !w.is_minimized && w.last_monitor == monitor_id)
            .map(|w| w.id)
            .collect();
        let mut outcomes = Vec::with_capacity(ids.len());
        let mut step = 0i32;
        for id in ids {
            if let Some(mut win) = self.windows.get(&id).cloned() {
                let prev_rect = win.rect;
                let prev_mon = win.last_monitor;
                let prev_scale = win.dpi_scale;
                let ox = i64::from(safe.x)
                    + (i64::from(step) * i64::from(self.policy.cascade_step_x))
                        % i64::from((safe.width / 2).max(1));
                let oy = i64::from(safe.y)
                    + (i64::from(step) * i64::from(self.policy.cascade_step_y))
                        % i64::from((safe.height / 2).max(1));
                let target_rect = RectPx {
                    x: ox as i32,
                    y: oy as i32,
                    width: win.rect.width,
                    height: win.rect.height,
                };
                let (clamped, mut reasons) = clamp_rect_to_work_area(
                    target_rect,
                    mon.work_area,
                    win.constraints,
                    &self.policy,
                );
                if clamped != prev_rect {
                    reasons.push(ClampAdjustmentReason::CascadeSeparated);
                }
                reasons.sort();
                reasons.dedup();
                win.rect = clamped;
                win.z_order = (step as u32).saturating_add(1);
                let changed = win.rect != prev_rect;
                self.windows.insert(id, win);
                outcomes.push(ClampOutcome {
                    window_id: id,
                    previous_rect: prev_rect,
                    next_rect: clamped,
                    previous_monitor: prev_mon,
                    next_monitor: monitor_id,
                    previous_scale: prev_scale,
                    next_scale: mon.scale,
                    reasons,
                    changed,
                });
                step = step.saturating_add(1);
            }
        }
        Ok(outcomes)
    }

    pub fn run_health_audit(&self) -> HealthAuditReport {
        let mut out_of_bounds_windows = Vec::new();
        let mut occluded_titlebars = Vec::new();
        let mut dpi_mismatches = Vec::new();
        let mut overlapping_titlebars = Vec::new();
        let mut z_seen = BTreeSet::new();
        let mut dup_z = BTreeSet::new();

        let visible_list: Vec<&FloatingWindowState> = self
            .windows
            .values()
            .filter(|w| w.visible && !w.is_minimized)
            .collect();

        for win in &visible_list {
            if !z_seen.insert(win.z_order) {
                dup_z.insert(win.z_order);
            }
            if let Some(mon) = self.topology.get(win.last_monitor)
                && mon.connected
            {
                if win.dpi_scale != mon.scale {
                    dpi_mismatches.push(win.id);
                }
                let tb = title_bar_rect(win.rect, win.constraints.title_bar_height);
                if tb.intersection_area(mon.work_area) == 0 {
                    occluded_titlebars.push(win.id);
                }
                if !self.policy.allow_cross_monitor_span
                    && !mon.work_area.contains_rect(win.rect)
                    && win.rect.width <= mon.work_area.width
                    && win.rect.height <= mon.work_area.height
                {
                    out_of_bounds_windows.push(win.id);
                }
            } else {
                out_of_bounds_windows.push(win.id);
                occluded_titlebars.push(win.id);
            }
        }

        for i in 0..visible_list.len() {
            for j in (i + 1)..visible_list.len() {
                let a = visible_list[i];
                let b = visible_list[j];
                if a.last_monitor != b.last_monitor {
                    continue;
                }
                let tba = title_bar_rect(a.rect, a.constraints.title_bar_height);
                let tbb = title_bar_rect(b.rect, b.constraints.title_bar_height);
                if tba.intersection_area(tbb) > 0 {
                    overlapping_titlebars.push((a.id, b.id));
                }
            }
        }

        let duplicate_z_orders: Vec<u32> = dup_z.into_iter().collect();
        let summary = if out_of_bounds_windows.is_empty()
            && occluded_titlebars.is_empty()
            && dpi_mismatches.is_empty()
            && overlapping_titlebars.is_empty()
            && duplicate_z_orders.is_empty()
        {
            format!("布局健康检查通过：共 {} 个可见插件窗口", visible_list.len())
        } else {
            format!(
                "布局存在告警：越界={}，标题栏遮挡={}，缩放失配={}，标题栏重叠={}，层级冲突={}",
                out_of_bounds_windows.len(),
                occluded_titlebars.len(),
                dpi_mismatches.len(),
                overlapping_titlebars.len(),
                duplicate_z_orders.len()
            )
        };

        HealthAuditReport {
            total_windows: self.windows.len(),
            visible_windows: visible_list.len(),
            out_of_bounds_windows,
            occluded_titlebars,
            dpi_mismatches,
            overlapping_titlebars,
            duplicate_z_orders,
            summary,
        }
    }

    pub fn layout_checksum(&self) -> u64 {
        let mut hash = self.topology.topology_fingerprint();
        for win in self.windows.values() {
            hash = fnv1a_u64(hash, win.id.0);
            hash = fnv1a_u64(hash, win.plugin_slot.0);
            hash = fnv1a_str(hash, &win.title);
            hash = fnv1a_bytes(
                hash,
                &[
                    win.category.as_code(),
                    win.constraints.resize_cap.as_code(),
                    win.pin_mode.as_code(),
                    u8::from(win.visible),
                    u8::from(win.is_minimized),
                ],
            );
            hash = fnv1a_i32(hash, win.rect.x);
            hash = fnv1a_i32(hash, win.rect.y);
            hash = fnv1a_u32(hash, win.rect.width);
            hash = fnv1a_u32(hash, win.rect.height);
            hash = fnv1a_u64(hash, win.last_monitor.0);
            hash = fnv1a_u32(hash, win.dpi_scale.milli());
            hash = fnv1a_u32(hash, win.z_order);
        }
        hash
    }

    pub fn encode_windows_manifest(&self) -> String {
        let mut lines = Vec::new();
        let mut body_hash = FNV_OFFSET_BASIS;
        for win in self.windows.values() {
            let safe_title = win.title.replace('|', " ").replace('\n', " ");
            let pref = win.preferred_monitor.map_or(0u64, |m| m.0);
            let max_w = win.constraints.max_size.map_or(0u32, |s| s.width);
            let max_h = win.constraints.max_size.map_or(0u32, |s| s.height);
            let line = format!(
                "WIN|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                win.id.0,
                win.plugin_slot.0,
                safe_title,
                win.category.as_code(),
                win.rect.x,
                win.rect.y,
                win.rect.width,
                win.rect.height,
                win.constraints.min_size.width,
                win.constraints.min_size.height,
                max_w,
                max_h,
                win.constraints.aspect_num,
                win.constraints.aspect_den,
                win.constraints.resize_cap.as_code(),
                win.constraints.title_bar_height,
                win.constraints.min_visible_width,
                win.constraints.min_visible_height,
                pref,
                win.last_monitor.0,
                win.pin_mode.as_code(),
                format!(
                    "{}|{}|{}|{}",
                    u8::from(win.visible),
                    win.z_order,
                    win.dpi_scale.milli(),
                    u8::from(win.is_minimized)
                )
            );
            body_hash = fnv1a_str(body_hash, &line);
            lines.push(line);
        }
        let mut out = format!("BOUND_MANIFEST_V1|{body_hash:016x}|{}\n", lines.len());
        for line in lines {
            out.push_str(&line);
            out.push('\n');
        }
        out
    }

    pub fn decode_windows_manifest(input: &str) -> BoundsResult<Vec<FloatingWindowState>> {
        let mut lines = input.lines();
        let header = lines
            .next()
            .ok_or_else(|| BoundsError::SnapshotCorrupted("清单内容为空".to_string()))?;
        let header_parts: Vec<&str> = header.split('|').collect();
        if header_parts.len() != 3 || header_parts[0] != "BOUND_MANIFEST_V1" {
            return Err(BoundsError::SnapshotCorrupted("清单头格式无效".to_string()));
        }
        let stored_hash = u64::from_str_radix(header_parts[1], 16)
            .map_err(|_| BoundsError::SnapshotCorrupted("清单校验和格式无效".to_string()))?;
        let declared_count: usize = header_parts[2]
            .parse()
            .map_err(|_| BoundsError::SnapshotCorrupted("清单条数格式无效".to_string()))?;

        let mut actual_hash = FNV_OFFSET_BASIS;
        let mut result = Vec::with_capacity(declared_count);
        for line in lines {
            if line.is_empty() {
                continue;
            }
            actual_hash = fnv1a_str(actual_hash, line);
            let p: Vec<&str> = line.split('|').collect();
            if p.len() != 26 || p[0] != "WIN" {
                return Err(BoundsError::SnapshotCorrupted(
                    "窗口记录字段数量错误".to_string(),
                ));
            }
            let parse_u64 = |idx: usize| -> BoundsResult<u64> {
                p[idx]
                    .parse()
                    .map_err(|_| BoundsError::SnapshotCorrupted(format!("字段 {idx} 整数解析失败")))
            };
            let parse_u32 = |idx: usize| -> BoundsResult<u32> {
                p[idx].parse().map_err(|_| {
                    BoundsError::SnapshotCorrupted(format!("字段 {idx} 无符号整数解析失败"))
                })
            };
            let parse_i32 = |idx: usize| -> BoundsResult<i32> {
                p[idx].parse().map_err(|_| {
                    BoundsError::SnapshotCorrupted(format!("字段 {idx} 有符号整数解析失败"))
                })
            };
            let parse_u8 = |idx: usize| -> BoundsResult<u8> {
                p[idx].parse().map_err(|_| {
                    BoundsError::SnapshotCorrupted(format!("字段 {idx} 字节编码解析失败"))
                })
            };

            let id = WindowId(parse_u64(1)?);
            let plugin_slot = PluginSlotId(parse_u64(2)?);
            let title = p[3].to_string();
            let category = WindowCategory::from_code(parse_u8(4)?)?;
            let rect = RectPx::new(parse_i32(5)?, parse_i32(6)?, parse_u32(7)?, parse_u32(8)?)?;
            let min_size = SizePx::new(parse_u32(9)?, parse_u32(10)?)?;
            let max_w = parse_u32(11)?;
            let max_h = parse_u32(12)?;
            let max_size = if max_w > 0 && max_h > 0 {
                Some(SizePx::new(max_w, max_h)?)
            } else {
                None
            };
            let constraints = WindowConstraints {
                min_size,
                max_size,
                aspect_num: parse_u32(13)?,
                aspect_den: parse_u32(14)?,
                resize_cap: ResizeCapability::from_code(parse_u8(15)?)?,
                title_bar_height: parse_u32(16)?,
                min_visible_width: parse_u32(17)?,
                min_visible_height: parse_u32(18)?,
            };
            constraints.validate()?;
            let pref_raw = parse_u64(19)?;
            let preferred_monitor = if pref_raw > 0 {
                Some(MonitorId(pref_raw))
            } else {
                None
            };
            let last_monitor = MonitorId(parse_u64(20)?);
            let pin_mode = WindowPinMode::from_code(parse_u8(21)?)?;
            let visible = parse_u8(22)? != 0;
            let z_order = parse_u32(23)?;
            let dpi_scale = DpiScale::from_milli(parse_u32(24)?)?;
            let is_minimized = parse_u8(25)? != 0;
            result.push(FloatingWindowState {
                id,
                plugin_slot,
                title,
                category,
                rect,
                constraints,
                preferred_monitor,
                last_monitor,
                pin_mode,
                visible,
                z_order,
                dpi_scale,
                is_minimized,
            });
        }

        if result.len() != declared_count {
            return Err(BoundsError::SnapshotCorrupted(format!(
                "窗口记录数量不匹配：声明={declared_count}，实际={}",
                result.len()
            )));
        }
        if actual_hash != stored_hash {
            return Err(BoundsError::ChecksumMismatch {
                actual: actual_hash,
                stored: stored_hash,
            });
        }
        Ok(result)
    }
}
