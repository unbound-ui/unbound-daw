use std::f64::consts::TAU;

use crate::audio_clip::DecodedAudioAsset;
use crate::nodes::NoteSource;
use crate::smoother::{ParamSmoother, flush_denormal};
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

use super::grain::{GrainPool, GrainSpawnSpec, GranularCloudSnapshot};
use super::params::{
    GranularBuiltinSource, GranularParams, GranularWindowKind, HASH_ATTACK_MS, HASH_DECAY_MS,
    HASH_DENSITY_HZ, HASH_FREEZE, HASH_GAIN, HASH_GRAIN_SIZE_MS, HASH_PITCH_SEMITONES,
    HASH_POSITION, HASH_RELEASE_MS, HASH_REVERSE_PROB, HASH_SCAN_SPEED, HASH_SPRAY_PAN,
    HASH_SPRAY_PITCH_CENTS, HASH_SPRAY_POS, HASH_STEREO_WIDTH, HASH_SUSTAIN, HASH_WINDOW_KIND,
};
use super::source::GranularSourceBuffer;
use super::window::density_compensation_gain;

pub const GRANULAR_MAX_VOICES: usize = 8;
pub const GRANULAR_RNG_SALT: u64 = 0x4752_414E_554C_4152;
pub const DEFAULT_GRANULAR_SEED: RenderSeed = RenderSeed::new(0x0007_2670_CAFE_BABE);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VoiceStage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
    HardFade,
}

#[derive(Debug, Clone, Copy)]
struct GranularVoice {
    stage: VoiceStage,
    pitch: u8,
    source: NoteSource,
    velocity_gain: f64,
    amp_env: f64,
    hard_fade_step: f64,
    scan_pos: f64,
    spawn_phase: f64,
    trigger_order: u64,
    release_order: u64,
}

