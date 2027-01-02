use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeamSpecError {
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidSubdivisionTicks {
        ticks: u32,
    },
    InvalidBeamLevel {
        level: u8,
        max_level: u8,
    },
    InvalidSlopeLimit {
        min_permille: i32,
        max_permille: i32,
    },
    InvalidCustomBeatGroups,
    InvalidMaxGroupEvents {
        limit: usize,
    },
    EmptyEventList,
    ZeroDurationEvent {
        event_id: u64,
    },
    DuplicateEventId {
        event_id: u64,
    },
    NonMonotonicEventOrder {
        prev_end_tick: u32,
        next_start_tick: u32,
        event_id: u64,
    },
    EventOutOfMeasureBounds {
        event_id: u64,
        end_tick: u32,
        measure_ticks: u32,
    },
    InvalidBreakLevel {
        break_level: u8,
        beam_level: u8,
        event_id: u64,
    },
    InvalidMaxBeamLevel {
        max_beam_level: u8,
    },
    RestCrossingForbidden {
        event_id: u64,
    },
}

impl fmt::Display for BeamSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "非法拍号：{numerator}/{denominator}"),
            Self::InvalidPpq { ppq } => write!(f, "非法每四分音符时钟数：{ppq}"),
            Self::InvalidSubdivisionTicks { ticks } => {
                write!(f, "非法次级符杠断裂间隔：{ticks}")
            }
            Self::InvalidBeamLevel { level, max_level } => {
                write!(f, "符杠层级 {level} 超出上限 {max_level}")
            }
            Self::InvalidSlopeLimit {
                min_permille,
                max_permille,
            } => write!(f, "非法斜率上下限：[{min_permille}, {max_permille}] 千分比"),
            Self::InvalidCustomBeatGroups => write!(f, "自定义拍组之和必须等于小节总时钟数"),
            Self::InvalidMaxGroupEvents { limit } => {
                write!(f, "单组最大事件数必须大于等于 2，当前为 {limit}")
            }
            Self::EmptyEventList => write!(f, "事件列表不能为空"),
            Self::ZeroDurationEvent { event_id } => {
                write!(f, "事件 {event_id} 时值必须大于 0")
            }
            Self::DuplicateEventId { event_id } => write!(f, "存在重复事件标识：{event_id}"),
            Self::NonMonotonicEventOrder {
                prev_end_tick,
                next_start_tick,
                event_id,
            } => write!(
                f,
                "事件 {event_id} 起始时钟 {next_start_tick} 早于前一事件结束时钟 {prev_end_tick}"
            ),
            Self::EventOutOfMeasureBounds {
                event_id,
                end_tick,
                measure_ticks,
            } => write!(
                f,
                "事件 {event_id} 结束时钟 {end_tick} 超出小节总时钟 {measure_ticks}"
            ),
            Self::InvalidBreakLevel {
                break_level,
                beam_level,
                event_id,
            } => write!(
                f,
                "事件 {event_id} 的强制断裂层级 {break_level} 超过自身符杠层级 {beam_level}"
            ),
            Self::InvalidMaxBeamLevel { max_beam_level } => {
                write!(f, "最大符杠层级必须位于 1..=6，当前为 {max_beam_level}")
            }
            Self::RestCrossingForbidden { event_id } => {
                write!(f, "当前策略禁止符杠跨越休止符：{event_id}")
            }
        }
    }
}

