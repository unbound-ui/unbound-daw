use serde::{Deserialize, Serialize};

use crate::analog_filterbank_model::{
    ANAFILT_EXTRA_FIELD_KEY, ANAFILT_NODE_COUNT, ANAFILT_SCHEMA_VERSION, AbSlot,
    AnalogFilterModelError, AnalogFilterbankEngineState, AnalogFilterbankStudioState,
    EnvelopeFollowerConfig, FilterCircuitModel, FilterLfoConfig, FilterNodeConfig,
    FilterResponseMode, FilterRoutingTopology, ModLfoWaveform, StepFilterSeqConfig,
};
use crate::analog_filterbank_planner::{
    CommercialAnalogFilterPreset, FilterbankResponsePlan, PLANNER_MOD_PREVIEW_POINTS,
    PLANNER_NODE_COUNT, PlannerCircuitModel, PlannerFilterNode, PlannerLfoWaveform,
    PlannerResponseMode, PlannerRoutingTopology, evaluate_filterbank_response_128,
    find_analog_filter_preset_by_id, predict_modulation_preview_64,
};
use crate::model::Project;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalogFilterbankHealthReport {
    pub valid: bool,
    pub present_in_project: bool,
    pub extra_key: String,
    pub schema_version: u32,
    pub enabled_node_count: usize,
    pub fnv1a_checksum: u64,
    pub error_message: Option<String>,
}

#[must_use]
pub const fn map_circuit_to_planner(circuit: FilterCircuitModel) -> PlannerCircuitModel {
    match circuit {
        FilterCircuitModel::MoogLadder24 => PlannerCircuitModel::MoogLadder24,
        FilterCircuitModel::Ms20SallenKey => PlannerCircuitModel::Ms20SallenKey,
        FilterCircuitModel::SemStateVariable => PlannerCircuitModel::SemStateVariable,
        FilterCircuitModel::DiodeLadder303 => PlannerCircuitModel::DiodeLadder303,
        FilterCircuitModel::TripleFormantVowel => PlannerCircuitModel::TripleFormantVowel,
    }
}

#[must_use]
pub const fn map_circuit_from_planner(circuit: PlannerCircuitModel) -> FilterCircuitModel {
    match circuit {
        PlannerCircuitModel::MoogLadder24 => FilterCircuitModel::MoogLadder24,
        PlannerCircuitModel::Ms20SallenKey => FilterCircuitModel::Ms20SallenKey,
        PlannerCircuitModel::SemStateVariable => FilterCircuitModel::SemStateVariable,
        PlannerCircuitModel::DiodeLadder303 => FilterCircuitModel::DiodeLadder303,
        PlannerCircuitModel::TripleFormantVowel => FilterCircuitModel::TripleFormantVowel,
    }
}

#[must_use]
pub const fn map_response_to_planner(response: FilterResponseMode) -> PlannerResponseMode {
    match response {
        FilterResponseMode::LowPass => PlannerResponseMode::LowPass,
        FilterResponseMode::HighPass => PlannerResponseMode::HighPass,
        FilterResponseMode::BandPass => PlannerResponseMode::BandPass,
        FilterResponseMode::Notch => PlannerResponseMode::Notch,
    }
}

#[must_use]
pub const fn map_response_from_planner(response: PlannerResponseMode) -> FilterResponseMode {
    match response {
        PlannerResponseMode::LowPass => FilterResponseMode::LowPass,
        PlannerResponseMode::HighPass => FilterResponseMode::HighPass,
        PlannerResponseMode::BandPass => FilterResponseMode::BandPass,
        PlannerResponseMode::Notch => FilterResponseMode::Notch,
    }
}

#[must_use]
pub const fn map_routing_to_planner(routing: FilterRoutingTopology) -> PlannerRoutingTopology {
    match routing {
        FilterRoutingTopology::Serial => PlannerRoutingTopology::Serial,
        FilterRoutingTopology::Parallel => PlannerRoutingTopology::Parallel,
        FilterRoutingTopology::DualStereoSplit => PlannerRoutingTopology::DualStereoSplit,
        FilterRoutingTopology::MidSideMatrix => PlannerRoutingTopology::MidSideMatrix,
    }
}

