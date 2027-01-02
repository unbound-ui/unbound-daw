use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const ROOT_UNIT_ID: i32 = 0;
const NO_PARENT_UNIT_ID: i32 = -1;
const NO_PROGRAM_LIST_ID: i32 = -1;
const MAX_TREE_DEPTH: usize = 64;
const MIN_MIDI_PITCH: i16 = 0;
const MAX_MIDI_PITCH: i16 = 127;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitInfo {
    pub id: i32,
    pub parent_unit_id: i32,
    pub name: String,
    pub program_list_id: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramListInfo {
    pub id: i32,
    pub name: String,
    pub program_count: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramEntry {
    pub list_id: i32,
    pub program_index: i32,
    pub name: String,
    pub pitch_names: BTreeMap<i16, String>,
    pub attributes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParameterUnitBinding {
    pub param_id: u32,
    pub unit_id: i32,
    pub is_program_change: bool,
    pub program_list_id: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UnitProgramSnapshot {
    pub units: Vec<UnitInfo>,
    pub program_lists: Vec<ProgramListInfo>,
    pub program_entries: Vec<ProgramEntry>,
    pub param_bindings: Vec<ParameterUnitBinding>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HierarchyDiagnostics {
    pub unit_count: usize,
    pub max_depth: usize,
    pub program_list_count: usize,
    pub total_program_slots: usize,
    pub named_program_count: usize,
    pub param_binding_count: usize,
    pub orphan_program_list_ids: Vec<i32>,
    pub empty_program_list_ids: Vec<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Vst3UnitProgramError {
    MissingRootUnit,
    InvalidUnitId {
        unit_id: i32,
    },
    DuplicateUnitId {
        unit_id: i32,
    },
    InvalidRootParent {
        parent_unit_id: i32,
    },
    InvalidParentUnitId {
        unit_id: i32,
        parent_unit_id: i32,
    },
    SelfParentCycle {
        unit_id: i32,
    },
    MissingParentUnit {
        unit_id: i32,
        parent_unit_id: i32,
    },
    UnitHierarchyCycle {
        unit_id: i32,
    },
    MaxDepthExceeded {
        unit_id: i32,
        max_depth: usize,
    },
    EmptyUnitName {
        unit_id: i32,
    },
    InvalidProgramListId {
        list_id: i32,
    },
    DuplicateProgramListId {
        list_id: i32,
    },
    EmptyProgramListName {
        list_id: i32,
    },
    NegativeProgramCount {
        list_id: i32,
        count: i32,
    },
    MissingProgramList {
        unit_id: i32,
        list_id: i32,
    },
    ProgramEntryListNotFound {
        list_id: i32,
    },
    ProgramIndexOutOfRange {
        list_id: i32,
        program_index: i32,
        program_count: i32,
    },
    DuplicateProgramEntry {
        list_id: i32,
        program_index: i32,
    },
    EmptyProgramName {
        list_id: i32,
        program_index: i32,
    },
    InvalidMidiPitch {
        list_id: i32,
        program_index: i32,
        pitch: i16,
    },
    EmptyPitchName {
        list_id: i32,
        program_index: i32,
        pitch: i16,
    },
    EmptyAttributeKey {
        list_id: i32,
        program_index: i32,
    },
    DuplicateParamBinding {
        param_id: u32,
    },
    ParamUnitNotFound {
        param_id: u32,
        unit_id: i32,
    },
    ProgramChangeMissingList {
        param_id: u32,
        list_id: i32,
    },
    ProgramChangeListMismatch {
        param_id: u32,
        unit_id: i32,
        unit_list_id: i32,
        param_list_id: i32,
    },
    UnitNotFound {
        unit_id: i32,
    },
    ProgramListNotFound {
        list_id: i32,
    },
    UnitHasNoProgramList {
        unit_id: i32,
    },
    InvalidNormalizedValue,
}

impl fmt::Display for Vst3UnitProgramError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingRootUnit => write!(f, "缺少根节点单元（UnitID 必须为 0）"),
            Self::InvalidUnitId { unit_id } => {
                write!(f, "非法单元标识：UnitID={unit_id}（必须大于或等于 0）")
            }
            Self::DuplicateUnitId { unit_id } => {
                write!(f, "存在重复的单元标识：UnitID={unit_id}")
            }
            Self::InvalidRootParent { parent_unit_id } => {
                write!(
                    f,
                    "根节点单元的父标识非法：parent_unit_id={parent_unit_id}（必须为 -1）"
                )
            }
            Self::InvalidParentUnitId {
                unit_id,
                parent_unit_id,
            } => {
                write!(
                    f,
                    "单元 {unit_id} 的父标识非法：parent_unit_id={parent_unit_id}"
                )
            }
            Self::SelfParentCycle { unit_id } => {
                write!(f, "单元 {unit_id} 不能将自身设为父节点")
            }
            Self::MissingParentUnit {
                unit_id,
                parent_unit_id,
            } => {
                write!(f, "单元 {unit_id} 引用的父单元 {parent_unit_id} 不存在")
            }
            Self::UnitHierarchyCycle { unit_id } => {
                write!(f, "单元层级树存在环路，涉及单元 {unit_id}")
            }
            Self::MaxDepthExceeded { unit_id, max_depth } => {
                write!(f, "单元 {unit_id} 的层级深度超过最大限制 {max_depth}")
            }
            Self::EmptyUnitName { unit_id } => {
                write!(f, "单元 {unit_id} 名称不能为空")
            }
            Self::InvalidProgramListId { list_id } => {
                write!(f, "非法程序列表标识：list_id={list_id}（必须大于或等于 0）")
            }
            Self::DuplicateProgramListId { list_id } => {
                write!(f, "存在重复的程序列表标识：list_id={list_id}")
            }
            Self::EmptyProgramListName { list_id } => {
                write!(f, "程序列表 {list_id} 名称不能为空")
            }
            Self::NegativeProgramCount { list_id, count } => {
                write!(f, "程序列表 {list_id} 的程序数量不能为负数：{count}")
            }
            Self::MissingProgramList { unit_id, list_id } => {
                write!(f, "单元 {unit_id} 引用的程序列表 {list_id} 不存在")
            }
            Self::ProgramEntryListNotFound { list_id } => {
                write!(f, "程序条目引用的程序列表 {list_id} 不存在")
            }
            Self::ProgramIndexOutOfRange {
                list_id,
                program_index,
                program_count,
            } => {
                write!(
                    f,
                    "程序索引越界：list_id={list_id}, index={program_index}, count={program_count}"
                )
            }
            Self::DuplicateProgramEntry {
                list_id,
                program_index,
            } => {
                write!(f, "程序列表 {list_id} 中存在重复的程序索引 {program_index}")
            }
            Self::EmptyProgramName {
                list_id,
                program_index,
            } => {
                write!(
                    f,
                    "程序列表 {list_id} 中索引 {program_index} 的程序名称不能为空"
                )
            }
            Self::InvalidMidiPitch {
                list_id,
                program_index,
                pitch,
            } => {
                write!(
                    f,
                    "程序列表 {list_id} 索引 {program_index} 的 MIDI 音高越界：{pitch}"
                )
            }
            Self::EmptyPitchName {
                list_id,
                program_index,
                pitch,
            } => {
                write!(
                    f,
                    "程序列表 {list_id} 索引 {program_index} 的音高 {pitch} 名称不能为空"
                )
            }
            Self::EmptyAttributeKey {
                list_id,
                program_index,
            } => {
                write!(f, "程序列表 {list_id} 索引 {program_index} 存在空属性键")
            }
            Self::DuplicateParamBinding { param_id } => {
                write!(f, "参数 {param_id} 存在重复的单元绑定")
            }
            Self::ParamUnitNotFound { param_id, unit_id } => {
                write!(f, "参数 {param_id} 绑定的单元 {unit_id} 不存在")
            }
            Self::ProgramChangeMissingList { param_id, list_id } => {
                write!(f, "程序切换参数 {param_id} 引用的程序列表 {list_id} 不存在")
            }
            Self::ProgramChangeListMismatch {
                param_id,
                unit_id,
                unit_list_id,
                param_list_id,
            } => {
                write!(
                    f,
                    "程序切换参数 {param_id} 的列表标识 {param_list_id} 与单元 {unit_id} 的列表标识 {unit_list_id} 不一致"
                )
            }
            Self::UnitNotFound { unit_id } => {
                write!(f, "未找到单元：{unit_id}")
            }
            Self::ProgramListNotFound { list_id } => {
                write!(f, "未找到程序列表：{list_id}")
            }
            Self::UnitHasNoProgramList { unit_id } => {
                write!(f, "单元 {unit_id} 未关联程序列表")
            }
            Self::InvalidNormalizedValue => {
                write!(f, "归一化程序值必须为有限浮点数且位于 0.0 到 1.0 之间")
            }
        }
    }
}

impl Error for Vst3UnitProgramError {}

#[derive(Debug, Clone)]
pub struct UnitProgramRegistry {
    units: BTreeMap<i32, UnitInfo>,
    children_map: BTreeMap<i32, Vec<i32>>,
    program_lists: BTreeMap<i32, ProgramListInfo>,
    program_entries: BTreeMap<(i32, i32), ProgramEntry>,
    list_to_units: BTreeMap<i32, Vec<i32>>,
    param_bindings: BTreeMap<u32, ParameterUnitBinding>,
    unit_to_params: BTreeMap<i32, Vec<u32>>,
    unit_program_change_param: BTreeMap<i32, u32>,
    active_programs: BTreeMap<i32, i32>,
    max_depth: usize,
}

impl UnitProgramRegistry {
    pub fn from_snapshot(snapshot: UnitProgramSnapshot) -> Result<Self, Vst3UnitProgramError> {
        let mut units = BTreeMap::new();
        for unit in snapshot.units {
            if unit.id < ROOT_UNIT_ID {
                return Err(Vst3UnitProgramError::InvalidUnitId { unit_id: unit.id });
            }
            if unit.name.trim().is_empty() {
                return Err(Vst3UnitProgramError::EmptyUnitName { unit_id: unit.id });
            }
            if unit.id == ROOT_UNIT_ID && unit.parent_unit_id != NO_PARENT_UNIT_ID {
                return Err(Vst3UnitProgramError::InvalidRootParent {
                    parent_unit_id: unit.parent_unit_id,
                });
            }
            if unit.id != ROOT_UNIT_ID && unit.parent_unit_id < ROOT_UNIT_ID {
                return Err(Vst3UnitProgramError::InvalidParentUnitId {
                    unit_id: unit.id,
                    parent_unit_id: unit.parent_unit_id,
                });
            }
            if unit.id == unit.parent_unit_id {
                return Err(Vst3UnitProgramError::SelfParentCycle { unit_id: unit.id });
            }
            if units.contains_key(&unit.id) {
                return Err(Vst3UnitProgramError::DuplicateUnitId { unit_id: unit.id });
            }
            units.insert(unit.id, unit);
        }

        if !units.contains_key(&ROOT_UNIT_ID) {
            return Err(Vst3UnitProgramError::MissingRootUnit);
        }

        let mut children_map: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
        for unit in units.values() {
            if unit.id != ROOT_UNIT_ID {
                if !units.contains_key(&unit.parent_unit_id) {
                    return Err(Vst3UnitProgramError::MissingParentUnit {
                        unit_id: unit.id,
                        parent_unit_id: unit.parent_unit_id,
                    });
                }
                children_map
                    .entry(unit.parent_unit_id)
                    .or_default()
                    .push(unit.id);
            }
        }

        let mut max_depth = 0usize;
        for &unit_id in units.keys() {
            let mut visited = BTreeSet::new();
            let mut current = unit_id;
            let mut depth = 0usize;
            while current != ROOT_UNIT_ID {
                if !visited.insert(current) {
                    return Err(Vst3UnitProgramError::UnitHierarchyCycle { unit_id: current });
                }
                depth = depth.saturating_add(1);
                if depth > MAX_TREE_DEPTH {
                    return Err(Vst3UnitProgramError::MaxDepthExceeded {
                        unit_id,
                        max_depth: MAX_TREE_DEPTH,
                    });
                }
                let parent_id = units
                    .get(&current)
                    .map(|u| u.parent_unit_id)
                    .ok_or(Vst3UnitProgramError::UnitNotFound { unit_id: current })?;
                current = parent_id;
            }
            if depth > max_depth {
                max_depth = depth;
            }
        }

        let mut program_lists = BTreeMap::new();
        for list in snapshot.program_lists {
            if list.id < 0 {
                return Err(Vst3UnitProgramError::InvalidProgramListId { list_id: list.id });
            }
            if list.name.trim().is_empty() {
                return Err(Vst3UnitProgramError::EmptyProgramListName { list_id: list.id });
            }
            if list.program_count < 0 {
                return Err(Vst3UnitProgramError::NegativeProgramCount {
                    list_id: list.id,
                    count: list.program_count,
                });
            }
            if program_lists.contains_key(&list.id) {
                return Err(Vst3UnitProgramError::DuplicateProgramListId { list_id: list.id });
            }
            program_lists.insert(list.id, list);
        }

        let mut list_to_units: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
        let mut active_programs = BTreeMap::new();
        for unit in units.values() {
            if unit.program_list_id != NO_PROGRAM_LIST_ID {
                if unit.program_list_id < 0 {
                    return Err(Vst3UnitProgramError::InvalidProgramListId {
                        list_id: unit.program_list_id,
                    });
                }
                let list = program_lists.get(&unit.program_list_id).ok_or(
                    Vst3UnitProgramError::MissingProgramList {
                        unit_id: unit.id,
                        list_id: unit.program_list_id,
                    },
                )?;
                list_to_units
                    .entry(unit.program_list_id)
                    .or_default()
                    .push(unit.id);
                if list.program_count > 0 {
                    active_programs.insert(unit.id, 0);
                }
            }
        }

        let mut program_entries = BTreeMap::new();
        for entry in snapshot.program_entries {
            let list = program_lists.get(&entry.list_id).ok_or(
                Vst3UnitProgramError::ProgramEntryListNotFound {
                    list_id: entry.list_id,
                },
            )?;
            if entry.program_index < 0 || entry.program_index >= list.program_count {
                return Err(Vst3UnitProgramError::ProgramIndexOutOfRange {
                    list_id: entry.list_id,
                    program_index: entry.program_index,
                    program_count: list.program_count,
                });
            }
            if entry.name.trim().is_empty() {
                return Err(Vst3UnitProgramError::EmptyProgramName {
                    list_id: entry.list_id,
                    program_index: entry.program_index,
                });
            }
            for (&pitch, pitch_name) in &entry.pitch_names {
                if !(MIN_MIDI_PITCH..=MAX_MIDI_PITCH).contains(&pitch) {
                    return Err(Vst3UnitProgramError::InvalidMidiPitch {
                        list_id: entry.list_id,
                        program_index: entry.program_index,
                        pitch,
                    });
                }
                if pitch_name.trim().is_empty() {
                    return Err(Vst3UnitProgramError::EmptyPitchName {
                        list_id: entry.list_id,
                        program_index: entry.program_index,
                        pitch,
                    });
                }
            }
            for key in entry.attributes.keys() {
                if key.trim().is_empty() {
                    return Err(Vst3UnitProgramError::EmptyAttributeKey {
                        list_id: entry.list_id,
                        program_index: entry.program_index,
                    });
                }
            }
            let entry_key = (entry.list_id, entry.program_index);
            if program_entries.contains_key(&entry_key) {
                return Err(Vst3UnitProgramError::DuplicateProgramEntry {
                    list_id: entry.list_id,
                    program_index: entry.program_index,
                });
            }
            program_entries.insert(entry_key, entry);
        }

        let mut param_bindings = BTreeMap::new();
        let mut unit_to_params: BTreeMap<i32, Vec<u32>> = BTreeMap::new();
        let mut unit_program_change_param = BTreeMap::new();
        for binding in snapshot.param_bindings {
            if param_bindings.contains_key(&binding.param_id) {
                return Err(Vst3UnitProgramError::DuplicateParamBinding {
                    param_id: binding.param_id,
                });
            }
            let unit =
                units
                    .get(&binding.unit_id)
                    .ok_or(Vst3UnitProgramError::ParamUnitNotFound {
                        param_id: binding.param_id,
                        unit_id: binding.unit_id,
                    })?;
            if binding.is_program_change {
                if binding.program_list_id < 0
                    || !program_lists.contains_key(&binding.program_list_id)
                {
                    return Err(Vst3UnitProgramError::ProgramChangeMissingList {
                        param_id: binding.param_id,
                        list_id: binding.program_list_id,
                    });
                }
                if unit.program_list_id != NO_PROGRAM_LIST_ID
                    && unit.program_list_id != binding.program_list_id
                {
                    return Err(Vst3UnitProgramError::ProgramChangeListMismatch {
                        param_id: binding.param_id,
                        unit_id: unit.id,
                        unit_list_id: unit.program_list_id,
                        param_list_id: binding.program_list_id,
                    });
                }
                unit_program_change_param.insert(binding.unit_id, binding.param_id);
            }
            unit_to_params
                .entry(binding.unit_id)
                .or_default()
                .push(binding.param_id);
            param_bindings.insert(binding.param_id, binding);
        }

        Ok(Self {
            units,
            children_map,
            program_lists,
            program_entries,
            list_to_units,
            param_bindings,
            unit_to_params,
            unit_program_change_param,
            active_programs,
            max_depth,
        })
    }

    pub fn unit_info(&self, unit_id: i32) -> Option<&UnitInfo> {
        self.units.get(&unit_id)
    }

    pub fn parent_of(&self, unit_id: i32) -> Option<i32> {
        let info = self.units.get(&unit_id)?;
        if info.parent_unit_id == NO_PARENT_UNIT_ID {
            None
        } else {
            Some(info.parent_unit_id)
        }
    }

    pub fn children_of(&self, unit_id: i32) -> Vec<i32> {
        self.children_map.get(&unit_id).cloned().unwrap_or_default()
    }

    pub fn ancestors_of(&self, unit_id: i32) -> Result<Vec<i32>, Vst3UnitProgramError> {
        if !self.units.contains_key(&unit_id) {
            return Err(Vst3UnitProgramError::UnitNotFound { unit_id });
        }
        let mut chain = Vec::new();
        let mut current = unit_id;
        while let Some(parent_id) = self.parent_of(current) {
            chain.push(parent_id);
            current = parent_id;
        }
        chain.reverse();
        Ok(chain)
    }

    pub fn depth_of(&self, unit_id: i32) -> Result<usize, Vst3UnitProgramError> {
        Ok(self.ancestors_of(unit_id)?.len())
    }

    pub fn unit_path(&self, unit_id: i32) -> Result<String, Vst3UnitProgramError> {
        let mut ids = self.ancestors_of(unit_id)?;
        ids.push(unit_id);
        let mut segments = Vec::with_capacity(ids.len());
        for id in ids {
            let info = self
                .units
                .get(&id)
                .ok_or(Vst3UnitProgramError::UnitNotFound { unit_id: id })?;
            segments.push(info.name.as_str());
        }
        Ok(segments.join(" / "))
    }

    pub fn descendants_of(&self, unit_id: i32) -> Result<Vec<i32>, Vst3UnitProgramError> {
        if !self.units.contains_key(&unit_id) {
            return Err(Vst3UnitProgramError::UnitNotFound { unit_id });
        }
        let mut out = Vec::new();
        let mut stack = self.children_of(unit_id);
        stack.reverse();
        while let Some(next_id) = stack.pop() {
            out.push(next_id);
            let mut kids = self.children_of(next_id);
            kids.reverse();
            stack.extend(kids);
        }
        Ok(out)
    }

    pub fn units_for_program_list(&self, list_id: i32) -> Vec<i32> {
        self.list_to_units
            .get(&list_id)
            .cloned()
            .unwrap_or_default()
    }

    pub fn program_list(&self, list_id: i32) -> Option<&ProgramListInfo> {
        self.program_lists.get(&list_id)
    }

    pub fn validate_program_index(
        &self,
        list_id: i32,
        program_index: i32,
    ) -> Result<(), Vst3UnitProgramError> {
        let list = self
            .program_lists
            .get(&list_id)
            .ok_or(Vst3UnitProgramError::ProgramListNotFound { list_id })?;
        if program_index < 0 || program_index >= list.program_count {
            return Err(Vst3UnitProgramError::ProgramIndexOutOfRange {
                list_id,
                program_index,
                program_count: list.program_count,
            });
        }
        Ok(())
    }

    pub fn program_index_to_normalized(
        &self,
        list_id: i32,
        program_index: i32,
    ) -> Result<f64, Vst3UnitProgramError> {
        self.validate_program_index(list_id, program_index)?;
        let list = self
            .program_lists
            .get(&list_id)
            .ok_or(Vst3UnitProgramError::ProgramListNotFound { list_id })?;
        if list.program_count <= 1 {
            Ok(0.0)
        } else {
            Ok(f64::from(program_index) / f64::from(list.program_count - 1))
        }
    }

    pub fn normalized_to_program_index(
        &self,
        list_id: i32,
        normalized: f64,
    ) -> Result<i32, Vst3UnitProgramError> {
        let list = self
            .program_lists
            .get(&list_id)
            .ok_or(Vst3UnitProgramError::ProgramListNotFound { list_id })?;
        if !normalized.is_finite() || !(0.0..=1.0).contains(&normalized) {
            return Err(Vst3UnitProgramError::InvalidNormalizedValue);
        }
        if list.program_count <= 0 {
            return Err(Vst3UnitProgramError::ProgramIndexOutOfRange {
                list_id,
                program_index: 0,
                program_count: list.program_count,
            });
        }
        if list.program_count == 1 {
            return Ok(0);
        }
        let max_idx = f64::from(list.program_count - 1);
        let raw = (normalized * max_idx).round();
        let clamped = raw.clamp(0.0, max_idx) as i32;
        Ok(clamped)
    }

    pub fn program_name(
        &self,
        list_id: i32,
        program_index: i32,
    ) -> Result<Option<&str>, Vst3UnitProgramError> {
        self.validate_program_index(list_id, program_index)?;
        Ok(self
            .program_entries
            .get(&(list_id, program_index))
            .map(|entry| entry.name.as_str()))
    }

    pub fn program_pitch_name(
        &self,
        list_id: i32,
        program_index: i32,
        pitch: i16,
    ) -> Result<Option<&str>, Vst3UnitProgramError> {
        self.validate_program_index(list_id, program_index)?;
        if !(MIN_MIDI_PITCH..=MAX_MIDI_PITCH).contains(&pitch) {
            return Err(Vst3UnitProgramError::InvalidMidiPitch {
                list_id,
                program_index,
                pitch,
            });
        }
        Ok(self
            .program_entries
            .get(&(list_id, program_index))
            .and_then(|entry| entry.pitch_names.get(&pitch))
            .map(String::as_str))
    }

    pub fn active_program(&self, unit_id: i32) -> Result<Option<i32>, Vst3UnitProgramError> {
        if !self.units.contains_key(&unit_id) {
            return Err(Vst3UnitProgramError::UnitNotFound { unit_id });
        }
        Ok(self.active_programs.get(&unit_id).copied())
    }

    pub fn set_active_program(
        &mut self,
        unit_id: i32,
        program_index: i32,
    ) -> Result<(), Vst3UnitProgramError> {
        let unit = self
            .units
            .get(&unit_id)
            .ok_or(Vst3UnitProgramError::UnitNotFound { unit_id })?;
        if unit.program_list_id == NO_PROGRAM_LIST_ID {
            return Err(Vst3UnitProgramError::UnitHasNoProgramList { unit_id });
        }
        self.validate_program_index(unit.program_list_id, program_index)?;
        self.active_programs.insert(unit_id, program_index);
        Ok(())
    }

    pub fn step_active_program(
        &mut self,
        unit_id: i32,
        delta: i32,
        wrap: bool,
    ) -> Result<i32, Vst3UnitProgramError> {
        let unit = self
            .units
            .get(&unit_id)
            .ok_or(Vst3UnitProgramError::UnitNotFound { unit_id })?;
        if unit.program_list_id == NO_PROGRAM_LIST_ID {
            return Err(Vst3UnitProgramError::UnitHasNoProgramList { unit_id });
        }
        let list = self.program_lists.get(&unit.program_list_id).ok_or(
            Vst3UnitProgramError::ProgramListNotFound {
                list_id: unit.program_list_id,
            },
        )?;
        if list.program_count <= 0 {
            return Err(Vst3UnitProgramError::ProgramIndexOutOfRange {
                list_id: list.id,
                program_index: 0,
                program_count: list.program_count,
            });
        }
        let current = self.active_programs.get(&unit_id).copied().unwrap_or(0);
        let count = i64::from(list.program_count);
        let next_raw = i64::from(current).saturating_add(i64::from(delta));
        let next = if wrap {
            next_raw.rem_euclid(count) as i32
        } else {
            next_raw.clamp(0, count - 1) as i32
        };
        self.active_programs.insert(unit_id, next);
        Ok(next)
    }

    pub fn params_in_unit(
        &self,
        unit_id: i32,
        recursive: bool,
    ) -> Result<Vec<u32>, Vst3UnitProgramError> {
        if !self.units.contains_key(&unit_id) {
            return Err(Vst3UnitProgramError::UnitNotFound { unit_id });
        }
        let mut params = self
            .unit_to_params
            .get(&unit_id)
            .cloned()
            .unwrap_or_default();
        if recursive {
            for desc in self.descendants_of(unit_id)? {
                if let Some(sub) = self.unit_to_params.get(&desc) {
                    params.extend(sub.iter().copied());
                }
            }
        }
        params.sort_unstable();
        Ok(params)
    }

    pub fn program_change_param_for_unit(&self, unit_id: i32) -> Option<u32> {
        self.unit_program_change_param.get(&unit_id).copied()
    }

    pub fn diagnostics(&self) -> HierarchyDiagnostics {
        let mut total_program_slots = 0usize;
        let mut orphan_program_list_ids = Vec::new();
        let mut empty_program_list_ids = Vec::new();

        for (&list_id, list) in &self.program_lists {
            total_program_slots =
                total_program_slots.saturating_add(list.program_count.max(0) as usize);
            if !self.list_to_units.contains_key(&list_id) {
                orphan_program_list_ids.push(list_id);
            }
            if list.program_count == 0 {
                empty_program_list_ids.push(list_id);
            }
        }

        HierarchyDiagnostics {
            unit_count: self.units.len(),
            max_depth: self.max_depth,
            program_list_count: self.program_lists.len(),
            total_program_slots,
            named_program_count: self.program_entries.len(),
            param_binding_count: self.param_bindings.len(),
            orphan_program_list_ids,
            empty_program_list_ids,
        }
    }
}

#[cfg(test)]
mod tests;
