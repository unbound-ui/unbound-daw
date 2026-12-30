use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::model::Project;

use super::model::{
    AMP_PEDALBOARD_EXTENSION_KEY, AmpHeadSpec, AmpPedalboardError, AmpPedalboardProjectState,
    AmpRigState, AmpTopology, CabIrSource, CabModel, CabRigSpec, DualMicSpec, MAX_PRESET_NAME_LEN,
    MAX_PRESET_TAG_LEN, MAX_PRESET_TAGS, MicModel, MicPlacementSpec, NoiseGateSpec,
    OversamplingFactor, PedalKind, PedalSlotId, PedalSlotSpec, PedalZone, PedalboardSpec,
    validate_amp_rig, validate_project_amp_pedalboard,
};

pub const FACTORY_AMP_PRESET_COUNT: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresetCategoryZh {
    Clean,
    BritishDrive,
    ModernHighGain,
    ClassicBass,
    AmbientSpace,
}

impl PresetCategoryZh {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Clean => "清音",
            Self::BritishDrive => "英式过载",
            Self::ModernHighGain => "现代高增益",
            Self::ClassicBass => "经典贝斯",
            Self::AmbientSpace => "空间氛围",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FactoryAmpPreset {
    pub id: String,
    pub name: String,
    pub category: PresetCategoryZh,
    pub description: String,
    pub tags: BTreeSet<String>,
    pub rig: AmpRigState,
}

fn tag_set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

fn build_pedal_slot(
    slot_id: u64,
    kind: PedalKind,
    zone: PedalZone,
    overrides: &[(&str, f64)],
) -> PedalSlotSpec {
    let mut slot = PedalSlotSpec::with_defaults(PedalSlotId::new(slot_id), kind, zone);
    for (key, value) in overrides {
        slot.params.insert((*key).to_string(), *value);
    }
    slot
}

fn build_pedalboard(slots: Vec<PedalSlotSpec>) -> PedalboardSpec {
    let next_slot_id = slots
        .iter()
        .map(|slot| slot.slot_id.get())
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    PedalboardSpec {
        slots,
        next_slot_id,
    }
}

pub fn build_factory_amp_presets() -> Vec<FactoryAmpPreset> {
    vec![
        FactoryAmpPreset {
            id: "studio_crystal_clean".to_string(),
            name: "清澈录音声场".to_string(),
            category: PresetCategoryZh::Clean,
            description:
                "通透宽广的美式清音箱头配开放式单十二箱体与轻盈弹簧混响，适合分解和弦与流行伴奏。"
                    .to_string(),
            tags: tag_set(&["清音", "流行", "分解和弦", "录音棚"]),
            rig: AmpRigState {
                enabled: true,
                active_preset_id: Some("studio_crystal_clean".to_string()),
                amp_head: AmpHeadSpec {
                    topology: AmpTopology::AmericanClean,
                    oversampling: OversamplingFactor::X4,
                    bypassed: false,
                    bright_cap: true,
                    input_gain: 0.28,
                    tight_hpf_hz: 45.0,
                    bass: 0.50,
                    mid: 0.42,
                    treble: 0.66,
                    presence: 0.58,
                    depth: 0.46,
                    sag: 0.20,
                    master_volume_db: 0.0,
                    noise_gate: NoiseGateSpec::default(),
                },
                cab_rig: CabRigSpec {
                    bypassed: false,
                    cab_model: CabModel::OpenBack1x12,
                    dual_mic: DualMicSpec {
                        mic_a: MicPlacementSpec {
                            model: MicModel::Condenser414,
                            axis_offset: 0.30,
                            distance_cm: 10.0,
                            angle_deg: 5.0,
                        },
                        mic_b: MicPlacementSpec {
                            model: MicModel::Ribbon121,
                            axis_offset: 0.52,
                            distance_cm: 14.0,
                            angle_deg: 12.0,
                        },
                        mic_b_invert_phase: false,
                        mic_b_delay_ms: 0.2,
                        blend: 0.40,
                    },
                    ir_source: CabIrSource::Procedural,
                },
                pedalboard: build_pedalboard(vec![
                    build_pedal_slot(
                        1,
                        PedalKind::Chorus,
                        PedalZone::PostAmpLoop,
                        &[("rate", 0.28), ("depth", 0.36), ("mix", 0.28)],
                    ),
                    build_pedal_slot(
                        2,
                        PedalKind::SpringReverb,
                        PedalZone::PostAmpLoop,
                        &[("decay", 0.44), ("tone", 0.60), ("mix", 0.26)],
                    ),
                ]),
                dry_wet_mix: 1.0,
                output_gain_db: 0.0,
            },
        },
        FactoryAmpPreset {
            id: "warm_jazz_hollow".to_string(),
            name: "暖木爵士清音".to_string(),
            category: PresetCategoryZh::Clean,
            description: "柔润厚实的爵士温暖清音，铝带近场拾音配合轻柔光电颤音，突出琴弦木质感。"
                .to_string(),
            tags: tag_set(&["清音", "爵士", "温暖", "柔润"]),
            rig: AmpRigState {
                enabled: true,
                active_preset_id: Some("warm_jazz_hollow".to_string()),
                amp_head: AmpHeadSpec {
                    topology: AmpTopology::AmericanClean,
                    oversampling: OversamplingFactor::X4,
                    bypassed: false,
                    bright_cap: false,
                    input_gain: 0.24,
                    tight_hpf_hz: 40.0,
                    bass: 0.58,
                    mid: 0.62,
                    treble: 0.40,
                    presence: 0.36,
                    depth: 0.54,
                    sag: 0.34,
                    master_volume_db: 0.5,
                    noise_gate: NoiseGateSpec::default(),
                },
                cab_rig: CabRigSpec {
                    bypassed: false,
                    cab_model: CabModel::OpenBack1x12,
                    dual_mic: DualMicSpec {
                        mic_a: MicPlacementSpec {
                            model: MicModel::Ribbon121,
                            axis_offset: 0.45,
                            distance_cm: 12.0,
                            angle_deg: 10.0,
                        },
                        mic_b: MicPlacementSpec {
                            model: MicModel::Dynamic57,
                            axis_offset: 0.60,
                            distance_cm: 9.0,
                            angle_deg: 18.0,
                        },
                        mic_b_invert_phase: false,
                        mic_b_delay_ms: 0.0,
                        blend: 0.25,
                    },
                    ir_source: CabIrSource::Procedural,
                },
                pedalboard: build_pedalboard(vec![
                    build_pedal_slot(
                        1,
                        PedalKind::Tremolo,
                        PedalZone::PostAmpLoop,
                        &[("rate", 0.32), ("depth", 0.30), ("stereo_phase", 0.20)],
                    ),
                    build_pedal_slot(
                        2,
                        PedalKind::SpringReverb,
                        PedalZone::PostAmpLoop,
                        &[("decay", 0.38), ("tone", 0.45), ("mix", 0.22)],
                    ),
                ]),
                dry_wet_mix: 1.0,
                output_gain_db: 0.0,
            },
        },
        FactoryAmpPreset {
            id: "classic_brit_crunch".to_string(),
            name: "经典英伦过载".to_string(),
            category: PresetCategoryZh::BritishDrive,
            description: "中频饱满有力的经典英式电子管过载，前置轻推过载单块增强拨弦颗粒感与延音。"
                .to_string(),
            tags: tag_set(&["英式过载", "经典摇滚", "节奏吉他"]),
            rig: AmpRigState {
                enabled: true,
                active_preset_id: Some("classic_brit_crunch".to_string()),
                amp_head: AmpHeadSpec {
                    topology: AmpTopology::BritishCrunch,
                    oversampling: OversamplingFactor::X4,
                    bypassed: false,
                    bright_cap: false,
                    input_gain: 0.64,
                    tight_hpf_hz: 85.0,
                    bass: 0.48,
                    mid: 0.68,
                    treble: 0.60,
                    presence: 0.64,
                    depth: 0.46,
                    sag: 0.44,
                    master_volume_db: -1.5,
                    noise_gate: NoiseGateSpec {
                        enabled: true,
                        threshold_db: -60.0,
                        release_ms: 85.0,
                    },
                },
                cab_rig: CabRigSpec {
                    bypassed: false,
                    cab_model: CabModel::ClosedBack2x12,
                    dual_mic: DualMicSpec {
                        mic_a: MicPlacementSpec {
                            model: MicModel::Dynamic57,
                            axis_offset: 0.22,
                            distance_cm: 5.0,
                            angle_deg: 0.0,
                        },
                        mic_b: MicPlacementSpec {
                            model: MicModel::Ribbon121,
                            axis_offset: 0.48,
                            distance_cm: 11.0,
                            angle_deg: 15.0,
                        },
                        mic_b_invert_phase: false,
                        mic_b_delay_ms: 0.15,
                        blend: 0.35,
                    },
                    ir_source: CabIrSource::Procedural,
                },
                pedalboard: build_pedalboard(vec![
                    build_pedal_slot(
                        1,
                        PedalKind::Overdrive,
                        PedalZone::PreAmp,
                        &[("drive", 0.38), ("tone", 0.58), ("level", 0.72)],
                    ),
                    build_pedal_slot(
                        2,
                        PedalKind::SpringReverb,
                        PedalZone::PostAmpLoop,
                        &[("decay", 0.35), ("tone", 0.52), ("mix", 0.18)],
                    ),
                ]),
                dry_wet_mix: 1.0,
                output_gain_db: 0.0,
            },
        },
        FactoryAmpPreset {
            id: "blues_edge_breakup".to_string(),
            name: "布鲁斯边缘碎裂".to_string(),
            category: PresetCategoryZh::BritishDrive,
            description:
                "随触弦力度在清音与微过载之间自然游走，搭配自动哇音与过载单块展现动态张力。"
                    .to_string(),
            tags: tag_set(&["英式过载", "布鲁斯", "动态响应"]),
            rig: AmpRigState {
                enabled: true,
                active_preset_id: Some("blues_edge_breakup".to_string()),
                amp_head: AmpHeadSpec {
                    topology: AmpTopology::BritishCrunch,
                    oversampling: OversamplingFactor::X4,
                    bypassed: false,
                    bright_cap: true,
                    input_gain: 0.46,
                    tight_hpf_hz: 65.0,
                    bass: 0.54,
                    mid: 0.62,
                    treble: 0.56,
                    presence: 0.52,
                    depth: 0.50,
                    sag: 0.52,
                    master_volume_db: -0.5,
                    noise_gate: NoiseGateSpec::default(),
                },
                cab_rig: CabRigSpec {
                    bypassed: false,
                    cab_model: CabModel::OpenBack1x12,
                    dual_mic: DualMicSpec {
                        mic_a: MicPlacementSpec {
                            model: MicModel::Dynamic57,
                            axis_offset: 0.34,
                            distance_cm: 7.0,
                            angle_deg: 8.0,
                        },
                        mic_b: MicPlacementSpec {
                            model: MicModel::Condenser414,
                            axis_offset: 0.55,
                            distance_cm: 16.0,
                            angle_deg: 10.0,
                        },
                        mic_b_invert_phase: false,
                        mic_b_delay_ms: 0.25,
                        blend: 0.38,
                    },
                    ir_source: CabIrSource::Procedural,
                },
                pedalboard: build_pedalboard(vec![
                    build_pedal_slot(
                        1,
                        PedalKind::AutoWah,
                        PedalZone::PreAmp,
                        &[("sensitivity", 0.54), ("resonance", 0.46), ("mix", 0.45)],
                    ),
                    build_pedal_slot(
                        2,
                        PedalKind::Overdrive,
                        PedalZone::PreAmp,
                        &[("drive", 0.48), ("tone", 0.54), ("level", 0.68)],
                    ),
                ]),
                dry_wet_mix: 1.0,
                output_gain_db: 0.0,
            },
        },
        FactoryAmpPreset {
            id: "modern_tight_lead".to_string(),
            name: "现代紧致主音".to_string(),
            category: PresetCategoryZh::ModernHighGain,
            description:
                "八倍过采样高增益箱头与紧致低切搭配经典四十二斜箱，兼顾速弹清晰度与顺滑延音。"
                    .to_string(),
            tags: tag_set(&["现代高增益", "主音独奏", "金属", "紧致低频"]),
            rig: AmpRigState {
                enabled: true,
                active_preset_id: Some("modern_tight_lead".to_string()),
                amp_head: AmpHeadSpec {
                    topology: AmpTopology::ModernLead,
                    oversampling: OversamplingFactor::X8,
                    bypassed: false,
                    bright_cap: false,
                    input_gain: 0.86,
                    tight_hpf_hz: 130.0,
                    bass: 0.48,
                    mid: 0.58,
                    treble: 0.66,
                    presence: 0.70,
                    depth: 0.56,
                    sag: 0.26,
                    master_volume_db: -3.0,
                    noise_gate: NoiseGateSpec {
                        enabled: true,
                        threshold_db: -46.0,
                        release_ms: 48.0,
                    },
                },
                cab_rig: CabRigSpec {
                    bypassed: false,
                    cab_model: CabModel::Vintage4x12,
                    dual_mic: DualMicSpec {
                        mic_a: MicPlacementSpec {
                            model: MicModel::Dynamic57,
                            axis_offset: 0.18,
                            distance_cm: 4.0,
                            angle_deg: 5.0,
                        },
                        mic_b: MicPlacementSpec {
                            model: MicModel::Ribbon121,
                            axis_offset: 0.42,
                            distance_cm: 9.0,
                            angle_deg: 12.0,
                        },
                        mic_b_invert_phase: false,
                        mic_b_delay_ms: 0.1,
                        blend: 0.30,
                    },
                    ir_source: CabIrSource::Procedural,
                },
                pedalboard: build_pedalboard(vec![
                    build_pedal_slot(
                        1,
                        PedalKind::Overdrive,
                        PedalZone::PreAmp,
                        &[("drive", 0.20), ("tone", 0.65), ("level", 0.82)],
                    ),
                    build_pedal_slot(
                        2,
                        PedalKind::Chorus,
                        PedalZone::PostAmpLoop,
                        &[("rate", 0.24), ("depth", 0.30), ("mix", 0.20)],
                    ),
                ]),
                dry_wet_mix: 1.0,
                output_gain_db: 0.0,
            },
        },
        FactoryAmpPreset {
            id: "heavy_fuzz_wall".to_string(),
            name: "厚重法兹音墙".to_string(),
            category: PresetCategoryZh::ModernHighGain,
            description:
                "复古欠压法兹推入高增益四十二箱体并叠加后级慢速移相，塑造浓烈迷幻音墙质感。"
                    .to_string(),
            tags: tag_set(&["现代高增益", "法兹", "音墙", "另类摇滚"]),
            rig: AmpRigState {
                enabled: true,
                active_preset_id: Some("heavy_fuzz_wall".to_string()),
                amp_head: AmpHeadSpec {
                    topology: AmpTopology::ModernLead,
                    oversampling: OversamplingFactor::X8,
                    bypassed: false,
                    bright_cap: false,
                    input_gain: 0.72,
                    tight_hpf_hz: 95.0,
                    bass: 0.62,
                    mid: 0.50,
                    treble: 0.58,
                    presence: 0.54,
                    depth: 0.68,
                    sag: 0.58,
                    master_volume_db: -3.5,
                    noise_gate: NoiseGateSpec {
                        enabled: true,
                        threshold_db: -52.0,
                        release_ms: 70.0,
                    },
                },
                cab_rig: CabRigSpec {
                    bypassed: false,
                    cab_model: CabModel::Vintage4x12,
                    dual_mic: DualMicSpec {
                        mic_a: MicPlacementSpec {
                            model: MicModel::Dynamic57,
                            axis_offset: 0.28,
                            distance_cm: 5.5,
                            angle_deg: 10.0,
                        },
                        mic_b: MicPlacementSpec {
                            model: MicModel::Condenser414,
                            axis_offset: 0.58,
                            distance_cm: 15.0,
                            angle_deg: 15.0,
                        },
                        mic_b_invert_phase: false,
                        mic_b_delay_ms: 0.3,
                        blend: 0.42,
                    },
                    ir_source: CabIrSource::Procedural,
                },
                pedalboard: build_pedalboard(vec![
                    build_pedal_slot(
                        1,
                        PedalKind::Fuzz,
                        PedalZone::PreAmp,
                        &[
                            ("fuzz", 0.80),
                            ("gate_sag", 0.32),
                            ("tone", 0.46),
                            ("level", 0.70),
                        ],
                    ),
                    build_pedal_slot(
                        2,
                        PedalKind::Phaser,
                        PedalZone::PostAmpLoop,
                        &[
                            ("stages", 0.50),
                            ("rate", 0.22),
                            ("depth", 0.55),
                            ("feedback", 0.40),
                            ("mix", 0.32),
                        ],
                    ),
                ]),
                dry_wet_mix: 1.0,
                output_gain_db: 0.0,
            },
        },
        FactoryAmpPreset {
            id: "vintage_bass_groove".to_string(),
            name: "复古贝斯律动".to_string(),
            category: PresetCategoryZh::ClassicBass,
            description:
                "分频直通低频紧实下潜，中高频带温和电子管暖度，配合八十寸贝斯箱体与低频动圈拾音。"
                    .to_string(),
            tags: tag_set(&["经典贝斯", "律动", "低频下潜", "直录"]),
            rig: AmpRigState {
                enabled: true,
                active_preset_id: Some("vintage_bass_groove".to_string()),
                amp_head: AmpHeadSpec {
                    topology: AmpTopology::ClassicBassDi,
                    oversampling: OversamplingFactor::X4,
                    bypassed: false,
                    bright_cap: false,
                    input_gain: 0.48,
                    tight_hpf_hz: 30.0,
                    bass: 0.68,
                    mid: 0.56,
                    treble: 0.50,
                    presence: 0.44,
                    depth: 0.72,
                    sag: 0.30,
                    master_volume_db: 0.0,
                    noise_gate: NoiseGateSpec::default(),
                },
                cab_rig: CabRigSpec {
                    bypassed: false,
                    cab_model: CabModel::Bass8x10,
                    dual_mic: DualMicSpec {
                        mic_a: MicPlacementSpec {
                            model: MicModel::BassDynamic52,
                            axis_offset: 0.20,
                            distance_cm: 6.0,
                            angle_deg: 0.0,
                        },
                        mic_b: MicPlacementSpec {
                            model: MicModel::Condenser414,
                            axis_offset: 0.50,
                            distance_cm: 18.0,
                            angle_deg: 10.0,
                        },
                        mic_b_invert_phase: false,
                        mic_b_delay_ms: 0.2,
                        blend: 0.32,
                    },
                    ir_source: CabIrSource::Procedural,
                },
                pedalboard: build_pedalboard(vec![build_pedal_slot(
                    1,
                    PedalKind::AutoWah,
                    PedalZone::PreAmp,
                    &[
                        ("sensitivity", 0.48),
                        ("resonance", 0.42),
                        ("range", 0.52),
                        ("mix", 0.28),
                    ],
                )]),
                dry_wet_mix: 1.0,
                output_gain_db: 0.0,
            },
        },
        FactoryAmpPreset {
            id: "ambient_shimmer_space".to_string(),
            name: "漫游空间氛围".to_string(),
            category: PresetCategoryZh::AmbientSpace,
            description:
                "纯净美式清音串接过零镶边、立体声合唱、光电颤音与深邃弹簧混响，营造漂浮宽广声场。"
                    .to_string(),
            tags: tag_set(&["空间氛围", "后摇", "宽广声场", "调制"]),
            rig: AmpRigState {
                enabled: true,
                active_preset_id: Some("ambient_shimmer_space".to_string()),
                amp_head: AmpHeadSpec {
                    topology: AmpTopology::AmericanClean,
                    oversampling: OversamplingFactor::X4,
                    bypassed: false,
                    bright_cap: true,
                    input_gain: 0.26,
                    tight_hpf_hz: 55.0,
                    bass: 0.46,
                    mid: 0.48,
                    treble: 0.64,
                    presence: 0.60,
                    depth: 0.44,
                    sag: 0.22,
                    master_volume_db: -0.5,
                    noise_gate: NoiseGateSpec::default(),
                },
                cab_rig: CabRigSpec {
                    bypassed: false,
                    cab_model: CabModel::ClosedBack2x12,
                    dual_mic: DualMicSpec {
                        mic_a: MicPlacementSpec {
                            model: MicModel::Condenser414,
                            axis_offset: 0.36,
                            distance_cm: 16.0,
                            angle_deg: 10.0,
                        },
                        mic_b: MicPlacementSpec {
                            model: MicModel::Ribbon121,
                            axis_offset: 0.62,
                            distance_cm: 22.0,
                            angle_deg: 20.0,
                        },
                        mic_b_invert_phase: false,
                        mic_b_delay_ms: 0.4,
                        blend: 0.50,
                    },
                    ir_source: CabIrSource::Procedural,
                },
                pedalboard: build_pedalboard(vec![
                    build_pedal_slot(
                        1,
                        PedalKind::Flanger,
                        PedalZone::PostAmpLoop,
                        &[
                            ("rate", 0.18),
                            ("depth", 0.44),
                            ("through_zero", 1.0),
                            ("mix", 0.26),
                        ],
                    ),
                    build_pedal_slot(
                        2,
                        PedalKind::Chorus,
                        PedalZone::PostAmpLoop,
                        &[("rate", 0.24), ("depth", 0.52), ("mix", 0.42)],
                    ),
                    build_pedal_slot(
                        3,
                        PedalKind::Tremolo,
                        PedalZone::PostAmpLoop,
                        &[("rate", 0.30), ("depth", 0.38), ("stereo_phase", 0.50)],
                    ),
                    build_pedal_slot(
                        4,
                        PedalKind::SpringReverb,
                        PedalZone::PostAmpLoop,
                        &[
                            ("decay", 0.78),
                            ("tone", 0.62),
                            ("drip", 0.45),
                            ("mix", 0.48),
                        ],
                    ),
                ]),
                dry_wet_mix: 1.0,
                output_gain_db: 0.0,
            },
        },
    ]
}

pub fn find_factory_amp_preset(preset_id: &str) -> Option<FactoryAmpPreset> {
    build_factory_amp_presets()
        .into_iter()
        .find(|preset| preset.id == preset_id)
}

pub fn validate_factory_amp_preset(preset: &FactoryAmpPreset) -> Result<(), AmpPedalboardError> {
    if preset.id.trim().is_empty() {
        return Err(AmpPedalboardError::EmptyStringField {
            field: "preset.id".to_string(),
        });
    }
    if preset.name.trim().is_empty() || preset.name.chars().count() > MAX_PRESET_NAME_LEN {
        return Err(AmpPedalboardError::InvalidPresetMetadata {
            reason: format!("preset name length must be 1..={MAX_PRESET_NAME_LEN}"),
        });
    }
    if preset.description.trim().is_empty() {
        return Err(AmpPedalboardError::EmptyStringField {
            field: "preset.description".to_string(),
        });
    }
    if preset.tags.len() > MAX_PRESET_TAGS {
        return Err(AmpPedalboardError::InvalidPresetMetadata {
            reason: format!("preset tags exceed max {MAX_PRESET_TAGS}"),
        });
    }
    for tag in &preset.tags {
        if tag.trim().is_empty() || tag.chars().count() > MAX_PRESET_TAG_LEN {
            return Err(AmpPedalboardError::InvalidPresetMetadata {
                reason: format!("preset tag length must be 1..={MAX_PRESET_TAG_LEN}"),
            });
        }
    }
    validate_amp_rig(&preset.rig)?;
    Ok(())
}

pub fn load_project_amp_pedalboard(
    project: &Project,
) -> Result<AmpPedalboardProjectState, AmpPedalboardError> {
    let Some(raw) = project.extra_fields.get(AMP_PEDALBOARD_EXTENSION_KEY) else {
        return Ok(AmpPedalboardProjectState::default());
    };
    let state: AmpPedalboardProjectState = serde_json::from_value(raw.clone()).map_err(|err| {
        AmpPedalboardError::InvalidExtensionPayload {
            reason: err.to_string(),
        }
    })?;
    validate_project_amp_pedalboard(project, &state)?;
    Ok(state)
}

pub fn store_project_amp_pedalboard(
    project: &mut Project,
    state: &AmpPedalboardProjectState,
) -> Result<(), AmpPedalboardError> {
    validate_project_amp_pedalboard(project, state)?;
    if state.is_empty() {
        project.extra_fields.remove(AMP_PEDALBOARD_EXTENSION_KEY);
    } else {
        let value = serde_json::to_value(state).map_err(|err| {
            AmpPedalboardError::InvalidExtensionPayload {
                reason: err.to_string(),
            }
        })?;
        project
            .extra_fields
            .insert(AMP_PEDALBOARD_EXTENSION_KEY.to_string(), value);
    }
    Ok(())
}

pub fn encode_amp_pedalboard_json(
    state: &AmpPedalboardProjectState,
) -> Result<String, AmpPedalboardError> {
    serde_json::to_string_pretty(state).map_err(|err| AmpPedalboardError::InvalidExtensionPayload {
        reason: err.to_string(),
    })
}

pub fn decode_amp_pedalboard_json(
    raw: &str,
) -> Result<AmpPedalboardProjectState, AmpPedalboardError> {
    let state: AmpPedalboardProjectState =
        serde_json::from_str(raw).map_err(|err| AmpPedalboardError::InvalidExtensionPayload {
            reason: err.to_string(),
        })?;
    for rig in state.rigs.values() {
        validate_amp_rig(rig)?;
    }
    Ok(state)
}
