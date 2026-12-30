use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::AudioAssetId;

use super::error::InstrumentBuilderError;

pub const INSTRUMENT_BUILDER_EXTENSION_KEY: &str = "instrument_builder_v1";
pub const INSTRUMENT_BUILDER_SCHEMA_VERSION: u32 = 1;
pub const MAX_KEYZONES: usize = 512;
pub const MAX_KEYSWITCH_GROUPS: usize = 32;
pub const MAX_AUTOSAMPLE_STEPS: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ZoneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct KeyswitchGroupId(pub u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ZoneTriggerKind {
    Attack,
    Release,
    First,
    Legato,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoundRobinPolicy {
    Off,
    Cycle,
    PingPong,
    DeterministicRandom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZoneLoopMode {
    NoLoop,
    OneShot,
    LoopContinuous,
    LoopSustain,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ZoneLoopSpec {
    pub mode: ZoneLoopMode,
    pub sample_start_frame: u64,
    pub sample_end_frame: u64,
    pub loop_start_frame: u64,
    pub loop_end_frame: u64,
    pub crossfade_frames: u32,
    pub seam_correlation: f32,
}

impl Default for ZoneLoopSpec {
    fn default() -> Self {
        Self {
            mode: ZoneLoopMode::NoLoop,
            sample_start_frame: 0,
            sample_end_frame: 0,
            loop_start_frame: 0,
            loop_end_frame: 0,
            crossfade_frames: 0,
            seam_correlation: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyzoneEntry {
    pub id: ZoneId,
    pub label_zh: String,
    pub asset_id: AudioAssetId,
    pub sample_rel_path: String,
    pub root_key: u8,
    pub low_key: u8,
    pub high_key: u8,
    pub low_vel: u8,
    pub high_vel: u8,
    pub round_robin_group: u8,
    pub round_robin_index: u8,
    pub round_robin_total: u8,
    pub trigger_kind: ZoneTriggerKind,
    pub keyswitch_group: Option<KeyswitchGroupId>,
    pub tune_cents: i16,
    pub volume_db: f32,
    pub pan: f32,
    pub loop_spec: ZoneLoopSpec,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyswitchGroupSpec {
    pub id: KeyswitchGroupId,
    pub name_zh: String,
    pub trigger_midi_key: u8,
    pub color_slot: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AutoSamplerScanPlan {
    pub instrument_name_zh: String,
    pub low_midi_key: u8,
    pub high_midi_key: u8,
    pub pitch_step_semitones: u8,
    pub velocity_layers: Vec<u8>,
    pub round_robin_takes: u8,
    pub capture_release_triggers: bool,
    pub sustain_duration_ms: u32,
    pub release_tail_ms: u32,
    pub pre_roll_ms: u32,
    pub auto_trim_silence_db: f32,
    pub auto_detect_loop: bool,
    pub auto_yin_tune: bool,
}

impl Default for AutoSamplerScanPlan {
    fn default() -> Self {
        Self {
            instrument_name_zh: String::from("默认采样乐器"),
            low_midi_key: 36,
            high_midi_key: 84,
            pitch_step_semitones: 6,
            velocity_layers: vec![64, 127],
            round_robin_takes: 1,
            capture_release_triggers: false,
            sustain_duration_ms: 2000,
            release_tail_ms: 1000,
            pre_roll_ms: 50,
            auto_trim_silence_db: -60.0,
            auto_detect_loop: true,
            auto_yin_tune: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoSamplerCaptureJob {
    pub job_index: u16,
    pub midi_key: u8,
    pub low_key: u8,
    pub high_key: u8,
    pub velocity: u8,
    pub low_vel: u8,
    pub high_vel: u8,
    pub round_robin_index: u8,
    pub is_release_take: bool,
    pub sustain_ms: u32,
    pub tail_ms: u32,
    pub suggested_filename: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZoneOverlap {
    pub first_zone: ZoneId,
    pub second_zone: ZoneId,
    pub low_key: u8,
    pub high_key: u8,
    pub low_vel: u8,
    pub high_vel: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstrumentBuilderDocument {
    pub schema_version: u32,
    pub instrument_name_zh: String,
    pub round_robin_policy: RoundRobinPolicy,
    pub keyswitch_low_key: u8,
    pub keyswitch_high_key: u8,
    pub default_keyswitch_group: Option<KeyswitchGroupId>,
    pub keyswitch_groups: BTreeMap<KeyswitchGroupId, KeyswitchGroupSpec>,
    pub zones: BTreeMap<ZoneId, KeyzoneEntry>,
    pub scan_plan: AutoSamplerScanPlan,
    pub macro_params: BTreeMap<String, f64>,
}

impl Default for InstrumentBuilderDocument {
    fn default() -> Self {
        Self {
            schema_version: INSTRUMENT_BUILDER_SCHEMA_VERSION,
            instrument_name_zh: String::from("默认采样乐器"),
            round_robin_policy: RoundRobinPolicy::Off,
            keyswitch_low_key: 0,
            keyswitch_high_key: 0,
            default_keyswitch_group: None,
            keyswitch_groups: BTreeMap::new(),
            zones: BTreeMap::new(),
            scan_plan: AutoSamplerScanPlan::default(),
            macro_params: BTreeMap::new(),
        }
    }
}

pub fn validate_keyzone(
    zone: &KeyzoneEntry,
    keyswitch_groups: &BTreeMap<KeyswitchGroupId, KeyswitchGroupSpec>,
) -> Result<(), InstrumentBuilderError> {
    if zone.root_key > 127 {
        return Err(InstrumentBuilderError::InvalidRootKey(zone.root_key));
    }
    if zone.low_key > 127 || zone.high_key > 127 || zone.low_key > zone.high_key {
        return Err(InstrumentBuilderError::InvalidKeyRange {
            low: zone.low_key,
            high: zone.high_key,
        });
    }
    if zone.low_vel > 127 || zone.high_vel > 127 || zone.low_vel > zone.high_vel {
        return Err(InstrumentBuilderError::InvalidVelocityRange {
            low: zone.low_vel,
            high: zone.high_vel,
        });
    }
    if zone.round_robin_total > 0
        && (zone.round_robin_index == 0 || zone.round_robin_index > zone.round_robin_total)
    {
        return Err(InstrumentBuilderError::InvalidRoundRobin {
            index: zone.round_robin_index,
            total: zone.round_robin_total,
        });
    }
    if let Some(ks_id) = zone.keyswitch_group
        && !keyswitch_groups.contains_key(&ks_id)
    {
        return Err(InstrumentBuilderError::UnknownKeyswitchGroup(ks_id.0));
    }
    if !zone.volume_db.is_finite() {
        return Err(InstrumentBuilderError::NonFiniteFloat {
            field: format!("zones.{}.volume_db", zone.id.0),
        });
    }
    if !zone.pan.is_finite() {
        return Err(InstrumentBuilderError::NonFiniteFloat {
            field: format!("zones.{}.pan", zone.id.0),
        });
    }
    if !zone.loop_spec.seam_correlation.is_finite() {
        return Err(InstrumentBuilderError::NonFiniteFloat {
            field: format!("zones.{}.loop_spec.seam_correlation", zone.id.0),
        });
    }
    if zone.loop_spec.sample_end_frame > 0
        && zone.loop_spec.sample_start_frame > zone.loop_spec.sample_end_frame
    {
        return Err(InstrumentBuilderError::InvalidLoopSpec {
            zone_id: zone.id.0,
            reason: String::from("sample_start_frame exceeds sample_end_frame"),
        });
    }
    if matches!(
        zone.loop_spec.mode,
        ZoneLoopMode::LoopContinuous | ZoneLoopMode::LoopSustain
    ) && zone.loop_spec.loop_end_frame <= zone.loop_spec.loop_start_frame
    {
        return Err(InstrumentBuilderError::InvalidLoopSpec {
            zone_id: zone.id.0,
            reason: String::from("loop_end_frame must exceed loop_start_frame"),
        });
    }
    Ok(())
}

impl InstrumentBuilderDocument {
    pub fn validate(&self) -> Result<(), InstrumentBuilderError> {
        if self.schema_version != INSTRUMENT_BUILDER_SCHEMA_VERSION {
            return Err(InstrumentBuilderError::SchemaVersionMismatch {
                expected: INSTRUMENT_BUILDER_SCHEMA_VERSION,
                found: self.schema_version,
            });
        }
        if self.zones.len() > MAX_KEYZONES {
            return Err(InstrumentBuilderError::TooManyKeyzones {
                count: self.zones.len(),
                max: MAX_KEYZONES,
            });
        }
        if self.keyswitch_groups.len() > MAX_KEYSWITCH_GROUPS {
            return Err(InstrumentBuilderError::TooManyKeyswitchGroups {
                count: self.keyswitch_groups.len(),
                max: MAX_KEYSWITCH_GROUPS,
            });
        }
        if self.keyswitch_low_key > 127
            || self.keyswitch_high_key > 127
            || self.keyswitch_low_key > self.keyswitch_high_key
        {
            return Err(InstrumentBuilderError::InvalidKeyswitchRange {
                low: self.keyswitch_low_key,
                high: self.keyswitch_high_key,
            });
        }
        if let Some(default_ks) = self.default_keyswitch_group
            && !self.keyswitch_groups.contains_key(&default_ks)
        {
            return Err(InstrumentBuilderError::UnknownKeyswitchGroup(default_ks.0));
        }
        for spec in self.keyswitch_groups.values() {
            if spec.trigger_midi_key > 127 {
                return Err(InstrumentBuilderError::InvalidMidiKey(
                    spec.trigger_midi_key,
                ));
            }
        }
        for zone in self.zones.values() {
            validate_keyzone(zone, &self.keyswitch_groups)?;
        }
        for (name, value) in &self.macro_params {
            if !value.is_finite() {
                return Err(InstrumentBuilderError::NonFiniteFloat {
                    field: format!("macro_params.{name}"),
                });
            }
        }
        super::autosampler_plan::validate_scan_plan(&self.scan_plan)?;
        Ok(())
    }

    pub fn content_sha256(&self) -> Result<String, InstrumentBuilderError> {
        let encoded = serde_json::to_vec(self)
            .map_err(|err| InstrumentBuilderError::Serialization(err.to_string()))?;
        Ok(crate::bundle::sha256_hex(&encoded))
    }
}
