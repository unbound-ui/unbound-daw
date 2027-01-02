use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const NORMAL_TEXT_AA_MIN: f64 = 4.5;
const NORMAL_TEXT_AAA_MIN: f64 = 7.0;
const LARGE_TEXT_AA_MIN: f64 = 3.0;
const LARGE_TEXT_AAA_MIN: f64 = 4.5;
const UI_COMPONENT_MIN: f64 = 3.0;
const LUMINANCE_OFFSET: f64 = 0.05;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ColorRgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl ColorRgba {
    pub fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn parse_hex(input: &str) -> Result<Self, PaletteTokenError> {
        let trimmed = input.trim();
        let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
        let bytes = hex.as_bytes();
        match bytes.len() {
            6 => {
                let r = parse_hex_pair(bytes[0], bytes[1], input)?;
                let g = parse_hex_pair(bytes[2], bytes[3], input)?;
                let b = parse_hex_pair(bytes[4], bytes[5], input)?;
                Ok(Self::rgb(r, g, b))
            }
            8 => {
                let r = parse_hex_pair(bytes[0], bytes[1], input)?;
                let g = parse_hex_pair(bytes[2], bytes[3], input)?;
                let b = parse_hex_pair(bytes[4], bytes[5], input)?;
                let a = parse_hex_pair(bytes[6], bytes[7], input)?;
                Ok(Self::rgba(r, g, b, a))
            }
            _ => Err(PaletteTokenError::InvalidHexColor {
                raw: trimmed.to_string(),
            }),
        }
    }

    pub fn to_hex_rgb(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn to_hex_rgba(self) -> String {
        format!("#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, self.a)
    }

    pub fn composite_over(self, backdrop: Self) -> Result<Self, PaletteTokenError> {
        if backdrop.a != 255 {
            return Err(PaletteTokenError::NonOpaqueBackground {
                color: backdrop.to_hex_rgba(),
            });
        }
        if self.a == 255 {
            return Ok(self);
        }
        let alpha = f64::from(self.a) / 255.0;
        let inv = 1.0 - alpha;
        let r = (f64::from(self.r) * alpha + f64::from(backdrop.r) * inv)
            .round()
            .clamp(0.0, 255.0) as u8;
        let g = (f64::from(self.g) * alpha + f64::from(backdrop.g) * inv)
            .round()
            .clamp(0.0, 255.0) as u8;
        let b = (f64::from(self.b) * alpha + f64::from(backdrop.b) * inv)
            .round()
            .clamp(0.0, 255.0) as u8;
        Ok(Self::rgb(r, g, b))
    }

    pub fn relative_luminance(self) -> f64 {
        let r = srgb_channel_to_linear(self.r);
        let g = srgb_channel_to_linear(self.g);
        let b = srgb_channel_to_linear(self.b);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    pub fn blend_toward(self, target: Self, factor: f64) -> Self {
        let t = factor.clamp(0.0, 1.0);
        let inv = 1.0 - t;
        let r = (f64::from(self.r) * inv + f64::from(target.r) * t)
            .round()
            .clamp(0.0, 255.0) as u8;
        let g = (f64::from(self.g) * inv + f64::from(target.g) * t)
            .round()
            .clamp(0.0, 255.0) as u8;
        let b = (f64::from(self.b) * inv + f64::from(target.b) * t)
            .round()
            .clamp(0.0, 255.0) as u8;
        Self::rgba(r, g, b, self.a)
    }
}

fn parse_hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn parse_hex_pair(hi: u8, lo: u8, raw: &str) -> Result<u8, PaletteTokenError> {
    match (parse_hex_nibble(hi), parse_hex_nibble(lo)) {
        (Some(h), Some(l)) => Ok((h << 4) | l),
        _ => Err(PaletteTokenError::InvalidHexColor {
            raw: raw.trim().to_string(),
        }),
    }
}

fn srgb_channel_to_linear(channel: u8) -> f64 {
    let s = f64::from(channel) / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

pub fn contrast_ratio(
    foreground: ColorRgba,
    background: ColorRgba,
) -> Result<f64, PaletteTokenError> {
    let bg = if background.a == 255 {
        background
    } else {
        return Err(PaletteTokenError::NonOpaqueBackground {
            color: background.to_hex_rgba(),
        });
    };
    let fg = foreground.composite_over(bg)?;
    let l1 = fg.relative_luminance();
    let l2 = bg.relative_luminance();
    let (lighter, darker) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    Ok((lighter + LUMINANCE_OFFSET) / (darker + LUMINANCE_OFFSET))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WcagLevel {
    Fail,
    AaLarge,
    AaNormal,
    AaaNormal,
}

impl WcagLevel {
    pub fn from_ratio(ratio: f64) -> Self {
        if ratio >= NORMAL_TEXT_AAA_MIN {
            Self::AaaNormal
        } else if ratio >= NORMAL_TEXT_AA_MIN {
            Self::AaNormal
        } else if ratio >= LARGE_TEXT_AA_MIN {
            Self::AaLarge
        } else {
            Self::Fail
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Fail => "未达标",
            Self::AaLarge => "AA 大字号/组件",
            Self::AaNormal => "AA 正文",
            Self::AaaNormal => "AAA 正文",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TokenTargetKind {
    NormalText,
    LargeText,
    UiComponent,
}

impl TokenTargetKind {
    pub fn default_min_ratio(self) -> f64 {
        match self {
            Self::NormalText => NORMAL_TEXT_AA_MIN,
            Self::LargeText => LARGE_TEXT_AA_MIN,
            Self::UiComponent => UI_COMPONENT_MIN,
        }
    }

    pub fn aaa_min_ratio(self) -> f64 {
        match self {
            Self::NormalText => NORMAL_TEXT_AAA_MIN,
            Self::LargeText => LARGE_TEXT_AAA_MIN,
            Self::UiComponent => LARGE_TEXT_AAA_MIN,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ThemeVariant {
    Dark,
    Light,
    HighContrastDark,
    HighContrastLight,
}

impl ThemeVariant {
    pub fn is_high_contrast(self) -> bool {
        matches!(self, Self::HighContrastDark | Self::HighContrastLight)
    }

    pub fn fallback_high_contrast(self) -> Self {
        match self {
            Self::Dark | Self::HighContrastDark => Self::HighContrastDark,
            Self::Light | Self::HighContrastLight => Self::HighContrastLight,
        }
    }

    pub fn as_key(self) -> &'static str {
        match self {
            Self::Dark => "theme.dark",
            Self::Light => "theme.light",
            Self::HighContrastDark => "theme.high_contrast_dark",
            Self::HighContrastLight => "theme.high_contrast_light",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SemanticTokenRole {
    CanvasBackground,
    PanelSurface,
    PanelElevated,
    ToolbarSurface,
    TextPrimary,
    TextSecondary,
    TextMuted,
    TextOnAccent,
    BorderSubtle,
    BorderStrong,
    FocusRing,
    AccentPrimary,
    AccentHover,
    SelectionFill,
    TrackAudio,
    TrackMidi,
    TrackBus,
    TrackMaster,
    StatusInfo,
    StatusWarning,
    StatusError,
    StatusOk,
    MeterSafe,
    MeterCaution,
    MeterClip,
    AutomationCurve,
    Playhead,
    ClipLabelForeground,
}

impl SemanticTokenRole {
    pub fn all_roles() -> &'static [Self] {
        &[
            Self::CanvasBackground,
            Self::PanelSurface,
            Self::PanelElevated,
            Self::ToolbarSurface,
            Self::TextPrimary,
            Self::TextSecondary,
            Self::TextMuted,
            Self::TextOnAccent,
            Self::BorderSubtle,
            Self::BorderStrong,
            Self::FocusRing,
            Self::AccentPrimary,
            Self::AccentHover,
            Self::SelectionFill,
            Self::TrackAudio,
            Self::TrackMidi,
            Self::TrackBus,
            Self::TrackMaster,
            Self::StatusInfo,
            Self::StatusWarning,
            Self::StatusError,
            Self::StatusOk,
            Self::MeterSafe,
            Self::MeterCaution,
            Self::MeterClip,
            Self::AutomationCurve,
            Self::Playhead,
            Self::ClipLabelForeground,
        ]
    }

    pub fn as_key(self) -> &'static str {
        match self {
            Self::CanvasBackground => "color.canvas.background",
            Self::PanelSurface => "color.panel.surface",
            Self::PanelElevated => "color.panel.elevated",
            Self::ToolbarSurface => "color.toolbar.surface",
            Self::TextPrimary => "color.text.primary",
            Self::TextSecondary => "color.text.secondary",
            Self::TextMuted => "color.text.muted",
            Self::TextOnAccent => "color.text.on_accent",
            Self::BorderSubtle => "color.border.subtle",
            Self::BorderStrong => "color.border.strong",
            Self::FocusRing => "color.focus.ring",
            Self::AccentPrimary => "color.accent.primary",
            Self::AccentHover => "color.accent.hover",
            Self::SelectionFill => "color.selection.fill",
            Self::TrackAudio => "color.track.audio",
            Self::TrackMidi => "color.track.midi",
            Self::TrackBus => "color.track.bus",
            Self::TrackMaster => "color.track.master",
            Self::StatusInfo => "color.status.info",
            Self::StatusWarning => "color.status.warning",
            Self::StatusError => "color.status.error",
            Self::StatusOk => "color.status.ok",
            Self::MeterSafe => "color.meter.safe",
            Self::MeterCaution => "color.meter.caution",
            Self::MeterClip => "color.meter.clip",
            Self::AutomationCurve => "color.automation.curve",
            Self::Playhead => "color.timeline.playhead",
            Self::ClipLabelForeground => "color.clip.label_foreground",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContrastRequirement {
    pub foreground: SemanticTokenRole,
    pub background: SemanticTokenRole,
    pub target_kind: TokenTargetKind,
    pub min_ratio: f64,
}

impl ContrastRequirement {
    pub fn new(
        foreground: SemanticTokenRole,
        background: SemanticTokenRole,
        target_kind: TokenTargetKind,
        min_ratio: f64,
    ) -> Result<Self, PaletteTokenError> {
        if !min_ratio.is_finite() || !(1.0..=21.0).contains(&min_ratio) {
            return Err(PaletteTokenError::InvalidContrastThreshold { ratio: min_ratio });
        }
        Ok(Self {
            foreground,
            background,
            target_kind,
            min_ratio,
        })
    }

    pub fn standard(
        foreground: SemanticTokenRole,
        background: SemanticTokenRole,
        target_kind: TokenTargetKind,
    ) -> Self {
        Self {
            foreground,
            background,
            target_kind,
            min_ratio: target_kind.default_min_ratio(),
        }
    }
}

pub fn default_daw_contrast_matrix() -> Vec<ContrastRequirement> {
    use SemanticTokenRole as Role;
    use TokenTargetKind as Kind;
    vec![
        ContrastRequirement::standard(Role::TextPrimary, Role::CanvasBackground, Kind::NormalText),
        ContrastRequirement::standard(Role::TextPrimary, Role::PanelSurface, Kind::NormalText),
        ContrastRequirement::standard(Role::TextPrimary, Role::PanelElevated, Kind::NormalText),
        ContrastRequirement::standard(Role::TextPrimary, Role::ToolbarSurface, Kind::NormalText),
        ContrastRequirement::standard(Role::TextSecondary, Role::PanelSurface, Kind::NormalText),
        ContrastRequirement::standard(Role::TextMuted, Role::CanvasBackground, Kind::LargeText),
        ContrastRequirement::standard(Role::TextOnAccent, Role::AccentPrimary, Kind::NormalText),
        ContrastRequirement::standard(Role::TextOnAccent, Role::AccentHover, Kind::NormalText),
        ContrastRequirement::standard(Role::FocusRing, Role::PanelSurface, Kind::UiComponent),
        ContrastRequirement::standard(Role::BorderStrong, Role::PanelSurface, Kind::UiComponent),
        ContrastRequirement::standard(Role::Playhead, Role::CanvasBackground, Kind::UiComponent),
        ContrastRequirement::standard(
            Role::AutomationCurve,
            Role::CanvasBackground,
            Kind::UiComponent,
        ),
        ContrastRequirement::standard(Role::StatusInfo, Role::PanelSurface, Kind::NormalText),
        ContrastRequirement::standard(Role::StatusWarning, Role::PanelSurface, Kind::NormalText),
        ContrastRequirement::standard(Role::StatusError, Role::PanelSurface, Kind::NormalText),
        ContrastRequirement::standard(Role::StatusOk, Role::PanelSurface, Kind::NormalText),
        ContrastRequirement::standard(Role::MeterSafe, Role::PanelSurface, Kind::UiComponent),
        ContrastRequirement::standard(Role::MeterCaution, Role::PanelSurface, Kind::UiComponent),
        ContrastRequirement::standard(Role::MeterClip, Role::PanelSurface, Kind::UiComponent),
        ContrastRequirement::standard(
            Role::ClipLabelForeground,
            Role::SelectionFill,
            Kind::NormalText,
        ),
    ]
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContrastEvaluation {
    pub foreground: SemanticTokenRole,
    pub background: SemanticTokenRole,
    pub target_kind: TokenTargetKind,
    pub ratio: f64,
    pub min_ratio: f64,
    pub wcag_level: WcagLevel,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContrastAuditReport {
    pub variant: ThemeVariant,
    pub evaluations: Vec<ContrastEvaluation>,
    pub missing_roles: BTreeSet<SemanticTokenRole>,
    pub passed_count: usize,
    pub failed_count: usize,
}

impl ContrastAuditReport {
    pub fn is_compliant(&self) -> bool {
        self.missing_roles.is_empty() && self.failed_count == 0
    }

    pub fn failing_evaluations(&self) -> Vec<&ContrastEvaluation> {
        self.evaluations
            .iter()
            .filter(|item| !item.passed)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorPaletteSpec {
    pub variant: ThemeVariant,
    pub tokens: BTreeMap<SemanticTokenRole, ColorRgba>,
}

impl ColorPaletteSpec {
    pub fn new(variant: ThemeVariant, tokens: BTreeMap<SemanticTokenRole, ColorRgba>) -> Self {
        Self { variant, tokens }
    }

    pub fn get(&self, role: SemanticTokenRole) -> Result<ColorRgba, PaletteTokenError> {
        self.tokens
            .get(&role)
            .copied()
            .ok_or(PaletteTokenError::MissingToken { role })
    }

    pub fn set(&mut self, role: SemanticTokenRole, color: ColorRgba) {
        self.tokens.insert(role, color);
    }

    pub fn missing_roles(&self) -> BTreeSet<SemanticTokenRole> {
        let mut missing = BTreeSet::new();
        for role in SemanticTokenRole::all_roles() {
            if !self.tokens.contains_key(role) {
                missing.insert(*role);
            }
        }
        missing
    }

    pub fn evaluate_requirement(
        &self,
        req: &ContrastRequirement,
    ) -> Result<ContrastEvaluation, PaletteTokenError> {
        let fg = self.get(req.foreground)?;
        let bg = self.get(req.background)?;
        let ratio = contrast_ratio(fg, bg)?;
        Ok(ContrastEvaluation {
            foreground: req.foreground,
            background: req.background,
            target_kind: req.target_kind,
            ratio,
            min_ratio: req.min_ratio,
            wcag_level: WcagLevel::from_ratio(ratio),
            passed: ratio + 1e-9 >= req.min_ratio,
        })
    }

    pub fn audit_matrix(
        &self,
        requirements: &[ContrastRequirement],
    ) -> Result<ContrastAuditReport, PaletteTokenError> {
        let missing_roles = self.missing_roles();
        let mut evaluations = Vec::with_capacity(requirements.len());
        let mut passed_count = 0usize;
        let mut failed_count = 0usize;
        for req in requirements {
            let eval = self.evaluate_requirement(req)?;
            if eval.passed {
                passed_count += 1;
            } else {
                failed_count += 1;
            }
            evaluations.push(eval);
        }
        Ok(ContrastAuditReport {
            variant: self.variant,
            evaluations,
            missing_roles,
            passed_count,
            failed_count,
        })
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for byte in self.variant.as_key().as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for (role, color) in &self.tokens {
            for byte in role.as_key().as_bytes() {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(FNV_PRIME);
            }
            for byte in [color.r, color.g, color.b, color.a] {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(FNV_PRIME);
            }
        }
        hash
    }
}

pub fn default_dark_palette() -> ColorPaletteSpec {
    use SemanticTokenRole as Role;
    let mut map = BTreeMap::new();
    map.insert(Role::CanvasBackground, ColorRgba::rgb(20, 22, 26));
    map.insert(Role::PanelSurface, ColorRgba::rgb(28, 31, 37));
    map.insert(Role::PanelElevated, ColorRgba::rgb(37, 41, 49));
    map.insert(Role::ToolbarSurface, ColorRgba::rgb(24, 27, 32));
    map.insert(Role::TextPrimary, ColorRgba::rgb(236, 240, 246));
    map.insert(Role::TextSecondary, ColorRgba::rgb(186, 194, 207));
    map.insert(Role::TextMuted, ColorRgba::rgb(138, 148, 166));
    map.insert(Role::TextOnAccent, ColorRgba::rgb(15, 18, 22));
    map.insert(Role::BorderSubtle, ColorRgba::rgb(52, 58, 69));
    map.insert(Role::BorderStrong, ColorRgba::rgb(112, 124, 142));
    map.insert(Role::FocusRing, ColorRgba::rgb(102, 178, 255));
    map.insert(Role::AccentPrimary, ColorRgba::rgb(86, 166, 255));
    map.insert(Role::AccentHover, ColorRgba::rgb(122, 188, 255));
    map.insert(Role::SelectionFill, ColorRgba::rgb(41, 74, 117));
    map.insert(Role::TrackAudio, ColorRgba::rgb(78, 173, 122));
    map.insert(Role::TrackMidi, ColorRgba::rgb(123, 152, 240));
    map.insert(Role::TrackBus, ColorRgba::rgb(219, 156, 77));
    map.insert(Role::TrackMaster, ColorRgba::rgb(220, 108, 134));
    map.insert(Role::StatusInfo, ColorRgba::rgb(110, 185, 255));
    map.insert(Role::StatusWarning, ColorRgba::rgb(245, 196, 81));
    map.insert(Role::StatusError, ColorRgba::rgb(255, 118, 118));
    map.insert(Role::StatusOk, ColorRgba::rgb(96, 214, 148));
    map.insert(Role::MeterSafe, ColorRgba::rgb(82, 204, 130));
    map.insert(Role::MeterCaution, ColorRgba::rgb(245, 196, 70));
    map.insert(Role::MeterClip, ColorRgba::rgb(255, 98, 98));
    map.insert(Role::AutomationCurve, ColorRgba::rgb(250, 190, 88));
    map.insert(Role::Playhead, ColorRgba::rgb(255, 214, 102));
    map.insert(Role::ClipLabelForeground, ColorRgba::rgb(245, 248, 252));
    ColorPaletteSpec::new(ThemeVariant::Dark, map)
}

pub fn default_light_palette() -> ColorPaletteSpec {
    use SemanticTokenRole as Role;
    let mut map = BTreeMap::new();
    map.insert(Role::CanvasBackground, ColorRgba::rgb(244, 246, 249));
    map.insert(Role::PanelSurface, ColorRgba::rgb(255, 255, 255));
    map.insert(Role::PanelElevated, ColorRgba::rgb(238, 241, 246));
    map.insert(Role::ToolbarSurface, ColorRgba::rgb(232, 236, 242));
    map.insert(Role::TextPrimary, ColorRgba::rgb(24, 28, 36));
    map.insert(Role::TextSecondary, ColorRgba::rgb(68, 76, 90));
    map.insert(Role::TextMuted, ColorRgba::rgb(102, 112, 128));
    map.insert(Role::TextOnAccent, ColorRgba::rgb(255, 255, 255));
    map.insert(Role::BorderSubtle, ColorRgba::rgb(212, 218, 227));
    map.insert(Role::BorderStrong, ColorRgba::rgb(112, 122, 138));
    map.insert(Role::FocusRing, ColorRgba::rgb(0, 92, 197));
    map.insert(Role::AccentPrimary, ColorRgba::rgb(18, 98, 204));
    map.insert(Role::AccentHover, ColorRgba::rgb(12, 78, 168));
    map.insert(Role::SelectionFill, ColorRgba::rgb(209, 228, 255));
    map.insert(Role::TrackAudio, ColorRgba::rgb(28, 128, 76));
    map.insert(Role::TrackMidi, ColorRgba::rgb(52, 82, 196));
    map.insert(Role::TrackBus, ColorRgba::rgb(166, 98, 16));
    map.insert(Role::TrackMaster, ColorRgba::rgb(166, 42, 76));
    map.insert(Role::StatusInfo, ColorRgba::rgb(16, 92, 184));
    map.insert(Role::StatusWarning, ColorRgba::rgb(148, 96, 0));
    map.insert(Role::StatusError, ColorRgba::rgb(179, 32, 32));
    map.insert(Role::StatusOk, ColorRgba::rgb(20, 118, 66));
    map.insert(Role::MeterSafe, ColorRgba::rgb(24, 138, 74));
    map.insert(Role::MeterCaution, ColorRgba::rgb(168, 108, 0));
    map.insert(Role::MeterClip, ColorRgba::rgb(196, 36, 36));
    map.insert(Role::AutomationCurve, ColorRgba::rgb(166, 88, 0));
    map.insert(Role::Playhead, ColorRgba::rgb(186, 42, 24));
    map.insert(Role::ClipLabelForeground, ColorRgba::rgb(16, 32, 58));
    ColorPaletteSpec::new(ThemeVariant::Light, map)
}

pub fn high_contrast_dark_palette() -> ColorPaletteSpec {
    use SemanticTokenRole as Role;
    let mut map = BTreeMap::new();
    map.insert(Role::CanvasBackground, ColorRgba::rgb(0, 0, 0));
    map.insert(Role::PanelSurface, ColorRgba::rgb(12, 12, 12));
    map.insert(Role::PanelElevated, ColorRgba::rgb(24, 24, 24));
    map.insert(Role::ToolbarSurface, ColorRgba::rgb(0, 0, 0));
    map.insert(Role::TextPrimary, ColorRgba::rgb(255, 255, 255));
    map.insert(Role::TextSecondary, ColorRgba::rgb(235, 235, 235));
    map.insert(Role::TextMuted, ColorRgba::rgb(205, 205, 205));
    map.insert(Role::TextOnAccent, ColorRgba::rgb(0, 0, 0));
    map.insert(Role::BorderSubtle, ColorRgba::rgb(180, 180, 180));
    map.insert(Role::BorderStrong, ColorRgba::rgb(255, 255, 255));
    map.insert(Role::FocusRing, ColorRgba::rgb(255, 255, 0));
    map.insert(Role::AccentPrimary, ColorRgba::rgb(102, 224, 255));
    map.insert(Role::AccentHover, ColorRgba::rgb(160, 240, 255));
    map.insert(Role::SelectionFill, ColorRgba::rgb(0, 64, 128));
    map.insert(Role::TrackAudio, ColorRgba::rgb(102, 255, 160));
    map.insert(Role::TrackMidi, ColorRgba::rgb(148, 204, 255));
    map.insert(Role::TrackBus, ColorRgba::rgb(255, 214, 102));
    map.insert(Role::TrackMaster, ColorRgba::rgb(255, 148, 184));
    map.insert(Role::StatusInfo, ColorRgba::rgb(120, 220, 255));
    map.insert(Role::StatusWarning, ColorRgba::rgb(255, 230, 80));
    map.insert(Role::StatusError, ColorRgba::rgb(255, 130, 130));
    map.insert(Role::StatusOk, ColorRgba::rgb(110, 255, 150));
    map.insert(Role::MeterSafe, ColorRgba::rgb(96, 255, 140));
    map.insert(Role::MeterCaution, ColorRgba::rgb(255, 230, 64));
    map.insert(Role::MeterClip, ColorRgba::rgb(255, 110, 110));
    map.insert(Role::AutomationCurve, ColorRgba::rgb(255, 235, 90));
    map.insert(Role::Playhead, ColorRgba::rgb(255, 255, 0));
    map.insert(Role::ClipLabelForeground, ColorRgba::rgb(255, 255, 255));
    ColorPaletteSpec::new(ThemeVariant::HighContrastDark, map)
}

pub fn high_contrast_light_palette() -> ColorPaletteSpec {
    use SemanticTokenRole as Role;
    let mut map = BTreeMap::new();
    map.insert(Role::CanvasBackground, ColorRgba::rgb(255, 255, 255));
    map.insert(Role::PanelSurface, ColorRgba::rgb(255, 255, 255));
    map.insert(Role::PanelElevated, ColorRgba::rgb(242, 242, 242));
    map.insert(Role::ToolbarSurface, ColorRgba::rgb(255, 255, 255));
    map.insert(Role::TextPrimary, ColorRgba::rgb(0, 0, 0));
    map.insert(Role::TextSecondary, ColorRgba::rgb(24, 24, 24));
    map.insert(Role::TextMuted, ColorRgba::rgb(64, 64, 64));
    map.insert(Role::TextOnAccent, ColorRgba::rgb(255, 255, 255));
    map.insert(Role::BorderSubtle, ColorRgba::rgb(72, 72, 72));
    map.insert(Role::BorderStrong, ColorRgba::rgb(0, 0, 0));
    map.insert(Role::FocusRing, ColorRgba::rgb(0, 0, 160));
    map.insert(Role::AccentPrimary, ColorRgba::rgb(0, 56, 148));
    map.insert(Role::AccentHover, ColorRgba::rgb(0, 38, 108));
    map.insert(Role::SelectionFill, ColorRgba::rgb(214, 232, 255));
    map.insert(Role::TrackAudio, ColorRgba::rgb(0, 96, 48));
    map.insert(Role::TrackMidi, ColorRgba::rgb(0, 48, 148));
    map.insert(Role::TrackBus, ColorRgba::rgb(122, 62, 0));
    map.insert(Role::TrackMaster, ColorRgba::rgb(128, 0, 42));
    map.insert(Role::StatusInfo, ColorRgba::rgb(0, 58, 148));
    map.insert(Role::StatusWarning, ColorRgba::rgb(112, 64, 0));
    map.insert(Role::StatusError, ColorRgba::rgb(156, 0, 0));
    map.insert(Role::StatusOk, ColorRgba::rgb(0, 96, 36));
    map.insert(Role::MeterSafe, ColorRgba::rgb(0, 108, 42));
    map.insert(Role::MeterCaution, ColorRgba::rgb(128, 72, 0));
    map.insert(Role::MeterClip, ColorRgba::rgb(168, 0, 0));
    map.insert(Role::AutomationCurve, ColorRgba::rgb(120, 56, 0));
    map.insert(Role::Playhead, ColorRgba::rgb(160, 0, 0));
    map.insert(Role::ClipLabelForeground, ColorRgba::rgb(0, 0, 0));
    ColorPaletteSpec::new(ThemeVariant::HighContrastLight, map)
}

pub fn builtin_palette(variant: ThemeVariant) -> ColorPaletteSpec {
    match variant {
        ThemeVariant::Dark => default_dark_palette(),
        ThemeVariant::Light => default_light_palette(),
        ThemeVariant::HighContrastDark => high_contrast_dark_palette(),
        ThemeVariant::HighContrastLight => high_contrast_light_palette(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackReason {
    None,
    UserPreferredHighContrast,
    MissingRequiredTokens,
    ContrastAuditFailed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThemeResolution {
    pub active_palette: ColorPaletteSpec,
    pub requested_variant: ThemeVariant,
    pub used_fallback: bool,
    pub reason: FallbackReason,
    pub initial_report: ContrastAuditReport,
    pub active_report: ContrastAuditReport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HighContrastFallbackPolicy {
    pub prefer_high_contrast: bool,
    pub auto_fallback_on_failure: bool,
}

impl Default for HighContrastFallbackPolicy {
    fn default() -> Self {
        Self {
            prefer_high_contrast: false,
            auto_fallback_on_failure: true,
        }
    }
}

impl HighContrastFallbackPolicy {
    pub fn resolve_with_fallback(
        &self,
        palette: &ColorPaletteSpec,
        requirements: &[ContrastRequirement],
    ) -> Result<ThemeResolution, PaletteTokenError> {
        let initial_report = palette.audit_matrix(requirements)?;
        if self.prefer_high_contrast && !palette.variant.is_high_contrast() {
            let fallback_variant = palette.variant.fallback_high_contrast();
            let fallback_palette = builtin_palette(fallback_variant);
            let active_report = fallback_palette.audit_matrix(requirements)?;
            if !active_report.is_compliant() {
                return Err(PaletteTokenError::ContrastAuditFailed {
                    variant: fallback_variant,
                    failed_count: active_report.failed_count,
                });
            }
            return Ok(ThemeResolution {
                active_palette: fallback_palette,
                requested_variant: palette.variant,
                used_fallback: true,
                reason: FallbackReason::UserPreferredHighContrast,
                initial_report,
                active_report,
            });
        }

        if !initial_report.is_compliant() && self.auto_fallback_on_failure {
            let reason = if !initial_report.missing_roles.is_empty() {
                FallbackReason::MissingRequiredTokens
            } else {
                FallbackReason::ContrastAuditFailed
            };
            let fallback_variant = palette.variant.fallback_high_contrast();
            let fallback_palette = builtin_palette(fallback_variant);
            let active_report = fallback_palette.audit_matrix(requirements)?;
            if !active_report.is_compliant() {
                return Err(PaletteTokenError::ContrastAuditFailed {
                    variant: fallback_variant,
                    failed_count: active_report.failed_count,
                });
            }
            return Ok(ThemeResolution {
                active_palette: fallback_palette,
                requested_variant: palette.variant,
                used_fallback: true,
                reason,
                initial_report,
                active_report,
            });
        }

        Ok(ThemeResolution {
            active_palette: palette.clone(),
            requested_variant: palette.variant,
            used_fallback: false,
            reason: FallbackReason::None,
            active_report: initial_report.clone(),
            initial_report,
        })
    }
}

pub fn repair_foreground_for_contrast(
    foreground: ColorRgba,
    background: ColorRgba,
    min_ratio: f64,
) -> Result<ColorRgba, PaletteTokenError> {
    if !min_ratio.is_finite() || !(1.0..=21.0).contains(&min_ratio) {
        return Err(PaletteTokenError::InvalidContrastThreshold { ratio: min_ratio });
    }
    if contrast_ratio(foreground, background)? + 1e-9 >= min_ratio {
        return Ok(foreground);
    }
    let white = ColorRgba::rgb(255, 255, 255);
    let black = ColorRgba::rgb(0, 0, 0);
    let white_ratio = contrast_ratio(white, background)?;
    let black_ratio = contrast_ratio(black, background)?;
    let anchor = if white_ratio >= black_ratio {
        white
    } else {
        black
    };
    let steps = 40u32;
    for step in 1..=steps {
        let factor = f64::from(step) / f64::from(steps);
        let candidate = foreground.blend_toward(anchor, factor);
        if contrast_ratio(candidate, background)? + 1e-9 >= min_ratio {
            return Ok(candidate);
        }
    }
    Ok(ColorRgba::rgba(anchor.r, anchor.g, anchor.b, foreground.a))
}

#[derive(Debug, Clone, PartialEq)]
pub enum PaletteTokenError {
    MissingToken {
        role: SemanticTokenRole,
    },
    InvalidHexColor {
        raw: String,
    },
    InvalidContrastThreshold {
        ratio: f64,
    },
    NonOpaqueBackground {
        color: String,
    },
    ContrastAuditFailed {
        variant: ThemeVariant,
        failed_count: usize,
    },
}

impl fmt::Display for PaletteTokenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingToken { role } => {
                write!(f, "调色板缺少必需语义令牌：{}", role.as_key())
            }
            Self::InvalidHexColor { raw } => {
                write!(f, "十六进制颜色格式无效：{raw}")
            }
            Self::InvalidContrastThreshold { ratio } => {
                write!(f, "对比度阈值非法（须位于 1.0 至 21.0 之间）：{ratio}")
            }
            Self::NonOpaqueBackground { color } => {
                write!(f, "背景色必须为完全不透明颜色，当前值为：{color}")
            }
            Self::ContrastAuditFailed {
                variant,
                failed_count,
            } => {
                write!(
                    f,
                    "主题 {} 的 WCAG 对比度校验未通过，共 {failed_count} 项不达标",
                    variant.as_key()
                )
            }
        }
    }
}

impl std::error::Error for PaletteTokenError {}

#[cfg(test)]
mod tests;
