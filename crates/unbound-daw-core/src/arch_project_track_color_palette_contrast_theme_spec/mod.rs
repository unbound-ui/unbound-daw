use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteSpecError {
    InvalidHexFormat(String),
    EmptyIdentifier(String),
    InvalidThemeSurface(String),
    MissingRoleDefault(String),
    InvalidContrastTarget(String),
    InvalidPaletteEntry(String),
    DuplicateSlotId(String),
    IncompatibleAlpha(String),
}

impl fmt::Display for PaletteSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidHexFormat(val) => {
                write!(f, "无效的十六进制颜色格式：{}", val)
            }
            Self::EmptyIdentifier(field) => {
                write!(f, "标识符字段不能为空：{}", field)
            }
            Self::InvalidThemeSurface(msg) => {
                write!(f, "主题表面配置无效：{}", msg)
            }
            Self::MissingRoleDefault(role) => {
                write!(f, "调色板缺少轨道角色的默认映射：{}", role)
            }
            Self::InvalidContrastTarget(msg) => {
                write!(f, "对比度目标参数无效：{}", msg)
            }
            Self::InvalidPaletteEntry(msg) => {
                write!(f, "调色板条目无效：{}", msg)
            }
            Self::DuplicateSlotId(slot) => {
                write!(f, "调色板槽位标识符重复：{}", slot)
            }
            Self::IncompatibleAlpha(msg) => {
                write!(f, "透明度参数超出有效范围：{}", msg)
            }
        }
    }
}

impl std::error::Error for PaletteSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RgbColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl RgbColor {
    pub fn new(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }

    pub fn from_hex_str(input: &str) -> Result<Self, PaletteSpecError> {
        let trimmed = input.trim();
        let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(PaletteSpecError::InvalidHexFormat(trimmed.to_string()));
        }
        let red = u8::from_str_radix(&hex[0..2], 16)
            .map_err(|_| PaletteSpecError::InvalidHexFormat(trimmed.to_string()))?;
        let green = u8::from_str_radix(&hex[2..4], 16)
            .map_err(|_| PaletteSpecError::InvalidHexFormat(trimmed.to_string()))?;
        let blue = u8::from_str_radix(&hex[4..6], 16)
            .map_err(|_| PaletteSpecError::InvalidHexFormat(trimmed.to_string()))?;
        Ok(Self { red, green, blue })
    }

    pub fn to_hex_string(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.red, self.green, self.blue)
    }

    pub fn relative_luminance(self) -> f64 {
        let r = srgb_channel_to_linear(self.red);
        let g = srgb_channel_to_linear(self.green);
        let b = srgb_channel_to_linear(self.blue);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    pub fn contrast_ratio(self, other: Self) -> f64 {
        let lum_a = self.relative_luminance();
        let lum_b = other.relative_luminance();
        let lighter = if lum_a >= lum_b { lum_a } else { lum_b };
        let darker = if lum_a < lum_b { lum_a } else { lum_b };
        (lighter + 0.05) / (darker + 0.05)
    }

    pub fn blend_over(self, background: Self, alpha: f64) -> Result<Self, PaletteSpecError> {
        if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
            return Err(PaletteSpecError::IncompatibleAlpha(format!(
                "要求 0.0 至 1.0，实际为 {}",
                alpha
            )));
        }
        let inv = 1.0 - alpha;
        let r = (f64::from(self.red) * alpha + f64::from(background.red) * inv).round();
        let g = (f64::from(self.green) * alpha + f64::from(background.green) * inv).round();
        let b = (f64::from(self.blue) * alpha + f64::from(background.blue) * inv).round();
        Ok(Self {
            red: clamp_to_u8(r),
            green: clamp_to_u8(g),
            blue: clamp_to_u8(b),
        })
    }

    pub fn distance_sq(self, other: Self) -> u32 {
        let dr = i32::from(self.red) - i32::from(other.red);
        let dg = i32::from(self.green) - i32::from(other.green);
        let db = i32::from(self.blue) - i32::from(other.blue);
        (dr * dr + dg * dg + db * db) as u32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RgbaColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
}

