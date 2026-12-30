use serde::{Deserialize, Serialize};

use crate::automation::AutomationTarget;
use crate::id::AutomationLaneId;
use crate::timebase::{Tick, TickRange};

use super::curves::{ProCurveKind, evaluate_lane_at_tick};
use super::{AutomationProError, ProAutomationPoint, ValueBounds, sort_and_dedup_points};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ClipSpan {
    pub clip_id: u64,
    pub range: TickRange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FollowClipMode {
    #[default]
    Enabled,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum FollowClipEdit {
    Move {
        source: TickRange,
        target_start: Tick,
    },
    Copy {
        source: TickRange,
        target_start: Tick,
    },
    Delete {
        source: TickRange,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FollowClipResult {
    pub points: Vec<ProAutomationPoint>,
    pub moved_or_copied_count: usize,
    pub boundary_anchors_inserted: usize,
}

fn ensure_boundary_anchor(
    points: &[ProAutomationPoint],
    tick: Tick,
    bounds: ValueBounds,
) -> Option<ProAutomationPoint> {
    let value = evaluate_lane_at_tick(points, tick)?;
    Some(ProAutomationPoint {
        tick,
        value: bounds.clamp(value),
        curve: ProCurveKind::Linear,
    })
}

fn extract_span_with_anchors(
    points: &[ProAutomationPoint],
    range: TickRange,
    bounds: ValueBounds,
) -> (Vec<ProAutomationPoint>, usize) {
    let start = range.start().get();
    let end = range.end().get();
    let mut slice: Vec<ProAutomationPoint> = points
        .iter()
        .filter(|p| p.tick.get() >= start && p.tick.get() <= end)
        .cloned()
        .collect();
    let mut inserted = 0usize;

    let has_start = slice.iter().any(|p| p.tick.get() == start);
    if !has_start && let Some(anchor) = ensure_boundary_anchor(points, range.start(), bounds) {
        slice.push(anchor);
        inserted += 1;
    }
    let has_end = slice.iter().any(|p| p.tick.get() == end);
    if !has_end && let Some(anchor) = ensure_boundary_anchor(points, range.end(), bounds) {
        slice.push(anchor);
        inserted += 1;
    }
    sort_and_dedup_points(&mut slice, bounds);
    (slice, inserted)
}

pub fn apply_follow_clip_edit(
    points: &[ProAutomationPoint],
    edit: FollowClipEdit,
    mode: FollowClipMode,
    bounds: ValueBounds,
) -> Result<FollowClipResult, AutomationProError> {
    let mut base = points.to_vec();
    sort_and_dedup_points(&mut base, bounds);

    if mode == FollowClipMode::Disabled || base.is_empty() {
        return Ok(FollowClipResult {
            points: base,
            moved_or_copied_count: 0,
            boundary_anchors_inserted: 0,
        });
    }

    match edit {
        FollowClipEdit::Move {
            source,
            target_start,
        } => {
            let src_start = source.start().get();
            let src_end = source.end().get();
            let span_len = src_end - src_start;
            let dst_start = target_start.get();
            let dst_end = dst_start
                .checked_add(span_len)
                .ok_or(AutomationProError::TickOverflow)?;

            let (extracted, mut anchors) = extract_span_with_anchors(&base, source, bounds);
            let moved_count = extracted.len();

            let mut remaining: Vec<ProAutomationPoint> = base
                .iter()
                .filter(|p| {
                    let t = p.tick.get();
                    (t < src_start || t > src_end) && (t < dst_start || t > dst_end)
                })
                .cloned()
                .collect();

            if src_start > 0
                && let Some(pre) = ensure_boundary_anchor(&base, Tick::new(src_start - 1), bounds)
                && base.iter().any(|p| p.tick.get() < src_start)
            {
                remaining.push(pre);
                anchors += 1;
            }
            if let Some(post_tick) = src_end.checked_add(1)
                && base.iter().any(|p| p.tick.get() > src_end)
                && let Some(post) = ensure_boundary_anchor(&base, Tick::new(post_tick), bounds)
            {
                remaining.push(post);
                anchors += 1;
            }

            if dst_start > 0
                && base.iter().any(|p| p.tick.get() < dst_start)
                && let Some(pre_dst) =
                    ensure_boundary_anchor(&base, Tick::new(dst_start - 1), bounds)
            {
                remaining.push(pre_dst);
                anchors += 1;
            }
            if let Some(post_dst_tick) = dst_end.checked_add(1)
                && base.iter().any(|p| p.tick.get() > dst_end)
                && let Some(post_dst) =
                    ensure_boundary_anchor(&base, Tick::new(post_dst_tick), bounds)
            {
                remaining.push(post_dst);
                anchors += 1;
            }

            for mut pt in extracted {
                let offset = pt.tick.get() - src_start;
                pt.tick = Tick::new(dst_start + offset);
                remaining.push(pt);
            }

            sort_and_dedup_points(&mut remaining, bounds);
            Ok(FollowClipResult {
                points: remaining,
                moved_or_copied_count: moved_count,
                boundary_anchors_inserted: anchors,
            })
        }
        FollowClipEdit::Copy {
            source,
            target_start,
        } => {
            let src_start = source.start().get();
            let src_end = source.end().get();
            let span_len = src_end - src_start;
            let dst_start = target_start.get();
            let dst_end = dst_start
                .checked_add(span_len)
                .ok_or(AutomationProError::TickOverflow)?;

            let (extracted, mut anchors) = extract_span_with_anchors(&base, source, bounds);
            let copied_count = extracted.len();

            let mut result: Vec<ProAutomationPoint> = base
                .iter()
                .filter(|p| {
                    let t = p.tick.get();
                    t < dst_start || t > dst_end
                })
                .cloned()
                .collect();

            if dst_start > 0
                && base.iter().any(|p| p.tick.get() < dst_start)
                && let Some(pre_dst) =
                    ensure_boundary_anchor(&base, Tick::new(dst_start - 1), bounds)
            {
                result.push(pre_dst);
                anchors += 1;
            }
            if let Some(post_dst_tick) = dst_end.checked_add(1)
                && base.iter().any(|p| p.tick.get() > dst_end)
                && let Some(post_dst) =
                    ensure_boundary_anchor(&base, Tick::new(post_dst_tick), bounds)
            {
                result.push(post_dst);
                anchors += 1;
            }

            for mut pt in extracted {
                let offset = pt.tick.get() - src_start;
                pt.tick = Tick::new(dst_start + offset);
                result.push(pt);
            }

            sort_and_dedup_points(&mut result, bounds);
            Ok(FollowClipResult {
                points: result,
                moved_or_copied_count: copied_count,
                boundary_anchors_inserted: anchors,
            })
        }
        FollowClipEdit::Delete { source } => {
            let src_start = source.start().get();
            let src_end = source.end().get();
            let mut anchors = 0usize;

            let removed_count = base
                .iter()
                .filter(|p| p.tick.get() > src_start && p.tick.get() < src_end)
                .count();

            let mut result: Vec<ProAutomationPoint> = base
                .iter()
                .filter(|p| p.tick.get() < src_start || p.tick.get() > src_end)
                .cloned()
                .collect();

            if let Some(start_anchor) = ensure_boundary_anchor(&base, source.start(), bounds) {
                result.push(start_anchor);
                anchors += 1;
            }
            if let Some(end_anchor) = ensure_boundary_anchor(&base, source.end(), bounds) {
                result.push(end_anchor);
                anchors += 1;
            }

            sort_and_dedup_points(&mut result, bounds);
            Ok(FollowClipResult {
                points: result,
                moved_or_copied_count: removed_count,
                boundary_anchors_inserted: anchors,
            })
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MultiLaneSubtrack {
    pub lane_id: AutomationLaneId,
    pub target: AutomationTarget,
    pub display_name: String,
    pub color_index: u8,
    pub height_px: f32,
    pub visible: bool,
    pub follow_clip: FollowClipMode,
    pub bounds: ValueBounds,
    pub points: Vec<ProAutomationPoint>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct MultiLaneStack {
    pub expanded: bool,
    pub active_lane_id: Option<AutomationLaneId>,
    pub subtracks: Vec<MultiLaneSubtrack>,
}

impl MultiLaneStack {
    pub fn new(expanded: bool) -> Self {
        Self {
            expanded,
            active_lane_id: None,
            subtracks: Vec::new(),
        }
    }

    pub fn add_subtrack(
        &mut self,
        mut subtrack: MultiLaneSubtrack,
    ) -> Result<(), AutomationProError> {
        if self.subtracks.iter().any(|s| s.lane_id == subtrack.lane_id) {
            return Err(AutomationProError::DuplicateSublane(subtrack.lane_id));
        }
        sort_and_dedup_points(&mut subtrack.points, subtrack.bounds);
        if self.active_lane_id.is_none() {
            self.active_lane_id = Some(subtrack.lane_id);
        }
        self.subtracks.push(subtrack);
        Ok(())
    }

    pub fn remove_subtrack(
        &mut self,
        lane_id: AutomationLaneId,
    ) -> Result<MultiLaneSubtrack, AutomationProError> {
        let pos = self
            .subtracks
            .iter()
            .position(|s| s.lane_id == lane_id)
            .ok_or(AutomationProError::SublaneNotFound(lane_id))?;
        let removed = self.subtracks.remove(pos);
        if self.active_lane_id == Some(lane_id) {
            self.active_lane_id = self.subtracks.first().map(|s| s.lane_id);
        }
        Ok(removed)
    }

    pub fn toggle_visibility(
        &mut self,
        lane_id: AutomationLaneId,
    ) -> Result<bool, AutomationProError> {
        let lane = self
            .subtracks
            .iter_mut()
            .find(|s| s.lane_id == lane_id)
            .ok_or(AutomationProError::SublaneNotFound(lane_id))?;
        lane.visible = !lane.visible;
        Ok(lane.visible)
    }

    pub fn set_all_follow_clip(&mut self, mode: FollowClipMode) {
        for lane in &mut self.subtracks {
            lane.follow_clip = mode;
        }
    }

    pub fn visible_subtracks(&self) -> Vec<&MultiLaneSubtrack> {
        if !self.expanded {
            return self
                .active_lane_id
                .and_then(|id| self.subtracks.iter().find(|s| s.lane_id == id))
                .or_else(|| self.subtracks.first())
                .into_iter()
                .collect();
        }
        self.subtracks.iter().filter(|s| s.visible).collect()
    }

    pub fn active_subtrack(&self) -> Option<&MultiLaneSubtrack> {
        self.active_lane_id
            .and_then(|id| self.subtracks.iter().find(|s| s.lane_id == id))
            .or_else(|| self.subtracks.first())
    }

    pub fn active_subtrack_mut(&mut self) -> Option<&mut MultiLaneSubtrack> {
        let target_id = self
            .active_lane_id
            .or_else(|| self.subtracks.first().map(|s| s.lane_id))?;
        self.subtracks.iter_mut().find(|s| s.lane_id == target_id)
    }

    pub fn apply_follow_clip_to_all(
        &mut self,
        edit: FollowClipEdit,
    ) -> Result<usize, AutomationProError> {
        let mut total_affected = 0usize;
        for lane in &mut self.subtracks {
            let outcome =
                apply_follow_clip_edit(&lane.points, edit, lane.follow_clip, lane.bounds)?;
            total_affected += outcome.moved_or_copied_count;
            lane.points = outcome.points;
        }
        Ok(total_affected)
    }
}
