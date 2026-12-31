use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_CC_NUMBER: u8 = 127;
const MAX_HIGH_RES_MSB_CC: u8 = 31;
const HIGH_RES_LSB_OFFSET: u8 = 32;
const MAX_DATA_BYTE: u8 = 127;
const MAX_14BIT_VALUE: u16 = 16_383;
const RELATIVE_CENTER: u8 = 64;
const MAX_PICKUP_TOLERANCE: f64 = 0.5;
const EPSILON: f64 = 1e-12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiLearnError {
    InvalidChannel(u8),
    InvalidCcNumber(u8),
    InvalidHighResMsb(u8),
    InvalidDataByte(u8),
    Invalid14BitValue(u16),
    InvalidParameterTarget(String),
    InvalidRange(String),
    InvalidTakeoverTolerance,
    InvalidRelativeScale,
    InvalidStateTransition {
        required: &'static str,
        actual: &'static str,
    },
    MappingNotFound(String),
    MappingLocked(String),
    UnresolvedConflict,
}

impl fmt::Display for MidiLearnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => {
                write!(f, "无效的 MIDI 通道：{ch}（有效范围为 0 到 15）")
            }
            Self::InvalidCcNumber(cc) => {
                write!(f, "无效的 CC 编号：{cc}（有效范围为 0 到 127）")
            }
            Self::InvalidHighResMsb(cc) => {
                write!(f, "无效的 14 位 CC 高位编号：{cc}（有效范围为 0 到 31）")
            }
            Self::InvalidDataByte(val) => {
                write!(f, "无效的 MIDI 数据字节：{val}（有效范围为 0 到 127）")
            }
            Self::Invalid14BitValue(val) => {
                write!(f, "无效的 14 位 CC 数值：{val}（有效范围为 0 到 16383）")
            }
            Self::InvalidParameterTarget(reason) => {
                write!(f, "参数目标配置无效：{reason}")
            }
            Self::InvalidRange(reason) => {
                write!(f, "映射范围配置无效：{reason}")
            }
            Self::InvalidTakeoverTolerance => {
                write!(f, "软接管容差无效（必须为有限数且位于 0 到 0.5 之间）")
            }
            Self::InvalidRelativeScale => {
                write!(f, "相对编码器步进缩放系数无效（必须为大于 0 的有限数）")
            }
            Self::InvalidStateTransition { required, actual } => {
                write!(f, "状态机流转无效：需要处于{required}，当前处于{actual}")
            }
            Self::MappingNotFound(id) => {
                write!(f, "未找到指定的映射记录：{id}")
            }
            Self::MappingLocked(id) => {
                write!(f, "映射已锁定，禁止修改或移除：{id}")
            }
            Self::UnresolvedConflict => {
                write!(f, "当前存在未裁决的控制器冲突，请先执行冲突裁决")
            }
        }
    }
}

impl Error for MidiLearnError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiChannel(u8);

