use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::error::VocalHarmonyError;
use super::persistence::{
    VOCAL_HARMONY_SCHEMA_VERSION, encode_vocal_harmony_json, vocal_harmony_fingerprint,
};
use super::presets::{VocalHarmonyPreset, find_builtin_preset};

pub const MAX_HARMONY_VOICES: usize = 8;

pub const MIN_INTERVAL_SEMITONES: i8 = -24;
pub const MAX_INTERVAL_SEMITONES: i8 = 24;
pub const MIN_DETUNE_CENTS: i16 = -100;
pub const MAX_DETUNE_CENTS: i16 = 100;
pub const MIN_FORMANT_SHIFT_CENTS: i16 = -1200;
pub const MAX_FORMANT_SHIFT_CENTS: i16 = 1200;
pub const MIN_THROAT_LENGTH_RATIO_Q12: u16 = 2048;
pub const DEFAULT_THROAT_LENGTH_RATIO_Q12: u16 = 4096;
pub const MAX_THROAT_LENGTH_RATIO_Q12: u16 = 8192;
pub const MIN_PAN_Q12: i16 = -4096;
pub const MAX_PAN_Q12: i16 = 4096;
pub const MIN_DEPTH_Q12: u16 = 0;
pub const MAX_DEPTH_Q12: u16 = 4096;
pub const MIN_GAIN_DBFS_Q8: i16 = -15360;
pub const MAX_GAIN_DBFS_Q8: i16 = 3072;
pub const MIN_MICRO_DELAY_MS_Q4: u16 = 0;
pub const MAX_MICRO_DELAY_MS_Q4: u16 = 640;

pub const MIN_PITCH_CENTS_SPREAD: i16 = 0;
pub const MAX_PITCH_CENTS_SPREAD: i16 = 100;
pub const MIN_TIMING_MS_SPREAD: u16 = 0;
pub const MAX_TIMING_MS_SPREAD: u16 = 40;
pub const MIN_FORMANT_DRIFT_CENTS: i16 = 0;
pub const MAX_FORMANT_DRIFT_CENTS: i16 = 300;

pub const MIN_BREATH_FLOOR_DBFS_Q8: i16 = -20480;
pub const MAX_BREATH_FLOOR_DBFS_Q8: i16 = 0;
pub const DEFAULT_BREATH_FLOOR_DBFS_Q8: i16 = -11520;

pub const MIN_DRY_WET_Q12: u16 = 0;
pub const MAX_DRY_WET_Q12: u16 = 4096;

pub const SCALE_MASK_12_BITS: u16 = 0x0FFF;
pub const MAJOR_SCALE_MASK_12: u16 = 0x0AB5;
pub const NATURAL_MINOR_SCALE_MASK_12: u16 = 0x05AD;
pub const HARMONIC_MINOR_SCALE_MASK_12: u16 = 0x09AD;
pub const DORIAN_SCALE_MASK_12: u16 = 0x06AD;
pub const PENTATONIC_MAJOR_SCALE_MASK_12: u16 = 0x0295;
pub const CHROMATIC_SCALE_MASK_12: u16 = 0x0FFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum HarmonyDriveMode {
    FixedInterval,
    ScaleLock,
    MidiChordFollow,
    AutoSatbSolver,
}

