use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const DEFAULT_MAX_FOLDER_DEPTH: usize = 8;
const DEFAULT_MAX_TRACKS: usize = 1024;
const DEFAULT_MAX_FOLDERS: usize = 256;
const DEFAULT_MAX_CLIPS_PER_TRACK: usize = 4096;
const DEFAULT_MAX_UNDO_DEPTH: usize = 128;
const DEFAULT_GRID_TICK: u64 = 480;
const DEFAULT_MIN_CLIP_LENGTH_TICK: u64 = 1;
const MIN_TRACK_HEIGHT_PX: u16 = 24;
const MAX_TRACK_HEIGHT_PX: u16 = 512;
const DEFAULT_TRACK_HEIGHT_PX: u16 = 72;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FolderId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TransactionId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderGroupEditError {
    InvalidConfig(String),
    EmptyName(String),
    DuplicateTrack(u64),
    DuplicateFolder(u64),
    DuplicateGroup(u64),
    DuplicateClip(u64),
    TrackNotFound(u64),
    FolderNotFound(u64),
    GroupNotFound(u64),
    ClipNotFound(u64),
    FolderCycleDetected(u64),
    FolderDepthExceeded {
        folder_id: u64,
        depth: usize,
        limit: usize,
    },
    CapacityExceeded(String),
    EmptySelection,
    LockedTrackConflict(u64),
    FrozenTrackConflict(u64),
    LockedClipConflict(u64),
    InvalidRange {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidDelta(String),
    InvalidSplitPosition {
        clip_id: u64,
        split_tick: u64,
    },
    InvalidFade {
        clip_id: u64,
        fade_in: u64,
        fade_out: u64,
        length: u64,
    },
    InvalidTrackHeight {
        height_px: u16,
    },
    InvalidAutomationOffset {
        clip_id: u64,
        offset_tick: u64,
        length: u64,
    },
    ArithmeticOverflow(String),
    UndoStackEmpty,
    RedoStackEmpty,
    TransactionNotFound(u64),
    FingerprintMismatch {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for FolderGroupEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "配置无效：{}", msg),
            Self::EmptyName(kind) => write!(f, "{}名称不能为空", kind),
            Self::DuplicateTrack(id) => write!(f, "轨道编号 {} 已存在", id),
            Self::DuplicateFolder(id) => write!(f, "文件夹编号 {} 已存在", id),
            Self::DuplicateGroup(id) => write!(f, "编组编号 {} 已存在", id),
            Self::DuplicateClip(id) => write!(f, "片段编号 {} 已存在", id),
            Self::TrackNotFound(id) => write!(f, "未找到轨道编号 {}", id),
            Self::FolderNotFound(id) => write!(f, "未找到文件夹编号 {}", id),
            Self::GroupNotFound(id) => write!(f, "未找到编组编号 {}", id),
            Self::ClipNotFound(id) => write!(f, "未找到片段编号 {}", id),
            Self::FolderCycleDetected(id) => write!(f, "检测到文件夹层级循环引用，编号 {}", id),
            Self::FolderDepthExceeded {
                folder_id,
                depth,
                limit,
            } => write!(
                f,
                "文件夹编号 {} 嵌套深度 {} 超过上限 {}",
                folder_id, depth, limit
            ),
            Self::CapacityExceeded(msg) => write!(f, "超出容量上限：{}", msg),
            Self::EmptySelection => write!(f, "未选中任何目标轨道"),
            Self::LockedTrackConflict(id) => write!(f, "轨道编号 {} 已锁定，拒绝联动编辑", id),
            Self::FrozenTrackConflict(id) => write!(f, "轨道编号 {} 已冻结，拒绝时间线编辑", id),
            Self::LockedClipConflict(id) => write!(f, "片段编号 {} 已锁定，无法执行修改", id),
            Self::InvalidRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "无效时间范围：起点 {} 大于等于终点 {}",
                start_tick, end_tick
            ),
            Self::InvalidDelta(msg) => write!(f, "无效位移参数：{}", msg),
            Self::InvalidSplitPosition {
                clip_id,
                split_tick,
            } => write!(
                f,
                "片段编号 {} 的分割点 {} 不在有效内部范围",
                clip_id, split_tick
            ),
            Self::InvalidFade {
                clip_id,
                fade_in,
                fade_out,
                length,
            } => write!(
                f,
                "片段编号 {} 的淡入 {} 与淡出 {} 之和超过长度 {}",
                clip_id, fade_in, fade_out, length
            ),
            Self::InvalidTrackHeight { height_px } => {
                write!(
                    f,
                    "轨道高度 {} 像素超出允许范围 {} 至 {}",
                    height_px, MIN_TRACK_HEIGHT_PX, MAX_TRACK_HEIGHT_PX
                )
            }
            Self::InvalidAutomationOffset {
                clip_id,
                offset_tick,
                length,
            } => write!(
                f,
                "片段编号 {} 的自动化点偏移 {} 超过片段长度 {}",
                clip_id, offset_tick, length
            ),
            Self::ArithmeticOverflow(msg) => write!(f, "时间计算发生溢出：{}", msg),
            Self::UndoStackEmpty => write!(f, "撤销栈为空，无法回退"),
            Self::RedoStackEmpty => write!(f, "重做栈为空，无法恢复"),
            Self::TransactionNotFound(id) => write!(f, "未找到事务编号 {}，无法回滚", id),
            Self::FingerprintMismatch { expected, actual } => {
                write!(
                    f,
                    "状态指纹校验失败：期望 {:016x}，实际 {:016x}",
                    expected, actual
                )
            }
        }
    }
}

impl std::error::Error for FolderGroupEditError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackKind {
    Audio,
    Midi,
    Instrument,
    Bus,
    Vca,
    Automation,
}

impl TrackKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Audio => "音频轨",
            Self::Midi => "MIDI轨",
            Self::Instrument => "乐器轨",
            Self::Bus => "总线轨",
            Self::Vca => "VCA轨",
            Self::Automation => "自动化轨",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackFlags {
    pub muted: bool,
    pub soloed: bool,
    pub armed: bool,
    pub locked: bool,
    pub frozen: bool,
    pub hidden: bool,
}

