use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_POOL_CAPACITY: usize = 256;
const MAX_POOL_CAPACITY: usize = 65_536;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const MIN_BLOCK_FRAMES: usize = 1;
const MAX_BLOCK_FRAMES: usize = 16_384;
const DEFAULT_BLOCK_FRAMES: usize = 256;
const MAX_EVENTS_PER_BLOCK: usize = 4_096;
const DEFAULT_MAX_EVENTS_PER_BLOCK: usize = 256;
const MAX_SMOOTHING_TIME_MS: f64 = 60_000.0;
const DEFAULT_SMOOTHING_TIME_MS: f64 = 15.0;
const MIN_CONVERGENCE_EPSILON: f64 = 1.0e-12;
const MAX_CONVERGENCE_EPSILON: f64 = 1.0;
const DEFAULT_CONVERGENCE_EPSILON: f64 = 1.0e-6;
const MIN_EXPONENTIAL_FLOOR: f64 = 1.0e-9;
const MAX_EXPONENTIAL_FLOOR: f64 = 1.0;
const DEFAULT_EXPONENTIAL_FLOOR: f64 = 1.0e-4;
const DENORMAL_FLUSH_THRESHOLD: f64 = 1.0e-30;
const ONE_POLE_SETTLE_MULTIPLIER: f64 = 6.907755278982137;
const DEFAULT_CONVERGENCE_HOLD_SAMPLES: u32 = 1;
const MAX_CONVERGENCE_HOLD_SAMPLES: u32 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginInstanceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParameterId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParameterKey {
    pub plugin_id: PluginInstanceId,
    pub param_id: ParameterId,
}

