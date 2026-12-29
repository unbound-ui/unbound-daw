pub mod drums_glue;
pub mod edm_loudness;
pub mod lofi_creative;
pub mod mastering_tape;
pub mod spatial_ambient;
pub mod vocal_lead;

use std::collections::BTreeMap;

use crate::id::{PatchEdgeId, PatchNodeId};
use crate::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode,
    PortName, PortRef,
};
use crate::preset_library::types::{
    MasteringChainPresetPayload, PRESET_SCHEMA_VERSION_V1, PresetCategory, PresetEnvelopeV1,
    PresetId, PresetKind, PresetLibraryError, PresetMetadata, PresetPayload,
    SynthPatchPresetPayload,
};
use crate::preset_library::validate::{normalize_tag_set, validate_preset_envelope};
use crate::sampler_mastering::{
    DynamicEqBandSpec, MACRO_SLOT_COUNT, MacroBankSpec, MacroBinding, MacroCurve, MacroSlot,
    MasteringChainSpec, MasteringLimiterSpec, MasteringPresetKind, validate_macro_bank,
    validate_mastering_chain,
};

pub const FACTORY_FX_AUTHOR: &str = "Unbound Studio";
pub const FACTORY_FX_SOURCE: &str = "factory-m7";

const NODE_KIND_OUTPUT: &str = "output";
const PORT_AUDIO_IN: &str = "audio_in";
const PORT_AUDIO_OUT: &str = "audio_out";

#[derive(Clone, Copy)]
pub(crate) enum ParamSpecVal<'a> {
    Float(f64),
    Bool(bool),
    Enum(&'a str),
}

#[derive(Clone, Copy)]
pub(crate) struct NodeBlueprint<'a> {
    pub kind: &'a str,
    pub params: &'a [(&'a str, ParamSpecVal<'a>)],
}

#[derive(Clone, Copy)]
pub(crate) struct MacroBindingBlueprint<'a> {
    pub target_param: &'a str,
    pub min_value: f64,
    pub max_value: f64,
    pub curve: MacroCurve,
}

#[derive(Clone, Copy)]
pub(crate) struct MacroSlotBlueprint<'a> {
    pub name: &'a str,
    pub value: f64,
    pub bindings: &'a [MacroBindingBlueprint<'a>],
}

#[derive(Clone, Copy)]
pub(crate) struct FxChainBlueprint<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub category: &'a str,
    pub tags: &'a [&'a str],
    pub description: &'a str,
    pub nodes: &'a [NodeBlueprint<'a>],
    pub macros: [MacroSlotBlueprint<'a>; MACRO_SLOT_COUNT],
    pub default_params: &'a [(&'a str, f64)],
}

#[derive(Clone, Copy)]
pub(crate) struct DynamicEqBandBlueprint<'a> {
    pub band_id: &'a str,
    pub frequency_hz: f64,
    pub q: f64,
    pub static_gain_db: f64,
    pub dynamic_threshold_db: f64,
    pub max_dynamic_gain_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
}

#[derive(Clone, Copy)]
pub(crate) struct MasteringBlueprint<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub category: &'a str,
    pub tags: &'a [&'a str],
    pub description: &'a str,
    pub preset_kind: MasteringPresetKind,
    pub dynamic_eq_bands: &'a [DynamicEqBandBlueprint<'a>],
    pub true_peak_ceiling_dbtp: f64,
    pub limiter_release_ms: f64,
    pub limiter_lookahead_ms: f64,
    pub target_lufs: f64,
    pub saturation_drive_db: f64,
    pub stereo_width: f64,
    pub macros: [MacroSlotBlueprint<'a>; MACRO_SLOT_COUNT],
}

fn non_empty_name(raw: &str) -> Result<NonEmptyString, PresetLibraryError> {
    NonEmptyString::new(raw).map_err(|_| PresetLibraryError::EmptyPresetName)
}

fn non_empty_author(raw: &str) -> Result<NonEmptyString, PresetLibraryError> {
    NonEmptyString::new(raw).map_err(|_| PresetLibraryError::EmptyAuthor)
}

fn non_empty_source(raw: &str) -> Result<NonEmptyString, PresetLibraryError> {
    NonEmptyString::new(raw).map_err(|_| PresetLibraryError::EmptySource)
}

fn make_param_key(id: &str, raw: &str) -> Result<ParamKey, PresetLibraryError> {
    ParamKey::new(raw).map_err(|_| PresetLibraryError::InvalidSynthPatch {
        id: id.to_string(),
        reason: format!("invalid param key '{raw}'"),
    })
}

fn make_port_name(id: &str, raw: &str) -> Result<PortName, PresetLibraryError> {
    PortName::new(raw).map_err(|_| PresetLibraryError::InvalidSynthPatch {
        id: id.to_string(),
        reason: format!("invalid port name '{raw}'"),
    })
}