impl Default for TrackFlags {
    fn default() -> Self {
        Self {
            muted: false,
            soloed: false,
            armed: false,
            locked: false,
            frozen: false,
            hidden: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EditMode {
    Slip,
    Shuffle,
    Grid,
    RippleSingle,
    RippleAll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GroupSyncAttribute {
    Cut,
    Copy,
    Delete,
    Move,
    Trim,
    Split,
    Fade,
    Mute,
    Solo,
    Color,
    Height,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderCollapseMode {
    Expanded,
    CollapsedSummary,
    CollapsedHidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockConflictPolicy {
    RejectOperation,
    SkipLockedTracks,
    BypassFolderOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurve {
    Linear,
    EqualPower,
    SCurve,
    Exponential,
    Logarithmic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipRange {
    pub start_tick: u64,
    pub length_tick: u64,
}

impl ClipRange {
    pub fn new(start_tick: u64, length_tick: u64) -> Result<Self, FolderGroupEditError> {
        if length_tick == 0 {
            return Err(FolderGroupEditError::InvalidRange {
                start_tick,
                end_tick: start_tick,
            });
        }
        start_tick.checked_add(length_tick).ok_or_else(|| {
            FolderGroupEditError::ArithmeticOverflow("片段结束位置超出整数上限".to_string())
        })?;
        Ok(Self {
            start_tick,
            length_tick,
        })
    }

    pub fn end_tick(self) -> Result<u64, FolderGroupEditError> {
        self.start_tick
            .checked_add(self.length_tick)
            .ok_or_else(|| {
                FolderGroupEditError::ArithmeticOverflow("片段结束位置计算溢出".to_string())
            })
    }

    pub fn overlaps(self, start_tick: u64, end_tick: u64) -> Result<bool, FolderGroupEditError> {
        let clip_end = self.end_tick()?;
        Ok(self.start_tick < end_tick && start_tick < clip_end)
    }

    pub fn contains_interior_tick(self, tick: u64) -> Result<bool, FolderGroupEditError> {
        let clip_end = self.end_tick()?;
        Ok(tick > self.start_tick && tick < clip_end)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipItem {
    pub id: ClipId,
    pub track_id: TrackId,
    pub name: String,
    pub range: ClipRange,
    pub source_offset_tick: u64,
    pub fade_in_tick: u64,
    pub fade_out_tick: u64,
    pub fade_in_curve: FadeCurve,
    pub fade_out_curve: FadeCurve,
    pub muted: bool,
    pub locked: bool,
    pub gain_mb: i32,
    pub automation_points: BTreeMap<u64, i32>,
}

impl ClipItem {
    pub fn validate(&self) -> Result<(), FolderGroupEditError> {
        if self.name.trim().is_empty() {
            return Err(FolderGroupEditError::EmptyName("片段".to_string()));
        }
        let _ = self.range.end_tick()?;
        let fade_sum = self
            .fade_in_tick
            .checked_add(self.fade_out_tick)
            .ok_or_else(|| {
                FolderGroupEditError::ArithmeticOverflow("淡入淡出长度相加溢出".to_string())
            })?;
        if fade_sum > self.range.length_tick {
            return Err(FolderGroupEditError::InvalidFade {
                clip_id: self.id.0,
                fade_in: self.fade_in_tick,
                fade_out: self.fade_out_tick,
                length: self.range.length_tick,
            });
        }
        for offset in self.automation_points.keys() {
            if *offset > self.range.length_tick {
                return Err(FolderGroupEditError::InvalidAutomationOffset {
                    clip_id: self.id.0,
                    offset_tick: *offset,
                    length: self.range.length_tick,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackNode {
    pub id: TrackId,
    pub name: String,
    pub kind: TrackKind,
    pub parent_folder: Option<FolderId>,
    pub order_index: u32,
    pub flags: TrackFlags,
    pub height_px: u16,
    pub color_rgb: u32,
    pub clips: BTreeMap<ClipId, ClipItem>,
}

impl TrackNode {
    pub fn new(
        id: TrackId,
        name: String,
        kind: TrackKind,
        order_index: u32,
    ) -> Result<Self, FolderGroupEditError> {
        if name.trim().is_empty() {
            return Err(FolderGroupEditError::EmptyName("轨道".to_string()));
        }
        Ok(Self {
            id,
            name,
            kind,
            parent_folder: None,
            order_index,
            flags: TrackFlags::default(),
            height_px: DEFAULT_TRACK_HEIGHT_PX,
            color_rgb: 0x3b82f6,
            clips: BTreeMap::new(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderNode {
    pub id: FolderId,
    pub name: String,
    pub parent_folder: Option<FolderId>,
    pub collapse_mode: FolderCollapseMode,
    pub order_index: u32,
    pub linked_group_id: Option<GroupId>,
    pub locked: bool,
    pub color_rgb: u32,
}

impl FolderNode {
    pub fn new(id: FolderId, name: String, order_index: u32) -> Result<Self, FolderGroupEditError> {
        if name.trim().is_empty() {
            return Err(FolderGroupEditError::EmptyName("文件夹".to_string()));
        }
        Ok(Self {
            id,
            name,
            parent_folder: None,
            collapse_mode: FolderCollapseMode::Expanded,
            order_index,
            linked_group_id: None,
            locked: false,
            color_rgb: 0x64748b,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditGroup {
    pub id: GroupId,
    pub name: String,
    pub active: bool,
    pub member_tracks: BTreeSet<TrackId>,
    pub member_folders: BTreeSet<FolderId>,
    pub synced_attrs: BTreeSet<GroupSyncAttribute>,
    pub lock_policy: LockConflictPolicy,
    pub allow_nested_folder_inherit: bool,
}

impl EditGroup {
    pub fn new(id: GroupId, name: String) -> Result<Self, FolderGroupEditError> {
        if name.trim().is_empty() {
            return Err(FolderGroupEditError::EmptyName("编组".to_string()));
        }
        let mut synced_attrs = BTreeSet::new();
        synced_attrs.insert(GroupSyncAttribute::Move);
        synced_attrs.insert(GroupSyncAttribute::Trim);
        synced_attrs.insert(GroupSyncAttribute::Split);
        synced_attrs.insert(GroupSyncAttribute::Delete);
        synced_attrs.insert(GroupSyncAttribute::Fade);
        Ok(Self {
            id,
            name,
            active: true,
            member_tracks: BTreeSet::new(),
            member_folders: BTreeSet::new(),
            synced_attrs,
            lock_policy: LockConflictPolicy::RejectOperation,
            allow_nested_folder_inherit: true,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangementSpecConfig {
    pub max_folder_depth: usize,
    pub max_tracks: usize,
    pub max_folders: usize,
    pub max_clips_per_track: usize,
    pub max_undo_depth: usize,
    pub grid_tick: u64,
    pub min_clip_length_tick: u64,
}

impl Default for ArrangementSpecConfig {
    fn default() -> Self {
        Self {
            max_folder_depth: DEFAULT_MAX_FOLDER_DEPTH,
            max_tracks: DEFAULT_MAX_TRACKS,
            max_folders: DEFAULT_MAX_FOLDERS,
            max_clips_per_track: DEFAULT_MAX_CLIPS_PER_TRACK,
            max_undo_depth: DEFAULT_MAX_UNDO_DEPTH,
            grid_tick: DEFAULT_GRID_TICK,
            min_clip_length_tick: DEFAULT_MIN_CLIP_LENGTH_TICK,
        }
    }
}

impl ArrangementSpecConfig {
    pub fn validate(&self) -> Result<(), FolderGroupEditError> {
        if self.max_folder_depth == 0 {
            return Err(FolderGroupEditError::InvalidConfig(
                "文件夹最大深度必须大于 0".to_string(),
            ));
        }
        if self.max_tracks == 0 {
            return Err(FolderGroupEditError::InvalidConfig(
                "最大轨道数必须大于 0".to_string(),
            ));
        }
        if self.max_folders == 0 {
            return Err(FolderGroupEditError::InvalidConfig(
                "最大文件夹数必须大于 0".to_string(),
            ));
        }
        if self.max_clips_per_track == 0 {
            return Err(FolderGroupEditError::InvalidConfig(
                "单轨最大片段数必须大于 0".to_string(),
            ));
        }
        if self.max_undo_depth == 0 {
            return Err(FolderGroupEditError::InvalidConfig(
                "撤销栈深度必须大于 0".to_string(),
            ));
        }
        if self.grid_tick == 0 {
            return Err(FolderGroupEditError::InvalidConfig(
                "网格刻度必须大于 0".to_string(),
            ));
        }
        if self.min_clip_length_tick == 0 {
            return Err(FolderGroupEditError::InvalidConfig(
                "最小片段长度必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderSummarySpan {
    pub folder_id: FolderId,
    pub collapse_mode: FolderCollapseMode,
    pub descendant_folder_count: usize,
    pub descendant_track_count: usize,
    pub total_clip_count: usize,
    pub muted_track_count: usize,
    pub locked_track_count: usize,
    pub frozen_track_count: usize,
    pub earliest_start_tick: Option<u64>,
    pub latest_end_tick: Option<u64>,
    pub clip_spans: Vec<(TrackId, ClipId, u64, u64)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupEditCommand {
    MoveRange {
        source_start: u64,
        source_end: u64,
        delta_tick: i64,
        mode: EditMode,
    },
    TrimLeft {
        range_start: u64,
        range_end: u64,
        new_start: u64,
    },
    TrimRight {
        range_start: u64,
        range_end: u64,
        new_end: u64,
    },
    SplitAt {
        split_tick: u64,
        next_clip_id_seed: u64,
    },
    DeleteRange {
        start_tick: u64,
        end_tick: u64,
        ripple: bool,
    },
    SetFade {
        range_start: u64,
        range_end: u64,
        fade_in_tick: u64,
        fade_out_tick: u64,
        curve: FadeCurve,
    },
    ToggleMute {
        muted: bool,
    },
    ToggleSolo {
        soloed: bool,
    },
    SetTrackColor {
        color_rgb: u32,
    },
    SetTrackHeight {
        height_px: u16,
    },
}

impl GroupEditCommand {
    pub fn sync_attribute(&self) -> GroupSyncAttribute {
        match self {
            Self::MoveRange { .. } => GroupSyncAttribute::Move,
            Self::TrimLeft { .. } | Self::TrimRight { .. } => GroupSyncAttribute::Trim,
            Self::SplitAt { .. } => GroupSyncAttribute::Split,
            Self::DeleteRange { .. } => GroupSyncAttribute::Delete,
            Self::SetFade { .. } => GroupSyncAttribute::Fade,
            Self::ToggleMute { .. } => GroupSyncAttribute::Mute,
            Self::ToggleSolo { .. } => GroupSyncAttribute::Solo,
            Self::SetTrackColor { .. } => GroupSyncAttribute::Color,
            Self::SetTrackHeight { .. } => GroupSyncAttribute::Height,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupEditPlan {
    pub transaction_id: TransactionId,
    pub sync_attribute: GroupSyncAttribute,
    pub seed_tracks: BTreeSet<TrackId>,
    pub target_tracks: BTreeSet<TrackId>,
    pub skipped_locked_tracks: BTreeSet<TrackId>,
    pub affected_clips: BTreeSet<ClipId>,
    pub before_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupEditReport {
    pub transaction_id: TransactionId,
    pub applied_tracks: usize,
    pub skipped_locked_tracks: usize,
    pub affected_clips: usize,
    pub created_clips: usize,
    pub removed_clips: usize,
    pub before_fingerprint: u64,
    pub after_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryOutcome {
    pub transaction_id: TransactionId,
    pub before_fingerprint: u64,
    pub after_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangementAuditReport {
    pub track_count: usize,
    pub folder_count: usize,
    pub group_count: usize,
    pub max_observed_depth: usize,
    pub total_clip_count: usize,
    pub locked_track_count: usize,
    pub frozen_track_count: usize,
    pub overlapping_clip_pairs: usize,
    pub empty_group_count: usize,
    pub fingerprint: u64,
}

impl ArrangementAuditReport {
    pub fn format_summary_zh(&self) -> String {
        format!(
            "编曲状态审计：轨道 {} 条，文件夹 {} 个，编组 {} 个，最大深度 {}，片段总数 {}，锁定轨 {} 条，冻结轨 {} 条，重叠片段对 {} 组，空编组 {} 个，指纹 {:016x}",
            self.track_count,
            self.folder_count,
            self.group_count,
            self.max_observed_depth,
            self.total_clip_count,
            self.locked_track_count,
            self.frozen_track_count,
            self.overlapping_clip_pairs,
            self.empty_group_count,
            self.fingerprint
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ArrangementSnapshot {
    tracks: BTreeMap<TrackId, TrackNode>,
    folders: BTreeMap<FolderId, FolderNode>,
    groups: BTreeMap<GroupId, EditGroup>,
    fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct HistoryEntry {
    transaction_id: TransactionId,
    before: ArrangementSnapshot,
    after: ArrangementSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderTrackArrangement {
    config: ArrangementSpecConfig,
    tracks: BTreeMap<TrackId, TrackNode>,
    folders: BTreeMap<FolderId, FolderNode>,
    groups: BTreeMap<GroupId, EditGroup>,
    next_tx_id: u64,
    undo_stack: Vec<HistoryEntry>,
    redo_stack: Vec<HistoryEntry>,
}

impl FolderTrackArrangement {
    pub fn new(config: ArrangementSpecConfig) -> Result<Self, FolderGroupEditError> {
        config.validate()?;
        Ok(Self {
            config,
            tracks: BTreeMap::new(),
            folders: BTreeMap::new(),
            groups: BTreeMap::new(),
            next_tx_id: 1,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    pub fn config(&self) -> &ArrangementSpecConfig {
        &self.config
    }

    pub fn tracks(&self) -> &BTreeMap<TrackId, TrackNode> {
        &self.tracks
    }

    pub fn folders(&self) -> &BTreeMap<FolderId, FolderNode> {
        &self.folders
    }

    pub fn groups(&self) -> &BTreeMap<GroupId, EditGroup> {
        &self.groups
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn add_folder(&mut self, folder: FolderNode) -> Result<(), FolderGroupEditError> {
        if self.folders.len() >= self.config.max_folders {
            return Err(FolderGroupEditError::CapacityExceeded(
                "文件夹数量达到上限".to_string(),
            ));
        }
        if folder.name.trim().is_empty() {
            return Err(FolderGroupEditError::EmptyName("文件夹".to_string()));
        }
        if self.folders.contains_key(&folder.id) {
            return Err(FolderGroupEditError::DuplicateFolder(folder.id.0));
        }
        if let Some(parent_id) = folder.parent_folder {
            if parent_id == folder.id {
                return Err(FolderGroupEditError::FolderCycleDetected(folder.id.0));
            }
            if !self.folders.contains_key(&parent_id) {
                return Err(FolderGroupEditError::FolderNotFound(parent_id.0));
            }
            let parent_depth = self.folder_depth(parent_id)?;
            let next_depth = parent_depth.checked_add(1).ok_or_else(|| {
                FolderGroupEditError::ArithmeticOverflow("文件夹深度计算溢出".to_string())
            })?;
            if next_depth > self.config.max_folder_depth {
                return Err(FolderGroupEditError::FolderDepthExceeded {
                    folder_id: folder.id.0,
                    depth: next_depth,
                    limit: self.config.max_folder_depth,
                });
            }
        }
        if let Some(group_id) = folder.linked_group_id {
            if !self.groups.contains_key(&group_id) {
                return Err(FolderGroupEditError::GroupNotFound(group_id.0));
            }
        }
        self.folders.insert(folder.id, folder);
        Ok(())
    }

    pub fn add_track(&mut self, track: TrackNode) -> Result<(), FolderGroupEditError> {
        if self.tracks.len() >= self.config.max_tracks {
            return Err(FolderGroupEditError::CapacityExceeded(
                "轨道数量达到上限".to_string(),
            ));
        }
        if track.name.trim().is_empty() {
            return Err(FolderGroupEditError::EmptyName("轨道".to_string()));
        }
        if track.height_px < MIN_TRACK_HEIGHT_PX || track.height_px > MAX_TRACK_HEIGHT_PX {
            return Err(FolderGroupEditError::InvalidTrackHeight {
                height_px: track.height_px,
            });
        }
        if self.tracks.contains_key(&track.id) {
            return Err(FolderGroupEditError::DuplicateTrack(track.id.0));
        }
        if let Some(parent_id) = track.parent_folder {
            if !self.folders.contains_key(&parent_id) {
                return Err(FolderGroupEditError::FolderNotFound(parent_id.0));
            }
        }
        if track.clips.len() > self.config.max_clips_per_track {
            return Err(FolderGroupEditError::CapacityExceeded(
                "轨道片段数量达到上限".to_string(),
            ));
        }
        for clip in track.clips.values() {
            clip.validate()?;
        }
        self.tracks.insert(track.id, track);
        Ok(())
    }

    pub fn add_clip(&mut self, clip: ClipItem) -> Result<(), FolderGroupEditError> {
        clip.validate()?;
        if self.find_clip_owner(clip.id).is_some() {
            return Err(FolderGroupEditError::DuplicateClip(clip.id.0));
        }
        let track = self
            .tracks
            .get_mut(&clip.track_id)
            .ok_or(FolderGroupEditError::TrackNotFound(clip.track_id.0))?;
        if track.clips.len() >= self.config.max_clips_per_track {
            return Err(FolderGroupEditError::CapacityExceeded(
                "单轨片段数量达到上限".to_string(),
            ));
        }
        track.clips.insert(clip.id, clip);
        Ok(())
    }

    pub fn add_group(&mut self, group: EditGroup) -> Result<(), FolderGroupEditError> {
        if group.name.trim().is_empty() {
            return Err(FolderGroupEditError::EmptyName("编组".to_string()));
        }
        if self.groups.contains_key(&group.id) {
            return Err(FolderGroupEditError::DuplicateGroup(group.id.0));
        }
        for track_id in &group.member_tracks {
            if !self.tracks.contains_key(track_id) {
                return Err(FolderGroupEditError::TrackNotFound(track_id.0));
            }
        }
        for folder_id in &group.member_folders {
            if !self.folders.contains_key(folder_id) {
                return Err(FolderGroupEditError::FolderNotFound(folder_id.0));
            }
        }
        self.groups.insert(group.id, group);
        Ok(())
    }

    pub fn set_track_flags(
        &mut self,
        track_id: TrackId,
        flags: TrackFlags,
    ) -> Result<(), FolderGroupEditError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(FolderGroupEditError::TrackNotFound(track_id.0))?;
        track.flags = flags;
        Ok(())
    }

    pub fn set_folder_parent(
        &mut self,
        folder_id: FolderId,
        new_parent: Option<FolderId>,
    ) -> Result<(), FolderGroupEditError> {
        if !self.folders.contains_key(&folder_id) {
            return Err(FolderGroupEditError::FolderNotFound(folder_id.0));
        }
        if let Some(parent_id) = new_parent {
            if !self.folders.contains_key(&parent_id) {
                return Err(FolderGroupEditError::FolderNotFound(parent_id.0));
            }
            if parent_id == folder_id {
                return Err(FolderGroupEditError::FolderCycleDetected(folder_id.0));
            }
            let descendants = self.descendant_folders(folder_id)?;
            if descendants.contains(&parent_id) {
                return Err(FolderGroupEditError::FolderCycleDetected(folder_id.0));
            }
        }
        let previous = self
            .folders
            .get(&folder_id)
            .and_then(|node| node.parent_folder);
        if let Some(node) = self.folders.get_mut(&folder_id) {
            node.parent_folder = new_parent;
        }
        if let Err(err) = self.validate_hierarchy() {
            if let Some(node) = self.folders.get_mut(&folder_id) {
                node.parent_folder = previous;
            }
            return Err(err);
        }
        Ok(())
    }

    pub fn set_folder_collapse_mode(
        &mut self,
        folder_id: FolderId,
        mode: FolderCollapseMode,
    ) -> Result<(), FolderGroupEditError> {
        let folder = self
            .folders
            .get_mut(&folder_id)
            .ok_or(FolderGroupEditError::FolderNotFound(folder_id.0))?;
        folder.collapse_mode = mode;
        Ok(())
    }

    pub fn set_folder_linked_group(
        &mut self,
        folder_id: FolderId,
        group_id: Option<GroupId>,
    ) -> Result<(), FolderGroupEditError> {
        if let Some(gid) = group_id {
            if !self.groups.contains_key(&gid) {
                return Err(FolderGroupEditError::GroupNotFound(gid.0));
            }
        }
        let folder = self
            .folders
            .get_mut(&folder_id)
            .ok_or(FolderGroupEditError::FolderNotFound(folder_id.0))?;
        folder.linked_group_id = group_id;
        Ok(())
    }

    pub fn folder_depth(&self, folder_id: FolderId) -> Result<usize, FolderGroupEditError> {
        let mut current = Some(folder_id);
        let mut visited = BTreeSet::new();
        let mut depth: usize = 0;
        while let Some(fid) = current {
            if !visited.insert(fid) {
                return Err(FolderGroupEditError::FolderCycleDetected(fid.0));
            }
            let node = self
                .folders
                .get(&fid)
                .ok_or(FolderGroupEditError::FolderNotFound(fid.0))?;
            depth = depth.checked_add(1).ok_or_else(|| {
                FolderGroupEditError::ArithmeticOverflow("文件夹深度统计溢出".to_string())
            })?;
            if depth > self.config.max_folder_depth {
                return Err(FolderGroupEditError::FolderDepthExceeded {
                    folder_id: folder_id.0,
                    depth,
                    limit: self.config.max_folder_depth,
                });
            }
            current = node.parent_folder;
        }
        Ok(depth)
    }

    pub fn descendant_folders(
        &self,
        root_id: FolderId,
    ) -> Result<BTreeSet<FolderId>, FolderGroupEditError> {
        if !self.folders.contains_key(&root_id) {
            return Err(FolderGroupEditError::FolderNotFound(root_id.0));
        }
        let mut result = BTreeSet::new();
        let mut stack = vec![root_id];
        let mut visited = BTreeSet::new();
        visited.insert(root_id);
        while let Some(current) = stack.pop() {
            for folder in self.folders.values() {
                if folder.parent_folder == Some(current) {
                    if !visited.insert(folder.id) {
                        return Err(FolderGroupEditError::FolderCycleDetected(folder.id.0));
                    }
                    result.insert(folder.id);
                    stack.push(folder.id);
                }
            }
        }
        Ok(result)
    }

    pub fn descendant_tracks(
        &self,
        root_id: FolderId,
    ) -> Result<BTreeSet<TrackId>, FolderGroupEditError> {
        let mut folders = self.descendant_folders(root_id)?;
        folders.insert(root_id);
        let mut tracks = BTreeSet::new();
        for track in self.tracks.values() {
            if let Some(pid) = track.parent_folder {
                if folders.contains(&pid) {
                    tracks.insert(track.id);
                }
            }
        }
        Ok(tracks)
    }

    pub fn folder_summary(
        &self,
        folder_id: FolderId,
    ) -> Result<FolderSummarySpan, FolderGroupEditError> {
        let folder = self
            .folders
            .get(&folder_id)
            .ok_or(FolderGroupEditError::FolderNotFound(folder_id.0))?;
        let desc_folders = self.descendant_folders(folder_id)?;
        let desc_tracks = self.descendant_tracks(folder_id)?;
        let mut total_clip_count: usize = 0;
        let mut muted_track_count: usize = 0;
        let mut locked_track_count: usize = 0;
        let mut frozen_track_count: usize = 0;
        let mut earliest: Option<u64> = None;
        let mut latest: Option<u64> = None;
        let mut clip_spans = Vec::new();
        for tid in &desc_tracks {
            if let Some(track) = self.tracks.get(tid) {
                if track.flags.muted {
                    muted_track_count = muted_track_count.saturating_add(1);
                }
                if track.flags.locked {
                    locked_track_count = locked_track_count.saturating_add(1);
                }
                if track.flags.frozen {
                    frozen_track_count = frozen_track_count.saturating_add(1);
                }
                for clip in track.clips.values() {
                    let end = clip.range.end_tick()?;
                    total_clip_count = total_clip_count.saturating_add(1);
                    earliest = Some(match earliest {
                        Some(prev) => prev.min(clip.range.start_tick),
                        None => clip.range.start_tick,
                    });
                    latest = Some(match latest {
                        Some(prev) => prev.max(end),
                        None => end,
                    });
                    clip_spans.push((track.id, clip.id, clip.range.start_tick, end));
                }
            }
        }
        clip_spans.sort_by_key(|entry| (entry.2, entry.3, entry.0, entry.1));
        Ok(FolderSummarySpan {
            folder_id,
            collapse_mode: folder.collapse_mode,
            descendant_folder_count: desc_folders.len(),
            descendant_track_count: desc_tracks.len(),
            total_clip_count,
            muted_track_count,
            locked_track_count,
            frozen_track_count,
            earliest_start_tick: earliest,
            latest_end_tick: latest,
            clip_spans,
        })
    }

    pub fn validate_hierarchy(&self) -> Result<(), FolderGroupEditError> {
        for folder in self.folders.values() {
            if folder.name.trim().is_empty() {
                return Err(FolderGroupEditError::EmptyName("文件夹".to_string()));
            }
            if let Some(parent_id) = folder.parent_folder {
                if !self.folders.contains_key(&parent_id) {
                    return Err(FolderGroupEditError::FolderNotFound(parent_id.0));
                }
            }
            let _ = self.folder_depth(folder.id)?;
            if let Some(gid) = folder.linked_group_id {
                if !self.groups.contains_key(&gid) {
                    return Err(FolderGroupEditError::GroupNotFound(gid.0));
                }
            }
        }
        let mut seen_clips = BTreeSet::new();
        for track in self.tracks.values() {
            if track.name.trim().is_empty() {
                return Err(FolderGroupEditError::EmptyName("轨道".to_string()));
            }
            if let Some(parent_id) = track.parent_folder {
                if !self.folders.contains_key(&parent_id) {
                    return Err(FolderGroupEditError::FolderNotFound(parent_id.0));
                }
            }
            for clip in track.clips.values() {
                clip.validate()?;
                if !seen_clips.insert(clip.id) {
                    return Err(FolderGroupEditError::DuplicateClip(clip.id.0));
                }
            }
        }
        for group in self.groups.values() {
            for tid in &group.member_tracks {
                if !self.tracks.contains_key(tid) {
                    return Err(FolderGroupEditError::TrackNotFound(tid.0));
                }
            }
            for fid in &group.member_folders {
                if !self.folders.contains_key(fid) {
                    return Err(FolderGroupEditError::FolderNotFound(fid.0));
                }
            }
        }
        Ok(())
    }

    pub fn resolve_linked_tracks(
        &self,
        seed_tracks: &BTreeSet<TrackId>,
        attr: GroupSyncAttribute,
    ) -> Result<(BTreeSet<TrackId>, BTreeSet<TrackId>, LockConflictPolicy), FolderGroupEditError>
    {
        if seed_tracks.is_empty() {
            return Err(FolderGroupEditError::EmptySelection);
        }
        for tid in seed_tracks {
            if !self.tracks.contains_key(tid) {
                return Err(FolderGroupEditError::TrackNotFound(tid.0));
            }
        }
        let mut expanded = seed_tracks.clone();
        let mut policy = LockConflictPolicy::RejectOperation;
        let mut changed = true;
        while changed {
            changed = false;
            let current_snapshot: Vec<TrackId> = expanded.iter().copied().collect();
            for group in self.groups.values() {
                if !group.active || !group.synced_attrs.contains(&attr) {
                    continue;
                }
                let mut group_tracks = group.member_tracks.clone();
                for fid in &group.member_folders {
                    if group.allow_nested_folder_inherit {
                        let sub = self.descendant_tracks(*fid)?;
                        group_tracks.extend(sub);
                    } else {
                        for track in self.tracks.values() {
                            if track.parent_folder == Some(*fid) {
                                group_tracks.insert(track.id);
                            }
                        }
                    }
                }
                let intersects = current_snapshot
                    .iter()
                    .any(|tid| group_tracks.contains(tid));
                if intersects {
                    if group.lock_policy != LockConflictPolicy::RejectOperation {
                        policy = group.lock_policy;
                    }
                    for tid in group_tracks {
                        if expanded.insert(tid) {
                            changed = true;
                        }
                    }
                }
            }
            for folder in self.folders.values() {
                let Some(gid) = folder.linked_group_id else {
                    continue;
                };
                let Some(group) = self.groups.get(&gid) else {
                    continue;
                };
                if !group.active || !group.synced_attrs.contains(&attr) {
                    continue;
                }
                let folder_tracks = self.descendant_tracks(folder.id)?;
                let intersects = current_snapshot
                    .iter()
                    .any(|tid| folder_tracks.contains(tid));
                if intersects {
                    if group.lock_policy != LockConflictPolicy::RejectOperation {
                        policy = group.lock_policy;
                    }
                    for tid in folder_tracks {
                        if expanded.insert(tid) {
                            changed = true;
                        }
                    }
                }
            }
        }
        let mut applicable = BTreeSet::new();
        let mut skipped_locked = BTreeSet::new();
        for tid in expanded {
            let track = self
                .tracks
                .get(&tid)
                .ok_or(FolderGroupEditError::TrackNotFound(tid.0))?;
            let is_seed = seed_tracks.contains(&tid);
            if track.flags.frozen && is_time_edit(attr) {
                return Err(FolderGroupEditError::FrozenTrackConflict(tid.0));
            }
            let parent_locked = self.is_ancestor_folder_locked(track.parent_folder)?;
            if track.flags.locked || parent_locked {
                match policy {
                    LockConflictPolicy::RejectOperation => {
                        return Err(FolderGroupEditError::LockedTrackConflict(tid.0));
                    }
                    LockConflictPolicy::SkipLockedTracks => {
                        skipped_locked.insert(tid);
                    }
                    LockConflictPolicy::BypassFolderOnly => {
                        if track.flags.locked && !is_seed {
                            skipped_locked.insert(tid);
                        } else if track.flags.locked && is_seed {
                            return Err(FolderGroupEditError::LockedTrackConflict(tid.0));
                        } else {
                            applicable.insert(tid);
                        }
                    }
                }
            } else {
                applicable.insert(tid);
            }
        }
        Ok((applicable, skipped_locked, policy))
    }

    pub fn plan_group_edit(
        &self,
        seed_tracks: &BTreeSet<TrackId>,
        command: &GroupEditCommand,
    ) -> Result<GroupEditPlan, FolderGroupEditError> {
        self.validate_command(command)?;
        let attr = command.sync_attribute();
        let (target_tracks, skipped_locked_tracks, _policy) =
            self.resolve_linked_tracks(seed_tracks, attr)?;
        let affected_clips = self.collect_affected_clips(&target_tracks, command)?;
        Ok(GroupEditPlan {
            transaction_id: TransactionId(self.next_tx_id),
            sync_attribute: attr,
            seed_tracks: seed_tracks.clone(),
            target_tracks,
            skipped_locked_tracks,
            affected_clips,
            before_fingerprint: self.state_fingerprint(),
        })
    }

    pub fn apply_group_edit(
        &mut self,
        seed_tracks: &BTreeSet<TrackId>,
        command: GroupEditCommand,
    ) -> Result<GroupEditReport, FolderGroupEditError> {
        let plan = self.plan_group_edit(seed_tracks, &command)?;
        let before = self.take_snapshot();
        let mut created_clips: usize = 0;
        let mut removed_clips: usize = 0;
        let exec_res = self.execute_command(
            &plan.target_tracks,
            &command,
            &mut created_clips,
            &mut removed_clips,
        );
        if let Err(err) = exec_res {
            self.restore_snapshot(&before);
            return Err(err);
        }
        let after = self.take_snapshot();
        let tx_id = TransactionId(self.next_tx_id);
        self.next_tx_id = self.next_tx_id.saturating_add(1);
        self.redo_stack.clear();
        if self.undo_stack.len() >= self.config.max_undo_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(HistoryEntry {
            transaction_id: tx_id,
            before: before.clone(),
            after: after.clone(),
        });
        Ok(GroupEditReport {
            transaction_id: tx_id,
            applied_tracks: plan.target_tracks.len(),
            skipped_locked_tracks: plan.skipped_locked_tracks.len(),
            affected_clips: plan.affected_clips.len(),
            created_clips,
            removed_clips,
            before_fingerprint: before.fingerprint,
            after_fingerprint: after.fingerprint,
        })
    }

    pub fn undo(&mut self) -> Result<HistoryOutcome, FolderGroupEditError> {
        let entry = self
            .undo_stack
            .pop()
            .ok_or(FolderGroupEditError::UndoStackEmpty)?;
        let current_fp = self.state_fingerprint();
        if current_fp != entry.after.fingerprint {
            self.undo_stack.push(entry.clone());
            return Err(FolderGroupEditError::FingerprintMismatch {
                expected: entry.after.fingerprint,
                actual: current_fp,
            });
        }
        self.restore_snapshot(&entry.before);
        let outcome = HistoryOutcome {
            transaction_id: entry.transaction_id,
            before_fingerprint: entry.after.fingerprint,
            after_fingerprint: entry.before.fingerprint,
        };
        self.redo_stack.push(entry);
        Ok(outcome)
    }

    pub fn redo(&mut self) -> Result<HistoryOutcome, FolderGroupEditError> {
        let entry = self
            .redo_stack
            .pop()
            .ok_or(FolderGroupEditError::RedoStackEmpty)?;
        let current_fp = self.state_fingerprint();
        if current_fp != entry.before.fingerprint {
            self.redo_stack.push(entry.clone());
            return Err(FolderGroupEditError::FingerprintMismatch {
                expected: entry.before.fingerprint,
                actual: current_fp,
            });
        }
        self.restore_snapshot(&entry.after);
        let outcome = HistoryOutcome {
            transaction_id: entry.transaction_id,
            before_fingerprint: entry.before.fingerprint,
            after_fingerprint: entry.after.fingerprint,
        };
        self.undo_stack.push(entry);
        Ok(outcome)
    }

    pub fn rollback_to_transaction(
        &mut self,
        tx_id: TransactionId,
    ) -> Result<usize, FolderGroupEditError> {
        let pos = self
            .undo_stack
            .iter()
            .position(|entry| entry.transaction_id == tx_id)
            .ok_or(FolderGroupEditError::TransactionNotFound(tx_id.0))?;
        let mut rolled_back: usize = 0;
        while self.undo_stack.len() > pos {
            let _ = self.undo()?;
            rolled_back = rolled_back.saturating_add(1);
        }
        Ok(rolled_back)
    }

    pub fn state_fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv_u64(hash, self.folders.len() as u64);
        for folder in self.folders.values() {
            hash = fnv_u64(hash, folder.id.0);
            hash = fnv_str(hash, &folder.name);
            hash = fnv_u64(
                hash,
                match folder.parent_folder {
                    Some(v) => v.0,
                    None => 0,
                },
            );
            hash = fnv_u64(hash, folder.order_index as u64);
            hash = fnv_u64(hash, folder.color_rgb as u64);
            hash = fnv_u64(hash, u64::from(folder.locked));
            hash = fnv_u64(
                hash,
                match folder.linked_group_id {
                    Some(v) => v.0,
                    None => 0,
                },
            );
            hash = fnv_u64(
                hash,
                match folder.collapse_mode {
                    FolderCollapseMode::Expanded => 1,
                    FolderCollapseMode::CollapsedSummary => 2,
                    FolderCollapseMode::CollapsedHidden => 3,
                },
            );
        }
        hash = fnv_u64(hash, self.groups.len() as u64);
        for group in self.groups.values() {
            hash = fnv_u64(hash, group.id.0);
            hash = fnv_str(hash, &group.name);
            hash = fnv_u64(hash, u64::from(group.active));
            hash = fnv_u64(hash, u64::from(group.allow_nested_folder_inherit));
            for tid in &group.member_tracks {
                hash = fnv_u64(hash, tid.0);
            }
            for fid in &group.member_folders {
                hash = fnv_u64(hash, fid.0);
            }
            for attr in &group.synced_attrs {
                hash = fnv_u64(hash, *attr as u64);
            }
        }
        hash = fnv_u64(hash, self.tracks.len() as u64);
        for track in self.tracks.values() {
            hash = fnv_u64(hash, track.id.0);
            hash = fnv_str(hash, &track.name);
            hash = fnv_u64(hash, track.kind as u64);
            hash = fnv_u64(
                hash,
                match track.parent_folder {
                    Some(v) => v.0,
                    None => 0,
                },
            );
            hash = fnv_u64(hash, track.order_index as u64);
            hash = fnv_u64(hash, track.height_px as u64);
            hash = fnv_u64(hash, track.color_rgb as u64);
            hash = fnv_u64(hash, u64::from(track.flags.muted));
            hash = fnv_u64(hash, u64::from(track.flags.soloed));
            hash = fnv_u64(hash, u64::from(track.flags.armed));
            hash = fnv_u64(hash, u64::from(track.flags.locked));
            hash = fnv_u64(hash, u64::from(track.flags.frozen));
            hash = fnv_u64(hash, u64::from(track.flags.hidden));
            hash = fnv_u64(hash, track.clips.len() as u64);
            for clip in track.clips.values() {
                hash = fnv_u64(hash, clip.id.0);
                hash = fnv_str(hash, &clip.name);
                hash = fnv_u64(hash, clip.range.start_tick);
                hash = fnv_u64(hash, clip.range.length_tick);
                hash = fnv_u64(hash, clip.source_offset_tick);
                hash = fnv_u64(hash, clip.fade_in_tick);
                hash = fnv_u64(hash, clip.fade_out_tick);
                hash = fnv_u64(hash, clip.gain_mb as u64);
                hash = fnv_u64(hash, u64::from(clip.muted));
                hash = fnv_u64(hash, u64::from(clip.locked));
                for (offset, val) in &clip.automation_points {
                    hash = fnv_u64(hash, *offset);
                    hash = fnv_u64(hash, *val as u64);
                }
            }
        }
        hash
    }

    pub fn audit_arrangement(&self) -> Result<ArrangementAuditReport, FolderGroupEditError> {
        self.validate_hierarchy()?;
        let mut max_observed_depth: usize = 0;
        for fid in self.folders.keys() {
            let depth = self.folder_depth(*fid)?;
            if depth > max_observed_depth {
                max_observed_depth = depth;
            }
        }
        let mut total_clip_count: usize = 0;
        let mut locked_track_count: usize = 0;
        let mut frozen_track_count: usize = 0;
        let mut overlapping_clip_pairs: usize = 0;
        for track in self.tracks.values() {
            if track.flags.locked {
                locked_track_count = locked_track_count.saturating_add(1);
            }
            if track.flags.frozen {
                frozen_track_count = frozen_track_count.saturating_add(1);
            }
            total_clip_count = total_clip_count.saturating_add(track.clips.len());
            let mut spans: Vec<(u64, u64)> = Vec::new();
            for clip in track.clips.values() {
                spans.push((clip.range.start_tick, clip.range.end_tick()?));
            }
            spans.sort_unstable();
            for i in 0..spans.len() {
                for j in (i + 1)..spans.len() {
                    if spans[j].0 < spans[i].1 {
                        overlapping_clip_pairs = overlapping_clip_pairs.saturating_add(1);
                    } else {
                        break;
                    }
                }
            }
        }
        let empty_group_count = self
            .groups
            .values()
            .filter(|g| g.member_tracks.is_empty() && g.member_folders.is_empty())
            .count();
        Ok(ArrangementAuditReport {
            track_count: self.tracks.len(),
            folder_count: self.folders.len(),
            group_count: self.groups.len(),
            max_observed_depth,
            total_clip_count,
            locked_track_count,
            frozen_track_count,
            overlapping_clip_pairs,
            empty_group_count,
            fingerprint: self.state_fingerprint(),
        })
    }

    fn take_snapshot(&self) -> ArrangementSnapshot {
        ArrangementSnapshot {
            tracks: self.tracks.clone(),
            folders: self.folders.clone(),
            groups: self.groups.clone(),
            fingerprint: self.state_fingerprint(),
        }
    }

    fn restore_snapshot(&mut self, snapshot: &ArrangementSnapshot) {
        self.tracks = snapshot.tracks.clone();
        self.folders = snapshot.folders.clone();
        self.groups = snapshot.groups.clone();
    }

    fn find_clip_owner(&self, clip_id: ClipId) -> Option<TrackId> {
        for track in self.tracks.values() {
            if track.clips.contains_key(&clip_id) {
                return Some(track.id);
            }
        }
        None
    }

    fn is_ancestor_folder_locked(
        &self,
        start_folder: Option<FolderId>,
    ) -> Result<bool, FolderGroupEditError> {
        let mut current = start_folder;
        let mut visited = BTreeSet::new();
        while let Some(fid) = current {
            if !visited.insert(fid) {
                return Err(FolderGroupEditError::FolderCycleDetected(fid.0));
            }
            let folder = self
                .folders
                .get(&fid)
                .ok_or(FolderGroupEditError::FolderNotFound(fid.0))?;
            if folder.locked {
                return Ok(true);
            }
            current = folder.parent_folder;
        }
        Ok(false)
    }

    fn validate_command(&self, command: &GroupEditCommand) -> Result<(), FolderGroupEditError> {
        match command {
            GroupEditCommand::MoveRange {
                source_start,
                source_end,
                ..
            } => {
                if source_start >= source_end {
                    return Err(FolderGroupEditError::InvalidRange {
                        start_tick: *source_start,
                        end_tick: *source_end,
                    });
                }
            }
            GroupEditCommand::TrimLeft {
                range_start,
                range_end,
                ..
            }
            | GroupEditCommand::TrimRight {
                range_start,
                range_end,
                ..
            }
            | GroupEditCommand::SetFade {
                range_start,
                range_end,
                ..
            } => {
                if range_start >= range_end {
                    return Err(FolderGroupEditError::InvalidRange {
                        start_tick: *range_start,
                        end_tick: *range_end,
                    });
                }
            }
            GroupEditCommand::DeleteRange {
                start_tick,
                end_tick,
                ..
            } => {
                if start_tick >= end_tick {
                    return Err(FolderGroupEditError::InvalidRange {
                        start_tick: *start_tick,
                        end_tick: *end_tick,
                    });
                }
            }
            GroupEditCommand::SetTrackHeight { height_px } => {
                if *height_px < MIN_TRACK_HEIGHT_PX || *height_px > MAX_TRACK_HEIGHT_PX {
                    return Err(FolderGroupEditError::InvalidTrackHeight {
                        height_px: *height_px,
                    });
                }
            }
            GroupEditCommand::SplitAt { .. }
            | GroupEditCommand::ToggleMute { .. }
            | GroupEditCommand::ToggleSolo { .. }
            | GroupEditCommand::SetTrackColor { .. } => {}
        }
        Ok(())
    }

    fn collect_affected_clips(
        &self,
        target_tracks: &BTreeSet<TrackId>,
        command: &GroupEditCommand,
    ) -> Result<BTreeSet<ClipId>, FolderGroupEditError> {
        let mut affected = BTreeSet::new();
        for tid in target_tracks {
            let track = self
                .tracks
                .get(tid)
                .ok_or(FolderGroupEditError::TrackNotFound(tid.0))?;
            for clip in track.clips.values() {
                let hit = match command {
                    GroupEditCommand::MoveRange {
                        source_start,
                        source_end,
                        mode,
                        ..
                    } => {
                        if *mode == EditMode::RippleSingle || *mode == EditMode::RippleAll {
                            clip.range.end_tick()? > *source_start
                        } else {
                            clip.range.overlaps(*source_start, *source_end)?
                        }
                    }
                    GroupEditCommand::TrimLeft {
                        range_start,
                        range_end,
                        ..
                    }
                    | GroupEditCommand::TrimRight {
                        range_start,
                        range_end,
                        ..
                    }
                    | GroupEditCommand::SetFade {
                        range_start,
                        range_end,
                        ..
                    } => clip.range.overlaps(*range_start, *range_end)?,
                    GroupEditCommand::SplitAt { split_tick, .. } => {
                        clip.range.contains_interior_tick(*split_tick)?
                    }
                    GroupEditCommand::DeleteRange {
                        start_tick,
                        end_tick,
                        ripple,
                    } => {
                        if *ripple {
                            clip.range.end_tick()? > *start_tick
                        } else {
                            clip.range.overlaps(*start_tick, *end_tick)?
                        }
                    }
                    GroupEditCommand::ToggleMute { .. }
                    | GroupEditCommand::ToggleSolo { .. }
                    | GroupEditCommand::SetTrackColor { .. }
                    | GroupEditCommand::SetTrackHeight { .. } => false,
                };
                if hit {
                    affected.insert(clip.id);
                }
            }
        }
        Ok(affected)
    }

    fn execute_command(
        &mut self,
        target_tracks: &BTreeSet<TrackId>,
        command: &GroupEditCommand,
        created_clips: &mut usize,
        removed_clips: &mut usize,
    ) -> Result<(), FolderGroupEditError> {
        match command {
            GroupEditCommand::MoveRange {
                source_start,
                source_end,
                delta_tick,
                mode,
            } => {
                let effective_tracks = if *mode == EditMode::RippleAll {
                    self.tracks.keys().copied().collect::<BTreeSet<_>>()
                } else {
                    target_tracks.clone()
                };
                for tid in effective_tracks {
                    let track = self
                        .tracks
                        .get_mut(&tid)
                        .ok_or(FolderGroupEditError::TrackNotFound(tid.0))?;
                    for clip in track.clips.values_mut() {
                        let should_move =
                            if *mode == EditMode::RippleSingle || *mode == EditMode::RippleAll {
                                clip.range.start_tick >= *source_start
                            } else {
                                clip.range.overlaps(*source_start, *source_end)?
                            };
                        if !should_move {
                            continue;
                        }
                        if clip.locked {
                            return Err(FolderGroupEditError::LockedClipConflict(clip.id.0));
                        }
                        let snapped_start = apply_signed_delta(clip.range.start_tick, *delta_tick)?;
                        let final_start = if *mode == EditMode::Grid {
                            snap_to_grid(snapped_start, self.config.grid_tick)
                        } else {
                            snapped_start
                        };
                        clip.range = ClipRange::new(final_start, clip.range.length_tick)?;
                    }
                    if *mode == EditMode::Shuffle {
                        compact_track_clips(track)?;
                    }
                }
            }
            GroupEditCommand::TrimLeft {
                range_start,
                range_end,
                new_start,
            } => {
                for tid in target_tracks {
                    let track = self
                        .tracks
                        .get_mut(tid)
                        .ok_or(FolderGroupEditError::TrackNotFound(tid.0))?;
                    for clip in track.clips.values_mut() {
                        if !clip.range.overlaps(*range_start, *range_end)? {
                            continue;
                        }
                        if clip.locked {
                            return Err(FolderGroupEditError::LockedClipConflict(clip.id.0));
                        }
                        let end = clip.range.end_tick()?;
                        if *new_start >= end {
                            return Err(FolderGroupEditError::InvalidRange {
                                start_tick: *new_start,
                                end_tick: end,
                            });
                        }
                        let new_len = end.saturating_sub(*new_start);
                        if new_len < self.config.min_clip_length_tick {
                            return Err(FolderGroupEditError::InvalidRange {
                                start_tick: *new_start,
                                end_tick: end,
                            });
                        }
                        if *new_start > clip.range.start_tick {
                            let shift = new_start.saturating_sub(clip.range.start_tick);
                            clip.source_offset_tick =
                                clip.source_offset_tick.checked_add(shift).ok_or_else(|| {
                                    FolderGroupEditError::ArithmeticOverflow(
                                        "源偏移计算溢出".to_string(),
                                    )
                                })?;
                            let mut next_auto = BTreeMap::new();
                            for (offset, val) in &clip.automation_points {
                                if *offset >= shift {
                                    next_auto.insert(offset.saturating_sub(shift), *val);
                                }
                            }
                            clip.automation_points = next_auto;
                        } else {
                            let shift = clip.range.start_tick.saturating_sub(*new_start);
                            clip.source_offset_tick = clip.source_offset_tick.saturating_sub(shift);
                            let mut next_auto = BTreeMap::new();
                            for (offset, val) in &clip.automation_points {
                                let moved = offset.checked_add(shift).ok_or_else(|| {
                                    FolderGroupEditError::ArithmeticOverflow(
                                        "自动化偏移计算溢出".to_string(),
                                    )
                                })?;
                                next_auto.insert(moved, *val);
                            }
                            clip.automation_points = next_auto;
                        }
                        clip.range = ClipRange::new(*new_start, new_len)?;
                        clamp_clip_fades(clip);
                    }
                }
            }
            GroupEditCommand::TrimRight {
                range_start,
                range_end,
                new_end,
            } => {
                for tid in target_tracks {
                    let track = self
                        .tracks
                        .get_mut(tid)
                        .ok_or(FolderGroupEditError::TrackNotFound(tid.0))?;
                    for clip in track.clips.values_mut() {
                        if !clip.range.overlaps(*range_start, *range_end)? {
                            continue;
                        }
                        if clip.locked {
                            return Err(FolderGroupEditError::LockedClipConflict(clip.id.0));
                        }
                        if *new_end <= clip.range.start_tick {
                            return Err(FolderGroupEditError::InvalidRange {
                                start_tick: clip.range.start_tick,
                                end_tick: *new_end,
                            });
                        }
                        let new_len = new_end.saturating_sub(clip.range.start_tick);
                        if new_len < self.config.min_clip_length_tick {
                            return Err(FolderGroupEditError::InvalidRange {
                                start_tick: clip.range.start_tick,
                                end_tick: *new_end,
                            });
                        }
                        clip.range = ClipRange::new(clip.range.start_tick, new_len)?;
                        clip.automation_points
                            .retain(|offset, _| *offset <= new_len);
                        clamp_clip_fades(clip);
                    }
                }
            }
            GroupEditCommand::SplitAt {
                split_tick,
                next_clip_id_seed,
            } => {
                let mut next_id = *next_clip_id_seed;
                let mut global_ids = self.collect_all_clip_ids();
                for tid in target_tracks {
                    let track = self
                        .tracks
                        .get_mut(tid)
                        .ok_or(FolderGroupEditError::TrackNotFound(tid.0))?;
                    let split_ids: Vec<ClipId> = track
                        .clips
                        .values()
                        .filter(|c| matches!(c.range.contains_interior_tick(*split_tick), Ok(true)))
                        .map(|c| c.id)
                        .collect();
                    for cid in split_ids {
                        while global_ids.contains(&ClipId(next_id)) {
                            next_id = next_id.checked_add(1).ok_or_else(|| {
                                FolderGroupEditError::ArithmeticOverflow(
                                    "新片段编号分配溢出".to_string(),
                                )
                            })?;
                        }
                        let right_id = ClipId(next_id);
                        global_ids.insert(right_id);
                        next_id = next_id.saturating_add(1);
                        let clip = track
                            .clips
                            .get_mut(&cid)
                            .ok_or(FolderGroupEditError::ClipNotFound(cid.0))?;
                        if clip.locked {
                            return Err(FolderGroupEditError::LockedClipConflict(clip.id.0));
                        }
                        let left_len = split_tick.saturating_sub(clip.range.start_tick);
                        let right_len = clip.range.end_tick()?.saturating_sub(*split_tick);
                        if left_len < self.config.min_clip_length_tick
                            || right_len < self.config.min_clip_length_tick
                        {
                            return Err(FolderGroupEditError::InvalidSplitPosition {
                                clip_id: clip.id.0,
                                split_tick: *split_tick,
                            });
                        }
                        let mut left_auto = BTreeMap::new();
                        let mut right_auto = BTreeMap::new();
                        for (offset, val) in &clip.automation_points {
                            if *offset < left_len {
                                left_auto.insert(*offset, *val);
                            } else {
                                right_auto.insert(offset.saturating_sub(left_len), *val);
                            }
                        }
                        let right_clip = ClipItem {
                            id: right_id,
                            track_id: clip.track_id,
                            name: format!("{} (右)", clip.name),
                            range: ClipRange::new(*split_tick, right_len)?,
                            source_offset_tick: clip.source_offset_tick.saturating_add(left_len),
                            fade_in_tick: 0,
                            fade_out_tick: clip.fade_out_tick.min(right_len),
                            fade_in_curve: clip.fade_in_curve,
                            fade_out_curve: clip.fade_out_curve,
                            muted: clip.muted,
                            locked: false,
                            gain_mb: clip.gain_mb,
                            automation_points: right_auto,
                        };
                        clip.range = ClipRange::new(clip.range.start_tick, left_len)?;
                        clip.fade_out_tick = 0;
                        clip.fade_in_tick = clip.fade_in_tick.min(left_len);
                        clip.automation_points = left_auto;
                        track.clips.insert(right_id, right_clip);
                        *created_clips = created_clips.saturating_add(1);
                    }
                }
            }
            GroupEditCommand::DeleteRange {
                start_tick,
                end_tick,
                ripple,
            } => {
                let gap = end_tick.saturating_sub(*start_tick);
                let mut next_id = self.max_clip_id().saturating_add(1);
                let mut global_ids = self.collect_all_clip_ids();
                for tid in target_tracks {
                    let track = self
                        .tracks
                        .get_mut(tid)
                        .ok_or(FolderGroupEditError::TrackNotFound(tid.0))?;
                    let clip_ids: Vec<ClipId> = track.clips.keys().copied().collect();
                    for cid in clip_ids {
                        let Some(clip) = track.clips.get(&cid).cloned() else {
                            continue;
                        };
                        let clip_end = clip.range.end_tick()?;
                        if clip_end <= *start_tick {
                            continue;
                        }
                        if clip.range.start_tick >= *end_tick {
                            if *ripple {
                                if clip.locked {
                                    return Err(FolderGroupEditError::LockedClipConflict(
                                        clip.id.0,
                                    ));
                                }
                                if let Some(target) = track.clips.get_mut(&cid) {
                                    let moved_start = target.range.start_tick.saturating_sub(gap);
                                    target.range =
                                        ClipRange::new(moved_start, target.range.length_tick)?;
                                }
                            }
                            continue;
                        }
                        if clip.locked {
                            return Err(FolderGroupEditError::LockedClipConflict(clip.id.0));
                        }
                        if clip.range.start_tick >= *start_tick && clip_end <= *end_tick {
                            track.clips.remove(&cid);
                            *removed_clips = removed_clips.saturating_add(1);
                        } else if clip.range.start_tick < *start_tick && clip_end > *end_tick {
                            let left_len = start_tick.saturating_sub(clip.range.start_tick);
                            let right_len = clip_end.saturating_sub(*end_tick);
                            while global_ids.contains(&ClipId(next_id)) {
                                next_id = next_id.saturating_add(1);
                            }
                            let right_id = ClipId(next_id);
                            global_ids.insert(right_id);
                            next_id = next_id.saturating_add(1);
                            let right_start = if *ripple { *start_tick } else { *end_tick };
                            let mut left_auto = BTreeMap::new();
                            let mut right_auto = BTreeMap::new();
                            let right_cut_offset = end_tick.saturating_sub(clip.range.start_tick);
                            for (offset, val) in &clip.automation_points {
                                if *offset <= left_len {
                                    left_auto.insert(*offset, *val);
                                } else if *offset >= right_cut_offset {
                                    right_auto
                                        .insert(offset.saturating_sub(right_cut_offset), *val);
                                }
                            }
                            let right_clip = ClipItem {
                                id: right_id,
                                track_id: clip.track_id,
                                name: format!("{} (尾)", clip.name),
                                range: ClipRange::new(right_start, right_len)?,
                                source_offset_tick: clip
                                    .source_offset_tick
                                    .saturating_add(right_cut_offset),
                                fade_in_tick: 0,
                                fade_out_tick: clip.fade_out_tick.min(right_len),
                                fade_in_curve: clip.fade_in_curve,
                                fade_out_curve: clip.fade_out_curve,
                                muted: clip.muted,
                                locked: false,
                                gain_mb: clip.gain_mb,
                                automation_points: right_auto,
                            };
                            if let Some(left) = track.clips.get_mut(&cid) {
                                left.range = ClipRange::new(left.range.start_tick, left_len)?;
                                left.fade_out_tick = 0;
                                left.fade_in_tick = left.fade_in_tick.min(left_len);
                                left.automation_points = left_auto;
                            }
                            track.clips.insert(right_id, right_clip);
                            *created_clips = created_clips.saturating_add(1);
                        } else if clip.range.start_tick < *start_tick {
                            let new_len = start_tick.saturating_sub(clip.range.start_tick);
                            if let Some(left) = track.clips.get_mut(&cid) {
                                left.range = ClipRange::new(left.range.start_tick, new_len)?;
                                left.automation_points.retain(|o, _| *o <= new_len);
                                clamp_clip_fades(left);
                            }
                        } else {
                            let cut = end_tick.saturating_sub(clip.range.start_tick);
                            let new_len = clip_end.saturating_sub(*end_tick);
                            let new_start = if *ripple { *start_tick } else { *end_tick };
                            if let Some(right) = track.clips.get_mut(&cid) {
                                right.range = ClipRange::new(new_start, new_len)?;
                                right.source_offset_tick =
                                    right.source_offset_tick.saturating_add(cut);
                                let mut next_auto = BTreeMap::new();
                                for (o, v) in &right.automation_points {
                                    if *o >= cut {
                                        next_auto.insert(o.saturating_sub(cut), *v);
                                    }
                                }
                                right.automation_points = next_auto;
                                clamp_clip_fades(right);
                            }
                        }
                    }
                }
            }
            GroupEditCommand::SetFade {
                range_start,
                range_end,
                fade_in_tick,
                fade_out_tick,
                curve,
            } => {
                for tid in target_tracks {
                    let track = self
                        .tracks
                        .get_mut(tid)
                        .ok_or(FolderGroupEditError::TrackNotFound(tid.0))?;
                    for clip in track.clips.values_mut() {
                        if !clip.range.overlaps(*range_start, *range_end)? {
                            continue;
                        }
                        if clip.locked {
                            return Err(FolderGroupEditError::LockedClipConflict(clip.id.0));
                        }
                        let sum = fade_in_tick.checked_add(*fade_out_tick).ok_or_else(|| {
                            FolderGroupEditError::ArithmeticOverflow("淡入淡出之和溢出".to_string())
                        })?;
                        if sum > clip.range.length_tick {
                            return Err(FolderGroupEditError::InvalidFade {
                                clip_id: clip.id.0,
                                fade_in: *fade_in_tick,
                                fade_out: *fade_out_tick,
                                length: clip.range.length_tick,
                            });
                        }
                        clip.fade_in_tick = *fade_in_tick;
                        clip.fade_out_tick = *fade_out_tick;
                        clip.fade_in_curve = *curve;
                        clip.fade_out_curve = *curve;
                    }
                }
            }
            GroupEditCommand::ToggleMute { muted } => {
                for tid in target_tracks {
                    let track = self
                        .tracks
                        .get_mut(tid)
                        .ok_or(FolderGroupEditError::TrackNotFound(tid.0))?;
                    track.flags.muted = *muted;
                }
            }
            GroupEditCommand::ToggleSolo { soloed } => {
                for tid in target_tracks {
                    let track = self
                        .tracks
                        .get_mut(tid)
                        .ok_or(FolderGroupEditError::TrackNotFound(tid.0))?;
                    track.flags.soloed = *soloed;
                }
            }
            GroupEditCommand::SetTrackColor { color_rgb } => {
                for tid in target_tracks {
                    let track = self
                        .tracks
                        .get_mut(tid)
                        .ok_or(FolderGroupEditError::TrackNotFound(tid.0))?;
                    track.color_rgb = *color_rgb;
                }
            }
            GroupEditCommand::SetTrackHeight { height_px } => {
                for tid in target_tracks {
                    let track = self
                        .tracks
                        .get_mut(tid)
                        .ok_or(FolderGroupEditError::TrackNotFound(tid.0))?;
                    track.height_px = *height_px;
                }
            }
        }
        Ok(())
    }

    fn collect_all_clip_ids(&self) -> BTreeSet<ClipId> {
        let mut ids = BTreeSet::new();
        for track in self.tracks.values() {
            for cid in track.clips.keys() {
                ids.insert(*cid);
            }
        }
        ids
    }

    fn max_clip_id(&self) -> u64 {
        let mut max_id: u64 = 0;
        for track in self.tracks.values() {
            for cid in track.clips.keys() {
                if cid.0 > max_id {
                    max_id = cid.0;
                }
            }
        }
        max_id
    }
}

fn is_time_edit(attr: GroupSyncAttribute) -> bool {
    matches!(
        attr,
        GroupSyncAttribute::Cut
            | GroupSyncAttribute::Delete
            | GroupSyncAttribute::Move
            | GroupSyncAttribute::Trim
            | GroupSyncAttribute::Split
            | GroupSyncAttribute::Fade
    )
}

fn apply_signed_delta(base: u64, delta: i64) -> Result<u64, FolderGroupEditError> {
    if delta >= 0 {
        base.checked_add(delta as u64).ok_or_else(|| {
            FolderGroupEditError::ArithmeticOverflow("正向移动超出时间上限".to_string())
        })
    } else {
        let mag = delta.unsigned_abs();
        base.checked_sub(mag).ok_or_else(|| {
            FolderGroupEditError::InvalidDelta("负向移动会导致位置小于 0".to_string())
        })
    }
}

fn snap_to_grid(tick: u64, grid: u64) -> u64 {
    if grid == 0 {
        return tick;
    }
    let rem = tick % grid;
    if rem.saturating_mul(2) >= grid {
        tick.saturating_add(grid.saturating_sub(rem))
    } else {
        tick.saturating_sub(rem)
    }
}

fn clamp_clip_fades(clip: &mut ClipItem) {
    let max_len = clip.range.length_tick;
    if clip.fade_in_tick > max_len {
        clip.fade_in_tick = max_len;
    }
    if clip.fade_out_tick > max_len {
        clip.fade_out_tick = max_len;
    }
    let sum = clip.fade_in_tick.saturating_add(clip.fade_out_tick);
    if sum > max_len {
        clip.fade_out_tick = max_len.saturating_sub(clip.fade_in_tick);
    }
}

fn compact_track_clips(track: &mut TrackNode) -> Result<(), FolderGroupEditError> {
    let mut order: Vec<(u64, ClipId)> = track
        .clips
        .values()
        .map(|c| (c.range.start_tick, c.id))
        .collect();
    order.sort_unstable();
    let mut cursor: u64 = 0;
    for (_old_start, cid) in order {
        if let Some(clip) = track.clips.get_mut(&cid) {
            let len = clip.range.length_tick;
            clip.range = ClipRange::new(cursor, len)?;
            cursor = cursor.checked_add(len).ok_or_else(|| {
                FolderGroupEditError::ArithmeticOverflow("紧缩排列超出时间上限".to_string())
            })?;
        }
    }
    Ok(())
}

fn fnv_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_str(mut hash: u64, value: &str) -> u64 {
    hash = fnv_u64(hash, value.len() as u64);
    for byte in value.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
