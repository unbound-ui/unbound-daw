use unbound_daw_core::fm_additive_studio_bridge::{
    compile_model_patch, default_factory_fm_additive_patch,
};
use unbound_daw_core::fm_additive_synth_model::{
    FmAdditivePatch, FmModulationMode as CoreModMode, MsegLoopMode as CoreLoopMode,
    MsegTarget as CoreMsegTarget, OperatorFreqMode as CoreFreqMode,
    OperatorWaveform as CoreWaveform, OversampleFactor as CoreOversample,
};
use unbound_daw_core::fm_harmonic_resynth_planner::{
    CompiledFmAdditivePlan, PlannerModulationMode, PlannerMsegLoopMode, PlannerMsegTarget,
    PlannerOperatorFreqMode, PlannerOperatorWaveform, PlannerOversampleFactor,
};

use crate::fm_additive_synth_dsp::{
    AdditiveHarmonicPlan, FM_MAX_VOICES, FmAdditiveCompiledPlan, FmAdditiveMeterSnapshot,
    FmAdditiveSynthEngine, FmModulationMode, FmOperatorPlan, FmRoutingMatrixPlan, FmSynthEvent,
    MsegChannelPlan, MsegLoopMode, MsegPoint, MsegTarget, OperatorFreqMode, OperatorWaveform,
    OversampleFactor,
};
use crate::numeric_stability::sanitize_and_flush_f32;
use crate::{BLOCK_FRAMES, RenderSeed};

const fn fnv1a_64_const(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut idx = 0usize;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        idx += 1;
    }
    hash
}

const HASH_OVERSAMPLE: u64 = fnv1a_64_const(b"oversample");
const HASH_POLYPHONY_LIMIT: u64 = fnv1a_64_const(b"polyphony_limit");
const HASH_MASTER_GAIN_DB: u64 = fnv1a_64_const(b"master_gain_db");
const HASH_ADDITIVE_MIX: u64 = fnv1a_64_const(b"additive_mix");
const HASH_PRISM_AMOUNT: u64 = fnv1a_64_const(b"prism_amount");
const HASH_INHARM: u64 = fnv1a_64_const(b"inharmonicity");
const HASH_FORMANT_SHIFT: u64 = fnv1a_64_const(b"formant_shift_semitones");
const HASH_FORMANT_Q: u64 = fnv1a_64_const(b"formant_q");
const HASH_TILT_DB: u64 = fnv1a_64_const(b"tilt_db_per_oct");
const HASH_ODD_EVEN: u64 = fnv1a_64_const(b"odd_even_balance");
const HASH_OP0_RATIO: u64 = fnv1a_64_const(b"op0_ratio");
const HASH_OP0_FEEDBACK: u64 = fnv1a_64_const(b"op0_feedback");
const HASH_OP1_TO_OP0_DEPTH: u64 = fnv1a_64_const(b"op1_to_op0_depth");

