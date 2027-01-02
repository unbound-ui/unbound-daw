use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SectionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChainId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChainEntryId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Dominant7,
    Major7,
    Minor7,
    Suspended2,
    Suspended4,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordAnchor {
    pub offset_ticks: u64,
    pub root_pitch_class: u8,
    pub quality: ChordQuality,
    pub bass_pitch_class: Option<u8>,
    pub symbol: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangerSection {
    pub id: SectionId,
    pub name_zh: String,
    pub start_tick: u64,
    pub end_tick: u64,
    pub chords: BTreeMap<u64, ChordAnchor>,
}

impl ArrangerSection {
    pub fn duration_ticks(&self) -> Result<u64, ArrangerSpecError> {
        if self.end_tick <= self.start_tick {
            return Err(ArrangerSpecError::InvalidSectionRange {
                section_id: self.id,
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        Ok(self.end_tick - self.start_tick)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainRepeatMode {
    Fixed(u32),
    InfiniteTail,
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpRule {
    Sequential,
    JumpToEntry(ChainEntryId),
    JumpToSection(SectionId),
    StopChain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrossfadeCurveKind {
    #[default]
    EqualPower,
    Linear,
    SCurve,
    Logarithmic,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundaryCrossfadeSpec {
    pub duration_ms: f64,
    pub center_bias: f64,
    pub curve: CrossfadeCurveKind,
    pub zero_cross_snap: bool,
}

impl Default for BoundaryCrossfadeSpec {
    fn default() -> Self {
        Self {
            duration_ms: 10.0,
            center_bias: 0.0,
            curve: CrossfadeCurveKind::EqualPower,
            zero_cross_snap: true,
        }
    }
}

impl BoundaryCrossfadeSpec {
    pub fn validate(&self) -> Result<(), ArrangerSpecError> {
        if !self.duration_ms.is_finite() || !self.center_bias.is_finite() {
            return Err(ArrangerSpecError::NonFiniteCrossfadeParameter);
        }
        if self.duration_ms < 2.0 || self.duration_ms > 50.0 {
            return Err(ArrangerSpecError::CrossfadeOutOfRange {
                duration_ms: self.duration_ms,
            });
        }
        if self.center_bias < -1.0 || self.center_bias > 1.0 {
            return Err(ArrangerSpecError::InvalidCenterBias {
                center_bias: self.center_bias,
            });
        }
        Ok(())
    }

    pub fn clamped_to_neighbors(
        &self,
        prev_duration_ms: f64,
        next_duration_ms: f64,
    ) -> Result<Self, ArrangerSpecError> {
        self.validate()?;
        if !prev_duration_ms.is_finite()
            || !next_duration_ms.is_finite()
            || prev_duration_ms <= 0.0
            || next_duration_ms <= 0.0
        {
            return Err(ArrangerSpecError::NonFiniteCrossfadeParameter);
        }
        let max_by_neighbors = prev_duration_ms.min(next_duration_ms) * 0.5;
        let clamped_ms = self.duration_ms.min(max_by_neighbors).max(0.0);
        Ok(Self {
            duration_ms: clamped_ms,
            center_bias: self.center_bias,
            curve: self.curve,
            zero_cross_snap: self.zero_cross_snap,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChainEntry {
    pub entry_id: ChainEntryId,
    pub section_id: SectionId,
    pub repeat_mode: ChainRepeatMode,
    pub jump_rule: JumpRule,
    pub entry_crossfade: BoundaryCrossfadeSpec,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArrangerChain {
    pub id: ChainId,
    pub label_zh: String,
    pub revision: u64,
    pub entries: Vec<ChainEntry>,
    pub max_expanded_segments: usize,
    pub max_tail_repeats: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedCrossfadeWindow {
    pub duration_ticks: u64,
    pub curve: CrossfadeCurveKind,
    pub zero_cross_snap: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlattenedChordEvent {
    pub linear_tick: u64,
    pub source_offset_ticks: u64,
    pub root_pitch_class: u8,
    pub quality: ChordQuality,
    pub bass_pitch_class: Option<u8>,
    pub symbol: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlattenedSegment {
    pub segment_index: usize,
    pub source_entry_id: ChainEntryId,
    pub source_section_id: SectionId,
    pub section_name_zh: String,
    pub repeat_iteration: u32,
    pub source_start_tick: u64,
    pub source_end_tick: u64,
    pub linear_start_tick: u64,
    pub linear_end_tick: u64,
    pub chord_events: Vec<FlattenedChordEvent>,
    pub crossfade_in: Option<ResolvedCrossfadeWindow>,
    pub effective_crossfade_ms: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlattenedTimelinePlan {
    pub chain_id: ChainId,
    pub chain_revision: u64,
    pub total_duration_ticks: u64,
    pub skipped_entry_count: usize,
    pub jump_transition_count: usize,
    pub stopped_early: bool,
    pub segments: Vec<FlattenedSegment>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryFieldChange {
    pub entry_id: ChainEntryId,
    pub section_changed: bool,
    pub repeat_changed: bool,
    pub jump_changed: bool,
    pub mute_changed: bool,
    pub crossfade_changed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryMoveDelta {
    pub entry_id: ChainEntryId,
    pub from_index: usize,
    pub to_index: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainVersionDiff {
    pub base_chain_id: ChainId,
    pub candidate_chain_id: ChainId,
    pub added_entries: BTreeSet<ChainEntryId>,
    pub removed_entries: BTreeSet<ChainEntryId>,
    pub modified_entries: Vec<EntryFieldChange>,
    pub moved_entries: Vec<EntryMoveDelta>,
    pub base_segment_count: usize,
    pub candidate_segment_count: usize,
    pub linear_duration_delta_ticks: i128,
    pub is_identical: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimingContext {
    pub ticks_per_quarter: u64,
    pub bpm_millesimal: u64,
}

impl TimingContext {
    pub fn validate(&self) -> Result<(), ArrangerSpecError> {
        if self.ticks_per_quarter == 0 || self.bpm_millesimal == 0 {
            return Err(ArrangerSpecError::InvalidTimingContext);
        }
        Ok(())
    }

    pub fn ticks_to_ms(&self, ticks: u64) -> Result<f64, ArrangerSpecError> {
        self.validate()?;
        let beats = ticks as f64 / self.ticks_per_quarter as f64;
        let bpm = self.bpm_millesimal as f64 / 1000.0;
        Ok(beats * (60_000.0 / bpm))
    }

    pub fn ms_to_ticks(&self, ms: f64) -> Result<u64, ArrangerSpecError> {
        self.validate()?;
        if !ms.is_finite() || ms < 0.0 {
            return Err(ArrangerSpecError::NonFiniteCrossfadeParameter);
        }
        let bpm = self.bpm_millesimal as f64 / 1000.0;
        let ticks_per_ms = (self.ticks_per_quarter as f64 * bpm) / 60_000.0;
        let raw = (ms * ticks_per_ms).round();
        if !raw.is_finite() || raw < 0.0 || raw > u64::MAX as f64 {
            return Err(ArrangerSpecError::TickOverflow);
        }
        Ok(raw as u64)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ArrangerSpecError {
    DuplicateEntryId(ChainEntryId),
    EntryNotFound(ChainEntryId),
    SectionNotFound(SectionId),
    InvalidSectionRange {
        section_id: SectionId,
        start_tick: u64,
        end_tick: u64,
    },
    InvalidChordOffset {
        section_id: SectionId,
        offset_ticks: u64,
    },
    InvalidRepeatCount(ChainEntryId),
    NonFiniteCrossfadeParameter,
    CrossfadeOutOfRange {
        duration_ms: f64,
    },
    InvalidCenterBias {
        center_bias: f64,
    },
    InvalidTimingContext,
    InvalidReorderPermutation,
    IndexOutOfBounds {
        index: usize,
        len: usize,
    },
    JumpTargetNotFound(ChainEntryId),
    JumpSectionNotFound(SectionId),
    JumpCycleDetected {
        entry_id: ChainEntryId,
    },
    ExpansionLimitExceeded {
        limit: usize,
    },
    TickOverflow,
    InvalidFadeProgress,
}

impl fmt::Display for ArrangerSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateEntryId(id) => write!(f, "编曲链中存在重复条目编号：{}", id.0),
            Self::EntryNotFound(id) => write!(f, "未找到指定编曲链条目：{}", id.0),
            Self::SectionNotFound(id) => write!(f, "未找到指定编曲段落：{}", id.0),
            Self::InvalidSectionRange {
                section_id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "段落 {} 的起止位置无效：{}..{}",
                section_id.0, start_tick, end_tick
            ),
            Self::InvalidChordOffset {
                section_id,
                offset_ticks,
            } => write!(
                f,
                "段落 {} 的和弦偏移 {} 超出有效范围",
                section_id.0, offset_ticks
            ),
            Self::InvalidRepeatCount(id) => write!(f, "条目 {} 的重复次数必须大于零", id.0),
            Self::NonFiniteCrossfadeParameter => {
                write!(f, "边界交叉淡化参数包含非有限数值或无效时长")
            }
            Self::CrossfadeOutOfRange { duration_ms } => write!(
                f,
                "交叉淡化时长 {} 毫秒超出允许范围（2 至 50 毫秒）",
                duration_ms
            ),
            Self::InvalidCenterBias { center_bias } => write!(
                f,
                "交叉淡化居中偏置 {} 超出允许范围（-1.0 至 1.0）",
                center_bias
            ),
            Self::InvalidTimingContext => write!(f, "速度或拍号时间基准必须大于零"),
            Self::InvalidReorderPermutation => {
                write!(f, "播放顺序重排列表必须完整且无重复地包含全部条目")
            }
            Self::IndexOutOfBounds { index, len } => {
                write!(f, "重排索引 {} 超出编曲链长度 {}", index, len)
            }
            Self::JumpTargetNotFound(id) => write!(f, "跳转目标条目不存在：{}", id.0),
            Self::JumpSectionNotFound(id) => write!(f, "跳转目标段落不存在：{}", id.0),
            Self::JumpCycleDetected { entry_id } => {
                write!(f, "检测到非线性跳转死循环，涉及条目：{}", entry_id.0)
            }
            Self::ExpansionLimitExceeded { limit } => {
                write!(f, "编曲链展平段数超出上限：{}", limit)
            }
            Self::TickOverflow => write!(f, "线性时间线时刻发生正向溢出"),
            Self::InvalidFadeProgress => write!(f, "淡化进度参数必须在 0.0 至 1.0 之间"),
        }
    }
}

impl Error for ArrangerSpecError {}

pub fn validate_chain_structure(
    chain: &ArrangerChain,
    sections: &BTreeMap<SectionId, ArrangerSection>,
) -> Result<BTreeMap<ChainEntryId, usize>, ArrangerSpecError> {
    let mut entry_indices = BTreeMap::new();
    for (idx, entry) in chain.entries.iter().enumerate() {
        if entry_indices.insert(entry.entry_id, idx).is_some() {
            return Err(ArrangerSpecError::DuplicateEntryId(entry.entry_id));
        }
        let section = sections
            .get(&entry.section_id)
            .ok_or(ArrangerSpecError::SectionNotFound(entry.section_id))?;
        let duration = section.duration_ticks()?;
        for (&offset_key, chord) in &section.chords {
            if offset_key >= duration || chord.offset_ticks >= duration {
                return Err(ArrangerSpecError::InvalidChordOffset {
                    section_id: section.id,
                    offset_ticks: chord.offset_ticks.max(offset_key),
                });
            }
        }
        entry.entry_crossfade.validate()?;
        if let ChainRepeatMode::Fixed(count) = entry.repeat_mode
            && count == 0
        {
            return Err(ArrangerSpecError::InvalidRepeatCount(entry.entry_id));
        }
    }

    for entry in &chain.entries {
        match entry.jump_rule {
            JumpRule::Sequential | JumpRule::StopChain => {}
            JumpRule::JumpToEntry(target_id) => {
                if !entry_indices.contains_key(&target_id) {
                    return Err(ArrangerSpecError::JumpTargetNotFound(target_id));
                }
            }
            JumpRule::JumpToSection(target_section) => {
                if !chain
                    .entries
                    .iter()
                    .any(|item| item.section_id == target_section)
                {
                    return Err(ArrangerSpecError::JumpSectionNotFound(target_section));
                }
            }
        }
    }

    Ok(entry_indices)
}

pub fn reorder_chain_entries(
    chain: &ArrangerChain,
    new_order: &[ChainEntryId],
) -> Result<ArrangerChain, ArrangerSpecError> {
    if new_order.len() != chain.entries.len() {
        return Err(ArrangerSpecError::InvalidReorderPermutation);
    }
    let mut lookup = BTreeMap::new();
    for entry in &chain.entries {
        if lookup.insert(entry.entry_id, entry.clone()).is_some() {
            return Err(ArrangerSpecError::DuplicateEntryId(entry.entry_id));
        }
    }
    let mut seen = BTreeSet::new();
    let mut reordered = Vec::with_capacity(new_order.len());
    for &entry_id in new_order {
        if !seen.insert(entry_id) {
            return Err(ArrangerSpecError::InvalidReorderPermutation);
        }
        let item = lookup
            .get(&entry_id)
            .cloned()
            .ok_or(ArrangerSpecError::InvalidReorderPermutation)?;
        reordered.push(item);
    }
    Ok(ArrangerChain {
        id: chain.id,
        label_zh: chain.label_zh.clone(),
        revision: chain
            .revision
            .checked_add(1)
            .ok_or(ArrangerSpecError::TickOverflow)?,
        entries: reordered,
        max_expanded_segments: chain.max_expanded_segments,
        max_tail_repeats: chain.max_tail_repeats,
    })
}

pub fn move_chain_entry(
    chain: &ArrangerChain,
    from_index: usize,
    to_index: usize,
) -> Result<ArrangerChain, ArrangerSpecError> {
    let len = chain.entries.len();
    if from_index >= len {
        return Err(ArrangerSpecError::IndexOutOfBounds {
            index: from_index,
            len,
        });
    }
    if to_index >= len {
        return Err(ArrangerSpecError::IndexOutOfBounds {
            index: to_index,
            len,
        });
    }
    let mut next_entries = chain.entries.clone();
    let moved = next_entries.remove(from_index);
    next_entries.insert(to_index, moved);
    Ok(ArrangerChain {
        id: chain.id,
        label_zh: chain.label_zh.clone(),
        revision: chain
            .revision
            .checked_add(1)
            .ok_or(ArrangerSpecError::TickOverflow)?,
        entries: next_entries,
        max_expanded_segments: chain.max_expanded_segments,
        max_tail_repeats: chain.max_tail_repeats,
    })
}

pub fn evaluate_crossfade_gains(
    curve: CrossfadeCurveKind,
    progress: f64,
) -> Result<(f64, f64), ArrangerSpecError> {
    if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
        return Err(ArrangerSpecError::InvalidFadeProgress);
    }
    let gains = match curve {
        CrossfadeCurveKind::EqualPower => {
            let angle = progress * core::f64::consts::FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
        CrossfadeCurveKind::Linear => (1.0 - progress, progress),
        CrossfadeCurveKind::SCurve => {
            let s = progress * progress * (3.0 - 2.0 * progress);
            (1.0 - s, s)
        }
        CrossfadeCurveKind::Logarithmic => {
            let base = 9.0_f64;
            let fade_in = (1.0 + base * progress).ln() / (1.0 + base).ln();
            let fade_out = (1.0 + base * (1.0 - progress)).ln() / (1.0 + base).ln();
            (fade_out, fade_in)
        }
    };
    Ok(gains)
}

pub fn flatten_chain_to_linear(
    chain: &ArrangerChain,
    sections: &BTreeMap<SectionId, ArrangerSection>,
    timing: TimingContext,
) -> Result<FlattenedTimelinePlan, ArrangerSpecError> {
    timing.validate()?;
    let entry_indices = validate_chain_structure(chain, sections)?;

    if chain.entries.is_empty() {
        return Ok(FlattenedTimelinePlan {
            chain_id: chain.id,
            chain_revision: chain.revision,
            total_duration_ticks: 0,
            skipped_entry_count: 0,
            jump_transition_count: 0,
            stopped_early: false,
            segments: Vec::new(),
        });
    }

    let mut segments: Vec<FlattenedSegment> = Vec::new();
    let mut visited_entries: BTreeSet<ChainEntryId> = BTreeSet::new();
    let mut current_index: usize = 0;
    let mut cursor_tick: u64 = 0;
    let mut skipped_entry_count: usize = 0;
    let mut jump_transition_count: usize = 0;
    let mut stopped_early = false;
    let mut prev_duration_ticks: Option<u64> = None;

    while current_index < chain.entries.len() {
        let entry = &chain.entries[current_index];
        if !visited_entries.insert(entry.entry_id) {
            return Err(ArrangerSpecError::JumpCycleDetected {
                entry_id: entry.entry_id,
            });
        }

        if entry.muted || matches!(entry.repeat_mode, ChainRepeatMode::Skip) {
            skipped_entry_count += 1;
            match entry.jump_rule {
                JumpRule::Sequential => {
                    current_index += 1;
                }
                JumpRule::StopChain => {
                    stopped_early = true;
                    break;
                }
                JumpRule::JumpToEntry(target_id) => {
                    let target_idx = *entry_indices
                        .get(&target_id)
                        .ok_or(ArrangerSpecError::JumpTargetNotFound(target_id))?;
                    jump_transition_count += 1;
                    current_index = target_idx;
                }
                JumpRule::JumpToSection(target_sec) => {
                    let target_idx = chain
                        .entries
                        .iter()
                        .position(|item| item.section_id == target_sec)
                        .ok_or(ArrangerSpecError::JumpSectionNotFound(target_sec))?;
                    jump_transition_count += 1;
                    current_index = target_idx;
                }
            }
            continue;
        }

        let section = sections
            .get(&entry.section_id)
            .ok_or(ArrangerSpecError::SectionNotFound(entry.section_id))?;
        let duration_ticks = section.duration_ticks()?;
        let repeats = match entry.repeat_mode {
            ChainRepeatMode::Fixed(count) => count,
            ChainRepeatMode::InfiniteTail => chain.max_tail_repeats.max(1),
            ChainRepeatMode::Skip => 0,
        };

        for iter_idx in 0..repeats {
            if segments.len() >= chain.max_expanded_segments {
                return Err(ArrangerSpecError::ExpansionLimitExceeded {
                    limit: chain.max_expanded_segments,
                });
            }
            let linear_end = cursor_tick
                .checked_add(duration_ticks)
                .ok_or(ArrangerSpecError::TickOverflow)?;

            let mut chord_events = Vec::with_capacity(section.chords.len());
            for chord in section.chords.values() {
                let chord_linear_tick = cursor_tick
                    .checked_add(chord.offset_ticks)
                    .ok_or(ArrangerSpecError::TickOverflow)?;
                chord_events.push(FlattenedChordEvent {
                    linear_tick: chord_linear_tick,
                    source_offset_ticks: chord.offset_ticks,
                    root_pitch_class: chord.root_pitch_class,
                    quality: chord.quality,
                    bass_pitch_class: chord.bass_pitch_class,
                    symbol: chord.symbol.clone(),
                });
            }

            let (crossfade_in, effective_crossfade_ms) =
                if let Some(prev_ticks) = prev_duration_ticks {
                    let prev_ms = timing.ticks_to_ms(prev_ticks)?;
                    let curr_ms = timing.ticks_to_ms(duration_ticks)?;
                    let clamped = entry
                        .entry_crossfade
                        .clamped_to_neighbors(prev_ms, curr_ms)?;
                    let fade_ticks = timing
                        .ms_to_ticks(clamped.duration_ms)?
                        .min(prev_ticks / 2)
                        .min(duration_ticks / 2);
                    (
                        Some(ResolvedCrossfadeWindow {
                            duration_ticks: fade_ticks,
                            curve: clamped.curve,
                            zero_cross_snap: clamped.zero_cross_snap,
                        }),
                        Some(clamped.duration_ms),
                    )
                } else {
                    (None, None)
                };

            segments.push(FlattenedSegment {
                segment_index: segments.len(),
                source_entry_id: entry.entry_id,
                source_section_id: section.id,
                section_name_zh: section.name_zh.clone(),
                repeat_iteration: iter_idx,
                source_start_tick: section.start_tick,
                source_end_tick: section.end_tick,
                linear_start_tick: cursor_tick,
                linear_end_tick: linear_end,
                chord_events,
                crossfade_in,
                effective_crossfade_ms,
            });

            cursor_tick = linear_end;
            prev_duration_ticks = Some(duration_ticks);
        }

        match entry.jump_rule {
            JumpRule::Sequential => {
                current_index += 1;
            }
            JumpRule::StopChain => {
                stopped_early = true;
                break;
            }
            JumpRule::JumpToEntry(target_id) => {
                let target_idx = *entry_indices
                    .get(&target_id)
                    .ok_or(ArrangerSpecError::JumpTargetNotFound(target_id))?;
                jump_transition_count += 1;
                current_index = target_idx;
            }
            JumpRule::JumpToSection(target_sec) => {
                let target_idx = chain
                    .entries
                    .iter()
                    .position(|item| item.section_id == target_sec)
                    .ok_or(ArrangerSpecError::JumpSectionNotFound(target_sec))?;
                jump_transition_count += 1;
                current_index = target_idx;
            }
        }
    }

    Ok(FlattenedTimelinePlan {
        chain_id: chain.id,
        chain_revision: chain.revision,
        total_duration_ticks: cursor_tick,
        skipped_entry_count,
        jump_transition_count,
        stopped_early,
        segments,
    })
}

pub fn compare_chain_versions(
    base: &ArrangerChain,
    candidate: &ArrangerChain,
    sections: &BTreeMap<SectionId, ArrangerSection>,
    timing: TimingContext,
) -> Result<ChainVersionDiff, ArrangerSpecError> {
    let base_plan = flatten_chain_to_linear(base, sections, timing)?;
    let candidate_plan = flatten_chain_to_linear(candidate, sections, timing)?;

    let mut base_map = BTreeMap::new();
    for (idx, entry) in base.entries.iter().enumerate() {
        base_map.insert(entry.entry_id, (idx, entry));
    }

    let mut candidate_map = BTreeMap::new();
    for (idx, entry) in candidate.entries.iter().enumerate() {
        candidate_map.insert(entry.entry_id, (idx, entry));
    }

    let mut added_entries = BTreeSet::new();
    let mut removed_entries = BTreeSet::new();
    let mut modified_entries = Vec::new();
    let mut moved_entries = Vec::new();

    for &entry_id in candidate_map.keys() {
        if !base_map.contains_key(&entry_id) {
            added_entries.insert(entry_id);
        }
    }

    for (&entry_id, &(base_idx, base_entry)) in &base_map {
        if let Some(&(cand_idx, cand_entry)) = candidate_map.get(&entry_id) {
            if base_idx != cand_idx {
                moved_entries.push(EntryMoveDelta {
                    entry_id,
                    from_index: base_idx,
                    to_index: cand_idx,
                });
            }
            let section_changed = base_entry.section_id != cand_entry.section_id;
            let repeat_changed = base_entry.repeat_mode != cand_entry.repeat_mode;
            let jump_changed = base_entry.jump_rule != cand_entry.jump_rule;
            let mute_changed = base_entry.muted != cand_entry.muted;
            let crossfade_changed = base_entry.entry_crossfade != cand_entry.entry_crossfade;
            if section_changed
                || repeat_changed
                || jump_changed
                || mute_changed
                || crossfade_changed
            {
                modified_entries.push(EntryFieldChange {
                    entry_id,
                    section_changed,
                    repeat_changed,
                    jump_changed,
                    mute_changed,
                    crossfade_changed,
                });
            }
        } else {
            removed_entries.insert(entry_id);
        }
    }

    let linear_duration_delta_ticks =
        candidate_plan.total_duration_ticks as i128 - base_plan.total_duration_ticks as i128;

    let is_identical = added_entries.is_empty()
        && removed_entries.is_empty()
        && modified_entries.is_empty()
        && moved_entries.is_empty()
        && linear_duration_delta_ticks == 0
        && base_plan.segments.len() == candidate_plan.segments.len();

    Ok(ChainVersionDiff {
        base_chain_id: base.id,
        candidate_chain_id: candidate.id,
        added_entries,
        removed_entries,
        modified_entries,
        moved_entries,
        base_segment_count: base_plan.segments.len(),
        candidate_segment_count: candidate_plan.segments.len(),
        linear_duration_delta_ticks,
        is_identical,
    })
}

#[cfg(test)]
mod tests;
