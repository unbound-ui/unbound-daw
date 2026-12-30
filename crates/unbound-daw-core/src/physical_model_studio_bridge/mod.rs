use crate::model::Project;
use crate::physical_model_patch::{
    FACTORY_PRESET_COUNT, PHYSICAL_MODELING_EXTRA_KEY, PHYSICAL_MODELING_SCHEMA_VERSION,
    PhysicalModelError, PhysicalModelPatch, PhysicalModelingProjectState,
    factory_physical_preset_by_id, factory_physical_presets, try_load_physical_modeling_state,
    try_save_physical_modeling_state,
};

pub const DEFAULT_PHYSICAL_TRACK_KEY: &str = "track_default";
pub const DEFAULT_FACTORY_PRESET_ID: &str = "guzheng_pluck";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhysicalModelingHealthReport {
    pub extra_key: &'static str,
    pub schema_version: u32,
    pub track_count: usize,
    pub user_preset_count: usize,
    pub factory_preset_count: usize,
    pub valid: bool,
    pub state_hash_hex: String,
    pub invalid_track_keys: Vec<String>,
}

pub fn load_project_physical_model_state(
    project: &Project,
) -> Result<PhysicalModelingProjectState, PhysicalModelError> {
    try_load_physical_modeling_state(project)
}

pub fn save_project_physical_model_state(
    project: &mut Project,
    state: &PhysicalModelingProjectState,
) -> Result<String, PhysicalModelError> {
    let clean = state.sanitized();
    try_save_physical_modeling_state(project, &clean)?;
    Ok(clean.canonical_hash_hex())
}

#[must_use]
pub fn default_factory_physical_patch() -> PhysicalModelPatch {
    factory_physical_preset_by_id(DEFAULT_FACTORY_PRESET_ID)
        .or_else(|| factory_physical_presets().into_iter().next())
        .unwrap_or_default()
}

pub fn load_track_physical_patch(
    project: &Project,
    track_key: &str,
) -> Result<PhysicalModelPatch, PhysicalModelError> {
    if track_key.trim().is_empty() {
        return Err(PhysicalModelError::EmptyField { field: "track_key" });
    }
    let state = try_load_physical_modeling_state(project)?;
    if let Some(patch) = state.track_patches.get(track_key) {
        return Ok(patch.sanitized());
    }
    Ok(default_factory_physical_patch())
}

pub fn save_track_physical_patch(
    project: &mut Project,
    track_key: &str,
    patch: &PhysicalModelPatch,
) -> Result<String, PhysicalModelError> {
    if track_key.trim().is_empty() {
        return Err(PhysicalModelError::EmptyField { field: "track_key" });
    }
    let clean = patch.sanitized();
    clean.validate()?;
    let mut state = try_load_physical_modeling_state(project)?;
    state.track_patches.insert(track_key.to_owned(), clean);
    try_save_physical_modeling_state(project, &state)?;
    Ok(state.canonical_hash_hex())
}

pub fn apply_factory_preset_to_track(
    project: &mut Project,
    track_key: &str,
    preset_id: &str,
) -> Result<PhysicalModelPatch, PhysicalModelError> {
    if track_key.trim().is_empty() {
        return Err(PhysicalModelError::EmptyField { field: "track_key" });
    }
    if preset_id.trim().is_empty() {
        return Err(PhysicalModelError::EmptyField { field: "preset_id" });
    }
    let Some(preset) = factory_physical_preset_by_id(preset_id) else {
        return Err(PhysicalModelError::InvalidStatePayload {
            detail: format!("unknown_factory_preset:{preset_id}"),
        });
    };
    let clean = preset.sanitized();
    clean.validate()?;
    let mut state = try_load_physical_modeling_state(project)?;
    state
        .track_patches
        .insert(track_key.to_owned(), clean.clone());
    try_save_physical_modeling_state(project, &state)?;
    Ok(clean)
}

pub fn save_user_physical_preset(
    project: &mut Project,
    patch: &PhysicalModelPatch,
) -> Result<String, PhysicalModelError> {
    let clean = patch.sanitized();
    clean.validate()?;
    let mut state = try_load_physical_modeling_state(project)?;
    state.user_presets.insert(clean.id.clone(), clean);
    try_save_physical_modeling_state(project, &state)?;
    Ok(state.canonical_hash_hex())
}

#[must_use]
pub fn physical_modeling_health_check(project: &Project) -> PhysicalModelingHealthReport {
    match try_load_physical_modeling_state(project) {
        Ok(state) => {
            let mut invalid_track_keys = Vec::new();
            for (track_key, patch) in &state.track_patches {
                if patch.validate().is_err() {
                    invalid_track_keys.push(track_key.clone());
                }
            }
            for (preset_id, patch) in &state.user_presets {
                if patch.validate().is_err() {
                    invalid_track_keys.push(preset_id.clone());
                }
            }
            let valid = state.schema_version == PHYSICAL_MODELING_SCHEMA_VERSION
                && invalid_track_keys.is_empty();
            PhysicalModelingHealthReport {
                extra_key: PHYSICAL_MODELING_EXTRA_KEY,
                schema_version: state.schema_version,
                track_count: state.track_patches.len(),
                user_preset_count: state.user_presets.len(),
                factory_preset_count: FACTORY_PRESET_COUNT,
                valid,
                state_hash_hex: state.canonical_hash_hex(),
                invalid_track_keys,
            }
        }
        Err(_) => PhysicalModelingHealthReport {
            extra_key: PHYSICAL_MODELING_EXTRA_KEY,
            schema_version: 0,
            track_count: 0,
            user_preset_count: 0,
            factory_preset_count: FACTORY_PRESET_COUNT,
            valid: false,
            state_hash_hex: String::new(),
            invalid_track_keys: Vec::new(),
        },
    }
}
