use std::collections::BTreeMap;

use unbound_daw_audio::ModularEngineTelemetry;
use unbound_daw_core::modular_patch_graph::{
    CableId, MacroBinding, MacroCurve, MacroSlot, ModularPatch, ModuleId, ModuleInstance,
    PatchCable, PortDirection as CorePortDirection, PortSpec as CorePortSpec, RackPosition,
    SignalDomain as CoreSignalDomain,
};

use crate::views::modular_macro_browser_ui::{
    MODULAR_STUDIO_COMBINED_MAX_PRIMITIVES, MacroCurveMode, ModularMacroBrowserAction,
    ModularMacroBrowserState, apply_modular_macro_browser_action,
};
use crate::views::modular_patchbay_canvas_ui::{
    ModularPatchbayIntent, ModularPatchbayState, ModuleKind, PortDirection, SignalDomain,
    apply_intent,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const MODULAR_STUDIO_COMBINED_BUDGET: usize = MODULAR_STUDIO_COMBINED_MAX_PRIMITIVES;

#[derive(Debug, Clone, PartialEq)]
pub struct ModularStudioState {
    pub theme_id: DawThemeId,
    pub patchbay: ModularPatchbayState,
    pub macro_browser: ModularMacroBrowserState,
    pub last_telemetry: ModularEngineTelemetry,
    pub status_message: String,
}

impl Default for ModularStudioState {
    fn default() -> Self {
        Self::new(DawThemeId::Dark)
    }
}

impl ModularStudioState {
    #[must_use]
    pub fn new(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            patchbay: ModularPatchbayState::eurorack_showcase(theme_id),
            macro_browser: ModularMacroBrowserState::demo_full_load(theme_id),
            last_telemetry: ModularEngineTelemetry::initial(),
            status_message: String::from("模块化机架已就绪"),
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.patchbay.theme_id = theme_id;
        self.macro_browser.theme_id = theme_id;
    }

    pub fn apply_patchbay_intent(&mut self, intent: ModularPatchbayIntent) {
        apply_intent(&mut self.patchbay, &intent);
        self.status_message = self.patchbay.status_message.to_string();
    }

    pub fn apply_browser_action(&mut self, action: &ModularMacroBrowserAction) {
        apply_modular_macro_browser_action(&mut self.macro_browser, action);
        if let ModularMacroBrowserAction::SetTheme(theme_id) = action {
            self.set_theme(*theme_id);
        }
        self.status_message = self.macro_browser.last_status_note.clone();
    }

    pub fn sync_telemetry(&mut self, telemetry: ModularEngineTelemetry) {
        self.last_telemetry = telemetry;
        if telemetry.total_frames_processed > 0 {
            let mut peak = 0.0_f32;
            let mut sq_sum = 0.0_f32;
            let mut samples = Vec::with_capacity(telemetry.scope_preview.len());
            for &s in &telemetry.scope_preview {
                let clean = if s.is_finite() { s } else { 0.0 };
                peak = peak.max(clean.abs());
                sq_sum += clean * clean;
                samples.push(clean);
            }
            let rms = (sq_sum / (telemetry.scope_preview.len().max(1) as f32)).sqrt();
            self.patchbay.scope.samples = samples;
            self.patchbay.scope.peak = peak;
            self.patchbay.scope.rms = rms;
        }
        if telemetry.active {
            for (idx, slot) in self.macro_browser.macros.iter_mut().enumerate() {
                if let Some(&v) = telemetry.macro_values.get(idx)
                    && v.is_finite()
                {
                    slot.value_norm = v.clamp(0.0, 1.0);
                }
            }
        }
    }

    #[must_use]
    pub fn build_core_patch(&self) -> ModularPatch {
        let mut patch = ModularPatch::new();
        let mut module_port_names: BTreeMap<(u32, u32), String> = BTreeMap::new();

        for module in &self.patchbay.modules {
            let mut ports = BTreeMap::new();
            for port in &module.ports {
                let port_key = format!("p_{}", port.port_id);
                module_port_names.insert((module.module_id, port.port_id), port_key.clone());
                ports.insert(
                    port_key.clone(),
                    CorePortSpec {
                        id: port_key,
                        name: port.label.to_string(),
                        direction: match port.direction {
                            PortDirection::Input => CorePortDirection::Input,
                            PortDirection::Output => CorePortDirection::Output,
                        },
                        domain: map_ui_domain_to_core(port.domain),
                        default_value: 0.0,
                    },
                );
            }
            let mut params = BTreeMap::new();
            for knob in &module.knobs {
                params.insert(format!("k_{}", knob.knob_id), knob.normalized);
            }
            let module_id = ModuleId(u64::from(module.module_id));
            patch.modules.insert(
                module_id,
                ModuleInstance {
                    id: module_id,
                    module_type: map_ui_kind_to_core_type(module.kind).to_string(),
                    display_name: module.title.to_string(),
                    position: RackPosition {
                        row: module.row.min(usize::from(u16::MAX)) as u16,
                        hp_offset: u16::from(module.hp_offset),
                        hp_width: u16::from(module.hp_width),
                    },
                    ports,
                    params,
                    bypassed: false,
                },
            );
        }

        for cable in &self.patchbay.cables {
            let Some(src_port) = module_port_names.get(&(cable.from_module, cable.from_port))
            else {
                continue;
            };
            let Some(dst_port) = module_port_names.get(&(cable.to_module, cable.to_port)) else {
                continue;
            };
            let cable_id = CableId(u64::from(cable.cable_id));
            patch.cables.insert(
                cable_id,
                PatchCable {
                    id: cable_id,
                    source_module: ModuleId(u64::from(cable.from_module)),
                    source_port: src_port.clone(),
                    target_module: ModuleId(u64::from(cable.to_module)),
                    target_port: dst_port.clone(),
                    attenuverter: 1.0,
                    explicit_feedback_delay: cable.feedback_delay_edge,
                    muted: false,
                },
            );
        }

        let first_module_id = patch.modules.keys().next().copied();
        for (idx, ui_slot) in self.macro_browser.macros.iter().enumerate() {
            if let Some(core_slot) = patch.macros.get_mut(idx) {
                let mut bindings = Vec::new();
                if let Some(mod_id) = first_module_id {
                    bindings.push(MacroBinding {
                        target_module: mod_id,
                        param_key: String::from("k_1"),
                        min_value: ui_slot.min_norm,
                        max_value: ui_slot.max_norm,
                        curve: match ui_slot.curve {
                            MacroCurveMode::Linear => MacroCurve::Linear,
                            MacroCurveMode::Exponential => MacroCurve::Exponential,
                            MacroCurveMode::Logarithmic => MacroCurve::Logarithmic,
                        },
                    });
                }
                *core_slot = MacroSlot {
                    index: ui_slot.slot_index,
                    label: ui_slot.label.clone(),
                    value: ui_slot.value_norm,
                    bindings,
                };
            }
        }

        patch
    }
}

fn map_ui_kind_to_core_type(kind: ModuleKind) -> &'static str {
    match kind {
        ModuleKind::Vco => "vco",
        ModuleKind::Vcf => "vcf",
        ModuleKind::Adsr => "adsr",
        ModuleKind::Lfo => "lfo",
        ModuleKind::Vca => "vca",
        ModuleKind::SampleAndHold => "sample_and_hold",
        ModuleKind::Mixer => "mixer",
    }
}

fn map_ui_domain_to_core(domain: SignalDomain) -> CoreSignalDomain {
    match domain {
        SignalDomain::Audio => CoreSignalDomain::Audio,
        SignalDomain::PitchVOct => CoreSignalDomain::PitchVOct,
        SignalDomain::Gate => CoreSignalDomain::Gate,
        SignalDomain::Trigger => CoreSignalDomain::Trigger,
        SignalDomain::CvBipolar => CoreSignalDomain::CvBipolar,
        SignalDomain::CvUnipolar => CoreSignalDomain::CvUnipolar,
    }
}
