use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::formant_params::FormantParams;
use super::grain_params::{GrainCloudParams, WavetableMorphParams};
use super::mod_routing::{
    DEFAULT_MACRO_NAMES, MacroKnob, ModSlot, default_macro_knobs, default_mod_slots,
};
use super::persistence::{decode_patch_json, encode_patch_canonical_json, hash_patch_fnv1a64};
use super::{
    GRANMORPH_MACRO_COUNT, GRANMORPH_MAX_MOD_SLOTS, GRANMORPH_SCHEMA_VERSION, GranMorphModelError,
    canonical_f64,
};

const DEFAULT_PATCH_NAME: &str = "星云共振初始音色";
const DEFAULT_PATCH_CATEGORY: &str = "铺底合成";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GranularMorphPatch {
    pub schema_version: u32,
    pub name: String,
    pub category: String,
    pub wavetable: WavetableMorphParams,
    pub grain_cloud: GrainCloudParams,
    pub formant: FormantParams,
    pub mod_slots: Vec<ModSlot>,
    pub macro_knobs: Vec<MacroKnob>,
    pub extra_params: BTreeMap<String, f64>,
}

impl Default for GranularMorphPatch {
    fn default() -> Self {
        Self {
            schema_version: GRANMORPH_SCHEMA_VERSION,
            name: DEFAULT_PATCH_NAME.to_owned(),
            category: DEFAULT_PATCH_CATEGORY.to_owned(),
            wavetable: WavetableMorphParams::default(),
            grain_cloud: GrainCloudParams::default(),
            formant: FormantParams::default(),
            mod_slots: default_mod_slots(),
            macro_knobs: default_macro_knobs(),
            extra_params: BTreeMap::new(),
        }
    }
}

impl GranularMorphPatch {
    pub fn sanitized(&self) -> Self {
        let name = if self.name.trim().is_empty() {
            DEFAULT_PATCH_NAME.to_owned()
        } else {
            self.name.trim().to_owned()
        };
        let category = if self.category.trim().is_empty() {
            DEFAULT_PATCH_CATEGORY.to_owned()
        } else {
            self.category.trim().to_owned()
        };

        let mut mod_slots = Vec::with_capacity(GRANMORPH_MAX_MOD_SLOTS);
        for index in 0..GRANMORPH_MAX_MOD_SLOTS {
            match self.mod_slots.get(index) {
                Some(slot) => mod_slots.push(slot.sanitized_at(index)),
                None => mod_slots.push(ModSlot::inactive(index)),
            }
        }

        let mut macro_knobs = Vec::with_capacity(GRANMORPH_MACRO_COUNT);
        for index in 0..GRANMORPH_MACRO_COUNT {
            match self.macro_knobs.get(index) {
                Some(knob) => macro_knobs.push(knob.sanitized_at(index)),
                None => {
                    let fallback = DEFAULT_MACRO_NAMES
                        .get(index)
                        .copied()
                        .unwrap_or("宏控旋钮");
                    macro_knobs.push(MacroKnob::new(index, fallback, 0.5));
                }
            }
        }

        let mut extra_params = BTreeMap::new();
        for (key, &value) in &self.extra_params {
            let trimmed = key.trim();
            if trimmed.is_empty() {
                continue;
            }
            let finite = if value.is_finite() {
                canonical_f64(value)
            } else {
                0.0
            };
            extra_params.insert(trimmed.to_owned(), finite);
        }

        Self {
            schema_version: GRANMORPH_SCHEMA_VERSION,
            name,
            category,
            wavetable: self.wavetable.sanitized(),
            grain_cloud: self.grain_cloud.sanitized(),
            formant: self.formant.sanitized(),
            mod_slots,
            macro_knobs,
            extra_params,
        }
    }

    pub fn validate(&self) -> Result<(), GranMorphModelError> {
        if self.schema_version != GRANMORPH_SCHEMA_VERSION {
            return Err(GranMorphModelError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: GRANMORPH_SCHEMA_VERSION,
            });
        }
        if self.name.trim().is_empty() {
            return Err(GranMorphModelError::EmptyField { field: "name" });
        }
        if self.category.trim().is_empty() {
            return Err(GranMorphModelError::EmptyField { field: "category" });
        }

        self.wavetable.validate()?;
        self.grain_cloud.validate()?;
        self.formant.validate()?;

        if self.mod_slots.len() != GRANMORPH_MAX_MOD_SLOTS {
            return Err(GranMorphModelError::InvalidModSlotCount {
                found: self.mod_slots.len(),
                expected: GRANMORPH_MAX_MOD_SLOTS,
            });
        }
        for (index, slot) in self.mod_slots.iter().enumerate() {
            slot.validate_at(index)?;
        }

        if self.macro_knobs.len() != GRANMORPH_MACRO_COUNT {
            return Err(GranMorphModelError::InvalidMacroCount {
                found: self.macro_knobs.len(),
                expected: GRANMORPH_MACRO_COUNT,
            });
        }
        for (index, knob) in self.macro_knobs.iter().enumerate() {
            knob.validate_at(index)?;
        }

        for (key, &value) in &self.extra_params {
            if key.trim().is_empty() || key.trim() != key {
                return Err(GranMorphModelError::InvalidExtraParamKey { key: key.clone() });
            }
            if !value.is_finite() {
                return Err(GranMorphModelError::NonFiniteValue {
                    field: format!("extra_params.{key}"),
                });
            }
        }

        Ok(())
    }

    pub fn to_canonical_json(&self) -> Result<String, GranMorphModelError> {
        encode_patch_canonical_json(self)
    }

    pub fn from_json(raw: &str) -> Result<Self, GranMorphModelError> {
        decode_patch_json(raw)
    }

    pub fn content_hash_fnv1a64(&self) -> u64 {
        hash_patch_fnv1a64(self)
    }
}
