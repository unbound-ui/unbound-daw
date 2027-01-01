use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq)]
pub enum BeamLayoutError {
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidCustomBeatGroup {
        expected_units: u32,
        actual_units: u32,
    },
    EmptyCustomBeatGroup,
    ZeroCustomBeatGroupUnit {
        index: usize,
    },
    EmptyNoteStream,
    NonMonotonicTick {
        index: usize,
        previous_tick: u32,
        current_tick: u32,
    },
    InvalidNoteDuration {
        index: usize,
    },
    EmptyNotePitches {
        event_id: u32,
    },
    InvalidXCoord {
        event_id: u32,
    },
    InvalidLayoutParam {
        field: &'static str,
    },
    InvalidSlopeLimit {
        max_slope: f64,
    },
}

impl fmt::Display for BeamLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(
                f,
                "无效拍号 {numerator}/{denominator}：分子必须大于 0 且分母必须为 1 至 64 之间的 2 的幂"
            ),
            Self::InvalidPpq { ppq } => {
                write!(f, "无效四分音符分辨率 {ppq}：必须大于 0")
            }
            Self::InvalidCustomBeatGroup {
                expected_units,
                actual_units,
            } => write!(
                f,
                "自定义拍组总时值不匹配：期望 {expected_units} 个拍号基准单位，实际为 {actual_units}"
            ),
            Self::EmptyCustomBeatGroup => {
                write!(f, "自定义拍组切分列表不能为空")
            }
            Self::ZeroCustomBeatGroupUnit { index } => {
                write!(f, "自定义拍组第 {index} 项时值必须大于 0")
            }
            Self::EmptyNoteStream => {
                write!(f, "音符事件序列不能为空")
            }
            Self::NonMonotonicTick {
                index,
                previous_tick,
                current_tick,
            } => write!(
                f,
                "音符起始时刻未按非递减排列：第 {index} 项时刻 {current_tick} 小于前一项 {previous_tick}"
            ),
            Self::InvalidNoteDuration { index } => {
                write!(f, "第 {index} 项音符时值必须大于 0")
            }
            Self::EmptyNotePitches { event_id } => {
                write!(f, "非休止符事件 {event_id} 至少需要包含一个音高谱位")
            }
            Self::InvalidXCoord { event_id } => {
                write!(f, "事件 {event_id} 的横向坐标必须为有限数值")
            }
            Self::InvalidLayoutParam { field } => {
                write!(f, "排版几何参数 {field} 无效：必须为有限正数")
            }
            Self::InvalidSlopeLimit { max_slope } => {
                write!(f, "最大斜率限制 {max_slope} 无效：必须为有限非负数")
            }
        }
    }
}

impl Error for BeamLayoutError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteDurationKind {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
}

impl NoteDurationKind {
    pub fn beam_level(self) -> u8 {
        match self {
            Self::Whole | Self::Half | Self::Quarter => 0,
            Self::Eighth => 1,
            Self::Sixteenth => 2,
            Self::ThirtySecond => 3,
            Self::SixtyFourth => 4,
        }
    }

