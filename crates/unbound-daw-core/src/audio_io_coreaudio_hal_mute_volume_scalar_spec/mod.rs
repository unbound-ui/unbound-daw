use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HalDeviceId(pub u32);

impl HalDeviceId {
    pub fn new(raw: u32) -> Result<Self, HalVolumeError> {
        if raw == 0 {
            return Err(HalVolumeError::InvalidDeviceId);
        }
        Ok(Self(raw))
    }

    pub fn raw(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HalScope {
    Output,
    Input,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MuteReason {
    UserRequest,
    HardwareSwitch,
    SafetyProtection,
    DeviceReset,
    Unplugged,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VolumeScalar(f32);

impl VolumeScalar {
    pub fn new(value: f32) -> Result<Self, HalVolumeError> {
        if !value.is_finite() {
            return Err(HalVolumeError::InvalidScalarValue {
                value_bits: value.to_bits(),
            });
        }
        if !(0.0..=1.0).contains(&value) {
            return Err(HalVolumeError::ScalarOutOfRange { value });
        }
        let normalized = if value == 0.0 { 0.0 } else { value };
        Ok(Self(normalized))
    }

    pub fn clamped(value: f32) -> Result<Self, HalVolumeError> {
        if !value.is_finite() {
            return Err(HalVolumeError::InvalidScalarValue {
                value_bits: value.to_bits(),
            });
        }
        let clamped = value.clamp(0.0, 1.0);
        let normalized = if clamped == 0.0 { 0.0 } else { clamped };
        Ok(Self(normalized))
    }

    pub fn silence() -> Self {
        Self(0.0)
    }

    pub fn unity() -> Self {
        Self(1.0)
    }

    pub fn get(self) -> f32 {
        self.0
    }

    pub fn approx_eq(self, other: Self, epsilon: f32) -> bool {
        (self.0 - other.0).abs() <= epsilon
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum HalVolumeError {
    InvalidDeviceId,
    InvalidScalarValue { value_bits: u32 },
    ScalarOutOfRange { value: f32 },
    InvalidTolerance { value: f32 },
    InvalidStepDelta { value: f32 },
    InvalidDbRange { min_db: f32, max_db: f32 },
    InvalidSequence { current: u64, incoming: u64 },
    DeviceAlreadyRegistered { device_id: u32, scope: HalScope },
    DeviceNotFound { device_id: u32, scope: HalScope },
    SafetyMuteLocked { device_id: u32, scope: HalScope },
}

impl fmt::Display for HalVolumeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDeviceId => write!(f, "核心音频设备标识不能为零"),
            Self::InvalidScalarValue { value_bits } => {
                write!(f, "音量标量不是有限浮点数，位模式为 0x{value_bits:08x}")
            }
            Self::ScalarOutOfRange { value } => {
                write!(f, "音量标量 {value:.6} 超出允许区间 [0.0, 1.0]")
            }
            Self::InvalidTolerance { value } => {
                write!(
                    f,
                    "音量同步容差 {value:.6} 必须为非负且小于等于 0.1 的有限值"
                )
            }
            Self::InvalidStepDelta { value } => {
                write!(f, "单步音量变化上限 {value:.6} 必须位于 (0.0, 1.0] 区间")
            }
            Self::InvalidDbRange { min_db, max_db } => {
                write!(
                    f,
                    "分贝映射区间无效：最小值 {min_db:.2} 必须小于最大值 {max_db:.2}"
                )
            }
            Self::InvalidSequence { current, incoming } => {
                write!(
                    f,
                    "状态序号乱序或回退：当前序号 {current}，收到序号 {incoming}"
                )
            }
            Self::DeviceAlreadyRegistered { device_id, scope } => {
                write!(f, "设备 {device_id} 的 {:?} 作用域已注册", scope)
            }
            Self::DeviceNotFound { device_id, scope } => {
                write!(f, "未找到设备 {device_id} 的 {:?} 作用域状态", scope)
            }
            Self::SafetyMuteLocked { device_id, scope } => {
                write!(
                    f,
                    "设备 {device_id} 的 {:?} 作用域处于安全静音锁定状态，禁止隐式解除",
                    scope
                )
            }
        }
    }
}

impl std::error::Error for HalVolumeError {}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncPolicy {
    pub scalar_epsilon: f32,
    pub max_step_delta: f32,
    pub min_db: f32,
    pub max_db: f32,
    pub preserve_volume_on_mute: bool,
    pub auto_unmute_on_volume_raise: bool,
    pub require_explicit_safety_clear: bool,
    pub max_audit_events: usize,
}

impl Default for SyncPolicy {
    fn default() -> Self {
        Self {
            scalar_epsilon: 1e-4,
            max_step_delta: 0.25,
            min_db: -96.0,
            max_db: 0.0,
            preserve_volume_on_mute: true,
            auto_unmute_on_volume_raise: false,
            require_explicit_safety_clear: true,
            max_audit_events: 256,
        }
    }
}

impl SyncPolicy {
    pub fn validate(&self) -> Result<(), HalVolumeError> {
        if !self.scalar_epsilon.is_finite()
            || self.scalar_epsilon < 0.0
            || self.scalar_epsilon > 0.1
        {
            return Err(HalVolumeError::InvalidTolerance {
                value: self.scalar_epsilon,
            });
        }
        if !self.max_step_delta.is_finite()
            || self.max_step_delta <= 0.0
            || self.max_step_delta > 1.0
        {
            return Err(HalVolumeError::InvalidStepDelta {
                value: self.max_step_delta,
            });
        }
        if !self.min_db.is_finite() || !self.max_db.is_finite() || self.min_db >= self.max_db {
            return Err(HalVolumeError::InvalidDbRange {
                min_db: self.min_db,
                max_db: self.max_db,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelVolumeState {
    pub device_id: HalDeviceId,
    pub scope: HalScope,
    pub target_scalar: VolumeScalar,
    pub hardware_scalar: VolumeScalar,
    pub pre_mute_scalar: VolumeScalar,
    pub hard_muted: bool,
    pub mute_reasons: BTreeSet<MuteReason>,
    pub last_seq: u64,
    pub sync_dirty: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SyncAction {
    NoOp,
    WriteVolume {
        device_id: HalDeviceId,
        scope: HalScope,
        scalar: VolumeScalar,
    },
    WriteMute {
        device_id: HalDeviceId,
        scope: HalScope,
        muted: bool,
    },
    WriteMuteAndVolume {
        device_id: HalDeviceId,
        scope: HalScope,
        muted: bool,
        scalar: VolumeScalar,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncReport {
    pub action: SyncAction,
    pub effective_scalar: VolumeScalar,
    pub clamped_by_slew: bool,
    pub blocked_by_mute: bool,
    pub hard_muted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditKind {
    DeviceRegistered,
    DeviceUnregistered,
    TargetVolumeUpdated,
    HardwareVolumeIngested,
    HardMuteApplied,
    MuteReasonCleared,
    HardwareMuteIngested,
    Reconciled,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditEvent {
    pub seq: u64,
    pub device_id: HalDeviceId,
    pub scope: HalScope,
    pub kind: AuditKind,
    pub scalar: VolumeScalar,
    pub hard_muted: bool,
}

pub struct CoreAudioHalVolumeSync {
    policy: SyncPolicy,
    devices: BTreeMap<(HalDeviceId, HalScope), ChannelVolumeState>,
    audit_log: Vec<AuditEvent>,
}

impl CoreAudioHalVolumeSync {
    pub fn new(policy: SyncPolicy) -> Result<Self, HalVolumeError> {
        policy.validate()?;
        Ok(Self {
            policy,
            devices: BTreeMap::new(),
            audit_log: Vec::new(),
        })
    }

    pub fn policy(&self) -> &SyncPolicy {
        &self.policy
    }

    pub fn device_count(&self) -> usize {
        self.devices.len()
    }

    pub fn audit_events(&self) -> &[AuditEvent] {
        &self.audit_log
    }

    pub fn register_device(
        &mut self,
        device_id: HalDeviceId,
        scope: HalScope,
        initial_scalar: f32,
        initial_muted: bool,
        seq: u64,
    ) -> Result<(), HalVolumeError> {
        let key = (device_id, scope);
        if self.devices.contains_key(&key) {
            return Err(HalVolumeError::DeviceAlreadyRegistered {
                device_id: device_id.raw(),
                scope,
            });
        }
        let scalar = VolumeScalar::new(initial_scalar)?;
        let mut mute_reasons = BTreeSet::new();
        if initial_muted {
            mute_reasons.insert(MuteReason::HardwareSwitch);
        }
        let state = ChannelVolumeState {
            device_id,
            scope,
            target_scalar: scalar,
            hardware_scalar: scalar,
            pre_mute_scalar: scalar,
            hard_muted: initial_muted,
            mute_reasons,
            last_seq: seq,
            sync_dirty: false,
        };
        self.devices.insert(key, state);
        self.push_audit(
            seq,
            device_id,
            scope,
            AuditKind::DeviceRegistered,
            scalar,
            initial_muted,
        );
        Ok(())
    }

    pub fn unregister_device(
        &mut self,
        device_id: HalDeviceId,
        scope: HalScope,
    ) -> Result<ChannelVolumeState, HalVolumeError> {
        let removed =
            self.devices
                .remove(&(device_id, scope))
                .ok_or(HalVolumeError::DeviceNotFound {
                    device_id: device_id.raw(),
                    scope,
                })?;
        self.push_audit(
            removed.last_seq,
            device_id,
            scope,
            AuditKind::DeviceUnregistered,
            removed.hardware_scalar,
            removed.hard_muted,
        );
        Ok(removed)
    }

    pub fn snapshot(
        &self,
        device_id: HalDeviceId,
        scope: HalScope,
    ) -> Result<ChannelVolumeState, HalVolumeError> {
        self.devices
            .get(&(device_id, scope))
            .cloned()
            .ok_or(HalVolumeError::DeviceNotFound {
                device_id: device_id.raw(),
                scope,
            })
    }

    pub fn set_target_volume(
        &mut self,
        device_id: HalDeviceId,
        scope: HalScope,
        desired_scalar: f32,
        seq: u64,
    ) -> Result<SyncReport, HalVolumeError> {
        let desired = VolumeScalar::new(desired_scalar)?;
        let epsilon = self.policy.scalar_epsilon;
        let max_step = self.policy.max_step_delta;
        let auto_unmute = self.policy.auto_unmute_on_volume_raise;
        let require_safety_clear = self.policy.require_explicit_safety_clear;
        let preserve_volume = self.policy.preserve_volume_on_mute;

        let report = {
            let state = self.get_state_mut(device_id, scope)?;
            validate_sequence(state.last_seq, seq)?;
            state.last_seq = seq;

            let (next_target, clamped_by_slew) =
                apply_slew_limit(state.target_scalar, desired, max_step)?;
            state.target_scalar = next_target;

            if state.hard_muted {
                let safety_locked = require_safety_clear
                    && state.mute_reasons.contains(&MuteReason::SafetyProtection);
                if auto_unmute && !safety_locked && desired.get() > epsilon {
                    state.mute_reasons.clear();
                    state.hard_muted = false;
                    state.hardware_scalar = next_target;
                    state.pre_mute_scalar = next_target;
                    state.sync_dirty = false;
                    SyncReport {
                        action: SyncAction::WriteMuteAndVolume {
                            device_id,
                            scope,
                            muted: false,
                            scalar: next_target,
                        },
                        effective_scalar: next_target,
                        clamped_by_slew,
                        blocked_by_mute: false,
                        hard_muted: false,
                    }
                } else {
                    if preserve_volume && desired.get() > epsilon {
                        state.pre_mute_scalar = next_target;
                    }
                    state.sync_dirty = !state
                        .hardware_scalar
                        .approx_eq(VolumeScalar::silence(), epsilon);
                    SyncReport {
                        action: SyncAction::NoOp,
                        effective_scalar: VolumeScalar::silence(),
                        clamped_by_slew,
                        blocked_by_mute: true,
                        hard_muted: true,
                    }
                }
            } else {
                state.pre_mute_scalar = next_target;
                if state.hardware_scalar.approx_eq(next_target, epsilon) {
                    state.sync_dirty = false;
                    SyncReport {
                        action: SyncAction::NoOp,
                        effective_scalar: state.hardware_scalar,
                        clamped_by_slew,
                        blocked_by_mute: false,
                        hard_muted: false,
                    }
                } else {
                    state.hardware_scalar = next_target;
                    state.sync_dirty = false;
                    SyncReport {
                        action: SyncAction::WriteVolume {
                            device_id,
                            scope,
                            scalar: next_target,
                        },
                        effective_scalar: next_target,
                        clamped_by_slew,
                        blocked_by_mute: false,
                        hard_muted: false,
                    }
                }
            }
        };

        self.push_audit(
            seq,
            device_id,
            scope,
            AuditKind::TargetVolumeUpdated,
            report.effective_scalar,
            report.hard_muted,
        );
        Ok(report)
    }

    pub fn ingest_hardware_volume(
        &mut self,
        device_id: HalDeviceId,
        scope: HalScope,
        reported_scalar: f32,
        seq: u64,
    ) -> Result<SyncReport, HalVolumeError> {
        let reported = VolumeScalar::clamped(reported_scalar)?;
        let epsilon = self.policy.scalar_epsilon;

        let report = {
            let state = self.get_state_mut(device_id, scope)?;
            validate_sequence(state.last_seq, seq)?;
            state.last_seq = seq;

            if state.hard_muted {
                if reported.get() > epsilon {
                    state.sync_dirty = true;
                    SyncReport {
                        action: SyncAction::WriteMuteAndVolume {
                            device_id,
                            scope,
                            muted: true,
                            scalar: VolumeScalar::silence(),
                        },
                        effective_scalar: VolumeScalar::silence(),
                        clamped_by_slew: false,
                        blocked_by_mute: true,
                        hard_muted: true,
                    }
                } else {
                    state.hardware_scalar = VolumeScalar::silence();
                    state.sync_dirty = false;
                    SyncReport {
                        action: SyncAction::NoOp,
                        effective_scalar: VolumeScalar::silence(),
                        clamped_by_slew: false,
                        blocked_by_mute: true,
                        hard_muted: true,
                    }
                }
            } else {
                state.hardware_scalar = reported;
                state.target_scalar = reported;
                state.pre_mute_scalar = reported;
                state.sync_dirty = false;
                SyncReport {
                    action: SyncAction::NoOp,
                    effective_scalar: reported,
                    clamped_by_slew: false,
                    blocked_by_mute: false,
                    hard_muted: false,
                }
            }
        };

        self.push_audit(
            seq,
            device_id,
            scope,
            AuditKind::HardwareVolumeIngested,
            report.effective_scalar,
            report.hard_muted,
        );
        Ok(report)
    }

    pub fn apply_hard_mute(
        &mut self,
        device_id: HalDeviceId,
        scope: HalScope,
        reason: MuteReason,
        seq: u64,
    ) -> Result<SyncReport, HalVolumeError> {
        let preserve = self.policy.preserve_volume_on_mute;

        let report = {
            let state = self.get_state_mut(device_id, scope)?;
            validate_sequence(state.last_seq, seq)?;
            state.last_seq = seq;

            let was_muted = state.hard_muted;
            if !was_muted && preserve {
                state.pre_mute_scalar = state.target_scalar;
            }
            state.mute_reasons.insert(reason);
            state.hard_muted = true;
            state.hardware_scalar = VolumeScalar::silence();
            state.sync_dirty = false;

            if was_muted {
                SyncReport {
                    action: SyncAction::NoOp,
                    effective_scalar: VolumeScalar::silence(),
                    clamped_by_slew: false,
                    blocked_by_mute: true,
                    hard_muted: true,
                }
            } else {
                SyncReport {
                    action: SyncAction::WriteMuteAndVolume {
                        device_id,
                        scope,
                        muted: true,
                        scalar: VolumeScalar::silence(),
                    },
                    effective_scalar: VolumeScalar::silence(),
                    clamped_by_slew: false,
                    blocked_by_mute: true,
                    hard_muted: true,
                }
            }
        };

        self.push_audit(
            seq,
            device_id,
            scope,
            AuditKind::HardMuteApplied,
            report.effective_scalar,
            report.hard_muted,
        );
        Ok(report)
    }

    pub fn clear_mute_reason(
        &mut self,
        device_id: HalDeviceId,
        scope: HalScope,
        reason: MuteReason,
        explicit_safety_clear: bool,
        seq: u64,
    ) -> Result<SyncReport, HalVolumeError> {
        let require_safety_clear = self.policy.require_explicit_safety_clear;
        let preserve_volume = self.policy.preserve_volume_on_mute;

        let report = {
            let state = self.get_state_mut(device_id, scope)?;
            validate_sequence(state.last_seq, seq)?;
            if reason == MuteReason::SafetyProtection
                && require_safety_clear
                && !explicit_safety_clear
                && state.mute_reasons.contains(&MuteReason::SafetyProtection)
            {
                return Err(HalVolumeError::SafetyMuteLocked {
                    device_id: device_id.raw(),
                    scope,
                });
            }
            state.last_seq = seq;
            state.mute_reasons.remove(&reason);

            if state.mute_reasons.is_empty() && state.hard_muted {
                let restore = if preserve_volume {
                    state.pre_mute_scalar
                } else {
                    state.target_scalar
                };
                state.hard_muted = false;
                state.target_scalar = restore;
                state.hardware_scalar = restore;
                state.sync_dirty = false;
                SyncReport {
                    action: SyncAction::WriteMuteAndVolume {
                        device_id,
                        scope,
                        muted: false,
                        scalar: restore,
                    },
                    effective_scalar: restore,
                    clamped_by_slew: false,
                    blocked_by_mute: false,
                    hard_muted: false,
                }
            } else if state.hard_muted {
                SyncReport {
                    action: SyncAction::NoOp,
                    effective_scalar: VolumeScalar::silence(),
                    clamped_by_slew: false,
                    blocked_by_mute: true,
                    hard_muted: true,
                }
            } else {
                SyncReport {
                    action: SyncAction::NoOp,
                    effective_scalar: state.hardware_scalar,
                    clamped_by_slew: false,
                    blocked_by_mute: false,
                    hard_muted: false,
                }
            }
        };

        self.push_audit(
            seq,
            device_id,
            scope,
            AuditKind::MuteReasonCleared,
            report.effective_scalar,
            report.hard_muted,
        );
        Ok(report)
    }

    pub fn ingest_hardware_mute(
        &mut self,
        device_id: HalDeviceId,
        scope: HalScope,
        reported_muted: bool,
        seq: u64,
    ) -> Result<SyncReport, HalVolumeError> {
        let require_safety_clear = self.policy.require_explicit_safety_clear;
        let preserve_volume = self.policy.preserve_volume_on_mute;

        let report = {
            let state = self.get_state_mut(device_id, scope)?;
            validate_sequence(state.last_seq, seq)?;
            state.last_seq = seq;

            if reported_muted {
                if !state.hard_muted && preserve_volume {
                    state.pre_mute_scalar = state.target_scalar;
                }
                state.mute_reasons.insert(MuteReason::HardwareSwitch);
                state.hard_muted = true;
                state.hardware_scalar = VolumeScalar::silence();
                state.sync_dirty = false;
                SyncReport {
                    action: SyncAction::NoOp,
                    effective_scalar: VolumeScalar::silence(),
                    clamped_by_slew: false,
                    blocked_by_mute: true,
                    hard_muted: true,
                }
            } else {
                state.mute_reasons.remove(&MuteReason::HardwareSwitch);
                let still_protected = !state.mute_reasons.is_empty()
                    && (require_safety_clear
                        || state.mute_reasons.contains(&MuteReason::UserRequest));
                if still_protected {
                    state.sync_dirty = true;
                    SyncReport {
                        action: SyncAction::WriteMute {
                            device_id,
                            scope,
                            muted: true,
                        },
                        effective_scalar: VolumeScalar::silence(),
                        clamped_by_slew: false,
                        blocked_by_mute: true,
                        hard_muted: true,
                    }
                } else {
                    let restore = if preserve_volume {
                        state.pre_mute_scalar
                    } else {
                        state.target_scalar
                    };
                    state.hard_muted = false;
                    state.hardware_scalar = restore;
                    state.target_scalar = restore;
                    state.sync_dirty = false;
                    SyncReport {
                        action: SyncAction::WriteVolume {
                            device_id,
                            scope,
                            scalar: restore,
                        },
                        effective_scalar: restore,
                        clamped_by_slew: false,
                        blocked_by_mute: false,
                        hard_muted: false,
                    }
                }
            }
        };

        self.push_audit(
            seq,
            device_id,
            scope,
            AuditKind::HardwareMuteIngested,
            report.effective_scalar,
            report.hard_muted,
        );
        Ok(report)
    }

    pub fn reconcile(
        &mut self,
        device_id: HalDeviceId,
        scope: HalScope,
    ) -> Result<SyncReport, HalVolumeError> {
        let epsilon = self.policy.scalar_epsilon;
        let (seq, report) = {
            let state = self.get_state_mut(device_id, scope)?;
            let seq = state.last_seq;
            let report = if state.hard_muted {
                if state.sync_dirty || state.hardware_scalar.get() > epsilon {
                    state.hardware_scalar = VolumeScalar::silence();
                    state.sync_dirty = false;
                    SyncReport {
                        action: SyncAction::WriteMuteAndVolume {
                            device_id,
                            scope,
                            muted: true,
                            scalar: VolumeScalar::silence(),
                        },
                        effective_scalar: VolumeScalar::silence(),
                        clamped_by_slew: false,
                        blocked_by_mute: true,
                        hard_muted: true,
                    }
                } else {
                    SyncReport {
                        action: SyncAction::NoOp,
                        effective_scalar: VolumeScalar::silence(),
                        clamped_by_slew: false,
                        blocked_by_mute: true,
                        hard_muted: true,
                    }
                }
            } else if !state
                .hardware_scalar
                .approx_eq(state.target_scalar, epsilon)
            {
                state.hardware_scalar = state.target_scalar;
                state.sync_dirty = false;
                SyncReport {
                    action: SyncAction::WriteVolume {
                        device_id,
                        scope,
                        scalar: state.target_scalar,
                    },
                    effective_scalar: state.target_scalar,
                    clamped_by_slew: false,
                    blocked_by_mute: false,
                    hard_muted: false,
                }
            } else {
                state.sync_dirty = false;
                SyncReport {
                    action: SyncAction::NoOp,
                    effective_scalar: state.hardware_scalar,
                    clamped_by_slew: false,
                    blocked_by_mute: false,
                    hard_muted: false,
                }
            };
            (seq, report)
        };

        self.push_audit(
            seq,
            device_id,
            scope,
            AuditKind::Reconciled,
            report.effective_scalar,
            report.hard_muted,
        );
        Ok(report)
    }

    pub fn scalar_to_db(&self, scalar: VolumeScalar) -> f32 {
        if scalar.get() <= 0.0 {
            return self.policy.min_db;
        }
        let span = self.policy.max_db - self.policy.min_db;
        (self.policy.min_db + scalar.get() * span).clamp(self.policy.min_db, self.policy.max_db)
    }

    pub fn db_to_scalar(&self, db: f32) -> Result<VolumeScalar, HalVolumeError> {
        if !db.is_finite() {
            return Err(HalVolumeError::InvalidScalarValue {
                value_bits: db.to_bits(),
            });
        }
        if db <= self.policy.min_db {
            return Ok(VolumeScalar::silence());
        }
        if db >= self.policy.max_db {
            return Ok(VolumeScalar::unity());
        }
        let span = self.policy.max_db - self.policy.min_db;
        VolumeScalar::clamped((db - self.policy.min_db) / span)
    }

    fn get_state_mut(
        &mut self,
        device_id: HalDeviceId,
        scope: HalScope,
    ) -> Result<&mut ChannelVolumeState, HalVolumeError> {
        self.devices
            .get_mut(&(device_id, scope))
            .ok_or(HalVolumeError::DeviceNotFound {
                device_id: device_id.raw(),
                scope,
            })
    }

    fn push_audit(
        &mut self,
        seq: u64,
        device_id: HalDeviceId,
        scope: HalScope,
        kind: AuditKind,
        scalar: VolumeScalar,
        hard_muted: bool,
    ) {
        if self.policy.max_audit_events == 0 {
            return;
        }
        if self.audit_log.len() >= self.policy.max_audit_events {
            let overflow = self.audit_log.len() + 1 - self.policy.max_audit_events;
            self.audit_log.drain(0..overflow);
        }
        self.audit_log.push(AuditEvent {
            seq,
            device_id,
            scope,
            kind,
            scalar,
            hard_muted,
        });
    }
}

fn validate_sequence(current: u64, incoming: u64) -> Result<(), HalVolumeError> {
    if incoming <= current {
        return Err(HalVolumeError::InvalidSequence { current, incoming });
    }
    Ok(())
}

fn apply_slew_limit(
    current: VolumeScalar,
    desired: VolumeScalar,
    max_step: f32,
) -> Result<(VolumeScalar, bool), HalVolumeError> {
    let delta = desired.get() - current.get();
    if delta.abs() <= max_step {
        return Ok((desired, false));
    }
    let next = if delta > 0.0 {
        current.get() + max_step
    } else {
        current.get() - max_step
    };
    Ok((VolumeScalar::clamped(next)?, true))
}

#[cfg(test)]
mod tests;
