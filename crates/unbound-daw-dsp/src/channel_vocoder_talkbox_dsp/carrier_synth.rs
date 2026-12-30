use super::{DspCarrierSource, DspVocoderParams, VOCODER_DSP_MAX_CARRIER_VOICES, sanitize_f64};

const SUPER_SAW_COUNT: usize = 7;
const SUPER_SAW_DETUNE_RATIOS: [f64; SUPER_SAW_COUNT] = [-1.0, -0.66, -0.33, 0.0, 0.33, 0.66, 1.0];

#[derive(Debug, Clone, Copy)]
struct CarrierVoice {
    active: bool,
    gate: bool,
    held_by_chord: bool,
    midi_note: u8,
    velocity: f64,
    env: f64,
    age: u64,
    phase: f64,
    super_phases: [f64; SUPER_SAW_COUNT],
}

impl CarrierVoice {
    const fn new() -> Self {
        Self {
            active: false,
            gate: false,
            held_by_chord: false,
            midi_note: 60,
            velocity: 0.0,
            env: 0.0,
            age: 0,
            phase: 0.0,
            super_phases: [0.0; SUPER_SAW_COUNT],
        }
    }

    fn reset(&mut self) {
        self.active = false;
        self.gate = false;
        self.held_by_chord = false;
        self.velocity = 0.0;
        self.env = 0.0;
        self.age = 0;
        self.phase = 0.0;
        self.super_phases = [0.0; SUPER_SAW_COUNT];
    }
}

