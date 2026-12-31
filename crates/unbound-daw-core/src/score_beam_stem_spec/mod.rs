use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const SCORE_BEAM_STEM_SPEC_VERSION: u32 = 1;
pub const STAFF_SPACE_MM_DEFAULT: f64 = 1.75;
pub const STAFF_MIDDLE_LINE_STEP: i32 = 0;
pub const MAX_ABS_STAFF_STEP: i32 = 40;
pub const DEFAULT_STEM_LENGTH_SP: f64 = 3.5;
pub const MIN_STEM_LENGTH_SP: f64 = 2.5;
pub const BEAM_THICKNESS_SP: f64 = 0.50;
pub const BEAM_GAP_SP: f64 = 0.75;
pub const MAX_BEAM_SLOPE: f64 = 0.25;
pub const NOTEHEAD_WIDTH_SP: f64 = 1.18;
pub const VOICE_COLLISION_OFFSET_SP: f64 = 1.20;
pub const DOT_LINE_AVOID_OFFSET_SP: f64 = 0.50;
pub const ACCIDENTAL_COLUMN_STEP_SP: f64 = 1.05;
pub const STEM_THICKNESS_SP: f64 = 0.12;
pub const MAX_BEAM_LEVEL: u8 = 4;
pub const MAX_TUPLET_ACTUAL: u16 = 32;
pub const MAX_TUPLET_NORMAL: u16 = 32;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const COORD_EPS: f64 = 1e-6;
const ACCIDENTAL_MIN_VERTICAL_STEPS: i32 = 3;

#[derive(Debug, Clone, PartialEq)]
pub enum ScoreBeamStemSpecError {
    InvalidConfig(String),
    EmptyChordSteps {
        event_id: u64,
    },
    StaffStepOutOfRange {
        event_id: u64,
        step: i32,
    },
    InvalidEventCoord {
        event_id: u64,
    },
    InvalidBeamLevel {
        event_id: u64,
        level: u8,
    },
    DuplicateEventId {
        event_id: u64,
    },
    DuplicateBeamGroupId {
        group_id: u64,
    },
    BeamGroupTooSmall {
        group_id: u64,
        count: usize,
    },
    BeamEventNotFound {
        group_id: u64,
        event_id: u64,
    },
    BeamEventNotFlagged {
        group_id: u64,
        event_id: u64,
    },
    BeamEventReused {
        group_id: u64,
        event_id: u64,
    },
    DuplicateTupletGroupId {
        group_id: u64,
    },
    InvalidTupletRatio {
        group_id: u64,
        actual: u16,
        normal: u16,
    },
    InvalidTupletDuration {
        group_id: u64,
    },
    TupletMemberCountMismatch {
        group_id: u64,
        expected: usize,
        found: usize,
    },
    TupletEventNotFound {
        group_id: u64,
        event_id: u64,
    },
    TupletEventReused {
        group_id: u64,
        event_id: u64,
    },
    DurationOverflow {
        group_id: u64,
    },
}

