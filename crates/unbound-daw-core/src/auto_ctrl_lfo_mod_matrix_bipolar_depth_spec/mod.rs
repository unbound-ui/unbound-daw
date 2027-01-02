use core::f64::consts::TAU;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const EPSILON: f64 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Square,
}

impl LfoWaveform {
    pub fn sample_bipolar(self, normalized_phase: f64) -> Result<f64, MatrixError> {
        let phase = wrap_phase_unit(normalized_phase)?;
        let value = match self {
            Self::Sine => (phase * TAU).sin(),
            Self::Triangle => {
                if phase < 0.25 {
                    4.0 * phase
                } else if phase < 0.75 {
                    2.0 - 4.0 * phase
                } else {
                    4.0 * phase - 4.0
                }
            }
            Self::SawUp => 2.0 * phase - 1.0,
            Self::SawDown => 1.0 - 2.0 * phase,
            Self::Square => {
                if phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
        };
        if !value.is_finite() {
            return Err(MatrixError::InvalidSamplePhase {
                value: normalized_phase,
            });
        }
        Ok(value.clamp(-1.0, 1.0))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoSourceSpec {
    pub id: String,
    pub waveform: LfoWaveform,
    pub phase_offset_cycles: f64,
    pub enabled: bool,
}

impl LfoSourceSpec {
    pub fn new(id: impl Into<String>, waveform: LfoWaveform, phase_offset_cycles: f64) -> Self {
        Self {
            id: id.into(),
            waveform,
            phase_offset_cycles,
            enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), MatrixError> {
        if self.id.trim().is_empty() {
            return Err(MatrixError::EmptyId {
                field: "源标识".to_string(),
            });
        }
        if !self.phase_offset_cycles.is_finite()
            || self.phase_offset_cycles < 0.0
            || self.phase_offset_cycles >= 1.0
        {
            return Err(MatrixError::InvalidPhaseOffset {
                source_id: self.id.clone(),
                value: self.phase_offset_cycles,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetBounds {
    pub id: String,
    pub base_value: f64,
    pub min_value: f64,
    pub max_value: f64,
}

impl TargetBounds {
    pub fn new(id: impl Into<String>, base_value: f64, min_value: f64, max_value: f64) -> Self {
        Self {
            id: id.into(),
            base_value,
            min_value,
            max_value,
        }
    }

    pub fn span(&self) -> f64 {
        self.max_value - self.min_value
    }

    pub fn validate(&self) -> Result<(), MatrixError> {
        if self.id.trim().is_empty() {
            return Err(MatrixError::EmptyId {
                field: "目标标识".to_string(),
            });
        }
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.min_value >= self.max_value
        {
            return Err(MatrixError::InvalidTargetBounds {
                target_id: self.id.clone(),
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        if !self.base_value.is_finite()
            || self.base_value < self.min_value
            || self.base_value > self.max_value
        {
            return Err(MatrixError::BaseValueOutOfRange {
                target_id: self.id.clone(),
                base_value: self.base_value,
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        Ok(())
    }

    pub fn clamp_value(&self, raw_value: f64) -> (f64, bool, bool) {
        if raw_value < self.min_value {
            (self.min_value, true, false)
        } else if raw_value > self.max_value {
            (self.max_value, false, true)
        } else {
            (raw_value, false, false)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModulationRoute {
    pub route_id: String,
    pub source_id: String,
    pub target_id: String,
    pub bipolar_depth: f64,
    pub phase_shift_cycles: f64,
    pub enabled: bool,
}

impl ModulationRoute {
    pub fn new(
        route_id: impl Into<String>,
        source_id: impl Into<String>,
        target_id: impl Into<String>,
        bipolar_depth: f64,
        phase_shift_cycles: f64,
    ) -> Self {
        Self {
            route_id: route_id.into(),
            source_id: source_id.into(),
            target_id: target_id.into(),
            bipolar_depth,
            phase_shift_cycles,
            enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), MatrixError> {
        if self.route_id.trim().is_empty() {
            return Err(MatrixError::EmptyId {
                field: "路由标识".to_string(),
            });
        }
        if self.source_id.trim().is_empty() {
            return Err(MatrixError::EmptyId {
                field: "路由源标识".to_string(),
            });
        }
        if self.target_id.trim().is_empty() {
            return Err(MatrixError::EmptyId {
                field: "路由目标标识".to_string(),
            });
        }
        if !self.bipolar_depth.is_finite() || self.bipolar_depth < -1.0 || self.bipolar_depth > 1.0
        {
            return Err(MatrixError::InvalidDepth {
                route_id: self.route_id.clone(),
                value: self.bipolar_depth,
            });
        }
        if !self.phase_shift_cycles.is_finite()
            || self.phase_shift_cycles < -1.0
            || self.phase_shift_cycles > 1.0
        {
            return Err(MatrixError::InvalidRoutePhaseShift {
                route_id: self.route_id.clone(),
                value: self.phase_shift_cycles,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixConfig {
    pub sources: BTreeMap<String, LfoSourceSpec>,
    pub targets: BTreeMap<String, TargetBounds>,
    pub routes: Vec<ModulationRoute>,
    pub max_routes_per_target: usize,
    pub max_abs_sum_depth_per_target: f64,
}

impl MatrixConfig {
    pub fn new(max_routes_per_target: usize, max_abs_sum_depth_per_target: f64) -> Self {
        Self {
            sources: BTreeMap::new(),
            targets: BTreeMap::new(),
            routes: Vec::new(),
            max_routes_per_target,
            max_abs_sum_depth_per_target,
        }
    }

    pub fn add_source(&mut self, source: LfoSourceSpec) -> Result<(), MatrixError> {
        source.validate()?;
        if self.sources.contains_key(&source.id) {
            return Err(MatrixError::DuplicateSourceId {
                source_id: source.id,
            });
        }
        self.sources.insert(source.id.clone(), source);
        Ok(())
    }

    pub fn add_target(&mut self, target: TargetBounds) -> Result<(), MatrixError> {
        target.validate()?;
        if self.targets.contains_key(&target.id) {
            return Err(MatrixError::DuplicateTargetId {
                target_id: target.id,
            });
        }
        self.targets.insert(target.id.clone(), target);
        Ok(())
    }

    pub fn add_route(&mut self, route: ModulationRoute) -> Result<(), MatrixError> {
        route.validate()?;
        if self
            .routes
            .iter()
            .any(|item| item.route_id == route.route_id)
        {
            return Err(MatrixError::DuplicateRouteId {
                route_id: route.route_id,
            });
        }
        self.routes.push(route);
        Ok(())
    }

    pub fn validate(&self) -> Result<MatrixValidationReport, MatrixError> {
        if self.max_routes_per_target == 0 {
            return Err(MatrixError::InvalidConfigLimit {
                field: "单目标最大路由数".to_string(),
            });
        }
        if !self.max_abs_sum_depth_per_target.is_finite()
            || self.max_abs_sum_depth_per_target <= 0.0
        {
            return Err(MatrixError::InvalidConfigLimit {
                field: "单目标最大绝对深度和".to_string(),
            });
        }

        for (key, source) in &self.sources {
            source.validate()?;
            if key != &source.id {
                return Err(MatrixError::KeyMismatch {
                    map_key: key.clone(),
                    entity_id: source.id.clone(),
                });
            }
        }

        for (key, target) in &self.targets {
            target.validate()?;
            if key != &target.id {
                return Err(MatrixError::KeyMismatch {
                    map_key: key.clone(),
                    entity_id: target.id.clone(),
                });
            }
        }

        let mut seen_routes = BTreeSet::new();
        let mut route_counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut abs_depth_sums: BTreeMap<String, f64> = BTreeMap::new();
        let mut active_sources = BTreeSet::new();
        let mut active_targets = BTreeSet::new();
        let mut enabled_route_count = 0usize;
        let mut disabled_route_count = 0usize;

        for route in &self.routes {
            route.validate()?;
            if !seen_routes.insert(route.route_id.clone()) {
                return Err(MatrixError::DuplicateRouteId {
                    route_id: route.route_id.clone(),
                });
            }
            if !self.sources.contains_key(&route.source_id) {
                return Err(MatrixError::UnknownSource {
                    route_id: route.route_id.clone(),
                    source_id: route.source_id.clone(),
                });
            }
            if !self.targets.contains_key(&route.target_id) {
                return Err(MatrixError::UnknownTarget {
                    route_id: route.route_id.clone(),
                    target_id: route.target_id.clone(),
                });
            }

            if route.enabled {
                enabled_route_count += 1;
                active_sources.insert(route.source_id.clone());
                active_targets.insert(route.target_id.clone());
                let count_entry = route_counts.entry(route.target_id.clone()).or_insert(0);
                *count_entry += 1;
                if *count_entry > self.max_routes_per_target {
                    return Err(MatrixError::TargetRouteLimitExceeded {
                        target_id: route.target_id.clone(),
                        count: *count_entry,
                        limit: self.max_routes_per_target,
                    });
                }
                let depth_entry = abs_depth_sums.entry(route.target_id.clone()).or_insert(0.0);
                *depth_entry += route.bipolar_depth.abs();
                if *depth_entry > self.max_abs_sum_depth_per_target + EPSILON {
                    return Err(MatrixError::TargetDepthBudgetExceeded {
                        target_id: route.target_id.clone(),
                        total_abs_depth: *depth_entry,
                        limit: self.max_abs_sum_depth_per_target,
                    });
                }
            } else {
                disabled_route_count += 1;
            }
        }

        Ok(MatrixValidationReport {
            source_count: self.sources.len(),
            target_count: self.targets.len(),
            enabled_route_count,
            disabled_route_count,
            active_sources,
            active_targets,
            target_abs_depth_sums: abs_depth_sums,
        })
    }

    pub fn evaluate_target(
        &self,
        target_id: &str,
        global_phase_cycles: f64,
    ) -> Result<TargetEvaluation, MatrixError> {
        self.validate()?;
        let base_phase = wrap_phase_unit(global_phase_cycles)?;
        let Some(target) = self.targets.get(target_id) else {
            return Err(MatrixError::TargetNotFound {
                target_id: target_id.to_string(),
            });
        };
        self.evaluate_target_inner(target, base_phase)
    }

    pub fn evaluate_all(
        &self,
        global_phase_cycles: f64,
    ) -> Result<BTreeMap<String, TargetEvaluation>, MatrixError> {
        self.validate()?;
        let base_phase = wrap_phase_unit(global_phase_cycles)?;
        let mut results = BTreeMap::new();
        for (target_id, target) in &self.targets {
            let eval = self.evaluate_target_inner(target, base_phase)?;
            results.insert(target_id.clone(), eval);
        }
        Ok(results)
    }

    fn evaluate_target_inner(
        &self,
        target: &TargetBounds,
        base_phase: f64,
    ) -> Result<TargetEvaluation, MatrixError> {
        let mut raw_delta = 0.0;
        let mut active_route_count = 0usize;
        let mut effective_phase_map = BTreeMap::new();
        let half_span = target.span() * 0.5;

        for route in &self.routes {
            if !route.enabled || route.target_id != target.id {
                continue;
            }
            let Some(source) = self.sources.get(&route.source_id) else {
                return Err(MatrixError::UnknownSource {
                    route_id: route.route_id.clone(),
                    source_id: route.source_id.clone(),
                });
            };
            if !source.enabled {
                continue;
            }
            let eff_phase = wrap_phase_unit(
                base_phase + source.phase_offset_cycles + route.phase_shift_cycles,
            )?;
            let sample = source.waveform.sample_bipolar(eff_phase)?;
            let contribution = sample * route.bipolar_depth * half_span;
            if !contribution.is_finite() {
                return Err(MatrixError::NonFiniteEvaluation {
                    target_id: target.id.clone(),
                });
            }
            raw_delta += contribution;
            active_route_count += 1;
            effective_phase_map.insert(route.route_id.clone(), eff_phase);
        }

        let raw_value = target.base_value + raw_delta;
        if !raw_value.is_finite() {
            return Err(MatrixError::NonFiniteEvaluation {
                target_id: target.id.clone(),
            });
        }
        let (clamped_value, was_clamped_low, was_clamped_high) = target.clamp_value(raw_value);
        Ok(TargetEvaluation {
            target_id: target.id.clone(),
            base_value: target.base_value,
            raw_delta,
            raw_value,
            clamped_value,
            was_clamped_low,
            was_clamped_high,
            active_route_count,
            effective_phase_map,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetEvaluation {
    pub target_id: String,
    pub base_value: f64,
    pub raw_delta: f64,
    pub raw_value: f64,
    pub clamped_value: f64,
    pub was_clamped_low: bool,
    pub was_clamped_high: bool,
    pub active_route_count: usize,
    pub effective_phase_map: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixValidationReport {
    pub source_count: usize,
    pub target_count: usize,
    pub enabled_route_count: usize,
    pub disabled_route_count: usize,
    pub active_sources: BTreeSet<String>,
    pub active_targets: BTreeSet<String>,
    pub target_abs_depth_sums: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MatrixError {
    EmptyId {
        field: String,
    },
    DuplicateSourceId {
        source_id: String,
    },
    DuplicateTargetId {
        target_id: String,
    },
    DuplicateRouteId {
        route_id: String,
    },
    KeyMismatch {
        map_key: String,
        entity_id: String,
    },
    InvalidPhaseOffset {
        source_id: String,
        value: f64,
    },
    InvalidRoutePhaseShift {
        route_id: String,
        value: f64,
    },
    InvalidDepth {
        route_id: String,
        value: f64,
    },
    InvalidTargetBounds {
        target_id: String,
        min_value: f64,
        max_value: f64,
    },
    BaseValueOutOfRange {
        target_id: String,
        base_value: f64,
        min_value: f64,
        max_value: f64,
    },
    UnknownSource {
        route_id: String,
        source_id: String,
    },
    UnknownTarget {
        route_id: String,
        target_id: String,
    },
    TargetNotFound {
        target_id: String,
    },
    TargetRouteLimitExceeded {
        target_id: String,
        count: usize,
        limit: usize,
    },
    TargetDepthBudgetExceeded {
        target_id: String,
        total_abs_depth: f64,
        limit: f64,
    },
    InvalidConfigLimit {
        field: String,
    },
    NonFiniteEvaluation {
        target_id: String,
    },
    InvalidSamplePhase {
        value: f64,
    },
}

impl fmt::Display for MatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyId { field } => write!(f, "{field}不能为空"),
            Self::DuplicateSourceId { source_id } => {
                write!(f, "重复的低频振荡源标识：{source_id}")
            }
            Self::DuplicateTargetId { target_id } => {
                write!(f, "重复的调制目标标识：{target_id}")
            }
            Self::DuplicateRouteId { route_id } => {
                write!(f, "重复的调制路由标识：{route_id}")
            }
            Self::KeyMismatch { map_key, entity_id } => {
                write!(f, "映射键与实体标识不一致：键 {map_key}，标识 {entity_id}")
            }
            Self::InvalidPhaseOffset { source_id, value } => {
                write!(
                    f,
                    "源 {source_id} 相位偏移非法（需位于 [0.0, 1.0)）：{value}"
                )
            }
            Self::InvalidRoutePhaseShift { route_id, value } => {
                write!(
                    f,
                    "路由 {route_id} 相位偏移非法（需位于 [-1.0, 1.0]）：{value}"
                )
            }
            Self::InvalidDepth { route_id, value } => {
                write!(
                    f,
                    "路由 {route_id} 双极性深度非法（需位于 [-1.0, 1.0]）：{value}"
                )
            }
            Self::InvalidTargetBounds {
                target_id,
                min_value,
                max_value,
            } => {
                write!(
                    f,
                    "目标 {target_id} 边界非法：最小值 {min_value} 必须小于最大值 {max_value}"
                )
            }
            Self::BaseValueOutOfRange {
                target_id,
                base_value,
                min_value,
                max_value,
            } => {
                write!(
                    f,
                    "目标 {target_id} 基准值 {base_value} 超出边界 [{min_value}, {max_value}]"
                )
            }
            Self::UnknownSource {
                route_id,
                source_id,
            } => {
                write!(f, "路由 {route_id} 引用了不存在的调制源：{source_id}")
            }
            Self::UnknownTarget {
                route_id,
                target_id,
            } => {
                write!(f, "路由 {route_id} 引用了不存在的调制目标：{target_id}")
            }
            Self::TargetNotFound { target_id } => {
                write!(f, "未找到调制目标：{target_id}")
            }
            Self::TargetRouteLimitExceeded {
                target_id,
                count,
                limit,
            } => {
                write!(f, "目标 {target_id} 启用路由数量 {count} 超出上限 {limit}")
            }
            Self::TargetDepthBudgetExceeded {
                target_id,
                total_abs_depth,
                limit,
            } => {
                write!(
                    f,
                    "目标 {target_id} 绝对深度总和 {total_abs_depth} 超出预算 {limit}"
                )
            }
            Self::InvalidConfigLimit { field } => {
                write!(f, "矩阵配置约束 {field} 必须为有限正数")
            }
            Self::NonFiniteEvaluation { target_id } => {
                write!(f, "目标 {target_id} 调制求值结果非有限值")
            }
            Self::InvalidSamplePhase { value } => {
                write!(f, "采样相位必须为有限数值：{value}")
            }
        }
    }
}

impl std::error::Error for MatrixError {}

pub fn wrap_phase_unit(phase: f64) -> Result<f64, MatrixError> {
    if !phase.is_finite() {
        return Err(MatrixError::InvalidSamplePhase { value: phase });
    }
    let rem = phase.rem_euclid(1.0);
    if rem >= 1.0 { Ok(0.0) } else { Ok(rem) }
}

#[cfg(test)]
mod tests;