#[must_use]
pub const fn map_routing_from_planner(routing: PlannerRoutingTopology) -> FilterRoutingTopology {
    match routing {
        PlannerRoutingTopology::Serial => FilterRoutingTopology::Serial,
        PlannerRoutingTopology::Parallel => FilterRoutingTopology::Parallel,
        PlannerRoutingTopology::DualStereoSplit => FilterRoutingTopology::DualStereoSplit,
        PlannerRoutingTopology::MidSideMatrix => FilterRoutingTopology::MidSideMatrix,
    }
}

#[must_use]
pub const fn map_lfo_to_planner(waveform: ModLfoWaveform) -> PlannerLfoWaveform {
    match waveform {
        ModLfoWaveform::Sine => PlannerLfoWaveform::Sine,
        ModLfoWaveform::Triangle => PlannerLfoWaveform::Triangle,
        ModLfoWaveform::Sawtooth => PlannerLfoWaveform::Sawtooth,
        ModLfoWaveform::Square => PlannerLfoWaveform::Square,
        ModLfoWaveform::SampleHold => PlannerLfoWaveform::SampleHold,
    }
}

#[must_use]
pub const fn map_lfo_from_planner(waveform: PlannerLfoWaveform) -> ModLfoWaveform {
    match waveform {
        PlannerLfoWaveform::Sine => ModLfoWaveform::Sine,
        PlannerLfoWaveform::Triangle => ModLfoWaveform::Triangle,
        PlannerLfoWaveform::Sawtooth => ModLfoWaveform::Sawtooth,
        PlannerLfoWaveform::Square => ModLfoWaveform::Square,
        PlannerLfoWaveform::SampleHold => ModLfoWaveform::SampleHold,
    }
}

#[must_use]
pub fn map_node_to_planner(node: &FilterNodeConfig) -> PlannerFilterNode {
    PlannerFilterNode {
        enabled: node.enabled,
        circuit: map_circuit_to_planner(node.circuit),
        response: map_response_to_planner(node.response),
        cutoff_hz: f64::from(node.cutoff_hz),
        resonance: f64::from(node.resonance),
        sem_morph: f64::from(node.sem_morph),
        vowel_morph: f64::from(node.vowel_morph),
        gain_db: f64::from(node.gain_db),
    }
}

#[must_use]
pub fn evaluate_engine_response_128(
    engine: &AnalogFilterbankEngineState,
    sample_rate_hz: f64,
) -> FilterbankResponsePlan {
    let mut planner_nodes = [PlannerFilterNode::bypassed(); PLANNER_NODE_COUNT];
    for (idx, slot) in planner_nodes.iter_mut().enumerate() {
        if idx < ANAFILT_NODE_COUNT {
            *slot = map_node_to_planner(&engine.nodes[idx]);
        }
    }
    evaluate_filterbank_response_128(
        map_routing_to_planner(engine.routing),
        &planner_nodes,
        f64::from(engine.feedback_amount),
        sample_rate_hz,
    )
}

#[must_use]
pub fn evaluate_studio_response_128(
    state: &AnalogFilterbankStudioState,
    sample_rate_hz: f64,
) -> FilterbankResponsePlan {
    evaluate_engine_response_128(state.active_engine(), sample_rate_hz)
}

#[must_use]
pub fn predict_studio_modulation_preview_64(
    state: &AnalogFilterbankStudioState,
) -> [f32; PLANNER_MOD_PREVIEW_POINTS] {
    let engine = state.active_engine();
    let sel = usize::from(state.selected_node).min(ANAFILT_NODE_COUNT - 1);
    let node = &engine.nodes[sel];
    let lfo_depth = if engine.lfo.enabled {
        f64::from(node.lfo_mod_depth)
    } else {
        0.0
    };
    let glide_ratio = (f64::from(engine.sequencer.glide_ms) / 250.0).clamp(0.0, 1.0);
    predict_modulation_preview_64(
        map_lfo_to_planner(engine.lfo.waveform),
        lfo_depth,
        engine.sequencer.enabled,
        f64::from(node.step_mod_depth),
        usize::from(engine.sequencer.active_steps),
        glide_ratio,
        &engine.sequencer.steps,
    )
}

