use unbound_app::prelude::{AppRuntime, Application};
use unbound_ui::theme::ThemeKind;

use crate::views::audio_widgets::inline_edit::ParamUnit;
use crate::views::audio_widgets::knob::{KNOB_FINE_PRECISION_SCALE, KnobMode, KnobSpec, KnobState};
use crate::views::macro_mod_ui::copy::{
    COPY_DEFAULT_MACRO_NAMES, COPY_DEFAULT_SOURCE_NAMES, COPY_DEFAULT_TARGET_NODES,
    COPY_DEFAULT_TARGET_PARAMS,
};
use crate::views::macro_mod_ui::types::{
    KnobModulationOverlay, LfoWaveShape, MAX_BINDINGS_PER_MACRO, MAX_MACRO_NAME_CHARS,
    MacroBindingItem, MacroModAction, MacroModError, MacroModEvent, MacroSlotState, ModCurveKind,
    ModPolarity, ModRouteItem, ModSourceKind, ModSourcePreviewItem, TRACK_MACRO_SLOT_COUNT,
    TargetParamSlot, macro_mod_key, studio_theme_from_theme_kind,
};
use crate::views::studio_theme::preset::StudioThemeId;

#[derive(Debug, Clone, PartialEq)]
pub struct MacroModWorkspaceState {
    pub theme_id: StudioThemeId,
    pub macros: Vec<MacroSlotState>,
    pub targets: Vec<TargetParamSlot>,
    pub sources: Vec<ModSourcePreviewItem>,
    pub routes: Vec<ModRouteItem>,
    pub selected_macro_index: usize,
    pub active_mapping_macro: Option<usize>,
    pub selected_source_id: u64,
    pub drawer_open: bool,
    pub pulse_phase: f32,
    pub next_binding_id: u64,
    pub next_route_id: u64,
    pub revision: u64,
    pending_events: Vec<MacroModEvent>,
}

