use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const ROOT_UNIT_ID: i32 = 0;
const NO_PARENT_UNIT_ID: i32 = -1;
const NO_PROGRAM_LIST_ID: i32 = -1;
const MAX_UNIT_DEPTH: usize = 32;
const MIN_NORMALIZED: f64 = 0.0;
const MAX_NORMALIZED: f64 = 1.0;
const MAX_RAMP_DURATION_MS: f64 = 5000.0;
const BYPASS_THRESHOLD: f64 = 0.5;

#[derive(Debug, Clone, PartialEq)]
pub enum Vst3UnitSpecError {
    EmptyName {
        field: String,
    },
    MissingRootUnit,
    InvalidRootUnitParent {
        parent_unit_id: i32,
    },
    DuplicateUnitId {
        unit_id: i32,
    },
    MissingParentUnit {
        unit_id: i32,
        parent_unit_id: i32,
    },
    UnitHierarchyCycle {
        unit_id: i32,
    },
    UnitDepthExceeded {
        unit_id: i32,
        depth: usize,
        max_depth: usize,
    },
    InvalidProgramListId {
        list_id: i32,
    },
    DuplicateProgramListId {
        list_id: i32,
    },
    MissingProgramList {
        unit_id: i32,
        list_id: i32,
    },
    EmptyProgramList {
        list_id: i32,
    },
    ProgramCountMismatch {
        list_id: i32,
        declared: usize,
        actual: usize,
    },
    ProgramIndexMismatch {
        list_id: i32,
        required: usize,
        actual: usize,
    },
    ProgramIndexOutOfRange {
        list_id: i32,
        index: usize,
        count: usize,
    },
    DuplicateParameterId {
        param_id: u32,
    },
    MissingParameterUnit {
        param_id: u32,
        unit_id: i32,
    },
    MissingUnit {
        unit_id: i32,
    },
    InvalidBypassStepCount {
        param_id: u32,
        step_count: i32,
    },
    DuplicateBypassForUnit {
        unit_id: i32,
        existing_param_id: u32,
        incoming_param_id: u32,
    },
    InvalidProgramChangeParam {
        param_id: u32,
        unit_id: i32,
    },
    MultipleProgramListParams {
        list_id: i32,
        existing_param_id: u32,
        incoming_param_id: u32,
    },
    InvalidNormalizedValue {
        param_id: u32,
        value: f64,
    },
    NonPositiveSampleRate {
        sample_rate_hz: f64,
    },
    InvalidRampDuration {
        duration_ms: f64,
    },
    HostFallbackDisabled {
        unit_id: i32,
    },
    UnitHasNoProgramList {
        unit_id: i32,
    },
}

