use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MAX_MARKERS: usize = 4_096;
const MAX_REGIONS: usize = 1_024;
const MAX_NAV_HISTORY: usize = 256;
const MAX_NAME_LEN: usize = 128;
const MAX_NOTE_LEN: usize = 512;
const MIN_HOTKEY_SLOT: u8 = 1;
const MAX_HOTKEY_SLOT: u8 = 9;
const SCHEMA_VERSION: u32 = 1;

const BUILTIN_COLOR_TAGS: [RegionColorTag; 8] = [
    RegionColorTag::Crimson,
    RegionColorTag::Amber,
    RegionColorTag::Emerald,
    RegionColorTag::Cyan,
    RegionColorTag::Cobalt,
    RegionColorTag::Violet,
    RegionColorTag::Magenta,
    RegionColorTag::Slate,
];

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct MarkerId(pub u64);

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct RegionId(pub u64);

#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum MarkerKind {
    #[default]
    Rehearsal,
    Cue,
    TempoHint,
    PunchReference,
    SectionBoundary,
    Custom,
}

impl MarkerKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Rehearsal => "排练记号",
            Self::Cue => "提示点",
            Self::TempoHint => "速度参考",
            Self::PunchReference => "穿插录音参考",
            Self::SectionBoundary => "段落边界",
            Self::Custom => "自定义记号",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum RegionColorTag {
    Crimson,
    Amber,
    Emerald,
    Cyan,
    #[default]
    Cobalt,
    Violet,
    Magenta,
    Slate,
}

