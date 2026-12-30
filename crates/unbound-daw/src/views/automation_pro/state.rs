use unbound_app::prelude::{AppRuntime, Application};
use unbound_daw_core::automation::AutomationTarget;
use unbound_daw_core::automation_pro::{
    AutomationProError, BeatDivision, BezierControlPoints, FollowClipMode, LfoStampConfig,
    MultiLaneStack, MultiLaneSubtrack, ProAutomationPoint, ProCurveKind, RangeTransformOp,
    RhythmModifier, StampFadeEnvelope, StampWaveform, ThinningConfig, ThinningReport,
    TransformPreview, ValueBounds, preview_range_transform, stamp_into_lane, thin_freehand_stroke,
};
use unbound_daw_core::id::{AutomationLaneId, PatchNodeId, SendId, TrackId};
use unbound_daw_core::patch::ParamKey;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, PPQ, Tick, TickRange, TimeSignature};
use unbound_ui::theme::ThemeKind;

use crate::views::automation_pro::copy::{
    COPY_DEFAULT_LANE_CUTOFF, COPY_DEFAULT_LANE_SEND, COPY_DEFAULT_LANE_VOLUME,
    COPY_HINT_DOUBLE_CLICK_RESET, COPY_STATUS_DEPTH_RESET, COPY_STATUS_FOLLOW_OFF,
    COPY_STATUS_FOLLOW_ON, COPY_STATUS_INVALID_PARAM, COPY_STATUS_NO_ACTIVE_LANE,
    COPY_STATUS_PREVIEW_ACTIVE, COPY_STATUS_PREVIEW_CANCELLED, COPY_STATUS_PREVIEW_COMMITTED,
    COPY_STATUS_READY, COPY_STATUS_STAMP_APPLIED, COPY_STATUS_STROKE_THINNED,
    COPY_STATUS_TOLERANCE_RESET,
};
use crate::views::automation_pro::types::{
    AutomationDrawTool, AutomationProAction, AutomationProNavKey,
};
use crate::views::design_system::{HoverTooltipController, HoverTooltipDesc};

pub const DEFAULT_STAMP_DEPTH: f64 = 0.8;
pub const DEFAULT_THINNING_TOLERANCE: f64 = 0.012;

#[derive(Debug, Clone)]
pub struct AutomationProWorkbenchState {
    pub theme: ThemeKind,
    pub active_tool: AutomationDrawTool,
    pub thinning_tolerance: f64,
    pub last_thinning_report: Option<ThinningReport>,
    pub stamp_waveform: StampWaveform,
    pub stamp_division: BeatDivision,
    pub stamp_rhythm: RhythmModifier,
    pub stamp_phase_turns: f64,
    pub stamp_depth: f64,
    pub stamp_center_offset: f64,
    pub stamp_fade: StampFadeEnvelope,
    pub bpm_milli: BpmMilli,
    pub time_signature: TimeSignature,
    pub selection_range: TickRange,
    pub active_transform_op: Option<RangeTransformOp>,
    pub transform_preview: Option<TransformPreview>,
    pub follow_clip_mode: FollowClipMode,
    pub sublanes: MultiLaneStack,
    pub visible_start_tick: u64,
    pub visible_end_tick: u64,
    pub status_message: String,
    pub tooltip: HoverTooltipController,
}

impl Default for AutomationProWorkbenchState {
    fn default() -> Self {
        Self::new(ThemeKind::Dark)
    }
}

impl AutomationProWorkbenchState {
    pub fn new(theme: ThemeKind) -> Self {
        let bpm_milli = BpmMilli::new(128_000)
            .unwrap_or_else(|_| BpmMilli::new(120_000).unwrap_or_else(|_| unreachable!()));
        let time_signature =
            TimeSignature::new(4, BeatUnit::Quarter).unwrap_or_else(|_| unreachable!());
        let selection_range =
            TickRange::new(Tick::new(0), Tick::new(PPQ * 4 * 2)).unwrap_or_else(|_| unreachable!());

        Self {
            theme,
            active_tool: AutomationDrawTool::WaveStamp,
            thinning_tolerance: 0.012,
            last_thinning_report: None,
            stamp_waveform: StampWaveform::SidechainPump,
            stamp_division: BeatDivision::Quarter,
            stamp_rhythm: RhythmModifier::Straight,
            stamp_phase_turns: 0.0,
            stamp_depth: 0.8,
            stamp_center_offset: 0.5,
            stamp_fade: StampFadeEnvelope::NONE,
            bpm_milli,
            time_signature,
            selection_range,
            active_transform_op: None,
            transform_preview: None,
            follow_clip_mode: FollowClipMode::Enabled,
            sublanes: default_demo_sublanes(),
            visible_start_tick: 0,
            visible_end_tick: PPQ * 4 * 4,
            status_message: COPY_STATUS_READY.to_string(),
            tooltip: HoverTooltipController::new(),
        }
    }

