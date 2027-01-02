use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq)]
pub enum ScratchpadCloneError {
    EmptySectionId,
    EmptyScratchpadId,
    EmptyTrackId,
    InvalidTimeRange,
    SectionNotFound(String),
    ScratchpadNotFound(String),
    DuplicateScratchpadId(String),
    SourceRangeOutOfBounds,
    InvalidTempoScale,
    InvalidGainDb,
    InvalidCrossfadeTicks,
    InvalidMergeRange,
    AuditionNotActive,
    EmptyAuditionPair,
    LockedMainTimeline,
    ConflictDetected(usize),
    RevisionMismatch { expected: u64, actual: u64 },
    UndoStackEmpty,
    CapacityExceeded(usize),
}

impl fmt::Display for ScratchpadCloneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySectionId => write!(f, "段落标识不能为空"),
            Self::EmptyScratchpadId => write!(f, "草稿板标识不能为空"),
            Self::EmptyTrackId => write!(f, "轨道标识不能为空"),
            Self::InvalidTimeRange => write!(f, "时间区间无效，起点必须小于终点"),
            Self::SectionNotFound(id) => write!(f, "未找到主时间轴段落: {id}"),
            Self::ScratchpadNotFound(id) => write!(f, "未找到草稿板槽位: {id}"),
            Self::DuplicateScratchpadId(id) => write!(f, "草稿板标识已存在: {id}"),
            Self::SourceRangeOutOfBounds => write!(f, "源片段或自动化区间超出段落范围"),
            Self::InvalidTempoScale => write!(f, "速度缩放倍率必须为有限正数"),
            Self::InvalidGainDb => write!(f, "增益分贝值必须为有限值且在 -96.0 到 24.0 之间"),
            Self::InvalidCrossfadeTicks => write!(f, "交叉淡化时长超过段落长度的一半"),
            Self::InvalidMergeRange => write!(f, "合入目标区间无效"),
            Self::AuditionNotActive => write!(f, "当前未处于 AB 试听状态"),
            Self::EmptyAuditionPair => write!(f, "AB 试听需要有效的段落与草稿板配对"),
            Self::LockedMainTimeline => write!(f, "主时间轴目标段落已锁定，禁止合入"),
            Self::ConflictDetected(count) => write!(f, "检测到 {count} 处合入冲突，已中止合入"),
            Self::RevisionMismatch { expected, actual } => {
                write!(f, "主时间轴版本号不匹配，预期 {expected}，实际 {actual}")
            }
            Self::UndoStackEmpty => write!(f, "撤销栈为空，无可撤销的合入操作"),
            Self::CapacityExceeded(limit) => write!(f, "草稿板数量超过上限: {limit}"),
        }
    }
}

