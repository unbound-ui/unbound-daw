use thiserror::Error;
use unbound_daw_core::automation_pro::{
    BezierControlPoints, ProCurveKind, ValueBounds, evaluate_pro_curve,
};

use crate::views::studio_theme::DawThemeId;

use super::copy::{
    COPY_DEFAULT_LANE_FILTER, COPY_DEFAULT_LANE_PAN, COPY_DEFAULT_LANE_SEND,
    COPY_DEFAULT_LANE_VOLUME, COPY_DEFAULT_TARGET_FILTER, COPY_DEFAULT_TARGET_PAN,
    COPY_DEFAULT_TARGET_SEND, COPY_DEFAULT_TARGET_VOLUME, COPY_ERR_INVALID_CURVE,
    COPY_ERR_INVALID_OFFSET, COPY_ERR_INVALID_RANGE, COPY_ERR_MAX_NODES, COPY_ERR_NODE_LOCKED,
    COPY_ERR_NODE_NOT_FOUND, COPY_ERR_NON_FINITE, COPY_STATUS_IDLE,
};

pub const MAX_DRAW2D_COMMANDS_BUDGET: usize = 1150;
pub const MAX_VISIBLE_LANES: usize = 8;
pub const MAX_VISIBLE_NODES: usize = 96;
pub const MAX_CURVE_SUBDIVISIONS: usize = 10;
pub const DEFAULT_TOUCH_RETURN_MS: u32 = 150;
pub const DEFAULT_TICKS_PER_BEAT: u64 = 960;
pub const DEFAULT_BEATS_PER_BAR: u64 = 4;
const SUBNORMAL_FLUSH_THRESHOLD: f64 = 1.0e-24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AutomationWriteMode {
    #[default]
    Read,
    Write,
    Touch,
    Latch,
    Trim,
}