pub fn apply_commercial_preset_spec(
    engine: &mut AnalogFilterbankEngineState,
    preset: &CommercialAnalogFilterPreset,
) {
    engine.active_preset_id = preset.id;
    engine.routing = map_routing_from_planner(preset.routing);
    engine.feedback_amount = preset.feedback_amount;
    engine.dry_wet_mix = preset.dry_wet_mix;

    let primary = &mut engine.nodes[0];
    primary.enabled = true;
    primary.circuit = map_circuit_from_planner(preset.primary_circuit);
    primary.response = map_response_from_planner(preset.primary_response);
    primary.cutoff_hz = preset.cutoff_hz;
    primary.resonance = preset.resonance;
    primary.drive_db = preset.drive_db;
    primary.vowel_morph = preset.vowel_morph;
    primary.env_mod_depth = preset.env_depth;
    primary.lfo_mod_depth = preset.lfo_depth;
    primary.step_mod_depth = preset.step_depth;

    engine.envelope.enabled = preset.env_depth.abs() > 0.001;
    engine.lfo.enabled = preset.lfo_depth.abs() > 0.001;
    engine.lfo.waveform = map_lfo_from_planner(preset.lfo_waveform);
    engine.lfo.rate_hz = preset.lfo_rate_hz;
    engine.sequencer.enabled = preset.step_enabled;
    engine.sequencer.steps = preset.steps;
    engine.sanitize();
}

pub fn apply_commercial_preset_to_studio(
    state: &mut AnalogFilterbankStudioState,
    preset_id: u16,
) -> bool {
    let Some(preset) = find_analog_filter_preset_by_id(preset_id) else {
        return false;
    };
    apply_commercial_preset_spec(state.active_engine_mut(), preset);
    true
}

pub fn load_project_analog_filterbank_state(
    project: &Project,
) -> Result<Option<AnalogFilterbankStudioState>, AnalogFilterModelError> {
    AnalogFilterbankStudioState::load_from_project(project)
}

#[must_use]
pub fn load_project_analog_filterbank_state_with_fallback(
    project: &Project,
) -> (AnalogFilterbankStudioState, Option<AnalogFilterModelError>) {
    match AnalogFilterbankStudioState::load_from_project(project) {
        Ok(Some(state)) => (state, None),
        Ok(None) => (AnalogFilterbankStudioState::default(), None),
        Err(err) => (AnalogFilterbankStudioState::default(), Some(err)),
    }
}

pub fn save_project_analog_filterbank_state(
    project: &mut Project,
    state: &AnalogFilterbankStudioState,
) -> Result<u64, AnalogFilterModelError> {
    let envelope = state.to_envelope()?;
    let checksum = envelope.fnv1a_checksum;
    state.save_to_project(project)?;
    Ok(checksum)
}

pub fn store_project_analog_filterbank_optional(
    project: &mut Project,
    state: Option<&AnalogFilterbankStudioState>,
) -> Result<(), AnalogFilterModelError> {
    match state {
        Some(studio_state) => studio_state.save_to_project(project),
        None => {
            project.extra_fields.remove(ANAFILT_EXTRA_FIELD_KEY);
            Ok(())
        }
    }
}

pub fn project_analog_filterbank_checksum(
    project: &Project,
) -> Result<Option<u64>, AnalogFilterModelError> {
    match AnalogFilterbankStudioState::load_from_project(project)? {
        Some(state) => Ok(Some(state.to_envelope()?.fnv1a_checksum)),
        None => Ok(None),
    }
}

#[must_use]
pub fn analog_filterbank_health_check(project: &Project) -> AnalogFilterbankHealthReport {
    let present_in_project = project.extra_fields.contains_key(ANAFILT_EXTRA_FIELD_KEY);
    match AnalogFilterbankStudioState::load_from_project(project) {
        Ok(Some(state)) => {
            let enabled_node_count = state
                .active_engine()
                .nodes
                .iter()
                .filter(|node| node.enabled)
                .count();
            let checksum = state
                .to_envelope()
                .map(|env| env.fnv1a_checksum)
                .unwrap_or(0);
            AnalogFilterbankHealthReport {
                valid: checksum != 0,
                present_in_project,
                extra_key: ANAFILT_EXTRA_FIELD_KEY.to_owned(),
                schema_version: state.schema_version,
                enabled_node_count,
                fnv1a_checksum: checksum,
                error_message: None,
            }
        }
        Ok(None) => AnalogFilterbankHealthReport {
            valid: true,
            present_in_project: false,
            extra_key: ANAFILT_EXTRA_FIELD_KEY.to_owned(),
            schema_version: ANAFILT_SCHEMA_VERSION,
            enabled_node_count: 0,
            fnv1a_checksum: 0,
            error_message: None,
        },
        Err(err) => AnalogFilterbankHealthReport {
            valid: false,
            present_in_project,
            extra_key: ANAFILT_EXTRA_FIELD_KEY.to_owned(),
            schema_version: ANAFILT_SCHEMA_VERSION,
            enabled_node_count: 0,
            fnv1a_checksum: 0,
            error_message: Some(err.to_string()),
        },
    }
}