impl Error for ScratchpadCloneError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TickRange {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl TickRange {
    pub fn new(start_tick: u64, end_tick: u64) -> Result<Self, ScratchpadCloneError> {
        if start_tick >= end_tick {
            return Err(ScratchpadCloneError::InvalidTimeRange);
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }

    pub fn len(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn is_empty(&self) -> bool {
        self.start_tick >= self.end_tick
    }

    pub fn overlaps(&self, other: Self) -> bool {
        self.start_tick < other.end_tick && other.start_tick < self.end_tick
    }

    pub fn contains(&self, other: Self) -> bool {
        self.start_tick <= other.start_tick && other.end_tick <= self.end_tick
    }

    pub fn shifted_by(&self, delta: u64) -> Self {
        Self {
            start_tick: self.start_tick.saturating_add(delta),
            end_tick: self.end_tick.saturating_add(delta),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipSnapshot {
    pub clip_id: String,
    pub track_id: String,
    pub range: TickRange,
    pub gain_db: f64,
    pub muted: bool,
    pub pitch_semitones: i32,
    pub version: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationPoint {
    pub tick_offset: u64,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationLaneSnapshot {
    pub lane_id: String,
    pub track_id: String,
    pub parameter_name: String,
    pub points: Vec<AutomationPoint>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SectionTemplate {
    pub section_id: String,
    pub title: String,
    pub range: TickRange,
    pub clips: BTreeMap<String, ClipSnapshot>,
    pub automation_lanes: BTreeMap<String, AutomationLaneSnapshot>,
    pub tempo_bpm: f64,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub markers: BTreeSet<u64>,
    pub revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloneMode {
    DeepCopy,
    LinkedMirror,
    ClipsOnly,
    AutomationOnly,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CloneOptions {
    pub mode: CloneMode,
    pub include_markers: bool,
    pub include_muted_clips: bool,
    pub track_filter: BTreeSet<String>,
    pub tempo_scale: f64,
    pub gain_offset_db: f64,
    pub crossfade_ticks: u64,
    pub preserve_relative_offsets: bool,
}

impl Default for CloneOptions {
    fn default() -> Self {
        Self {
            mode: CloneMode::DeepCopy,
            include_markers: true,
            include_muted_clips: true,
            track_filter: BTreeSet::new(),
            tempo_scale: 1.0,
            gain_offset_db: 0.0,
            crossfade_ticks: 0,
            preserve_relative_offsets: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScratchpadStatus {
    Draft,
    Auditioning,
    ReadyToMerge,
    Merged,
    Archived,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScratchpadSlot {
    pub scratchpad_id: String,
    pub source_section_id: String,
    pub source_revision: u64,
    pub label: String,
    pub clone_mode: CloneMode,
    pub range: TickRange,
    pub clips: BTreeMap<String, ClipSnapshot>,
    pub automation_lanes: BTreeMap<String, AutomationLaneSnapshot>,
    pub markers: BTreeSet<u64>,
    pub status: ScratchpadStatus,
    pub crossfade_ticks: u64,
    pub revision: u64,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditionSide {
    MainA,
    ScratchpadB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditionSwitchPolicy {
    Immediate,
    QuantizedBar(u64),
    Crossfade(u64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditionSession {
    pub active_side: AuditionSide,
    pub section_id: String,
    pub scratchpad_id: String,
    pub loop_range: TickRange,
    pub playhead_tick: u64,
    pub switch_policy: AuditionSwitchPolicy,
    pub loudness_match_db: f64,
    pub switch_count: u64,
    pub mute_other_tracks: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeStrategy {
    ReplaceInPlace,
    OverwriteRange,
    RippleInsert,
    LayerMerge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictResolution {
    PreferScratchpad,
    PreferMain,
    AbortOnConflict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergePlan {
    pub scratchpad_id: String,
    pub target_section_id: String,
    pub strategy: MergeStrategy,
    pub conflict_resolution: ConflictResolution,
    pub target_range: TickRange,
    pub expected_main_revision: u64,
    pub crossfade_ticks: u64,
    pub added_clips: BTreeSet<String>,
    pub replaced_clips: BTreeSet<String>,
    pub removed_clips: BTreeSet<String>,
    pub conflicts: BTreeSet<String>,
    pub ripple_shift_ticks: u64,
    pub requires_backup: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeReceipt {
    pub merge_id: u64,
    pub scratchpad_id: String,
    pub target_section_id: String,
    pub strategy: MergeStrategy,
    pub new_main_revision: u64,
    pub merged_clip_count: usize,
    pub merged_lane_count: usize,
    pub ripple_shift_ticks: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SectionDiff {
    pub added_clips: BTreeSet<String>,
    pub removed_clips: BTreeSet<String>,
    pub modified_clips: BTreeSet<String>,
    pub added_lanes: BTreeSet<String>,
    pub removed_lanes: BTreeSet<String>,
    pub modified_lanes: BTreeSet<String>,
}

#[derive(Debug, Clone)]
struct UndoRecord {
    previous_section: SectionTemplate,
    previous_ripple_shifts: BTreeMap<String, TickRange>,
}

#[derive(Debug, Clone)]
pub struct ScratchpadWorkspace {
    main_sections: BTreeMap<String, SectionTemplate>,
    scratchpads: BTreeMap<String, ScratchpadSlot>,
    audition: Option<AuditionSession>,
    undo_stack: Vec<UndoRecord>,
    merge_history: Vec<MergeReceipt>,
    locked_sections: BTreeSet<String>,
    max_scratchpads: usize,
    next_merge_id: u64,
}

impl ScratchpadWorkspace {
    pub fn new(max_scratchpads: usize) -> Self {
        Self {
            main_sections: BTreeMap::new(),
            scratchpads: BTreeMap::new(),
            audition: None,
            undo_stack: Vec::new(),
            merge_history: Vec::new(),
            locked_sections: BTreeSet::new(),
            max_scratchpads: max_scratchpads.max(1),
            next_merge_id: 1,
        }
    }

    pub fn register_main_section(
        &mut self,
        section: SectionTemplate,
    ) -> Result<(), ScratchpadCloneError> {
        if section.section_id.trim().is_empty() {
            return Err(ScratchpadCloneError::EmptySectionId);
        }
        if section.range.is_empty() {
            return Err(ScratchpadCloneError::InvalidTimeRange);
        }
        if !section.tempo_bpm.is_finite() || section.tempo_bpm <= 0.0 {
            return Err(ScratchpadCloneError::InvalidTempoScale);
        }
        for clip in section.clips.values() {
            if clip.track_id.trim().is_empty() {
                return Err(ScratchpadCloneError::EmptyTrackId);
            }
            if !is_valid_gain_db(clip.gain_db) {
                return Err(ScratchpadCloneError::InvalidGainDb);
            }
            if !section.range.contains(clip.range) {
                return Err(ScratchpadCloneError::SourceRangeOutOfBounds);
            }
        }
        for lane in section.automation_lanes.values() {
            if lane.track_id.trim().is_empty() {
                return Err(ScratchpadCloneError::EmptyTrackId);
            }
            let max_offset = section.range.len();
            if lane.points.iter().any(|p| p.tick_offset > max_offset) {
                return Err(ScratchpadCloneError::SourceRangeOutOfBounds);
            }
        }
        self.main_sections
            .insert(section.section_id.clone(), section);
        Ok(())
    }

    pub fn main_section(&self, section_id: &str) -> Option<&SectionTemplate> {
        self.main_sections.get(section_id)
    }

    pub fn scratchpad(&self, scratchpad_id: &str) -> Option<&ScratchpadSlot> {
        self.scratchpads.get(scratchpad_id)
    }

    pub fn audition_session(&self) -> Option<&AuditionSession> {
        self.audition.as_ref()
    }

    pub fn merge_history(&self) -> &[MergeReceipt] {
        &self.merge_history
    }

    pub fn set_section_locked(
        &mut self,
        section_id: &str,
        locked: bool,
    ) -> Result<(), ScratchpadCloneError> {
        if !self.main_sections.contains_key(section_id) {
            return Err(ScratchpadCloneError::SectionNotFound(
                section_id.to_string(),
            ));
        }
        if locked {
            self.locked_sections.insert(section_id.to_string());
        } else {
            self.locked_sections.remove(section_id);
        }
        Ok(())
    }

    pub fn clone_section_to_scratchpad(
        &mut self,
        source_section_id: &str,
        scratchpad_id: &str,
        label: &str,
        options: &CloneOptions,
    ) -> Result<ScratchpadSlot, ScratchpadCloneError> {
        if source_section_id.trim().is_empty() {
            return Err(ScratchpadCloneError::EmptySectionId);
        }
        if scratchpad_id.trim().is_empty() {
            return Err(ScratchpadCloneError::EmptyScratchpadId);
        }
        if self.scratchpads.contains_key(scratchpad_id) {
            return Err(ScratchpadCloneError::DuplicateScratchpadId(
                scratchpad_id.to_string(),
            ));
        }
        if self.scratchpads.len() >= self.max_scratchpads {
            return Err(ScratchpadCloneError::CapacityExceeded(self.max_scratchpads));
        }
        if !options.tempo_scale.is_finite() || options.tempo_scale <= 0.0 {
            return Err(ScratchpadCloneError::InvalidTempoScale);
        }
        if !options.gain_offset_db.is_finite() {
            return Err(ScratchpadCloneError::InvalidGainDb);
        }

        let source = self
            .main_sections
            .get(source_section_id)
            .ok_or_else(|| ScratchpadCloneError::SectionNotFound(source_section_id.to_string()))?;

        let scaled_len = ((source.range.len() as f64) / options.tempo_scale).round() as u64;
        let clamped_len = scaled_len.max(1);
        if options.crossfade_ticks > clamped_len / 2 {
            return Err(ScratchpadCloneError::InvalidCrossfadeTicks);
        }

        let target_start = if options.preserve_relative_offsets {
            source.range.start_tick
        } else {
            0
        };
        let target_range = TickRange::new(target_start, target_start.saturating_add(clamped_len))?;

        let include_clips = matches!(
            options.mode,
            CloneMode::DeepCopy | CloneMode::LinkedMirror | CloneMode::ClipsOnly
        );
        let include_lanes = matches!(
            options.mode,
            CloneMode::DeepCopy | CloneMode::LinkedMirror | CloneMode::AutomationOnly
        );

        let mut clips = BTreeMap::new();
        if include_clips {
            for (clip_id, clip) in &source.clips {
                if !options.track_filter.is_empty()
                    && !options.track_filter.contains(&clip.track_id)
                {
                    continue;
                }
                if !options.include_muted_clips && clip.muted {
                    continue;
                }
                let next_gain = (clip.gain_db + options.gain_offset_db).clamp(-96.0, 24.0);
                if !is_valid_gain_db(next_gain) {
                    return Err(ScratchpadCloneError::InvalidGainDb);
                }
                let rel_start = clip
                    .range
                    .start_tick
                    .saturating_sub(source.range.start_tick);
                let rel_end = clip.range.end_tick.saturating_sub(source.range.start_tick);
                let mapped_start = target_start
                    .saturating_add(((rel_start as f64) / options.tempo_scale).round() as u64);
                let mapped_end = target_start
                    .saturating_add(((rel_end as f64) / options.tempo_scale).round() as u64)
                    .max(mapped_start.saturating_add(1))
                    .min(target_range.end_tick);
                let mapped_range = TickRange::new(mapped_start, mapped_end)?;
                clips.insert(
                    clip_id.clone(),
                    ClipSnapshot {
                        clip_id: clip.clip_id.clone(),
                        track_id: clip.track_id.clone(),
                        range: mapped_range,
                        gain_db: next_gain,
                        muted: clip.muted,
                        pitch_semitones: clip.pitch_semitones,
                        version: clip.version,
                    },
                );
            }
        }

        let mut automation_lanes = BTreeMap::new();
        if include_lanes {
            for (lane_id, lane) in &source.automation_lanes {
                if !options.track_filter.is_empty()
                    && !options.track_filter.contains(&lane.track_id)
                {
                    continue;
                }
                let points = lane
                    .points
                    .iter()
                    .map(|p| AutomationPoint {
                        tick_offset: (((p.tick_offset as f64) / options.tempo_scale).round()
                            as u64)
                            .min(clamped_len),
                        value: p.value,
                    })
                    .collect();
                automation_lanes.insert(
                    lane_id.clone(),
                    AutomationLaneSnapshot {
                        lane_id: lane.lane_id.clone(),
                        track_id: lane.track_id.clone(),
                        parameter_name: lane.parameter_name.clone(),
                        points,
                    },
                );
            }
        }

        let markers = if options.include_markers {
            source
                .markers
                .iter()
                .map(|m| (((*m as f64) / options.tempo_scale).round() as u64).min(clamped_len))
                .collect()
        } else {
            BTreeSet::new()
        };

        let slot = ScratchpadSlot {
            scratchpad_id: scratchpad_id.to_string(),
            source_section_id: source.section_id.clone(),
            source_revision: source.revision,
            label: label.to_string(),
            clone_mode: options.mode,
            range: target_range,
            clips,
            automation_lanes,
            markers,
            status: ScratchpadStatus::Draft,
            crossfade_ticks: options.crossfade_ticks,
            revision: 1,
            notes: Vec::new(),
        };

        self.scratchpads
            .insert(scratchpad_id.to_string(), slot.clone());
        Ok(slot)
    }

    pub fn modify_scratchpad_clip_gain(
        &mut self,
        scratchpad_id: &str,
        clip_id: &str,
        delta_db: f64,
    ) -> Result<(), ScratchpadCloneError> {
        if !delta_db.is_finite() {
            return Err(ScratchpadCloneError::InvalidGainDb);
        }
        let slot = self
            .scratchpads
            .get_mut(scratchpad_id)
            .ok_or_else(|| ScratchpadCloneError::ScratchpadNotFound(scratchpad_id.to_string()))?;
        let clip = slot.clips.get_mut(clip_id).ok_or_else(|| {
            ScratchpadCloneError::SectionNotFound(format!("{scratchpad_id}:{clip_id}"))
        })?;
        let next_gain = clip.gain_db + delta_db;
        if !is_valid_gain_db(next_gain) {
            return Err(ScratchpadCloneError::InvalidGainDb);
        }
        clip.gain_db = next_gain;
        clip.version = clip.version.saturating_add(1);
        slot.revision = slot.revision.saturating_add(1);
        if slot.status == ScratchpadStatus::Draft {
            slot.status = ScratchpadStatus::ReadyToMerge;
        }
        Ok(())
    }

    pub fn sync_linked_scratchpads(
        &mut self,
        source_section_id: &str,
    ) -> Result<usize, ScratchpadCloneError> {
        let source = self
            .main_sections
            .get(source_section_id)
            .ok_or_else(|| ScratchpadCloneError::SectionNotFound(source_section_id.to_string()))?
            .clone();

        let mut synced = 0usize;
        for slot in self.scratchpads.values_mut() {
            if slot.clone_mode != CloneMode::LinkedMirror {
                continue;
            }
            if slot.source_section_id != source_section_id {
                continue;
            }
            if slot.status == ScratchpadStatus::Archived {
                continue;
            }
            if slot.source_revision == source.revision {
                continue;
            }
            slot.range = source.range;
            slot.clips = source.clips.clone();
            slot.automation_lanes = source.automation_lanes.clone();
            slot.markers = source.markers.clone();
            slot.source_revision = source.revision;
            slot.revision = slot.revision.saturating_add(1);
            synced += 1;
        }
        Ok(synced)
    }

    pub fn start_ab_audition(
        &mut self,
        section_id: &str,
        scratchpad_id: &str,
        switch_policy: AuditionSwitchPolicy,
        loudness_match_db: f64,
        mute_other_tracks: bool,
    ) -> Result<AuditionSession, ScratchpadCloneError> {
        if section_id.trim().is_empty() || scratchpad_id.trim().is_empty() {
            return Err(ScratchpadCloneError::EmptyAuditionPair);
        }
        if !loudness_match_db.is_finite() || !is_valid_gain_db(loudness_match_db) {
            return Err(ScratchpadCloneError::InvalidGainDb);
        }
        let main = self
            .main_sections
            .get(section_id)
            .ok_or_else(|| ScratchpadCloneError::SectionNotFound(section_id.to_string()))?;
        let slot = self
            .scratchpads
            .get_mut(scratchpad_id)
            .ok_or_else(|| ScratchpadCloneError::ScratchpadNotFound(scratchpad_id.to_string()))?;
        slot.status = ScratchpadStatus::Auditioning;

        let loop_end = main.range.end_tick.max(slot.range.end_tick);
        let loop_start = main.range.start_tick.min(slot.range.start_tick);
        let session = AuditionSession {
            active_side: AuditionSide::MainA,
            section_id: section_id.to_string(),
            scratchpad_id: scratchpad_id.to_string(),
            loop_range: TickRange::new(loop_start, loop_end)?,
            playhead_tick: loop_start,
            switch_policy,
            loudness_match_db,
            switch_count: 0,
            mute_other_tracks,
        };
        self.audition = Some(session.clone());
        Ok(session)
    }

    pub fn switch_ab_side(
        &mut self,
        target_side: AuditionSide,
        current_tick: u64,
    ) -> Result<AuditionSession, ScratchpadCloneError> {
        let session = self
            .audition
            .as_mut()
            .ok_or(ScratchpadCloneError::AuditionNotActive)?;
        let clamped_tick = current_tick
            .max(session.loop_range.start_tick)
            .min(session.loop_range.end_tick);
        let aligned_tick = match session.switch_policy {
            AuditionSwitchPolicy::Immediate | AuditionSwitchPolicy::Crossfade(_) => clamped_tick,
            AuditionSwitchPolicy::QuantizedBar(bar_ticks) => {
                if bar_ticks == 0 {
                    clamped_tick
                } else {
                    let offset = clamped_tick.saturating_sub(session.loop_range.start_tick);
                    let remainder = offset % bar_ticks;
                    let snapped = if remainder == 0 {
                        clamped_tick
                    } else {
                        clamped_tick.saturating_add(bar_ticks - remainder)
                    };
                    snapped.min(session.loop_range.end_tick)
                }
            }
        };
        if session.active_side != target_side {
            session.active_side = target_side;
            session.switch_count = session.switch_count.saturating_add(1);
        }
        session.playhead_tick = aligned_tick;
        Ok(session.clone())
    }

    pub fn stop_ab_audition(&mut self) -> Result<(), ScratchpadCloneError> {
        let session = self
            .audition
            .take()
            .ok_or(ScratchpadCloneError::AuditionNotActive)?;
        if let Some(slot) = self.scratchpads.get_mut(&session.scratchpad_id)
            && slot.status == ScratchpadStatus::Auditioning
        {
            slot.status = ScratchpadStatus::ReadyToMerge;
        }
        Ok(())
    }

    pub fn diff_scratchpad_vs_main(
        &self,
        scratchpad_id: &str,
        section_id: &str,
    ) -> Result<SectionDiff, ScratchpadCloneError> {
        let slot = self
            .scratchpads
            .get(scratchpad_id)
            .ok_or_else(|| ScratchpadCloneError::ScratchpadNotFound(scratchpad_id.to_string()))?;
        let main = self
            .main_sections
            .get(section_id)
            .ok_or_else(|| ScratchpadCloneError::SectionNotFound(section_id.to_string()))?;

        let mut added_clips = BTreeSet::new();
        let mut removed_clips = BTreeSet::new();
        let mut modified_clips = BTreeSet::new();

        for (id, pad_clip) in &slot.clips {
            match main.clips.get(id) {
                None => {
                    added_clips.insert(id.clone());
                }
                Some(main_clip) => {
                    if main_clip != pad_clip {
                        modified_clips.insert(id.clone());
                    }
                }
            }
        }
        for id in main.clips.keys() {
            if !slot.clips.contains_key(id) {
                removed_clips.insert(id.clone());
            }
        }

        let mut added_lanes = BTreeSet::new();
        let mut removed_lanes = BTreeSet::new();
        let mut modified_lanes = BTreeSet::new();

        for (id, pad_lane) in &slot.automation_lanes {
            match main.automation_lanes.get(id) {
                None => {
                    added_lanes.insert(id.clone());
                }
                Some(main_lane) => {
                    if main_lane != pad_lane {
                        modified_lanes.insert(id.clone());
                    }
                }
            }
        }
        for id in main.automation_lanes.keys() {
            if !slot.automation_lanes.contains_key(id) {
                removed_lanes.insert(id.clone());
            }
        }

        Ok(SectionDiff {
            added_clips,
            removed_clips,
            modified_clips,
            added_lanes,
            removed_lanes,
            modified_lanes,
        })
    }

    pub fn plan_merge(
        &self,
        scratchpad_id: &str,
        target_section_id: &str,
        strategy: MergeStrategy,
        conflict_resolution: ConflictResolution,
        crossfade_ticks: u64,
    ) -> Result<MergePlan, ScratchpadCloneError> {
        let slot = self
            .scratchpads
            .get(scratchpad_id)
            .ok_or_else(|| ScratchpadCloneError::ScratchpadNotFound(scratchpad_id.to_string()))?;
        let main = self
            .main_sections
            .get(target_section_id)
            .ok_or_else(|| ScratchpadCloneError::SectionNotFound(target_section_id.to_string()))?;

        if self.locked_sections.contains(target_section_id) {
            return Err(ScratchpadCloneError::LockedMainTimeline);
        }
        if slot.range.is_empty() || main.range.is_empty() {
            return Err(ScratchpadCloneError::InvalidMergeRange);
        }
        if crossfade_ticks > slot.range.len() / 2 {
            return Err(ScratchpadCloneError::InvalidCrossfadeTicks);
        }

        let mut added_clips = BTreeSet::new();
        let mut replaced_clips = BTreeSet::new();
        let mut removed_clips = BTreeSet::new();
        let mut conflicts = BTreeSet::new();

        for (id, pad_clip) in &slot.clips {
            match main.clips.get(id) {
                None => {
                    added_clips.insert(id.clone());
                }
                Some(main_clip) => {
                    if main_clip != pad_clip {
                        conflicts.insert(id.clone());
                        if conflict_resolution == ConflictResolution::PreferScratchpad {
                            replaced_clips.insert(id.clone());
                        }
                    }
                }
            }
        }

        if matches!(
            strategy,
            MergeStrategy::ReplaceInPlace | MergeStrategy::OverwriteRange
        ) {
            for id in main.clips.keys() {
                if !slot.clips.contains_key(id) {
                    removed_clips.insert(id.clone());
                }
            }
        }

        let ripple_shift_ticks = if strategy == MergeStrategy::RippleInsert {
            slot.range.len()
        } else {
            0
        };

        Ok(MergePlan {
            scratchpad_id: scratchpad_id.to_string(),
            target_section_id: target_section_id.to_string(),
            strategy,
            conflict_resolution,
            target_range: main.range,
            expected_main_revision: main.revision,
            crossfade_ticks,
            added_clips,
            replaced_clips,
            removed_clips,
            conflicts,
            ripple_shift_ticks,
            requires_backup: true,
        })
    }

    pub fn commit_merge(&mut self, plan: &MergePlan) -> Result<MergeReceipt, ScratchpadCloneError> {
        if self.locked_sections.contains(&plan.target_section_id) {
            return Err(ScratchpadCloneError::LockedMainTimeline);
        }
        if plan.conflict_resolution == ConflictResolution::AbortOnConflict
            && !plan.conflicts.is_empty()
        {
            return Err(ScratchpadCloneError::ConflictDetected(plan.conflicts.len()));
        }

        let slot = self
            .scratchpads
            .get(&plan.scratchpad_id)
            .ok_or_else(|| ScratchpadCloneError::ScratchpadNotFound(plan.scratchpad_id.clone()))?;
        let current_main = self
            .main_sections
            .get(&plan.target_section_id)
            .ok_or_else(|| ScratchpadCloneError::SectionNotFound(plan.target_section_id.clone()))?;

        if current_main.revision != plan.expected_main_revision {
            return Err(ScratchpadCloneError::RevisionMismatch {
                expected: plan.expected_main_revision,
                actual: current_main.revision,
            });
        }

        let previous_section = current_main.clone();
        let mut previous_ripple_shifts = BTreeMap::new();
        let mut next_main = current_main.clone();

        match plan.strategy {
            MergeStrategy::ReplaceInPlace | MergeStrategy::OverwriteRange => {
                for id in &plan.removed_clips {
                    next_main.clips.remove(id);
                }
                for (id, pad_clip) in &slot.clips {
                    if plan.conflict_resolution == ConflictResolution::PreferMain
                        && next_main.clips.contains_key(id)
                    {
                        continue;
                    }
                    next_main.clips.insert(id.clone(), pad_clip.clone());
                }
                next_main.automation_lanes = slot.automation_lanes.clone();
                next_main.markers = slot.markers.clone();
            }
            MergeStrategy::LayerMerge => {
                for (id, pad_clip) in &slot.clips {
                    if plan.conflict_resolution == ConflictResolution::PreferMain
                        && next_main.clips.contains_key(id)
                    {
                        continue;
                    }
                    next_main.clips.insert(id.clone(), pad_clip.clone());
                }
                for (lane_id, lane) in &slot.automation_lanes {
                    if plan.conflict_resolution == ConflictResolution::PreferMain
                        && next_main.automation_lanes.contains_key(lane_id)
                    {
                        continue;
                    }
                    next_main
                        .automation_lanes
                        .insert(lane_id.clone(), lane.clone());
                }
                next_main.markers.extend(slot.markers.iter().copied());
            }
            MergeStrategy::RippleInsert => {
                let shift = plan.ripple_shift_ticks;
                for (other_id, other_section) in self.main_sections.iter_mut() {
                    if other_id == &plan.target_section_id {
                        continue;
                    }
                    if other_section.range.start_tick >= plan.target_range.end_tick {
                        previous_ripple_shifts.insert(other_id.clone(), other_section.range);
                        other_section.range = other_section.range.shifted_by(shift);
                        for clip in other_section.clips.values_mut() {
                            clip.range = clip.range.shifted_by(shift);
                        }
                        other_section.revision = other_section.revision.saturating_add(1);
                    }
                }
                for (id, pad_clip) in &slot.clips {
                    next_main.clips.insert(id.clone(), pad_clip.clone());
                }
                next_main.range = TickRange::new(
                    next_main.range.start_tick,
                    next_main.range.end_tick.saturating_add(shift),
                )?;
                for (lane_id, lane) in &slot.automation_lanes {
                    next_main
                        .automation_lanes
                        .insert(lane_id.clone(), lane.clone());
                }
            }
        }

        next_main.revision = next_main.revision.saturating_add(1);
        let merged_clip_count = next_main.clips.len();
        let merged_lane_count = next_main.automation_lanes.len();
        let new_main_revision = next_main.revision;

        self.undo_stack.push(UndoRecord {
            previous_section,
            previous_ripple_shifts,
        });
        self.main_sections
            .insert(plan.target_section_id.clone(), next_main);

        if let Some(pad) = self.scratchpads.get_mut(&plan.scratchpad_id) {
            pad.status = ScratchpadStatus::Merged;
            pad.source_revision = new_main_revision;
        }

        let merge_id = self.next_merge_id;
        self.next_merge_id = self.next_merge_id.saturating_add(1);
        let receipt = MergeReceipt {
            merge_id,
            scratchpad_id: plan.scratchpad_id.clone(),
            target_section_id: plan.target_section_id.clone(),
            strategy: plan.strategy,
            new_main_revision,
            merged_clip_count,
            merged_lane_count,
            ripple_shift_ticks: plan.ripple_shift_ticks,
        };
        self.merge_history.push(receipt.clone());
        Ok(receipt)
    }

    pub fn undo_last_merge(&mut self) -> Result<String, ScratchpadCloneError> {
        let record = self
            .undo_stack
            .pop()
            .ok_or(ScratchpadCloneError::UndoStackEmpty)?;
        let section_id = record.previous_section.section_id.clone();
        for (other_id, old_range) in record.previous_ripple_shifts {
            if let Some(other_section) = self.main_sections.get_mut(&other_id) {
                let delta = other_section
                    .range
                    .start_tick
                    .saturating_sub(old_range.start_tick);
                other_section.range = old_range;
                for clip in other_section.clips.values_mut() {
                    clip.range = TickRange::new(
                        clip.range.start_tick.saturating_sub(delta),
                        clip.range.end_tick.saturating_sub(delta),
                    )?;
                }
            }
        }
        self.main_sections
            .insert(section_id.clone(), record.previous_section);
        Ok(section_id)
    }

    pub fn archive_scratchpad(&mut self, scratchpad_id: &str) -> Result<(), ScratchpadCloneError> {
        let slot = self
            .scratchpads
            .get_mut(scratchpad_id)
            .ok_or_else(|| ScratchpadCloneError::ScratchpadNotFound(scratchpad_id.to_string()))?;
        slot.status = ScratchpadStatus::Archived;
        if let Some(session) = &self.audition
            && session.scratchpad_id == scratchpad_id
        {
            self.audition = None;
        }
        Ok(())
    }
}

pub fn recommend_loudness_match_db(main: &SectionTemplate, pad: &ScratchpadSlot) -> f64 {
    let main_avg = average_clip_gain_db(&main.clips);
    let pad_avg = average_clip_gain_db(&pad.clips);
    (main_avg - pad_avg).clamp(-24.0, 24.0)
}

fn average_clip_gain_db(clips: &BTreeMap<String, ClipSnapshot>) -> f64 {
    let active: Vec<f64> = clips
        .values()
        .filter(|c| !c.muted)
        .map(|c| c.gain_db)
        .collect();
    if active.is_empty() {
        return 0.0;
    }
    let sum: f64 = active.iter().sum();
    sum / (active.len() as f64)
}

fn is_valid_gain_db(gain_db: f64) -> bool {
    gain_db.is_finite() && (-96.0..=24.0).contains(&gain_db)
}
