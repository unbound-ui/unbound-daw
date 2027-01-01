use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_DATA: u8 = 127;
const MAX_HIGH_RES_MSB_CC: u8 = 31;
const HIGH_RES_LSB_OFFSET: u8 = 32;
const BIT7_MAX_F64: f64 = 127.0;
const BIT14_MAX_F64: f64 = 16383.0;
const RELATIVE_CENTER: u8 = 64;
const EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiCcLearnError {
    InvalidChannel { channel: u8 },
    InvalidCcNumber { cc: u8 },
    InvalidDataByte { value: u8 },
    InvalidHighResMsbCc { cc: u8 },
    InvalidRange,
    InvalidTolerance,
    InvalidCurveExponent,
    InvalidDeadzone,
    InvalidScaleStrength,
    InvalidEncoderStep,
    EmptyTargetId,
    EmptyDeviceId,
    BindingAlreadyExists,
    BindingNotFound { binding_id: u64 },
    LearnSessionNotArmed,
    InvalidNormalizedValue,
    InvalidMaxTargets,
    MultiTargetLimitReached { max_targets: usize },
}

impl fmt::Display for MidiCcLearnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道编号无效（{channel}），必须位于 0 到 15 之间")
            }
            Self::InvalidCcNumber { cc } => {
                write!(f, "MIDI 控制号无效（{cc}），必须位于 0 到 127 之间")
            }
            Self::InvalidDataByte { value } => {
                write!(f, "MIDI 数据字节无效（{value}），必须位于 0 到 127 之间")
            }
            Self::InvalidHighResMsbCc { cc } => {
                write!(
                    f,
                    "14 位高分辨率 MSB 控制号无效（{cc}），必须位于 0 到 31 之间"
                )
            }
            Self::InvalidRange => {
                write!(f, "参数映射范围无效，最小值必须小于最大值且为有限数值")
            }
            Self::InvalidTolerance => {
                write!(
                    f,
                    "软接管容差或滞回参数无效，必须为非负有限数值且滞回不小于容差"
                )
            }
            Self::InvalidCurveExponent => {
                write!(f, "曲线映射参数无效，必须为正有限数值")
            }
            Self::InvalidDeadzone => {
                write!(f, "死区阈值无效，上下死区必须非负且总和小于 1.0")
            }
            Self::InvalidScaleStrength => {
                write!(
                    f,
                    "渐进缩放收敛系数或吸附阈值无效，收敛系数须在 (0.0, 1.0] 内且吸附阈值非负"
                )
            }
            Self::InvalidEncoderStep => {
                write!(
                    f,
                    "相对编码器步进参数无效，步长必须为正有限数值且加速系数非负"
                )
            }
            Self::EmptyTargetId => write!(f, "目标参数标识不能为空"),
            Self::EmptyDeviceId => write!(f, "控制器设备标识不能为空"),
            Self::BindingAlreadyExists => {
                write!(f, "同通道同控制号已存在独占绑定，已拒绝冲突写入")
            }
            Self::BindingNotFound { binding_id } => {
                write!(f, "未找到编号为 {binding_id} 的控制器映射绑定")
            }
            Self::LearnSessionNotArmed => {
                write!(f, "当前未处于 MIDI Learn 监听状态")
            }
            Self::InvalidNormalizedValue => {
                write!(f, "归一化参数值无效，必须位于 [0.0, 1.0] 之间且为有限数值")
            }
            Self::InvalidMaxTargets => {
                write!(f, "多目标扇出绑定上限必须大于 0")
            }
            Self::MultiTargetLimitReached { max_targets } => {
                write!(
                    f,
                    "同通道同控制号的多目标绑定数量已达到上限（{max_targets}）"
                )
            }
        }
    }
}

impl Error for MidiCcLearnError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MidiChannel(u8);

