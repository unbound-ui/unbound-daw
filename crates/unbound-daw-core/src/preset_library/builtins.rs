use std::collections::BTreeMap;

use crate::id::{AudioAssetId, PatchNodeId, TrackId};
use crate::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchGraph, PatchNode,
};
use crate::preset_library::types::{
    DrumSamplerPresetPayload, MasteringChainPresetPayload, PRESET_SCHEMA_VERSION_V1,
    PresetCategory, PresetEnvelopeV1, PresetId, PresetKind, PresetLibraryError, PresetMetadata,
    PresetPayload, SynthPatchPresetPayload,
};
use crate::preset_library::validate::normalize_tag_set;
use crate::sampler_mastering::{
    ChokeGroupId, MasteringPresetKind, SamplerFilterAdsr, SamplerFilterKind, SamplerKeyRange,
    SamplerMatrixSpec, SamplerVelocityRange, SamplerZoneId, SamplerZoneSpec,
    build_empty_macro_bank, build_mastering_preset,
};

fn non_empty(raw: &str) -> Result<NonEmptyString, PresetLibraryError> {
    NonEmptyString::new(raw).map_err(|_| PresetLibraryError::EmptyPresetName)
}

fn param_key(raw: &str) -> Result<ParamKey, PresetLibraryError> {
    ParamKey::new(raw).map_err(|_| PresetLibraryError::InvalidSynthPatch {
        id: "builtin".to_string(),
        reason: format!("invalid param key '{raw}'"),
    })
}

fn build_builtin_synth_preset() -> Result<PresetEnvelopeV1, PresetLibraryError> {
    let mut params = BTreeMap::new();
    params.insert(param_key("waveform")?, ParamValue::Enum(non_empty("sine")?));
    params.insert(
        param_key("cutoff_hz")?,
        ParamValue::Float(FiniteF64::new(140.0).map_err(|_| {
            PresetLibraryError::NonFiniteFloat {
                id: "builtin.synth.warm_sub_bass".to_string(),
                field: "cutoff_hz".to_string(),
                value: 140.0,
            }
        })?),
    );
    params.insert(
        param_key("gain_db")?,
        ParamValue::Float(FiniteF64::new(-3.0).map_err(|_| {
            PresetLibraryError::NonFiniteFloat {
                id: "builtin.synth.warm_sub_bass".to_string(),
                field: "gain_db".to_string(),
                value: -3.0,
            }
        })?),
    );
    let output_node = PatchNode {
        id: PatchNodeId::new(1),
        kind: NodeKindId::new("synth.sub_osc").map_err(|_| {
            PresetLibraryError::InvalidSynthPatch {
                id: "builtin.synth.warm_sub_bass".to_string(),
                reason: "invalid builtin node kind".to_string(),
            }
        })?,
        bypass: false,
        params,
        extra_fields: BTreeMap::new(),
    };
    let patch = PatchGraph::new(output_node);
    let macro_bank =
        build_empty_macro_bank().map_err(|source| PresetLibraryError::InvalidMacroBank {
            id: "builtin.synth.warm_sub_bass".to_string(),
            source,
        })?;
    let mut default_params = BTreeMap::new();
    default_params.insert(param_key("cutoff_hz")?, 140.0);
    default_params.insert(param_key("drive_db")?, 1.5);

    let metadata = PresetMetadata {
        id: PresetId::new("builtin.synth.warm_sub_bass")?,
        name: non_empty("Warm Sub Bass")?,
        kind: PresetKind::SynthPatch,
        category: PresetCategory::new("synth/bass")?,
        tags: normalize_tag_set(["analog", "bass", "sub", "warm"])?,
        author: non_empty("Unbound Factory")?,
        source: non_empty("factory-m3")?,
        schema_version: PRESET_SCHEMA_VERSION_V1,
        builtin_readonly: true,
        description: Some("Clean low-end white-box sine sub bass patch.".to_string()),
    };

    Ok(PresetEnvelopeV1::new(
        metadata,
        PresetPayload::SynthPatch(Box::new(SynthPatchPresetPayload {
            patch,
            macro_bank: Some(macro_bank),
            default_params,
        })),
    ))
}