impl MacroModWorkspaceState {
    pub fn new(theme_id: StudioThemeId) -> Result<Self, MacroModError> {
        let mut macros = Vec::with_capacity(TRACK_MACRO_SLOT_COUNT);
        for (idx, default_name) in COPY_DEFAULT_MACRO_NAMES.iter().enumerate() {
            let key = macro_mod_key("daw_track_macro_knob") ^ (idx as u64 + 1);
            let spec = KnobSpec::new(
                key,
                *default_name,
                ParamUnit::Percent,
                KnobMode::Unipolar,
                0.0,
                100.0,
                50.0,
                0.05,
                KNOB_FINE_PRECISION_SCALE,
                52.0,
            )?;
            let initial = if idx == 0 { 60.0 } else { 50.0 };
            macros.push(MacroSlotState {
                slot_index: idx,
                label: (*default_name).to_string(),
                knob: KnobState::new(spec, initial)?,
                bipolar_display: false,
                bindings: Vec::new(),
                rename_active: false,
                rename_draft: (*default_name).to_string(),
                rename_error: None,
            });
        }

        let target_specs = [
            (
                macro_mod_key("daw_mod_target_cutoff"),
                COPY_DEFAULT_TARGET_NODES[0],
                COPY_DEFAULT_TARGET_PARAMS[0],
                ParamUnit::Hertz,
                KnobMode::Unipolar,
                20.0,
                20_000.0,
                2_400.0,
            ),
            (
                macro_mod_key("daw_mod_target_resonance"),
                COPY_DEFAULT_TARGET_NODES[1],
                COPY_DEFAULT_TARGET_PARAMS[1],
                ParamUnit::Percent,
                KnobMode::Unipolar,
                0.0,
                100.0,
                32.0,
            ),
            (
                macro_mod_key("daw_mod_target_reverb"),
                COPY_DEFAULT_TARGET_NODES[2],
                COPY_DEFAULT_TARGET_PARAMS[2],
                ParamUnit::Percent,
                KnobMode::Unipolar,
                0.0,
                100.0,
                28.0,
            ),
            (
                macro_mod_key("daw_mod_target_width"),
                COPY_DEFAULT_TARGET_NODES[3],
                COPY_DEFAULT_TARGET_PARAMS[3],
                ParamUnit::Pan,
                KnobMode::Bipolar { center_value: 0.0 },
                -1.0,
                1.0,
                0.0,
            ),
        ];

        let mut targets = Vec::with_capacity(target_specs.len());
        for (id, node_label, param_label, unit, mode, min_v, max_v, init_v) in target_specs {
            let spec = KnobSpec::new(
                id,
                param_label,
                unit,
                mode,
                min_v,
                max_v,
                init_v,
                0.05,
                KNOB_FINE_PRECISION_SCALE,
                56.0,
            )?;
            targets.push(TargetParamSlot {
                widget_id: id,
                node_label: node_label.to_string(),
                param_label: param_label.to_string(),
                knob: KnobState::new(spec, init_v)?,
                overlay: KnobModulationOverlay::inactive(),
            });
        }

        let sources = vec![
            ModSourcePreviewItem {
                source_id: 1,
                name: COPY_DEFAULT_SOURCE_NAMES[0].to_string(),
                kind: ModSourceKind::Lfo,
                wave_shape: LfoWaveShape::Sine,
                rate_hz: 2.0,
                phase_norm: 0.25,
                live_value: 0.65,
                steps: Vec::new(),
                macro_slot_index: None,
            },
            ModSourcePreviewItem {
                source_id: 2,
                name: COPY_DEFAULT_SOURCE_NAMES[1].to_string(),
                kind: ModSourceKind::EnvelopeFollower,
                wave_shape: LfoWaveShape::Sine,
                rate_hz: 4.0,
                phase_norm: 0.4,
                live_value: 0.42,
                steps: Vec::new(),
                macro_slot_index: None,
            },
            ModSourcePreviewItem {
                source_id: 3,
                name: COPY_DEFAULT_SOURCE_NAMES[2].to_string(),
                kind: ModSourceKind::StepModulator,
                wave_shape: LfoWaveShape::Square,
                rate_hz: 8.0,
                phase_norm: 0.5,
                live_value: 0.75,
                steps: vec![0.2, 0.85, 0.4, 0.95, 0.3, 0.7, 0.5, 0.9],
                macro_slot_index: None,
            },
            ModSourcePreviewItem {
                source_id: 4,
                name: COPY_DEFAULT_SOURCE_NAMES[3].to_string(),
                kind: ModSourceKind::Expression,
                wave_shape: LfoWaveShape::Triangle,
                rate_hz: 1.0,
                phase_norm: 0.6,
                live_value: 0.55,
                steps: Vec::new(),
                macro_slot_index: None,
            },
            ModSourcePreviewItem {
                source_id: 5,
                name: COPY_DEFAULT_SOURCE_NAMES[4].to_string(),
                kind: ModSourceKind::Macro,
                wave_shape: LfoWaveShape::Sine,
                rate_hz: 0.0,
                phase_norm: 0.6,
                live_value: 0.6,
                steps: Vec::new(),
                macro_slot_index: Some(0),
            },
            ModSourcePreviewItem {
                source_id: 6,
                name: COPY_DEFAULT_SOURCE_NAMES[5].to_string(),
                kind: ModSourceKind::RandomWalk,
                wave_shape: LfoWaveShape::SampleAndHold,
                rate_hz: 1.5,
                phase_norm: 0.35,
                live_value: -0.22,
                steps: Vec::new(),
                macro_slot_index: None,
            },
        ];

        let mut state = Self {
            theme_id,
            macros,
            targets,
            sources,
            routes: Vec::new(),
            selected_macro_index: 0,
            active_mapping_macro: None,
            selected_source_id: 1,
            drawer_open: true,
            pulse_phase: 0.0,
            next_binding_id: 1,
            next_route_id: 1,
            revision: 0,
            pending_events: Vec::new(),
        };

        let first_target = state.targets[0].widget_id;
        let third_target = state.targets[2].widget_id;
        state.add_binding_internal(0, first_target, 0.15, 0.85, ModCurveKind::Linear)?;
        state.add_binding_internal(0, third_target, 0.75, 0.20, ModCurveKind::SCurve)?;

        let route1_id = state.alloc_route_id();
        let target0_label = state.targets[0].full_label();
        state.routes.push(ModRouteItem {
            route_id: route1_id,
            source_id: 1,
            via_source_id: Some(5),
            target_widget_id: first_target,
            target_label: target0_label,
            depth: 0.35,
            polarity: ModPolarity::Bipolar,
            curve: ModCurveKind::Linear,
            enabled: true,
        });
        let route2_id = state.alloc_route_id();
        let target2_label = state.targets[2].full_label();
        state.routes.push(ModRouteItem {
            route_id: route2_id,
            source_id: 3,
            via_source_id: None,
            target_widget_id: third_target,
            target_label: target2_label,
            depth: -0.25,
            polarity: ModPolarity::Unipolar,
            curve: ModCurveKind::Exponential,
            enabled: true,
        });
        state.pending_events.clear();
        state.recompute_overlays();
        Ok(state)
    }

