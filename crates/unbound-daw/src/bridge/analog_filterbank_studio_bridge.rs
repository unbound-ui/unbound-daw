use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::analog_filterbank_model::{
    ANAFILT_NODE_COUNT, ANAFILT_STEP_COUNT, AbSlot, AnalogFilterModelError,
    AnalogFilterbankStudioState, FilterCircuitModel, FilterResponseMode, FilterRoutingTopology,
};
use unbound_daw_core::analog_filterbank_planner::COMMERCIAL_ANAFILT_PRESET_COUNT;
use unbound_daw_core::analog_filterbank_studio_bridge::{
    apply_commercial_preset_to_studio, evaluate_studio_response_128,
    predict_studio_modulation_preview_64, save_project_analog_filterbank_state,
};
use unbound_daw_core::model::Project;
use unbound_daw_dsp::analog_filterbank_dsp::AnalogFilterMeterSnapshot;

use crate::views::analog_filter_mod_console_ui::{
    AnalogFilterConsoleAction, AnalogFilterConsoleViewState, ConsoleAbSlot, ConsoleCircuitKind,
    ConsoleKnobId, ConsoleResponseKind, ConsoleRoutingKind,
};
use crate::views::analog_filter_response_canvas_ui::{
    ANAFILT_CANVAS_NODE_COUNT, ANAFILT_CANVAS_RESPONSE_BINS, ANAFILT_CANVAS_STEP_COUNT,
    AnalogFilterCanvasAction, AnalogFilterCanvasViewState, FilterCanvasNodeState,
};

#[must_use]
pub const fn map_circuit_core_to_console(circuit: FilterCircuitModel) -> ConsoleCircuitKind {
    match circuit {
        FilterCircuitModel::MoogLadder24 => ConsoleCircuitKind::MoogLadder24,
        FilterCircuitModel::Ms20SallenKey => ConsoleCircuitKind::Ms20SallenKey,
        FilterCircuitModel::SemStateVariable => ConsoleCircuitKind::SemStateVariable,
        FilterCircuitModel::DiodeLadder303 => ConsoleCircuitKind::DiodeLadder303,
        FilterCircuitModel::TripleFormantVowel => ConsoleCircuitKind::TripleFormantVowel,
    }
}

#[must_use]
pub const fn map_circuit_console_to_core(circuit: ConsoleCircuitKind) -> FilterCircuitModel {
    match circuit {
        ConsoleCircuitKind::MoogLadder24 => FilterCircuitModel::MoogLadder24,
        ConsoleCircuitKind::Ms20SallenKey => FilterCircuitModel::Ms20SallenKey,
        ConsoleCircuitKind::SemStateVariable => FilterCircuitModel::SemStateVariable,
        ConsoleCircuitKind::DiodeLadder303 => FilterCircuitModel::DiodeLadder303,
        ConsoleCircuitKind::TripleFormantVowel => FilterCircuitModel::TripleFormantVowel,
    }
}

#[must_use]
pub const fn map_response_core_to_console(response: FilterResponseMode) -> ConsoleResponseKind {
    match response {
        FilterResponseMode::LowPass => ConsoleResponseKind::LowPass,
        FilterResponseMode::HighPass => ConsoleResponseKind::HighPass,
        FilterResponseMode::BandPass => ConsoleResponseKind::BandPass,
        FilterResponseMode::Notch => ConsoleResponseKind::Notch,
    }
}

#[must_use]
pub const fn map_response_console_to_core(response: ConsoleResponseKind) -> FilterResponseMode {
    match response {
        ConsoleResponseKind::LowPass => FilterResponseMode::LowPass,
        ConsoleResponseKind::HighPass => FilterResponseMode::HighPass,
        ConsoleResponseKind::BandPass => FilterResponseMode::BandPass,
        ConsoleResponseKind::Notch => FilterResponseMode::Notch,
    }
}

#[must_use]
pub const fn map_routing_core_to_console(routing: FilterRoutingTopology) -> ConsoleRoutingKind {
    match routing {
        FilterRoutingTopology::Serial => ConsoleRoutingKind::Serial,
        FilterRoutingTopology::Parallel => ConsoleRoutingKind::Parallel,
        FilterRoutingTopology::DualStereoSplit => ConsoleRoutingKind::DualStereoSplit,
        FilterRoutingTopology::MidSideMatrix => ConsoleRoutingKind::MidSideMatrix,
    }
}

