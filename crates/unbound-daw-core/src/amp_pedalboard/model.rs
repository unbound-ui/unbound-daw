use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::TrackId;
use crate::model::Project;

pub const AMP_PEDALBOARD_EXTENSION_KEY: &str = "amp_pedalboard_v1";

pub const MAX_PEDAL_SLOTS: usize = 8;
pub const MAX_PEDAL_PARAMS: usize = 8;

pub const MIN_NORM_PARAM: f64 = 0.0;
pub const MAX_NORM_PARAM: f64 = 1.0;

pub const MIN_MASTER_VOLUME_DB: f64 = -48.0;
pub const MAX_MASTER_VOLUME_DB: f64 = 12.0;

pub const MIN_GATE_THRESHOLD_DB: f64 = -90.0;
pub const MAX_GATE_THRESHOLD_DB: f64 = -10.0;

pub const MIN_GATE_RELEASE_MS: f64 = 5.0;
pub const MAX_GATE_RELEASE_MS: f64 = 500.0;

pub const MIN_TIGHT_HPF_HZ: f64 = 20.0;
pub const MAX_TIGHT_HPF_HZ: f64 = 250.0;

pub const MIN_MIC_AXIS_OFFSET: f64 = 0.0;
pub const MAX_MIC_AXIS_OFFSET: f64 = 1.0;

pub const MIN_MIC_DISTANCE_CM: f64 = 2.0;
pub const MAX_MIC_DISTANCE_CM: f64 = 40.0;

pub const MIN_MIC_ANGLE_DEG: f64 = 0.0;
pub const MAX_MIC_ANGLE_DEG: f64 = 45.0;

pub const MIN_MIC_DELAY_MS: f64 = 0.0;
pub const MAX_MIC_DELAY_MS: f64 = 5.0;

pub const MIN_MIC_BLEND: f64 = 0.0;
pub const MAX_MIC_BLEND: f64 = 1.0;

pub const MAX_CUSTOM_IR_FILE_BYTES: u64 = 4 * 1024 * 1024;
pub const MIN_CUSTOM_IR_DURATION_MS: f64 = 1.0;
pub const MAX_CUSTOM_IR_DURATION_MS: f64 = 500.0;
pub const MIN_CUSTOM_IR_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_CUSTOM_IR_SAMPLE_RATE_HZ: u32 = 384_000;
pub const MIN_CUSTOM_IR_CHANNELS: u16 = 1;
pub const MAX_CUSTOM_IR_CHANNELS: u16 = 2;

pub const MIN_DRY_WET_MIX: f64 = 0.0;
pub const MAX_DRY_WET_MIX: f64 = 1.0;

pub const MIN_OUTPUT_GAIN_DB: f64 = -24.0;
pub const MAX_OUTPUT_GAIN_DB: f64 = 24.0;

