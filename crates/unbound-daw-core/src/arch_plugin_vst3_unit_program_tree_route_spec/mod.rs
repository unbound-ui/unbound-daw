use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const ROOT_UNIT_ID: i32 = 0;
const NO_PARENT_UNIT_ID: i32 = -1;
const NO_PROGRAM_LIST_ID: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnitId(pub i32);

impl UnitId {
    pub fn root() -> Self {
        Self(ROOT_UNIT_ID)
    }

    pub fn no_parent() -> Self {
        Self(NO_PARENT_UNIT_ID)
    }

    pub fn is_root(self) -> bool {
        self.0 == ROOT_UNIT_ID
    }

    pub fn is_no_parent(self) -> bool {
        self.0 == NO_PARENT_UNIT_ID
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProgramListId(pub i32);

impl ProgramListId {
    pub fn none() -> Self {
        Self(NO_PROGRAM_LIST_ID)
    }

    pub fn is_none(self) -> bool {
        self.0 == NO_PROGRAM_LIST_ID
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParamId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitNode {
    pub id: UnitId,
    pub parent_id: UnitId,
    pub name: String,
    pub program_list_id: ProgramListId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramListSpec {
    pub id: ProgramListId,
    pub name: String,
    pub programs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamUnitBinding {
    pub param_id: ParamId,
    pub unit_id: UnitId,
    pub is_program_change: bool,
    pub program_list_id: Option<ProgramListId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitTreeLimits {
    pub max_units: usize,
    pub max_depth: usize,
    pub max_program_lists: usize,
    pub max_programs_per_list: usize,
    pub max_params: usize,
    pub max_name_chars: usize,
}

impl Default for UnitTreeLimits {
    fn default() -> Self {
        Self {
            max_units: 1024,
            max_depth: 16,
            max_program_lists: 256,
            max_programs_per_list: 4096,
            max_params: 16384,
            max_name_chars: 128,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitTreeSpec {
    pub units: Vec<UnitNode>,
    pub program_lists: Vec<ProgramListSpec>,
    pub param_bindings: Vec<ParamUnitBinding>,
    pub limits: UnitTreeLimits,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnitTreeError {
    InvalidLimits {
        reason: &'static str,
    },
    EmptyUnitTree,
    MissingRootUnit,
    UnitCountExceeded {
        count: usize,
        max_units: usize,
    },
    InvalidUnitId {
        unit_id: i32,
    },
    DuplicateUnitId {
        unit_id: i32,
    },
    InvalidRootParent {
        parent_id: i32,
    },
    MissingParentUnit {
        unit_id: i32,
        parent_id: i32,
    },
    UnitHierarchyCycle {
        cycle_unit_ids: Vec<i32>,
    },
    UnitDepthExceeded {
        unit_id: i32,
        depth: usize,
        max_depth: usize,
    },
    UnitNameEmpty {
        unit_id: i32,
    },
    UnitNameTooLong {
        unit_id: i32,
        chars: usize,
        max_chars: usize,
    },
    ProgramListCountExceeded {
        count: usize,
        max_lists: usize,
    },
    InvalidProgramListId {
        list_id: i32,
    },
    DuplicateProgramListId {
        list_id: i32,
    },
    ProgramListNameEmpty {
        list_id: i32,
    },
    ProgramListNameTooLong {
        list_id: i32,
        chars: usize,
        max_chars: usize,
    },
    ProgramCountExceeded {
        list_id: i32,
        count: usize,
        max_programs: usize,
    },
    ProgramNameEmpty {
        list_id: i32,
        index: usize,
    },
    ProgramNameTooLong {
        list_id: i32,
        index: usize,
        chars: usize,
        max_chars: usize,
    },
    MissingProgramListRef {
        unit_id: i32,
        list_id: i32,
    },
    DuplicateProgramListRef {
        list_id: i32,
        first_unit_id: i32,
        second_unit_id: i32,
    },
    ParamCountExceeded {
        count: usize,
        max_params: usize,
    },
    DuplicateParamBinding {
        param_id: u32,
    },
    MissingParamUnit {
        param_id: u32,
        unit_id: i32,
    },
    ProgramChangeWithoutList {
        param_id: u32,
        unit_id: i32,
    },
    ProgramChangeListMismatch {
        param_id: u32,
        unit_id: i32,
        binding_list_id: i32,
        unit_list_id: i32,
    },
    MissingBindingProgramList {
        param_id: u32,
        list_id: i32,
    },
    DuplicateProgramChangeInUnit {
        unit_id: i32,
        first_param_id: u32,
        second_param_id: u32,
    },
}

impl fmt::Display for UnitTreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLimits { reason } => write!(f, "单元树校验上限配置无效：{}", reason),
            Self::EmptyUnitTree => write!(f, "单元树为空，至少需要包含根单元 0"),
            Self::MissingRootUnit => write!(f, "缺少根单元 0，无法建立 VST3 单元层级路由"),
            Self::UnitCountExceeded { count, max_units } => {
                write!(f, "单元数量 {} 超过上限 {}", count, max_units)
            }
            Self::InvalidUnitId { unit_id } => {
                write!(f, "单元编号 {} 非法，必须大于或等于 0", unit_id)
            }
            Self::DuplicateUnitId { unit_id } => write!(f, "存在重复的单元编号 {}", unit_id),
            Self::InvalidRootParent { parent_id } => {
                write!(f, "根单元 0 的父单元必须为 -1，当前为 {}", parent_id)
            }
            Self::MissingParentUnit { unit_id, parent_id } => {
                write!(f, "单元 {} 引用的父单元 {} 不存在", unit_id, parent_id)
            }
            Self::UnitHierarchyCycle { cycle_unit_ids } => {
                write!(f, "单元层级存在循环依赖：{:?}", cycle_unit_ids)
            }
            Self::UnitDepthExceeded {
                unit_id,
                depth,
                max_depth,
            } => {
                write!(
                    f,
                    "单元 {} 的层级深度 {} 超过上限 {}",
                    unit_id, depth, max_depth
                )
            }
            Self::UnitNameEmpty { unit_id } => write!(f, "单元 {} 的名称不能为空", unit_id),
            Self::UnitNameTooLong {
                unit_id,
                chars,
                max_chars,
            } => {
                write!(
                    f,
                    "单元 {} 的名称长度 {} 超过上限 {} 字符",
                    unit_id, chars, max_chars
                )
            }
            Self::ProgramListCountExceeded { count, max_lists } => {
                write!(f, "音色表数量 {} 超过上限 {}", count, max_lists)
            }
            Self::InvalidProgramListId { list_id } => {
                write!(f, "音色表编号 {} 非法，必须大于或等于 0", list_id)
            }
            Self::DuplicateProgramListId { list_id } => {
                write!(f, "存在重复的音色表编号 {}", list_id)
            }
            Self::ProgramListNameEmpty { list_id } => {
                write!(f, "音色表 {} 的名称不能为空", list_id)
            }
            Self::ProgramListNameTooLong {
                list_id,
                chars,
                max_chars,
            } => {
                write!(
                    f,
                    "音色表 {} 的名称长度 {} 超过上限 {} 字符",
                    list_id, chars, max_chars
                )
            }
            Self::ProgramCountExceeded {
                list_id,
                count,
                max_programs,
            } => {
                write!(
                    f,
                    "音色表 {} 的音色数量 {} 超过上限 {}",
                    list_id, count, max_programs
                )
            }
            Self::ProgramNameEmpty { list_id, index } => {
                write!(f, "音色表 {} 第 {} 个音色的名称不能为空", list_id, index)
            }
            Self::ProgramNameTooLong {
                list_id,
                index,
                chars,
                max_chars,
            } => {
                write!(
                    f,
                    "音色表 {} 第 {} 个音色的名称长度 {} 超过上限 {} 字符",
                    list_id, index, chars, max_chars
                )
            }
            Self::MissingProgramListRef { unit_id, list_id } => {
                write!(f, "单元 {} 关联的音色表 {} 不存在", unit_id, list_id)
            }
            Self::DuplicateProgramListRef {
                list_id,
                first_unit_id,
                second_unit_id,
            } => {
                write!(
                    f,
                    "音色表 {} 同时被单元 {} 与单元 {} 引用",
                    list_id, first_unit_id, second_unit_id
                )
            }
            Self::ParamCountExceeded { count, max_params } => {
                write!(f, "参数绑定数量 {} 超过上限 {}", count, max_params)
            }
            Self::DuplicateParamBinding { param_id } => {
                write!(f, "参数 {} 存在重复的单元绑定", param_id)
            }
            Self::MissingParamUnit { param_id, unit_id } => {
                write!(f, "参数 {} 归属的单元 {} 不存在", param_id, unit_id)
            }
            Self::ProgramChangeWithoutList { param_id, unit_id } => {
                write!(
                    f,
                    "音色切换参数 {} 归属的单元 {} 未关联音色表",
                    param_id, unit_id
                )
            }
            Self::ProgramChangeListMismatch {
                param_id,
                unit_id,
                binding_list_id,
                unit_list_id,
            } => {
                write!(
                    f,
                    "音色切换参数 {} 声明的音色表 {} 与单元 {} 关联的音色表 {} 不一致",
                    param_id, binding_list_id, unit_id, unit_list_id
                )
            }
            Self::MissingBindingProgramList { param_id, list_id } => {
                write!(f, "参数 {} 声明的音色表 {} 不存在", param_id, list_id)
            }
            Self::DuplicateProgramChangeInUnit {
                unit_id,
                first_param_id,
                second_param_id,
            } => {
                write!(
                    f,
                    "单元 {} 存在多个音色切换参数：{} 与 {}",
                    unit_id, first_param_id, second_param_id
                )
            }
        }
    }
}

impl std::error::Error for UnitTreeError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedUnitRoute {
    pub unit_id: UnitId,
    pub parent_id: UnitId,
    pub path: Vec<UnitId>,
    pub depth: usize,
    pub program_list_id: Option<ProgramListId>,
    pub param_ids: Vec<ParamId>,
    pub program_change_param_id: Option<ParamId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitTreeValidationReport {
    pub routes: BTreeMap<i32, ValidatedUnitRoute>,
    pub children_by_unit: BTreeMap<i32, Vec<i32>>,
    pub param_to_unit: BTreeMap<u32, i32>,
    pub program_list_to_unit: BTreeMap<i32, i32>,
    pub max_depth_observed: usize,
    pub total_units: usize,
    pub total_program_lists: usize,
    pub total_programs: usize,
    pub total_params: usize,
}

impl UnitTreeValidationReport {
    pub fn resolve_route(&self, unit_id: UnitId) -> Option<&[UnitId]> {
        self.routes
            .get(&unit_id.0)
            .map(|route| route.path.as_slice())
    }

    pub fn resolve_param_unit(&self, param_id: ParamId) -> Option<UnitId> {
        self.param_to_unit.get(&param_id.0).copied().map(UnitId)
    }

    pub fn resolve_unit_for_program_list(&self, list_id: ProgramListId) -> Option<UnitId> {
        self.program_list_to_unit
            .get(&list_id.0)
            .copied()
            .map(UnitId)
    }

    pub fn collect_subtree_units(&self, unit_id: UnitId) -> Vec<UnitId> {
        if !self.routes.contains_key(&unit_id.0) {
            return Vec::new();
        }
        let mut result = Vec::new();
        let mut stack = vec![unit_id.0];
        while let Some(current) = stack.pop() {
            result.push(UnitId(current));
            if let Some(children) = self.children_by_unit.get(&current) {
                for child in children.iter().rev() {
                    stack.push(*child);
                }
            }
        }
        result
    }

    pub fn collect_subtree_params(&self, unit_id: UnitId) -> Vec<ParamId> {
        let mut params = Vec::new();
        for subtree_unit in self.collect_subtree_units(unit_id) {
            if let Some(route) = self.routes.get(&subtree_unit.0) {
                for param_id in &route.param_ids {
                    params.push(*param_id);
                }
            }
        }
        params.sort();
        params
    }
}

fn validate_limits(limits: &UnitTreeLimits, errors: &mut Vec<UnitTreeError>) {
    if limits.max_units == 0 {
        errors.push(UnitTreeError::InvalidLimits {
            reason: "max_units 必须大于 0",
        });
    }
    if limits.max_depth == 0 {
        errors.push(UnitTreeError::InvalidLimits {
            reason: "max_depth 必须大于 0",
        });
    }
    if limits.max_name_chars == 0 {
        errors.push(UnitTreeError::InvalidLimits {
            reason: "max_name_chars 必须大于 0",
        });
    }
}

fn validate_program_lists(
    spec: &UnitTreeSpec,
    errors: &mut Vec<UnitTreeError>,
) -> (BTreeSet<i32>, usize) {
    let mut list_ids = BTreeSet::new();
    let mut total_programs = 0usize;

    if spec.program_lists.len() > spec.limits.max_program_lists {
        errors.push(UnitTreeError::ProgramListCountExceeded {
            count: spec.program_lists.len(),
            max_lists: spec.limits.max_program_lists,
        });
    }

    for list in &spec.program_lists {
        if list.id.0 < 0 {
            errors.push(UnitTreeError::InvalidProgramListId { list_id: list.id.0 });
            continue;
        }
        if !list_ids.insert(list.id.0) {
            errors.push(UnitTreeError::DuplicateProgramListId { list_id: list.id.0 });
        }
        let trimmed_name = list.name.trim();
        if trimmed_name.is_empty() {
            errors.push(UnitTreeError::ProgramListNameEmpty { list_id: list.id.0 });
        } else {
            let chars = trimmed_name.chars().count();
            if chars > spec.limits.max_name_chars {
                errors.push(UnitTreeError::ProgramListNameTooLong {
                    list_id: list.id.0,
                    chars,
                    max_chars: spec.limits.max_name_chars,
                });
            }
        }

        if list.programs.len() > spec.limits.max_programs_per_list {
            errors.push(UnitTreeError::ProgramCountExceeded {
                list_id: list.id.0,
                count: list.programs.len(),
                max_programs: spec.limits.max_programs_per_list,
            });
        }
        total_programs = total_programs.saturating_add(list.programs.len());

        for (index, program_name) in list.programs.iter().enumerate() {
            let trimmed_program = program_name.trim();
            if trimmed_program.is_empty() {
                errors.push(UnitTreeError::ProgramNameEmpty {
                    list_id: list.id.0,
                    index,
                });
            } else {
                let chars = trimmed_program.chars().count();
                if chars > spec.limits.max_name_chars {
                    errors.push(UnitTreeError::ProgramNameTooLong {
                        list_id: list.id.0,
                        index,
                        chars,
                        max_chars: spec.limits.max_name_chars,
                    });
                }
            }
        }
    }

    (list_ids, total_programs)
}

fn build_unit_path(
    unit_id: i32,
    units_by_id: &BTreeMap<i32, &UnitNode>,
) -> Result<Vec<UnitId>, Vec<i32>> {
    let mut visited = BTreeMap::new();
    let mut chain = Vec::new();
    let mut current = unit_id;

    loop {
        if let Some(&start_idx) = visited.get(&current) {
            let mut cycle: Vec<i32> = chain[start_idx..].to_vec();
            cycle.push(current);
            return Err(cycle);
        }
        visited.insert(current, chain.len());
        chain.push(current);

        let node = match units_by_id.get(&current) {
            Some(found) => *found,
            None => return Err(Vec::new()),
        };

        if node.id.is_root() || node.parent_id.is_no_parent() {
            break;
        }
        current = node.parent_id.0;
    }

    chain.reverse();
    Ok(chain.into_iter().map(UnitId).collect())
}

pub fn validate_unit_program_tree(
    spec: &UnitTreeSpec,
) -> Result<UnitTreeValidationReport, Vec<UnitTreeError>> {
    let mut errors = Vec::new();
    validate_limits(&spec.limits, &mut errors);

    if spec.units.is_empty() {
        errors.push(UnitTreeError::EmptyUnitTree);
        return Err(errors);
    }

    if spec.units.len() > spec.limits.max_units {
        errors.push(UnitTreeError::UnitCountExceeded {
            count: spec.units.len(),
            max_units: spec.limits.max_units,
        });
    }

    let (valid_program_lists, total_programs) = validate_program_lists(spec, &mut errors);

    let mut units_by_id: BTreeMap<i32, &UnitNode> = BTreeMap::new();
    for unit in &spec.units {
        if unit.id.0 < 0 {
            errors.push(UnitTreeError::InvalidUnitId { unit_id: unit.id.0 });
            continue;
        }
        if units_by_id.contains_key(&unit.id.0) {
            errors.push(UnitTreeError::DuplicateUnitId { unit_id: unit.id.0 });
            continue;
        }
        units_by_id.insert(unit.id.0, unit);

        let trimmed = unit.name.trim();
        if trimmed.is_empty() {
            errors.push(UnitTreeError::UnitNameEmpty { unit_id: unit.id.0 });
        } else {
            let chars = trimmed.chars().count();
            if chars > spec.limits.max_name_chars {
                errors.push(UnitTreeError::UnitNameTooLong {
                    unit_id: unit.id.0,
                    chars,
                    max_chars: spec.limits.max_name_chars,
                });
            }
        }
    }

    if let Some(root) = units_by_id.get(&ROOT_UNIT_ID) {
        if !root.parent_id.is_no_parent() {
            errors.push(UnitTreeError::InvalidRootParent {
                parent_id: root.parent_id.0,
            });
        }
    } else {
        errors.push(UnitTreeError::MissingRootUnit);
    }

    let mut program_list_to_unit: BTreeMap<i32, i32> = BTreeMap::new();
    let mut children_by_unit: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
    let mut missing_parent_units = BTreeSet::new();

    for (&unit_id, &unit) in &units_by_id {
        if unit_id != ROOT_UNIT_ID {
            if !units_by_id.contains_key(&unit.parent_id.0) {
                errors.push(UnitTreeError::MissingParentUnit {
                    unit_id,
                    parent_id: unit.parent_id.0,
                });
                missing_parent_units.insert(unit_id);
            } else {
                children_by_unit
                    .entry(unit.parent_id.0)
                    .or_default()
                    .push(unit_id);
            }
        }

        if !unit.program_list_id.is_none() {
            let list_id = unit.program_list_id.0;
            if list_id < 0 {
                errors.push(UnitTreeError::InvalidProgramListId { list_id });
            } else if !valid_program_lists.contains(&list_id) {
                errors.push(UnitTreeError::MissingProgramListRef { unit_id, list_id });
            } else if let Some(&first_unit_id) = program_list_to_unit.get(&list_id) {
                errors.push(UnitTreeError::DuplicateProgramListRef {
                    list_id,
                    first_unit_id,
                    second_unit_id: unit_id,
                });
            } else {
                program_list_to_unit.insert(list_id, unit_id);
            }
        }
    }

    let mut reported_cycles: BTreeSet<Vec<i32>> = BTreeSet::new();
    let mut routes: BTreeMap<i32, ValidatedUnitRoute> = BTreeMap::new();
    let mut max_depth_observed = 0usize;

    for (&unit_id, &unit) in &units_by_id {
        if missing_parent_units.contains(&unit_id) {
            continue;
        }
        match build_unit_path(unit_id, &units_by_id) {
            Ok(path) => {
                let depth = path.len().saturating_sub(1);
                if depth > max_depth_observed {
                    max_depth_observed = depth;
                }
                if depth > spec.limits.max_depth {
                    errors.push(UnitTreeError::UnitDepthExceeded {
                        unit_id,
                        depth,
                        max_depth: spec.limits.max_depth,
                    });
                }
                let program_list_id = if unit.program_list_id.is_none() {
                    None
                } else {
                    Some(unit.program_list_id)
                };
                routes.insert(
                    unit_id,
                    ValidatedUnitRoute {
                        unit_id: unit.id,
                        parent_id: unit.parent_id,
                        path,
                        depth,
                        program_list_id,
                        param_ids: Vec::new(),
                        program_change_param_id: None,
                    },
                );
            }
            Err(cycle) => {
                if !cycle.is_empty() {
                    let mut canonical = cycle[..cycle.len().saturating_sub(1)].to_vec();
                    canonical.sort();
                    if reported_cycles.insert(canonical) {
                        errors.push(UnitTreeError::UnitHierarchyCycle {
                            cycle_unit_ids: cycle,
                        });
                    }
                }
            }
        }
    }

    if spec.param_bindings.len() > spec.limits.max_params {
        errors.push(UnitTreeError::ParamCountExceeded {
            count: spec.param_bindings.len(),
            max_params: spec.limits.max_params,
        });
    }

    let mut param_to_unit: BTreeMap<u32, i32> = BTreeMap::new();
    let mut unit_program_change: BTreeMap<i32, u32> = BTreeMap::new();

    for binding in &spec.param_bindings {
        if param_to_unit.contains_key(&binding.param_id.0) {
            errors.push(UnitTreeError::DuplicateParamBinding {
                param_id: binding.param_id.0,
            });
            continue;
        }
        let unit = match units_by_id.get(&binding.unit_id.0) {
            Some(found) => *found,
            None => {
                errors.push(UnitTreeError::MissingParamUnit {
                    param_id: binding.param_id.0,
                    unit_id: binding.unit_id.0,
                });
                continue;
            }
        };

        param_to_unit.insert(binding.param_id.0, unit.id.0);

        if let Some(binding_list) = binding.program_list_id {
            if binding_list.0 < 0 || !valid_program_lists.contains(&binding_list.0) {
                errors.push(UnitTreeError::MissingBindingProgramList {
                    param_id: binding.param_id.0,
                    list_id: binding_list.0,
                });
            }
        }

        if binding.is_program_change {
            if unit.program_list_id.is_none() {
                errors.push(UnitTreeError::ProgramChangeWithoutList {
                    param_id: binding.param_id.0,
                    unit_id: unit.id.0,
                });
            } else if let Some(binding_list) = binding.program_list_id {
                if binding_list != unit.program_list_id {
                    errors.push(UnitTreeError::ProgramChangeListMismatch {
                        param_id: binding.param_id.0,
                        unit_id: unit.id.0,
                        binding_list_id: binding_list.0,
                        unit_list_id: unit.program_list_id.0,
                    });
                }
            }

            if let Some(&first_param_id) = unit_program_change.get(&unit.id.0) {
                errors.push(UnitTreeError::DuplicateProgramChangeInUnit {
                    unit_id: unit.id.0,
                    first_param_id,
                    second_param_id: binding.param_id.0,
                });
            } else {
                unit_program_change.insert(unit.id.0, binding.param_id.0);
            }
        }

        if let Some(route) = routes.get_mut(&unit.id.0) {
            route.param_ids.push(binding.param_id);
            if binding.is_program_change && route.program_change_param_id.is_none() {
                route.program_change_param_id = Some(binding.param_id);
            }
        }
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    for children in children_by_unit.values_mut() {
        children.sort();
    }
    for route in routes.values_mut() {
        route.param_ids.sort();
    }

    Ok(UnitTreeValidationReport {
        total_units: routes.len(),
        total_program_lists: valid_program_lists.len(),
        total_programs,
        total_params: param_to_unit.len(),
        routes,
        children_by_unit,
        param_to_unit,
        program_list_to_unit,
        max_depth_observed,
    })
}

#[cfg(test)]
mod tests;
