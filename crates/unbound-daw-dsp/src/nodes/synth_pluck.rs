use crate::nodes::{NoteSource, midi_note_to_hz};
use crate::smoother::{ParamSmoother, flush_denormal, param_key_hash};
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

pub const PLUCK_MAX_VOICES: usize = 16;
const MIN_PLUCK_MIDI_PITCH: u8 = 24;

const HASH_DAMPING: u64 = param_key_hash("damping");
const HASH_BRIGHTNESS: u64 = param_key_hash("brightness");
const HASH_DECAY_FACTOR: u64 = param_key_hash("decay_factor");
const HASH_PICK_POSITION: u64 = param_key_hash("pick_position");
const HASH_GAIN: u64 = param_key_hash("gain");

#[derive(Debug, Clone, Copy)]
pub struct SynthPluckParams {
    pub damping: f64,
    pub brightness: f64,
    pub decay_factor: f64,
    pub pick_position: f64,
    pub gain: f64,
}

impl Default for SynthPluckParams {
    fn default() -> Self {
        Self {
            damping: 0.35,
            brightness: 0.75,
            decay_factor: 0.992,
            pick_position: 0.22,
            gain: 0.95,
        }
    }
}

#[derive(Debug, Clone)]
struct PluckVoice {
    active: bool,
    releasing: bool,
    pitch: u8,
    source: NoteSource,
    velocity_gain: f64,
    delay_line: Vec<f64>,
    delay_len: usize,
    read_pos: usize,
    allpass_coef: f64,
    allpass_prev_in: f64,
    allpass_prev_out: f64,
    lp_state: f64,
    dc_prev_in: f64,
    dc_prev_out: f64,
    hard_fade_left: usize,
    hard_fade_total: usize,
    pan_l: f64,
    pan_r: f64,
    energy_estimate: f64,
    age_samples: u64,
    trigger_order: u64,
    release_order: u64,
}

