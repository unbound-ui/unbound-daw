use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

fn fnv1a_init() -> u64 {
    0xcbf2_9ce4_8422_2325
}

fn fnv1a_update_byte(hash: u64, byte: u8) -> u64 {
    let x = hash ^ u64::from(byte);
    x.wrapping_mul(0x0100_0000_01b3)
}

fn fnv1a_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash = fnv1a_update_byte(hash, b);
    }
    hash
}

fn fnv1a_update_str(hash: u64, s: &str) -> u64 {
    let h = fnv1a_update_bytes(hash, &(s.len() as u64).to_le_bytes());
    fnv1a_update_bytes(h, s.as_bytes())
}

fn fnv1a_update_i32(hash: u64, v: i32) -> u64 {
    fnv1a_update_bytes(hash, &v.to_le_bytes())
}

fn fnv1a_update_u32(hash: u64, v: u32) -> u64 {
    fnv1a_update_bytes(hash, &v.to_le_bytes())
}

fn fnv1a_update_u64(hash: u64, v: u64) -> u64 {
    fnv1a_update_bytes(hash, &v.to_le_bytes())
}

fn fnv1a_update_f64(hash: u64, v: f64) -> u64 {
    let normalized = if v == 0.0 { 0.0_f64 } else { v };
    fnv1a_update_bytes(hash, &normalized.to_bits().to_le_bytes())
}

fn fnv1a_update_bool(hash: u64, v: bool) -> u64 {
    fnv1a_update_byte(hash, if v { 1 } else { 0 })
}

fn hex_u64(value: u64) -> String {
    format!("{value:016x}")
}

fn escape_field(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '|' => out.push_str("\\p"),
            '=' => out.push_str("\\e"),
            other => out.push(other),
        }
    }
    out
}

fn unescape_field(input: &str) -> Result<String, LayoutError> {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('p') => out.push('|'),
                Some('e') => out.push('='),
                Some(other) => {
                    return Err(LayoutError::InvalidPayloadFormat(format!(
                        "发现非法转义序列: \\{other}"
                    )));
                }
                None => {
                    return Err(LayoutError::InvalidPayloadFormat(
                        "字段末尾存在未闭合的反斜杠转义".to_string(),
                    ));
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

fn split_escaped_pipes(line: &str) -> Result<Vec<String>, LayoutError> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut escaped = false;
    for ch in line.chars() {
        if escaped {
            current.push('\\');
            current.push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '|' {
            parts.push(std::mem::take(&mut current));
        } else {
            current.push(ch);
        }
    }
    if escaped {
        return Err(LayoutError::InvalidPayloadFormat(
            "记录行末尾存在悬空转义符".to_string(),
        ));
    }
    parts.push(current);
    Ok(parts)
}

fn parse_i32_field(raw: &str, field: &str) -> Result<i32, LayoutError> {
    raw.parse::<i32>()
        .map_err(|_| LayoutError::InvalidFieldValue {
            field: field.to_string(),
            detail: format!("无法解析为 32 位整数: {raw}"),
        })
}

fn parse_u32_field(raw: &str, field: &str) -> Result<u32, LayoutError> {
    raw.parse::<u32>()
        .map_err(|_| LayoutError::InvalidFieldValue {
            field: field.to_string(),
            detail: format!("无法解析为无符号 32 位整数: {raw}"),
        })
}

fn parse_u64_field(raw: &str, field: &str) -> Result<u64, LayoutError> {
    raw.parse::<u64>()
        .map_err(|_| LayoutError::InvalidFieldValue {
            field: field.to_string(),
            detail: format!("无法解析为无符号 64 位整数: {raw}"),
        })
}

fn parse_f64_field(raw: &str, field: &str) -> Result<f64, LayoutError> {
    let v = raw
        .parse::<f64>()
        .map_err(|_| LayoutError::InvalidFieldValue {
            field: field.to_string(),
            detail: format!("无法解析为浮点数: {raw}"),
        })?;
    if !v.is_finite() {
        return Err(LayoutError::InvalidFieldValue {
            field: field.to_string(),
            detail: format!("浮点数值必须为有限实数: {raw}"),
        });
    }
    Ok(v)
}

fn parse_bool_field(raw: &str, field: &str) -> Result<bool, LayoutError> {
    match raw {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        _ => Err(LayoutError::InvalidFieldValue {
            field: field.to_string(),
            detail: format!("无法解析为布尔值: {raw}"),
        }),
    }
}

fn round_with_mode(value: f64, mode: ScaleRoundingMode) -> f64 {
    match mode {
        ScaleRoundingMode::Nearest => value.round(),
        ScaleRoundingMode::Floor => value.floor(),
        ScaleRoundingMode::Ceil => value.ceil(),
    }
}

fn checked_f64_to_i32(value: f64, context: &str) -> Result<i32, LayoutError> {
    if !value.is_finite() {
        return Err(LayoutError::NumericOverflow(format!(
            "{context}: 结果非有限数值"
        )));
    }
    if value < f64::from(i32::MIN) || value > f64::from(i32::MAX) {
        return Err(LayoutError::NumericOverflow(format!(
            "{context}: 数值超出 32 位有符号整数范围 ({value})"
        )));
    }
    Ok(value as i32)
}

fn checked_f64_to_u32(value: f64, context: &str) -> Result<u32, LayoutError> {
    if !value.is_finite() || value < 0.0 {
        return Err(LayoutError::NumericOverflow(format!(
            "{context}: 结果必须为非负有限数值 ({value})"
        )));
    }
    if value > f64::from(u32::MAX) {
        return Err(LayoutError::NumericOverflow(format!(
            "{context}: 数值超出无符号 32 位整数范围 ({value})"
        )));
    }
    Ok(value as u32)
}

fn validate_non_empty_id(id: &str) -> bool {
    let trimmed = id.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return false;
    }
    trimmed
        .chars()
        .all(|c| !c.is_control() && c != '\n' && c != '\r' && c != '\0')
}

#[derive(Debug, Clone, PartialEq)]
pub enum LayoutError {
    InvalidMonitorId(String),
    DuplicateMonitorId(String),
    EmptyMonitorTopology,
    InvalidScaleFactor {
        monitor_id: String,
        value: f64,
    },
    InvalidResolution {
        monitor_id: String,
        width: u32,
        height: u32,
    },
    InvalidWorkArea {
        monitor_id: String,
    },
    InvalidWindowId(String),
    DuplicateWindowId(String),
    InvalidWindowSize {
        window_id: String,
        width: i64,
        height: i64,
    },
    InvalidMinMaxSize {
        window_id: String,
    },
    InvalidVisibilityRatio {
        ratio: f64,
    },
    InvalidPayloadFormat(String),
    UnsupportedSchemaVersion {
        found: u32,
        expected: u32,
    },
    ChecksumMismatch {
        expected: String,
        actual: String,
    },
    MissingRequiredField(String),
    InvalidFieldValue {
        field: String,
        detail: String,
    },
    NumericOverflow(String),
    UnknownMonitorReference(String),
    UnknownWindowReference(String),
    SnapshotTooLarge {
        count: usize,
        limit: usize,
    },
    ConflictingPrimaryMonitor {
        first: String,
        second: String,
    },
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMonitorId(id) => {
                write!(f, "显示器标识非法（为空、过长或包含控制字符）: {id}")
            }
            Self::DuplicateMonitorId(id) => {
                write!(f, "显示器拓扑中存在重复标识: {id}")
            }
            Self::EmptyMonitorTopology => {
                write!(f, "显示器拓扑不能为空，至少需要一台可用显示器")
            }
            Self::InvalidScaleFactor { monitor_id, value } => {
                write!(
                    f,
                    "显示器 {monitor_id} 的 DPI 缩放倍率非法: {value}（允许范围 0.50 至 4.00）"
                )
            }
            Self::InvalidResolution {
                monitor_id,
                width,
                height,
            } => {
                write!(f, "显示器 {monitor_id} 的物理分辨率非法: {width}x{height}")
            }
            Self::InvalidWorkArea { monitor_id } => {
                write!(f, "显示器 {monitor_id} 的工作区域非法或超出物理边界")
            }
            Self::InvalidWindowId(id) => {
                write!(f, "窗口标识非法（为空、过长或包含控制字符）: {id}")
            }
            Self::DuplicateWindowId(id) => {
                write!(f, "布局快照中存在重复窗口标识: {id}")
            }
            Self::InvalidWindowSize {
                window_id,
                width,
                height,
            } => {
                write!(f, "窗口 {window_id} 的尺寸非法: {width}x{height}")
            }
            Self::InvalidMinMaxSize { window_id } => {
                write!(
                    f,
                    "窗口 {window_id} 的最小尺寸约束大于最大尺寸约束或非正有限数"
                )
            }
            Self::InvalidVisibilityRatio { ratio } => {
                write!(f, "最小可见面积比例非法: {ratio}（允许范围 0.05 至 1.00）")
            }
            Self::InvalidPayloadFormat(msg) => {
                write!(f, "布局快照格式非法: {msg}")
            }
            Self::UnsupportedSchemaVersion { found, expected } => {
                write!(
                    f,
                    "不支持的布局快照版本: 实际为 {found}，当前仅支持 {expected}"
                )
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(f, "布局快照校验和不匹配: 预期 {expected}，实际 {actual}")
            }
            Self::MissingRequiredField(field) => {
                write!(f, "布局快照缺少必填字段: {field}")
            }
            Self::InvalidFieldValue { field, detail } => {
                write!(f, "字段 {field} 取值非法: {detail}")
            }
            Self::NumericOverflow(msg) => {
                write!(f, "几何计算发生数值溢出: {msg}")
            }
            Self::UnknownMonitorReference(id) => {
                write!(f, "引用了不存在的显示器标识: {id}")
            }
            Self::UnknownWindowReference(id) => {
                write!(f, "引用了不存在的窗口标识: {id}")
            }
            Self::SnapshotTooLarge { count, limit } => {
                write!(f, "布局快照条目数量超出上限: 实际 {count}，上限 {limit}")
            }
            Self::ConflictingPrimaryMonitor { first, second } => {
                write!(f, "显示器拓扑中存在多个主显示器标记: {first} 与 {second}")
            }
        }
    }
}