impl RegionColorTag {
    pub fn all() -> &'static [RegionColorTag] {
        &BUILTIN_COLOR_TAGS
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Crimson => "绯红",
            Self::Amber => "琥珀",
            Self::Emerald => "翠绿",
            Self::Cyan => "青碧",
            Self::Cobalt => "钴蓝",
            Self::Violet => "紫罗兰",
            Self::Magenta => "洋红",
            Self::Slate => "石板灰",
        }
    }

    pub fn token_key(self) -> &'static str {
        match self {
            Self::Crimson => "region.crimson",
            Self::Amber => "region.amber",
            Self::Emerald => "region.emerald",
            Self::Cyan => "region.cyan",
            Self::Cobalt => "region.cobalt",
            Self::Violet => "region.violet",
            Self::Magenta => "region.magenta",
            Self::Slate => "region.slate",
        }
    }

    pub fn sort_rank(self) -> u8 {
        match self {
            Self::Crimson => 0,
            Self::Amber => 1,
            Self::Emerald => 2,
            Self::Cyan => 3,
            Self::Cobalt => 4,
            Self::Violet => 5,
            Self::Magenta => 6,
            Self::Slate => 7,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RehearsalMarker {
    pub id: MarkerId,
    pub tick: u64,
    pub name: String,
    pub note: String,
    pub kind: MarkerKind,
    pub hotkey_slot: Option<u8>,
    pub locked: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SectionRegion {
    pub id: RegionId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub name: String,
    pub color_tag: RegionColorTag,
    pub loop_enabled: bool,
    pub locked: bool,
}

impl SectionRegion {
    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn contains_tick(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }

    pub fn overlaps(&self, start_tick: u64, end_tick: u64) -> bool {
        self.start_tick < end_tick && start_tick < self.end_tick
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NavTarget {
    Tick(u64),
    Marker(MarkerId),
    RegionStart(RegionId),
    RegionEnd(RegionId),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NavEntry {
    pub tick: u64,
    pub target: NavTarget,
    pub label_zh: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MarkerFilter {
    pub kind: Option<MarkerKind>,
    pub text: Option<String>,
    pub include_locked: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MarkerRegionSummary {
    pub marker_count: usize,
    pub locked_marker_count: usize,
    pub region_count: usize,
    pub locked_region_count: usize,
    pub looped_region_count: usize,
    pub total_region_ticks: u64,
    pub first_tick: Option<u64>,
    pub last_tick: Option<u64>,
    pub color_counts: BTreeMap<RegionColorTag, usize>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MarkerRegionError {
    EmptyName,
    NameTooLong { max: usize },
    NoteTooLong { max: usize },
    InvalidHotkeySlot(u8),
    HotkeySlotConflict(u8),
    DuplicateMarkerId(u64),
    MarkerNotFound(u64),
    MarkerLocked(u64),
    MarkerCapacityExceeded { max: usize },
    DuplicateRegionId(u64),
    RegionNotFound(u64),
    RegionLocked(u64),
    RegionCapacityExceeded { max: usize },
    InvalidRegionRange { start: u64, end: u64 },
    RegionOverlap { existing: u64, start: u64, end: u64 },
    EmptyHistoryBack,
    EmptyHistoryForward,
    TickUnderflow,
    TickOverflow,
}

impl fmt::Display for MarkerRegionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "名称不能为空"),
            Self::NameTooLong { max } => write!(f, "名称长度超过上限（{max} 字符）"),
            Self::NoteTooLong { max } => write!(f, "备注长度超过上限（{max} 字符）"),
            Self::InvalidHotkeySlot(slot) => {
                write!(f, "快捷键槽位无效：{slot}（允许范围 1 至 9）")
            }
            Self::HotkeySlotConflict(slot) => {
                write!(f, "快捷键槽位 {slot} 已被其他排练记号占用")
            }
            Self::DuplicateMarkerId(id) => write!(f, "排练记号编号已存在：{id}"),
            Self::MarkerNotFound(id) => write!(f, "找不到指定的排练记号：{id}"),
            Self::MarkerLocked(id) => write!(f, "排练记号已锁定，无法修改或删除：{id}"),
            Self::MarkerCapacityExceeded { max } => {
                write!(f, "排练记号数量已达上限（{max}）")
            }
            Self::DuplicateRegionId(id) => write!(f, "分段区间编号已存在：{id}"),
            Self::RegionNotFound(id) => write!(f, "找不到指定的分段区间：{id}"),
            Self::RegionLocked(id) => write!(f, "分段区间已锁定，无法修改或删除：{id}"),
            Self::RegionCapacityExceeded { max } => {
                write!(f, "分段区间数量已达上限（{max}）")
            }
            Self::InvalidRegionRange { start, end } => {
                write!(f, "分段区间起止位置无效：起点 {start} 必须小于终点 {end}")
            }
            Self::RegionOverlap {
                existing,
                start,
                end,
            } => write!(f, "分段区间与既有区间 {existing} 重叠（{start}..{end}）"),
            Self::EmptyHistoryBack => write!(f, "跳转历史已到达起点，无法后退"),
            Self::EmptyHistoryForward => write!(f, "跳转历史已到达末尾，无法前进"),
            Self::TickUnderflow => write!(f, "时间位置发生负向溢出"),
            Self::TickOverflow => write!(f, "时间位置发生正向溢出"),
        }
    }
}

impl Error for MarkerRegionError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TimelineMarkerRegionNav {
    markers: BTreeMap<MarkerId, RehearsalMarker>,
    regions: BTreeMap<RegionId, SectionRegion>,
    history: Vec<NavEntry>,
    history_cursor: Option<usize>,
    max_history: usize,
    allow_region_overlap: bool,
    next_marker_seq: u64,
    next_region_seq: u64,
}

impl Default for TimelineMarkerRegionNav {
    fn default() -> Self {
        Self::new()
    }
}

impl TimelineMarkerRegionNav {
    pub fn new() -> Self {
        Self {
            markers: BTreeMap::new(),
            regions: BTreeMap::new(),
            history: Vec::new(),
            history_cursor: None,
            max_history: MAX_NAV_HISTORY,
            allow_region_overlap: false,
            next_marker_seq: 1,
            next_region_seq: 1,
        }
    }

    pub fn with_options(max_history: usize, allow_region_overlap: bool) -> Self {
        let clamped_history = if max_history == 0 {
            MAX_NAV_HISTORY
        } else {
            max_history.min(MAX_NAV_HISTORY)
        };
        Self {
            markers: BTreeMap::new(),
            regions: BTreeMap::new(),
            history: Vec::new(),
            history_cursor: None,
            max_history: clamped_history,
            allow_region_overlap,
            next_marker_seq: 1,
            next_region_seq: 1,
        }
    }

    pub fn schema_version(&self) -> u32 {
        SCHEMA_VERSION
    }

    pub fn max_history(&self) -> usize {
        self.max_history
    }

    pub fn allow_region_overlap(&self) -> bool {
        self.allow_region_overlap
    }

    pub fn add_marker(
        &mut self,
        tick: u64,
        name: String,
        note: String,
        kind: MarkerKind,
        hotkey_slot: Option<u8>,
    ) -> Result<MarkerId, MarkerRegionError> {
        let id = MarkerId(self.next_marker_seq);
        let marker = RehearsalMarker {
            id,
            tick,
            name,
            note,
            kind,
            hotkey_slot,
            locked: false,
        };
        self.insert_marker(marker)?;
        Ok(id)
    }

    pub fn insert_marker(&mut self, marker: RehearsalMarker) -> Result<(), MarkerRegionError> {
        if self.markers.len() >= MAX_MARKERS {
            return Err(MarkerRegionError::MarkerCapacityExceeded { max: MAX_MARKERS });
        }
        if self.markers.contains_key(&marker.id) {
            return Err(MarkerRegionError::DuplicateMarkerId(marker.id.0));
        }
        validate_name(&marker.name)?;
        validate_note(&marker.note)?;
        if let Some(slot) = marker.hotkey_slot {
            self.validate_hotkey_available(slot, None)?;
        }
        let next_candidate = marker.id.0.saturating_add(1);
        if next_candidate > self.next_marker_seq {
            self.next_marker_seq = next_candidate;
        }
        self.markers.insert(marker.id, marker);
        Ok(())
    }

    pub fn get_marker(&self, id: MarkerId) -> Option<&RehearsalMarker> {
        self.markers.get(&id)
    }

    pub fn update_marker_tick(
        &mut self,
        id: MarkerId,
        new_tick: u64,
    ) -> Result<(), MarkerRegionError> {
        let marker = self
            .markers
            .get_mut(&id)
            .ok_or(MarkerRegionError::MarkerNotFound(id.0))?;
        if marker.locked {
            return Err(MarkerRegionError::MarkerLocked(id.0));
        }
        marker.tick = new_tick;
        Ok(())
    }

    pub fn rename_marker(
        &mut self,
        id: MarkerId,
        name: String,
        note: String,
    ) -> Result<(), MarkerRegionError> {
        validate_name(&name)?;
        validate_note(&note)?;
        let marker = self
            .markers
            .get_mut(&id)
            .ok_or(MarkerRegionError::MarkerNotFound(id.0))?;
        if marker.locked {
            return Err(MarkerRegionError::MarkerLocked(id.0));
        }
        marker.name = name;
        marker.note = note;
        Ok(())
    }

    pub fn assign_hotkey(
        &mut self,
        id: MarkerId,
        hotkey_slot: Option<u8>,
    ) -> Result<(), MarkerRegionError> {
        let is_locked = self
            .markers
            .get(&id)
            .ok_or(MarkerRegionError::MarkerNotFound(id.0))?
            .locked;
        if is_locked {
            return Err(MarkerRegionError::MarkerLocked(id.0));
        }
        if let Some(slot) = hotkey_slot {
            self.validate_hotkey_available(slot, Some(id))?;
        }
        if let Some(marker) = self.markers.get_mut(&id) {
            marker.hotkey_slot = hotkey_slot;
        }
        Ok(())
    }

    pub fn set_marker_locked(
        &mut self,
        id: MarkerId,
        locked: bool,
    ) -> Result<(), MarkerRegionError> {
        let marker = self
            .markers
            .get_mut(&id)
            .ok_or(MarkerRegionError::MarkerNotFound(id.0))?;
        marker.locked = locked;
        Ok(())
    }

    pub fn remove_marker(&mut self, id: MarkerId) -> Result<RehearsalMarker, MarkerRegionError> {
        let is_locked = self
            .markers
            .get(&id)
            .ok_or(MarkerRegionError::MarkerNotFound(id.0))?
            .locked;
        if is_locked {
            return Err(MarkerRegionError::MarkerLocked(id.0));
        }
        self.markers
            .remove(&id)
            .ok_or(MarkerRegionError::MarkerNotFound(id.0))
    }

    pub fn marker_by_hotkey(&self, slot: u8) -> Option<&RehearsalMarker> {
        if !(MIN_HOTKEY_SLOT..=MAX_HOTKEY_SLOT).contains(&slot) {
            return None;
        }
        self.markers
            .values()
            .find(|marker| marker.hotkey_slot == Some(slot))
    }

    pub fn markers_ordered(&self) -> Vec<&RehearsalMarker> {
        let mut items: Vec<&RehearsalMarker> = self.markers.values().collect();
        items.sort_by_key(|marker| (marker.tick, marker.id));
        items
    }

    pub fn markers_in_range(&self, start_tick: u64, end_tick: u64) -> Vec<&RehearsalMarker> {
        if start_tick >= end_tick {
            return Vec::new();
        }
        let mut items: Vec<&RehearsalMarker> = self
            .markers
            .values()
            .filter(|marker| marker.tick >= start_tick && marker.tick < end_tick)
            .collect();
        items.sort_by_key(|marker| (marker.tick, marker.id));
        items
    }

    pub fn filter_markers(&self, filter: &MarkerFilter) -> Vec<&RehearsalMarker> {
        let needle = filter
            .text
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase);
        let mut items: Vec<&RehearsalMarker> = self
            .markers
            .values()
            .filter(|marker| {
                if !filter.include_locked && marker.locked {
                    return false;
                }
                if let Some(kind) = filter.kind
                    && marker.kind != kind
                {
                    return false;
                }
                if let Some(ref q) = needle {
                    let hit_name = marker.name.to_lowercase().contains(q);
                    let hit_note = marker.note.to_lowercase().contains(q);
                    if !hit_name && !hit_note {
                        return false;
                    }
                }
                true
            })
            .collect();
        items.sort_by_key(|marker| (marker.tick, marker.id));
        items
    }

    pub fn add_region(
        &mut self,
        start_tick: u64,
        end_tick: u64,
        name: String,
        color_tag: RegionColorTag,
        loop_enabled: bool,
    ) -> Result<RegionId, MarkerRegionError> {
        let id = RegionId(self.next_region_seq);
        let region = SectionRegion {
            id,
            start_tick,
            end_tick,
            name,
            color_tag,
            loop_enabled,
            locked: false,
        };
        self.insert_region(region)?;
        Ok(id)
    }

    pub fn insert_region(&mut self, region: SectionRegion) -> Result<(), MarkerRegionError> {
        if self.regions.len() >= MAX_REGIONS {
            return Err(MarkerRegionError::RegionCapacityExceeded { max: MAX_REGIONS });
        }
        if self.regions.contains_key(&region.id) {
            return Err(MarkerRegionError::DuplicateRegionId(region.id.0));
        }
        validate_name(&region.name)?;
        validate_region_range(region.start_tick, region.end_tick)?;
        if !self.allow_region_overlap {
            self.check_region_overlap(region.start_tick, region.end_tick, None)?;
        }
        let next_candidate = region.id.0.saturating_add(1);
        if next_candidate > self.next_region_seq {
            self.next_region_seq = next_candidate;
        }
        self.regions.insert(region.id, region);
        Ok(())
    }

    pub fn get_region(&self, id: RegionId) -> Option<&SectionRegion> {
        self.regions.get(&id)
    }

    pub fn update_region_range(
        &mut self,
        id: RegionId,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<(), MarkerRegionError> {
        validate_region_range(start_tick, end_tick)?;
        let is_locked = self
            .regions
            .get(&id)
            .ok_or(MarkerRegionError::RegionNotFound(id.0))?
            .locked;
        if is_locked {
            return Err(MarkerRegionError::RegionLocked(id.0));
        }
        if !self.allow_region_overlap {
            self.check_region_overlap(start_tick, end_tick, Some(id))?;
        }
        if let Some(region) = self.regions.get_mut(&id) {
            region.start_tick = start_tick;
            region.end_tick = end_tick;
        }
        Ok(())
    }

    pub fn update_region_color(
        &mut self,
        id: RegionId,
        color_tag: RegionColorTag,
    ) -> Result<(), MarkerRegionError> {
        let region = self
            .regions
            .get_mut(&id)
            .ok_or(MarkerRegionError::RegionNotFound(id.0))?;
        if region.locked {
            return Err(MarkerRegionError::RegionLocked(id.0));
        }
        region.color_tag = color_tag;
        Ok(())
    }

    pub fn rename_region(&mut self, id: RegionId, name: String) -> Result<(), MarkerRegionError> {
        validate_name(&name)?;
        let region = self
            .regions
            .get_mut(&id)
            .ok_or(MarkerRegionError::RegionNotFound(id.0))?;
        if region.locked {
            return Err(MarkerRegionError::RegionLocked(id.0));
        }
        region.name = name;
        Ok(())
    }

    pub fn set_region_loop(
        &mut self,
        id: RegionId,
        loop_enabled: bool,
    ) -> Result<(), MarkerRegionError> {
        let region = self
            .regions
            .get_mut(&id)
            .ok_or(MarkerRegionError::RegionNotFound(id.0))?;
        if region.locked {
            return Err(MarkerRegionError::RegionLocked(id.0));
        }
        region.loop_enabled = loop_enabled;
        Ok(())
    }

    pub fn set_region_locked(
        &mut self,
        id: RegionId,
        locked: bool,
    ) -> Result<(), MarkerRegionError> {
        let region = self
            .regions
            .get_mut(&id)
            .ok_or(MarkerRegionError::RegionNotFound(id.0))?;
        region.locked = locked;
        Ok(())
    }

    pub fn remove_region(&mut self, id: RegionId) -> Result<SectionRegion, MarkerRegionError> {
        let is_locked = self
            .regions
            .get(&id)
            .ok_or(MarkerRegionError::RegionNotFound(id.0))?
            .locked;
        if is_locked {
            return Err(MarkerRegionError::RegionLocked(id.0));
        }
        self.regions
            .remove(&id)
            .ok_or(MarkerRegionError::RegionNotFound(id.0))
    }

    pub fn regions_ordered(&self) -> Vec<&SectionRegion> {
        let mut items: Vec<&SectionRegion> = self.regions.values().collect();
        items.sort_by_key(|region| (region.start_tick, region.end_tick, region.id));
        items
    }

    pub fn region_at_tick(&self, tick: u64) -> Vec<&SectionRegion> {
        let mut items: Vec<&SectionRegion> = self
            .regions
            .values()
            .filter(|region| region.contains_tick(tick))
            .collect();
        items.sort_by_key(|region| (region.start_tick, region.end_tick, region.id));
        items
    }

    pub fn regions_overlapping(&self, start_tick: u64, end_tick: u64) -> Vec<&SectionRegion> {
        if start_tick >= end_tick {
            return Vec::new();
        }
        let mut items: Vec<&SectionRegion> = self
            .regions
            .values()
            .filter(|region| region.overlaps(start_tick, end_tick))
            .collect();
        items.sort_by_key(|region| (region.start_tick, region.end_tick, region.id));
        items
    }

    pub fn regions_by_color(&self, color_tag: RegionColorTag) -> Vec<&SectionRegion> {
        let mut items: Vec<&SectionRegion> = self
            .regions
            .values()
            .filter(|region| region.color_tag == color_tag)
            .collect();
        items.sort_by_key(|region| (region.start_tick, region.end_tick, region.id));
        items
    }

    pub fn shift_after_tick(
        &mut self,
        anchor_tick: u64,
        delta: i64,
    ) -> Result<(usize, usize), MarkerRegionError> {
        if delta == 0 {
            return Ok((0, 0));
        }

        let mut planned_markers = Vec::new();
        for marker in self.markers.values() {
            if marker.tick >= anchor_tick && !marker.locked {
                let shifted = checked_shift_tick(marker.tick, delta)?;
                planned_markers.push((marker.id, shifted));
            }
        }

        let mut planned_regions = Vec::new();
        for region in self.regions.values() {
            if region.start_tick >= anchor_tick && !region.locked {
                let new_start = checked_shift_tick(region.start_tick, delta)?;
                let new_end = checked_shift_tick(region.end_tick, delta)?;
                validate_region_range(new_start, new_end)?;
                planned_regions.push((region.id, new_start, new_end));
            }
        }

        for (id, new_tick) in &planned_markers {
            if let Some(marker) = self.markers.get_mut(id) {
                marker.tick = *new_tick;
            }
        }
        for (id, new_start, new_end) in &planned_regions {
            if let Some(region) = self.regions.get_mut(id) {
                region.start_tick = *new_start;
                region.end_tick = *new_end;
            }
        }
        Ok((planned_markers.len(), planned_regions.len()))
    }

    pub fn record_nav_tick(&mut self, tick: u64, label_zh: String) -> NavEntry {
        let entry = NavEntry {
            tick,
            target: NavTarget::Tick(tick),
            label_zh,
        };
        self.push_nav_entry(entry.clone());
        entry
    }

    pub fn jump_to_marker(&mut self, id: MarkerId) -> Result<NavEntry, MarkerRegionError> {
        let marker = self
            .markers
            .get(&id)
            .ok_or(MarkerRegionError::MarkerNotFound(id.0))?;
        let entry = NavEntry {
            tick: marker.tick,
            target: NavTarget::Marker(id),
            label_zh: marker.name.clone(),
        };
        self.push_nav_entry(entry.clone());
        Ok(entry)
    }

    pub fn jump_to_hotkey(&mut self, slot: u8) -> Result<NavEntry, MarkerRegionError> {
        if !(MIN_HOTKEY_SLOT..=MAX_HOTKEY_SLOT).contains(&slot) {
            return Err(MarkerRegionError::InvalidHotkeySlot(slot));
        }
        let marker_id = self
            .markers
            .values()
            .find(|marker| marker.hotkey_slot == Some(slot))
            .map(|marker| marker.id)
            .ok_or(MarkerRegionError::MarkerNotFound(u64::from(slot)))?;
        self.jump_to_marker(marker_id)
    }

    pub fn jump_to_region_start(&mut self, id: RegionId) -> Result<NavEntry, MarkerRegionError> {
        let region = self
            .regions
            .get(&id)
            .ok_or(MarkerRegionError::RegionNotFound(id.0))?;
        let entry = NavEntry {
            tick: region.start_tick,
            target: NavTarget::RegionStart(id),
            label_zh: format!("{}（起点）", region.name),
        };
        self.push_nav_entry(entry.clone());
        Ok(entry)
    }

    pub fn jump_to_region_end(&mut self, id: RegionId) -> Result<NavEntry, MarkerRegionError> {
        let region = self
            .regions
            .get(&id)
            .ok_or(MarkerRegionError::RegionNotFound(id.0))?;
        let entry = NavEntry {
            tick: region.end_tick,
            target: NavTarget::RegionEnd(id),
            label_zh: format!("{}（终点）", region.name),
        };
        self.push_nav_entry(entry.clone());
        Ok(entry)
    }

    pub fn jump_prev_marker(&mut self, current_tick: u64) -> Result<NavEntry, MarkerRegionError> {
        let target_id = self
            .markers
            .values()
            .filter(|marker| marker.tick < current_tick)
            .max_by_key(|marker| (marker.tick, marker.id))
            .map(|marker| marker.id)
            .ok_or(MarkerRegionError::MarkerNotFound(0))?;
        self.jump_to_marker(target_id)
    }

    pub fn jump_next_marker(&mut self, current_tick: u64) -> Result<NavEntry, MarkerRegionError> {
        let target_id = self
            .markers
            .values()
            .filter(|marker| marker.tick > current_tick)
            .min_by_key(|marker| (marker.tick, marker.id))
            .map(|marker| marker.id)
            .ok_or(MarkerRegionError::MarkerNotFound(0))?;
        self.jump_to_marker(target_id)
    }

    pub fn nav_back(&mut self) -> Result<NavEntry, MarkerRegionError> {
        let cursor = self
            .history_cursor
            .ok_or(MarkerRegionError::EmptyHistoryBack)?;
        if cursor == 0 {
            return Err(MarkerRegionError::EmptyHistoryBack);
        }
        let next_cursor = cursor - 1;
        self.history_cursor = Some(next_cursor);
        self.history
            .get(next_cursor)
            .cloned()
            .ok_or(MarkerRegionError::EmptyHistoryBack)
    }

    pub fn nav_forward(&mut self) -> Result<NavEntry, MarkerRegionError> {
        let cursor = self
            .history_cursor
            .ok_or(MarkerRegionError::EmptyHistoryForward)?;
        let next_cursor = cursor.saturating_add(1);
        if next_cursor >= self.history.len() {
            return Err(MarkerRegionError::EmptyHistoryForward);
        }
        self.history_cursor = Some(next_cursor);
        self.history
            .get(next_cursor)
            .cloned()
            .ok_or(MarkerRegionError::EmptyHistoryForward)
    }

    pub fn current_nav(&self) -> Option<&NavEntry> {
        self.history_cursor
            .and_then(|cursor| self.history.get(cursor))
    }

    pub fn can_go_back(&self) -> bool {
        matches!(self.history_cursor, Some(cursor) if cursor > 0)
    }

    pub fn can_go_forward(&self) -> bool {
        matches!(
            self.history_cursor,
            Some(cursor) if cursor.saturating_add(1) < self.history.len()
        )
    }

    pub fn history_len(&self) -> usize {
        self.history.len()
    }

    pub fn history_entries(&self) -> &[NavEntry] {
        &self.history
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
        self.history_cursor = None;
    }

    pub fn summary(&self) -> MarkerRegionSummary {
        let mut summary = MarkerRegionSummary::default();
        summary.marker_count = self.markers.len();
        summary.region_count = self.regions.len();

        for marker in self.markers.values() {
            if marker.locked {
                summary.locked_marker_count += 1;
            }
            summary.first_tick = Some(match summary.first_tick {
                Some(prev) => prev.min(marker.tick),
                None => marker.tick,
            });
            summary.last_tick = Some(match summary.last_tick {
                Some(prev) => prev.max(marker.tick),
                None => marker.tick,
            });
        }

        for region in self.regions.values() {
            if region.locked {
                summary.locked_region_count += 1;
            }
            if region.loop_enabled {
                summary.looped_region_count += 1;
            }
            summary.total_region_ticks = summary
                .total_region_ticks
                .saturating_add(region.duration_ticks());
            summary.first_tick = Some(match summary.first_tick {
                Some(prev) => prev.min(region.start_tick),
                None => region.start_tick,
            });
            summary.last_tick = Some(match summary.last_tick {
                Some(prev) => prev.max(region.end_tick),
                None => region.end_tick,
            });
            *summary.color_counts.entry(region.color_tag).or_insert(0) += 1;
        }

        summary
    }

    fn validate_hotkey_available(
        &self,
        slot: u8,
        ignore_id: Option<MarkerId>,
    ) -> Result<(), MarkerRegionError> {
        if !(MIN_HOTKEY_SLOT..=MAX_HOTKEY_SLOT).contains(&slot) {
            return Err(MarkerRegionError::InvalidHotkeySlot(slot));
        }
        let conflict = self
            .markers
            .values()
            .any(|marker| marker.hotkey_slot == Some(slot) && ignore_id != Some(marker.id));
        if conflict {
            return Err(MarkerRegionError::HotkeySlotConflict(slot));
        }
        Ok(())
    }

    fn check_region_overlap(
        &self,
        start_tick: u64,
        end_tick: u64,
        ignore_id: Option<RegionId>,
    ) -> Result<(), MarkerRegionError> {
        for existing in self.regions.values() {
            if ignore_id == Some(existing.id) {
                continue;
            }
            if existing.overlaps(start_tick, end_tick) {
                return Err(MarkerRegionError::RegionOverlap {
                    existing: existing.id.0,
                    start: start_tick,
                    end: end_tick,
                });
            }
        }
        Ok(())
    }

    fn push_nav_entry(&mut self, entry: NavEntry) {
        if let Some(cursor) = self.history_cursor {
            let keep_len = cursor.saturating_add(1);
            if keep_len < self.history.len() {
                self.history.truncate(keep_len);
            }
        }
        self.history.push(entry);
        if self.history.len() > self.max_history {
            let overflow = self.history.len() - self.max_history;
            self.history.drain(0..overflow);
        }
        self.history_cursor = self.history.len().checked_sub(1);
    }
}

fn validate_name(name: &str) -> Result<(), MarkerRegionError> {
    if name.trim().is_empty() {
        return Err(MarkerRegionError::EmptyName);
    }
    if name.chars().count() > MAX_NAME_LEN {
        return Err(MarkerRegionError::NameTooLong { max: MAX_NAME_LEN });
    }
    Ok(())
}

fn validate_note(note: &str) -> Result<(), MarkerRegionError> {
    if note.chars().count() > MAX_NOTE_LEN {
        return Err(MarkerRegionError::NoteTooLong { max: MAX_NOTE_LEN });
    }
    Ok(())
}

fn validate_region_range(start_tick: u64, end_tick: u64) -> Result<(), MarkerRegionError> {
    if start_tick >= end_tick {
        return Err(MarkerRegionError::InvalidRegionRange {
            start: start_tick,
            end: end_tick,
        });
    }
    Ok(())
}

fn checked_shift_tick(tick: u64, delta: i64) -> Result<u64, MarkerRegionError> {
    if delta >= 0 {
        tick.checked_add(delta as u64)
            .ok_or(MarkerRegionError::TickOverflow)
    } else {
        tick.checked_sub(delta.unsigned_abs())
            .ok_or(MarkerRegionError::TickUnderflow)
    }
}

#[cfg(test)]
mod tests;
