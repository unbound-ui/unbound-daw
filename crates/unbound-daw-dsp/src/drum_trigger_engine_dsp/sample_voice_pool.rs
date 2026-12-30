use super::multiband_detector::{
    DB_FLOOR, MAX_SAMPLE_RATE_HZ, MIN_SAMPLE_RATE_HZ, db_to_linear, linear_to_db, ms_to_coeff,
    sanitize_f32, sanitize_f64,
};
use crate::smoother::{ParamSmoother, flush_denormal};
use crate::{DeterministicRng, RenderSeed};
use std::f64::consts::FRAC_PI_2;

pub const MAX_TRIGGER_SLOTS: usize = 8;
pub const MAX_VELOCITY_LAYERS: usize = 16;
pub const MAX_RR_VARIATIONS: usize = 8;
pub const MAX_ACTIVE_VOICES: usize = 64;
pub const MAX_STEAL_TAILS: usize = 16;
pub const VOICE_STEAL_FADE_MS: f64 = 3.0;
pub const SLOT_SMOOTH_TAU_MS: f64 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerRoundRobinMode {
    Sequential,
    NoRepeatDeterministic,
    AlternatingLeftRight,
    WeightedCycle,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriggerSlotConfig {
    pub enabled: bool,
    pub gain_db: f64,
    pub pan: f64,
    pub polarity_inverted: bool,
    pub fine_delay_samples: f64,
    pub tune_semitones: f64,
    pub attack_ms: f64,
    pub decay_ms: f64,
    pub sustain_level: f64,
    pub release_ms: f64,
    pub mute: bool,
    pub solo: bool,
    pub rr_mode: TriggerRoundRobinMode,
}

impl Default for TriggerSlotConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            gain_db: 0.0,
            pan: 0.0,
            polarity_inverted: false,
            fine_delay_samples: 0.0,
            tune_semitones: 0.0,
            attack_ms: 0.0,
            decay_ms: 250.0,
            sustain_level: 1.0,
            release_ms: 80.0,
            mute: false,
            solo: false,
            rr_mode: TriggerRoundRobinMode::Sequential,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SampleBuffer {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
}

impl SampleBuffer {
    pub fn from_mono(samples: Vec<f32>) -> Self {
        let right = samples.clone();
        Self {
            left: samples,
            right,
        }
    }

    pub fn from_stereo(left: Vec<f32>, right: Vec<f32>) -> Self {
        let len = left.len().min(right.len());
        let mut l = left;
        let mut r = right;
        l.truncate(len);
        r.truncate(len);
        Self { left: l, right: r }
    }

    pub fn len(&self) -> usize {
        self.left.len().min(self.right.len())
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct VelocityLayerEntry {
    active: bool,
    min_velocity: u8,
    max_velocity: u8,
    rr_count: u8,
    sample_ids: [usize; MAX_RR_VARIATIONS],
}

impl VelocityLayerEntry {
    const fn empty() -> Self {
        Self {
            active: false,
            min_velocity: 1,
            max_velocity: 127,
            rr_count: 0,
            sample_ids: [usize::MAX; MAX_RR_VARIATIONS],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VoiceAdsrStage {
    Idle,
    Attack,
    Decay,
    Sustain,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct TriggerVoice {
    active: bool,
    slot_index: u8,
    velocity_layer_index: u8,
    rr_index: u8,
    sample_id: usize,
    read_pos: f64,
    pitch_ratio: f64,
    velocity_gain: f64,
    polarity_sign: f64,
    delay_countdown: u32,
    age_samples: u64,
    adsr_stage: VoiceAdsrStage,
    adsr_level: f64,
    attack_step: f64,
    decay_coeff: f64,
    sustain_level: f64,
}

impl TriggerVoice {
    const fn idle() -> Self {
        Self {
            active: false,
            slot_index: 0,
            velocity_layer_index: 0,
            rr_index: 0,
            sample_id: usize::MAX,
            read_pos: 0.0,
            pitch_ratio: 1.0,
            velocity_gain: 1.0,
            polarity_sign: 1.0,
            delay_countdown: 0,
            age_samples: 0,
            adsr_stage: VoiceAdsrStage::Idle,
            adsr_level: 0.0,
            attack_step: 1.0,
            decay_coeff: 0.0,
            sustain_level: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct StealFadeTail {
    active: bool,
    sample_id: usize,
    read_pos: f64,
    pitch_ratio: f64,
    gain_l: f64,
    gain_r: f64,
    fade_remaining: u32,
    fade_total: u32,
}

impl StealFadeTail {
    const fn idle() -> Self {
        Self {
            active: false,
            sample_id: usize::MAX,
            read_pos: 0.0,
            pitch_ratio: 1.0,
            gain_l: 0.0,
            gain_r: 0.0,
            fade_remaining: 0,
            fade_total: 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct SlotRuntime {
    config: TriggerSlotConfig,
    layers: [VelocityLayerEntry; MAX_VELOCITY_LAYERS],
    gain_smoother: ParamSmoother,
    pan_smoother: ParamSmoother,
    rr_counter: u64,
    last_rr_index: u8,
    has_last_rr: bool,
    active_velocity_layer: u8,
    active_rr_index: u8,
    level_env: f64,
}

#[inline]
pub fn hermite_interpolate(samples: &[f32], pos: f64) -> f64 {
    let len = samples.len();
    if len == 0 || !pos.is_finite() || pos < 0.0 {
        return 0.0;
    }
    let idx = pos.floor() as usize;
    if idx >= len {
        return 0.0;
    }
    let t = pos - (idx as f64);
    let y1 = sanitize_f32(samples[idx]);
    let y0 = if idx > 0 {
        sanitize_f32(samples[idx - 1])
    } else {
        y1
    };
    let y2 = if idx + 1 < len {
        sanitize_f32(samples[idx + 1])
    } else {
        0.0
    };
    let y3 = if idx + 2 < len {
        sanitize_f32(samples[idx + 2])
    } else {
        0.0
    };

    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    flush_denormal(((c3 * t + c2) * t + c1) * t + c0)
}

#[derive(Debug, Clone)]
pub struct SampleVoicePool {
    sample_rate_hz: f64,
    slots: [SlotRuntime; MAX_TRIGGER_SLOTS],
    samples: Vec<SampleBuffer>,
    voices: [TriggerVoice; MAX_ACTIVE_VOICES],
    steal_tails: [StealFadeTail; MAX_STEAL_TAILS],
    steal_tail_cursor: usize,
    steal_fade_samples: u32,
    rng: DeterministicRng,
    seed: RenderSeed,
    level_release_coeff: f64,
    total_steals: u64,
}

impl SampleVoicePool {
    pub fn new(sample_rate_hz: f64, seed: RenderSeed) -> Self {
        let sr = sanitize_f64(sample_rate_hz).clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let default_cfg = TriggerSlotConfig::default();
        let make_slot = || SlotRuntime {
            config: default_cfg,
            layers: [VelocityLayerEntry::empty(); MAX_VELOCITY_LAYERS],
            gain_smoother: ParamSmoother::new(1.0, SLOT_SMOOTH_TAU_MS, sr),
            pan_smoother: ParamSmoother::new(0.0, SLOT_SMOOTH_TAU_MS, sr),
            rr_counter: 0,
            last_rr_index: 0,
            has_last_rr: false,
            active_velocity_layer: 0,
            active_rr_index: 0,
            level_env: 0.0,
        };
        let steal_fade_samples = ((VOICE_STEAL_FADE_MS * 0.001 * sr).round() as u32).max(1);
        Self {
            sample_rate_hz: sr,
            slots: [
                make_slot(),
                make_slot(),
                make_slot(),
                make_slot(),
                make_slot(),
                make_slot(),
                make_slot(),
                make_slot(),
            ],
            samples: Vec::new(),
            voices: [TriggerVoice::idle(); MAX_ACTIVE_VOICES],
            steal_tails: [StealFadeTail::idle(); MAX_STEAL_TAILS],
            steal_tail_cursor: 0,
            steal_fade_samples,
            rng: DeterministicRng::from_seed(seed),
            seed,
            level_release_coeff: ms_to_coeff(45.0, sr),
            total_steals: 0,
        }
    }

    pub fn reset(&mut self) {
        self.voices = [TriggerVoice::idle(); MAX_ACTIVE_VOICES];
        self.steal_tails = [StealFadeTail::idle(); MAX_STEAL_TAILS];
        self.steal_tail_cursor = 0;
        self.rng = DeterministicRng::from_seed(self.seed);
        self.total_steals = 0;
        for slot in &mut self.slots {
            slot.rr_counter = 0;
            slot.last_rr_index = 0;
            slot.has_last_rr = false;
            slot.active_velocity_layer = 0;
            slot.active_rr_index = 0;
            slot.level_env = 0.0;
            let gain = db_to_linear(slot.config.gain_db);
            let pan = sanitize_f64(slot.config.pan).clamp(-1.0, 1.0);
            slot.gain_smoother.reset(gain);
            slot.pan_smoother.reset(pan);
        }
    }

    pub fn set_slot_config(&mut self, slot_index: usize, config: TriggerSlotConfig) -> bool {
        if slot_index >= MAX_TRIGGER_SLOTS {
            return false;
        }
        let slot = &mut self.slots[slot_index];
        slot.config = config;
        slot.gain_smoother
            .set_target(db_to_linear(config.gain_db.clamp(-60.0, 12.0)));
        slot.pan_smoother
            .set_target(sanitize_f64(config.pan).clamp(-1.0, 1.0));
        true
    }

    pub fn slot_config(&self, slot_index: usize) -> Option<TriggerSlotConfig> {
        self.slots.get(slot_index).map(|s| s.config)
    }

    pub fn configure_velocity_layer(
        &mut self,
        slot_index: usize,
        layer_index: usize,
        min_velocity: u8,
        max_velocity: u8,
    ) -> bool {
        if slot_index >= MAX_TRIGGER_SLOTS
            || layer_index >= MAX_VELOCITY_LAYERS
            || min_velocity == 0
            || max_velocity > 127
            || min_velocity > max_velocity
        {
            return false;
        }
        let layer = &mut self.slots[slot_index].layers[layer_index];
        layer.active = true;
        layer.min_velocity = min_velocity;
        layer.max_velocity = max_velocity;
        true
    }

    pub fn load_slot_sample(
        &mut self,
        slot_index: usize,
        layer_index: usize,
        rr_index: usize,
        buffer: SampleBuffer,
    ) -> Option<usize> {
        if slot_index >= MAX_TRIGGER_SLOTS
            || layer_index >= MAX_VELOCITY_LAYERS
            || rr_index >= MAX_RR_VARIATIONS
            || buffer.is_empty()
        {
            return None;
        }
        let sample_id = self.samples.len();
        self.samples.push(buffer);
        let slot = &mut self.slots[slot_index];
        let layer = &mut slot.layers[layer_index];
        if !layer.active {
            layer.active = true;
            layer.min_velocity = 1;
            layer.max_velocity = 127;
        }
        layer.sample_ids[rr_index] = sample_id;
        let needed_count = (rr_index + 1) as u8;
        if needed_count > layer.rr_count {
            layer.rr_count = needed_count;
        }
        Some(sample_id)
    }

    pub fn primary_attack_slice(&self) -> &[f32] {
        for slot in &self.slots {
            if !slot.config.enabled || slot.config.mute {
                continue;
            }
            for layer in &slot.layers {
                if !layer.active || layer.rr_count == 0 {
                    continue;
                }
                let sid = layer.sample_ids[0];
                if let Some(buf) = self.samples.get(sid)
                    && !buf.left.is_empty()
                {
                    return &buf.left;
                }
            }
        }
        &[]
    }

    pub fn trigger_hit(
        &mut self,
        velocity: u8,
        dynamics_preserve: f64,
        phase_advance_samples: f64,
    ) {
        let vel = velocity.clamp(1, 127);
        let any_solo = self
            .slots
            .iter()
            .any(|s| s.config.enabled && s.config.solo && !s.config.mute);

        let vel_norm = (f64::from(vel) / 127.0).clamp(0.0, 1.0);
        let dyn_p = sanitize_f64(dynamics_preserve).clamp(0.0, 1.0);
        let velocity_gain = (1.0 - dyn_p) + dyn_p * vel_norm;

        for slot_idx in 0..MAX_TRIGGER_SLOTS {
            let cfg = self.slots[slot_idx].config;
            if !cfg.enabled || cfg.mute {
                continue;
            }
            if any_solo && !cfg.solo {
                continue;
            }

            let Some((layer_idx, rr_idx, sample_id)) = self.select_sample_for_slot(slot_idx, vel)
            else {
                continue;
            };

            self.slots[slot_idx].active_velocity_layer = layer_idx as u8;
            self.slots[slot_idx].active_rr_index = rr_idx as u8;

            let voice_idx = self.acquire_voice_slot();
            let tune = sanitize_f64(cfg.tune_semitones).clamp(-24.0, 24.0);
            let pitch_ratio = 2.0_f64.powf(tune / 12.0);
            let polarity_sign = if cfg.polarity_inverted { -1.0 } else { 1.0 };

            let fine_delay = sanitize_f64(cfg.fine_delay_samples).clamp(-256.0, 256.0);
            let net_offset = fine_delay - sanitize_f64(phase_advance_samples).max(0.0);
            let (delay_countdown, initial_read_pos) = if net_offset >= 0.0 {
                (net_offset.floor() as u32, 0.0)
            } else {
                (0, (-net_offset).max(0.0))
            };

            let attack_ms = sanitize_f64(cfg.attack_ms).clamp(0.0, 500.0);
            let (adsr_stage, adsr_level, attack_step) = if attack_ms <= 0.05 {
                (VoiceAdsrStage::Decay, 1.0, 1.0)
            } else {
                let attack_samples = (attack_ms * 0.001 * self.sample_rate_hz).max(1.0);
                (VoiceAdsrStage::Attack, 0.0, 1.0 / attack_samples)
            };
            let decay_coeff = ms_to_coeff(cfg.decay_ms.clamp(1.0, 5_000.0), self.sample_rate_hz);
            let sustain_level = sanitize_f64(cfg.sustain_level).clamp(0.0, 1.0);

            self.voices[voice_idx] = TriggerVoice {
                active: true,
                slot_index: slot_idx as u8,
                velocity_layer_index: layer_idx as u8,
                rr_index: rr_idx as u8,
                sample_id,
                read_pos: initial_read_pos,
                pitch_ratio,
                velocity_gain,
                polarity_sign,
                delay_countdown,
                age_samples: 0,
                adsr_stage,
                adsr_level,
                attack_step,
                decay_coeff,
                sustain_level,
            };
        }
    }

    fn select_sample_for_slot(
        &mut self,
        slot_index: usize,
        velocity: u8,
    ) -> Option<(usize, usize, usize)> {
        let slot = &mut self.slots[slot_index];
        let mut chosen_layer: Option<usize> = None;
        for (idx, layer) in slot.layers.iter().enumerate() {
            if layer.active
                && layer.rr_count > 0
                && velocity >= layer.min_velocity
                && velocity <= layer.max_velocity
            {
                chosen_layer = Some(idx);
                break;
            }
        }
        if chosen_layer.is_none() {
            for (idx, layer) in slot.layers.iter().enumerate() {
                if layer.active && layer.rr_count > 0 {
                    chosen_layer = Some(idx);
                    break;
                }
            }
        }
        let layer_idx = chosen_layer?;
        let layer = &slot.layers[layer_idx];
        let rr_count = (layer.rr_count as usize).min(MAX_RR_VARIATIONS);
        if rr_count == 0 {
            return None;
        }

        let rr_idx = if rr_count == 1 {
            0
        } else {
            match slot.config.rr_mode {
                TriggerRoundRobinMode::Sequential => (slot.rr_counter as usize) % rr_count,
                TriggerRoundRobinMode::NoRepeatDeterministic => {
                    let candidate = (self.rng.next_u64() as usize) % rr_count;
                    if slot.has_last_rr && candidate == (slot.last_rr_index as usize) {
                        (candidate + 1) % rr_count
                    } else {
                        candidate
                    }
                }
                TriggerRoundRobinMode::AlternatingLeftRight => {
                    let step = slot.rr_counter as usize;
                    let half = (rr_count / 2).max(1);
                    if step.is_multiple_of(2) {
                        (step / 2) % half
                    } else {
                        let right_span = (rr_count - half).max(1);
                        half + ((step / 2) % right_span)
                    }
                }
                TriggerRoundRobinMode::WeightedCycle => {
                    let r = self.rng.next_f64_unit();
                    if r < 0.45 {
                        0
                    } else {
                        1 + ((slot.rr_counter as usize) % (rr_count - 1))
                    }
                }
            }
        };

        slot.rr_counter = slot.rr_counter.saturating_add(1);
        slot.last_rr_index = rr_idx as u8;
        slot.has_last_rr = true;

        let sample_id = layer.sample_ids[rr_idx];
        if sample_id < self.samples.len() {
            Some((layer_idx, rr_idx, sample_id))
        } else {
            let fallback = layer.sample_ids[0];
            if fallback < self.samples.len() {
                Some((layer_idx, 0, fallback))
            } else {
                None
            }
        }
    }

    fn acquire_voice_slot(&mut self) -> usize {
        for (idx, voice) in self.voices.iter().enumerate() {
            if !voice.active {
                return idx;
            }
        }

        let mut oldest_idx = 0;
        let mut oldest_age = 0_u64;
        for (idx, voice) in self.voices.iter().enumerate() {
            if voice.age_samples >= oldest_age {
                oldest_age = voice.age_samples;
                oldest_idx = idx;
            }
        }

        let stolen = self.voices[oldest_idx];
        let slot_idx = (stolen.slot_index as usize).min(MAX_TRIGGER_SLOTS - 1);
        let slot_gain = self.slots[slot_idx].gain_smoother.current();
        let slot_pan = self.slots[slot_idx].pan_smoother.current();
        let (pan_l, pan_r) = pan_gains(slot_pan);
        let total_gain =
            stolen.velocity_gain * stolen.polarity_sign * stolen.adsr_level * slot_gain;

        let tail_idx = self.steal_tail_cursor % MAX_STEAL_TAILS;
        self.steal_tail_cursor = (tail_idx + 1) % MAX_STEAL_TAILS;
        self.steal_tails[tail_idx] = StealFadeTail {
            active: true,
            sample_id: stolen.sample_id,
            read_pos: stolen.read_pos,
            pitch_ratio: stolen.pitch_ratio,
            gain_l: total_gain * pan_l,
            gain_r: total_gain * pan_r,
            fade_remaining: self.steal_fade_samples,
            fade_total: self.steal_fade_samples,
        };
        self.total_steals = self.total_steals.saturating_add(1);
        oldest_idx
    }

    #[inline]
    pub fn process_sample(&mut self) -> (f64, f64) {
        let mut slot_gains = [0.0_f64; MAX_TRIGGER_SLOTS];
        let mut slot_pan_l = [0.0_f64; MAX_TRIGGER_SLOTS];
        let mut slot_pan_r = [0.0_f64; MAX_TRIGGER_SLOTS];
        let mut slot_peaks = [0.0_f64; MAX_TRIGGER_SLOTS];

        for i in 0..MAX_TRIGGER_SLOTS {
            let g = self.slots[i].gain_smoother.next();
            let p = self.slots[i].pan_smoother.next();
            let (pl, pr) = pan_gains(p);
            slot_gains[i] = g;
            slot_pan_l[i] = pl;
            slot_pan_r[i] = pr;
        }

        let mut out_l = 0.0_f64;
        let mut out_r = 0.0_f64;

        for voice in &mut self.voices {
            if !voice.active {
                continue;
            }
            voice.age_samples = voice.age_samples.saturating_add(1);
            if voice.delay_countdown > 0 {
                voice.delay_countdown -= 1;
                continue;
            }
            let Some(buf) = self.samples.get(voice.sample_id) else {
                voice.active = false;
                continue;
            };
            let len = buf.len();
            if voice.read_pos >= (len as f64) {
                voice.active = false;
                continue;
            }

            let env = step_voice_adsr(voice);
            let s_l = hermite_interpolate(&buf.left, voice.read_pos);
            let s_r = hermite_interpolate(&buf.right, voice.read_pos);
            voice.read_pos += voice.pitch_ratio;

            let si = (voice.slot_index as usize).min(MAX_TRIGGER_SLOTS - 1);
            let g = voice.velocity_gain * voice.polarity_sign * env * slot_gains[si];
            let vl = flush_denormal(s_l * g * slot_pan_l[si]);
            let vr = flush_denormal(s_r * g * slot_pan_r[si]);

            out_l += vl;
            out_r += vr;

            let peak = vl.abs().max(vr.abs());
            if peak > slot_peaks[si] {
                slot_peaks[si] = peak;
            }
        }

        for tail in &mut self.steal_tails {
            if !tail.active {
                continue;
            }
            if tail.fade_remaining == 0 {
                tail.active = false;
                continue;
            }
            let Some(buf) = self.samples.get(tail.sample_id) else {
                tail.active = false;
                continue;
            };
            if tail.read_pos >= (buf.len() as f64) {
                tail.active = false;
                continue;
            }
            let fade = (f64::from(tail.fade_remaining)) / (f64::from(tail.fade_total.max(1)));
            let s_l = hermite_interpolate(&buf.left, tail.read_pos);
            let s_r = hermite_interpolate(&buf.right, tail.read_pos);
            tail.read_pos += tail.pitch_ratio;
            tail.fade_remaining -= 1;
            out_l += flush_denormal(s_l * tail.gain_l * fade);
            out_r += flush_denormal(s_r * tail.gain_r * fade);
        }

        for (i, peak) in slot_peaks.iter().enumerate() {
            let prev = self.slots[i].level_env;
            let next = if *peak > prev {
                *peak
            } else {
                flush_denormal(prev + self.level_release_coeff * (*peak - prev))
            };
            self.slots[i].level_env = next;
        }

        (flush_denormal(out_l), flush_denormal(out_r))
    }

    pub fn active_voice_count(&self) -> u8 {
        self.voices.iter().filter(|v| v.active).count() as u8
    }

    pub const fn total_steals(&self) -> u64 {
        self.total_steals
    }

    pub fn slot_levels_db(&self) -> [f32; MAX_TRIGGER_SLOTS] {
        let mut levels = [DB_FLOOR as f32; MAX_TRIGGER_SLOTS];
        for (i, slot) in self.slots.iter().enumerate() {
            levels[i] = linear_to_db(slot.level_env) as f32;
        }
        levels
    }

    pub fn slot_active_velocity_layers(&self) -> [u8; MAX_TRIGGER_SLOTS] {
        let mut out = [0; MAX_TRIGGER_SLOTS];
        for (i, slot) in self.slots.iter().enumerate() {
            out[i] = slot.active_velocity_layer;
        }
        out
    }

    pub fn slot_active_rr_indices(&self) -> [u8; MAX_TRIGGER_SLOTS] {
        let mut out = [0; MAX_TRIGGER_SLOTS];
        for (i, slot) in self.slots.iter().enumerate() {
            out[i] = slot.active_rr_index;
        }
        out
    }
}

#[inline]
fn step_voice_adsr(voice: &mut TriggerVoice) -> f64 {
    match voice.adsr_stage {
        VoiceAdsrStage::Idle => 0.0,
        VoiceAdsrStage::Attack => {
            voice.adsr_level += voice.attack_step;
            if voice.adsr_level >= 1.0 {
                voice.adsr_level = 1.0;
                voice.adsr_stage = VoiceAdsrStage::Decay;
            }
            voice.adsr_level
        }
        VoiceAdsrStage::Decay => {
            voice.adsr_level = flush_denormal(
                voice.adsr_level + voice.decay_coeff * (voice.sustain_level - voice.adsr_level),
            );
            if (voice.adsr_level - voice.sustain_level).abs() <= 1e-5 {
                voice.adsr_level = voice.sustain_level;
                voice.adsr_stage = VoiceAdsrStage::Sustain;
            }
            voice.adsr_level
        }
        VoiceAdsrStage::Sustain => voice.sustain_level,
    }
}

#[inline]
fn pan_gains(pan: f64) -> (f64, f64) {
    let p = sanitize_f64(pan).clamp(-1.0, 1.0);
    let angle = (p + 1.0) * 0.5 * FRAC_PI_2;
    (angle.cos(), angle.sin())
}
