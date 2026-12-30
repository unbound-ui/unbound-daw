use std::collections::BTreeMap;

use unbound_daw_core::model::Project;
use unbound_daw_core::modular_patch_graph::{
    CompiledPatchPlan, ExecutionStage, MacroCurve as CoreMacroCurve, ModularPatch, ModuleId,
    ModuleInstance, PortDirection, SignalDomain as CoreSignalDomain, compile_patch_plan,
    load_project_modular_patch,
};
use unbound_daw_core::timebase::SampleRate;

use crate::modular_cv_modules_dsp::{
    AdsrCore, LfoCore, MixerAttenuverterCore, ModularUnitState, ShCore, VcaCore, VcoCore,
    ZdfSvfCore,
};
use crate::modular_rack_engine_dsp::{
    CompiledCableEdge, CompiledNodeSpec, CompiledPlanLayout, ExecutionSegment,
    ExecutionSegmentKind, MAX_MACROS, MAX_PARAMS_PER_NODE, MAX_PORTS_PER_NODE, MAX_TELEMETRY_PORTS,
    MacroBindingSpec, MacroCurve as EngineMacroCurve, ModularNodeKind, ModularRackEngine,
    ModularTelemetrySnapshot, SignalDomain as EngineSignalDomain, SoftLimiterConfig, sanitize_f32,
};
use crate::{BLOCK_FRAMES, RenderSeed};

pub const MODULAR_SCOPE_PREVIEW_LEN: usize = 64;
pub const MODULAR_PORT_PEAK_LEN: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModularDspTelemetry {
    pub active: bool,
    pub module_count: u16,
    pub cable_count: u16,
    pub macro_values: [f32; MAX_MACROS],
    pub scope_preview: [f32; MODULAR_SCOPE_PREVIEW_LEN],
    pub port_peaks: [f32; MODULAR_PORT_PEAK_LEN],
    pub total_frames_processed: u64,
    pub feedback_clipped_samples: u64,
    pub master_clipped_samples: u64,
    pub sanitized_non_finite_count: u64,
}

impl ModularDspTelemetry {
    pub const fn initial() -> Self {
        Self {
            active: false,
            module_count: 0,
            cable_count: 0,
            macro_values: [0.0; MAX_MACROS],
            scope_preview: [0.0; MODULAR_SCOPE_PREVIEW_LEN],
            port_peaks: [0.0; MODULAR_PORT_PEAK_LEN],
            total_frames_processed: 0,
            feedback_clipped_samples: 0,
            master_clipped_samples: 0,
            sanitized_non_finite_count: 0,
        }
    }
}

impl Default for ModularDspTelemetry {
    fn default() -> Self {
        Self::initial()
    }
}

#[derive(Debug, Clone)]
pub struct CompiledModularState {
    pub active: bool,
    module_count: u16,
    cable_count: u16,
    engine: ModularRackEngine,
    cv_units: Vec<ModularUnitState>,
    macro_values: [f32; MAX_MACROS],
    scratch_l: [f32; BLOCK_FRAMES],
    scratch_r: [f32; BLOCK_FRAMES],
    telemetry: ModularTelemetrySnapshot,
}

impl CompiledModularState {
    pub fn inactive() -> Self {
        Self {
            active: false,
            module_count: 0,
            cable_count: 0,
            engine: ModularRackEngine::new(),
            cv_units: Vec::new(),
            macro_values: [0.0; MAX_MACROS],
            scratch_l: [0.0; BLOCK_FRAMES],
            scratch_r: [0.0; BLOCK_FRAMES],
            telemetry: ModularTelemetrySnapshot::new(),
        }
    }

    pub fn compile(project: &Project, sample_rate: SampleRate, seed: RenderSeed) -> Self {
        let Ok(Some(patch)) = load_project_modular_patch(project, true) else {
            return Self::inactive();
        };
        Self::compile_from_patch(&patch, sample_rate.get() as f32, seed)
    }

    pub fn compile_from_patch(patch: &ModularPatch, sample_rate_hz: f32, seed: RenderSeed) -> Self {
        let Ok(plan) = compile_patch_plan(patch) else {
            return Self::inactive();
        };
        let layout = build_plan_layout_from_core(patch, &plan, sample_rate_hz);
        let mut engine = ModularRackEngine::new();
        if engine.load_compiled_plan(&layout, seed).is_err() {
            return Self::inactive();
        }
        let cv_units = build_cv_units_from_patch(patch, &plan, sample_rate_hz, seed);
        let mut macro_values = [0.0_f32; MAX_MACROS];
        for (idx, slot) in patch.macros.iter().enumerate().take(MAX_MACROS) {
            macro_values[idx] = if slot.value.is_finite() {
                slot.value.clamp(0.0, 1.0)
            } else {
                0.0
            };
        }
        Self {
            active: !patch.modules.is_empty(),
            module_count: patch.modules.len().min(usize::from(u16::MAX)) as u16,
            cable_count: patch.cables.len().min(usize::from(u16::MAX)) as u16,
            engine,
            cv_units,
            macro_values,
            scratch_l: [0.0; BLOCK_FRAMES],
            scratch_r: [0.0; BLOCK_FRAMES],
            telemetry: ModularTelemetrySnapshot::new(),
        }
    }