impl AutomationWriteMode {
    pub const ALL: [Self; 5] = [
        Self::Read,
        Self::Write,
        Self::Touch,
        Self::Latch,
        Self::Trim,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum EnvelopeUiError {
    #[error("{COPY_ERR_NON_FINITE}")]
    NonFiniteValue,
    #[error("{COPY_ERR_NODE_NOT_FOUND}")]
    NodeNotFound,
    #[error("{COPY_ERR_NODE_LOCKED}")]
    NodeLocked,
    #[error("{COPY_ERR_INVALID_RANGE}")]
    InvalidRange,
    #[error("{COPY_ERR_MAX_NODES}")]
    MaxNodesExceeded,
    #[error("{COPY_ERR_INVALID_OFFSET}")]
    InvalidTrimOffset,
    #[error("{COPY_ERR_INVALID_CURVE}")]
    InvalidCurve,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeNode {
    pub id: u64,
    pub tick: u64,
    pub value: f64,
    pub curve: ProCurveKind,
    pub selected: bool,
    pub locked: bool,
    pub is_touch_recorded: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnvelopeLaneSummary {
    pub lane_id: u64,
    pub lane_name_zh: String,
    pub target_name_zh: String,
    pub enabled: bool,
    pub bounds: ValueBounds,
    pub point_count: usize,
    pub color_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EnvelopeSelectionRange {
    pub start_tick: u64,
    pub end_tick: u64,
    pub active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EnvelopeThinningMetrics {
    pub original_count: usize,
    pub simplified_count: usize,
    pub compression_ratio_pct: f64,
    pub max_vertical_error_pct: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnvelopeRenderStats {
    pub primitive_count: usize,
    pub budget_limit: usize,
    pub within_budget: bool,
    pub curve_segment_count: usize,
    pub node_count: usize,
    pub lane_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationEnvelopeViewModel {
    pub theme: DawThemeId,
    pub mode: AutomationWriteMode,
    pub is_touch_active: bool,
    pub is_recording_pass: bool,
    pub trim_offset_norm: f64,
    pub touch_return_ms: u32,
    pub playhead_tick: u64,
    pub visible_start_tick: u64,
    pub visible_end_tick: u64,
    pub ticks_per_beat: u64,
    pub beats_per_bar: u64,
    pub snap_enabled: bool,
    pub override_active: bool,
    pub active_lane_id: u64,
    pub next_node_id: u64,
    pub lanes: Vec<EnvelopeLaneSummary>,
    pub nodes: Vec<EnvelopeNode>,
    pub selection: EnvelopeSelectionRange,
    pub thinning_metrics: EnvelopeThinningMetrics,
    pub status_message_zh: String,
}

impl Default for AutomationEnvelopeViewModel {
    fn default() -> Self {
        Self::new_demo(DawThemeId::Dark)
    }
}

#[inline]
fn sanitize_unit_value(value: f64, bounds: ValueBounds) -> f64 {
    if !value.is_finite() {
        return bounds.min();
    }
    let clamped = bounds.clamp(value);
    if clamped.abs() < SUBNORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        clamped
    }
}

impl AutomationEnvelopeViewModel {
    #[must_use]
    pub fn new_demo(theme: DawThemeId) -> Self {
        let ticks_per_bar = DEFAULT_TICKS_PER_BEAT * DEFAULT_BEATS_PER_BAR;
        let nodes = vec![
            EnvelopeNode {
                id: 1,
                tick: 0,
                value: 0.25,
                curve: ProCurveKind::Linear,
                selected: false,
                locked: true,
                is_touch_recorded: false,
            },
            EnvelopeNode {
                id: 2,
                tick: ticks_per_bar,
                value: 0.72,
                curve: ProCurveKind::SCurve { steepness: 0.45 },
                selected: false,
                locked: false,
                is_touch_recorded: true,
            },
            EnvelopeNode {
                id: 3,
                tick: ticks_per_bar * 2,
                value: 0.88,
                curve: ProCurveKind::CubicBezier(BezierControlPoints::EASE_IN_OUT),
                selected: true,
                locked: false,
                is_touch_recorded: true,
            },
            EnvelopeNode {
                id: 4,
                tick: ticks_per_bar * 3,
                value: 0.42,
                curve: ProCurveKind::Exponential { tension: 0.35 },
                selected: false,
                locked: false,
                is_touch_recorded: false,
            },
            EnvelopeNode {
                id: 5,
                tick: ticks_per_bar * 4,
                value: 0.65,
                curve: ProCurveKind::Step,
                selected: false,
                locked: false,
                is_touch_recorded: false,
            },
        ];

        let lanes = vec![
            EnvelopeLaneSummary {
                lane_id: 1,
                lane_name_zh: COPY_DEFAULT_LANE_VOLUME.to_string(),
                target_name_zh: COPY_DEFAULT_TARGET_VOLUME.to_string(),
                enabled: true,
                bounds: ValueBounds::NORMALIZED,
                point_count: nodes.len(),
                color_index: 0,
            },
            EnvelopeLaneSummary {
                lane_id: 2,
                lane_name_zh: COPY_DEFAULT_LANE_PAN.to_string(),
                target_name_zh: COPY_DEFAULT_TARGET_PAN.to_string(),
                enabled: true,
                bounds: ValueBounds::NORMALIZED,
                point_count: 4,
                color_index: 2,
            },
            EnvelopeLaneSummary {
                lane_id: 3,
                lane_name_zh: COPY_DEFAULT_LANE_FILTER.to_string(),
                target_name_zh: COPY_DEFAULT_TARGET_FILTER.to_string(),
                enabled: true,
                bounds: ValueBounds::NORMALIZED,
                point_count: 6,
                color_index: 3,
            },
            EnvelopeLaneSummary {
                lane_id: 4,
                lane_name_zh: COPY_DEFAULT_LANE_SEND.to_string(),
                target_name_zh: COPY_DEFAULT_TARGET_SEND.to_string(),
                enabled: false,
                bounds: ValueBounds::NORMALIZED,
                point_count: 2,
                color_index: 5,
            },
        ];

        Self {
            theme,
            mode: AutomationWriteMode::Touch,
            is_touch_active: false,
            is_recording_pass: false,
            trim_offset_norm: 0.0,
            touch_return_ms: DEFAULT_TOUCH_RETURN_MS,
            playhead_tick: ticks_per_bar + DEFAULT_TICKS_PER_BEAT * 2,
            visible_start_tick: 0,
            visible_end_tick: ticks_per_bar * 4,
            ticks_per_beat: DEFAULT_TICKS_PER_BEAT,
            beats_per_bar: DEFAULT_BEATS_PER_BAR,
            snap_enabled: true,
            override_active: false,
            active_lane_id: 1,
            next_node_id: 6,
            lanes,
            nodes,
            selection: EnvelopeSelectionRange {
                start_tick: ticks_per_bar,
                end_tick: ticks_per_bar * 2 + DEFAULT_TICKS_PER_BEAT * 2,
                active: true,
            },
            thinning_metrics: EnvelopeThinningMetrics {
                original_count: 240,
                simplified_count: 42,
                compression_ratio_pct: 82.5,
                max_vertical_error_pct: 0.65,
            },
            status_message_zh: COPY_STATUS_IDLE.to_string(),
        }
    }

    pub fn set_theme(&mut self, theme: DawThemeId) {
        self.theme = theme;
    }

    pub fn set_mode(&mut self, mode: AutomationWriteMode) {
        self.mode = mode;
        if mode == AutomationWriteMode::Read {
            self.is_recording_pass = false;
        }
    }

    pub fn set_touch_active(&mut self, active: bool) {
        self.is_touch_active = active;
        self.override_active = active && self.mode != AutomationWriteMode::Read;
        if active
            && matches!(
                self.mode,
                AutomationWriteMode::Write
                    | AutomationWriteMode::Touch
                    | AutomationWriteMode::Latch
            )
        {
            self.is_recording_pass = true;
        } else if !active && self.mode == AutomationWriteMode::Touch {
            self.is_recording_pass = false;
        }
    }

    pub fn set_trim_offset(&mut self, offset: f64) -> Result<(), EnvelopeUiError> {
        if !offset.is_finite() {
            return Err(EnvelopeUiError::NonFiniteValue);
        }
        if !(-1.0..=1.0).contains(&offset) {
            return Err(EnvelopeUiError::InvalidTrimOffset);
        }
        self.trim_offset_norm = if offset.abs() < SUBNORMAL_FLUSH_THRESHOLD {
            0.0
        } else {
            offset
        };
        Ok(())
    }

    pub fn set_selection_range(
        &mut self,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<(), EnvelopeUiError> {
        if start_tick > end_tick {
            return Err(EnvelopeUiError::InvalidRange);
        }
        self.selection = EnvelopeSelectionRange {
            start_tick,
            end_tick,
            active: end_tick > start_tick,
        };
        Ok(())
    }

    pub fn clear_selection_range(&mut self) {
        self.selection.active = false;
    }

    #[must_use]
    pub fn active_lane(&self) -> Option<&EnvelopeLaneSummary> {
        self.lanes
            .iter()
            .find(|lane| lane.lane_id == self.active_lane_id)
            .or_else(|| self.lanes.first())
    }

    #[must_use]
    pub fn active_bounds(&self) -> ValueBounds {
        self.active_lane()
            .map_or(ValueBounds::NORMALIZED, |lane| lane.bounds)
    }

    #[must_use]
    pub fn selected_node(&self) -> Option<&EnvelopeNode> {
        self.nodes.iter().find(|node| node.selected)
    }

    pub fn add_node(
        &mut self,
        tick: u64,
        value: f64,
        curve: ProCurveKind,
    ) -> Result<u64, EnvelopeUiError> {
        if !value.is_finite() {
            return Err(EnvelopeUiError::NonFiniteValue);
        }
        if curve.validate().is_err() {
            return Err(EnvelopeUiError::InvalidCurve);
        }
        if self.nodes.len() >= MAX_VISIBLE_NODES {
            return Err(EnvelopeUiError::MaxNodesExceeded);
        }
        let bounds = self.active_bounds();
        let clamped_value = sanitize_unit_value(value, bounds);
        let id = self.next_node_id;
        self.next_node_id = self.next_node_id.saturating_add(1);
        for node in &mut self.nodes {
            node.selected = false;
        }
        self.nodes.push(EnvelopeNode {
            id,
            tick,
            value: clamped_value,
            curve,
            selected: true,
            locked: false,
            is_touch_recorded: self.is_recording_pass,
        });
        self.nodes.sort_by_key(|node| (node.tick, node.id));
        self.sync_active_lane_count();
        Ok(id)
    }

    pub fn update_node_value(&mut self, id: u64, value: f64) -> Result<(), EnvelopeUiError> {
        if !value.is_finite() {
            return Err(EnvelopeUiError::NonFiniteValue);
        }
        let bounds = self.active_bounds();
        let node = self
            .nodes
            .iter_mut()
            .find(|item| item.id == id)
            .ok_or(EnvelopeUiError::NodeNotFound)?;
        if node.locked {
            return Err(EnvelopeUiError::NodeLocked);
        }
        node.value = sanitize_unit_value(value, bounds);
        Ok(())
    }

    pub fn update_node_curve(
        &mut self,
        id: u64,
        curve: ProCurveKind,
    ) -> Result<(), EnvelopeUiError> {
        if curve.validate().is_err() {
            return Err(EnvelopeUiError::InvalidCurve);
        }
        let node = self
            .nodes
            .iter_mut()
            .find(|item| item.id == id)
            .ok_or(EnvelopeUiError::NodeNotFound)?;
        if node.locked {
            return Err(EnvelopeUiError::NodeLocked);
        }
        node.curve = curve;
        Ok(())
    }

    pub fn remove_node(&mut self, id: u64) -> Result<(), EnvelopeUiError> {
        let index = self
            .nodes
            .iter()
            .position(|item| item.id == id)
            .ok_or(EnvelopeUiError::NodeNotFound)?;
        if self.nodes[index].locked {
            return Err(EnvelopeUiError::NodeLocked);
        }
        self.nodes.remove(index);
        self.sync_active_lane_count();
        Ok(())
    }

    pub fn select_node(&mut self, id: u64, exclusive: bool) -> Result<(), EnvelopeUiError> {
        if !self.nodes.iter().any(|item| item.id == id) {
            return Err(EnvelopeUiError::NodeNotFound);
        }
        for node in &mut self.nodes {
            if node.id == id {
                node.selected = true;
            } else if exclusive {
                node.selected = false;
            }
        }
        Ok(())
    }

    #[must_use]
    pub fn evaluate_at_tick(&self, tick: u64) -> f64 {
        let bounds = self.active_bounds();
        if self.nodes.is_empty() {
            return bounds.min();
        }
        let base = if tick <= self.nodes[0].tick {
            self.nodes[0].value
        } else if let Some(last) = self.nodes.last()
            && tick >= last.tick
        {
            last.value
        } else {
            let idx = self.nodes.partition_point(|node| node.tick <= tick);
            let left = &self.nodes[idx.saturating_sub(1)];
            let right = &self.nodes[idx];
            if left.tick == tick {
                left.value
            } else {
                let span = right.tick.saturating_sub(left.tick);
                if span == 0 {
                    right.value
                } else {
                    let progress = (tick.saturating_sub(left.tick)) as f64 / span as f64;
                    evaluate_pro_curve(left.value, right.value, progress, left.curve)
                }
            }
        };
        let with_trim = if self.mode == AutomationWriteMode::Trim {
            base + self.trim_offset_norm * bounds.span()
        } else {
            base
        };
        sanitize_unit_value(with_trim, bounds)
    }

    fn sync_active_lane_count(&mut self) {
        let count = self.nodes.len();
        if let Some(lane) = self
            .lanes
            .iter_mut()
            .find(|lane| lane.lane_id == self.active_lane_id)
        {
            lane.point_count = count;
        }
    }

    #[must_use]
    pub const fn budget_limit() -> usize {
        MAX_DRAW2D_COMMANDS_BUDGET
    }
}
