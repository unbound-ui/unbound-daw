use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkSpecError {
    InvalidTickRange {
        label: String,
        start_tick: u64,
        end_tick: u64,
    },
    DuplicateSectionId {
        section_id: u64,
    },
    DuplicateChordEventId {
        chord_id: u64,
    },
    OverlappingSections {
        first_id: u64,
        second_id: u64,
        overlap_tick: u64,
    },
    UnknownSectionId {
        section_id: u64,
    },
    EmptyRearrangePlan,
    InvalidPitchClass {
        value: u8,
    },
    InvalidTransposeSemitones {
        semitones: i8,
        max_abs: i8,
    },
    InvalidScaleDegree {
        degree: u8,
    },
    TickOverflow {
        context: String,
    },
    LinkPolicyViolation {
        detail: String,
    },
}

impl fmt::Display for LinkSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTickRange {
                label,
                start_tick,
                end_tick,
            } => write!(
                f,
                "无效的时间区间（{label}）：起始 tick {start_tick} 必须小于结束 tick {end_tick}"
            ),
            Self::DuplicateSectionId { section_id } => {
                write!(f, "编曲段落 ID 重复：{section_id}")
            }
            Self::DuplicateChordEventId { chord_id } => {
                write!(f, "和弦事件 ID 重复：{chord_id}")
            }
            Self::OverlappingSections {
                first_id,
                second_id,
                overlap_tick,
            } => write!(
                f,
                "编曲段落区间重叠：段落 {first_id} 与段落 {second_id} 在 tick {overlap_tick} 处冲突"
            ),
            Self::UnknownSectionId { section_id } => {
                write!(f, "重排计划引用了不存在的编曲段落 ID：{section_id}")
            }
            Self::EmptyRearrangePlan => {
                write!(f, "编曲段落重排计划不能为空")
            }
            Self::InvalidPitchClass { value } => {
                write!(f, "音高类别超出有效范围 0..=11：{value}")
            }
            Self::InvalidTransposeSemitones { semitones, max_abs } => {
                write!(
                    f,
                    "移调半音数 {semitones} 超出允许范围 -{max_abs}..={max_abs}"
                )
            }
            Self::InvalidScaleDegree { degree } => {
                write!(f, "调式音级超出有效范围 1..=7：{degree}")
            }
            Self::TickOverflow { context } => {
                write!(f, "时间轴 tick 计算发生溢出：{context}")
            }
            Self::LinkPolicyViolation { detail } => {
                write!(f, "联动重排策略校验失败：{detail}")
            }
        }
    }
}

impl Error for LinkSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChordQuality {
    Major,
    Minor,
    Dominant7,
    Major7,
    Minor7,
    Diminished,
    Augmented,
    Suspended2,
    Suspended4,
    HalfDiminished7,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordSymbol {
    pub root: u8,
    pub quality: ChordQuality,
    pub bass: Option<u8>,
    pub degree: Option<u8>,
}

impl ChordSymbol {
    pub fn new(
        root: u8,
        quality: ChordQuality,
        bass: Option<u8>,
        degree: Option<u8>,
    ) -> Result<Self, LinkSpecError> {
        if root > 11 {
            return Err(LinkSpecError::InvalidPitchClass { value: root });
        }
        if let Some(b) = bass
            && b > 11
        {
            return Err(LinkSpecError::InvalidPitchClass { value: b });
        }
        if let Some(d) = degree
            && !(1..=7).contains(&d)
        {
            return Err(LinkSpecError::InvalidScaleDegree { degree: d });
        }
        Ok(Self {
            root,
            quality,
            bass,
            degree,
        })
    }