    pub fn set_macro_value(&mut self, slot: u8, value: f32) {
        let idx = usize::from(slot);
        if idx < MAX_MACROS && value.is_finite() {
            self.macro_values[idx] = value.clamp(0.0, 1.0);
        }
    }

    pub fn macro_values(&self) -> [f32; MAX_MACROS] {
        self.macro_values
    }

    pub fn cv_unit_count(&self) -> usize {
        self.cv_units.len()
    }

    pub fn telemetry_snapshot(&self) -> ModularTelemetrySnapshot {
        self.telemetry.clone()
    }

    pub fn dsp_telemetry(&self) -> ModularDspTelemetry {
        let mut scope_preview = [0.0_f32; MODULAR_SCOPE_PREVIEW_LEN];
        let step =
            (crate::modular_rack_engine_dsp::SCOPE_CAPACITY / MODULAR_SCOPE_PREVIEW_LEN).max(1);
        let start = self.telemetry.scope_write_idx % crate::modular_rack_engine_dsp::SCOPE_CAPACITY;
        for (i, dst) in scope_preview.iter_mut().enumerate() {
            let src_idx = (start + i * step) % crate::modular_rack_engine_dsp::SCOPE_CAPACITY;
            *dst = sanitize_f32(self.telemetry.scope_left[src_idx]);
        }
        let mut port_peaks = [0.0_f32; MODULAR_PORT_PEAK_LEN];
        for (i, dst) in port_peaks.iter_mut().enumerate() {
            if i < self.telemetry.active_port_count {
                *dst = sanitize_f32(self.telemetry.port_levels[i].peak);
            }
        }
        ModularDspTelemetry {
            active: self.active,
            module_count: self.module_count,
            cable_count: self.cable_count,
            macro_values: self.macro_values,
            scope_preview,
            port_peaks,
            total_frames_processed: self.telemetry.total_frames_processed,
            feedback_clipped_samples: self.telemetry.feedback_clipped_samples,
            master_clipped_samples: self.telemetry.master_clipped_samples,
            sanitized_non_finite_count: self.telemetry.sanitized_non_finite_count,
        }
    }

    pub fn process_cv_unit_sample(
        &mut self,
        unit_idx: usize,
        inputs: &[f32],
        params: &[f32],
        outputs: &mut [f32],
    ) -> bool {
        let Some(unit) = self.cv_units.get_mut(unit_idx) else {
            return false;
        };
        unit.process_sample(inputs, params, outputs);
        true
    }

    pub fn process_and_mix_block(
        &mut self,
        master_l: &mut [f64; BLOCK_FRAMES],
        master_r: &mut [f64; BLOCK_FRAMES],
    ) {
        if !self.active {
            return;
        }
        self.engine.process_block(
            BLOCK_FRAMES,
            &self.macro_values,
            &mut self.scratch_l,
            &mut self.scratch_r,
            &mut self.telemetry,
        );
        for i in 0..BLOCK_FRAMES {
            let l = sanitize_f32(self.scratch_l[i]);
            let r = sanitize_f32(self.scratch_r[i]);
            master_l[i] += f64::from(l);
            master_r[i] += f64::from(r);
        }
    }
}

pub fn map_core_module_kind(module_type: &str) -> ModularNodeKind {
    match module_type.to_ascii_lowercase().as_str() {
        "vco" | "oscillator" => ModularNodeKind::Vco,
        "vcf" | "filter" | "multimode_vcf" => ModularNodeKind::Vcf,
        "adsr" | "envelope" => ModularNodeKind::Adsr,
        "lfo" => ModularNodeKind::Lfo,
        "vca" | "amplifier" => ModularNodeKind::Vca,
        "sh" | "sample_and_hold" | "sample_hold" => ModularNodeKind::SampleAndHold,
        "mixer" | "mixer_attenuverter" => ModularNodeKind::Mixer,
        "delay_one_sample" | "delay1" => ModularNodeKind::DelayOneSample,
        "output" | "output_sink" | "sink" => ModularNodeKind::OutputSink,
        _ => ModularNodeKind::Mixer,
    }
}

