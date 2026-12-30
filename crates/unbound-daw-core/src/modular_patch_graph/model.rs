use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::Project;

pub const MODULAR_CV_EXTENSION_KEY: &str = "modular_cv_v1";
pub const MODULAR_PATCH_SCHEMA_VERSION_V1: u32 = 1;
pub const MACRO_SLOT_COUNT: usize = 8;
pub const DEFAULT_RACK_ROWS: u16 = 4;
pub const DEFAULT_RACK_ROW_HP: u16 = 104;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ModuleId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CableId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalDomain {
    Audio,
    PitchVOct,
    Gate,
    Trigger,
    CvBipolar,
    CvUnipolar,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortSpec {
    pub id: String,
    pub name: String,
    pub direction: PortDirection,
    pub domain: SignalDomain,
    pub default_value: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RackPosition {
    pub row: u16,
    pub hp_offset: u16,
    pub hp_width: u16,
}

impl RackPosition {
    pub fn end_hp(self) -> Option<u16> {
        self.hp_offset.checked_add(self.hp_width)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RackLayoutConstraints {
    pub max_rows: u16,
    pub row_hp_capacity: u16,
}

impl Default for RackLayoutConstraints {
    fn default() -> Self {
        Self {
            max_rows: DEFAULT_RACK_ROWS,
            row_hp_capacity: DEFAULT_RACK_ROW_HP,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleInstance {
    pub id: ModuleId,
    pub module_type: String,
    pub display_name: String,
    pub position: RackPosition,
    pub ports: BTreeMap<String, PortSpec>,
    pub params: BTreeMap<String, f32>,
    pub bypassed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchCable {
    pub id: CableId,
    pub source_module: ModuleId,
    pub source_port: String,
    pub target_module: ModuleId,
    pub target_port: String,
    pub attenuverter: f32,
    pub explicit_feedback_delay: bool,
    pub muted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MacroCurve {
    Linear,
    Exponential,
    Logarithmic,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MacroBinding {
    pub target_module: ModuleId,
    pub param_key: String,
    pub min_value: f32,
    pub max_value: f32,
    pub curve: MacroCurve,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MacroSlot {
    pub index: u8,
    pub label: String,
    pub value: f32,
    pub bindings: Vec<MacroBinding>,
}

impl MacroSlot {
    pub fn empty(index: u8) -> Self {
        Self {
            index,
            label: format!("Macro {}", usize::from(index) + 1),
            value: 0.0,
            bindings: Vec::new(),
        }
    }
}

pub fn default_macro_slots() -> [MacroSlot; MACRO_SLOT_COUNT] {
    [
        MacroSlot::empty(0),
        MacroSlot::empty(1),
        MacroSlot::empty(2),
        MacroSlot::empty(3),
        MacroSlot::empty(4),
        MacroSlot::empty(5),
        MacroSlot::empty(6),
        MacroSlot::empty(7),
    ]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModularPatch {
    pub schema_version: u32,
    pub modules: BTreeMap<ModuleId, ModuleInstance>,
    pub cables: BTreeMap<CableId, PatchCable>,
    pub macros: [MacroSlot; MACRO_SLOT_COUNT],
    pub checksum_fnv1a: u64,
}

impl Default for ModularPatch {
    fn default() -> Self {
        Self::new()
    }
}

impl ModularPatch {
    pub fn new() -> Self {
        Self {
            schema_version: MODULAR_PATCH_SCHEMA_VERSION_V1,
            modules: BTreeMap::new(),
            cables: BTreeMap::new(),
            macros: default_macro_slots(),
            checksum_fnv1a: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum RackLayoutError {
    #[error("module {module_id:?} has zero hp_width")]
    ZeroWidth { module_id: ModuleId },
    #[error("module {module_id:?} row {row} exceeds max_rows {max_rows}")]
    RowOutOfBounds {
        module_id: ModuleId,
        row: u16,
        max_rows: u16,
    },
    #[error(
        "module {module_id:?} at row {row} range {hp_offset}..+{hp_width} exceeds capacity {row_hp_capacity}"
    )]
    HpOutOfBounds {
        module_id: ModuleId,
        row: u16,
        hp_offset: u16,
        hp_width: u16,
        row_hp_capacity: u16,
    },
    #[error("rack row {row} has overlapping modules {first_module:?} and {second_module:?}")]
    Overlap {
        row: u16,
        first_module: ModuleId,
        second_module: ModuleId,
    },
}

pub fn validate_rack_layout(
    modules: &BTreeMap<ModuleId, ModuleInstance>,
    constraints: RackLayoutConstraints,
) -> Result<(), RackLayoutError> {
    let mut rows: BTreeMap<u16, Vec<(u16, u16, ModuleId)>> = BTreeMap::new();

    for (&module_id, module) in modules {
        let pos = module.position;
        if pos.hp_width == 0 {
            return Err(RackLayoutError::ZeroWidth { module_id });
        }
        if pos.row >= constraints.max_rows {
            return Err(RackLayoutError::RowOutOfBounds {
                module_id,
                row: pos.row,
                max_rows: constraints.max_rows,
            });
        }
        let Some(end_hp) = pos.end_hp() else {
            return Err(RackLayoutError::HpOutOfBounds {
                module_id,
                row: pos.row,
                hp_offset: pos.hp_offset,
                hp_width: pos.hp_width,
                row_hp_capacity: constraints.row_hp_capacity,
            });
        };
        if end_hp > constraints.row_hp_capacity {
            return Err(RackLayoutError::HpOutOfBounds {
                module_id,
                row: pos.row,
                hp_offset: pos.hp_offset,
                hp_width: pos.hp_width,
                row_hp_capacity: constraints.row_hp_capacity,
            });
        }
        rows.entry(pos.row)
            .or_default()
            .push((pos.hp_offset, end_hp, module_id));
    }

    for (row, mut spans) in rows {
        spans.sort_by_key(|&(start, end, id)| (start, end, id));
        for pair in spans.windows(2) {
            if let [first, second] = pair
                && first.1 > second.0
            {
                return Err(RackLayoutError::Overlap {
                    row,
                    first_module: first.2,
                    second_module: second.2,
                });
            }
        }
    }

    Ok(())
}

pub fn load_project_modular_patch(
    project: &Project,
    verify_checksum: bool,
) -> Result<Option<ModularPatch>, crate::modular_patch_graph::PatchCodecError> {
    let Some(raw_value) = project.extra_fields.get(MODULAR_CV_EXTENSION_KEY) else {
        return Ok(None);
    };
    let raw_json = serde_json::to_string(raw_value)
        .map_err(|err| crate::modular_patch_graph::PatchCodecError::JsonParse(err.to_string()))?;
    let patch = crate::modular_patch_graph::deserialize_patch_json(&raw_json, verify_checksum)?;
    Ok(Some(patch))
}

pub fn store_project_modular_patch(
    project: &mut Project,
    patch: Option<&ModularPatch>,
) -> Result<(), crate::modular_patch_graph::PatchCodecError> {
    let Some(patch) = patch else {
        project.extra_fields.remove(MODULAR_CV_EXTENSION_KEY);
        return Ok(());
    };
    let canonical_json = crate::modular_patch_graph::serialize_patch_json(patch)?;
    let value: serde_json::Value = serde_json::from_str(&canonical_json)
        .map_err(|err| crate::modular_patch_graph::PatchCodecError::JsonParse(err.to_string()))?;
    project
        .extra_fields
        .insert(MODULAR_CV_EXTENSION_KEY.to_string(), value);
    Ok(())
}