    pub fn is_beamable(self) -> bool {
        self.beam_level() > 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterClassification {
    Simple,
    Compound,
    Irregular,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
    pub ppq: u32,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16, ppq: u32) -> Result<Self, BeamLayoutError> {
        if numerator == 0 || denominator == 0 || denominator > 64 || !denominator.is_power_of_two()
        {
            return Err(BeamLayoutError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        if ppq == 0 {
            return Err(BeamLayoutError::InvalidPpq { ppq });
        }
        Ok(Self {
            numerator,
            denominator,
            ppq,
        })
    }

    pub fn classify(&self) -> MeterClassification {
        if self.numerator >= 6 && self.numerator % 3 == 0 && self.denominator >= 8 {
            MeterClassification::Compound
        } else if matches!(self.numerator, 2 | 3 | 4 | 1) {
            MeterClassification::Simple
        } else if self.numerator == 6 && self.denominator == 4 {
            MeterClassification::Compound
        } else {
            MeterClassification::Irregular
        }
    }

    pub fn unit_ticks(&self) -> u32 {
        let whole_ticks = self.ppq.saturating_mul(4);
        let den = u32::from(self.denominator);
        (whole_ticks / den).max(1)
    }

    pub fn measure_ticks(&self) -> u32 {
        self.unit_ticks().saturating_mul(u32::from(self.numerator))
    }

    pub fn sub_beat_ticks(&self) -> u32 {
        match self.classify() {
            MeterClassification::Compound => self.unit_ticks().saturating_mul(3),
            MeterClassification::Simple => self.unit_ticks(),
            MeterClassification::Irregular => self.unit_ticks(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeatGroupingPolicy {
    Standard,
    PerBeat,
    Custom(Vec<u32>),
}

impl BeatGroupingPolicy {
    pub fn resolve_measure_groups(
        &self,
        ts: &TimeSignature,
    ) -> Result<Vec<(u32, u32)>, BeamLayoutError> {
        let unit_ticks = ts.unit_ticks();
        let total_units = u32::from(ts.numerator);
        let group_units: Vec<u32> = match self {
            Self::Custom(custom) => {
                if custom.is_empty() {
                    return Err(BeamLayoutError::EmptyCustomBeatGroup);
                }
                let mut sum = 0u32;
                for (idx, &u) in custom.iter().enumerate() {
                    if u == 0 {
                        return Err(BeamLayoutError::ZeroCustomBeatGroupUnit { index: idx });
                    }
                    sum = sum.saturating_add(u);
                }
                if sum != total_units {
                    return Err(BeamLayoutError::InvalidCustomBeatGroup {
                        expected_units: total_units,
                        actual_units: sum,
                    });
                }
                custom.clone()
            }
            Self::PerBeat => match ts.classify() {
                MeterClassification::Compound => {
                    let count = (total_units / 3) as usize;
                    vec![3; count]
                }
                MeterClassification::Simple => vec![1; total_units as usize],
                MeterClassification::Irregular => default_irregular_groups(total_units),
            },
            Self::Standard => match (ts.numerator, ts.denominator) {
                (2, 4) => vec![2],
                (3, 4) => vec![1, 1, 1],
                (4, 4) => vec![2, 2],
                (6, 8) => vec![3, 3],
                (9, 8) => vec![3, 3, 3],
                (12, 8) => vec![3, 3, 3, 3],
                (5, 8) => vec![3, 2],
                (7, 8) => vec![2, 2, 3],
                _ => match ts.classify() {
                    MeterClassification::Compound => {
                        let count = (total_units / 3) as usize;
                        vec![3; count]
                    }
                    MeterClassification::Simple => vec![1; total_units as usize],
                    MeterClassification::Irregular => default_irregular_groups(total_units),
                },
            },
        };

        let mut spans = Vec::with_capacity(group_units.len());
        let mut cursor = 0u32;
        for u in group_units {
            let end = cursor.saturating_add(u.saturating_mul(unit_ticks));
            spans.push((cursor, end));
            cursor = end;
        }
        Ok(spans)
    }
}

fn default_irregular_groups(total_units: u32) -> Vec<u32> {
    match total_units {
        5 => vec![3, 2],
        7 => vec![2, 2, 3],
        8 => vec![3, 3, 2],
        10 => vec![3, 3, 2, 2],
        11 => vec![3, 3, 3, 2],
        other => {
            let mut groups = Vec::new();
            let mut rem = other;
            while rem > 4 {
                groups.push(3);
                rem -= 3;
            }
            if rem == 4 {
                groups.push(2);
                groups.push(2);
            } else if rem > 0 {
                groups.push(rem);
            }
            groups
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceRole {
    SingleVoice,
    UpperVoice,
    LowerVoice,
    ForcedUp,
    ForcedDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeamletDirection {
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreEvent {
    pub id: u32,
    pub voice_id: u8,
    pub staff_index: u8,
    pub start_tick: u32,
    pub duration_ticks: u32,
    pub duration_kind: NoteDurationKind,
    pub is_rest: bool,
    pub staff_positions: Vec<i32>,
    pub x_coord: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamLayoutConfig {
    pub staff_space_unit: f64,
    pub min_stem_length: f64,
    pub beam_thickness: f64,
    pub beam_gap: f64,
    pub beamlet_length: f64,
    pub max_slope: f64,
    pub max_beam_rise: f64,
    pub inter_staff_distance: f64,
    pub break_secondary_at_sub_beat: bool,
}

impl Default for BeamLayoutConfig {
    fn default() -> Self {
        Self {
            staff_space_unit: 1.0,
            min_stem_length: 3.5,
            beam_thickness: 0.5,
            beam_gap: 0.25,
            beamlet_length: 1.2,
            max_slope: 0.25,
            max_beam_rise: 1.5,
            inter_staff_distance: 10.0,
            break_secondary_at_sub_beat: true,
        }
    }
}

impl BeamLayoutConfig {
    pub fn validate(&self) -> Result<(), BeamLayoutError> {
        let positive_fields = [
            ("staff_space_unit", self.staff_space_unit),
            ("min_stem_length", self.min_stem_length),
            ("beam_thickness", self.beam_thickness),
            ("beam_gap", self.beam_gap),
            ("beamlet_length", self.beamlet_length),
            ("max_beam_rise", self.max_beam_rise),
            ("inter_staff_distance", self.inter_staff_distance),
        ];
        for (field, value) in positive_fields {
            if !value.is_finite() || value <= 0.0 {
                return Err(BeamLayoutError::InvalidLayoutParam { field });
            }
        }
        if !self.max_slope.is_finite() || self.max_slope < 0.0 {
            return Err(BeamLayoutError::InvalidSlopeLimit {
                max_slope: self.max_slope,
            });
        }
        Ok(())
    }

    fn beam_stride(&self) -> f64 {
        self.beam_thickness + self.beam_gap
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamSegment {
    pub level: u8,
    pub x_start: f64,
    pub y_start: f64,
    pub x_end: f64,
    pub y_end: f64,
    pub thickness: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamletSegment {
    pub level: u8,
    pub event_id: u32,
    pub direction: BeamletDirection,
    pub x_start: f64,
    pub y_start: f64,
    pub x_end: f64,
    pub y_end: f64,
    pub thickness: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemGeometry {
    pub event_id: u32,
    pub staff_index: u8,
    pub direction: StemDirection,
    pub x: f64,
    pub y_notehead: f64,
    pub y_beam: f64,
    pub length: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamGroupLayout {
    pub voice_id: u8,
    pub measure_index: u32,
    pub beat_group_index: usize,
    pub event_ids: Vec<u32>,
    pub stem_direction: StemDirection,
    pub is_cross_staff: bool,
    pub is_kneed: bool,
    pub slope: f64,
    pub slope_clamped: bool,
    pub primary_beam: BeamSegment,
    pub secondary_beams: Vec<BeamSegment>,
    pub beamlets: Vec<BeamletSegment>,
    pub stems: Vec<StemGeometry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlaggedNoteLayout {
    pub event_id: u32,
    pub voice_id: u8,
    pub staff_index: u8,
    pub flag_count: u8,
    pub stem: StemGeometry,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreBeamLayoutPlan {
    pub measure_ticks: u32,
    pub meter_class: MeterClassification,
    pub beat_group_boundaries: Vec<(u32, u32)>,
    pub beam_groups: Vec<BeamGroupLayout>,
    pub flagged_notes: Vec<FlaggedNoteLayout>,
    pub unbeamed_event_ids: Vec<u32>,
    pub diagnostics: BTreeMap<String, usize>,
}

pub fn decide_stem_direction(events: &[&ScoreEvent], role: VoiceRole) -> StemDirection {
    match role {
        VoiceRole::UpperVoice | VoiceRole::ForcedUp => return StemDirection::Up,
        VoiceRole::LowerVoice | VoiceRole::ForcedDown => return StemDirection::Down,
        VoiceRole::SingleVoice => {}
    }

    let mut min_pos = i32::MAX;
    let mut max_pos = i32::MIN;
    let mut sum_pos: i64 = 0;
    let mut count: usize = 0;

    for ev in events {
        for &pos in &ev.staff_positions {
            if pos < min_pos {
                min_pos = pos;
            }
            if pos > max_pos {
                max_pos = pos;
            }
            sum_pos += i64::from(pos);
            count += 1;
        }
    }

    if count == 0 {
        return StemDirection::Down;
    }

    let extreme_balance = i64::from(max_pos) + i64::from(min_pos);
    if extreme_balance > 0 {
        StemDirection::Down
    } else if extreme_balance < 0 {
        StemDirection::Up
    } else if sum_pos > 0 {
        StemDirection::Down
    } else if sum_pos < 0 {
        StemDirection::Up
    } else {
        StemDirection::Down
    }
}

fn locate_beat_group(tick_in_measure: u32, spans: &[(u32, u32)]) -> usize {
    for (idx, &(start, end)) in spans.iter().enumerate() {
        if tick_in_measure >= start && tick_in_measure < end {
            return idx;
        }
    }
    spans.len().saturating_sub(1)
}

fn staff_pos_to_y(staff_index: u8, staff_pos: i32, config: &BeamLayoutConfig) -> f64 {
    let staff_center = -f64::from(staff_index) * config.inter_staff_distance;
    staff_center + f64::from(staff_pos) * 0.5 * config.staff_space_unit
}

fn note_extremes_y(ev: &ScoreEvent, config: &BeamLayoutConfig) -> (f64, f64) {
    let mut min_pos = i32::MAX;
    let mut max_pos = i32::MIN;
    for &p in &ev.staff_positions {
        if p < min_pos {
            min_pos = p;
        }
        if p > max_pos {
            max_pos = p;
        }
    }
    if min_pos == i32::MAX {
        let center = staff_pos_to_y(ev.staff_index, 0, config);
        return (center, center);
    }
    (
        staff_pos_to_y(ev.staff_index, min_pos, config),
        staff_pos_to_y(ev.staff_index, max_pos, config),
    )
}

fn is_concave_contour(ys: &[f64], direction: StemDirection) -> bool {
    if ys.len() < 3 {
        return false;
    }
    let first = ys[0];
    let last = ys[ys.len() - 1];
    let eps = 1e-9;

    if (first - last).abs() <= eps {
        return true;
    }

    match direction {
        StemDirection::Up => {
            let max_end = first.max(last);
            ys[1..ys.len() - 1].iter().any(|&y| y > max_end + eps)
        }
        StemDirection::Down => {
            let min_end = first.min(last);
            ys[1..ys.len() - 1].iter().any(|&y| y < min_end - eps)
        }
    }
}

fn choose_beamlet_direction(
    group: &[&ScoreEvent],
    idx: usize,
    sub_beat_ticks: u32,
) -> BeamletDirection {
    if idx == 0 {
        return BeamletDirection::Right;
    }
    if idx + 1 >= group.len() {
        return BeamletDirection::Left;
    }

    let current = group[idx];
    let prev = group[idx - 1];
    let next = group[idx + 1];

    let cur_sub = current.start_tick / sub_beat_ticks.max(1);
    let prev_sub = prev.start_tick / sub_beat_ticks.max(1);
    let next_sub = next.start_tick / sub_beat_ticks.max(1);

    if cur_sub == prev_sub && cur_sub != next_sub {
        return BeamletDirection::Left;
    }
    if cur_sub == next_sub && cur_sub != prev_sub {
        return BeamletDirection::Right;
    }

    let prev_level = prev.duration_kind.beam_level();
    let next_level = next.duration_kind.beam_level();
    if prev_level > next_level {
        return BeamletDirection::Left;
    }
    if next_level > prev_level {
        return BeamletDirection::Right;
    }

    let gap_prev = current.start_tick.saturating_sub(prev.start_tick);
    let gap_next = next.start_tick.saturating_sub(current.start_tick);
    if gap_prev <= gap_next {
        BeamletDirection::Left
    } else {
        BeamletDirection::Right
    }
}

fn build_secondary_and_beamlets(
    group: &[&ScoreEvent],
    max_level: u8,
    primary_x0: f64,
    primary_y0: f64,
    slope: f64,
    inward_sign: f64,
    sub_beat_ticks: u32,
    config: &BeamLayoutConfig,
) -> (Vec<BeamSegment>, Vec<BeamletSegment>) {
    let mut secondary_beams = Vec::new();
    let mut beamlets = Vec::new();
    let stride = config.beam_stride();

    for level in 2..=max_level {
        let y_offset = inward_sign * f64::from(level - 1) * stride;
        let mut run_start: Option<usize> = None;

        for idx in 0..=group.len() {
            let qualifies = if idx < group.len() {
                group[idx].duration_kind.beam_level() >= level
            } else {
                false
            };

            let sub_beat_break = if qualifies && config.break_secondary_at_sub_beat {
                if let Some(start_idx) = run_start {
                    if idx > start_idx {
                        let prev_sub = group[idx - 1].start_tick / sub_beat_ticks.max(1);
                        let cur_sub = group[idx].start_tick / sub_beat_ticks.max(1);
                        cur_sub != prev_sub
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            };

            if !qualifies || sub_beat_break {
                if let Some(start_idx) = run_start {
                    let end_idx = idx - 1;
                    if end_idx > start_idx {
                        let x_start = group[start_idx].x_coord;
                        let x_end = group[end_idx].x_coord;
                        let y_start = primary_y0 + slope * (x_start - primary_x0) + y_offset;
                        let y_end = primary_y0 + slope * (x_end - primary_x0) + y_offset;
                        secondary_beams.push(BeamSegment {
                            level,
                            x_start,
                            y_start,
                            x_end,
                            y_end,
                            thickness: config.beam_thickness,
                        });
                    } else {
                        let dir = choose_beamlet_direction(group, start_idx, sub_beat_ticks);
                        let x_anchor = group[start_idx].x_coord;
                        let max_span = match dir {
                            BeamletDirection::Right => {
                                if start_idx + 1 < group.len() {
                                    ((group[start_idx + 1].x_coord - x_anchor).abs() * 0.5)
                                        .min(config.beamlet_length)
                                } else {
                                    config.beamlet_length
                                }
                            }
                            BeamletDirection::Left => {
                                if start_idx > 0 {
                                    ((x_anchor - group[start_idx - 1].x_coord).abs() * 0.5)
                                        .min(config.beamlet_length)
                                } else {
                                    config.beamlet_length
                                }
                            }
                        };
                        let x_end = match dir {
                            BeamletDirection::Right => x_anchor + max_span,
                            BeamletDirection::Left => x_anchor - max_span,
                        };
                        let y_start = primary_y0 + slope * (x_anchor - primary_x0) + y_offset;
                        let y_end = primary_y0 + slope * (x_end - primary_x0) + y_offset;
                        beamlets.push(BeamletSegment {
                            level,
                            event_id: group[start_idx].id,
                            direction: dir,
                            x_start: x_anchor,
                            y_start,
                            x_end,
                            y_end,
                            thickness: config.beam_thickness,
                        });
                    }
                    run_start = None;
                }
            }

            if qualifies && run_start.is_none() {
                run_start = Some(idx);
            }
        }
    }

    (secondary_beams, beamlets)
}

fn solve_beam_group(
    voice_id: u8,
    measure_index: u32,
    beat_group_index: usize,
    group: &[&ScoreEvent],
    role: VoiceRole,
    sub_beat_ticks: u32,
    config: &BeamLayoutConfig,
) -> BeamGroupLayout {
    let mut staff_set = BTreeSet::new();
    let mut max_level = 1u8;
    for ev in group {
        staff_set.insert(ev.staff_index);
        let lvl = ev.duration_kind.beam_level();
        if lvl > max_level {
            max_level = lvl;
        }
    }

    let is_cross_staff = staff_set.len() > 1;
    let is_kneed = is_cross_staff;
    let stem_direction = decide_stem_direction(group, role);
    let extra_levels_height = f64::from(max_level.saturating_sub(1)) * config.beam_stride();
    let required_stem_length = config.min_stem_length + extra_levels_height;

    let x_first = group[0].x_coord;
    let x_last = group[group.len() - 1].x_coord;
    let dx = x_last - x_first;

    if is_kneed {
        let min_staff = match staff_set.iter().next() {
            Some(&s) => s,
            None => 0,
        };
        let mut upper_lowest_y = f64::INFINITY;
        let mut lower_highest_y = f64::NEG_INFINITY;

        for ev in group {
            let (low_y, high_y) = note_extremes_y(ev, config);
            if ev.staff_index == min_staff {
                if low_y < upper_lowest_y {
                    upper_lowest_y = low_y;
                }
            } else if high_y > lower_highest_y {
                lower_highest_y = high_y;
            }
        }

        let beam_y = if upper_lowest_y.is_finite() && lower_highest_y.is_finite() {
            (upper_lowest_y + lower_highest_y) * 0.5
        } else {
            -0.5 * config.inter_staff_distance
        };

        let slope = 0.0;
        let primary_beam = BeamSegment {
            level: 1,
            x_start: x_first,
            y_start: beam_y,
            x_end: x_last,
            y_end: beam_y,
            thickness: config.beam_thickness,
        };

        let stems: Vec<StemGeometry> = group
            .iter()
            .map(|ev| {
                let (low_y, high_y) = note_extremes_y(ev, config);
                let dir = if ev.staff_index == min_staff {
                    StemDirection::Down
                } else {
                    StemDirection::Up
                };
                let y_notehead = match dir {
                    StemDirection::Down => high_y,
                    StemDirection::Up => low_y,
                };
                StemGeometry {
                    event_id: ev.id,
                    staff_index: ev.staff_index,
                    direction: dir,
                    x: ev.x_coord,
                    y_notehead,
                    y_beam: beam_y,
                    length: (beam_y - y_notehead).abs(),
                }
            })
            .collect();

        let (secondary_beams, beamlets) = build_secondary_and_beamlets(
            group,
            max_level,
            x_first,
            beam_y,
            slope,
            1.0,
            sub_beat_ticks,
            config,
        );

        return BeamGroupLayout {
            voice_id,
            measure_index,
            beat_group_index,
            event_ids: group.iter().map(|e| e.id).collect(),
            stem_direction,
            is_cross_staff,
            is_kneed,
            slope,
            slope_clamped: false,
            primary_beam,
            secondary_beams,
            beamlets,
            stems,
        };
    }

    let anchor_ys: Vec<f64> = group
        .iter()
        .map(|ev| {
            let (low_y, high_y) = note_extremes_y(ev, config);
            match stem_direction {
                StemDirection::Up => high_y,
                StemDirection::Down => low_y,
            }
        })
        .collect();

    let (slope, slope_clamped) =
        if dx.abs() <= 1e-9 || is_concave_contour(&anchor_ys, stem_direction) {
            (0.0, false)
        } else {
            let raw_dy = anchor_ys[anchor_ys.len() - 1] - anchor_ys[0];
            let raw_slope = raw_dy / dx;
            let max_slope_from_rise = config.max_beam_rise / dx.abs();
            let effective_max_slope = config.max_slope.min(max_slope_from_rise);
            let clamped_slope = raw_slope.clamp(-effective_max_slope, effective_max_slope);
            let was_clamped = (clamped_slope - raw_slope).abs() > 1e-9;
            (clamped_slope, was_clamped)
        };

    let mut y0 = match stem_direction {
        StemDirection::Up => anchor_ys[0] + required_stem_length,
        StemDirection::Down => anchor_ys[0] - required_stem_length,
    };

    for (ev, &anchor_y) in group.iter().zip(anchor_ys.iter()) {
        let beam_y_at_note = y0 + slope * (ev.x_coord - x_first);
        match stem_direction {
            StemDirection::Up => {
                let min_allowed = anchor_y + required_stem_length;
                if beam_y_at_note < min_allowed {
                    y0 += min_allowed - beam_y_at_note;
                }
            }
            StemDirection::Down => {
                let max_allowed = anchor_y - required_stem_length;
                if beam_y_at_note > max_allowed {
                    y0 -= beam_y_at_note - max_allowed;
                }
            }
        }
    }

    let y_end = y0 + slope * dx;
    let primary_beam = BeamSegment {
        level: 1,
        x_start: x_first,
        y_start: y0,
        x_end: x_last,
        y_end,
        thickness: config.beam_thickness,
    };

    let stems: Vec<StemGeometry> = group
        .iter()
        .map(|ev| {
            let (low_y, high_y) = note_extremes_y(ev, config);
            let y_notehead = match stem_direction {
                StemDirection::Up => low_y,
                StemDirection::Down => high_y,
            };
            let y_beam = y0 + slope * (ev.x_coord - x_first);
            StemGeometry {
                event_id: ev.id,
                staff_index: ev.staff_index,
                direction: stem_direction,
                x: ev.x_coord,
                y_notehead,
                y_beam,
                length: (y_beam - y_notehead).abs(),
            }
        })
        .collect();

    let inward_sign = match stem_direction {
        StemDirection::Up => -1.0,
        StemDirection::Down => 1.0,
    };

    let (secondary_beams, beamlets) = build_secondary_and_beamlets(
        group,
        max_level,
        x_first,
        y0,
        slope,
        inward_sign,
        sub_beat_ticks,
        config,
    );

    BeamGroupLayout {
        voice_id,
        measure_index,
        beat_group_index,
        event_ids: group.iter().map(|e| e.id).collect(),
        stem_direction,
        is_cross_staff,
        is_kneed,
        slope,
        slope_clamped,
        primary_beam,
        secondary_beams,
        beamlets,
        stems,
    }
}

fn build_flagged_note(
    ev: &ScoreEvent,
    role: VoiceRole,
    config: &BeamLayoutConfig,
) -> FlaggedNoteLayout {
    let dir = decide_stem_direction(&[ev], role);
    let (low_y, high_y) = note_extremes_y(ev, config);
    let flag_count = ev.duration_kind.beam_level();
    let extra = f64::from(flag_count.saturating_sub(1)) * config.beam_stride();
    let required = config.min_stem_length + extra;
    let (y_notehead, y_beam) = match dir {
        StemDirection::Up => (low_y, high_y + required),
        StemDirection::Down => (high_y, low_y - required),
    };
    FlaggedNoteLayout {
        event_id: ev.id,
        voice_id: ev.voice_id,
        staff_index: ev.staff_index,
        flag_count,
        stem: StemGeometry {
            event_id: ev.id,
            staff_index: ev.staff_index,
            direction: dir,
            x: ev.x_coord,
            y_notehead,
            y_beam,
            length: (y_beam - y_notehead).abs(),
        },
    }
}

pub fn layout_score_beams(
    time_signature: &TimeSignature,
    grouping_policy: &BeatGroupingPolicy,
    config: &BeamLayoutConfig,
    voice_roles: &BTreeMap<u8, VoiceRole>,
    events: &[ScoreEvent],
) -> Result<ScoreBeamLayoutPlan, BeamLayoutError> {
    config.validate()?;
    let beat_spans = grouping_policy.resolve_measure_groups(time_signature)?;
    if events.is_empty() {
        return Err(BeamLayoutError::EmptyNoteStream);
    }

    let mut per_voice: BTreeMap<u8, Vec<&ScoreEvent>> = BTreeMap::new();
    for (idx, ev) in events.iter().enumerate() {
        if ev.duration_ticks == 0 {
            return Err(BeamLayoutError::InvalidNoteDuration { index: idx });
        }
        if !ev.x_coord.is_finite() {
            return Err(BeamLayoutError::InvalidXCoord { event_id: ev.id });
        }
        if !ev.is_rest && ev.staff_positions.is_empty() {
            return Err(BeamLayoutError::EmptyNotePitches { event_id: ev.id });
        }
        let voice_list = per_voice.entry(ev.voice_id).or_default();
        if let Some(prev) = voice_list.last() {
            if ev.start_tick < prev.start_tick {
                return Err(BeamLayoutError::NonMonotonicTick {
                    index: idx,
                    previous_tick: prev.start_tick,
                    current_tick: ev.start_tick,
                });
            }
        }
        voice_list.push(ev);
    }

    let measure_ticks = time_signature.measure_ticks();
    let sub_beat_ticks = time_signature.sub_beat_ticks();
    let mut beam_groups = Vec::new();
    let mut flagged_notes = Vec::new();
    let mut unbeamed_event_ids = Vec::new();

    for (&voice_id, voice_events) in &per_voice {
        let role = match voice_roles.get(&voice_id) {
            Some(&r) => r,
            None => VoiceRole::SingleVoice,
        };
        let mut current_group: Vec<&ScoreEvent> = Vec::new();
        let mut current_key: Option<(u32, usize)> = None;

        for &ev in voice_events {
            if ev.is_rest || !ev.duration_kind.is_beamable() {
                if current_group.len() >= 2 {
                    if let Some((m_idx, bg_idx)) = current_key {
                        beam_groups.push(solve_beam_group(
                            voice_id,
                            m_idx,
                            bg_idx,
                            &current_group,
                            role,
                            sub_beat_ticks,
                            config,
                        ));
                    }
                } else if let Some(single) = current_group.first() {
                    flagged_notes.push(build_flagged_note(single, role, config));
                }
                current_group.clear();
                current_key = None;
                unbeamed_event_ids.push(ev.id);
                continue;
            }

            let m_idx = ev.start_tick / measure_ticks;
            let tick_in_m = ev.start_tick % measure_ticks;
            let bg_idx = locate_beat_group(tick_in_m, &beat_spans);
            let key = (m_idx, bg_idx);

            if current_key != Some(key) {
                if current_group.len() >= 2 {
                    if let Some((prev_m, prev_bg)) = current_key {
                        beam_groups.push(solve_beam_group(
                            voice_id,
                            prev_m,
                            prev_bg,
                            &current_group,
                            role,
                            sub_beat_ticks,
                            config,
                        ));
                    }
                } else if let Some(single) = current_group.first() {
                    flagged_notes.push(build_flagged_note(single, role, config));
                }
                current_group.clear();
                current_key = Some(key);
            }
            current_group.push(ev);
        }

        if current_group.len() >= 2 {
            if let Some((prev_m, prev_bg)) = current_key {
                beam_groups.push(solve_beam_group(
                    voice_id,
                    prev_m,
                    prev_bg,
                    &current_group,
                    role,
                    sub_beat_ticks,
                    config,
                ));
            }
        } else if let Some(single) = current_group.first() {
            flagged_notes.push(build_flagged_note(single, role, config));
        }
    }

    let mut diagnostics = BTreeMap::new();
    let secondary_count: usize = beam_groups.iter().map(|g| g.secondary_beams.len()).sum();
    let beamlet_count: usize = beam_groups.iter().map(|g| g.beamlets.len()).sum();
    let kneed_count = beam_groups.iter().filter(|g| g.is_kneed).count();
    let clamped_count = beam_groups.iter().filter(|g| g.slope_clamped).count();

    diagnostics.insert("beam_group_count".to_string(), beam_groups.len());
    diagnostics.insert("secondary_beam_count".to_string(), secondary_count);
    diagnostics.insert("beamlet_count".to_string(), beamlet_count);
    diagnostics.insert("kneed_group_count".to_string(), kneed_count);
    diagnostics.insert("clamped_slope_count".to_string(), clamped_count);
    diagnostics.insert("flagged_note_count".to_string(), flagged_notes.len());
    diagnostics.insert("unbeamed_event_count".to_string(), unbeamed_event_ids.len());

    Ok(ScoreBeamLayoutPlan {
        measure_ticks,
        meter_class: time_signature.classify(),
        beat_group_boundaries: beat_spans,
        beam_groups,
        flagged_notes,
        unbeamed_event_ids,
        diagnostics,
    })
}
