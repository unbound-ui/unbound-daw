mod descriptor;
mod piano;
mod primitives;
mod resonator;
mod string_waveguide;
mod wind_brass;

use std::collections::BTreeMap;

use unbound_daw_core::patch::{ParamKey, ParamValue};

use crate::nodes::{NoteSource, midi_note_to_hz};
use crate::smoother::{ParamSmoother, param_key_hash};
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

pub use descriptor::build_synth_phys_model_descriptor;

use piano::PianoVoice;
use primitives::{DcBlocker, soft_saturate};
use resonator::BodyResonatorBank;
use string_waveguide::StringWaveguideVoice;
use wind_brass::WindBrassVoice;

pub const NODE_KIND_SYNTH_PHYS_MODEL: &str = "synth.phys_model";
pub const PHYS_MODEL_MAX_VOICES: usize = 16;
const MIN_PHYS_MIDI_PITCH: u8 = 21;

const HASH_MODEL_INDEX: u64 = param_key_hash("model_index");
const HASH_HAMMER_HARDNESS: u64 = param_key_hash("hammer_hardness");
const HASH_BOW_VELOCITY: u64 = param_key_hash("bow_velocity");
const HASH_PICK_POSITION: u64 = param_key_hash("pick_position");
const HASH_REED_STIFFNESS: u64 = param_key_hash("reed_stiffness");
const HASH_BLOW_NOISE: u64 = param_key_hash("blow_noise");
const HASH_OVERBLOW: u64 = param_key_hash("overblow");
const HASH_STRING_DAMPING: u64 = param_key_hash("string_damping");
const HASH_INHARMONICITY: u64 = param_key_hash("inharmonicity");
const HASH_UNISON_DETUNE_CENTS: u64 = param_key_hash("unison_detune_cents");
const HASH_BODY_RESONANCE: u64 = param_key_hash("body_resonance");
const HASH_SYMPATHETIC_RESONANCE: u64 = param_key_hash("sympathetic_resonance");
const HASH_TREMOLO_DEPTH: u64 = param_key_hash("tremolo_depth");
const HASH_BREATH: u64 = param_key_hash("breath");
const HASH_AFTERTOUCH: u64 = param_key_hash("aftertouch");
const HASH_EXPRESSION: u64 = param_key_hash("expression");
const HASH_BOW_PRESSURE: u64 = param_key_hash("bow_pressure");
const HASH_DAMPER_PEDAL: u64 = param_key_hash("damper_pedal");
const HASH_STEREO_WIDTH: u64 = param_key_hash("stereo_width");
const HASH_GAIN: u64 = param_key_hash("gain");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PhysModelFamily {
    AcousticPiano,
    ElectricPiano,
    BowedString,
    PluckedString,
    Woodwind,
    Brass,
}

