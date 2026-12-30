use serde::{Deserialize, Serialize};

use crate::model::Project;
use crate::modular_patch_graph::{
    MODULAR_CV_EXTENSION_KEY, MODULAR_PATCH_SCHEMA_VERSION_V1, compile_patch_plan,
    load_project_modular_patch,
};

pub const MODULAR_ISOLATED_SIBLING_KEYS: &[&str] = &[
    "modular_grid_v1",
    "wavetable_foundry_v1",
    "instrument_builder_v1",
    "sound_library_v1",
    "foley_studio_v1",
    "tuning_system_v1",
    "film_scoring_v1",
    "spatial_studio_v1",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModularExtensionDescriptor {
    pub extension_key: String,
    pub schema_version: u32,
    pub display_name: String,
    pub isolated_sibling_keys: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModularExtensionHealth {
    pub extension_key: String,
    pub present: bool,
    pub checksum_valid: bool,
    pub plan_valid: bool,
    pub module_count: usize,
    pub cable_count: usize,
    pub feedback_edge_count: usize,
    pub checksum_fnv1a: u64,
    pub coexisting_other_keys: Vec<String>,
    pub diagnostic: Option<String>,
}

pub fn modular_cv_extension_descriptor() -> ModularExtensionDescriptor {
    ModularExtensionDescriptor {
        extension_key: MODULAR_CV_EXTENSION_KEY.to_string(),
        schema_version: MODULAR_PATCH_SCHEMA_VERSION_V1,
        display_name: "模块化机架跳线工坊".to_string(),
        isolated_sibling_keys: MODULAR_ISOLATED_SIBLING_KEYS
            .iter()
            .map(|k| (*k).to_string())
            .collect(),
    }
}

pub fn modular_cv_health_check(project: &Project) -> ModularExtensionHealth {
    let coexisting_other_keys: Vec<String> = project
        .extra_fields
        .keys()
        .filter(|k| k.as_str() != MODULAR_CV_EXTENSION_KEY)
        .cloned()
        .collect();

    if !project.extra_fields.contains_key(MODULAR_CV_EXTENSION_KEY) {
        return ModularExtensionHealth {
            extension_key: MODULAR_CV_EXTENSION_KEY.to_string(),
            present: false,
            checksum_valid: true,
            plan_valid: true,
            module_count: 0,
            cable_count: 0,
            feedback_edge_count: 0,
            checksum_fnv1a: 0,
            coexisting_other_keys,
            diagnostic: None,
        };
    }

    match load_project_modular_patch(project, true) {
        Ok(Some(patch)) => match compile_patch_plan(&patch) {
            Ok(plan) => ModularExtensionHealth {
                extension_key: MODULAR_CV_EXTENSION_KEY.to_string(),
                present: true,
                checksum_valid: true,
                plan_valid: true,
                module_count: patch.modules.len(),
                cable_count: patch.cables.len(),
                feedback_edge_count: plan.feedback_delay_cables.len(),
                checksum_fnv1a: patch.checksum_fnv1a,
                coexisting_other_keys,
                diagnostic: None,
            },
            Err(err) => ModularExtensionHealth {
                extension_key: MODULAR_CV_EXTENSION_KEY.to_string(),
                present: true,
                checksum_valid: true,
                plan_valid: false,
                module_count: patch.modules.len(),
                cable_count: patch.cables.len(),
                feedback_edge_count: 0,
                checksum_fnv1a: patch.checksum_fnv1a,
                coexisting_other_keys,
                diagnostic: Some(err.to_string()),
            },
        },
        Ok(None) => ModularExtensionHealth {
            extension_key: MODULAR_CV_EXTENSION_KEY.to_string(),
            present: false,
            checksum_valid: true,
            plan_valid: true,
            module_count: 0,
            cable_count: 0,
            feedback_edge_count: 0,
            checksum_fnv1a: 0,
            coexisting_other_keys,
            diagnostic: None,
        },
        Err(err) => ModularExtensionHealth {
            extension_key: MODULAR_CV_EXTENSION_KEY.to_string(),
            present: true,
            checksum_valid: false,
            plan_valid: false,
            module_count: 0,
            cable_count: 0,
            feedback_edge_count: 0,
            checksum_fnv1a: 0,
            coexisting_other_keys,
            diagnostic: Some(err.to_string()),
        },
    }
}