impl fmt::Display for Vst3UnitSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName { field } => {
                write!(f, "字段 {field} 的名称不能为空")
            }
            Self::MissingRootUnit => {
                write!(f, "缺少编号为 0 的根单元")
            }
            Self::InvalidRootUnitParent { parent_unit_id } => {
                write!(f, "根单元的父级编号必须为 -1，当前为 {parent_unit_id}")
            }
            Self::DuplicateUnitId { unit_id } => {
                write!(f, "检测到重复的单元编号: {unit_id}")
            }
            Self::MissingParentUnit {
                unit_id,
                parent_unit_id,
            } => {
                write!(f, "单元 {unit_id} 引用的父单元 {parent_unit_id} 不存在")
            }
            Self::UnitHierarchyCycle { unit_id } => {
                write!(f, "单元层级在编号 {unit_id} 处存在循环引用")
            }
            Self::UnitDepthExceeded {
                unit_id,
                depth,
                max_depth,
            } => {
                write!(f, "单元 {unit_id} 层级深度 {depth} 超过上限 {max_depth}")
            }
            Self::InvalidProgramListId { list_id } => {
                write!(f, "程序列表编号必须为非负整数，当前为 {list_id}")
            }
            Self::DuplicateProgramListId { list_id } => {
                write!(f, "检测到重复的程序列表编号: {list_id}")
            }
            Self::MissingProgramList { unit_id, list_id } => {
                write!(f, "单元 {unit_id} 引用的程序列表 {list_id} 不存在")
            }
            Self::EmptyProgramList { list_id } => {
                write!(f, "程序列表 {list_id} 不能为空")
            }
            Self::ProgramCountMismatch {
                list_id,
                declared,
                actual,
            } => {
                write!(
                    f,
                    "程序列表 {list_id} 声明数量 {declared} 与实际条目数 {actual} 不一致"
                )
            }
            Self::ProgramIndexMismatch {
                list_id,
                required,
                actual,
            } => {
                write!(
                    f,
                    "程序列表 {list_id} 条目索引不连续，期望 {required}，实际 {actual}"
                )
            }
            Self::ProgramIndexOutOfRange {
                list_id,
                index,
                count,
            } => {
                write!(
                    f,
                    "程序列表 {list_id} 索引 {index} 超出范围（总数 {count}）"
                )
            }
            Self::DuplicateParameterId { param_id } => {
                write!(f, "检测到重复的参数编号: {param_id}")
            }
            Self::MissingParameterUnit { param_id, unit_id } => {
                write!(f, "参数 {param_id} 所属单元 {unit_id} 不存在")
            }
            Self::MissingUnit { unit_id } => {
                write!(f, "找不到编号为 {unit_id} 的单元")
            }
            Self::InvalidBypassStepCount {
                param_id,
                step_count,
            } => {
                write!(
                    f,
                    "旁通参数 {param_id} 的步进数必须为 1，当前为 {step_count}"
                )
            }
            Self::DuplicateBypassForUnit {
                unit_id,
                existing_param_id,
                incoming_param_id,
            } => {
                write!(
                    f,
                    "单元 {unit_id} 存在多个旁通参数: {existing_param_id} 与 {incoming_param_id}"
                )
            }
            Self::InvalidProgramChangeParam { param_id, unit_id } => {
                write!(
                    f,
                    "程序切换参数 {param_id} 在单元 {unit_id} 上无效或缺少程序列表"
                )
            }
            Self::MultipleProgramListParams {
                list_id,
                existing_param_id,
                incoming_param_id,
            } => {
                write!(
                    f,
                    "程序列表 {list_id} 绑定了多个切换参数: {existing_param_id} 与 {incoming_param_id}"
                )
            }
            Self::InvalidNormalizedValue { param_id, value } => {
                write!(
                    f,
                    "参数 {param_id} 的归一化值 {value} 必须在 0.0 到 1.0 之间且为有限数"
                )
            }
            Self::NonPositiveSampleRate { sample_rate_hz } => {
                write!(f, "采样率必须为正有限数，当前为 {sample_rate_hz}")
            }
            Self::InvalidRampDuration { duration_ms } => {
                write!(
                    f,
                    "软旁通渐变时长 {duration_ms} 毫秒无效，允许范围为 0.0 至 5000.0"
                )
            }
            Self::HostFallbackDisabled { unit_id } => {
                write!(f, "单元 {unit_id} 无原生旁通参数且已禁用宿主软旁通回退")
            }
            Self::UnitHasNoProgramList { unit_id } => {
                write!(f, "单元 {unit_id} 未绑定任何程序列表")
            }
        }
    }
}

