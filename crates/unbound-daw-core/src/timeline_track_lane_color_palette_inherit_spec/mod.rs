use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_MAX_INHERIT_DEPTH: u8 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RgbaColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl RgbaColor {
    pub fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub fn from_hex_rgb(hex: u32) -> Self {
        let r = ((hex >> 16) & 0xff) as u8;
        let g = ((hex >> 8) & 0xff) as u8;
        let b = (hex & 0xff) as u8;
        Self { r, g, b, a: 255 }
    }

    pub fn to_hex_string(self) -> String {
        if self.a == 255 {
            format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
        } else {
            format!("#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, self.a)
        }
    }

    pub fn with_alpha(self, alpha: u8) -> Self {
        Self { a: alpha, ..self }
    }

    pub fn adjust_brightness(self, delta: i16) -> Result<Self, ColorInheritError> {
        if !(-255..=255).contains(&delta) {
            return Err(ColorInheritError::InvalidBrightnessDelta { value: delta });
        }
        Ok(Self {
            r: clamp_channel(i16::from(self.r) + delta),
            g: clamp_channel(i16::from(self.g) + delta),
            b: clamp_channel(i16::from(self.b) + delta),
            a: self.a,
        })
    }

    pub fn blend_with(self, other: Self, ratio_percent: u8) -> Result<Self, ColorInheritError> {
        if ratio_percent > 100 {
            return Err(ColorInheritError::InvalidBlendRatio {
                ratio: ratio_percent,
            });
        }
        let inv = u16::from(100 - ratio_percent);
        let w = u16::from(ratio_percent);
        Ok(Self {
            r: ((u16::from(self.r) * inv + u16::from(other.r) * w) / 100) as u8,
            g: ((u16::from(self.g) * inv + u16::from(other.g) * w) / 100) as u8,
            b: ((u16::from(self.b) * inv + u16::from(other.b) * w) / 100) as u8,
            a: ((u16::from(self.a) * inv + u16::from(other.a) * w) / 100) as u8,
        })
    }

    pub fn relative_luminance_x1000(self) -> u32 {
        (2126 * u32::from(self.r) + 7152 * u32::from(self.g) + 722 * u32::from(self.b)) / 2550
    }

    pub fn contrast_ratio_x100(self, other: Self) -> u32 {
        let l1 = self.relative_luminance_x1000();
        let l2 = other.relative_luminance_x1000();
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        ((hi + 50) * 100) / (lo + 50)
    }
}

fn clamp_channel(val: i16) -> u8 {
    val.clamp(0, 255) as u8
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorPalette {
    pub id: String,
    pub name: String,
    pub colors: Vec<RgbaColor>,
    pub default_color: RgbaColor,
}

impl ColorPalette {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        colors: Vec<RgbaColor>,
        default_color: RgbaColor,
    ) -> Result<Self, ColorInheritError> {
        let id = id.into();
        let name = name.into();
        if id.trim().is_empty() {
            return Err(ColorInheritError::EmptyIdentifier {
                field: "palette.id",
            });
        }
        if name.trim().is_empty() {
            return Err(ColorInheritError::EmptyIdentifier {
                field: "palette.name",
            });
        }
        if colors.is_empty() {
            return Err(ColorInheritError::EmptyPalette { palette_id: id });
        }
        Ok(Self {
            id,
            name,
            colors,
            default_color,
        })
    }

    pub fn color_at_wrapping(&self, index: usize) -> RgbaColor {
        if self.colors.is_empty() {
            return self.default_color;
        }
        self.colors[index % self.colors.len()]
    }

    pub fn next_unused_color(&self, used: &BTreeSet<RgbaColor>) -> RgbaColor {
        for color in &self.colors {
            if !used.contains(color) {
                return *color;
            }
        }
        self.color_at_wrapping(used.len())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ColorEntityKind {
    Group,
    Track,
    Lane,
    Clip,
}

impl ColorEntityKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Group => "分组",
            Self::Track => "音轨",
            Self::Lane => "子轨道",
            Self::Clip => "片段",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorInheritMode {
    Inherit,
    Override,
    InheritTinted { brightness_delta: i16, alpha: u8 },
    PaletteCycle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupSyncPolicy {
    Manual,
    PropagateToInheriting,
    ForceOverrideAll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictResolution {
    KeepLocalOverride,
    PreferGroupColor,
    PreferParentTrack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CascadeScope {
    TrackOnly,
    TrackAndClips,
    TrackAndLanes,
    FullSubtree,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ColorSource {
    PaletteAuto {
        palette_id: String,
        slot_index: usize,
    },
    InheritedFromGroup {
        group_id: String,
    },
    InheritedFromTrack {
        track_id: String,
    },
    InheritedFromParentLane {
        lane_id: String,
    },
    CustomOverride {
        label: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedColor {
    pub color: RgbaColor,
    pub source: ColorSource,
    pub depth: u8,
    pub is_overridden: bool,
    pub is_synced: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackGroupNode {
    pub id: String,
    pub name: String,
    pub color: Option<RgbaColor>,
    pub sync_policy: GroupSyncPolicy,
    pub locked: bool,
    pub member_track_ids: BTreeSet<String>,
}

impl TrackGroupNode {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        color: Option<RgbaColor>,
        sync_policy: GroupSyncPolicy,
    ) -> Result<Self, ColorInheritError> {
        let id = id.into();
        let name = name.into();
        if id.trim().is_empty() {
            return Err(ColorInheritError::EmptyIdentifier { field: "group.id" });
        }
        if name.trim().is_empty() {
            return Err(ColorInheritError::EmptyIdentifier {
                field: "group.name",
            });
        }
        Ok(Self {
            id,
            name,
            color,
            sync_policy,
            locked: false,
            member_track_ids: BTreeSet::new(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackColorNode {
    pub id: String,
    pub name: String,
    pub group_id: Option<String>,
    pub palette_slot: Option<usize>,
    pub mode: ColorInheritMode,
    pub custom_color: Option<RgbaColor>,
    pub allow_group_sync: bool,
    pub version: u64,
}

impl TrackColorNode {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        mode: ColorInheritMode,
        custom_color: Option<RgbaColor>,
    ) -> Result<Self, ColorInheritError> {
        let id = id.into();
        let name = name.into();
        if id.trim().is_empty() {
            return Err(ColorInheritError::EmptyIdentifier { field: "track.id" });
        }
        if name.trim().is_empty() {
            return Err(ColorInheritError::EmptyIdentifier {
                field: "track.name",
            });
        }
        validate_mode_and_color("音轨", &id, mode, custom_color)?;
        Ok(Self {
            id,
            name,
            group_id: None,
            palette_slot: None,
            mode,
            custom_color,
            allow_group_sync: true,
            version: 1,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaneColorNode {
    pub id: String,
    pub track_id: String,
    pub parent_lane_id: Option<String>,
    pub name: String,
    pub mode: ColorInheritMode,
    pub custom_color: Option<RgbaColor>,
    pub version: u64,
}

impl LaneColorNode {
    pub fn new(
        id: impl Into<String>,
        track_id: impl Into<String>,
        parent_lane_id: Option<String>,
        name: impl Into<String>,
        mode: ColorInheritMode,
        custom_color: Option<RgbaColor>,
    ) -> Result<Self, ColorInheritError> {
        let id = id.into();
        let track_id = track_id.into();
        let name = name.into();
        if id.trim().is_empty() {
            return Err(ColorInheritError::EmptyIdentifier { field: "lane.id" });
        }
        if track_id.trim().is_empty() {
            return Err(ColorInheritError::EmptyIdentifier {
                field: "lane.track_id",
            });
        }
        if name.trim().is_empty() {
            return Err(ColorInheritError::EmptyIdentifier { field: "lane.name" });
        }
        validate_mode_and_color("子轨道", &id, mode, custom_color)?;
        Ok(Self {
            id,
            track_id,
            parent_lane_id,
            name,
            mode,
            custom_color,
            version: 1,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipColorNode {
    pub id: String,
    pub track_id: String,
    pub lane_id: Option<String>,
    pub name: String,
    pub mode: ColorInheritMode,
    pub custom_color: Option<RgbaColor>,
    pub version: u64,
}

impl ClipColorNode {
    pub fn new(
        id: impl Into<String>,
        track_id: impl Into<String>,
        lane_id: Option<String>,
        name: impl Into<String>,
        mode: ColorInheritMode,
        custom_color: Option<RgbaColor>,
    ) -> Result<Self, ColorInheritError> {
        let id = id.into();
        let track_id = track_id.into();
        let name = name.into();
        if id.trim().is_empty() {
            return Err(ColorInheritError::EmptyIdentifier { field: "clip.id" });
        }
        if track_id.trim().is_empty() {
            return Err(ColorInheritError::EmptyIdentifier {
                field: "clip.track_id",
            });
        }
        if name.trim().is_empty() {
            return Err(ColorInheritError::EmptyIdentifier { field: "clip.name" });
        }
        validate_mode_and_color("片段", &id, mode, custom_color)?;
        Ok(Self {
            id,
            track_id,
            lane_id,
            name,
            mode,
            custom_color,
            version: 1,
        })
    }
}

fn validate_mode_and_color(
    entity: &'static str,
    id: &str,
    mode: ColorInheritMode,
    custom_color: Option<RgbaColor>,
) -> Result<(), ColorInheritError> {
    match mode {
        ColorInheritMode::Override if custom_color.is_none() => {
            Err(ColorInheritError::MissingCustomColor {
                entity,
                id: id.to_string(),
            })
        }
        ColorInheritMode::InheritTinted {
            brightness_delta,
            alpha,
        } => {
            if !(-255..=255).contains(&brightness_delta) {
                return Err(ColorInheritError::InvalidBrightnessDelta {
                    value: brightness_delta,
                });
            }
            if alpha == 0 {
                return Err(ColorInheritError::InvalidTintAlpha { value: alpha });
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyncReason {
    GroupColorPropagated { group_id: String },
    GroupForceOverride { group_id: String },
    ResetToInherit,
    AutoPaletteAssigned { palette_id: String },
    ConflictResolved { resolution: ConflictResolution },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncChangeRecord {
    pub entity_kind: ColorEntityKind,
    pub entity_id: String,
    pub previous: RgbaColor,
    pub next: RgbaColor,
    pub reason: SyncReason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncBatchReport {
    pub group_id: String,
    pub scope: CascadeScope,
    pub updated_count: usize,
    pub skipped_override_count: usize,
    pub skipped_disabled_count: usize,
    pub changes: Vec<SyncChangeRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContrastWarning {
    pub entity_kind: ColorEntityKind,
    pub entity_id: String,
    pub foreground: RgbaColor,
    pub background: RgbaColor,
    pub ratio_x100: u32,
    pub required_x100: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteAuditReport {
    pub total_groups: usize,
    pub total_tracks: usize,
    pub total_lanes: usize,
    pub total_clips: usize,
    pub override_count: usize,
    pub inherited_count: usize,
    pub palette_auto_count: usize,
    pub low_contrast_warnings: Vec<ContrastWarning>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ColorInheritError {
    EmptyIdentifier {
        field: &'static str,
    },
    DuplicateIdentifier {
        entity: &'static str,
        id: String,
    },
    PaletteNotFound {
        palette_id: String,
    },
    EmptyPalette {
        palette_id: String,
    },
    GroupNotFound {
        group_id: String,
    },
    TrackNotFound {
        track_id: String,
    },
    LaneNotFound {
        lane_id: String,
    },
    ClipNotFound {
        clip_id: String,
    },
    GroupLocked {
        group_id: String,
    },
    MissingCustomColor {
        entity: &'static str,
        id: String,
    },
    InvalidTintAlpha {
        value: u8,
    },
    InvalidBrightnessDelta {
        value: i16,
    },
    ParentLaneCycle {
        lane_id: String,
    },
    MaxInheritDepthExceeded {
        id: String,
        max_depth: u8,
    },
    LaneTrackMismatch {
        lane_id: String,
        expected_track_id: String,
        actual_track_id: String,
    },
    ClipLaneMismatch {
        clip_id: String,
        track_id: String,
        lane_id: String,
    },
    InvalidBlendRatio {
        ratio: u8,
    },
    NoActivePalette,
}

impl fmt::Display for ColorInheritError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "标识符字段不能为空：{field}"),
            Self::DuplicateIdentifier { entity, id } => {
                write!(f, "存在重复的{entity}标识符：{id}")
            }
            Self::PaletteNotFound { palette_id } => write!(f, "未找到调色板：{palette_id}"),
            Self::EmptyPalette { palette_id } => write!(f, "调色板色阶为空：{palette_id}"),
            Self::GroupNotFound { group_id } => write!(f, "未找到分组：{group_id}"),
            Self::TrackNotFound { track_id } => write!(f, "未找到音轨：{track_id}"),
            Self::LaneNotFound { lane_id } => write!(f, "未找到子轨道：{lane_id}"),
            Self::ClipNotFound { clip_id } => write!(f, "未找到片段：{clip_id}"),
            Self::GroupLocked { group_id } => write!(f, "分组已锁定，无法同步色彩：{group_id}"),
            Self::MissingCustomColor { entity, id } => {
                write!(f, "{entity} {id} 启用了自定义覆写模式但未提供颜色值")
            }
            Self::InvalidTintAlpha { value } => {
                write!(f, "着色继承透明度不能为 0，当前值：{value}")
            }
            Self::InvalidBrightnessDelta { value } => {
                write!(f, "亮度偏移量超出合法范围 [-255, 255]：{value}")
            }
            Self::ParentLaneCycle { lane_id } => {
                write!(f, "检测到子轨道继承循环引用：{lane_id}")
            }
            Self::MaxInheritDepthExceeded { id, max_depth } => {
                write!(f, "节点 {id} 的色彩继承深度超过上限 {max_depth}")
            }
            Self::LaneTrackMismatch {
                lane_id,
                expected_track_id,
                actual_track_id,
            } => write!(
                f,
                "子轨道 {lane_id} 归属音轨不匹配：期望 {expected_track_id}，实际 {actual_track_id}"
            ),
            Self::ClipLaneMismatch {
                clip_id,
                track_id,
                lane_id,
            } => write!(
                f,
                "片段 {clip_id} 指定的子轨道 {lane_id} 不属于音轨 {track_id}"
            ),
            Self::InvalidBlendRatio { ratio } => {
                write!(f, "颜色混合比例超出合法范围 [0, 100]：{ratio}")
            }
            Self::NoActivePalette => write!(f, "当前未设置激活的调色板"),
        }
    }
}

impl std::error::Error for ColorInheritError {}

#[derive(Clone, Debug, Default)]
pub struct TrackColorInheritRegistry {
    palettes: BTreeMap<String, ColorPalette>,
    active_palette_id: Option<String>,
    groups: BTreeMap<String, TrackGroupNode>,
    tracks: BTreeMap<String, TrackColorNode>,
    lanes: BTreeMap<String, LaneColorNode>,
    clips: BTreeMap<String, ClipColorNode>,
    max_inherit_depth: u8,
    change_log: Vec<SyncChangeRecord>,
}

impl TrackColorInheritRegistry {
    pub fn new() -> Self {
        Self {
            palettes: BTreeMap::new(),
            active_palette_id: None,
            groups: BTreeMap::new(),
            tracks: BTreeMap::new(),
            lanes: BTreeMap::new(),
            clips: BTreeMap::new(),
            max_inherit_depth: DEFAULT_MAX_INHERIT_DEPTH,
            change_log: Vec::new(),
        }
    }

    pub fn with_max_inherit_depth(mut self, depth: u8) -> Self {
        self.max_inherit_depth = depth.max(1);
        self
    }

    pub fn register_palette(&mut self, palette: ColorPalette) -> Result<(), ColorInheritError> {
        if self.palettes.contains_key(&palette.id) {
            return Err(ColorInheritError::DuplicateIdentifier {
                entity: "调色板",
                id: palette.id,
            });
        }
        let id = palette.id.clone();
        self.palettes.insert(id.clone(), palette);
        if self.active_palette_id.is_none() {
            self.active_palette_id = Some(id);
        }
        Ok(())
    }

    pub fn set_active_palette(&mut self, palette_id: &str) -> Result<(), ColorInheritError> {
        if !self.palettes.contains_key(palette_id) {
            return Err(ColorInheritError::PaletteNotFound {
                palette_id: palette_id.to_string(),
            });
        }
        self.active_palette_id = Some(palette_id.to_string());
        Ok(())
    }

    pub fn active_palette(&self) -> Result<&ColorPalette, ColorInheritError> {
        let id = self
            .active_palette_id
            .as_deref()
            .ok_or(ColorInheritError::NoActivePalette)?;
        self.palettes
            .get(id)
            .ok_or_else(|| ColorInheritError::PaletteNotFound {
                palette_id: id.to_string(),
            })
    }

    pub fn register_group(&mut self, group: TrackGroupNode) -> Result<(), ColorInheritError> {
        if self.groups.contains_key(&group.id) {
            return Err(ColorInheritError::DuplicateIdentifier {
                entity: "分组",
                id: group.id,
            });
        }
        self.groups.insert(group.id.clone(), group);
        Ok(())
    }

    pub fn set_group_locked(
        &mut self,
        group_id: &str,
        locked: bool,
    ) -> Result<(), ColorInheritError> {
        let group =
            self.groups
                .get_mut(group_id)
                .ok_or_else(|| ColorInheritError::GroupNotFound {
                    group_id: group_id.to_string(),
                })?;
        group.locked = locked;
        Ok(())
    }

    pub fn set_group_sync_policy(
        &mut self,
        group_id: &str,
        policy: GroupSyncPolicy,
    ) -> Result<(), ColorInheritError> {
        let group =
            self.groups
                .get_mut(group_id)
                .ok_or_else(|| ColorInheritError::GroupNotFound {
                    group_id: group_id.to_string(),
                })?;
        group.sync_policy = policy;
        Ok(())
    }

    pub fn set_group_color(
        &mut self,
        group_id: &str,
        color: Option<RgbaColor>,
    ) -> Result<(), ColorInheritError> {
        let group =
            self.groups
                .get_mut(group_id)
                .ok_or_else(|| ColorInheritError::GroupNotFound {
                    group_id: group_id.to_string(),
                })?;
        if group.locked {
            return Err(ColorInheritError::GroupLocked {
                group_id: group_id.to_string(),
            });
        }
        group.color = color;
        Ok(())
    }

    pub fn register_track(&mut self, track: TrackColorNode) -> Result<(), ColorInheritError> {
        if self.tracks.contains_key(&track.id) {
            return Err(ColorInheritError::DuplicateIdentifier {
                entity: "音轨",
                id: track.id,
            });
        }
        if let Some(group_id) = &track.group_id {
            let group =
                self.groups
                    .get_mut(group_id)
                    .ok_or_else(|| ColorInheritError::GroupNotFound {
                        group_id: group_id.clone(),
                    })?;
            group.member_track_ids.insert(track.id.clone());
        }
        self.tracks.insert(track.id.clone(), track);
        Ok(())
    }

    pub fn assign_track_to_group(
        &mut self,
        track_id: &str,
        group_id: &str,
    ) -> Result<(), ColorInheritError> {
        if !self.groups.contains_key(group_id) {
            return Err(ColorInheritError::GroupNotFound {
                group_id: group_id.to_string(),
            });
        }
        let prev_group = {
            let track =
                self.tracks
                    .get_mut(track_id)
                    .ok_or_else(|| ColorInheritError::TrackNotFound {
                        track_id: track_id.to_string(),
                    })?;
            let prev = track.group_id.replace(group_id.to_string());
            track.version += 1;
            prev
        };
        if let Some(old_id) = prev_group
            && let Some(old_group) = self.groups.get_mut(&old_id)
        {
            old_group.member_track_ids.remove(track_id);
        }
        if let Some(new_group) = self.groups.get_mut(group_id) {
            new_group.member_track_ids.insert(track_id.to_string());
        }
        Ok(())
    }

    pub fn remove_track_from_group(&mut self, track_id: &str) -> Result<(), ColorInheritError> {
        let prev_group = {
            let track =
                self.tracks
                    .get_mut(track_id)
                    .ok_or_else(|| ColorInheritError::TrackNotFound {
                        track_id: track_id.to_string(),
                    })?;
            let prev = track.group_id.take();
            if prev.is_some() {
                track.version += 1;
            }
            prev
        };
        if let Some(old_id) = prev_group
            && let Some(old_group) = self.groups.get_mut(&old_id)
        {
            old_group.member_track_ids.remove(track_id);
        }
        Ok(())
    }

    pub fn register_lane(&mut self, lane: LaneColorNode) -> Result<(), ColorInheritError> {
        if self.lanes.contains_key(&lane.id) {
            return Err(ColorInheritError::DuplicateIdentifier {
                entity: "子轨道",
                id: lane.id,
            });
        }
        if !self.tracks.contains_key(&lane.track_id) {
            return Err(ColorInheritError::TrackNotFound {
                track_id: lane.track_id,
            });
        }
        if let Some(parent_id) = &lane.parent_lane_id {
            if parent_id == &lane.id {
                return Err(ColorInheritError::ParentLaneCycle { lane_id: lane.id });
            }
            let parent =
                self.lanes
                    .get(parent_id)
                    .ok_or_else(|| ColorInheritError::LaneNotFound {
                        lane_id: parent_id.clone(),
                    })?;
            if parent.track_id != lane.track_id {
                return Err(ColorInheritError::LaneTrackMismatch {
                    lane_id: lane.id,
                    expected_track_id: lane.track_id,
                    actual_track_id: parent.track_id.clone(),
                });
            }
            self.ensure_no_lane_cycle(parent_id, &lane.id)?;
        }
        self.lanes.insert(lane.id.clone(), lane);
        Ok(())
    }

    fn ensure_no_lane_cycle(
        &self,
        start_parent_id: &str,
        candidate_id: &str,
    ) -> Result<(), ColorInheritError> {
        let mut cursor = Some(start_parent_id);
        let mut visited = BTreeSet::new();
        while let Some(id) = cursor {
            if id == candidate_id || !visited.insert(id.to_string()) {
                return Err(ColorInheritError::ParentLaneCycle {
                    lane_id: candidate_id.to_string(),
                });
            }
            cursor = self.lanes.get(id).and_then(|l| l.parent_lane_id.as_deref());
        }
        Ok(())
    }

    pub fn register_clip(&mut self, clip: ClipColorNode) -> Result<(), ColorInheritError> {
        if self.clips.contains_key(&clip.id) {
            return Err(ColorInheritError::DuplicateIdentifier {
                entity: "片段",
                id: clip.id,
            });
        }
        if !self.tracks.contains_key(&clip.track_id) {
            return Err(ColorInheritError::TrackNotFound {
                track_id: clip.track_id,
            });
        }
        if let Some(lane_id) = &clip.lane_id {
            let lane = self
                .lanes
                .get(lane_id)
                .ok_or_else(|| ColorInheritError::LaneNotFound {
                    lane_id: lane_id.clone(),
                })?;
            if lane.track_id != clip.track_id {
                return Err(ColorInheritError::ClipLaneMismatch {
                    clip_id: clip.id,
                    track_id: clip.track_id,
                    lane_id: lane_id.clone(),
                });
            }
        }
        self.clips.insert(clip.id.clone(), clip);
        Ok(())
    }

    pub fn set_track_override(
        &mut self,
        track_id: &str,
        color: RgbaColor,
    ) -> Result<(), ColorInheritError> {
        let track =
            self.tracks
                .get_mut(track_id)
                .ok_or_else(|| ColorInheritError::TrackNotFound {
                    track_id: track_id.to_string(),
                })?;
        track.mode = ColorInheritMode::Override;
        track.custom_color = Some(color);
        track.version += 1;
        Ok(())
    }

    pub fn clear_track_override(&mut self, track_id: &str) -> Result<(), ColorInheritError> {
        let track =
            self.tracks
                .get_mut(track_id)
                .ok_or_else(|| ColorInheritError::TrackNotFound {
                    track_id: track_id.to_string(),
                })?;
        track.mode = ColorInheritMode::Inherit;
        track.custom_color = None;
        track.version += 1;
        Ok(())
    }

    pub fn set_track_mode(
        &mut self,
        track_id: &str,
        mode: ColorInheritMode,
        custom_color: Option<RgbaColor>,
    ) -> Result<(), ColorInheritError> {
        validate_mode_and_color("音轨", track_id, mode, custom_color)?;
        let track =
            self.tracks
                .get_mut(track_id)
                .ok_or_else(|| ColorInheritError::TrackNotFound {
                    track_id: track_id.to_string(),
                })?;
        track.mode = mode;
        track.custom_color = custom_color;
        track.version += 1;
        Ok(())
    }

    pub fn set_track_allow_group_sync(
        &mut self,
        track_id: &str,
        allow: bool,
    ) -> Result<(), ColorInheritError> {
        let track =
            self.tracks
                .get_mut(track_id)
                .ok_or_else(|| ColorInheritError::TrackNotFound {
                    track_id: track_id.to_string(),
                })?;
        track.allow_group_sync = allow;
        track.version += 1;
        Ok(())
    }

    pub fn set_lane_override(
        &mut self,
        lane_id: &str,
        color: RgbaColor,
    ) -> Result<(), ColorInheritError> {
        let lane = self
            .lanes
            .get_mut(lane_id)
            .ok_or_else(|| ColorInheritError::LaneNotFound {
                lane_id: lane_id.to_string(),
            })?;
        lane.mode = ColorInheritMode::Override;
        lane.custom_color = Some(color);
        lane.version += 1;
        Ok(())
    }

    pub fn clear_lane_override(&mut self, lane_id: &str) -> Result<(), ColorInheritError> {
        let lane = self
            .lanes
            .get_mut(lane_id)
            .ok_or_else(|| ColorInheritError::LaneNotFound {
                lane_id: lane_id.to_string(),
            })?;
        lane.mode = ColorInheritMode::Inherit;
        lane.custom_color = None;
        lane.version += 1;
        Ok(())
    }

    pub fn set_lane_mode(
        &mut self,
        lane_id: &str,
        mode: ColorInheritMode,
        custom_color: Option<RgbaColor>,
    ) -> Result<(), ColorInheritError> {
        validate_mode_and_color("子轨道", lane_id, mode, custom_color)?;
        let lane = self
            .lanes
            .get_mut(lane_id)
            .ok_or_else(|| ColorInheritError::LaneNotFound {
                lane_id: lane_id.to_string(),
            })?;
        lane.mode = mode;
        lane.custom_color = custom_color;
        lane.version += 1;
        Ok(())
    }

    pub fn set_clip_override(
        &mut self,
        clip_id: &str,
        color: RgbaColor,
    ) -> Result<(), ColorInheritError> {
        let clip = self
            .clips
            .get_mut(clip_id)
            .ok_or_else(|| ColorInheritError::ClipNotFound {
                clip_id: clip_id.to_string(),
            })?;
        clip.mode = ColorInheritMode::Override;
        clip.custom_color = Some(color);
        clip.version += 1;
        Ok(())
    }

    pub fn clear_clip_override(&mut self, clip_id: &str) -> Result<(), ColorInheritError> {
        let clip = self
            .clips
            .get_mut(clip_id)
            .ok_or_else(|| ColorInheritError::ClipNotFound {
                clip_id: clip_id.to_string(),
            })?;
        clip.mode = ColorInheritMode::Inherit;
        clip.custom_color = None;
        clip.version += 1;
        Ok(())
    }

    pub fn set_clip_mode(
        &mut self,
        clip_id: &str,
        mode: ColorInheritMode,
        custom_color: Option<RgbaColor>,
    ) -> Result<(), ColorInheritError> {
        validate_mode_and_color("片段", clip_id, mode, custom_color)?;
        let clip = self
            .clips
            .get_mut(clip_id)
            .ok_or_else(|| ColorInheritError::ClipNotFound {
                clip_id: clip_id.to_string(),
            })?;
        clip.mode = mode;
        clip.custom_color = custom_color;
        clip.version += 1;
        Ok(())
    }

    fn palette_fallback_for_track(
        &self,
        track: &TrackColorNode,
    ) -> Result<ResolvedColor, ColorInheritError> {
        let palette = self.active_palette()?;
        let slot = track
            .palette_slot
            .unwrap_or_else(|| self.tracks.keys().position(|k| k == &track.id).unwrap_or(0));
        Ok(ResolvedColor {
            color: palette.color_at_wrapping(slot),
            source: ColorSource::PaletteAuto {
                palette_id: palette.id.clone(),
                slot_index: slot % palette.colors.len(),
            },
            depth: 0,
            is_overridden: false,
            is_synced: false,
        })
    }

    pub fn resolve_track_color(&self, track_id: &str) -> Result<ResolvedColor, ColorInheritError> {
        let track = self
            .tracks
            .get(track_id)
            .ok_or_else(|| ColorInheritError::TrackNotFound {
                track_id: track_id.to_string(),
            })?;
        match track.mode {
            ColorInheritMode::Override => {
                let color =
                    track
                        .custom_color
                        .ok_or_else(|| ColorInheritError::MissingCustomColor {
                            entity: "音轨",
                            id: track.id.clone(),
                        })?;
                Ok(ResolvedColor {
                    color,
                    source: ColorSource::CustomOverride {
                        label: Some(track.name.clone()),
                    },
                    depth: 0,
                    is_overridden: true,
                    is_synced: false,
                })
            }
            ColorInheritMode::PaletteCycle => self.palette_fallback_for_track(track),
            ColorInheritMode::Inherit => self.resolve_track_inherited_base(track),
            ColorInheritMode::InheritTinted {
                brightness_delta,
                alpha,
            } => {
                let mut resolved = self.resolve_track_inherited_base(track)?;
                resolved.color = resolved
                    .color
                    .adjust_brightness(brightness_delta)?
                    .with_alpha(alpha);
                Ok(resolved)
            }
        }
    }

    fn resolve_track_inherited_base(
        &self,
        track: &TrackColorNode,
    ) -> Result<ResolvedColor, ColorInheritError> {
        if let Some(group_id) = &track.group_id
            && let Some(group) = self.groups.get(group_id)
            && let Some(group_color) = group.color
        {
            return Ok(ResolvedColor {
                color: group_color,
                source: ColorSource::InheritedFromGroup {
                    group_id: group_id.clone(),
                },
                depth: 1,
                is_overridden: false,
                is_synced: track.allow_group_sync
                    && !matches!(group.sync_policy, GroupSyncPolicy::Manual),
            });
        }
        self.palette_fallback_for_track(track)
    }

    pub fn resolve_lane_color(&self, lane_id: &str) -> Result<ResolvedColor, ColorInheritError> {
        self.resolve_lane_color_with_depth(lane_id, 0)
    }

    fn resolve_lane_color_with_depth(
        &self,
        lane_id: &str,
        depth: u8,
    ) -> Result<ResolvedColor, ColorInheritError> {
        if depth > self.max_inherit_depth {
            return Err(ColorInheritError::MaxInheritDepthExceeded {
                id: lane_id.to_string(),
                max_depth: self.max_inherit_depth,
            });
        }
        let lane = self
            .lanes
            .get(lane_id)
            .ok_or_else(|| ColorInheritError::LaneNotFound {
                lane_id: lane_id.to_string(),
            })?;
        match lane.mode {
            ColorInheritMode::Override => {
                let color =
                    lane.custom_color
                        .ok_or_else(|| ColorInheritError::MissingCustomColor {
                            entity: "子轨道",
                            id: lane.id.clone(),
                        })?;
                Ok(ResolvedColor {
                    color,
                    source: ColorSource::CustomOverride {
                        label: Some(lane.name.clone()),
                    },
                    depth,
                    is_overridden: true,
                    is_synced: false,
                })
            }
            ColorInheritMode::PaletteCycle => {
                let palette = self.active_palette()?;
                let slot = self.lanes.keys().position(|k| k == &lane.id).unwrap_or(0);
                Ok(ResolvedColor {
                    color: palette.color_at_wrapping(slot),
                    source: ColorSource::PaletteAuto {
                        palette_id: palette.id.clone(),
                        slot_index: slot % palette.colors.len(),
                    },
                    depth,
                    is_overridden: false,
                    is_synced: false,
                })
            }
            ColorInheritMode::Inherit => self.resolve_lane_parent(lane, depth),
            ColorInheritMode::InheritTinted {
                brightness_delta,
                alpha,
            } => {
                let mut resolved = self.resolve_lane_parent(lane, depth)?;
                resolved.color = resolved
                    .color
                    .adjust_brightness(brightness_delta)?
                    .with_alpha(alpha);
                Ok(resolved)
            }
        }
    }

    fn resolve_lane_parent(
        &self,
        lane: &LaneColorNode,
        depth: u8,
    ) -> Result<ResolvedColor, ColorInheritError> {
        if let Some(parent_lane_id) = &lane.parent_lane_id {
            let parent = self.resolve_lane_color_with_depth(parent_lane_id, depth + 1)?;
            Ok(ResolvedColor {
                color: parent.color,
                source: ColorSource::InheritedFromParentLane {
                    lane_id: parent_lane_id.clone(),
                },
                depth: parent.depth + 1,
                is_overridden: false,
                is_synced: parent.is_synced,
            })
        } else {
            let parent = self.resolve_track_color(&lane.track_id)?;
            Ok(ResolvedColor {
                color: parent.color,
                source: ColorSource::InheritedFromTrack {
                    track_id: lane.track_id.clone(),
                },
                depth: parent.depth + 1,
                is_overridden: false,
                is_synced: parent.is_synced,
            })
        }
    }

    pub fn resolve_clip_color(&self, clip_id: &str) -> Result<ResolvedColor, ColorInheritError> {
        let clip = self
            .clips
            .get(clip_id)
            .ok_or_else(|| ColorInheritError::ClipNotFound {
                clip_id: clip_id.to_string(),
            })?;
        match clip.mode {
            ColorInheritMode::Override => {
                let color =
                    clip.custom_color
                        .ok_or_else(|| ColorInheritError::MissingCustomColor {
                            entity: "片段",
                            id: clip.id.clone(),
                        })?;
                Ok(ResolvedColor {
                    color,
                    source: ColorSource::CustomOverride {
                        label: Some(clip.name.clone()),
                    },
                    depth: 0,
                    is_overridden: true,
                    is_synced: false,
                })
            }
            ColorInheritMode::PaletteCycle => {
                let palette = self.active_palette()?;
                let slot = self.clips.keys().position(|k| k == &clip.id).unwrap_or(0);
                Ok(ResolvedColor {
                    color: palette.color_at_wrapping(slot),
                    source: ColorSource::PaletteAuto {
                        palette_id: palette.id.clone(),
                        slot_index: slot % palette.colors.len(),
                    },
                    depth: 0,
                    is_overridden: false,
                    is_synced: false,
                })
            }
            ColorInheritMode::Inherit => self.resolve_clip_parent(clip),
            ColorInheritMode::InheritTinted {
                brightness_delta,
                alpha,
            } => {
                let mut resolved = self.resolve_clip_parent(clip)?;
                resolved.color = resolved
                    .color
                    .adjust_brightness(brightness_delta)?
                    .with_alpha(alpha);
                Ok(resolved)
            }
        }
    }

    fn resolve_clip_parent(
        &self,
        clip: &ClipColorNode,
    ) -> Result<ResolvedColor, ColorInheritError> {
        if let Some(lane_id) = &clip.lane_id {
            let parent = self.resolve_lane_color(lane_id)?;
            Ok(ResolvedColor {
                color: parent.color,
                source: ColorSource::InheritedFromParentLane {
                    lane_id: lane_id.clone(),
                },
                depth: parent.depth + 1,
                is_overridden: false,
                is_synced: parent.is_synced,
            })
        } else {
            let parent = self.resolve_track_color(&clip.track_id)?;
            Ok(ResolvedColor {
                color: parent.color,
                source: ColorSource::InheritedFromTrack {
                    track_id: clip.track_id.clone(),
                },
                depth: parent.depth + 1,
                is_overridden: false,
                is_synced: parent.is_synced,
            })
        }
    }

    pub fn sync_group_color(
        &mut self,
        group_id: &str,
        new_color: RgbaColor,
        scope: CascadeScope,
        force: bool,
    ) -> Result<SyncBatchReport, ColorInheritError> {
        let (locked, policy, member_ids) = {
            let group =
                self.groups
                    .get(group_id)
                    .ok_or_else(|| ColorInheritError::GroupNotFound {
                        group_id: group_id.to_string(),
                    })?;
            (
                group.locked,
                group.sync_policy,
                group.member_track_ids.iter().cloned().collect::<Vec<_>>(),
            )
        };
        if locked {
            return Err(ColorInheritError::GroupLocked {
                group_id: group_id.to_string(),
            });
        }
        let should_force = force || matches!(policy, GroupSyncPolicy::ForceOverrideAll);
        let prev_group_color = self
            .groups
            .get(group_id)
            .and_then(|g| g.color)
            .unwrap_or(new_color);

        let mut report = SyncBatchReport {
            group_id: group_id.to_string(),
            scope,
            updated_count: 0,
            skipped_override_count: 0,
            skipped_disabled_count: 0,
            changes: Vec::new(),
        };

        if let Some(group) = self.groups.get_mut(group_id) {
            group.color = Some(new_color);
        }

        if matches!(policy, GroupSyncPolicy::Manual) && !force {
            return Ok(report);
        }

        let reason = if should_force {
            SyncReason::GroupForceOverride {
                group_id: group_id.to_string(),
            }
        } else {
            SyncReason::GroupColorPropagated {
                group_id: group_id.to_string(),
            }
        };

        for track_id in member_ids {
            let prev_track_color = self
                .resolve_track_color(&track_id)
                .map(|r| r.color)
                .unwrap_or(prev_group_color);
            let (allow_sync, mode) = match self.tracks.get(&track_id) {
                Some(t) => (t.allow_group_sync, t.mode),
                None => continue,
            };
            if !allow_sync && !should_force {
                report.skipped_disabled_count += 1;
                continue;
            }
            if matches!(mode, ColorInheritMode::Override) && !should_force {
                report.skipped_override_count += 1;
                continue;
            }
            if let Some(track) = self.tracks.get_mut(&track_id) {
                if should_force {
                    track.mode = ColorInheritMode::Inherit;
                    track.custom_color = None;
                }
                track.version += 1;
            }
            let next_track_color = self
                .resolve_track_color(&track_id)
                .map(|r| r.color)
                .unwrap_or(new_color);
            let rec = SyncChangeRecord {
                entity_kind: ColorEntityKind::Track,
                entity_id: track_id.clone(),
                previous: prev_track_color,
                next: next_track_color,
                reason: reason.clone(),
            };
            self.change_log.push(rec.clone());
            report.changes.push(rec);
            report.updated_count += 1;

            if matches!(
                scope,
                CascadeScope::TrackAndLanes | CascadeScope::FullSubtree
            ) {
                let lane_ids = self.lane_ids_for_track(&track_id)?;
                for lane_id in lane_ids {
                    let prev_lane_color = self
                        .resolve_lane_color(&lane_id)
                        .map(|r| r.color)
                        .unwrap_or(prev_track_color);
                    let lane_mode = match self.lanes.get(&lane_id) {
                        Some(l) => l.mode,
                        None => continue,
                    };
                    if matches!(lane_mode, ColorInheritMode::Override) && !should_force {
                        report.skipped_override_count += 1;
                        continue;
                    }
                    if should_force && let Some(lane) = self.lanes.get_mut(&lane_id) {
                        lane.mode = ColorInheritMode::Inherit;
                        lane.custom_color = None;
                        lane.version += 1;
                    }
                    let next_lane_color = self
                        .resolve_lane_color(&lane_id)
                        .map(|r| r.color)
                        .unwrap_or(next_track_color);
                    let rec = SyncChangeRecord {
                        entity_kind: ColorEntityKind::Lane,
                        entity_id: lane_id,
                        previous: prev_lane_color,
                        next: next_lane_color,
                        reason: reason.clone(),
                    };
                    self.change_log.push(rec.clone());
                    report.changes.push(rec);
                    report.updated_count += 1;
                }
            }

            if matches!(
                scope,
                CascadeScope::TrackAndClips | CascadeScope::FullSubtree
            ) {
                let clip_ids = self.clip_ids_for_track(&track_id)?;
                for clip_id in clip_ids {
                    let prev_clip_color = self
                        .resolve_clip_color(&clip_id)
                        .map(|r| r.color)
                        .unwrap_or(prev_track_color);
                    let clip_mode = match self.clips.get(&clip_id) {
                        Some(c) => c.mode,
                        None => continue,
                    };
                    if matches!(clip_mode, ColorInheritMode::Override) && !should_force {
                        report.skipped_override_count += 1;
                        continue;
                    }
                    if should_force && let Some(clip) = self.clips.get_mut(&clip_id) {
                        clip.mode = ColorInheritMode::Inherit;
                        clip.custom_color = None;
                        clip.version += 1;
                    }
                    let next_clip_color = self
                        .resolve_clip_color(&clip_id)
                        .map(|r| r.color)
                        .unwrap_or(next_track_color);
                    let rec = SyncChangeRecord {
                        entity_kind: ColorEntityKind::Clip,
                        entity_id: clip_id,
                        previous: prev_clip_color,
                        next: next_clip_color,
                        reason: reason.clone(),
                    };
                    self.change_log.push(rec.clone());
                    report.changes.push(rec);
                    report.updated_count += 1;
                }
            }
        }

        Ok(report)
    }

    pub fn reset_subtree_to_inherit(
        &mut self,
        track_id: &str,
        include_lanes: bool,
        include_clips: bool,
    ) -> Result<usize, ColorInheritError> {
        if !self.tracks.contains_key(track_id) {
            return Err(ColorInheritError::TrackNotFound {
                track_id: track_id.to_string(),
            });
        }
        let mut reset_count = 0;
        let prev_track = self.resolve_track_color(track_id).ok().map(|r| r.color);
        if let Some(track) = self.tracks.get_mut(track_id)
            && !matches!(track.mode, ColorInheritMode::Inherit)
        {
            track.mode = ColorInheritMode::Inherit;
            track.custom_color = None;
            track.version += 1;
            reset_count += 1;
        }
        if reset_count > 0
            && let (Some(prev), Ok(next)) = (prev_track, self.resolve_track_color(track_id))
        {
            self.change_log.push(SyncChangeRecord {
                entity_kind: ColorEntityKind::Track,
                entity_id: track_id.to_string(),
                previous: prev,
                next: next.color,
                reason: SyncReason::ResetToInherit,
            });
        }

        if include_lanes {
            for lane_id in self.lane_ids_for_track(track_id)? {
                let prev = self.resolve_lane_color(&lane_id).ok().map(|r| r.color);
                let mut changed = false;
                if let Some(lane) = self.lanes.get_mut(&lane_id)
                    && !matches!(lane.mode, ColorInheritMode::Inherit)
                {
                    lane.mode = ColorInheritMode::Inherit;
                    lane.custom_color = None;
                    lane.version += 1;
                    reset_count += 1;
                    changed = true;
                }
                if changed && let (Some(prev), Ok(next)) = (prev, self.resolve_lane_color(&lane_id))
                {
                    self.change_log.push(SyncChangeRecord {
                        entity_kind: ColorEntityKind::Lane,
                        entity_id: lane_id,
                        previous: prev,
                        next: next.color,
                        reason: SyncReason::ResetToInherit,
                    });
                }
            }
        }

        if include_clips {
            for clip_id in self.clip_ids_for_track(track_id)? {
                let prev = self.resolve_clip_color(&clip_id).ok().map(|r| r.color);
                let mut changed = false;
                if let Some(clip) = self.clips.get_mut(&clip_id)
                    && !matches!(clip.mode, ColorInheritMode::Inherit)
                {
                    clip.mode = ColorInheritMode::Inherit;
                    clip.custom_color = None;
                    clip.version += 1;
                    reset_count += 1;
                    changed = true;
                }
                if changed && let (Some(prev), Ok(next)) = (prev, self.resolve_clip_color(&clip_id))
                {
                    self.change_log.push(SyncChangeRecord {
                        entity_kind: ColorEntityKind::Clip,
                        entity_id: clip_id,
                        previous: prev,
                        next: next.color,
                        reason: SyncReason::ResetToInherit,
                    });
                }
            }
        }

        Ok(reset_count)
    }

    pub fn auto_assign_palette_colors(&mut self) -> Result<usize, ColorInheritError> {
        let palette = self.active_palette()?.clone();
        let mut used = BTreeSet::new();
        let mut assigned = 0;
        let track_ids: Vec<String> = self.tracks.keys().cloned().collect();
        for track_id in &track_ids {
            if let Some(track) = self.tracks.get(track_id)
                && let Some(slot) = track.palette_slot
            {
                used.insert(palette.color_at_wrapping(slot));
            }
        }
        for track_id in track_ids {
            let needs_slot = self
                .tracks
                .get(&track_id)
                .map(|t| t.palette_slot.is_none() && !matches!(t.mode, ColorInheritMode::Override))
                .unwrap_or(false);
            if needs_slot {
                let chosen = palette.next_unused_color(&used);
                let slot_index = palette
                    .colors
                    .iter()
                    .position(|c| *c == chosen)
                    .unwrap_or(0);
                let prev = self
                    .resolve_track_color(&track_id)
                    .map(|r| r.color)
                    .unwrap_or(palette.default_color);
                if let Some(track) = self.tracks.get_mut(&track_id) {
                    track.palette_slot = Some(slot_index);
                    track.version += 1;
                }
                used.insert(chosen);
                assigned += 1;
                self.change_log.push(SyncChangeRecord {
                    entity_kind: ColorEntityKind::Track,
                    entity_id: track_id,
                    previous: prev,
                    next: chosen,
                    reason: SyncReason::AutoPaletteAssigned {
                        palette_id: palette.id.clone(),
                    },
                });
            }
        }
        Ok(assigned)
    }

    pub fn resolve_conflict(
        &mut self,
        track_id: &str,
        resolution: ConflictResolution,
    ) -> Result<ResolvedColor, ColorInheritError> {
        let prev = self.resolve_track_color(track_id)?;
        match resolution {
            ConflictResolution::KeepLocalOverride => Ok(prev),
            ConflictResolution::PreferGroupColor | ConflictResolution::PreferParentTrack => {
                if let Some(track) = self.tracks.get_mut(track_id) {
                    track.mode = ColorInheritMode::Inherit;
                    track.custom_color = None;
                    track.version += 1;
                }
                let next = self.resolve_track_color(track_id)?;
                self.change_log.push(SyncChangeRecord {
                    entity_kind: ColorEntityKind::Track,
                    entity_id: track_id.to_string(),
                    previous: prev.color,
                    next: next.color,
                    reason: SyncReason::ConflictResolved { resolution },
                });
                Ok(next)
            }
        }
    }

    pub fn audit(
        &self,
        background: RgbaColor,
        min_contrast_x100: u32,
    ) -> Result<PaletteAuditReport, ColorInheritError> {
        let mut report = PaletteAuditReport {
            total_groups: self.groups.len(),
            total_tracks: self.tracks.len(),
            total_lanes: self.lanes.len(),
            total_clips: self.clips.len(),
            override_count: 0,
            inherited_count: 0,
            palette_auto_count: 0,
            low_contrast_warnings: Vec::new(),
        };

        for track_id in self.tracks.keys() {
            let resolved = self.resolve_track_color(track_id)?;
            tally_source(&mut report, &resolved);
            check_contrast(
                &mut report,
                ColorEntityKind::Track,
                track_id,
                resolved.color,
                background,
                min_contrast_x100,
            );
        }
        for lane_id in self.lanes.keys() {
            let resolved = self.resolve_lane_color(lane_id)?;
            tally_source(&mut report, &resolved);
            check_contrast(
                &mut report,
                ColorEntityKind::Lane,
                lane_id,
                resolved.color,
                background,
                min_contrast_x100,
            );
        }
        for clip_id in self.clips.keys() {
            let resolved = self.resolve_clip_color(clip_id)?;
            tally_source(&mut report, &resolved);
            check_contrast(
                &mut report,
                ColorEntityKind::Clip,
                clip_id,
                resolved.color,
                background,
                min_contrast_x100,
            );
        }

        Ok(report)
    }

    pub fn change_log(&self) -> &[SyncChangeRecord] {
        &self.change_log
    }

    pub fn clear_change_log(&mut self) {
        self.change_log.clear();
    }

    pub fn track_ids_in_group(&self, group_id: &str) -> Result<Vec<String>, ColorInheritError> {
        let group = self
            .groups
            .get(group_id)
            .ok_or_else(|| ColorInheritError::GroupNotFound {
                group_id: group_id.to_string(),
            })?;
        Ok(group.member_track_ids.iter().cloned().collect())
    }

    pub fn lane_ids_for_track(&self, track_id: &str) -> Result<Vec<String>, ColorInheritError> {
        if !self.tracks.contains_key(track_id) {
            return Err(ColorInheritError::TrackNotFound {
                track_id: track_id.to_string(),
            });
        }
        Ok(self
            .lanes
            .values()
            .filter(|l| l.track_id == track_id)
            .map(|l| l.id.clone())
            .collect())
    }

    pub fn clip_ids_for_track(&self, track_id: &str) -> Result<Vec<String>, ColorInheritError> {
        if !self.tracks.contains_key(track_id) {
            return Err(ColorInheritError::TrackNotFound {
                track_id: track_id.to_string(),
            });
        }
        Ok(self
            .clips
            .values()
            .filter(|c| c.track_id == track_id)
            .map(|c| c.id.clone())
            .collect())
    }
}

fn tally_source(report: &mut PaletteAuditReport, resolved: &ResolvedColor) {
    match resolved.source {
        ColorSource::CustomOverride { .. } => report.override_count += 1,
        ColorSource::PaletteAuto { .. } => report.palette_auto_count += 1,
        ColorSource::InheritedFromGroup { .. }
        | ColorSource::InheritedFromTrack { .. }
        | ColorSource::InheritedFromParentLane { .. } => report.inherited_count += 1,
    }
}

fn check_contrast(
    report: &mut PaletteAuditReport,
    entity_kind: ColorEntityKind,
    entity_id: &str,
    foreground: RgbaColor,
    background: RgbaColor,
    required_x100: u32,
) {
    let ratio_x100 = foreground.contrast_ratio_x100(background);
    if ratio_x100 < required_x100 {
        report.low_contrast_warnings.push(ContrastWarning {
            entity_kind,
            entity_id: entity_id.to_string(),
            foreground,
            background,
            ratio_x100,
            required_x100,
        });
    }
}

#[cfg(test)]
mod tests;
