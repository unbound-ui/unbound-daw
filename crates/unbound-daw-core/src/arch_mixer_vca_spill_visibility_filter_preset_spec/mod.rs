use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VcaSpillError {
    EmptyIdentifier {
        field: String,
    },
    EmptyName {
        target: String,
    },
    DuplicateTrack {
        track_id: String,
    },
    DuplicateVca {
        vca_id: String,
    },
    DuplicatePreset {
        preset_id: String,
    },
    DuplicateSnapshot {
        snapshot_id: String,
    },
    TrackNotFound {
        track_id: String,
    },
    VcaNotFound {
        vca_id: String,
    },
    PresetNotFound {
        preset_id: String,
    },
    SnapshotNotFound {
        snapshot_id: String,
    },
    InvalidVcaMasterRole {
        vca_id: String,
        track_id: String,
    },
    VcaCycleDetected {
        vca_id: String,
    },
    MaxNestingDepthExceeded {
        vca_id: String,
        max_depth: usize,
    },
    CapacityExceeded {
        resource: String,
        limit: usize,
    },
    InvalidGainRange {
        min_tenths_db: i32,
        max_tenths_db: i32,
    },
    EmptyFilterRules {
        preset_id: String,
    },
    BuiltinPresetImmutable {
        preset_id: String,
    },
    SpillStackEmpty,
    TrackStillReferencedByVca {
        track_id: String,
        vca_id: String,
    },
    InvalidLimit {
        field: String,
    },
    SelfNestingForbidden {
        vca_id: String,
    },
}

impl fmt::Display for VcaSpillError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "标识符字段不能为空：{field}")
            }
            Self::EmptyName { target } => {
                write!(f, "显示名称不能为空：{target}")
            }
            Self::DuplicateTrack { track_id } => {
                write!(f, "轨道已存在：{track_id}")
            }
            Self::DuplicateVca { vca_id } => {
                write!(f, "VCA 分组已存在：{vca_id}")
            }
            Self::DuplicatePreset { preset_id } => {
                write!(f, "筛选预设已存在：{preset_id}")
            }
            Self::DuplicateSnapshot { snapshot_id } => {
                write!(f, "可见性快照已存在：{snapshot_id}")
            }
            Self::TrackNotFound { track_id } => {
                write!(f, "未找到轨道：{track_id}")
            }
            Self::VcaNotFound { vca_id } => {
                write!(f, "未找到 VCA 分组：{vca_id}")
            }
            Self::PresetNotFound { preset_id } => {
                write!(f, "未找到筛选预设：{preset_id}")
            }
            Self::SnapshotNotFound { snapshot_id } => {
                write!(f, "未找到可见性快照：{snapshot_id}")
            }
            Self::InvalidVcaMasterRole { vca_id, track_id } => {
                write!(
                    f,
                    "VCA 分组 {vca_id} 的主控轨道 {track_id} 必须为 VCA 主控角色"
                )
            }
            Self::VcaCycleDetected { vca_id } => {
                write!(f, "检测到 VCA 嵌套循环引用：{vca_id}")
            }
            Self::MaxNestingDepthExceeded { vca_id, max_depth } => {
                write!(f, "VCA 分组 {vca_id} 嵌套层级超过上限：{max_depth}")
            }
            Self::CapacityExceeded { resource, limit } => {
                write!(f, "{resource} 数量超过上限：{limit}")
            }
            Self::InvalidGainRange {
                min_tenths_db,
                max_tenths_db,
            } => {
                write!(
                    f,
                    "增益范围无效：最小值 {min_tenths_db} 大于最大值 {max_tenths_db}"
                )
            }
            Self::EmptyFilterRules { preset_id } => {
                write!(f, "筛选预设 {preset_id} 至少需要一条筛选规则")
            }
            Self::BuiltinPresetImmutable { preset_id } => {
                write!(f, "内置筛选预设不可修改或删除：{preset_id}")
            }
            Self::SpillStackEmpty => {
                write!(f, "当前没有可退出的 VCA 展开层级")
            }
            Self::TrackStillReferencedByVca { track_id, vca_id } => {
                write!(f, "轨道 {track_id} 仍被 VCA 分组 {vca_id} 作为主控轨道引用")
            }
            Self::InvalidLimit { field } => {
                write!(f, "容量限制参数必须大于零：{field}")
            }
            Self::SelfNestingForbidden { vca_id } => {
                write!(f, "VCA 分组不能将自身作为嵌套子分组：{vca_id}")
            }
        }
    }
}

impl std::error::Error for VcaSpillError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackRole {
    Audio,
    Instrument,
    AuxBus,
    VcaMaster,
    Folder,
    Master,
    Midi,
    EffectsReturn,
}

