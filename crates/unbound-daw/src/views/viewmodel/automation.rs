use unbound_daw_core::automation::{
    AutomationCurve, AutomationPoint, AutomationTarget, MAX_AUTOMATION_TENSION,
    MIN_AUTOMATION_TENSION,
};
use unbound_daw_core::id::{AutomationLaneId, AutomationPointId, PatchNodeId, TrackId};
use unbound_daw_core::patch::{FiniteF64, ParamKey};

use crate::views::tracks::format_pan_label;
use crate::views::viewmodel::WorkspaceAction;

pub const AUTOMATION_LANE_INNER_PAD_PX: f32 = 5.0;
pub const AUTOMATION_TENSION_SNAP_EPSILON: f64 = 0.03;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AutomationTargetPreset {
    TrackGainDb,
    TrackPan,
    CutoffHz,
    Resonance,
}

impl AutomationTargetPreset {
    pub const ALL: [Self; 4] = [
        Self::TrackGainDb,
        Self::TrackPan,
        Self::CutoffHz,
        Self::Resonance,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::TrackGainDb => "音量",
            Self::TrackPan => "声像",
            Self::CutoffHz => "截止频率",
            Self::Resonance => "滤波器共振",
        }
    }

    pub fn build_target(
        self,
        track_id: TrackId,
        node_id: Option<PatchNodeId>,
    ) -> Option<AutomationTarget> {
        match self {
            Self::TrackGainDb => Some(AutomationTarget::TrackGainDb { track_id }),
            Self::TrackPan => Some(AutomationTarget::TrackPan { track_id }),
            Self::CutoffHz => {
                let nid = node_id?;
                let key = ParamKey::new("cutoff_hz").ok()?;
                Some(AutomationTarget::TrackNodeParam {
                    track_id,
                    node_id: nid,
                    param_key: key,
                })
            }
            Self::Resonance => {
                let nid = node_id?;
                let key = ParamKey::new("resonance").ok()?;
                Some(AutomationTarget::TrackNodeParam {
                    track_id,
                    node_id: nid,
                    param_key: key,
                })
            }
        }
    }
}

pub fn automation_target_track_id(target: &AutomationTarget) -> Option<TrackId> {
    match target {
        AutomationTarget::TrackGainDb { track_id }
        | AutomationTarget::TrackPan { track_id }
        | AutomationTarget::TrackSendGainDb { track_id, .. }
        | AutomationTarget::TrackNodeParam { track_id, .. } => Some(*track_id),
        AutomationTarget::BusGainDb { .. }
        | AutomationTarget::BusPan { .. }
        | AutomationTarget::BusNodeParam { .. }
        | AutomationTarget::MasterNodeParam { .. } => None,
    }
}

pub fn automation_target_range(target: &AutomationTarget) -> (f64, f64) {
    match target {
        AutomationTarget::TrackGainDb { .. }
        | AutomationTarget::BusGainDb { .. }
        | AutomationTarget::TrackSendGainDb { .. } => (-60.0, 6.0),
        AutomationTarget::TrackPan { .. } | AutomationTarget::BusPan { .. } => (-1.0, 1.0),
        AutomationTarget::TrackNodeParam { param_key, .. }
        | AutomationTarget::BusNodeParam { param_key, .. }
        | AutomationTarget::MasterNodeParam { param_key, .. } => match param_key.as_str() {
            "cutoff_hz" | "cutoff" => (20.0, 20_000.0),
            "resonance" | "q" => (0.0, 1.0),
            "attack_ms" | "decay_ms" | "release_ms" => (1.0, 5_000.0),
            _ => (0.0, 1.0),
        },
    }
}

pub fn automation_target_label(target: &AutomationTarget) -> &'static str {
    match target {
        AutomationTarget::TrackGainDb { .. } | AutomationTarget::BusGainDb { .. } => "音量",
        AutomationTarget::TrackPan { .. } | AutomationTarget::BusPan { .. } => "声像",
        AutomationTarget::TrackSendGainDb { .. } => "发送量",
        AutomationTarget::TrackNodeParam { param_key, .. }
        | AutomationTarget::BusNodeParam { param_key, .. }
        | AutomationTarget::MasterNodeParam { param_key, .. } => match param_key.as_str() {
            "cutoff_hz" | "cutoff" => "截止频率",
            "resonance" | "q" => "滤波器共振",
            "attack_ms" => "起音时间",
            "decay_ms" => "衰减时间",
            "sustain" => "持续电平",
            "release_ms" => "释音时间",
            _ => "参数曲线",
        },
    }
}

