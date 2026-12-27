use unbound_daw_core::automation::{AutomationCurve, AutomationLane};
use unbound_daw_core::id::AutomationLaneId;
use unbound_daw_core::timebase::{RoundingMode, SampleRate, Timebase};

use crate::DspError;
use crate::tempo::TempoIntegrator;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompiledParamTarget {
    TrackGainDb {
        track_idx: usize,
    },
    TrackPan {
        track_idx: usize,
    },
    TrackSendGainDb {
        track_idx: usize,
        send_idx: usize,
    },
    TrackNodeParam {
        track_idx: usize,
        node_idx: usize,
        param_hash: u64,
    },
    BusGainDb {
        bus_idx: usize,
    },
    BusPan {
        bus_idx: usize,
    },
    BusNodeParam {
        bus_idx: usize,
        node_idx: usize,
        param_hash: u64,
    },
    MasterNodeParam {
        node_idx: usize,
        param_hash: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledAutomationSegment {
    pub start_frame: u64,
    pub end_frame: u64,
    pub start_value: f64,
    pub end_value: f64,
    pub curve: AutomationCurve,
}

#[derive(Debug, Clone)]
pub struct CompiledAutomationLane {
    pub lane_id: AutomationLaneId,
    pub target: CompiledParamTarget,
    pub enabled: bool,
    pub min_val: f64,
    pub max_val: f64,
    pub segments: Vec<CompiledAutomationSegment>,
    pub cursor_idx: usize,
}

impl CompiledAutomationLane {
    pub fn evaluate_at(&mut self, abs_frame: u64) -> Option<f64> {
        if !self.enabled || self.segments.is_empty() {
            return None;
        }
        let first = self.segments[0];
        if abs_frame < first.start_frame {
            self.cursor_idx = 0;
            return Some(first.start_value.clamp(self.min_val, self.max_val));
        }
        let last_idx = self.segments.len() - 1;
        let last = self.segments[last_idx];
        if abs_frame >= last.end_frame {
            self.cursor_idx = last_idx;
            return Some(last.end_value.clamp(self.min_val, self.max_val));
        }

        if self.cursor_idx >= self.segments.len()
            || abs_frame < self.segments[self.cursor_idx].start_frame
        {
            let idx = self.segments.partition_point(|s| s.end_frame <= abs_frame);
            self.cursor_idx = idx.min(last_idx);
        }
        while self.cursor_idx + 1 < self.segments.len()
            && abs_frame >= self.segments[self.cursor_idx].end_frame
        {
            self.cursor_idx += 1;
        }

        let seg = self.segments[self.cursor_idx];
        let raw = if seg.end_frame <= seg.start_frame {
            if abs_frame >= seg.end_frame {
                seg.end_value
            } else {
                seg.start_value
            }
        } else {
            let span = (seg.end_frame - seg.start_frame) as f64;
            let t = (((abs_frame - seg.start_frame) as f64) / span).clamp(0.0, 1.0);
            evaluate_segment_curve(seg.start_value, seg.end_value, t, seg.curve)
        };
        Some(raw.clamp(self.min_val, self.max_val))
    }

    pub fn next_segment_boundary(&self, abs_frame: u64, end_frame: u64) -> Option<u64> {
        if !self.enabled || self.segments.is_empty() || abs_frame >= end_frame {
            return None;
        }
        let idx = self.segments.partition_point(|s| s.end_frame <= abs_frame);
        if idx < self.segments.len() {
            let seg = self.segments[idx];
            if seg.start_frame > abs_frame && seg.start_frame < end_frame {
                return Some(seg.start_frame);
            }
            if seg.end_frame > abs_frame && seg.end_frame < end_frame {
                return Some(seg.end_frame);
            }
        }
        None
    }
}

pub fn evaluate_segment_curve(
    start_value: f64,
    end_value: f64,
    t: f64,
    curve: AutomationCurve,
) -> f64 {
    let clamped_t = t.clamp(0.0, 1.0);
    match curve {
        AutomationCurve::Step => start_value,
        AutomationCurve::Linear => start_value + (end_value - start_value) * clamped_t,
        AutomationCurve::Exponential { tension } => {
            let k = 6.0 * tension.get().clamp(-1.0, 1.0);
            if k.abs() < 1e-6 {
                start_value + (end_value - start_value) * clamped_t
            } else {
                let norm = (k * clamped_t).exp_m1() / k.exp_m1();
                start_value + (end_value - start_value) * norm
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct CompiledAutomationLanePatch {
    pub lane_id: AutomationLaneId,
    pub enabled: bool,
    pub segments: Vec<CompiledAutomationSegment>,
}

pub fn compile_automation_lane_patch(
    lane: &AutomationLane,
    timebase: &Timebase,
    sample_rate: SampleRate,
) -> Result<CompiledAutomationLanePatch, DspError> {
    let segments = compile_segments(lane, timebase, sample_rate)?;
    Ok(CompiledAutomationLanePatch {
        lane_id: lane.id,
        enabled: lane.enabled,
        segments,
    })
}

pub fn compile_automation_lane_patch_with_tempo(
    lane: &AutomationLane,
    tempo: &TempoIntegrator,
) -> Result<CompiledAutomationLanePatch, DspError> {
    let segments = compile_segments_with_tempo(lane, tempo)?;
    Ok(CompiledAutomationLanePatch {
        lane_id: lane.id,
        enabled: lane.enabled,
        segments,
    })
}

pub(super) fn compile_segments_with_tempo(
    lane: &AutomationLane,
    tempo: &TempoIntegrator,
) -> Result<Vec<CompiledAutomationSegment>, DspError> {
    let mut points: Vec<(u64, f64, AutomationCurve)> = Vec::with_capacity(lane.points.len());
    for pt in lane.points.values() {
        let frame = tempo.tick_to_sample(pt.tick, RoundingMode::Nearest)?.get();
        points.push((frame, pt.value.get(), pt.curve));
    }
    points.sort_by_key(|p| p.0);

    let mut deduped: Vec<(u64, f64, AutomationCurve)> = Vec::with_capacity(points.len());
    for pt in points {
        if let Some(last) = deduped.last_mut()
            && last.0 == pt.0
        {
            *last = pt;
        } else {
            deduped.push(pt);
        }
    }

    if deduped.is_empty() {
        return Ok(Vec::new());
    }
    if deduped.len() == 1 {
        let (frame, val, curve) = deduped[0];
        return Ok(vec![CompiledAutomationSegment {
            start_frame: frame,
            end_frame: frame,
            start_value: val,
            end_value: val,
            curve,
        }]);
    }

    let mut segments = Vec::with_capacity(deduped.len() - 1);
    for w in deduped.windows(2) {
        segments.push(CompiledAutomationSegment {
            start_frame: w[0].0,
            end_frame: w[1].0,
            start_value: w[0].1,
            end_value: w[1].1,
            curve: w[0].2,
        });
    }
    Ok(segments)
}

pub(super) fn compile_segments(
    lane: &AutomationLane,
    timebase: &Timebase,
    sample_rate: SampleRate,
) -> Result<Vec<CompiledAutomationSegment>, DspError> {
    if lane.points.is_empty() {
        return Ok(Vec::new());
    }
    let mut ordered = Vec::with_capacity(lane.points.len());
    for (&point_id, point) in &lane.points {
        let frame = timebase
            .tick_to_sample(point.tick, sample_rate, RoundingMode::Floor)?
            .get();
        ordered.push((frame, point_id.get(), point.value.get(), point.curve));
    }
    ordered.sort_by_key(|&(frame, id, _, _)| (frame, id));

    if ordered.len() == 1 {
        let (frame, _, value, curve) = ordered[0];
        return Ok(vec![CompiledAutomationSegment {
            start_frame: frame,
            end_frame: frame,
            start_value: value,
            end_value: value,
            curve,
        }]);
    }

    let mut segments = Vec::with_capacity(ordered.len() - 1);
    for pair in ordered.windows(2) {
        let (start_frame, _, start_value, curve) = pair[0];
        let (end_frame, _, end_value, _) = pair[1];
        segments.push(CompiledAutomationSegment {
            start_frame,
            end_frame,
            start_value,
            end_value,
            curve,
        });
    }
    Ok(segments)
}
