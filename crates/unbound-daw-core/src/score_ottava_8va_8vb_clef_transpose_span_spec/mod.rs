use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaKind {
    OttavaAlta,
    OttavaBassa,
    QuindicesimaAlta,
    QuindicesimaBassa,
}

impl OttavaKind {
    pub fn semitone_offset(self) -> i8 {
        match self {
            Self::OttavaAlta => 12,
            Self::OttavaBassa => -12,
            Self::QuindicesimaAlta => 24,
            Self::QuindicesimaBassa => -24,
        }
    }

    pub fn diatonic_step_offset(self) -> i8 {
        match self {
            Self::OttavaAlta => 7,
            Self::OttavaBassa => -7,
            Self::QuindicesimaAlta => 14,
            Self::QuindicesimaBassa => -14,
        }
    }

    pub fn octave_shift(self) -> i8 {
        match self {
            Self::OttavaAlta => 1,
            Self::OttavaBassa => -1,
            Self::QuindicesimaAlta => 2,
            Self::QuindicesimaBassa => -2,
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::OttavaAlta => "8va",
            Self::OttavaBassa => "8vb",
            Self::QuindicesimaAlta => "15ma",
            Self::QuindicesimaBassa => "15mb",
        }
    }

    pub fn is_above_staff(self) -> bool {
        matches!(self, Self::OttavaAlta | Self::QuindicesimaAlta)
    }

