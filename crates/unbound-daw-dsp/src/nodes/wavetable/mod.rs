pub mod filter;
pub mod modulation;
pub mod params;
pub mod table;
pub mod warp;

use std::f64::consts::FRAC_PI_2;
use std::sync::Arc;

use crate::nodes::{NoteSource, midi_note_to_hz};
use crate::smoother::{ParamSmoother, flush_denormal};
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

pub use filter::{
    DualFilterStep, DualStereoFilter, FilterRouting, WavetableFilterMode, ZdfSvfUnit,
};
pub use modulation::{
    AdsrSettings, AdsrStage, AdsrState, LfoSettings, LfoState, LfoWaveform, MOD_MATRIX_SLOTS,
    ModMatrix, ModSlot, ModSource, ModSourceFrame, ModTarget, ModTargetOffsets,
};
pub use params::{
    NODE_KIND_SYNTH_WAVETABLE, OscParams, SynthWavetableParams, WAVETABLE_MAX_UNISON,
    WAVETABLE_MAX_VOICES, build_synth_wavetable_descriptor,
};
pub use table::{
    WAVETABLE_FRAME_LEN, WAVETABLE_FRAMES_PER_BANK, WAVETABLE_MIP_LEVELS, WavetableBank,
    WavetableBankKind, WavetableLibrary, WavetableMipFrame, select_mip_levels,
};
pub use warp::{WarpMode, apply_phase_fm, apply_post_warp_shaping, warp_phase_and_freq_scale};

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    prev_in: f64,
    prev_out: f64,
    coeff: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64) -> Self {
        let sr = sample_rate_hz.max(8_000.0);
        let coeff = (1.0 - (2.0 * std::f64::consts::PI * 5.0 / sr)).clamp(0.95, 0.9999);
        Self {
            prev_in: 0.0,
            prev_out: 0.0,
            coeff,
        }
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let out = flush_denormal(input - self.prev_in + self.coeff * self.prev_out);
        self.prev_in = input;
        self.prev_out = out;
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct WavetableVoice {
    pitch: u8,
    source: NoteSource,
    velocity_gain: f64,
    key_track: f64,
    base_freq_hz: f64,
    phases_a: [f64; WAVETABLE_MAX_UNISON],
    phases_b: [f64; WAVETABLE_MAX_UNISON],
    env1: AdsrState,
    env2: AdsrState,
    env3: AdsrState,
    lfo1: LfoState,
    lfo2: LfoState,
    lfo3: LfoState,
    lfo_rng: DeterministicRng,
    filter: DualStereoFilter,
    trigger_order: u64,
    release_order: u64,
}

impl WavetableVoice {
    fn idle() -> Self {
        Self {
            pitch: 0,
            source: NoteSource::Sequence,
            velocity_gain: 0.0,
            key_track: 0.0,
            base_freq_hz: 440.0,
            phases_a: [0.0; WAVETABLE_MAX_UNISON],
            phases_b: [0.0; WAVETABLE_MAX_UNISON],
            env1: AdsrState::idle(),
            env2: AdsrState::idle(),
            env3: AdsrState::idle(),
            lfo1: LfoState::new(0.0),
            lfo2: LfoState::new(0.0),
            lfo3: LfoState::new(0.0),
            lfo_rng: DeterministicRng::from_seed(RenderSeed::new(0)),
            filter: DualStereoFilter::new(),
            trigger_order: 0,
            release_order: 0,
        }
    }

    const fn is_active(&self) -> bool {
        !matches!(self.env1.stage(), AdsrStage::Idle)
    }

    const fn is_held(&self) -> bool {
        matches!(
            self.env1.stage(),
            AdsrStage::Attack | AdsrStage::Decay | AdsrStage::Sustain
        )
    }
}

#[derive(Debug, Clone)]
struct ParamSmoothers {
    osc_a_morph: ParamSmoother,
    osc_a_level: ParamSmoother,
    osc_a_warp: ParamSmoother,
    osc_a_detune: ParamSmoother,
    osc_a_spread: ParamSmoother,
    osc_b_morph: ParamSmoother,
    osc_b_level: ParamSmoother,
    osc_b_warp: ParamSmoother,
    osc_b_detune: ParamSmoother,
    osc_b_spread: ParamSmoother,
    fm_b_to_a: ParamSmoother,
    osc_mix: ParamSmoother,
    filter1_cutoff: ParamSmoother,
    filter1_resonance: ParamSmoother,
    filter1_drive: ParamSmoother,
    filter2_cutoff: ParamSmoother,
    filter2_resonance: ParamSmoother,
    filter2_drive: ParamSmoother,
    filter_mix: ParamSmoother,
    master_gain: ParamSmoother,
}

impl ParamSmoothers {
    fn new(params: &SynthWavetableParams, sample_rate_hz: f64) -> Self {
        let max_cutoff = (sample_rate_hz * 0.44).max(200.0);
        Self {
            osc_a_morph: ParamSmoother::new(
                params.osc_a.morph.clamp(0.0, 1.0),
                8.0,
                sample_rate_hz,
            ),
            osc_a_level: ParamSmoother::new(
                params.osc_a.level.clamp(0.0, 1.5),
                8.0,
                sample_rate_hz,
            ),
            osc_a_warp: ParamSmoother::new(
                params.osc_a.warp_amount.clamp(0.0, 1.0),
                8.0,
                sample_rate_hz,
            ),
            osc_a_detune: ParamSmoother::new(
                params.osc_a.unison_detune_cents.clamp(0.0, 100.0),
                10.0,
                sample_rate_hz,
            ),
            osc_a_spread: ParamSmoother::new(
                params.osc_a.unison_spread.clamp(0.0, 1.0),
                10.0,
                sample_rate_hz,
            ),
            osc_b_morph: ParamSmoother::new(
                params.osc_b.morph.clamp(0.0, 1.0),
                8.0,
                sample_rate_hz,
            ),
            osc_b_level: ParamSmoother::new(
                params.osc_b.level.clamp(0.0, 1.5),
                8.0,
                sample_rate_hz,
            ),
            osc_b_warp: ParamSmoother::new(
                params.osc_b.warp_amount.clamp(0.0, 1.0),
                8.0,
                sample_rate_hz,
            ),
            osc_b_detune: ParamSmoother::new(
                params.osc_b.unison_detune_cents.clamp(0.0, 100.0),
                10.0,
                sample_rate_hz,
            ),
            osc_b_spread: ParamSmoother::new(
                params.osc_b.unison_spread.clamp(0.0, 1.0),
                10.0,
                sample_rate_hz,
            ),
            fm_b_to_a: ParamSmoother::new(params.fm_b_to_a.clamp(0.0, 1.0), 8.0, sample_rate_hz),
            osc_mix: ParamSmoother::new(params.osc_mix.clamp(0.0, 1.0), 8.0, sample_rate_hz),
            filter1_cutoff: ParamSmoother::new(
                params.filter1_cutoff_hz.clamp(20.0, max_cutoff),
                10.0,
                sample_rate_hz,
            ),
            filter1_resonance: ParamSmoother::new(
                params.filter1_resonance.clamp(0.5, 10.0),
                10.0,
                sample_rate_hz,
            ),
            filter1_drive: ParamSmoother::new(
                params.filter1_drive.clamp(1.0, 8.0),
                8.0,
                sample_rate_hz,
            ),
            filter2_cutoff: ParamSmoother::new(
                params.filter2_cutoff_hz.clamp(20.0, max_cutoff),
                10.0,
                sample_rate_hz,
            ),
            filter2_resonance: ParamSmoother::new(
                params.filter2_resonance.clamp(0.5, 10.0),
                10.0,
                sample_rate_hz,
            ),
            filter2_drive: ParamSmoother::new(
                params.filter2_drive.clamp(1.0, 8.0),
                8.0,
                sample_rate_hz,
            ),
            filter_mix: ParamSmoother::new(params.filter_mix.clamp(0.0, 1.0), 8.0, sample_rate_hz),
            master_gain: ParamSmoother::new(
                params.master_gain.clamp(0.0, 2.0),
                8.0,
                sample_rate_hz,
            ),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SynthWavetable {
    params: SynthWavetableParams,
    sample_rate_hz: f64,
    seed: RenderSeed,
    library: Arc<WavetableLibrary>,
    voices: [WavetableVoice; WAVETABLE_MAX_VOICES],
    smoothers: ParamSmoothers,
    dc_l: DcBlocker,
    dc_r: DcBlocker,
    trigger_counter: u64,
    release_counter: u64,
}

impl SynthWavetable {
    pub fn new(params: SynthWavetableParams, sample_rate_hz: f64, seed: RenderSeed) -> Self {
        let safe_sr = sample_rate_hz.max(8_000.0);
        let mut sanitized = params;
        sanitized.osc_a.unison_voices =
            sanitized.osc_a.unison_voices.clamp(1, WAVETABLE_MAX_UNISON);
        sanitized.osc_b.unison_voices =
            sanitized.osc_b.unison_voices.clamp(1, WAVETABLE_MAX_UNISON);
        Self {
            smoothers: ParamSmoothers::new(&sanitized, safe_sr),
            params: sanitized,
            sample_rate_hz: safe_sr,
            seed,
            library: WavetableLibrary::shared(),
            voices: [WavetableVoice::idle(); WAVETABLE_MAX_VOICES],
            dc_l: DcBlocker::new(safe_sr),
            dc_r: DcBlocker::new(safe_sr),
            trigger_counter: 0,
            release_counter: 0,
        }
    }

    pub fn with_default_seed(params: SynthWavetableParams, sample_rate_hz: f64) -> Self {
        Self::new(
            params,
            sample_rate_hz,
            RenderSeed::new(0x5741_5645_5442_4C45),
        )
    }

    pub const fn params(&self) -> &SynthWavetableParams {
        &self.params
    }

    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn set_osc_a_bank(&mut self, bank: WavetableBankKind) {
        self.params.osc_a.bank = bank;
    }

    pub fn set_osc_b_bank(&mut self, bank: WavetableBankKind) {
        self.params.osc_b.bank = bank;
    }

    pub fn set_osc_a_warp_mode(&mut self, mode: WarpMode) {
        self.params.osc_a.warp_mode = mode;
    }

    pub fn set_osc_b_warp_mode(&mut self, mode: WarpMode) {
        self.params.osc_b.warp_mode = mode;
    }

    pub fn set_filter1_mode(&mut self, mode: WavetableFilterMode) {
        self.params.filter1_mode = mode;
    }

    pub fn set_filter2_mode(&mut self, mode: WavetableFilterMode) {
        self.params.filter2_mode = mode;
    }

    pub fn set_filter_routing(&mut self, routing: FilterRouting) {
        self.params.filter_routing = routing;
    }

    pub fn set_mod_slot(&mut self, slot: usize, config: ModSlot) -> bool {
        if let Some(target) = self.params.mod_matrix.slots.get_mut(slot) {
            *target = ModSlot {
                source: config.source,
                target: config.target,
                amount: config.amount.clamp(-1.0, 1.0),
            };
            true
        } else {
            false
        }
    }

    pub fn preview_osc_a_waveform(&self, out: &mut [f64]) {
        self.library
            .bank(self.params.osc_a.bank)
            .preview_waveform_into(self.params.osc_a.morph, out);
    }

    pub fn preview_osc_b_waveform(&self, out: &mut [f64]) {
        self.library
            .bank(self.params.osc_b.bank)
            .preview_waveform_into(self.params.osc_b.morph, out);
    }

    pub fn sample_bank_waveform(
        &self,
        bank: WavetableBankKind,
        morph: f64,
        point_count: usize,
    ) -> Vec<f64> {
        self.library
            .bank(bank)
            .sample_frame_waveform(morph, point_count)
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let max_cutoff = (self.sample_rate_hz * 0.44).max(200.0);
        match param_hash {
            params::HASH_OSC_A_MORPH => {
                let v = value.clamp(0.0, 1.0);
                self.params.osc_a.morph = v;
                self.smoothers.osc_a_morph.set_target(v);
                true
            }
            params::HASH_OSC_A_SEMI => {
                self.params.osc_a.semi = value.clamp(-24.0, 24.0).round();
                true
            }
            params::HASH_OSC_A_FINE_CENTS => {
                self.params.osc_a.fine_cents = value.clamp(-100.0, 100.0);
                true
            }
            params::HASH_OSC_A_PHASE => {
                self.params.osc_a.phase = value.clamp(0.0, 1.0);
                true
            }
            params::HASH_OSC_A_LEVEL => {
                let v = value.clamp(0.0, 1.5);
                self.params.osc_a.level = v;
                self.smoothers.osc_a_level.set_target(v);
                true
            }
            params::HASH_OSC_A_WARP_AMOUNT => {
                let v = value.clamp(0.0, 1.0);
                self.params.osc_a.warp_amount = v;
                self.smoothers.osc_a_warp.set_target(v);
                true
            }
            params::HASH_OSC_A_UNISON_VOICES => {
                self.params.osc_a.unison_voices =
                    (value.round() as usize).clamp(1, WAVETABLE_MAX_UNISON);
                true
            }
            params::HASH_OSC_A_UNISON_DETUNE_CENTS => {
                let v = value.clamp(0.0, 100.0);
                self.params.osc_a.unison_detune_cents = v;
                self.smoothers.osc_a_detune.set_target(v);
                true
            }
            params::HASH_OSC_A_UNISON_SPREAD => {
                let v = value.clamp(0.0, 1.0);
                self.params.osc_a.unison_spread = v;
                self.smoothers.osc_a_spread.set_target(v);
                true
            }
            params::HASH_OSC_B_MORPH => {
                let v = value.clamp(0.0, 1.0);
                self.params.osc_b.morph = v;
                self.smoothers.osc_b_morph.set_target(v);
                true
            }
            params::HASH_OSC_B_SEMI => {
                self.params.osc_b.semi = value.clamp(-24.0, 24.0).round();
                true
            }
            params::HASH_OSC_B_FINE_CENTS => {
                self.params.osc_b.fine_cents = value.clamp(-100.0, 100.0);
                true
            }
            params::HASH_OSC_B_PHASE => {
                self.params.osc_b.phase = value.clamp(0.0, 1.0);
                true
            }
            params::HASH_OSC_B_LEVEL => {
                let v = value.clamp(0.0, 1.5);
                self.params.osc_b.level = v;
                self.smoothers.osc_b_level.set_target(v);
                true
            }
            params::HASH_OSC_B_WARP_AMOUNT => {
                let v = value.clamp(0.0, 1.0);
                self.params.osc_b.warp_amount = v;
                self.smoothers.osc_b_warp.set_target(v);
                true
            }
            params::HASH_OSC_B_UNISON_VOICES => {
                self.params.osc_b.unison_voices =
                    (value.round() as usize).clamp(1, WAVETABLE_MAX_UNISON);
                true
            }
            params::HASH_OSC_B_UNISON_DETUNE_CENTS => {
                let v = value.clamp(0.0, 100.0);
                self.params.osc_b.unison_detune_cents = v;
                self.smoothers.osc_b_detune.set_target(v);
                true
            }
            params::HASH_OSC_B_UNISON_SPREAD => {
                let v = value.clamp(0.0, 1.0);
                self.params.osc_b.unison_spread = v;
                self.smoothers.osc_b_spread.set_target(v);
                true
            }
            params::HASH_FM_B_TO_A => {
                let v = value.clamp(0.0, 1.0);
                self.params.fm_b_to_a = v;
                self.smoothers.fm_b_to_a.set_target(v);
                true
            }
            params::HASH_OSC_MIX => {
                let v = value.clamp(0.0, 1.0);
                self.params.osc_mix = v;
                self.smoothers.osc_mix.set_target(v);
                true
            }
            params::HASH_FILTER1_CUTOFF_HZ => {
                let v = value.clamp(20.0, max_cutoff);
                self.params.filter1_cutoff_hz = v;
                self.smoothers.filter1_cutoff.set_target(v);
                true
            }
            params::HASH_FILTER1_RESONANCE => {
                let v = value.clamp(0.5, 10.0);
                self.params.filter1_resonance = v;
                self.smoothers.filter1_resonance.set_target(v);
                true
            }
            params::HASH_FILTER1_DRIVE => {
                let v = value.clamp(1.0, 8.0);
                self.params.filter1_drive = v;
                self.smoothers.filter1_drive.set_target(v);
                true
            }
            params::HASH_FILTER2_CUTOFF_HZ => {
                let v = value.clamp(20.0, max_cutoff);
                self.params.filter2_cutoff_hz = v;
                self.smoothers.filter2_cutoff.set_target(v);
                true
            }
            params::HASH_FILTER2_RESONANCE => {
                let v = value.clamp(0.5, 10.0);
                self.params.filter2_resonance = v;
                self.smoothers.filter2_resonance.set_target(v);
                true
            }
            params::HASH_FILTER2_DRIVE => {
                let v = value.clamp(1.0, 8.0);
                self.params.filter2_drive = v;
                self.smoothers.filter2_drive.set_target(v);
                true
            }
            params::HASH_FILTER_MIX => {
                let v = value.clamp(0.0, 1.0);
                self.params.filter_mix = v;
                self.smoothers.filter_mix.set_target(v);
                true
            }
            params::HASH_ENV1_ATTACK_MS => {
                self.params.env1.attack_ms = value.clamp(0.5, 5_000.0);
                true
            }
            params::HASH_ENV1_DECAY_MS => {
                self.params.env1.decay_ms = value.clamp(2.0, 5_000.0);
                true
            }
            params::HASH_ENV1_SUSTAIN => {
                self.params.env1.sustain = value.clamp(0.0, 1.0);
                true
            }
            params::HASH_ENV1_RELEASE_MS => {
                self.params.env1.release_ms = value.clamp(2.0, 8_000.0);
                true
            }
            params::HASH_ENV2_ATTACK_MS => {
                self.params.env2.attack_ms = value.clamp(0.5, 5_000.0);
                true
            }
            params::HASH_ENV2_DECAY_MS => {
                self.params.env2.decay_ms = value.clamp(2.0, 5_000.0);
                true
            }
            params::HASH_ENV2_SUSTAIN => {
                self.params.env2.sustain = value.clamp(0.0, 1.0);
                true
            }
            params::HASH_ENV2_RELEASE_MS => {
                self.params.env2.release_ms = value.clamp(2.0, 8_000.0);
                true
            }
            params::HASH_ENV3_ATTACK_MS => {
                self.params.env3.attack_ms = value.clamp(0.5, 5_000.0);
                true
            }
            params::HASH_ENV3_DECAY_MS => {
                self.params.env3.decay_ms = value.clamp(2.0, 5_000.0);
                true
            }
            params::HASH_ENV3_SUSTAIN => {
                self.params.env3.sustain = value.clamp(0.0, 1.0);
                true
            }
            params::HASH_ENV3_RELEASE_MS => {
                self.params.env3.release_ms = value.clamp(2.0, 8_000.0);
                true
            }
            params::HASH_LFO1_RATE_HZ => {
                self.params.lfo1.rate_hz = value.clamp(0.05, 40.0);
                true
            }
            params::HASH_LFO1_PHASE => {
                self.params.lfo1.phase_offset = value.clamp(0.0, 1.0);
                true
            }
            params::HASH_LFO2_RATE_HZ => {
                self.params.lfo2.rate_hz = value.clamp(0.05, 40.0);
                true
            }
            params::HASH_LFO2_PHASE => {
                self.params.lfo2.phase_offset = value.clamp(0.0, 1.0);
                true
            }
            params::HASH_LFO3_RATE_HZ => {
                self.params.lfo3.rate_hz = value.clamp(0.05, 40.0);
                true
            }
            params::HASH_LFO3_PHASE => {
                self.params.lfo3.phase_offset = value.clamp(0.0, 1.0);
                true
            }
            params::HASH_MASTER_GAIN => {
                let v = value.clamp(0.0, 2.0);
                self.params.master_gain = v;
                self.smoothers.master_gain.set_target(v);
                true
            }
            _ => {
                for (idx, &slot_hash) in params::HASH_MOD_AMOUNT.iter().enumerate() {
                    if param_hash == slot_hash {
                        self.params.mod_matrix.slots[idx].amount = value.clamp(-1.0, 1.0);
                        return true;
                    }
                }
                false
            }
        }
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8, source: NoteSource) {
        let slot = self.select_slot();
        self.trigger_counter = self.trigger_counter.wrapping_add(1);
        let salt = self.trigger_counter.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ u64::from(pitch);
        let mut phase_rng = DeterministicRng::derive(self.seed, salt);
        let mut lfo_rng = DeterministicRng::derive(self.seed, salt ^ 0xA5A5_5A5A_1234_5678);

        let mut phases_a = [self.params.osc_a.phase.rem_euclid(1.0); WAVETABLE_MAX_UNISON];
        let mut phases_b = [self.params.osc_b.phase.rem_euclid(1.0); WAVETABLE_MAX_UNISON];
        for i in 0..WAVETABLE_MAX_UNISON {
            let jitter_a = phase_rng.next_f64_unit();
            let jitter_b = phase_rng.next_f64_unit();
            if self.params.osc_a.unison_voices > 1 {
                phases_a[i] = (self.params.osc_a.phase + jitter_a).rem_euclid(1.0);
            }
            if self.params.osc_b.unison_voices > 1 {
                phases_b[i] = (self.params.osc_b.phase + jitter_b).rem_euclid(1.0);
            }
        }

        let mut env1 = AdsrState::idle();
        let mut env2 = AdsrState::idle();
        let mut env3 = AdsrState::idle();
        env1.trigger();
        env2.trigger();
        env3.trigger();

        let mut lfo1 = LfoState::new(0.0);
        let mut lfo2 = LfoState::new(0.0);
        let mut lfo3 = LfoState::new(0.0);
        lfo1.reset(0.0, &mut lfo_rng);
        lfo2.reset(0.0, &mut lfo_rng);
        lfo3.reset(0.0, &mut lfo_rng);

        let mut filter = DualStereoFilter::new();
        filter.reset();

        self.voices[slot] = WavetableVoice {
            pitch,
            source,
            velocity_gain: (f64::from(velocity) / 127.0).clamp(0.0, 1.0),
            key_track: ((f64::from(pitch) - 60.0) / 48.0).clamp(-1.0, 1.0),
            base_freq_hz: midi_note_to_hz(pitch),
            phases_a,
            phases_b,
            env1,
            env2,
            env3,
            lfo1,
            lfo2,
            lfo3,
            lfo_rng,
            filter,
            trigger_order: self.trigger_counter,
            release_order: 0,
        };
    }

    pub fn note_off(&mut self, pitch: u8, source: NoteSource) {
        for voice in &mut self.voices {
            if voice.pitch == pitch && voice.source == source && voice.is_held() {
                self.release_counter = self.release_counter.wrapping_add(1);
                voice.env1.release();
                voice.env2.release();
                voice.env3.release();
                voice.release_order = self.release_counter;
            }
        }
    }

    pub fn release_sequence_notes(&mut self) {
        for voice in &mut self.voices {
            if voice.source == NoteSource::Sequence && voice.is_held() {
                self.release_counter = self.release_counter.wrapping_add(1);
                voice.env1.release();
                voice.env2.release();
                voice.env3.release();
                voice.release_order = self.release_counter;
            }
        }
    }

    pub fn all_notes_off(&mut self) {
        for voice in &mut self.voices {
            if voice.is_held() {
                self.release_counter = self.release_counter.wrapping_add(1);
                voice.env1.release();
                voice.env2.release();
                voice.env3.release();
                voice.release_order = self.release_counter;
            }
        }
    }

    pub fn hard_fade(&mut self, fade_frames: usize) {
        for voice in &mut self.voices {
            if voice.is_active() {
                voice.env1.hard_fade(fade_frames);
            }
        }
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.iter().filter(|v| v.is_active()).count()
    }

    pub fn render_range(
        &mut self,
        out_l: &mut [f64; BLOCK_FRAMES],
        out_r: &mut [f64; BLOCK_FRAMES],
        start: usize,
        end: usize,
    ) {
        let clamped_start = start.min(BLOCK_FRAMES);
        let clamped_end = end.min(BLOCK_FRAMES);
        if clamped_start >= clamped_end {
            return;
        }
        out_l[clamped_start..clamped_end].fill(0.0);
        out_r[clamped_start..clamped_end].fill(0.0);

        let sr = self.sample_rate_hz;
        let max_cutoff = (sr * 0.44).max(200.0);
        let voice_norm = 0.75 / (WAVETABLE_MAX_VOICES as f64).sqrt();

        let osc_a_tune =
            2.0_f64.powf((self.params.osc_a.semi + self.params.osc_a.fine_cents / 100.0) / 12.0);
        let osc_b_tune =
            2.0_f64.powf((self.params.osc_b.semi + self.params.osc_b.fine_cents / 100.0) / 12.0);
        let unison_a = self
            .params
            .osc_a
            .unison_voices
            .clamp(1, WAVETABLE_MAX_UNISON);
        let unison_b = self
            .params
            .osc_b
            .unison_voices
            .clamp(1, WAVETABLE_MAX_UNISON);
        let bank_a = self.library.bank(self.params.osc_a.bank);
        let bank_b = self.library.bank(self.params.osc_b.bank);

        let mut buf_a_morph = [0.0_f64; BLOCK_FRAMES];
        let mut buf_a_level = [0.0_f64; BLOCK_FRAMES];
        let mut buf_a_warp = [0.0_f64; BLOCK_FRAMES];
        let mut buf_a_detune = [0.0_f64; BLOCK_FRAMES];
        let mut buf_a_spread = [0.0_f64; BLOCK_FRAMES];
        let mut buf_b_morph = [0.0_f64; BLOCK_FRAMES];
        let mut buf_b_level = [0.0_f64; BLOCK_FRAMES];
        let mut buf_b_warp = [0.0_f64; BLOCK_FRAMES];
        let mut buf_b_detune = [0.0_f64; BLOCK_FRAMES];
        let mut buf_b_spread = [0.0_f64; BLOCK_FRAMES];
        let mut buf_fm = [0.0_f64; BLOCK_FRAMES];
        let mut buf_mix = [0.0_f64; BLOCK_FRAMES];
        let mut buf_f1_cut = [0.0_f64; BLOCK_FRAMES];
        let mut buf_f1_res = [0.0_f64; BLOCK_FRAMES];
        let mut buf_f1_drv = [0.0_f64; BLOCK_FRAMES];
        let mut buf_f2_cut = [0.0_f64; BLOCK_FRAMES];
        let mut buf_f2_res = [0.0_f64; BLOCK_FRAMES];
        let mut buf_f2_drv = [0.0_f64; BLOCK_FRAMES];
        let mut buf_f_mix = [0.0_f64; BLOCK_FRAMES];
        let mut buf_gain = [0.0_f64; BLOCK_FRAMES];

        for i in clamped_start..clamped_end {
            buf_a_morph[i] = self.smoothers.osc_a_morph.next();
            buf_a_level[i] = self.smoothers.osc_a_level.next();
            buf_a_warp[i] = self.smoothers.osc_a_warp.next();
            buf_a_detune[i] = self.smoothers.osc_a_detune.next();
            buf_a_spread[i] = self.smoothers.osc_a_spread.next();
            buf_b_morph[i] = self.smoothers.osc_b_morph.next();
            buf_b_level[i] = self.smoothers.osc_b_level.next();
            buf_b_warp[i] = self.smoothers.osc_b_warp.next();
            buf_b_detune[i] = self.smoothers.osc_b_detune.next();
            buf_b_spread[i] = self.smoothers.osc_b_spread.next();
            buf_fm[i] = self.smoothers.fm_b_to_a.next();
            buf_mix[i] = self.smoothers.osc_mix.next();
            buf_f1_cut[i] = self.smoothers.filter1_cutoff.next();
            buf_f1_res[i] = self.smoothers.filter1_resonance.next();
            buf_f1_drv[i] = self.smoothers.filter1_drive.next();
            buf_f2_cut[i] = self.smoothers.filter2_cutoff.next();
            buf_f2_res[i] = self.smoothers.filter2_resonance.next();
            buf_f2_drv[i] = self.smoothers.filter2_drive.next();
            buf_f_mix[i] = self.smoothers.filter_mix.next();
            buf_gain[i] = self.smoothers.master_gain.next() * voice_norm;
        }

        let norm_u_a = 1.0 / (unison_a as f64).sqrt();
        let norm_u_b = 1.0 / (unison_b as f64).sqrt();

        for voice in &mut self.voices {
            if !voice.is_active() {
                continue;
            }
            for i in clamped_start..clamped_end {
                let env1 = voice.env1.next(self.params.env1, sr);
                if !voice.is_active() {
                    break;
                }
                let env2 = voice.env2.next(self.params.env2, sr);
                let env3 = voice.env3.next(self.params.env3, sr);

                let lfo1 = voice.lfo1.next(self.params.lfo1, sr, &mut voice.lfo_rng);
                let lfo2 = voice.lfo2.next(self.params.lfo2, sr, &mut voice.lfo_rng);
                let lfo3 = voice.lfo3.next(self.params.lfo3, sr, &mut voice.lfo_rng);

                let mods = self.params.mod_matrix.evaluate(ModSourceFrame {
                    env1,
                    env2,
                    env3,
                    lfo1,
                    lfo2,
                    lfo3,
                    velocity: voice.velocity_gain,
                    key_track: voice.key_track,
                });

                let pitch_mul = 2.0_f64.powf(mods.osc_pitch_semitones.clamp(-24.0, 24.0) / 12.0);
                let freq_a_base = voice.base_freq_hz * osc_a_tune * pitch_mul;
                let freq_b_base = voice.base_freq_hz * osc_b_tune * pitch_mul;

                let morph_a = (buf_a_morph[i] + mods.osc_a_morph).clamp(0.0, 1.0);
                let morph_b = (buf_b_morph[i] + mods.osc_b_morph).clamp(0.0, 1.0);
                let warp_a = (buf_a_warp[i] + mods.osc_a_warp).clamp(0.0, 1.0);
                let warp_b = (buf_b_warp[i] + mods.osc_b_warp).clamp(0.0, 1.0);
                let fm_amt = (buf_fm[i] + mods.fm_amount).clamp(0.0, 1.0);
                let osc_mix = (buf_mix[i] + mods.osc_mix).clamp(0.0, 1.0);

                let mut b_l = 0.0;
                let mut b_r = 0.0;
                let mut b_mono_for_fm = 0.0;
                for (u, phase_slot) in voice.phases_b.iter_mut().enumerate().take(unison_b) {
                    let pos = unison_position(u, unison_b);
                    let detune_ratio = 2.0_f64.powf((pos * buf_b_detune[i] * 0.5) / 1200.0);
                    let freq = freq_b_base * detune_ratio;
                    let phase = *phase_slot;
                    *phase_slot = (phase + freq / sr).rem_euclid(1.0);
                    let (warped_phase, freq_scale, window) =
                        warp_phase_and_freq_scale(phase, self.params.osc_b.warp_mode, warp_b);
                    let raw = bank_b.sample(morph_b, warped_phase, freq * freq_scale, sr);
                    let shaped =
                        apply_post_warp_shaping(raw, self.params.osc_b.warp_mode, warp_b) * window;
                    let (pan_l, pan_r) = equal_power_pan(pos * buf_b_spread[i]);
                    b_l += shaped * pan_l;
                    b_r += shaped * pan_r;
                    b_mono_for_fm += shaped;
                }
                b_l *= norm_u_b * buf_b_level[i];
                b_r *= norm_u_b * buf_b_level[i];
                b_mono_for_fm *= norm_u_b;

                let mut a_l = 0.0;
                let mut a_r = 0.0;
                for (u, phase_slot) in voice.phases_a.iter_mut().enumerate().take(unison_a) {
                    let pos = unison_position(u, unison_a);
                    let detune_ratio = 2.0_f64.powf((pos * buf_a_detune[i] * 0.5) / 1200.0);
                    let freq = freq_a_base * detune_ratio;
                    let phase = *phase_slot;
                    *phase_slot = (phase + freq / sr).rem_euclid(1.0);
                    let (fm_phase, fm_scale) = if fm_amt > 1e-6 {
                        apply_phase_fm(phase, b_mono_for_fm, fm_amt)
                    } else {
                        (phase, 1.0)
                    };
                    let (warped_phase, warp_scale, window) =
                        warp_phase_and_freq_scale(fm_phase, self.params.osc_a.warp_mode, warp_a);
                    let raw =
                        bank_a.sample(morph_a, warped_phase, freq * fm_scale * warp_scale, sr);
                    let shaped =
                        apply_post_warp_shaping(raw, self.params.osc_a.warp_mode, warp_a) * window;
                    let (pan_l, pan_r) = equal_power_pan(pos * buf_a_spread[i]);
                    a_l += shaped * pan_l;
                    a_r += shaped * pan_r;
                }
                a_l *= norm_u_a * buf_a_level[i];
                a_r *= norm_u_a * buf_a_level[i];

                let mixed_l = a_l * (1.0 - osc_mix) + b_l * osc_mix;
                let mixed_r = a_r * (1.0 - osc_mix) + b_r * osc_mix;

                let f1_cut = (buf_f1_cut[i] * 2.0_f64.powf(mods.filter1_cutoff_octaves))
                    .clamp(20.0, max_cutoff);
                let f1_res = (buf_f1_res[i] + mods.filter1_resonance).clamp(0.5, 10.0);
                let f2_cut = (buf_f2_cut[i] * 2.0_f64.powf(mods.filter2_cutoff_octaves))
                    .clamp(20.0, max_cutoff);
                let f2_res = (buf_f2_res[i] + mods.filter2_resonance).clamp(0.5, 10.0);

                let (filt_l, filt_r) = voice.filter.process_stereo(
                    mixed_l,
                    mixed_r,
                    DualFilterStep {
                        routing: self.params.filter_routing,
                        mode1: self.params.filter1_mode,
                        cutoff1_hz: f1_cut,
                        resonance1: f1_res,
                        drive1: buf_f1_drv[i],
                        mode2: self.params.filter2_mode,
                        cutoff2_hz: f2_cut,
                        resonance2: f2_res,
                        drive2: buf_f2_drv[i],
                        parallel_mix: buf_f_mix[i],
                        sample_rate_hz: sr,
                    },
                );

                let amp_mod = (1.0 + mods.amp_gain).clamp(0.0, 2.0);
                let amp = env1 * voice.velocity_gain * buf_gain[i] * amp_mod;
                out_l[i] += filt_l * amp;
                out_r[i] += filt_r * amp;
            }
        }

        for i in clamped_start..clamped_end {
            let mut l = out_l[i];
            let mut r = out_r[i];
            if self.params.dc_block_enabled {
                l = self.dc_l.process(l);
                r = self.dc_r.process(r);
            }
            out_l[i] = soft_clip_unit(l);
            out_r[i] = soft_clip_unit(r);
        }
    }

    fn select_slot(&self) -> usize {
        if let Some((idx, _)) = self.voices.iter().enumerate().find(|(_, v)| !v.is_active()) {
            return idx;
        }
        if let Some((idx, _)) = self
            .voices
            .iter()
            .enumerate()
            .filter(|(_, v)| matches!(v.env1.stage(), AdsrStage::Release | AdsrStage::HardFade))
            .min_by_key(|(_, v)| v.release_order)
        {
            return idx;
        }
        self.voices
            .iter()
            .enumerate()
            .min_by_key(|(_, v)| v.trigger_order)
            .map_or(0, |(idx, _)| idx)
    }
}

#[inline]
fn unison_position(index: usize, count: usize) -> f64 {
    if count <= 1 {
        0.0
    } else {
        (index as f64) * 2.0 / ((count - 1) as f64) - 1.0
    }
}

#[inline]
fn equal_power_pan(pan: f64) -> (f64, f64) {
    let clamped = pan.clamp(-1.0, 1.0);
    let angle = (clamped + 1.0) * 0.5 * FRAC_PI_2;
    (angle.cos(), angle.sin())
}

#[inline]
fn soft_clip_unit(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let abs = x.abs();
    if abs <= 0.85 {
        x
    } else {
        let excess = abs - 0.85;
        let compressed = 0.85 + 0.15 * (excess / 0.15).tanh();
        compressed.copysign(x).clamp(-1.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptor_contains_whitebox_metadata_and_chinese_groups() {
        let desc = build_synth_wavetable_descriptor().expect("descriptor");
        assert_eq!(desc.kind.as_str(), NODE_KIND_SYNTH_WAVETABLE);
        assert_eq!(desc.display_name, "双振荡器波表合成器");
        assert!(desc.param("osc_a_morph").is_some());
        assert!(desc.param("osc_b_morph").is_some());
        assert!(desc.param("filter1_cutoff_hz").is_some());
        assert!(desc.param("mod_1_amount").is_some());
        assert!(desc.param("mod_8_amount").is_some());
        assert!(desc.param("master_gain").is_some());
    }

    #[test]
    fn wavetable_preview_returns_bounded_waveform() {
        let synth = SynthWavetable::with_default_seed(SynthWavetableParams::default(), 48_000.0);
        let samples = synth.sample_bank_waveform(WavetableBankKind::Formant, 0.5, 256);
        assert_eq!(samples.len(), 256);
        assert!(samples.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
        let mut preview = [0.0_f64; 128];
        synth.preview_osc_a_waveform(&mut preview);
        assert!(preview.iter().any(|v| v.abs() > 0.1));
    }

    #[test]
    fn mipmap_selection_limits_harmonics_in_high_register() {
        let (lo_low, _, _) = select_mip_levels(110.0, 48_000.0);
        let (lo_high, _, _) = select_mip_levels(4_186.0, 48_000.0);
        assert!(lo_high > lo_low);
        assert!(lo_high >= 7);
    }
}
