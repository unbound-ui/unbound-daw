use std::collections::BTreeMap;

use crate::rdp::thin_recorded_points;
use crate::types::{
    AutomationCurveShape, AutomationEvalInput, AutomationEvalOutput, AutomationEvalSource,
    AutomationFsmConfig, AutomationFsmError, AutomationLaneSnapshot, AutomationMode,
    AutomationPassCommit, AutomationPassState, AutomationRecordedPoint, AutomationTargetRef,
    AutomationWritePhase, SUBNORMAL_FLUSH_THRESHOLD, TrimCombineMode,
};

#[derive(Debug, Clone)]
pub struct AutomationLaneFsm {
    target: AutomationTargetRef,
    config: AutomationFsmConfig,
    mode: AutomationMode,
    armed: bool,
    transport_playing: bool,
    is_touched: bool,
    phase: AutomationWritePhase,
    pass_state: AutomationPassState,
    next_pass_id: u64,
    active_pass_id: Option<u64>,
    pass_mode: Option<AutomationMode>,
    pass_points: Vec<AutomationRecordedPoint>,
    last_raw_tick: Option<i64>,
    raw_point_count: usize,
    dropped_points: usize,
    last_output_value: f64,
    held_value: f64,
    return_start_value: f64,
    return_elapsed_ms: f64,
    trim_offset: f64,
}

impl AutomationLaneFsm {
    pub fn new(
        target: AutomationTargetRef,
        config: AutomationFsmConfig,
        initial_value: f64,
    ) -> Result<Self, AutomationFsmError> {
        config.validate()?;
        let safe_initial = config.sanitize_value(initial_value, config.min_value);
        Ok(Self {
            target,
            config,
            mode: AutomationMode::Read,
            armed: true,
            transport_playing: false,
            is_touched: false,
            phase: AutomationWritePhase::Idle,
            pass_state: AutomationPassState::Inactive,
            next_pass_id: 1,
            active_pass_id: None,
            pass_mode: None,
            pass_points: Vec::new(),
            last_raw_tick: None,
            raw_point_count: 0,
            dropped_points: 0,
            last_output_value: safe_initial,
            held_value: safe_initial,
            return_start_value: safe_initial,
            return_elapsed_ms: 0.0,
            trim_offset: 0.0,
        })
    }

    pub fn target(&self) -> &AutomationTargetRef {
        &self.target
    }

