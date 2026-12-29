use std::collections::BTreeMap;

use crate::id::{AudioAssetId, PatchEdgeId, PatchNodeId, TrackId};
use crate::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode,
    PortName, PortRef,
};
use crate::preset_library::types::{
    DrumSamplerPresetPayload, PRESET_SCHEMA_VERSION_V1, PresetCategory, PresetEnvelopeV1, PresetId,
    PresetKind, PresetLibraryError, PresetMetadata, PresetPayload, SynthPatchPresetPayload,
};
use crate::preset_library::validate::normalize_tag_set;
use crate::sampler_mastering::{
    ChokeGroupId, MACRO_SLOT_COUNT, MacroBankSpec, MacroBinding, MacroCurve, MacroSlot,
    RoundRobinGroupId, SamplerFilterAdsr, SamplerFilterKind, SamplerKeyRange, SamplerMatrixSpec,
    SamplerVelocityRange, SamplerZoneId, SamplerZoneSpec,
};

use super::{FactoryInstrumentPresetSpec, PreviewNoteEvent};

pub(super) enum ParamInput {
    Float(&'static str, f64),
    Bool(&'static str, bool),
    Enum(&'static str, &'static str),
}

pub(super) struct NodeInput {
    pub(super) kind: &'static str,
    pub(super) params: Vec<ParamInput>,
}

pub(super) struct MacroSlotInput {
    pub(super) name: &'static str,
    pub(super) value: f64,
    pub(super) target_param: &'static str,
    pub(super) min_value: f64,
    pub(super) max_value: f64,
    pub(super) curve: MacroCurve,
}

pub(super) struct DrumZoneInput {
    pub(super) zone_id: u64,
    pub(super) name: &'static str,
    pub(super) asset_id: u64,
    pub(super) key: u8,
    pub(super) vel_low: u8,
    pub(super) vel_high: u8,
    pub(super) end_frame: u64,
    pub(super) pitch_semitones: i8,
    pub(super) pitch_cents: f64,
    pub(super) gain_db: f64,
    pub(super) pan: f64,
    pub(super) filter_kind: SamplerFilterKind,
    pub(super) cutoff_hz: f64,
    pub(super) resonance: f64,
    pub(super) decay_ms: f64,
    pub(super) round_robin_group: Option<u64>,
    pub(super) round_robin_order: u16,
    pub(super) choke_group: Option<u64>,
}

pub(super) fn pf(key: &'static str, value: f64) -> ParamInput {
    ParamInput::Float(key, value)
}

pub(super) fn pb(key: &'static str, value: bool) -> ParamInput {
    ParamInput::Bool(key, value)
}

pub(super) fn pe(key: &'static str, value: &'static str) -> ParamInput {
    ParamInput::Enum(key, value)
}

pub(super) fn node(kind: &'static str, params: Vec<ParamInput>) -> NodeInput {
    NodeInput { kind, params }
}

pub(super) fn macro_slot(
    name: &'static str,
    value: f64,
    target_param: &'static str,
    min_value: f64,
    max_value: f64,
    curve: MacroCurve,
) -> MacroSlotInput {
    MacroSlotInput {
        name,
        value,
        target_param,
        min_value,
        max_value,
        curve,
    }
}

fn non_empty(raw: &str) -> Result<NonEmptyString, PresetLibraryError> {
    NonEmptyString::new(raw).map_err(|_| PresetLibraryError::EmptyPresetName)
}

fn param_key(id: &str, raw: &str) -> Result<ParamKey, PresetLibraryError> {
    ParamKey::new(raw).map_err(|_| PresetLibraryError::InvalidSynthPatch {
        id: id.to_string(),
        reason: format!("invalid param key '{raw}'"),
    })
}

fn finite_param(id: &str, field: &str, value: f64) -> Result<FiniteF64, PresetLibraryError> {
    FiniteF64::new(value).map_err(|_| PresetLibraryError::NonFiniteFloat {
        id: id.to_string(),
        field: field.to_string(),
        value,
    })
}

fn build_macro_bank(
    id: &str,
    inputs: [MacroSlotInput; MACRO_SLOT_COUNT],
) -> Result<MacroBankSpec, PresetLibraryError> {
    let mut built = Vec::with_capacity(MACRO_SLOT_COUNT);
    for (idx, item) in inputs.into_iter().enumerate() {
        built.push(MacroSlot {
            index: idx as u8,
            name: non_empty(item.name)?,
            value: item.value.clamp(0.0, 1.0),
            bindings: vec![MacroBinding {
                target_param: param_key(id, item.target_param)?,
                min_value: item.min_value,
                max_value: item.max_value,
                curve: item.curve,
            }],
        });
    }
    let slots: [MacroSlot; MACRO_SLOT_COUNT] =
        built
            .try_into()
            .map_err(|_| PresetLibraryError::InvalidSynthPatch {
                id: id.to_string(),
                reason: "failed to assemble 8 macro slots".to_string(),
            })?;
    Ok(MacroBankSpec { slots })
}

fn build_linear_patch(
    id: &str,
    mut chain: Vec<NodeInput>,
    output_gain_db: f64,
) -> Result<PatchGraph, PresetLibraryError> {
    chain.push(node(
        "fx.soft_limiter",
        vec![
            pf("threshold_db", -2.5),
            pf("drive_db", 0.4),
            pf("output_gain_db", 0.0),
        ],
    ));
    chain.push(node("output", vec![pf("gain_db", output_gain_db)]));

    let mut nodes = BTreeMap::new();
    let mut edges = BTreeMap::new();
    let mut prev_node_id: Option<PatchNodeId> = None;

    for (idx, item) in chain.into_iter().enumerate() {
        let node_id = PatchNodeId::new((idx + 1) as u64);
        let kind =
            NodeKindId::new(item.kind).map_err(|_| PresetLibraryError::InvalidSynthPatch {
                id: id.to_string(),
                reason: format!("invalid node kind '{}'", item.kind),
            })?;
        let mut params = BTreeMap::new();
        for param in item.params {
            match param {
                ParamInput::Float(k, v) => {
                    params.insert(
                        param_key(id, k)?,
                        ParamValue::Float(finite_param(id, k, v)?),
                    );
                }
                ParamInput::Bool(k, v) => {
                    params.insert(param_key(id, k)?, ParamValue::Bool(v));
                }
                ParamInput::Enum(k, v) => {
                    params.insert(param_key(id, k)?, ParamValue::Enum(non_empty(v)?));
                }
            }
        }
        nodes.insert(
            node_id,
            PatchNode {
                id: node_id,
                kind,
                bypass: false,
                params,
                extra_fields: BTreeMap::new(),
            },
        );
        if let Some(prev_id) = prev_node_id {
            let edge_id = PatchEdgeId::new(idx as u64);
            edges.insert(
                edge_id,
                PatchEdge {
                    id: edge_id,
                    from: PortRef {
                        node_id: prev_id,
                        port: PortName::new("audio_out").map_err(|_| {
                            PresetLibraryError::InvalidSynthPatch {
                                id: id.to_string(),
                                reason: "invalid audio_out port".to_string(),
                            }
                        })?,
                    },
                    to: PortRef {
                        node_id,
                        port: PortName::new("audio_in").map_err(|_| {
                            PresetLibraryError::InvalidSynthPatch {
                                id: id.to_string(),
                                reason: "invalid audio_in port".to_string(),
                            }
                        })?,
                    },
                    extra_fields: BTreeMap::new(),
                },
            );
        }
        prev_node_id = Some(node_id);
    }

    let output_node = prev_node_id.ok_or_else(|| PresetLibraryError::InvalidSynthPatch {
        id: id.to_string(),
        reason: "empty patch chain".to_string(),
    })?;

    Ok(PatchGraph {
        output_node,
        nodes,
        edges,
        extra_fields: BTreeMap::new(),
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_synth_preset_spec(
    id: &str,
    name: &str,
    category: &str,
    tags: &[&str],
    description: &str,
    chain: Vec<NodeInput>,
    output_gain_db: f64,
    macros: [MacroSlotInput; MACRO_SLOT_COUNT],
    default_params_slice: &[(&str, f64)],
    preview_notes: Vec<PreviewNoteEvent>,
) -> Result<FactoryInstrumentPresetSpec, PresetLibraryError> {
    let patch = build_linear_patch(id, chain, output_gain_db)?;
    let macro_bank = build_macro_bank(id, macros)?;
    let mut default_params = BTreeMap::new();
    for &(k, v) in default_params_slice {
        default_params.insert(param_key(id, k)?, v);
    }
    let metadata = PresetMetadata {
        id: PresetId::new(id)?,
        name: non_empty(name)?,
        kind: PresetKind::SynthPatch,
        category: PresetCategory::new(category)?,
        tags: normalize_tag_set(tags.iter().copied())?,
        author: non_empty("Unbound Factory")?,
        source: non_empty("factory-m7")?,
        schema_version: PRESET_SCHEMA_VERSION_V1,
        builtin_readonly: true,
        description: Some(description.to_string()),
    };
    let envelope = PresetEnvelopeV1::new(
        metadata,
        PresetPayload::SynthPatch(Box::new(SynthPatchPresetPayload {
            patch,
            macro_bank: Some(macro_bank),
            default_params,
        })),
    );
    Ok(FactoryInstrumentPresetSpec {
        envelope,
        preview_notes,
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_drum_sampler_preset_spec(
    id: &str,
    name: &str,
    category: &str,
    tags: &[&str],
    description: &str,
    max_polyphony: u16,
    choke_fade_ms: f64,
    zones_input: &[DrumZoneInput],
    macros: [MacroSlotInput; MACRO_SLOT_COUNT],
    preview_notes: Vec<PreviewNoteEvent>,
) -> Result<FactoryInstrumentPresetSpec, PresetLibraryError> {
    let mut zones = Vec::with_capacity(zones_input.len());
    for z in zones_input {
        let zone_id = SamplerZoneId::new(z.zone_id).map_err(|source| {
            PresetLibraryError::InvalidSamplerMatrix {
                id: id.to_string(),
                source,
            }
        })?;
        let key_range = SamplerKeyRange::new(z.key, z.key).map_err(|source| {
            PresetLibraryError::InvalidSamplerMatrix {
                id: id.to_string(),
                source,
            }
        })?;
        let velocity_range =
            SamplerVelocityRange::new(z.vel_low, z.vel_high).map_err(|source| {
                PresetLibraryError::InvalidSamplerMatrix {
                    id: id.to_string(),
                    source,
                }
            })?;
        let round_robin_group = match z.round_robin_group {
            Some(group_id) => Some(RoundRobinGroupId::new(group_id).map_err(|source| {
                PresetLibraryError::InvalidSamplerMatrix {
                    id: id.to_string(),
                    source,
                }
            })?),
            None => None,
        };
        let choke_group = match z.choke_group {
            Some(group_id) => Some(ChokeGroupId::new(group_id).map_err(|source| {
                PresetLibraryError::InvalidSamplerMatrix {
                    id: id.to_string(),
                    source,
                }
            })?),
            None => None,
        };
        zones.push(SamplerZoneSpec {
            zone_id,
            name: non_empty(z.name)?,
            asset_id: AudioAssetId::new(z.asset_id),
            key_range,
            root_key: z.key,
            velocity_range,
            start_frame: 0,
            end_frame: z.end_frame,
            loop_range: None,
            pitch_semitones: z.pitch_semitones,
            pitch_cents: z.pitch_cents,
            gain_db: z.gain_db,
            pan: z.pan,
            filter_adsr: SamplerFilterAdsr {
                filter_kind: z.filter_kind,
                cutoff_hz: z.cutoff_hz,
                resonance: z.resonance,
                attack_ms: 0.4,
                decay_ms: z.decay_ms,
                sustain: 0.45,
                release_ms: 55.0,
                envelope_amount: 0.0,
            },
            round_robin_group,
            round_robin_order: z.round_robin_order,
            choke_group,
        });
    }

    let matrix = SamplerMatrixSpec {
        track_id: TrackId::new(1),
        name: non_empty(name)?,
        max_polyphony,
        choke_fade_ms,
        zones,
    };
    let macro_bank = build_macro_bank(id, macros)?;
    let metadata = PresetMetadata {
        id: PresetId::new(id)?,
        name: non_empty(name)?,
        kind: PresetKind::DrumSamplerKit,
        category: PresetCategory::new(category)?,
        tags: normalize_tag_set(tags.iter().copied())?,
        author: non_empty("Unbound Factory")?,
        source: non_empty("factory-m7")?,
        schema_version: PRESET_SCHEMA_VERSION_V1,
        builtin_readonly: true,
        description: Some(description.to_string()),
    };
    let envelope = PresetEnvelopeV1::new(
        metadata,
        PresetPayload::DrumSamplerKit(Box::new(DrumSamplerPresetPayload {
            matrix,
            macro_bank: Some(macro_bank),
        })),
    );
    Ok(FactoryInstrumentPresetSpec {
        envelope,
        preview_notes,
    })
}

fn note_ev(start_tick: u64, duration_ticks: u64, pitch: u8, velocity: u8) -> PreviewNoteEvent {
    PreviewNoteEvent {
        start_tick,
        duration_ticks,
        pitch,
        velocity,
    }
}

pub(super) fn bass_preview_notes() -> Vec<PreviewNoteEvent> {
    vec![
        note_ev(0, 720, 36, 108),
        note_ev(960, 480, 39, 102),
        note_ev(1440, 480, 41, 104),
        note_ev(1920, 720, 43, 106),
        note_ev(2880, 720, 36, 110),
    ]
}

pub(super) fn lead_preview_notes() -> Vec<PreviewNoteEvent> {
    vec![
        note_ev(0, 480, 64, 104),
        note_ev(480, 480, 67, 102),
        note_ev(960, 720, 71, 108),
        note_ev(1920, 480, 72, 106),
        note_ev(2400, 960, 76, 104),
    ]
}

pub(super) fn pad_preview_notes() -> Vec<PreviewNoteEvent> {
    vec![
        note_ev(0, 1920, 48, 86),
        note_ev(0, 1920, 55, 84),
        note_ev(0, 1920, 60, 82),
        note_ev(0, 1920, 64, 80),
        note_ev(1920, 1680, 50, 86),
        note_ev(1920, 1680, 57, 84),
        note_ev(1920, 1680, 62, 82),
        note_ev(1920, 1680, 65, 80),
    ]
}

pub(super) fn pluck_preview_notes() -> Vec<PreviewNoteEvent> {
    vec![
        note_ev(0, 360, 60, 108),
        note_ev(480, 360, 64, 102),
        note_ev(960, 360, 67, 104),
        note_ev(1440, 360, 72, 108),
        note_ev(1920, 480, 67, 100),
        note_ev(2400, 480, 64, 102),
        note_ev(2880, 600, 60, 106),
    ]
}

pub(super) fn keys_preview_notes() -> Vec<PreviewNoteEvent> {
    vec![
        note_ev(0, 960, 60, 94),
        note_ev(0, 960, 64, 90),
        note_ev(0, 960, 67, 92),
        note_ev(960, 960, 62, 94),
        note_ev(960, 960, 65, 90),
        note_ev(960, 960, 69, 92),
        note_ev(1920, 1440, 59, 92),
        note_ev(1920, 1440, 62, 90),
        note_ev(1920, 1440, 67, 94),
    ]
}

pub(super) fn drum_preview_notes() -> Vec<PreviewNoteEvent> {
    vec![
        note_ev(0, 240, 36, 118),
        note_ev(0, 180, 42, 90),
        note_ev(480, 180, 42, 84),
        note_ev(960, 240, 38, 114),
        note_ev(960, 180, 42, 92),
        note_ev(1440, 240, 46, 94),
        note_ev(1920, 240, 36, 116),
        note_ev(1920, 180, 42, 88),
        note_ev(2400, 240, 45, 104),
        note_ev(2880, 240, 38, 112),
        note_ev(2880, 240, 51, 92),
        note_ev(3360, 240, 37, 96),
    ]
}

pub(super) fn sfx_preview_notes() -> Vec<PreviewNoteEvent> {
    vec![
        note_ev(0, 1440, 48, 108),
        note_ev(480, 1440, 60, 98),
        note_ev(1920, 1440, 67, 104),
    ]
}

pub(super) fn wind_preview_notes() -> Vec<PreviewNoteEvent> {
    vec![
        note_ev(0, 720, 62, 96),
        note_ev(720, 720, 65, 98),
        note_ev(1440, 960, 69, 102),
        note_ev(2400, 1080, 74, 100),
    ]
}
