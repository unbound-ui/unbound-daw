use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const BASE_FNV_OFFSET: u64 = 0xcbf29ce484222325;
const BASE_FNV_PRIME: u64 = 0x100000001b3;
const D65_X: f64 = 0.95047;
const D65_Y: f64 = 1.00000;
const D65_Z: f64 = 1.08883;
const LAB_EPSILON: f64 = 216.0 / 24389.0;
const LAB_KAPPA: f64 = 24389.0 / 27.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteError {
    InvalidHexFormat { input: String },
    EmptyPalette,
    EmptyTrackList,
    DuplicateEntryId { id: String },
    DuplicateTrackId { id: String },
    InvalidThreshold { field: String, value_bits: u64 },
    NonFiniteNumeric { field: String },
    InvalidTargetDeficiencies,
    InsufficientPaletteCapacity { required: usize, available: usize },
    InvalidContrastTarget { ratio_bits: u64 },
    InvalidColorLabel { id: String },
    ChecksumMismatch { expected: u64, actual: u64 },
}

impl fmt::Display for PaletteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidHexFormat { input } => {
                write!(f, "无效的十六进制颜色格式：{}", input)
            }
            Self::EmptyPalette => write!(f, "调色板不能为空"),
            Self::EmptyTrackList => write!(f, "待映射轨道列表不能为空"),
            Self::DuplicateEntryId { id } => {
                write!(f, "调色板条目标识重复：{}", id)
            }
            Self::DuplicateTrackId { id } => {
                write!(f, "轨道标识重复：{}", id)
            }
            Self::InvalidThreshold { field, value_bits } => {
                let value = f64::from_bits(*value_bits);
                write!(f, "阈值参数无效：{} = {:.4}", field, value)
            }
            Self::NonFiniteNumeric { field } => {
                write!(f, "数值参数包含非有限值：{}", field)
            }
            Self::InvalidTargetDeficiencies => {
                write!(f, "目标色觉缺陷检测集合不能为空")
            }
            Self::InsufficientPaletteCapacity {
                required,
                available,
            } => {
                write!(
                    f,
                    "调色板可用颜色数量不足：需要 {}，当前仅有 {}",
                    required, available
                )
            }
            Self::InvalidContrastTarget { ratio_bits } => {
                let ratio = f64::from_bits(*ratio_bits);
                write!(f, "对比度目标超出合法范围 [1.0, 21.0]：{:.2}", ratio)
            }
            Self::InvalidColorLabel { id } => {
                write!(f, "调色板条目名称为空：{}", id)
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "指纹校验失败：期望 {:016x}，实际 {:016x}",
                    expected, actual
                )
            }
        }
    }
}

impl Error for PaletteError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rgb8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb8 {
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_hex(hex: &str) -> Result<Self, PaletteError> {
        let trimmed = hex.trim();
        let raw = if let Some(rest) = trimmed.strip_prefix('#') {
            rest
        } else {
            trimmed
        };
        if raw.len() != 6 || !raw.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(PaletteError::InvalidHexFormat {
                input: hex.to_string(),
            });
        }
        let r = parse_hex_byte(&raw[0..2], hex)?;
        let g = parse_hex_byte(&raw[2..4], hex)?;
        let b = parse_hex_byte(&raw[4..6], hex)?;
        Ok(Self { r, g, b })
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn to_linear(self) -> LinearRgb {
        LinearRgb {
            r: srgb_channel_to_linear(f64::from(self.r) / 255.0),
            g: srgb_channel_to_linear(f64::from(self.g) / 255.0),
            b: srgb_channel_to_linear(f64::from(self.b) / 255.0),
        }
    }

    pub fn to_xyz(self) -> CieXyz {
        self.to_linear().to_xyz()
    }

    pub fn to_lab(self) -> CieLab {
        self.to_xyz().to_lab()
    }

    pub fn relative_luminance(self) -> f64 {
        let lin = self.to_linear();
        0.2126 * lin.r + 0.7152 * lin.g + 0.0722 * lin.b
    }

    pub fn contrast_ratio(self, other: Self) -> f64 {
        let l1 = self.relative_luminance();
        let l2 = other.relative_luminance();
        let lighter = if l1 > l2 { l1 } else { l2 };
        let darker = if l1 > l2 { l2 } else { l1 };
        (lighter + 0.05) / (darker + 0.05)
    }

    pub fn simulate_cvd(self, deficiency: ColorVisionDeficiency) -> Self {
        let lin = self.to_linear();
        let sim = lin.simulate_cvd(deficiency);
        sim.to_rgb8()
    }
}

fn parse_hex_byte(slice: &str, original: &str) -> Result<u8, PaletteError> {
    match u8::from_str_radix(slice, 16) {
        Ok(value) => Ok(value),
        Err(_) => Err(PaletteError::InvalidHexFormat {
            input: original.to_string(),
        }),
    }
}

fn clamp01(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    if value < 0.0 {
        0.0
    } else if value > 1.0 {
        1.0
    } else {
        value
    }
}