impl Error for LayoutError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScaleRoundingMode {
    Nearest,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DpiScale {
    factor: f64,
}

impl DpiScale {
    pub fn from_raw(value: f64, monitor_id: &str) -> Result<Self, LayoutError> {
        if !value.is_finite() || value < 0.5 || value > 4.0 {
            return Err(LayoutError::InvalidScaleFactor {
                monitor_id: monitor_id.to_string(),
                value,
            });
        }
        Ok(Self { factor: value })
    }

    pub fn from_dpi(dpi: f64, monitor_id: &str) -> Result<Self, LayoutError> {
        Self::from_raw(dpi / 96.0, monitor_id)
    }

    pub fn scale_100() -> Self {
        Self { factor: 1.0 }
    }

    pub fn scale_125() -> Self {
        Self { factor: 1.25 }
    }

    pub fn scale_150() -> Self {
        Self { factor: 1.5 }
    }

    pub fn scale_200() -> Self {
        Self { factor: 2.0 }
    }

    pub fn scale_250() -> Self {
        Self { factor: 2.5 }
    }

    pub fn scale_300() -> Self {
        Self { factor: 3.0 }
    }

    pub fn as_f64(self) -> f64 {
        self.factor
    }

    pub fn to_dpi(self) -> f64 {
        self.factor * 96.0
    }

    pub fn percent(self) -> u32 {
        (self.factor * 100.0).round() as u32
    }

    pub fn is_fractional(self) -> bool {
        (self.factor - self.factor.round()).abs() > 1e-6
    }

    pub fn approx_eq(self, other: Self, epsilon: f64) -> bool {
        (self.factor - other.factor).abs() <= epsilon
    }

    pub fn logical_to_physical_scalar(
        self,
        logical: f64,
        mode: ScaleRoundingMode,
    ) -> Result<i32, LayoutError> {
        let rounded = round_with_mode(logical * self.factor, mode);
        checked_f64_to_i32(rounded, "逻辑坐标转物理坐标")
    }

    pub fn logical_to_physical_len(
        self,
        logical: f64,
        mode: ScaleRoundingMode,
    ) -> Result<u32, LayoutError> {
        let rounded = round_with_mode(logical * self.factor, mode);
        checked_f64_to_u32(rounded, "逻辑尺寸转物理尺寸")
    }

    pub fn physical_to_logical_scalar(self, physical: i32) -> f64 {
        f64::from(physical) / self.factor
    }

    pub fn physical_to_logical_len(self, physical: u32) -> f64 {
        f64::from(physical) / self.factor
    }

    pub fn logical_rect_to_physical(
        self,
        logical: LogicalRect,
        mode: ScaleRoundingMode,
    ) -> Result<PhysicalRect, LayoutError> {
        let x = self.logical_to_physical_scalar(logical.x, mode)?;
        let y = self.logical_to_physical_scalar(logical.y, mode)?;
        let width = self.logical_to_physical_len(logical.width, mode)?;
        let height = self.logical_to_physical_len(logical.height, mode)?;
        Ok(PhysicalRect {
            x,
            y,
            width,
            height,
        })
    }

    pub fn physical_rect_to_logical(self, physical: PhysicalRect) -> LogicalRect {
        LogicalRect {
            x: self.physical_to_logical_scalar(physical.x),
            y: self.physical_to_logical_scalar(physical.y),
            width: self.physical_to_logical_len(physical.width),
            height: self.physical_to_logical_len(physical.height),
        }
    }

    pub fn snap_logical_to_pixel_grid(self, logical: f64) -> f64 {
        (logical * self.factor).round() / self.factor
    }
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
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(self) -> i64 {
        i64::from(self.x) + i64::from(self.width)
    }

    pub fn bottom(self) -> i64 {
        i64::from(self.y) + i64::from(self.height)
    }

    pub fn area(self) -> u128 {
        u128::from(self.width) * u128::from(self.height)
    }

    pub fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }

