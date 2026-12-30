use serde::{Deserialize, Serialize};

use super::types::{
    MAX_FORMANT_SHIFT_CENTS, MAX_GAIN_DB_Q8, MIN_FORMANT_SHIFT_CENTS, MIN_GAIN_DB_Q8,
    VOCAL_HARMONY_VOICE_COUNT,
};

pub const MIN_INTERVAL_SEMITONES: i8 = -24;
pub const MAX_INTERVAL_SEMITONES: i8 = 24;
pub const MIN_SCALE_DEGREE_OFFSET: i8 = -14;
pub const MAX_SCALE_DEGREE_OFFSET: i8 = 14;
pub const MIN_PAN_Q12: i16 = -4096;
pub const MAX_PAN_Q12: i16 = 4096;
pub const MAX_MICRO_DELAY_MS_Q4: u16 = 1600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum HarmonyVoiceRole {
    High,
    Mid,
    Tenor,
    Low,
    Custom,
}

impl HarmonyVoiceRole {
    pub const fn discriminant_u8(self) -> u8 {
        match self {
            Self::High => 0,
            Self::Mid => 1,
            Self::Tenor => 2,
            Self::Low => 3,
            Self::Custom => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarmonyVoiceSlotConfig {
    pub enabled: bool,
    pub role: HarmonyVoiceRole,
    pub interval_semitones: i8,
    pub scale_degree_offset: i8,
    pub formant_shift_cents: i16,
    pub gain_db_q8: i16,
    pub pan_q12: i16,
    pub micro_delay_ms_q4: u16,
    pub mute: bool,
    pub solo: bool,
}

impl HarmonyVoiceSlotConfig {
    pub fn for_role(role: HarmonyVoiceRole) -> Self {
        match role {
            HarmonyVoiceRole::High => Self {
                enabled: false,
                role,
                interval_semitones: 4,
                scale_degree_offset: 2,
                formant_shift_cents: 80,
                gain_db_q8: -1536,
                pan_q12: -1638,
                micro_delay_ms_q4: 96,
                mute: false,
                solo: false,
            },
            HarmonyVoiceRole::Mid => Self {
                enabled: false,
                role,
                interval_semitones: 7,
                scale_degree_offset: 4,
                formant_shift_cents: 30,
                gain_db_q8: -1536,
                pan_q12: 1638,
                micro_delay_ms_q4: 128,
                mute: false,
                solo: false,
            },
            HarmonyVoiceRole::Tenor => Self {
                enabled: false,
                role,
                interval_semitones: -5,
                scale_degree_offset: -3,
                formant_shift_cents: -60,
                gain_db_q8: -1792,
                pan_q12: -2457,
                micro_delay_ms_q4: 160,
                mute: false,
                solo: false,
            },
            HarmonyVoiceRole::Low => Self {
                enabled: false,
                role,
                interval_semitones: -12,
                scale_degree_offset: -7,
                formant_shift_cents: -120,
                gain_db_q8: -2048,
                pan_q12: 2457,
                micro_delay_ms_q4: 192,
                mute: false,
                solo: false,
            },
            HarmonyVoiceRole::Custom => Self {
                enabled: false,
                role,
                interval_semitones: 0,
                scale_degree_offset: 0,
                formant_shift_cents: 0,
                gain_db_q8: -1536,
                pan_q12: 0,
                micro_delay_ms_q4: 0,
                mute: false,
                solo: false,
            },
        }
    }

    pub fn clamp_valid(&mut self) {
        self.interval_semitones = self
            .interval_semitones
            .clamp(MIN_INTERVAL_SEMITONES, MAX_INTERVAL_SEMITONES);
        self.scale_degree_offset = self
            .scale_degree_offset
            .clamp(MIN_SCALE_DEGREE_OFFSET, MAX_SCALE_DEGREE_OFFSET);
        self.formant_shift_cents = self
            .formant_shift_cents
            .clamp(MIN_FORMANT_SHIFT_CENTS, MAX_FORMANT_SHIFT_CENTS);
        self.gain_db_q8 = self.gain_db_q8.clamp(MIN_GAIN_DB_Q8, MAX_GAIN_DB_Q8);
        self.pan_q12 = self.pan_q12.clamp(MIN_PAN_Q12, MAX_PAN_Q12);
        self.micro_delay_ms_q4 = self.micro_delay_ms_q4.min(MAX_MICRO_DELAY_MS_Q4);
    }
}

impl Default for HarmonyVoiceSlotConfig {
    fn default() -> Self {
        Self::for_role(HarmonyVoiceRole::Custom)
    }
}

pub fn default_harmony_voices() -> [HarmonyVoiceSlotConfig; VOCAL_HARMONY_VOICE_COUNT] {
    [
        HarmonyVoiceSlotConfig::for_role(HarmonyVoiceRole::High),
        HarmonyVoiceSlotConfig::for_role(HarmonyVoiceRole::Mid),
        HarmonyVoiceSlotConfig::for_role(HarmonyVoiceRole::Tenor),
        HarmonyVoiceSlotConfig::for_role(HarmonyVoiceRole::Low),
    ]
}

pub fn effective_voice_audible_in_slots(
    voices: &[HarmonyVoiceSlotConfig; VOCAL_HARMONY_VOICE_COUNT],
    voice_idx: usize,
) -> bool {
    let Some(voice) = voices.get(voice_idx) else {
        return false;
    };
    if !voice.enabled || voice.mute {
        return false;
    }
    let any_enabled_solo = voices.iter().any(|slot| slot.enabled && slot.solo);
    if any_enabled_solo { voice.solo } else { true }
}
