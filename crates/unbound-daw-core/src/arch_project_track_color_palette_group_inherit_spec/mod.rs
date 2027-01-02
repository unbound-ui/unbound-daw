use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaletteInheritError {
    InvalidTrackId(String),
    DuplicateTrackId(String),
    TrackNotFound(String),
    InvalidPaletteId(String),
    DuplicatePaletteId(String),
    PaletteNotFound(String),
    InvalidSlotId(String),
    DuplicateSlotId(String),
    SlotNotFound {
        palette_id: String,
        slot_id: String,
    },
    InvalidHexColor(String),
    InvalidName(String),
    InvalidPolicyParameter(String),
    CycleDetected {
        track_id: String,
        parent_id: String,
    },
    DepthLimitExceeded {
        track_id: String,
        depth: usize,
        max_depth: usize,
    },
    TrackLocked(String),
    OverrideDisallowed {
        track_id: String,
        parent_id: String,
    },
    SnapshotFormatError(String),
    SnapshotChecksumMismatch {
        expected: String,
        actual: String,
    },
}

impl fmt::Display for PaletteInheritError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTrackId(id) => write!(f, "轨道标识非法：'{id}'"),
            Self::DuplicateTrackId(id) => write!(f, "轨道标识重复：'{id}'"),
            Self::TrackNotFound(id) => write!(f, "未找到指定轨道：'{id}'"),
            Self::InvalidPaletteId(id) => write!(f, "调色板标识非法：'{id}'"),
            Self::DuplicatePaletteId(id) => write!(f, "调色板标识重复：'{id}'"),
            Self::PaletteNotFound(id) => write!(f, "未找到指定调色板：'{id}'"),
            Self::InvalidSlotId(id) => write!(f, "色槽标识非法：'{id}'"),
            Self::DuplicateSlotId(id) => write!(f, "色槽标识重复：'{id}'"),
            Self::SlotNotFound {
                palette_id,
                slot_id,
            } => {
                write!(f, "调色板 '{palette_id}' 中未找到色槽 '{slot_id}'")
            }
            Self::InvalidHexColor(raw) => write!(f, "十六进制颜色格式非法：'{raw}'"),
            Self::InvalidName(raw) => write!(f, "名称非法：'{raw}'"),
            Self::InvalidPolicyParameter(detail) => write!(f, "继承策略参数非法：{detail}"),
            Self::CycleDetected {
                track_id,
                parent_id,
            } => {
                write!(f, "检测到轨道层级循环引用：'{track_id}' -> '{parent_id}'")
            }
            Self::DepthLimitExceeded {
                track_id,
                depth,
                max_depth,
            } => {
                write!(f, "轨道 '{track_id}' 继承深度 {depth} 超过上限 {max_depth}")
            }
            Self::TrackLocked(id) => write!(f, "轨道 '{id}' 已锁定颜色，禁止修改"),
            Self::OverrideDisallowed {
                track_id,
                parent_id,
            } => {
                write!(f, "父分组 '{parent_id}' 禁止子轨道 '{track_id}' 覆盖颜色")
            }
            Self::SnapshotFormatError(detail) => write!(f, "快照格式解析失败：{detail}"),
            Self::SnapshotChecksumMismatch { expected, actual } => {
                write!(f, "快照校验和不匹配：期望 {expected}，实际 {actual}")
            }
        }
    }
}