impl RgbaColor {
    pub fn new(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    pub fn to_rgb(self) -> RgbColor {
        RgbColor::new(self.red, self.green, self.blue)
    }

    pub fn composite_over(self, background: RgbColor) -> RgbColor {
        let factor = f64::from(self.alpha) / 255.0;
        let inv = 1.0 - factor;
        let r = (f64::from(self.red) * factor + f64::from(background.red) * inv).round();
        let g = (f64::from(self.green) * factor + f64::from(background.green) * inv).round();
        let b = (f64::from(self.blue) * factor + f64::from(background.blue) * inv).round();
        RgbColor::new(clamp_to_u8(r), clamp_to_u8(g), clamp_to_u8(b))
    }
}

fn clamp_to_u8(value: f64) -> u8 {
    if value <= 0.0 {
        0
    } else if value >= 255.0 {
        255
    } else {
        value as u8
    }
}

fn srgb_channel_to_linear(channel: u8) -> f64 {
    let normalized = f64::from(channel) / 255.0;
    if normalized <= 0.04045 {
        normalized / 12.92
    } else {
        ((normalized + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb_channel(linear: f64) -> u8 {
    let clamped = if linear <= 0.0 {
        0.0
    } else if linear >= 1.0 {
        1.0
    } else {
        linear
    };
    let srgb = if clamped <= 0.0031308 {
        clamped * 12.92
    } else {
        1.055 * clamped.powf(1.0 / 2.4) - 0.055
    };
    clamp_to_u8((srgb * 255.0).round())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ColorVisionMode {
    Normal,
    Protanopia,
    Deuteranopia,
    Tritanopia,
    Achromatopsia,
}

impl ColorVisionMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常色觉",
            Self::Protanopia => "红色盲",
            Self::Deuteranopia => "绿色盲",
            Self::Tritanopia => "蓝色盲",
            Self::Achromatopsia => "全色盲",
        }
    }
}

pub fn simulate_color_vision(color: RgbColor, mode: ColorVisionMode) -> RgbColor {
    if mode == ColorVisionMode::Normal {
        return color;
    }
    let r = srgb_channel_to_linear(color.red);
    let g = srgb_channel_to_linear(color.green);
    let b = srgb_channel_to_linear(color.blue);
    let (nr, ng, nb) = match mode {
        ColorVisionMode::Normal => (r, g, b),
        ColorVisionMode::Protanopia => (
            0.152286 * r + 1.052583 * g - 0.204868 * b,
            0.114503 * r + 0.786281 * g + 0.099216 * b,
            -0.003882 * r - 0.048116 * g + 1.051998 * b,
        ),
        ColorVisionMode::Deuteranopia => (
            0.367322 * r + 0.860646 * g - 0.227968 * b,
            0.280085 * r + 0.672501 * g + 0.047413 * b,
            -0.011820 * r + 0.042940 * g + 0.968881 * b,
        ),
        ColorVisionMode::Tritanopia => (
            1.255528 * r - 0.076749 * g - 0.178779 * b,
            -0.078411 * r + 0.930809 * g + 0.147602 * b,
            0.004733 * r + 0.691367 * g + 0.303900 * b,
        ),
        ColorVisionMode::Achromatopsia => {
            let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            (y, y, y)
        }
    };
    RgbColor::new(
        linear_to_srgb_channel(nr),
        linear_to_srgb_channel(ng),
        linear_to_srgb_channel(nb),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContrastLevel {
    AaLarge,
    AaNormal,
    AaaLarge,
    AaaNormal,
}

impl ContrastLevel {
    pub fn min_ratio(self) -> f64 {
        match self {
            Self::AaLarge => 3.0,
            Self::AaNormal => 4.5,
            Self::AaaLarge => 4.5,
            Self::AaaNormal => 7.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AaLarge => "AA 大字号 (3.0:1)",
            Self::AaNormal => "AA 正文 (4.5:1)",
            Self::AaaLarge => "AAA 大字号 (4.5:1)",
            Self::AaaNormal => "AAA 正文 (7.0:1)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContrastEvaluation {
    pub ratio: f64,
    pub passes_aa_large: bool,
    pub passes_aa_normal: bool,
    pub passes_aaa_normal: bool,
}

pub fn evaluate_contrast(foreground: RgbColor, background: RgbColor) -> ContrastEvaluation {
    let ratio = foreground.contrast_ratio(background);
    ContrastEvaluation {
        ratio,
        passes_aa_large: ratio >= ContrastLevel::AaLarge.min_ratio(),
        passes_aa_normal: ratio >= ContrastLevel::AaNormal.min_ratio(),
        passes_aaa_normal: ratio >= ContrastLevel::AaaNormal.min_ratio(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContrastAdaptationResult {
    pub original: RgbColor,
    pub adapted: RgbColor,
    pub achieved_ratio: f64,
    pub was_adjusted: bool,
    pub meets_target: bool,
}

pub fn best_foreground_for_background(
    background: RgbColor,
    light_candidate: RgbColor,
    dark_candidate: RgbColor,
) -> RgbColor {
    let light_ratio = light_candidate.contrast_ratio(background);
    let dark_ratio = dark_candidate.contrast_ratio(background);
    if light_ratio >= dark_ratio {
        light_candidate
    } else {
        dark_candidate
    }
}

fn mix_toward(source: RgbColor, target: RgbColor, t: f64) -> RgbColor {
    let inv = 1.0 - t;
    let r = (f64::from(source.red) * inv + f64::from(target.red) * t).round();
    let g = (f64::from(source.green) * inv + f64::from(target.green) * t).round();
    let b = (f64::from(source.blue) * inv + f64::from(target.blue) * t).round();
    RgbColor::new(clamp_to_u8(r), clamp_to_u8(g), clamp_to_u8(b))
}

fn search_toward_target(
    color: RgbColor,
    background: RgbColor,
    target_pole: RgbColor,
    target_ratio: f64,
) -> (RgbColor, f64) {
    let pole_ratio = target_pole.contrast_ratio(background);
    if pole_ratio < target_ratio {
        return (target_pole, pole_ratio);
    }
    let mut low = 0.0_f64;
    let mut high = 1.0_f64;
    let mut best = target_pole;
    let mut best_ratio = pole_ratio;
    for _ in 0..24 {
        let mid = (low + high) * 0.5;
        let candidate = mix_toward(color, target_pole, mid);
        let ratio = candidate.contrast_ratio(background);
        if ratio >= target_ratio {
            best = candidate;
            best_ratio = ratio;
            high = mid;
        } else {
            low = mid;
        }
    }
    (best, best_ratio)
}

pub fn adapt_color_for_contrast(
    color: RgbColor,
    background: RgbColor,
    target_ratio: f64,
) -> Result<ContrastAdaptationResult, PaletteSpecError> {
    if !target_ratio.is_finite() || !(1.0..=21.0).contains(&target_ratio) {
        return Err(PaletteSpecError::InvalidContrastTarget(format!(
            "对比度目标必须在 1.0 至 21.0 之间，实际为 {}",
            target_ratio
        )));
    }
    let initial_ratio = color.contrast_ratio(background);
    if initial_ratio >= target_ratio {
        return Ok(ContrastAdaptationResult {
            original: color,
            adapted: color,
            achieved_ratio: initial_ratio,
            was_adjusted: false,
            meets_target: true,
        });
    }
    let white = RgbColor::new(255, 255, 255);
    let black = RgbColor::new(0, 0, 0);
    let (light_cand, light_ratio) = search_toward_target(color, background, white, target_ratio);
    let (dark_cand, dark_ratio) = search_toward_target(color, background, black, target_ratio);
    let light_ok = light_ratio >= target_ratio;
    let dark_ok = dark_ratio >= target_ratio;
    let (adapted, achieved_ratio) = if light_ok && !dark_ok {
        (light_cand, light_ratio)
    } else if dark_ok && !light_ok {
        (dark_cand, dark_ratio)
    } else if light_ok && dark_ok {
        if color.distance_sq(light_cand) <= color.distance_sq(dark_cand) {
            (light_cand, light_ratio)
        } else {
            (dark_cand, dark_ratio)
        }
    } else if light_ratio >= dark_ratio {
        (light_cand, light_ratio)
    } else {
        (dark_cand, dark_ratio)
    };
    Ok(ContrastAdaptationResult {
        original: color,
        adapted,
        achieved_ratio,
        was_adjusted: adapted != color,
        meets_target: achieved_ratio >= target_ratio,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ThemePolarity {
    Dark,
    Light,
    HighContrastDark,
    HighContrastLight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SurfaceRole {
    TrackHeader,
    TrackLane,
    ClipBackground,
    WaveformForeground,
    LabelText,
    SelectionBorder,
    MutedOverlay,
}

impl SurfaceRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TrackHeader => "轨道头",
            Self::TrackLane => "轨道泳道",
            Self::ClipBackground => "片段背景",
            Self::WaveformForeground => "波形前景",
            Self::LabelText => "标签文字",
            Self::SelectionBorder => "选中边框",
            Self::MutedOverlay => "静音遮罩",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeSpec {
    pub theme_id: String,
    pub display_name: String,
    pub polarity: ThemePolarity,
    pub surfaces: BTreeMap<SurfaceRole, RgbColor>,
    pub default_light_text: RgbColor,
    pub default_dark_text: RgbColor,
    pub min_text_contrast: ContrastLevel,
    pub min_ui_contrast: ContrastLevel,
}

impl ThemeSpec {
    pub fn default_dark() -> Self {
        let mut surfaces = BTreeMap::new();
        surfaces.insert(SurfaceRole::TrackHeader, RgbColor::new(34, 38, 46));
        surfaces.insert(SurfaceRole::TrackLane, RgbColor::new(24, 27, 33));
        surfaces.insert(SurfaceRole::ClipBackground, RgbColor::new(40, 46, 56));
        surfaces.insert(
            SurfaceRole::WaveformForeground,
            RgbColor::new(220, 228, 238),
        );
        surfaces.insert(SurfaceRole::LabelText, RgbColor::new(242, 245, 249));
        surfaces.insert(SurfaceRole::SelectionBorder, RgbColor::new(255, 255, 255));
        surfaces.insert(SurfaceRole::MutedOverlay, RgbColor::new(16, 18, 22));
        Self {
            theme_id: "studio-dark".to_string(),
            display_name: "工作室深色".to_string(),
            polarity: ThemePolarity::Dark,
            surfaces,
            default_light_text: RgbColor::new(245, 247, 250),
            default_dark_text: RgbColor::new(18, 21, 26),
            min_text_contrast: ContrastLevel::AaNormal,
            min_ui_contrast: ContrastLevel::AaLarge,
        }
    }

    pub fn default_light() -> Self {
        let mut surfaces = BTreeMap::new();
        surfaces.insert(SurfaceRole::TrackHeader, RgbColor::new(236, 240, 245));
        surfaces.insert(SurfaceRole::TrackLane, RgbColor::new(248, 250, 252));
        surfaces.insert(SurfaceRole::ClipBackground, RgbColor::new(226, 232, 240));
        surfaces.insert(SurfaceRole::WaveformForeground, RgbColor::new(30, 41, 59));
        surfaces.insert(SurfaceRole::LabelText, RgbColor::new(15, 23, 42));
        surfaces.insert(SurfaceRole::SelectionBorder, RgbColor::new(15, 23, 42));
        surfaces.insert(SurfaceRole::MutedOverlay, RgbColor::new(203, 213, 225));
        Self {
            theme_id: "studio-light".to_string(),
            display_name: "工作室浅色".to_string(),
            polarity: ThemePolarity::Light,
            surfaces,
            default_light_text: RgbColor::new(252, 253, 255),
            default_dark_text: RgbColor::new(15, 23, 42),
            min_text_contrast: ContrastLevel::AaNormal,
            min_ui_contrast: ContrastLevel::AaLarge,
        }
    }

    pub fn high_contrast_dark() -> Self {
        let mut surfaces = BTreeMap::new();
        surfaces.insert(SurfaceRole::TrackHeader, RgbColor::new(10, 10, 12));
        surfaces.insert(SurfaceRole::TrackLane, RgbColor::new(0, 0, 0));
        surfaces.insert(SurfaceRole::ClipBackground, RgbColor::new(18, 18, 22));
        surfaces.insert(
            SurfaceRole::WaveformForeground,
            RgbColor::new(255, 255, 255),
        );
        surfaces.insert(SurfaceRole::LabelText, RgbColor::new(255, 255, 255));
        surfaces.insert(SurfaceRole::SelectionBorder, RgbColor::new(255, 255, 0));
        surfaces.insert(SurfaceRole::MutedOverlay, RgbColor::new(0, 0, 0));
        Self {
            theme_id: "high-contrast-dark".to_string(),
            display_name: "高对比度深色".to_string(),
            polarity: ThemePolarity::HighContrastDark,
            surfaces,
            default_light_text: RgbColor::new(255, 255, 255),
            default_dark_text: RgbColor::new(0, 0, 0),
            min_text_contrast: ContrastLevel::AaaNormal,
            min_ui_contrast: ContrastLevel::AaNormal,
        }
    }

    pub fn high_contrast_light() -> Self {
        let mut surfaces = BTreeMap::new();
        surfaces.insert(SurfaceRole::TrackHeader, RgbColor::new(250, 250, 250));
        surfaces.insert(SurfaceRole::TrackLane, RgbColor::new(255, 255, 255));
        surfaces.insert(SurfaceRole::ClipBackground, RgbColor::new(242, 242, 242));
        surfaces.insert(SurfaceRole::WaveformForeground, RgbColor::new(0, 0, 0));
        surfaces.insert(SurfaceRole::LabelText, RgbColor::new(0, 0, 0));
        surfaces.insert(SurfaceRole::SelectionBorder, RgbColor::new(0, 0, 204));
        surfaces.insert(SurfaceRole::MutedOverlay, RgbColor::new(230, 230, 230));
        Self {
            theme_id: "high-contrast-light".to_string(),
            display_name: "高对比度浅色".to_string(),
            polarity: ThemePolarity::HighContrastLight,
            surfaces,
            default_light_text: RgbColor::new(255, 255, 255),
            default_dark_text: RgbColor::new(0, 0, 0),
            min_text_contrast: ContrastLevel::AaaNormal,
            min_ui_contrast: ContrastLevel::AaNormal,
        }
    }

    pub fn validate(&self) -> Result<(), PaletteSpecError> {
        if self.theme_id.trim().is_empty() {
            return Err(PaletteSpecError::EmptyIdentifier("theme_id".to_string()));
        }
        if self.display_name.trim().is_empty() {
            return Err(PaletteSpecError::EmptyIdentifier(
                "display_name".to_string(),
            ));
        }
        let required = [
            SurfaceRole::TrackHeader,
            SurfaceRole::TrackLane,
            SurfaceRole::ClipBackground,
            SurfaceRole::WaveformForeground,
            SurfaceRole::LabelText,
            SurfaceRole::SelectionBorder,
            SurfaceRole::MutedOverlay,
        ];
        for role in required {
            if !self.surfaces.contains_key(&role) {
                return Err(PaletteSpecError::InvalidThemeSurface(format!(
                    "缺少表面角色：{}",
                    role.label_zh()
                )));
            }
        }
        Ok(())
    }

    pub fn surface_color(&self, role: SurfaceRole) -> Result<RgbColor, PaletteSpecError> {
        self.surfaces.get(&role).copied().ok_or_else(|| {
            PaletteSpecError::InvalidThemeSurface(format!("缺少表面角色：{}", role.label_zh()))
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackRole {
    Audio,
    Midi,
    Instrument,
    Bus,
    Aux,
    Vca,
    Master,
    Folder,
    Marker,
}

impl TrackRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Audio => "音频轨",
            Self::Midi => "MIDI轨",
            Self::Instrument => "乐器轨",
            Self::Bus => "总线轨",
            Self::Aux => "辅助轨",
            Self::Vca => "VCA轨",
            Self::Master => "主输出轨",
            Self::Folder => "文件夹轨",
            Self::Marker => "标记轨",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteEntry {
    pub slot_id: String,
    pub name: String,
    pub base_color: RgbColor,
    pub preferred_roles: BTreeSet<TrackRole>,
    pub is_high_visibility: bool,
}

impl PaletteEntry {
    pub fn new(
        slot_id: &str,
        name: &str,
        base_color: RgbColor,
        roles: &[TrackRole],
        is_high_visibility: bool,
    ) -> Result<Self, PaletteSpecError> {
        if slot_id.trim().is_empty() {
            return Err(PaletteSpecError::EmptyIdentifier("slot_id".to_string()));
        }
        if name.trim().is_empty() {
            return Err(PaletteSpecError::EmptyIdentifier("entry.name".to_string()));
        }
        let mut preferred_roles = BTreeSet::new();
        for role in roles {
            preferred_roles.insert(*role);
        }
        Ok(Self {
            slot_id: slot_id.to_string(),
            name: name.to_string(),
            base_color,
            preferred_roles,
            is_high_visibility,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackPalette {
    pub palette_id: String,
    pub name: String,
    pub entries: BTreeMap<String, PaletteEntry>,
    pub role_defaults: BTreeMap<TrackRole, String>,
}

impl TrackPalette {
    pub fn new(palette_id: &str, name: &str) -> Result<Self, PaletteSpecError> {
        if palette_id.trim().is_empty() {
            return Err(PaletteSpecError::EmptyIdentifier("palette_id".to_string()));
        }
        if name.trim().is_empty() {
            return Err(PaletteSpecError::EmptyIdentifier(
                "palette.name".to_string(),
            ));
        }
        Ok(Self {
            palette_id: palette_id.to_string(),
            name: name.to_string(),
            entries: BTreeMap::new(),
            role_defaults: BTreeMap::new(),
        })
    }

    pub fn insert_entry(&mut self, entry: PaletteEntry) -> Result<(), PaletteSpecError> {
        if entry.slot_id.trim().is_empty() {
            return Err(PaletteSpecError::EmptyIdentifier("slot_id".to_string()));
        }
        if self.entries.contains_key(&entry.slot_id) {
            return Err(PaletteSpecError::DuplicateSlotId(entry.slot_id));
        }
        self.entries.insert(entry.slot_id.clone(), entry);
        Ok(())
    }

    pub fn set_role_default(
        &mut self,
        role: TrackRole,
        slot_id: &str,
    ) -> Result<(), PaletteSpecError> {
        if !self.entries.contains_key(slot_id) {
            return Err(PaletteSpecError::MissingRoleDefault(format!(
                "{} -> {}",
                role.label_zh(),
                slot_id
            )));
        }
        self.role_defaults.insert(role, slot_id.to_string());
        Ok(())
    }

    pub fn resolve_entry_for_role(&self, role: TrackRole) -> Option<&PaletteEntry> {
        let slot_id = self.role_defaults.get(&role)?;
        self.entries.get(slot_id)
    }

    pub fn validate(&self) -> Result<(), PaletteSpecError> {
        if self.palette_id.trim().is_empty() {
            return Err(PaletteSpecError::EmptyIdentifier("palette_id".to_string()));
        }
        if self.name.trim().is_empty() {
            return Err(PaletteSpecError::EmptyIdentifier(
                "palette.name".to_string(),
            ));
        }
        if self.entries.is_empty() {
            return Err(PaletteSpecError::InvalidPaletteEntry(
                "调色板至少需要一个条目".to_string(),
            ));
        }
        for (key, entry) in &self.entries {
            if key != &entry.slot_id {
                return Err(PaletteSpecError::InvalidPaletteEntry(format!(
                    "键与槽位标识符不一致：{}",
                    key
                )));
            }
            if entry.name.trim().is_empty() {
                return Err(PaletteSpecError::EmptyIdentifier("entry.name".to_string()));
            }
        }
        for (role, slot_id) in &self.role_defaults {
            if !self.entries.contains_key(slot_id) {
                return Err(PaletteSpecError::MissingRoleDefault(format!(
                    "{} -> {}",
                    role.label_zh(),
                    slot_id
                )));
            }
        }
        Ok(())
    }

    pub fn default_studio_palette() -> Result<Self, PaletteSpecError> {
        let mut palette = Self::new("studio-default", "工作室标准无障碍调色板")?;
        let specs: [(&str, &str, RgbColor, &[TrackRole], bool); 9] = [
            (
                "cobalt",
                "钴蓝",
                RgbColor::new(41, 121, 255),
                &[TrackRole::Audio],
                true,
            ),
            (
                "emerald",
                "翠绿",
                RgbColor::new(0, 168, 107),
                &[TrackRole::Midi],
                true,
            ),
            (
                "amber",
                "琥珀",
                RgbColor::new(230, 149, 0),
                &[TrackRole::Instrument],
                true,
            ),
            (
                "violet",
                "紫罗兰",
                RgbColor::new(142, 68, 173),
                &[TrackRole::Bus],
                true,
            ),
            (
                "teal",
                "青碧",
                RgbColor::new(0, 150, 166),
                &[TrackRole::Aux],
                true,
            ),
            (
                "coral",
                "珊瑚",
                RgbColor::new(224, 90, 71),
                &[TrackRole::Vca],
                true,
            ),
            (
                "slate-gold",
                "曜金",
                RgbColor::new(194, 155, 48),
                &[TrackRole::Master],
                true,
            ),
            (
                "steel",
                "钢蓝灰",
                RgbColor::new(96, 125, 139),
                &[TrackRole::Folder],
                false,
            ),
            (
                "crimson",
                "绯红",
                RgbColor::new(198, 40, 40),
                &[TrackRole::Marker],
                true,
            ),
        ];
        for (slot_id, name, color, roles, high_vis) in specs {
            let entry = PaletteEntry::new(slot_id, name, color, roles, high_vis)?;
            palette.insert_entry(entry)?;
            for role in roles {
                palette.set_role_default(*role, slot_id)?;
            }
        }
        palette.validate()?;
        Ok(palette)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdaptedTrackStyle {
    pub slot_id: String,
    pub theme_id: String,
    pub original_color: RgbColor,
    pub header_color: RgbColor,
    pub lane_color: RgbColor,
    pub clip_color: RgbColor,
    pub waveform_color: RgbColor,
    pub label_text_color: RgbColor,
    pub selection_border_color: RgbColor,
    pub muted_overlay_color: RgbColor,
    pub text_contrast: ContrastEvaluation,
    pub waveform_contrast: ContrastEvaluation,
    pub was_adjusted: bool,
}

pub fn adapt_entry_to_theme(
    entry: &PaletteEntry,
    theme: &ThemeSpec,
) -> Result<AdaptedTrackStyle, PaletteSpecError> {
    theme.validate()?;
    let lane_bg = theme.surface_color(SurfaceRole::TrackLane)?;
    let header_bg = theme.surface_color(SurfaceRole::TrackHeader)?;
    let clip_bg = theme.surface_color(SurfaceRole::ClipBackground)?;
    let muted_bg = theme.surface_color(SurfaceRole::MutedOverlay)?;
    let selection_base = theme.surface_color(SurfaceRole::SelectionBorder)?;

    let ui_target = theme.min_ui_contrast.min_ratio();
    let text_target = theme.min_text_contrast.min_ratio();

    let header_tint = entry.base_color.blend_over(header_bg, 0.72)?;
    let header_adapt = adapt_color_for_contrast(header_tint, lane_bg, ui_target)?;
    let mut header_color = header_adapt.adapted;

    let lane_color = entry.base_color.blend_over(lane_bg, 0.14)?;
    let clip_tint = entry.base_color.blend_over(clip_bg, 0.55)?;
    let clip_adapt = adapt_color_for_contrast(clip_tint, lane_bg, ui_target)?;
    let mut clip_color = clip_adapt.adapted;

    let text_candidate = best_foreground_for_background(
        header_color,
        theme.default_light_text,
        theme.default_dark_text,
    );
    let text_adapt = adapt_color_for_contrast(text_candidate, header_color, text_target)?;
    let label_text_color = text_adapt.adapted;
    let mut surface_adjusted = false;
    if !text_adapt.meets_target {
        let adjusted_header =
            adapt_color_for_contrast(header_color, label_text_color, text_target)?;
        header_color = adjusted_header.adapted;
        surface_adjusted = surface_adjusted || adjusted_header.was_adjusted;
    }

    let waveform_base = best_foreground_for_background(
        clip_color,
        theme.default_light_text,
        theme.default_dark_text,
    );
    let waveform_adapt = adapt_color_for_contrast(waveform_base, clip_color, ui_target)?;
    let waveform_color = waveform_adapt.adapted;
    if !waveform_adapt.meets_target {
        let adjusted_clip = adapt_color_for_contrast(clip_color, waveform_color, ui_target)?;
        clip_color = adjusted_clip.adapted;
        surface_adjusted = surface_adjusted || adjusted_clip.was_adjusted;
    }

    let selection_adapt = adapt_color_for_contrast(selection_base, header_color, ui_target)?;
    let selection_border_color = selection_adapt.adapted;

    let muted_overlay_color = muted_bg.blend_over(clip_color, 0.62)?;

    let text_contrast = evaluate_contrast(label_text_color, header_color);
    let waveform_contrast = evaluate_contrast(waveform_color, clip_color);
    let was_adjusted = header_adapt.was_adjusted
        || clip_adapt.was_adjusted
        || text_adapt.was_adjusted
        || waveform_adapt.was_adjusted
        || selection_adapt.was_adjusted
        || surface_adjusted;

    Ok(AdaptedTrackStyle {
        slot_id: entry.slot_id.clone(),
        theme_id: theme.theme_id.clone(),
        original_color: entry.base_color,
        header_color,
        lane_color,
        clip_color,
        waveform_color,
        label_text_color,
        selection_border_color,
        muted_overlay_color,
        text_contrast,
        waveform_contrast,
        was_adjusted,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PaletteAuditIssueKind {
    LowTextContrast,
    LowWaveformContrast,
    LowSlotSeparation,
    LowCvdSeparation,
    MissingRoleDefault,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PaletteAuditIssue {
    pub kind: PaletteAuditIssueKind,
    pub slot_a: String,
    pub slot_b: Option<String>,
    pub measured_value: f64,
    pub required_value: f64,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PaletteAuditReport {
    pub palette_id: String,
    pub theme_id: String,
    pub total_entries: usize,
    pub adapted_count: usize,
    pub issues: Vec<PaletteAuditIssue>,
    pub is_compliant: bool,
}

pub fn audit_palette_for_theme(
    palette: &TrackPalette,
    theme: &ThemeSpec,
    min_pair_distance_sq: u32,
    cvd_modes: &[ColorVisionMode],
) -> Result<PaletteAuditReport, PaletteSpecError> {
    palette.validate()?;
    theme.validate()?;

    let mut adapted_styles = Vec::new();
    let mut issues = Vec::new();
    let mut adapted_count = 0usize;

    let text_req = theme.min_text_contrast.min_ratio();
    let ui_req = theme.min_ui_contrast.min_ratio();

    for entry in palette.entries.values() {
        let style = adapt_entry_to_theme(entry, theme)?;
        if style.was_adjusted {
            adapted_count += 1;
        }
        if style.text_contrast.ratio < text_req {
            issues.push(PaletteAuditIssue {
                kind: PaletteAuditIssueKind::LowTextContrast,
                slot_a: entry.slot_id.clone(),
                slot_b: None,
                measured_value: style.text_contrast.ratio,
                required_value: text_req,
                message: format!(
                    "槽位 {} 轨道头文字对比度不足：{:.2}:1 < {:.2}:1",
                    entry.slot_id, style.text_contrast.ratio, text_req
                ),
            });
        }
        if style.waveform_contrast.ratio < ui_req {
            issues.push(PaletteAuditIssue {
                kind: PaletteAuditIssueKind::LowWaveformContrast,
                slot_a: entry.slot_id.clone(),
                slot_b: None,
                measured_value: style.waveform_contrast.ratio,
                required_value: ui_req,
                message: format!(
                    "槽位 {} 波形对比度不足：{:.2}:1 < {:.2}:1",
                    entry.slot_id, style.waveform_contrast.ratio, ui_req
                ),
            });
        }
        adapted_styles.push(style);
    }

    let entries_vec: Vec<&PaletteEntry> = palette.entries.values().collect();
    for i in 0..entries_vec.len() {
        for j in (i + 1)..entries_vec.len() {
            let a = entries_vec[i];
            let b = entries_vec[j];
            let dist_sq = a.base_color.distance_sq(b.base_color);
            if dist_sq < min_pair_distance_sq {
                issues.push(PaletteAuditIssue {
                    kind: PaletteAuditIssueKind::LowSlotSeparation,
                    slot_a: a.slot_id.clone(),
                    slot_b: Some(b.slot_id.clone()),
                    measured_value: f64::from(dist_sq),
                    required_value: f64::from(min_pair_distance_sq),
                    message: format!(
                        "槽位 {} 与 {} 原始色距过近：{} < {}",
                        a.slot_id, b.slot_id, dist_sq, min_pair_distance_sq
                    ),
                });
            }
            for mode in cvd_modes {
                if *mode == ColorVisionMode::Normal {
                    continue;
                }
                let sim_a = simulate_color_vision(a.base_color, *mode);
                let sim_b = simulate_color_vision(b.base_color, *mode);
                let sim_dist_sq = sim_a.distance_sq(sim_b);
                if sim_dist_sq < min_pair_distance_sq {
                    issues.push(PaletteAuditIssue {
                        kind: PaletteAuditIssueKind::LowCvdSeparation,
                        slot_a: a.slot_id.clone(),
                        slot_b: Some(b.slot_id.clone()),
                        measured_value: f64::from(sim_dist_sq),
                        required_value: f64::from(min_pair_distance_sq),
                        message: format!(
                            "在{}模拟下，槽位 {} 与 {} 区分度不足：{} < {}",
                            mode.label_zh(),
                            a.slot_id,
                            b.slot_id,
                            sim_dist_sq,
                            min_pair_distance_sq
                        ),
                    });
                }
            }
        }
    }

    let required_roles = [
        TrackRole::Audio,
        TrackRole::Midi,
        TrackRole::Instrument,
        TrackRole::Bus,
        TrackRole::Master,
    ];
    for role in required_roles {
        if !palette.role_defaults.contains_key(&role) {
            issues.push(PaletteAuditIssue {
                kind: PaletteAuditIssueKind::MissingRoleDefault,
                slot_a: role.label_zh().to_string(),
                slot_b: None,
                measured_value: 0.0,
                required_value: 1.0,
                message: format!("调色板未指定核心角色默认颜色：{}", role.label_zh()),
            });
        }
    }

    let is_compliant = issues.is_empty();
    Ok(PaletteAuditReport {
        palette_id: palette.palette_id.clone(),
        theme_id: theme.theme_id.clone(),
        total_entries: adapted_styles.len(),
        adapted_count,
        issues,
        is_compliant,
    })
}

pub fn build_theme_adaptation_matrix(
    palette: &TrackPalette,
    themes: &[ThemeSpec],
) -> Result<BTreeMap<String, BTreeMap<String, AdaptedTrackStyle>>, PaletteSpecError> {
    palette.validate()?;
    let mut matrix = BTreeMap::new();
    for theme in themes {
        theme.validate()?;
        let mut by_slot = BTreeMap::new();
        for (slot_id, entry) in &palette.entries {
            let adapted = adapt_entry_to_theme(entry, theme)?;
            by_slot.insert(slot_id.clone(), adapted);
        }
        matrix.insert(theme.theme_id.clone(), by_slot);
    }
    Ok(matrix)
}

#[cfg(test)]
mod tests;
