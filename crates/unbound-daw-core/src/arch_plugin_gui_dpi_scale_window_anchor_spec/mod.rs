use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const SCHEMA_VERSION_V1: u32 = 1;
const MIN_SCALE_FACTOR: f64 = 0.5;
const MAX_SCALE_FACTOR: f64 = 8.0;
const BASE_DPI: f64 = 96.0;

#[derive(Debug, Clone, PartialEq)]
pub enum DpiAnchorError {
    InvalidScaleFactor(String),
    InvalidDimension(String),
    InvalidAnchorRatio(String),
    EmptyMonitorTopology,
    DuplicateMonitorId(u32),
    MonitorNotFound(u32),
    NonFiniteCoordinate(String),
    InvalidWindowBounds(String),
    PersistFormatInvalid(String),
    PersistVersionMismatch { required: u32, found: u32 },
    PersistFieldMissing(String),
    PersistFieldParse { field: String, value: String },
}

impl fmt::Display for DpiAnchorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidScaleFactor(msg) => write!(f, "缩放系数无效：{}", msg),
            Self::InvalidDimension(msg) => write!(f, "尺寸参数无效：{}", msg),
            Self::InvalidAnchorRatio(msg) => write!(f, "锚点比例无效：{}", msg),
            Self::EmptyMonitorTopology => write!(f, "显示器拓扑为空，无法执行定位计算"),
            Self::DuplicateMonitorId(id) => write!(f, "显示器编号重复：{}", id),
            Self::MonitorNotFound(id) => write!(f, "未找到编号为 {} 的显示器", id),
            Self::NonFiniteCoordinate(msg) => write!(f, "坐标值不是有限数值：{}", msg),
            Self::InvalidWindowBounds(msg) => write!(f, "窗口边界参数无效：{}", msg),
            Self::PersistFormatInvalid(msg) => write!(f, "持久化快照格式无效：{}", msg),
            Self::PersistVersionMismatch { required, found } => {
                write!(
                    f,
                    "持久化快照版本不匹配：期望版本 {}，实际版本 {}",
                    required, found
                )
            }
            Self::PersistFieldMissing(field) => write!(f, "持久化快照缺少必需字段：{}", field),
            Self::PersistFieldParse { field, value } => {
                write!(f, "持久化快照字段 {} 解析失败：{}", field, value)
            }
        }
    }
}

impl std::error::Error for DpiAnchorError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundingMode {
    Nearest,
    Floor,
    Ceil,
}