fn make_node_kind(id: &str, raw: &str) -> Result<NodeKindId, PresetLibraryError> {
    NodeKindId::new(raw).map_err(|_| PresetLibraryError::InvalidSynthPatch {
        id: id.to_string(),
        reason: format!("invalid node kind '{raw}'"),
    })
}

fn build_macro_bank(
    preset_id: &str,
    specs: &[MacroSlotBlueprint<'_>; MACRO_SLOT_COUNT],
) -> Result<MacroBankSpec, PresetLibraryError> {
    let mut slots_vec = Vec::with_capacity(MACRO_SLOT_COUNT);
    for (idx, spec) in specs.iter().enumerate() {
        let index = u8::try_from(idx).map_err(|_| PresetLibraryError::InvalidSynthPatch {
            id: preset_id.to_string(),
            reason: "macro slot index overflow".to_string(),
        })?;
        let mut bindings = Vec::with_capacity(spec.bindings.len());
        for b in spec.bindings {
            bindings.push(MacroBinding {
                target_param: make_param_key(preset_id, b.target_param)?,
                min_value: b.min_value,
                max_value: b.max_value,
                curve: b.curve,
            });
        }
        slots_vec.push(MacroSlot {
            index,
            name: non_empty_name(spec.name)?,
            value: spec.value,
            bindings,
        });
    }
    let slots: [MacroSlot; MACRO_SLOT_COUNT] =
        slots_vec
            .try_into()
            .map_err(|_| PresetLibraryError::InvalidSynthPatch {
                id: preset_id.to_string(),
                reason: "failed to construct 8-slot macro bank".to_string(),
            })?;
    let bank = MacroBankSpec { slots };
    validate_macro_bank(&bank).map_err(|source| PresetLibraryError::InvalidMacroBank {
        id: preset_id.to_string(),
        source,
    })?;
    Ok(bank)
}

pub(crate) fn build_fx_chain_envelope(
    bp: &FxChainBlueprint<'_>,
) -> Result<PresetEnvelopeV1, PresetLibraryError> {
    if bp.nodes.is_empty() {
        return Err(PresetLibraryError::EmptyPayload {
            id: bp.id.to_string(),
            reason: "fx chain blueprint must contain at least one fx node",
        });
    }

    let output_id_num =
        u64::try_from(bp.nodes.len() + 1).map_err(|_| PresetLibraryError::InvalidSynthPatch {
            id: bp.id.to_string(),
            reason: "fx node count overflow".to_string(),
        })?;

    let output_node = PatchNode {
        id: PatchNodeId::new(output_id_num),
        kind: make_node_kind(bp.id, NODE_KIND_OUTPUT)?,
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    };
    let mut graph = PatchGraph::new(output_node);

    for (idx, node_bp) in bp.nodes.iter().enumerate() {
        let node_id_num =
            u64::try_from(idx + 1).map_err(|_| PresetLibraryError::InvalidSynthPatch {
                id: bp.id.to_string(),
                reason: "fx node id overflow".to_string(),
            })?;
        let node_id = PatchNodeId::new(node_id_num);
        let mut params = BTreeMap::new();
        for &(key_raw, val_spec) in node_bp.params {
            let key = make_param_key(bp.id, key_raw)?;
            let val = match val_spec {
                ParamSpecVal::Float(v) => ParamValue::Float(FiniteF64::new(v).map_err(|_| {
                    PresetLibraryError::NonFiniteFloat {
                        id: bp.id.to_string(),
                        field: key_raw.to_string(),
                        value: v,
                    }
                })?),
                ParamSpecVal::Bool(b) => ParamValue::Bool(b),
                ParamSpecVal::Enum(s) => ParamValue::Enum(non_empty_name(s)?),
            };
            params.insert(key, val);
        }
        graph.nodes.insert(
            node_id,
            PatchNode {
                id: node_id,
                kind: make_node_kind(bp.id, node_bp.kind)?,
                bypass: false,
                params,
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let out_port = make_port_name(bp.id, PORT_AUDIO_OUT)?;
    let in_port = make_port_name(bp.id, PORT_AUDIO_IN)?;
    for edge_idx in 1..output_id_num {
        let edge_id = PatchEdgeId::new(edge_idx);
        graph.edges.insert(
            edge_id,
            PatchEdge {
                id: edge_id,
                from: PortRef {
                    node_id: PatchNodeId::new(edge_idx),
                    port: out_port.clone(),
                },
                to: PortRef {
                    node_id: PatchNodeId::new(edge_idx + 1),
                    port: in_port.clone(),
                },
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let macro_bank = build_macro_bank(bp.id, &bp.macros)?;
    let mut default_params = BTreeMap::new();
    for &(key_raw, value) in bp.default_params {
        if !value.is_finite() {
            return Err(PresetLibraryError::NonFiniteFloat {
                id: bp.id.to_string(),
                field: key_raw.to_string(),
                value,
            });
        }
        default_params.insert(make_param_key(bp.id, key_raw)?, value);
    }

    let metadata = PresetMetadata {
        id: PresetId::new(bp.id)?,
        name: non_empty_name(bp.name)?,
        kind: PresetKind::SynthPatch,
        category: PresetCategory::new(bp.category)?,
        tags: normalize_tag_set(bp.tags.iter().copied())?,
        author: non_empty_author(FACTORY_FX_AUTHOR)?,
        source: non_empty_source(FACTORY_FX_SOURCE)?,
        schema_version: PRESET_SCHEMA_VERSION_V1,
        builtin_readonly: true,
        description: Some(bp.description.to_string()),
    };

    let envelope = PresetEnvelopeV1::new(
        metadata,
        PresetPayload::SynthPatch(Box::new(SynthPatchPresetPayload {
            patch: graph,
            macro_bank: Some(macro_bank),
            default_params,
        })),
    );
    validate_preset_envelope(&envelope)?;
    Ok(envelope)
}

pub(crate) fn build_mastering_envelope(
    bp: &MasteringBlueprint<'_>,
) -> Result<PresetEnvelopeV1, PresetLibraryError> {
    let mut bands = Vec::with_capacity(bp.dynamic_eq_bands.len());
    for b in bp.dynamic_eq_bands {
        bands.push(DynamicEqBandSpec {
            band_id: non_empty_name(b.band_id)?,
            frequency_hz: b.frequency_hz,
            q: b.q,
            static_gain_db: b.static_gain_db,
            dynamic_threshold_db: b.dynamic_threshold_db,
            max_dynamic_gain_db: b.max_dynamic_gain_db,
            attack_ms: b.attack_ms,
            release_ms: b.release_ms,
            enabled: true,
        });
    }

    let chain = MasteringChainSpec {
        preset: bp.preset_kind,
        sidechain: None,
        dynamic_eq_bands: bands,
        limiter: MasteringLimiterSpec {
            true_peak_ceiling_dbtp: bp.true_peak_ceiling_dbtp,
            release_ms: bp.limiter_release_ms,
            lookahead_ms: bp.limiter_lookahead_ms,
            target_lufs: bp.target_lufs,
        },
        saturation_drive_db: bp.saturation_drive_db,
        stereo_width: bp.stereo_width,
        bypass: false,
    };
    validate_mastering_chain(&chain, None).map_err(|source| {
        PresetLibraryError::InvalidMasteringChain {
            id: bp.id.to_string(),
            source,
        }
    })?;

    let macro_bank = build_macro_bank(bp.id, &bp.macros)?;

    let metadata = PresetMetadata {
        id: PresetId::new(bp.id)?,
        name: non_empty_name(bp.name)?,
        kind: PresetKind::MasteringChain,
        category: PresetCategory::new(bp.category)?,
        tags: normalize_tag_set(bp.tags.iter().copied())?,
        author: non_empty_author(FACTORY_FX_AUTHOR)?,
        source: non_empty_source(FACTORY_FX_SOURCE)?,
        schema_version: PRESET_SCHEMA_VERSION_V1,
        builtin_readonly: true,
        description: Some(bp.description.to_string()),
    };

    let envelope = PresetEnvelopeV1::new(
        metadata,
        PresetPayload::MasteringChain(Box::new(MasteringChainPresetPayload {
            chain,
            macro_bank: Some(macro_bank),
        })),
    );
    validate_preset_envelope(&envelope)?;
    Ok(envelope)
}

pub(crate) fn build_fx_batch(
    blueprints: &[FxChainBlueprint<'_>],
) -> Result<Vec<PresetEnvelopeV1>, PresetLibraryError> {
    let mut out = Vec::with_capacity(blueprints.len());
    for bp in blueprints {
        out.push(build_fx_chain_envelope(bp)?);
    }
    Ok(out)
}

pub(crate) fn build_mastering_batch(
    blueprints: &[MasteringBlueprint<'_>],
) -> Result<Vec<PresetEnvelopeV1>, PresetLibraryError> {
    let mut out = Vec::with_capacity(blueprints.len());
    for bp in blueprints {
        out.push(build_mastering_envelope(bp)?);
    }
    Ok(out)
}

pub fn build_factory_fx_chain_presets() -> Result<Vec<PresetEnvelopeV1>, PresetLibraryError> {
    let mut presets = Vec::with_capacity(48);
    presets.extend(drums_glue::build_drums_glue_presets()?);
    presets.extend(vocal_lead::build_vocal_lead_presets()?);
    presets.extend(mastering_tape::build_mastering_tape_presets()?);
    presets.extend(lofi_creative::build_lofi_creative_presets()?);
    presets.extend(spatial_ambient::build_spatial_ambient_presets()?);
    presets.extend(edm_loudness::build_edm_loudness_presets()?);
    Ok(presets)
}