fn srgb_channel_to_linear(c: f64) -> f64 {
    let v = clamp01(c);
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_channel_to_srgb(c: f64) -> f64 {
    let v = clamp01(c);
    if v <= 0.0031308 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

fn to_u8_clamped(c: f64) -> u8 {
    let scaled = (clamp01(c) * 255.0).round();
    if scaled <= 0.0 {
        0
    } else if scaled >= 255.0 {
        255
    } else {
        scaled as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearRgb {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}

impl LinearRgb {
    pub fn to_rgb8(self) -> Rgb8 {
        Rgb8 {
            r: to_u8_clamped(linear_channel_to_srgb(self.r)),
            g: to_u8_clamped(linear_channel_to_srgb(self.g)),
            b: to_u8_clamped(linear_channel_to_srgb(self.b)),
        }
    }

    pub fn to_xyz(self) -> CieXyz {
        let r = clamp01(self.r);
        let g = clamp01(self.g);
        let b = clamp01(self.b);
        CieXyz {
            x: 0.4124564 * r + 0.3575761 * g + 0.1804375 * b,
            y: 0.2126729 * r + 0.7151522 * g + 0.0721750 * b,
            z: 0.0193339 * r + 0.1191920 * g + 0.9503041 * b,
        }
    }

    pub fn simulate_cvd(self, deficiency: ColorVisionDeficiency) -> Self {
        let r = clamp01(self.r);
        let g = clamp01(self.g);
        let b = clamp01(self.b);
        match deficiency {
            ColorVisionDeficiency::Normal => Self { r, g, b },
            ColorVisionDeficiency::Protanopia => Self {
                r: clamp01(0.152286 * r + 1.052583 * g - 0.204868 * b),
                g: clamp01(0.114503 * r + 0.786281 * g + 0.099216 * b),
                b: clamp01(-0.003882 * r - 0.048116 * g + 1.051998 * b),
            },
            ColorVisionDeficiency::Deuteranopia => Self {
                r: clamp01(0.367322 * r + 0.860646 * g - 0.227968 * b),
                g: clamp01(0.280085 * r + 0.672501 * g + 0.047413 * b),
                b: clamp01(-0.011820 * r + 0.042940 * g + 0.968881 * b),
            },
            ColorVisionDeficiency::Tritanopia => Self {
                r: clamp01(1.255528 * r - 0.076749 * g - 0.178779 * b),
                g: clamp01(-0.078411 * r + 0.930809 * g + 0.147602 * b),
                b: clamp01(0.004733 * r + 0.691367 * g + 0.303900 * b),
            },
            ColorVisionDeficiency::Achromatopsia => {
                let lum = clamp01(0.2126 * r + 0.7152 * g + 0.0722 * b);
                Self {
                    r: lum,
                    g: lum,
                    b: lum,
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CieXyz {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl CieXyz {
    pub fn to_lab(self) -> CieLab {
        let fx = lab_transfer(self.x / D65_X);
        let fy = lab_transfer(self.y / D65_Y);
        let fz = lab_transfer(self.z / D65_Z);
        CieLab {
            l: 116.0 * fy - 16.0,
            a: 500.0 * (fx - fy),
            b: 200.0 * (fy - fz),
        }
    }
}

fn lab_transfer(t: f64) -> f64 {
    if t > LAB_EPSILON {
        t.cbrt()
    } else {
        (LAB_KAPPA * t + 16.0) / 116.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CieLab {
    pub l: f64,
    pub a: f64,
    pub b: f64,
}

impl CieLab {
    pub fn delta_e_cie76(self, other: Self) -> f64 {
        let dl = self.l - other.l;
        let da = self.a - other.a;
        let db = self.b - other.b;
        (dl * dl + da * da + db * db).sqrt()
    }

    pub fn delta_e_ciede2000(self, other: Self) -> f64 {
        let c1 = (self.a * self.a + self.b * self.b).sqrt();
        let c2 = (other.a * other.a + other.b * other.b).sqrt();
        let c_bar = 0.5 * (c1 + c2);
        let c_bar7 = c_bar.powi(7);
        let twenty_five7 = 25.0_f64.powi(7);
        let g = 0.5 * (1.0 - (c_bar7 / (c_bar7 + twenty_five7)).sqrt());

        let a1p = (1.0 + g) * self.a;
        let a2p = (1.0 + g) * other.a;
        let c1p = (a1p * a1p + self.b * self.b).sqrt();
        let c2p = (a2p * a2p + other.b * other.b).sqrt();

        let h1p = hue_angle_deg(self.b, a1p);
        let h2p = hue_angle_deg(other.b, a2p);

        let dlp = other.l - self.l;
        let dcp = c2p - c1p;

        let dhp = if c1p * c2p == 0.0 {
            0.0
        } else {
            let diff = h2p - h1p;
            if diff.abs() <= 180.0 {
                diff
            } else if diff > 180.0 {
                diff - 360.0
            } else {
                diff + 360.0
            }
        };

        let d_big_h = 2.0 * (c1p * c2p).sqrt() * (dhp * PI / 360.0).sin();

        let l_bar_p = 0.5 * (self.l + other.l);
        let c_bar_p = 0.5 * (c1p + c2p);

        let h_bar_p = if c1p * c2p == 0.0 {
            h1p + h2p
        } else if (h1p - h2p).abs() <= 180.0 {
            0.5 * (h1p + h2p)
        } else if h1p + h2p < 360.0 {
            0.5 * (h1p + h2p + 360.0)
        } else {
            0.5 * (h1p + h2p - 360.0)
        };

        let t = 1.0 - 0.17 * deg_cos(h_bar_p - 30.0)
            + 0.24 * deg_cos(2.0 * h_bar_p)
            + 0.32 * deg_cos(3.0 * h_bar_p + 6.0)
            - 0.20 * deg_cos(4.0 * h_bar_p - 63.0);

        let d_theta = 30.0 * (-(((h_bar_p - 275.0) / 25.0).powi(2))).exp();
        let c_bar_p7 = c_bar_p.powi(7);
        let r_c = 2.0 * (c_bar_p7 / (c_bar_p7 + twenty_five7)).sqrt();
        let l_minus_50_sq = (l_bar_p - 50.0).powi(2);
        let s_l = 1.0 + (0.015 * l_minus_50_sq) / (20.0 + l_minus_50_sq).sqrt();
        let s_c = 1.0 + 0.045 * c_bar_p;
        let s_h = 1.0 + 0.015 * c_bar_p * t;
        let r_t = -deg_sin(2.0 * d_theta) * r_c;

        let tl = dlp / s_l;
        let tc = dcp / s_c;
        let th = d_big_h / s_h;
        (tl * tl + tc * tc + th * th + r_t * tc * th)
            .max(0.0)
            .sqrt()
    }
}

fn hue_angle_deg(b: f64, a_prime: f64) -> f64 {
    if b == 0.0 && a_prime == 0.0 {
        return 0.0;
    }
    let deg = b.atan2(a_prime) * 180.0 / PI;
    if deg >= 0.0 { deg } else { deg + 360.0 }
}

fn deg_sin(deg: f64) -> f64 {
    (deg * PI / 180.0).sin()
}

fn deg_cos(deg: f64) -> f64 {
    (deg * PI / 180.0).cos()
}

pub fn simulated_delta_e(a: Rgb8, b: Rgb8, deficiency: ColorVisionDeficiency) -> f64 {
    let sim_a = a.simulate_cvd(deficiency).to_lab();
    let sim_b = b.simulate_cvd(deficiency).to_lab();
    sim_a.delta_e_ciede2000(sim_b)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ColorVisionDeficiency {
    Normal,
    Protanopia,
    Deuteranopia,
    Tritanopia,
    Achromatopsia,
}

impl ColorVisionDeficiency {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Normal => "正常色觉",
            Self::Protanopia => "红色盲",
            Self::Deuteranopia => "绿色盲",
            Self::Tritanopia => "蓝色盲",
            Self::Achromatopsia => "全色盲",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Protanopia => "protanopia",
            Self::Deuteranopia => "deuteranopia",
            Self::Tritanopia => "tritanopia",
            Self::Achromatopsia => "achromatopsia",
        }
    }

    pub fn all_deficiencies() -> BTreeSet<Self> {
        let mut set = BTreeSet::new();
        set.insert(Self::Normal);
        set.insert(Self::Protanopia);
        set.insert(Self::Deuteranopia);
        set.insert(Self::Tritanopia);
        set
    }

    pub fn clinical_set() -> BTreeSet<Self> {
        let mut set = BTreeSet::new();
        set.insert(Self::Protanopia);
        set.insert(Self::Deuteranopia);
        set.insert(Self::Tritanopia);
        set
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PatternHint {
    Solid,
    DiagonalStripe,
    CrossHatch,
    Dotted,
    Dash,
    DoubleBorder,
}

impl PatternHint {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Solid => "纯色填充",
            Self::DiagonalStripe => "斜向条纹",
            Self::CrossHatch => "交叉网格",
            Self::Dotted => "圆点纹理",
            Self::Dash => "虚线边框",
            Self::DoubleBorder => "双线描边",
        }
    }

    pub fn cycle_for_index(index: usize) -> Self {
        match index % 6 {
            0 => Self::Solid,
            1 => Self::DiagonalStripe,
            2 => Self::CrossHatch,
            3 => Self::Dotted,
            4 => Self::Dash,
            _ => Self::DoubleBorder,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackCategory {
    Vocal,
    Drum,
    Bass,
    Guitar,
    Keyboard,
    Synth,
    String,
    Brass,
    Woodwind,
    Percussion,
    FxReturn,
    GroupBus,
    Master,
    Automation,
    Reference,
}

impl TrackCategory {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Vocal => "人声",
            Self::Drum => "鼓组",
            Self::Bass => "贝斯",
            Self::Guitar => "吉他",
            Self::Keyboard => "键盘",
            Self::Synth => "合成器",
            Self::String => "弦乐",
            Self::Brass => "铜管",
            Self::Woodwind => "木管",
            Self::Percussion => "打击乐",
            Self::FxReturn => "效果返回",
            Self::GroupBus => "编组总线",
            Self::Master => "主输出",
            Self::Automation => "自动化",
            Self::Reference => "参考轨",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PalettePreset {
    OkabeIto,
    TolBright,
    TolMuted,
    HighContrastStudio,
}

impl PalettePreset {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::OkabeIto => "Okabe-Ito 色盲安全调色板",
            Self::TolBright => "Paul Tol 明亮安全调色板",
            Self::TolMuted => "Paul Tol 柔和安全调色板",
            Self::HighContrastStudio => "高对比度录音室调色板",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteEntry {
    pub id: String,
    pub label: String,
    pub color: Rgb8,
    pub pattern_hint: PatternHint,
    pub categories: BTreeSet<TrackCategory>,
}

impl PaletteEntry {
    pub fn new(
        id: &str,
        label: &str,
        color: Rgb8,
        pattern_hint: PatternHint,
        categories: BTreeSet<TrackCategory>,
    ) -> Result<Self, PaletteError> {
        let trimmed_id = id.trim();
        let trimmed_label = label.trim();
        if trimmed_id.is_empty() || trimmed_label.is_empty() {
            return Err(PaletteError::InvalidColorLabel { id: id.to_string() });
        }
        Ok(Self {
            id: trimmed_id.to_string(),
            label: trimmed_label.to_string(),
            color,
            pattern_hint,
            categories,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorBlindSafePalette {
    name: String,
    entries: BTreeMap<String, PaletteEntry>,
}

impl ColorBlindSafePalette {
    pub fn new(name: &str, entries: Vec<PaletteEntry>) -> Result<Self, PaletteError> {
        if entries.is_empty() {
            return Err(PaletteError::EmptyPalette);
        }
        let mut map = BTreeMap::new();
        for entry in entries {
            if entry.id.trim().is_empty() || entry.label.trim().is_empty() {
                return Err(PaletteError::InvalidColorLabel {
                    id: entry.id.clone(),
                });
            }
            if map.contains_key(&entry.id) {
                return Err(PaletteError::DuplicateEntryId {
                    id: entry.id.clone(),
                });
            }
            map.insert(entry.id.clone(), entry);
        }
        Ok(Self {
            name: name.trim().to_string(),
            entries: map,
        })
    }

    pub fn from_preset(preset: PalettePreset) -> Self {
        let entries = match preset {
            PalettePreset::OkabeIto => okabe_ito_entries(),
            PalettePreset::TolBright => tol_bright_entries(),
            PalettePreset::TolMuted => tol_muted_entries(),
            PalettePreset::HighContrastStudio => high_contrast_studio_entries(),
        };
        let mut map = BTreeMap::new();
        for entry in entries {
            map.insert(entry.id.clone(), entry);
        }
        Self {
            name: preset.display_name().to_string(),
            entries: map,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, id: &str) -> Option<&PaletteEntry> {
        self.entries.get(id)
    }

    pub fn entries(&self) -> &BTreeMap<String, PaletteEntry> {
        &self.entries
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hash = BASE_FNV_OFFSET;
        hash = fnv_update_str(hash, &self.name);
        for (id, entry) in &self.entries {
            hash = fnv_update_str(hash, id);
            hash = fnv_update_str(hash, &entry.label);
            hash = fnv_update_bytes(hash, &[entry.color.r, entry.color.g, entry.color.b]);
            hash = fnv_update_str(hash, entry.pattern_hint.display_name());
            for category in &entry.categories {
                hash = fnv_update_str(hash, category.display_name());
            }
        }
        hash
    }
}

fn cat_set(cats: &[TrackCategory]) -> BTreeSet<TrackCategory> {
    let mut set = BTreeSet::new();
    for c in cats {
        set.insert(*c);
    }
    set
}

fn make_entry(
    id: &str,
    label: &str,
    r: u8,
    g: u8,
    b: u8,
    pattern_hint: PatternHint,
    cats: &[TrackCategory],
) -> PaletteEntry {
    PaletteEntry {
        id: id.to_string(),
        label: label.to_string(),
        color: Rgb8::new(r, g, b),
        pattern_hint,
        categories: cat_set(cats),
    }
}

fn okabe_ito_entries() -> Vec<PaletteEntry> {
    vec![
        make_entry(
            "oi-orange",
            "琥珀橙",
            230,
            159,
            0,
            PatternHint::Solid,
            &[TrackCategory::Vocal, TrackCategory::Brass],
        ),
        make_entry(
            "oi-sky",
            "天青蓝",
            86,
            180,
            233,
            PatternHint::DiagonalStripe,
            &[TrackCategory::Keyboard, TrackCategory::Synth],
        ),
        make_entry(
            "oi-bluish-green",
            "蓝绿",
            0,
            158,
            115,
            PatternHint::Dotted,
            &[TrackCategory::Guitar, TrackCategory::Woodwind],
        ),
        make_entry(
            "oi-yellow",
            "明黄",
            240,
            228,
            66,
            PatternHint::Dash,
            &[TrackCategory::Percussion, TrackCategory::Automation],
        ),
        make_entry(
            "oi-blue",
            "深海蓝",
            0,
            114,
            178,
            PatternHint::CrossHatch,
            &[TrackCategory::Bass, TrackCategory::GroupBus],
        ),
        make_entry(
            "oi-vermillion",
            "朱红",
            213,
            94,
            0,
            PatternHint::DoubleBorder,
            &[TrackCategory::Drum, TrackCategory::Master],
        ),
        make_entry(
            "oi-reddish-purple",
            "品红紫",
            204,
            121,
            167,
            PatternHint::DiagonalStripe,
            &[TrackCategory::String, TrackCategory::FxReturn],
        ),
        make_entry(
            "oi-slate",
            "深灰蓝",
            102,
            115,
            130,
            PatternHint::Dotted,
            &[TrackCategory::Reference],
        ),
    ]
}

fn tol_bright_entries() -> Vec<PaletteEntry> {
    vec![
        make_entry(
            "tb-blue",
            "亮蓝",
            68,
            119,
            170,
            PatternHint::Solid,
            &[TrackCategory::Bass, TrackCategory::GroupBus],
        ),
        make_entry(
            "tb-red",
            "珊瑚红",
            238,
            102,
            119,
            PatternHint::DoubleBorder,
            &[TrackCategory::Drum, TrackCategory::Vocal],
        ),
        make_entry(
            "tb-green",
            "翠绿",
            34,
            136,
            51,
            PatternHint::Dotted,
            &[TrackCategory::Guitar, TrackCategory::Woodwind],
        ),
        make_entry(
            "tb-yellow",
            "柠檬黄",
            204,
            187,
            68,
            PatternHint::Dash,
            &[TrackCategory::Percussion, TrackCategory::Automation],
        ),
        make_entry(
            "tb-cyan",
            "青空",
            102,
            204,
            238,
            PatternHint::DiagonalStripe,
            &[TrackCategory::Keyboard, TrackCategory::Synth],
        ),
        make_entry(
            "tb-purple",
            "紫罗兰",
            170,
            51,
            119,
            PatternHint::CrossHatch,
            &[TrackCategory::String, TrackCategory::FxReturn],
        ),
        make_entry(
            "tb-grey",
            "中性灰",
            187,
            187,
            187,
            PatternHint::Dotted,
            &[TrackCategory::Reference, TrackCategory::Master],
        ),
    ]
}

fn tol_muted_entries() -> Vec<PaletteEntry> {
    vec![
        make_entry(
            "tm-indigo",
            "靛蓝",
            51,
            34,
            136,
            PatternHint::Solid,
            &[TrackCategory::Bass],
        ),
        make_entry(
            "tm-cyan",
            "柔青",
            136,
            204,
            238,
            PatternHint::DiagonalStripe,
            &[TrackCategory::Synth, TrackCategory::Keyboard],
        ),
        make_entry(
            "tm-teal",
            "松石绿",
            68,
            170,
            153,
            PatternHint::Dotted,
            &[TrackCategory::Guitar],
        ),
        make_entry(
            "tm-green",
            "森绿",
            17,
            119,
            51,
            PatternHint::CrossHatch,
            &[TrackCategory::Woodwind],
        ),
        make_entry(
            "tm-olive",
            "橄榄黄",
            153,
            153,
            51,
            PatternHint::Dash,
            &[TrackCategory::Percussion, TrackCategory::Brass],
        ),
        make_entry(
            "tm-sand",
            "暖沙",
            221,
            204,
            119,
            PatternHint::DoubleBorder,
            &[TrackCategory::Vocal],
        ),
        make_entry(
            "tm-rose",
            "玫瑰粉",
            204,
            102,
            119,
            PatternHint::DiagonalStripe,
            &[TrackCategory::Drum],
        ),
        make_entry(
            "tm-wine",
            "酒红",
            136,
            34,
            85,
            PatternHint::CrossHatch,
            &[TrackCategory::Master, TrackCategory::String],
        ),
        make_entry(
            "tm-purple",
            "丁香紫",
            170,
            68,
            153,
            PatternHint::Dotted,
            &[TrackCategory::FxReturn, TrackCategory::GroupBus],
        ),
    ]
}

fn high_contrast_studio_entries() -> Vec<PaletteEntry> {
    vec![
        make_entry(
            "hc-gold",
            "录音室金",
            255,
            208,
            0,
            PatternHint::Solid,
            &[TrackCategory::Vocal, TrackCategory::Brass],
        ),
        make_entry(
            "hc-ice",
            "冰川蓝",
            64,
            196,
            255,
            PatternHint::DiagonalStripe,
            &[TrackCategory::Synth, TrackCategory::Keyboard],
        ),
        make_entry(
            "hc-coral",
            "高亮橙红",
            255,
            96,
            48,
            PatternHint::DoubleBorder,
            &[TrackCategory::Drum, TrackCategory::Master],
        ),
        make_entry(
            "hc-mint",
            "高对比薄荷",
            32,
            214,
            156,
            PatternHint::Dotted,
            &[TrackCategory::Guitar, TrackCategory::Woodwind],
        ),
        make_entry(
            "hc-magenta",
            "高对比洋红",
            236,
            112,
            208,
            PatternHint::CrossHatch,
            &[TrackCategory::String, TrackCategory::FxReturn],
        ),
        make_entry(
            "hc-cobalt",
            "钴蓝",
            68,
            138,
            255,
            PatternHint::Dash,
            &[TrackCategory::Bass, TrackCategory::GroupBus],
        ),
        make_entry(
            "hc-cream",
            "暖白",
            242,
            236,
            214,
            PatternHint::Solid,
            &[TrackCategory::Reference, TrackCategory::Automation],
        ),
        make_entry(
            "hc-lime",
            "高对比青柠",
            178,
            232,
            72,
            PatternHint::DiagonalStripe,
            &[TrackCategory::Percussion],
        ),
    ]
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackDescriptor {
    pub track_id: String,
    pub track_name: String,
    pub category: TrackCategory,
    pub original_color: Rgb8,
    pub group_id: Option<String>,
}

impl TrackDescriptor {
    pub fn new(
        track_id: &str,
        track_name: &str,
        category: TrackCategory,
        original_color: Rgb8,
        group_id: Option<&str>,
    ) -> Self {
        Self {
            track_id: track_id.trim().to_string(),
            track_name: track_name.trim().to_string(),
            category,
            original_color,
            group_id: group_id.map(|g| g.trim().to_string()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MappingPolicy {
    pub target_deficiencies: BTreeSet<ColorVisionDeficiency>,
    pub min_delta_e: f64,
    pub min_contrast_against_bg: f64,
    pub background: Rgb8,
    pub allow_pattern_fallback: bool,
    pub preserve_category_affinity: bool,
    pub allow_color_reuse: bool,
}

impl MappingPolicy {
    pub fn studio_default(background: Rgb8) -> Self {
        Self {
            target_deficiencies: ColorVisionDeficiency::all_deficiencies(),
            min_delta_e: 12.0,
            min_contrast_against_bg: 3.0,
            background,
            allow_pattern_fallback: true,
            preserve_category_affinity: true,
            allow_color_reuse: true,
        }
    }

    pub fn validate(&self) -> Result<(), PaletteError> {
        if self.target_deficiencies.is_empty() {
            return Err(PaletteError::InvalidTargetDeficiencies);
        }
        if !self.min_delta_e.is_finite() {
            return Err(PaletteError::NonFiniteNumeric {
                field: "min_delta_e".to_string(),
            });
        }
        if self.min_delta_e <= 0.0 || self.min_delta_e > 100.0 {
            return Err(PaletteError::InvalidThreshold {
                field: "min_delta_e".to_string(),
                value_bits: self.min_delta_e.to_bits(),
            });
        }
        if !self.min_contrast_against_bg.is_finite() {
            return Err(PaletteError::NonFiniteNumeric {
                field: "min_contrast_against_bg".to_string(),
            });
        }
        if self.min_contrast_against_bg < 1.0 || self.min_contrast_against_bg > 21.0 {
            return Err(PaletteError::InvalidContrastTarget {
                ratio_bits: self.min_contrast_against_bg.to_bits(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackColorAssignment {
    pub track_id: String,
    pub track_name: String,
    pub category: TrackCategory,
    pub original_color: Rgb8,
    pub assigned_color: Rgb8,
    pub palette_entry_id: String,
    pub pattern_hint: PatternHint,
    pub bg_contrast: f64,
    pub remapped: bool,
    pub used_pattern_fallback: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictSeverity {
    Minor,
    Moderate,
    Critical,
}

impl ConflictSeverity {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Minor => "轻微",
            Self::Moderate => "中等",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PairwiseConflict {
    pub track_a: String,
    pub track_b: String,
    pub deficiency: ColorVisionDeficiency,
    pub delta_e: f64,
    pub severity: ConflictSeverity,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContrastViolation {
    pub track_id: String,
    pub color: Rgb8,
    pub background: Rgb8,
    pub contrast_ratio: f64,
    pub required_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditReport {
    pub total_tracks: usize,
    pub total_pairs_checked: usize,
    pub min_delta_e_overall: f64,
    pub avg_delta_e_overall: f64,
    pub min_delta_e_by_deficiency: BTreeMap<ColorVisionDeficiency, f64>,
    pub pairwise_conflicts: Vec<PairwiseConflict>,
    pub contrast_violations: Vec<ContrastViolation>,
    pub pattern_fallback_tracks: BTreeSet<String>,
    pub score_bps: u32,
    pub passed: bool,
    pub fingerprint: u64,
}

impl AuditReport {
    pub fn verify_fingerprint(&self, expected: u64) -> Result<(), PaletteError> {
        if self.fingerprint != expected {
            return Err(PaletteError::ChecksumMismatch {
                expected,
                actual: self.fingerprint,
            });
        }
        Ok(())
    }

    pub fn render_summary_zh(&self) -> String {
        let status = if self.passed { "通过" } else { "未通过" };
        format!(
            "色盲可区分度审计结果：{} | 轨道数：{} | 检测配对：{} | 最小色差：{:.2} | 平均色差：{:.2} | 冲突数：{} | 对比度违规：{} | 纹理降级轨：{} | 综合评分：{}/10000 | 指纹：{:016x}",
            status,
            self.total_tracks,
            self.total_pairs_checked,
            self.min_delta_e_overall,
            self.avg_delta_e_overall,
            self.pairwise_conflicts.len(),
            self.contrast_violations.len(),
            self.pattern_fallback_tracks.len(),
            self.score_bps,
            self.fingerprint
        )
    }
}

pub struct PaletteMapper;

impl PaletteMapper {
    pub fn map_tracks(
        palette: &ColorBlindSafePalette,
        tracks: &[TrackDescriptor],
        policy: &MappingPolicy,
    ) -> Result<Vec<TrackColorAssignment>, PaletteError> {
        policy.validate()?;
        if palette.is_empty() {
            return Err(PaletteError::EmptyPalette);
        }
        if tracks.is_empty() {
            return Err(PaletteError::EmptyTrackList);
        }
        if !policy.allow_color_reuse && tracks.len() > palette.len() {
            return Err(PaletteError::InsufficientPaletteCapacity {
                required: tracks.len(),
                available: palette.len(),
            });
        }

        let mut seen_tracks = BTreeSet::new();
        for track in tracks {
            if !seen_tracks.insert(track.track_id.clone()) {
                return Err(PaletteError::DuplicateTrackId {
                    id: track.track_id.clone(),
                });
            }
        }

        let mut sorted_tracks: Vec<&TrackDescriptor> = tracks.iter().collect();
        sorted_tracks.sort_by(|a, b| a.track_id.cmp(&b.track_id));

        let mut used_entry_ids = BTreeSet::new();
        let mut usage_count: BTreeMap<String, usize> = BTreeMap::new();
        let mut assignments: Vec<TrackColorAssignment> = Vec::with_capacity(sorted_tracks.len());

        for (track_idx, track) in sorted_tracks.iter().enumerate() {
            let candidate = select_best_entry(
                palette,
                track,
                &assignments,
                &used_entry_ids,
                &usage_count,
                policy,
            )?;

            let count_entry = usage_count.entry(candidate.id.clone()).or_insert(0);
            let prior_uses = *count_entry;
            *count_entry += 1;
            used_entry_ids.insert(candidate.id.clone());

            let bg_contrast = candidate.color.contrast_ratio(policy.background);
            let remapped = candidate.color != track.original_color;
            let (pattern_hint, used_pattern_fallback) = if prior_uses > 0 {
                if policy.allow_pattern_fallback {
                    (PatternHint::cycle_for_index(track_idx), true)
                } else {
                    (candidate.pattern_hint, false)
                }
            } else {
                (candidate.pattern_hint, false)
            };

            assignments.push(TrackColorAssignment {
                track_id: track.track_id.clone(),
                track_name: track.track_name.clone(),
                category: track.category,
                original_color: track.original_color,
                assigned_color: candidate.color,
                palette_entry_id: candidate.id.clone(),
                pattern_hint,
                bg_contrast,
                remapped,
                used_pattern_fallback,
            });
        }

        Ok(assignments)
    }

    pub fn audit_assignments(
        assignments: &[TrackColorAssignment],
        policy: &MappingPolicy,
    ) -> Result<AuditReport, PaletteError> {
        policy.validate()?;
        if assignments.is_empty() {
            return Err(PaletteError::EmptyTrackList);
        }

        let mut seen = BTreeSet::new();
        for a in assignments {
            if !seen.insert(a.track_id.clone()) {
                return Err(PaletteError::DuplicateTrackId {
                    id: a.track_id.clone(),
                });
            }
        }

        let mut min_by_def: BTreeMap<ColorVisionDeficiency, f64> = BTreeMap::new();
        let mut pairwise_conflicts: Vec<PairwiseConflict> = Vec::new();
        let mut contrast_violations: Vec<ContrastViolation> = Vec::new();
        let mut pattern_fallback_tracks: BTreeSet<String> = BTreeSet::new();

        for a in assignments {
            if a.used_pattern_fallback {
                pattern_fallback_tracks.insert(a.track_id.clone());
            }
            let ratio = a.assigned_color.contrast_ratio(policy.background);
            if ratio + 1e-9 < policy.min_contrast_against_bg {
                contrast_violations.push(ContrastViolation {
                    track_id: a.track_id.clone(),
                    color: a.assigned_color,
                    background: policy.background,
                    contrast_ratio: ratio,
                    required_ratio: policy.min_contrast_against_bg,
                });
            }
        }

        let mut total_pairs_checked = 0usize;
        let mut delta_sum = 0.0_f64;
        let mut min_overall = f64::INFINITY;

        for i in 0..assignments.len() {
            for j in (i + 1)..assignments.len() {
                let a = &assignments[i];
                let b = &assignments[j];
                for deficiency in &policy.target_deficiencies {
                    total_pairs_checked += 1;
                    let de = simulated_delta_e(a.assigned_color, b.assigned_color, *deficiency);
                    delta_sum += de;
                    if de < min_overall {
                        min_overall = de;
                    }
                    let current_min = min_by_def.entry(*deficiency).or_insert(f64::INFINITY);
                    if de < *current_min {
                        *current_min = de;
                    }
                    let both_patterned = a.used_pattern_fallback
                        && b.used_pattern_fallback
                        && a.pattern_hint != b.pattern_hint;
                    if de < policy.min_delta_e && !(policy.allow_pattern_fallback && both_patterned)
                    {
                        let severity = classify_severity(de, policy.min_delta_e);
                        pairwise_conflicts.push(PairwiseConflict {
                            track_a: a.track_id.clone(),
                            track_b: b.track_id.clone(),
                            deficiency: *deficiency,
                            delta_e: de,
                            severity,
                        });
                    }
                }
            }
        }

        let (min_delta_e_overall, avg_delta_e_overall) = if total_pairs_checked == 0 {
            for deficiency in &policy.target_deficiencies {
                min_by_def.insert(*deficiency, 100.0);
            }
            (100.0, 100.0)
        } else {
            (min_overall, delta_sum / (total_pairs_checked as f64))
        };

        let passed = pairwise_conflicts.is_empty() && contrast_violations.is_empty();
        let score_bps = compute_score_bps(
            total_pairs_checked,
            pairwise_conflicts.len(),
            assignments.len(),
            contrast_violations.len(),
            min_delta_e_overall,
            policy.min_delta_e,
        );

        let fingerprint = compute_audit_fingerprint(
            assignments,
            &pairwise_conflicts,
            &contrast_violations,
            score_bps,
        );

        Ok(AuditReport {
            total_tracks: assignments.len(),
            total_pairs_checked,
            min_delta_e_overall,
            avg_delta_e_overall,
            min_delta_e_by_deficiency: min_by_def,
            pairwise_conflicts,
            contrast_violations,
            pattern_fallback_tracks,
            score_bps,
            passed,
            fingerprint,
        })
    }

    pub fn audit_palette(
        palette: &ColorBlindSafePalette,
        policy: &MappingPolicy,
    ) -> Result<AuditReport, PaletteError> {
        policy.validate()?;
        if palette.is_empty() {
            return Err(PaletteError::EmptyPalette);
        }
        let mut pseudo = Vec::with_capacity(palette.len());
        for (id, entry) in palette.entries() {
            let category = match entry.categories.iter().next() {
                Some(c) => *c,
                None => TrackCategory::Reference,
            };
            pseudo.push(TrackColorAssignment {
                track_id: id.clone(),
                track_name: entry.label.clone(),
                category,
                original_color: entry.color,
                assigned_color: entry.color,
                palette_entry_id: id.clone(),
                pattern_hint: entry.pattern_hint,
                bg_contrast: entry.color.contrast_ratio(policy.background),
                remapped: false,
                used_pattern_fallback: false,
            });
        }
        Self::audit_assignments(&pseudo, policy)
    }
}

fn select_best_entry<'a>(
    palette: &'a ColorBlindSafePalette,
    track: &TrackDescriptor,
    existing: &[TrackColorAssignment],
    used_ids: &BTreeSet<String>,
    usage_count: &BTreeMap<String, usize>,
    policy: &MappingPolicy,
) -> Result<&'a PaletteEntry, PaletteError> {
    let mut best: Option<(&PaletteEntry, f64)> = None;

    for (id, entry) in palette.entries() {
        if !policy.allow_color_reuse && used_ids.contains(id) {
            continue;
        }
        let bg_contrast = entry.color.contrast_ratio(policy.background);
        let contrast_penalty = if bg_contrast < policy.min_contrast_against_bg {
            (policy.min_contrast_against_bg - bg_contrast) * 18.0
        } else {
            0.0
        };

        let min_sim_dist = if existing.is_empty() {
            60.0
        } else {
            let mut min_d = f64::INFINITY;
            for other in existing {
                for def in &policy.target_deficiencies {
                    let d = simulated_delta_e(entry.color, other.assigned_color, *def);
                    if d < min_d {
                        min_d = d;
                    }
                }
            }
            min_d
        };

        let affinity_bonus =
            if policy.preserve_category_affinity && entry.categories.contains(&track.category) {
                4.5
            } else {
                0.0
            };

        let reuse_penalty = match usage_count.get(id) {
            Some(c) => (*c as f64) * 25.0,
            None => 0.0,
        };

        let score = min_sim_dist + affinity_bonus - contrast_penalty - reuse_penalty;
        match best {
            None => best = Some((entry, score)),
            Some((_, best_score)) => {
                if score > best_score {
                    best = Some((entry, score));
                }
            }
        }
    }

    match best {
        Some((entry, _)) => Ok(entry),
        None => Err(PaletteError::InsufficientPaletteCapacity {
            required: existing.len() + 1,
            available: palette.len(),
        }),
    }
}

fn classify_severity(delta_e: f64, threshold: f64) -> ConflictSeverity {
    if delta_e < threshold * 0.4 {
        ConflictSeverity::Critical
    } else if delta_e < threshold * 0.75 {
        ConflictSeverity::Moderate
    } else {
        ConflictSeverity::Minor
    }
}

fn compute_score_bps(
    total_pairs: usize,
    conflicts: usize,
    total_tracks: usize,
    contrast_violations: usize,
    min_delta_e: f64,
    target_delta_e: f64,
) -> u32 {
    let pair_ratio = if total_pairs == 0 {
        1.0
    } else {
        1.0 - (conflicts.min(total_pairs) as f64 / total_pairs as f64)
    };
    let contrast_ratio = if total_tracks == 0 {
        1.0
    } else {
        1.0 - (contrast_violations.min(total_tracks) as f64 / total_tracks as f64)
    };
    let separation_ratio = clamp01(min_delta_e / target_delta_e.max(1e-6));
    let weighted = 0.55 * pair_ratio + 0.30 * contrast_ratio + 0.15 * separation_ratio;
    let bps = (weighted * 10000.0).round();
    if bps <= 0.0 {
        0
    } else if bps >= 10000.0 {
        10000
    } else {
        bps as u32
    }
}

fn fnv_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(BASE_FNV_PRIME);
    }
    hash
}

fn fnv_update_str(hash: u64, text: &str) -> u64 {
    let with_len = fnv_update_bytes(hash, &(text.len() as u64).to_le_bytes());
    fnv_update_bytes(with_len, text.as_bytes())
}

fn compute_audit_fingerprint(
    assignments: &[TrackColorAssignment],
    conflicts: &[PairwiseConflict],
    contrast_violations: &[ContrastViolation],
    score_bps: u32,
) -> u64 {
    let mut hash = BASE_FNV_OFFSET;
    for a in assignments {
        hash = fnv_update_str(hash, &a.track_id);
        hash = fnv_update_str(hash, &a.palette_entry_id);
        hash = fnv_update_bytes(
            hash,
            &[a.assigned_color.r, a.assigned_color.g, a.assigned_color.b],
        );
        hash = fnv_update_str(hash, a.pattern_hint.display_name());
    }
    for c in conflicts {
        hash = fnv_update_str(hash, &c.track_a);
        hash = fnv_update_str(hash, &c.track_b);
        hash = fnv_update_str(hash, c.deficiency.code());
        hash = fnv_update_str(hash, c.severity.display_name());
    }
    for v in contrast_violations {
        hash = fnv_update_str(hash, &v.track_id);
    }
    fnv_update_bytes(hash, &score_bps.to_le_bytes())
}

#[cfg(test)]
mod tests;