    pub fn from_theme_kind(theme: ThemeKind) -> Result<Self, MacroModError> {
        Self::new(studio_theme_from_theme_kind(theme))
    }

    pub fn theme_kind(&self) -> ThemeKind {
        self.theme_id.theme_kind()
    }

    pub fn selected_source(&self) -> Option<&ModSourcePreviewItem> {
        self.sources
            .iter()
            .find(|s| s.source_id == self.selected_source_id)
            .or_else(|| self.sources.first())
    }

    pub fn source_name(&self, source_id: u64) -> Option<&str> {
        self.sources
            .iter()
            .find(|s| s.source_id == source_id)
            .map(|s| s.name.as_str())
    }

    pub fn drain_events(&mut self) -> Vec<MacroModEvent> {
        std::mem::take(&mut self.pending_events)
    }

    fn alloc_binding_id(&mut self) -> u64 {
        let id = self.next_binding_id;
        self.next_binding_id = self.next_binding_id.saturating_add(1);
        id
    }

    fn alloc_route_id(&mut self) -> u64 {
        let id = self.next_route_id;
        self.next_route_id = self.next_route_id.saturating_add(1);
        id
    }

    fn add_binding_internal(
        &mut self,
        slot_index: usize,
        target_widget_id: u64,
        range_start_norm: f64,
        range_end_norm: f64,
        curve: ModCurveKind,
    ) -> Result<u64, MacroModError> {
        if slot_index >= self.macros.len() {
            return Err(MacroModError::MacroSlotOutOfRange(slot_index));
        }
        if !range_start_norm.is_finite() {
            return Err(MacroModError::NonFiniteValue(range_start_norm));
        }
        if !range_end_norm.is_finite() {
            return Err(MacroModError::NonFiniteValue(range_end_norm));
        }
        let target = self
            .targets
            .iter()
            .find(|t| t.widget_id == target_widget_id)
            .ok_or(MacroModError::TargetNotFound(target_widget_id))?;
        let node_label = target.node_label.clone();
        let param_label = target.param_label.clone();

        if let Some(existing) = self.macros[slot_index]
            .bindings
            .iter()
            .find(|b| b.target_widget_id == target_widget_id)
        {
            return Ok(existing.binding_id);
        }
        if self.macros[slot_index].bindings.len() >= MAX_BINDINGS_PER_MACRO {
            return Err(MacroModError::MaxBindingsReached {
                slot_index,
                max: MAX_BINDINGS_PER_MACRO,
            });
        }
        let binding_id = self.alloc_binding_id();
        self.macros[slot_index].bindings.push(MacroBindingItem {
            binding_id,
            target_widget_id,
            node_label,
            param_label,
            range_start_norm: range_start_norm.clamp(0.0, 1.0),
            range_end_norm: range_end_norm.clamp(0.0, 1.0),
            curve,
            enabled: true,
        });
        self.pending_events.push(MacroModEvent::BindingAdded {
            slot_index,
            binding_id,
            target_widget_id,
        });
        Ok(binding_id)
    }