impl fmt::Display for ScoreBeamStemSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(detail) => write!(f, "排版几何配置无效：{}", detail),
            Self::EmptyChordSteps { event_id } => {
                write!(f, "音符事件 {} 缺少音高谱位信息", event_id)
            }
            Self::StaffStepOutOfRange { event_id, step } => {
                write!(
                    f,
                    "音符事件 {} 的谱位 {} 超出允许范围 [-{}, {}]",
                    event_id, step, MAX_ABS_STAFF_STEP, MAX_ABS_STAFF_STEP
                )
            }
            Self::InvalidEventCoord { event_id } => {
                write!(f, "音符事件 {} 的水平坐标无效或非有限值", event_id)
            }
            Self::InvalidBeamLevel { event_id, level } => {
                write!(
                    f,
                    "音符事件 {} 的符杠层级 {} 超出上限 {}",
                    event_id, level, MAX_BEAM_LEVEL
                )
            }
            Self::DuplicateEventId { event_id } => {
                write!(f, "检测到重复的音符事件编号：{}", event_id)
            }
            Self::DuplicateBeamGroupId { group_id } => {
                write!(f, "检测到重复的符杠分组编号：{}", group_id)
            }
            Self::BeamGroupTooSmall { group_id, count } => {
                write!(
                    f,
                    "符杠分组 {} 至少需要 2 个音符事件，当前仅有 {}",
                    group_id, count
                )
            }
            Self::BeamEventNotFound { group_id, event_id } => {
                write!(
                    f,
                    "符杠分组 {} 引用的音符事件 {} 不存在",
                    group_id, event_id
                )
            }
            Self::BeamEventNotFlagged { group_id, event_id } => {
                write!(
                    f,
                    "符杠分组 {} 中的音符事件 {} 时值无需符杠连接",
                    group_id, event_id
                )
            }
            Self::BeamEventReused { group_id, event_id } => {
                write!(
                    f,
                    "符杠分组 {} 中的音符事件 {} 已被其他符杠分组占用",
                    group_id, event_id
                )
            }
            Self::DuplicateTupletGroupId { group_id } => {
                write!(f, "检测到重复的多连音符分组编号：{}", group_id)
            }
            Self::InvalidTupletRatio {
                group_id,
                actual,
                normal,
            } => {
                write!(
                    f,
                    "多连音符分组 {} 的比例 {}:{} 无效，需满足实际音数 2..={} 且基准音数 1..={}",
                    group_id, actual, normal, MAX_TUPLET_ACTUAL, MAX_TUPLET_NORMAL
                )
            }
            Self::InvalidTupletDuration { group_id } => {
                write!(f, "多连音符分组 {} 的基准时值必须大于零", group_id)
            }
            Self::TupletMemberCountMismatch {
                group_id,
                expected,
                found,
            } => {
                write!(
                    f,
                    "多连音符分组 {} 成员数量不匹配：预期 {} 个，实际 {} 个",
                    group_id, expected, found
                )
            }
            Self::TupletEventNotFound { group_id, event_id } => {
                write!(
                    f,
                    "多连音符分组 {} 引用的音符事件 {} 不存在",
                    group_id, event_id
                )
            }
            Self::TupletEventReused { group_id, event_id } => {
                write!(
                    f,
                    "多连音符分组 {} 中的音符事件 {} 重复归属",
                    group_id, event_id
                )
            }
            Self::DurationOverflow { group_id } => {
                write!(f, "多连音符分组 {} 的总时值计算溢出", group_id)
            }
        }
    }
}