pub fn map_core_signal_domain(domain: CoreSignalDomain) -> EngineSignalDomain {
    match domain {
        CoreSignalDomain::Audio => EngineSignalDomain::Audio,
        CoreSignalDomain::PitchVOct => EngineSignalDomain::PitchVOct,
        CoreSignalDomain::Gate => EngineSignalDomain::Gate,
        CoreSignalDomain::Trigger => EngineSignalDomain::Trigger,
        CoreSignalDomain::CvBipolar => EngineSignalDomain::CvBipolar,
        CoreSignalDomain::CvUnipolar => EngineSignalDomain::CvUnipolar,
    }
}

pub fn map_core_macro_curve(curve: CoreMacroCurve) -> EngineMacroCurve {
    match curve {
        CoreMacroCurve::Linear => EngineMacroCurve::Linear,
        CoreMacroCurve::Exponential => EngineMacroCurve::Exponential,
        CoreMacroCurve::Logarithmic => EngineMacroCurve::Logarithmic,
    }
}

pub fn build_cv_units_from_patch(
    patch: &ModularPatch,
    plan: &CompiledPatchPlan,
    sample_rate_hz: f32,
    seed: RenderSeed,
) -> Vec<ModularUnitState> {
    let mut units = Vec::with_capacity(plan.execution_order.len());
    for (idx, module_id) in plan.execution_order.iter().enumerate() {
        let Some(instance) = patch.modules.get(module_id) else {
            continue;
        };
        let unit_seed = RenderSeed::new(
            seed.get()
                .wrapping_add(module_id.0.wrapping_mul(0x9E37_79B9_7F4A_7C15))
                .wrapping_add(idx as u64),
        );
        let mut unit = match map_core_module_kind(&instance.module_type) {
            ModularNodeKind::Vco => ModularUnitState::Vco(VcoCore::new(sample_rate_hz)),
            ModularNodeKind::Vcf => ModularUnitState::Vcf(ZdfSvfCore::new(sample_rate_hz)),
            ModularNodeKind::Adsr => ModularUnitState::Adsr(AdsrCore::new(sample_rate_hz)),
            ModularNodeKind::Lfo => ModularUnitState::Lfo(LfoCore::new(sample_rate_hz)),
            ModularNodeKind::Vca => ModularUnitState::Vca(VcaCore::new(sample_rate_hz)),
            ModularNodeKind::SampleAndHold => {
                ModularUnitState::SampleAndHold(ShCore::new(sample_rate_hz, unit_seed))
            }
            ModularNodeKind::Mixer
            | ModularNodeKind::DelayOneSample
            | ModularNodeKind::OutputSink => {
                ModularUnitState::Mixer(MixerAttenuverterCore::new(sample_rate_hz))
            }
        };
        unit.reset(sample_rate_hz, unit_seed);
        units.push(unit);
    }
    units
}

fn collect_sorted_port_index(
    instance: &ModuleInstance,
    direction: PortDirection,
) -> BTreeMap<String, usize> {
    let mut map = BTreeMap::new();
    let mut idx = 0usize;
    for (port_id, spec) in &instance.ports {
        if spec.direction == direction && idx < MAX_PORTS_PER_NODE {
            map.insert(port_id.clone(), idx);
            idx += 1;
        }
    }
    map
}

fn collect_sorted_param_index(instance: &ModuleInstance) -> BTreeMap<String, usize> {
    let mut map = BTreeMap::new();
    let mut idx = 0usize;
    for key in instance.params.keys() {
        if idx < MAX_PARAMS_PER_NODE {
            map.insert(key.clone(), idx);
            idx += 1;
        }
    }
    map
}