    pub fn recompute_overlays(&mut self) {
        for src in &mut self.sources {
            if let Some(slot_idx) = src.macro_slot_index
                && let Some(slot) = self.macros.get(slot_idx)
            {
                src.live_value = slot.norm();
                src.phase_norm = slot.norm();
            }
        }

        let mapping_active = self.active_mapping_macro.is_some();
        let pulse_phase = self.pulse_phase;

        for target in &mut self.targets {
            let base_norm = target.knob.norm();
            let mut effective_base = base_norm;
            let mut range_min = base_norm;
            let mut range_max = base_norm;
            let mut macro_bound = false;
            let mut inverted_range = false;
            let mut active = false;

            for slot in &self.macros {
                let macro_norm = slot.norm();
                for binding in &slot.bindings {
                    if binding.target_widget_id != target.widget_id {
                        continue;
                    }
                    macro_bound = true;
                    if !binding.enabled {
                        continue;
                    }
                    active = true;
                    if binding.is_inverted() {
                        inverted_range = true;
                    }
                    let evaluated = binding.evaluate_norm(macro_norm);
                    effective_base = evaluated;
                    let lo = binding.range_start_norm.min(binding.range_end_norm);
                    let hi = binding.range_start_norm.max(binding.range_end_norm);
                    range_min = range_min.min(lo);
                    range_max = range_max.max(hi);
                }
            }

            let mut mod_delta = 0.0_f64;
            let mut mod_min_delta = 0.0_f64;
            let mut mod_max_delta = 0.0_f64;

            for route in &self.routes {
                if !route.enabled || route.target_widget_id != target.widget_id {
                    continue;
                }
                let Some(src) = self.sources.iter().find(|s| s.source_id == route.source_id) else {
                    continue;
                };
                let via_gain = match route.via_source_id {
                    Some(via_id) => self
                        .sources
                        .iter()
                        .find(|s| s.source_id == via_id)
                        .map_or(1.0, |v| v.live_value.abs().clamp(0.0, 1.0)),
                    None => 1.0,
                };
                let raw_val = match route.polarity {
                    ModPolarity::Unipolar => src.live_value.clamp(0.0, 1.0),
                    ModPolarity::Bipolar => src.live_value.clamp(-1.0, 1.0),
                };
                let shaped = route.curve.apply(raw_val);
                let contribution = shaped * via_gain * route.depth.clamp(-1.0, 1.0);
                if contribution.is_finite() {
                    mod_delta += contribution;
                }

                let max_swing = route.depth.abs().clamp(0.0, 1.0) * via_gain;
                match route.polarity {
                    ModPolarity::Unipolar => {
                        if route.depth >= 0.0 {
                            mod_max_delta += max_swing;
                        } else {
                            mod_min_delta -= max_swing;
                        }
                    }
                    ModPolarity::Bipolar => {
                        mod_min_delta -= max_swing;
                        mod_max_delta += max_swing;
                    }
                }
                active = true;
            }

            let live_norm = (effective_base + mod_delta).clamp(0.0, 1.0);
            let final_min = (range_min.min(effective_base + mod_min_delta)).clamp(0.0, 1.0);
            let final_max = (range_max.max(effective_base + mod_max_delta)).clamp(0.0, 1.0);

            target.overlay = KnobModulationOverlay {
                active,
                live_norm,
                range_min_norm: final_min,
                range_max_norm: final_max,
                macro_bound,
                mapping_target_highlight: mapping_active,
                inverted_range,
                pulse_phase,
            }
            .sanitized();
        }
    }