    pub fn mode(&self) -> AutomationMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: AutomationMode) {
        self.mode = mode;
        if !mode.allows_recording() {
            self.is_touched = false;
            self.phase = if self.transport_playing && mode == AutomationMode::Read {
                AutomationWritePhase::Following
            } else {
                AutomationWritePhase::Idle
            };
        } else if self.transport_playing && mode == AutomationMode::Write && self.armed {
            self.phase = AutomationWritePhase::Overwriting;
        }
    }

    pub fn armed(&self) -> bool {
        self.armed
    }

    pub fn set_armed(&mut self, armed: bool) {
        self.armed = armed;
    }

    pub fn phase(&self) -> AutomationWritePhase {
        self.phase
    }

    pub fn pass_state(&self) -> AutomationPassState {
        self.pass_state
    }

    pub fn trim_offset(&self) -> f64 {
        self.trim_offset
    }

    pub fn set_trim_offset(&mut self, offset: f64) {
        if offset.is_finite() {
            let span = self.config.span();
            self.trim_offset = flush_subnormal(offset).clamp(-span, span);
        }
    }

    pub fn on_transport_start(&mut self, start_tick: i64) {
        self.transport_playing = true;
        self.return_elapsed_ms = 0.0;
        if self.mode == AutomationMode::Write && self.armed {
            self.begin_pass(AutomationMode::Write);
            self.phase = AutomationWritePhase::Overwriting;
            let _ = self.record_point(
                start_tick,
                self.held_value,
                AutomationCurveShape::Linear,
                true,
            );
        } else if self.mode.follows_lane() {
            self.phase = AutomationWritePhase::Following;
        } else {
            self.phase = AutomationWritePhase::Idle;
        }
    }

    pub fn on_transport_stop(
        &mut self,
    ) -> Result<Option<AutomationPassCommit>, AutomationFsmError> {
        self.transport_playing = false;
        self.is_touched = false;
        self.return_elapsed_ms = 0.0;
        let commit = self.finish_pass_and_commit()?;
        if self.mode == AutomationMode::Write {
            self.mode = self.config.fallback_mode_after_write;
        }
        self.phase = AutomationWritePhase::Idle;
        Ok(commit)
    }

    pub fn on_loop_wrap(
        &mut self,
        wrap_tick: i64,
    ) -> Result<Option<AutomationPassCommit>, AutomationFsmError> {
        let commit = self.finish_pass_and_commit()?;
        self.last_raw_tick = None;
        if self.transport_playing && self.armed {
            if self.mode == AutomationMode::Write {
                self.begin_pass(AutomationMode::Write);
                self.phase = AutomationWritePhase::Overwriting;
                let _ = self.record_point(
                    wrap_tick,
                    self.held_value,
                    AutomationCurveShape::Linear,
                    true,
                );
            } else if self.is_touched && self.mode == AutomationMode::Touch {
                self.begin_pass(AutomationMode::Touch);
                self.phase = AutomationWritePhase::Touching;
            } else if matches!(self.phase, AutomationWritePhase::Latched)
                && self.mode == AutomationMode::Latch
            {
                self.begin_pass(AutomationMode::Latch);
                self.phase = AutomationWritePhase::Latched;
            } else {
                self.phase = AutomationWritePhase::Following;
            }
        }
        Ok(commit)
    }

    pub fn disengage_latch(&mut self) {
        if self.phase == AutomationWritePhase::Latched {
            self.phase = if self.transport_playing {
                AutomationWritePhase::Following
            } else {
                AutomationWritePhase::Idle
            };
        }
    }

    pub fn on_touch_down(&mut self, tick: i64, value: f64) -> Result<(), AutomationFsmError> {
        let safe_val = self.config.sanitize_value(value, self.last_output_value);
        self.is_touched = true;
        self.held_value = safe_val;
        self.return_elapsed_ms = 0.0;

        if !self.armed || !self.transport_playing {
            return Ok(());
        }

        match self.mode {
            AutomationMode::Off | AutomationMode::Read => Ok(()),
            AutomationMode::Write => {
                self.ensure_pass(AutomationMode::Write);
                self.phase = AutomationWritePhase::Overwriting;
                self.record_point(tick, safe_val, AutomationCurveShape::Linear, true)
            }
            AutomationMode::Touch => {
                self.ensure_pass(AutomationMode::Touch);
                self.phase = AutomationWritePhase::Touching;
                self.record_point(tick, safe_val, AutomationCurveShape::Linear, true)
            }
            AutomationMode::Latch => {
                self.ensure_pass(AutomationMode::Latch);
                self.phase = AutomationWritePhase::Latched;
                self.record_point(tick, safe_val, AutomationCurveShape::Linear, true)
            }
            AutomationMode::Trim => {
                self.ensure_pass(AutomationMode::Trim);
                self.phase = AutomationWritePhase::Touching;
                self.record_point(tick, self.trim_offset, AutomationCurveShape::Linear, true)
            }
        }
    }

    pub fn on_touch_up(&mut self, tick: i64) -> Result<(), AutomationFsmError> {
        self.is_touched = false;
        if !self.armed || !self.transport_playing {
            return Ok(());
        }

        match self.mode {
            AutomationMode::Touch | AutomationMode::Trim => {
                if self.phase == AutomationWritePhase::Touching {
                    let edge_val = if self.mode == AutomationMode::Trim {
                        self.trim_offset
                    } else {
                        self.held_value
                    };
                    self.record_point(tick, edge_val, AutomationCurveShape::Linear, true)?;
                    if self.config.touch_return_ms <= 0.0 {
                        self.phase = AutomationWritePhase::Following;
                    } else {
                        self.return_start_value = edge_val;
                        self.return_elapsed_ms = 0.0;
                        self.phase = AutomationWritePhase::Returning;
                    }
                }
                Ok(())
            }
            AutomationMode::Latch => {
                if self.phase == AutomationWritePhase::Latched {
                    self.record_point(tick, self.held_value, AutomationCurveShape::Linear, true)?;
                }
                Ok(())
            }
            AutomationMode::Write => {
                self.record_point(tick, self.held_value, AutomationCurveShape::Linear, true)
            }
            AutomationMode::Off | AutomationMode::Read => Ok(()),
        }
    }

    pub fn step_eval(
        &mut self,
        input: AutomationEvalInput,
        dt_ms: f64,
    ) -> Result<AutomationEvalOutput, AutomationFsmError> {
        let safe_dt = if dt_ms.is_finite() && dt_ms > 0.0 {
            dt_ms
        } else {
            0.0
        };
        let safe_static = self
            .config
            .sanitize_value(input.static_param_value, self.config.min_value);
        let safe_macro = input
            .macro_value
            .map(|v| self.config.sanitize_value(v, safe_static));
        let safe_lane = input
            .base_lane_value
            .map(|v| self.config.sanitize_value(v, safe_static));
        let safe_manual = input
            .manual_override_value
            .map(|v| self.config.sanitize_value(v, self.held_value));
        let safe_mod = if input.mod_offset.is_finite() {
            flush_subnormal(input.mod_offset)
        } else {
            0.0
        };

        let mut wrote_point = false;

        if let Some(manual_val) = safe_manual {
            let changed = (manual_val - self.held_value).abs() > self.config.epsilon;
            if changed {
                self.held_value = manual_val;
                if self.armed && self.transport_playing {
                    match self.mode {
                        AutomationMode::Latch => {
                            self.ensure_pass(AutomationMode::Latch);
                            self.phase = AutomationWritePhase::Latched;
                        }
                        AutomationMode::Touch if self.is_touched => {
                            self.ensure_pass(AutomationMode::Touch);
                            self.phase = AutomationWritePhase::Touching;
                        }
                        AutomationMode::Write => {
                            self.ensure_pass(AutomationMode::Write);
                            self.phase = AutomationWritePhase::Overwriting;
                        }
                        AutomationMode::Trim if self.is_touched => {
                            if let Some(lane_val) = safe_lane {
                                self.set_trim_offset(manual_val - lane_val);
                            }
                            self.ensure_pass(AutomationMode::Trim);
                            self.phase = AutomationWritePhase::Touching;
                        }
                        AutomationMode::Off
                        | AutomationMode::Read
                        | AutomationMode::Touch
                        | AutomationMode::Trim => {}
                    }
                }
            }
        }

        if self.phase == AutomationWritePhase::Returning {
            self.return_elapsed_ms += safe_dt;
            let duration = self.config.touch_return_ms.max(f64::EPSILON);
            if self.return_elapsed_ms >= duration {
                self.phase = if self.transport_playing {
                    AutomationWritePhase::Following
                } else {
                    AutomationWritePhase::Idle
                };
            }
        }

        let (base_value, source) =
            self.select_base_value(safe_lane, safe_macro, safe_static, safe_manual);

        if self.armed && self.transport_playing {
            match (self.mode, self.phase) {
                (AutomationMode::Write, AutomationWritePhase::Overwriting) => {
                    self.ensure_pass(AutomationMode::Write);
                    self.record_point(
                        input.tick,
                        self.held_value,
                        AutomationCurveShape::Linear,
                        false,
                    )?;
                    wrote_point = true;
                }
                (AutomationMode::Touch, AutomationWritePhase::Touching) => {
                    self.ensure_pass(AutomationMode::Touch);
                    self.record_point(
                        input.tick,
                        self.held_value,
                        AutomationCurveShape::Linear,
                        false,
                    )?;
                    wrote_point = true;
                }
                (AutomationMode::Touch, AutomationWritePhase::Returning) => {
                    self.ensure_pass(AutomationMode::Touch);
                    self.record_point(input.tick, base_value, AutomationCurveShape::Linear, false)?;
                    wrote_point = true;
                }
                (AutomationMode::Latch, AutomationWritePhase::Latched) => {
                    self.ensure_pass(AutomationMode::Latch);
                    self.record_point(
                        input.tick,
                        self.held_value,
                        AutomationCurveShape::Linear,
                        false,
                    )?;
                    wrote_point = true;
                }
                (AutomationMode::Trim, AutomationWritePhase::Touching) => {
                    self.ensure_pass(AutomationMode::Trim);
                    self.record_point(
                        input.tick,
                        self.trim_offset,
                        AutomationCurveShape::Linear,
                        false,
                    )?;
                    wrote_point = true;
                }
                _ => {}
            }
        }

        let combined = base_value + safe_mod;
        let final_value = self.config.sanitize_value(combined, base_value);
        self.last_output_value = final_value;

        Ok(AutomationEvalOutput {
            value: final_value,
            source,
            wrote_point,
            phase: self.phase,
        })
    }

    pub fn finish_pass_and_commit(
        &mut self,
    ) -> Result<Option<AutomationPassCommit>, AutomationFsmError> {
        let Some(pass_id) = self.active_pass_id.take() else {
            return Ok(None);
        };
        let mode = self.pass_mode.take().unwrap_or(self.mode);
        let raw_points = std::mem::take(&mut self.pass_points);
        let raw_count = self.raw_point_count;
        let dropped = self.dropped_points;
        self.raw_point_count = 0;
        self.dropped_points = 0;
        self.last_raw_tick = None;

        if raw_points.is_empty() {
            self.pass_state = AutomationPassState::Inactive;
            return Ok(None);
        }

        self.pass_state = AutomationPassState::ReadyToCommit;
        let tolerance = self.config.rdp_tolerance * self.config.span();
        let thinned = thin_recorded_points(&raw_points, tolerance);
        let start_tick = raw_points[0].tick;
        let end_tick = raw_points[raw_points.len() - 1].tick;
        let is_trim = mode == AutomationMode::Trim;
        let undo_label = format!(
            "自动化录制（{}）：轨道 {}",
            mode.label_zh(),
            self.target.lane_id
        );

        self.pass_state = AutomationPassState::Committed;
        Ok(Some(AutomationPassCommit {
            pass_id,
            lane_id: self.target.lane_id,
            mode,
            start_tick,
            end_tick,
            raw_point_count: raw_count,
            points: thinned,
            is_trim,
            dropped_points: dropped,
            undo_label,
        }))
    }

    pub fn abort_active_pass(&mut self) {
        self.active_pass_id = None;
        self.pass_mode = None;
        self.pass_points.clear();
        self.raw_point_count = 0;
        self.dropped_points = 0;
        self.last_raw_tick = None;
        self.pass_state = AutomationPassState::Aborted;
        self.is_touched = false;
        self.phase = if self.transport_playing && self.mode.follows_lane() {
            AutomationWritePhase::Following
        } else {
            AutomationWritePhase::Idle
        };
    }

    pub fn snapshot(&self) -> AutomationLaneSnapshot {
        let override_active = self.is_touched
            || matches!(
                self.phase,
                AutomationWritePhase::Touching
                    | AutomationWritePhase::Latched
                    | AutomationWritePhase::Overwriting
            );
        AutomationLaneSnapshot {
            lane_id: self.target.lane_id,
            target_key: self.target.target_key.clone(),
            mode: self.mode,
            armed: self.armed,
            override_active,
            phase: self.phase,
            pass_state: self.pass_state,
            active_pass_id: self.active_pass_id,
            last_output_value: self.last_output_value,
            trim_offset: self.trim_offset,
            dropped_points: self.dropped_points,
        }
    }

    fn select_base_value(
        &self,
        safe_lane: Option<f64>,
        safe_macro: Option<f64>,
        safe_static: f64,
        safe_manual: Option<f64>,
    ) -> (f64, AutomationEvalSource) {
        if self.phase == AutomationWritePhase::Returning {
            if let Some(lane_val) = safe_lane {
                let duration = self.config.touch_return_ms.max(f64::EPSILON);
                let ratio = (self.return_elapsed_ms / duration).clamp(0.0, 1.0);
                let target_val = if self.mode == AutomationMode::Trim {
                    self.apply_trim(lane_val, self.trim_offset)
                } else {
                    lane_val
                };
                let interpolated =
                    self.return_start_value + (target_val - self.return_start_value) * ratio;
                return (
                    self.config.sanitize_value(interpolated, lane_val),
                    AutomationEvalSource::ManualOverride,
                );
            }
        }

        if let Some(manual_val) = safe_manual {
            if self.is_touched
                || matches!(
                    self.phase,
                    AutomationWritePhase::Touching
                        | AutomationWritePhase::Latched
                        | AutomationWritePhase::Overwriting
                )
            {
                return (manual_val, AutomationEvalSource::ManualOverride);
            }
        }

        if matches!(
            self.phase,
            AutomationWritePhase::Latched | AutomationWritePhase::Overwriting
        ) {
            return (self.held_value, AutomationEvalSource::ManualOverride);
        }

        if self.mode == AutomationMode::Trim {
            if let Some(lane_val) = safe_lane {
                let trimmed = self.apply_trim(lane_val, self.trim_offset);
                return (
                    self.config.sanitize_value(trimmed, lane_val),
                    AutomationEvalSource::TrimmedLane,
                );
            }
        }

        if self.mode.follows_lane() {
            if let Some(lane_val) = safe_lane {
                return (lane_val, AutomationEvalSource::AutomationLane);
            }
        }

        if let Some(macro_val) = safe_macro {
            return (macro_val, AutomationEvalSource::Macro);
        }

        (safe_static, AutomationEvalSource::StaticParam)
    }

    fn apply_trim(&self, lane_val: f64, offset: f64) -> f64 {
        match self.config.trim_combine_mode {
            TrimCombineMode::Additive => lane_val + offset,
            TrimCombineMode::Multiplicative => lane_val * (1.0 + offset),
        }
    }

    fn ensure_pass(&mut self, mode: AutomationMode) {
        if self.active_pass_id.is_none() {
            self.begin_pass(mode);
        }
    }

    fn begin_pass(&mut self, mode: AutomationMode) {
        let pass_id = self.next_pass_id;
        self.next_pass_id = self.next_pass_id.saturating_add(1);
        self.active_pass_id = Some(pass_id);
        self.pass_mode = Some(mode);
        self.pass_points.clear();
        self.raw_point_count = 0;
        self.dropped_points = 0;
        self.last_raw_tick = None;
        self.pass_state = AutomationPassState::Recording;
    }

    fn record_point(
        &mut self,
        tick: i64,
        value: f64,
        curve: AutomationCurveShape,
        touch_edge: bool,
    ) -> Result<(), AutomationFsmError> {
        if let Some(prev_tick) = self.last_raw_tick {
            if tick < prev_tick {
                return Err(AutomationFsmError::TickOrderViolation {
                    prev: prev_tick,
                    next: tick,
                });
            }
        }

        let safe_val = flush_subnormal(value);
        if !safe_val.is_finite() {
            return Err(AutomationFsmError::NonFiniteInput);
        }

        if self.pass_points.len() >= self.config.max_pass_points {
            self.dropped_points = self.dropped_points.saturating_add(1);
            return Ok(());
        }

        self.pass_points.push(AutomationRecordedPoint {
            tick,
            value: safe_val,
            curve,
            touch_edge,
        });
        self.raw_point_count = self.raw_point_count.saturating_add(1);
        self.last_raw_tick = Some(tick);
        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
pub struct AutomationModeBank {
    lanes: BTreeMap<u64, AutomationLaneFsm>,
}

impl AutomationModeBank {
    pub fn new() -> Self {
        Self {
            lanes: BTreeMap::new(),
        }
    }

    pub fn insert_lane(&mut self, lane: AutomationLaneFsm) -> Result<(), AutomationFsmError> {
        let lane_id = lane.target().lane_id;
        if self.lanes.contains_key(&lane_id) {
            return Err(AutomationFsmError::DuplicateLane(lane_id));
        }
        self.lanes.insert(lane_id, lane);
        Ok(())
    }

    pub fn get(&self, lane_id: u64) -> Option<&AutomationLaneFsm> {
        self.lanes.get(&lane_id)
    }

    pub fn get_mut(&mut self, lane_id: u64) -> Option<&mut AutomationLaneFsm> {
        self.lanes.get_mut(&lane_id)
    }

    pub fn remove_lane(&mut self, lane_id: u64) -> Result<AutomationLaneFsm, AutomationFsmError> {
        self.lanes
            .remove(&lane_id)
            .ok_or(AutomationFsmError::LaneNotFound(lane_id))
    }

    pub fn lane_count(&self) -> usize {
        self.lanes.len()
    }

    pub fn set_all_mode(&mut self, mode: AutomationMode) {
        for lane in self.lanes.values_mut() {
            lane.set_mode(mode);
        }
    }

    pub fn disarm_all(&mut self) {
        for lane in self.lanes.values_mut() {
            lane.set_armed(false);
        }
    }

    pub fn on_transport_start(&mut self, start_tick: i64) {
        for lane in self.lanes.values_mut() {
            lane.on_transport_start(start_tick);
        }
    }

    pub fn on_transport_stop(&mut self) -> Result<Vec<AutomationPassCommit>, AutomationFsmError> {
        let mut commits = Vec::new();
        for lane in self.lanes.values_mut() {
            if let Some(commit) = lane.on_transport_stop()? {
                commits.push(commit);
            }
        }
        Ok(commits)
    }

    pub fn on_loop_wrap(
        &mut self,
        wrap_tick: i64,
    ) -> Result<Vec<AutomationPassCommit>, AutomationFsmError> {
        let mut commits = Vec::new();
        for lane in self.lanes.values_mut() {
            if let Some(commit) = lane.on_loop_wrap(wrap_tick)? {
                commits.push(commit);
            }
        }
        Ok(commits)
    }

    pub fn snapshots(&self) -> Vec<AutomationLaneSnapshot> {
        self.lanes
            .values()
            .map(AutomationLaneFsm::snapshot)
            .collect()
    }
}

fn flush_subnormal(value: f64) -> f64 {
    if value.abs() < SUBNORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        value
    }
}