pub fn format_automation_value(target: &AutomationTarget, value: f64) -> String {
    let finite = if value.is_finite() { value } else { 0.0 };
    match target {
        AutomationTarget::TrackGainDb { .. }
        | AutomationTarget::BusGainDb { .. }
        | AutomationTarget::TrackSendGainDb { .. } => format!("{finite:+.1} dB"),
        AutomationTarget::TrackPan { .. } | AutomationTarget::BusPan { .. } => {
            format_pan_label(finite)
        }
        AutomationTarget::TrackNodeParam { param_key, .. }
        | AutomationTarget::BusNodeParam { param_key, .. }
        | AutomationTarget::MasterNodeParam { param_key, .. } => match param_key.as_str() {
            "cutoff_hz" | "cutoff" => {
                if finite >= 1_000.0 {
                    format!("{:.1} kHz", finite / 1_000.0)
                } else {
                    format!("{finite:.0} Hz")
                }
            }
            "attack_ms" | "decay_ms" | "release_ms" => format!("{finite:.0} ms"),
            "sustain" => format!("{:.0}%", finite * 100.0),
            _ => format!("{finite:.2}"),
        },
    }
}

pub fn format_tension_label(tension: f64) -> String {
    let clamped = if tension.is_finite() {
        tension.clamp(MIN_AUTOMATION_TENSION, MAX_AUTOMATION_TENSION)
    } else {
        0.0
    };
    if clamped.abs() < AUTOMATION_TENSION_SNAP_EPSILON {
        "张力 0.00".to_string()
    } else {
        format!("张力 {clamped:+.2}")
    }
}

pub fn automation_value_to_y(
    value: f64,
    target: &AutomationTarget,
    lane_top_y: f32,
    lane_height: f32,
) -> f32 {
    let (min, max) = automation_target_range(target);
    let span = (max - min).max(1e-6);
    let clamped = if value.is_finite() {
        value.clamp(min, max)
    } else {
        min
    };
    let norm = ((clamped - min) / span).clamp(0.0, 1.0) as f32;
    let pad = AUTOMATION_LANE_INNER_PAD_PX.min(lane_height * 0.25);
    let usable = (lane_height - pad * 2.0).max(2.0);
    lane_top_y + pad + (1.0 - norm) * usable
}

pub fn y_to_automation_value(
    y: f32,
    target: &AutomationTarget,
    lane_top_y: f32,
    lane_height: f32,
) -> f64 {
    let (min, max) = automation_target_range(target);
    let pad = AUTOMATION_LANE_INNER_PAD_PX.min(lane_height * 0.25);
    let usable = (lane_height - pad * 2.0).max(2.0);
    let norm = if y.is_finite() {
        (1.0 - ((y - (lane_top_y + pad)) / usable)).clamp(0.0, 1.0)
    } else {
        0.5
    };
    (min + f64::from(norm) * (max - min)).clamp(min, max)
}

