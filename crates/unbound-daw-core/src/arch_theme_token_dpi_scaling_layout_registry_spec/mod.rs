use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV1A_OFFSET_BASIS_64: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME_64: u64 = 0x100000001b3;
const MIN_SCALE_MILLI: u32 = 500;
const MAX_SCALE_MILLI: u32 = 4000;
const MAX_ALIAS_DEPTH: usize = 16;
const MAX_INHERITANCE_DEPTH: usize = 16;
const MIN_FONT_SCALE_MILLI: u32 = 750;
const MAX_FONT_SCALE_MILLI: u32 = 2500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    EmptyIdentifier {
        field: String,
    },
    InvalidHexColor {
        raw: String,
    },
    DuplicateThemeLayer {
        theme_id: String,
    },
    ThemeNotFound {
        theme_id: String,
    },
    ThemeInheritanceCycle {
        chain: Vec<String>,
    },
    ThemeInheritanceDepthExceeded {
        theme_id: String,
        limit: usize,
    },
    TokenNotFound {
        theme_id: String,
        token_id: String,
    },
    TokenAliasCycle {
        chain: Vec<String>,
    },
    TokenAliasDepthExceeded {
        token_id: String,
        limit: usize,
    },
    TokenCategoryMismatch {
        token_id: String,
        required: TokenCategory,
        actual: TokenCategory,
    },
    ContrastTargetNotColor {
        token_id: String,
        against_id: String,
    },
    InvalidScaleMilli {
        monitor_id: String,
        scale_milli: u32,
    },
    InvalidMonitorBounds {
        monitor_id: String,
    },
    InvalidMonitorPhysicalSize {
        monitor_id: String,
    },
    DuplicateMonitor {
        monitor_id: String,
    },
    MonitorNotFound {
        monitor_id: String,
    },
    DuplicateDensityProfile {
        profile_id: String,
    },
    DensityProfileNotFound {
        profile_id: String,
    },
    InvalidDensityMetric {
        profile_id: String,
        metric: String,
    },
    WindowNotBound {
        window_id: String,
    },
    InvalidWindowBounds {
        window_id: String,
    },
    InvalidOpacityMilli {
        token_id: String,
        opacity_milli: u16,
    },
    InvalidFontWeight {
        token_id: String,
        weight: u16,
    },
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "标识符字段不能为空：{}", field)
            }
            Self::InvalidHexColor { raw } => {
                write!(f, "十六进制颜色格式无效：{}", raw)
            }
            Self::DuplicateThemeLayer { theme_id } => {
                write!(f, "主题图层已存在，禁止重复注册：{}", theme_id)
            }
            Self::ThemeNotFound { theme_id } => {
                write!(f, "未找到指定主题图层：{}", theme_id)
            }
            Self::ThemeInheritanceCycle { chain } => {
                write!(f, "检测到主题继承循环引用：{}", chain.join(" -> "))
            }
            Self::ThemeInheritanceDepthExceeded { theme_id, limit } => {
                write!(f, "主题继承深度超出上限（{} 层）：{}", limit, theme_id)
            }
            Self::TokenNotFound { theme_id, token_id } => {
                write!(f, "主题 {} 中未找到令牌：{}", theme_id, token_id)
            }
            Self::TokenAliasCycle { chain } => {
                write!(f, "检测到令牌别名循环引用：{}", chain.join(" -> "))
            }
            Self::TokenAliasDepthExceeded { token_id, limit } => {
                write!(f, "令牌别名解析深度超出上限（{} 层）：{}", limit, token_id)
            }
            Self::TokenCategoryMismatch {
                token_id,
                required,
                actual,
            } => {
                write!(
                    f,
                    "令牌 {} 类别不匹配：要求 {}，实际为 {}",
                    token_id,
                    required.label_zh(),
                    actual.label_zh()
                )
            }
            Self::ContrastTargetNotColor {
                token_id,
                against_id,
            } => {
                write!(
                    f,
                    "对比度审计要求颜色令牌：{} 与 {} 必须均为颜色值",
                    token_id, against_id
                )
            }
            Self::InvalidScaleMilli {
                monitor_id,
                scale_milli,
            } => {
                write!(
                    f,
                    "显示器 {} 的缩放千分比无效（{}），有效范围为 {}..={}",
                    monitor_id, scale_milli, MIN_SCALE_MILLI, MAX_SCALE_MILLI
                )
            }
            Self::InvalidMonitorBounds { monitor_id } => {
                write!(f, "显示器 {} 的物理像素边界宽高必须大于零", monitor_id)
            }
            Self::InvalidMonitorPhysicalSize { monitor_id } => {
                write!(f, "显示器 {} 的物理毫米尺寸必须大于零", monitor_id)
            }
            Self::DuplicateMonitor { monitor_id } => {
                write!(f, "显示器已存在，禁止重复注册：{}", monitor_id)
            }
            Self::MonitorNotFound { monitor_id } => {
                write!(f, "未找到指定显示器：{}", monitor_id)
            }
            Self::DuplicateDensityProfile { profile_id } => {
                write!(f, "布局密度配置已存在，禁止重复注册：{}", profile_id)
            }
            Self::DensityProfileNotFound { profile_id } => {
                write!(f, "未找到指定布局密度配置：{}", profile_id)
            }
            Self::InvalidDensityMetric { profile_id, metric } => {
                write!(f, "布局密度配置 {} 的参数无效：{}", profile_id, metric)
            }
            Self::WindowNotBound { window_id } => {
                write!(f, "窗口尚未绑定到显示器拓扑：{}", window_id)
            }
            Self::InvalidWindowBounds { window_id } => {
                write!(f, "窗口 {} 的逻辑边界宽高必须大于零", window_id)
            }
            Self::InvalidOpacityMilli {
                token_id,
                opacity_milli,
            } => {
                write!(
                    f,
                    "令牌 {} 的透明度千分比超出范围（{}），必须在 0..=1000 内",
                    token_id, opacity_milli
                )
            }
            Self::InvalidFontWeight { token_id, weight } => {
                write!(
                    f,
                    "令牌 {} 的字重数值无效（{}），必须在 100..=900 内",
                    token_id, weight
                )
            }
        }
    }
}

impl Error for RegistryError {}

fn validate_non_empty(field: &str, value: &str) -> Result<(), RegistryError> {
    if value.trim().is_empty() {
        return Err(RegistryError::EmptyIdentifier {
            field: field.to_string(),
        });
    }
    Ok(())
}

fn fnv1a_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME_64);
    }
    hash
}

fn fnv1a_update_str(hash: u64, text: &str) -> u64 {
    let h = fnv1a_update_bytes(hash, &(text.len() as u64).to_le_bytes());
    fnv1a_update_bytes(h, text.as_bytes())
}

