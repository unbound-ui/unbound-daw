use crate::simd_kernels::{DEFAULT_MOD_CONTROL_INTERVAL, ResolvedModRoute, ResolvedModTarget};
use crate::smoother::ParamSmoother;

use super::error::{ModMatrixRtError, validate_range};
use super::macros::CompiledTrackMacroBank;
use super::sources::CompiledModSourceRuntime;
use super::telemetry::{ModTargetTelemetrySlot, ModTelemetryProducer, ModTelemetrySnapshot};
use super::types::{
    DEFAULT_TARGET_SMOOTH_MS, MAX_BPM, MAX_MOD_DEPTH, MAX_SAMPLE_RATE_HZ, MAX_SMOOTH_MS,
    MAX_TRACK_MOD_ROUTES, MAX_TRACK_MOD_SOURCES, MIN_BPM, MIN_MOD_DEPTH, MIN_SAMPLE_RATE_HZ,
    MIN_SMOOTH_MS, MOD_TELEMETRY_SLOTS, ModCurveKind, ModPolarity, ModRouteConfig, ModScope,
    ModSourceConfig, ModTargetDescriptor, MpeInputFrame, NO_VIA_SOURCE, TRACK_MACRO_SLOT_COUNT,
    sanitize_bipolar, sanitize_range, sanitize_unit,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledModRoute {
    pub active: bool,
    pub source_idx: u8,
    pub via_source_idx: u8,
    pub target_node_idx: u8,
    pub target_param_hash: u64,
    pub param_min: f64,
    pub param_max: f64,
    pub param_log_scale: bool,
    pub depth: f64,
    pub polarity: ModPolarity,
    pub curve: ModCurveKind,
    pub scope: ModScope,
}

impl CompiledModRoute {
    pub const fn inactive() -> Self {
        Self {
            active: false,
            source_idx: 0,
            via_source_idx: NO_VIA_SOURCE,
            target_node_idx: 0,
            target_param_hash: 0,
            param_min: 0.0,
            param_max: 1.0,
            param_log_scale: false,
            depth: 0.0,
            polarity: ModPolarity::Unipolar,
            curve: ModCurveKind::Linear,
            scope: ModScope::TrackControlRate,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CompiledModTargetState {
    pub active: bool,
    pub node_idx: u8,
    pub param_hash: u64,
    pub initial_base_norm: f64,
    pub base_norm: f64,
    pub param_min: f64,
    pub param_max: f64,
    pub param_log_scale: bool,
    pub use_smoother: bool,
    pub smoother: ParamSmoother,
    pub last_effective_base_norm: f64,
    pub last_modulated_norm: f64,
    pub last_physical_value: f64,
    pub min_swing_norm: f64,
    pub max_swing_norm: f64,
}

impl CompiledModTargetState {
    pub fn inactive(sample_rate_hz: f64) -> Self {
        Self {
            active: false,
            node_idx: 0,
            param_hash: 0,
            initial_base_norm: 0.0,
            base_norm: 0.0,
            param_min: 0.0,
            param_max: 1.0,
            param_log_scale: false,
            use_smoother: true,
            smoother: ParamSmoother::new(0.0, DEFAULT_TARGET_SMOOTH_MS, sample_rate_hz),
            last_effective_base_norm: 0.0,
            last_modulated_norm: 0.0,
            last_physical_value: 0.0,
            min_swing_norm: 0.0,
            max_swing_norm: 0.0,
        }
    }

    #[inline]
    pub fn norm_to_physical(&self, norm: f64) -> f64 {
        let clamped = sanitize_unit(norm);
        let raw = if self.param_log_scale {
            self.param_min * (self.param_max / self.param_min).powf(clamped)
        } else {
            self.param_min + (self.param_max - self.param_min) * clamped
        };
        sanitize_range(raw, self.param_min, self.param_max)
    }

    pub fn reset(&mut self) {
        self.base_norm = self.initial_base_norm;
        self.smoother.reset(self.initial_base_norm);
        self.last_effective_base_norm = self.initial_base_norm;
        self.last_modulated_norm = self.initial_base_norm;
        self.last_physical_value = self.norm_to_physical(self.initial_base_norm);
        self.min_swing_norm = self.initial_base_norm;
        self.max_swing_norm = self.initial_base_norm;
    }
}

#[derive(Debug, Clone)]
pub struct CompiledTrackModMatrix {
    pub sample_rate_hz: f64,
    pub bpm: f64,
    pub source_count: u8,
    pub route_count: u8,
    pub target_count: u8,
    pub sources: [CompiledModSourceRuntime; MAX_TRACK_MOD_SOURCES],
    pub routes: [CompiledModRoute; MAX_TRACK_MOD_ROUTES],
    pub targets: [CompiledModTargetState; MOD_TELEMETRY_SLOTS],
    pub source_values: [f64; MAX_TRACK_MOD_SOURCES],
    pub macros: CompiledTrackMacroBank,
    telemetry_sequence: u64,
    resolved_route_count: u8,
    resolved_routes: [ResolvedModRoute; MAX_TRACK_MOD_ROUTES],
    resolved_targets: [ResolvedModTarget; MOD_TELEMETRY_SLOTS],
    delta_acc: [f64; MOD_TELEMETRY_SLOTS],
    min_delta_acc: [f64; MOD_TELEMETRY_SLOTS],
    max_delta_acc: [f64; MOD_TELEMETRY_SLOTS],
    control_interval: usize,
    control_countdown: usize,
    has_macro_bindings: bool,
}

impl CompiledTrackModMatrix {
    pub fn compile(
        sample_rate_hz: f64,
        bpm: f64,
        source_configs: &[ModSourceConfig],
        route_configs: &[ModRouteConfig],
        target_descriptors: &[ModTargetDescriptor],
        macros: CompiledTrackMacroBank,
    ) -> Result<Self, ModMatrixRtError> {
        let sample_rate_hz = validate_range(
            "sample_rate_hz",
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
        )?;
        let bpm = validate_range("bpm", bpm, MIN_BPM, MAX_BPM)?;

        if source_configs.len() > MAX_TRACK_MOD_SOURCES {
            return Err(ModMatrixRtError::TooManySources {
                count: source_configs.len(),
                max: MAX_TRACK_MOD_SOURCES,
            });
        }
        if route_configs.len() > MAX_TRACK_MOD_ROUTES {
            return Err(ModMatrixRtError::TooManyRoutes {
                count: route_configs.len(),
                max: MAX_TRACK_MOD_ROUTES,
            });
        }
        if target_descriptors.len() > MOD_TELEMETRY_SLOTS {
            return Err(ModMatrixRtError::TooManyTargets {
                count: target_descriptors.len(),
                max: MOD_TELEMETRY_SLOTS,
            });
        }

        let mut sources = [CompiledModSourceRuntime::Inactive; MAX_TRACK_MOD_SOURCES];
        for (idx, cfg) in source_configs.iter().enumerate() {
            sources[idx] = CompiledModSourceRuntime::compile(cfg, sample_rate_hz)?;
        }

        let mut routes = [CompiledModRoute::inactive(); MAX_TRACK_MOD_ROUTES];
        let mut active_route_count = 0usize;
        for (idx, cfg) in route_configs.iter().enumerate() {
            if usize::from(cfg.source_idx) >= source_configs.len() {
                return Err(ModMatrixRtError::InvalidSourceIndex {
                    route_idx: idx,
                    source_idx: cfg.source_idx,
                    source_count: source_configs.len(),
                });
            }
            let via_idx = match cfg.via_source_idx {
                Some(via) => {
                    if usize::from(via) >= source_configs.len() {
                        return Err(ModMatrixRtError::InvalidViaSourceIndex {
                            route_idx: idx,
                            via_source_idx: via,
                            source_count: source_configs.len(),
                        });
                    }
                    via
                }
                None => NO_VIA_SOURCE,
            };
            validate_target_range(cfg.param_min, cfg.param_max, cfg.param_log_scale)?;
            let depth = validate_range("depth", cfg.depth, MIN_MOD_DEPTH, MAX_MOD_DEPTH)?;
            if cfg.enabled {
                routes[active_route_count] = CompiledModRoute {
                    active: true,
                    source_idx: cfg.source_idx,
                    via_source_idx: via_idx,
                    target_node_idx: cfg.target_node_idx,
                    target_param_hash: cfg.target_param_hash,
                    param_min: cfg.param_min,
                    param_max: cfg.param_max,
                    param_log_scale: cfg.param_log_scale,
                    depth,
                    polarity: cfg.polarity,
                    curve: cfg.curve,
                    scope: cfg.scope,
                };
                active_route_count += 1;
            }
        }

        let mut targets = [CompiledModTargetState::inactive(sample_rate_hz); MOD_TELEMETRY_SLOTS];
        let mut resolved_targets =
            [ResolvedModTarget::inactive(sample_rate_hz); MOD_TELEMETRY_SLOTS];
        let mut target_count = 0usize;
        for desc in target_descriptors {
            validate_target_range(desc.param_min, desc.param_max, desc.param_log_scale)?;
            let base_norm = validate_range("base_norm", desc.base_norm, 0.0, 1.0)?;
            let smooth_ms =
                validate_range("smooth_ms", desc.smooth_ms, MIN_SMOOTH_MS, MAX_SMOOTH_MS)?;
            let use_smoother = smooth_ms > 0.0;
            let param_span = desc.param_max - desc.param_min;
            let log_ratio = if desc.param_log_scale {
                (desc.param_max / desc.param_min).ln()
            } else {
                0.0
            };
            let mut resolved = ResolvedModTarget {
                active: true,
                node_idx: desc.node_idx,
                param_hash: desc.param_hash,
                base_norm,
                param_min: desc.param_min,
                param_max: desc.param_max,
                param_span,
                log_ratio,
                param_log_scale: desc.param_log_scale,
                use_smoother,
                smoother: ParamSmoother::new(base_norm, smooth_ms.max(0.1), sample_rate_hz),
                anchor_norm: base_norm,
                anchor_physical: 0.0,
                last_modulated_norm: base_norm,
                last_physical_value: 0.0,
                min_swing_norm: base_norm,
                max_swing_norm: base_norm,
            };
            let init_phys = resolved.map_exact(base_norm);
            resolved.anchor_physical = init_phys;
            resolved.last_physical_value = init_phys;
            resolved_targets[target_count] = resolved;

            let state = CompiledModTargetState {
                active: true,
                node_idx: desc.node_idx,
                param_hash: desc.param_hash,
                initial_base_norm: base_norm,
                base_norm,
                param_min: desc.param_min,
                param_max: desc.param_max,
                param_log_scale: desc.param_log_scale,
                use_smoother,
                smoother: ParamSmoother::new(base_norm, smooth_ms.max(0.1), sample_rate_hz),
                last_effective_base_norm: base_norm,
                last_modulated_norm: base_norm,
                last_physical_value: init_phys,
                min_swing_norm: base_norm,
                max_swing_norm: base_norm,
            };
            targets[target_count] = state;
            target_count += 1;
        }

        let mut resolved_routes = [ResolvedModRoute::inactive(); MAX_TRACK_MOD_ROUTES];
        let mut resolved_route_count = 0usize;
        for route in routes.iter().take(active_route_count) {
            for (tgt_idx, target) in targets.iter().enumerate().take(target_count) {
                if target.active
                    && route.target_node_idx == target.node_idx
                    && route.target_param_hash == target.param_hash
                {
                    if resolved_route_count < MAX_TRACK_MOD_ROUTES {
                        resolved_routes[resolved_route_count] = ResolvedModRoute {
                            active: true,
                            source_idx: route.source_idx,
                            via_source_idx: route.via_source_idx,
                            target_idx: tgt_idx as u8,
                            depth: route.depth,
                            polarity: route.polarity,
                            curve: route.curve,
                        };
                        resolved_route_count += 1;
                    }
                    break;
                }
            }
        }

        let has_macro_bindings = macros.slots.iter().any(|slot| slot.binding_count > 0);

        Ok(Self {
            sample_rate_hz,
            bpm,
            source_count: source_configs.len() as u8,
            route_count: active_route_count as u8,
            target_count: target_count as u8,
            sources,
            routes,
            targets,
            source_values: [0.0; MAX_TRACK_MOD_SOURCES],
            macros,
            telemetry_sequence: 0,
            resolved_route_count: resolved_route_count as u8,
            resolved_routes,
            resolved_targets,
            delta_acc: [0.0; MOD_TELEMETRY_SLOTS],
            min_delta_acc: [0.0; MOD_TELEMETRY_SLOTS],
            max_delta_acc: [0.0; MOD_TELEMETRY_SLOTS],
            control_interval: DEFAULT_MOD_CONTROL_INTERVAL,
            control_countdown: 0,
            has_macro_bindings,
        })
    }

    pub fn reset(&mut self) {
        self.macros.reset();
        let src_count = usize::from(self.source_count);
        for idx in 0..src_count {
            self.sources[idx].reset();
            self.source_values[idx] = 0.0;
        }
        let tgt_count = usize::from(self.target_count);
        for idx in 0..tgt_count {
            self.targets[idx].reset();
            let base_norm = self.targets[idx].initial_base_norm;
            let resolved = &mut self.resolved_targets[idx];
            resolved.base_norm = base_norm;
            resolved.smoother.reset(base_norm);
            let init_phys = resolved.map_exact(base_norm);
            resolved.anchor_norm = base_norm;
            resolved.anchor_physical = init_phys;
            resolved.last_modulated_norm = base_norm;
            resolved.last_physical_value = init_phys;
            resolved.min_swing_norm = base_norm;
            resolved.max_swing_norm = base_norm;
        }
        self.delta_acc.fill(0.0);
        self.min_delta_acc.fill(0.0);
        self.max_delta_acc.fill(0.0);
        self.control_countdown = 0;
        self.telemetry_sequence = 0;
    }

    #[inline]
    pub fn retrigger_sources(&mut self, abs_frame: u64) {
        let src_count = usize::from(self.source_count);
        for source in self.sources.iter_mut().take(src_count) {
            source.retrigger_at(abs_frame);
        }
    }

    #[inline]
    pub fn set_bpm(&mut self, bpm: f64) -> bool {
        if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
            return false;
        }
        self.bpm = bpm;
        true
    }

    #[inline]
    pub fn set_macro_norm(&mut self, slot_index: usize, value_norm: f64) -> bool {
        self.macros.set_macro_norm(slot_index, value_norm)
    }

    #[inline]
    pub fn set_target_base_norm(&mut self, node_idx: u8, param_hash: u64, base_norm: f64) -> bool {
        if !base_norm.is_finite() {
            return false;
        }
        let clamped = sanitize_unit(base_norm);
        let tgt_count = usize::from(self.target_count);
        for idx in 0..tgt_count {
            let target = &mut self.targets[idx];
            if target.active && target.node_idx == node_idx && target.param_hash == param_hash {
                target.base_norm = clamped;
                self.resolved_targets[idx].base_norm = clamped;
                return true;
            }
        }
        false
    }

    #[inline]
    pub fn target_index(&self, node_idx: u8, param_hash: u64) -> Option<usize> {
        let tgt_count = usize::from(self.target_count);
        for (idx, target) in self.targets.iter().enumerate().take(tgt_count) {
            if target.active && target.node_idx == node_idx && target.param_hash == param_hash {
                return Some(idx);
            }
        }
        None
    }

    #[inline]
    pub fn target_physical_value(&self, node_idx: u8, param_hash: u64) -> Option<f64> {
        self.target_index(node_idx, param_hash)
            .map(|idx| self.targets[idx].last_physical_value)
    }

    #[inline]
    pub fn target_modulated_norm(&self, node_idx: u8, param_hash: u64) -> Option<f64> {
        self.target_index(node_idx, param_hash)
            .map(|idx| self.targets[idx].last_modulated_norm)
    }

    #[inline]
    pub fn process_sample(&mut self, abs_frame: u64, sidechain_sample: f64, mpe: &MpeInputFrame) {
        self.macros.step_sample();

        let src_count = usize::from(self.source_count);
        for idx in 0..src_count {
            let val = self.sources[idx].step_sample(
                abs_frame,
                self.sample_rate_hz,
                self.bpm,
                sidechain_sample,
                mpe,
                &self.macros.values,
            );
            self.source_values[idx] = sanitize_bipolar(val);
        }

        self.evaluate_routes_and_targets();
    }

    #[inline]
    fn evaluate_routes_and_targets(&mut self) {
        let tgt_count = usize::from(self.target_count);
        if tgt_count == 0 {
            return;
        }

        self.delta_acc[..tgt_count].fill(0.0);
        self.min_delta_acc[..tgt_count].fill(0.0);
        self.max_delta_acc[..tgt_count].fill(0.0);

        let route_count = usize::from(self.resolved_route_count);
        for route_idx in 0..route_count {
            let route = self.resolved_routes[route_idx];
            if !route.active {
                continue;
            }
            let raw_src = self.source_values[usize::from(route.source_idx)];
            let aligned_src = match route.polarity {
                ModPolarity::Unipolar => sanitize_unit(raw_src),
                ModPolarity::Bipolar => sanitize_bipolar(raw_src),
            };
            let curved = route.curve.apply(aligned_src, route.polarity);
            let via_scale = if route.via_source_idx != NO_VIA_SOURCE {
                sanitize_bipolar(self.source_values[usize::from(route.via_source_idx)])
            } else {
                1.0
            };
            let scaled_depth = via_scale * route.depth;
            let route_delta = curved * scaled_depth;
            let tgt = usize::from(route.target_idx);
            if route_delta.is_finite() {
                self.delta_acc[tgt] += route_delta;
            }
            match route.polarity {
                ModPolarity::Unipolar => {
                    if scaled_depth >= 0.0 {
                        self.max_delta_acc[tgt] += scaled_depth;
                    } else {
                        self.min_delta_acc[tgt] += scaled_depth;
                    }
                }
                ModPolarity::Bipolar => {
                    let swing = scaled_depth.abs();
                    self.min_delta_acc[tgt] -= swing;
                    self.max_delta_acc[tgt] += swing;
                }
            }
        }

        let refresh_anchor = self.control_countdown == 0;
        if refresh_anchor {
            self.control_countdown = self.control_interval - 1;
        } else {
            self.control_countdown -= 1;
        }

        for tgt_idx in 0..tgt_count {
            let target = &mut self.targets[tgt_idx];
            if !target.active {
                continue;
            }
            let effective_base = if self.has_macro_bindings {
                self.macros
                    .evaluate_target_override(target.node_idx, target.param_hash)
                    .unwrap_or(target.base_norm)
            } else {
                target.base_norm
            };
            let unsmoothed_norm = sanitize_unit(effective_base + self.delta_acc[tgt_idx]);
            let modulated_norm = if target.use_smoother {
                target.smoother.set_target(unsmoothed_norm);
                sanitize_unit(target.smoother.next())
            } else {
                unsmoothed_norm
            };
            let resolved = &mut self.resolved_targets[tgt_idx];
            let physical_value =
                map_resolved_target_physical(resolved, modulated_norm, refresh_anchor);
            let min_swing = sanitize_unit(effective_base + self.min_delta_acc[tgt_idx]);
            let max_swing = sanitize_unit(effective_base + self.max_delta_acc[tgt_idx]);

            target.last_effective_base_norm = effective_base;
            target.last_modulated_norm = modulated_norm;
            target.last_physical_value = physical_value;
            target.min_swing_norm = min_swing;
            target.max_swing_norm = max_swing;

            resolved.last_modulated_norm = modulated_norm;
            resolved.last_physical_value = physical_value;
            resolved.min_swing_norm = min_swing;
            resolved.max_swing_norm = max_swing;
        }
    }

    pub fn process_block_into(
        &mut self,
        start_frame: u64,
        sidechain_samples: &[f64],
        mpe: &MpeInputFrame,
        target_idx: usize,
        out_physical: &mut [f64],
    ) -> usize {
        let frames = sidechain_samples.len().min(out_physical.len());
        let valid_target = target_idx < usize::from(self.target_count);
        for offset in 0..frames {
            self.process_sample(
                start_frame.saturating_add(offset as u64),
                sidechain_samples[offset],
                mpe,
            );
            if valid_target {
                out_physical[offset] = self.targets[target_idx].last_physical_value;
            }
        }
        frames
    }

    pub fn process_block_with_telemetry(
        &mut self,
        start_frame: u64,
        sidechain_samples: &[f64],
        mpe: &MpeInputFrame,
        producer: &mut ModTelemetryProducer,
    ) {
        for (offset, &sc) in sidechain_samples.iter().enumerate() {
            self.process_sample(start_frame.saturating_add(offset as u64), sc, mpe);
        }
        let end_frame = start_frame.saturating_add(sidechain_samples.len() as u64);
        self.publish_telemetry(end_frame, producer);
    }

    #[inline]
    pub fn snapshot_telemetry(&mut self, sample_frame: u64) -> ModTelemetrySnapshot {
        self.telemetry_sequence = self.telemetry_sequence.wrapping_add(1);
        let mut snap = ModTelemetrySnapshot::zeroed();
        snap.sequence = self.telemetry_sequence;
        snap.sample_frame = sample_frame;
        snap.source_count = self.source_count;
        snap.target_count = self.target_count;
        let src_count = usize::from(self.source_count);
        for idx in 0..src_count {
            snap.source_values[idx] = self.source_values[idx] as f32;
        }
        for idx in 0..TRACK_MACRO_SLOT_COUNT {
            snap.macro_values[idx] = self.macros.values[idx] as f32;
        }
        let tgt_count = usize::from(self.target_count);
        for idx in 0..tgt_count {
            let t = &self.targets[idx];
            snap.targets[idx] = ModTargetTelemetrySlot {
                target_node_idx: t.node_idx,
                target_param_hash: t.param_hash,
                base_norm: t.last_effective_base_norm as f32,
                modulated_norm: t.last_modulated_norm as f32,
                min_swing_norm: t.min_swing_norm as f32,
                max_swing_norm: t.max_swing_norm as f32,
                active: t.active,
            };
        }
        snap
    }

    #[inline]
    pub fn publish_telemetry(&mut self, sample_frame: u64, producer: &mut ModTelemetryProducer) {
        let snap = self.snapshot_telemetry(sample_frame);
        producer.publish(&snap);
    }
}

#[inline]
fn map_resolved_target_physical(
    target: &mut ResolvedModTarget,
    norm: f64,
    refresh_anchor: bool,
) -> f64 {
    let clamped = sanitize_unit(norm);
    if !target.param_log_scale {
        return sanitize_range(
            target.param_min + target.param_span * clamped,
            target.param_min,
            target.param_max,
        );
    }
    if refresh_anchor {
        let phys = target.map_exact(clamped);
        target.anchor_norm = clamped;
        target.anchor_physical = phys;
        return phys;
    }
    let u = (clamped - target.anchor_norm) * target.log_ratio;
    if u.abs() > 0.2 {
        let phys = target.map_exact(clamped);
        target.anchor_norm = clamped;
        target.anchor_physical = phys;
        return phys;
    }
    let poly = 1.0 + u * (1.0 + u * (0.5 + u * (1.0 / 6.0 + u * (1.0 / 24.0 + u * (1.0 / 120.0)))));
    sanitize_range(
        target.anchor_physical * poly,
        target.param_min,
        target.param_max,
    )
}

fn validate_target_range(
    param_min: f64,
    param_max: f64,
    param_log_scale: bool,
) -> Result<(), ModMatrixRtError> {
    if !param_min.is_finite() || !param_max.is_finite() || param_min >= param_max {
        return Err(ModMatrixRtError::InvalidTargetRange {
            param_min,
            param_max,
            param_log_scale,
        });
    }
    if param_log_scale && param_min <= 0.0 {
        return Err(ModMatrixRtError::InvalidTargetRange {
            param_min,
            param_max,
            param_log_scale,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::f64::consts::TAU;

    use assert_no_alloc::assert_no_alloc;

    use crate::mod_matrix_rt::macros::{TrackMacroBindingConfig, TrackMacroSlotConfig};
    use crate::mod_matrix_rt::types::MpeAxis;
    use crate::simd_kernels::RouteDrivenModEvaluator;

    use super::*;

    fn scalar_reference_step(
        source_values: &[f64; MAX_TRACK_MOD_SOURCES],
        routes: &[CompiledModRoute],
        targets: &mut [CompiledModTargetState],
    ) {
        for target in targets.iter_mut() {
            if !target.active {
                continue;
            }
            let effective_base = target.base_norm;
            let mut delta = 0.0;
            let mut min_delta = 0.0;
            let mut max_delta = 0.0;
            for route in routes {
                if !route.active
                    || route.target_node_idx != target.node_idx
                    || route.target_param_hash != target.param_hash
                {
                    continue;
                }
                let raw_src = source_values[usize::from(route.source_idx)];
                let aligned_src = match route.polarity {
                    ModPolarity::Unipolar => sanitize_unit(raw_src),
                    ModPolarity::Bipolar => sanitize_bipolar(raw_src),
                };
                let curved = route.curve.apply(aligned_src, route.polarity);
                let via_scale = if route.via_source_idx != NO_VIA_SOURCE {
                    sanitize_bipolar(source_values[usize::from(route.via_source_idx)])
                } else {
                    1.0
                };
                let route_delta = curved * via_scale * route.depth;
                if route_delta.is_finite() {
                    delta += route_delta;
                }
                let swing_amp = (via_scale * route.depth).abs();
                match route.polarity {
                    ModPolarity::Unipolar => {
                        let signed_end = via_scale * route.depth;
                        if signed_end >= 0.0 {
                            max_delta += signed_end;
                        } else {
                            min_delta += signed_end;
                        }
                    }
                    ModPolarity::Bipolar => {
                        min_delta -= swing_amp;
                        max_delta += swing_amp;
                    }
                }
            }
            let unsmoothed_norm = sanitize_unit(effective_base + delta);
            let modulated_norm = if target.use_smoother {
                target.smoother.set_target(unsmoothed_norm);
                sanitize_unit(target.smoother.next())
            } else {
                unsmoothed_norm
            };
            target.last_effective_base_norm = effective_base;
            target.last_modulated_norm = modulated_norm;
            target.last_physical_value = target.norm_to_physical(modulated_norm);
            target.min_swing_norm = sanitize_unit(effective_base + min_delta);
            target.max_swing_norm = sanitize_unit(effective_base + max_delta);
        }
    }

    #[test]
    fn simd_matrix_matches_scalar_reference_and_route_evaluator_within_1e_5()
    -> Result<(), ModMatrixRtError> {
        let sr = 48_000.0;
        let targets: Vec<ModTargetDescriptor> = (0..16_u64)
            .map(|i| ModTargetDescriptor {
                node_idx: (i % 4) as u8,
                param_hash: 100 + i,
                base_norm: 0.45,
                param_min: if i % 2 == 0 { 20.0 } else { 0.0 },
                param_max: if i % 2 == 0 { 20_000.0 } else { 1.0 },
                param_log_scale: i % 2 == 0,
                smooth_ms: if i % 3 == 0 { 0.0 } else { 5.0 },
            })
            .collect();

        let routes: Vec<ModRouteConfig> = (0..24)
            .map(|i| ModRouteConfig {
                source_idx: (i % 4) as u8,
                via_source_idx: if i % 3 == 0 {
                    Some(((i + 1) % 4) as u8)
                } else {
                    None
                },
                target_node_idx: ((i % 16) % 4) as u8,
                target_param_hash: 100 + (i % 16) as u64,
                param_min: if i % 2 == 0 { 20.0 } else { 0.0 },
                param_max: if i % 2 == 0 { 20_000.0 } else { 1.0 },
                param_log_scale: i % 2 == 0,
                depth: if i % 2 == 0 { 0.35 } else { -0.25 },
                polarity: if i % 2 == 0 {
                    ModPolarity::Bipolar
                } else {
                    ModPolarity::Unipolar
                },
                curve: match i % 4 {
                    0 => ModCurveKind::Linear,
                    1 => ModCurveKind::Exponential,
                    2 => ModCurveKind::Logarithmic,
                    _ => ModCurveKind::SCurve,
                },
                scope: ModScope::TrackControlRate,
                enabled: true,
            })
            .collect();

        let sources = vec![
            ModSourceConfig::Mpe {
                axis: MpeAxis::ModWheelCc1,
                curve: ModCurveKind::Linear,
                smooth_ms: 0.0,
            },
            ModSourceConfig::Mpe {
                axis: MpeAxis::PitchBend,
                curve: ModCurveKind::Linear,
                smooth_ms: 0.0,
            },
            ModSourceConfig::Mpe {
                axis: MpeAxis::ChannelPressure,
                curve: ModCurveKind::Linear,
                smooth_ms: 0.0,
            },
            ModSourceConfig::Mpe {
                axis: MpeAxis::SlideCc74,
                curve: ModCurveKind::Linear,
                smooth_ms: 0.0,
            },
        ];

        let empty_macros = CompiledTrackMacroBank::empty(sr)?;
        let mut matrix =
            CompiledTrackModMatrix::compile(sr, 120.0, &sources, &routes, &targets, empty_macros)?;
        let mut evaluator = RouteDrivenModEvaluator::compile(
            sr,
            sources.len(),
            &routes,
            &targets,
            DEFAULT_MOD_CONTROL_INTERVAL,
        )?;

        let mut scalar_targets = matrix.targets;
        let active_routes: Vec<CompiledModRoute> = matrix
            .routes
            .iter()
            .copied()
            .take(usize::from(matrix.route_count))
            .collect();

        let mut max_scalar_diff = 0.0_f64;
        let mut max_eval_diff = 0.0_f64;
        let mut max_swing_diff = 0.0_f64;
        for frame in 0..256_u64 {
            let t = frame as f64 / sr;
            let mpe = MpeInputFrame {
                channel_pressure: 0.5 + 0.4 * (TAU * 3.0 * t).sin(),
                poly_aftertouch: 0.0,
                slide_cc74: 0.5 + 0.45 * (TAU * 5.0 * t).cos(),
                pitch_bend: 0.8 * (TAU * 2.0 * t).sin(),
                velocity: 0.0,
                release_velocity: 0.0,
                key_track: 0.0,
                mod_wheel_cc1: 0.5 + 0.5 * (TAU * 1.5 * t).sin(),
            };
            assert_no_alloc(|| {
                matrix.process_sample(frame, 0.0, &mpe);
            });
            let src_vals = matrix.source_values;
            evaluator.evaluate_sample(&src_vals);
            scalar_reference_step(
                &src_vals,
                &active_routes,
                &mut scalar_targets[..targets.len()],
            );

            for idx in 0..targets.len() {
                let got_phys = matrix.targets[idx].last_physical_value;
                let scalar_phys = scalar_targets[idx].last_physical_value;
                let eval_phys = evaluator.target_physical_value(idx).unwrap_or(0.0);
                max_scalar_diff = max_scalar_diff.max((got_phys - scalar_phys).abs());
                max_eval_diff = max_eval_diff.max((got_phys - eval_phys).abs());
                max_swing_diff = max_swing_diff.max(
                    (matrix.targets[idx].min_swing_norm - scalar_targets[idx].min_swing_norm).abs(),
                );
                max_swing_diff = max_swing_diff.max(
                    (matrix.targets[idx].max_swing_norm - scalar_targets[idx].max_swing_norm).abs(),
                );
            }
        }
        assert!(
            max_scalar_diff < 1e-5,
            "max_scalar_diff={max_scalar_diff} exceeded 1e-5"
        );
        assert!(
            max_eval_diff <= 1e-12,
            "max_eval_diff={max_eval_diff} exceeded 1e-12"
        );
        assert!(
            max_swing_diff <= 1e-12,
            "max_swing_diff={max_swing_diff} exceeded 1e-12"
        );
        Ok(())
    }

    #[test]
    fn simd_matrix_handles_log_scale_step_jump_and_unaligned_blocks() -> Result<(), ModMatrixRtError>
    {
        let sr = 48_000.0;
        let sources = [ModSourceConfig::Mpe {
            axis: MpeAxis::ModWheelCc1,
            curve: ModCurveKind::Linear,
            smooth_ms: 0.0,
        }];
        let targets = [ModTargetDescriptor {
            node_idx: 0,
            param_hash: 777,
            base_norm: 0.1,
            param_min: 20.0,
            param_max: 20_000.0,
            param_log_scale: true,
            smooth_ms: 0.0,
        }];
        let routes = [ModRouteConfig {
            source_idx: 0,
            via_source_idx: None,
            target_node_idx: 0,
            target_param_hash: 777,
            param_min: 20.0,
            param_max: 20_000.0,
            param_log_scale: true,
            depth: 0.85,
            polarity: ModPolarity::Unipolar,
            curve: ModCurveKind::Linear,
            scope: ModScope::TrackControlRate,
            enabled: true,
        }];

        let empty_macros = CompiledTrackMacroBank::empty(sr)?;
        let mut matrix =
            CompiledTrackModMatrix::compile(sr, 120.0, &sources, &routes, &targets, empty_macros)?;

        let chunk_sizes = [1usize, 3, 7, 13, 31];
        let mut abs_frame = 0_u64;
        for (step_idx, &chunk_len) in chunk_sizes.iter().enumerate() {
            let mod_wheel = if step_idx % 2 == 0 { 0.0 } else { 1.0 };
            let mpe = MpeInputFrame {
                mod_wheel_cc1: mod_wheel,
                ..MpeInputFrame::zeroed()
            };
            let sidechain = vec![0.0; chunk_len];
            let mut out = vec![0.0; chunk_len];
            let processed = assert_no_alloc(|| {
                matrix.process_block_into(abs_frame, &sidechain, &mpe, 0, &mut out)
            });
            assert_eq!(processed, chunk_len);
            let expected = matrix.targets[0].norm_to_physical(0.1 + 0.85 * mod_wheel);
            for &sample_phys in &out {
                assert!(
                    (sample_phys - expected).abs() < 1e-5,
                    "log-scale jump mismatch: got={sample_phys}, expected={expected}"
                );
            }
            abs_frame += chunk_len as u64;
        }
        Ok(())
    }

    #[test]
    fn simd_matrix_boundary_empty_zero_len_and_oob_target() -> Result<(), ModMatrixRtError> {
        let sr = 48_000.0;
        let empty_macros = CompiledTrackMacroBank::empty(sr)?;
        let mut empty = CompiledTrackModMatrix::compile(sr, 120.0, &[], &[], &[], empty_macros)?;

        let mpe = MpeInputFrame::zeroed();
        assert_no_alloc(|| {
            empty.process_sample(0, 0.0, &mpe);
        });
        let mut empty_out = [];
        let processed_zero =
            assert_no_alloc(|| empty.process_block_into(0, &[], &mpe, 0, &mut empty_out));
        assert_eq!(processed_zero, 0);

        let mut sentinel = [42.0; 4];
        let processed_oob =
            assert_no_alloc(|| empty.process_block_into(0, &[0.0; 4], &mpe, 3, &mut sentinel));
        assert_eq!(processed_oob, 4);
        assert_eq!(sentinel, [42.0; 4]);

        let snap = empty.snapshot_telemetry(4);
        assert_eq!(snap.source_count, 0);
        assert_eq!(snap.target_count, 0);
        empty.reset();
        Ok(())
    }

    #[test]
    fn simd_matrix_macro_override_reset_and_nan_inf_resilience() -> Result<(), ModMatrixRtError> {
        let sr = 48_000.0;
        let sources = [ModSourceConfig::Mpe {
            axis: MpeAxis::ModWheelCc1,
            curve: ModCurveKind::Linear,
            smooth_ms: 0.0,
        }];
        let targets = [ModTargetDescriptor {
            node_idx: 1,
            param_hash: 9001,
            base_norm: 0.2,
            param_min: 50.0,
            param_max: 5_000.0,
            param_log_scale: true,
            smooth_ms: 0.0,
        }];
        let routes = [ModRouteConfig {
            source_idx: 0,
            via_source_idx: None,
            target_node_idx: 1,
            target_param_hash: 9001,
            param_min: 50.0,
            param_max: 5_000.0,
            param_log_scale: true,
            depth: 0.2,
            polarity: ModPolarity::Unipolar,
            curve: ModCurveKind::Linear,
            scope: ModScope::TrackControlRate,
            enabled: true,
        }];
        let macro_cfg = [TrackMacroSlotConfig {
            slot_index: 0,
            initial_value_norm: 0.5,
            smooth_ms: 0.0,
            bindings: vec![TrackMacroBindingConfig {
                node_idx: 1,
                param_hash: 9001,
                range_start_norm: 0.0,
                range_end_norm: 1.0,
                curve: ModCurveKind::Linear,
                enabled: true,
            }],
        }];
        let macros = CompiledTrackMacroBank::compile(&macro_cfg, sr)?;
        let mut matrix =
            CompiledTrackModMatrix::compile(sr, 120.0, &sources, &routes, &targets, macros)?;

        assert!(matrix.set_macro_norm(0, 0.7));
        let mpe = MpeInputFrame {
            mod_wheel_cc1: 0.5,
            ..MpeInputFrame::zeroed()
        };
        assert_no_alloc(|| {
            matrix.process_sample(0, 0.0, &mpe);
        });
        let expected_norm = 0.7 + 0.5 * 0.2;
        let expected_phys = matrix.targets[0].norm_to_physical(expected_norm);
        assert!((matrix.targets[0].last_effective_base_norm - 0.7).abs() < 1e-12);
        assert!((matrix.targets[0].last_modulated_norm - expected_norm).abs() < 1e-12);
        assert!((matrix.targets[0].last_physical_value - expected_phys).abs() < 1e-5);

        let hostile_mpe = MpeInputFrame {
            channel_pressure: f64::NAN,
            poly_aftertouch: f64::INFINITY,
            slide_cc74: f64::NEG_INFINITY,
            pitch_bend: f64::NAN,
            velocity: f64::INFINITY,
            release_velocity: f64::NEG_INFINITY,
            key_track: f64::NAN,
            mod_wheel_cc1: f64::NAN,
        };
        assert_no_alloc(|| {
            matrix.process_sample(1, f64::NAN, &hostile_mpe);
            matrix.process_sample(2, f64::INFINITY, &hostile_mpe);
        });
        let phys_after_nan = matrix.targets[0].last_physical_value;
        assert!(phys_after_nan.is_finite());
        assert!((50.0..=5_000.0).contains(&phys_after_nan));

        matrix.reset();
        let init_phys = matrix.targets[0].norm_to_physical(0.2);
        assert!((matrix.targets[0].base_norm - 0.2).abs() < 1e-12);
        assert!((matrix.targets[0].last_physical_value - init_phys).abs() < 1e-12);
        assert_eq!(matrix.control_countdown, 0);
        Ok(())
    }
}
