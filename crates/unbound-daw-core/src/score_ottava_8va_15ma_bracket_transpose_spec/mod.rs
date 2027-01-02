use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaKind {
    OctaveUp8va,
    OctaveDown8vb,
    TwoOctavesUp15ma,
    TwoOctavesDown15mb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BracketPlacement {
    AboveStaff,
    BelowStaff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LineStyle {
    Dashed,
    Solid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StaffClef {
    Treble,
    Bass,
    Alto,
    Tenor,
}

impl OttavaKind {
    pub fn semitone_offset(&self) -> i16 {
        match self {
            Self::OctaveUp8va => 12,
            Self::OctaveDown8vb => -12,
            Self::TwoOctavesUp15ma => 24,
            Self::TwoOctavesDown15mb => -24,
        }
    }

    pub fn diatonic_step_offset(&self) -> i16 {
        match self {
            Self::OctaveUp8va => 7,
            Self::OctaveDown8vb => -7,
            Self::TwoOctavesUp15ma => 14,
            Self::TwoOctavesDown15mb => -14,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::OctaveUp8va => "8va",
            Self::OctaveDown8vb => "8vb",
            Self::TwoOctavesUp15ma => "15ma",
            Self::TwoOctavesDown15mb => "15mb",
        }
    }

    pub fn continuation_label(&self) -> &'static str {
        match self {
            Self::OctaveUp8va => "(8va)",
            Self::OctaveDown8vb => "(8vb)",
            Self::TwoOctavesUp15ma => "(15ma)",
            Self::TwoOctavesDown15mb => "(15mb)",
        }
    }

    pub fn placement(&self) -> BracketPlacement {
        match self {
            Self::OctaveUp8va | Self::TwoOctavesUp15ma => BracketPlacement::AboveStaff,
            Self::OctaveDown8vb | Self::TwoOctavesDown15mb => BracketPlacement::BelowStaff,
        }
    }

    pub fn is_above(&self) -> bool {
        self.placement() == BracketPlacement::AboveStaff
    }

    pub fn is_recommended_for_clef(&self, clef: StaffClef) -> bool {
        match (clef, self) {
            (StaffClef::Treble, Self::OctaveUp8va | Self::TwoOctavesUp15ma) => true,
            (StaffClef::Bass, Self::OctaveDown8vb | Self::TwoOctavesDown15mb) => true,
            (StaffClef::Alto | StaffClef::Tenor, Self::OctaveUp8va | Self::OctaveDown8vb) => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TickSpan {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl TickSpan {
    pub fn new(start_tick: u64, end_tick: u64) -> Result<Self, OttavaError> {
        if start_tick >= end_tick {
            return Err(OttavaError::InvalidTickSpan {
                start_tick,
                end_tick,
            });
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }

    pub fn duration(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn contains_tick(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }

    pub fn overlaps(&self, other: Self) -> bool {
        self.start_tick < other.end_tick && other.start_tick < self.end_tick
    }

    pub fn intersect(&self, other: Self) -> Option<Self> {
        let start_tick = self.start_tick.max(other.start_tick);
        let end_tick = self.end_tick.min(other.end_tick);
        if start_tick < end_tick {
            Some(Self {
                start_tick,
                end_tick,
            })
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemWindow {
    pub system_index: u32,
    pub span: TickSpan,
    pub staff_y_top: f64,
    pub staff_y_bottom: f64,
    pub x_start: f64,
    pub x_end: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OttavaSpan {
    pub id: u64,
    pub staff_id: u32,
    pub voice_id: Option<u32>,
    pub kind: OttavaKind,
    pub span: TickSpan,
    pub show_loco_at_end: bool,
    pub allow_cross_system: bool,
    pub line_style: LineStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchMapping {
    pub sounding_midi: i16,
    pub written_midi: i16,
    pub semitone_shift: i16,
    pub diatonic_shift: i16,
    pub applied_ottava_id: Option<u64>,
    pub applied_kind: Option<OttavaKind>,
    pub out_of_midi_range: bool,
}

impl PitchMapping {
    pub fn written_midi_u8(&self) -> Option<u8> {
        if (0..=127).contains(&self.written_midi) {
            Some(self.written_midi as u8)
        } else {
            None
        }
    }

    pub fn sounding_midi_u8(&self) -> Option<u8> {
        if (0..=127).contains(&self.sounding_midi) {
            Some(self.sounding_midi as u8)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemBracketSegment {
    pub ottava_id: u64,
    pub staff_id: u32,
    pub system_index: u32,
    pub kind: OttavaKind,
    pub span: TickSpan,
    pub is_first_segment: bool,
    pub is_last_segment: bool,
    pub draw_left_label: bool,
    pub use_parenthesized_label: bool,
    pub draw_right_hook: bool,
    pub draw_loco_marker: bool,
    pub x_start: f64,
    pub x_end: f64,
    pub y_anchor: f64,
    pub placement: BracketPlacement,
    pub stack_tier: u32,
    pub line_style: LineStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocoMarker {
    pub ottava_id: u64,
    pub staff_id: u32,
    pub tick: u64,
    pub system_index: u32,
    pub previous_kind: OttavaKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OttavaError {
    InvalidTickSpan {
        start_tick: u64,
        end_tick: u64,
    },
    DuplicateSpanId {
        id: u64,
    },
    ConflictingOverlap {
        existing_id: u64,
        new_id: u64,
        staff_id: u32,
    },
    EmptySystems,
    InvalidSystemGeometry {
        system_index: u32,
    },
    UnorderedOrOverlappingSystems {
        prev_index: u32,
        next_index: u32,
    },
    InvalidLayoutSpacing {
        bracket_gap: f64,
        tier_step: f64,
    },
    CrossSystemDisallowed {
        ottava_id: u64,
    },
    MidiOutOfRange {
        value: i16,
    },
}

impl fmt::Display for OttavaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTickSpan {
                start_tick,
                end_tick,
            } => write!(
                f,
                "移调框时间区间无效：起始 tick {start_tick} 必须小于结束 tick {end_tick}"
            ),
            Self::DuplicateSpanId { id } => {
                write!(f, "移调框编号重复：{id}")
            }
            Self::ConflictingOverlap {
                existing_id,
                new_id,
                staff_id,
            } => write!(
                f,
                "谱表 {staff_id} 上移调框 {new_id} 与既有移调框 {existing_id} 在同声部同方向存在重叠"
            ),
            Self::EmptySystems => write!(f, "谱行窗口列表不能为空"),
            Self::InvalidSystemGeometry { system_index } => {
                write!(f, "谱行 {system_index} 的几何边界无效")
            }
            Self::UnorderedOrOverlappingSystems {
                prev_index,
                next_index,
            } => write!(
                f,
                "谱行 {prev_index} 与谱行 {next_index} 的时间区间未严格递增或存在重叠"
            ),
            Self::InvalidLayoutSpacing {
                bracket_gap,
                tier_step,
            } => write!(
                f,
                "移调框间距参数无效：基础间距 {bracket_gap}，堆叠步进 {tier_step}"
            ),
            Self::CrossSystemDisallowed { ottava_id } => {
                write!(f, "移调框 {ottava_id} 禁止跨行延续，但覆盖了多个谱行")
            }
            Self::MidiOutOfRange { value } => {
                write!(f, "MIDI 音高超出有效范围 0..=127：{value}")
            }
        }
    }
}

impl std::error::Error for OttavaError {}

#[derive(Debug, Default, Clone)]
pub struct OttavaBracketPlanner {
    spans: BTreeMap<u64, OttavaSpan>,
    by_staff: BTreeMap<u32, BTreeSet<u64>>,
}

impl OttavaBracketPlanner {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.spans.len()
    }

    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    pub fn get(&self, id: u64) -> Option<&OttavaSpan> {
        self.spans.get(&id)
    }

    pub fn register_span(&mut self, span: OttavaSpan) -> Result<(), OttavaError> {
        if span.span.start_tick >= span.span.end_tick {
            return Err(OttavaError::InvalidTickSpan {
                start_tick: span.span.start_tick,
                end_tick: span.span.end_tick,
            });
        }
        if self.spans.contains_key(&span.id) {
            return Err(OttavaError::DuplicateSpanId { id: span.id });
        }
        if let Some(ids) = self.by_staff.get(&span.staff_id) {
            for existing_id in ids {
                if let Some(existing) = self.spans.get(existing_id)
                    && existing.voice_id == span.voice_id
                    && existing.kind.placement() == span.kind.placement()
                    && existing.span.overlaps(span.span)
                {
                    return Err(OttavaError::ConflictingOverlap {
                        existing_id: existing.id,
                        new_id: span.id,
                        staff_id: span.staff_id,
                    });
                }
            }
        }
        self.by_staff
            .entry(span.staff_id)
            .or_default()
            .insert(span.id);
        self.spans.insert(span.id, span);
        Ok(())
    }

    pub fn remove_span(&mut self, id: u64) -> Option<OttavaSpan> {
        let removed = self.spans.remove(&id)?;
        if let Some(ids) = self.by_staff.get_mut(&removed.staff_id) {
            ids.remove(&id);
            if ids.is_empty() {
                self.by_staff.remove(&removed.staff_id);
            }
        }
        Some(removed)
    }

    pub fn active_span_at(&self, staff_id: u32, voice_id: u32, tick: u64) -> Option<&OttavaSpan> {
        let ids = self.by_staff.get(&staff_id)?;
        let mut staff_wide: Option<&OttavaSpan> = None;
        for id in ids {
            if let Some(span) = self.spans.get(id)
                && span.span.contains_tick(tick)
            {
                if span.voice_id == Some(voice_id) {
                    return Some(span);
                }
                if span.voice_id.is_none() && staff_wide.is_none() {
                    staff_wide = Some(span);
                }
            }
        }
        staff_wide
    }

    pub fn map_sounding_to_written(
        &self,
        staff_id: u32,
        voice_id: u32,
        tick: u64,
        sounding_midi: u8,
    ) -> Result<PitchMapping, OttavaError> {
        if sounding_midi > 127 {
            return Err(OttavaError::MidiOutOfRange {
                value: i16::from(sounding_midi),
            });
        }
        let sounding = i16::from(sounding_midi);
        let active = self.active_span_at(staff_id, voice_id, tick);
        let (shift, diatonic, applied_id, applied_kind) = match active {
            Some(span) => (
                span.kind.semitone_offset(),
                span.kind.diatonic_step_offset(),
                Some(span.id),
                Some(span.kind),
            ),
            None => (0, 0, None, None),
        };
        let written = sounding - shift;
        let out_of_midi_range = !(0..=127).contains(&written);
        Ok(PitchMapping {
            sounding_midi: sounding,
            written_midi: written,
            semitone_shift: shift,
            diatonic_shift: diatonic,
            applied_ottava_id: applied_id,
            applied_kind,
            out_of_midi_range,
        })
    }

    pub fn map_written_to_sounding(
        &self,
        staff_id: u32,
        voice_id: u32,
        tick: u64,
        written_midi: u8,
    ) -> Result<PitchMapping, OttavaError> {
        if written_midi > 127 {
            return Err(OttavaError::MidiOutOfRange {
                value: i16::from(written_midi),
            });
        }
        let written = i16::from(written_midi);
        let active = self.active_span_at(staff_id, voice_id, tick);
        let (shift, diatonic, applied_id, applied_kind) = match active {
            Some(span) => (
                span.kind.semitone_offset(),
                span.kind.diatonic_step_offset(),
                Some(span.id),
                Some(span.kind),
            ),
            None => (0, 0, None, None),
        };
        let sounding = written + shift;
        let out_of_midi_range = !(0..=127).contains(&sounding);
        Ok(PitchMapping {
            sounding_midi: sounding,
            written_midi: written,
            semitone_shift: shift,
            diatonic_shift: diatonic,
            applied_ottava_id: applied_id,
            applied_kind,
            out_of_midi_range,
        })
    }

    pub fn split_across_systems(
        &self,
        systems: &[SystemWindow],
        staff_id: u32,
        bracket_gap: f64,
        tier_step: f64,
    ) -> Result<(Vec<SystemBracketSegment>, Vec<LocoMarker>), OttavaError> {
        if systems.is_empty() {
            return Err(OttavaError::EmptySystems);
        }
        if !bracket_gap.is_finite()
            || bracket_gap < 0.0
            || !tier_step.is_finite()
            || tier_step <= 0.0
        {
            return Err(OttavaError::InvalidLayoutSpacing {
                bracket_gap,
                tier_step,
            });
        }
        for (idx, sys) in systems.iter().enumerate() {
            if sys.span.start_tick >= sys.span.end_tick
                || !sys.x_start.is_finite()
                || !sys.x_end.is_finite()
                || sys.x_start >= sys.x_end
                || !sys.staff_y_top.is_finite()
                || !sys.staff_y_bottom.is_finite()
                || sys.staff_y_top >= sys.staff_y_bottom
            {
                return Err(OttavaError::InvalidSystemGeometry {
                    system_index: sys.system_index,
                });
            }
            if idx > 0 {
                let prev = systems[idx - 1];
                if sys.span.start_tick < prev.span.end_tick {
                    return Err(OttavaError::UnorderedOrOverlappingSystems {
                        prev_index: prev.system_index,
                        next_index: sys.system_index,
                    });
                }
            }
        }

        let Some(ids) = self.by_staff.get(&staff_id) else {
            return Ok((Vec::new(), Vec::new()));
        };

        let mut segments = Vec::new();
        let mut loco_markers = Vec::new();

        for id in ids {
            let Some(ottava) = self.spans.get(id) else {
                continue;
            };
            let mut hits = Vec::new();
            for sys in systems {
                if let Some(sub) = ottava.span.intersect(sys.span) {
                    hits.push((*sys, sub));
                }
            }
            if hits.is_empty() {
                continue;
            }
            if !ottava.allow_cross_system && hits.len() > 1 {
                return Err(OttavaError::CrossSystemDisallowed {
                    ottava_id: ottava.id,
                });
            }
            let total = hits.len();
            for (pos, (sys, sub)) in hits.into_iter().enumerate() {
                let is_first = pos == 0;
                let is_last = pos + 1 == total;
                let sys_dur = sys.span.duration() as f64;
                let width = sys.x_end - sys.x_start;
                let start_ratio = (sub.start_tick - sys.span.start_tick) as f64 / sys_dur;
                let end_ratio = (sub.end_tick - sys.span.start_tick) as f64 / sys_dur;
                let x_start = sys.x_start + width * start_ratio;
                let x_end = sys.x_start + width * end_ratio;
                let draw_loco = is_last && ottava.show_loco_at_end;
                let placement = ottava.kind.placement();
                let y_anchor = match placement {
                    BracketPlacement::AboveStaff => sys.staff_y_top - bracket_gap,
                    BracketPlacement::BelowStaff => sys.staff_y_bottom + bracket_gap,
                };
                segments.push(SystemBracketSegment {
                    ottava_id: ottava.id,
                    staff_id: ottava.staff_id,
                    system_index: sys.system_index,
                    kind: ottava.kind,
                    span: sub,
                    is_first_segment: is_first,
                    is_last_segment: is_last,
                    draw_left_label: true,
                    use_parenthesized_label: !is_first,
                    draw_right_hook: is_last,
                    draw_loco_marker: draw_loco,
                    x_start,
                    x_end,
                    y_anchor,
                    placement,
                    stack_tier: 0,
                    line_style: ottava.line_style,
                });
                if draw_loco {
                    loco_markers.push(LocoMarker {
                        ottava_id: ottava.id,
                        staff_id: ottava.staff_id,
                        tick: sub.end_tick,
                        system_index: sys.system_index,
                        previous_kind: ottava.kind,
                    });
                }
            }
        }

        segments.sort_by_key(|seg| {
            (
                seg.system_index,
                seg.placement,
                seg.span.start_tick,
                seg.ottava_id,
            )
        });

        let mut tier_ends: BTreeMap<(u32, BracketPlacement), Vec<u64>> = BTreeMap::new();
        for seg in &mut segments {
            let ends = tier_ends
                .entry((seg.system_index, seg.placement))
                .or_default();
            let mut chosen: Option<usize> = None;
            for (tier_idx, end_tick) in ends.iter_mut().enumerate() {
                if *end_tick <= seg.span.start_tick {
                    *end_tick = seg.span.end_tick;
                    chosen = Some(tier_idx);
                    break;
                }
            }
            let tier = match chosen {
                Some(idx) => idx,
                None => {
                    ends.push(seg.span.end_tick);
                    ends.len() - 1
                }
            };
            seg.stack_tier = tier as u32;
            let offset = (tier as f64) * tier_step;
            seg.y_anchor = match seg.placement {
                BracketPlacement::AboveStaff => seg.y_anchor - offset,
                BracketPlacement::BelowStaff => seg.y_anchor + offset,
            };
        }

        Ok((segments, loco_markers))
    }

    pub fn audit_transposition_consistency(
        &self,
        notes: &[(u32, u32, u64, u8)],
    ) -> Result<usize, OttavaError> {
        let mut verified = 0usize;
        for &(staff_id, voice_id, tick, sounding_midi) in notes {
            let forward = self.map_sounding_to_written(staff_id, voice_id, tick, sounding_midi)?;
            if forward.out_of_midi_range {
                return Err(OttavaError::MidiOutOfRange {
                    value: forward.written_midi,
                });
            }
            if let Some(written_u8) = forward.written_midi_u8() {
                let backward =
                    self.map_written_to_sounding(staff_id, voice_id, tick, written_u8)?;
                if backward.sounding_midi != i16::from(sounding_midi) {
                    return Err(OttavaError::MidiOutOfRange {
                        value: backward.sounding_midi,
                    });
                }
                verified += 1;
            }
        }
        Ok(verified)
    }

    pub fn summary_by_kind(&self, staff_id: u32) -> BTreeMap<OttavaKind, usize> {
        let mut counts = BTreeMap::new();
        if let Some(ids) = self.by_staff.get(&staff_id) {
            for id in ids {
                if let Some(span) = self.spans.get(id) {
                    *counts.entry(span.kind).or_insert(0) += 1;
                }
            }
        }
        counts
    }
}

#[cfg(test)]
mod tests;
