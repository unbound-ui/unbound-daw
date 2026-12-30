use serde::{Deserialize, Serialize};

use crate::smoother::ParamSmoother;

use super::error::{ModMatrixRtError, validate_range};
use super::types::{
    DEFAULT_TARGET_SMOOTH_MS, MAX_BINDINGS_PER_MACRO, MAX_SAMPLE_RATE_HZ, MAX_SMOOTH_MS,
    MIN_SAMPLE_RATE_HZ, MIN_SMOOTH_MS, ModCurveKind, TRACK_MACRO_SLOT_COUNT, sanitize_unit,
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TrackMacroBindingConfig {
    pub node_idx: u8,
    pub param_hash: u64,
    pub range_start_norm: f64,
    pub range_end_norm: f64,
    pub curve: ModCurveKind,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackMacroSlotConfig {
    pub slot_index: u8,
    pub initial_value_norm: f64,
    pub smooth_ms: f64,
    pub bindings: Vec<TrackMacroBindingConfig>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledTrackMacroBinding {
    pub active: bool,
    pub node_idx: u8,
    pub param_hash: u64,
    pub range_start_norm: f64,
    pub range_end_norm: f64,
    pub curve: ModCurveKind,
}

impl CompiledTrackMacroBinding {
    pub const fn inactive() -> Self {
        Self {
            active: false,
            node_idx: 0,
            param_hash: 0,
            range_start_norm: 0.0,
            range_end_norm: 1.0,
            curve: ModCurveKind::Linear,
        }
    }

    #[inline]
    pub fn evaluate_norm(&self, macro_norm: f64) -> f64 {
        let curved = self.curve.apply_unit(macro_norm);
        let mapped = self.range_start_norm + (self.range_end_norm - self.range_start_norm) * curved;
        sanitize_unit(mapped)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CompiledTrackMacroSlot {
    pub initial_norm: f64,
    pub current_norm: f64,
    pub use_smoother: bool,
    pub smoother: ParamSmoother,
    pub binding_count: u8,
    pub bindings: [CompiledTrackMacroBinding; MAX_BINDINGS_PER_MACRO],
}

impl CompiledTrackMacroSlot {
    pub fn empty(sample_rate_hz: f64) -> Self {
        Self {
            initial_norm: 0.0,
            current_norm: 0.0,
            use_smoother: true,
            smoother: ParamSmoother::new(0.0, DEFAULT_TARGET_SMOOTH_MS, sample_rate_hz),
            binding_count: 0,
            bindings: [CompiledTrackMacroBinding::inactive(); MAX_BINDINGS_PER_MACRO],
        }
    }

    pub fn compile(
        config: &TrackMacroSlotConfig,
        sample_rate_hz: f64,
    ) -> Result<Self, ModMatrixRtError> {
        if usize::from(config.slot_index) >= TRACK_MACRO_SLOT_COUNT {
            return Err(ModMatrixRtError::InvalidMacroSlot {
                slot_index: config.slot_index,
                max: TRACK_MACRO_SLOT_COUNT,
            });
        }
        if config.bindings.len() > MAX_BINDINGS_PER_MACRO {
            return Err(ModMatrixRtError::TooManyMacroBindings {
                slot_index: config.slot_index,
                count: config.bindings.len(),
                max: MAX_BINDINGS_PER_MACRO,
            });
        }
        let initial_norm =
            validate_range("initial_value_norm", config.initial_value_norm, 0.0, 1.0)?;
        let smooth_ms =
            validate_range("smooth_ms", config.smooth_ms, MIN_SMOOTH_MS, MAX_SMOOTH_MS)?;
        let mut bindings = [CompiledTrackMacroBinding::inactive(); MAX_BINDINGS_PER_MACRO];
        let mut active_count = 0usize;
        for b in &config.bindings {
            let start = validate_range("range_start_norm", b.range_start_norm, 0.0, 1.0)?;
            let end = validate_range("range_end_norm", b.range_end_norm, 0.0, 1.0)?;
            if b.enabled {
                bindings[active_count] = CompiledTrackMacroBinding {
                    active: true,
                    node_idx: b.node_idx,
                    param_hash: b.param_hash,
                    range_start_norm: start,
                    range_end_norm: end,
                    curve: b.curve,
                };
                active_count += 1;
            }
        }
        let use_smoother = smooth_ms > 0.0;
        let smoother = ParamSmoother::new(initial_norm, smooth_ms.max(0.1), sample_rate_hz);
        Ok(Self {
            initial_norm,
            current_norm: initial_norm,
            use_smoother,
            smoother,
            binding_count: active_count as u8,
            bindings,
        })
    }

    pub fn reset(&mut self) {
        self.current_norm = self.initial_norm;
        self.smoother.reset(self.initial_norm);
    }

    #[inline]
    pub fn set_target_norm(&mut self, value_norm: f64) -> bool {
        if !value_norm.is_finite() {
            return false;
        }
        let clamped = sanitize_unit(value_norm);
        self.smoother.set_target(clamped);
        if !self.use_smoother {
            self.current_norm = clamped;
        }
        true
    }

    #[inline]
    pub fn step_sample(&mut self) -> f64 {
        if self.use_smoother {
            self.current_norm = sanitize_unit(self.smoother.next());
        }
        self.current_norm
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CompiledTrackMacroBank {
    pub slots: [CompiledTrackMacroSlot; TRACK_MACRO_SLOT_COUNT],
    pub values: [f64; TRACK_MACRO_SLOT_COUNT],
}

impl CompiledTrackMacroBank {
    pub fn empty(sample_rate_hz: f64) -> Result<Self, ModMatrixRtError> {
        let sr = validate_range(
            "sample_rate_hz",
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
        )?;
        let slot = CompiledTrackMacroSlot::empty(sr);
        Ok(Self {
            slots: [slot; TRACK_MACRO_SLOT_COUNT],
            values: [0.0; TRACK_MACRO_SLOT_COUNT],
        })
    }

    pub fn compile(
        configs: &[TrackMacroSlotConfig],
        sample_rate_hz: f64,
    ) -> Result<Self, ModMatrixRtError> {
        let mut bank = Self::empty(sample_rate_hz)?;
        for cfg in configs {
            let compiled = CompiledTrackMacroSlot::compile(cfg, sample_rate_hz)?;
            let idx = usize::from(cfg.slot_index);
            bank.values[idx] = compiled.current_norm;
            bank.slots[idx] = compiled;
        }
        Ok(bank)
    }

    pub fn reset(&mut self) {
        for idx in 0..TRACK_MACRO_SLOT_COUNT {
            self.slots[idx].reset();
            self.values[idx] = self.slots[idx].current_norm;
        }
    }

    #[inline]
    pub fn set_macro_norm(&mut self, slot_index: usize, value_norm: f64) -> bool {
        if slot_index >= TRACK_MACRO_SLOT_COUNT {
            return false;
        }
        let ok = self.slots[slot_index].set_target_norm(value_norm);
        if ok && !self.slots[slot_index].use_smoother {
            self.values[slot_index] = self.slots[slot_index].current_norm;
        }
        ok
    }

    #[inline]
    pub fn step_sample(&mut self) {
        for idx in 0..TRACK_MACRO_SLOT_COUNT {
            self.values[idx] = self.slots[idx].step_sample();
        }
    }

    #[inline]
    pub fn evaluate_target_override(&self, node_idx: u8, param_hash: u64) -> Option<f64> {
        let mut matched = false;
        let mut sum = 0.0;
        let mut count = 0usize;
        for slot_idx in 0..TRACK_MACRO_SLOT_COUNT {
            let slot = &self.slots[slot_idx];
            let binding_count = usize::from(slot.binding_count);
            for binding in slot.bindings.iter().take(binding_count) {
                if binding.active
                    && binding.node_idx == node_idx
                    && binding.param_hash == param_hash
                {
                    sum += binding.evaluate_norm(self.values[slot_idx]);
                    count += 1;
                    matched = true;
                }
            }
        }
        if matched && count > 0 {
            Some(sanitize_unit(sum / (count as f64)))
        } else {
            None
        }
    }
}
