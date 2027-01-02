use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_LABEL_CHARS: usize = 64;
const MIN_HOTKEY_SLOT: u8 = 1;
const MAX_HOTKEY_SLOT: u8 = 9;
const MIN_CONTRAST_RATIO_AA: f64 = 4.5;
const MIN_CONTRAST_RATIO_LARGE: f64 = 3.0;

pub type TickPos = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerRgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl MarkerRgb {
    pub fn from_hex(hex: &str) -> Result<Self, MarkerRegionSpecError> {
        let trimmed = hex.trim();
        let digits =
            trimmed
                .strip_prefix('#')
                .ok_or_else(|| MarkerRegionSpecError::InvalidColorHex {
                    value: trimmed.to_string(),
                })?;
        if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(MarkerRegionSpecError::InvalidColorHex {
                value: trimmed.to_string(),
            });
        }
        let r = u8::from_str_radix(&digits[0..2], 16).map_err(|_| {
            MarkerRegionSpecError::InvalidColorHex {
                value: trimmed.to_string(),
            }
        })?;
        let g = u8::from_str_radix(&digits[2..4], 16).map_err(|_| {
            MarkerRegionSpecError::InvalidColorHex {
                value: trimmed.to_string(),
            }
        })?;
        let b = u8::from_str_radix(&digits[4..6], 16).map_err(|_| {
            MarkerRegionSpecError::InvalidColorHex {
                value: trimmed.to_string(),
            }
        })?;
        Ok(Self { r, g, b })
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn relative_luminance(self) -> f64 {
        fn channel_linear(c: u8) -> f64 {
            let srgb = f64::from(c) / 255.0;
            if srgb <= 0.04045 {
                srgb / 12.92
            } else {
                ((srgb + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel_linear(self.r)
            + 0.7152 * channel_linear(self.g)
            + 0.0722 * channel_linear(self.b)
    }

    pub fn contrast_ratio(self, other: Self) -> f64 {
        let l1 = self.relative_luminance();
        let l2 = other.relative_luminance();
        let (lighter, darker) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (lighter + 0.05) / (darker + 0.05)
    }

    pub fn preferred_ink(self) -> Self {
        let white = Self {
            r: 255,
            g: 255,
            b: 255,
        };
        let dark = Self {
            r: 18,
            g: 20,
            b: 24,
        };
        if self.contrast_ratio(white) >= self.contrast_ratio(dark) {
            white
        } else {
            dark
        }
    }

    pub fn blend_with(self, target: Self, alpha_percent: u8) -> Self {
        let clamped = u32::from(alpha_percent.min(100));
        let inv = 100 - clamped;
        let mix = |a: u8, b: u8| -> u8 {
            ((u32::from(a) * inv + u32::from(b) * clamped + 50) / 100) as u8
        };
        Self {
            r: mix(self.r, target.r),
            g: mix(self.g, target.g),
            b: mix(self.b, target.b),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MarkerColorToken {
    Crimson,
    Amber,
    Emerald,
    Teal,
    Cobalt,
    Violet,
    Magenta,
    Slate,
    Custom(MarkerRgb),
}

impl MarkerColorToken {
    pub fn rgb(self) -> MarkerRgb {
        match self {
            Self::Crimson => MarkerRgb {
                r: 220,
                g: 72,
                b: 88,
            },
            Self::Amber => MarkerRgb {
                r: 232,
                g: 162,
                b: 52,
            },
            Self::Emerald => MarkerRgb {
                r: 58,
                g: 196,
                b: 122,
            },
            Self::Teal => MarkerRgb {
                r: 46,
                g: 184,
                b: 184,
            },
            Self::Cobalt => MarkerRgb {
                r: 68,
                g: 138,
                b: 240,
            },
            Self::Violet => MarkerRgb {
                r: 152,
                g: 102,
                b: 236,
            },
            Self::Magenta => MarkerRgb {
                r: 218,
                g: 86,
                b: 178,
            },
            Self::Slate => MarkerRgb {
                r: 128,
                g: 140,
                b: 158,
            },
            Self::Custom(rgb) => rgb,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Crimson => "绯红",
            Self::Amber => "琥珀",
            Self::Emerald => "翠绿",
            Self::Teal => "青碧",
            Self::Cobalt => "钴蓝",
            Self::Violet => "堇紫",
            Self::Magenta => "洋红",
            Self::Slate => "石板灰",
            Self::Custom(_) => "自定义色",
        }
    }

    pub fn derived_tint(self, background: MarkerRgb) -> MarkerRgb {
        background.blend_with(self.rgb(), 22)
    }

    pub fn derived_selected_border(self) -> MarkerRgb {
        self.rgb().blend_with(
            MarkerRgb {
                r: 255,
                g: 255,
                b: 255,
            },
            30,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ColorRole {
    StructuralSection,
    CuePoint,
    TakeHighlight,
    RevisionNote,
    LoopAnchor,
    ExportBoundary,
}

impl ColorRole {
    pub fn default_token(self) -> MarkerColorToken {
        match self {
            Self::StructuralSection => MarkerColorToken::Cobalt,
            Self::CuePoint => MarkerColorToken::Amber,
            Self::TakeHighlight => MarkerColorToken::Emerald,
            Self::RevisionNote => MarkerColorToken::Crimson,
            Self::LoopAnchor => MarkerColorToken::Violet,
            Self::ExportBoundary => MarkerColorToken::Teal,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::StructuralSection => "结构段落",
            Self::CuePoint => "提示点",
            Self::TakeHighlight => "精选录音轨",
            Self::RevisionNote => "审校备注",
            Self::LoopAnchor => "循环锚点",
            Self::ExportBoundary => "导出边界",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MarkerKind {
    Cue,
    SectionStart,
    PunchPoint,
    TempoAnchor,
    LyricCue,
    ExportStart,
    ExportEnd,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineMarker {
    pub id: MarkerId,
    pub tick: TickPos,
    pub label: String,
    pub role: ColorRole,
    pub color: MarkerColorToken,
    pub kind: MarkerKind,
    pub pinned: bool,
    pub hotkey_slot: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineRegion {
    pub id: RegionId,
    pub start_tick: TickPos,
    pub end_tick: TickPos,
    pub label: String,
    pub role: ColorRole,
    pub color: MarkerColorToken,
    pub locked: bool,
    pub priority: u16,
    pub loop_default: bool,
    pub hotkey_slot: Option<u8>,
}

impl TimelineRegion {
    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn contains_tick(&self, tick: TickPos) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpDirection {
    Previous,
    Next,
    First,
    Last,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JumpTarget {
    Marker(MarkerId),
    RegionStart(RegionId),
    RegionEnd(RegionId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpFilter {
    pub roles: BTreeSet<ColorRole>,
    pub kinds: BTreeSet<MarkerKind>,
    pub color_tokens: BTreeSet<MarkerColorToken>,
    pub include_markers: bool,
    pub include_regions: bool,
    pub include_region_ends: bool,
    pub pinned_only: bool,
}

impl Default for JumpFilter {
    fn default() -> Self {
        Self {
            roles: BTreeSet::new(),
            kinds: BTreeSet::new(),
            color_tokens: BTreeSet::new(),
            include_markers: true,
            include_regions: true,
            include_region_ends: false,
            pinned_only: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JumpPolicy {
    pub wrap_around: bool,
    pub minimum_distance_ticks: u64,
    pub prefer_region_start_on_tie: bool,
    pub preroll_ticks: u64,
    pub quantize_grid_ticks: Option<u64>,
}

impl Default for JumpPolicy {
    fn default() -> Self {
        Self {
            wrap_around: true,
            minimum_distance_ticks: 1,
            prefer_region_start_on_tie: true,
            preroll_ticks: 0,
            quantize_grid_ticks: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpOutcome {
    pub target: JumpTarget,
    pub raw_tick: TickPos,
    pub landed_tick: TickPos,
    pub wrapped: bool,
    pub display_label: String,
    pub color_token: MarkerColorToken,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpIndexEntry {
    pub target: JumpTarget,
    pub tick: TickPos,
    pub label: String,
    pub role: ColorRole,
    pub color_token: MarkerColorToken,
    pub pinned: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopMode {
    Off,
    RegionLoop,
    MarkerSpanLoop,
    ManualRangeLoop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopAnchorSource {
    Region(RegionId),
    MarkerPair {
        start: MarkerId,
        end: MarkerId,
    },
    Manual {
        start_tick: TickPos,
        end_tick: TickPos,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopSnapPolicy {
    pub preroll_ticks: u64,
    pub postroll_ticks: u64,
    pub min_loop_ticks: u64,
    pub quantize_grid_ticks: Option<u64>,
    pub align_playhead_to_start: bool,
    pub cycle_adjacent_regions: bool,
}

impl Default for LoopSnapPolicy {
    fn default() -> Self {
        Self {
            preroll_ticks: 0,
            postroll_ticks: 0,
            min_loop_ticks: 1,
            quantize_grid_ticks: None,
            align_playhead_to_start: true,
            cycle_adjacent_regions: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopRange {
    pub start_tick: TickPos,
    pub end_tick: TickPos,
    pub effective_playhead_tick: TickPos,
    pub color_token: MarkerColorToken,
    pub label: String,
    pub source: LoopAnchorSource,
}

impl LoopRange {
    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopLocalizationPlan {
    pub mode: LoopMode,
    pub range: LoopRange,
    pub active_region_ids: Vec<RegionId>,
    pub contained_marker_ids: Vec<MarkerId>,
    pub requires_transport_restart: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopTransition {
    BeforeStartPreroll { remaining_ticks: u64 },
    Stay,
    WrapToStart { target_tick: TickPos },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColorAccessibilityReport {
    pub role: ColorRole,
    pub token: MarkerColorToken,
    pub contrast_with_background: f64,
    pub ink_contrast: f64,
    pub preferred_ink: MarkerRgb,
    pub meets_large_ui: bool,
    pub meets_aa_text: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorDistributionSummary {
    pub total_markers: usize,
    pub total_regions: usize,
    pub by_color: BTreeMap<MarkerColorToken, usize>,
    pub by_role: BTreeMap<ColorRole, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkerRegionSpecError {
    EmptyLabel,
    LabelTooLong {
        len: usize,
        max: usize,
    },
    InvalidColorHex {
        value: String,
    },
    InvalidRegionRange {
        start_tick: TickPos,
        end_tick: TickPos,
    },
    DuplicateMarkerId {
        id: u64,
    },
    DuplicateRegionId {
        id: u64,
    },
    MarkerNotFound {
        id: u64,
    },
    RegionNotFound {
        id: u64,
    },
    InvalidHotkeySlot {
        slot: u8,
    },
    HotkeyAlreadyBound {
        slot: u8,
    },
    NoJumpCandidate,
    InvalidLoopRange {
        start_tick: TickPos,
        end_tick: TickPos,
    },
    LoopTooShort {
        len: u64,
        min_len: u64,
    },
    NoContainingRegion {
        tick: TickPos,
    },
    InsufficientContrast {
        role: &'static str,
        ratio_hundredths: u32,
    },
}

impl fmt::Display for MarkerRegionSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLabel => write!(f, "标签不能为空"),
            Self::LabelTooLong { len, max } => {
                write!(f, "标签长度超出上限：当前 {len} 字符，最大 {max} 字符")
            }
            Self::InvalidColorHex { value } => {
                write!(f, "颜色十六进制格式无效：{value}")
            }
            Self::InvalidRegionRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "区间范围无效：结束刻 {end_tick} 必须大于起始刻 {start_tick}"
            ),
            Self::DuplicateMarkerId { id } => write!(f, "标记编号重复：{id}"),
            Self::DuplicateRegionId { id } => write!(f, "区间编号重复：{id}"),
            Self::MarkerNotFound { id } => write!(f, "未找到指定标记：{id}"),
            Self::RegionNotFound { id } => write!(f, "未找到指定区间：{id}"),
            Self::InvalidHotkeySlot { slot } => {
                write!(f, "快捷键槽位无效：{slot}，允许范围为 1 至 9")
            }
            Self::HotkeyAlreadyBound { slot } => {
                write!(f, "快捷键槽位已被占用：{slot}")
            }
            Self::NoJumpCandidate => write!(f, "当前过滤条件下没有可跳转目标"),
            Self::InvalidLoopRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "循环范围无效：结束刻 {end_tick} 必须大于起始刻 {start_tick}"
            ),
            Self::LoopTooShort { len, min_len } => {
                write!(f, "循环长度过短：当前 {len} 刻，最小要求 {min_len} 刻")
            }
            Self::NoContainingRegion { tick } => {
                write!(f, "当前位置刻 {tick} 未命中任何时间轴区间")
            }
            Self::InsufficientContrast {
                role,
                ratio_hundredths,
            } => write!(
                f,
                "角色配色对比度不足：{role}，当前对比度为 {}.{:02}:1",
                ratio_hundredths / 100,
                ratio_hundredths % 100
            ),
        }
    }
}

impl Error for MarkerRegionSpecError {}

#[derive(Debug, Clone)]
pub struct MarkerRegionColorSpecRegistry {
    markers: BTreeMap<MarkerId, TimelineMarker>,
    regions: BTreeMap<RegionId, TimelineRegion>,
    role_palette: BTreeMap<ColorRole, MarkerColorToken>,
    marker_hotkeys: BTreeMap<u8, MarkerId>,
    region_hotkeys: BTreeMap<u8, RegionId>,
    background_rgb: MarkerRgb,
    high_contrast_mode: bool,
}

impl Default for MarkerRegionColorSpecRegistry {
    fn default() -> Self {
        let mut role_palette = BTreeMap::new();
        for role in [
            ColorRole::StructuralSection,
            ColorRole::CuePoint,
            ColorRole::TakeHighlight,
            ColorRole::RevisionNote,
            ColorRole::LoopAnchor,
            ColorRole::ExportBoundary,
        ] {
            role_palette.insert(role, role.default_token());
        }
        Self {
            markers: BTreeMap::new(),
            regions: BTreeMap::new(),
            role_palette,
            marker_hotkeys: BTreeMap::new(),
            region_hotkeys: BTreeMap::new(),
            background_rgb: MarkerRgb {
                r: 24,
                g: 26,
                b: 32,
            },
            high_contrast_mode: false,
        }
    }
}

impl MarkerRegionColorSpecRegistry {
    pub fn new(background_rgb: MarkerRgb, high_contrast_mode: bool) -> Self {
        Self {
            background_rgb,
            high_contrast_mode,
            ..Self::default()
        }
    }

    pub fn set_high_contrast_mode(&mut self, enabled: bool) {
        self.high_contrast_mode = enabled;
    }

    pub fn background_rgb(&self) -> MarkerRgb {
        self.background_rgb
    }

    pub fn high_contrast_mode(&self) -> bool {
        self.high_contrast_mode
    }

    pub fn set_role_color(
        &mut self,
        role: ColorRole,
        token: MarkerColorToken,
    ) -> Result<(), MarkerRegionSpecError> {
        self.validate_contrast(role, token)?;
        self.role_palette.insert(role, token);
        Ok(())
    }

    pub fn role_color(&self, role: ColorRole) -> MarkerColorToken {
        self.role_palette
            .get(&role)
            .copied()
            .unwrap_or_else(|| role.default_token())
    }

    pub fn register_marker(&mut self, marker: TimelineMarker) -> Result<(), MarkerRegionSpecError> {
        validate_label(&marker.label)?;
        if self.markers.contains_key(&marker.id) {
            return Err(MarkerRegionSpecError::DuplicateMarkerId { id: marker.id.0 });
        }
        self.validate_contrast(marker.role, marker.color)?;
        if let Some(slot) = marker.hotkey_slot {
            validate_hotkey_slot(slot)?;
            if self.marker_hotkeys.contains_key(&slot) || self.region_hotkeys.contains_key(&slot) {
                return Err(MarkerRegionSpecError::HotkeyAlreadyBound { slot });
            }
            self.marker_hotkeys.insert(slot, marker.id);
        }
        self.markers.insert(marker.id, marker);
        Ok(())
    }

    pub fn register_region(&mut self, region: TimelineRegion) -> Result<(), MarkerRegionSpecError> {
        validate_label(&region.label)?;
        if region.end_tick <= region.start_tick {
            return Err(MarkerRegionSpecError::InvalidRegionRange {
                start_tick: region.start_tick,
                end_tick: region.end_tick,
            });
        }
        if self.regions.contains_key(&region.id) {
            return Err(MarkerRegionSpecError::DuplicateRegionId { id: region.id.0 });
        }
        self.validate_contrast(region.role, region.color)?;
        if let Some(slot) = region.hotkey_slot {
            validate_hotkey_slot(slot)?;
            if self.marker_hotkeys.contains_key(&slot) || self.region_hotkeys.contains_key(&slot) {
                return Err(MarkerRegionSpecError::HotkeyAlreadyBound { slot });
            }
            self.region_hotkeys.insert(slot, region.id);
        }
        self.regions.insert(region.id, region);
        Ok(())
    }

    pub fn remove_marker(&mut self, id: MarkerId) -> Result<TimelineMarker, MarkerRegionSpecError> {
        let removed = self
            .markers
            .remove(&id)
            .ok_or(MarkerRegionSpecError::MarkerNotFound { id: id.0 })?;
        if let Some(slot) = removed.hotkey_slot {
            self.marker_hotkeys.remove(&slot);
        }
        Ok(removed)
    }

    pub fn remove_region(&mut self, id: RegionId) -> Result<TimelineRegion, MarkerRegionSpecError> {
        let removed = self
            .regions
            .remove(&id)
            .ok_or(MarkerRegionSpecError::RegionNotFound { id: id.0 })?;
        if let Some(slot) = removed.hotkey_slot {
            self.region_hotkeys.remove(&slot);
        }
        Ok(removed)
    }

    pub fn recolor_marker(
        &mut self,
        id: MarkerId,
        token: MarkerColorToken,
    ) -> Result<(), MarkerRegionSpecError> {
        let role = self
            .markers
            .get(&id)
            .ok_or(MarkerRegionSpecError::MarkerNotFound { id: id.0 })?
            .role;
        self.validate_contrast(role, token)?;
        if let Some(marker) = self.markers.get_mut(&id) {
            marker.color = token;
        }
        Ok(())
    }

    pub fn recolor_region(
        &mut self,
        id: RegionId,
        token: MarkerColorToken,
    ) -> Result<(), MarkerRegionSpecError> {
        let role = self
            .regions
            .get(&id)
            .ok_or(MarkerRegionSpecError::RegionNotFound { id: id.0 })?
            .role;
        self.validate_contrast(role, token)?;
        if let Some(region) = self.regions.get_mut(&id) {
            region.color = token;
        }
        Ok(())
    }

    pub fn marker(&self, id: MarkerId) -> Option<&TimelineMarker> {
        self.markers.get(&id)
    }

    pub fn region(&self, id: RegionId) -> Option<&TimelineRegion> {
        self.regions.get(&id)
    }

    pub fn compute_region_lanes(&self) -> BTreeMap<RegionId, usize> {
        let mut sorted: Vec<&TimelineRegion> = self.regions.values().collect();
        sorted.sort_by_key(|r| (r.start_tick, r.end_tick, r.id.0));
        let mut lane_end_ticks: Vec<TickPos> = Vec::new();
        let mut assigned = BTreeMap::new();
        for region in sorted {
            let mut chosen_lane = None;
            for (lane_idx, end_tick) in lane_end_ticks.iter_mut().enumerate() {
                if *end_tick <= region.start_tick {
                    *end_tick = region.end_tick;
                    chosen_lane = Some(lane_idx);
                    break;
                }
            }
            let lane = match chosen_lane {
                Some(idx) => idx,
                None => {
                    lane_end_ticks.push(region.end_tick);
                    lane_end_ticks.len() - 1
                }
            };
            assigned.insert(region.id, lane);
        }
        assigned
    }

    pub fn audit_color_contrast(&self) -> Vec<ColorAccessibilityReport> {
        let mut reports = Vec::with_capacity(self.role_palette.len());
        for (&role, &token) in &self.role_palette {
            let rgb = token.rgb();
            let preferred_ink = rgb.preferred_ink();
            let contrast_with_background = rgb.contrast_ratio(self.background_rgb);
            let ink_contrast = rgb.contrast_ratio(preferred_ink);
            reports.push(ColorAccessibilityReport {
                role,
                token,
                contrast_with_background,
                ink_contrast,
                preferred_ink,
                meets_large_ui: contrast_with_background >= MIN_CONTRAST_RATIO_LARGE,
                meets_aa_text: ink_contrast >= MIN_CONTRAST_RATIO_AA,
            });
        }
        reports
    }

    pub fn summarize_color_distribution(&self) -> ColorDistributionSummary {
        let mut by_color: BTreeMap<MarkerColorToken, usize> = BTreeMap::new();
        let mut by_role: BTreeMap<ColorRole, usize> = BTreeMap::new();
        for marker in self.markers.values() {
            *by_color.entry(marker.color).or_insert(0) += 1;
            *by_role.entry(marker.role).or_insert(0) += 1;
        }
        for region in self.regions.values() {
            *by_color.entry(region.color).or_insert(0) += 1;
            *by_role.entry(region.role).or_insert(0) += 1;
        }
        ColorDistributionSummary {
            total_markers: self.markers.len(),
            total_regions: self.regions.len(),
            by_color,
            by_role,
        }
    }

    pub fn export_jump_index(&self) -> Vec<JumpIndexEntry> {
        let mut entries = Vec::with_capacity(self.markers.len() + self.regions.len());
        for marker in self.markers.values() {
            entries.push(JumpIndexEntry {
                target: JumpTarget::Marker(marker.id),
                tick: marker.tick,
                label: marker.label.clone(),
                role: marker.role,
                color_token: marker.color,
                pinned: marker.pinned,
            });
        }
        for region in self.regions.values() {
            entries.push(JumpIndexEntry {
                target: JumpTarget::RegionStart(region.id),
                tick: region.start_tick,
                label: region.label.clone(),
                role: region.role,
                color_token: region.color,
                pinned: region.loop_default,
            });
        }
        entries.sort_by_key(|e| {
            (
                e.tick,
                target_sort_rank(e.target, true),
                target_raw_id(e.target),
            )
        });
        entries
    }

    pub fn jump_from(
        &self,
        playhead_tick: TickPos,
        direction: JumpDirection,
        filter: &JumpFilter,
        policy: &JumpPolicy,
    ) -> Result<JumpOutcome, MarkerRegionSpecError> {
        let mut candidates = self.collect_jump_candidates(filter);
        if candidates.is_empty() {
            return Err(MarkerRegionSpecError::NoJumpCandidate);
        }
        candidates.sort_by_key(|c| {
            (
                c.tick,
                target_sort_rank(c.target, policy.prefer_region_start_on_tie),
                target_raw_id(c.target),
            )
        });
        let (selected, wrapped) = match direction {
            JumpDirection::First => (&candidates[0], false),
            JumpDirection::Last => (&candidates[candidates.len() - 1], false),
            JumpDirection::Next => {
                let threshold = playhead_tick.saturating_add(policy.minimum_distance_ticks);
                if let Some(found) = candidates.iter().find(|c| c.tick >= threshold) {
                    (found, false)
                } else if policy.wrap_around {
                    (&candidates[0], true)
                } else {
                    return Err(MarkerRegionSpecError::NoJumpCandidate);
                }
            }
            JumpDirection::Previous => {
                let threshold = playhead_tick.saturating_sub(policy.minimum_distance_ticks);
                if let Some(found) = candidates
                    .iter()
                    .rev()
                    .find(|c| c.tick <= threshold && c.tick < playhead_tick)
                {
                    (found, false)
                } else if policy.wrap_around {
                    (&candidates[candidates.len() - 1], true)
                } else {
                    return Err(MarkerRegionSpecError::NoJumpCandidate);
                }
            }
        };
        let landed_tick = apply_jump_landing(
            selected.tick,
            policy.preroll_ticks,
            policy.quantize_grid_ticks,
        );
        Ok(JumpOutcome {
            target: selected.target,
            raw_tick: selected.tick,
            landed_tick,
            wrapped,
            display_label: selected.label.clone(),
            color_token: selected.color_token,
        })
    }

    pub fn jump_by_hotkey(
        &self,
        slot: u8,
        policy: &JumpPolicy,
    ) -> Result<JumpOutcome, MarkerRegionSpecError> {
        validate_hotkey_slot(slot)?;
        if let Some(&marker_id) = self.marker_hotkeys.get(&slot) {
            return self.jump_by_marker_id(marker_id, policy);
        }
        if let Some(&region_id) = self.region_hotkeys.get(&slot) {
            return self.jump_by_region_id(region_id, false, policy);
        }
        Err(MarkerRegionSpecError::NoJumpCandidate)
    }

    pub fn jump_by_marker_id(
        &self,
        id: MarkerId,
        policy: &JumpPolicy,
    ) -> Result<JumpOutcome, MarkerRegionSpecError> {
        let marker = self
            .markers
            .get(&id)
            .ok_or(MarkerRegionSpecError::MarkerNotFound { id: id.0 })?;
        let landed_tick = apply_jump_landing(
            marker.tick,
            policy.preroll_ticks,
            policy.quantize_grid_ticks,
        );
        Ok(JumpOutcome {
            target: JumpTarget::Marker(marker.id),
            raw_tick: marker.tick,
            landed_tick,
            wrapped: false,
            display_label: marker.label.clone(),
            color_token: marker.color,
        })
    }

    pub fn jump_by_region_id(
        &self,
        id: RegionId,
        jump_to_end: bool,
        policy: &JumpPolicy,
    ) -> Result<JumpOutcome, MarkerRegionSpecError> {
        let region = self
            .regions
            .get(&id)
            .ok_or(MarkerRegionSpecError::RegionNotFound { id: id.0 })?;
        let raw_tick = if jump_to_end {
            region.end_tick
        } else {
            region.start_tick
        };
        let target = if jump_to_end {
            JumpTarget::RegionEnd(region.id)
        } else {
            JumpTarget::RegionStart(region.id)
        };
        let landed_tick =
            apply_jump_landing(raw_tick, policy.preroll_ticks, policy.quantize_grid_ticks);
        Ok(JumpOutcome {
            target,
            raw_tick,
            landed_tick,
            wrapped: false,
            display_label: region.label.clone(),
            color_token: region.color,
        })
    }

    pub fn localize_loop_from_region(
        &self,
        region_id: RegionId,
        policy: &LoopSnapPolicy,
    ) -> Result<LoopLocalizationPlan, MarkerRegionSpecError> {
        let region = self
            .regions
            .get(&region_id)
            .ok_or(MarkerRegionSpecError::RegionNotFound { id: region_id.0 })?;
        let (start_tick, end_tick) = apply_loop_quantize(
            region.start_tick,
            region.end_tick,
            policy.quantize_grid_ticks,
            policy.min_loop_ticks,
        )?;
        let effective_playhead_tick = if policy.align_playhead_to_start {
            start_tick.saturating_sub(policy.preroll_ticks)
        } else {
            start_tick
        };
        let range = LoopRange {
            start_tick,
            end_tick,
            effective_playhead_tick,
            color_token: region.color,
            label: region.label.clone(),
            source: LoopAnchorSource::Region(region.id),
        };
        Ok(self.build_loop_plan(LoopMode::RegionLoop, range, policy))
    }

    pub fn localize_loop_between_markers(
        &self,
        first_id: MarkerId,
        second_id: MarkerId,
        policy: &LoopSnapPolicy,
    ) -> Result<LoopLocalizationPlan, MarkerRegionSpecError> {
        let first = self
            .markers
            .get(&first_id)
            .ok_or(MarkerRegionSpecError::MarkerNotFound { id: first_id.0 })?;
        let second = self
            .markers
            .get(&second_id)
            .ok_or(MarkerRegionSpecError::MarkerNotFound { id: second_id.0 })?;
        let (start_marker, end_marker) = if first.tick <= second.tick {
            (first, second)
        } else {
            (second, first)
        };
        let (start_tick, end_tick) = apply_loop_quantize(
            start_marker.tick,
            end_marker.tick,
            policy.quantize_grid_ticks,
            policy.min_loop_ticks,
        )?;
        let effective_playhead_tick = if policy.align_playhead_to_start {
            start_tick.saturating_sub(policy.preroll_ticks)
        } else {
            start_tick
        };
        let range = LoopRange {
            start_tick,
            end_tick,
            effective_playhead_tick,
            color_token: start_marker.color,
            label: format!("{} 至 {}", start_marker.label, end_marker.label),
            source: LoopAnchorSource::MarkerPair {
                start: start_marker.id,
                end: end_marker.id,
            },
        };
        Ok(self.build_loop_plan(LoopMode::MarkerSpanLoop, range, policy))
    }

    pub fn localize_loop_containing_tick(
        &self,
        tick: TickPos,
        policy: &LoopSnapPolicy,
    ) -> Result<LoopLocalizationPlan, MarkerRegionSpecError> {
        let chosen = self
            .regions
            .values()
            .filter(|r| r.contains_tick(tick))
            .min_by_key(|r| (u16::MAX - r.priority, r.duration_ticks(), r.id.0))
            .ok_or(MarkerRegionSpecError::NoContainingRegion { tick })?;
        self.localize_loop_from_region(chosen.id, policy)
    }

    pub fn step_loop_region(
        &self,
        current_region_id: RegionId,
        direction: JumpDirection,
        policy: &LoopSnapPolicy,
    ) -> Result<LoopLocalizationPlan, MarkerRegionSpecError> {
        if !self.regions.contains_key(&current_region_id) {
            return Err(MarkerRegionSpecError::RegionNotFound {
                id: current_region_id.0,
            });
        }
        let mut ordered: Vec<&TimelineRegion> = self.regions.values().collect();
        ordered.sort_by_key(|r| (r.start_tick, r.end_tick, r.id.0));
        let idx = ordered
            .iter()
            .position(|r| r.id == current_region_id)
            .ok_or(MarkerRegionSpecError::RegionNotFound {
                id: current_region_id.0,
            })?;
        let target_idx = match direction {
            JumpDirection::First => 0,
            JumpDirection::Last => ordered.len() - 1,
            JumpDirection::Next => {
                if idx + 1 < ordered.len() {
                    idx + 1
                } else if policy.cycle_adjacent_regions {
                    0
                } else {
                    return Err(MarkerRegionSpecError::NoJumpCandidate);
                }
            }
            JumpDirection::Previous => {
                if idx > 0 {
                    idx - 1
                } else if policy.cycle_adjacent_regions {
                    ordered.len() - 1
                } else {
                    return Err(MarkerRegionSpecError::NoJumpCandidate);
                }
            }
        };
        let target_id = ordered[target_idx].id;
        self.localize_loop_from_region(target_id, policy)
    }

    pub fn evaluate_loop_transition(
        current_tick: TickPos,
        range: &LoopRange,
        postroll_ticks: u64,
    ) -> LoopTransition {
        if current_tick < range.start_tick {
            LoopTransition::BeforeStartPreroll {
                remaining_ticks: range.start_tick - current_tick,
            }
        } else if current_tick >= range.end_tick.saturating_add(postroll_ticks) {
            LoopTransition::WrapToStart {
                target_tick: range.start_tick,
            }
        } else {
            LoopTransition::Stay
        }
    }

    fn build_loop_plan(
        &self,
        mode: LoopMode,
        range: LoopRange,
        policy: &LoopSnapPolicy,
    ) -> LoopLocalizationPlan {
        let mut active_region_ids: Vec<RegionId> = self
            .regions
            .values()
            .filter(|r| r.start_tick < range.end_tick && r.end_tick > range.start_tick)
            .map(|r| r.id)
            .collect();
        active_region_ids.sort();
        let mut contained_marker_ids: Vec<MarkerId> = self
            .markers
            .values()
            .filter(|m| m.tick >= range.start_tick && m.tick <= range.end_tick)
            .map(|m| m.id)
            .collect();
        contained_marker_ids.sort();
        LoopLocalizationPlan {
            mode,
            range,
            active_region_ids,
            contained_marker_ids,
            requires_transport_restart: policy.align_playhead_to_start,
        }
    }

    fn collect_jump_candidates(&self, filter: &JumpFilter) -> Vec<JumpIndexEntry> {
        let mut entries = Vec::new();
        if filter.include_markers {
            for marker in self.markers.values() {
                if filter.pinned_only && !marker.pinned {
                    continue;
                }
                if !filter.roles.is_empty() && !filter.roles.contains(&marker.role) {
                    continue;
                }
                if !filter.kinds.is_empty() && !filter.kinds.contains(&marker.kind) {
                    continue;
                }
                if !filter.color_tokens.is_empty() && !filter.color_tokens.contains(&marker.color) {
                    continue;
                }
                entries.push(JumpIndexEntry {
                    target: JumpTarget::Marker(marker.id),
                    tick: marker.tick,
                    label: marker.label.clone(),
                    role: marker.role,
                    color_token: marker.color,
                    pinned: marker.pinned,
                });
            }
        }
        if filter.include_regions {
            for region in self.regions.values() {
                if filter.pinned_only && !region.loop_default {
                    continue;
                }
                if !filter.roles.is_empty() && !filter.roles.contains(&region.role) {
                    continue;
                }
                if !filter.color_tokens.is_empty() && !filter.color_tokens.contains(&region.color) {
                    continue;
                }
                entries.push(JumpIndexEntry {
                    target: JumpTarget::RegionStart(region.id),
                    tick: region.start_tick,
                    label: region.label.clone(),
                    role: region.role,
                    color_token: region.color,
                    pinned: region.loop_default,
                });
                if filter.include_region_ends {
                    entries.push(JumpIndexEntry {
                        target: JumpTarget::RegionEnd(region.id),
                        tick: region.end_tick,
                        label: format!("{}（结束）", region.label),
                        role: region.role,
                        color_token: region.color,
                        pinned: region.loop_default,
                    });
                }
            }
        }
        entries
    }

    fn validate_contrast(
        &self,
        role: ColorRole,
        token: MarkerColorToken,
    ) -> Result<(), MarkerRegionSpecError> {
        if !self.high_contrast_mode {
            return Ok(());
        }
        let ratio = token.rgb().contrast_ratio(self.background_rgb);
        if ratio < MIN_CONTRAST_RATIO_AA {
            let ratio_hundredths = (ratio * 100.0).round() as u32;
            return Err(MarkerRegionSpecError::InsufficientContrast {
                role: role.display_name(),
                ratio_hundredths,
            });
        }
        Ok(())
    }
}

pub fn snap_tick_to_grid(tick: TickPos, grid_ticks: Option<u64>) -> TickPos {
    match grid_ticks {
        Some(grid) if grid > 0 => {
            let rem = tick % grid;
            if rem * 2 >= grid {
                tick.saturating_add(grid - rem)
            } else {
                tick.saturating_sub(rem)
            }
        }
        _ => tick,
    }
}

fn apply_jump_landing(
    raw_tick: TickPos,
    preroll_ticks: u64,
    quantize_grid_ticks: Option<u64>,
) -> TickPos {
    let snapped = snap_tick_to_grid(raw_tick, quantize_grid_ticks);
    snapped.saturating_sub(preroll_ticks)
}

fn apply_loop_quantize(
    raw_start: TickPos,
    raw_end: TickPos,
    quantize_grid_ticks: Option<u64>,
    min_loop_ticks: u64,
) -> Result<(TickPos, TickPos), MarkerRegionSpecError> {
    let start_tick = snap_tick_to_grid(raw_start, quantize_grid_ticks);
    let end_tick = snap_tick_to_grid(raw_end, quantize_grid_ticks);
    if end_tick <= start_tick {
        return Err(MarkerRegionSpecError::InvalidLoopRange {
            start_tick,
            end_tick,
        });
    }
    let len = end_tick - start_tick;
    if len < min_loop_ticks {
        return Err(MarkerRegionSpecError::LoopTooShort {
            len,
            min_len: min_loop_ticks,
        });
    }
    Ok((start_tick, end_tick))
}

fn validate_label(label: &str) -> Result<(), MarkerRegionSpecError> {
    let trimmed = label.trim();
    if trimmed.is_empty() {
        return Err(MarkerRegionSpecError::EmptyLabel);
    }
    let len = trimmed.chars().count();
    if len > MAX_LABEL_CHARS {
        return Err(MarkerRegionSpecError::LabelTooLong {
            len,
            max: MAX_LABEL_CHARS,
        });
    }
    Ok(())
}

fn validate_hotkey_slot(slot: u8) -> Result<(), MarkerRegionSpecError> {
    if !(MIN_HOTKEY_SLOT..=MAX_HOTKEY_SLOT).contains(&slot) {
        return Err(MarkerRegionSpecError::InvalidHotkeySlot { slot });
    }
    Ok(())
}

fn target_sort_rank(target: JumpTarget, prefer_region_start_on_tie: bool) -> u8 {
    match target {
        JumpTarget::RegionStart(_) if prefer_region_start_on_tie => 0,
        JumpTarget::Marker(_) => 1,
        JumpTarget::RegionStart(_) => 2,
        JumpTarget::RegionEnd(_) => 3,
    }
}

fn target_raw_id(target: JumpTarget) -> u64 {
    match target {
        JumpTarget::Marker(id) => id.0,
        JumpTarget::RegionStart(id) | JumpTarget::RegionEnd(id) => id.0,
    }
}

#[cfg(test)]
mod tests;