fn build_builtin_drum_kit_preset() -> Result<PresetEnvelopeV1, PresetLibraryError> {
    let kick_zone = SamplerZoneSpec {
        zone_id: SamplerZoneId::new(1).map_err(|source| {
            PresetLibraryError::InvalidSamplerMatrix {
                id: "builtin.drums.punchy_808_kit".to_string(),
                source,
            }
        })?,
        name: non_empty("808 Kick")?,
        asset_id: AudioAssetId::new(101),
        key_range: SamplerKeyRange::new(36, 36).map_err(|source| {
            PresetLibraryError::InvalidSamplerMatrix {
                id: "builtin.drums.punchy_808_kit".to_string(),
                source,
            }
        })?,
        root_key: 36,
        velocity_range: SamplerVelocityRange::new(1, 127).map_err(|source| {
            PresetLibraryError::InvalidSamplerMatrix {
                id: "builtin.drums.punchy_808_kit".to_string(),
                source,
            }
        })?,
        start_frame: 0,
        end_frame: 24_000,
        loop_range: None,
        pitch_semitones: 0,
        pitch_cents: 0.0,
        gain_db: 0.0,
        pan: 0.0,
        filter_adsr: SamplerFilterAdsr {
            filter_kind: SamplerFilterKind::LowPass,
            cutoff_hz: 16_000.0,
            resonance: 0.1,
            attack_ms: 0.5,
            decay_ms: 180.0,
            sustain: 0.8,
            release_ms: 90.0,
            envelope_amount: 0.0,
        },
        round_robin_group: None,
        round_robin_order: 0,
        choke_group: None,
    };

    let hihat_zone = SamplerZoneSpec {
        zone_id: SamplerZoneId::new(2).map_err(|source| {
            PresetLibraryError::InvalidSamplerMatrix {
                id: "builtin.drums.punchy_808_kit".to_string(),
                source,
            }
        })?,
        name: non_empty("808 Closed Hat")?,
        asset_id: AudioAssetId::new(102),
        key_range: SamplerKeyRange::new(42, 42).map_err(|source| {
            PresetLibraryError::InvalidSamplerMatrix {
                id: "builtin.drums.punchy_808_kit".to_string(),
                source,
            }
        })?,
        root_key: 42,
        velocity_range: SamplerVelocityRange::new(1, 127).map_err(|source| {
            PresetLibraryError::InvalidSamplerMatrix {
                id: "builtin.drums.punchy_808_kit".to_string(),
                source,
            }
        })?,
        start_frame: 0,
        end_frame: 8_000,
        loop_range: None,
        pitch_semitones: 0,
        pitch_cents: 0.0,
        gain_db: -2.0,
        pan: 0.15,
        filter_adsr: SamplerFilterAdsr {
            filter_kind: SamplerFilterKind::HighPass,
            cutoff_hz: 320.0,
            resonance: 0.15,
            attack_ms: 0.2,
            decay_ms: 45.0,
            sustain: 0.4,
            release_ms: 35.0,
            envelope_amount: 0.0,
        },
        round_robin_group: None,
        round_robin_order: 0,
        choke_group: Some(ChokeGroupId::new(1).map_err(|source| {
            PresetLibraryError::InvalidSamplerMatrix {
                id: "builtin.drums.punchy_808_kit".to_string(),
                source,
            }
        })?),
    };

    let matrix = SamplerMatrixSpec {
        track_id: TrackId::new(1),
        name: non_empty("Punchy 808 Kit")?,
        max_polyphony: 16,
        choke_fade_ms: 5.0,
        zones: vec![kick_zone, hihat_zone],
    };

    let metadata = PresetMetadata {
        id: PresetId::new("builtin.drums.punchy_808_kit")?,
        name: non_empty("Punchy 808 Kit")?,
        kind: PresetKind::DrumSamplerKit,
        category: PresetCategory::new("drums/electronic/808")?,
        tags: normalize_tag_set(["808", "drums", "electronic", "punchy"])?,
        author: non_empty("Unbound Factory")?,
        source: non_empty("factory-m3")?,
        schema_version: PRESET_SCHEMA_VERSION_V1,
        builtin_readonly: true,
        description: Some("Factory white-box 808 drum sampler kit.".to_string()),
    };

    Ok(PresetEnvelopeV1::new(
        metadata,
        PresetPayload::DrumSamplerKit(Box::new(DrumSamplerPresetPayload {
            matrix,
            macro_bank: None,
        })),
    ))
}

fn build_builtin_mastering_preset() -> Result<PresetEnvelopeV1, PresetLibraryError> {
    let chain =
        build_mastering_preset(MasteringPresetKind::StreamingBalanced, None).map_err(|source| {
            PresetLibraryError::InvalidMasteringChain {
                id: "builtin.mastering.streaming_balanced".to_string(),
                source,
            }
        })?;
    let macro_bank =
        build_empty_macro_bank().map_err(|source| PresetLibraryError::InvalidMacroBank {
            id: "builtin.mastering.streaming_balanced".to_string(),
            source,
        })?;

    let metadata = PresetMetadata {
        id: PresetId::new("builtin.mastering.streaming_balanced")?,
        name: non_empty("Streaming Balanced Master")?,
        kind: PresetKind::MasteringChain,
        category: PresetCategory::new("mastering/streaming")?,
        tags: normalize_tag_set(["balanced", "loudness", "mastering", "streaming"])?,
        author: non_empty("Unbound Factory")?,
        source: non_empty("factory-m3")?,
        schema_version: PRESET_SCHEMA_VERSION_V1,
        builtin_readonly: true,
        description: Some("Factory -14 LUFS balanced streaming mastering chain.".to_string()),
    };

    Ok(PresetEnvelopeV1::new(
        metadata,
        PresetPayload::MasteringChain(Box::new(MasteringChainPresetPayload {
            chain,
            macro_bank: Some(macro_bank),
        })),
    ))
}

pub fn build_builtin_presets() -> Result<Vec<PresetEnvelopeV1>, PresetLibraryError> {
    Ok(vec![
        build_builtin_synth_preset()?,
        build_builtin_drum_kit_preset()?,
        build_builtin_mastering_preset()?,
    ])
}