#[must_use]
pub const fn map_routing_console_to_core(routing: ConsoleRoutingKind) -> FilterRoutingTopology {
    match routing {
        ConsoleRoutingKind::Serial => FilterRoutingTopology::Serial,
        ConsoleRoutingKind::Parallel => FilterRoutingTopology::Parallel,
        ConsoleRoutingKind::DualStereoSplit => FilterRoutingTopology::DualStereoSplit,
        ConsoleRoutingKind::MidSideMatrix => FilterRoutingTopology::MidSideMatrix,
    }
}

#[must_use]
pub const fn map_slot_core_to_console(slot: AbSlot) -> ConsoleAbSlot {
    match slot {
        AbSlot::SlotA => ConsoleAbSlot::SlotA,
        AbSlot::SlotB => ConsoleAbSlot::SlotB,
    }
}

#[must_use]
pub const fn map_slot_console_to_core(slot: ConsoleAbSlot) -> AbSlot {
    match slot {
        ConsoleAbSlot::SlotA => AbSlot::SlotA,
        ConsoleAbSlot::SlotB => AbSlot::SlotB,
    }
}

pub struct AnalogFilterbankLockFreeBridge {
    param_revision: AtomicU64,
    telemetry_sequence: AtomicU64,
    envelope_level_bits: AtomicU32,
    lfo_value_l_bits: AtomicU32,
    input_peak_l_bits: AtomicU32,
    input_peak_r_bits: AtomicU32,
    output_peak_l_bits: AtomicU32,
    output_peak_r_bits: AtomicU32,
    active_step: AtomicU8,
}