impl HarmonyDriveMode {
    pub const fn all() -> [Self; 4] {
        [
            Self::FixedInterval,
            Self::ScaleLock,
            Self::MidiChordFollow,
            Self::AutoSatbSolver,
        ]
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::FixedInterval => "固定音程",
            Self::ScaleLock => "调式锁轨",
            Self::MidiChordFollow => "MIDI 和弦跟随",
            Self::AutoSatbSolver => "SATB 智能求解",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum VoiceRole {
    LeadDry,
    Soprano,
    Alto,
    Tenor,
    Bass,
    DoubleHigh,
    DoubleLow,
    Custom(u8),
}

impl VoiceRole {
    pub fn clamp_valid(&mut self) {
        if let Self::Custom(slot) = self {
            *slot = (*slot).min((MAX_HARMONY_VOICES - 1) as u8);
        }
    }

    pub fn clamped(mut self) -> Self {
        self.clamp_valid();
        self
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::LeadDry => "L",
            Self::Soprano => "S",
            Self::Alto => "A",
            Self::Tenor => "T",
            Self::Bass => "B",
            Self::DoubleHigh => "DH",
            Self::DoubleLow => "DL",
            Self::Custom(_) => "C",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::LeadDry => "主唱直通",
            Self::Soprano => "女高音",
            Self::Alto => "女低音",
            Self::Tenor => "男高音",
            Self::Bass => "男低音",
            Self::DoubleHigh => "高叠声部",
            Self::DoubleLow => "低叠声部",
            Self::Custom(_) => "自定义声部",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ScaleConstraint {
    pub root_pc: u8,
    pub scale_mask_12: u16,
}

impl Default for ScaleConstraint {
    fn default() -> Self {
        Self {
            root_pc: 0,
            scale_mask_12: MAJOR_SCALE_MASK_12,
        }
    }
}

impl ScaleConstraint {
    pub const fn new(root_pc: u8, scale_mask_12: u16) -> Self {
        Self {
            root_pc,
            scale_mask_12,
        }
    }

    pub fn clamp_valid(&mut self) {
        self.root_pc = self.root_pc.min(11);
        let masked = self.scale_mask_12 & SCALE_MASK_12_BITS;
        self.scale_mask_12 = if masked == 0 { 0x0001 } else { masked };
    }

    pub fn clamped(mut self) -> Self {
        self.clamp_valid();
        self
    }

    pub const fn is_valid(&self) -> bool {
        self.root_pc <= 11
            && (self.scale_mask_12 & !SCALE_MASK_12_BITS) == 0
            && (self.scale_mask_12 & SCALE_MASK_12_BITS) != 0
    }

    pub fn contains_midi_note(&self, midi_note: u8) -> bool {
        let valid = self.clamped();
        let rel = (midi_note % 12 + 12 - valid.root_pc) % 12;
        ((valid.scale_mask_12 >> rel) & 1) != 0
    }

    pub fn quantize_midi_note(&self, midi_note: u8) -> u8 {
        let clamped_note = midi_note.min(127);
        if self.contains_midi_note(clamped_note) {
            return clamped_note;
        }
        for delta in 1u8..=12 {
            if let Some(down) = clamped_note.checked_sub(delta)
                && self.contains_midi_note(down)
            {
                return down;
            }
            if let Some(up) = clamped_note.checked_add(delta)
                && up <= 127
                && self.contains_midi_note(up)
            {
                return up;
            }
        }
        clamped_note
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct HumanizeParams {
    pub pitch_cents_spread: i16,
    pub timing_ms_spread: u16,
    pub formant_drift_cents: i16,
    pub seed: u64,
}

impl Default for HumanizeParams {
    fn default() -> Self {
        Self {
            pitch_cents_spread: 8,
            timing_ms_spread: 6,
            formant_drift_cents: 15,
            seed: 0x0000_564F_4341_4C01,
        }
    }
}

impl HumanizeParams {
    pub fn clamp_valid(&mut self) {
        self.pitch_cents_spread = self
            .pitch_cents_spread
            .clamp(MIN_PITCH_CENTS_SPREAD, MAX_PITCH_CENTS_SPREAD);
        self.timing_ms_spread = self
            .timing_ms_spread
            .clamp(MIN_TIMING_MS_SPREAD, MAX_TIMING_MS_SPREAD);
        self.formant_drift_cents = self
            .formant_drift_cents
            .clamp(MIN_FORMANT_DRIFT_CENTS, MAX_FORMANT_DRIFT_CENTS);
    }

    pub fn clamped(mut self) -> Self {
        self.clamp_valid();
        self
    }

    pub const fn is_valid(&self) -> bool {
        self.pitch_cents_spread >= MIN_PITCH_CENTS_SPREAD
            && self.pitch_cents_spread <= MAX_PITCH_CENTS_SPREAD
            && self.timing_ms_spread <= MAX_TIMING_MS_SPREAD
            && self.formant_drift_cents >= MIN_FORMANT_DRIFT_CENTS
            && self.formant_drift_cents <= MAX_FORMANT_DRIFT_CENTS
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct BreathProtection {
    pub enabled: bool,
    pub sibilance_bypass_q8: u8,
    pub breath_floor_dbfs_q8: i16,
    pub unvoiced_dry_mix_q8: u8,
}

impl Default for BreathProtection {
    fn default() -> Self {
        Self {
            enabled: true,
            sibilance_bypass_q8: 192,
            breath_floor_dbfs_q8: DEFAULT_BREATH_FLOOR_DBFS_Q8,
            unvoiced_dry_mix_q8: 224,
        }
    }
}

impl BreathProtection {
    pub fn clamp_valid(&mut self) {
        self.breath_floor_dbfs_q8 = self
            .breath_floor_dbfs_q8
            .clamp(MIN_BREATH_FLOOR_DBFS_Q8, MAX_BREATH_FLOOR_DBFS_Q8);
    }

    pub fn clamped(mut self) -> Self {
        self.clamp_valid();
        self
    }

    pub const fn is_valid(&self) -> bool {
        self.breath_floor_dbfs_q8 >= MIN_BREATH_FLOOR_DBFS_Q8
            && self.breath_floor_dbfs_q8 <= MAX_BREATH_FLOOR_DBFS_Q8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct HarmonyVoiceConfig {
    pub enabled: bool,
    pub role: VoiceRole,
    pub interval_semitones: i8,
    pub detune_cents: i16,
    pub formant_shift_cents: i16,
    pub throat_length_ratio_q12: u16,
    pub pan_q12: i16,
    pub depth_q12: u16,
    pub gain_dbfs_q8: i16,
    pub micro_delay_ms_q4: u16,
    pub mute: bool,
    pub solo: bool,
}

impl Default for HarmonyVoiceConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            role: VoiceRole::Custom(0),
            interval_semitones: 0,
            detune_cents: 0,
            formant_shift_cents: 0,
            throat_length_ratio_q12: DEFAULT_THROAT_LENGTH_RATIO_Q12,
            pan_q12: 0,
            depth_q12: 1024,
            gain_dbfs_q8: -1536,
            micro_delay_ms_q4: 0,
            mute: false,
            solo: false,
        }
    }
}

impl HarmonyVoiceConfig {
    pub fn clamp_valid(&mut self) {
        self.role.clamp_valid();
        self.interval_semitones = self
            .interval_semitones
            .clamp(MIN_INTERVAL_SEMITONES, MAX_INTERVAL_SEMITONES);
        self.detune_cents = self.detune_cents.clamp(MIN_DETUNE_CENTS, MAX_DETUNE_CENTS);
        self.formant_shift_cents = self
            .formant_shift_cents
            .clamp(MIN_FORMANT_SHIFT_CENTS, MAX_FORMANT_SHIFT_CENTS);
        self.throat_length_ratio_q12 = self
            .throat_length_ratio_q12
            .clamp(MIN_THROAT_LENGTH_RATIO_Q12, MAX_THROAT_LENGTH_RATIO_Q12);
        self.pan_q12 = self.pan_q12.clamp(MIN_PAN_Q12, MAX_PAN_Q12);
        self.depth_q12 = self.depth_q12.clamp(MIN_DEPTH_Q12, MAX_DEPTH_Q12);
        self.gain_dbfs_q8 = self.gain_dbfs_q8.clamp(MIN_GAIN_DBFS_Q8, MAX_GAIN_DBFS_Q8);
        self.micro_delay_ms_q4 = self
            .micro_delay_ms_q4
            .clamp(MIN_MICRO_DELAY_MS_Q4, MAX_MICRO_DELAY_MS_Q4);
    }

    pub fn clamped(mut self) -> Self {
        self.clamp_valid();
        self
    }

    pub const fn is_valid(&self) -> bool {
        let role_ok = match self.role {
            VoiceRole::Custom(slot) => (slot as usize) < MAX_HARMONY_VOICES,
            _ => true,
        };
        role_ok
            && self.interval_semitones >= MIN_INTERVAL_SEMITONES
            && self.interval_semitones <= MAX_INTERVAL_SEMITONES
            && self.detune_cents >= MIN_DETUNE_CENTS
            && self.detune_cents <= MAX_DETUNE_CENTS
            && self.formant_shift_cents >= MIN_FORMANT_SHIFT_CENTS
            && self.formant_shift_cents <= MAX_FORMANT_SHIFT_CENTS
            && self.throat_length_ratio_q12 >= MIN_THROAT_LENGTH_RATIO_Q12
            && self.throat_length_ratio_q12 <= MAX_THROAT_LENGTH_RATIO_Q12
            && self.pan_q12 >= MIN_PAN_Q12
            && self.pan_q12 <= MAX_PAN_Q12
            && self.depth_q12 <= MAX_DEPTH_Q12
            && self.gain_dbfs_q8 >= MIN_GAIN_DBFS_Q8
            && self.gain_dbfs_q8 <= MAX_GAIN_DBFS_Q8
            && self.micro_delay_ms_q4 <= MAX_MICRO_DELAY_MS_Q4
    }

    pub fn throat_ratio_f32(&self) -> f32 {
        f32::from(self.throat_length_ratio_q12) / 4096.0
    }

    pub fn pan_f32(&self) -> f32 {
        f32::from(self.pan_q12) / 4096.0
    }

    pub fn depth_f32(&self) -> f32 {
        f32::from(self.depth_q12) / 4096.0
    }

    pub fn gain_dbfs_f32(&self) -> f32 {
        f32::from(self.gain_dbfs_q8) / 256.0
    }

    pub fn micro_delay_ms_f32(&self) -> f32 {
        f32::from(self.micro_delay_ms_q4) / 16.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VocalHarmonyStudioState {
    pub schema_version: u32,
    pub drive_mode: HarmonyDriveMode,
    pub scale: ScaleConstraint,
    pub humanize: HumanizeParams,
    pub breath_protection: BreathProtection,
    pub dry_wet_q12: u16,
    pub lead_dry_passthrough: bool,
    pub lead_dry_gain_dbfs_q8: i16,
    pub active_preset_id: Option<String>,
    pub voices: BTreeMap<u8, HarmonyVoiceConfig>,
}

impl Default for VocalHarmonyStudioState {
    fn default() -> Self {
        let mut voices = BTreeMap::new();
        for slot in 0..MAX_HARMONY_VOICES as u8 {
            let role = default_role_for_slot(slot);
            voices.insert(
                slot,
                HarmonyVoiceConfig {
                    role,
                    ..HarmonyVoiceConfig::default()
                },
            );
        }
        Self {
            schema_version: VOCAL_HARMONY_SCHEMA_VERSION,
            drive_mode: HarmonyDriveMode::ScaleLock,
            scale: ScaleConstraint::default(),
            humanize: HumanizeParams::default(),
            breath_protection: BreathProtection::default(),
            dry_wet_q12: 2048,
            lead_dry_passthrough: true,
            lead_dry_gain_dbfs_q8: 0,
            active_preset_id: None,
            voices,
        }
    }
}

impl VocalHarmonyStudioState {
    pub fn clamp_valid(&mut self) {
        self.schema_version = VOCAL_HARMONY_SCHEMA_VERSION;
        self.scale.clamp_valid();
        self.humanize.clamp_valid();
        self.breath_protection.clamp_valid();
        self.dry_wet_q12 = self.dry_wet_q12.clamp(MIN_DRY_WET_Q12, MAX_DRY_WET_Q12);
        self.lead_dry_gain_dbfs_q8 = self
            .lead_dry_gain_dbfs_q8
            .clamp(MIN_GAIN_DBFS_Q8, MAX_GAIN_DBFS_Q8);

        let mut normalized = BTreeMap::new();
        for slot in 0..MAX_HARMONY_VOICES as u8 {
            let mut voice = self
                .voices
                .get(&slot)
                .copied()
                .unwrap_or_else(|| HarmonyVoiceConfig {
                    role: default_role_for_slot(slot),
                    ..HarmonyVoiceConfig::default()
                });
            voice.clamp_valid();
            normalized.insert(slot, voice);
        }
        self.voices = normalized;
    }

    pub fn clamped(&self) -> Self {
        let mut copy = self.clone();
        copy.clamp_valid();
        copy
    }

    pub fn is_valid(&self) -> bool {
        if self.schema_version != VOCAL_HARMONY_SCHEMA_VERSION
            || !self.scale.is_valid()
            || !self.humanize.is_valid()
            || !self.breath_protection.is_valid()
            || self.dry_wet_q12 > MAX_DRY_WET_Q12
            || self.lead_dry_gain_dbfs_q8 < MIN_GAIN_DBFS_Q8
            || self.lead_dry_gain_dbfs_q8 > MAX_GAIN_DBFS_Q8
            || self.voices.len() != MAX_HARMONY_VOICES
        {
            return false;
        }
        for slot in 0..MAX_HARMONY_VOICES as u8 {
            let Some(voice) = self.voices.get(&slot) else {
                return false;
            };
            if !voice.is_valid() {
                return false;
            }
        }
        true
    }

    pub fn set_drive_mode(&mut self, mode: HarmonyDriveMode) {
        self.drive_mode = mode;
    }

    pub fn voice(&self, slot: u8) -> Option<&HarmonyVoiceConfig> {
        self.voices.get(&slot)
    }

    pub fn set_voice(
        &mut self,
        slot: u8,
        config: HarmonyVoiceConfig,
    ) -> Result<(), VocalHarmonyError> {
        if usize::from(slot) >= MAX_HARMONY_VOICES {
            return Err(VocalHarmonyError::InvalidVoiceSlot { slot });
        }
        self.voices.insert(slot, config.clamped());
        Ok(())
    }

    pub fn set_voice_mute(&mut self, slot: u8, mute: bool) -> Result<(), VocalHarmonyError> {
        let Some(voice) = self.voices.get_mut(&slot) else {
            return Err(VocalHarmonyError::InvalidVoiceSlot { slot });
        };
        voice.mute = mute;
        Ok(())
    }

    pub fn set_voice_solo(&mut self, slot: u8, solo: bool) -> Result<(), VocalHarmonyError> {
        let Some(voice) = self.voices.get_mut(&slot) else {
            return Err(VocalHarmonyError::InvalidVoiceSlot { slot });
        };
        voice.solo = solo;
        Ok(())
    }

    pub fn any_solo(&self) -> bool {
        self.voices.values().any(|v| v.enabled && v.solo)
    }

    pub fn is_voice_audible(&self, slot: u8) -> bool {
        let Some(voice) = self.voices.get(&slot) else {
            return false;
        };
        if !voice.enabled || voice.mute {
            return false;
        }
        if self.any_solo() {
            return voice.solo;
        }
        true
    }

    pub fn effective_audible_slots(&self) -> Vec<u8> {
        let any_solo = self.any_solo();
        self.voices
            .iter()
            .filter_map(|(&slot, voice)| {
                if voice.enabled && !voice.mute && (!any_solo || voice.solo) {
                    Some(slot)
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn apply_preset(&mut self, preset: &VocalHarmonyPreset) {
        let mut next = preset.state.clamped();
        next.active_preset_id = Some(preset.id.clone());
        *self = next;
    }

    pub fn apply_builtin_preset(
        &mut self,
        preset_id_or_name: &str,
    ) -> Result<(), VocalHarmonyError> {
        let Some(preset) = find_builtin_preset(preset_id_or_name) else {
            return Err(VocalHarmonyError::UnknownPreset {
                preset_id: preset_id_or_name.to_string(),
            });
        };
        self.apply_preset(&preset);
        Ok(())
    }

    pub fn canonical_json(&self) -> Result<String, VocalHarmonyError> {
        encode_vocal_harmony_json(self)
    }

    pub fn fingerprint_fnv1a_64(&self) -> Result<u64, VocalHarmonyError> {
        vocal_harmony_fingerprint(self)
    }

    pub fn to_snapshot(&self) -> Result<VocalHarmonySnapshot, VocalHarmonyError> {
        let canonical = self.clamped();
        let fingerprint = canonical.fingerprint_fnv1a_64()?;
        Ok(VocalHarmonySnapshot {
            schema_version: canonical.schema_version,
            fingerprint_fnv1a_64: fingerprint,
            state: canonical,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VocalHarmonySnapshot {
    pub schema_version: u32,
    pub fingerprint_fnv1a_64: u64,
    pub state: VocalHarmonyStudioState,
}

const fn default_role_for_slot(slot: u8) -> VoiceRole {
    match slot {
        0 => VoiceRole::Soprano,
        1 => VoiceRole::Alto,
        2 => VoiceRole::Tenor,
        3 => VoiceRole::Bass,
        4 => VoiceRole::DoubleHigh,
        5 => VoiceRole::DoubleLow,
        other => VoiceRole::Custom(other),
    }
}
