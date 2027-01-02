use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginSlotId(pub u64);

impl fmt::Display for PluginSlotId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "插件槽#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParamKey {
    pub plugin: PluginSlotId,
    pub param_index: u32,
}

impl ParamKey {
    pub fn new(plugin_slot: u64, param_index: u32) -> Self {
        Self {
            plugin: PluginSlotId(plugin_slot),
            param_index,
        }
    }
}

impl fmt::Display for ParamKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.参数#{}", self.plugin, self.param_index)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModulationRouteId(pub u64);

impl fmt::Display for ModulationRouteId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "路由#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModulationPolarity {
    Unipolar,
    Bipolar,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModulationRoute {
    pub id: ModulationRouteId,
    pub source: ParamKey,
    pub target: ParamKey,
    pub depth_weight: f64,
    pub polarity: ModulationPolarity,
    pub enabled: bool,
}

impl ModulationRoute {
    pub fn new(
        id: u64,
        source: ParamKey,
        target: ParamKey,
        depth_weight: f64,
        polarity: ModulationPolarity,
    ) -> Self {
        Self {
            id: ModulationRouteId(id),
            source,
            target,
            depth_weight,
            polarity,
            enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), ModulationGuardError> {
        if !self.depth_weight.is_finite() {
            return Err(ModulationGuardError::InvalidRoute {
                route_id: self.id,
                reason: String::from("调制深度权重必须为有限浮点数"),
            });
        }
        if !(-1.0..=1.0).contains(&self.depth_weight) {
            return Err(ModulationGuardError::InvalidRoute {
                route_id: self.id,
                reason: format!("调制深度权重超出 [-1.0, 1.0] 范围: {}", self.depth_weight),
            });
        }
        if self.polarity == ModulationPolarity::Unipolar && self.depth_weight < 0.0 {
            return Err(ModulationGuardError::InvalidRoute {
                route_id: self.id,
                reason: format!("单极性调制深度权重不能为负数: {}", self.depth_weight),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModulationBudget {
    pub max_depth: usize,
    pub max_fan_out: usize,
    pub max_fan_in: usize,
    pub max_total_routes: usize,
    pub max_cycle_report_len: usize,
}

impl Default for ModulationBudget {
    fn default() -> Self {
        Self {
            max_depth: 16,
            max_fan_out: 32,
            max_fan_in: 16,
            max_total_routes: 4096,
            max_cycle_report_len: 64,
        }
    }
}

impl ModulationBudget {
    pub fn validate(&self) -> Result<(), ModulationGuardError> {
        if self.max_depth == 0 {
            return Err(ModulationGuardError::InvalidBudget {
                reason: String::from("最大调制深度预算必须大于 0"),
            });
        }
        if self.max_fan_out == 0 {
            return Err(ModulationGuardError::InvalidBudget {
                reason: String::from("最大扇出预算必须大于 0"),
            });
        }
        if self.max_fan_in == 0 {
            return Err(ModulationGuardError::InvalidBudget {
                reason: String::from("最大扇入预算必须大于 0"),
            });
        }
        if self.max_total_routes == 0 {
            return Err(ModulationGuardError::InvalidBudget {
                reason: String::from("最大总路由预算必须大于 0"),
            });
        }
        if self.max_cycle_report_len < 2 {
            return Err(ModulationGuardError::InvalidBudget {
                reason: String::from("环路报告长度上限至少为 2"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModulationGuardError {
    InvalidBudget {
        reason: String,
    },
    InvalidRoute {
        route_id: ModulationRouteId,
        reason: String,
    },
    DuplicateRouteId {
        route_id: ModulationRouteId,
    },
    SelfModulation {
        route_id: ModulationRouteId,
        param: ParamKey,
    },
    DuplicateEdge {
        route_id: ModulationRouteId,
        source: ParamKey,
        target: ParamKey,
    },
    TotalRoutesExceeded {
        current: usize,
        limit: usize,
    },
    FanOutExceeded {
        source: ParamKey,
        current: usize,
        limit: usize,
    },
    FanInExceeded {
        target: ParamKey,
        current: usize,
        limit: usize,
    },
    DepthBudgetExceeded {
        param: ParamKey,
        depth: usize,
        limit: usize,
    },
    CycleDetected {
        cycle: Vec<ParamKey>,
        route_ids: Vec<ModulationRouteId>,
    },
    RouteNotFound {
        route_id: ModulationRouteId,
    },
}

impl fmt::Display for ModulationGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBudget { reason } => write!(f, "调制预算配置无效：{reason}"),
            Self::InvalidRoute { route_id, reason } => {
                write!(f, "{route_id} 配置无效：{reason}")
            }
            Self::DuplicateRouteId { route_id } => {
                write!(f, "检测到重复的调制路由标识：{route_id}")
            }
            Self::SelfModulation { route_id, param } => {
                write!(f, "{route_id} 触发参数自调制环路拦截：{param}")
            }
            Self::DuplicateEdge {
                route_id,
                source,
                target,
            } => write!(f, "{route_id} 重复添加既有调制边：{source} -> {target}"),
            Self::TotalRoutesExceeded { current, limit } => {
                write!(f, "启用调制路由总数超出上限：当前 {current}，上限 {limit}")
            }
            Self::FanOutExceeded {
                source,
                current,
                limit,
            } => write!(
                f,
                "源参数 {source} 扇出超出上限：当前 {current}，上限 {limit}"
            ),
            Self::FanInExceeded {
                target,
                current,
                limit,
            } => write!(
                f,
                "目标参数 {target} 扇入超出上限：当前 {current}，上限 {limit}"
            ),
            Self::DepthBudgetExceeded {
                param,
                depth,
                limit,
            } => write!(
                f,
                "参数 {param} 调制链深度超出上限：当前 {depth}，上限 {limit}"
            ),
            Self::CycleDetected { cycle, route_ids } => {
                let nodes: Vec<String> = cycle.iter().map(ToString::to_string).collect();
                let ids: Vec<String> = route_ids.iter().map(ToString::to_string).collect();
                write!(
                    f,
                    "检测到跨插件参数调制环形路由：[{}]（涉及路由：[{}]）",
                    nodes.join(" -> "),
                    ids.join(", ")
                )
            }
            Self::RouteNotFound { route_id } => write!(f, "未找到指定调制路由：{route_id}"),
        }
    }
}

impl Error for ModulationGuardError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvaluationStep {
    pub order_index: usize,
    pub param: ParamKey,
    pub depth: usize,
    pub stage_index: usize,
    pub incoming_routes: Vec<ModulationRouteId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvaluationStage {
    pub stage_index: usize,
    pub params: Vec<ParamKey>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModulationEvaluationPlan {
    pub order: Vec<ParamKey>,
    pub steps: Vec<EvaluationStep>,
    pub stages: Vec<EvaluationStage>,
    pub depth_by_param: BTreeMap<ParamKey, usize>,
    pub max_observed_depth: usize,
    pub max_observed_fan_out: usize,
    pub max_observed_fan_in: usize,
    pub active_route_count: usize,
    pub disabled_route_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteAdmissionDecision {
    pub accepted: bool,
    pub projected_depth: usize,
    pub projected_fan_out: usize,
    pub projected_fan_in: usize,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VisitColor {
    White,
    Gray,
    Black,
}

#[derive(Debug, Clone)]
pub struct ModulationRingRouteGuard {
    budget: ModulationBudget,
    routes: BTreeMap<ModulationRouteId, ModulationRoute>,
    edge_to_route: BTreeMap<(ParamKey, ParamKey), ModulationRouteId>,
    outgoing: BTreeMap<ParamKey, BTreeMap<ParamKey, ModulationRouteId>>,
    incoming: BTreeMap<ParamKey, BTreeMap<ParamKey, ModulationRouteId>>,
}

impl ModulationRingRouteGuard {
    pub fn new(budget: ModulationBudget) -> Result<Self, ModulationGuardError> {
        budget.validate()?;
        Ok(Self {
            budget,
            routes: BTreeMap::new(),
            edge_to_route: BTreeMap::new(),
            outgoing: BTreeMap::new(),
            incoming: BTreeMap::new(),
        })
    }

    pub fn with_default_budget() -> Self {
        Self {
            budget: ModulationBudget::default(),
            routes: BTreeMap::new(),
            edge_to_route: BTreeMap::new(),
            outgoing: BTreeMap::new(),
            incoming: BTreeMap::new(),
        }
    }

    pub fn budget(&self) -> &ModulationBudget {
        &self.budget
    }

    pub fn update_budget(
        &mut self,
        budget: ModulationBudget,
    ) -> Result<ModulationEvaluationPlan, ModulationGuardError> {
        budget.validate()?;
        let previous = self.budget.clone();
        self.budget = budget;
        match self.validate_and_compile() {
            Ok(plan) => Ok(plan),
            Err(err) => {
                self.budget = previous;
                Err(err)
            }
        }
    }

    pub fn active_route_count(&self) -> usize {
        self.edge_to_route.len()
    }

    pub fn total_route_count(&self) -> usize {
        self.routes.len()
    }

    pub fn get_route(&self, id: ModulationRouteId) -> Option<&ModulationRoute> {
        self.routes.get(&id)
    }

    pub fn preview_route(
        &self,
        route: &ModulationRoute,
    ) -> Result<RouteAdmissionDecision, ModulationGuardError> {
        let mut candidate = self.clone();
        match candidate.try_add_route(route.clone()) {
            Ok(plan) => {
                let projected_fan_out = candidate
                    .outgoing
                    .get(&route.source)
                    .map_or(0, BTreeMap::len);
                let projected_fan_in = candidate
                    .incoming
                    .get(&route.target)
                    .map_or(0, BTreeMap::len);
                Ok(RouteAdmissionDecision {
                    accepted: true,
                    projected_depth: plan.max_observed_depth,
                    projected_fan_out,
                    projected_fan_in,
                    reason: None,
                })
            }
            Err(err) => {
                let projected_fan_out = self
                    .outgoing
                    .get(&route.source)
                    .map_or(0, BTreeMap::len)
                    .saturating_add(usize::from(route.enabled));
                let projected_fan_in = self
                    .incoming
                    .get(&route.target)
                    .map_or(0, BTreeMap::len)
                    .saturating_add(usize::from(route.enabled));
                Ok(RouteAdmissionDecision {
                    accepted: false,
                    projected_depth: 0,
                    projected_fan_out,
                    projected_fan_in,
                    reason: Some(err.to_string()),
                })
            }
        }
    }

    pub fn try_add_route(
        &mut self,
        route: ModulationRoute,
    ) -> Result<ModulationEvaluationPlan, ModulationGuardError> {
        route.validate()?;
        if self.routes.contains_key(&route.id) {
            return Err(ModulationGuardError::DuplicateRouteId { route_id: route.id });
        }
        if route.source == route.target {
            return Err(ModulationGuardError::SelfModulation {
                route_id: route.id,
                param: route.source,
            });
        }
        if !route.enabled {
            self.routes.insert(route.id, route);
            return self.validate_and_compile();
        }
        let edge = (route.source, route.target);
        if self.edge_to_route.contains_key(&edge) {
            return Err(ModulationGuardError::DuplicateEdge {
                route_id: route.id,
                source: route.source,
                target: route.target,
            });
        }
        let next_total = self.edge_to_route.len().saturating_add(1);
        if next_total > self.budget.max_total_routes {
            return Err(ModulationGuardError::TotalRoutesExceeded {
                current: next_total,
                limit: self.budget.max_total_routes,
            });
        }
        let next_fan_out = self
            .outgoing
            .get(&route.source)
            .map_or(0, BTreeMap::len)
            .saturating_add(1);
        if next_fan_out > self.budget.max_fan_out {
            return Err(ModulationGuardError::FanOutExceeded {
                source: route.source,
                current: next_fan_out,
                limit: self.budget.max_fan_out,
            });
        }
        let next_fan_in = self
            .incoming
            .get(&route.target)
            .map_or(0, BTreeMap::len)
            .saturating_add(1);
        if next_fan_in > self.budget.max_fan_in {
            return Err(ModulationGuardError::FanInExceeded {
                target: route.target,
                current: next_fan_in,
                limit: self.budget.max_fan_in,
            });
        }

        let route_id = route.id;
        let source = route.source;
        let target = route.target;
        self.insert_active_edge(route_id, source, target);
        self.routes.insert(route_id, route);

        match self.validate_and_compile() {
            Ok(plan) => Ok(plan),
            Err(err) => {
                self.remove_active_edge(source, target);
                self.routes.remove(&route_id);
                Err(err)
            }
        }
    }

    pub fn set_route_enabled(
        &mut self,
        id: ModulationRouteId,
        enabled: bool,
    ) -> Result<ModulationEvaluationPlan, ModulationGuardError> {
        let existing = self
            .routes
            .get(&id)
            .cloned()
            .ok_or(ModulationGuardError::RouteNotFound { route_id: id })?;
        if existing.enabled == enabled {
            return self.validate_and_compile();
        }
        if enabled {
            let edge = (existing.source, existing.target);
            if self.edge_to_route.contains_key(&edge) {
                return Err(ModulationGuardError::DuplicateEdge {
                    route_id: id,
                    source: existing.source,
                    target: existing.target,
                });
            }
            let next_total = self.edge_to_route.len().saturating_add(1);
            if next_total > self.budget.max_total_routes {
                return Err(ModulationGuardError::TotalRoutesExceeded {
                    current: next_total,
                    limit: self.budget.max_total_routes,
                });
            }
            let next_fan_out = self
                .outgoing
                .get(&existing.source)
                .map_or(0, BTreeMap::len)
                .saturating_add(1);
            if next_fan_out > self.budget.max_fan_out {
                return Err(ModulationGuardError::FanOutExceeded {
                    source: existing.source,
                    current: next_fan_out,
                    limit: self.budget.max_fan_out,
                });
            }
            let next_fan_in = self
                .incoming
                .get(&existing.target)
                .map_or(0, BTreeMap::len)
                .saturating_add(1);
            if next_fan_in > self.budget.max_fan_in {
                return Err(ModulationGuardError::FanInExceeded {
                    target: existing.target,
                    current: next_fan_in,
                    limit: self.budget.max_fan_in,
                });
            }
            self.insert_active_edge(id, existing.source, existing.target);
            if let Some(entry) = self.routes.get_mut(&id) {
                entry.enabled = true;
            }
            match self.validate_and_compile() {
                Ok(plan) => Ok(plan),
                Err(err) => {
                    self.remove_active_edge(existing.source, existing.target);
                    if let Some(entry) = self.routes.get_mut(&id) {
                        entry.enabled = false;
                    }
                    Err(err)
                }
            }
        } else {
            self.remove_active_edge(existing.source, existing.target);
            if let Some(entry) = self.routes.get_mut(&id) {
                entry.enabled = false;
            }
            self.validate_and_compile()
        }
    }

    pub fn remove_route(
        &mut self,
        id: ModulationRouteId,
    ) -> Result<ModulationRoute, ModulationGuardError> {
        let removed = self
            .routes
            .remove(&id)
            .ok_or(ModulationGuardError::RouteNotFound { route_id: id })?;
        if removed.enabled {
            self.remove_active_edge(removed.source, removed.target);
        }
        Ok(removed)
    }

    pub fn affected_downstream(&self, source: ParamKey) -> BTreeSet<ParamKey> {
        let mut visited = BTreeSet::new();
        let mut queue = VecDeque::new();
        queue.push_back(source);
        while let Some(current) = queue.pop_front() {
            if let Some(targets) = self.outgoing.get(&current) {
                for next in targets.keys() {
                    if *next != source && visited.insert(*next) {
                        queue.push_back(*next);
                    }
                }
            }
        }
        visited
    }

    pub fn upstream_dependencies(&self, target: ParamKey) -> BTreeSet<ParamKey> {
        let mut visited = BTreeSet::new();
        let mut queue = VecDeque::new();
        queue.push_back(target);
        while let Some(current) = queue.pop_front() {
            if let Some(sources) = self.incoming.get(&current) {
                for prev in sources.keys() {
                    if *prev != target && visited.insert(*prev) {
                        queue.push_back(*prev);
                    }
                }
            }
        }
        visited
    }

    pub fn detect_cycle(&self) -> Option<(Vec<ParamKey>, Vec<ModulationRouteId>)> {
        let nodes = self.collect_active_nodes();
        let mut colors: BTreeMap<ParamKey, VisitColor> = nodes
            .iter()
            .copied()
            .map(|node| (node, VisitColor::White))
            .collect();
        let mut stack_nodes: Vec<ParamKey> = Vec::new();
        let mut stack_edges: Vec<ModulationRouteId> = Vec::new();

        for start in nodes {
            if colors.get(&start).copied() == Some(VisitColor::White)
                && let Some(found) =
                    self.dfs_find_cycle(start, &mut colors, &mut stack_nodes, &mut stack_edges)
            {
                return Some(found);
            }
        }
        None
    }

    pub fn compile_routes(
        budget: ModulationBudget,
        routes: &[ModulationRoute],
    ) -> Result<ModulationEvaluationPlan, ModulationGuardError> {
        let mut guard = Self::new(budget)?;
        for route in routes {
            guard.try_add_route(route.clone())?;
        }
        guard.validate_and_compile()
    }

    pub fn validate_and_compile(&self) -> Result<ModulationEvaluationPlan, ModulationGuardError> {
        let active_route_count = self.edge_to_route.len();
        if active_route_count > self.budget.max_total_routes {
            return Err(ModulationGuardError::TotalRoutesExceeded {
                current: active_route_count,
                limit: self.budget.max_total_routes,
            });
        }

        let mut max_observed_fan_out = 0usize;
        for (source, targets) in &self.outgoing {
            let count = targets.len();
            if count > self.budget.max_fan_out {
                return Err(ModulationGuardError::FanOutExceeded {
                    source: *source,
                    current: count,
                    limit: self.budget.max_fan_out,
                });
            }
            if count > max_observed_fan_out {
                max_observed_fan_out = count;
            }
        }

        let mut max_observed_fan_in = 0usize;
        for (target, sources) in &self.incoming {
            let count = sources.len();
            if count > self.budget.max_fan_in {
                return Err(ModulationGuardError::FanInExceeded {
                    target: *target,
                    current: count,
                    limit: self.budget.max_fan_in,
                });
            }
            if count > max_observed_fan_in {
                max_observed_fan_in = count;
            }
        }

        let nodes = self.collect_active_nodes();
        let mut indegree: BTreeMap<ParamKey, usize> = BTreeMap::new();
        let mut depth_by_param: BTreeMap<ParamKey, usize> = BTreeMap::new();
        for node in &nodes {
            let count = self.incoming.get(node).map_or(0, BTreeMap::len);
            indegree.insert(*node, count);
            depth_by_param.insert(*node, 0);
        }

        let mut ready: BTreeSet<ParamKey> = indegree
            .iter()
            .filter_map(|(node, deg)| if *deg == 0 { Some(*node) } else { None })
            .collect();

        let mut order: Vec<ParamKey> = Vec::with_capacity(nodes.len());
        let mut max_observed_depth = 0usize;

        while let Some(current) = ready.pop_first() {
            let current_depth = depth_by_param.get(&current).copied().unwrap_or(0);
            if current_depth > self.budget.max_depth {
                return Err(ModulationGuardError::DepthBudgetExceeded {
                    param: current,
                    depth: current_depth,
                    limit: self.budget.max_depth,
                });
            }
            if current_depth > max_observed_depth {
                max_observed_depth = current_depth;
            }
            order.push(current);

            if let Some(targets) = self.outgoing.get(&current) {
                for next in targets.keys() {
                    let candidate_depth = current_depth.saturating_add(1);
                    if candidate_depth > self.budget.max_depth {
                        return Err(ModulationGuardError::DepthBudgetExceeded {
                            param: *next,
                            depth: candidate_depth,
                            limit: self.budget.max_depth,
                        });
                    }
                    if let Some(existing_depth) = depth_by_param.get_mut(next)
                        && candidate_depth > *existing_depth
                    {
                        *existing_depth = candidate_depth;
                    }
                    if let Some(deg) = indegree.get_mut(next) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            ready.insert(*next);
                        }
                    }
                }
            }
        }

        if order.len() != nodes.len() {
            let (cycle, route_ids) = self.detect_cycle().unwrap_or_else(|| {
                let remaining: Vec<ParamKey> = indegree
                    .into_iter()
                    .filter_map(|(node, deg)| if deg > 0 { Some(node) } else { None })
                    .collect();
                (remaining, Vec::new())
            });
            return Err(ModulationGuardError::CycleDetected { cycle, route_ids });
        }

        let mut stage_buckets: BTreeMap<usize, Vec<ParamKey>> = BTreeMap::new();
        let mut steps: Vec<EvaluationStep> = Vec::with_capacity(order.len());
        for (order_index, param) in order.iter().copied().enumerate() {
            let depth = depth_by_param.get(&param).copied().unwrap_or(0);
            let incoming_routes = self
                .incoming
                .get(&param)
                .map(|sources| sources.values().copied().collect())
                .unwrap_or_default();
            stage_buckets.entry(depth).or_default().push(param);
            steps.push(EvaluationStep {
                order_index,
                param,
                depth,
                stage_index: depth,
                incoming_routes,
            });
        }

        let stages: Vec<EvaluationStage> = stage_buckets
            .into_iter()
            .map(|(stage_index, params)| EvaluationStage {
                stage_index,
                params,
            })
            .collect();

        let disabled_route_count = self.routes.len().saturating_sub(active_route_count);

        Ok(ModulationEvaluationPlan {
            order,
            steps,
            stages,
            depth_by_param,
            max_observed_depth,
            max_observed_fan_out,
            max_observed_fan_in,
            active_route_count,
            disabled_route_count,
        })
    }

    fn insert_active_edge(
        &mut self,
        route_id: ModulationRouteId,
        source: ParamKey,
        target: ParamKey,
    ) {
        self.edge_to_route.insert((source, target), route_id);
        self.outgoing
            .entry(source)
            .or_default()
            .insert(target, route_id);
        self.incoming
            .entry(target)
            .or_default()
            .insert(source, route_id);
    }

    fn remove_active_edge(&mut self, source: ParamKey, target: ParamKey) {
        self.edge_to_route.remove(&(source, target));
        if let Some(targets) = self.outgoing.get_mut(&source) {
            targets.remove(&target);
            if targets.is_empty() {
                self.outgoing.remove(&source);
            }
        }
        if let Some(sources) = self.incoming.get_mut(&target) {
            sources.remove(&source);
            if sources.is_empty() {
                self.incoming.remove(&target);
            }
        }
    }

    fn collect_active_nodes(&self) -> BTreeSet<ParamKey> {
        let mut nodes = BTreeSet::new();
        for (source, target) in self.edge_to_route.keys() {
            nodes.insert(*source);
            nodes.insert(*target);
        }
        nodes
    }

    fn dfs_find_cycle(
        &self,
        node: ParamKey,
        colors: &mut BTreeMap<ParamKey, VisitColor>,
        stack_nodes: &mut Vec<ParamKey>,
        stack_edges: &mut Vec<ModulationRouteId>,
    ) -> Option<(Vec<ParamKey>, Vec<ModulationRouteId>)> {
        colors.insert(node, VisitColor::Gray);
        stack_nodes.push(node);

        if let Some(targets) = self.outgoing.get(&node) {
            for (next, route_id) in targets {
                match colors.get(next).copied() {
                    Some(VisitColor::Gray) => {
                        if let Some(start_idx) = stack_nodes.iter().position(|n| n == next) {
                            let mut cycle: Vec<ParamKey> = stack_nodes[start_idx..].to_vec();
                            cycle.push(*next);
                            let mut route_ids: Vec<ModulationRouteId> =
                                stack_edges[start_idx..].to_vec();
                            route_ids.push(*route_id);
                            let limit = self.budget.max_cycle_report_len;
                            if cycle.len() > limit {
                                cycle.truncate(limit);
                            }
                            if route_ids.len() > limit {
                                route_ids.truncate(limit);
                            }
                            return Some((cycle, route_ids));
                        }
                    }
                    Some(VisitColor::White) => {
                        stack_edges.push(*route_id);
                        if let Some(found) =
                            self.dfs_find_cycle(*next, colors, stack_nodes, stack_edges)
                        {
                            return Some(found);
                        }
                        stack_edges.pop();
                    }
                    Some(VisitColor::Black) | None => {}
                }
            }
        }

        stack_nodes.pop();
        colors.insert(node, VisitColor::Black);
        None
    }
}

#[cfg(test)]
mod tests;
