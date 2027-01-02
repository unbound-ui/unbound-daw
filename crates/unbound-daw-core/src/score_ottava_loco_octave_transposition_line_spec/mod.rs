use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaKind {
    OttavaAlta8va,
    OttavaBassa8vb,
    QuindicesimaAlta15ma,
    QuindicesimaBassa15mb,
    Loco,
}

impl OttavaKind {
    pub fn semitone_shift(self) -> i16 {
        match self {
            Self::OttavaAlta8va => 12,
            Self::OttavaBassa8vb => -12,
            Self::QuindicesimaAlta15ma => 24,
            Self::QuindicesimaBassa15mb => -24,
            Self::Loco => 0,
        }
    }

    pub fn octave_shift(self) -> i8 {
        match self {
            Self::OttavaAlta8va => 1,
            Self::OttavaBassa8vb => -1,
            Self::QuindicesimaAlta15ma => 2,
            Self::QuindicesimaBassa15mb => -2,
            Self::Loco => 0,
        }
    }

    pub fn display_text(self) -> &'static str {
        match self {
            Self::OttavaAlta8va => "8va",
            Self::OttavaBassa8vb => "8vb",
            Self::QuindicesimaAlta15ma => "15ma",
            Self::QuindicesimaBassa15mb => "15mb",
            Self::Loco => "loco",
        }
    }

    pub fn cautionary_text(self) -> &'static str {
        match self {
            Self::OttavaAlta8va => "(8va)",
            Self::OttavaBassa8vb => "(8vb)",
            Self::QuindicesimaAlta15ma => "(15ma)",
            Self::QuindicesimaBassa15mb => "(15mb)",
            Self::Loco => "(loco)",
        }
    }

    pub fn placement(self) -> OttavaPlacement {
        match self {
            Self::OttavaAlta8va | Self::QuindicesimaAlta15ma => OttavaPlacement::AboveStaff,
            Self::OttavaBassa8vb | Self::QuindicesimaBassa15mb => OttavaPlacement::BelowStaff,
            Self::Loco => OttavaPlacement::Neutral,
        }
    }

    pub fn end_hook_direction(self) -> EndHookDirection {
        match self {
            Self::OttavaAlta8va | Self::QuindicesimaAlta15ma => EndHookDirection::Downward,
            Self::OttavaBassa8vb | Self::QuindicesimaBassa15mb => EndHookDirection::Upward,
            Self::Loco => EndHookDirection::None,
        }
    }

    pub fn requires_dashed_line(self) -> bool {
        !matches!(self, Self::Loco)
    }

    pub fn is_loco(self) -> bool {
        matches!(self, Self::Loco)
    }

    pub fn chinese_label(self) -> &'static str {
        match self {
            Self::OttavaAlta8va => "高八度（8va）",
            Self::OttavaBassa8vb => "低八度（8vb）",
            Self::QuindicesimaAlta15ma => "高两个八度（15ma）",
            Self::QuindicesimaBassa15mb => "低两个八度（15mb）",
            Self::Loco => "原位（loco）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaPlacement {
    AboveStaff,
    BelowStaff,
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EndHookDirection {
    Downward,
    Upward,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PianoStaffPart {
    TrebleRightHand,
    BassLeftHand,
}

impl PianoStaffPart {
    pub fn chinese_name(self) -> &'static str {
        match self {
            Self::TrebleRightHand => "右手高音谱表",
            Self::BassLeftHand => "左手低音谱表",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoiceTarget {
    AllVoices,
    Specific(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VoiceScopeKey {
    pub staff_part: PianoStaffPart,
    pub voice_target: VoiceTarget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NestingPolicy {
    ForbidAllOverlap,
    AllowLocoCancellation,
    AllowNestedWithInnermostWins,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OttavaSpecError {
    DuplicateSpanId(u32),
    InvalidTickRange {
        span_id: u32,
        start_tick: u64,
        end_tick: u64,
    },
    InvalidVoiceIndex {
        span_id: u32,
        voice_index: u8,
    },
    CrossingOverlap {
        first_id: u32,
        second_id: u32,
        staff_part: PianoStaffPart,
    },
    IdenticalRangeOverlap {
        first_id: u32,
        second_id: u32,
        staff_part: PianoStaffPart,
    },
    DisallowedNesting {
        outer_id: u32,
        inner_id: u32,
        staff_part: PianoStaffPart,
    },
    InvalidSystemLayout(String),
    WrittenPitchOutOfMidiRange(u8),
    SoundingPitchOutOfMidiRange(u8),
    TransposedPitchOutOfRange {
        source_midi: u8,
        semitone_delta: i16,
        kind: OttavaKind,
    },
    SpanNotFound(u32),
}

impl fmt::Display for OttavaSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateSpanId(id) => {
                write!(f, "八度记号区间编号重复：{id}")
            }
            Self::InvalidTickRange {
                span_id,
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "八度记号区间 {span_id} 的时间范围非法：起始刻 {start_tick} 必须小于结束刻 {end_tick}"
                )
            }
            Self::InvalidVoiceIndex {
                span_id,
                voice_index,
            } => {
                write!(
                    f,
                    "八度记号区间 {span_id} 的声部编号非法：{voice_index}（允许范围为 1..=4）"
                )
            }
            Self::CrossingOverlap {
                first_id,
                second_id,
                staff_part,
            } => {
                write!(
                    f,
                    "{}存在交叉重叠的八度记号区间：{first_id} 与 {second_id}",
                    staff_part.chinese_name()
                )
            }
            Self::IdenticalRangeOverlap {
                first_id,
                second_id,
                staff_part,
            } => {
                write!(
                    f,
                    "{}存在起止刻完全重合的八度记号区间：{first_id} 与 {second_id}",
                    staff_part.chinese_name()
                )
            }
            Self::DisallowedNesting {
                outer_id,
                inner_id,
                staff_part,
            } => {
                write!(
                    f,
                    "{}当前策略禁止嵌套八度记号区间：外层 {outer_id} 与内层 {inner_id}",
                    staff_part.chinese_name()
                )
            }
            Self::InvalidSystemLayout(detail) => {
                write!(f, "谱行布局非法：{detail}")
            }
            Self::WrittenPitchOutOfMidiRange(pitch) => {
                write!(f, "谱面记谱音高超出合法范围 0..=127：{pitch}")
            }
            Self::SoundingPitchOutOfMidiRange(pitch) => {
                write!(f, "实际演奏音高超出合法范围 0..=127：{pitch}")
            }
            Self::TransposedPitchOutOfRange {
                source_midi,
                semitone_delta,
                kind,
            } => {
                write!(
                    f,
                    "音高 {source_midi} 应用 {}（半音偏移 {semitone_delta}）后超出 MIDI 范围 0..=127",
                    kind.chinese_label()
                )
            }
            Self::SpanNotFound(id) => {
                write!(f, "未找到编号为 {id} 的八度记号区间")
            }
        }
    }
}

impl std::error::Error for OttavaSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OttavaSpan {
    pub id: u32,
    pub staff_part: PianoStaffPart,
    pub voice_target: VoiceTarget,
    pub kind: OttavaKind,
    pub start_tick: u64,
    pub end_tick: u64,
}

impl OttavaSpan {
    pub fn scope_key(&self) -> VoiceScopeKey {
        VoiceScopeKey {
            staff_part: self.staff_part,
            voice_target: self.voice_target,
        }
    }

    pub fn contains_tick(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }

    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn validate_self(&self) -> Result<(), OttavaSpecError> {
        if let VoiceTarget::Specific(voice_index) = self.voice_target
            && !(1..=4).contains(&voice_index)
        {
            return Err(OttavaSpecError::InvalidVoiceIndex {
                span_id: self.id,
                voice_index,
            });
        }
        if self.start_tick >= self.end_tick {
            return Err(OttavaSpecError::InvalidTickRange {
                span_id: self.id,
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemTickBounds {
    pub system_index: usize,
    pub start_tick: u64,
    pub end_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OttavaLineSegment {
    pub span_id: u32,
    pub system_index: usize,
    pub start_tick: u64,
    pub end_tick: u64,
    pub label: &'static str,
    pub is_cautionary: bool,
    pub placement: OttavaPlacement,
    pub has_dashed_line: bool,
    pub end_hook: EndHookDirection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeResolution {
    pub active_span_id: Option<u32>,
    pub active_kind: OttavaKind,
    pub applied_semitone_shift: i16,
    pub overridden_span_ids: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreValidationSummary {
    pub total_spans: usize,
    pub per_staff_counts: BTreeMap<PianoStaffPart, usize>,
    pub nested_pairs: Vec<(u32, u32)>,
    pub loco_cancellations: Vec<(u32, u32)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrandStaffOttavaTable {
    spans_by_id: BTreeMap<u32, OttavaSpan>,
    nesting_policy: NestingPolicy,
}

impl GrandStaffOttavaTable {
    pub fn new(nesting_policy: NestingPolicy) -> Self {
        Self {
            spans_by_id: BTreeMap::new(),
            nesting_policy,
        }
    }

    pub fn nesting_policy(&self) -> NestingPolicy {
        self.nesting_policy
    }

    pub fn len(&self) -> usize {
        self.spans_by_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.spans_by_id.is_empty()
    }

    pub fn get(&self, id: u32) -> Option<&OttavaSpan> {
        self.spans_by_id.get(&id)
    }

    pub fn insert(&mut self, span: OttavaSpan) -> Result<(), OttavaSpecError> {
        span.validate_self()?;
        if self.spans_by_id.contains_key(&span.id) {
            return Err(OttavaSpecError::DuplicateSpanId(span.id));
        }
        let mut lane_spans: Vec<&OttavaSpan> = self
            .spans_by_id
            .values()
            .filter(|existing| existing.scope_key() == span.scope_key())
            .collect();
        lane_spans.push(&span);
        validate_lane_spans(&lane_spans, self.nesting_policy)?;
        self.spans_by_id.insert(span.id, span);
        Ok(())
    }

    pub fn remove(&mut self, id: u32) -> Result<OttavaSpan, OttavaSpecError> {
        self.spans_by_id
            .remove(&id)
            .ok_or(OttavaSpecError::SpanNotFound(id))
    }

    pub fn validate_all(&self) -> Result<ScoreValidationSummary, OttavaSpecError> {
        let mut seen_ids: BTreeSet<u32> = BTreeSet::new();
        let mut lanes: BTreeMap<VoiceScopeKey, Vec<&OttavaSpan>> = BTreeMap::new();
        let mut per_staff_counts: BTreeMap<PianoStaffPart, usize> = BTreeMap::new();
        let mut nested_pairs: Vec<(u32, u32)> = Vec::new();
        let mut loco_cancellations: Vec<(u32, u32)> = Vec::new();

        for span in self.spans_by_id.values() {
            span.validate_self()?;
            if !seen_ids.insert(span.id) {
                return Err(OttavaSpecError::DuplicateSpanId(span.id));
            }
            *per_staff_counts.entry(span.staff_part).or_insert(0) += 1;
            lanes.entry(span.scope_key()).or_default().push(span);
        }

        for lane_spans in lanes.values() {
            let (lane_nested, lane_loco) = validate_lane_spans(lane_spans, self.nesting_policy)?;
            nested_pairs.extend(lane_nested);
            loco_cancellations.extend(lane_loco);
        }

        nested_pairs.sort_unstable();
        loco_cancellations.sort_unstable();

        Ok(ScoreValidationSummary {
            total_spans: self.spans_by_id.len(),
            per_staff_counts,
            nested_pairs,
            loco_cancellations,
        })
    }

    pub fn resolve_scope_at(
        &self,
        staff_part: PianoStaffPart,
        voice_index: u8,
        tick: u64,
    ) -> Result<ScopeResolution, OttavaSpecError> {
        if !(1..=4).contains(&voice_index) {
            return Err(OttavaSpecError::InvalidVoiceIndex {
                span_id: 0,
                voice_index,
            });
        }

        let mut matching_specific: Vec<&OttavaSpan> = Vec::new();
        let mut matching_staff_wide: Vec<&OttavaSpan> = Vec::new();

        for span in self.spans_by_id.values() {
            if span.staff_part != staff_part || !span.contains_tick(tick) {
                continue;
            }
            match span.voice_target {
                VoiceTarget::Specific(v) if v == voice_index => matching_specific.push(span),
                VoiceTarget::AllVoices => matching_staff_wide.push(span),
                VoiceTarget::Specific(_) => {}
            }
        }

        let sort_innermost_first = |list: &mut Vec<&OttavaSpan>| {
            list.sort_by(|a, b| {
                a.duration_ticks()
                    .cmp(&b.duration_ticks())
                    .then_with(|| b.start_tick.cmp(&a.start_tick))
                    .then_with(|| b.id.cmp(&a.id))
            });
        };

        sort_innermost_first(&mut matching_specific);
        sort_innermost_first(&mut matching_staff_wide);

        let mut ordered: Vec<&OttavaSpan> = Vec::with_capacity(
            matching_specific
                .len()
                .saturating_add(matching_staff_wide.len()),
        );
        ordered.extend(matching_specific);
        ordered.extend(matching_staff_wide);

        if let Some(winner) = ordered.first().copied() {
            let overridden_span_ids = ordered.iter().skip(1).map(|span| span.id).collect();
            Ok(ScopeResolution {
                active_span_id: Some(winner.id),
                active_kind: winner.kind,
                applied_semitone_shift: winner.kind.semitone_shift(),
                overridden_span_ids,
            })
        } else {
            Ok(ScopeResolution {
                active_span_id: None,
                active_kind: OttavaKind::Loco,
                applied_semitone_shift: 0,
                overridden_span_ids: Vec::new(),
            })
        }
    }

    pub fn written_to_sounding_at(
        &self,
        staff_part: PianoStaffPart,
        voice_index: u8,
        tick: u64,
        written_midi: u8,
    ) -> Result<u8, OttavaSpecError> {
        let resolution = self.resolve_scope_at(staff_part, voice_index, tick)?;
        written_to_sounding_midi(written_midi, resolution.active_kind)
    }

    pub fn sounding_to_written_at(
        &self,
        staff_part: PianoStaffPart,
        voice_index: u8,
        tick: u64,
        sounding_midi: u8,
    ) -> Result<u8, OttavaSpecError> {
        let resolution = self.resolve_scope_at(staff_part, voice_index, tick)?;
        sounding_to_written_midi(sounding_midi, resolution.active_kind)
    }

    pub fn layout_segments_for_span(
        &self,
        span_id: u32,
        systems: &[SystemTickBounds],
    ) -> Result<Vec<OttavaLineSegment>, OttavaSpecError> {
        let span = self
            .spans_by_id
            .get(&span_id)
            .ok_or(OttavaSpecError::SpanNotFound(span_id))?;
        build_span_segments(span, systems)
    }

    pub fn layout_all_segments(
        &self,
        systems: &[SystemTickBounds],
    ) -> Result<BTreeMap<u32, Vec<OttavaLineSegment>>, OttavaSpecError> {
        validate_system_bounds(systems)?;
        let mut out: BTreeMap<u32, Vec<OttavaLineSegment>> = BTreeMap::new();
        for (&id, span) in &self.spans_by_id {
            out.insert(id, build_span_segments(span, systems)?);
        }
        Ok(out)
    }
}

pub fn written_to_sounding_midi(written_midi: u8, kind: OttavaKind) -> Result<u8, OttavaSpecError> {
    if written_midi > 127 {
        return Err(OttavaSpecError::WrittenPitchOutOfMidiRange(written_midi));
    }
    let delta = kind.semitone_shift();
    let sounding = i16::from(written_midi) + delta;
    if !(0..=127).contains(&sounding) {
        return Err(OttavaSpecError::TransposedPitchOutOfRange {
            source_midi: written_midi,
            semitone_delta: delta,
            kind,
        });
    }
    Ok(sounding as u8)
}

pub fn sounding_to_written_midi(
    sounding_midi: u8,
    kind: OttavaKind,
) -> Result<u8, OttavaSpecError> {
    if sounding_midi > 127 {
        return Err(OttavaSpecError::SoundingPitchOutOfMidiRange(sounding_midi));
    }
    let delta = -kind.semitone_shift();
    let written = i16::from(sounding_midi) + delta;
    if !(0..=127).contains(&written) {
        return Err(OttavaSpecError::TransposedPitchOutOfRange {
            source_midi: sounding_midi,
            semitone_delta: delta,
            kind,
        });
    }
    Ok(written as u8)
}

fn validate_system_bounds(systems: &[SystemTickBounds]) -> Result<(), OttavaSpecError> {
    if systems.is_empty() {
        return Err(OttavaSpecError::InvalidSystemLayout(String::from(
            "谱行列表不能为空",
        )));
    }
    let mut prev_end: Option<u64> = None;
    let mut seen_indices: BTreeSet<usize> = BTreeSet::new();
    for system in systems {
        if system.start_tick >= system.end_tick {
            return Err(OttavaSpecError::InvalidSystemLayout(format!(
                "谱行 {} 的时间范围非法：起始刻 {} 必须小于结束刻 {}",
                system.system_index, system.start_tick, system.end_tick
            )));
        }
        if !seen_indices.insert(system.system_index) {
            return Err(OttavaSpecError::InvalidSystemLayout(format!(
                "谱行编号重复：{}",
                system.system_index
            )));
        }
        if let Some(end) = prev_end
            && system.start_tick < end
        {
            return Err(OttavaSpecError::InvalidSystemLayout(format!(
                "谱行 {} 起始刻 {} 与上一谱行结束刻 {} 重叠",
                system.system_index, system.start_tick, end
            )));
        }
        prev_end = Some(system.end_tick);
    }
    Ok(())
}

pub fn build_span_segments(
    span: &OttavaSpan,
    systems: &[SystemTickBounds],
) -> Result<Vec<OttavaLineSegment>, OttavaSpecError> {
    span.validate_self()?;
    validate_system_bounds(systems)?;

    let mut overlaps: Vec<(usize, u64, u64)> = Vec::new();
    for system in systems {
        let seg_start = span.start_tick.max(system.start_tick);
        let seg_end = span.end_tick.min(system.end_tick);
        if seg_start < seg_end {
            overlaps.push((system.system_index, seg_start, seg_end));
        }
    }

    if overlaps.is_empty() {
        return Err(OttavaSpecError::InvalidSystemLayout(format!(
            "八度记号区间 {}（{}..{}）未落在任何谱行范围内",
            span.id, span.start_tick, span.end_tick
        )));
    }

    let last_index = overlaps.len().saturating_sub(1);
    let mut segments: Vec<OttavaLineSegment> = Vec::with_capacity(overlaps.len());

    for (idx, (system_index, seg_start, seg_end)) in overlaps.into_iter().enumerate() {
        let is_first = idx == 0;
        let is_last = idx == last_index;
        let is_cautionary = !is_first;
        let label = if is_cautionary {
            span.kind.cautionary_text()
        } else {
            span.kind.display_text()
        };
        let end_hook = if is_last {
            span.kind.end_hook_direction()
        } else {
            EndHookDirection::None
        };
        segments.push(OttavaLineSegment {
            span_id: span.id,
            system_index,
            start_tick: seg_start,
            end_tick: seg_end,
            label,
            is_cautionary,
            placement: span.kind.placement(),
            has_dashed_line: span.kind.requires_dashed_line(),
            end_hook,
        });
    }

    Ok(segments)
}

fn validate_lane_spans(
    lane_spans: &[&OttavaSpan],
    policy: NestingPolicy,
) -> Result<(Vec<(u32, u32)>, Vec<(u32, u32)>), OttavaSpecError> {
    let mut sorted: Vec<&OttavaSpan> = lane_spans.to_vec();
    sorted.sort_by(|a, b| {
        a.start_tick
            .cmp(&b.start_tick)
            .then_with(|| b.end_tick.cmp(&a.end_tick))
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut nested_pairs: Vec<(u32, u32)> = Vec::new();
    let mut loco_cancellations: Vec<(u32, u32)> = Vec::new();

    for i in 0..sorted.len() {
        let outer = sorted[i];
        for inner in sorted.iter().skip(i + 1) {
            if inner.start_tick >= outer.end_tick {
                break;
            }
            if outer.start_tick == inner.start_tick && outer.end_tick == inner.end_tick {
                return Err(OttavaSpecError::IdenticalRangeOverlap {
                    first_id: outer.id,
                    second_id: inner.id,
                    staff_part: outer.staff_part,
                });
            }
            let inner_contained =
                inner.start_tick >= outer.start_tick && inner.end_tick <= outer.end_tick;
            if !inner_contained {
                return Err(OttavaSpecError::CrossingOverlap {
                    first_id: outer.id,
                    second_id: inner.id,
                    staff_part: outer.staff_part,
                });
            }
            match policy {
                NestingPolicy::ForbidAllOverlap => {
                    return Err(OttavaSpecError::DisallowedNesting {
                        outer_id: outer.id,
                        inner_id: inner.id,
                        staff_part: outer.staff_part,
                    });
                }
                NestingPolicy::AllowLocoCancellation => {
                    if inner.kind.is_loco() && !outer.kind.is_loco() {
                        nested_pairs.push((outer.id, inner.id));
                        loco_cancellations.push((outer.id, inner.id));
                    } else {
                        return Err(OttavaSpecError::DisallowedNesting {
                            outer_id: outer.id,
                            inner_id: inner.id,
                            staff_part: outer.staff_part,
                        });
                    }
                }
                NestingPolicy::AllowNestedWithInnermostWins => {
                    nested_pairs.push((outer.id, inner.id));
                    if inner.kind.is_loco() && !outer.kind.is_loco() {
                        loco_cancellations.push((outer.id, inner.id));
                    }
                }
            }
        }
    }

    Ok((nested_pairs, loco_cancellations))
}

#[cfg(test)]
mod tests;