impl TrackRole {
    pub fn sort_rank(self) -> usize {
        match self {
            Self::Audio => 0,
            Self::Instrument => 1,
            Self::Midi => 2,
            Self::Folder => 3,
            Self::AuxBus => 4,
            Self::EffectsReturn => 5,
            Self::VcaMaster => 6,
            Self::Master => 7,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Audio => "音频轨",
            Self::Instrument => "乐器轨",
            Self::AuxBus => "辅助母线",
            Self::VcaMaster => "VCA 主控",
            Self::Folder => "文件夹轨",
            Self::Master => "总输出",
            Self::Midi => "MIDI 轨",
            Self::EffectsReturn => "效果返回",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackFlag {
    Armed,
    Muted,
    Soloed,
    Selected,
    AutomationActive,
    HasInserts,
    HasSends,
    Pinned,
    HiddenByUser,
    Frozen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpillMode {
    Exclusive,
    Additive,
    Overlay,
    Nested,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpillSortOrder {
    ConsoleOrder,
    MemberName,
    TrackRole,
    GainDescending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FilterLogic {
    All,
    Any,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterRule {
    RoleIn(BTreeSet<TrackRole>),
    FlagAll(BTreeSet<TrackFlag>),
    FlagNone(BTreeSet<TrackFlag>),
    NameContains(String),
    ColorTagIn(BTreeSet<String>),
    VcaMemberOf(String),
    GainRangeDb {
        min_tenths_db: i32,
        max_tenths_db: i32,
    },
    TrackIdIn(BTreeSet<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackChannel {
    pub id: String,
    pub name: String,
    pub role: TrackRole,
    pub console_order: usize,
    pub color_tag: String,
    pub gain_tenths_db: i32,
    pub flags: BTreeSet<TrackFlag>,
    pub vca_parents: BTreeSet<String>,
    pub pinned: bool,
    pub locked_visible: bool,
}

impl TrackChannel {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        role: TrackRole,
        console_order: usize,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            role,
            console_order,
            color_tag: String::new(),
            gain_tenths_db: 0,
            flags: BTreeSet::new(),
            vca_parents: BTreeSet::new(),
            pinned: false,
            locked_visible: false,
        }
    }

    pub fn is_pinned(&self) -> bool {
        self.pinned || self.flags.contains(&TrackFlag::Pinned)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VcaGroup {
    pub id: String,
    pub label: String,
    pub master_track_id: String,
    pub member_track_ids: BTreeSet<String>,
    pub nested_child_vca_ids: BTreeSet<String>,
    pub default_mode: SpillMode,
    pub default_sort: SpillSortOrder,
    pub include_master_strip: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibilityPreset {
    pub id: String,
    pub name: String,
    pub category: String,
    pub builtin: bool,
    pub logic: FilterLogic,
    pub rules: Vec<FilterRule>,
    pub always_show_pinned: bool,
    pub always_show_master: bool,
    pub respect_locked_visible: bool,
    pub default_spill_vca_id: Option<String>,
    pub default_spill_mode: SpillMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpillFrame {
    pub vca_id: String,
    pub mode: SpillMode,
    pub sort_order: SpillSortOrder,
    pub resolved_members: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelVisibilityEntry {
    pub track_id: String,
    pub visible: bool,
    pub reason_tag: String,
    pub display_order: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibilityPlan {
    pub visible_track_ids: Vec<String>,
    pub hidden_track_ids: Vec<String>,
    pub entries: Vec<ChannelVisibilityEntry>,
    pub active_vca_ids: Vec<String>,
    pub active_preset_id: Option<String>,
    pub spill_depth: usize,
    pub pinned_count: usize,
    pub locked_visible_count: usize,
    pub summary_digest: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibilityDiff {
    pub newly_shown: Vec<String>,
    pub newly_hidden: Vec<String>,
    pub reordered: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibilitySnapshot {
    pub id: String,
    pub active_preset_id: Option<String>,
    pub spill_stack: Vec<SpillFrame>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixerSpillAuditReport {
    pub track_count: usize,
    pub vca_count: usize,
    pub preset_count: usize,
    pub orphan_vca_members: Vec<(String, String)>,
    pub missing_nested_vcas: Vec<(String, String)>,
    pub dangling_preset_vcas: Vec<(String, String)>,
    pub max_observed_depth: usize,
    pub healthy: bool,
}

#[derive(Debug, Clone)]
pub struct MixerSpillCoordinator {
    tracks: BTreeMap<String, TrackChannel>,
    vcas: BTreeMap<String, VcaGroup>,
    presets: BTreeMap<String, VisibilityPreset>,
    spill_stack: Vec<SpillFrame>,
    active_preset_id: Option<String>,
    snapshots: BTreeMap<String, VisibilitySnapshot>,
    max_tracks: usize,
    max_vcas: usize,
    max_presets: usize,
    max_spill_depth: usize,
}

impl Default for MixerSpillCoordinator {
    fn default() -> Self {
        Self::new()
    }
}

impl MixerSpillCoordinator {
    pub fn new() -> Self {
        Self {
            tracks: BTreeMap::new(),
            vcas: BTreeMap::new(),
            presets: BTreeMap::new(),
            spill_stack: Vec::new(),
            active_preset_id: None,
            snapshots: BTreeMap::new(),
            max_tracks: 2048,
            max_vcas: 256,
            max_presets: 256,
            max_spill_depth: 16,
        }
    }

    pub fn with_limits(
        max_tracks: usize,
        max_vcas: usize,
        max_presets: usize,
        max_spill_depth: usize,
    ) -> Result<Self, VcaSpillError> {
        if max_tracks == 0 {
            return Err(VcaSpillError::InvalidLimit {
                field: String::from("轨道上限"),
            });
        }
        if max_vcas == 0 {
            return Err(VcaSpillError::InvalidLimit {
                field: String::from("VCA 分组上限"),
            });
        }
        if max_presets == 0 {
            return Err(VcaSpillError::InvalidLimit {
                field: String::from("预设上限"),
            });
        }
        if max_spill_depth == 0 {
            return Err(VcaSpillError::InvalidLimit {
                field: String::from("展开深度上限"),
            });
        }
        Ok(Self {
            tracks: BTreeMap::new(),
            vcas: BTreeMap::new(),
            presets: BTreeMap::new(),
            spill_stack: Vec::new(),
            active_preset_id: None,
            snapshots: BTreeMap::new(),
            max_tracks,
            max_vcas,
            max_presets,
            max_spill_depth,
        })
    }

    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    pub fn vca_count(&self) -> usize {
        self.vcas.len()
    }

    pub fn preset_count(&self) -> usize {
        self.presets.len()
    }

    pub fn spill_depth(&self) -> usize {
        self.spill_stack.len()
    }

    pub fn active_preset_id(&self) -> Option<&str> {
        self.active_preset_id.as_deref()
    }

    pub fn track(&self, track_id: &str) -> Option<&TrackChannel> {
        self.tracks.get(track_id)
    }

    pub fn vca_group(&self, vca_id: &str) -> Option<&VcaGroup> {
        self.vcas.get(vca_id)
    }

    pub fn preset(&self, preset_id: &str) -> Option<&VisibilityPreset> {
        self.presets.get(preset_id)
    }

    pub fn register_track(&mut self, track: TrackChannel) -> Result<(), VcaSpillError> {
        if track.id.trim().is_empty() {
            return Err(VcaSpillError::EmptyIdentifier {
                field: String::from("轨道标识"),
            });
        }
        if track.name.trim().is_empty() {
            return Err(VcaSpillError::EmptyName {
                target: String::from("轨道"),
            });
        }
        if self.tracks.contains_key(&track.id) {
            return Err(VcaSpillError::DuplicateTrack { track_id: track.id });
        }
        if self.tracks.len() >= self.max_tracks {
            return Err(VcaSpillError::CapacityExceeded {
                resource: String::from("轨道"),
                limit: self.max_tracks,
            });
        }
        self.tracks.insert(track.id.clone(), track);
        Ok(())
    }

    pub fn remove_track(&mut self, track_id: &str) -> Result<TrackChannel, VcaSpillError> {
        if !self.tracks.contains_key(track_id) {
            return Err(VcaSpillError::TrackNotFound {
                track_id: track_id.to_owned(),
            });
        }
        for group in self.vcas.values() {
            if group.master_track_id == track_id {
                return Err(VcaSpillError::TrackStillReferencedByVca {
                    track_id: track_id.to_owned(),
                    vca_id: group.id.clone(),
                });
            }
        }
        for group in self.vcas.values_mut() {
            group.member_track_ids.remove(track_id);
        }
        for frame in &mut self.spill_stack {
            frame.resolved_members.remove(track_id);
        }
        match self.tracks.remove(track_id) {
            Some(removed) => Ok(removed),
            None => Err(VcaSpillError::TrackNotFound {
                track_id: track_id.to_owned(),
            }),
        }
    }

    pub fn set_track_flag(
        &mut self,
        track_id: &str,
        flag: TrackFlag,
        enabled: bool,
    ) -> Result<(), VcaSpillError> {
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| VcaSpillError::TrackNotFound {
                track_id: track_id.to_owned(),
            })?;
        if enabled {
            track.flags.insert(flag);
        } else {
            track.flags.remove(&flag);
        }
        if flag == TrackFlag::Pinned {
            track.pinned = enabled;
        }
        Ok(())
    }

    pub fn set_track_pinned(&mut self, track_id: &str, pinned: bool) -> Result<(), VcaSpillError> {
        self.set_track_flag(track_id, TrackFlag::Pinned, pinned)
    }

    pub fn set_track_locked_visible(
        &mut self,
        track_id: &str,
        locked: bool,
    ) -> Result<(), VcaSpillError> {
        let track = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| VcaSpillError::TrackNotFound {
                track_id: track_id.to_owned(),
            })?;
        track.locked_visible = locked;
        Ok(())
    }

    pub fn register_vca_group(&mut self, group: VcaGroup) -> Result<(), VcaSpillError> {
        if group.id.trim().is_empty() {
            return Err(VcaSpillError::EmptyIdentifier {
                field: String::from("VCA 分组标识"),
            });
        }
        if group.label.trim().is_empty() {
            return Err(VcaSpillError::EmptyName {
                target: String::from("VCA 分组"),
            });
        }
        if self.vcas.contains_key(&group.id) {
            return Err(VcaSpillError::DuplicateVca { vca_id: group.id });
        }
        if self.vcas.len() >= self.max_vcas {
            return Err(VcaSpillError::CapacityExceeded {
                resource: String::from("VCA 分组"),
                limit: self.max_vcas,
            });
        }
        let master = self.tracks.get(&group.master_track_id).ok_or_else(|| {
            VcaSpillError::TrackNotFound {
                track_id: group.master_track_id.clone(),
            }
        })?;
        if master.role != TrackRole::VcaMaster {
            return Err(VcaSpillError::InvalidVcaMasterRole {
                vca_id: group.id,
                track_id: group.master_track_id,
            });
        }
        for member_id in &group.member_track_ids {
            if !self.tracks.contains_key(member_id) {
                return Err(VcaSpillError::TrackNotFound {
                    track_id: member_id.clone(),
                });
            }
        }
        if group.nested_child_vca_ids.contains(&group.id) {
            return Err(VcaSpillError::SelfNestingForbidden { vca_id: group.id });
        }
        for child_id in &group.nested_child_vca_ids {
            if !self.vcas.contains_key(child_id) {
                return Err(VcaSpillError::VcaNotFound {
                    vca_id: child_id.clone(),
                });
            }
        }
        let mut temp_vcas = self.vcas.clone();
        temp_vcas.insert(group.id.clone(), group.clone());
        let mut visiting = BTreeSet::new();
        let mut visited = BTreeSet::new();
        Self::validate_vca_dag(
            &temp_vcas,
            &group.id,
            1,
            self.max_spill_depth,
            &mut visiting,
            &mut visited,
        )?;

        for member_id in &group.member_track_ids {
            if let Some(track) = self.tracks.get_mut(member_id) {
                track.vca_parents.insert(group.id.clone());
            }
        }
        self.vcas.insert(group.id.clone(), group);
        Ok(())
    }

    pub fn link_nested_vca(
        &mut self,
        parent_vca_id: &str,
        child_vca_id: &str,
    ) -> Result<(), VcaSpillError> {
        if parent_vca_id == child_vca_id {
            return Err(VcaSpillError::SelfNestingForbidden {
                vca_id: parent_vca_id.to_owned(),
            });
        }
        if !self.vcas.contains_key(parent_vca_id) {
            return Err(VcaSpillError::VcaNotFound {
                vca_id: parent_vca_id.to_owned(),
            });
        }
        if !self.vcas.contains_key(child_vca_id) {
            return Err(VcaSpillError::VcaNotFound {
                vca_id: child_vca_id.to_owned(),
            });
        }
        let mut temp_vcas = self.vcas.clone();
        if let Some(parent) = temp_vcas.get_mut(parent_vca_id) {
            parent.nested_child_vca_ids.insert(child_vca_id.to_owned());
        }
        for key in temp_vcas.keys() {
            let mut visiting = BTreeSet::new();
            let mut visited = BTreeSet::new();
            Self::validate_vca_dag(
                &temp_vcas,
                key,
                1,
                self.max_spill_depth,
                &mut visiting,
                &mut visited,
            )?;
        }
        if let Some(parent) = self.vcas.get_mut(parent_vca_id) {
            parent.nested_child_vca_ids.insert(child_vca_id.to_owned());
        }
        Ok(())
    }

    pub fn assign_track_to_vca(
        &mut self,
        vca_id: &str,
        track_id: &str,
    ) -> Result<(), VcaSpillError> {
        if !self.vcas.contains_key(vca_id) {
            return Err(VcaSpillError::VcaNotFound {
                vca_id: vca_id.to_owned(),
            });
        }
        if !self.tracks.contains_key(track_id) {
            return Err(VcaSpillError::TrackNotFound {
                track_id: track_id.to_owned(),
            });
        }
        if let Some(group) = self.vcas.get_mut(vca_id) {
            group.member_track_ids.insert(track_id.to_owned());
        }
        if let Some(track) = self.tracks.get_mut(track_id) {
            track.vca_parents.insert(vca_id.to_owned());
        }
        Ok(())
    }

    pub fn unassign_track_from_vca(
        &mut self,
        vca_id: &str,
        track_id: &str,
    ) -> Result<(), VcaSpillError> {
        if !self.vcas.contains_key(vca_id) {
            return Err(VcaSpillError::VcaNotFound {
                vca_id: vca_id.to_owned(),
            });
        }
        if !self.tracks.contains_key(track_id) {
            return Err(VcaSpillError::TrackNotFound {
                track_id: track_id.to_owned(),
            });
        }
        if let Some(group) = self.vcas.get_mut(vca_id) {
            group.member_track_ids.remove(track_id);
        }
        if let Some(track) = self.tracks.get_mut(track_id) {
            track.vca_parents.remove(vca_id);
        }
        Ok(())
    }

    pub fn collect_vca_members(
        &self,
        vca_id: &str,
        nested: bool,
    ) -> Result<BTreeSet<String>, VcaSpillError> {
        let mut out = BTreeSet::new();
        let mut visited_vcas = BTreeSet::new();
        self.collect_vca_members_inner(vca_id, nested, &mut visited_vcas, &mut out)?;
        Ok(out)
    }

    fn collect_vca_members_inner(
        &self,
        vca_id: &str,
        nested: bool,
        visited_vcas: &mut BTreeSet<String>,
        out: &mut BTreeSet<String>,
    ) -> Result<(), VcaSpillError> {
        if !visited_vcas.insert(vca_id.to_owned()) {
            return Err(VcaSpillError::VcaCycleDetected {
                vca_id: vca_id.to_owned(),
            });
        }
        let group = self
            .vcas
            .get(vca_id)
            .ok_or_else(|| VcaSpillError::VcaNotFound {
                vca_id: vca_id.to_owned(),
            })?;
        if group.include_master_strip {
            out.insert(group.master_track_id.clone());
        }
        for member_id in &group.member_track_ids {
            out.insert(member_id.clone());
        }
        if nested {
            for child_id in &group.nested_child_vca_ids {
                self.collect_vca_members_inner(child_id, true, visited_vcas, out)?;
            }
        }
        visited_vcas.remove(vca_id);
        Ok(())
    }

    pub fn register_preset(&mut self, preset: VisibilityPreset) -> Result<(), VcaSpillError> {
        self.validate_preset(&preset)?;
        if self.presets.contains_key(&preset.id) {
            return Err(VcaSpillError::DuplicatePreset {
                preset_id: preset.id,
            });
        }
        if self.presets.len() >= self.max_presets {
            return Err(VcaSpillError::CapacityExceeded {
                resource: String::from("筛选预设"),
                limit: self.max_presets,
            });
        }
        self.presets.insert(preset.id.clone(), preset);
        Ok(())
    }

    pub fn update_preset(&mut self, preset: VisibilityPreset) -> Result<(), VcaSpillError> {
        let existing =
            self.presets
                .get(&preset.id)
                .ok_or_else(|| VcaSpillError::PresetNotFound {
                    preset_id: preset.id.clone(),
                })?;
        if existing.builtin {
            return Err(VcaSpillError::BuiltinPresetImmutable {
                preset_id: preset.id,
            });
        }
        self.validate_preset(&preset)?;
        self.presets.insert(preset.id.clone(), preset);
        Ok(())
    }

    pub fn remove_preset(&mut self, preset_id: &str) -> Result<VisibilityPreset, VcaSpillError> {
        let existing =
            self.presets
                .get(preset_id)
                .ok_or_else(|| VcaSpillError::PresetNotFound {
                    preset_id: preset_id.to_owned(),
                })?;
        if existing.builtin {
            return Err(VcaSpillError::BuiltinPresetImmutable {
                preset_id: preset_id.to_owned(),
            });
        }
        if self.active_preset_id.as_deref() == Some(preset_id) {
            self.active_preset_id = None;
        }
        match self.presets.remove(preset_id) {
            Some(removed) => Ok(removed),
            None => Err(VcaSpillError::PresetNotFound {
                preset_id: preset_id.to_owned(),
            }),
        }
    }

    pub fn register_builtin_presets(&mut self) -> Result<usize, VcaSpillError> {
        let builtins = vec![
            Self::make_builtin_role_preset(
                "builtin.all_audio_instruments",
                "仅音频与乐器轨",
                "编排",
                vec![TrackRole::Audio, TrackRole::Instrument],
            ),
            Self::make_builtin_role_preset(
                "builtin.buses_and_returns",
                "仅母线与效果返回",
                "混音",
                vec![TrackRole::AuxBus, TrackRole::EffectsReturn],
            ),
            Self::make_builtin_role_preset(
                "builtin.vca_masters",
                "仅 VCA 主控轨",
                "混音",
                vec![TrackRole::VcaMaster],
            ),
            Self::make_builtin_flag_preset(
                "builtin.armed",
                "仅录音待命轨",
                "录音",
                TrackFlag::Armed,
            ),
            Self::make_builtin_flag_preset("builtin.muted", "仅已静音轨", "诊断", TrackFlag::Muted),
            Self::make_builtin_flag_preset(
                "builtin.soloed",
                "仅已独奏轨",
                "诊断",
                TrackFlag::Soloed,
            ),
            Self::make_builtin_flag_preset(
                "builtin.automation_active",
                "仅激活自动化轨",
                "自动化",
                TrackFlag::AutomationActive,
            ),
        ];
        let mut added = 0;
        for preset in builtins {
            if !self.presets.contains_key(&preset.id) {
                self.register_preset(preset)?;
                added += 1;
            }
        }
        Ok(added)
    }

    pub fn enter_spill(
        &mut self,
        vca_id: &str,
        mode: SpillMode,
        sort_order: SpillSortOrder,
    ) -> Result<VisibilityPlan, VcaSpillError> {
        if self.spill_stack.len() >= self.max_spill_depth {
            return Err(VcaSpillError::MaxNestingDepthExceeded {
                vca_id: vca_id.to_owned(),
                max_depth: self.max_spill_depth,
            });
        }
        let nested = mode == SpillMode::Nested;
        let resolved_members = self.collect_vca_members(vca_id, nested)?;
        self.spill_stack.push(SpillFrame {
            vca_id: vca_id.to_owned(),
            mode,
            sort_order,
            resolved_members,
        });
        Ok(self.evaluate_plan())
    }

    pub fn exit_spill(&mut self) -> Result<VisibilityPlan, VcaSpillError> {
        if self.spill_stack.pop().is_none() {
            return Err(VcaSpillError::SpillStackEmpty);
        }
        Ok(self.evaluate_plan())
    }

    pub fn clear_spills(&mut self) -> VisibilityPlan {
        self.spill_stack.clear();
        self.evaluate_plan()
    }

    pub fn apply_preset(&mut self, preset_id: &str) -> Result<VisibilityPlan, VcaSpillError> {
        if !self.presets.contains_key(preset_id) {
            return Err(VcaSpillError::PresetNotFound {
                preset_id: preset_id.to_owned(),
            });
        }
        self.active_preset_id = Some(preset_id.to_owned());
        Ok(self.evaluate_plan())
    }

    pub fn clear_preset(&mut self) -> VisibilityPlan {
        self.active_preset_id = None;
        self.evaluate_plan()
    }

    pub fn save_snapshot(
        &mut self,
        snapshot_id: &str,
    ) -> Result<VisibilitySnapshot, VcaSpillError> {
        if snapshot_id.trim().is_empty() {
            return Err(VcaSpillError::EmptyIdentifier {
                field: String::from("快照标识"),
            });
        }
        if self.snapshots.contains_key(snapshot_id) {
            return Err(VcaSpillError::DuplicateSnapshot {
                snapshot_id: snapshot_id.to_owned(),
            });
        }
        let snapshot = VisibilitySnapshot {
            id: snapshot_id.to_owned(),
            active_preset_id: self.active_preset_id.clone(),
            spill_stack: self.spill_stack.clone(),
        };
        self.snapshots
            .insert(snapshot_id.to_owned(), snapshot.clone());
        Ok(snapshot)
    }

    pub fn restore_snapshot(&mut self, snapshot_id: &str) -> Result<VisibilityPlan, VcaSpillError> {
        let snapshot = self
            .snapshots
            .get(snapshot_id)
            .ok_or_else(|| VcaSpillError::SnapshotNotFound {
                snapshot_id: snapshot_id.to_owned(),
            })?
            .clone();
        self.active_preset_id = snapshot.active_preset_id;
        self.spill_stack = snapshot.spill_stack;
        Ok(self.evaluate_plan())
    }

    pub fn evaluate_plan(&self) -> VisibilityPlan {
        let active_preset = self
            .active_preset_id
            .as_ref()
            .and_then(|id| self.presets.get(id));

        let mut spill_union: BTreeSet<String> = BTreeSet::new();
        let mut active_vca_ids: Vec<String> = Vec::new();
        let mut top_sort_order = SpillSortOrder::ConsoleOrder;
        let mut spill_active = false;
        let mut overlay_active = false;

        if !self.spill_stack.is_empty() {
            spill_active = true;
            for frame in &self.spill_stack {
                active_vca_ids.push(frame.vca_id.clone());
                top_sort_order = frame.sort_order;
                match frame.mode {
                    SpillMode::Exclusive | SpillMode::Nested => {
                        spill_union = frame.resolved_members.clone();
                        overlay_active = false;
                    }
                    SpillMode::Additive => {
                        for id in &frame.resolved_members {
                            spill_union.insert(id.clone());
                        }
                    }
                    SpillMode::Overlay => {
                        for id in &frame.resolved_members {
                            spill_union.insert(id.clone());
                        }
                        overlay_active = true;
                    }
                }
            }
        }

        let always_show_pinned = active_preset.map(|p| p.always_show_pinned).unwrap_or(true);
        let always_show_master = active_preset.map(|p| p.always_show_master).unwrap_or(true);
        let respect_locked = active_preset
            .map(|p| p.respect_locked_visible)
            .unwrap_or(true);

        let mut ordered_tracks: Vec<&TrackChannel> = self.tracks.values().collect();
        ordered_tracks.sort_by(|a, b| match top_sort_order {
            SpillSortOrder::ConsoleOrder => a
                .console_order
                .cmp(&b.console_order)
                .then_with(|| a.id.cmp(&b.id)),
            SpillSortOrder::MemberName => a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)),
            SpillSortOrder::TrackRole => a
                .role
                .sort_rank()
                .cmp(&b.role.sort_rank())
                .then_with(|| a.console_order.cmp(&b.console_order))
                .then_with(|| a.id.cmp(&b.id)),
            SpillSortOrder::GainDescending => b
                .gain_tenths_db
                .cmp(&a.gain_tenths_db)
                .then_with(|| a.console_order.cmp(&b.console_order))
                .then_with(|| a.id.cmp(&b.id)),
        });

        let mut visible_track_ids = Vec::new();
        let mut hidden_track_ids = Vec::new();
        let mut entries = Vec::with_capacity(ordered_tracks.len());
        let mut pinned_count = 0;
        let mut locked_visible_count = 0;
        let mut visible_order = 0;

        for track in ordered_tracks {
            let is_pinned = track.is_pinned();
            let is_master = track.role == TrackRole::Master;
            let user_hidden = track.flags.contains(&TrackFlag::HiddenByUser);

            if is_pinned {
                pinned_count += 1;
            }
            if track.locked_visible {
                locked_visible_count += 1;
            }

            let (visible, reason_tag) = if respect_locked && track.locked_visible {
                (true, "锁定可见")
            } else if always_show_master && is_master {
                (true, "总输出常显")
            } else if (always_show_pinned || overlay_active) && is_pinned {
                (true, "固定轨道")
            } else if user_hidden {
                (false, "用户隐藏")
            } else if spill_active {
                if spill_union.contains(&track.id) {
                    if let Some(preset) = active_preset {
                        if Self::matches_preset(track, preset) {
                            (true, "VCA展开与预设命中")
                        } else {
                            (false, "未命中筛选预设")
                        }
                    } else {
                        (true, "VCA展开成员")
                    }
                } else {
                    (false, "未在展开集合中")
                }
            } else if let Some(preset) = active_preset {
                if Self::matches_preset(track, preset) {
                    (true, "筛选预设命中")
                } else {
                    (false, "未命中筛选预设")
                }
            } else {
                (true, "默认可见")
            };

            let display_order = if visible {
                let current = visible_order;
                visible_order += 1;
                visible_track_ids.push(track.id.clone());
                current
            } else {
                hidden_track_ids.push(track.id.clone());
                usize::MAX
            };

            entries.push(ChannelVisibilityEntry {
                track_id: track.id.clone(),
                visible,
                reason_tag: reason_tag.to_owned(),
                display_order,
            });
        }

        let summary_digest = Self::compute_digest(
            &visible_track_ids,
            &hidden_track_ids,
            &active_vca_ids,
            self.active_preset_id.as_deref(),
        );

        VisibilityPlan {
            visible_track_ids,
            hidden_track_ids,
            entries,
            active_vca_ids,
            active_preset_id: self.active_preset_id.clone(),
            spill_depth: self.spill_stack.len(),
            pinned_count,
            locked_visible_count,
            summary_digest,
        }
    }

    pub fn diff_plans(before: &VisibilityPlan, after: &VisibilityPlan) -> VisibilityDiff {
        let before_vis: BTreeSet<&str> = before
            .visible_track_ids
            .iter()
            .map(String::as_str)
            .collect();
        let after_vis: BTreeSet<&str> =
            after.visible_track_ids.iter().map(String::as_str).collect();

        let newly_shown: Vec<String> = after
            .visible_track_ids
            .iter()
            .filter(|id| !before_vis.contains(id.as_str()))
            .cloned()
            .collect();
        let newly_hidden: Vec<String> = before
            .visible_track_ids
            .iter()
            .filter(|id| !after_vis.contains(id.as_str()))
            .cloned()
            .collect();

        let mut before_pos: BTreeMap<&str, usize> = BTreeMap::new();
        for (idx, id) in before.visible_track_ids.iter().enumerate() {
            before_pos.insert(id.as_str(), idx);
        }
        let mut reordered = Vec::new();
        for (idx, id) in after.visible_track_ids.iter().enumerate() {
            if let Some(prev) = before_pos.get(id.as_str()) {
                if *prev != idx {
                    reordered.push(id.clone());
                }
            }
        }

        VisibilityDiff {
            newly_shown,
            newly_hidden,
            reordered,
        }
    }

    pub fn audit(&self) -> MixerSpillAuditReport {
        let mut orphan_vca_members = Vec::new();
        let mut missing_nested_vcas = Vec::new();
        let mut dangling_preset_vcas = Vec::new();
        let mut max_observed_depth = 0;

        for group in self.vcas.values() {
            for member_id in &group.member_track_ids {
                if !self.tracks.contains_key(member_id) {
                    orphan_vca_members.push((group.id.clone(), member_id.clone()));
                }
            }
            for child_id in &group.nested_child_vca_ids {
                if !self.vcas.contains_key(child_id) {
                    missing_nested_vcas.push((group.id.clone(), child_id.clone()));
                }
            }
            let mut visiting = BTreeSet::new();
            let depth = Self::measure_depth(&self.vcas, &group.id, &mut visiting);
            if depth > max_observed_depth {
                max_observed_depth = depth;
            }
        }

        for preset in self.presets.values() {
            if let Some(vca_id) = &preset.default_spill_vca_id {
                if !self.vcas.contains_key(vca_id) {
                    dangling_preset_vcas.push((preset.id.clone(), vca_id.clone()));
                }
            }
        }

        let healthy = orphan_vca_members.is_empty()
            && missing_nested_vcas.is_empty()
            && dangling_preset_vcas.is_empty()
            && max_observed_depth <= self.max_spill_depth;

        MixerSpillAuditReport {
            track_count: self.tracks.len(),
            vca_count: self.vcas.len(),
            preset_count: self.presets.len(),
            orphan_vca_members,
            missing_nested_vcas,
            dangling_preset_vcas,
            max_observed_depth,
            healthy,
        }
    }

    fn validate_preset(&self, preset: &VisibilityPreset) -> Result<(), VcaSpillError> {
        if preset.id.trim().is_empty() {
            return Err(VcaSpillError::EmptyIdentifier {
                field: String::from("预设标识"),
            });
        }
        if preset.name.trim().is_empty() {
            return Err(VcaSpillError::EmptyName {
                target: String::from("筛选预设"),
            });
        }
        if preset.rules.is_empty() {
            return Err(VcaSpillError::EmptyFilterRules {
                preset_id: preset.id.clone(),
            });
        }
        for rule in &preset.rules {
            if let FilterRule::GainRangeDb {
                min_tenths_db,
                max_tenths_db,
            } = rule
            {
                if min_tenths_db > max_tenths_db {
                    return Err(VcaSpillError::InvalidGainRange {
                        min_tenths_db: *min_tenths_db,
                        max_tenths_db: *max_tenths_db,
                    });
                }
            }
        }
        if let Some(vca_id) = &preset.default_spill_vca_id {
            if !self.vcas.contains_key(vca_id) {
                return Err(VcaSpillError::VcaNotFound {
                    vca_id: vca_id.clone(),
                });
            }
        }
        Ok(())
    }

    fn validate_vca_dag(
        vcas: &BTreeMap<String, VcaGroup>,
        current_id: &str,
        depth: usize,
        max_depth: usize,
        visiting: &mut BTreeSet<String>,
        visited: &mut BTreeSet<String>,
    ) -> Result<(), VcaSpillError> {
        if depth > max_depth {
            return Err(VcaSpillError::MaxNestingDepthExceeded {
                vca_id: current_id.to_owned(),
                max_depth,
            });
        }
        if visiting.contains(current_id) {
            return Err(VcaSpillError::VcaCycleDetected {
                vca_id: current_id.to_owned(),
            });
        }
        if visited.contains(current_id) {
            return Ok(());
        }
        visiting.insert(current_id.to_owned());
        if let Some(group) = vcas.get(current_id) {
            for child_id in &group.nested_child_vca_ids {
                Self::validate_vca_dag(vcas, child_id, depth + 1, max_depth, visiting, visited)?;
            }
        }
        visiting.remove(current_id);
        visited.insert(current_id.to_owned());
        Ok(())
    }

    fn measure_depth(
        vcas: &BTreeMap<String, VcaGroup>,
        current_id: &str,
        visiting: &mut BTreeSet<String>,
    ) -> usize {
        if !visiting.insert(current_id.to_owned()) {
            return 0;
        }
        let mut max_child = 0;
        if let Some(group) = vcas.get(current_id) {
            for child_id in &group.nested_child_vca_ids {
                if vcas.contains_key(child_id) {
                    let child_depth = Self::measure_depth(vcas, child_id, visiting);
                    if child_depth > max_child {
                        max_child = child_depth;
                    }
                }
            }
        }
        visiting.remove(current_id);
        1 + max_child
    }

    fn matches_preset(track: &TrackChannel, preset: &VisibilityPreset) -> bool {
        match preset.logic {
            FilterLogic::All => preset.rules.iter().all(|r| Self::matches_rule(track, r)),
            FilterLogic::Any => preset.rules.iter().any(|r| Self::matches_rule(track, r)),
        }
    }

    fn matches_rule(track: &TrackChannel, rule: &FilterRule) -> bool {
        match rule {
            FilterRule::RoleIn(roles) => roles.contains(&track.role),
            FilterRule::FlagAll(required) => required.iter().all(|f| track.flags.contains(f)),
            FilterRule::FlagNone(forbidden) => forbidden.iter().all(|f| !track.flags.contains(f)),
            FilterRule::NameContains(needle) => {
                track.name.to_lowercase().contains(&needle.to_lowercase())
            }
            FilterRule::ColorTagIn(colors) => colors.contains(&track.color_tag),
            FilterRule::VcaMemberOf(vca_id) => track.vca_parents.contains(vca_id),
            FilterRule::GainRangeDb {
                min_tenths_db,
                max_tenths_db,
            } => track.gain_tenths_db >= *min_tenths_db && track.gain_tenths_db <= *max_tenths_db,
            FilterRule::TrackIdIn(ids) => ids.contains(&track.id),
        }
    }

    fn compute_digest(
        visible: &[String],
        hidden: &[String],
        active_vcas: &[String],
        active_preset: Option<&str>,
    ) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in b"VIS" {
            hash ^= *byte as u64;
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        for id in visible {
            for byte in id.as_bytes() {
                hash ^= *byte as u64;
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
            hash ^= 0x1f;
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        for byte in b"HID" {
            hash ^= *byte as u64;
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        for id in hidden {
            for byte in id.as_bytes() {
                hash ^= *byte as u64;
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
            hash ^= 0x1e;
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        for byte in b"VCA" {
            hash ^= *byte as u64;
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        for id in active_vcas {
            for byte in id.as_bytes() {
                hash ^= *byte as u64;
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
            hash ^= 0x1d;
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        if let Some(preset_id) = active_preset {
            for byte in preset_id.as_bytes() {
                hash ^= *byte as u64;
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }
        hash
    }

    fn make_builtin_role_preset(
        id: &str,
        name: &str,
        category: &str,
        roles: Vec<TrackRole>,
    ) -> VisibilityPreset {
        let mut role_set = BTreeSet::new();
        for role in roles {
            role_set.insert(role);
        }
        VisibilityPreset {
            id: id.to_owned(),
            name: name.to_owned(),
            category: category.to_owned(),
            builtin: true,
            logic: FilterLogic::All,
            rules: vec![FilterRule::RoleIn(role_set)],
            always_show_pinned: true,
            always_show_master: true,
            respect_locked_visible: true,
            default_spill_vca_id: None,
            default_spill_mode: SpillMode::Exclusive,
        }
    }

    fn make_builtin_flag_preset(
        id: &str,
        name: &str,
        category: &str,
        flag: TrackFlag,
    ) -> VisibilityPreset {
        let mut flags = BTreeSet::new();
        flags.insert(flag);
        VisibilityPreset {
            id: id.to_owned(),
            name: name.to_owned(),
            category: category.to_owned(),
            builtin: true,
            logic: FilterLogic::All,
            rules: vec![FilterRule::FlagAll(flags)],
            always_show_pinned: true,
            always_show_master: true,
            respect_locked_visible: true,
            default_spill_vca_id: None,
            default_spill_mode: SpillMode::Exclusive,
        }
    }
}

#[cfg(test)]
mod tests;
