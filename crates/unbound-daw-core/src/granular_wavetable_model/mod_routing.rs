use serde::{Deserialize, Serialize};

use super::{
    GRANMORPH_MACRO_COUNT, GRANMORPH_MAX_MOD_SLOTS, GranMorphModelError, sanitize_finite_in_range,
    validate_finite_in_range,
};

pub const MOD_DEPTH_MIN: f64 = -1.0;
pub const MOD_DEPTH_MAX: f64 = 1.0;
pub const MACRO_VALUE_MIN: f64 = 0.0;
pub const MACRO_VALUE_MAX: f64 = 1.0;

const DEFAULT_MOD_DEPTH: f64 = 0.0;
const DEFAULT_MACRO_VALUE: f64 = 0.5;

pub const DEFAULT_MACRO_NAMES: [&str; GRANMORPH_MACRO_COUNT] = [
    "波表形态",
    "粒子密度",
    "位置喷雾",
    "共振峰移",
    "谐波倾斜",
    "音高微漂",
    "声像宽度",
    "窗形陡度",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ModSource {
    Macro(u8),
    Env1,
    Env2,
    Lfo1,
    Lfo2,
    Velocity,
    Aftertouch,
    RandomDrift,
    ModWheel,
}

impl Default for ModSource {
    fn default() -> Self {
        Self::Macro(0)
    }
}

impl ModSource {
    pub fn sanitized(self) -> Self {
        match self {
            Self::Macro(index) => {
                let max_index = (GRANMORPH_MACRO_COUNT.saturating_sub(1)) as u8;
                Self::Macro(index.min(max_index))
            }
            other => other,
        }
    }

    pub fn validate(self) -> Result<(), GranMorphModelError> {
        if let Self::Macro(index) = self
            && usize::from(index) >= GRANMORPH_MACRO_COUNT
        {
            return Err(GranMorphModelError::InvalidMacroIndex {
                index: usize::from(index),
                max_exclusive: GRANMORPH_MACRO_COUNT,
            });
        }
        Ok(())
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
pub enum ModTarget {
    #[default]
    WavetablePosition,
    GrainDensity,
    PositionSpray,
    GrainSize,
    PitchSemitones,
    PitchSpray,
    WindowShape,
    FormantShift,
    FormantScale,
    PanSpread,
    ReverseProb,
    HarmonicTilt,
    WarpAmount,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModSlot {
    pub slot_index: usize,
    pub enabled: bool,
    pub source: ModSource,
    pub target: ModTarget,
    pub depth: f64,
    pub inverted: bool,
}

impl ModSlot {
    pub fn inactive(slot_index: usize) -> Self {
        Self {
            slot_index,
            enabled: false,
            source: ModSource::Macro(0),
            target: ModTarget::WavetablePosition,
            depth: DEFAULT_MOD_DEPTH,
            inverted: false,
        }
    }

    pub fn active(
        slot_index: usize,
        source: ModSource,
        target: ModTarget,
        depth: f64,
        inverted: bool,
    ) -> Self {
        Self {
            slot_index,
            enabled: true,
            source,
            target,
            depth,
            inverted,
        }
    }

    pub fn effective_depth(&self) -> f64 {
        if !self.enabled {
            return 0.0;
        }
        let clamped =
            sanitize_finite_in_range(self.depth, DEFAULT_MOD_DEPTH, MOD_DEPTH_MIN, MOD_DEPTH_MAX);
        if self.inverted { -clamped } else { clamped }
    }

    pub fn sanitized_at(&self, slot_index: usize) -> Self {
        let clamped_index = slot_index.min(GRANMORPH_MAX_MOD_SLOTS.saturating_sub(1));
        Self {
            slot_index: clamped_index,
            enabled: self.enabled,
            source: self.source.sanitized(),
            target: self.target,
            depth: sanitize_finite_in_range(
                self.depth,
                DEFAULT_MOD_DEPTH,
                MOD_DEPTH_MIN,
                MOD_DEPTH_MAX,
            ),
            inverted: self.inverted,
        }
    }

    pub fn validate_at(&self, expected_index: usize) -> Result<(), GranMorphModelError> {
        if self.slot_index >= GRANMORPH_MAX_MOD_SLOTS || self.slot_index != expected_index {
            return Err(GranMorphModelError::InvalidModSlotIndex {
                index: self.slot_index,
                max_exclusive: GRANMORPH_MAX_MOD_SLOTS,
            });
        }
        self.source.validate()?;
        validate_finite_in_range(
            &format!("mod_slots[{}].depth", self.slot_index),
            self.depth,
            MOD_DEPTH_MIN,
            MOD_DEPTH_MAX,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MacroKnob {
    pub index: usize,
    pub name: String,
    pub value: f64,
}

impl MacroKnob {
    pub fn new(index: usize, name: &str, value: f64) -> Self {
        Self {
            index,
            name: name.to_owned(),
            value,
        }
    }

    pub fn sanitized_at(&self, index: usize) -> Self {
        let clamped_index = index.min(GRANMORPH_MACRO_COUNT.saturating_sub(1));
        let trimmed = self.name.trim();
        let fallback_name = DEFAULT_MACRO_NAMES
            .get(clamped_index)
            .copied()
            .unwrap_or("宏控旋钮");
        let name = if trimmed.is_empty() {
            fallback_name.to_owned()
        } else {
            trimmed.to_owned()
        };
        Self {
            index: clamped_index,
            name,
            value: sanitize_finite_in_range(
                self.value,
                DEFAULT_MACRO_VALUE,
                MACRO_VALUE_MIN,
                MACRO_VALUE_MAX,
            ),
        }
    }

    pub fn validate_at(&self, expected_index: usize) -> Result<(), GranMorphModelError> {
        if self.index >= GRANMORPH_MACRO_COUNT || self.index != expected_index {
            return Err(GranMorphModelError::InvalidMacroIndex {
                index: self.index,
                max_exclusive: GRANMORPH_MACRO_COUNT,
            });
        }
        if self.name.trim().is_empty() {
            return Err(GranMorphModelError::EmptyField {
                field: "macro_knobs.name",
            });
        }
        validate_finite_in_range(
            &format!("macro_knobs[{}].value", self.index),
            self.value,
            MACRO_VALUE_MIN,
            MACRO_VALUE_MAX,
        )?;
        Ok(())
    }
}

pub fn default_mod_slots() -> Vec<ModSlot> {
    (0..GRANMORPH_MAX_MOD_SLOTS)
        .map(ModSlot::inactive)
        .collect()
}

pub fn default_macro_knobs() -> Vec<MacroKnob> {
    DEFAULT_MACRO_NAMES
        .iter()
        .enumerate()
        .map(|(index, name)| MacroKnob::new(index, name, DEFAULT_MACRO_VALUE))
        .collect()
}