#[must_use]
pub fn showcase_analog_filterbank_studio_state() -> AnalogFilterbankStudioState {
    let slot_a = AnalogFilterbankEngineState {
        routing: FilterRoutingTopology::Parallel,
        nodes: [
            FilterNodeConfig {
                enabled: true,
                circuit: FilterCircuitModel::MoogLadder24,
                response: FilterResponseMode::LowPass,
                cutoff_hz: 110.0,
                resonance: 0.36,
                drive_db: 5.5,
                sem_morph: 0.0,
                vowel_morph: 0.65,
                pan: -0.25,
                gain_db: 3.5,
                env_mod_depth: 0.42,
                lfo_mod_depth: 0.28,
                step_mod_depth: 0.35,
            },
            FilterNodeConfig {
                enabled: true,
                circuit: FilterCircuitModel::Ms20SallenKey,
                response: FilterResponseMode::BandPass,
                cutoff_hz: 1_250.0,
                resonance: 0.68,
                drive_db: 8.5,
                sem_morph: 0.25,
                vowel_morph: 1.75,
                pan: 0.15,
                gain_db: 5.2,
                env_mod_depth: 0.56,
                lfo_mod_depth: 0.44,
                step_mod_depth: 0.62,
            },
            FilterNodeConfig {
                enabled: true,
                circuit: FilterCircuitModel::TripleFormantVowel,
                response: FilterResponseMode::BandPass,
                cutoff_hz: 2_600.0,
                resonance: 0.54,
                drive_db: 4.0,
                sem_morph: 0.4,
                vowel_morph: 2.4,
                pan: -0.15,
                gain_db: -2.0,
                env_mod_depth: 0.3,
                lfo_mod_depth: 0.36,
                step_mod_depth: 0.48,
            },
            FilterNodeConfig {
                enabled: true,
                circuit: FilterCircuitModel::DiodeLadder303,
                response: FilterResponseMode::HighPass,
                cutoff_hz: 7_800.0,
                resonance: 0.72,
                drive_db: 6.5,
                sem_morph: 0.0,
                vowel_morph: 3.15,
                pan: 0.3,
                gain_db: 4.0,
                env_mod_depth: 0.25,
                lfo_mod_depth: 0.32,
                step_mod_depth: 0.4,
            },
        ],
        feedback_amount: 0.34,
        input_gain_db: 1.5,
        output_trim_db: -1.0,
        dry_wet_mix: 0.85,
        envelope: EnvelopeFollowerConfig {
            enabled: true,
            attack_ms: 8.0,
            release_ms: 110.0,
            sensitivity: 1.35,
            sidechain_highpass_hz: 120.0,
        },
        lfo: FilterLfoConfig {
            enabled: true,
            waveform: ModLfoWaveform::Sine,
            rate_hz: 2.4,
            tempo_sync: true,
            sync_division_index: 4,
            stereo_phase_deg: 90.0,
        },
        sequencer: StepFilterSeqConfig {
            enabled: true,
            active_steps: 16,
            rate_division_index: 4,
            glide_ms: 18.0,
            swing: 0.12,
            steps: [
                0.78, 0.42, -0.25, 0.64, 0.92, 0.18, -0.58, -0.32, 0.55, 0.84, 0.28, -0.45, 0.71,
                0.35, -0.68, 0.16,
            ],
        },
        active_preset_id: 5,
    };

    let mut slot_b = slot_a.clone();
    slot_b.routing = FilterRoutingTopology::MidSideMatrix;
    slot_b.active_preset_id = 12;
    slot_b.nodes[1].circuit = FilterCircuitModel::TripleFormantVowel;
    slot_b.nodes[1].vowel_morph = 2.8;

    let mut state = AnalogFilterbankStudioState {
        schema_version: ANAFILT_SCHEMA_VERSION,
        active_slot: AbSlot::SlotA,
        slot_a,
        slot_b,
        selected_node: 1,
    };
    state.sanitize();
    state
}
