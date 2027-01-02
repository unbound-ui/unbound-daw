use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CcResolution {
    SevenBit,
    FourteenBit,
}

impl CcResolution {
    pub fn max_raw_value(self) -> u16 {
        match self {
            Self::SevenBit => 127,
            Self::FourteenBit => 16_383,
        }
    }

    pub fn normalize(self, raw: u16) -> Result<f64, MidiLearnError> {
        let limit = self.max_raw_value();
        if raw > limit {
            return Err(MidiLearnError::RawValueOutOfRange {
                value: raw,
                max_value: limit,
            });
        }
        Ok(f64::from(raw) / f64::from(limit))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TakeoverMode {
    Immediate,
    Pickup,
    ValueScaling,
    Relative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RelativeEncoding {
    TwosComplement,
    BinaryOffset,
}

impl RelativeEncoding {
    pub fn decode_delta(self, raw_cc: u8) -> Result<i8, MidiLearnError> {
        if raw_cc > 127 {
            return Err(MidiLearnError::InvalidCcValue { value: raw_cc });
        }
        let delta = match self {
            Self::TwosComplement => {
                if raw_cc == 0 || raw_cc == 64 {
                    0
                } else if raw_cc <= 63 {
                    i8::try_from(raw_cc)
                        .map_err(|_| MidiLearnError::InvalidCcValue { value: raw_cc })?
                } else {
                    let magnitude = 128_i16 - i16::from(raw_cc);
                    i8::try_from(-magnitude)
                        .map_err(|_| MidiLearnError::InvalidCcValue { value: raw_cc })?
                }
            }
            Self::BinaryOffset => {
                let offset = i16::from(raw_cc) - 64_i16;
                i8::try_from(offset)
                    .map_err(|_| MidiLearnError::InvalidCcValue { value: raw_cc })?
            }
        };
        Ok(delta)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyncState {
    Locked,
    AwaitingSync,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CcSource {
    pub channel: u8,
    pub cc_number: u8,
    pub lsb_cc_number: Option<u8>,
    pub resolution: CcResolution,
}

impl CcSource {
    pub fn seven_bit(channel: u8, cc_number: u8) -> Result<Self, MidiLearnError> {
        let source = Self {
            channel,
            cc_number,
            lsb_cc_number: None,
            resolution: CcResolution::SevenBit,
        };
        source.validate()?;
        Ok(source)
    }

    pub fn fourteen_bit(
        channel: u8,
        msb_cc_number: u8,
        lsb_cc_number: u8,
    ) -> Result<Self, MidiLearnError> {
        let source = Self {
            channel,
            cc_number: msb_cc_number,
            lsb_cc_number: Some(lsb_cc_number),
            resolution: CcResolution::FourteenBit,
        };
        source.validate()?;
        Ok(source)
    }

    pub fn validate(&self) -> Result<(), MidiLearnError> {
        if self.channel > 15 {
            return Err(MidiLearnError::InvalidChannel {
                channel: self.channel,
            });
        }
        if self.cc_number > 127 {
            return Err(MidiLearnError::InvalidCcNumber {
                cc_number: self.cc_number,
            });
        }
        match self.resolution {
            CcResolution::SevenBit => {
                if self.lsb_cc_number.is_some() {
                    return Err(MidiLearnError::UnexpectedLsbCcNumber {
                        cc_number: self.cc_number,
                    });
                }
            }
            CcResolution::FourteenBit => {
                let Some(lsb) = self.lsb_cc_number else {
                    return Err(MidiLearnError::MissingLsbCcNumber {
                        msb_cc_number: self.cc_number,
                    });
                };
                if lsb > 127 {
                    return Err(MidiLearnError::InvalidCcNumber { cc_number: lsb });
                }
                if lsb == self.cc_number {
                    return Err(MidiLearnError::DuplicateMsbLsbCcNumber {
                        cc_number: self.cc_number,
                    });
                }
                if self.cc_number > 31 {
                    return Err(MidiLearnError::InvalidMsbCcNumber {
                        msb_cc_number: self.cc_number,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn occupied_keys(&self) -> BTreeSet<(u8, u8)> {
        let mut keys = BTreeSet::new();
        keys.insert((self.channel, self.cc_number));
        if let Some(lsb) = self.lsb_cc_number {
            keys.insert((self.channel, lsb));
        }
        keys
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterRangeConfig {
    pub min_norm: f64,
    pub max_norm: f64,
    pub inverted: bool,
    pub deadzone_low: f64,
    pub deadzone_high: f64,
    pub curve_exponent: f64,
}

impl Default for ParameterRangeConfig {
    fn default() -> Self {
        Self {
            min_norm: 0.0,
            max_norm: 1.0,
            inverted: false,
            deadzone_low: 0.0,
            deadzone_high: 0.0,
            curve_exponent: 1.0,
        }
    }
}

impl ParameterRangeConfig {
    pub fn validate(&self) -> Result<(), MidiLearnError> {
        let finite = self.min_norm.is_finite()
            && self.max_norm.is_finite()
            && self.deadzone_low.is_finite()
            && self.deadzone_high.is_finite()
            && self.curve_exponent.is_finite();
        if !finite
            || self.min_norm < 0.0
            || self.max_norm > 1.0
            || self.min_norm >= self.max_norm
            || self.deadzone_low < 0.0
            || self.deadzone_high < 0.0
            || self.deadzone_low + self.deadzone_high >= 1.0
            || self.curve_exponent <= 0.0
        {
            return Err(MidiLearnError::InvalidRangeConfig {
                detail: String::from("参数范围、死区或曲线指数超出有效区间"),
            });
        }
        Ok(())
    }

    pub fn apply(&self, input_norm: f64) -> Result<f64, MidiLearnError> {
        self.validate()?;
        if !input_norm.is_finite() {
            return Err(MidiLearnError::NonFiniteParameterValue);
        }
        let clamped = input_norm.clamp(0.0, 1.0);
        let active_span = 1.0 - self.deadzone_low - self.deadzone_high;
        let deadzone_norm = if clamped <= self.deadzone_low {
            0.0
        } else if clamped >= 1.0 - self.deadzone_high {
            1.0
        } else {
            (clamped - self.deadzone_low) / active_span
        };
        let shaped = deadzone_norm.powf(self.curve_exponent);
        let directional = if self.inverted { 1.0 - shaped } else { shaped };
        Ok(self.min_norm + directional * (self.max_norm - self.min_norm))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CcMapping {
    pub binding_id: String,
    pub page_id: String,
    pub target_id: String,
    pub source: CcSource,
    pub takeover_mode: TakeoverMode,
    pub relative_encoding: Option<RelativeEncoding>,
    pub relative_step: f64,
    pub pickup_tolerance: f64,
    pub range: ParameterRangeConfig,
}

impl CcMapping {
    pub fn validate(&self) -> Result<(), MidiLearnError> {
        if self.binding_id.trim().is_empty()
            || self.page_id.trim().is_empty()
            || self.target_id.trim().is_empty()
        {
            return Err(MidiLearnError::EmptyIdentifier);
        }
        self.source.validate()?;
        self.range.validate()?;
        if !self.pickup_tolerance.is_finite()
            || self.pickup_tolerance < 0.0
            || self.pickup_tolerance > 0.25
        {
            return Err(MidiLearnError::InvalidTolerance {
                tolerance: self.pickup_tolerance,
            });
        }
        if !self.relative_step.is_finite() || self.relative_step <= 0.0 || self.relative_step > 1.0
        {
            return Err(MidiLearnError::InvalidRelativeStep {
                step: self.relative_step,
            });
        }
        if self.takeover_mode == TakeoverMode::Relative {
            if self.source.resolution != CcResolution::SevenBit {
                return Err(MidiLearnError::RelativeModeRequiresSevenBit);
            }
            if self.relative_encoding.is_none() {
                return Err(MidiLearnError::MissingRelativeEncoding);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingConflict {
    pub page_id: String,
    pub channel: u8,
    pub cc_number: u8,
    pub first_binding_id: String,
    pub second_binding_id: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeoverDecision {
    pub binding_id: String,
    pub target_id: String,
    pub applied: bool,
    pub next_value: f64,
    pub sync_state: SyncState,
    pub diagnostic: String,
}

#[derive(Debug, Clone, PartialEq)]
struct BindingRuntimeState {
    mapping: CcMapping,
    current_value: f64,
    last_hardware_norm: Option<f64>,
    pending_msb: Option<u8>,
    sync_state: SyncState,
}

impl BindingRuntimeState {
    fn new(mapping: CcMapping, initial_value: f64) -> Self {
        let sync_state = match mapping.takeover_mode {
            TakeoverMode::Immediate | TakeoverMode::Relative => SyncState::Locked,
            TakeoverMode::Pickup | TakeoverMode::ValueScaling => SyncState::AwaitingSync,
        };
        Self {
            mapping,
            current_value: initial_value.clamp(0.0, 1.0),
            last_hardware_norm: None,
            pending_msb: None,
            sync_state,
        }
    }

    fn reset_sync(&mut self) {
        self.pending_msb = None;
        self.last_hardware_norm = None;
        self.sync_state = match self.mapping.takeover_mode {
            TakeoverMode::Immediate | TakeoverMode::Relative => SyncState::Locked,
            TakeoverMode::Pickup | TakeoverMode::ValueScaling => SyncState::AwaitingSync,
        };
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiLearnRouter {
    active_page: String,
    bindings: BTreeMap<String, BindingRuntimeState>,
}

impl MidiLearnRouter {
    pub fn new(active_page: impl Into<String>) -> Result<Self, MidiLearnError> {
        let page = active_page.into();
        if page.trim().is_empty() {
            return Err(MidiLearnError::EmptyIdentifier);
        }
        Ok(Self {
            active_page: page,
            bindings: BTreeMap::new(),
        })
    }

    pub fn active_page(&self) -> &str {
        &self.active_page
    }

    pub fn register_binding(
        &mut self,
        mapping: CcMapping,
        initial_value: f64,
    ) -> Result<(), MidiLearnError> {
        mapping.validate()?;
        if !initial_value.is_finite() || !(0.0..=1.0).contains(&initial_value) {
            return Err(MidiLearnError::NonFiniteParameterValue);
        }
        if self.bindings.contains_key(&mapping.binding_id) {
            return Err(MidiLearnError::DuplicateBindingId {
                binding_id: mapping.binding_id,
            });
        }
        let candidate_keys = mapping.source.occupied_keys();
        for existing in self.bindings.values() {
            if existing.mapping.page_id != mapping.page_id {
                continue;
            }
            let existing_keys = existing.mapping.source.occupied_keys();
            if let Some((channel, cc_number)) = existing_keys.intersection(&candidate_keys).next() {
                return Err(MidiLearnError::CcSourceConflict {
                    page_id: mapping.page_id,
                    channel: *channel,
                    cc_number: *cc_number,
                    existing_binding_id: existing.mapping.binding_id.clone(),
                    new_binding_id: mapping.binding_id,
                });
            }
        }
        let id = mapping.binding_id.clone();
        self.bindings
            .insert(id, BindingRuntimeState::new(mapping, initial_value));
        Ok(())
    }

    pub fn detect_conflicts(&self) -> Vec<BindingConflict> {
        let mut seen: BTreeMap<(String, u8, u8), String> = BTreeMap::new();
        let mut conflicts = Vec::new();
        for state in self.bindings.values() {
            for (channel, cc_number) in state.mapping.source.occupied_keys() {
                let key = (state.mapping.page_id.clone(), channel, cc_number);
                if let Some(first_id) = seen.get(&key) {
                    conflicts.push(BindingConflict {
                        page_id: key.0,
                        channel,
                        cc_number,
                        first_binding_id: first_id.clone(),
                        second_binding_id: state.mapping.binding_id.clone(),
                        message: format!(
                            "工程页 {} 上通道 {} 的 CC {} 存在冲突绑定：{} 与 {}",
                            state.mapping.page_id,
                            channel,
                            cc_number,
                            first_id,
                            state.mapping.binding_id
                        ),
                    });
                } else {
                    seen.insert(key, state.mapping.binding_id.clone());
                }
            }
        }
        conflicts
    }

    pub fn switch_page(&mut self, next_page: impl Into<String>) -> Result<usize, MidiLearnError> {
        let page = next_page.into();
        if page.trim().is_empty() {
            return Err(MidiLearnError::EmptyIdentifier);
        }
        self.active_page = page;
        let mut reset_count = 0_usize;
        for state in self.bindings.values_mut() {
            state.reset_sync();
            reset_count += 1;
        }
        Ok(reset_count)
    }

    pub fn resync_for_preset(
        &mut self,
        target_values: &BTreeMap<String, f64>,
    ) -> Result<usize, MidiLearnError> {
        let mut updated = 0_usize;
        for state in self.bindings.values_mut() {
            if let Some(next_val) = target_values.get(&state.mapping.target_id) {
                if !next_val.is_finite() || !(0.0..=1.0).contains(next_val) {
                    return Err(MidiLearnError::NonFiniteParameterValue);
                }
                state.current_value = *next_val;
                state.reset_sync();
                updated += 1;
            }
        }
        Ok(updated)
    }

    pub fn binding_sync_state(&self, binding_id: &str) -> Option<SyncState> {
        self.bindings.get(binding_id).map(|item| item.sync_state)
    }

    pub fn binding_value(&self, binding_id: &str) -> Option<f64> {
        self.bindings.get(binding_id).map(|item| item.current_value)
    }

    pub fn process_cc(
        &mut self,
        channel: u8,
        cc_number: u8,
        value: u8,
    ) -> Result<Vec<TakeoverDecision>, MidiLearnError> {
        if channel > 15 {
            return Err(MidiLearnError::InvalidChannel { channel });
        }
        if cc_number > 127 {
            return Err(MidiLearnError::InvalidCcNumber { cc_number });
        }
        if value > 127 {
            return Err(MidiLearnError::InvalidCcValue { value });
        }
        let mut decisions = Vec::new();
        for state in self.bindings.values_mut() {
            if state.mapping.page_id != self.active_page {
                continue;
            }
            if state.mapping.source.channel != channel {
                continue;
            }
            match state.mapping.source.resolution {
                CcResolution::SevenBit => {
                    if state.mapping.source.cc_number != cc_number {
                        continue;
                    }
                    let decision = if state.mapping.takeover_mode == TakeoverMode::Relative {
                        apply_relative(state, value)?
                    } else {
                        let raw_norm = CcResolution::SevenBit.normalize(u16::from(value))?;
                        let mapped_norm = state.mapping.range.apply(raw_norm)?;
                        apply_absolute(state, mapped_norm)
                    };
                    decisions.push(decision);
                }
                CcResolution::FourteenBit => {
                    let Some(lsb_cc) = state.mapping.source.lsb_cc_number else {
                        return Err(MidiLearnError::MissingLsbCcNumber {
                            msb_cc_number: state.mapping.source.cc_number,
                        });
                    };
                    if cc_number == state.mapping.source.cc_number {
                        state.pending_msb = Some(value);
                        decisions.push(TakeoverDecision {
                            binding_id: state.mapping.binding_id.clone(),
                            target_id: state.mapping.target_id.clone(),
                            applied: false,
                            next_value: state.current_value,
                            sync_state: state.sync_state,
                            diagnostic: String::from("已缓存 14 位控制的高位字节，等待低位字节"),
                        });
                    } else if cc_number == lsb_cc {
                        let Some(msb) = state.pending_msb.take() else {
                            decisions.push(TakeoverDecision {
                                binding_id: state.mapping.binding_id.clone(),
                                target_id: state.mapping.target_id.clone(),
                                applied: false,
                                next_value: state.current_value,
                                sync_state: state.sync_state,
                                diagnostic: String::from("收到低位字节但缺少对应高位字节，已忽略"),
                            });
                            continue;
                        };
                        let combined = (u16::from(msb) << 7) | u16::from(value);
                        let raw_norm = CcResolution::FourteenBit.normalize(combined)?;
                        let mapped_norm = state.mapping.range.apply(raw_norm)?;
                        decisions.push(apply_absolute(state, mapped_norm));
                    }
                }
            }
        }
        Ok(decisions)
    }
}

fn apply_relative(
    state: &mut BindingRuntimeState,
    raw_cc: u8,
) -> Result<TakeoverDecision, MidiLearnError> {
    let Some(encoding) = state.mapping.relative_encoding else {
        return Err(MidiLearnError::MissingRelativeEncoding);
    };
    let delta_steps = encoding.decode_delta(raw_cc)?;
    let step_sign = if state.mapping.range.inverted {
        -1.0
    } else {
        1.0
    };
    let next_value = (state.current_value
        + f64::from(delta_steps) * state.mapping.relative_step * step_sign)
        .clamp(state.mapping.range.min_norm, state.mapping.range.max_norm);
    state.current_value = next_value;
    state.sync_state = SyncState::Locked;
    Ok(TakeoverDecision {
        binding_id: state.mapping.binding_id.clone(),
        target_id: state.mapping.target_id.clone(),
        applied: true,
        next_value,
        sync_state: SyncState::Locked,
        diagnostic: format!("相对编码器步进 {} 已应用", delta_steps),
    })
}

fn apply_absolute(state: &mut BindingRuntimeState, hw_norm: f64) -> TakeoverDecision {
    let tolerance = state.mapping.pickup_tolerance;
    match state.mapping.takeover_mode {
        TakeoverMode::Immediate => {
            state.current_value = hw_norm;
            state.last_hardware_norm = Some(hw_norm);
            state.sync_state = SyncState::Locked;
            TakeoverDecision {
                binding_id: state.mapping.binding_id.clone(),
                target_id: state.mapping.target_id.clone(),
                applied: true,
                next_value: hw_norm,
                sync_state: SyncState::Locked,
                diagnostic: String::from("立即跳变模式已更新参数"),
            }
        }
        TakeoverMode::Pickup => {
            if state.sync_state == SyncState::Locked {
                state.current_value = hw_norm;
                state.last_hardware_norm = Some(hw_norm);
                return TakeoverDecision {
                    binding_id: state.mapping.binding_id.clone(),
                    target_id: state.mapping.target_id.clone(),
                    applied: true,
                    next_value: hw_norm,
                    sync_state: SyncState::Locked,
                    diagnostic: String::from("穿越拾取已锁定并持续跟随"),
                };
            }
            let diff = (hw_norm - state.current_value).abs();
            let crossed = state.last_hardware_norm.is_some_and(|prev_hw| {
                let target = state.current_value;
                (prev_hw < target && hw_norm >= target) || (prev_hw > target && hw_norm <= target)
            });
            state.last_hardware_norm = Some(hw_norm);
            if diff <= tolerance || crossed {
                state.sync_state = SyncState::Locked;
                state.current_value = hw_norm;
                TakeoverDecision {
                    binding_id: state.mapping.binding_id.clone(),
                    target_id: state.mapping.target_id.clone(),
                    applied: true,
                    next_value: hw_norm,
                    sync_state: SyncState::Locked,
                    diagnostic: String::from("硬件位置已穿越或进入容差区，完成拾取锁定"),
                }
            } else {
                TakeoverDecision {
                    binding_id: state.mapping.binding_id.clone(),
                    target_id: state.mapping.target_id.clone(),
                    applied: false,
                    next_value: state.current_value,
                    sync_state: SyncState::AwaitingSync,
                    diagnostic: String::from("尚未穿越目标值，保持失锁以防止参数跳变"),
                }
            }
        }
        TakeoverMode::ValueScaling => {
            if state.sync_state == SyncState::Locked {
                state.current_value = hw_norm;
                state.last_hardware_norm = Some(hw_norm);
                return TakeoverDecision {
                    binding_id: state.mapping.binding_id.clone(),
                    target_id: state.mapping.target_id.clone(),
                    applied: true,
                    next_value: hw_norm,
                    sync_state: SyncState::Locked,
                    diagnostic: String::from("比例软接管已锁定并持续跟随"),
                };
            }
            let Some(prev_hw) = state.last_hardware_norm else {
                state.last_hardware_norm = Some(hw_norm);
                if (hw_norm - state.current_value).abs() <= tolerance {
                    state.sync_state = SyncState::Locked;
                    state.current_value = hw_norm;
                    return TakeoverDecision {
                        binding_id: state.mapping.binding_id.clone(),
                        target_id: state.mapping.target_id.clone(),
                        applied: true,
                        next_value: hw_norm,
                        sync_state: SyncState::Locked,
                        diagnostic: String::from("首次采样已进入容差区，比例软接管直接锁定"),
                    };
                }
                return TakeoverDecision {
                    binding_id: state.mapping.binding_id.clone(),
                    target_id: state.mapping.target_id.clone(),
                    applied: false,
                    next_value: state.current_value,
                    sync_state: SyncState::AwaitingSync,
                    diagnostic: String::from("已记录比例软接管起始硬件位置，等待后续移动"),
                };
            };
            let hw_delta = hw_norm - prev_hw;
            state.last_hardware_norm = Some(hw_norm);
            let next_value = if hw_delta > 0.0 {
                let remaining_hw = (state.mapping.range.max_norm - prev_hw).max(1e-6);
                let remaining_param = (state.mapping.range.max_norm - state.current_value).max(0.0);
                (state.current_value + (hw_delta / remaining_hw) * remaining_param)
                    .clamp(state.mapping.range.min_norm, state.mapping.range.max_norm)
            } else if hw_delta < 0.0 {
                let remaining_hw = (prev_hw - state.mapping.range.min_norm).max(1e-6);
                let remaining_param = (state.current_value - state.mapping.range.min_norm).max(0.0);
                (state.current_value + (hw_delta / remaining_hw) * remaining_param)
                    .clamp(state.mapping.range.min_norm, state.mapping.range.max_norm)
            } else {
                state.current_value
            };
            state.current_value = next_value;
            if (hw_norm - next_value).abs() <= tolerance {
                state.sync_state = SyncState::Locked;
                TakeoverDecision {
                    binding_id: state.mapping.binding_id.clone(),
                    target_id: state.mapping.target_id.clone(),
                    applied: true,
                    next_value,
                    sync_state: SyncState::Locked,
                    diagnostic: String::from("比例软接管已平滑收敛并锁定"),
                }
            } else {
                TakeoverDecision {
                    binding_id: state.mapping.binding_id.clone(),
                    target_id: state.mapping.target_id.clone(),
                    applied: true,
                    next_value,
                    sync_state: SyncState::AwaitingSync,
                    diagnostic: String::from("比例软接管正在按剩余行程收敛"),
                }
            }
        }
        TakeoverMode::Relative => TakeoverDecision {
            binding_id: state.mapping.binding_id.clone(),
            target_id: state.mapping.target_id.clone(),
            applied: false,
            next_value: state.current_value,
            sync_state: state.sync_state,
            diagnostic: String::from("相对模式不接受绝对值更新"),
        },
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MidiLearnError {
    EmptyIdentifier,
    InvalidChannel {
        channel: u8,
    },
    InvalidCcNumber {
        cc_number: u8,
    },
    InvalidCcValue {
        value: u8,
    },
    InvalidMsbCcNumber {
        msb_cc_number: u8,
    },
    MissingLsbCcNumber {
        msb_cc_number: u8,
    },
    UnexpectedLsbCcNumber {
        cc_number: u8,
    },
    DuplicateMsbLsbCcNumber {
        cc_number: u8,
    },
    RawValueOutOfRange {
        value: u16,
        max_value: u16,
    },
    InvalidRangeConfig {
        detail: String,
    },
    InvalidTolerance {
        tolerance: f64,
    },
    InvalidRelativeStep {
        step: f64,
    },
    NonFiniteParameterValue,
    RelativeModeRequiresSevenBit,
    MissingRelativeEncoding,
    DuplicateBindingId {
        binding_id: String,
    },
    CcSourceConflict {
        page_id: String,
        channel: u8,
        cc_number: u8,
        existing_binding_id: String,
        new_binding_id: String,
    },
}

impl fmt::Display for MidiLearnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier => write!(f, "标识符不能为空"),
            Self::InvalidChannel { channel } => {
                write!(f, "无效的 MIDI 通道：{}（有效范围 0..=15）", channel)
            }
            Self::InvalidCcNumber { cc_number } => {
                write!(f, "无效的 CC 编号：{}（有效范围 0..=127）", cc_number)
            }
            Self::InvalidCcValue { value } => {
                write!(f, "无效的 CC 数值：{}（有效范围 0..=127）", value)
            }
            Self::InvalidMsbCcNumber { msb_cc_number } => {
                write!(
                    f,
                    "14 位控制的高位 CC 编号无效：{}（有效范围 0..=31）",
                    msb_cc_number
                )
            }
            Self::MissingLsbCcNumber { msb_cc_number } => {
                write!(f, "14 位控制缺少低位 CC 编号（高位 CC {}）", msb_cc_number)
            }
            Self::UnexpectedLsbCcNumber { cc_number } => {
                write!(f, "7 位控制不应指定低位 CC 编号（主 CC {}）", cc_number)
            }
            Self::DuplicateMsbLsbCcNumber { cc_number } => {
                write!(f, "14 位控制的高位与低位 CC 编号不能相同：{}", cc_number)
            }
            Self::RawValueOutOfRange { value, max_value } => {
                write!(f, "原始值 {} 超出上限 {}", value, max_value)
            }
            Self::InvalidRangeConfig { detail } => write!(f, "参数范围配置无效：{}", detail),
            Self::InvalidTolerance { tolerance } => write!(f, "拾取容差配置无效：{}", tolerance),
            Self::InvalidRelativeStep { step } => write!(f, "相对步进值无效：{}", step),
            Self::NonFiniteParameterValue => write!(f, "参数值必须为有限数值且位于 0.0..=1.0"),
            Self::RelativeModeRequiresSevenBit => write!(f, "相对编码器模式仅支持 7 位 CC"),
            Self::MissingRelativeEncoding => write!(f, "相对编码器模式必须指定编码格式"),
            Self::DuplicateBindingId { binding_id } => write!(f, "重复的绑定标识：{}", binding_id),
            Self::CcSourceConflict {
                page_id,
                channel,
                cc_number,
                existing_binding_id,
                new_binding_id,
            } => write!(
                f,
                "工程页 {} 上通道 {} 的 CC {} 冲突：既有绑定 {} 与新绑定 {}",
                page_id, channel, cc_number, existing_binding_id, new_binding_id
            ),
        }
    }
}

impl std::error::Error for MidiLearnError {}

#[cfg(test)]
mod tests;
