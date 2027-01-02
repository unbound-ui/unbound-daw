use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum MidiLearnSpecError {
    InvalidChannel(u8),
    InvalidCcNumber(u8),
    InvalidDataByte(u8),
    InvalidPickupTolerance(f64),
    InvalidRelativeStep(f64),
    InvalidAccelFactor(f64),
    InvalidParameterValue(f64),
    InvalidNormalizedRange { min_norm: f64, max_norm: f64 },
    EmptyParamId,
    BlockedCc(MidiCcKey),
    MappingNotFound(String),
    DuplicateMapping(String),
    InvalidLearnWindow,
}

impl fmt::Display for MidiLearnSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => write!(f, "无效的 MIDI 通道：{ch}（有效范围为 0..=15）"),
            Self::InvalidCcNumber(cc) => {
                write!(f, "无效的 MIDI CC 编号：{cc}（有效范围为 0..=127）")
            }
            Self::InvalidDataByte(val) => {
                write!(f, "无效的 MIDI 数据字节：{val}（有效范围为 0..=127）")
            }
            Self::InvalidPickupTolerance(tol) => {
                write!(f, "无效的接管容差：{tol}（须为有限值且位于 (0.0, 0.25]）")
            }
            Self::InvalidRelativeStep(step) => {
                write!(f, "无效的相对编码器步长：{step}（须为有限值且大于 0.0）")
            }
            Self::InvalidAccelFactor(gain) => {
                write!(
                    f,
                    "无效的编码器加速系数：{gain}（须为有限值且位于 [0.0, 4.0]）"
                )
            }
            Self::InvalidParameterValue(val) => {
                write!(
                    f,
                    "无效的归一化参数值：{val}（须为有限值且位于 [0.0, 1.0]）"
                )
            }
            Self::InvalidNormalizedRange { min_norm, max_norm } => {
                write!(
                    f,
                    "无效的参数映射区间：[{min_norm}, {max_norm}]（须满足 0.0 <= min < max <= 1.0）"
                )
            }
            Self::EmptyParamId => write!(f, "参数标识符不能为空"),
            Self::BlockedCc(key) => {
                write!(
                    f,
                    "MIDI 控制键（通道 {} / CC {}）已被屏蔽，无法学习或绑定",
                    key.channel, key.cc_number
                )
            }
            Self::MappingNotFound(param_id) => write!(f, "未找到参数映射：{param_id}"),
            Self::DuplicateMapping(param_id) => write!(f, "参数映射已存在：{param_id}"),
            Self::InvalidLearnWindow => write!(f, "MIDI Learn 学习超时窗口必须大于 0 毫秒"),
        }
    }
}

impl std::error::Error for MidiLearnSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiCcKey {
    pub channel: u8,
    pub cc_number: u8,
}

