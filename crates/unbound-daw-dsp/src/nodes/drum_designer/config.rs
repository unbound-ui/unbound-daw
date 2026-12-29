use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::audio_clip::DecodedAudioAsset;

pub const NODE_KIND_DRUM_DESIGNER: &str = "drum.designer";
pub const DRUM_DESIGNER_PAD_COUNT: usize = 16;
pub const DRUM_DESIGNER_MAX_LAYERS_PER_PAD: usize = 4;
pub const DRUM_DESIGNER_MAX_VOICES: usize = 32;
pub const DRUM_DESIGNER_MAX_CHOKE_GROUPS: usize = 8;
pub const DRUM_DESIGNER_DEFAULT_BASE_NOTE: u8 = 36;
pub const MIN_DRUM_CHOKE_FADE_MS: f64 = 2.0;
pub const MAX_DRUM_CHOKE_FADE_MS: f64 = 50.0;
pub const MIN_PAD_FILTER_CUTOFF_HZ: f64 = 20.0;
pub const MAX_PAD_FILTER_CUTOFF_HZ: f64 = 20_000.0;
pub const MIN_PAD_FILTER_Q: f64 = 0.5;
pub const MAX_PAD_FILTER_Q: f64 = 12.0;
pub const MIN_PITCH_ENV_ST: f64 = -48.0;
pub const MAX_PITCH_ENV_ST: f64 = 48.0;
pub const MIN_PITCH_ENV_DECAY_MS: f64 = 2.0;
pub const MAX_PITCH_ENV_DECAY_MS: f64 = 500.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DrumChokeGroupId(u8);

