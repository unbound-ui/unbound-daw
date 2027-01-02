use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistDiffError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidTimeRange {
        clip_id: String,
        start_tick: u64,
        end_tick: u64,
    },
    InvalidGainMillibels {
        clip_id: String,
        gain_db_millibels: i32,
    },
    InvalidPitchCents {
        clip_id: String,
        pitch_semitones_cents: i32,
    },
    InvalidFade {
        clip_id: String,
        fade_in_tick: u64,
        fade_out_tick: u64,
        duration_tick: u64,
    },
    DuplicateClipId {
        playlist_id: String,
        clip_id: String,
    },
    DuplicatePlaylistId {
        track_id: String,
        playlist_id: String,
    },
    TrackMismatch {
        base_track_id: String,
        target_track_id: String,
    },
    TrackNotFound {
        track_id: String,
    },
    PlaylistNotFound {
        track_id: String,
        playlist_id: String,
    },
    InvalidTolerance {
        field: &'static str,
    },
    MergeConflict {
        clip_id: String,
        reason: String,
    },
    InvalidMergeSelection {
        clip_id: String,
        reason: String,
    },
    InvalidWindowRange {
        start_tick: u64,
        end_tick: u64,
    },
}

impl fmt::Display for PlaylistDiffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "标识符字段不能为空：{field}"),
            Self::InvalidTimeRange {
                clip_id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "片段 {clip_id} 的时间范围无效：起始刻 {start_tick} 必须小于结束刻 {end_tick}"
            ),
            Self::InvalidGainMillibels {
                clip_id,
                gain_db_millibels,
            } => write!(
                f,
                "片段 {clip_id} 的增益值超出允许范围（-120000 至 24000 毫分贝）：{gain_db_millibels}"
            ),
            Self::InvalidPitchCents {
                clip_id,
                pitch_semitones_cents,
            } => write!(
                f,
                "片段 {clip_id} 的音高偏移超出允许范围（-2400 至 2400 音分）：{pitch_semitones_cents}"
            ),
            Self::InvalidFade {
                clip_id,
                fade_in_tick,
                fade_out_tick,
                duration_tick,
            } => write!(
                f,
                "片段 {clip_id} 的淡入淡出总时长（{fade_in_tick} + {fade_out_tick}）超过片段长度 {duration_tick}"
            ),
            Self::DuplicateClipId {
                playlist_id,
                clip_id,
            } => write!(f, "播放列表 {playlist_id} 中存在重复片段编号：{clip_id}"),
            Self::DuplicatePlaylistId {
                track_id,
                playlist_id,
            } => write!(f, "轨道 {track_id} 中存在重复播放列表编号：{playlist_id}"),
            Self::TrackMismatch {
                base_track_id,
                target_track_id,
            } => write!(
                f,
                "源与目标播放列表所属轨道不一致：源轨道 {base_track_id}，目标轨道 {target_track_id}"
            ),
            Self::TrackNotFound { track_id } => write!(f, "未找到指定轨道：{track_id}"),
            Self::PlaylistNotFound {
                track_id,
                playlist_id,
            } => write!(f, "轨道 {track_id} 中未找到播放列表：{playlist_id}"),
            Self::InvalidTolerance { field } => write!(f, "比对容差参数无效：{field}"),
            Self::MergeConflict { clip_id, reason } => {
                write!(f, "片段 {clip_id} 合并存在冲突：{reason}")
            }
            Self::InvalidMergeSelection { clip_id, reason } => {
                write!(f, "片段 {clip_id} 的合并决议无效：{reason}")
            }
            Self::InvalidWindowRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "时间窗口范围无效：起始刻 {start_tick} 必须小于等于结束刻 {end_tick}"
            ),
        }
    }
}

impl std::error::Error for PlaylistDiffError {}

const MIN_GAIN_MB: i32 = -120_000;
const MAX_GAIN_MB: i32 = 24_000;
const MIN_PITCH_CENTS: i32 = -2_400;
const MAX_PITCH_CENTS: i32 = 2_400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClipKind {
    Audio,
    Midi,
    Automation,
    TempoMarker,
}

impl ClipKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Audio => "音频",
            Self::Midi => "MIDI",
            Self::Automation => "自动化",
            Self::TempoMarker => "速度标记",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipState {
    pub clip_id: String,
    pub name: String,
    pub kind: ClipKind,
    pub start_tick: u64,
    pub end_tick: u64,
    pub source_asset_id: String,
    pub source_offset_tick: u64,
    pub gain_db_millibels: i32,
    pub fade_in_tick: u64,
    pub fade_out_tick: u64,
    pub muted: bool,
    pub locked: bool,
    pub pitch_semitones_cents: i32,
    pub tags: BTreeSet<String>,
    pub metadata: BTreeMap<String, String>,
}

impl ClipState {
    pub fn duration_tick(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.start_tick < other.end_tick && other.start_tick < self.end_tick
    }