    pub fn build_stamp_config(&self, bounds: ValueBounds) -> LfoStampConfig {
        let center = bounds.denormalize(self.stamp_center_offset);
        LfoStampConfig {
            waveform: self.stamp_waveform,
            range: self.selection_range,
            bpm_milli: self.bpm_milli,
            time_signature: self.time_signature,
            division: self.stamp_division,
            rhythm: self.stamp_rhythm,
            phase_turns: self.stamp_phase_turns,
            depth: self.stamp_depth,
            center_offset: center,
            fade: self.stamp_fade,
            bounds,
            subdivisions_per_cycle: 16,
        }
    }

    pub fn apply_action(&mut self, action: AutomationProAction) -> Result<(), AutomationProError> {
        match action {
            AutomationProAction::SelectTool(tool) => {
                self.active_tool = tool;
                if tool != AutomationDrawTool::RangeTransform {
                    self.transform_preview = None;
                    self.active_transform_op = None;
                }
                Ok(())
            }
            AutomationProAction::SetThinningTolerance(tol) => {
                if !tol.is_finite() || !(0.001..=0.2).contains(&tol) {
                    self.status_message = COPY_STATUS_INVALID_PARAM.to_string();
                    return Err(AutomationProError::OutOfRange {
                        field: "tolerance",
                        value: tol,
                        min: 0.001,
                        max: 0.2,
                    });
                }
                self.thinning_tolerance = tol;
                Ok(())
            }
            AutomationProAction::AdjustThinningTolerance(delta) => {
                self.thinning_tolerance = (self.thinning_tolerance + delta).clamp(0.002, 0.15);
                Ok(())
            }
            AutomationProAction::ApplyFreehandStroke(samples) => {
                let Some(lane) = self.sublanes.active_subtrack_mut() else {
                    self.status_message = COPY_STATUS_NO_ACTIVE_LANE.to_string();
                    return Err(AutomationProError::EmptyPoints);
                };
                let tol = self.thinning_tolerance * lane.bounds.span();
                let cfg = ThinningConfig::new(tol, 0, lane.bounds)?;
                let report = thin_freehand_stroke(&samples, cfg)?;
                lane.points = report.points.clone();
                self.last_thinning_report = Some(report);
                self.transform_preview = None;
                self.active_transform_op = None;
                self.status_message = COPY_STATUS_STROKE_THINNED.to_string();
                Ok(())
            }
            AutomationProAction::SelectWaveform(wf) => {
                self.stamp_waveform = wf;
                self.active_tool = AutomationDrawTool::WaveStamp;
                Ok(())
            }
            AutomationProAction::SelectDivision(div) => {
                self.stamp_division = div;
                Ok(())
            }
            AutomationProAction::SelectRhythm(rhythm) => {
                self.stamp_rhythm = rhythm;
                Ok(())
            }
            AutomationProAction::AdjustStampDepth(delta) => {
                self.stamp_depth = (self.stamp_depth + delta).clamp(0.05, 1.0);
                Ok(())
            }
            AutomationProAction::SetStampPhase(phase) => {
                if !phase.is_finite() || !(0.0..=1.0).contains(&phase) {
                    self.status_message = COPY_STATUS_INVALID_PARAM.to_string();
                    return Err(AutomationProError::OutOfRange {
                        field: "phase_turns",
                        value: phase,
                        min: 0.0,
                        max: 1.0,
                    });
                }
                self.stamp_phase_turns = phase;
                Ok(())
            }
            AutomationProAction::SetStampFade { fade_in, fade_out } => {
                let env = StampFadeEnvelope::new(fade_in, fade_out)?;
                self.stamp_fade = env;
                Ok(())
            }
            AutomationProAction::ApplyWaveStamp => {
                let bounds = match self.sublanes.active_subtrack() {
                    Some(lane) => lane.bounds,
                    None => {
                        self.status_message = COPY_STATUS_NO_ACTIVE_LANE.to_string();
                        return Err(AutomationProError::EmptyPoints);
                    }
                };
                let cfg = self.build_stamp_config(bounds);
                if let Some(lane) = self.sublanes.active_subtrack_mut() {
                    lane.points = stamp_into_lane(&lane.points, &cfg)?;
                    self.transform_preview = None;
                    self.active_transform_op = None;
                    self.status_message = COPY_STATUS_STAMP_APPLIED.to_string();
                }
                Ok(())
            }
            AutomationProAction::SetSelectionRange(range) => {
                self.selection_range = range;
                if let Some(op) = self.active_transform_op {
                    return self.apply_action(AutomationProAction::PreviewTransform(op));
                }
                Ok(())
            }
            AutomationProAction::PreviewTransform(op) => {
                let Some(lane) = self.sublanes.active_subtrack() else {
                    self.status_message = COPY_STATUS_NO_ACTIVE_LANE.to_string();
                    return Err(AutomationProError::EmptyPoints);
                };
                let preview =
                    preview_range_transform(&lane.points, self.selection_range, op, lane.bounds)?;
                self.active_tool = AutomationDrawTool::RangeTransform;
                self.active_transform_op = Some(op);
                self.transform_preview = Some(preview);
                self.status_message = COPY_STATUS_PREVIEW_ACTIVE.to_string();
                Ok(())
            }
            AutomationProAction::CommitTransformPreview => {
                if let Some(preview) = self.transform_preview.take() {
                    if let Some(lane) = self.sublanes.active_subtrack_mut() {
                        lane.points = preview.transformed;
                    }
                    self.active_transform_op = None;
                    self.status_message = COPY_STATUS_PREVIEW_COMMITTED.to_string();
                }
                Ok(())
            }
            AutomationProAction::CancelTransformPreview => {
                self.transform_preview = None;
                self.active_transform_op = None;
                self.status_message = COPY_STATUS_PREVIEW_CANCELLED.to_string();
                Ok(())
            }
            AutomationProAction::ToggleFollowClip => {
                self.follow_clip_mode = match self.follow_clip_mode {
                    FollowClipMode::Enabled => {
                        self.status_message = COPY_STATUS_FOLLOW_OFF.to_string();
                        FollowClipMode::Disabled
                    }
                    FollowClipMode::Disabled => {
                        self.status_message = COPY_STATUS_FOLLOW_ON.to_string();
                        FollowClipMode::Enabled
                    }
                };
                self.sublanes.set_all_follow_clip(self.follow_clip_mode);
                Ok(())
            }
            AutomationProAction::ApplyFollowClip(edit) => {
                self.sublanes.apply_follow_clip_to_all(edit)?;
                self.transform_preview = None;
                self.active_transform_op = None;
                Ok(())
            }
            AutomationProAction::ToggleSublaneStackExpanded => {
                self.sublanes.expanded = !self.sublanes.expanded;
                Ok(())
            }
            AutomationProAction::SelectActiveSublane(lane_id) => {
                self.sublanes.active_lane_id = Some(lane_id);
                self.transform_preview = None;
                self.active_transform_op = None;
                Ok(())
            }
            AutomationProAction::ToggleSublaneVisibility(lane_id) => {
                self.sublanes.toggle_visibility(lane_id)?;
                Ok(())
            }
            AutomationProAction::HandleNavKey(key) => self.handle_nav_key(key),
            AutomationProAction::SetTheme(theme) => {
                self.theme = theme;
                Ok(())
            }
            AutomationProAction::ResetStampDepth => {
                self.stamp_depth = DEFAULT_STAMP_DEPTH;
                self.tooltip
                    .on_value_changed(format!("{:.0}%", self.stamp_depth * 100.0));
                self.status_message = COPY_STATUS_DEPTH_RESET.to_string();
                Ok(())
            }
            AutomationProAction::ResetThinningTolerance => {
                self.thinning_tolerance = DEFAULT_THINNING_TOLERANCE;
                self.tooltip
                    .on_value_changed(format!("{:.1}%", self.thinning_tolerance * 100.0));
                self.status_message = COPY_STATUS_TOLERANCE_RESET.to_string();
                Ok(())
            }
            AutomationProAction::HoverControl {
                target_key,
                param_name,
                formatted_value,
                gesture_hint,
            } => {
                let hint = gesture_hint.unwrap_or_else(|| COPY_HINT_DOUBLE_CLICK_RESET.to_string());
                self.tooltip.on_pointer_enter(
                    target_key,
                    HoverTooltipDesc::new(param_name, formatted_value).with_gesture_hint(hint),
                );
                Ok(())
            }
            AutomationProAction::TickTooltip(delta_ms) => {
                self.tooltip.tick(delta_ms);
                Ok(())
            }
            AutomationProAction::ClearHover => {
                self.tooltip.on_pointer_leave();
                Ok(())
            }
        }
    }

