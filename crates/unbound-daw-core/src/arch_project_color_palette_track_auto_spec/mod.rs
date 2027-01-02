use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteError {
    EmptyIdentifier(String),
    InvalidHexColor(String),
    InvalidContrastThreshold(String),
    InvalidDistanceThreshold(String),
    DuplicateSwatchId(String),
    UnknownSwatchId(String),
    EmptyPalette,
    DuplicateTrackId(String),
    UnknownTrackId(String),
    ContrastAdjustmentFailed(String),
    UnsupportedSchemaVersion(u32),
}

impl fmt::Display for PaletteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier(field) => write!(f, "字段 {field} 不能为空"),
            Self::InvalidHexColor(raw) => write!(f, "无效的十六进制颜色值: {raw}"),
            Self::InvalidContrastThreshold(msg) => write!(f, "无效的对比度阈值: {msg}"),
            Self::InvalidDistanceThreshold(msg) => write!(f, "无效的色差阈值: {msg}"),
            Self::DuplicateSwatchId(id) => write!(f, "色板条目编号重复: {id}"),
            Self::UnknownSwatchId(id) => write!(f, "未找到色板条目编号: {id}"),
            Self::EmptyPalette => write!(f, "色板不能为空，至少需要一个可用色块"),
            Self::DuplicateTrackId(id) => write!(f, "轨道编号已存在: {id}"),
            Self::UnknownTrackId(id) => write!(f, "未找到轨道编号: {id}"),
            Self::ContrastAdjustmentFailed(msg) => write!(f, "无法自动修正对比度: {msg}"),
            Self::UnsupportedSchemaVersion(ver) => write!(f, "不支持的规范版本号: {ver}"),
        }
    }
}

impl Error for PaletteError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_hex(raw: &str) -> Result<Self, PaletteError> {
        let trimmed = raw.trim();
        let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if hex.len() == 3 {
            let bytes = hex.as_bytes();
            let r = parse_hex_nibble(bytes[0], raw)?;
            let g = parse_hex_nibble(bytes[1], raw)?;
            let b = parse_hex_nibble(bytes[2], raw)?;
            return Ok(Self {
                r: r * 17,
                g: g * 17,
                b: b * 17,
            });
        }
        if hex.len() != 6 || !hex.is_ascii() {
            return Err(PaletteError::InvalidHexColor(raw.to_string()));
        }
        let r = u8::from_str_radix(&hex[0..2], 16)
            .map_err(|_| PaletteError::InvalidHexColor(raw.to_string()))?;
        let g = u8::from_str_radix(&hex[2..4], 16)
            .map_err(|_| PaletteError::InvalidHexColor(raw.to_string()))?;
        let b = u8::from_str_radix(&hex[4..6], 16)
            .map_err(|_| PaletteError::InvalidHexColor(raw.to_string()))?;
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
        let (lighter, darker) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (lighter + 0.05) / (darker + 0.05)
    }

    pub fn recommended_ink(self, light_ink: Self, dark_ink: Self) -> Self {
        let light_ratio = self.contrast_ratio(light_ink);
        let dark_ratio = self.contrast_ratio(dark_ink);
        if dark_ratio >= light_ratio {
            dark_ink
        } else {
            light_ink
        }
    }

    pub fn mix(self, target: Self, factor: f64) -> Self {
        let t = factor.clamp(0.0, 1.0);
        let blend = |a: u8, b: u8| -> u8 {
            let val = f64::from(a) * (1.0 - t) + f64::from(b) * t;
            val.round().clamp(0.0, 255.0) as u8
        };
        Self {
            r: blend(self.r, target.r),
            g: blend(self.g, target.g),
            b: blend(self.b, target.b),
        }
    }

    pub fn perceptual_distance(self, other: Self) -> f64 {
        let r_mean = (f64::from(self.r) + f64::from(other.r)) * 0.5;
        let dr = f64::from(self.r) - f64::from(other.r);
        let dg = f64::from(self.g) - f64::from(other.g);
        let db = f64::from(self.b) - f64::from(other.b);
        let r_weight = 2.0 + r_mean / 256.0;
        let b_weight = 2.0 + (255.0 - r_mean) / 256.0;
        (r_weight * dr * dr + 4.0 * dg * dg + b_weight * db * db).sqrt()
    }
}

