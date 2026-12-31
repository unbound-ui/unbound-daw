use std::collections::BTreeMap;
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

pub const SPEC_SCHEMA_VERSION: u32 = 1;
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
pub const MIN_BLOCK_SIZE_FRAMES: u32 = 16;
pub const MAX_BLOCK_SIZE_FRAMES: u32 = 4_096;
pub const MAX_CHANNEL_COUNT: u16 = 256;
pub const DEFAULT_FADE_OUT_MS: f64 = 5.0;
pub const DEFAULT_FADE_IN_MS: f64 = 5.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AudioRenegotiateError {
    EmptyDeviceId,
    EmptyDisplayName,
    DeviceNotFound(String),
    DeviceAlreadyRegistered(String),
    NoActiveDevice,
    InvalidStateTransition {
        from: DeviceLifecycleState,
        event: String,
    },
    UnsupportedSampleRate {
        device_id: String,
        sample_rate_hz: u32,
    },
    UnsupportedBlockSize {
        device_id: String,
        block_size_frames: u32,
    },
    InvalidSampleRate(u32),
    InvalidBlockSize(u32),
    InvalidChannelCount(u16),
    EmptyLogicalBus,
    InvalidRoutingMapping {
        logical_bus: String,
        physical_channel: u16,
        max_channels: u16,
    },
    TransactionAlreadyActive(u64),
    TransactionNotActive,
    TransactionIdMismatch {
        required: u64,
        actual: u64,
    },
    InvalidTransactionPhase {
        required: RenegotiationPhase,
        actual: RenegotiationPhase,
    },
    InvalidLatencyParameter(&'static str),
    LatencyBudgetExceeded {
        actual_us: u64,
        budget_us: u64,
    },
    InvalidFadeDuration,
    InvalidTransportPosition,
}

impl fmt::Display for AudioRenegotiateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDeviceId => write!(f, "音频设备标识不能为空"),
            Self::EmptyDisplayName => write!(f, "音频设备显示名称不能为空"),
            Self::DeviceNotFound(id) => write!(f, "未找到音频设备：{id}"),
            Self::DeviceAlreadyRegistered(id) => write!(f, "音频设备已注册：{id}"),
            Self::NoActiveDevice => write!(f, "当前无可用活动音频设备"),
            Self::InvalidStateTransition { from, event } => {
                write!(
                    f,
                    "非法设备状态转换：当前状态 {} 不接受事件 {event}",
                    from.label()
                )
            }
            Self::UnsupportedSampleRate {
                device_id,
                sample_rate_hz,
            } => write!(f, "设备 {device_id} 不支持采样率 {sample_rate_hz} Hz"),
            Self::UnsupportedBlockSize {
                device_id,
                block_size_frames,
            } => write!(
                f,
                "设备 {device_id} 不支持缓冲块大小 {block_size_frames} 帧"
            ),
            Self::InvalidSampleRate(rate) => write!(f, "采样率超出合法范围：{rate} Hz"),
            Self::InvalidBlockSize(frames) => write!(f, "缓冲块大小超出合法范围：{frames} 帧"),
            Self::InvalidChannelCount(count) => write!(f, "通道数量超出合法范围：{count}"),
            Self::EmptyLogicalBus => write!(f, "逻辑总线名称不能为空"),
            Self::InvalidRoutingMapping {
                logical_bus,
                physical_channel,
                max_channels,
            } => write!(
                f,
                "路由映射无效：总线 {logical_bus} 指向物理通道 {physical_channel}，超出设备上限 {max_channels}"
            ),
            Self::TransactionAlreadyActive(id) => write!(f, "重协商事务 #{id} 仍在进行中"),
            Self::TransactionNotActive => write!(f, "当前没有进行中的重协商事务"),
            Self::TransactionIdMismatch { required, actual } => {
                write!(f, "重协商事务标识不匹配：期望 #{required}，实际 #{actual}")
            }
            Self::InvalidTransactionPhase { required, actual } => write!(
                f,
                "重协商事务阶段无效：期望 {}，实际 {}",
                required.label(),
                actual.label()
            ),
            Self::InvalidLatencyParameter(field) => write!(f, "往返延迟参数无效：{field}"),
            Self::LatencyBudgetExceeded {
                actual_us,
                budget_us,
            } => write!(f, "往返延迟超出预算：{actual_us} μs > {budget_us} μs"),
            Self::InvalidFadeDuration => write!(f, "静音淡出或淡入时长必须为有限正数"),
            Self::InvalidTransportPosition => write!(f, "播放位置采样率必须大于 0"),
        }
    }
}

impl Error for AudioRenegotiateError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeviceLifecycleState {
    Disconnected,
    Active,
    DrainingFadeOut,
    Renegotiating,
    RecoveringFadeIn,
    Faulted,
}

impl DeviceLifecycleState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Disconnected => "未连接",
            Self::Active => "运行中",
            Self::DrainingFadeOut => "淡出保护中",
            Self::Renegotiating => "重协商中",
            Self::RecoveringFadeIn => "淡入恢复中",
            Self::Faulted => "故障隔离",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Disconnected => 0,
            Self::Active => 1,
            Self::DrainingFadeOut => 2,
            Self::Renegotiating => 3,
            Self::RecoveringFadeIn => 4,
            Self::Faulted => 5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RenegotiationPhase {
    Idle,
    Prepared,
    Draining,
    Committed,
    RolledBack,
}

