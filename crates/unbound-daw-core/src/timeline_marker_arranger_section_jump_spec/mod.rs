use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_MAX_EXPANDED_STEPS: usize = 512;
const DEFAULT_MAX_LOOP_COUNT: u32 = 64;
const DEFAULT_MAX_CROSSFADE_SAMPLES: u64 = 192_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SectionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OrderEntryId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SectionRole {
    Intro,
    Verse,
    PreChorus,
    Chorus,
    Bridge,
    Breakdown,
    Solo,
    Outro,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatMode {
    Fixed(u32),
    InfiniteUntilExit,
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpQuantizeMode {
    Immediate,
    Beat(u32),
    Bar(u32),
    SectionEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpTransitionStyle {
    HardCut,
    Crossfade,
    TailDecay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionJumpRule {
    pub quantize: JumpQuantizeMode,
    pub transition: JumpTransitionStyle,
    pub crossfade_samples: u64,
    pub lookahead_samples: u64,
    pub require_zero_crossing: bool,
    pub phase_lock_to_grid: bool,
    pub preserve_reverb_tail: bool,
}

impl Default for SectionJumpRule {
    fn default() -> Self {
        Self {
            quantize: JumpQuantizeMode::Bar(1),
            transition: JumpTransitionStyle::Crossfade,
            crossfade_samples: 512,
            lookahead_samples: 256,
            require_zero_crossing: true,
            phase_lock_to_grid: true,
            preserve_reverb_tail: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangerSection {
    pub id: SectionId,
    pub name: String,
    pub role: SectionRole,
    pub start_sample: u64,
    pub end_sample: u64,
    pub beats_per_bar: u8,
    pub beat_unit: u8,
    pub samples_per_beat: u64,
    pub entry_marker_label: Option<String>,
    pub exit_marker_label: Option<String>,
    pub allow_incoming_jump: bool,
    pub allow_outgoing_jump: bool,
}

impl ArrangerSection {
    pub fn duration_samples(&self) -> u64 {
        self.end_sample.saturating_sub(self.start_sample)
    }

    pub fn samples_per_bar(&self) -> Option<u64> {
        if self.beats_per_bar == 0 || self.samples_per_beat == 0 {
            return None;
        }
        self.samples_per_beat
            .checked_mul(u64::from(self.beats_per_bar))
    }

    pub fn contains_sample(&self, sample: u64) -> bool {
        sample >= self.start_sample && sample < self.end_sample
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackOrderEntry {
    pub id: OrderEntryId,
    pub section_id: SectionId,
    pub repeat: RepeatMode,
    pub jump_rule: SectionJumpRule,
    pub enabled: bool,
    pub label_override: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonDestructiveSnapshot {
    pub section_ranges: BTreeMap<SectionId, (u64, u64)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedPlaybackStep {
    pub step_index: usize,
    pub entry_id: OrderEntryId,
    pub section_id: SectionId,
    pub iteration: u32,
    pub total_iterations: u32,
    pub virtual_start_sample: u64,
    pub virtual_end_sample: u64,
    pub source_start_sample: u64,
    pub source_end_sample: u64,
    pub incoming_crossfade_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeamlessJumpRequest {
    pub current_entry_id: OrderEntryId,
    pub current_sample: u64,
    pub target_entry_id: OrderEntryId,
    pub requested_rule: SectionJumpRule,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedJumpPlan {
    pub trigger_sample: u64,
    pub target_entry_id: OrderEntryId,
    pub target_section_id: SectionId,
    pub target_start_sample: u64,
    pub crossfade_samples: u64,
    pub wait_samples: u64,
    pub transition: JumpTransitionStyle,
    pub preserves_tail: bool,
    pub grid_aligned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArrangerValidationError {
    InvalidSampleRate {
        sample_rate: u32,
    },
    InvalidTimelineLength {
        timeline_length_samples: u64,
    },
    EmptySectionName {
        section_id: SectionId,
    },
    DuplicateSectionId {
        section_id: SectionId,
    },
    InvalidSectionRange {
        section_id: SectionId,
        start_sample: u64,
        end_sample: u64,
    },
    SectionExceedsTimeline {
        section_id: SectionId,
        end_sample: u64,
        timeline_length_samples: u64,
    },
    InvalidTimeSignature {
        section_id: SectionId,
        beats_per_bar: u8,
        beat_unit: u8,
    },
    InvalidSamplesPerBeat {
        section_id: SectionId,
        samples_per_beat: u64,
    },
    OverlappingSections {
        first_id: SectionId,
        second_id: SectionId,
    },
    DuplicateOrderEntryId {
        entry_id: OrderEntryId,
    },
    UnknownSectionReference {
        entry_id: OrderEntryId,
        section_id: SectionId,
    },
    ZeroRepeatCount {
        entry_id: OrderEntryId,
    },
    LoopCountExceeded {
        entry_id: OrderEntryId,
        requested: u32,
        limit: u32,
    },
    InvalidJumpQuantize {
        entry_id: OrderEntryId,
    },
    CrossfadeTooLong {
        entry_id: OrderEntryId,
        crossfade_samples: u64,
        limit: u64,
    },
    CrossfadeExceedsSection {
        entry_id: OrderEntryId,
        section_id: SectionId,
        crossfade_samples: u64,
        section_duration: u64,
    },
    LookaheadExceedsSection {
        entry_id: OrderEntryId,
        section_id: SectionId,
        lookahead_samples: u64,
        section_duration: u64,
    },
    ExpandedStepLimitExceeded {
        limit: usize,
    },
    IncomingJumpDisallowed {
        entry_id: OrderEntryId,
        section_id: SectionId,
    },
    OutgoingJumpDisallowed {
        entry_id: OrderEntryId,
        section_id: SectionId,
    },
    JumpSourceNotFound {
        entry_id: OrderEntryId,
    },
    JumpTargetNotFound {
        entry_id: OrderEntryId,
    },
    PlayheadOutOfSection {
        entry_id: OrderEntryId,
        section_id: SectionId,
        sample: u64,
    },
    InfiniteEntryNotTerminal {
        entry_id: OrderEntryId,
    },
    EmptyPlaybackOrder,
    NoActivePlaybackStep,
    ReorderSetMismatch,
}

impl fmt::Display for ArrangerValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate } => {
                write!(f, "采样率无效：{sample_rate}，必须大于 0")
            }
            Self::InvalidTimelineLength {
                timeline_length_samples,
            } => write!(f, "时间线长度无效：{timeline_length_samples}，必须大于 0"),
            Self::EmptySectionName { section_id } => {
                write!(f, "段落 {} 的名称不能为空", section_id.0)
            }
            Self::DuplicateSectionId { section_id } => {
                write!(f, "存在重复的段落标识：{}", section_id.0)
            }
            Self::InvalidSectionRange {
                section_id,
                start_sample,
                end_sample,
            } => write!(
                f,
                "段落 {} 的采样范围无效：起始 {start_sample}，结束 {end_sample}",
                section_id.0
            ),
            Self::SectionExceedsTimeline {
                section_id,
                end_sample,
                timeline_length_samples,
            } => write!(
                f,
                "段落 {} 结束采样 {end_sample} 超出时间线总长度 {timeline_length_samples}",
                section_id.0
            ),
            Self::InvalidTimeSignature {
                section_id,
                beats_per_bar,
                beat_unit,
            } => write!(
                f,
                "段落 {} 的拍号无效：{beats_per_bar}/{beat_unit}",
                section_id.0
            ),
            Self::InvalidSamplesPerBeat {
                section_id,
                samples_per_beat,
            } => write!(
                f,
                "段落 {} 的每拍采样数无效：{samples_per_beat}",
                section_id.0
            ),
            Self::OverlappingSections {
                first_id,
                second_id,
            } => write!(
                f,
                "段落 {} 与段落 {} 存在采样区间重叠",
                first_id.0, second_id.0
            ),
            Self::DuplicateOrderEntryId { entry_id } => {
                write!(f, "播放序列表存在重复条目标识：{}", entry_id.0)
            }
            Self::UnknownSectionReference {
                entry_id,
                section_id,
            } => write!(
                f,
                "播放序列表条目 {} 引用了不存在的段落 {}",
                entry_id.0, section_id.0
            ),
            Self::ZeroRepeatCount { entry_id } => {
                write!(
                    f,
                    "播放序列表条目 {} 的固定循环次数不能为 0，请改用跳过模式",
                    entry_id.0
                )
            }
            Self::LoopCountExceeded {
                entry_id,
                requested,
                limit,
            } => write!(
                f,
                "播放序列表条目 {} 的循环次数 {requested} 超过上限 {limit}",
                entry_id.0
            ),
            Self::InvalidJumpQuantize { entry_id } => {
                write!(f, "播放序列表条目 {} 的跳转量化单位必须大于 0", entry_id.0)
            }
            Self::CrossfadeTooLong {
                entry_id,
                crossfade_samples,
                limit,
            } => write!(
                f,
                "播放序列表条目 {} 的交叉淡化采样数 {crossfade_samples} 超过全局上限 {limit}",
                entry_id.0
            ),
            Self::CrossfadeExceedsSection {
                entry_id,
                section_id,
                crossfade_samples,
                section_duration,
            } => write!(
                f,
                "条目 {} 的交叉淡化采样数 {crossfade_samples} 超过段落 {} 的长度 {section_duration}",
                entry_id.0, section_id.0
            ),
            Self::LookaheadExceedsSection {
                entry_id,
                section_id,
                lookahead_samples,
                section_duration,
            } => write!(
                f,
                "条目 {} 的预读采样数 {lookahead_samples} 超过段落 {} 的长度 {section_duration}",
                entry_id.0, section_id.0
            ),
            Self::ExpandedStepLimitExceeded { limit } => {
                write!(f, "展开后的播放步骤总数超过上限 {limit}")
            }
            Self::IncomingJumpDisallowed {
                entry_id,
                section_id,
            } => write!(
                f,
                "目标条目 {} 对应的段落 {} 不允许作为跳转入点",
                entry_id.0, section_id.0
            ),
            Self::OutgoingJumpDisallowed {
                entry_id,
                section_id,
            } => write!(
                f,
                "当前条目 {} 对应的段落 {} 不允许发起跳转",
                entry_id.0, section_id.0
            ),
            Self::JumpSourceNotFound { entry_id } => {
                write!(f, "跳转源条目 {} 不存在或未启用", entry_id.0)
            }
            Self::JumpTargetNotFound { entry_id } => {
                write!(f, "跳转目标条目 {} 不存在或未启用", entry_id.0)
            }
            Self::PlayheadOutOfSection {
                entry_id,
                section_id,
                sample,
            } => write!(
                f,
                "当前播放头采样位置 {sample} 不在条目 {} 对应段落 {} 的有效范围内",
                entry_id.0, section_id.0
            ),
            Self::InfiniteEntryNotTerminal { entry_id } => {
                write!(
                    f,
                    "无限循环条目 {} 必须位于有效播放序列表的末尾或依赖外部退出指令",
                    entry_id.0
                )
            }
            Self::EmptyPlaybackOrder => write!(f, "播放序列表不能为空"),
            Self::NoActivePlaybackStep => write!(f, "播放序列表中不存在可执行的有效步骤"),
            Self::ReorderSetMismatch => write!(f, "重排后的条目集合与现有播放序列表不一致"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangerValidationReport {
    pub valid: bool,
    pub section_count: usize,
    pub active_entry_count: usize,
    pub total_expanded_steps: usize,
    pub total_virtual_samples: u64,
    pub non_destructive_verified: bool,
    pub issues: Vec<ArrangerValidationError>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangerTrackSpec {
    pub sample_rate: u32,
    pub timeline_length_samples: u64,
    pub sections: BTreeMap<SectionId, ArrangerSection>,
    pub order_list: Vec<PlaybackOrderEntry>,
    pub max_expanded_steps: usize,
    pub max_loop_count_per_entry: u32,
    pub max_crossfade_samples: u64,
    pub allow_overlapping_sections: bool,
    pub default_jump_rule: SectionJumpRule,
}

impl ArrangerTrackSpec {
    pub fn new(sample_rate: u32, timeline_length_samples: u64) -> Self {
        Self {
            sample_rate,
            timeline_length_samples,
            sections: BTreeMap::new(),
            order_list: Vec::new(),
            max_expanded_steps: DEFAULT_MAX_EXPANDED_STEPS,
            max_loop_count_per_entry: DEFAULT_MAX_LOOP_COUNT,
            max_crossfade_samples: DEFAULT_MAX_CROSSFADE_SAMPLES,
            allow_overlapping_sections: false,
            default_jump_rule: SectionJumpRule::default(),
        }
    }

    pub fn register_section(
        &mut self,
        section: ArrangerSection,
    ) -> Result<(), ArrangerValidationError> {
        if self.sections.contains_key(&section.id) {
            return Err(ArrangerValidationError::DuplicateSectionId {
                section_id: section.id,
            });
        }
        self.validate_section(&section)?;
        if !self.allow_overlapping_sections {
            for existing in self.sections.values() {
                if section.start_sample < existing.end_sample
                    && existing.start_sample < section.end_sample
                {
                    return Err(ArrangerValidationError::OverlappingSections {
                        first_id: existing.id,
                        second_id: section.id,
                    });
                }
            }
        }
        self.sections.insert(section.id, section);
        Ok(())
    }

    pub fn append_order_entry(
        &mut self,
        entry: PlaybackOrderEntry,
    ) -> Result<(), ArrangerValidationError> {
        if self.order_list.iter().any(|item| item.id == entry.id) {
            return Err(ArrangerValidationError::DuplicateOrderEntryId { entry_id: entry.id });
        }
        self.validate_entry(&entry)?;
        self.order_list.push(entry);
        Ok(())
    }

    pub fn reorder_entries(
        &mut self,
        new_order: &[OrderEntryId],
    ) -> Result<(), ArrangerValidationError> {
        if new_order.len() != self.order_list.len() {
            return Err(ArrangerValidationError::ReorderSetMismatch);
        }
        let mut by_id: BTreeMap<OrderEntryId, PlaybackOrderEntry> = BTreeMap::new();
        for entry in &self.order_list {
            by_id.insert(entry.id, entry.clone());
        }
        let mut seen: BTreeSet<OrderEntryId> = BTreeSet::new();
        let mut reordered: Vec<PlaybackOrderEntry> = Vec::with_capacity(new_order.len());
        for id in new_order {
            if !seen.insert(*id) {
                return Err(ArrangerValidationError::ReorderSetMismatch);
            }
            let entry = by_id
                .remove(id)
                .ok_or(ArrangerValidationError::ReorderSetMismatch)?;
            reordered.push(entry);
        }
        self.order_list = reordered;
        Ok(())
    }

    pub fn set_entry_repeat(
        &mut self,
        entry_id: OrderEntryId,
        repeat: RepeatMode,
    ) -> Result<(), ArrangerValidationError> {
        match repeat {
            RepeatMode::Fixed(0) => {
                return Err(ArrangerValidationError::ZeroRepeatCount { entry_id });
            }
            RepeatMode::Fixed(count) if count > self.max_loop_count_per_entry => {
                return Err(ArrangerValidationError::LoopCountExceeded {
                    entry_id,
                    requested: count,
                    limit: self.max_loop_count_per_entry,
                });
            }
            _ => {}
        }
        let entry = self
            .order_list
            .iter_mut()
            .find(|item| item.id == entry_id)
            .ok_or(ArrangerValidationError::JumpTargetNotFound { entry_id })?;
        entry.repeat = repeat;
        Ok(())
    }

    pub fn set_entry_enabled(
        &mut self,
        entry_id: OrderEntryId,
        enabled: bool,
    ) -> Result<(), ArrangerValidationError> {
        let entry = self
            .order_list
            .iter_mut()
            .find(|item| item.id == entry_id)
            .ok_or(ArrangerValidationError::JumpTargetNotFound { entry_id })?;
        entry.enabled = enabled;
        Ok(())
    }

    pub fn capture_snapshot(&self) -> NonDestructiveSnapshot {
        let mut section_ranges = BTreeMap::new();
        for (id, section) in &self.sections {
            section_ranges.insert(*id, (section.start_sample, section.end_sample));
        }
        NonDestructiveSnapshot { section_ranges }
    }

    pub fn verify_non_destructive(&self, snapshot: &NonDestructiveSnapshot) -> bool {
        if snapshot.section_ranges.len() != self.sections.len() {
            return false;
        }
        for (id, (start, end)) in &snapshot.section_ranges {
            match self.sections.get(id) {
                Some(section) if section.start_sample == *start && section.end_sample == *end => {}
                _ => return false,
            }
        }
        true
    }

    pub fn find_referenced_sections(&self) -> BTreeSet<SectionId> {
        let mut set = BTreeSet::new();
        for entry in &self.order_list {
            if entry.enabled && entry.repeat != RepeatMode::Skip {
                set.insert(entry.section_id);
            }
        }
        set
    }

    pub fn find_unreferenced_sections(&self) -> BTreeSet<SectionId> {
        let referenced = self.find_referenced_sections();
        let mut unreferenced = BTreeSet::new();
        for id in self.sections.keys() {
            if !referenced.contains(id) {
                unreferenced.insert(*id);
            }
        }
        unreferenced
    }

    pub fn validate(&self) -> ArrangerValidationReport {
        let snapshot = self.capture_snapshot();
        let mut issues = Vec::new();
        if self.sample_rate == 0 {
            issues.push(ArrangerValidationError::InvalidSampleRate {
                sample_rate: self.sample_rate,
            });
        }
        if self.timeline_length_samples == 0 {
            issues.push(ArrangerValidationError::InvalidTimelineLength {
                timeline_length_samples: self.timeline_length_samples,
            });
        }

        let mut ordered_sections: Vec<&ArrangerSection> = self.sections.values().collect();
        ordered_sections.sort_by_key(|sec| (sec.start_sample, sec.end_sample, sec.id));
        for section in &ordered_sections {
            if let Err(err) = self.validate_section(section) {
                issues.push(err);
            }
        }
        if !self.allow_overlapping_sections {
            for pair in ordered_sections.windows(2) {
                if pair[1].start_sample < pair[0].end_sample {
                    issues.push(ArrangerValidationError::OverlappingSections {
                        first_id: pair[0].id,
                        second_id: pair[1].id,
                    });
                }
            }
        }

        let mut seen_entries = BTreeSet::new();
        let mut active_indices = Vec::new();
        if self.order_list.is_empty() {
            issues.push(ArrangerValidationError::EmptyPlaybackOrder);
        }
        for (idx, entry) in self.order_list.iter().enumerate() {
            if !seen_entries.insert(entry.id) {
                issues.push(ArrangerValidationError::DuplicateOrderEntryId { entry_id: entry.id });
            }
            if let Err(err) = self.validate_entry(entry) {
                issues.push(err);
            }
            if entry.enabled && entry.repeat != RepeatMode::Skip {
                active_indices.push(idx);
            }
        }

        if active_indices.is_empty() && !self.order_list.is_empty() {
            issues.push(ArrangerValidationError::NoActivePlaybackStep);
        } else if let Some(&last_active_idx) = active_indices.last() {
            for &idx in &active_indices {
                if idx < last_active_idx
                    && self.order_list[idx].repeat == RepeatMode::InfiniteUntilExit
                {
                    issues.push(ArrangerValidationError::InfiniteEntryNotTerminal {
                        entry_id: self.order_list[idx].id,
                    });
                }
            }
        }

        let mut total_expanded_steps = 0usize;
        let mut total_virtual_samples = 0u64;
        if issues.is_empty() {
            match self.expand_playback_order() {
                Ok(steps) => {
                    total_expanded_steps = steps.len();
                    total_virtual_samples = steps
                        .last()
                        .map(|last| last.virtual_end_sample)
                        .unwrap_or(0);
                }
                Err(err) => issues.push(err),
            }
        }

        let non_destructive_verified = self.verify_non_destructive(&snapshot);
        ArrangerValidationReport {
            valid: issues.is_empty() && non_destructive_verified,
            section_count: self.sections.len(),
            active_entry_count: active_indices.len(),
            total_expanded_steps,
            total_virtual_samples,
            non_destructive_verified,
            issues,
        }
    }

    pub fn expand_playback_order(
        &self,
    ) -> Result<Vec<ExpandedPlaybackStep>, ArrangerValidationError> {
        if self.order_list.is_empty() {
            return Err(ArrangerValidationError::EmptyPlaybackOrder);
        }
        let mut steps = Vec::new();
        let mut cursor = 0u64;
        let mut step_index = 0usize;
        for entry in &self.order_list {
            if !entry.enabled || entry.repeat == RepeatMode::Skip {
                continue;
            }
            let section = self.sections.get(&entry.section_id).ok_or(
                ArrangerValidationError::UnknownSectionReference {
                    entry_id: entry.id,
                    section_id: entry.section_id,
                },
            )?;
            let iterations = match entry.repeat {
                RepeatMode::Fixed(0) => {
                    return Err(ArrangerValidationError::ZeroRepeatCount { entry_id: entry.id });
                }
                RepeatMode::Fixed(count) => {
                    if count > self.max_loop_count_per_entry {
                        return Err(ArrangerValidationError::LoopCountExceeded {
                            entry_id: entry.id,
                            requested: count,
                            limit: self.max_loop_count_per_entry,
                        });
                    }
                    count
                }
                RepeatMode::InfiniteUntilExit => 1,
                RepeatMode::Skip => 0,
            };
            let duration = section.duration_samples();
            for iteration in 1..=iterations {
                if step_index >= self.max_expanded_steps {
                    return Err(ArrangerValidationError::ExpandedStepLimitExceeded {
                        limit: self.max_expanded_steps,
                    });
                }
                let incoming_crossfade_samples = if step_index == 0
                    || entry.jump_rule.transition == JumpTransitionStyle::HardCut
                {
                    0
                } else {
                    entry.jump_rule.crossfade_samples.min(duration)
                };
                let virtual_end = cursor.saturating_add(duration);
                steps.push(ExpandedPlaybackStep {
                    step_index,
                    entry_id: entry.id,
                    section_id: section.id,
                    iteration,
                    total_iterations: iterations,
                    virtual_start_sample: cursor,
                    virtual_end_sample: virtual_end,
                    source_start_sample: section.start_sample,
                    source_end_sample: section.end_sample,
                    incoming_crossfade_samples,
                });
                cursor = virtual_end;
                step_index = step_index.saturating_add(1);
            }
        }
        if steps.is_empty() {
            return Err(ArrangerValidationError::NoActivePlaybackStep);
        }
        Ok(steps)
    }

    pub fn resolve_seamless_jump(
        &self,
        request: &SeamlessJumpRequest,
    ) -> Result<ResolvedJumpPlan, ArrangerValidationError> {
        let source_entry = self
            .order_list
            .iter()
            .find(|item| {
                item.id == request.current_entry_id
                    && item.enabled
                    && item.repeat != RepeatMode::Skip
            })
            .ok_or(ArrangerValidationError::JumpSourceNotFound {
                entry_id: request.current_entry_id,
            })?;
        let target_entry = self
            .order_list
            .iter()
            .find(|item| {
                item.id == request.target_entry_id
                    && item.enabled
                    && item.repeat != RepeatMode::Skip
            })
            .ok_or(ArrangerValidationError::JumpTargetNotFound {
                entry_id: request.target_entry_id,
            })?;
        let source_section = self.sections.get(&source_entry.section_id).ok_or(
            ArrangerValidationError::UnknownSectionReference {
                entry_id: source_entry.id,
                section_id: source_entry.section_id,
            },
        )?;
        let target_section = self.sections.get(&target_entry.section_id).ok_or(
            ArrangerValidationError::UnknownSectionReference {
                entry_id: target_entry.id,
                section_id: target_entry.section_id,
            },
        )?;
        if !source_section.allow_outgoing_jump {
            return Err(ArrangerValidationError::OutgoingJumpDisallowed {
                entry_id: source_entry.id,
                section_id: source_section.id,
            });
        }
        if !target_section.allow_incoming_jump {
            return Err(ArrangerValidationError::IncomingJumpDisallowed {
                entry_id: target_entry.id,
                section_id: target_section.id,
            });
        }
        if !source_section.contains_sample(request.current_sample) {
            return Err(ArrangerValidationError::PlayheadOutOfSection {
                entry_id: source_entry.id,
                section_id: source_section.id,
                sample: request.current_sample,
            });
        }
        self.validate_jump_rule(target_entry.id, target_section, &request.requested_rule)?;

        let offset = request
            .current_sample
            .saturating_sub(source_section.start_sample);
        let (trigger_sample, grid_aligned) = match request.requested_rule.quantize {
            JumpQuantizeMode::Immediate => (
                request.current_sample,
                !request.requested_rule.phase_lock_to_grid,
            ),
            JumpQuantizeMode::Beat(beats) => {
                let quantum = source_section
                    .samples_per_beat
                    .saturating_mul(u64::from(beats));
                let next_offset = next_grid_offset(offset, quantum);
                let trigger = source_section
                    .start_sample
                    .saturating_add(next_offset)
                    .min(source_section.end_sample);
                (trigger, true)
            }
            JumpQuantizeMode::Bar(bars) => {
                let bar_samples = source_section
                    .samples_per_bar()
                    .unwrap_or(source_section.samples_per_beat);
                let quantum = bar_samples.saturating_mul(u64::from(bars));
                let next_offset = next_grid_offset(offset, quantum);
                let trigger = source_section
                    .start_sample
                    .saturating_add(next_offset)
                    .min(source_section.end_sample);
                (trigger, true)
            }
            JumpQuantizeMode::SectionEnd => (source_section.end_sample, true),
        };

        let crossfade_samples = match request.requested_rule.transition {
            JumpTransitionStyle::HardCut => 0,
            JumpTransitionStyle::Crossfade | JumpTransitionStyle::TailDecay => request
                .requested_rule
                .crossfade_samples
                .min(target_section.duration_samples()),
        };

        Ok(ResolvedJumpPlan {
            trigger_sample,
            target_entry_id: target_entry.id,
            target_section_id: target_section.id,
            target_start_sample: target_section.start_sample,
            crossfade_samples,
            wait_samples: trigger_sample.saturating_sub(request.current_sample),
            transition: request.requested_rule.transition,
            preserves_tail: request.requested_rule.preserve_reverb_tail
                || request.requested_rule.transition == JumpTransitionStyle::TailDecay,
            grid_aligned,
        })
    }

    pub fn map_virtual_to_source_sample(
        &self,
        virtual_sample: u64,
    ) -> Result<Option<(OrderEntryId, SectionId, u64)>, ArrangerValidationError> {
        let steps = self.expand_playback_order()?;
        for step in steps {
            if virtual_sample >= step.virtual_start_sample
                && virtual_sample < step.virtual_end_sample
            {
                let offset = virtual_sample.saturating_sub(step.virtual_start_sample);
                let source = step.source_start_sample.saturating_add(offset);
                return Ok(Some((step.entry_id, step.section_id, source)));
            }
        }
        Ok(None)
    }

    pub fn total_virtual_duration_seconds(&self) -> Result<f64, ArrangerValidationError> {
        if self.sample_rate == 0 {
            return Err(ArrangerValidationError::InvalidSampleRate {
                sample_rate: self.sample_rate,
            });
        }
        let steps = self.expand_playback_order()?;
        let total_samples = steps
            .last()
            .map(|step| step.virtual_end_sample)
            .unwrap_or(0);
        Ok(total_samples as f64 / f64::from(self.sample_rate))
    }

    fn validate_section(&self, section: &ArrangerSection) -> Result<(), ArrangerValidationError> {
        if section.name.trim().is_empty() {
            return Err(ArrangerValidationError::EmptySectionName {
                section_id: section.id,
            });
        }
        if section.start_sample >= section.end_sample {
            return Err(ArrangerValidationError::InvalidSectionRange {
                section_id: section.id,
                start_sample: section.start_sample,
                end_sample: section.end_sample,
            });
        }
        if section.end_sample > self.timeline_length_samples {
            return Err(ArrangerValidationError::SectionExceedsTimeline {
                section_id: section.id,
                end_sample: section.end_sample,
                timeline_length_samples: self.timeline_length_samples,
            });
        }
        if section.beats_per_bar == 0
            || section.beat_unit == 0
            || !section.beat_unit.is_power_of_two()
        {
            return Err(ArrangerValidationError::InvalidTimeSignature {
                section_id: section.id,
                beats_per_bar: section.beats_per_bar,
                beat_unit: section.beat_unit,
            });
        }
        if section.samples_per_beat == 0 {
            return Err(ArrangerValidationError::InvalidSamplesPerBeat {
                section_id: section.id,
                samples_per_beat: section.samples_per_beat,
            });
        }
        Ok(())
    }

    fn validate_entry(&self, entry: &PlaybackOrderEntry) -> Result<(), ArrangerValidationError> {
        let section = self.sections.get(&entry.section_id).ok_or(
            ArrangerValidationError::UnknownSectionReference {
                entry_id: entry.id,
                section_id: entry.section_id,
            },
        )?;
        match entry.repeat {
            RepeatMode::Fixed(0) => {
                return Err(ArrangerValidationError::ZeroRepeatCount { entry_id: entry.id });
            }
            RepeatMode::Fixed(count) if count > self.max_loop_count_per_entry => {
                return Err(ArrangerValidationError::LoopCountExceeded {
                    entry_id: entry.id,
                    requested: count,
                    limit: self.max_loop_count_per_entry,
                });
            }
            RepeatMode::InfiniteUntilExit | RepeatMode::Skip | RepeatMode::Fixed(_) => {}
        }
        self.validate_jump_rule(entry.id, section, &entry.jump_rule)
    }

    fn validate_jump_rule(
        &self,
        entry_id: OrderEntryId,
        section: &ArrangerSection,
        rule: &SectionJumpRule,
    ) -> Result<(), ArrangerValidationError> {
        match rule.quantize {
            JumpQuantizeMode::Beat(0) | JumpQuantizeMode::Bar(0) => {
                return Err(ArrangerValidationError::InvalidJumpQuantize { entry_id });
            }
            _ => {}
        }
        if rule.crossfade_samples > self.max_crossfade_samples {
            return Err(ArrangerValidationError::CrossfadeTooLong {
                entry_id,
                crossfade_samples: rule.crossfade_samples,
                limit: self.max_crossfade_samples,
            });
        }
        let duration = section.duration_samples();
        if rule.crossfade_samples > duration {
            return Err(ArrangerValidationError::CrossfadeExceedsSection {
                entry_id,
                section_id: section.id,
                crossfade_samples: rule.crossfade_samples,
                section_duration: duration,
            });
        }
        if rule.lookahead_samples > duration {
            return Err(ArrangerValidationError::LookaheadExceedsSection {
                entry_id,
                section_id: section.id,
                lookahead_samples: rule.lookahead_samples,
                section_duration: duration,
            });
        }
        Ok(())
    }
}

fn next_grid_offset(offset: u64, quantum: u64) -> u64 {
    if quantum == 0 {
        return offset;
    }
    let remainder = offset % quantum;
    if remainder == 0 {
        offset
    } else {
        offset.saturating_add(quantum.saturating_sub(remainder))
    }
}

#[cfg(test)]
mod tests;
