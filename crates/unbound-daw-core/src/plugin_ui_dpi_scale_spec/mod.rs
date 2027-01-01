use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const BASE_DPI: f64 = 96.0;
const MIN_SCALE_FACTOR: f64 = 0.5;
const MAX_SCALE_FACTOR: f64 = 4.0;
const DEFAULT_MIN_WIDTH: f64 = 320.0;
const DEFAULT_MIN_HEIGHT: f64 = 200.0;
const FLOAT_EPSILON: f64 = 1e-6;
const STANDARD_PRESETS: [f64; 8] = [1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0];

pub fn base_dpi() -> f64 {
    BASE_DPI
}

pub fn min_supported_scale() -> f64 {
    MIN_SCALE_FACTOR
}

pub fn max_supported_scale() -> f64 {
    MAX_SCALE_FACTOR
}

pub fn standard_scale_presets() -> [f64; 8] {
    STANDARD_PRESETS
}

pub fn default_min_plugin_width() -> f64 {
    DEFAULT_MIN_WIDTH
}

pub fn default_min_plugin_height() -> f64 {
    DEFAULT_MIN_HEIGHT
}

#[derive(Clone, Debug, PartialEq)]
pub enum DpiScaleSpecError {
    InvalidScaleFactor {
        value: f64,
    },
    InvalidSize {
        field: &'static str,
        width: f64,
        height: f64,
    },
    NonFiniteCoordinate {
        field: &'static str,
    },
    EmptyMonitorList,
    MonitorIdEmpty,
    DuplicateMonitorId {
        id: String,
    },
    MonitorNotFound {
        id: String,
    },
    InvalidMinMaxBounds {
        min_width: f64,
        min_height: f64,
        max_width: f64,
        max_height: f64,
    },
    InvalidAspectRatio {
        ratio: f64,
    },
    InvalidStep {
        step: f64,
    },
    InvalidMargin {
        margin: f64,
    },
}

impl fmt::Display for DpiScaleSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidScaleFactor { value } => {
                write!(
                    f,
                    "非法缩放倍率 {value}，有效范围为 [{MIN_SCALE_FACTOR}, {MAX_SCALE_FACTOR}] 且必须为有限数值"
                )
            }
            Self::InvalidSize {
                field,
                width,
                height,
            } => {
                write!(
                    f,
                    "字段 {field} 的尺寸无效：宽={width}，高={height}，宽高必须为正有限数值"
                )
            }
            Self::NonFiniteCoordinate { field } => {
                write!(f, "字段 {field} 包含非有限数值坐标或偏移")
            }
            Self::EmptyMonitorList => {
                write!(f, "显示器拓扑列表不能为空")
            }
            Self::MonitorIdEmpty => {
                write!(f, "显示器编号不能为空或仅包含空白字符")
            }
            Self::DuplicateMonitorId { id } => {
                write!(f, "显示器编号重复：{id}")
            }
            Self::MonitorNotFound { id } => {
                write!(f, "未找到编号为 {id} 的显示器")
            }
            Self::InvalidMinMaxBounds {
                min_width,
                min_height,
                max_width,
                max_height,
            } => {
                write!(
                    f,
                    "最小尺寸 ({min_width}x{min_height}) 不能大于最大尺寸 ({max_width}x{max_height})"
                )
            }
            Self::InvalidAspectRatio { ratio } => {
                write!(f, "无效宽高比 {ratio}，必须为正有限数值")
            }
            Self::InvalidStep { step } => {
                write!(f, "无效缩放步进值 {step}，必须为正有限数值")
            }
            Self::InvalidMargin { margin } => {
                write!(f, "无效最小可见边距 {margin}，必须为非负有限数值")
            }
        }
    }
}

impl Error for DpiScaleSpecError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaleFactor(f64);

impl ScaleFactor {
    pub fn new(value: f64) -> Result<Self, DpiScaleSpecError> {
        if !value.is_finite() || !(MIN_SCALE_FACTOR..=MAX_SCALE_FACTOR).contains(&value) {
            return Err(DpiScaleSpecError::InvalidScaleFactor { value });
        }
        Ok(Self(value))
    }

    pub fn from_dpi(dpi: f64) -> Result<Self, DpiScaleSpecError> {
        if !dpi.is_finite() || dpi <= 0.0 {
            return Err(DpiScaleSpecError::InvalidScaleFactor {
                value: dpi / BASE_DPI,
            });
        }
        Self::new(dpi / BASE_DPI)
    }

    pub fn value(self) -> f64 {
        self.0
    }

    pub fn to_dpi(self) -> f64 {
        self.0 * BASE_DPI
    }

