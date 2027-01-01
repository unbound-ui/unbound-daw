use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_SLOPE: f64 = 0.25;
const DEFAULT_SLOPE_DAMPING: f64 = 0.55;
const DEFAULT_MIN_STEM_SP: f64 = 2.5;
const DEFAULT_NORMAL_STEM_SP: f64 = 3.5;
const DEFAULT_MAX_STEM_SP: f64 = 7.0;
const DEFAULT_BEAM_THICKNESS_SP: f64 = 0.5;
const DEFAULT_BEAM_GAP_SP: f64 = 0.25;
const DEFAULT_STUB_LENGTH_SP: f64 = 1.0;
const TICKS_PER_EIGHTH: u32 = 8;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq)]
pub enum BeamGroupingError {
    UnsupportedTimeSignature { numerator: u8, denominator: u8 },
    InvalidCustomGrouping { numerator: u8, sum: u32 },
    InvalidConfig { field: &'static str },
    DuplicateNoteId { id: String },
    EmptyNoteId,
    InvalidNoteDuration { id: String, level: u8 },
    NonMonotonicOnset { id: String },
    NonFiniteCoordinate { id: String },
    EmptyMeasure,
    MeasureOverflow { id: String },
}

impl BeamGroupingError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::UnsupportedTimeSignature {
                numerator,
                denominator,
            } => format!("不支持的拍号：{numerator}/{denominator}"),
            Self::InvalidCustomGrouping { numerator, sum } => {
                format!("自定义连杠分组总拍数 {sum} 与拍号分子 {numerator} 不一致")
            }
            Self::InvalidConfig { field } => {
                format!("排版配置参数无效：{field}")
            }
            Self::DuplicateNoteId { id } => {
                format!("存在重复的音符标识：{id}")
            }
            Self::EmptyNoteId => String::from("音符标识不能为空"),
            Self::InvalidNoteDuration { id, level } => {
                format!("音符 {id} 的符尾层级 {level} 无效或时值非正")
            }
            Self::NonMonotonicOnset { id } => {
                format!("音符 {id} 的起始时刻未按单调非递减排列")
            }
            Self::NonFiniteCoordinate { id } => {
                format!("音符 {id} 的横纵坐标包含非有限数值")
            }
            Self::EmptyMeasure => String::from("小节音符序列不能为空"),
            Self::MeasureOverflow { id } => {
                format!("音符 {id} 超出小节总时值范围")
            }
        }
    }
}