impl PhysModelFamily {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AcousticPiano => "acoustic_piano",
            Self::ElectricPiano => "electric_piano",
            Self::BowedString => "bowed_string",
            Self::PluckedString => "plucked_string",
            Self::Woodwind => "woodwind",
            Self::Brass => "brass",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "acoustic_piano" => Some(Self::AcousticPiano),
            "electric_piano" => Some(Self::ElectricPiano),
            "bowed_string" => Some(Self::BowedString),
            "plucked_string" => Some(Self::PluckedString),
            "woodwind" => Some(Self::Woodwind),
            "brass" => Some(Self::Brass),
            _ => None,
        }
    }

    pub fn from_index(index: f64) -> Self {
        match index.round().clamp(0.0, 5.0) as u8 {
            0 => Self::AcousticPiano,
            1 => Self::ElectricPiano,
            2 => Self::BowedString,
            3 => Self::PluckedString,
            4 => Self::Woodwind,
            _ => Self::Brass,
        }
    }

    pub const fn to_index(self) -> f64 {
        match self {
            Self::AcousticPiano => 0.0,
            Self::ElectricPiano => 1.0,
            Self::BowedString => 2.0,
            Self::PluckedString => 3.0,
            Self::Woodwind => 4.0,
            Self::Brass => 5.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SynthPhysModelParams {
    pub model_family: PhysModelFamily,
    pub hammer_hardness: f64,
    pub bow_velocity: f64,
    pub pick_position: f64,
    pub reed_stiffness: f64,
    pub blow_noise: f64,
    pub overblow: f64,
    pub string_damping: f64,
    pub inharmonicity: f64,
    pub unison_detune_cents: f64,
    pub body_resonance: f64,
    pub sympathetic_resonance: f64,
    pub tremolo_depth: f64,
    pub breath: f64,
    pub aftertouch: f64,
    pub expression: f64,
    pub bow_pressure: f64,
    pub damper_pedal: f64,
    pub stereo_width: f64,
    pub gain: f64,
}

impl Default for SynthPhysModelParams {
    fn default() -> Self {
        Self {
            model_family: PhysModelFamily::AcousticPiano,
            hammer_hardness: 0.55,
            bow_velocity: 0.58,
            pick_position: 0.22,
            reed_stiffness: 0.45,
            blow_noise: 0.12,
            overblow: 0.0,
            string_damping: 0.28,
            inharmonicity: 0.22,
            unison_detune_cents: 1.8,
            body_resonance: 0.55,
            sympathetic_resonance: 0.35,
            tremolo_depth: 0.25,
            breath: 0.78,
            aftertouch: 0.0,
            expression: 0.85,
            bow_pressure: 0.55,
            damper_pedal: 0.0,
            stereo_width: 0.65,
            gain: 0.90,
        }
    }
}

#[derive(Debug, Clone)]
struct PhysVoice {
    active: bool,
    releasing: bool,
    pitch: u8,
    source: NoteSource,
    family: PhysModelFamily,
    rng: DeterministicRng,
    piano: PianoVoice,
    string: StringWaveguideVoice,
    wind: WindBrassVoice,
    hard_fade_left: usize,
    hard_fade_total: usize,
    pan_offset: f64,
    trigger_order: u64,
    release_order: u64,
}

impl PhysVoice {
    fn new(
        max_delay_samples: usize,
        sample_rate_hz: f64,
        seed: RenderSeed,
        slot_salt: u64,
    ) -> Self {
        Self {
            active: false,
            releasing: false,
            pitch: 60,
            source: NoteSource::Sequence,
            family: PhysModelFamily::AcousticPiano,
            rng: DeterministicRng::derive(seed, slot_salt),
            piano: PianoVoice::new(max_delay_samples, sample_rate_hz),
            string: StringWaveguideVoice::new(max_delay_samples),
            wind: WindBrassVoice::new(max_delay_samples, sample_rate_hz),
            hard_fade_left: 0,
            hard_fade_total: 0,
            pan_offset: 0.0,
            trigger_order: 0,
            release_order: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SynthPhysModel {
    params: SynthPhysModelParams,
    sample_rate_hz: f64,
    seed: RenderSeed,
    salt: u64,
    voices: Vec<PhysVoice>,
    body: BodyResonatorBank,
    master_dc_l: DcBlocker,
    master_dc_r: DcBlocker,
    trigger_counter: u64,
    release_counter: u64,
    hammer_hardness_smoother: ParamSmoother,
    bow_velocity_smoother: ParamSmoother,
    pick_position_smoother: ParamSmoother,
    reed_stiffness_smoother: ParamSmoother,
    blow_noise_smoother: ParamSmoother,
    overblow_smoother: ParamSmoother,
    string_damping_smoother: ParamSmoother,
    inharmonicity_smoother: ParamSmoother,
    unison_detune_smoother: ParamSmoother,
    body_resonance_smoother: ParamSmoother,
    sympathetic_smoother: ParamSmoother,
    tremolo_depth_smoother: ParamSmoother,
    breath_smoother: ParamSmoother,
    aftertouch_smoother: ParamSmoother,
    expression_smoother: ParamSmoother,
    bow_pressure_smoother: ParamSmoother,
    damper_pedal_smoother: ParamSmoother,
    stereo_width_smoother: ParamSmoother,
    gain_smoother: ParamSmoother,
}

impl SynthPhysModel {
    pub fn new(
        params: SynthPhysModelParams,
        sample_rate_hz: f64,
        seed: RenderSeed,
        salt: u64,
    ) -> Self {
        let sr = sample_rate_hz.max(8_000.0);
        let lowest_hz = midi_note_to_hz(MIN_PHYS_MIDI_PITCH);
        let max_delay_samples = ((sr / lowest_hz).ceil() as usize).max(128) + 16;
        let mut voices = Vec::with_capacity(PHYS_MODEL_MAX_VOICES);
        for idx in 0..PHYS_MODEL_MAX_VOICES {
            let slot_salt = salt
                .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                .wrapping_add((idx as u64) + 1);
            voices.push(PhysVoice::new(max_delay_samples, sr, seed, slot_salt));
        }
        Self {
            params,
            sample_rate_hz: sr,
            seed,
            salt,
            voices,
            body: BodyResonatorBank::new(params.model_family, sr),
            master_dc_l: DcBlocker::new(0.997),
            master_dc_r: DcBlocker::new(0.997),
            trigger_counter: 0,
            release_counter: 0,
            hammer_hardness_smoother: ParamSmoother::new(
                params.hammer_hardness.clamp(0.0, 1.0),
                10.0,
                sr,
            ),
            bow_velocity_smoother: ParamSmoother::new(
                params.bow_velocity.clamp(0.05, 1.0),
                12.0,
                sr,
            ),
            pick_position_smoother: ParamSmoother::new(
                params.pick_position.clamp(0.08, 0.48),
                12.0,
                sr,
            ),
            reed_stiffness_smoother: ParamSmoother::new(
                params.reed_stiffness.clamp(0.0, 1.0),
                12.0,
                sr,
            ),
            blow_noise_smoother: ParamSmoother::new(params.blow_noise.clamp(0.0, 0.5), 10.0, sr),
            overblow_smoother: ParamSmoother::new(params.overblow.clamp(0.0, 1.0), 14.0, sr),
            string_damping_smoother: ParamSmoother::new(
                params.string_damping.clamp(0.0, 0.92),
                10.0,
                sr,
            ),
            inharmonicity_smoother: ParamSmoother::new(
                params.inharmonicity.clamp(0.0, 1.0),
                12.0,
                sr,
            ),
            unison_detune_smoother: ParamSmoother::new(
                params.unison_detune_cents.clamp(0.0, 25.0),
                12.0,
                sr,
            ),
            body_resonance_smoother: ParamSmoother::new(
                params.body_resonance.clamp(0.0, 1.0),
                12.0,
                sr,
            ),
            sympathetic_smoother: ParamSmoother::new(
                params.sympathetic_resonance.clamp(0.0, 1.0),
                14.0,
                sr,
            ),
            tremolo_depth_smoother: ParamSmoother::new(
                params.tremolo_depth.clamp(0.0, 1.0),
                12.0,
                sr,
            ),
            breath_smoother: ParamSmoother::new(params.breath.clamp(0.05, 1.0), 10.0, sr),
            aftertouch_smoother: ParamSmoother::new(params.aftertouch.clamp(0.0, 1.0), 10.0, sr),
            expression_smoother: ParamSmoother::new(params.expression.clamp(0.0, 1.0), 10.0, sr),
            bow_pressure_smoother: ParamSmoother::new(
                params.bow_pressure.clamp(0.05, 1.0),
                10.0,
                sr,
            ),
            damper_pedal_smoother: ParamSmoother::new(params.damper_pedal.clamp(0.0, 1.0), 8.0, sr),
            stereo_width_smoother: ParamSmoother::new(
                params.stereo_width.clamp(0.0, 1.0),
                10.0,
                sr,
            ),
            gain_smoother: ParamSmoother::new(params.gain.clamp(0.0, 2.0), 8.0, sr),
        }
    }

    pub fn from_patch_params(
        patch_params: &BTreeMap<ParamKey, ParamValue>,
        sample_rate_hz: f64,
        seed: RenderSeed,
        salt: u64,
    ) -> Self {
        let mut params = SynthPhysModelParams::default();
        for (key, value) in patch_params {
            match (key.as_str(), value) {
                ("model_family", ParamValue::Enum(name)) => {
                    if let Some(family) = PhysModelFamily::from_name(name.as_str()) {
                        params.model_family = family;
                    }
                }
                ("model_index", ParamValue::Float(v)) => {
                    params.model_family = PhysModelFamily::from_index(v.get());
                }
                ("hammer_hardness", ParamValue::Float(v)) => {
                    params.hammer_hardness = v.get().clamp(0.0, 1.0);
                }
                ("bow_velocity", ParamValue::Float(v)) => {
                    params.bow_velocity = v.get().clamp(0.05, 1.0);
                }
                ("pick_position", ParamValue::Float(v)) => {
                    params.pick_position = v.get().clamp(0.08, 0.48);
                }
                ("reed_stiffness", ParamValue::Float(v)) => {
                    params.reed_stiffness = v.get().clamp(0.0, 1.0);
                }
                ("blow_noise", ParamValue::Float(v)) => {
                    params.blow_noise = v.get().clamp(0.0, 0.5);
                }
                ("overblow", ParamValue::Float(v)) => {
                    params.overblow = v.get().clamp(0.0, 1.0);
                }
                ("string_damping", ParamValue::Float(v)) => {
                    params.string_damping = v.get().clamp(0.0, 0.92);
                }
                ("inharmonicity", ParamValue::Float(v)) => {
                    params.inharmonicity = v.get().clamp(0.0, 1.0);
                }
                ("unison_detune_cents", ParamValue::Float(v)) => {
                    params.unison_detune_cents = v.get().clamp(0.0, 25.0);
                }
                ("body_resonance", ParamValue::Float(v)) => {
                    params.body_resonance = v.get().clamp(0.0, 1.0);
                }
                ("sympathetic_resonance", ParamValue::Float(v)) => {
                    params.sympathetic_resonance = v.get().clamp(0.0, 1.0);
                }
                ("tremolo_depth", ParamValue::Float(v)) => {
                    params.tremolo_depth = v.get().clamp(0.0, 1.0);
                }
                ("breath", ParamValue::Float(v)) => {
                    params.breath = v.get().clamp(0.05, 1.0);
                }
                ("aftertouch", ParamValue::Float(v)) => {
                    params.aftertouch = v.get().clamp(0.0, 1.0);
                }
                ("expression", ParamValue::Float(v)) => {
                    params.expression = v.get().clamp(0.0, 1.0);
                }
                ("bow_pressure", ParamValue::Float(v)) => {
                    params.bow_pressure = v.get().clamp(0.05, 1.0);
                }
                ("damper_pedal", ParamValue::Float(v)) => {
                    params.damper_pedal = v.get().clamp(0.0, 1.0);
                }
                ("stereo_width", ParamValue::Float(v)) => {
                    params.stereo_width = v.get().clamp(0.0, 1.0);
                }
                ("gain", ParamValue::Float(v)) => {
                    params.gain = v.get().clamp(0.0, 2.0);
                }
                _ => {}
            }
        }
        Self::new(params, sample_rate_hz, seed, salt)
    }

    pub const fn model_family(&self) -> PhysModelFamily {
        self.params.model_family
    }

    pub const fn params(&self) -> SynthPhysModelParams {
        self.params
    }

    pub fn set_model_family(&mut self, family: PhysModelFamily) {
        if self.params.model_family != family {
            self.params.model_family = family;
            self.body.configure_family(family);
        }
    }

    pub fn reset(&mut self) {
        for voice in &mut self.voices {
            voice.active = false;
            voice.releasing = false;
            voice.hard_fade_left = 0;
            voice.hard_fade_total = 0;
        }
        self.body.reset();
        self.master_dc_l.reset();
        self.master_dc_r.reset();
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_MODEL_INDEX => {
                let family = PhysModelFamily::from_index(value);
                self.set_model_family(family);
                true
            }
            HASH_HAMMER_HARDNESS => {
                let v = value.clamp(0.0, 1.0);
                self.params.hammer_hardness = v;
                self.hammer_hardness_smoother.set_target(v);
                true
            }
            HASH_BOW_VELOCITY => {
                let v = value.clamp(0.05, 1.0);
                self.params.bow_velocity = v;
                self.bow_velocity_smoother.set_target(v);
                true
            }
            HASH_PICK_POSITION => {
                let v = value.clamp(0.08, 0.48);
                self.params.pick_position = v;
                self.pick_position_smoother.set_target(v);
                true
            }
            HASH_REED_STIFFNESS => {
                let v = value.clamp(0.0, 1.0);
                self.params.reed_stiffness = v;
                self.reed_stiffness_smoother.set_target(v);
                true
            }
            HASH_BLOW_NOISE => {
                let v = value.clamp(0.0, 0.5);
                self.params.blow_noise = v;
                self.blow_noise_smoother.set_target(v);
                true
            }
            HASH_OVERBLOW => {
                let v = value.clamp(0.0, 1.0);
                self.params.overblow = v;
                self.overblow_smoother.set_target(v);
                true
            }
            HASH_STRING_DAMPING => {
                let v = value.clamp(0.0, 0.92);
                self.params.string_damping = v;
                self.string_damping_smoother.set_target(v);
                true
            }
            HASH_INHARMONICITY => {
                let v = value.clamp(0.0, 1.0);
                self.params.inharmonicity = v;
                self.inharmonicity_smoother.set_target(v);
                true
            }
            HASH_UNISON_DETUNE_CENTS => {
                let v = value.clamp(0.0, 25.0);
                self.params.unison_detune_cents = v;
                self.unison_detune_smoother.set_target(v);
                true
            }
            HASH_BODY_RESONANCE => {
                let v = value.clamp(0.0, 1.0);
                self.params.body_resonance = v;
                self.body_resonance_smoother.set_target(v);
                true
            }
            HASH_SYMPATHETIC_RESONANCE => {
                let v = value.clamp(0.0, 1.0);
                self.params.sympathetic_resonance = v;
                self.sympathetic_smoother.set_target(v);
                true
            }
            HASH_TREMOLO_DEPTH => {
                let v = value.clamp(0.0, 1.0);
                self.params.tremolo_depth = v;
                self.tremolo_depth_smoother.set_target(v);
                true
            }
            HASH_BREATH => {
                let v = value.clamp(0.05, 1.0);
                self.params.breath = v;
                self.breath_smoother.set_target(v);
                true
            }
            HASH_AFTERTOUCH => {
                let v = value.clamp(0.0, 1.0);
                self.params.aftertouch = v;
                self.aftertouch_smoother.set_target(v);
                true
            }
            HASH_EXPRESSION => {
                let v = value.clamp(0.0, 1.0);
                self.params.expression = v;
                self.expression_smoother.set_target(v);
                true
            }
            HASH_BOW_PRESSURE => {
                let v = value.clamp(0.05, 1.0);
                self.params.bow_pressure = v;
                self.bow_pressure_smoother.set_target(v);
                true
            }
            HASH_DAMPER_PEDAL => {
                let v = value.clamp(0.0, 1.0);
                self.params.damper_pedal = v;
                self.damper_pedal_smoother.set_target(v);
                true
            }
            HASH_STEREO_WIDTH => {
                let v = value.clamp(0.0, 1.0);
                self.params.stereo_width = v;
                self.stereo_width_smoother.set_target(v);
                true
            }
            HASH_GAIN => {
                let v = value.clamp(0.0, 2.0);
                self.params.gain = v;
                self.gain_smoother.set_target(v);
                true
            }
            _ => false,
        }
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8, source: NoteSource) {
        let slot = self.select_slot();
        self.trigger_counter = self.trigger_counter.wrapping_add(1);
        let clamped_pitch = pitch.max(MIN_PHYS_MIDI_PITCH);
        let freq_hz = midi_note_to_hz(clamped_pitch);
        let velocity_norm = (f64::from(velocity) / 127.0).clamp(0.05, 1.0);
        let family = self.params.model_family;
        let voice_salt = self
            .salt
            .wrapping_mul(0xBF58_476D_1CE4_E5B9)
            .wrapping_add(self.trigger_counter);

        let voice = &mut self.voices[slot];
        voice.active = true;
        voice.releasing = false;
        voice.pitch = pitch;
        voice.source = source;
        voice.family = family;
        voice.rng = DeterministicRng::derive(self.seed, voice_salt);
        voice.hard_fade_left = 0;
        voice.hard_fade_total = 0;
        voice.pan_offset = ((f64::from(pitch) - 60.0) / 36.0).clamp(-0.65, 0.65);
        voice.trigger_order = self.trigger_counter;
        voice.release_order = 0;

        match family {
            PhysModelFamily::AcousticPiano => {
                voice.piano.trigger(
                    freq_hz,
                    velocity_norm,
                    self.hammer_hardness_smoother.current(),
                    false,
                    self.sample_rate_hz,
                    &mut voice.rng,
                );
            }
            PhysModelFamily::ElectricPiano => {
                voice.piano.trigger(
                    freq_hz,
                    velocity_norm,
                    self.hammer_hardness_smoother.current(),
                    true,
                    self.sample_rate_hz,
                    &mut voice.rng,
                );
            }
            PhysModelFamily::BowedString => {
                voice.string.trigger(
                    freq_hz,
                    velocity_norm,
                    self.pick_position_smoother.current(),
                    self.hammer_hardness_smoother.current(),
                    true,
                    self.sample_rate_hz,
                    &mut voice.rng,
                );
            }
            PhysModelFamily::PluckedString => {
                voice.string.trigger(
                    freq_hz,
                    velocity_norm,
                    self.pick_position_smoother.current(),
                    self.hammer_hardness_smoother.current(),
                    false,
                    self.sample_rate_hz,
                    &mut voice.rng,
                );
            }
            PhysModelFamily::Woodwind | PhysModelFamily::Brass => {
                voice
                    .wind
                    .trigger(freq_hz, velocity_norm, self.sample_rate_hz);
            }
        }
    }

    pub fn note_off(&mut self, pitch: u8, source: NoteSource) {
        for voice in &mut self.voices {
            if voice.active && !voice.releasing && voice.pitch == pitch && voice.source == source {
                self.release_counter = self.release_counter.wrapping_add(1);
                voice.releasing = true;
                voice.release_order = self.release_counter;
            }
        }
    }

    pub fn release_sequence_notes(&mut self) {
        for voice in &mut self.voices {
            if voice.active && !voice.releasing && voice.source == NoteSource::Sequence {
                self.release_counter = self.release_counter.wrapping_add(1);
                voice.releasing = true;
                voice.release_order = self.release_counter;
            }
        }
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count()
    }

    pub fn all_notes_off(&mut self) {
        self.hard_fade(64);
    }

    pub fn hard_fade(&mut self, fade_frames: usize) {
        let frames = fade_frames.max(1);
        for voice in &mut self.voices {
            if voice.active {
                voice.hard_fade_left = frames;
                voice.hard_fade_total = frames;
            }
        }
    }

    pub fn render_range(
        &mut self,
        out_l: &mut [f64; BLOCK_FRAMES],
        out_r: &mut [f64; BLOCK_FRAMES],
        start: usize,
        end: usize,
    ) {
        let end = end.min(BLOCK_FRAMES);
        if start >= end {
            return;
        }
        out_l[start..end].fill(0.0);
        out_r[start..end].fill(0.0);

        let voice_norm = 1.0 / (PHYS_MODEL_MAX_VOICES as f64).sqrt();
        let sr = self.sample_rate_hz;

        for i in start..end {
            let _hammer = self.hammer_hardness_smoother.next();
            let bow_velocity = self.bow_velocity_smoother.next();
            let pick_position = self.pick_position_smoother.next();
            let reed_stiffness = self.reed_stiffness_smoother.next();
            let blow_noise = self.blow_noise_smoother.next();
            let overblow = self.overblow_smoother.next();
            let string_damping = self.string_damping_smoother.next();
            let inharmonicity = self.inharmonicity_smoother.next();
            let unison_detune = self.unison_detune_smoother.next();
            let body_resonance = self.body_resonance_smoother.next();
            let sympathetic = self.sympathetic_smoother.next();
            let tremolo_depth = self.tremolo_depth_smoother.next();
            let breath = self.breath_smoother.next();
            let aftertouch = self.aftertouch_smoother.next();
            let expression = self.expression_smoother.next();
            let bow_pressure = self.bow_pressure_smoother.next();
            let damper_pedal = self.damper_pedal_smoother.next();
            let stereo_width = self.stereo_width_smoother.next();
            let gain = self.gain_smoother.next();

            let mut sum_l = 0.0;
            let mut sum_r = 0.0;

            for voice in &mut self.voices {
                if !voice.active {
                    continue;
                }
                let (sample, still_alive) = match voice.family {
                    PhysModelFamily::AcousticPiano => voice.piano.tick(
                        false,
                        voice.releasing,
                        damper_pedal,
                        string_damping,
                        inharmonicity,
                        unison_detune,
                        aftertouch,
                        expression,
                        sr,
                        &mut voice.rng,
                    ),
                    PhysModelFamily::ElectricPiano => voice.piano.tick(
                        true,
                        voice.releasing,
                        damper_pedal,
                        string_damping,
                        inharmonicity,
                        unison_detune,
                        aftertouch,
                        expression,
                        sr,
                        &mut voice.rng,
                    ),
                    PhysModelFamily::BowedString => voice.string.tick(
                        true,
                        voice.releasing,
                        pick_position,
                        bow_velocity,
                        bow_pressure,
                        string_damping,
                        inharmonicity,
                        aftertouch,
                        expression,
                        damper_pedal,
                        sr,
                        &mut voice.rng,
                    ),
                    PhysModelFamily::PluckedString => voice.string.tick(
                        false,
                        voice.releasing,
                        pick_position,
                        bow_velocity,
                        bow_pressure,
                        string_damping,
                        inharmonicity,
                        aftertouch,
                        expression,
                        damper_pedal,
                        sr,
                        &mut voice.rng,
                    ),
                    PhysModelFamily::Woodwind => voice.wind.tick(
                        false,
                        voice.releasing,
                        breath,
                        expression,
                        aftertouch,
                        reed_stiffness,
                        blow_noise,
                        string_damping,
                        overblow,
                        sr,
                        &mut voice.rng,
                    ),
                    PhysModelFamily::Brass => voice.wind.tick(
                        true,
                        voice.releasing,
                        breath,
                        expression,
                        aftertouch,
                        reed_stiffness,
                        blow_noise,
                        string_damping,
                        overblow,
                        sr,
                        &mut voice.rng,
                    ),
                };

                let fade_mul = if voice.hard_fade_left > 0 {
                    let mul = (voice.hard_fade_left as f64) / (voice.hard_fade_total.max(1) as f64);
                    voice.hard_fade_left -= 1;
                    if voice.hard_fade_left == 0 {
                        voice.active = false;
                    }
                    mul
                } else {
                    1.0
                };

                if !still_alive {
                    voice.active = false;
                }

                let spread = stereo_width * 0.45;
                let pan_l = (1.0 - voice.pan_offset * spread).clamp(0.5, 1.35);
                let pan_r = (1.0 + voice.pan_offset * spread).clamp(0.5, 1.35);
                let scaled = sample * voice_norm * fade_mul;
                sum_l += scaled * pan_l;
                sum_r += scaled * pan_r;
            }

            let (body_l, body_r) = self.body.process_stereo(
                sum_l,
                sum_r,
                body_resonance,
                sympathetic,
                damper_pedal,
                tremolo_depth,
                stereo_width,
            );

            let dc_l = self.master_dc_l.process(body_l) * gain * 1.45;
            let dc_r = self.master_dc_r.process(body_r) * gain * 1.45;
            out_l[i] = soft_saturate(dc_l, 0.985);
            out_r[i] = soft_saturate(dc_r, 0.985);
        }
    }

    fn select_slot(&self) -> usize {
        if let Some((idx, _)) = self.voices.iter().enumerate().find(|(_, v)| !v.active) {
            return idx;
        }
        if let Some((idx, _)) = self
            .voices
            .iter()
            .enumerate()
            .filter(|(_, v)| v.releasing)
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