fn parse_hex_nibble(byte: u8, raw: &str) -> Result<u8, PaletteError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(PaletteError::InvalidHexColor(raw.to_string())),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackCategory {
    Audio,
    Midi,
    Instrument,
    Drum,
    Bass,
    Vocal,
    Guitar,
    Keys,
    Synth,
    Fx,
    Bus,
    Master,
    Folder,
    Automation,
    Marker,
    Reference,
}

impl TrackCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Audio => "音频轨",
            Self::Midi => "MIDI轨",
            Self::Instrument => "乐器轨",
            Self::Drum => "鼓组轨",
            Self::Bass => "贝斯轨",
            Self::Vocal => "人声轨",
            Self::Guitar => "吉他轨",
            Self::Keys => "键盘轨",
            Self::Synth => "合成器轨",
            Self::Fx => "效果轨",
            Self::Bus => "总线轨",
            Self::Master => "主输出轨",
            Self::Folder => "编组夹",
            Self::Automation => "自动化轨",
            Self::Marker => "标记轨",
            Self::Reference => "参考轨",
        }
    }

    pub fn is_structural(self) -> bool {
        matches!(self, Self::Bus | Self::Master | Self::Folder | Self::Marker)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ContrastLevel {
    AaNormal,
    AaLarge,
    AaaNormal,
    AaaLarge,
    UiComponent,
    Custom(f64),
}

impl ContrastLevel {
    pub fn min_ratio(self) -> f64 {
        match self {
            Self::AaNormal => 4.5,
            Self::AaLarge => 3.0,
            Self::AaaNormal => 7.0,
            Self::AaaLarge => 4.5,
            Self::UiComponent => 3.0,
            Self::Custom(val) => val,
        }
    }

    pub fn validate(self) -> Result<(), PaletteError> {
        let ratio = self.min_ratio();
        if !ratio.is_finite() || !(1.0..=21.0).contains(&ratio) {
            return Err(PaletteError::InvalidContrastThreshold(format!(
                "阈值 {ratio} 超出合法区间 [1.0, 21.0]"
            )));
        }
        Ok(())
    }

    pub fn passes(self, ratio: f64) -> bool {
        ratio.is_finite() && ratio + 1e-9 >= self.min_ratio()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteSwatch {
    pub id: String,
    pub name: String,
    pub color: RgbColor,
    pub categories: BTreeSet<TrackCategory>,
    pub tags: BTreeSet<String>,
    pub locked: bool,
}

impl PaletteSwatch {
    pub fn new(id: &str, name: &str, color: RgbColor) -> Result<Self, PaletteError> {
        ensure_non_empty("swatch.id", id)?;
        ensure_non_empty("swatch.name", name)?;
        Ok(Self {
            id: id.trim().to_string(),
            name: name.trim().to_string(),
            color,
            categories: BTreeSet::new(),
            tags: BTreeSet::new(),
            locked: false,
        })
    }

    pub fn with_category(mut self, category: TrackCategory) -> Self {
        self.categories.insert(category);
        self
    }

    pub fn with_tag(mut self, tag: &str) -> Self {
        let trimmed = tag.trim();
        if !trimmed.is_empty() {
            self.tags.insert(trimmed.to_string());
        }
        self
    }

    pub fn with_locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColorPaletteSpec {
    pub schema_version: u32,
    pub palette_id: String,
    pub name: String,
    pub background: RgbColor,
    pub panel_surface: RgbColor,
    pub text_light: RgbColor,
    pub text_dark: RgbColor,
    pub default_contrast: ContrastLevel,
    pub swatches: BTreeMap<String, PaletteSwatch>,
}

impl ColorPaletteSpec {
    pub fn new(
        palette_id: &str,
        name: &str,
        background: RgbColor,
        panel_surface: RgbColor,
    ) -> Result<Self, PaletteError> {
        ensure_non_empty("palette_id", palette_id)?;
        ensure_non_empty("name", name)?;
        Ok(Self {
            schema_version: 1,
            palette_id: palette_id.trim().to_string(),
            name: name.trim().to_string(),
            background,
            panel_surface,
            text_light: RgbColor::new(245, 247, 250),
            text_dark: RgbColor::new(18, 22, 28),
            default_contrast: ContrastLevel::AaNormal,
            swatches: BTreeMap::new(),
        })
    }

    pub fn default_daw_dark() -> Self {
        let mut spec = Self {
            schema_version: 1,
            palette_id: "daw-dark-studio".to_string(),
            name: "工作室深色标准色板".to_string(),
            background: RgbColor::new(24, 26, 32),
            panel_surface: RgbColor::new(34, 37, 45),
            text_light: RgbColor::new(245, 247, 250),
            text_dark: RgbColor::new(16, 18, 24),
            default_contrast: ContrastLevel::AaNormal,
            swatches: BTreeMap::new(),
        };
        let entries = [
            (
                "vocal-coral",
                "人声珊瑚红",
                RgbColor::new(224, 96, 108),
                TrackCategory::Vocal,
            ),
            (
                "drum-amber",
                "鼓组琥珀橙",
                RgbColor::new(226, 148, 66),
                TrackCategory::Drum,
            ),
            (
                "bass-indigo",
                "贝斯靛蓝",
                RgbColor::new(98, 128, 232),
                TrackCategory::Bass,
            ),
            (
                "guitar-teal",
                "吉他青绿",
                RgbColor::new(62, 178, 158),
                TrackCategory::Guitar,
            ),
            (
                "keys-gold",
                "键盘暖金",
                RgbColor::new(218, 186, 74),
                TrackCategory::Keys,
            ),
            (
                "synth-violet",
                "合成器紫罗兰",
                RgbColor::new(164, 114, 228),
                TrackCategory::Synth,
            ),
            (
                "audio-sky",
                "音频天蓝",
                RgbColor::new(78, 168, 224),
                TrackCategory::Audio,
            ),
            (
                "midi-mint",
                "MIDI薄荷绿",
                RgbColor::new(108, 198, 132),
                TrackCategory::Midi,
            ),
            (
                "fx-magenta",
                "效果品红",
                RgbColor::new(212, 104, 176),
                TrackCategory::Fx,
            ),
            (
                "bus-slate",
                "总线青灰",
                RgbColor::new(124, 146, 168),
                TrackCategory::Bus,
            ),
            (
                "master-ivory",
                "主输出象牙",
                RgbColor::new(212, 214, 206),
                TrackCategory::Master,
            ),
            (
                "folder-steel",
                "编组钢蓝",
                RgbColor::new(106, 138, 176),
                TrackCategory::Folder,
            ),
        ];
        for (id, name, color, cat) in entries {
            let swatch = PaletteSwatch {
                id: id.to_string(),
                name: name.to_string(),
                color,
                categories: BTreeSet::from([cat]),
                tags: BTreeSet::new(),
                locked: matches!(cat, TrackCategory::Master),
            };
            spec.swatches.insert(swatch.id.clone(), swatch);
        }
        spec
    }

    pub fn add_swatch(&mut self, swatch: PaletteSwatch) -> Result<(), PaletteError> {
        ensure_non_empty("swatch.id", &swatch.id)?;
        ensure_non_empty("swatch.name", &swatch.name)?;
        if self.swatches.contains_key(&swatch.id) {
            return Err(PaletteError::DuplicateSwatchId(swatch.id));
        }
        self.swatches.insert(swatch.id.clone(), swatch);
        Ok(())
    }

    pub fn remove_swatch(&mut self, id: &str) -> Result<PaletteSwatch, PaletteError> {
        self.swatches
            .remove(id)
            .ok_or_else(|| PaletteError::UnknownSwatchId(id.to_string()))
    }

    pub fn validate(&self) -> Result<(), PaletteError> {
        if self.schema_version != 1 {
            return Err(PaletteError::UnsupportedSchemaVersion(self.schema_version));
        }
        ensure_non_empty("palette_id", &self.palette_id)?;
        ensure_non_empty("name", &self.name)?;
        self.default_contrast.validate()?;
        if self.swatches.is_empty() {
            return Err(PaletteError::EmptyPalette);
        }
        for (key, swatch) in &self.swatches {
            ensure_non_empty("swatch.id", key)?;
            ensure_non_empty("swatch.name", &swatch.name)?;
        }
        Ok(())
    }

    pub fn best_ink(&self, color: RgbColor) -> (RgbColor, f64) {
        let ink = color.recommended_ink(self.text_light, self.text_dark);
        let ratio = color.contrast_ratio(ink);
        (ink, ratio)
    }

    pub fn adjust_for_contrast(
        &self,
        base: RgbColor,
        level: ContrastLevel,
    ) -> Result<(RgbColor, RgbColor, f64), PaletteError> {
        level.validate()?;
        let (initial_ink, initial_ratio) = self.best_ink(base);
        if level.passes(initial_ratio) {
            return Ok((base, initial_ink, initial_ratio));
        }
        let target_light = RgbColor::new(255, 255, 255);
        let target_dark = RgbColor::new(0, 0, 0);
        let mut best: Option<(RgbColor, RgbColor, f64)> = None;
        for step in 1..=20 {
            let factor = f64::from(step) * 0.05;
            for target in [target_light, target_dark] {
                let candidate = base.mix(target, factor);
                let (ink, ratio) = self.best_ink(candidate);
                if level.passes(ratio) {
                    return Ok((candidate, ink, ratio));
                }
                match best {
                    Some((_, _, best_ratio)) if ratio <= best_ratio => {}
                    _ => best = Some((candidate, ink, ratio)),
                }
            }
        }
        if let Some((cand, ink, ratio)) = best
            && level.passes(ratio)
        {
            return Ok((cand, ink, ratio));
        }
        Err(PaletteError::ContrastAdjustmentFailed(format!(
            "颜色 {} 无法满足目标对比度 {:.2}",
            base.to_hex(),
            level.min_ratio()
        )))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllocationStrategy {
    CategoryFirst,
    LeastUsed,
    MaxDistance,
    RoundRobin,
    DeterministicHash,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AllocationPolicy {
    pub strategy: AllocationStrategy,
    pub inherit_folder_color: bool,
    pub enforce_contrast: bool,
    pub contrast_level: ContrastLevel,
    pub avoid_adjacent_duplicate: bool,
    pub min_neighbor_distance: f64,
    pub deterministic_seed: u64,
}

impl Default for AllocationPolicy {
    fn default() -> Self {
        Self {
            strategy: AllocationStrategy::CategoryFirst,
            inherit_folder_color: true,
            enforce_contrast: true,
            contrast_level: ContrastLevel::AaNormal,
            avoid_adjacent_duplicate: true,
            min_neighbor_distance: 32.0,
            deterministic_seed: 0x5A17_C0DE_u64,
        }
    }
}

impl AllocationPolicy {
    pub fn validate(&self) -> Result<(), PaletteError> {
        self.contrast_level.validate()?;
        if !self.min_neighbor_distance.is_finite() || self.min_neighbor_distance < 0.0 {
            return Err(PaletteError::InvalidDistanceThreshold(format!(
                "最小邻轨色差 {} 必须为非负有限数",
                self.min_neighbor_distance
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackRequest {
    pub track_id: String,
    pub name: String,
    pub category: TrackCategory,
    pub parent_track_id: Option<String>,
    pub pinned_swatch_id: Option<String>,
    pub custom_color: Option<RgbColor>,
}

impl TrackRequest {
    pub fn new(track_id: &str, name: &str, category: TrackCategory) -> Result<Self, PaletteError> {
        ensure_non_empty("track_id", track_id)?;
        ensure_non_empty("name", name)?;
        Ok(Self {
            track_id: track_id.trim().to_string(),
            name: name.trim().to_string(),
            category,
            parent_track_id: None,
            pinned_swatch_id: None,
            custom_color: None,
        })
    }

    pub fn with_parent(mut self, parent_id: &str) -> Self {
        let trimmed = parent_id.trim();
        if !trimmed.is_empty() {
            self.parent_track_id = Some(trimmed.to_string());
        }
        self
    }

    pub fn with_pinned_swatch(mut self, swatch_id: &str) -> Self {
        let trimmed = swatch_id.trim();
        if !trimmed.is_empty() {
            self.pinned_swatch_id = Some(trimmed.to_string());
        }
        self
    }

    pub fn with_custom_color(mut self, color: RgbColor) -> Self {
        self.custom_color = Some(color);
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackColorAssignment {
    pub track_id: String,
    pub swatch_id: Option<String>,
    pub color: RgbColor,
    pub ink_color: RgbColor,
    pub contrast_ratio: f64,
    pub passes_contrast: bool,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContrastAuditReport {
    pub total_tracks: usize,
    pub passing_tracks: usize,
    pub failing_tracks: usize,
    pub min_contrast: f64,
    pub avg_contrast: f64,
    pub failing_track_ids: Vec<String>,
    pub adjacent_collisions: Vec<(String, String, f64)>,
}

#[derive(Debug, Clone)]
pub struct AutoPaletteAllocator {
    spec: ColorPaletteSpec,
    policy: AllocationPolicy,
    usage_counts: BTreeMap<String, usize>,
    assignments: BTreeMap<String, TrackColorAssignment>,
    order: Vec<String>,
    cursor: usize,
}

impl AutoPaletteAllocator {
    pub fn new(spec: ColorPaletteSpec, policy: AllocationPolicy) -> Result<Self, PaletteError> {
        spec.validate()?;
        policy.validate()?;
        let mut usage_counts = BTreeMap::new();
        for id in spec.swatches.keys() {
            usage_counts.insert(id.clone(), 0);
        }
        Ok(Self {
            spec,
            policy,
            usage_counts,
            assignments: BTreeMap::new(),
            order: Vec::new(),
            cursor: 0,
        })
    }

    pub fn spec(&self) -> &ColorPaletteSpec {
        &self.spec
    }

    pub fn policy(&self) -> &AllocationPolicy {
        &self.policy
    }

    pub fn usage_summary(&self) -> &BTreeMap<String, usize> {
        &self.usage_counts
    }

    pub fn assignments(&self) -> &BTreeMap<String, TrackColorAssignment> {
        &self.assignments
    }

    pub fn assign_track(
        &mut self,
        req: &TrackRequest,
    ) -> Result<TrackColorAssignment, PaletteError> {
        ensure_non_empty("track_id", &req.track_id)?;
        if self.assignments.contains_key(&req.track_id) {
            return Err(PaletteError::DuplicateTrackId(req.track_id.clone()));
        }
        let assignment = self.build_assignment(req)?;
        if let Some(swatch_id) = &assignment.swatch_id
            && let Some(count) = self.usage_counts.get_mut(swatch_id)
        {
            *count += 1;
        }
        self.order.push(req.track_id.clone());
        self.assignments
            .insert(req.track_id.clone(), assignment.clone());
        Ok(assignment)
    }

    pub fn assign_batch(
        &mut self,
        requests: &[TrackRequest],
    ) -> Result<Vec<TrackColorAssignment>, PaletteError> {
        let mut results = Vec::with_capacity(requests.len());
        for req in requests {
            results.push(self.assign_track(req)?);
        }
        Ok(results)
    }

    pub fn reassign_track(
        &mut self,
        req: &TrackRequest,
    ) -> Result<TrackColorAssignment, PaletteError> {
        if !self.assignments.contains_key(&req.track_id) {
            return Err(PaletteError::UnknownTrackId(req.track_id.clone()));
        }
        if let Some(prev) = self.assignments.remove(&req.track_id)
            && let Some(swatch_id) = prev.swatch_id
            && let Some(count) = self.usage_counts.get_mut(&swatch_id)
            && *count > 0
        {
            *count -= 1;
        }
        self.order.retain(|id| id != &req.track_id);
        self.assign_track(req)
    }

    pub fn release_track(&mut self, track_id: &str) -> bool {
        let Some(removed) = self.assignments.remove(track_id) else {
            return false;
        };
        if let Some(swatch_id) = removed.swatch_id
            && let Some(count) = self.usage_counts.get_mut(&swatch_id)
            && *count > 0
        {
            *count -= 1;
        }
        self.order.retain(|id| id != track_id);
        true
    }

    pub fn audit_assignments(&self) -> ContrastAuditReport {
        if self.order.is_empty() {
            return ContrastAuditReport {
                total_tracks: 0,
                passing_tracks: 0,
                failing_tracks: 0,
                min_contrast: 0.0,
                avg_contrast: 0.0,
                failing_track_ids: Vec::new(),
                adjacent_collisions: Vec::new(),
            };
        }
        let mut passing_tracks = 0usize;
        let mut failing_tracks = 0usize;
        let mut min_contrast = f64::MAX;
        let mut sum_contrast = 0.0f64;
        let mut failing_track_ids = Vec::new();
        for track_id in &self.order {
            if let Some(item) = self.assignments.get(track_id) {
                if item.passes_contrast {
                    passing_tracks += 1;
                } else {
                    failing_tracks += 1;
                    failing_track_ids.push(track_id.clone());
                }
                if item.contrast_ratio < min_contrast {
                    min_contrast = item.contrast_ratio;
                }
                sum_contrast += item.contrast_ratio;
            }
        }
        let mut adjacent_collisions = Vec::new();
        for pair in self.order.windows(2) {
            if let (Some(left), Some(right)) = (
                self.assignments.get(&pair[0]),
                self.assignments.get(&pair[1]),
            ) {
                let dist = left.color.perceptual_distance(right.color);
                if dist + 1e-9 < self.policy.min_neighbor_distance {
                    adjacent_collisions.push((pair[0].clone(), pair[1].clone(), dist));
                }
            }
        }
        let total = self.order.len();
        ContrastAuditReport {
            total_tracks: total,
            passing_tracks,
            failing_tracks,
            min_contrast: if min_contrast == f64::MAX {
                0.0
            } else {
                min_contrast
            },
            avg_contrast: sum_contrast / (total as f64),
            failing_track_ids,
            adjacent_collisions,
        }
    }

    pub fn fix_failing_contrasts(&mut self) -> Result<usize, PaletteError> {
        let mut fixed = 0usize;
        let ids: Vec<String> = self.order.clone();
        for id in ids {
            let needs_fix = self
                .assignments
                .get(&id)
                .is_some_and(|item| !item.passes_contrast);
            if !needs_fix {
                continue;
            }
            if let Some(item) = self.assignments.get_mut(&id) {
                let (color, ink, ratio) = self
                    .spec
                    .adjust_for_contrast(item.color, self.policy.contrast_level)?;
                item.color = color;
                item.ink_color = ink;
                item.contrast_ratio = ratio;
                item.passes_contrast = self.policy.contrast_level.passes(ratio);
                item.reason = format!("对比度自动修正（{:.2}:1）", ratio);
                fixed += 1;
            }
        }
        Ok(fixed)
    }

    fn build_assignment(
        &mut self,
        req: &TrackRequest,
    ) -> Result<TrackColorAssignment, PaletteError> {
        if let Some(custom) = req.custom_color {
            return self.finalize_color(&req.track_id, None, custom, "用户自定义轨道颜色");
        }
        if let Some(pinned_id) = &req.pinned_swatch_id {
            let swatch = self
                .spec
                .swatches
                .get(pinned_id)
                .ok_or_else(|| PaletteError::UnknownSwatchId(pinned_id.clone()))?;
            return self.finalize_color(
                &req.track_id,
                Some(swatch.id.clone()),
                swatch.color,
                "显式固定色块",
            );
        }
        if self.policy.inherit_folder_color
            && let Some(parent_id) = &req.parent_track_id
            && let Some(parent) = self.assignments.get(parent_id)
        {
            return self.finalize_color(
                &req.track_id,
                parent.swatch_id.clone(),
                parent.color,
                "继承父级编组轨道颜色",
            );
        }
        let chosen_id = self.pick_swatch_id(req)?;
        let swatch = self
            .spec
            .swatches
            .get(&chosen_id)
            .ok_or_else(|| PaletteError::UnknownSwatchId(chosen_id.clone()))?;
        let reason = match self.policy.strategy {
            AllocationStrategy::CategoryFirst => "按轨道类别匹配色板",
            AllocationStrategy::LeastUsed => "按最少使用频次分配",
            AllocationStrategy::MaxDistance => "按最大感知色差分配",
            AllocationStrategy::RoundRobin => "按色板顺序轮询分配",
            AllocationStrategy::DeterministicHash => "按确定性哈希分配",
        };
        self.finalize_color(&req.track_id, Some(swatch.id.clone()), swatch.color, reason)
    }

    fn finalize_color(
        &self,
        track_id: &str,
        swatch_id: Option<String>,
        base_color: RgbColor,
        reason: &str,
    ) -> Result<TrackColorAssignment, PaletteError> {
        let (color, ink_color, contrast_ratio) = if self.policy.enforce_contrast {
            self.spec
                .adjust_for_contrast(base_color, self.policy.contrast_level)?
        } else {
            let (ink, ratio) = self.spec.best_ink(base_color);
            (base_color, ink, ratio)
        };
        let passes_contrast = self.policy.contrast_level.passes(contrast_ratio);
        Ok(TrackColorAssignment {
            track_id: track_id.to_string(),
            swatch_id,
            color,
            ink_color,
            contrast_ratio,
            passes_contrast,
            reason: reason.to_string(),
        })
    }

    fn last_assigned_color(&self) -> Option<RgbColor> {
        let last_id = self.order.last()?;
        self.assignments.get(last_id).map(|item| item.color)
    }

    fn pick_swatch_id(&mut self, req: &TrackRequest) -> Result<String, PaletteError> {
        let prev_color = self.last_assigned_color();
        let all_ids: Vec<String> = self.spec.swatches.keys().cloned().collect();
        if all_ids.is_empty() {
            return Err(PaletteError::EmptyPalette);
        }
        let filtered = self.filter_adjacent(&all_ids, prev_color);
        let pool = if filtered.is_empty() {
            &all_ids
        } else {
            &filtered
        };
        match self.policy.strategy {
            AllocationStrategy::CategoryFirst => {
                let matched: Vec<String> = pool
                    .iter()
                    .filter(|id| {
                        self.spec
                            .swatches
                            .get(*id)
                            .is_some_and(|s| s.categories.contains(&req.category))
                    })
                    .cloned()
                    .collect();
                if !matched.is_empty() {
                    Ok(self.pick_least_used(&matched))
                } else {
                    Ok(self.pick_least_used(pool))
                }
            }
            AllocationStrategy::LeastUsed => Ok(self.pick_least_used(pool)),
            AllocationStrategy::MaxDistance => Ok(self.pick_max_distance(pool, prev_color)),
            AllocationStrategy::RoundRobin => {
                let idx = self.cursor % pool.len();
                self.cursor = self.cursor.wrapping_add(1);
                Ok(pool[idx].clone())
            }
            AllocationStrategy::DeterministicHash => {
                let hash = deterministic_fnv1a(self.policy.deterministic_seed, &req.track_id);
                let idx = (hash as usize) % pool.len();
                Ok(pool[idx].clone())
            }
        }
    }

    fn filter_adjacent(&self, ids: &[String], prev_color: Option<RgbColor>) -> Vec<String> {
        if !self.policy.avoid_adjacent_duplicate {
            return ids.to_vec();
        }
        let Some(prev) = prev_color else {
            return ids.to_vec();
        };
        ids.iter()
            .filter(|id| {
                self.spec.swatches.get(*id).is_some_and(|s| {
                    s.color.perceptual_distance(prev) + 1e-9 >= self.policy.min_neighbor_distance
                })
            })
            .cloned()
            .collect()
    }

    fn pick_least_used(&self, pool: &[String]) -> String {
        let mut best_id = pool[0].clone();
        let mut best_count = self.usage_counts.get(&best_id).copied().unwrap_or(0);
        for id in pool.iter().skip(1) {
            let count = self.usage_counts.get(id).copied().unwrap_or(0);
            if count < best_count {
                best_count = count;
                best_id = id.clone();
            }
        }
        best_id
    }

    fn pick_max_distance(&self, pool: &[String], prev_color: Option<RgbColor>) -> String {
        let Some(prev) = prev_color else {
            return self.pick_least_used(pool);
        };
        let mut best_id = pool[0].clone();
        let mut best_dist = -1.0f64;
        for id in pool {
            if let Some(swatch) = self.spec.swatches.get(id) {
                let dist = swatch.color.perceptual_distance(prev);
                if dist > best_dist {
                    best_dist = dist;
                    best_id = id.clone();
                }
            }
        }
        best_id
    }
}

pub fn deterministic_fnv1a(seed: u64, input: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64 ^ seed;
    for byte in input.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3_u64);
    }
    hash
}

fn ensure_non_empty(field: &str, value: &str) -> Result<(), PaletteError> {
    if value.trim().is_empty() {
        return Err(PaletteError::EmptyIdentifier(field.to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
