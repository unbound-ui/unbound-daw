use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SCALE_FACTOR: f64 = 0.25;
const MAX_SCALE_FACTOR: f64 = 8.0;
const STANDARD_WINDOWS_DPI: f64 = 96.0;
const MAX_LOGICAL_DIMENSION: f64 = 32768.0;
const MIN_LOGICAL_DIMENSION: f64 = 16.0;
const MIN_TITLEBAR_VISIBLE_PX: f64 = 64.0;
const MAX_ID_LEN: usize = 128;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const CODEC_HEADER: &str = "UNBOUND_DAW_HIDPI_TOPOLOGY_V1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HidpiSpecError {
    InvalidIdentifier {
        field: String,
        reason: String,
    },
    InvalidScaleFactor {
        value_text: String,
        min_text: String,
        max_text: String,
    },
    InvalidDimensions {
        field: String,
        width_text: String,
        height_text: String,
    },
    InvalidConstraintRange {
        field: String,
        detail: String,
    },
    InvalidMonitorTopology {
        detail: String,
    },
    MonitorNotFound {
        monitor_id: String,
    },
    DuplicateMonitorId {
        monitor_id: String,
    },
    InvalidPluginCapability {
        detail: String,
    },
    NegotiationFailed {
        detail: String,
    },
    ViewportUnresolvable {
        detail: String,
    },
    WindowNotFound {
        window_id: String,
    },
    CodecFormatError {
        line: usize,
        detail: String,
    },
    ChecksumMismatch {
        expected: String,
        actual: String,
    },
}

impl fmt::Display for HidpiSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentifier { field, reason } => {
                write!(f, "标识符字段“{}”无效：{}", field, reason)
            }
            Self::InvalidScaleFactor {
                value_text,
                min_text,
                max_text,
            } => {
                write!(
                    f,
                    "缩放比例 {} 超出允许范围 [{}，{}]",
                    value_text, min_text, max_text
                )
            }
            Self::InvalidDimensions {
                field,
                width_text,
                height_text,
            } => {
                write!(
                    f,
                    "尺寸字段“{}”无效：宽={}，高={}",
                    field, width_text, height_text
                )
            }
            Self::InvalidConstraintRange { field, detail } => {
                write!(f, "约束范围“{}”配置无效：{}", field, detail)
            }
            Self::InvalidMonitorTopology { detail } => {
                write!(f, "多显示器拓扑配置无效：{}", detail)
            }
            Self::MonitorNotFound { monitor_id } => {
                write!(f, "未找到指定显示器标识：{}", monitor_id)
            }
            Self::DuplicateMonitorId { monitor_id } => {
                write!(f, "存在重复的显示器标识：{}", monitor_id)
            }
            Self::InvalidPluginCapability { detail } => {
                write!(f, "插件界面缩放能力声明无效：{}", detail)
            }
            Self::NegotiationFailed { detail } => {
                write!(f, "插件界面缩放协商失败：{}", detail)
            }
            Self::ViewportUnresolvable { detail } => {
                write!(f, "视口约束求解失败：{}", detail)
            }
            Self::WindowNotFound { window_id } => {
                write!(f, "未找到指定插件窗口标识：{}", window_id)
            }
            Self::CodecFormatError { line, detail } => {
                write!(f, "第 {} 行文本编解码格式错误：{}", line, detail)
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(f, "校验和不匹配：期望 {}，实际 {}", expected, actual)
            }
        }
    }
}

impl Error for HidpiSpecError {}

