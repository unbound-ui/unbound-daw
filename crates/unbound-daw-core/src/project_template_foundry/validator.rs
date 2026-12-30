use std::collections::BTreeSet;

use crate::project_template_foundry::error::TemplateFoundryError;
use crate::project_template_foundry::types::{
    MAX_CUSTOM_TEMPLATES, MAX_ESTIMATED_BARS, MAX_TEMPLATE_BPM_MILLI, MAX_TEMPLATE_BUSES,
    MAX_TEMPLATE_GAIN_DB, MAX_TEMPLATE_ID_LEN, MAX_TEMPLATE_PAN, MAX_TEMPLATE_TRACKS,
    MIN_TEMPLATE_BPM_MILLI, MIN_TEMPLATE_GAIN_DB, MIN_TEMPLATE_PAN, ProjectTemplateSpec,
    TEMPLATE_FOUNDRY_SCHEMA_V1, TemplateFoundryMetadata,
};

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

fn is_valid_template_id(id: &str) -> bool {
    if id.is_empty() || id.len() > MAX_TEMPLATE_ID_LEN {
        return false;
    }
    id.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn is_valid_time_sig_den(den: u8) -> bool {
    matches!(den, 1 | 2 | 4 | 8 | 16 | 32)
}

fn validate_non_empty(value: &str, field_name: &str) -> Result<(), TemplateFoundryError> {
    if value.trim().is_empty() {
        return Err(TemplateFoundryError::EmptyField(field_name.to_string()));
    }
    Ok(())
}

fn validate_chinese_name(value: &str, field_name: &str) -> Result<(), TemplateFoundryError> {
    validate_non_empty(value, field_name)?;
    if !contains_cjk(value) {
        return Err(TemplateFoundryError::NonChineseName(value.to_string()));
    }
    Ok(())
}

fn validate_gain_db(value: f32, label: &str) -> Result<(), TemplateFoundryError> {
    if !value.is_finite() || !(MIN_TEMPLATE_GAIN_DB..=MAX_TEMPLATE_GAIN_DB).contains(&value) {
        return Err(TemplateFoundryError::InvalidGainDb {
            label: label.to_string(),
            value: value.to_string(),
        });
    }
    Ok(())
}

pub fn validate_template_spec(spec: &ProjectTemplateSpec) -> Result<(), TemplateFoundryError> {
    if !is_valid_template_id(&spec.template_id) {
        return Err(TemplateFoundryError::InvalidTemplateId(
            spec.template_id.clone(),
        ));
    }
    validate_chinese_name(&spec.title_zh, "title_zh")?;
    validate_chinese_name(&spec.subtitle_zh, "subtitle_zh")?;
    validate_chinese_name(&spec.key_signature_zh, "key_signature_zh")?;
    validate_non_empty(&spec.recommended_studio_tab, "recommended_studio_tab")?;

    if !(MIN_TEMPLATE_BPM_MILLI..=MAX_TEMPLATE_BPM_MILLI).contains(&spec.bpm_milli) {
        return Err(TemplateFoundryError::InvalidBpm(spec.bpm_milli));
    }
    if spec.time_sig_num == 0 || spec.time_sig_num > 32 || !is_valid_time_sig_den(spec.time_sig_den)
    {
        return Err(TemplateFoundryError::InvalidTimeSignature(
            spec.time_sig_num,
            spec.time_sig_den,
        ));
    }
    if spec.estimated_bars == 0 || spec.estimated_bars > MAX_ESTIMATED_BARS {
        return Err(TemplateFoundryError::InvalidEstimatedBars(
            spec.estimated_bars,
        ));
    }
    if spec.tracks.len() > MAX_TEMPLATE_TRACKS {
        return Err(TemplateFoundryError::TooManyTracks {
            actual: spec.tracks.len(),
            max: MAX_TEMPLATE_TRACKS,
        });
    }
    if spec.buses.len() > MAX_TEMPLATE_BUSES {
        return Err(TemplateFoundryError::TooManyBuses {
            actual: spec.buses.len(),
            max: MAX_TEMPLATE_BUSES,
        });
    }

    let mut bus_indices = BTreeSet::new();
    for bus in &spec.buses {
        if usize::from(bus.bus_index) >= MAX_TEMPLATE_BUSES {
            return Err(TemplateFoundryError::InvalidBusIndex(bus.bus_index));
        }
        if !bus_indices.insert(bus.bus_index) {
            return Err(TemplateFoundryError::DuplicateBusIndex(bus.bus_index));
        }
        validate_chinese_name(&bus.title_zh, "bus.title_zh")?;
        validate_chinese_name(&bus.role_tag_zh, "bus.role_tag_zh")?;
        validate_gain_db(bus.default_gain_db, &bus.title_zh)?;
        for insert_id in &bus.insert_chain_ids {
            if insert_id.trim().is_empty() {
                return Err(TemplateFoundryError::EmptyInsertId(bus.title_zh.clone()));
            }
        }
    }

    let mut track_indices = BTreeSet::new();
    for track in &spec.tracks {
        if !track_indices.insert(track.track_index) {
            return Err(TemplateFoundryError::DuplicateTrackIndex(track.track_index));
        }
        validate_chinese_name(&track.title_zh, "track.title_zh")?;
        validate_chinese_name(&track.role_tag_zh, "track.role_tag_zh")?;
        validate_gain_db(track.default_gain_db, &track.title_zh)?;
        if !track.pan_norm.is_finite()
            || !(MIN_TEMPLATE_PAN..=MAX_TEMPLATE_PAN).contains(&track.pan_norm)
        {
            return Err(TemplateFoundryError::InvalidPan {
                track_index: track.track_index,
                value: track.pan_norm.to_string(),
            });
        }
        if let Some(target_bus) = track.bus_target_index
            && !bus_indices.contains(&target_bus)
        {
            return Err(TemplateFoundryError::DanglingBusTarget {
                track_index: track.track_index,
                bus_index: target_bus,
            });
        }
        for insert_id in &track.insert_chain_ids {
            if insert_id.trim().is_empty() {
                return Err(TemplateFoundryError::EmptyInsertId(track.title_zh.clone()));
            }
        }
    }

    Ok(())
}

pub fn validate_template_metadata(
    meta: &TemplateFoundryMetadata,
) -> Result<(), TemplateFoundryError> {
    if meta.schema_version != TEMPLATE_FOUNDRY_SCHEMA_V1 {
        return Err(TemplateFoundryError::UnsupportedSchemaVersion(
            meta.schema_version,
        ));
    }
    if meta.custom_templates.len() > MAX_CUSTOM_TEMPLATES {
        return Err(TemplateFoundryError::CustomTemplateLimitExceeded {
            actual: meta.custom_templates.len(),
            max: MAX_CUSTOM_TEMPLATES,
        });
    }
    for (key, spec) in &meta.custom_templates {
        if key != &spec.template_id {
            return Err(TemplateFoundryError::CustomTemplateKeyMismatch {
                key: key.clone(),
                template_id: spec.template_id.clone(),
            });
        }
        validate_template_spec(spec)?;
    }
    for pinned_id in &meta.pinned_template_ids {
        if pinned_id.trim().is_empty() {
            return Err(TemplateFoundryError::InvalidTemplateId(pinned_id.clone()));
        }
    }
    Ok(())
}