impl Default for AnalogFilterbankLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl AnalogFilterbankLockFreeBridge {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            param_revision: AtomicU64::new(0),
            telemetry_sequence: AtomicU64::new(0),
            envelope_level_bits: AtomicU32::new(0),
            lfo_value_l_bits: AtomicU32::new(0),
            input_peak_l_bits: AtomicU32::new(0),
            input_peak_r_bits: AtomicU32::new(0),
            output_peak_l_bits: AtomicU32::new(0),
            output_peak_r_bits: AtomicU32::new(0),
            active_step: AtomicU8::new(0),
        }
    }

    pub fn notify_param_change(&self) -> u64 {
        self.param_revision.fetch_add(1, Ordering::Release) + 1
    }

    #[must_use]
    pub fn param_revision(&self) -> u64 {
        self.param_revision.load(Ordering::Acquire)
    }

    pub fn publish_meter_rt(&self, snapshot: &AnalogFilterMeterSnapshot) {
        self.envelope_level_bits
            .store(snapshot.envelope_level.to_bits(), Ordering::Relaxed);
        self.lfo_value_l_bits
            .store(snapshot.lfo_value_l.to_bits(), Ordering::Relaxed);
        self.input_peak_l_bits
            .store(snapshot.input_peak_l.to_bits(), Ordering::Relaxed);
        self.input_peak_r_bits
            .store(snapshot.input_peak_r.to_bits(), Ordering::Relaxed);
        self.output_peak_l_bits
            .store(snapshot.output_peak_l.to_bits(), Ordering::Relaxed);
        self.output_peak_r_bits
            .store(snapshot.output_peak_r.to_bits(), Ordering::Relaxed);
        self.active_step
            .store(snapshot.active_step, Ordering::Relaxed);
        self.telemetry_sequence.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn telemetry_sequence(&self) -> u64 {
        self.telemetry_sequence.load(Ordering::Acquire)
    }

    pub fn apply_atomic_meters_to_canvas(&self, canvas: &mut AnalogFilterCanvasViewState) {
        let _seq = self.telemetry_sequence.load(Ordering::Acquire);
        let env = f32::from_bits(self.envelope_level_bits.load(Ordering::Relaxed));
        let lfo = f32::from_bits(self.lfo_value_l_bits.load(Ordering::Relaxed));
        let in_l = f32::from_bits(self.input_peak_l_bits.load(Ordering::Relaxed));
        let in_r = f32::from_bits(self.input_peak_r_bits.load(Ordering::Relaxed));
        let out_l = f32::from_bits(self.output_peak_l_bits.load(Ordering::Relaxed));
        let out_r = f32::from_bits(self.output_peak_r_bits.load(Ordering::Relaxed));
        canvas.envelope_level = if env.is_finite() {
            env.clamp(0.0, 1.0)
        } else {
            0.0
        };
        canvas.lfo_value = if lfo.is_finite() {
            lfo.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        canvas.input_peak_l = if in_l.is_finite() {
            in_l.clamp(0.0, 1.0)
        } else {
            0.0
        };
        canvas.input_peak_r = if in_r.is_finite() {
            in_r.clamp(0.0, 1.0)
        } else {
            0.0
        };
        canvas.output_peak_l = if out_l.is_finite() {
            out_l.clamp(0.0, 1.0)
        } else {
            0.0
        };
        canvas.output_peak_r = if out_r.is_finite() {
            out_r.clamp(0.0, 1.0)
        } else {
            0.0
        };
        canvas.active_step = self
            .active_step
            .load(Ordering::Relaxed)
            .min((ANAFILT_CANVAS_STEP_COUNT - 1) as u8);
    }
}

pub fn feed_meter_snapshot_to_canvas(
    snapshot: &AnalogFilterMeterSnapshot,
    canvas: &mut AnalogFilterCanvasViewState,
) {
    for bin in 0..ANAFILT_CANVAS_RESPONSE_BINS {
        let db = snapshot.response_curve_db[bin];
        canvas.combined_response_db[bin] = if db.is_finite() {
            db.clamp(-24.0, 24.0)
        } else {
            0.0
        };
    }
    for idx in 0..ANAFILT_CANVAS_NODE_COUNT {
        let eff = snapshot.node_effective_cutoff_hz[idx];
        if eff.is_finite() {
            canvas.nodes[idx].effective_cutoff_hz = eff.clamp(20.0, 20_000.0);
        }
        let res = snapshot.node_effective_resonance[idx];
        if res.is_finite() {
            canvas.nodes[idx].resonance = res.clamp(0.0, 0.99);
        }
    }
    canvas.envelope_level = if snapshot.envelope_level.is_finite() {
        snapshot.envelope_level.clamp(0.0, 1.0)
    } else {
        0.0
    };
    canvas.lfo_value = if snapshot.lfo_value_l.is_finite() {
        snapshot.lfo_value_l.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    canvas.active_step = snapshot
        .active_step
        .min((ANAFILT_CANVAS_STEP_COUNT - 1) as u8);
    canvas.input_peak_l = if snapshot.input_peak_l.is_finite() {
        snapshot.input_peak_l.clamp(0.0, 1.0)
    } else {
        0.0
    };
    canvas.input_peak_r = if snapshot.input_peak_r.is_finite() {
        snapshot.input_peak_r.clamp(0.0, 1.0)
    } else {
        0.0
    };
    canvas.output_peak_l = if snapshot.output_peak_l.is_finite() {
        snapshot.output_peak_l.clamp(0.0, 1.0)
    } else {
        0.0
    };
    canvas.output_peak_r = if snapshot.output_peak_r.is_finite() {
        snapshot.output_peak_r.clamp(0.0, 1.0)
    } else {
        0.0
    };
}

pub fn sync_views_from_core_state(
    core: &AnalogFilterbankStudioState,
    canvas: &mut AnalogFilterCanvasViewState,
    console: &mut AnalogFilterConsoleViewState,
    sample_rate_hz: f64,
) {
    let engine = core.active_engine();
    let sel = usize::from(core.selected_node).min(ANAFILT_NODE_COUNT - 1);
    let sel_node = &engine.nodes[sel];

    canvas.selected_node = sel as u8;
    canvas.step_seq_enabled = engine.sequencer.enabled;
    canvas.step_values = engine.sequencer.steps;
    for idx in 0..ANAFILT_CANVAS_NODE_COUNT {
        let src = &engine.nodes[idx];
        canvas.nodes[idx] = FilterCanvasNodeState {
            enabled: src.enabled,
            cutoff_hz: src.cutoff_hz,
            effective_cutoff_hz: src.cutoff_hz,
            resonance: src.resonance,
            gain_db: src.gain_db,
            vowel_morph: src.vowel_morph,
        }
        .sanitized();
    }

    let response = evaluate_studio_response_128(core, sample_rate_hz);
    for (dst, &src_db) in canvas
        .combined_response_db
        .iter_mut()
        .zip(response.combined_mag_db.iter())
    {
        *dst = if src_db.is_finite() {
            src_db.clamp(-24.0, 24.0)
        } else {
            0.0
        };
    }
    canvas.mod_preview = predict_studio_modulation_preview_64(core);

    let preset_id = engine.active_preset_id % (COMMERCIAL_ANAFILT_PRESET_COUNT as u16);
    console.active_preset_id = preset_id;
    console.active_category_index = (preset_id / 4) as u8;
    console.active_slot = map_slot_core_to_console(core.active_slot);
    console.routing = map_routing_core_to_console(engine.routing);
    console.selected_node = sel as u8;
    for idx in 0..ANAFILT_NODE_COUNT {
        console.node_enabled[idx] = engine.nodes[idx].enabled;
    }
    console.circuit = map_circuit_core_to_console(sel_node.circuit);
    console.response = map_response_core_to_console(sel_node.response);
    console.env_enabled = engine.envelope.enabled;
    console.lfo_enabled = engine.lfo.enabled;
    console.step_enabled = engine.sequencer.enabled;
    console.cutoff_hz = sel_node.cutoff_hz;
    console.resonance = sel_node.resonance;
    console.drive_db = sel_node.drive_db;
    console.feedback_amount = engine.feedback_amount;
    console.envelope_depth = sel_node.env_mod_depth;
    console.dry_wet_mix = engine.dry_wet_mix;
}

pub fn apply_canvas_action_to_core(
    core: &mut AnalogFilterbankStudioState,
    action: AnalogFilterCanvasAction,
) {
    match action {
        AnalogFilterCanvasAction::SelectNode(idx) => {
            core.selected_node = idx.min((ANAFILT_NODE_COUNT - 1) as u8);
        }
        AnalogFilterCanvasAction::DragNodeCutoffResonance {
            node_index,
            cutoff_hz,
            resonance,
        } => {
            let idx = usize::from(node_index).min(ANAFILT_NODE_COUNT - 1);
            core.selected_node = idx as u8;
            let node = &mut core.active_engine_mut().nodes[idx];
            if cutoff_hz.is_finite() {
                node.cutoff_hz = cutoff_hz.clamp(20.0, 20_000.0);
            }
            if resonance.is_finite() {
                node.resonance = resonance.clamp(0.0, 0.99);
            }
        }
        AnalogFilterCanvasAction::SetStepValue { step_index, value } => {
            let idx = usize::from(step_index).min(ANAFILT_STEP_COUNT - 1);
            let engine = core.active_engine_mut();
            engine.sequencer.steps[idx] = if value.is_finite() {
                value.clamp(-1.0, 1.0)
            } else {
                0.0
            };
        }
        AnalogFilterCanvasAction::DragVowelMorph(morph) => {
            let sel = usize::from(core.selected_node).min(ANAFILT_NODE_COUNT - 1);
            let node = &mut core.active_engine_mut().nodes[sel];
            if morph.is_finite() {
                node.vowel_morph = morph.clamp(0.0, 4.0);
            }
        }
    }
    core.sanitize();
}

pub fn apply_console_action_to_core(
    core: &mut AnalogFilterbankStudioState,
    action: AnalogFilterConsoleAction,
) {
    let sel = usize::from(core.selected_node).min(ANAFILT_NODE_COUNT - 1);
    match action {
        AnalogFilterConsoleAction::SelectCategory(cat) => {
            let preset_id = u16::from(cat % 6) * 4;
            let _ = apply_commercial_preset_to_studio(core, preset_id);
        }
        AnalogFilterConsoleAction::PrevPreset => {
            let total = COMMERCIAL_ANAFILT_PRESET_COUNT as u16;
            let cur = core.active_engine().active_preset_id % total;
            let next = (cur + total - 1) % total;
            let _ = apply_commercial_preset_to_studio(core, next);
        }
        AnalogFilterConsoleAction::NextPreset => {
            let total = COMMERCIAL_ANAFILT_PRESET_COUNT as u16;
            let next = (core.active_engine().active_preset_id + 1) % total;
            let _ = apply_commercial_preset_to_studio(core, next);
        }
        AnalogFilterConsoleAction::SwitchAbSlot(slot) => {
            core.switch_slot(map_slot_console_to_core(slot));
        }
        AnalogFilterConsoleAction::CopyActiveSlotToOther => {
            core.copy_active_to_inactive();
        }
        AnalogFilterConsoleAction::SelectRouting(routing) => {
            core.active_engine_mut().routing = map_routing_console_to_core(routing);
        }
        AnalogFilterConsoleAction::SelectNode(idx) => {
            core.selected_node = idx.min((ANAFILT_NODE_COUNT - 1) as u8);
        }
        AnalogFilterConsoleAction::ToggleNodeEnabled(idx) => {
            let slot = usize::from(idx).min(ANAFILT_NODE_COUNT - 1);
            let node = &mut core.active_engine_mut().nodes[slot];
            node.enabled = !node.enabled;
        }
        AnalogFilterConsoleAction::SelectCircuit(circuit) => {
            core.active_engine_mut().nodes[sel].circuit = map_circuit_console_to_core(circuit);
        }
        AnalogFilterConsoleAction::SelectResponse(response) => {
            core.active_engine_mut().nodes[sel].response = map_response_console_to_core(response);
        }
        AnalogFilterConsoleAction::ToggleEnvelopeMod => {
            let env = &mut core.active_engine_mut().envelope;
            env.enabled = !env.enabled;
        }
        AnalogFilterConsoleAction::ToggleLfoMod => {
            let lfo = &mut core.active_engine_mut().lfo;
            lfo.enabled = !lfo.enabled;
        }
        AnalogFilterConsoleAction::ToggleStepSeqMod => {
            let seq = &mut core.active_engine_mut().sequencer;
            seq.enabled = !seq.enabled;
        }
        AnalogFilterConsoleAction::AdjustKnob { knob, normalized } => {
            let value = knob.from_normalized(normalized);
            apply_knob_value_to_core(core, sel, knob, value);
        }
        AnalogFilterConsoleAction::ResetKnob(knob) => {
            apply_knob_value_to_core(core, sel, knob, knob.default_value());
        }
    }
    core.sanitize();
}

fn apply_knob_value_to_core(
    core: &mut AnalogFilterbankStudioState,
    sel: usize,
    knob: ConsoleKnobId,
    value: f32,
) {
    let engine = core.active_engine_mut();
    match knob {
        ConsoleKnobId::CutoffHz => engine.nodes[sel].cutoff_hz = value,
        ConsoleKnobId::Resonance => engine.nodes[sel].resonance = value,
        ConsoleKnobId::AnalogDriveDb => engine.nodes[sel].drive_db = value,
        ConsoleKnobId::FeedbackAmount => engine.feedback_amount = value,
        ConsoleKnobId::EnvelopeDepth => engine.nodes[sel].env_mod_depth = value,
        ConsoleKnobId::DryWetMix => engine.dry_wet_mix = value,
    }
}

pub fn dispatch_canvas_action_bridged(
    project: &mut Project,
    core: &mut AnalogFilterbankStudioState,
    canvas: &mut AnalogFilterCanvasViewState,
    console: &mut AnalogFilterConsoleViewState,
    bridge: &AnalogFilterbankLockFreeBridge,
    action: AnalogFilterCanvasAction,
    sample_rate_hz: f64,
) -> Result<u64, AnalogFilterModelError> {
    apply_canvas_action_to_core(core, action);
    sync_views_from_core_state(core, canvas, console, sample_rate_hz);
    let checksum = save_project_analog_filterbank_state(project, core)?;
    let _ = bridge.notify_param_change();
    Ok(checksum)
}

pub fn dispatch_console_action_bridged(
    project: &mut Project,
    core: &mut AnalogFilterbankStudioState,
    canvas: &mut AnalogFilterCanvasViewState,
    console: &mut AnalogFilterConsoleViewState,
    bridge: &AnalogFilterbankLockFreeBridge,
    action: AnalogFilterConsoleAction,
    sample_rate_hz: f64,
) -> Result<u64, AnalogFilterModelError> {
    apply_console_action_to_core(core, action);
    sync_views_from_core_state(core, canvas, console, sample_rate_hz);
    let checksum = save_project_analog_filterbank_state(project, core)?;
    let _ = bridge.notify_param_change();
    Ok(checksum)
}