fn fnv1a_update_u32(hash: u64, value: u32) -> u64 {
    fnv1a_update_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_update_i32(hash: u64, value: i32) -> u64 {
    fnv1a_update_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_update_u16(hash: u64, value: u16) -> u64 {
    fnv1a_update_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_update_u8(hash: u64, value: u8) -> u64 {
    fnv1a_update_bytes(hash, &[value])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rgba8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba8 {
    pub fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_hex(raw: &str) -> Result<Self, RegistryError> {
        let trimmed = raw.trim();
        let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
        let bytes = hex.as_bytes();
        let parse_pair = |hi: u8, lo: u8| -> Option<u8> {
            let h = hex_nibble(hi)?;
            let l = hex_nibble(lo)?;
            Some((h << 4) | l)
        };
        match bytes.len() {
            6 => {
                let r = parse_pair(bytes[0], bytes[1]);
                let g = parse_pair(bytes[2], bytes[3]);
                let b = parse_pair(bytes[4], bytes[5]);
                match (r, g, b) {
                    (Some(r), Some(g), Some(b)) => Ok(Self::from_rgb(r, g, b)),
                    _ => Err(RegistryError::InvalidHexColor {
                        raw: raw.to_string(),
                    }),
                }
            }
            8 => {
                let r = parse_pair(bytes[0], bytes[1]);
                let g = parse_pair(bytes[2], bytes[3]);
                let b = parse_pair(bytes[4], bytes[5]);
                let a = parse_pair(bytes[6], bytes[7]);
                match (r, g, b, a) {
                    (Some(r), Some(g), Some(b), Some(a)) => Ok(Self::from_rgba(r, g, b, a)),
                    _ => Err(RegistryError::InvalidHexColor {
                        raw: raw.to_string(),
                    }),
                }
            }
            _ => Err(RegistryError::InvalidHexColor {
                raw: raw.to_string(),
            }),
        }
    }

    pub fn to_hex(self) -> String {
        if self.a == 255 {
            format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
        } else {
            format!("#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, self.a)
        }
    }

    pub fn blend_over(self, background: Self) -> Self {
        let sa = f64::from(self.a) / 255.0;
        let da = f64::from(background.a) / 255.0;
        let out_a = sa + da * (1.0 - sa);
        if out_a <= 0.0 {
            return Self::from_rgba(0, 0, 0, 0);
        }
        let blend_ch = |sc: u8, dc: u8| -> u8 {
            let num = f64::from(sc) * sa + f64::from(dc) * da * (1.0 - sa);
            (num / out_a).round().clamp(0.0, 255.0) as u8
        };
        Self {
            r: blend_ch(self.r, background.r),
            g: blend_ch(self.g, background.g),
            b: blend_ch(self.b, background.b),
            a: (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
        }
    }

    pub fn relative_luminance(self) -> f64 {
        let r = srgb_channel_to_linear(self.r);
        let g = srgb_channel_to_linear(self.g);
        let b = srgb_channel_to_linear(self.b);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    pub fn contrast_ratio_against(self, background: Self) -> f64 {
        let fg = if self.a < 255 {
            self.blend_over(background)
        } else {
            self
        };
        let l1 = fg.relative_luminance();
        let l2 = background.relative_luminance();
        let (lighter, darker) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (lighter + 0.05) / (darker + 0.05)
    }

    fn update_hash(self, hash: u64) -> u64 {
        fnv1a_update_bytes(hash, &[self.r, self.g, self.b, self.a])
    }
}

fn hex_nibble(ch: u8) -> Option<u8> {
    match ch {
        b'0'..=b'9' => Some(ch - b'0'),
        b'a'..=b'f' => Some(ch - b'a' + 10),
        b'A'..=b'F' => Some(ch - b'A' + 10),
        _ => None,
    }
}

fn srgb_channel_to_linear(channel: u8) -> f64 {
    let c = f64::from(channel) / 255.0;
    if c <= 0.03928 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContrastTier {
    AaLargeText,
    AaNormalText,
    AaaNormalText,
    UiComponent,
}

impl ContrastTier {
    pub fn min_ratio(self) -> f64 {
        match self {
            Self::AaLargeText => 3.0,
            Self::AaNormalText => 4.5,
            Self::AaaNormalText => 7.0,
            Self::UiComponent => 3.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AaLargeText => "WCAG AA 大号文本（>= 3.0）",
            Self::AaNormalText => "WCAG AA 常规文本（>= 4.5）",
            Self::AaaNormalText => "WCAG AAA 增强文本（>= 7.0）",
            Self::UiComponent => "WCAG AA 界面控件（>= 3.0）",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::AaLargeText => 1,
            Self::AaNormalText => 2,
            Self::AaaNormalText => 3,
            Self::UiComponent => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ThemePolarity {
    Dark,
    Light,
    HighContrastDark,
    HighContrastLight,
}

impl ThemePolarity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Dark => "深色工作室主题",
            Self::Light => "浅色日间主题",
            Self::HighContrastDark => "高对比度深色主题",
            Self::HighContrastLight => "高对比度浅色主题",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::Dark => 1,
            Self::Light => 2,
            Self::HighContrastDark => 3,
            Self::HighContrastLight => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TokenCategory {
    Color,
    Typography,
    Spacing,
    Radius,
    Elevation,
    Stroke,
    Motion,
}

impl TokenCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Color => "颜色令牌",
            Self::Typography => "排版令牌",
            Self::Spacing => "间距令牌",
            Self::Radius => "圆角令牌",
            Self::Elevation => "层级阴影令牌",
            Self::Stroke => "描边线宽令牌",
            Self::Motion => "动效时长令牌",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::Color => 1,
            Self::Typography => 2,
            Self::Spacing => 3,
            Self::Radius => 4,
            Self::Elevation => 5,
            Self::Stroke => 6,
            Self::Motion => 7,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenValue {
    Color(Rgba8),
    DimensionMilliPx(i32),
    FontSizeMilliPt(u32),
    FontWeight(u16),
    LineHeightMilli(u32),
    DurationMs(u32),
    OpacityMilli(u16),
    Alias(String),
}

impl TokenValue {
    pub fn matches_category(&self, category: TokenCategory) -> bool {
        match self {
            Self::Alias(_) => true,
            Self::Color(_) => matches!(category, TokenCategory::Color),
            Self::DimensionMilliPx(_) => matches!(
                category,
                TokenCategory::Spacing
                    | TokenCategory::Radius
                    | TokenCategory::Elevation
                    | TokenCategory::Stroke
            ),
            Self::FontSizeMilliPt(_) | Self::FontWeight(_) | Self::LineHeightMilli(_) => {
                matches!(category, TokenCategory::Typography)
            }
            Self::DurationMs(_) => matches!(category, TokenCategory::Motion),
            Self::OpacityMilli(_) => {
                matches!(category, TokenCategory::Color | TokenCategory::Elevation)
            }
        }
    }

    pub fn inferred_category(&self) -> Option<TokenCategory> {
        match self {
            Self::Color(_) | Self::OpacityMilli(_) => Some(TokenCategory::Color),
            Self::DimensionMilliPx(_) => Some(TokenCategory::Spacing),
            Self::FontSizeMilliPt(_) | Self::FontWeight(_) | Self::LineHeightMilli(_) => {
                Some(TokenCategory::Typography)
            }
            Self::DurationMs(_) => Some(TokenCategory::Motion),
            Self::Alias(_) => None,
        }
    }

    fn update_hash(&self, hash: u64) -> u64 {
        match self {
            Self::Color(c) => c.update_hash(fnv1a_update_u8(hash, 1)),
            Self::DimensionMilliPx(v) => fnv1a_update_i32(fnv1a_update_u8(hash, 2), *v),
            Self::FontSizeMilliPt(v) => fnv1a_update_u32(fnv1a_update_u8(hash, 3), *v),
            Self::FontWeight(v) => fnv1a_update_u16(fnv1a_update_u8(hash, 4), *v),
            Self::LineHeightMilli(v) => fnv1a_update_u32(fnv1a_update_u8(hash, 5), *v),
            Self::DurationMs(v) => fnv1a_update_u32(fnv1a_update_u8(hash, 6), *v),
            Self::OpacityMilli(v) => fnv1a_update_u16(fnv1a_update_u8(hash, 7), *v),
            Self::Alias(target) => fnv1a_update_str(fnv1a_update_u8(hash, 8), target),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContrastRequirement {
    pub against_token_id: String,
    pub tier: ContrastTier,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeTokenSpec {
    pub id: String,
    pub category: TokenCategory,
    pub value: TokenValue,
    pub contrast_requirement: Option<ContrastRequirement>,
    pub description_zh: String,
}

impl ThemeTokenSpec {
    pub fn new(
        id: impl Into<String>,
        category: TokenCategory,
        value: TokenValue,
        description_zh: impl Into<String>,
    ) -> Result<Self, RegistryError> {
        let id = id.into();
        let description_zh = description_zh.into();
        validate_non_empty("token.id", &id)?;
        validate_non_empty("token.description_zh", &description_zh)?;
        if let TokenValue::OpacityMilli(v) = value
            && v > 1000
        {
            return Err(RegistryError::InvalidOpacityMilli {
                token_id: id,
                opacity_milli: v,
            });
        }
        if let TokenValue::FontWeight(w) = value
            && !(100..=900).contains(&w)
        {
            return Err(RegistryError::InvalidFontWeight {
                token_id: id,
                weight: w,
            });
        }
        if !value.matches_category(category) {
            let actual = value.inferred_category().unwrap_or(category);
            return Err(RegistryError::TokenCategoryMismatch {
                token_id: id,
                required: category,
                actual,
            });
        }
        Ok(Self {
            id,
            category,
            value,
            contrast_requirement: None,
            description_zh,
        })
    }

    pub fn with_contrast_requirement(
        mut self,
        against_token_id: impl Into<String>,
        tier: ContrastTier,
    ) -> Result<Self, RegistryError> {
        let against = against_token_id.into();
        validate_non_empty("contrast_requirement.against_token_id", &against)?;
        self.contrast_requirement = Some(ContrastRequirement {
            against_token_id: against,
            tier,
        });
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeLayer {
    pub id: String,
    pub display_name_zh: String,
    pub polarity: ThemePolarity,
    pub parent_theme_id: Option<String>,
    pub tokens: BTreeMap<String, ThemeTokenSpec>,
}

impl ThemeLayer {
    pub fn new(
        id: impl Into<String>,
        display_name_zh: impl Into<String>,
        polarity: ThemePolarity,
        parent_theme_id: Option<String>,
    ) -> Result<Self, RegistryError> {
        let id = id.into();
        let display_name_zh = display_name_zh.into();
        validate_non_empty("theme.id", &id)?;
        validate_non_empty("theme.display_name_zh", &display_name_zh)?;
        if let Some(ref parent) = parent_theme_id {
            validate_non_empty("theme.parent_theme_id", parent)?;
        }
        Ok(Self {
            id,
            display_name_zh,
            polarity,
            parent_theme_id,
            tokens: BTreeMap::new(),
        })
    }

    pub fn insert_token(&mut self, spec: ThemeTokenSpec) {
        self.tokens.insert(spec.id.clone(), spec);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContrastAuditEntry {
    pub token_id: String,
    pub against_token_id: String,
    pub tier: ContrastTier,
    pub measured_ratio: f64,
    pub required_ratio: f64,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContrastAuditReport {
    pub theme_id: String,
    pub entries: Vec<ContrastAuditEntry>,
    pub failed_count: usize,
}

impl ContrastAuditReport {
    pub fn all_passed(&self) -> bool {
        self.failed_count == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScaleSnappingPolicy {
    RoundToNearestPixel,
    CeilToPixel,
    FloorToPixel,
    HairlineMinimumOnePx,
    SubpixelPreserved,
}

impl ScaleSnappingPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RoundToNearestPixel => "四舍五入对齐物理像素网格",
            Self::CeilToPixel => "向上取整对齐物理像素网格",
            Self::FloorToPixel => "向下取整对齐物理像素网格",
            Self::HairlineMinimumOnePx => "细线保底至少 1 物理像素",
            Self::SubpixelPreserved => "保留亚像素抗锯齿坐标",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::RoundToNearestPixel => 1,
            Self::CeilToPixel => 2,
            Self::FloorToPixel => 3,
            Self::HairlineMinimumOnePx => 4,
            Self::SubpixelPreserved => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IconRasterTier {
    Scale100,
    Scale125,
    Scale150,
    Scale200,
    Scale300,
}

impl IconRasterTier {
    pub fn from_scale_milli(scale_milli: u32) -> Self {
        if scale_milli <= 1125 {
            Self::Scale100
        } else if scale_milli <= 1375 {
            Self::Scale125
        } else if scale_milli <= 1750 {
            Self::Scale150
        } else if scale_milli <= 2500 {
            Self::Scale200
        } else {
            Self::Scale300
        }
    }

    pub fn nominal_scale_milli(self) -> u32 {
        match self {
            Self::Scale100 => 1000,
            Self::Scale125 => 1250,
            Self::Scale150 => 1500,
            Self::Scale200 => 2000,
            Self::Scale300 => 3000,
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::Scale100 => 1,
            Self::Scale125 => 2,
            Self::Scale150 => 3,
            Self::Scale200 => 4,
            Self::Scale300 => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PhysicalRectPx {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl PhysicalRectPx {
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

    pub fn overlap_area(self, other: Self) -> u64 {
        let x_left = i64::from(self.x).max(i64::from(other.x));
        let y_top = i64::from(self.y).max(i64::from(other.y));
        let x_right = self.right().min(other.right());
        let y_bottom = self.bottom().min(other.bottom());
        if x_right <= x_left || y_bottom <= y_top {
            0
        } else {
            (x_right - x_left) as u64 * (y_bottom - y_top) as u64
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LogicalRectDip {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl LogicalRectDip {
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

    pub fn overlap_area(self, other: Self) -> u64 {
        let x_left = i64::from(self.x).max(i64::from(other.x));
        let y_top = i64::from(self.y).max(i64::from(other.y));
        let x_right = self.right().min(other.right());
        let y_bottom = self.bottom().min(other.bottom());
        if x_right <= x_left || y_bottom <= y_top {
            0
        } else {
            (x_right - x_left) as u64 * (y_bottom - y_top) as u64
        }
    }

    pub fn area(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorDescriptor {
    pub id: String,
    pub display_name_zh: String,
    pub physical_bounds: PhysicalRectPx,
    pub scale_milli: u32,
    pub refresh_rate_mhz: u32,
    pub physical_width_mm: u32,
    pub physical_height_mm: u32,
    pub is_primary: bool,
    pub snapping_policy: ScaleSnappingPolicy,
    pub text_hinting_enabled: bool,
}

impl MonitorDescriptor {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        display_name_zh: impl Into<String>,
        physical_bounds: PhysicalRectPx,
        scale_milli: u32,
        refresh_rate_mhz: u32,
        physical_width_mm: u32,
        physical_height_mm: u32,
        is_primary: bool,
        snapping_policy: ScaleSnappingPolicy,
        text_hinting_enabled: bool,
    ) -> Result<Self, RegistryError> {
        let id = id.into();
        let display_name_zh = display_name_zh.into();
        validate_non_empty("monitor.id", &id)?;
        validate_non_empty("monitor.display_name_zh", &display_name_zh)?;
        if !(MIN_SCALE_MILLI..=MAX_SCALE_MILLI).contains(&scale_milli) {
            return Err(RegistryError::InvalidScaleMilli {
                monitor_id: id,
                scale_milli,
            });
        }
        if physical_bounds.width == 0 || physical_bounds.height == 0 {
            return Err(RegistryError::InvalidMonitorBounds { monitor_id: id });
        }
        if physical_width_mm == 0 || physical_height_mm == 0 {
            return Err(RegistryError::InvalidMonitorPhysicalSize { monitor_id: id });
        }
        Ok(Self {
            id,
            display_name_zh,
            physical_bounds,
            scale_milli,
            refresh_rate_mhz,
            physical_width_mm,
            physical_height_mm,
            is_primary,
            snapping_policy,
            text_hinting_enabled,
        })
    }

    pub fn logical_bounds(&self) -> LogicalRectDip {
        let scale = f64::from(self.scale_milli) / 1000.0;
        let x = (f64::from(self.physical_bounds.x) / scale).round() as i32;
        let y = (f64::from(self.physical_bounds.y) / scale).round() as i32;
        let w = (f64::from(self.physical_bounds.width) / scale)
            .round()
            .max(1.0) as u32;
        let h = (f64::from(self.physical_bounds.height) / scale)
            .round()
            .max(1.0) as u32;
        LogicalRectDip::new(x, y, w, h)
    }

    pub fn physical_dpi_x(&self) -> f64 {
        f64::from(self.physical_bounds.width) / (f64::from(self.physical_width_mm) / 25.4)
    }

    pub fn physical_dpi_y(&self) -> f64 {
        f64::from(self.physical_bounds.height) / (f64::from(self.physical_height_mm) / 25.4)
    }

    pub fn effective_ppmm(&self) -> f64 {
        let ppmm_x = f64::from(self.physical_bounds.width) / f64::from(self.physical_width_mm);
        let ppmm_y = f64::from(self.physical_bounds.height) / f64::from(self.physical_height_mm);
        (ppmm_x + ppmm_y) * 0.5
    }

    pub fn icon_tier(&self) -> IconRasterTier {
        IconRasterTier::from_scale_milli(self.scale_milli)
    }

    pub fn logical_milli_px_to_physical_px(
        &self,
        logical_milli_px: i32,
        policy: ScaleSnappingPolicy,
    ) -> i32 {
        let raw = f64::from(logical_milli_px) * f64::from(self.scale_milli) / 1_000_000.0;
        match policy {
            ScaleSnappingPolicy::RoundToNearestPixel | ScaleSnappingPolicy::SubpixelPreserved => {
                raw.round() as i32
            }
            ScaleSnappingPolicy::CeilToPixel => raw.ceil() as i32,
            ScaleSnappingPolicy::FloorToPixel => raw.floor() as i32,
            ScaleSnappingPolicy::HairlineMinimumOnePx => {
                if logical_milli_px == 0 {
                    0
                } else if logical_milli_px > 0 {
                    (raw.round() as i32).max(1)
                } else {
                    (raw.round() as i32).min(-1)
                }
            }
        }
    }

    pub fn physical_px_to_logical_milli_px(&self, physical_px: i32) -> i32 {
        let raw = f64::from(physical_px) * 1_000_000.0 / f64::from(self.scale_milli);
        raw.round() as i32
    }

    pub fn snap_stroke_physical_px(&self, logical_stroke_milli_px: i32) -> u32 {
        let snapped = self.logical_milli_px_to_physical_px(
            logical_stroke_milli_px.max(0),
            ScaleSnappingPolicy::HairlineMinimumOnePx,
        );
        snapped.max(0) as u32
    }

    fn update_hash(&self, mut hash: u64) -> u64 {
        hash = fnv1a_update_str(hash, &self.id);
        hash = fnv1a_update_i32(hash, self.physical_bounds.x);
        hash = fnv1a_update_i32(hash, self.physical_bounds.y);
        hash = fnv1a_update_u32(hash, self.physical_bounds.width);
        hash = fnv1a_update_u32(hash, self.physical_bounds.height);
        hash = fnv1a_update_u32(hash, self.scale_milli);
        hash = fnv1a_update_u32(hash, self.refresh_rate_mhz);
        hash = fnv1a_update_u32(hash, self.physical_width_mm);
        hash = fnv1a_update_u32(hash, self.physical_height_mm);
        hash = fnv1a_update_u8(hash, u8::from(self.is_primary));
        hash = fnv1a_update_u8(hash, self.snapping_policy.tag());
        fnv1a_update_u8(hash, u8::from(self.text_hinting_enabled))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowMonitorBinding {
    pub window_id: String,
    pub active_monitor_id: String,
    pub logical_bounds: LogicalRectDip,
    pub hysteresis_ratio_milli: u32,
    pub migration_seq: u64,
    pub locked_scale_milli: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MonitorMigrationDecision {
    Stay {
        monitor_id: String,
        scale_milli: u32,
    },
    Migrate {
        from_monitor_id: String,
        to_monitor_id: String,
        old_scale_milli: u32,
        new_scale_milli: u32,
        scale_changed: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DensityPreset {
    Compact,
    Standard,
    Comfortable,
    Touch,
    Custom,
}

impl DensityPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Compact => "紧凑高密度布局",
            Self::Standard => "标准工作室布局",
            Self::Comfortable => "宽松舒适布局",
            Self::Touch => "触控友好大热区布局",
            Self::Custom => "自定义布局密度",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::Compact => 1,
            Self::Standard => 2,
            Self::Comfortable => 3,
            Self::Touch => 4,
            Self::Custom => 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DensityProfile {
    pub id: String,
    pub display_name_zh: String,
    pub preset: DensityPreset,
    pub spacing_scale_milli: u32,
    pub font_scale_milli: u32,
    pub track_header_height_dip: u32,
    pub mixer_strip_width_dip: u32,
    pub fader_travel_dip: u32,
    pub toolbar_height_dip: u32,
    pub min_hit_target_mm_milli: u32,
    pub min_hit_target_dip: u32,
    pub compact_meter_width_dip: u32,
    pub font_scale_min_milli: u32,
    pub font_scale_max_milli: u32,
}

impl DensityProfile {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        display_name_zh: impl Into<String>,
        preset: DensityPreset,
        spacing_scale_milli: u32,
        font_scale_milli: u32,
        track_header_height_dip: u32,
        mixer_strip_width_dip: u32,
        fader_travel_dip: u32,
        toolbar_height_dip: u32,
        min_hit_target_mm_milli: u32,
        min_hit_target_dip: u32,
        compact_meter_width_dip: u32,
        font_scale_min_milli: u32,
        font_scale_max_milli: u32,
    ) -> Result<Self, RegistryError> {
        let id = id.into();
        let display_name_zh = display_name_zh.into();
        validate_non_empty("density.id", &id)?;
        validate_non_empty("density.display_name_zh", &display_name_zh)?;
        if spacing_scale_milli < 500 || spacing_scale_milli > 2500 {
            return Err(RegistryError::InvalidDensityMetric {
                profile_id: id,
                metric: "spacing_scale_milli 须位于 500..=2500".to_string(),
            });
        }
        if font_scale_min_milli < MIN_FONT_SCALE_MILLI
            || font_scale_max_milli > MAX_FONT_SCALE_MILLI
            || font_scale_min_milli > font_scale_max_milli
        {
            return Err(RegistryError::InvalidDensityMetric {
                profile_id: id,
                metric: "字体缩放上下限范围无效".to_string(),
            });
        }
        if track_header_height_dip == 0
            || mixer_strip_width_dip == 0
            || fader_travel_dip == 0
            || toolbar_height_dip == 0
            || min_hit_target_dip == 0
            || compact_meter_width_dip == 0
        {
            return Err(RegistryError::InvalidDensityMetric {
                profile_id: id,
                metric: "布局尺寸参数必须全部大于零".to_string(),
            });
        }
        Ok(Self {
            id,
            display_name_zh,
            preset,
            spacing_scale_milli,
            font_scale_milli,
            track_header_height_dip,
            mixer_strip_width_dip,
            fader_travel_dip,
            toolbar_height_dip,
            min_hit_target_mm_milli,
            min_hit_target_dip,
            compact_meter_width_dip,
            font_scale_min_milli,
            font_scale_max_milli,
        })
    }

    pub fn clamped_font_scale_milli(&self) -> u32 {
        self.font_scale_milli
            .clamp(self.font_scale_min_milli, self.font_scale_max_milli)
    }

    pub fn resolve_for_monitor(
        &self,
        monitor: &MonitorDescriptor,
        hairline_stroke_milli_px: i32,
        scale_override_milli: Option<u32>,
    ) -> ResolvedLayoutMetrics {
        let effective_scale_milli = scale_override_milli.unwrap_or(monitor.scale_milli);
        let scale_f = f64::from(effective_scale_milli) / 1000.0;
        let to_phys = |dip: u32| -> u32 {
            let milli = i64::from(dip) * 1000;
            let raw = (milli as f64) * scale_f / 1000.0;
            match monitor.snapping_policy {
                ScaleSnappingPolicy::CeilToPixel => raw.ceil().max(1.0) as u32,
                ScaleSnappingPolicy::FloorToPixel => raw.floor().max(1.0) as u32,
                ScaleSnappingPolicy::RoundToNearestPixel
                | ScaleSnappingPolicy::HairlineMinimumOnePx
                | ScaleSnappingPolicy::SubpixelPreserved => raw.round().max(1.0) as u32,
            }
        };
        let min_hit_from_dip_px = to_phys(self.min_hit_target_dip);
        let min_hit_from_mm_px = ((f64::from(self.min_hit_target_mm_milli) / 1000.0)
            * monitor.effective_ppmm())
        .ceil()
        .max(1.0) as u32;
        let enforced_min_hit_target_physical_px = min_hit_from_dip_px.max(min_hit_from_mm_px);
        let enforced_min_hit_target_dip = (f64::from(enforced_min_hit_target_physical_px) / scale_f)
            .ceil()
            .max(f64::from(self.min_hit_target_dip))
            as u32;
        let hairline_raw = f64::from(hairline_stroke_milli_px.max(0))
            * f64::from(effective_scale_milli)
            / 1_000_000.0;
        let hairline_stroke_physical_px = if hairline_stroke_milli_px <= 0 {
            0
        } else {
            (hairline_raw.round() as u32).max(1)
        };
        ResolvedLayoutMetrics {
            density_profile_id: self.id.clone(),
            preset: self.preset,
            effective_scale_milli,
            icon_tier: IconRasterTier::from_scale_milli(effective_scale_milli),
            spacing_scale_milli: self.spacing_scale_milli,
            clamped_font_scale_milli: self.clamped_font_scale_milli(),
            track_header_physical_px: to_phys(self.track_header_height_dip),
            mixer_strip_physical_px: to_phys(self.mixer_strip_width_dip),
            fader_travel_physical_px: to_phys(self.fader_travel_dip),
            toolbar_physical_px: to_phys(self.toolbar_height_dip),
            compact_meter_physical_px: to_phys(self.compact_meter_width_dip),
            enforced_min_hit_target_dip,
            enforced_min_hit_target_physical_px,
            hairline_stroke_physical_px,
        }
    }

    fn update_hash(&self, mut hash: u64) -> u64 {
        hash = fnv1a_update_str(hash, &self.id);
        hash = fnv1a_update_u8(hash, self.preset.tag());
        hash = fnv1a_update_u32(hash, self.spacing_scale_milli);
        hash = fnv1a_update_u32(hash, self.font_scale_milli);
        hash = fnv1a_update_u32(hash, self.track_header_height_dip);
        hash = fnv1a_update_u32(hash, self.mixer_strip_width_dip);
        hash = fnv1a_update_u32(hash, self.fader_travel_dip);
        hash = fnv1a_update_u32(hash, self.toolbar_height_dip);
        hash = fnv1a_update_u32(hash, self.min_hit_target_mm_milli);
        hash = fnv1a_update_u32(hash, self.min_hit_target_dip);
        hash = fnv1a_update_u32(hash, self.compact_meter_width_dip);
        hash = fnv1a_update_u32(hash, self.font_scale_min_milli);
        fnv1a_update_u32(hash, self.font_scale_max_milli)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedLayoutMetrics {
    pub density_profile_id: String,
    pub preset: DensityPreset,
    pub effective_scale_milli: u32,
    pub icon_tier: IconRasterTier,
    pub spacing_scale_milli: u32,
    pub clamped_font_scale_milli: u32,
    pub track_header_physical_px: u32,
    pub mixer_strip_physical_px: u32,
    pub fader_travel_physical_px: u32,
    pub toolbar_physical_px: u32,
    pub compact_meter_physical_px: u32,
    pub enforced_min_hit_target_dip: u32,
    pub enforced_min_hit_target_physical_px: u32,
    pub hairline_stroke_physical_px: u32,
}

impl ResolvedLayoutMetrics {
    fn update_hash(&self, mut hash: u64) -> u64 {
        hash = fnv1a_update_str(hash, &self.density_profile_id);
        hash = fnv1a_update_u8(hash, self.preset.tag());
        hash = fnv1a_update_u32(hash, self.effective_scale_milli);
        hash = fnv1a_update_u8(hash, self.icon_tier.tag());
        hash = fnv1a_update_u32(hash, self.spacing_scale_milli);
        hash = fnv1a_update_u32(hash, self.clamped_font_scale_milli);
        hash = fnv1a_update_u32(hash, self.track_header_physical_px);
        hash = fnv1a_update_u32(hash, self.mixer_strip_physical_px);
        hash = fnv1a_update_u32(hash, self.fader_travel_physical_px);
        hash = fnv1a_update_u32(hash, self.toolbar_physical_px);
        hash = fnv1a_update_u32(hash, self.compact_meter_physical_px);
        hash = fnv1a_update_u32(hash, self.enforced_min_hit_target_dip);
        hash = fnv1a_update_u32(hash, self.enforced_min_hit_target_physical_px);
        fnv1a_update_u32(hash, self.hairline_stroke_physical_px)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedThemeSnapshot {
    pub theme_id: String,
    pub polarity: ThemePolarity,
    pub inheritance_chain: Vec<String>,
    pub resolved_tokens: BTreeMap<String, TokenValue>,
    pub contrast_report: ContrastAuditReport,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedWindowSurface {
    pub window_id: String,
    pub monitor_id: String,
    pub theme_id: String,
    pub layout_metrics: ResolvedLayoutMetrics,
    pub theme_fingerprint_fnv1a64: u64,
    pub surface_fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

impl AuditSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryAuditFinding {
    pub code: String,
    pub severity: AuditSeverity,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryAuditReport {
    pub findings: Vec<RegistryAuditFinding>,
    pub error_count: usize,
    pub warning_count: usize,
    pub registry_fingerprint_fnv1a64: u64,
}

impl RegistryAuditReport {
    pub fn is_clean(&self) -> bool {
        self.error_count == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryDiff {
    pub theme_changed: bool,
    pub density_changed: bool,
    pub added_tokens: BTreeSet<String>,
    pub removed_tokens: BTreeSet<String>,
    pub modified_tokens: BTreeSet<String>,
    pub changed_monitors: BTreeSet<String>,
    pub changed_density_profiles: BTreeSet<String>,
}

impl RegistryDiff {
    pub fn is_empty(&self) -> bool {
        !self.theme_changed
            && !self.density_changed
            && self.added_tokens.is_empty()
            && self.removed_tokens.is_empty()
            && self.modified_tokens.is_empty()
            && self.changed_monitors.is_empty()
            && self.changed_density_profiles.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeDpiLayoutRegistry {
    themes: BTreeMap<String, ThemeLayer>,
    monitors: BTreeMap<String, MonitorDescriptor>,
    density_profiles: BTreeMap<String, DensityProfile>,
    window_bindings: BTreeMap<String, WindowMonitorBinding>,
    active_theme_id: Option<String>,
    active_density_id: Option<String>,
    revision: u64,
}

impl Default for ThemeDpiLayoutRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ThemeDpiLayoutRegistry {
    pub fn new() -> Self {
        Self {
            themes: BTreeMap::new(),
            monitors: BTreeMap::new(),
            density_profiles: BTreeMap::new(),
            window_bindings: BTreeMap::new(),
            active_theme_id: None,
            active_density_id: None,
            revision: 0,
        }
    }

    pub fn with_studio_defaults() -> Result<Self, RegistryError> {
        let mut reg = Self::new();

        let mut dark = ThemeLayer::new(
            "studio.dark",
            "工作室深色基准主题",
            ThemePolarity::Dark,
            None,
        )?;
        dark.insert_token(ThemeTokenSpec::new(
            "color.surface.canvas",
            TokenCategory::Color,
            TokenValue::Color(Rgba8::from_hex("#14161A")?),
            "主工作区画布背景色",
        )?);
        dark.insert_token(ThemeTokenSpec::new(
            "color.surface.panel",
            TokenCategory::Color,
            TokenValue::Color(Rgba8::from_hex("#1D2026")?),
            "侧边面板与混音台背景色",
        )?);
        dark.insert_token(
            ThemeTokenSpec::new(
                "color.text.primary",
                TokenCategory::Color,
                TokenValue::Color(Rgba8::from_hex("#F2F4F8")?),
                "主标题与轨道名称文字色",
            )?
            .with_contrast_requirement("color.surface.canvas", ContrastTier::AaaNormalText)?,
        );
        dark.insert_token(
            ThemeTokenSpec::new(
                "color.text.secondary",
                TokenCategory::Color,
                TokenValue::Color(Rgba8::from_hex("#B2BAC7")?),
                "次级标签与参数刻度文字色",
            )?
            .with_contrast_requirement("color.surface.panel", ContrastTier::AaNormalText)?,
        );
        dark.insert_token(
            ThemeTokenSpec::new(
                "color.accent.primary",
                TokenCategory::Color,
                TokenValue::Color(Rgba8::from_hex("#4DA3FF")?),
                "选中轨道与主激活高亮色",
            )?
            .with_contrast_requirement("color.surface.canvas", ContrastTier::UiComponent)?,
        );
        dark.insert_token(ThemeTokenSpec::new(
            "color.meter.active",
            TokenCategory::Color,
            TokenValue::Alias("color.accent.primary".to_string()),
            "电平表激活色语义别名",
        )?);
        dark.insert_token(ThemeTokenSpec::new(
            "stroke.hairline",
            TokenCategory::Stroke,
            TokenValue::DimensionMilliPx(1000),
            "物理网格细分隔线宽度",
        )?);
        dark.insert_token(ThemeTokenSpec::new(
            "spacing.unit",
            TokenCategory::Spacing,
            TokenValue::DimensionMilliPx(4000),
            "基础布局网格步进单位",
        )?);
        dark.insert_token(ThemeTokenSpec::new(
            "radius.control",
            TokenCategory::Radius,
            TokenValue::DimensionMilliPx(4000),
            "标准按钮与旋钮卡片圆角",
        )?);
        dark.insert_token(ThemeTokenSpec::new(
            "typography.body.size",
            TokenCategory::Typography,
            TokenValue::FontSizeMilliPt(12000),
            "界面正文字号千分磅值",
        )?);
        dark.insert_token(ThemeTokenSpec::new(
            "typography.body.weight",
            TokenCategory::Typography,
            TokenValue::FontWeight(400),
            "界面正文字重",
        )?);
        dark.insert_token(ThemeTokenSpec::new(
            "motion.panel.toggle",
            TokenCategory::Motion,
            TokenValue::DurationMs(140),
            "面板展开与折叠过渡时长",
        )?);
        reg.register_theme(dark)?;

        let mut light = ThemeLayer::new(
            "studio.light",
            "日间明亮工作室主题",
            ThemePolarity::Light,
            Some("studio.dark".to_string()),
        )?;
        light.insert_token(ThemeTokenSpec::new(
            "color.surface.canvas",
            TokenCategory::Color,
            TokenValue::Color(Rgba8::from_hex("#F7F8FA")?),
            "日间主画布背景色",
        )?);
        light.insert_token(ThemeTokenSpec::new(
            "color.surface.panel",
            TokenCategory::Color,
            TokenValue::Color(Rgba8::from_hex("#ECEFF4")?),
            "日间面板背景色",
        )?);
        light.insert_token(
            ThemeTokenSpec::new(
                "color.text.primary",
                TokenCategory::Color,
                TokenValue::Color(Rgba8::from_hex("#14181F")?),
                "日间主文字色",
            )?
            .with_contrast_requirement("color.surface.canvas", ContrastTier::AaaNormalText)?,
        );
        light.insert_token(
            ThemeTokenSpec::new(
                "color.text.secondary",
                TokenCategory::Color,
                TokenValue::Color(Rgba8::from_hex("#475161")?),
                "日间次级文字色",
            )?
            .with_contrast_requirement("color.surface.panel", ContrastTier::AaNormalText)?,
        );
        light.insert_token(
            ThemeTokenSpec::new(
                "color.accent.primary",
                TokenCategory::Color,
                TokenValue::Color(Rgba8::from_hex("#005FCC")?),
                "日间激活高亮色",
            )?
            .with_contrast_requirement("color.surface.canvas", ContrastTier::AaNormalText)?,
        );
        reg.register_theme(light)?;

        let mut high_contrast = ThemeLayer::new(
            "studio.high_contrast",
            "高对比度无障碍深色主题",
            ThemePolarity::HighContrastDark,
            Some("studio.dark".to_string()),
        )?;
        high_contrast.insert_token(ThemeTokenSpec::new(
            "color.surface.canvas",
            TokenCategory::Color,
            TokenValue::Color(Rgba8::from_hex("#000000")?),
            "高对比度纯黑主画布",
        )?);
        high_contrast.insert_token(ThemeTokenSpec::new(
            "color.surface.panel",
            TokenCategory::Color,
            TokenValue::Color(Rgba8::from_hex("#0A0C10")?),
            "高对比度面板背景",
        )?);
        high_contrast.insert_token(
            ThemeTokenSpec::new(
                "color.text.primary",
                TokenCategory::Color,
                TokenValue::Color(Rgba8::from_hex("#FFFFFF")?),
                "高对比度纯白主文字",
            )?
            .with_contrast_requirement("color.surface.canvas", ContrastTier::AaaNormalText)?,
        );
        high_contrast.insert_token(
            ThemeTokenSpec::new(
                "color.text.secondary",
                TokenCategory::Color,
                TokenValue::Color(Rgba8::from_hex("#E0E6F0")?),
                "高对比度次级文字",
            )?
            .with_contrast_requirement("color.surface.panel", ContrastTier::AaaNormalText)?,
        );
        high_contrast.insert_token(
            ThemeTokenSpec::new(
                "color.accent.primary",
                TokenCategory::Color,
                TokenValue::Color(Rgba8::from_hex("#66C2FF")?),
                "高对比度强调色",
            )?
            .with_contrast_requirement("color.surface.canvas", ContrastTier::AaaNormalText)?,
        );
        reg.register_theme(high_contrast)?;

        reg.register_density_profile(DensityProfile::new(
            "density.compact",
            "紧凑编曲高密度",
            DensityPreset::Compact,
            850,
            920,
            48,
            64,
            160,
            32,
            5500,
            24,
            8,
            850,
            1500,
        )?)?;
        reg.register_density_profile(DensityProfile::new(
            "density.standard",
            "标准工作室密度",
            DensityPreset::Standard,
            1000,
            1000,
            64,
            80,
            200,
            40,
            6500,
            28,
            10,
            850,
            1800,
        )?)?;
        reg.register_density_profile(DensityProfile::new(
            "density.comfortable",
            "宽松舒适密度",
            DensityPreset::Comfortable,
            1150,
            1100,
            80,
            96,
            240,
            48,
            7500,
            34,
            12,
            900,
            2000,
        )?)?;
        reg.register_density_profile(DensityProfile::new(
            "density.touch",
            "触控大热区密度",
            DensityPreset::Touch,
            1300,
            1200,
            96,
            112,
            260,
            56,
            9000,
            44,
            16,
            1000,
            2200,
        )?)?;

        reg.set_active_theme("studio.dark")?;
        reg.set_active_density("density.standard")?;
        Ok(reg)
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn register_theme(&mut self, layer: ThemeLayer) -> Result<(), RegistryError> {
        if self.themes.contains_key(&layer.id) {
            return Err(RegistryError::DuplicateThemeLayer { theme_id: layer.id });
        }
        self.themes.insert(layer.id.clone(), layer);
        self.revision += 1;
        Ok(())
    }

    pub fn upsert_theme(&mut self, layer: ThemeLayer) {
        self.themes.insert(layer.id.clone(), layer);
        self.revision += 1;
    }

    pub fn set_active_theme(&mut self, theme_id: &str) -> Result<(), RegistryError> {
        if !self.themes.contains_key(theme_id) {
            return Err(RegistryError::ThemeNotFound {
                theme_id: theme_id.to_string(),
            });
        }
        self.active_theme_id = Some(theme_id.to_string());
        self.revision += 1;
        Ok(())
    }

    pub fn active_theme_id(&self) -> Option<&str> {
        self.active_theme_id.as_deref()
    }

    pub fn register_monitor(&mut self, monitor: MonitorDescriptor) -> Result<(), RegistryError> {
        if self.monitors.contains_key(&monitor.id) {
            return Err(RegistryError::DuplicateMonitor {
                monitor_id: monitor.id,
            });
        }
        self.monitors.insert(monitor.id.clone(), monitor);
        self.revision += 1;
        Ok(())
    }

    pub fn upsert_monitor(&mut self, monitor: MonitorDescriptor) {
        self.monitors.insert(monitor.id.clone(), monitor);
        self.revision += 1;
    }

    pub fn monitor(&self, monitor_id: &str) -> Option<&MonitorDescriptor> {
        self.monitors.get(monitor_id)
    }

    pub fn register_density_profile(
        &mut self,
        profile: DensityProfile,
    ) -> Result<(), RegistryError> {
        if self.density_profiles.contains_key(&profile.id) {
            return Err(RegistryError::DuplicateDensityProfile {
                profile_id: profile.id,
            });
        }
        self.density_profiles.insert(profile.id.clone(), profile);
        self.revision += 1;
        Ok(())
    }

    pub fn set_active_density(&mut self, profile_id: &str) -> Result<(), RegistryError> {
        if !self.density_profiles.contains_key(profile_id) {
            return Err(RegistryError::DensityProfileNotFound {
                profile_id: profile_id.to_string(),
            });
        }
        self.active_density_id = Some(profile_id.to_string());
        self.revision += 1;
        Ok(())
    }

    pub fn active_density_id(&self) -> Option<&str> {
        self.active_density_id.as_deref()
    }

    pub fn bind_window(
        &mut self,
        window_id: impl Into<String>,
        monitor_id: impl Into<String>,
        logical_bounds: LogicalRectDip,
        hysteresis_ratio_milli: u32,
        locked_scale_milli: Option<u32>,
    ) -> Result<(), RegistryError> {
        let window_id = window_id.into();
        let monitor_id = monitor_id.into();
        validate_non_empty("window.id", &window_id)?;
        if logical_bounds.width == 0 || logical_bounds.height == 0 {
            return Err(RegistryError::InvalidWindowBounds { window_id });
        }
        if !self.monitors.contains_key(&monitor_id) {
            return Err(RegistryError::MonitorNotFound { monitor_id });
        }
        if let Some(scale) = locked_scale_milli
            && !(MIN_SCALE_MILLI..=MAX_SCALE_MILLI).contains(&scale)
        {
            return Err(RegistryError::InvalidScaleMilli {
                monitor_id,
                scale_milli: scale,
            });
        }
        self.window_bindings.insert(
            window_id.clone(),
            WindowMonitorBinding {
                window_id,
                active_monitor_id: monitor_id,
                logical_bounds,
                hysteresis_ratio_milli: hysteresis_ratio_milli.min(500),
                migration_seq: 0,
                locked_scale_milli,
            },
        );
        self.revision += 1;
        Ok(())
    }

    pub fn evaluate_window_migration(
        &mut self,
        window_id: &str,
        new_logical_bounds: LogicalRectDip,
    ) -> Result<MonitorMigrationDecision, RegistryError> {
        if new_logical_bounds.width == 0 || new_logical_bounds.height == 0 {
            return Err(RegistryError::InvalidWindowBounds {
                window_id: window_id.to_string(),
            });
        }
        let binding = self
            .window_bindings
            .get(window_id)
            .ok_or_else(|| RegistryError::WindowNotBound {
                window_id: window_id.to_string(),
            })?
            .clone();
        let current_monitor = self
            .monitors
            .get(&binding.active_monitor_id)
            .ok_or_else(|| RegistryError::MonitorNotFound {
                monitor_id: binding.active_monitor_id.clone(),
            })?;
        let current_overlap = new_logical_bounds.overlap_area(current_monitor.logical_bounds());
        let mut best_id = current_monitor.id.clone();
        let mut best_overlap = current_overlap;
        for (mon_id, mon) in &self.monitors {
            let area = new_logical_bounds.overlap_area(mon.logical_bounds());
            if area > best_overlap || (area == best_overlap && mon_id < &best_id && area > 0) {
                best_overlap = area;
                best_id = mon_id.clone();
            }
        }
        let window_area = new_logical_bounds.area().max(1);
        let hysteresis_area = (window_area * u64::from(binding.hysteresis_ratio_milli)) / 1000;
        let should_migrate = best_id != current_monitor.id
            && (current_overlap == 0
                || best_overlap > current_overlap.saturating_add(hysteresis_area));

        let old_scale = binding
            .locked_scale_milli
            .unwrap_or(current_monitor.scale_milli);

        if should_migrate {
            let target_monitor =
                self.monitors
                    .get(&best_id)
                    .ok_or_else(|| RegistryError::MonitorNotFound {
                        monitor_id: best_id.clone(),
                    })?;
            let new_scale = binding
                .locked_scale_milli
                .unwrap_or(target_monitor.scale_milli);
            if let Some(entry) = self.window_bindings.get_mut(window_id) {
                entry.active_monitor_id = best_id.clone();
                entry.logical_bounds = new_logical_bounds;
                entry.migration_seq += 1;
            }
            self.revision += 1;
            Ok(MonitorMigrationDecision::Migrate {
                from_monitor_id: binding.active_monitor_id,
                to_monitor_id: best_id,
                old_scale_milli: old_scale,
                new_scale_milli: new_scale,
                scale_changed: old_scale != new_scale,
            })
        } else {
            if let Some(entry) = self.window_bindings.get_mut(window_id) {
                entry.logical_bounds = new_logical_bounds;
            }
            Ok(MonitorMigrationDecision::Stay {
                monitor_id: binding.active_monitor_id,
                scale_milli: old_scale,
            })
        }
    }

    pub fn resolve_theme(&self, theme_id: &str) -> Result<ResolvedThemeSnapshot, RegistryError> {
        let chain = self.collect_inheritance_chain(theme_id)?;
        let leaf = self
            .themes
            .get(theme_id)
            .ok_or_else(|| RegistryError::ThemeNotFound {
                theme_id: theme_id.to_string(),
            })?;

        let mut merged_specs: BTreeMap<String, ThemeTokenSpec> = BTreeMap::new();
        for layer_id in chain.iter().rev() {
            if let Some(layer) = self.themes.get(layer_id) {
                for (tok_id, spec) in &layer.tokens {
                    merged_specs.insert(tok_id.clone(), spec.clone());
                }
            }
        }

        let mut resolved_tokens: BTreeMap<String, TokenValue> = BTreeMap::new();
        for tok_id in merged_specs.keys() {
            let val = self.resolve_token_value(theme_id, tok_id, &merged_specs)?;
            resolved_tokens.insert(tok_id.clone(), val);
        }

        let mut entries = Vec::new();
        let mut failed_count = 0usize;
        for (tok_id, spec) in &merged_specs {
            if let Some(ref req) = spec.contrast_requirement {
                let fg_val = resolved_tokens.get(tok_id);
                let bg_val = resolved_tokens.get(&req.against_token_id);
                match (fg_val, bg_val) {
                    (Some(TokenValue::Color(fg)), Some(TokenValue::Color(bg))) => {
                        let measured = fg.contrast_ratio_against(*bg);
                        let required = req.tier.min_ratio();
                        let passed = measured >= required;
                        if !passed {
                            failed_count += 1;
                        }
                        entries.push(ContrastAuditEntry {
                            token_id: tok_id.clone(),
                            against_token_id: req.against_token_id.clone(),
                            tier: req.tier,
                            measured_ratio: measured,
                            required_ratio: required,
                            passed,
                        });
                    }
                    _ => {
                        return Err(RegistryError::ContrastTargetNotColor {
                            token_id: tok_id.clone(),
                            against_id: req.against_token_id.clone(),
                        });
                    }
                }
            }
        }

        let mut hash = FNV1A_OFFSET_BASIS_64;
        hash = fnv1a_update_str(hash, theme_id);
        hash = fnv1a_update_u8(hash, leaf.polarity.tag());
        for (k, v) in &resolved_tokens {
            hash = fnv1a_update_str(hash, k);
            hash = v.update_hash(hash);
        }
        for e in &entries {
            hash = fnv1a_update_str(hash, &e.token_id);
            hash = fnv1a_update_str(hash, &e.against_token_id);
            hash = fnv1a_update_u8(hash, e.tier.tag());
            hash = fnv1a_update_u8(hash, u8::from(e.passed));
        }

        Ok(ResolvedThemeSnapshot {
            theme_id: theme_id.to_string(),
            polarity: leaf.polarity,
            inheritance_chain: chain,
            resolved_tokens,
            contrast_report: ContrastAuditReport {
                theme_id: theme_id.to_string(),
                entries,
                failed_count,
            },
            fingerprint_fnv1a64: hash,
        })
    }

    pub fn resolve_active_theme(&self) -> Result<ResolvedThemeSnapshot, RegistryError> {
        let id = self
            .active_theme_id
            .as_deref()
            .ok_or_else(|| RegistryError::ThemeNotFound {
                theme_id: "<未激活主题>".to_string(),
            })?;
        self.resolve_theme(id)
    }

    pub fn resolve_window_surface(
        &self,
        window_id: &str,
    ) -> Result<ResolvedWindowSurface, RegistryError> {
        let binding =
            self.window_bindings
                .get(window_id)
                .ok_or_else(|| RegistryError::WindowNotBound {
                    window_id: window_id.to_string(),
                })?;
        let monitor = self
            .monitors
            .get(&binding.active_monitor_id)
            .ok_or_else(|| RegistryError::MonitorNotFound {
                monitor_id: binding.active_monitor_id.clone(),
            })?;
        let density_id = self.active_density_id.as_deref().ok_or_else(|| {
            RegistryError::DensityProfileNotFound {
                profile_id: "<未激活布局密度>".to_string(),
            }
        })?;
        let density = self.density_profiles.get(density_id).ok_or_else(|| {
            RegistryError::DensityProfileNotFound {
                profile_id: density_id.to_string(),
            }
        })?;
        let theme_snap = self.resolve_active_theme()?;
        let hairline_milli = match theme_snap.resolved_tokens.get("stroke.hairline") {
            Some(TokenValue::DimensionMilliPx(v)) => *v,
            _ => 1000,
        };
        let layout_metrics =
            density.resolve_for_monitor(monitor, hairline_milli, binding.locked_scale_milli);

        let mut surface_hash = FNV1A_OFFSET_BASIS_64;
        surface_hash = fnv1a_update_str(surface_hash, window_id);
        surface_hash = fnv1a_update_str(surface_hash, &monitor.id);
        surface_hash =
            fnv1a_update_bytes(surface_hash, &theme_snap.fingerprint_fnv1a64.to_le_bytes());
        surface_hash = layout_metrics.update_hash(surface_hash);

        Ok(ResolvedWindowSurface {
            window_id: window_id.to_string(),
            monitor_id: monitor.id.clone(),
            theme_id: theme_snap.theme_id,
            layout_metrics,
            theme_fingerprint_fnv1a64: theme_snap.fingerprint_fnv1a64,
            surface_fingerprint_fnv1a64: surface_hash,
        })
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS_64;
        if let Some(ref t) = self.active_theme_id {
            hash = fnv1a_update_str(hash, t);
        }
        if let Some(ref d) = self.active_density_id {
            hash = fnv1a_update_str(hash, d);
        }
        for (id, layer) in &self.themes {
            hash = fnv1a_update_str(hash, id);
            hash = fnv1a_update_u8(hash, layer.polarity.tag());
            if let Some(ref p) = layer.parent_theme_id {
                hash = fnv1a_update_str(hash, p);
            }
            for (tok_id, spec) in &layer.tokens {
                hash = fnv1a_update_str(hash, tok_id);
                hash = fnv1a_update_u8(hash, spec.category.tag());
                hash = spec.value.update_hash(hash);
            }
        }
        for mon in self.monitors.values() {
            hash = mon.update_hash(hash);
        }
        for prof in self.density_profiles.values() {
            hash = prof.update_hash(hash);
        }
        hash
    }

    pub fn diff_against(&self, other: &Self) -> Result<RegistryDiff, RegistryError> {
        let theme_changed = self.active_theme_id != other.active_theme_id;
        let density_changed = self.active_density_id != other.active_density_id;

        let mut added_tokens = BTreeSet::new();
        let mut removed_tokens = BTreeSet::new();
        let mut modified_tokens = BTreeSet::new();

        if let (Ok(old_snap), Ok(new_snap)) =
            (self.resolve_active_theme(), other.resolve_active_theme())
        {
            for (k, new_v) in &new_snap.resolved_tokens {
                match old_snap.resolved_tokens.get(k) {
                    None => {
                        added_tokens.insert(k.clone());
                    }
                    Some(old_v) if old_v != new_v => {
                        modified_tokens.insert(k.clone());
                    }
                    _ => {}
                }
            }
            for k in old_snap.resolved_tokens.keys() {
                if !new_snap.resolved_tokens.contains_key(k) {
                    removed_tokens.insert(k.clone());
                }
            }
        }

        let mut changed_monitors = BTreeSet::new();
        let all_mon_ids: BTreeSet<&String> =
            self.monitors.keys().chain(other.monitors.keys()).collect();
        for id in all_mon_ids {
            if self.monitors.get(id) != other.monitors.get(id) {
                changed_monitors.insert(id.clone());
            }
        }

        let mut changed_density_profiles = BTreeSet::new();
        let all_density_ids: BTreeSet<&String> = self
            .density_profiles
            .keys()
            .chain(other.density_profiles.keys())
            .collect();
        for id in all_density_ids {
            if self.density_profiles.get(id) != other.density_profiles.get(id) {
                changed_density_profiles.insert(id.clone());
            }
        }

        Ok(RegistryDiff {
            theme_changed,
            density_changed,
            added_tokens,
            removed_tokens,
            modified_tokens,
            changed_monitors,
            changed_density_profiles,
        })
    }

    pub fn audit(&self) -> RegistryAuditReport {
        let mut findings = Vec::new();
        let mut error_count = 0usize;
        let mut warning_count = 0usize;

        for theme_id in self.themes.keys() {
            match self.resolve_theme(theme_id) {
                Ok(snap) => {
                    for entry in &snap.contrast_report.entries {
                        if !entry.passed {
                            error_count += 1;
                            findings.push(RegistryAuditFinding {
                                code: "THEME_CONTRAST_FAILURE".to_string(),
                                severity: AuditSeverity::Error,
                                message_zh: format!(
                                    "主题 {} 中令牌 {} 相对 {} 的对比度为 {:.2}，未达到 {} 要求",
                                    theme_id,
                                    entry.token_id,
                                    entry.against_token_id,
                                    entry.measured_ratio,
                                    entry.tier.label_zh()
                                ),
                            });
                        }
                    }
                }
                Err(err) => {
                    error_count += 1;
                    findings.push(RegistryAuditFinding {
                        code: "THEME_RESOLVE_ERROR".to_string(),
                        severity: AuditSeverity::Error,
                        message_zh: format!("主题 {} 解析失败：{}", theme_id, err),
                    });
                }
            }
        }

        if !self.monitors.is_empty() {
            let primary_count = self.monitors.values().filter(|m| m.is_primary).count();
            if primary_count == 0 {
                warning_count += 1;
                findings.push(RegistryAuditFinding {
                    code: "MONITOR_NO_PRIMARY".to_string(),
                    severity: AuditSeverity::Warning,
                    message_zh: "显示器拓扑中未标记主显示器，可能导致新窗口默认定位不确定"
                        .to_string(),
                });
            } else if primary_count > 1 {
                error_count += 1;
                findings.push(RegistryAuditFinding {
                    code: "MONITOR_MULTIPLE_PRIMARY".to_string(),
                    severity: AuditSeverity::Error,
                    message_zh: format!(
                        "显示器拓扑中存在 {} 台主显示器，主显示器必须唯一",
                        primary_count
                    ),
                });
            }

            let mon_list: Vec<&MonitorDescriptor> = self.monitors.values().collect();
            for i in 0..mon_list.len() {
                for j in (i + 1)..mon_list.len() {
                    let a = mon_list[i];
                    let b = mon_list[j];
                    if a.physical_bounds.overlap_area(b.physical_bounds) > 0 {
                        error_count += 1;
                        findings.push(RegistryAuditFinding {
                            code: "MONITOR_BOUNDS_OVERLAP".to_string(),
                            severity: AuditSeverity::Error,
                            message_zh: format!(
                                "显示器 {} 与 {} 的物理像素坐标存在重叠",
                                a.id, b.id
                            ),
                        });
                    }
                    let max_s = a.scale_milli.max(b.scale_milli);
                    let min_s = a.scale_milli.min(b.scale_milli);
                    if max_s >= min_s.saturating_mul(2) {
                        warning_count += 1;
                        findings.push(RegistryAuditFinding {
                            code: "MONITOR_EXTREME_DPI_RATIO".to_string(),
                            severity: AuditSeverity::Warning,
                            message_zh: format!(
                                "显示器 {}（{}%）与 {}（{}%）缩放倍率相差达到或超过两倍，建议开启跨屏迟滞平滑过渡",
                                a.id,
                                a.scale_milli / 10,
                                b.id,
                                b.scale_milli / 10
                            ),
                        });
                    }
                }
            }
        }

        RegistryAuditReport {
            findings,
            error_count,
            warning_count,
            registry_fingerprint_fnv1a64: self.fingerprint_fnv1a64(),
        }
    }

    fn collect_inheritance_chain(&self, theme_id: &str) -> Result<Vec<String>, RegistryError> {
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        let mut cursor = Some(theme_id.to_string());
        while let Some(current_id) = cursor {
            if !visited.insert(current_id.clone()) {
                chain.push(current_id);
                return Err(RegistryError::ThemeInheritanceCycle { chain });
            }
            if chain.len() >= MAX_INHERITANCE_DEPTH {
                return Err(RegistryError::ThemeInheritanceDepthExceeded {
                    theme_id: theme_id.to_string(),
                    limit: MAX_INHERITANCE_DEPTH,
                });
            }
            let layer =
                self.themes
                    .get(&current_id)
                    .ok_or_else(|| RegistryError::ThemeNotFound {
                        theme_id: current_id.clone(),
                    })?;
            chain.push(current_id);
            cursor = layer.parent_theme_id.clone();
        }
        Ok(chain)
    }

    fn resolve_token_value(
        &self,
        theme_id: &str,
        token_id: &str,
        merged_specs: &BTreeMap<String, ThemeTokenSpec>,
    ) -> Result<TokenValue, RegistryError> {
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        let mut current_id = token_id.to_string();
        let root_category = merged_specs
            .get(token_id)
            .ok_or_else(|| RegistryError::TokenNotFound {
                theme_id: theme_id.to_string(),
                token_id: token_id.to_string(),
            })?
            .category;

        loop {
            if !visited.insert(current_id.clone()) {
                chain.push(current_id);
                return Err(RegistryError::TokenAliasCycle { chain });
            }
            if chain.len() >= MAX_ALIAS_DEPTH {
                return Err(RegistryError::TokenAliasDepthExceeded {
                    token_id: token_id.to_string(),
                    limit: MAX_ALIAS_DEPTH,
                });
            }
            let spec =
                merged_specs
                    .get(&current_id)
                    .ok_or_else(|| RegistryError::TokenNotFound {
                        theme_id: theme_id.to_string(),
                        token_id: current_id.clone(),
                    })?;
            chain.push(current_id.clone());
            match &spec.value {
                TokenValue::Alias(next_id) => {
                    current_id = next_id.clone();
                }
                concrete => {
                    if !concrete.matches_category(root_category) {
                        let actual = concrete.inferred_category().unwrap_or(spec.category);
                        return Err(RegistryError::TokenCategoryMismatch {
                            token_id: token_id.to_string(),
                            required: root_category,
                            actual,
                        });
                    }
                    return Ok(concrete.clone());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
