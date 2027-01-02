use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_SCALE_PERMILLE: u32 = 500;
const MAX_SCALE_PERMILLE: u32 = 4000;
const BASE_DPI: u32 = 96;
const MAX_ID_LEN: usize = 96;
const MAX_NAME_LEN: usize = 128;
const MAX_MONITORS: usize = 32;
const MAX_WINDOWS: usize = 128;
const MAX_PANELS: usize = 512;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutError {
    EmptyIdentifier {
        field: &'static str,
    },
    IdentifierTooLong {
        field: &'static str,
        len: usize,
        max_len: usize,
    },
    InvalidIdentifierChars {
        field: &'static str,
        value: String,
    },
    NameTooLong {
        field: &'static str,
        len: usize,
        max_len: usize,
    },
    InvalidScalePermille {
        value: u32,
    },
    InvalidRect {
        width: i32,
        height: i32,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
    WorkAreaOutsidePhysicalBounds {
        monitor_id: String,
    },
    DuplicateMonitor {
        monitor_id: String,
    },
    DuplicatePrimaryMonitor {
        existing_id: String,
        incoming_id: String,
    },
    MonitorNotFound {
        monitor_id: String,
    },
    NoConnectedMonitor,
    OverlappingMonitors {
        left_id: String,
        right_id: String,
    },
    WindowNotFound {
        window_id: String,
    },
    WindowLocked {
        window_id: String,
    },
    PanelNotFound {
        panel_id: String,
    },
    PanelCrossMonitorDenied {
        panel_id: String,
        window_id: String,
    },
    PanelFloatingDenied {
        panel_id: String,
    },
    InvalidSizeConstraints {
        panel_id: String,
    },
    InvalidPolicy {
        reason: String,
    },
    CapacityExceeded {
        resource: &'static str,
        limit: usize,
    },
    SnapshotChecksumMismatch {
        expected: u64,
        actual: u64,
    },
}

impl LayoutError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyIdentifier { field } => format!("字段 {field} 不能为空"),
            Self::IdentifierTooLong {
                field,
                len,
                max_len,
            } => format!("字段 {field} 长度 {len} 超过上限 {max_len}"),
            Self::InvalidIdentifierChars { field, value } => {
                format!("字段 {field} 包含非法字符：{value}")
            }
            Self::NameTooLong {
                field,
                len,
                max_len,
            } => format!("名称字段 {field} 长度 {len} 超过上限 {max_len}"),
            Self::InvalidScalePermille { value } => {
                format!(
                    "缩放比例 {value} 千分比超出合法范围 {MIN_SCALE_PERMILLE}..={MAX_SCALE_PERMILLE}"
                )
            }
            Self::InvalidRect { width, height } => {
                format!("矩形尺寸非法：宽度 {width}，高度 {height}，必须均为正整数")
            }
            Self::ArithmeticOverflow { context } => format!("几何或缩放计算溢出：{context}"),
            Self::WorkAreaOutsidePhysicalBounds { monitor_id } => {
                format!("显示器 {monitor_id} 的工作区超出物理边界")
            }
            Self::DuplicateMonitor { monitor_id } => format!("显示器编号重复：{monitor_id}"),
            Self::DuplicatePrimaryMonitor {
                existing_id,
                incoming_id,
            } => format!("已存在主显示器 {existing_id}，无法再将 {incoming_id} 设为主显示器"),
            Self::MonitorNotFound { monitor_id } => format!("未找到显示器：{monitor_id}"),
            Self::NoConnectedMonitor => "当前没有已连接的可用显示器".to_string(),
            Self::OverlappingMonitors { left_id, right_id } => {
                format!("显示器 {left_id} 与 {right_id} 的物理边界存在重叠")
            }
            Self::WindowNotFound { window_id } => format!("未找到工作区窗口：{window_id}"),
            Self::WindowLocked { window_id } => {
                format!("工作区窗口 {window_id} 已锁定，禁止自动迁移或重置")
            }
            Self::PanelNotFound { panel_id } => format!("未找到工作区面板：{panel_id}"),
            Self::PanelCrossMonitorDenied {
                panel_id,
                window_id,
            } => format!("面板 {panel_id} 禁止跨显示器迁移至窗口 {window_id}"),
            Self::PanelFloatingDenied { panel_id } => {
                format!("面板 {panel_id} 不允许设置为浮动状态")
            }
            Self::InvalidSizeConstraints { panel_id } => {
                format!("面板 {panel_id} 的尺寸约束非法，最小值大于最大值或为零")
            }
            Self::InvalidPolicy { reason } => format!("布局恢复策略非法：{reason}"),
            Self::CapacityExceeded { resource, limit } => {
                format!("资源 {resource} 数量超过上限 {limit}")
            }
            Self::SnapshotChecksumMismatch { expected, actual } => {
                format!("布局快照校验和不匹配：期望 0x{expected:016x}，实际 0x{actual:016x}")
            }
        }
    }
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for LayoutError {}

fn validate_identifier(field: &'static str, raw: &str) -> Result<String, LayoutError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(LayoutError::EmptyIdentifier { field });
    }
    if trimmed.len() > MAX_ID_LEN {
        return Err(LayoutError::IdentifierTooLong {
            field,
            len: trimmed.len(),
            max_len: MAX_ID_LEN,
        });
    }
    let valid = trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.');
    if !valid {
        return Err(LayoutError::InvalidIdentifierChars {
            field,
            value: trimmed.to_string(),
        });
    }
    Ok(trimmed.to_string())
}

fn validate_display_name(field: &'static str, raw: &str) -> Result<String, LayoutError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(LayoutError::EmptyIdentifier { field });
    }
    let char_count = trimmed.chars().count();
    if char_count > MAX_NAME_LEN {
        return Err(LayoutError::NameTooLong {
            field,
            len: char_count,
            max_len: MAX_NAME_LEN,
        });
    }
    Ok(trimmed.to_string())
}

fn fnv1a_update(hash: u64, bytes: &[u8]) -> u64 {
    let mut acc = hash;
    for b in bytes {
        acc ^= u64::from(*b);
        acc = acc.wrapping_mul(FNV_PRIME);
    }
    acc
}

fn fnv1a_i32(hash: u64, value: i32) -> u64 {
    fnv1a_update(hash, &value.to_le_bytes())
}

fn fnv1a_u32(hash: u64, value: u32) -> u64 {
    fnv1a_update(hash, &value.to_le_bytes())
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    fnv1a_update(hash, &value.to_le_bytes())
}

fn fnv1a_bool(hash: u64, value: bool) -> u64 {
    let flag = if value { 1u8 } else { 0u8 };
    fnv1a_update(hash, &[flag])
}

fn fnv1a_str(hash: u64, value: &str) -> u64 {
    let len = value.len() as u64;
    let next = fnv1a_u64(hash, len);
    fnv1a_update(next, value.as_bytes())
}

