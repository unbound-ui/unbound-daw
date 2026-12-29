use std::f64::consts::TAU;

use crate::DeterministicRng;

pub const MOD_MATRIX_SLOTS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdsrStage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
    HardFade,
}

#[derive(Debug, Clone, Copy)]
pub struct AdsrSettings {
    pub attack_ms: f64,
    pub decay_ms: f64,
    pub sustain: f64,
    pub release_ms: f64,
}

impl AdsrSettings {
    pub const fn new(attack_ms: f64, decay_ms: f64, sustain: f64, release_ms: f64) -> Self {
        Self {
            attack_ms,
            decay_ms,
            sustain,
            release_ms,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AdsrState {
    stage: AdsrStage,
    level: f64,
    hard_fade_step: f64,
}

impl AdsrState {
    pub const fn idle() -> Self {
        Self {
            stage: AdsrStage::Idle,
            level: 0.0,
            hard_fade_step: 0.0,
        }
    }

    pub const fn stage(&self) -> AdsrStage {
        self.stage
    }

    pub const fn level(&self) -> f64 {
        self.level
    }

    pub fn trigger(&mut self) {
        self.stage = AdsrStage::Attack;
        self.level = 0.0;
        self.hard_fade_step = 0.0;
    }

    pub fn release(&mut self) {
        if matches!(
            self.stage,
            AdsrStage::Attack | AdsrStage::Decay | AdsrStage::Sustain
        ) {
            self.stage = AdsrStage::Release;
        }
    }

    pub fn hard_fade(&mut self, fade_frames: usize) {
        if self.stage != AdsrStage::Idle {
            self.stage = AdsrStage::HardFade;
            self.hard_fade_step = self.level / (fade_frames.max(1) as f64);
        }
    }

    #[inline]
    pub fn next(&mut self, settings: AdsrSettings, sample_rate_hz: f64) -> f64 {
        let sr = sample_rate_hz.max(8_000.0);
        let sustain = settings.sustain.clamp(0.0, 1.0);
        match self.stage {
            AdsrStage::Idle => 0.0,
            AdsrStage::Attack => {
                let step = 1.0 / (settings.attack_ms.max(0.5) * 0.001 * sr).max(1.0);
                self.level += step;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = AdsrStage::Decay;
                }
                self.level
            }
            AdsrStage::Decay => {
                let step = (1.0 - sustain) / (settings.decay_ms.max(2.0) * 0.001 * sr).max(1.0);
                self.level -= step.max(1e-7);
                if self.level <= sustain {
                    self.level = sustain;
                    self.stage = AdsrStage::Sustain;
                }
                self.level
            }
            AdsrStage::Sustain => {
                self.level = sustain;
                self.level
            }
            AdsrStage::Release => {
                let step = 1.0 / (settings.release_ms.max(2.0) * 0.001 * sr).max(1.0);
                self.level -= step;
                if self.level <= 1e-6 {
                    self.level = 0.0;
                    self.stage = AdsrStage::Idle;
                }
                self.level
            }
            AdsrStage::HardFade => {
                self.level -= self.hard_fade_step.max(1e-6);
                if self.level <= 1e-6 {
                    self.level = 0.0;
                    self.stage = AdsrStage::Idle;
                }
                self.level
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    Saw,
    Square,
    SampleHold,
}

impl LfoWaveform {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sine => "sine",
            Self::Triangle => "triangle",
            Self::Saw => "saw",
            Self::Square => "square",
            Self::SampleHold => "sample_hold",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "sine" => Some(Self::Sine),
            "triangle" => Some(Self::Triangle),
            "saw" => Some(Self::Saw),
            "square" => Some(Self::Square),
            "sample_hold" => Some(Self::SampleHold),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LfoSettings {
    pub waveform: LfoWaveform,
    pub rate_hz: f64,
    pub phase_offset: f64,
}

impl LfoSettings {
    pub const fn new(waveform: LfoWaveform, rate_hz: f64, phase_offset: f64) -> Self {
        Self {
            waveform,
            rate_hz,
            phase_offset,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LfoState {
    phase: f64,
    held_value: f64,
}

impl LfoState {
    pub const fn new(initial_phase: f64) -> Self {
        Self {
            phase: initial_phase,
            held_value: 0.0,
        }
    }

    pub fn reset(&mut self, initial_phase: f64, rng: &mut DeterministicRng) {
        self.phase = initial_phase.rem_euclid(1.0);
        self.held_value = rng.next_f64_bipolar();
    }

    #[inline]
    pub fn next(
        &mut self,
        settings: LfoSettings,
        sample_rate_hz: f64,
        rng: &mut DeterministicRng,
    ) -> f64 {
        let sr = sample_rate_hz.max(8_000.0);
        let inc = settings.rate_hz.clamp(0.05, 40.0) / sr;
        let next_phase = self.phase + inc;
        if next_phase >= 1.0 {
            self.phase = next_phase.rem_euclid(1.0);
            self.held_value = rng.next_f64_bipolar();
        } else {
            self.phase = next_phase;
        }
        let p = (self.phase + settings.phase_offset).rem_euclid(1.0);
        match settings.waveform {
            LfoWaveform::Sine => (TAU * p).sin(),
            LfoWaveform::Triangle => 1.0 - 4.0 * (p - 0.5).abs(),
            LfoWaveform::Saw => 2.0 * p - 1.0,
            LfoWaveform::Square => {
                if p < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            LfoWaveform::SampleHold => self.held_value,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModSource {
    None,
    Env1,
    Env2,
    Env3,
    Lfo1,
    Lfo2,
    Lfo3,
    Velocity,
    KeyTrack,
}

impl ModSource {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Env1 => "env1",
            Self::Env2 => "env2",
            Self::Env3 => "env3",
            Self::Lfo1 => "lfo1",
            Self::Lfo2 => "lfo2",
            Self::Lfo3 => "lfo3",
            Self::Velocity => "velocity",
            Self::KeyTrack => "key_track",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "none" => Some(Self::None),
            "env1" => Some(Self::Env1),
            "env2" => Some(Self::Env2),
            "env3" => Some(Self::Env3),
            "lfo1" => Some(Self::Lfo1),
            "lfo2" => Some(Self::Lfo2),
            "lfo3" => Some(Self::Lfo3),
            "velocity" => Some(Self::Velocity),
            "key_track" => Some(Self::KeyTrack),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModTarget {
    None,
    OscAMorph,
    OscBMorph,
    OscAWarp,
    OscBWarp,
    OscPitch,
    FmAmount,
    Filter1Cutoff,
    Filter1Resonance,
    Filter2Cutoff,
    Filter2Resonance,
    OscMix,
    AmpGain,
}

impl ModTarget {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::OscAMorph => "osc_a_morph",
            Self::OscBMorph => "osc_b_morph",
            Self::OscAWarp => "osc_a_warp",
            Self::OscBWarp => "osc_b_warp",
            Self::OscPitch => "osc_pitch",
            Self::FmAmount => "fm_amount",
            Self::Filter1Cutoff => "filter1_cutoff",
            Self::Filter1Resonance => "filter1_resonance",
            Self::Filter2Cutoff => "filter2_cutoff",
            Self::Filter2Resonance => "filter2_resonance",
            Self::OscMix => "osc_mix",
            Self::AmpGain => "amp_gain",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "none" => Some(Self::None),
            "osc_a_morph" => Some(Self::OscAMorph),
            "osc_b_morph" => Some(Self::OscBMorph),
            "osc_a_warp" => Some(Self::OscAWarp),
            "osc_b_warp" => Some(Self::OscBWarp),
            "osc_pitch" => Some(Self::OscPitch),
            "fm_amount" => Some(Self::FmAmount),
            "filter1_cutoff" => Some(Self::Filter1Cutoff),
            "filter1_resonance" => Some(Self::Filter1Resonance),
            "filter2_cutoff" => Some(Self::Filter2Cutoff),
            "filter2_resonance" => Some(Self::Filter2Resonance),
            "osc_mix" => Some(Self::OscMix),
            "amp_gain" => Some(Self::AmpGain),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModSlot {
    pub source: ModSource,
    pub target: ModTarget,
    pub amount: f64,
}

impl ModSlot {
    pub const fn empty() -> Self {
        Self {
            source: ModSource::None,
            target: ModTarget::None,
            amount: 0.0,
        }
    }

    pub const fn new(source: ModSource, target: ModTarget, amount: f64) -> Self {
        Self {
            source,
            target,
            amount,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ModSourceFrame {
    pub env1: f64,
    pub env2: f64,
    pub env3: f64,
    pub lfo1: f64,
    pub lfo2: f64,
    pub lfo3: f64,
    pub velocity: f64,
    pub key_track: f64,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ModTargetOffsets {
    pub osc_a_morph: f64,
    pub osc_b_morph: f64,
    pub osc_a_warp: f64,
    pub osc_b_warp: f64,
    pub osc_pitch_semitones: f64,
    pub fm_amount: f64,
    pub filter1_cutoff_octaves: f64,
    pub filter1_resonance: f64,
    pub filter2_cutoff_octaves: f64,
    pub filter2_resonance: f64,
    pub osc_mix: f64,
    pub amp_gain: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModMatrix {
    pub slots: [ModSlot; MOD_MATRIX_SLOTS],
}

impl Default for ModMatrix {
    fn default() -> Self {
        let mut slots = [ModSlot::empty(); MOD_MATRIX_SLOTS];
        slots[0] = ModSlot::new(ModSource::Env2, ModTarget::Filter1Cutoff, 0.35);
        slots[1] = ModSlot::new(ModSource::Lfo1, ModTarget::OscAMorph, 0.15);
        Self { slots }
    }
}

impl ModMatrix {
    #[inline]
    pub fn evaluate(&self, sources: ModSourceFrame) -> ModTargetOffsets {
        let mut out = ModTargetOffsets::default();
        for slot in &self.slots {
            if slot.source == ModSource::None
                || slot.target == ModTarget::None
                || slot.amount.abs() <= 1e-9
            {
                continue;
            }
            let src_val = match slot.source {
                ModSource::None => 0.0,
                ModSource::Env1 => sources.env1,
                ModSource::Env2 => sources.env2,
                ModSource::Env3 => sources.env3,
                ModSource::Lfo1 => sources.lfo1,
                ModSource::Lfo2 => sources.lfo2,
                ModSource::Lfo3 => sources.lfo3,
                ModSource::Velocity => sources.velocity,
                ModSource::KeyTrack => sources.key_track,
            };
            let delta = src_val * slot.amount.clamp(-1.0, 1.0);
            match slot.target {
                ModTarget::None => {}
                ModTarget::OscAMorph => out.osc_a_morph += delta,
                ModTarget::OscBMorph => out.osc_b_morph += delta,
                ModTarget::OscAWarp => out.osc_a_warp += delta,
                ModTarget::OscBWarp => out.osc_b_warp += delta,
                ModTarget::OscPitch => out.osc_pitch_semitones += delta * 12.0,
                ModTarget::FmAmount => out.fm_amount += delta,
                ModTarget::Filter1Cutoff => out.filter1_cutoff_octaves += delta * 4.0,
                ModTarget::Filter1Resonance => out.filter1_resonance += delta * 4.0,
                ModTarget::Filter2Cutoff => out.filter2_cutoff_octaves += delta * 4.0,
                ModTarget::Filter2Resonance => out.filter2_resonance += delta * 4.0,
                ModTarget::OscMix => out.osc_mix += delta,
                ModTarget::AmpGain => out.amp_gain += delta * 0.5,
            }
        }
        out
    }
}