fn validate_identifier(field: &str, raw: &str) -> Result<String, HidpiSpecError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(HidpiSpecError::InvalidIdentifier {
            field: field.to_string(),
            reason: "不能为空或仅包含空白字符".to_string(),
        });
    }
    if trimmed.len() > MAX_ID_LEN {
        return Err(HidpiSpecError::InvalidIdentifier {
            field: field.to_string(),
            reason: format!("长度超过上限 {} 字节", MAX_ID_LEN),
        });
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' || c == ':')
    {
        return Err(HidpiSpecError::InvalidIdentifier {
            field: field.to_string(),
            reason: "仅允许使用英文字母、数字及 - _ . : 字符".to_string(),
        });
    }
    Ok(trimmed.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MonitorId(String);

impl MonitorId {
    pub fn new(raw: &str) -> Result<Self, HidpiSpecError> {
        Ok(Self(validate_identifier("显示器标识", raw)?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for MonitorId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PluginInstanceId(String);

impl PluginInstanceId {
    pub fn new(raw: &str) -> Result<Self, HidpiSpecError> {
        Ok(Self(validate_identifier("插件实例标识", raw)?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PluginInstanceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct WindowId(String);

impl WindowId {
    pub fn new(raw: &str) -> Result<Self, HidpiSpecError> {
        Ok(Self(validate_identifier("插件窗口标识", raw)?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for WindowId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaleFactor {
    factor: f64,
}

impl ScaleFactor {
    pub fn new(factor: f64) -> Result<Self, HidpiSpecError> {
        if !factor.is_finite() || !(MIN_SCALE_FACTOR..=MAX_SCALE_FACTOR).contains(&factor) {
            return Err(HidpiSpecError::InvalidScaleFactor {
                value_text: format!("{:.4}", factor),
                min_text: format!("{:.2}", MIN_SCALE_FACTOR),
                max_text: format!("{:.2}", MAX_SCALE_FACTOR),
            });
        }
        Ok(Self { factor })
    }

    pub fn from_dpi_96(dpi: f64) -> Result<Self, HidpiSpecError> {
        if !dpi.is_finite() || dpi <= 0.0 {
            return Err(HidpiSpecError::InvalidScaleFactor {
                value_text: format!("{} DPI", dpi),
                min_text: format!("{:.2}", MIN_SCALE_FACTOR),
                max_text: format!("{:.2}", MAX_SCALE_FACTOR),
            });
        }
        Self::new(dpi / STANDARD_WINDOWS_DPI)
    }

    pub fn from_percent(percent: u32) -> Result<Self, HidpiSpecError> {
        Self::new(f64::from(percent) / 100.0)
    }

    pub fn as_f64(self) -> f64 {
        self.factor
    }

    pub fn to_dpi_96(self) -> f64 {
        self.factor * STANDARD_WINDOWS_DPI
    }

    pub fn to_percent_rounded(self) -> u32 {
        (self.factor * 100.0).round() as u32
    }

    pub fn is_integer(self) -> bool {
        (self.factor - self.factor.round()).abs() < 1e-6
    }

    pub fn is_fractional(self) -> bool {
        !self.is_integer()
    }

    pub fn relative_ratio_to(self, base: ScaleFactor) -> f64 {
        self.factor / base.factor
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelRoundingPolicy {
    Nearest,
    Floor,
    Ceil,
    EvenNearest,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalSize {
    pub width: f64,
    pub height: f64,
}

impl LogicalSize {
    pub fn new(width: f64, height: f64) -> Result<Self, HidpiSpecError> {
        if !width.is_finite()
            || !height.is_finite()
            || width < MIN_LOGICAL_DIMENSION
            || height < MIN_LOGICAL_DIMENSION
            || width > MAX_LOGICAL_DIMENSION
            || height > MAX_LOGICAL_DIMENSION
        {
            return Err(HidpiSpecError::InvalidDimensions {
                field: "逻辑尺寸".to_string(),
                width_text: format!("{:.2}", width),
                height_text: format!("{:.2}", height),
            });
        }
        Ok(Self { width, height })
    }

    pub fn aspect_ratio(self) -> f64 {
        self.width / self.height
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalSize {
    pub width: u32,
    pub height: u32,
}

impl PhysicalSize {
    pub fn new(width: u32, height: u32) -> Result<Self, HidpiSpecError> {
        if width == 0 || height == 0 || width > 65536 || height > 65536 {
            return Err(HidpiSpecError::InvalidDimensions {
                field: "物理像素尺寸".to_string(),
                width_text: width.to_string(),
                height_text: height.to_string(),
            });
        }
        Ok(Self { width, height })
    }

    pub fn pixel_count(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }

    pub fn estimated_rgba8_bytes(self) -> u64 {
        self.pixel_count() * 4
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalPoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalPoint {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl LogicalRect {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Result<Self, HidpiSpecError> {
        if !x.is_finite() || !y.is_finite() {
            return Err(HidpiSpecError::InvalidDimensions {
                field: "逻辑矩形原点".to_string(),
                width_text: format!("{:.2}", x),
                height_text: format!("{:.2}", y),
            });
        }
        let size = LogicalSize::new(width, height)?;
        Ok(Self {
            x,
            y,
            width: size.width,
            height: size.height,
        })
    }

    pub fn right(self) -> f64 {
        self.x + self.width
    }

    pub fn bottom(self) -> f64 {
        self.y + self.height
    }

    pub fn area(self) -> f64 {
        self.width * self.height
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

    pub fn contains_point(self, pt: LogicalPoint) -> bool {
        pt.x >= self.x && pt.x <= self.right() && pt.y >= self.y && pt.y <= self.bottom()
    }

    pub fn contains_rect(self, inner: LogicalRect) -> bool {
        inner.x >= self.x - 1e-6
            && inner.y >= self.y - 1e-6
            && inner.right() <= self.right() + 1e-6
            && inner.bottom() <= self.bottom() + 1e-6
    }

    pub fn intersection_area(self, other: LogicalRect) -> f64 {
        let left = self.x.max(other.x);
        let top = self.y.max(other.y);
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        if right > left && bottom > top {
            (right - left) * (bottom - top)
        } else {
            0.0
        }
    }

    pub fn inset(self, insets: SafeAreaInsets) -> Result<Self, HidpiSpecError> {
        let new_w = self.width - insets.left - insets.right;
        let new_h = self.height - insets.top - insets.bottom;
        Self::new(self.x + insets.left, self.y + insets.top, new_w, new_h)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SafeAreaInsets {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

impl SafeAreaInsets {
    pub fn uniform(margin: f64) -> Result<Self, HidpiSpecError> {
        Self::new(margin, margin, margin, margin)
    }

    pub fn new(top: f64, right: f64, bottom: f64, left: f64) -> Result<Self, HidpiSpecError> {
        if !top.is_finite()
            || !right.is_finite()
            || !bottom.is_finite()
            || !left.is_finite()
            || top < 0.0
            || right < 0.0
            || bottom < 0.0
            || left < 0.0
        {
            return Err(HidpiSpecError::InvalidConstraintRange {
                field: "安全边距".to_string(),
                detail: "四边安全边距均须为有限非负数".to_string(),
            });
        }
        Ok(Self {
            top,
            right,
            bottom,
            left,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConversionMetrics {
    pub physical: PhysicalSize,
    pub roundtrip_logical: LogicalSize,
    pub drift_x_logical: f64,
    pub drift_y_logical: f64,
    pub max_drift_logical: f64,
    pub pixel_perfect: bool,
}

fn round_positive_to_u32(value: f64, policy: PixelRoundingPolicy) -> u32 {
    let rounded = match policy {
        PixelRoundingPolicy::Nearest => value.round(),
        PixelRoundingPolicy::Floor => value.floor(),
        PixelRoundingPolicy::Ceil => value.ceil(),
        PixelRoundingPolicy::EvenNearest => {
            let candidate = value.round() as i64;
            let adjusted = if candidate % 2 == 0 {
                candidate
            } else if value >= candidate as f64 {
                candidate + 1
            } else {
                (candidate - 1).max(2)
            };
            adjusted as f64
        }
    };
    rounded.clamp(1.0, 65536.0) as u32
}

fn round_signed_to_i32(value: f64, policy: PixelRoundingPolicy) -> i32 {
    let rounded = match policy {
        PixelRoundingPolicy::Nearest => value.round(),
        PixelRoundingPolicy::Floor => value.floor(),
        PixelRoundingPolicy::Ceil => value.ceil(),
        PixelRoundingPolicy::EvenNearest => {
            let candidate = value.round() as i64;
            let adjusted = if candidate % 2 == 0 {
                candidate
            } else if value >= candidate as f64 {
                candidate + 1
            } else {
                candidate - 1
            };
            adjusted as f64
        }
    };
    rounded.clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}

pub fn convert_logical_to_physical(
    logical: LogicalSize,
    scale: ScaleFactor,
    policy: PixelRoundingPolicy,
) -> Result<ConversionMetrics, HidpiSpecError> {
    let raw_w = logical.width * scale.as_f64();
    let raw_h = logical.height * scale.as_f64();
    let phys_w = round_positive_to_u32(raw_w, policy);
    let phys_h = round_positive_to_u32(raw_h, policy);
    let physical = PhysicalSize::new(phys_w, phys_h)?;
    let rt_w = f64::from(physical.width) / scale.as_f64();
    let rt_h = f64::from(physical.height) / scale.as_f64();
    let roundtrip_logical = LogicalSize {
        width: rt_w,
        height: rt_h,
    };
    let drift_x = (rt_w - logical.width).abs();
    let drift_y = (rt_h - logical.height).abs();
    let max_drift = drift_x.max(drift_y);
    let pixel_perfect = scale.is_integer() && max_drift < 1e-6;
    Ok(ConversionMetrics {
        physical,
        roundtrip_logical,
        drift_x_logical: drift_x,
        drift_y_logical: drift_y,
        max_drift_logical: max_drift,
        pixel_perfect,
    })
}

pub fn convert_physical_to_logical(
    physical: PhysicalSize,
    scale: ScaleFactor,
) -> Result<LogicalSize, HidpiSpecError> {
    LogicalSize::new(
        f64::from(physical.width) / scale.as_f64(),
        f64::from(physical.height) / scale.as_f64(),
    )
}

pub fn convert_rect_logical_to_physical(
    rect: LogicalRect,
    scale: ScaleFactor,
    policy: PixelRoundingPolicy,
) -> Result<PhysicalRect, HidpiSpecError> {
    let metrics = convert_logical_to_physical(rect.size(), scale, policy)?;
    Ok(PhysicalRect {
        x: round_signed_to_i32(rect.x * scale.as_f64(), policy),
        y: round_signed_to_i32(rect.y * scale.as_f64(), policy),
        width: metrics.physical.width,
        height: metrics.physical.height,
    })
}

pub fn convert_rect_physical_to_logical(
    rect: PhysicalRect,
    scale: ScaleFactor,
) -> Result<LogicalRect, HidpiSpecError> {
    let inv = 1.0 / scale.as_f64();
    LogicalRect::new(
        f64::from(rect.x) * inv,
        f64::from(rect.y) * inv,
        f64::from(rect.width) * inv,
        f64::from(rect.height) * inv,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformKind {
    Windows,
    MacOs,
    LinuxWayland,
    LinuxX11,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorOrientation {
    Landscape,
    Portrait,
    LandscapeFlipped,
    PortraitFlipped,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorSpec {
    pub id: MonitorId,
    pub display_name: String,
    pub is_primary: bool,
    pub bounds_logical: LogicalRect,
    pub work_area_logical: LogicalRect,
    pub native_physical_size: PhysicalSize,
    pub scale_factor: ScaleFactor,
    pub refresh_rate_hz: u16,
    pub orientation: MonitorOrientation,
    pub os_dpi_virtualized: bool,
}

impl MonitorSpec {
    pub fn validate(&self) -> Result<(), HidpiSpecError> {
        if self.display_name.trim().is_empty() {
            return Err(HidpiSpecError::InvalidMonitorTopology {
                detail: format!("显示器“{}”的显示名称不能为空", self.id),
            });
        }
        if self.refresh_rate_hz < 24 || self.refresh_rate_hz > 1000 {
            return Err(HidpiSpecError::InvalidMonitorTopology {
                detail: format!(
                    "显示器“{}”刷新率 {} Hz 超出合理范围 [24, 1000]",
                    self.id, self.refresh_rate_hz
                ),
            });
        }
        if !self.bounds_logical.contains_rect(self.work_area_logical) {
            return Err(HidpiSpecError::InvalidMonitorTopology {
                detail: format!("显示器“{}”的工作区超出其逻辑边界", self.id),
            });
        }
        let expected_w = self.bounds_logical.width * self.scale_factor.as_f64();
        let expected_h = self.bounds_logical.height * self.scale_factor.as_f64();
        let ratio_w = f64::from(self.native_physical_size.width) / expected_w;
        let ratio_h = f64::from(self.native_physical_size.height) / expected_h;
        if !(0.5..=2.0).contains(&ratio_w) || !(0.5..=2.0).contains(&ratio_h) {
            return Err(HidpiSpecError::InvalidMonitorTopology {
                detail: format!(
                    "显示器“{}”的原生分辨率与逻辑边界乘缩放比例偏差过大",
                    self.id
                ),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorOwnershipPolicy {
    MaxOverlapArea,
    WindowCenter,
    TitleBarAnchor,
    TopLeftCorner,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DisplayTopology {
    pub platform: PlatformKind,
    pub monitors: BTreeMap<MonitorId, MonitorSpec>,
}

impl DisplayTopology {
    pub fn new(platform: PlatformKind, monitors: Vec<MonitorSpec>) -> Result<Self, HidpiSpecError> {
        let mut map = BTreeMap::new();
        for mon in monitors {
            mon.validate()?;
            if map.contains_key(&mon.id) {
                return Err(HidpiSpecError::DuplicateMonitorId {
                    monitor_id: mon.id.to_string(),
                });
            }
            map.insert(mon.id.clone(), mon);
        }
        let topology = Self {
            platform,
            monitors: map,
        };
        topology.validate()?;
        Ok(topology)
    }

    pub fn validate(&self) -> Result<(), HidpiSpecError> {
        if self.monitors.is_empty() {
            return Err(HidpiSpecError::InvalidMonitorTopology {
                detail: "至少需要配置一台可用显示器".to_string(),
            });
        }
        let primary_count = self.monitors.values().filter(|m| m.is_primary).count();
        if primary_count != 1 {
            return Err(HidpiSpecError::InvalidMonitorTopology {
                detail: format!("主显示器数量必须恰好为 1，当前检测到 {} 台", primary_count),
            });
        }
        for mon in self.monitors.values() {
            mon.validate()?;
        }
        Ok(())
    }

    pub fn primary_monitor(&self) -> Result<&MonitorSpec, HidpiSpecError> {
        self.monitors
            .values()
            .find(|m| m.is_primary)
            .ok_or_else(|| HidpiSpecError::InvalidMonitorTopology {
                detail: "拓扑中不存在主显示器".to_string(),
            })
    }

    pub fn get_monitor(&self, id: &MonitorId) -> Result<&MonitorSpec, HidpiSpecError> {
        self.monitors
            .get(id)
            .ok_or_else(|| HidpiSpecError::MonitorNotFound {
                monitor_id: id.to_string(),
            })
    }

    pub fn resolve_owner_monitor(
        &self,
        window_rect: LogicalRect,
        policy: MonitorOwnershipPolicy,
        titlebar_height: f64,
    ) -> Result<&MonitorSpec, HidpiSpecError> {
        let primary = self.primary_monitor()?;
        match policy {
            MonitorOwnershipPolicy::MaxOverlapArea => {
                let mut best: Option<(&MonitorSpec, f64)> = None;
                for mon in self.monitors.values() {
                    let area = window_rect.intersection_area(mon.bounds_logical);
                    if area > 0.0 {
                        let replace = match best {
                            None => true,
                            Some((prev, prev_area)) => {
                                area > prev_area + 1e-6
                                    || ((area - prev_area).abs() <= 1e-6 && mon.id < prev.id)
                            }
                        };
                        if replace {
                            best = Some((mon, area));
                        }
                    }
                }
                if let Some((mon, _)) = best {
                    Ok(mon)
                } else {
                    Ok(self.nearest_monitor(window_rect.center(), primary))
                }
            }
            MonitorOwnershipPolicy::WindowCenter => {
                let pt = window_rect.center();
                if let Some(found) = self
                    .monitors
                    .values()
                    .find(|m| m.bounds_logical.contains_point(pt))
                {
                    Ok(found)
                } else {
                    Ok(self.nearest_monitor(pt, primary))
                }
            }
            MonitorOwnershipPolicy::TitleBarAnchor => {
                let pt = LogicalPoint {
                    x: window_rect.x + window_rect.width * 0.5,
                    y: window_rect.y + (titlebar_height * 0.5).min(window_rect.height * 0.5),
                };
                if let Some(found) = self
                    .monitors
                    .values()
                    .find(|m| m.bounds_logical.contains_point(pt))
                {
                    Ok(found)
                } else {
                    Ok(self.nearest_monitor(pt, primary))
                }
            }
            MonitorOwnershipPolicy::TopLeftCorner => {
                let pt = LogicalPoint {
                    x: window_rect.x,
                    y: window_rect.y,
                };
                if let Some(found) = self
                    .monitors
                    .values()
                    .find(|m| m.bounds_logical.contains_point(pt))
                {
                    Ok(found)
                } else {
                    Ok(self.nearest_monitor(pt, primary))
                }
            }
        }
    }

    fn nearest_monitor<'a>(
        &'a self,
        pt: LogicalPoint,
        fallback: &'a MonitorSpec,
    ) -> &'a MonitorSpec {
        let mut best = (fallback, f64::INFINITY);
        for mon in self.monitors.values() {
            let cx = pt.x.clamp(mon.bounds_logical.x, mon.bounds_logical.right());
            let cy =
                pt.y.clamp(mon.bounds_logical.y, mon.bounds_logical.bottom());
            let dx = pt.x - cx;
            let dy = pt.y - cy;
            let dist_sq = dx * dx + dy * dy;
            if dist_sq < best.1 - 1e-6 || ((dist_sq - best.1).abs() <= 1e-6 && mon.id < best.0.id) {
                best = (mon, dist_sq);
            }
        }
        best.0
    }

    pub fn find_largest_fitting_monitor(
        &self,
        required_width: f64,
        required_height: f64,
        exclude_id: Option<&MonitorId>,
    ) -> Option<&MonitorSpec> {
        let mut best: Option<&MonitorSpec> = None;
        for mon in self.monitors.values() {
            if let Some(excl) = exclude_id
                && &mon.id == excl
            {
                continue;
            }
            if mon.work_area_logical.width + 1e-6 >= required_width
                && mon.work_area_logical.height + 1e-6 >= required_height
            {
                let replace = match best {
                    None => true,
                    Some(prev) => {
                        let a = mon.work_area_logical.area();
                        let b = prev.work_area_logical.area();
                        a > b + 1e-6 || ((a - b).abs() <= 1e-6 && mon.id < prev.id)
                    }
                };
                if replace {
                    best = Some(mon);
                }
            }
        }
        best
    }

    pub fn max_scale_span_ratio(&self) -> f64 {
        let mut min_s = f64::INFINITY;
        let mut max_s = 0.0_f64;
        for mon in self.monitors.values() {
            let s = mon.scale_factor.as_f64();
            if s < min_s {
                min_s = s;
            }
            if s > max_s {
                max_s = s;
            }
        }
        if min_s.is_finite() && min_s > 0.0 {
            max_s / min_s
        } else {
            1.0
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginFormat {
    Vst3,
    Clap,
    AudioUnitV2,
    AudioUnitV3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginScalingMode {
    NativeContinuous,
    DiscreteSteps,
    HostLogicalPoints,
    PhysicalPixelsDirect,
    FixedBitmapLegacy,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResizeHints {
    pub can_resize: bool,
    pub preserve_aspect_ratio: bool,
    pub aspect_ratio_width: u32,
    pub aspect_ratio_height: u32,
    pub step_width_logical: f64,
    pub step_height_logical: f64,
    pub min_logical: LogicalSize,
    pub max_logical: LogicalSize,
    pub preferred_logical: LogicalSize,
}

impl ResizeHints {
    pub fn validate(&self) -> Result<(), HidpiSpecError> {
        LogicalSize::new(self.min_logical.width, self.min_logical.height)?;
        LogicalSize::new(self.max_logical.width, self.max_logical.height)?;
        LogicalSize::new(self.preferred_logical.width, self.preferred_logical.height)?;
        if self.min_logical.width > self.max_logical.width + 1e-6
            || self.min_logical.height > self.max_logical.height + 1e-6
        {
            return Err(HidpiSpecError::InvalidConstraintRange {
                field: "插件尺寸范围".to_string(),
                detail: "最小逻辑尺寸不得大于最大逻辑尺寸".to_string(),
            });
        }
        if self.preferred_logical.width < self.min_logical.width - 1e-6
            || self.preferred_logical.width > self.max_logical.width + 1e-6
            || self.preferred_logical.height < self.min_logical.height - 1e-6
            || self.preferred_logical.height > self.max_logical.height + 1e-6
        {
            return Err(HidpiSpecError::InvalidConstraintRange {
                field: "插件首选尺寸".to_string(),
                detail: "首选逻辑尺寸必须位于最小与最大逻辑尺寸区间内".to_string(),
            });
        }
        if !self.step_width_logical.is_finite()
            || !self.step_height_logical.is_finite()
            || self.step_width_logical < 0.0
            || self.step_height_logical < 0.0
        {
            return Err(HidpiSpecError::InvalidConstraintRange {
                field: "插件步进尺寸".to_string(),
                detail: "尺寸步进必须为有限非负数".to_string(),
            });
        }
        if self.preserve_aspect_ratio
            && (self.aspect_ratio_width == 0 || self.aspect_ratio_height == 0)
        {
            return Err(HidpiSpecError::InvalidConstraintRange {
                field: "纵横比约束".to_string(),
                detail: "启用纵横比锁定时宽高比分子分母均必须大于零".to_string(),
            });
        }
        Ok(())
    }

    pub fn target_aspect_ratio(&self) -> f64 {
        if self.preserve_aspect_ratio && self.aspect_ratio_width > 0 && self.aspect_ratio_height > 0
        {
            f64::from(self.aspect_ratio_width) / f64::from(self.aspect_ratio_height)
        } else {
            self.preferred_logical.aspect_ratio()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginUiCapabilities {
    pub plugin_id: PluginInstanceId,
    pub display_name: String,
    pub format: PluginFormat,
    pub scaling_mode: PluginScalingMode,
    pub supports_vst3_content_scale: bool,
    pub supports_clap_set_scale: bool,
    pub supports_au_cocoa_backing_scale: bool,
    pub min_content_scale: ScaleFactor,
    pub max_content_scale: ScaleFactor,
    pub discrete_scale_percents: BTreeSet<u32>,
    pub resize_hints: ResizeHints,
}

impl PluginUiCapabilities {
    pub fn validate(&self) -> Result<(), HidpiSpecError> {
        if self.display_name.trim().is_empty() {
            return Err(HidpiSpecError::InvalidPluginCapability {
                detail: "插件显示名称不能为空".to_string(),
            });
        }
        if self.min_content_scale.as_f64() > self.max_content_scale.as_f64() + 1e-6 {
            return Err(HidpiSpecError::InvalidPluginCapability {
                detail: "插件最小内容缩放比例不得大于最大内容缩放比例".to_string(),
            });
        }
        if self.scaling_mode == PluginScalingMode::DiscreteSteps {
            if self.discrete_scale_percents.is_empty() {
                return Err(HidpiSpecError::InvalidPluginCapability {
                    detail: "离散缩放模式必须声明至少一个合法百分比档位".to_string(),
                });
            }
            for pct in &self.discrete_scale_percents {
                let s = ScaleFactor::from_percent(*pct)?;
                if s.as_f64() < self.min_content_scale.as_f64() - 1e-6
                    || s.as_f64() > self.max_content_scale.as_f64() + 1e-6
                {
                    return Err(HidpiSpecError::InvalidPluginCapability {
                        detail: format!("离散缩放档位 {}% 超出插件声明的缩放范围", pct),
                    });
                }
            }
        }
        self.resize_hints.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HostScalingPolicy {
    pub user_zoom_override: Option<ScaleFactor>,
    pub prefer_integer_scaling: bool,
    pub allow_fractional_scale: bool,
    pub allow_os_bitmap_upscale: bool,
    pub enable_vst3_content_scale: bool,
    pub enable_clap_physical_mode: bool,
    pub enable_au_cocoa_backing_scale: bool,
    pub rounding_policy: PixelRoundingPolicy,
}

impl HostScalingPolicy {
    pub fn standard() -> Self {
        Self {
            user_zoom_override: None,
            prefer_integer_scaling: false,
            allow_fractional_scale: true,
            allow_os_bitmap_upscale: true,
            enable_vst3_content_scale: true,
            enable_clap_physical_mode: true,
            enable_au_cocoa_backing_scale: true,
            rounding_policy: PixelRoundingPolicy::Nearest,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharpnessGrade {
    NativeCrisp,
    IntegerCrisp,
    FractionalSubpixel,
    BitmapUpscaled,
    BitmapDownscaled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NegotiationAction {
    ApplyNativeContentScale,
    ApplyDiscreteStepScale,
    DelegateToCocoaBackingScale,
    UseClapPhysicalViewport,
    EnableOsDpiVirtualization,
    FallbackUnscaledNative,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScalingNegotiationResult {
    pub effective_plugin_scale: ScaleFactor,
    pub host_container_scale: ScaleFactor,
    pub backing_store_scale: ScaleFactor,
    pub negotiated_logical_size: LogicalSize,
    pub negotiated_physical_size: PhysicalSize,
    pub conversion_metrics: ConversionMetrics,
    pub sharpness_grade: SharpnessGrade,
    pub action: NegotiationAction,
    pub protocol_calls: Vec<String>,
    pub warnings: Vec<String>,
}

fn select_nearest_discrete_scale(
    desired: f64,
    percents: &BTreeSet<u32>,
    prefer_integer: bool,
) -> Result<ScaleFactor, HidpiSpecError> {
    let mut best_pct: Option<u32> = None;
    let mut best_score = f64::INFINITY;
    for &pct in percents {
        let candidate = f64::from(pct) / 100.0;
        let mut score = (candidate - desired).abs();
        if prefer_integer && pct % 100 == 0 {
            score *= 0.85;
        }
        if candidate > desired {
            score += 0.02;
        }
        if score < best_score - 1e-9
            || ((score - best_score).abs() <= 1e-9 && best_pct.is_none_or(|b| pct < b))
        {
            best_score = score;
            best_pct = Some(pct);
        }
    }
    match best_pct {
        Some(pct) => ScaleFactor::from_percent(pct),
        None => Err(HidpiSpecError::NegotiationFailed {
            detail: "离散缩放档位集合为空，无法匹配有效缩放比例".to_string(),
        }),
    }
}

pub fn negotiate_plugin_scaling(
    platform: PlatformKind,
    monitor: &MonitorSpec,
    capabilities: &PluginUiCapabilities,
    policy: &HostScalingPolicy,
) -> Result<ScalingNegotiationResult, HidpiSpecError> {
    monitor.validate()?;
    capabilities.validate()?;

    let monitor_scale = monitor.scale_factor;
    let user_zoom = policy.user_zoom_override.map_or(1.0, ScaleFactor::as_f64);
    let desired_raw = (monitor_scale.as_f64() * user_zoom).clamp(
        capabilities.min_content_scale.as_f64(),
        capabilities.max_content_scale.as_f64(),
    );
    let mut warnings = Vec::new();
    let mut protocol_calls = Vec::new();

    if monitor.os_dpi_virtualized {
        warnings.push("当前显示器处于操作系统 DPI 虚拟化模式，物理像素清晰度可能下降".to_string());
    }

    let (effective_plugin_scale, backing_store_scale, action) = match capabilities.format {
        PluginFormat::AudioUnitV2 | PluginFormat::AudioUnitV3
            if platform == PlatformKind::MacOs
                && capabilities.supports_au_cocoa_backing_scale
                && policy.enable_au_cocoa_backing_scale =>
        {
            let logical_zoom = ScaleFactor::new(user_zoom.clamp(
                capabilities.min_content_scale.as_f64(),
                capabilities.max_content_scale.as_f64(),
            ))?;
            protocol_calls.push(format!(
                "AU: 查询 NSView backingScaleFactor={:.2}",
                monitor_scale.as_f64()
            ));
            protocol_calls.push(format!(
                "AU: 设置宿主容器逻辑缩放={:.2}",
                logical_zoom.as_f64()
            ));
            (
                logical_zoom,
                monitor_scale,
                NegotiationAction::DelegateToCocoaBackingScale,
            )
        }
        PluginFormat::Clap
            if capabilities.scaling_mode == PluginScalingMode::PhysicalPixelsDirect
                && policy.enable_clap_physical_mode =>
        {
            let chosen = if policy.allow_fractional_scale {
                ScaleFactor::new(desired_raw)?
            } else {
                ScaleFactor::new(desired_raw.round().clamp(
                    capabilities.min_content_scale.as_f64(),
                    capabilities.max_content_scale.as_f64(),
                ))?
            };
            if capabilities.supports_clap_set_scale {
                protocol_calls.push(format!(
                    "CLAP: clap_plugin_gui::set_scale({:.3})",
                    chosen.as_f64()
                ));
            }
            protocol_calls
                .push("CLAP: 启用物理像素直出视口并调用 adjust_size/set_size".to_string());
            (chosen, chosen, NegotiationAction::UseClapPhysicalViewport)
        }
        _ => match capabilities.scaling_mode {
            PluginScalingMode::FixedBitmapLegacy => {
                let native_one = ScaleFactor::new(1.0)?;
                if policy.allow_os_bitmap_upscale && monitor_scale.as_f64() > 1.0 + 1e-6 {
                    warnings.push(
                        "旧版位图插件不支持原生 HiDPI，已回退至宿主/系统位图放大模式".to_string(),
                    );
                    protocol_calls.push("HOST: 启用 DPI 虚拟化位图拉伸容器".to_string());
                    (
                        native_one,
                        monitor_scale,
                        NegotiationAction::EnableOsDpiVirtualization,
                    )
                } else {
                    if monitor_scale.as_f64() > 1.0 + 1e-6 {
                        warnings.push(
                            "旧版位图插件已按 100% 原始像素渲染，高分屏下界面可能偏小".to_string(),
                        );
                    }
                    protocol_calls.push("HOST: 保持 1.0x 原生像素容器渲染".to_string());
                    (
                        native_one,
                        native_one,
                        NegotiationAction::FallbackUnscaledNative,
                    )
                }
            }
            PluginScalingMode::DiscreteSteps => {
                let chosen = select_nearest_discrete_scale(
                    desired_raw,
                    &capabilities.discrete_scale_percents,
                    policy.prefer_integer_scaling,
                )?;
                if (chosen.as_f64() - desired_raw).abs() > 0.05 {
                    warnings.push(format!(
                        "目标缩放 {:.0}% 无精确离散档位，已匹配最接近档位 {}%",
                        desired_raw * 100.0,
                        chosen.to_percent_rounded()
                    ));
                }
                match capabilities.format {
                    PluginFormat::Vst3 => {
                        if capabilities.supports_vst3_content_scale
                            && policy.enable_vst3_content_scale
                        {
                            protocol_calls.push(format!(
                                "VST3: IPlugViewContentScaleSupport::setContentScaleFactor({:.2})",
                                chosen.as_f64()
                            ));
                        }
                        protocol_calls
                            .push("VST3: IPlugView::checkSizeConstraint + onSize".to_string());
                    }
                    PluginFormat::Clap => {
                        if capabilities.supports_clap_set_scale {
                            protocol_calls.push(format!(
                                "CLAP: clap_plugin_gui::set_scale({:.2})",
                                chosen.as_f64()
                            ));
                        }
                        protocol_calls.push("CLAP: clap_plugin_gui::set_size".to_string());
                    }
                    PluginFormat::AudioUnitV2 | PluginFormat::AudioUnitV3 => {
                        protocol_calls.push(format!(
                            "AU: 应用离散界面缩放档位 {}%",
                            chosen.to_percent_rounded()
                        ));
                    }
                }
                (
                    chosen,
                    monitor_scale,
                    NegotiationAction::ApplyDiscreteStepScale,
                )
            }
            PluginScalingMode::NativeContinuous
            | PluginScalingMode::HostLogicalPoints
            | PluginScalingMode::PhysicalPixelsDirect => {
                let adjusted = if !policy.allow_fractional_scale || policy.prefer_integer_scaling {
                    let rounded = desired_raw.round().clamp(
                        capabilities.min_content_scale.as_f64(),
                        capabilities.max_content_scale.as_f64(),
                    );
                    if (rounded - desired_raw).abs() > 1e-6 {
                        warnings.push(format!(
                            "已按整数缩放优先策略将 {:.2}x 对齐为 {:.2}x",
                            desired_raw, rounded
                        ));
                    }
                    rounded
                } else {
                    desired_raw
                };
                let chosen = ScaleFactor::new(adjusted)?;
                match capabilities.format {
                    PluginFormat::Vst3 => {
                        if capabilities.supports_vst3_content_scale
                            && policy.enable_vst3_content_scale
                        {
                            protocol_calls.push(format!(
                                "VST3: IPlugViewContentScaleSupport::setContentScaleFactor({:.3})",
                                chosen.as_f64()
                            ));
                        } else {
                            warnings.push(
                                "VST3 插件未启用内容缩放接口，回退至逻辑尺寸调整".to_string(),
                            );
                        }
                        protocol_calls
                            .push("VST3: IPlugView::checkSizeConstraint + onSize".to_string());
                    }
                    PluginFormat::Clap => {
                        if capabilities.supports_clap_set_scale {
                            protocol_calls.push(format!(
                                "CLAP: clap_plugin_gui::set_scale({:.3})",
                                chosen.as_f64()
                            ));
                        }
                        protocol_calls
                            .push("CLAP: clap_plugin_gui::adjust_size + set_size".to_string());
                    }
                    PluginFormat::AudioUnitV2 | PluginFormat::AudioUnitV3 => {
                        protocol_calls
                            .push(format!("AU: 同步逻辑视口缩放比例 {:.3}", chosen.as_f64()));
                    }
                }
                (
                    chosen,
                    monitor_scale,
                    NegotiationAction::ApplyNativeContentScale,
                )
            }
        },
    };

    let logical_size = if action == NegotiationAction::DelegateToCocoaBackingScale {
        LogicalSize::new(
            (capabilities.resize_hints.preferred_logical.width * effective_plugin_scale.as_f64())
                .clamp(MIN_LOGICAL_DIMENSION, MAX_LOGICAL_DIMENSION),
            (capabilities.resize_hints.preferred_logical.height * effective_plugin_scale.as_f64())
                .clamp(MIN_LOGICAL_DIMENSION, MAX_LOGICAL_DIMENSION),
        )?
    } else {
        capabilities.resize_hints.preferred_logical
    };

    let conversion_metrics =
        convert_logical_to_physical(logical_size, backing_store_scale, policy.rounding_policy)?;

    let sharpness_grade =
        if action == NegotiationAction::EnableOsDpiVirtualization || monitor.os_dpi_virtualized {
            SharpnessGrade::BitmapUpscaled
        } else if action == NegotiationAction::FallbackUnscaledNative
            && monitor_scale.as_f64() > 1.0 + 1e-6
        {
            SharpnessGrade::BitmapDownscaled
        } else if (effective_plugin_scale.as_f64() - monitor_scale.as_f64()).abs() < 1e-6
            && monitor_scale.is_integer()
            && conversion_metrics.pixel_perfect
        {
            SharpnessGrade::NativeCrisp
        } else if backing_store_scale.is_integer() && effective_plugin_scale.is_integer() {
            SharpnessGrade::IntegerCrisp
        } else {
            SharpnessGrade::FractionalSubpixel
        };

    Ok(ScalingNegotiationResult {
        effective_plugin_scale,
        host_container_scale: monitor_scale,
        backing_store_scale,
        negotiated_logical_size: logical_size,
        negotiated_physical_size: conversion_metrics.physical,
        conversion_metrics,
        sharpness_grade,
        action,
        protocol_calls,
        warnings,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowChromeMetrics {
    pub titlebar_height: f64,
    pub host_toolbar_height: f64,
    pub compact_toolbar_height: f64,
    pub border_left: f64,
    pub border_right: f64,
    pub border_bottom: f64,
    pub scrollbar_thickness: f64,
}

impl WindowChromeMetrics {
    pub fn standard() -> Self {
        Self {
            titlebar_height: 32.0,
            host_toolbar_height: 40.0,
            compact_toolbar_height: 16.0,
            border_left: 2.0,
            border_right: 2.0,
            border_bottom: 2.0,
            scrollbar_thickness: 14.0,
        }
    }

    pub fn validate(&self) -> Result<(), HidpiSpecError> {
        let vals = [
            self.titlebar_height,
            self.host_toolbar_height,
            self.compact_toolbar_height,
            self.border_left,
            self.border_right,
            self.border_bottom,
            self.scrollbar_thickness,
        ];
        if vals.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return Err(HidpiSpecError::InvalidConstraintRange {
                field: "窗口边框度量".to_string(),
                detail: "所有边框与工具栏尺寸必须为有限非负数".to_string(),
            });
        }
        if self.compact_toolbar_height > self.host_toolbar_height + 1e-6 {
            return Err(HidpiSpecError::InvalidConstraintRange {
                field: "紧凑工具栏高度".to_string(),
                detail: "紧凑模式工具栏高度不得大于标准工具栏高度".to_string(),
            });
        }
        Ok(())
    }

    pub fn horizontal_overhead(&self) -> f64 {
        self.border_left + self.border_right
    }

    pub fn vertical_overhead(&self, compact: bool) -> f64 {
        let toolbar = if compact {
            self.compact_toolbar_height
        } else {
            self.host_toolbar_height
        };
        self.titlebar_height + toolbar + self.border_bottom
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AntiClippingStrategy {
    ScaleDownKeepAspect,
    CompactHostChrome,
    ReducePluginScale,
    RelocateToLargerMonitor,
    EnableScrollbars,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViewportConstraintPolicy {
    pub safe_margin: SafeAreaInsets,
    pub min_visible_titlebar_width: f64,
    pub fallback_ladder: Vec<AntiClippingStrategy>,
    pub allow_aspect_ratio_relax_on_emergency: bool,
    pub max_scale_step_down: usize,
    pub rounding_policy: PixelRoundingPolicy,
}

impl ViewportConstraintPolicy {
    pub fn standard() -> Result<Self, HidpiSpecError> {
        Ok(Self {
            safe_margin: SafeAreaInsets::uniform(8.0)?,
            min_visible_titlebar_width: MIN_TITLEBAR_VISIBLE_PX,
            fallback_ladder: vec![
                AntiClippingStrategy::ScaleDownKeepAspect,
                AntiClippingStrategy::CompactHostChrome,
                AntiClippingStrategy::ReducePluginScale,
                AntiClippingStrategy::RelocateToLargerMonitor,
                AntiClippingStrategy::EnableScrollbars,
            ],
            allow_aspect_ratio_relax_on_emergency: false,
            max_scale_step_down: 4,
            rounding_policy: PixelRoundingPolicy::Nearest,
        })
    }

    pub fn validate(&self) -> Result<(), HidpiSpecError> {
        if !self.min_visible_titlebar_width.is_finite() || self.min_visible_titlebar_width < 16.0 {
            return Err(HidpiSpecError::InvalidConstraintRange {
                field: "最小可见标题栏宽度".to_string(),
                detail: "最小可见标题栏宽度必须不少于 16 逻辑像素".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViewportResolution {
    pub monitor_id: MonitorId,
    pub outer_window_rect_logical: LogicalRect,
    pub client_viewport_logical: LogicalSize,
    pub plugin_surface_logical: LogicalSize,
    pub plugin_surface_physical: PhysicalSize,
    pub effective_scale: ScaleFactor,
    pub scroll_x_enabled: bool,
    pub scroll_y_enabled: bool,
    pub compact_chrome_active: bool,
    pub clamped_min: bool,
    pub clamped_max: bool,
    pub repositioned_for_visibility: bool,
    pub clipping_prevented: bool,
    pub applied_fallbacks: Vec<AntiClippingStrategy>,
}

fn snap_to_step(value: f64, origin: f64, step: f64) -> f64 {
    if step <= 1e-6 {
        value
    } else {
        let steps = ((value - origin) / step).round();
        origin + steps * step
    }
}

fn clamp_plugin_logical_size(
    desired: LogicalSize,
    hints: &ResizeHints,
) -> (LogicalSize, bool, bool) {
    let mut w = desired.width;
    let mut h = desired.height;
    let mut clamped_min = false;
    let mut clamped_max = false;

    if !hints.can_resize {
        let changed = (w - hints.preferred_logical.width).abs() > 1e-6
            || (h - hints.preferred_logical.height).abs() > 1e-6;
        return (hints.preferred_logical, changed, changed);
    }

    if w < hints.min_logical.width {
        w = hints.min_logical.width;
        clamped_min = true;
    }
    if h < hints.min_logical.height {
        h = hints.min_logical.height;
        clamped_min = true;
    }
    if w > hints.max_logical.width {
        w = hints.max_logical.width;
        clamped_max = true;
    }
    if h > hints.max_logical.height {
        h = hints.max_logical.height;
        clamped_max = true;
    }

    if hints.preserve_aspect_ratio {
        let ratio = hints.target_aspect_ratio();
        let by_w_h = w / ratio;
        if by_w_h >= hints.min_logical.height - 1e-6 && by_w_h <= hints.max_logical.height + 1e-6 {
            h = by_w_h;
        } else {
            let clamped_h = by_w_h.clamp(hints.min_logical.height, hints.max_logical.height);
            h = clamped_h;
            w = (clamped_h * ratio).clamp(hints.min_logical.width, hints.max_logical.width);
        }
    }

    w = snap_to_step(w, hints.min_logical.width, hints.step_width_logical)
        .clamp(hints.min_logical.width, hints.max_logical.width);
    h = snap_to_step(h, hints.min_logical.height, hints.step_height_logical)
        .clamp(hints.min_logical.height, hints.max_logical.height);

    (
        LogicalSize {
            width: w,
            height: h,
        },
        clamped_min,
        clamped_max,
    )
}

fn fit_within_keep_aspect(
    current: LogicalSize,
    max_w: f64,
    max_h: f64,
    hints: &ResizeHints,
) -> Option<LogicalSize> {
    if !hints.can_resize {
        return None;
    }
    if max_w < hints.min_logical.width - 1e-6 || max_h < hints.min_logical.height - 1e-6 {
        return None;
    }
    let ratio = hints.target_aspect_ratio();
    let (mut w, mut h) = if hints.preserve_aspect_ratio {
        let scale_w = max_w / current.width;
        let scale_h = max_h / current.height;
        let factor = scale_w.min(scale_h).min(1.0);
        let cand_w = (current.width * factor).max(hints.min_logical.width);
        let cand_h = cand_w / ratio;
        if cand_h <= max_h + 1e-6 && cand_h >= hints.min_logical.height - 1e-6 {
            (cand_w, cand_h)
        } else {
            let adj_h = max_h.clamp(hints.min_logical.height, hints.max_logical.height);
            let adj_w = adj_h * ratio;
            if adj_w <= max_w + 1e-6 && adj_w >= hints.min_logical.width - 1e-6 {
                (adj_w, adj_h)
            } else {
                return None;
            }
        }
    } else {
        (
            current.width.min(max_w).max(hints.min_logical.width),
            current.height.min(max_h).max(hints.min_logical.height),
        )
    };

    if hints.step_width_logical > 1e-6 {
        let steps = ((w - hints.min_logical.width) / hints.step_width_logical).floor();
        w = (hints.min_logical.width + steps * hints.step_width_logical)
            .clamp(hints.min_logical.width, max_w);
    }
    if hints.step_height_logical > 1e-6 {
        let steps = ((h - hints.min_logical.height) / hints.step_height_logical).floor();
        h = (hints.min_logical.height + steps * hints.step_height_logical)
            .clamp(hints.min_logical.height, max_h);
    }

    if w <= max_w + 1e-6 && h <= max_h + 1e-6 {
        Some(LogicalSize {
            width: w,
            height: h,
        })
    } else {
        None
    }
}

fn find_lower_scale(
    current: ScaleFactor,
    capabilities: &PluginUiCapabilities,
) -> Option<ScaleFactor> {
    if capabilities.scaling_mode == PluginScalingMode::DiscreteSteps {
        let cur_pct = current.to_percent_rounded();
        capabilities
            .discrete_scale_percents
            .iter()
            .rev()
            .find(|&&pct| pct < cur_pct)
            .and_then(|&pct| ScaleFactor::from_percent(pct).ok())
    } else if capabilities.scaling_mode == PluginScalingMode::FixedBitmapLegacy {
        None
    } else {
        let next = (current.as_f64() - 0.25).max(capabilities.min_content_scale.as_f64());
        if next < current.as_f64() - 1e-6 {
            ScaleFactor::new(next).ok()
        } else {
            None
        }
    }
}

pub fn resolve_viewport_constraints(
    topology: &DisplayTopology,
    initial_monitor_id: &MonitorId,
    desired_origin: LogicalPoint,
    desired_plugin_logical: LogicalSize,
    initial_scale: ScaleFactor,
    capabilities: &PluginUiCapabilities,
    chrome: &WindowChromeMetrics,
    policy: &ViewportConstraintPolicy,
) -> Result<ViewportResolution, HidpiSpecError> {
    topology.validate()?;
    capabilities.validate()?;
    chrome.validate()?;
    policy.validate()?;

    let mut active_monitor = topology.get_monitor(initial_monitor_id)?;
    let (mut surface_logical, clamped_min, clamped_max) =
        clamp_plugin_logical_size(desired_plugin_logical, &capabilities.resize_hints);
    let mut effective_scale = initial_scale;
    let mut compact_chrome = false;
    let mut scroll_x = false;
    let mut scroll_y = false;
    let mut applied_fallbacks = Vec::new();
    let mut clipping_prevented = false;

    let compute_max_client =
        |mon: &MonitorSpec, compact: bool| -> Result<(f64, f64), HidpiSpecError> {
            let safe_rect = mon.work_area_logical.inset(policy.safe_margin)?;
            let avail_w = safe_rect.width - chrome.horizontal_overhead();
            let avail_h = safe_rect.height - chrome.vertical_overhead(compact);
            if avail_w < MIN_LOGICAL_DIMENSION || avail_h < MIN_LOGICAL_DIMENSION {
                return Err(HidpiSpecError::ViewportUnresolvable {
                    detail: format!("显示器“{}”安全工作区扣除边框后不足以容纳插件视口", mon.id),
                });
            }
            Ok((avail_w, avail_h))
        };

    let (mut max_client_w, mut max_client_h) = compute_max_client(active_monitor, compact_chrome)?;

    let overflows = |surf: LogicalSize, mw: f64, mh: f64| -> bool {
        surf.width > mw + 1e-6 || surf.height > mh + 1e-6
    };

    if overflows(surface_logical, max_client_w, max_client_h) {
        clipping_prevented = true;
        for &strategy in &policy.fallback_ladder {
            if !overflows(surface_logical, max_client_w, max_client_h) {
                break;
            }
            match strategy {
                AntiClippingStrategy::ScaleDownKeepAspect => {
                    if let Some(shrunk) = fit_within_keep_aspect(
                        surface_logical,
                        max_client_w,
                        max_client_h,
                        &capabilities.resize_hints,
                    ) {
                        surface_logical = shrunk;
                        applied_fallbacks.push(AntiClippingStrategy::ScaleDownKeepAspect);
                    }
                }
                AntiClippingStrategy::CompactHostChrome => {
                    if !compact_chrome {
                        compact_chrome = true;
                        let (nw, nh) = compute_max_client(active_monitor, true)?;
                        max_client_w = nw;
                        max_client_h = nh;
                        applied_fallbacks.push(AntiClippingStrategy::CompactHostChrome);
                        if overflows(surface_logical, max_client_w, max_client_h)
                            && let Some(shrunk) = fit_within_keep_aspect(
                                surface_logical,
                                max_client_w,
                                max_client_h,
                                &capabilities.resize_hints,
                            )
                        {
                            surface_logical = shrunk;
                        }
                    }
                }
                AntiClippingStrategy::ReducePluginScale => {
                    let mut steps_taken = 0usize;
                    while overflows(surface_logical, max_client_w, max_client_h)
                        && steps_taken < policy.max_scale_step_down
                    {
                        if let Some(lower) = find_lower_scale(effective_scale, capabilities) {
                            let ratio = lower.as_f64() / effective_scale.as_f64();
                            let scaled_w =
                                (surface_logical.width * ratio).max(MIN_LOGICAL_DIMENSION);
                            let scaled_h =
                                (surface_logical.height * ratio).max(MIN_LOGICAL_DIMENSION);
                            effective_scale = lower;
                            surface_logical = LogicalSize {
                                width: scaled_w,
                                height: scaled_h,
                            };
                            steps_taken += 1;
                        } else {
                            break;
                        }
                    }
                    if steps_taken > 0 {
                        applied_fallbacks.push(AntiClippingStrategy::ReducePluginScale);
                    }
                }
                AntiClippingStrategy::RelocateToLargerMonitor => {
                    let need_w = surface_logical.width
                        + chrome.horizontal_overhead()
                        + policy.safe_margin.left
                        + policy.safe_margin.right;
                    let need_h = surface_logical.height
                        + chrome.vertical_overhead(compact_chrome)
                        + policy.safe_margin.top
                        + policy.safe_margin.bottom;
                    if let Some(bigger) = topology.find_largest_fitting_monitor(
                        need_w,
                        need_h,
                        Some(&active_monitor.id),
                    ) {
                        active_monitor = bigger;
                        let (nw, nh) = compute_max_client(active_monitor, compact_chrome)?;
                        max_client_w = nw;
                        max_client_h = nh;
                        applied_fallbacks.push(AntiClippingStrategy::RelocateToLargerMonitor);
                    }
                }
                AntiClippingStrategy::EnableScrollbars => {
                    if overflows(surface_logical, max_client_w, max_client_h) {
                        if surface_logical.width > max_client_w + 1e-6 {
                            scroll_x = true;
                        }
                        if surface_logical.height > max_client_h + 1e-6 {
                            scroll_y = true;
                        }
                        if scroll_x
                            && !scroll_y
                            && surface_logical.height + chrome.scrollbar_thickness
                                > max_client_h + 1e-6
                        {
                            scroll_y = true;
                        }
                        if scroll_y
                            && !scroll_x
                            && surface_logical.width + chrome.scrollbar_thickness
                                > max_client_w + 1e-6
                        {
                            scroll_x = true;
                        }
                        applied_fallbacks.push(AntiClippingStrategy::EnableScrollbars);
                    }
                }
            }
        }
    }

    if overflows(surface_logical, max_client_w, max_client_h) && !scroll_x && !scroll_y {
        if policy.allow_aspect_ratio_relax_on_emergency && capabilities.resize_hints.can_resize {
            surface_logical = LogicalSize::new(
                surface_logical.width.min(max_client_w),
                surface_logical.height.min(max_client_h),
            )?;
        } else {
            return Err(HidpiSpecError::ViewportUnresolvable {
                detail: "所有防裁切回退策略均已耗尽，仍无法将视口约束在显示器安全工作区内"
                    .to_string(),
            });
        }
    }

    let client_w = if scroll_x {
        max_client_w
    } else {
        surface_logical.width.min(max_client_w)
    };
    let client_h = if scroll_y {
        max_client_h
    } else {
        surface_logical.height.min(max_client_h)
    };
    let client_viewport = LogicalSize::new(client_w, client_h)?;

    let outer_w = client_viewport.width + chrome.horizontal_overhead();
    let outer_h = client_viewport.height + chrome.vertical_overhead(compact_chrome);
    let safe_rect = active_monitor.work_area_logical.inset(policy.safe_margin)?;

    let max_x = (safe_rect.right() - outer_w).max(safe_rect.x);
    let max_y = (safe_rect.bottom() - outer_h).max(safe_rect.y);

    let clamped_x = desired_origin.x.clamp(safe_rect.x, max_x);
    let clamped_y = desired_origin.y.clamp(safe_rect.y, max_y);

    let visible_title_right = (clamped_x + outer_w).min(safe_rect.right());
    let visible_title_left = clamped_x.max(safe_rect.x);
    let final_x = if visible_title_right - visible_title_left < policy.min_visible_titlebar_width {
        safe_rect.x
    } else {
        clamped_x
    };

    let repositioned = (final_x - desired_origin.x).abs() > 1e-6
        || (clamped_y - desired_origin.y).abs() > 1e-6
        || active_monitor.id != *initial_monitor_id;

    let outer_rect = LogicalRect::new(final_x, clamped_y, outer_w, outer_h)?;
    let conv =
        convert_logical_to_physical(surface_logical, effective_scale, policy.rounding_policy)?;

    Ok(ViewportResolution {
        monitor_id: active_monitor.id.clone(),
        outer_window_rect_logical: outer_rect,
        client_viewport_logical: client_viewport,
        plugin_surface_logical: surface_logical,
        plugin_surface_physical: conv.physical,
        effective_scale,
        scroll_x_enabled: scroll_x,
        scroll_y_enabled: scroll_y,
        compact_chrome_active: compact_chrome,
        clamped_min,
        clamped_max,
        repositioned_for_visibility: repositioned,
        clipping_prevented,
        applied_fallbacks,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorPreservationMode {
    TopLeft,
    Center,
    CursorRelative,
    WorkAreaProportional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationTrigger {
    UserDragAcrossMonitors,
    MonitorDpiChanged,
    MonitorDisconnected,
    WorkAreaChanged,
    UserScaleOverrideChanged,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationHysteresisConfig {
    pub min_dwell_ms: u64,
    pub max_migrations_per_minute: u32,
}

impl MigrationHysteresisConfig {
    pub fn standard() -> Self {
        Self {
            min_dwell_ms: 150,
            max_migrations_per_minute: 20,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginWindowState {
    pub window_id: WindowId,
    pub plugin_id: PluginInstanceId,
    pub monitor_id: MonitorId,
    pub outer_rect_logical: LogicalRect,
    pub plugin_surface_logical: LogicalSize,
    pub effective_scale: ScaleFactor,
    pub last_migration_ms: u64,
    pub migration_count_in_minute: u32,
    pub minute_window_start_ms: u64,
    pub scroll_x_enabled: bool,
    pub scroll_y_enabled: bool,
    pub compact_chrome_active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DpiMigrationPlan {
    pub window_id: WindowId,
    pub accepted: bool,
    pub suppressed_reason: Option<String>,
    pub source_monitor_id: MonitorId,
    pub target_monitor_id: MonitorId,
    pub old_scale: ScaleFactor,
    pub new_scale: ScaleFactor,
    pub scale_ratio_change: f64,
    pub requires_backing_recreate: bool,
    pub negotiation: ScalingNegotiationResult,
    pub viewport: ViewportResolution,
    pub execution_steps: Vec<String>,
}

fn compute_anchored_origin(
    old_rect: LogicalRect,
    new_outer_w: f64,
    new_outer_h: f64,
    source_mon: &MonitorSpec,
    target_mon: &MonitorSpec,
    anchor_mode: AnchorPreservationMode,
    cursor_logical: Option<LogicalPoint>,
) -> LogicalPoint {
    match anchor_mode {
        AnchorPreservationMode::TopLeft => LogicalPoint {
            x: old_rect.x,
            y: old_rect.y,
        },
        AnchorPreservationMode::Center => {
            let c = old_rect.center();
            LogicalPoint {
                x: c.x - new_outer_w * 0.5,
                y: c.y - new_outer_h * 0.5,
            }
        }
        AnchorPreservationMode::CursorRelative => {
            if let Some(cur) = cursor_logical {
                let rel_x = ((cur.x - old_rect.x) / old_rect.width).clamp(0.0, 1.0);
                let rel_y = ((cur.y - old_rect.y) / old_rect.height).clamp(0.0, 1.0);
                LogicalPoint {
                    x: cur.x - rel_x * new_outer_w,
                    y: cur.y - rel_y * new_outer_h,
                }
            } else {
                LogicalPoint {
                    x: old_rect.x,
                    y: old_rect.y,
                }
            }
        }
        AnchorPreservationMode::WorkAreaProportional => {
            let src_wa = source_mon.work_area_logical;
            let dst_wa = target_mon.work_area_logical;
            let rx = ((old_rect.x - src_wa.x) / src_wa.width).clamp(0.0, 1.0);
            let ry = ((old_rect.y - src_wa.y) / src_wa.height).clamp(0.0, 1.0);
            LogicalPoint {
                x: dst_wa.x + rx * dst_wa.width,
                y: dst_wa.y + ry * dst_wa.height,
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct DpiMigrationController {
    pub windows: BTreeMap<WindowId, PluginWindowState>,
    pub hysteresis: MigrationHysteresisConfig,
    pub ownership_policy: MonitorOwnershipPolicy,
}

impl DpiMigrationController {
    pub fn new(
        hysteresis: MigrationHysteresisConfig,
        ownership_policy: MonitorOwnershipPolicy,
    ) -> Self {
        Self {
            windows: BTreeMap::new(),
            hysteresis,
            ownership_policy,
        }
    }

    pub fn register_window(&mut self, state: PluginWindowState) {
        self.windows.insert(state.window_id.clone(), state);
    }

    pub fn plan_and_apply_migration(
        &mut self,
        window_id: &WindowId,
        topology: &DisplayTopology,
        candidate_rect_logical: LogicalRect,
        trigger: MigrationTrigger,
        anchor_mode: AnchorPreservationMode,
        cursor_logical: Option<LogicalPoint>,
        now_ms: u64,
        capabilities: &PluginUiCapabilities,
        host_policy: &HostScalingPolicy,
        chrome: &WindowChromeMetrics,
        viewport_policy: &ViewportConstraintPolicy,
    ) -> Result<DpiMigrationPlan, HidpiSpecError> {
        let current =
            self.windows
                .get(window_id)
                .cloned()
                .ok_or_else(|| HidpiSpecError::WindowNotFound {
                    window_id: window_id.to_string(),
                })?;

        let target_monitor = topology.resolve_owner_monitor(
            candidate_rect_logical,
            self.ownership_policy,
            chrome.titlebar_height,
        )?;
        let source_monitor = topology
            .monitors
            .get(&current.monitor_id)
            .unwrap_or(target_monitor);

        let negotiation =
            negotiate_plugin_scaling(topology.platform, target_monitor, capabilities, host_policy)?;

        let estimated_outer_w =
            negotiation.negotiated_logical_size.width + chrome.horizontal_overhead();
        let estimated_outer_h =
            negotiation.negotiated_logical_size.height + chrome.vertical_overhead(false);

        let anchored_origin = compute_anchored_origin(
            candidate_rect_logical,
            estimated_outer_w,
            estimated_outer_h,
            source_monitor,
            target_monitor,
            anchor_mode,
            cursor_logical,
        );

        let viewport = resolve_viewport_constraints(
            topology,
            &target_monitor.id,
            anchored_origin,
            negotiation.negotiated_logical_size,
            negotiation.effective_plugin_scale,
            capabilities,
            chrome,
            viewport_policy,
        )?;

        let scale_changed =
            (viewport.effective_scale.as_f64() - current.effective_scale.as_f64()).abs() > 1e-6;
        let monitor_changed = viewport.monitor_id != current.monitor_id;
        let force_bypass_hysteresis = matches!(
            trigger,
            MigrationTrigger::MonitorDisconnected
                | MigrationTrigger::MonitorDpiChanged
                | MigrationTrigger::UserScaleOverrideChanged
        );

        if !force_bypass_hysteresis && (monitor_changed || scale_changed) {
            if now_ms
                < current
                    .last_migration_ms
                    .saturating_add(self.hysteresis.min_dwell_ms)
            {
                return Ok(DpiMigrationPlan {
                    window_id: window_id.clone(),
                    accepted: false,
                    suppressed_reason: Some(format!(
                        "处于防振荡驻留窗口内（最小间隔 {} 毫秒），暂缓跨屏重排",
                        self.hysteresis.min_dwell_ms
                    )),
                    source_monitor_id: current.monitor_id,
                    target_monitor_id: viewport.monitor_id.clone(),
                    old_scale: current.effective_scale,
                    new_scale: viewport.effective_scale,
                    scale_ratio_change: viewport
                        .effective_scale
                        .relative_ratio_to(current.effective_scale),
                    requires_backing_recreate: false,
                    negotiation,
                    viewport,
                    execution_steps: vec!["维持当前显示器与缩放状态，等待拖动稳定".to_string()],
                });
            }
            let within_minute = now_ms.saturating_sub(current.minute_window_start_ms) < 60_000;
            if within_minute
                && current.migration_count_in_minute >= self.hysteresis.max_migrations_per_minute
            {
                return Ok(DpiMigrationPlan {
                    window_id: window_id.clone(),
                    accepted: false,
                    suppressed_reason: Some(format!(
                        "一分钟内跨屏迁移次数达到上限 {} 次，触发防抖限流",
                        self.hysteresis.max_migrations_per_minute
                    )),
                    source_monitor_id: current.monitor_id,
                    target_monitor_id: viewport.monitor_id.clone(),
                    old_scale: current.effective_scale,
                    new_scale: viewport.effective_scale,
                    scale_ratio_change: viewport
                        .effective_scale
                        .relative_ratio_to(current.effective_scale),
                    requires_backing_recreate: false,
                    negotiation,
                    viewport,
                    execution_steps: vec![
                        "限流抑制本次 DPI 迁移，避免插件界面频繁重建".to_string(),
                    ],
                });
            }
        }

        let requires_backing_recreate = scale_changed
            || (viewport.plugin_surface_logical.width - current.plugin_surface_logical.width).abs()
                > 1e-6
            || (viewport.plugin_surface_logical.height - current.plugin_surface_logical.height)
                .abs()
                > 1e-6;

        let mut steps = Vec::new();
        if monitor_changed {
            steps.push(format!(
                "将窗口归属从显示器“{}”切换至“{}”",
                current.monitor_id, viewport.monitor_id
            ));
        }
        for call in &negotiation.protocol_calls {
            steps.push(call.clone());
        }
        if requires_backing_recreate {
            steps.push(format!(
                "重建离屏渲染缓冲为 {}x{} 物理像素（缩放比例 {:.2}x）",
                viewport.plugin_surface_physical.width,
                viewport.plugin_surface_physical.height,
                viewport.effective_scale.as_f64()
            ));
        }
        if viewport.repositioned_for_visibility {
            steps.push(format!(
                "钳位窗口外框至 ({:.1}, {:.1})，尺寸 {:.1}x{:.1}",
                viewport.outer_window_rect_logical.x,
                viewport.outer_window_rect_logical.y,
                viewport.outer_window_rect_logical.width,
                viewport.outer_window_rect_logical.height
            ));
        }

        let within_minute = now_ms.saturating_sub(current.minute_window_start_ms) < 60_000;
        let (next_count, next_start) = if within_minute {
            (
                current.migration_count_in_minute.saturating_add(1),
                current.minute_window_start_ms,
            )
        } else {
            (1, now_ms)
        };

        let updated = PluginWindowState {
            window_id: current.window_id.clone(),
            plugin_id: current.plugin_id.clone(),
            monitor_id: viewport.monitor_id.clone(),
            outer_rect_logical: viewport.outer_window_rect_logical,
            plugin_surface_logical: viewport.plugin_surface_logical,
            effective_scale: viewport.effective_scale,
            last_migration_ms: now_ms,
            migration_count_in_minute: next_count,
            minute_window_start_ms: next_start,
            scroll_x_enabled: viewport.scroll_x_enabled,
            scroll_y_enabled: viewport.scroll_y_enabled,
            compact_chrome_active: viewport.compact_chrome_active,
        };
        self.windows.insert(window_id.clone(), updated);

        Ok(DpiMigrationPlan {
            window_id: window_id.clone(),
            accepted: true,
            suppressed_reason: None,
            source_monitor_id: current.monitor_id,
            target_monitor_id: viewport.monitor_id.clone(),
            old_scale: current.effective_scale,
            new_scale: viewport.effective_scale,
            scale_ratio_change: viewport
                .effective_scale
                .relative_ratio_to(current.effective_scale),
            requires_backing_recreate,
            negotiation,
            viewport,
            execution_steps: steps,
        })
    }

    pub fn handle_monitor_disconnect(
        &mut self,
        disconnected_monitor: &MonitorId,
        new_topology: &DisplayTopology,
        now_ms: u64,
        capabilities_by_plugin: &BTreeMap<PluginInstanceId, PluginUiCapabilities>,
        host_policy: &HostScalingPolicy,
        chrome: &WindowChromeMetrics,
        viewport_policy: &ViewportConstraintPolicy,
    ) -> Result<Vec<DpiMigrationPlan>, HidpiSpecError> {
        new_topology.validate()?;
        let affected_ids: Vec<WindowId> = self
            .windows
            .values()
            .filter(|w| &w.monitor_id == disconnected_monitor)
            .map(|w| w.window_id.clone())
            .collect();

        let primary = new_topology.primary_monitor()?;
        let mut plans = Vec::new();
        for wid in affected_ids {
            let state =
                self.windows
                    .get(&wid)
                    .cloned()
                    .ok_or_else(|| HidpiSpecError::WindowNotFound {
                        window_id: wid.to_string(),
                    })?;
            let caps = capabilities_by_plugin
                .get(&state.plugin_id)
                .ok_or_else(|| HidpiSpecError::InvalidPluginCapability {
                    detail: format!("缺少插件实例“{}”的界面能力声明", state.plugin_id),
                })?;
            let relocated_rect = LogicalRect::new(
                primary.work_area_logical.x + 16.0,
                primary.work_area_logical.y + 16.0,
                state.outer_rect_logical.width,
                state.outer_rect_logical.height,
            )?;
            let plan = self.plan_and_apply_migration(
                &wid,
                new_topology,
                relocated_rect,
                MigrationTrigger::MonitorDisconnected,
                AnchorPreservationMode::TopLeft,
                None,
                now_ms,
                caps,
                host_policy,
                chrome,
                viewport_policy,
            )?;
            plans.push(plan);
        }
        Ok(plans)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub code: String,
    pub severity: AuditSeverity,
    pub subject: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReport {
    pub findings: Vec<AuditFinding>,
    pub passed: bool,
    pub fingerprint_hex: String,
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_str(hash: u64, text: &str) -> u64 {
    let h = fnv1a_update(hash, text.as_bytes());
    fnv1a_update(h, &[0xff])
}

pub fn compute_topology_fingerprint(topology: &DisplayTopology) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    let plat = match topology.platform {
        PlatformKind::Windows => "win",
        PlatformKind::MacOs => "mac",
        PlatformKind::LinuxWayland => "wayland",
        PlatformKind::LinuxX11 => "x11",
    };
    hash = fnv1a_str(hash, plat);
    for (id, mon) in &topology.monitors {
        hash = fnv1a_str(hash, id.as_str());
        hash = fnv1a_str(hash, &mon.display_name);
        hash = fnv1a_str(hash, if mon.is_primary { "1" } else { "0" });
        let line = format!(
            "{:.2},{:.2},{:.2},{:.2}|{:.2},{:.2},{:.2},{:.2}|{}x{}|{:.4}|{}|{}",
            mon.bounds_logical.x,
            mon.bounds_logical.y,
            mon.bounds_logical.width,
            mon.bounds_logical.height,
            mon.work_area_logical.x,
            mon.work_area_logical.y,
            mon.work_area_logical.width,
            mon.work_area_logical.height,
            mon.native_physical_size.width,
            mon.native_physical_size.height,
            mon.scale_factor.as_f64(),
            mon.refresh_rate_hz,
            if mon.os_dpi_virtualized {
                "virt"
            } else {
                "native"
            }
        );
        hash = fnv1a_str(hash, &line);
    }
    format!("{:016x}", hash)
}

pub fn audit_topology_and_windows(
    topology: &DisplayTopology,
    windows: &BTreeMap<WindowId, PluginWindowState>,
    max_surface_vram_bytes: u64,
) -> Result<AuditReport, HidpiSpecError> {
    topology.validate()?;
    let mut findings = Vec::new();

    let span = topology.max_scale_span_ratio();
    if span >= 2.0 {
        findings.push(AuditFinding {
            code: "DPI_SPAN_HIGH".to_string(),
            severity: AuditSeverity::Warning,
            subject: "多显示器拓扑".to_string(),
            message: format!(
                "多显示器之间最大缩放比例跨度达到 {:.2}x，跨屏拖动时需启用防振荡迟滞与异步缓冲重建",
                span
            ),
        });
    }

    for mon in topology.monitors.values() {
        if mon.os_dpi_virtualized {
            findings.push(AuditFinding {
                code: "OS_DPI_VIRTUALIZED".to_string(),
                severity: AuditSeverity::Warning,
                subject: mon.id.to_string(),
                message: format!(
                    "显示器“{}”启用了操作系统 DPI 虚拟化，插件界面可能出现光栅化模糊",
                    mon.display_name
                ),
            });
        }
        if mon.scale_factor.is_fractional() && topology.platform == PlatformKind::LinuxX11 {
            findings.push(AuditFinding {
                code: "X11_FRACTIONAL_DPI".to_string(),
                severity: AuditSeverity::Info,
                subject: mon.id.to_string(),
                message: format!(
                    "X11 环境下显示器“{}”采用小数缩放 {:.2}x，建议对插件界面启用偶数像素对齐",
                    mon.display_name,
                    mon.scale_factor.as_f64()
                ),
            });
        }
    }

    for win in windows.values() {
        match topology.monitors.get(&win.monitor_id) {
            None => {
                findings.push(AuditFinding {
                    code: "ORPHAN_WINDOW_MONITOR".to_string(),
                    severity: AuditSeverity::Critical,
                    subject: win.window_id.to_string(),
                    message: format!(
                        "插件窗口“{}”指向不存在的显示器“{}”，必须立即迁移至主显示器",
                        win.window_id, win.monitor_id
                    ),
                });
            }
            Some(mon) => {
                let overlap = win
                    .outer_rect_logical
                    .intersection_area(mon.work_area_logical);
                if overlap <= 0.0 {
                    findings.push(AuditFinding {
                        code: "WINDOW_OFFSCREEN".to_string(),
                        severity: AuditSeverity::Critical,
                        subject: win.window_id.to_string(),
                        message: format!(
                            "插件窗口“{}”完全位于显示器“{}”工作区之外，标题栏不可见",
                            win.window_id, mon.id
                        ),
                    });
                }
                let conv = convert_logical_to_physical(
                    win.plugin_surface_logical,
                    win.effective_scale,
                    PixelRoundingPolicy::Nearest,
                )?;
                let vram = conv.physical.estimated_rgba8_bytes();
                if vram > max_surface_vram_bytes {
                    findings.push(AuditFinding {
                        code: "SURFACE_VRAM_BUDGET_EXCEEDED".to_string(),
                        severity: AuditSeverity::Warning,
                        subject: win.window_id.to_string(),
                        message: format!(
                            "插件窗口“{}”离屏渲染缓冲估算占用 {} 字节，超出预算 {} 字节",
                            win.window_id, vram, max_surface_vram_bytes
                        ),
                    });
                }
            }
        }
    }

    let passed = !findings
        .iter()
        .any(|f| f.severity == AuditSeverity::Critical);
    let fingerprint_hex = compute_topology_fingerprint(topology);

    Ok(AuditReport {
        findings,
        passed,
        fingerprint_hex,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindowStateDiff {
    pub window_id: WindowId,
    pub monitor_changed: bool,
    pub scale_delta: f64,
    pub width_delta: f64,
    pub height_delta: f64,
    pub scrollbar_state_changed: bool,
}

pub fn diff_window_states(
    before: &BTreeMap<WindowId, PluginWindowState>,
    after: &BTreeMap<WindowId, PluginWindowState>,
) -> Vec<WindowStateDiff> {
    let mut diffs = Vec::new();
    for (wid, after_state) in after {
        if let Some(before_state) = before.get(wid) {
            let monitor_changed = before_state.monitor_id != after_state.monitor_id;
            let scale_delta =
                after_state.effective_scale.as_f64() - before_state.effective_scale.as_f64();
            let width_delta =
                after_state.outer_rect_logical.width - before_state.outer_rect_logical.width;
            let height_delta =
                after_state.outer_rect_logical.height - before_state.outer_rect_logical.height;
            let scrollbar_state_changed = before_state.scroll_x_enabled
                != after_state.scroll_x_enabled
                || before_state.scroll_y_enabled != after_state.scroll_y_enabled;
            if monitor_changed
                || scale_delta.abs() > 1e-6
                || width_delta.abs() > 1e-6
                || height_delta.abs() > 1e-6
                || scrollbar_state_changed
            {
                diffs.push(WindowStateDiff {
                    window_id: wid.clone(),
                    monitor_changed,
                    scale_delta,
                    width_delta,
                    height_delta,
                    scrollbar_state_changed,
                });
            }
        }
    }
    diffs
}

fn platform_to_code(platform: PlatformKind) -> &'static str {
    match platform {
        PlatformKind::Windows => "windows",
        PlatformKind::MacOs => "macos",
        PlatformKind::LinuxWayland => "linux_wayland",
        PlatformKind::LinuxX11 => "linux_x11",
    }
}

fn platform_from_code(code: &str, line: usize) -> Result<PlatformKind, HidpiSpecError> {
    match code {
        "windows" => Ok(PlatformKind::Windows),
        "macos" => Ok(PlatformKind::MacOs),
        "linux_wayland" => Ok(PlatformKind::LinuxWayland),
        "linux_x11" => Ok(PlatformKind::LinuxX11),
        _ => Err(HidpiSpecError::CodecFormatError {
            line,
            detail: format!("未知平台编码“{}”", code),
        }),
    }
}

fn orientation_to_code(orientation: MonitorOrientation) -> &'static str {
    match orientation {
        MonitorOrientation::Landscape => "landscape",
        MonitorOrientation::Portrait => "portrait",
        MonitorOrientation::LandscapeFlipped => "landscape_flipped",
        MonitorOrientation::PortraitFlipped => "portrait_flipped",
    }
}

fn orientation_from_code(code: &str, line: usize) -> Result<MonitorOrientation, HidpiSpecError> {
    match code {
        "landscape" => Ok(MonitorOrientation::Landscape),
        "portrait" => Ok(MonitorOrientation::Portrait),
        "landscape_flipped" => Ok(MonitorOrientation::LandscapeFlipped),
        "portrait_flipped" => Ok(MonitorOrientation::PortraitFlipped),
        _ => Err(HidpiSpecError::CodecFormatError {
            line,
            detail: format!("未知屏幕方向编码“{}”", code),
        }),
    }
}

pub fn encode_topology_text(topology: &DisplayTopology) -> Result<String, HidpiSpecError> {
    topology.validate()?;
    let mut lines = Vec::new();
    lines.push(CODEC_HEADER.to_string());
    lines.push(format!("PLATFORM={}", platform_to_code(topology.platform)));
    for mon in topology.monitors.values() {
        lines.push(format!(
            "MONITOR|{}|{}|{}|{:.2},{:.2},{:.2},{:.2}|{:.2},{:.2},{:.2},{:.2}|{}x{}|{:.4}|{}|{}|{}",
            mon.id.as_str(),
            mon.display_name.replace('|', "_"),
            if mon.is_primary { "1" } else { "0" },
            mon.bounds_logical.x,
            mon.bounds_logical.y,
            mon.bounds_logical.width,
            mon.bounds_logical.height,
            mon.work_area_logical.x,
            mon.work_area_logical.y,
            mon.work_area_logical.width,
            mon.work_area_logical.height,
            mon.native_physical_size.width,
            mon.native_physical_size.height,
            mon.scale_factor.as_f64(),
            mon.refresh_rate_hz,
            orientation_to_code(mon.orientation),
            if mon.os_dpi_virtualized { "1" } else { "0" },
        ));
    }
    let body = lines.join("\n");
    let checksum = format!("{:016x}", fnv1a_update(FNV_OFFSET_BASIS, body.as_bytes()));
    Ok(format!("{}\nCHECKSUM={}\n", body, checksum))
}

fn parse_rect_csv(raw: &str, line: usize) -> Result<LogicalRect, HidpiSpecError> {
    let parts: Vec<&str> = raw.split(',').collect();
    if parts.len() != 4 {
        return Err(HidpiSpecError::CodecFormatError {
            line,
            detail: "矩形字段必须包含 4 个逗号分隔数值".to_string(),
        });
    }
    let parse_num = |s: &str| -> Result<f64, HidpiSpecError> {
        s.parse::<f64>()
            .map_err(|_| HidpiSpecError::CodecFormatError {
                line,
                detail: format!("无法解析浮点数值“{}”", s),
            })
    };
    LogicalRect::new(
        parse_num(parts[0])?,
        parse_num(parts[1])?,
        parse_num(parts[2])?,
        parse_num(parts[3])?,
    )
}

pub fn decode_topology_text(text: &str) -> Result<DisplayTopology, HidpiSpecError> {
    let raw_lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    if raw_lines.len() < 4 {
        return Err(HidpiSpecError::CodecFormatError {
            line: 1,
            detail: "编码内容行数不足，缺少头部、平台、显示器或校验和行".to_string(),
        });
    }
    if raw_lines[0] != CODEC_HEADER {
        return Err(HidpiSpecError::CodecFormatError {
            line: 1,
            detail: format!("文件头不匹配，期望“{}”", CODEC_HEADER),
        });
    }
    let last_line = raw_lines[raw_lines.len() - 1];
    let expected_checksum =
        last_line
            .strip_prefix("CHECKSUM=")
            .ok_or_else(|| HidpiSpecError::CodecFormatError {
                line: raw_lines.len(),
                detail: "末行缺少 CHECKSUM= 校验和声明".to_string(),
            })?;
    let body = raw_lines[..raw_lines.len() - 1].join("\n");
    let actual_checksum = format!("{:016x}", fnv1a_update(FNV_OFFSET_BASIS, body.as_bytes()));
    if actual_checksum != expected_checksum {
        return Err(HidpiSpecError::ChecksumMismatch {
            expected: expected_checksum.to_string(),
            actual: actual_checksum,
        });
    }

    let platform_code =
        raw_lines[1]
            .strip_prefix("PLATFORM=")
            .ok_or_else(|| HidpiSpecError::CodecFormatError {
                line: 2,
                detail: "第 2 行必须为 PLATFORM= 声明".to_string(),
            })?;
    let platform = platform_from_code(platform_code, 2)?;

    let mut monitors = Vec::new();
    for (idx, line_str) in raw_lines[2..raw_lines.len() - 1].iter().enumerate() {
        let line_no = idx + 3;
        let fields: Vec<&str> = line_str.split('|').collect();
        if fields.len() != 11 || fields[0] != "MONITOR" {
            return Err(HidpiSpecError::CodecFormatError {
                line: line_no,
                detail: "MONITOR 记录字段数必须为 11 段".to_string(),
            });
        }
        let id = MonitorId::new(fields[1])?;
        let display_name = fields[2].to_string();
        let is_primary = match fields[3] {
            "1" => true,
            "0" => false,
            other => {
                return Err(HidpiSpecError::CodecFormatError {
                    line: line_no,
                    detail: format!("主显示器标记无效：“{}”", other),
                });
            }
        };
        let bounds_logical = parse_rect_csv(fields[4], line_no)?;
        let work_area_logical = parse_rect_csv(fields[5], line_no)?;
        let phys_parts: Vec<&str> = fields[6].split('x').collect();
        if phys_parts.len() != 2 {
            return Err(HidpiSpecError::CodecFormatError {
                line: line_no,
                detail: "物理分辨率字段必须为 宽x高 格式".to_string(),
            });
        }
        let phys_w =
            phys_parts[0]
                .parse::<u32>()
                .map_err(|_| HidpiSpecError::CodecFormatError {
                    line: line_no,
                    detail: "无法解析物理宽度".to_string(),
                })?;
        let phys_h =
            phys_parts[1]
                .parse::<u32>()
                .map_err(|_| HidpiSpecError::CodecFormatError {
                    line: line_no,
                    detail: "无法解析物理高度".to_string(),
                })?;
        let native_physical_size = PhysicalSize::new(phys_w, phys_h)?;
        let scale_raw = fields[7]
            .parse::<f64>()
            .map_err(|_| HidpiSpecError::CodecFormatError {
                line: line_no,
                detail: "无法解析缩放比例".to_string(),
            })?;
        let scale_factor = ScaleFactor::new(scale_raw)?;
        let refresh_rate_hz =
            fields[8]
                .parse::<u16>()
                .map_err(|_| HidpiSpecError::CodecFormatError {
                    line: line_no,
                    detail: "无法解析刷新率".to_string(),
                })?;
        let orientation = orientation_from_code(fields[9], line_no)?;
        let os_dpi_virtualized = match fields[10] {
            "1" => true,
            "0" => false,
            other => {
                return Err(HidpiSpecError::CodecFormatError {
                    line: line_no,
                    detail: format!("虚拟化标记无效：“{}”", other),
                });
            }
        };
        monitors.push(MonitorSpec {
            id,
            display_name,
            is_primary,
            bounds_logical,
            work_area_logical,
            native_physical_size,
            scale_factor,
            refresh_rate_hz,
            orientation,
            os_dpi_virtualized,
        });
    }

    DisplayTopology::new(platform, monitors)
}

#[cfg(test)]
mod tests;
