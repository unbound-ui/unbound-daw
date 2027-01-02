use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const BASE_DPI: f64 = 96.0;
const MIN_ALLOWED_SCALE: f64 = 0.5;
const MAX_ALLOWED_SCALE: f64 = 4.0;
const DEFAULT_HYSTERESIS_RATIO: f64 = 0.15;
const DEFAULT_MIN_DWELL_MS: u64 = 120;
const MAX_AUDIT_ENTRIES: usize = 256;
const TITLE_BAR_MIN_VISIBLE_LOGICAL: f64 = 32.0;

#[derive(Debug, Clone, PartialEq)]
pub enum DpiHandoffError {
    InvalidScaleFactor {
        value: f64,
        reason: String,
    },
    InvalidDpi {
        dpi: u32,
    },
    InvalidDimension {
        label: String,
        value: String,
    },
    EmptyMonitorId,
    DuplicateMonitorId {
        monitor_id: String,
    },
    MonitorNotFound {
        monitor_id: String,
    },
    EmptyWindowId,
    DuplicateWindowId {
        window_id: String,
    },
    WindowNotFound {
        window_id: String,
    },
    EmptyTopology,
    InvalidRect {
        label: String,
    },
    WorkAreaOutOfBounds {
        monitor_id: String,
    },
    MonitorOverlap {
        first_id: String,
        second_id: String,
    },
    PrimaryMonitorConflict {
        first_id: String,
        second_id: String,
    },
    MissingPrimaryMonitor,
    SameMonitorHandoff {
        window_id: String,
        monitor_id: String,
    },
    TimestampRegression {
        window_id: String,
        previous_ms: u64,
        received_ms: u64,
    },
    InvalidStateTransition {
        window_id: String,
        phase: String,
        action: String,
    },
    PluginScaleConstraintViolation {
        plugin_id: String,
        detail: String,
    },
    CoordinateOutOfBounds {
        detail: String,
    },
    InvalidPolicy {
        detail: String,
    },
}

impl fmt::Display for DpiHandoffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidScaleFactor { value, reason } => {
                write!(f, "缩放系数无效（{}）：{}", value, reason)
            }
            Self::InvalidDpi { dpi } => {
                write!(f, "显示器 DPI 值越界：{}（允许范围 48..=384）", dpi)
            }
            Self::InvalidDimension { label, value } => {
                write!(f, "尺寸参数「{}」非法：{}", label, value)
            }
            Self::EmptyMonitorId => write!(f, "显示器标识不能为空"),
            Self::DuplicateMonitorId { monitor_id } => {
                write!(f, "存在重复的显示器标识：{}", monitor_id)
            }
            Self::MonitorNotFound { monitor_id } => {
                write!(f, "未找到指定的显示器：{}", monitor_id)
            }
            Self::EmptyWindowId => write!(f, "插件窗口标识不能为空"),
            Self::DuplicateWindowId { window_id } => {
                write!(f, "存在重复的插件窗口标识：{}", window_id)
            }
            Self::WindowNotFound { window_id } => {
                write!(f, "未找到指定的插件窗口：{}", window_id)
            }
            Self::EmptyTopology => write!(f, "多屏显示器拓扑不能为空"),
            Self::InvalidRect { label } => write!(f, "矩形区域「{}」宽高必须大于零", label),
            Self::WorkAreaOutOfBounds { monitor_id } => {
                write!(f, "显示器 {} 的工作区超出物理边界", monitor_id)
            }
            Self::MonitorOverlap {
                first_id,
                second_id,
            } => {
                write!(f, "显示器 {} 与 {} 的物理区域存在重叠", first_id, second_id)
            }
            Self::PrimaryMonitorConflict {
                first_id,
                second_id,
            } => {
                write!(f, "主显示器标记冲突：{} 与 {}", first_id, second_id)
            }
            Self::MissingPrimaryMonitor => write!(f, "显示器拓扑中缺少主显示器"),
            Self::SameMonitorHandoff {
                window_id,
                monitor_id,
            } => {
                write!(
                    f,
                    "插件窗口 {} 已位于显示器 {}，无需跨屏迁移",
                    window_id, monitor_id
                )
            }
            Self::TimestampRegression {
                window_id,
                previous_ms,
                received_ms,
            } => {
                write!(
                    f,
                    "插件窗口 {} 时间戳回退：上次 {} ms，本次 {} ms",
                    window_id, previous_ms, received_ms
                )
            }
            Self::InvalidStateTransition {
                window_id,
                phase,
                action,
            } => {
                write!(
                    f,
                    "插件窗口 {} 当前处于「{}」阶段，无法执行「{}」",
                    window_id, phase, action
                )
            }
            Self::PluginScaleConstraintViolation { plugin_id, detail } => {
                write!(f, "插件 {} 缩放约束校验失败：{}", plugin_id, detail)
            }
            Self::CoordinateOutOfBounds { detail } => {
                write!(f, "坐标换算超出安全范围：{}", detail)
            }
            Self::InvalidPolicy { detail } => write!(f, "迁移策略配置非法：{}", detail),
        }
    }
}

impl std::error::Error for DpiHandoffError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoundingMode {
    RoundNearest,
    Floor,
    Ceil,
    RoundHalfAwayFromZero,
}