    pub fn transposed_by(&self, semitones: i8, max_abs: i8) -> Result<Self, LinkSpecError> {
        let next_root = transpose_pitch_class(self.root, semitones, max_abs)?;
        let next_bass = match self.bass {
            Some(b) => Some(transpose_pitch_class(b, semitones, max_abs)?),
            None => None,
        };
        Ok(Self {
            root: next_root,
            quality: self.quality,
            bass: next_bass,
            degree: self.degree,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangerSection {
    pub id: u64,
    pub name: String,
    pub start_tick: u64,
    pub end_tick: u64,
    pub color_slot: u8,
    pub locked: bool,
    pub repeat_count: u32,
    pub key_root: u8,
}

impl ArrangerSection {
    pub fn duration_ticks(&self) -> Result<u64, LinkSpecError> {
        self.end_tick
            .checked_sub(self.start_tick)
            .ok_or_else(|| LinkSpecError::InvalidTickRange {
                label: format!("段落 {}", self.id),
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordEvent {
    pub id: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub symbol: ChordSymbol,
    pub pinned: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordLinkMode {
    FollowSectionMove,
    KeepAbsolutePosition,
    SliceAndFollow,
    ClampToBoundary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryRule {
    StrictSplit,
    AssignByStart,
    AssignByMajorityOverlap,
    DropOrphanChords,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RearrangeStep {
    pub section_id: u64,
    pub repeat_index: u32,
    pub transpose_semitones: i8,
    pub mute_chords: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkSpecConfig {
    pub link_mode: ChordLinkMode,
    pub boundary_rule: BoundaryRule,
    pub max_transpose_semitones: i8,
    pub allow_locked_section_reorder: bool,
    pub allow_pinned_chord_move: bool,
    pub snap_ticks: u64,
    pub preserve_orphan_chords: bool,
    pub merge_adjacent_identical_chords: bool,
    pub insert_gap_ticks: u64,
}

impl Default for LinkSpecConfig {
    fn default() -> Self {
        Self {
            link_mode: ChordLinkMode::SliceAndFollow,
            boundary_rule: BoundaryRule::StrictSplit,
            max_transpose_semitones: 24,
            allow_locked_section_reorder: false,
            allow_pinned_chord_move: false,
            snap_ticks: 0,
            preserve_orphan_chords: true,
            merge_adjacent_identical_chords: false,
            insert_gap_ticks: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionChordBinding {
    pub section_id: u64,
    pub chord_id: u64,
    pub offset_start: u64,
    pub offset_end: u64,
    pub is_sliced: bool,
    pub was_clamped: bool,
    pub slice_origin_id: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappedSection {
    pub output_order: usize,
    pub source_section_id: u64,
    pub name: String,
    pub repeat_index: u32,
    pub source_start_tick: u64,
    pub source_end_tick: u64,
    pub dest_start_tick: u64,
    pub dest_end_tick: u64,
    pub transpose_semitones: i8,
    pub muted_chords: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappedChordEvent {
    pub output_id: u64,
    pub source_chord_id: u64,
    pub source_section_id: Option<u64>,
    pub repeat_index: u32,
    pub start_tick: u64,
    pub end_tick: u64,
    pub symbol: ChordSymbol,
    pub was_sliced: bool,
    pub was_clamped: bool,
    pub kept_absolute: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TickRemapSegment {
    pub source_start: u64,
    pub source_end: u64,
    pub dest_start: u64,
    pub dest_end: u64,
    pub section_id: u64,
    pub repeat_index: u32,
    pub transpose_semitones: i8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkAuditEntry {
    pub code: String,
    pub message: String,
    pub section_id: Option<u64>,
    pub chord_id: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RearrangeLinkResult {
    pub sections: Vec<MappedSection>,
    pub chords: Vec<MappedChordEvent>,
    pub bindings: BTreeMap<u64, Vec<SectionChordBinding>>,
    pub orphan_chords: Vec<ChordEvent>,
    pub remap_segments: Vec<TickRemapSegment>,
    pub total_duration_ticks: u64,
    pub merged_chord_count: usize,
    pub audits: Vec<LinkAuditEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkSummaryStats {
    pub section_count: usize,
    pub input_chord_count: usize,
    pub output_chord_count: usize,
    pub sliced_chord_count: usize,
    pub clamped_chord_count: usize,
    pub orphan_chord_count: usize,
    pub merged_chord_count: usize,
    pub total_duration_ticks: u64,
    pub touched_section_ids: BTreeSet<u64>,
}

pub fn transpose_pitch_class(pc: u8, semitones: i8, max_abs: i8) -> Result<u8, LinkSpecError> {
    if pc > 11 {
        return Err(LinkSpecError::InvalidPitchClass { value: pc });
    }
    if max_abs < 0 || semitones.unsigned_abs() > max_abs.unsigned_abs() {
        return Err(LinkSpecError::InvalidTransposeSemitones { semitones, max_abs });
    }
    let shifted = (i16::from(pc) + i16::from(semitones)).rem_euclid(12);
    u8::try_from(shifted).map_err(|_| LinkSpecError::InvalidPitchClass { value: pc })
}

pub fn validate_sections(sections: &[ArrangerSection]) -> Result<(), LinkSpecError> {
    let mut seen_ids = BTreeSet::new();
    let mut sorted = Vec::with_capacity(sections.len());
    for section in sections {
        if !seen_ids.insert(section.id) {
            return Err(LinkSpecError::DuplicateSectionId {
                section_id: section.id,
            });
        }
        if section.start_tick >= section.end_tick {
            return Err(LinkSpecError::InvalidTickRange {
                label: format!("段落 {}", section.id),
                start_tick: section.start_tick,
                end_tick: section.end_tick,
            });
        }
        if section.key_root > 11 {
            return Err(LinkSpecError::InvalidPitchClass {
                value: section.key_root,
            });
        }
        sorted.push(section);
    }
    sorted.sort_by_key(|s| (s.start_tick, s.end_tick, s.id));
    for pair in sorted.windows(2) {
        let first = pair[0];
        let second = pair[1];
        if first.end_tick > second.start_tick {
            return Err(LinkSpecError::OverlappingSections {
                first_id: first.id,
                second_id: second.id,
                overlap_tick: second.start_tick,
            });
        }
    }
    Ok(())
}

pub fn validate_chords(chords: &[ChordEvent]) -> Result<(), LinkSpecError> {
    let mut seen_ids = BTreeSet::new();
    for chord in chords {
        if !seen_ids.insert(chord.id) {
            return Err(LinkSpecError::DuplicateChordEventId { chord_id: chord.id });
        }
        if chord.start_tick >= chord.end_tick {
            return Err(LinkSpecError::InvalidTickRange {
                label: format!("和弦 {}", chord.id),
                start_tick: chord.start_tick,
                end_tick: chord.end_tick,
            });
        }
        if chord.symbol.root > 11 {
            return Err(LinkSpecError::InvalidPitchClass {
                value: chord.symbol.root,
            });
        }
        if let Some(bass) = chord.symbol.bass
            && bass > 11
        {
            return Err(LinkSpecError::InvalidPitchClass { value: bass });
        }
        if let Some(degree) = chord.symbol.degree
            && !(1..=7).contains(&degree)
        {
            return Err(LinkSpecError::InvalidScaleDegree { degree });
        }
    }
    Ok(())
}

fn overlap_len(a_start: u64, a_end: u64, b_start: u64, b_end: u64) -> u64 {
    let start = a_start.max(b_start);
    let end = a_end.min(b_end);
    end.saturating_sub(start)
}

fn snap_tick(value: u64, grid: u64) -> Result<u64, LinkSpecError> {
    if grid == 0 {
        return Ok(value);
    }
    let half = grid / 2;
    let rem = value % grid;
    if rem >= half {
        let add = grid - rem;
        value
            .checked_add(add)
            .ok_or_else(|| LinkSpecError::TickOverflow {
                context: format!("吸附 tick {value} 到网格 {grid}"),
            })
    } else {
        Ok(value - rem)
    }
}

pub fn bind_chords_to_sections(
    sections: &[ArrangerSection],
    chords: &[ChordEvent],
    config: &LinkSpecConfig,
) -> Result<
    (
        BTreeMap<u64, Vec<SectionChordBinding>>,
        Vec<ChordEvent>,
        Vec<LinkAuditEntry>,
    ),
    LinkSpecError,
> {
    validate_sections(sections)?;
    validate_chords(chords)?;

    let mut sorted_sections: Vec<&ArrangerSection> = sections.iter().collect();
    sorted_sections.sort_by_key(|s| (s.start_tick, s.end_tick, s.id));

    let mut sorted_chords: Vec<&ChordEvent> = chords.iter().collect();
    sorted_chords.sort_by_key(|c| (c.start_tick, c.end_tick, c.id));

    let mut bindings: BTreeMap<u64, Vec<SectionChordBinding>> = BTreeMap::new();
    for section in &sorted_sections {
        bindings.insert(section.id, Vec::new());
    }

    let mut orphan_chords = Vec::new();
    let mut audits = Vec::new();

    for chord in sorted_chords {
        if config.link_mode == ChordLinkMode::KeepAbsolutePosition {
            audits.push(LinkAuditEntry {
                code: String::from("CHORD_KEEP_ABSOLUTE"),
                message: format!("和弦 {} 处于保持绝对位置模式，未绑定至段落", chord.id),
                section_id: None,
                chord_id: Some(chord.id),
            });
            continue;
        }

        let mut overlaps: Vec<(&ArrangerSection, u64, u64, u64)> = Vec::new();
        for section in &sorted_sections {
            let ov = overlap_len(
                chord.start_tick,
                chord.end_tick,
                section.start_tick,
                section.end_tick,
            );
            if ov > 0 {
                let s_start = chord.start_tick.max(section.start_tick);
                let s_end = chord.end_tick.min(section.end_tick);
                overlaps.push((section, s_start, s_end, ov));
            }
        }

        if overlaps.is_empty() {
            if config.preserve_orphan_chords
                && config.boundary_rule != BoundaryRule::DropOrphanChords
            {
                orphan_chords.push(chord.clone());
                audits.push(LinkAuditEntry {
                    code: String::from("ORPHAN_CHORD_PRESERVED"),
                    message: format!("和弦 {} 未与任何编曲段落重叠，已保留为孤立和弦", chord.id),
                    section_id: None,
                    chord_id: Some(chord.id),
                });
            } else {
                audits.push(LinkAuditEntry {
                    code: String::from("ORPHAN_CHORD_DROPPED"),
                    message: format!("和弦 {} 未与任何编曲段落重叠，已按规则丢弃", chord.id),
                    section_id: None,
                    chord_id: Some(chord.id),
                });
            }
            continue;
        }

        match config.boundary_rule {
            BoundaryRule::StrictSplit => {
                let split_needed = overlaps.len() > 1
                    || overlaps[0].1 != chord.start_tick
                    || overlaps[0].2 != chord.end_tick;
                for (section, s_start, s_end, _) in overlaps {
                    let offset_start = s_start - section.start_tick;
                    let offset_end = s_end - section.start_tick;
                    if let Some(list) = bindings.get_mut(&section.id) {
                        list.push(SectionChordBinding {
                            section_id: section.id,
                            chord_id: chord.id,
                            offset_start,
                            offset_end,
                            is_sliced: split_needed
                                && config.link_mode == ChordLinkMode::SliceAndFollow,
                            was_clamped: split_needed
                                && config.link_mode != ChordLinkMode::SliceAndFollow,
                            slice_origin_id: if split_needed { Some(chord.id) } else { None },
                        });
                    }
                    if split_needed {
                        audits.push(LinkAuditEntry {
                            code: String::from("CHORD_BOUNDARY_SPLIT"),
                            message: format!(
                                "和弦 {} 跨边界切分至段落 {}（偏移 {offset_start}..{offset_end}）",
                                chord.id, section.id
                            ),
                            section_id: Some(section.id),
                            chord_id: Some(chord.id),
                        });
                    }
                }
            }
            BoundaryRule::AssignByStart => {
                let owner = overlaps
                    .iter()
                    .find(|(sec, _, _, _)| {
                        chord.start_tick >= sec.start_tick && chord.start_tick < sec.end_tick
                    })
                    .or_else(|| overlaps.first());
                if let Some((section, s_start, s_end, _)) = owner {
                    let offset_start = s_start - section.start_tick;
                    let offset_end = s_end - section.start_tick;
                    let clamped = *s_start != chord.start_tick || *s_end != chord.end_tick;
                    if let Some(list) = bindings.get_mut(&section.id) {
                        list.push(SectionChordBinding {
                            section_id: section.id,
                            chord_id: chord.id,
                            offset_start,
                            offset_end,
                            is_sliced: false,
                            was_clamped: clamped,
                            slice_origin_id: None,
                        });
                    }
                    if clamped {
                        audits.push(LinkAuditEntry {
                            code: String::from("CHORD_ASSIGNED_AND_CLAMPED"),
                            message: format!(
                                "和弦 {} 按起点归属段落 {} 并裁剪边界",
                                chord.id, section.id
                            ),
                            section_id: Some(section.id),
                            chord_id: Some(chord.id),
                        });
                    }
                }
            }
            BoundaryRule::AssignByMajorityOverlap => {
                let mut best = &overlaps[0];
                for candidate in overlaps.iter().skip(1) {
                    if candidate.3 > best.3
                        || (candidate.3 == best.3 && candidate.0.start_tick < best.0.start_tick)
                    {
                        best = candidate;
                    }
                }
                let (section, s_start, s_end, _) = best;
                let offset_start = s_start - section.start_tick;
                let offset_end = s_end - section.start_tick;
                let clamped = *s_start != chord.start_tick || *s_end != chord.end_tick;
                if let Some(list) = bindings.get_mut(&section.id) {
                    list.push(SectionChordBinding {
                        section_id: section.id,
                        chord_id: chord.id,
                        offset_start,
                        offset_end,
                        is_sliced: false,
                        was_clamped: clamped,
                        slice_origin_id: None,
                    });
                }
                if clamped {
                    audits.push(LinkAuditEntry {
                        code: String::from("CHORD_MAJORITY_CLAMPED"),
                        message: format!(
                            "和弦 {} 按最大重叠归属段落 {} 并裁剪边界",
                            chord.id, section.id
                        ),
                        section_id: Some(section.id),
                        chord_id: Some(chord.id),
                    });
                }
            }
            BoundaryRule::DropOrphanChords => {
                let fully_contained = overlaps.iter().find(|(_, s_start, s_end, _)| {
                    *s_start == chord.start_tick && *s_end == chord.end_tick
                });
                if let Some((section, s_start, s_end, _)) = fully_contained {
                    let offset_start = s_start - section.start_tick;
                    let offset_end = s_end - section.start_tick;
                    if let Some(list) = bindings.get_mut(&section.id) {
                        list.push(SectionChordBinding {
                            section_id: section.id,
                            chord_id: chord.id,
                            offset_start,
                            offset_end,
                            is_sliced: false,
                            was_clamped: false,
                            slice_origin_id: None,
                        });
                    }
                } else {
                    audits.push(LinkAuditEntry {
                        code: String::from("CROSS_BOUNDARY_CHORD_DROPPED"),
                        message: format!(
                            "和弦 {} 跨越段落边界且未完整落入单一段落，已丢弃",
                            chord.id
                        ),
                        section_id: None,
                        chord_id: Some(chord.id),
                    });
                }
            }
        }
    }

    Ok((bindings, orphan_chords, audits))
}

pub fn merge_adjacent_chords(chords: &[MappedChordEvent]) -> (Vec<MappedChordEvent>, usize) {
    let mut sorted = chords.to_vec();
    sorted.sort_by_key(|c| (c.start_tick, c.end_tick, c.output_id));
    let mut merged: Vec<MappedChordEvent> = Vec::with_capacity(sorted.len());
    let mut merge_count = 0usize;

    for chord in sorted {
        if let Some(last) = merged.last_mut()
            && last.end_tick == chord.start_tick
            && last.symbol == chord.symbol
            && last.kept_absolute == chord.kept_absolute
        {
            last.end_tick = chord.end_tick;
            last.was_sliced = last.was_sliced || chord.was_sliced;
            last.was_clamped = last.was_clamped || chord.was_clamped;
            merge_count += 1;
            continue;
        }
        merged.push(chord);
    }

    (merged, merge_count)
}

pub fn apply_linked_rearrangement(
    sections: &[ArrangerSection],
    chords: &[ChordEvent],
    plan: &[RearrangeStep],
    config: &LinkSpecConfig,
) -> Result<RearrangeLinkResult, LinkSpecError> {
    if plan.is_empty() {
        return Err(LinkSpecError::EmptyRearrangePlan);
    }
    validate_sections(sections)?;
    validate_chords(chords)?;

    let mut section_map: BTreeMap<u64, &ArrangerSection> = BTreeMap::new();
    for section in sections {
        section_map.insert(section.id, section);
    }

    let mut chord_map: BTreeMap<u64, &ChordEvent> = BTreeMap::new();
    for chord in chords {
        chord_map.insert(chord.id, chord);
    }

    let (bindings, orphan_chords, mut audits) = bind_chords_to_sections(sections, chords, config)?;

    let mut mapped_sections = Vec::with_capacity(plan.len());
    let mut mapped_chords = Vec::new();
    let mut remap_segments = Vec::with_capacity(plan.len());
    let mut cursor_tick: u64 = 0;
    let mut next_output_id: u64 = 1;

    if config.link_mode == ChordLinkMode::KeepAbsolutePosition {
        for chord in chords {
            mapped_chords.push(MappedChordEvent {
                output_id: next_output_id,
                source_chord_id: chord.id,
                source_section_id: None,
                repeat_index: 0,
                start_tick: chord.start_tick,
                end_tick: chord.end_tick,
                symbol: chord.symbol.clone(),
                was_sliced: false,
                was_clamped: false,
                kept_absolute: true,
            });
            next_output_id =
                next_output_id
                    .checked_add(1)
                    .ok_or_else(|| LinkSpecError::TickOverflow {
                        context: String::from("输出和弦 ID 递增溢出"),
                    })?;
        }
    }

    let mut pinned_emitted = BTreeSet::new();

    for (order_idx, step) in plan.iter().enumerate() {
        let section = section_map
            .get(&step.section_id)
            .ok_or(LinkSpecError::UnknownSectionId {
                section_id: step.section_id,
            })?;

        if section.locked && !config.allow_locked_section_reorder {
            return Err(LinkSpecError::LinkPolicyViolation {
                detail: format!("段落 {} 已锁定，禁止重排", section.id),
            });
        }

        if config.max_transpose_semitones < 0
            || step.transpose_semitones.unsigned_abs()
                > config.max_transpose_semitones.unsigned_abs()
        {
            return Err(LinkSpecError::InvalidTransposeSemitones {
                semitones: step.transpose_semitones,
                max_abs: config.max_transpose_semitones,
            });
        }

        let duration = section.duration_ticks()?;
        let dest_start = snap_tick(cursor_tick, config.snap_ticks)?;
        let dest_end =
            dest_start
                .checked_add(duration)
                .ok_or_else(|| LinkSpecError::TickOverflow {
                    context: format!("计算段落 {} 目标结束 tick", section.id),
                })?;

        mapped_sections.push(MappedSection {
            output_order: order_idx,
            source_section_id: section.id,
            name: section.name.clone(),
            repeat_index: step.repeat_index,
            source_start_tick: section.start_tick,
            source_end_tick: section.end_tick,
            dest_start_tick: dest_start,
            dest_end_tick: dest_end,
            transpose_semitones: step.transpose_semitones,
            muted_chords: step.mute_chords,
        });

        remap_segments.push(TickRemapSegment {
            source_start: section.start_tick,
            source_end: section.end_tick,
            dest_start,
            dest_end,
            section_id: section.id,
            repeat_index: step.repeat_index,
            transpose_semitones: step.transpose_semitones,
        });

        if config.link_mode != ChordLinkMode::KeepAbsolutePosition && !step.mute_chords {
            if let Some(sec_bindings) = bindings.get(&section.id) {
                for binding in sec_bindings {
                    let chord = match chord_map.get(&binding.chord_id) {
                        Some(c) => *c,
                        None => continue,
                    };

                    if chord.pinned && !config.allow_pinned_chord_move {
                        if pinned_emitted.insert(chord.id) {
                            mapped_chords.push(MappedChordEvent {
                                output_id: next_output_id,
                                source_chord_id: chord.id,
                                source_section_id: Some(section.id),
                                repeat_index: 0,
                                start_tick: chord.start_tick,
                                end_tick: chord.end_tick,
                                symbol: chord.symbol.clone(),
                                was_sliced: false,
                                was_clamped: false,
                                kept_absolute: true,
                            });
                            next_output_id = next_output_id.checked_add(1).ok_or_else(|| {
                                LinkSpecError::TickOverflow {
                                    context: String::from("固定和弦 ID 递增溢出"),
                                }
                            })?;
                            audits.push(LinkAuditEntry {
                                code: String::from("PINNED_CHORD_KEPT"),
                                message: format!("和弦 {} 已固定，重排时保持原始位置", chord.id),
                                section_id: Some(section.id),
                                chord_id: Some(chord.id),
                            });
                        }
                        continue;
                    }

                    let out_start =
                        dest_start
                            .checked_add(binding.offset_start)
                            .ok_or_else(|| LinkSpecError::TickOverflow {
                                context: format!("计算和弦 {} 目标起始 tick", chord.id),
                            })?;
                    let out_end = dest_start.checked_add(binding.offset_end).ok_or_else(|| {
                        LinkSpecError::TickOverflow {
                            context: format!("计算和弦 {} 目标结束 tick", chord.id),
                        }
                    })?;
                    let transposed = chord
                        .symbol
                        .transposed_by(step.transpose_semitones, config.max_transpose_semitones)?;

                    mapped_chords.push(MappedChordEvent {
                        output_id: next_output_id,
                        source_chord_id: chord.id,
                        source_section_id: Some(section.id),
                        repeat_index: step.repeat_index,
                        start_tick: out_start,
                        end_tick: out_end,
                        symbol: transposed,
                        was_sliced: binding.is_sliced,
                        was_clamped: binding.was_clamped,
                        kept_absolute: false,
                    });
                    next_output_id = next_output_id.checked_add(1).ok_or_else(|| {
                        LinkSpecError::TickOverflow {
                            context: String::from("映射和弦 ID 递增溢出"),
                        }
                    })?;
                }
            }
        } else if step.mute_chords {
            audits.push(LinkAuditEntry {
                code: String::from("SECTION_CHORDS_MUTED"),
                message: format!(
                    "段落 {}（重复 {}）的和弦轨输出已静音",
                    section.id, step.repeat_index
                ),
                section_id: Some(section.id),
                chord_id: None,
            });
        }

        cursor_tick = dest_end
            .checked_add(config.insert_gap_ticks)
            .ok_or_else(|| LinkSpecError::TickOverflow {
                context: String::from("累加段落间隔溢出"),
            })?;
    }

    let total_duration_ticks = match mapped_sections.last() {
        Some(s) => s.dest_end_tick,
        None => 0,
    };

    let (final_chords, merged_chord_count) = if config.merge_adjacent_identical_chords {
        merge_adjacent_chords(&mapped_chords)
    } else {
        mapped_chords.sort_by_key(|c| (c.start_tick, c.end_tick, c.output_id));
        (mapped_chords, 0)
    };

    Ok(RearrangeLinkResult {
        sections: mapped_sections,
        chords: final_chords,
        bindings,
        orphan_chords,
        remap_segments,
        total_duration_ticks,
        merged_chord_count,
        audits,
    })
}

pub fn remap_tick_forward(segments: &[TickRemapSegment], source_tick: u64) -> Vec<(u64, u64, i8)> {
    let mut hits = Vec::new();
    for seg in segments {
        if source_tick >= seg.source_start && source_tick < seg.source_end {
            let offset = source_tick - seg.source_start;
            if let Some(dest_tick) = seg.dest_start.checked_add(offset) {
                hits.push((dest_tick, seg.section_id, seg.transpose_semitones));
            }
        }
    }
    hits
}

pub fn remap_tick_backward(
    segments: &[TickRemapSegment],
    dest_tick: u64,
) -> Option<(u64, u64, i8)> {
    for seg in segments {
        if dest_tick >= seg.dest_start && dest_tick < seg.dest_end {
            let offset = dest_tick - seg.dest_start;
            let source_tick = seg.source_start.checked_add(offset)?;
            return Some((source_tick, seg.section_id, seg.transpose_semitones));
        }
    }
    None
}

pub fn build_summary_stats(
    input_chord_count: usize,
    result: &RearrangeLinkResult,
) -> LinkSummaryStats {
    let mut sliced_chord_count = 0usize;
    let mut clamped_chord_count = 0usize;
    for chord in &result.chords {
        if chord.was_sliced {
            sliced_chord_count += 1;
        }
        if chord.was_clamped {
            clamped_chord_count += 1;
        }
    }
    let mut touched_section_ids = BTreeSet::new();
    for sec in &result.sections {
        touched_section_ids.insert(sec.source_section_id);
    }

    LinkSummaryStats {
        section_count: result.sections.len(),
        input_chord_count,
        output_chord_count: result.chords.len(),
        sliced_chord_count,
        clamped_chord_count,
        orphan_chord_count: result.orphan_chords.len(),
        merged_chord_count: result.merged_chord_count,
        total_duration_ticks: result.total_duration_ticks,
        touched_section_ids,
    }
}

#[cfg(test)]
mod tests;
