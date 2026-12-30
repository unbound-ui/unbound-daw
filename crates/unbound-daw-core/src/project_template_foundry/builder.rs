use std::collections::BTreeMap;

use crate::project_template_foundry::error::TemplateFoundryError;
use crate::project_template_foundry::types::{
    InstantiatedBus, InstantiatedTemplatePlan, InstantiatedTrack, ProjectTemplateSpec,
    TemplateFoundryMetadata,
};
use crate::project_template_foundry::validator::validate_template_spec;

pub fn instantiate_template_blueprint(
    spec: &ProjectTemplateSpec,
    project_title_zh: &str,
) -> Result<InstantiatedTemplatePlan, TemplateFoundryError> {
    validate_template_spec(spec)?;
    let trimmed_title = project_title_zh.trim();
    if trimmed_title.is_empty() {
        return Err(TemplateFoundryError::EmptyField(
            "project_title_zh".to_string(),
        ));
    }

    let mut buses = Vec::with_capacity(spec.buses.len());
    for bus in &spec.buses {
        buses.push(InstantiatedBus {
            bus_index: bus.bus_index,
            title_zh: bus.title_zh.clone(),
            role_tag_zh: bus.role_tag_zh.clone(),
            default_gain_db: bus.default_gain_db,
            insert_chain_ids: bus.insert_chain_ids.clone(),
        });
    }
    buses.sort_by_key(|b| b.bus_index);

    let mut tracks = Vec::with_capacity(spec.tracks.len());
    let mut routing_edges = BTreeMap::new();
    for track in &spec.tracks {
        if let Some(bus_index) = track.bus_target_index {
            routing_edges.insert(track.track_index, bus_index);
        }
        tracks.push(InstantiatedTrack {
            track_index: track.track_index,
            title_zh: track.title_zh.clone(),
            role_tag_zh: track.role_tag_zh.clone(),
            color_slot: track.color_slot,
            default_gain_db: track.default_gain_db,
            pan_norm: track.pan_norm,
            bus_target_index: track.bus_target_index,
            insert_chain_ids: track.insert_chain_ids.clone(),
            armed_for_record: track.armed_for_record,
        });
    }
    tracks.sort_by_key(|t| t.track_index);

    Ok(InstantiatedTemplatePlan {
        template_id: spec.template_id.clone(),
        project_title_zh: trimmed_title.to_string(),
        category: spec.category,
        bpm_milli: spec.bpm_milli,
        time_sig_num: spec.time_sig_num,
        time_sig_den: spec.time_sig_den,
        key_signature_zh: spec.key_signature_zh.clone(),
        estimated_bars: spec.estimated_bars,
        tracks,
        buses,
        routing_edges,
        recommended_studio_tab: spec.recommended_studio_tab.clone(),
        metadata: TemplateFoundryMetadata::new(spec.template_id.clone()),
    })
}
