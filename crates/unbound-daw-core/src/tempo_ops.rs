use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::ProjectRevision;
use crate::model::Project;
use crate::tempo_map::{
    TEMPO_WRITE_MAX_BPM_MILLI, TEMPO_WRITE_MIN_BPM_MILLI, TempoCurve, TempoMap, TempoMapError,
    TempoPoint, TimeSignaturePoint,
};
use crate::timebase::{BarBeatTick, BpmMilli, Tick, TimeSignature, Timebase};

pub const TIME_SIGNATURE_MIN_NUMERATOR: u8 = 1;
pub const TIME_SIGNATURE_MAX_NUMERATOR: u8 = 32;
pub const TIME_SIGNATURE_ALLOWED_DENOMINATORS: [u8; 6] = [1, 2, 4, 8, 16, 32];

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TempoWriteError {
    #[error("bpm_milli {bpm_milli} is out of write range {min_bpm_milli}..={max_bpm_milli}")]
    BpmOutOfRange {
        bpm_milli: u32,
        min_bpm_milli: u32,
        max_bpm_milli: u32,
    },
    #[error("time signature numerator {numerator} is out of allowed range {min}..={max}")]
    TimeSignatureNumeratorOutOfRange { numerator: u8, min: u8, max: u8 },
    #[error("cannot remove initial point at tick 0")]
    CannotRemoveInitialPoint,
    #[error("point not found at tick {}", .0.get())]
    PointNotFound(Tick),
    #[error("invalid tick range: start {} must be strictly less than end {}", start.get(), end.get())]
    InvalidTickRange { start: Tick, end: Tick },
    #[error("invalid bar number {0}: bar must be >= 1")]
    InvalidBarNumber(u64),
    #[error("tick {} is not aligned to bar boundary (expected multiple of {expected_bar_ticks})", tick.get())]
    UnalignedBarBoundary { tick: Tick, expected_bar_ticks: u64 },
    #[error("downstream time signature at tick {} conflicts with bar alignment", conflict_tick.get())]
    DownstreamBarAlignmentConflict { conflict_tick: Tick },
    #[error(transparent)]
    TempoMap(#[from] TempoMapError),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum TempoWriteOp {
    UpsertPoint {
        tick: Tick,
        bpm_milli: BpmMilli,
        #[serde(default)]
        curve: TempoCurve,
    },
    RemovePoint {
        tick: Tick,
    },
    SetCurve {
        tick: Tick,
        curve: TempoCurve,
    },
    SmoothRange {
        start_tick: Tick,
        end_tick: Tick,
        start_bpm_milli: BpmMilli,
        end_bpm_milli: BpmMilli,
    },
    ReplaceAll {
        points: Vec<TempoPoint>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum TimeSignatureWriteOp {
    UpsertPoint {
        tick: Tick,
        time_signature: TimeSignature,
    },
    UpsertAtBar {
        bar: u64,
        time_signature: TimeSignature,
    },
    RemovePoint {
        tick: Tick,
    },
    ReplaceAll {
        points: Vec<TimeSignaturePoint>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TempoMapWriteDiff {
    pub before: TempoMap,
    pub after: TempoMap,
    pub tempo_points_added: Vec<TempoPoint>,
    pub tempo_points_removed: Vec<TempoPoint>,
    pub tempo_points_modified: Vec<(TempoPoint, TempoPoint)>,
    pub time_signatures_added: Vec<TimeSignaturePoint>,
    pub time_signatures_removed: Vec<TimeSignaturePoint>,
    pub time_signatures_modified: Vec<(TimeSignaturePoint, TimeSignaturePoint)>,
}

impl TempoMapWriteDiff {
    pub fn compute(before: TempoMap, after: TempoMap) -> Self {
        let before_tempo: BTreeMap<Tick, TempoPoint> = before
            .tempo_points
            .iter()
            .copied()
            .map(|p| (p.tick, p))
            .collect();
        let after_tempo: BTreeMap<Tick, TempoPoint> = after
            .tempo_points
            .iter()
            .copied()
            .map(|p| (p.tick, p))
            .collect();

        let mut tempo_points_added = Vec::new();
        let mut tempo_points_removed = Vec::new();
        let mut tempo_points_modified = Vec::new();

        for (&tick, &old) in &before_tempo {
            match after_tempo.get(&tick) {
                None => tempo_points_removed.push(old),
                Some(&new) if new != old => tempo_points_modified.push((old, new)),
                Some(_) => {}
            }
        }
        for (&tick, &new) in &after_tempo {
            if !before_tempo.contains_key(&tick) {
                tempo_points_added.push(new);
            }
        }

        let before_ts: BTreeMap<Tick, TimeSignaturePoint> = before
            .time_signature_points
            .iter()
            .copied()
            .map(|p| (p.tick, p))
            .collect();
        let after_ts: BTreeMap<Tick, TimeSignaturePoint> = after
            .time_signature_points
            .iter()
            .copied()
            .map(|p| (p.tick, p))
            .collect();

        let mut time_signatures_added = Vec::new();
        let mut time_signatures_removed = Vec::new();
        let mut time_signatures_modified = Vec::new();

        for (&tick, &old) in &before_ts {
            match after_ts.get(&tick) {
                None => time_signatures_removed.push(old),
                Some(&new) if new != old => time_signatures_modified.push((old, new)),
                Some(_) => {}
            }
        }
        for (&tick, &new) in &after_ts {
            if !before_ts.contains_key(&tick) {
                time_signatures_added.push(new);
            }
        }

        Self {
            before,
            after,
            tempo_points_added,
            tempo_points_removed,
            tempo_points_modified,
            time_signatures_added,
            time_signatures_removed,
            time_signatures_modified,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.tempo_points_added.is_empty()
            && self.tempo_points_removed.is_empty()
            && self.tempo_points_modified.is_empty()
            && self.time_signatures_added.is_empty()
            && self.time_signatures_removed.is_empty()
            && self.time_signatures_modified.is_empty()
    }

    pub fn inverse(&self) -> Self {
        Self::compute(self.after.clone(), self.before.clone())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TempoMapWriteSummary {
    pub revision: ProjectRevision,
    pub tempo_point_count: usize,
    pub time_signature_count: usize,
    pub min_bpm_milli: u32,
    pub max_bpm_milli: u32,
    pub affected_audio_clip_count: usize,
}

impl TempoMapWriteSummary {
    pub fn from_project(project: &Project) -> Self {
        let map = project.effective_tempo_map();
        let mut min_bpm_milli = u32::MAX;
        let mut max_bpm_milli = 0_u32;
        for point in &map.tempo_points {
            let bpm = point.bpm_milli.get();
            min_bpm_milli = min_bpm_milli.min(bpm);
            max_bpm_milli = max_bpm_milli.max(bpm);
        }
        if map.tempo_points.is_empty() {
            let fallback = project.timebase.bpm_milli().get();
            min_bpm_milli = fallback;
            max_bpm_milli = fallback;
        }
        let affected_audio_clip_count = project
            .tracks
            .values()
            .map(|track| track.audio_clips.len())
            .sum();
        Self {
            revision: project.revision,
            tempo_point_count: map.tempo_points.len(),
            time_signature_count: map.time_signature_points.len(),
            min_bpm_milli,
            max_bpm_milli,
            affected_audio_clip_count,
        }
    }
}

pub fn validate_write_bpm(bpm_milli: BpmMilli) -> Result<(), TempoWriteError> {
    let raw = bpm_milli.get();
    if !(TEMPO_WRITE_MIN_BPM_MILLI..=TEMPO_WRITE_MAX_BPM_MILLI).contains(&raw) {
        return Err(TempoWriteError::BpmOutOfRange {
            bpm_milli: raw,
            min_bpm_milli: TEMPO_WRITE_MIN_BPM_MILLI,
            max_bpm_milli: TEMPO_WRITE_MAX_BPM_MILLI,
        });
    }
    Ok(())
}

pub fn validate_write_time_signature(ts: TimeSignature) -> Result<(), TempoWriteError> {
    let numerator = ts.numerator();
    if !(TIME_SIGNATURE_MIN_NUMERATOR..=TIME_SIGNATURE_MAX_NUMERATOR).contains(&numerator) {
        return Err(TempoWriteError::TimeSignatureNumeratorOutOfRange {
            numerator,
            min: TIME_SIGNATURE_MIN_NUMERATOR,
            max: TIME_SIGNATURE_MAX_NUMERATOR,
        });
    }
    Ok(())
}

pub fn apply_tempo_write_op(
    map: &TempoMap,
    op: &TempoWriteOp,
) -> Result<(TempoMap, TempoMapWriteDiff), TempoWriteError> {
    let mut next = map.clone();
    apply_tempo_op_in_place(&mut next, op)?;
    let diff = TempoMapWriteDiff::compute(map.clone(), next.clone());
    Ok((next, diff))
}

pub fn apply_time_signature_write_op(
    map: &TempoMap,
    op: &TimeSignatureWriteOp,
) -> Result<(TempoMap, TempoMapWriteDiff), TempoWriteError> {
    let mut next = map.clone();
    apply_ts_op_in_place(&mut next, op)?;
    let diff = TempoMapWriteDiff::compute(map.clone(), next.clone());
    Ok((next, diff))
}

pub fn apply_tempo_write_batch(
    map: &TempoMap,
    tempo_ops: &[TempoWriteOp],
    ts_ops: &[TimeSignatureWriteOp],
) -> Result<(TempoMap, TempoMapWriteDiff), TempoWriteError> {
    let mut working = map.clone();
    for op in tempo_ops {
        apply_tempo_op_in_place(&mut working, op)?;
    }
    for op in ts_ops {
        apply_ts_op_in_place(&mut working, op)?;
    }
    working.validate()?;
    let diff = TempoMapWriteDiff::compute(map.clone(), working.clone());
    Ok((working, diff))
}

pub fn apply_tempo_ops_to_project(
    project: &mut Project,
    tempo_ops: &[TempoWriteOp],
    ts_ops: &[TimeSignatureWriteOp],
) -> Result<TempoMapWriteDiff, TempoWriteError> {
    let current = project.effective_tempo_map();
    let (next, diff) = apply_tempo_write_batch(&current, tempo_ops, ts_ops)?;
    let initial_bpm = next
        .tempo_points
        .first()
        .map(|p| p.bpm_milli)
        .unwrap_or_else(|| project.timebase.bpm_milli());
    let initial_ts = next
        .time_signature_points
        .first()
        .map(|p| p.time_signature)
        .unwrap_or_else(|| project.timebase.time_signature());
    project.timebase = Timebase::new(initial_bpm, initial_ts);
    project.tempo_map = Some(next);
    Ok(diff)
}

fn apply_tempo_op_in_place(map: &mut TempoMap, op: &TempoWriteOp) -> Result<(), TempoWriteError> {
    match op {
        TempoWriteOp::UpsertPoint {
            tick,
            bpm_milli,
            curve,
        } => {
            validate_write_bpm(*bpm_milli)?;
            let point = TempoPoint {
                tick: *tick,
                bpm_milli: *bpm_milli,
                curve: *curve,
            };
            match map.tempo_points.binary_search_by_key(tick, |p| p.tick) {
                Ok(idx) => map.tempo_points[idx] = point,
                Err(idx) => map.tempo_points.insert(idx, point),
            }
            map.validate()?;
        }
        TempoWriteOp::RemovePoint { tick } => {
            if *tick == Tick::ZERO {
                return Err(TempoWriteError::CannotRemoveInitialPoint);
            }
            let idx = map
                .tempo_points
                .binary_search_by_key(tick, |p| p.tick)
                .map_err(|_| TempoWriteError::PointNotFound(*tick))?;
            map.tempo_points.remove(idx);
            map.validate()?;
        }
        TempoWriteOp::SetCurve { tick, curve } => {
            let idx = map
                .tempo_points
                .binary_search_by_key(tick, |p| p.tick)
                .map_err(|_| TempoWriteError::PointNotFound(*tick))?;
            map.tempo_points[idx].curve = *curve;
            map.validate()?;
        }
        TempoWriteOp::SmoothRange {
            start_tick,
            end_tick,
            start_bpm_milli,
            end_bpm_milli,
        } => {
            if *start_tick >= *end_tick {
                return Err(TempoWriteError::InvalidTickRange {
                    start: *start_tick,
                    end: *end_tick,
                });
            }
            validate_write_bpm(*start_bpm_milli)?;
            validate_write_bpm(*end_bpm_milli)?;
            let end_curve = map
                .tempo_points
                .binary_search_by_key(end_tick, |p| p.tick)
                .ok()
                .map(|idx| map.tempo_points[idx].curve)
                .unwrap_or(TempoCurve::Step);
            map.tempo_points
                .retain(|p| p.tick < *start_tick || p.tick > *end_tick);
            upsert_sorted_tempo_point(
                &mut map.tempo_points,
                TempoPoint {
                    tick: *start_tick,
                    bpm_milli: *start_bpm_milli,
                    curve: TempoCurve::Linear,
                },
            );
            upsert_sorted_tempo_point(
                &mut map.tempo_points,
                TempoPoint {
                    tick: *end_tick,
                    bpm_milli: *end_bpm_milli,
                    curve: end_curve,
                },
            );
            map.validate()?;
        }
        TempoWriteOp::ReplaceAll { points } => {
            for point in points {
                validate_write_bpm(point.bpm_milli)?;
            }
            let candidate = TempoMap {
                tempo_points: points.clone(),
                time_signature_points: map.time_signature_points.clone(),
            };
            candidate.validate()?;
            map.tempo_points = candidate.tempo_points;
        }
    }
    Ok(())
}

fn upsert_sorted_tempo_point(points: &mut Vec<TempoPoint>, point: TempoPoint) {
    match points.binary_search_by_key(&point.tick, |p| p.tick) {
        Ok(idx) => points[idx] = point,
        Err(idx) => points.insert(idx, point),
    }
}

fn apply_ts_op_in_place(
    map: &mut TempoMap,
    op: &TimeSignatureWriteOp,
) -> Result<(), TempoWriteError> {
    match op {
        TimeSignatureWriteOp::UpsertPoint {
            tick,
            time_signature,
        } => {
            validate_write_time_signature(*time_signature)?;
            upsert_ts_at_tick(map, *tick, *time_signature)?;
        }
        TimeSignatureWriteOp::UpsertAtBar {
            bar,
            time_signature,
        } => {
            if *bar == 0 {
                return Err(TempoWriteError::InvalidBarNumber(*bar));
            }
            validate_write_time_signature(*time_signature)?;
            let tick = map.bar_beat_tick_to_tick(BarBeatTick {
                bar: *bar,
                beat: 1,
                tick: 0,
            })?;
            upsert_ts_at_tick(map, tick, *time_signature)?;
        }
        TimeSignatureWriteOp::RemovePoint { tick } => {
            if *tick == Tick::ZERO {
                return Err(TempoWriteError::CannotRemoveInitialPoint);
            }
            let idx = map
                .time_signature_points
                .binary_search_by_key(tick, |p| p.tick)
                .map_err(|_| TempoWriteError::PointNotFound(*tick))?;
            let mut candidate = map.time_signature_points.clone();
            candidate.remove(idx);
            validate_ts_alignment(&candidate, idx.saturating_sub(1))?;
            map.time_signature_points = candidate;
            map.validate()?;
        }
        TimeSignatureWriteOp::ReplaceAll { points } => {
            for point in points {
                validate_write_time_signature(point.time_signature)?;
            }
            let candidate = TempoMap {
                tempo_points: map.tempo_points.clone(),
                time_signature_points: points.clone(),
            };
            candidate.validate()?;
            map.time_signature_points = candidate.time_signature_points;
        }
    }
    Ok(())
}

fn upsert_ts_at_tick(
    map: &mut TempoMap,
    tick: Tick,
    time_signature: TimeSignature,
) -> Result<(), TempoWriteError> {
    let mut candidate = map.time_signature_points.clone();
    let point = TimeSignaturePoint {
        tick,
        time_signature,
    };
    let inserted_idx = match candidate.binary_search_by_key(&tick, |p| p.tick) {
        Ok(idx) => {
            candidate[idx] = point;
            idx
        }
        Err(idx) => {
            if idx == 0 {
                return Err(TempoMapError::MissingInitialTimeSignaturePoint.into());
            }
            let prev = candidate[idx - 1];
            let delta = tick.get() - prev.tick.get();
            let expected_bar_ticks = prev.time_signature.ticks_per_bar();
            if !delta.is_multiple_of(expected_bar_ticks) {
                return Err(TempoWriteError::UnalignedBarBoundary {
                    tick,
                    expected_bar_ticks,
                });
            }
            candidate.insert(idx, point);
            idx
        }
    };
    validate_ts_alignment(&candidate, inserted_idx)?;
    map.time_signature_points = candidate;
    map.validate()?;
    Ok(())
}

fn validate_ts_alignment(
    points: &[TimeSignaturePoint],
    from_idx: usize,
) -> Result<(), TempoWriteError> {
    for idx in from_idx..points.len().saturating_sub(1) {
        let current = points[idx];
        let next = points[idx + 1];
        let delta = next.tick.get().saturating_sub(current.tick.get());
        let bar_ticks = current.time_signature.ticks_per_bar();
        if !delta.is_multiple_of(bar_ticks) {
            return Err(TempoWriteError::DownstreamBarAlignmentConflict {
                conflict_tick: next.tick,
            });
        }
    }
    Ok(())
}