impl MidiChannel {
    pub fn new(channel: u8) -> Result<Self, MidiCcLearnError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(MidiCcLearnError::InvalidChannel { channel });
        }
        Ok(Self(channel))
    }

    pub fn value(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MidiCcNumber(u8);

impl MidiCcNumber {
    pub fn new(cc: u8) -> Result<Self, MidiCcLearnError> {
        if cc > MAX_MIDI_DATA {
            return Err(MidiCcLearnError::InvalidCcNumber { cc });
        }
        Ok(Self(cc))
    }

    pub fn value(self) -> u8 {
        self.0
    }

    pub fn high_res_lsb_pair(self) -> Result<Self, MidiCcLearnError> {
        if self.0 > MAX_HIGH_RES_MSB_CC {
            return Err(MidiCcLearnError::InvalidHighResMsbCc { cc: self.0 });
        }
        Ok(Self(self.0 + HIGH_RES_LSB_OFFSET))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ControllerSourceKey {
    device_id: String,
    channel: MidiChannel,
    cc: MidiCcNumber,
}

impl ControllerSourceKey {
    pub fn new(
        device_id: impl Into<String>,
        channel: MidiChannel,
        cc: MidiCcNumber,
    ) -> Result<Self, MidiCcLearnError> {
        let device_id = device_id.into();
        if device_id.trim().is_empty() {
            return Err(MidiCcLearnError::EmptyDeviceId);
        }
        Ok(Self {
            device_id,
            channel,
            cc,
        })
    }

    pub fn device_id(&self) -> &str {
        &self.device_id
    }

    pub fn channel(&self) -> MidiChannel {
        self.channel
    }

    pub fn cc(&self) -> MidiCcNumber {
        self.cc
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ParameterTargetId(String);

impl ParameterTargetId {
    pub fn new(id: impl Into<String>) -> Result<Self, MidiCcLearnError> {
        let id = id.into();
        if id.trim().is_empty() {
            return Err(MidiCcLearnError::EmptyTargetId);
        }
        Ok(Self(id))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BindingId(u64);

impl BindingId {
    pub fn raw(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelativeEncoding {
    TwosComplement,
    BinaryOffset,
    SignMagnitude,
}

impl RelativeEncoding {
    pub fn decode_steps(self, value: u8) -> Result<i16, MidiCcLearnError> {
        if value > MAX_MIDI_DATA {
            return Err(MidiCcLearnError::InvalidDataByte { value });
        }
        let steps = match self {
            Self::TwosComplement => {
                if value == 0 || value == RELATIVE_CENTER {
                    0
                } else if value < RELATIVE_CENTER {
                    i16::from(value)
                } else {
                    -(128 - i16::from(value))
                }
            }
            Self::BinaryOffset => i16::from(value) - i16::from(RELATIVE_CENTER),
            Self::SignMagnitude => {
                if value < RELATIVE_CENTER {
                    i16::from(value)
                } else {
                    -(i16::from(value - RELATIVE_CENTER))
                }
            }
        };
        Ok(steps)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CcResolutionMode {
    Bit7,
    Bit14MsbLsb {
        lsb_cc: MidiCcNumber,
        require_lsb_commit: bool,
    },
    RelativeEncoder {
        encoding: RelativeEncoding,
        step_size: f64,
        acceleration: f64,
    },
}

impl CcResolutionMode {
    pub fn validate(self, msb_cc: MidiCcNumber) -> Result<(), MidiCcLearnError> {
        match self {
            Self::Bit7 => Ok(()),
            Self::Bit14MsbLsb { lsb_cc, .. } => {
                let expected = msb_cc.high_res_lsb_pair()?;
                if lsb_cc != expected {
                    return Err(MidiCcLearnError::InvalidCcNumber { cc: lsb_cc.value() });
                }
                Ok(())
            }
            Self::RelativeEncoder {
                step_size,
                acceleration,
                ..
            } => {
                if !step_size.is_finite()
                    || step_size <= 0.0
                    || !acceleration.is_finite()
                    || acceleration < 0.0
                {
                    return Err(MidiCcLearnError::InvalidEncoderStep);
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiCcMessage {
    source: ControllerSourceKey,
    value: u8,
    timestamp_ms: u64,
}

impl MidiCcMessage {
    pub fn new(
        source: ControllerSourceKey,
        value: u8,
        timestamp_ms: u64,
    ) -> Result<Self, MidiCcLearnError> {
        if value > MAX_MIDI_DATA {
            return Err(MidiCcLearnError::InvalidDataByte { value });
        }
        Ok(Self {
            source,
            value,
            timestamp_ms,
        })
    }

    pub fn source(&self) -> &ControllerSourceKey {
        &self.source
    }

    pub fn value(&self) -> u8 {
        self.value
    }

    pub fn timestamp_ms(&self) -> u64 {
        self.timestamp_ms
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CurveType {
    Linear,
    Logarithmic { exponent: f64 },
    Exponential { steepness: f64 },
}

impl CurveType {
    pub fn validate(self) -> Result<(), MidiCcLearnError> {
        match self {
            Self::Linear => Ok(()),
            Self::Logarithmic { exponent } => {
                if !exponent.is_finite() || exponent <= 0.0 {
                    return Err(MidiCcLearnError::InvalidCurveExponent);
                }
                Ok(())
            }
            Self::Exponential { steepness } => {
                if !steepness.is_finite() || steepness <= 0.0 {
                    return Err(MidiCcLearnError::InvalidCurveExponent);
                }
                Ok(())
            }
        }
    }

    pub fn shape(self, t: f64) -> f64 {
        let clamped = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => clamped,
            Self::Logarithmic { exponent } => clamped.powf(exponent),
            Self::Exponential { steepness } => {
                let denom = steepness.exp() - 1.0;
                if denom.abs() <= EPSILON {
                    clamped
                } else {
                    ((steepness * clamped).exp() - 1.0) / denom
                }
            }
        }
    }

    pub fn invert_shape(self, y: f64) -> f64 {
        let clamped = y.clamp(0.0, 1.0);
        match self {
            Self::Linear => clamped,
            Self::Logarithmic { exponent } => clamped.powf(1.0 / exponent),
            Self::Exponential { steepness } => {
                let denom = steepness.exp() - 1.0;
                if denom.abs() <= EPSILON {
                    clamped
                } else {
                    (1.0 + clamped * denom).ln() / steepness
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RangeMappingSpec {
    pub output_min: f64,
    pub output_max: f64,
    pub inverted: bool,
    pub low_deadzone: f64,
    pub high_deadzone: f64,
    pub curve: CurveType,
}

impl RangeMappingSpec {
    pub fn unit_linear() -> Self {
        Self {
            output_min: 0.0,
            output_max: 1.0,
            inverted: false,
            low_deadzone: 0.0,
            high_deadzone: 0.0,
            curve: CurveType::Linear,
        }
    }

    pub fn validate(&self) -> Result<(), MidiCcLearnError> {
        if !self.output_min.is_finite()
            || !self.output_max.is_finite()
            || self.output_min >= self.output_max
        {
            return Err(MidiCcLearnError::InvalidRange);
        }
        if !self.low_deadzone.is_finite()
            || !self.high_deadzone.is_finite()
            || self.low_deadzone < 0.0
            || self.high_deadzone < 0.0
            || self.low_deadzone + self.high_deadzone >= 1.0
        {
            return Err(MidiCcLearnError::InvalidDeadzone);
        }
        self.curve.validate()
    }

    pub fn map_to_normalized_domain(&self, raw_norm: f64) -> Result<f64, MidiCcLearnError> {
        validate_normalized(raw_norm)?;
        self.validate()?;
        let active_span = 1.0 - self.low_deadzone - self.high_deadzone;
        let deadzoned = if raw_norm <= self.low_deadzone {
            0.0
        } else if raw_norm >= 1.0 - self.high_deadzone {
            1.0
        } else {
            (raw_norm - self.low_deadzone) / active_span
        };
        let oriented = if self.inverted {
            1.0 - deadzoned
        } else {
            deadzoned
        };
        Ok(self.curve.shape(oriented).clamp(0.0, 1.0))
    }

    pub fn map_to_output(&self, raw_norm: f64) -> Result<f64, MidiCcLearnError> {
        let shaped = self.map_to_normalized_domain(raw_norm)?;
        Ok(self.output_min + shaped * (self.output_max - self.output_min))
    }

    pub fn normalized_to_output(&self, param_norm: f64) -> Result<f64, MidiCcLearnError> {
        validate_normalized(param_norm)?;
        self.validate()?;
        Ok(self.output_min + param_norm * (self.output_max - self.output_min))
    }

    pub fn invert_output_to_raw(&self, output_value: f64) -> Result<f64, MidiCcLearnError> {
        self.validate()?;
        if !output_value.is_finite() {
            return Err(MidiCcLearnError::InvalidRange);
        }
        let param_norm = ((output_value - self.output_min) / (self.output_max - self.output_min))
            .clamp(0.0, 1.0);
        let oriented = self.curve.invert_shape(param_norm);
        let deadzoned = if self.inverted {
            1.0 - oriented
        } else {
            oriented
        };
        let active_span = 1.0 - self.low_deadzone - self.high_deadzone;
        Ok((self.low_deadzone + deadzoned * active_span).clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TakeoverMode {
    Immediate,
    Pickup {
        catch_tolerance: f64,
        hysteresis: f64,
    },
    ValueScaling {
        convergence_gain: f64,
        snap_threshold: f64,
    },
}

impl TakeoverMode {
    pub fn validate(self) -> Result<(), MidiCcLearnError> {
        match self {
            Self::Immediate => Ok(()),
            Self::Pickup {
                catch_tolerance,
                hysteresis,
            } => {
                if !catch_tolerance.is_finite()
                    || !hysteresis.is_finite()
                    || catch_tolerance < 0.0
                    || hysteresis < catch_tolerance
                    || hysteresis > 1.0
                {
                    return Err(MidiCcLearnError::InvalidTolerance);
                }
                Ok(())
            }
            Self::ValueScaling {
                convergence_gain,
                snap_threshold,
            } => {
                if !convergence_gain.is_finite()
                    || convergence_gain <= 0.0
                    || convergence_gain > 1.0
                    || !snap_threshold.is_finite()
                    || snap_threshold < 0.0
                    || snap_threshold > 1.0
                {
                    return Err(MidiCcLearnError::InvalidScaleStrength);
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakeoverState {
    Engaged,
    WaitingPickup,
    ScalingConvergence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictArbitrationPolicy {
    ExclusiveOverwrite,
    RejectOnConflict,
    MultiTargetFanout { max_targets: usize },
}

impl ConflictArbitrationPolicy {
    pub fn validate(self) -> Result<(), MidiCcLearnError> {
        match self {
            Self::ExclusiveOverwrite | Self::RejectOnConflict => Ok(()),
            Self::MultiTargetFanout { max_targets } => {
                if max_targets == 0 {
                    return Err(MidiCcLearnError::InvalidMaxTargets);
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CcBindingEntry {
    pub binding_id: BindingId,
    pub source: ControllerSourceKey,
    pub target_id: ParameterTargetId,
    pub resolution: CcResolutionMode,
    pub takeover_mode: TakeoverMode,
    pub mapping: RangeMappingSpec,
    pub takeover_state: TakeoverState,
    pub last_hardware_normalized: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConflictResolutionOutcome {
    Created {
        binding_id: BindingId,
        replaced_bindings: Vec<BindingId>,
    },
    UpdatedExisting {
        binding_id: BindingId,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum LearnSessionState {
    Idle,
    Armed {
        target_id: ParameterTargetId,
        resolution: CcResolutionMode,
        takeover_mode: TakeoverMode,
        mapping: RangeMappingSpec,
        conflict_policy: ConflictArbitrationPolicy,
        armed_at_ms: u64,
        timeout_ms: u64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeoverEvaluation {
    pub binding_id: BindingId,
    pub target_id: ParameterTargetId,
    pub previous_normalized: f64,
    pub new_normalized: f64,
    pub mapped_output_value: f64,
    pub applied: bool,
    pub state: TakeoverState,
    pub hardware_normalized: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ProcessCcResult {
    Learned(ConflictResolutionOutcome),
    PendingHighResLsb,
    Dispatched(Vec<TakeoverEvaluation>),
    Unmapped,
}

#[derive(Debug, Clone, Default)]
pub struct MidiCcLearnRegistry {
    next_binding_id: u64,
    bindings: BTreeMap<BindingId, CcBindingEntry>,
    source_index: BTreeMap<ControllerSourceKey, BTreeSet<BindingId>>,
    lsb_index: BTreeMap<ControllerSourceKey, BTreeSet<BindingId>>,
    target_index: BTreeMap<ParameterTargetId, BTreeSet<BindingId>>,
    parameter_values: BTreeMap<ParameterTargetId, f64>,
    high_res_msb_cache: BTreeMap<ControllerSourceKey, u8>,
    learn_state: LearnSessionState,
}

impl Default for LearnSessionState {
    fn default() -> Self {
        Self::Idle
    }
}

impl MidiCcLearnRegistry {
    pub fn new() -> Self {
        Self {
            next_binding_id: 1,
            bindings: BTreeMap::new(),
            source_index: BTreeMap::new(),
            lsb_index: BTreeMap::new(),
            target_index: BTreeMap::new(),
            parameter_values: BTreeMap::new(),
            high_res_msb_cache: BTreeMap::new(),
            learn_state: LearnSessionState::Idle,
        }
    }

    pub fn learn_state(&self) -> &LearnSessionState {
        &self.learn_state
    }

    pub fn arm_learn(
        &mut self,
        target_id: ParameterTargetId,
        resolution: CcResolutionMode,
        takeover_mode: TakeoverMode,
        mapping: RangeMappingSpec,
        conflict_policy: ConflictArbitrationPolicy,
        armed_at_ms: u64,
        timeout_ms: u64,
    ) -> Result<(), MidiCcLearnError> {
        takeover_mode.validate()?;
        mapping.validate()?;
        conflict_policy.validate()?;
        if let CcResolutionMode::RelativeEncoder {
            step_size,
            acceleration,
            ..
        } = resolution
        {
            if !step_size.is_finite()
                || step_size <= 0.0
                || !acceleration.is_finite()
                || acceleration < 0.0
            {
                return Err(MidiCcLearnError::InvalidEncoderStep);
            }
        }
        self.learn_state = LearnSessionState::Armed {
            target_id,
            resolution,
            takeover_mode,
            mapping,
            conflict_policy,
            armed_at_ms,
            timeout_ms,
        };
        Ok(())
    }

    pub fn cancel_learn(&mut self) -> Result<(), MidiCcLearnError> {
        if matches!(self.learn_state, LearnSessionState::Idle) {
            return Err(MidiCcLearnError::LearnSessionNotArmed);
        }
        self.learn_state = LearnSessionState::Idle;
        Ok(())
    }

    pub fn register_binding(
        &mut self,
        source: ControllerSourceKey,
        target_id: ParameterTargetId,
        resolution: CcResolutionMode,
        takeover_mode: TakeoverMode,
        mapping: RangeMappingSpec,
        conflict_policy: ConflictArbitrationPolicy,
    ) -> Result<ConflictResolutionOutcome, MidiCcLearnError> {
        resolution.validate(source.cc())?;
        takeover_mode.validate()?;
        mapping.validate()?;
        conflict_policy.validate()?;

        let existing_ids: Vec<BindingId> = self
            .source_index
            .get(&source)
            .map(|set| set.iter().copied().collect())
            .unwrap_or_default();

        let same_target_id = existing_ids.iter().copied().find(|id| {
            self.bindings
                .get(id)
                .map(|entry| entry.target_id == target_id)
                .unwrap_or(false)
        });

        let mut replaced_bindings = Vec::new();

        match conflict_policy {
            ConflictArbitrationPolicy::ExclusiveOverwrite => {
                for existing_id in existing_ids {
                    self.remove_binding_internal(existing_id);
                    replaced_bindings.push(existing_id);
                }
            }
            ConflictArbitrationPolicy::RejectOnConflict => {
                if !existing_ids.is_empty() {
                    return Err(MidiCcLearnError::BindingAlreadyExists);
                }
            }
            ConflictArbitrationPolicy::MultiTargetFanout { max_targets } => {
                if let Some(existing_id) = same_target_id {
                    self.update_existing_binding(existing_id, resolution, takeover_mode, mapping)?;
                    return Ok(ConflictResolutionOutcome::UpdatedExisting {
                        binding_id: existing_id,
                    });
                }
                if existing_ids.len() >= max_targets {
                    return Err(MidiCcLearnError::MultiTargetLimitReached { max_targets });
                }
            }
        }

        let binding_id = BindingId(self.next_binding_id);
        self.next_binding_id = self.next_binding_id.saturating_add(1);

        let initial_state = initial_takeover_state(takeover_mode);
        let entry = CcBindingEntry {
            binding_id,
            source: source.clone(),
            target_id: target_id.clone(),
            resolution,
            takeover_mode,
            mapping,
            takeover_state: initial_state,
            last_hardware_normalized: None,
        };

        self.insert_binding_indexes(&entry)?;
        self.bindings.insert(binding_id, entry);
        self.parameter_values.entry(target_id).or_insert(0.0);

        Ok(ConflictResolutionOutcome::Created {
            binding_id,
            replaced_bindings,
        })
    }

    pub fn unbind(&mut self, binding_id: BindingId) -> Result<CcBindingEntry, MidiCcLearnError> {
        self.remove_binding_internal(binding_id)
            .ok_or(MidiCcLearnError::BindingNotFound {
                binding_id: binding_id.raw(),
            })
    }

    pub fn unbind_by_target(&mut self, target_id: &ParameterTargetId) -> usize {
        let ids: Vec<BindingId> = self
            .target_index
            .get(target_id)
            .map(|set| set.iter().copied().collect())
            .unwrap_or_default();
        let count = ids.len();
        for id in ids {
            self.remove_binding_internal(id);
        }
        count
    }

    pub fn set_parameter_external(
        &mut self,
        target_id: &ParameterTargetId,
        normalized_value: f64,
    ) -> Result<usize, MidiCcLearnError> {
        validate_normalized(normalized_value)?;
        self.parameter_values
            .insert(target_id.clone(), normalized_value);

        let binding_ids: Vec<BindingId> = self
            .target_index
            .get(target_id)
            .map(|set| set.iter().copied().collect())
            .unwrap_or_default();

        let mut disengaged_count = 0usize;
        for id in binding_ids {
            if let Some(entry) = self.bindings.get_mut(&id) {
                match entry.takeover_mode {
                    TakeoverMode::Immediate => {
                        entry.takeover_state = TakeoverState::Engaged;
                    }
                    TakeoverMode::Pickup { hysteresis, .. } => {
                        let should_disengage = match entry.last_hardware_normalized {
                            Some(last_hw) => (normalized_value - last_hw).abs() > hysteresis,
                            None => true,
                        };
                        if should_disengage {
                            entry.takeover_state = TakeoverState::WaitingPickup;
                            disengaged_count += 1;
                        }
                    }
                    TakeoverMode::ValueScaling { snap_threshold, .. } => {
                        let should_scale = match entry.last_hardware_normalized {
                            Some(last_hw) => (normalized_value - last_hw).abs() > snap_threshold,
                            None => true,
                        };
                        if should_scale {
                            entry.takeover_state = TakeoverState::ScalingConvergence;
                            disengaged_count += 1;
                        }
                    }
                }
            }
        }
        Ok(disengaged_count)
    }

    pub fn process_midi_cc(
        &mut self,
        msg: &MidiCcMessage,
    ) -> Result<ProcessCcResult, MidiCcLearnError> {
        if let Some(learned) = self.try_complete_learn(msg)? {
            return Ok(ProcessCcResult::Learned(learned));
        }

        let mut matched_ids = BTreeSet::new();
        if let Some(direct) = self.source_index.get(msg.source()) {
            for id in direct {
                matched_ids.insert(*id);
            }
        }
        if let Some(lsb_targets) = self.lsb_index.get(msg.source()) {
            for id in lsb_targets {
                matched_ids.insert(*id);
            }
        }

        if matched_ids.is_empty() {
            return Ok(ProcessCcResult::Unmapped);
        }

        let mut evaluations = Vec::new();
        let mut saw_pending_lsb = false;

        for id in matched_ids {
            let Some(entry_snapshot) = self.bindings.get(&id).cloned() else {
                continue;
            };

            let prev_param = self
                .parameter_values
                .get(&entry_snapshot.target_id)
                .copied()
                .unwrap_or(0.0);

            match entry_snapshot.resolution {
                CcResolutionMode::Bit7 => {
                    let raw_norm = f64::from(msg.value()) / BIT7_MAX_F64;
                    let hw_mapped = entry_snapshot.mapping.map_to_normalized_domain(raw_norm)?;
                    let eval = self.apply_absolute_takeover(id, prev_param, hw_mapped)?;
                    evaluations.push(eval);
                }
                CcResolutionMode::Bit14MsbLsb {
                    lsb_cc,
                    require_lsb_commit,
                } => {
                    if msg.source().cc() == entry_snapshot.source.cc() {
                        self.high_res_msb_cache
                            .insert(entry_snapshot.source.clone(), msg.value());
                        if require_lsb_commit {
                            saw_pending_lsb = true;
                            continue;
                        }
                        let raw14 = u16::from(msg.value()) << 7;
                        let raw_norm = f64::from(raw14) / BIT14_MAX_F64;
                        let hw_mapped =
                            entry_snapshot.mapping.map_to_normalized_domain(raw_norm)?;
                        let eval = self.apply_absolute_takeover(id, prev_param, hw_mapped)?;
                        evaluations.push(eval);
                    } else if msg.source().cc() == lsb_cc {
                        let msb = self
                            .high_res_msb_cache
                            .get(&entry_snapshot.source)
                            .copied()
                            .unwrap_or(0);
                        let raw14 = (u16::from(msb) << 7) | u16::from(msg.value());
                        let raw_norm = f64::from(raw14) / BIT14_MAX_F64;
                        let hw_mapped =
                            entry_snapshot.mapping.map_to_normalized_domain(raw_norm)?;
                        let eval = self.apply_absolute_takeover(id, prev_param, hw_mapped)?;
                        evaluations.push(eval);
                    }
                }
                CcResolutionMode::RelativeEncoder {
                    encoding,
                    step_size,
                    acceleration,
                } => {
                    let steps = encoding.decode_steps(msg.value())?;
                    let eval = self.apply_relative_encoder(
                        id,
                        prev_param,
                        steps,
                        step_size,
                        acceleration,
                    )?;
                    evaluations.push(eval);
                }
            }
        }

        if evaluations.is_empty() && saw_pending_lsb {
            return Ok(ProcessCcResult::PendingHighResLsb);
        }

        Ok(ProcessCcResult::Dispatched(evaluations))
    }

    pub fn bindings_for_source(&self, source: &ControllerSourceKey) -> Vec<&CcBindingEntry> {
        self.source_index
            .get(source)
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| self.bindings.get(id))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    }

    pub fn bindings_for_target(&self, target_id: &ParameterTargetId) -> Vec<&CcBindingEntry> {
        self.target_index
            .get(target_id)
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| self.bindings.get(id))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    }

    pub fn parameter_value(&self, target_id: &ParameterTargetId) -> Option<f64> {
        self.parameter_values.get(target_id).copied()
    }

    pub fn binding_count(&self) -> usize {
        self.bindings.len()
    }

    fn try_complete_learn(
        &mut self,
        msg: &MidiCcMessage,
    ) -> Result<Option<ConflictResolutionOutcome>, MidiCcLearnError> {
        let armed_data = match &self.learn_state {
            LearnSessionState::Idle => return Ok(None),
            LearnSessionState::Armed {
                target_id,
                resolution,
                takeover_mode,
                mapping,
                conflict_policy,
                armed_at_ms,
                timeout_ms,
            } => (
                target_id.clone(),
                *resolution,
                *takeover_mode,
                *mapping,
                *conflict_policy,
                *armed_at_ms,
                *timeout_ms,
            ),
        };

        let (
            target_id,
            requested_resolution,
            takeover_mode,
            mapping,
            conflict_policy,
            armed_at_ms,
            timeout_ms,
        ) = armed_data;

        if timeout_ms > 0 && msg.timestamp_ms().saturating_sub(armed_at_ms) > timeout_ms {
            self.learn_state = LearnSessionState::Idle;
            return Ok(None);
        }

        let resolved_resolution = match requested_resolution {
            CcResolutionMode::Bit14MsbLsb {
                require_lsb_commit, ..
            } => {
                let lsb_cc = msg.source().cc().high_res_lsb_pair()?;
                CcResolutionMode::Bit14MsbLsb {
                    lsb_cc,
                    require_lsb_commit,
                }
            }
            other => other,
        };

        let outcome = self.register_binding(
            msg.source().clone(),
            target_id,
            resolved_resolution,
            takeover_mode,
            mapping,
            conflict_policy,
        )?;
        self.learn_state = LearnSessionState::Idle;
        Ok(Some(outcome))
    }

    fn update_existing_binding(
        &mut self,
        binding_id: BindingId,
        resolution: CcResolutionMode,
        takeover_mode: TakeoverMode,
        mapping: RangeMappingSpec,
    ) -> Result<(), MidiCcLearnError> {
        let old_entry =
            self.bindings
                .get(&binding_id)
                .cloned()
                .ok_or(MidiCcLearnError::BindingNotFound {
                    binding_id: binding_id.raw(),
                })?;

        self.remove_lsb_index(&old_entry);

        let updated = CcBindingEntry {
            binding_id,
            source: old_entry.source,
            target_id: old_entry.target_id,
            resolution,
            takeover_mode,
            mapping,
            takeover_state: initial_takeover_state(takeover_mode),
            last_hardware_normalized: old_entry.last_hardware_normalized,
        };

        self.insert_lsb_index(&updated)?;
        self.bindings.insert(binding_id, updated);
        Ok(())
    }

    fn insert_binding_indexes(&mut self, entry: &CcBindingEntry) -> Result<(), MidiCcLearnError> {
        self.source_index
            .entry(entry.source.clone())
            .or_default()
            .insert(entry.binding_id);
        self.target_index
            .entry(entry.target_id.clone())
            .or_default()
            .insert(entry.binding_id);
        self.insert_lsb_index(entry)
    }

    fn insert_lsb_index(&mut self, entry: &CcBindingEntry) -> Result<(), MidiCcLearnError> {
        if let CcResolutionMode::Bit14MsbLsb { lsb_cc, .. } = entry.resolution {
            let lsb_key =
                ControllerSourceKey::new(entry.source.device_id(), entry.source.channel(), lsb_cc)?;
            self.lsb_index
                .entry(lsb_key)
                .or_default()
                .insert(entry.binding_id);
        }
        Ok(())
    }

    fn remove_lsb_index(&mut self, entry: &CcBindingEntry) {
        if let CcResolutionMode::Bit14MsbLsb { lsb_cc, .. } = entry.resolution {
            if let Ok(lsb_key) =
                ControllerSourceKey::new(entry.source.device_id(), entry.source.channel(), lsb_cc)
            {
                let remove_key = if let Some(set) = self.lsb_index.get_mut(&lsb_key) {
                    set.remove(&entry.binding_id);
                    set.is_empty()
                } else {
                    false
                };
                if remove_key {
                    self.lsb_index.remove(&lsb_key);
                }
            }
        }
    }

    fn remove_binding_internal(&mut self, binding_id: BindingId) -> Option<CcBindingEntry> {
        let entry = self.bindings.remove(&binding_id)?;

        let remove_source = if let Some(set) = self.source_index.get_mut(&entry.source) {
            set.remove(&binding_id);
            set.is_empty()
        } else {
            false
        };
        if remove_source {
            self.source_index.remove(&entry.source);
            self.high_res_msb_cache.remove(&entry.source);
        }

        self.remove_lsb_index(&entry);

        let remove_target = if let Some(set) = self.target_index.get_mut(&entry.target_id) {
            set.remove(&binding_id);
            set.is_empty()
        } else {
            false
        };
        if remove_target {
            self.target_index.remove(&entry.target_id);
        }

        Some(entry)
    }

    fn apply_absolute_takeover(
        &mut self,
        binding_id: BindingId,
        prev_param: f64,
        hw_norm: f64,
    ) -> Result<TakeoverEvaluation, MidiCcLearnError> {
        let entry =
            self.bindings
                .get_mut(&binding_id)
                .ok_or(MidiCcLearnError::BindingNotFound {
                    binding_id: binding_id.raw(),
                })?;

        let prev_hw = entry.last_hardware_normalized;
        let (new_param, applied, next_state) = match entry.takeover_mode {
            TakeoverMode::Immediate => (hw_norm, true, TakeoverState::Engaged),
            TakeoverMode::Pickup {
                catch_tolerance, ..
            } => evaluate_pickup(
                entry.takeover_state,
                prev_param,
                prev_hw,
                hw_norm,
                catch_tolerance,
            ),
            TakeoverMode::ValueScaling {
                convergence_gain,
                snap_threshold,
            } => evaluate_value_scaling(
                entry.takeover_state,
                prev_param,
                prev_hw,
                hw_norm,
                convergence_gain,
                snap_threshold,
            ),
        };

        entry.takeover_state = next_state;
        entry.last_hardware_normalized = Some(hw_norm);
        let mapped_output_value = entry.mapping.normalized_to_output(new_param)?;
        let target_id = entry.target_id.clone();

        if applied {
            self.parameter_values.insert(target_id.clone(), new_param);
        }

        Ok(TakeoverEvaluation {
            binding_id,
            target_id,
            previous_normalized: prev_param,
            new_normalized: new_param,
            mapped_output_value,
            applied,
            state: next_state,
            hardware_normalized: hw_norm,
        })
    }

    fn apply_relative_encoder(
        &mut self,
        binding_id: BindingId,
        prev_param: f64,
        steps: i16,
        step_size: f64,
        acceleration: f64,
    ) -> Result<TakeoverEvaluation, MidiCcLearnError> {
        let entry =
            self.bindings
                .get_mut(&binding_id)
                .ok_or(MidiCcLearnError::BindingNotFound {
                    binding_id: binding_id.raw(),
                })?;

        let abs_steps = f64::from(steps.unsigned_abs());
        let accel_factor = if abs_steps > 1.0 {
            1.0 + acceleration * (abs_steps - 1.0)
        } else {
            1.0
        };
        let signed_delta = f64::from(steps) * step_size * accel_factor;
        let oriented_delta = if entry.mapping.inverted {
            -signed_delta
        } else {
            signed_delta
        };
        let new_param = (prev_param + oriented_delta).clamp(0.0, 1.0);
        let applied = steps != 0 && (new_param - prev_param).abs() > EPSILON;

        entry.takeover_state = TakeoverState::Engaged;
        entry.last_hardware_normalized = Some(new_param);
        let mapped_output_value = entry.mapping.normalized_to_output(new_param)?;
        let target_id = entry.target_id.clone();

        if applied {
            self.parameter_values.insert(target_id.clone(), new_param);
        }

        Ok(TakeoverEvaluation {
            binding_id,
            target_id,
            previous_normalized: prev_param,
            new_normalized: new_param,
            mapped_output_value,
            applied,
            state: TakeoverState::Engaged,
            hardware_normalized: new_param,
        })
    }
}

fn validate_normalized(value: f64) -> Result<(), MidiCcLearnError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(MidiCcLearnError::InvalidNormalizedValue);
    }
    Ok(())
}

fn initial_takeover_state(mode: TakeoverMode) -> TakeoverState {
    match mode {
        TakeoverMode::Immediate => TakeoverState::Engaged,
        TakeoverMode::Pickup { .. } => TakeoverState::WaitingPickup,
        TakeoverMode::ValueScaling { .. } => TakeoverState::ScalingConvergence,
    }
}

fn evaluate_pickup(
    current_state: TakeoverState,
    prev_param: f64,
    prev_hw: Option<f64>,
    hw_norm: f64,
    catch_tolerance: f64,
) -> (f64, bool, TakeoverState) {
    if current_state == TakeoverState::Engaged {
        return (hw_norm, true, TakeoverState::Engaged);
    }

    let within_tolerance = (hw_norm - prev_param).abs() <= catch_tolerance;
    let crossed = match prev_hw {
        Some(prev) => {
            (prev < prev_param && hw_norm >= prev_param)
                || (prev > prev_param && hw_norm <= prev_param)
        }
        None => false,
    };

    if within_tolerance || crossed {
        (hw_norm, true, TakeoverState::Engaged)
    } else {
        (prev_param, false, TakeoverState::WaitingPickup)
    }
}

fn evaluate_value_scaling(
    current_state: TakeoverState,
    prev_param: f64,
    prev_hw: Option<f64>,
    hw_norm: f64,
    convergence_gain: f64,
    snap_threshold: f64,
) -> (f64, bool, TakeoverState) {
    if current_state == TakeoverState::Engaged {
        return (hw_norm, true, TakeoverState::Engaged);
    }

    if (hw_norm - prev_param).abs() <= snap_threshold {
        return (hw_norm, true, TakeoverState::Engaged);
    }

    let Some(prev) = prev_hw else {
        return (prev_param, false, TakeoverState::ScalingConvergence);
    };

    let crossed = (prev < prev_param && hw_norm >= prev_param)
        || (prev > prev_param && hw_norm <= prev_param);
    if crossed {
        return (hw_norm, true, TakeoverState::Engaged);
    }

    let delta_hw = hw_norm - prev;
    if delta_hw.abs() <= EPSILON {
        return (prev_param, false, TakeoverState::ScalingConvergence);
    }

    let (hw_rem, param_rem) = if delta_hw > 0.0 {
        ((1.0 - prev).max(1e-6), (1.0 - prev_param).max(0.0))
    } else {
        (prev.max(1e-6), prev_param.max(0.0))
    };

    let scaled_delta = delta_hw * (param_rem / hw_rem) * convergence_gain;
    let candidate = (prev_param + scaled_delta).clamp(0.0, 1.0);

    if (candidate - hw_norm).abs() <= snap_threshold {
        (hw_norm, true, TakeoverState::Engaged)
    } else {
        (candidate, true, TakeoverState::ScalingConvergence)
    }
}

#[cfg(test)]
mod tests;
