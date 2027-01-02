use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_FILTER_DEPTH: usize = 8;
const MAX_FILTER_NODES: usize = 64;
const MAX_FOLDER_DEPTH: usize = 6;
const MAX_TAG_DEPTH: usize = 5;
const MAX_HISTORY_DEPTH: usize = 64;
const MAX_NAME_CHARS: usize = 96;
const MAX_SLUG_CHARS: usize = 48;
const MIN_CONTRAST_RATIO: f64 = 3.0;
const DARK_SURFACE: (u8, u8, u8) = (24, 26, 32);
const LIGHT_SURFACE: (u8, u8, u8) = (244, 245, 248);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VisibilitySpecError {
    EmptyField(&'static str),
    FieldTooLong(&'static str, usize, usize),
    InvalidHexColor(String),
    InvalidTagSlug(String),
    DuplicateId(&'static str, u64),
    DuplicateTagSlug(String),
    NotFound(&'static str, u64),
    HierarchyCycle(&'static str, u64, u64),
    HierarchyTooDeep(&'static str, usize),
    FilterDepthExceeded(usize, usize),
    FilterNodeLimitExceeded(usize, usize),
    EmptyFilterGroup(&'static str),
    InvalidPattern(String),
    LockedPresetModification(u32),
    MasterTrackCannotBeHidden(u64),
    InvalidMixerStripLimit,
    SnapshotNotAvailable(&'static str),
    MixerChannelAlreadyLinked(u64, u64),
    SelfReferentialLink(u64, &'static str),
    TagStillReferenced(u32, usize),
}

impl fmt::Display for VisibilitySpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField(field) => write!(f, "字段“{field}”不能为空白"),
            Self::FieldTooLong(field, max_len, cur) => {
                write!(f, "字段“{field}”超长：{cur}/{max_len}")
            }
            Self::InvalidHexColor(raw) => write!(f, "无效十六进制颜色：“{raw}”"),
            Self::InvalidTagSlug(slug) => write!(f, "无效标签标识：“{slug}”"),
            Self::DuplicateId(entity, id) => write!(f, "{entity}编号 {id} 已存在"),
            Self::DuplicateTagSlug(slug) => write!(f, "标签标识“{slug}”已被占用"),
            Self::NotFound(entity, id) => write!(f, "未找到编号为 {id} 的{entity}"),
            Self::HierarchyCycle(entity, id, pid) => write!(f, "{entity}层级循环：{id} -> {pid}"),
            Self::HierarchyTooDeep(entity, max_d) => write!(f, "{entity}层级超过上限 {max_d}"),
            Self::FilterDepthExceeded(max_d, cur) => write!(f, "过滤深度 {cur} 超过上限 {max_d}"),
            Self::FilterNodeLimitExceeded(max_n, cur) => {
                write!(f, "过滤节点数 {cur} 超过上限 {max_n}")
            }
            Self::EmptyFilterGroup(op) => write!(f, "逻辑组“{op}”不能为空"),
            Self::InvalidPattern(msg) => write!(f, "过滤模式无效：{msg}"),
            Self::LockedPresetModification(id) => write!(f, "预设视图 {id} 已锁定，请先复制"),
            Self::MasterTrackCannotBeHidden(id) => write!(f, "主输出轨 {id} 禁止强制隐藏"),
            Self::InvalidMixerStripLimit => write!(f, "混音台通道条上限必须大于 0"),
            Self::SnapshotNotAvailable(act) => write!(f, "没有可用于“{act}”的历史快照"),
            Self::MixerChannelAlreadyLinked(ch, tid) => {
                write!(f, "混音通道 {ch} 已被占用，无法绑定轨道 {tid}")
            }
            Self::SelfReferentialLink(tid, rel) => {
                write!(f, "轨道 {tid} 的“{rel}”关系不能指向自身")
            }
            Self::TagStillReferenced(tid, cnt) => write!(f, "标签 {tid} 仍被 {cnt} 处引用"),
        }
    }
}

impl Error for VisibilitySpecError {}

pub type SpecResult<T> = Result<T, VisibilitySpecError>;

fn check_text(value: &str, field: &'static str, max_chars: usize) -> SpecResult<()> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(VisibilitySpecError::EmptyField(field));
    }
    let len = trimmed.chars().count();
    if len > max_chars {
        return Err(VisibilitySpecError::FieldTooLong(field, max_chars, len));
    }
    Ok(())
}

pub fn normalize_tag_slug(raw: &str) -> SpecResult<String> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return Err(VisibilitySpecError::EmptyField("标签标识"));
    }
    let count = trimmed.chars().count();
    if count > MAX_SLUG_CHARS {
        return Err(VisibilitySpecError::FieldTooLong(
            "标签标识",
            MAX_SLUG_CHARS,
            count,
        ));
    }
    let mut out = String::with_capacity(trimmed.len());
    for ch in trimmed.chars() {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-' || ch == '_' {
            out.push(ch);
        } else if ch == ' ' {
            out.push('-');
        } else {
            return Err(VisibilitySpecError::InvalidTagSlug(raw.to_string()));
        }
    }
    while out.contains("--") {
        out = out.replace("--", "-");
    }
    let cleaned = out.trim_matches('-').to_string();
    if cleaned.is_empty() {
        return Err(VisibilitySpecError::InvalidTagSlug(raw.to_string()));
    }
    Ok(cleaned)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ColorSwatchId(pub u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TagId(pub u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SmartViewId(pub u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SnapshotId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MixerChannelId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FolderGroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl RgbColor {
    pub fn new(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }

    pub fn from_hex(input: &str) -> SpecResult<Self> {
        let trimmed = input.trim();
        let hex = match trimmed.strip_prefix('#') {
            Some(rest) => rest,
            None => trimmed,
        };
        if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(VisibilitySpecError::InvalidHexColor(input.to_string()));
        }
        let byte = |s: &str| {
            u8::from_str_radix(s, 16)
                .map_err(|_| VisibilitySpecError::InvalidHexColor(input.to_string()))
        };
        Ok(Self {
            red: byte(&hex[0..2])?,
            green: byte(&hex[2..4])?,
            blue: byte(&hex[4..6])?,
        })
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.red, self.green, self.blue)
    }

    pub fn relative_luminance(self) -> f64 {
        fn lin(c: u8) -> f64 {
            let n = f64::from(c) / 255.0;
            if n <= 0.03928 {
                n / 12.92
            } else {
                ((n + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * lin(self.red) + 0.7152 * lin(self.green) + 0.0722 * lin(self.blue)
    }

    pub fn contrast_ratio(self, other: Self) -> f64 {
        let (a, b) = (self.relative_luminance(), other.relative_luminance());
        let (hi, lo) = if a >= b { (a, b) } else { (b, a) };
        (hi + 0.05) / (lo + 0.05)
    }

    pub fn contrast_on_dark(self) -> f64 {
        self.contrast_ratio(Self::new(DARK_SURFACE.0, DARK_SURFACE.1, DARK_SURFACE.2))
    }

    pub fn contrast_on_light(self) -> f64 {
        self.contrast_ratio(Self::new(LIGHT_SURFACE.0, LIGHT_SURFACE.1, LIGHT_SURFACE.2))
    }

    pub fn perceptual_distance(self, other: Self) -> f64 {
        let rm = (f64::from(self.red) + f64::from(other.red)) * 0.5;
        let (dr, dg, db) = (
            f64::from(self.red) - f64::from(other.red),
            f64::from(self.green) - f64::from(other.green),
            f64::from(self.blue) - f64::from(other.blue),
        );
        ((2.0 + rm / 256.0) * dr * dr + 4.0 * dg * dg + (2.0 + (255.0 - rm) / 256.0) * db * db)
            .sqrt()
    }

    pub fn to_hsl(self) -> (f64, f64, f64) {
        let (r, g, b) = (
            f64::from(self.red) / 255.0,
            f64::from(self.green) / 255.0,
            f64::from(self.blue) / 255.0,
        );
        let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
        let delta = hi - lo;
        let light = (hi + lo) * 0.5;
        if delta <= f64::EPSILON {
            return (0.0, 0.0, light);
        }
        let sat = if light < 0.5 {
            delta / (hi + lo)
        } else {
            delta / (2.0 - hi - lo)
        };
        let hue = if (hi - r).abs() <= f64::EPSILON {
            60.0 * (((g - b) / delta).rem_euclid(6.0))
        } else if (hi - g).abs() <= f64::EPSILON {
            60.0 * ((b - r) / delta + 2.0)
        } else {
            60.0 * ((r - g) / delta + 4.0)
        };
        (hue, sat, light)
    }

    pub fn classify_category(self) -> ColorCategory {
        let (hue, sat, light) = self.to_hsl();
        if sat < 0.14 {
            ColorCategory::Neutral
        } else if sat >= 0.78 && (0.38..=0.65).contains(&light) {
            ColorCategory::Vivid
        } else if light >= 0.76 {
            ColorCategory::Pastel
        } else if self.contrast_on_dark() >= 8.5 {
            ColorCategory::HighContrast
        } else if !(75.0..300.0).contains(&hue) {
            ColorCategory::Warm
        } else {
            ColorCategory::Cool
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ColorCategory {
    Warm,
    Cool,
    Neutral,
    Vivid,
    Pastel,
    HighContrast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackKind {
    Audio,
    Midi,
    Instrument,
    Bus,
    Aux,
    Vca,
    Folder,
    Master,
}

impl TrackKind {
    pub fn is_routing_bus(self) -> bool {
        matches!(self, Self::Bus | Self::Aux | Self::Vca | Self::Master)
    }

    pub fn sort_priority(self) -> u8 {
        match self {
            Self::Folder => 0,
            Self::Audio => 1,
            Self::Instrument => 2,
            Self::Midi => 3,
            Self::Aux => 4,
            Self::Bus => 5,
            Self::Vca => 6,
            Self::Master => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackRole {
    Lead,
    Backing,
    Rhythm,
    Bass,
    Pad,
    Fx,
    Dialogue,
    Ambience,
    Guide,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackLifecycleState {
    Active,
    Muted,
    Soloed,
    Armed,
    Frozen,
    Archived,
    Disabled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorSwatch {
    pub id: ColorSwatchId,
    pub name: String,
    pub rgb: RgbColor,
    pub category: ColorCategory,
    pub recommended_role: Option<TrackRole>,
    pub contrast_dark_ok: bool,
    pub contrast_light_ok: bool,
}

impl ColorSwatch {
    pub fn new(
        id: ColorSwatchId,
        name: &str,
        rgb: RgbColor,
        category: ColorCategory,
        role: Option<TrackRole>,
    ) -> SpecResult<Self> {
        check_text(name, "色板名称", MAX_NAME_CHARS)?;
        Ok(Self {
            id,
            name: name.trim().to_string(),
            rgb,
            category,
            recommended_role: role,
            contrast_dark_ok: rgb.contrast_on_dark() >= MIN_CONTRAST_RATIO,
            contrast_light_ok: rgb.contrast_on_light() >= MIN_CONTRAST_RATIO,
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct ColorPaletteRegistry {
    swatches: BTreeMap<ColorSwatchId, ColorSwatch>,
}

impl ColorPaletteRegistry {
    pub fn new() -> Self {
        Self {
            swatches: BTreeMap::new(),
        }
    }

    pub fn with_studio_presets() -> SpecResult<Self> {
        let mut reg = Self::new();
        let rows: &[(u32, &str, (u8, u8, u8), ColorCategory, Option<TrackRole>)] = &[
            (
                1,
                "绯红鼓组",
                (220, 72, 72),
                ColorCategory::Warm,
                Some(TrackRole::Rhythm),
            ),
            (
                2,
                "琥珀贝斯",
                (232, 148, 56),
                ColorCategory::Warm,
                Some(TrackRole::Bass),
            ),
            (
                3,
                "暖金主奏",
                (236, 198, 72),
                ColorCategory::Vivid,
                Some(TrackRole::Lead),
            ),
            (
                4,
                "青柠律动",
                (132, 204, 78),
                ColorCategory::Cool,
                Some(TrackRole::Rhythm),
            ),
            (
                5,
                "翡翠原声",
                (56, 184, 128),
                ColorCategory::Cool,
                Some(TrackRole::Backing),
            ),
            (
                6,
                "青蓝铺底",
                (62, 182, 208),
                ColorCategory::Cool,
                Some(TrackRole::Pad),
            ),
            (
                7,
                "钴蓝人声",
                (72, 132, 232),
                ColorCategory::Cool,
                Some(TrackRole::Lead),
            ),
            (
                8,
                "靛紫和声",
                (128, 102, 224),
                ColorCategory::Cool,
                Some(TrackRole::Backing),
            ),
            (
                9,
                "洋红效果",
                (212, 86, 182),
                ColorCategory::Vivid,
                Some(TrackRole::Fx),
            ),
            (
                10,
                "樱粉对白",
                (238, 174, 196),
                ColorCategory::Pastel,
                Some(TrackRole::Dialogue),
            ),
            (
                11,
                "冰蓝环境",
                (176, 214, 236),
                ColorCategory::Pastel,
                Some(TrackRole::Ambience),
            ),
            (
                12,
                "钛灰总线",
                (136, 144, 158),
                ColorCategory::Neutral,
                None,
            ),
            (
                13,
                "银白主输出",
                (222, 228, 236),
                ColorCategory::HighContrast,
                None,
            ),
            (
                14,
                "高亮引导",
                (248, 224, 96),
                ColorCategory::HighContrast,
                Some(TrackRole::Guide),
            ),
            (
                15,
                "深海辅助",
                (52, 118, 168),
                ColorCategory::Cool,
                Some(TrackRole::Fx),
            ),
            (
                16,
                "陶土归档",
                (152, 116, 102),
                ColorCategory::Neutral,
                None,
            ),
        ];
        for (id, name, (r, g, b), cat, role) in rows {
            reg.register(ColorSwatch::new(
                ColorSwatchId(*id),
                name,
                RgbColor::new(*r, *g, *b),
                *cat,
                *role,
            )?)?;
        }
        Ok(reg)
    }

    pub fn register(&mut self, swatch: ColorSwatch) -> SpecResult<()> {
        if self.swatches.contains_key(&swatch.id) {
            return Err(VisibilitySpecError::DuplicateId(
                "色板",
                u64::from(swatch.id.0),
            ));
        }
        self.swatches.insert(swatch.id, swatch);
        Ok(())
    }

    pub fn remove(&mut self, id: ColorSwatchId) -> SpecResult<ColorSwatch> {
        self.swatches
            .remove(&id)
            .ok_or(VisibilitySpecError::NotFound("色板", u64::from(id.0)))
    }

    pub fn get(&self, id: ColorSwatchId) -> Option<&ColorSwatch> {
        self.swatches.get(&id)
    }

    pub fn len(&self) -> usize {
        self.swatches.len()
    }

    pub fn is_empty(&self) -> bool {
        self.swatches.is_empty()
    }

    pub fn by_category(&self, category: ColorCategory) -> Vec<&ColorSwatch> {
        self.swatches
            .values()
            .filter(|s| s.category == category)
            .collect()
    }

    pub fn nearest_swatch(&self, target: RgbColor) -> Option<&ColorSwatch> {
        self.swatches.values().min_by(|a, b| {
            a.rgb
                .perceptual_distance(target)
                .total_cmp(&b.rgb.perceptual_distance(target))
                .then_with(|| a.id.cmp(&b.id))
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackTag {
    pub id: TagId,
    pub slug: String,
    pub label: String,
    pub color_hint: Option<ColorSwatchId>,
    pub parent_tag_id: Option<TagId>,
}

impl TrackTag {
    pub fn new(
        id: TagId,
        raw_slug: &str,
        label: &str,
        color_hint: Option<ColorSwatchId>,
        parent_tag_id: Option<TagId>,
    ) -> SpecResult<Self> {
        let slug = normalize_tag_slug(raw_slug)?;
        check_text(label, "标签名称", MAX_NAME_CHARS)?;
        Ok(Self {
            id,
            slug,
            label: label.trim().to_string(),
            color_hint,
            parent_tag_id,
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct TagRegistry {
    tags: BTreeMap<TagId, TrackTag>,
    slug_index: BTreeMap<String, TagId>,
}

impl TagRegistry {
    pub fn new() -> Self {
        Self {
            tags: BTreeMap::new(),
            slug_index: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, tag: TrackTag) -> SpecResult<()> {
        if self.tags.contains_key(&tag.id) {
            return Err(VisibilitySpecError::DuplicateId(
                "标签",
                u64::from(tag.id.0),
            ));
        }
        if self.slug_index.contains_key(&tag.slug) {
            return Err(VisibilitySpecError::DuplicateTagSlug(tag.slug));
        }
        if let Some(pid) = tag.parent_tag_id {
            if pid == tag.id {
                return Err(VisibilitySpecError::HierarchyCycle(
                    "标签",
                    u64::from(tag.id.0),
                    u64::from(pid.0),
                ));
            }
            if !self.tags.contains_key(&pid) {
                return Err(VisibilitySpecError::NotFound("标签", u64::from(pid.0)));
            }
            if self.tag_depth(pid)? + 1 > MAX_TAG_DEPTH {
                return Err(VisibilitySpecError::HierarchyTooDeep("标签", MAX_TAG_DEPTH));
            }
        }
        self.slug_index.insert(tag.slug.clone(), tag.id);
        self.tags.insert(tag.id, tag);
        Ok(())
    }

    pub fn reparent(&mut self, tag_id: TagId, new_parent: Option<TagId>) -> SpecResult<()> {
        if !self.tags.contains_key(&tag_id) {
            return Err(VisibilitySpecError::NotFound("标签", u64::from(tag_id.0)));
        }
        if let Some(pid) = new_parent {
            if !self.tags.contains_key(&pid) {
                return Err(VisibilitySpecError::NotFound("标签", u64::from(pid.0)));
            }
            let mut cursor = Some(pid);
            let mut steps = 0usize;
            while let Some(curr) = cursor {
                if curr == tag_id {
                    return Err(VisibilitySpecError::HierarchyCycle(
                        "标签",
                        u64::from(tag_id.0),
                        u64::from(pid.0),
                    ));
                }
                steps += 1;
                if steps > MAX_TAG_DEPTH {
                    return Err(VisibilitySpecError::HierarchyTooDeep("标签", MAX_TAG_DEPTH));
                }
                cursor = self.tags.get(&curr).and_then(|t| t.parent_tag_id);
            }
            if self.tag_depth(pid)? + 1 + self.max_desc_offset(tag_id) > MAX_TAG_DEPTH {
                return Err(VisibilitySpecError::HierarchyTooDeep("标签", MAX_TAG_DEPTH));
            }
        }
        if let Some(entry) = self.tags.get_mut(&tag_id) {
            entry.parent_tag_id = new_parent;
        }
        Ok(())
    }

    pub fn remove_if_unused(&mut self, tag_id: TagId, active_refs: usize) -> SpecResult<TrackTag> {
        if !self.tags.contains_key(&tag_id) {
            return Err(VisibilitySpecError::NotFound("标签", u64::from(tag_id.0)));
        }
        let child_refs = self
            .tags
            .values()
            .filter(|t| t.parent_tag_id == Some(tag_id))
            .count();
        let total = active_refs + child_refs;
        if total > 0 {
            return Err(VisibilitySpecError::TagStillReferenced(tag_id.0, total));
        }
        let removed = self
            .tags
            .remove(&tag_id)
            .ok_or(VisibilitySpecError::NotFound("标签", u64::from(tag_id.0)))?;
        self.slug_index.remove(&removed.slug);
        Ok(removed)
    }

    pub fn get(&self, id: TagId) -> Option<&TrackTag> {
        self.tags.get(&id)
    }

    pub fn find_by_slug(&self, raw: &str) -> Option<&TrackTag> {
        let id = self.slug_index.get(&normalize_tag_slug(raw).ok()?)?;
        self.tags.get(id)
    }

    pub fn tag_depth(&self, id: TagId) -> SpecResult<usize> {
        let mut depth = 1usize;
        let mut visited = BTreeSet::new();
        visited.insert(id);
        let mut cursor = self
            .tags
            .get(&id)
            .ok_or(VisibilitySpecError::NotFound("标签", u64::from(id.0)))?
            .parent_tag_id;
        while let Some(pid) = cursor {
            if !visited.insert(pid) {
                return Err(VisibilitySpecError::HierarchyCycle(
                    "标签",
                    u64::from(id.0),
                    u64::from(pid.0),
                ));
            }
            depth += 1;
            if depth > MAX_TAG_DEPTH {
                return Err(VisibilitySpecError::HierarchyTooDeep("标签", MAX_TAG_DEPTH));
            }
            cursor = self.tags.get(&pid).and_then(|t| t.parent_tag_id);
        }
        Ok(depth)
    }

    pub fn expand_subtree(&self, root: TagId) -> BTreeSet<TagId> {
        let mut out = BTreeSet::new();
        if !self.tags.contains_key(&root) {
            return out;
        }
        let mut stack = vec![root];
        while let Some(curr) = stack.pop() {
            if out.insert(curr) {
                for t in self.tags.values() {
                    if t.parent_tag_id == Some(curr) && !out.contains(&t.id) {
                        stack.push(t.id);
                    }
                }
            }
        }
        out
    }

    pub fn ancestors(&self, id: TagId) -> Vec<TagId> {
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        visited.insert(id);
        let mut cursor = self.tags.get(&id).and_then(|t| t.parent_tag_id);
        while let Some(pid) = cursor {
            if !visited.insert(pid) {
                break;
            }
            chain.push(pid);
            cursor = self.tags.get(&pid).and_then(|t| t.parent_tag_id);
        }
        chain
    }

    pub fn prune_unused(&mut self, used: &BTreeSet<TagId>) -> Vec<TagId> {
        let mut keep = used.clone();
        for tid in used {
            keep.extend(self.ancestors(*tid));
        }
        let removed: Vec<TagId> = self
            .tags
            .keys()
            .copied()
            .filter(|id| !keep.contains(id))
            .collect();
        for id in &removed {
            if let Some(t) = self.tags.remove(id) {
                self.slug_index.remove(&t.slug);
            }
        }
        removed
    }

    pub fn all(&self) -> Vec<&TrackTag> {
        self.tags.values().collect()
    }

    pub fn len(&self) -> usize {
        self.tags.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tags.is_empty()
    }

    fn max_desc_offset(&self, root: TagId) -> usize {
        let mut best = 0usize;
        let mut stack = vec![(root, 0usize)];
        let mut visited = BTreeSet::new();
        visited.insert(root);
        while let Some((curr, off)) = stack.pop() {
            best = best.max(off);
            for t in self.tags.values() {
                if t.parent_tag_id == Some(curr) && visited.insert(t.id) {
                    stack.push((t.id, off + 1));
                }
            }
        }
        best
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackMeta {
    pub id: TrackId,
    pub name: String,
    pub kind: TrackKind,
    pub role: TrackRole,
    pub color_swatch_id: Option<ColorSwatchId>,
    pub custom_color: Option<RgbColor>,
    pub tag_ids: BTreeSet<TagId>,
    pub folder_id: Option<FolderGroupId>,
    pub parent_track_id: Option<TrackId>,
    pub order_index: usize,
    pub lifecycle: TrackLifecycleState,
    pub pinned: bool,
    pub is_selected: bool,
    pub has_automation: bool,
    pub has_clips: bool,
    pub has_sends: bool,
    pub channel_width: u16,
    pub peak_db_hundredths: i32,
    pub mixer_channel_id: Option<MixerChannelId>,
    pub note_count: u32,
}

impl TrackMeta {
    pub fn new(id: TrackId, name: &str, kind: TrackKind, order_index: usize) -> SpecResult<Self> {
        check_text(name, "轨道名称", MAX_NAME_CHARS)?;
        Ok(Self {
            id,
            name: name.trim().to_string(),
            kind,
            role: TrackRole::Custom,
            color_swatch_id: None,
            custom_color: None,
            tag_ids: BTreeSet::new(),
            folder_id: None,
            parent_track_id: None,
            order_index,
            lifecycle: TrackLifecycleState::Active,
            pinned: false,
            is_selected: false,
            has_automation: false,
            has_clips: false,
            has_sends: false,
            channel_width: 2,
            peak_db_hundredths: -1200,
            mixer_channel_id: None,
            note_count: 0,
        })
    }

    pub fn effective_color(&self, palette: &ColorPaletteRegistry) -> Option<RgbColor> {
        self.custom_color.or_else(|| {
            self.color_swatch_id
                .and_then(|id| palette.get(id))
                .map(|s| s.rgb)
        })
    }

    pub fn effective_color_category(
        &self,
        palette: &ColorPaletteRegistry,
    ) -> Option<ColorCategory> {
        if let Some(id) = self.color_swatch_id
            && let Some(s) = palette.get(id)
        {
            return Some(s.category);
        }
        self.custom_color.map(RgbColor::classify_category)
    }
}

#[derive(Debug, Clone, Default)]
pub struct TrackCatalog {
    tracks: BTreeMap<TrackId, TrackMeta>,
}

impl TrackCatalog {
    pub fn new() -> Self {
        Self {
            tracks: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, track: TrackMeta) -> SpecResult<()> {
        if self.tracks.contains_key(&track.id) {
            return Err(VisibilitySpecError::DuplicateId("轨道", track.id.0));
        }
        if let Some(pid) = track.parent_track_id {
            if pid == track.id {
                return Err(VisibilitySpecError::HierarchyCycle(
                    "轨道文件夹",
                    track.id.0,
                    pid.0,
                ));
            }
            if !self.tracks.contains_key(&pid) {
                return Err(VisibilitySpecError::NotFound("轨道", pid.0));
            }
            if self.nesting_depth(pid)? + 1 > MAX_FOLDER_DEPTH {
                return Err(VisibilitySpecError::HierarchyTooDeep(
                    "轨道文件夹",
                    MAX_FOLDER_DEPTH,
                ));
            }
        }
        self.tracks.insert(track.id, track);
        Ok(())
    }

    pub fn get(&self, id: TrackId) -> Option<&TrackMeta> {
        self.tracks.get(&id)
    }

    pub fn get_mut(&mut self, id: TrackId) -> Option<&mut TrackMeta> {
        self.tracks.get_mut(&id)
    }

    pub fn len(&self) -> usize {
        self.tracks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    pub fn ordered_tracks(&self) -> Vec<&TrackMeta> {
        let mut items: Vec<&TrackMeta> = self.tracks.values().collect();
        items.sort_by_key(|t| (t.order_index, t.id));
        items
    }

    pub fn all_used_tags(&self) -> BTreeSet<TagId> {
        self.tracks
            .values()
            .flat_map(|t| t.tag_ids.iter().copied())
            .collect()
    }

    pub fn batch_assign_swatch(
        &mut self,
        ids: &[TrackId],
        swatch: ColorSwatchId,
        palette: &ColorPaletteRegistry,
    ) -> SpecResult<usize> {
        if palette.get(swatch).is_none() {
            return Err(VisibilitySpecError::NotFound("色板", u64::from(swatch.0)));
        }
        for id in ids {
            let t = self
                .tracks
                .get_mut(id)
                .ok_or(VisibilitySpecError::NotFound("轨道", id.0))?;
            t.color_swatch_id = Some(swatch);
            t.custom_color = None;
        }
        Ok(ids.len())
    }

    pub fn batch_add_tag(
        &mut self,
        ids: &[TrackId],
        tag: TagId,
        reg: &TagRegistry,
    ) -> SpecResult<usize> {
        if reg.get(tag).is_none() {
            return Err(VisibilitySpecError::NotFound("标签", u64::from(tag.0)));
        }
        let mut count = 0usize;
        for id in ids {
            let t = self
                .tracks
                .get_mut(id)
                .ok_or(VisibilitySpecError::NotFound("轨道", id.0))?;
            if t.tag_ids.insert(tag) {
                count += 1;
            }
        }
        Ok(count)
    }

    pub fn ancestor_track_ids(&self, id: TrackId) -> Vec<TrackId> {
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        visited.insert(id);
        let mut cursor = self.tracks.get(&id).and_then(|t| t.parent_track_id);
        while let Some(pid) = cursor {
            if !visited.insert(pid) {
                break;
            }
            chain.push(pid);
            cursor = self.tracks.get(&pid).and_then(|t| t.parent_track_id);
        }
        chain
    }

    pub fn nesting_depth(&self, id: TrackId) -> SpecResult<usize> {
        let mut depth = 1usize;
        let mut visited = BTreeSet::new();
        visited.insert(id);
        let mut cursor = self
            .tracks
            .get(&id)
            .ok_or(VisibilitySpecError::NotFound("轨道", id.0))?
            .parent_track_id;
        while let Some(pid) = cursor {
            if !visited.insert(pid) {
                return Err(VisibilitySpecError::HierarchyCycle(
                    "轨道文件夹",
                    id.0,
                    pid.0,
                ));
            }
            depth += 1;
            if depth > MAX_FOLDER_DEPTH {
                return Err(VisibilitySpecError::HierarchyTooDeep(
                    "轨道文件夹",
                    MAX_FOLDER_DEPTH,
                ));
            }
            cursor = self.tracks.get(&pid).and_then(|t| t.parent_track_id);
        }
        Ok(depth)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumericCmp {
    Eq,
    Ne,
    Gt,
    Ge,
    Lt,
    Le,
}

impl NumericCmp {
    pub fn eval_i32(self, a: i32, b: i32) -> bool {
        match self {
            Self::Eq => a == b,
            Self::Ne => a != b,
            Self::Gt => a > b,
            Self::Ge => a >= b,
            Self::Lt => a < b,
            Self::Le => a <= b,
        }
    }

    pub fn eval_u32(self, a: u32, b: u32) -> bool {
        match self {
            Self::Eq => a == b,
            Self::Ne => a != b,
            Self::Gt => a > b,
            Self::Ge => a >= b,
            Self::Lt => a < b,
            Self::Le => a <= b,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextMatchMode {
    Contains,
    Exact,
    StartsWith,
    EndsWith,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterPredicate {
    HasColorSwatch(ColorSwatchId),
    ColorCategoryIs(ColorCategory),
    HasTag(TagId),
    HasTagSubtree(TagId),
    KindIs(TrackKind),
    RoleIs(TrackRole),
    NameMatches {
        pattern: String,
        mode: TextMatchMode,
        case_sensitive: bool,
    },
    FolderIs(FolderGroupId),
    IsPinned(bool),
    IsSelected(bool),
    LifecycleIs(TrackLifecycleState),
    HasAutomation(bool),
    HasClips(bool),
    HasSends(bool),
    PeakDbCmp {
        op: NumericCmp,
        threshold_hundredths: i32,
    },
    NoteCountCmp {
        op: NumericCmp,
        threshold: u32,
    },
    ChannelWidthAtLeast(u16),
    AlwaysTrue,
    AlwaysFalse,
}

impl FilterPredicate {
    pub fn matches(
        &self,
        t: &TrackMeta,
        palette: &ColorPaletteRegistry,
        tags: &TagRegistry,
    ) -> bool {
        match self {
            Self::HasColorSwatch(id) => t.color_swatch_id == Some(*id),
            Self::ColorCategoryIs(cat) => t.effective_color_category(palette) == Some(*cat),
            Self::HasTag(id) => t.tag_ids.contains(id),
            Self::HasTagSubtree(root) => {
                let sub = tags.expand_subtree(*root);
                t.tag_ids.iter().any(|tid| sub.contains(tid))
            }
            Self::KindIs(k) => t.kind == *k,
            Self::RoleIs(r) => t.role == *r,
            Self::NameMatches {
                pattern,
                mode,
                case_sensitive,
            } => {
                let (hay, needle) = if *case_sensitive {
                    (t.name.clone(), pattern.clone())
                } else {
                    (t.name.to_ascii_lowercase(), pattern.to_ascii_lowercase())
                };
                match mode {
                    TextMatchMode::Contains => hay.contains(&needle),
                    TextMatchMode::Exact => hay == needle,
                    TextMatchMode::StartsWith => hay.starts_with(&needle),
                    TextMatchMode::EndsWith => hay.ends_with(&needle),
                }
            }
            Self::FolderIs(fid) => t.folder_id == Some(*fid),
            Self::IsPinned(v) => t.pinned == *v,
            Self::IsSelected(v) => t.is_selected == *v,
            Self::LifecycleIs(st) => t.lifecycle == *st,
            Self::HasAutomation(v) => t.has_automation == *v,
            Self::HasClips(v) => t.has_clips == *v,
            Self::HasSends(v) => t.has_sends == *v,
            Self::PeakDbCmp {
                op,
                threshold_hundredths,
            } => op.eval_i32(t.peak_db_hundredths, *threshold_hundredths),
            Self::NoteCountCmp { op, threshold } => op.eval_u32(t.note_count, *threshold),
            Self::ChannelWidthAtLeast(w) => t.channel_width >= *w,
            Self::AlwaysTrue => true,
            Self::AlwaysFalse => false,
        }
    }

    pub fn validate(&self) -> SpecResult<()> {
        if let Self::NameMatches { pattern, .. } = self
            && pattern.trim().is_empty()
        {
            return Err(VisibilitySpecError::InvalidPattern(
                "名称匹配关键词不能为空白".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterExpr {
    Predicate(FilterPredicate),
    All(Vec<FilterExpr>),
    Any(Vec<FilterExpr>),
    Not(Box<FilterExpr>),
}

impl FilterExpr {
    pub fn matches(
        &self,
        t: &TrackMeta,
        palette: &ColorPaletteRegistry,
        tags: &TagRegistry,
    ) -> bool {
        match self {
            Self::Predicate(p) => p.matches(t, palette, tags),
            Self::All(items) => items.iter().all(|e| e.matches(t, palette, tags)),
            Self::Any(items) => items.iter().any(|e| e.matches(t, palette, tags)),
            Self::Not(inner) => !inner.matches(t, palette, tags),
        }
    }

    pub fn depth(&self) -> usize {
        match self {
            Self::Predicate(_) => 1,
            Self::Not(inner) => 1 + inner.depth(),
            Self::All(items) | Self::Any(items) => {
                1 + match items.iter().map(Self::depth).max() {
                    Some(v) => v,
                    None => 0,
                }
            }
        }
    }

    pub fn node_count(&self) -> usize {
        match self {
            Self::Predicate(_) => 1,
            Self::Not(inner) => 1 + inner.node_count(),
            Self::All(items) | Self::Any(items) => {
                1 + items.iter().map(Self::node_count).sum::<usize>()
            }
        }
    }

    pub fn validate(&self) -> SpecResult<()> {
        let d = self.depth();
        if d > MAX_FILTER_DEPTH {
            return Err(VisibilitySpecError::FilterDepthExceeded(
                MAX_FILTER_DEPTH,
                d,
            ));
        }
        let n = self.node_count();
        if n > MAX_FILTER_NODES {
            return Err(VisibilitySpecError::FilterNodeLimitExceeded(
                MAX_FILTER_NODES,
                n,
            ));
        }
        self.validate_inner()
    }

    fn validate_inner(&self) -> SpecResult<()> {
        match self {
            Self::Predicate(p) => p.validate(),
            Self::Not(inner) => inner.validate_inner(),
            Self::All(items) | Self::Any(items) => {
                if items.is_empty() {
                    let op = if matches!(self, Self::All(_)) {
                        "AND"
                    } else {
                        "OR"
                    };
                    return Err(VisibilitySpecError::EmptyFilterGroup(op));
                }
                for item in items {
                    item.validate_inner()?;
                }
                Ok(())
            }
        }
    }

    pub fn referenced_tags(&self) -> BTreeSet<TagId> {
        let (mut tags, mut sw) = (BTreeSet::new(), BTreeSet::new());
        self.collect_refs(&mut tags, &mut sw);
        tags
    }

    pub fn referenced_swatches(&self) -> BTreeSet<ColorSwatchId> {
        let (mut tags, mut sw) = (BTreeSet::new(), BTreeSet::new());
        self.collect_refs(&mut tags, &mut sw);
        sw
    }

    fn collect_refs(&self, tags: &mut BTreeSet<TagId>, sw: &mut BTreeSet<ColorSwatchId>) {
        match self {
            Self::Predicate(FilterPredicate::HasTag(id) | FilterPredicate::HasTagSubtree(id)) => {
                tags.insert(*id);
            }
            Self::Predicate(FilterPredicate::HasColorSwatch(id)) => {
                sw.insert(*id);
            }
            Self::Predicate(_) => {}
            Self::Not(inner) => inner.collect_refs(tags, sw),
            Self::All(items) | Self::Any(items) => {
                for item in items {
                    item.collect_refs(tags, sw);
                }
            }
        }
    }

    pub fn simplify(&self) -> Self {
        match self {
            Self::Predicate(p) => Self::Predicate(p.clone()),
            Self::Not(inner) => match inner.simplify() {
                Self::Not(x) => *x,
                Self::Predicate(FilterPredicate::AlwaysTrue) => {
                    Self::Predicate(FilterPredicate::AlwaysFalse)
                }
                Self::Predicate(FilterPredicate::AlwaysFalse) => {
                    Self::Predicate(FilterPredicate::AlwaysTrue)
                }
                other => Self::Not(Box::new(other)),
            },
            Self::All(items) => {
                let mut flat = Vec::new();
                for item in items {
                    match item.simplify() {
                        Self::All(sub) => flat.extend(sub),
                        Self::Predicate(FilterPredicate::AlwaysTrue) => {}
                        Self::Predicate(FilterPredicate::AlwaysFalse) => {
                            return Self::Predicate(FilterPredicate::AlwaysFalse);
                        }
                        other => flat.push(other),
                    }
                }
                match flat.len() {
                    0 => Self::Predicate(FilterPredicate::AlwaysTrue),
                    1 => match flat.pop() {
                        Some(x) => x,
                        None => Self::Predicate(FilterPredicate::AlwaysTrue),
                    },
                    _ => Self::All(flat),
                }
            }
            Self::Any(items) => {
                let mut flat = Vec::new();
                for item in items {
                    match item.simplify() {
                        Self::Any(sub) => flat.extend(sub),
                        Self::Predicate(FilterPredicate::AlwaysFalse) => {}
                        Self::Predicate(FilterPredicate::AlwaysTrue) => {
                            return Self::Predicate(FilterPredicate::AlwaysTrue);
                        }
                        other => flat.push(other),
                    }
                }
                match flat.len() {
                    0 => Self::Predicate(FilterPredicate::AlwaysFalse),
                    1 => match flat.pop() {
                        Some(x) => x,
                        None => Self::Predicate(FilterPredicate::AlwaysFalse),
                    },
                    _ => Self::Any(flat),
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    OrderIndex,
    Name,
    Kind,
    ColorSwatch,
    PeakDb,
    TagCount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDirection {
    Asc,
    Desc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderDisplayMode {
    Flat,
    KeepAncestorFolders,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmartViewSpec {
    pub id: SmartViewId,
    pub name: String,
    pub expr: FilterExpr,
    pub sort_key: SortKey,
    pub sort_direction: SortDirection,
    pub folder_mode: FolderDisplayMode,
    pub include_master_always: bool,
    pub include_pinned_always: bool,
    pub include_selected_always: bool,
    pub is_locked_preset: bool,
    pub revision: u64,
}

impl SmartViewSpec {
    pub fn new(
        id: SmartViewId,
        name: &str,
        expr: FilterExpr,
        is_locked_preset: bool,
    ) -> SpecResult<Self> {
        check_text(name, "智能视图名称", MAX_NAME_CHARS)?;
        expr.validate()?;
        Ok(Self {
            id,
            name: name.trim().to_string(),
            expr,
            sort_key: SortKey::OrderIndex,
            sort_direction: SortDirection::Asc,
            folder_mode: FolderDisplayMode::KeepAncestorFolders,
            include_master_always: true,
            include_pinned_always: true,
            include_selected_always: true,
            is_locked_preset,
            revision: 1,
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct SmartViewRegistry {
    views: BTreeMap<SmartViewId, SmartViewSpec>,
}

impl SmartViewRegistry {
    pub fn new() -> Self {
        Self {
            views: BTreeMap::new(),
        }
    }

    pub fn with_default_presets() -> SpecResult<Self> {
        let mut reg = Self::new();
        reg.register(SmartViewSpec::new(
            SmartViewId(1),
            "全部轨道",
            FilterExpr::Predicate(FilterPredicate::AlwaysTrue),
            true,
        )?)?;
        reg.register(SmartViewSpec::new(
            SmartViewId(2),
            "音频与乐器",
            FilterExpr::Any(vec![
                FilterExpr::Predicate(FilterPredicate::KindIs(TrackKind::Audio)),
                FilterExpr::Predicate(FilterPredicate::KindIs(TrackKind::Instrument)),
            ]),
            true,
        )?)?;
        reg.register(SmartViewSpec::new(
            SmartViewId(3),
            "总线与路由",
            FilterExpr::Any(vec![
                FilterExpr::Predicate(FilterPredicate::KindIs(TrackKind::Bus)),
                FilterExpr::Predicate(FilterPredicate::KindIs(TrackKind::Aux)),
                FilterExpr::Predicate(FilterPredicate::KindIs(TrackKind::Vca)),
                FilterExpr::Predicate(FilterPredicate::KindIs(TrackKind::Master)),
            ]),
            true,
        )?)?;
        reg.register(SmartViewSpec::new(
            SmartViewId(4),
            "自动化活跃轨",
            FilterExpr::Predicate(FilterPredicate::HasAutomation(true)),
            true,
        )?)?;
        Ok(reg)
    }

    pub fn register(&mut self, spec: SmartViewSpec) -> SpecResult<()> {
        spec.expr.validate()?;
        if self.views.contains_key(&spec.id) {
            return Err(VisibilitySpecError::DuplicateId(
                "智能视图",
                u64::from(spec.id.0),
            ));
        }
        self.views.insert(spec.id, spec);
        Ok(())
    }

    pub fn update(&mut self, mut spec: SmartViewSpec) -> SpecResult<()> {
        spec.expr.validate()?;
        let cur = self
            .views
            .get(&spec.id)
            .ok_or(VisibilitySpecError::NotFound(
                "智能视图",
                u64::from(spec.id.0),
            ))?;
        if cur.is_locked_preset {
            return Err(VisibilitySpecError::LockedPresetModification(spec.id.0));
        }
        spec.revision = cur.revision + 1;
        self.views.insert(spec.id, spec);
        Ok(())
    }

    pub fn duplicate(
        &mut self,
        src: SmartViewId,
        new_id: SmartViewId,
        name: &str,
    ) -> SpecResult<SmartViewSpec> {
        let mut copy = self
            .views
            .get(&src)
            .ok_or(VisibilitySpecError::NotFound("智能视图", u64::from(src.0)))?
            .clone();
        check_text(name, "智能视图名称", MAX_NAME_CHARS)?;
        copy.id = new_id;
        copy.name = name.trim().to_string();
        copy.is_locked_preset = false;
        copy.revision = 1;
        self.register(copy.clone())?;
        Ok(copy)
    }

    pub fn get(&self, id: SmartViewId) -> Option<&SmartViewSpec> {
        self.views.get(&id)
    }

    pub fn all(&self) -> Vec<&SmartViewSpec> {
        self.views.values().collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisibilitySyncMode {
    Independent,
    MirrorArrangerToMixer,
    MirrorMixerToArranger,
    Bidirectional,
    PinnedTracksLocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StripVisibilityReason {
    MatchedFilter,
    AlwaysShowMaster,
    AlwaysShowPinned,
    AlwaysShowSelected,
    AncestorFolderPreserved,
    ManualForceShow,
    ManualForceHide,
    UnmatchedByFilter,
    SyncDetached,
    ArchivedHidden,
    CompanionBusAutoShown,
    LinkedVcaAutoShown,
    SendTargetAutoShown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixerLinkPolicy {
    pub sync_mode: VisibilitySyncMode,
    pub show_companion_buses: bool,
    pub show_linked_vcas: bool,
    pub show_send_targets: bool,
    pub show_folder_headers: bool,
    pub hide_archived_tracks: bool,
    pub max_visible_mixer_strips: usize,
    pub auto_narrow_when_over_limit: bool,
}

impl Default for MixerLinkPolicy {
    fn default() -> Self {
        Self {
            sync_mode: VisibilitySyncMode::MirrorArrangerToMixer,
            show_companion_buses: true,
            show_linked_vcas: true,
            show_send_targets: true,
            show_folder_headers: false,
            hide_archived_tracks: true,
            max_visible_mixer_strips: 24,
            auto_narrow_when_over_limit: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixerChannelLink {
    pub mixer_channel_id: MixerChannelId,
    pub track_id: TrackId,
    pub send_target_ids: BTreeSet<TrackId>,
    pub vca_master_id: Option<TrackId>,
    pub companion_bus_id: Option<TrackId>,
}

impl MixerChannelLink {
    pub fn new(mixer_channel_id: MixerChannelId, track_id: TrackId) -> Self {
        Self {
            mixer_channel_id,
            track_id,
            send_target_ids: BTreeSet::new(),
            vca_master_id: None,
            companion_bus_id: None,
        }
    }

    pub fn validate(&self) -> SpecResult<()> {
        if self.send_target_ids.contains(&self.track_id) {
            return Err(VisibilitySpecError::SelfReferentialLink(
                self.track_id.0,
                "发送目标",
            ));
        }
        if self.vca_master_id == Some(self.track_id) {
            return Err(VisibilitySpecError::SelfReferentialLink(
                self.track_id.0,
                "VCA主控",
            ));
        }
        if self.companion_bus_id == Some(self.track_id) {
            return Err(VisibilitySpecError::SelfReferentialLink(
                self.track_id.0,
                "伴随总线",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackVisibilityDecision {
    pub track_id: TrackId,
    pub arranger_visible: bool,
    pub mixer_visible: bool,
    pub mixer_narrow_mode: bool,
    pub primary_reason: StripVisibilityReason,
    pub effective_color: Option<RgbColor>,
    pub sort_rank: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibilityResolution {
    pub view_id: SmartViewId,
    pub total_tracks: usize,
    pub arranger_visible_ids: Vec<TrackId>,
    pub mixer_visible_ids: Vec<TrackId>,
    pub hidden_ids: Vec<TrackId>,
    pub decisions: BTreeMap<TrackId, TrackVisibilityDecision>,
    pub companion_promoted_count: usize,
    pub overflow_narrowed: bool,
    pub active_sync_mode: VisibilitySyncMode,
    pub policy_warnings: Vec<String>,
}

pub struct VisibilityResolver;

impl VisibilityResolver {
    pub fn resolve(
        view: &SmartViewSpec,
        palette: &ColorPaletteRegistry,
        tags: &TagRegistry,
        catalog: &TrackCatalog,
        links: &BTreeMap<TrackId, MixerChannelLink>,
        policy: &MixerLinkPolicy,
        arr_ov: &BTreeMap<TrackId, bool>,
        mix_ov: &BTreeMap<TrackId, bool>,
    ) -> SpecResult<VisibilityResolution> {
        if policy.max_visible_mixer_strips == 0 {
            return Err(VisibilitySpecError::InvalidMixerStripLimit);
        }
        view.expr.validate()?;

        let mut arr_map: BTreeMap<TrackId, (bool, StripVisibilityReason)> = BTreeMap::new();
        for t in catalog.ordered_tracks() {
            let (mut vis, mut rsn) = if view.expr.matches(t, palette, tags) {
                (true, StripVisibilityReason::MatchedFilter)
            } else {
                (false, StripVisibilityReason::UnmatchedByFilter)
            };
            if policy.hide_archived_tracks && t.lifecycle == TrackLifecycleState::Archived {
                (vis, rsn) = (false, StripVisibilityReason::ArchivedHidden);
            }
            if view.include_selected_always && t.is_selected && !vis {
                (vis, rsn) = (true, StripVisibilityReason::AlwaysShowSelected);
            }
            if view.include_pinned_always && t.pinned && !vis {
                (vis, rsn) = (true, StripVisibilityReason::AlwaysShowPinned);
            }
            if view.include_master_always && t.kind == TrackKind::Master {
                (vis, rsn) = (true, StripVisibilityReason::AlwaysShowMaster);
            }
            if let Some(ov) = arr_ov.get(&t.id) {
                if t.kind == TrackKind::Master && !*ov {
                    return Err(VisibilitySpecError::MasterTrackCannotBeHidden(t.id.0));
                }
                vis = *ov;
                rsn = if *ov {
                    StripVisibilityReason::ManualForceShow
                } else {
                    StripVisibilityReason::ManualForceHide
                };
            }
            arr_map.insert(t.id, (vis, rsn));
        }

        if view.folder_mode == FolderDisplayMode::KeepAncestorFolders {
            let seeds: Vec<TrackId> = arr_map
                .iter()
                .filter(|(_, (v, _))| *v)
                .map(|(id, _)| *id)
                .collect();
            for tid in seeds {
                for anc in catalog.ancestor_track_ids(tid) {
                    if let Some((v, r)) = arr_map.get_mut(&anc)
                        && !*v
                    {
                        (*v, *r) = (true, StripVisibilityReason::AncestorFolderPreserved);
                    }
                }
            }
        }

        let mut mix_map: BTreeMap<TrackId, (bool, StripVisibilityReason)> = BTreeMap::new();
        for t in catalog.ordered_tracks() {
            let (av, ar) = match arr_map.get(&t.id) {
                Some(p) => *p,
                None => (false, StripVisibilityReason::UnmatchedByFilter),
            };
            let (mut mv, mut mr) = match policy.sync_mode {
                VisibilitySyncMode::Independent | VisibilitySyncMode::MirrorMixerToArranger => {
                    (true, StripVisibilityReason::SyncDetached)
                }
                VisibilitySyncMode::MirrorArrangerToMixer | VisibilitySyncMode::Bidirectional => {
                    (av, ar)
                }
                VisibilitySyncMode::PinnedTracksLocked => {
                    if t.pinned {
                        (true, StripVisibilityReason::AlwaysShowPinned)
                    } else {
                        (av, ar)
                    }
                }
            };
            if t.kind == TrackKind::Folder && !policy.show_folder_headers {
                mv = false;
                if mr == StripVisibilityReason::MatchedFilter {
                    mr = StripVisibilityReason::UnmatchedByFilter;
                }
            }
            if t.kind == TrackKind::Master && view.include_master_always {
                (mv, mr) = (true, StripVisibilityReason::AlwaysShowMaster);
            }
            if let Some(ov) = mix_ov.get(&t.id) {
                if t.kind == TrackKind::Master && !*ov {
                    return Err(VisibilitySpecError::MasterTrackCannotBeHidden(t.id.0));
                }
                mv = *ov;
                mr = if *ov {
                    StripVisibilityReason::ManualForceShow
                } else {
                    StripVisibilityReason::ManualForceHide
                };
            }
            mix_map.insert(t.id, (mv, mr));
        }

        let mut promoted = 0usize;
        if policy.sync_mode != VisibilitySyncMode::Independent {
            let mut queue: Vec<TrackId> = mix_map
                .iter()
                .filter(|(_, (v, _))| *v)
                .map(|(id, _)| *id)
                .collect();
            let mut seen = BTreeSet::new();
            while let Some(tid) = queue.pop() {
                if !seen.insert(tid) {
                    continue;
                }
                if let Some(link) = links.get(&tid) {
                    if policy.show_companion_buses
                        && let Some(bid) = link.companion_bus_id
                        && Self::promote(
                            bid,
                            StripVisibilityReason::CompanionBusAutoShown,
                            &mut mix_map,
                            mix_ov,
                        )
                    {
                        promoted += 1;
                        queue.push(bid);
                    }
                    if policy.show_linked_vcas
                        && let Some(vid) = link.vca_master_id
                        && Self::promote(
                            vid,
                            StripVisibilityReason::LinkedVcaAutoShown,
                            &mut mix_map,
                            mix_ov,
                        )
                    {
                        promoted += 1;
                        queue.push(vid);
                    }
                    if policy.show_send_targets {
                        for sid in &link.send_target_ids {
                            if Self::promote(
                                *sid,
                                StripVisibilityReason::SendTargetAutoShown,
                                &mut mix_map,
                                mix_ov,
                            ) {
                                promoted += 1;
                                queue.push(*sid);
                            }
                        }
                    }
                }
            }
        }

        if policy.sync_mode == VisibilitySyncMode::MirrorMixerToArranger {
            for (tid, (mv, mr)) in &mix_map {
                if let Some((av, ar)) = arr_map.get_mut(tid)
                    && !arr_ov.contains_key(tid)
                {
                    (*av, *ar) = (*mv, *mr);
                }
            }
        } else if policy.sync_mode == VisibilitySyncMode::Bidirectional {
            for (tid, ov) in mix_ov {
                if let Some((av, ar)) = arr_map.get_mut(tid) {
                    *av = *ov;
                    *ar = if *ov {
                        StripVisibilityReason::ManualForceShow
                    } else {
                        StripVisibilityReason::ManualForceHide
                    };
                }
            }
        }

        let mut sorted = catalog.ordered_tracks();
        sorted.sort_by(|a, b| {
            let ord = match view.sort_key {
                SortKey::OrderIndex => a
                    .order_index
                    .cmp(&b.order_index)
                    .then_with(|| a.id.cmp(&b.id)),
                SortKey::Name => a
                    .name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
                    .then_with(|| a.id.cmp(&b.id)),
                SortKey::Kind => a
                    .kind
                    .sort_priority()
                    .cmp(&b.kind.sort_priority())
                    .then_with(|| a.order_index.cmp(&b.order_index)),
                SortKey::ColorSwatch => a
                    .color_swatch_id
                    .cmp(&b.color_swatch_id)
                    .then_with(|| a.order_index.cmp(&b.order_index)),
                SortKey::PeakDb => a
                    .peak_db_hundredths
                    .cmp(&b.peak_db_hundredths)
                    .then_with(|| a.id.cmp(&b.id)),
                SortKey::TagCount => a
                    .tag_ids
                    .len()
                    .cmp(&b.tag_ids.len())
                    .then_with(|| a.id.cmp(&b.id)),
            };
            match view.sort_direction {
                SortDirection::Asc => ord,
                SortDirection::Desc => ord.reverse(),
            }
        });

        let mix_count = mix_map.values().filter(|(v, _)| *v).count();
        let overflow_narrowed =
            policy.auto_narrow_when_over_limit && mix_count > policy.max_visible_mixer_strips;
        let mut policy_warnings = Vec::new();
        if mix_count > policy.max_visible_mixer_strips {
            policy_warnings.push(format!(
                "混音台可见通道条 {mix_count} 超过上限 {}",
                policy.max_visible_mixer_strips
            ));
        }

        let (mut arr_ids, mut mix_ids, mut hidden_ids, mut decisions) =
            (Vec::new(), Vec::new(), Vec::new(), BTreeMap::new());
        for (rank, t) in sorted.into_iter().enumerate() {
            let (av, ar) = match arr_map.get(&t.id) {
                Some(p) => *p,
                None => (false, StripVisibilityReason::UnmatchedByFilter),
            };
            let (mv, mr) = match mix_map.get(&t.id) {
                Some(p) => *p,
                None => (false, StripVisibilityReason::UnmatchedByFilter),
            };
            if av {
                arr_ids.push(t.id);
            }
            if mv {
                mix_ids.push(t.id);
            }
            if !av && !mv {
                hidden_ids.push(t.id);
            }
            decisions.insert(
                t.id,
                TrackVisibilityDecision {
                    track_id: t.id,
                    arranger_visible: av,
                    mixer_visible: mv,
                    mixer_narrow_mode: mv && overflow_narrowed,
                    primary_reason: if av { ar } else { mr },
                    effective_color: t.effective_color(palette),
                    sort_rank: rank,
                },
            );
        }

        Ok(VisibilityResolution {
            view_id: view.id,
            total_tracks: catalog.len(),
            arranger_visible_ids: arr_ids,
            mixer_visible_ids: mix_ids,
            hidden_ids,
            decisions,
            companion_promoted_count: promoted,
            overflow_narrowed,
            active_sync_mode: policy.sync_mode,
            policy_warnings,
        })
    }

    fn promote(
        tid: TrackId,
        reason: StripVisibilityReason,
        mix_map: &mut BTreeMap<TrackId, (bool, StripVisibilityReason)>,
        mix_ov: &BTreeMap<TrackId, bool>,
    ) -> bool {
        if mix_ov.get(&tid) == Some(&false) {
            return false;
        }
        if let Some((v, r)) = mix_map.get_mut(&tid)
            && !*v
        {
            (*v, *r) = (true, reason);
            return true;
        }
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisibilityChangeKind {
    ShownInArranger,
    HiddenInArranger,
    ShownInMixer,
    HiddenInMixer,
    NarrowModeChanged,
    ReasonChanged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibilityDiffReport {
    pub from_revision: u64,
    pub to_revision: u64,
    pub changes: BTreeMap<TrackId, Vec<VisibilityChangeKind>>,
}

impl VisibilityDiffReport {
    pub fn compute(
        from_rev: u64,
        before: &VisibilityResolution,
        to_rev: u64,
        after: &VisibilityResolution,
    ) -> Self {
        let mut all_ids = BTreeSet::new();
        all_ids.extend(before.decisions.keys().copied());
        all_ids.extend(after.decisions.keys().copied());
        let mut changes = BTreeMap::new();
        for tid in all_ids {
            let mut list = Vec::new();
            match (before.decisions.get(&tid), after.decisions.get(&tid)) {
                (Some(p), Some(c)) => {
                    if !p.arranger_visible && c.arranger_visible {
                        list.push(VisibilityChangeKind::ShownInArranger);
                    }
                    if p.arranger_visible && !c.arranger_visible {
                        list.push(VisibilityChangeKind::HiddenInArranger);
                    }
                    if !p.mixer_visible && c.mixer_visible {
                        list.push(VisibilityChangeKind::ShownInMixer);
                    }
                    if p.mixer_visible && !c.mixer_visible {
                        list.push(VisibilityChangeKind::HiddenInMixer);
                    }
                    if p.mixer_narrow_mode != c.mixer_narrow_mode {
                        list.push(VisibilityChangeKind::NarrowModeChanged);
                    }
                    if p.primary_reason != c.primary_reason {
                        list.push(VisibilityChangeKind::ReasonChanged);
                    }
                }
                (None, Some(c)) => {
                    if c.arranger_visible {
                        list.push(VisibilityChangeKind::ShownInArranger);
                    }
                    if c.mixer_visible {
                        list.push(VisibilityChangeKind::ShownInMixer);
                    }
                }
                (Some(p), None) => {
                    if p.arranger_visible {
                        list.push(VisibilityChangeKind::HiddenInArranger);
                    }
                    if p.mixer_visible {
                        list.push(VisibilityChangeKind::HiddenInMixer);
                    }
                }
                (None, None) => {}
            }
            if !list.is_empty() {
                changes.insert(tid, list);
            }
        }
        Self {
            from_revision: from_rev,
            to_revision: to_rev,
            changes,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibilitySnapshot {
    pub id: SnapshotId,
    pub revision: u64,
    pub view_id: SmartViewId,
    pub label: String,
    pub manual_arranger_overrides: BTreeMap<TrackId, bool>,
    pub manual_mixer_overrides: BTreeMap<TrackId, bool>,
    pub sync_mode: VisibilitySyncMode,
}

#[derive(Debug, Clone)]
pub struct VisibilityHistoryStack {
    max_depth: usize,
    undo_stack: Vec<VisibilitySnapshot>,
    redo_stack: Vec<VisibilitySnapshot>,
    next_id: u64,
}

impl Default for VisibilityHistoryStack {
    fn default() -> Self {
        Self::new(MAX_HISTORY_DEPTH)
    }
}

impl VisibilityHistoryStack {
    pub fn new(max_depth: usize) -> Self {
        Self {
            max_depth: max_depth.max(1),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            next_id: 1,
        }
    }

    pub fn push(&mut self, mut snap: VisibilitySnapshot) -> SnapshotId {
        if snap.id.0 == 0 {
            snap.id = SnapshotId(self.next_id);
        }
        self.next_id = self.next_id.max(snap.id.0 + 1);
        let id = snap.id;
        if self.undo_stack.len() >= self.max_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snap);
        self.redo_stack.clear();
        id
    }

    pub fn undo(&mut self, current: VisibilitySnapshot) -> SpecResult<VisibilitySnapshot> {
        let prev = self
            .undo_stack
            .pop()
            .ok_or(VisibilitySpecError::SnapshotNotAvailable("撤销"))?;
        self.redo_stack.push(current);
        Ok(prev)
    }

    pub fn redo(&mut self, current: VisibilitySnapshot) -> SpecResult<VisibilitySnapshot> {
        let next = self
            .redo_stack
            .pop()
            .ok_or(VisibilitySpecError::SnapshotNotAvailable("重做"))?;
        self.undo_stack.push(current);
        Ok(next)
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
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
    pub severity: AuditSeverity,
    pub code: &'static str,
    pub message: String,
    pub related_track: Option<TrackId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceAuditReport {
    pub findings: Vec<AuditFinding>,
    pub health_score: u8,
}

#[derive(Debug, Clone)]
pub struct VisibilityWorkspace {
    pub palette: ColorPaletteRegistry,
    pub tags: TagRegistry,
    pub catalog: TrackCatalog,
    pub views: SmartViewRegistry,
    pub mixer_links: BTreeMap<TrackId, MixerChannelLink>,
    pub policy: MixerLinkPolicy,
    pub active_view_id: SmartViewId,
    pub manual_arranger_overrides: BTreeMap<TrackId, bool>,
    pub manual_mixer_overrides: BTreeMap<TrackId, bool>,
    pub revision: u64,
    pub history: VisibilityHistoryStack,
    last_resolution: Option<VisibilityResolution>,
}

impl VisibilityWorkspace {
    pub fn with_defaults() -> SpecResult<Self> {
        Ok(Self {
            palette: ColorPaletteRegistry::with_studio_presets()?,
            tags: TagRegistry::new(),
            catalog: TrackCatalog::new(),
            views: SmartViewRegistry::with_default_presets()?,
            mixer_links: BTreeMap::new(),
            policy: MixerLinkPolicy::default(),
            active_view_id: SmartViewId(1),
            manual_arranger_overrides: BTreeMap::new(),
            manual_mixer_overrides: BTreeMap::new(),
            revision: 1,
            history: VisibilityHistoryStack::default(),
            last_resolution: None,
        })
    }

    pub fn link_mixer_channel(&mut self, link: MixerChannelLink) -> SpecResult<()> {
        link.validate()?;
        if self.catalog.get(link.track_id).is_none() {
            return Err(VisibilitySpecError::NotFound("轨道", link.track_id.0));
        }
        for existing in self.mixer_links.values() {
            if existing.mixer_channel_id == link.mixer_channel_id
                && existing.track_id != link.track_id
            {
                return Err(VisibilitySpecError::MixerChannelAlreadyLinked(
                    link.mixer_channel_id.0,
                    link.track_id.0,
                ));
            }
        }
        if let Some(t) = self.catalog.get_mut(link.track_id) {
            t.mixer_channel_id = Some(link.mixer_channel_id);
        }
        self.mixer_links.insert(link.track_id, link);
        Ok(())
    }

    fn snapshot(&self, label: &str) -> VisibilitySnapshot {
        VisibilitySnapshot {
            id: SnapshotId(0),
            revision: self.revision,
            view_id: self.active_view_id,
            label: label.to_string(),
            manual_arranger_overrides: self.manual_arranger_overrides.clone(),
            manual_mixer_overrides: self.manual_mixer_overrides.clone(),
            sync_mode: self.policy.sync_mode,
        }
    }

    pub fn switch_view(&mut self, view_id: SmartViewId) -> SpecResult<VisibilityResolution> {
        if self.views.get(view_id).is_none() {
            return Err(VisibilitySpecError::NotFound(
                "智能视图",
                u64::from(view_id.0),
            ));
        }
        let snap = self.snapshot("切换视图");
        self.history.push(snap);
        self.active_view_id = view_id;
        self.revision += 1;
        self.resolve_current()
    }

    pub fn set_sync_mode(&mut self, mode: VisibilitySyncMode) -> SpecResult<VisibilityResolution> {
        let snap = self.snapshot("切换联动模式");
        self.history.push(snap);
        self.policy.sync_mode = mode;
        self.revision += 1;
        self.resolve_current()
    }

    pub fn set_override(
        &mut self,
        track_id: TrackId,
        mixer: bool,
        visible: bool,
    ) -> SpecResult<VisibilityResolution> {
        let t = self
            .catalog
            .get(track_id)
            .ok_or(VisibilitySpecError::NotFound("轨道", track_id.0))?;
        if t.kind == TrackKind::Master && !visible {
            return Err(VisibilitySpecError::MasterTrackCannotBeHidden(track_id.0));
        }
        let snap = self.snapshot("手动覆盖可见性");
        self.history.push(snap);
        if mixer {
            self.manual_mixer_overrides.insert(track_id, visible);
        } else {
            self.manual_arranger_overrides.insert(track_id, visible);
        }
        self.revision += 1;
        self.resolve_current()
    }

    pub fn undo(&mut self) -> SpecResult<VisibilityResolution> {
        let cur = self.snapshot("撤销前");
        let prev = self.history.undo(cur)?;
        self.apply_snapshot(prev);
        self.resolve_current()
    }

    pub fn redo(&mut self) -> SpecResult<VisibilityResolution> {
        let cur = self.snapshot("重做前");
        let next = self.history.redo(cur)?;
        self.apply_snapshot(next);
        self.resolve_current()
    }

    fn apply_snapshot(&mut self, snap: VisibilitySnapshot) {
        self.active_view_id = snap.view_id;
        self.manual_arranger_overrides = snap.manual_arranger_overrides;
        self.manual_mixer_overrides = snap.manual_mixer_overrides;
        self.policy.sync_mode = snap.sync_mode;
        self.revision += 1;
    }

    pub fn resolve_current(&mut self) -> SpecResult<VisibilityResolution> {
        let view = self
            .views
            .get(self.active_view_id)
            .ok_or(VisibilitySpecError::NotFound(
                "智能视图",
                u64::from(self.active_view_id.0),
            ))?;
        let res = VisibilityResolver::resolve(
            view,
            &self.palette,
            &self.tags,
            &self.catalog,
            &self.mixer_links,
            &self.policy,
            &self.manual_arranger_overrides,
            &self.manual_mixer_overrides,
        )?;
        self.last_resolution = Some(res.clone());
        Ok(res)
    }

    pub fn diff_since_last(&mut self) -> SpecResult<Option<VisibilityDiffReport>> {
        let prev = match self.last_resolution.clone() {
            Some(r) => r,
            None => return Ok(None),
        };
        let curr = self.resolve_current()?;
        Ok(Some(VisibilityDiffReport::compute(
            self.revision.saturating_sub(1),
            &prev,
            self.revision,
            &curr,
        )))
    }

    pub fn audit(&self) -> WorkspaceAuditReport {
        let mut findings = Vec::new();
        let mut penalty = 0u8;
        for t in self.catalog.ordered_tracks() {
            if let Some(sid) = t.color_swatch_id
                && self.palette.get(sid).is_none()
            {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Critical,
                    code: "MISSING_SWATCH",
                    message: format!("轨道“{}”引用了缺失色板 {}", t.name, sid.0),
                    related_track: Some(t.id),
                });
                penalty = penalty.saturating_add(15);
            }
            if let Some(c) = t.custom_color
                && c.contrast_on_dark() < MIN_CONTRAST_RATIO
            {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Warning,
                    code: "LOW_CONTRAST_COLOR",
                    message: format!("轨道“{}”自定义颜色 {} 对比度不足", t.name, c.to_hex()),
                    related_track: Some(t.id),
                });
                penalty = penalty.saturating_add(6);
            }
            if t.lifecycle == TrackLifecycleState::Archived && t.pinned {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Warning,
                    code: "ARCHIVED_PINNED",
                    message: format!("轨道“{}”已归档但仍被置顶", t.name),
                    related_track: Some(t.id),
                });
                penalty = penalty.saturating_add(5);
            }
            for tid in &t.tag_ids {
                if self.tags.get(*tid).is_none() {
                    findings.push(AuditFinding {
                        severity: AuditSeverity::Critical,
                        code: "MISSING_TAG",
                        message: format!("轨道“{}”引用了缺失标签 {}", t.name, tid.0),
                        related_track: Some(t.id),
                    });
                    penalty = penalty.saturating_add(12);
                }
            }
        }
        let used = self.catalog.all_used_tags();
        let orphan_tags = self
            .tags
            .all()
            .iter()
            .filter(|t| !used.contains(&t.id))
            .count();
        if orphan_tags > 0 {
            findings.push(AuditFinding {
                severity: AuditSeverity::Info,
                code: "ORPHAN_TAGS",
                message: format!("存在 {orphan_tags} 个闲置标签"),
                related_track: None,
            });
            penalty = penalty.saturating_add(2);
        }
        WorkspaceAuditReport {
            findings,
            health_score: 100u8.saturating_sub(penalty),
        }
    }
}

#[cfg(test)]
mod tests;