impl RoundingMode {
    pub fn apply(self, value: f64) -> f64 {
        match self {
            Self::RoundNearest => value.round_ties_even(),
            Self::Floor => value.floor(),
            Self::Ceil => value.ceil(),
            Self::RoundHalfAwayFromZero => value.round(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaleFactor(f64);

impl ScaleFactor {
    pub fn new(value: f64) -> Result<Self, DpiHandoffError> {
        if !value.is_finite() {
            return Err(DpiHandoffError::InvalidScaleFactor {
                value,
                reason: "必须为有限实数".to_string(),
            });
        }
        if value < MIN_ALLOWED_SCALE || value > MAX_ALLOWED_SCALE {
            return Err(DpiHandoffError::InvalidScaleFactor {
                value,
                reason: format!(
                    "超出允许范围 [{:.2}, {:.2}]",
                    MIN_ALLOWED_SCALE, MAX_ALLOWED_SCALE
                ),
            });
        }
        Ok(Self(value))
    }

    pub fn from_dpi(dpi: u32) -> Result<Self, DpiHandoffError> {
        if !(48..=384).contains(&dpi) {
            return Err(DpiHandoffError::InvalidDpi { dpi });
        }
        Self::new(f64::from(dpi) / BASE_DPI)
    }

    pub fn value(self) -> f64 {
        self.0
    }

    pub fn dpi_rounded(self) -> u32 {
        (self.0 * BASE_DPI).round() as u32
    }

    pub fn percent_u32(self) -> u32 {
        (self.0 * 100.0).round() as u32
    }

    pub fn approx_eq(self, other: Self, epsilon: f64) -> bool {
        (self.0 - other.0).abs() <= epsilon
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PhysicalPoint {
    pub x: i32,
    pub y: i32,
}

impl PhysicalPoint {
    pub fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PhysicalSize {
    pub width: u32,
    pub height: u32,
}

impl PhysicalSize {
    pub fn new(width: u32, height: u32) -> Result<Self, DpiHandoffError> {
        if width == 0 || height == 0 {
            return Err(DpiHandoffError::InvalidDimension {
                label: "物理尺寸".to_string(),
                value: format!("{}x{}", width, height),
            });
        }
        Ok(Self { width, height })
    }

    pub fn area(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PhysicalRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl PhysicalRect {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> Result<Self, DpiHandoffError> {
        if width == 0 || height == 0 {
            return Err(DpiHandoffError::InvalidRect {
                label: format!("({}, {}, {}x{})", x, y, width, height),
            });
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

    pub fn area(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }

    pub fn origin(self) -> PhysicalPoint {
        PhysicalPoint {
            x: self.x,
            y: self.y,
        }
    }

    pub fn size(self) -> PhysicalSize {
        PhysicalSize {
            width: self.width,
            height: self.height,
        }
    }

    pub fn center(self) -> PhysicalPoint {
        let cx = i64::from(self.x) + i64::from(self.width) / 2;
        let cy = i64::from(self.y) + i64::from(self.height) / 2;
        PhysicalPoint {
            x: clamp_i64_to_i32(cx),
            y: clamp_i64_to_i32(cy),
        }
    }

    pub fn contains_point(self, pt: PhysicalPoint) -> bool {
        let px = i64::from(pt.x);
        let py = i64::from(pt.y);
        px >= i64::from(self.x)
            && px < self.right()
            && py >= i64::from(self.y)
            && py < self.bottom()
    }

    pub fn contains_rect(self, inner: Self) -> bool {
        i64::from(inner.x) >= i64::from(self.x)
            && i64::from(inner.y) >= i64::from(self.y)
            && inner.right() <= self.right()
            && inner.bottom() <= self.bottom()
    }

    pub fn intersection_area(self, other: Self) -> u64 {
        let left = i64::from(self.x).max(i64::from(other.x));
        let top = i64::from(self.y).max(i64::from(other.y));
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        if right <= left || bottom <= top {
            return 0;
        }
        (right - left) as u64 * (bottom - top) as u64
    }

    pub fn overlap_ratio_of_self(self, other: Self) -> f64 {
        let total = self.area();
        if total == 0 {
            return 0.0;
        }
        self.intersection_area(other) as f64 / total as f64
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalPoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalSize {
    pub width: f64,
    pub height: f64,
}

impl LogicalSize {
    pub fn new(width: f64, height: f64) -> Result<Self, DpiHandoffError> {
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            return Err(DpiHandoffError::InvalidDimension {
                label: "逻辑尺寸".to_string(),
                value: format!("{}x{}", width, height),
            });
        }
        Ok(Self { width, height })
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
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Result<Self, DpiHandoffError> {
        if !x.is_finite()
            || !y.is_finite()
            || !width.is_finite()
            || !height.is_finite()
            || width <= 0.0
            || height <= 0.0
        {
            return Err(DpiHandoffError::InvalidRect {
                label: format!("({}, {}, {}x{})", x, y, width, height),
            });
        }
        Ok(Self {
            x,
            y,
            width,
            height,
        })
    }

    pub fn size(self) -> LogicalSize {
        LogicalSize {
            width: self.width,
            height: self.height,
        }
    }
}

fn clamp_i64_to_i32(value: i64) -> i32 {
    if value < i64::from(i32::MIN) {
        i32::MIN
    } else if value > i64::from(i32::MAX) {
        i32::MAX
    } else {
        value as i32
    }
}

fn checked_f64_to_i32(value: f64, label: &str) -> Result<i32, DpiHandoffError> {
    if !value.is_finite() || value < f64::from(i32::MIN) || value > f64::from(i32::MAX) {
        return Err(DpiHandoffError::CoordinateOutOfBounds {
            detail: format!("{}={} 无法安全转换为 i32", label, value),
        });
    }
    Ok(value as i32)
}

fn checked_f64_to_u32_nonzero(value: f64, label: &str) -> Result<u32, DpiHandoffError> {
    if !value.is_finite() || value > f64::from(u32::MAX) {
        return Err(DpiHandoffError::CoordinateOutOfBounds {
            detail: format!("{}={} 无法安全转换为 u32", label, value),
        });
    }
    if value < 1.0 {
        return Ok(1);
    }
    Ok(value as u32)
}

pub fn physical_to_logical_point(pt: PhysicalPoint, scale: ScaleFactor) -> LogicalPoint {
    let s = scale.value();
    LogicalPoint {
        x: f64::from(pt.x) / s,
        y: f64::from(pt.y) / s,
    }
}

pub fn logical_to_physical_point(
    pt: LogicalPoint,
    scale: ScaleFactor,
    rounding: RoundingMode,
) -> Result<PhysicalPoint, DpiHandoffError> {
    let s = scale.value();
    let px = rounding.apply(pt.x * s);
    let py = rounding.apply(pt.y * s);
    Ok(PhysicalPoint {
        x: checked_f64_to_i32(px, "x")?,
        y: checked_f64_to_i32(py, "y")?,
    })
}

pub fn physical_to_logical_size(size: PhysicalSize, scale: ScaleFactor) -> LogicalSize {
    let s = scale.value();
    LogicalSize {
        width: f64::from(size.width) / s,
        height: f64::from(size.height) / s,
    }
}

pub fn logical_to_physical_size(
    size: LogicalSize,
    scale: ScaleFactor,
    rounding: RoundingMode,
) -> Result<PhysicalSize, DpiHandoffError> {
    let s = scale.value();
    let w = checked_f64_to_u32_nonzero(rounding.apply(size.width * s), "width")?;
    let h = checked_f64_to_u32_nonzero(rounding.apply(size.height * s), "height")?;
    PhysicalSize::new(w, h)
}

pub fn physical_to_logical_rect(rect: PhysicalRect, scale: ScaleFactor) -> LogicalRect {
    let s = scale.value();
    LogicalRect {
        x: f64::from(rect.x) / s,
        y: f64::from(rect.y) / s,
        width: f64::from(rect.width) / s,
        height: f64::from(rect.height) / s,
    }
}

pub fn logical_to_physical_rect(
    rect: LogicalRect,
    scale: ScaleFactor,
    rounding: RoundingMode,
) -> Result<PhysicalRect, DpiHandoffError> {
    let origin = logical_to_physical_point(
        LogicalPoint {
            x: rect.x,
            y: rect.y,
        },
        scale,
        rounding,
    )?;
    let size = logical_to_physical_size(rect.size(), scale, rounding)?;
    PhysicalRect::new(origin.x, origin.y, size.width, size.height)
}

pub fn convert_rect_between_monitors(
    rect: PhysicalRect,
    source_origin: PhysicalPoint,
    target_origin: PhysicalPoint,
    source_scale: ScaleFactor,
    target_scale: ScaleFactor,
    rounding: RoundingMode,
) -> Result<PhysicalRect, DpiHandoffError> {
    let rel_x = (i64::from(rect.x) - i64::from(source_origin.x)) as f64;
    let rel_y = (i64::from(rect.y) - i64::from(source_origin.y)) as f64;
    let logical_rel = LogicalPoint {
        x: rel_x / source_scale.value(),
        y: rel_y / source_scale.value(),
    };
    let logical_size = physical_to_logical_size(rect.size(), source_scale);
    let phys_rel = logical_to_physical_point(logical_rel, target_scale, rounding)?;
    let phys_size = logical_to_physical_size(logical_size, target_scale, rounding)?;
    let abs_x = checked_f64_to_i32(
        (i64::from(target_origin.x) + i64::from(phys_rel.x)) as f64,
        "target_x",
    )?;
    let abs_y = checked_f64_to_i32(
        (i64::from(target_origin.y) + i64::from(phys_rel.y)) as f64,
        "target_y",
    )?;
    PhysicalRect::new(abs_x, abs_y, phys_size.width, phys_size.height)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonitorOrientation {
    Landscape,
    Portrait,
    LandscapeFlipped,
    PortraitFlipped,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorDescriptor {
    pub monitor_id: String,
    pub display_name: String,
    pub physical_bounds: PhysicalRect,
    pub work_area: PhysicalRect,
    pub scale_factor: ScaleFactor,
    pub dpi_x: u32,
    pub dpi_y: u32,
    pub refresh_rate_mhz: u32,
    pub is_primary: bool,
    pub orientation: MonitorOrientation,
}

impl MonitorDescriptor {
    pub fn validate(&self) -> Result<(), DpiHandoffError> {
        if self.monitor_id.trim().is_empty() {
            return Err(DpiHandoffError::EmptyMonitorId);
        }
        if !(48..=384).contains(&self.dpi_x) {
            return Err(DpiHandoffError::InvalidDpi { dpi: self.dpi_x });
        }
        if !(48..=384).contains(&self.dpi_y) {
            return Err(DpiHandoffError::InvalidDpi { dpi: self.dpi_y });
        }
        if self.refresh_rate_mhz == 0 {
            return Err(DpiHandoffError::InvalidDimension {
                label: "刷新率(mHz)".to_string(),
                value: self.refresh_rate_mhz.to_string(),
            });
        }
        if !self.physical_bounds.contains_rect(self.work_area) {
            return Err(DpiHandoffError::WorkAreaOutOfBounds {
                monitor_id: self.monitor_id.clone(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorTopology {
    monitors: BTreeMap<String, MonitorDescriptor>,
    primary_id: String,
}

impl MonitorTopology {
    pub fn new(descriptors: Vec<MonitorDescriptor>) -> Result<Self, DpiHandoffError> {
        if descriptors.is_empty() {
            return Err(DpiHandoffError::EmptyTopology);
        }
        let mut monitors = BTreeMap::new();
        let mut primary_id: Option<String> = None;
        for desc in descriptors {
            desc.validate()?;
            if monitors.contains_key(&desc.monitor_id) {
                return Err(DpiHandoffError::DuplicateMonitorId {
                    monitor_id: desc.monitor_id,
                });
            }
            if desc.is_primary {
                if let Some(existing) = &primary_id {
                    return Err(DpiHandoffError::PrimaryMonitorConflict {
                        first_id: existing.clone(),
                        second_id: desc.monitor_id.clone(),
                    });
                }
                primary_id = Some(desc.monitor_id.clone());
            }
            monitors.insert(desc.monitor_id.clone(), desc);
        }
        let primary_id = primary_id.ok_or(DpiHandoffError::MissingPrimaryMonitor)?;

        let ids: Vec<String> = monitors.keys().cloned().collect();
        for i in 0..ids.len() {
            for j in (i + 1)..ids.len() {
                if let (Some(a), Some(b)) = (monitors.get(&ids[i]), monitors.get(&ids[j]))
                    && a.physical_bounds.intersection_area(b.physical_bounds) > 0
                {
                    return Err(DpiHandoffError::MonitorOverlap {
                        first_id: a.monitor_id.clone(),
                        second_id: b.monitor_id.clone(),
                    });
                }
            }
        }
        Ok(Self {
            monitors,
            primary_id,
        })
    }

    pub fn primary(&self) -> Result<&MonitorDescriptor, DpiHandoffError> {
        self.monitors
            .get(&self.primary_id)
            .ok_or(DpiHandoffError::MissingPrimaryMonitor)
    }

    pub fn get(&self, monitor_id: &str) -> Option<&MonitorDescriptor> {
        self.monitors.get(monitor_id)
    }

    pub fn monitors(&self) -> &BTreeMap<String, MonitorDescriptor> {
        &self.monitors
    }

    pub fn len(&self) -> usize {
        self.monitors.len()
    }

    pub fn is_empty(&self) -> bool {
        self.monitors.is_empty()
    }

    pub fn monitor_at_point(&self, point: PhysicalPoint) -> Option<&MonitorDescriptor> {
        self.monitors
            .values()
            .find(|m| m.physical_bounds.contains_point(point))
    }

    pub fn best_overlap_monitor(
        &self,
        rect: PhysicalRect,
        current_monitor_id: Option<&str>,
        hysteresis_ratio: f64,
    ) -> Result<(&MonitorDescriptor, f64, bool), DpiHandoffError> {
        let mut best: Option<(&MonitorDescriptor, f64)> = None;
        let mut current_ratio = 0.0;
        let mut current_desc: Option<&MonitorDescriptor> = None;

        for desc in self.monitors.values() {
            let ratio = rect.overlap_ratio_of_self(desc.physical_bounds);
            if current_monitor_id == Some(desc.monitor_id.as_str()) {
                current_ratio = ratio;
                current_desc = Some(desc);
            }
            match best {
                None => best = Some((desc, ratio)),
                Some((prev, prev_ratio)) => {
                    let is_better = ratio > prev_ratio + 1e-9
                        || ((ratio - prev_ratio).abs() <= 1e-9
                            && (desc.is_primary && !prev.is_primary));
                    if is_better {
                        best = Some((desc, ratio));
                    }
                }
            }
        }

        let (winner, winner_ratio) = best.ok_or(DpiHandoffError::EmptyTopology)?;
        if winner_ratio <= 0.0 {
            let primary = self.primary()?;
            return Ok((primary, 0.0, false));
        }

        if let Some(cur) = current_desc
            && cur.monitor_id != winner.monitor_id
            && current_ratio > 0.0
            && (winner_ratio - current_ratio) < hysteresis_ratio
        {
            return Ok((cur, current_ratio, true));
        }
        Ok((winner, winner_ratio, false))
    }

    pub fn desktop_bounding_rect(&self) -> Result<PhysicalRect, DpiHandoffError> {
        let mut iter = self.monitors.values();
        let first = iter.next().ok_or(DpiHandoffError::EmptyTopology)?;
        let mut min_x = i64::from(first.physical_bounds.x);
        let mut min_y = i64::from(first.physical_bounds.y);
        let mut max_x = first.physical_bounds.right();
        let mut max_y = first.physical_bounds.bottom();
        for desc in iter {
            min_x = min_x.min(i64::from(desc.physical_bounds.x));
            min_y = min_y.min(i64::from(desc.physical_bounds.y));
            max_x = max_x.max(desc.physical_bounds.right());
            max_y = max_y.max(desc.physical_bounds.bottom());
        }
        let width = (max_x - min_x) as u32;
        let height = (max_y - min_y) as u32;
        PhysicalRect::new(
            clamp_i64_to_i32(min_x),
            clamp_i64_to_i32(min_y),
            width,
            height,
        )
    }

    pub fn clamp_rect_to_work_area(
        &self,
        rect: PhysicalRect,
        monitor_id: &str,
    ) -> Result<(PhysicalRect, bool), DpiHandoffError> {
        let monitor =
            self.monitors
                .get(monitor_id)
                .ok_or_else(|| DpiHandoffError::MonitorNotFound {
                    monitor_id: monitor_id.to_string(),
                })?;
        let work = monitor.work_area;
        let clamped_w = rect.width.min(work.width);
        let clamped_h = rect.height.min(work.height);
        let max_x = work.right() - i64::from(clamped_w);
        let max_y = work.bottom() - i64::from(clamped_h);
        let new_x = i64::from(rect.x).clamp(i64::from(work.x), max_x);
        let min_title_y = i64::from(work.y);
        let max_title_y = (work.bottom()
            - (TITLE_BAR_MIN_VISIBLE_LOGICAL * monitor.scale_factor.value()).round() as i64)
            .max(min_title_y);
        let new_y = i64::from(rect.y).clamp(min_title_y, max_y.max(max_title_y).min(max_y));
        let final_rect = PhysicalRect::new(
            clamp_i64_to_i32(new_x),
            clamp_i64_to_i32(new_y),
            clamped_w,
            clamped_h,
        )?;
        let changed = final_rect != rect;
        Ok((final_rect, changed))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginGuiFormat {
    Vst3,
    Clap,
    AudioUnit,
    Lv2,
    Internal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginScaleMode {
    DynamicPerMonitorV2,
    HostLogicalPassthrough,
    SystemDpiAware,
    FixedPixelFallback,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginScaleConstraints {
    pub min_scale: ScaleFactor,
    pub max_scale: ScaleFactor,
    pub discrete_steps: Vec<f64>,
    pub allow_non_integer: bool,
    pub preserve_aspect_ratio: bool,
    pub logical_min_size: LogicalSize,
    pub logical_max_size: LogicalSize,
}

impl PluginScaleConstraints {
    pub fn validate(&self, plugin_id: &str) -> Result<(), DpiHandoffError> {
        if self.min_scale.value() > self.max_scale.value() {
            return Err(DpiHandoffError::PluginScaleConstraintViolation {
                plugin_id: plugin_id.to_string(),
                detail: "最小缩放系数不能大于最大缩放系数".to_string(),
            });
        }
        if self.logical_min_size.width > self.logical_max_size.width
            || self.logical_min_size.height > self.logical_max_size.height
        {
            return Err(DpiHandoffError::PluginScaleConstraintViolation {
                plugin_id: plugin_id.to_string(),
                detail: "最小逻辑尺寸不能大于最大逻辑尺寸".to_string(),
            });
        }
        for step in &self.discrete_steps {
            let s = ScaleFactor::new(*step)?;
            if s.value() < self.min_scale.value() || s.value() > self.max_scale.value() {
                return Err(DpiHandoffError::PluginScaleConstraintViolation {
                    plugin_id: plugin_id.to_string(),
                    detail: format!("离散缩放档位 {} 超出插件允许范围", step),
                });
            }
        }
        Ok(())
    }

    pub fn negotiate_scale(
        &self,
        desired: ScaleFactor,
        mode: PluginScaleMode,
    ) -> Result<ScaleFactor, DpiHandoffError> {
        if mode == PluginScaleMode::FixedPixelFallback {
            return ScaleFactor::new(1.0);
        }
        let mut target = desired
            .value()
            .clamp(self.min_scale.value(), self.max_scale.value());
        if !self.discrete_steps.is_empty() {
            let mut best = self.discrete_steps[0];
            let mut best_dist = (best - target).abs();
            for step in &self.discrete_steps {
                let d = (step - target).abs();
                if d < best_dist - 1e-9 || ((d - best_dist).abs() <= 1e-9 && *step < best) {
                    best = *step;
                    best_dist = d;
                }
            }
            target = best;
        } else if !self.allow_non_integer {
            target = target
                .round()
                .clamp(self.min_scale.value(), self.max_scale.value());
        }
        ScaleFactor::new(target)
    }

    pub fn clamp_logical_size(&self, size: LogicalSize) -> LogicalSize {
        let mut w = size
            .width
            .clamp(self.logical_min_size.width, self.logical_max_size.width);
        let mut h = size
            .height
            .clamp(self.logical_min_size.height, self.logical_max_size.height);
        if self.preserve_aspect_ratio && size.width > 0.0 && size.height > 0.0 {
            let ratio_w = w / size.width;
            let ratio_h = h / size.height;
            let factor = ratio_w.min(ratio_h);
            w = (size.width * factor)
                .clamp(self.logical_min_size.width, self.logical_max_size.width);
            h = (size.height * factor)
                .clamp(self.logical_min_size.height, self.logical_max_size.height);
        }
        LogicalSize {
            width: w,
            height: h,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnchorMode {
    TopLeft,
    Center,
    CursorRelative,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindowHandoffPolicy {
    pub hysteresis_ratio: f64,
    pub min_dwell_ms: u64,
    pub rounding_mode: RoundingMode,
    pub clamp_to_work_area: bool,
    pub anchor_mode: AnchorMode,
    pub scale_change_epsilon: f64,
}

impl Default for WindowHandoffPolicy {
    fn default() -> Self {
        Self {
            hysteresis_ratio: DEFAULT_HYSTERESIS_RATIO,
            min_dwell_ms: DEFAULT_MIN_DWELL_MS,
            rounding_mode: RoundingMode::RoundHalfAwayFromZero,
            clamp_to_work_area: true,
            anchor_mode: AnchorMode::TopLeft,
            scale_change_epsilon: 0.005,
        }
    }
}

impl WindowHandoffPolicy {
    pub fn validate(&self) -> Result<(), DpiHandoffError> {
        if !self.hysteresis_ratio.is_finite()
            || self.hysteresis_ratio < 0.0
            || self.hysteresis_ratio >= 0.5
        {
            return Err(DpiHandoffError::InvalidPolicy {
                detail: "滞回阈值必须位于 [0.0, 0.5) 区间".to_string(),
            });
        }
        if !self.scale_change_epsilon.is_finite()
            || self.scale_change_epsilon < 0.0
            || self.scale_change_epsilon > 0.25
        {
            return Err(DpiHandoffError::InvalidPolicy {
                detail: "缩放容差必须位于 [0.0, 0.25] 区间".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HandoffPhase {
    Idle,
    PendingCrossMonitor,
    AwaitingPluginResize,
    Committed,
    RolledBack,
    SuppressedHysteresis,
}

impl HandoffPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::PendingCrossMonitor => "待跨屏迁移",
            Self::AwaitingPluginResize => "等待插件重绘",
            Self::Committed => "已提交",
            Self::RolledBack => "已回滚",
            Self::SuppressedHysteresis => "滞回抑制",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HandoffReason {
    UserDrag,
    DisplayReconfigured,
    ScaleChangedInPlace,
    MonitorHotUnplug,
    RestoreSession,
}

impl HandoffReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UserDrag => "用户拖拽",
            Self::DisplayReconfigured => "显示配置变更",
            Self::ScaleChangedInPlace => "原地缩放变更",
            Self::MonitorHotUnplug => "显示器热拔出",
            Self::RestoreSession => "会话恢复",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindowRecord {
    pub window_id: String,
    pub plugin_id: String,
    pub format: PluginGuiFormat,
    pub scale_mode: PluginScaleMode,
    pub constraints: PluginScaleConstraints,
    pub current_monitor_id: String,
    pub logical_rect: LogicalRect,
    pub physical_rect: PhysicalRect,
    pub applied_scale: ScaleFactor,
    pub last_handoff_ms: u64,
    pub phase: HandoffPhase,
    pub handoff_count: u64,
    pub rollback_count: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HandoffRequest {
    pub window_id: String,
    pub target_physical_rect: PhysicalRect,
    pub suggested_scale: Option<ScaleFactor>,
    pub cursor_physical: Option<PhysicalPoint>,
    pub timestamp_ms: u64,
    pub reason: HandoffReason,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HandoffPlan {
    pub window_id: String,
    pub from_monitor_id: String,
    pub to_monitor_id: String,
    pub source_scale: ScaleFactor,
    pub target_scale: ScaleFactor,
    pub clamped_physical_rect: PhysicalRect,
    pub new_logical_rect: LogicalRect,
    pub plugin_requested_physical_size: PhysicalSize,
    pub anchor_delta_x: i32,
    pub anchor_delta_y: i32,
    pub overlap_ratio: f64,
    pub phase: HandoffPhase,
    pub requires_surface_recreate: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HandoffAuditEntry {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub window_id: String,
    pub from_monitor_id: String,
    pub to_monitor_id: String,
    pub source_scale_pct: u32,
    pub target_scale_pct: u32,
    pub phase: HandoffPhase,
    pub reason: HandoffReason,
    pub note: String,
}

pub struct DpiHandoffCoordinator {
    topology: MonitorTopology,
    policy: WindowHandoffPolicy,
    windows: BTreeMap<String, WindowRecord>,
    audit_log: Vec<HandoffAuditEntry>,
    next_seq: u64,
    pending_plans: BTreeMap<String, HandoffPlan>,
}

impl DpiHandoffCoordinator {
    pub fn new(
        topology: MonitorTopology,
        policy: WindowHandoffPolicy,
    ) -> Result<Self, DpiHandoffError> {
        policy.validate()?;
        Ok(Self {
            topology,
            policy,
            windows: BTreeMap::new(),
            audit_log: Vec::new(),
            next_seq: 1,
            pending_plans: BTreeMap::new(),
        })
    }

    pub fn topology(&self) -> &MonitorTopology {
        &self.topology
    }

    pub fn policy(&self) -> &WindowHandoffPolicy {
        &self.policy
    }

    pub fn windows(&self) -> &BTreeMap<String, WindowRecord> {
        &self.windows
    }

    pub fn audit_log(&self) -> &[HandoffAuditEntry] {
        &self.audit_log
    }

    #[allow(clippy::too_many_arguments)]
    pub fn register_window(
        &mut self,
        window_id: String,
        plugin_id: String,
        format: PluginGuiFormat,
        scale_mode: PluginScaleMode,
        constraints: PluginScaleConstraints,
        initial_monitor_id: Option<String>,
        desired_logical_size: LogicalSize,
        initial_origin_physical: Option<PhysicalPoint>,
        timestamp_ms: u64,
    ) -> Result<&WindowRecord, DpiHandoffError> {
        if window_id.trim().is_empty() {
            return Err(DpiHandoffError::EmptyWindowId);
        }
        if self.windows.contains_key(&window_id) {
            return Err(DpiHandoffError::DuplicateWindowId { window_id });
        }
        constraints.validate(&plugin_id)?;

        let monitor = match initial_monitor_id {
            Some(ref id) => {
                self.topology
                    .get(id)
                    .ok_or_else(|| DpiHandoffError::MonitorNotFound {
                        monitor_id: id.clone(),
                    })?
            }
            None => self.topology.primary()?,
        };
        let applied_scale = constraints.negotiate_scale(monitor.scale_factor, scale_mode)?;
        let clamped_logical_size = constraints.clamp_logical_size(desired_logical_size);
        let phys_size = logical_to_physical_size(
            clamped_logical_size,
            applied_scale,
            self.policy.rounding_mode,
        )?;
        let origin = match initial_origin_physical {
            Some(pt) => pt,
            None => monitor.work_area.origin(),
        };
        let raw_rect = PhysicalRect::new(origin.x, origin.y, phys_size.width, phys_size.height)?;
        let physical_rect = if self.policy.clamp_to_work_area {
            self.topology
                .clamp_rect_to_work_area(raw_rect, &monitor.monitor_id)?
                .0
        } else {
            raw_rect
        };
        let logical_rect = physical_to_logical_rect(physical_rect, applied_scale);

        let record = WindowRecord {
            window_id: window_id.clone(),
            plugin_id,
            format,
            scale_mode,
            constraints,
            current_monitor_id: monitor.monitor_id.clone(),
            logical_rect,
            physical_rect,
            applied_scale,
            last_handoff_ms: timestamp_ms,
            phase: HandoffPhase::Idle,
            handoff_count: 0,
            rollback_count: 0,
        };
        self.windows.insert(window_id.clone(), record);
        self.windows
            .get(&window_id)
            .ok_or(DpiHandoffError::WindowNotFound { window_id })
    }

    pub fn unregister_window(&mut self, window_id: &str) -> Result<WindowRecord, DpiHandoffError> {
        self.pending_plans.remove(window_id);
        self.windows
            .remove(window_id)
            .ok_or_else(|| DpiHandoffError::WindowNotFound {
                window_id: window_id.to_string(),
            })
    }

    pub fn plan_handoff(
        &mut self,
        request: &HandoffRequest,
    ) -> Result<HandoffPlan, DpiHandoffError> {
        let record = self
            .windows
            .get(&request.window_id)
            .ok_or_else(|| DpiHandoffError::WindowNotFound {
                window_id: request.window_id.clone(),
            })?
            .clone();

        if request.timestamp_ms < record.last_handoff_ms {
            return Err(DpiHandoffError::TimestampRegression {
                window_id: record.window_id,
                previous_ms: record.last_handoff_ms,
                received_ms: request.timestamp_ms,
            });
        }

        let (winner_monitor, overlap_ratio, hysteresis_suppressed) =
            self.topology.best_overlap_monitor(
                request.target_physical_rect,
                Some(&record.current_monitor_id),
                self.policy.hysteresis_ratio,
            )?;

        let mut warnings = Vec::new();
        let dwell_elapsed = request.timestamp_ms.saturating_sub(record.last_handoff_ms);
        let dwell_suppressed = request.reason == HandoffReason::UserDrag
            && record.current_monitor_id != winner_monitor.monitor_id
            && dwell_elapsed < self.policy.min_dwell_ms
            && record.handoff_count > 0;

        let target_monitor = if dwell_suppressed {
            warnings.push(format!(
                "距离上次迁移仅 {} ms，小于最小驻留 {} ms，本次保持当前显示器",
                dwell_elapsed, self.policy.min_dwell_ms
            ));
            match self.topology.get(&record.current_monitor_id) {
                Some(cur) => cur,
                None => winner_monitor,
            }
        } else {
            winner_monitor
        };

        let is_suppressed = hysteresis_suppressed || dwell_suppressed;
        if hysteresis_suppressed {
            warnings.push("跨屏重叠差未超过滞回阈值，已抑制屏幕切换闪烁".to_string());
        }

        let desired_scale = match request.suggested_scale {
            Some(s) => s,
            None => target_monitor.scale_factor,
        };
        let target_scale = record
            .constraints
            .negotiate_scale(desired_scale, record.scale_mode)?;
        if !target_scale.approx_eq(desired_scale, 1e-4) {
            warnings.push(format!(
                "插件缩放系数已由 {}% 协商调整为 {}%",
                desired_scale.percent_u32(),
                target_scale.percent_u32()
            ));
        }

        let logical_size_before = record
            .constraints
            .clamp_logical_size(physical_to_logical_size(
                record.physical_rect.size(),
                record.applied_scale,
            ));
        let new_phys_size =
            logical_to_physical_size(logical_size_before, target_scale, self.policy.rounding_mode)?;

        let anchored_origin = compute_anchored_origin(
            request.target_physical_rect,
            new_phys_size,
            request.cursor_physical,
            self.policy.anchor_mode,
        );
        let unclipped_rect = PhysicalRect::new(
            anchored_origin.x,
            anchored_origin.y,
            new_phys_size.width,
            new_phys_size.height,
        )?;
        let (clamped_physical_rect, was_clamped) = if self.policy.clamp_to_work_area {
            self.topology
                .clamp_rect_to_work_area(unclipped_rect, &target_monitor.monitor_id)?
        } else {
            (unclipped_rect, false)
        };
        if was_clamped {
            warnings.push("窗口位置或尺寸已钳位到目标显示器工作区安全范围".to_string());
        }

        let new_logical_rect = physical_to_logical_rect(clamped_physical_rect, target_scale);
        let scale_changed = !record
            .applied_scale
            .approx_eq(target_scale, self.policy.scale_change_epsilon);
        let monitor_changed = record.current_monitor_id != target_monitor.monitor_id;
        let size_changed = record.physical_rect.size() != clamped_physical_rect.size();
        let requires_surface_recreate = scale_changed || size_changed;

        let phase = if is_suppressed {
            HandoffPhase::SuppressedHysteresis
        } else if !monitor_changed
            && !scale_changed
            && request.reason != HandoffReason::ScaleChangedInPlace
        {
            HandoffPhase::Committed
        } else {
            HandoffPhase::AwaitingPluginResize
        };

        let anchor_delta_x = clamp_i64_to_i32(
            i64::from(clamped_physical_rect.x) - i64::from(request.target_physical_rect.x),
        );
        let anchor_delta_y = clamp_i64_to_i32(
            i64::from(clamped_physical_rect.y) - i64::from(request.target_physical_rect.y),
        );

        let plan = HandoffPlan {
            window_id: record.window_id.clone(),
            from_monitor_id: record.current_monitor_id.clone(),
            to_monitor_id: target_monitor.monitor_id.clone(),
            source_scale: record.applied_scale,
            target_scale,
            clamped_physical_rect,
            new_logical_rect,
            plugin_requested_physical_size: clamped_physical_rect.size(),
            anchor_delta_x,
            anchor_delta_y,
            overlap_ratio,
            phase,
            requires_surface_recreate,
            warnings,
        };

        if let Some(win) = self.windows.get_mut(&record.window_id) {
            win.phase = phase;
            if phase == HandoffPhase::Committed {
                win.physical_rect = clamped_physical_rect;
                win.logical_rect = new_logical_rect;
                win.last_handoff_ms = request.timestamp_ms;
            }
        }
        if phase == HandoffPhase::AwaitingPluginResize {
            self.pending_plans
                .insert(record.window_id.clone(), plan.clone());
        }

        let note = if plan.warnings.is_empty() {
            "迁移计划已就绪".to_string()
        } else {
            plan.warnings.join("；")
        };
        self.push_audit(
            request.timestamp_ms,
            &plan.window_id,
            &plan.from_monitor_id,
            &plan.to_monitor_id,
            plan.source_scale.percent_u32(),
            plan.target_scale.percent_u32(),
            phase,
            request.reason,
            note,
        );
        Ok(plan)
    }

    pub fn commit_plugin_resize(
        &mut self,
        window_id: &str,
        actual_physical_size: PhysicalSize,
        timestamp_ms: u64,
    ) -> Result<&WindowRecord, DpiHandoffError> {
        let plan = match self.pending_plans.remove(window_id) {
            Some(p) => p,
            None => {
                let phase_str = match self.windows.get(window_id) {
                    Some(w) => w.phase.label_zh().to_string(),
                    None => "未知".to_string(),
                };
                return Err(DpiHandoffError::InvalidStateTransition {
                    window_id: window_id.to_string(),
                    phase: phase_str,
                    action: "提交插件重绘尺寸".to_string(),
                });
            }
        };

        let record =
            self.windows
                .get_mut(window_id)
                .ok_or_else(|| DpiHandoffError::WindowNotFound {
                    window_id: window_id.to_string(),
                })?;

        if timestamp_ms < record.last_handoff_ms {
            self.pending_plans.insert(window_id.to_string(), plan);
            return Err(DpiHandoffError::TimestampRegression {
                window_id: window_id.to_string(),
                previous_ms: record.last_handoff_ms,
                received_ms: timestamp_ms,
            });
        }

        let final_rect = PhysicalRect::new(
            plan.clamped_physical_rect.x,
            plan.clamped_physical_rect.y,
            actual_physical_size.width,
            actual_physical_size.height,
        )?;
        record.current_monitor_id = plan.to_monitor_id.clone();
        record.applied_scale = plan.target_scale;
        record.physical_rect = final_rect;
        record.logical_rect = physical_to_logical_rect(final_rect, plan.target_scale);
        record.last_handoff_ms = timestamp_ms;
        record.phase = HandoffPhase::Committed;
        record.handoff_count = record.handoff_count.saturating_add(1);

        let mismatch_note = if actual_physical_size != plan.plugin_requested_physical_size {
            format!(
                "插件实际返回 {}x{}，与请求 {}x{} 存在差异",
                actual_physical_size.width,
                actual_physical_size.height,
                plan.plugin_requested_physical_size.width,
                plan.plugin_requested_physical_size.height
            )
        } else {
            "插件重绘尺寸与迁移计划完全一致".to_string()
        };

        self.push_audit(
            timestamp_ms,
            window_id,
            &plan.from_monitor_id,
            &plan.to_monitor_id,
            plan.source_scale.percent_u32(),
            plan.target_scale.percent_u32(),
            HandoffPhase::Committed,
            HandoffReason::UserDrag,
            mismatch_note,
        );

        self.windows
            .get(window_id)
            .ok_or_else(|| DpiHandoffError::WindowNotFound {
                window_id: window_id.to_string(),
            })
    }

    pub fn rollback_handoff(
        &mut self,
        window_id: &str,
        timestamp_ms: u64,
        reason_zh: String,
    ) -> Result<&WindowRecord, DpiHandoffError> {
        let plan = match self.pending_plans.remove(window_id) {
            Some(p) => p,
            None => {
                let phase_str = match self.windows.get(window_id) {
                    Some(w) => w.phase.label_zh().to_string(),
                    None => "未知".to_string(),
                };
                return Err(DpiHandoffError::InvalidStateTransition {
                    window_id: window_id.to_string(),
                    phase: phase_str,
                    action: "回滚迁移".to_string(),
                });
            }
        };
        let audit_ts = {
            let record =
                self.windows
                    .get_mut(window_id)
                    .ok_or_else(|| DpiHandoffError::WindowNotFound {
                        window_id: window_id.to_string(),
                    })?;
            record.phase = HandoffPhase::RolledBack;
            record.rollback_count = record.rollback_count.saturating_add(1);
            record.last_handoff_ms = timestamp_ms.max(record.last_handoff_ms);
            record.last_handoff_ms
        };

        self.push_audit(
            audit_ts,
            window_id,
            &plan.to_monitor_id,
            &plan.from_monitor_id,
            plan.target_scale.percent_u32(),
            plan.source_scale.percent_u32(),
            HandoffPhase::RolledBack,
            HandoffReason::DisplayReconfigured,
            reason_zh,
        );
        self.windows
            .get(window_id)
            .ok_or_else(|| DpiHandoffError::WindowNotFound {
                window_id: window_id.to_string(),
            })
    }

    pub fn update_topology(
        &mut self,
        new_topology: MonitorTopology,
        timestamp_ms: u64,
    ) -> Result<Vec<HandoffPlan>, DpiHandoffError> {
        let old_ids: BTreeSet<String> = self.topology.monitors().keys().cloned().collect();
        let new_ids: BTreeSet<String> = new_topology.monitors().keys().cloned().collect();
        let removed_ids: BTreeSet<String> = old_ids.difference(&new_ids).cloned().collect();

        let primary_id = new_topology.primary()?.monitor_id.clone();
        self.topology = new_topology;

        let win_ids: Vec<String> = self.windows.keys().cloned().collect();
        let mut plans = Vec::new();
        for win_id in win_ids {
            let (cur_mon, cur_rect, cur_scale) = match self.windows.get(&win_id) {
                Some(w) => (
                    w.current_monitor_id.clone(),
                    w.physical_rect,
                    w.applied_scale,
                ),
                None => continue,
            };
            let is_removed = removed_ids.contains(&cur_mon);
            let target_mon_id = if is_removed {
                primary_id.clone()
            } else {
                cur_mon.clone()
            };
            let target_mon = match self.topology.get(&target_mon_id) {
                Some(m) => m,
                None => continue,
            };
            let needs_recalc = is_removed
                || !cur_scale.approx_eq(target_mon.scale_factor, self.policy.scale_change_epsilon);
            if !needs_recalc {
                continue;
            }
            let target_rect = if is_removed {
                let target_origin = target_mon.work_area.origin();
                PhysicalRect::new(
                    target_origin.x,
                    target_origin.y,
                    cur_rect.width,
                    cur_rect.height,
                )?
            } else {
                cur_rect
            };
            let req = HandoffRequest {
                window_id: win_id,
                target_physical_rect: target_rect,
                suggested_scale: Some(target_mon.scale_factor),
                cursor_physical: None,
                timestamp_ms,
                reason: if is_removed {
                    HandoffReason::MonitorHotUnplug
                } else {
                    HandoffReason::DisplayReconfigured
                },
            };
            plans.push(self.plan_handoff(&req)?);
        }
        Ok(plans)
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        let prime: u64 = 0x100000001b3;
        for (id, m) in self.topology.monitors() {
            hash = fnv1a_bytes(hash, prime, id.as_bytes());
            hash = fnv1a_bytes(hash, prime, &m.physical_bounds.x.to_le_bytes());
            hash = fnv1a_bytes(hash, prime, &m.physical_bounds.y.to_le_bytes());
            hash = fnv1a_bytes(hash, prime, &m.physical_bounds.width.to_le_bytes());
            hash = fnv1a_bytes(hash, prime, &m.physical_bounds.height.to_le_bytes());
            hash = fnv1a_bytes(hash, prime, &m.scale_factor.percent_u32().to_le_bytes());
        }
        for (id, w) in &self.windows {
            hash = fnv1a_bytes(hash, prime, id.as_bytes());
            hash = fnv1a_bytes(hash, prime, w.current_monitor_id.as_bytes());
            hash = fnv1a_bytes(hash, prime, &w.physical_rect.x.to_le_bytes());
            hash = fnv1a_bytes(hash, prime, &w.physical_rect.y.to_le_bytes());
            hash = fnv1a_bytes(hash, prime, &w.physical_rect.width.to_le_bytes());
            hash = fnv1a_bytes(hash, prime, &w.physical_rect.height.to_le_bytes());
            hash = fnv1a_bytes(hash, prime, &w.applied_scale.percent_u32().to_le_bytes());
            hash = fnv1a_bytes(hash, prime, &w.handoff_count.to_le_bytes());
            hash = fnv1a_bytes(hash, prime, &w.rollback_count.to_le_bytes());
        }
        hash
    }

    pub fn render_summary_zh(&self) -> String {
        let mut lines = Vec::new();
        let primary_name = match self.topology.primary() {
            Ok(m) => m.monitor_id.as_str(),
            Err(_) => "无",
        };
        lines.push(format!(
            "多屏拓扑：{} 台显示器（主屏：{}）",
            self.topology.len(),
            primary_name
        ));
        lines.push(format!(
            "已注册插件窗口：{} 个，待提交计划：{} 个，审计记录：{} 条",
            self.windows.len(),
            self.pending_plans.len(),
            self.audit_log.len()
        ));
        for w in self.windows.values() {
            lines.push(format!(
                "窗口 {}（插件 {}）：显示器 {}，缩放 {}%，物理 {}x{}，状态 {}，迁移 {} 次/回滚 {} 次",
                w.window_id,
                w.plugin_id,
                w.current_monitor_id,
                w.applied_scale.percent_u32(),
                w.physical_rect.width,
                w.physical_rect.height,
                w.phase.label_zh(),
                w.handoff_count,
                w.rollback_count
            ));
        }
        lines.push(format!("状态指纹：{:016x}", self.compute_checksum()));
        lines.join("\n")
    }

    #[allow(clippy::too_many_arguments)]
    fn push_audit(
        &mut self,
        timestamp_ms: u64,
        window_id: &str,
        from_monitor_id: &str,
        to_monitor_id: &str,
        source_scale_pct: u32,
        target_scale_pct: u32,
        phase: HandoffPhase,
        reason: HandoffReason,
        note: String,
    ) {
        if self.audit_log.len() >= MAX_AUDIT_ENTRIES {
            self.audit_log.remove(0);
        }
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.audit_log.push(HandoffAuditEntry {
            seq,
            timestamp_ms,
            window_id: window_id.to_string(),
            from_monitor_id: from_monitor_id.to_string(),
            to_monitor_id: to_monitor_id.to_string(),
            source_scale_pct,
            target_scale_pct,
            phase,
            reason,
            note,
        });
    }
}

fn compute_anchored_origin(
    target_rect: PhysicalRect,
    new_size: PhysicalSize,
    cursor_physical: Option<PhysicalPoint>,
    anchor: AnchorMode,
) -> PhysicalPoint {
    match anchor {
        AnchorMode::TopLeft => target_rect.origin(),
        AnchorMode::Center => {
            let cx = i64::from(target_rect.x) + i64::from(target_rect.width) / 2;
            let cy = i64::from(target_rect.y) + i64::from(target_rect.height) / 2;
            PhysicalPoint {
                x: clamp_i64_to_i32(cx - i64::from(new_size.width) / 2),
                y: clamp_i64_to_i32(cy - i64::from(new_size.height) / 2),
            }
        }
        AnchorMode::CursorRelative => match cursor_physical {
            Some(cursor) => {
                let rel_x = (f64::from(cursor.x) - f64::from(target_rect.x))
                    / f64::from(target_rect.width.max(1));
                let rel_y = (f64::from(cursor.y) - f64::from(target_rect.y))
                    / f64::from(target_rect.height.max(1));
                let nx = (f64::from(cursor.x) - rel_x.clamp(0.0, 1.0) * f64::from(new_size.width))
                    .round() as i64;
                let ny = (f64::from(cursor.y) - rel_y.clamp(0.0, 1.0) * f64::from(new_size.height))
                    .round() as i64;
                PhysicalPoint {
                    x: clamp_i64_to_i32(nx),
                    y: clamp_i64_to_i32(ny),
                }
            }
            None => target_rect.origin(),
        },
    }
}

fn fnv1a_bytes(mut hash: u64, prime: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(prime);
    }
    hash
}

#[cfg(test)]
mod tests;