impl Error for Vst3UnitSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vst3UnitInfo {
    pub id: i32,
    pub parent_unit_id: i32,
    pub name: String,
    pub program_list_id: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgramChangeMode {
    DiscreteParam,
    UnitProgramData,
    HybridSync,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramEntry {
    pub index: usize,
    pub name: String,
    pub pitch_name_table_id: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramListInfo {
    pub id: i32,
    pub name: String,
    pub program_count: usize,
    pub programs: Vec<ProgramEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Vst3ParameterFlags {
    pub is_bypass: bool,
    pub is_program_change: bool,
    pub can_automate: bool,
    pub is_read_only: bool,
    pub is_list: bool,
    pub is_hidden: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vst3ParameterInfo {
    pub id: u32,
    pub unit_id: i32,
    pub title: String,
    pub short_title: String,
    pub units: String,
    pub step_count: i32,
    pub default_normalized_value: f64,
    pub flags: Vst3ParameterFlags,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BypassTransitionPhase {
    Active,
    RampingToBypass,
    Bypassed,
    RampingToActive,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoftBypassPolicy {
    pub ramp_duration_ms: f64,
    pub sample_rate_hz: f64,
    pub preserve_tail_on_bypass: bool,
    pub host_fallback_allowed: bool,
}

impl SoftBypassPolicy {
    pub fn ramp_samples(&self) -> Result<usize, Vst3UnitSpecError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(Vst3UnitSpecError::NonPositiveSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.ramp_duration_ms.is_finite()
            || self.ramp_duration_ms < 0.0
            || self.ramp_duration_ms > MAX_RAMP_DURATION_MS
        {
            return Err(Vst3UnitSpecError::InvalidRampDuration {
                duration_ms: self.ramp_duration_ms,
            });
        }
        let samples = (self.sample_rate_hz * self.ramp_duration_ms / 1000.0).round();
        Ok(samples.max(0.0) as usize)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BypassMappingKind {
    PluginNativeUnitBypass,
    PluginNativeAncestorBypass,
    HostSoftBypassFallback,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedBypassMapping {
    pub unit_id: i32,
    pub source_unit_id: Option<i32>,
    pub param_id: Option<u32>,
    pub kind: BypassMappingKind,
    pub ramp_samples: usize,
    pub effective_normalized_value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BypassStateSnapshot {
    pub unit_id: i32,
    pub phase: BypassTransitionPhase,
    pub current_wet_mix: f64,
    pub target_bypassed: bool,
    pub remaining_ramp_samples: usize,
}

impl BypassStateSnapshot {
    pub fn advance_samples(&mut self, samples: usize, total_ramp_samples: usize) {
        if samples == 0 {
            return;
        }
        match self.phase {
            BypassTransitionPhase::Active | BypassTransitionPhase::Bypassed => {}
            BypassTransitionPhase::RampingToBypass => {
                if total_ramp_samples == 0 || samples >= self.remaining_ramp_samples {
                    self.remaining_ramp_samples = 0;
                    self.current_wet_mix = 0.0;
                    self.phase = BypassTransitionPhase::Bypassed;
                } else {
                    self.remaining_ramp_samples -= samples;
                    let ratio = self.remaining_ramp_samples as f64 / total_ramp_samples as f64;
                    self.current_wet_mix = ratio.clamp(MIN_NORMALIZED, MAX_NORMALIZED);
                }
            }
            BypassTransitionPhase::RampingToActive => {
                if total_ramp_samples == 0 || samples >= self.remaining_ramp_samples {
                    self.remaining_ramp_samples = 0;
                    self.current_wet_mix = 1.0;
                    self.phase = BypassTransitionPhase::Active;
                } else {
                    self.remaining_ramp_samples -= samples;
                    let ratio =
                        1.0 - (self.remaining_ramp_samples as f64 / total_ramp_samples as f64);
                    self.current_wet_mix = ratio.clamp(MIN_NORMALIZED, MAX_NORMALIZED);
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProgramChangePlan {
    pub unit_id: i32,
    pub program_list_id: i32,
    pub from_index: Option<usize>,
    pub to_index: usize,
    pub program_name: String,
    pub normalized_value: f64,
    pub mode: ProgramChangeMode,
    pub linked_param_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitHierarchyNode {
    pub unit_id: i32,
    pub parent_unit_id: Option<i32>,
    pub name: String,
    pub depth: usize,
    pub path: Vec<i32>,
    pub program_list_id: Option<i32>,
    pub children: Vec<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopologyAuditSummary {
    pub unit_count: usize,
    pub max_depth: usize,
    pub program_list_count: usize,
    pub total_program_entries: usize,
    pub parameter_count: usize,
    pub native_bypass_unit_count: usize,
    pub linked_program_change_count: usize,
}

#[derive(Debug, Clone)]
pub struct Vst3UnitTopology {
    units: BTreeMap<i32, Vst3UnitInfo>,
    nodes: BTreeMap<i32, UnitHierarchyNode>,
    program_lists: BTreeMap<i32, ProgramListInfo>,
    parameters: BTreeMap<u32, Vst3ParameterInfo>,
    unit_bypass_params: BTreeMap<i32, u32>,
    list_program_params: BTreeMap<i32, u32>,
    active_programs: BTreeMap<i32, usize>,
    bypass_states: BTreeMap<i32, BypassStateSnapshot>,
}

impl Vst3UnitTopology {
    pub fn build(
        units_input: Vec<Vst3UnitInfo>,
        program_lists_input: Vec<ProgramListInfo>,
        parameters_input: Vec<Vst3ParameterInfo>,
    ) -> Result<Self, Vst3UnitSpecError> {
        let mut units = BTreeMap::new();
        for unit in units_input {
            if unit.name.trim().is_empty() {
                return Err(Vst3UnitSpecError::EmptyName {
                    field: format!("unit[{}].name", unit.id),
                });
            }
            if units.contains_key(&unit.id) {
                return Err(Vst3UnitSpecError::DuplicateUnitId { unit_id: unit.id });
            }
            units.insert(unit.id, unit);
        }

        let root = units
            .get(&ROOT_UNIT_ID)
            .ok_or(Vst3UnitSpecError::MissingRootUnit)?;
        if root.parent_unit_id != NO_PARENT_UNIT_ID {
            return Err(Vst3UnitSpecError::InvalidRootUnitParent {
                parent_unit_id: root.parent_unit_id,
            });
        }

        for unit in units.values() {
            if unit.id == ROOT_UNIT_ID {
                continue;
            }
            if !units.contains_key(&unit.parent_unit_id) {
                return Err(Vst3UnitSpecError::MissingParentUnit {
                    unit_id: unit.id,
                    parent_unit_id: unit.parent_unit_id,
                });
            }
        }

        let mut children_map: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
        for unit in units.values() {
            children_map.entry(unit.id).or_default();
            if unit.id != ROOT_UNIT_ID {
                children_map
                    .entry(unit.parent_unit_id)
                    .or_default()
                    .push(unit.id);
            }
        }
        for child_list in children_map.values_mut() {
            child_list.sort_unstable();
        }

        let mut nodes = BTreeMap::new();
        for unit in units.values() {
            let mut visiting = BTreeSet::new();
            let mut rev_path = Vec::new();
            let mut cursor = unit.id;
            loop {
                if !visiting.insert(cursor) {
                    return Err(Vst3UnitSpecError::UnitHierarchyCycle { unit_id: cursor });
                }
                rev_path.push(cursor);
                if rev_path.len() - 1 > MAX_UNIT_DEPTH {
                    return Err(Vst3UnitSpecError::UnitDepthExceeded {
                        unit_id: unit.id,
                        depth: rev_path.len() - 1,
                        max_depth: MAX_UNIT_DEPTH,
                    });
                }
                let info = units
                    .get(&cursor)
                    .ok_or(Vst3UnitSpecError::MissingUnit { unit_id: cursor })?;
                if info.id == ROOT_UNIT_ID {
                    break;
                }
                cursor = info.parent_unit_id;
            }
            rev_path.reverse();
            let depth = rev_path.len() - 1;
            let parent_unit_id = if unit.id == ROOT_UNIT_ID {
                None
            } else {
                Some(unit.parent_unit_id)
            };
            let program_list_id = if unit.program_list_id == NO_PROGRAM_LIST_ID {
                None
            } else {
                Some(unit.program_list_id)
            };
            let children = match children_map.get(&unit.id) {
                Some(list) => list.clone(),
                None => Vec::new(),
            };
            nodes.insert(
                unit.id,
                UnitHierarchyNode {
                    unit_id: unit.id,
                    parent_unit_id,
                    name: unit.name.clone(),
                    depth,
                    path: rev_path,
                    program_list_id,
                    children,
                },
            );
        }

        let mut program_lists = BTreeMap::new();
        for list in program_lists_input {
            if list.id < 0 {
                return Err(Vst3UnitSpecError::InvalidProgramListId { list_id: list.id });
            }
            if list.name.trim().is_empty() {
                return Err(Vst3UnitSpecError::EmptyName {
                    field: format!("program_list[{}].name", list.id),
                });
            }
            if program_lists.contains_key(&list.id) {
                return Err(Vst3UnitSpecError::DuplicateProgramListId { list_id: list.id });
            }
            if list.program_count == 0 || list.programs.is_empty() {
                return Err(Vst3UnitSpecError::EmptyProgramList { list_id: list.id });
            }
            if list.program_count != list.programs.len() {
                return Err(Vst3UnitSpecError::ProgramCountMismatch {
                    list_id: list.id,
                    declared: list.program_count,
                    actual: list.programs.len(),
                });
            }
            for (required, entry) in list.programs.iter().enumerate() {
                if entry.index != required {
                    return Err(Vst3UnitSpecError::ProgramIndexMismatch {
                        list_id: list.id,
                        required,
                        actual: entry.index,
                    });
                }
                if entry.name.trim().is_empty() {
                    return Err(Vst3UnitSpecError::EmptyName {
                        field: format!("program_list[{}].programs[{}].name", list.id, required),
                    });
                }
            }
            program_lists.insert(list.id, list);
        }

        for unit in units.values() {
            if unit.program_list_id != NO_PROGRAM_LIST_ID
                && !program_lists.contains_key(&unit.program_list_id)
            {
                return Err(Vst3UnitSpecError::MissingProgramList {
                    unit_id: unit.id,
                    list_id: unit.program_list_id,
                });
            }
        }

        let mut parameters = BTreeMap::new();
        let mut unit_bypass_params = BTreeMap::new();
        let mut list_program_params = BTreeMap::new();

        for param in parameters_input {
            if param.title.trim().is_empty() {
                return Err(Vst3UnitSpecError::EmptyName {
                    field: format!("parameter[{}].title", param.id),
                });
            }
            if parameters.contains_key(&param.id) {
                return Err(Vst3UnitSpecError::DuplicateParameterId { param_id: param.id });
            }
            let unit =
                units
                    .get(&param.unit_id)
                    .ok_or(Vst3UnitSpecError::MissingParameterUnit {
                        param_id: param.id,
                        unit_id: param.unit_id,
                    })?;
            if !param.default_normalized_value.is_finite()
                || param.default_normalized_value < MIN_NORMALIZED
                || param.default_normalized_value > MAX_NORMALIZED
            {
                return Err(Vst3UnitSpecError::InvalidNormalizedValue {
                    param_id: param.id,
                    value: param.default_normalized_value,
                });
            }

            if param.flags.is_bypass {
                if param.step_count != 1 {
                    return Err(Vst3UnitSpecError::InvalidBypassStepCount {
                        param_id: param.id,
                        step_count: param.step_count,
                    });
                }
                if let Some(&existing_param_id) = unit_bypass_params.get(&param.unit_id) {
                    return Err(Vst3UnitSpecError::DuplicateBypassForUnit {
                        unit_id: param.unit_id,
                        existing_param_id,
                        incoming_param_id: param.id,
                    });
                }
                unit_bypass_params.insert(param.unit_id, param.id);
            }

            if param.flags.is_program_change {
                if unit.program_list_id == NO_PROGRAM_LIST_ID {
                    return Err(Vst3UnitSpecError::InvalidProgramChangeParam {
                        param_id: param.id,
                        unit_id: param.unit_id,
                    });
                }
                if let Some(&existing_param_id) = list_program_params.get(&unit.program_list_id) {
                    return Err(Vst3UnitSpecError::MultipleProgramListParams {
                        list_id: unit.program_list_id,
                        existing_param_id,
                        incoming_param_id: param.id,
                    });
                }
                list_program_params.insert(unit.program_list_id, param.id);
            }

            parameters.insert(param.id, param);
        }

        let mut active_programs = BTreeMap::new();
        for &list_id in program_lists.keys() {
            active_programs.insert(list_id, 0);
        }

        let mut bypass_states = BTreeMap::new();
        for &unit_id in units.keys() {
            bypass_states.insert(
                unit_id,
                BypassStateSnapshot {
                    unit_id,
                    phase: BypassTransitionPhase::Active,
                    current_wet_mix: 1.0,
                    target_bypassed: false,
                    remaining_ramp_samples: 0,
                },
            );
        }

        Ok(Self {
            units,
            nodes,
            program_lists,
            parameters,
            unit_bypass_params,
            list_program_params,
            active_programs,
            bypass_states,
        })
    }

    pub fn unit_node(&self, unit_id: i32) -> Option<&UnitHierarchyNode> {
        self.nodes.get(&unit_id)
    }

    pub fn program_list(&self, list_id: i32) -> Option<&ProgramListInfo> {
        self.program_lists.get(&list_id)
    }

    pub fn parameter(&self, param_id: u32) -> Option<&Vst3ParameterInfo> {
        self.parameters.get(&param_id)
    }

    pub fn bypass_state(&self, unit_id: i32) -> Option<&BypassStateSnapshot> {
        self.bypass_states.get(&unit_id)
    }

    pub fn active_program_index(&self, list_id: i32) -> Option<usize> {
        self.active_programs.get(&list_id).copied()
    }

    pub fn subtree_units(&self, unit_id: i32) -> Vec<i32> {
        let mut result = Vec::new();
        let mut stack = Vec::new();
        if self.nodes.contains_key(&unit_id) {
            stack.push(unit_id);
        }
        while let Some(current) = stack.pop() {
            result.push(current);
            if let Some(node) = self.nodes.get(&current) {
                for &child in node.children.iter().rev() {
                    stack.push(child);
                }
            }
        }
        result
    }

    pub fn parameters_for_unit(
        &self,
        unit_id: i32,
        include_descendants: bool,
    ) -> Vec<&Vst3ParameterInfo> {
        let target_units: BTreeSet<i32> = if include_descendants {
            self.subtree_units(unit_id).into_iter().collect()
        } else if self.nodes.contains_key(&unit_id) {
            let mut set = BTreeSet::new();
            set.insert(unit_id);
            set
        } else {
            BTreeSet::new()
        };

        self.parameters
            .values()
            .filter(|param| target_units.contains(&param.unit_id))
            .collect()
    }

    pub fn resolve_bypass_mapping(
        &self,
        unit_id: i32,
        policy: &SoftBypassPolicy,
    ) -> Result<ResolvedBypassMapping, Vst3UnitSpecError> {
        if !self.nodes.contains_key(&unit_id) {
            return Err(Vst3UnitSpecError::MissingUnit { unit_id });
        }
        let ramp_samples = policy.ramp_samples()?;
        let state = self
            .bypass_states
            .get(&unit_id)
            .ok_or(Vst3UnitSpecError::MissingUnit { unit_id })?;
        let effective_normalized_value = Self::bypass_bool_to_normalized(state.target_bypassed);

        if let Some(&param_id) = self.unit_bypass_params.get(&unit_id) {
            return Ok(ResolvedBypassMapping {
                unit_id,
                source_unit_id: Some(unit_id),
                param_id: Some(param_id),
                kind: BypassMappingKind::PluginNativeUnitBypass,
                ramp_samples,
                effective_normalized_value,
            });
        }

        let mut cursor = self
            .nodes
            .get(&unit_id)
            .and_then(|node| node.parent_unit_id);
        while let Some(ancestor_id) = cursor {
            if let Some(&param_id) = self.unit_bypass_params.get(&ancestor_id) {
                return Ok(ResolvedBypassMapping {
                    unit_id,
                    source_unit_id: Some(ancestor_id),
                    param_id: Some(param_id),
                    kind: BypassMappingKind::PluginNativeAncestorBypass,
                    ramp_samples,
                    effective_normalized_value,
                });
            }
            cursor = self
                .nodes
                .get(&ancestor_id)
                .and_then(|node| node.parent_unit_id);
        }

        if policy.host_fallback_allowed {
            return Ok(ResolvedBypassMapping {
                unit_id,
                source_unit_id: None,
                param_id: None,
                kind: BypassMappingKind::HostSoftBypassFallback,
                ramp_samples,
                effective_normalized_value,
            });
        }

        Err(Vst3UnitSpecError::HostFallbackDisabled { unit_id })
    }

    pub fn apply_bypass_request(
        &mut self,
        unit_id: i32,
        target_bypassed: bool,
        policy: &SoftBypassPolicy,
    ) -> Result<BypassStateSnapshot, Vst3UnitSpecError> {
        let mapping = self.resolve_bypass_mapping(unit_id, policy)?;
        let snapshot = self
            .bypass_states
            .get_mut(&unit_id)
            .ok_or(Vst3UnitSpecError::MissingUnit { unit_id })?;

        snapshot.target_bypassed = target_bypassed;
        if mapping.ramp_samples == 0 {
            snapshot.remaining_ramp_samples = 0;
            if target_bypassed {
                snapshot.current_wet_mix = 0.0;
                snapshot.phase = BypassTransitionPhase::Bypassed;
            } else {
                snapshot.current_wet_mix = 1.0;
                snapshot.phase = BypassTransitionPhase::Active;
            }
        } else if target_bypassed {
            snapshot.remaining_ramp_samples =
                (snapshot.current_wet_mix * mapping.ramp_samples as f64).round() as usize;
            if snapshot.remaining_ramp_samples == 0 {
                snapshot.current_wet_mix = 0.0;
                snapshot.phase = BypassTransitionPhase::Bypassed;
            } else {
                snapshot.phase = BypassTransitionPhase::RampingToBypass;
            }
        } else {
            let dry_fraction =
                (1.0 - snapshot.current_wet_mix).clamp(MIN_NORMALIZED, MAX_NORMALIZED);
            snapshot.remaining_ramp_samples =
                (dry_fraction * mapping.ramp_samples as f64).round() as usize;
            if snapshot.remaining_ramp_samples == 0 {
                snapshot.current_wet_mix = 1.0;
                snapshot.phase = BypassTransitionPhase::Active;
            } else {
                snapshot.phase = BypassTransitionPhase::RampingToActive;
            }
        }

        Ok(snapshot.clone())
    }

    pub fn advance_bypass_ramp(
        &mut self,
        unit_id: i32,
        samples: usize,
        policy: &SoftBypassPolicy,
    ) -> Result<BypassStateSnapshot, Vst3UnitSpecError> {
        if !self.nodes.contains_key(&unit_id) {
            return Err(Vst3UnitSpecError::MissingUnit { unit_id });
        }
        let total_ramp_samples = policy.ramp_samples()?;
        let snapshot = self
            .bypass_states
            .get_mut(&unit_id)
            .ok_or(Vst3UnitSpecError::MissingUnit { unit_id })?;
        snapshot.advance_samples(samples, total_ramp_samples);
        Ok(snapshot.clone())
    }

    pub fn plan_program_change(
        &self,
        unit_id: i32,
        target_index: usize,
        mode: ProgramChangeMode,
    ) -> Result<ProgramChangePlan, Vst3UnitSpecError> {
        let unit = self
            .units
            .get(&unit_id)
            .ok_or(Vst3UnitSpecError::MissingUnit { unit_id })?;
        if unit.program_list_id == NO_PROGRAM_LIST_ID {
            return Err(Vst3UnitSpecError::UnitHasNoProgramList { unit_id });
        }
        let list = self.program_lists.get(&unit.program_list_id).ok_or(
            Vst3UnitSpecError::MissingProgramList {
                unit_id,
                list_id: unit.program_list_id,
            },
        )?;
        let entry =
            list.programs
                .get(target_index)
                .ok_or(Vst3UnitSpecError::ProgramIndexOutOfRange {
                    list_id: list.id,
                    index: target_index,
                    count: list.program_count,
                })?;
        let normalized_value = Self::program_index_to_normalized(list, target_index)?;
        let linked_param_id = self.list_program_params.get(&list.id).copied();
        let from_index = self.active_programs.get(&list.id).copied();

        Ok(ProgramChangePlan {
            unit_id,
            program_list_id: list.id,
            from_index,
            to_index: target_index,
            program_name: entry.name.clone(),
            normalized_value,
            mode,
            linked_param_id,
        })
    }

    pub fn apply_program_change(
        &mut self,
        unit_id: i32,
        target_index: usize,
        mode: ProgramChangeMode,
    ) -> Result<ProgramChangePlan, Vst3UnitSpecError> {
        let plan = self.plan_program_change(unit_id, target_index, mode)?;
        self.active_programs
            .insert(plan.program_list_id, plan.to_index);
        Ok(plan)
    }

    pub fn normalized_to_program_index(
        list: &ProgramListInfo,
        normalized: f64,
    ) -> Result<usize, Vst3UnitSpecError> {
        if list.program_count == 0 {
            return Err(Vst3UnitSpecError::EmptyProgramList { list_id: list.id });
        }
        if !normalized.is_finite() || normalized < MIN_NORMALIZED || normalized > MAX_NORMALIZED {
            return Err(Vst3UnitSpecError::InvalidNormalizedValue {
                param_id: 0,
                value: normalized,
            });
        }
        if list.program_count == 1 {
            return Ok(0);
        }
        let max_index = (list.program_count - 1) as f64;
        let scaled = (normalized * list.program_count as f64)
            .floor()
            .min(max_index);
        Ok(scaled as usize)
    }

    pub fn program_index_to_normalized(
        list: &ProgramListInfo,
        index: usize,
    ) -> Result<f64, Vst3UnitSpecError> {
        if list.program_count == 0 {
            return Err(Vst3UnitSpecError::EmptyProgramList { list_id: list.id });
        }
        if index >= list.program_count {
            return Err(Vst3UnitSpecError::ProgramIndexOutOfRange {
                list_id: list.id,
                index,
                count: list.program_count,
            });
        }
        if list.program_count == 1 {
            return Ok(0.0);
        }
        Ok(index as f64 / (list.program_count - 1) as f64)
    }

    pub fn normalized_to_bypass_bool(
        param_id: u32,
        normalized: f64,
    ) -> Result<bool, Vst3UnitSpecError> {
        if !normalized.is_finite() || normalized < MIN_NORMALIZED || normalized > MAX_NORMALIZED {
            return Err(Vst3UnitSpecError::InvalidNormalizedValue {
                param_id,
                value: normalized,
            });
        }
        Ok(normalized >= BYPASS_THRESHOLD)
    }

    pub fn bypass_bool_to_normalized(bypassed: bool) -> f64 {
        if bypassed { 1.0 } else { 0.0 }
    }

    pub fn audit_summary(&self) -> TopologyAuditSummary {
        let max_depth = match self.nodes.values().map(|n| n.depth).max() {
            Some(depth) => depth,
            None => 0,
        };
        let total_program_entries = self.program_lists.values().map(|l| l.program_count).sum();
        TopologyAuditSummary {
            unit_count: self.units.len(),
            max_depth,
            program_list_count: self.program_lists.len(),
            total_program_entries,
            parameter_count: self.parameters.len(),
            native_bypass_unit_count: self.unit_bypass_params.len(),
            linked_program_change_count: self.list_program_params.len(),
        }
    }
}

#[cfg(test)]
mod tests;
