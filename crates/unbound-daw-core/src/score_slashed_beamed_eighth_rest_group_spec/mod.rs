use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BeamMeterKind {
    SimpleDuple,
    SimpleTriple,
    SimpleQuadruple,
    CompoundDuple,
    CompoundTriple,
    CompoundQuadruple,
    IrregularFiveFour,
    IrregularSevenEight,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeamMeterSpec {
    pub numerator: u16,
    pub denominator: u16,
    pub ticks_per_quarter: u32,
    pub kind: BeamMeterKind,
    pub primary_group_ticks: Vec<u32>,
    pub secondary_subdivision_ticks: u32,
    pub allow_full_bar_eighth_beam: bool,
}

impl BeamMeterSpec {
    pub fn ticks_per_bar(&self) -> Option<u32> {
        if self.denominator == 0 || !self.denominator.is_power_of_two() {
            return None;
        }
        let whole_ticks = u64::from(self.ticks_per_quarter).checked_mul(4)?;
        let unit_ticks = whole_ticks.checked_div(u64::from(self.denominator))?;
        if unit_ticks == 0 {
            return None;
        }
        let bar_ticks = unit_ticks.checked_mul(u64::from(self.numerator))?;
        u32::try_from(bar_ticks).ok()
    }

    pub fn preset(
        numerator: u16,
        denominator: u16,
        ticks_per_quarter: u32,
    ) -> Result<Self, BeamSpecError> {
        if numerator == 0 || denominator == 0 || !denominator.is_power_of_two() {
            return Err(BeamSpecError::InvalidMeter(format!(
                "无效拍号：{numerator}/{denominator}，分子必须大于 0 且分母必须为 2 的幂"
            )));
        }
        if ticks_per_quarter == 0 || ticks_per_quarter % 4 != 0 {
            return Err(BeamSpecError::InvalidMeter(format!(
                "无效四分音符刻度数：{ticks_per_quarter}，必须为正整数且可被 4 整除"
            )));
        }
        let q = ticks_per_quarter;
        let e = q / 2;
        let spec = match (numerator, denominator) {
            (2, 4) => Self {
                numerator,
                denominator,
                ticks_per_quarter: q,
                kind: BeamMeterKind::SimpleDuple,
                primary_group_ticks: vec![q, q],
                secondary_subdivision_ticks: q,
                allow_full_bar_eighth_beam: true,
            },
            (2, 2) => Self {
                numerator,
                denominator,
                ticks_per_quarter: q,
                kind: BeamMeterKind::SimpleDuple,
                primary_group_ticks: vec![q * 2, q * 2],
                secondary_subdivision_ticks: q,
                allow_full_bar_eighth_beam: false,
            },
            (3, 4) => Self {
                numerator,
                denominator,
                ticks_per_quarter: q,
                kind: BeamMeterKind::SimpleTriple,
                primary_group_ticks: vec![q * 3],
                secondary_subdivision_ticks: q,
                allow_full_bar_eighth_beam: true,
            },
            (3, 8) => Self {
                numerator,
                denominator,
                ticks_per_quarter: q,
                kind: BeamMeterKind::SimpleTriple,
                primary_group_ticks: vec![e * 3],
                secondary_subdivision_ticks: e,
                allow_full_bar_eighth_beam: true,
            },
            (4, 4) => Self {
                numerator,
                denominator,
                ticks_per_quarter: q,
                kind: BeamMeterKind::SimpleQuadruple,
                primary_group_ticks: vec![q * 2, q * 2],
                secondary_subdivision_ticks: q,
                allow_full_bar_eighth_beam: false,
            },
            (6, 8) => Self {
                numerator,
                denominator,
                ticks_per_quarter: q,
                kind: BeamMeterKind::CompoundDuple,
                primary_group_ticks: vec![e * 3, e * 3],
                secondary_subdivision_ticks: e * 3,
                allow_full_bar_eighth_beam: false,
            },
            (9, 8) => Self {
                numerator,
                denominator,
                ticks_per_quarter: q,
                kind: BeamMeterKind::CompoundTriple,
                primary_group_ticks: vec![e * 3, e * 3, e * 3],
                secondary_subdivision_ticks: e * 3,
                allow_full_bar_eighth_beam: false,
            },
            (12, 8) => Self {
                numerator,
                denominator,
                ticks_per_quarter: q,
                kind: BeamMeterKind::CompoundQuadruple,
                primary_group_ticks: vec![e * 3, e * 3, e * 3, e * 3],
                secondary_subdivision_ticks: e * 3,
                allow_full_bar_eighth_beam: false,
            },
            (5, 4) => Self {
                numerator,
                denominator,
                ticks_per_quarter: q,
                kind: BeamMeterKind::IrregularFiveFour,
                primary_group_ticks: vec![q * 3, q * 2],
                secondary_subdivision_ticks: q,
                allow_full_bar_eighth_beam: false,
            },
            (7, 8) => Self {
                numerator,
                denominator,
                ticks_per_quarter: q,
                kind: BeamMeterKind::IrregularSevenEight,
                primary_group_ticks: vec![e * 2, e * 2, e * 3],
                secondary_subdivision_ticks: e * 2,
                allow_full_bar_eighth_beam: false,
            },
            _ => {
                let unit = (u64::from(q) * 4) / u64::from(denominator);
                let unit_u32 = u32::try_from(unit).map_err(|_| {
                    BeamSpecError::InvalidMeter(format!(
                        "拍号 {numerator}/{denominator} 单拍刻度溢出"
                    ))
                })?;
                if unit_u32 == 0 {
                    return Err(BeamSpecError::InvalidMeter(format!(
                        "拍号 {numerator}/{denominator} 单拍刻度为 0"
                    )));
                }
                let groups = vec![unit_u32; usize::from(numerator)];
                Self {
                    numerator,
                    denominator,
                    ticks_per_quarter: q,
                    kind: BeamMeterKind::Custom,
                    primary_group_ticks: groups,
                    secondary_subdivision_ticks: unit_u32,
                    allow_full_bar_eighth_beam: false,
                }
            }
        };
        validate_meter_spec(&spec)?;
        Ok(spec)
    }

    pub fn primary_group_index(&self, tick_in_bar: u32) -> usize {
        let mut cursor = 0u32;
        for (idx, span) in self.primary_group_ticks.iter().enumerate() {
            let next = cursor.saturating_add(*span);
            if tick_in_bar < next {
                return idx;
            }
            cursor = next;
        }
        self.primary_group_ticks.len().saturating_sub(1)
    }

    pub fn secondary_subdivision_index(&self, tick_in_bar: u32) -> u32 {
        if self.secondary_subdivision_ticks == 0 {
            return 0;
        }
        tick_in_bar / self.secondary_subdivision_ticks
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeamRestSpanPolicy {
    BreakAtRest,
    AllowInnerRest,
    CrossRestWithStubs,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamSlopePolicy {
    pub max_abs_slope: f64,
    pub flatten_repeated_or_concave: bool,
    pub min_middle_stem_sp: f64,
    pub primary_beam_thickness_sp: f64,
    pub secondary_beam_gap_sp: f64,
    pub slashed_grace_mark: bool,
}

impl Default for BeamSlopePolicy {
    fn default() -> Self {
        Self {
            max_abs_slope: 0.25,
            flatten_repeated_or_concave: true,
            min_middle_stem_sp: 2.50,
            primary_beam_thickness_sp: 0.50,
            secondary_beam_gap_sp: 0.75,
            slashed_grace_mark: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamGroupConfig {
    pub meter: BeamMeterSpec,
    pub rest_policy: BeamRestSpanPolicy,
    pub max_inner_rest_ticks: u32,
    pub max_inner_rest_count: usize,
    pub slope_policy: BeamSlopePolicy,
    pub require_secondary_break_at_beat: bool,
}

impl BeamGroupConfig {
    pub fn for_signature(
        numerator: u16,
        denominator: u16,
        ticks_per_quarter: u32,
    ) -> Result<Self, BeamSpecError> {
        let meter = BeamMeterSpec::preset(numerator, denominator, ticks_per_quarter)?;
        Ok(Self {
            meter,
            rest_policy: BeamRestSpanPolicy::AllowInnerRest,
            max_inner_rest_ticks: ticks_per_quarter / 2,
            max_inner_rest_count: 1,
            slope_policy: BeamSlopePolicy::default(),
            require_secondary_break_at_beat: true,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BeamEntryKind {
    Note { staff_position_sp: f64, flags: u8 },
    Rest { flags: u8 },
}

impl BeamEntryKind {
    pub fn flags(self) -> u8 {
        match self {
            Self::Note { flags, .. } | Self::Rest { flags } => flags,
        }
    }

    pub fn is_rest(self) -> bool {
        matches!(self, Self::Rest { .. })
    }

    pub fn staff_position_sp(self) -> Option<f64> {
        match self {
            Self::Note {
                staff_position_sp, ..
            } => Some(staff_position_sp),
            Self::Rest { .. } => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamInputEvent {
    pub id: u64,
    pub voice_index: u8,
    pub start_tick: u32,
    pub duration_ticks: u32,
    pub x_sp: f64,
    pub kind: BeamEntryKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BeamBreakReason {
    PrimaryGroupBoundary,
    SecondarySubdivision,
    RestForbidden,
    RestDurationExceeded,
    RestCountExceeded,
    NonBeamableDuration,
    VoiceChanged,
    BarBoundary,
}

impl BeamBreakReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PrimaryGroupBoundary => "主拍组边界断杠",
            Self::SecondarySubdivision => "次级拍点断杠",
            Self::RestForbidden => "休止符禁止跨杠",
            Self::RestDurationExceeded => "休止符时长超限断杠",
            Self::RestCountExceeded => "组内休止符数量超限断杠",
            Self::NonBeamableDuration => "不可连杠时值",
            Self::VoiceChanged => "声部切换断杠",
            Self::BarBoundary => "小节线断杠",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SecondaryBreakPoint {
    pub after_event_id: u64,
    pub before_event_id: u64,
    pub tick: u32,
    pub keep_beam_count: u8,
    pub reason: BeamBreakReason,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamGroupSlopeMetrics {
    pub raw_slope: f64,
    pub clamped_slope: f64,
    pub was_clamped: bool,
    pub was_flattened: bool,
    pub stem_up: bool,
    pub anchor_x_sp: f64,
    pub anchor_y_sp: f64,
    pub min_stem_length_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlannedBeamGroup {
    pub group_id: usize,
    pub voice_index: u8,
    pub member_ids: Vec<u64>,
    pub note_ids: Vec<u64>,
    pub rest_ids: Vec<u64>,
    pub start_tick: u32,
    pub end_tick: u32,
    pub primary_beam_count: u8,
    pub max_beam_count: u8,
    pub crosses_rest: bool,
    pub slashed: bool,
    pub secondary_breaks: Vec<SecondaryBreakPoint>,
    pub slope: BeamGroupSlopeMetrics,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamGroupingReport {
    pub groups: Vec<PlannedBeamGroup>,
    pub unbeamed_event_ids: Vec<u64>,
    pub break_counts: BTreeMap<String, usize>,
    pub grouped_event_ids: BTreeSet<u64>,
    pub total_rests_crossed: usize,
    pub total_secondary_breaks: usize,
    pub total_slopes_clamped: usize,
    pub total_slopes_flattened: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeamSpecError {
    InvalidMeter(String),
    InvalidSlopePolicy(String),
    InvalidEventOrder(String),
    InvalidEventMetric(String),
    DuplicateEventId(String),
}

impl fmt::Display for BeamSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMeter(msg)
            | Self::InvalidSlopePolicy(msg)
            | Self::InvalidEventOrder(msg)
            | Self::InvalidEventMetric(msg)
            | Self::DuplicateEventId(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for BeamSpecError {}

pub fn validate_meter_spec(meter: &BeamMeterSpec) -> Result<(), BeamSpecError> {
    let expected = meter.ticks_per_bar().ok_or_else(|| {
        BeamSpecError::InvalidMeter(format!(
            "拍号 {}/{} 或四分音符刻度 {} 无法形成有效小节长度",
            meter.numerator, meter.denominator, meter.ticks_per_quarter
        ))
    })?;
    if meter.primary_group_ticks.is_empty() {
        return Err(BeamSpecError::InvalidMeter(
            "主拍组列表不能为空".to_string(),
        ));
    }
    let mut sum = 0u32;
    for span in &meter.primary_group_ticks {
        if *span == 0 {
            return Err(BeamSpecError::InvalidMeter(
                "主拍组刻度长度必须大于 0".to_string(),
            ));
        }
        sum = sum
            .checked_add(*span)
            .ok_or_else(|| BeamSpecError::InvalidMeter("主拍组刻度总和溢出".to_string()))?;
    }
    if sum != expected {
        return Err(BeamSpecError::InvalidMeter(format!(
            "主拍组刻度总和 {sum} 与小节总刻度 {expected} 不一致"
        )));
    }
    if meter.secondary_subdivision_ticks == 0 || meter.secondary_subdivision_ticks > expected {
        return Err(BeamSpecError::InvalidMeter(format!(
            "次级细分刻度 {} 超出有效范围 1..={expected}",
            meter.secondary_subdivision_ticks
        )));
    }
    Ok(())
}

pub fn validate_slope_policy(policy: &BeamSlopePolicy) -> Result<(), BeamSpecError> {
    if !policy.max_abs_slope.is_finite() || policy.max_abs_slope < 0.0 || policy.max_abs_slope > 1.0
    {
        return Err(BeamSpecError::InvalidSlopePolicy(format!(
            "斜率上限 {} 无效，必须为 0.0..=1.0 内的有限数值",
            policy.max_abs_slope
        )));
    }
    if !policy.min_middle_stem_sp.is_finite() || policy.min_middle_stem_sp < 1.0 {
        return Err(BeamSpecError::InvalidSlopePolicy(format!(
            "最短符杆长度 {} 无效，必须为不小于 1.0 sp 的有限数值",
            policy.min_middle_stem_sp
        )));
    }
    if !policy.primary_beam_thickness_sp.is_finite() || policy.primary_beam_thickness_sp <= 0.0 {
        return Err(BeamSpecError::InvalidSlopePolicy(format!(
            "主符杠厚度 {} 无效，必须为正有限数值",
            policy.primary_beam_thickness_sp
        )));
    }
    if !policy.secondary_beam_gap_sp.is_finite() || policy.secondary_beam_gap_sp <= 0.0 {
        return Err(BeamSpecError::InvalidSlopePolicy(format!(
            "次符杠间距 {} 无效，必须为正有限数值",
            policy.secondary_beam_gap_sp
        )));
    }
    Ok(())
}

pub fn validate_events(events: &[BeamInputEvent]) -> Result<(), BeamSpecError> {
    let mut seen_ids = BTreeSet::new();
    let mut by_voice: BTreeMap<u8, Vec<BeamInputEvent>> = BTreeMap::new();
    for ev in events {
        if !seen_ids.insert(ev.id) {
            return Err(BeamSpecError::DuplicateEventId(format!(
                "事件标识 {} 重复",
                ev.id
            )));
        }
        if ev.duration_ticks == 0 {
            return Err(BeamSpecError::InvalidEventMetric(format!(
                "事件 {} 持续刻度不能为 0",
                ev.id
            )));
        }
        if !ev.x_sp.is_finite() {
            return Err(BeamSpecError::InvalidEventMetric(format!(
                "事件 {} 横坐标必须为有限数值",
                ev.id
            )));
        }
        if let Some(pos) = ev.kind.staff_position_sp()
            && !pos.is_finite()
        {
            return Err(BeamSpecError::InvalidEventMetric(format!(
                "事件 {} 谱位必须为有限数值",
                ev.id
            )));
        }
        by_voice.entry(ev.voice_index).or_default().push(*ev);
    }

    for (voice, list) in by_voice {
        for pair in list.windows(2) {
            let prev = pair[0];
            let curr = pair[1];
            let prev_end = prev.start_tick.saturating_add(prev.duration_ticks);
            if curr.start_tick < prev.start_tick {
                return Err(BeamSpecError::InvalidEventOrder(format!(
                    "声部 {voice} 事件 {} 与 {} 起始刻度逆序",
                    prev.id, curr.id
                )));
            }
            if curr.start_tick < prev_end {
                return Err(BeamSpecError::InvalidEventOrder(format!(
                    "声部 {voice} 事件 {} 与 {} 时间区间重叠",
                    prev.id, curr.id
                )));
            }
        }
    }
    Ok(())
}

fn should_flatten_contour(positions: &[f64]) -> bool {
    if positions.len() < 2 {
        return true;
    }
    let first = positions[0];
    if positions.iter().all(|p| (*p - first).abs() <= 1e-6) {
        return true;
    }
    if positions.len() < 3 {
        return false;
    }
    let mut prev_dir = 0i8;
    for pair in positions.windows(2) {
        let delta = pair[1] - pair[0];
        if delta.abs() <= 1e-6 {
            continue;
        }
        let dir = if delta > 0.0 { 1i8 } else { -1i8 };
        if prev_dir != 0 && dir != prev_dir {
            return true;
        }
        prev_dir = dir;
    }
    false
}

pub fn compute_beam_slope(
    notes: &[BeamInputEvent],
    policy: &BeamSlopePolicy,
) -> Result<BeamGroupSlopeMetrics, BeamSpecError> {
    validate_slope_policy(policy)?;
    let first = notes.first().ok_or_else(|| {
        BeamSpecError::InvalidEventMetric("计算符杠斜率时音符组不能为空".to_string())
    })?;
    let mut xs = Vec::with_capacity(notes.len());
    let mut ys = Vec::with_capacity(notes.len());
    for ev in notes {
        let y = ev.kind.staff_position_sp().ok_or_else(|| {
            BeamSpecError::InvalidEventMetric(format!("计算斜率时遇到非音符事件 {}", ev.id))
        })?;
        xs.push(ev.x_sp);
        ys.push(y);
    }

    let n = xs.len() as f64;
    let mean_x = xs.iter().sum::<f64>() / n;
    let mean_y = ys.iter().sum::<f64>() / n;
    let mut max_abs_y = 0.0f64;
    let mut extreme_y = mean_y;
    for y in &ys {
        if y.abs() > max_abs_y {
            max_abs_y = y.abs();
            extreme_y = *y;
        }
    }
    let stem_up = if max_abs_y > 0.0 && (mean_y.abs() <= 1e-6) {
        extreme_y <= 0.0
    } else {
        mean_y <= 0.0
    };

    let mut numerator = 0.0f64;
    let mut denominator = 0.0f64;
    for (x, y) in xs.iter().zip(ys.iter()) {
        let dx = x - mean_x;
        numerator += dx * (y - mean_y);
        denominator += dx * dx;
    }
    let raw_slope = if denominator <= 1e-9 {
        0.0
    } else {
        numerator / denominator
    };

    let was_flattened = policy.flatten_repeated_or_concave && should_flatten_contour(&ys);
    let (clamped_slope, was_clamped) = if was_flattened {
        (0.0, false)
    } else if raw_slope > policy.max_abs_slope {
        (policy.max_abs_slope, true)
    } else if raw_slope < -policy.max_abs_slope {
        (-policy.max_abs_slope, true)
    } else {
        (raw_slope, false)
    };

    let anchor_x_sp = first.x_sp;
    let mut anchor_y_sp = if stem_up {
        ys[0] + policy.min_middle_stem_sp
    } else {
        ys[0] - policy.min_middle_stem_sp
    };

    for (x, y) in xs.iter().zip(ys.iter()) {
        let line_y = anchor_y_sp + clamped_slope * (x - anchor_x_sp);
        if stem_up {
            let required = y + policy.min_middle_stem_sp;
            if line_y < required {
                anchor_y_sp += required - line_y;
            }
        } else {
            let required = y - policy.min_middle_stem_sp;
            if line_y > required {
                anchor_y_sp -= line_y - required;
            }
        }
    }

    let mut min_stem_length_sp = f64::INFINITY;
    for (x, y) in xs.iter().zip(ys.iter()) {
        let line_y = anchor_y_sp + clamped_slope * (x - anchor_x_sp);
        let len = if stem_up { line_y - y } else { y - line_y };
        if len < min_stem_length_sp {
            min_stem_length_sp = len;
        }
    }

    Ok(BeamGroupSlopeMetrics {
        raw_slope,
        clamped_slope,
        was_clamped,
        was_flattened,
        stem_up,
        anchor_x_sp,
        anchor_y_sp,
        min_stem_length_sp,
    })
}

fn record_break(counts: &mut BTreeMap<String, usize>, reason: BeamBreakReason) {
    let key = reason.label_zh().to_string();
    *counts.entry(key).or_insert(0) += 1;
}

fn finalize_segment(
    segment: Vec<BeamInputEvent>,
    config: &BeamGroupConfig,
    bar_ticks: u32,
    next_group_id: &mut usize,
    groups: &mut Vec<PlannedBeamGroup>,
    unbeamed: &mut Vec<u64>,
    grouped_ids: &mut BTreeSet<u64>,
    break_counts: &mut BTreeMap<String, usize>,
) -> Result<(), BeamSpecError> {
    if segment.is_empty() {
        return Ok(());
    }
    let mut start_idx = 0usize;
    while start_idx < segment.len() && segment[start_idx].kind.is_rest() {
        unbeamed.push(segment[start_idx].id);
        start_idx += 1;
    }
    let mut end_idx = segment.len();
    while end_idx > start_idx && segment[end_idx - 1].kind.is_rest() {
        end_idx -= 1;
        unbeamed.push(segment[end_idx].id);
    }
    let trimmed = &segment[start_idx..end_idx];
    let notes: Vec<BeamInputEvent> = trimmed
        .iter()
        .copied()
        .filter(|e| !e.kind.is_rest())
        .collect();
    if notes.len() < 2 {
        for ev in trimmed {
            unbeamed.push(ev.id);
        }
        return Ok(());
    }

    let first = trimmed[0];
    let last = trimmed[trimmed.len() - 1];
    let member_ids: Vec<u64> = trimmed.iter().map(|e| e.id).collect();
    let note_ids: Vec<u64> = notes.iter().map(|e| e.id).collect();
    let rest_ids: Vec<u64> = trimmed
        .iter()
        .filter(|e| e.kind.is_rest())
        .map(|e| e.id)
        .collect();

    let primary_beam_count = trimmed
        .iter()
        .map(|e| e.kind.flags())
        .min()
        .unwrap_or(1)
        .max(1);
    let max_beam_count = trimmed
        .iter()
        .map(|e| e.kind.flags())
        .max()
        .unwrap_or(1)
        .max(1);

    let mut secondary_breaks = Vec::new();
    if config.require_secondary_break_at_beat {
        for pair in trimmed.windows(2) {
            let prev = pair[0];
            let curr = pair[1];
            let prev_tick = prev.start_tick % bar_ticks;
            let curr_tick = curr.start_tick % bar_ticks;
            let prev_sub = config.meter.secondary_subdivision_index(prev_tick);
            let curr_sub = config.meter.secondary_subdivision_index(curr_tick);
            let has_secondary = prev.kind.flags() >= 2 || curr.kind.flags() >= 2;
            if prev_sub != curr_sub && has_secondary {
                secondary_breaks.push(SecondaryBreakPoint {
                    after_event_id: prev.id,
                    before_event_id: curr.id,
                    tick: curr.start_tick,
                    keep_beam_count: 1,
                    reason: BeamBreakReason::SecondarySubdivision,
                });
                record_break(break_counts, BeamBreakReason::SecondarySubdivision);
            }
        }
    }

    let slope = compute_beam_slope(&notes, &config.slope_policy)?;
    let crosses_rest = !rest_ids.is_empty();
    for id in &member_ids {
        grouped_ids.insert(*id);
    }
    let group_id = *next_group_id;
    *next_group_id += 1;

    groups.push(PlannedBeamGroup {
        group_id,
        voice_index: first.voice_index,
        member_ids,
        note_ids,
        rest_ids,
        start_tick: first.start_tick,
        end_tick: last.start_tick.saturating_add(last.duration_ticks),
        primary_beam_count,
        max_beam_count,
        crosses_rest,
        slashed: config.slope_policy.slashed_grace_mark,
        secondary_breaks,
        slope,
    });
    Ok(())
}

pub fn build_beam_grouping_plan(
    config: &BeamGroupConfig,
    events: &[BeamInputEvent],
) -> Result<BeamGroupingReport, BeamSpecError> {
    validate_meter_spec(&config.meter)?;
    validate_slope_policy(&config.slope_policy)?;
    validate_events(events)?;

    let bar_ticks = config
        .meter
        .ticks_per_bar()
        .ok_or_else(|| BeamSpecError::InvalidMeter("无法计算小节总刻度".to_string()))?;

    let mut by_voice: BTreeMap<u8, Vec<BeamInputEvent>> = BTreeMap::new();
    for ev in events {
        by_voice.entry(ev.voice_index).or_default().push(*ev);
    }

    let mut groups = Vec::new();
    let mut unbeamed_event_ids = Vec::new();
    let mut grouped_event_ids = BTreeSet::new();
    let mut break_counts = BTreeMap::new();
    let mut next_group_id = 0usize;

    for voice_events in by_voice.values() {
        let mut current: Vec<BeamInputEvent> = Vec::new();
        let mut current_bar: Option<u32> = None;
        let mut current_primary: Option<usize> = None;
        let mut rest_count_in_group = 0usize;

        for ev in voice_events {
            if ev.kind.flags() == 0 {
                if !current.is_empty() {
                    record_break(&mut break_counts, BeamBreakReason::NonBeamableDuration);
                    finalize_segment(
                        std::mem::take(&mut current),
                        config,
                        bar_ticks,
                        &mut next_group_id,
                        &mut groups,
                        &mut unbeamed_event_ids,
                        &mut grouped_event_ids,
                        &mut break_counts,
                    )?;
                    rest_count_in_group = 0;
                    current_bar = None;
                    current_primary = None;
                }
                unbeamed_event_ids.push(ev.id);
                continue;
            }

            let ev_bar = ev.start_tick / bar_ticks;
            let tick_in_bar = ev.start_tick % bar_ticks;
            let ev_primary = config.meter.primary_group_index(tick_in_bar);

            if let Some(prev_bar) = current_bar
                && prev_bar != ev_bar
            {
                record_break(&mut break_counts, BeamBreakReason::BarBoundary);
                finalize_segment(
                    std::mem::take(&mut current),
                    config,
                    bar_ticks,
                    &mut next_group_id,
                    &mut groups,
                    &mut unbeamed_event_ids,
                    &mut grouped_event_ids,
                    &mut break_counts,
                )?;
                rest_count_in_group = 0;
                current_primary = None;
            }

            if let Some(prev_primary) = current_primary
                && prev_primary != ev_primary
                && !(config.meter.allow_full_bar_eighth_beam
                    && ev.kind.flags() == 1
                    && !ev.kind.is_rest()
                    && rest_count_in_group == 0)
            {
                record_break(&mut break_counts, BeamBreakReason::PrimaryGroupBoundary);
                finalize_segment(
                    std::mem::take(&mut current),
                    config,
                    bar_ticks,
                    &mut next_group_id,
                    &mut groups,
                    &mut unbeamed_event_ids,
                    &mut grouped_event_ids,
                    &mut break_counts,
                )?;
                rest_count_in_group = 0;
            }

            if ev.kind.is_rest() {
                if current.is_empty() {
                    unbeamed_event_ids.push(ev.id);
                    continue;
                }
                let break_reason = match config.rest_policy {
                    BeamRestSpanPolicy::BreakAtRest => Some(BeamBreakReason::RestForbidden),
                    BeamRestSpanPolicy::AllowInnerRest | BeamRestSpanPolicy::CrossRestWithStubs => {
                        if ev.duration_ticks > config.max_inner_rest_ticks {
                            Some(BeamBreakReason::RestDurationExceeded)
                        } else if rest_count_in_group >= config.max_inner_rest_count {
                            Some(BeamBreakReason::RestCountExceeded)
                        } else {
                            None
                        }
                    }
                };
                if let Some(reason) = break_reason {
                    record_break(&mut break_counts, reason);
                    finalize_segment(
                        std::mem::take(&mut current),
                        config,
                        bar_ticks,
                        &mut next_group_id,
                        &mut groups,
                        &mut unbeamed_event_ids,
                        &mut grouped_event_ids,
                        &mut break_counts,
                    )?;
                    rest_count_in_group = 0;
                    current_bar = None;
                    current_primary = None;
                    unbeamed_event_ids.push(ev.id);
                    continue;
                }
                rest_count_in_group += 1;
            }

            current_bar = Some(ev_bar);
            current_primary = Some(ev_primary);
            current.push(*ev);
        }

        if !current.is_empty() {
            finalize_segment(
                current,
                config,
                bar_ticks,
                &mut next_group_id,
                &mut groups,
                &mut unbeamed_event_ids,
                &mut grouped_event_ids,
                &mut break_counts,
            )?;
        }
    }

    unbeamed_event_ids.sort_unstable();
    let total_rests_crossed = groups.iter().map(|g| g.rest_ids.len()).sum();
    let total_secondary_breaks = groups.iter().map(|g| g.secondary_breaks.len()).sum();
    let total_slopes_clamped = groups.iter().filter(|g| g.slope.was_clamped).count();
    let total_slopes_flattened = groups.iter().filter(|g| g.slope.was_flattened).count();

    Ok(BeamGroupingReport {
        groups,
        unbeamed_event_ids,
        break_counts,
        grouped_event_ids,
        total_rests_crossed,
        total_secondary_breaks,
        total_slopes_clamped,
        total_slopes_flattened,
    })
}

#[cfg(test)]
mod tests;
