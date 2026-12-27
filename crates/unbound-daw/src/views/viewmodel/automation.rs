use std::collections::BTreeMap;

use unbound_daw_core::automation::{
    AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget,
};
use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::id::{
    AutomationLaneId, AutomationPointId, IdAllocator, PatchNodeId, TrackId,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{FiniteF64, NonEmptyString, ParamKey};
use unbound_daw_core::timebase::Tick;

use crate::views::tracks::format_pan_label;
use crate::views::viewmodel::{ViewModelError, WorkspaceAction};

pub const AUTOMATION_LANE_INNER_PAD_PX: f32 = 5.0;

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
            let k = tension.get().clamp(-1.0, 1.0);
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

#[derive(Debug, Clone, PartialEq, Default)]
pub struct AutomationOverlayState {
    pub visible: bool,
    pub selected_lane_id: Option<AutomationLaneId>,
    pub selected_point_id: Option<AutomationPointId>,
    pub active_drag: Option<TransientAutomationPointDrag>,
}

impl AutomationOverlayState {
    pub fn toggle_visible(&mut self) {
        self.visible = !self.visible;
        if !self.visible {
            self.active_drag = None;
        }
    }

    pub fn select_lane(&mut self, lane_id: Option<AutomationLaneId>) {
        self.selected_lane_id = lane_id;
        self.selected_point_id = None;
        self.active_drag = None;
    }

    pub fn begin_point_drag(&mut self, lane_id: AutomationLaneId, point: &AutomationPoint) {
        self.visible = true;
        self.selected_lane_id = Some(lane_id);
        self.selected_point_id = Some(point.id);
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
}

fn make_automation_tx(
    alloc: &mut IdAllocator,
    actor: Actor,
    label: &str,
    commands: Vec<Command>,
) -> Result<Transaction, ViewModelError> {
    let id = alloc
        .allocate_transaction()
        .map_err(|_| ViewModelError::IdOverflow)?;
    let label = NonEmptyString::new(label).map_err(|_| ViewModelError::EmptyName)?;
    Ok(Transaction {
        id,
        actor,
        label,
        commands,
    })
}

pub(crate) fn compile_automation_action(
    project: &Project,
    alloc: &mut IdAllocator,
    action: &WorkspaceAction,
    actor: Actor,
) -> Option<Result<Option<Transaction>, ViewModelError>> {
    match action {
        WorkspaceAction::EnsureTrackAutomationLane { track_id, target } => {
            if !project.tracks.contains_key(track_id) {
                return Some(Err(ViewModelError::TrackNotFound));
            }
            if project
                .automation_lanes
                .values()
                .any(|lane| &lane.target == target)
            {
                return Some(Ok(None));
            }
            let lane_id = match alloc.allocate_automation_lane() {
                Ok(id) => id,
                Err(_) => return Some(Err(ViewModelError::IdOverflow)),
            };
            let lane = AutomationLane {
                id: lane_id,
                target: target.clone(),
                enabled: true,
                points: BTreeMap::new(),
                extra_fields: BTreeMap::new(),
            };
            let cmd = Command::UpsertAutomationLane { lane };
            Some(make_automation_tx(alloc, actor, "新建自动化轨", vec![cmd]).map(Some))
        }
        WorkspaceAction::RemoveAutomationLane { lane_id } => {
            if !project.automation_lanes.contains_key(lane_id) {
                return Some(Err(ViewModelError::AutomationLaneNotFound));
            }
            let cmd = Command::RemoveAutomationLane { lane_id: *lane_id };
            Some(make_automation_tx(alloc, actor, "删除自动化轨", vec![cmd]).map(Some))
        }
        WorkspaceAction::UpsertAutomationPoint {
            lane_id,
            point_id,
            tick,
            value,
            curve,
        } => {
            let Some(lane) = project.automation_lanes.get(lane_id) else {
                return Some(Err(ViewModelError::AutomationLaneNotFound));
            };
            if !value.is_finite() {
                return Some(Err(ViewModelError::InvalidAutomationValue));
            }
            let (min, max) = automation_target_range(&lane.target);
            let clamped = value.clamp(min, max);
            let Ok(finite_val) = FiniteF64::new(clamped) else {
                return Some(Err(ViewModelError::InvalidAutomationValue));
            };
            let resolved_id = match point_id {
                Some(existing) => *existing,
                None => match alloc.allocate_automation_point() {
                    Ok(id) => id,
                    Err(_) => return Some(Err(ViewModelError::IdOverflow)),
                },
            };
            let point = AutomationPoint {
                id: resolved_id,
                tick: Tick::new(*tick),
                value: finite_val,
                curve: *curve,
                extra_fields: BTreeMap::new(),
            };
            let cmd = Command::UpsertAutomationPoint {
                lane_id: *lane_id,
                point,
            };
            Some(make_automation_tx(alloc, actor, "编辑自动化关键帧", vec![cmd]).map(Some))
        }
        WorkspaceAction::RemoveAutomationPoint { lane_id, point_id } => {
            let Some(lane) = project.automation_lanes.get(lane_id) else {
                return Some(Err(ViewModelError::AutomationLaneNotFound));
            };
            if !lane.points.contains_key(point_id) {
                return Some(Err(ViewModelError::AutomationPointNotFound));
            }
            let cmd = Command::RemoveAutomationPoint {
                lane_id: *lane_id,
                point_id: *point_id,
            };
            Some(make_automation_tx(alloc, actor, "删除自动化关键帧", vec![cmd]).map(Some))
        }
        _ => None,
    }
}