impl MidiChannel {
    pub fn new(channel: u8) -> Result<Self, MidiLearnError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(MidiLearnError::InvalidChannel(channel));
        }
        Ok(Self(channel))
    }

    pub fn value(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CcNumber(u8);

impl CcNumber {
    pub fn new(cc: u8) -> Result<Self, MidiLearnError> {
        if cc > MAX_CC_NUMBER {
            return Err(MidiLearnError::InvalidCcNumber(cc));
        }
        Ok(Self(cc))
    }

    pub fn value(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CcSource {
    Standard7Bit {
        channel: MidiChannel,
        cc: CcNumber,
    },
    HighRes14Bit {
        channel: MidiChannel,
        msb_cc: CcNumber,
        lsb_cc: CcNumber,
    },
}

impl CcSource {
    pub fn new_7bit(channel: MidiChannel, cc: CcNumber) -> Self {
        Self::Standard7Bit { channel, cc }
    }

    pub fn new_14bit(channel: MidiChannel, msb_cc: CcNumber) -> Result<Self, MidiLearnError> {
        if msb_cc.value() > MAX_HIGH_RES_MSB_CC {
            return Err(MidiLearnError::InvalidHighResMsb(msb_cc.value()));
        }
        let lsb_cc = CcNumber::new(msb_cc.value() + HIGH_RES_LSB_OFFSET)?;
        Ok(Self::HighRes14Bit {
            channel,
            msb_cc,
            lsb_cc,
        })
    }

    pub fn channel(&self) -> MidiChannel {
        match self {
            Self::Standard7Bit { channel, .. } | Self::HighRes14Bit { channel, .. } => *channel,
        }
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        if self.channel() != other.channel() {
            return false;
        }
        match (self, other) {
            (Self::Standard7Bit { cc: a, .. }, Self::Standard7Bit { cc: b, .. }) => a == b,
            (Self::Standard7Bit { cc, .. }, Self::HighRes14Bit { msb_cc, lsb_cc, .. })
            | (Self::HighRes14Bit { msb_cc, lsb_cc, .. }, Self::Standard7Bit { cc, .. }) => {
                cc == msb_cc || cc == lsb_cc
            }
            (
                Self::HighRes14Bit {
                    msb_cc: a_msb,
                    lsb_cc: a_lsb,
                    ..
                },
                Self::HighRes14Bit {
                    msb_cc: b_msb,
                    lsb_cc: b_lsb,
                    ..
                },
            ) => a_msb == b_msb || a_msb == b_lsb || a_lsb == b_msb || a_lsb == b_lsb,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterTarget {
    pub param_id: String,
    pub display_name: String,
    pub min_value: f64,
    pub max_value: f64,
}

impl ParameterTarget {
    pub fn new(
        param_id: String,
        display_name: String,
        min_value: f64,
        max_value: f64,
    ) -> Result<Self, MidiLearnError> {
        if param_id.trim().is_empty() {
            return Err(MidiLearnError::InvalidParameterTarget(
                "参数标识不能为空".to_string(),
            ));
        }
        if !min_value.is_finite() || !max_value.is_finite() {
            return Err(MidiLearnError::InvalidParameterTarget(
                "参数最小与最大值必须为有限数".to_string(),
            ));
        }
        if min_value >= max_value {
            return Err(MidiLearnError::InvalidParameterTarget(
                "参数最小值必须严格小于最大值".to_string(),
            ));
        }
        Ok(Self {
            param_id,
            display_name,
            min_value,
            max_value,
        })
    }

    pub fn denormalize(&self, normalized: f64) -> f64 {
        let clamped = normalized.clamp(0.0, 1.0);
        self.min_value + (self.max_value - self.min_value) * clamped
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelativeEncoding {
    TwosComplement,
    OffsetBinary,
}

pub fn decode_relative_delta(
    encoding: RelativeEncoding,
    raw_value: u8,
) -> Result<i8, MidiLearnError> {
    if raw_value > MAX_DATA_BYTE {
        return Err(MidiLearnError::InvalidDataByte(raw_value));
    }
    let delta = match encoding {
        RelativeEncoding::TwosComplement => {
            if raw_value == 0 || raw_value == RELATIVE_CENTER {
                0
            } else if raw_value < RELATIVE_CENTER {
                raw_value as i8
            } else {
                (i16::from(raw_value) - 128) as i8
            }
        }
        RelativeEncoding::OffsetBinary => (i16::from(raw_value) - i16::from(RELATIVE_CENTER)) as i8,
    };
    Ok(delta)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ControlMode {
    Absolute,
    Relative {
        encoding: RelativeEncoding,
        step_scale: f64,
    },
}

impl ControlMode {
    pub fn relative(encoding: RelativeEncoding, step_scale: f64) -> Result<Self, MidiLearnError> {
        if !step_scale.is_finite() || step_scale <= 0.0 {
            return Err(MidiLearnError::InvalidRelativeScale);
        }
        Ok(Self::Relative {
            encoding,
            step_scale,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MappingRange {
    pub normalized_min: f64,
    pub normalized_max: f64,
    pub inverted: bool,
}

impl MappingRange {
    pub fn new(
        normalized_min: f64,
        normalized_max: f64,
        inverted: bool,
    ) -> Result<Self, MidiLearnError> {
        if !normalized_min.is_finite() || !normalized_max.is_finite() {
            return Err(MidiLearnError::InvalidRange(
                "归一化边界必须为有限数".to_string(),
            ));
        }
        if !(0.0..=1.0).contains(&normalized_min) || !(0.0..=1.0).contains(&normalized_max) {
            return Err(MidiLearnError::InvalidRange(
                "归一化边界必须位于 0.0 到 1.0 之间".to_string(),
            ));
        }
        if normalized_min >= normalized_max {
            return Err(MidiLearnError::InvalidRange(
                "归一化下界必须严格小于上界".to_string(),
            ));
        }
        Ok(Self {
            normalized_min,
            normalized_max,
            inverted,
        })
    }

    pub fn full(inverted: bool) -> Self {
        Self {
            normalized_min: 0.0,
            normalized_max: 1.0,
            inverted,
        }
    }

    pub fn apply_normalized(&self, raw_norm: f64) -> f64 {
        let clamped = raw_norm.clamp(0.0, 1.0);
        let oriented = if self.inverted {
            1.0 - clamped
        } else {
            clamped
        };
        self.normalized_min + (self.normalized_max - self.normalized_min) * oriented
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TakeoverMode {
    Immediate,
    Pickup { tolerance: f64 },
}

impl TakeoverMode {
    pub fn pickup(tolerance: f64) -> Result<Self, MidiLearnError> {
        if !tolerance.is_finite() || tolerance <= 0.0 || tolerance > MAX_PICKUP_TOLERANCE {
            return Err(MidiLearnError::InvalidTakeoverTolerance);
        }
        Ok(Self::Pickup { tolerance })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PickupTracker {
    engaged: bool,
    last_controller_norm: Option<f64>,
    last_target_norm: f64,
}

impl PickupTracker {
    pub fn new(initial_target_norm: f64) -> Self {
        Self {
            engaged: false,
            last_controller_norm: None,
            last_target_norm: initial_target_norm.clamp(0.0, 1.0),
        }
    }

    pub fn is_engaged(&self) -> bool {
        self.engaged
    }

    pub fn last_target_norm(&self) -> f64 {
        self.last_target_norm
    }

    pub fn sync_target(&mut self, new_target_norm: f64) {
        let clamped = new_target_norm.clamp(0.0, 1.0);
        if (clamped - self.last_target_norm).abs() > EPSILON {
            self.last_target_norm = clamped;
            self.engaged = false;
        }
    }

    pub fn process_absolute(&mut self, controller_norm: f64, mode: TakeoverMode) -> Option<f64> {
        let next = controller_norm.clamp(0.0, 1.0);
        match mode {
            TakeoverMode::Immediate => {
                self.engaged = true;
                self.last_controller_norm = Some(next);
                self.last_target_norm = next;
                Some(next)
            }
            TakeoverMode::Pickup { tolerance } => {
                if self.engaged {
                    self.last_controller_norm = Some(next);
                    self.last_target_norm = next;
                    return Some(next);
                }
                let within_window = (next - self.last_target_norm).abs() <= tolerance;
                let crossed = match self.last_controller_norm {
                    Some(prev) => {
                        (prev < self.last_target_norm && next > self.last_target_norm)
                            || (prev > self.last_target_norm && next < self.last_target_norm)
                    }
                    None => false,
                };
                self.last_controller_norm = Some(next);
                if within_window || crossed {
                    self.engaged = true;
                    self.last_target_norm = next;
                    Some(next)
                } else {
                    None
                }
            }
        }
    }

    pub fn apply_relative_delta(&mut self, delta_norm: f64) -> f64 {
        let updated = (self.last_target_norm + delta_norm).clamp(0.0, 1.0);
        self.engaged = true;
        self.last_target_norm = updated;
        updated
    }
}

#[derive(Debug, Clone, Default)]
pub struct HighResCcAssembler {
    pending_msb: BTreeMap<(u8, u8), u8>,
}

impl HighResCcAssembler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn feed_msb(
        &mut self,
        channel: MidiChannel,
        msb_cc: CcNumber,
        value: u8,
    ) -> Result<(), MidiLearnError> {
        if msb_cc.value() > MAX_HIGH_RES_MSB_CC {
            return Err(MidiLearnError::InvalidHighResMsb(msb_cc.value()));
        }
        if value > MAX_DATA_BYTE {
            return Err(MidiLearnError::InvalidDataByte(value));
        }
        self.pending_msb
            .insert((channel.value(), msb_cc.value()), value);
        Ok(())
    }

    pub fn feed_lsb(
        &mut self,
        channel: MidiChannel,
        lsb_cc: CcNumber,
        value: u8,
    ) -> Result<Option<(CcNumber, u16)>, MidiLearnError> {
        if value > MAX_DATA_BYTE {
            return Err(MidiLearnError::InvalidDataByte(value));
        }
        if lsb_cc.value() < HIGH_RES_LSB_OFFSET
            || lsb_cc.value() > MAX_HIGH_RES_MSB_CC + HIGH_RES_LSB_OFFSET
        {
            return Ok(None);
        }
        let msb_num = lsb_cc.value() - HIGH_RES_LSB_OFFSET;
        let Some(&msb_val) = self.pending_msb.get(&(channel.value(), msb_num)) else {
            return Ok(None);
        };
        let combined = ((msb_val as u16) << 7) | (value as u16);
        let msb_cc = CcNumber::new(msb_num)?;
        Ok(Some((msb_cc, combined)))
    }
}

pub fn normalize_7bit(value: u8) -> Result<f64, MidiLearnError> {
    if value > MAX_DATA_BYTE {
        return Err(MidiLearnError::InvalidDataByte(value));
    }
    Ok(f64::from(value) / f64::from(MAX_DATA_BYTE))
}

pub fn normalize_14bit(value: u16) -> Result<f64, MidiLearnError> {
    if value > MAX_14BIT_VALUE {
        return Err(MidiLearnError::Invalid14BitValue(value));
    }
    Ok(f64::from(value) / f64::from(MAX_14BIT_VALUE))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictResolution {
    ReplaceExisting,
    KeepExisting,
    AllowShared,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LearnState {
    Idle,
    WaitingForLearn {
        target_param_id: String,
    },
    Captured {
        target_param_id: String,
        source: CcSource,
    },
    Conflict {
        target_param_id: String,
        source: CcSource,
        existing_mapping_ids: Vec<String>,
    },
    Locked {
        target_param_id: String,
        mapping_id: String,
    },
}

impl LearnState {
    fn label(&self) -> &'static str {
        match self {
            Self::Idle => "空闲状态",
            Self::WaitingForLearn { .. } => "待学习状态",
            Self::Captured { .. } => "已捕获状态",
            Self::Conflict { .. } => "冲突裁决状态",
            Self::Locked { .. } => "锁定状态",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiLearnMapping {
    pub id: String,
    pub source: CcSource,
    pub target: ParameterTarget,
    pub control_mode: ControlMode,
    pub range: MappingRange,
    pub takeover: TakeoverMode,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiLearnEventResult {
    pub mapping_id: String,
    pub param_id: String,
    pub normalized_value: f64,
    pub mapped_value: f64,
}

#[derive(Debug, Clone)]
pub struct MidiLearnEngine {
    state: LearnState,
    mappings: Vec<MidiLearnMapping>,
    trackers: BTreeMap<String, PickupTracker>,
    assembler: HighResCcAssembler,
    next_id: u64,
}

impl Default for MidiLearnEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl MidiLearnEngine {
    pub fn new() -> Self {
        Self {
            state: LearnState::Idle,
            mappings: Vec::new(),
            trackers: BTreeMap::new(),
            assembler: HighResCcAssembler::new(),
            next_id: 1,
        }
    }

    pub fn state(&self) -> &LearnState {
        &self.state
    }

    pub fn mappings(&self) -> &[MidiLearnMapping] {
        &self.mappings
    }

    pub fn begin_learn(&mut self, param_id: &str) -> Result<&LearnState, MidiLearnError> {
        if param_id.trim().is_empty() {
            return Err(MidiLearnError::InvalidParameterTarget(
                "参数标识不能为空".to_string(),
            ));
        }
        if matches!(self.state, LearnState::Locked { .. }) {
            return Err(MidiLearnError::InvalidStateTransition {
                required: "空闲状态或待学习状态",
                actual: self.state.label(),
            });
        }
        self.state = LearnState::WaitingForLearn {
            target_param_id: param_id.to_string(),
        };
        Ok(&self.state)
    }

    pub fn cancel_learn(&mut self) {
        if !matches!(self.state, LearnState::Locked { .. }) {
            self.state = LearnState::Idle;
        }
    }

    pub fn capture_source(&mut self, source: CcSource) -> Result<&LearnState, MidiLearnError> {
        let target_param_id = match &self.state {
            LearnState::WaitingForLearn { target_param_id } => target_param_id.clone(),
            other => {
                return Err(MidiLearnError::InvalidStateTransition {
                    required: "待学习状态",
                    actual: other.label(),
                });
            }
        };
        let existing_mapping_ids: Vec<String> = self
            .mappings
            .iter()
            .filter(|m| m.source.overlaps(&source))
            .map(|m| m.id.clone())
            .collect();
        if existing_mapping_ids.is_empty() {
            self.state = LearnState::Captured {
                target_param_id,
                source,
            };
        } else {
            self.state = LearnState::Conflict {
                target_param_id,
                source,
                existing_mapping_ids,
            };
        }
        Ok(&self.state)
    }

    pub fn commit_captured(
        &mut self,
        target: ParameterTarget,
        control_mode: ControlMode,
        range: MappingRange,
        takeover: TakeoverMode,
        initial_target_norm: f64,
    ) -> Result<String, MidiLearnError> {
        let source = match &self.state {
            LearnState::Captured {
                target_param_id,
                source,
            } => {
                if target_param_id != &target.param_id {
                    return Err(MidiLearnError::InvalidParameterTarget(
                        "提交的参数标识与待学习目标不一致".to_string(),
                    ));
                }
                *source
            }
            LearnState::Conflict { .. } => {
                return Err(MidiLearnError::UnresolvedConflict);
            }
            other => {
                return Err(MidiLearnError::InvalidStateTransition {
                    required: "已捕获状态",
                    actual: other.label(),
                });
            }
        };
        let id = self.insert_mapping(
            source,
            target,
            control_mode,
            range,
            takeover,
            initial_target_norm,
        );
        self.state = LearnState::Idle;
        Ok(id)
    }

    pub fn resolve_conflict(
        &mut self,
        resolution: ConflictResolution,
        target: ParameterTarget,
        control_mode: ControlMode,
        range: MappingRange,
        takeover: TakeoverMode,
        initial_target_norm: f64,
    ) -> Result<Option<String>, MidiLearnError> {
        let (source, existing_ids) = match &self.state {
            LearnState::Conflict {
                target_param_id,
                source,
                existing_mapping_ids,
            } => {
                if target_param_id != &target.param_id {
                    return Err(MidiLearnError::InvalidParameterTarget(
                        "裁决的参数标识与冲突目标不一致".to_string(),
                    ));
                }
                (*source, existing_mapping_ids.clone())
            }
            other => {
                return Err(MidiLearnError::InvalidStateTransition {
                    required: "冲突裁决状态",
                    actual: other.label(),
                });
            }
        };

        match resolution {
            ConflictResolution::KeepExisting => {
                self.state = LearnState::Idle;
                Ok(None)
            }
            ConflictResolution::ReplaceExisting => {
                for existing_id in &existing_ids {
                    if let Some(m) = self.mappings.iter().find(|item| &item.id == existing_id)
                        && m.locked
                    {
                        return Err(MidiLearnError::MappingLocked(existing_id.clone()));
                    }
                }
                self.mappings.retain(|m| !existing_ids.contains(&m.id));
                for existing_id in &existing_ids {
                    self.trackers.remove(existing_id);
                }
                let id = self.insert_mapping(
                    source,
                    target,
                    control_mode,
                    range,
                    takeover,
                    initial_target_norm,
                );
                self.state = LearnState::Idle;
                Ok(Some(id))
            }
            ConflictResolution::AllowShared => {
                let id = self.insert_mapping(
                    source,
                    target,
                    control_mode,
                    range,
                    takeover,
                    initial_target_norm,
                );
                self.state = LearnState::Idle;
                Ok(Some(id))
            }
        }
    }

    pub fn lock_mapping(&mut self, mapping_id: &str) -> Result<&LearnState, MidiLearnError> {
        let mapping = self
            .mappings
            .iter_mut()
            .find(|m| m.id == mapping_id)
            .ok_or_else(|| MidiLearnError::MappingNotFound(mapping_id.to_string()))?;
        mapping.locked = true;
        self.state = LearnState::Locked {
            target_param_id: mapping.target.param_id.clone(),
            mapping_id: mapping.id.clone(),
        };
        Ok(&self.state)
    }

    pub fn unlock_mapping(&mut self, mapping_id: &str) -> Result<&LearnState, MidiLearnError> {
        let mapping = self
            .mappings
            .iter_mut()
            .find(|m| m.id == mapping_id)
            .ok_or_else(|| MidiLearnError::MappingNotFound(mapping_id.to_string()))?;
        mapping.locked = false;
        if let LearnState::Locked {
            mapping_id: locked_id,
            ..
        } = &self.state
            && locked_id == mapping_id
        {
            self.state = LearnState::Idle;
        }
        Ok(&self.state)
    }

    pub fn remove_mapping(&mut self, mapping_id: &str) -> Result<(), MidiLearnError> {
        let pos = self
            .mappings
            .iter()
            .position(|m| m.id == mapping_id)
            .ok_or_else(|| MidiLearnError::MappingNotFound(mapping_id.to_string()))?;
        if self.mappings[pos].locked {
            return Err(MidiLearnError::MappingLocked(mapping_id.to_string()));
        }
        self.mappings.remove(pos);
        self.trackers.remove(mapping_id);
        Ok(())
    }

    pub fn sync_parameter_normalized(&mut self, param_id: &str, new_target_norm: f64) {
        let ids: Vec<String> = self
            .mappings
            .iter()
            .filter(|m| m.target.param_id == param_id)
            .map(|m| m.id.clone())
            .collect();
        for id in ids {
            if let Some(tracker) = self.trackers.get_mut(&id) {
                tracker.sync_target(new_target_norm);
            }
        }
    }

    pub fn handle_cc_7bit(
        &mut self,
        channel: MidiChannel,
        cc: CcNumber,
        raw_value: u8,
    ) -> Result<Vec<MidiLearnEventResult>, MidiLearnError> {
        let abs_norm = normalize_7bit(raw_value)?;
        if cc.value() <= MAX_HIGH_RES_MSB_CC {
            self.assembler.feed_msb(channel, cc, raw_value)?;
        }
        let mut results = Vec::new();
        for mapping in &self.mappings {
            if let CcSource::Standard7Bit {
                channel: m_ch,
                cc: m_cc,
            } = mapping.source
                && m_ch == channel
                && m_cc == cc
            {
                let tracker = self
                    .trackers
                    .entry(mapping.id.clone())
                    .or_insert_with(|| PickupTracker::new(0.0));
                if let Some(res) = apply_mapping_event(mapping, tracker, abs_norm, raw_value)? {
                    results.push(res);
                }
            }
        }
        if let Some((msb_cc, combined_14)) = self.assembler.feed_lsb(channel, cc, raw_value)? {
            let mut high_res_results = self.handle_cc_14bit(channel, msb_cc, combined_14)?;
            results.append(&mut high_res_results);
        }
        Ok(results)
    }

    pub fn handle_cc_14bit(
        &mut self,
        channel: MidiChannel,
        msb_cc: CcNumber,
        raw_14bit: u16,
    ) -> Result<Vec<MidiLearnEventResult>, MidiLearnError> {
        let abs_norm = normalize_14bit(raw_14bit)?;
        let mut results = Vec::new();
        for mapping in &self.mappings {
            if let CcSource::HighRes14Bit {
                channel: m_ch,
                msb_cc: m_msb,
                ..
            } = mapping.source
                && m_ch == channel
                && m_msb == msb_cc
            {
                let tracker = self
                    .trackers
                    .entry(mapping.id.clone())
                    .or_insert_with(|| PickupTracker::new(0.0));
                let scaled_norm = mapping.range.apply_normalized(abs_norm);
                if let Some(accepted) = tracker.process_absolute(scaled_norm, mapping.takeover) {
                    results.push(MidiLearnEventResult {
                        mapping_id: mapping.id.clone(),
                        param_id: mapping.target.param_id.clone(),
                        normalized_value: accepted,
                        mapped_value: mapping.target.denormalize(accepted),
                    });
                }
            }
        }
        Ok(results)
    }

    fn insert_mapping(
        &mut self,
        source: CcSource,
        target: ParameterTarget,
        control_mode: ControlMode,
        range: MappingRange,
        takeover: TakeoverMode,
        initial_target_norm: f64,
    ) -> String {
        let id = format!("ml-{}", self.next_id);
        self.next_id += 1;
        self.trackers
            .insert(id.clone(), PickupTracker::new(initial_target_norm));
        self.mappings.push(MidiLearnMapping {
            id: id.clone(),
            source,
            target,
            control_mode,
            range,
            takeover,
            locked: false,
        });
        id
    }
}

fn apply_mapping_event(
    mapping: &MidiLearnMapping,
    tracker: &mut PickupTracker,
    raw_abs_norm: f64,
    raw_value: u8,
) -> Result<Option<MidiLearnEventResult>, MidiLearnError> {
    let accepted = match mapping.control_mode {
        ControlMode::Absolute => {
            let scaled = mapping.range.apply_normalized(raw_abs_norm);
            tracker.process_absolute(scaled, mapping.takeover)
        }
        ControlMode::Relative {
            encoding,
            step_scale,
        } => {
            let delta = decode_relative_delta(encoding, raw_value)?;
            let signed_delta = if mapping.range.inverted {
                -f64::from(delta)
            } else {
                f64::from(delta)
            };
            Some(tracker.apply_relative_delta(signed_delta * step_scale))
        }
    };
    Ok(accepted.map(|normalized_value| MidiLearnEventResult {
        mapping_id: mapping.id.clone(),
        param_id: mapping.target.param_id.clone(),
        normalized_value,
        mapped_value: mapping.target.denormalize(normalized_value),
    }))
}

#[cfg(test)]
mod tests;