impl PluckVoice {
    fn new(max_delay_samples: usize) -> Self {
        Self {
            active: false,
            releasing: false,
            pitch: 0,
            source: NoteSource::Sequence,
            velocity_gain: 0.0,
            delay_line: vec![0.0; max_delay_samples],
            delay_len: 16,
            read_pos: 0,
            allpass_coef: 0.0,
            allpass_prev_in: 0.0,
            allpass_prev_out: 0.0,
            lp_state: 0.0,
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
            hard_fade_left: 0,
            hard_fade_total: 0,
            pan_l: 1.0,
            pan_r: 1.0,
            energy_estimate: 0.0,
            age_samples: 0,
            trigger_order: 0,
            release_order: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SynthPluck {
    params: SynthPluckParams,
    sample_rate_hz: f64,
    max_delay_samples: usize,
    rng: DeterministicRng,
    voices: Vec<PluckVoice>,
    trigger_counter: u64,
    release_counter: u64,
    damping_smoother: ParamSmoother,
    decay_smoother: ParamSmoother,
    gain_smoother: ParamSmoother,
}

impl SynthPluck {
    pub fn new(params: SynthPluckParams, sample_rate_hz: f64, seed: RenderSeed, salt: u64) -> Self {
        let lowest_hz = midi_note_to_hz(MIN_PLUCK_MIDI_PITCH);
        let max_delay_samples = ((sample_rate_hz / lowest_hz).ceil() as usize).max(64) + 8;
        let mut voices = Vec::with_capacity(PLUCK_MAX_VOICES);
        for _ in 0..PLUCK_MAX_VOICES {
            voices.push(PluckVoice::new(max_delay_samples));
        }
        Self {
            params,
            sample_rate_hz,
            max_delay_samples,
            rng: DeterministicRng::derive(seed, salt),
            voices,
            trigger_counter: 0,
            release_counter: 0,
            damping_smoother: ParamSmoother::new(
                params.damping.clamp(0.0, 0.99),
                10.0,
                sample_rate_hz,
            ),
            decay_smoother: ParamSmoother::new(
                params.decay_factor.clamp(0.90, 0.9995),
                10.0,
                sample_rate_hz,
            ),
            gain_smoother: ParamSmoother::new(params.gain.clamp(0.0, 2.0), 8.0, sample_rate_hz),
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_DAMPING => {
                let v = value.clamp(0.0, 0.99);
                self.params.damping = v;
                self.damping_smoother.set_target(v);
                true
            }
            HASH_BRIGHTNESS => {
                self.params.brightness = value.clamp(0.0, 1.0);
                true
            }
            HASH_DECAY_FACTOR => {
                let v = value.clamp(0.90, 0.9995);
                self.params.decay_factor = v;
                self.decay_smoother.set_target(v);
                true
            }
            HASH_PICK_POSITION => {
                self.params.pick_position = value.clamp(0.05, 0.5);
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
        let clamped_pitch = pitch.max(MIN_PLUCK_MIDI_PITCH);
        let freq = midi_note_to_hz(clamped_pitch);
        let exact_delay =
            (self.sample_rate_hz / freq).clamp(4.0, (self.max_delay_samples - 2) as f64);
        let integer_delay = (exact_delay - 0.5).floor().max(2.0) as usize;
        let frac = (exact_delay - (integer_delay as f64)).clamp(0.1, 1.5);
        let allpass_coef = (1.0 - frac) / (1.0 + frac);

        let brightness = self.params.brightness.clamp(0.0, 1.0);
        let pick_pos = self.params.pick_position.clamp(0.05, 0.5);
        let pick_delay = ((integer_delay as f64) * pick_pos).round().max(1.0) as usize;
        let lp_coef = 0.08 + 0.92 * brightness;

        let voice = &mut self.voices[slot];
        voice.active = true;
        voice.releasing = false;
        voice.pitch = pitch;
        voice.source = source;
        voice.velocity_gain = f64::from(velocity) / 127.0;
        voice.delay_len = integer_delay.min(self.max_delay_samples - 1);
        voice.read_pos = 0;
        voice.allpass_coef = allpass_coef;
        voice.allpass_prev_in = 0.0;
        voice.allpass_prev_out = 0.0;
        voice.lp_state = 0.0;
        voice.dc_prev_in = 0.0;
        voice.dc_prev_out = 0.0;
        voice.hard_fade_left = 0;
        voice.hard_fade_total = 0;
        let pan_offset = ((f64::from(pitch) - 60.0) / 36.0).clamp(-0.6, 0.6);
        voice.pan_l = (1.0 - pan_offset * 0.25).clamp(0.6, 1.2);
        voice.pan_r = (1.0 + pan_offset * 0.25).clamp(0.6, 1.2);
        voice.energy_estimate = 1.0;
        voice.age_samples = 0;
        voice.trigger_order = self.trigger_counter;
        voice.release_order = 0;

        let mut prev = 0.0;
        let mut sum = 0.0;
        for i in 0..voice.delay_len {
            let white = self.rng.next_f64_bipolar();
            prev += (white - prev) * lp_coef;
            voice.delay_line[i] = prev;
            sum += prev;
        }
        let mean = sum / (voice.delay_len as f64);
        for i in 0..voice.delay_len {
            voice.delay_line[i] -= mean;
        }
        if pick_delay < voice.delay_len {
            for i in (pick_delay..voice.delay_len).rev() {
                voice.delay_line[i] =
                    0.75 * voice.delay_line[i] - 0.5 * voice.delay_line[i - pick_delay];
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
        out_l[start..end].fill(0.0);
        out_r[start..end].fill(0.0);

        let norm = 1.0 / (PLUCK_MAX_VOICES as f64).sqrt();
        let mut damping_buf = [0.0_f64; BLOCK_FRAMES];
        let mut decay_buf = [0.0_f64; BLOCK_FRAMES];
        let mut gain_buf = [0.0_f64; BLOCK_FRAMES];
        for i in start..end {
            damping_buf[i] = self.damping_smoother.next().clamp(0.0, 0.99);
            decay_buf[i] = self.decay_smoother.next().clamp(0.90, 0.9995);
            gain_buf[i] = self.gain_smoother.next() * norm * 0.95;
        }

        for voice in &mut self.voices {
            if !voice.active {
                continue;
            }
            for i in start..end {
                if !voice.active {
                    break;
                }
                let raw = voice.delay_line[voice.read_pos];
                let damping = damping_buf[i];
                let filtered = flush_denormal((1.0 - damping) * raw + damping * voice.lp_state);
                voice.lp_state = filtered;

                let ap_out = flush_denormal(
                    voice.allpass_coef * (filtered - voice.allpass_prev_out)
                        + voice.allpass_prev_in,
                );
                voice.allpass_prev_in = filtered;
                voice.allpass_prev_out = ap_out;

                let effective_decay = if voice.releasing {
                    decay_buf[i].min(0.985)
                } else {
                    decay_buf[i]
                };
                voice.delay_line[voice.read_pos] = flush_denormal(ap_out * effective_decay);
                voice.read_pos += 1;
                if voice.read_pos >= voice.delay_len {
                    voice.read_pos = 0;
                }

                let dc_out = flush_denormal(raw - voice.dc_prev_in + 0.995 * voice.dc_prev_out);
                voice.dc_prev_in = raw;
                voice.dc_prev_out = dc_out;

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

                let amp = voice.velocity_gain * gain_buf[i] * fade_mul;
                out_l[i] += dc_out * amp * voice.pan_l;
                out_r[i] += dc_out * amp * voice.pan_r;

                voice.energy_estimate = voice.energy_estimate * 0.995 + dc_out.abs() * 0.005;
                voice.age_samples += 1;
                if voice.age_samples > (voice.delay_len as u64) * 2 && voice.energy_estimate < 1e-5
                {
                    voice.active = false;
                }
            }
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