    fn handle_nav_key(&mut self, key: AutomationProNavKey) -> Result<(), AutomationProError> {
        match key {
            AutomationProNavKey::NextTool => {
                let idx = AutomationDrawTool::ALL
                    .iter()
                    .position(|&t| t == self.active_tool)
                    .unwrap_or(0);
                let next = AutomationDrawTool::ALL[(idx + 1) % AutomationDrawTool::ALL.len()];
                self.apply_action(AutomationProAction::SelectTool(next))
            }
            AutomationProNavKey::PrevTool => {
                let idx = AutomationDrawTool::ALL
                    .iter()
                    .position(|&t| t == self.active_tool)
                    .unwrap_or(0);
                let prev = AutomationDrawTool::ALL
                    [(idx + AutomationDrawTool::ALL.len() - 1) % AutomationDrawTool::ALL.len()];
                self.apply_action(AutomationProAction::SelectTool(prev))
            }
            AutomationProNavKey::NudgeUp => self.apply_action(
                AutomationProAction::PreviewTransform(RangeTransformOp::Trim { delta_value: 0.05 }),
            ),
            AutomationProNavKey::NudgeDown => {
                self.apply_action(AutomationProAction::PreviewTransform(
                    RangeTransformOp::Trim { delta_value: -0.05 },
                ))
            }
            AutomationProNavKey::CommitPreview => {
                self.apply_action(AutomationProAction::CommitTransformPreview)
            }
            AutomationProNavKey::CancelPreview => {
                self.apply_action(AutomationProAction::CancelTransformPreview)
            }
            AutomationProNavKey::ToggleFollowClip => {
                self.apply_action(AutomationProAction::ToggleFollowClip)
            }
        }
    }
}