impl std::error::Error for BeamSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
    pub ppq: u32,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8, ppq: u32) -> Result<Self, BeamSpecError> {
        if numerator == 0 || !denominator.is_power_of_two() || denominator == 0 || denominator > 64
        {
            return Err(BeamSpecError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        if ppq == 0 || !ppq.is_multiple_of(denominator as u32 / 4.min(denominator as u32)) {
            return Err(BeamSpecError::InvalidPpq { ppq });
        }
        Ok(Self {
            numerator,
            denominator,
            ppq,
        })
    }

    pub fn beat_ticks(&self) -> u32 {
        (self.ppq.saturating_mul(4)) / (self.denominator as u32)
    }

    pub fn measure_ticks(&self) -> u32 {
        self.beat_ticks().saturating_mul(self.numerator as u32)
    }

    pub fn is_compound(&self) -> bool {
        self.numerator >= 6 && self.numerator.is_multiple_of(3) && self.denominator >= 8
    }

    pub fn is_irregular(&self) -> bool {
        matches!(self.numerator, 5 | 7 | 11 | 13)
    }

    pub fn default_beat_group_ticks(&self) -> Vec<u32> {
        let unit = self.beat_ticks();
        if self.is_compound() {
            let group_count = (self.numerator / 3) as usize;
            return vec![unit.saturating_mul(3); group_count];
        }
        if self.numerator == 5 && self.denominator == 8 {
            return vec![unit.saturating_mul(3), unit.saturating_mul(2)];
        }
        if self.numerator == 7 && self.denominator == 8 {
            return vec![
                unit.saturating_mul(2),
                unit.saturating_mul(2),
                unit.saturating_mul(3),
            ];
        }
        if self.numerator == 5 && self.denominator == 4 {
            return vec![unit.saturating_mul(3), unit.saturating_mul(2)];
        }
        vec![unit; self.numerator as usize]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeamGroupingMode {
    StandardBeat,
    HalfMeasureEighths,
    CompoundDottedBeat,
    CustomGroups(Vec<u32>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestSpanningPolicy {
    AlwaysBreakAtRest,
    AllowInnerRestWithinBeat,
    AllowPrimaryOnlyOverRest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubdivisionBreakPolicy {
    Disabled,
    PerBeatUnit,
    HalfBeatUnit,
    QuarterBeatUnit,
    CustomIntervalTicks(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeamHookDirection {
    None,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Note { staff_position: i16 },
    Rest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeamEvent {
    pub id: u64,
    pub start_tick: u32,
    pub duration_ticks: u32,
    pub beam_level: u8,
    pub kind: EventKind,
    pub is_tuplet: bool,
    pub force_break_before: bool,
    pub force_break_level: Option<u8>,
}

impl BeamEvent {
    pub fn end_tick(&self) -> u32 {
        self.start_tick.saturating_add(self.duration_ticks)
    }

    pub fn is_rest(&self) -> bool {
        matches!(self.kind, EventKind::Rest)
    }

    pub fn staff_position(&self) -> Option<i16> {
        match self.kind {
            EventKind::Note { staff_position } => Some(staff_position),
            EventKind::Rest => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeamRuleConfig {
    pub grouping_mode: BeamGroupingMode,
    pub rest_policy: RestSpanningPolicy,
    pub subdivision_policy: SubdivisionBreakPolicy,
    pub break_at_tuplet_boundary: bool,
    pub min_slope_permille: i32,
    pub max_slope_permille: i32,
    pub max_events_per_group: usize,
    pub max_beam_level: u8,
}

impl BeamRuleConfig {
    pub fn standard_default() -> Self {
        Self {
            grouping_mode: BeamGroupingMode::StandardBeat,
            rest_policy: RestSpanningPolicy::AlwaysBreakAtRest,
            subdivision_policy: SubdivisionBreakPolicy::PerBeatUnit,
            break_at_tuplet_boundary: true,
            min_slope_permille: -250,
            max_slope_permille: 250,
            max_events_per_group: 32,
            max_beam_level: 6,
        }
    }

    pub fn validate(&self, time_sig: &TimeSignature) -> Result<(), BeamSpecError> {
        if self.max_beam_level == 0 || self.max_beam_level > 6 {
            return Err(BeamSpecError::InvalidMaxBeamLevel {
                max_beam_level: self.max_beam_level,
            });
        }
        if self.min_slope_permille > self.max_slope_permille
            || self.min_slope_permille < -1000
            || self.max_slope_permille > 1000
        {
            return Err(BeamSpecError::InvalidSlopeLimit {
                min_permille: self.min_slope_permille,
                max_permille: self.max_slope_permille,
            });
        }
        if self.max_events_per_group < 2 {
            return Err(BeamSpecError::InvalidMaxGroupEvents {
                limit: self.max_events_per_group,
            });
        }
        if let SubdivisionBreakPolicy::CustomIntervalTicks(ticks) = self.subdivision_policy
            && ticks == 0
        {
            return Err(BeamSpecError::InvalidSubdivisionTicks { ticks });
        }
        if let BeamGroupingMode::CustomGroups(groups) = &self.grouping_mode {
            if groups.is_empty() || groups.iter().any(|&v| v == 0) {
                return Err(BeamSpecError::InvalidCustomBeatGroups);
            }
            let total: u64 = groups.iter().map(|&v| v as u64).sum();
            if total != time_sig.measure_ticks() as u64 {
                return Err(BeamSpecError::InvalidCustomBeatGroups);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeamSegmentType {
    Continuous,
    Hook(BeamHookDirection),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeamSegment {
    pub level: u8,
    pub start_event_id: u64,
    pub end_event_id: u64,
    pub start_tick: u32,
    pub end_tick: u32,
    pub segment_type: BeamSegmentType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeamBreakReason {
    BeatGroupBoundary,
    SubdivisionBoundary,
    RestBoundary,
    TupletBoundary,
    ForcedByEvent,
    UnbeamableDuration,
    MaxGroupSizeReached,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeamBreakRecord {
    pub before_event_id: u64,
    pub tick: u32,
    pub kept_levels: u8,
    pub reason: BeamBreakReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeamGroup {
    pub group_id: usize,
    pub beat_group_index: usize,
    pub event_ids: Vec<u64>,
    pub start_tick: u32,
    pub end_tick: u32,
    pub max_beam_level: u8,
    pub stem_direction: StemDirection,
    pub slope_permille: i32,
    pub spans_rest: bool,
    pub segments: Vec<BeamSegment>,
    pub subdivision_breaks: Vec<BeamBreakRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeamAuditIssueKind {
    UnbrokenRestCrossing,
    InvalidSubdivisionHierarchy,
    SlopeOutOfRange,
    OrphanHook,
    GroupCrossesBeatBoundary,
    TupletMixedWithRegular,
    EmptyBeamGroup,
    OverlappingSegment,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeamAuditIssue {
    pub kind: BeamAuditIssueKind,
    pub group_id: usize,
    pub event_id: Option<u64>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeamAuditReport {
    pub groups: Vec<BeamGroup>,
    pub breaks: Vec<BeamBreakRecord>,
    pub issues: Vec<BeamAuditIssue>,
    pub by_level_counts: BTreeMap<u8, usize>,
    pub rest_spanning_groups: BTreeSet<usize>,
}

impl BeamAuditReport {
    pub fn is_valid(&self) -> bool {
        self.issues.is_empty()
    }

    pub fn summary_text(&self) -> String {
        format!(
            "符杠组数={}，断裂记录={}，跨休止符组数={}，校验问题={}",
            self.groups.len(),
            self.breaks.len(),
            self.rest_spanning_groups.len(),
            self.issues.len()
        )
    }
}

pub fn validate_events(
    events: &[BeamEvent],
    time_sig: &TimeSignature,
    config: &BeamRuleConfig,
) -> Result<(), BeamSpecError> {
    config.validate(time_sig)?;
    if events.is_empty() {
        return Err(BeamSpecError::EmptyEventList);
    }
    let measure_ticks = time_sig.measure_ticks();
    let mut seen_ids = BTreeSet::new();
    let mut prev_end: Option<u32> = None;

    for ev in events {
        if ev.duration_ticks == 0 {
            return Err(BeamSpecError::ZeroDurationEvent { event_id: ev.id });
        }
        if !seen_ids.insert(ev.id) {
            return Err(BeamSpecError::DuplicateEventId { event_id: ev.id });
        }
        if ev.beam_level > config.max_beam_level {
            return Err(BeamSpecError::InvalidBeamLevel {
                level: ev.beam_level,
                max_level: config.max_beam_level,
            });
        }
        if let Some(break_level) = ev.force_break_level
            && break_level > ev.beam_level
        {
            return Err(BeamSpecError::InvalidBreakLevel {
                break_level,
                beam_level: ev.beam_level,
                event_id: ev.id,
            });
        }
        if let Some(end) = prev_end
            && ev.start_tick < end
        {
            return Err(BeamSpecError::NonMonotonicEventOrder {
                prev_end_tick: end,
                next_start_tick: ev.start_tick,
                event_id: ev.id,
            });
        }
        let end_tick = ev.end_tick();
        if end_tick > measure_ticks {
            return Err(BeamSpecError::EventOutOfMeasureBounds {
                event_id: ev.id,
                end_tick,
                measure_ticks,
            });
        }
        prev_end = Some(end_tick);
    }
    Ok(())
}

pub fn compute_beat_boundaries(
    time_sig: &TimeSignature,
    config: &BeamRuleConfig,
) -> Result<Vec<u32>, BeamSpecError> {
    config.validate(time_sig)?;
    let group_ticks = match &config.grouping_mode {
        BeamGroupingMode::StandardBeat => time_sig.default_beat_group_ticks(),
        BeamGroupingMode::HalfMeasureEighths => {
            if time_sig.numerator == 4 && time_sig.denominator == 4 {
                let half = time_sig.beat_ticks().saturating_mul(2);
                vec![half, half]
            } else {
                time_sig.default_beat_group_ticks()
            }
        }
        BeamGroupingMode::CompoundDottedBeat => {
            if time_sig.is_compound() {
                let count = (time_sig.numerator / 3) as usize;
                vec![time_sig.beat_ticks().saturating_mul(3); count]
            } else {
                time_sig.default_beat_group_ticks()
            }
        }
        BeamGroupingMode::CustomGroups(custom) => custom.clone(),
    };

    let mut boundaries = Vec::with_capacity(group_ticks.len() + 1);
    let mut acc = 0u32;
    boundaries.push(0);
    for len in group_ticks {
        acc = acc.saturating_add(len);
        boundaries.push(acc);
    }
    Ok(boundaries)
}

fn find_beat_group_index(tick: u32, boundaries: &[u32]) -> usize {
    for idx in 0..boundaries.len().saturating_sub(1) {
        if tick >= boundaries[idx] && tick < boundaries[idx + 1] {
            return idx;
        }
    }
    boundaries.len().saturating_sub(2)
}

fn subdivision_interval_ticks(
    time_sig: &TimeSignature,
    policy: SubdivisionBreakPolicy,
) -> Option<u32> {
    let beat = time_sig.beat_ticks();
    match policy {
        SubdivisionBreakPolicy::Disabled => None,
        SubdivisionBreakPolicy::PerBeatUnit => Some(beat.max(1)),
        SubdivisionBreakPolicy::HalfBeatUnit => Some((beat / 2).max(1)),
        SubdivisionBreakPolicy::QuarterBeatUnit => Some((beat / 4).max(1)),
        SubdivisionBreakPolicy::CustomIntervalTicks(ticks) => Some(ticks.max(1)),
    }
}

pub fn determine_stem_direction(staff_positions: &[i16]) -> StemDirection {
    if staff_positions.is_empty() {
        return StemDirection::Up;
    }
    let mut max_abs = -1i32;
    let mut farthest_pos = 0i16;
    let mut sum = 0i32;
    for &pos in staff_positions {
        let abs_pos = (pos as i32).abs();
        sum += pos as i32;
        if abs_pos > max_abs {
            max_abs = abs_pos;
            farthest_pos = pos;
        }
    }
    if farthest_pos > 0 {
        StemDirection::Down
    } else if farthest_pos < 0 {
        StemDirection::Up
    } else if sum > 0 {
        StemDirection::Down
    } else {
        StemDirection::Up
    }
}

pub fn compute_clamped_slope_permille(
    notes: &[(u32, i16)],
    min_permille: i32,
    max_permille: i32,
) -> i32 {
    if notes.len() < 2 {
        return 0;
    }
    let first_y = notes[0].1;
    if notes.iter().all(|&(_, y)| y == first_y) {
        return 0;
    }
    let first_x = notes[0].0 as i64;
    let last_x = notes[notes.len() - 1].0 as i64;
    let dx = last_x - first_x;
    if dx <= 0 {
        return 0;
    }
    let last_y = notes[notes.len() - 1].1;
    if first_y == last_y && notes.len() >= 3 {
        return 0;
    }
    let n = notes.len() as i64;
    let mut sum_x = 0i64;
    let mut sum_y = 0i64;
    for &(t, y) in notes {
        sum_x += (t as i64) - first_x;
        sum_y += y as i64;
    }
    let mut num = 0i64;
    let mut den = 0i64;
    for &(t, y) in notes {
        let xi = (t as i64) - first_x;
        let yi = y as i64;
        num += (n * xi - sum_x) * (n * yi - sum_y);
        den += (n * xi - sum_x) * (n * xi - sum_x);
    }
    if den == 0 {
        return 0;
    }
    let raw_permille = (num.saturating_mul(120_000)) / den;
    let clamped = raw_permille.clamp(min_permille as i64, max_permille as i64);
    clamped as i32
}

pub fn hook_direction_for_isolated_level(
    event_idx: usize,
    group_len: usize,
    start_tick: u32,
    beat_origin: u32,
    beat_len: u32,
) -> BeamHookDirection {
    if group_len <= 1 {
        return BeamHookDirection::None;
    }
    if event_idx == 0 {
        return BeamHookDirection::Right;
    }
    if event_idx + 1 == group_len {
        return BeamHookDirection::Left;
    }
    if beat_len > 0 {
        let rel = start_tick.saturating_sub(beat_origin);
        let half = beat_len / 2;
        if rel % beat_len < half {
            return BeamHookDirection::Right;
        }
    }
    BeamHookDirection::Left
}

pub fn validate_rest_spanning_rule(
    group_events: &[&BeamEvent],
    policy: RestSpanningPolicy,
) -> Result<bool, BeamSpecError> {
    let mut has_rest = false;
    for (idx, ev) in group_events.iter().enumerate() {
        if ev.is_rest() {
            has_rest = true;
            if idx == 0 || idx + 1 == group_events.len() {
                return Err(BeamSpecError::RestCrossingForbidden { event_id: ev.id });
            }
            if matches!(policy, RestSpanningPolicy::AlwaysBreakAtRest) {
                return Err(BeamSpecError::RestCrossingForbidden { event_id: ev.id });
            }
        }
    }
    Ok(has_rest)
}

fn split_boundary_rests<'a>(events: &[&'a BeamEvent]) -> Vec<&'a BeamEvent> {
    let mut start = 0usize;
    while start < events.len() && events[start].is_rest() {
        start += 1;
    }
    let mut end = events.len();
    while end > start && events[end - 1].is_rest() {
        end -= 1;
    }
    events[start..end].to_vec()
}

fn build_segments_and_subdivisions(
    group_events: &[&BeamEvent],
    beat_origin: u32,
    beat_len: u32,
    subdiv_interval: Option<u32>,
    rest_policy: RestSpanningPolicy,
) -> (Vec<BeamSegment>, Vec<BeamBreakRecord>, u8) {
    let max_level = group_events
        .iter()
        .filter(|ev| !ev.is_rest())
        .map(|ev| ev.beam_level)
        .max()
        .unwrap_or(0);
    let mut segments = Vec::new();
    let mut subdiv_breaks = Vec::new();
    let mut break_map: BTreeMap<usize, (u8, BeamBreakReason)> = BTreeMap::new();

    for idx in 1..group_events.len() {
        let prev = group_events[idx - 1];
        let curr = group_events[idx];
        let mut kept: Option<u8> = None;
        let mut reason: Option<BeamBreakReason> = None;

        if let Some(force_lvl) = curr.force_break_level {
            kept = Some(force_lvl);
            reason = Some(BeamBreakReason::ForcedByEvent);
        } else if (prev.is_rest() || curr.is_rest())
            && matches!(rest_policy, RestSpanningPolicy::AllowPrimaryOnlyOverRest)
        {
            kept = Some(1);
            reason = Some(BeamBreakReason::RestBoundary);
        } else if let Some(interval) = subdiv_interval
            && interval > 0
            && !prev.is_rest()
            && !curr.is_rest()
        {
            let prev_bucket = prev.start_tick.saturating_sub(beat_origin) / interval;
            let curr_bucket = curr.start_tick.saturating_sub(beat_origin) / interval;
            if prev_bucket != curr_bucket && prev.beam_level >= 2 && curr.beam_level >= 2 {
                kept = Some(1);
                reason = Some(BeamBreakReason::SubdivisionBoundary);
            }
        }

        if let (Some(k), Some(r)) = (kept, reason) {
            break_map.insert(idx, (k, r));
            subdiv_breaks.push(BeamBreakRecord {
                before_event_id: curr.id,
                tick: curr.start_tick,
                kept_levels: k,
                reason: r,
            });
        }
    }

    for level in 1..=max_level {
        let mut idx = 0usize;
        while idx < group_events.len() {
            let ev = group_events[idx];
            let active = if ev.is_rest() {
                match rest_policy {
                    RestSpanningPolicy::AlwaysBreakAtRest => false,
                    RestSpanningPolicy::AllowInnerRestWithinBeat => {
                        let prev_ok = idx > 0
                            && group_events[idx - 1].beam_level >= level
                            && !group_events[idx - 1].is_rest();
                        let next_ok = idx + 1 < group_events.len()
                            && group_events[idx + 1].beam_level >= level
                            && !group_events[idx + 1].is_rest();
                        level == 1 || (prev_ok && next_ok)
                    }
                    RestSpanningPolicy::AllowPrimaryOnlyOverRest => level == 1,
                }
            } else {
                ev.beam_level >= level
            };

            if !active {
                idx += 1;
                continue;
            }

            let run_start = idx;
            let mut run_end = idx;
            while run_end + 1 < group_events.len() {
                let next_idx = run_end + 1;
                if let Some(&(kept, _)) = break_map.get(&next_idx)
                    && level > kept
                {
                    break;
                }
                let next_ev = group_events[next_idx];
                let next_active = if next_ev.is_rest() {
                    match rest_policy {
                        RestSpanningPolicy::AlwaysBreakAtRest => false,
                        RestSpanningPolicy::AllowInnerRestWithinBeat => {
                            level == 1
                                || (next_idx + 1 < group_events.len()
                                    && group_events[next_idx + 1].beam_level >= level
                                    && !group_events[next_idx + 1].is_rest())
                        }
                        RestSpanningPolicy::AllowPrimaryOnlyOverRest => level == 1,
                    }
                } else {
                    next_ev.beam_level >= level
                };
                if !next_active {
                    break;
                }
                run_end = next_idx;
            }

            if run_start == run_end {
                let single = group_events[run_start];
                if !single.is_rest() {
                    let dir = hook_direction_for_isolated_level(
                        run_start,
                        group_events.len(),
                        single.start_tick,
                        beat_origin,
                        beat_len,
                    );
                    segments.push(BeamSegment {
                        level,
                        start_event_id: single.id,
                        end_event_id: single.id,
                        start_tick: single.start_tick,
                        end_tick: single.end_tick(),
                        segment_type: BeamSegmentType::Hook(dir),
                    });
                }
            } else {
                let first = group_events[run_start];
                let last = group_events[run_end];
                segments.push(BeamSegment {
                    level,
                    start_event_id: first.id,
                    end_event_id: last.id,
                    start_tick: first.start_tick,
                    end_tick: last.end_tick(),
                    segment_type: BeamSegmentType::Continuous,
                });
            }

            idx = run_end + 1;
        }
    }

    (segments, subdiv_breaks, max_level)
}

pub fn build_beam_plan(
    events: &[BeamEvent],
    time_sig: &TimeSignature,
    config: &BeamRuleConfig,
) -> Result<BeamAuditReport, BeamSpecError> {
    validate_events(events, time_sig, config)?;
    let boundaries = compute_beat_boundaries(time_sig, config)?;
    let subdiv_interval = subdivision_interval_ticks(time_sig, config.subdivision_policy);

    let mut groups: Vec<BeamGroup> = Vec::new();
    let mut all_breaks: Vec<BeamBreakRecord> = Vec::new();
    let mut current: Vec<&BeamEvent> = Vec::new();
    let mut current_beat_idx = 0usize;

    let flush = |buf: &mut Vec<&BeamEvent>,
                 beat_idx: usize,
                 out_groups: &mut Vec<BeamGroup>,
                 out_breaks: &mut Vec<BeamBreakRecord>| {
        let trimmed = split_boundary_rests(buf);
        buf.clear();
        let note_count = trimmed.iter().filter(|e| !e.is_rest()).count();
        if note_count < 2 {
            return;
        }
        let beat_origin = boundaries[beat_idx];
        let beat_len = boundaries[beat_idx + 1].saturating_sub(beat_origin);
        let (segments, subdiv_breaks, max_beam_level) = build_segments_and_subdivisions(
            &trimmed,
            beat_origin,
            beat_len,
            subdiv_interval,
            config.rest_policy,
        );
        let positions: Vec<i16> = trimmed.iter().filter_map(|e| e.staff_position()).collect();
        let stem_direction = determine_stem_direction(&positions);
        let slope_points: Vec<(u32, i16)> = trimmed
            .iter()
            .filter_map(|e| e.staff_position().map(|pos| (e.start_tick, pos)))
            .collect();
        let slope_permille = compute_clamped_slope_permille(
            &slope_points,
            config.min_slope_permille,
            config.max_slope_permille,
        );
        let spans_rest = trimmed.iter().any(|e| e.is_rest());
        let first = trimmed[0];
        let last = trimmed[trimmed.len() - 1];
        let group_id = out_groups.len();
        out_breaks.extend(subdiv_breaks.iter().copied());
        out_groups.push(BeamGroup {
            group_id,
            beat_group_index: beat_idx,
            event_ids: trimmed.iter().map(|e| e.id).collect(),
            start_tick: first.start_tick,
            end_tick: last.end_tick(),
            max_beam_level,
            stem_direction,
            slope_permille,
            spans_rest,
            segments,
            subdivision_breaks: subdiv_breaks,
        });
    };

    for ev in events {
        let ev_beat_idx = find_beat_group_index(ev.start_tick, &boundaries);

        if ev.beam_level == 0 {
            if !current.is_empty() {
                all_breaks.push(BeamBreakRecord {
                    before_event_id: ev.id,
                    tick: ev.start_tick,
                    kept_levels: 0,
                    reason: BeamBreakReason::UnbeamableDuration,
                });
                flush(&mut current, current_beat_idx, &mut groups, &mut all_breaks);
            }
            continue;
        }

        if ev.is_rest() && matches!(config.rest_policy, RestSpanningPolicy::AlwaysBreakAtRest) {
            if !current.is_empty() {
                all_breaks.push(BeamBreakRecord {
                    before_event_id: ev.id,
                    tick: ev.start_tick,
                    kept_levels: 0,
                    reason: BeamBreakReason::RestBoundary,
                });
                flush(&mut current, current_beat_idx, &mut groups, &mut all_breaks);
            }
            continue;
        }

        if current.is_empty() {
            if !ev.is_rest() {
                current_beat_idx = ev_beat_idx;
                current.push(ev);
            }
            continue;
        }

        let prev = current[current.len() - 1];
        if ev_beat_idx != current_beat_idx {
            all_breaks.push(BeamBreakRecord {
                before_event_id: ev.id,
                tick: ev.start_tick,
                kept_levels: 0,
                reason: BeamBreakReason::BeatGroupBoundary,
            });
            flush(&mut current, current_beat_idx, &mut groups, &mut all_breaks);
            if !ev.is_rest() {
                current_beat_idx = ev_beat_idx;
                current.push(ev);
            }
            continue;
        }

        if ev.force_break_before && ev.force_break_level.is_none() {
            all_breaks.push(BeamBreakRecord {
                before_event_id: ev.id,
                tick: ev.start_tick,
                kept_levels: 0,
                reason: BeamBreakReason::ForcedByEvent,
            });
            flush(&mut current, current_beat_idx, &mut groups, &mut all_breaks);
            if !ev.is_rest() {
                current_beat_idx = ev_beat_idx;
                current.push(ev);
            }
            continue;
        }

        if config.break_at_tuplet_boundary && prev.is_tuplet != ev.is_tuplet {
            all_breaks.push(BeamBreakRecord {
                before_event_id: ev.id,
                tick: ev.start_tick,
                kept_levels: 0,
                reason: BeamBreakReason::TupletBoundary,
            });
            flush(&mut current, current_beat_idx, &mut groups, &mut all_breaks);
            if !ev.is_rest() {
                current_beat_idx = ev_beat_idx;
                current.push(ev);
            }
            continue;
        }

        if current.len() >= config.max_events_per_group {
            all_breaks.push(BeamBreakRecord {
                before_event_id: ev.id,
                tick: ev.start_tick,
                kept_levels: 0,
                reason: BeamBreakReason::MaxGroupSizeReached,
            });
            flush(&mut current, current_beat_idx, &mut groups, &mut all_breaks);
            if !ev.is_rest() {
                current_beat_idx = ev_beat_idx;
                current.push(ev);
            }
            continue;
        }

        current.push(ev);
    }

    if !current.is_empty() {
        flush(&mut current, current_beat_idx, &mut groups, &mut all_breaks);
    }

    let issues = audit_beam_groups(&groups, events, time_sig, config)?;
    let mut by_level_counts: BTreeMap<u8, usize> = BTreeMap::new();
    let mut rest_spanning_groups: BTreeSet<usize> = BTreeSet::new();
    for g in &groups {
        if g.spans_rest {
            rest_spanning_groups.insert(g.group_id);
        }
        for seg in &g.segments {
            by_level_counts
                .entry(seg.level)
                .and_modify(|v| *v += 1)
                .or_insert(1);
        }
    }

    Ok(BeamAuditReport {
        groups,
        breaks: all_breaks,
        issues,
        by_level_counts,
        rest_spanning_groups,
    })
}

pub fn audit_beam_groups(
    groups: &[BeamGroup],
    events: &[BeamEvent],
    time_sig: &TimeSignature,
    config: &BeamRuleConfig,
) -> Result<Vec<BeamAuditIssue>, BeamSpecError> {
    config.validate(time_sig)?;
    let boundaries = compute_beat_boundaries(time_sig, config)?;
    let event_map: BTreeMap<u64, &BeamEvent> = events.iter().map(|e| (e.id, e)).collect();
    let mut issues = Vec::new();

    for group in groups {
        if group.event_ids.is_empty() {
            issues.push(BeamAuditIssue {
                kind: BeamAuditIssueKind::EmptyBeamGroup,
                group_id: group.group_id,
                event_id: None,
                message: format!("符杠组 {} 不包含任何事件", group.group_id),
            });
            continue;
        }

        let mut group_events = Vec::with_capacity(group.event_ids.len());
        for &eid in &group.event_ids {
            if let Some(ev) = event_map.get(&eid) {
                group_events.push(*ev);
            }
        }

        if group.slope_permille < config.min_slope_permille
            || group.slope_permille > config.max_slope_permille
        {
            issues.push(BeamAuditIssue {
                kind: BeamAuditIssueKind::SlopeOutOfRange,
                group_id: group.group_id,
                event_id: None,
                message: format!(
                    "符杠组 {} 斜率 {} 超出允许范围 [{}, {}]",
                    group.group_id,
                    group.slope_permille,
                    config.min_slope_permille,
                    config.max_slope_permille
                ),
            });
        }

        let start_beat = find_beat_group_index(group.start_tick, &boundaries);
        let end_probe = group.end_tick.saturating_sub(1).max(group.start_tick);
        let end_beat = find_beat_group_index(end_probe, &boundaries);
        if start_beat != end_beat {
            issues.push(BeamAuditIssue {
                kind: BeamAuditIssueKind::GroupCrossesBeatBoundary,
                group_id: group.group_id,
                event_id: group.event_ids.first().copied(),
                message: format!("符杠组 {} 跨越拍组边界", group.group_id),
            });
        }

        if config.break_at_tuplet_boundary {
            let has_tuplet = group_events.iter().any(|e| e.is_tuplet);
            let has_regular = group_events.iter().any(|e| !e.is_tuplet);
            if has_tuplet && has_regular {
                issues.push(BeamAuditIssue {
                    kind: BeamAuditIssueKind::TupletMixedWithRegular,
                    group_id: group.group_id,
                    event_id: None,
                    message: format!("符杠组 {} 混杂了连音与普通音符", group.group_id),
                });
            }
        }

        for (idx, ev) in group_events.iter().enumerate() {
            if ev.is_rest()
                && (idx == 0
                    || idx + 1 == group_events.len()
                    || matches!(config.rest_policy, RestSpanningPolicy::AlwaysBreakAtRest))
            {
                issues.push(BeamAuditIssue {
                    kind: BeamAuditIssueKind::UnbrokenRestCrossing,
                    group_id: group.group_id,
                    event_id: Some(ev.id),
                    message: format!("符杠组 {} 非法跨越休止符事件 {}", group.group_id, ev.id),
                });
            }
        }

        for br in &group.subdivision_breaks {
            if br.kept_levels > group.max_beam_level {
                issues.push(BeamAuditIssue {
                    kind: BeamAuditIssueKind::InvalidSubdivisionHierarchy,
                    group_id: group.group_id,
                    event_id: Some(br.before_event_id),
                    message: format!(
                        "符杠组 {} 断裂保留层级 {} 超过最大层级 {}",
                        group.group_id, br.kept_levels, group.max_beam_level
                    ),
                });
            }
        }

        let mut per_level: BTreeMap<u8, Vec<&BeamSegment>> = BTreeMap::new();
        for seg in &group.segments {
            if matches!(
                seg.segment_type,
                BeamSegmentType::Hook(BeamHookDirection::None)
            ) {
                issues.push(BeamAuditIssue {
                    kind: BeamAuditIssueKind::OrphanHook,
                    group_id: group.group_id,
                    event_id: Some(seg.start_event_id),
                    message: format!(
                        "符杠组 {} 存在无方向孤立短符杠（事件 {}）",
                        group.group_id, seg.start_event_id
                    ),
                });
            }
            per_level.entry(seg.level).or_default().push(seg);
        }

        for (level, segs) in &per_level {
            if *level > 1 {
                let parent_level = level - 1;
                let parents = per_level.get(&parent_level);
                for seg in segs {
                    let covered = parents.is_some_and(|plist| {
                        plist
                            .iter()
                            .any(|p| p.start_tick <= seg.start_tick && p.end_tick >= seg.end_tick)
                    });
                    if !covered {
                        issues.push(BeamAuditIssue {
                            kind: BeamAuditIssueKind::InvalidSubdivisionHierarchy,
                            group_id: group.group_id,
                            event_id: Some(seg.start_event_id),
                            message: format!(
                                "符杠组 {} 的第 {level} 级符杠未被第 {parent_level} 级符杠覆盖",
                                group.group_id
                            ),
                        });
                    }
                }
            }
            let mut last_end: Option<u32> = None;
            for seg in segs {
                if let Some(prev_end) = last_end
                    && seg.start_tick < prev_end
                {
                    issues.push(BeamAuditIssue {
                        kind: BeamAuditIssueKind::OverlappingSegment,
                        group_id: group.group_id,
                        event_id: Some(seg.start_event_id),
                        message: format!("符杠组 {} 第 {level} 级存在重叠符杠段", group.group_id),
                    });
                }
                last_end = Some(seg.end_tick);
            }
        }
    }

    Ok(issues)
}

#[cfg(test)]
mod tests;