pub fn build_plan_layout_from_core(
    patch: &ModularPatch,
    plan: &CompiledPatchPlan,
    sample_rate_hz: f32,
) -> CompiledPlanLayout {
    let mut module_to_idx: BTreeMap<ModuleId, usize> = BTreeMap::new();
    let mut input_port_maps: BTreeMap<ModuleId, BTreeMap<String, usize>> = BTreeMap::new();
    let mut output_port_maps: BTreeMap<ModuleId, BTreeMap<String, usize>> = BTreeMap::new();
    let mut param_maps: BTreeMap<ModuleId, BTreeMap<String, usize>> = BTreeMap::new();
    let mut nodes = Vec::with_capacity(plan.execution_order.len());
    let mut telemetry_ports = Vec::new();

    for &module_id in &plan.execution_order {
        let Some(instance) = patch.modules.get(&module_id) else {
            continue;
        };
        let node_idx = nodes.len();
        module_to_idx.insert(module_id, node_idx);

        let kind = map_core_module_kind(&instance.module_type);
        let in_ports = collect_sorted_port_index(instance, PortDirection::Input);
        let out_ports = collect_sorted_port_index(instance, PortDirection::Output);
        let p_map = collect_sorted_param_index(instance);

        let mut base_params = [0.0_f32; MAX_PARAMS_PER_NODE];
        for (key, &p_idx) in &p_map {
            if let Some(&val) = instance.params.get(key) {
                base_params[p_idx] = sanitize_f32(val);
            }
        }

        let mut input_domains = [EngineSignalDomain::Audio; MAX_PORTS_PER_NODE];
        for (port_id, &p_idx) in &in_ports {
            if let Some(spec) = instance.ports.get(port_id) {
                input_domains[p_idx] = map_core_signal_domain(spec.domain);
            }
        }

        let mut output_domains = [EngineSignalDomain::Audio; MAX_PORTS_PER_NODE];
        for (port_id, &p_idx) in &out_ports {
            if let Some(spec) = instance.ports.get(port_id) {
                output_domains[p_idx] = map_core_signal_domain(spec.domain);
            }
            if telemetry_ports.len() < MAX_TELEMETRY_PORTS {
                telemetry_ports.push((node_idx, p_idx));
            }
        }

        nodes.push(CompiledNodeSpec {
            node_id: module_id.0.min(u64::from(u32::MAX)) as u32,
            kind,
            base_params,
            input_domains,
            output_domains,
        });

        input_port_maps.insert(module_id, in_ports);
        output_port_maps.insert(module_id, out_ports);
        param_maps.insert(module_id, p_map);
    }

    let mut edges = Vec::with_capacity(plan.cables.len());
    for cable in &plan.cables {
        if cable.muted {
            continue;
        }
        let Some(&src_node_idx) = module_to_idx.get(&cable.source_module) else {
            continue;
        };
        let Some(&dst_node_idx) = module_to_idx.get(&cable.target_module) else {
            continue;
        };
        let src_port = output_port_maps
            .get(&cable.source_module)
            .and_then(|m| m.get(&cable.source_port))
            .copied()
            .unwrap_or(0)
            .min(MAX_PORTS_PER_NODE - 1);
        let dst_port = input_port_maps
            .get(&cable.target_module)
            .and_then(|m| m.get(&cable.target_port))
            .copied()
            .unwrap_or(0)
            .min(MAX_PORTS_PER_NODE - 1);
        edges.push(CompiledCableEdge {
            cable_id: cable.cable_id.0.min(u64::from(u32::MAX)) as u32,
            src_node_idx,
            src_port,
            dst_node_idx,
            dst_port,
            gain: sanitize_f32(cable.attenuverter),
            feedback_delay_edge: cable.feedback_delay_edge,
        });
    }

    let mut macro_bindings = Vec::new();
    for (macro_idx, slot) in patch.macros.iter().enumerate().take(MAX_MACROS) {
        for binding in &slot.bindings {
            let Some(&target_node_idx) = module_to_idx.get(&binding.target_module) else {
                continue;
            };
            let target_param_idx = param_maps
                .get(&binding.target_module)
                .and_then(|m| m.get(&binding.param_key))
                .copied()
                .unwrap_or(0)
                .min(MAX_PARAMS_PER_NODE - 1);
            macro_bindings.push(MacroBindingSpec {
                macro_index: macro_idx,
                target_node_idx,
                target_param_idx,
                min_val: sanitize_f32(binding.min_value),
                max_val: sanitize_f32(binding.max_value),
                curve: map_core_macro_curve(binding.curve),
            });
        }
    }

    let mut segments = Vec::with_capacity(plan.stages.len());
    for stage in &plan.stages {
        match stage {
            ExecutionStage::AcyclicBlock { modules } => {
                let node_indices: Vec<usize> = modules
                    .iter()
                    .filter_map(|id| module_to_idx.get(id).copied())
                    .collect();
                if !node_indices.is_empty() {
                    segments.push(ExecutionSegment {
                        kind: ExecutionSegmentKind::AcyclicDag,
                        node_indices,
                    });
                }
            }
            ExecutionStage::FeedbackSingleSample { modules, .. } => {
                let node_indices: Vec<usize> = modules
                    .iter()
                    .filter_map(|id| module_to_idx.get(id).copied())
                    .collect();
                if !node_indices.is_empty() {
                    segments.push(ExecutionSegment {
                        kind: ExecutionSegmentKind::FeedbackDomain,
                        node_indices,
                    });
                }
            }
        }
    }

    CompiledPlanLayout {
        sample_rate_hz: if sample_rate_hz.is_finite() && sample_rate_hz >= 1.0 {
            sample_rate_hz
        } else {
            48_000.0
        },
        nodes,
        edges,
        macro_bindings,
        segments,
        master_limiter: SoftLimiterConfig::default(),
        feedback_limiter: SoftLimiterConfig::default(),
        macro_smoothing_tau_ms: 8.0,
        telemetry_ports,
    }
}
