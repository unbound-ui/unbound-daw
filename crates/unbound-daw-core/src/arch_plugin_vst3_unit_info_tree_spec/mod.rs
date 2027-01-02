use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const ROOT_UNIT_RAW_ID: i32 = 0;
const NO_PROGRAM_LIST_RAW_ID: i32 = -1;
const DEFAULT_MAX_TREE_DEPTH: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnitId(pub i32);

impl UnitId {
    pub fn root() -> Self {
        Self(ROOT_UNIT_RAW_ID)
    }

    pub fn is_root(self) -> bool {
        self.0 == ROOT_UNIT_RAW_ID
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProgramListId(pub i32);

impl ProgramListId {
    pub fn none() -> Self {
        Self(NO_PROGRAM_LIST_RAW_ID)
    }

    pub fn is_none(self) -> bool {
        self.0 == NO_PROGRAM_LIST_RAW_ID
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusIndex(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParamId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BusMediaType {
    Audio,
    Event,
}

impl BusMediaType {
    pub fn label(self) -> &'static str {
        match self {
            Self::Audio => "音频",
            Self::Event => "事件",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BusDirection {
    Input,
    Output,
}

impl BusDirection {
    pub fn label(self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Output => "输出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusKey {
    pub media_type: BusMediaType,
    pub direction: BusDirection,
    pub index: BusIndex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Lrc,
    Quad,
    Surround51,
    Surround71,
    Custom { channel_count: u16 },
}

impl ChannelLayout {
    pub fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lrc => 3,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Custom { channel_count } => channel_count,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusDescriptor {
    pub index: BusIndex,
    pub name: String,
    pub media_type: BusMediaType,
    pub direction: BusDirection,
    pub layout: ChannelLayout,
    pub owner_unit_id: UnitId,
}

impl BusDescriptor {
    pub fn key(&self) -> BusKey {
        BusKey {
            media_type: self.media_type,
            direction: self.direction,
            index: self.index,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramEntry {
    pub index: i32,
    pub name: String,
    pub is_bypass: bool,
    pub tags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramListInfo {
    pub id: ProgramListId,
    pub name: String,
    pub programs: Vec<ProgramEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitInfo {
    pub id: UnitId,
    pub name: String,
    pub parent_unit_id: UnitId,
    pub program_list_id: ProgramListId,
    pub parameter_ids: BTreeSet<ParamId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitDataBinding {
    pub unit_id: UnitId,
    pub selected_program_index: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitInfoTreeInput {
    pub units: Vec<UnitInfo>,
    pub program_lists: Vec<ProgramListInfo>,
    pub buses: Vec<BusDescriptor>,
    pub max_depth: usize,
    pub allow_shared_program_lists: bool,
}

impl UnitInfoTreeInput {
    pub fn new(
        units: Vec<UnitInfo>,
        program_lists: Vec<ProgramListInfo>,
        buses: Vec<BusDescriptor>,
    ) -> Self {
        Self {
            units,
            program_lists,
            buses,
            max_depth: DEFAULT_MAX_TREE_DEPTH,
            allow_shared_program_lists: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnitTreeError {
    MissingRootUnit,
    InvalidRootParent {
        parent_id: UnitId,
    },
    DuplicateUnitId {
        unit_id: UnitId,
    },
    UnknownParentUnit {
        unit_id: UnitId,
        parent_id: UnitId,
    },
    CycleDetected {
        unit_id: UnitId,
    },
    EmptyUnitName {
        unit_id: UnitId,
    },
    MaxDepthExceeded {
        unit_id: UnitId,
        depth: usize,
        max_depth: usize,
    },
    InvalidMaxDepth {
        max_depth: usize,
    },
    DuplicateProgramListId {
        list_id: ProgramListId,
    },
    ReservedProgramListId {
        list_id: ProgramListId,
    },
    EmptyProgramListName {
        list_id: ProgramListId,
    },
    NegativeProgramIndex {
        list_id: ProgramListId,
        index: i32,
    },
    DuplicateProgramIndex {
        list_id: ProgramListId,
        index: i32,
    },
    EmptyProgramName {
        list_id: ProgramListId,
        index: i32,
    },
    UnknownProgramList {
        unit_id: UnitId,
        list_id: ProgramListId,
    },
    DuplicateBusKey {
        key: BusKey,
    },
    EmptyBusName {
        key: BusKey,
    },
    ZeroBusChannels {
        key: BusKey,
    },
    UnknownBusOwnerUnit {
        key: BusKey,
        unit_id: UnitId,
    },
    BusUnitOwnershipConflict {
        key: BusKey,
        expected_unit: UnitId,
        actual_unit: UnitId,
    },
    ProgramListOwnershipAmbiguous {
        list_id: ProgramListId,
        units: Vec<UnitId>,
    },
    DuplicateParameterOwner {
        param_id: ParamId,
        first_unit: UnitId,
        second_unit: UnitId,
    },
    InvalidSelectedProgram {
        unit_id: UnitId,
        list_id: ProgramListId,
        program_index: i32,
    },
    SelectedProgramWithoutList {
        unit_id: UnitId,
    },
    UnknownUnit {
        unit_id: UnitId,
    },
}

impl fmt::Display for UnitTreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingRootUnit => write!(f, "缺少根单元（单元 ID 必须包含 0）"),
            Self::InvalidRootParent { parent_id } => {
                write!(f, "根单元的父单元 ID 必须为 0，实际为 {}", parent_id.0)
            }
            Self::DuplicateUnitId { unit_id } => {
                write!(f, "检测到重复的单元 ID：{}", unit_id.0)
            }
            Self::UnknownParentUnit { unit_id, parent_id } => {
                write!(f, "单元 {} 引用的父单元 {} 不存在", unit_id.0, parent_id.0)
            }
            Self::CycleDetected { unit_id } => {
                write!(f, "单元树在单元 {} 处检测到循环依赖", unit_id.0)
            }
            Self::EmptyUnitName { unit_id } => {
                write!(f, "单元 {} 的名称不能为空", unit_id.0)
            }
            Self::MaxDepthExceeded {
                unit_id,
                depth,
                max_depth,
            } => write!(
                f,
                "单元 {} 的层级深度 {} 超过上限 {}",
                unit_id.0, depth, max_depth
            ),
            Self::InvalidMaxDepth { max_depth } => {
                write!(f, "单元树最大深度配置无效：{}", max_depth)
            }
            Self::DuplicateProgramListId { list_id } => {
                write!(f, "检测到重复的程序列表 ID：{}", list_id.0)
            }
            Self::ReservedProgramListId { list_id } => {
                write!(f, "程序列表 ID {} 为保留值或非法负值", list_id.0)
            }
            Self::EmptyProgramListName { list_id } => {
                write!(f, "程序列表 {} 的名称不能为空", list_id.0)
            }
            Self::NegativeProgramIndex { list_id, index } => {
                write!(f, "程序列表 {} 中存在负数程序索引：{}", list_id.0, index)
            }
            Self::DuplicateProgramIndex { list_id, index } => {
                write!(f, "程序列表 {} 中存在重复的程序索引：{}", list_id.0, index)
            }
            Self::EmptyProgramName { list_id, index } => {
                write!(
                    f,
                    "程序列表 {} 中索引为 {} 的程序名称不能为空",
                    list_id.0, index
                )
            }
            Self::UnknownProgramList { unit_id, list_id } => {
                write!(f, "单元 {} 引用的程序列表 {} 不存在", unit_id.0, list_id.0)
            }
            Self::DuplicateBusKey { key } => write!(
                f,
                "检测到重复的{}{}总线，索引为 {}",
                key.media_type.label(),
                key.direction.label(),
                key.index.0
            ),
            Self::EmptyBusName { key } => write!(
                f,
                "{}{}总线（索引 {}）的名称不能为空",
                key.media_type.label(),
                key.direction.label(),
                key.index.0
            ),
            Self::ZeroBusChannels { key } => write!(
                f,
                "{}{}总线（索引 {}）的声道数必须大于零",
                key.media_type.label(),
                key.direction.label(),
                key.index.0
            ),
            Self::UnknownBusOwnerUnit { key, unit_id } => write!(
                f,
                "{}{}总线（索引 {}）归属的单元 {} 不存在",
                key.media_type.label(),
                key.direction.label(),
                key.index.0,
                unit_id.0
            ),
            Self::BusUnitOwnershipConflict {
                key,
                expected_unit,
                actual_unit,
            } => write!(
                f,
                "{}{}总线（索引 {}）归属冲突：期望单元 {}，实际归属单元 {}",
                key.media_type.label(),
                key.direction.label(),
                key.index.0,
                expected_unit.0,
                actual_unit.0
            ),
            Self::ProgramListOwnershipAmbiguous { list_id, units } => {
                let ids: Vec<String> = units.iter().map(|id| id.0.to_string()).collect();
                write!(
                    f,
                    "程序列表 {} 被多个单元重复绑定且未启用共享：{}",
                    list_id.0,
                    ids.join("、")
                )
            }
            Self::DuplicateParameterOwner {
                param_id,
                first_unit,
                second_unit,
            } => write!(
                f,
                "参数 {} 同时归属于单元 {} 和单元 {}",
                param_id.0, first_unit.0, second_unit.0
            ),
            Self::InvalidSelectedProgram {
                unit_id,
                list_id,
                program_index,
            } => write!(
                f,
                "单元 {} 在程序列表 {} 中选择的程序索引 {} 无效",
                unit_id.0, list_id.0, program_index
            ),
            Self::SelectedProgramWithoutList { unit_id } => {
                write!(f, "单元 {} 未绑定程序列表，不能选择程序", unit_id.0)
            }
            Self::UnknownUnit { unit_id } => {
                write!(f, "指定的单元 {} 不存在", unit_id.0)
            }
        }
    }
}

impl std::error::Error for UnitTreeError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitTreeAuditReport {
    pub unit_count: usize,
    pub max_observed_depth: usize,
    pub program_list_count: usize,
    pub total_program_count: usize,
    pub bus_count: usize,
    pub total_audio_channels: u32,
    pub total_event_channels: u32,
    pub leaf_unit_ids: BTreeSet<UnitId>,
    pub shared_program_list_ids: BTreeSet<ProgramListId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitInfoTreeSpec {
    units: BTreeMap<UnitId, UnitInfo>,
    program_lists: BTreeMap<ProgramListId, ProgramListInfo>,
    buses: BTreeMap<BusKey, BusDescriptor>,
    unit_children: BTreeMap<UnitId, Vec<UnitId>>,
    unit_depths: BTreeMap<UnitId, usize>,
    program_list_to_units: BTreeMap<ProgramListId, BTreeSet<UnitId>>,
    param_to_unit: BTreeMap<ParamId, UnitId>,
    bus_to_unit: BTreeMap<BusKey, UnitId>,
    unit_to_buses: BTreeMap<UnitId, Vec<BusKey>>,
    max_depth: usize,
    allow_shared_program_lists: bool,
}

impl UnitInfoTreeSpec {
    pub fn validate_and_build(input: UnitInfoTreeInput) -> Result<Self, UnitTreeError> {
        if input.max_depth == 0 {
            return Err(UnitTreeError::InvalidMaxDepth {
                max_depth: input.max_depth,
            });
        }

        let program_lists = Self::validate_program_lists(input.program_lists)?;
        let units = Self::validate_units(input.units)?;
        let root_unit = units
            .get(&UnitId::root())
            .ok_or(UnitTreeError::MissingRootUnit)?;
        if !root_unit.parent_unit_id.is_root() {
            return Err(UnitTreeError::InvalidRootParent {
                parent_id: root_unit.parent_unit_id,
            });
        }

        let mut unit_children: BTreeMap<UnitId, Vec<UnitId>> = BTreeMap::new();
        for unit_id in units.keys().copied() {
            unit_children.insert(unit_id, Vec::new());
        }

        let mut program_list_to_units: BTreeMap<ProgramListId, BTreeSet<UnitId>> = BTreeMap::new();
        let mut param_to_unit: BTreeMap<ParamId, UnitId> = BTreeMap::new();

        for (unit_id, unit) in &units {
            if !unit_id.is_root() {
                if !units.contains_key(&unit.parent_unit_id) {
                    return Err(UnitTreeError::UnknownParentUnit {
                        unit_id: *unit_id,
                        parent_id: unit.parent_unit_id,
                    });
                }
                if let Some(children) = unit_children.get_mut(&unit.parent_unit_id) {
                    children.push(*unit_id);
                }
            }

            if !unit.program_list_id.is_none() {
                if !program_lists.contains_key(&unit.program_list_id) {
                    return Err(UnitTreeError::UnknownProgramList {
                        unit_id: *unit_id,
                        list_id: unit.program_list_id,
                    });
                }
                program_list_to_units
                    .entry(unit.program_list_id)
                    .or_default()
                    .insert(*unit_id);
            }

            for param_id in &unit.parameter_ids {
                if let Some(existing_unit) = param_to_unit.insert(*param_id, *unit_id) {
                    return Err(UnitTreeError::DuplicateParameterOwner {
                        param_id: *param_id,
                        first_unit: existing_unit,
                        second_unit: *unit_id,
                    });
                }
            }
        }

        if !input.allow_shared_program_lists {
            for (list_id, bound_units) in &program_list_to_units {
                if bound_units.len() > 1 {
                    return Err(UnitTreeError::ProgramListOwnershipAmbiguous {
                        list_id: *list_id,
                        units: bound_units.iter().copied().collect(),
                    });
                }
            }
        }

        let unit_depths = Self::compute_depths_and_check_cycles(&units, input.max_depth)?;
        let (buses, bus_to_unit, unit_to_buses) = Self::validate_buses(input.buses, &units)?;

        Ok(Self {
            units,
            program_lists,
            buses,
            unit_children,
            unit_depths,
            program_list_to_units,
            param_to_unit,
            bus_to_unit,
            unit_to_buses,
            max_depth: input.max_depth,
            allow_shared_program_lists: input.allow_shared_program_lists,
        })
    }

    fn validate_program_lists(
        entries: Vec<ProgramListInfo>,
    ) -> Result<BTreeMap<ProgramListId, ProgramListInfo>, UnitTreeError> {
        let mut map = BTreeMap::new();
        for mut list in entries {
            if list.id.0 < 0 {
                return Err(UnitTreeError::ReservedProgramListId { list_id: list.id });
            }
            if list.name.trim().is_empty() {
                return Err(UnitTreeError::EmptyProgramListName { list_id: list.id });
            }
            if map.contains_key(&list.id) {
                return Err(UnitTreeError::DuplicateProgramListId { list_id: list.id });
            }

            let mut seen_indices = BTreeSet::new();
            for program in &list.programs {
                if program.index < 0 {
                    return Err(UnitTreeError::NegativeProgramIndex {
                        list_id: list.id,
                        index: program.index,
                    });
                }
                if !seen_indices.insert(program.index) {
                    return Err(UnitTreeError::DuplicateProgramIndex {
                        list_id: list.id,
                        index: program.index,
                    });
                }
                if program.name.trim().is_empty() {
                    return Err(UnitTreeError::EmptyProgramName {
                        list_id: list.id,
                        index: program.index,
                    });
                }
            }
            list.programs.sort_by_key(|item| item.index);
            map.insert(list.id, list);
        }
        Ok(map)
    }

    fn validate_units(entries: Vec<UnitInfo>) -> Result<BTreeMap<UnitId, UnitInfo>, UnitTreeError> {
        let mut map = BTreeMap::new();
        for unit in entries {
            if unit.name.trim().is_empty() {
                return Err(UnitTreeError::EmptyUnitName { unit_id: unit.id });
            }
            if map.contains_key(&unit.id) {
                return Err(UnitTreeError::DuplicateUnitId { unit_id: unit.id });
            }
            map.insert(unit.id, unit);
        }
        Ok(map)
    }

    fn compute_depths_and_check_cycles(
        units: &BTreeMap<UnitId, UnitInfo>,
        max_depth: usize,
    ) -> Result<BTreeMap<UnitId, usize>, UnitTreeError> {
        let mut depths = BTreeMap::new();
        depths.insert(UnitId::root(), 0);

        for unit_id in units.keys().copied() {
            if depths.contains_key(&unit_id) {
                continue;
            }
            let mut chain = Vec::new();
            let mut visiting = BTreeSet::new();
            let mut current = unit_id;

            let base_depth = loop {
                if let Some(known_depth) = depths.get(&current).copied() {
                    break known_depth;
                }
                if !visiting.insert(current) {
                    return Err(UnitTreeError::CycleDetected { unit_id: current });
                }
                chain.push(current);
                let unit = match units.get(&current) {
                    Some(found) => found,
                    None => {
                        return Err(UnitTreeError::UnknownUnit { unit_id: current });
                    }
                };
                if unit.parent_unit_id == current {
                    return Err(UnitTreeError::CycleDetected { unit_id: current });
                }
                current = unit.parent_unit_id;
            };

            let mut depth = base_depth;
            for node_id in chain.into_iter().rev() {
                depth += 1;
                if depth > max_depth {
                    return Err(UnitTreeError::MaxDepthExceeded {
                        unit_id: node_id,
                        depth,
                        max_depth,
                    });
                }
                depths.insert(node_id, depth);
            }
        }

        Ok(depths)
    }

    fn validate_buses(
        entries: Vec<BusDescriptor>,
        units: &BTreeMap<UnitId, UnitInfo>,
    ) -> Result<
        (
            BTreeMap<BusKey, BusDescriptor>,
            BTreeMap<BusKey, UnitId>,
            BTreeMap<UnitId, Vec<BusKey>>,
        ),
        UnitTreeError,
    > {
        let mut buses = BTreeMap::new();
        let mut bus_to_unit = BTreeMap::new();
        let mut unit_to_buses: BTreeMap<UnitId, Vec<BusKey>> = BTreeMap::new();

        for bus in entries {
            let key = bus.key();
            if buses.contains_key(&key) {
                return Err(UnitTreeError::DuplicateBusKey { key });
            }
            if bus.name.trim().is_empty() {
                return Err(UnitTreeError::EmptyBusName { key });
            }
            if bus.layout.channel_count() == 0 {
                return Err(UnitTreeError::ZeroBusChannels { key });
            }
            if !units.contains_key(&bus.owner_unit_id) {
                return Err(UnitTreeError::UnknownBusOwnerUnit {
                    key,
                    unit_id: bus.owner_unit_id,
                });
            }
            bus_to_unit.insert(key, bus.owner_unit_id);
            unit_to_buses
                .entry(bus.owner_unit_id)
                .or_default()
                .push(key);
            buses.insert(key, bus);
        }

        for keys in unit_to_buses.values_mut() {
            keys.sort();
        }

        Ok((buses, bus_to_unit, unit_to_buses))
    }

    pub fn max_depth(&self) -> usize {
        self.max_depth
    }

    pub fn allow_shared_program_lists(&self) -> bool {
        self.allow_shared_program_lists
    }

    pub fn unit(&self, id: UnitId) -> Option<&UnitInfo> {
        self.units.get(&id)
    }

    pub fn children(&self, id: UnitId) -> &[UnitId] {
        self.unit_children
            .get(&id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn parent(&self, id: UnitId) -> Option<UnitId> {
        if id.is_root() {
            return None;
        }
        self.units.get(&id).map(|unit| unit.parent_unit_id)
    }

    pub fn depth(&self, id: UnitId) -> Result<usize, UnitTreeError> {
        self.unit_depths
            .get(&id)
            .copied()
            .ok_or(UnitTreeError::UnknownUnit { unit_id: id })
    }

    pub fn ancestors(&self, id: UnitId) -> Result<Vec<UnitId>, UnitTreeError> {
        if !self.units.contains_key(&id) {
            return Err(UnitTreeError::UnknownUnit { unit_id: id });
        }
        let mut list = Vec::new();
        let mut current = id;
        while let Some(parent_id) = self.parent(current) {
            list.push(parent_id);
            current = parent_id;
        }
        Ok(list)
    }

    pub fn is_descendant(
        &self,
        candidate: UnitId,
        ancestor: UnitId,
    ) -> Result<bool, UnitTreeError> {
        if !self.units.contains_key(&candidate) {
            return Err(UnitTreeError::UnknownUnit { unit_id: candidate });
        }
        if !self.units.contains_key(&ancestor) {
            return Err(UnitTreeError::UnknownUnit { unit_id: ancestor });
        }
        let mut current = candidate;
        while let Some(parent_id) = self.parent(current) {
            if parent_id == ancestor {
                return Ok(true);
            }
            current = parent_id;
        }
        Ok(false)
    }

    pub fn subtree_units(&self, root: UnitId) -> Result<Vec<UnitId>, UnitTreeError> {
        if !self.units.contains_key(&root) {
            return Err(UnitTreeError::UnknownUnit { unit_id: root });
        }
        let mut out = Vec::new();
        let mut stack = vec![root];
        while let Some(node_id) = stack.pop() {
            out.push(node_id);
            if let Some(children) = self.unit_children.get(&node_id) {
                for child_id in children.iter().rev().copied() {
                    stack.push(child_id);
                }
            }
        }
        Ok(out)
    }

    pub fn preorder_traversal(&self) -> Vec<UnitId> {
        self.subtree_units(UnitId::root()).unwrap_or_default()
    }

    pub fn unit_path(&self, id: UnitId) -> Result<String, UnitTreeError> {
        let unit = self
            .units
            .get(&id)
            .ok_or(UnitTreeError::UnknownUnit { unit_id: id })?;
        let mut segments = vec![unit.name.as_str()];
        let mut current = id;
        while let Some(parent_id) = self.parent(current) {
            if let Some(parent_unit) = self.units.get(&parent_id) {
                segments.push(parent_unit.name.as_str());
            }
            current = parent_id;
        }
        segments.reverse();
        Ok(segments.join(" / "))
    }

    pub fn program_list_for_unit(
        &self,
        id: UnitId,
    ) -> Result<Option<&ProgramListInfo>, UnitTreeError> {
        let unit = self
            .units
            .get(&id)
            .ok_or(UnitTreeError::UnknownUnit { unit_id: id })?;
        if unit.program_list_id.is_none() {
            return Ok(None);
        }
        Ok(self.program_lists.get(&unit.program_list_id))
    }

    pub fn units_for_program_list(&self, list_id: ProgramListId) -> Vec<UnitId> {
        self.program_list_to_units
            .get(&list_id)
            .map(|set| set.iter().copied().collect())
            .unwrap_or_default()
    }

    pub fn owner_unit_for_param(&self, param_id: ParamId) -> Option<UnitId> {
        self.param_to_unit.get(&param_id).copied()
    }

    pub fn owner_unit_for_bus(&self, key: BusKey) -> Option<UnitId> {
        self.bus_to_unit.get(&key).copied()
    }

    pub fn buses_for_unit(&self, id: UnitId) -> Vec<&BusDescriptor> {
        self.unit_to_buses
            .get(&id)
            .map(|keys| keys.iter().filter_map(|key| self.buses.get(key)).collect())
            .unwrap_or_default()
    }

    pub fn validate_bus_ownership(
        &self,
        key: BusKey,
        expected_unit: UnitId,
    ) -> Result<(), UnitTreeError> {
        if !self.units.contains_key(&expected_unit) {
            return Err(UnitTreeError::UnknownUnit {
                unit_id: expected_unit,
            });
        }
        let actual_unit =
            self.bus_to_unit
                .get(&key)
                .copied()
                .ok_or(UnitTreeError::UnknownBusOwnerUnit {
                    key,
                    unit_id: expected_unit,
                })?;
        if actual_unit != expected_unit {
            return Err(UnitTreeError::BusUnitOwnershipConflict {
                key,
                expected_unit,
                actual_unit,
            });
        }
        Ok(())
    }

    pub fn validate_data_binding(&self, binding: &UnitDataBinding) -> Result<(), UnitTreeError> {
        let unit = self
            .units
            .get(&binding.unit_id)
            .ok_or(UnitTreeError::UnknownUnit {
                unit_id: binding.unit_id,
            })?;

        let selected = match binding.selected_program_index {
            Some(index) => index,
            None => return Ok(()),
        };

        if unit.program_list_id.is_none() {
            return Err(UnitTreeError::SelectedProgramWithoutList {
                unit_id: binding.unit_id,
            });
        }

        let list = self.program_lists.get(&unit.program_list_id).ok_or(
            UnitTreeError::UnknownProgramList {
                unit_id: binding.unit_id,
                list_id: unit.program_list_id,
            },
        )?;

        let exists = list.programs.iter().any(|entry| entry.index == selected);
        if !exists {
            return Err(UnitTreeError::InvalidSelectedProgram {
                unit_id: binding.unit_id,
                list_id: list.id,
                program_index: selected,
            });
        }
        Ok(())
    }

    pub fn resolve_program_name(
        &self,
        unit_id: UnitId,
        program_index: i32,
    ) -> Result<Option<&str>, UnitTreeError> {
        let list = match self.program_list_for_unit(unit_id)? {
            Some(found) => found,
            None => return Ok(None),
        };
        Ok(list
            .programs
            .iter()
            .find(|entry| entry.index == program_index)
            .map(|entry| entry.name.as_str()))
    }

    pub fn audit_report(&self) -> UnitTreeAuditReport {
        let max_observed_depth = self.unit_depths.values().copied().max().unwrap_or(0);
        let total_program_count = self
            .program_lists
            .values()
            .map(|list| list.programs.len())
            .sum();

        let mut total_audio_channels = 0u32;
        let mut total_event_channels = 0u32;
        for bus in self.buses.values() {
            let channels = u32::from(bus.layout.channel_count());
            match bus.media_type {
                BusMediaType::Audio => total_audio_channels += channels,
                BusMediaType::Event => total_event_channels += channels,
            }
        }

        let leaf_unit_ids = self
            .unit_children
            .iter()
            .filter_map(|(id, children)| if children.is_empty() { Some(*id) } else { None })
            .collect();

        let shared_program_list_ids = self
            .program_list_to_units
            .iter()
            .filter_map(|(list_id, units)| {
                if units.len() > 1 {
                    Some(*list_id)
                } else {
                    None
                }
            })
            .collect();

        UnitTreeAuditReport {
            unit_count: self.units.len(),
            max_observed_depth,
            program_list_count: self.program_lists.len(),
            total_program_count,
            bus_count: self.buses.len(),
            total_audio_channels,
            total_event_channels,
            leaf_unit_ids,
            shared_program_list_ids,
        }
    }
}

#[cfg(test)]
mod tests;