#[must_use]
pub fn compiled_plan_to_dsp_plan(
    compiled: &CompiledFmAdditivePlan,
    tempo_bpm: f32,
) -> FmAdditiveCompiledPlan {
    let p = &compiled.patch;
    let operators = std::array::from_fn(|idx| {
        let op = p.operators[idx];
        FmOperatorPlan {
            enabled: op.enabled,
            waveform: map_planner_waveform(op.waveform),
            mod_mode: map_planner_mod_mode(op.mod_mode),
            freq_mode: map_planner_freq_mode(op.freq_mode),
            ratio: op.ratio,
            fixed_hz: op.fixed_hz,
            detune_cents: op.detune_cents,
            phase_offset_norm: op.phase_offset_norm,
            output_level: op.output_level,
            pan: op.pan,
            self_feedback: op.self_feedback,
            feedback_damping: (0.5 + op.feedback_damping.clamp(0.0, 1.0) * 2.0).clamp(0.5, 2.5),
            velocity_sensitivity: op.velocity_sensitivity,
            key_tracking: op.key_tracking,
        }
    });

    let matrix = FmRoutingMatrixPlan {
        mod_depths: p.matrix.mod_depths,
        carrier_mix: p.matrix.carrier_mix,
    };

    let additive = AdditiveHarmonicPlan {
        enabled: p.additive.enabled,
        mix_level: p.additive.mix_level,
        amplitudes: p.additive.amplitudes,
        phases_norm: p.additive.phases_norm,
        prism_amount: p.additive.prism_amount,
        inharmonicity: p.additive.inharmonicity,
        formant_shift_semitones: p.additive.formant_shift_semitones,
        formant_q: p.additive.formant_q,
        tilt_db_per_oct: p.additive.tilt_db_per_oct,
        odd_even_balance: p.additive.odd_even_balance,
    };

    let mseg_channels = std::array::from_fn(|idx| {
        let ch = &p.mseg_channels[idx];
        let points = std::array::from_fn(|pidx| {
            let pt = ch.points[pidx];
            MsegPoint {
                time_sec: pt.time_sec,
                level: pt.level,
                tension: pt.tension,
            }
        });
        MsegChannelPlan {
            enabled: ch.enabled,
            loop_mode: map_planner_loop_mode(ch.loop_mode),
            tempo_sync: ch.tempo_sync,
            point_count: ch.point_count,
            loop_start_idx: ch.loop_start_idx,
            loop_end_idx: ch.loop_end_idx,
            release_idx: ch.release_idx,
            points,
            target: map_planner_mseg_target(ch.target),
            depth: ch.depth,
        }
    });

    FmAdditiveCompiledPlan {
        oversample: map_planner_oversample(p.oversample),
        polyphony_limit: p.polyphony_limit.clamp(1, FM_MAX_VOICES as u8),
        master_gain_db: p.master_gain_db,
        tempo_bpm: if tempo_bpm.is_finite() {
            tempo_bpm.clamp(20.0, 300.0)
        } else {
            120.0
        },
        operators,
        matrix,
        additive,
        mseg_channels,
        nyquist_rolloff_hz: compiled.nyquist_rolloff_hz,
        plan_hash_fnv1a64: compiled.plan_hash_fnv1a64,
    }
    .sanitized()
}

#[must_use]
pub fn core_patch_to_dsp_plan(
    patch: &FmAdditivePatch,
    sample_rate_hz: u32,
    tempo_bpm: f32,
) -> FmAdditiveCompiledPlan {
    let compiled = compile_model_patch(patch, sample_rate_hz);
    let mut plan = compiled_plan_to_dsp_plan(&compiled, tempo_bpm);
    plan.oversample = map_core_oversample(patch.oversample);
    for (idx, op) in patch.operators.iter().enumerate() {
        plan.operators[idx].waveform = map_core_waveform(op.waveform);
        plan.operators[idx].mod_mode = map_core_mod_mode(op.mod_mode);
        plan.operators[idx].freq_mode = map_core_freq_mode(op.freq_mode);
        plan.operators[idx].feedback_damping = op.feedback_damping;
    }
    for (idx, ch) in patch.mseg_channels.iter().enumerate() {
        plan.mseg_channels[idx].loop_mode = map_core_loop_mode(ch.loop_mode);
        plan.mseg_channels[idx].target = map_core_mseg_target(ch.target);
    }
    plan.sanitized()
}

#[derive(Debug, Clone)]
pub struct FmAdditiveStudioProcessor {
    sample_rate_hz: u32,
    plan: FmAdditiveCompiledPlan,
    engine: Box<FmAdditiveSynthEngine>,
    last_telemetry: FmAdditiveMeterSnapshot,
}

impl FmAdditiveStudioProcessor {
    #[must_use]
    pub fn new(sample_rate_hz: f64, _seed: RenderSeed) -> Self {
        let sr = clamp_sample_rate(sample_rate_hz);
        let default_patch = default_factory_fm_additive_patch();
        let plan = core_patch_to_dsp_plan(&default_patch, sr, 120.0);
        let mut engine = Box::new(FmAdditiveSynthEngine::new(sr));
        engine.load_plan(&plan);
        Self {
            sample_rate_hz: sr,
            plan,
            engine,
            last_telemetry: FmAdditiveMeterSnapshot::default(),
        }
    }

    #[must_use]
    pub fn from_core_patch(sample_rate_hz: f64, seed: RenderSeed, patch: &FmAdditivePatch) -> Self {
        let mut proc = Self::new(sample_rate_hz, seed);
        proc.apply_core_patch(patch);
        proc
    }

    #[must_use]
    pub fn from_compiled_plan(
        sample_rate_hz: f64,
        seed: RenderSeed,
        compiled: &CompiledFmAdditivePlan,
    ) -> Self {
        let mut proc = Self::new(sample_rate_hz, seed);
        proc.apply_compiled_plan(compiled);
        proc
    }

