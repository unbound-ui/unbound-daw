use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::persistence::VOCAL_HARMONY_SCHEMA_VERSION;
use super::types::{
    BreathProtection, DEFAULT_THROAT_LENGTH_RATIO_Q12, HarmonyDriveMode, HarmonyVoiceConfig,
    HumanizeParams, MAJOR_SCALE_MASK_12, MAX_HARMONY_VOICES, ScaleConstraint,
    VocalHarmonyStudioState, VoiceRole,
};

pub const PRESET_ID_SATB_CHORALE: &str = "satb_chorale";
pub const PRESET_ID_MODERN_POP_DOUBLE: &str = "modern_pop_double";
pub const PRESET_ID_EIGHT_VOICE_WIDE_CHOIR: &str = "eight_voice_wide_choir";
pub const PRESET_ID_GENDER_FORMANT_SWAP: &str = "gender_formant_swap";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VocalHarmonyPreset {
    pub id: String,
    pub name: String,
    pub description: String,
    pub state: VocalHarmonyStudioState,
}

pub fn builtin_presets() -> Vec<VocalHarmonyPreset> {
    vec![
        preset_satb_chorale(),
        preset_modern_pop_double(),
        preset_eight_voice_wide_choir(),
        preset_gender_formant_swap(),
    ]
}

pub fn find_builtin_preset(id_or_name: &str) -> Option<VocalHarmonyPreset> {
    builtin_presets()
        .into_iter()
        .find(|preset| preset.id == id_or_name || preset.name == id_or_name)
}

fn build_voice_map(active: &[(u8, HarmonyVoiceConfig)]) -> BTreeMap<u8, HarmonyVoiceConfig> {
    let mut map = BTreeMap::new();
    for slot in 0..MAX_HARMONY_VOICES as u8 {
        map.insert(
            slot,
            HarmonyVoiceConfig {
                enabled: false,
                role: VoiceRole::Custom(slot),
                ..HarmonyVoiceConfig::default()
            },
        );
    }
    for &(slot, cfg) in active {
        if usize::from(slot) < MAX_HARMONY_VOICES {
            map.insert(slot, cfg.clamped());
        }
    }
    map
}

fn preset_satb_chorale() -> VocalHarmonyPreset {
    let voices = build_voice_map(&[
        (
            0,
            HarmonyVoiceConfig {
                enabled: true,
                role: VoiceRole::Soprano,
                interval_semitones: 4,
                detune_cents: 4,
                formant_shift_cents: 120,
                throat_length_ratio_q12: 3891,
                pan_q12: -1800,
                depth_q12: 1400,
                gain_dbfs_q8: -1024,
                micro_delay_ms_q4: 96,
                mute: false,
                solo: false,
            },
        ),
        (
            1,
            HarmonyVoiceConfig {
                enabled: true,
                role: VoiceRole::Alto,
                interval_semitones: 0,
                detune_cents: -5,
                formant_shift_cents: 40,
                throat_length_ratio_q12: 4014,
                pan_q12: -700,
                depth_q12: 1650,
                gain_dbfs_q8: -1152,
                micro_delay_ms_q4: 128,
                mute: false,
                solo: false,
            },
        ),
        (
            2,
            HarmonyVoiceConfig {
                enabled: true,
                role: VoiceRole::Tenor,
                interval_semitones: -5,
                detune_cents: 5,
                formant_shift_cents: -140,
                throat_length_ratio_q12: 4383,
                pan_q12: 700,
                depth_q12: 1750,
                gain_dbfs_q8: -1152,
                micro_delay_ms_q4: 160,
                mute: false,
                solo: false,
            },
        ),
        (
            3,
            HarmonyVoiceConfig {
                enabled: true,
                role: VoiceRole::Bass,
                interval_semitones: -12,
                detune_cents: -4,
                formant_shift_cents: -260,
                throat_length_ratio_q12: 4710,
                pan_q12: 1800,
                depth_q12: 2048,
                gain_dbfs_q8: -1280,
                micro_delay_ms_q4: 192,
                mute: false,
                solo: false,
            },
        ),
    ]);

    let mut state = VocalHarmonyStudioState {
        schema_version: VOCAL_HARMONY_SCHEMA_VERSION,
        drive_mode: HarmonyDriveMode::AutoSatbSolver,
        scale: ScaleConstraint::new(0, MAJOR_SCALE_MASK_12),
        humanize: HumanizeParams {
            pitch_cents_spread: 10,
            timing_ms_spread: 10,
            formant_drift_cents: 20,
            seed: 0x0000_5341_5442_0001,
        },
        breath_protection: BreathProtection::default(),
        dry_wet_q12: 2458,
        lead_dry_passthrough: true,
        lead_dry_gain_dbfs_q8: -256,
        active_preset_id: Some(PRESET_ID_SATB_CHORALE.to_string()),
        voices,
    };
    state.clamp_valid();

    VocalHarmonyPreset {
        id: PRESET_ID_SATB_CHORALE.to_string(),
        name: "四部圣咏 SATB".to_string(),
        description: "经典女高/女低/男高/男低四部合唱声像布局与 SATB 声部导进".to_string(),
        state,
    }
}