    pub fn apply_action(&mut self, action: MacroModAction) -> Result<bool, MacroModError> {
        let changed = match action {
            MacroModAction::SetTheme(theme_id) => {
                if self.theme_id == theme_id {
                    false
                } else {
                    self.theme_id = theme_id;
                    true
                }
            }
            MacroModAction::SelectMacroSlot(slot_index) => {
                if slot_index >= self.macros.len() {
                    return Err(MacroModError::MacroSlotOutOfRange(slot_index));
                }
                let changed = self.selected_macro_index != slot_index;
                self.selected_macro_index = slot_index;
                changed
            }
            MacroModAction::SetMacroValueNorm {
                slot_index,
                value_norm,
            } => {
                if !value_norm.is_finite() {
                    return Err(MacroModError::NonFiniteValue(value_norm));
                }
                let slot = self
                    .macros
                    .get_mut(slot_index)
                    .ok_or(MacroModError::MacroSlotOutOfRange(slot_index))?;
                let val = slot.knob.spec.norm_to_value(value_norm.clamp(0.0, 1.0));
                let updated = slot.knob.set_value(val)?;
                if updated {
                    let norm = slot.norm();
                    self.pending_events.push(MacroModEvent::MacroValueChanged {
                        slot_index,
                        value_norm: norm,
                    });
                }
                updated
            }
            MacroModAction::MacroWheel {
                slot_index,
                steps,
                shift_held,
            } => {
                let slot = self
                    .macros
                    .get_mut(slot_index)
                    .ok_or(MacroModError::MacroSlotOutOfRange(slot_index))?;
                let updated = slot.knob.apply_wheel(steps, shift_held);
                if updated {
                    let norm = slot.norm();
                    self.pending_events.push(MacroModEvent::MacroValueChanged {
                        slot_index,
                        value_norm: norm,
                    });
                }
                updated
            }
            MacroModAction::ResetMacroSlot(slot_index) => {
                let slot = self
                    .macros
                    .get_mut(slot_index)
                    .ok_or(MacroModError::MacroSlotOutOfRange(slot_index))?;
                let updated = slot.knob.double_click_reset();
                if updated {
                    let norm = slot.norm();
                    self.pending_events.push(MacroModEvent::MacroValueChanged {
                        slot_index,
                        value_norm: norm,
                    });
                }
                updated
            }
            MacroModAction::ResetAllMacros => {
                let mut any = false;
                for slot in &mut self.macros {
                    if slot.knob.double_click_reset() {
                        any = true;
                        let norm = slot.norm();
                        self.pending_events.push(MacroModEvent::MacroValueChanged {
                            slot_index: slot.slot_index,
                            value_norm: norm,
                        });
                    }
                }
                any
            }
            MacroModAction::ToggleMappingMode(slot_index) => {
                if slot_index >= self.macros.len() {
                    return Err(MacroModError::MacroSlotOutOfRange(slot_index));
                }
                self.selected_macro_index = slot_index;
                if self.active_mapping_macro == Some(slot_index) {
                    self.active_mapping_macro = None;
                } else {
                    self.active_mapping_macro = Some(slot_index);
                }
                true
            }
            MacroModAction::ExitMappingMode => self.active_mapping_macro.take().is_some(),
            MacroModAction::ClickTargetKnob(widget_id) => {
                if let Some(slot_index) = self.active_mapping_macro {
                    self.add_binding_internal(
                        slot_index,
                        widget_id,
                        0.1,
                        0.9,
                        ModCurveKind::Linear,
                    )?;
                    true
                } else if !self.targets.iter().any(|t| t.widget_id == widget_id) {
                    return Err(MacroModError::TargetNotFound(widget_id));
                } else {
                    false
                }
            }
            MacroModAction::SetTargetBaseNorm {
                widget_id,
                base_norm,
            } => {
                if !base_norm.is_finite() {
                    return Err(MacroModError::NonFiniteValue(base_norm));
                }
                let target = self
                    .targets
                    .iter_mut()
                    .find(|t| t.widget_id == widget_id)
                    .ok_or(MacroModError::TargetNotFound(widget_id))?;
                let val = target.knob.spec.norm_to_value(base_norm.clamp(0.0, 1.0));
                target.knob.set_value(val)?
            }
            MacroModAction::OpenMacroRename(slot_index) => {
                let slot = self
                    .macros
                    .get_mut(slot_index)
                    .ok_or(MacroModError::MacroSlotOutOfRange(slot_index))?;
                slot.rename_active = true;
                slot.rename_draft = slot.label.clone();
                slot.rename_error = None;
                true
            }
            MacroModAction::UpdateMacroRenameDraft { slot_index, draft } => {
                let slot = self
                    .macros
                    .get_mut(slot_index)
                    .ok_or(MacroModError::MacroSlotOutOfRange(slot_index))?;
                slot.rename_draft = draft;
                slot.rename_error = None;
                true
            }
            MacroModAction::CommitMacroRename { slot_index, name } => {
                let slot = self
                    .macros
                    .get_mut(slot_index)
                    .ok_or(MacroModError::MacroSlotOutOfRange(slot_index))?;
                let trimmed = name.trim();
                if trimmed.is_empty() {
                    let err = MacroModError::EmptyMacroName;
                    slot.rename_error = Some(err.chinese_message().to_string());
                    self.revision = self.revision.saturating_add(1);
                    return Err(err);
                }
                let char_len = trimmed.chars().count();
                if char_len > MAX_MACRO_NAME_CHARS {
                    let err = MacroModError::MacroNameTooLong {
                        len: char_len,
                        max: MAX_MACRO_NAME_CHARS,
                    };
                    slot.rename_error = Some(err.chinese_message().to_string());
                    self.revision = self.revision.saturating_add(1);
                    return Err(err);
                }
                slot.label = trimmed.to_string();
                slot.knob.spec.label = trimmed.to_string();
                slot.rename_draft = trimmed.to_string();
                slot.rename_active = false;
                slot.rename_error = None;
                self.pending_events.push(MacroModEvent::MacroRenamed {
                    slot_index,
                    label: trimmed.to_string(),
                });
                true
            }
            MacroModAction::CancelMacroRename(slot_index) => {
                let slot = self
                    .macros
                    .get_mut(slot_index)
                    .ok_or(MacroModError::MacroSlotOutOfRange(slot_index))?;
                slot.rename_active = false;
                slot.rename_draft = slot.label.clone();
                slot.rename_error = None;
                true
            }
            MacroModAction::AdjustBindingRange {
                slot_index,
                binding_id,
                range_start_norm,
                range_end_norm,
            } => {
                if !range_start_norm.is_finite() {
                    return Err(MacroModError::NonFiniteValue(range_start_norm));
                }
                if !range_end_norm.is_finite() {
                    return Err(MacroModError::NonFiniteValue(range_end_norm));
                }
                let slot = self
                    .macros
                    .get_mut(slot_index)
                    .ok_or(MacroModError::MacroSlotOutOfRange(slot_index))?;
                let binding = slot
                    .bindings
                    .iter_mut()
                    .find(|b| b.binding_id == binding_id)
                    .ok_or(MacroModError::BindingNotFound(binding_id))?;
                binding.range_start_norm = range_start_norm.clamp(0.0, 1.0);
                binding.range_end_norm = range_end_norm.clamp(0.0, 1.0);
                true
            }
            MacroModAction::NudgeBindingRangeStart {
                slot_index,
                binding_id,
                delta,
            } => {
                if !delta.is_finite() {
                    return Err(MacroModError::NonFiniteValue(delta));
                }
                let slot = self
                    .macros
                    .get_mut(slot_index)
                    .ok_or(MacroModError::MacroSlotOutOfRange(slot_index))?;
                let binding = slot
                    .bindings
                    .iter_mut()
                    .find(|b| b.binding_id == binding_id)
                    .ok_or(MacroModError::BindingNotFound(binding_id))?;
                binding.range_start_norm = (binding.range_start_norm + delta).clamp(0.0, 1.0);
                true
            }
            MacroModAction::NudgeBindingRangeEnd {
                slot_index,
                binding_id,
                delta,
            } => {
                if !delta.is_finite() {
                    return Err(MacroModError::NonFiniteValue(delta));
                }
                let slot = self
                    .macros
                    .get_mut(slot_index)
                    .ok_or(MacroModError::MacroSlotOutOfRange(slot_index))?;
                let binding = slot
                    .bindings
                    .iter_mut()
                    .find(|b| b.binding_id == binding_id)
                    .ok_or(MacroModError::BindingNotFound(binding_id))?;
                binding.range_end_norm = (binding.range_end_norm + delta).clamp(0.0, 1.0);
                true
            }
            MacroModAction::InvertBindingRange {
                slot_index,
                binding_id,
            } => {
                let slot = self
                    .macros
                    .get_mut(slot_index)
                    .ok_or(MacroModError::MacroSlotOutOfRange(slot_index))?;
                let binding = slot
                    .bindings
                    .iter_mut()
                    .find(|b| b.binding_id == binding_id)
                    .ok_or(MacroModError::BindingNotFound(binding_id))?;
                std::mem::swap(&mut binding.range_start_norm, &mut binding.range_end_norm);
                true
            }
            MacroModAction::CycleBindingCurve {
                slot_index,
                binding_id,
            } => {
                let slot = self
                    .macros
                    .get_mut(slot_index)
                    .ok_or(MacroModError::MacroSlotOutOfRange(slot_index))?;
                let binding = slot
                    .bindings
                    .iter_mut()
                    .find(|b| b.binding_id == binding_id)
                    .ok_or(MacroModError::BindingNotFound(binding_id))?;
                binding.curve = binding.curve.next();
                true
            }
            MacroModAction::ToggleBindingEnabled {
                slot_index,
                binding_id,
            } => {
                let slot = self
                    .macros
                    .get_mut(slot_index)
                    .ok_or(MacroModError::MacroSlotOutOfRange(slot_index))?;
                let binding = slot
                    .bindings
                    .iter_mut()
                    .find(|b| b.binding_id == binding_id)
                    .ok_or(MacroModError::BindingNotFound(binding_id))?;
                binding.enabled = !binding.enabled;
                true
            }
            MacroModAction::RemoveBinding {
                slot_index,
                binding_id,
            } => {
                let slot = self
                    .macros
                    .get_mut(slot_index)
                    .ok_or(MacroModError::MacroSlotOutOfRange(slot_index))?;
                let before = slot.bindings.len();
                slot.bindings.retain(|b| b.binding_id != binding_id);
                if slot.bindings.len() == before {
                    return Err(MacroModError::BindingNotFound(binding_id));
                }
                self.pending_events.push(MacroModEvent::BindingRemoved {
                    slot_index,
                    binding_id,
                });
                true
            }
            MacroModAction::ToggleModDrawer => {
                self.drawer_open = !self.drawer_open;
                true
            }
            MacroModAction::SelectModSource(source_id) => {
                if !self.sources.iter().any(|s| s.source_id == source_id) {
                    return Err(MacroModError::SourceNotFound(source_id));
                }
                let changed = self.selected_source_id != source_id;
                self.selected_source_id = source_id;
                changed
            }
            MacroModAction::CycleModSourceWave(source_id) => {
                let src = self
                    .sources
                    .iter_mut()
                    .find(|s| s.source_id == source_id)
                    .ok_or(MacroModError::SourceNotFound(source_id))?;
                src.wave_shape = src.wave_shape.next();
                true
            }
            MacroModAction::UpdateSourceLiveValue {
                source_id,
                live_value,
                phase_norm,
            } => {
                if !live_value.is_finite() {
                    return Err(MacroModError::NonFiniteValue(live_value));
                }
                if !phase_norm.is_finite() {
                    return Err(MacroModError::NonFiniteValue(phase_norm));
                }
                let src = self
                    .sources
                    .iter_mut()
                    .find(|s| s.source_id == source_id)
                    .ok_or(MacroModError::SourceNotFound(source_id))?;
                src.live_value = live_value.clamp(-1.0, 1.0);
                src.phase_norm = phase_norm.rem_euclid(1.0);
                true
            }
            MacroModAction::AddModRoute {
                source_id,
                target_widget_id,
            } => {
                if !self.sources.iter().any(|s| s.source_id == source_id) {
                    return Err(MacroModError::SourceNotFound(source_id));
                }
                let target_label = self
                    .targets
                    .iter()
                    .find(|t| t.widget_id == target_widget_id)
                    .ok_or(MacroModError::TargetNotFound(target_widget_id))?
                    .full_label();
                let route_id = self.alloc_route_id();
                self.routes.push(ModRouteItem {
                    route_id,
                    source_id,
                    via_source_id: None,
                    target_widget_id,
                    target_label,
                    depth: 0.4,
                    polarity: ModPolarity::Bipolar,
                    curve: ModCurveKind::Linear,
                    enabled: true,
                });
                self.pending_events.push(MacroModEvent::RouteAdded {
                    route_id,
                    source_id,
                    target_widget_id,
                });
                true
            }
            MacroModAction::RemoveModRoute(route_id) => {
                let before = self.routes.len();
                self.routes.retain(|r| r.route_id != route_id);
                if self.routes.len() == before {
                    return Err(MacroModError::RouteNotFound(route_id));
                }
                self.pending_events
                    .push(MacroModEvent::RouteRemoved { route_id });
                true
            }
            MacroModAction::SetRouteDepth { route_id, depth } => {
                if !depth.is_finite() {
                    return Err(MacroModError::NonFiniteValue(depth));
                }
                let route = self
                    .routes
                    .iter_mut()
                    .find(|r| r.route_id == route_id)
                    .ok_or(MacroModError::RouteNotFound(route_id))?;
                let next = depth.clamp(-1.0, 1.0);
                if (next - route.depth).abs() <= 1e-9 {
                    false
                } else {
                    route.depth = next;
                    true
                }
            }
            MacroModAction::NudgeRouteDepth { route_id, delta } => {
                if !delta.is_finite() {
                    return Err(MacroModError::NonFiniteValue(delta));
                }
                let route = self
                    .routes
                    .iter_mut()
                    .find(|r| r.route_id == route_id)
                    .ok_or(MacroModError::RouteNotFound(route_id))?;
                route.depth = (route.depth + delta).clamp(-1.0, 1.0);
                true
            }
            MacroModAction::ToggleRoutePolarity(route_id) => {
                let route = self
                    .routes
                    .iter_mut()
                    .find(|r| r.route_id == route_id)
                    .ok_or(MacroModError::RouteNotFound(route_id))?;
                route.polarity = route.polarity.toggled();
                true
            }
            MacroModAction::CycleRouteCurve(route_id) => {
                let route = self
                    .routes
                    .iter_mut()
                    .find(|r| r.route_id == route_id)
                    .ok_or(MacroModError::RouteNotFound(route_id))?;
                route.curve = route.curve.next();
                true
            }
            MacroModAction::ToggleRouteEnabled(route_id) => {
                let route = self
                    .routes
                    .iter_mut()
                    .find(|r| r.route_id == route_id)
                    .ok_or(MacroModError::RouteNotFound(route_id))?;
                route.enabled = !route.enabled;
                true
            }
            MacroModAction::SetRouteViaSource {
                route_id,
                via_source_id,
            } => {
                if let Some(vid) = via_source_id
                    && !self.sources.iter().any(|s| s.source_id == vid)
                {
                    return Err(MacroModError::SourceNotFound(vid));
                }
                let route = self
                    .routes
                    .iter_mut()
                    .find(|r| r.route_id == route_id)
                    .ok_or(MacroModError::RouteNotFound(route_id))?;
                if via_source_id == Some(route.source_id) {
                    return Err(MacroModError::SelfViaSource(route.source_id));
                }
                route.via_source_id = via_source_id;
                true
            }
            MacroModAction::CycleRouteViaSource(route_id) => {
                let route_source_id = self
                    .routes
                    .iter()
                    .find(|r| r.route_id == route_id)
                    .ok_or(MacroModError::RouteNotFound(route_id))?
                    .source_id;
                let candidates: Vec<Option<u64>> = std::iter::once(None)
                    .chain(
                        self.sources
                            .iter()
                            .filter(|s| s.source_id != route_source_id)
                            .map(|s| Some(s.source_id)),
                    )
                    .collect();
                let route = self
                    .routes
                    .iter_mut()
                    .find(|r| r.route_id == route_id)
                    .ok_or(MacroModError::RouteNotFound(route_id))?;
                let pos = candidates
                    .iter()
                    .position(|c| *c == route.via_source_id)
                    .unwrap_or(0);
                route.via_source_id = candidates[(pos + 1) % candidates.len()];
                true
            }
            MacroModAction::AdvancePulsePhase(delta) => {
                if !delta.is_finite() {
                    return Err(MacroModError::NonFiniteValue(f64::from(delta)));
                }
                self.pulse_phase = (self.pulse_phase + delta).rem_euclid(1.0);
                true
            }
        };

        self.recompute_overlays();
        if changed {
            self.revision = self.revision.saturating_add(1);
        }
        Ok(changed)
    }
}

pub fn apply_macro_mod_action<A: Application>(
    state: &mut MacroModWorkspaceState,
    runtime: &mut AppRuntime<A>,
    action: MacroModAction,
) -> Result<bool, MacroModError> {
    let result = state.apply_action(action);
    match result {
        Ok(changed) => {
            if changed {
                runtime.invalidate();
            }
            Ok(changed)
        }
        Err(err) => {
            runtime.invalidate();
            Err(err)
        }
    }
}