#[derive(Debug, Clone, Copy)]
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    #[inline]
    fn next_f64_bipolar(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let norm = (z >> 11) as f64 / ((1u64 << 53) as f64);
        norm * 2.0 - 1.0
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct VocoderCarrierSynth {
    sample_rate: f64,
    source: DspCarrierSource,
    octave_shift: i8,
    detune_cents: f64,
    pulse_width: f64,
    stereo_spread: f64,
    chord_hold: bool,
    level_linear: f64,
    attack_coeff: f64,
    release_coeff: f64,
    voice_age_counter: u64,
    voices: [CarrierVoice; VOCODER_DSP_MAX_CARRIER_VOICES],
    rng_l: SplitMix64,
    rng_r: SplitMix64,
    pink_l: f64,
    pink_r: f64,
    active_voice_count: u8,
}

impl VocoderCarrierSynth {
    pub(crate) fn new(sample_rate: f64) -> Self {
        let sr = sample_rate.clamp(8_000.0, 384_000.0);
        Self {
            sample_rate: sr,
            source: DspCarrierSource::PolySaw,
            octave_shift: 0,
            detune_cents: 12.0,
            pulse_width: 0.5,
            stereo_spread: 0.5,
            chord_hold: false,
            level_linear: 0.8,
            attack_coeff: 1.0 - (-1.0 / (0.002 * sr)).exp(),
            release_coeff: 1.0 - (-1.0 / (0.040 * sr)).exp(),
            voice_age_counter: 0,
            voices: [CarrierVoice::new(); VOCODER_DSP_MAX_CARRIER_VOICES],
            rng_l: SplitMix64::new(0x1357_9BDF_2468_ACE0),
            rng_r: SplitMix64::new(0xFDB9_7531_ECA8_6420),
            pink_l: 0.0,
            pink_r: 0.0,
            active_voice_count: 0,
        }
    }

    pub(crate) fn reset(&mut self) {
        for voice in &mut self.voices {
            voice.reset();
        }
        self.voice_age_counter = 0;
        self.rng_l = SplitMix64::new(0x1357_9BDF_2468_ACE0);
        self.rng_r = SplitMix64::new(0xFDB9_7531_ECA8_6420);
        self.pink_l = 0.0;
        self.pink_r = 0.0;
        self.active_voice_count = 0;
    }

    pub(crate) fn update_params(&mut self, params: &DspVocoderParams) {
        let prev_hold = self.chord_hold;
        self.source = params.carrier_source;
        self.octave_shift = params.carrier_octave_shift.clamp(-3, 3);
        self.detune_cents = f64::from(params.carrier_detune_cents).clamp(0.0, 100.0);
        self.pulse_width = f64::from(params.carrier_pulse_width).clamp(0.05, 0.95);
        self.stereo_spread = f64::from(params.carrier_stereo_spread).clamp(0.0, 1.0);
        self.chord_hold = params.carrier_chord_hold;
        self.level_linear = f64::from(params.carrier_level_linear).clamp(0.0, 4.0);

        if prev_hold && !self.chord_hold {
            for voice in &mut self.voices {
                if voice.held_by_chord {
                    voice.held_by_chord = false;
                    voice.gate = false;
                }
            }
        }
    }

    pub(crate) fn note_on(&mut self, midi_note: u8, velocity: f32) {
        let vel = if velocity.is_finite() {
            f64::from(velocity).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if vel <= 0.0 {
            self.note_off(midi_note);
            return;
        }

        let mut target_idx = None;
        for (idx, voice) in self.voices.iter().enumerate() {
            if voice.active && voice.midi_note == midi_note {
                target_idx = Some(idx);
                break;
            }
        }

        if target_idx.is_none() {
            for (idx, voice) in self.voices.iter().enumerate() {
                if !voice.active {
                    target_idx = Some(idx);
                    break;
                }
            }
        }

        let idx = target_idx.unwrap_or_else(|| {
            let mut steal_idx = 0usize;
            let mut best_env = f64::INFINITY;
            let mut oldest_age = u64::MAX;
            for (i, voice) in self.voices.iter().enumerate() {
                if voice.env < best_env
                    || ((voice.env - best_env).abs() < 1.0e-6 && voice.age < oldest_age)
                {
                    best_env = voice.env;
                    oldest_age = voice.age;
                    steal_idx = i;
                }
            }
            steal_idx
        });

        self.voice_age_counter = self.voice_age_counter.wrapping_add(1);
        let voice = &mut self.voices[idx];
        let retrigger = voice.active && voice.midi_note == midi_note;
        voice.active = true;
        voice.gate = true;
        voice.held_by_chord = false;
        voice.midi_note = midi_note;
        voice.velocity = vel;
        voice.age = self.voice_age_counter;
        if !retrigger {
            voice.env = 0.0;
            voice.phase = 0.0;
            for (s_idx, p_slot) in voice.super_phases.iter_mut().enumerate() {
                *p_slot = (s_idx as f64) / (SUPER_SAW_COUNT as f64);
            }
        }
    }

    pub(crate) fn note_off(&mut self, midi_note: u8) {
        for voice in &mut self.voices {
            if voice.active && voice.midi_note == midi_note {
                if self.chord_hold {
                    voice.held_by_chord = true;
                } else {
                    voice.gate = false;
                }
            }
        }
    }

    #[inline]
    pub(crate) fn next_sample(&mut self, ext_l: f64, ext_r: f64) -> (f64, f64) {
        if self.source == DspCarrierSource::ExternalSidechain {
            self.active_voice_count = 0;
            return (
                sanitize_f64(ext_l * self.level_linear),
                sanitize_f64(ext_r * self.level_linear),
            );
        }

        if self.source == DspCarrierSource::ChoirNoise {
            let nl = self.rng_l.next_f64_bipolar();
            let nr = self.rng_r.next_f64_bipolar();
            self.pink_l = sanitize_f64(self.pink_l * 0.85 + nl * 0.15);
            self.pink_r = sanitize_f64(self.pink_r * 0.85 + nr * 0.15);
            let env = self.update_noise_voice_env();
            let out_l = sanitize_f64((0.5 * nl + 0.8 * self.pink_l) * env * self.level_linear);
            let out_r = sanitize_f64((0.5 * nr + 0.8 * self.pink_r) * env * self.level_linear);
            return (out_l, out_r);
        }

        let mut sum_l = 0.0;
        let mut sum_r = 0.0;
        let mut active_count = 0u8;
        let octave_semis = f64::from(self.octave_shift) * 12.0;

        for voice in &mut self.voices {
            if !voice.active {
                continue;
            }
            let target = if voice.gate || voice.held_by_chord {
                voice.velocity
            } else {
                0.0
            };
            let coeff = if target > voice.env {
                self.attack_coeff
            } else {
                self.release_coeff
            };
            voice.env = sanitize_f64(voice.env + coeff * (target - voice.env));
            if !voice.gate && !voice.held_by_chord && voice.env < 1.0e-5 {
                voice.active = false;
                voice.env = 0.0;
                continue;
            }

            active_count = active_count.saturating_add(1);
            let base_note = f64::from(voice.midi_note) + octave_semis;
            let base_freq =
                (440.0 * ((base_note - 69.0) / 12.0).exp2()).clamp(20.0, self.sample_rate * 0.45);
            let dt = (base_freq / self.sample_rate).clamp(1.0e-6, 0.45);

            match self.source {
                DspCarrierSource::PolySaw => {
                    let s = polyblep_saw(voice.phase, dt) * voice.env;
                    voice.phase += dt;
                    if voice.phase >= 1.0 {
                        voice.phase -= 1.0;
                    }
                    sum_l += s;
                    sum_r += s;
                }
                DspCarrierSource::PolyPulsePwm => {
                    let s = polyblep_pulse(voice.phase, dt, self.pulse_width) * voice.env;
                    voice.phase += dt;
                    if voice.phase >= 1.0 {
                        voice.phase -= 1.0;
                    }
                    sum_l += s;
                    sum_r += s;
                }
                DspCarrierSource::SuperSaw => {
                    let mut vl = 0.0;
                    let mut vr = 0.0;
                    for (idx, ratio) in SUPER_SAW_DETUNE_RATIOS.iter().enumerate() {
                        let cents = ratio * self.detune_cents;
                        let freq_mult = (cents / 1_200.0).exp2();
                        let voice_dt = (dt * freq_mult).clamp(1.0e-6, 0.45);
                        let p = voice.super_phases[idx];
                        let s = polyblep_saw(p, voice_dt);
                        let mut next_p = p + voice_dt;
                        if next_p >= 1.0 {
                            next_p -= 1.0;
                        }
                        voice.super_phases[idx] = next_p;
                        let pan = ratio * self.stereo_spread;
                        let wl = (0.5 * (1.0 - pan)).sqrt();
                        let wr = (0.5 * (1.0 + pan)).sqrt();
                        vl += s * wl;
                        vr += s * wr;
                    }
                    let norm = voice.env / (SUPER_SAW_COUNT as f64).sqrt();
                    sum_l += vl * norm;
                    sum_r += vr * norm;
                }
                DspCarrierSource::ChoirNoise | DspCarrierSource::ExternalSidechain => {}
            }
        }

        self.active_voice_count = active_count;
        let voice_norm = 0.45;
        let out_l = sanitize_f64(sum_l * voice_norm * self.level_linear);
        let out_r = sanitize_f64(sum_r * voice_norm * self.level_linear);
        (out_l, out_r)
    }

    fn update_noise_voice_env(&mut self) -> f64 {
        let mut max_env = 0.0_f64;
        let mut active_count = 0u8;
        for voice in &mut self.voices {
            if !voice.active {
                continue;
            }
            let target = if voice.gate || voice.held_by_chord {
                voice.velocity
            } else {
                0.0
            };
            let coeff = if target > voice.env {
                self.attack_coeff
            } else {
                self.release_coeff
            };
            voice.env = sanitize_f64(voice.env + coeff * (target - voice.env));
            if !voice.gate && !voice.held_by_chord && voice.env < 1.0e-5 {
                voice.active = false;
                voice.env = 0.0;
            } else {
                active_count = active_count.saturating_add(1);
                if voice.env > max_env {
                    max_env = voice.env;
                }
            }
        }
        self.active_voice_count = active_count;
        if active_count > 0 { max_env } else { 0.35 }
    }

    pub(crate) fn active_voices(&self) -> u8 {
        self.active_voice_count
    }
}

#[inline]
fn poly_blep(t: f64, dt: f64) -> f64 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

#[inline]
fn polyblep_saw(phase: f64, dt: f64) -> f64 {
    let naive = 2.0 * phase - 1.0;
    naive - poly_blep(phase, dt)
}

#[inline]
fn polyblep_pulse(phase: f64, dt: f64, pw: f64) -> f64 {
    let mut value = if phase < pw { 1.0 } else { -1.0 };
    value += poly_blep(phase, dt);
    let mut shifted = phase + (1.0 - pw);
    if shifted >= 1.0 {
        shifted -= 1.0;
    }
    value -= poly_blep(shifted, dt);
    value * 0.75
}