pub fn apply_automation_pro_action<A: Application>(
    state: &mut AutomationProWorkbenchState,
    runtime: &mut AppRuntime<A>,
    action: AutomationProAction,
) -> bool {
    let theme_change = match &action {
        AutomationProAction::SetTheme(theme) => Some(*theme),
        _ => None,
    };
    let ok = state.apply_action(action).is_ok();
    if let Some(theme) = theme_change {
        runtime.set_theme(theme);
    }
    ok
}

pub fn default_demo_sublanes() -> MultiLaneStack {
    let mut stack = MultiLaneStack::new(true);
    let track_id = TrackId::new(1);
    let cutoff_key = ParamKey::new("cutoff").unwrap_or_else(|_| unreachable!());

    let _ = stack.add_subtrack(MultiLaneSubtrack {
        lane_id: AutomationLaneId::new(1),
        target: AutomationTarget::TrackNodeParam {
            track_id,
            node_id: PatchNodeId::new(1),
            param_key: cutoff_key,
        },
        display_name: COPY_DEFAULT_LANE_CUTOFF.to_string(),
        color_index: 0,
        height_px: 88.0,
        visible: true,
        follow_clip: FollowClipMode::Enabled,
        bounds: ValueBounds::NORMALIZED,
        points: vec![
            ProAutomationPoint {
                tick: Tick::new(0),
                value: 0.22,
                curve: ProCurveKind::CubicBezier(BezierControlPoints::EASE_IN_OUT),
            },
            ProAutomationPoint {
                tick: Tick::new(PPQ * 4),
                value: 0.86,
                curve: ProCurveKind::SCurve { steepness: 0.5 },
            },
            ProAutomationPoint {
                tick: Tick::new(PPQ * 8),
                value: 0.38,
                curve: ProCurveKind::Linear,
            },
            ProAutomationPoint {
                tick: Tick::new(PPQ * 12),
                value: 0.72,
                curve: ProCurveKind::Linear,
            },
        ],
    });

    let _ = stack.add_subtrack(MultiLaneSubtrack {
        lane_id: AutomationLaneId::new(2),
        target: AutomationTarget::TrackGainDb { track_id },
        display_name: COPY_DEFAULT_LANE_VOLUME.to_string(),
        color_index: 1,
        height_px: 76.0,
        visible: true,
        follow_clip: FollowClipMode::Enabled,
        bounds: ValueBounds::GAIN_DB,
        points: vec![
            ProAutomationPoint {
                tick: Tick::new(0),
                value: -6.0,
                curve: ProCurveKind::Linear,
            },
            ProAutomationPoint {
                tick: Tick::new(PPQ * 6),
                value: -1.5,
                curve: ProCurveKind::SCurve { steepness: 0.35 },
            },
            ProAutomationPoint {
                tick: Tick::new(PPQ * 12),
                value: -4.0,
                curve: ProCurveKind::Linear,
            },
        ],
    });

    let _ = stack.add_subtrack(MultiLaneSubtrack {
        lane_id: AutomationLaneId::new(3),
        target: AutomationTarget::TrackSendGainDb {
            track_id,
            send_id: SendId::new(1),
        },
        display_name: COPY_DEFAULT_LANE_SEND.to_string(),
        color_index: 2,
        height_px: 68.0,
        visible: true,
        follow_clip: FollowClipMode::Enabled,
        bounds: ValueBounds::NORMALIZED,
        points: vec![
            ProAutomationPoint {
                tick: Tick::new(0),
                value: 0.15,
                curve: ProCurveKind::Linear,
            },
            ProAutomationPoint {
                tick: Tick::new(PPQ * 8),
                value: 0.65,
                curve: ProCurveKind::Linear,
            },
            ProAutomationPoint {
                tick: Tick::new(PPQ * 16),
                value: 0.25,
                curve: ProCurveKind::Linear,
            },
        ],
    });

    stack
}