    pub fn apply_core_patch(&mut self, patch: &FmAdditivePatch) {
        let plan = core_patch_to_dsp_plan(patch, self.sample_rate_hz, self.plan.tempo_bpm);
        self.plan = plan;
        self.engine.load_plan(&self.plan);
    }

    pub fn apply_compiled_plan(&mut self, compiled: &CompiledFmAdditivePlan) {
        let plan = compiled_plan_to_dsp_plan(compiled, self.plan.tempo_bpm);
        self.plan = plan;
        self.engine.load_plan(&self.plan);
    }

    pub fn load_dsp_plan(&mut self, plan: &FmAdditiveCompiledPlan) {
        self.plan = plan.sanitized();
        self.engine.load_plan(&self.plan);
    }

    #[must_use]
    pub const fn current_plan(&self) -> &FmAdditiveCompiledPlan {
        &self.plan
    }

    pub fn reset(&mut self) {
        self.engine.reset();
        self.last_telemetry = FmAdditiveMeterSnapshot::default();
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        let sr = clamp_sample_rate(sample_rate_hz);
        self.sample_rate_hz = sr;
        self.plan.nyquist_rolloff_hz = (sr as f32) * 0.45;
        *self.engine = FmAdditiveSynthEngine::new(sr);
        self.engine.load_plan(&self.plan);
        self.last_telemetry = FmAdditiveMeterSnapshot::default();
    }

    pub fn set_tempo_bpm(&mut self, bpm: f64) {
        if bpm.is_finite() {
            self.plan.tempo_bpm = (bpm as f32).clamp(20.0, 300.0);
            self.engine.load_plan(&self.plan);
        }
    }

    #[must_use]
    pub fn active_voice_count(&self) -> usize {
        usize::from(self.last_telemetry.active_voices)
    }

    #[must_use]
    pub const fn last_telemetry(&self) -> FmAdditiveMeterSnapshot {
        self.last_telemetry
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8) {
        let vel = (f32::from(velocity) / 127.0).clamp(0.01, 1.0);
        self.engine.push_event(FmSynthEvent::NoteOn {
            note: pitch,
            velocity: vel,
            sample_offset: 0,
        });
    }

    pub fn note_off(&mut self, pitch: u8) {
        self.engine.push_event(FmSynthEvent::NoteOff {
            note: pitch,
            sample_offset: 0,
        });
    }

    pub fn all_notes_off(&mut self) {
        self.engine.push_event(FmSynthEvent::AllNotesOff);
    }

    pub fn set_pitch_bend(&mut self, semitones: f32) {
        self.engine
            .push_event(FmSynthEvent::PitchBend { semitones });
    }

    pub fn set_mod_wheel(&mut self, value: f32) {
        self.engine.push_event(FmSynthEvent::ModWheel { value });
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let v = value as f32;
        let updated = match param_hash {
            HASH_OVERSAMPLE => {
                self.plan.oversample = match value.round().clamp(0.0, 2.0) as u16 {
                    0 => OversampleFactor::X1,
                    1 => OversampleFactor::X2,
                    _ => OversampleFactor::X4,
                };
                true
            }
            HASH_POLYPHONY_LIMIT => {
                self.plan.polyphony_limit = value.round().clamp(1.0, FM_MAX_VOICES as f64) as u8;
                true
            }
            HASH_MASTER_GAIN_DB => {
                self.plan.master_gain_db = v.clamp(-60.0, 12.0);
                true
            }
            HASH_ADDITIVE_MIX => {
                self.plan.additive.mix_level = v.clamp(0.0, 1.0);
                self.plan.additive.enabled = self.plan.additive.mix_level > 1e-4;
                true
            }
            HASH_PRISM_AMOUNT => {
                self.plan.additive.prism_amount = v.clamp(-1.0, 1.0);
                true
            }
            HASH_INHARM => {
                self.plan.additive.inharmonicity = v.clamp(0.0, 1.0);
                true
            }
            HASH_FORMANT_SHIFT => {
                self.plan.additive.formant_shift_semitones = v.clamp(-24.0, 24.0);
                true
            }
            HASH_FORMANT_Q => {
                self.plan.additive.formant_q = v.clamp(0.25, 8.0);
                true
            }
            HASH_TILT_DB => {
                self.plan.additive.tilt_db_per_oct = v.clamp(-18.0, 18.0);
                true
            }
            HASH_ODD_EVEN => {
                self.plan.additive.odd_even_balance = v.clamp(-1.0, 1.0);
                true
            }
            HASH_OP0_RATIO => {
                self.plan.operators[0].ratio = v.clamp(0.0625, 32.0);
                true
            }
            HASH_OP0_FEEDBACK => {
                self.plan.operators[0].self_feedback = v.clamp(-4.0, 4.0);
                true
            }
            HASH_OP1_TO_OP0_DEPTH => {
                self.plan.matrix.mod_depths[1][0] = v.clamp(-4.0, 4.0);
                true
            }
            _ => false,
        };
        if updated {
            self.engine.load_plan(&self.plan);
        }
        updated
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: u16) -> bool {
        self.set_float_param_by_hash(param_hash, f64::from(index))
    }