    pub fn validate(&self) -> Result<(), PlaylistDiffError> {
        if self.clip_id.trim().is_empty() {
            return Err(PlaylistDiffError::EmptyIdentifier { field: "clip_id" });
        }
        if self.source_asset_id.trim().is_empty() {
            return Err(PlaylistDiffError::EmptyIdentifier {
                field: "source_asset_id",
            });
        }
        if self.start_tick >= self.end_tick {
            return Err(PlaylistDiffError::InvalidTimeRange {
                clip_id: self.clip_id.clone(),
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        if !(MIN_GAIN_MB..=MAX_GAIN_MB).contains(&self.gain_db_millibels) {
            return Err(PlaylistDiffError::InvalidGainMillibels {
                clip_id: self.clip_id.clone(),
                gain_db_millibels: self.gain_db_millibels,
            });
        }
        if !(MIN_PITCH_CENTS..=MAX_PITCH_CENTS).contains(&self.pitch_semitones_cents) {
            return Err(PlaylistDiffError::InvalidPitchCents {
                clip_id: self.clip_id.clone(),
                pitch_semitones_cents: self.pitch_semitones_cents,
            });
        }
        let duration = self.duration_tick();
        if self.fade_in_tick.saturating_add(self.fade_out_tick) > duration {
            return Err(PlaylistDiffError::InvalidFade {
                clip_id: self.clip_id.clone(),
                fade_in_tick: self.fade_in_tick,
                fade_out_tick: self.fade_out_tick,
                duration_tick: duration,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackPlaylistVersion {
    pub track_id: String,
    pub playlist_id: String,
    pub version_number: u32,
    pub label: String,
    pub is_active: bool,
    pub parent_playlist_id: Option<String>,
    pub created_at_epoch_ms: u64,
    pub clips: BTreeMap<String, ClipState>,
}

impl TrackPlaylistVersion {
    pub fn new(
        track_id: String,
        playlist_id: String,
        version_number: u32,
        label: String,
        is_active: bool,
        parent_playlist_id: Option<String>,
        created_at_epoch_ms: u64,
    ) -> Self {
        Self {
            track_id,
            playlist_id,
            version_number,
            label,
            is_active,
            parent_playlist_id,
            created_at_epoch_ms,
            clips: BTreeMap::new(),
        }
    }

    pub fn insert_clip(&mut self, clip: ClipState) -> Result<(), PlaylistDiffError> {
        clip.validate()?;
        if self.clips.contains_key(&clip.clip_id) {
            return Err(PlaylistDiffError::DuplicateClipId {
                playlist_id: self.playlist_id.clone(),
                clip_id: clip.clip_id,
            });
        }
        self.clips.insert(clip.clip_id.clone(), clip);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), PlaylistDiffError> {
        if self.track_id.trim().is_empty() {
            return Err(PlaylistDiffError::EmptyIdentifier { field: "track_id" });
        }
        if self.playlist_id.trim().is_empty() {
            return Err(PlaylistDiffError::EmptyIdentifier {
                field: "playlist_id",
            });
        }
        for (key, clip) in &self.clips {
            if key != &clip.clip_id {
                return Err(PlaylistDiffError::DuplicateClipId {
                    playlist_id: self.playlist_id.clone(),
                    clip_id: key.clone(),
                });
            }
            clip.validate()?;
        }
        Ok(())
    }

    pub fn total_duration_tick(&self) -> u64 {
        self.clips.values().map(|c| c.end_tick).max().unwrap_or(0)
    }

    pub fn overlapping_pairs(&self) -> Vec<(String, String)> {
        let items: Vec<&ClipState> = self.clips.values().collect();
        let mut pairs = Vec::new();
        for i in 0..items.len() {
            for j in (i + 1)..items.len() {
                if items[i].overlaps(items[j]) {
                    pairs.push((items[i].clip_id.clone(), items[j].clip_id.clone()));
                }
            }
        }
        pairs
    }

    pub fn clip_count_by_kind(&self) -> BTreeMap<ClipKind, usize> {
        let mut counts = BTreeMap::new();
        for clip in self.clips.values() {
            *counts.entry(clip.kind).or_insert(0) += 1;
        }
        counts
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffTolerance {
    pub tick_tolerance: u64,
    pub gain_tolerance_mb: i32,
    pub fade_tolerance_tick: u64,
    pub pitch_tolerance_cents: i32,
    pub ignore_muted_clips: bool,
    pub ignore_name_changes: bool,
    pub ignore_metadata_keys: BTreeSet<String>,
    pub ignore_tags: bool,
}

impl DiffTolerance {
    pub fn strict() -> Self {
        Self {
            tick_tolerance: 0,
            gain_tolerance_mb: 0,
            fade_tolerance_tick: 0,
            pitch_tolerance_cents: 0,
            ignore_muted_clips: false,
            ignore_name_changes: false,
            ignore_metadata_keys: BTreeSet::new(),
            ignore_tags: false,
        }
    }

    pub fn validate(&self) -> Result<(), PlaylistDiffError> {
        if self.gain_tolerance_mb < 0 {
            return Err(PlaylistDiffError::InvalidTolerance {
                field: "gain_tolerance_mb",
            });
        }
        if self.pitch_tolerance_cents < 0 {
            return Err(PlaylistDiffError::InvalidTolerance {
                field: "pitch_tolerance_cents",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FieldChangeKind {
    Name,
    ClipKind,
    Timing,
    SourceAsset,
    SourceOffset,
    Gain,
    FadeIn,
    FadeOut,
    Muted,
    Locked,
    Pitch,
    Tags,
    Metadata,
}

impl FieldChangeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Name => "名称",
            Self::ClipKind => "类型",
            Self::Timing => "时间范围",
            Self::SourceAsset => "源素材",
            Self::SourceOffset => "源偏移",
            Self::Gain => "增益",
            Self::FadeIn => "淡入",
            Self::FadeOut => "淡出",
            Self::Muted => "静音",
            Self::Locked => "锁定",
            Self::Pitch => "音高",
            Self::Tags => "标签",
            Self::Metadata => "元数据",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldChange {
    pub field: FieldChangeKind,
    pub key: Option<String>,
    pub before: String,
    pub after: String,
    pub numeric_delta: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClipDiffStatus {
    Added,
    Removed,
    Modified,
    Unchanged,
}

impl ClipDiffStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Added => "新增",
            Self::Removed => "删除",
            Self::Modified => "修改",
            Self::Unchanged => "未变更",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipDiffEntry {
    pub clip_id: String,
    pub status: ClipDiffStatus,
    pub before: Option<ClipState>,
    pub after: Option<ClipState>,
    pub changes: Vec<FieldChange>,
    pub timing_shift_tick: Option<i64>,
    pub duration_delta_tick: Option<i64>,
    pub gain_delta_mb: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffSummary {
    pub total_base_clips: usize,
    pub total_target_clips: usize,
    pub added_count: usize,
    pub removed_count: usize,
    pub modified_count: usize,
    pub unchanged_count: usize,
    pub timing_change_count: usize,
    pub gain_change_count: usize,
    pub source_change_count: usize,
    pub mute_toggle_count: usize,
    pub base_span_tick: u64,
    pub target_span_tick: u64,
    pub span_delta_tick: i64,
    pub is_identical: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistDiffReport {
    pub track_id: String,
    pub base_playlist_id: String,
    pub target_playlist_id: String,
    pub base_version: u32,
    pub target_version: u32,
    pub entries: BTreeMap<String, ClipDiffEntry>,
    pub summary: DiffSummary,
    pub changed_fields_histogram: BTreeMap<FieldChangeKind, usize>,
}

impl PlaylistDiffReport {
    pub fn added_ids(&self) -> BTreeSet<String> {
        self.entries
            .values()
            .filter(|e| e.status == ClipDiffStatus::Added)
            .map(|e| e.clip_id.clone())
            .collect()
    }

    pub fn removed_ids(&self) -> BTreeSet<String> {
        self.entries
            .values()
            .filter(|e| e.status == ClipDiffStatus::Removed)
            .map(|e| e.clip_id.clone())
            .collect()
    }

    pub fn modified_ids(&self) -> BTreeSet<String> {
        self.entries
            .values()
            .filter(|e| e.status == ClipDiffStatus::Modified)
            .map(|e| e.clip_id.clone())
            .collect()
    }

    pub fn entries_by_status(&self, status: ClipDiffStatus) -> Vec<&ClipDiffEntry> {
        self.entries
            .values()
            .filter(|e| e.status == status)
            .collect()
    }

    pub fn filter_by_field(&self, field: FieldChangeKind) -> Vec<&ClipDiffEntry> {
        self.entries
            .values()
            .filter(|e| e.changes.iter().any(|c| c.field == field))
            .collect()
    }

    pub fn format_chinese_summary(&self) -> String {
        let s = &self.summary;
        format!(
            "轨道 {} 播放列表差异（{} v{} -> {} v{}）：新增 {}，删除 {}，修改 {}，未变更 {}，跨度变化 {} 刻",
            self.track_id,
            self.base_playlist_id,
            self.base_version,
            self.target_playlist_id,
            self.target_version,
            s.added_count,
            s.removed_count,
            s.modified_count,
            s.unchanged_count,
            s.span_delta_tick
        )
    }
}

fn signed_delta_u64(before: u64, after: u64) -> i64 {
    if after >= before {
        i64::try_from(after - before).unwrap_or(i64::MAX)
    } else {
        let mag = i64::try_from(before - after).unwrap_or(i64::MAX);
        mag.saturating_neg()
    }
}

fn abs_diff_u64(a: u64, b: u64) -> u64 {
    a.abs_diff(b)
}

fn abs_diff_i32(a: i32, b: i32) -> u32 {
    a.abs_diff(b)
}

fn format_tags(tags: &BTreeSet<String>) -> String {
    tags.iter().cloned().collect::<Vec<_>>().join(",")
}

pub fn compute_clip_changes(
    base: &ClipState,
    target: &ClipState,
    tolerance: &DiffTolerance,
) -> Vec<FieldChange> {
    let mut changes = Vec::new();
    if !tolerance.ignore_name_changes && base.name != target.name {
        changes.push(FieldChange {
            field: FieldChangeKind::Name,
            key: None,
            before: base.name.clone(),
            after: target.name.clone(),
            numeric_delta: None,
        });
    }
    if base.kind != target.kind {
        changes.push(FieldChange {
            field: FieldChangeKind::ClipKind,
            key: None,
            before: base.kind.label_zh().to_string(),
            after: target.kind.label_zh().to_string(),
            numeric_delta: None,
        });
    }
    let start_diff = abs_diff_u64(base.start_tick, target.start_tick);
    let end_diff = abs_diff_u64(base.end_tick, target.end_tick);
    if start_diff > tolerance.tick_tolerance || end_diff > tolerance.tick_tolerance {
        changes.push(FieldChange {
            field: FieldChangeKind::Timing,
            key: None,
            before: format!("{}-{}", base.start_tick, base.end_tick),
            after: format!("{}-{}", target.start_tick, target.end_tick),
            numeric_delta: Some(signed_delta_u64(base.start_tick, target.start_tick)),
        });
    }
    if base.source_asset_id != target.source_asset_id {
        changes.push(FieldChange {
            field: FieldChangeKind::SourceAsset,
            key: None,
            before: base.source_asset_id.clone(),
            after: target.source_asset_id.clone(),
            numeric_delta: None,
        });
    }
    if abs_diff_u64(base.source_offset_tick, target.source_offset_tick) > tolerance.tick_tolerance {
        changes.push(FieldChange {
            field: FieldChangeKind::SourceOffset,
            key: None,
            before: base.source_offset_tick.to_string(),
            after: target.source_offset_tick.to_string(),
            numeric_delta: Some(signed_delta_u64(
                base.source_offset_tick,
                target.source_offset_tick,
            )),
        });
    }
    let gain_tol = u32::try_from(tolerance.gain_tolerance_mb.max(0)).unwrap_or(0);
    if abs_diff_i32(base.gain_db_millibels, target.gain_db_millibels) > gain_tol {
        changes.push(FieldChange {
            field: FieldChangeKind::Gain,
            key: None,
            before: base.gain_db_millibels.to_string(),
            after: target.gain_db_millibels.to_string(),
            numeric_delta: Some(i64::from(target.gain_db_millibels - base.gain_db_millibels)),
        });
    }
    if abs_diff_u64(base.fade_in_tick, target.fade_in_tick) > tolerance.fade_tolerance_tick {
        changes.push(FieldChange {
            field: FieldChangeKind::FadeIn,
            key: None,
            before: base.fade_in_tick.to_string(),
            after: target.fade_in_tick.to_string(),
            numeric_delta: Some(signed_delta_u64(base.fade_in_tick, target.fade_in_tick)),
        });
    }
    if abs_diff_u64(base.fade_out_tick, target.fade_out_tick) > tolerance.fade_tolerance_tick {
        changes.push(FieldChange {
            field: FieldChangeKind::FadeOut,
            key: None,
            before: base.fade_out_tick.to_string(),
            after: target.fade_out_tick.to_string(),
            numeric_delta: Some(signed_delta_u64(base.fade_out_tick, target.fade_out_tick)),
        });
    }
    if base.muted != target.muted {
        changes.push(FieldChange {
            field: FieldChangeKind::Muted,
            key: None,
            before: if base.muted {
                "静音".to_string()
            } else {
                "开启".to_string()
            },
            after: if target.muted {
                "静音".to_string()
            } else {
                "开启".to_string()
            },
            numeric_delta: None,
        });
    }
    if base.locked != target.locked {
        changes.push(FieldChange {
            field: FieldChangeKind::Locked,
            key: None,
            before: if base.locked {
                "锁定".to_string()
            } else {
                "解锁".to_string()
            },
            after: if target.locked {
                "锁定".to_string()
            } else {
                "解锁".to_string()
            },
            numeric_delta: None,
        });
    }
    let pitch_tol = u32::try_from(tolerance.pitch_tolerance_cents.max(0)).unwrap_or(0);
    if abs_diff_i32(base.pitch_semitones_cents, target.pitch_semitones_cents) > pitch_tol {
        changes.push(FieldChange {
            field: FieldChangeKind::Pitch,
            key: None,
            before: base.pitch_semitones_cents.to_string(),
            after: target.pitch_semitones_cents.to_string(),
            numeric_delta: Some(i64::from(
                target.pitch_semitones_cents - base.pitch_semitones_cents,
            )),
        });
    }
    if !tolerance.ignore_tags && base.tags != target.tags {
        changes.push(FieldChange {
            field: FieldChangeKind::Tags,
            key: None,
            before: format_tags(&base.tags),
            after: format_tags(&target.tags),
            numeric_delta: None,
        });
    }
    let mut all_keys = BTreeSet::new();
    for key in base.metadata.keys() {
        if !tolerance.ignore_metadata_keys.contains(key) {
            all_keys.insert(key.clone());
        }
    }
    for key in target.metadata.keys() {
        if !tolerance.ignore_metadata_keys.contains(key) {
            all_keys.insert(key.clone());
        }
    }
    for key in all_keys {
        let bv = base.metadata.get(&key);
        let tv = target.metadata.get(&key);
        if bv != tv {
            changes.push(FieldChange {
                field: FieldChangeKind::Metadata,
                key: Some(key),
                before: bv.cloned().unwrap_or_default(),
                after: tv.cloned().unwrap_or_default(),
                numeric_delta: None,
            });
        }
    }
    changes
}

pub fn diff_playlists(
    base: &TrackPlaylistVersion,
    target: &TrackPlaylistVersion,
    tolerance: &DiffTolerance,
) -> Result<PlaylistDiffReport, PlaylistDiffError> {
    tolerance.validate()?;
    base.validate()?;
    target.validate()?;
    if base.track_id != target.track_id {
        return Err(PlaylistDiffError::TrackMismatch {
            base_track_id: base.track_id.clone(),
            target_track_id: target.track_id.clone(),
        });
    }

    let mut all_ids = BTreeSet::new();
    for (id, clip) in &base.clips {
        if tolerance.ignore_muted_clips && clip.muted {
            continue;
        }
        all_ids.insert(id.clone());
    }
    for (id, clip) in &target.clips {
        if tolerance.ignore_muted_clips && clip.muted {
            continue;
        }
        all_ids.insert(id.clone());
    }

    let mut entries = BTreeMap::new();
    let mut histogram = BTreeMap::new();
    let mut added_count = 0usize;
    let mut removed_count = 0usize;
    let mut modified_count = 0usize;
    let mut unchanged_count = 0usize;
    let mut timing_change_count = 0usize;
    let mut gain_change_count = 0usize;
    let mut source_change_count = 0usize;
    let mut mute_toggle_count = 0usize;

    for id in all_ids {
        let base_clip = base
            .clips
            .get(&id)
            .filter(|c| !(tolerance.ignore_muted_clips && c.muted));
        let target_clip = target
            .clips
            .get(&id)
            .filter(|c| !(tolerance.ignore_muted_clips && c.muted));

        let entry = match (base_clip, target_clip) {
            (None, Some(t)) => {
                added_count += 1;
                ClipDiffEntry {
                    clip_id: id.clone(),
                    status: ClipDiffStatus::Added,
                    before: None,
                    after: Some(t.clone()),
                    changes: Vec::new(),
                    timing_shift_tick: None,
                    duration_delta_tick: None,
                    gain_delta_mb: None,
                }
            }
            (Some(b), None) => {
                removed_count += 1;
                ClipDiffEntry {
                    clip_id: id.clone(),
                    status: ClipDiffStatus::Removed,
                    before: Some(b.clone()),
                    after: None,
                    changes: Vec::new(),
                    timing_shift_tick: None,
                    duration_delta_tick: None,
                    gain_delta_mb: None,
                }
            }
            (Some(b), Some(t)) => {
                let changes = compute_clip_changes(b, t, tolerance);
                if changes.is_empty() {
                    unchanged_count += 1;
                    ClipDiffEntry {
                        clip_id: id.clone(),
                        status: ClipDiffStatus::Unchanged,
                        before: Some(b.clone()),
                        after: Some(t.clone()),
                        changes,
                        timing_shift_tick: Some(0),
                        duration_delta_tick: Some(0),
                        gain_delta_mb: Some(0),
                    }
                } else {
                    modified_count += 1;
                    let mut saw_timing = false;
                    let mut saw_gain = false;
                    let mut saw_source = false;
                    let mut saw_mute = false;
                    for ch in &changes {
                        *histogram.entry(ch.field).or_insert(0) += 1;
                        match ch.field {
                            FieldChangeKind::Timing => saw_timing = true,
                            FieldChangeKind::Gain => saw_gain = true,
                            FieldChangeKind::SourceAsset => saw_source = true,
                            FieldChangeKind::Muted => saw_mute = true,
                            _ => {}
                        }
                    }
                    if saw_timing {
                        timing_change_count += 1;
                    }
                    if saw_gain {
                        gain_change_count += 1;
                    }
                    if saw_source {
                        source_change_count += 1;
                    }
                    if saw_mute {
                        mute_toggle_count += 1;
                    }
                    ClipDiffEntry {
                        clip_id: id.clone(),
                        status: ClipDiffStatus::Modified,
                        before: Some(b.clone()),
                        after: Some(t.clone()),
                        changes,
                        timing_shift_tick: Some(signed_delta_u64(b.start_tick, t.start_tick)),
                        duration_delta_tick: Some(signed_delta_u64(
                            b.duration_tick(),
                            t.duration_tick(),
                        )),
                        gain_delta_mb: Some(t.gain_db_millibels - b.gain_db_millibels),
                    }
                }
            }
            (None, None) => continue,
        };
        entries.insert(id, entry);
    }

    let base_span = base.total_duration_tick();
    let target_span = target.total_duration_tick();
    let total_base_clips = base
        .clips
        .values()
        .filter(|c| !(tolerance.ignore_muted_clips && c.muted))
        .count();
    let total_target_clips = target
        .clips
        .values()
        .filter(|c| !(tolerance.ignore_muted_clips && c.muted))
        .count();

    let summary = DiffSummary {
        total_base_clips,
        total_target_clips,
        added_count,
        removed_count,
        modified_count,
        unchanged_count,
        timing_change_count,
        gain_change_count,
        source_change_count,
        mute_toggle_count,
        base_span_tick: base_span,
        target_span_tick: target_span,
        span_delta_tick: signed_delta_u64(base_span, target_span),
        is_identical: added_count == 0 && removed_count == 0 && modified_count == 0,
    };

    Ok(PlaylistDiffReport {
        track_id: base.track_id.clone(),
        base_playlist_id: base.playlist_id.clone(),
        target_playlist_id: target.playlist_id.clone(),
        base_version: base.version_number,
        target_version: target.version_number,
        entries,
        summary,
        changed_fields_histogram: histogram,
    })
}

pub fn diff_range_window(
    report: &PlaylistDiffReport,
    start_tick: u64,
    end_tick: u64,
) -> Result<Vec<&ClipDiffEntry>, PlaylistDiffError> {
    if start_tick > end_tick {
        return Err(PlaylistDiffError::InvalidWindowRange {
            start_tick,
            end_tick,
        });
    }
    let overlaps_window =
        |clip: &ClipState| clip.start_tick < end_tick && start_tick < clip.end_tick;
    let hits = report
        .entries
        .values()
        .filter(|entry| {
            entry.before.as_ref().is_some_and(overlaps_window)
                || entry.after.as_ref().is_some_and(overlaps_window)
        })
        .collect();
    Ok(hits)
}

pub fn reverse_diff_report(report: &PlaylistDiffReport) -> PlaylistDiffReport {
    let mut entries = BTreeMap::new();
    for (id, entry) in &report.entries {
        let status = match entry.status {
            ClipDiffStatus::Added => ClipDiffStatus::Removed,
            ClipDiffStatus::Removed => ClipDiffStatus::Added,
            ClipDiffStatus::Modified => ClipDiffStatus::Modified,
            ClipDiffStatus::Unchanged => ClipDiffStatus::Unchanged,
        };
        let changes = entry
            .changes
            .iter()
            .map(|c| FieldChange {
                field: c.field,
                key: c.key.clone(),
                before: c.after.clone(),
                after: c.before.clone(),
                numeric_delta: c.numeric_delta.map(|d| d.saturating_neg()),
            })
            .collect();
        entries.insert(
            id.clone(),
            ClipDiffEntry {
                clip_id: id.clone(),
                status,
                before: entry.after.clone(),
                after: entry.before.clone(),
                changes,
                timing_shift_tick: entry.timing_shift_tick.map(|d| d.saturating_neg()),
                duration_delta_tick: entry.duration_delta_tick.map(|d| d.saturating_neg()),
                gain_delta_mb: entry.gain_delta_mb.map(|d| d.saturating_neg()),
            },
        );
    }

    let s = &report.summary;
    let summary = DiffSummary {
        total_base_clips: s.total_target_clips,
        total_target_clips: s.total_base_clips,
        added_count: s.removed_count,
        removed_count: s.added_count,
        modified_count: s.modified_count,
        unchanged_count: s.unchanged_count,
        timing_change_count: s.timing_change_count,
        gain_change_count: s.gain_change_count,
        source_change_count: s.source_change_count,
        mute_toggle_count: s.mute_toggle_count,
        base_span_tick: s.target_span_tick,
        target_span_tick: s.base_span_tick,
        span_delta_tick: s.span_delta_tick.saturating_neg(),
        is_identical: s.is_identical,
    };

    PlaylistDiffReport {
        track_id: report.track_id.clone(),
        base_playlist_id: report.target_playlist_id.clone(),
        target_playlist_id: report.base_playlist_id.clone(),
        base_version: report.target_version,
        target_version: report.base_version,
        entries,
        summary,
        changed_fields_histogram: report.changed_fields_histogram.clone(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeResolution {
    TakeBase,
    TakeTarget,
    TakeAncestor,
    DropClip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MergeConflictKind {
    ModifyVsModify,
    ModifyVsDelete,
    DeleteVsModify,
    AddVsAddDivergent,
}

impl MergeConflictKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ModifyVsModify => "双方同时修改",
            Self::ModifyVsDelete => "源侧修改而目标侧删除",
            Self::DeleteVsModify => "源侧删除而目标侧修改",
            Self::AddVsAddDivergent => "双方新增内容不一致",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeConflictEntry {
    pub clip_id: String,
    pub kind: MergeConflictKind,
    pub ancestor: Option<ClipState>,
    pub base: Option<ClipState>,
    pub target: Option<ClipState>,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreeWayDiffReport {
    pub track_id: String,
    pub ancestor_playlist_id: String,
    pub base_playlist_id: String,
    pub target_playlist_id: String,
    pub auto_merged_clips: BTreeMap<String, ClipState>,
    pub deleted_clip_ids: BTreeSet<String>,
    pub conflicts: BTreeMap<String, MergeConflictEntry>,
    pub has_conflicts: bool,
}

pub fn diff_three_way(
    ancestor: &TrackPlaylistVersion,
    base: &TrackPlaylistVersion,
    target: &TrackPlaylistVersion,
    tolerance: &DiffTolerance,
) -> Result<ThreeWayDiffReport, PlaylistDiffError> {
    tolerance.validate()?;
    ancestor.validate()?;
    base.validate()?;
    target.validate()?;
    if ancestor.track_id != base.track_id {
        return Err(PlaylistDiffError::TrackMismatch {
            base_track_id: ancestor.track_id.clone(),
            target_track_id: base.track_id.clone(),
        });
    }
    if ancestor.track_id != target.track_id {
        return Err(PlaylistDiffError::TrackMismatch {
            base_track_id: ancestor.track_id.clone(),
            target_track_id: target.track_id.clone(),
        });
    }

    let mut all_ids = BTreeSet::new();
    for id in ancestor.clips.keys() {
        all_ids.insert(id.clone());
    }
    for id in base.clips.keys() {
        all_ids.insert(id.clone());
    }
    for id in target.clips.keys() {
        all_ids.insert(id.clone());
    }

    let mut auto_merged_clips = BTreeMap::new();
    let mut deleted_clip_ids = BTreeSet::new();
    let mut conflicts = BTreeMap::new();

    for id in all_ids {
        let a = ancestor.clips.get(&id);
        let b = base.clips.get(&id);
        let t = target.clips.get(&id);

        match (a, b, t) {
            (None, Some(bc), None) => {
                auto_merged_clips.insert(id, bc.clone());
            }
            (None, None, Some(tc)) => {
                auto_merged_clips.insert(id, tc.clone());
            }
            (None, Some(bc), Some(tc)) => {
                if compute_clip_changes(bc, tc, tolerance).is_empty() {
                    auto_merged_clips.insert(id, bc.clone());
                } else {
                    conflicts.insert(
                        id.clone(),
                        MergeConflictEntry {
                            clip_id: id,
                            kind: MergeConflictKind::AddVsAddDivergent,
                            ancestor: None,
                            base: Some(bc.clone()),
                            target: Some(tc.clone()),
                            reason: "源与目标均新增了同编号但内容不同的片段".to_string(),
                        },
                    );
                }
            }
            (Some(_), None, None) => {
                deleted_clip_ids.insert(id);
            }
            (Some(ac), Some(bc), None) => {
                if compute_clip_changes(ac, bc, tolerance).is_empty() {
                    deleted_clip_ids.insert(id);
                } else {
                    conflicts.insert(
                        id.clone(),
                        MergeConflictEntry {
                            clip_id: id,
                            kind: MergeConflictKind::ModifyVsDelete,
                            ancestor: Some(ac.clone()),
                            base: Some(bc.clone()),
                            target: None,
                            reason: "源侧修改了该片段，但目标侧已将其删除".to_string(),
                        },
                    );
                }
            }
            (Some(ac), None, Some(tc)) => {
                if compute_clip_changes(ac, tc, tolerance).is_empty() {
                    deleted_clip_ids.insert(id);
                } else {
                    conflicts.insert(
                        id.clone(),
                        MergeConflictEntry {
                            clip_id: id,
                            kind: MergeConflictKind::DeleteVsModify,
                            ancestor: Some(ac.clone()),
                            base: None,
                            target: Some(tc.clone()),
                            reason: "源侧已删除该片段，但目标侧对其进行了修改".to_string(),
                        },
                    );
                }
            }
            (Some(ac), Some(bc), Some(tc)) => {
                let b_changed = !compute_clip_changes(ac, bc, tolerance).is_empty();
                let t_changed = !compute_clip_changes(ac, tc, tolerance).is_empty();
                match (b_changed, t_changed) {
                    (false, false) => {
                        auto_merged_clips.insert(id, ac.clone());
                    }
                    (true, false) => {
                        auto_merged_clips.insert(id, bc.clone());
                    }
                    (false, true) => {
                        auto_merged_clips.insert(id, tc.clone());
                    }
                    (true, true) => {
                        if compute_clip_changes(bc, tc, tolerance).is_empty() {
                            auto_merged_clips.insert(id, bc.clone());
                        } else {
                            conflicts.insert(
                                id.clone(),
                                MergeConflictEntry {
                                    clip_id: id,
                                    kind: MergeConflictKind::ModifyVsModify,
                                    ancestor: Some(ac.clone()),
                                    base: Some(bc.clone()),
                                    target: Some(tc.clone()),
                                    reason: "源与目标均基于共同祖先修改了同一片段".to_string(),
                                },
                            );
                        }
                    }
                }
            }
            (None, None, None) => {}
        }
    }

    let has_conflicts = !conflicts.is_empty();
    Ok(ThreeWayDiffReport {
        track_id: ancestor.track_id.clone(),
        ancestor_playlist_id: ancestor.playlist_id.clone(),
        base_playlist_id: base.playlist_id.clone(),
        target_playlist_id: target.playlist_id.clone(),
        auto_merged_clips,
        deleted_clip_ids,
        conflicts,
        has_conflicts,
    })
}

pub fn apply_merge_resolutions(
    report: &ThreeWayDiffReport,
    resolutions: &BTreeMap<String, MergeResolution>,
    output_playlist_id: String,
    output_version_number: u32,
    output_label: String,
    created_at_epoch_ms: u64,
) -> Result<TrackPlaylistVersion, PlaylistDiffError> {
    if output_playlist_id.trim().is_empty() {
        return Err(PlaylistDiffError::EmptyIdentifier {
            field: "output_playlist_id",
        });
    }
    let mut merged = TrackPlaylistVersion::new(
        report.track_id.clone(),
        output_playlist_id,
        output_version_number,
        output_label,
        true,
        Some(report.base_playlist_id.clone()),
        created_at_epoch_ms,
    );
    for clip in report.auto_merged_clips.values() {
        merged.insert_clip(clip.clone())?;
    }
    for (clip_id, conflict) in &report.conflicts {
        let resolution =
            resolutions
                .get(clip_id)
                .ok_or_else(|| PlaylistDiffError::MergeConflict {
                    clip_id: clip_id.clone(),
                    reason: format!("尚未提供冲突决议：{}", conflict.kind.label_zh()),
                })?;
        let selected = match resolution {
            MergeResolution::TakeBase => conflict.base.as_ref(),
            MergeResolution::TakeTarget => conflict.target.as_ref(),
            MergeResolution::TakeAncestor => conflict.ancestor.as_ref(),
            MergeResolution::DropClip => None,
        };
        match (resolution, selected) {
            (MergeResolution::DropClip, _) => {}
            (_, Some(clip)) => {
                merged.insert_clip(clip.clone())?;
            }
            (_, None) => {
                return Err(PlaylistDiffError::InvalidMergeSelection {
                    clip_id: clip_id.clone(),
                    reason: "所选合并来源不存在对应片段".to_string(),
                });
            }
        }
    }
    merged.validate()?;
    Ok(merged)
}

#[derive(Debug, Clone, Default)]
pub struct TrackPlaylistRegistry {
    pub tracks: BTreeMap<String, BTreeMap<String, TrackPlaylistVersion>>,
}

impl TrackPlaylistRegistry {
    pub fn new() -> Self {
        Self {
            tracks: BTreeMap::new(),
        }
    }

    pub fn register_version(
        &mut self,
        version: TrackPlaylistVersion,
    ) -> Result<(), PlaylistDiffError> {
        version.validate()?;
        let versions = self.tracks.entry(version.track_id.clone()).or_default();
        if versions.contains_key(&version.playlist_id) {
            return Err(PlaylistDiffError::DuplicatePlaylistId {
                track_id: version.track_id,
                playlist_id: version.playlist_id,
            });
        }
        if version.is_active {
            for existing in versions.values_mut() {
                existing.is_active = false;
            }
        }
        versions.insert(version.playlist_id.clone(), version);
        Ok(())
    }

    pub fn get_version(
        &self,
        track_id: &str,
        playlist_id: &str,
    ) -> Result<&TrackPlaylistVersion, PlaylistDiffError> {
        let versions =
            self.tracks
                .get(track_id)
                .ok_or_else(|| PlaylistDiffError::TrackNotFound {
                    track_id: track_id.to_string(),
                })?;
        versions
            .get(playlist_id)
            .ok_or_else(|| PlaylistDiffError::PlaylistNotFound {
                track_id: track_id.to_string(),
                playlist_id: playlist_id.to_string(),
            })
    }

    pub fn active_version(
        &self,
        track_id: &str,
    ) -> Result<Option<&TrackPlaylistVersion>, PlaylistDiffError> {
        let versions =
            self.tracks
                .get(track_id)
                .ok_or_else(|| PlaylistDiffError::TrackNotFound {
                    track_id: track_id.to_string(),
                })?;
        Ok(versions.values().find(|v| v.is_active))
    }

    pub fn diff_versions(
        &self,
        track_id: &str,
        base_id: &str,
        target_id: &str,
        tolerance: &DiffTolerance,
    ) -> Result<PlaylistDiffReport, PlaylistDiffError> {
        let base = self.get_version(track_id, base_id)?;
        let target = self.get_version(track_id, target_id)?;
        diff_playlists(base, target, tolerance)
    }

    pub fn diff_all_against_active(
        &self,
        track_id: &str,
        tolerance: &DiffTolerance,
    ) -> Result<BTreeMap<String, PlaylistDiffReport>, PlaylistDiffError> {
        let versions =
            self.tracks
                .get(track_id)
                .ok_or_else(|| PlaylistDiffError::TrackNotFound {
                    track_id: track_id.to_string(),
                })?;
        let active = match versions.values().find(|v| v.is_active) {
            Some(v) => v,
            None => {
                return Err(PlaylistDiffError::PlaylistNotFound {
                    track_id: track_id.to_string(),
                    playlist_id: "active".to_string(),
                });
            }
        };
        let mut reports = BTreeMap::new();
        for (id, version) in versions {
            if id == &active.playlist_id {
                continue;
            }
            let report = diff_playlists(active, version, tolerance)?;
            reports.insert(id.clone(), report);
        }
        Ok(reports)
    }

    pub fn diff_three_way(
        &self,
        track_id: &str,
        ancestor_id: &str,
        base_id: &str,
        target_id: &str,
        tolerance: &DiffTolerance,
    ) -> Result<ThreeWayDiffReport, PlaylistDiffError> {
        let ancestor = self.get_version(track_id, ancestor_id)?;
        let base = self.get_version(track_id, base_id)?;
        let target = self.get_version(track_id, target_id)?;
        diff_three_way(ancestor, base, target, tolerance)
    }
}

#[cfg(test)]
mod tests;
