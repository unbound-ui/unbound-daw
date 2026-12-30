use unbound_daw_core::analog_filterbank_model::{
    ANAFILT_NODE_COUNT, AnalogFilterbankEngineState, AnalogFilterbankStudioState,
    FilterCircuitModel, FilterNodeConfig, FilterResponseMode, FilterRoutingTopology,
    ModLfoWaveform,
};

use crate::BLOCK_FRAMES;
use crate::analog_filterbank_dsp::{
    AnalogFilterMeterSnapshot, AnalogFilterbankDsp, DSP_FILTER_NODE_COUNT, DspFilterCircuit,
    DspFilterNodeParams, DspFilterResponse, DspFilterRouting, DspFilterbankParams, DspLfoWaveform,
};
use crate::smoother::flush_denormal;

const fn param_hash(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

const HASH_ROUTING: u64 = param_hash("routing");
const HASH_CIRCUIT_MODEL: u64 = param_hash("circuit_model");
const HASH_RESPONSE_MODE: u64 = param_hash("response_mode");
const HASH_CUTOFF_HZ: u64 = param_hash("cutoff_hz");
const HASH_RESONANCE: u64 = param_hash("resonance");
const HASH_DRIVE_DB: u64 = param_hash("drive_db");
const HASH_VOWEL_MORPH: u64 = param_hash("vowel_morph");
const HASH_FEEDBACK_AMOUNT: u64 = param_hash("feedback_amount");
const HASH_ENV_MOD_DEPTH: u64 = param_hash("env_mod_depth");
const HASH_LFO_RATE_HZ: u64 = param_hash("lfo_rate_hz");
const HASH_LFO_MOD_DEPTH: u64 = param_hash("lfo_mod_depth");
const HASH_STEP_MOD_DEPTH: u64 = param_hash("step_mod_depth");
const HASH_DRY_WET_MIX: u64 = param_hash("dry_wet_mix");

const SYNC_DIVISION_BEATS: [f64; 16] = [
    16.0, 8.0, 4.0, 2.0, 1.0, 0.75, 0.5, 0.375, 0.25, 0.1875, 0.125, 0.0625, 1.5, 3.0, 6.0, 12.0,
];

#[must_use]
pub const fn map_circuit_to_dsp(circuit: FilterCircuitModel) -> DspFilterCircuit {
    match circuit {
        FilterCircuitModel::MoogLadder24 => DspFilterCircuit::MoogLadder24,
        FilterCircuitModel::Ms20SallenKey => DspFilterCircuit::Ms20SallenKey,
        FilterCircuitModel::SemStateVariable => DspFilterCircuit::SemStateVariable,
        FilterCircuitModel::DiodeLadder303 => DspFilterCircuit::DiodeLadder303,
        FilterCircuitModel::TripleFormantVowel => DspFilterCircuit::TripleFormantVowel,
    }
}

#[must_use]
pub const fn map_response_to_dsp(response: FilterResponseMode) -> DspFilterResponse {
    match response {
        FilterResponseMode::LowPass => DspFilterResponse::LowPass,
        FilterResponseMode::HighPass => DspFilterResponse::HighPass,
        FilterResponseMode::BandPass => DspFilterResponse::BandPass,
        FilterResponseMode::Notch => DspFilterResponse::Notch,
    }
}

#[must_use]
pub const fn map_routing_to_dsp(routing: FilterRoutingTopology) -> DspFilterRouting {
    match routing {
        FilterRoutingTopology::Serial => DspFilterRouting::Serial,
        FilterRoutingTopology::Parallel => DspFilterRouting::Parallel,
        FilterRoutingTopology::DualStereoSplit => DspFilterRouting::DualStereoSplit,
        FilterRoutingTopology::MidSideMatrix => DspFilterRouting::MidSideMatrix,
    }
}

#[must_use]
pub const fn map_lfo_to_dsp(waveform: ModLfoWaveform) -> DspLfoWaveform {
    match waveform {
        ModLfoWaveform::Sine => DspLfoWaveform::Sine,
        ModLfoWaveform::Triangle => DspLfoWaveform::Triangle,
        ModLfoWaveform::Sawtooth => DspLfoWaveform::Sawtooth,
        ModLfoWaveform::Square => DspLfoWaveform::Square,
        ModLfoWaveform::SampleHold => DspLfoWaveform::SampleHold,
    }
}

#[must_use]
pub fn tempo_division_to_hz(bpm: f64, division_index: u8) -> f32 {
    let safe_bpm = if bpm.is_finite() {
        bpm.clamp(20.0, 300.0)
    } else {
        120.0
    };
    let idx = usize::from(division_index).min(SYNC_DIVISION_BEATS.len() - 1);
    let beats_per_cycle = SYNC_DIVISION_BEATS[idx];
    let hz = (safe_bpm / 60.0) / beats_per_cycle;
    (hz as f32).clamp(0.05, 40.0)
}

#[must_use]
pub fn map_node_to_dsp(node: &FilterNodeConfig) -> DspFilterNodeParams {
    DspFilterNodeParams {
        enabled: node.enabled,
        circuit: map_circuit_to_dsp(node.circuit),
        response: map_response_to_dsp(node.response),
        cutoff_hz: node.cutoff_hz,
        resonance: node.resonance,
        drive_db: node.drive_db,
        sem_morph: node.sem_morph,
        vowel_morph: node.vowel_morph,
        pan: node.pan,
        gain_db: node.gain_db,
        env_mod_depth: node.env_mod_depth,
        lfo_mod_depth: node.lfo_mod_depth,
        step_mod_depth: node.step_mod_depth,
    }
}

#[must_use]
pub fn map_core_engine_to_dsp_params(
    engine: &AnalogFilterbankEngineState,
    tempo_bpm: f64,
) -> DspFilterbankParams {
    let mut nodes = [DspFilterNodeParams::default(); DSP_FILTER_NODE_COUNT];
    for (idx, slot) in nodes.iter_mut().enumerate() {
        if idx < ANAFILT_NODE_COUNT {
            *slot = map_node_to_dsp(&engine.nodes[idx]);
        }
    }
    let lfo_rate_hz = if engine.lfo.tempo_sync {
        tempo_division_to_hz(tempo_bpm, engine.lfo.sync_division_index)
    } else {
        engine.lfo.rate_hz
    };
    let step_rate_hz = tempo_division_to_hz(tempo_bpm, engine.sequencer.rate_division_index);
    DspFilterbankParams {
        routing: map_routing_to_dsp(engine.routing),
        nodes,
        feedback_amount: engine.feedback_amount,
        input_gain_db: engine.input_gain_db,
        output_trim_db: engine.output_trim_db,
        dry_wet_mix: engine.dry_wet_mix,
        env_enabled: engine.envelope.enabled,
        env_attack_ms: engine.envelope.attack_ms,
        env_release_ms: engine.envelope.release_ms,
        env_sensitivity: engine.envelope.sensitivity,
        env_hp_hz: engine.envelope.sidechain_highpass_hz,
        lfo_enabled: engine.lfo.enabled,
        lfo_waveform: map_lfo_to_dsp(engine.lfo.waveform),
        lfo_rate_hz,
        lfo_stereo_phase_deg: engine.lfo.stereo_phase_deg,
        step_enabled: engine.sequencer.enabled,
        step_active_count: engine.sequencer.active_steps,
        step_rate_hz,
        step_glide_ms: engine.sequencer.glide_ms,
        step_swing: engine.sequencer.swing,
        steps: engine.sequencer.steps,
    }
}

#[must_use]
pub fn map_core_studio_to_dsp_params(
    studio: &AnalogFilterbankStudioState,
    tempo_bpm: f64,
) -> DspFilterbankParams {
    map_core_engine_to_dsp_params(studio.active_engine(), tempo_bpm)
}

#[derive(Debug, Clone)]
pub struct AnalogFilterbankStudioProcessor {
    dsp: AnalogFilterbankDsp,
    params: DspFilterbankParams,
    tempo_bpm: f64,
    lfo_tempo_sync: bool,
    lfo_sync_division_index: u8,
    step_rate_division_index: u8,
    scratch_in_l: [f32; BLOCK_FRAMES],
    scratch_in_r: [f32; BLOCK_FRAMES],
    scratch_out_l: [f32; BLOCK_FRAMES],
    scratch_out_r: [f32; BLOCK_FRAMES],
}

impl AnalogFilterbankStudioProcessor {
    #[must_use]
    pub fn new(sample_rate_hz: f64) -> Self {
        let default_state = AnalogFilterbankStudioState::default();
        let params = map_core_studio_to_dsp_params(&default_state, 120.0);
        let mut dsp = AnalogFilterbankDsp::new(sample_rate_hz as f32);
        dsp.set_params(&params);
        Self {
            dsp,
            params,
            tempo_bpm: 120.0,
            lfo_tempo_sync: default_state.active_engine().lfo.tempo_sync,
            lfo_sync_division_index: default_state.active_engine().lfo.sync_division_index,
            step_rate_division_index: default_state.active_engine().sequencer.rate_division_index,
            scratch_in_l: [0.0; BLOCK_FRAMES],
            scratch_in_r: [0.0; BLOCK_FRAMES],
            scratch_out_l: [0.0; BLOCK_FRAMES],
            scratch_out_r: [0.0; BLOCK_FRAMES],
        }
    }

    #[must_use]
    pub fn from_core_state(
        sample_rate_hz: f64,
        state: &AnalogFilterbankStudioState,
        tempo_bpm: f64,
    ) -> Self {
        let mut proc = Self::new(sample_rate_hz);
        proc.tempo_bpm = if tempo_bpm.is_finite() {
            tempo_bpm.clamp(20.0, 300.0)
        } else {
            120.0
        };
        proc.apply_core_state(state);
        proc
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        self.dsp.set_sample_rate(sample_rate_hz as f32);
    }

    pub fn reset(&mut self) {
        self.dsp.reset();
    }

    pub fn apply_core_state(&mut self, state: &AnalogFilterbankStudioState) {
        let engine = state.active_engine();
        self.lfo_tempo_sync = engine.lfo.tempo_sync;
        self.lfo_sync_division_index = engine.lfo.sync_division_index;
        self.step_rate_division_index = engine.sequencer.rate_division_index;
        self.params = map_core_engine_to_dsp_params(engine, self.tempo_bpm);
        self.dsp.set_params(&self.params);
    }

    pub fn apply_dsp_params(&mut self, params: &DspFilterbankParams) {
        self.params = params.clone();
        self.dsp.set_params(&self.params);
    }

    pub fn set_tempo_bpm(&mut self, bpm: f64) {
        if !bpm.is_finite() {
            return;
        }
        self.tempo_bpm = bpm.clamp(20.0, 300.0);
        if self.lfo_tempo_sync {
            self.params.lfo_rate_hz =
                tempo_division_to_hz(self.tempo_bpm, self.lfo_sync_division_index);
        }
        self.params.step_rate_hz =
            tempo_division_to_hz(self.tempo_bpm, self.step_rate_division_index);
        self.dsp.set_params(&self.params);
    }

    #[must_use]
    pub fn meter_snapshot(&self) -> AnalogFilterMeterSnapshot {
        self.dsp.meter_snapshot()
    }

    #[must_use]
    pub const fn params(&self) -> &DspFilterbankParams {
        &self.params
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let v = value as f32;
        let matched = match param_hash {
            HASH_CUTOFF_HZ => {
                self.params.nodes[0].cutoff_hz = v.clamp(20.0, 20_000.0);
                true
            }
            HASH_RESONANCE => {
                self.params.nodes[0].resonance = v.clamp(0.0, 0.99);
                true
            }
            HASH_DRIVE_DB => {
                self.params.nodes[0].drive_db = v.clamp(0.0, 24.0);
                true
            }
            HASH_VOWEL_MORPH => {
                self.params.nodes[0].vowel_morph = v.clamp(0.0, 4.0);
                true
            }
            HASH_FEEDBACK_AMOUNT => {
                self.params.feedback_amount = v.clamp(-0.85, 0.85);
                true
            }
            HASH_ENV_MOD_DEPTH => {
                self.params.nodes[0].env_mod_depth = v.clamp(-1.0, 1.0);
                self.params.env_enabled = self.params.nodes[0].env_mod_depth.abs() > 0.001;
                true
            }
            HASH_LFO_RATE_HZ => {
                self.lfo_tempo_sync = false;
                self.params.lfo_rate_hz = v.clamp(0.05, 20.0);
                true
            }
            HASH_LFO_MOD_DEPTH => {
                self.params.nodes[0].lfo_mod_depth = v.clamp(-1.0, 1.0);
                self.params.lfo_enabled = self.params.nodes[0].lfo_mod_depth.abs() > 0.001;
                true
            }
            HASH_STEP_MOD_DEPTH => {
                self.params.nodes[0].step_mod_depth = v.clamp(-1.0, 1.0);
                self.params.step_enabled = self.params.nodes[0].step_mod_depth.abs() > 0.001;
                true
            }
            HASH_DRY_WET_MIX => {
                self.params.dry_wet_mix = v.clamp(0.0, 1.0);
                true
            }
            _ => false,
        };
        if matched {
            self.dsp.set_params(&self.params);
        }
        matched
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: u16) -> bool {
        let matched = match param_hash {
            HASH_ROUTING => {
                self.params.routing = match index {
                    0 => DspFilterRouting::Serial,
                    1 => DspFilterRouting::Parallel,
                    2 => DspFilterRouting::DualStereoSplit,
                    3 => DspFilterRouting::MidSideMatrix,
                    _ => return false,
                };
                true
            }
            HASH_CIRCUIT_MODEL => {
                self.params.nodes[0].circuit = match index {
                    0 => DspFilterCircuit::MoogLadder24,
                    1 => DspFilterCircuit::Ms20SallenKey,
                    2 => DspFilterCircuit::SemStateVariable,
                    3 => DspFilterCircuit::DiodeLadder303,
                    4 => DspFilterCircuit::TripleFormantVowel,
                    _ => return false,
                };
                true
            }
            HASH_RESPONSE_MODE => {
                self.params.nodes[0].response = match index {
                    0 => DspFilterResponse::LowPass,
                    1 => DspFilterResponse::HighPass,
                    2 => DspFilterResponse::BandPass,
                    3 => DspFilterResponse::Notch,
                    _ => return false,
                };
                true
            }
            _ => false,
        };
        if matched {
            self.dsp.set_params(&self.params);
        }
        matched
    }

    pub fn process_range(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
        start: usize,
        end: usize,
    ) {
        let limit = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        let safe_end = end.min(limit);
        if start >= safe_end {
            return;
        }

        let mut offset = start;
        while offset < safe_end {
            let chunk = (safe_end - offset).min(BLOCK_FRAMES);
            for i in 0..chunk {
                let sl = in_l[offset + i];
                let sr = in_r[offset + i];
                self.scratch_in_l[i] = if sl.is_finite() {
                    flush_denormal(sl) as f32
                } else {
                    0.0
                };
                self.scratch_in_r[i] = if sr.is_finite() {
                    flush_denormal(sr) as f32
                } else {
                    0.0
                };
            }
            self.dsp.process_stereo_block(
                &self.scratch_in_l[..chunk],
                &self.scratch_in_r[..chunk],
                &mut self.scratch_out_l[..chunk],
                &mut self.scratch_out_r[..chunk],
            );
            for i in 0..chunk {
                let ol = f64::from(self.scratch_out_l[i]);
                let or = f64::from(self.scratch_out_r[i]);
                out_l[offset + i] = if ol.is_finite() {
                    flush_denormal(ol)
                } else {
                    0.0
                };
                out_r[offset + i] = if or.is_finite() {
                    flush_denormal(or)
                } else {
                    0.0
                };
            }
            offset += chunk;
        }
    }

    pub fn process_range_f32(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        start: usize,
        end: usize,
    ) {
        let limit = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        let safe_end = end.min(limit);
        if start >= safe_end {
            return;
        }

        let mut offset = start;
        while offset < safe_end {
            let chunk = (safe_end - offset).min(BLOCK_FRAMES);
            for i in 0..chunk {
                let sl = in_l[offset + i];
                let sr = in_r[offset + i];
                self.scratch_in_l[i] = if sl.is_finite() {
                    flush_denormal(f64::from(sl)) as f32
                } else {
                    0.0
                };
                self.scratch_in_r[i] = if sr.is_finite() {
                    flush_denormal(f64::from(sr)) as f32
                } else {
                    0.0
                };
            }
            self.dsp.process_stereo_block(
                &self.scratch_in_l[..chunk],
                &self.scratch_in_r[..chunk],
                &mut self.scratch_out_l[..chunk],
                &mut self.scratch_out_r[..chunk],
            );
            for i in 0..chunk {
                let ol = self.scratch_out_l[i];
                let or = self.scratch_out_r[i];
                out_l[offset + i] = if ol.is_finite() {
                    flush_denormal(f64::from(ol)) as f32
                } else {
                    0.0
                };
                out_r[offset + i] = if or.is_finite() {
                    flush_denormal(f64::from(or)) as f32
                } else {
                    0.0
                };
            }
            offset += chunk;
        }
    }

    pub fn process_offline_stereo(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let frames = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        self.process_range_f32(in_l, in_r, out_l, out_r, 0, frames);
    }
}
