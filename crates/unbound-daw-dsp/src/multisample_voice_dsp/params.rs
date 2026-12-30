use crate::multisample_voice_dsp::error::MultisampleVoiceError;
use crate::smoother::flush_denormal;

pub const MULTISAMPLE_MAX_VOICES: usize = 64;
pub const MULTISAMPLE_MAX_MOD_SLOTS: usize = 8;
pub const MULTISAMPLE_MAX_ZONES_POOL: usize = 256;
pub const MULTISAMPLE_MAX_EVENTS_QUEUE: usize = 256;
pub const MULTISAMPLE_MAX_VELOCITY_XFADE_LAYERS: usize = 4;
pub const DENORMAL_FLOOR_F64: f64 = 1e-24;
pub const DENORMAL_FLOOR_F32: f32 = 1e-24;
pub const MAX_ABS_SAMPLE: f32 = 4.0;
pub const VOICE_STEAL_FADE_MS: f64 = 2.0;

#[inline]
pub fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < DENORMAL_FLOOR_F32 {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_FLOOR_F64 {
        0.0
    } else {
        flush_denormal(value)
    }
}

#[inline]
pub fn sanitize_output_f32(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < DENORMAL_FLOOR_F32 {
        0.0
    } else {
        value.clamp(-MAX_ABS_SAMPLE, MAX_ABS_SAMPLE)
    }
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    let clamped = db.clamp(-120.0, 24.0);
    if clamped <= -120.0 {
        0.0
    } else {
        10.0_f64.powf(clamped * 0.05)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResampleQuality {
    Hermite4Point,
    BandLimitedSinc8Tap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvfFilterMode {
    LowPass,
    HighPass,
    BandPass,
    Notch,
    Bypass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoicePlayMode {
    Poly,
    Mono,
    LegatoGlide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModSource {
    Velocity,
    KeyTrack,
    ModWheel,
    Aftertouch,
    PitchBend,
    AmpEnv,
    FilterEnv,
    Lfo1,
    Lfo2,
    RandomPerVoice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModTarget {
    PitchCents,
    FilterCutoffSemitones,
    FilterResonance,
    AmpGainDb,
    Pan,
    SampleStartOffset,
    Lfo1RateHz,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModMatrixSlot {
    pub enabled: bool,
    pub source: ModSource,
    pub target: ModTarget,
    pub amount: f32,
}

impl Default for ModMatrixSlot {
    fn default() -> Self {
        Self {
            enabled: false,
            source: ModSource::Velocity,
            target: ModTarget::AmpGainDb,
            amount: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AhdsrParams {
    pub attack_ms: f32,
    pub hold_ms: f32,
    pub decay_ms: f32,
    pub sustain_level: f32,
    pub release_ms: f32,
    pub curve: f32,
}

impl Default for AhdsrParams {
    fn default() -> Self {
        Self {
            attack_ms: 2.0,
            hold_ms: 0.0,
            decay_ms: 120.0,
            sustain_level: 0.85,
            release_ms: 160.0,
            curve: 0.0,
        }
    }
}

impl AhdsrParams {
    pub fn validate(&self) -> Result<(), MultisampleVoiceError> {
        if !self.attack_ms.is_finite() || self.attack_ms < 0.0 || self.attack_ms > 30_000.0 {
            return Err(MultisampleVoiceError::InvalidConfig("attack_ms"));
        }
        if !self.hold_ms.is_finite() || self.hold_ms < 0.0 || self.hold_ms > 30_000.0 {
            return Err(MultisampleVoiceError::InvalidConfig("hold_ms"));
        }
        if !self.decay_ms.is_finite() || self.decay_ms < 0.0 || self.decay_ms > 30_000.0 {
            return Err(MultisampleVoiceError::InvalidConfig("decay_ms"));
        }
        if !self.sustain_level.is_finite() || !(0.0..=1.0).contains(&self.sustain_level) {
            return Err(MultisampleVoiceError::InvalidConfig("sustain_level"));
        }
        if !self.release_ms.is_finite() || self.release_ms < 0.0 || self.release_ms > 30_000.0 {
            return Err(MultisampleVoiceError::InvalidConfig("release_ms"));
        }
        if !self.curve.is_finite() || !(-1.0..=1.0).contains(&self.curve) {
            return Err(MultisampleVoiceError::InvalidConfig("curve"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SvfFilterParams {
    pub mode: SvfFilterMode,
    pub cutoff_hz: f32,
    pub resonance_q: f32,
    pub key_track: f32,
    pub env_amount_semitones: f32,
}

impl Default for SvfFilterParams {
    fn default() -> Self {
        Self {
            mode: SvfFilterMode::Bypass,
            cutoff_hz: 16_000.0,
            resonance_q: 0.707_106_77,
            key_track: 0.0,
            env_amount_semitones: 0.0,
        }
    }
}

impl SvfFilterParams {
    pub fn validate(&self) -> Result<(), MultisampleVoiceError> {
        if !self.cutoff_hz.is_finite() || !(20.0..=20_000.0).contains(&self.cutoff_hz) {
            return Err(MultisampleVoiceError::InvalidConfig("cutoff_hz"));
        }
        if !self.resonance_q.is_finite() || !(0.5..=18.0).contains(&self.resonance_q) {
            return Err(MultisampleVoiceError::InvalidConfig("resonance_q"));
        }
        if !self.key_track.is_finite() || !(-1.0..=1.0).contains(&self.key_track) {
            return Err(MultisampleVoiceError::InvalidConfig("key_track"));
        }
        if !self.env_amount_semitones.is_finite()
            || !(-96.0..=96.0).contains(&self.env_amount_semitones)
        {
            return Err(MultisampleVoiceError::InvalidConfig("env_amount_semitones"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceEngineConfig {
    pub quality: ResampleQuality,
    pub play_mode: VoicePlayMode,
    pub glide_time_ms: f32,
    pub amp_env: AhdsrParams,
    pub filter_env: AhdsrParams,
    pub filter: SvfFilterParams,
    pub mod_slots: [ModMatrixSlot; MULTISAMPLE_MAX_MOD_SLOTS],
    pub lfo1_rate_hz: f32,
    pub lfo2_rate_hz: f32,
    pub master_gain_db: f32,
}

impl Default for VoiceEngineConfig {
    fn default() -> Self {
        Self {
            quality: ResampleQuality::Hermite4Point,
            play_mode: VoicePlayMode::Poly,
            glide_time_ms: 0.0,
            amp_env: AhdsrParams::default(),
            filter_env: AhdsrParams {
                attack_ms: 5.0,
                hold_ms: 0.0,
                decay_ms: 200.0,
                sustain_level: 0.0,
                release_ms: 120.0,
                curve: 0.0,
            },
            filter: SvfFilterParams::default(),
            mod_slots: [ModMatrixSlot::default(); MULTISAMPLE_MAX_MOD_SLOTS],
            lfo1_rate_hz: 4.5,
            lfo2_rate_hz: 0.35,
            master_gain_db: 0.0,
        }
    }
}

impl VoiceEngineConfig {
    pub fn validate(&self) -> Result<(), MultisampleVoiceError> {
        if !self.glide_time_ms.is_finite() || !(0.0..=2_000.0).contains(&self.glide_time_ms) {
            return Err(MultisampleVoiceError::InvalidConfig("glide_time_ms"));
        }
        self.amp_env.validate()?;
        self.filter_env.validate()?;
        self.filter.validate()?;
        if !self.lfo1_rate_hz.is_finite() || !(0.01..=40.0).contains(&self.lfo1_rate_hz) {
            return Err(MultisampleVoiceError::InvalidConfig("lfo1_rate_hz"));
        }
        if !self.lfo2_rate_hz.is_finite() || !(0.01..=40.0).contains(&self.lfo2_rate_hz) {
            return Err(MultisampleVoiceError::InvalidConfig("lfo2_rate_hz"));
        }
        if !self.master_gain_db.is_finite() || !(-120.0..=24.0).contains(&self.master_gain_db) {
            return Err(MultisampleVoiceError::InvalidConfig("master_gain_db"));
        }
        for slot in &self.mod_slots {
            if !slot.amount.is_finite() {
                return Err(MultisampleVoiceError::InvalidConfig("mod_slot_amount"));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtZoneDescriptor {
    pub sample_bank_index: u16,
    pub sample_rate_hz: u32,
    pub root_key: u8,
    pub low_key: u8,
    pub high_key: u8,
    pub low_vel: u8,
    pub high_vel: u8,
    pub rr_index: u8,
    pub rr_total: u8,
    pub keyswitch_group: u8,
    pub is_release_trigger: bool,
    pub tune_cents: i16,
    pub gain_linear: f32,
    pub pan: f32,
    pub start_frame: usize,
    pub end_frame: usize,
    pub loop_enabled: bool,
    pub loop_start: usize,
    pub loop_end: usize,
    pub loop_crossfade: usize,
}

impl Default for RtZoneDescriptor {
    fn default() -> Self {
        Self {
            sample_bank_index: 0,
            sample_rate_hz: 48_000,
            root_key: 60,
            low_key: 0,
            high_key: 127,
            low_vel: 1,
            high_vel: 127,
            rr_index: 0,
            rr_total: 1,
            keyswitch_group: 0,
            is_release_trigger: false,
            tune_cents: 0,
            gain_linear: 1.0,
            pan: 0.0,
            start_frame: 0,
            end_frame: 0,
            loop_enabled: false,
            loop_start: 0,
            loop_end: 0,
            loop_crossfade: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceMidiEventKind {
    NoteOn,
    NoteOff,
    PitchBend,
    ModWheel,
    Aftertouch,
    Keyswitch,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceMidiEvent {
    pub sample_offset: usize,
    pub kind: VoiceMidiEventKind,
    pub midi_key: u8,
    pub velocity: u8,
    pub value: f32,
}

impl VoiceMidiEvent {
    pub const fn note_on(sample_offset: usize, midi_key: u8, velocity: u8) -> Self {
        Self {
            sample_offset,
            kind: VoiceMidiEventKind::NoteOn,
            midi_key,
            velocity,
            value: 0.0,
        }
    }

    pub const fn note_off(sample_offset: usize, midi_key: u8, release_velocity: u8) -> Self {
        Self {
            sample_offset,
            kind: VoiceMidiEventKind::NoteOff,
            midi_key,
            velocity: release_velocity,
            value: 0.0,
        }
    }

    pub const fn pitch_bend(sample_offset: usize, semitones: f32) -> Self {
        Self {
            sample_offset,
            kind: VoiceMidiEventKind::PitchBend,
            midi_key: 0,
            velocity: 0,
            value: semitones,
        }
    }

    pub const fn mod_wheel(sample_offset: usize, value_norm: f32) -> Self {
        Self {
            sample_offset,
            kind: VoiceMidiEventKind::ModWheel,
            midi_key: 0,
            velocity: 0,
            value: value_norm,
        }
    }

    pub const fn aftertouch(sample_offset: usize, value_norm: f32) -> Self {
        Self {
            sample_offset,
            kind: VoiceMidiEventKind::Aftertouch,
            midi_key: 0,
            velocity: 0,
            value: value_norm,
        }
    }

    pub const fn keyswitch(sample_offset: usize, group: u8) -> Self {
        Self {
            sample_offset,
            kind: VoiceMidiEventKind::Keyswitch,
            midi_key: group,
            velocity: 0,
            value: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VoiceEngineTelemetry {
    pub active_voice_count: u8,
    pub active_keyswitch_group: u8,
    pub last_triggered_key: u8,
    pub peak_left_linear: f32,
    pub peak_right_linear: f32,
    pub amp_env_peak: f32,
    pub filter_cutoff_hz_effective: f32,
    pub active_key_mask_lo: u64,
    pub active_key_mask_hi: u64,
}