impl std::error::Error for ScoreBeamStemSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoiceLane {
    Single,
    Upper,
    Lower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TupletLabelMode {
    NumberOnly,
    Ratio,
    Hidden,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamStemSpecConfig {
    pub staff_space_mm: f64,
    pub default_stem_length_sp: f64,
    pub min_stem_length_sp: f64,
    pub beam_thickness_sp: f64,
    pub beam_gap_sp: f64,
    pub max_beam_slope: f64,
    pub notehead_width_sp: f64,
    pub voice_collision_offset_sp: f64,
    pub dot_line_avoid_offset_sp: f64,
    pub accidental_column_step_sp: f64,
    pub stem_thickness_sp: f64,
}

impl BeamStemSpecConfig {
    pub fn default_standard() -> Self {
        Self {
            staff_space_mm: STAFF_SPACE_MM_DEFAULT,
            default_stem_length_sp: DEFAULT_STEM_LENGTH_SP,
            min_stem_length_sp: MIN_STEM_LENGTH_SP,
            beam_thickness_sp: BEAM_THICKNESS_SP,
            beam_gap_sp: BEAM_GAP_SP,
            max_beam_slope: MAX_BEAM_SLOPE,
            notehead_width_sp: NOTEHEAD_WIDTH_SP,
            voice_collision_offset_sp: VOICE_COLLISION_OFFSET_SP,
            dot_line_avoid_offset_sp: DOT_LINE_AVOID_OFFSET_SP,
            accidental_column_step_sp: ACCIDENTAL_COLUMN_STEP_SP,
            stem_thickness_sp: STEM_THICKNESS_SP,
        }
    }

    pub fn validate(&self) -> Result<(), ScoreBeamStemSpecError> {
        let positive_fields = [
            ("五线谱线距", self.staff_space_mm),
            ("默认符干长度", self.default_stem_length_sp),
            ("最短符干长度", self.min_stem_length_sp),
            ("符杠厚度", self.beam_thickness_sp),
            ("符杠间距", self.beam_gap_sp),
            ("符头宽度", self.notehead_width_sp),
            ("双声部避让偏移", self.voice_collision_offset_sp),
            ("临时升降号列宽", self.accidental_column_step_sp),
            ("符干粗细", self.stem_thickness_sp),
        ];
        for (label, value) in positive_fields {
            if !value.is_finite() || value <= 0.0 {
                return Err(ScoreBeamStemSpecError::InvalidConfig(format!(
                    "{}必须为正有限数",
                    label
                )));
            }
        }
        if !self.max_beam_slope.is_finite()
            || self.max_beam_slope < 0.0
            || self.max_beam_slope > 1.0
        {
            return Err(ScoreBeamStemSpecError::InvalidConfig(String::from(
                "最大符杠斜率必须位于 0.0 至 1.0 之间",
            )));
        }
        if !self.dot_line_avoid_offset_sp.is_finite() || self.dot_line_avoid_offset_sp < 0.0 {
            return Err(ScoreBeamStemSpecError::InvalidConfig(String::from(
                "附点防撞线偏移不能为负数或非有限值",
            )));
        }
        if self.min_stem_length_sp > self.default_stem_length_sp {
            return Err(ScoreBeamStemSpecError::InvalidConfig(String::from(
                "最短符干长度不能大于默认符干长度",
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChordStemInput {
    pub event_id: u64,
    pub voice: VoiceLane,
    pub staff_steps: Vec<i32>,
    pub x_sp: f64,
    pub beam_level: u8,
    pub dotted: bool,
    pub has_accidental: bool,
    pub forced_direction: Option<StemDirection>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeamGroupSpec {
    pub group_id: u64,
    pub member_event_ids: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletGroupSpec {
    pub group_id: u64,
    pub actual_notes: u16,
    pub normal_notes: u16,
    pub base_duration_ticks: u64,
    pub member_event_ids: Vec<u64>,
    pub bracket_visible: bool,
    pub label_mode: TupletLabelMode,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteheadPlacement {
    pub staff_step: i32,
    pub x_offset_sp: f64,
    pub y_sp: f64,
    pub dot_y_offset_sp: f64,
    pub accidental_column: Option<usize>,
    pub accidental_x_offset_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemLayout {
    pub event_id: u64,
    pub voice: VoiceLane,
    pub direction: StemDirection,
    pub base_x_sp: f64,
    pub voice_x_offset_sp: f64,
    pub stem_x_sp: f64,
    pub start_y_sp: f64,
    pub tip_y_sp: f64,
    pub length_sp: f64,
    pub beam_level: u8,
    pub noteheads: Vec<NoteheadPlacement>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamSegmentLayout {
    pub group_id: u64,
    pub member_event_ids: Vec<u64>,
    pub direction: StemDirection,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub start_y_sp: f64,
    pub end_y_sp: f64,
    pub raw_slope: f64,
    pub slope: f64,
    pub clamped: bool,
    pub forced_flat: bool,
    pub beam_count: u8,
    pub thickness_sp: f64,
    pub gap_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TupletBracketLayout {
    pub group_id: u64,
    pub actual_notes: u16,
    pub normal_notes: u16,
    pub total_duration_ticks: u64,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub bracket_y_sp: f64,
    pub direction: StemDirection,
    pub bracket_visible: bool,
    pub label_text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreBeamStemSnapshot {
    pub version: u32,
    pub stems: Vec<StemLayout>,
    pub beams: Vec<BeamSegmentLayout>,
    pub tuplets: Vec<TupletBracketLayout>,
    pub layout_hash: u64,
}

impl ScoreBeamStemSnapshot {
    pub fn to_canonical_text(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("v={}\n", self.version));
        for stem in &self.stems {
            out.push_str(&format!(
                "stem:id={}:voice={}:dir={}:x={}:vx={}:sx={}:y0={}:y1={}:len={}:bl={}\n",
                stem.event_id,
                voice_code(stem.voice),
                dir_code(stem.direction),
                fmt_q(stem.base_x_sp),
                fmt_q(stem.voice_x_offset_sp),
                fmt_q(stem.stem_x_sp),
                fmt_q(stem.start_y_sp),
                fmt_q(stem.tip_y_sp),
                fmt_q(stem.length_sp),
                stem.beam_level
            ));
            for head in &stem.noteheads {
                let acc_col = match head.accidental_column {
                    Some(c) => c as i64,
                    None => -1,
                };
                out.push_str(&format!(
                    "head:id={}:step={}:ox={}:y={}:dy={}:ac={}:ax={}\n",
                    stem.event_id,
                    head.staff_step,
                    fmt_q(head.x_offset_sp),
                    fmt_q(head.y_sp),
                    fmt_q(head.dot_y_offset_sp),
                    acc_col,
                    fmt_q(head.accidental_x_offset_sp)
                ));
            }
        }
        for beam in &self.beams {
            out.push_str(&format!(
                "beam:id={}:dir={}:x0={}:x1={}:y0={}:y1={}:rs={}:s={}:cl={}:ff={}:bc={}\n",
                beam.group_id,
                dir_code(beam.direction),
                fmt_q(beam.start_x_sp),
                fmt_q(beam.end_x_sp),
                fmt_q(beam.start_y_sp),
                fmt_q(beam.end_y_sp),
                fmt_q(beam.raw_slope),
                fmt_q(beam.slope),
                if beam.clamped { 1 } else { 0 },
                if beam.forced_flat { 1 } else { 0 },
                beam.beam_count
            ));
        }
        for tuplet in &self.tuplets {
            out.push_str(&format!(
                "tuplet:id={}:a={}:n={}:t={}:x0={}:x1={}:y={}:dir={}:bv={}:lbl={}\n",
                tuplet.group_id,
                tuplet.actual_notes,
                tuplet.normal_notes,
                tuplet.total_duration_ticks,
                fmt_q(tuplet.start_x_sp),
                fmt_q(tuplet.end_x_sp),
                fmt_q(tuplet.bracket_y_sp),
                dir_code(tuplet.direction),
                if tuplet.bracket_visible { 1 } else { 0 },
                tuplet.label_text
            ));
        }
        out
    }
}

pub fn step_to_y_sp(step: i32) -> f64 {
    f64::from(step) * 0.5
}

pub fn resolve_stem_direction(
    staff_steps: &[i32],
    voice: VoiceLane,
    forced_direction: Option<StemDirection>,
) -> StemDirection {
    if let Some(direction) = forced_direction {
        return direction;
    }
    match voice {
        VoiceLane::Upper => StemDirection::Up,
        VoiceLane::Lower => StemDirection::Down,
        VoiceLane::Single => {
            let mut max_above: i32 = -1;
            let mut max_below: i32 = -1;
            for &step in staff_steps {
                let delta = step - STAFF_MIDDLE_LINE_STEP;
                if delta >= 0 {
                    if delta > max_above {
                        max_above = delta;
                    }
                } else {
                    let dist = delta.saturating_abs();
                    if dist > max_below {
                        max_below = dist;
                    }
                }
            }
            if max_above >= max_below {
                StemDirection::Down
            } else {
                StemDirection::Up
            }
        }
    }
}

pub fn clamp_beam_slope(raw_slope: f64, max_slope: f64) -> (f64, bool) {
    if !raw_slope.is_finite() {
        return (0.0, true);
    }
    let limit = if max_slope.is_finite() && max_slope >= 0.0 {
        max_slope
    } else {
        0.0
    };
    if raw_slope > limit {
        (limit, true)
    } else if raw_slope < -limit {
        (-limit, true)
    } else {
        (raw_slope, false)
    }
}

pub fn is_contour_forced_flat(pitches: &[i32]) -> bool {
    if pitches.len() < 2 {
        return true;
    }
    let first = pitches[0];
    if pitches.iter().all(|&p| p == first) {
        return true;
    }
    if pitches.len() >= 3 {
        let mut has_up = false;
        let mut has_down = false;
        for window in pitches.windows(2) {
            if window[1] > window[0] {
                has_up = true;
            } else if window[1] < window[0] {
                has_down = true;
            }
        }
        let last = pitches[pitches.len() - 1];
        if has_up && has_down && first == last {
            return true;
        }
    }
    false
}

pub fn build_notehead_placements(
    input: &ChordStemInput,
    direction: StemDirection,
    config: &BeamStemSpecConfig,
) -> Vec<NoteheadPlacement> {
    let mut sorted_steps = input.staff_steps.clone();
    sorted_steps.sort_unstable();

    let mut placements = Vec::with_capacity(sorted_steps.len());
    let mut prev_step: Option<i32> = None;
    let mut prev_shifted = false;

    for step in sorted_steps {
        let is_second = match prev_step {
            Some(prev) => step.saturating_sub(prev) == 1,
            None => false,
        };
        let shifted = is_second && !prev_shifted;
        let x_offset_sp = if shifted {
            match direction {
                StemDirection::Up => config.notehead_width_sp,
                StemDirection::Down => -config.notehead_width_sp,
            }
        } else {
            0.0
        };
        let dot_y_offset_sp = if input.dotted && step % 2 == 0 {
            config.dot_line_avoid_offset_sp
        } else {
            0.0
        };
        placements.push(NoteheadPlacement {
            staff_step: step,
            x_offset_sp,
            y_sp: step_to_y_sp(step),
            dot_y_offset_sp,
            accidental_column: None,
            accidental_x_offset_sp: 0.0,
        });
        prev_step = Some(step);
        prev_shifted = shifted;
    }

    if input.has_accidental {
        pack_accidental_columns(&mut placements, config.accidental_column_step_sp);
    }

    placements
}

fn pack_accidental_columns(noteheads: &mut [NoteheadPlacement], column_step_sp: f64) {
    let mut indices: Vec<usize> = (0..noteheads.len()).collect();
    indices.sort_by(|&a, &b| noteheads[b].staff_step.cmp(&noteheads[a].staff_step));

    let mut column_last_steps: Vec<i32> = Vec::new();
    for idx in indices {
        let step = noteheads[idx].staff_step;
        let mut assigned: Option<usize> = None;
        for (col_idx, last_step) in column_last_steps.iter_mut().enumerate() {
            if last_step.saturating_sub(step) >= ACCIDENTAL_MIN_VERTICAL_STEPS {
                *last_step = step;
                assigned = Some(col_idx);
                break;
            }
        }
        let col = match assigned {
            Some(c) => c,
            None => {
                let c = column_last_steps.len();
                column_last_steps.push(step);
                c
            }
        };
        noteheads[idx].accidental_column = Some(col);
        noteheads[idx].accidental_x_offset_sp = -((col + 1) as f64) * column_step_sp;
    }
}

pub fn solve_score_beam_stem_layout(
    config: &BeamStemSpecConfig,
    events: &[ChordStemInput],
    beam_groups: &[BeamGroupSpec],
    tuplets: &[TupletGroupSpec],
) -> Result<ScoreBeamStemSnapshot, ScoreBeamStemSpecError> {
    config.validate()?;

    let mut event_map: BTreeMap<u64, &ChordStemInput> = BTreeMap::new();
    for event in events {
        if event.staff_steps.is_empty() {
            return Err(ScoreBeamStemSpecError::EmptyChordSteps {
                event_id: event.event_id,
            });
        }
        for &step in &event.staff_steps {
            if step.saturating_abs() > MAX_ABS_STAFF_STEP {
                return Err(ScoreBeamStemSpecError::StaffStepOutOfRange {
                    event_id: event.event_id,
                    step,
                });
            }
        }
        if !event.x_sp.is_finite() {
            return Err(ScoreBeamStemSpecError::InvalidEventCoord {
                event_id: event.event_id,
            });
        }
        if event.beam_level > MAX_BEAM_LEVEL {
            return Err(ScoreBeamStemSpecError::InvalidBeamLevel {
                event_id: event.event_id,
                level: event.beam_level,
            });
        }
        if event_map.insert(event.event_id, event).is_some() {
            return Err(ScoreBeamStemSpecError::DuplicateEventId {
                event_id: event.event_id,
            });
        }
    }

    let mut stem_map: BTreeMap<u64, StemLayout> = BTreeMap::new();
    for (&event_id, &event) in &event_map {
        let direction =
            resolve_stem_direction(&event.staff_steps, event.voice, event.forced_direction);
        let noteheads = build_notehead_placements(event, direction, config);
        let (min_y, max_y) = notehead_y_bounds(&noteheads);
        let (start_y_sp, tip_y_sp) = match direction {
            StemDirection::Up => (min_y, max_y + config.default_stem_length_sp),
            StemDirection::Down => (max_y, min_y - config.default_stem_length_sp),
        };
        let stem_anchor_x = match direction {
            StemDirection::Up => event.x_sp + config.notehead_width_sp * 0.5,
            StemDirection::Down => event.x_sp - config.notehead_width_sp * 0.5,
        };
        stem_map.insert(
            event_id,
            StemLayout {
                event_id,
                voice: event.voice,
                direction,
                base_x_sp: event.x_sp,
                voice_x_offset_sp: 0.0,
                stem_x_sp: stem_anchor_x,
                start_y_sp,
                tip_y_sp,
                length_sp: (tip_y_sp - start_y_sp).abs(),
                beam_level: event.beam_level,
                noteheads,
            },
        );
    }

    apply_two_voice_collision_offsets(&mut stem_map, config.voice_collision_offset_sp);

    let mut seen_beam_groups: BTreeSet<u64> = BTreeSet::new();
    let mut claimed_beam_events: BTreeSet<u64> = BTreeSet::new();
    let mut beams: Vec<BeamSegmentLayout> = Vec::with_capacity(beam_groups.len());

    let mut sorted_groups: Vec<&BeamGroupSpec> = beam_groups.iter().collect();
    sorted_groups.sort_by_key(|group| group.group_id);

    for group in sorted_groups {
        if !seen_beam_groups.insert(group.group_id) {
            return Err(ScoreBeamStemSpecError::DuplicateBeamGroupId {
                group_id: group.group_id,
            });
        }
        if group.member_event_ids.len() < 2 {
            return Err(ScoreBeamStemSpecError::BeamGroupTooSmall {
                group_id: group.group_id,
                count: group.member_event_ids.len(),
            });
        }
        let mut member_ids = group.member_event_ids.clone();
        member_ids.sort_by(|&a, &b| {
            let xa = stem_map.get(&a).map(|s| s.stem_x_sp).unwrap_or(0.0);
            let xb = stem_map.get(&b).map(|s| s.stem_x_sp).unwrap_or(0.0);
            xa.total_cmp(&xb).then_with(|| a.cmp(&b))
        });

        let mut max_beam_count: u8 = 0;
        let mut up_votes: usize = 0;
        let mut down_votes: usize = 0;
        let mut outer_pitches: Vec<i32> = Vec::with_capacity(member_ids.len());

        for &eid in &member_ids {
            let stem = stem_map
                .get(&eid)
                .ok_or(ScoreBeamStemSpecError::BeamEventNotFound {
                    group_id: group.group_id,
                    event_id: eid,
                })?;
            if stem.beam_level == 0 {
                return Err(ScoreBeamStemSpecError::BeamEventNotFlagged {
                    group_id: group.group_id,
                    event_id: eid,
                });
            }
            if !claimed_beam_events.insert(eid) {
                return Err(ScoreBeamStemSpecError::BeamEventReused {
                    group_id: group.group_id,
                    event_id: eid,
                });
            }
            if stem.beam_level > max_beam_count {
                max_beam_count = stem.beam_level;
            }
            match stem.direction {
                StemDirection::Up => up_votes += 1,
                StemDirection::Down => down_votes += 1,
            }
            let representative_step = match stem.direction {
                StemDirection::Up => stem
                    .noteheads
                    .last()
                    .map(|n| n.staff_step)
                    .unwrap_or(STAFF_MIDDLE_LINE_STEP),
                StemDirection::Down => stem
                    .noteheads
                    .first()
                    .map(|n| n.staff_step)
                    .unwrap_or(STAFF_MIDDLE_LINE_STEP),
            };
            outer_pitches.push(representative_step);
        }

        let group_direction = if down_votes >= up_votes {
            StemDirection::Down
        } else {
            StemDirection::Up
        };

        let mut points: Vec<(f64, f64)> = Vec::with_capacity(member_ids.len());
        for &eid in &member_ids {
            if let Some(stem) = stem_map.get_mut(&eid) {
                stem.direction = group_direction;
                let (min_y, max_y) = notehead_y_bounds(&stem.noteheads);
                let (start_y_sp, tip_y_sp) = match group_direction {
                    StemDirection::Up => (min_y, max_y + config.default_stem_length_sp),
                    StemDirection::Down => (max_y, min_y - config.default_stem_length_sp),
                };
                stem.start_y_sp = start_y_sp;
                stem.tip_y_sp = tip_y_sp;
                stem.stem_x_sp = match group_direction {
                    StemDirection::Up => {
                        stem.base_x_sp + stem.voice_x_offset_sp + config.notehead_width_sp * 0.5
                    }
                    StemDirection::Down => {
                        stem.base_x_sp + stem.voice_x_offset_sp - config.notehead_width_sp * 0.5
                    }
                };
                points.push((stem.stem_x_sp, tip_y_sp));
            }
        }

        let forced_flat = is_contour_forced_flat(&outer_pitches);
        let raw_slope = linear_regression_slope(&points);
        let (slope, clamped) = if forced_flat {
            (0.0, false)
        } else {
            clamp_beam_slope(raw_slope, config.max_beam_slope)
        };

        let start_x = points[0].0;
        let end_x = points[points.len() - 1].0;
        let mean_x = points.iter().map(|p| p.0).sum::<f64>() / points.len() as f64;
        let mean_y = points.iter().map(|p| p.1).sum::<f64>() / points.len() as f64;
        let mut intercept = mean_y - slope * mean_x;

        let mut required_shift = 0.0_f64;
        for &eid in &member_ids {
            if let Some(stem) = stem_map.get(&eid) {
                let beam_y = slope * stem.stem_x_sp + intercept;
                match group_direction {
                    StemDirection::Up => {
                        let (_, max_head_y) = notehead_y_bounds(&stem.noteheads);
                        let min_beam_y = max_head_y + config.min_stem_length_sp;
                        if beam_y < min_beam_y {
                            let shift = min_beam_y - beam_y;
                            if shift > required_shift {
                                required_shift = shift;
                            }
                        }
                    }
                    StemDirection::Down => {
                        let (min_head_y, _) = notehead_y_bounds(&stem.noteheads);
                        let max_beam_y = min_head_y - config.min_stem_length_sp;
                        if beam_y > max_beam_y {
                            let shift = max_beam_y - beam_y;
                            if shift < required_shift {
                                required_shift = shift;
                            }
                        }
                    }
                }
            }
        }
        intercept += required_shift;

        for &eid in &member_ids {
            if let Some(stem) = stem_map.get_mut(&eid) {
                let new_tip = slope * stem.stem_x_sp + intercept;
                stem.tip_y_sp = new_tip;
                stem.length_sp = (stem.tip_y_sp - stem.start_y_sp).abs();
            }
        }

        let start_y = slope * start_x + intercept;
        let end_y = slope * end_x + intercept;
        beams.push(BeamSegmentLayout {
            group_id: group.group_id,
            member_event_ids: member_ids,
            direction: group_direction,
            start_x_sp: normalize_zero(start_x),
            end_x_sp: normalize_zero(end_x),
            start_y_sp: normalize_zero(start_y),
            end_y_sp: normalize_zero(end_y),
            raw_slope: normalize_zero(raw_slope),
            slope: normalize_zero(slope),
            clamped,
            forced_flat,
            beam_count: max_beam_count,
            thickness_sp: config.beam_thickness_sp,
            gap_sp: config.beam_gap_sp,
        });
    }

    let mut seen_tuplet_groups: BTreeSet<u64> = BTreeSet::new();
    let mut tuplets_out: Vec<TupletBracketLayout> = Vec::with_capacity(tuplets.len());
    let mut sorted_tuplets: Vec<&TupletGroupSpec> = tuplets.iter().collect();
    sorted_tuplets.sort_by_key(|t| t.group_id);

    for tuplet in sorted_tuplets {
        if !seen_tuplet_groups.insert(tuplet.group_id) {
            return Err(ScoreBeamStemSpecError::DuplicateTupletGroupId {
                group_id: tuplet.group_id,
            });
        }
        if tuplet.actual_notes < 2
            || tuplet.actual_notes > MAX_TUPLET_ACTUAL
            || tuplet.normal_notes < 1
            || tuplet.normal_notes > MAX_TUPLET_NORMAL
        {
            return Err(ScoreBeamStemSpecError::InvalidTupletRatio {
                group_id: tuplet.group_id,
                actual: tuplet.actual_notes,
                normal: tuplet.normal_notes,
            });
        }
        if tuplet.base_duration_ticks == 0 {
            return Err(ScoreBeamStemSpecError::InvalidTupletDuration {
                group_id: tuplet.group_id,
            });
        }
        if tuplet.member_event_ids.len() != tuplet.actual_notes as usize {
            return Err(ScoreBeamStemSpecError::TupletMemberCountMismatch {
                group_id: tuplet.group_id,
                expected: tuplet.actual_notes as usize,
                found: tuplet.member_event_ids.len(),
            });
        }
        let total_duration_ticks = u64::from(tuplet.normal_notes)
            .checked_mul(tuplet.base_duration_ticks)
            .ok_or(ScoreBeamStemSpecError::DurationOverflow {
                group_id: tuplet.group_id,
            })?;

        let mut member_set: BTreeSet<u64> = BTreeSet::new();
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_tip_y = f64::INFINITY;
        let mut max_tip_y = f64::NEG_INFINITY;
        let mut up_count: usize = 0;
        let mut down_count: usize = 0;

        for &eid in &tuplet.member_event_ids {
            if !member_set.insert(eid) {
                return Err(ScoreBeamStemSpecError::TupletEventReused {
                    group_id: tuplet.group_id,
                    event_id: eid,
                });
            }
            let stem = stem_map
                .get(&eid)
                .ok_or(ScoreBeamStemSpecError::TupletEventNotFound {
                    group_id: tuplet.group_id,
                    event_id: eid,
                })?;
            if stem.stem_x_sp < min_x {
                min_x = stem.stem_x_sp;
            }
            if stem.stem_x_sp > max_x {
                max_x = stem.stem_x_sp;
            }
            if stem.tip_y_sp < min_tip_y {
                min_tip_y = stem.tip_y_sp;
            }
            if stem.tip_y_sp > max_tip_y {
                max_tip_y = stem.tip_y_sp;
            }
            match stem.direction {
                StemDirection::Up => up_count += 1,
                StemDirection::Down => down_count += 1,
            }
        }

        let direction = if up_count >= down_count {
            StemDirection::Up
        } else {
            StemDirection::Down
        };
        let bracket_y_sp = match direction {
            StemDirection::Up => max_tip_y + 1.0,
            StemDirection::Down => min_tip_y - 1.0,
        };
        let label_text = match tuplet.label_mode {
            TupletLabelMode::NumberOnly => format!("{}", tuplet.actual_notes),
            TupletLabelMode::Ratio => format!("{}:{}", tuplet.actual_notes, tuplet.normal_notes),
            TupletLabelMode::Hidden => String::new(),
        };

        tuplets_out.push(TupletBracketLayout {
            group_id: tuplet.group_id,
            actual_notes: tuplet.actual_notes,
            normal_notes: tuplet.normal_notes,
            total_duration_ticks,
            start_x_sp: normalize_zero(min_x),
            end_x_sp: normalize_zero(max_x),
            bracket_y_sp: normalize_zero(bracket_y_sp),
            direction,
            bracket_visible: tuplet.bracket_visible,
            label_text,
        });
    }

    let stems: Vec<StemLayout> = stem_map.into_values().collect();
    let mut snapshot = ScoreBeamStemSnapshot {
        version: SCORE_BEAM_STEM_SPEC_VERSION,
        stems,
        beams,
        tuplets: tuplets_out,
        layout_hash: 0,
    };
    let canonical = snapshot.to_canonical_text();
    snapshot.layout_hash = fnv1a_64(canonical.as_bytes());
    Ok(snapshot)
}

fn apply_two_voice_collision_offsets(
    stem_map: &mut BTreeMap<u64, StemLayout>,
    voice_offset_sp: f64,
) {
    let ids: Vec<u64> = stem_map.keys().copied().collect();
    for i in 0..ids.len() {
        for j in (i + 1)..ids.len() {
            let id_a = ids[i];
            let id_b = ids[j];
            let (same_x, voices_opposite, collide) = {
                let Some(a) = stem_map.get(&id_a) else {
                    continue;
                };
                let Some(b) = stem_map.get(&id_b) else {
                    continue;
                };
                let same_x = (a.base_x_sp - b.base_x_sp).abs() <= COORD_EPS;
                let opposite = matches!(
                    (a.voice, b.voice),
                    (VoiceLane::Upper, VoiceLane::Lower) | (VoiceLane::Lower, VoiceLane::Upper)
                );
                let mut collide = false;
                if same_x && opposite {
                    for ha in &a.noteheads {
                        for hb in &b.noteheads {
                            if ha.staff_step.saturating_sub(hb.staff_step).saturating_abs() <= 1 {
                                collide = true;
                                break;
                            }
                        }
                        if collide {
                            break;
                        }
                    }
                }
                (same_x, opposite, collide)
            };

            if same_x && voices_opposite && collide {
                let target_id = match stem_map.get(&id_a).map(|s| s.voice) {
                    Some(VoiceLane::Lower) => id_a,
                    _ => id_b,
                };
                if let Some(stem) = stem_map.get_mut(&target_id) {
                    stem.voice_x_offset_sp = voice_offset_sp;
                    stem.stem_x_sp = stem.base_x_sp
                        + stem.voice_x_offset_sp
                        + match stem.direction {
                            StemDirection::Up => 0.59,
                            StemDirection::Down => -0.59,
                        };
                }
            }
        }
    }
}

fn notehead_y_bounds(noteheads: &[NoteheadPlacement]) -> (f64, f64) {
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for head in noteheads {
        if head.y_sp < min_y {
            min_y = head.y_sp;
        }
        if head.y_sp > max_y {
            max_y = head.y_sp;
        }
    }
    if !min_y.is_finite() || !max_y.is_finite() {
        (0.0, 0.0)
    } else {
        (min_y, max_y)
    }
}

fn linear_regression_slope(points: &[(f64, f64)]) -> f64 {
    if points.len() < 2 {
        return 0.0;
    }
    let n = points.len() as f64;
    let mean_x = points.iter().map(|p| p.0).sum::<f64>() / n;
    let mean_y = points.iter().map(|p| p.1).sum::<f64>() / n;
    let mut num = 0.0_f64;
    let mut den = 0.0_f64;
    for &(x, y) in points {
        let dx = x - mean_x;
        num += dx * (y - mean_y);
        den += dx * dx;
    }
    if den.abs() <= COORD_EPS {
        0.0
    } else {
        num / den
    }
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn fmt_q(value: f64) -> i64 {
    (normalize_zero(value) * 10_000.0).round() as i64
}

fn voice_code(voice: VoiceLane) -> u8 {
    match voice {
        VoiceLane::Single => 0,
        VoiceLane::Upper => 1,
        VoiceLane::Lower => 2,
    }
}

fn dir_code(direction: StemDirection) -> u8 {
    match direction {
        StemDirection::Up => 1,
        StemDirection::Down => 2,
    }
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
