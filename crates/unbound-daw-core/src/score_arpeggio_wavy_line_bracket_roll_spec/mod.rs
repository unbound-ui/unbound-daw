use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArpeggioDirection {
    Upward,
    Downward,
    NonArpeggiated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArpeggioGlyphKind {
    WavyLinePlain,
    WavyLineUpArrow,
    WavyLineDownArrow,
    SquareBracket,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossStaffSpanMode {
    SingleStaff,
    CrossStaffContinuous,
    CrossStaffSplit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OffsetTimingAnchor {
    OnBeatFirstNote,
    BeforeBeatFinishOnBeat,
    CenteredAroundBeat,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NotePitchEntry {
    pub note_id: u32,
    pub staff_index: u16,
    pub voice_index: u16,
    pub midi_pitch: u8,
    pub diatonic_step: i16,
    pub staff_y_sp: f64,
    pub notehead_left_x_sp: f64,
    pub beat_pos: f64,
    pub base_duration_beats: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArpeggioRollSpec {
    pub roll_id: u32,
    pub direction: ArpeggioDirection,
    pub cross_staff_mode: CrossStaffSpanMode,
    pub timing_anchor: OffsetTimingAnchor,
    pub total_spread_beats: f64,
    pub min_note_step_beats: f64,
    pub max_spread_ratio: f64,
    pub wavy_amplitude_sp: f64,
    pub wavy_half_period_sp: f64,
    pub arrow_head_height_sp: f64,
    pub bracket_hook_len_sp: f64,
    pub left_clearance_sp: f64,
    pub vertical_padding_top_sp: f64,
    pub vertical_padding_bottom_sp: f64,
    pub staff_gap_sp: f64,
    pub min_cross_staff_span_sp: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WavySegment {
    pub staff_index: u16,
    pub x_sp: f64,
    pub y_start_sp: f64,
    pub y_end_sp: f64,
    pub cycle_count: u32,
    pub arrow_at_top: bool,
    pub arrow_at_bottom: bool,
    pub is_bracket: bool,
    pub bracket_hook_len_sp: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NoteOffsetResult {
    pub note_id: u32,
    pub staff_index: u16,
    pub midi_pitch: u8,
    pub order_index: usize,
    pub onset_offset_beats: f64,
    pub playback_onset_beats: f64,
    pub playback_duration_beats: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArpeggioRollPlan {
    pub roll_id: u32,
    pub glyph: ArpeggioGlyphKind,
    pub direction: ArpeggioDirection,
    pub cross_staff_mode: CrossStaffSpanMode,
    pub staff_indices: BTreeSet<u16>,
    pub staff_note_counts: BTreeMap<u16, usize>,
    pub wavy_segments: Vec<WavySegment>,
    pub note_offsets: Vec<NoteOffsetResult>,
    pub anchor_x_sp: f64,
    pub top_y_sp: f64,
    pub bottom_y_sp: f64,
    pub effective_spread_beats: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArpeggioBatchPlan {
    pub plans: Vec<ArpeggioRollPlan>,
    pub covered_staff_indices: BTreeSet<u16>,
    pub roll_count_by_staff: BTreeMap<u16, usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ArpeggioRollError {
    EmptyNoteList,
    DuplicateNoteId {
        note_id: u32,
    },
    InvalidSpecParameter {
        field: &'static str,
        detail: &'static str,
    },
    InvalidNoteGeometry {
        note_id: u32,
        field: &'static str,
    },
    PitchOutOfRange {
        note_id: u32,
        midi_pitch: u8,
    },
    InsufficientDurationForSpread {
        note_id: u32,
        base_duration_beats: f64,
        offset_beats: f64,
    },
    NonContinuousCrossStaffGap {
        from_staff: u16,
        to_staff: u16,
    },
    BeatMismatch {
        expected_beat: f64,
        actual_beat: f64,
        note_id: u32,
    },
    DuplicateRollId {
        roll_id: u32,
    },
    OverlappingNoteMembership {
        note_id: u32,
        first_roll_id: u32,
        second_roll_id: u32,
    },
    SingleStaffModeWithMultipleStaves {
        staff_count: usize,
    },
}

impl fmt::Display for ArpeggioRollError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNoteList => write!(f, "琶音音符列表不能为空"),
            Self::DuplicateNoteId { note_id } => {
                write!(f, "存在重复的音符标识：{note_id}")
            }
            Self::InvalidSpecParameter { field, detail } => {
                write!(f, "琶音规范参数无效（{field}）：{detail}")
            }
            Self::InvalidNoteGeometry { note_id, field } => {
                write!(f, "音符 {note_id} 的几何字段 {field} 不是有限合法数值")
            }
            Self::PitchOutOfRange {
                note_id,
                midi_pitch,
            } => {
                write!(
                    f,
                    "音符 {note_id} 的 MIDI 音高 {midi_pitch} 超出 0..=127 范围"
                )
            }
            Self::InsufficientDurationForSpread {
                note_id,
                base_duration_beats,
                offset_beats,
            } => {
                write!(
                    f,
                    "音符 {note_id} 基础时值 {base_duration_beats:.4} 拍不足以容纳偏移 {offset_beats:.4} 拍"
                )
            }
            Self::NonContinuousCrossStaffGap {
                from_staff,
                to_staff,
            } => {
                write!(
                    f,
                    "跨谱表贯通琶音存在断裂：谱表 {from_staff} 与谱表 {to_staff} 之间不连续"
                )
            }
            Self::BeatMismatch {
                expected_beat,
                actual_beat,
                note_id,
            } => {
                write!(
                    f,
                    "音符 {note_id} 的拍点 {actual_beat:.4} 与基准拍点 {expected_beat:.4} 不一致"
                )
            }
            Self::DuplicateRollId { roll_id } => {
                write!(f, "批次中存在重复的琶音标识：{roll_id}")
            }
            Self::OverlappingNoteMembership {
                note_id,
                first_roll_id,
                second_roll_id,
            } => {
                write!(
                    f,
                    "音符 {note_id} 同时被琶音 {first_roll_id} 与 {second_roll_id} 引用"
                )
            }
            Self::SingleStaffModeWithMultipleStaves { staff_count } => {
                write!(
                    f,
                    "单谱表模式不允许包含多个谱表，当前谱表数量：{staff_count}"
                )
            }
        }
    }
}

impl std::error::Error for ArpeggioRollError {}

pub fn default_arpeggio_roll_spec(roll_id: u32) -> ArpeggioRollSpec {
    ArpeggioRollSpec {
        roll_id,
        direction: ArpeggioDirection::Upward,
        cross_staff_mode: CrossStaffSpanMode::SingleStaff,
        timing_anchor: OffsetTimingAnchor::OnBeatFirstNote,
        total_spread_beats: 0.25,
        min_note_step_beats: 0.03125,
        max_spread_ratio: 0.75,
        wavy_amplitude_sp: 0.45,
        wavy_half_period_sp: 0.5,
        arrow_head_height_sp: 0.9,
        bracket_hook_len_sp: 0.65,
        left_clearance_sp: 0.55,
        vertical_padding_top_sp: 0.5,
        vertical_padding_bottom_sp: 0.5,
        staff_gap_sp: 6.0,
        min_cross_staff_span_sp: 4.0,
    }
}

pub fn resolve_glyph_kind(
    direction: ArpeggioDirection,
    show_explicit_up_arrow: bool,
) -> ArpeggioGlyphKind {
    match direction {
        ArpeggioDirection::Upward => {
            if show_explicit_up_arrow {
                ArpeggioGlyphKind::WavyLineUpArrow
            } else {
                ArpeggioGlyphKind::WavyLinePlain
            }
        }
        ArpeggioDirection::Downward => ArpeggioGlyphKind::WavyLineDownArrow,
        ArpeggioDirection::NonArpeggiated => ArpeggioGlyphKind::SquareBracket,
    }
}

pub fn validate_arpeggio_spec(spec: &ArpeggioRollSpec) -> Result<(), ArpeggioRollError> {
    if !spec.total_spread_beats.is_finite() || spec.total_spread_beats <= 0.0 {
        return Err(ArpeggioRollError::InvalidSpecParameter {
            field: "total_spread_beats",
            detail: "必须为大于 0 的有限浮点数",
        });
    }
    if !spec.min_note_step_beats.is_finite() || spec.min_note_step_beats <= 0.0 {
        return Err(ArpeggioRollError::InvalidSpecParameter {
            field: "min_note_step_beats",
            detail: "必须为大于 0 的有限浮点数",
        });
    }
    if !spec.max_spread_ratio.is_finite()
        || spec.max_spread_ratio <= 0.0
        || spec.max_spread_ratio > 0.95
    {
        return Err(ArpeggioRollError::InvalidSpecParameter {
            field: "max_spread_ratio",
            detail: "必须位于 (0.0, 0.95] 区间内",
        });
    }
    if !spec.wavy_amplitude_sp.is_finite() || spec.wavy_amplitude_sp <= 0.0 {
        return Err(ArpeggioRollError::InvalidSpecParameter {
            field: "wavy_amplitude_sp",
            detail: "必须为大于 0 的有限浮点数",
        });
    }
    if !spec.wavy_half_period_sp.is_finite() || spec.wavy_half_period_sp <= 0.0 {
        return Err(ArpeggioRollError::InvalidSpecParameter {
            field: "wavy_half_period_sp",
            detail: "必须为大于 0 的有限浮点数",
        });
    }
    if !spec.arrow_head_height_sp.is_finite() || spec.arrow_head_height_sp <= 0.0 {
        return Err(ArpeggioRollError::InvalidSpecParameter {
            field: "arrow_head_height_sp",
            detail: "必须为大于 0 的有限浮点数",
        });
    }
    if !spec.bracket_hook_len_sp.is_finite() || spec.bracket_hook_len_sp <= 0.0 {
        return Err(ArpeggioRollError::InvalidSpecParameter {
            field: "bracket_hook_len_sp",
            detail: "必须为大于 0 的有限浮点数",
        });
    }
    if !spec.left_clearance_sp.is_finite() || spec.left_clearance_sp < 0.0 {
        return Err(ArpeggioRollError::InvalidSpecParameter {
            field: "left_clearance_sp",
            detail: "必须为非负有限浮点数",
        });
    }
    if !spec.vertical_padding_top_sp.is_finite() || spec.vertical_padding_top_sp < 0.0 {
        return Err(ArpeggioRollError::InvalidSpecParameter {
            field: "vertical_padding_top_sp",
            detail: "必须为非负有限浮点数",
        });
    }
    if !spec.vertical_padding_bottom_sp.is_finite() || spec.vertical_padding_bottom_sp < 0.0 {
        return Err(ArpeggioRollError::InvalidSpecParameter {
            field: "vertical_padding_bottom_sp",
            detail: "必须为非负有限浮点数",
        });
    }
    if !spec.staff_gap_sp.is_finite() || spec.staff_gap_sp < 0.0 {
        return Err(ArpeggioRollError::InvalidSpecParameter {
            field: "staff_gap_sp",
            detail: "必须为非负有限浮点数",
        });
    }
    if !spec.min_cross_staff_span_sp.is_finite() || spec.min_cross_staff_span_sp <= 0.0 {
        return Err(ArpeggioRollError::InvalidSpecParameter {
            field: "min_cross_staff_span_sp",
            detail: "必须为大于 0 的有限浮点数",
        });
    }
    Ok(())
}

pub fn validate_note_entries(notes: &[NotePitchEntry]) -> Result<(), ArpeggioRollError> {
    if notes.is_empty() {
        return Err(ArpeggioRollError::EmptyNoteList);
    }
    let mut seen_ids = BTreeSet::new();
    let expected_beat = notes[0].beat_pos;
    if !expected_beat.is_finite() || expected_beat < 0.0 {
        return Err(ArpeggioRollError::InvalidNoteGeometry {
            note_id: notes[0].note_id,
            field: "beat_pos",
        });
    }
    for note in notes {
        if !seen_ids.insert(note.note_id) {
            return Err(ArpeggioRollError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        if note.midi_pitch > 127 {
            return Err(ArpeggioRollError::PitchOutOfRange {
                note_id: note.note_id,
                midi_pitch: note.midi_pitch,
            });
        }
        if !note.staff_y_sp.is_finite() {
            return Err(ArpeggioRollError::InvalidNoteGeometry {
                note_id: note.note_id,
                field: "staff_y_sp",
            });
        }
        if !note.notehead_left_x_sp.is_finite() {
            return Err(ArpeggioRollError::InvalidNoteGeometry {
                note_id: note.note_id,
                field: "notehead_left_x_sp",
            });
        }
        if !note.beat_pos.is_finite() || note.beat_pos < 0.0 {
            return Err(ArpeggioRollError::InvalidNoteGeometry {
                note_id: note.note_id,
                field: "beat_pos",
            });
        }
        if (note.beat_pos - expected_beat).abs() > 1e-6 {
            return Err(ArpeggioRollError::BeatMismatch {
                expected_beat,
                actual_beat: note.beat_pos,
                note_id: note.note_id,
            });
        }
        if !note.base_duration_beats.is_finite() || note.base_duration_beats <= 0.0 {
            return Err(ArpeggioRollError::InvalidNoteGeometry {
                note_id: note.note_id,
                field: "base_duration_beats",
            });
        }
    }
    Ok(())
}

pub fn sort_notes_for_direction(
    notes: &[NotePitchEntry],
    direction: ArpeggioDirection,
) -> Vec<NotePitchEntry> {
    let mut ordered = notes.to_vec();
    match direction {
        ArpeggioDirection::Upward | ArpeggioDirection::NonArpeggiated => {
            ordered.sort_by(|a, b| {
                a.midi_pitch
                    .cmp(&b.midi_pitch)
                    .then_with(|| b.staff_index.cmp(&a.staff_index))
                    .then_with(|| a.diatonic_step.cmp(&b.diatonic_step))
                    .then_with(|| a.note_id.cmp(&b.note_id))
            });
        }
        ArpeggioDirection::Downward => {
            ordered.sort_by(|a, b| {
                b.midi_pitch
                    .cmp(&a.midi_pitch)
                    .then_with(|| a.staff_index.cmp(&b.staff_index))
                    .then_with(|| b.diatonic_step.cmp(&a.diatonic_step))
                    .then_with(|| a.note_id.cmp(&b.note_id))
            });
        }
    }
    ordered
}

pub fn compute_effective_spread(
    spec: &ArpeggioRollSpec,
    notes: &[NotePitchEntry],
) -> Result<f64, ArpeggioRollError> {
    if notes.is_empty() {
        return Err(ArpeggioRollError::EmptyNoteList);
    }
    if spec.direction == ArpeggioDirection::NonArpeggiated || notes.len() == 1 {
        return Ok(0.0);
    }
    let mut min_duration = f64::INFINITY;
    for note in notes {
        if note.base_duration_beats < min_duration {
            min_duration = note.base_duration_beats;
        }
    }
    let max_allowed = min_duration * spec.max_spread_ratio;
    let clamped = spec.total_spread_beats.min(max_allowed);
    let min_required_total = spec.min_note_step_beats * ((notes.len() - 1) as f64);
    let effective = if max_allowed < min_required_total {
        max_allowed
    } else {
        clamped.max(min_required_total)
    };
    Ok(effective)
}

pub fn compute_note_offsets(
    spec: &ArpeggioRollSpec,
    ordered_notes: &[NotePitchEntry],
    effective_spread: f64,
) -> Result<Vec<NoteOffsetResult>, ArpeggioRollError> {
    if ordered_notes.is_empty() {
        return Err(ArpeggioRollError::EmptyNoteList);
    }
    let count = ordered_notes.len();
    let step = if count <= 1 || spec.direction == ArpeggioDirection::NonArpeggiated {
        0.0
    } else {
        effective_spread / ((count - 1) as f64)
    };
    let anchor_shift = match spec.timing_anchor {
        OffsetTimingAnchor::OnBeatFirstNote => 0.0,
        OffsetTimingAnchor::BeforeBeatFinishOnBeat => -effective_spread,
        OffsetTimingAnchor::CenteredAroundBeat => -effective_spread * 0.5,
    };

    let mut results = Vec::with_capacity(count);
    for (idx, note) in ordered_notes.iter().enumerate() {
        let onset_offset = if spec.direction == ArpeggioDirection::NonArpeggiated || count == 1 {
            0.0
        } else {
            (idx as f64) * step + anchor_shift
        };
        let duration_trim = if onset_offset > 0.0 {
            onset_offset
        } else {
            0.0
        };
        if note.base_duration_beats <= duration_trim {
            return Err(ArpeggioRollError::InsufficientDurationForSpread {
                note_id: note.note_id,
                base_duration_beats: note.base_duration_beats,
                offset_beats: onset_offset,
            });
        }
        let playback_onset = note.beat_pos + onset_offset;
        let playback_duration = note.base_duration_beats - duration_trim;
        results.push(NoteOffsetResult {
            note_id: note.note_id,
            staff_index: note.staff_index,
            midi_pitch: note.midi_pitch,
            order_index: idx,
            onset_offset_beats: onset_offset,
            playback_onset_beats: playback_onset,
            playback_duration_beats: playback_duration,
        });
    }
    Ok(results)
}

fn check_contiguous_staves(staff_indices: &BTreeSet<u16>) -> Result<(), ArpeggioRollError> {
    let mut prev: Option<u16> = None;
    for &staff in staff_indices {
        if let Some(p) = prev
            && staff > p.saturating_add(1)
        {
            return Err(ArpeggioRollError::NonContinuousCrossStaffGap {
                from_staff: p,
                to_staff: staff,
            });
        }
        prev = Some(staff);
    }
    Ok(())
}

fn compute_cycle_count(span_sp: f64, half_period_sp: f64, is_bracket: bool) -> u32 {
    if is_bracket {
        return 0;
    }
    let full_period = half_period_sp * 2.0;
    let raw = (span_sp / full_period).ceil();
    if raw < 1.0 { 1 } else { raw as u32 }
}

pub fn build_wavy_segments(
    spec: &ArpeggioRollSpec,
    notes: &[NotePitchEntry],
    glyph: ArpeggioGlyphKind,
    anchor_x_sp: f64,
) -> Result<Vec<WavySegment>, ArpeggioRollError> {
    let mut by_staff: BTreeMap<u16, (f64, f64)> = BTreeMap::new();
    for note in notes {
        let entry = by_staff
            .entry(note.staff_index)
            .or_insert((note.staff_y_sp, note.staff_y_sp));
        if note.staff_y_sp < entry.0 {
            entry.0 = note.staff_y_sp;
        }
        if note.staff_y_sp > entry.1 {
            entry.1 = note.staff_y_sp;
        }
    }

    let staff_set: BTreeSet<u16> = by_staff.keys().copied().collect();
    if spec.cross_staff_mode == CrossStaffSpanMode::SingleStaff && staff_set.len() > 1 {
        return Err(ArpeggioRollError::SingleStaffModeWithMultipleStaves {
            staff_count: staff_set.len(),
        });
    }
    if spec.cross_staff_mode == CrossStaffSpanMode::CrossStaffContinuous && staff_set.len() > 1 {
        check_contiguous_staves(&staff_set)?;
    }

    let is_bracket = glyph == ArpeggioGlyphKind::SquareBracket;
    let arrow_at_top = glyph == ArpeggioGlyphKind::WavyLineUpArrow;
    let arrow_at_bottom = glyph == ArpeggioGlyphKind::WavyLineDownArrow;

    let mut segments = Vec::new();
    match spec.cross_staff_mode {
        CrossStaffSpanMode::SingleStaff | CrossStaffSpanMode::CrossStaffContinuous => {
            let mut global_min_y = f64::INFINITY;
            let mut global_max_y = f64::NEG_INFINITY;
            let mut first_staff = 0u16;
            let mut has_staff = false;
            for (&staff, &(min_y, max_y)) in &by_staff {
                if !has_staff {
                    first_staff = staff;
                    has_staff = true;
                }
                if min_y < global_min_y {
                    global_min_y = min_y;
                }
                if max_y > global_max_y {
                    global_max_y = max_y;
                }
            }
            let y_start = global_min_y - spec.vertical_padding_top_sp;
            let mut y_end = global_max_y + spec.vertical_padding_bottom_sp;
            if spec.cross_staff_mode == CrossStaffSpanMode::CrossStaffContinuous
                && staff_set.len() > 1
                && (y_end - y_start) < spec.min_cross_staff_span_sp
            {
                y_end = y_start + spec.min_cross_staff_span_sp;
            }
            let span = (y_end - y_start).max(0.0);
            segments.push(WavySegment {
                staff_index: first_staff,
                x_sp: anchor_x_sp,
                y_start_sp: y_start,
                y_end_sp: y_end,
                cycle_count: compute_cycle_count(span, spec.wavy_half_period_sp, is_bracket),
                arrow_at_top,
                arrow_at_bottom,
                is_bracket,
                bracket_hook_len_sp: if is_bracket {
                    spec.bracket_hook_len_sp
                } else {
                    0.0
                },
            });
        }
        CrossStaffSpanMode::CrossStaffSplit => {
            let total_staves = by_staff.len();
            for (idx, (&staff, &(min_y, max_y))) in by_staff.iter().enumerate() {
                let y_start = min_y - spec.vertical_padding_top_sp;
                let y_end = max_y + spec.vertical_padding_bottom_sp;
                let span = (y_end - y_start).max(0.0);
                let seg_arrow_top = arrow_at_top && idx == 0;
                let seg_arrow_bottom = arrow_at_bottom && idx + 1 == total_staves;
                segments.push(WavySegment {
                    staff_index: staff,
                    x_sp: anchor_x_sp,
                    y_start_sp: y_start,
                    y_end_sp: y_end,
                    cycle_count: compute_cycle_count(span, spec.wavy_half_period_sp, is_bracket),
                    arrow_at_top: seg_arrow_top,
                    arrow_at_bottom: seg_arrow_bottom,
                    is_bracket,
                    bracket_hook_len_sp: if is_bracket {
                        spec.bracket_hook_len_sp
                    } else {
                        0.0
                    },
                });
            }
        }
    }
    Ok(segments)
}

pub fn plan_arpeggio_roll(
    spec: &ArpeggioRollSpec,
    notes: &[NotePitchEntry],
    show_explicit_up_arrow: bool,
) -> Result<ArpeggioRollPlan, ArpeggioRollError> {
    validate_arpeggio_spec(spec)?;
    validate_note_entries(notes)?;

    let glyph = resolve_glyph_kind(spec.direction, show_explicit_up_arrow);
    let ordered = sort_notes_for_direction(notes, spec.direction);
    let effective_spread = compute_effective_spread(spec, &ordered)?;
    let note_offsets = compute_note_offsets(spec, &ordered, effective_spread)?;

    let mut min_left_x = f64::INFINITY;
    let mut staff_indices = BTreeSet::new();
    let mut staff_note_counts: BTreeMap<u16, usize> = BTreeMap::new();
    for note in &ordered {
        if note.notehead_left_x_sp < min_left_x {
            min_left_x = note.notehead_left_x_sp;
        }
        staff_indices.insert(note.staff_index);
        *staff_note_counts.entry(note.staff_index).or_insert(0) += 1;
    }
    let anchor_x_sp = min_left_x - spec.left_clearance_sp;
    let wavy_segments = build_wavy_segments(spec, &ordered, glyph, anchor_x_sp)?;

    let mut top_y_sp = f64::INFINITY;
    let mut bottom_y_sp = f64::NEG_INFINITY;
    for seg in &wavy_segments {
        if seg.y_start_sp < top_y_sp {
            top_y_sp = seg.y_start_sp;
        }
        if seg.y_end_sp > bottom_y_sp {
            bottom_y_sp = seg.y_end_sp;
        }
    }

    Ok(ArpeggioRollPlan {
        roll_id: spec.roll_id,
        glyph,
        direction: spec.direction,
        cross_staff_mode: spec.cross_staff_mode,
        staff_indices,
        staff_note_counts,
        wavy_segments,
        note_offsets,
        anchor_x_sp,
        top_y_sp,
        bottom_y_sp,
        effective_spread_beats: effective_spread,
    })
}

pub fn plan_arpeggio_batch(
    items: &[(ArpeggioRollSpec, Vec<NotePitchEntry>, bool)],
) -> Result<ArpeggioBatchPlan, ArpeggioRollError> {
    let mut seen_roll_ids = BTreeSet::new();
    let mut note_owner: BTreeMap<u32, u32> = BTreeMap::new();
    let mut plans = Vec::with_capacity(items.len());
    let mut covered_staff_indices = BTreeSet::new();
    let mut roll_count_by_staff: BTreeMap<u16, usize> = BTreeMap::new();

    for (spec, notes, show_explicit_up_arrow) in items {
        if !seen_roll_ids.insert(spec.roll_id) {
            return Err(ArpeggioRollError::DuplicateRollId {
                roll_id: spec.roll_id,
            });
        }
        for note in notes {
            if let Some(&first_roll_id) = note_owner.get(&note.note_id) {
                return Err(ArpeggioRollError::OverlappingNoteMembership {
                    note_id: note.note_id,
                    first_roll_id,
                    second_roll_id: spec.roll_id,
                });
            }
            note_owner.insert(note.note_id, spec.roll_id);
        }
        let plan = plan_arpeggio_roll(spec, notes, *show_explicit_up_arrow)?;
        for &staff in &plan.staff_indices {
            covered_staff_indices.insert(staff);
            *roll_count_by_staff.entry(staff).or_insert(0) += 1;
        }
        plans.push(plan);
    }

    Ok(ArpeggioBatchPlan {
        plans,
        covered_staff_indices,
        roll_count_by_staff,
    })
}

#[cfg(test)]
mod tests;
