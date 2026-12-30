use std::ops::Range;

use crate::BLOCK_FRAMES;
use crate::granular_morph_dsp::{
    GRANMORPH_FORMANT_BANDS, GRANMORPH_FRAME_SAMPLES, GRANMORPH_WAVETABLE_FRAMES, GrainWindowKind,
    GranMorphTelemetrySnapshot, GranularMorphDspConfig, GranularMorphParamBlock,
    GranularMorphSynthEngine,
};
use crate::nodes::NoteSource;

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

const HASH_WAVETABLE_POS: u64 = fnv1a_64_const(b"wavetable_pos");
const HASH_DENSITY_HZ: u64 = fnv1a_64_const(b"density_hz");
const HASH_GRAIN_SIZE_MS: u64 = fnv1a_64_const(b"grain_size_ms");
const HASH_POSITION_SPRAY: u64 = fnv1a_64_const(b"position_spray");
const HASH_PITCH_SEMITONES: u64 = fnv1a_64_const(b"pitch_semitones");
const HASH_PITCH_SPRAY_CENTS: u64 = fnv1a_64_const(b"pitch_spray_cents");
const HASH_PAN_SPREAD: u64 = fnv1a_64_const(b"pan_spread");
const HASH_REVERSE_PROB: u64 = fnv1a_64_const(b"reverse_prob");
const HASH_WINDOW_KIND: u64 = fnv1a_64_const(b"window_kind");
const HASH_WINDOW_SHAPE: u64 = fnv1a_64_const(b"window_shape");
const HASH_FORMANT_ENABLED: u64 = fnv1a_64_const(b"formant_enabled");
const HASH_FORMANT_SHIFT_SEMITONES: u64 = fnv1a_64_const(b"formant_shift_semitones");
const HASH_FORMANT_PRESERVE_STRENGTH: u64 = fnv1a_64_const(b"formant_preserve_strength");
const HASH_ENERGY_NORM_STRENGTH: u64 = fnv1a_64_const(b"energy_norm_strength");
const HASH_OUTPUT_GAIN: u64 = fnv1a_64_const(b"output_gain");

fn window_kind_from_index(index: u16) -> GrainWindowKind {
    match index {
        0 => GrainWindowKind::Hann,
        1 => GrainWindowKind::Tukey,
        2 => GrainWindowKind::Blackman,
        _ => GrainWindowKind::Gaussian,
    }
}

#[derive(Debug, Clone)]
pub struct GranularMorphNode {
    engine: GranularMorphSynthEngine,
    params: GranularMorphParamBlock,
    last_telemetry: GranMorphTelemetrySnapshot,
    sequence_notes: [bool; 128],
    live_notes: [bool; 128],
}

impl GranularMorphNode {
    #[must_use]
    pub fn new(config: GranularMorphDspConfig, params: GranularMorphParamBlock) -> Self {
        Self {
            engine: GranularMorphSynthEngine::from_config(config),
            params,
            last_telemetry: GranMorphTelemetrySnapshot::default(),
            sequence_notes: [false; 128],
            live_notes: [false; 128],
        }
    }

    pub fn load_wavetable_bank(
        &mut self,
        frames: &[[f32; GRANMORPH_FRAME_SAMPLES]],
        envelopes: &[[f32; GRANMORPH_FORMANT_BANDS]],
    ) {
        let count = frames
            .len()
            .min(envelopes.len())
            .min(GRANMORPH_WAVETABLE_FRAMES);
        for idx in 0..count {
            self.engine
                .load_wavetable_frame(idx, &frames[idx], &envelopes[idx]);
        }
    }

    #[must_use]
    pub fn params(&self) -> &GranularMorphParamBlock {
        &self.params
    }

    pub fn set_params(&mut self, params: GranularMorphParamBlock) {
        self.params = params;
    }

    #[must_use]
    pub fn telemetry(&self) -> GranMorphTelemetrySnapshot {
        self.last_telemetry
    }

    #[must_use]
    pub fn active_voice_count(&self) -> usize {
        let note_count = (0..128)
            .filter(|&n| self.sequence_notes[n] || self.live_notes[n])
            .count();
        note_count.max(usize::from(self.last_telemetry.active_grain_count))
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8, source: NoteSource) {
        let idx = usize::from(pitch.min(127));
        match source {
            NoteSource::Sequence => self.sequence_notes[idx] = true,
            NoteSource::Live => self.live_notes[idx] = true,
        }
        let vel_norm = (f32::from(velocity) / 127.0).clamp(0.0, 1.0);
        self.engine.note_on(pitch.min(127), vel_norm);
    }