impl RoundingMode {
    pub fn apply(self, value: f64) -> f64 {
        match self {
            Self::Nearest => value.round(),
            Self::Floor => value.floor(),
            Self::Ceil => value.ceil(),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Nearest => "nearest",
            Self::Floor => "floor",
            Self::Ceil => "ceil",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DpiAnchorError> {
        match raw {
            "nearest" => Ok(Self::Nearest),
            "floor" => Ok(Self::Floor),
            "ceil" => Ok(Self::Ceil),
            other => Err(DpiAnchorError::PersistFieldParse {
                field: "rounding".to_string(),
                value: other.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WindowAnchor {
    TopLeft,
    TopCenter,
    TopRight,
    CenterLeft,
    Center,
    CenterRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
    Custom { rx: f64, ry: f64 },
}

impl WindowAnchor {
    pub fn normalized_ratio(self) -> Result<(f64, f64), DpiAnchorError> {
        let pair = match self {
            Self::TopLeft => (0.0, 0.0),
            Self::TopCenter => (0.5, 0.0),
            Self::TopRight => (1.0, 0.0),
            Self::CenterLeft => (0.0, 0.5),
            Self::Center => (0.5, 0.5),
            Self::CenterRight => (1.0, 0.5),
            Self::BottomLeft => (0.0, 1.0),
            Self::BottomCenter => (0.5, 1.0),
            Self::BottomRight => (1.0, 1.0),
            Self::Custom { rx, ry } => (rx, ry),
        };
        if !pair.0.is_finite() || !pair.1.is_finite() {
            return Err(DpiAnchorError::InvalidAnchorRatio(
                "锚点比例必须为有限数值".to_string(),
            ));
        }
        if !(0.0..=1.0).contains(&pair.0) || !(0.0..=1.0).contains(&pair.1) {
            return Err(DpiAnchorError::InvalidAnchorRatio(format!(
                "锚点比例必须在 [0.0, 1.0] 范围内，当前为 ({}, {})",
                pair.0, pair.1
            )));
        }
        Ok(pair)
    }

    fn encode(self) -> Result<String, DpiAnchorError> {
        let _ = self.normalized_ratio()?;
        let s = match self {
            Self::TopLeft => "top_left".to_string(),
            Self::TopCenter => "top_center".to_string(),
            Self::TopRight => "top_right".to_string(),
            Self::CenterLeft => "center_left".to_string(),
            Self::Center => "center".to_string(),
            Self::CenterRight => "center_right".to_string(),
            Self::BottomLeft => "bottom_left".to_string(),
            Self::BottomCenter => "bottom_center".to_string(),
            Self::BottomRight => "bottom_right".to_string(),
            Self::Custom { rx, ry } => format!("custom:{:.6},{:.6}", rx, ry),
        };
        Ok(s)
    }

    fn decode(raw: &str) -> Result<Self, DpiAnchorError> {
        match raw {
            "top_left" => Ok(Self::TopLeft),
            "top_center" => Ok(Self::TopCenter),
            "top_right" => Ok(Self::TopRight),
            "center_left" => Ok(Self::CenterLeft),
            "center" => Ok(Self::Center),
            "center_right" => Ok(Self::CenterRight),
            "bottom_left" => Ok(Self::BottomLeft),
            "bottom_center" => Ok(Self::BottomCenter),
            "bottom_right" => Ok(Self::BottomRight),
            other => {
                if let Some(rest) = other.strip_prefix("custom:") {
                    let mut parts = rest.split(',');
                    let rx_s = parts
                        .next()
                        .ok_or_else(|| DpiAnchorError::PersistFieldParse {
                            field: "anchor".to_string(),
                            value: other.to_string(),
                        })?;
                    let ry_s = parts
                        .next()
                        .ok_or_else(|| DpiAnchorError::PersistFieldParse {
                            field: "anchor".to_string(),
                            value: other.to_string(),
                        })?;
                    if parts.next().is_some() {
                        return Err(DpiAnchorError::PersistFieldParse {
                            field: "anchor".to_string(),
                            value: other.to_string(),
                        });
                    }
                    let rx =
                        rx_s.parse::<f64>()
                            .map_err(|_| DpiAnchorError::PersistFieldParse {
                                field: "anchor".to_string(),
                                value: other.to_string(),
                            })?;
                    let ry =
                        ry_s.parse::<f64>()
                            .map_err(|_| DpiAnchorError::PersistFieldParse {
                                field: "anchor".to_string(),
                                value: other.to_string(),
                            })?;
                    let anchor = Self::Custom { rx, ry };
                    let _ = anchor.normalized_ratio()?;
                    Ok(anchor)
                } else {
                    Err(DpiAnchorError::PersistFieldParse {
                        field: "anchor".to_string(),
                        value: other.to_string(),
                    })
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DpiScale {
    scale_x: f64,
    scale_y: f64,
}

impl DpiScale {
    pub fn new(scale_x: f64, scale_y: f64) -> Result<Self, DpiAnchorError> {
        validate_scale_axis("scale_x", scale_x)?;
        validate_scale_axis("scale_y", scale_y)?;
        Ok(Self { scale_x, scale_y })
    }

    pub fn uniform(scale: f64) -> Result<Self, DpiAnchorError> {
        Self::new(scale, scale)
    }

    pub fn from_dpi(dpi_x: u32, dpi_y: u32) -> Result<Self, DpiAnchorError> {
        let sx = f64::from(dpi_x) / BASE_DPI;
        let sy = f64::from(dpi_y) / BASE_DPI;
        Self::new(sx, sy)
    }

    pub fn scale_x(self) -> f64 {
        self.scale_x
    }

    pub fn scale_y(self) -> f64 {
        self.scale_y
    }

    pub fn dpi_x(self) -> u32 {
        (self.scale_x * BASE_DPI).round() as u32
    }

    pub fn dpi_y(self) -> u32 {
        (self.scale_y * BASE_DPI).round() as u32
    }
}

fn validate_scale_axis(name: &str, value: f64) -> Result<(), DpiAnchorError> {
    if !value.is_finite() {
        return Err(DpiAnchorError::InvalidScaleFactor(format!(
            "{} 必须为有限数值",
            name
        )));
    }
    if !(MIN_SCALE_FACTOR..=MAX_SCALE_FACTOR).contains(&value) {
        return Err(DpiAnchorError::InvalidScaleFactor(format!(
            "{} 必须在 [{}, {}] 范围内，当前为 {}",
            name, MIN_SCALE_FACTOR, MAX_SCALE_FACTOR, value
        )));
    }
    Ok(())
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalPoint {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalSize {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl PhysicalRect {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> Result<Self, DpiAnchorError> {
        if width == 0 || height == 0 {
            return Err(DpiAnchorError::InvalidWindowBounds(
                "物理矩形宽度与高度必须大于零".to_string(),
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

    pub fn contains_point(self, pt: PhysicalPoint) -> bool {
        let px = i64::from(pt.x);
        let py = i64::from(pt.y);
        px >= i64::from(self.x)
            && px < self.right()
            && py >= i64::from(self.y)
            && py < self.bottom()
    }

    pub fn intersection_area(self, other: Self) -> u64 {
        let left = i64::from(self.x).max(i64::from(other.x));
        let top = i64::from(self.y).max(i64::from(other.y));
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        if right <= left || bottom <= top {
            0
        } else {
            (right - left) as u64 * (bottom - top) as u64
        }
    }

    pub fn center_sq_distance(self, other: Self) -> u128 {
        let cx1 = i64::from(self.x) * 2 + i64::from(self.width);
        let cy1 = i64::from(self.y) * 2 + i64::from(self.height);
        let cx2 = i64::from(other.x) * 2 + i64::from(other.width);
        let cy2 = i64::from(other.y) * 2 + i64::from(other.height);
        let dx = i128::from(cx1 - cx2);
        let dy = i128::from(cy1 - cy2);
        (dx * dx + dy * dy) as u128
    }
}

fn to_i32_checked(value: f64, label: &str) -> Result<i32, DpiAnchorError> {
    if !value.is_finite() {
        return Err(DpiAnchorError::NonFiniteCoordinate(format!(
            "{} 非有限数值",
            label
        )));
    }
    if value < f64::from(i32::MIN) || value > f64::from(i32::MAX) {
        return Err(DpiAnchorError::InvalidWindowBounds(format!(
            "{} 超出 i32 表示范围：{}",
            label, value
        )));
    }
    Ok(value as i32)
}

fn to_u32_positive_checked(value: f64, label: &str) -> Result<u32, DpiAnchorError> {
    if !value.is_finite() {
        return Err(DpiAnchorError::InvalidDimension(format!(
            "{} 必须为有限数值",
            label
        )));
    }
    if value <= 0.0 {
        return Err(DpiAnchorError::InvalidDimension(format!(
            "{} 必须大于零，当前为 {}",
            label, value
        )));
    }
    if value > f64::from(u32::MAX) {
        return Err(DpiAnchorError::InvalidDimension(format!(
            "{} 超出 u32 表示范围：{}",
            label, value
        )));
    }
    Ok(value.max(1.0) as u32)
}

pub fn logical_point_to_physical(
    pt: LogicalPoint,
    scale: DpiScale,
    mode: RoundingMode,
) -> Result<PhysicalPoint, DpiAnchorError> {
    if !pt.x.is_finite() || !pt.y.is_finite() {
        return Err(DpiAnchorError::NonFiniteCoordinate(
            "逻辑坐标必须为有限数值".to_string(),
        ));
    }
    let px = mode.apply(pt.x * scale.scale_x());
    let py = mode.apply(pt.y * scale.scale_y());
    Ok(PhysicalPoint {
        x: to_i32_checked(px, "物理坐标 x")?,
        y: to_i32_checked(py, "物理坐标 y")?,
    })
}

pub fn physical_point_to_logical(
    pt: PhysicalPoint,
    scale: DpiScale,
) -> Result<LogicalPoint, DpiAnchorError> {
    Ok(LogicalPoint {
        x: f64::from(pt.x) / scale.scale_x(),
        y: f64::from(pt.y) / scale.scale_y(),
    })
}

pub fn logical_size_to_physical(
    size: LogicalSize,
    scale: DpiScale,
    mode: RoundingMode,
) -> Result<PhysicalSize, DpiAnchorError> {
    if !size.width.is_finite()
        || !size.height.is_finite()
        || size.width <= 0.0
        || size.height <= 0.0
    {
        return Err(DpiAnchorError::InvalidDimension(
            "逻辑尺寸必须为有限正数".to_string(),
        ));
    }
    let pw = mode.apply(size.width * scale.scale_x()).max(1.0);
    let ph = mode.apply(size.height * scale.scale_y()).max(1.0);
    Ok(PhysicalSize {
        width: to_u32_positive_checked(pw, "物理宽度")?,
        height: to_u32_positive_checked(ph, "物理高度")?,
    })
}

pub fn physical_size_to_logical(
    size: PhysicalSize,
    scale: DpiScale,
) -> Result<LogicalSize, DpiAnchorError> {
    if size.width == 0 || size.height == 0 {
        return Err(DpiAnchorError::InvalidDimension(
            "物理尺寸宽度与高度必须大于零".to_string(),
        ));
    }
    Ok(LogicalSize {
        width: f64::from(size.width) / scale.scale_x(),
        height: f64::from(size.height) / scale.scale_y(),
    })
}

pub fn logical_rect_to_physical(
    rect: LogicalRect,
    scale: DpiScale,
    mode: RoundingMode,
) -> Result<PhysicalRect, DpiAnchorError> {
    let pt = logical_point_to_physical(
        LogicalPoint {
            x: rect.x,
            y: rect.y,
        },
        scale,
        mode,
    )?;
    let size = logical_size_to_physical(
        LogicalSize {
            width: rect.width,
            height: rect.height,
        },
        scale,
        mode,
    )?;
    PhysicalRect::new(pt.x, pt.y, size.width, size.height)
}

pub fn physical_rect_to_logical(
    rect: PhysicalRect,
    scale: DpiScale,
) -> Result<LogicalRect, DpiAnchorError> {
    let pt = physical_point_to_logical(
        PhysicalPoint {
            x: rect.x,
            y: rect.y,
        },
        scale,
    )?;
    let size = physical_size_to_logical(
        PhysicalSize {
            width: rect.width,
            height: rect.height,
        },
        scale,
    )?;
    Ok(LogicalRect {
        x: pt.x,
        y: pt.y,
        width: size.width,
        height: size.height,
    })
}

pub fn roundtrip_drift_logical(
    rect: LogicalRect,
    scale: DpiScale,
    mode: RoundingMode,
) -> Result<f64, DpiAnchorError> {
    let phys = logical_rect_to_physical(rect, scale, mode)?;
    let back = physical_rect_to_logical(phys, scale)?;
    let dx = (back.x - rect.x).abs();
    let dy = (back.y - rect.y).abs();
    let dw = (back.width - rect.width).abs();
    let dh = (back.height - rect.height).abs();
    Ok(dx.max(dy).max(dw).max(dh))
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorDescriptor {
    pub id: u32,
    pub name: String,
    pub is_primary: bool,
    pub physical_bounds: PhysicalRect,
    pub work_area: PhysicalRect,
    pub dpi_scale: DpiScale,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorTopology {
    monitors: BTreeMap<u32, MonitorDescriptor>,
}

impl MonitorTopology {
    pub fn from_list(list: Vec<MonitorDescriptor>) -> Result<Self, DpiAnchorError> {
        if list.is_empty() {
            return Err(DpiAnchorError::EmptyMonitorTopology);
        }
        let mut monitors = BTreeMap::new();
        for mon in list {
            if monitors.contains_key(&mon.id) {
                return Err(DpiAnchorError::DuplicateMonitorId(mon.id));
            }
            monitors.insert(mon.id, mon);
        }
        Ok(Self { monitors })
    }

    pub fn get(&self, id: u32) -> Option<&MonitorDescriptor> {
        self.monitors.get(&id)
    }

    pub fn active_ids(&self) -> BTreeSet<u32> {
        self.monitors.keys().copied().collect()
    }

    pub fn primary(&self) -> Option<&MonitorDescriptor> {
        self.monitors
            .values()
            .find(|m| m.is_primary)
            .or_else(|| self.monitors.values().next())
    }

    pub fn find_containing_point(&self, pt: PhysicalPoint) -> Option<&MonitorDescriptor> {
        self.monitors
            .values()
            .find(|m| m.physical_bounds.contains_point(pt))
    }

    pub fn find_best_overlap(&self, rect: PhysicalRect) -> Option<&MonitorDescriptor> {
        let mut best: Option<(&MonitorDescriptor, u64)> = None;
        for mon in self.monitors.values() {
            let area = mon.work_area.intersection_area(rect);
            if area > 0 {
                match best {
                    None => best = Some((mon, area)),
                    Some((_, best_area)) if area > best_area => best = Some((mon, area)),
                    _ => {}
                }
            }
        }
        best.map(|(m, _)| m)
    }

    pub fn find_nearest(&self, rect: PhysicalRect) -> Option<&MonitorDescriptor> {
        self.monitors
            .values()
            .min_by_key(|m| m.work_area.center_sq_distance(rect))
    }

    pub fn disconnect_monitor(&mut self, id: u32) -> Result<MonitorDescriptor, DpiAnchorError> {
        if self.monitors.len() <= 1 && self.monitors.contains_key(&id) {
            return Err(DpiAnchorError::EmptyMonitorTopology);
        }
        self.monitors
            .remove(&id)
            .ok_or(DpiAnchorError::MonitorNotFound(id))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnchorPolicy {
    pub min_visible_width: u32,
    pub min_visible_height: u32,
    pub titlebar_safe_height: u32,
    pub edge_margin: i32,
    pub allow_shrink_to_work_area: bool,
    pub rounding: RoundingMode,
}

impl Default for AnchorPolicy {
    fn default() -> Self {
        Self {
            min_visible_width: 120,
            min_visible_height: 60,
            titlebar_safe_height: 32,
            edge_margin: 8,
            allow_shrink_to_work_area: true,
            rounding: RoundingMode::Nearest,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindowPlacementState {
    pub plugin_id: String,
    pub monitor_id: u32,
    pub anchor: WindowAnchor,
    pub logical_size: LogicalSize,
    pub physical_rect: PhysicalRect,
    pub last_dpi_scale: DpiScale,
    pub schema_version: u32,
}

impl WindowPlacementState {
    pub fn new(
        plugin_id: impl Into<String>,
        monitor_id: u32,
        anchor: WindowAnchor,
        logical_size: LogicalSize,
        physical_rect: PhysicalRect,
        last_dpi_scale: DpiScale,
    ) -> Result<Self, DpiAnchorError> {
        let _ = anchor.normalized_ratio()?;
        if !logical_size.width.is_finite()
            || !logical_size.height.is_finite()
            || logical_size.width <= 0.0
            || logical_size.height <= 0.0
        {
            return Err(DpiAnchorError::InvalidDimension(
                "逻辑窗口尺寸必须为有限正数".to_string(),
            ));
        }
        let pid = plugin_id.into();
        if pid.trim().is_empty() {
            return Err(DpiAnchorError::PersistFieldMissing("plugin_id".to_string()));
        }
        Ok(Self {
            plugin_id: pid,
            monitor_id,
            anchor,
            logical_size,
            physical_rect,
            last_dpi_scale,
            schema_version: SCHEMA_VERSION_V1,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionReason {
    Unchanged,
    DpiRescaled,
    MonitorDisconnectedReclaimed,
    ClampedToWorkArea,
    ShrunkAndClamped,
    RestoredFromSnapshot,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransitionOutcome {
    pub state: WindowPlacementState,
    pub reason: TransitionReason,
    pub anchor_drift_px: f64,
    pub reclaimed_from_monitor: Option<u32>,
}

pub fn compute_anchor_point(
    rect: PhysicalRect,
    anchor: WindowAnchor,
) -> Result<PhysicalPoint, DpiAnchorError> {
    let (rx, ry) = anchor.normalized_ratio()?;
    let x = f64::from(rect.x) + f64::from(rect.width) * rx;
    let y = f64::from(rect.y) + f64::from(rect.height) * ry;
    Ok(PhysicalPoint {
        x: to_i32_checked(x.round(), "锚点 x")?,
        y: to_i32_checked(y.round(), "锚点 y")?,
    })
}

pub fn rect_from_anchor(
    anchor_pt: PhysicalPoint,
    size: PhysicalSize,
    anchor: WindowAnchor,
) -> Result<PhysicalRect, DpiAnchorError> {
    if size.width == 0 || size.height == 0 {
        return Err(DpiAnchorError::InvalidDimension(
            "窗口物理尺寸必须大于零".to_string(),
        ));
    }
    let (rx, ry) = anchor.normalized_ratio()?;
    let x = f64::from(anchor_pt.x) - f64::from(size.width) * rx;
    let y = f64::from(anchor_pt.y) - f64::from(size.height) * ry;
    PhysicalRect::new(
        to_i32_checked(x.round(), "窗口 x")?,
        to_i32_checked(y.round(), "窗口 y")?,
        size.width,
        size.height,
    )
}

fn clamp_and_fit_into_work_area(
    rect: PhysicalRect,
    work_area: PhysicalRect,
    policy: &AnchorPolicy,
) -> (PhysicalRect, bool, bool) {
    let margin = policy.edge_margin.max(0);
    let max_w = work_area.width.saturating_sub((margin * 2) as u32).max(1);
    let max_h = work_area.height.saturating_sub((margin * 2) as u32).max(1);

    let mut shrunk = false;
    let mut w = rect.width;
    let mut h = rect.height;
    if policy.allow_shrink_to_work_area {
        if w > max_w {
            w = max_w;
            shrunk = true;
        }
        if h > max_h {
            h = max_h;
            shrunk = true;
        }
    }

    let min_x = work_area.x.saturating_add(margin);
    let min_y = work_area.y.saturating_add(margin);
    let max_x = work_area
        .right()
        .saturating_sub(i64::from(margin))
        .saturating_sub(i64::from(w));
    let max_y = work_area
        .bottom()
        .saturating_sub(i64::from(margin))
        .saturating_sub(i64::from(h));

    let clamped_x = if max_x < i64::from(min_x) {
        min_x
    } else {
        i64::from(rect.x).clamp(i64::from(min_x), max_x) as i32
    };
    let clamped_y = if max_y < i64::from(min_y) {
        min_y
    } else {
        i64::from(rect.y).clamp(i64::from(min_y), max_y) as i32
    };

    let result = PhysicalRect {
        x: clamped_x,
        y: clamped_y,
        width: w,
        height: h,
    };
    let clamped = result.x != rect.x || result.y != rect.y;
    (result, clamped, shrunk)
}

fn is_safely_visible_in_work_area(
    rect: PhysicalRect,
    work_area: PhysicalRect,
    policy: &AnchorPolicy,
) -> bool {
    let titlebar_height = policy.titlebar_safe_height.min(rect.height).max(1);
    let titlebar_rect = PhysicalRect {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: titlebar_height,
    };
    let title_overlap = titlebar_rect.intersection_area(work_area);
    let min_title_area =
        u64::from(policy.min_visible_width.min(rect.width)) * u64::from(titlebar_height);
    if title_overlap < min_title_area {
        return false;
    }
    let body_overlap = rect.intersection_area(work_area);
    let min_body_area = u64::from(policy.min_visible_width.min(rect.width))
        * u64::from(policy.min_visible_height.min(rect.height));
    body_overlap >= min_body_area
}

fn axis_drift(a: PhysicalPoint, b: PhysicalPoint) -> f64 {
    let dx = f64::from(a.x - b.x);
    let dy = f64::from(a.y - b.y);
    (dx * dx + dy * dy).sqrt()
}

pub fn rescale_for_monitor_transition(
    state: &WindowPlacementState,
    target_monitor: &MonitorDescriptor,
    policy: &AnchorPolicy,
) -> Result<TransitionOutcome, DpiAnchorError> {
    let old_anchor_pt = compute_anchor_point(state.physical_rect, state.anchor)?;
    let new_size = logical_size_to_physical(
        state.logical_size,
        target_monitor.dpi_scale,
        policy.rounding,
    )?;

    let mapped_anchor_pt = if target_monitor.work_area.contains_point(old_anchor_pt) {
        old_anchor_pt
    } else {
        let (rx, ry) = state.anchor.normalized_ratio()?;
        let ax =
            f64::from(target_monitor.work_area.x) + f64::from(target_monitor.work_area.width) * rx;
        let ay =
            f64::from(target_monitor.work_area.y) + f64::from(target_monitor.work_area.height) * ry;
        PhysicalPoint {
            x: to_i32_checked(ax.round(), "映射锚点 x")?,
            y: to_i32_checked(ay.round(), "映射锚点 y")?,
        }
    };

    let candidate_rect = rect_from_anchor(mapped_anchor_pt, new_size, state.anchor)?;
    let pre_clamp_anchor = compute_anchor_point(candidate_rect, state.anchor)?;
    let drift_px = axis_drift(mapped_anchor_pt, pre_clamp_anchor);

    let (final_rect, clamped, shrunk) =
        clamp_and_fit_into_work_area(candidate_rect, target_monitor.work_area, policy);

    let reason = if shrunk {
        TransitionReason::ShrunkAndClamped
    } else if clamped {
        TransitionReason::ClampedToWorkArea
    } else if state.monitor_id != target_monitor.id
        || state.last_dpi_scale != target_monitor.dpi_scale
        || final_rect != state.physical_rect
    {
        TransitionReason::DpiRescaled
    } else {
        TransitionReason::Unchanged
    };

    let next_state = WindowPlacementState {
        plugin_id: state.plugin_id.clone(),
        monitor_id: target_monitor.id,
        anchor: state.anchor,
        logical_size: state.logical_size,
        physical_rect: final_rect,
        last_dpi_scale: target_monitor.dpi_scale,
        schema_version: SCHEMA_VERSION_V1,
    };

    Ok(TransitionOutcome {
        state: next_state,
        reason,
        anchor_drift_px: drift_px,
        reclaimed_from_monitor: None,
    })
}

pub fn reclaim_into_safe_work_area(
    state: &WindowPlacementState,
    topology: &MonitorTopology,
    policy: &AnchorPolicy,
) -> Result<TransitionOutcome, DpiAnchorError> {
    if let Some(mon) = topology.get(state.monitor_id) {
        if mon.dpi_scale != state.last_dpi_scale {
            return rescale_for_monitor_transition(state, mon, policy);
        }
        if is_safely_visible_in_work_area(state.physical_rect, mon.work_area, policy) {
            return Ok(TransitionOutcome {
                state: state.clone(),
                reason: TransitionReason::Unchanged,
                anchor_drift_px: 0.0,
                reclaimed_from_monitor: None,
            });
        }
        let (final_rect, clamped, shrunk) =
            clamp_and_fit_into_work_area(state.physical_rect, mon.work_area, policy);
        let old_anchor = compute_anchor_point(state.physical_rect, state.anchor)?;
        let new_anchor = compute_anchor_point(final_rect, state.anchor)?;
        let reason = if shrunk {
            TransitionReason::ShrunkAndClamped
        } else if clamped {
            TransitionReason::ClampedToWorkArea
        } else {
            TransitionReason::Unchanged
        };
        let mut next = state.clone();
        next.physical_rect = final_rect;
        return Ok(TransitionOutcome {
            state: next,
            reason,
            anchor_drift_px: axis_drift(old_anchor, new_anchor),
            reclaimed_from_monitor: None,
        });
    }

    let fallback = topology
        .find_best_overlap(state.physical_rect)
        .or_else(|| topology.primary())
        .or_else(|| topology.find_nearest(state.physical_rect))
        .ok_or(DpiAnchorError::EmptyMonitorTopology)?;

    let mut outcome = rescale_for_monitor_transition(state, fallback, policy)?;
    outcome.reason = TransitionReason::MonitorDisconnectedReclaimed;
    outcome.reclaimed_from_monitor = Some(state.monitor_id);
    Ok(outcome)
}

pub fn serialize_placement(state: &WindowPlacementState) -> Result<String, DpiAnchorError> {
    let mut map = BTreeMap::new();
    map.insert("schema_version", state.schema_version.to_string());
    map.insert("plugin_id", state.plugin_id.clone());
    map.insert("monitor_id", state.monitor_id.to_string());
    map.insert("anchor", state.anchor.encode()?);
    map.insert("logical_w", format!("{:.4}", state.logical_size.width));
    map.insert("logical_h", format!("{:.4}", state.logical_size.height));
    map.insert("phys_x", state.physical_rect.x.to_string());
    map.insert("phys_y", state.physical_rect.y.to_string());
    map.insert("phys_w", state.physical_rect.width.to_string());
    map.insert("phys_h", state.physical_rect.height.to_string());
    map.insert("scale_x", format!("{:.6}", state.last_dpi_scale.scale_x()));
    map.insert("scale_y", format!("{:.6}", state.last_dpi_scale.scale_y()));

    let mut lines = Vec::with_capacity(map.len());
    for (k, v) in map {
        lines.push(format!("{}={}", k, v));
    }
    Ok(lines.join("\n"))
}

fn require_field<'a>(
    fields: &'a BTreeMap<String, String>,
    name: &str,
) -> Result<&'a str, DpiAnchorError> {
    fields
        .get(name)
        .map(String::as_str)
        .ok_or_else(|| DpiAnchorError::PersistFieldMissing(name.to_string()))
}

fn parse_field<T>(fields: &BTreeMap<String, String>, name: &str) -> Result<T, DpiAnchorError>
where
    T: std::str::FromStr,
{
    let raw = require_field(fields, name)?;
    raw.parse::<T>()
        .map_err(|_| DpiAnchorError::PersistFieldParse {
            field: name.to_string(),
            value: raw.to_string(),
        })
}

pub fn deserialize_placement(raw: &str) -> Result<WindowPlacementState, DpiAnchorError> {
    if raw.trim().is_empty() {
        return Err(DpiAnchorError::PersistFormatInvalid(
            "快照内容为空".to_string(),
        ));
    }
    let mut fields = BTreeMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            return Err(DpiAnchorError::PersistFormatInvalid(format!(
                "无法解析键值行：{}",
                trimmed
            )));
        };
        fields.insert(k.trim().to_string(), v.trim().to_string());
    }

    let version: u32 = parse_field(&fields, "schema_version")?;
    if version != SCHEMA_VERSION_V1 {
        return Err(DpiAnchorError::PersistVersionMismatch {
            required: SCHEMA_VERSION_V1,
            found: version,
        });
    }

    let plugin_id = require_field(&fields, "plugin_id")?.to_string();
    let monitor_id: u32 = parse_field(&fields, "monitor_id")?;
    let anchor = WindowAnchor::decode(require_field(&fields, "anchor")?)?;
    let logical_w: f64 = parse_field(&fields, "logical_w")?;
    let logical_h: f64 = parse_field(&fields, "logical_h")?;
    let phys_x: i32 = parse_field(&fields, "phys_x")?;
    let phys_y: i32 = parse_field(&fields, "phys_y")?;
    let phys_w: u32 = parse_field(&fields, "phys_w")?;
    let phys_h: u32 = parse_field(&fields, "phys_h")?;
    let scale_x: f64 = parse_field(&fields, "scale_x")?;
    let scale_y: f64 = parse_field(&fields, "scale_y")?;

    let scale = DpiScale::new(scale_x, scale_y)?;
    let rect = PhysicalRect::new(phys_x, phys_y, phys_w, phys_h)?;
    WindowPlacementState::new(
        plugin_id,
        monitor_id,
        anchor,
        LogicalSize {
            width: logical_w,
            height: logical_h,
        },
        rect,
        scale,
    )
}

pub fn restore_placement_from_snapshot(
    raw: &str,
    topology: &MonitorTopology,
    policy: &AnchorPolicy,
) -> Result<TransitionOutcome, DpiAnchorError> {
    let loaded = deserialize_placement(raw)?;
    let mut outcome = reclaim_into_safe_work_area(&loaded, topology, policy)?;
    if outcome.reason == TransitionReason::Unchanged {
        outcome.reason = TransitionReason::RestoredFromSnapshot;
    }
    Ok(outcome)
}

#[cfg(test)]
mod tests;