impl ParameterKey {
    pub fn new(plugin_id: u64, param_id: u32) -> Self {
        Self {
            plugin_id: PluginInstanceId(plugin_id),
            param_id: ParameterId(param_id),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RampSlotIndex(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RampSlotHandle {
    pub index: RampSlotIndex,
    pub generation: u64,
}

impl RampSlotHandle {
    pub fn new(index: u32, generation: u64) -> Self {
        Self {
            index: RampSlotIndex(index),
            generation,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmootherKind {
    Linear,
    Exponential,
    OnePoleLowPass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DuplicateOffsetPolicy {
    LastWins,
    FirstWins,
    RejectDuplicate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PoolExhaustionPolicy {
    RejectNew,
    SnapNewImmediately,
    EvictNearestConverged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConvergenceVerdict {
    Ramping,
    HoldingThreshold,
    Converged,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SmoothingPoolError {
    InvalidConfig {
        reason: String,
    },
    NonFiniteParameterValue {
        key: ParameterKey,
        value: f64,
    },
    SampleOffsetOutOfBounds {
        key: ParameterKey,
        sample_offset: u32,
        block_frames: usize,
    },
    DuplicateSampleOffset {
        key: ParameterKey,
        sample_offset: u32,
    },
    BlockEventQueueOverflow {
        received: usize,
        max_events: usize,
    },
    OutputBufferTooSmall {
        buffer_len: usize,
        required_frames: usize,
    },
    PoolCapacityExhausted {
        key: ParameterKey,
        capacity: usize,
    },
    InvalidSlotHandle {
        handle: RampSlotHandle,
    },
    RegistrationError {
        key: ParameterKey,
        already_registered: bool,
    },
}

impl fmt::Display for SmoothingPoolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { reason } => write!(f, "平滑斜坡池配置无效：{}", reason),
            Self::NonFiniteParameterValue { key, value } => write!(
                f,
                "插件 {} 参数 {} 的目标值非有限浮点数：{}",
                key.plugin_id.0, key.param_id.0, value
            ),
            Self::SampleOffsetOutOfBounds {
                key,
                sample_offset,
                block_frames,
            } => write!(
                f,
                "插件 {} 参数 {} 的块内采样偏移 {} 越界，当前块帧数为 {}",
                key.plugin_id.0, key.param_id.0, sample_offset, block_frames
            ),
            Self::DuplicateSampleOffset { key, sample_offset } => write!(
                f,
                "插件 {} 参数 {} 在块内采样偏移 {} 处出现重复事件",
                key.plugin_id.0, key.param_id.0, sample_offset
            ),
            Self::BlockEventQueueOverflow {
                received,
                max_events,
            } => {
                write!(
                    f,
                    "单音频块参数事件数量 {} 超过预分配上限 {}",
                    received, max_events
                )
            }
            Self::OutputBufferTooSmall {
                buffer_len,
                required_frames,
            } => write!(
                f,
                "输出采样缓冲区长度不足：当前长度为 {}，至少需要 {} 帧",
                buffer_len, required_frames
            ),
            Self::PoolCapacityExhausted { key, capacity } => write!(
                f,
                "斜坡对象池已满（容量 {}），无法为插件 {} 参数 {} 分配新斜坡槽位",
                capacity, key.plugin_id.0, key.param_id.0
            ),
            Self::InvalidSlotHandle { handle } => write!(
                f,
                "斜坡槽位句柄无效或已过期：槽位索引 {}，代际号 {}",
                handle.index.0, handle.generation
            ),
            Self::RegistrationError {
                key,
                already_registered: true,
            } => {
                write!(
                    f,
                    "插件 {} 参数 {} 已注册，禁止重复注册",
                    key.plugin_id.0, key.param_id.0
                )
            }
            Self::RegistrationError {
                key,
                already_registered: false,
            } => {
                write!(
                    f,
                    "插件 {} 参数 {} 尚未在平滑规范池中注册",
                    key.plugin_id.0, key.param_id.0
                )
            }
        }
    }
}

impl std::error::Error for SmoothingPoolError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmootherProfile {
    pub kind: SmootherKind,
    pub smoothing_time_ms: f64,
    pub convergence_epsilon: f64,
    pub convergence_hold_samples: u32,
    pub exp_floor: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub snap_on_zero_ms: bool,
}

impl Default for SmootherProfile {
    fn default() -> Self {
        Self {
            kind: SmootherKind::OnePoleLowPass,
            smoothing_time_ms: DEFAULT_SMOOTHING_TIME_MS,
            convergence_epsilon: DEFAULT_CONVERGENCE_EPSILON,
            convergence_hold_samples: DEFAULT_CONVERGENCE_HOLD_SAMPLES,
            exp_floor: DEFAULT_EXPONENTIAL_FLOOR,
            min_value: 0.0,
            max_value: 1.0,
            snap_on_zero_ms: true,
        }
    }
}

impl SmootherProfile {
    pub fn linear(smoothing_time_ms: f64, min_value: f64, max_value: f64) -> Self {
        Self {
            kind: SmootherKind::Linear,
            smoothing_time_ms,
            min_value,
            max_value,
            ..Self::default()
        }
    }

    pub fn exponential(
        smoothing_time_ms: f64,
        min_value: f64,
        max_value: f64,
        exp_floor: f64,
    ) -> Self {
        Self {
            kind: SmootherKind::Exponential,
            smoothing_time_ms,
            exp_floor,
            min_value,
            max_value,
            ..Self::default()
        }
    }

    pub fn one_pole_low_pass(smoothing_time_ms: f64, min_value: f64, max_value: f64) -> Self {
        Self {
            smoothing_time_ms,
            min_value,
            max_value,
            ..Self::default()
        }
    }

    pub fn validate(&self) -> Result<(), SmoothingPoolError> {
        check_f64_range(
            "平滑时间(ms)",
            self.smoothing_time_ms,
            0.0,
            MAX_SMOOTHING_TIME_MS,
        )?;
        check_f64_range(
            "收敛阈值",
            self.convergence_epsilon,
            MIN_CONVERGENCE_EPSILON,
            MAX_CONVERGENCE_EPSILON,
        )?;
        check_usize_range(
            "收敛保持采样数",
            self.convergence_hold_samples as usize,
            1,
            MAX_CONVERGENCE_HOLD_SAMPLES as usize,
        )?;
        check_f64_range(
            "指数平滑防零底噪偏置",
            self.exp_floor,
            MIN_EXPONENTIAL_FLOOR,
            MAX_EXPONENTIAL_FLOOR,
        )?;
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.min_value > self.max_value
        {
            return Err(SmoothingPoolError::InvalidConfig {
                reason: format!(
                    "参数范围 [{}..={}] 无效或包含非有限值",
                    self.min_value, self.max_value
                ),
            });
        }
        Ok(())
    }

    pub fn clamp_value(&self, value: f64) -> f64 {
        value.clamp(self.min_value, self.max_value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RampPoolConfig {
    pub capacity: usize,
    pub sample_rate_hz: f64,
    pub max_block_frames: usize,
    pub max_events_per_block: usize,
    pub duplicate_offset_policy: DuplicateOffsetPolicy,
    pub exhaustion_policy: PoolExhaustionPolicy,
    pub strict_registration: bool,
    pub default_profile: SmootherProfile,
}

impl Default for RampPoolConfig {
    fn default() -> Self {
        Self {
            capacity: DEFAULT_POOL_CAPACITY,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            max_block_frames: DEFAULT_BLOCK_FRAMES,
            max_events_per_block: DEFAULT_MAX_EVENTS_PER_BLOCK,
            duplicate_offset_policy: DuplicateOffsetPolicy::LastWins,
            exhaustion_policy: PoolExhaustionPolicy::EvictNearestConverged,
            strict_registration: false,
            default_profile: SmootherProfile::default(),
        }
    }
}

impl RampPoolConfig {
    pub fn validate(&self) -> Result<(), SmoothingPoolError> {
        check_usize_range("容量", self.capacity, 1, MAX_POOL_CAPACITY)?;
        check_f64_range(
            "采样率(Hz)",
            self.sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
        )?;
        check_usize_range(
            "最大块帧数",
            self.max_block_frames,
            MIN_BLOCK_FRAMES,
            MAX_BLOCK_FRAMES,
        )?;
        check_usize_range(
            "单块最大事件数",
            self.max_events_per_block,
            1,
            MAX_EVENTS_PER_BLOCK,
        )?;
        self.default_profile.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterChangeEvent {
    pub key: ParameterKey,
    pub sample_offset: u32,
    pub target_value: f64,
    pub override_smoothing_ms: Option<f64>,
    pub override_kind: Option<SmootherKind>,
    pub immediate_jump: bool,
}

impl ParameterChangeEvent {
    pub fn new(key: ParameterKey, sample_offset: u32, target_value: f64) -> Self {
        Self {
            key,
            sample_offset,
            target_value,
            override_smoothing_ms: None,
            override_kind: None,
            immediate_jump: false,
        }
    }

    pub fn immediate(key: ParameterKey, sample_offset: u32, target_value: f64) -> Self {
        Self {
            override_smoothing_ms: Some(0.0),
            immediate_jump: true,
            ..Self::new(key, sample_offset, target_value)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockSegment {
    pub start_frame: usize,
    pub end_frame: usize,
    pub trigger_event_index: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterSnapshot {
    pub key: ParameterKey,
    pub current_value: f64,
    pub target_value: f64,
    pub is_ramping: bool,
    pub handle: Option<RampSlotHandle>,
    pub remaining_samples: u32,
    pub active_kind: SmootherKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RampPoolMetrics {
    pub total_allocations: u64,
    pub total_reclamations: u64,
    pub peak_active_slots: usize,
    pub active_slots: usize,
    pub free_slots: usize,
    pub retargets_in_place: u64,
    pub fallback_immediate_snaps: u64,
    pub evictions: u64,
    pub sample_rate_recalibrations: u64,
    pub blocks_processed: u64,
    pub segments_processed: u64,
    pub denormals_flushed: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockProcessSummary {
    pub key: ParameterKey,
    pub block_frames: usize,
    pub events_applied: usize,
    pub segments_rendered: usize,
    pub converged_in_block: bool,
    pub final_value: f64,
    pub active_after_block: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchBlockReport {
    pub block_frames: usize,
    pub parameters_touched: usize,
    pub total_events_applied: usize,
    pub total_segments_rendered: usize,
    pub slots_allocated_in_block: usize,
    pub slots_reclaimed_in_block: usize,
    pub active_slots_after_block: usize,
    pub per_parameter: BTreeMap<ParameterKey, BlockProcessSummary>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SampleRateRecalibrationReport {
    pub old_sample_rate_hz: f64,
    pub new_sample_rate_hz: f64,
    pub active_ramps_recalibrated: usize,
    pub converged_during_recalibration: usize,
    pub max_remaining_time_drift_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoolInvariantAudit {
    pub capacity: usize,
    pub active_slots: usize,
    pub free_slots: usize,
    pub indexed_keys: usize,
    pub is_consistent: bool,
}

#[derive(Debug, Clone, Copy)]
struct RampSlot {
    active: bool,
    generation: u64,
    key: ParameterKey,
    profile: SmootherProfile,
    current_value: f64,
    target_value: f64,
    remaining_samples: u32,
    linear_step: f64,
    exp_multiplier: f64,
    exp_bias: f64,
    one_pole_coeff: f64,
    converged_hold_counter: u32,
}

impl Default for RampSlot {
    fn default() -> Self {
        Self {
            active: false,
            generation: 1,
            key: ParameterKey::new(0, 0),
            profile: SmootherProfile::default(),
            current_value: 0.0,
            target_value: 0.0,
            remaining_samples: 0,
            linear_step: 0.0,
            exp_multiplier: 1.0,
            exp_bias: 0.0,
            one_pole_coeff: 0.0,
            converged_hold_counter: 0,
        }
    }
}

impl RampSlot {
    fn arm_ramp(
        &mut self,
        key: ParameterKey,
        profile: SmootherProfile,
        start: f64,
        target: f64,
        sr: f64,
    ) {
        self.active = true;
        self.key = key;
        self.profile = profile;
        self.current_value = start;
        self.target_value = target;
        self.converged_hold_counter = 0;
        self.remaining_samples = compute_ramp_samples(profile.smoothing_time_ms, sr);
        self.recompute_coefficients(sr);
    }

    fn recompute_coefficients(&mut self, sample_rate_hz: f64) {
        let steps = self.remaining_samples.max(1) as f64;
        self.linear_step = 0.0;
        self.exp_multiplier = 1.0;
        self.exp_bias = 0.0;
        self.one_pole_coeff = 0.0;
        match self.profile.kind {
            SmootherKind::Linear => {
                self.linear_step = (self.target_value - self.current_value) / steps
            }
            SmootherKind::Exponential => {
                let min_ep = self.current_value.min(self.target_value);
                let bias = if min_ep <= self.profile.exp_floor {
                    self.profile.exp_floor - min_ep + self.profile.exp_floor
                } else {
                    0.0
                };
                let s0 = self.current_value + bias;
                let s1 = self.target_value + bias;
                let ratio = if s0 > 0.0 && s1 > 0.0 {
                    (s1 / s0).powf(1.0 / steps)
                } else {
                    1.0
                };
                self.exp_bias = bias;
                if ratio.is_finite() && ratio > 0.0 {
                    self.exp_multiplier = ratio;
                }
            }
            SmootherKind::OnePoleLowPass => {
                self.one_pole_coeff =
                    compute_one_pole_coeff(self.profile.smoothing_time_ms, sample_rate_hz);
            }
        }
    }

    fn step_one_sample(&mut self, denormals_flushed: &mut u64) -> (f64, ConvergenceVerdict) {
        match self.profile.kind {
            SmootherKind::Linear | SmootherKind::Exponential if self.remaining_samples <= 1 => {
                self.remaining_samples = 0;
                self.current_value = self.target_value;
                return (self.current_value, ConvergenceVerdict::Converged);
            }
            SmootherKind::Linear => {
                self.remaining_samples -= 1;
                self.current_value =
                    flush_denormal(self.current_value + self.linear_step, denormals_flushed);
            }
            SmootherKind::Exponential => {
                self.remaining_samples -= 1;
                let shifted = (self.current_value + self.exp_bias) * self.exp_multiplier;
                self.current_value = flush_denormal(shifted - self.exp_bias, denormals_flushed);
            }
            SmootherKind::OnePoleLowPass => {
                let decayed = flush_denormal(
                    (self.current_value - self.target_value) * self.one_pole_coeff,
                    denormals_flushed,
                );
                self.current_value = flush_denormal(self.target_value + decayed, denormals_flushed);
                self.remaining_samples = self.remaining_samples.saturating_sub(1);
            }
        }
        if (self.current_value - self.target_value).abs() <= self.profile.convergence_epsilon {
            self.converged_hold_counter = self.converged_hold_counter.saturating_add(1);
            if self.converged_hold_counter >= self.profile.convergence_hold_samples {
                self.current_value = self.target_value;
                self.remaining_samples = 0;
                return (self.current_value, ConvergenceVerdict::Converged);
            }
            return (self.current_value, ConvergenceVerdict::HoldingThreshold);
        }
        self.converged_hold_counter = 0;
        (self.current_value, ConvergenceVerdict::Ramping)
    }
}

#[derive(Debug, Clone)]
pub struct ParameterSmoothingRampPool {
    config: RampPoolConfig,
    sample_rate_hz: f64,
    slots: Vec<RampSlot>,
    free_list: Vec<u32>,
    key_to_slot: BTreeMap<ParameterKey, u32>,
    registry: BTreeMap<ParameterKey, (SmootherProfile, f64)>,
    scratch_events: Vec<(usize, ParameterChangeEvent)>,
    scratch_filtered: Vec<ParameterChangeEvent>,
    scratch_segments: Vec<BlockSegment>,
    metrics: RampPoolMetrics,
}

impl ParameterSmoothingRampPool {
    pub fn new(config: RampPoolConfig) -> Result<Self, SmoothingPoolError> {
        config.validate()?;
        Ok(Self {
            sample_rate_hz: config.sample_rate_hz,
            metrics: RampPoolMetrics {
                free_slots: config.capacity,
                ..RampPoolMetrics::default()
            },
            slots: vec![RampSlot::default(); config.capacity],
            free_list: (0..config.capacity).rev().map(|i| i as u32).collect(),
            key_to_slot: BTreeMap::new(),
            registry: BTreeMap::new(),
            scratch_events: Vec::with_capacity(config.max_events_per_block),
            scratch_filtered: Vec::with_capacity(config.max_events_per_block),
            scratch_segments: Vec::with_capacity(config.max_events_per_block + 1),
            config,
        })
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn active_count(&self) -> usize {
        self.key_to_slot.len()
    }

    pub fn free_count(&self) -> usize {
        self.free_list.len()
    }

    pub fn metrics(&self) -> RampPoolMetrics {
        self.metrics
    }

    pub fn register_parameter(
        &mut self,
        key: ParameterKey,
        initial_value: f64,
        profile: SmootherProfile,
    ) -> Result<(), SmoothingPoolError> {
        profile.validate()?;
        if !initial_value.is_finite() {
            return Err(SmoothingPoolError::NonFiniteParameterValue {
                key,
                value: initial_value,
            });
        }
        if self.registry.contains_key(&key) {
            return Err(SmoothingPoolError::RegistrationError {
                key,
                already_registered: true,
            });
        }
        self.registry
            .insert(key, (profile, profile.clamp_value(initial_value)));
        Ok(())
    }

    pub fn reset_parameter_immediate(
        &mut self,
        key: ParameterKey,
        value: f64,
    ) -> Result<f64, SmoothingPoolError> {
        if !value.is_finite() {
            return Err(SmoothingPoolError::NonFiniteParameterValue { key, value });
        }
        let clamped = self
            .resolve_or_register_profile(key, value)?
            .clamp_value(value);
        self.snap_and_release(key, clamped);
        Ok(clamped)
    }

    pub fn parameter_snapshot(
        &self,
        key: ParameterKey,
    ) -> Result<ParameterSnapshot, SmoothingPoolError> {
        let reg = self
            .registry
            .get(&key)
            .ok_or(SmoothingPoolError::RegistrationError {
                key,
                already_registered: false,
            })?;
        Ok(match self.key_to_slot.get(&key) {
            Some(&slot_idx) => {
                let slot = &self.slots[slot_idx as usize];
                ParameterSnapshot {
                    key,
                    current_value: slot.current_value,
                    target_value: slot.target_value,
                    is_ramping: true,
                    handle: Some(RampSlotHandle::new(slot_idx, slot.generation)),
                    remaining_samples: slot.remaining_samples,
                    active_kind: slot.profile.kind,
                }
            }
            None => ParameterSnapshot {
                key,
                current_value: reg.1,
                target_value: reg.1,
                is_ramping: false,
                handle: None,
                remaining_samples: 0,
                active_kind: reg.0.kind,
            },
        })
    }

    pub fn inspect_handle(
        &self,
        handle: RampSlotHandle,
    ) -> Result<ParameterSnapshot, SmoothingPoolError> {
        let slot = self
            .slots
            .get(handle.index.0 as usize)
            .ok_or(SmoothingPoolError::InvalidSlotHandle { handle })?;
        if !slot.active || slot.generation != handle.generation {
            return Err(SmoothingPoolError::InvalidSlotHandle { handle });
        }
        Ok(ParameterSnapshot {
            key: slot.key,
            current_value: slot.current_value,
            target_value: slot.target_value,
            is_ramping: true,
            handle: Some(handle),
            remaining_samples: slot.remaining_samples,
            active_kind: slot.profile.kind,
        })
    }

    pub fn submit_immediate_target(
        &mut self,
        event: ParameterChangeEvent,
    ) -> Result<Option<RampSlotHandle>, SmoothingPoolError> {
        if !event.target_value.is_finite() {
            return Err(SmoothingPoolError::NonFiniteParameterValue {
                key: event.key,
                value: event.target_value,
            });
        }
        if let Some(ms) = event.override_smoothing_ms {
            check_f64_range("平滑时间(ms)", ms, 0.0, MAX_SMOOTHING_TIME_MS)?;
        }
        self.apply_event_at_breakpoint(event)
    }

    pub fn process_block_for_parameter(
        &mut self,
        key: ParameterKey,
        block_frames: usize,
        events: &[ParameterChangeEvent],
        output: &mut [f64],
    ) -> Result<BlockProcessSummary, SmoothingPoolError> {
        self.process_block_internal(key, block_frames, events, Some(output))
    }

    pub fn process_block_batch(
        &mut self,
        block_frames: usize,
        events: &[ParameterChangeEvent],
        outputs: &mut BTreeMap<ParameterKey, Vec<f64>>,
    ) -> Result<BatchBlockReport, SmoothingPoolError> {
        check_usize_range(
            "当前块帧数",
            block_frames,
            MIN_BLOCK_FRAMES,
            self.config.max_block_frames,
        )?;
        if events.len() > self.config.max_events_per_block {
            return Err(SmoothingPoolError::BlockEventQueueOverflow {
                received: events.len(),
                max_events: self.config.max_events_per_block,
            });
        }
        let mut touched = BTreeSet::new();
        for &ev in events {
            validate_event_basics(ev, block_frames)?;
            if self.config.strict_registration && !self.registry.contains_key(&ev.key) {
                return Err(SmoothingPoolError::RegistrationError {
                    key: ev.key,
                    already_registered: false,
                });
            }
            touched.insert(ev.key);
        }
        touched.extend(self.key_to_slot.keys().copied());
        touched.extend(
            outputs
                .keys()
                .copied()
                .filter(|k| self.registry.contains_key(k) || !self.config.strict_registration),
        );

        let alloc_before = self.metrics.total_allocations;
        let reclaim_before = self.metrics.total_reclamations;
        let mut per_parameter = BTreeMap::new();
        let mut total_events_applied = 0usize;
        let mut total_segments_rendered = 0usize;

        for key in touched {
            let summary = match outputs.get_mut(&key) {
                Some(buf) => {
                    self.process_block_internal(key, block_frames, events, Some(&mut buf[..]))?
                }
                None => self.process_block_internal(key, block_frames, events, None)?,
            };
            total_events_applied += summary.events_applied;
            total_segments_rendered += summary.segments_rendered;
            per_parameter.insert(key, summary);
        }

        Ok(BatchBlockReport {
            block_frames,
            parameters_touched: per_parameter.len(),
            total_events_applied,
            total_segments_rendered,
            slots_allocated_in_block: (self.metrics.total_allocations - alloc_before) as usize,
            slots_reclaimed_in_block: (self.metrics.total_reclamations - reclaim_before) as usize,
            active_slots_after_block: self.key_to_slot.len(),
            per_parameter,
        })
    }

    pub fn recalibrate_sample_rate(
        &mut self,
        new_sample_rate_hz: f64,
    ) -> Result<SampleRateRecalibrationReport, SmoothingPoolError> {
        check_f64_range(
            "采样率(Hz)",
            new_sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
        )?;
        let old_sample_rate_hz = self.sample_rate_hz;
        self.sample_rate_hz = new_sample_rate_hz;
        self.metrics.sample_rate_recalibrations =
            self.metrics.sample_rate_recalibrations.saturating_add(1);

        let mut active_ramps_recalibrated = 0usize;
        let mut max_remaining_time_drift_ms = 0.0f64;
        let mut to_reclaim = Vec::new();

        for (&key, &slot_idx) in &self.key_to_slot {
            let slot = &mut self.slots[slot_idx as usize];
            if !slot.active {
                continue;
            }
            let old_rem_sec = slot.remaining_samples as f64 / old_sample_rate_hz;
            let scaled_rem = (old_rem_sec * new_sample_rate_hz).round();
            if (slot.current_value - slot.target_value).abs() <= slot.profile.convergence_epsilon
                || (scaled_rem <= 0.0 && slot.profile.kind != SmootherKind::OnePoleLowPass)
            {
                slot.current_value = slot.target_value;
                slot.remaining_samples = 0;
                to_reclaim.push((key, slot.target_value));
                continue;
            }
            let new_remaining = (scaled_rem.max(1.0)) as u32;
            let drift_ms =
                ((new_remaining as f64 / new_sample_rate_hz) - old_rem_sec).abs() * 1_000.0;
            max_remaining_time_drift_ms = max_remaining_time_drift_ms.max(drift_ms);
            slot.remaining_samples = new_remaining;
            slot.recompute_coefficients(new_sample_rate_hz);
            active_ramps_recalibrated += 1;
        }

        let converged_during_recalibration = to_reclaim.len();
        for (key, settled) in to_reclaim {
            self.snap_and_release(key, settled);
        }

        Ok(SampleRateRecalibrationReport {
            old_sample_rate_hz,
            new_sample_rate_hz,
            active_ramps_recalibrated,
            converged_during_recalibration,
            max_remaining_time_drift_ms,
        })
    }

    pub fn audit_invariants(&self) -> PoolInvariantAudit {
        let capacity = self.config.capacity;
        let active_slots = self.slots.iter().filter(|slot| slot.active).count();
        let free_slots = self.free_list.len();
        let indexed_keys = self.key_to_slot.len();
        let mut free_set = BTreeSet::new();
        let free_ok = self.free_list.iter().all(|&idx| {
            (idx as usize) < capacity && free_set.insert(idx) && !self.slots[idx as usize].active
        });
        let map_ok = self.key_to_slot.iter().all(|(&key, &idx)| {
            self.slots.get(idx as usize).map_or(false, |slot| {
                slot.active
                    && slot.key == key
                    && slot.current_value.is_finite()
                    && slot.target_value.is_finite()
            })
        });
        PoolInvariantAudit {
            capacity,
            active_slots,
            free_slots,
            indexed_keys,
            is_consistent: active_slots + free_slots == capacity
                && active_slots == indexed_keys
                && free_ok
                && map_ok
                && self.metrics.active_slots == active_slots
                && self.metrics.free_slots == free_slots
                && self.metrics.peak_active_slots <= capacity,
        }
    }

    fn process_block_internal(
        &mut self,
        key: ParameterKey,
        block_frames: usize,
        events: &[ParameterChangeEvent],
        mut output: Option<&mut [f64]>,
    ) -> Result<BlockProcessSummary, SmoothingPoolError> {
        check_usize_range(
            "当前块帧数",
            block_frames,
            MIN_BLOCK_FRAMES,
            self.config.max_block_frames,
        )?;
        if let Some(buf) = output.as_deref() {
            if buf.len() < block_frames {
                return Err(SmoothingPoolError::OutputBufferTooSmall {
                    buffer_len: buf.len(),
                    required_frames: block_frames,
                });
            }
        }
        if events.len() > self.config.max_events_per_block {
            return Err(SmoothingPoolError::BlockEventQueueOverflow {
                received: events.len(),
                max_events: self.config.max_events_per_block,
            });
        }
        if self.config.strict_registration && !self.registry.contains_key(&key) {
            return Err(SmoothingPoolError::RegistrationError {
                key,
                already_registered: false,
            });
        }

        self.metrics.blocks_processed = self.metrics.blocks_processed.saturating_add(1);
        self.prepare_parameter_events(key, block_frames, events)?;
        self.build_scratch_segments(block_frames);

        let segment_count = self.scratch_segments.len();
        let events_applied = self.scratch_filtered.len();
        let mut converged_in_block = false;
        let mut final_value = self.registry.get(&key).map_or(0.0, |r| r.1);

        for seg_idx in 0..segment_count {
            let segment = self.scratch_segments[seg_idx];
            if let Some(ev_idx) = segment.trigger_event_index {
                let event = self.scratch_filtered[ev_idx];
                self.apply_event_at_breakpoint(event)?;
            }
            let (last_val, converged) = self.render_segment(
                key,
                segment.start_frame,
                segment.end_frame,
                output.as_deref_mut(),
            );
            final_value = last_val;
            converged_in_block |= converged;
            self.metrics.segments_processed = self.metrics.segments_processed.saturating_add(1);
        }

        Ok(BlockProcessSummary {
            key,
            block_frames,
            events_applied,
            segments_rendered: segment_count,
            converged_in_block,
            final_value,
            active_after_block: self.key_to_slot.contains_key(&key),
        })
    }

    fn prepare_parameter_events(
        &mut self,
        key: ParameterKey,
        block_frames: usize,
        events: &[ParameterChangeEvent],
    ) -> Result<(), SmoothingPoolError> {
        self.scratch_events.clear();
        for (idx, &ev) in events.iter().enumerate() {
            if ev.key != key {
                continue;
            }
            validate_event_basics(ev, block_frames)?;
            self.scratch_events.push((idx, ev));
        }
        self.scratch_events.sort_by(|a, b| {
            a.1.sample_offset
                .cmp(&b.1.sample_offset)
                .then_with(|| a.0.cmp(&b.0))
        });

        self.scratch_filtered.clear();
        for idx in 0..self.scratch_events.len() {
            let candidate = self.scratch_events[idx].1;
            if let Some(last) = self.scratch_filtered.last_mut() {
                if last.sample_offset == candidate.sample_offset {
                    match self.config.duplicate_offset_policy {
                        DuplicateOffsetPolicy::LastWins => *last = candidate,
                        DuplicateOffsetPolicy::FirstWins => {}
                        DuplicateOffsetPolicy::RejectDuplicate => {
                            return Err(SmoothingPoolError::DuplicateSampleOffset {
                                key,
                                sample_offset: candidate.sample_offset,
                            });
                        }
                    }
                    continue;
                }
            }
            self.scratch_filtered.push(candidate);
        }
        Ok(())
    }

    fn build_scratch_segments(&mut self, block_frames: usize) {
        self.scratch_segments.clear();
        let total = self.scratch_filtered.len();
        if total == 0 {
            self.scratch_segments.push(BlockSegment {
                start_frame: 0,
                end_frame: block_frames,
                trigger_event_index: None,
            });
            return;
        }
        let first = self.scratch_filtered[0].sample_offset as usize;
        if first > 0 {
            self.scratch_segments.push(BlockSegment {
                start_frame: 0,
                end_frame: first,
                trigger_event_index: None,
            });
        }
        for idx in 0..total {
            let start_frame = self.scratch_filtered[idx].sample_offset as usize;
            let end_frame = self
                .scratch_filtered
                .get(idx + 1)
                .map_or(block_frames, |e| e.sample_offset as usize);
            if end_frame > start_frame {
                self.scratch_segments.push(BlockSegment {
                    start_frame,
                    end_frame,
                    trigger_event_index: Some(idx),
                });
            }
        }
    }

    fn apply_event_at_breakpoint(
        &mut self,
        event: ParameterChangeEvent,
    ) -> Result<Option<RampSlotHandle>, SmoothingPoolError> {
        let profile = self.resolve_or_register_profile(event.key, event.target_value)?;
        let clamped_target = profile.clamp_value(event.target_value);
        let effective_kind = event.override_kind.map_or(profile.kind, |k| k);
        let effective_ms = if event.immediate_jump {
            0.0
        } else {
            event
                .override_smoothing_ms
                .map_or(profile.smoothing_time_ms, |m| m)
        };

        if event.immediate_jump || (effective_ms <= 0.0 && profile.snap_on_zero_ms) {
            self.snap_and_release(event.key, clamped_target);
            return Ok(None);
        }

        if let Some(&slot_idx) = self.key_to_slot.get(&event.key) {
            let current_val = self.slots[slot_idx as usize].current_value;
            if (current_val - clamped_target).abs()
                <= self.slots[slot_idx as usize].profile.convergence_epsilon
            {
                self.snap_and_release(event.key, clamped_target);
                return Ok(None);
            }
            let eff = SmootherProfile {
                kind: effective_kind,
                smoothing_time_ms: effective_ms,
                ..profile
            };
            let slot = &mut self.slots[slot_idx as usize];
            slot.arm_ramp(
                event.key,
                eff,
                current_val,
                clamped_target,
                self.sample_rate_hz,
            );
            self.metrics.retargets_in_place = self.metrics.retargets_in_place.saturating_add(1);
            return Ok(Some(RampSlotHandle::new(slot_idx, slot.generation)));
        }

        let current_settled = self.registry.get(&event.key).map_or(0.0, |r| r.1);
        if (current_settled - clamped_target).abs() <= profile.convergence_epsilon {
            if let Some(reg) = self.registry.get_mut(&event.key) {
                reg.1 = clamped_target;
            }
            return Ok(None);
        }

        let Some(slot_idx) = self.allocate_slot_index(event.key)? else {
            if let Some(reg) = self.registry.get_mut(&event.key) {
                reg.1 = clamped_target;
            }
            self.metrics.fallback_immediate_snaps =
                self.metrics.fallback_immediate_snaps.saturating_add(1);
            return Ok(None);
        };

        let eff = SmootherProfile {
            kind: effective_kind,
            smoothing_time_ms: effective_ms,
            ..profile
        };
        let slot = &mut self.slots[slot_idx as usize];
        slot.arm_ramp(
            event.key,
            eff,
            current_settled,
            clamped_target,
            self.sample_rate_hz,
        );
        let generation = slot.generation;
        self.key_to_slot.insert(event.key, slot_idx);
        self.metrics.active_slots = self.key_to_slot.len();
        self.metrics.free_slots = self.free_list.len();
        self.metrics.peak_active_slots = self
            .metrics
            .peak_active_slots
            .max(self.metrics.active_slots);
        Ok(Some(RampSlotHandle::new(slot_idx, generation)))
    }

    fn snap_and_release(&mut self, key: ParameterKey, value: f64) {
        if let Some(slot_idx) = self.key_to_slot.remove(&key) {
            self.reclaim_slot_by_index(slot_idx);
        }
        if let Some(reg) = self.registry.get_mut(&key) {
            reg.1 = value;
        }
    }

    fn render_segment(
        &mut self,
        key: ParameterKey,
        start_frame: usize,
        end_frame: usize,
        mut output: Option<&mut [f64]>,
    ) -> (f64, bool) {
        let Some(&slot_idx) = self.key_to_slot.get(&key) else {
            let settled = self.registry.get(&key).map_or(0.0, |r| r.1);
            if let Some(buf) = output {
                buf[start_frame..end_frame].fill(settled);
            }
            return (settled, false);
        };

        let mut converged_at = None;
        let mut settled_target = 0.0;
        let mut last_value = 0.0;
        let mut denormals = 0u64;

        {
            let slot = &mut self.slots[slot_idx as usize];
            for frame in start_frame..end_frame {
                let (value, verdict) = slot.step_one_sample(&mut denormals);
                last_value = value;
                if let Some(buf) = output.as_deref_mut() {
                    buf[frame] = value;
                }
                if verdict == ConvergenceVerdict::Converged {
                    settled_target = slot.target_value;
                    last_value = settled_target;
                    converged_at = Some(frame + 1);
                    break;
                }
            }
        }

        self.metrics.denormals_flushed = self.metrics.denormals_flushed.saturating_add(denormals);
        if let Some(fill_start) = converged_at {
            if let Some(buf) = output {
                buf[fill_start..end_frame].fill(settled_target);
            }
            self.snap_and_release(key, settled_target);
            return (settled_target, true);
        }
        (last_value, false)
    }

    fn resolve_or_register_profile(
        &mut self,
        key: ParameterKey,
        fallback_initial: f64,
    ) -> Result<SmootherProfile, SmoothingPoolError> {
        if let Some(reg) = self.registry.get(&key) {
            return Ok(reg.0);
        }
        if self.config.strict_registration {
            return Err(SmoothingPoolError::RegistrationError {
                key,
                already_registered: false,
            });
        }
        let profile = self.config.default_profile;
        self.registry
            .insert(key, (profile, profile.clamp_value(fallback_initial)));
        Ok(profile)
    }

    fn allocate_slot_index(
        &mut self,
        requesting_key: ParameterKey,
    ) -> Result<Option<u32>, SmoothingPoolError> {
        if let Some(idx) = self.free_list.pop() {
            self.metrics.total_allocations = self.metrics.total_allocations.saturating_add(1);
            return Ok(Some(idx));
        }
        match self.config.exhaustion_policy {
            PoolExhaustionPolicy::RejectNew => Err(SmoothingPoolError::PoolCapacityExhausted {
                key: requesting_key,
                capacity: self.config.capacity,
            }),
            PoolExhaustionPolicy::SnapNewImmediately => Ok(None),
            PoolExhaustionPolicy::EvictNearestConverged => {
                if let Some((victim_key, victim_idx, victim_target)) =
                    self.find_nearest_converged_slot()
                {
                    if let Some(reg) = self.registry.get_mut(&victim_key) {
                        reg.1 = victim_target;
                    }
                    self.key_to_slot.remove(&victim_key);
                    self.reclaim_slot_by_index(victim_idx);
                    self.metrics.evictions = self.metrics.evictions.saturating_add(1);
                    if let Some(reused) = self.free_list.pop() {
                        self.metrics.total_allocations =
                            self.metrics.total_allocations.saturating_add(1);
                        return Ok(Some(reused));
                    }
                }
                Err(SmoothingPoolError::PoolCapacityExhausted {
                    key: requesting_key,
                    capacity: self.config.capacity,
                })
            }
        }
    }

    fn find_nearest_converged_slot(&self) -> Option<(ParameterKey, u32, f64)> {
        self.slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.active)
            .min_by(|(i1, s1), (i2, s2)| {
                (s1.current_value - s1.target_value)
                    .abs()
                    .total_cmp(&(s2.current_value - s2.target_value).abs())
                    .then_with(|| i1.cmp(i2))
            })
            .map(|(idx, s)| (s.key, idx as u32, s.target_value))
    }

    fn reclaim_slot_by_index(&mut self, slot_idx: u32) {
        let slot = &mut self.slots[slot_idx as usize];
        if slot.active {
            slot.active = false;
            slot.generation = slot.generation.saturating_add(1);
            slot.remaining_samples = 0;
            slot.converged_hold_counter = 0;
            self.free_list.push(slot_idx);
            self.metrics.total_reclamations = self.metrics.total_reclamations.saturating_add(1);
            self.metrics.active_slots = self.key_to_slot.len();
            self.metrics.free_slots = self.free_list.len();
            self.metrics.peak_active_slots = self
                .metrics
                .peak_active_slots
                .max(self.metrics.active_slots);
        }
    }
}

pub fn compute_ramp_samples(smoothing_time_ms: f64, sample_rate_hz: f64) -> u32 {
    if !smoothing_time_ms.is_finite()
        || !sample_rate_hz.is_finite()
        || smoothing_time_ms <= 0.0
        || sample_rate_hz <= 0.0
    {
        return 0;
    }
    (smoothing_time_ms * 0.001 * sample_rate_hz)
        .round()
        .clamp(1.0, u32::MAX as f64) as u32
}

pub fn compute_one_pole_coeff(smoothing_time_ms: f64, sample_rate_hz: f64) -> f64 {
    if !smoothing_time_ms.is_finite()
        || !sample_rate_hz.is_finite()
        || smoothing_time_ms <= 0.0
        || sample_rate_hz <= 0.0
    {
        return 0.0;
    }
    let tau_samples = smoothing_time_ms * 0.001 * sample_rate_hz;
    if tau_samples <= 0.0 {
        0.0
    } else {
        (-ONE_POLE_SETTLE_MULTIPLIER / tau_samples).exp()
    }
}

pub fn estimate_one_pole_settling_samples(
    smoothing_time_ms: f64,
    sample_rate_hz: f64,
    initial_delta: f64,
    epsilon: f64,
) -> u32 {
    let delta = initial_delta.abs();
    if !delta.is_finite() || !epsilon.is_finite() || epsilon <= 0.0 || delta <= epsilon {
        return 0;
    }
    let coeff = compute_one_pole_coeff(smoothing_time_ms, sample_rate_hz);
    if coeff <= 0.0 || coeff >= 1.0 {
        return 1;
    }
    let n = ((epsilon / delta).ln() / coeff.ln()).ceil();
    if !n.is_finite() {
        1
    } else {
        n.clamp(1.0, u32::MAX as f64) as u32
    }
}

fn validate_event_basics(
    ev: ParameterChangeEvent,
    block_frames: usize,
) -> Result<(), SmoothingPoolError> {
    if !ev.target_value.is_finite() {
        return Err(SmoothingPoolError::NonFiniteParameterValue {
            key: ev.key,
            value: ev.target_value,
        });
    }
    if (ev.sample_offset as usize) >= block_frames {
        return Err(SmoothingPoolError::SampleOffsetOutOfBounds {
            key: ev.key,
            sample_offset: ev.sample_offset,
            block_frames,
        });
    }
    if let Some(ms) = ev.override_smoothing_ms {
        check_f64_range("平滑时间(ms)", ms, 0.0, MAX_SMOOTHING_TIME_MS)?;
    }
    Ok(())
}

fn check_f64_range(label: &str, value: f64, min: f64, max: f64) -> Result<(), SmoothingPoolError> {
    if !value.is_finite() || value < min || value > max {
        return Err(SmoothingPoolError::InvalidConfig {
            reason: format!("{} {} 超出允许范围 {}..={}", label, value, min, max),
        });
    }
    Ok(())
}

fn check_usize_range(
    label: &str,
    value: usize,
    min: usize,
    max: usize,
) -> Result<(), SmoothingPoolError> {
    if value < min || value > max {
        return Err(SmoothingPoolError::InvalidConfig {
            reason: format!("{} {} 超出允许范围 {}..={}", label, value, min, max),
        });
    }
    Ok(())
}

fn flush_denormal(value: f64, counter: &mut u64) -> f64 {
    if value != 0.0 && value.abs() < DENORMAL_FLUSH_THRESHOLD {
        *counter = counter.saturating_add(1);
        0.0
    } else {
        value
    }
}

#[cfg(test)]
mod tests;