fn preset_modern_pop_double() -> VocalHarmonyPreset {
    let voices = build_voice_map(&[
        (
            0,
            HarmonyVoiceConfig {
                enabled: true,
                role: VoiceRole::DoubleHigh,
                interval_semitones: 0,
                detune_cents: -9,
                formant_shift_cents: 60,
                throat_length_ratio_q12: 3973,
                pan_q12: -3276,
                depth_q12: 640,
                gain_dbfs_q8: -1536,
                micro_delay_ms_q4: 144,
                mute: false,
                solo: false,
            },
        ),
        (
            1,
            HarmonyVoiceConfig {
                enabled: true,
                role: VoiceRole::DoubleLow,
                interval_semitones: 0,
                detune_cents: 9,
                formant_shift_cents: -60,
                throat_length_ratio_q12: 4219,
                pan_q12: 3276,
                depth_q12: 640,
                gain_dbfs_q8: -1536,
                micro_delay_ms_q4: 208,
                mute: false,
                solo: false,
            },
        ),
        (
            2,
            HarmonyVoiceConfig {
                enabled: true,
                role: VoiceRole::Soprano,
                interval_semitones: 12,
                detune_cents: 6,
                formant_shift_cents: 180,
                throat_length_ratio_q12: 3809,
                pan_q12: -2048,
                depth_q12: 1280,
                gain_dbfs_q8: -2560,
                micro_delay_ms_q4: 176,
                mute: false,
                solo: false,
            },
        ),
    ]);

    let mut state = VocalHarmonyStudioState {
        schema_version: VOCAL_HARMONY_SCHEMA_VERSION,
        drive_mode: HarmonyDriveMode::FixedInterval,
        scale: ScaleConstraint::new(0, MAJOR_SCALE_MASK_12),
        humanize: HumanizeParams {
            pitch_cents_spread: 7,
            timing_ms_spread: 8,
            formant_drift_cents: 12,
            seed: 0x0000_504F_5044_0002,
        },
        breath_protection: BreathProtection {
            enabled: true,
            sibilance_bypass_q8: 220,
            breath_floor_dbfs_q8: -11008,
            unvoiced_dry_mix_q8: 240,
        },
        dry_wet_q12: 1638,
        lead_dry_passthrough: true,
        lead_dry_gain_dbfs_q8: 0,
        active_preset_id: Some(PRESET_ID_MODERN_POP_DOUBLE.to_string()),
        voices,
    };
    state.clamp_valid();

    VocalHarmonyPreset {
        id: PRESET_ID_MODERN_POP_DOUBLE.to_string(),
        name: "现代流行双轨加厚".to_string(),
        description: "左右宽声像微音分加厚叠录与轻度高八度空气声部".to_string(),
        state,
    }
}

