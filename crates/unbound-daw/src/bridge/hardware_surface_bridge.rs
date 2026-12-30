use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const DEFAULT_BANK_SIZE: usize = 8;
pub const MAX_BANK_SIZE: usize = 32;
pub const FADER_14BIT_MAX: u16 = 16_383;
pub const FADER_14BIT_UNITY_0DB: u16 = 12_288;
pub const SCRIBBLE_CELL_WIDTH: usize = 7;
pub const SCRIBBLE_ROW_BYTES: usize = DEFAULT_BANK_SIZE * SCRIBBLE_CELL_WIDTH;
pub const DEFAULT_ECHO_SUPPRESSION_MS: u64 = 120;
pub const DEFAULT_HEARTBEAT_INTERVAL_MS: u64 = 1_000;
pub const DEFAULT_HEARTBEAT_TIMEOUT_MULTIPLIER: u64 = 3;
pub const DEFAULT_PICKUP_WINDOW: f32 = 0.035;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HardwareSurfaceProtocol {
    Mcu,
    Hui,
    Osc11,
}

impl HardwareSurfaceProtocol {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Mcu => "MCU 控制协议",
            Self::Hui => "HUI 控制协议",
            Self::Osc11 => "OSC 1.1 网络协议",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceConnectionState {
    Disconnected,
    Connecting,
    Online,
    TimedOut,
}

impl SurfaceConnectionState {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Disconnected => "未连接",
            Self::Connecting => "握手中",
            Self::Online => "在线",
            Self::TimedOut => "心跳超时",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaderTakeoverMode {
    ImmediateJump,
    PickupLatch,
    ValueScaling,
}

impl FaderTakeoverMode {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::ImmediateJump => "立即跳转",
            Self::PickupLatch => "拾取锁定",
            Self::ValueScaling => "比例缩放",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakeoverPhase {
    Synced,
    AwaitingPickupUp,
    AwaitingPickupDown,
    ScalingApproach,
}

impl TakeoverPhase {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Synced => "已同步",
            Self::AwaitingPickupUp => "请上推接管",
            Self::AwaitingPickupDown => "请下拉接管",
            Self::ScalingApproach => "比例逼近中",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaderCalibration {
    pub raw_min: u16,
    pub raw_unity_0db: u16,
    pub raw_max: u16,
    pub deadband_raw: u16,
}

impl Default for FaderCalibration {
    fn default() -> Self {
        Self {
            raw_min: 0,
            raw_unity_0db: FADER_14BIT_UNITY_0DB,
            raw_max: FADER_14BIT_MAX,
            deadband_raw: 16,
        }
    }
}

impl FaderCalibration {
    pub fn validate(self) -> Result<(), HardwareSurfaceBridgeError> {
        if self.raw_min >= self.raw_max
            || self.raw_max > FADER_14BIT_MAX
            || self.raw_unity_0db <= self.raw_min
            || self.raw_unity_0db >= self.raw_max
        {
            return Err(HardwareSurfaceBridgeError::InvalidCalibration {
                raw_min: self.raw_min,
                raw_unity_0db: self.raw_unity_0db,
                raw_max: self.raw_max,
            });
        }
        Ok(())
    }

    #[must_use]
    pub fn raw_to_normalized(self, raw_14bit: u16) -> f32 {
        let clamped = raw_14bit.clamp(self.raw_min, self.raw_max);
        let span = f32::from(self.raw_max.saturating_sub(self.raw_min));
        if span <= 0.0 {
            return 0.0;
        }
        (f32::from(clamped.saturating_sub(self.raw_min)) / span).clamp(0.0, 1.0)
    }

