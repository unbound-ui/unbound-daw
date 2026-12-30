use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::modular_patch_graph::model::{
    CableId, MacroBinding, ModularPatch, ModuleId, ModuleInstance, PatchCable, RackPosition,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParamDelta {
    pub key: String,
    pub before: f32,
    pub after: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModuleChange {
    pub module_id: ModuleId,
    pub module_type_changed: Option<(String, String)>,
    pub display_name_changed: Option<(String, String)>,
    pub position_changed: Option<(RackPosition, RackPosition)>,
    pub bypassed_changed: Option<(bool, bool)>,
    pub added_ports: Vec<String>,
    pub removed_ports: Vec<String>,
    pub modified_ports: Vec<String>,
    pub added_params: Vec<String>,
    pub removed_params: Vec<String>,
    pub modified_params: Vec<ParamDelta>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CableChange {
    pub cable_id: CableId,
    pub before: PatchCable,
    pub after: PatchCable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MacroSlotChange {
    pub slot_index: u8,
    pub label_changed: Option<(String, String)>,
    pub value_changed: Option<(f32, f32)>,
    pub bindings_before: Vec<MacroBinding>,
    pub bindings_after: Vec<MacroBinding>,
    pub bindings_changed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PatchDiff {
    pub schema_version_changed: Option<(u32, u32)>,
    pub added_modules: Vec<ModuleId>,
    pub removed_modules: Vec<ModuleId>,
    pub modified_modules: Vec<ModuleChange>,
    pub added_cables: Vec<CableId>,
    pub removed_cables: Vec<CableId>,
    pub modified_cables: Vec<CableChange>,
    pub modified_macros: Vec<MacroSlotChange>,
}

impl PatchDiff {
    pub fn is_empty(&self) -> bool {
        self.schema_version_changed.is_none()
            && self.added_modules.is_empty()
            && self.removed_modules.is_empty()
            && self.modified_modules.is_empty()
            && self.added_cables.is_empty()
            && self.removed_cables.is_empty()
            && self.modified_cables.is_empty()
            && self.modified_macros.is_empty()
    }
}

pub fn diff_patches(base: &ModularPatch, target: &ModularPatch) -> PatchDiff {
    let schema_version_changed = (base.schema_version != target.schema_version)
        .then_some((base.schema_version, target.schema_version));

    let mut all_module_ids: BTreeSet<ModuleId> = BTreeSet::new();
    all_module_ids.extend(base.modules.keys().copied());
    all_module_ids.extend(target.modules.keys().copied());

    let mut added_modules = Vec::new();
    let mut removed_modules = Vec::new();
    let mut modified_modules = Vec::new();

    for module_id in all_module_ids {
        match (base.modules.get(&module_id), target.modules.get(&module_id)) {
            (None, Some(_)) => added_modules.push(module_id),
            (Some(_), None) => removed_modules.push(module_id),
            (Some(lhs), Some(rhs)) => {
                if let Some(change) = diff_module(module_id, lhs, rhs) {
                    modified_modules.push(change);
                }
            }
            (None, None) => {}
        }
    }

    let mut all_cable_ids: BTreeSet<CableId> = BTreeSet::new();
    all_cable_ids.extend(base.cables.keys().copied());
    all_cable_ids.extend(target.cables.keys().copied());

    let mut added_cables = Vec::new();
    let mut removed_cables = Vec::new();
    let mut modified_cables = Vec::new();

    for cable_id in all_cable_ids {
        match (base.cables.get(&cable_id), target.cables.get(&cable_id)) {
            (None, Some(_)) => added_cables.push(cable_id),
            (Some(_), None) => removed_cables.push(cable_id),
            (Some(lhs), Some(rhs)) => {
                if !cables_equal(lhs, rhs) {
                    modified_cables.push(CableChange {
                        cable_id,
                        before: lhs.clone(),
                        after: rhs.clone(),
                    });
                }
            }
            (None, None) => {}
        }
    }

    let mut modified_macros = Vec::new();
    for (idx, (lhs, rhs)) in base.macros.iter().zip(target.macros.iter()).enumerate() {
        let label_changed =
            (lhs.label != rhs.label).then(|| (lhs.label.clone(), rhs.label.clone()));
        let value_changed = (!f32_equal(lhs.value, rhs.value)).then_some((lhs.value, rhs.value));
        let bindings_changed = !macro_bindings_equal(&lhs.bindings, &rhs.bindings);
        if label_changed.is_some() || value_changed.is_some() || bindings_changed {
            modified_macros.push(MacroSlotChange {
                slot_index: u8::try_from(idx).unwrap_or(u8::MAX),
                label_changed,
                value_changed,
                bindings_before: lhs.bindings.clone(),
                bindings_after: rhs.bindings.clone(),
                bindings_changed,
            });
        }
    }

    PatchDiff {
        schema_version_changed,
        added_modules,
        removed_modules,
        modified_modules,
        added_cables,
        removed_cables,
        modified_cables,
        modified_macros,
    }
}

fn f32_equal(a: f32, b: f32) -> bool {
    let na = if a == 0.0 { 0.0_f32 } else { a };
    let nb = if b == 0.0 { 0.0_f32 } else { b };
    na.to_bits() == nb.to_bits()
}

fn cables_equal(a: &PatchCable, b: &PatchCable) -> bool {
    a.id == b.id
        && a.source_module == b.source_module
        && a.source_port == b.source_port
        && a.target_module == b.target_module
        && a.target_port == b.target_port
        && f32_equal(a.attenuverter, b.attenuverter)
        && a.explicit_feedback_delay == b.explicit_feedback_delay
        && a.muted == b.muted
}

fn macro_bindings_equal(a: &[MacroBinding], b: &[MacroBinding]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b.iter()).all(|(lhs, rhs)| {
        lhs.target_module == rhs.target_module
            && lhs.param_key == rhs.param_key
            && f32_equal(lhs.min_value, rhs.min_value)
            && f32_equal(lhs.max_value, rhs.max_value)
            && lhs.curve == rhs.curve
    })
}

fn diff_module(
    module_id: ModuleId,
    lhs: &ModuleInstance,
    rhs: &ModuleInstance,
) -> Option<ModuleChange> {
    let module_type_changed = (lhs.module_type != rhs.module_type)
        .then(|| (lhs.module_type.clone(), rhs.module_type.clone()));
    let display_name_changed = (lhs.display_name != rhs.display_name)
        .then(|| (lhs.display_name.clone(), rhs.display_name.clone()));
    let position_changed = (lhs.position != rhs.position).then_some((lhs.position, rhs.position));
    let bypassed_changed = (lhs.bypassed != rhs.bypassed).then_some((lhs.bypassed, rhs.bypassed));

    let mut all_ports: BTreeSet<&String> = BTreeSet::new();
    all_ports.extend(lhs.ports.keys());
    all_ports.extend(rhs.ports.keys());

    let mut added_ports = Vec::new();
    let mut removed_ports = Vec::new();
    let mut modified_ports = Vec::new();
    for port_key in all_ports {
        match (lhs.ports.get(port_key), rhs.ports.get(port_key)) {
            (None, Some(_)) => added_ports.push(port_key.clone()),
            (Some(_), None) => removed_ports.push(port_key.clone()),
            (Some(lp), Some(rp)) => {
                let same = lp.id == rp.id
                    && lp.name == rp.name
                    && lp.direction == rp.direction
                    && lp.domain == rp.domain
                    && f32_equal(lp.default_value, rp.default_value);
                if !same {
                    modified_ports.push(port_key.clone());
                }
            }
            (None, None) => {}
        }
    }

    let mut all_params: BTreeSet<&String> = BTreeSet::new();
    all_params.extend(lhs.params.keys());
    all_params.extend(rhs.params.keys());

    let mut added_params = Vec::new();
    let mut removed_params = Vec::new();
    let mut modified_params = Vec::new();
    for param_key in all_params {
        match (lhs.params.get(param_key), rhs.params.get(param_key)) {
            (None, Some(_)) => added_params.push(param_key.clone()),
            (Some(_), None) => removed_params.push(param_key.clone()),
            (Some(&lv), Some(&rv)) => {
                if !f32_equal(lv, rv) {
                    modified_params.push(ParamDelta {
                        key: param_key.clone(),
                        before: lv,
                        after: rv,
                    });
                }
            }
            (None, None) => {}
        }
    }

    let changed = module_type_changed.is_some()
        || display_name_changed.is_some()
        || position_changed.is_some()
        || bypassed_changed.is_some()
        || !added_ports.is_empty()
        || !removed_ports.is_empty()
        || !modified_ports.is_empty()
        || !added_params.is_empty()
        || !removed_params.is_empty()
        || !modified_params.is_empty();

    changed.then_some(ModuleChange {
        module_id,
        module_type_changed,
        display_name_changed,
        position_changed,
        bypassed_changed,
        added_ports,
        removed_ports,
        modified_ports,
        added_params,
        removed_params,
        modified_params,
    })
}