pub const MAX_PRESET_NAME_LEN: usize = 64;
pub const MAX_PRESET_TAG_LEN: usize = 32;
pub const MAX_PRESET_TAGS: usize = 8;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum AmpPedalboardError {
    #[error("track {0:?} not found in project")]
    TrackNotFound(TrackId),
    #[error("invalid amp_pedalboard extension payload: {reason}")]
    InvalidExtensionPayload { reason: String },
    #[error("parameter `{field}` must be finite, got {value}")]
    NonFiniteParameter { field: String, value: f64 },
    #[error("parameter `{field}` value {value} out of range [{min}, {max}]")]
    ParameterOutOfRange {
        field: String,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("pedalboard slot limit exceeded (max {max_slots})")]
    PedalSlotLimitExceeded { max_slots: usize },
    #[error("pedalboard slot index {index} out of bounds for length {len}")]
    PedalSlotOutOfBounds { index: usize, len: usize },
    #[error("duplicate pedal slot id {slot_id:?}")]
    DuplicatePedalSlotId { slot_id: PedalSlotId },
    #[error("pedal slot id {slot_id:?} not found")]
    PedalSlotNotFound { slot_id: PedalSlotId },
    #[error("invalid parameter key `{key}` for pedal kind `{pedal_kind:?}`")]
    InvalidPedalParamKey { pedal_kind: PedalKind, key: String },
    #[error("invalid custom impulse response metadata: {reason}")]
    InvalidCustomIrMetadata { reason: String },
    #[error("factory amp preset `{preset_id}` not found")]
    PresetNotFound { preset_id: String },
    #[error("invalid preset metadata: {reason}")]
    InvalidPresetMetadata { reason: String },
    #[error("field `{field}` must not be empty")]
    EmptyStringField { field: String },
    #[error("pedal slot id allocator overflowed u64::MAX")]
    SlotIdOverflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PedalSlotId(u64);

impl PedalSlotId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AmpTopology {
    AmericanClean,
    BritishCrunch,
    ModernLead,
    ClassicBassDi,
}

impl AmpTopology {
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::AmericanClean => "美式清音",
            Self::BritishCrunch => "英式过载",
            Self::ModernLead => "现代高增益",
            Self::ClassicBassDi => "经典贝斯直录",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OversamplingFactor {
    X1,
    X4,
    X8,
}

impl OversamplingFactor {
    pub const fn factor(self) -> u8 {
        match self {
            Self::X1 => 1,
            Self::X4 => 4,
            Self::X8 => 8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NoiseGateSpec {
    pub enabled: bool,
    pub threshold_db: f64,
    pub release_ms: f64,
}

impl Default for NoiseGateSpec {
    fn default() -> Self {
        Self {
            enabled: false,
            threshold_db: -60.0,
            release_ms: 80.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AmpHeadSpec {
    pub topology: AmpTopology,
    pub oversampling: OversamplingFactor,
    pub bypassed: bool,
    pub bright_cap: bool,
    pub input_gain: f64,
    pub tight_hpf_hz: f64,
    pub bass: f64,
    pub mid: f64,
    pub treble: f64,
    pub presence: f64,
    pub depth: f64,
    pub sag: f64,
    pub master_volume_db: f64,
    pub noise_gate: NoiseGateSpec,
}

impl AmpHeadSpec {
    pub fn for_topology(topology: AmpTopology) -> Self {
        match topology {
            AmpTopology::AmericanClean => Self {
                topology,
                oversampling: OversamplingFactor::X4,
                bypassed: false,
                bright_cap: true,
                input_gain: 0.32,
                tight_hpf_hz: 45.0,
                bass: 0.52,
                mid: 0.44,
                treble: 0.62,
                presence: 0.55,
                depth: 0.48,
                sag: 0.25,
                master_volume_db: 0.0,
                noise_gate: NoiseGateSpec::default(),
            },
            AmpTopology::BritishCrunch => Self {
                topology,
                oversampling: OversamplingFactor::X4,
                bypassed: false,
                bright_cap: false,
                input_gain: 0.62,
                tight_hpf_hz: 80.0,
                bass: 0.48,
                mid: 0.66,
                treble: 0.58,
                presence: 0.62,
                depth: 0.45,
                sag: 0.42,
                master_volume_db: -1.5,
                noise_gate: NoiseGateSpec {
                    enabled: true,
                    threshold_db: -62.0,
                    release_ms: 90.0,
                },
            },
            AmpTopology::ModernLead => Self {
                topology,
                oversampling: OversamplingFactor::X8,
                bypassed: false,
                bright_cap: false,
                input_gain: 0.84,
                tight_hpf_hz: 120.0,
                bass: 0.50,
                mid: 0.56,
                treble: 0.64,
                presence: 0.68,
                depth: 0.58,
                sag: 0.30,
                master_volume_db: -3.0,
                noise_gate: NoiseGateSpec {
                    enabled: true,
                    threshold_db: -48.0,
                    release_ms: 55.0,
                },
            },
            AmpTopology::ClassicBassDi => Self {
                topology,
                oversampling: OversamplingFactor::X4,
                bypassed: false,
                bright_cap: false,
                input_gain: 0.45,
                tight_hpf_hz: 30.0,
                bass: 0.65,
                mid: 0.54,
                treble: 0.48,
                presence: 0.42,
                depth: 0.68,
                sag: 0.28,
                master_volume_db: 0.0,
                noise_gate: NoiseGateSpec::default(),
            },
        }
    }
}

impl Default for AmpHeadSpec {
    fn default() -> Self {
        Self::for_topology(AmpTopology::AmericanClean)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CabModel {
    OpenBack1x12,
    ClosedBack2x12,
    Vintage4x12,
    Bass8x10,
}

impl CabModel {
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::OpenBack1x12 => "开放式单十二箱体",
            Self::ClosedBack2x12 => "封闭式双十二箱体",
            Self::Vintage4x12 => "经典四十二斜箱",
            Self::Bass8x10 => "八十寸贝斯箱体",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MicModel {
    Dynamic57,
    Condenser414,
    Ribbon121,
    BassDynamic52,
}

impl MicModel {
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Dynamic57 => "近场动圈话筒",
            Self::Condenser414 => "大振膜电容话筒",
            Self::Ribbon121 => "温暖铝带话筒",
            Self::BassDynamic52 => "低频贝斯动圈话筒",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MicPlacementSpec {
    pub model: MicModel,
    pub axis_offset: f64,
    pub distance_cm: f64,
    pub angle_deg: f64,
}

impl Default for MicPlacementSpec {
    fn default() -> Self {
        Self {
            model: MicModel::Dynamic57,
            axis_offset: 0.25,
            distance_cm: 6.0,
            angle_deg: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DualMicSpec {
    pub mic_a: MicPlacementSpec,
    pub mic_b: MicPlacementSpec,
    pub mic_b_invert_phase: bool,
    pub mic_b_delay_ms: f64,
    pub blend: f64,
}

impl Default for DualMicSpec {
    fn default() -> Self {
        Self {
            mic_a: MicPlacementSpec {
                model: MicModel::Dynamic57,
                axis_offset: 0.22,
                distance_cm: 5.0,
                angle_deg: 0.0,
            },
            mic_b: MicPlacementSpec {
                model: MicModel::Ribbon121,
                axis_offset: 0.55,
                distance_cm: 12.0,
                angle_deg: 15.0,
            },
            mic_b_invert_phase: false,
            mic_b_delay_ms: 0.0,
            blend: 0.35,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomIrSourceRef {
    pub asset_path: String,
    pub display_name: String,
    #[serde(default)]
    pub sha256_hex: Option<String>,
    pub file_size_bytes: u64,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub duration_ms: f64,
    pub trim_leading_silence: bool,
    pub normalize_rms: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum CabIrSource {
    Procedural,
    CustomWav(CustomIrSourceRef),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CabRigSpec {
    pub bypassed: bool,
    pub cab_model: CabModel,
    pub dual_mic: DualMicSpec,
    pub ir_source: CabIrSource,
}

impl Default for CabRigSpec {
    fn default() -> Self {
        Self {
            bypassed: false,
            cab_model: CabModel::OpenBack1x12,
            dual_mic: DualMicSpec::default(),
            ir_source: CabIrSource::Procedural,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PedalKind {
    Overdrive,
    Fuzz,
    Chorus,
    Phaser,
    Flanger,
    SpringReverb,
    Tremolo,
    AutoWah,
}

impl PedalKind {
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Overdrive => "经典过载",
            Self::Fuzz => "复古法兹",
            Self::Chorus => "模拟合唱",
            Self::Phaser => "复古移相",
            Self::Flanger => "过零镶边",
            Self::SpringReverb => "弹簧混响",
            Self::Tremolo => "光电颤音",
            Self::AutoWah => "自动哇音",
        }
    }

    pub const fn default_zone(self) -> PedalZone {
        match self {
            Self::Overdrive | Self::Fuzz | Self::AutoWah => PedalZone::PreAmp,
            Self::Chorus | Self::Phaser | Self::Flanger | Self::SpringReverb | Self::Tremolo => {
                PedalZone::PostAmpLoop
            }
        }
    }

    pub const fn allowed_param_keys(self) -> &'static [&'static str] {
        match self {
            Self::Overdrive => &["drive", "tone", "level"],
            Self::Fuzz => &["fuzz", "gate_sag", "tone", "level"],
            Self::Chorus => &["rate", "depth", "tone", "mix"],
            Self::Phaser => &["stages", "rate", "depth", "feedback", "mix"],
            Self::Flanger => &[
                "rate",
                "depth",
                "delay_base",
                "feedback",
                "through_zero",
                "mix",
            ],
            Self::SpringReverb => &["decay", "tone", "drip", "mix"],
            Self::Tremolo => &["rate", "depth", "waveform", "stereo_phase"],
            Self::AutoWah => &["sensitivity", "resonance", "range", "direction", "mix"],
        }
    }

    pub fn default_params(self) -> BTreeMap<String, f64> {
        let mut params = BTreeMap::new();
        match self {
            Self::Overdrive => {
                params.insert("drive".to_string(), 0.55);
                params.insert("tone".to_string(), 0.55);
                params.insert("level".to_string(), 0.65);
            }
            Self::Fuzz => {
                params.insert("fuzz".to_string(), 0.72);
                params.insert("gate_sag".to_string(), 0.25);
                params.insert("tone".to_string(), 0.48);
                params.insert("level".to_string(), 0.62);
            }
            Self::Chorus => {
                params.insert("rate".to_string(), 0.35);
                params.insert("depth".to_string(), 0.45);
                params.insert("tone".to_string(), 0.58);
                params.insert("mix".to_string(), 0.40);
            }
            Self::Phaser => {
                params.insert("stages".to_string(), 0.50);
                params.insert("rate".to_string(), 0.30);
                params.insert("depth".to_string(), 0.60);
                params.insert("feedback".to_string(), 0.45);
                params.insert("mix".to_string(), 0.45);
            }
            Self::Flanger => {
                params.insert("rate".to_string(), 0.28);
                params.insert("depth".to_string(), 0.52);
                params.insert("delay_base".to_string(), 0.30);
                params.insert("feedback".to_string(), 0.40);
                params.insert("through_zero".to_string(), 0.0);
                params.insert("mix".to_string(), 0.42);
            }
            Self::SpringReverb => {
                params.insert("decay".to_string(), 0.48);
                params.insert("tone".to_string(), 0.56);
                params.insert("drip".to_string(), 0.35);
                params.insert("mix".to_string(), 0.30);
            }
            Self::Tremolo => {
                params.insert("rate".to_string(), 0.42);
                params.insert("depth".to_string(), 0.50);
                params.insert("waveform".to_string(), 0.0);
                params.insert("stereo_phase".to_string(), 0.25);
            }
            Self::AutoWah => {
                params.insert("sensitivity".to_string(), 0.60);
                params.insert("resonance".to_string(), 0.55);
                params.insert("range".to_string(), 0.65);
                params.insert("direction".to_string(), 0.0);
                params.insert("mix".to_string(), 0.70);
            }
        }
        params
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PedalZone {
    PreAmp,
    PostAmpLoop,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PedalSlotSpec {
    pub slot_id: PedalSlotId,
    pub kind: PedalKind,
    pub zone: PedalZone,
    pub bypassed: bool,
    pub params: BTreeMap<String, f64>,
}

impl PedalSlotSpec {
    pub fn with_defaults(slot_id: PedalSlotId, kind: PedalKind, zone: PedalZone) -> Self {
        Self {
            slot_id,
            kind,
            zone,
            bypassed: false,
            params: kind.default_params(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PedalboardSpec {
    pub slots: Vec<PedalSlotSpec>,
    pub next_slot_id: u64,
}

impl Default for PedalboardSpec {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            next_slot_id: 1,
        }
    }
}

impl PedalboardSpec {
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn allocate_slot_id(&mut self) -> Result<PedalSlotId, AmpPedalboardError> {
        let current = self.next_slot_id.max(1);
        let next = current
            .checked_add(1)
            .ok_or(AmpPedalboardError::SlotIdOverflow)?;
        self.next_slot_id = next;
        Ok(PedalSlotId::new(current))
    }

    pub fn find_slot_index(&self, slot_id: PedalSlotId) -> Option<usize> {
        self.slots.iter().position(|slot| slot.slot_id == slot_id)
    }

    pub fn find_slot(&self, slot_id: PedalSlotId) -> Option<&PedalSlotSpec> {
        self.slots.iter().find(|slot| slot.slot_id == slot_id)
    }

    pub fn slots_in_zone(&self, zone: PedalZone) -> Vec<&PedalSlotSpec> {
        self.slots.iter().filter(|slot| slot.zone == zone).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AmpRigState {
    pub enabled: bool,
    #[serde(default)]
    pub active_preset_id: Option<String>,
    pub amp_head: AmpHeadSpec,
    pub cab_rig: CabRigSpec,
    pub pedalboard: PedalboardSpec,
    pub dry_wet_mix: f64,
    pub output_gain_db: f64,
}

impl Default for AmpRigState {
    fn default() -> Self {
        Self {
            enabled: true,
            active_preset_id: None,
            amp_head: AmpHeadSpec::default(),
            cab_rig: CabRigSpec::default(),
            pedalboard: PedalboardSpec::default(),
            dry_wet_mix: 1.0,
            output_gain_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AmpPedalboardProjectState {
    #[serde(default)]
    pub rigs: BTreeMap<TrackId, AmpRigState>,
}

impl AmpPedalboardProjectState {
    pub fn is_empty(&self) -> bool {
        self.rigs.is_empty()
    }

    pub fn rig(&self, track_id: TrackId) -> Option<&AmpRigState> {
        self.rigs.get(&track_id)
    }

    pub fn rig_or_default(&self, track_id: TrackId) -> AmpRigState {
        self.rigs.get(&track_id).cloned().unwrap_or_default()
    }
}

pub fn validate_finite_in_range(
    field: &str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), AmpPedalboardError> {
    if !value.is_finite() {
        return Err(AmpPedalboardError::NonFiniteParameter {
            field: field.to_string(),
            value,
        });
    }
    if value < min || value > max {
        return Err(AmpPedalboardError::ParameterOutOfRange {
            field: field.to_string(),
            value,
            min,
            max,
        });
    }
    Ok(())
}

pub fn validate_noise_gate(gate: &NoiseGateSpec) -> Result<(), AmpPedalboardError> {
    validate_finite_in_range(
        "noise_gate.threshold_db",
        gate.threshold_db,
        MIN_GATE_THRESHOLD_DB,
        MAX_GATE_THRESHOLD_DB,
    )?;
    validate_finite_in_range(
        "noise_gate.release_ms",
        gate.release_ms,
        MIN_GATE_RELEASE_MS,
        MAX_GATE_RELEASE_MS,
    )?;
    Ok(())
}

pub fn validate_amp_head(head: &AmpHeadSpec) -> Result<(), AmpPedalboardError> {
    validate_finite_in_range(
        "amp_head.input_gain",
        head.input_gain,
        MIN_NORM_PARAM,
        MAX_NORM_PARAM,
    )?;
    validate_finite_in_range(
        "amp_head.tight_hpf_hz",
        head.tight_hpf_hz,
        MIN_TIGHT_HPF_HZ,
        MAX_TIGHT_HPF_HZ,
    )?;
    validate_finite_in_range("amp_head.bass", head.bass, MIN_NORM_PARAM, MAX_NORM_PARAM)?;
    validate_finite_in_range("amp_head.mid", head.mid, MIN_NORM_PARAM, MAX_NORM_PARAM)?;
    validate_finite_in_range(
        "amp_head.treble",
        head.treble,
        MIN_NORM_PARAM,
        MAX_NORM_PARAM,
    )?;
    validate_finite_in_range(
        "amp_head.presence",
        head.presence,
        MIN_NORM_PARAM,
        MAX_NORM_PARAM,
    )?;
    validate_finite_in_range("amp_head.depth", head.depth, MIN_NORM_PARAM, MAX_NORM_PARAM)?;
    validate_finite_in_range("amp_head.sag", head.sag, MIN_NORM_PARAM, MAX_NORM_PARAM)?;
    validate_finite_in_range(
        "amp_head.master_volume_db",
        head.master_volume_db,
        MIN_MASTER_VOLUME_DB,
        MAX_MASTER_VOLUME_DB,
    )?;
    validate_noise_gate(&head.noise_gate)?;
    Ok(())
}

pub fn validate_mic_placement(
    prefix: &str,
    mic: &MicPlacementSpec,
) -> Result<(), AmpPedalboardError> {
    validate_finite_in_range(
        &format!("{prefix}.axis_offset"),
        mic.axis_offset,
        MIN_MIC_AXIS_OFFSET,
        MAX_MIC_AXIS_OFFSET,
    )?;
    validate_finite_in_range(
        &format!("{prefix}.distance_cm"),
        mic.distance_cm,
        MIN_MIC_DISTANCE_CM,
        MAX_MIC_DISTANCE_CM,
    )?;
    validate_finite_in_range(
        &format!("{prefix}.angle_deg"),
        mic.angle_deg,
        MIN_MIC_ANGLE_DEG,
        MAX_MIC_ANGLE_DEG,
    )?;
    Ok(())
}

pub fn validate_dual_mic(dual_mic: &DualMicSpec) -> Result<(), AmpPedalboardError> {
    validate_mic_placement("dual_mic.mic_a", &dual_mic.mic_a)?;
    validate_mic_placement("dual_mic.mic_b", &dual_mic.mic_b)?;
    validate_finite_in_range(
        "dual_mic.mic_b_delay_ms",
        dual_mic.mic_b_delay_ms,
        MIN_MIC_DELAY_MS,
        MAX_MIC_DELAY_MS,
    )?;
    validate_finite_in_range(
        "dual_mic.blend",
        dual_mic.blend,
        MIN_MIC_BLEND,
        MAX_MIC_BLEND,
    )?;
    Ok(())
}

pub fn validate_custom_ir_ref(ir: &CustomIrSourceRef) -> Result<(), AmpPedalboardError> {
    if ir.asset_path.trim().is_empty() {
        return Err(AmpPedalboardError::EmptyStringField {
            field: "custom_ir.asset_path".to_string(),
        });
    }
    if ir.display_name.trim().is_empty() {
        return Err(AmpPedalboardError::EmptyStringField {
            field: "custom_ir.display_name".to_string(),
        });
    }
    if let Some(hash) = &ir.sha256_hex
        && (hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err(AmpPedalboardError::InvalidCustomIrMetadata {
            reason: "sha256_hex must be 64 ASCII hexadecimal characters".to_string(),
        });
    }
    if ir.file_size_bytes == 0 || ir.file_size_bytes > MAX_CUSTOM_IR_FILE_BYTES {
        return Err(AmpPedalboardError::InvalidCustomIrMetadata {
            reason: format!(
                "file_size_bytes {} must be in 1..={MAX_CUSTOM_IR_FILE_BYTES}",
                ir.file_size_bytes
            ),
        });
    }
    if !(MIN_CUSTOM_IR_SAMPLE_RATE_HZ..=MAX_CUSTOM_IR_SAMPLE_RATE_HZ).contains(&ir.sample_rate_hz) {
        return Err(AmpPedalboardError::InvalidCustomIrMetadata {
            reason: format!(
                "sample_rate_hz {} must be in {MIN_CUSTOM_IR_SAMPLE_RATE_HZ}..={MAX_CUSTOM_IR_SAMPLE_RATE_HZ}",
                ir.sample_rate_hz
            ),
        });
    }
    if !(MIN_CUSTOM_IR_CHANNELS..=MAX_CUSTOM_IR_CHANNELS).contains(&ir.channels) {
        return Err(AmpPedalboardError::InvalidCustomIrMetadata {
            reason: format!(
                "channels {} must be in {MIN_CUSTOM_IR_CHANNELS}..={MAX_CUSTOM_IR_CHANNELS}",
                ir.channels
            ),
        });
    }
    validate_finite_in_range(
        "custom_ir.duration_ms",
        ir.duration_ms,
        MIN_CUSTOM_IR_DURATION_MS,
        MAX_CUSTOM_IR_DURATION_MS,
    )?;
    Ok(())
}

pub fn validate_cab_rig(cab: &CabRigSpec) -> Result<(), AmpPedalboardError> {
    validate_dual_mic(&cab.dual_mic)?;
    if let CabIrSource::CustomWav(ir_ref) = &cab.ir_source {
        validate_custom_ir_ref(ir_ref)?;
    }
    Ok(())
}

pub fn validate_pedal_slot(slot: &PedalSlotSpec) -> Result<(), AmpPedalboardError> {
    if slot.slot_id.get() == 0 {
        return Err(AmpPedalboardError::InvalidExtensionPayload {
            reason: "pedal slot_id must be >= 1".to_string(),
        });
    }
    if slot.params.len() > MAX_PEDAL_PARAMS {
        return Err(AmpPedalboardError::InvalidExtensionPayload {
            reason: format!("pedal slot params exceed max {MAX_PEDAL_PARAMS}"),
        });
    }
    let allowed = slot.kind.allowed_param_keys();
    for (key, value) in &slot.params {
        if !allowed.contains(&key.as_str()) {
            return Err(AmpPedalboardError::InvalidPedalParamKey {
                pedal_kind: slot.kind,
                key: key.clone(),
            });
        }
        validate_finite_in_range(
            &format!("pedal.{:?}.{key}", slot.kind),
            *value,
            MIN_NORM_PARAM,
            MAX_NORM_PARAM,
        )?;
    }
    Ok(())
}

pub fn validate_pedalboard(board: &PedalboardSpec) -> Result<(), AmpPedalboardError> {
    if board.slots.len() > MAX_PEDAL_SLOTS {
        return Err(AmpPedalboardError::PedalSlotLimitExceeded {
            max_slots: MAX_PEDAL_SLOTS,
        });
    }
    let mut seen_ids = BTreeSet::new();
    let mut max_id = 0u64;
    for slot in &board.slots {
        validate_pedal_slot(slot)?;
        if !seen_ids.insert(slot.slot_id) {
            return Err(AmpPedalboardError::DuplicatePedalSlotId {
                slot_id: slot.slot_id,
            });
        }
        max_id = max_id.max(slot.slot_id.get());
    }
    if board.next_slot_id <= max_id {
        return Err(AmpPedalboardError::InvalidExtensionPayload {
            reason: format!(
                "pedalboard next_slot_id {} must be greater than max assigned slot id {max_id}",
                board.next_slot_id
            ),
        });
    }
    Ok(())
}

pub fn validate_amp_rig(rig: &AmpRigState) -> Result<(), AmpPedalboardError> {
    if let Some(preset_id) = &rig.active_preset_id
        && preset_id.trim().is_empty()
    {
        return Err(AmpPedalboardError::EmptyStringField {
            field: "active_preset_id".to_string(),
        });
    }
    validate_amp_head(&rig.amp_head)?;
    validate_cab_rig(&rig.cab_rig)?;
    validate_pedalboard(&rig.pedalboard)?;
    validate_finite_in_range(
        "amp_rig.dry_wet_mix",
        rig.dry_wet_mix,
        MIN_DRY_WET_MIX,
        MAX_DRY_WET_MIX,
    )?;
    validate_finite_in_range(
        "amp_rig.output_gain_db",
        rig.output_gain_db,
        MIN_OUTPUT_GAIN_DB,
        MAX_OUTPUT_GAIN_DB,
    )?;
    Ok(())
}

pub fn validate_project_amp_pedalboard(
    project: &Project,
    state: &AmpPedalboardProjectState,
) -> Result<(), AmpPedalboardError> {
    for (track_id, rig) in &state.rigs {
        if !project.tracks.contains_key(track_id) {
            return Err(AmpPedalboardError::TrackNotFound(*track_id));
        }
        validate_amp_rig(rig)?;
    }
    Ok(())
}
