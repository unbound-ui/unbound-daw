use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_PICKUP_TOLERANCE: f64 = 0.03;
const MIN_BANK_SIZE: usize = 1;
const MAX_BANK_SIZE: usize = 16;
const MIN_SENSITIVITY: f64 = 0.05;
const MAX_SENSITIVITY: f64 = 4.0;
const MIN_PICKUP_TOLERANCE: f64 = 0.001;
const MAX_PICKUP_TOLERANCE: f64 = 0.25;
const MAX_AUDIT_EVENTS: usize = 64;
const EXP_CURVE_EXPONENT: f64 = 2.0;
const LOG_CURVE_BASE: f64 = 9.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BankId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TargetEntityId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParamId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BankScope {
    Track,
    Instrument,
    EffectSlot(u32),
    Global,
    FocusedPlugin,
}

impl fmt::Display for BankScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Track => write!(f, "轨道"),
            Self::Instrument => write!(f, "乐器"),
            Self::EffectSlot(slot) => write!(f, "效果槽位 {}", slot),
            Self::Global => write!(f, "全局"),
            Self::FocusedPlugin => write!(f, "焦点插件"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseCurve {
    Linear,
    Exponential,
    Logarithmic,
    Stepped { steps: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickupMode {
    Immediate,
    CatchUp,
    Scaled,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuickControlSlotMapping {
    pub slot_index: usize,
    pub target_entity: TargetEntityId,
    pub param_id: ParamId,
    pub label: String,
    pub min_value: f64,
    pub max_value: f64,
    pub curve: ResponseCurve,
    pub inverted: bool,
    pub bipolar: bool,
    pub relative_sensitivity: f64,
    pub pickup_mode: PickupMode,
}

impl QuickControlSlotMapping {
    pub fn validate(&self, bank_size: usize) -> Result<(), SpecError> {
        if self.slot_index >= bank_size {
            return Err(SpecError::InvalidSlotIndex {
                slot_index: self.slot_index,
                bank_size,
            });
        }
        if self.label.trim().is_empty() {
            return Err(SpecError::EmptyLabel);
        }
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.max_value <= self.min_value
        {
            return Err(SpecError::InvalidParamRange {
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        if !self.relative_sensitivity.is_finite()
            || self.relative_sensitivity < MIN_SENSITIVITY
            || self.relative_sensitivity > MAX_SENSITIVITY
        {
            return Err(SpecError::InvalidSensitivity(self.relative_sensitivity));
        }
        if let ResponseCurve::Stepped { steps } = self.curve {
            if steps < 2 {
                return Err(SpecError::InvalidStepCount(steps));
            }
        }
        Ok(())
    }

    pub fn normalized_to_param(&self, normalized: f64) -> Result<f64, SpecError> {
        validate_unit(normalized)?;
        let directed = if self.inverted {
            1.0 - normalized
        } else {
            normalized
        };
        let shaped = match self.curve {
            ResponseCurve::Linear => directed,
            ResponseCurve::Exponential => directed.powf(EXP_CURVE_EXPONENT),
            ResponseCurve::Logarithmic => {
                (1.0 + LOG_CURVE_BASE * directed).ln() / (1.0 + LOG_CURVE_BASE).ln()
            }
            ResponseCurve::Stepped { steps } => {
                if steps < 2 {
                    return Err(SpecError::InvalidStepCount(steps));
                }
                let denom = f64::from(steps - 1);
                (directed * denom).round() / denom
            }
        };
        let value = self.min_value + (self.max_value - self.min_value) * shaped;
        Ok(value.clamp(self.min_value, self.max_value))
    }

    pub fn param_to_normalized(&self, param_value: f64) -> Result<f64, SpecError> {
        if !param_value.is_finite() {
            return Err(SpecError::InvalidParamRange {
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        let span = self.max_value - self.min_value;
        let shaped = ((param_value - self.min_value) / span).clamp(0.0, 1.0);
        let directed = match self.curve {
            ResponseCurve::Linear => shaped,
            ResponseCurve::Exponential => shaped.powf(1.0 / EXP_CURVE_EXPONENT),
            ResponseCurve::Logarithmic => {
                (((1.0 + LOG_CURVE_BASE).powf(shaped) - 1.0) / LOG_CURVE_BASE).clamp(0.0, 1.0)
            }
            ResponseCurve::Stepped { steps } => {
                if steps < 2 {
                    return Err(SpecError::InvalidStepCount(steps));
                }
                let denom = f64::from(steps - 1);
                ((shaped * denom).round() / denom).clamp(0.0, 1.0)
            }
        };
        let normalized = if self.inverted {
            1.0 - directed
        } else {
            directed
        };
        Ok(normalized.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuickControlBank {
    pub id: BankId,
    pub name: String,
    pub owner_entity: TargetEntityId,
    pub scope: BankScope,
    pub slots: BTreeMap<usize, QuickControlSlotMapping>,
}

impl QuickControlBank {
    pub fn new(
        id: BankId,
        name: String,
        owner_entity: TargetEntityId,
        scope: BankScope,
    ) -> Result<Self, SpecError> {
        if name.trim().is_empty() {
            return Err(SpecError::EmptyLabel);
        }
        Ok(Self {
            id,
            name,
            owner_entity,
            scope,
            slots: BTreeMap::new(),
        })
    }

    pub fn validate(&self, bank_size: usize) -> Result<(), SpecError> {
        if self.name.trim().is_empty() {
            return Err(SpecError::EmptyLabel);
        }
        for (slot_key, mapping) in &self.slots {
            if *slot_key != mapping.slot_index {
                return Err(SpecError::InvariantViolation(format!(
                    "旋钮库 {:?} 的槽位键 {} 与映射槽位 {} 不一致",
                    self.id, slot_key, mapping.slot_index
                )));
            }
            mapping.validate(bank_size)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusTarget {
    None,
    Track(TargetEntityId),
    Plugin {
        track_id: TargetEntityId,
        plugin_id: TargetEntityId,
        scope: BankScope,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusFollowMode {
    FollowTrackSelection,
    FollowFocusedPlugin,
    FollowTrackOrPlugin,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusFollowPolicy {
    pub mode: FocusFollowMode,
    pub ignore_empty_focus: bool,
    pub prefer_instrument_on_track_select: bool,
    pub auto_reset_pickup_on_switch: bool,
}

impl Default for FocusFollowPolicy {
    fn default() -> Self {
        Self {
            mode: FocusFollowMode::FollowTrackOrPlugin,
            ignore_empty_focus: true,
            prefer_instrument_on_track_select: false,
            auto_reset_pickup_on_switch: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BankLockState {
    Unlocked,
    LockedToBank {
        bank_id: BankId,
        pinned_entity: Option<TargetEntityId>,
    },
    LockedToEntity {
        entity_id: TargetEntityId,
        scope: BankScope,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusChangeOutcome {
    Switched {
        previous_bank: Option<BankId>,
        next_bank: Option<BankId>,
    },
    BlockedByLock {
        locked_bank: Option<BankId>,
    },
    IgnoredByPolicy,
    Unchanged {
        active_bank: Option<BankId>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedParamUpdate {
    pub bank_id: BankId,
    pub slot_index: usize,
    pub target_entity: TargetEntityId,
    pub param_id: ParamId,
    pub normalized_value: f64,
    pub param_value: f64,
    pub pickup_engaged: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MappingEvent {
    BankRegistered {
        bank_id: BankId,
        owner_entity: TargetEntityId,
        scope: BankScope,
    },
    BankUnregistered {
        bank_id: BankId,
    },
    FocusChanged {
        outcome: FocusChangeOutcome,
    },
    LockChanged {
        lock_state: BankLockState,
    },
    SlotUpdated {
        bank_id: BankId,
        slot_index: usize,
    },
    PickupCaptured {
        bank_id: BankId,
        slot_index: usize,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum SpecError {
    InvalidBankSize(usize),
    InvalidSlotIndex {
        slot_index: usize,
        bank_size: usize,
    },
    InvalidParamRange {
        min_value: f64,
        max_value: f64,
    },
    InvalidSensitivity(f64),
    InvalidNormalizedInput(f64),
    InvalidPickupTolerance(f64),
    InvalidStepCount(u16),
    EmptyLabel,
    BankNotFound(BankId),
    DuplicateBankId(BankId),
    NoActiveBankToLock,
    EntityBankNotFound {
        entity_id: TargetEntityId,
        scope: BankScope,
    },
    InvariantViolation(String),
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBankSize(size) => {
                write!(
                    f,
                    "旋钮库容量 {} 无效，允许范围为 {}..={}",
                    size, MIN_BANK_SIZE, MAX_BANK_SIZE
                )
            }
            Self::InvalidSlotIndex {
                slot_index,
                bank_size,
            } => write!(f, "旋钮槽位索引 {} 超出当前容量 {}", slot_index, bank_size),
            Self::InvalidParamRange {
                min_value,
                max_value,
            } => write!(
                f,
                "参数范围无效：最小值 {}，最大值 {}，必须为有限值且最大值大于最小值",
                min_value, max_value
            ),
            Self::InvalidSensitivity(val) => write!(
                f,
                "相对灵敏度 {} 无效，允许范围为 {}..={}",
                val, MIN_SENSITIVITY, MAX_SENSITIVITY
            ),
            Self::InvalidNormalizedInput(val) => {
                write!(f, "归一化旋钮输入 {} 无效，必须在 0.0..=1.0 之间", val)
            }
            Self::InvalidPickupTolerance(val) => write!(
                f,
                "接管容差 {} 无效，允许范围为 {}..={}",
                val, MIN_PICKUP_TOLERANCE, MAX_PICKUP_TOLERANCE
            ),
            Self::InvalidStepCount(steps) => {
                write!(f, "步进曲线档位数 {} 无效，至少需要 2 档", steps)
            }
            Self::EmptyLabel => write!(f, "显示标签或名称不能为空"),
            Self::BankNotFound(bank_id) => write!(f, "未找到旋钮库 {:?}", bank_id),
            Self::DuplicateBankId(bank_id) => {
                write!(f, "旋钮库 {:?} 已存在，不能重复注册", bank_id)
            }
            Self::NoActiveBankToLock => write!(f, "当前没有可锁定的活动旋钮库"),
            Self::EntityBankNotFound { entity_id, scope } => {
                write!(
                    f,
                    "未找到目标 {:?} 在作用域「{}」下的旋钮库",
                    entity_id, scope
                )
            }
            Self::InvariantViolation(reason) => write!(f, "映射状态不变量被破坏：{}", reason),
        }
    }
}

impl Error for SpecError {}

#[derive(Debug, Clone)]
pub struct FocusBankLockSpec {
    bank_size: usize,
    banks: BTreeMap<BankId, QuickControlBank>,
    entity_to_bank: BTreeMap<(TargetEntityId, BankScope), BankId>,
    focus_policy: FocusFollowPolicy,
    current_focus: FocusTarget,
    active_bank_id: Option<BankId>,
    lock_state: BankLockState,
    slot_values: BTreeMap<(BankId, usize), f64>,
    hardware_values: BTreeMap<usize, f64>,
    pickup_armed: BTreeSet<usize>,
    pickup_tolerance: f64,
    audit_seq: u64,
    recent_events: BTreeMap<u64, MappingEvent>,
}

impl FocusBankLockSpec {
    pub fn new(bank_size: usize, focus_policy: FocusFollowPolicy) -> Result<Self, SpecError> {
        if !(MIN_BANK_SIZE..=MAX_BANK_SIZE).contains(&bank_size) {
            return Err(SpecError::InvalidBankSize(bank_size));
        }
        Ok(Self {
            bank_size,
            banks: BTreeMap::new(),
            entity_to_bank: BTreeMap::new(),
            focus_policy,
            current_focus: FocusTarget::None,
            active_bank_id: None,
            lock_state: BankLockState::Unlocked,
            slot_values: BTreeMap::new(),
            hardware_values: BTreeMap::new(),
            pickup_armed: BTreeSet::new(),
            pickup_tolerance: DEFAULT_PICKUP_TOLERANCE,
            audit_seq: 0,
            recent_events: BTreeMap::new(),
        })
    }

    pub fn bank_size(&self) -> usize {
        self.bank_size
    }

    pub fn pickup_tolerance(&self) -> f64 {
        self.pickup_tolerance
    }

    pub fn set_pickup_tolerance(&mut self, tolerance: f64) -> Result<(), SpecError> {
        if !tolerance.is_finite()
            || tolerance < MIN_PICKUP_TOLERANCE
            || tolerance > MAX_PICKUP_TOLERANCE
        {
            return Err(SpecError::InvalidPickupTolerance(tolerance));
        }
        self.pickup_tolerance = tolerance;
        Ok(())
    }

    pub fn register_bank(&mut self, bank: QuickControlBank) -> Result<(), SpecError> {
        if self.banks.contains_key(&bank.id) {
            return Err(SpecError::DuplicateBankId(bank.id));
        }
        bank.validate(self.bank_size)?;
        let bank_id = bank.id;
        let owner_entity = bank.owner_entity;
        let scope = bank.scope;
        self.entity_to_bank.insert((owner_entity, scope), bank_id);
        self.banks.insert(bank_id, bank);
        self.record_event(MappingEvent::BankRegistered {
            bank_id,
            owner_entity,
            scope,
        });
        Ok(())
    }

    pub fn unregister_bank(&mut self, bank_id: BankId) -> Result<QuickControlBank, SpecError> {
        let removed = self
            .banks
            .remove(&bank_id)
            .ok_or(SpecError::BankNotFound(bank_id))?;
        let key = (removed.owner_entity, removed.scope);
        if self.entity_to_bank.get(&key).copied() == Some(bank_id) {
            self.entity_to_bank.remove(&key);
        }
        self.slot_values.retain(|(id, _), _| *id != bank_id);
        if self.active_bank_id == Some(bank_id) {
            self.active_bank_id = None;
            self.pickup_armed.clear();
        }
        if let BankLockState::LockedToBank {
            bank_id: locked_id, ..
        } = self.lock_state
        {
            if locked_id == bank_id {
                self.lock_state = BankLockState::Unlocked;
                self.record_event(MappingEvent::LockChanged {
                    lock_state: self.lock_state,
                });
            }
        }
        self.record_event(MappingEvent::BankUnregistered { bank_id });
        Ok(removed)
    }

    pub fn set_slot_mapping(
        &mut self,
        bank_id: BankId,
        mapping: QuickControlSlotMapping,
    ) -> Result<(), SpecError> {
        mapping.validate(self.bank_size)?;
        let bank = self
            .banks
            .get_mut(&bank_id)
            .ok_or(SpecError::BankNotFound(bank_id))?;
        let slot_index = mapping.slot_index;
        bank.slots.insert(slot_index, mapping);
        if self.active_bank_id == Some(bank_id) && self.focus_policy.auto_reset_pickup_on_switch {
            self.pickup_armed.insert(slot_index);
        }
        self.record_event(MappingEvent::SlotUpdated {
            bank_id,
            slot_index,
        });
        Ok(())
    }

    pub fn clear_slot_mapping(
        &mut self,
        bank_id: BankId,
        slot_index: usize,
    ) -> Result<Option<QuickControlSlotMapping>, SpecError> {
        if slot_index >= self.bank_size {
            return Err(SpecError::InvalidSlotIndex {
                slot_index,
                bank_size: self.bank_size,
            });
        }
        let bank = self
            .banks
            .get_mut(&bank_id)
            .ok_or(SpecError::BankNotFound(bank_id))?;
        let removed = bank.slots.remove(&slot_index);
        self.slot_values.remove(&(bank_id, slot_index));
        self.pickup_armed.remove(&slot_index);
        Ok(removed)
    }

    pub fn set_focus_policy(&mut self, policy: FocusFollowPolicy) -> FocusChangeOutcome {
        self.focus_policy = policy;
        let current = self.current_focus;
        self.apply_focus_change(current)
    }

    pub fn focus_policy(&self) -> FocusFollowPolicy {
        self.focus_policy
    }

    pub fn apply_focus_change(&mut self, target: FocusTarget) -> FocusChangeOutcome {
        self.current_focus = target;
        let outcome = match self.lock_state {
            BankLockState::LockedToBank { bank_id, .. } => FocusChangeOutcome::BlockedByLock {
                locked_bank: Some(bank_id),
            },
            BankLockState::LockedToEntity { entity_id, scope } => {
                let locked_bank = self.entity_to_bank.get(&(entity_id, scope)).copied();
                if locked_bank != self.active_bank_id {
                    self.switch_active_bank(locked_bank);
                }
                FocusChangeOutcome::BlockedByLock { locked_bank }
            }
            BankLockState::Unlocked => {
                if self.focus_policy.mode == FocusFollowMode::Manual {
                    FocusChangeOutcome::IgnoredByPolicy
                } else if matches!(target, FocusTarget::None)
                    && self.focus_policy.ignore_empty_focus
                {
                    FocusChangeOutcome::IgnoredByPolicy
                } else {
                    let resolved = self.resolve_bank_for_focus(target);
                    if resolved == self.active_bank_id {
                        FocusChangeOutcome::Unchanged {
                            active_bank: self.active_bank_id,
                        }
                    } else {
                        let previous_bank = self.active_bank_id;
                        self.switch_active_bank(resolved);
                        FocusChangeOutcome::Switched {
                            previous_bank,
                            next_bank: resolved,
                        }
                    }
                }
            }
        };
        self.record_event(MappingEvent::FocusChanged { outcome });
        outcome
    }

    pub fn lock_active_bank(&mut self) -> Result<BankId, SpecError> {
        let bank_id = self.active_bank_id.ok_or(SpecError::NoActiveBankToLock)?;
        let pinned_entity = self.banks.get(&bank_id).map(|bank| bank.owner_entity);
        self.lock_state = BankLockState::LockedToBank {
            bank_id,
            pinned_entity,
        };
        self.record_event(MappingEvent::LockChanged {
            lock_state: self.lock_state,
        });
        Ok(bank_id)
    }

    pub fn lock_to_bank(&mut self, bank_id: BankId) -> Result<(), SpecError> {
        let pinned_entity = self
            .banks
            .get(&bank_id)
            .ok_or(SpecError::BankNotFound(bank_id))?
            .owner_entity;
        self.switch_active_bank(Some(bank_id));
        self.lock_state = BankLockState::LockedToBank {
            bank_id,
            pinned_entity: Some(pinned_entity),
        };
        self.record_event(MappingEvent::LockChanged {
            lock_state: self.lock_state,
        });
        Ok(())
    }

    pub fn lock_to_entity(
        &mut self,
        entity_id: TargetEntityId,
        scope: BankScope,
    ) -> Result<BankId, SpecError> {
        let bank_id = self
            .entity_to_bank
            .get(&(entity_id, scope))
            .copied()
            .ok_or(SpecError::EntityBankNotFound { entity_id, scope })?;
        self.switch_active_bank(Some(bank_id));
        self.lock_state = BankLockState::LockedToEntity { entity_id, scope };
        self.record_event(MappingEvent::LockChanged {
            lock_state: self.lock_state,
        });
        Ok(bank_id)
    }

    pub fn unlock(&mut self) -> FocusChangeOutcome {
        self.lock_state = BankLockState::Unlocked;
        self.record_event(MappingEvent::LockChanged {
            lock_state: self.lock_state,
        });
        let current = self.current_focus;
        self.apply_focus_change(current)
    }

    pub fn resolve_knob_absolute(
        &mut self,
        slot_index: usize,
        normalized_input: f64,
    ) -> Result<Option<ResolvedParamUpdate>, SpecError> {
        if slot_index >= self.bank_size {
            return Err(SpecError::InvalidSlotIndex {
                slot_index,
                bank_size: self.bank_size,
            });
        }
        validate_unit(normalized_input)?;
        let prev_hw = self.hardware_values.insert(slot_index, normalized_input);
        let Some(bank_id) = self.active_bank_id else {
            return Ok(None);
        };
        let Some(mapping) = self
            .banks
            .get(&bank_id)
            .and_then(|bank| bank.slots.get(&slot_index))
            .cloned()
        else {
            return Ok(None);
        };

        let target_norm = self
            .slot_values
            .get(&(bank_id, slot_index))
            .copied()
            .unwrap_or(if mapping.bipolar { 0.5 } else { 0.0 });

        let waiting_pickup = self.pickup_armed.contains(&slot_index);
        let mut pickup_engaged = false;
        let next_norm = match mapping.pickup_mode {
            PickupMode::Immediate => {
                self.pickup_armed.remove(&slot_index);
                normalized_input
            }
            PickupMode::CatchUp => {
                if waiting_pickup {
                    let close_enough =
                        (normalized_input - target_norm).abs() <= self.pickup_tolerance;
                    let crossed = prev_hw
                        .map(|p| {
                            (p < target_norm && normalized_input >= target_norm)
                                || (p > target_norm && normalized_input <= target_norm)
                        })
                        .unwrap_or(false);
                    if close_enough || crossed {
                        self.pickup_armed.remove(&slot_index);
                        pickup_engaged = true;
                        self.record_event(MappingEvent::PickupCaptured {
                            bank_id,
                            slot_index,
                        });
                        normalized_input
                    } else {
                        return Ok(None);
                    }
                } else {
                    normalized_input
                }
            }
            PickupMode::Scaled => {
                if waiting_pickup {
                    if let Some(previous_hw) = prev_hw {
                        let delta = normalized_input - previous_hw;
                        if (normalized_input - target_norm).abs() <= self.pickup_tolerance {
                            self.pickup_armed.remove(&slot_index);
                            pickup_engaged = true;
                            self.record_event(MappingEvent::PickupCaptured {
                                bank_id,
                                slot_index,
                            });
                            normalized_input
                        } else {
                            let hw_room = if delta >= 0.0 {
                                (1.0 - previous_hw).max(self.pickup_tolerance)
                            } else {
                                previous_hw.max(self.pickup_tolerance)
                            };
                            let param_room = if delta >= 0.0 {
                                1.0 - target_norm
                            } else {
                                target_norm
                            };
                            let ratio = (param_room / hw_room).clamp(0.0, 4.0);
                            (target_norm + delta * ratio).clamp(0.0, 1.0)
                        }
                    } else {
                        self.pickup_armed.remove(&slot_index);
                        pickup_engaged = true;
                        normalized_input
                    }
                } else {
                    normalized_input
                }
            }
        };

        self.slot_values.insert((bank_id, slot_index), next_norm);
        let param_value = mapping.normalized_to_param(next_norm)?;
        Ok(Some(ResolvedParamUpdate {
            bank_id,
            slot_index,
            target_entity: mapping.target_entity,
            param_id: mapping.param_id,
            normalized_value: next_norm,
            param_value,
            pickup_engaged,
        }))
    }

    pub fn resolve_knob_relative(
        &mut self,
        slot_index: usize,
        delta: f64,
    ) -> Result<Option<ResolvedParamUpdate>, SpecError> {
        if slot_index >= self.bank_size {
            return Err(SpecError::InvalidSlotIndex {
                slot_index,
                bank_size: self.bank_size,
            });
        }
        if !delta.is_finite() {
            return Err(SpecError::InvalidNormalizedInput(delta));
        }
        let Some(bank_id) = self.active_bank_id else {
            return Ok(None);
        };
        let Some(mapping) = self
            .banks
            .get(&bank_id)
            .and_then(|bank| bank.slots.get(&slot_index))
            .cloned()
        else {
            return Ok(None);
        };
        let current = self
            .slot_values
            .get(&(bank_id, slot_index))
            .copied()
            .unwrap_or(if mapping.bipolar { 0.5 } else { 0.0 });
        let next_norm = (current + delta * mapping.relative_sensitivity).clamp(0.0, 1.0);
        self.pickup_armed.remove(&slot_index);
        self.slot_values.insert((bank_id, slot_index), next_norm);
        self.hardware_values.insert(slot_index, next_norm);
        let param_value = mapping.normalized_to_param(next_norm)?;
        Ok(Some(ResolvedParamUpdate {
            bank_id,
            slot_index,
            target_entity: mapping.target_entity,
            param_id: mapping.param_id,
            normalized_value: next_norm,
            param_value,
            pickup_engaged: false,
        }))
    }

    pub fn sync_parameter_feedback(
        &mut self,
        bank_id: BankId,
        slot_index: usize,
        param_value: f64,
    ) -> Result<(), SpecError> {
        let mapping = self
            .banks
            .get(&bank_id)
            .and_then(|bank| bank.slots.get(&slot_index))
            .ok_or(SpecError::InvalidSlotIndex {
                slot_index,
                bank_size: self.bank_size,
            })?;
        let normalized = mapping.param_to_normalized(param_value)?;
        self.slot_values.insert((bank_id, slot_index), normalized);
        if self.active_bank_id == Some(bank_id) {
            if let Some(hw) = self.hardware_values.get(&slot_index).copied() {
                if (hw - normalized).abs() > self.pickup_tolerance
                    && mapping.pickup_mode != PickupMode::Immediate
                {
                    self.pickup_armed.insert(slot_index);
                }
            }
        }
        Ok(())
    }

    pub fn active_bank(&self) -> Option<&QuickControlBank> {
        self.active_bank_id.and_then(|id| self.banks.get(&id))
    }

    pub fn active_bank_id(&self) -> Option<BankId> {
        self.active_bank_id
    }

    pub fn lock_state(&self) -> BankLockState {
        self.lock_state
    }

    pub fn current_focus(&self) -> FocusTarget {
        self.current_focus
    }

    pub fn is_slot_waiting_pickup(&self, slot_index: usize) -> bool {
        self.pickup_armed.contains(&slot_index)
    }

    pub fn events(&self) -> &BTreeMap<u64, MappingEvent> {
        &self.recent_events
    }

    pub fn validate_invariants(&self) -> Result<(), SpecError> {
        if !(MIN_BANK_SIZE..=MAX_BANK_SIZE).contains(&self.bank_size) {
            return Err(SpecError::InvalidBankSize(self.bank_size));
        }
        for (bank_id, bank) in &self.banks {
            if *bank_id != bank.id {
                return Err(SpecError::InvariantViolation(format!(
                    "旋钮库键 {:?} 与内部标识 {:?} 不一致",
                    bank_id, bank.id
                )));
            }
            bank.validate(self.bank_size)?;
        }
        for ((entity, scope), bank_id) in &self.entity_to_bank {
            let Some(bank) = self.banks.get(bank_id) else {
                return Err(SpecError::InvariantViolation(format!(
                    "索引指向不存在的旋钮库 {:?}",
                    bank_id
                )));
            };
            if bank.owner_entity != *entity || bank.scope != *scope {
                return Err(SpecError::InvariantViolation(format!(
                    "索引 ({:?}, {}) 与旋钮库归属 ({:?}, {}) 不一致",
                    entity, scope, bank.owner_entity, bank.scope
                )));
            }
        }
        if let Some(active_id) = self.active_bank_id {
            if !self.banks.contains_key(&active_id) {
                return Err(SpecError::InvariantViolation(format!(
                    "活动旋钮库 {:?} 不存在",
                    active_id
                )));
            }
        }
        if let BankLockState::LockedToBank { bank_id, .. } = self.lock_state {
            if !self.banks.contains_key(&bank_id) {
                return Err(SpecError::InvariantViolation(format!(
                    "锁定的旋钮库 {:?} 不存在",
                    bank_id
                )));
            }
        }
        for slot in &self.pickup_armed {
            if *slot >= self.bank_size {
                return Err(SpecError::InvariantViolation(format!(
                    "等待接管的槽位 {} 超出容量 {}",
                    slot, self.bank_size
                )));
            }
        }
        Ok(())
    }

    fn resolve_bank_for_focus(&self, target: FocusTarget) -> Option<BankId> {
        match (self.focus_policy.mode, target) {
            (FocusFollowMode::Manual, _) => self.active_bank_id,
            (_, FocusTarget::None) => None,
            (FocusFollowMode::FollowTrackSelection, FocusTarget::Track(track_id)) => {
                if self.focus_policy.prefer_instrument_on_track_select {
                    self.entity_to_bank
                        .get(&(track_id, BankScope::Instrument))
                        .or_else(|| self.entity_to_bank.get(&(track_id, BankScope::Track)))
                        .copied()
                } else {
                    self.entity_to_bank
                        .get(&(track_id, BankScope::Track))
                        .copied()
                }
            }
            (FocusFollowMode::FollowTrackSelection, FocusTarget::Plugin { track_id, .. }) => self
                .entity_to_bank
                .get(&(track_id, BankScope::Track))
                .copied(),
            (FocusFollowMode::FollowFocusedPlugin, FocusTarget::Track(_)) => self.active_bank_id,
            (
                FocusFollowMode::FollowFocusedPlugin,
                FocusTarget::Plugin {
                    plugin_id, scope, ..
                },
            ) => self
                .entity_to_bank
                .get(&(plugin_id, scope))
                .or_else(|| {
                    self.entity_to_bank
                        .get(&(plugin_id, BankScope::FocusedPlugin))
                })
                .copied(),
            (FocusFollowMode::FollowTrackOrPlugin, FocusTarget::Track(track_id)) => {
                if self.focus_policy.prefer_instrument_on_track_select {
                    self.entity_to_bank
                        .get(&(track_id, BankScope::Instrument))
                        .or_else(|| self.entity_to_bank.get(&(track_id, BankScope::Track)))
                        .copied()
                } else {
                    self.entity_to_bank
                        .get(&(track_id, BankScope::Track))
                        .copied()
                }
            }
            (
                FocusFollowMode::FollowTrackOrPlugin,
                FocusTarget::Plugin {
                    track_id,
                    plugin_id,
                    scope,
                },
            ) => self
                .entity_to_bank
                .get(&(plugin_id, scope))
                .or_else(|| {
                    self.entity_to_bank
                        .get(&(plugin_id, BankScope::FocusedPlugin))
                })
                .or_else(|| self.entity_to_bank.get(&(track_id, BankScope::Track)))
                .copied(),
        }
    }

    fn switch_active_bank(&mut self, next_bank: Option<BankId>) {
        self.active_bank_id = next_bank;
        self.pickup_armed.clear();
        if self.focus_policy.auto_reset_pickup_on_switch {
            if let Some(bank_id) = next_bank {
                if let Some(bank) = self.banks.get(&bank_id) {
                    for (slot_idx, mapping) in &bank.slots {
                        if mapping.pickup_mode != PickupMode::Immediate {
                            self.pickup_armed.insert(*slot_idx);
                        }
                    }
                }
            }
        }
    }

    fn record_event(&mut self, event: MappingEvent) {
        self.audit_seq = self.audit_seq.saturating_add(1);
        self.recent_events.insert(self.audit_seq, event);
        while self.recent_events.len() > MAX_AUDIT_EVENTS {
            if let Some(first_key) = self.recent_events.keys().next().copied() {
                self.recent_events.remove(&first_key);
            }
        }
    }
}

fn validate_unit(value: f64) -> Result<(), SpecError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(SpecError::InvalidNormalizedInput(value));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