pub fn evaluate_automation_segment(
    p0_tick: u64,
    p0_value: f64,
    p1_tick: u64,
    p1_value: f64,
    curve: AutomationCurve,
    tick: u64,
) -> f64 {
    if p1_tick <= p0_tick || tick <= p0_tick {
        return p0_value;
    }
    if tick >= p1_tick {
        return p1_value;
    }
    let t = ((tick - p0_tick) as f64 / (p1_tick - p0_tick) as f64).clamp(0.0, 1.0);
    match curve {
        AutomationCurve::Step => p0_value,
        AutomationCurve::Linear => p0_value + (p1_value - p0_value) * t,
        AutomationCurve::Exponential { tension } => {
            let k = tension
                .get()
                .clamp(MIN_AUTOMATION_TENSION, MAX_AUTOMATION_TENSION);
            let shaped = if k.abs() < 1e-4 {
                t
            } else {
                let exp_factor = 4.0_f64.powf(k);
                t.powf(exp_factor)
            };
            p0_value + (p1_value - p0_value) * shaped
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientAutomationPointDrag {
    pub lane_id: AutomationLaneId,
    pub point_id: AutomationPointId,
    pub origin_tick: u64,
    pub origin_value: f64,
    pub preview_tick: u64,
    pub preview_value: f64,
    pub curve: AutomationCurve,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientAutomationTensionDrag {
    pub lane_id: AutomationLaneId,
    pub left_point_id: AutomationPointId,
    pub left_tick: u64,
    pub left_value: f64,
    pub origin_tension: f64,
    pub preview_tension: f64,
}

impl TransientAutomationTensionDrag {
    pub fn preview_curve(self) -> AutomationCurve {
        let clamped = self
            .preview_tension
            .clamp(MIN_AUTOMATION_TENSION, MAX_AUTOMATION_TENSION);
        if clamped.abs() < AUTOMATION_TENSION_SNAP_EPSILON {
            AutomationCurve::Linear
        } else if let Ok(t) = FiniteF64::new(clamped) {
            AutomationCurve::Exponential { tension: t }
        } else {
            AutomationCurve::Linear
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct AutomationOverlayState {
    pub visible: bool,
    pub selected_lane_id: Option<AutomationLaneId>,
    pub selected_point_id: Option<AutomationPointId>,
    pub hovered_point: Option<(AutomationLaneId, AutomationPointId)>,
    pub hovered_tension_segment: Option<(AutomationLaneId, AutomationPointId)>,
    pub active_drag: Option<TransientAutomationPointDrag>,
    pub active_tension_drag: Option<TransientAutomationTensionDrag>,
}

impl AutomationOverlayState {
    pub fn toggle_visible(&mut self) {
        self.visible = !self.visible;
        if !self.visible {
            self.active_drag = None;
            self.active_tension_drag = None;
            self.hovered_point = None;
            self.hovered_tension_segment = None;
        }
    }

    pub fn select_lane(&mut self, lane_id: Option<AutomationLaneId>) {
        self.selected_lane_id = lane_id;
        self.selected_point_id = None;
        self.active_drag = None;
        self.active_tension_drag = None;
    }

    pub fn set_hovered_point(&mut self, hovered: Option<(AutomationLaneId, AutomationPointId)>) {
        self.hovered_point = hovered;
        if hovered.is_some() {
            self.hovered_tension_segment = None;
        }
    }

    pub fn set_hovered_tension_segment(
        &mut self,
        hovered: Option<(AutomationLaneId, AutomationPointId)>,
    ) {
        self.hovered_tension_segment = hovered;
        if hovered.is_some() {
            self.hovered_point = None;
        }
    }

    pub fn begin_point_drag(&mut self, lane_id: AutomationLaneId, point: &AutomationPoint) {
        self.visible = true;
        self.selected_lane_id = Some(lane_id);
        self.selected_point_id = Some(point.id);
        self.active_tension_drag = None;
        self.active_drag = Some(TransientAutomationPointDrag {
            lane_id,
            point_id: point.id,
            origin_tick: point.tick.get(),
            origin_value: point.value.get(),
            preview_tick: point.tick.get(),
            preview_value: point.value.get(),
            curve: point.curve,
        });
    }

    pub fn update_point_drag(
        &mut self,
        next_tick: u64,
        next_value: f64,
        target: &AutomationTarget,
    ) {
        let Some(mut drag) = self.active_drag else {
            return;
        };
        let (min, max) = automation_target_range(target);
        drag.preview_tick = next_tick;
        if next_value.is_finite() {
            drag.preview_value = next_value.clamp(min, max);
        }
        self.active_drag = Some(drag);
    }

    pub fn commit_point_drag(&mut self) -> Option<WorkspaceAction> {
        let drag = self.active_drag.take()?;
        if drag.preview_tick == drag.origin_tick
            && (drag.preview_value - drag.origin_value).abs() < 1e-6
        {
            return None;
        }
        Some(WorkspaceAction::UpsertAutomationPoint {
            lane_id: drag.lane_id,
            point_id: Some(drag.point_id),
            tick: drag.preview_tick,
            value: drag.preview_value,
            curve: drag.curve,
        })
    }

    pub fn cancel_point_drag(&mut self) {
        self.active_drag = None;
    }

    pub fn begin_tension_drag(&mut self, lane_id: AutomationLaneId, left_point: &AutomationPoint) {
        let origin_tension = match left_point.curve {
            AutomationCurve::Exponential { tension } => tension
                .get()
                .clamp(MIN_AUTOMATION_TENSION, MAX_AUTOMATION_TENSION),
            AutomationCurve::Linear | AutomationCurve::Step => 0.0,
        };
        self.visible = true;
        self.selected_lane_id = Some(lane_id);
        self.active_drag = None;
        self.active_tension_drag = Some(TransientAutomationTensionDrag {
            lane_id,
            left_point_id: left_point.id,
            left_tick: left_point.tick.get(),
            left_value: left_point.value.get(),
            origin_tension,
            preview_tension: origin_tension,
        });
    }

    pub fn update_tension_drag_by_dy(&mut self, delta_y_px: f32, lane_height_px: f32) {
        let Some(mut drag) = self.active_tension_drag else {
            return;
        };
        if !delta_y_px.is_finite() {
            return;
        }
        let scale = lane_height_px.max(24.0) * 0.75;
        let delta_tension = f64::from(delta_y_px) / f64::from(scale);
        drag.preview_tension = (drag.origin_tension + delta_tension)
            .clamp(MIN_AUTOMATION_TENSION, MAX_AUTOMATION_TENSION);
        self.active_tension_drag = Some(drag);
    }

    pub fn commit_tension_drag(&mut self) -> Option<WorkspaceAction> {
        let drag = self.active_tension_drag.take()?;
        let next_curve = drag.preview_curve();
        let next_tension = match next_curve {
            AutomationCurve::Exponential { tension } => tension.get(),
            AutomationCurve::Linear | AutomationCurve::Step => 0.0,
        };
        if (next_tension - drag.origin_tension).abs() < 1e-4 {
            return None;
        }
        Some(WorkspaceAction::UpsertAutomationPoint {
            lane_id: drag.lane_id,
            point_id: Some(drag.left_point_id),
            tick: drag.left_tick,
            value: drag.left_value,
            curve: next_curve,
        })
    }

    pub fn cancel_tension_drag(&mut self) {
        self.active_tension_drag = None;
    }
}
