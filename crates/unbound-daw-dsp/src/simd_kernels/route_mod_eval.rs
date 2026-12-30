use std::collections::BTreeMap;

use crate::mod_matrix_rt::{
    MAX_TRACK_MOD_ROUTES, MAX_TRACK_MOD_SOURCES, MOD_TELEMETRY_SLOTS, ModCurveKind,
    ModMatrixRtError, ModPolarity, ModRouteConfig, ModTargetDescriptor, NO_VIA_SOURCE,
    sanitize_bipolar, sanitize_range, sanitize_unit,
};
use crate::smoother::ParamSmoother;

pub const DEFAULT_MOD_CONTROL_INTERVAL: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedModRoute {
    pub active: bool,
    pub source_idx: u8,
    pub via_source_idx: u8,
    pub target_idx: u8,
    pub depth: f64,
    pub polarity: ModPolarity,
    pub curve: ModCurveKind,
}

impl ResolvedModRoute {
    pub const fn inactive() -> Self {
        Self {
            active: false,
            source_idx: 0,
            via_source_idx: NO_VIA_SOURCE,
            target_idx: 0,
            depth: 0.0,
            polarity: ModPolarity::Unipolar,
            curve: ModCurveKind::Linear,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ResolvedModTarget {
    pub active: bool,
    pub node_idx: u8,
    pub param_hash: u64,
    pub base_norm: f64,
    pub param_min: f64,
    pub param_max: f64,
    pub param_span: f64,
    pub log_ratio: f64,
    pub param_log_scale: bool,
    pub use_smoother: bool,
    pub smoother: ParamSmoother,
    pub anchor_norm: f64,
    pub anchor_physical: f64,
    pub last_modulated_norm: f64,
    pub last_physical_value: f64,
    pub min_swing_norm: f64,
    pub max_swing_norm: f64,
}

impl ResolvedModTarget {
    pub fn inactive(sample_rate_hz: f64) -> Self {
        Self {
            active: false,
            node_idx: 0,
            param_hash: 0,
            base_norm: 0.0,
            param_min: 0.0,
            param_max: 1.0,
            param_span: 1.0,
            log_ratio: 0.0,
            param_log_scale: false,
            use_smoother: false,
            smoother: ParamSmoother::new(0.0, 5.0, sample_rate_hz),
            anchor_norm: 0.0,
            anchor_physical: 0.0,
            last_modulated_norm: 0.0,
            last_physical_value: 0.0,
            min_swing_norm: 0.0,
            max_swing_norm: 0.0,
        }
    }

    #[inline]
    pub fn map_exact(&self, norm: f64) -> f64 {
        let clamped = sanitize_unit(norm);
        let raw = if self.param_log_scale {
            self.param_min * (self.param_max / self.param_min).powf(clamped)
        } else {
            self.param_min + self.param_span * clamped
        };
        sanitize_range(raw, self.param_min, self.param_max)
    }

    #[inline]
    fn refresh_anchor(&mut self, norm: f64) -> f64 {
        let clamped = sanitize_unit(norm);
        let phys = self.map_exact(clamped);
        self.anchor_norm = clamped;
        self.anchor_physical = phys;
        phys
    }

    #[inline]
    fn map_from_anchor(&mut self, norm: f64) -> f64 {
        let clamped = sanitize_unit(norm);
        if !self.param_log_scale {
            return sanitize_range(
                self.param_min + self.param_span * clamped,
                self.param_min,
                self.param_max,
            );
        }
        let u = (clamped - self.anchor_norm) * self.log_ratio;
        if u.abs() > 0.2 {
            return self.refresh_anchor(clamped);
        }
        let poly =
            1.0 + u * (1.0 + u * (0.5 + u * (1.0 / 6.0 + u * (1.0 / 24.0 + u * (1.0 / 120.0)))));
        sanitize_range(self.anchor_physical * poly, self.param_min, self.param_max)
    }
}

#[derive(Debug, Clone)]
pub struct RouteDrivenModEvaluator {
    control_interval: usize,
    control_countdown: usize,
    route_count: usize,
    target_count: usize,
    routes: [ResolvedModRoute; MAX_TRACK_MOD_ROUTES],
    targets: [ResolvedModTarget; MOD_TELEMETRY_SLOTS],
    delta_acc: [f64; MOD_TELEMETRY_SLOTS],
    min_delta_acc: [f64; MOD_TELEMETRY_SLOTS],
    max_delta_acc: [f64; MOD_TELEMETRY_SLOTS],
}

impl RouteDrivenModEvaluator {
    pub fn compile(
        sample_rate_hz: f64,
        source_count: usize,
        route_configs: &[ModRouteConfig],
        target_descriptors: &[ModTargetDescriptor],
        control_interval: usize,
    ) -> Result<Self, ModMatrixRtError> {
        if source_count > MAX_TRACK_MOD_SOURCES {
            return Err(ModMatrixRtError::TooManySources {
                count: source_count,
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

        let mut target_lookup: BTreeMap<(u8, u64), u8> = BTreeMap::new();
        let mut targets = [ResolvedModTarget::inactive(sample_rate_hz); MOD_TELEMETRY_SLOTS];
        for (idx, desc) in target_descriptors.iter().enumerate() {
            if !desc.param_min.is_finite()
                || !desc.param_max.is_finite()
                || desc.param_min >= desc.param_max
                || (desc.param_log_scale && desc.param_min <= 0.0)
            {
                return Err(ModMatrixRtError::InvalidTargetRange {
                    param_min: desc.param_min,
                    param_max: desc.param_max,
                    param_log_scale: desc.param_log_scale,
                });
            }
            let base_norm = sanitize_unit(desc.base_norm);
            let log_ratio = if desc.param_log_scale {
                (desc.param_max / desc.param_min).ln()
            } else {
                0.0
            };
            let mut state = ResolvedModTarget {
                active: true,
                node_idx: desc.node_idx,
                param_hash: desc.param_hash,
                base_norm,
                param_min: desc.param_min,
                param_max: desc.param_max,
                param_span: desc.param_max - desc.param_min,
                log_ratio,
                param_log_scale: desc.param_log_scale,
                use_smoother: desc.smooth_ms > 0.0,
                smoother: ParamSmoother::new(base_norm, desc.smooth_ms.max(0.1), sample_rate_hz),
                anchor_norm: base_norm,
                anchor_physical: 0.0,
                last_modulated_norm: base_norm,
                last_physical_value: 0.0,
                min_swing_norm: base_norm,
                max_swing_norm: base_norm,
            };
            let init_phys = state.refresh_anchor(base_norm);
            state.last_physical_value = init_phys;
            targets[idx] = state;
            target_lookup.insert((desc.node_idx, desc.param_hash), idx as u8);
        }

        let mut routes = [ResolvedModRoute::inactive(); MAX_TRACK_MOD_ROUTES];
        let mut active_routes = 0usize;
        for (idx, cfg) in route_configs.iter().enumerate() {
            if usize::from(cfg.source_idx) >= source_count {
                return Err(ModMatrixRtError::InvalidSourceIndex {
                    route_idx: idx,
                    source_idx: cfg.source_idx,
                    source_count,
                });
            }
            let via_idx = match cfg.via_source_idx {
                Some(via) => {
                    if usize::from(via) >= source_count {
                        return Err(ModMatrixRtError::InvalidViaSourceIndex {
                            route_idx: idx,
                            via_source_idx: via,
                            source_count,
                        });
                    }
                    via
                }
                None => NO_VIA_SOURCE,
            };
            if cfg.enabled
                && let Some(&target_idx) =
                    target_lookup.get(&(cfg.target_node_idx, cfg.target_param_hash))
            {
                routes[active_routes] = ResolvedModRoute {
                    active: true,
                    source_idx: cfg.source_idx,
                    via_source_idx: via_idx,
                    target_idx,
                    depth: cfg.depth.clamp(-1.0, 1.0),
                    polarity: cfg.polarity,
                    curve: cfg.curve,
                };
                active_routes += 1;
            }
        }

        Ok(Self {
            control_interval: control_interval.clamp(1, 16),
            control_countdown: 0,
            route_count: active_routes,
            target_count: target_descriptors.len(),
            routes,
            targets,
            delta_acc: [0.0; MOD_TELEMETRY_SLOTS],
            min_delta_acc: [0.0; MOD_TELEMETRY_SLOTS],
            max_delta_acc: [0.0; MOD_TELEMETRY_SLOTS],
        })
    }

    #[inline]
    pub const fn target_count(&self) -> usize {
        self.target_count
    }

    #[inline]
    pub const fn route_count(&self) -> usize {
        self.route_count
    }

    #[inline]
    pub fn target_physical_value(&self, target_idx: usize) -> Option<f64> {
        if target_idx < self.target_count {
            Some(self.targets[target_idx].last_physical_value)
        } else {
            None
        }
    }

    #[inline]
    pub fn evaluate_sample(&mut self, source_values: &[f64; MAX_TRACK_MOD_SOURCES]) {
        let tgt_count = self.target_count;
        self.delta_acc[..tgt_count].fill(0.0);
        self.min_delta_acc[..tgt_count].fill(0.0);
        self.max_delta_acc[..tgt_count].fill(0.0);

        for route_idx in 0..self.route_count {
            let route = self.routes[route_idx];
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
            let base = target.base_norm;
            let unsmoothed = sanitize_unit(base + self.delta_acc[tgt_idx]);
            let modulated = if target.use_smoother {
                target.smoother.set_target(unsmoothed);
                sanitize_unit(target.smoother.next())
            } else {
                unsmoothed
            };
            target.last_modulated_norm = modulated;
            target.last_physical_value = if refresh_anchor {
                target.refresh_anchor(modulated)
            } else {
                target.map_from_anchor(modulated)
            };
            target.min_swing_norm = sanitize_unit(base + self.min_delta_acc[tgt_idx]);
            target.max_swing_norm = sanitize_unit(base + self.max_delta_acc[tgt_idx]);
        }
    }

    pub fn evaluate_block(
        &mut self,
        source_frames: &[[f64; MAX_TRACK_MOD_SOURCES]],
        target_idx: usize,
        out_physical: &mut [f64],
    ) -> usize {
        let len = source_frames.len().min(out_physical.len());
        let valid = target_idx < self.target_count;
        for i in 0..len {
            self.evaluate_sample(&source_frames[i]);
            if valid {
                out_physical[i] = self.targets[target_idx].last_physical_value;
            }
        }
        len
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::TAU;

    use assert_no_alloc::assert_no_alloc;

    use crate::mod_matrix_rt::{
        CompiledTrackMacroBank, CompiledTrackModMatrix, ModScope, ModSourceConfig, MpeAxis,
        MpeInputFrame,
    };

    use super::*;

    #[test]
    fn route_driven_evaluator_matches_scalar_mod_matrix_within_1e_6() {
        let sr = 48_000.0;
        let targets: Vec<ModTargetDescriptor> = (0..16_u64)
            .map(|i| ModTargetDescriptor {
                node_idx: (i % 4) as u8,
                param_hash: 100 + i,
                base_norm: 0.45,
                param_min: if i % 2 == 0 { 20.0 } else { 0.0 },
                param_max: if i % 2 == 0 { 20_000.0 } else { 1.0 },
                param_log_scale: i % 2 == 0,
                smooth_ms: 5.0,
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

        let mut scalar = CompiledTrackModMatrix::compile(
            sr,
            120.0,
            &sources,
            &routes,
            &targets,
            CompiledTrackMacroBank::empty(sr).expect("valid empty macro bank"),
        )
        .expect("valid scalar matrix");

        let mut fast = RouteDrivenModEvaluator::compile(
            sr,
            sources.len(),
            &routes,
            &targets,
            DEFAULT_MOD_CONTROL_INTERVAL,
        )
        .expect("valid fast evaluator");

        let mut max_diff = 0.0_f64;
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
            scalar.process_sample(frame, 0.0, &mpe);

            let src_vals = scalar.source_values;
            assert_no_alloc(|| {
                fast.evaluate_sample(&src_vals);
            });

            for (tgt_idx, target) in scalar.targets.iter().enumerate().take(targets.len()) {
                let s_val = target.last_physical_value;
                let f_val = fast.target_physical_value(tgt_idx).unwrap_or(0.0);
                max_diff = max_diff.max((s_val - f_val).abs());
            }
        }
        assert!(max_diff <= 1e-6, "mod matrix max_diff={max_diff}");
    }
}
