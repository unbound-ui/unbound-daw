use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_INTER_STAFF_DISTANCE_SP: f64 = 8.0;
const DEFAULT_TREBLE_BOTTOM_MIDI: u8 = 64;
const DEFAULT_BASS_TOP_MIDI: u8 = 57;
const DEFAULT_KNEE_SPLIT_MIDI: u8 = 60;
const DEFAULT_MAX_HAND_SPAN_SEMITONES: u8 = 12;
const DEFAULT_MIN_BEAM_CLEARANCE_SP: f64 = 1.0;
const DEFAULT_MIN_STEM_LENGTH_SP: f64 = 2.5;
const DEFAULT_MAX_STEM_LENGTH_SP: f64 = 6.5;
const DEFAULT_BEAM_THICKNESS_SP: f64 = 0.5;
const DEFAULT_BEAM_GAP_SP: f64 = 0.25;
const DEFAULT_VOICE_SHIFT_SP: f64 = 1.15;
const DEFAULT_MAX_KNEE_SLOPE: f64 = 0.25;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_BEAM_COUNT: u8 = 4;
const MAX_VOICE_ID: u8 = 4;
const STAFF_HALF_HEIGHT_SP: f64 = 2.0;
const VOICE_CLASH_THRESHOLD_SP: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GrandStaffLane {
    Treble,
    Bass,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemDirection {
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossStaffBeamMode {
    SameStaff,
    KneeBeam,
    SplitAtStaff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HandRole {
    RightHand,
    LeftHand,
    Shared,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoiceSplitReason {
    PitchRangeThreshold,
    HandSpanLimit,
    VoiceCrossingAvoidance,
    ManualOverride,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CollisionKind {
    BeamCrossesNotehead,
    BeamCrossesLedgerLine,
    VoiceStemClash,
    InsufficientInterStaffGap,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SpecError {
    EmptyBeamGroup,
    NonFiniteMetric {
        field: &'static str,
    },
    InvalidStaffDistance {
        distance_sp: f64,
    },
    InvalidStemBounds {
        min_sp: f64,
        max_sp: f64,
    },
    InvalidBeamGeometry {
        thickness_sp: f64,
        gap_sp: f64,
    },
    InvalidSlopeLimit {
        max_slope: f64,
    },
    InvalidSpanThreshold {
        max_semitones: u8,
    },
    InvalidNotePitch {
        note_id: u32,
        midi_pitch: u8,
    },
    DuplicateNoteId {
        note_id: u32,
    },
    UnsortedTickSequence {
        previous_tick: u64,
        current_tick: u64,
    },
    InvalidBeamCount {
        note_id: u32,
        beam_count: u8,
    },
    InvalidVoiceId {
        note_id: u32,
        voice_id: u8,
    },
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyBeamGroup => write!(f, "符杠分组不能为空"),
            Self::NonFiniteMetric { field } => {
                write!(f, "几何参数 {field} 必须为有限数值")
            }
            Self::InvalidStaffDistance { distance_sp } => {
                write!(f, "大谱表间距非法：{distance_sp:.2} 线间（要求大于 0）")
            }
            Self::InvalidStemBounds { min_sp, max_sp } => {
                write!(
                    f,
                    "符干长度范围非法：最小 {min_sp:.2}，最大 {max_sp:.2} 线间"
                )
            }
            Self::InvalidBeamGeometry {
                thickness_sp,
                gap_sp,
            } => {
                write!(
                    f,
                    "符杠厚度或间距非法：厚度 {thickness_sp:.2}，间距 {gap_sp:.2} 线间"
                )
            }
            Self::InvalidSlopeLimit { max_slope } => {
                write!(f, "跨谱表符杠斜率上限非法：{max_slope:.3}")
            }
            Self::InvalidSpanThreshold { max_semitones } => {
                write!(f, "单手跨度阈值非法：{max_semitones} 半音（要求 1 至 24）")
            }
            Self::InvalidNotePitch {
                note_id,
                midi_pitch,
            } => {
                write!(f, "音符 {note_id} 的音高越界：{midi_pitch}")
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "音符编号重复：{note_id}")
            }
            Self::UnsortedTickSequence {
                previous_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "音符时值顺序非法：前一刻 {previous_tick} 大于当前刻 {current_tick}"
                )
            }
            Self::InvalidBeamCount {
                note_id,
                beam_count,
            } => {
                write!(
                    f,
                    "音符 {note_id} 的符杠层数非法：{beam_count}（要求 1 至 4）"
                )
            }
            Self::InvalidVoiceId { note_id, voice_id } => {
                write!(
                    f,
                    "音符 {note_id} 的声部编号非法：{voice_id}（要求 1 至 4）"
                )
            }
        }
    }
}

impl std::error::Error for SpecError {}

#[derive(Clone, Debug, PartialEq)]
pub struct GrandStaffConfig {
    pub inter_staff_distance_sp: f64,
    pub treble_bottom_midi: u8,
    pub bass_top_midi: u8,
    pub knee_split_pitch_midi: u8,
    pub max_hand_span_semitones: u8,
    pub min_beam_clearance_sp: f64,
    pub min_stem_length_sp: f64,
    pub max_stem_length_sp: f64,
    pub beam_thickness_sp: f64,
    pub beam_gap_sp: f64,
    pub voice_horizontal_shift_sp: f64,
    pub max_knee_slope: f64,
    pub allow_knee_beam: bool,
}

impl Default for GrandStaffConfig {
    fn default() -> Self {
        Self {
            inter_staff_distance_sp: DEFAULT_INTER_STAFF_DISTANCE_SP,
            treble_bottom_midi: DEFAULT_TREBLE_BOTTOM_MIDI,
            bass_top_midi: DEFAULT_BASS_TOP_MIDI,
            knee_split_pitch_midi: DEFAULT_KNEE_SPLIT_MIDI,
            max_hand_span_semitones: DEFAULT_MAX_HAND_SPAN_SEMITONES,
            min_beam_clearance_sp: DEFAULT_MIN_BEAM_CLEARANCE_SP,
            min_stem_length_sp: DEFAULT_MIN_STEM_LENGTH_SP,
            max_stem_length_sp: DEFAULT_MAX_STEM_LENGTH_SP,
            beam_thickness_sp: DEFAULT_BEAM_THICKNESS_SP,
            beam_gap_sp: DEFAULT_BEAM_GAP_SP,
            voice_horizontal_shift_sp: DEFAULT_VOICE_SHIFT_SP,
            max_knee_slope: DEFAULT_MAX_KNEE_SLOPE,
            allow_knee_beam: true,
        }
    }
}

impl GrandStaffConfig {
    pub fn validate(&self) -> Result<(), SpecError> {
        ensure_finite("inter_staff_distance_sp", self.inter_staff_distance_sp)?;
        ensure_finite("min_beam_clearance_sp", self.min_beam_clearance_sp)?;
        ensure_finite("min_stem_length_sp", self.min_stem_length_sp)?;
        ensure_finite("max_stem_length_sp", self.max_stem_length_sp)?;
        ensure_finite("beam_thickness_sp", self.beam_thickness_sp)?;
        ensure_finite("beam_gap_sp", self.beam_gap_sp)?;
        ensure_finite("voice_horizontal_shift_sp", self.voice_horizontal_shift_sp)?;
        ensure_finite("max_knee_slope", self.max_knee_slope)?;

        if self.inter_staff_distance_sp <= 0.0 {
            return Err(SpecError::InvalidStaffDistance {
                distance_sp: self.inter_staff_distance_sp,
            });
        }
        if self.min_stem_length_sp <= 0.0 || self.max_stem_length_sp < self.min_stem_length_sp {
            return Err(SpecError::InvalidStemBounds {
                min_sp: self.min_stem_length_sp,
                max_sp: self.max_stem_length_sp,
            });
        }
        if self.beam_thickness_sp <= 0.0
            || self.beam_gap_sp < 0.0
            || self.min_beam_clearance_sp < 0.0
            || self.voice_horizontal_shift_sp < 0.0
        {
            return Err(SpecError::InvalidBeamGeometry {
                thickness_sp: self.beam_thickness_sp,
                gap_sp: self.beam_gap_sp,
            });
        }
        if self.max_knee_slope < 0.0 || self.max_knee_slope > 1.0 {
            return Err(SpecError::InvalidSlopeLimit {
                max_slope: self.max_knee_slope,
            });
        }
        if self.max_hand_span_semitones == 0 || self.max_hand_span_semitones > 24 {
            return Err(SpecError::InvalidSpanThreshold {
                max_semitones: self.max_hand_span_semitones,
            });
        }
        Ok(())
    }

    pub fn beam_stack_height_sp(&self, beam_count: u8) -> f64 {
        let count = f64::from(beam_count.max(1));
        count * self.beam_thickness_sp + (count - 1.0) * self.beam_gap_sp
    }

    pub fn treble_center_y_sp(&self) -> f64 {
        self.inter_staff_distance_sp * 0.5 + STAFF_HALF_HEIGHT_SP
    }

    pub fn bass_center_y_sp(&self) -> f64 {
        -(self.inter_staff_distance_sp * 0.5 + STAFF_HALF_HEIGHT_SP)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BeamNoteInput {
    pub note_id: u32,
    pub tick: u64,
    pub midi_pitch: u8,
    pub staff_position_sp: f64,
    pub beam_count: u8,
    pub voice_id: u8,
    pub preferred_staff: Option<GrandStaffLane>,
    pub preferred_hand: Option<HandRole>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CrossStaffNotePlacement {
    pub note_id: u32,
    pub assigned_staff: GrandStaffLane,
    pub assigned_hand: HandRole,
    pub assigned_voice: u8,
    pub notehead_y_sp: f64,
    pub stem_direction: StemDirection,
    pub stem_tip_y_sp: f64,
    pub horizontal_offset_sp: f64,
    pub split_reason: VoiceSplitReason,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CollisionFinding {
    pub kind: CollisionKind,
    pub note_id: u32,
    pub other_note_id: Option<u32>,
    pub clearance_sp: f64,
    pub resolved: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BeamGroupPlan {
    pub mode: CrossStaffBeamMode,
    pub beam_left_y_sp: f64,
    pub beam_right_y_sp: f64,
    pub beam_slope: f64,
    pub placements: Vec<CrossStaffNotePlacement>,
    pub staff_note_counts: BTreeMap<GrandStaffLane, usize>,
    pub voice_note_ids: BTreeMap<u8, BTreeSet<u32>>,
    pub collisions: Vec<CollisionFinding>,
    pub max_stem_length_sp: f64,
    pub is_balanced_knee: bool,
}

#[derive(Clone, Debug)]
pub struct GrandStaffBeamPlanner {
    config: GrandStaffConfig,
}

impl GrandStaffBeamPlanner {
    pub fn new(config: GrandStaffConfig) -> Result<Self, SpecError> {
        config.validate()?;
        Ok(Self { config })
    }

    pub fn config(&self) -> &GrandStaffConfig {
        &self.config
    }

    pub fn plan_group(&self, notes: &[BeamNoteInput]) -> Result<BeamGroupPlan, SpecError> {
        if notes.is_empty() {
            return Err(SpecError::EmptyBeamGroup);
        }

        validate_notes(notes)?;

        let mut assigned_meta: Vec<(GrandStaffLane, HandRole, VoiceSplitReason, f64)> =
            Vec::with_capacity(notes.len());
        let mut last_treble_pitch: Option<u8> = None;
        let mut last_bass_pitch: Option<u8> = None;

        for note in notes {
            let (staff, reason) = self.assign_staff(note, last_treble_pitch, last_bass_pitch);
            let hand = note.preferred_hand.unwrap_or(match staff {
                GrandStaffLane::Treble => HandRole::RightHand,
                GrandStaffLane::Bass => HandRole::LeftHand,
            });
            match staff {
                GrandStaffLane::Treble => last_treble_pitch = Some(note.midi_pitch),
                GrandStaffLane::Bass => last_bass_pitch = Some(note.midi_pitch),
            }
            let notehead_y_sp = self.unified_y_sp(staff, note.staff_position_sp);
            assigned_meta.push((staff, hand, reason, notehead_y_sp));
        }

        let mut staff_note_counts: BTreeMap<GrandStaffLane, usize> = BTreeMap::new();
        let mut voice_note_ids: BTreeMap<u8, BTreeSet<u32>> = BTreeMap::new();
        let mut max_beam_count: u8 = 1;

        for (note, (staff, _, _, _)) in notes.iter().zip(assigned_meta.iter()) {
            *staff_note_counts.entry(*staff).or_insert(0) += 1;
            voice_note_ids
                .entry(note.voice_id)
                .or_default()
                .insert(note.note_id);
            if note.beam_count > max_beam_count {
                max_beam_count = note.beam_count;
            }
        }

        let has_treble = staff_note_counts.contains_key(&GrandStaffLane::Treble);
        let has_bass = staff_note_counts.contains_key(&GrandStaffLane::Bass);
        let stack_height_sp = self.config.beam_stack_height_sp(max_beam_count);
        let min_required_gap = stack_height_sp + 2.0 * self.config.min_beam_clearance_sp;

        let mut collisions: Vec<CollisionFinding> = Vec::new();
        let mode = if !(has_treble && has_bass) {
            CrossStaffBeamMode::SameStaff
        } else if !self.config.allow_knee_beam
            || self.config.inter_staff_distance_sp < min_required_gap
        {
            if self.config.inter_staff_distance_sp < min_required_gap {
                collisions.push(CollisionFinding {
                    kind: CollisionKind::InsufficientInterStaffGap,
                    note_id: notes[0].note_id,
                    other_note_id: None,
                    clearance_sp: self.config.inter_staff_distance_sp - min_required_gap,
                    resolved: true,
                });
            }
            CrossStaffBeamMode::SplitAtStaff
        } else {
            CrossStaffBeamMode::KneeBeam
        };

        let (beam_left_y_sp, beam_right_y_sp, beam_slope, is_balanced_knee) = match mode {
            CrossStaffBeamMode::SameStaff => self.compute_same_staff_axis(&assigned_meta, notes),
            CrossStaffBeamMode::KneeBeam => self.compute_knee_beam_axis(&assigned_meta),
            CrossStaffBeamMode::SplitAtStaff => {
                let slope = 0.0;
                (0.0, 0.0, slope, false)
            }
        };

        let denom = (notes.len().saturating_sub(1)).max(1) as f64;
        let mut placements: Vec<CrossStaffNotePlacement> = Vec::with_capacity(notes.len());
        let mut max_stem_length_sp = 0.0_f64;

        for (idx, (note, (staff, hand, reason, notehead_y_sp))) in
            notes.iter().zip(assigned_meta.iter()).enumerate()
        {
            let t = if notes.len() == 1 {
                0.0
            } else {
                idx as f64 / denom
            };
            let local_beam_y = beam_left_y_sp + (beam_right_y_sp - beam_left_y_sp) * t;
            let (stem_direction, stem_tip_y_sp) = match mode {
                CrossStaffBeamMode::KneeBeam => {
                    if *staff == GrandStaffLane::Treble {
                        (StemDirection::Down, local_beam_y)
                    } else {
                        (StemDirection::Up, local_beam_y)
                    }
                }
                CrossStaffBeamMode::SameStaff => {
                    let dir = if local_beam_y >= *notehead_y_sp {
                        StemDirection::Up
                    } else {
                        StemDirection::Down
                    };
                    (dir, local_beam_y)
                }
                CrossStaffBeamMode::SplitAtStaff => {
                    if *staff == GrandStaffLane::Treble {
                        let tip = *notehead_y_sp - self.config.min_stem_length_sp;
                        (StemDirection::Down, tip)
                    } else {
                        let tip = *notehead_y_sp + self.config.min_stem_length_sp;
                        (StemDirection::Up, tip)
                    }
                }
            };

            let stem_len = (stem_tip_y_sp - *notehead_y_sp).abs();
            if stem_len > max_stem_length_sp {
                max_stem_length_sp = stem_len;
            }

            if mode == CrossStaffBeamMode::KneeBeam
                && stem_len < self.config.min_beam_clearance_sp + self.config.beam_thickness_sp
            {
                collisions.push(CollisionFinding {
                    kind: CollisionKind::BeamCrossesNotehead,
                    note_id: note.note_id,
                    other_note_id: None,
                    clearance_sp: stem_len,
                    resolved: false,
                });
            }

            placements.push(CrossStaffNotePlacement {
                note_id: note.note_id,
                assigned_staff: *staff,
                assigned_hand: *hand,
                assigned_voice: note.voice_id,
                notehead_y_sp: *notehead_y_sp,
                stem_direction,
                stem_tip_y_sp,
                horizontal_offset_sp: 0.0,
                split_reason: *reason,
            });
        }

        self.resolve_voice_collisions(notes, &mut placements, &mut collisions);

        Ok(BeamGroupPlan {
            mode,
            beam_left_y_sp,
            beam_right_y_sp,
            beam_slope,
            placements,
            staff_note_counts,
            voice_note_ids,
            collisions,
            max_stem_length_sp,
            is_balanced_knee,
        })
    }

    fn assign_staff(
        &self,
        note: &BeamNoteInput,
        last_treble_pitch: Option<u8>,
        last_bass_pitch: Option<u8>,
    ) -> (GrandStaffLane, VoiceSplitReason) {
        if let Some(preferred) = note.preferred_staff {
            return (preferred, VoiceSplitReason::ManualOverride);
        }

        let default_staff = if note.midi_pitch >= self.config.knee_split_pitch_midi {
            GrandStaffLane::Treble
        } else {
            GrandStaffLane::Bass
        };

        if default_staff == GrandStaffLane::Treble
            && let Some(prev) = last_treble_pitch
        {
            let span = note.midi_pitch.abs_diff(prev);
            if span > self.config.max_hand_span_semitones
                && note.midi_pitch <= self.config.treble_bottom_midi
            {
                return (GrandStaffLane::Bass, VoiceSplitReason::HandSpanLimit);
            }
        }

        if default_staff == GrandStaffLane::Bass
            && let Some(prev) = last_bass_pitch
        {
            let span = note.midi_pitch.abs_diff(prev);
            if span > self.config.max_hand_span_semitones
                && note.midi_pitch >= self.config.bass_top_midi
            {
                return (GrandStaffLane::Treble, VoiceSplitReason::HandSpanLimit);
            }
        }

        if default_staff == GrandStaffLane::Treble
            && note.voice_id >= 2
            && note.midi_pitch < self.config.treble_bottom_midi
        {
            return (
                GrandStaffLane::Bass,
                VoiceSplitReason::VoiceCrossingAvoidance,
            );
        }

        (default_staff, VoiceSplitReason::PitchRangeThreshold)
    }

    fn unified_y_sp(&self, staff: GrandStaffLane, staff_pos_sp: f64) -> f64 {
        match staff {
            GrandStaffLane::Treble => self.config.treble_center_y_sp() + staff_pos_sp,
            GrandStaffLane::Bass => self.config.bass_center_y_sp() + staff_pos_sp,
        }
    }

    fn compute_same_staff_axis(
        &self,
        assigned: &[(GrandStaffLane, HandRole, VoiceSplitReason, f64)],
        notes: &[BeamNoteInput],
    ) -> (f64, f64, f64, bool) {
        let mut sum_offset = 0.0_f64;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for (note, (_, _, _, y)) in notes.iter().zip(assigned.iter()) {
            sum_offset += note.staff_position_sp;
            if *y < min_y {
                min_y = *y;
            }
            if *y > max_y {
                max_y = *y;
            }
        }
        let stem_up = sum_offset < 0.0;
        let first_y = assigned[0].3;
        let last_y = assigned[assigned.len() - 1].3;
        let raw_slope = if assigned.len() > 1 {
            (last_y - first_y) / ((assigned.len() - 1) as f64)
        } else {
            0.0
        };
        let clamped_slope =
            raw_slope.clamp(-self.config.max_knee_slope, self.config.max_knee_slope);
        let base_y = if stem_up {
            max_y + self.config.min_stem_length_sp
        } else {
            min_y - self.config.min_stem_length_sp
        };
        let half_span = clamped_slope * ((assigned.len().saturating_sub(1)) as f64) * 0.5;
        (base_y - half_span, base_y + half_span, clamped_slope, false)
    }

    fn compute_knee_beam_axis(
        &self,
        assigned: &[(GrandStaffLane, HandRole, VoiceSplitReason, f64)],
    ) -> (f64, f64, f64, bool) {
        let mut treble_min = f64::INFINITY;
        let mut bass_max = f64::NEG_INFINITY;
        for (staff, _, _, y) in assigned {
            match staff {
                GrandStaffLane::Treble => {
                    if *y < treble_min {
                        treble_min = *y;
                    }
                }
                GrandStaffLane::Bass => {
                    if *y > bass_max {
                        bass_max = *y;
                    }
                }
            }
        }

        let center_y = if treble_min.is_finite() && bass_max.is_finite() {
            let midpoint = (treble_min + bass_max) * 0.5;
            let half_gap = self.config.inter_staff_distance_sp * 0.5;
            midpoint.clamp(
                -half_gap + self.config.min_beam_clearance_sp,
                half_gap - self.config.min_beam_clearance_sp,
            )
        } else {
            0.0
        };

        let first_y = assigned[0].3;
        let last_y = assigned[assigned.len() - 1].3;
        let raw_slope = if assigned.len() > 1 {
            (last_y - first_y) / ((assigned.len() - 1) as f64) * 0.12
        } else {
            0.0
        };
        let slope = raw_slope.clamp(-self.config.max_knee_slope, self.config.max_knee_slope);
        let half_span = slope * ((assigned.len().saturating_sub(1)) as f64) * 0.5;
        let left_y = center_y - half_span;
        let right_y = center_y + half_span;
        let balanced = (treble_min - center_y).abs() >= self.config.min_beam_clearance_sp
            && (center_y - bass_max).abs() >= self.config.min_beam_clearance_sp;
        (left_y, right_y, slope, balanced)
    }

    fn resolve_voice_collisions(
        &self,
        notes: &[BeamNoteInput],
        placements: &mut [CrossStaffNotePlacement],
        collisions: &mut Vec<CollisionFinding>,
    ) {
        let len = placements.len();
        for i in 0..len {
            for j in (i + 1)..len {
                if notes[i].tick != notes[j].tick {
                    continue;
                }
                if placements[i].assigned_voice == placements[j].assigned_voice {
                    continue;
                }
                if placements[i].assigned_staff != placements[j].assigned_staff {
                    continue;
                }
                let y_gap = (placements[i].notehead_y_sp - placements[j].notehead_y_sp).abs();
                if y_gap < VOICE_CLASH_THRESHOLD_SP {
                    placements[j].horizontal_offset_sp = self.config.voice_horizontal_shift_sp;
                    collisions.push(CollisionFinding {
                        kind: CollisionKind::VoiceStemClash,
                        note_id: placements[i].note_id,
                        other_note_id: Some(placements[j].note_id),
                        clearance_sp: y_gap,
                        resolved: true,
                    });
                }
            }
        }
    }
}

fn ensure_finite(field: &'static str, value: f64) -> Result<(), SpecError> {
    if !value.is_finite() {
        return Err(SpecError::NonFiniteMetric { field });
    }
    Ok(())
}

fn validate_notes(notes: &[BeamNoteInput]) -> Result<(), SpecError> {
    let mut seen_ids: BTreeSet<u32> = BTreeSet::new();
    let mut prev_tick: Option<u64> = None;

    for note in notes {
        ensure_finite("staff_position_sp", note.staff_position_sp)?;
        if note.midi_pitch > MAX_MIDI_PITCH {
            return Err(SpecError::InvalidNotePitch {
                note_id: note.note_id,
                midi_pitch: note.midi_pitch,
            });
        }
        if !seen_ids.insert(note.note_id) {
            return Err(SpecError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        if let Some(previous_tick) = prev_tick
            && previous_tick > note.tick
        {
            return Err(SpecError::UnsortedTickSequence {
                previous_tick,
                current_tick: note.tick,
            });
        }
        prev_tick = Some(note.tick);
        if note.beam_count == 0 || note.beam_count > MAX_BEAM_COUNT {
            return Err(SpecError::InvalidBeamCount {
                note_id: note.note_id,
                beam_count: note.beam_count,
            });
        }
        if note.voice_id == 0 || note.voice_id > MAX_VOICE_ID {
            return Err(SpecError::InvalidVoiceId {
                note_id: note.note_id,
                voice_id: note.voice_id,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
