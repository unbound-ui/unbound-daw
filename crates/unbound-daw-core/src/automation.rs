use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::{
    AutomationLaneId, AutomationPointId, BusId, ModulationRouteId, ModulatorId, PatchNodeId,
    SendId, TrackId,
};
use crate::patch::{FiniteF64, NonEmptyString, ParamKey};
use crate::timebase::Tick;

pub const MIN_AUTOMATION_TENSION: f64 = -1.0;
pub const MAX_AUTOMATION_TENSION: f64 = 1.0;
pub const MIN_MODULATION_DEPTH: f64 = -1.0;
pub const MAX_MODULATION_DEPTH: f64 = 1.0;

fn default_true() -> bool {
    true
}

fn default_zero_f64() -> FiniteF64 {
    FiniteF64::ZERO
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AutomationTarget {
    TrackGainDb {
        track_id: TrackId,
    },
    TrackPan {
        track_id: TrackId,
    },
    TrackSendGainDb {
        track_id: TrackId,
        send_id: SendId,
    },
    TrackNodeParam {
        track_id: TrackId,
        node_id: PatchNodeId,
        param_key: ParamKey,
    },
    BusGainDb {
        bus_id: BusId,
    },
    BusPan {
        bus_id: BusId,
    },
    BusNodeParam {
        bus_id: BusId,
        node_id: PatchNodeId,
        param_key: ParamKey,
    },
    MasterNodeParam {
        node_id: PatchNodeId,
        param_key: ParamKey,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AutomationCurve {
    Step,
    #[default]
    Linear,
    Exponential {
        tension: FiniteF64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutomationPoint {
    pub id: AutomationPointId,
    pub tick: Tick,
    pub value: FiniteF64,
    #[serde(default)]
    pub curve: AutomationCurve,
    #[serde(default, flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutomationLane {
    pub id: AutomationLaneId,
    pub target: AutomationTarget,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub points: BTreeMap<AutomationPointId, AutomationPoint>,
    #[serde(default, flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum LfoWaveform {
    #[default]
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Square,
    SampleAndHold,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ModSourceSpec {
    Lfo {
        #[serde(default)]
        waveform: LfoWaveform,
        rate_hz: FiniteF64,
        #[serde(default = "default_zero_f64")]
        phase_offset: FiniteF64,
        #[serde(default)]
        sync_bpm: bool,
        #[serde(default)]
        sync_beats: Option<FiniteF64>,
        #[serde(default = "default_true")]
        bipolar: bool,
    },
    EnvelopeFollower {
        source_track_id: TrackId,
        attack_ms: FiniteF64,
        release_ms: FiniteF64,
        gain: FiniteF64,
    },
    AdsrMod {
        track_id: TrackId,
        attack_ms: FiniteF64,
        decay_ms: FiniteF64,
        sustain: FiniteF64,
        release_ms: FiniteF64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Modulator {
    pub id: ModulatorId,
    pub name: NonEmptyString,
    pub source: ModSourceSpec,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default, flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModulationRoute {
    pub id: ModulationRouteId,
    pub source_id: ModulatorId,
    pub target: AutomationTarget,
    pub depth: FiniteF64,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default, flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}