    pub fn default_placement(self) -> StaffPlacement {
        if self.is_above_staff() {
            StaffPlacement::Above
        } else {
            StaffPlacement::Below
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StaffPlacement {
    Above,
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LocoTermination {
    ExplicitLoco,
    ImplicitSpanEnd,
    CancelledByNewOttava,
}

impl LocoTermination {
    pub fn label(self) -> &'static str {
        match self {
            Self::ExplicitLoco => "loco",
            Self::ImplicitSpanEnd => "",
            Self::CancelledByNewOttava => "",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScorePosition {
    pub measure: u32,
    pub tick: u32,
}

impl ScorePosition {
    pub fn new(measure: u32, tick: u32) -> Result<Self, OttavaSpanError> {
        if measure == 0 {
            return Err(OttavaSpanError::InvalidMeasureNumber);
        }
        Ok(Self { measure, tick })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OttavaSpanError {
    InvalidMeasureNumber,
    InvalidSpanRange {
        start: ScorePosition,
        end: ScorePosition,
    },
    DuplicateSpanId {
        id: u64,
    },
    SpanNotFound {
        id: u64,
    },
    OverlappingActiveSpan {
        staff_id: u16,
        voice_id: u8,
        existing_id: u64,
        new_id: u64,
    },
    InvalidTicksPerMeasure,
    InvalidTick {
        measure: u32,
        tick: u32,
        ticks_per_measure: u32,
    },
    MissingMeasureSlice {
        measure: u32,
    },
    InvalidPitchResult {
        written_midi: u8,
        offset: i16,
    },
    NonMonotonicMeasures {
        prev_measure: u32,
        next_measure: u32,
    },
}

impl fmt::Display for OttavaSpanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMeasureNumber => write!(f, "小节号必须从 1 开始"),
            Self::InvalidSpanRange { start, end } => write!(
                f,
                "八度记号区间非法：起始 ({}:{}) 必须早于结束 ({}:{})",
                start.measure, start.tick, end.measure, end.tick
            ),
            Self::DuplicateSpanId { id } => write!(f, "八度记号编号重复：{id}"),
            Self::SpanNotFound { id } => write!(f, "未找到八度记号编号：{id}"),
            Self::OverlappingActiveSpan {
                staff_id,
                voice_id,
                existing_id,
                new_id,
            } => write!(
                f,
                "谱表 {staff_id} 声部 {voice_id} 上八度记号 {new_id} 与既有记号 {existing_id} 区间重叠"
            ),
            Self::InvalidTicksPerMeasure => write!(f, "每小节 tick 数必须大于 0"),
            Self::InvalidTick {
                measure,
                tick,
                ticks_per_measure,
            } => write!(
                f,
                "小节 {measure} 的 tick 值 {tick} 超出每小节上限 {ticks_per_measure}"
            ),
            Self::MissingMeasureSlice { measure } => {
                write!(f, "缺少小节 {measure} 的系统排版切片")
            }
            Self::InvalidPitchResult {
                written_midi,
                offset,
            } => write!(
                f,
                "记谱音高 {written_midi} 叠加偏移 {offset} 后超出 MIDI 有效范围 0..=127"
            ),
            Self::NonMonotonicMeasures {
                prev_measure,
                next_measure,
            } => write!(
                f,
                "小节切片序列未严格递增：小节 {prev_measure} 后出现小节 {next_measure}"
            ),
        }
    }
}

impl std::error::Error for OttavaSpanError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OttavaSpan {
    pub id: u64,
    pub staff_id: u16,
    pub voice_id: u8,
    pub kind: OttavaKind,
    pub start: ScorePosition,
    pub end: ScorePosition,
    pub placement: StaffPlacement,
    pub termination: LocoTermination,
    pub show_dashed_line: bool,
    pub show_end_hook: bool,
    pub parenthesized_on_continuation: bool,
}

impl OttavaSpan {
    pub fn new(
        id: u64,
        staff_id: u16,
        voice_id: u8,
        kind: OttavaKind,
        start: ScorePosition,
        end: ScorePosition,
    ) -> Result<Self, OttavaSpanError> {
        if start.measure == 0 || end.measure == 0 {
            return Err(OttavaSpanError::InvalidMeasureNumber);
        }
        if start >= end {
            return Err(OttavaSpanError::InvalidSpanRange { start, end });
        }
        Ok(Self {
            id,
            staff_id,
            voice_id,
            kind,
            start,
            end,
            placement: kind.default_placement(),
            termination: LocoTermination::ImplicitSpanEnd,
            show_dashed_line: true,
            show_end_hook: true,
            parenthesized_on_continuation: true,
        })
    }

    pub fn contains_position(&self, pos: ScorePosition) -> bool {
        pos >= self.start && pos < self.end
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.start < other.end && other.start < self.end
    }

    pub fn crosses_measure_boundary(&self) -> bool {
        self.end.measure > self.start.measure && self.end.tick > 0
            || self.end.measure > self.start.measure.saturating_add(1)
    }

    pub fn spanned_measures(&self) -> BTreeSet<u32> {
        let mut measures = BTreeSet::new();
        let last_measure = if self.end.tick == 0 && self.end.measure > self.start.measure {
            self.end.measure - 1
        } else {
            self.end.measure
        };
        let mut m = self.start.measure;
        while m <= last_measure {
            measures.insert(m);
            match m.checked_add(1) {
                Some(next) => m = next,
                None => break,
            }
        }
        measures
    }

    pub fn apply_midi_pitch(&self, written_midi: u8) -> Result<u8, OttavaSpanError> {
        let offset = i16::from(self.kind.semitone_offset());
        apply_checked_offset(written_midi, offset)
    }

    pub fn apply_diatonic_step(&self, written_step: i32) -> i32 {
        written_step.saturating_add(i32::from(self.kind.diatonic_step_offset()))
    }

    pub fn display_label(&self, is_continuation: bool) -> String {
        if is_continuation && self.parenthesized_on_continuation {
            format!("({})", self.kind.symbol())
        } else {
            self.kind.symbol().to_string()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeasureSlice {
    pub measure: u32,
    pub system_index: u32,
    pub ticks_per_measure: u32,
}

impl MeasureSlice {
    pub fn new(
        measure: u32,
        system_index: u32,
        ticks_per_measure: u32,
    ) -> Result<Self, OttavaSpanError> {
        if measure == 0 {
            return Err(OttavaSpanError::InvalidMeasureNumber);
        }
        if ticks_per_measure == 0 {
            return Err(OttavaSpanError::InvalidTicksPerMeasure);
        }
        Ok(Self {
            measure,
            system_index,
            ticks_per_measure,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContinuationSegment {
    pub span_id: u64,
    pub kind: OttavaKind,
    pub system_index: u32,
    pub start_measure: u32,
    pub end_measure: u32,
    pub start_tick: u32,
    pub end_tick: u32,
    pub is_first_segment: bool,
    pub is_last_segment: bool,
    pub placement: StaffPlacement,
    pub label: String,
    pub parenthesized_label: bool,
    pub draw_left_bracket: bool,
    pub draw_dashed_line: bool,
    pub draw_end_hook: bool,
    pub termination: Option<LocoTermination>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClefTransposeContext {
    pub staff_id: u16,
    pub clef_octave_change: i8,
    pub instrument_transpose_semitones: i8,
}

impl ClefTransposeContext {
    pub fn new(staff_id: u16, clef_octave_change: i8, instrument_transpose_semitones: i8) -> Self {
        Self {
            staff_id,
            clef_octave_change,
            instrument_transpose_semitones,
        }
    }

    pub fn clef_semitone_offset(&self) -> i16 {
        i16::from(self.clef_octave_change).saturating_mul(12)
    }

    pub fn effective_midi_pitch(
        &self,
        written_midi: u8,
        ottava_offset: i8,
    ) -> Result<u8, OttavaSpanError> {
        let total = self
            .clef_semitone_offset()
            .saturating_add(i16::from(self.instrument_transpose_semitones))
            .saturating_add(i16::from(ottava_offset));
        apply_checked_offset(written_midi, total)
    }

    pub fn written_midi_from_sounding(
        &self,
        sounding_midi: u8,
        ottava_offset: i8,
    ) -> Result<u8, OttavaSpanError> {
        let total = self
            .clef_semitone_offset()
            .saturating_add(i16::from(self.instrument_transpose_semitones))
            .saturating_add(i16::from(ottava_offset));
        apply_checked_offset(sounding_midi, total.saturating_neg())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedNotePitch {
    pub written_midi: u8,
    pub ottava_offset: i8,
    pub clef_octave_offset: i8,
    pub instrument_transpose_offset: i8,
    pub sounding_midi: u8,
    pub active_span_id: Option<u64>,
    pub active_kind: Option<OttavaKind>,
}

#[derive(Debug, Default, Clone)]
pub struct OttavaSpanEngine {
    spans: BTreeMap<u64, OttavaSpan>,
    by_staff_voice: BTreeMap<(u16, u8), BTreeSet<u64>>,
}

impl OttavaSpanEngine {
    pub fn new() -> Self {
        Self {
            spans: BTreeMap::new(),
            by_staff_voice: BTreeMap::new(),
        }
    }

    pub fn total_spans(&self) -> usize {
        self.spans.len()
    }

    pub fn get_span(&self, id: u64) -> Option<&OttavaSpan> {
        self.spans.get(&id)
    }

    pub fn insert_span(&mut self, span: OttavaSpan) -> Result<(), OttavaSpanError> {
        if span.start.measure == 0 || span.end.measure == 0 {
            return Err(OttavaSpanError::InvalidMeasureNumber);
        }
        if span.start >= span.end {
            return Err(OttavaSpanError::InvalidSpanRange {
                start: span.start,
                end: span.end,
            });
        }
        if self.spans.contains_key(&span.id) {
            return Err(OttavaSpanError::DuplicateSpanId { id: span.id });
        }
        let key = (span.staff_id, span.voice_id);
        if let Some(ids) = self.by_staff_voice.get(&key) {
            for existing_id in ids {
                if let Some(existing) = self.spans.get(existing_id) {
                    if existing.overlaps(&span) {
                        return Err(OttavaSpanError::OverlappingActiveSpan {
                            staff_id: span.staff_id,
                            voice_id: span.voice_id,
                            existing_id: existing.id,
                            new_id: span.id,
                        });
                    }
                }
            }
        }
        let id = span.id;
        self.spans.insert(id, span);
        self.by_staff_voice.entry(key).or_default().insert(id);
        Ok(())
    }

    pub fn insert_with_cancel(&mut self, span: OttavaSpan) -> Result<Vec<u64>, OttavaSpanError> {
        if span.start.measure == 0 || span.end.measure == 0 {
            return Err(OttavaSpanError::InvalidMeasureNumber);
        }
        if span.start >= span.end {
            return Err(OttavaSpanError::InvalidSpanRange {
                start: span.start,
                end: span.end,
            });
        }
        if self.spans.contains_key(&span.id) {
            return Err(OttavaSpanError::DuplicateSpanId { id: span.id });
        }
        let key = (span.staff_id, span.voice_id);
        let mut affected = Vec::new();
        let mut to_remove = Vec::new();
        let mut to_truncate = Vec::new();
        if let Some(ids) = self.by_staff_voice.get(&key) {
            for existing_id in ids {
                if let Some(existing) = self.spans.get(existing_id) {
                    if existing.overlaps(&span) {
                        affected.push(*existing_id);
                        if existing.start < span.start {
                            to_truncate.push(*existing_id);
                        } else {
                            to_remove.push(*existing_id);
                        }
                    }
                }
            }
        }
        for existing_id in to_truncate {
            if let Some(existing) = self.spans.get_mut(&existing_id) {
                existing.end = span.start;
                existing.termination = LocoTermination::CancelledByNewOttava;
                existing.show_end_hook = false;
            }
        }
        for existing_id in to_remove {
            self.spans.remove(&existing_id);
            if let Some(ids) = self.by_staff_voice.get_mut(&key) {
                ids.remove(&existing_id);
            }
        }
        let id = span.id;
        self.spans.insert(id, span);
        self.by_staff_voice.entry(key).or_default().insert(id);
        Ok(affected)
    }

    pub fn remove_span(&mut self, id: u64) -> Result<OttavaSpan, OttavaSpanError> {
        let span = self
            .spans
            .remove(&id)
            .ok_or(OttavaSpanError::SpanNotFound { id })?;
        let key = (span.staff_id, span.voice_id);
        if let Some(ids) = self.by_staff_voice.get_mut(&key) {
            ids.remove(&id);
            if ids.is_empty() {
                self.by_staff_voice.remove(&key);
            }
        }
        Ok(span)
    }

    pub fn active_span_at(
        &self,
        staff_id: u16,
        voice_id: u8,
        pos: ScorePosition,
    ) -> Option<&OttavaSpan> {
        let ids = self.by_staff_voice.get(&(staff_id, voice_id))?;
        for id in ids {
            if let Some(span) = self.spans.get(id) {
                if span.contains_position(pos) {
                    return Some(span);
                }
            }
        }
        None
    }

    pub fn resolve_pitch(
        &self,
        staff_id: u16,
        voice_id: u8,
        pos: ScorePosition,
        written_midi: u8,
        clef_ctx: Option<&ClefTransposeContext>,
    ) -> Result<ResolvedNotePitch, OttavaSpanError> {
        let active = self.active_span_at(staff_id, voice_id, pos);
        let ottava_offset = active.map_or(0, |s| s.kind.semitone_offset());
        let (clef_offset_i16, inst_transpose) = match clef_ctx {
            Some(ctx) if ctx.staff_id == staff_id => (
                ctx.clef_semitone_offset(),
                ctx.instrument_transpose_semitones,
            ),
            _ => (0, 0),
        };
        let total = i16::from(ottava_offset)
            .saturating_add(clef_offset_i16)
            .saturating_add(i16::from(inst_transpose));
        let sounding_midi = apply_checked_offset(written_midi, total)?;
        let clef_octave_offset = match clef_ctx {
            Some(ctx) if ctx.staff_id == staff_id => ctx.clef_octave_change.saturating_mul(12),
            _ => 0,
        };
        Ok(ResolvedNotePitch {
            written_midi,
            ottava_offset,
            clef_octave_offset,
            instrument_transpose_offset: inst_transpose,
            sounding_midi,
            active_span_id: active.map(|s| s.id),
            active_kind: active.map(|s| s.kind),
        })
    }

    pub fn split_span_into_segments(
        &self,
        span_id: u64,
        measures: &[MeasureSlice],
    ) -> Result<Vec<ContinuationSegment>, OttavaSpanError> {
        let span = self
            .spans
            .get(&span_id)
            .ok_or(OttavaSpanError::SpanNotFound { id: span_id })?;
        let slice_map = validate_and_index_measures(measures)?;

        let spanned = span.spanned_measures();
        let mut system_groups: BTreeMap<u32, Vec<&MeasureSlice>> = BTreeMap::new();
        for measure_num in &spanned {
            let slice = slice_map
                .get(measure_num)
                .ok_or(OttavaSpanError::MissingMeasureSlice {
                    measure: *measure_num,
                })?;
            if *measure_num == span.start.measure && span.start.tick >= slice.ticks_per_measure {
                return Err(OttavaSpanError::InvalidTick {
                    measure: *measure_num,
                    tick: span.start.tick,
                    ticks_per_measure: slice.ticks_per_measure,
                });
            }
            if *measure_num == span.end.measure && span.end.tick > slice.ticks_per_measure {
                return Err(OttavaSpanError::InvalidTick {
                    measure: *measure_num,
                    tick: span.end.tick,
                    ticks_per_measure: slice.ticks_per_measure,
                });
            }
            system_groups
                .entry(slice.system_index)
                .or_default()
                .push(*slice);
        }

        let group_count = system_groups.len();
        let mut segments = Vec::with_capacity(group_count);
        for (idx, (system_index, group)) in system_groups.into_iter().enumerate() {
            let Some(first_slice) = group.first() else {
                continue;
            };
            let Some(last_slice) = group.last() else {
                continue;
            };
            let is_first = idx == 0;
            let is_last = idx + 1 == group_count;
            let start_tick = if is_first { span.start.tick } else { 0 };
            let end_tick = if is_last && span.end.measure == last_slice.measure {
                span.end.tick
            } else {
                last_slice.ticks_per_measure
            };
            let is_continuation = !is_first;
            segments.push(ContinuationSegment {
                span_id: span.id,
                kind: span.kind,
                system_index,
                start_measure: first_slice.measure,
                end_measure: last_slice.measure,
                start_tick,
                end_tick,
                is_first_segment: is_first,
                is_last_segment: is_last,
                placement: span.placement,
                label: span.display_label(is_continuation),
                parenthesized_label: is_continuation && span.parenthesized_on_continuation,
                draw_left_bracket: is_first,
                draw_dashed_line: span.show_dashed_line,
                draw_end_hook: is_last && span.show_end_hook,
                termination: if is_last {
                    Some(span.termination)
                } else {
                    None
                },
            });
        }
        Ok(segments)
    }

    pub fn collect_system_segments(
        &self,
        staff_id: u16,
        voice_id: u8,
        system_index: u32,
        measures: &[MeasureSlice],
    ) -> Result<Vec<ContinuationSegment>, OttavaSpanError> {
        let mut out = Vec::new();
        let Some(ids) = self.by_staff_voice.get(&(staff_id, voice_id)) else {
            return Ok(out);
        };
        for id in ids {
            let segs = self.split_span_into_segments(*id, measures)?;
            for seg in segs {
                if seg.system_index == system_index {
                    out.push(seg);
                }
            }
        }
        out.sort_by_key(|s| (s.start_measure, s.start_tick, s.span_id));
        Ok(out)
    }
}

fn validate_and_index_measures(
    measures: &[MeasureSlice],
) -> Result<BTreeMap<u32, &MeasureSlice>, OttavaSpanError> {
    let mut map = BTreeMap::new();
    let mut prev: Option<u32> = None;
    for slice in measures {
        if slice.measure == 0 {
            return Err(OttavaSpanError::InvalidMeasureNumber);
        }
        if slice.ticks_per_measure == 0 {
            return Err(OttavaSpanError::InvalidTicksPerMeasure);
        }
        if let Some(p) = prev {
            if slice.measure <= p {
                return Err(OttavaSpanError::NonMonotonicMeasures {
                    prev_measure: p,
                    next_measure: slice.measure,
                });
            }
        }
        prev = Some(slice.measure);
        map.insert(slice.measure, slice);
    }
    Ok(map)
}

fn apply_checked_offset(written_midi: u8, offset: i16) -> Result<u8, OttavaSpanError> {
    if written_midi > 127 {
        return Err(OttavaSpanError::InvalidPitchResult {
            written_midi,
            offset,
        });
    }
    let candidate = i16::from(written_midi).saturating_add(offset);
    if !(0..=127).contains(&candidate) {
        return Err(OttavaSpanError::InvalidPitchResult {
            written_midi,
            offset,
        });
    }
    Ok(candidate as u8)
}

#[cfg(test)]
mod tests;
