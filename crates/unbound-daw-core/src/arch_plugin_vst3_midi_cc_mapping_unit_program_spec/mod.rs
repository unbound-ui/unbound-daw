use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const MAX_BUS_INDEX: u32 = 63;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_STANDARD_CC: u16 = 127;
const CTRL_AFTER_TOUCH: u16 = 128;
const CTRL_PITCH_BEND: u16 = 129;
const MAX_CONTROLLER_NUMBER: u16 = 129;
const ROOT_UNIT_ID: i32 = 0;
const NO_PARENT_UNIT_ID: i32 = -1;
const NO_PROGRAM_LIST_ID: i32 = -1;
const MAX_UNITS: usize = 512;
const MAX_PROGRAM_LISTS: usize = 256;
const MAX_PROGRAMS_PER_LIST: usize = 4096;
const MAX_MAPPINGS: usize = 8192;
const MAX_HIERARCHY_DEPTH: usize = 64;
const PITCH_BEND_CENTER: u16 = 8192;
const MIDI_14BIT_MAX: f64 = 16383.0;
const MIDI_7BIT_MAX: f64 = 127.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiUnitProgramError {
    InvalidBusIndex {
        bus_index: u32,
    },
    InvalidMidiChannel {
        channel: u8,
    },
    InvalidControllerNumber {
        controller: u16,
    },
    InvalidUnitId {
        unit_id: i32,
    },
    DuplicateUnitId {
        unit_id: i32,
    },
    UnitNotFound {
        unit_id: i32,
    },
    ParentUnitNotFound {
        unit_id: i32,
        parent_unit_id: i32,
    },
    UnitCycleDetected {
        unit_id: i32,
    },
    UnitDepthExceeded {
        unit_id: i32,
    },
    EmptyUnitName {
        unit_id: i32,
    },
    DuplicateProgramListId {
        list_id: i32,
    },
    InvalidProgramListId {
        list_id: i32,
    },
    ProgramListNotFound {
        list_id: i32,
    },
    EmptyProgramListName {
        list_id: i32,
    },
    EmptyProgramList {
        list_id: i32,
    },
    EmptyProgramName {
        list_id: i32,
        program_index: u32,
    },
    InvalidProgramIndex {
        list_id: i32,
        program_index: u32,
        program_count: u32,
    },
    ProgramListBusy {
        list_id: i32,
    },
    UnitHasNoProgramList {
        unit_id: i32,
    },
    MappingConflict {
        bus_index: u32,
        channel: u8,
        controller: u16,
    },
    MappingNotFound {
        bus_index: u32,
        channel: u8,
        controller: u16,
    },
    DuplicateProgramChangeParameter {
        param_id: u32,
        list_id: i32,
    },
    ProgramChangeParameterNotFound {
        param_id: u32,
    },
    InvalidNormalizedValue {
        value_bits: u64,
    },
    InvalidDeadzone {
        value_bits: u64,
    },
    InvalidSteppedCount {
        steps: u32,
    },
    InvalidMidiEventForController {
        controller: u16,
    },
    InvalidMidiDataByte {
        value: u8,
    },
    InvalidMidi14BitValue {
        value: u16,
    },
    CapacityExceeded {
        kind: &'static str,
        limit: usize,
    },
    EmptyMappingBatch,
}

