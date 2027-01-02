use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u32 = 960;
const MIN_BEAM_THICKNESS_SP: f64 = 0.40;
const MAX_BEAM_THICKNESS_SP: f64 = 0.60;
const DEFAULT_BEAM_THICKNESS_SP: f64 = 0.50;
const DEFAULT_SUBBEAM_STRIDE_SP: f64 = 0.75;
const DEFAULT_MIN_BEAM_GAP_SP: f64 = 0.25;
const DEFAULT_MIN_STEM_LENGTH_SP: f64 = 2.50;
const DEFAULT_MAX_SLOPE: f64 = 0.25;
const DEFAULT_BEAMLET_LENGTH_SP: f64 = 1.10;
const MIN_BEAMLET_LENGTH_SP: f64 = 0.65;
const MAX_BEAMLET_LENGTH_SP: f64 = 1.50;
const DEFAULT_BEAMLET_MAX_SPAN_RATIO: f64 = 0.45;
const MAX_BEAM_DEPTH: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MeterCategory {
    Simple,
    Compound,
    AdditiveCompound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestBreakPolicy {
    BreakAllBeams,
    KeepPrimaryBreakSecondary,
    AllowOuterRestExtension,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubbeamBreakMode {
    AtSubdivisionUnit,
    ContinuousWithinBeat,
    GouldAdaptive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeamletDirection {
    None,
    TowardPrev,
    TowardNext,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamGeometryConfig {
    pub beam_thickness_sp: f64,
    pub subbeam_stride_sp: f64,
    pub min_beam_gap_sp: f64,
    pub min_stem_length_sp: f64,
    pub max_slope: f64,
    pub beamlet_length_sp: f64,
    pub beamlet_max_span_ratio: f64,
    pub force_flat_on_alternating: bool,
}

impl Default for BeamGeometryConfig {
    fn default() -> Self {
        Self::standard()
    }
}

impl BeamGeometryConfig {
    pub fn standard() -> Self {
        Self {
            beam_thickness_sp: DEFAULT_BEAM_THICKNESS_SP,
            subbeam_stride_sp: DEFAULT_SUBBEAM_STRIDE_SP,
            min_beam_gap_sp: DEFAULT_MIN_BEAM_GAP_SP,
            min_stem_length_sp: DEFAULT_MIN_STEM_LENGTH_SP,
            max_slope: DEFAULT_MAX_SLOPE,
            beamlet_length_sp: DEFAULT_BEAMLET_LENGTH_SP,
            beamlet_max_span_ratio: DEFAULT_BEAMLET_MAX_SPAN_RATIO,
            force_flat_on_alternating: true,
        }
    }

    pub fn validate(&self) -> Result<(), BeamSpecError> {
        if !self.beam_thickness_sp.is_finite()
            || self.beam_thickness_sp < MIN_BEAM_THICKNESS_SP
            || self.beam_thickness_sp > MAX_BEAM_THICKNESS_SP
        {
            return Err(BeamSpecError::InvalidGeometry {
                field: "beam_thickness_sp",
                detail: "主梁厚度必须位于 0.40 到 0.60 sp 区间内",
            });
        }
        if !self.subbeam_stride_sp.is_finite() || self.subbeam_stride_sp <= self.beam_thickness_sp {
            return Err(BeamSpecError::InvalidGeometry {
                field: "subbeam_stride_sp",
                detail: "次梁步进间距必须严格大于主梁厚度",
            });
        }
        if !self.min_beam_gap_sp.is_finite()
            || self.min_beam_gap_sp < 0.15
            || self.subbeam_stride_sp - self.beam_thickness_sp + 1e-9 < self.min_beam_gap_sp
        {
            return Err(BeamSpecError::InvalidGeometry {
                field: "min_beam_gap_sp",
                detail: "梁间最小净空不得小于 0.15 sp 且不得超过步进差值",
            });
        }
        if !self.min_stem_length_sp.is_finite() || self.min_stem_length_sp < 2.0 {
            return Err(BeamSpecError::InvalidGeometry {
                field: "min_stem_length_sp",
                detail: "最短符杆长度不得小于 2.0 sp",
            });
        }
        if !self.max_slope.is_finite() || self.max_slope < 0.0 || self.max_slope > 0.40 {
            return Err(BeamSpecError::InvalidGeometry {
                field: "max_slope",
                detail: "符梁最大斜率必须位于 0.0 到 0.40 sp/sp 区间内",
            });
        }
        if !self.beamlet_length_sp.is_finite()
            || self.beamlet_length_sp < MIN_BEAMLET_LENGTH_SP
            || self.beamlet_length_sp > MAX_BEAMLET_LENGTH_SP
        {
            return Err(BeamSpecError::InvalidGeometry {
                field: "beamlet_length_sp",
                detail: "断梁短杠长度必须位于 0.65 到 1.50 sp 区间内",
            });
        }
        if !self.beamlet_max_span_ratio.is_finite()
            || self.beamlet_max_span_ratio <= 0.0
            || self.beamlet_max_span_ratio > 0.50
        {
            return Err(BeamSpecError::InvalidGeometry {
                field: "beamlet_max_span_ratio",
                detail: "断梁短杠占相邻跨度比例上限必须位于 (0.0, 0.50] 区间内",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompoundMeterSpec {
    pub numerator: u16,
    pub denominator: u16,
    pub beat_groups: Vec<u16>,
    pub ppq: u32,
    pub category: MeterCategory,
    pub rest_policy: RestBreakPolicy,
    pub subbeam_mode: SubbeamBreakMode,
    pub geometry: BeamGeometryConfig,
}

impl CompoundMeterSpec {
    pub fn compound(numerator: u16, denominator: u16, ppq: u32) -> Result<Self, BeamSpecError> {
        if numerator < 6 || !numerator.is_multiple_of(3) {
            return Err(BeamSpecError::UnsupportedCompoundMeter {
                numerator,
                denominator,
            });
        }
        let group_count = usize::from(numerator / 3);
        let beat_groups = vec![3_u16; group_count];
        let spec = Self {
            numerator,
            denominator,
            beat_groups,
            ppq,
            category: MeterCategory::Compound,
            rest_policy: RestBreakPolicy::BreakAllBeams,
            subbeam_mode: SubbeamBreakMode::AtSubdivisionUnit,
            geometry: BeamGeometryConfig::standard(),
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn from_groups(
        denominator: u16,
        beat_groups: Vec<u16>,
        ppq: u32,
    ) -> Result<Self, BeamSpecError> {
        if beat_groups.is_empty() || beat_groups.contains(&0) {
            return Err(BeamSpecError::InvalidBeatGroups);
        }
        let mut total: u16 = 0;
        for &g in &beat_groups {
            total = total
                .checked_add(g)
                .ok_or(BeamSpecError::ArithmeticOverflow {
                    context: "拍组分子累加溢出",
                })?;
        }
        let all_three = beat_groups.iter().all(|&g| g == 3);
        let category = if all_three && total >= 6 {
            MeterCategory::Compound
        } else if beat_groups.len() >= 2 && beat_groups.iter().any(|&g| g == 3) {
            MeterCategory::AdditiveCompound
        } else {
            MeterCategory::Simple
        };
        let spec = Self {
            numerator: total,
            denominator,
            beat_groups,
            ppq,
            category,
            rest_policy: RestBreakPolicy::BreakAllBeams,
            subbeam_mode: SubbeamBreakMode::AtSubdivisionUnit,
            geometry: BeamGeometryConfig::standard(),
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn six_eight(ppq: u32) -> Result<Self, BeamSpecError> {
        Self::compound(6, 8, ppq)
    }

    pub fn nine_eight(ppq: u32) -> Result<Self, BeamSpecError> {
        Self::compound(9, 8, ppq)
    }

    pub fn twelve_eight(ppq: u32) -> Result<Self, BeamSpecError> {
        Self::compound(12, 8, ppq)
    }

    pub fn six_four(ppq: u32) -> Result<Self, BeamSpecError> {
        Self::compound(6, 4, ppq)
    }

    pub fn five_eight_three_two(ppq: u32) -> Result<Self, BeamSpecError> {
        Self::from_groups(8, vec![3, 2], ppq)
    }

    pub fn seven_eight_two_two_three(ppq: u32) -> Result<Self, BeamSpecError> {
        Self::from_groups(8, vec![2, 2, 3], ppq)
    }

    pub fn default_ppq() -> u32 {
        DEFAULT_PPQ
    }

    pub fn validate(&self) -> Result<(), BeamSpecError> {
        if self.ppq == 0 {
            return Err(BeamSpecError::InvalidPpq { ppq: self.ppq });
        }
        if !matches!(self.denominator, 2 | 4 | 8 | 16 | 32) {
            return Err(BeamSpecError::InvalidDenominator {
                denominator: self.denominator,
            });
        }
        if self.beat_groups.is_empty() || self.beat_groups.contains(&0) {
            return Err(BeamSpecError::InvalidBeatGroups);
        }
        let mut sum: u16 = 0;
        for &g in &self.beat_groups {
            sum = sum
                .checked_add(g)
                .ok_or(BeamSpecError::ArithmeticOverflow {
                    context: "校验拍组时分子溢出",
                })?;
        }
        if sum != self.numerator {
            return Err(BeamSpecError::BeatGroupSumMismatch {
                numerator: self.numerator,
                group_sum: sum,
            });
        }
        let whole_ticks =
            u64::from(self.ppq)
                .checked_mul(4)
                .ok_or(BeamSpecError::ArithmeticOverflow {
                    context: "计算全音符 tick 时溢出",
                })?;
        if !whole_ticks.is_multiple_of(u64::from(self.denominator)) {
            return Err(BeamSpecError::NonIntegralUnitTicks {
                ppq: self.ppq,
                denominator: self.denominator,
            });
        }
        self.geometry.validate()?;
        Ok(())
    }

    pub fn unit_ticks(&self) -> Result<u64, BeamSpecError> {
        let whole_ticks =
            u64::from(self.ppq)
                .checked_mul(4)
                .ok_or(BeamSpecError::ArithmeticOverflow {
                    context: "计算单位拍 tick 时溢出",
                })?;
        let den = u64::from(self.denominator);
        if den == 0 || !whole_ticks.is_multiple_of(den) {
            return Err(BeamSpecError::NonIntegralUnitTicks {
                ppq: self.ppq,
                denominator: self.denominator,
            });
        }
        Ok(whole_ticks / den)
    }

    pub fn bar_ticks(&self) -> Result<u64, BeamSpecError> {
        let unit = self.unit_ticks()?;
        unit.checked_mul(u64::from(self.numerator))
            .ok_or(BeamSpecError::ArithmeticOverflow {
                context: "计算小节总 tick 时溢出",
            })
    }

    pub fn beat_boundaries(&self) -> Result<Vec<(u64, u64)>, BeamSpecError> {
        let unit = self.unit_ticks()?;
        let mut cursor: u64 = 0;
        let mut out = Vec::with_capacity(self.beat_groups.len());
        for &units in &self.beat_groups {
            let span =
                unit.checked_mul(u64::from(units))
                    .ok_or(BeamSpecError::ArithmeticOverflow {
                        context: "计算拍组边界时溢出",
                    })?;
            let end = cursor
                .checked_add(span)
                .ok_or(BeamSpecError::ArithmeticOverflow {
                    context: "累加拍组结束边界时溢出",
                })?;
            out.push((cursor, end));
            cursor = end;
        }
        Ok(out)
    }

    pub fn beat_index_for_tick(&self, tick: u64) -> Result<Option<usize>, BeamSpecError> {
        let bounds = self.beat_boundaries()?;
        for (idx, &(start, end)) in bounds.iter().enumerate() {
            if tick >= start && tick < end {
                return Ok(Some(idx));
            }
        }
        Ok(None)
    }

    pub fn subdivision_boundaries(&self, beat_index: usize) -> Result<Vec<u64>, BeamSpecError> {
        let bounds = self.beat_boundaries()?;
        let &(start, end) = bounds
            .get(beat_index)
            .ok_or(BeamSpecError::InvalidBeatIndex { beat_index })?;
        let unit = self.unit_ticks()?;
        let mut marks = Vec::new();
        let mut pos = start;
        while pos <= end {
            marks.push(pos);
            pos = pos
                .checked_add(unit)
                .ok_or(BeamSpecError::ArithmeticOverflow {
                    context: "计算细分边界时溢出",
                })?;
        }
        Ok(marks)
    }

    pub fn is_subdivision_boundary(&self, tick: u64) -> Result<bool, BeamSpecError> {
        let unit = self.unit_ticks()?;
        let bar = self.bar_ticks()?;
        Ok(tick <= bar && tick.is_multiple_of(unit))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamNoteEvent {
    pub note_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub beam_depth: u8,
    pub is_rest: bool,
    pub staff_pos_sp: f64,
    pub x_sp: f64,
    pub stem_up: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubbeamSegment {
    pub level: u8,
    pub start_index: usize,
    pub end_index: usize,
    pub start_note_id: u64,
    pub end_note_id: u64,
    pub start_tick: u64,
    pub end_tick: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamletSpec {
    pub note_index: usize,
    pub note_id: u64,
    pub level: u8,
    pub direction: BeamletDirection,
    pub length_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamGroupPlan {
    pub group_id: u32,
    pub beat_index: usize,
    pub note_indices: Vec<usize>,
    pub note_ids: Vec<u64>,
    pub has_interior_rest: bool,
    pub primary_span_ticks: u64,
    pub slope: f64,
    pub is_flat: bool,
    pub subbeams: Vec<SubbeamSegment>,
    pub beamlets: Vec<BeamletSpec>,
    pub min_stem_length_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamLayoutSummary {
    pub total_groups: usize,
    pub total_subbeams: usize,
    pub total_beamlets: usize,
    pub flat_groups: usize,
    pub max_abs_slope: f64,
    pub level_counts: BTreeMap<u8, usize>,
    pub groups_per_beat: BTreeMap<usize, usize>,
    pub unbeamed_note_ids: BTreeSet<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamLayoutResult {
    pub groups: Vec<BeamGroupPlan>,
    pub summary: BeamLayoutSummary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeamSpecError {
    InvalidPpq {
        ppq: u32,
    },
    InvalidDenominator {
        denominator: u16,
    },
    UnsupportedCompoundMeter {
        numerator: u16,
        denominator: u16,
    },
    InvalidBeatGroups,
    BeatGroupSumMismatch {
        numerator: u16,
        group_sum: u16,
    },
    NonIntegralUnitTicks {
        ppq: u32,
        denominator: u16,
    },
    InvalidBeatIndex {
        beat_index: usize,
    },
    InvalidGeometry {
        field: &'static str,
        detail: &'static str,
    },
    InvalidEventDuration {
        note_id: u64,
    },
    InvalidEventDepth {
        note_id: u64,
        beam_depth: u8,
    },
    InvalidEventCoordinate {
        note_id: u64,
    },
    EventOutOfBar {
        note_id: u64,
        start_tick: u64,
        bar_ticks: u64,
    },
    EventCrossesBarline {
        note_id: u64,
        end_tick: u64,
        bar_ticks: u64,
    },
    UnsortedEvents {
        prev_tick: u64,
        curr_tick: u64,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
    ValidationFailed {
        detail: String,
    },
}

impl fmt::Display for BeamSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => {
                write!(f, "无效的每四分音符 tick 精度：{ppq}（必须大于 0）")
            }
            Self::InvalidDenominator { denominator } => {
                write!(f, "不支持的拍号分母：{denominator}（仅允许 2/4/8/16/32）")
            }
            Self::UnsupportedCompoundMeter {
                numerator,
                denominator,
            } => write!(
                f,
                "拍号 {numerator}/{denominator} 不是标准复拍子（分子须大于等于 6 且可被 3 整除）"
            ),
            Self::InvalidBeatGroups => write!(f, "拍组划分列表不能为空且不得包含 0"),
            Self::BeatGroupSumMismatch {
                numerator,
                group_sum,
            } => write!(
                f,
                "拍组划分总和（{group_sum}）与拍号分子（{numerator}）不一致"
            ),
            Self::NonIntegralUnitTicks { ppq, denominator } => {
                write!(f, "精度 {ppq} 无法整除分母 {denominator} 对应的单位拍")
            }
            Self::InvalidBeatIndex { beat_index } => write!(f, "拍组索引越界：{beat_index}"),
            Self::InvalidGeometry { field, detail } => {
                write!(f, "符梁几何参数 {field} 非法：{detail}")
            }
            Self::InvalidEventDuration { note_id } => {
                write!(f, "音符事件 {note_id} 的时值必须大于 0")
            }
            Self::InvalidEventDepth {
                note_id,
                beam_depth,
            } => write!(
                f,
                "音符事件 {note_id} 的符梁层级 {beam_depth} 超出范围（最大 {MAX_BEAM_DEPTH}）"
            ),
            Self::InvalidEventCoordinate { note_id } => {
                write!(f, "音符事件 {note_id} 包含非有限谱位或横坐标")
            }
            Self::EventOutOfBar {
                note_id,
                start_tick,
                bar_ticks,
            } => write!(
                f,
                "音符事件 {note_id} 起始位置 {start_tick} 超出小节总长度 {bar_ticks}"
            ),
            Self::EventCrossesBarline {
                note_id,
                end_tick,
                bar_ticks,
            } => write!(
                f,
                "音符事件 {note_id} 结束位置 {end_tick} 跨越小节线 {bar_ticks}"
            ),
            Self::UnsortedEvents {
                prev_tick,
                curr_tick,
            } => write!(
                f,
                "音符事件未按起始 tick 非递减排序：前项 {prev_tick} 大于当前项 {curr_tick}"
            ),
            Self::ArithmeticOverflow { context } => write!(f, "整数运算溢出：{context}"),
            Self::ValidationFailed { detail } => write!(f, "连梁排版校验失败：{detail}"),
        }
    }
}

impl Error for BeamSpecError {}

fn validate_events(
    spec: &CompoundMeterSpec,
    events: &[BeamNoteEvent],
) -> Result<(), BeamSpecError> {
    let bar_ticks = spec.bar_ticks()?;
    let mut prev_tick: Option<u64> = None;
    for ev in events {
        if ev.duration_ticks == 0 {
            return Err(BeamSpecError::InvalidEventDuration {
                note_id: ev.note_id,
            });
        }
        if ev.beam_depth > MAX_BEAM_DEPTH {
            return Err(BeamSpecError::InvalidEventDepth {
                note_id: ev.note_id,
                beam_depth: ev.beam_depth,
            });
        }
        if !ev.staff_pos_sp.is_finite() || !ev.x_sp.is_finite() {
            return Err(BeamSpecError::InvalidEventCoordinate {
                note_id: ev.note_id,
            });
        }
        if ev.start_tick >= bar_ticks {
            return Err(BeamSpecError::EventOutOfBar {
                note_id: ev.note_id,
                start_tick: ev.start_tick,
                bar_ticks,
            });
        }
        let end_tick = ev.start_tick.checked_add(ev.duration_ticks).ok_or(
            BeamSpecError::ArithmeticOverflow {
                context: "计算音符结束 tick 时溢出",
            },
        )?;
        if end_tick > bar_ticks {
            return Err(BeamSpecError::EventCrossesBarline {
                note_id: ev.note_id,
                end_tick,
                bar_ticks,
            });
        }
        if let Some(prev) = prev_tick
            && ev.start_tick < prev
        {
            return Err(BeamSpecError::UnsortedEvents {
                prev_tick: prev,
                curr_tick: ev.start_tick,
            });
        }
        prev_tick = Some(ev.start_tick);
    }
    Ok(())
}

pub fn compute_clamped_beam_slope(
    notes: &[&BeamNoteEvent],
    config: &BeamGeometryConfig,
) -> (f64, bool) {
    if notes.len() < 2 {
        return (0.0, true);
    }
    let first_y = notes[0].staff_pos_sp;
    let all_equal = notes
        .iter()
        .all(|n| (n.staff_pos_sp - first_y).abs() < 1e-6);
    if all_equal {
        return (0.0, true);
    }
    if config.force_flat_on_alternating && notes.len() >= 3 {
        let mut has_up = false;
        let mut has_down = false;
        for pair in notes.windows(2) {
            let dy = pair[1].staff_pos_sp - pair[0].staff_pos_sp;
            if dy > 1e-6 {
                has_up = true;
            } else if dy < -1e-6 {
                has_down = true;
            }
        }
        if has_up && has_down {
            let end_dy = (notes[notes.len() - 1].staff_pos_sp - first_y).abs();
            let max_interior_dev = notes
                .iter()
                .map(|n| (n.staff_pos_sp - first_y).abs())
                .fold(0.0_f64, f64::max);
            if end_dy < 0.5 || max_interior_dev >= end_dy * 1.5 {
                return (0.0, true);
            }
        }
    }

    let n = notes.len() as f64;
    let mean_x = notes.iter().map(|e| e.x_sp).sum::<f64>() / n;
    let mean_y = notes.iter().map(|e| e.staff_pos_sp).sum::<f64>() / n;
    let mut num = 0.0;
    let mut den = 0.0;
    for e in notes {
        let dx = e.x_sp - mean_x;
        let dy = e.staff_pos_sp - mean_y;
        num += dx * dy;
        den += dx * dx;
    }
    let raw_slope = if den.abs() < 1e-9 { 0.0 } else { num / den };
    let clamped = raw_slope.clamp(-config.max_slope, config.max_slope);
    let is_flat = clamped.abs() < 1e-6;
    if is_flat {
        (0.0, true)
    } else {
        (clamped, false)
    }
}

fn should_break_between(
    spec: &CompoundMeterSpec,
    unit_ticks: u64,
    beat_start: u64,
    level: u8,
    prev: &BeamNoteEvent,
    curr: &BeamNoteEvent,
) -> bool {
    if curr.start_tick > prev.start_tick.saturating_add(prev.duration_ticks) {
        return true;
    }
    if level <= 1 {
        return false;
    }
    let prev_sub = prev.start_tick.saturating_sub(beat_start) / unit_ticks;
    let curr_sub = curr.start_tick.saturating_sub(beat_start) / unit_ticks;
    match spec.subbeam_mode {
        SubbeamBreakMode::AtSubdivisionUnit => prev_sub != curr_sub,
        SubbeamBreakMode::ContinuousWithinBeat => false,
        SubbeamBreakMode::GouldAdaptive => {
            if prev_sub != curr_sub {
                level >= 2 && (prev.beam_depth != curr.beam_depth || level >= 3)
            } else {
                false
            }
        }
    }
}

fn build_subbeams_and_beamlets(
    spec: &CompoundMeterSpec,
    unit_ticks: u64,
    beat_start: u64,
    events: &[BeamNoteEvent],
    note_indices: &[usize],
) -> (Vec<SubbeamSegment>, Vec<BeamletSpec>) {
    let max_depth = note_indices
        .iter()
        .map(|&idx| events[idx].beam_depth)
        .max()
        .unwrap_or(0);
    let mut subbeams = Vec::new();
    let mut beamlets = Vec::new();

    if note_indices.len() < 2 || max_depth < 2 {
        return (subbeams, beamlets);
    }

    for level in 2..=max_depth {
        let mut covered = vec![false; note_indices.len()];
        let mut run_start: Option<usize> = None;

        for pos in 0..note_indices.len() {
            let ev = &events[note_indices[pos]];
            let eligible = ev.beam_depth >= level;
            if eligible {
                if let Some(rs) = run_start {
                    let prev_ev = &events[note_indices[pos - 1]];
                    if should_break_between(spec, unit_ticks, beat_start, level, prev_ev, ev) {
                        if pos - rs >= 2 {
                            for flag in covered.iter_mut().take(pos).skip(rs) {
                                *flag = true;
                            }
                            let first_idx = note_indices[rs];
                            let last_idx = note_indices[pos - 1];
                            subbeams.push(SubbeamSegment {
                                level,
                                start_index: first_idx,
                                end_index: last_idx,
                                start_note_id: events[first_idx].note_id,
                                end_note_id: events[last_idx].note_id,
                                start_tick: events[first_idx].start_tick,
                                end_tick: events[last_idx].start_tick,
                            });
                        }
                        run_start = Some(pos);
                    }
                } else {
                    run_start = Some(pos);
                }
            } else if let Some(rs) = run_start {
                if pos - rs >= 2 {
                    for flag in covered.iter_mut().take(pos).skip(rs) {
                        *flag = true;
                    }
                    let first_idx = note_indices[rs];
                    let last_idx = note_indices[pos - 1];
                    subbeams.push(SubbeamSegment {
                        level,
                        start_index: first_idx,
                        end_index: last_idx,
                        start_note_id: events[first_idx].note_id,
                        end_note_id: events[last_idx].note_id,
                        start_tick: events[first_idx].start_tick,
                        end_tick: events[last_idx].start_tick,
                    });
                }
                run_start = None;
            }
        }

        if let Some(rs) = run_start
            && note_indices.len() - rs >= 2
        {
            for flag in covered.iter_mut().skip(rs) {
                *flag = true;
            }
            let first_idx = note_indices[rs];
            let last_idx = note_indices[note_indices.len() - 1];
            subbeams.push(SubbeamSegment {
                level,
                start_index: first_idx,
                end_index: last_idx,
                start_note_id: events[first_idx].note_id,
                end_note_id: events[last_idx].note_id,
                start_tick: events[first_idx].start_tick,
                end_tick: events[last_idx].start_tick,
            });
        }

        for pos in 0..note_indices.len() {
            let idx = note_indices[pos];
            let ev = &events[idx];
            if ev.beam_depth < level || covered[pos] {
                continue;
            }
            let curr_sub = ev.start_tick.saturating_sub(beat_start) / unit_ticks;
            let direction = if pos == 0 {
                BeamletDirection::TowardNext
            } else if pos + 1 == note_indices.len() {
                BeamletDirection::TowardPrev
            } else {
                let prev_sub = events[note_indices[pos - 1]]
                    .start_tick
                    .saturating_sub(beat_start)
                    / unit_ticks;
                let next_sub = events[note_indices[pos + 1]]
                    .start_tick
                    .saturating_sub(beat_start)
                    / unit_ticks;
                if curr_sub == next_sub && curr_sub != prev_sub {
                    BeamletDirection::TowardNext
                } else if curr_sub == prev_sub && curr_sub != next_sub {
                    BeamletDirection::TowardPrev
                } else {
                    BeamletDirection::TowardPrev
                }
            };

            let neighbor_idx = match direction {
                BeamletDirection::TowardNext => note_indices.get(pos + 1).copied(),
                BeamletDirection::TowardPrev => {
                    if pos > 0 {
                        note_indices.get(pos - 1).copied()
                    } else {
                        None
                    }
                }
                BeamletDirection::None => None,
            };
            let length_sp = if let Some(n_idx) = neighbor_idx {
                let span = (ev.x_sp - events[n_idx].x_sp).abs();
                if span > 1e-6 {
                    spec.geometry
                        .beamlet_length_sp
                        .min(span * spec.geometry.beamlet_max_span_ratio)
                } else {
                    spec.geometry.beamlet_length_sp
                }
            } else {
                spec.geometry.beamlet_length_sp
            };

            beamlets.push(BeamletSpec {
                note_index: idx,
                note_id: ev.note_id,
                level,
                direction,
                length_sp,
            });
        }
    }

    (subbeams, beamlets)
}

fn flush_group(
    spec: &CompoundMeterSpec,
    unit_ticks: u64,
    beat_start: u64,
    beat_index: usize,
    events: &[BeamNoteEvent],
    note_indices: Vec<usize>,
    has_interior_rest: bool,
    group_id: &mut u32,
    groups: &mut Vec<BeamGroupPlan>,
    unbeamed: &mut BTreeSet<u64>,
) {
    if note_indices.len() < 2 {
        for idx in note_indices {
            unbeamed.insert(events[idx].note_id);
        }
        return;
    }
    let refs: Vec<&BeamNoteEvent> = note_indices.iter().map(|&i| &events[i]).collect();
    let (slope, is_flat) = compute_clamped_beam_slope(&refs, &spec.geometry);
    let first_tick = events[note_indices[0]].start_tick;
    let last_ev = &events[note_indices[note_indices.len() - 1]];
    let primary_span_ticks = last_ev
        .start_tick
        .saturating_add(last_ev.duration_ticks)
        .saturating_sub(first_tick);
    let note_ids: Vec<u64> = note_indices.iter().map(|&i| events[i].note_id).collect();
    let (subbeams, beamlets) =
        build_subbeams_and_beamlets(spec, unit_ticks, beat_start, events, &note_indices);

    let max_depth = note_indices
        .iter()
        .map(|&i| events[i].beam_depth)
        .max()
        .unwrap_or(1);
    let extra_levels = f64::from(max_depth.saturating_sub(1));
    let min_stem_length_sp = spec.geometry.min_stem_length_sp.max(
        spec.geometry.min_stem_length_sp + extra_levels * 0.5 * spec.geometry.subbeam_stride_sp,
    );

    groups.push(BeamGroupPlan {
        group_id: *group_id,
        beat_index,
        note_indices,
        note_ids,
        has_interior_rest,
        primary_span_ticks,
        slope,
        is_flat,
        subbeams,
        beamlets,
        min_stem_length_sp,
    });
    *group_id = group_id.saturating_add(1);
}

pub fn compute_compound_beam_layout(
    spec: &CompoundMeterSpec,
    events: &[BeamNoteEvent],
) -> Result<BeamLayoutResult, BeamSpecError> {
    spec.validate()?;
    validate_events(spec, events)?;

    let unit_ticks = spec.unit_ticks()?;
    let bounds = spec.beat_boundaries()?;

    let mut groups: Vec<BeamGroupPlan> = Vec::new();
    let mut unbeamed: BTreeSet<u64> = BTreeSet::new();
    let mut next_group_id: u32 = 1;

    let mut per_beat: Vec<Vec<usize>> = vec![Vec::new(); bounds.len()];
    for (idx, ev) in events.iter().enumerate() {
        if let Some(b_idx) = spec.beat_index_for_tick(ev.start_tick)? {
            per_beat[b_idx].push(idx);
        }
    }

    for (beat_index, indices) in per_beat.into_iter().enumerate() {
        let (beat_start, _beat_end) = bounds[beat_index];
        let mut current: Vec<usize> = Vec::new();
        let mut pending_rest = false;
        let mut group_has_rest = false;

        for idx in indices {
            let ev = &events[idx];
            if ev.is_rest {
                match spec.rest_policy {
                    RestBreakPolicy::BreakAllBeams => {
                        if !current.is_empty() {
                            flush_group(
                                spec,
                                unit_ticks,
                                beat_start,
                                beat_index,
                                events,
                                std::mem::take(&mut current),
                                group_has_rest,
                                &mut next_group_id,
                                &mut groups,
                                &mut unbeamed,
                            );
                            group_has_rest = false;
                        }
                    }
                    RestBreakPolicy::KeepPrimaryBreakSecondary
                    | RestBreakPolicy::AllowOuterRestExtension => {
                        if !current.is_empty() {
                            pending_rest = true;
                        }
                    }
                }
                continue;
            }

            if ev.beam_depth == 0 {
                if !current.is_empty() {
                    flush_group(
                        spec,
                        unit_ticks,
                        beat_start,
                        beat_index,
                        events,
                        std::mem::take(&mut current),
                        group_has_rest,
                        &mut next_group_id,
                        &mut groups,
                        &mut unbeamed,
                    );
                    group_has_rest = false;
                }
                pending_rest = false;
                unbeamed.insert(ev.note_id);
                continue;
            }

            if pending_rest {
                group_has_rest = true;
                pending_rest = false;
            }
            current.push(idx);
        }

        if !current.is_empty() {
            flush_group(
                spec,
                unit_ticks,
                beat_start,
                beat_index,
                events,
                current,
                group_has_rest,
                &mut next_group_id,
                &mut groups,
                &mut unbeamed,
            );
        }
    }

    let mut level_counts: BTreeMap<u8, usize> = BTreeMap::new();
    let mut groups_per_beat: BTreeMap<usize, usize> = BTreeMap::new();
    let mut total_subbeams = 0usize;
    let mut total_beamlets = 0usize;
    let mut flat_groups = 0usize;
    let mut max_abs_slope = 0.0_f64;

    for g in &groups {
        *groups_per_beat.entry(g.beat_index).or_insert(0) += 1;
        *level_counts.entry(1).or_insert(0) += 1;
        if g.is_flat {
            flat_groups += 1;
        }
        let abs_s = g.slope.abs();
        if abs_s > max_abs_slope {
            max_abs_slope = abs_s;
        }
        for sb in &g.subbeams {
            *level_counts.entry(sb.level).or_insert(0) += 1;
            total_subbeams += 1;
        }
        total_beamlets += g.beamlets.len();
    }

    let summary = BeamLayoutSummary {
        total_groups: groups.len(),
        total_subbeams,
        total_beamlets,
        flat_groups,
        max_abs_slope,
        level_counts,
        groups_per_beat,
        unbeamed_note_ids: unbeamed,
    };

    Ok(BeamLayoutResult { groups, summary })
}

pub fn validate_beam_layout(
    spec: &CompoundMeterSpec,
    events: &[BeamNoteEvent],
    layout: &BeamLayoutResult,
) -> Result<(), BeamSpecError> {
    spec.validate()?;
    let bounds = spec.beat_boundaries()?;
    let mut seen_notes: BTreeSet<u64> = BTreeSet::new();

    for g in &layout.groups {
        if g.note_indices.len() < 2 {
            return Err(BeamSpecError::ValidationFailed {
                detail: format!("连梁组 {} 音符数量不足 2 个", g.group_id),
            });
        }
        if g.slope.abs() > spec.geometry.max_slope + 1e-9 {
            return Err(BeamSpecError::ValidationFailed {
                detail: format!(
                    "连梁组 {} 斜率 {} 超出允许上限 {}",
                    g.group_id, g.slope, spec.geometry.max_slope
                ),
            });
        }
        if g.min_stem_length_sp + 1e-9 < spec.geometry.min_stem_length_sp {
            return Err(BeamSpecError::ValidationFailed {
                detail: format!(
                    "连梁组 {} 最短符杆长度 {} 低于下限 {}",
                    g.group_id, g.min_stem_length_sp, spec.geometry.min_stem_length_sp
                ),
            });
        }
        let &(beat_start, beat_end) =
            bounds
                .get(g.beat_index)
                .ok_or(BeamSpecError::InvalidBeatIndex {
                    beat_index: g.beat_index,
                })?;
        for &idx in &g.note_indices {
            let ev = events
                .get(idx)
                .ok_or_else(|| BeamSpecError::ValidationFailed {
                    detail: format!("连梁组 {} 引用了越界事件索引 {idx}", g.group_id),
                })?;
            if ev.start_tick < beat_start || ev.start_tick >= beat_end {
                return Err(BeamSpecError::ValidationFailed {
                    detail: format!(
                        "连梁组 {} 中的音符 {} 越出拍组 {} 边界",
                        g.group_id, ev.note_id, g.beat_index
                    ),
                });
            }
            if !seen_notes.insert(ev.note_id) {
                return Err(BeamSpecError::ValidationFailed {
                    detail: format!("音符 {} 被重复分配到多个连梁组", ev.note_id),
                });
            }
        }
        for bl in &g.beamlets {
            if bl.length_sp <= 0.0 || bl.length_sp > spec.geometry.beamlet_length_sp + 1e-9 {
                return Err(BeamSpecError::ValidationFailed {
                    detail: format!("音符 {} 的断梁短杠长度 {} 非法", bl.note_id, bl.length_sp),
                });
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests;
