use std::collections::BTreeSet;

use crate::patch::PatchGraph;
use crate::preset_library::types::{
    DrumSamplerPresetPayload, MAX_PRESET_TAGS_PER_ITEM, MasteringChainPresetPayload,
    PRESET_SCHEMA_VERSION_V1, PresetCategory, PresetEnvelopeV1, PresetId, PresetLibraryError,
    PresetMetadata, PresetPayload, PresetTag, SynthPatchPresetPayload,
};
use crate::sampler_mastering::{
    validate_macro_bank, validate_mastering_chain, validate_sampler_matrix,
};

pub fn normalize_tag_set<I, S>(tags: I) -> Result<BTreeSet<PresetTag>, PresetLibraryError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut set = BTreeSet::new();
    for raw in tags {
        set.insert(PresetTag::new(raw)?);
    }
    if set.len() > MAX_PRESET_TAGS_PER_ITEM {
        return Err(PresetLibraryError::TooManyTags {
            count: set.len(),
            max: MAX_PRESET_TAGS_PER_ITEM,
        });
    }
    Ok(set)
}

pub fn validate_preset_metadata(metadata: &PresetMetadata) -> Result<(), PresetLibraryError> {
    if metadata.schema_version != PRESET_SCHEMA_VERSION_V1 {
        return Err(PresetLibraryError::UnsupportedSchemaVersion {
            found: metadata.schema_version,
            expected: PRESET_SCHEMA_VERSION_V1,
        });
    }
    PresetId::new(metadata.id.as_str())?;
    if metadata.name.as_str().trim().is_empty() {
        return Err(PresetLibraryError::EmptyPresetName);
    }
    if metadata.author.as_str().trim().is_empty() {
        return Err(PresetLibraryError::EmptyAuthor);
    }
    if metadata.source.as_str().trim().is_empty() {
        return Err(PresetLibraryError::EmptySource);
    }
    PresetCategory::new(metadata.category.as_str())?;
    if metadata.tags.len() > MAX_PRESET_TAGS_PER_ITEM {
        return Err(PresetLibraryError::TooManyTags {
            count: metadata.tags.len(),
            max: MAX_PRESET_TAGS_PER_ITEM,
        });
    }
    for tag in &metadata.tags {
        PresetTag::new(tag.as_str())?;
    }
    Ok(())
}

fn validate_synth_patch_graph(id: &str, graph: &PatchGraph) -> Result<(), PresetLibraryError> {
    if graph.nodes.is_empty() {
        return Err(PresetLibraryError::EmptyPayload {
            id: id.to_string(),
            reason: "synth patch graph must contain at least one node",
        });
    }
    if !graph.nodes.contains_key(&graph.output_node) {
        return Err(PresetLibraryError::InvalidSynthPatch {
            id: id.to_string(),
            reason: format!(
                "output node {} does not exist in patch graph",
                graph.output_node.get()
            ),
        });
    }
    for (&key, node) in &graph.nodes {
        if key != node.id {
            return Err(PresetLibraryError::InvalidSynthPatch {
                id: id.to_string(),
                reason: format!(
                    "node map key {} does not match node id {}",
                    key.get(),
                    node.id.get()
                ),
            });
        }
    }
    for (&key, edge) in &graph.edges {
        if key != edge.id {
            return Err(PresetLibraryError::InvalidSynthPatch {
                id: id.to_string(),
                reason: format!(
                    "edge map key {} does not match edge id {}",
                    key.get(),
                    edge.id.get()
                ),
            });
        }
        if !graph.nodes.contains_key(&edge.from.node_id) {
            return Err(PresetLibraryError::InvalidSynthPatch {
                id: id.to_string(),
                reason: format!(
                    "edge {} references missing source node {}",
                    edge.id.get(),
                    edge.from.node_id.get()
                ),
            });
        }
        if !graph.nodes.contains_key(&edge.to.node_id) {
            return Err(PresetLibraryError::InvalidSynthPatch {
                id: id.to_string(),
                reason: format!(
                    "edge {} references missing target node {}",
                    edge.id.get(),
                    edge.to.node_id.get()
                ),
            });
        }
    }
    Ok(())
}

fn validate_synth_payload(
    id: &str,
    payload: &SynthPatchPresetPayload,
) -> Result<(), PresetLibraryError> {
    validate_synth_patch_graph(id, &payload.patch)?;
    for (param_key, &value) in &payload.default_params {
        if !value.is_finite() {
            return Err(PresetLibraryError::NonFiniteFloat {
                id: id.to_string(),
                field: format!("default_params.{}", param_key.as_str()),
                value,
            });
        }
    }
    if let Some(macro_bank) = &payload.macro_bank {
        validate_macro_bank(macro_bank).map_err(|source| PresetLibraryError::InvalidMacroBank {
            id: id.to_string(),
            source,
        })?;
    }
    Ok(())
}

fn validate_drum_sampler_payload(
    id: &str,
    payload: &DrumSamplerPresetPayload,
) -> Result<(), PresetLibraryError> {
    if payload.matrix.zones.is_empty() {
        return Err(PresetLibraryError::EmptyPayload {
            id: id.to_string(),
            reason: "drum/sampler kit must contain at least one zone",
        });
    }
    validate_sampler_matrix(&payload.matrix, None).map_err(|source| {
        PresetLibraryError::InvalidSamplerMatrix {
            id: id.to_string(),
            source,
        }
    })?;
    if let Some(macro_bank) = &payload.macro_bank {
        validate_macro_bank(macro_bank).map_err(|source| PresetLibraryError::InvalidMacroBank {
            id: id.to_string(),
            source,
        })?;
    }
    Ok(())
}

fn validate_mastering_payload(
    id: &str,
    payload: &MasteringChainPresetPayload,
) -> Result<(), PresetLibraryError> {
    validate_mastering_chain(&payload.chain, None).map_err(|source| {
        PresetLibraryError::InvalidMasteringChain {
            id: id.to_string(),
            source,
        }
    })?;
    if let Some(macro_bank) = &payload.macro_bank {
        validate_macro_bank(macro_bank).map_err(|source| PresetLibraryError::InvalidMacroBank {
            id: id.to_string(),
            source,
        })?;
    }
    Ok(())
}

pub fn validate_preset_envelope(envelope: &PresetEnvelopeV1) -> Result<(), PresetLibraryError> {
    if envelope.schema_version != PRESET_SCHEMA_VERSION_V1 {
        return Err(PresetLibraryError::UnsupportedSchemaVersion {
            found: envelope.schema_version,
            expected: PRESET_SCHEMA_VERSION_V1,
        });
    }
    if envelope.schema_version != envelope.metadata.schema_version {
        return Err(PresetLibraryError::SchemaVersionMismatch {
            envelope_version: envelope.schema_version,
            metadata_version: envelope.metadata.schema_version,
        });
    }
    validate_preset_metadata(&envelope.metadata)?;
    let payload_kind = envelope.payload.kind();
    if envelope.metadata.kind != payload_kind {
        return Err(PresetLibraryError::KindPayloadMismatch {
            metadata_kind: envelope.metadata.kind,
            payload_kind,
        });
    }
    let id = envelope.metadata.id.as_str();
    match &envelope.payload {
        PresetPayload::SynthPatch(payload) => validate_synth_payload(id, payload),
        PresetPayload::DrumSamplerKit(payload) => validate_drum_sampler_payload(id, payload),
        PresetPayload::MasteringChain(payload) => validate_mastering_payload(id, payload),
    }
}