impl fmt::Display for MidiUnitProgramError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBusIndex { bus_index } => {
                write!(
                    f,
                    "总线索引越界：{}，允许范围为 0..={}",
                    bus_index, MAX_BUS_INDEX
                )
            }
            Self::InvalidMidiChannel { channel } => {
                write!(
                    f,
                    "MIDI 通道越界：{}，允许范围为 0..={}",
                    channel, MAX_MIDI_CHANNEL
                )
            }
            Self::InvalidControllerNumber { controller } => {
                write!(
                    f,
                    "控制器编号越界：{}，允许范围为 0..={}",
                    controller, MAX_CONTROLLER_NUMBER
                )
            }
            Self::InvalidUnitId { unit_id } => {
                write!(f, "单元标识无效：{}，必须大于或等于 0", unit_id)
            }
            Self::DuplicateUnitId { unit_id } => {
                write!(f, "单元标识重复：{}", unit_id)
            }
            Self::UnitNotFound { unit_id } => {
                write!(f, "未找到指定单元：{}", unit_id)
            }
            Self::ParentUnitNotFound {
                unit_id,
                parent_unit_id,
            } => {
                write!(f, "单元 {} 的父单元不存在：{}", unit_id, parent_unit_id)
            }
            Self::UnitCycleDetected { unit_id } => {
                write!(f, "单元层级存在循环引用，涉及单元：{}", unit_id)
            }
            Self::UnitDepthExceeded { unit_id } => {
                write!(
                    f,
                    "单元层级深度超出上限 {}，涉及单元：{}",
                    MAX_HIERARCHY_DEPTH, unit_id
                )
            }
            Self::EmptyUnitName { unit_id } => {
                write!(f, "单元 {} 的名称不能为空", unit_id)
            }
            Self::DuplicateProgramListId { list_id } => {
                write!(f, "程序列表标识重复：{}", list_id)
            }
            Self::InvalidProgramListId { list_id } => {
                write!(f, "程序列表标识无效：{}，必须大于或等于 0", list_id)
            }
            Self::ProgramListNotFound { list_id } => {
                write!(f, "未找到指定程序列表：{}", list_id)
            }
            Self::EmptyProgramListName { list_id } => {
                write!(f, "程序列表 {} 的名称不能为空", list_id)
            }
            Self::EmptyProgramList { list_id } => {
                write!(f, "程序列表 {} 至少需要包含一个程序条目", list_id)
            }
            Self::EmptyProgramName {
                list_id,
                program_index,
            } => {
                write!(
                    f,
                    "程序列表 {} 中索引 {} 的程序名称不能为空",
                    list_id, program_index
                )
            }
            Self::InvalidProgramIndex {
                list_id,
                program_index,
                program_count,
            } => {
                write!(
                    f,
                    "程序列表 {} 的程序索引越界：{}，当前共 {} 项",
                    list_id, program_index, program_count
                )
            }
            Self::ProgramListBusy { list_id } => {
                write!(f, "程序列表 {} 正在切换中，请先提交或中止当前切换", list_id)
            }
            Self::UnitHasNoProgramList { unit_id } => {
                write!(f, "单元 {} 未绑定任何程序列表", unit_id)
            }
            Self::MappingConflict {
                bus_index,
                channel,
                controller,
            } => {
                write!(
                    f,
                    "MIDI 映射键冲突：总线 {} 通道 {} 控制器 {}",
                    bus_index, channel, controller
                )
            }
            Self::MappingNotFound {
                bus_index,
                channel,
                controller,
            } => {
                write!(
                    f,
                    "未找到 MIDI 映射：总线 {} 通道 {} 控制器 {}",
                    bus_index, channel, controller
                )
            }
            Self::DuplicateProgramChangeParameter { param_id, list_id } => {
                write!(
                    f,
                    "程序切换参数 {} 冲突，已被程序列表 {} 占用",
                    param_id, list_id
                )
            }
            Self::ProgramChangeParameterNotFound { param_id } => {
                write!(f, "未找到程序切换参数 {} 对应的程序列表", param_id)
            }
            Self::InvalidNormalizedValue { value_bits } => {
                write!(
                    f,
                    "归一化参数值无效：位模式 0x{:016x}，必须为 0.0..=1.0 的有限浮点数",
                    value_bits
                )
            }
            Self::InvalidDeadzone { value_bits } => {
                write!(
                    f,
                    "死区参数无效：位模式 0x{:016x}，必须为 0.0..0.5 的有限浮点数",
                    value_bits
                )
            }
            Self::InvalidSteppedCount { steps } => {
                write!(f, "步进映射档位数无效：{}，至少需要 2 档", steps)
            }
            Self::InvalidMidiEventForController { controller } => {
                write!(f, "MIDI 事件类型与控制器编号 {} 不匹配", controller)
            }
            Self::InvalidMidiDataByte { value } => {
                write!(f, "MIDI 数据字节越界：{}，允许范围为 0..=127", value)
            }
            Self::InvalidMidi14BitValue { value } => {
                write!(f, "MIDI 14 位数值越界：{}，允许范围为 0..=16383", value)
            }
            Self::CapacityExceeded { kind, limit } => {
                write!(f, "{}数量超出容量上限：{}", kind, limit)
            }
            Self::EmptyMappingBatch => {
                write!(f, "MIDI 映射批量转换输入不能为空")
            }
        }
    }
}

impl Error for MidiUnitProgramError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ControllerKind {
    StandardCc(u8),
    AfterTouch,
    PitchBend,
}

impl ControllerKind {
    pub fn from_number(controller: u16) -> Result<Self, MidiUnitProgramError> {
        if controller <= MAX_STANDARD_CC {
            Ok(Self::StandardCc(controller as u8))
        } else if controller == CTRL_AFTER_TOUCH {
            Ok(Self::AfterTouch)
        } else if controller == CTRL_PITCH_BEND {
            Ok(Self::PitchBend)
        } else {
            Err(MidiUnitProgramError::InvalidControllerNumber { controller })
        }
    }