impl DrumChokeGroupId {
    pub const fn new(index: u8) -> Option<Self> {
        if (index as usize) < DRUM_DESIGNER_MAX_CHOKE_GROUPS {
            Some(Self(index))
        } else {
            None
        }
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrumRoundRobinMode {
    Sequential,
    DeterministicRandom,
    NoRepeat,
}

impl DrumRoundRobinMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sequential => "sequential",
            Self::DeterministicRandom => "deterministic_random",
            Self::NoRepeat => "no_repeat",
        }
    }

    pub fn from_str_name(name: &str) -> Option<Self> {
        match name {
            "sequential" => Some(Self::Sequential),
            "deterministic_random" => Some(Self::DeterministicRandom),
            "no_repeat" => Some(Self::NoRepeat),
            _ => None,
        }
    }

    pub fn from_float_code(value: f64) -> Self {
        let code = value.round() as i64;
        match code {
            1 => Self::DeterministicRandom,
            2 => Self::NoRepeat,
            _ => Self::Sequential,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PadFilterMode {
    Lowpass,
    Highpass,
    Bandpass,
}

impl PadFilterMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lowpass => "lowpass",
            Self::Highpass => "highpass",
            Self::Bandpass => "bandpass",
        }
    }

    pub fn from_float_code(value: f64) -> Self {
        let code = value.round() as i64;
        match code {
            1 => Self::Highpass,
            2 => Self::Bandpass,
            _ => Self::Lowpass,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrumLayerEngine {
    MembraneSweep,
    FmMetallic,
    ShapedNoise,
    TransientClick,
    SampleSlice,
}

#[derive(Debug, Clone)]
pub struct DrumSampleSlice {
    pub left: Arc<[f32]>,
    pub right: Arc<[f32]>,
    pub source_sample_rate_hz: f64,
    pub start_frame: usize,
    pub end_frame: usize,
}

impl DrumSampleSlice {
    pub fn from_asset(
        asset: &DecodedAudioAsset,
        start_frame: usize,
        end_frame: usize,
    ) -> Option<Self> {
        Self::from_stereo_slices(
            Arc::clone(&asset.left),
            Arc::clone(&asset.right),
            f64::from(asset.sample_rate_hz),
            start_frame,
            end_frame,
        )
    }

    pub fn from_stereo_slices(
        left: Arc<[f32]>,
        right: Arc<[f32]>,
        source_sample_rate_hz: f64,
        start_frame: usize,
        end_frame: usize,
    ) -> Option<Self> {
        let available = left.len().min(right.len());
        if available == 0 || !source_sample_rate_hz.is_finite() || source_sample_rate_hz <= 0.0 {
            return None;
        }
        let clamped_end = end_frame.min(available);
        if start_frame >= clamped_end {
            return None;
        }
        Some(Self {
            left,
            right,
            source_sample_rate_hz,
            start_frame,
            end_frame: clamped_end,
        })
    }

    pub fn frame_len(&self) -> usize {
        self.end_frame.saturating_sub(self.start_frame)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VelocityZone {
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub fade_low: u8,
    pub fade_high: u8,
}

impl VelocityZone {
    pub const fn full() -> Self {
        Self {
            min_velocity: 1,
            max_velocity: 127,
            fade_low: 0,
            fade_high: 0,
        }
    }

    pub const fn split(min_velocity: u8, max_velocity: u8) -> Self {
        Self {
            min_velocity,
            max_velocity,
            fade_low: 0,
            fade_high: 0,
        }
    }

    pub const fn crossfade(
        min_velocity: u8,
        max_velocity: u8,
        fade_low: u8,
        fade_high: u8,
    ) -> Self {
        Self {
            min_velocity,
            max_velocity,
            fade_low,
            fade_high,
        }
    }

    pub fn weight(self, velocity: u8) -> f64 {
        let lo = self.min_velocity.min(self.max_velocity);
        let hi = self.max_velocity.max(self.min_velocity);
        if velocity < lo || velocity > hi {
            return 0.0;
        }
        let mut gain = 1.0;
        if self.fade_low > 0 {
            let fade_end = lo.saturating_add(self.fade_low);
            if velocity < fade_end {
                let pos = f64::from(velocity.saturating_sub(lo).saturating_add(1));
                let span = f64::from(self.fade_low.saturating_add(1));
                gain *= (pos / span).clamp(0.0, 1.0);
            }
        }
        if self.fade_high > 0 {
            let fade_start = hi.saturating_sub(self.fade_high);
            if velocity > fade_start {
                let rem = f64::from(hi.saturating_sub(velocity).saturating_add(1));
                let span = f64::from(self.fade_high.saturating_add(1));
                gain *= (rem / span).clamp(0.0, 1.0);
            }
        }
        gain
    }
}

#[derive(Debug, Clone)]
pub struct DrumLayerConfig {
    pub enabled: bool,
    pub engine: DrumLayerEngine,
    pub velocity_zone: VelocityZone,
    pub gain: f64,
    pub pitch_hz: f64,
    pub decay_ms: f64,
    pub tone: f64,
    pub detune_st: f64,
    pub pan_offset: f64,
    pub sample_slice: Option<DrumSampleSlice>,
}

impl DrumLayerConfig {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            engine: DrumLayerEngine::MembraneSweep,
            velocity_zone: VelocityZone::full(),
            gain: 0.0,
            pitch_hz: 120.0,
            decay_ms: 120.0,
            tone: 0.5,
            detune_st: 0.0,
            pan_offset: 0.0,
            sample_slice: None,
        }
    }

    pub fn synth(
        engine: DrumLayerEngine,
        velocity_zone: VelocityZone,
        gain: f64,
        pitch_hz: f64,
        decay_ms: f64,
        tone: f64,
    ) -> Self {
        Self {
            enabled: true,
            engine,
            velocity_zone,
            gain: gain.clamp(0.0, 2.0),
            pitch_hz: pitch_hz.clamp(24.0, 16_000.0),
            decay_ms: decay_ms.clamp(4.0, 4_000.0),
            tone: tone.clamp(0.0, 1.0),
            detune_st: 0.0,
            pan_offset: 0.0,
            sample_slice: None,
        }
    }

    pub fn sample(slice: DrumSampleSlice, velocity_zone: VelocityZone, gain: f64) -> Self {
        Self {
            enabled: true,
            engine: DrumLayerEngine::SampleSlice,
            velocity_zone,
            gain: gain.clamp(0.0, 2.0),
            pitch_hz: 261.625_565_3,
            decay_ms: 1_500.0,
            tone: 0.5,
            detune_st: 0.0,
            pan_offset: 0.0,
            sample_slice: Some(slice),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PitchEnvelopeConfig {
    pub pitch_env_st: f64,
    pub pitch_env_decay_ms: f64,
    pub fine_tune_cents: f64,
}

impl Default for PitchEnvelopeConfig {
    fn default() -> Self {
        Self {
            pitch_env_st: 0.0,
            pitch_env_decay_ms: 35.0,
            fine_tune_cents: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TransientPunchConfig {
    pub attack_punch: f64,
    pub click_blend: f64,
    pub body_sustain: f64,
    pub drive: f64,
}

impl Default for TransientPunchConfig {
    fn default() -> Self {
        Self {
            attack_punch: 0.35,
            click_blend: 0.20,
            body_sustain: 0.50,
            drive: 0.15,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PadFilterConfig {
    pub mode: PadFilterMode,
    pub cutoff_hz: f64,
    pub q: f64,
}

impl Default for PadFilterConfig {
    fn default() -> Self {
        Self {
            mode: PadFilterMode::Lowpass,
            cutoff_hz: 16_000.0,
            q: 0.707,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DrumPadConfig {
    pub midi_note: u8,
    pub choke_group: Option<DrumChokeGroupId>,
    pub choke_fade_ms: f64,
    pub round_robin_enabled: bool,
    pub round_robin_mode: DrumRoundRobinMode,
    pub pitch_env: PitchEnvelopeConfig,
    pub transient: TransientPunchConfig,
    pub filter: PadFilterConfig,
    pub gain: f64,
    pub pan: f64,
    pub send_a: f64,
    pub send_b: f64,
    pub layers: [DrumLayerConfig; DRUM_DESIGNER_MAX_LAYERS_PER_PAD],
}

#[derive(Debug, Clone)]
pub struct DrumDesignerParams {
    pub master_gain: f64,
    pub master_drive: f64,
    pub master_punch: f64,
    pub choke_fade_ms: f64,
    pub round_robin_mode: DrumRoundRobinMode,
    pub pads: [DrumPadConfig; DRUM_DESIGNER_PAD_COUNT],
}

impl Default for DrumDesignerParams {
    fn default() -> Self {
        Self {
            master_gain: 1.0,
            master_drive: 0.15,
            master_punch: 0.35,
            choke_fade_ms: 8.0,
            round_robin_mode: DrumRoundRobinMode::Sequential,
            pads: default_factory_pads(),
        }
    }
}

fn default_factory_pads() -> [DrumPadConfig; DRUM_DESIGNER_PAD_COUNT] {
    let hat_group = DrumChokeGroupId::new(0);
    let cymbal_group = DrumChokeGroupId::new(1);
    let perc_group = DrumChokeGroupId::new(2);

    [
        DrumPadConfig {
            midi_note: 36,
            choke_group: None,
            choke_fade_ms: 8.0,
            round_robin_enabled: false,
            round_robin_mode: DrumRoundRobinMode::Sequential,
            pitch_env: PitchEnvelopeConfig {
                pitch_env_st: 24.0,
                pitch_env_decay_ms: 28.0,
                fine_tune_cents: 0.0,
            },
            transient: TransientPunchConfig {
                attack_punch: 0.55,
                click_blend: 0.30,
                body_sustain: 0.65,
                drive: 0.25,
            },
            filter: PadFilterConfig {
                mode: PadFilterMode::Lowpass,
                cutoff_hz: 6_500.0,
                q: 0.8,
            },
            gain: 1.05,
            pan: 0.0,
            send_a: 0.05,
            send_b: 0.10,
            layers: [
                DrumLayerConfig::synth(
                    DrumLayerEngine::MembraneSweep,
                    VelocityZone::crossfade(1, 90, 0, 24),
                    0.85,
                    48.0,
                    260.0,
                    0.25,
                ),
                DrumLayerConfig::synth(
                    DrumLayerEngine::MembraneSweep,
                    VelocityZone::crossfade(64, 127, 24, 0),
                    1.0,
                    52.0,
                    240.0,
                    0.65,
                ),
                DrumLayerConfig::synth(
                    DrumLayerEngine::TransientClick,
                    VelocityZone::split(75, 127),
                    0.55,
                    1_850.0,
                    14.0,
                    0.75,
                ),
                DrumLayerConfig::disabled(),
            ],
        },
        DrumPadConfig {
            midi_note: 37,
            choke_group: None,
            choke_fade_ms: 6.0,
            round_robin_enabled: false,
            round_robin_mode: DrumRoundRobinMode::Sequential,
            pitch_env: PitchEnvelopeConfig {
                pitch_env_st: 6.0,
                pitch_env_decay_ms: 10.0,
                fine_tune_cents: 0.0,
            },
            transient: TransientPunchConfig {
                attack_punch: 0.65,
                click_blend: 0.45,
                body_sustain: 0.30,
                drive: 0.15,
            },
            filter: PadFilterConfig {
                mode: PadFilterMode::Bandpass,
                cutoff_hz: 1_900.0,
                q: 1.4,
            },
            gain: 0.85,
            pan: -0.12,
            send_a: 0.20,
            send_b: 0.15,
            layers: [
                DrumLayerConfig::synth(
                    DrumLayerEngine::TransientClick,
                    VelocityZone::full(),
                    0.95,
                    1_680.0,
                    26.0,
                    0.60,
                ),
                DrumLayerConfig::synth(
                    DrumLayerEngine::MembraneSweep,
                    VelocityZone::full(),
                    0.45,
                    460.0,
                    38.0,
                    0.35,
                ),
                DrumLayerConfig::disabled(),
                DrumLayerConfig::disabled(),
            ],
        },
        DrumPadConfig {
            midi_note: 38,
            choke_group: None,
            choke_fade_ms: 8.0,
            round_robin_enabled: false,
            round_robin_mode: DrumRoundRobinMode::Sequential,
            pitch_env: PitchEnvelopeConfig {
                pitch_env_st: 9.0,
                pitch_env_decay_ms: 18.0,
                fine_tune_cents: 0.0,
            },
            transient: TransientPunchConfig {
                attack_punch: 0.50,
                click_blend: 0.35,
                body_sustain: 0.50,
                drive: 0.20,
            },
            filter: PadFilterConfig {
                mode: PadFilterMode::Lowpass,
                cutoff_hz: 12_500.0,
                q: 0.75,
            },
            gain: 0.95,
            pan: 0.0,
            send_a: 0.30,
            send_b: 0.20,
            layers: [
                DrumLayerConfig::synth(
                    DrumLayerEngine::MembraneSweep,
                    VelocityZone::full(),
                    0.75,
                    185.0,
                    135.0,
                    0.45,
                ),
                DrumLayerConfig::synth(
                    DrumLayerEngine::ShapedNoise,
                    VelocityZone::crossfade(1, 95, 0, 20),
                    0.65,
                    2_200.0,
                    145.0,
                    0.40,
                ),
                DrumLayerConfig::synth(
                    DrumLayerEngine::ShapedNoise,
                    VelocityZone::crossfade(70, 127, 20, 0),
                    0.90,
                    4_400.0,
                    175.0,
                    0.82,
                ),
                DrumLayerConfig::synth(
                    DrumLayerEngine::TransientClick,
                    VelocityZone::split(90, 127),
                    0.45,
                    2_800.0,
                    16.0,
                    0.70,
                ),
            ],
        },
        DrumPadConfig {
            midi_note: 39,
            choke_group: None,
            choke_fade_ms: 8.0,
            round_robin_enabled: false,
            round_robin_mode: DrumRoundRobinMode::Sequential,
            pitch_env: PitchEnvelopeConfig::default(),
            transient: TransientPunchConfig {
                attack_punch: 0.55,
                click_blend: 0.25,
                body_sustain: 0.55,
                drive: 0.22,
            },
            filter: PadFilterConfig {
                mode: PadFilterMode::Bandpass,
                cutoff_hz: 1_550.0,
                q: 1.1,
            },
            gain: 0.90,
            pan: 0.06,
            send_a: 0.35,
            send_b: 0.25,
            layers: [
                DrumLayerConfig::synth(
                    DrumLayerEngine::ShapedNoise,
                    VelocityZone::full(),
                    0.95,
                    1_500.0,
                    160.0,
                    0.92,
                ),
                DrumLayerConfig::synth(
                    DrumLayerEngine::TransientClick,
                    VelocityZone::split(60, 127),
                    0.40,
                    2_200.0,
                    20.0,
                    0.50,
                ),
                DrumLayerConfig::disabled(),
                DrumLayerConfig::disabled(),
            ],
        },
        DrumPadConfig {
            midi_note: 40,
            choke_group: None,
            choke_fade_ms: 8.0,
            round_robin_enabled: false,
            round_robin_mode: DrumRoundRobinMode::Sequential,
            pitch_env: PitchEnvelopeConfig {
                pitch_env_st: 12.0,
                pitch_env_decay_ms: 14.0,
                fine_tune_cents: 15.0,
            },
            transient: TransientPunchConfig {
                attack_punch: 0.60,
                click_blend: 0.30,
                body_sustain: 0.45,
                drive: 0.28,
            },
            filter: PadFilterConfig {
                mode: PadFilterMode::Lowpass,
                cutoff_hz: 11_000.0,
                q: 0.85,
            },
            gain: 0.92,
            pan: -0.05,
            send_a: 0.28,
            send_b: 0.18,
            layers: [
                DrumLayerConfig::synth(
                    DrumLayerEngine::MembraneSweep,
                    VelocityZone::full(),
                    0.70,
                    220.0,
                    115.0,
                    0.55,
                ),
                DrumLayerConfig::synth(
                    DrumLayerEngine::ShapedNoise,
                    VelocityZone::full(),
                    0.85,
                    3_800.0,
                    140.0,
                    0.75,
                ),
                DrumLayerConfig::disabled(),
                DrumLayerConfig::disabled(),
            ],
        },
        DrumPadConfig {
            midi_note: 41,
            choke_group: None,
            choke_fade_ms: 8.0,
            round_robin_enabled: false,
            round_robin_mode: DrumRoundRobinMode::Sequential,
            pitch_env: PitchEnvelopeConfig {
                pitch_env_st: 11.0,
                pitch_env_decay_ms: 36.0,
                fine_tune_cents: 0.0,
            },
            transient: TransientPunchConfig {
                attack_punch: 0.40,
                click_blend: 0.18,
                body_sustain: 0.65,
                drive: 0.18,
            },
            filter: PadFilterConfig {
                mode: PadFilterMode::Lowpass,
                cutoff_hz: 5_200.0,
                q: 0.8,
            },
            gain: 0.90,
            pan: 0.32,
            send_a: 0.22,
            send_b: 0.12,
            layers: [
                DrumLayerConfig::synth(
                    DrumLayerEngine::MembraneSweep,
                    VelocityZone::full(),
                    0.95,
                    82.0,
                    260.0,
                    0.42,
                ),
                DrumLayerConfig::synth(
                    DrumLayerEngine::TransientClick,
                    VelocityZone::split(65, 127),
                    0.35,
                    1_200.0,
                    18.0,
                    0.50,
                ),
                DrumLayerConfig::disabled(),
                DrumLayerConfig::disabled(),
            ],
        },
        DrumPadConfig {
            midi_note: 42,
            choke_group: hat_group,
            choke_fade_ms: 6.0,
            round_robin_enabled: false,
            round_robin_mode: DrumRoundRobinMode::Sequential,
            pitch_env: PitchEnvelopeConfig::default(),
            transient: TransientPunchConfig {
                attack_punch: 0.45,
                click_blend: 0.25,
                body_sustain: 0.30,
                drive: 0.10,
            },
            filter: PadFilterConfig {
                mode: PadFilterMode::Highpass,
                cutoff_hz: 5_800.0,
                q: 0.85,
            },
            gain: 0.80,
            pan: -0.22,
            send_a: 0.15,
            send_b: 0.10,
            layers: [
                DrumLayerConfig::synth(
                    DrumLayerEngine::FmMetallic,
                    VelocityZone::full(),
                    0.85,
                    3_600.0,
                    55.0,
                    0.70,
                ),
                DrumLayerConfig::synth(
                    DrumLayerEngine::ShapedNoise,
                    VelocityZone::full(),
                    0.65,
                    8_500.0,
                    48.0,
                    0.85,
                ),
                DrumLayerConfig::disabled(),
                DrumLayerConfig::disabled(),
            ],
        },
        DrumPadConfig {
            midi_note: 43,
            choke_group: None,
            choke_fade_ms: 8.0,
            round_robin_enabled: false,
            round_robin_mode: DrumRoundRobinMode::Sequential,
            pitch_env: PitchEnvelopeConfig {
                pitch_env_st: 10.0,
                pitch_env_decay_ms: 34.0,
                fine_tune_cents: 0.0,
            },
            transient: TransientPunchConfig {
                attack_punch: 0.40,
                click_blend: 0.18,
                body_sustain: 0.60,
                drive: 0.16,
            },
            filter: PadFilterConfig {
                mode: PadFilterMode::Lowpass,
                cutoff_hz: 5_800.0,
                q: 0.8,
            },
            gain: 0.88,
            pan: 0.22,
            send_a: 0.22,
            send_b: 0.12,
            layers: [
                DrumLayerConfig::synth(
                    DrumLayerEngine::MembraneSweep,
                    VelocityZone::full(),
                    0.92,
                    104.0,
                    220.0,
                    0.45,
                ),
                DrumLayerConfig::disabled(),
                DrumLayerConfig::disabled(),
                DrumLayerConfig::disabled(),
            ],
        },
        DrumPadConfig {
            midi_note: 44,
            choke_group: hat_group,
            choke_fade_ms: 6.0,
            round_robin_enabled: false,
            round_robin_mode: DrumRoundRobinMode::Sequential,
            pitch_env: PitchEnvelopeConfig::default(),
            transient: TransientPunchConfig {
                attack_punch: 0.50,
                click_blend: 0.30,
                body_sustain: 0.25,
                drive: 0.12,
            },
            filter: PadFilterConfig {
                mode: PadFilterMode::Highpass,
                cutoff_hz: 5_000.0,
                q: 0.9,
            },
            gain: 0.78,
            pan: -0.20,
            send_a: 0.14,
            send_b: 0.08,
            layers: [
                DrumLayerConfig::synth(
                    DrumLayerEngine::FmMetallic,
                    VelocityZone::full(),
                    0.80,
                    3_200.0,
                    72.0,
                    0.62,
                ),
                DrumLayerConfig::synth(
                    DrumLayerEngine::ShapedNoise,
                    VelocityZone::full(),
                    0.55,
                    7_200.0,
                    65.0,
                    0.72,
                ),
                DrumLayerConfig::disabled(),
                DrumLayerConfig::disabled(),
            ],
        },
        DrumPadConfig {
            midi_note: 45,
            choke_group: None,
            choke_fade_ms: 8.0,
            round_robin_enabled: false,
            round_robin_mode: DrumRoundRobinMode::Sequential,
            pitch_env: PitchEnvelopeConfig {
                pitch_env_st: 9.0,
                pitch_env_decay_ms: 30.0,
                fine_tune_cents: 0.0,
            },
            transient: TransientPunchConfig {
                attack_punch: 0.42,
                click_blend: 0.20,
                body_sustain: 0.55,
                drive: 0.16,
            },
            filter: PadFilterConfig {
                mode: PadFilterMode::Lowpass,
                cutoff_hz: 6_600.0,
                q: 0.8,
            },
            gain: 0.88,
            pan: 0.08,
            send_a: 0.22,
            send_b: 0.12,
            layers: [
                DrumLayerConfig::synth(
                    DrumLayerEngine::MembraneSweep,
                    VelocityZone::full(),
                    0.92,
                    128.0,
                    195.0,
                    0.48,
                ),
                DrumLayerConfig::disabled(),
                DrumLayerConfig::disabled(),
                DrumLayerConfig::disabled(),
            ],
        },
        DrumPadConfig {
            midi_note: 46,
            choke_group: hat_group,
            choke_fade_ms: 10.0,
            round_robin_enabled: false,
            round_robin_mode: DrumRoundRobinMode::Sequential,
            pitch_env: PitchEnvelopeConfig::default(),
            transient: TransientPunchConfig {
                attack_punch: 0.35,
                click_blend: 0.20,
                body_sustain: 0.75,
                drive: 0.12,
            },
            filter: PadFilterConfig {
                mode: PadFilterMode::Highpass,
                cutoff_hz: 4_800.0,
                q: 0.8,
            },
            gain: 0.84,
            pan: -0.24,
            send_a: 0.24,
            send_b: 0.16,
            layers: [
                DrumLayerConfig::synth(
                    DrumLayerEngine::FmMetallic,
                    VelocityZone::full(),
                    0.90,
                    3_750.0,
                    480.0,
                    0.78,
                ),
                DrumLayerConfig::synth(
                    DrumLayerEngine::ShapedNoise,
                    VelocityZone::full(),
                    0.75,
                    8_800.0,
                    420.0,
                    0.85,
                ),
                DrumLayerConfig::disabled(),
                DrumLayerConfig::disabled(),
            ],
        },
        DrumPadConfig {
            midi_note: 47,
            choke_group: None,
            choke_fade_ms: 8.0,
            round_robin_enabled: false,
            round_robin_mode: DrumRoundRobinMode::Sequential,
            pitch_env: PitchEnvelopeConfig {
                pitch_env_st: 9.0,
                pitch_env_decay_ms: 28.0,
                fine_tune_cents: 0.0,
            },
            transient: TransientPunchConfig {
                attack_punch: 0.42,
                click_blend: 0.20,
                body_sustain: 0.50,
                drive: 0.16,
            },
            filter: PadFilterConfig {
                mode: PadFilterMode::Lowpass,
                cutoff_hz: 7_200.0,
                q: 0.8,
            },
            gain: 0.86,
            pan: -0.08,
            send_a: 0.22,
            send_b: 0.12,
            layers: [
                DrumLayerConfig::synth(
                    DrumLayerEngine::MembraneSweep,
                    VelocityZone::full(),
                    0.90,
                    155.0,
                    175.0,
                    0.50,
                ),
                DrumLayerConfig::disabled(),
                DrumLayerConfig::disabled(),
                DrumLayerConfig::disabled(),
            ],
        },
        DrumPadConfig {
            midi_note: 48,
            choke_group: None,
            choke_fade_ms: 8.0,
            round_robin_enabled: false,
            round_robin_mode: DrumRoundRobinMode::Sequential,
            pitch_env: PitchEnvelopeConfig {
                pitch_env_st: 8.0,
                pitch_env_decay_ms: 26.0,
                fine_tune_cents: 0.0,
            },
            transient: TransientPunchConfig {
                attack_punch: 0.45,
                click_blend: 0.22,
                body_sustain: 0.48,
                drive: 0.16,
            },
            filter: PadFilterConfig {
                mode: PadFilterMode::Lowpass,
                cutoff_hz: 8_200.0,
                q: 0.8,
            },
            gain: 0.86,
            pan: -0.22,
            send_a: 0.22,
            send_b: 0.12,
            layers: [
                DrumLayerConfig::synth(
                    DrumLayerEngine::MembraneSweep,
                    VelocityZone::full(),
                    0.90,
                    188.0,
                    155.0,
                    0.52,
                ),
                DrumLayerConfig::disabled(),
                DrumLayerConfig::disabled(),
                DrumLayerConfig::disabled(),
            ],
        },
        DrumPadConfig {
            midi_note: 49,
            choke_group: cymbal_group,
            choke_fade_ms: 18.0,
            round_robin_enabled: false,
            round_robin_mode: DrumRoundRobinMode::Sequential,
            pitch_env: PitchEnvelopeConfig::default(),
            transient: TransientPunchConfig {
                attack_punch: 0.40,
                click_blend: 0.25,
                body_sustain: 0.85,
                drive: 0.14,
            },
            filter: PadFilterConfig {
                mode: PadFilterMode::Highpass,
                cutoff_hz: 2_600.0,
                q: 0.75,
            },
            gain: 0.82,
            pan: -0.35,
            send_a: 0.40,
            send_b: 0.30,
            layers: [
                DrumLayerConfig::synth(
                    DrumLayerEngine::FmMetallic,
                    VelocityZone::full(),
                    0.85,
                    2_950.0,
                    1_250.0,
                    0.85,
                ),
                DrumLayerConfig::synth(
                    DrumLayerEngine::ShapedNoise,
                    VelocityZone::full(),
                    0.75,
                    6_800.0,
                    1_100.0,
                    0.80,
                ),
                DrumLayerConfig::disabled(),
                DrumLayerConfig::disabled(),
            ],
        },
        DrumPadConfig {
            midi_note: 50,
            choke_group: perc_group,
            choke_fade_ms: 8.0,
            round_robin_enabled: false,
            round_robin_mode: DrumRoundRobinMode::Sequential,
            pitch_env: PitchEnvelopeConfig {
                pitch_env_st: 4.0,
                pitch_env_decay_ms: 16.0,
                fine_tune_cents: 0.0,
            },
            transient: TransientPunchConfig {
                attack_punch: 0.55,
                click_blend: 0.35,
                body_sustain: 0.45,
                drive: 0.15,
            },
            filter: PadFilterConfig {
                mode: PadFilterMode::Bandpass,
                cutoff_hz: 1_250.0,
                q: 1.6,
            },
            gain: 0.82,
            pan: 0.28,
            send_a: 0.25,
            send_b: 0.20,
            layers: [
                DrumLayerConfig::synth(
                    DrumLayerEngine::FmMetallic,
                    VelocityZone::full(),
                    0.85,
                    810.0,
                    180.0,
                    0.50,
                ),
                DrumLayerConfig::synth(
                    DrumLayerEngine::TransientClick,
                    VelocityZone::full(),
                    0.45,
                    2_400.0,
                    18.0,
                    0.65,
                ),
                DrumLayerConfig::disabled(),
                DrumLayerConfig::disabled(),
            ],
        },
        DrumPadConfig {
            midi_note: 51,
            choke_group: cymbal_group,
            choke_fade_ms: 20.0,
            round_robin_enabled: false,
            round_robin_mode: DrumRoundRobinMode::Sequential,
            pitch_env: PitchEnvelopeConfig::default(),
            transient: TransientPunchConfig {
                attack_punch: 0.38,
                click_blend: 0.30,
                body_sustain: 0.82,
                drive: 0.10,
            },
            filter: PadFilterConfig {
                mode: PadFilterMode::Highpass,
                cutoff_hz: 2_200.0,
                q: 0.75,
            },
            gain: 0.80,
            pan: 0.35,
            send_a: 0.35,
            send_b: 0.25,
            layers: [
                DrumLayerConfig::synth(
                    DrumLayerEngine::FmMetallic,
                    VelocityZone::full(),
                    0.88,
                    3_150.0,
                    980.0,
                    0.68,
                ),
                DrumLayerConfig::synth(
                    DrumLayerEngine::TransientClick,
                    VelocityZone::split(70, 127),
                    0.50,
                    4_200.0,
                    22.0,
                    0.80,
                ),
                DrumLayerConfig::disabled(),
                DrumLayerConfig::disabled(),
            ],
        },
    ]
}
