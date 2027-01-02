use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const ROOT_UNIT_RAW_ID: i32 = 0;
const NO_PARENT_UNIT_RAW_ID: i32 = -1;
const NO_PROGRAM_LIST_RAW_ID: i32 = -1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnitId(pub i32);

impl UnitId {
    pub fn root() -> Self {
        Self(ROOT_UNIT_RAW_ID)
    }

    pub fn no_parent() -> Self {
        Self(NO_PARENT_UNIT_RAW_ID)
    }

    pub fn is_root(self) -> bool {
        self.0 == ROOT_UNIT_RAW_ID
    }

    pub fn is_no_parent(self) -> bool {
        self.0 == NO_PARENT_UNIT_RAW_ID
    }

    pub fn is_valid(self) -> bool {
        self.0 >= ROOT_UNIT_RAW_ID
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProgramListId(pub i32);

impl ProgramListId {
    pub fn none() -> Self {
        Self(NO_PROGRAM_LIST_RAW_ID)
    }

    pub fn is_none(self) -> bool {
        self.0 == NO_PROGRAM_LIST_RAW_ID
    }

    pub fn is_valid(self) -> bool {
        self.0 >= 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParamId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProgramIndex(pub i32);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitInfo {
    pub id: UnitId,
    pub parent_unit_id: UnitId,
    pub name: String,
    pub program_list_id: ProgramListId,
}

impl UnitInfo {
    pub fn new(
        id: UnitId,
        parent_unit_id: UnitId,
        name: impl Into<String>,
        program_list_id: ProgramListId,
    ) -> Self {
        Self {
            id,
            parent_unit_id,
            name: name.into(),
            program_list_id,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramInfo {
    pub index: ProgramIndex,
    pub name: String,
    pub attributes: BTreeMap<String, String>,
}

impl ProgramInfo {
    pub fn new(index: ProgramIndex, name: impl Into<String>) -> Self {
        Self {
            index,
            name: name.into(),
            attributes: BTreeMap::new(),
        }
    }

    pub fn with_attribute(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.attributes.insert(key.into(), value.into());
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramListInfo {
    pub id: ProgramListId,
    pub name: String,
    pub program_count: usize,
    pub programs: Vec<ProgramInfo>,
}

impl ProgramListInfo {
    pub fn new(
        id: ProgramListId,
        name: impl Into<String>,
        program_count: usize,
        programs: Vec<ProgramInfo>,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            program_count,
            programs,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitSyncPolicy {
    pub max_depth: usize,
    pub max_units: usize,
    pub max_program_lists: usize,
    pub max_programs_per_list: usize,
    pub require_root_unit: bool,
    pub allow_empty_program_list: bool,
    pub allow_shared_program_list: bool,
    pub require_contiguous_program_indices: bool,
    pub allow_hot_refresh_downgrade: bool,
}

impl Default for UnitSyncPolicy {
    fn default() -> Self {
        Self {
            max_depth: 16,
            max_units: 4096,
            max_program_lists: 1024,
            max_programs_per_list: 16384,
            require_root_unit: true,
            allow_empty_program_list: false,
            allow_shared_program_list: true,
            require_contiguous_program_indices: true,
            allow_hot_refresh_downgrade: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitProgramSnapshot {
    pub revision: u64,
    pub units: BTreeMap<UnitId, UnitInfo>,
    pub program_lists: BTreeMap<ProgramListId, ProgramListInfo>,
    pub param_to_unit: BTreeMap<ParamId, UnitId>,
    pub active_program_by_list: BTreeMap<ProgramListId, ProgramIndex>,
    pub selected_unit_id: UnitId,
}

impl UnitProgramSnapshot {
    pub fn new(revision: u64) -> Self {
        Self {
            revision,
            units: BTreeMap::new(),
            program_lists: BTreeMap::new(),
            param_to_unit: BTreeMap::new(),
            active_program_by_list: BTreeMap::new(),
            selected_unit_id: UnitId::root(),
        }
    }

    pub fn bind_unit(&mut self, unit: UnitInfo) {
        self.units.insert(unit.id, unit);
    }

    pub fn bind_program_list(&mut self, list: ProgramListInfo) {
        self.program_lists.insert(list.id, list);
    }

    pub fn bind_param_to_unit(&mut self, param_id: ParamId, unit_id: UnitId) {
        self.param_to_unit.insert(param_id, unit_id);
    }

    pub fn set_active_program(&mut self, list_id: ProgramListId, index: ProgramIndex) {
        self.active_program_by_list.insert(list_id, index);
    }

    pub fn select_unit(&mut self, unit_id: UnitId) {
        self.selected_unit_id = unit_id;
    }

    pub fn units_bound_to_program_list(&self, list_id: ProgramListId) -> Vec<UnitId> {
        self.units
            .iter()
            .filter_map(|(unit_id, info)| {
                if info.program_list_id == list_id {
                    Some(*unit_id)
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn params_in_unit(&self, unit_id: UnitId) -> Vec<ParamId> {
        self.param_to_unit
            .iter()
            .filter_map(|(param_id, mapped_unit)| {
                if *mapped_unit == unit_id {
                    Some(*param_id)
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn params_in_subtree(&self, root_unit_id: UnitId) -> Result<Vec<ParamId>, UnitSyncError> {
        if !self.units.contains_key(&root_unit_id) {
            return Err(UnitSyncError::SelectedUnitNotFound {
                unit_id: root_unit_id.0,
            });
        }
        let children_map = build_unit_children_map(self);
        let mut visited = BTreeSet::new();
        let mut stack = vec![root_unit_id];
        while let Some(current) = stack.pop() {
            if !visited.insert(current) {
                return Err(UnitSyncError::UnitCycleDetected { unit_id: current.0 });
            }
            if let Some(children) = children_map.get(&current) {
                for child in children {
                    stack.push(*child);
                }
            }
        }
        let params = self
            .param_to_unit
            .iter()
            .filter_map(|(param_id, unit_id)| {
                if visited.contains(unit_id) {
                    Some(*param_id)
                } else {
                    None
                }
            })
            .collect();
        Ok(params)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum HotRefreshChangeKind {
    UnitAdded,
    UnitRemoved,
    UnitReparented,
    UnitRenamed,
    UnitProgramListRebound,
    ProgramListAdded,
    ProgramListRemoved,
    ProgramListCountChanged,
    ProgramRenamed,
    ProgramAttributeChanged,
    ParamUnitRebound,
    ActiveProgramClamped,
    SelectedUnitFallback,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotRefreshChange {
    pub kind: HotRefreshChangeKind,
    pub target_id: i64,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotRefreshReport {
    pub from_revision: u64,
    pub to_revision: u64,
    pub changes: Vec<HotRefreshChange>,
    pub clamped_active_programs: BTreeMap<ProgramListId, ProgramIndex>,
    pub resolved_selected_unit: UnitId,
    pub requires_host_resync: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnitSyncError {
    InvalidUnitId {
        unit_id: i32,
    },
    EmptyUnitName {
        unit_id: i32,
    },
    UnitKeyMismatch {
        key: i32,
        unit_id: i32,
    },
    UnitCountLimitExceeded {
        actual: usize,
        limit: usize,
    },
    MissingRootUnit,
    InvalidRootParent {
        parent_id: i32,
    },
    MissingParentUnit {
        unit_id: i32,
        parent_id: i32,
    },
    UnitCycleDetected {
        unit_id: i32,
    },
    UnitDepthLimitExceeded {
        unit_id: i32,
        depth: usize,
        limit: usize,
    },
    InvalidProgramListId {
        list_id: i32,
    },
    EmptyProgramListName {
        list_id: i32,
    },
    ProgramListKeyMismatch {
        key: i32,
        list_id: i32,
    },
    ProgramListCountLimitExceeded {
        actual: usize,
        limit: usize,
    },
    ProgramsPerListLimitExceeded {
        list_id: i32,
        actual: usize,
        limit: usize,
    },
    ProgramCountMismatch {
        list_id: i32,
        declared: usize,
        actual: usize,
    },
    EmptyProgramListNotAllowed {
        list_id: i32,
    },
    ProgramIndexOutOfRange {
        list_id: i32,
        index: i32,
        count: usize,
    },
    DuplicateProgramIndex {
        list_id: i32,
        index: i32,
    },
    NonContiguousProgramIndex {
        list_id: i32,
        expected: i32,
        actual: i32,
    },
    EmptyProgramName {
        list_id: i32,
        index: i32,
    },
    MissingBoundProgramList {
        unit_id: i32,
        list_id: i32,
    },
    SharedProgramListNotAllowed {
        list_id: i32,
        first_unit_id: i32,
        second_unit_id: i32,
    },
    ParamBoundToUnknownUnit {
        param_id: u32,
        unit_id: i32,
    },
    SelectedUnitNotFound {
        unit_id: i32,
    },
    ActiveProgramListNotFound {
        list_id: i32,
    },
    ActiveProgramIndexOutOfRange {
        list_id: i32,
        index: i32,
        count: usize,
    },
    RevisionNotMonotonic {
        previous: u64,
        next: u64,
    },
}

impl fmt::Display for UnitSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUnitId { unit_id } => {
                write!(f, "单元编号无效：{unit_id}，必须大于或等于 0")
            }
            Self::EmptyUnitName { unit_id } => {
                write!(f, "单元 {unit_id} 的名称不能为空")
            }
            Self::UnitKeyMismatch { key, unit_id } => {
                write!(f, "单元索引键 {key} 与单元内部编号 {unit_id} 不一致")
            }
            Self::UnitCountLimitExceeded { actual, limit } => {
                write!(f, "单元总数 {actual} 超出策略上限 {limit}")
            }
            Self::MissingRootUnit => {
                write!(f, "缺少编号为 0 的根单元")
            }
            Self::InvalidRootParent { parent_id } => {
                write!(f, "根单元的父级编号必须为 -1，当前为 {parent_id}")
            }
            Self::MissingParentUnit { unit_id, parent_id } => {
                write!(f, "单元 {unit_id} 引用的父单元 {parent_id} 不存在")
            }
            Self::UnitCycleDetected { unit_id } => {
                write!(f, "单元层级树存在循环引用，涉及单元 {unit_id}")
            }
            Self::UnitDepthLimitExceeded {
                unit_id,
                depth,
                limit,
            } => {
                write!(f, "单元 {unit_id} 的层级深度 {depth} 超出上限 {limit}")
            }
            Self::InvalidProgramListId { list_id } => {
                write!(f, "预设程序列表编号无效：{list_id}，必须大于或等于 0")
            }
            Self::EmptyProgramListName { list_id } => {
                write!(f, "预设程序列表 {list_id} 的名称不能为空")
            }
            Self::ProgramListKeyMismatch { key, list_id } => {
                write!(f, "预设程序列表索引键 {key} 与内部编号 {list_id} 不一致")
            }
            Self::ProgramListCountLimitExceeded { actual, limit } => {
                write!(f, "预设程序列表总数 {actual} 超出策略上限 {limit}")
            }
            Self::ProgramsPerListLimitExceeded {
                list_id,
                actual,
                limit,
            } => {
                write!(
                    f,
                    "预设程序列表 {list_id} 的条目数 {actual} 超出上限 {limit}"
                )
            }
            Self::ProgramCountMismatch {
                list_id,
                declared,
                actual,
            } => {
                write!(
                    f,
                    "预设程序列表 {list_id} 声明数量为 {declared}，实际条目数为 {actual}"
                )
            }
            Self::EmptyProgramListNotAllowed { list_id } => {
                write!(f, "当前策略禁止空预设程序列表：{list_id}")
            }
            Self::ProgramIndexOutOfRange {
                list_id,
                index,
                count,
            } => {
                write!(
                    f,
                    "预设程序列表 {list_id} 中程序索引 {index} 越界，有效范围为 0..{count}"
                )
            }
            Self::DuplicateProgramIndex { list_id, index } => {
                write!(f, "预设程序列表 {list_id} 存在重复的程序索引 {index}")
            }
            Self::NonContiguousProgramIndex {
                list_id,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "预设程序列表 {list_id} 程序索引不连续，期望 {expected}，实际 {actual}"
                )
            }
            Self::EmptyProgramName { list_id, index } => {
                write!(
                    f,
                    "预设程序列表 {list_id} 中索引 {index} 的程序名称不能为空"
                )
            }
            Self::MissingBoundProgramList { unit_id, list_id } => {
                write!(f, "单元 {unit_id} 绑定的预设程序列表 {list_id} 不存在")
            }
            Self::SharedProgramListNotAllowed {
                list_id,
                first_unit_id,
                second_unit_id,
            } => {
                write!(
                    f,
                    "当前策略禁止多个单元共享预设程序列表 {list_id}：{first_unit_id} 与 {second_unit_id}"
                )
            }
            Self::ParamBoundToUnknownUnit { param_id, unit_id } => {
                write!(f, "参数 {param_id} 绑定的目标单元 {unit_id} 不存在")
            }
            Self::SelectedUnitNotFound { unit_id } => {
                write!(f, "当前选中的单元 {unit_id} 不存在")
            }
            Self::ActiveProgramListNotFound { list_id } => {
                write!(f, "激活程序状态引用的预设程序列表 {list_id} 不存在")
            }
            Self::ActiveProgramIndexOutOfRange {
                list_id,
                index,
                count,
            } => {
                write!(
                    f,
                    "预设程序列表 {list_id} 的激活程序索引 {index} 越界，有效范围为 0..{count}"
                )
            }
            Self::RevisionNotMonotonic { previous, next } => {
                write!(
                    f,
                    "热刷新修订号未单调递增：上一修订号 {previous}，目标修订号 {next}"
                )
            }
        }
    }
}

impl Error for UnitSyncError {}

pub fn build_unit_children_map(snapshot: &UnitProgramSnapshot) -> BTreeMap<UnitId, Vec<UnitId>> {
    let mut children: BTreeMap<UnitId, Vec<UnitId>> = BTreeMap::new();
    for (unit_id, info) in &snapshot.units {
        if !info.parent_unit_id.is_no_parent() {
            children
                .entry(info.parent_unit_id)
                .or_default()
                .push(*unit_id);
        }
    }
    children
}

pub fn compute_unit_depth(
    units: &BTreeMap<UnitId, UnitInfo>,
    unit_id: UnitId,
    max_depth: usize,
) -> Result<usize, UnitSyncError> {
    let mut current = unit_id;
    let mut depth = 0usize;
    let mut visited = BTreeSet::new();
    loop {
        if !visited.insert(current) {
            return Err(UnitSyncError::UnitCycleDetected { unit_id: current.0 });
        }
        let info = match units.get(&current) {
            Some(value) => value,
            None => {
                return Err(UnitSyncError::SelectedUnitNotFound { unit_id: current.0 });
            }
        };
        if info.parent_unit_id.is_no_parent() {
            if depth > max_depth {
                return Err(UnitSyncError::UnitDepthLimitExceeded {
                    unit_id: unit_id.0,
                    depth,
                    limit: max_depth,
                });
            }
            return Ok(depth);
        }
        if !units.contains_key(&info.parent_unit_id) {
            return Err(UnitSyncError::MissingParentUnit {
                unit_id: current.0,
                parent_id: info.parent_unit_id.0,
            });
        }
        depth = depth.saturating_add(1);
        if depth > max_depth {
            return Err(UnitSyncError::UnitDepthLimitExceeded {
                unit_id: unit_id.0,
                depth,
                limit: max_depth,
            });
        }
        current = info.parent_unit_id;
    }
}

pub fn resolve_unit_path(
    snapshot: &UnitProgramSnapshot,
    unit_id: UnitId,
) -> Result<Vec<UnitId>, UnitSyncError> {
    let mut path = Vec::new();
    let mut visited = BTreeSet::new();
    let mut current = unit_id;
    loop {
        if !visited.insert(current) {
            return Err(UnitSyncError::UnitCycleDetected { unit_id: current.0 });
        }
        let info = match snapshot.units.get(&current) {
            Some(value) => value,
            None => {
                return Err(UnitSyncError::SelectedUnitNotFound { unit_id: current.0 });
            }
        };
        path.push(current);
        if info.parent_unit_id.is_no_parent() {
            break;
        }
        if !snapshot.units.contains_key(&info.parent_unit_id) {
            return Err(UnitSyncError::MissingParentUnit {
                unit_id: current.0,
                parent_id: info.parent_unit_id.0,
            });
        }
        current = info.parent_unit_id;
    }
    path.reverse();
    Ok(path)
}

fn validate_program_lists(
    snapshot: &UnitProgramSnapshot,
    policy: &UnitSyncPolicy,
) -> Result<(), UnitSyncError> {
    if snapshot.program_lists.len() > policy.max_program_lists {
        return Err(UnitSyncError::ProgramListCountLimitExceeded {
            actual: snapshot.program_lists.len(),
            limit: policy.max_program_lists,
        });
    }

    for (key, list) in &snapshot.program_lists {
        if !key.is_valid() {
            return Err(UnitSyncError::InvalidProgramListId { list_id: key.0 });
        }
        if *key != list.id {
            return Err(UnitSyncError::ProgramListKeyMismatch {
                key: key.0,
                list_id: list.id.0,
            });
        }
        if list.name.trim().is_empty() {
            return Err(UnitSyncError::EmptyProgramListName { list_id: list.id.0 });
        }
        if list.program_count > policy.max_programs_per_list {
            return Err(UnitSyncError::ProgramsPerListLimitExceeded {
                list_id: list.id.0,
                actual: list.program_count,
                limit: policy.max_programs_per_list,
            });
        }
        if list.program_count != list.programs.len() {
            return Err(UnitSyncError::ProgramCountMismatch {
                list_id: list.id.0,
                declared: list.program_count,
                actual: list.programs.len(),
            });
        }
        if list.program_count == 0 && !policy.allow_empty_program_list {
            return Err(UnitSyncError::EmptyProgramListNotAllowed { list_id: list.id.0 });
        }

        let mut seen_indices = BTreeSet::new();
        for (pos, program) in list.programs.iter().enumerate() {
            if program.index.0 < 0 || (program.index.0 as usize) >= list.program_count {
                return Err(UnitSyncError::ProgramIndexOutOfRange {
                    list_id: list.id.0,
                    index: program.index.0,
                    count: list.program_count,
                });
            }
            if !seen_indices.insert(program.index) {
                return Err(UnitSyncError::DuplicateProgramIndex {
                    list_id: list.id.0,
                    index: program.index.0,
                });
            }
            if policy.require_contiguous_program_indices {
                let expected = pos as i32;
                if program.index.0 != expected {
                    return Err(UnitSyncError::NonContiguousProgramIndex {
                        list_id: list.id.0,
                        expected,
                        actual: program.index.0,
                    });
                }
            }
            if program.name.trim().is_empty() {
                return Err(UnitSyncError::EmptyProgramName {
                    list_id: list.id.0,
                    index: program.index.0,
                });
            }
        }
    }

    Ok(())
}

fn validate_units(
    snapshot: &UnitProgramSnapshot,
    policy: &UnitSyncPolicy,
) -> Result<(), UnitSyncError> {
    if snapshot.units.len() > policy.max_units {
        return Err(UnitSyncError::UnitCountLimitExceeded {
            actual: snapshot.units.len(),
            limit: policy.max_units,
        });
    }

    if policy.require_root_unit {
        let root = match snapshot.units.get(&UnitId::root()) {
            Some(info) => info,
            None => return Err(UnitSyncError::MissingRootUnit),
        };
        if !root.parent_unit_id.is_no_parent() {
            return Err(UnitSyncError::InvalidRootParent {
                parent_id: root.parent_unit_id.0,
            });
        }
    }

    let mut list_owner: BTreeMap<ProgramListId, UnitId> = BTreeMap::new();

    for (key, unit) in &snapshot.units {
        if !key.is_valid() {
            return Err(UnitSyncError::InvalidUnitId { unit_id: key.0 });
        }
        if *key != unit.id {
            return Err(UnitSyncError::UnitKeyMismatch {
                key: key.0,
                unit_id: unit.id.0,
            });
        }
        if unit.name.trim().is_empty() {
            return Err(UnitSyncError::EmptyUnitName { unit_id: unit.id.0 });
        }
        if unit.id.is_root() && !unit.parent_unit_id.is_no_parent() {
            return Err(UnitSyncError::InvalidRootParent {
                parent_id: unit.parent_unit_id.0,
            });
        }
        if !unit.program_list_id.is_none() {
            if !snapshot.program_lists.contains_key(&unit.program_list_id) {
                return Err(UnitSyncError::MissingBoundProgramList {
                    unit_id: unit.id.0,
                    list_id: unit.program_list_id.0,
                });
            }
            if let Some(first_unit_id) = list_owner.get(&unit.program_list_id) {
                if !policy.allow_shared_program_list {
                    return Err(UnitSyncError::SharedProgramListNotAllowed {
                        list_id: unit.program_list_id.0,
                        first_unit_id: first_unit_id.0,
                        second_unit_id: unit.id.0,
                    });
                }
            } else {
                list_owner.insert(unit.program_list_id, unit.id);
            }
        }
    }

    for unit_id in snapshot.units.keys() {
        let _ = compute_unit_depth(&snapshot.units, *unit_id, policy.max_depth)?;
    }

    Ok(())
}

fn validate_bindings(snapshot: &UnitProgramSnapshot) -> Result<(), UnitSyncError> {
    for (param_id, unit_id) in &snapshot.param_to_unit {
        if !snapshot.units.contains_key(unit_id) {
            return Err(UnitSyncError::ParamBoundToUnknownUnit {
                param_id: param_id.0,
                unit_id: unit_id.0,
            });
        }
    }

    if !snapshot.units.is_empty() && !snapshot.units.contains_key(&snapshot.selected_unit_id) {
        return Err(UnitSyncError::SelectedUnitNotFound {
            unit_id: snapshot.selected_unit_id.0,
        });
    }

    for (list_id, program_index) in &snapshot.active_program_by_list {
        let list = match snapshot.program_lists.get(list_id) {
            Some(value) => value,
            None => {
                return Err(UnitSyncError::ActiveProgramListNotFound { list_id: list_id.0 });
            }
        };
        if list.program_count > 0
            && (program_index.0 < 0 || (program_index.0 as usize) >= list.program_count)
        {
            return Err(UnitSyncError::ActiveProgramIndexOutOfRange {
                list_id: list_id.0,
                index: program_index.0,
                count: list.program_count,
            });
        }
        if list.program_count == 0 && program_index.0 != 0 {
            return Err(UnitSyncError::ActiveProgramIndexOutOfRange {
                list_id: list_id.0,
                index: program_index.0,
                count: 0,
            });
        }
    }

    Ok(())
}

pub fn validate_snapshot(
    snapshot: &UnitProgramSnapshot,
    policy: &UnitSyncPolicy,
) -> Result<(), UnitSyncError> {
    validate_program_lists(snapshot, policy)?;
    validate_units(snapshot, policy)?;
    validate_bindings(snapshot)?;
    Ok(())
}

fn diff_units(
    previous: &UnitProgramSnapshot,
    next: &UnitProgramSnapshot,
    changes: &mut Vec<HotRefreshChange>,
) {
    for (unit_id, old_unit) in &previous.units {
        match next.units.get(unit_id) {
            None => {
                changes.push(HotRefreshChange {
                    kind: HotRefreshChangeKind::UnitRemoved,
                    target_id: i64::from(unit_id.0),
                    detail: format!("移除单元：{}", old_unit.name),
                });
            }
            Some(new_unit) => {
                if old_unit.parent_unit_id != new_unit.parent_unit_id {
                    changes.push(HotRefreshChange {
                        kind: HotRefreshChangeKind::UnitReparented,
                        target_id: i64::from(unit_id.0),
                        detail: format!(
                            "父单元变更：{} -> {}",
                            old_unit.parent_unit_id.0, new_unit.parent_unit_id.0
                        ),
                    });
                }
                if old_unit.name != new_unit.name {
                    changes.push(HotRefreshChange {
                        kind: HotRefreshChangeKind::UnitRenamed,
                        target_id: i64::from(unit_id.0),
                        detail: format!("单元重命名：{} -> {}", old_unit.name, new_unit.name),
                    });
                }
                if old_unit.program_list_id != new_unit.program_list_id {
                    changes.push(HotRefreshChange {
                        kind: HotRefreshChangeKind::UnitProgramListRebound,
                        target_id: i64::from(unit_id.0),
                        detail: format!(
                            "预设列表重绑定：{} -> {}",
                            old_unit.program_list_id.0, new_unit.program_list_id.0
                        ),
                    });
                }
            }
        }
    }

    for (unit_id, new_unit) in &next.units {
        if !previous.units.contains_key(unit_id) {
            changes.push(HotRefreshChange {
                kind: HotRefreshChangeKind::UnitAdded,
                target_id: i64::from(unit_id.0),
                detail: format!("新增单元：{}", new_unit.name),
            });
        }
    }
}

fn diff_program_lists(
    previous: &UnitProgramSnapshot,
    next: &UnitProgramSnapshot,
    changes: &mut Vec<HotRefreshChange>,
) {
    for (list_id, old_list) in &previous.program_lists {
        match next.program_lists.get(list_id) {
            None => {
                changes.push(HotRefreshChange {
                    kind: HotRefreshChangeKind::ProgramListRemoved,
                    target_id: i64::from(list_id.0),
                    detail: format!("移除预设程序列表：{}", old_list.name),
                });
            }
            Some(new_list) => {
                if old_list.program_count != new_list.program_count {
                    changes.push(HotRefreshChange {
                        kind: HotRefreshChangeKind::ProgramListCountChanged,
                        target_id: i64::from(list_id.0),
                        detail: format!(
                            "预设数量变更：{} -> {}",
                            old_list.program_count, new_list.program_count
                        ),
                    });
                }
                let old_programs: BTreeMap<ProgramIndex, &ProgramInfo> = old_list
                    .programs
                    .iter()
                    .map(|item| (item.index, item))
                    .collect();
                for new_program in &new_list.programs {
                    if let Some(old_program) = old_programs.get(&new_program.index) {
                        if old_program.name != new_program.name {
                            changes.push(HotRefreshChange {
                                kind: HotRefreshChangeKind::ProgramRenamed,
                                target_id: i64::from(list_id.0),
                                detail: format!(
                                    "索引 {} 程序重命名：{} -> {}",
                                    new_program.index.0, old_program.name, new_program.name
                                ),
                            });
                        }
                        if old_program.attributes != new_program.attributes {
                            changes.push(HotRefreshChange {
                                kind: HotRefreshChangeKind::ProgramAttributeChanged,
                                target_id: i64::from(list_id.0),
                                detail: format!("索引 {} 程序属性已更新", new_program.index.0),
                            });
                        }
                    }
                }
            }
        }
    }

    for (list_id, new_list) in &next.program_lists {
        if !previous.program_lists.contains_key(list_id) {
            changes.push(HotRefreshChange {
                kind: HotRefreshChangeKind::ProgramListAdded,
                target_id: i64::from(list_id.0),
                detail: format!("新增预设程序列表：{}", new_list.name),
            });
        }
    }
}

fn diff_params(
    previous: &UnitProgramSnapshot,
    next: &UnitProgramSnapshot,
    changes: &mut Vec<HotRefreshChange>,
) {
    for (param_id, old_unit_id) in &previous.param_to_unit {
        if let Some(new_unit_id) = next.param_to_unit.get(param_id)
            && old_unit_id != new_unit_id
        {
            changes.push(HotRefreshChange {
                kind: HotRefreshChangeKind::ParamUnitRebound,
                target_id: i64::from(param_id.0),
                detail: format!("参数归属单元变更：{} -> {}", old_unit_id.0, new_unit_id.0),
            });
        }
    }
}

pub fn plan_hot_refresh(
    previous: &UnitProgramSnapshot,
    next: &UnitProgramSnapshot,
    policy: &UnitSyncPolicy,
) -> Result<HotRefreshReport, UnitSyncError> {
    if next.revision <= previous.revision && !policy.allow_hot_refresh_downgrade {
        return Err(UnitSyncError::RevisionNotMonotonic {
            previous: previous.revision,
            next: next.revision,
        });
    }

    validate_program_lists(next, policy)?;
    validate_units(next, policy)?;

    for (param_id, unit_id) in &next.param_to_unit {
        if !next.units.contains_key(unit_id) {
            return Err(UnitSyncError::ParamBoundToUnknownUnit {
                param_id: param_id.0,
                unit_id: unit_id.0,
            });
        }
    }

    let mut changes = Vec::new();
    diff_units(previous, next, &mut changes);
    diff_program_lists(previous, next, &mut changes);
    diff_params(previous, next, &mut changes);

    let mut clamped_active_programs = BTreeMap::new();
    for (list_id, new_list) in &next.program_lists {
        if let Some(prev_active) = previous.active_program_by_list.get(list_id) {
            let clamped = if new_list.program_count == 0 {
                ProgramIndex(0)
            } else {
                let max_index = (new_list.program_count - 1) as i32;
                let value = prev_active.0.clamp(0, max_index);
                ProgramIndex(value)
            };
            clamped_active_programs.insert(*list_id, clamped);
            if clamped != *prev_active {
                changes.push(HotRefreshChange {
                    kind: HotRefreshChangeKind::ActiveProgramClamped,
                    target_id: i64::from(list_id.0),
                    detail: format!("激活程序索引钳位：{} -> {}", prev_active.0, clamped.0),
                });
            }
        }
    }

    let resolved_selected_unit = if next.units.contains_key(&previous.selected_unit_id) {
        previous.selected_unit_id
    } else if next.units.contains_key(&UnitId::root()) {
        changes.push(HotRefreshChange {
            kind: HotRefreshChangeKind::SelectedUnitFallback,
            target_id: i64::from(previous.selected_unit_id.0),
            detail: "原选中单元已移除，回退至根单元 0".to_string(),
        });
        UnitId::root()
    } else if let Some(first_unit_id) = next.units.keys().next().copied() {
        changes.push(HotRefreshChange {
            kind: HotRefreshChangeKind::SelectedUnitFallback,
            target_id: i64::from(previous.selected_unit_id.0),
            detail: format!("原选中单元已移除，回退至单元 {}", first_unit_id.0),
        });
        first_unit_id
    } else {
        UnitId::root()
    };

    let requires_host_resync = !changes.is_empty();

    Ok(HotRefreshReport {
        from_revision: previous.revision,
        to_revision: next.revision,
        changes,
        clamped_active_programs,
        resolved_selected_unit,
        requires_host_resync,
    })
}

pub fn apply_hot_refresh(
    previous: &UnitProgramSnapshot,
    next: &UnitProgramSnapshot,
    policy: &UnitSyncPolicy,
) -> Result<(UnitProgramSnapshot, HotRefreshReport), UnitSyncError> {
    let report = plan_hot_refresh(previous, next, policy)?;
    let mut applied = next.clone();
    applied.selected_unit_id = report.resolved_selected_unit;
    for (list_id, clamped) in &report.clamped_active_programs {
        applied.active_program_by_list.insert(*list_id, *clamped);
    }
    validate_snapshot(&applied, policy)?;
    Ok((applied, report))
}

#[cfg(test)]
mod tests;