    pub fn number(self) -> u16 {
        match self {
            Self::StandardCc(cc) => u16::from(cc),
            Self::AfterTouch => CTRL_AFTER_TOUCH,
            Self::PitchBend => CTRL_PITCH_BEND,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MidiMappingKey {
    bus_index: u32,
    channel: u8,
    controller: u16,
}

impl MidiMappingKey {
    pub fn new(bus_index: u32, channel: u8, controller: u16) -> Result<Self, MidiUnitProgramError> {
        if bus_index > MAX_BUS_INDEX {
            return Err(MidiUnitProgramError::InvalidBusIndex { bus_index });
        }
        if channel > MAX_MIDI_CHANNEL {
            return Err(MidiUnitProgramError::InvalidMidiChannel { channel });
        }
        if controller > MAX_CONTROLLER_NUMBER {
            return Err(MidiUnitProgramError::InvalidControllerNumber { controller });
        }
        Ok(Self {
            bus_index,
            channel,
            controller,
        })
    }

    pub fn bus_index(self) -> u32 {
        self.bus_index
    }

    pub fn channel(self) -> u8 {
        self.channel
    }

    pub fn controller(self) -> u16 {
        self.controller
    }

    pub fn controller_kind(self) -> Result<ControllerKind, MidiUnitProgramError> {
        ControllerKind::from_number(self.controller)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingScaling {
    Linear,
    Quadratic,
    BipolarCenter,
    Stepped { steps: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidiMappingTarget {
    param_id: u32,
    unit_id: Option<i32>,
    invert: bool,
    deadzone_normalized: f64,
    scaling: MappingScaling,
}

impl MidiMappingTarget {
    pub fn new(
        param_id: u32,
        unit_id: Option<i32>,
        invert: bool,
        deadzone_normalized: f64,
        scaling: MappingScaling,
    ) -> Result<Self, MidiUnitProgramError> {
        if let Some(uid) = unit_id
            && uid < ROOT_UNIT_ID
        {
            return Err(MidiUnitProgramError::InvalidUnitId { unit_id: uid });
        }
        if !deadzone_normalized.is_finite()
            || deadzone_normalized < 0.0
            || deadzone_normalized >= 0.5
        {
            return Err(MidiUnitProgramError::InvalidDeadzone {
                value_bits: deadzone_normalized.to_bits(),
            });
        }
        if let MappingScaling::Stepped { steps } = scaling
            && steps < 2
        {
            return Err(MidiUnitProgramError::InvalidSteppedCount { steps });
        }
        Ok(Self {
            param_id,
            unit_id,
            invert,
            deadzone_normalized,
            scaling,
        })
    }

    pub fn param_id(self) -> u32 {
        self.param_id
    }

    pub fn unit_id(self) -> Option<i32> {
        self.unit_id
    }

    pub fn invert(self) -> bool {
        self.invert
    }

    pub fn deadzone_normalized(self) -> f64 {
        self.deadzone_normalized
    }

    pub fn scaling(self) -> MappingScaling {
        self.scaling
    }

    pub fn shape_value(self, raw_normalized: f64) -> Result<f64, MidiUnitProgramError> {
        validate_normalized(raw_normalized)?;
        let dz = self.deadzone_normalized;
        let deadzoned = if raw_normalized <= dz {
            0.0
        } else if raw_normalized >= 1.0 - dz {
            1.0
        } else {
            (raw_normalized - dz) / (1.0 - 2.0 * dz)
        };
        let scaled = match self.scaling {
            MappingScaling::Linear => deadzoned,
            MappingScaling::Quadratic => deadzoned * deadzoned,
            MappingScaling::BipolarCenter => {
                let centered = deadzoned * 2.0 - 1.0;
                if centered.abs() <= 0.02 {
                    0.5
                } else {
                    (centered + 1.0) * 0.5
                }
            }
            MappingScaling::Stepped { steps } => {
                let max_index = (steps - 1) as f64;
                let step = (deadzoned * max_index).round();
                (step / max_index).clamp(0.0, 1.0)
            }
        };
        if self.invert {
            Ok((1.0 - scaled).clamp(0.0, 1.0))
        } else {
            Ok(scaled.clamp(0.0, 1.0))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiEventValue {
    Cc7Bit(u8),
    Cc14Bit { msb: u8, lsb: u8 },
    AfterTouch(u8),
    PitchBend(u16),
}

impl MidiEventValue {
    pub fn to_normalized_for_controller(
        self,
        controller: u16,
    ) -> Result<f64, MidiUnitProgramError> {
        let kind = ControllerKind::from_number(controller)?;
        match (kind, self) {
            (ControllerKind::StandardCc(_), Self::Cc7Bit(val)) => {
                if val > 127 {
                    return Err(MidiUnitProgramError::InvalidMidiDataByte { value: val });
                }
                Ok(f64::from(val) / MIDI_7BIT_MAX)
            }
            (ControllerKind::StandardCc(_), Self::Cc14Bit { msb, lsb }) => {
                if msb > 127 {
                    return Err(MidiUnitProgramError::InvalidMidiDataByte { value: msb });
                }
                if lsb > 127 {
                    return Err(MidiUnitProgramError::InvalidMidiDataByte { value: lsb });
                }
                let combined = (u16::from(msb) << 7) | u16::from(lsb);
                Ok(f64::from(combined) / MIDI_14BIT_MAX)
            }
            (ControllerKind::AfterTouch, Self::AfterTouch(val)) => {
                if val > 127 {
                    return Err(MidiUnitProgramError::InvalidMidiDataByte { value: val });
                }
                Ok(f64::from(val) / MIDI_7BIT_MAX)
            }
            (ControllerKind::PitchBend, Self::PitchBend(val)) => {
                if val > 16383 {
                    return Err(MidiUnitProgramError::InvalidMidi14BitValue { value: val });
                }
                if val == PITCH_BEND_CENTER {
                    Ok(0.5)
                } else {
                    Ok(f64::from(val) / MIDI_14BIT_MAX)
                }
            }
            _ => Err(MidiUnitProgramError::InvalidMidiEventForController { controller }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterChangeEvent {
    pub param_id: u32,
    pub normalized_value: f64,
    pub sample_offset: u32,
    pub source_key: MidiMappingKey,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiMappingRegistry {
    mappings: BTreeMap<MidiMappingKey, MidiMappingTarget>,
    by_param: BTreeMap<u32, BTreeSet<MidiMappingKey>>,
}

impl Default for MidiMappingRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl MidiMappingRegistry {
    pub fn new() -> Self {
        Self {
            mappings: BTreeMap::new(),
            by_param: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.mappings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.mappings.is_empty()
    }

    pub fn register(
        &mut self,
        key: MidiMappingKey,
        target: MidiMappingTarget,
    ) -> Result<(), MidiUnitProgramError> {
        if self.mappings.contains_key(&key) {
            return Err(MidiUnitProgramError::MappingConflict {
                bus_index: key.bus_index(),
                channel: key.channel(),
                controller: key.controller(),
            });
        }
        if self.mappings.len() >= MAX_MAPPINGS {
            return Err(MidiUnitProgramError::CapacityExceeded {
                kind: "MIDI 映射",
                limit: MAX_MAPPINGS,
            });
        }
        self.mappings.insert(key, target);
        self.by_param
            .entry(target.param_id())
            .or_default()
            .insert(key);
        Ok(())
    }

    pub fn replace(
        &mut self,
        key: MidiMappingKey,
        target: MidiMappingTarget,
    ) -> Option<MidiMappingTarget> {
        let previous = self.mappings.insert(key, target);
        if let Some(old) = previous
            && let Some(keys) = self.by_param.get_mut(&old.param_id())
        {
            keys.remove(&key);
            if keys.is_empty() {
                self.by_param.remove(&old.param_id());
            }
        }
        self.by_param
            .entry(target.param_id())
            .or_default()
            .insert(key);
        previous
    }

    pub fn unregister(
        &mut self,
        key: MidiMappingKey,
    ) -> Result<MidiMappingTarget, MidiUnitProgramError> {
        let target =
            self.mappings
                .remove(&key)
                .ok_or_else(|| MidiUnitProgramError::MappingNotFound {
                    bus_index: key.bus_index(),
                    channel: key.channel(),
                    controller: key.controller(),
                })?;
        if let Some(keys) = self.by_param.get_mut(&target.param_id()) {
            keys.remove(&key);
            if keys.is_empty() {
                self.by_param.remove(&target.param_id());
            }
        }
        Ok(target)
    }

    pub fn resolve(&self, key: MidiMappingKey) -> Option<&MidiMappingTarget> {
        self.mappings.get(&key)
    }

    pub fn keys_for_param(&self, param_id: u32) -> BTreeSet<MidiMappingKey> {
        self.by_param.get(&param_id).cloned().unwrap_or_default()
    }

    pub fn clear_bus(&mut self, bus_index: u32) -> usize {
        let to_remove: Vec<MidiMappingKey> = self
            .mappings
            .keys()
            .copied()
            .filter(|k| k.bus_index() == bus_index)
            .collect();
        let removed_count = to_remove.len();
        for key in to_remove {
            let _ = self.unregister(key);
        }
        removed_count
    }

    pub fn translate_event(
        &self,
        key: MidiMappingKey,
        event: MidiEventValue,
        sample_offset: u32,
    ) -> Result<ParameterChangeEvent, MidiUnitProgramError> {
        let target =
            self.resolve(key)
                .copied()
                .ok_or_else(|| MidiUnitProgramError::MappingNotFound {
                    bus_index: key.bus_index(),
                    channel: key.channel(),
                    controller: key.controller(),
                })?;
        let raw = event.to_normalized_for_controller(key.controller())?;
        let normalized_value = target.shape_value(raw)?;
        Ok(ParameterChangeEvent {
            param_id: target.param_id(),
            normalized_value,
            sample_offset,
            source_key: key,
        })
    }

    pub fn translate_batch(
        &self,
        events: &[(MidiMappingKey, MidiEventValue, u32)],
    ) -> Result<Vec<ParameterChangeEvent>, MidiUnitProgramError> {
        if events.is_empty() {
            return Err(MidiUnitProgramError::EmptyMappingBatch);
        }
        let mut results = Vec::with_capacity(events.len());
        for &(key, value, sample_offset) in events {
            results.push(self.translate_event(key, value, sample_offset)?);
        }
        results.sort_by_key(|ev| (ev.sample_offset, ev.param_id, ev.source_key));
        Ok(results)
    }

    pub fn entries(&self) -> impl Iterator<Item = (&MidiMappingKey, &MidiMappingTarget)> {
        self.mappings.iter()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramAttributes {
    pub name: String,
    pub category: String,
    pub author: String,
    pub pitch_names: BTreeMap<u8, String>,
    pub bypass_state: bool,
}

impl ProgramAttributes {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            category: String::new(),
            author: String::new(),
            pitch_names: BTreeMap::new(),
            bypass_state: false,
        }
    }

    pub fn with_category(mut self, category: impl Into<String>) -> Self {
        self.category = category.into();
        self
    }

    pub fn with_author(mut self, author: impl Into<String>) -> Self {
        self.author = author.into();
        self
    }

    pub fn with_pitch_name(mut self, pitch: u8, name: impl Into<String>) -> Self {
        self.pitch_names.insert(pitch, name.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramList {
    list_id: i32,
    name: String,
    program_change_param_id: u32,
    programs: Vec<ProgramAttributes>,
    active_program_index: u32,
    switch_in_progress: bool,
    revision: u64,
}

impl ProgramList {
    pub fn new(
        list_id: i32,
        name: impl Into<String>,
        program_change_param_id: u32,
        programs: Vec<ProgramAttributes>,
    ) -> Result<Self, MidiUnitProgramError> {
        if list_id < 0 {
            return Err(MidiUnitProgramError::InvalidProgramListId { list_id });
        }
        let name_str = name.into();
        if name_str.trim().is_empty() {
            return Err(MidiUnitProgramError::EmptyProgramListName { list_id });
        }
        if programs.is_empty() {
            return Err(MidiUnitProgramError::EmptyProgramList { list_id });
        }
        if programs.len() > MAX_PROGRAMS_PER_LIST {
            return Err(MidiUnitProgramError::CapacityExceeded {
                kind: "程序条目",
                limit: MAX_PROGRAMS_PER_LIST,
            });
        }
        for (idx, program) in programs.iter().enumerate() {
            if program.name.trim().is_empty() {
                return Err(MidiUnitProgramError::EmptyProgramName {
                    list_id,
                    program_index: idx as u32,
                });
            }
        }
        Ok(Self {
            list_id,
            name: name_str,
            program_change_param_id,
            programs,
            active_program_index: 0,
            switch_in_progress: false,
            revision: 0,
        })
    }

    pub fn list_id(&self) -> i32 {
        self.list_id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn program_change_param_id(&self) -> u32 {
        self.program_change_param_id
    }

    pub fn program_count(&self) -> u32 {
        self.programs.len() as u32
    }

    pub fn active_program_index(&self) -> u32 {
        self.active_program_index
    }

    pub fn is_switch_in_progress(&self) -> bool {
        self.switch_in_progress
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn program(&self, index: u32) -> Result<&ProgramAttributes, MidiUnitProgramError> {
        self.programs
            .get(index as usize)
            .ok_or(MidiUnitProgramError::InvalidProgramIndex {
                list_id: self.list_id,
                program_index: index,
                program_count: self.program_count(),
            })
    }

    pub fn normalized_for_index(&self, index: u32) -> Result<f64, MidiUnitProgramError> {
        let count = self.program_count();
        if index >= count {
            return Err(MidiUnitProgramError::InvalidProgramIndex {
                list_id: self.list_id,
                program_index: index,
                program_count: count,
            });
        }
        if count <= 1 {
            Ok(0.0)
        } else {
            Ok(f64::from(index) / f64::from(count - 1))
        }
    }

    pub fn index_from_normalized(&self, normalized: f64) -> Result<u32, MidiUnitProgramError> {
        validate_normalized(normalized)?;
        let count = self.program_count();
        if count <= 1 {
            Ok(0)
        } else {
            let scaled = (normalized * f64::from(count - 1)).round() as u32;
            Ok(scaled.min(count - 1))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitNode {
    unit_id: i32,
    parent_unit_id: i32,
    name: String,
    program_list_id: i32,
    active: bool,
}

impl UnitNode {
    pub fn new(
        unit_id: i32,
        parent_unit_id: i32,
        name: impl Into<String>,
        program_list_id: i32,
    ) -> Result<Self, MidiUnitProgramError> {
        if unit_id < ROOT_UNIT_ID {
            return Err(MidiUnitProgramError::InvalidUnitId { unit_id });
        }
        let name_str = name.into();
        if name_str.trim().is_empty() {
            return Err(MidiUnitProgramError::EmptyUnitName { unit_id });
        }
        if program_list_id < NO_PROGRAM_LIST_ID {
            return Err(MidiUnitProgramError::InvalidProgramListId {
                list_id: program_list_id,
            });
        }
        Ok(Self {
            unit_id,
            parent_unit_id,
            name: name_str,
            program_list_id,
            active: true,
        })
    }

    pub fn unit_id(&self) -> i32 {
        self.unit_id
    }

    pub fn parent_unit_id(&self) -> i32 {
        self.parent_unit_id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn program_list_id(&self) -> i32 {
        self.program_list_id
    }

    pub fn is_active(&self) -> bool {
        self.active
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProgramSwitchPlan {
    pub unit_id: i32,
    pub list_id: i32,
    pub previous_index: u32,
    pub target_index: u32,
    pub program_change_param_id: u32,
    pub normalized_param_value: f64,
    pub pending_revision: u64,
    pub requires_controller_resync: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HostSnapshot {
    pub selected_unit_id: i32,
    pub active_programs: BTreeMap<i32, u32>,
    pub list_revisions: BTreeMap<i32, u64>,
    pub mappings: BTreeMap<MidiMappingKey, MidiMappingTarget>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnitProgramHost {
    units: BTreeMap<i32, UnitNode>,
    program_lists: BTreeMap<i32, ProgramList>,
    param_to_list: BTreeMap<u32, i32>,
    selected_unit_id: i32,
    midi_mappings: MidiMappingRegistry,
}

impl UnitProgramHost {
    pub fn new_with_root(root_name: impl Into<String>) -> Result<Self, MidiUnitProgramError> {
        let root = UnitNode::new(
            ROOT_UNIT_ID,
            NO_PARENT_UNIT_ID,
            root_name,
            NO_PROGRAM_LIST_ID,
        )?;
        let mut units = BTreeMap::new();
        units.insert(ROOT_UNIT_ID, root);
        Ok(Self {
            units,
            program_lists: BTreeMap::new(),
            param_to_list: BTreeMap::new(),
            selected_unit_id: ROOT_UNIT_ID,
            midi_mappings: MidiMappingRegistry::new(),
        })
    }

    pub fn selected_unit_id(&self) -> i32 {
        self.selected_unit_id
    }

    pub fn unit_count(&self) -> usize {
        self.units.len()
    }

    pub fn program_list_count(&self) -> usize {
        self.program_lists.len()
    }

    pub fn midi_mappings(&self) -> &MidiMappingRegistry {
        &self.midi_mappings
    }

    pub fn midi_mappings_mut(&mut self) -> &mut MidiMappingRegistry {
        &mut self.midi_mappings
    }

    pub fn register_unit(&mut self, unit: UnitNode) -> Result<(), MidiUnitProgramError> {
        let unit_id = unit.unit_id();
        if self.units.contains_key(&unit_id) {
            return Err(MidiUnitProgramError::DuplicateUnitId { unit_id });
        }
        if self.units.len() >= MAX_UNITS {
            return Err(MidiUnitProgramError::CapacityExceeded {
                kind: "单元",
                limit: MAX_UNITS,
            });
        }
        let parent_id = unit.parent_unit_id();
        if parent_id != NO_PARENT_UNIT_ID && !self.units.contains_key(&parent_id) {
            return Err(MidiUnitProgramError::ParentUnitNotFound {
                unit_id,
                parent_unit_id: parent_id,
            });
        }
        if unit.program_list_id() != NO_PROGRAM_LIST_ID
            && !self.program_lists.contains_key(&unit.program_list_id())
        {
            return Err(MidiUnitProgramError::ProgramListNotFound {
                list_id: unit.program_list_id(),
            });
        }
        self.validate_no_cycle(unit_id, parent_id)?;
        self.units.insert(unit_id, unit);
        Ok(())
    }

    pub fn register_program_list(&mut self, list: ProgramList) -> Result<(), MidiUnitProgramError> {
        let list_id = list.list_id();
        if self.program_lists.contains_key(&list_id) {
            return Err(MidiUnitProgramError::DuplicateProgramListId { list_id });
        }
        if self.program_lists.len() >= MAX_PROGRAM_LISTS {
            return Err(MidiUnitProgramError::CapacityExceeded {
                kind: "程序列表",
                limit: MAX_PROGRAM_LISTS,
            });
        }
        let param_id = list.program_change_param_id();
        if let Some(&existing_list_id) = self.param_to_list.get(&param_id) {
            return Err(MidiUnitProgramError::DuplicateProgramChangeParameter {
                param_id,
                list_id: existing_list_id,
            });
        }
        self.param_to_list.insert(param_id, list_id);
        self.program_lists.insert(list_id, list);
        Ok(())
    }

    pub fn attach_program_list_to_unit(
        &mut self,
        unit_id: i32,
        list_id: i32,
    ) -> Result<(), MidiUnitProgramError> {
        if list_id != NO_PROGRAM_LIST_ID && !self.program_lists.contains_key(&list_id) {
            return Err(MidiUnitProgramError::ProgramListNotFound { list_id });
        }
        let unit = self
            .units
            .get_mut(&unit_id)
            .ok_or(MidiUnitProgramError::UnitNotFound { unit_id })?;
        unit.program_list_id = list_id;
        Ok(())
    }

    pub fn select_unit(&mut self, unit_id: i32) -> Result<(), MidiUnitProgramError> {
        if !self.units.contains_key(&unit_id) {
            return Err(MidiUnitProgramError::UnitNotFound { unit_id });
        }
        self.selected_unit_id = unit_id;
        Ok(())
    }

    pub fn set_unit_active(
        &mut self,
        unit_id: i32,
        active: bool,
    ) -> Result<(), MidiUnitProgramError> {
        let unit = self
            .units
            .get_mut(&unit_id)
            .ok_or(MidiUnitProgramError::UnitNotFound { unit_id })?;
        unit.active = active;
        Ok(())
    }

    pub fn unit_hierarchy_path(&self, unit_id: i32) -> Result<Vec<i32>, MidiUnitProgramError> {
        if !self.units.contains_key(&unit_id) {
            return Err(MidiUnitProgramError::UnitNotFound { unit_id });
        }
        let mut path = Vec::new();
        let mut visited = BTreeSet::new();
        let mut current = unit_id;
        while current != NO_PARENT_UNIT_ID {
            if !visited.insert(current) {
                return Err(MidiUnitProgramError::UnitCycleDetected { unit_id: current });
            }
            if path.len() >= MAX_HIERARCHY_DEPTH {
                return Err(MidiUnitProgramError::UnitDepthExceeded { unit_id: current });
            }
            let node = self
                .units
                .get(&current)
                .ok_or(MidiUnitProgramError::UnitNotFound { unit_id: current })?;
            path.push(current);
            current = node.parent_unit_id();
        }
        path.reverse();
        Ok(path)
    }

    pub fn unit_ids_using_list(&self, list_id: i32) -> BTreeSet<i32> {
        self.units
            .values()
            .filter(|unit| unit.program_list_id() == list_id)
            .map(UnitNode::unit_id)
            .collect()
    }

    pub fn begin_program_switch(
        &mut self,
        unit_id: i32,
        target_index: u32,
    ) -> Result<ProgramSwitchPlan, MidiUnitProgramError> {
        let unit = self
            .units
            .get(&unit_id)
            .ok_or(MidiUnitProgramError::UnitNotFound { unit_id })?;
        let list_id = unit.program_list_id();
        if list_id == NO_PROGRAM_LIST_ID {
            return Err(MidiUnitProgramError::UnitHasNoProgramList { unit_id });
        }
        let list = self
            .program_lists
            .get_mut(&list_id)
            .ok_or(MidiUnitProgramError::ProgramListNotFound { list_id })?;
        if list.switch_in_progress {
            return Err(MidiUnitProgramError::ProgramListBusy { list_id });
        }
        let normalized_param_value = list.normalized_for_index(target_index)?;
        let previous_index = list.active_program_index;
        let program_change_param_id = list.program_change_param_id;
        let pending_revision = list.revision.saturating_add(1);
        list.switch_in_progress = true;
        Ok(ProgramSwitchPlan {
            unit_id,
            list_id,
            previous_index,
            target_index,
            program_change_param_id,
            normalized_param_value,
            pending_revision,
            requires_controller_resync: previous_index != target_index,
        })
    }

    pub fn commit_program_switch(
        &mut self,
        list_id: i32,
        target_index: u32,
    ) -> Result<u64, MidiUnitProgramError> {
        let list = self
            .program_lists
            .get_mut(&list_id)
            .ok_or(MidiUnitProgramError::ProgramListNotFound { list_id })?;
        if target_index >= list.program_count() {
            return Err(MidiUnitProgramError::InvalidProgramIndex {
                list_id,
                program_index: target_index,
                program_count: list.program_count(),
            });
        }
        list.active_program_index = target_index;
        list.switch_in_progress = false;
        list.revision = list.revision.saturating_add(1);
        Ok(list.revision)
    }

    pub fn abort_program_switch(&mut self, list_id: i32) -> Result<(), MidiUnitProgramError> {
        let list = self
            .program_lists
            .get_mut(&list_id)
            .ok_or(MidiUnitProgramError::ProgramListNotFound { list_id })?;
        list.switch_in_progress = false;
        Ok(())
    }

    pub fn switch_program_by_param(
        &mut self,
        param_id: u32,
        normalized_value: f64,
    ) -> Result<ProgramSwitchPlan, MidiUnitProgramError> {
        let list_id = *self
            .param_to_list
            .get(&param_id)
            .ok_or(MidiUnitProgramError::ProgramChangeParameterNotFound { param_id })?;
        let target_unit_id = self
            .units
            .values()
            .find(|u| u.program_list_id() == list_id && u.is_active())
            .map(UnitNode::unit_id)
            .ok_or(MidiUnitProgramError::ProgramListNotFound { list_id })?;
        let target_index = {
            let list = self
                .program_lists
                .get(&list_id)
                .ok_or(MidiUnitProgramError::ProgramListNotFound { list_id })?;
            list.index_from_normalized(normalized_value)?
        };
        self.begin_program_switch(target_unit_id, target_index)
    }

    pub fn active_program_info(
        &self,
        unit_id: i32,
    ) -> Result<&ProgramAttributes, MidiUnitProgramError> {
        let unit = self
            .units
            .get(&unit_id)
            .ok_or(MidiUnitProgramError::UnitNotFound { unit_id })?;
        let list_id = unit.program_list_id();
        if list_id == NO_PROGRAM_LIST_ID {
            return Err(MidiUnitProgramError::UnitHasNoProgramList { unit_id });
        }
        let list = self
            .program_lists
            .get(&list_id)
            .ok_or(MidiUnitProgramError::ProgramListNotFound { list_id })?;
        list.program(list.active_program_index)
    }

    pub fn pitch_name_for_active_program(
        &self,
        unit_id: i32,
        pitch: u8,
    ) -> Result<Option<&str>, MidiUnitProgramError> {
        let program = self.active_program_info(unit_id)?;
        Ok(program.pitch_names.get(&pitch).map(String::as_str))
    }

    pub fn dispatch_midi_event(
        &self,
        key: MidiMappingKey,
        value: MidiEventValue,
        sample_offset: u32,
    ) -> Result<ParameterChangeEvent, MidiUnitProgramError> {
        let target = self.midi_mappings.resolve(key).copied().ok_or_else(|| {
            MidiUnitProgramError::MappingNotFound {
                bus_index: key.bus_index(),
                channel: key.channel(),
                controller: key.controller(),
            }
        })?;
        if let Some(uid) = target.unit_id() {
            let unit = self
                .units
                .get(&uid)
                .ok_or(MidiUnitProgramError::UnitNotFound { unit_id: uid })?;
            if !unit.is_active() {
                return Err(MidiUnitProgramError::UnitNotFound { unit_id: uid });
            }
        }
        self.midi_mappings
            .translate_event(key, value, sample_offset)
    }

    pub fn snapshot_state(&self) -> HostSnapshot {
        let active_programs = self
            .program_lists
            .iter()
            .map(|(&id, list)| (id, list.active_program_index))
            .collect();
        let list_revisions = self
            .program_lists
            .iter()
            .map(|(&id, list)| (id, list.revision))
            .collect();
        let mappings = self
            .midi_mappings
            .entries()
            .map(|(&k, &v)| (k, v))
            .collect();
        HostSnapshot {
            selected_unit_id: self.selected_unit_id,
            active_programs,
            list_revisions,
            mappings,
        }
    }

    pub fn restore_state(&mut self, snapshot: &HostSnapshot) -> Result<(), MidiUnitProgramError> {
        if !self.units.contains_key(&snapshot.selected_unit_id) {
            return Err(MidiUnitProgramError::UnitNotFound {
                unit_id: snapshot.selected_unit_id,
            });
        }
        for (&list_id, &program_index) in &snapshot.active_programs {
            let list = self
                .program_lists
                .get(&list_id)
                .ok_or(MidiUnitProgramError::ProgramListNotFound { list_id })?;
            if program_index >= list.program_count() {
                return Err(MidiUnitProgramError::InvalidProgramIndex {
                    list_id,
                    program_index,
                    program_count: list.program_count(),
                });
            }
        }
        let mut rebuilt = MidiMappingRegistry::new();
        for (&key, &target) in &snapshot.mappings {
            rebuilt.register(key, target)?;
        }
        self.selected_unit_id = snapshot.selected_unit_id;
        for (&list_id, &program_index) in &snapshot.active_programs {
            if let Some(list) = self.program_lists.get_mut(&list_id) {
                list.active_program_index = program_index;
                list.switch_in_progress = false;
                if let Some(&rev) = snapshot.list_revisions.get(&list_id) {
                    list.revision = rev;
                }
            }
        }
        self.midi_mappings = rebuilt;
        Ok(())
    }

    fn validate_no_cycle(
        &self,
        new_unit_id: i32,
        parent_id: i32,
    ) -> Result<(), MidiUnitProgramError> {
        let mut visited = BTreeSet::new();
        visited.insert(new_unit_id);
        let mut current = parent_id;
        let mut depth = 1usize;
        while current != NO_PARENT_UNIT_ID {
            if !visited.insert(current) {
                return Err(MidiUnitProgramError::UnitCycleDetected { unit_id: current });
            }
            if depth >= MAX_HIERARCHY_DEPTH {
                return Err(MidiUnitProgramError::UnitDepthExceeded { unit_id: current });
            }
            let Some(parent_node) = self.units.get(&current) else {
                break;
            };
            current = parent_node.parent_unit_id();
            depth += 1;
        }
        Ok(())
    }
}

fn validate_normalized(value: f64) -> Result<(), MidiUnitProgramError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(MidiUnitProgramError::InvalidNormalizedValue {
            value_bits: value.to_bits(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
