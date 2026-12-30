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
        let mut target_count = 0usize;
        for desc in target_descriptors {
            validate_target_range(desc.param_min, desc.param_max, desc.param_log_scale)?;
            let base_norm = validate_range("base_norm", desc.base_norm, 0.0, 1.0)?;
            let smooth_ms =
                validate_range("smooth_ms", desc.smooth_ms, MIN_SMOOTH_MS, MAX_SMOOTH_MS)?;
            let use_smoother = smooth_ms > 0.0;
            let mut state = CompiledModTargetState {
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
                last_physical_value: 0.0,
                min_swing_norm: base_norm,
                max_swing_norm: base_norm,
            };
            state.last_physical_value = state.norm_to_physical(base_norm);
            targets[target_count] = state;
            target_count += 1;
        }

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
        for target in self.targets.iter_mut().take(tgt_count) {
            target.reset();
        }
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
        for target in self.targets.iter_mut().take(tgt_count) {
            if target.active && target.node_idx == node_idx && target.param_hash == param_hash {
                target.base_norm = clamped;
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

        let route_count = usize::from(self.route_count);
        let tgt_count = usize::from(self.target_count);
        for tgt_idx in 0..tgt_count {
            let target = &mut self.targets[tgt_idx];
            if !target.active {
                continue;
            }
            let effective_base = self
                .macros
                .evaluate_target_override(target.node_idx, target.param_hash)
                .unwrap_or(target.base_norm);
            let mut delta = 0.0;
            let mut min_delta = 0.0;
            let mut max_delta = 0.0;

            for route_idx in 0..route_count {
                let route = &self.routes[route_idx];
                if !route.active
                    || route.target_node_idx != target.node_idx
                    || route.target_param_hash != target.param_hash
                {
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
