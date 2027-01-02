use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PaletteSwatchId(pub u32);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Rgba8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba8 {
    pub fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    pub fn from_hex(input: &str) -> Result<Self, PaletteSpecError> {
        let trimmed = input.trim();
        let hex = match trimmed.strip_prefix('#') {
            Some(s) => s,
            None => trimmed,
        };
        let bytes = hex.as_bytes();
        if bytes.len() != 6 && bytes.len() != 8 {
            return Err(PaletteSpecError::InvalidHexColor {
                input: input.to_string(),
            });
        }
        let r = parse_hex_pair(bytes[0], bytes[1], input)?;
        let g = parse_hex_pair(bytes[2], bytes[3], input)?;
        let b = parse_hex_pair(bytes[4], bytes[5], input)?;
        let a = if bytes.len() == 8 {
            parse_hex_pair(bytes[6], bytes[7], input)?
        } else {
            255
        };
        Ok(Self { r, g, b, a })
    }

    pub fn to_hex_rgb(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn to_hex_rgba(self) -> String {
        format!("#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, self.a)
    }

    pub fn to_hsl(self) -> HslColor {
        let rf = f64::from(self.r) / 255.0;
        let gf = f64::from(self.g) / 255.0;
        let bf = f64::from(self.b) / 255.0;
        let max_c = rf.max(gf).max(bf);
        let min_c = rf.min(gf).min(bf);
        let delta = max_c - min_c;
        let light = (max_c + min_c) * 0.5;
        let sat = if delta <= 1e-9 {
            0.0
        } else {
            delta / (1.0 - (2.0 * light - 1.0).abs())
        };
        let hue = if delta <= 1e-9 {
            0.0
        } else if (max_c - rf).abs() <= 1e-9 {
            60.0 * (((gf - bf) / delta).rem_euclid(6.0))
        } else if (max_c - gf).abs() <= 1e-9 {
            60.0 * (((bf - rf) / delta) + 2.0)
        } else {
            60.0 * (((rf - gf) / delta) + 4.0)
        };
        let hue_deg = (hue.round() as i32).rem_euclid(360) as u16;
        let sat_permille = (sat * 1000.0).round().clamp(0.0, 1000.0) as u16;
        let light_permille = (light * 1000.0).round().clamp(0.0, 1000.0) as u16;
        HslColor {
            hue_deg,
            sat_permille,
            light_permille,
        }
    }

    pub fn lerp(self, other: Self, weight_permille: u16) -> Result<Self, PaletteSpecError> {
        if weight_permille > 1000 {
            return Err(PaletteSpecError::InvalidPermilleRange {
                field: "插值权重".to_string(),
                value: i32::from(weight_permille),
                min: 0,
                max: 1000,
            });
        }
        let w = u32::from(weight_permille);
        let inv = 1000_u32 - w;
        let mix = |a: u8, b: u8| -> u8 {
            ((u32::from(a) * inv + u32::from(b) * w + 500) / 1000).min(255) as u8
        };
        Ok(Self {
            r: mix(self.r, other.r),
            g: mix(self.g, other.g),
            b: mix(self.b, other.b),
            a: mix(self.a, other.a),
        })
    }

    pub fn blend_over(self, backdrop: Self) -> Self {
        let sa = f64::from(self.a) / 255.0;
        let da = f64::from(backdrop.a) / 255.0;
        let out_a = sa + da * (1.0 - sa);
        if out_a <= 1e-9 {
            return Self::new(0, 0, 0, 0);
        }
        let blend_ch = |sc: u8, dc: u8| -> u8 {
            let num = (f64::from(sc) / 255.0) * sa + (f64::from(dc) / 255.0) * da * (1.0 - sa);
            ((num / out_a) * 255.0).round().clamp(0.0, 255.0) as u8
        };
        Self {
            r: blend_ch(self.r, backdrop.r),
            g: blend_ch(self.g, backdrop.g),
            b: blend_ch(self.b, backdrop.b),
            a: (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
        }
    }

    pub fn relative_luminance_milli(self) -> u32 {
        let rl = srgb_channel_to_linear(self.r);
        let gl = srgb_channel_to_linear(self.g);
        let bl = srgb_channel_to_linear(self.b);
        let lum = 0.2126 * rl + 0.7152 * gl + 0.0722 * bl;
        (lum * 1000.0).round().clamp(0.0, 1000.0) as u32
    }

    pub fn contrast_ratio_centi(self, other: Self) -> u32 {
        let l1 = srgb_relative_luminance(self);
        let l2 = srgb_relative_luminance(other);
        let (bright, dark) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        let ratio = (bright + 0.05) / (dark + 0.05);
        (ratio * 100.0).round().clamp(100.0, 2100.0) as u32
    }

    pub fn simulate_cvd(self, mode: ColorBlindnessMode) -> Self {
        if mode == ColorBlindnessMode::Normal {
            return self;
        }
        let rl = srgb_channel_to_linear(self.r);
        let gl = srgb_channel_to_linear(self.g);
        let bl = srgb_channel_to_linear(self.b);
        let (nr, ng, nb) = match mode {
            ColorBlindnessMode::Normal => (rl, gl, bl),
            ColorBlindnessMode::Protanopia => (
                0.152286 * rl + 1.052583 * gl - 0.204868 * bl,
                0.114503 * rl + 0.786281 * gl + 0.099216 * bl,
                -0.003882 * rl - 0.048116 * gl + 1.051998 * bl,
            ),
            ColorBlindnessMode::Deuteranopia => (
                0.367322 * rl + 0.860646 * gl - 0.227968 * bl,
                0.280085 * rl + 0.672501 * gl + 0.047413 * bl,
                -0.011820 * rl + 0.042940 * gl + 0.968881 * bl,
            ),
            ColorBlindnessMode::Tritanopia => (
                1.255528 * rl - 0.076749 * gl - 0.178779 * bl,
                -0.078411 * rl + 0.930809 * gl + 0.147602 * bl,
                0.004733 * rl + 0.691367 * gl + 0.303900 * bl,
            ),
        };
        Self {
            r: linear_channel_to_srgb(nr),
            g: linear_channel_to_srgb(ng),
            b: linear_channel_to_srgb(nb),
            a: self.a,
        }
    }

    pub fn perceptual_distance_centi(self, other: Self) -> u32 {
        let r_mean = (f64::from(self.r) + f64::from(other.r)) * 0.5;
        let dr = f64::from(self.r) - f64::from(other.r);
        let dg = f64::from(self.g) - f64::from(other.g);
        let db = f64::from(self.b) - f64::from(other.b);
        let r_weight = 2.0 + r_mean / 256.0;
        let b_weight = 2.0 + (255.0 - r_mean) / 256.0;
        let dist = (r_weight * dr * dr + 4.0 * dg * dg + b_weight * db * db).sqrt();
        (dist * 100.0).round().clamp(0.0, 100000.0) as u32
    }
}

fn parse_hex_nibble(byte: u8, full: &str) -> Result<u8, PaletteSpecError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(PaletteSpecError::InvalidHexColor {
            input: full.to_string(),
        }),
    }
}

fn parse_hex_pair(hi: u8, lo: u8, full: &str) -> Result<u8, PaletteSpecError> {
    let h = parse_hex_nibble(hi, full)?;
    let l = parse_hex_nibble(lo, full)?;
    Ok((h << 4) | l)
}

fn srgb_channel_to_linear(channel: u8) -> f64 {
    let v = f64::from(channel) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_channel_to_srgb(linear: f64) -> u8 {
    let c = linear.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

fn srgb_relative_luminance(color: Rgba8) -> f64 {
    0.2126 * srgb_channel_to_linear(color.r)
        + 0.7152 * srgb_channel_to_linear(color.g)
        + 0.0722 * srgb_channel_to_linear(color.b)
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct HslColor {
    pub hue_deg: u16,
    pub sat_permille: u16,
    pub light_permille: u16,
}

impl HslColor {
    pub fn new(
        hue_deg: u16,
        sat_permille: u16,
        light_permille: u16,
    ) -> Result<Self, PaletteSpecError> {
        if hue_deg >= 360 {
            return Err(PaletteSpecError::InvalidHslRange {
                field: "色相角度".to_string(),
                value: hue_deg,
                max_exclusive_or_inclusive: 359,
            });
        }
        if sat_permille > 1000 {
            return Err(PaletteSpecError::InvalidHslRange {
                field: "饱和度千分比".to_string(),
                value: sat_permille,
                max_exclusive_or_inclusive: 1000,
            });
        }
        if light_permille > 1000 {
            return Err(PaletteSpecError::InvalidHslRange {
                field: "亮度千分比".to_string(),
                value: light_permille,
                max_exclusive_or_inclusive: 1000,
            });
        }
        Ok(Self {
            hue_deg,
            sat_permille,
            light_permille,
        })
    }

    pub fn shift(
        self,
        hue_delta_deg: i16,
        sat_delta_permille: i16,
        light_delta_permille: i16,
    ) -> Self {
        let next_h = (i32::from(self.hue_deg) + i32::from(hue_delta_deg)).rem_euclid(360) as u16;
        let next_s =
            (i32::from(self.sat_permille) + i32::from(sat_delta_permille)).clamp(0, 1000) as u16;
        let next_l = (i32::from(self.light_permille) + i32::from(light_delta_permille))
            .clamp(0, 1000) as u16;
        Self {
            hue_deg: next_h,
            sat_permille: next_s,
            light_permille: next_l,
        }
    }

    pub fn scale_saturation(self, scale_permille: u16) -> Self {
        let scaled = ((u32::from(self.sat_permille) * u32::from(scale_permille) + 500) / 1000)
            .min(1000) as u16;
        Self {
            sat_permille: scaled,
            ..self
        }
    }

    pub fn to_rgba(self, alpha: u8) -> Rgba8 {
        let h = f64::from(self.hue_deg % 360);
        let s = f64::from(self.sat_permille.min(1000)) / 1000.0;
        let l = f64::from(self.light_permille.min(1000)) / 1000.0;
        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = l - c * 0.5;
        let (r1, g1, b1) = if h < 60.0 {
            (c, x, 0.0)
        } else if h < 120.0 {
            (x, c, 0.0)
        } else if h < 180.0 {
            (0.0, c, x)
        } else if h < 240.0 {
            (0.0, x, c)
        } else if h < 300.0 {
            (x, 0.0, c)
        } else {
            (c, 0.0, x)
        };
        Rgba8 {
            r: ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            g: ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            b: ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            a: alpha,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ContrastStandard {
    WcagAaLarge,
    WcagAaNormal,
    WcagAaaNormal,
}

impl ContrastStandard {
    pub fn min_ratio_centi(self) -> u32 {
        match self {
            Self::WcagAaLarge => 300,
            Self::WcagAaNormal => 450,
            Self::WcagAaaNormal => 700,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ColorBlindnessMode {
    Normal,
    Protanopia,
    Deuteranopia,
    Tritanopia,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ThemeSurfaceMode {
    DarkStudio,
    LightDaylight,
    HighContrastDark,
    HighContrastLight,
    BroadcastDim,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PalettePreset {
    UnboundStudioDark,
    ClassicConsoleWarm,
    HighContrastAccessible,
    PastelMinimalLight,
    NeonElectronicLive,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TrackRoleCategory {
    Drums,
    Percussion,
    Bass,
    Guitar,
    Keys,
    Synth,
    LeadVocal,
    BackingVocal,
    Strings,
    Brass,
    Woodwinds,
    SoundFx,
    GroupBus,
    FxReturn,
    VcaFader,
    Folder,
    Master,
    MidiInstrument,
    AudioGeneric,
    VideoMarker,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ClipKind {
    Audio,
    Midi,
    Pattern,
    TakeLane,
    FrozenBounce,
    Automation,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct TrackStateFlags {
    pub muted: bool,
    pub soloed: bool,
    pub record_armed: bool,
    pub frozen: bool,
    pub disabled: bool,
    pub selected: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TrackColorSource {
    ManualOverride(Rgba8),
    SwatchPin(PaletteSwatchId),
    AutoRule(u32),
    FolderCascade(u32),
    RoleDefault(TrackRoleCategory),
    PaletteCycle(usize),
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ClipColorPolicy {
    FollowTrack,
    FollowTrackTinted {
        lightness_delta_permille: i16,
        saturation_delta_permille: i16,
    },
    FollowTrackWithTakeVariation {
        hue_step_deg: i16,
        max_steps: u8,
    },
    ManualClipColor(Rgba8),
    ManualClipSwatch(PaletteSwatchId),
    AccentByClipKind,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PaletteSwatch {
    pub id: PaletteSwatchId,
    pub code: String,
    pub label_zh: String,
    pub color: Rgba8,
    pub semantic_group: TrackRoleCategory,
    pub preferred_foreground: Option<Rgba8>,
    pub locked: bool,
}

impl PaletteSwatch {
    pub fn new(
        id: PaletteSwatchId,
        code: impl Into<String>,
        label_zh: impl Into<String>,
        color: Rgba8,
        semantic_group: TrackRoleCategory,
    ) -> Result<Self, PaletteSpecError> {
        let code_str = code.into();
        let label_str = label_zh.into();
        if code_str.trim().is_empty() {
            return Err(PaletteSpecError::EmptyIdentifier {
                field: "色板代号".to_string(),
            });
        }
        if label_str.trim().is_empty() {
            return Err(PaletteSpecError::EmptyIdentifier {
                field: "色板中文名称".to_string(),
            });
        }
        Ok(Self {
            id,
            code: code_str,
            label_zh: label_str,
            color,
            semantic_group,
            preferred_foreground: None,
            locked: false,
        })
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AccessibilityIssue {
    pub swatch_a: PaletteSwatchId,
    pub swatch_b: Option<PaletteSwatchId>,
    pub mode: ColorBlindnessMode,
    pub detail_zh: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PaletteAccessibilityReport {
    pub total_swatches: usize,
    pub contrast_pass_count: usize,
    pub min_foreground_contrast_centi: u32,
    pub min_cvd_distance_centi: u32,
    pub issues: Vec<AccessibilityIssue>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ColorPaletteTheme {
    pub theme_id: String,
    pub name: String,
    pub surface_mode: ThemeSurfaceMode,
    pub canvas_background: Rgba8,
    pub track_header_background: Rgba8,
    pub clip_label_light: Rgba8,
    pub clip_label_dark: Rgba8,
    pub swatches: BTreeMap<PaletteSwatchId, PaletteSwatch>,
    pub swatch_order: Vec<PaletteSwatchId>,
}

impl ColorPaletteTheme {
    pub fn from_preset(preset: PalettePreset) -> Self {
        match preset {
            PalettePreset::UnboundStudioDark => build_preset_theme(
                "unbound-studio-dark",
                "无界录音室暗色主题",
                ThemeSurfaceMode::DarkStudio,
                Rgba8::from_rgb(24, 26, 31),
                Rgba8::from_rgb(33, 36, 43),
                Rgba8::from_rgb(248, 250, 252),
                Rgba8::from_rgb(16, 18, 22),
                &[
                    (
                        1,
                        "drums",
                        "鼓组红",
                        (214, 69, 69),
                        TrackRoleCategory::Drums,
                    ),
                    (
                        2,
                        "percussion",
                        "打击乐橙",
                        (224, 122, 58),
                        TrackRoleCategory::Percussion,
                    ),
                    (
                        3,
                        "bass",
                        "贝斯琥珀",
                        (217, 164, 52),
                        TrackRoleCategory::Bass,
                    ),
                    (
                        4,
                        "guitar",
                        "吉他橄榄",
                        (142, 184, 64),
                        TrackRoleCategory::Guitar,
                    ),
                    (
                        5,
                        "keys",
                        "键盘翠绿",
                        (54, 179, 126),
                        TrackRoleCategory::Keys,
                    ),
                    (
                        6,
                        "synth",
                        "合成器青",
                        (44, 176, 194),
                        TrackRoleCategory::Synth,
                    ),
                    (
                        7,
                        "lead_vocal",
                        "主唱天蓝",
                        (58, 134, 232),
                        TrackRoleCategory::LeadVocal,
                    ),
                    (
                        8,
                        "backing_vocal",
                        "和声靛蓝",
                        (94, 108, 226),
                        TrackRoleCategory::BackingVocal,
                    ),
                    (
                        9,
                        "strings",
                        "弦乐紫罗兰",
                        (148, 94, 219),
                        TrackRoleCategory::Strings,
                    ),
                    (
                        10,
                        "brass",
                        "铜管洋红",
                        (199, 86, 178),
                        TrackRoleCategory::Brass,
                    ),
                    (
                        11,
                        "woodwinds",
                        "木管玫瑰",
                        (212, 84, 128),
                        TrackRoleCategory::Woodwinds,
                    ),
                    (
                        12,
                        "sfx",
                        "音效湖蓝",
                        (68, 154, 176),
                        TrackRoleCategory::SoundFx,
                    ),
                    (
                        13,
                        "group",
                        "编组灰蓝",
                        (102, 126, 156),
                        TrackRoleCategory::GroupBus,
                    ),
                    (
                        14,
                        "fx_return",
                        "效果返回紫灰",
                        (128, 108, 164),
                        TrackRoleCategory::FxReturn,
                    ),
                    (
                        15,
                        "folder",
                        "文件夹石板",
                        (92, 104, 122),
                        TrackRoleCategory::Folder,
                    ),
                    (
                        16,
                        "master",
                        "总轨鎏金",
                        (196, 152, 68),
                        TrackRoleCategory::Master,
                    ),
                ],
            ),
            PalettePreset::ClassicConsoleWarm => build_preset_theme(
                "classic-console-warm",
                "经典模拟控台暖色主题",
                ThemeSurfaceMode::BroadcastDim,
                Rgba8::from_rgb(32, 29, 26),
                Rgba8::from_rgb(44, 40, 36),
                Rgba8::from_rgb(252, 248, 240),
                Rgba8::from_rgb(24, 20, 18),
                &[
                    (
                        1,
                        "drums",
                        "控台朱砂",
                        (196, 66, 54),
                        TrackRoleCategory::Drums,
                    ),
                    (
                        2,
                        "percussion",
                        "控台赤陶",
                        (204, 110, 56),
                        TrackRoleCategory::Percussion,
                    ),
                    (
                        3,
                        "bass",
                        "控台黄铜",
                        (198, 152, 62),
                        TrackRoleCategory::Bass,
                    ),
                    (
                        4,
                        "guitar",
                        "控台苔绿",
                        (126, 156, 72),
                        TrackRoleCategory::Guitar,
                    ),
                    (
                        5,
                        "keys",
                        "控台松绿",
                        (68, 148, 110),
                        TrackRoleCategory::Keys,
                    ),
                    (
                        6,
                        "synth",
                        "控台孔雀蓝",
                        (58, 138, 156),
                        TrackRoleCategory::Synth,
                    ),
                    (
                        7,
                        "lead_vocal",
                        "控台钴蓝",
                        (66, 116, 184),
                        TrackRoleCategory::LeadVocal,
                    ),
                    (
                        8,
                        "backing_vocal",
                        "控台绛紫",
                        (134, 88, 168),
                        TrackRoleCategory::BackingVocal,
                    ),
                    (
                        9,
                        "strings",
                        "控台绛红",
                        (166, 76, 108),
                        TrackRoleCategory::Strings,
                    ),
                    (
                        10,
                        "group",
                        "控台暖灰",
                        (118, 110, 102),
                        TrackRoleCategory::GroupBus,
                    ),
                    (
                        11,
                        "folder",
                        "控台胡桃",
                        (102, 86, 74),
                        TrackRoleCategory::Folder,
                    ),
                    (
                        12,
                        "master",
                        "控台香槟",
                        (184, 148, 86),
                        TrackRoleCategory::Master,
                    ),
                ],
            ),
            PalettePreset::HighContrastAccessible => build_preset_theme(
                "high-contrast-accessible",
                "高对比度无障碍色觉友好主题",
                ThemeSurfaceMode::HighContrastDark,
                Rgba8::from_rgb(10, 10, 12),
                Rgba8::from_rgb(20, 20, 24),
                Rgba8::from_rgb(255, 255, 255),
                Rgba8::from_rgb(0, 0, 0),
                &[
                    (
                        1,
                        "drums",
                        "朱红高对比",
                        (213, 94, 0),
                        TrackRoleCategory::Drums,
                    ),
                    (
                        2,
                        "bass",
                        "明黄高对比",
                        (240, 228, 66),
                        TrackRoleCategory::Bass,
                    ),
                    (
                        3,
                        "guitar",
                        "天青高对比",
                        (86, 180, 233),
                        TrackRoleCategory::Guitar,
                    ),
                    (
                        4,
                        "keys",
                        "蓝绿高对比",
                        (0, 158, 115),
                        TrackRoleCategory::Keys,
                    ),
                    (
                        5,
                        "lead_vocal",
                        "深蓝高对比",
                        (0, 114, 178),
                        TrackRoleCategory::LeadVocal,
                    ),
                    (
                        6,
                        "synth",
                        "品红高对比",
                        (204, 121, 167),
                        TrackRoleCategory::Synth,
                    ),
                    (
                        7,
                        "group",
                        "橙黄高对比",
                        (230, 159, 0),
                        TrackRoleCategory::GroupBus,
                    ),
                    (
                        8,
                        "master",
                        "纯白银灰",
                        (218, 224, 232),
                        TrackRoleCategory::Master,
                    ),
                ],
            ),
            PalettePreset::PastelMinimalLight => build_preset_theme(
                "pastel-minimal-light",
                "浅色日间极简粉彩主题",
                ThemeSurfaceMode::LightDaylight,
                Rgba8::from_rgb(245, 247, 250),
                Rgba8::from_rgb(235, 238, 244),
                Rgba8::from_rgb(255, 255, 255),
                Rgba8::from_rgb(22, 26, 34),
                &[
                    (
                        1,
                        "drums",
                        "珊瑚粉",
                        (234, 134, 133),
                        TrackRoleCategory::Drums,
                    ),
                    (
                        2,
                        "bass",
                        "杏子黄",
                        (242, 186, 118),
                        TrackRoleCategory::Bass,
                    ),
                    (
                        3,
                        "guitar",
                        "嫩芽绿",
                        (162, 210, 132),
                        TrackRoleCategory::Guitar,
                    ),
                    (
                        4,
                        "keys",
                        "薄荷青",
                        (118, 204, 186),
                        TrackRoleCategory::Keys,
                    ),
                    (
                        5,
                        "lead_vocal",
                        "晴空蓝",
                        (124, 178, 238),
                        TrackRoleCategory::LeadVocal,
                    ),
                    (
                        6,
                        "synth",
                        "薰衣草紫",
                        (174, 148, 232),
                        TrackRoleCategory::Synth,
                    ),
                    (
                        7,
                        "group",
                        "雾灰蓝",
                        (156, 170, 190),
                        TrackRoleCategory::GroupBus,
                    ),
                    (
                        8,
                        "master",
                        "柔金沙",
                        (214, 188, 126),
                        TrackRoleCategory::Master,
                    ),
                ],
            ),
            PalettePreset::NeonElectronicLive => build_preset_theme(
                "neon-electronic-live",
                "霓虹电音现场演出主题",
                ThemeSurfaceMode::DarkStudio,
                Rgba8::from_rgb(12, 13, 22),
                Rgba8::from_rgb(22, 24, 38),
                Rgba8::from_rgb(252, 254, 255),
                Rgba8::from_rgb(10, 12, 18),
                &[
                    (
                        1,
                        "drums",
                        "激光洋红",
                        (245, 42, 118),
                        TrackRoleCategory::Drums,
                    ),
                    (
                        2,
                        "bass",
                        "脉冲橙红",
                        (255, 112, 34),
                        TrackRoleCategory::Bass,
                    ),
                    (
                        3,
                        "synth",
                        "电光青",
                        (0, 222, 235),
                        TrackRoleCategory::Synth,
                    ),
                    (
                        4,
                        "keys",
                        "荧光酸绿",
                        (64, 235, 114),
                        TrackRoleCategory::Keys,
                    ),
                    (
                        5,
                        "lead_vocal",
                        "炫彩电蓝",
                        (52, 132, 255),
                        TrackRoleCategory::LeadVocal,
                    ),
                    (
                        6,
                        "sfx",
                        "紫外紫",
                        (176, 76, 255),
                        TrackRoleCategory::SoundFx,
                    ),
                    (
                        7,
                        "group",
                        "霓虹银蓝",
                        (110, 132, 188),
                        TrackRoleCategory::GroupBus,
                    ),
                    (
                        8,
                        "master",
                        "电光金",
                        (255, 206, 46),
                        TrackRoleCategory::Master,
                    ),
                ],
            ),
        }
    }

    pub fn validate(&self) -> Result<(), PaletteSpecError> {
        if self.theme_id.trim().is_empty() {
            return Err(PaletteSpecError::EmptyIdentifier {
                field: "主题标识".to_string(),
            });
        }
        if self.name.trim().is_empty() {
            return Err(PaletteSpecError::EmptyIdentifier {
                field: "主题名称".to_string(),
            });
        }
        if self.swatches.is_empty() || self.swatch_order.is_empty() {
            return Err(PaletteSpecError::EmptyPalette {
                theme_id: self.theme_id.clone(),
            });
        }
        let mut seen = BTreeSet::new();
        for id in &self.swatch_order {
            if !self.swatches.contains_key(id) {
                return Err(PaletteSpecError::SwatchNotFound { id: *id });
            }
            if !seen.insert(*id) {
                return Err(PaletteSpecError::DuplicateSwatchId { id: *id });
            }
        }
        for (id, swatch) in &self.swatches {
            if swatch.id != *id {
                return Err(PaletteSpecError::SwatchIdMismatch {
                    computed: *id,
                    actual: swatch.id,
                });
            }
            if swatch.code.trim().is_empty() {
                return Err(PaletteSpecError::EmptyIdentifier {
                    field: "色板代号".to_string(),
                });
            }
            if swatch.label_zh.trim().is_empty() {
                return Err(PaletteSpecError::EmptyIdentifier {
                    field: "色板中文名称".to_string(),
                });
            }
        }
        Ok(())
    }

    pub fn add_swatch(&mut self, swatch: PaletteSwatch) -> Result<(), PaletteSpecError> {
        if self.swatches.contains_key(&swatch.id) {
            return Err(PaletteSpecError::DuplicateSwatchId { id: swatch.id });
        }
        let id = swatch.id;
        self.swatches.insert(id, swatch);
        self.swatch_order.push(id);
        Ok(())
    }

    pub fn update_swatch_color(
        &mut self,
        id: PaletteSwatchId,
        new_color: Rgba8,
    ) -> Result<(), PaletteSpecError> {
        let Some(swatch) = self.swatches.get_mut(&id) else {
            return Err(PaletteSpecError::SwatchNotFound { id });
        };
        if swatch.locked {
            return Err(PaletteSpecError::SwatchLocked { id });
        }
        swatch.color = new_color;
        Ok(())
    }

    pub fn remove_swatch(
        &mut self,
        id: PaletteSwatchId,
    ) -> Result<PaletteSwatch, PaletteSpecError> {
        if self.swatches.len() <= 1 {
            return Err(PaletteSpecError::EmptyPalette {
                theme_id: self.theme_id.clone(),
            });
        }
        let Some(existing) = self.swatches.get(&id) else {
            return Err(PaletteSpecError::SwatchNotFound { id });
        };
        if existing.locked {
            return Err(PaletteSpecError::SwatchLocked { id });
        }
        self.swatch_order.retain(|item| *item != id);
        match self.swatches.remove(&id) {
            Some(removed) => Ok(removed),
            None => Err(PaletteSpecError::SwatchNotFound { id }),
        }
    }

    pub fn swatch_by_id(&self, id: PaletteSwatchId) -> Option<&PaletteSwatch> {
        self.swatches.get(&id)
    }

    pub fn swatch_by_code(&self, code: &str) -> Option<&PaletteSwatch> {
        self.swatches.values().find(|s| s.code == code)
    }

    pub fn swatch_for_role(&self, role: TrackRoleCategory) -> Option<&PaletteSwatch> {
        for id in &self.swatch_order {
            if let Some(swatch) = self.swatches.get(id)
                && swatch.semantic_group == role
            {
                return Some(swatch);
            }
        }
        None
    }

    pub fn swatch_at_cycle(&self, index: usize) -> Result<&PaletteSwatch, PaletteSpecError> {
        if self.swatch_order.is_empty() {
            return Err(PaletteSpecError::EmptyPalette {
                theme_id: self.theme_id.clone(),
            });
        }
        let id = self.swatch_order[index % self.swatch_order.len()];
        self.swatches
            .get(&id)
            .ok_or(PaletteSpecError::SwatchNotFound { id })
    }

    pub fn select_readable_foreground(
        &self,
        background: Rgba8,
        preferred: Option<Rgba8>,
        standard: ContrastStandard,
    ) -> (Rgba8, u32, bool) {
        let min_ratio = standard.min_ratio_centi();
        if let Some(pref) = preferred {
            let ratio = pref.contrast_ratio_centi(background);
            if ratio >= min_ratio {
                return (pref, ratio, true);
            }
        }
        let light_ratio = self.clip_label_light.contrast_ratio_centi(background);
        let dark_ratio = self.clip_label_dark.contrast_ratio_centi(background);
        if light_ratio >= dark_ratio {
            (self.clip_label_light, light_ratio, light_ratio >= min_ratio)
        } else {
            (self.clip_label_dark, dark_ratio, dark_ratio >= min_ratio)
        }
    }

    pub fn audit_accessibility(
        &self,
        standard: ContrastStandard,
        cvd_modes: &[ColorBlindnessMode],
        min_pair_distance_centi: u32,
    ) -> PaletteAccessibilityReport {
        let mut issues = Vec::new();
        let mut contrast_pass_count = 0usize;
        let mut min_fg_contrast = u32::MAX;
        let mut min_cvd_dist = u32::MAX;

        for id in &self.swatch_order {
            if let Some(swatch) = self.swatches.get(id) {
                let (_, ratio, ok) = self.select_readable_foreground(
                    swatch.color,
                    swatch.preferred_foreground,
                    standard,
                );
                if ratio < min_fg_contrast {
                    min_fg_contrast = ratio;
                }
                if ok {
                    contrast_pass_count += 1;
                } else {
                    issues.push(AccessibilityIssue {
                        swatch_a: swatch.id,
                        swatch_b: None,
                        mode: ColorBlindnessMode::Normal,
                        detail_zh: format!(
                            "色板「{}」前景文字对比度为 {:.2}:1，低于标准 {:.2}:1",
                            swatch.label_zh,
                            f64::from(ratio) / 100.0,
                            f64::from(standard.min_ratio_centi()) / 100.0
                        ),
                    });
                }
            }
        }

        let ordered: Vec<&PaletteSwatch> = self
            .swatch_order
            .iter()
            .filter_map(|id| self.swatches.get(id))
            .collect();

        for &mode in cvd_modes {
            for i in 0..ordered.len() {
                for j in (i + 1)..ordered.len() {
                    let a = ordered[i];
                    let b = ordered[j];
                    let sim_a = a.color.simulate_cvd(mode);
                    let sim_b = b.color.simulate_cvd(mode);
                    let dist = sim_a.perceptual_distance_centi(sim_b);
                    if dist < min_cvd_dist {
                        min_cvd_dist = dist;
                    }
                    if dist < min_pair_distance_centi {
                        issues.push(AccessibilityIssue {
                            swatch_a: a.id,
                            swatch_b: Some(b.id),
                            mode,
                            detail_zh: format!(
                                "色板「{}」与「{}」在 {:?} 视觉模式下的感知距离为 {:.2}，低于阈值 {:.2}",
                                a.label_zh,
                                b.label_zh,
                                mode,
                                f64::from(dist) / 100.0,
                                f64::from(min_pair_distance_centi) / 100.0
                            ),
                        });
                    }
                }
            }
        }

        if min_fg_contrast == u32::MAX {
            min_fg_contrast = 0;
        }
        if min_cvd_dist == u32::MAX {
            min_cvd_dist = 0;
        }

        PaletteAccessibilityReport {
            total_swatches: ordered.len(),
            contrast_pass_count,
            min_foreground_contrast_centi: min_fg_contrast,
            min_cvd_distance_centi: min_cvd_dist,
            issues,
        }
    }
}

fn build_preset_theme(
    theme_id: &str,
    name: &str,
    surface_mode: ThemeSurfaceMode,
    canvas_background: Rgba8,
    track_header_background: Rgba8,
    clip_label_light: Rgba8,
    clip_label_dark: Rgba8,
    entries: &[(u32, &str, &str, (u8, u8, u8), TrackRoleCategory)],
) -> ColorPaletteTheme {
    let mut swatches = BTreeMap::new();
    let mut swatch_order = Vec::with_capacity(entries.len());
    for &(id_raw, code, label_zh, (r, g, b), group) in entries {
        let id = PaletteSwatchId(id_raw);
        let swatch = PaletteSwatch {
            id,
            code: code.to_string(),
            label_zh: label_zh.to_string(),
            color: Rgba8::from_rgb(r, g, b),
            semantic_group: group,
            preferred_foreground: None,
            locked: false,
        };
        swatches.insert(id, swatch);
        swatch_order.push(id);
    }
    ColorPaletteTheme {
        theme_id: theme_id.to_string(),
        name: name.to_string(),
        surface_mode,
        canvas_background,
        track_header_background,
        clip_label_light,
        clip_label_dark,
        swatches,
        swatch_order,
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MatchCondition {
    TrackRoleIs(TrackRoleCategory),
    TrackNameContains(String),
    TrackNamePrefix(String),
    HasTag(String),
    UnderFolder(u32),
    RoutedToBus(u32),
    AllOf(Vec<MatchCondition>),
    AnyOf(Vec<MatchCondition>),
    Not(Box<MatchCondition>),
}

impl MatchCondition {
    pub fn validate(&self, depth: usize) -> Result<(), PaletteSpecError> {
        if depth > 8 {
            return Err(PaletteSpecError::RuleConditionDepthExceeded { max_depth: 8 });
        }
        match self {
            Self::TrackRoleIs(_) | Self::UnderFolder(_) | Self::RoutedToBus(_) => Ok(()),
            Self::TrackNameContains(text) | Self::TrackNamePrefix(text) => {
                if text.trim().is_empty() {
                    Err(PaletteSpecError::EmptyIdentifier {
                        field: "轨道名称匹配模式".to_string(),
                    })
                } else {
                    Ok(())
                }
            }
            Self::HasTag(tag) => {
                if tag.trim().is_empty() {
                    Err(PaletteSpecError::EmptyIdentifier {
                        field: "轨道标签".to_string(),
                    })
                } else {
                    Ok(())
                }
            }
            Self::AllOf(list) | Self::AnyOf(list) => {
                if list.is_empty() {
                    return Err(PaletteSpecError::EmptyCompositeCondition);
                }
                for child in list {
                    child.validate(depth + 1)?;
                }
                Ok(())
            }
            Self::Not(inner) => inner.validate(depth + 1),
        }
    }

    pub fn matches(&self, track: &TrackDescriptor) -> bool {
        match self {
            Self::TrackRoleIs(role) => track.role == *role,
            Self::TrackNameContains(needle) => contains_case_insensitive(&track.name, needle),
            Self::TrackNamePrefix(prefix) => starts_with_case_insensitive(&track.name, prefix),
            Self::HasTag(tag) => track.tags.contains(tag),
            Self::UnderFolder(folder_id) => track.folder_id == Some(*folder_id),
            Self::RoutedToBus(bus_id) => track.bus_id == Some(*bus_id),
            Self::AllOf(list) => list.iter().all(|c| c.matches(track)),
            Self::AnyOf(list) => list.iter().any(|c| c.matches(track)),
            Self::Not(inner) => !inner.matches(track),
        }
    }
}

fn contains_case_insensitive(haystack: &str, needle: &str) -> bool {
    let h = haystack.to_ascii_lowercase();
    let n = needle.to_ascii_lowercase();
    h.contains(&n)
}

fn starts_with_case_insensitive(haystack: &str, prefix: &str) -> bool {
    let h = haystack.to_ascii_lowercase();
    let p = prefix.to_ascii_lowercase();
    h.starts_with(&p)
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TintAction {
    AssignSwatch(PaletteSwatchId),
    AssignRgb(Rgba8),
    InheritParentFolder {
        hue_offset_deg: i16,
        lightness_step_permille: i16,
        saturation_delta_permille: i16,
    },
    InheritRoutedBus {
        lightness_delta_permille: i16,
    },
    CyclePaletteOffset {
        start_index: usize,
        step: usize,
    },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AutoTintRule {
    pub rule_id: u32,
    pub name: String,
    pub priority: i32,
    pub enabled: bool,
    pub condition: MatchCondition,
    pub action: TintAction,
    pub clip_policy: Option<ClipColorPolicy>,
}

impl AutoTintRule {
    pub fn validate(&self) -> Result<(), PaletteSpecError> {
        if self.name.trim().is_empty() {
            return Err(PaletteSpecError::EmptyIdentifier {
                field: "自动着色规则名称".to_string(),
            });
        }
        self.condition.validate(0)?;
        if let TintAction::CyclePaletteOffset { step, .. } = self.action
            && step == 0
        {
            return Err(PaletteSpecError::InvalidPermilleRange {
                field: "调色板循环步长".to_string(),
                value: 0,
                min: 1,
                max: 256,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FolderCascadePolicy {
    pub enabled: bool,
    pub max_depth: u8,
    pub hue_step_per_depth_deg: i16,
    pub lightness_step_per_depth_permille: i16,
    pub saturation_step_per_depth_permille: i16,
    pub override_manual_children: bool,
}

impl Default for FolderCascadePolicy {
    fn default() -> Self {
        Self {
            enabled: true,
            max_depth: 6,
            hue_step_per_depth_deg: 6,
            lightness_step_per_depth_permille: 45,
            saturation_step_per_depth_permille: -35,
            override_manual_children: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AutoTintEngineConfig {
    pub respect_manual_override: bool,
    pub respect_pinned_swatch: bool,
    pub default_clip_policy: ClipColorPolicy,
    pub folder_cascade: FolderCascadePolicy,
    pub contrast_standard: ContrastStandard,
    pub muted_saturation_scale_permille: u16,
    pub muted_lightness_delta_permille: i16,
    pub frozen_hue_target_deg: u16,
    pub frozen_blend_permille: u16,
    pub disabled_alpha: u8,
    pub selected_lightness_boost_permille: i16,
}

impl Default for AutoTintEngineConfig {
    fn default() -> Self {
        Self {
            respect_manual_override: true,
            respect_pinned_swatch: true,
            default_clip_policy: ClipColorPolicy::FollowTrackTinted {
                lightness_delta_permille: 55,
                saturation_delta_permille: -40,
            },
            folder_cascade: FolderCascadePolicy::default(),
            contrast_standard: ContrastStandard::WcagAaNormal,
            muted_saturation_scale_permille: 300,
            muted_lightness_delta_permille: -80,
            frozen_hue_target_deg: 205,
            frozen_blend_permille: 380,
            disabled_alpha: 110,
            selected_lightness_boost_permille: 65,
        }
    }
}

impl AutoTintEngineConfig {
    pub fn validate(&self) -> Result<(), PaletteSpecError> {
        if self.muted_saturation_scale_permille > 1000 {
            return Err(PaletteSpecError::InvalidPermilleRange {
                field: "静音饱和度缩放千分比".to_string(),
                value: i32::from(self.muted_saturation_scale_permille),
                min: 0,
                max: 1000,
            });
        }
        if self.frozen_blend_permille > 1000 {
            return Err(PaletteSpecError::InvalidPermilleRange {
                field: "冻结冰蓝混色千分比".to_string(),
                value: i32::from(self.frozen_blend_permille),
                min: 0,
                max: 1000,
            });
        }
        if self.frozen_hue_target_deg >= 360 {
            return Err(PaletteSpecError::InvalidHslRange {
                field: "冻结目标色相角度".to_string(),
                value: self.frozen_hue_target_deg,
                max_exclusive_or_inclusive: 359,
            });
        }
        if self.muted_lightness_delta_permille < -1000 || self.muted_lightness_delta_permille > 1000
        {
            return Err(PaletteSpecError::InvalidPermilleRange {
                field: "静音亮度偏移千分比".to_string(),
                value: i32::from(self.muted_lightness_delta_permille),
                min: -1000,
                max: 1000,
            });
        }
        if self.selected_lightness_boost_permille < -1000
            || self.selected_lightness_boost_permille > 1000
        {
            return Err(PaletteSpecError::InvalidPermilleRange {
                field: "选中亮度增益千分比".to_string(),
                value: i32::from(self.selected_lightness_boost_permille),
                min: -1000,
                max: 1000,
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TrackDescriptor {
    pub track_id: u32,
    pub name: String,
    pub role: TrackRoleCategory,
    pub folder_id: Option<u32>,
    pub bus_id: Option<u32>,
    pub creation_index: usize,
    pub tags: BTreeSet<String>,
    pub manual_color: Option<Rgba8>,
    pub pinned_swatch: Option<PaletteSwatchId>,
    pub state: TrackStateFlags,
}

impl TrackDescriptor {
    pub fn new(
        track_id: u32,
        name: impl Into<String>,
        role: TrackRoleCategory,
        creation_index: usize,
    ) -> Result<Self, PaletteSpecError> {
        let name_str = name.into();
        if name_str.trim().is_empty() {
            return Err(PaletteSpecError::EmptyIdentifier {
                field: "轨道名称".to_string(),
            });
        }
        Ok(Self {
            track_id,
            name: name_str,
            role,
            folder_id: None,
            bus_id: None,
            creation_index,
            tags: BTreeSet::new(),
            manual_color: None,
            pinned_swatch: None,
            state: TrackStateFlags::default(),
        })
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ClipDescriptor {
    pub clip_id: u64,
    pub track_id: u32,
    pub name: String,
    pub kind: ClipKind,
    pub take_index: u8,
    pub muted: bool,
    pub locked: bool,
    pub policy_override: Option<ClipColorPolicy>,
}

impl ClipDescriptor {
    pub fn new(
        clip_id: u64,
        track_id: u32,
        name: impl Into<String>,
        kind: ClipKind,
    ) -> Result<Self, PaletteSpecError> {
        let name_str = name.into();
        if name_str.trim().is_empty() {
            return Err(PaletteSpecError::EmptyIdentifier {
                field: "片段名称".to_string(),
            });
        }
        Ok(Self {
            clip_id,
            track_id,
            name: name_str,
            kind,
            take_index: 0,
            muted: false,
            locked: false,
            policy_override: None,
        })
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ResolvedTrackColor {
    pub track_id: u32,
    pub base_color: Rgba8,
    pub display_color: Rgba8,
    pub header_accent: Rgba8,
    pub waveform_tint: Rgba8,
    pub foreground_text: Rgba8,
    pub contrast_ratio_centi: u32,
    pub meets_contrast: bool,
    pub source: TrackColorSource,
    pub matched_rule_id: Option<u32>,
    pub effective_clip_policy: ClipColorPolicy,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ResolvedClipColor {
    pub clip_id: u64,
    pub track_id: u32,
    pub body_color: Rgba8,
    pub border_color: Rgba8,
    pub content_tint: Rgba8,
    pub label_color: Rgba8,
    pub contrast_ratio_centi: u32,
    pub meets_contrast: bool,
    pub applied_policy: ClipColorPolicy,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ThemeMigrationEntry {
    pub track_id: u32,
    pub old_swatch: Option<PaletteSwatchId>,
    pub new_swatch: Option<PaletteSwatchId>,
    pub preserved_manual: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ThemeMigrationReport {
    pub from_theme_id: String,
    pub to_theme_id: String,
    pub remapped_tracks: usize,
    pub preserved_manual_tracks: usize,
    pub entries: Vec<ThemeMigrationEntry>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PaletteDiffEntry {
    pub track_id: u32,
    pub before: Option<Rgba8>,
    pub after: Option<Rgba8>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PaletteDiffReport {
    pub changed_tracks: Vec<PaletteDiffEntry>,
    pub unchanged_count: usize,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PaletteManifest {
    pub theme_id: String,
    pub swatch_count: usize,
    pub rule_count: usize,
    pub track_count: usize,
    pub clip_count: usize,
    pub resolved_track_hex: BTreeMap<u32, String>,
    pub resolved_clip_hex: BTreeMap<u64, String>,
    pub fnv1a_checksum: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectColorPaletteManager {
    theme: ColorPaletteTheme,
    config: AutoTintEngineConfig,
    rules: BTreeMap<u32, AutoTintRule>,
    tracks: BTreeMap<u32, TrackDescriptor>,
    clips: BTreeMap<u64, ClipDescriptor>,
}

impl ProjectColorPaletteManager {
    pub fn new(
        theme: ColorPaletteTheme,
        config: AutoTintEngineConfig,
    ) -> Result<Self, PaletteSpecError> {
        theme.validate()?;
        config.validate()?;
        Ok(Self {
            theme,
            config,
            rules: BTreeMap::new(),
            tracks: BTreeMap::new(),
            clips: BTreeMap::new(),
        })
    }

    pub fn with_preset(preset: PalettePreset) -> Result<Self, PaletteSpecError> {
        Self::new(
            ColorPaletteTheme::from_preset(preset),
            AutoTintEngineConfig::default(),
        )
    }

    pub fn theme(&self) -> &ColorPaletteTheme {
        &self.theme
    }

    pub fn theme_mut(&mut self) -> &mut ColorPaletteTheme {
        &mut self.theme
    }

    pub fn config(&self) -> AutoTintEngineConfig {
        self.config
    }

    pub fn set_config(&mut self, config: AutoTintEngineConfig) -> Result<(), PaletteSpecError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn add_rule(&mut self, rule: AutoTintRule) -> Result<(), PaletteSpecError> {
        rule.validate()?;
        if self.rules.contains_key(&rule.rule_id) {
            return Err(PaletteSpecError::DuplicateRuleId {
                rule_id: rule.rule_id,
            });
        }
        self.rules.insert(rule.rule_id, rule);
        Ok(())
    }

    pub fn set_rule_enabled(
        &mut self,
        rule_id: u32,
        enabled: bool,
    ) -> Result<(), PaletteSpecError> {
        let Some(rule) = self.rules.get_mut(&rule_id) else {
            return Err(PaletteSpecError::RuleNotFound { rule_id });
        };
        rule.enabled = enabled;
        Ok(())
    }

    pub fn remove_rule(&mut self, rule_id: u32) -> Result<AutoTintRule, PaletteSpecError> {
        self.rules
            .remove(&rule_id)
            .ok_or(PaletteSpecError::RuleNotFound { rule_id })
    }

    pub fn add_default_studio_rules(&mut self) -> Result<(), PaletteSpecError> {
        let presets: &[(u32, &str, i32, MatchCondition, &str)] = &[
            (
                101,
                "底鼓与军鼓关键词自动着色",
                90,
                MatchCondition::AnyOf(vec![
                    MatchCondition::TrackNameContains("kick".to_string()),
                    MatchCondition::TrackNameContains("snare".to_string()),
                    MatchCondition::TrackNameContains("鼓".to_string()),
                ]),
                "drums",
            ),
            (
                102,
                "人声与主唱关键词自动着色",
                85,
                MatchCondition::AnyOf(vec![
                    MatchCondition::TrackNameContains("vocal".to_string()),
                    MatchCondition::TrackNameContains("vox".to_string()),
                    MatchCondition::TrackNameContains("人声".to_string()),
                ]),
                "lead_vocal",
            ),
            (
                103,
                "贝斯关键词自动着色",
                80,
                MatchCondition::AnyOf(vec![
                    MatchCondition::TrackNameContains("bass".to_string()),
                    MatchCondition::TrackNameContains("贝斯".to_string()),
                ]),
                "bass",
            ),
            (
                104,
                "总轨固定鎏金着色",
                100,
                MatchCondition::TrackRoleIs(TrackRoleCategory::Master),
                "master",
            ),
        ];
        for (rule_id, name, priority, condition, code) in presets {
            if let Some(swatch) = self.theme.swatch_by_code(code) {
                let rule = AutoTintRule {
                    rule_id: *rule_id,
                    name: (*name).to_string(),
                    priority: *priority,
                    enabled: true,
                    condition: condition.clone(),
                    action: TintAction::AssignSwatch(swatch.id),
                    clip_policy: None,
                };
                self.add_rule(rule)?;
            }
        }
        Ok(())
    }

    pub fn register_track(&mut self, track: TrackDescriptor) -> Result<(), PaletteSpecError> {
        if self.tracks.contains_key(&track.track_id) {
            return Err(PaletteSpecError::DuplicateTrackId {
                track_id: track.track_id,
            });
        }
        if let Some(swatch_id) = track.pinned_swatch
            && !self.theme.swatches.contains_key(&swatch_id)
        {
            return Err(PaletteSpecError::SwatchNotFound { id: swatch_id });
        }
        self.tracks.insert(track.track_id, track);
        Ok(())
    }

    pub fn track_mut(&mut self, track_id: u32) -> Result<&mut TrackDescriptor, PaletteSpecError> {
        self.tracks
            .get_mut(&track_id)
            .ok_or(PaletteSpecError::TrackNotFound { track_id })
    }

    pub fn register_clip(&mut self, clip: ClipDescriptor) -> Result<(), PaletteSpecError> {
        if self.clips.contains_key(&clip.clip_id) {
            return Err(PaletteSpecError::DuplicateClipId {
                clip_id: clip.clip_id,
            });
        }
        if !self.tracks.contains_key(&clip.track_id) {
            return Err(PaletteSpecError::TrackNotFound {
                track_id: clip.track_id,
            });
        }
        if let Some(ClipColorPolicy::ManualClipSwatch(swatch_id)) = clip.policy_override
            && !self.theme.swatches.contains_key(&swatch_id)
        {
            return Err(PaletteSpecError::SwatchNotFound { id: swatch_id });
        }
        self.clips.insert(clip.clip_id, clip);
        Ok(())
    }

    pub fn clip_mut(&mut self, clip_id: u64) -> Result<&mut ClipDescriptor, PaletteSpecError> {
        self.clips
            .get_mut(&clip_id)
            .ok_or(PaletteSpecError::ClipNotFound { clip_id })
    }

    pub fn recolor_tracks_by_gradient(
        &mut self,
        track_ids: &[u32],
        start_color: Rgba8,
        end_color: Rgba8,
    ) -> Result<BTreeMap<u32, Rgba8>, PaletteSpecError> {
        if track_ids.is_empty() {
            return Err(PaletteSpecError::InvalidGradientRange { count: 0 });
        }
        for &tid in track_ids {
            if !self.tracks.contains_key(&tid) {
                return Err(PaletteSpecError::TrackNotFound { track_id: tid });
            }
        }
        let mut applied = BTreeMap::new();
        let last_idx = track_ids.len().saturating_sub(1);
        for (idx, &tid) in track_ids.iter().enumerate() {
            let weight = if last_idx == 0 {
                0
            } else {
                ((idx * 1000 + last_idx / 2) / last_idx).min(1000) as u16
            };
            let color = start_color.lerp(end_color, weight)?;
            if let Some(track) = self.tracks.get_mut(&tid) {
                track.manual_color = Some(color);
                track.pinned_swatch = None;
            }
            applied.insert(tid, color);
        }
        Ok(applied)
    }

    pub fn resolve_track(&self, track_id: u32) -> Result<ResolvedTrackColor, PaletteSpecError> {
        let mut visiting = BTreeSet::new();
        self.resolve_track_inner(track_id, &mut visiting, 0)
    }

    fn resolve_track_inner(
        &self,
        track_id: u32,
        visiting: &mut BTreeSet<u32>,
        depth: u8,
    ) -> Result<ResolvedTrackColor, PaletteSpecError> {
        if !visiting.insert(track_id) {
            return Err(PaletteSpecError::FolderCycleDetected { track_id });
        }
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(PaletteSpecError::TrackNotFound { track_id })?;

        let mut preferred_fg: Option<Rgba8> = None;
        let mut matched_rule_id: Option<u32> = None;
        let mut effective_clip_policy = self.config.default_clip_policy;

        let (base_color, source) = if self.config.respect_manual_override
            && let Some(manual) = track.manual_color
            && !(self.config.folder_cascade.enabled
                && self.config.folder_cascade.override_manual_children
                && track.folder_id.is_some())
        {
            (manual, TrackColorSource::ManualOverride(manual))
        } else if self.config.respect_pinned_swatch
            && let Some(swatch_id) = track.pinned_swatch
        {
            let swatch = self
                .theme
                .swatch_by_id(swatch_id)
                .ok_or(PaletteSpecError::SwatchNotFound { id: swatch_id })?;
            preferred_fg = swatch.preferred_foreground;
            (swatch.color, TrackColorSource::SwatchPin(swatch_id))
        } else if let Some(rule) = self.find_best_rule(track) {
            matched_rule_id = Some(rule.rule_id);
            if let Some(cp) = rule.clip_policy {
                effective_clip_policy = cp;
            }
            let (color, fg_opt) = self.evaluate_rule_action(rule.action, track, visiting, depth)?;
            preferred_fg = fg_opt;
            (color, TrackColorSource::AutoRule(rule.rule_id))
        } else if self.config.folder_cascade.enabled
            && depth < self.config.folder_cascade.max_depth
            && let Some(folder_id) = track.folder_id
            && self.tracks.contains_key(&folder_id)
        {
            let parent_res = self.resolve_track_inner(folder_id, visiting, depth + 1)?;
            let shifted = parent_res
                .base_color
                .to_hsl()
                .shift(
                    self.config.folder_cascade.hue_step_per_depth_deg,
                    self.config
                        .folder_cascade
                        .saturation_step_per_depth_permille,
                    self.config.folder_cascade.lightness_step_per_depth_permille,
                )
                .to_rgba(parent_res.base_color.a);
            (shifted, TrackColorSource::FolderCascade(folder_id))
        } else if let Some(role_swatch) = self.theme.swatch_for_role(track.role) {
            preferred_fg = role_swatch.preferred_foreground;
            (role_swatch.color, TrackColorSource::RoleDefault(track.role))
        } else {
            let swatch = self.theme.swatch_at_cycle(track.creation_index)?;
            preferred_fg = swatch.preferred_foreground;
            (
                swatch.color,
                TrackColorSource::PaletteCycle(track.creation_index),
            )
        };

        visiting.remove(&track_id);

        let display_color = self.apply_track_state_modifiers(base_color, track.state)?;
        let header_accent = display_color
            .to_hsl()
            .shift(0, 60, -70)
            .to_rgba(display_color.a);
        let waveform_tint = display_color
            .to_hsl()
            .shift(0, -40, 120)
            .to_rgba(display_color.a);

        let composited_bg = display_color.blend_over(self.theme.track_header_background);
        let (foreground_text, contrast_ratio_centi, meets_contrast) = self
            .theme
            .select_readable_foreground(composited_bg, preferred_fg, self.config.contrast_standard);

        Ok(ResolvedTrackColor {
            track_id,
            base_color,
            display_color,
            header_accent,
            waveform_tint,
            foreground_text,
            contrast_ratio_centi,
            meets_contrast,
            source,
            matched_rule_id,
            effective_clip_policy,
        })
    }

    fn find_best_rule(&self, track: &TrackDescriptor) -> Option<&AutoTintRule> {
        let mut best: Option<&AutoTintRule> = None;
        for rule in self.rules.values() {
            if !rule.enabled || !rule.condition.matches(track) {
                continue;
            }
            match best {
                None => best = Some(rule),
                Some(current) => {
                    if rule.priority > current.priority
                        || (rule.priority == current.priority && rule.rule_id < current.rule_id)
                    {
                        best = Some(rule);
                    }
                }
            }
        }
        best
    }

    fn evaluate_rule_action(
        &self,
        action: TintAction,
        track: &TrackDescriptor,
        visiting: &mut BTreeSet<u32>,
        depth: u8,
    ) -> Result<(Rgba8, Option<Rgba8>), PaletteSpecError> {
        match action {
            TintAction::AssignSwatch(swatch_id) => {
                let swatch = self
                    .theme
                    .swatch_by_id(swatch_id)
                    .ok_or(PaletteSpecError::SwatchNotFound { id: swatch_id })?;
                Ok((swatch.color, swatch.preferred_foreground))
            }
            TintAction::AssignRgb(color) => Ok((color, None)),
            TintAction::InheritParentFolder {
                hue_offset_deg,
                lightness_step_permille,
                saturation_delta_permille,
            } => {
                if let Some(folder_id) = track.folder_id
                    && self.tracks.contains_key(&folder_id)
                {
                    let parent = self.resolve_track_inner(folder_id, visiting, depth + 1)?;
                    let c = parent
                        .base_color
                        .to_hsl()
                        .shift(
                            hue_offset_deg,
                            saturation_delta_permille,
                            lightness_step_permille,
                        )
                        .to_rgba(parent.base_color.a);
                    Ok((c, None))
                } else {
                    let swatch = self.theme.swatch_at_cycle(track.creation_index)?;
                    Ok((swatch.color, swatch.preferred_foreground))
                }
            }
            TintAction::InheritRoutedBus {
                lightness_delta_permille,
            } => {
                if let Some(bus_id) = track.bus_id
                    && self.tracks.contains_key(&bus_id)
                {
                    let bus = self.resolve_track_inner(bus_id, visiting, depth + 1)?;
                    let c = bus
                        .base_color
                        .to_hsl()
                        .shift(0, 0, lightness_delta_permille)
                        .to_rgba(bus.base_color.a);
                    Ok((c, None))
                } else {
                    let swatch = self.theme.swatch_at_cycle(track.creation_index)?;
                    Ok((swatch.color, swatch.preferred_foreground))
                }
            }
            TintAction::CyclePaletteOffset { start_index, step } => {
                let idx = start_index.saturating_add(track.creation_index.saturating_mul(step));
                let swatch = self.theme.swatch_at_cycle(idx)?;
                Ok((swatch.color, swatch.preferred_foreground))
            }
        }
    }

    fn apply_track_state_modifiers(
        &self,
        base: Rgba8,
        state: TrackStateFlags,
    ) -> Result<Rgba8, PaletteSpecError> {
        let mut color = base;
        if state.frozen {
            let ice = HslColor::new(self.config.frozen_hue_target_deg, 650, 680)?.to_rgba(color.a);
            color = color.lerp(ice, self.config.frozen_blend_permille)?;
        }
        if state.muted {
            color = color
                .to_hsl()
                .scale_saturation(self.config.muted_saturation_scale_permille)
                .shift(0, 0, self.config.muted_lightness_delta_permille)
                .to_rgba(color.a);
        }
        if state.selected {
            color = color
                .to_hsl()
                .shift(0, 40, self.config.selected_lightness_boost_permille)
                .to_rgba(color.a);
        }
        if state.disabled {
            color = color.with_alpha(self.config.disabled_alpha);
        }
        Ok(color)
    }

    pub fn resolve_all_tracks(
        &self,
    ) -> Result<BTreeMap<u32, ResolvedTrackColor>, PaletteSpecError> {
        let mut out = BTreeMap::new();
        for &tid in self.tracks.keys() {
            let resolved = self.resolve_track(tid)?;
            out.insert(tid, resolved);
        }
        Ok(out)
    }

    pub fn resolve_clip(&self, clip_id: u64) -> Result<ResolvedClipColor, PaletteSpecError> {
        let clip = self
            .clips
            .get(&clip_id)
            .ok_or(PaletteSpecError::ClipNotFound { clip_id })?;
        let track_resolved = self.resolve_track(clip.track_id)?;
        let policy = match clip.policy_override {
            Some(p) => p,
            None => track_resolved.effective_clip_policy,
        };

        let mut body = match policy {
            ClipColorPolicy::FollowTrack => track_resolved.display_color,
            ClipColorPolicy::FollowTrackTinted {
                lightness_delta_permille,
                saturation_delta_permille,
            } => track_resolved
                .display_color
                .to_hsl()
                .shift(0, saturation_delta_permille, lightness_delta_permille)
                .to_rgba(track_resolved.display_color.a),
            ClipColorPolicy::FollowTrackWithTakeVariation {
                hue_step_deg,
                max_steps,
            } => {
                let effective_steps = if max_steps == 0 {
                    0
                } else {
                    i16::from(clip.take_index % max_steps)
                };
                let delta_h = hue_step_deg.saturating_mul(effective_steps);
                let delta_l = if clip.take_index % 2 == 1 { 35 } else { -20 };
                track_resolved
                    .display_color
                    .to_hsl()
                    .shift(delta_h, 0, delta_l)
                    .to_rgba(track_resolved.display_color.a)
            }
            ClipColorPolicy::ManualClipColor(c) => c,
            ClipColorPolicy::ManualClipSwatch(swatch_id) => {
                let swatch = self
                    .theme
                    .swatch_by_id(swatch_id)
                    .ok_or(PaletteSpecError::SwatchNotFound { id: swatch_id })?;
                swatch.color
            }
            ClipColorPolicy::AccentByClipKind => {
                let (dh, ds, dl) = match clip.kind {
                    ClipKind::Audio => (0, 0, 20),
                    ClipKind::Midi => (12, 80, 45),
                    ClipKind::Pattern => (-15, 110, 55),
                    ClipKind::TakeLane => (24, -40, 30),
                    ClipKind::FrozenBounce => (0, -180, 90),
                    ClipKind::Automation => (-28, -90, 75),
                };
                track_resolved
                    .display_color
                    .to_hsl()
                    .shift(dh, ds, dl)
                    .to_rgba(track_resolved.display_color.a)
            }
        };

        if clip.muted {
            body = body
                .to_hsl()
                .scale_saturation(self.config.muted_saturation_scale_permille)
                .shift(0, 0, -65)
                .to_rgba(body.a);
        }

        let border_color = if clip.locked {
            body.to_hsl().shift(0, -120, -140).to_rgba(255)
        } else {
            body.to_hsl().shift(0, 40, -110).to_rgba(255)
        };
        let content_tint = body.to_hsl().shift(0, -30, 140).to_rgba(body.a);
        let composited = body.blend_over(self.theme.canvas_background);
        let (label_color, contrast_ratio_centi, meets_contrast) = self
            .theme
            .select_readable_foreground(composited, None, self.config.contrast_standard);

        Ok(ResolvedClipColor {
            clip_id,
            track_id: clip.track_id,
            body_color: body,
            border_color,
            content_tint,
            label_color,
            contrast_ratio_centi,
            meets_contrast,
            applied_policy: policy,
        })
    }

    pub fn resolve_all_clips(&self) -> Result<BTreeMap<u64, ResolvedClipColor>, PaletteSpecError> {
        let mut out = BTreeMap::new();
        for &cid in self.clips.keys() {
            let resolved = self.resolve_clip(cid)?;
            out.insert(cid, resolved);
        }
        Ok(out)
    }

    pub fn migrate_theme(
        &mut self,
        new_theme: ColorPaletteTheme,
        preserve_manual_overrides: bool,
    ) -> Result<ThemeMigrationReport, PaletteSpecError> {
        new_theme.validate()?;
        let from_theme_id = self.theme.theme_id.clone();
        let to_theme_id = new_theme.theme_id.clone();
        let mut entries = Vec::new();
        let mut remapped_tracks = 0usize;
        let mut preserved_manual_tracks = 0usize;

        for track in self.tracks.values_mut() {
            if track.manual_color.is_some() {
                if preserve_manual_overrides {
                    preserved_manual_tracks += 1;
                    entries.push(ThemeMigrationEntry {
                        track_id: track.track_id,
                        old_swatch: track.pinned_swatch,
                        new_swatch: track.pinned_swatch,
                        preserved_manual: true,
                    });
                    continue;
                } else {
                    track.manual_color = None;
                }
            }
            if let Some(old_swatch_id) = track.pinned_swatch {
                let target_id = if let Some(old_swatch) = self.theme.swatch_by_id(old_swatch_id) {
                    if let Some(by_code) = new_theme.swatch_by_code(&old_swatch.code) {
                        Some(by_code.id)
                    } else if let Some(by_role) =
                        new_theme.swatch_for_role(old_swatch.semantic_group)
                    {
                        Some(by_role.id)
                    } else {
                        find_nearest_swatch_id(&new_theme, old_swatch.color)
                    }
                } else {
                    new_theme.swatch_order.first().copied()
                };
                track.pinned_swatch = target_id;
                remapped_tracks += 1;
                entries.push(ThemeMigrationEntry {
                    track_id: track.track_id,
                    old_swatch: Some(old_swatch_id),
                    new_swatch: target_id,
                    preserved_manual: false,
                });
            }
        }

        for rule in self.rules.values_mut() {
            if let TintAction::AssignSwatch(old_id) = rule.action
                && !new_theme.swatches.contains_key(&old_id)
                && let Some(old_swatch) = self.theme.swatch_by_id(old_id)
            {
                let replacement = new_theme
                    .swatch_by_code(&old_swatch.code)
                    .or_else(|| new_theme.swatch_for_role(old_swatch.semantic_group))
                    .map(|s| s.id)
                    .or_else(|| find_nearest_swatch_id(&new_theme, old_swatch.color));
                if let Some(new_id) = replacement {
                    rule.action = TintAction::AssignSwatch(new_id);
                }
            }
        }

        for clip in self.clips.values_mut() {
            if let Some(ClipColorPolicy::ManualClipSwatch(old_id)) = clip.policy_override
                && !new_theme.swatches.contains_key(&old_id)
                && let Some(old_swatch) = self.theme.swatch_by_id(old_id)
            {
                let replacement = new_theme
                    .swatch_by_code(&old_swatch.code)
                    .or_else(|| new_theme.swatch_for_role(old_swatch.semantic_group))
                    .map(|s| s.id)
                    .or_else(|| find_nearest_swatch_id(&new_theme, old_swatch.color));
                if let Some(new_id) = replacement {
                    clip.policy_override = Some(ClipColorPolicy::ManualClipSwatch(new_id));
                }
            }
        }

        self.theme = new_theme;
        Ok(ThemeMigrationReport {
            from_theme_id,
            to_theme_id,
            remapped_tracks,
            preserved_manual_tracks,
            entries,
        })
    }

    pub fn export_manifest(&self) -> Result<PaletteManifest, PaletteSpecError> {
        let resolved_tracks = self.resolve_all_tracks()?;
        let resolved_clips = self.resolve_all_clips()?;
        let mut resolved_track_hex = BTreeMap::new();
        for (tid, item) in &resolved_tracks {
            resolved_track_hex.insert(*tid, item.display_color.to_hex_rgba());
        }
        let mut resolved_clip_hex = BTreeMap::new();
        for (cid, item) in &resolved_clips {
            resolved_clip_hex.insert(*cid, item.body_color.to_hex_rgba());
        }
        let fnv1a_checksum = compute_manifest_checksum(
            &self.theme.theme_id,
            self.theme.swatches.len(),
            self.rules.len(),
            &resolved_track_hex,
            &resolved_clip_hex,
        );
        Ok(PaletteManifest {
            theme_id: self.theme.theme_id.clone(),
            swatch_count: self.theme.swatches.len(),
            rule_count: self.rules.len(),
            track_count: self.tracks.len(),
            clip_count: self.clips.len(),
            resolved_track_hex,
            resolved_clip_hex,
            fnv1a_checksum,
        })
    }
}

fn find_nearest_swatch_id(theme: &ColorPaletteTheme, target: Rgba8) -> Option<PaletteSwatchId> {
    let mut best_id = None;
    let mut best_dist = u32::MAX;
    for id in &theme.swatch_order {
        if let Some(swatch) = theme.swatches.get(id) {
            let dist = swatch.color.perceptual_distance_centi(target);
            if dist < best_dist {
                best_dist = dist;
                best_id = Some(*id);
            }
        }
    }
    best_id
}

pub fn diff_resolved_tracks(
    before: &BTreeMap<u32, ResolvedTrackColor>,
    after: &BTreeMap<u32, ResolvedTrackColor>,
) -> PaletteDiffReport {
    let mut all_ids = BTreeSet::new();
    for &id in before.keys() {
        all_ids.insert(id);
    }
    for &id in after.keys() {
        all_ids.insert(id);
    }
    let mut changed_tracks = Vec::new();
    let mut unchanged_count = 0usize;
    for tid in all_ids {
        let b = before.get(&tid).map(|v| v.display_color);
        let a = after.get(&tid).map(|v| v.display_color);
        if b == a {
            unchanged_count += 1;
        } else {
            changed_tracks.push(PaletteDiffEntry {
                track_id: tid,
                before: b,
                after: a,
            });
        }
    }
    PaletteDiffReport {
        changed_tracks,
        unchanged_count,
    }
}

pub fn verify_manifest_integrity(manifest: &PaletteManifest) -> Result<(), PaletteSpecError> {
    let computed = compute_manifest_checksum(
        &manifest.theme_id,
        manifest.swatch_count,
        manifest.rule_count,
        &manifest.resolved_track_hex,
        &manifest.resolved_clip_hex,
    );
    if computed != manifest.fnv1a_checksum {
        return Err(PaletteSpecError::ManifestChecksumMismatch {
            computed,
            actual: manifest.fnv1a_checksum,
        });
    }
    Ok(())
}

fn compute_manifest_checksum(
    theme_id: &str,
    swatch_count: usize,
    rule_count: usize,
    track_hex: &BTreeMap<u32, String>,
    clip_hex: &BTreeMap<u64, String>,
) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    fnv1a_mix_bytes(&mut hash, theme_id.as_bytes());
    fnv1a_mix_bytes(&mut hash, &(swatch_count as u64).to_le_bytes());
    fnv1a_mix_bytes(&mut hash, &(rule_count as u64).to_le_bytes());
    for (tid, hex) in track_hex {
        fnv1a_mix_bytes(&mut hash, &tid.to_le_bytes());
        fnv1a_mix_bytes(&mut hash, hex.as_bytes());
    }
    for (cid, hex) in clip_hex {
        fnv1a_mix_bytes(&mut hash, &cid.to_le_bytes());
        fnv1a_mix_bytes(&mut hash, hex.as_bytes());
    }
    hash
}

fn fnv1a_mix_bytes(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PaletteSpecError {
    InvalidHexColor {
        input: String,
    },
    EmptyIdentifier {
        field: String,
    },
    DuplicateSwatchId {
        id: PaletteSwatchId,
    },
    SwatchIdMismatch {
        computed: PaletteSwatchId,
        actual: PaletteSwatchId,
    },
    SwatchNotFound {
        id: PaletteSwatchId,
    },
    SwatchLocked {
        id: PaletteSwatchId,
    },
    EmptyPalette {
        theme_id: String,
    },
    InvalidHslRange {
        field: String,
        value: u16,
        max_exclusive_or_inclusive: u16,
    },
    InvalidPermilleRange {
        field: String,
        value: i32,
        min: i32,
        max: i32,
    },
    DuplicateRuleId {
        rule_id: u32,
    },
    RuleNotFound {
        rule_id: u32,
    },
    RuleConditionDepthExceeded {
        max_depth: usize,
    },
    EmptyCompositeCondition,
    DuplicateTrackId {
        track_id: u32,
    },
    TrackNotFound {
        track_id: u32,
    },
    DuplicateClipId {
        clip_id: u64,
    },
    ClipNotFound {
        clip_id: u64,
    },
    FolderCycleDetected {
        track_id: u32,
    },
    InvalidGradientRange {
        count: usize,
    },
    ManifestChecksumMismatch {
        computed: u64,
        actual: u64,
    },
}

impl fmt::Display for PaletteSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidHexColor { input } => {
                write!(
                    f,
                    "无效的十六进制颜色值「{}」，需为 6 位或 8 位十六进制",
                    input
                )
            }
            Self::EmptyIdentifier { field } => {
                write!(f, "字段「{}」不能为空或仅包含空白字符", field)
            }
            Self::DuplicateSwatchId { id } => {
                write!(f, "调色板中已存在重复的色板编号 {}", id.0)
            }
            Self::SwatchIdMismatch { computed, actual } => {
                write!(
                    f,
                    "色板索引编号 {} 与色板实体内部编号 {} 不一致",
                    computed.0, actual.0
                )
            }
            Self::SwatchNotFound { id } => {
                write!(f, "当前配色主题中未找到编号为 {} 的色板", id.0)
            }
            Self::SwatchLocked { id } => {
                write!(f, "编号为 {} 的色板已被锁定，禁止修改或删除", id.0)
            }
            Self::EmptyPalette { theme_id } => {
                write!(f, "配色主题「{}」至少需要保留一个有效色板", theme_id)
            }
            Self::InvalidHslRange {
                field,
                value,
                max_exclusive_or_inclusive,
            } => {
                write!(
                    f,
                    "HSL 参数「{}」数值 {} 超出允许上限 {}",
                    field, value, max_exclusive_or_inclusive
                )
            }
            Self::InvalidPermilleRange {
                field,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "参数「{}」数值 {} 超出合法范围 {}..={}",
                    field, value, min, max
                )
            }
            Self::DuplicateRuleId { rule_id } => {
                write!(f, "自动着色规则编号 {} 已存在，禁止重复注册", rule_id)
            }
            Self::RuleNotFound { rule_id } => {
                write!(f, "未找到编号为 {} 的自动着色规则", rule_id)
            }
            Self::RuleConditionDepthExceeded { max_depth } => {
                write!(f, "自动着色规则组合条件嵌套层级超过最大限制 {}", max_depth)
            }
            Self::EmptyCompositeCondition => {
                write!(f, "组合匹配条件列表不能为空")
            }
            Self::DuplicateTrackId { track_id } => {
                write!(f, "轨道编号 {} 已存在，禁止重复注册", track_id)
            }
            Self::TrackNotFound { track_id } => {
                write!(f, "未找到编号为 {} 的轨道", track_id)
            }
            Self::DuplicateClipId { clip_id } => {
                write!(f, "片段编号 {} 已存在，禁止重复注册", clip_id)
            }
            Self::ClipNotFound { clip_id } => {
                write!(f, "未找到编号为 {} 的片段", clip_id)
            }
            Self::FolderCycleDetected { track_id } => {
                write!(f, "轨道 {} 的文件夹继承链存在循环引用", track_id)
            }
            Self::InvalidGradientRange { count } => {
                write!(f, "渐变批量着色至少需要 1 条轨道，当前数量为 {}", count)
            }
            Self::ManifestChecksumMismatch { computed, actual } => {
                write!(
                    f,
                    "调色板清单校验和不匹配：期望 {:#018X}，实际 {:#018X}",
                    computed, actual
                )
            }
        }
    }
}

impl std::error::Error for PaletteSpecError {}

#[cfg(test)]
mod tests;