impl std::error::Error for PaletteInheritError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_hex(raw: &str) -> Result<Self, PaletteInheritError> {
        let trimmed = raw.trim();
        let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(PaletteInheritError::InvalidHexColor(raw.to_string()));
        }
        let r = parse_hex_byte(&hex[0..2], raw)?;
        let g = parse_hex_byte(&hex[2..4], raw)?;
        let b = parse_hex_byte(&hex[4..6], raw)?;
        Ok(Self { r, g, b })
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn relative_luminance(self) -> f64 {
        let r = srgb_to_linear(self.r);
        let g = srgb_to_linear(self.g);
        let b = srgb_to_linear(self.b);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    pub fn contrast_ratio(self, other: Self) -> f64 {
        let l1 = self.relative_luminance();
        let l2 = other.relative_luminance();
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    pub fn blend(self, target: Self, ratio: f64) -> Self {
        let t = ratio.clamp(0.0, 1.0);
        let inv = 1.0 - t;
        Self {
            r: (self.r as f64 * inv + target.r as f64 * t)
                .round()
                .clamp(0.0, 255.0) as u8,
            g: (self.g as f64 * inv + target.g as f64 * t)
                .round()
                .clamp(0.0, 255.0) as u8,
            b: (self.b as f64 * inv + target.b as f64 * t)
                .round()
                .clamp(0.0, 255.0) as u8,
        }
    }

    pub fn lighten(self, percent: u8) -> Self {
        let ratio = (percent.min(100) as f64) / 100.0;
        self.blend(Self::new(255, 255, 255), ratio)
    }

    pub fn darken(self, percent: u8) -> Self {
        let ratio = (percent.min(100) as f64) / 100.0;
        self.blend(Self::new(0, 0, 0), ratio)
    }

    pub fn to_hsl(self) -> HslColor {
        let r = self.r as f64 / 255.0;
        let g = self.g as f64 / 255.0;
        let b = self.b as f64 / 255.0;
        let max_v = r.max(g).max(b);
        let min_v = r.min(g).min(b);
        let delta = max_v - min_v;
        let l = (max_v + min_v) * 0.5;
        if delta <= 1e-9 {
            return HslColor { h: 0.0, s: 0.0, l };
        }
        let s = if l < 0.5 {
            delta / (max_v + min_v)
        } else {
            delta / (2.0 - max_v - min_v)
        };
        let mut h = if (max_v - r).abs() <= 1e-9 {
            ((g - b) / delta).rem_euclid(6.0)
        } else if (max_v - g).abs() <= 1e-9 {
            (b - r) / delta + 2.0
        } else {
            (r - g) / delta + 4.0
        };
        h *= 60.0;
        HslColor {
            h: h.rem_euclid(360.0),
            s: s.clamp(0.0, 1.0),
            l: l.clamp(0.0, 1.0),
        }
    }

    pub fn rotate_hue(self, degrees: f64) -> Self {
        let mut hsl = self.to_hsl();
        hsl.h = (hsl.h + degrees).rem_euclid(360.0);
        hsl.to_rgb()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HslColor {
    pub h: f64,
    pub s: f64,
    pub l: f64,
}

impl HslColor {
    pub fn to_rgb(self) -> RgbColor {
        let h = self.h.rem_euclid(360.0);
        let s = self.s.clamp(0.0, 1.0);
        let l = self.l.clamp(0.0, 1.0);
        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let x = c * (1.0 - (((h / 60.0).rem_euclid(2.0)) - 1.0).abs());
        let m = l - c * 0.5;
        let (rp, gp, bp) = if h < 60.0 {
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
            r: ((rp + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            g: ((gp + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            b: ((bp + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        }
    }
}

fn parse_hex_byte(pair: &str, raw: &str) -> Result<u8, PaletteInheritError> {
    u8::from_str_radix(pair, 16).map_err(|_| PaletteInheritError::InvalidHexColor(raw.to_string()))
}

fn srgb_to_linear(channel: u8) -> f64 {
    let c = channel as f64 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn validate_identifier(raw: &str, is_track: bool) -> Result<String, PaletteInheritError> {
    let trimmed = raw.trim();
    let valid = !trimmed.is_empty()
        && trimmed.len() <= 64
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.');
    if !valid {
        return if is_track {
            Err(PaletteInheritError::InvalidTrackId(raw.to_string()))
        } else {
            Err(PaletteInheritError::InvalidPaletteId(raw.to_string()))
        };
    }
    Ok(trimmed.to_string())
}

fn validate_slot_id(raw: &str) -> Result<String, PaletteInheritError> {
    let trimmed = raw.trim();
    let valid = !trimmed.is_empty()
        && trimmed.len() <= 48
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if !valid {
        return Err(PaletteInheritError::InvalidSlotId(raw.to_string()));
    }
    Ok(trimmed.to_string())
}

fn validate_display_name(raw: &str) -> Result<String, PaletteInheritError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 128 || trimmed.chars().any(|c| c.is_control()) {
        return Err(PaletteInheritError::InvalidName(raw.to_string()));
    }
    Ok(trimmed.to_string())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteSlot {
    pub slot_id: String,
    pub label: String,
    pub color: RgbColor,
    pub semantic_tag: String,
    pub locked: bool,
}

impl PaletteSlot {
    pub fn new(
        slot_id: &str,
        label: &str,
        color: RgbColor,
        semantic_tag: &str,
        locked: bool,
    ) -> Result<Self, PaletteInheritError> {
        Ok(Self {
            slot_id: validate_slot_id(slot_id)?,
            label: validate_display_name(label)?,
            color,
            semantic_tag: validate_display_name(semantic_tag)?,
            locked,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorPalette {
    pub palette_id: String,
    pub name: String,
    pub version: u32,
    pub slots: BTreeMap<String, PaletteSlot>,
    pub order: Vec<String>,
}

impl ColorPalette {
    pub fn new(palette_id: &str, name: &str, version: u32) -> Result<Self, PaletteInheritError> {
        let id = validate_identifier(palette_id, false)?;
        let display = validate_display_name(name)?;
        if version == 0 {
            return Err(PaletteInheritError::InvalidPolicyParameter(
                "调色板版本号必须大于 0".to_string(),
            ));
        }
        Ok(Self {
            palette_id: id,
            name: display,
            version,
            slots: BTreeMap::new(),
            order: Vec::new(),
        })
    }

    pub fn add_slot(&mut self, slot: PaletteSlot) -> Result<(), PaletteInheritError> {
        if self.slots.contains_key(&slot.slot_id) {
            return Err(PaletteInheritError::DuplicateSlotId(slot.slot_id));
        }
        self.order.push(slot.slot_id.clone());
        self.slots.insert(slot.slot_id.clone(), slot);
        Ok(())
    }

    pub fn get_slot(&self, slot_id: &str) -> Result<&PaletteSlot, PaletteInheritError> {
        self.slots
            .get(slot_id)
            .ok_or_else(|| PaletteInheritError::SlotNotFound {
                palette_id: self.palette_id.clone(),
                slot_id: slot_id.to_string(),
            })
    }

    pub fn standard_studio_palette() -> Result<Self, PaletteInheritError> {
        let mut p = Self::new("studio.default", "标准录音室调色板", 1)?;
        p.add_slot(PaletteSlot::new(
            "drums",
            "鼓组",
            RgbColor::new(214, 72, 66),
            "rhythm",
            false,
        )?)?;
        p.add_slot(PaletteSlot::new(
            "bass",
            "贝斯",
            RgbColor::new(52, 118, 209),
            "lowend",
            false,
        )?)?;
        p.add_slot(PaletteSlot::new(
            "guitars",
            "吉他",
            RgbColor::new(230, 152, 46),
            "harmony",
            false,
        )?)?;
        p.add_slot(PaletteSlot::new(
            "keys",
            "键盘",
            RgbColor::new(146, 86, 209),
            "harmony",
            false,
        )?)?;
        p.add_slot(PaletteSlot::new(
            "vocals",
            "人声",
            RgbColor::new(46, 178, 134),
            "lead",
            false,
        )?)?;
        p.add_slot(PaletteSlot::new(
            "fx",
            "效果",
            RgbColor::new(92, 184, 214),
            "ambient",
            false,
        )?)?;
        p.add_slot(PaletteSlot::new(
            "master",
            "主总线",
            RgbColor::new(112, 120, 134),
            "output",
            true,
        )?)?;
        Ok(p)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackKind {
    Master,
    Folder,
    Bus,
    Group,
    Audio,
    Midi,
    Instrument,
    Aux,
    Vca,
}

impl TrackKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Master => "master",
            Self::Folder => "folder",
            Self::Bus => "bus",
            Self::Group => "group",
            Self::Audio => "audio",
            Self::Midi => "midi",
            Self::Instrument => "instrument",
            Self::Aux => "aux",
            Self::Vca => "vca",
        }
    }

    pub fn from_token(raw: &str) -> Result<Self, PaletteInheritError> {
        match raw.trim() {
            "master" => Ok(Self::Master),
            "folder" => Ok(Self::Folder),
            "bus" => Ok(Self::Bus),
            "group" => Ok(Self::Group),
            "audio" => Ok(Self::Audio),
            "midi" => Ok(Self::Midi),
            "instrument" => Ok(Self::Instrument),
            "aux" => Ok(Self::Aux),
            "vca" => Ok(Self::Vca),
            _ => Err(PaletteInheritError::SnapshotFormatError(format!(
                "未知轨道类型：'{raw}'"
            ))),
        }
    }

    pub fn is_container(self) -> bool {
        matches!(self, Self::Folder | Self::Bus | Self::Group | Self::Master)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ColorBinding {
    Inherit,
    Explicit(RgbColor),
    PaletteSlot { palette_id: String, slot_id: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InheritMode {
    FollowParent,
    FollowRootGroup,
    FixedOwn,
    FollowNearestUnlocked,
}

impl InheritMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FollowParent => "follow_parent",
            Self::FollowRootGroup => "follow_root_group",
            Self::FixedOwn => "fixed_own",
            Self::FollowNearestUnlocked => "follow_nearest_unlocked",
        }
    }

    pub fn from_token(raw: &str) -> Result<Self, PaletteInheritError> {
        match raw.trim() {
            "follow_parent" => Ok(Self::FollowParent),
            "follow_root_group" => Ok(Self::FollowRootGroup),
            "fixed_own" => Ok(Self::FixedOwn),
            "follow_nearest_unlocked" => Ok(Self::FollowNearestUnlocked),
            _ => Err(PaletteInheritError::SnapshotFormatError(format!(
                "未知继承模式：'{raw}'"
            ))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TintStrategy {
    Exact,
    LightenByDepth { step_percent: u8 },
    DarkenByDepth { step_percent: u8 },
    RotateHueByIndex { step_deg: u16 },
}

impl TintStrategy {
    pub fn validate(self) -> Result<(), PaletteInheritError> {
        match self {
            Self::Exact => Ok(()),
            Self::LightenByDepth { step_percent } | Self::DarkenByDepth { step_percent } => {
                if step_percent > 45 {
                    return Err(PaletteInheritError::InvalidPolicyParameter(
                        "每级明暗偏移百分比不能超过 45".to_string(),
                    ));
                }
                Ok(())
            }
            Self::RotateHueByIndex { step_deg } => {
                if step_deg > 180 {
                    return Err(PaletteInheritError::InvalidPolicyParameter(
                        "色相旋转步长不能超过 180 度".to_string(),
                    ));
                }
                Ok(())
            }
        }
    }

    pub fn apply(self, base: RgbColor, depth: usize, sibling_index: usize) -> RgbColor {
        match self {
            Self::Exact => base,
            Self::LightenByDepth { step_percent } => {
                let total = (depth.saturating_mul(step_percent as usize)).min(75) as u8;
                base.lighten(total)
            }
            Self::DarkenByDepth { step_percent } => {
                let total = (depth.saturating_mul(step_percent as usize)).min(75) as u8;
                base.darken(total)
            }
            Self::RotateHueByIndex { step_deg } => {
                let angle = (sibling_index.saturating_mul(step_deg as usize) % 360) as f64;
                base.rotate_hue(angle)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InheritPolicy {
    pub mode: InheritMode,
    pub tint_strategy: TintStrategy,
    pub propagate_to_children: bool,
    pub allow_child_override: bool,
    pub contrast_guard_min_ratio: f64,
}

impl InheritPolicy {
    pub fn default_follow() -> Self {
        Self {
            mode: InheritMode::FollowParent,
            tint_strategy: TintStrategy::Exact,
            propagate_to_children: true,
            allow_child_override: true,
            contrast_guard_min_ratio: 1.0,
        }
    }

    pub fn validate(&self) -> Result<(), PaletteInheritError> {
        self.tint_strategy.validate()?;
        if !self.contrast_guard_min_ratio.is_finite()
            || self.contrast_guard_min_ratio < 1.0
            || self.contrast_guard_min_ratio > 21.0
        {
            return Err(PaletteInheritError::InvalidPolicyParameter(
                "对比度保护阈值必须在 1.0 到 21.0 之间".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrackNode {
    pub id: String,
    pub name: String,
    pub kind: TrackKind,
    pub parent_id: Option<String>,
    pub children: Vec<String>,
    pub binding: ColorBinding,
    pub policy: InheritPolicy,
    pub locked: bool,
    pub revision: u64,
}

impl TrackNode {
    pub fn new(
        id: &str,
        name: &str,
        kind: TrackKind,
        parent_id: Option<&str>,
    ) -> Result<Self, PaletteInheritError> {
        let valid_id = validate_identifier(id, true)?;
        let valid_name = validate_display_name(name)?;
        let valid_parent = match parent_id {
            Some(pid) => Some(validate_identifier(pid, true)?),
            None => None,
        };
        Ok(Self {
            id: valid_id,
            name: valid_name,
            kind,
            parent_id: valid_parent,
            children: Vec::new(),
            binding: ColorBinding::Inherit,
            policy: InheritPolicy::default_follow(),
            locked: false,
            revision: 1,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorAssignmentSource {
    Explicit,
    PaletteSlot,
    InheritedFromParent,
    InheritedFromRootGroup,
    FallbackDefault,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedTrackColor {
    pub track_id: String,
    pub color: RgbColor,
    pub source: ColorAssignmentSource,
    pub origin_track_id: Option<String>,
    pub palette_ref: Option<(String, String)>,
    pub depth: usize,
    pub hops: usize,
    pub tint_applied: bool,
    pub contrast_adjusted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditFinding {
    pub severity: AuditSeverity,
    pub code: String,
    pub track_id: Option<String>,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditReport {
    pub findings: Vec<AuditFinding>,
    pub error_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorDiffEntry {
    pub track_id: String,
    pub before: Option<RgbColor>,
    pub after: Option<RgbColor>,
}

#[derive(Clone, Debug)]
pub struct TrackColorHierarchy {
    pub palettes: BTreeMap<String, ColorPalette>,
    pub tracks: BTreeMap<String, TrackNode>,
    pub default_color: RgbColor,
    pub max_depth: usize,
}

impl TrackColorHierarchy {
    pub fn new(default_color: RgbColor, max_depth: usize) -> Result<Self, PaletteInheritError> {
        if max_depth == 0 || max_depth > 64 {
            return Err(PaletteInheritError::InvalidPolicyParameter(
                "最大继承深度必须在 1 到 64 之间".to_string(),
            ));
        }
        Ok(Self {
            palettes: BTreeMap::new(),
            tracks: BTreeMap::new(),
            default_color,
            max_depth,
        })
    }

    pub fn register_palette(&mut self, palette: ColorPalette) -> Result<(), PaletteInheritError> {
        if self.palettes.contains_key(&palette.palette_id) {
            return Err(PaletteInheritError::DuplicatePaletteId(palette.palette_id));
        }
        self.palettes.insert(palette.palette_id.clone(), palette);
        Ok(())
    }

    pub fn upsert_palette(&mut self, palette: ColorPalette) {
        self.palettes.insert(palette.palette_id.clone(), palette);
    }

    pub fn add_track(&mut self, mut node: TrackNode) -> Result<(), PaletteInheritError> {
        if self.tracks.contains_key(&node.id) {
            return Err(PaletteInheritError::DuplicateTrackId(node.id));
        }
        node.policy.validate()?;
        if let Some(pid) = node.parent_id.as_deref() {
            if pid == node.id {
                return Err(PaletteInheritError::CycleDetected {
                    track_id: node.id,
                    parent_id: pid.to_string(),
                });
            }
            if !self.tracks.contains_key(pid) {
                return Err(PaletteInheritError::TrackNotFound(pid.to_string()));
            }
            let parent_depth = self.compute_depth(pid)?;
            let new_depth = parent_depth + 1;
            if new_depth > self.max_depth {
                return Err(PaletteInheritError::DepthLimitExceeded {
                    track_id: node.id,
                    depth: new_depth,
                    max_depth: self.max_depth,
                });
            }
            if let Some(parent) = self.tracks.get_mut(pid) {
                if !parent.children.contains(&node.id) {
                    parent.children.push(node.id.clone());
                }
            }
        }
        self.validate_binding(&node.binding)?;
        node.children.clear();
        self.tracks.insert(node.id.clone(), node);
        Ok(())
    }

    fn validate_binding(&self, binding: &ColorBinding) -> Result<(), PaletteInheritError> {
        match binding {
            ColorBinding::Inherit | ColorBinding::Explicit(_) => Ok(()),
            ColorBinding::PaletteSlot {
                palette_id,
                slot_id,
            } => {
                let palette = self
                    .palettes
                    .get(palette_id)
                    .ok_or_else(|| PaletteInheritError::PaletteNotFound(palette_id.clone()))?;
                palette.get_slot(slot_id)?;
                Ok(())
            }
        }
    }

    pub fn compute_depth(&self, track_id: &str) -> Result<usize, PaletteInheritError> {
        let mut depth = 0usize;
        let mut visited = BTreeSet::new();
        let mut current_id = track_id;
        loop {
            if !visited.insert(current_id.to_string()) {
                return Err(PaletteInheritError::CycleDetected {
                    track_id: track_id.to_string(),
                    parent_id: current_id.to_string(),
                });
            }
            let node = self
                .tracks
                .get(current_id)
                .ok_or_else(|| PaletteInheritError::TrackNotFound(current_id.to_string()))?;
            match node.parent_id.as_deref() {
                Some(pid) => {
                    depth += 1;
                    if depth > self.max_depth {
                        return Err(PaletteInheritError::DepthLimitExceeded {
                            track_id: track_id.to_string(),
                            depth,
                            max_depth: self.max_depth,
                        });
                    }
                    current_id = pid;
                }
                None => return Ok(depth),
            }
        }
    }

    pub fn set_track_binding(
        &mut self,
        track_id: &str,
        binding: ColorBinding,
        force: bool,
    ) -> Result<(), PaletteInheritError> {
        self.validate_binding(&binding)?;
        let (locked, parent_id) = {
            let node = self
                .tracks
                .get(track_id)
                .ok_or_else(|| PaletteInheritError::TrackNotFound(track_id.to_string()))?;
            (node.locked, node.parent_id.clone())
        };
        if locked && !force {
            return Err(PaletteInheritError::TrackLocked(track_id.to_string()));
        }
        if !force && !matches!(binding, ColorBinding::Inherit) {
            if let Some(pid) = parent_id.as_deref() {
                if let Some(parent) = self.tracks.get(pid) {
                    if !parent.policy.allow_child_override {
                        return Err(PaletteInheritError::OverrideDisallowed {
                            track_id: track_id.to_string(),
                            parent_id: pid.to_string(),
                        });
                    }
                }
            }
        }
        if let Some(node) = self.tracks.get_mut(track_id) {
            node.binding = binding;
            node.revision = node.revision.saturating_add(1);
        }
        Ok(())
    }

    pub fn set_track_policy(
        &mut self,
        track_id: &str,
        policy: InheritPolicy,
    ) -> Result<(), PaletteInheritError> {
        policy.validate()?;
        let node = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| PaletteInheritError::TrackNotFound(track_id.to_string()))?;
        node.policy = policy;
        node.revision = node.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_track_locked(
        &mut self,
        track_id: &str,
        locked: bool,
    ) -> Result<(), PaletteInheritError> {
        let node = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| PaletteInheritError::TrackNotFound(track_id.to_string()))?;
        node.locked = locked;
        node.revision = node.revision.saturating_add(1);
        Ok(())
    }

    pub fn clear_override_to_inherit(
        &mut self,
        track_id: &str,
        force: bool,
    ) -> Result<(), PaletteInheritError> {
        self.set_track_binding(track_id, ColorBinding::Inherit, force)
    }

    pub fn reparent_track(
        &mut self,
        track_id: &str,
        new_parent_id: Option<&str>,
    ) -> Result<(), PaletteInheritError> {
        if !self.tracks.contains_key(track_id) {
            return Err(PaletteInheritError::TrackNotFound(track_id.to_string()));
        }
        if let Some(pid) = new_parent_id {
            if pid == track_id {
                return Err(PaletteInheritError::CycleDetected {
                    track_id: track_id.to_string(),
                    parent_id: pid.to_string(),
                });
            }
            if !self.tracks.contains_key(pid) {
                return Err(PaletteInheritError::TrackNotFound(pid.to_string()));
            }
            let mut cursor = Some(pid.to_string());
            let mut visited = BTreeSet::new();
            while let Some(cur) = cursor {
                if cur == track_id {
                    return Err(PaletteInheritError::CycleDetected {
                        track_id: track_id.to_string(),
                        parent_id: pid.to_string(),
                    });
                }
                if !visited.insert(cur.clone()) {
                    return Err(PaletteInheritError::CycleDetected {
                        track_id: track_id.to_string(),
                        parent_id: cur,
                    });
                }
                cursor = self.tracks.get(&cur).and_then(|n| n.parent_id.clone());
            }
            let parent_depth = self.compute_depth(pid)?;
            let subtree_height = self.compute_subtree_height(track_id)?;
            let max_result_depth = parent_depth + 1 + subtree_height;
            if max_result_depth > self.max_depth {
                return Err(PaletteInheritError::DepthLimitExceeded {
                    track_id: track_id.to_string(),
                    depth: max_result_depth,
                    max_depth: self.max_depth,
                });
            }
        }
        let old_parent = self.tracks.get(track_id).and_then(|n| n.parent_id.clone());
        if let Some(old_pid) = old_parent {
            if let Some(old_p) = self.tracks.get_mut(&old_pid) {
                old_p.children.retain(|c| c != track_id);
            }
        }
        if let Some(new_pid) = new_parent_id {
            if let Some(new_p) = self.tracks.get_mut(new_pid) {
                if !new_p.children.iter().any(|c| c == track_id) {
                    new_p.children.push(track_id.to_string());
                }
            }
        }
        if let Some(node) = self.tracks.get_mut(track_id) {
            node.parent_id = new_parent_id.map(str::to_string);
            node.revision = node.revision.saturating_add(1);
        }
        Ok(())
    }

    fn compute_subtree_height(&self, root_id: &str) -> Result<usize, PaletteInheritError> {
        let mut stack = vec![(root_id.to_string(), 0usize)];
        let mut visited = BTreeSet::new();
        let mut max_h = 0usize;
        while let Some((cur, h)) = stack.pop() {
            if !visited.insert(cur.clone()) {
                return Err(PaletteInheritError::CycleDetected {
                    track_id: root_id.to_string(),
                    parent_id: cur,
                });
            }
            if h > max_h {
                max_h = h;
            }
            if let Some(node) = self.tracks.get(&cur) {
                for child in &node.children {
                    stack.push((child.clone(), h + 1));
                }
            }
        }
        Ok(max_h)
    }

    pub fn propagate_group_color(
        &mut self,
        group_id: &str,
        reset_children_to_inherit: bool,
        respect_locks: bool,
    ) -> Result<usize, PaletteInheritError> {
        if !self.tracks.contains_key(group_id) {
            return Err(PaletteInheritError::TrackNotFound(group_id.to_string()));
        }
        let mut updated = 0usize;
        let mut queue = Vec::new();
        if let Some(root) = self.tracks.get(group_id) {
            queue.extend(root.children.iter().cloned());
        }
        let mut visited = BTreeSet::new();
        while let Some(child_id) = queue.pop() {
            if !visited.insert(child_id.clone()) {
                continue;
            }
            let (locked, grand_children, already_inherit) = match self.tracks.get(&child_id) {
                Some(n) => (
                    n.locked,
                    n.children.clone(),
                    matches!(n.binding, ColorBinding::Inherit),
                ),
                None => continue,
            };
            if reset_children_to_inherit && !already_inherit && (!respect_locks || !locked) {
                if let Some(node) = self.tracks.get_mut(&child_id) {
                    node.binding = ColorBinding::Inherit;
                    node.revision = node.revision.saturating_add(1);
                    updated += 1;
                }
            }
            queue.extend(grand_children);
        }
        Ok(updated)
    }

    pub fn apply_palette_swap(
        &mut self,
        from_palette_id: &str,
        to_palette_id: &str,
    ) -> Result<usize, PaletteInheritError> {
        let target_palette = self
            .palettes
            .get(to_palette_id)
            .ok_or_else(|| PaletteInheritError::PaletteNotFound(to_palette_id.to_string()))?;
        let mut changed = 0usize;
        for node in self.tracks.values_mut() {
            if let ColorBinding::PaletteSlot {
                palette_id,
                slot_id,
            } = &node.binding
            {
                if palette_id == from_palette_id && target_palette.slots.contains_key(slot_id) {
                    node.binding = ColorBinding::PaletteSlot {
                        palette_id: to_palette_id.to_string(),
                        slot_id: slot_id.clone(),
                    };
                    node.revision = node.revision.saturating_add(1);
                    changed += 1;
                }
            }
        }
        Ok(changed)
    }

    fn sibling_index(&self, track_id: &str) -> usize {
        let Some(node) = self.tracks.get(track_id) else {
            return 0;
        };
        let Some(pid) = node.parent_id.as_deref() else {
            return 0;
        };
        let Some(parent) = self.tracks.get(pid) else {
            return 0;
        };
        parent
            .children
            .iter()
            .position(|c| c == track_id)
            .unwrap_or(0)
    }

    pub fn resolve_color(&self, track_id: &str) -> Result<ResolvedTrackColor, PaletteInheritError> {
        let start = self
            .tracks
            .get(track_id)
            .ok_or_else(|| PaletteInheritError::TrackNotFound(track_id.to_string()))?;
        let depth = self.compute_depth(track_id)?;
        let sibling_idx = self.sibling_index(track_id);

        if let Some(direct) = self.try_resolve_node_binding(start)? {
            return Ok(ResolvedTrackColor {
                track_id: start.id.clone(),
                color: direct.0,
                source: direct.1,
                origin_track_id: Some(start.id.clone()),
                palette_ref: direct.2,
                depth,
                hops: 0,
                tint_applied: false,
                contrast_adjusted: false,
            });
        }

        if matches!(start.policy.mode, InheritMode::FixedOwn) {
            return Ok(ResolvedTrackColor {
                track_id: start.id.clone(),
                color: self.default_color,
                source: ColorAssignmentSource::FallbackDefault,
                origin_track_id: None,
                palette_ref: None,
                depth,
                hops: 0,
                tint_applied: false,
                contrast_adjusted: false,
            });
        }

        let mut hops = 0usize;
        let mut cursor = start.parent_id.as_deref();
        let mut visited = BTreeSet::new();
        visited.insert(start.id.clone());

        let mut resolved_base = self.default_color;
        let mut resolved_source = ColorAssignmentSource::FallbackDefault;
        let mut origin_id = None;
        let mut palette_ref = None;

        if matches!(start.policy.mode, InheritMode::FollowRootGroup) {
            let mut root_candidate: Option<&TrackNode> = None;
            while let Some(pid) = cursor {
                if !visited.insert(pid.to_string()) {
                    return Err(PaletteInheritError::CycleDetected {
                        track_id: start.id.clone(),
                        parent_id: pid.to_string(),
                    });
                }
                let node = self
                    .tracks
                    .get(pid)
                    .ok_or_else(|| PaletteInheritError::TrackNotFound(pid.to_string()))?;
                hops += 1;
                root_candidate = Some(node);
                cursor = node.parent_id.as_deref();
            }
            if let Some(root) = root_candidate {
                if root.policy.propagate_to_children {
                    if let Some((c, _, pref)) = self.try_resolve_node_binding(root)? {
                        resolved_base = c;
                        resolved_source = ColorAssignmentSource::InheritedFromRootGroup;
                        origin_id = Some(root.id.clone());
                        palette_ref = pref;
                    }
                }
            }
        } else {
            while let Some(pid) = cursor {
                if !visited.insert(pid.to_string()) {
                    return Err(PaletteInheritError::CycleDetected {
                        track_id: start.id.clone(),
                        parent_id: pid.to_string(),
                    });
                }
                let node = self
                    .tracks
                    .get(pid)
                    .ok_or_else(|| PaletteInheritError::TrackNotFound(pid.to_string()))?;
                hops += 1;
                if matches!(start.policy.mode, InheritMode::FollowNearestUnlocked) && node.locked {
                    cursor = node.parent_id.as_deref();
                    continue;
                }
                if node.policy.propagate_to_children {
                    if let Some((c, _, pref)) = self.try_resolve_node_binding(node)? {
                        resolved_base = c;
                        resolved_source = ColorAssignmentSource::InheritedFromParent;
                        origin_id = Some(node.id.clone());
                        palette_ref = pref;
                        break;
                    }
                }
                cursor = node.parent_id.as_deref();
            }
        }

        let tinted = start
            .policy
            .tint_strategy
            .apply(resolved_base, hops, sibling_idx);
        let tint_applied = tinted != resolved_base;

        let mut final_color = tinted;
        let mut contrast_adjusted = false;
        if start.policy.contrast_guard_min_ratio > 1.0 && origin_id.is_some() {
            let ratio = final_color.contrast_ratio(resolved_base);
            if ratio < start.policy.contrast_guard_min_ratio {
                let candidate_light = resolved_base.lighten(45);
                let candidate_dark = resolved_base.darken(45);
                let light_ratio = candidate_light.contrast_ratio(resolved_base);
                let dark_ratio = candidate_dark.contrast_ratio(resolved_base);
                final_color = if light_ratio >= dark_ratio {
                    candidate_light
                } else {
                    candidate_dark
                };
                contrast_adjusted = final_color != tinted;
            }
        }

        Ok(ResolvedTrackColor {
            track_id: start.id.clone(),
            color: final_color,
            source: resolved_source,
            origin_track_id: origin_id,
            palette_ref,
            depth,
            hops,
            tint_applied,
            contrast_adjusted,
        })
    }

    fn try_resolve_node_binding(
        &self,
        node: &TrackNode,
    ) -> Result<
        Option<(RgbColor, ColorAssignmentSource, Option<(String, String)>)>,
        PaletteInheritError,
    > {
        match &node.binding {
            ColorBinding::Inherit => Ok(None),
            ColorBinding::Explicit(c) => Ok(Some((*c, ColorAssignmentSource::Explicit, None))),
            ColorBinding::PaletteSlot {
                palette_id,
                slot_id,
            } => {
                let palette = self
                    .palettes
                    .get(palette_id)
                    .ok_or_else(|| PaletteInheritError::PaletteNotFound(palette_id.clone()))?;
                let slot = palette.get_slot(slot_id)?;
                Ok(Some((
                    slot.color,
                    ColorAssignmentSource::PaletteSlot,
                    Some((palette_id.clone(), slot_id.clone())),
                )))
            }
        }
    }

    pub fn resolve_all(&self) -> Result<BTreeMap<String, ResolvedTrackColor>, PaletteInheritError> {
        let mut out = BTreeMap::new();
        for id in self.tracks.keys() {
            out.insert(id.clone(), self.resolve_color(id)?);
        }
        Ok(out)
    }

    pub fn audit_hierarchy(&self, min_sibling_contrast: f64) -> AuditReport {
        let mut findings = Vec::new();
        let mut error_count = 0usize;
        let mut warning_count = 0usize;
        let mut info_count = 0usize;

        for (id, node) in &self.tracks {
            if let Some(pid) = node.parent_id.as_deref() {
                if !self.tracks.contains_key(pid) {
                    findings.push(AuditFinding {
                        severity: AuditSeverity::Error,
                        code: "ORPHAN_PARENT".to_string(),
                        track_id: Some(id.clone()),
                        message: format!("轨道 '{id}' 引用了不存在的父分组 '{pid}'"),
                    });
                    error_count += 1;
                } else if let Some(parent) = self.tracks.get(pid) {
                    if !parent.policy.allow_child_override
                        && !matches!(node.binding, ColorBinding::Inherit)
                    {
                        findings.push(AuditFinding {
                            severity: AuditSeverity::Warning,
                            code: "OVERRIDE_POLICY_CONFLICT".to_string(),
                            track_id: Some(id.clone()),
                            message: format!(
                                "轨道 '{id}' 存在颜色覆盖，但父分组 '{pid}' 策略禁止子轨道覆盖"
                            ),
                        });
                        warning_count += 1;
                    }
                }
            }
            if let Err(err) = self.validate_binding(&node.binding) {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Error,
                    code: "BROKEN_PALETTE_BINDING".to_string(),
                    track_id: Some(id.clone()),
                    message: err.to_string(),
                });
                error_count += 1;
            }
            match self.compute_depth(id) {
                Ok(d) => {
                    if d >= self.max_depth.saturating_sub(1) && self.max_depth >= 3 {
                        findings.push(AuditFinding {
                            severity: AuditSeverity::Info,
                            code: "DEEP_INHERITANCE".to_string(),
                            track_id: Some(id.clone()),
                            message: format!(
                                "轨道 '{id}' 继承深度为 {d}，接近上限 {}",
                                self.max_depth
                            ),
                        });
                        info_count += 1;
                    }
                }
                Err(err) => {
                    findings.push(AuditFinding {
                        severity: AuditSeverity::Error,
                        code: "HIERARCHY_GRAPH_ERROR".to_string(),
                        track_id: Some(id.clone()),
                        message: err.to_string(),
                    });
                    error_count += 1;
                }
            }
        }

        if min_sibling_contrast > 1.0 {
            if let Ok(resolved) = self.resolve_all() {
                for parent in self.tracks.values() {
                    for pair in parent.children.windows(2) {
                        if let (Some(a), Some(b)) = (resolved.get(&pair[0]), resolved.get(&pair[1]))
                        {
                            let ratio = a.color.contrast_ratio(b.color);
                            if ratio < min_sibling_contrast {
                                findings.push(AuditFinding {
                                    severity: AuditSeverity::Warning,
                                    code: "LOW_SIBLING_CONTRAST".to_string(),
                                    track_id: Some(b.track_id.clone()),
                                    message: format!(
                                        "相邻子轨道 '{}' 与 '{}' 对比度 {:.2} 低于阈值 {:.2}",
                                        a.track_id, b.track_id, ratio, min_sibling_contrast
                                    ),
                                });
                                warning_count += 1;
                            }
                        }
                    }
                }
            }
        }

        AuditReport {
            findings,
            error_count,
            warning_count,
            info_count,
        }
    }

    pub fn export_snapshot_text(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "HEADER|1|{}|{}",
            self.default_color.to_hex(),
            self.max_depth
        ));
        for palette in self.palettes.values() {
            lines.push(format!(
                "PALETTE|{}|{}|{}",
                palette.palette_id, palette.version, palette.name
            ));
            for slot_id in &palette.order {
                if let Some(slot) = palette.slots.get(slot_id) {
                    lines.push(format!(
                        "SLOT|{}|{}|{}|{}|{}|{}",
                        palette.palette_id,
                        slot.slot_id,
                        slot.color.to_hex(),
                        slot.label,
                        slot.semantic_tag,
                        if slot.locked { 1 } else { 0 }
                    ));
                }
            }
        }
        for node in self.tracks.values() {
            let parent_token = node.parent_id.as_deref().unwrap_or("-");
            let binding_token = match &node.binding {
                ColorBinding::Inherit => "inherit".to_string(),
                ColorBinding::Explicit(c) => format!("explicit:{}", c.to_hex()),
                ColorBinding::PaletteSlot {
                    palette_id,
                    slot_id,
                } => {
                    format!("slot:{palette_id}:{slot_id}")
                }
            };
            lines.push(format!(
                "TRACK|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                node.id,
                node.name,
                node.kind.as_str(),
                parent_token,
                binding_token,
                node.policy.mode.as_str(),
                if node.policy.propagate_to_children {
                    1
                } else {
                    0
                },
                if node.policy.allow_child_override {
                    1
                } else {
                    0
                },
                if node.locked { 1 } else { 0 }
            ));
        }
        let body = lines.join("\n");
        let hash = fnv1a_64(body.as_bytes());
        format!("{body}\nCHECKSUM|{hash:016X}")
    }

    pub fn import_snapshot_text(raw: &str) -> Result<Self, PaletteInheritError> {
        let mut lines: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).collect();
        if lines.len() < 2 {
            return Err(PaletteInheritError::SnapshotFormatError(
                "快照内容过短".to_string(),
            ));
        }
        let checksum_line = lines
            .pop()
            .ok_or_else(|| PaletteInheritError::SnapshotFormatError("缺少校验和行".to_string()))?;
        let expected_hash = checksum_line
            .strip_prefix("CHECKSUM|")
            .ok_or_else(|| PaletteInheritError::SnapshotFormatError("校验和前缀非法".to_string()))?
            .trim();
        let body = lines.join("\n");
        let actual_hash = format!("{:016X}", fnv1a_64(body.as_bytes()));
        if actual_hash != expected_hash {
            return Err(PaletteInheritError::SnapshotChecksumMismatch {
                expected: expected_hash.to_string(),
                actual: actual_hash,
            });
        }

        let header_parts: Vec<&str> = lines[0].split('|').collect();
        if header_parts.len() != 4 || header_parts[0] != "HEADER" || header_parts[1] != "1" {
            return Err(PaletteInheritError::SnapshotFormatError(
                "快照头部格式非法".to_string(),
            ));
        }
        let default_color = RgbColor::from_hex(header_parts[2])?;
        let max_depth = header_parts[3].parse::<usize>().map_err(|_| {
            PaletteInheritError::SnapshotFormatError("最大深度字段非法".to_string())
        })?;
        let mut hierarchy = Self::new(default_color, max_depth)?;

        let mut pending_tracks = Vec::new();
        for line in &lines[1..] {
            let parts: Vec<&str> = line.split('|').collect();
            match parts.first().copied().unwrap_or("") {
                "PALETTE" => {
                    if parts.len() != 4 {
                        return Err(PaletteInheritError::SnapshotFormatError(
                            "PALETTE 记录字段数量非法".to_string(),
                        ));
                    }
                    let ver = parts[2].parse::<u32>().map_err(|_| {
                        PaletteInheritError::SnapshotFormatError("调色板版本非法".to_string())
                    })?;
                    hierarchy.register_palette(ColorPalette::new(parts[1], parts[3], ver)?)?;
                }
                "SLOT" => {
                    if parts.len() != 7 {
                        return Err(PaletteInheritError::SnapshotFormatError(
                            "SLOT 记录字段数量非法".to_string(),
                        ));
                    }
                    let color = RgbColor::from_hex(parts[3])?;
                    let locked = parts[6] == "1";
                    let slot = PaletteSlot::new(parts[2], parts[4], color, parts[5], locked)?;
                    let palette = hierarchy.palettes.get_mut(parts[1]).ok_or_else(|| {
                        PaletteInheritError::PaletteNotFound(parts[1].to_string())
                    })?;
                    palette.add_slot(slot)?;
                }
                "TRACK" => {
                    if parts.len() != 10 {
                        return Err(PaletteInheritError::SnapshotFormatError(
                            "TRACK 记录字段数量非法".to_string(),
                        ));
                    }
                    let kind = TrackKind::from_token(parts[3])?;
                    let parent_id = if parts[4] == "-" {
                        None
                    } else {
                        Some(parts[4])
                    };
                    let mut node = TrackNode::new(parts[1], parts[2], kind, parent_id)?;
                    node.binding = parse_binding_token(parts[5])?;
                    node.policy.mode = InheritMode::from_token(parts[6])?;
                    node.policy.propagate_to_children = parts[7] == "1";
                    node.policy.allow_child_override = parts[8] == "1";
                    node.locked = parts[9] == "1";
                    pending_tracks.push(node);
                }
                other => {
                    return Err(PaletteInheritError::SnapshotFormatError(format!(
                        "未知快照记录类型：'{other}'"
                    )));
                }
            }
        }

        let mut remaining = pending_tracks;
        while !remaining.is_empty() {
            let mut deferred = Vec::new();
            let mut progressed = false;
            for node in remaining {
                let ready = match node.parent_id.as_deref() {
                    None => true,
                    Some(pid) => hierarchy.tracks.contains_key(pid),
                };
                if ready {
                    hierarchy.add_track(node)?;
                    progressed = true;
                } else {
                    deferred.push(node);
                }
            }
            if !progressed {
                return Err(PaletteInheritError::SnapshotFormatError(
                    "轨道层级存在悬空父引用或循环依赖".to_string(),
                ));
            }
            remaining = deferred;
        }

        Ok(hierarchy)
    }
}

fn parse_binding_token(raw: &str) -> Result<ColorBinding, PaletteInheritError> {
    if raw == "inherit" {
        return Ok(ColorBinding::Inherit);
    }
    if let Some(hex) = raw.strip_prefix("explicit:") {
        return Ok(ColorBinding::Explicit(RgbColor::from_hex(hex)?));
    }
    if let Some(rest) = raw.strip_prefix("slot:") {
        let mut iter = rest.splitn(2, ':');
        let pid = iter.next().unwrap_or("");
        let sid = iter.next().unwrap_or("");
        if pid.is_empty() || sid.is_empty() {
            return Err(PaletteInheritError::SnapshotFormatError(format!(
                "色槽绑定格式非法：'{raw}'"
            )));
        }
        return Ok(ColorBinding::PaletteSlot {
            palette_id: pid.to_string(),
            slot_id: sid.to_string(),
        });
    }
    Err(PaletteInheritError::SnapshotFormatError(format!(
        "颜色绑定字段非法：'{raw}'"
    )))
}

pub fn diff_resolved_colors(
    before: &BTreeMap<String, ResolvedTrackColor>,
    after: &BTreeMap<String, ResolvedTrackColor>,
) -> Vec<ColorDiffEntry> {
    let mut keys = BTreeSet::new();
    for k in before.keys() {
        keys.insert(k.clone());
    }
    for k in after.keys() {
        keys.insert(k.clone());
    }
    let mut diffs = Vec::new();
    for k in keys {
        let b = before.get(&k).map(|r| r.color);
        let a = after.get(&k).map(|r| r.color);
        if b != a {
            diffs.push(ColorDiffEntry {
                track_id: k,
                before: b,
                after: a,
            });
        }
    }
    diffs
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3u64);
    }
    hash
}

#[cfg(test)]
mod tests;
