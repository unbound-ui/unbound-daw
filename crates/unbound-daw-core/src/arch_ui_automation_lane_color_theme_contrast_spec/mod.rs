use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Srgb8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ColorVisionMode {
    Normal,
    Protanopia,
    Deuteranopia,
    Tritanopia,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ThemeKind {
    DarkStudio,
    LightDaylight,
    HighContrastDark,
    HighContrastLight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AutomationParameterKind {
    Volume,
    Pan,
    Mute,
    SendLevel,
    FilterCutoff,
    FilterResonance,
    PitchBend,
    Modulation,
    Expression,
    PluginCustom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LaneVisualState {
    Idle,
    Hover,
    Selected,
    Armed,
    Muted,
    Soloed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContrastLevel {
    Fail,
    AaLarge,
    AaNormal,
    AaaNormal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContrastTargetRole {
    CurveStroke,
    NodeHandle,
    LabelText,
    ValueBadgeText,
    GridLine,
    SelectionOutline,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneColorToken {
    pub curve: Srgb8,
    pub fill_alpha: f64,
    pub node_fill: Srgb8,
    pub node_border: Srgb8,
    pub label_text: Srgb8,
    pub value_badge_bg: Srgb8,
    pub value_badge_text: Srgb8,
    pub selection_outline: Srgb8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedLaneStyle {
    pub theme: ThemeKind,
    pub parameter: AutomationParameterKind,
    pub state: LaneVisualState,
    pub curve: Srgb8,
    pub effective_fill: Srgb8,
    pub fill_alpha: f64,
    pub node_fill: Srgb8,
    pub node_border: Srgb8,
    pub label_text: Srgb8,
    pub value_badge_bg: Srgb8,
    pub value_badge_text: Srgb8,
    pub selection_outline: Srgb8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationThemePalette {
    pub theme: ThemeKind,
    pub lane_bg: Srgb8,
    pub lane_alt_bg: Srgb8,
    pub grid_line: Srgb8,
    pub zero_line: Srgb8,
    pub tokens: BTreeMap<AutomationParameterKind, LaneColorToken>,
    pub state_alpha_boost: BTreeMap<LaneVisualState, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContrastAuditIssue {
    pub theme: ThemeKind,
    pub parameter: AutomationParameterKind,
    pub role: ContrastTargetRole,
    pub foreground: Srgb8,
    pub background: Srgb8,
    pub ratio: f64,
    pub required_ratio: f64,
    pub level: ContrastLevel,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContrastAuditReport {
    pub theme: ThemeKind,
    pub checked_pairs: usize,
    pub passed_pairs: usize,
    pub min_ratio: f64,
    pub issues: Vec<ContrastAuditIssue>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ContrastSpecError {
    InvalidHexFormat {
        input: String,
    },
    InvalidAlpha {
        value: f64,
    },
    InvalidBlendRatio {
        value: f64,
    },
    MissingParameterToken {
        theme: ThemeKind,
        parameter: AutomationParameterKind,
    },
    MissingStateBoost {
        theme: ThemeKind,
        state: LaneVisualState,
    },
    InvalidThreshold {
        min_ratio: f64,
    },
    DuplicateThemeRegistration {
        theme: ThemeKind,
    },
    ThemeNotFound {
        theme: ThemeKind,
    },
    PairwiseDistinguishabilityFailed {
        theme: ThemeKind,
        first: AutomationParameterKind,
        second: AutomationParameterKind,
        mode: ColorVisionMode,
        distance: f64,
        min_required: f64,
    },
}

impl fmt::Display for ContrastSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidHexFormat { input } => {
                write!(f, "无效的十六进制颜色格式：{input}")
            }
            Self::InvalidAlpha { value } => {
                write!(f, "无效的不透明度数值（需在 0.0 至 1.0 之间）：{value}")
            }
            Self::InvalidBlendRatio { value } => {
                write!(f, "无效的混色比例（需在 0.0 至 1.0 之间）：{value}")
            }
            Self::MissingParameterToken { theme, parameter } => {
                write!(
                    f,
                    "主题 {} 缺少自动化参数 {} 的配色令牌",
                    theme.label_zh(),
                    parameter.label_zh()
                )
            }
            Self::MissingStateBoost { theme, state } => {
                write!(
                    f,
                    "主题 {} 缺少泳道状态 {} 的透明增益配置",
                    theme.label_zh(),
                    state.label_zh()
                )
            }
            Self::InvalidThreshold { min_ratio } => {
                write!(f, "无效的对比度阈值（需在 1.0 至 21.0 之间）：{min_ratio}")
            }
            Self::DuplicateThemeRegistration { theme } => {
                write!(f, "主题 {} 已存在，禁止重复注册", theme.label_zh())
            }
            Self::ThemeNotFound { theme } => {
                write!(f, "未找到指定的配色主题：{}", theme.label_zh())
            }
            Self::PairwiseDistinguishabilityFailed {
                theme,
                first,
                second,
                mode,
                distance,
                min_required,
            } => {
                write!(
                    f,
                    "主题 {} 在视觉模式 {} 下，参数 {} 与 {} 的色差距离 {:.2} 低于最小要求 {:.2}",
                    theme.label_zh(),
                    mode.label_zh(),
                    first.label_zh(),
                    second.label_zh(),
                    distance,
                    min_required
                )
            }
        }
    }
}

impl Error for ContrastSpecError {}

fn srgb_channel_to_linear(c: u8) -> f64 {
    let v = f64::from(c) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_channel_to_srgb(v: f64) -> u8 {
    let clamped = v.clamp(0.0, 1.0);
    let srgb = if clamped <= 0.003_130_8 {
        clamped * 12.92
    } else {
        1.055 * clamped.powf(1.0 / 2.4) - 0.055
    };
    (srgb * 255.0).round().clamp(0.0, 255.0) as u8
}

impl Srgb8 {
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_hex(hex: &str) -> Result<Self, ContrastSpecError> {
        let trimmed = hex.trim();
        let body = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if body.len() != 6 || !body.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(ContrastSpecError::InvalidHexFormat {
                input: hex.to_string(),
            });
        }
        let r = u8::from_str_radix(&body[0..2], 16).map_err(|_| {
            ContrastSpecError::InvalidHexFormat {
                input: hex.to_string(),
            }
        })?;
        let g = u8::from_str_radix(&body[2..4], 16).map_err(|_| {
            ContrastSpecError::InvalidHexFormat {
                input: hex.to_string(),
            }
        })?;
        let b = u8::from_str_radix(&body[4..6], 16).map_err(|_| {
            ContrastSpecError::InvalidHexFormat {
                input: hex.to_string(),
            }
        })?;
        Ok(Self { r, g, b })
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn relative_luminance(self) -> f64 {
        let r = srgb_channel_to_linear(self.r);
        let g = srgb_channel_to_linear(self.g);
        let b = srgb_channel_to_linear(self.b);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    pub fn contrast_ratio(self, other: Self) -> f64 {
        let l1 = self.relative_luminance();
        let l2 = other.relative_luminance();
        let (bright, dark) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (bright + 0.05) / (dark + 0.05)
    }

    pub fn blend_over(self, background: Self, alpha: f64) -> Result<Self, ContrastSpecError> {
        if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
            return Err(ContrastSpecError::InvalidAlpha { value: alpha });
        }
        let inv = 1.0 - alpha;
        let r = linear_channel_to_srgb(
            srgb_channel_to_linear(self.r) * alpha + srgb_channel_to_linear(background.r) * inv,
        );
        let g = linear_channel_to_srgb(
            srgb_channel_to_linear(self.g) * alpha + srgb_channel_to_linear(background.g) * inv,
        );
        let b = linear_channel_to_srgb(
            srgb_channel_to_linear(self.b) * alpha + srgb_channel_to_linear(background.b) * inv,
        );
        Ok(Self { r, g, b })
    }

    pub fn adjust_toward(self, target: Self, ratio: f64) -> Result<Self, ContrastSpecError> {
        if !ratio.is_finite() || !(0.0..=1.0).contains(&ratio) {
            return Err(ContrastSpecError::InvalidBlendRatio { value: ratio });
        }
        let inv = 1.0 - ratio;
        let r = linear_channel_to_srgb(
            srgb_channel_to_linear(self.r) * inv + srgb_channel_to_linear(target.r) * ratio,
        );
        let g = linear_channel_to_srgb(
            srgb_channel_to_linear(self.g) * inv + srgb_channel_to_linear(target.g) * ratio,
        );
        let b = linear_channel_to_srgb(
            srgb_channel_to_linear(self.b) * inv + srgb_channel_to_linear(target.b) * ratio,
        );
        Ok(Self { r, g, b })
    }

    pub fn simulate_color_vision(self, mode: ColorVisionMode) -> Self {
        if mode == ColorVisionMode::Normal {
            return self;
        }
        let r = srgb_channel_to_linear(self.r);
        let g = srgb_channel_to_linear(self.g);
        let b = srgb_channel_to_linear(self.b);
        let (nr, ng, nb) = match mode {
            ColorVisionMode::Normal => (r, g, b),
            ColorVisionMode::Protanopia => (
                0.566_67 * r + 0.433_33 * g,
                0.558_33 * r + 0.441_67 * g,
                0.241_67 * g + 0.758_33 * b,
            ),
            ColorVisionMode::Deuteranopia => (
                0.625 * r + 0.375 * g,
                0.700 * r + 0.300 * g,
                0.300 * g + 0.700 * b,
            ),
            ColorVisionMode::Tritanopia => (
                0.950 * r + 0.050 * g,
                0.433_33 * g + 0.566_67 * b,
                0.475 * g + 0.525 * b,
            ),
        };
        Self {
            r: linear_channel_to_srgb(nr),
            g: linear_channel_to_srgb(ng),
            b: linear_channel_to_srgb(nb),
        }
    }

    pub fn perceptual_distance(self, other: Self) -> f64 {
        let rmean = (f64::from(self.r) + f64::from(other.r)) * 0.5;
        let dr = f64::from(self.r) - f64::from(other.r);
        let dg = f64::from(self.g) - f64::from(other.g);
        let db = f64::from(self.b) - f64::from(other.b);
        let wr = 2.0 + rmean / 256.0;
        let wg = 4.0;
        let wb = 2.0 + (255.0 - rmean) / 256.0;
        (wr * dr * dr + wg * dg * dg + wb * db * db).sqrt()
    }
}

impl ColorVisionMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常色觉",
            Self::Protanopia => "红色盲模拟",
            Self::Deuteranopia => "绿色盲模拟",
            Self::Tritanopia => "蓝色盲模拟",
        }
    }
}

impl ThemeKind {
    pub fn all() -> Vec<Self> {
        vec![
            Self::DarkStudio,
            Self::LightDaylight,
            Self::HighContrastDark,
            Self::HighContrastLight,
        ]
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DarkStudio => "暗色录音棚",
            Self::LightDaylight => "亮色日光",
            Self::HighContrastDark => "高对比度暗色",
            Self::HighContrastLight => "高对比度亮色",
        }
    }

    pub fn is_high_contrast(self) -> bool {
        matches!(self, Self::HighContrastDark | Self::HighContrastLight)
    }
}

impl AutomationParameterKind {
    pub fn all() -> Vec<Self> {
        vec![
            Self::Volume,
            Self::Pan,
            Self::Mute,
            Self::SendLevel,
            Self::FilterCutoff,
            Self::FilterResonance,
            Self::PitchBend,
            Self::Modulation,
            Self::Expression,
            Self::PluginCustom,
        ]
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Volume => "音量",
            Self::Pan => "声像",
            Self::Mute => "静音",
            Self::SendLevel => "发送电平",
            Self::FilterCutoff => "滤波截止",
            Self::FilterResonance => "滤波共鸣",
            Self::PitchBend => "弯音",
            Self::Modulation => "调制",
            Self::Expression => "表情",
            Self::PluginCustom => "插件自定义",
        }
    }
}

impl LaneVisualState {
    pub fn all() -> Vec<Self> {
        vec![
            Self::Idle,
            Self::Hover,
            Self::Selected,
            Self::Armed,
            Self::Muted,
            Self::Soloed,
        ]
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "常规",
            Self::Hover => "悬停",
            Self::Selected => "选中",
            Self::Armed => "预备录音",
            Self::Muted => "静音",
            Self::Soloed => "独奏",
        }
    }
}

impl ContrastLevel {
    pub fn classify(ratio: f64) -> Self {
        if ratio >= 7.0 {
            Self::AaaNormal
        } else if ratio >= 4.5 {
            Self::AaNormal
        } else if ratio >= 3.0 {
            Self::AaLarge
        } else {
            Self::Fail
        }
    }
}

impl ContrastTargetRole {
    pub fn required_ratio(self, require_aaa: bool, high_contrast: bool) -> f64 {
        match self {
            Self::LabelText | Self::ValueBadgeText => {
                if require_aaa || high_contrast {
                    7.0
                } else {
                    4.5
                }
            }
            Self::CurveStroke | Self::NodeHandle | Self::SelectionOutline => {
                if require_aaa || high_contrast {
                    4.5
                } else {
                    3.0
                }
            }
            Self::GridLine => {
                if high_contrast {
                    3.0
                } else {
                    1.2
                }
            }
        }
    }
}

impl ContrastAuditReport {
    pub fn is_compliant(&self) -> bool {
        self.issues.is_empty()
    }
}

pub fn remediate_color(
    foreground: Srgb8,
    background: Srgb8,
    target_ratio: f64,
) -> Result<Srgb8, ContrastSpecError> {
    if !target_ratio.is_finite() || !(1.0..=21.0).contains(&target_ratio) {
        return Err(ContrastSpecError::InvalidThreshold {
            min_ratio: target_ratio,
        });
    }
    if foreground.contrast_ratio(background) >= target_ratio {
        return Ok(foreground);
    }
    let white = Srgb8::new(255, 255, 255);
    let black = Srgb8::new(0, 0, 0);
    let white_cand = search_toward(foreground, background, white, target_ratio)?;
    let black_cand = search_toward(foreground, background, black, target_ratio)?;
    match (white_cand, black_cand) {
        (Some(wc), Some(bc)) => {
            if wc.1 <= bc.1 {
                Ok(wc.0)
            } else {
                Ok(bc.0)
            }
        }
        (Some(wc), None) => Ok(wc.0),
        (None, Some(bc)) => Ok(bc.0),
        (None, None) => {
            if white.contrast_ratio(background) >= black.contrast_ratio(background) {
                Ok(white)
            } else {
                Ok(black)
            }
        }
    }
}

fn search_toward(
    foreground: Srgb8,
    background: Srgb8,
    target: Srgb8,
    target_ratio: f64,
) -> Result<Option<(Srgb8, f64)>, ContrastSpecError> {
    if target.contrast_ratio(background) < target_ratio {
        return Ok(None);
    }
    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    let mut best = target;
    let mut best_step = 1.0_f64;
    for _ in 0..24 {
        let mid = (lo + hi) * 0.5;
        let candidate = foreground.adjust_toward(target, mid)?;
        if candidate.contrast_ratio(background) >= target_ratio {
            best = candidate;
            best_step = mid;
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Ok(Some((best, best_step)))
}

fn default_state_boosts() -> BTreeMap<LaneVisualState, f64> {
    let mut map = BTreeMap::new();
    map.insert(LaneVisualState::Idle, 0.14);
    map.insert(LaneVisualState::Hover, 0.22);
    map.insert(LaneVisualState::Selected, 0.28);
    map.insert(LaneVisualState::Armed, 0.32);
    map.insert(LaneVisualState::Muted, 0.08);
    map.insert(LaneVisualState::Soloed, 0.30);
    map
}

fn build_token(
    curve: Srgb8,
    fill_alpha: f64,
    label_text: Srgb8,
    value_badge_bg: Srgb8,
    value_badge_text: Srgb8,
    selection_outline: Srgb8,
    node_border: Srgb8,
) -> LaneColorToken {
    LaneColorToken {
        curve,
        fill_alpha,
        node_fill: curve,
        node_border,
        label_text,
        value_badge_bg,
        value_badge_text,
        selection_outline,
    }
}

fn build_dark_palette(theme: ThemeKind) -> AutomationThemePalette {
    let high = theme.is_high_contrast();
    let lane_bg = if high {
        Srgb8::new(8, 10, 14)
    } else {
        Srgb8::new(20, 23, 29)
    };
    let lane_alt_bg = if high {
        Srgb8::new(14, 17, 23)
    } else {
        Srgb8::new(26, 30, 38)
    };
    let grid_line = if high {
        Srgb8::new(98, 108, 126)
    } else {
        Srgb8::new(48, 55, 68)
    };
    let zero_line = if high {
        Srgb8::new(150, 162, 184)
    } else {
        Srgb8::new(78, 88, 108)
    };
    let label_text = if high {
        Srgb8::new(248, 250, 252)
    } else {
        Srgb8::new(230, 235, 242)
    };
    let badge_bg = if high {
        Srgb8::new(24, 28, 38)
    } else {
        Srgb8::new(34, 40, 52)
    };
    let badge_text = if high {
        Srgb8::new(255, 255, 255)
    } else {
        Srgb8::new(240, 244, 250)
    };
    let selection = if high {
        Srgb8::new(255, 230, 0)
    } else {
        Srgb8::new(125, 211, 252)
    };
    let node_border = Srgb8::new(255, 255, 255);
    let fill_alpha = if high { 0.20 } else { 0.14 };

    let mut tokens = BTreeMap::new();
    let entries = [
        (AutomationParameterKind::Volume, Srgb8::new(96, 200, 255)),
        (AutomationParameterKind::Pan, Srgb8::new(255, 196, 77)),
        (AutomationParameterKind::Mute, Srgb8::new(255, 118, 118)),
        (
            AutomationParameterKind::SendLevel,
            Srgb8::new(112, 230, 178),
        ),
        (
            AutomationParameterKind::FilterCutoff,
            Srgb8::new(196, 160, 255),
        ),
        (
            AutomationParameterKind::FilterResonance,
            Srgb8::new(255, 148, 212),
        ),
        (AutomationParameterKind::PitchBend, Srgb8::new(255, 164, 96)),
        (
            AutomationParameterKind::Modulation,
            Srgb8::new(110, 224, 230),
        ),
        (
            AutomationParameterKind::Expression,
            Srgb8::new(208, 226, 98),
        ),
        (
            AutomationParameterKind::PluginCustom,
            Srgb8::new(212, 220, 234),
        ),
    ];
    for (param, curve) in entries {
        tokens.insert(
            param,
            build_token(
                curve,
                fill_alpha,
                label_text,
                badge_bg,
                badge_text,
                selection,
                node_border,
            ),
        );
    }

    AutomationThemePalette {
        theme,
        lane_bg,
        lane_alt_bg,
        grid_line,
        zero_line,
        tokens,
        state_alpha_boost: default_state_boosts(),
    }
}

fn build_light_palette(theme: ThemeKind) -> AutomationThemePalette {
    let high = theme.is_high_contrast();
    let lane_bg = if high {
        Srgb8::new(255, 255, 255)
    } else {
        Srgb8::new(246, 248, 251)
    };
    let lane_alt_bg = if high {
        Srgb8::new(244, 246, 250)
    } else {
        Srgb8::new(238, 242, 248)
    };
    let grid_line = if high {
        Srgb8::new(118, 128, 145)
    } else {
        Srgb8::new(206, 214, 226)
    };
    let zero_line = if high {
        Srgb8::new(72, 82, 98)
    } else {
        Srgb8::new(164, 174, 192)
    };
    let label_text = if high {
        Srgb8::new(10, 12, 16)
    } else {
        Srgb8::new(28, 34, 44)
    };
    let badge_bg = if high {
        Srgb8::new(235, 240, 248)
    } else {
        Srgb8::new(224, 232, 242)
    };
    let badge_text = if high {
        Srgb8::new(0, 0, 0)
    } else {
        Srgb8::new(18, 24, 34)
    };
    let selection = if high {
        Srgb8::new(0, 62, 168)
    } else {
        Srgb8::new(12, 82, 178)
    };
    let node_border = Srgb8::new(12, 16, 22);
    let fill_alpha = if high { 0.18 } else { 0.14 };

    let mut tokens = BTreeMap::new();
    let entries = [
        (AutomationParameterKind::Volume, Srgb8::new(8, 92, 166)),
        (AutomationParameterKind::Pan, Srgb8::new(146, 76, 0)),
        (AutomationParameterKind::Mute, Srgb8::new(172, 26, 36)),
        (AutomationParameterKind::SendLevel, Srgb8::new(12, 114, 72)),
        (
            AutomationParameterKind::FilterCutoff,
            Srgb8::new(98, 46, 168),
        ),
        (
            AutomationParameterKind::FilterResonance,
            Srgb8::new(152, 24, 102),
        ),
        (AutomationParameterKind::PitchBend, Srgb8::new(156, 62, 8)),
        (AutomationParameterKind::Modulation, Srgb8::new(8, 106, 118)),
        (AutomationParameterKind::Expression, Srgb8::new(82, 102, 0)),
        (
            AutomationParameterKind::PluginCustom,
            Srgb8::new(62, 74, 92),
        ),
    ];
    for (param, curve) in entries {
        tokens.insert(
            param,
            build_token(
                curve,
                fill_alpha,
                label_text,
                badge_bg,
                badge_text,
                selection,
                node_border,
            ),
        );
    }

    AutomationThemePalette {
        theme,
        lane_bg,
        lane_alt_bg,
        grid_line,
        zero_line,
        tokens,
        state_alpha_boost: default_state_boosts(),
    }
}

#[derive(Debug, Clone)]
pub struct ThemeRegistry {
    palettes: BTreeMap<ThemeKind, AutomationThemePalette>,
    default_theme: ThemeKind,
}

impl ThemeRegistry {
    pub fn with_builtin_themes() -> Self {
        let mut palettes = BTreeMap::new();
        palettes.insert(
            ThemeKind::DarkStudio,
            build_dark_palette(ThemeKind::DarkStudio),
        );
        palettes.insert(
            ThemeKind::LightDaylight,
            build_light_palette(ThemeKind::LightDaylight),
        );
        palettes.insert(
            ThemeKind::HighContrastDark,
            build_dark_palette(ThemeKind::HighContrastDark),
        );
        palettes.insert(
            ThemeKind::HighContrastLight,
            build_light_palette(ThemeKind::HighContrastLight),
        );
        Self {
            palettes,
            default_theme: ThemeKind::DarkStudio,
        }
    }

    pub fn default_theme(&self) -> ThemeKind {
        self.default_theme
    }

    pub fn register(&mut self, palette: AutomationThemePalette) -> Result<(), ContrastSpecError> {
        if self.palettes.contains_key(&palette.theme) {
            return Err(ContrastSpecError::DuplicateThemeRegistration {
                theme: palette.theme,
            });
        }
        self.palettes.insert(palette.theme, palette);
        Ok(())
    }

    pub fn get(&self, theme: ThemeKind) -> Result<&AutomationThemePalette, ContrastSpecError> {
        self.palettes
            .get(&theme)
            .ok_or(ContrastSpecError::ThemeNotFound { theme })
    }

    pub fn resolve_effective_token(
        &self,
        theme: ThemeKind,
        parameter: AutomationParameterKind,
        state: LaneVisualState,
    ) -> Result<ResolvedLaneStyle, ContrastSpecError> {
        let palette = self.get(theme)?;
        let token = palette
            .tokens
            .get(&parameter)
            .ok_or(ContrastSpecError::MissingParameterToken { theme, parameter })?;
        let boost = palette
            .state_alpha_boost
            .get(&state)
            .copied()
            .ok_or(ContrastSpecError::MissingStateBoost { theme, state })?;
        let fill_alpha = (token.fill_alpha + boost).clamp(0.0, 1.0);
        let curve = if state == LaneVisualState::Muted {
            token.curve.adjust_toward(palette.lane_bg, 0.35)?
        } else {
            token.curve
        };
        let effective_fill = curve.blend_over(palette.lane_bg, fill_alpha)?;
        Ok(ResolvedLaneStyle {
            theme,
            parameter,
            state,
            curve,
            effective_fill,
            fill_alpha,
            node_fill: curve,
            node_border: token.node_border,
            label_text: token.label_text,
            value_badge_bg: token.value_badge_bg,
            value_badge_text: token.value_badge_text,
            selection_outline: token.selection_outline,
        })
    }

    pub fn audit_theme(
        &self,
        theme: ThemeKind,
        require_aaa: bool,
    ) -> Result<ContrastAuditReport, ContrastSpecError> {
        let palette = self.get(theme)?;
        let high_contrast = theme.is_high_contrast();
        let mut checked_pairs = 0_usize;
        let mut passed_pairs = 0_usize;
        let mut min_ratio = 21.0_f64;
        let mut issues = Vec::new();

        let grid_req = ContrastTargetRole::GridLine.required_ratio(require_aaa, high_contrast);
        let grid_ratio = palette.grid_line.contrast_ratio(palette.lane_bg);
        checked_pairs += 1;
        if grid_ratio < min_ratio {
            min_ratio = grid_ratio;
        }
        if grid_ratio >= grid_req {
            passed_pairs += 1;
        } else {
            issues.push(ContrastAuditIssue {
                theme,
                parameter: AutomationParameterKind::Volume,
                role: ContrastTargetRole::GridLine,
                foreground: palette.grid_line,
                background: palette.lane_bg,
                ratio: grid_ratio,
                required_ratio: grid_req,
                level: ContrastLevel::classify(grid_ratio),
            });
        }

        for param in AutomationParameterKind::all() {
            let token =
                palette
                    .tokens
                    .get(&param)
                    .ok_or(ContrastSpecError::MissingParameterToken {
                        theme,
                        parameter: param,
                    })?;
            let checks = [
                (
                    ContrastTargetRole::CurveStroke,
                    token.curve,
                    palette.lane_bg,
                ),
                (
                    ContrastTargetRole::CurveStroke,
                    token.curve,
                    palette.lane_alt_bg,
                ),
                (
                    ContrastTargetRole::NodeHandle,
                    token.node_fill,
                    palette.lane_bg,
                ),
                (
                    ContrastTargetRole::LabelText,
                    token.label_text,
                    palette.lane_bg,
                ),
                (
                    ContrastTargetRole::ValueBadgeText,
                    token.value_badge_text,
                    token.value_badge_bg,
                ),
                (
                    ContrastTargetRole::SelectionOutline,
                    token.selection_outline,
                    palette.lane_bg,
                ),
            ];
            for (role, fg, bg) in checks {
                let req = role.required_ratio(require_aaa, high_contrast);
                let ratio = fg.contrast_ratio(bg);
                checked_pairs += 1;
                if ratio < min_ratio {
                    min_ratio = ratio;
                }
                if ratio >= req {
                    passed_pairs += 1;
                } else {
                    issues.push(ContrastAuditIssue {
                        theme,
                        parameter: param,
                        role,
                        foreground: fg,
                        background: bg,
                        ratio,
                        required_ratio: req,
                        level: ContrastLevel::classify(ratio),
                    });
                }
            }
        }

        Ok(ContrastAuditReport {
            theme,
            checked_pairs,
            passed_pairs,
            min_ratio,
            issues,
        })
    }

    pub fn audit_all(&self, require_aaa: bool) -> BTreeMap<ThemeKind, ContrastAuditReport> {
        let mut results = BTreeMap::new();
        for &theme in self.palettes.keys() {
            if let Ok(report) = self.audit_theme(theme, require_aaa) {
                results.insert(theme, report);
            }
        }
        results
    }

    pub fn audit_color_vision_distinguishability(
        &self,
        theme: ThemeKind,
        mode: ColorVisionMode,
        min_distance: f64,
    ) -> Result<(), ContrastSpecError> {
        let palette = self.get(theme)?;
        let params = AutomationParameterKind::all();
        for i in 0..params.len() {
            let p1 = params[i];
            let t1 = palette
                .tokens
                .get(&p1)
                .ok_or(ContrastSpecError::MissingParameterToken {
                    theme,
                    parameter: p1,
                })?;
            let c1 = t1.curve.simulate_color_vision(mode);
            for &p2 in &params[(i + 1)..] {
                let t2 =
                    palette
                        .tokens
                        .get(&p2)
                        .ok_or(ContrastSpecError::MissingParameterToken {
                            theme,
                            parameter: p2,
                        })?;
                let c2 = t2.curve.simulate_color_vision(mode);
                let dist = c1.perceptual_distance(c2);
                if dist < min_distance {
                    return Err(ContrastSpecError::PairwiseDistinguishabilityFailed {
                        theme,
                        first: p1,
                        second: p2,
                        mode,
                        distance: dist,
                        min_required: min_distance,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn validate_all_defaults(&self) -> Result<Vec<ContrastAuditReport>, ContrastSpecError> {
        let mut reports = Vec::new();
        for theme in ThemeKind::all() {
            let report = self.audit_theme(theme, false)?;
            reports.push(report);
        }
        Ok(reports)
    }
}

#[cfg(test)]
mod tests;