impl GranularVoice {
    const fn idle() -> Self {
        Self {
            stage: VoiceStage::Idle,
            pitch: 60,
            source: NoteSource::Sequence,
            velocity_gain: 0.0,
            amp_env: 0.0,
            hard_fade_step: 0.0,
            scan_pos: 0.0,
            spawn_phase: 1.0,
            trigger_order: 0,
            release_order: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct StereoDcBlocker {
    r: f64,
    x1_l: f64,
    y1_l: f64,
    x1_r: f64,
    y1_r: f64,
}

impl StereoDcBlocker {
    fn new(sample_rate_hz: f64) -> Self {
        let coeff = (1.0 - (TAU * 10.0 / sample_rate_hz.max(8_000.0))).clamp(0.95, 0.999_8);
        Self {
            r: coeff,
            x1_l: 0.0,
            y1_l: 0.0,
            x1_r: 0.0,
            y1_r: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let out_l = flush_denormal(in_l - self.x1_l + self.r * self.y1_l);
        self.x1_l = in_l;
        self.y1_l = out_l;
        let out_r = flush_denormal(in_r - self.x1_r + self.r * self.y1_r);
        self.x1_r = in_r;
        self.y1_r = out_r;
        (out_l, out_r)
    }
}

#[derive(Debug, Clone)]
pub struct GranularSynth {
    params: GranularParams,
    sample_rate_hz: f64,
    source: GranularSourceBuffer,
    voices: [GranularVoice; GRANULAR_MAX_VOICES],
    pool: GrainPool,
    rng: DeterministicRng,
    seed: RenderSeed,
    trigger_counter: u64,
    release_counter: u64,
    density_smoother: ParamSmoother,
    grain_size_smoother: ParamSmoother,
    position_smoother: ParamSmoother,
    pitch_smoother: ParamSmoother,
    width_smoother: ParamSmoother,
    gain_smoother: ParamSmoother,
    dc_blocker: StereoDcBlocker,
    last_playhead_pos: f64,
}

impl GranularSynth {
    pub fn new(params: GranularParams, sample_rate_hz: f64, seed: RenderSeed) -> Self {
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz >= 8_000.0 {
            sample_rate_hz
        } else {
            48_000.0
        };
        let source =
            GranularSourceBuffer::from_builtin(GranularBuiltinSource::HarmonicPad, sr, 2.0);
        Self::with_source_buffer(params, sr, seed, source)
    }

    pub fn with_source_buffer(
        params: GranularParams,
        sample_rate_hz: f64,
        seed: RenderSeed,
        source: GranularSourceBuffer,
    ) -> Self {
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz >= 8_000.0 {
            sample_rate_hz
        } else {
            48_000.0
        };
        let clean = params.sanitized();
        Self {
            params: clean,
            sample_rate_hz: sr,
            source,
            voices: [GranularVoice::idle(); GRANULAR_MAX_VOICES],
            pool: GrainPool::new(),
            rng: DeterministicRng::derive(seed, GRANULAR_RNG_SALT),
            seed,
            trigger_counter: 0,
            release_counter: 0,
            density_smoother: ParamSmoother::new(clean.density_hz, 8.0, sr),
            grain_size_smoother: ParamSmoother::new(clean.grain_size_ms, 8.0, sr),
            position_smoother: ParamSmoother::new(clean.position, 10.0, sr),
            pitch_smoother: ParamSmoother::new(clean.pitch_semitones, 8.0, sr),
            width_smoother: ParamSmoother::new(clean.stereo_width, 10.0, sr),
            gain_smoother: ParamSmoother::new(clean.gain, 10.0, sr),
            dc_blocker: StereoDcBlocker::new(sr),
            last_playhead_pos: clean.position,
        }
    }

    pub fn with_decoded_asset(
        params: GranularParams,
        sample_rate_hz: f64,
        seed: RenderSeed,
        asset: &DecodedAudioAsset,
        root_pitch: u8,
    ) -> Self {
        let source = GranularSourceBuffer::from_decoded_asset(asset, root_pitch);
        Self::with_source_buffer(params, sample_rate_hz, seed, source)
    }

    pub fn with_builtin_waveform(
        params: GranularParams,
        sample_rate_hz: f64,
        seed: RenderSeed,
        builtin: GranularBuiltinSource,
        duration_secs: f64,
    ) -> Self {
        let source = GranularSourceBuffer::from_builtin(builtin, sample_rate_hz, duration_secs);
        Self::with_source_buffer(params, sample_rate_hz, seed, source)
    }

    pub fn set_source_buffer(&mut self, source: GranularSourceBuffer) {
        self.source = source;
        self.pool.clear();
    }

    pub const fn params(&self) -> &GranularParams {
        &self.params
    }

    pub const fn seed(&self) -> RenderSeed {
        self.seed
    }

    pub const fn source_buffer(&self) -> &GranularSourceBuffer {
        &self.source
    }

    pub fn set_window_kind(&mut self, kind: GranularWindowKind) {
        self.params.window_kind = kind;
    }

    pub fn set_freeze(&mut self, freeze: bool) {
        self.params.freeze = freeze;
    }

    pub fn set_bool_param_by_hash(&mut self, param_hash: u64, value: bool) -> bool {
        if param_hash == HASH_FREEZE {
            self.params.freeze = value;
            true
        } else {
            false
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_DENSITY_HZ => {
                let v = value.clamp(0.5, 200.0);
                self.params.density_hz = v;
                self.density_smoother.set_target(v);
                true
            }
            HASH_GRAIN_SIZE_MS => {
                let v = value.clamp(5.0, 1_000.0);
                self.params.grain_size_ms = v;
                self.grain_size_smoother.set_target(v);
                true
            }
            HASH_POSITION => {
                let v = value.clamp(0.0, 1.0);
                self.params.position = v;
                self.position_smoother.set_target(v);
                true
            }
            HASH_SCAN_SPEED => {
                self.params.scan_speed = value.clamp(-4.0, 4.0);
                true
            }
            HASH_PITCH_SEMITONES => {
                let v = value.clamp(-36.0, 36.0);
                self.params.pitch_semitones = v;
                self.pitch_smoother.set_target(v);
                true
            }
            HASH_SPRAY_POS => {
                self.params.spray_pos = value.clamp(0.0, 0.5);
                true
            }
            HASH_SPRAY_PITCH_CENTS => {
                self.params.spray_pitch_cents = value.clamp(0.0, 1_200.0);
                true
            }
            HASH_SPRAY_PAN => {
                self.params.spray_pan = value.clamp(0.0, 1.0);
                true
            }
            HASH_REVERSE_PROB => {
                self.params.reverse_prob = value.clamp(0.0, 1.0);
                true
            }
            HASH_FREEZE => {
                self.params.freeze = value >= 0.5;
                true
            }
            HASH_WINDOW_KIND => {
                let idx = (value.round().clamp(0.0, 3.0)) as usize;
                self.params.window_kind = GranularWindowKind::from_index(idx);
                true
            }
            HASH_ATTACK_MS => {
                self.params.attack_ms = value.clamp(1.0, 8_000.0);
                true
            }
            HASH_DECAY_MS => {
                self.params.decay_ms = value.clamp(5.0, 8_000.0);
                true
            }
            HASH_SUSTAIN => {
                self.params.sustain = value.clamp(0.0, 1.0);
                true
            }
            HASH_RELEASE_MS => {
                self.params.release_ms = value.clamp(5.0, 12_000.0);
                true
            }
            HASH_STEREO_WIDTH => {
                let v = value.clamp(0.0, 1.0);
                self.params.stereo_width = v;
                self.width_smoother.set_target(v);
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
        let slot = self.select_voice_slot();
        self.trigger_counter = self.trigger_counter.wrapping_add(1);
        let initial_pos = self.position_smoother.current().clamp(0.0, 1.0);
        self.voices[slot] = GranularVoice {
            stage: VoiceStage::Attack,
            pitch,
            source,
            velocity_gain: f64::from(velocity) / 127.0,
            amp_env: 0.0,
            hard_fade_step: 0.0,
            scan_pos: initial_pos,
            spawn_phase: 1.0,
            trigger_order: self.trigger_counter,
            release_order: 0,
        };
    }

    pub fn note_off(&mut self, pitch: u8, source: NoteSource) {
        for voice in &mut self.voices {
            if voice.pitch == pitch
                && voice.source == source
                && matches!(
                    voice.stage,
                    VoiceStage::Attack | VoiceStage::Decay | VoiceStage::Sustain
                )
            {
                self.release_counter = self.release_counter.wrapping_add(1);
                voice.stage = VoiceStage::Release;
                voice.release_order = self.release_counter;
            }
        }
    }

    pub fn release_sequence_notes(&mut self) {
        for voice in &mut self.voices {
            if voice.source == NoteSource::Sequence
                && matches!(
                    voice.stage,
                    VoiceStage::Attack | VoiceStage::Decay | VoiceStage::Sustain
                )
            {
                self.release_counter = self.release_counter.wrapping_add(1);
                voice.stage = VoiceStage::Release;
                voice.release_order = self.release_counter;
            }
        }
    }

    pub fn all_notes_off(&mut self) {
        for voice in &mut self.voices {
            if matches!(
                voice.stage,
                VoiceStage::Attack | VoiceStage::Decay | VoiceStage::Sustain
            ) {
                self.release_counter = self.release_counter.wrapping_add(1);
                voice.stage = VoiceStage::Release;
                voice.release_order = self.release_counter;
            }
        }
    }

    pub fn hard_fade(&mut self, fade_frames: usize) {
        let denom = fade_frames.max(1) as f64;
        for voice in &mut self.voices {
            if voice.stage != VoiceStage::Idle {
                voice.stage = VoiceStage::HardFade;
                voice.hard_fade_step = voice.amp_env / denom;
            }
        }
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices
            .iter()
            .filter(|v| v.stage != VoiceStage::Idle)
            .count()
    }

    pub fn active_grain_count(&self) -> usize {
        self.pool.active_count()
    }

    pub fn capture_grain_snapshot(&self) -> GranularCloudSnapshot {
        let mut snapshot = GranularCloudSnapshot::empty();
        self.fill_grain_snapshot(&mut snapshot);
        snapshot
    }

    pub fn fill_grain_snapshot(&self, out: &mut GranularCloudSnapshot) {
        self.pool.fill_snapshot(
            self.source.frame_count(),
            self.last_playhead_pos,
            self.params.freeze,
            out,
        );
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
        let src_len = self.source.frame_count();
        if src_len == 0 {
            return;
        }
        let src_len_f = src_len as f64;
        let src_rate_ratio = self.source.sample_rate_hz() / sr;
        let root_pitch_f = f64::from(self.source.root_pitch());

        let attack_step = 1.0 / ((self.params.attack_ms.max(1.0) * 0.001) * sr).max(1.0);
        let sustain = self.params.sustain.clamp(0.0, 1.0);
        let decay_step = (1.0 - sustain) / ((self.params.decay_ms.max(5.0) * 0.001) * sr).max(1.0);
        let release_step = 1.0 / ((self.params.release_ms.max(5.0) * 0.001) * sr).max(1.0);
        let scan_delta_per_sample = if self.params.freeze {
            0.0
        } else {
            (self.params.scan_speed * src_rate_ratio) / src_len_f
        };

        let mut voice_gains = [0.0_f64; GRANULAR_MAX_VOICES];

        for i in clamped_start..clamped_end {
            let density_hz = self.density_smoother.next().clamp(0.5, 200.0);
            let grain_size_ms = self.grain_size_smoother.next().clamp(5.0, 1_000.0);
            let target_pos = self.position_smoother.next().clamp(0.0, 1.0);
            let pitch_semitones = self.pitch_smoother.next().clamp(-36.0, 36.0);
            let stereo_width = self.width_smoother.next().clamp(0.0, 1.0);
            let master_gain = self.gain_smoother.next().clamp(0.0, 2.0);

            let comp_gain =
                density_compensation_gain(density_hz, grain_size_ms, self.params.window_kind);
            let spawn_inc = density_hz / sr;
            let grain_duration_frames =
                ((grain_size_ms * 0.001) * sr).round().clamp(16.0, sr) as usize;

            let mut any_voice = false;
            for (v_idx, voice) in self.voices.iter_mut().enumerate() {
                if voice.stage == VoiceStage::Idle {
                    voice_gains[v_idx] = 0.0;
                    continue;
                }
                any_voice = true;
                match voice.stage {
                    VoiceStage::Idle => {
                        voice_gains[v_idx] = 0.0;
                        continue;
                    }
                    VoiceStage::Attack => {
                        voice.amp_env += attack_step;
                        if voice.amp_env >= 1.0 {
                            voice.amp_env = 1.0;
                            voice.stage = VoiceStage::Decay;
                        }
                    }
                    VoiceStage::Decay => {
                        voice.amp_env -= decay_step;
                        if voice.amp_env <= sustain {
                            voice.amp_env = sustain;
                            voice.stage = VoiceStage::Sustain;
                        }
                    }
                    VoiceStage::Sustain => {}
                    VoiceStage::Release => {
                        voice.amp_env -= release_step;
                        if voice.amp_env <= 1e-6 {
                            voice.amp_env = 0.0;
                            voice.stage = VoiceStage::Idle;
                            voice_gains[v_idx] = 0.0;
                            continue;
                        }
                    }
                    VoiceStage::HardFade => {
                        voice.amp_env -= voice.hard_fade_step;
                        if voice.amp_env <= 1e-6 {
                            voice.amp_env = 0.0;
                            voice.stage = VoiceStage::Idle;
                            voice_gains[v_idx] = 0.0;
                            continue;
                        }
                    }
                }

                voice_gains[v_idx] = voice.amp_env * voice.velocity_gain;

                if !self.params.freeze {
                    if self.params.scan_speed.abs() <= 1e-9 {
                        voice.scan_pos = target_pos;
                    } else {
                        voice.scan_pos = (voice.scan_pos + scan_delta_per_sample).rem_euclid(1.0);
                    }
                }
                self.last_playhead_pos = voice.scan_pos;

                voice.spawn_phase += spawn_inc;
                if voice.spawn_phase >= 1.0 {
                    voice.spawn_phase -= voice.spawn_phase.floor();

                    let pos_jitter = self.rng.next_f64_bipolar() * self.params.spray_pos;
                    let pitch_jitter_cents =
                        self.rng.next_f64_bipolar() * self.params.spray_pitch_cents;
                    let pan_jitter = self.rng.next_f64_bipolar() * self.params.spray_pan;
                    let reversed = self.rng.next_f64_unit() < self.params.reverse_prob;

                    let norm_pos = (voice.scan_pos + pos_jitter).rem_euclid(1.0);
                    let total_semitones = (f64::from(voice.pitch) - root_pitch_f)
                        + pitch_semitones
                        + pitch_jitter_cents * 0.01;
                    let pitch_ratio = 2.0_f64.powf(total_semitones / 12.0);
                    let step_frames = (pitch_ratio * src_rate_ratio).clamp(0.0625, 16.0);

                    let start_pos_frames = if reversed {
                        let span = step_frames * (grain_duration_frames as f64);
                        (norm_pos * src_len_f + span).rem_euclid(src_len_f)
                    } else {
                        norm_pos * src_len_f
                    };

                    self.pool.spawn(GrainSpawnSpec {
                        voice_index: v_idx,
                        start_pos_frames,
                        step_frames,
                        duration_frames: grain_duration_frames,
                        pan: pan_jitter,
                        amplitude: comp_gain,
                        window_kind: self.params.window_kind,
                        reversed,
                    });
                }
            }

            if !any_voice && self.pool.active_count() == 0 {
                continue;
            }

            let (raw_l, raw_r) = self
                .pool
                .render_sample(&self.source, &voice_gains, stereo_width);
            let (dc_l, dc_r) = self
                .dc_blocker
                .process(raw_l * master_gain, raw_r * master_gain);
            out_l[i] = soft_limit_sample(dc_l);
            out_r[i] = soft_limit_sample(dc_r);
        }
    }

    pub fn render_offline(&mut self, total_frames: usize) -> (Vec<f32>, Vec<f32>) {
        let mut left = Vec::with_capacity(total_frames);
        let mut right = Vec::with_capacity(total_frames);
        let mut block_l = [0.0_f64; BLOCK_FRAMES];
        let mut block_r = [0.0_f64; BLOCK_FRAMES];
        let mut remaining = total_frames;
        while remaining > 0 {
            let n = remaining.min(BLOCK_FRAMES);
            self.render_range(&mut block_l, &mut block_r, 0, n);
            for i in 0..n {
                left.push(block_l[i] as f32);
                right.push(block_r[i] as f32);
            }
            remaining -= n;
        }
        (left, right)
    }

    fn select_voice_slot(&self) -> usize {
        if let Some((idx, _)) = self
            .voices
            .iter()
            .enumerate()
            .find(|(_, v)| v.stage == VoiceStage::Idle)
        {
            return idx;
        }
        if let Some((idx, _)) = self
            .voices
            .iter()
            .enumerate()
            .filter(|(_, v)| matches!(v.stage, VoiceStage::Release | VoiceStage::HardFade))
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
fn soft_limit_sample(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let abs_x = x.abs();
    let knee = 0.85;
    if abs_x <= knee {
        x
    } else {
        let excess = (abs_x - knee) / (1.0 - knee);
        x.signum() * (knee + (1.0 - knee) * excess.tanh()).min(1.0)
    }
}