    pub fn note_off(&mut self, pitch: u8, source: NoteSource) {
        let idx = usize::from(pitch.min(127));
        match source {
            NoteSource::Sequence => self.sequence_notes[idx] = false,
            NoteSource::Live => self.live_notes[idx] = false,
        }
        if !self.sequence_notes[idx] && !self.live_notes[idx] {
            self.engine.note_off(pitch.min(127));
        }
    }

    pub fn release_sequence_notes(&mut self) {
        for idx in 0..128 {
            if self.sequence_notes[idx] {
                self.sequence_notes[idx] = false;
                if !self.live_notes[idx] {
                    self.engine.note_off(idx as u8);
                }
            }
        }
    }

    pub fn all_notes_off(&mut self) {
        for idx in 0..128 {
            if self.sequence_notes[idx] || self.live_notes[idx] {
                self.sequence_notes[idx] = false;
                self.live_notes[idx] = false;
                self.engine.note_off(idx as u8);
            }
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_WAVETABLE_POS => {
                self.params.wavetable_pos = value.clamp(0.0, 1.0) as f32;
                true
            }
            HASH_DENSITY_HZ => {
                self.params.density_hz = value.clamp(0.5, 200.0) as f32;
                true
            }
            HASH_GRAIN_SIZE_MS => {
                self.params.grain_size_ms = value.clamp(5.0, 1000.0) as f32;
                true
            }
            HASH_POSITION_SPRAY => {
                self.params.position_spray = value.clamp(0.0, 1.0) as f32;
                true
            }
            HASH_PITCH_SEMITONES => {
                self.params.pitch_semitones = value.clamp(-48.0, 48.0) as f32;
                true
            }
            HASH_PITCH_SPRAY_CENTS => {
                self.params.pitch_spray_cents = value.clamp(0.0, 1200.0) as f32;
                true
            }
            HASH_PAN_SPREAD => {
                self.params.pan_spread = value.clamp(0.0, 1.0) as f32;
                true
            }
            HASH_REVERSE_PROB => {
                self.params.reverse_prob = value.clamp(0.0, 1.0) as f32;
                true
            }
            HASH_WINDOW_KIND => {
                self.params.window_kind =
                    window_kind_from_index(value.round().clamp(0.0, 3.0) as u16);
                true
            }
            HASH_WINDOW_SHAPE => {
                self.params.window_shape = value.clamp(0.0, 1.0) as f32;
                true
            }
            HASH_FORMANT_ENABLED => {
                self.params.formant_enabled = value >= 0.5;
                true
            }
            HASH_FORMANT_SHIFT_SEMITONES => {
                self.params.formant_shift_semitones = value.clamp(-24.0, 24.0) as f32;
                true
            }
            HASH_FORMANT_PRESERVE_STRENGTH => {
                self.params.formant_preserve_strength = value.clamp(0.0, 1.0) as f32;
                true
            }
            HASH_ENERGY_NORM_STRENGTH => {
                self.params.energy_norm_strength = value.clamp(0.0, 1.0) as f32;
                true
            }
            HASH_OUTPUT_GAIN => {
                self.params.output_gain = value.clamp(0.0, 2.0) as f32;
                true
            }
            _ => false,
        }
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: u16) -> bool {
        match param_hash {
            HASH_WINDOW_KIND => {
                self.params.window_kind = window_kind_from_index(index);
                true
            }
            _ => false,
        }
    }

    pub fn process_range(
        &mut self,
        out_l: &mut [f64; BLOCK_FRAMES],
        out_r: &mut [f64; BLOCK_FRAMES],
        range: Range<usize>,
    ) {
        let start = range.start.min(BLOCK_FRAMES);
        let end = range.end.min(BLOCK_FRAMES);
        if start >= end {
            return;
        }
        let mut buf_l = [0.0_f32; BLOCK_FRAMES];
        let mut buf_r = [0.0_f32; BLOCK_FRAMES];
        let len = end - start;
        self.last_telemetry =
            self.engine
                .process_block(&self.params, &mut buf_l[..len], &mut buf_r[..len]);
        for i in 0..len {
            out_l[start + i] = f64::from(buf_l[i]);
            out_r[start + i] = f64::from(buf_r[i]);
        }
    }
}