impl MidiCcKey {
    pub fn new(channel: u8, cc_number: u8) -> Result<Self, MidiLearnSpecError> {
        if channel > 15 {
            return Err(MidiLearnSpecError::InvalidChannel(channel));
        }
        if cc_number > 127 {
            return Err(MidiLearnSpecError::InvalidCcNumber(cc_number));
        }
        Ok(Self { channel, cc_number })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickupMode {
    Jump,
    Pickup,
    Scale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelativeEncoding {
    TwosComplement,
    BinaryOffset,
    SignMagnitude,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PickupConfig {
    pub mode: PickupMode,
    pub tolerance: f64,
    pub resolution_14bit: bool,
}

impl Default for PickupConfig {
    fn default() -> Self {
        Self {
            mode: PickupMode::Pickup,
            tolerance: 0.015,
            resolution_14bit: false,
        }
    }
}

impl PickupConfig {
    pub fn validate(&self) -> Result<(), MidiLearnSpecError> {
        if !self.tolerance.is_finite() || self.tolerance <= 0.0 || self.tolerance > 0.25 {
            return Err(MidiLearnSpecError::InvalidPickupTolerance(self.tolerance));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RelativeEncoderConfig {
    pub encoding: RelativeEncoding,
    pub base_step: f64,
    pub accel_gain: f64,
    pub max_delta_per_event: i8,
}

impl Default for RelativeEncoderConfig {
    fn default() -> Self {
        Self {
            encoding: RelativeEncoding::TwosComplement,
            base_step: 1.0 / 127.0,
            accel_gain: 0.25,
            max_delta_per_event: 64,
        }
    }
}

impl RelativeEncoderConfig {
    pub fn validate(&self) -> Result<(), MidiLearnSpecError> {
        if !self.base_step.is_finite() || self.base_step <= 0.0 || self.base_step > 1.0 {
            return Err(MidiLearnSpecError::InvalidRelativeStep(self.base_step));
        }
        if !self.accel_gain.is_finite() || self.accel_gain < 0.0 || self.accel_gain > 4.0 {
            return Err(MidiLearnSpecError::InvalidAccelFactor(self.accel_gain));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PickupState {
    pub is_latched: bool,
    pub last_hardware_norm: Option<f64>,
    pub last_target_norm: f64,
}

impl PickupState {
    pub fn new(initial_target_norm: f64) -> Self {
        Self {
            is_latched: false,
            last_hardware_norm: None,
            last_target_norm: initial_target_norm.clamp(0.0, 1.0),
        }
    }

    pub fn reset_latch(&mut self, current_target_norm: f64) {
        self.is_latched = false;
        self.last_hardware_norm = None;
        self.last_target_norm = current_target_norm.clamp(0.0, 1.0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PickupUpdateResult {
    pub applied_value: f64,
    pub is_latched: bool,
    pub crossed_target: bool,
    pub moved: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MidiLearnMode {
    Absolute(PickupConfig),
    Relative(RelativeEncoderConfig),
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiMappingEntry {
    pub param_id: String,
    pub key: MidiCcKey,
    pub mode: MidiLearnMode,
    pub min_norm: f64,
    pub max_norm: f64,
    pub inverted: bool,
    pub pickup_state: PickupState,
}

impl MidiMappingEntry {
    pub fn new(
        param_id: String,
        key: MidiCcKey,
        mode: MidiLearnMode,
        min_norm: f64,
        max_norm: f64,
        inverted: bool,
        initial_value_norm: f64,
    ) -> Result<Self, MidiLearnSpecError> {
        if param_id.trim().is_empty() {
            return Err(MidiLearnSpecError::EmptyParamId);
        }
        validate_norm(initial_value_norm)?;
        if !min_norm.is_finite()
            || !max_norm.is_finite()
            || min_norm < 0.0
            || max_norm > 1.0
            || min_norm >= max_norm
        {
            return Err(MidiLearnSpecError::InvalidNormalizedRange { min_norm, max_norm });
        }
        match mode {
            MidiLearnMode::Absolute(cfg) => cfg.validate()?,
            MidiLearnMode::Relative(cfg) => cfg.validate()?,
        }
        Ok(Self {
            param_id,
            key,
            mode,
            min_norm,
            max_norm,
            inverted,
            pickup_state: PickupState::new(initial_value_norm),
        })
    }

    pub fn apply_range(&self, norm: f64) -> f64 {
        let clamped = norm.clamp(0.0, 1.0);
        let directed = if self.inverted {
            1.0 - clamped
        } else {
            clamped
        };
        self.min_norm + directed * (self.max_norm - self.min_norm)
    }

    pub fn unmap_range(&self, value_norm: f64) -> f64 {
        let span = self.max_norm - self.min_norm;
        if span <= f64::EPSILON {
            return 0.0;
        }
        let ratio = ((value_norm - self.min_norm) / span).clamp(0.0, 1.0);
        if self.inverted { 1.0 - ratio } else { ratio }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LearnSessionState {
    Idle,
    Armed {
        param_id: String,
        started_at_ms: u64,
        timeout_ms: u64,
    },
    Captured {
        param_id: String,
        key: MidiCcKey,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct RegistrySnapshotSummary {
    pub mapping_count: usize,
    pub latched_count: usize,
    pub blocked_cc_count: usize,
    pub learn_active: bool,
    pub mapped_params: BTreeSet<String>,
}

#[derive(Debug, Clone, Default)]
pub struct MidiLearnRegistry {
    mappings: BTreeMap<MidiCcKey, MidiMappingEntry>,
    param_index: BTreeMap<String, MidiCcKey>,
    blocked_ccs: BTreeSet<MidiCcKey>,
    session: LearnSessionState,
}

impl Default for LearnSessionState {
    fn default() -> Self {
        Self::Idle
    }
}

impl MidiLearnRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn session(&self) -> &LearnSessionState {
        &self.session
    }

    pub fn mappings(&self) -> &BTreeMap<MidiCcKey, MidiMappingEntry> {
        &self.mappings
    }

    pub fn block_cc(&mut self, key: MidiCcKey) {
        self.blocked_ccs.insert(key);
    }

    pub fn unblock_cc(&mut self, key: MidiCcKey) {
        self.blocked_ccs.remove(&key);
    }

    pub fn is_cc_blocked(&self, key: MidiCcKey) -> bool {
        self.blocked_ccs.contains(&key)
    }

    pub fn arm_learn(
        &mut self,
        param_id: String,
        started_at_ms: u64,
        timeout_ms: u64,
    ) -> Result<(), MidiLearnSpecError> {
        if param_id.trim().is_empty() {
            return Err(MidiLearnSpecError::EmptyParamId);
        }
        if timeout_ms == 0 {
            return Err(MidiLearnSpecError::InvalidLearnWindow);
        }
        self.session = LearnSessionState::Armed {
            param_id,
            started_at_ms,
            timeout_ms,
        };
        Ok(())
    }

    pub fn cancel_learn(&mut self) {
        self.session = LearnSessionState::Idle;
    }

    pub fn check_timeout(&mut self, now_ms: u64) -> bool {
        if let LearnSessionState::Armed {
            started_at_ms,
            timeout_ms,
            ..
        } = &self.session
            && now_ms.saturating_sub(*started_at_ms) >= *timeout_ms
        {
            self.session = LearnSessionState::Idle;
            return true;
        }
        false
    }

    pub fn process_learn_cc(
        &mut self,
        key: MidiCcKey,
        now_ms: u64,
    ) -> Result<Option<(String, MidiCcKey)>, MidiLearnSpecError> {
        if self.check_timeout(now_ms) {
            return Ok(None);
        }
        let param_id = match &self.session {
            LearnSessionState::Armed { param_id, .. } => param_id.clone(),
            LearnSessionState::Idle | LearnSessionState::Captured { .. } => return Ok(None),
        };
        if self.blocked_ccs.contains(&key) {
            return Err(MidiLearnSpecError::BlockedCc(key));
        }
        self.session = LearnSessionState::Captured {
            param_id: param_id.clone(),
            key,
        };
        Ok(Some((param_id, key)))
    }

    pub fn register_mapping(&mut self, entry: MidiMappingEntry) -> Result<(), MidiLearnSpecError> {
        if self.blocked_ccs.contains(&entry.key) {
            return Err(MidiLearnSpecError::BlockedCc(entry.key));
        }
        if self.param_index.contains_key(&entry.param_id) {
            return Err(MidiLearnSpecError::DuplicateMapping(entry.param_id));
        }
        if let Some(existing) = self.mappings.get(&entry.key) {
            return Err(MidiLearnSpecError::DuplicateMapping(
                existing.param_id.clone(),
            ));
        }
        let key = entry.key;
        let param_id = entry.param_id.clone();
        self.param_index.insert(param_id, key);
        self.mappings.insert(key, entry);
        Ok(())
    }

    pub fn remove_by_param(
        &mut self,
        param_id: &str,
    ) -> Result<MidiMappingEntry, MidiLearnSpecError> {
        let Some(key) = self.param_index.remove(param_id) else {
            return Err(MidiLearnSpecError::MappingNotFound(param_id.to_owned()));
        };
        match self.mappings.remove(&key) {
            Some(entry) => Ok(entry),
            None => Err(MidiLearnSpecError::MappingNotFound(param_id.to_owned())),
        }
    }

    pub fn reset_pickup_latch(
        &mut self,
        param_id: &str,
        current_target_norm: f64,
    ) -> Result<(), MidiLearnSpecError> {
        validate_norm(current_target_norm)?;
        let Some(key) = self.param_index.get(param_id).copied() else {
            return Err(MidiLearnSpecError::MappingNotFound(param_id.to_owned()));
        };
        if let Some(entry) = self.mappings.get_mut(&key) {
            entry.pickup_state.reset_latch(current_target_norm);
            return Ok(());
        }
        Err(MidiLearnSpecError::MappingNotFound(param_id.to_owned()))
    }

    pub fn process_cc_event(
        &mut self,
        key: MidiCcKey,
        raw_value: u8,
        current_target_norm: f64,
    ) -> Result<Option<(String, PickupUpdateResult)>, MidiLearnSpecError> {
        validate_norm(current_target_norm)?;
        let Some(entry) = self.mappings.get_mut(&key) else {
            return Ok(None);
        };
        let param_id = entry.param_id.clone();
        let result = match entry.mode {
            MidiLearnMode::Absolute(cfg) => {
                let raw_norm = normalize_cc_7bit(raw_value)?;
                let mapped_hw = entry.apply_range(raw_norm);
                let out = evaluate_pickup(
                    &mut entry.pickup_state,
                    current_target_norm,
                    mapped_hw,
                    &cfg,
                )?;
                out
            }
            MidiLearnMode::Relative(cfg) => {
                let (next_val, delta) = apply_relative_step(current_target_norm, raw_value, &cfg)?;
                let bounded = next_val.clamp(entry.min_norm, entry.max_norm);
                let moved = (bounded - current_target_norm).abs() > f64::EPSILON || delta != 0;
                entry.pickup_state.is_latched = true;
                entry.pickup_state.last_target_norm = bounded;
                PickupUpdateResult {
                    applied_value: bounded,
                    is_latched: true,
                    crossed_target: false,
                    moved,
                }
            }
        };
        Ok(Some((param_id, result)))
    }

    pub fn snapshot_summary(&self) -> RegistrySnapshotSummary {
        let mut latched_count = 0usize;
        let mut mapped_params = BTreeSet::new();
        for entry in self.mappings.values() {
            if entry.pickup_state.is_latched {
                latched_count += 1;
            }
            mapped_params.insert(entry.param_id.clone());
        }
        RegistrySnapshotSummary {
            mapping_count: self.mappings.len(),
            latched_count,
            blocked_cc_count: self.blocked_ccs.len(),
            learn_active: matches!(self.session, LearnSessionState::Armed { .. }),
            mapped_params,
        }
    }
}

pub fn validate_norm(value: f64) -> Result<(), MidiLearnSpecError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(MidiLearnSpecError::InvalidParameterValue(value));
    }
    Ok(())
}

pub fn normalize_cc_7bit(raw_byte: u8) -> Result<f64, MidiLearnSpecError> {
    if raw_byte > 127 {
        return Err(MidiLearnSpecError::InvalidDataByte(raw_byte));
    }
    Ok(f64::from(raw_byte) / 127.0)
}

pub fn normalize_cc_14bit(msb: u8, lsb: u8) -> Result<f64, MidiLearnSpecError> {
    if msb > 127 {
        return Err(MidiLearnSpecError::InvalidDataByte(msb));
    }
    if lsb > 127 {
        return Err(MidiLearnSpecError::InvalidDataByte(lsb));
    }
    let combined = (u16::from(msb) << 7) | u16::from(lsb);
    Ok(f64::from(combined) / 16383.0)
}

pub fn decode_relative_raw(
    encoding: RelativeEncoding,
    raw_byte: u8,
) -> Result<i8, MidiLearnSpecError> {
    if raw_byte > 127 {
        return Err(MidiLearnSpecError::InvalidDataByte(raw_byte));
    }
    let delta = match encoding {
        RelativeEncoding::TwosComplement => {
            if raw_byte < 64 {
                raw_byte as i8
            } else {
                (i16::from(raw_byte) - 128) as i8
            }
        }
        RelativeEncoding::BinaryOffset => (i16::from(raw_byte) - 64) as i8,
        RelativeEncoding::SignMagnitude => {
            if raw_byte < 64 {
                raw_byte as i8
            } else {
                -((raw_byte - 64) as i8)
            }
        }
    };
    Ok(delta)
}

pub fn apply_relative_step(
    current_value: f64,
    raw_byte: u8,
    config: &RelativeEncoderConfig,
) -> Result<(f64, i8), MidiLearnSpecError> {
    validate_norm(current_value)?;
    config.validate()?;
    let raw_delta = decode_relative_raw(config.encoding, raw_byte)?;
    let max_abs = i16::from(config.max_delta_per_event.unsigned_abs()).max(1);
    let clamped_delta = i16::from(raw_delta).clamp(-max_abs, max_abs) as i8;
    if clamped_delta == 0 {
        return Ok((current_value, 0));
    }
    let mag = f64::from(clamped_delta.unsigned_abs());
    let accel = 1.0 + config.accel_gain * (mag - 1.0).max(0.0);
    let step = f64::from(clamped_delta) * config.base_step * accel;
    let next = (current_value + step).clamp(0.0, 1.0);
    Ok((next, clamped_delta))
}

pub fn evaluate_pickup(
    state: &mut PickupState,
    target_norm: f64,
    hardware_norm: f64,
    config: &PickupConfig,
) -> Result<PickupUpdateResult, MidiLearnSpecError> {
    validate_norm(target_norm)?;
    validate_norm(hardware_norm)?;
    config.validate()?;

    if (target_norm - state.last_target_norm).abs() > config.tolerance
        && state.is_latched
        && matches!(config.mode, PickupMode::Pickup | PickupMode::Scale)
    {
        state.is_latched = false;
    }

    let prev_hw = state.last_hardware_norm;
    state.last_hardware_norm = Some(hardware_norm);

    if matches!(config.mode, PickupMode::Jump) {
        state.is_latched = true;
        state.last_target_norm = hardware_norm;
        return Ok(PickupUpdateResult {
            applied_value: hardware_norm,
            is_latched: true,
            crossed_target: false,
            moved: (hardware_norm - target_norm).abs() > f64::EPSILON,
        });
    }

    if state.is_latched {
        state.last_target_norm = hardware_norm;
        return Ok(PickupUpdateResult {
            applied_value: hardware_norm,
            is_latched: true,
            crossed_target: false,
            moved: (hardware_norm - target_norm).abs() > f64::EPSILON,
        });
    }

    let within_tolerance = (hardware_norm - target_norm).abs() <= config.tolerance;
    let crossed = match prev_hw {
        Some(prev) => {
            (prev < target_norm && hardware_norm >= target_norm)
                || (prev > target_norm && hardware_norm <= target_norm)
        }
        None => false,
    };

    if within_tolerance || crossed {
        state.is_latched = true;
        state.last_target_norm = hardware_norm;
        return Ok(PickupUpdateResult {
            applied_value: hardware_norm,
            is_latched: true,
            crossed_target: crossed,
            moved: (hardware_norm - target_norm).abs() > f64::EPSILON,
        });
    }

    if matches!(config.mode, PickupMode::Scale) {
        if let Some(prev) = prev_hw {
            let hw_delta = hardware_norm - prev;
            let scaled = if hw_delta > 0.0 && prev < 1.0 {
                let remaining_hw = (1.0 - prev).max(f64::EPSILON);
                let remaining_target = (1.0 - target_norm).max(0.0);
                (target_norm + (hw_delta / remaining_hw) * remaining_target).clamp(0.0, 1.0)
            } else if hw_delta < 0.0 && prev > 0.0 {
                let remaining_hw = prev.max(f64::EPSILON);
                let remaining_target = target_norm.max(0.0);
                (target_norm + (hw_delta / remaining_hw) * remaining_target).clamp(0.0, 1.0)
            } else {
                target_norm
            };
            let moved = (scaled - target_norm).abs() > f64::EPSILON;
            state.last_target_norm = scaled;
            return Ok(PickupUpdateResult {
                applied_value: scaled,
                is_latched: false,
                crossed_target: false,
                moved,
            });
        }
    }

    state.last_target_norm = target_norm;
    Ok(PickupUpdateResult {
        applied_value: target_norm,
        is_latched: false,
        crossed_target: false,
        moved: false,
    })
}

#[cfg(test)]
mod tests;
