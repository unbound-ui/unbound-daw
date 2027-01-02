use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MIN_CONTRAST_RATIO: f64 = 4.5;
const WCAG_AAA_CONTRAST_RATIO: f64 = 7.0;
const MAX_UNDO_HISTORY_DEPTH: usize = 128;
const MAX_CHILD_TINT_SPREAD: f64 = 0.25;
const MAX_CONTRAST_ADJUST_STEPS: usize = 40;
const CONTRAST_ADJUST_DELTA: f64 = 0.025;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_hex(hex: u32) -> Self {
        let r = ((hex >> 16) & 0xff) as u8;
        let g = ((hex >> 8) & 0xff) as u8;
        let b = (hex & 0xff) as u8;
        Self { r, g, b }
    }

    pub fn to_hex(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }

    pub fn relative_luminance(self) -> f64 {
        let r = linearize_channel(self.r);
        let g = linearize_channel(self.g);
        let b = linearize_channel(self.b);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    pub fn contrast_ratio(self, other: RgbColor) -> f64 {
        let l1 = self.relative_luminance();
        let l2 = other.relative_luminance();
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }
}

fn linearize_channel(value: u8) -> f64 {
    let s = (value as f64) / 255.0;
    if s <= 0.03928 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HslColor {
    pub hue_deg: f64,
    pub saturation: f64,
    pub lightness: f64,
}

impl HslColor {
    pub fn new(hue_deg: f64, saturation: f64, lightness: f64) -> Result<Self, PaletteError> {
        if !hue_deg.is_finite() {
            return Err(PaletteError::NonFiniteParameter("色相角"));
        }
        if !saturation.is_finite() {
            return Err(PaletteError::NonFiniteParameter("饱和度"));
        }
        if !lightness.is_finite() {
            return Err(PaletteError::NonFiniteParameter("亮度"));
        }
        if !(0.0..=1.0).contains(&saturation) {
            return Err(PaletteError::OutOfRangeValue { field: "饱和度" });
        }
        if !(0.0..=1.0).contains(&lightness) {
            return Err(PaletteError::OutOfRangeValue { field: "亮度" });
        }
        Ok(Self {
            hue_deg: normalize_hue(hue_deg),
            saturation,
            lightness,
        })
    }

    pub fn to_rgb(self) -> RgbColor {
        let h = normalize_hue(self.hue_deg);
        let s = self.saturation.clamp(0.0, 1.0);
        let l = self.lightness.clamp(0.0, 1.0);
        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
        let m = l - c / 2.0;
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
        RgbColor {
            r: to_u8_channel(r1 + m),
            g: to_u8_channel(g1 + m),
            b: to_u8_channel(b1 + m),
        }
    }

    pub fn from_rgb(rgb: RgbColor) -> Self {
        let r = (rgb.r as f64) / 255.0;
        let g = (rgb.g as f64) / 255.0;
        let b = (rgb.b as f64) / 255.0;
        let max_c = r.max(g.max(b));
        let min_c = r.min(g.min(b));
        let delta = max_c - min_c;
        let l = (max_c + min_c) / 2.0;
        if delta <= 1e-9 {
            return Self {
                hue_deg: 0.0,
                saturation: 0.0,
                lightness: l,
            };
        }
        let s = if l < 0.5 {
            delta / (max_c + min_c)
        } else {
            delta / (2.0 - max_c - min_c)
        };
        let raw_h = if (max_c - r).abs() <= 1e-9 {
            60.0 * (((g - b) / delta) % 6.0)
        } else if (max_c - g).abs() <= 1e-9 {
            60.0 * (((b - r) / delta) + 2.0)
        } else {
            60.0 * (((r - g) / delta) + 4.0)
        };
        Self {
            hue_deg: normalize_hue(raw_h),
            saturation: s.clamp(0.0, 1.0),
            lightness: l.clamp(0.0, 1.0),
        }
    }
}

fn to_u8_channel(value: f64) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn normalize_hue(hue_deg: f64) -> f64 {
    let mut h = hue_deg % 360.0;
    if h < 0.0 {
        h += 360.0;
    }
    if h >= 360.0 { 0.0 } else { h }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextPolarity {
    DarkInk,
    LightInk,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContrastEvaluation {
    pub foreground: RgbColor,
    pub background: RgbColor,
    pub polarity: TextPolarity,
    pub ratio: f64,
    pub meets_wcag_aa: bool,
    pub meets_wcag_aaa: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GradientMode {
    LinearHueRamp,
    HueAndLightnessWave,
    ComplementaryPairs,
    AnalogousCluster,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradientSpec {
    pub start_hsl: HslColor,
    pub end_hsl: HslColor,
    pub mode: GradientMode,
    pub step_count: usize,
    pub wrap_hue: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TrackColorSource {
    AutoGradient { palette_slot: usize },
    InheritedFromGroup { group_id: GroupId, tint_shift: f64 },
    ManualOverride,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GroupRole {
    Master,
    Bus,
    Vocal,
    Drum,
    Instrument,
    Fx,
    Folder,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackColorRecord {
    pub track_id: TrackId,
    pub group_id: Option<GroupId>,
    pub color: RgbColor,
    pub hsl: HslColor,
    pub text_color: RgbColor,
    pub text_polarity: TextPolarity,
    pub contrast_ratio: f64,
    pub source: TrackColorSource,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroupColorRecord {
    pub group_id: GroupId,
    pub role: GroupRole,
    pub base_color: RgbColor,
    pub base_hsl: HslColor,
    pub text_color: RgbColor,
    pub contrast_ratio: f64,
    pub inherit_enabled: bool,
    pub child_tint_spread: f64,
    pub child_ids: BTreeSet<TrackId>,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PalettePreset {
    pub preset_id: String,
    pub label_zh: String,
    pub base_stops: Vec<HslColor>,
    pub default_mode: GradientMode,
    pub min_contrast_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColorRefreshEvent {
    pub track_id: TrackId,
    pub old_color: RgbColor,
    pub new_color: RgbColor,
    pub old_text: RgbColor,
    pub new_text: RgbColor,
    pub reason_zh: String,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RefreshSummary {
    pub updated_tracks: usize,
    pub skipped_manual_overrides: usize,
    pub low_contrast_adjusted: usize,
    pub revision: u64,
    pub events: Vec<ColorRefreshEvent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteStats {
    pub total_tracks: usize,
    pub total_groups: usize,
    pub manual_override_tracks: usize,
    pub inherited_tracks: usize,
    pub auto_gradient_tracks: usize,
    pub preset_count: usize,
    pub undo_depth: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteError {
    NonFiniteParameter(&'static str),
    OutOfRangeValue { field: &'static str },
    EmptyGradientStops,
    InvalidStepCount,
    GroupNotFound(GroupId),
    TrackNotFound(TrackId),
    DuplicateGroup(GroupId),
    DuplicateTrack(TrackId),
    PresetNotFound(String),
    ContrastThresholdUnreachable,
    HistoryEmpty,
}

impl fmt::Display for PaletteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteParameter(field) => write!(f, "色板参数“{field}”包含非有限数值"),
            Self::OutOfRangeValue { field } => write!(f, "色板参数“{field}”超出有效范围"),
            Self::EmptyGradientStops => write!(f, "渐变色板停止点不能为空"),
            Self::InvalidStepCount => write!(f, "渐变步数必须大于零"),
            Self::GroupNotFound(id) => write!(f, "找不到指定的编组编号：{}", id.0),
            Self::TrackNotFound(id) => write!(f, "找不到指定的音轨编号：{}", id.0),
            Self::DuplicateGroup(id) => write!(f, "编组编号已存在，无法重复创建：{}", id.0),
            Self::DuplicateTrack(id) => write!(f, "音轨编号已存在，无法重复添加：{}", id.0),
            Self::PresetNotFound(name) => write!(f, "找不到指定的色板预设：{name}"),
            Self::ContrastThresholdUnreachable => {
                write!(f, "当前候选文字颜色均无法达到最低对比度要求")
            }
            Self::HistoryEmpty => write!(f, "色板变更历史为空，无可撤销记录"),
        }
    }
}

impl Error for PaletteError {}

#[derive(Debug, Clone)]
struct PaletteSnapshot {
    tracks: BTreeMap<TrackId, TrackColorRecord>,
    groups: BTreeMap<GroupId, GroupColorRecord>,
    track_order: Vec<TrackId>,
    active_preset_id: String,
    revision: u64,
}

pub fn interpolate_hue(start_deg: f64, end_deg: f64, t: f64, wrap_shortest: bool) -> f64 {
    let clamped_t = t.clamp(0.0, 1.0);
    let s = normalize_hue(start_deg);
    let e = normalize_hue(end_deg);
    let delta = if wrap_shortest {
        let mut d = e - s;
        if d > 180.0 {
            d -= 360.0;
        } else if d < -180.0 {
            d += 360.0;
        }
        d
    } else {
        e - s
    };
    normalize_hue(s + delta * clamped_t)
}

pub fn build_gradient_palette(spec: &GradientSpec) -> Result<Vec<HslColor>, PaletteError> {
    if spec.step_count == 0 {
        return Err(PaletteError::InvalidStepCount);
    }
    let start = HslColor::new(
        spec.start_hsl.hue_deg,
        spec.start_hsl.saturation,
        spec.start_hsl.lightness,
    )?;
    let end = HslColor::new(
        spec.end_hsl.hue_deg,
        spec.end_hsl.saturation,
        spec.end_hsl.lightness,
    )?;
    let mut colors = Vec::with_capacity(spec.step_count);
    for idx in 0..spec.step_count {
        let t = if spec.step_count == 1 {
            0.0
        } else {
            (idx as f64) / ((spec.step_count - 1) as f64)
        };
        let (h, s, l) = match spec.mode {
            GradientMode::LinearHueRamp => (
                interpolate_hue(start.hue_deg, end.hue_deg, t, spec.wrap_hue),
                start.saturation + (end.saturation - start.saturation) * t,
                start.lightness + (end.lightness - start.lightness) * t,
            ),
            GradientMode::HueAndLightnessWave => {
                let wave = (t * std::f64::consts::PI * 2.0).sin() * 0.12;
                (
                    interpolate_hue(start.hue_deg, end.hue_deg, t, spec.wrap_hue),
                    start.saturation + (end.saturation - start.saturation) * t,
                    (start.lightness + (end.lightness - start.lightness) * t + wave)
                        .clamp(0.12, 0.88),
                )
            }
            GradientMode::ComplementaryPairs => {
                let base_h = interpolate_hue(start.hue_deg, end.hue_deg, t, spec.wrap_hue);
                let h = if idx % 2 == 1 {
                    normalize_hue(base_h + 180.0)
                } else {
                    base_h
                };
                (
                    h,
                    start.saturation + (end.saturation - start.saturation) * t,
                    start.lightness + (end.lightness - start.lightness) * t,
                )
            }
            GradientMode::AnalogousCluster => {
                let span = 60.0 * t;
                (
                    normalize_hue(start.hue_deg + span),
                    start.saturation + (end.saturation - start.saturation) * t,
                    start.lightness + (end.lightness - start.lightness) * t,
                )
            }
        };
        colors.push(HslColor::new(h, s.clamp(0.0, 1.0), l.clamp(0.0, 1.0))?);
    }
    Ok(colors)
}

pub fn select_high_contrast_text(background: RgbColor, min_ratio: f64) -> ContrastEvaluation {
    let dark_soft = RgbColor::new(17, 24, 39);
    let light_soft = RgbColor::new(249, 250, 251);
    let dark_pure = RgbColor::new(0, 0, 0);
    let light_pure = RgbColor::new(255, 255, 255);

    let candidates = [
        (dark_soft, TextPolarity::DarkInk),
        (light_soft, TextPolarity::LightInk),
        (dark_pure, TextPolarity::DarkInk),
        (light_pure, TextPolarity::LightInk),
    ];

    let mut best_fg = dark_pure;
    let mut best_polarity = TextPolarity::DarkInk;
    let mut best_ratio = -1.0;

    for (fg, polarity) in candidates {
        let ratio = fg.contrast_ratio(background);
        if ratio > best_ratio {
            best_ratio = ratio;
            best_fg = fg;
            best_polarity = polarity;
        }
    }

    let threshold = if min_ratio.is_finite() && min_ratio >= 1.0 {
        min_ratio
    } else {
        DEFAULT_MIN_CONTRAST_RATIO
    };

    ContrastEvaluation {
        foreground: best_fg,
        background,
        polarity: best_polarity,
        ratio: best_ratio,
        meets_wcag_aa: best_ratio >= threshold,
        meets_wcag_aaa: best_ratio >= WCAG_AAA_CONTRAST_RATIO,
    }
}

pub fn enforce_contrast_background(
    background: RgbColor,
    min_ratio: f64,
) -> Result<ContrastEvaluation, PaletteError> {
    if !min_ratio.is_finite() || !(1.0..=21.0).contains(&min_ratio) {
        return Err(PaletteError::OutOfRangeValue {
            field: "最低对比度",
        });
    }
    let initial = select_high_contrast_text(background, min_ratio);
    if initial.ratio >= min_ratio {
        return Ok(initial);
    }
    let mut hsl = HslColor::from_rgb(background);
    let direction = match initial.polarity {
        TextPolarity::DarkInk => 1.0,
        TextPolarity::LightInk => -1.0,
    };
    for _ in 0..MAX_CONTRAST_ADJUST_STEPS {
        hsl.lightness = (hsl.lightness + direction * CONTRAST_ADJUST_DELTA).clamp(0.0, 1.0);
        let candidate_bg = hsl.to_rgb();
        let eval = select_high_contrast_text(candidate_bg, min_ratio);
        if eval.ratio >= min_ratio {
            return Ok(eval);
        }
    }
    Err(PaletteError::ContrastThresholdUnreachable)
}

pub struct TrackColorPaletteManager {
    tracks: BTreeMap<TrackId, TrackColorRecord>,
    groups: BTreeMap<GroupId, GroupColorRecord>,
    track_order: Vec<TrackId>,
    presets: BTreeMap<String, PalettePreset>,
    active_preset_id: String,
    min_contrast_ratio: f64,
    current_revision: u64,
    undo_stack: Vec<PaletteSnapshot>,
}

impl Default for TrackColorPaletteManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TrackColorPaletteManager {
    pub fn new() -> Self {
        let mut presets = BTreeMap::new();
        presets.insert(
            "studio_spectrum".to_string(),
            PalettePreset {
                preset_id: "studio_spectrum".to_string(),
                label_zh: "录音室光谱".to_string(),
                base_stops: vec![
                    HslColor {
                        hue_deg: 210.0,
                        saturation: 0.68,
                        lightness: 0.50,
                    },
                    HslColor {
                        hue_deg: 330.0,
                        saturation: 0.64,
                        lightness: 0.54,
                    },
                ],
                default_mode: GradientMode::LinearHueRamp,
                min_contrast_ratio: DEFAULT_MIN_CONTRAST_RATIO,
            },
        );
        presets.insert(
            "warm_analog".to_string(),
            PalettePreset {
                preset_id: "warm_analog".to_string(),
                label_zh: "模拟暖调".to_string(),
                base_stops: vec![
                    HslColor {
                        hue_deg: 24.0,
                        saturation: 0.72,
                        lightness: 0.52,
                    },
                    HslColor {
                        hue_deg: 56.0,
                        saturation: 0.66,
                        lightness: 0.48,
                    },
                ],
                default_mode: GradientMode::HueAndLightnessWave,
                min_contrast_ratio: DEFAULT_MIN_CONTRAST_RATIO,
            },
        );
        presets.insert(
            "high_contrast_stage".to_string(),
            PalettePreset {
                preset_id: "high_contrast_stage".to_string(),
                label_zh: "高对比舞台".to_string(),
                base_stops: vec![
                    HslColor {
                        hue_deg: 190.0,
                        saturation: 0.85,
                        lightness: 0.34,
                    },
                    HslColor {
                        hue_deg: 35.0,
                        saturation: 0.90,
                        lightness: 0.62,
                    },
                ],
                default_mode: GradientMode::ComplementaryPairs,
                min_contrast_ratio: WCAG_AAA_CONTRAST_RATIO,
            },
        );
        Self {
            tracks: BTreeMap::new(),
            groups: BTreeMap::new(),
            track_order: Vec::new(),
            presets,
            active_preset_id: "studio_spectrum".to_string(),
            min_contrast_ratio: DEFAULT_MIN_CONTRAST_RATIO,
            current_revision: 1,
            undo_stack: Vec::new(),
        }
    }

    fn push_undo_snapshot(&mut self) {
        if self.undo_stack.len() >= MAX_UNDO_HISTORY_DEPTH {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(PaletteSnapshot {
            tracks: self.tracks.clone(),
            groups: self.groups.clone(),
            track_order: self.track_order.clone(),
            active_preset_id: self.active_preset_id.clone(),
            revision: self.current_revision,
        });
    }

    fn next_revision(&mut self) -> u64 {
        self.current_revision = self.current_revision.saturating_add(1);
        self.current_revision
    }

    pub fn register_group(
        &mut self,
        group_id: GroupId,
        role: GroupRole,
        base_hsl: HslColor,
        inherit_enabled: bool,
        child_tint_spread: f64,
    ) -> Result<GroupColorRecord, PaletteError> {
        if self.groups.contains_key(&group_id) {
            return Err(PaletteError::DuplicateGroup(group_id));
        }
        let validated_hsl =
            HslColor::new(base_hsl.hue_deg, base_hsl.saturation, base_hsl.lightness)?;
        if !child_tint_spread.is_finite() {
            return Err(PaletteError::NonFiniteParameter("子轨明度偏移跨度"));
        }
        if !(0.0..=MAX_CHILD_TINT_SPREAD).contains(&child_tint_spread) {
            return Err(PaletteError::OutOfRangeValue {
                field: "子轨明度偏移跨度",
            });
        }
        self.push_undo_snapshot();
        let rev = self.next_revision();
        let eval = enforce_contrast_background(validated_hsl.to_rgb(), self.min_contrast_ratio)?;
        let final_hsl = HslColor::from_rgb(eval.background);
        let record = GroupColorRecord {
            group_id,
            role,
            base_color: eval.background,
            base_hsl: final_hsl,
            text_color: eval.foreground,
            contrast_ratio: eval.ratio,
            inherit_enabled,
            child_tint_spread,
            child_ids: BTreeSet::new(),
            revision: rev,
        };
        self.groups.insert(group_id, record.clone());
        Ok(record)
    }

    pub fn register_track(
        &mut self,
        track_id: TrackId,
        group_id: Option<GroupId>,
    ) -> Result<TrackColorRecord, PaletteError> {
        if self.tracks.contains_key(&track_id) {
            return Err(PaletteError::DuplicateTrack(track_id));
        }
        if let Some(gid) = group_id
            && !self.groups.contains_key(&gid)
        {
            return Err(PaletteError::GroupNotFound(gid));
        }
        self.push_undo_snapshot();
        let rev = self.next_revision();
        let slot = self.track_order.len();
        let (hsl, source) = if let Some(gid) = group_id {
            if let Some(group) = self.groups.get_mut(&gid) {
                group.child_ids.insert(track_id);
                if group.inherit_enabled {
                    let child_idx = group.child_ids.len().saturating_sub(1);
                    let shift = ((child_idx as f64) * 0.04).min(group.child_tint_spread);
                    let derived = HslColor {
                        hue_deg: group.base_hsl.hue_deg,
                        saturation: group.base_hsl.saturation,
                        lightness: (group.base_hsl.lightness + shift).clamp(0.10, 0.90),
                    };
                    (
                        derived,
                        TrackColorSource::InheritedFromGroup {
                            group_id: gid,
                            tint_shift: shift,
                        },
                    )
                } else {
                    (
                        self.default_slot_hsl(slot),
                        TrackColorSource::AutoGradient { palette_slot: slot },
                    )
                }
            } else {
                (
                    self.default_slot_hsl(slot),
                    TrackColorSource::AutoGradient { palette_slot: slot },
                )
            }
        } else {
            (
                self.default_slot_hsl(slot),
                TrackColorSource::AutoGradient { palette_slot: slot },
            )
        };
        let eval = enforce_contrast_background(hsl.to_rgb(), self.min_contrast_ratio)?;
        let record = TrackColorRecord {
            track_id,
            group_id,
            color: eval.background,
            hsl: HslColor::from_rgb(eval.background),
            text_color: eval.foreground,
            text_polarity: eval.polarity,
            contrast_ratio: eval.ratio,
            source,
            revision: rev,
        };
        self.tracks.insert(track_id, record.clone());
        self.track_order.push(track_id);
        Ok(record)
    }

    fn default_slot_hsl(&self, slot: usize) -> HslColor {
        let base_hue = normalize_hue(210.0 + (slot as f64) * 28.0);
        HslColor {
            hue_deg: base_hue,
            saturation: 0.65,
            lightness: 0.48,
        }
    }

    pub fn assign_auto_gradient(
        &mut self,
        spec: &GradientSpec,
        respect_manual_override: bool,
    ) -> Result<RefreshSummary, PaletteError> {
        let palette = build_gradient_palette(spec)?;
        self.push_undo_snapshot();
        let rev = self.next_revision();
        let mut updated_tracks = 0usize;
        let mut skipped_manual_overrides = 0usize;
        let mut low_contrast_adjusted = 0usize;
        let mut events = Vec::new();

        for (slot, track_id) in self.track_order.iter().copied().enumerate() {
            if let Some(track) = self.tracks.get_mut(&track_id) {
                if respect_manual_override
                    && matches!(track.source, TrackColorSource::ManualOverride)
                {
                    skipped_manual_overrides += 1;
                    continue;
                }
                let old_color = track.color;
                let old_text = track.text_color;
                let target_hsl = palette[slot % palette.len()];
                let raw_bg = target_hsl.to_rgb();
                let eval = enforce_contrast_background(raw_bg, self.min_contrast_ratio)?;
                if eval.background != raw_bg {
                    low_contrast_adjusted += 1;
                }
                track.color = eval.background;
                track.hsl = HslColor::from_rgb(eval.background);
                track.text_color = eval.foreground;
                track.text_polarity = eval.polarity;
                track.contrast_ratio = eval.ratio;
                track.source = TrackColorSource::AutoGradient { palette_slot: slot };
                track.revision = rev;
                updated_tracks += 1;
                events.push(ColorRefreshEvent {
                    track_id,
                    old_color,
                    new_color: eval.background,
                    old_text,
                    new_text: eval.foreground,
                    reason_zh: "自动渐变色板重分配".to_string(),
                    revision: rev,
                });
            }
        }

        Ok(RefreshSummary {
            updated_tracks,
            skipped_manual_overrides,
            low_contrast_adjusted,
            revision: rev,
            events,
        })
    }

    pub fn set_track_manual_color(
        &mut self,
        track_id: TrackId,
        color: RgbColor,
    ) -> Result<TrackColorRecord, PaletteError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(PaletteError::TrackNotFound(track_id));
        }
        self.push_undo_snapshot();
        let rev = self.next_revision();
        let eval = enforce_contrast_background(color, self.min_contrast_ratio)?;
        if let Some(track) = self.tracks.get_mut(&track_id) {
            track.color = eval.background;
            track.hsl = HslColor::from_rgb(eval.background);
            track.text_color = eval.foreground;
            track.text_polarity = eval.polarity;
            track.contrast_ratio = eval.ratio;
            track.source = TrackColorSource::ManualOverride;
            track.revision = rev;
            return Ok(track.clone());
        }
        Err(PaletteError::TrackNotFound(track_id))
    }

    pub fn clear_track_manual_override(
        &mut self,
        track_id: TrackId,
    ) -> Result<TrackColorRecord, PaletteError> {
        let (group_id, slot) = match self.tracks.get(&track_id) {
            Some(track) => {
                let pos = match self.track_order.iter().position(|id| *id == track_id) {
                    Some(idx) => idx,
                    None => 0,
                };
                (track.group_id, pos)
            }
            None => return Err(PaletteError::TrackNotFound(track_id)),
        };
        self.push_undo_snapshot();
        let rev = self.next_revision();
        let (target_hsl, source) = if let Some(gid) = group_id {
            if let Some(group) = self.groups.get(&gid) {
                if group.inherit_enabled {
                    let child_pos = match group.child_ids.iter().position(|id| *id == track_id) {
                        Some(idx) => idx,
                        None => 0,
                    };
                    let denom = group.child_ids.len().saturating_sub(1);
                    let shift = if denom == 0 {
                        0.0
                    } else {
                        ((child_pos as f64) / (denom as f64)) * group.child_tint_spread
                    };
                    (
                        HslColor {
                            hue_deg: group.base_hsl.hue_deg,
                            saturation: group.base_hsl.saturation,
                            lightness: (group.base_hsl.lightness + shift).clamp(0.10, 0.90),
                        },
                        TrackColorSource::InheritedFromGroup {
                            group_id: gid,
                            tint_shift: shift,
                        },
                    )
                } else {
                    (
                        self.default_slot_hsl(slot),
                        TrackColorSource::AutoGradient { palette_slot: slot },
                    )
                }
            } else {
                (
                    self.default_slot_hsl(slot),
                    TrackColorSource::AutoGradient { palette_slot: slot },
                )
            }
        } else {
            (
                self.default_slot_hsl(slot),
                TrackColorSource::AutoGradient { palette_slot: slot },
            )
        };
        let eval = enforce_contrast_background(target_hsl.to_rgb(), self.min_contrast_ratio)?;
        if let Some(track) = self.tracks.get_mut(&track_id) {
            track.color = eval.background;
            track.hsl = HslColor::from_rgb(eval.background);
            track.text_color = eval.foreground;
            track.text_polarity = eval.polarity;
            track.contrast_ratio = eval.ratio;
            track.source = source;
            track.revision = rev;
            return Ok(track.clone());
        }
        Err(PaletteError::TrackNotFound(track_id))
    }

    pub fn set_group_color(
        &mut self,
        group_id: GroupId,
        new_base_hsl: HslColor,
    ) -> Result<RefreshSummary, PaletteError> {
        if !self.groups.contains_key(&group_id) {
            return Err(PaletteError::GroupNotFound(group_id));
        }
        let validated = HslColor::new(
            new_base_hsl.hue_deg,
            new_base_hsl.saturation,
            new_base_hsl.lightness,
        )?;
        self.push_undo_snapshot();
        let rev = self.next_revision();
        let eval = enforce_contrast_background(validated.to_rgb(), self.min_contrast_ratio)?;
        let final_hsl = HslColor::from_rgb(eval.background);
        if let Some(group) = self.groups.get_mut(&group_id) {
            group.base_color = eval.background;
            group.base_hsl = final_hsl;
            group.text_color = eval.foreground;
            group.contrast_ratio = eval.ratio;
            group.revision = rev;
        }
        self.refresh_group_children_inner(group_id, rev, "编组主色更新触发子轨继承刷新")
    }

    pub fn set_group_inherit_enabled(
        &mut self,
        group_id: GroupId,
        enabled: bool,
    ) -> Result<RefreshSummary, PaletteError> {
        if !self.groups.contains_key(&group_id) {
            return Err(PaletteError::GroupNotFound(group_id));
        }
        self.push_undo_snapshot();
        let rev = self.next_revision();
        if let Some(group) = self.groups.get_mut(&group_id) {
            group.inherit_enabled = enabled;
            group.revision = rev;
        }
        if enabled {
            self.refresh_group_children_inner(group_id, rev, "编组开启子轨颜色继承刷新")
        } else {
            Ok(RefreshSummary {
                updated_tracks: 0,
                skipped_manual_overrides: 0,
                low_contrast_adjusted: 0,
                revision: rev,
                events: Vec::new(),
            })
        }
    }

    pub fn reparent_track(
        &mut self,
        track_id: TrackId,
        new_group_id: Option<GroupId>,
    ) -> Result<RefreshSummary, PaletteError> {
        let old_group_id = match self.tracks.get(&track_id) {
            Some(t) => t.group_id,
            None => return Err(PaletteError::TrackNotFound(track_id)),
        };
        if let Some(gid) = new_group_id
            && !self.groups.contains_key(&gid)
        {
            return Err(PaletteError::GroupNotFound(gid));
        }
        self.push_undo_snapshot();
        let rev = self.next_revision();
        if let Some(old_gid) = old_group_id
            && let Some(old_group) = self.groups.get_mut(&old_gid)
        {
            old_group.child_ids.remove(&track_id);
            old_group.revision = rev;
        }
        if let Some(track) = self.tracks.get_mut(&track_id) {
            track.group_id = new_group_id;
            track.revision = rev;
        }
        if let Some(new_gid) = new_group_id {
            if let Some(new_group) = self.groups.get_mut(&new_gid) {
                new_group.child_ids.insert(track_id);
                new_group.revision = rev;
            }
            return self.refresh_group_children_inner(new_gid, rev, "音轨移入编组触发子轨继承刷新");
        }
        Ok(RefreshSummary {
            updated_tracks: 0,
            skipped_manual_overrides: 0,
            low_contrast_adjusted: 0,
            revision: rev,
            events: Vec::new(),
        })
    }

    pub fn refresh_group_children(
        &mut self,
        group_id: GroupId,
    ) -> Result<RefreshSummary, PaletteError> {
        if !self.groups.contains_key(&group_id) {
            return Err(PaletteError::GroupNotFound(group_id));
        }
        self.push_undo_snapshot();
        let rev = self.next_revision();
        self.refresh_group_children_inner(group_id, rev, "手动触发编组子轨继承刷新")
    }

    fn refresh_group_children_inner(
        &mut self,
        group_id: GroupId,
        rev: u64,
        reason: &str,
    ) -> Result<RefreshSummary, PaletteError> {
        let (base_hsl, inherit_enabled, spread, children): (HslColor, bool, f64, Vec<TrackId>) =
            match self.groups.get(&group_id) {
                Some(group) => (
                    group.base_hsl,
                    group.inherit_enabled,
                    group.child_tint_spread,
                    group.child_ids.iter().copied().collect(),
                ),
                None => return Err(PaletteError::GroupNotFound(group_id)),
            };

        if !inherit_enabled {
            return Ok(RefreshSummary {
                updated_tracks: 0,
                skipped_manual_overrides: 0,
                low_contrast_adjusted: 0,
                revision: rev,
                events: Vec::new(),
            });
        }

        let mut updated_tracks = 0usize;
        let mut skipped_manual_overrides = 0usize;
        let mut low_contrast_adjusted = 0usize;
        let mut events = Vec::new();
        let denom = children.len().saturating_sub(1);

        for (idx, child_id) in children.into_iter().enumerate() {
            if let Some(track) = self.tracks.get_mut(&child_id) {
                if matches!(track.source, TrackColorSource::ManualOverride) {
                    skipped_manual_overrides += 1;
                    continue;
                }
                let old_color = track.color;
                let old_text = track.text_color;
                let shift = if denom == 0 {
                    0.0
                } else {
                    ((idx as f64) / (denom as f64)) * spread
                };
                let derived_hsl = HslColor {
                    hue_deg: base_hsl.hue_deg,
                    saturation: base_hsl.saturation,
                    lightness: (base_hsl.lightness + shift).clamp(0.10, 0.90),
                };
                let raw_bg = derived_hsl.to_rgb();
                let eval = enforce_contrast_background(raw_bg, self.min_contrast_ratio)?;
                if eval.background != raw_bg {
                    low_contrast_adjusted += 1;
                }
                track.color = eval.background;
                track.hsl = HslColor::from_rgb(eval.background);
                track.text_color = eval.foreground;
                track.text_polarity = eval.polarity;
                track.contrast_ratio = eval.ratio;
                track.source = TrackColorSource::InheritedFromGroup {
                    group_id,
                    tint_shift: shift,
                };
                track.revision = rev;
                updated_tracks += 1;
                events.push(ColorRefreshEvent {
                    track_id: child_id,
                    old_color,
                    new_color: eval.background,
                    old_text,
                    new_text: eval.foreground,
                    reason_zh: reason.to_string(),
                    revision: rev,
                });
            }
        }

        Ok(RefreshSummary {
            updated_tracks,
            skipped_manual_overrides,
            low_contrast_adjusted,
            revision: rev,
            events,
        })
    }

    pub fn refresh_all_contrast(&mut self) -> RefreshSummary {
        self.push_undo_snapshot();
        let rev = self.next_revision();
        let mut updated_tracks = 0usize;
        let mut low_contrast_adjusted = 0usize;
        let mut events = Vec::new();
        for track_id in self.track_order.iter().copied() {
            if let Some(track) = self.tracks.get_mut(&track_id) {
                let old_color = track.color;
                let old_text = track.text_color;
                if let Ok(eval) = enforce_contrast_background(track.color, self.min_contrast_ratio)
                    && (eval.background != old_color || eval.foreground != old_text)
                {
                    if eval.background != old_color {
                        low_contrast_adjusted += 1;
                    }
                    track.color = eval.background;
                    track.hsl = HslColor::from_rgb(eval.background);
                    track.text_color = eval.foreground;
                    track.text_polarity = eval.polarity;
                    track.contrast_ratio = eval.ratio;
                    track.revision = rev;
                    updated_tracks += 1;
                    events.push(ColorRefreshEvent {
                        track_id,
                        old_color,
                        new_color: eval.background,
                        old_text,
                        new_text: eval.foreground,
                        reason_zh: "全轨高对比度文字反色校验刷新".to_string(),
                        revision: rev,
                    });
                }
            }
        }
        RefreshSummary {
            updated_tracks,
            skipped_manual_overrides: 0,
            low_contrast_adjusted,
            revision: rev,
            events,
        }
    }

    pub fn apply_preset(
        &mut self,
        preset_id: &str,
        respect_manual_override: bool,
    ) -> Result<RefreshSummary, PaletteError> {
        let preset = match self.presets.get(preset_id) {
            Some(p) => p.clone(),
            None => return Err(PaletteError::PresetNotFound(preset_id.to_string())),
        };
        if preset.base_stops.is_empty() {
            return Err(PaletteError::EmptyGradientStops);
        }
        let start_hsl = preset.base_stops[0];
        let end_hsl = preset.base_stops[preset.base_stops.len() - 1];
        let step_count = self.track_order.len().max(1);
        self.min_contrast_ratio = preset.min_contrast_ratio;
        self.active_preset_id = preset.preset_id;
        let spec = GradientSpec {
            start_hsl,
            end_hsl,
            mode: preset.default_mode,
            step_count,
            wrap_hue: true,
        };
        self.assign_auto_gradient(&spec, respect_manual_override)
    }

    pub fn undo(&mut self) -> Result<u64, PaletteError> {
        let snapshot = match self.undo_stack.pop() {
            Some(s) => s,
            None => return Err(PaletteError::HistoryEmpty),
        };
        self.tracks = snapshot.tracks;
        self.groups = snapshot.groups;
        self.track_order = snapshot.track_order;
        self.active_preset_id = snapshot.active_preset_id;
        self.current_revision = snapshot.revision;
        Ok(self.current_revision)
    }

    pub fn track(&self, track_id: TrackId) -> Option<&TrackColorRecord> {
        self.tracks.get(&track_id)
    }

    pub fn group(&self, group_id: GroupId) -> Option<&GroupColorRecord> {
        self.groups.get(&group_id)
    }

    pub fn revision(&self) -> u64 {
        self.current_revision
    }

    pub fn active_preset_id(&self) -> &str {
        &self.active_preset_id
    }

    pub fn preset_ids(&self) -> Vec<String> {
        self.presets.keys().cloned().collect()
    }

    pub fn stats(&self) -> PaletteStats {
        let mut manual_override_tracks = 0usize;
        let mut inherited_tracks = 0usize;
        let mut auto_gradient_tracks = 0usize;
        for track in self.tracks.values() {
            match track.source {
                TrackColorSource::ManualOverride => manual_override_tracks += 1,
                TrackColorSource::InheritedFromGroup { .. } => inherited_tracks += 1,
                TrackColorSource::AutoGradient { .. } => auto_gradient_tracks += 1,
            }
        }
        PaletteStats {
            total_tracks: self.tracks.len(),
            total_groups: self.groups.len(),
            manual_override_tracks,
            inherited_tracks,
            auto_gradient_tracks,
            preset_count: self.presets.len(),
            undo_depth: self.undo_stack.len(),
        }
    }
}

#[cfg(test)]
mod tests;