    pub fn snap_to_step(self, step: f64) -> Result<Self, DpiScaleSpecError> {
        if !step.is_finite() || step <= 0.0 {
            return Err(DpiScaleSpecError::InvalidStep { step });
        }
        let snapped = (self.0 / step).round() * step;
        let clamped = snapped.clamp(MIN_SCALE_FACTOR, MAX_SCALE_FACTOR);
        Self::new(clamped)
    }

    pub fn nearest_preset(self) -> Self {
        let mut best = STANDARD_PRESETS[0];
        let mut best_diff = (self.0 - best).abs();
        for preset in STANDARD_PRESETS {
            let diff = (self.0 - preset).abs();
            if diff < best_diff {
                best = preset;
                best_diff = diff;
            }
        }
        Self(best)
    }
}

impl Default for ScaleFactor {
    fn default() -> Self {
        Self(1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DpiRoundingPolicy {
    Nearest,
    Floor,
    Ceil,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostResizeMode {
    Fixed,
    AspectLocked,
    Free,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogicalPoint {
    pub x: f64,
    pub y: f64,
}

impl LogicalPoint {
    pub fn new(x: f64, y: f64) -> Result<Self, DpiScaleSpecError> {
        if !x.is_finite() || !y.is_finite() {
            return Err(DpiScaleSpecError::NonFiniteCoordinate {
                field: "logical_point",
            });
        }
        Ok(Self { x, y })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysicalPoint {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogicalSize {
    pub width: f64,
    pub height: f64,
}

impl LogicalSize {
    pub fn new(width: f64, height: f64) -> Result<Self, DpiScaleSpecError> {
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            return Err(DpiScaleSpecError::InvalidSize {
                field: "logical_size",
                width,
                height,
            });
        }
        Ok(Self { width, height })
    }

    pub fn area(self) -> f64 {
        self.width * self.height
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysicalSize {
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogicalRect {
    pub origin: LogicalPoint,
    pub size: LogicalSize,
}

impl LogicalRect {
    pub fn new(origin: LogicalPoint, size: LogicalSize) -> Result<Self, DpiScaleSpecError> {
        if !origin.x.is_finite() || !origin.y.is_finite() {
            return Err(DpiScaleSpecError::NonFiniteCoordinate {
                field: "logical_rect.origin",
            });
        }
        if !size.width.is_finite()
            || !size.height.is_finite()
            || size.width <= 0.0
            || size.height <= 0.0
        {
            return Err(DpiScaleSpecError::InvalidSize {
                field: "logical_rect.size",
                width: size.width,
                height: size.height,
            });
        }
        Ok(Self { origin, size })
    }

    pub fn right(self) -> f64 {
        self.origin.x + self.size.width
    }

    pub fn bottom(self) -> f64 {
        self.origin.y + self.size.height
    }

    pub fn contains_point(self, point: LogicalPoint) -> bool {
        point.x >= self.origin.x
            && point.x < self.right()
            && point.y >= self.origin.y
            && point.y < self.bottom()
    }

    pub fn intersection_area(self, other: Self) -> f64 {
        let left = self.origin.x.max(other.origin.x);
        let top = self.origin.y.max(other.origin.y);
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        if right <= left || bottom <= top {
            0.0
        } else {
            (right - left) * (bottom - top)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysicalRect {
    pub origin: PhysicalPoint,
    pub size: PhysicalSize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MonitorDescriptor {
    pub id: String,
    pub is_primary: bool,
    pub logical_bounds: LogicalRect,
    pub work_area: LogicalRect,
    pub scale_factor: ScaleFactor,
    pub physical_origin: PhysicalPoint,
}

impl MonitorDescriptor {
    pub fn validate(&self) -> Result<(), DpiScaleSpecError> {
        if self.id.trim().is_empty() {
            return Err(DpiScaleSpecError::MonitorIdEmpty);
        }
        LogicalRect::new(self.logical_bounds.origin, self.logical_bounds.size)?;
        LogicalRect::new(self.work_area.origin, self.work_area.size)?;
        ScaleFactor::new(self.scale_factor.value())?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MonitorTopology {
    monitors: Vec<MonitorDescriptor>,
}

impl MonitorTopology {
    pub fn new(monitors: Vec<MonitorDescriptor>) -> Result<Self, DpiScaleSpecError> {
        if monitors.is_empty() {
            return Err(DpiScaleSpecError::EmptyMonitorList);
        }
        let mut seen = BTreeSet::new();
        for monitor in &monitors {
            monitor.validate()?;
            if !seen.insert(monitor.id.clone()) {
                return Err(DpiScaleSpecError::DuplicateMonitorId {
                    id: monitor.id.clone(),
                });
            }
        }
        Ok(Self { monitors })
    }

    pub fn monitors(&self) -> &[MonitorDescriptor] {
        &self.monitors
    }

    pub fn primary(&self) -> Option<&MonitorDescriptor> {
        self.monitors
            .iter()
            .find(|m| m.is_primary)
            .or_else(|| self.monitors.first())
    }

    pub fn find_by_id(&self, id: &str) -> Result<&MonitorDescriptor, DpiScaleSpecError> {
        self.monitors
            .iter()
            .find(|m| m.id == id)
            .ok_or_else(|| DpiScaleSpecError::MonitorNotFound { id: id.to_string() })
    }

    pub fn monitor_for_logical_point(&self, point: LogicalPoint) -> Option<&MonitorDescriptor> {
        self.monitors
            .iter()
            .find(|m| m.logical_bounds.contains_point(point))
    }

    pub fn best_monitor_for_rect(&self, rect: LogicalRect) -> Option<&MonitorDescriptor> {
        let mut best: Option<(&MonitorDescriptor, f64)> = None;
        for monitor in &self.monitors {
            let area = monitor.logical_bounds.intersection_area(rect);
            if area > 0.0 {
                match best {
                    None => best = Some((monitor, area)),
                    Some((_, best_area)) if area > best_area => best = Some((monitor, area)),
                    _ => {}
                }
            }
        }
        if let Some((monitor, _)) = best {
            return Some(monitor);
        }
        let center_x = rect.origin.x + rect.size.width * 0.5;
        let center_y = rect.origin.y + rect.size.height * 0.5;
        if let Some(m) = self.monitor_for_logical_point(LogicalPoint {
            x: center_x,
            y: center_y,
        }) {
            return Some(m);
        }
        self.primary()
    }

    pub fn logical_to_physical_point(
        &self,
        monitor_id: &str,
        point: LogicalPoint,
        policy: DpiRoundingPolicy,
    ) -> Result<PhysicalPoint, DpiScaleSpecError> {
        if !point.x.is_finite() || !point.y.is_finite() {
            return Err(DpiScaleSpecError::NonFiniteCoordinate {
                field: "logical_point",
            });
        }
        let monitor = self.find_by_id(monitor_id)?;
        let scale = monitor.scale_factor.value();
        let rel_x = (point.x - monitor.logical_bounds.origin.x) * scale;
        let rel_y = (point.y - monitor.logical_bounds.origin.y) * scale;
        let px_x = apply_rounding_i32(rel_x, policy).saturating_add(monitor.physical_origin.x);
        let px_y = apply_rounding_i32(rel_y, policy).saturating_add(monitor.physical_origin.y);
        Ok(PhysicalPoint { x: px_x, y: px_y })
    }

    pub fn physical_to_logical_point(
        &self,
        monitor_id: &str,
        point: PhysicalPoint,
    ) -> Result<LogicalPoint, DpiScaleSpecError> {
        let monitor = self.find_by_id(monitor_id)?;
        let scale = monitor.scale_factor.value();
        let rel_x = f64::from(point.x.saturating_sub(monitor.physical_origin.x)) / scale;
        let rel_y = f64::from(point.y.saturating_sub(monitor.physical_origin.y)) / scale;
        LogicalPoint::new(
            monitor.logical_bounds.origin.x + rel_x,
            monitor.logical_bounds.origin.y + rel_y,
        )
    }

    pub fn convert_physical_between_monitors(
        &self,
        from_id: &str,
        to_id: &str,
        point: PhysicalPoint,
        policy: DpiRoundingPolicy,
    ) -> Result<PhysicalPoint, DpiScaleSpecError> {
        let logical = self.physical_to_logical_point(from_id, point)?;
        self.logical_to_physical_point(to_id, logical, policy)
    }

    pub fn convert_rect_between_monitors(
        &self,
        from_id: &str,
        to_id: &str,
        rect: LogicalRect,
    ) -> Result<(LogicalRect, ScaleFactor), DpiScaleSpecError> {
        let from_monitor = self.find_by_id(from_id)?;
        let to_monitor = self.find_by_id(to_id)?;
        let rel_x = rect.origin.x - from_monitor.logical_bounds.origin.x;
        let rel_y = rect.origin.y - from_monitor.logical_bounds.origin.y;
        let new_origin = LogicalPoint::new(
            to_monitor.logical_bounds.origin.x + rel_x,
            to_monitor.logical_bounds.origin.y + rel_y,
        )?;
        let new_rect = LogicalRect::new(new_origin, rect.size)?;
        Ok((new_rect, to_monitor.scale_factor))
    }
}

pub fn logical_size_to_physical(
    size: LogicalSize,
    scale: ScaleFactor,
    policy: DpiRoundingPolicy,
) -> Result<PhysicalSize, DpiScaleSpecError> {
    let valid = LogicalSize::new(size.width, size.height)?;
    let s = scale.value();
    let w = apply_rounding_u32(valid.width * s, policy).max(1);
    let h = apply_rounding_u32(valid.height * s, policy).max(1);
    Ok(PhysicalSize {
        width: w,
        height: h,
    })
}

pub fn physical_size_to_logical(
    size: PhysicalSize,
    scale: ScaleFactor,
) -> Result<LogicalSize, DpiScaleSpecError> {
    let s = scale.value();
    LogicalSize::new(f64::from(size.width) / s, f64::from(size.height) / s)
}

#[derive(Clone, Debug, PartialEq)]
pub struct PluginWindowConstraints {
    pub min_logical: LogicalSize,
    pub max_logical: Option<LogicalSize>,
    pub default_logical: LogicalSize,
    pub resize_mode: HostResizeMode,
    pub aspect_ratio: Option<f64>,
    pub respect_work_area: bool,
    pub min_visible_margin: f64,
}

impl Default for PluginWindowConstraints {
    fn default() -> Self {
        Self {
            min_logical: LogicalSize {
                width: DEFAULT_MIN_WIDTH,
                height: DEFAULT_MIN_HEIGHT,
            },
            max_logical: None,
            default_logical: LogicalSize {
                width: 800.0,
                height: 600.0,
            },
            resize_mode: HostResizeMode::Free,
            aspect_ratio: None,
            respect_work_area: true,
            min_visible_margin: 48.0,
        }
    }
}

impl PluginWindowConstraints {
    pub fn validate(&self) -> Result<(), DpiScaleSpecError> {
        LogicalSize::new(self.min_logical.width, self.min_logical.height)?;
        LogicalSize::new(self.default_logical.width, self.default_logical.height)?;
        if let Some(max) = self.max_logical {
            LogicalSize::new(max.width, max.height)?;
            if self.min_logical.width > max.width || self.min_logical.height > max.height {
                return Err(DpiScaleSpecError::InvalidMinMaxBounds {
                    min_width: self.min_logical.width,
                    min_height: self.min_logical.height,
                    max_width: max.width,
                    max_height: max.height,
                });
            }
        }
        if let Some(ratio) = self.aspect_ratio
            && (!ratio.is_finite() || ratio <= 0.0)
        {
            return Err(DpiScaleSpecError::InvalidAspectRatio { ratio });
        }
        if !self.min_visible_margin.is_finite() || self.min_visible_margin < 0.0 {
            return Err(DpiScaleSpecError::InvalidMargin {
                margin: self.min_visible_margin,
            });
        }
        Ok(())
    }
}

pub fn clamp_logical_size(
    requested: LogicalSize,
    constraints: &PluginWindowConstraints,
    work_area: Option<LogicalSize>,
) -> Result<LogicalSize, DpiScaleSpecError> {
    let req = LogicalSize::new(requested.width, requested.height)?;
    constraints.validate()?;

    let mut width = match constraints.resize_mode {
        HostResizeMode::Fixed => constraints.default_logical.width,
        HostResizeMode::AspectLocked | HostResizeMode::Free => req.width,
    };
    let mut height = match constraints.resize_mode {
        HostResizeMode::Fixed => constraints.default_logical.height,
        HostResizeMode::AspectLocked | HostResizeMode::Free => req.height,
    };

    let min_w = constraints.min_logical.width;
    let min_h = constraints.min_logical.height;
    let mut max_w = constraints
        .max_logical
        .map_or(f64::INFINITY, |max| max.width);
    let mut max_h = constraints
        .max_logical
        .map_or(f64::INFINITY, |max| max.height);

    if constraints.respect_work_area
        && let Some(area) = work_area
    {
        LogicalSize::new(area.width, area.height)?;
        max_w = max_w.min(area.width).max(min_w);
        max_h = max_h.min(area.height).max(min_h);
    }

    if constraints.resize_mode == HostResizeMode::AspectLocked {
        let ratio = constraints
            .aspect_ratio
            .unwrap_or(constraints.default_logical.width / constraints.default_logical.height);
        width = width.clamp(min_w, max_w);
        height = width / ratio;
        if height < min_h {
            height = min_h;
            width = height * ratio;
        }
        if height > max_h {
            height = max_h;
            width = height * ratio;
        }
        width = width.clamp(min_w, max_w);
        height = height.clamp(min_h, max_h);
    } else {
        width = width.clamp(min_w, max_w);
        height = height.clamp(min_h, max_h);
    }

    LogicalSize::new(width, height)
}

pub fn clamp_window_rect(
    requested: LogicalRect,
    constraints: &PluginWindowConstraints,
    work_area: LogicalRect,
) -> Result<(LogicalRect, bool, bool), DpiScaleSpecError> {
    LogicalRect::new(requested.origin, requested.size)?;
    LogicalRect::new(work_area.origin, work_area.size)?;

    let clamped_size = clamp_logical_size(requested.size, constraints, Some(work_area.size))?;
    let was_clamped = (clamped_size.width - requested.size.width).abs() > FLOAT_EPSILON
        || (clamped_size.height - requested.size.height).abs() > FLOAT_EPSILON;

    let margin = constraints
        .min_visible_margin
        .min(clamped_size.width)
        .min(clamped_size.height);

    let min_x = work_area.origin.x - clamped_size.width + margin;
    let max_x = work_area.right() - margin;
    let min_y = work_area.origin.y;
    let max_y = (work_area.bottom() - margin).max(work_area.origin.y);

    let mut x = requested.origin.x;
    let mut y = requested.origin.y;

    if constraints.respect_work_area {
        if clamped_size.width <= work_area.size.width {
            x = x.clamp(work_area.origin.x, work_area.right() - clamped_size.width);
        } else {
            x = x.clamp(min_x, max_x);
        }
        if clamped_size.height <= work_area.size.height {
            y = y.clamp(work_area.origin.y, work_area.bottom() - clamped_size.height);
        } else {
            y = y.clamp(min_y, max_y);
        }
    }

    let was_repositioned = (x - requested.origin.x).abs() > FLOAT_EPSILON
        || (y - requested.origin.y).abs() > FLOAT_EPSILON;

    let rect = LogicalRect::new(LogicalPoint::new(x, y)?, clamped_size)?;
    Ok((rect, was_clamped, was_repositioned))
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedPluginWindowLayout {
    pub monitor_id: String,
    pub scale_factor: ScaleFactor,
    pub logical_rect: LogicalRect,
    pub physical_rect: PhysicalRect,
    pub was_clamped: bool,
    pub was_repositioned: bool,
}

pub fn compute_plugin_window_layout(
    topology: &MonitorTopology,
    preferred_monitor_id: Option<&str>,
    requested: LogicalRect,
    constraints: &PluginWindowConstraints,
    policy: DpiRoundingPolicy,
) -> Result<ResolvedPluginWindowLayout, DpiScaleSpecError> {
    LogicalRect::new(requested.origin, requested.size)?;
    constraints.validate()?;

    let monitor = match preferred_monitor_id {
        Some(id) => topology.find_by_id(id)?,
        None => topology
            .best_monitor_for_rect(requested)
            .ok_or(DpiScaleSpecError::EmptyMonitorList)?,
    };

    let (clamped_rect, was_clamped, was_repositioned) =
        clamp_window_rect(requested, constraints, monitor.work_area)?;
    let phys_origin =
        topology.logical_to_physical_point(&monitor.id, clamped_rect.origin, policy)?;
    let phys_size = logical_size_to_physical(clamped_rect.size, monitor.scale_factor, policy)?;

    Ok(ResolvedPluginWindowLayout {
        monitor_id: monitor.id.clone(),
        scale_factor: monitor.scale_factor,
        logical_rect: clamped_rect,
        physical_rect: PhysicalRect {
            origin: phys_origin,
            size: phys_size,
        },
        was_clamped,
        was_repositioned,
    })
}

fn apply_rounding_i32(value: f64, policy: DpiRoundingPolicy) -> i32 {
    let rounded = match policy {
        DpiRoundingPolicy::Nearest => value.round(),
        DpiRoundingPolicy::Floor => value.floor(),
        DpiRoundingPolicy::Ceil => value.ceil(),
    };
    if rounded <= f64::from(i32::MIN) {
        i32::MIN
    } else if rounded >= f64::from(i32::MAX) {
        i32::MAX
    } else {
        rounded as i32
    }
}

fn apply_rounding_u32(value: f64, policy: DpiRoundingPolicy) -> u32 {
    let rounded = match policy {
        DpiRoundingPolicy::Nearest => value.round(),
        DpiRoundingPolicy::Floor => value.floor(),
        DpiRoundingPolicy::Ceil => value.ceil(),
    };
    if rounded <= 0.0 {
        0
    } else if rounded >= f64::from(u32::MAX) {
        u32::MAX
    } else {
        rounded as u32
    }
}