    #[must_use]
    pub fn normalized_to_raw(self, normalized: f32) -> u16 {
        let safe = if normalized.is_finite() {
            normalized.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let span = f32::from(self.raw_max.saturating_sub(self.raw_min));
        let offset = (safe * span).round();
        let value = f32::from(self.raw_min) + offset;
        (value.clamp(f32::from(self.raw_min), f32::from(self.raw_max)) as u16).min(FADER_14BIT_MAX)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HardwareSurfaceBridgeConfig {
    pub protocol: HardwareSurfaceProtocol,
    pub bank_size: usize,
    pub bank_offset: u16,
    pub echo_suppression_ms: u64,
    pub heartbeat_interval_ms: u64,
    pub timeout_multiplier: u64,
    pub takeover_mode: FaderTakeoverMode,
    pub pickup_window: f32,
    pub calibration: FaderCalibration,
}

impl Default for HardwareSurfaceBridgeConfig {
    fn default() -> Self {
        Self {
            protocol: HardwareSurfaceProtocol::Mcu,
            bank_size: DEFAULT_BANK_SIZE,
            bank_offset: 0,
            echo_suppression_ms: DEFAULT_ECHO_SUPPRESSION_MS,
            heartbeat_interval_ms: DEFAULT_HEARTBEAT_INTERVAL_MS,
            timeout_multiplier: DEFAULT_HEARTBEAT_TIMEOUT_MULTIPLIER,
            takeover_mode: FaderTakeoverMode::PickupLatch,
            pickup_window: DEFAULT_PICKUP_WINDOW,
            calibration: FaderCalibration::default(),
        }
    }
}

impl HardwareSurfaceBridgeConfig {
    pub fn validate(&self) -> Result<(), HardwareSurfaceBridgeError> {
        if self.bank_size == 0 || self.bank_size > MAX_BANK_SIZE {
            return Err(HardwareSurfaceBridgeError::InvalidBankSize {
                requested: self.bank_size,
                max: MAX_BANK_SIZE,
            });
        }
        if self.heartbeat_interval_ms == 0 || self.timeout_multiplier == 0 {
            return Err(HardwareSurfaceBridgeError::InvalidHeartbeatConfig);
        }
        if !self.pickup_window.is_finite() || !(0.0..=0.5).contains(&self.pickup_window) {
            return Err(HardwareSurfaceBridgeError::InvalidPickupWindow);
        }
        self.calibration.validate()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HardwareSurfaceBridgeError {
    InvalidBankSize {
        requested: usize,
        max: usize,
    },
    InvalidHeartbeatConfig,
    InvalidPickupWindow,
    InvalidCalibration {
        raw_min: u16,
        raw_unity_0db: u16,
        raw_max: u16,
    },
    StripOutOfRange {
        strip_index: u8,
        bank_size: usize,
    },
    RawFaderOutOfRange {
        raw_14bit: u16,
    },
    NonFiniteValue,
}

impl fmt::Display for HardwareSurfaceBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBankSize { requested, max } => {
                write!(f, "通道组大小 {requested} 无效，允许范围为 1 至 {max}")
            }
            Self::InvalidHeartbeatConfig => {
                write!(f, "心跳间隔与超时倍率必须为正整数")
            }
            Self::InvalidPickupWindow => {
                write!(f, "拾取接管窗口必须位于 0.0 至 0.5 之间的有限数值")
            }
            Self::InvalidCalibration {
                raw_min,
                raw_unity_0db,
                raw_max,
            } => write!(
                f,
                "电动推子校准点无效（最小 {raw_min}，零分贝 {raw_unity_0db}，最大 {raw_max}）"
            ),
            Self::StripOutOfRange {
                strip_index,
                bank_size,
            } => write!(f, "通道索引 {strip_index} 超出当前通道组大小 {bank_size}"),
            Self::RawFaderOutOfRange { raw_14bit } => {
                write!(f, "推子原始值 {raw_14bit} 超出 14 位上限 {FADER_14BIT_MAX}")
            }
            Self::NonFiniteValue => write!(f, "检测到非有限浮点数值，已拒绝写入"),
        }
    }
}

impl std::error::Error for HardwareSurfaceBridgeError {}

#[derive(Debug, Clone, PartialEq)]
pub struct FaderIngestOutcome {
    pub strip_index: u8,
    pub raw_14bit: u16,
    pub hardware_normalized: f32,
    pub applied_host_normalized: f32,
    pub phase: TakeoverPhase,
    pub latched: bool,
    pub updated_host: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScribbleStripDelta {
    pub strip_index: u8,
    pub upper_offset: usize,
    pub upper_bytes: [u8; SCRIBBLE_CELL_WIDTH],
    pub lower_offset: usize,
    pub lower_bytes: [u8; SCRIBBLE_CELL_WIDTH],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostFaderFeedback {
    pub strip_index: u8,
    pub raw_14bit: u16,
    pub protocol: HardwareSurfaceProtocol,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HardwareSurfaceTelemetry {
    pub protocol: HardwareSurfaceProtocol,
    pub connection_state: SurfaceConnectionState,
    pub last_heartbeat_ms: Option<u64>,
    pub inbound_fader_events: u64,
    pub outbound_feedback_frames: u64,
    pub echo_suppressed_count: u64,
    pub touch_suppressed_count: u64,
    pub deadband_suppressed_count: u64,
    pub takeover_blocked_count: u64,
    pub scribble_delta_frames: u64,
    pub scribble_cache_hits: u64,
    pub timeout_transitions: u64,
    pub max_step_delta_seen: f32,
    pub touched_strip_count: usize,
    pub online_status_label_zh: &'static str,
}

#[derive(Debug, Clone)]
struct StripRuntimeState {
    host_normalized: f32,
    hardware_normalized: f32,
    last_sent_raw: Option<u16>,
    last_inbound_ms: Option<u64>,
    latched: bool,
    scaling_anchor_hw: f32,
    scaling_anchor_host: f32,
    phase: TakeoverPhase,
}

impl Default for StripRuntimeState {
    fn default() -> Self {
        Self {
            host_normalized: 0.0,
            hardware_normalized: 0.0,
            last_sent_raw: None,
            last_inbound_ms: None,
            latched: true,
            scaling_anchor_hw: 0.0,
            scaling_anchor_host: 0.0,
            phase: TakeoverPhase::Synced,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HardwareSurfaceBridge {
    config: HardwareSurfaceBridgeConfig,
    connection_state: SurfaceConnectionState,
    last_heartbeat_ms: Option<u64>,
    touched_strips: BTreeSet<u8>,
    strips: BTreeMap<u8, StripRuntimeState>,
    scribble_upper_cache: Vec<[u8; SCRIBBLE_CELL_WIDTH]>,
    scribble_lower_cache: Vec<[u8; SCRIBBLE_CELL_WIDTH]>,
    inbound_fader_events: u64,
    outbound_feedback_frames: u64,
    echo_suppressed_count: u64,
    touch_suppressed_count: u64,
    deadband_suppressed_count: u64,
    takeover_blocked_count: u64,
    scribble_delta_frames: u64,
    scribble_cache_hits: u64,
    timeout_transitions: u64,
    max_step_delta_seen: f32,
}

impl HardwareSurfaceBridge {
    pub fn new(config: HardwareSurfaceBridgeConfig) -> Result<Self, HardwareSurfaceBridgeError> {
        config.validate()?;
        let mut strips = BTreeMap::new();
        for idx in 0..config.bank_size {
            strips.insert(idx as u8, StripRuntimeState::default());
        }
        let scribble_upper_cache = vec![[b' '; SCRIBBLE_CELL_WIDTH]; config.bank_size];
        let scribble_lower_cache = vec![[b' '; SCRIBBLE_CELL_WIDTH]; config.bank_size];
        Ok(Self {
            config,
            connection_state: SurfaceConnectionState::Disconnected,
            last_heartbeat_ms: None,
            touched_strips: BTreeSet::new(),
            strips,
            scribble_upper_cache,
            scribble_lower_cache,
            inbound_fader_events: 0,
            outbound_feedback_frames: 0,
            echo_suppressed_count: 0,
            touch_suppressed_count: 0,
            deadband_suppressed_count: 0,
            takeover_blocked_count: 0,
            scribble_delta_frames: 0,
            scribble_cache_hits: 0,
            timeout_transitions: 0,
            max_step_delta_seen: 0.0,
        })
    }

    pub fn begin_connect(&mut self) {
        self.connection_state = SurfaceConnectionState::Connecting;
    }

    pub fn mark_heartbeat_ack(&mut self, now_ms: u64) {
        self.last_heartbeat_ms = Some(now_ms);
        self.connection_state = SurfaceConnectionState::Online;
    }

    pub fn disconnect(&mut self) {
        self.connection_state = SurfaceConnectionState::Disconnected;
        self.last_heartbeat_ms = None;
        self.touched_strips.clear();
    }

    pub fn tick_connection(&mut self, now_ms: u64) -> SurfaceConnectionState {
        if self.connection_state == SurfaceConnectionState::Online
            && let Some(last_ms) = self.last_heartbeat_ms
        {
            let timeout_ms = self
                .config
                .heartbeat_interval_ms
                .saturating_mul(self.config.timeout_multiplier);
            if now_ms.saturating_sub(last_ms) > timeout_ms {
                self.connection_state = SurfaceConnectionState::TimedOut;
                self.timeout_transitions = self.timeout_transitions.saturating_add(1);
            }
        }
        self.connection_state
    }

    pub fn switch_protocol(&mut self, protocol: HardwareSurfaceProtocol) {
        if self.config.protocol != protocol {
            self.config.protocol = protocol;
            self.connection_state = SurfaceConnectionState::Connecting;
            self.last_heartbeat_ms = None;
            self.touched_strips.clear();
        }
    }

    pub fn set_takeover_mode(&mut self, mode: FaderTakeoverMode) {
        self.config.takeover_mode = mode;
        for state in self.strips.values_mut() {
            state.scaling_anchor_hw = state.hardware_normalized;
            state.scaling_anchor_host = state.host_normalized;
            state.latched = (state.hardware_normalized - state.host_normalized).abs()
                <= self.config.pickup_window
                || mode == FaderTakeoverMode::ImmediateJump;
            state.phase = if state.latched {
                TakeoverPhase::Synced
            } else if mode == FaderTakeoverMode::ValueScaling {
                TakeoverPhase::ScalingApproach
            } else if state.hardware_normalized < state.host_normalized {
                TakeoverPhase::AwaitingPickupUp
            } else {
                TakeoverPhase::AwaitingPickupDown
            };
        }
    }

    pub fn set_bank_offset(&mut self, bank_offset: u16) {
        self.config.bank_offset = bank_offset;
        for cell in &mut self.scribble_upper_cache {
            *cell = [b' '; SCRIBBLE_CELL_WIDTH];
        }
        for cell in &mut self.scribble_lower_cache {
            *cell = [b' '; SCRIBBLE_CELL_WIDTH];
        }
    }

    pub fn set_strip_touched(
        &mut self,
        strip_index: u8,
        touched: bool,
    ) -> Result<(), HardwareSurfaceBridgeError> {
        self.ensure_strip_valid(strip_index)?;
        if touched {
            self.touched_strips.insert(strip_index);
        } else {
            self.touched_strips.remove(&strip_index);
        }
        Ok(())
    }

    #[must_use]
    pub fn is_strip_touched(&self, strip_index: u8) -> bool {
        self.touched_strips.contains(&strip_index)
    }

    pub fn ingest_fader_14bit(
        &mut self,
        strip_index: u8,
        raw_14bit: u16,
        now_ms: u64,
    ) -> Result<FaderIngestOutcome, HardwareSurfaceBridgeError> {
        self.ensure_strip_valid(strip_index)?;
        if raw_14bit > FADER_14BIT_MAX {
            return Err(HardwareSurfaceBridgeError::RawFaderOutOfRange { raw_14bit });
        }
        let hw_norm = self.config.calibration.raw_to_normalized(raw_14bit);
        let takeover_mode = self.config.takeover_mode;
        let pickup_window = self.config.pickup_window;
        let state = self.strips.get_mut(&strip_index).ok_or(
            HardwareSurfaceBridgeError::StripOutOfRange {
                strip_index,
                bank_size: self.config.bank_size,
            },
        )?;

        let prev_host = state.host_normalized;
        state.hardware_normalized = hw_norm;
        state.last_inbound_ms = Some(now_ms);
        self.inbound_fader_events = self.inbound_fader_events.saturating_add(1);

        let (applied_host, updated_host) = match takeover_mode {
            FaderTakeoverMode::ImmediateJump => {
                state.host_normalized = hw_norm;
                state.latched = true;
                state.phase = TakeoverPhase::Synced;
                (hw_norm, true)
            }
            FaderTakeoverMode::PickupLatch => {
                if !state.latched {
                    let delta = (hw_norm - state.host_normalized).abs();
                    if delta <= pickup_window {
                        state.latched = true;
                        state.host_normalized = hw_norm;
                        state.phase = TakeoverPhase::Synced;
                        (hw_norm, true)
                    } else {
                        state.phase = if hw_norm < state.host_normalized {
                            TakeoverPhase::AwaitingPickupUp
                        } else {
                            TakeoverPhase::AwaitingPickupDown
                        };
                        self.takeover_blocked_count = self.takeover_blocked_count.saturating_add(1);
                        (state.host_normalized, false)
                    }
                } else {
                    state.host_normalized = hw_norm;
                    state.phase = TakeoverPhase::Synced;
                    (hw_norm, true)
                }
            }
            FaderTakeoverMode::ValueScaling => {
                if state.latched {
                    state.host_normalized = hw_norm;
                    state.phase = TakeoverPhase::Synced;
                    (hw_norm, true)
                } else {
                    let scaled = compute_value_scaling(
                        hw_norm,
                        state.scaling_anchor_hw,
                        state.scaling_anchor_host,
                    );
                    state.host_normalized = scaled;
                    if (hw_norm - scaled).abs() <= pickup_window {
                        state.latched = true;
                        state.phase = TakeoverPhase::Synced;
                    } else {
                        state.phase = TakeoverPhase::ScalingApproach;
                    }
                    (scaled, true)
                }
            }
        };

        let step_delta = (applied_host - prev_host).abs();
        if step_delta > self.max_step_delta_seen {
            self.max_step_delta_seen = step_delta;
        }

        Ok(FaderIngestOutcome {
            strip_index,
            raw_14bit,
            hardware_normalized: hw_norm,
            applied_host_normalized: applied_host,
            phase: state.phase,
            latched: state.latched,
            updated_host,
        })
    }

    pub fn sync_host_fader(
        &mut self,
        strip_index: u8,
        host_normalized: f32,
        now_ms: u64,
    ) -> Result<Option<HostFaderFeedback>, HardwareSurfaceBridgeError> {
        self.ensure_strip_valid(strip_index)?;
        if !host_normalized.is_finite() {
            return Err(HardwareSurfaceBridgeError::NonFiniteValue);
        }
        let clamped_host = host_normalized.clamp(0.0, 1.0);
        let raw_target = self.config.calibration.normalized_to_raw(clamped_host);
        let echo_window = self.config.echo_suppression_ms;
        let deadband = self.config.calibration.deadband_raw;
        let takeover_mode = self.config.takeover_mode;
        let pickup_window = self.config.pickup_window;
        let protocol = self.config.protocol;
        let touched = self.touched_strips.contains(&strip_index);

        let state = self.strips.get_mut(&strip_index).ok_or(
            HardwareSurfaceBridgeError::StripOutOfRange {
                strip_index,
                bank_size: self.config.bank_size,
            },
        )?;

        state.host_normalized = clamped_host;
        if takeover_mode != FaderTakeoverMode::ImmediateJump
            && (state.hardware_normalized - clamped_host).abs() > pickup_window
        {
            state.latched = false;
            state.scaling_anchor_hw = state.hardware_normalized;
            state.scaling_anchor_host = clamped_host;
            state.phase = if takeover_mode == FaderTakeoverMode::ValueScaling {
                TakeoverPhase::ScalingApproach
            } else if state.hardware_normalized < clamped_host {
                TakeoverPhase::AwaitingPickupUp
            } else {
                TakeoverPhase::AwaitingPickupDown
            };
        }

        if touched {
            self.touch_suppressed_count = self.touch_suppressed_count.saturating_add(1);
            return Ok(None);
        }

        if let Some(last_in_ms) = state.last_inbound_ms
            && now_ms.saturating_sub(last_in_ms) < echo_window
        {
            self.echo_suppressed_count = self.echo_suppressed_count.saturating_add(1);
            return Ok(None);
        }

        if let Some(prev_raw) = state.last_sent_raw
            && prev_raw.abs_diff(raw_target) <= deadband
        {
            self.deadband_suppressed_count = self.deadband_suppressed_count.saturating_add(1);
            return Ok(None);
        }

        state.last_sent_raw = Some(raw_target);
        self.outbound_feedback_frames = self.outbound_feedback_frames.saturating_add(1);
        Ok(Some(HostFaderFeedback {
            strip_index,
            raw_14bit: raw_target,
            protocol,
        }))
    }

    pub fn update_scribble_strip(
        &mut self,
        strip_index: u8,
        upper_text: &str,
        lower_text: &str,
    ) -> Result<Option<ScribbleStripDelta>, HardwareSurfaceBridgeError> {
        self.ensure_strip_valid(strip_index)?;
        let slot = usize::from(strip_index);
        let next_upper = pack_scribble_cell(upper_text);
        let next_lower = pack_scribble_cell(lower_text);

        let upper_changed = self.scribble_upper_cache[slot] != next_upper;
        let lower_changed = self.scribble_lower_cache[slot] != next_lower;

        if !upper_changed && !lower_changed {
            self.scribble_cache_hits = self.scribble_cache_hits.saturating_add(1);
            return Ok(None);
        }

        self.scribble_upper_cache[slot] = next_upper;
        self.scribble_lower_cache[slot] = next_lower;
        self.scribble_delta_frames = self.scribble_delta_frames.saturating_add(1);

        let base_offset = slot.saturating_mul(SCRIBBLE_CELL_WIDTH);
        Ok(Some(ScribbleStripDelta {
            strip_index,
            upper_offset: base_offset,
            upper_bytes: next_upper,
            lower_offset: SCRIBBLE_ROW_BYTES.saturating_add(base_offset),
            lower_bytes: next_lower,
        }))
    }

    #[must_use]
    pub fn connection_state(&self) -> SurfaceConnectionState {
        self.connection_state
    }

    #[must_use]
    pub fn protocol(&self) -> HardwareSurfaceProtocol {
        self.config.protocol
    }

    #[must_use]
    pub fn telemetry(&self) -> HardwareSurfaceTelemetry {
        HardwareSurfaceTelemetry {
            protocol: self.config.protocol,
            connection_state: self.connection_state,
            last_heartbeat_ms: self.last_heartbeat_ms,
            inbound_fader_events: self.inbound_fader_events,
            outbound_feedback_frames: self.outbound_feedback_frames,
            echo_suppressed_count: self.echo_suppressed_count,
            touch_suppressed_count: self.touch_suppressed_count,
            deadband_suppressed_count: self.deadband_suppressed_count,
            takeover_blocked_count: self.takeover_blocked_count,
            scribble_delta_frames: self.scribble_delta_frames,
            scribble_cache_hits: self.scribble_cache_hits,
            timeout_transitions: self.timeout_transitions,
            max_step_delta_seen: self.max_step_delta_seen,
            touched_strip_count: self.touched_strips.len(),
            online_status_label_zh: self.connection_state.label_zh(),
        }
    }

    fn ensure_strip_valid(&self, strip_index: u8) -> Result<(), HardwareSurfaceBridgeError> {
        if usize::from(strip_index) >= self.config.bank_size {
            return Err(HardwareSurfaceBridgeError::StripOutOfRange {
                strip_index,
                bank_size: self.config.bank_size,
            });
        }
        Ok(())
    }
}

fn compute_value_scaling(hw_norm: f32, anchor_hw: f32, anchor_host: f32) -> f32 {
    if hw_norm >= anchor_hw {
        let denom = (1.0 - anchor_hw).max(1e-4);
        let ratio = ((hw_norm - anchor_hw) / denom).clamp(0.0, 1.0);
        (anchor_host + ratio * (1.0 - anchor_host)).clamp(0.0, 1.0)
    } else {
        let denom = anchor_hw.max(1e-4);
        let ratio = (hw_norm / denom).clamp(0.0, 1.0);
        (anchor_host * ratio).clamp(0.0, 1.0)
    }
}

fn pack_scribble_cell(text: &str) -> [u8; SCRIBBLE_CELL_WIDTH] {
    let mut cell = [b' '; SCRIBBLE_CELL_WIDTH];
    let mut idx = 0_usize;
    for byte in text.bytes() {
        if idx >= SCRIBBLE_CELL_WIDTH {
            break;
        }
        cell[idx] = if (0x20..=0x7E).contains(&byte) {
            byte
        } else {
            b'?'
        };
        idx += 1;
    }
    cell
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_bridge() -> Result<HardwareSurfaceBridge, HardwareSurfaceBridgeError> {
        HardwareSurfaceBridge::new(HardwareSurfaceBridgeConfig::default())
    }

    #[test]
    fn connection_lifecycle_and_heartbeat_timeout() {
        let mut bridge = match default_bridge() {
            Ok(b) => b,
            Err(err) => panic_test_err(err),
        };
        assert_eq!(
            bridge.connection_state(),
            SurfaceConnectionState::Disconnected
        );
        bridge.begin_connect();
        assert_eq!(
            bridge.connection_state(),
            SurfaceConnectionState::Connecting
        );
        bridge.mark_heartbeat_ack(1_000);
        assert_eq!(bridge.connection_state(), SurfaceConnectionState::Online);
        assert_eq!(
            bridge.tick_connection(3_900),
            SurfaceConnectionState::Online
        );
        assert_eq!(
            bridge.tick_connection(4_001),
            SurfaceConnectionState::TimedOut
        );
        assert_eq!(bridge.telemetry().timeout_transitions, 1);
        bridge.disconnect();
        assert_eq!(
            bridge.connection_state(),
            SurfaceConnectionState::Disconnected
        );
    }

    #[test]
    fn protocol_switch_resets_online_state() {
        let mut bridge = match default_bridge() {
            Ok(b) => b,
            Err(err) => panic_test_err(err),
        };
        bridge.mark_heartbeat_ack(500);
        assert_eq!(bridge.protocol(), HardwareSurfaceProtocol::Mcu);
        bridge.switch_protocol(HardwareSurfaceProtocol::Hui);
        assert_eq!(bridge.protocol(), HardwareSurfaceProtocol::Hui);
        assert_eq!(
            bridge.connection_state(),
            SurfaceConnectionState::Connecting
        );
        bridge.switch_protocol(HardwareSurfaceProtocol::Osc11);
        assert_eq!(bridge.protocol(), HardwareSurfaceProtocol::Osc11);
        assert_eq!(bridge.telemetry().online_status_label_zh, "握手中");
    }

    #[test]
    fn fader_14bit_calibration_round_trip() {
        let cal = FaderCalibration::default();
        assert!(cal.validate().is_ok());
        assert_eq!(cal.raw_to_normalized(0), 0.0);
        assert_eq!(cal.raw_to_normalized(FADER_14BIT_MAX), 1.0);
        let unity_norm = cal.raw_to_normalized(FADER_14BIT_UNITY_0DB);
        let back = cal.normalized_to_raw(unity_norm);
        assert!(back.abs_diff(FADER_14BIT_UNITY_0DB) <= 1);
    }

    #[test]
    fn invalid_config_rejected_cleanly() {
        let bad_bank = HardwareSurfaceBridgeConfig {
            bank_size: 0,
            ..HardwareSurfaceBridgeConfig::default()
        };
        assert!(matches!(
            HardwareSurfaceBridge::new(bad_bank),
            Err(HardwareSurfaceBridgeError::InvalidBankSize { .. })
        ));
        let bad_cal = HardwareSurfaceBridgeConfig {
            calibration: FaderCalibration {
                raw_min: 100,
                raw_unity_0db: 50,
                raw_max: 200,
                deadband_raw: 4,
            },
            ..HardwareSurfaceBridgeConfig::default()
        };
        assert!(matches!(
            HardwareSurfaceBridge::new(bad_cal),
            Err(HardwareSurfaceBridgeError::InvalidCalibration { .. })
        ));
    }

    #[test]
    fn takeover_immediate_jump_updates_host_immediately() {
        let config = HardwareSurfaceBridgeConfig {
            takeover_mode: FaderTakeoverMode::ImmediateJump,
            ..HardwareSurfaceBridgeConfig::default()
        };
        let mut bridge = match HardwareSurfaceBridge::new(config) {
            Ok(b) => b,
            Err(err) => panic_test_err(err),
        };
        assert!(bridge.sync_host_fader(0, 0.8, 0).is_ok());
        let outcome = match bridge.ingest_fader_14bit(0, 2_000, 200) {
            Ok(o) => o,
            Err(err) => panic_test_err(err),
        };
        assert!(outcome.updated_host);
        assert!(outcome.latched);
        assert_eq!(outcome.phase, TakeoverPhase::Synced);
        assert!((outcome.applied_host_normalized - (2_000.0 / 16_383.0)).abs() < 1e-4);
    }

    #[test]
    fn takeover_pickup_latch_blocks_until_crossed() {
        let config = HardwareSurfaceBridgeConfig {
            takeover_mode: FaderTakeoverMode::PickupLatch,
            pickup_window: 0.04,
            ..HardwareSurfaceBridgeConfig::default()
        };
        let mut bridge = match HardwareSurfaceBridge::new(config) {
            Ok(b) => b,
            Err(err) => panic_test_err(err),
        };
        assert!(bridge.sync_host_fader(1, 0.75, 0).is_ok());
        let blocked = match bridge.ingest_fader_14bit(1, 4_000, 200) {
            Ok(o) => o,
            Err(err) => panic_test_err(err),
        };
        assert!(!blocked.updated_host);
        assert!(!blocked.latched);
        assert_eq!(blocked.phase, TakeoverPhase::AwaitingPickupUp);
        assert_eq!(bridge.telemetry().takeover_blocked_count, 1);

        let latched = match bridge.ingest_fader_14bit(1, 12_200, 260) {
            Ok(o) => o,
            Err(err) => panic_test_err(err),
        };
        assert!(latched.updated_host);
        assert!(latched.latched);
        assert_eq!(latched.phase, TakeoverPhase::Synced);
    }

    #[test]
    fn takeover_value_scaling_approaches_smoothly() {
        let config = HardwareSurfaceBridgeConfig {
            takeover_mode: FaderTakeoverMode::ValueScaling,
            pickup_window: 0.03,
            ..HardwareSurfaceBridgeConfig::default()
        };
        let mut bridge = match HardwareSurfaceBridge::new(config) {
            Ok(b) => b,
            Err(err) => panic_test_err(err),
        };
        assert!(bridge.sync_host_fader(2, 0.8, 0).is_ok());
        let mid = match bridge.ingest_fader_14bit(2, 8_192, 250) {
            Ok(o) => o,
            Err(err) => panic_test_err(err),
        };
        assert!(mid.updated_host);
        assert!(mid.applied_host_normalized > 0.8);
        assert!(mid.applied_host_normalized < 1.0);
        let top = match bridge.ingest_fader_14bit(2, FADER_14BIT_MAX, 300) {
            Ok(o) => o,
            Err(err) => panic_test_err(err),
        };
        assert!(top.latched);
        assert_eq!(top.phase, TakeoverPhase::Synced);
        assert!((top.applied_host_normalized - 1.0).abs() < 1e-4);
    }

    #[test]
    fn echo_suppression_window_and_touch_protection() {
        let mut bridge = match default_bridge() {
            Ok(b) => b,
            Err(err) => panic_test_err(err),
        };
        assert!(bridge.ingest_fader_14bit(0, 8_000, 1_000).is_ok());
        let suppressed_echo = match bridge.sync_host_fader(0, 0.6, 1_050) {
            Ok(v) => v,
            Err(err) => panic_test_err(err),
        };
        assert!(suppressed_echo.is_none());
        assert_eq!(bridge.telemetry().echo_suppressed_count, 1);

        assert!(bridge.set_strip_touched(0, true).is_ok());
        let suppressed_touch = match bridge.sync_host_fader(0, 0.9, 2_000) {
            Ok(v) => v,
            Err(err) => panic_test_err(err),
        };
        assert!(suppressed_touch.is_none());
        assert_eq!(bridge.telemetry().touch_suppressed_count, 1);

        assert!(bridge.set_strip_touched(0, false).is_ok());
        let emitted = match bridge.sync_host_fader(0, 0.9, 2_100) {
            Ok(v) => v,
            Err(err) => panic_test_err(err),
        };
        assert!(emitted.is_some());
        assert_eq!(bridge.telemetry().outbound_feedback_frames, 1);
    }

    #[test]
    fn deadband_suppresses_tiny_feedback_jitter() {
        let mut bridge = match default_bridge() {
            Ok(b) => b,
            Err(err) => panic_test_err(err),
        };
        let first = match bridge.sync_host_fader(3, 0.5, 500) {
            Ok(v) => v,
            Err(err) => panic_test_err(err),
        };
        assert!(first.is_some());
        let jitter = match bridge.sync_host_fader(3, 0.5005, 800) {
            Ok(v) => v,
            Err(err) => panic_test_err(err),
        };
        assert!(jitter.is_none());
        assert_eq!(bridge.telemetry().deadband_suppressed_count, 1);
    }

    #[test]
    fn scribble_strip_diff_cache_skips_unchanged_cells() {
        let mut bridge = match default_bridge() {
            Ok(b) => b,
            Err(err) => panic_test_err(err),
        };
        let delta_first = match bridge.update_scribble_strip(2, "VOCAL", "-3.2dB") {
            Ok(d) => d,
            Err(err) => panic_test_err(err),
        };
        assert!(delta_first.is_some());
        if let Some(delta) = delta_first {
            assert_eq!(delta.strip_index, 2);
            assert_eq!(delta.upper_offset, 14);
            assert_eq!(delta.lower_offset, SCRIBBLE_ROW_BYTES + 14);
            assert_eq!(&delta.upper_bytes, b"VOCAL  ");
            assert_eq!(&delta.lower_bytes, b"-3.2dB ");
        }

        let delta_same = match bridge.update_scribble_strip(2, "VOCAL", "-3.2dB") {
            Ok(d) => d,
            Err(err) => panic_test_err(err),
        };
        assert!(delta_same.is_none());
        assert_eq!(bridge.telemetry().scribble_delta_frames, 1);
        assert_eq!(bridge.telemetry().scribble_cache_hits, 1);
    }

    #[test]
    fn non_finite_and_out_of_range_inputs_fail_safely() {
        let mut bridge = match default_bridge() {
            Ok(b) => b,
            Err(err) => panic_test_err(err),
        };
        assert!(matches!(
            bridge.sync_host_fader(0, f32::NAN, 100),
            Err(HardwareSurfaceBridgeError::NonFiniteValue)
        ));
        assert!(matches!(
            bridge.ingest_fader_14bit(0, FADER_14BIT_MAX + 1, 100),
            Err(HardwareSurfaceBridgeError::RawFaderOutOfRange { .. })
        ));
        assert!(matches!(
            bridge.ingest_fader_14bit(12, 100, 100),
            Err(HardwareSurfaceBridgeError::StripOutOfRange { .. })
        ));
    }

    #[test]
    fn chinese_error_display_and_labels_are_localized() {
        let err = HardwareSurfaceBridgeError::StripOutOfRange {
            strip_index: 9,
            bank_size: 8,
        };
        assert!(err.to_string().contains("通道索引"));
        assert_eq!(HardwareSurfaceProtocol::Mcu.label_zh(), "MCU 控制协议");
        assert_eq!(FaderTakeoverMode::PickupLatch.label_zh(), "拾取锁定");
        assert_eq!(TakeoverPhase::AwaitingPickupUp.label_zh(), "请上推接管");
        assert_eq!(SurfaceConnectionState::Online.label_zh(), "在线");
    }

    fn panic_test_err<T>(err: HardwareSurfaceBridgeError) -> T {
        panic!("测试初始化或操作失败：{err}")
    }
}