fn preset_eight_voice_wide_choir() -> VocalHarmonyPreset {
    let voices = build_voice_map(&[
        (
            0,
            HarmonyVoiceConfig {
                enabled: true,
                role: VoiceRole::Soprano,
                interval_semitones: 12,
                detune_cents: 8,
                formant_shift_cents: 220,
                throat_length_ratio_q12: 3768,
                pan_q12: -3686,
                depth_q12: 1600,
                gain_dbfs_q8: -2048,
                micro_delay_ms_q4: 112,
                mute: false,
                solo: false,
            },
        ),
        (
            1,
            HarmonyVoiceConfig {
                enabled: true,
                role: VoiceRole::Soprano,
                interval_semitones: 7,
                detune_cents: -7,
                formant_shift_cents: 150,
                throat_length_ratio_q12: 3891,
                pan_q12: -2662,
                depth_q12: 1850,
                gain_dbfs_q8: -1792,
                micro_delay_ms_q4: 160,
                mute: false,
                solo: false,
            },
        ),
        (
            2,
            HarmonyVoiceConfig {
                enabled: true,
                role: VoiceRole::Alto,
                interval_semitones: 4,
                detune_cents: 6,
                formant_shift_cents: 80,
                throat_length_ratio_q12: 4014,
                pan_q12: -1638,
                depth_q12: 2048,
                gain_dbfs_q8: -1536,
                micro_delay_ms_q4: 208,
                mute: false,
                solo: false,
            },
        ),
        (
            3,
            HarmonyVoiceConfig {
                enabled: true,
                role: VoiceRole::DoubleHigh,
                interval_semitones: 0,
                detune_cents: -10,
                formant_shift_cents: 30,
                throat_length_ratio_q12: DEFAULT_THROAT_LENGTH_RATIO_Q12,
                pan_q12: -614,
                depth_q12: 1200,
                gain_dbfs_q8: -1408,
                micro_delay_ms_q4: 128,
                mute: false,
                solo: false,
            },
        ),
        (
            4,
            HarmonyVoiceConfig {
                enabled: true,
                role: VoiceRole::DoubleLow,
                interval_semitones: 0,
                detune_cents: 10,
                formant_shift_cents: -40,
                throat_length_ratio_q12: 4178,
                pan_q12: 614,
                depth_q12: 1200,
                gain_dbfs_q8: -1408,
                micro_delay_ms_q4: 176,
                mute: false,
                solo: false,
            },
        ),
        (
            5,
            HarmonyVoiceConfig {
                enabled: true,
                role: VoiceRole::Tenor,
                interval_semitones: -5,
                detune_cents: -6,
                formant_shift_cents: -120,
                throat_length_ratio_q12: 4383,
                pan_q12: 1638,
                depth_q12: 2200,
                gain_dbfs_q8: -1536,
                micro_delay_ms_q4: 240,
                mute: false,
                solo: false,
            },
        ),
        (
            6,
            HarmonyVoiceConfig {
                enabled: true,
                role: VoiceRole::Bass,
                interval_semitones: -8,
                detune_cents: 7,
                formant_shift_cents: -200,
                throat_length_ratio_q12: 4588,
                pan_q12: 2662,
                depth_q12: 2560,
                gain_dbfs_q8: -1792,
                micro_delay_ms_q4: 288,
                mute: false,
                solo: false,
            },
        ),
        (
            7,
            HarmonyVoiceConfig {
                enabled: true,
                role: VoiceRole::Bass,
                interval_semitones: -12,
                detune_cents: -8,
                formant_shift_cents: -280,
                throat_length_ratio_q12: 4915,
                pan_q12: 3686,
                depth_q12: 2867,
                gain_dbfs_q8: -2048,
                micro_delay_ms_q4: 336,
                mute: false,
                solo: false,
            },
        ),
    ]);

    let mut state = VocalHarmonyStudioState {
        schema_version: VOCAL_HARMONY_SCHEMA_VERSION,
        drive_mode: HarmonyDriveMode::ScaleLock,
        scale: ScaleConstraint::new(0, MAJOR_SCALE_MASK_12),
        humanize: HumanizeParams {
            pitch_cents_spread: 14,
            timing_ms_spread: 16,
            formant_drift_cents: 32,
            seed: 0x0000_4348_4F49_0003,
        },
        breath_protection: BreathProtection::default(),
        dry_wet_q12: 2867,
        lead_dry_passthrough: true,
        lead_dry_gain_dbfs_q8: -512,
        active_preset_id: Some(PRESET_ID_EIGHT_VOICE_WIDE_CHOIR.to_string()),
        voices,
    };
    state.clamp_valid();

    VocalHarmonyPreset {
        id: PRESET_ID_EIGHT_VOICE_WIDE_CHOIR.to_string(),
        name: "八声部宽幅合唱".to_string(),
        description: "八声部全开弧形合唱舞台与分层纵深扩散".to_string(),
        state,
    }
}

fn preset_gender_formant_swap() -> VocalHarmonyPreset {
    let voices = build_voice_map(&[
        (
            0,
            HarmonyVoiceConfig {
                enabled: true,
                role: VoiceRole::Soprano,
                interval_semitones: 4,
                detune_cents: 3,
                formant_shift_cents: 450,
                throat_length_ratio_q12: 3195,
                pan_q12: -2252,
                depth_q12: 1024,
                gain_dbfs_q8: -1024,
                micro_delay_ms_q4: 112,
                mute: false,
                solo: false,
            },
        ),
        (
            1,
            HarmonyVoiceConfig {
                enabled: true,
                role: VoiceRole::Bass,
                interval_semitones: -5,
                detune_cents: -3,
                formant_shift_cents: -450,
                throat_length_ratio_q12: 5243,
                pan_q12: 2252,
                depth_q12: 1280,
                gain_dbfs_q8: -1024,
                micro_delay_ms_q4: 144,
                mute: false,
                solo: false,
            },
        ),
    ]);

    let mut state = VocalHarmonyStudioState {
        schema_version: VOCAL_HARMONY_SCHEMA_VERSION,
        drive_mode: HarmonyDriveMode::ScaleLock,
        scale: ScaleConstraint::new(0, MAJOR_SCALE_MASK_12),
        humanize: HumanizeParams {
            pitch_cents_spread: 6,
            timing_ms_spread: 7,
            formant_drift_cents: 18,
            seed: 0x0000_464F_524D_0004,
        },
        breath_protection: BreathProtection::default(),
        dry_wet_q12: 2252,
        lead_dry_passthrough: true,
        lead_dry_gain_dbfs_q8: 0,
        active_preset_id: Some(PRESET_ID_GENDER_FORMANT_SWAP.to_string()),
        voices,
    };
    state.clamp_valid();

    VocalHarmonyPreset {
        id: PRESET_ID_GENDER_FORMANT_SWAP.to_string(),
        name: "男女声部共振峰互换".to_string(),
        description: "反向共振峰偏移与咽喉长度塑形构建男女二重声部对比".to_string(),
        state,
    }
}