impl fmt::Display for BeamGroupingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl Error for BeamGroupingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FiveEightPattern {
    TwoPlusThree,
    ThreePlusTwo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SevenEightPattern {
    TwoTwoThree,
    ThreeTwoTwo,
    TwoThreeTwo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SupportedTimeSignature {
    FourFour,
    ThreeFour,
    SixEight,
    FiveEight(FiveEightPattern),
    SevenEight(SevenEightPattern),
}

impl SupportedTimeSignature {
    pub fn from_ratio(numerator: u8, denominator: u8) -> Result<Self, BeamGroupingError> {
        match (numerator, denominator) {
            (4, 4) => Ok(Self::FourFour),
            (3, 4) => Ok(Self::ThreeFour),
            (6, 8) => Ok(Self::SixEight),
            (5, 8) => Ok(Self::FiveEight(FiveEightPattern::TwoPlusThree)),
            (7, 8) => Ok(Self::SevenEight(SevenEightPattern::TwoTwoThree)),
            _ => Err(BeamGroupingError::UnsupportedTimeSignature {
                numerator,
                denominator,
            }),
        }
    }

    pub fn numerator(self) -> u8 {
        match self {
            Self::FourFour => 4,
            Self::ThreeFour => 3,
            Self::SixEight => 6,
            Self::FiveEight(_) => 5,
            Self::SevenEight(_) => 7,
        }
    }

    pub fn denominator(self) -> u8 {
        match self {
            Self::FourFour | Self::ThreeFour => 4,
            Self::SixEight | Self::FiveEight(_) | Self::SevenEight(_) => 8,
        }
    }

    pub fn measure_ticks(self) -> u32 {
        match self {
            Self::FourFour => 8 * TICKS_PER_EIGHTH,
            Self::ThreeFour => 6 * TICKS_PER_EIGHTH,
            Self::SixEight => 6 * TICKS_PER_EIGHTH,
            Self::FiveEight(_) => 5 * TICKS_PER_EIGHTH,
            Self::SevenEight(_) => 7 * TICKS_PER_EIGHTH,
        }
    }

    pub fn primary_group_eighths(self, four_four_quarter_groups: bool) -> Vec<u8> {
        match self {
            Self::FourFour => {
                if four_four_quarter_groups {
                    vec![2, 2, 2, 2]
                } else {
                    vec![4, 4]
                }
            }
            Self::ThreeFour => vec![2, 2, 2],
            Self::SixEight => vec![3, 3],
            Self::FiveEight(FiveEightPattern::TwoPlusThree) => vec![2, 3],
            Self::FiveEight(FiveEightPattern::ThreePlusTwo) => vec![3, 2],
            Self::SevenEight(SevenEightPattern::TwoTwoThree) => vec![2, 2, 3],
            Self::SevenEight(SevenEightPattern::ThreeTwoTwo) => vec![3, 2, 2],
            Self::SevenEight(SevenEightPattern::TwoThreeTwo) => vec![2, 3, 2],
        }
    }

    pub fn secondary_sub_beat_ticks(self) -> u32 {
        match self {
            Self::FourFour | Self::ThreeFour => 2 * TICKS_PER_EIGHTH,
            Self::SixEight | Self::FiveEight(_) | Self::SevenEight(_) => TICKS_PER_EIGHTH,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteValue {
    QuarterOrLonger,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
}

impl NoteValue {
    pub fn beam_level(self) -> u8 {
        match self {
            Self::QuarterOrLonger => 0,
            Self::Eighth => 1,
            Self::Sixteenth => 2,
            Self::ThirtySecond => 3,
            Self::SixtyFourth => 4,
        }
    }

    pub fn ticks(self) -> u32 {
        match self {
            Self::QuarterOrLonger => 2 * TICKS_PER_EIGHTH,
            Self::Eighth => TICKS_PER_EIGHTH,
            Self::Sixteenth => TICKS_PER_EIGHTH / 2,
            Self::ThirtySecond => TICKS_PER_EIGHTH / 4,
            Self::SixtyFourth => TICKS_PER_EIGHTH / 8,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamNoteInput {
    pub id: String,
    pub onset_ticks: u32,
    pub duration_ticks: u32,
    pub value: NoteValue,
    pub is_rest: bool,
    pub x_sp: f64,
    pub staff_step_half_sp: i16,
    pub voice_index: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StubDirection {
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamSpecConfig {
    pub max_slope: f64,
    pub slope_damping: f64,
    pub min_stem_length_sp: f64,
    pub normal_stem_length_sp: f64,
    pub max_stem_length_sp: f64,
    pub beam_thickness_sp: f64,
    pub beam_gap_sp: f64,
    pub stub_length_sp: f64,
    pub four_four_quarter_groups: bool,
    pub break_secondary_at_sub_beat: bool,
    pub flatten_concave_contours: bool,
    pub tie_break_down: bool,
}

impl Default for BeamSpecConfig {
    fn default() -> Self {
        Self {
            max_slope: DEFAULT_MAX_SLOPE,
            slope_damping: DEFAULT_SLOPE_DAMPING,
            min_stem_length_sp: DEFAULT_MIN_STEM_SP,
            normal_stem_length_sp: DEFAULT_NORMAL_STEM_SP,
            max_stem_length_sp: DEFAULT_MAX_STEM_SP,
            beam_thickness_sp: DEFAULT_BEAM_THICKNESS_SP,
            beam_gap_sp: DEFAULT_BEAM_GAP_SP,
            stub_length_sp: DEFAULT_STUB_LENGTH_SP,
            four_four_quarter_groups: false,
            break_secondary_at_sub_beat: true,
            flatten_concave_contours: true,
            tie_break_down: true,
        }
    }
}

impl BeamSpecConfig {
    pub fn validate(&self) -> Result<(), BeamGroupingError> {
        if !self.max_slope.is_finite() || self.max_slope < 0.0 || self.max_slope > 1.0 {
            return Err(BeamGroupingError::InvalidConfig { field: "max_slope" });
        }
        if !self.slope_damping.is_finite() || self.slope_damping <= 0.0 || self.slope_damping > 1.0
        {
            return Err(BeamGroupingError::InvalidConfig {
                field: "slope_damping",
            });
        }
        if !self.min_stem_length_sp.is_finite() || self.min_stem_length_sp <= 0.0 {
            return Err(BeamGroupingError::InvalidConfig {
                field: "min_stem_length_sp",
            });
        }
        if !self.normal_stem_length_sp.is_finite()
            || self.normal_stem_length_sp < self.min_stem_length_sp
        {
            return Err(BeamGroupingError::InvalidConfig {
                field: "normal_stem_length_sp",
            });
        }
        if !self.max_stem_length_sp.is_finite()
            || self.max_stem_length_sp < self.normal_stem_length_sp
        {
            return Err(BeamGroupingError::InvalidConfig {
                field: "max_stem_length_sp",
            });
        }
        if !self.beam_thickness_sp.is_finite() || self.beam_thickness_sp <= 0.0 {
            return Err(BeamGroupingError::InvalidConfig {
                field: "beam_thickness_sp",
            });
        }
        if !self.beam_gap_sp.is_finite() || self.beam_gap_sp < 0.0 {
            return Err(BeamGroupingError::InvalidConfig {
                field: "beam_gap_sp",
            });
        }
        if !self.stub_length_sp.is_finite() || self.stub_length_sp <= 0.0 {
            return Err(BeamGroupingError::InvalidConfig {
                field: "stub_length_sp",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SecondaryBeamSpan {
    pub level: u8,
    pub start_note_id: String,
    pub end_note_id: String,
    pub broken_at_boundary: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FractionalBeamStub {
    pub level: u8,
    pub note_id: String,
    pub direction: StubDirection,
    pub length_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteStemGeometry {
    pub note_id: String,
    pub x_sp: f64,
    pub notehead_y_sp: f64,
    pub beam_y_sp: f64,
    pub stem_length_sp: f64,
    pub clamped_to_min: bool,
    pub clamped_to_max: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamGroupPlan {
    pub group_index: usize,
    pub voice_index: u8,
    pub primary_bucket: usize,
    pub note_ids: Vec<String>,
    pub stem_direction: StemDirection,
    pub raw_slope: f64,
    pub clamped_slope: f64,
    pub slope_clamped: bool,
    pub flattened_concave: bool,
    pub max_beam_level: u8,
    pub beam_stack_height_sp: f64,
    pub stems: Vec<NoteStemGeometry>,
    pub secondary_spans: Vec<SecondaryBeamSpan>,
    pub fractional_stubs: Vec<FractionalBeamStub>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamLayoutReport {
    pub time_signature: SupportedTimeSignature,
    pub primary_group_eighths: Vec<u8>,
    pub groups: Vec<BeamGroupPlan>,
    pub ungrouped_note_ids: Vec<String>,
    pub checksum_fnv1a64: u64,
}

pub fn compute_beam_stack_height_sp(max_level: u8, config: &BeamSpecConfig) -> f64 {
    if max_level == 0 {
        return 0.0;
    }
    let levels = f64::from(max_level);
    let gaps = f64::from(max_level.saturating_sub(1));
    levels * config.beam_thickness_sp + gaps * config.beam_gap_sp
}

pub fn resolve_primary_boundaries(
    time_signature: SupportedTimeSignature,
    custom_eighths: Option<&[u8]>,
    four_four_quarter_groups: bool,
) -> Result<Vec<u8>, BeamGroupingError> {
    if let Some(custom) = custom_eighths {
        let sum: u32 = custom.iter().map(|v| u32::from(*v)).sum();
        let target_eighths = time_signature.measure_ticks() / TICKS_PER_EIGHTH;
        if sum != target_eighths || custom.contains(&0) {
            return Err(BeamGroupingError::InvalidCustomGrouping {
                numerator: time_signature.numerator(),
                sum,
            });
        }
        return Ok(custom.to_vec());
    }
    Ok(time_signature.primary_group_eighths(four_four_quarter_groups))
}

pub fn choose_stem_direction(notes: &[&BeamNoteInput], tie_break_down: bool) -> StemDirection {
    let mut farthest_abs: i16 = -1;
    let mut farthest_signed: i16 = 0;
    for note in notes {
        let dist = note.staff_step_half_sp.saturating_abs();
        if dist > farthest_abs {
            farthest_abs = dist;
            farthest_signed = note.staff_step_half_sp;
        }
    }
    if farthest_signed > 0 {
        StemDirection::Down
    } else if farthest_signed < 0 {
        StemDirection::Up
    } else if tie_break_down {
        StemDirection::Down
    } else {
        StemDirection::Up
    }
}

pub fn is_concave_contour(notes: &[&BeamNoteInput], direction: StemDirection) -> bool {
    if notes.len() < 3 {
        return false;
    }
    let first_y = f64::from(notes[0].staff_step_half_sp) * 0.5;
    let last_y = f64::from(notes[notes.len() - 1].staff_step_half_sp) * 0.5;
    let min_outer = first_y.min(last_y);
    let max_outer = first_y.max(last_y);
    for note in &notes[1..notes.len() - 1] {
        let y = f64::from(note.staff_step_half_sp) * 0.5;
        match direction {
            StemDirection::Up => {
                if y > max_outer + 1e-6 {
                    return true;
                }
            }
            StemDirection::Down => {
                if y < min_outer - 1e-6 {
                    return true;
                }
            }
        }
    }
    false
}

fn primary_bucket_for_tick(onset_ticks: u32, group_eighths: &[u8]) -> usize {
    let mut cursor = 0_u32;
    for (idx, count) in group_eighths.iter().enumerate() {
        let end = cursor + u32::from(*count) * TICKS_PER_EIGHTH;
        if onset_ticks < end {
            return idx;
        }
        cursor = end;
    }
    group_eighths.len().saturating_sub(1)
}

fn sub_beat_index(onset_ticks: u32, sub_beat_ticks: u32) -> u32 {
    if sub_beat_ticks == 0 {
        return 0;
    }
    onset_ticks / sub_beat_ticks
}

fn validate_notes(notes: &[BeamNoteInput], measure_ticks: u32) -> Result<(), BeamGroupingError> {
    if notes.is_empty() {
        return Err(BeamGroupingError::EmptyMeasure);
    }
    let mut seen_ids = BTreeSet::new();
    let mut last_onset_by_voice: BTreeMap<u8, u32> = BTreeMap::new();
    for note in notes {
        if note.id.trim().is_empty() {
            return Err(BeamGroupingError::EmptyNoteId);
        }
        if !seen_ids.insert(note.id.as_str()) {
            return Err(BeamGroupingError::DuplicateNoteId {
                id: note.id.clone(),
            });
        }
        if note.duration_ticks == 0 || note.value.beam_level() > 4 {
            return Err(BeamGroupingError::InvalidNoteDuration {
                id: note.id.clone(),
                level: note.value.beam_level(),
            });
        }
        if !note.x_sp.is_finite() {
            return Err(BeamGroupingError::NonFiniteCoordinate {
                id: note.id.clone(),
            });
        }
        if let Some(prev) = last_onset_by_voice.get(&note.voice_index)
            && note.onset_ticks < *prev
        {
            return Err(BeamGroupingError::NonMonotonicOnset {
                id: note.id.clone(),
            });
        }
        last_onset_by_voice.insert(note.voice_index, note.onset_ticks);
        let end = note.onset_ticks.saturating_add(note.duration_ticks);
        if end > measure_ticks {
            return Err(BeamGroupingError::MeasureOverflow {
                id: note.id.clone(),
            });
        }
    }
    Ok(())
}

fn build_secondary_and_stubs(
    notes: &[&BeamNoteInput],
    max_level: u8,
    sub_beat_ticks: u32,
    break_at_sub_beat: bool,
    stub_length_sp: f64,
) -> (Vec<SecondaryBeamSpan>, Vec<FractionalBeamStub>) {
    let mut spans = Vec::new();
    let mut stubs = Vec::new();
    if max_level < 2 {
        return (spans, stubs);
    }
    for level in 2..=max_level {
        let mut idx = 0_usize;
        while idx < notes.len() {
            if notes[idx].value.beam_level() < level {
                idx += 1;
                continue;
            }
            let start = idx;
            let mut end = idx;
            let mut broken = false;
            while end + 1 < notes.len() && notes[end + 1].value.beam_level() >= level {
                if break_at_sub_beat
                    && sub_beat_index(notes[end].onset_ticks, sub_beat_ticks)
                        != sub_beat_index(notes[end + 1].onset_ticks, sub_beat_ticks)
                {
                    broken = true;
                    break;
                }
                end += 1;
            }
            if end > start {
                spans.push(SecondaryBeamSpan {
                    level,
                    start_note_id: notes[start].id.clone(),
                    end_note_id: notes[end].id.clone(),
                    broken_at_boundary: broken,
                });
            } else {
                let dir = if start == 0 {
                    StubDirection::Right
                } else if start + 1 == notes.len() {
                    StubDirection::Left
                } else {
                    let cur_sub = sub_beat_index(notes[start].onset_ticks, sub_beat_ticks);
                    let prev_sub = sub_beat_index(notes[start - 1].onset_ticks, sub_beat_ticks);
                    let next_sub = sub_beat_index(notes[start + 1].onset_ticks, sub_beat_ticks);
                    if cur_sub == prev_sub && cur_sub != next_sub {
                        StubDirection::Left
                    } else if cur_sub == next_sub && cur_sub != prev_sub {
                        StubDirection::Right
                    } else if notes[start].onset_ticks % sub_beat_ticks == 0 {
                        StubDirection::Right
                    } else {
                        StubDirection::Left
                    }
                };
                stubs.push(FractionalBeamStub {
                    level,
                    note_id: notes[start].id.clone(),
                    direction: dir,
                    length_sp: stub_length_sp,
                });
            }
            idx = end + 1;
        }
    }
    (spans, stubs)
}

fn solve_group_geometry(
    group_index: usize,
    voice_index: u8,
    primary_bucket: usize,
    notes: &[&BeamNoteInput],
    sub_beat_ticks: u32,
    config: &BeamSpecConfig,
) -> BeamGroupPlan {
    let stem_direction = choose_stem_direction(notes, config.tie_break_down);
    let mut max_beam_level = 1_u8;
    for note in notes {
        let lvl = note.value.beam_level();
        if lvl > max_beam_level {
            max_beam_level = lvl;
        }
    }
    let beam_stack_height_sp = compute_beam_stack_height_sp(max_beam_level, config);

    let first = notes[0];
    let last = notes[notes.len() - 1];
    let first_y = f64::from(first.staff_step_half_sp) * 0.5;
    let last_y = f64::from(last.staff_step_half_sp) * 0.5;
    let dx = last.x_sp - first.x_sp;

    let raw_slope = if dx.abs() < 1e-6 {
        0.0
    } else {
        (last_y - first_y) / dx
    };

    let flattened_concave =
        config.flatten_concave_contours && is_concave_contour(notes, stem_direction);
    let (clamped_slope, slope_clamped) = if flattened_concave || (first_y - last_y).abs() < 1e-6 {
        (0.0, raw_slope.abs() > 1e-6)
    } else {
        let damped = raw_slope * config.slope_damping;
        let clamped = damped.clamp(-config.max_slope, config.max_slope);
        let was_clamped = (clamped - damped).abs() > 1e-9 || (damped - raw_slope).abs() > 1e-9;
        (clamped, was_clamped)
    };

    let sign = match stem_direction {
        StemDirection::Up => 1.0,
        StemDirection::Down => -1.0,
    };
    let required_min_stem = config
        .min_stem_length_sp
        .max(beam_stack_height_sp + config.beam_gap_sp * 2.0);
    let target_stem = config.normal_stem_length_sp.max(required_min_stem);

    let mut base_y0 = first_y + sign * target_stem;
    for note in notes {
        let ny = f64::from(note.staff_step_half_sp) * 0.5;
        let line_y = base_y0 + clamped_slope * (note.x_sp - first.x_sp);
        let len = (line_y - ny) * sign;
        if len < required_min_stem {
            let shift = (required_min_stem - len) * sign;
            base_y0 += shift;
        }
    }

    let mut stems = Vec::with_capacity(notes.len());
    for note in notes {
        let ny = f64::from(note.staff_step_half_sp) * 0.5;
        let raw_beam_y = base_y0 + clamped_slope * (note.x_sp - first.x_sp);
        let raw_len = (raw_beam_y - ny) * sign;
        let mut clamped_to_min = false;
        let mut clamped_to_max = false;
        let final_len = if raw_len < required_min_stem {
            clamped_to_min = true;
            required_min_stem
        } else if raw_len > config.max_stem_length_sp {
            clamped_to_max = true;
            config.max_stem_length_sp
        } else {
            raw_len
        };
        let final_beam_y = ny + sign * final_len;
        stems.push(NoteStemGeometry {
            note_id: note.id.clone(),
            x_sp: note.x_sp,
            notehead_y_sp: ny,
            beam_y_sp: final_beam_y,
            stem_length_sp: final_len,
            clamped_to_min,
            clamped_to_max,
        });
    }

    let (secondary_spans, fractional_stubs) = build_secondary_and_stubs(
        notes,
        max_beam_level,
        sub_beat_ticks,
        config.break_secondary_at_sub_beat,
        config.stub_length_sp,
    );

    BeamGroupPlan {
        group_index,
        voice_index,
        primary_bucket,
        note_ids: notes.iter().map(|n| n.id.clone()).collect(),
        stem_direction,
        raw_slope,
        clamped_slope,
        slope_clamped,
        flattened_concave,
        max_beam_level,
        beam_stack_height_sp,
        stems,
        secondary_spans,
        fractional_stubs,
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn compute_report_checksum(
    time_signature: SupportedTimeSignature,
    primary_group_eighths: &[u8],
    groups: &[BeamGroupPlan],
    ungrouped_note_ids: &[String],
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_update(
        hash,
        &[time_signature.numerator(), time_signature.denominator()],
    );
    hash = fnv1a_update(hash, primary_group_eighths);
    for group in groups {
        hash = fnv1a_update(hash, &[group.voice_index, group.max_beam_level]);
        hash = fnv1a_update(hash, &(group.primary_bucket as u64).to_le_bytes());
        hash = fnv1a_update(hash, &group.clamped_slope.to_bits().to_le_bytes());
        for id in &group.note_ids {
            hash = fnv1a_update(hash, id.as_bytes());
            hash = fnv1a_update(hash, &[0]);
        }
        for stem in &group.stems {
            hash = fnv1a_update(hash, &stem.stem_length_sp.to_bits().to_le_bytes());
        }
        for span in &group.secondary_spans {
            hash = fnv1a_update(hash, &[span.level, u8::from(span.broken_at_boundary)]);
            hash = fnv1a_update(hash, span.start_note_id.as_bytes());
            hash = fnv1a_update(hash, span.end_note_id.as_bytes());
        }
        for stub in &group.fractional_stubs {
            let dir_byte = match stub.direction {
                StubDirection::Left => 0_u8,
                StubDirection::Right => 1_u8,
            };
            hash = fnv1a_update(hash, &[stub.level, dir_byte]);
            hash = fnv1a_update(hash, stub.note_id.as_bytes());
        }
    }
    for id in ungrouped_note_ids {
        hash = fnv1a_update(hash, id.as_bytes());
        hash = fnv1a_update(hash, &[1]);
    }
    hash
}

fn flush_buffer(
    buffer: &mut Vec<&BeamNoteInput>,
    current_bucket: &mut Option<usize>,
    voice_index: u8,
    sub_beat_ticks: u32,
    config: &BeamSpecConfig,
    groups: &mut Vec<BeamGroupPlan>,
    ungrouped_note_ids: &mut Vec<String>,
) {
    if buffer.len() >= 2 {
        let bucket = match *current_bucket {
            Some(val) => val,
            None => 0,
        };
        groups.push(solve_group_geometry(
            groups.len(),
            voice_index,
            bucket,
            buffer,
            sub_beat_ticks,
            config,
        ));
    } else if let Some(single) = buffer.first() {
        ungrouped_note_ids.push(single.id.clone());
    }
    buffer.clear();
    *current_bucket = None;
}

pub fn plan_measure_beams(
    time_signature: SupportedTimeSignature,
    notes: &[BeamNoteInput],
    config: &BeamSpecConfig,
    custom_group_eighths: Option<&[u8]>,
) -> Result<BeamLayoutReport, BeamGroupingError> {
    config.validate()?;
    let primary_group_eighths = resolve_primary_boundaries(
        time_signature,
        custom_group_eighths,
        config.four_four_quarter_groups,
    )?;
    validate_notes(notes, time_signature.measure_ticks())?;

    let mut by_voice: BTreeMap<u8, Vec<&BeamNoteInput>> = BTreeMap::new();
    for note in notes {
        by_voice.entry(note.voice_index).or_default().push(note);
    }

    let sub_beat_ticks = time_signature.secondary_sub_beat_ticks();
    let mut groups = Vec::new();
    let mut ungrouped_note_ids = Vec::new();

    for (voice_index, voice_notes) in by_voice {
        let mut current_bucket: Option<usize> = None;
        let mut buffer: Vec<&BeamNoteInput> = Vec::new();

        for note in voice_notes {
            if note.is_rest || note.value.beam_level() == 0 {
                flush_buffer(
                    &mut buffer,
                    &mut current_bucket,
                    voice_index,
                    sub_beat_ticks,
                    config,
                    &mut groups,
                    &mut ungrouped_note_ids,
                );
                if !note.is_rest {
                    ungrouped_note_ids.push(note.id.clone());
                }
                continue;
            }

            let bucket = primary_bucket_for_tick(note.onset_ticks, &primary_group_eighths);
            if current_bucket != Some(bucket) {
                flush_buffer(
                    &mut buffer,
                    &mut current_bucket,
                    voice_index,
                    sub_beat_ticks,
                    config,
                    &mut groups,
                    &mut ungrouped_note_ids,
                );
                current_bucket = Some(bucket);
            }
            buffer.push(note);
        }

        flush_buffer(
            &mut buffer,
            &mut current_bucket,
            voice_index,
            sub_beat_ticks,
            config,
            &mut groups,
            &mut ungrouped_note_ids,
        );
    }

    let checksum_fnv1a64 = compute_report_checksum(
        time_signature,
        &primary_group_eighths,
        &groups,
        &ungrouped_note_ids,
    );

    Ok(BeamLayoutReport {
        time_signature,
        primary_group_eighths,
        groups,
        ungrouped_note_ids,
        checksum_fnv1a64,
    })
}

#[cfg(test)]
mod tests;
