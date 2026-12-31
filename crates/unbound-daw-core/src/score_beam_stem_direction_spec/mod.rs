use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MIN_STAFF_POSITION: i16 = -32;
const MAX_STAFF_POSITION: i16 = 32;
const MIN_VOICE_ID: u8 = 1;
const MAX_VOICE_ID: u8 = 4;
const STAFF_STEP_SPACES: f64 = 0.5;
const BEAM_STACK_STRIDE_SPACES: f64 = 0.75;
const EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StemDirection {
    Up,
    Down,
}

impl StemDirection {
    pub fn opposite(self) -> Self {
        match self {
            Self::Up => Self::Down,
            Self::Down => Self::Up,
        }
    }

    pub fn sign(self) -> f64 {
        match self {
            Self::Up => 1.0,
            Self::Down => -1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoteDuration {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
}

impl NoteDuration {
    pub fn denominator(self) -> u32 {
        match self {
            Self::Whole => 1,
            Self::Half => 2,
            Self::Quarter => 4,
            Self::Eighth => 8,
            Self::Sixteenth => 16,
            Self::ThirtySecond => 32,
            Self::SixtyFourth => 64,
        }
    }

    pub fn has_stem(self) -> bool {
        !matches!(self, Self::Whole)
    }

    pub fn beam_count(self) -> u8 {
        match self {
            Self::Whole | Self::Half | Self::Quarter => 0,
            Self::Eighth => 1,
            Self::Sixteenth => 2,
            Self::ThirtySecond => 3,
            Self::SixtyFourth => 4,
        }
    }

    pub fn is_beamable(self) -> bool {
        self.beam_count() > 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StubDirection {
    Forward,
    Backward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CollisionKind {
    Unison,
    SecondInterval,
    VoiceCrossing,
    StemOverlap,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeamStemSpecError {
    InvalidMeter { numerator: u8, denominator: u8 },
    InvalidTicksPerQuarter { value: u32 },
    InvalidCompoundBeatGroup { value: u8 },
    InvalidConfig { detail: String },
    EmptyNoteCluster { note_id: u32 },
    InvalidVoiceId { voice_id: u8 },
    DuplicateNoteId { note_id: u32 },
    InvalidStaffPosition { note_id: u32, position: i16 },
    InvalidDurationTicks { note_id: u32 },
    NoNotesProvided,
}

impl fmt::Display for BeamStemSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMeter {
                numerator,
                denominator,
            } => write!(
                f,
                "无效的拍号 {numerator}/{denominator}：分子须大于 0 且分母须为 2 的幂"
            ),
            Self::InvalidTicksPerQuarter { value } => {
                write!(f, "无效的四分音符 Tick 数：{value}，必须大于 0")
            }
            Self::InvalidCompoundBeatGroup { value } => {
                write!(f, "无效的复拍子分组数：{value}，必须大于 0")
            }
            Self::InvalidConfig { detail } => {
                write!(f, "连音线与符干配置无效：{detail}")
            }
            Self::EmptyNoteCluster { note_id } => {
                write!(f, "音符事件 {note_id} 缺少有效音高位置")
            }
            Self::InvalidVoiceId { voice_id } => {
                write!(
                    f,
                    "无效的声部编号：{voice_id}，须在 {MIN_VOICE_ID} 至 {MAX_VOICE_ID} 之间"
                )
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "检测到重复的音符编号：{note_id}")
            }
            Self::InvalidStaffPosition { note_id, position } => {
                write!(
                    f,
                    "音符 {note_id} 的五线谱位置 {position} 超出允许范围 [{MIN_STAFF_POSITION}, {MAX_STAFF_POSITION}]"
                )
            }
            Self::InvalidDurationTicks { note_id } => {
                write!(f, "音符 {note_id} 的时值 Tick 数必须大于 0")
            }
            Self::NoNotesProvided => write!(f, "未提供任何待排版的音符事件"),
        }
    }
}

impl Error for BeamStemSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeterSpec {
    pub numerator: u8,
    pub denominator: u8,
    pub ticks_per_quarter: u32,
    pub compound_beat_group: u8,
}

impl MeterSpec {
    pub fn simple_4_4(ticks_per_quarter: u32) -> Self {
        Self {
            numerator: 4,
            denominator: 4,
            ticks_per_quarter,
            compound_beat_group: 1,
        }
    }

    pub fn compound_6_8(ticks_per_quarter: u32) -> Self {
        Self {
            numerator: 6,
            denominator: 8,
            ticks_per_quarter,
            compound_beat_group: 3,
        }
    }

    pub fn validate(&self) -> Result<(), BeamStemSpecError> {
        if self.numerator == 0
            || self.denominator == 0
            || !self.denominator.is_power_of_two()
            || self.denominator > 32
        {
            return Err(BeamStemSpecError::InvalidMeter {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        if self.ticks_per_quarter == 0 {
            return Err(BeamStemSpecError::InvalidTicksPerQuarter {
                value: self.ticks_per_quarter,
            });
        }
        if self.compound_beat_group == 0 {
            return Err(BeamStemSpecError::InvalidCompoundBeatGroup {
                value: self.compound_beat_group,
            });
        }
        Ok(())
    }

    pub fn unit_ticks(&self) -> u32 {
        let quarter = u64::from(self.ticks_per_quarter);
        let denom = u64::from(self.denominator.max(1));
        ((quarter * 4) / denom).max(1) as u32
    }

    pub fn measure_ticks(&self) -> u32 {
        self.unit_ticks().saturating_mul(u32::from(self.numerator))
    }

    pub fn beam_group_ticks(&self) -> u32 {
        let unit = self.unit_ticks();
        if self.compound_beat_group > 1 {
            unit.saturating_mul(u32::from(self.compound_beat_group))
        } else if self.numerator == 4 && self.denominator == 4 {
            unit.saturating_mul(2)
        } else {
            unit
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngravingBeamConfig {
    pub default_stem_length_spaces: f64,
    pub min_stem_length_spaces: f64,
    pub max_beam_slope_ratio: f64,
    pub max_beam_slant_spaces: f64,
    pub beam_thickness_spaces: f64,
    pub beam_gap_spaces: f64,
    pub enforce_multi_voice_stem_opposition: bool,
    pub split_beam_at_beat_boundary: bool,
    pub notehead_collision_window_ticks: u32,
    pub voice_horizontal_shift_spaces: f64,
    pub middle_line_tie_break: StemDirection,
    pub ticks_per_space_scale: f64,
}

impl Default for EngravingBeamConfig {
    fn default() -> Self {
        Self {
            default_stem_length_spaces: 3.5,
            min_stem_length_spaces: 2.5,
            max_beam_slope_ratio: 0.5,
            max_beam_slant_spaces: 1.5,
            beam_thickness_spaces: 0.5,
            beam_gap_spaces: 0.25,
            enforce_multi_voice_stem_opposition: true,
            split_beam_at_beat_boundary: true,
            notehead_collision_window_ticks: 60,
            voice_horizontal_shift_spaces: 1.15,
            middle_line_tie_break: StemDirection::Down,
            ticks_per_space_scale: 0.01,
        }
    }
}

impl EngravingBeamConfig {
    pub fn validate(&self) -> Result<(), BeamStemSpecError> {
        if !self.default_stem_length_spaces.is_finite() || self.default_stem_length_spaces <= 0.0 {
            return Err(BeamStemSpecError::InvalidConfig {
                detail: "默认符干长度必须为有限正数".to_string(),
            });
        }
        if !self.min_stem_length_spaces.is_finite()
            || self.min_stem_length_spaces <= 0.0
            || self.min_stem_length_spaces > self.default_stem_length_spaces
        {
            return Err(BeamStemSpecError::InvalidConfig {
                detail: "最小符干长度必须为有限正数且不得大于默认符干长度".to_string(),
            });
        }
        if !self.max_beam_slope_ratio.is_finite() || self.max_beam_slope_ratio < 0.0 {
            return Err(BeamStemSpecError::InvalidConfig {
                detail: "连音线最大斜率系数必须为有限非负数".to_string(),
            });
        }
        if !self.max_beam_slant_spaces.is_finite() || self.max_beam_slant_spaces < 0.0 {
            return Err(BeamStemSpecError::InvalidConfig {
                detail: "连音线最大竖直落差必须为有限非负数".to_string(),
            });
        }
        if !self.beam_thickness_spaces.is_finite() || self.beam_thickness_spaces <= 0.0 {
            return Err(BeamStemSpecError::InvalidConfig {
                detail: "连音线厚度必须为有限正数".to_string(),
            });
        }
        if !self.beam_gap_spaces.is_finite() || self.beam_gap_spaces < 0.0 {
            return Err(BeamStemSpecError::InvalidConfig {
                detail: "连音线间距必须为有限非负数".to_string(),
            });
        }
        if !self.voice_horizontal_shift_spaces.is_finite()
            || self.voice_horizontal_shift_spaces < 0.0
        {
            return Err(BeamStemSpecError::InvalidConfig {
                detail: "多声部水平避让偏移必须为有限非负数".to_string(),
            });
        }
        if !self.ticks_per_space_scale.is_finite() || self.ticks_per_space_scale <= 0.0 {
            return Err(BeamStemSpecError::InvalidConfig {
                detail: "Tick 到谱间比例系数必须为有限正数".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreNoteCluster {
    pub note_id: u32,
    pub voice_id: u8,
    pub onset_tick: u32,
    pub duration_ticks: u32,
    pub duration: NoteDuration,
    pub staff_positions: Vec<i16>,
    pub is_rest: bool,
    pub is_grace: bool,
    pub forced_stem: Option<StemDirection>,
    pub cross_staff_offset: Option<i16>,
}

impl ScoreNoteCluster {
    pub fn effective_min_position(&self) -> Option<i16> {
        let offset = self.cross_staff_offset.unwrap_or(0);
        self.staff_positions
            .iter()
            .copied()
            .min()
            .map(|p| p.saturating_add(offset))
    }

    pub fn effective_max_position(&self) -> Option<i16> {
        let offset = self.cross_staff_offset.unwrap_or(0);
        self.staff_positions
            .iter()
            .copied()
            .max()
            .map(|p| p.saturating_add(offset))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubBeamSegment {
    pub start_note_index: usize,
    pub end_note_index: usize,
    pub level: u8,
    pub is_stub: bool,
    pub stub_direction: Option<StubDirection>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemDecision {
    pub note_id: u32,
    pub voice_id: u8,
    pub direction: StemDirection,
    pub has_stem: bool,
    pub stem_length_spaces: f64,
    pub anchor_staff_position: i16,
    pub tip_y_spaces: f64,
    pub forced: bool,
    pub opposed_for_multi_voice: bool,
    pub horizontal_shift_spaces: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamGroupLayout {
    pub group_id: u32,
    pub voice_id: u8,
    pub note_ids: Vec<u32>,
    pub direction: StemDirection,
    pub start_tip_y_spaces: f64,
    pub end_tip_y_spaces: f64,
    pub slope: f64,
    pub beam_count_max: u8,
    pub sub_beams: Vec<SubBeamSegment>,
    pub is_unbeamed_flag: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceCollisionReport {
    pub onset_tick: u32,
    pub upper_voice_id: u8,
    pub lower_voice_id: u8,
    pub kind: CollisionKind,
    pub horizontal_shift_spaces: f64,
    pub resolved: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamStemPlan {
    pub meter: MeterSpec,
    pub active_voice_count: usize,
    pub multi_voice_active: bool,
    pub stem_decisions: Vec<StemDecision>,
    pub beam_groups: Vec<BeamGroupLayout>,
    pub collisions: Vec<VoiceCollisionReport>,
    pub max_abs_slope: f64,
}

pub fn decide_single_cluster_direction(
    positions: &[i16],
    middle_line_tie_break: StemDirection,
) -> StemDirection {
    let Some(min_pos) = positions.iter().copied().min() else {
        return middle_line_tie_break;
    };
    let Some(max_pos) = positions.iter().copied().max() else {
        return middle_line_tie_break;
    };
    let max_dist = max_pos.unsigned_abs();
    let min_dist = min_pos.unsigned_abs();
    if max_dist > min_dist {
        StemDirection::Down
    } else if min_dist > max_dist {
        StemDirection::Up
    } else if max_pos > 0 && min_pos < 0 {
        middle_line_tie_break
    } else if max_pos > 0 {
        StemDirection::Down
    } else if min_pos < 0 {
        StemDirection::Up
    } else {
        middle_line_tie_break
    }
}

pub fn multi_voice_stem_direction(voice_id: u8) -> StemDirection {
    if voice_id % 2 == 1 {
        StemDirection::Up
    } else {
        StemDirection::Down
    }
}

pub fn solve_beam_and_stem_plan(
    notes: &[ScoreNoteCluster],
    meter: &MeterSpec,
    config: &EngravingBeamConfig,
) -> Result<BeamStemPlan, BeamStemSpecError> {
    meter.validate()?;
    config.validate()?;
    if notes.is_empty() {
        return Err(BeamStemSpecError::NoNotesProvided);
    }

    let mut seen_ids = BTreeSet::new();
    let mut active_voices = BTreeSet::new();
    for note in notes {
        if note.voice_id < MIN_VOICE_ID || note.voice_id > MAX_VOICE_ID {
            return Err(BeamStemSpecError::InvalidVoiceId {
                voice_id: note.voice_id,
            });
        }
        if !seen_ids.insert(note.note_id) {
            return Err(BeamStemSpecError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        if note.duration_ticks == 0 {
            return Err(BeamStemSpecError::InvalidDurationTicks {
                note_id: note.note_id,
            });
        }
        if !note.is_rest {
            if note.staff_positions.is_empty() {
                return Err(BeamStemSpecError::EmptyNoteCluster {
                    note_id: note.note_id,
                });
            }
            for &pos in &note.staff_positions {
                if !(MIN_STAFF_POSITION..=MAX_STAFF_POSITION).contains(&pos) {
                    return Err(BeamStemSpecError::InvalidStaffPosition {
                        note_id: note.note_id,
                        position: pos,
                    });
                }
            }
            active_voices.insert(note.voice_id);
        }
    }

    let active_voice_count = active_voices.len();
    let multi_voice_active = active_voice_count > 1;
    let group_ticks = meter.beam_group_ticks();

    let mut notes_by_voice: BTreeMap<u8, Vec<&ScoreNoteCluster>> = BTreeMap::new();
    for note in notes {
        notes_by_voice.entry(note.voice_id).or_default().push(note);
    }
    for list in notes_by_voice.values_mut() {
        list.sort_by_key(|n| (n.onset_tick, n.note_id));
    }

    let mut stem_map: BTreeMap<u32, StemDecision> = BTreeMap::new();
    let mut beam_groups: Vec<BeamGroupLayout> = Vec::new();
    let mut next_group_id: u32 = 1;
    let mut max_abs_slope: f64 = 0.0;

    for (&voice_id, voice_notes) in &notes_by_voice {
        let mut current_run: Vec<&ScoreNoteCluster> = Vec::new();
        let mut current_bucket: Option<u32> = None;

        let flush_run = |run: &mut Vec<&ScoreNoteCluster>,
                         groups: &mut Vec<BeamGroupLayout>,
                         stems: &mut BTreeMap<u32, StemDecision>,
                         gid: &mut u32,
                         max_slope: &mut f64| {
            if run.is_empty() {
                return;
            }
            let group_notes: Vec<&ScoreNoteCluster> = run.drain(..).collect();
            let layout = layout_beam_group(
                *gid,
                voice_id,
                &group_notes,
                multi_voice_active,
                config,
                stems,
            );
            *max_slope = max_slope.max(layout.slope.abs());
            groups.push(layout);
            *gid = gid.saturating_add(1);
        };

        for &note in voice_notes {
            if note.is_rest {
                flush_run(
                    &mut current_run,
                    &mut beam_groups,
                    &mut stem_map,
                    &mut next_group_id,
                    &mut max_abs_slope,
                );
                current_bucket = None;
                continue;
            }

            if !note.duration.is_beamable() || note.is_grace {
                flush_run(
                    &mut current_run,
                    &mut beam_groups,
                    &mut stem_map,
                    &mut next_group_id,
                    &mut max_abs_slope,
                );
                current_bucket = None;
                let decision = decide_standalone_stem(note, multi_voice_active, config);
                stem_map.insert(note.note_id, decision);
                continue;
            }

            let bucket = note.onset_tick / group_ticks;
            if config.split_beam_at_beat_boundary
                && let Some(prev_bucket) = current_bucket
                && prev_bucket != bucket
            {
                flush_run(
                    &mut current_run,
                    &mut beam_groups,
                    &mut stem_map,
                    &mut next_group_id,
                    &mut max_abs_slope,
                );
            }
            current_bucket = Some(bucket);
            current_run.push(note);
        }

        flush_run(
            &mut current_run,
            &mut beam_groups,
            &mut stem_map,
            &mut next_group_id,
            &mut max_abs_slope,
        );
    }

    let collisions = resolve_multi_voice_collisions(notes, config, &mut stem_map);

    let mut stem_decisions: Vec<StemDecision> = notes
        .iter()
        .filter_map(|n| stem_map.remove(&n.note_id))
        .collect();
    stem_decisions.sort_by_key(|d| (d.voice_id, d.note_id));

    Ok(BeamStemPlan {
        meter: *meter,
        active_voice_count,
        multi_voice_active,
        stem_decisions,
        beam_groups,
        collisions,
        max_abs_slope,
    })
}

fn decide_standalone_stem(
    note: &ScoreNoteCluster,
    multi_voice_active: bool,
    config: &EngravingBeamConfig,
) -> StemDecision {
    let offset = note.cross_staff_offset.unwrap_or(0);
    let adjusted: Vec<i16> = note
        .staff_positions
        .iter()
        .map(|&p| p.saturating_add(offset))
        .collect();
    let (direction, forced, opposed) = if let Some(dir) = note.forced_stem {
        (dir, true, false)
    } else if multi_voice_active && config.enforce_multi_voice_stem_opposition {
        (multi_voice_stem_direction(note.voice_id), false, true)
    } else {
        (
            decide_single_cluster_direction(&adjusted, config.middle_line_tie_break),
            false,
            false,
        )
    };

    let anchor_pos = match direction {
        StemDirection::Up => note.effective_min_position().unwrap_or(0),
        StemDirection::Down => note.effective_max_position().unwrap_or(0),
    };
    let outer_pos = match direction {
        StemDirection::Up => note.effective_max_position().unwrap_or(0),
        StemDirection::Down => note.effective_min_position().unwrap_or(0),
    };

    let has_stem = note.duration.has_stem();
    if !has_stem {
        return StemDecision {
            note_id: note.note_id,
            voice_id: note.voice_id,
            direction,
            has_stem: false,
            stem_length_spaces: 0.0,
            anchor_staff_position: anchor_pos,
            tip_y_spaces: f64::from(anchor_pos) * STAFF_STEP_SPACES,
            forced,
            opposed_for_multi_voice: opposed,
            horizontal_shift_spaces: 0.0,
        };
    }

    let extra_beams = f64::from(note.duration.beam_count().saturating_sub(1));
    let min_tip_from_outer =
        config.default_stem_length_spaces + extra_beams * BEAM_STACK_STRIDE_SPACES;
    let chord_span = f64::from(outer_pos.saturating_sub(anchor_pos).abs()) * STAFF_STEP_SPACES;
    let stem_length = (chord_span + min_tip_from_outer).max(config.min_stem_length_spaces);
    let tip_y = f64::from(anchor_pos) * STAFF_STEP_SPACES + direction.sign() * stem_length;

    StemDecision {
        note_id: note.note_id,
        voice_id: note.voice_id,
        direction,
        has_stem: true,
        stem_length_spaces: stem_length,
        anchor_staff_position: anchor_pos,
        tip_y_spaces: tip_y,
        forced,
        opposed_for_multi_voice: opposed,
        horizontal_shift_spaces: 0.0,
    }
}

fn layout_beam_group(
    group_id: u32,
    voice_id: u8,
    group_notes: &[&ScoreNoteCluster],
    multi_voice_active: bool,
    config: &EngravingBeamConfig,
    stem_map: &mut BTreeMap<u32, StemDecision>,
) -> BeamGroupLayout {
    if group_notes.len() == 1 {
        let note = group_notes[0];
        let decision = decide_standalone_stem(note, multi_voice_active, config);
        let layout = BeamGroupLayout {
            group_id,
            voice_id,
            note_ids: vec![note.note_id],
            direction: decision.direction,
            start_tip_y_spaces: decision.tip_y_spaces,
            end_tip_y_spaces: decision.tip_y_spaces,
            slope: 0.0,
            beam_count_max: note.duration.beam_count(),
            sub_beams: Vec::new(),
            is_unbeamed_flag: true,
        };
        stem_map.insert(note.note_id, decision);
        return layout;
    }

    let mut all_positions: Vec<i16> = Vec::new();
    let mut forced_dir: Option<StemDirection> = None;
    for note in group_notes {
        if forced_dir.is_none() {
            forced_dir = note.forced_stem;
        }
        let offset = note.cross_staff_offset.unwrap_or(0);
        for &p in &note.staff_positions {
            all_positions.push(p.saturating_add(offset));
        }
    }

    let (direction, forced, opposed) = if let Some(dir) = forced_dir {
        (dir, true, false)
    } else if multi_voice_active && config.enforce_multi_voice_stem_opposition {
        (multi_voice_stem_direction(voice_id), false, true)
    } else {
        (
            decide_single_cluster_direction(&all_positions, config.middle_line_tie_break),
            false,
            false,
        )
    };

    let beam_count_max = group_notes
        .iter()
        .map(|n| n.duration.beam_count())
        .max()
        .unwrap_or(1);

    let first = group_notes[0];
    let last = group_notes[group_notes.len() - 1];
    let dx_spaces =
        f64::from(last.onset_tick.saturating_sub(first.onset_tick)) * config.ticks_per_space_scale;

    let first_outer = match direction {
        StemDirection::Up => first.effective_max_position().unwrap_or(0),
        StemDirection::Down => first.effective_min_position().unwrap_or(0),
    };
    let last_outer = match direction {
        StemDirection::Up => last.effective_max_position().unwrap_or(0),
        StemDirection::Down => last.effective_min_position().unwrap_or(0),
    };

    let raw_dy = f64::from(last_outer.saturating_sub(first_outer)) * STAFF_STEP_SPACES;
    let clamped_dy = if dx_spaces > EPSILON {
        let max_dy = config
            .max_beam_slant_spaces
            .min(config.max_beam_slope_ratio * dx_spaces);
        raw_dy.clamp(-max_dy, max_dy)
    } else {
        0.0
    };
    let slope = if dx_spaces > EPSILON {
        clamped_dy / dx_spaces
    } else {
        0.0
    };

    let extra_beams = f64::from(beam_count_max.saturating_sub(1));
    let min_clearance = config.min_stem_length_spaces + extra_beams * BEAM_STACK_STRIDE_SPACES;
    let target_clearance =
        config.default_stem_length_spaces + extra_beams * BEAM_STACK_STRIDE_SPACES;

    let mut base_start_tip =
        f64::from(first_outer) * STAFF_STEP_SPACES + direction.sign() * target_clearance;

    let mut required_shift = 0.0_f64;
    for note in group_notes {
        let x = f64::from(note.onset_tick.saturating_sub(first.onset_tick))
            * config.ticks_per_space_scale;
        let line_y = base_start_tip + slope * x;
        let outer = match direction {
            StemDirection::Up => note.effective_max_position().unwrap_or(0),
            StemDirection::Down => note.effective_min_position().unwrap_or(0),
        };
        let outer_y = f64::from(outer) * STAFF_STEP_SPACES;
        let clearance = match direction {
            StemDirection::Up => line_y - outer_y,
            StemDirection::Down => outer_y - line_y,
        };
        if clearance < min_clearance {
            let deficit = min_clearance - clearance;
            required_shift = required_shift.max(deficit);
        }
    }

    base_start_tip += direction.sign() * required_shift;
    let end_tip = base_start_tip + slope * dx_spaces;

    for note in group_notes {
        let x = f64::from(note.onset_tick.saturating_sub(first.onset_tick))
            * config.ticks_per_space_scale;
        let tip_y = base_start_tip + slope * x;
        let anchor_pos = match direction {
            StemDirection::Up => note.effective_min_position().unwrap_or(0),
            StemDirection::Down => note.effective_max_position().unwrap_or(0),
        };
        let anchor_y = f64::from(anchor_pos) * STAFF_STEP_SPACES;
        let stem_length = (tip_y - anchor_y).abs();
        stem_map.insert(
            note.note_id,
            StemDecision {
                note_id: note.note_id,
                voice_id,
                direction,
                has_stem: true,
                stem_length_spaces: stem_length,
                anchor_staff_position: anchor_pos,
                tip_y_spaces: tip_y,
                forced,
                opposed_for_multi_voice: opposed,
                horizontal_shift_spaces: 0.0,
            },
        );
    }

    let sub_beams = build_sub_beams(group_notes, beam_count_max);

    BeamGroupLayout {
        group_id,
        voice_id,
        note_ids: group_notes.iter().map(|n| n.note_id).collect(),
        direction,
        start_tip_y_spaces: base_start_tip,
        end_tip_y_spaces: end_tip,
        slope,
        beam_count_max,
        sub_beams,
        is_unbeamed_flag: false,
    }
}

fn build_sub_beams(group_notes: &[&ScoreNoteCluster], beam_count_max: u8) -> Vec<SubBeamSegment> {
    let mut segments = Vec::new();
    let count = group_notes.len();
    for level in 2..=beam_count_max {
        let mut idx = 0;
        while idx < count {
            if group_notes[idx].duration.beam_count() >= level {
                let start = idx;
                while idx + 1 < count && group_notes[idx + 1].duration.beam_count() >= level {
                    idx += 1;
                }
                let end = idx;
                if start == end {
                    let dir = if start == 0 {
                        StubDirection::Forward
                    } else if end + 1 == count {
                        StubDirection::Backward
                    } else {
                        StubDirection::Forward
                    };
                    segments.push(SubBeamSegment {
                        start_note_index: start,
                        end_note_index: end,
                        level,
                        is_stub: true,
                        stub_direction: Some(dir),
                    });
                } else {
                    segments.push(SubBeamSegment {
                        start_note_index: start,
                        end_note_index: end,
                        level,
                        is_stub: false,
                        stub_direction: None,
                    });
                }
            }
            idx += 1;
        }
    }
    segments
}

fn resolve_multi_voice_collisions(
    notes: &[ScoreNoteCluster],
    config: &EngravingBeamConfig,
    stem_map: &mut BTreeMap<u32, StemDecision>,
) -> Vec<VoiceCollisionReport> {
    let active: Vec<&ScoreNoteCluster> = notes.iter().filter(|n| !n.is_rest).collect();
    let mut reports = Vec::new();

    for i in 0..active.len() {
        for j in (i + 1)..active.len() {
            let a = active[i];
            let b = active[j];
            if a.voice_id == b.voice_id {
                continue;
            }
            let onset_delta = a.onset_tick.abs_diff(b.onset_tick);
            if onset_delta > config.notehead_collision_window_ticks {
                continue;
            }

            let (upper, lower) = if a.voice_id < b.voice_id {
                (a, b)
            } else {
                (b, a)
            };

            let Some(upper_min) = upper.effective_min_position() else {
                continue;
            };
            let Some(lower_max) = lower.effective_max_position() else {
                continue;
            };

            let (kind, shift) = if upper_min < lower_max {
                (
                    CollisionKind::VoiceCrossing,
                    config.voice_horizontal_shift_spaces,
                )
            } else if upper_min == lower_max {
                (CollisionKind::Unison, 0.0)
            } else if upper_min.saturating_sub(lower_max) == 1 {
                (
                    CollisionKind::SecondInterval,
                    config.voice_horizontal_shift_spaces,
                )
            } else if stems_overlap(upper, lower, stem_map) {
                (
                    CollisionKind::StemOverlap,
                    config.voice_horizontal_shift_spaces * 0.5,
                )
            } else {
                continue;
            };

            if shift > 0.0
                && let Some(lower_stem) = stem_map.get_mut(&lower.note_id)
            {
                lower_stem.horizontal_shift_spaces = lower_stem.horizontal_shift_spaces.max(shift);
            }

            reports.push(VoiceCollisionReport {
                onset_tick: upper.onset_tick.min(lower.onset_tick),
                upper_voice_id: upper.voice_id,
                lower_voice_id: lower.voice_id,
                kind,
                horizontal_shift_spaces: shift,
                resolved: true,
            });
        }
    }

    reports.sort_by_key(|r| (r.onset_tick, r.upper_voice_id, r.lower_voice_id));
    reports
}

fn stems_overlap(
    upper: &ScoreNoteCluster,
    lower: &ScoreNoteCluster,
    stem_map: &BTreeMap<u32, StemDecision>,
) -> bool {
    let (Some(su), Some(sl)) = (stem_map.get(&upper.note_id), stem_map.get(&lower.note_id)) else {
        return false;
    };
    if !su.has_stem || !sl.has_stem {
        return false;
    }
    let u_a = f64::from(su.anchor_staff_position) * STAFF_STEP_SPACES;
    let u_min = u_a.min(su.tip_y_spaces);
    let u_max = u_a.max(su.tip_y_spaces);

    let l_a = f64::from(sl.anchor_staff_position) * STAFF_STEP_SPACES;
    let l_min = l_a.min(sl.tip_y_spaces);
    let l_max = l_a.max(sl.tip_y_spaces);

    u_min < l_max - EPSILON && l_min < u_max - EPSILON && su.direction == sl.direction
}
