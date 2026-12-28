use std::collections::BTreeSet;

use unbound_daw_core::bus::{BusError, TransactionBus};
use unbound_daw_core::id::{AutomationPointId, ClipId, NoteId, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NodeRegistry;
use unbound_ui::theme::ThemeKind;

use crate::views::piano_roll_expr::copy::{
    COPY_STATUS_HUMANIZED, COPY_STATUS_LANE_RESET, COPY_STATUS_LEGATO_APPLIED,
    COPY_STATUS_NO_CHANGE, COPY_STATUS_RAMP_APPLIED, COPY_STATUS_REDONE, COPY_STATUS_SCALE_SNAPPED,
    COPY_STATUS_SCALED, COPY_STATUS_UNDONE,
};
use crate::views::piano_roll_expr::note_ops::{
    commit_apply_humanize, commit_apply_legato, commit_apply_scale_snap,
};
use crate::views::piano_roll_expr::ops::{
    collect_expression_nodes, commit_linear_ramp, commit_reset_expression_lane,
    commit_scale_expression_values,
};
use crate::views::piano_roll_expr::types::{
    EXPR_DEFAULT_LANE_HEIGHT_PX, EXPR_NARROW_VIEWPORT_WIDTH_PX, ExpressionEditTool,
    ExpressionLaneKind, ExpressionMarquee, ExpressionRampDraft, HumanizeConfig,
    PianoRollExprAction, ScaleGuideConfig,
};

#[derive(Debug, Clone, PartialEq)]
pub struct PianoRollExprState {
    pub active_lane: ExpressionLaneKind,
    pub active_tool: ExpressionEditTool,
    pub scale: ScaleGuideConfig,
    pub humanize: HumanizeConfig,
    pub selected_points: BTreeSet<AutomationPointId>,
    pub marquee: Option<ExpressionMarquee>,
    pub ramp_draft: Option<ExpressionRampDraft>,
    pub lane_height_px: f32,
    pub viewport_width: f32,
    pub scale_factor: f32,
    pub theme: ThemeKind,
    pub last_status: Option<String>,
}

impl Default for PianoRollExprState {
    fn default() -> Self {
        Self {
            active_lane: ExpressionLaneKind::Velocity,
            active_tool: ExpressionEditTool::Draw,
            scale: ScaleGuideConfig::default(),
            humanize: HumanizeConfig::default(),
            selected_points: BTreeSet::new(),
            marquee: None,
            ramp_draft: None,
            lane_height_px: EXPR_DEFAULT_LANE_HEIGHT_PX,
            viewport_width: 1280.0,
            scale_factor: 1.0,
            theme: ThemeKind::Dark,
            last_status: None,
        }
    }
}

impl PianoRollExprState {
    pub fn with_viewport(viewport_width: f32, scale_factor: f32, theme: ThemeKind) -> Self {
        Self {
            viewport_width,
            scale_factor,
            theme,
            ..Self::default()
        }
    }

    pub fn is_narrow_viewport(&self) -> bool {
        let w = if self.viewport_width.is_finite() && self.viewport_width > 0.0 {
            self.viewport_width
        } else {
            1280.0
        };
        let sf = if self.scale_factor.is_finite() && self.scale_factor > 0.0 {
            self.scale_factor
        } else {
            1.0
        };
        w < EXPR_NARROW_VIEWPORT_WIDTH_PX || (w / sf) < EXPR_NARROW_VIEWPORT_WIDTH_PX
    }

    pub fn select_in_marquee(
        &mut self,
        project: &Project,
        track_id: TrackId,
        clip_id: ClipId,
        selected_notes: &mut BTreeSet<NoteId>,
        marquee: ExpressionMarquee,
    ) -> usize {
        let clip = project
            .tracks
            .get(&track_id)
            .and_then(|t| t.clips.get(&clip_id));
        let nodes = collect_expression_nodes(
            project,
            track_id,
            clip,
            self.active_lane,
            selected_notes,
            &self.selected_points,
        );
        let lo_t = marquee.start_tick.min(marquee.end_tick);
        let hi_t = marquee.start_tick.max(marquee.end_tick);
        let lo_n = marquee.min_norm.min(marquee.max_norm).clamp(0.0, 1.0);
        let hi_n = marquee.min_norm.max(marquee.max_norm).clamp(0.0, 1.0);

        let mut matched = 0usize;
        if self.active_lane == ExpressionLaneKind::Velocity {
            selected_notes.clear();
            for node in nodes {
                if node.tick >= lo_t
                    && node.tick <= hi_t
                    && node.normalized >= lo_n
                    && node.normalized <= hi_n
                {
                    selected_notes.insert(NoteId::new(node.id_raw));
                    matched += 1;
                }
            }
        } else {
            self.selected_points.clear();
            for node in nodes {
                if node.tick >= lo_t
                    && node.tick <= hi_t
                    && node.normalized >= lo_n
                    && node.normalized <= hi_n
                {
                    self.selected_points
                        .insert(AutomationPointId::new(node.id_raw));
                    matched += 1;
                }
            }
        }
        self.marquee = None;
        matched
    }

    pub fn apply_ui_action(&mut self, action: &PianoRollExprAction) -> bool {
        match action {
            PianoRollExprAction::SelectLane(lane) => {
                if self.active_lane == *lane {
                    return false;
                }
                self.active_lane = *lane;
                self.selected_points.clear();
                self.marquee = None;
                self.ramp_draft = None;
                true
            }
            PianoRollExprAction::SelectTool(tool) => {
                if self.active_tool == *tool {
                    return false;
                }
                self.active_tool = *tool;
                self.marquee = None;
                true
            }
            PianoRollExprAction::ToggleScaleHighlight => {
                self.scale.highlight_enabled = !self.scale.highlight_enabled;
                true
            }
            PianoRollExprAction::ToggleScaleSnap => {
                self.scale.snap_enabled = !self.scale.snap_enabled;
                true
            }
            PianoRollExprAction::StepScaleRoot(delta) => {
                let next = (i16::from(self.scale.root_pitch_class) + i16::from(*delta))
                    .rem_euclid(12) as u8;
                if next == self.scale.root_pitch_class {
                    return false;
                }
                self.scale.root_pitch_class = next;
                true
            }
            PianoRollExprAction::CycleScaleKind => {
                self.scale.kind = self.scale.kind.next();
                true
            }
            PianoRollExprAction::AdjustHumanizeTiming(delta) => self.humanize.adjust_timing(*delta),
            PianoRollExprAction::AdjustHumanizeVelocity(delta) => {
                self.humanize.adjust_velocity(*delta)
            }
            _ => false,
        }
    }

    pub fn execute_action_on_bus(
        &mut self,
        bus: &mut TransactionBus,
        registry: &dyn NodeRegistry,
        track_id: TrackId,
        clip_id: ClipId,
        selected_notes: &BTreeSet<NoteId>,
        action: &PianoRollExprAction,
    ) -> Result<bool, BusError> {
        if self.apply_ui_action(action) {
            return Ok(true);
        }
        match action {
            PianoRollExprAction::ScaleSelectedValues(factor) => {
                let outcome = commit_scale_expression_values(
                    bus,
                    registry,
                    track_id,
                    clip_id,
                    self.active_lane,
                    selected_notes,
                    &self.selected_points,
                    *factor,
                )?;
                self.last_status = Some(if outcome.is_some() {
                    COPY_STATUS_SCALED.to_string()
                } else {
                    COPY_STATUS_NO_CHANGE.to_string()
                });
                Ok(outcome.is_some())
            }
            PianoRollExprAction::ApplyLinearRamp => {
                let project = bus.snapshot();
                let clip_dur = project
                    .tracks
                    .get(&track_id)
                    .and_then(|t| t.clips.get(&clip_id))
                    .map_or(1920, |c| c.duration.get());
                let draft = self.ramp_draft.take().unwrap_or(ExpressionRampDraft {
                    start_tick: 0,
                    end_tick: clip_dur,
                    start_value: self.active_lane.min_value(),
                    end_value: self.active_lane.max_value(),
                });
                let outcome = commit_linear_ramp(
                    bus,
                    registry,
                    track_id,
                    clip_id,
                    self.active_lane,
                    selected_notes,
                    &self.selected_points,
                    draft.start_tick,
                    draft.end_tick,
                    draft.start_value,
                    draft.end_value,
                )?;
                self.last_status = Some(if outcome.is_some() {
                    COPY_STATUS_RAMP_APPLIED.to_string()
                } else {
                    COPY_STATUS_NO_CHANGE.to_string()
                });
                Ok(outcome.is_some())
            }
            PianoRollExprAction::ResetActiveLane => {
                let outcome = commit_reset_expression_lane(
                    bus,
                    registry,
                    track_id,
                    clip_id,
                    self.active_lane,
                    selected_notes,
                    &self.selected_points,
                )?;
                if outcome.is_some() {
                    self.selected_points.clear();
                }
                self.last_status = Some(if outcome.is_some() {
                    COPY_STATUS_LANE_RESET.to_string()
                } else {
                    COPY_STATUS_NO_CHANGE.to_string()
                });
                Ok(outcome.is_some())
            }
            PianoRollExprAction::ApplyScaleSnap => {
                let outcome = commit_apply_scale_snap(
                    bus,
                    registry,
                    track_id,
                    clip_id,
                    selected_notes,
                    self.scale,
                )?;
                self.last_status = Some(if outcome.is_some() {
                    COPY_STATUS_SCALE_SNAPPED.to_string()
                } else {
                    COPY_STATUS_NO_CHANGE.to_string()
                });
                Ok(outcome.is_some())
            }
            PianoRollExprAction::ApplyLegato => {
                let outcome =
                    commit_apply_legato(bus, registry, track_id, clip_id, selected_notes)?;
                self.last_status = Some(if outcome.is_some() {
                    COPY_STATUS_LEGATO_APPLIED.to_string()
                } else {
                    COPY_STATUS_NO_CHANGE.to_string()
                });
                Ok(outcome.is_some())
            }
            PianoRollExprAction::ApplyHumanize => {
                let outcome = commit_apply_humanize(
                    bus,
                    registry,
                    track_id,
                    clip_id,
                    selected_notes,
                    self.humanize,
                )?;
                self.last_status = Some(if outcome.is_some() {
                    COPY_STATUS_HUMANIZED.to_string()
                } else {
                    COPY_STATUS_NO_CHANGE.to_string()
                });
                Ok(outcome.is_some())
            }
            PianoRollExprAction::Undo => {
                if !bus.can_undo() {
                    return Ok(false);
                }
                let _ = bus.undo()?;
                self.selected_points.clear();
                self.last_status = Some(COPY_STATUS_UNDONE.to_string());
                Ok(true)
            }
            PianoRollExprAction::Redo => {
                if !bus.can_redo() {
                    return Ok(false);
                }
                let _ = bus.redo()?;
                self.selected_points.clear();
                self.last_status = Some(COPY_STATUS_REDONE.to_string());
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}