impl RenegotiationPhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Prepared => "已准备",
            Self::Draining => "淡出排空中",
            Self::Committed => "已提交",
            Self::RolledBack => "已回滚",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelDirection {
    Input,
    Output,
}

impl ChannelDirection {
    pub fn code(self) -> u8 {
        match self {
            Self::Input => 0,
            Self::Output => 1,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioStreamConfig {
    pub sample_rate_hz: u32,
    pub block_size_frames: u32,
}

impl AudioStreamConfig {
    pub fn new(sample_rate_hz: u32, block_size_frames: u32) -> Result<Self, AudioRenegotiateError> {
        let cfg = Self {
            sample_rate_hz,
            block_size_frames,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), AudioRenegotiateError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(AudioRenegotiateError::InvalidSampleRate(
                self.sample_rate_hz,
            ));
        }
        if !(MIN_BLOCK_SIZE_FRAMES..=MAX_BLOCK_SIZE_FRAMES).contains(&self.block_size_frames) {
            return Err(AudioRenegotiateError::InvalidBlockSize(
                self.block_size_frames,
            ));
        }
        Ok(())
    }

    pub fn block_deadline_us(&self) -> u64 {
        if self.sample_rate_hz == 0 {
            return 0;
        }
        let num = u128::from(self.block_size_frames) * 1_000_000u128;
        let den = u128::from(self.sample_rate_hz);
        ((num + den / 2) / den) as u64
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioDeviceProfile {
    pub device_id: String,
    pub display_name: String,
    pub input_channels: u16,
    pub output_channels: u16,
    pub supported_sample_rates: Vec<u32>,
    pub supported_block_sizes: Vec<u32>,
    pub driver_input_latency_frames: u32,
    pub driver_output_latency_frames: u32,
    pub safety_offset_frames: u32,
    pub adc_latency_frames: u32,
    pub dac_latency_frames: u32,
    pub priority: u16,
    pub available: bool,
}

impl AudioDeviceProfile {
    pub fn validate(&self) -> Result<(), AudioRenegotiateError> {
        if self.device_id.trim().is_empty() {
            return Err(AudioRenegotiateError::EmptyDeviceId);
        }
        if self.display_name.trim().is_empty() {
            return Err(AudioRenegotiateError::EmptyDisplayName);
        }
        if self.input_channels > MAX_CHANNEL_COUNT {
            return Err(AudioRenegotiateError::InvalidChannelCount(
                self.input_channels,
            ));
        }
        if self.output_channels > MAX_CHANNEL_COUNT || self.output_channels == 0 {
            return Err(AudioRenegotiateError::InvalidChannelCount(
                self.output_channels,
            ));
        }
        if self.supported_sample_rates.is_empty() {
            return Err(AudioRenegotiateError::InvalidSampleRate(0));
        }
        for rate in &self.supported_sample_rates {
            if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(rate) {
                return Err(AudioRenegotiateError::InvalidSampleRate(*rate));
            }
        }
        if self.supported_block_sizes.is_empty() {
            return Err(AudioRenegotiateError::InvalidBlockSize(0));
        }
        for block in &self.supported_block_sizes {
            if !(MIN_BLOCK_SIZE_FRAMES..=MAX_BLOCK_SIZE_FRAMES).contains(block) {
                return Err(AudioRenegotiateError::InvalidBlockSize(*block));
            }
        }
        Ok(())
    }

    pub fn supports_config(&self, config: &AudioStreamConfig) -> Result<(), AudioRenegotiateError> {
        config.validate()?;
        if !self.supported_sample_rates.contains(&config.sample_rate_hz) {
            return Err(AudioRenegotiateError::UnsupportedSampleRate {
                device_id: self.device_id.clone(),
                sample_rate_hz: config.sample_rate_hz,
            });
        }
        if !self
            .supported_block_sizes
            .contains(&config.block_size_frames)
        {
            return Err(AudioRenegotiateError::UnsupportedBlockSize {
                device_id: self.device_id.clone(),
                block_size_frames: config.block_size_frames,
            });
        }
        Ok(())
    }

    pub fn max_channels_for(&self, direction: ChannelDirection) -> u16 {
        match direction {
            ChannelDirection::Input => self.input_channels,
            ChannelDirection::Output => self.output_channels,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteEndpoint {
    pub direction: ChannelDirection,
    pub logical_bus: String,
    pub physical_channel: u16,
    pub gain_db_millibell: i32,
    pub muted: bool,
}

impl RouteEndpoint {
    pub fn validate_against(
        &self,
        profile: &AudioDeviceProfile,
    ) -> Result<(), AudioRenegotiateError> {
        if self.logical_bus.trim().is_empty() {
            return Err(AudioRenegotiateError::EmptyLogicalBus);
        }
        let max_channels = profile.max_channels_for(self.direction);
        if self.physical_channel >= max_channels {
            return Err(AudioRenegotiateError::InvalidRoutingMapping {
                logical_bus: self.logical_bus.clone(),
                physical_channel: self.physical_channel,
                max_channels,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransportPosition {
    pub sample_frame: u64,
    pub sample_rate_hz: u32,
    pub is_playing: bool,
}

impl TransportPosition {
    pub fn new(
        sample_frame: u64,
        sample_rate_hz: u32,
        is_playing: bool,
    ) -> Result<Self, AudioRenegotiateError> {
        if sample_rate_hz == 0 {
            return Err(AudioRenegotiateError::InvalidTransportPosition);
        }
        Ok(Self {
            sample_frame,
            sample_rate_hz,
            is_playing,
        })
    }

    pub fn seconds(&self) -> f64 {
        if self.sample_rate_hz == 0 {
            return 0.0;
        }
        self.sample_frame as f64 / f64::from(self.sample_rate_hz)
    }

    pub fn rescale_to_sample_rate(
        &self,
        target_rate_hz: u32,
    ) -> Result<Self, AudioRenegotiateError> {
        if self.sample_rate_hz == 0 || target_rate_hz == 0 {
            return Err(AudioRenegotiateError::InvalidTransportPosition);
        }
        if self.sample_rate_hz == target_rate_hz {
            return Ok(self.clone());
        }
        let numerator = u128::from(self.sample_frame) * u128::from(target_rate_hz);
        let denominator = u128::from(self.sample_rate_hz);
        let rounded = (numerator + denominator / 2) / denominator;
        let clamped = match u64::try_from(rounded) {
            Ok(v) => v,
            Err(_) => u64::MAX,
        };
        Ok(Self {
            sample_frame: clamped,
            sample_rate_hz: target_rate_hz,
            is_playing: self.is_playing,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoundTripLatencyBudget {
    pub sample_rate_hz: u32,
    pub block_size_frames: u32,
    pub driver_input_frames: u32,
    pub driver_output_frames: u32,
    pub safety_offset_frames: u32,
    pub adc_frames: u32,
    pub dac_frames: u32,
    pub plugin_pdc_frames: u32,
    pub total_frames: u64,
    pub one_way_input_us: u64,
    pub one_way_output_us: u64,
    pub total_rtl_us: u64,
    pub budget_limit_us: u64,
    pub within_budget: bool,
    pub headroom_us: i64,
}

fn frames_to_micros(frames: u64, sample_rate_hz: u32) -> u64 {
    let num = u128::from(frames) * 1_000_000u128;
    let den = u128::from(sample_rate_hz);
    ((num + den / 2) / den) as u64
}

pub fn commercial_callback_deadline_us(sample_rate_hz: u32, block_size_frames: u32) -> u64 {
    match (sample_rate_hz, block_size_frames) {
        (44_100, 128) => 2_902,
        (48_000, 128) => 2_667,
        (48_000, 64) => 1_333,
        (96_000, 256) => 2_667,
        (96_000, 128) => 1_333,
        (96_000, 64) => 667,
        _ => frames_to_micros(u64::from(block_size_frames), sample_rate_hz.max(1)),
    }
}

pub fn calculate_rtl_budget(
    profile: &AudioDeviceProfile,
    config: &AudioStreamConfig,
    plugin_pdc_frames: u32,
    budget_limit_us: u64,
) -> Result<RoundTripLatencyBudget, AudioRenegotiateError> {
    config.validate()?;
    if budget_limit_us == 0 {
        return Err(AudioRenegotiateError::InvalidLatencyParameter(
            "延迟预算上限必须大于 0",
        ));
    }
    let block = u64::from(config.block_size_frames);
    let in_frames = block
        .saturating_add(u64::from(profile.driver_input_latency_frames))
        .saturating_add(u64::from(profile.adc_latency_frames));
    let out_frames = block
        .saturating_add(u64::from(profile.driver_output_latency_frames))
        .saturating_add(u64::from(profile.safety_offset_frames))
        .saturating_add(u64::from(profile.dac_latency_frames))
        .saturating_add(u64::from(plugin_pdc_frames));
    let total_frames = in_frames.saturating_add(out_frames);
    let one_way_input_us = frames_to_micros(in_frames, config.sample_rate_hz);
    let one_way_output_us = frames_to_micros(out_frames, config.sample_rate_hz);
    let total_rtl_us = frames_to_micros(total_frames, config.sample_rate_hz);
    let within_budget = total_rtl_us <= budget_limit_us;
    let headroom_us = if budget_limit_us >= total_rtl_us {
        match i64::try_from(budget_limit_us - total_rtl_us) {
            Ok(v) => v,
            Err(_) => i64::MAX,
        }
    } else {
        -match i64::try_from(total_rtl_us - budget_limit_us) {
            Ok(v) => v,
            Err(_) => i64::MAX,
        }
    };
    Ok(RoundTripLatencyBudget {
        sample_rate_hz: config.sample_rate_hz,
        block_size_frames: config.block_size_frames,
        driver_input_frames: profile.driver_input_latency_frames,
        driver_output_frames: profile.driver_output_latency_frames,
        safety_offset_frames: profile.safety_offset_frames,
        adc_frames: profile.adc_latency_frames,
        dac_frames: profile.dac_latency_frames,
        plugin_pdc_frames,
        total_frames,
        one_way_input_us,
        one_way_output_us,
        total_rtl_us,
        budget_limit_us,
        within_budget,
        headroom_us,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FadeCurve {
    Linear,
    EqualPower,
    RaisedCosine,
}

impl FadeCurve {
    pub fn code(self) -> u8 {
        match self {
            Self::Linear => 0,
            Self::EqualPower => 1,
            Self::RaisedCosine => 2,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SilenceFadePlan {
    pub sample_rate_hz: u32,
    pub fade_out_frames: u32,
    pub fade_in_frames: u32,
    pub curve: FadeCurve,
}

impl SilenceFadePlan {
    pub fn from_millis(
        sample_rate_hz: u32,
        fade_out_ms: f64,
        fade_in_ms: f64,
        curve: FadeCurve,
    ) -> Result<Self, AudioRenegotiateError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(AudioRenegotiateError::InvalidSampleRate(sample_rate_hz));
        }
        if !fade_out_ms.is_finite()
            || !fade_in_ms.is_finite()
            || fade_out_ms <= 0.0
            || fade_in_ms <= 0.0
        {
            return Err(AudioRenegotiateError::InvalidFadeDuration);
        }
        let sr = f64::from(sample_rate_hz);
        let fade_out_frames = ((sr * fade_out_ms) / 1000.0).ceil().clamp(1.0, sr) as u32;
        let fade_in_frames = ((sr * fade_in_ms) / 1000.0).ceil().clamp(1.0, sr) as u32;
        Ok(Self {
            sample_rate_hz,
            fade_out_frames,
            fade_in_frames,
            curve,
        })
    }

    pub fn gain_at(
        self_curve: FadeCurve,
        frame_index: u32,
        total_frames: u32,
        is_fade_out: bool,
    ) -> f64 {
        if total_frames == 0 {
            return if is_fade_out { 0.0 } else { 1.0 };
        }
        let progress = (f64::from(frame_index) / f64::from(total_frames)).clamp(0.0, 1.0);
        let shaped = match self_curve {
            FadeCurve::Linear => progress,
            FadeCurve::EqualPower => (progress * FRAC_PI_2).sin(),
            FadeCurve::RaisedCosine => 0.5 - 0.5 * (progress * std::f64::consts::PI).cos(),
        };
        if is_fade_out {
            (1.0 - shaped).clamp(0.0, 1.0)
        } else {
            shaped.clamp(0.0, 1.0)
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SilenceFadeGuard {
    plan: SilenceFadePlan,
    fade_out_cursor: u32,
    fade_in_cursor: u32,
    muted: bool,
}

impl SilenceFadeGuard {
    pub fn new(plan: SilenceFadePlan) -> Self {
        Self {
            plan,
            fade_out_cursor: 0,
            fade_in_cursor: 0,
            muted: false,
        }
    }

    pub fn is_muted(&self) -> bool {
        self.muted
    }

    pub fn begin_fade_out(&mut self) {
        self.fade_out_cursor = 0;
        self.muted = false;
    }

    pub fn begin_fade_in(&mut self) {
        self.fade_in_cursor = 0;
        self.muted = false;
    }

    pub fn apply_fade_out_block(&mut self, samples: &mut [f64]) -> bool {
        for sample in samples.iter_mut() {
            if !sample.is_finite() {
                *sample = 0.0;
                continue;
            }
            if self.muted {
                *sample = 0.0;
                continue;
            }
            let next_idx = self.fade_out_cursor.saturating_add(1);
            let gain = SilenceFadePlan::gain_at(
                self.plan.curve,
                next_idx,
                self.plan.fade_out_frames,
                true,
            );
            *sample *= gain;
            self.fade_out_cursor = next_idx;
            if self.fade_out_cursor >= self.plan.fade_out_frames {
                *sample = 0.0;
                self.muted = true;
            }
        }
        self.muted
    }

    pub fn apply_fade_in_block(&mut self, samples: &mut [f64]) -> bool {
        let mut completed = self.fade_in_cursor >= self.plan.fade_in_frames;
        for sample in samples.iter_mut() {
            if !sample.is_finite() {
                *sample = 0.0;
                continue;
            }
            if completed {
                continue;
            }
            let next_idx = self.fade_in_cursor.saturating_add(1);
            let gain = SilenceFadePlan::gain_at(
                self.plan.curve,
                next_idx,
                self.plan.fade_in_frames,
                false,
            );
            *sample *= gain;
            self.fade_in_cursor = next_idx;
            if self.fade_in_cursor >= self.plan.fade_in_frames {
                completed = true;
            }
        }
        completed
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenegotiationSnapshot {
    pub device_id: String,
    pub stream_config: AudioStreamConfig,
    pub transport: TransportPosition,
    pub active_routes: BTreeMap<String, RouteEndpoint>,
    pub parked_routes: BTreeMap<String, RouteEndpoint>,
    pub digest_hex: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenegotiationTransaction {
    pub tx_id: u64,
    pub phase: RenegotiationPhase,
    pub rollback_snapshot: RenegotiationSnapshot,
    pub target_device_id: String,
    pub target_config: AudioStreamConfig,
    pub target_transport: TransportPosition,
    pub target_active_routes: BTreeMap<String, RouteEndpoint>,
    pub target_parked_routes: BTreeMap<String, RouteEndpoint>,
    pub rtl_budget: RoundTripLatencyBudget,
    pub fade_plan: SilenceFadePlan,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotPlugTransitionRecord {
    pub sequence: u64,
    pub from_state: DeviceLifecycleState,
    pub to_state: DeviceLifecycleState,
    pub device_id: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fnv1a64Hasher {
    state: u64,
}

impl Default for Fnv1a64Hasher {
    fn default() -> Self {
        Self::new()
    }
}

impl Fnv1a64Hasher {
    pub const fn new() -> Self {
        Self {
            state: FNV1A_64_OFFSET_BASIS,
        }
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.state ^= u64::from(*byte);
            self.state = self.state.wrapping_mul(FNV1A_64_PRIME);
        }
    }

    pub fn write_u8(&mut self, value: u8) {
        self.write_bytes(&[value]);
    }

    pub fn write_u16(&mut self, value: u16) {
        self.write_bytes(&value.to_le_bytes());
    }

    pub fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    pub fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    pub fn write_i32(&mut self, value: i32) {
        self.write_bytes(&value.to_le_bytes());
    }

    pub fn write_bool(&mut self, value: bool) {
        self.write_u8(u8::from(value));
    }

    pub fn write_str_len_prefixed(&mut self, text: &str) {
        let len = match u64::try_from(text.len()) {
            Ok(v) => v,
            Err(_) => u64::MAX,
        };
        self.write_u64(len);
        self.write_bytes(text.as_bytes());
    }

    pub fn finish(&self) -> u64 {
        self.state
    }

    pub fn finish_hex(&self) -> String {
        format!("{:016x}", self.state)
    }
}

#[derive(Clone, Debug)]
pub struct AudioDeviceRenegotiationCoordinator {
    devices: BTreeMap<String, AudioDeviceProfile>,
    active_device_id: Option<String>,
    lifecycle_state: DeviceLifecycleState,
    stream_config: AudioStreamConfig,
    transport: TransportPosition,
    active_routes: BTreeMap<String, RouteEndpoint>,
    parked_routes: BTreeMap<String, RouteEndpoint>,
    plugin_pdc_frames: u32,
    latency_budget_us: u64,
    fade_plan: SilenceFadePlan,
    active_tx: Option<RenegotiationTransaction>,
    next_tx_id: u64,
    history: Vec<HotPlugTransitionRecord>,
    next_sequence: u64,
}

impl AudioDeviceRenegotiationCoordinator {
    pub fn new(
        stream_config: AudioStreamConfig,
        transport: TransportPosition,
        latency_budget_us: u64,
    ) -> Result<Self, AudioRenegotiateError> {
        stream_config.validate()?;
        if transport.sample_rate_hz == 0 {
            return Err(AudioRenegotiateError::InvalidTransportPosition);
        }
        if latency_budget_us == 0 {
            return Err(AudioRenegotiateError::InvalidLatencyParameter(
                "延迟预算上限必须大于 0",
            ));
        }
        let fade_plan = SilenceFadePlan::from_millis(
            stream_config.sample_rate_hz,
            DEFAULT_FADE_OUT_MS,
            DEFAULT_FADE_IN_MS,
            FadeCurve::RaisedCosine,
        )?;
        Ok(Self {
            devices: BTreeMap::new(),
            active_device_id: None,
            lifecycle_state: DeviceLifecycleState::Disconnected,
            stream_config,
            transport,
            active_routes: BTreeMap::new(),
            parked_routes: BTreeMap::new(),
            plugin_pdc_frames: 0,
            latency_budget_us,
            fade_plan,
            active_tx: None,
            next_tx_id: 1,
            history: Vec::new(),
            next_sequence: 1,
        })
    }

    pub fn lifecycle_state(&self) -> DeviceLifecycleState {
        self.lifecycle_state
    }

    pub fn active_device_id(&self) -> Option<&str> {
        self.active_device_id.as_deref()
    }

    pub fn stream_config(&self) -> &AudioStreamConfig {
        &self.stream_config
    }

    pub fn transport(&self) -> &TransportPosition {
        &self.transport
    }

    pub fn active_routes(&self) -> &BTreeMap<String, RouteEndpoint> {
        &self.active_routes
    }

    pub fn parked_routes(&self) -> &BTreeMap<String, RouteEndpoint> {
        &self.parked_routes
    }

    pub fn devices(&self) -> &BTreeMap<String, AudioDeviceProfile> {
        &self.devices
    }

    pub fn history(&self) -> &[HotPlugTransitionRecord] {
        &self.history
    }

    pub fn active_transaction(&self) -> Option<&RenegotiationTransaction> {
        self.active_tx.as_ref()
    }

    pub fn set_plugin_pdc_frames(&mut self, frames: u32) {
        self.plugin_pdc_frames = frames;
    }

    pub fn set_fade_plan(&mut self, plan: SilenceFadePlan) {
        self.fade_plan = plan;
    }

    pub fn total_route_count(&self) -> usize {
        self.active_routes.len() + self.parked_routes.len()
    }

    pub fn register_device(
        &mut self,
        mut profile: AudioDeviceProfile,
    ) -> Result<(), AudioRenegotiateError> {
        profile.validate()?;
        if self.devices.contains_key(&profile.device_id) {
            return Err(AudioRenegotiateError::DeviceAlreadyRegistered(
                profile.device_id,
            ));
        }
        profile.available = true;
        let device_id = profile.device_id.clone();
        self.devices.insert(device_id.clone(), profile.clone());

        if self.active_device_id.is_none()
            && self.lifecycle_state == DeviceLifecycleState::Disconnected
            && profile.supports_config(&self.stream_config).is_ok()
        {
            self.active_device_id = Some(device_id.clone());
            self.transition(
                DeviceLifecycleState::Active,
                &device_id,
                "热插拔接入并激活默认设备",
            );
        }
        Ok(())
    }

    pub fn set_route(&mut self, route: RouteEndpoint) -> Result<(), AudioRenegotiateError> {
        if route.logical_bus.trim().is_empty() {
            return Err(AudioRenegotiateError::EmptyLogicalBus);
        }
        if let Some(active_id) = &self.active_device_id
            && let Some(profile) = self.devices.get(active_id)
        {
            if route.validate_against(profile).is_ok() {
                self.parked_routes.remove(&route.logical_bus);
                self.active_routes.insert(route.logical_bus.clone(), route);
            } else {
                self.active_routes.remove(&route.logical_bus);
                self.parked_routes.insert(route.logical_bus.clone(), route);
            }
            return Ok(());
        }
        self.active_routes.remove(&route.logical_bus);
        self.parked_routes.insert(route.logical_bus.clone(), route);
        Ok(())
    }

    pub fn detach_device(
        &mut self,
        device_id: &str,
    ) -> Result<Option<String>, AudioRenegotiateError> {
        let Some(entry) = self.devices.get_mut(device_id) else {
            return Err(AudioRenegotiateError::DeviceNotFound(device_id.to_owned()));
        };
        entry.available = false;

        if self.active_device_id.as_deref() != Some(device_id) {
            return Ok(self.active_device_id.clone());
        }

        if let Some(tx) = &mut self.active_tx {
            tx.phase = RenegotiationPhase::RolledBack;
        }
        self.active_tx = None;

        let fallback = self.select_best_available_device(Some(device_id));
        if let Some(next_id) = fallback {
            let next_profile = self
                .devices
                .get(&next_id)
                .cloned()
                .ok_or_else(|| AudioRenegotiateError::DeviceNotFound(next_id.clone()))?;
            let target_cfg = if next_profile.supports_config(&self.stream_config).is_ok() {
                self.stream_config.clone()
            } else {
                AudioStreamConfig::new(
                    next_profile.supported_sample_rates[0],
                    next_profile.supported_block_sizes[0],
                )?
            };
            let (active_routes, parked_routes) = self.partition_routes_for(&next_profile);
            self.active_routes = active_routes;
            self.parked_routes = parked_routes;
            self.transport = self
                .transport
                .rescale_to_sample_rate(target_cfg.sample_rate_hz)?;
            self.stream_config = target_cfg;
            self.active_device_id = Some(next_id.clone());
            self.transition(
                DeviceLifecycleState::DrainingFadeOut,
                device_id,
                "活动设备拔出，触发安全淡出并切换备用设备",
            );
            self.transition(
                DeviceLifecycleState::RecoveringFadeIn,
                &next_id,
                "备用设备接管并保持全部路由与播放位置",
            );
            self.transition(
                DeviceLifecycleState::Active,
                &next_id,
                "备用设备淡入恢复完成",
            );
            Ok(Some(next_id))
        } else {
            let all_routes = self.merged_routes();
            self.active_routes.clear();
            self.parked_routes = all_routes;
            self.active_device_id = None;
            self.transition(
                DeviceLifecycleState::DrainingFadeOut,
                device_id,
                "最后活动设备拔出，执行安全静音淡出",
            );
            self.transition(
                DeviceLifecycleState::Disconnected,
                device_id,
                "无备用设备，路由已完整暂存等待重连",
            );
            Ok(None)
        }
    }

    pub fn begin_renegotiation(
        &mut self,
        target_device_id: &str,
        target_config: AudioStreamConfig,
        enforce_budget: bool,
    ) -> Result<u64, AudioRenegotiateError> {
        if let Some(existing) = &self.active_tx {
            return Err(AudioRenegotiateError::TransactionAlreadyActive(
                existing.tx_id,
            ));
        }
        if self.lifecycle_state != DeviceLifecycleState::Active {
            return Err(AudioRenegotiateError::InvalidStateTransition {
                from: self.lifecycle_state,
                event: "开始重协商".to_owned(),
            });
        }
        let active_id = self
            .active_device_id
            .clone()
            .ok_or(AudioRenegotiateError::NoActiveDevice)?;
        let target_profile = self
            .devices
            .get(target_device_id)
            .filter(|d| d.available)
            .cloned()
            .ok_or_else(|| AudioRenegotiateError::DeviceNotFound(target_device_id.to_owned()))?;
        target_profile.supports_config(&target_config)?;

        let rtl_budget = calculate_rtl_budget(
            &target_profile,
            &target_config,
            self.plugin_pdc_frames,
            self.latency_budget_us,
        )?;
        if enforce_budget && !rtl_budget.within_budget {
            return Err(AudioRenegotiateError::LatencyBudgetExceeded {
                actual_us: rtl_budget.total_rtl_us,
                budget_us: rtl_budget.budget_limit_us,
            });
        }

        let target_transport = self
            .transport
            .rescale_to_sample_rate(target_config.sample_rate_hz)?;
        let (target_active_routes, target_parked_routes) =
            self.partition_routes_for(&target_profile);
        let target_fade_plan = SilenceFadePlan::from_millis(
            target_config.sample_rate_hz,
            DEFAULT_FADE_OUT_MS,
            DEFAULT_FADE_IN_MS,
            self.fade_plan.curve,
        )?;

        let rollback_snapshot = RenegotiationSnapshot {
            device_id: active_id.clone(),
            stream_config: self.stream_config.clone(),
            transport: self.transport.clone(),
            active_routes: self.active_routes.clone(),
            parked_routes: self.parked_routes.clone(),
            digest_hex: self.state_digest_hex(),
        };

        let tx_id = self.next_tx_id;
        self.next_tx_id = self.next_tx_id.saturating_add(1);
        self.active_tx = Some(RenegotiationTransaction {
            tx_id,
            phase: RenegotiationPhase::Prepared,
            rollback_snapshot,
            target_device_id: target_device_id.to_owned(),
            target_config,
            target_transport,
            target_active_routes,
            target_parked_routes,
            rtl_budget,
            fade_plan: target_fade_plan,
        });
        self.transition(
            DeviceLifecycleState::DrainingFadeOut,
            &active_id,
            "重协商事务已准备，开始静音淡出保护",
        );
        Ok(tx_id)
    }

    pub fn mark_fade_out_completed(&mut self, tx_id: u64) -> Result<(), AudioRenegotiateError> {
        let tx = self
            .active_tx
            .as_mut()
            .ok_or(AudioRenegotiateError::TransactionNotActive)?;
        if tx.tx_id != tx_id {
            return Err(AudioRenegotiateError::TransactionIdMismatch {
                required: tx.tx_id,
                actual: tx_id,
            });
        }
        if tx.phase != RenegotiationPhase::Prepared {
            return Err(AudioRenegotiateError::InvalidTransactionPhase {
                required: RenegotiationPhase::Prepared,
                actual: tx.phase,
            });
        }
        tx.phase = RenegotiationPhase::Draining;
        let device_id = tx.target_device_id.clone();
        self.transition(
            DeviceLifecycleState::Renegotiating,
            &device_id,
            "静音淡出完成，执行采样率与块大小切换",
        );
        Ok(())
    }

    pub fn commit_renegotiation(
        &mut self,
        tx_id: u64,
    ) -> Result<RoundTripLatencyBudget, AudioRenegotiateError> {
        let tx = self
            .active_tx
            .as_ref()
            .ok_or(AudioRenegotiateError::TransactionNotActive)?;
        if tx.tx_id != tx_id {
            return Err(AudioRenegotiateError::TransactionIdMismatch {
                required: tx.tx_id,
                actual: tx_id,
            });
        }
        if tx.phase != RenegotiationPhase::Draining {
            return Err(AudioRenegotiateError::InvalidTransactionPhase {
                required: RenegotiationPhase::Draining,
                actual: tx.phase,
            });
        }
        let committed = self
            .active_tx
            .take()
            .ok_or(AudioRenegotiateError::TransactionNotActive)?;

        self.active_device_id = Some(committed.target_device_id.clone());
        self.stream_config = committed.target_config;
        self.transport = committed.target_transport;
        self.active_routes = committed.target_active_routes;
        self.parked_routes = committed.target_parked_routes;
        self.fade_plan = committed.fade_plan;

        self.transition(
            DeviceLifecycleState::RecoveringFadeIn,
            &committed.target_device_id,
            "重协商已提交，开始淡入恢复",
        );
        self.transition(
            DeviceLifecycleState::Active,
            &committed.target_device_id,
            "淡入恢复完成，播放位置与路由映射完整保持",
        );
        Ok(committed.rtl_budget)
    }

    pub fn rollback_renegotiation(
        &mut self,
        tx_id: u64,
        reason: &str,
    ) -> Result<RenegotiationSnapshot, AudioRenegotiateError> {
        let tx = self
            .active_tx
            .as_ref()
            .ok_or(AudioRenegotiateError::TransactionNotActive)?;
        if tx.tx_id != tx_id {
            return Err(AudioRenegotiateError::TransactionIdMismatch {
                required: tx.tx_id,
                actual: tx_id,
            });
        }
        let mut rolled = self
            .active_tx
            .take()
            .ok_or(AudioRenegotiateError::TransactionNotActive)?;
        rolled.phase = RenegotiationPhase::RolledBack;

        let snap = rolled.rollback_snapshot;
        self.active_device_id = Some(snap.device_id.clone());
        self.stream_config = snap.stream_config.clone();
        self.transport = snap.transport.clone();
        self.active_routes = snap.active_routes.clone();
        self.parked_routes = snap.parked_routes.clone();

        self.transition(
            DeviceLifecycleState::Active,
            &snap.device_id,
            &format!("重协商已回滚至快照状态：{reason}"),
        );
        Ok(snap)
    }

    pub fn current_rtl_budget(&self) -> Result<RoundTripLatencyBudget, AudioRenegotiateError> {
        let active_id = self
            .active_device_id
            .as_deref()
            .ok_or(AudioRenegotiateError::NoActiveDevice)?;
        let profile = self
            .devices
            .get(active_id)
            .ok_or_else(|| AudioRenegotiateError::DeviceNotFound(active_id.to_owned()))?;
        calculate_rtl_budget(
            profile,
            &self.stream_config,
            self.plugin_pdc_frames,
            self.latency_budget_us,
        )
    }

    pub fn state_digest_u64(&self) -> u64 {
        let mut hasher = Fnv1a64Hasher::new();
        hasher.write_u32(SPEC_SCHEMA_VERSION);
        hasher.write_u8(self.lifecycle_state.code());
        if let Some(id) = &self.active_device_id {
            hasher.write_bool(true);
            hasher.write_str_len_prefixed(id);
        } else {
            hasher.write_bool(false);
        }
        hasher.write_u32(self.stream_config.sample_rate_hz);
        hasher.write_u32(self.stream_config.block_size_frames);
        hasher.write_u64(self.transport.sample_frame);
        hasher.write_u32(self.transport.sample_rate_hz);
        hasher.write_bool(self.transport.is_playing);
        hasher.write_u32(self.plugin_pdc_frames);
        hasher.write_u64(self.latency_budget_us);
        hasher.write_u32(self.fade_plan.fade_out_frames);
        hasher.write_u32(self.fade_plan.fade_in_frames);
        hasher.write_u8(self.fade_plan.curve.code());

        hasher.write_u64(match u64::try_from(self.devices.len()) {
            Ok(v) => v,
            Err(_) => u64::MAX,
        });
        for (id, dev) in &self.devices {
            hasher.write_str_len_prefixed(id);
            hasher.write_str_len_prefixed(&dev.display_name);
            hasher.write_u16(dev.input_channels);
            hasher.write_u16(dev.output_channels);
            hasher.write_u16(dev.priority);
            hasher.write_bool(dev.available);
        }

        hasher.write_u64(match u64::try_from(self.active_routes.len()) {
            Ok(v) => v,
            Err(_) => u64::MAX,
        });
        for (bus, route) in &self.active_routes {
            hasher.write_str_len_prefixed(bus);
            hasher.write_u8(route.direction.code());
            hasher.write_u16(route.physical_channel);
            hasher.write_i32(route.gain_db_millibell);
            hasher.write_bool(route.muted);
        }

        hasher.write_u64(match u64::try_from(self.parked_routes.len()) {
            Ok(v) => v,
            Err(_) => u64::MAX,
        });
        for (bus, route) in &self.parked_routes {
            hasher.write_str_len_prefixed(bus);
            hasher.write_u8(route.direction.code());
            hasher.write_u16(route.physical_channel);
            hasher.write_i32(route.gain_db_millibell);
            hasher.write_bool(route.muted);
        }

        hasher.finish()
    }

    pub fn state_digest_hex(&self) -> String {
        format!("{:016x}", self.state_digest_u64())
    }

    fn merged_routes(&self) -> BTreeMap<String, RouteEndpoint> {
        let mut all = BTreeMap::new();
        for (k, v) in &self.active_routes {
            all.insert(k.clone(), v.clone());
        }
        for (k, v) in &self.parked_routes {
            all.insert(k.clone(), v.clone());
        }
        all
    }

    fn partition_routes_for(
        &self,
        profile: &AudioDeviceProfile,
    ) -> (
        BTreeMap<String, RouteEndpoint>,
        BTreeMap<String, RouteEndpoint>,
    ) {
        let mut active = BTreeMap::new();
        let mut parked = BTreeMap::new();
        for (bus, route) in self.merged_routes() {
            if route.validate_against(profile).is_ok() {
                active.insert(bus, route);
            } else {
                parked.insert(bus, route);
            }
        }
        (active, parked)
    }

    fn select_best_available_device(&self, exclude_id: Option<&str>) -> Option<String> {
        self.devices
            .iter()
            .filter(|(id, dev)| dev.available && exclude_id != Some(id.as_str()))
            .max_by_key(|(id, dev)| (dev.priority, id.as_str()))
            .map(|(id, _)| id.clone())
    }

    fn transition(&mut self, to_state: DeviceLifecycleState, device_id: &str, detail: &str) {
        let record = HotPlugTransitionRecord {
            sequence: self.next_sequence,
            from_state: self.lifecycle_state,
            to_state,
            device_id: device_id.to_owned(),
            detail: detail.to_owned(),
        };
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.lifecycle_state = to_state;
        self.history.push(record);
    }
}

#[cfg(test)]
mod tests;