    pub fn contains_point(self, point: PhysicalPoint) -> bool {
        let px = i64::from(point.x);
        let py = i64::from(point.y);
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

    pub fn intersection(self, other: Self) -> Option<Self> {
        let left = i64::from(self.x).max(i64::from(other.x));
        let top = i64::from(self.y).max(i64::from(other.y));
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        if right <= left || bottom <= top {
            return None;
        }
        let width = (right - left) as u64;
        let height = (bottom - top) as u64;
        if width > u64::from(u32::MAX) || height > u64::from(u32::MAX) {
            return None;
        }
        let x = i32::try_from(left).ok()?;
        let y = i32::try_from(top).ok()?;
        Some(Self {
            x,
            y,
            width: width as u32,
            height: height as u32,
        })
    }

    pub fn overlap_area(self, other: Self) -> u128 {
        self.intersection(other).map_or(0, Self::area)
    }

    pub fn visibility_ratio_in(self, bounds: Self) -> f64 {
        let total = self.area();
        if total == 0 {
            return 0.0;
        }
        let visible = self.overlap_area(bounds);
        (visible as f64) / (total as f64)
    }

    pub fn union_with(self, other: Self) -> Result<Self, LayoutError> {
        let left = i64::from(self.x).min(i64::from(other.x));
        let top = i64::from(self.y).min(i64::from(other.y));
        let right = self.right().max(other.right());
        let bottom = self.bottom().max(other.bottom());
        let x = i32::try_from(left)
            .map_err(|_| LayoutError::NumericOverflow("虚拟桌面左边界溢出".to_string()))?;
        let y = i32::try_from(top)
            .map_err(|_| LayoutError::NumericOverflow("虚拟桌面上边界溢出".to_string()))?;
        let width = u32::try_from(right - left)
            .map_err(|_| LayoutError::NumericOverflow("虚拟桌面宽度溢出".to_string()))?;
        let height = u32::try_from(bottom - top)
            .map_err(|_| LayoutError::NumericOverflow("虚拟桌面高度溢出".to_string()))?;
        Ok(Self {
            x,
            y,
            width,
            height,
        })
    }

    pub fn center(self) -> PhysicalPoint {
        let cx = i64::from(self.x) + i64::from(self.width / 2);
        let cy = i64::from(self.y) + i64::from(self.height / 2);
        PhysicalPoint {
            x: cx.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
            y: cy.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        }
    }

    pub fn titlebar_strip(self, height_px: u32) -> Self {
        let strip_h = height_px.min(self.height);
        Self {
            x: self.x,
            y: self.y,
            width: self.width,
            height: strip_h,
        }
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
    pub fn is_valid_positive(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width > 0.0 && self.height > 0.0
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
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn is_valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.0
            && self.height > 0.0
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
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Landscape => "landscape",
            Self::Portrait => "portrait",
            Self::LandscapeFlipped => "landscape_flipped",
            Self::PortraitFlipped => "portrait_flipped",
        }
    }

    pub fn from_tag(tag: &str) -> Result<Self, LayoutError> {
        match tag {
            "landscape" => Ok(Self::Landscape),
            "portrait" => Ok(Self::Portrait),
            "landscape_flipped" => Ok(Self::LandscapeFlipped),
            "portrait_flipped" => Ok(Self::PortraitFlipped),
            _ => Err(LayoutError::InvalidFieldValue {
                field: "orientation".to_string(),
                detail: format!("未知显示器方向: {tag}"),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorInfo {
    pub id: String,
    pub name: String,
    pub physical_bounds: PhysicalRect,
    pub work_area: PhysicalRect,
    pub scale: DpiScale,
    pub is_primary: bool,
    pub refresh_hz: u32,
    pub orientation: MonitorOrientation,
}

impl MonitorInfo {
    pub fn validate(&self) -> Result<(), LayoutError> {
        if !validate_non_empty_id(&self.id) {
            return Err(LayoutError::InvalidMonitorId(self.id.clone()));
        }
        if self.physical_bounds.width < 320 || self.physical_bounds.height < 200 {
            return Err(LayoutError::InvalidResolution {
                monitor_id: self.id.clone(),
                width: self.physical_bounds.width,
                height: self.physical_bounds.height,
            });
        }
        if self.work_area.is_empty() || !self.physical_bounds.contains_rect(self.work_area) {
            return Err(LayoutError::InvalidWorkArea {
                monitor_id: self.id.clone(),
            });
        }
        let _ = DpiScale::from_raw(self.scale.as_f64(), &self.id)?;
        if self.refresh_hz == 0 {
            return Err(LayoutError::InvalidFieldValue {
                field: "refresh_hz".to_string(),
                detail: format!("显示器 {} 的刷新率必须大于 0", self.id),
            });
        }
        Ok(())
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = fnv1a_init();
        h = fnv1a_update_str(h, &self.id);
        h = fnv1a_update_str(h, &self.name);
        h = fnv1a_update_i32(h, self.physical_bounds.x);
        h = fnv1a_update_i32(h, self.physical_bounds.y);
        h = fnv1a_update_u32(h, self.physical_bounds.width);
        h = fnv1a_update_u32(h, self.physical_bounds.height);
        h = fnv1a_update_i32(h, self.work_area.x);
        h = fnv1a_update_i32(h, self.work_area.y);
        h = fnv1a_update_u32(h, self.work_area.width);
        h = fnv1a_update_u32(h, self.work_area.height);
        h = fnv1a_update_f64(h, self.scale.as_f64());
        h = fnv1a_update_bool(h, self.is_primary);
        h = fnv1a_update_u32(h, self.refresh_hz);
        h = fnv1a_update_str(h, self.orientation.as_str());
        h
    }

    pub fn logical_work_area(&self) -> LogicalRect {
        self.scale.physical_rect_to_logical(self.work_area)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorTopology {
    monitors: BTreeMap<String, MonitorInfo>,
    primary_id: String,
}

impl MonitorTopology {
    pub fn from_monitors(list: Vec<MonitorInfo>) -> Result<Self, LayoutError> {
        if list.is_empty() {
            return Err(LayoutError::EmptyMonitorTopology);
        }
        let mut monitors = BTreeMap::new();
        let mut primary_id: Option<String> = None;
        for info in list {
            info.validate()?;
            if monitors.contains_key(&info.id) {
                return Err(LayoutError::DuplicateMonitorId(info.id));
            }
            if info.is_primary {
                if let Some(ref existing) = primary_id {
                    return Err(LayoutError::ConflictingPrimaryMonitor {
                        first: existing.clone(),
                        second: info.id,
                    });
                }
                primary_id = Some(info.id.clone());
            }
            monitors.insert(info.id.clone(), info);
        }
        let resolved_primary = match primary_id {
            Some(id) => id,
            None => {
                let first_id = monitors
                    .keys()
                    .next()
                    .cloned()
                    .ok_or(LayoutError::EmptyMonitorTopology)?;
                if let Some(first) = monitors.get_mut(&first_id) {
                    first.is_primary = true;
                }
                first_id
            }
        };
        Ok(Self {
            monitors,
            primary_id: resolved_primary,
        })
    }

    pub fn len(&self) -> usize {
        self.monitors.len()
    }

    pub fn is_empty(&self) -> bool {
        self.monitors.is_empty()
    }

    pub fn monitors(&self) -> &BTreeMap<String, MonitorInfo> {
        &self.monitors
    }

    pub fn get(&self, id: &str) -> Option<&MonitorInfo> {
        self.monitors.get(id)
    }

    pub fn primary_id(&self) -> &str {
        &self.primary_id
    }

    pub fn primary(&self) -> Result<&MonitorInfo, LayoutError> {
        self.monitors
            .get(&self.primary_id)
            .ok_or_else(|| LayoutError::UnknownMonitorReference(self.primary_id.clone()))
    }

    pub fn topology_fingerprint(&self) -> u64 {
        let mut h = fnv1a_init();
        h = fnv1a_update_u64(h, self.monitors.len() as u64);
        for info in self.monitors.values() {
            h = fnv1a_update_u64(h, info.fingerprint());
        }
        h
    }

    pub fn virtual_desktop_bounds(&self) -> Result<PhysicalRect, LayoutError> {
        let mut iter = self.monitors.values();
        let first = iter.next().ok_or(LayoutError::EmptyMonitorTopology)?;
        let mut bounds = first.physical_bounds;
        for info in iter {
            bounds = bounds.union_with(info.physical_bounds)?;
        }
        Ok(bounds)
    }

    pub fn find_monitor_containing_point(&self, point: PhysicalPoint) -> Option<&MonitorInfo> {
        for info in self.monitors.values() {
            if info.physical_bounds.contains_point(point) {
                return Some(info);
            }
        }
        None
    }

    pub fn find_best_monitor_for_rect(
        &self,
        rect: PhysicalRect,
    ) -> Result<&MonitorInfo, LayoutError> {
        let mut best: Option<(&MonitorInfo, u128)> = None;
        for info in self.monitors.values() {
            let overlap = rect.overlap_area(info.work_area);
            let should_replace = match best {
                None => true,
                Some((curr, curr_overlap)) => {
                    if overlap != curr_overlap {
                        overlap > curr_overlap
                    } else if info.is_primary != curr.is_primary {
                        info.is_primary
                    } else {
                        info.id < curr.id
                    }
                }
            };
            if should_replace {
                best = Some((info, overlap));
            }
        }
        match best {
            Some((info, overlap)) if overlap > 0 => Ok(info),
            _ => self.primary(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WindowRole {
    MainWindow,
    MixerWindow,
    PianoRollWindow,
    PluginEditor,
    TransportBar,
    BrowserPanel,
    MeterBridge,
    FloatingTool,
}

impl WindowRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MainWindow => "main_window",
            Self::MixerWindow => "mixer_window",
            Self::PianoRollWindow => "piano_roll_window",
            Self::PluginEditor => "plugin_editor",
            Self::TransportBar => "transport_bar",
            Self::BrowserPanel => "browser_panel",
            Self::MeterBridge => "meter_bridge",
            Self::FloatingTool => "floating_tool",
        }
    }

    pub fn from_tag(tag: &str) -> Result<Self, LayoutError> {
        match tag {
            "main_window" => Ok(Self::MainWindow),
            "mixer_window" => Ok(Self::MixerWindow),
            "piano_roll_window" => Ok(Self::PianoRollWindow),
            "plugin_editor" => Ok(Self::PluginEditor),
            "transport_bar" => Ok(Self::TransportBar),
            "browser_panel" => Ok(Self::BrowserPanel),
            "meter_bridge" => Ok(Self::MeterBridge),
            "floating_tool" => Ok(Self::FloatingTool),
            _ => Err(LayoutError::InvalidFieldValue {
                field: "role".to_string(),
                detail: format!("未知窗口角色: {tag}"),
            }),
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
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Maximized => "maximized",
            Self::Minimized => "minimized",
            Self::Fullscreen => "fullscreen",
        }
    }

    pub fn from_tag(tag: &str) -> Result<Self, LayoutError> {
        match tag {
            "normal" => Ok(Self::Normal),
            "maximized" => Ok(Self::Maximized),
            "minimized" => Ok(Self::Minimized),
            "fullscreen" => Ok(Self::Fullscreen),
            _ => Err(LayoutError::InvalidFieldValue {
                field: "state".to_string(),
                detail: format!("未知窗口状态: {tag}"),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DockAnchor {
    Left,
    Right,
    Top,
    Bottom,
    Center,
}

impl DockAnchor {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::Center => "center",
        }
    }

    pub fn from_tag(tag: &str) -> Result<Self, LayoutError> {
        match tag {
            "left" => Ok(Self::Left),
            "right" => Ok(Self::Right),
            "top" => Ok(Self::Top),
            "bottom" => Ok(Self::Bottom),
            "center" => Ok(Self::Center),
            _ => Err(LayoutError::InvalidFieldValue {
                field: "dock_anchor".to_string(),
                detail: format!("未知停靠锚点: {tag}"),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowConstraints {
    pub min_logical_size: LogicalSize,
    pub max_logical_size: Option<LogicalSize>,
    pub min_visible_ratio: f64,
    pub min_titlebar_visible_px: u32,
}

impl WindowConstraints {
    pub fn default_for_role(role: WindowRole) -> Self {
        let min_logical_size = match role {
            WindowRole::MainWindow => LogicalSize {
                width: 800.0,
                height: 540.0,
            },
            WindowRole::MixerWindow => LogicalSize {
                width: 480.0,
                height: 360.0,
            },
            WindowRole::PianoRollWindow => LogicalSize {
                width: 520.0,
                height: 340.0,
            },
            WindowRole::PluginEditor => LogicalSize {
                width: 240.0,
                height: 160.0,
            },
            WindowRole::TransportBar => LogicalSize {
                width: 360.0,
                height: 56.0,
            },
            WindowRole::BrowserPanel => LogicalSize {
                width: 220.0,
                height: 300.0,
            },
            WindowRole::MeterBridge => LogicalSize {
                width: 240.0,
                height: 120.0,
            },
            WindowRole::FloatingTool => LogicalSize {
                width: 200.0,
                height: 120.0,
            },
        };
        Self {
            min_logical_size,
            max_logical_size: None,
            min_visible_ratio: 0.4,
            min_titlebar_visible_px: 28,
        }
    }

    pub fn validate(&self, window_id: &str) -> Result<(), LayoutError> {
        if !self.min_logical_size.is_valid_positive() {
            return Err(LayoutError::InvalidMinMaxSize {
                window_id: window_id.to_string(),
            });
        }
        if let Some(max_sz) = self.max_logical_size {
            if !max_sz.is_valid_positive()
                || max_sz.width < self.min_logical_size.width
                || max_sz.height < self.min_logical_size.height
            {
                return Err(LayoutError::InvalidMinMaxSize {
                    window_id: window_id.to_string(),
                });
            }
        }
        if !self.min_visible_ratio.is_finite()
            || self.min_visible_ratio < 0.05
            || self.min_visible_ratio > 1.0
        {
            return Err(LayoutError::InvalidVisibilityRatio {
                ratio: self.min_visible_ratio,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SavedWindowLayout {
    pub window_id: String,
    pub role: WindowRole,
    pub monitor_id: String,
    pub monitor_fingerprint: u64,
    pub logical_rect: LogicalRect,
    pub physical_rect: PhysicalRect,
    pub saved_scale: DpiScale,
    pub state: WindowState,
    pub z_order: u32,
    pub dock_anchor: Option<DockAnchor>,
    pub last_modified_epoch_ms: u64,
}

impl SavedWindowLayout {
    pub fn validate(&self) -> Result<(), LayoutError> {
        if !validate_non_empty_id(&self.window_id) {
            return Err(LayoutError::InvalidWindowId(self.window_id.clone()));
        }
        if !validate_non_empty_id(&self.monitor_id) {
            return Err(LayoutError::InvalidMonitorId(self.monitor_id.clone()));
        }
        if !self.logical_rect.is_valid() {
            return Err(LayoutError::InvalidWindowSize {
                window_id: self.window_id.clone(),
                width: self.logical_rect.width as i64,
                height: self.logical_rect.height as i64,
            });
        }
        if self.physical_rect.is_empty() {
            return Err(LayoutError::InvalidWindowSize {
                window_id: self.window_id.clone(),
                width: i64::from(self.physical_rect.width),
                height: i64::from(self.physical_rect.height),
            });
        }
        let _ = DpiScale::from_raw(self.saved_scale.as_f64(), &self.monitor_id)?;
        Ok(())
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = fnv1a_init();
        h = fnv1a_update_str(h, &self.window_id);
        h = fnv1a_update_str(h, self.role.as_str());
        h = fnv1a_update_str(h, &self.monitor_id);
        h = fnv1a_update_u64(h, self.monitor_fingerprint);
        h = fnv1a_update_f64(h, self.logical_rect.x);
        h = fnv1a_update_f64(h, self.logical_rect.y);
        h = fnv1a_update_f64(h, self.logical_rect.width);
        h = fnv1a_update_f64(h, self.logical_rect.height);
        h = fnv1a_update_i32(h, self.physical_rect.x);
        h = fnv1a_update_i32(h, self.physical_rect.y);
        h = fnv1a_update_u32(h, self.physical_rect.width);
        h = fnv1a_update_u32(h, self.physical_rect.height);
        h = fnv1a_update_f64(h, self.saved_scale.as_f64());
        h = fnv1a_update_str(h, self.state.as_str());
        h = fnv1a_update_u32(h, self.z_order);
        match self.dock_anchor {
            Some(anchor) => {
                h = fnv1a_update_bool(h, true);
                h = fnv1a_update_str(h, anchor.as_str());
            }
            None => {
                h = fnv1a_update_bool(h, false);
            }
        }
        h = fnv1a_update_u64(h, self.last_modified_epoch_ms);
        h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RestoreReason {
    ExactMatch,
    RescaledForDpiChange,
    MonitorDisconnectedFallbackPrimary,
    MonitorDisconnectedFallbackBestMatch,
    ClampedToWorkArea,
    ShrunkToFitMonitor,
    ExpandedToMinSize,
    StateNormalizedMaximized,
    StateNormalizedFullscreen,
    MinimizedRestoredAsNormal,
    CascadedToAvoidOverlap,
}

impl RestoreReason {
    pub fn description_zh(self) -> &'static str {
        match self {
            Self::ExactMatch => "与保存时的显示器及 DPI 完全匹配",
            Self::RescaledForDpiChange => "检测到显示器 DPI 变化，已按逻辑尺寸重新缩放",
            Self::MonitorDisconnectedFallbackPrimary => "原显示器已断开，已回退到主显示器",
            Self::MonitorDisconnectedFallbackBestMatch => {
                "原显示器已断开，已回退到重叠度最高的显示器"
            }
            Self::ClampedToWorkArea => "窗口部分越界，已平移钳制到目标工作区内",
            Self::ShrunkToFitMonitor => "窗口尺寸大于目标工作区，已等比例或按边界收缩",
            Self::ExpandedToMinSize => "窗口尺寸低于最小约束，已扩展至最小逻辑尺寸",
            Self::StateNormalizedMaximized => "最大化状态已对齐至目标显示器工作区",
            Self::StateNormalizedFullscreen => "全屏状态已对齐至目标显示器物理边界",
            Self::MinimizedRestoredAsNormal => "最小化窗口按策略恢复为常规可见状态",
            Self::CascadedToAvoidOverlap => "与其他回退窗口位置重叠，已应用级联偏移",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RestoreOptions {
    pub rounding_mode: ScaleRoundingMode,
    pub prefer_best_overlap_on_disconnect: bool,
    pub restore_minimized_as_normal: bool,
    pub cascade_offset_px: u32,
    pub dpi_change_epsilon: f64,
    pub snap_to_pixel_grid: bool,
}

impl RestoreOptions {
    pub fn standard() -> Self {
        Self {
            rounding_mode: ScaleRoundingMode::Nearest,
            prefer_best_overlap_on_disconnect: true,
            restore_minimized_as_normal: false,
            cascade_offset_px: 28,
            dpi_change_epsilon: 0.01,
            snap_to_pixel_grid: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RestoreDecision {
    pub window_id: String,
    pub target_monitor_id: String,
    pub target_scale: DpiScale,
    pub restored_physical_rect: PhysicalRect,
    pub restored_logical_rect: LogicalRect,
    pub restored_state: WindowState,
    pub adjusted: bool,
    pub reasons: Vec<RestoreReason>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RestoreReport {
    pub topology_fingerprint: u64,
    pub decisions: BTreeMap<String, RestoreDecision>,
    pub total_windows: usize,
    pub adjusted_windows: usize,
    pub disconnected_fallbacks: usize,
    pub dpi_rescaled_windows: usize,
}

fn clamp_size_to_constraints_and_bounds(
    logical_size: LogicalSize,
    target_scale: DpiScale,
    target_work_area: PhysicalRect,
    constraints: &WindowConstraints,
    mode: ScaleRoundingMode,
    reasons: &mut Vec<RestoreReason>,
) -> Result<(PhysicalSize, bool), LayoutError> {
    let mut adjusted = false;
    let mut lw = logical_size.width;
    let mut lh = logical_size.height;

    if lw < constraints.min_logical_size.width {
        lw = constraints.min_logical_size.width;
        adjusted = true;
    }
    if lh < constraints.min_logical_size.height {
        lh = constraints.min_logical_size.height;
        adjusted = true;
    }
    if adjusted {
        reasons.push(RestoreReason::ExpandedToMinSize);
    }

    if let Some(max_sz) = constraints.max_logical_size {
        if lw > max_sz.width {
            lw = max_sz.width;
            adjusted = true;
        }
        if lh > max_sz.height {
            lh = max_sz.height;
            adjusted = true;
        }
    }

    let mut pw = target_scale.logical_to_physical_len(lw, mode)?;
    let mut ph = target_scale.logical_to_physical_len(lh, mode)?;

    if pw > target_work_area.width {
        pw = target_work_area.width;
        adjusted = true;
    }
    if ph > target_work_area.height {
        ph = target_work_area.height;
        adjusted = true;
    }
    if pw > target_work_area.width || ph > target_work_area.height || adjusted {
        if (pw == target_work_area.width
            && target_scale.logical_to_physical_len(lw, mode)? > target_work_area.width)
            || (ph == target_work_area.height
                && target_scale.logical_to_physical_len(lh, mode)? > target_work_area.height)
        {
            reasons.push(RestoreReason::ShrunkToFitMonitor);
        }
    }

    Ok((
        PhysicalSize {
            width: pw.max(1),
            height: ph.max(1),
        },
        adjusted,
    ))
}

fn clamp_origin_into_work_area(
    origin: PhysicalPoint,
    size: PhysicalSize,
    work_area: PhysicalRect,
) -> (PhysicalPoint, bool) {
    let max_x = work_area.right() - i64::from(size.width);
    let max_y = work_area.bottom() - i64::from(size.height);
    let min_x = i64::from(work_area.x);
    let min_y = i64::from(work_area.y);

    let target_x = i64::from(origin.x).clamp(min_x, max_x.max(min_x));
    let target_y = i64::from(origin.y).clamp(min_y, max_y.max(min_y));

    let clamped = target_x != i64::from(origin.x) || target_y != i64::from(origin.y);
    (
        PhysicalPoint {
            x: target_x as i32,
            y: target_y as i32,
        },
        clamped,
    )
}

pub fn restore_window_layout(
    saved: &SavedWindowLayout,
    topology: &MonitorTopology,
    constraints: &WindowConstraints,
    options: &RestoreOptions,
) -> Result<RestoreDecision, LayoutError> {
    saved.validate()?;
    constraints.validate(&saved.window_id)?;

    let mut reasons = Vec::new();
    let mut adjusted = false;

    let (target_monitor, disconnected) = match topology.get(&saved.monitor_id) {
        Some(m) => (m, false),
        None => {
            adjusted = true;
            if options.prefer_best_overlap_on_disconnect {
                let best = topology.find_best_monitor_for_rect(saved.physical_rect)?;
                if best.id == topology.primary_id() {
                    reasons.push(RestoreReason::MonitorDisconnectedFallbackPrimary);
                } else {
                    reasons.push(RestoreReason::MonitorDisconnectedFallbackBestMatch);
                }
                (best, true)
            } else {
                let primary = topology.primary()?;
                reasons.push(RestoreReason::MonitorDisconnectedFallbackPrimary);
                (primary, true)
            }
        }
    };

    let target_scale = target_monitor.scale;
    let dpi_changed = !saved
        .saved_scale
        .approx_eq(target_scale, options.dpi_change_epsilon);
    if dpi_changed {
        adjusted = true;
        reasons.push(RestoreReason::RescaledForDpiChange);
    }

    let mut restored_state = saved.state;
    if restored_state == WindowState::Minimized && options.restore_minimized_as_normal {
        restored_state = WindowState::Normal;
        adjusted = true;
        reasons.push(RestoreReason::MinimizedRestoredAsNormal);
    }

    let restored_physical_rect = match restored_state {
        WindowState::Maximized => {
            adjusted = true;
            reasons.push(RestoreReason::StateNormalizedMaximized);
            target_monitor.work_area
        }
        WindowState::Fullscreen => {
            adjusted = true;
            reasons.push(RestoreReason::StateNormalizedFullscreen);
            target_monitor.physical_bounds
        }
        WindowState::Normal | WindowState::Minimized => {
            let logical_size = LogicalSize {
                width: saved.logical_rect.width,
                height: saved.logical_rect.height,
            };
            let (phys_size, size_adjusted) = clamp_size_to_constraints_and_bounds(
                logical_size,
                target_scale,
                target_monitor.work_area,
                constraints,
                options.rounding_mode,
                &mut reasons,
            )?;
            if size_adjusted {
                adjusted = true;
            }

            let candidate_origin = if disconnected {
                PhysicalPoint {
                    x: target_monitor.work_area.x
                        + ((target_monitor
                            .work_area
                            .width
                            .saturating_sub(phys_size.width))
                            / 2) as i32,
                    y: target_monitor.work_area.y
                        + ((target_monitor
                            .work_area
                            .height
                            .saturating_sub(phys_size.height))
                            / 2) as i32,
                }
            } else if dpi_changed {
                let rel_x = target_scale
                    .logical_to_physical_scalar(saved.logical_rect.x, options.rounding_mode)?;
                let rel_y = target_scale
                    .logical_to_physical_scalar(saved.logical_rect.y, options.rounding_mode)?;
                PhysicalPoint {
                    x: target_monitor.work_area.x.saturating_add(rel_x),
                    y: target_monitor.work_area.y.saturating_add(rel_y),
                }
            } else {
                PhysicalPoint {
                    x: saved.physical_rect.x,
                    y: saved.physical_rect.y,
                }
            };

            let candidate_rect = PhysicalRect::new(
                candidate_origin.x,
                candidate_origin.y,
                phys_size.width,
                phys_size.height,
            );
            let titlebar = candidate_rect.titlebar_strip(constraints.min_titlebar_visible_px);
            let visible_ratio = candidate_rect.visibility_ratio_in(target_monitor.work_area);
            let titlebar_visible = target_monitor.work_area.intersection(titlebar).is_some();

            let final_origin = if disconnected
                || visible_ratio < constraints.min_visible_ratio
                || !titlebar_visible
            {
                let (clamped, did_clamp) = clamp_origin_into_work_area(
                    candidate_origin,
                    phys_size,
                    target_monitor.work_area,
                );
                if did_clamp {
                    adjusted = true;
                    reasons.push(RestoreReason::ClampedToWorkArea);
                }
                clamped
            } else {
                candidate_origin
            };

            PhysicalRect::new(
                final_origin.x,
                final_origin.y,
                phys_size.width,
                phys_size.height,
            )
        }
    };

    let mut restored_logical_rect =
        if restored_state == WindowState::Normal && !disconnected && !dpi_changed && !adjusted {
            saved.logical_rect
        } else {
            target_scale.physical_rect_to_logical(PhysicalRect::new(
                restored_physical_rect
                    .x
                    .saturating_sub(target_monitor.work_area.x),
                restored_physical_rect
                    .y
                    .saturating_sub(target_monitor.work_area.y),
                restored_physical_rect.width,
                restored_physical_rect.height,
            ))
        };

    if options.snap_to_pixel_grid {
        restored_logical_rect.x = target_scale.snap_logical_to_pixel_grid(restored_logical_rect.x);
        restored_logical_rect.y = target_scale.snap_logical_to_pixel_grid(restored_logical_rect.y);
        restored_logical_rect.width =
            target_scale.snap_logical_to_pixel_grid(restored_logical_rect.width);
        restored_logical_rect.height =
            target_scale.snap_logical_to_pixel_grid(restored_logical_rect.height);
    }

    if reasons.is_empty() {
        reasons.push(RestoreReason::ExactMatch);
    }

    Ok(RestoreDecision {
        window_id: saved.window_id.clone(),
        target_monitor_id: target_monitor.id.clone(),
        target_scale,
        restored_physical_rect,
        restored_logical_rect,
        restored_state,
        adjusted,
        reasons,
    })
}

pub fn restore_all_windows(
    snapshot: &LayoutSnapshot,
    topology: &MonitorTopology,
    constraints_map: &BTreeMap<String, WindowConstraints>,
    options: &RestoreOptions,
) -> Result<RestoreReport, LayoutError> {
    let mut decisions = BTreeMap::new();
    let mut occupied_origins: BTreeSet<(String, i32, i32)> = BTreeSet::new();
    let mut adjusted_windows = 0_usize;
    let mut disconnected_fallbacks = 0_usize;
    let mut dpi_rescaled_windows = 0_usize;

    for (window_id, saved) in &snapshot.windows {
        let default_constraints = WindowConstraints::default_for_role(saved.role);
        let constraints = constraints_map
            .get(window_id)
            .unwrap_or(&default_constraints);
        let mut decision = restore_window_layout(saved, topology, constraints, options)?;

        if decision.restored_state == WindowState::Normal && options.cascade_offset_px > 0 {
            let mut key = (
                decision.target_monitor_id.clone(),
                decision.restored_physical_rect.x,
                decision.restored_physical_rect.y,
            );
            if occupied_origins.contains(&key) {
                if let Some(monitor) = topology.get(&decision.target_monitor_id) {
                    let step = options.cascade_offset_px as i32;
                    let size = PhysicalSize {
                        width: decision.restored_physical_rect.width,
                        height: decision.restored_physical_rect.height,
                    };
                    let mut attempts = 0_u32;
                    while occupied_origins.contains(&key) && attempts < 16 {
                        attempts += 1;
                        let shifted = PhysicalPoint {
                            x: key.1.saturating_add(step),
                            y: key.2.saturating_add(step),
                        };
                        let (clamped, _) =
                            clamp_origin_into_work_area(shifted, size, monitor.work_area);
                        if clamped.x == key.1 && clamped.y == key.2 {
                            break;
                        }
                        key.1 = clamped.x;
                        key.2 = clamped.y;
                    }
                    decision.restored_physical_rect.x = key.1;
                    decision.restored_physical_rect.y = key.2;
                    decision.restored_logical_rect = decision
                        .target_scale
                        .physical_rect_to_logical(PhysicalRect::new(
                            key.1.saturating_sub(monitor.work_area.x),
                            key.2.saturating_sub(monitor.work_area.y),
                            size.width,
                            size.height,
                        ));
                    decision.adjusted = true;
                    decision.reasons.push(RestoreReason::CascadedToAvoidOverlap);
                }
            }
            occupied_origins.insert(key);
        }

        if decision.adjusted {
            adjusted_windows += 1;
        }
        if decision.reasons.iter().any(|r| {
            matches!(
                r,
                RestoreReason::MonitorDisconnectedFallbackPrimary
                    | RestoreReason::MonitorDisconnectedFallbackBestMatch
            )
        }) {
            disconnected_fallbacks += 1;
        }
        if decision
            .reasons
            .contains(&RestoreReason::RescaledForDpiChange)
        {
            dpi_rescaled_windows += 1;
        }
        decisions.insert(window_id.clone(), decision);
    }

    Ok(RestoreReport {
        topology_fingerprint: topology.topology_fingerprint(),
        total_windows: decisions.len(),
        adjusted_windows,
        disconnected_fallbacks,
        dpi_rescaled_windows,
        decisions,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutSnapshot {
    pub schema_version: u32,
    pub profile_name: String,
    pub saved_at_epoch_ms: u64,
    pub topology_fingerprint: u64,
    pub monitors: BTreeMap<String, MonitorInfo>,
    pub windows: BTreeMap<String, SavedWindowLayout>,
}

impl LayoutSnapshot {
    pub fn current_schema_version() -> u32 {
        1
    }

    pub fn max_monitors() -> usize {
        64
    }

    pub fn max_windows() -> usize {
        512
    }

    pub fn new(
        profile_name: impl Into<String>,
        saved_at_epoch_ms: u64,
        topology: &MonitorTopology,
        windows: Vec<SavedWindowLayout>,
    ) -> Result<Self, LayoutError> {
        let name = profile_name.into();
        if !validate_non_empty_id(&name) {
            return Err(LayoutError::InvalidFieldValue {
                field: "profile_name".to_string(),
                detail: format!("配置名称非法: {name}"),
            });
        }
        if topology.len() > Self::max_monitors() {
            return Err(LayoutError::SnapshotTooLarge {
                count: topology.len(),
                limit: Self::max_monitors(),
            });
        }
        if windows.len() > Self::max_windows() {
            return Err(LayoutError::SnapshotTooLarge {
                count: windows.len(),
                limit: Self::max_windows(),
            });
        }
        let mut window_map = BTreeMap::new();
        for w in windows {
            w.validate()?;
            if window_map.contains_key(&w.window_id) {
                return Err(LayoutError::DuplicateWindowId(w.window_id));
            }
            window_map.insert(w.window_id.clone(), w);
        }
        Ok(Self {
            schema_version: Self::current_schema_version(),
            profile_name: name,
            saved_at_epoch_ms,
            topology_fingerprint: topology.topology_fingerprint(),
            monitors: topology.monitors().clone(),
            windows: window_map,
        })
    }

    pub fn validate(&self) -> Result<(), LayoutError> {
        if self.schema_version != Self::current_schema_version() {
            return Err(LayoutError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: Self::current_schema_version(),
            });
        }
        if !validate_non_empty_id(&self.profile_name) {
            return Err(LayoutError::InvalidFieldValue {
                field: "profile_name".to_string(),
                detail: format!("配置名称非法: {}", self.profile_name),
            });
        }
        if self.monitors.len() > Self::max_monitors() {
            return Err(LayoutError::SnapshotTooLarge {
                count: self.monitors.len(),
                limit: Self::max_monitors(),
            });
        }
        if self.windows.len() > Self::max_windows() {
            return Err(LayoutError::SnapshotTooLarge {
                count: self.windows.len(),
                limit: Self::max_windows(),
            });
        }
        for (id, info) in &self.monitors {
            if id != &info.id {
                return Err(LayoutError::InvalidMonitorId(id.clone()));
            }
            info.validate()?;
        }
        for (id, win) in &self.windows {
            if id != &win.window_id {
                return Err(LayoutError::InvalidWindowId(id.clone()));
            }
            win.validate()?;
        }
        Ok(())
    }

    pub fn content_checksum(&self) -> String {
        let mut h = fnv1a_init();
        h = fnv1a_update_u32(h, self.schema_version);
        h = fnv1a_update_str(h, &self.profile_name);
        h = fnv1a_update_u64(h, self.saved_at_epoch_ms);
        h = fnv1a_update_u64(h, self.topology_fingerprint);
        h = fnv1a_update_u64(h, self.monitors.len() as u64);
        for info in self.monitors.values() {
            h = fnv1a_update_u64(h, info.fingerprint());
        }
        h = fnv1a_update_u64(h, self.windows.len() as u64);
        for win in self.windows.values() {
            h = fnv1a_update_u64(h, win.fingerprint());
        }
        hex_u64(h)
    }
}

pub fn serialize_snapshot(snapshot: &LayoutSnapshot) -> Result<String, LayoutError> {
    snapshot.validate()?;
    let mut lines = Vec::new();
    lines.push("UNBOUND_DAW_LAYOUT_V1".to_string());
    lines.push(format!("schema_version={}", snapshot.schema_version));
    lines.push(format!(
        "profile_name={}",
        escape_field(&snapshot.profile_name)
    ));
    lines.push(format!("saved_at_epoch_ms={}", snapshot.saved_at_epoch_ms));
    lines.push(format!(
        "topology_fingerprint={}",
        hex_u64(snapshot.topology_fingerprint)
    ));
    for m in snapshot.monitors.values() {
        let line = format!(
            "monitor|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            escape_field(&m.id),
            escape_field(&m.name),
            m.physical_bounds.x,
            m.physical_bounds.y,
            m.physical_bounds.width,
            m.physical_bounds.height,
            m.work_area.x,
            m.work_area.y,
            m.work_area.width,
            m.work_area.height,
            m.scale.as_f64(),
            m.is_primary,
            m.refresh_hz,
            m.orientation.as_str(),
        );
        lines.push(line);
    }
    for w in snapshot.windows.values() {
        let anchor_tag = w.dock_anchor.map_or("none", DockAnchor::as_str);
        let line = format!(
            "window|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            escape_field(&w.window_id),
            w.role.as_str(),
            escape_field(&w.monitor_id),
            hex_u64(w.monitor_fingerprint),
            w.logical_rect.x,
            w.logical_rect.y,
            w.logical_rect.width,
            w.logical_rect.height,
            w.physical_rect.x,
            w.physical_rect.y,
            w.physical_rect.width,
            w.physical_rect.height,
            w.saved_scale.as_f64(),
            w.state.as_str(),
            w.z_order,
            anchor_tag,
            w.last_modified_epoch_ms,
        );
        lines.push(line);
    }
    lines.push(format!("checksum={}", snapshot.content_checksum()));
    Ok(lines.join("\n"))
}

pub fn deserialize_snapshot(payload: &str) -> Result<LayoutSnapshot, LayoutError> {
    let mut lines = payload.lines().filter(|l| !l.trim().is_empty());
    let magic = lines
        .next()
        .ok_or_else(|| LayoutError::InvalidPayloadFormat("快照内容为空".to_string()))?;
    if magic != "UNBOUND_DAW_LAYOUT_V1" {
        return Err(LayoutError::InvalidPayloadFormat(format!(
            "快照头部标识不匹配: {magic}"
        )));
    }

    let mut schema_version: Option<u32> = None;
    let mut profile_name: Option<String> = None;
    let mut saved_at_epoch_ms: Option<u64> = None;
    let mut topology_fingerprint: Option<u64> = None;
    let mut checksum: Option<String> = None;
    let mut monitors = BTreeMap::new();
    let mut windows = BTreeMap::new();

    for line in lines {
        if line.starts_with("monitor|") {
            let parts = split_escaped_pipes(line)?;
            if parts.len() != 15 {
                return Err(LayoutError::InvalidPayloadFormat(format!(
                    "显示器记录字段数非法: 实际 {}，预期 15",
                    parts.len()
                )));
            }
            let id = unescape_field(&parts[1])?;
            let name = unescape_field(&parts[2])?;
            let pb = PhysicalRect::new(
                parse_i32_field(&parts[3], "physical_bounds.x")?,
                parse_i32_field(&parts[4], "physical_bounds.y")?,
                parse_u32_field(&parts[5], "physical_bounds.width")?,
                parse_u32_field(&parts[6], "physical_bounds.height")?,
            );
            let wa = PhysicalRect::new(
                parse_i32_field(&parts[7], "work_area.x")?,
                parse_i32_field(&parts[8], "work_area.y")?,
                parse_u32_field(&parts[9], "work_area.width")?,
                parse_u32_field(&parts[10], "work_area.height")?,
            );
            let scale = DpiScale::from_raw(parse_f64_field(&parts[11], "scale")?, &id)?;
            let is_primary = parse_bool_field(&parts[12], "is_primary")?;
            let refresh_hz = parse_u32_field(&parts[13], "refresh_hz")?;
            let orientation = MonitorOrientation::from_tag(&parts[14])?;
            let info = MonitorInfo {
                id: id.clone(),
                name,
                physical_bounds: pb,
                work_area: wa,
                scale,
                is_primary,
                refresh_hz,
                orientation,
            };
            info.validate()?;
            if monitors.contains_key(&id) {
                return Err(LayoutError::DuplicateMonitorId(id));
            }
            monitors.insert(id, info);
        } else if line.starts_with("window|") {
            let parts = split_escaped_pipes(line)?;
            if parts.len() != 18 {
                return Err(LayoutError::InvalidPayloadFormat(format!(
                    "窗口记录字段数非法: 实际 {}，预期 18",
                    parts.len()
                )));
            }
            let window_id = unescape_field(&parts[1])?;
            let role = WindowRole::from_tag(&parts[2])?;
            let monitor_id = unescape_field(&parts[3])?;
            let monitor_fingerprint =
                u64::from_str_radix(&parts[4], 16).map_err(|_| LayoutError::InvalidFieldValue {
                    field: "monitor_fingerprint".to_string(),
                    detail: format!("无法解析为十六进制指纹: {}", parts[4]),
                })?;
            let logical_rect = LogicalRect::new(
                parse_f64_field(&parts[5], "logical_rect.x")?,
                parse_f64_field(&parts[6], "logical_rect.y")?,
                parse_f64_field(&parts[7], "logical_rect.width")?,
                parse_f64_field(&parts[8], "logical_rect.height")?,
            );
            let physical_rect = PhysicalRect::new(
                parse_i32_field(&parts[9], "physical_rect.x")?,
                parse_i32_field(&parts[10], "physical_rect.y")?,
                parse_u32_field(&parts[11], "physical_rect.width")?,
                parse_u32_field(&parts[12], "physical_rect.height")?,
            );
            let saved_scale =
                DpiScale::from_raw(parse_f64_field(&parts[13], "saved_scale")?, &monitor_id)?;
            let state = WindowState::from_tag(&parts[14])?;
            let z_order = parse_u32_field(&parts[15], "z_order")?;
            let dock_anchor = if parts[16] == "none" {
                None
            } else {
                Some(DockAnchor::from_tag(&parts[16])?)
            };
            let last_modified_epoch_ms = parse_u64_field(&parts[17], "last_modified_epoch_ms")?;
            let win = SavedWindowLayout {
                window_id: window_id.clone(),
                role,
                monitor_id,
                monitor_fingerprint,
                logical_rect,
                physical_rect,
                saved_scale,
                state,
                z_order,
                dock_anchor,
                last_modified_epoch_ms,
            };
            win.validate()?;
            if windows.contains_key(&window_id) {
                return Err(LayoutError::DuplicateWindowId(window_id));
            }
            windows.insert(window_id, win);
        } else if let Some((key, value)) = line.split_once('=') {
            match key {
                "schema_version" => {
                    schema_version = Some(parse_u32_field(value, "schema_version")?);
                }
                "profile_name" => {
                    profile_name = Some(unescape_field(value)?);
                }
                "saved_at_epoch_ms" => {
                    saved_at_epoch_ms = Some(parse_u64_field(value, "saved_at_epoch_ms")?);
                }
                "topology_fingerprint" => {
                    let parsed = u64::from_str_radix(value, 16).map_err(|_| {
                        LayoutError::InvalidFieldValue {
                            field: "topology_fingerprint".to_string(),
                            detail: format!("无法解析为十六进制指纹: {value}"),
                        }
                    })?;
                    topology_fingerprint = Some(parsed);
                }
                "checksum" => {
                    checksum = Some(value.to_string());
                }
                _ => {
                    return Err(LayoutError::InvalidPayloadFormat(format!(
                        "发现未知元数据字段: {key}"
                    )));
                }
            }
        } else {
            return Err(LayoutError::InvalidPayloadFormat(format!(
                "无法识别的记录行: {line}"
            )));
        }
    }

    let snapshot = LayoutSnapshot {
        schema_version: schema_version
            .ok_or_else(|| LayoutError::MissingRequiredField("schema_version".to_string()))?,
        profile_name: profile_name
            .ok_or_else(|| LayoutError::MissingRequiredField("profile_name".to_string()))?,
        saved_at_epoch_ms: saved_at_epoch_ms
            .ok_or_else(|| LayoutError::MissingRequiredField("saved_at_epoch_ms".to_string()))?,
        topology_fingerprint: topology_fingerprint
            .ok_or_else(|| LayoutError::MissingRequiredField("topology_fingerprint".to_string()))?,
        monitors,
        windows,
    };
    snapshot.validate()?;

    let expected_checksum =
        checksum.ok_or_else(|| LayoutError::MissingRequiredField("checksum".to_string()))?;
    let actual_checksum = snapshot.content_checksum();
    if expected_checksum != actual_checksum {
        return Err(LayoutError::ChecksumMismatch {
            expected: expected_checksum,
            actual: actual_checksum,
        });
    }

    Ok(snapshot)
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotDiff {
    pub added_windows: BTreeSet<String>,
    pub removed_windows: BTreeSet<String>,
    pub moved_or_resized_windows: BTreeSet<String>,
    pub rescaled_windows: BTreeSet<String>,
    pub state_changed_windows: BTreeSet<String>,
    pub topology_changed: bool,
}

impl SnapshotDiff {
    pub fn is_empty(&self) -> bool {
        !self.topology_changed
            && self.added_windows.is_empty()
            && self.removed_windows.is_empty()
            && self.moved_or_resized_windows.is_empty()
            && self.rescaled_windows.is_empty()
            && self.state_changed_windows.is_empty()
    }
}

pub fn diff_snapshots(previous: &LayoutSnapshot, current: &LayoutSnapshot) -> SnapshotDiff {
    let mut added_windows = BTreeSet::new();
    let mut removed_windows = BTreeSet::new();
    let mut moved_or_resized_windows = BTreeSet::new();
    let mut rescaled_windows = BTreeSet::new();
    let mut state_changed_windows = BTreeSet::new();

    for id in current.windows.keys() {
        if !previous.windows.contains_key(id) {
            added_windows.insert(id.clone());
        }
    }
    for (id, prev_win) in &previous.windows {
        match current.windows.get(id) {
            None => {
                removed_windows.insert(id.clone());
            }
            Some(curr_win) => {
                if prev_win.physical_rect != curr_win.physical_rect
                    || prev_win.monitor_id != curr_win.monitor_id
                {
                    moved_or_resized_windows.insert(id.clone());
                }
                if !prev_win.saved_scale.approx_eq(curr_win.saved_scale, 1e-4) {
                    rescaled_windows.insert(id.clone());
                }
                if prev_win.state != curr_win.state {
                    state_changed_windows.insert(id.clone());
                }
            }
        }
    }

    SnapshotDiff {
        added_windows,
        removed_windows,
        moved_or_resized_windows,
        rescaled_windows,
        state_changed_windows,
        topology_changed: previous.topology_fingerprint != current.topology_fingerprint,
    }
}

#[cfg(test)]
mod tests;