    pub fn process_block_f32(
        &mut self,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> FmAdditiveMeterSnapshot {
        self.engine.process_block(out_l, out_r);
        for s in out_l.iter_mut() {
            *s = sanitize_and_flush_f32(*s);
        }
        for s in out_r.iter_mut() {
            *s = sanitize_and_flush_f32(*s);
        }
        self.last_telemetry = self.engine.meter_snapshot();
        self.last_telemetry
    }

    pub fn process_offline_f32(
        &mut self,
        events: &[FmSynthEvent],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> FmAdditiveMeterSnapshot {
        self.engine.process_offline(events, out_l, out_r);
        for s in out_l.iter_mut() {
            *s = sanitize_and_flush_f32(*s);
        }
        for s in out_r.iter_mut() {
            *s = sanitize_and_flush_f32(*s);
        }
        self.last_telemetry = self.engine.meter_snapshot();
        self.last_telemetry
    }

    pub fn process_range(
        &mut self,
        out_l: &mut [f64; BLOCK_FRAMES],
        out_r: &mut [f64; BLOCK_FRAMES],
        range: std::ops::Range<usize>,
    ) {
        let start = range.start.min(BLOCK_FRAMES);
        let end = range.end.min(BLOCK_FRAMES);
        if start >= end {
            return;
        }
        let mut buf_l = [0.0_f32; BLOCK_FRAMES];
        let mut buf_r = [0.0_f32; BLOCK_FRAMES];
        let len = end - start;
        let _ = self.process_block_f32(&mut buf_l[..len], &mut buf_r[..len]);
        for i in 0..len {
            out_l[start + i] = f64::from(buf_l[i]);
            out_r[start + i] = f64::from(buf_r[i]);
        }
    }
}

fn clamp_sample_rate(sample_rate_hz: f64) -> u32 {
    if sample_rate_hz.is_finite() {
        sample_rate_hz.clamp(8_000.0, 384_000.0).round() as u32
    } else {
        48_000
    }
}

const fn map_planner_oversample(v: PlannerOversampleFactor) -> OversampleFactor {
    match v {
        PlannerOversampleFactor::X1 => OversampleFactor::X1,
        PlannerOversampleFactor::X2 => OversampleFactor::X2,
        PlannerOversampleFactor::X4 => OversampleFactor::X4,
    }
}

const fn map_core_oversample(v: CoreOversample) -> OversampleFactor {
    match v {
        CoreOversample::X1 => OversampleFactor::X1,
        CoreOversample::X2 => OversampleFactor::X2,
        CoreOversample::X4 => OversampleFactor::X4,
    }
}

const fn map_planner_waveform(v: PlannerOperatorWaveform) -> OperatorWaveform {
    match v {
        PlannerOperatorWaveform::Sine => OperatorWaveform::Sine,
        PlannerOperatorWaveform::BandlimitedSaw => OperatorWaveform::BandlimitedSaw,
        PlannerOperatorWaveform::BandlimitedSquare => OperatorWaveform::BandlimitedSquare,
        PlannerOperatorWaveform::Triangle => OperatorWaveform::Triangle,
        PlannerOperatorWaveform::HalfSine => OperatorWaveform::HalfSine,
        PlannerOperatorWaveform::AbsSine => OperatorWaveform::AbsSine,
        PlannerOperatorWaveform::EvenHarmonicSine => OperatorWaveform::EvenHarmonicSine,
        PlannerOperatorWaveform::OddHarmonicPulse => OperatorWaveform::OddHarmonicPulse,
    }
}

const fn map_core_waveform(v: CoreWaveform) -> OperatorWaveform {
    match v {
        CoreWaveform::Sine => OperatorWaveform::Sine,
        CoreWaveform::BandlimitedSaw => OperatorWaveform::BandlimitedSaw,
        CoreWaveform::BandlimitedSquare => OperatorWaveform::BandlimitedSquare,
        CoreWaveform::Triangle => OperatorWaveform::Triangle,
        CoreWaveform::HalfSine => OperatorWaveform::HalfSine,
        CoreWaveform::AbsSine => OperatorWaveform::AbsSine,
        CoreWaveform::EvenHarmonicSine => OperatorWaveform::EvenHarmonicSine,
        CoreWaveform::OddHarmonicPulse => OperatorWaveform::OddHarmonicPulse,
    }
}

const fn map_planner_mod_mode(v: PlannerModulationMode) -> FmModulationMode {
    match v {
        PlannerModulationMode::PhaseMod => FmModulationMode::PhaseMod,
        PlannerModulationMode::ThruZeroLinearFm => FmModulationMode::ThruZeroLinearFm,
        PlannerModulationMode::RingMod => FmModulationMode::RingMod,
    }
}

const fn map_core_mod_mode(v: CoreModMode) -> FmModulationMode {
    match v {
        CoreModMode::PhaseMod => FmModulationMode::PhaseMod,
        CoreModMode::ThruZeroLinearFm => FmModulationMode::ThruZeroLinearFm,
        CoreModMode::RingMod => FmModulationMode::RingMod,
    }
}

const fn map_planner_freq_mode(v: PlannerOperatorFreqMode) -> OperatorFreqMode {
    match v {
        PlannerOperatorFreqMode::Ratio => OperatorFreqMode::Ratio,
        PlannerOperatorFreqMode::FixedHz => OperatorFreqMode::FixedHz,
    }
}

const fn map_core_freq_mode(v: CoreFreqMode) -> OperatorFreqMode {
    match v {
        CoreFreqMode::Ratio => OperatorFreqMode::Ratio,
        CoreFreqMode::FixedHz => OperatorFreqMode::FixedHz,
    }
}

const fn map_planner_loop_mode(v: PlannerMsegLoopMode) -> MsegLoopMode {
    match v {
        PlannerMsegLoopMode::OneShot => MsegLoopMode::OneShot,
        PlannerMsegLoopMode::SustainLoop => MsegLoopMode::SustainLoop,
        PlannerMsegLoopMode::FreeLoop => MsegLoopMode::FreeLoop,
    }
}

const fn map_core_loop_mode(v: CoreLoopMode) -> MsegLoopMode {
    match v {
        CoreLoopMode::OneShot => MsegLoopMode::OneShot,
        CoreLoopMode::SustainLoop => MsegLoopMode::SustainLoop,
        CoreLoopMode::FreeLoop => MsegLoopMode::FreeLoop,
    }
}

const fn map_planner_mseg_target(v: PlannerMsegTarget) -> MsegTarget {
    match v {
        PlannerMsegTarget::OperatorLevel(i) => MsegTarget::OperatorLevel(i),
        PlannerMsegTarget::OperatorPitch(i) => MsegTarget::OperatorPitch(i),
        PlannerMsegTarget::MatrixDepth { src, dst } => MsegTarget::MatrixDepth { src, dst },
        PlannerMsegTarget::AdditiveMix => MsegTarget::AdditiveMix,
        PlannerMsegTarget::HarmonicPrism => MsegTarget::HarmonicPrism,
        PlannerMsegTarget::FormantShift => MsegTarget::FormantShift,
        PlannerMsegTarget::MasterGain => MsegTarget::MasterGain,
    }
}

const fn map_core_mseg_target(v: CoreMsegTarget) -> MsegTarget {
    match v {
        CoreMsegTarget::OperatorLevel(i) => MsegTarget::OperatorLevel(i),
        CoreMsegTarget::OperatorPitch(i) => MsegTarget::OperatorPitch(i),
        CoreMsegTarget::MatrixDepth { src, dst } => MsegTarget::MatrixDepth { src, dst },
        CoreMsegTarget::AdditiveMix => MsegTarget::AdditiveMix,
        CoreMsegTarget::HarmonicPrism => MsegTarget::HarmonicPrism,
        CoreMsegTarget::FormantShift => MsegTarget::FormantShift,
        CoreMsegTarget::MasterGain => MsegTarget::MasterGain,
    }
}