fn round_div_i128(numerator: i128, denominator: i128) -> Result<i32, LayoutError> {
    if denominator == 0 {
        return Err(LayoutError::ArithmeticOverflow {
            context: "除数为零",
        });
    }
    let sign = if (numerator < 0) ^ (denominator < 0) {
        -1i128
    } else {
        1i128
    };
    let abs_num = numerator.unsigned_abs();
    let abs_den = denominator.unsigned_abs();
    let half = abs_den / 2;
    let rounded = abs_num
        .checked_add(half)
        .ok_or(LayoutError::ArithmeticOverflow {
            context: "舍入加法溢出",
        })?
        / abs_den;
    let signed = if sign < 0 {
        let mag = i128::try_from(rounded).map_err(|_| LayoutError::ArithmeticOverflow {
            context: "结果超出有符号范围",
        })?;
        -mag
    } else {
        i128::try_from(rounded).map_err(|_| LayoutError::ArithmeticOverflow {
            context: "结果超出有符号范围",
        })?
    };
    i32::try_from(signed).map_err(|_| LayoutError::ArithmeticOverflow {
        context: "结果超出 32 位坐标范围",
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DpiScalePermille(u32);

impl DpiScalePermille {
    pub fn new(value: u32) -> Result<Self, LayoutError> {
        if !(MIN_SCALE_PERMILLE..=MAX_SCALE_PERMILLE).contains(&value) {
            return Err(LayoutError::InvalidScalePermille { value });
        }
        Ok(Self(value))
    }

    pub fn standard_100() -> Self {
        Self(1000)
    }

    pub fn value(self) -> u32 {
        self.0
    }

    pub fn is_fractional(self) -> bool {
        self.0 % 1000 != 0
    }

    pub fn effective_dpi(self) -> u32 {
        (BASE_DPI.saturating_mul(self.0).saturating_add(500)) / 1000
    }

    pub fn percent_label(self) -> String {
        let whole = self.0 / 10;
        let tenth = self.0 % 10;
        if tenth == 0 {
            format!("{whole}%")
        } else {
            format!("{whole}.{tenth}%")
        }
    }

    pub fn logical_to_physical(self, logical: i32) -> Result<i32, LayoutError> {
        let num = i128::from(logical) * i128::from(self.0);
        round_div_i128(num, 1000)
    }

    pub fn physical_to_logical(self, physical: i32) -> Result<i32, LayoutError> {
        let num = i128::from(physical) * 1000;
        round_div_i128(num, i128::from(self.0))
    }

    pub fn convert_value(value: i32, from: Self, to: Self) -> Result<i32, LayoutError> {
        let num = i128::from(value) * i128::from(to.0);
        round_div_i128(num, i128::from(from.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RectPx {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl RectPx {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Result<Self, LayoutError> {
        if width <= 0 || height <= 0 {
            return Err(LayoutError::InvalidRect { width, height });
        }
        let _ = x
            .checked_add(width)
            .ok_or(LayoutError::ArithmeticOverflow {
                context: "矩形右边界溢出",
            })?;
        let _ = y
            .checked_add(height)
            .ok_or(LayoutError::ArithmeticOverflow {
                context: "矩形下边界溢出",
            })?;
        Ok(Self {
            x,
            y,
            width,
            height,
        })
    }

    pub fn validate(self) -> Result<(), LayoutError> {
        let _ = Self::new(self.x, self.y, self.width, self.height)?;
        Ok(())
    }

    pub fn right(self) -> i32 {
        self.x.saturating_add(self.width)
    }

    pub fn bottom(self) -> i32 {
        self.y.saturating_add(self.height)
    }

    pub fn area(self) -> u64 {
        u64::from(self.width.max(0) as u32).saturating_mul(u64::from(self.height.max(0) as u32))
    }

    pub fn contains_point(self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.right() && py >= self.y && py < self.bottom()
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
        if right <= left || bottom <= top {
            return None;
        }
        Self::new(left, top, right - left, bottom - top).ok()
    }

    pub fn intersection_area(self, other: Self) -> u64 {
        self.intersection(other).map_or(0, Self::area)
    }

    pub fn union(self, other: Self) -> Result<Self, LayoutError> {
        let left = self.x.min(other.x);
        let top = self.y.min(other.y);
        let right = self.right().max(other.right());
        let bottom = self.bottom().max(other.bottom());
        Self::new(left, top, right - left, bottom - top)
    }

    pub fn clamp_within(
        self,
        bounds: Self,
        margin: i32,
    ) -> Result<(Self, bool, bool), LayoutError> {
        let safe_margin = margin.max(0).min(bounds.width / 4).min(bounds.height / 4);
        let max_w = (bounds.width - safe_margin.saturating_mul(2)).max(1);
        let max_h = (bounds.height - safe_margin.saturating_mul(2)).max(1);

        let mut resized = false;
        let mut width = self.width;
        let mut height = self.height;
        if width > max_w {
            width = max_w;
            resized = true;
        }
        if height > max_h {
            height = max_h;
            resized = true;
        }

        let min_x = bounds.x.saturating_add(safe_margin);
        let min_y = bounds.y.saturating_add(safe_margin);
        let max_x = bounds
            .right()
            .saturating_sub(safe_margin)
            .saturating_sub(width);
        let max_y = bounds
            .bottom()
            .saturating_sub(safe_margin)
            .saturating_sub(height);

        let x = if max_x >= min_x {
            self.x.clamp(min_x, max_x)
        } else {
            bounds.x
        };
        let y = if max_y >= min_y {
            self.y.clamp(min_y, max_y)
        } else {
            bounds.y
        };
        let moved = x != self.x || y != self.y;
        let next = Self::new(x, y, width, height)?;
        Ok((next, moved, resized))
    }

    pub fn logical_to_physical_relative(
        self,
        origin_x: i32,
        origin_y: i32,
        scale: DpiScalePermille,
    ) -> Result<Self, LayoutError> {
        let px = origin_x
            .checked_add(scale.logical_to_physical(self.x)?)
            .ok_or(LayoutError::ArithmeticOverflow {
                context: "逻辑坐标转物理 X 溢出",
            })?;
        let py = origin_y
            .checked_add(scale.logical_to_physical(self.y)?)
            .ok_or(LayoutError::ArithmeticOverflow {
                context: "逻辑坐标转物理 Y 溢出",
            })?;
        let pw = scale.logical_to_physical(self.width)?.max(1);
        let ph = scale.logical_to_physical(self.height)?.max(1);
        Self::new(px, py, pw, ph)
    }

    pub fn physical_to_logical_relative(
        self,
        origin_x: i32,
        origin_y: i32,
        scale: DpiScalePermille,
    ) -> Result<Self, LayoutError> {
        let dx = self
            .x
            .checked_sub(origin_x)
            .ok_or(LayoutError::ArithmeticOverflow {
                context: "物理坐标减原点 X 溢出",
            })?;
        let dy = self
            .y
            .checked_sub(origin_y)
            .ok_or(LayoutError::ArithmeticOverflow {
                context: "物理坐标减原点 Y 溢出",
            })?;
        let lx = scale.physical_to_logical(dx)?;
        let ly = scale.physical_to_logical(dy)?;
        let lw = scale.physical_to_logical(self.width)?.max(1);
        let lh = scale.physical_to_logical(self.height)?.max(1);
        Self::new(lx, ly, lw, lh)
    }

    fn hash_into(self, hash: u64) -> u64 {
        let h = fnv1a_i32(hash, self.x);
        let h = fnv1a_i32(h, self.y);
        let h = fnv1a_i32(h, self.width);
        fnv1a_i32(h, self.height)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonitorOrientation {
    Landscape,
    Portrait,
    LandscapeFlipped,
    PortraitFlipped,
}

impl MonitorOrientation {
    pub fn code(self) -> u32 {
        match self {
            Self::Landscape => 0,
            Self::Portrait => 1,
            Self::LandscapeFlipped => 2,
            Self::PortraitFlipped => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Landscape => "横屏",
            Self::Portrait => "竖屏",
            Self::LandscapeFlipped => "倒置横屏",
            Self::PortraitFlipped => "倒置竖屏",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorDescriptor {
    pub monitor_id: String,
    pub friendly_name: String,
    pub is_primary: bool,
    pub physical_bounds: RectPx,
    pub work_area_bounds: RectPx,
    pub scale: DpiScalePermille,
    pub refresh_hz_millihz: u32,
    pub orientation: MonitorOrientation,
    pub hdr_enabled: bool,
    pub connected: bool,
}

impl MonitorDescriptor {
    pub fn new(
        monitor_id: &str,
        friendly_name: &str,
        is_primary: bool,
        physical_bounds: RectPx,
        work_area_bounds: RectPx,
        scale: DpiScalePermille,
        refresh_hz_millihz: u32,
        orientation: MonitorOrientation,
        hdr_enabled: bool,
    ) -> Result<Self, LayoutError> {
        let id = validate_identifier("monitor_id", monitor_id)?;
        let name = validate_display_name("friendly_name", friendly_name)?;
        physical_bounds.validate()?;
        work_area_bounds.validate()?;
        if !physical_bounds.contains_rect(work_area_bounds) {
            return Err(LayoutError::WorkAreaOutsidePhysicalBounds { monitor_id: id });
        }
        Ok(Self {
            monitor_id: id,
            friendly_name: name,
            is_primary,
            physical_bounds,
            work_area_bounds,
            scale,
            refresh_hz_millihz,
            orientation,
            hdr_enabled,
            connected: true,
        })
    }

    pub fn logical_work_area_dip(&self) -> Result<RectPx, LayoutError> {
        self.work_area_bounds.physical_to_logical_relative(
            self.work_area_bounds.x,
            self.work_area_bounds.y,
            self.scale,
        )
    }

    fn hash_into(&self, hash: u64) -> u64 {
        let h = fnv1a_str(hash, &self.monitor_id);
        let h = fnv1a_str(h, &self.friendly_name);
        let h = fnv1a_bool(h, self.is_primary);
        let h = self.physical_bounds.hash_into(h);
        let h = self.work_area_bounds.hash_into(h);
        let h = fnv1a_u32(h, self.scale.value());
        let h = fnv1a_u32(h, self.refresh_hz_millihz);
        let h = fnv1a_u32(h, self.orientation.code());
        let h = fnv1a_bool(h, self.hdr_enabled);
        fnv1a_bool(h, self.connected)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorTopology {
    monitors: BTreeMap<String, MonitorDescriptor>,
}

impl Default for MonitorTopology {
    fn default() -> Self {
        Self::new()
    }
}

impl MonitorTopology {
    pub fn new() -> Self {
        Self {
            monitors: BTreeMap::new(),
        }
    }

    pub fn register_monitor(&mut self, monitor: MonitorDescriptor) -> Result<(), LayoutError> {
        if self.monitors.len() >= MAX_MONITORS && !self.monitors.contains_key(&monitor.monitor_id) {
            return Err(LayoutError::CapacityExceeded {
                resource: "monitor",
                limit: MAX_MONITORS,
            });
        }
        if self.monitors.contains_key(&monitor.monitor_id) {
            return Err(LayoutError::DuplicateMonitor {
                monitor_id: monitor.monitor_id,
            });
        }
        if !monitor
            .physical_bounds
            .contains_rect(monitor.work_area_bounds)
        {
            return Err(LayoutError::WorkAreaOutsidePhysicalBounds {
                monitor_id: monitor.monitor_id,
            });
        }
        if monitor.is_primary && monitor.connected {
            if let Some(existing) = self.primary_monitor() {
                return Err(LayoutError::DuplicatePrimaryMonitor {
                    existing_id: existing.monitor_id.clone(),
                    incoming_id: monitor.monitor_id,
                });
            }
        }
        if monitor.connected {
            for existing in self.monitors.values() {
                if existing.connected
                    && existing
                        .physical_bounds
                        .intersection(monitor.physical_bounds)
                        .is_some()
                {
                    return Err(LayoutError::OverlappingMonitors {
                        left_id: existing.monitor_id.clone(),
                        right_id: monitor.monitor_id,
                    });
                }
            }
        }
        self.monitors.insert(monitor.monitor_id.clone(), monitor);
        Ok(())
    }

    pub fn get(&self, monitor_id: &str) -> Option<&MonitorDescriptor> {
        self.monitors.get(monitor_id)
    }

    pub fn monitors(&self) -> &BTreeMap<String, MonitorDescriptor> {
        &self.monitors
    }

    pub fn connected_count(&self) -> usize {
        self.monitors.values().filter(|m| m.connected).count()
    }

    pub fn set_connected(&mut self, monitor_id: &str, connected: bool) -> Result<(), LayoutError> {
        let target =
            self.monitors
                .get_mut(monitor_id)
                .ok_or_else(|| LayoutError::MonitorNotFound {
                    monitor_id: monitor_id.to_string(),
                })?;
        target.connected = connected;
        Ok(())
    }

    pub fn set_scale(
        &mut self,
        monitor_id: &str,
        scale: DpiScalePermille,
    ) -> Result<DpiScalePermille, LayoutError> {
        let target =
            self.monitors
                .get_mut(monitor_id)
                .ok_or_else(|| LayoutError::MonitorNotFound {
                    monitor_id: monitor_id.to_string(),
                })?;
        let previous = target.scale;
        target.scale = scale;
        Ok(previous)
    }

    pub fn primary_monitor(&self) -> Option<&MonitorDescriptor> {
        self.monitors
            .values()
            .find(|m| m.connected && m.is_primary)
            .or_else(|| self.monitors.values().find(|m| m.connected))
    }

    pub fn virtual_desktop_bounds(&self) -> Option<RectPx> {
        let mut iter = self.monitors.values().filter(|m| m.connected);
        let first = iter.next()?;
        let mut acc = first.physical_bounds;
        for m in iter {
            if let Ok(next) = acc.union(m.physical_bounds) {
                acc = next;
            }
        }
        Some(acc)
    }

    pub fn has_heterogeneous_dpi(&self) -> bool {
        let scales: BTreeSet<u32> = self
            .monitors
            .values()
            .filter(|m| m.connected)
            .map(|m| m.scale.value())
            .collect();
        scales.len() > 1
    }

    pub fn distinct_scale_count(&self) -> usize {
        let scales: BTreeSet<u32> = self
            .monitors
            .values()
            .filter(|m| m.connected)
            .map(|m| m.scale.value())
            .collect();
        scales.len()
    }

    pub fn best_monitor_for_rect(&self, rect: RectPx) -> Option<&MonitorDescriptor> {
        let mut best: Option<(&MonitorDescriptor, u64)> = None;
        for monitor in self.monitors.values() {
            if !monitor.connected {
                continue;
            }
            let overlap = monitor.work_area_bounds.intersection_area(rect);
            if overlap == 0 {
                continue;
            }
            match best {
                None => best = Some((monitor, overlap)),
                Some((cur, cur_overlap)) => {
                    let better = overlap > cur_overlap
                        || (overlap == cur_overlap && monitor.is_primary && !cur.is_primary)
                        || (overlap == cur_overlap
                            && monitor.is_primary == cur.is_primary
                            && monitor.monitor_id < cur.monitor_id);
                    if better {
                        best = Some((monitor, overlap));
                    }
                }
            }
        }
        best.map(|(m, _)| m)
    }

    pub fn monitor_at_point(&self, px: i32, py: i32) -> Option<&MonitorDescriptor> {
        self.monitors
            .values()
            .find(|m| m.connected && m.physical_bounds.contains_point(px, py))
    }

    fn hash_into(&self, hash: u64) -> u64 {
        let mut h = fnv1a_u64(hash, self.monitors.len() as u64);
        for monitor in self.monitors.values() {
            h = monitor.hash_into(h);
        }
        h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PanelKind {
    Arrange,
    Mixer,
    PianoRoll,
    PluginRack,
    Browser,
    Inspector,
    Transport,
    MasterMeter,
    Automation,
    FloatingTool,
}

impl PanelKind {
    pub fn code(self) -> u32 {
        match self {
            Self::Arrange => 0,
            Self::Mixer => 1,
            Self::PianoRoll => 2,
            Self::PluginRack => 3,
            Self::Browser => 4,
            Self::Inspector => 5,
            Self::Transport => 6,
            Self::MasterMeter => 7,
            Self::Automation => 8,
            Self::FloatingTool => 9,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Arrange => "编曲视图",
            Self::Mixer => "调音台",
            Self::PianoRoll => "钢琴卷帘",
            Self::PluginRack => "插件机架",
            Self::Browser => "素材浏览器",
            Self::Inspector => "检查器",
            Self::Transport => "走带控制",
            Self::MasterMeter => "主总线电平表",
            Self::Automation => "自动化轨",
            Self::FloatingTool => "浮动工具窗",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DockZone {
    Center,
    Left,
    Right,
    Top,
    Bottom,
    TabGroup,
    Floating,
}

impl DockZone {
    pub fn code(self) -> u32 {
        match self {
            Self::Center => 0,
            Self::Left => 1,
            Self::Right => 2,
            Self::Top => 3,
            Self::Bottom => 4,
            Self::TabGroup => 5,
            Self::Floating => 6,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Center => "主中央区域",
            Self::Left => "左侧停靠区",
            Self::Right => "右侧停靠区",
            Self::Top => "顶部停靠区",
            Self::Bottom => "底部停靠区",
            Self::TabGroup => "标签页分组",
            Self::Floating => "独立浮动",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WindowState {
    Normal,
    Maximized,
    Minimized,
    Fullscreen,
}

impl WindowState {
    pub fn code(self) -> u32 {
        match self {
            Self::Normal => 0,
            Self::Maximized => 1,
            Self::Minimized => 2,
            Self::Fullscreen => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizeConstraints {
    pub min_width_dip: u32,
    pub min_height_dip: u32,
    pub max_width_dip: Option<u32>,
    pub max_height_dip: Option<u32>,
    pub allow_float: bool,
    pub allow_cross_monitor: bool,
}

impl SizeConstraints {
    pub fn validate(self, panel_id: &str) -> Result<(), LayoutError> {
        if self.min_width_dip == 0 || self.min_height_dip == 0 {
            return Err(LayoutError::InvalidSizeConstraints {
                panel_id: panel_id.to_string(),
            });
        }
        if let Some(max_w) = self.max_width_dip {
            if max_w < self.min_width_dip {
                return Err(LayoutError::InvalidSizeConstraints {
                    panel_id: panel_id.to_string(),
                });
            }
        }
        if let Some(max_h) = self.max_height_dip {
            if max_h < self.min_height_dip {
                return Err(LayoutError::InvalidSizeConstraints {
                    panel_id: panel_id.to_string(),
                });
            }
        }
        Ok(())
    }

    fn hash_into(self, hash: u64) -> u64 {
        let h = fnv1a_u32(hash, self.min_width_dip);
        let h = fnv1a_u32(h, self.min_height_dip);
        let h = fnv1a_u32(h, self.max_width_dip.unwrap_or(0));
        let h = fnv1a_u32(h, self.max_height_dip.unwrap_or(0));
        let h = fnv1a_bool(h, self.allow_float);
        fnv1a_bool(h, self.allow_cross_monitor)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspacePanelSpec {
    pub panel_id: String,
    pub title: String,
    pub kind: PanelKind,
    pub dock_zone: DockZone,
    pub dock_order: u32,
    pub target_window_id: String,
    pub visible: bool,
    pub pinned: bool,
    pub tab_group_key: Option<String>,
    pub preferred_width_dip: u32,
    pub preferred_height_dip: u32,
    pub constraints: SizeConstraints,
}

impl WorkspacePanelSpec {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        panel_id: &str,
        title: &str,
        kind: PanelKind,
        dock_zone: DockZone,
        dock_order: u32,
        target_window_id: &str,
        visible: bool,
        pinned: bool,
        tab_group_key: Option<&str>,
        preferred_width_dip: u32,
        preferred_height_dip: u32,
        constraints: SizeConstraints,
    ) -> Result<Self, LayoutError> {
        let id = validate_identifier("panel_id", panel_id)?;
        let title_str = validate_display_name("panel_title", title)?;
        let win_id = validate_identifier("target_window_id", target_window_id)?;
        constraints.validate(&id)?;
        if !constraints.allow_float && dock_zone == DockZone::Floating {
            return Err(LayoutError::PanelFloatingDenied { panel_id: id });
        }
        let group_key = match tab_group_key {
            Some(raw) => Some(validate_identifier("tab_group_key", raw)?),
            None => None,
        };
        let clamped_w = preferred_width_dip.max(constraints.min_width_dip);
        let clamped_w = match constraints.max_width_dip {
            Some(max_w) => clamped_w.min(max_w),
            None => clamped_w,
        };
        let clamped_h = preferred_height_dip.max(constraints.min_height_dip);
        let clamped_h = match constraints.max_height_dip {
            Some(max_h) => clamped_h.min(max_h),
            None => clamped_h,
        };
        Ok(Self {
            panel_id: id,
            title: title_str,
            kind,
            dock_zone,
            dock_order,
            target_window_id: win_id,
            visible,
            pinned,
            tab_group_key: group_key,
            preferred_width_dip: clamped_w,
            preferred_height_dip: clamped_h,
            constraints,
        })
    }

    fn hash_into(&self, hash: u64) -> u64 {
        let h = fnv1a_str(hash, &self.panel_id);
        let h = fnv1a_str(h, &self.title);
        let h = fnv1a_u32(h, self.kind.code());
        let h = fnv1a_u32(h, self.dock_zone.code());
        let h = fnv1a_u32(h, self.dock_order);
        let h = fnv1a_str(h, &self.target_window_id);
        let h = fnv1a_bool(h, self.visible);
        let h = fnv1a_bool(h, self.pinned);
        let h = fnv1a_str(h, self.tab_group_key.as_deref().unwrap_or(""));
        let h = fnv1a_u32(h, self.preferred_width_dip);
        let h = fnv1a_u32(h, self.preferred_height_dip);
        self.constraints.hash_into(h)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceWindowLayout {
    pub window_id: String,
    pub title: String,
    pub monitor_id: String,
    pub logical_rect_dip: RectPx,
    pub physical_rect_px: RectPx,
    pub captured_scale: DpiScalePermille,
    pub state: WindowState,
    pub z_order: u32,
    pub locked: bool,
    pub always_on_top: bool,
}

impl WorkspaceWindowLayout {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        window_id: &str,
        title: &str,
        monitor_id: &str,
        logical_rect_dip: RectPx,
        physical_rect_px: RectPx,
        captured_scale: DpiScalePermille,
        state: WindowState,
        z_order: u32,
        locked: bool,
        always_on_top: bool,
    ) -> Result<Self, LayoutError> {
        let id = validate_identifier("window_id", window_id)?;
        let title_str = validate_display_name("window_title", title)?;
        let mon_id = validate_identifier("monitor_id", monitor_id)?;
        logical_rect_dip.validate()?;
        physical_rect_px.validate()?;
        Ok(Self {
            window_id: id,
            title: title_str,
            monitor_id: mon_id,
            logical_rect_dip,
            physical_rect_px,
            captured_scale,
            state,
            z_order,
            locked,
            always_on_top,
        })
    }

    fn hash_into(&self, hash: u64) -> u64 {
        let h = fnv1a_str(hash, &self.window_id);
        let h = fnv1a_str(h, &self.title);
        let h = fnv1a_str(h, &self.monitor_id);
        let h = self.logical_rect_dip.hash_into(h);
        let h = self.physical_rect_px.hash_into(h);
        let h = fnv1a_u32(h, self.captured_scale.value());
        let h = fnv1a_u32(h, self.state.code());
        let h = fnv1a_u32(h, self.z_order);
        let h = fnv1a_bool(h, self.locked);
        fnv1a_bool(h, self.always_on_top)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecoveryPolicy {
    pub min_visible_margin_dip: u32,
    pub min_titlebar_visible_px: u32,
    pub preserve_physical_size_on_dpi_change: bool,
    pub auto_reflow_offscreen: bool,
    pub fallback_to_primary_on_disconnect: bool,
    pub clamp_oversized_to_work_area: bool,
    pub snap_edge_tolerance_px: u32,
}

impl Default for RecoveryPolicy {
    fn default() -> Self {
        Self {
            min_visible_margin_dip: 16,
            min_titlebar_visible_px: 36,
            preserve_physical_size_on_dpi_change: false,
            auto_reflow_offscreen: true,
            fallback_to_primary_on_disconnect: true,
            clamp_oversized_to_work_area: true,
            snap_edge_tolerance_px: 12,
        }
    }
}

impl RecoveryPolicy {
    pub fn validate(self) -> Result<(), LayoutError> {
        if self.min_visible_margin_dip > 512 {
            return Err(LayoutError::InvalidPolicy {
                reason: "最小可见边距超过 512 逻辑像素上限".to_string(),
            });
        }
        if self.min_titlebar_visible_px == 0 || self.min_titlebar_visible_px > 200 {
            return Err(LayoutError::InvalidPolicy {
                reason: "标题栏最小可见高度必须在 1..=200 物理像素范围内".to_string(),
            });
        }
        if self.snap_edge_tolerance_px > 128 {
            return Err(LayoutError::InvalidPolicy {
                reason: "边缘吸附容差超过 128 物理像素上限".to_string(),
            });
        }
        Ok(())
    }

    fn hash_into(self, hash: u64) -> u64 {
        let h = fnv1a_u32(hash, self.min_visible_margin_dip);
        let h = fnv1a_u32(h, self.min_titlebar_visible_px);
        let h = fnv1a_bool(h, self.preserve_physical_size_on_dpi_change);
        let h = fnv1a_bool(h, self.auto_reflow_offscreen);
        let h = fnv1a_bool(h, self.fallback_to_primary_on_disconnect);
        let h = fnv1a_bool(h, self.clamp_oversized_to_work_area);
        fnv1a_u32(h, self.snap_edge_tolerance_px)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RecoveryActionKind {
    Unchanged,
    RescaledForDpi,
    MovedToPrimary,
    ClampedIntoWorkArea,
    ResizedToFitWorkArea,
    RestoredFromMinimized,
    MovedToMonitor,
}

impl RecoveryActionKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unchanged => "保持不变",
            Self::RescaledForDpi => "按新 DPI 重新缩放",
            Self::MovedToPrimary => "回退迁移至主显示器",
            Self::ClampedIntoWorkArea => "钳制回工作区可见范围",
            Self::ResizedToFitWorkArea => "缩小以适配工作区尺寸",
            Self::RestoredFromMinimized => "从最小化状态恢复几何",
            Self::MovedToMonitor => "迁移至目标显示器",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowRecoveryEntry {
    pub window_id: String,
    pub source_monitor_id: String,
    pub target_monitor_id: String,
    pub old_scale: DpiScalePermille,
    pub new_scale: DpiScalePermille,
    pub old_physical_rect: RectPx,
    pub new_physical_rect: RectPx,
    pub new_logical_rect_dip: RectPx,
    pub actions: Vec<RecoveryActionKind>,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceRecoveryReport {
    pub entries: Vec<WindowRecoveryEntry>,
    pub migrated_count: usize,
    pub rescaled_count: usize,
    pub clamped_count: usize,
    pub unchanged_count: usize,
    pub warnings_zh: Vec<String>,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutAuditIssue {
    pub code: &'static str,
    pub target_id: String,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutAuditReport {
    pub monitor_count: usize,
    pub connected_monitor_count: usize,
    pub distinct_scale_count: usize,
    pub heterogeneous_dpi: bool,
    pub window_count: usize,
    pub panel_count: usize,
    pub orphan_panel_count: usize,
    pub offscreen_window_count: usize,
    pub stale_scale_window_count: usize,
    pub issues: Vec<LayoutAuditIssue>,
    pub health_score_bps: u32,
    pub fingerprint_fnv1a64: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceLayoutSnapshot {
    pub profile_id: String,
    pub revision: u64,
    pub topology: MonitorTopology,
    pub windows: BTreeMap<String, WorkspaceWindowLayout>,
    pub panels: BTreeMap<String, WorkspacePanelSpec>,
    pub policy: RecoveryPolicy,
    pub checksum_fnv1a64: u64,
}

impl WorkspaceLayoutSnapshot {
    pub fn compute_checksum(
        profile_id: &str,
        revision: u64,
        topology: &MonitorTopology,
        windows: &BTreeMap<String, WorkspaceWindowLayout>,
        panels: &BTreeMap<String, WorkspacePanelSpec>,
        policy: RecoveryPolicy,
    ) -> u64 {
        let h = fnv1a_str(FNV_OFFSET_BASIS, profile_id);
        let h = fnv1a_u64(h, revision);
        let h = topology.hash_into(h);
        let mut h = fnv1a_u64(h, windows.len() as u64);
        for window in windows.values() {
            h = window.hash_into(h);
        }
        h = fnv1a_u64(h, panels.len() as u64);
        for panel in panels.values() {
            h = panel.hash_into(h);
        }
        policy.hash_into(h)
    }

    pub fn verify(&self) -> Result<(), LayoutError> {
        let actual = Self::compute_checksum(
            &self.profile_id,
            self.revision,
            &self.topology,
            &self.windows,
            &self.panels,
            self.policy,
        );
        if actual != self.checksum_fnv1a64 {
            return Err(LayoutError::SnapshotChecksumMismatch {
                expected: self.checksum_fnv1a64,
                actual,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutDiffReport {
    pub added_monitors: Vec<String>,
    pub removed_monitors: Vec<String>,
    pub rescaled_monitors: Vec<(String, DpiScalePermille, DpiScalePermille)>,
    pub added_windows: Vec<String>,
    pub removed_windows: Vec<String>,
    pub moved_windows: Vec<String>,
    pub added_panels: Vec<String>,
    pub removed_panels: Vec<String>,
    pub redocked_panels: Vec<String>,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceLayoutRegistry {
    topology: MonitorTopology,
    windows: BTreeMap<String, WorkspaceWindowLayout>,
    panels: BTreeMap<String, WorkspacePanelSpec>,
    policy: RecoveryPolicy,
    revision: u64,
}

impl WorkspaceLayoutRegistry {
    pub fn new(topology: MonitorTopology, policy: RecoveryPolicy) -> Result<Self, LayoutError> {
        policy.validate()?;
        Ok(Self {
            topology,
            windows: BTreeMap::new(),
            panels: BTreeMap::new(),
            policy,
            revision: 0,
        })
    }

    pub fn topology(&self) -> &MonitorTopology {
        &self.topology
    }

    pub fn windows(&self) -> &BTreeMap<String, WorkspaceWindowLayout> {
        &self.windows
    }

    pub fn panels(&self) -> &BTreeMap<String, WorkspacePanelSpec> {
        &self.panels
    }

    pub fn policy(&self) -> RecoveryPolicy {
        self.policy
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn set_policy(&mut self, policy: RecoveryPolicy) -> Result<(), LayoutError> {
        policy.validate()?;
        self.policy = policy;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn upsert_window(&mut self, window: WorkspaceWindowLayout) -> Result<(), LayoutError> {
        if self.windows.len() >= MAX_WINDOWS && !self.windows.contains_key(&window.window_id) {
            return Err(LayoutError::CapacityExceeded {
                resource: "window",
                limit: MAX_WINDOWS,
            });
        }
        if !self.topology.monitors().contains_key(&window.monitor_id) {
            return Err(LayoutError::MonitorNotFound {
                monitor_id: window.monitor_id,
            });
        }
        if let Some(existing) = self.windows.get(&window.window_id) {
            if existing.locked && !window.locked {
                return Err(LayoutError::WindowLocked {
                    window_id: window.window_id,
                });
            }
        }
        self.windows.insert(window.window_id.clone(), window);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_window_locked(&mut self, window_id: &str, locked: bool) -> Result<(), LayoutError> {
        let win = self
            .windows
            .get_mut(window_id)
            .ok_or_else(|| LayoutError::WindowNotFound {
                window_id: window_id.to_string(),
            })?;
        win.locked = locked;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_window(&mut self, window_id: &str) -> Result<WorkspaceWindowLayout, LayoutError> {
        if let Some(existing) = self.windows.get(window_id) {
            if existing.locked {
                return Err(LayoutError::WindowLocked {
                    window_id: window_id.to_string(),
                });
            }
        }
        let removed =
            self.windows
                .remove(window_id)
                .ok_or_else(|| LayoutError::WindowNotFound {
                    window_id: window_id.to_string(),
                })?;
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn upsert_panel(&mut self, panel: WorkspacePanelSpec) -> Result<(), LayoutError> {
        if self.panels.len() >= MAX_PANELS && !self.panels.contains_key(&panel.panel_id) {
            return Err(LayoutError::CapacityExceeded {
                resource: "panel",
                limit: MAX_PANELS,
            });
        }
        if !self.windows.contains_key(&panel.target_window_id) {
            return Err(LayoutError::WindowNotFound {
                window_id: panel.target_window_id,
            });
        }
        if !panel.constraints.allow_float && panel.dock_zone == DockZone::Floating {
            return Err(LayoutError::PanelFloatingDenied {
                panel_id: panel.panel_id,
            });
        }
        if let Some(existing) = self.panels.get(&panel.panel_id) {
            if existing.target_window_id != panel.target_window_id
                && !existing.constraints.allow_cross_monitor
            {
                let old_mon = self
                    .windows
                    .get(&existing.target_window_id)
                    .map(|w| w.monitor_id.as_str());
                let new_mon = self
                    .windows
                    .get(&panel.target_window_id)
                    .map(|w| w.monitor_id.as_str());
                if old_mon != new_mon {
                    return Err(LayoutError::PanelCrossMonitorDenied {
                        panel_id: panel.panel_id,
                        window_id: panel.target_window_id,
                    });
                }
            }
        }
        self.panels.insert(panel.panel_id.clone(), panel);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn dock_panel(
        &mut self,
        panel_id: &str,
        target_window_id: &str,
        zone: DockZone,
        order: u32,
        tab_group_key: Option<&str>,
    ) -> Result<(), LayoutError> {
        let target_monitor_id = self
            .windows
            .get(target_window_id)
            .ok_or_else(|| LayoutError::WindowNotFound {
                window_id: target_window_id.to_string(),
            })?
            .monitor_id
            .clone();

        let existing = self
            .panels
            .get(panel_id)
            .ok_or_else(|| LayoutError::PanelNotFound {
                panel_id: panel_id.to_string(),
            })?;
        let current_monitor_id = self
            .windows
            .get(&existing.target_window_id)
            .map(|w| w.monitor_id.clone());

        if !existing.constraints.allow_float && zone == DockZone::Floating {
            return Err(LayoutError::PanelFloatingDenied {
                panel_id: panel_id.to_string(),
            });
        }
        if !existing.constraints.allow_cross_monitor {
            if let Some(cur_mon) = current_monitor_id {
                if cur_mon != target_monitor_id {
                    return Err(LayoutError::PanelCrossMonitorDenied {
                        panel_id: panel_id.to_string(),
                        window_id: target_window_id.to_string(),
                    });
                }
            }
        }
        let validated_group = match tab_group_key {
            Some(raw) => Some(validate_identifier("tab_group_key", raw)?),
            None => None,
        };
        let panel_mut =
            self.panels
                .get_mut(panel_id)
                .ok_or_else(|| LayoutError::PanelNotFound {
                    panel_id: panel_id.to_string(),
                })?;
        panel_mut.target_window_id = target_window_id.to_string();
        panel_mut.dock_zone = zone;
        panel_mut.dock_order = order;
        panel_mut.tab_group_key = validated_group;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_panel(&mut self, panel_id: &str) -> Result<WorkspacePanelSpec, LayoutError> {
        let removed = self
            .panels
            .remove(panel_id)
            .ok_or_else(|| LayoutError::PanelNotFound {
                panel_id: panel_id.to_string(),
            })?;
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn move_window_to_monitor(
        &mut self,
        window_id: &str,
        target_monitor_id: &str,
    ) -> Result<WindowRecoveryEntry, LayoutError> {
        let target_monitor = self
            .topology
            .get(target_monitor_id)
            .filter(|m| m.connected)
            .cloned()
            .ok_or_else(|| LayoutError::MonitorNotFound {
                monitor_id: target_monitor_id.to_string(),
            })?;

        let win =
            self.windows
                .get(window_id)
                .cloned()
                .ok_or_else(|| LayoutError::WindowNotFound {
                    window_id: window_id.to_string(),
                })?;
        if win.locked {
            return Err(LayoutError::WindowLocked {
                window_id: window_id.to_string(),
            });
        }

        let policy = self.policy;
        let (updated, entry) = recover_single_window(&win, &target_monitor, policy, true)?;
        self.windows.insert(updated.window_id.clone(), updated);
        self.revision = self.revision.saturating_add(1);
        Ok(entry)
    }

    pub fn handle_monitor_disconnect(
        &mut self,
        monitor_id: &str,
    ) -> Result<WorkspaceRecoveryReport, LayoutError> {
        let mut next = self.topology.clone();
        next.set_connected(monitor_id, false)?;
        self.recompute_for_topology(next)
    }

    pub fn recompute_for_topology(
        &mut self,
        next_topology: MonitorTopology,
    ) -> Result<WorkspaceRecoveryReport, LayoutError> {
        let primary = next_topology
            .primary_monitor()
            .cloned()
            .ok_or(LayoutError::NoConnectedMonitor)?;

        let mut entries = Vec::new();
        let mut warnings_zh = Vec::new();
        let mut migrated_count = 0usize;
        let mut rescaled_count = 0usize;
        let mut clamped_count = 0usize;
        let mut unchanged_count = 0usize;

        let window_ids: Vec<String> = self.windows.keys().cloned().collect();
        for window_id in window_ids {
            let Some(win) = self.windows.get(&window_id).cloned() else {
                continue;
            };
            if win.locked {
                unchanged_count += 1;
                warnings_zh.push(format!(
                    "窗口 {} 已锁定，跳过自动迁移与 DPI 重算",
                    win.window_id
                ));
                entries.push(WindowRecoveryEntry {
                    window_id: win.window_id.clone(),
                    source_monitor_id: win.monitor_id.clone(),
                    target_monitor_id: win.monitor_id.clone(),
                    old_scale: win.captured_scale,
                    new_scale: win.captured_scale,
                    old_physical_rect: win.physical_rect_px,
                    new_physical_rect: win.physical_rect_px,
                    new_logical_rect_dip: win.logical_rect_dip,
                    actions: vec![RecoveryActionKind::Unchanged],
                    reason_zh: "窗口处于锁定状态，保留原始位置与尺寸".to_string(),
                });
                continue;
            }

            let target_monitor = match next_topology.get(&win.monitor_id) {
                Some(m) if m.connected => m.clone(),
                _ => {
                    if self.policy.fallback_to_primary_on_disconnect {
                        primary.clone()
                    } else if let Some(best) =
                        next_topology.best_monitor_for_rect(win.physical_rect_px)
                    {
                        best.clone()
                    } else {
                        primary.clone()
                    }
                }
            };

            let force_primary = target_monitor.monitor_id != win.monitor_id;
            let (updated, entry) =
                recover_single_window(&win, &target_monitor, self.policy, force_primary)?;

            if entry.actions.contains(&RecoveryActionKind::MovedToPrimary)
                || entry.actions.contains(&RecoveryActionKind::MovedToMonitor)
            {
                migrated_count += 1;
            }
            if entry.actions.contains(&RecoveryActionKind::RescaledForDpi) {
                rescaled_count += 1;
            }
            if entry
                .actions
                .contains(&RecoveryActionKind::ClampedIntoWorkArea)
                || entry
                    .actions
                    .contains(&RecoveryActionKind::ResizedToFitWorkArea)
            {
                clamped_count += 1;
            }
            if entry.actions.len() == 1 && entry.actions[0] == RecoveryActionKind::Unchanged {
                unchanged_count += 1;
            }

            self.windows.insert(updated.window_id.clone(), updated);
            entries.push(entry);
        }

        self.topology = next_topology;
        self.revision = self.revision.saturating_add(1);
        let summary_zh = format!(
            "已完成 {} 个窗口的拓扑与 DPI 安全恢复：迁移 {}，重缩放 {}，钳制 {}，不变 {}",
            entries.len(),
            migrated_count,
            rescaled_count,
            clamped_count,
            unchanged_count
        );

        Ok(WorkspaceRecoveryReport {
            entries,
            migrated_count,
            rescaled_count,
            clamped_count,
            unchanged_count,
            warnings_zh,
            summary_zh,
        })
    }

    pub fn create_snapshot(
        &self,
        profile_id: &str,
    ) -> Result<WorkspaceLayoutSnapshot, LayoutError> {
        let validated_profile = validate_identifier("profile_id", profile_id)?;
        let checksum_fnv1a64 = WorkspaceLayoutSnapshot::compute_checksum(
            &validated_profile,
            self.revision,
            &self.topology,
            &self.windows,
            &self.panels,
            self.policy,
        );
        Ok(WorkspaceLayoutSnapshot {
            profile_id: validated_profile,
            revision: self.revision,
            topology: self.topology.clone(),
            windows: self.windows.clone(),
            panels: self.panels.clone(),
            policy: self.policy,
            checksum_fnv1a64,
        })
    }

    pub fn restore_snapshot(
        &mut self,
        snapshot: &WorkspaceLayoutSnapshot,
    ) -> Result<WorkspaceRecoveryReport, LayoutError> {
        snapshot.verify()?;
        snapshot.policy.validate()?;
        let live_topology = self.topology.clone();
        self.windows = snapshot.windows.clone();
        self.panels = snapshot.panels.clone();
        self.policy = snapshot.policy;
        self.recompute_for_topology(live_topology)
    }

    pub fn audit(&self) -> LayoutAuditReport {
        let mut issues = Vec::new();
        let mut orphan_panel_count = 0usize;
        let mut offscreen_window_count = 0usize;
        let mut stale_scale_window_count = 0usize;

        for win in self.windows.values() {
            match self.topology.get(&win.monitor_id) {
                None => {
                    offscreen_window_count += 1;
                    issues.push(LayoutAuditIssue {
                        code: "missing_monitor",
                        target_id: win.window_id.clone(),
                        detail_zh: format!(
                            "窗口 {} 绑定的显示器 {} 不存在",
                            win.window_id, win.monitor_id
                        ),
                    });
                }
                Some(mon) if !mon.connected => {
                    offscreen_window_count += 1;
                    issues.push(LayoutAuditIssue {
                        code: "disconnected_monitor",
                        target_id: win.window_id.clone(),
                        detail_zh: format!(
                            "窗口 {} 所在的显示器 {} 已断开连接",
                            win.window_id, win.monitor_id
                        ),
                    });
                }
                Some(mon) => {
                    if win.captured_scale != mon.scale {
                        stale_scale_window_count += 1;
                        issues.push(LayoutAuditIssue {
                            code: "stale_dpi_scale",
                            target_id: win.window_id.clone(),
                            detail_zh: format!(
                                "窗口 {} 记录的缩放 {} 与显示器当前缩放 {} 不一致",
                                win.window_id,
                                win.captured_scale.percent_label(),
                                mon.scale.percent_label()
                            ),
                        });
                    }
                    if !mon.work_area_bounds.contains_rect(win.physical_rect_px) {
                        offscreen_window_count += 1;
                        issues.push(LayoutAuditIssue {
                            code: "offscreen_window",
                            target_id: win.window_id.clone(),
                            detail_zh: format!(
                                "窗口 {} 超出显示器 {} 的可见工作区边界",
                                win.window_id, win.monitor_id
                            ),
                        });
                    }
                }
            }
        }

        for panel in self.panels.values() {
            if !self.windows.contains_key(&panel.target_window_id) {
                orphan_panel_count += 1;
                issues.push(LayoutAuditIssue {
                    code: "orphan_panel",
                    target_id: panel.panel_id.clone(),
                    detail_zh: format!(
                        "面板 {} 指向不存在的宿主窗口 {}",
                        panel.panel_id, panel.target_window_id
                    ),
                });
            }
        }

        let total_checks = self
            .windows
            .len()
            .saturating_mul(2)
            .saturating_add(self.panels.len());
        let health_score_bps = if total_checks == 0 {
            10_000
        } else {
            let clean = total_checks.saturating_sub(issues.len().min(total_checks));
            ((clean as u64).saturating_mul(10_000) / total_checks as u64) as u32
        };

        let fingerprint_fnv1a64 = WorkspaceLayoutSnapshot::compute_checksum(
            "audit",
            self.revision,
            &self.topology,
            &self.windows,
            &self.panels,
            self.policy,
        );

        let connected_monitor_count = self.topology.connected_count();
        let distinct_scale_count = self.topology.distinct_scale_count();
        let heterogeneous_dpi = self.topology.has_heterogeneous_dpi();
        let summary_zh = format!(
            "审计完成：已连接显示器 {} 台（异构 DPI：{}），窗口 {}，面板 {}，问题 {} 项，健康度 {} bps",
            connected_monitor_count,
            if heterogeneous_dpi { "是" } else { "否" },
            self.windows.len(),
            self.panels.len(),
            issues.len(),
            health_score_bps
        );

        LayoutAuditReport {
            monitor_count: self.topology.monitors().len(),
            connected_monitor_count,
            distinct_scale_count,
            heterogeneous_dpi,
            window_count: self.windows.len(),
            panel_count: self.panels.len(),
            orphan_panel_count,
            offscreen_window_count,
            stale_scale_window_count,
            issues,
            health_score_bps,
            fingerprint_fnv1a64,
            summary_zh,
        }
    }
}

fn recover_single_window(
    win: &WorkspaceWindowLayout,
    target_monitor: &MonitorDescriptor,
    policy: RecoveryPolicy,
    migrated: bool,
) -> Result<(WorkspaceWindowLayout, WindowRecoveryEntry), LayoutError> {
    let mut actions = Vec::new();
    let old_scale = win.captured_scale;
    let new_scale = target_monitor.scale;
    let old_physical = win.physical_rect_px;

    let mut next_state = win.state;
    if next_state == WindowState::Minimized && policy.auto_reflow_offscreen {
        next_state = WindowState::Normal;
        actions.push(RecoveryActionKind::RestoredFromMinimized);
    }

    if migrated {
        if target_monitor.is_primary {
            actions.push(RecoveryActionKind::MovedToPrimary);
        } else {
            actions.push(RecoveryActionKind::MovedToMonitor);
        }
    }

    let mut candidate_physical = if old_scale != new_scale {
        actions.push(RecoveryActionKind::RescaledForDpi);
        if policy.preserve_physical_size_on_dpi_change {
            old_physical
        } else {
            let scaled_w =
                DpiScalePermille::convert_value(old_physical.width, old_scale, new_scale)?.max(1);
            let scaled_h =
                DpiScalePermille::convert_value(old_physical.height, old_scale, new_scale)?.max(1);
            let rel_x = win.logical_rect_dip.x.max(0);
            let rel_y = win.logical_rect_dip.y.max(0);
            let px = target_monitor
                .work_area_bounds
                .x
                .saturating_add(new_scale.logical_to_physical(rel_x)?);
            let py = target_monitor
                .work_area_bounds
                .y
                .saturating_add(new_scale.logical_to_physical(rel_y)?);
            RectPx::new(px, py, scaled_w, scaled_h)?
        }
    } else if migrated {
        let px = target_monitor
            .work_area_bounds
            .x
            .saturating_add(new_scale.logical_to_physical(win.logical_rect_dip.x.max(0))?);
        let py = target_monitor
            .work_area_bounds
            .y
            .saturating_add(new_scale.logical_to_physical(win.logical_rect_dip.y.max(0))?);
        RectPx::new(px, py, old_physical.width, old_physical.height)?
    } else {
        old_physical
    };

    if policy.auto_reflow_offscreen || policy.clamp_oversized_to_work_area {
        let margin_px = new_scale
            .logical_to_physical(policy.min_visible_margin_dip as i32)?
            .max(0);
        let (clamped, moved, resized) =
            candidate_physical.clamp_within(target_monitor.work_area_bounds, margin_px)?;
        if moved {
            actions.push(RecoveryActionKind::ClampedIntoWorkArea);
        }
        if resized {
            actions.push(RecoveryActionKind::ResizedToFitWorkArea);
        }
        candidate_physical = clamped;
    }

    if target_monitor.work_area_bounds.height > policy.min_titlebar_visible_px as i32 {
        let max_title_y = target_monitor
            .work_area_bounds
            .bottom()
            .saturating_sub(policy.min_titlebar_visible_px as i32);
        if candidate_physical.y > max_title_y {
            candidate_physical = RectPx::new(
                candidate_physical.x,
                max_title_y,
                candidate_physical.width,
                candidate_physical.height,
            )?;
            if !actions.contains(&RecoveryActionKind::ClampedIntoWorkArea) {
                actions.push(RecoveryActionKind::ClampedIntoWorkArea);
            }
        }
    }

    if actions.is_empty() {
        actions.push(RecoveryActionKind::Unchanged);
    }

    let new_logical_dip = candidate_physical.physical_to_logical_relative(
        target_monitor.work_area_bounds.x,
        target_monitor.work_area_bounds.y,
        new_scale,
    )?;

    let reason_zh = actions
        .iter()
        .map(|a| a.label_zh())
        .collect::<Vec<_>>()
        .join("、");

    let updated = WorkspaceWindowLayout {
        window_id: win.window_id.clone(),
        title: win.title.clone(),
        monitor_id: target_monitor.monitor_id.clone(),
        logical_rect_dip: new_logical_dip,
        physical_rect_px: candidate_physical,
        captured_scale: new_scale,
        state: next_state,
        z_order: win.z_order,
        locked: win.locked,
        always_on_top: win.always_on_top,
    };

    let entry = WindowRecoveryEntry {
        window_id: win.window_id.clone(),
        source_monitor_id: win.monitor_id.clone(),
        target_monitor_id: target_monitor.monitor_id.clone(),
        old_scale,
        new_scale,
        old_physical_rect: old_physical,
        new_physical_rect: candidate_physical,
        new_logical_rect_dip: new_logical_dip,
        actions,
        reason_zh,
    };

    Ok((updated, entry))
}

pub fn diff_snapshots(
    base: &WorkspaceLayoutSnapshot,
    next: &WorkspaceLayoutSnapshot,
) -> LayoutDiffReport {
    let mut added_monitors = Vec::new();
    let mut removed_monitors = Vec::new();
    let mut rescaled_monitors = Vec::new();

    for (id, next_mon) in next.topology.monitors() {
        match base.topology.get(id) {
            None => added_monitors.push(id.clone()),
            Some(base_mon) => {
                if base_mon.scale != next_mon.scale {
                    rescaled_monitors.push((id.clone(), base_mon.scale, next_mon.scale));
                }
            }
        }
    }
    for id in base.topology.monitors().keys() {
        if !next.topology.monitors().contains_key(id) {
            removed_monitors.push(id.clone());
        }
    }

    let mut added_windows = Vec::new();
    let mut removed_windows = Vec::new();
    let mut moved_windows = Vec::new();

    for (id, next_win) in &next.windows {
        match base.windows.get(id) {
            None => added_windows.push(id.clone()),
            Some(base_win) => {
                if base_win.monitor_id != next_win.monitor_id
                    || base_win.physical_rect_px != next_win.physical_rect_px
                    || base_win.captured_scale != next_win.captured_scale
                {
                    moved_windows.push(id.clone());
                }
            }
        }
    }
    for id in base.windows.keys() {
        if !next.windows.contains_key(id) {
            removed_windows.push(id.clone());
        }
    }

    let mut added_panels = Vec::new();
    let mut removed_panels = Vec::new();
    let mut redocked_panels = Vec::new();

    for (id, next_panel) in &next.panels {
        match base.panels.get(id) {
            None => added_panels.push(id.clone()),
            Some(base_panel) => {
                if base_panel.target_window_id != next_panel.target_window_id
                    || base_panel.dock_zone != next_panel.dock_zone
                    || base_panel.dock_order != next_panel.dock_order
                {
                    redocked_panels.push(id.clone());
                }
            }
        }
    }
    for id in base.panels.keys() {
        if !next.panels.contains_key(id) {
            removed_panels.push(id.clone());
        }
    }

    let summary_zh = format!(
        "差异对比：显示器(+{} -{} 缩放变更{})，窗口(+{} -{} 变动{})，面板(+{} -{} 重停靠{})",
        added_monitors.len(),
        removed_monitors.len(),
        rescaled_monitors.len(),
        added_windows.len(),
        removed_windows.len(),
        moved_windows.len(),
        added_panels.len(),
        removed_panels.len(),
        redocked_panels.len()
    );

    LayoutDiffReport {
        added_monitors,
        removed_monitors,
        rescaled_monitors,
        added_windows,
        removed_windows,
        moved_windows,
        added_panels,
        removed_panels,
        redocked_panels,
        summary_zh,
    }
}

#[cfg(test)]
mod tests;
