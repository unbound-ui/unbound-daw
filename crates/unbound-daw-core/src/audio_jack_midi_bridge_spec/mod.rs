use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortMediaKind {
    Audio,
    Midi,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropPolicy {
    DropOldest,
    DropNewest,
    RejectAllOnUnderrun,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockSyncState {
    Locked,
    Drifting,
    Unlocked,
    Discontinuity,
}

impl ClockSyncState {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Locked => "已锁定",
            Self::Drifting => "轻度漂移",
            Self::Unlocked => "已失锁",
            Self::Discontinuity => "时钟跳变",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum BridgeError {
    InvalidSampleRate {
        value: u32,
    },
    InvalidBufferSize {
        value: u32,
    },
    InvalidDriftTolerance {
        ppm: f64,
    },
    InvalidJitterTolerance {
        frames: u32,
    },
    InvalidQueueCapacity {
        value: usize,
    },
    EmptyPortId,
    DuplicatePortId {
        port_id: String,
    },
    PortNotFound {
        port_id: String,
    },
    IncompatiblePortMedia {
        source: String,
        target: String,
    },
    InvalidPortDirection {
        source: String,
        target: String,
    },
    DuplicateRoute {
        source: String,
        target: String,
    },
    InvalidMidiPayloadLength {
        len: usize,
    },
    InvalidMidiStatus {
        status: u8,
    },
    InvalidMidiDataByte {
        index: usize,
        value: u8,
    },
    FrameTimestampOutOfRange {
        frame_offset: u32,
        buffer_size: u32,
    },
    FrameTimestampRegression {
        previous_frame: u64,
        current_frame: u64,
    },
    InvalidClockDrift {
        value: f64,
    },
    ClockSyncLost {
        state: ClockSyncState,
        drift_ppm: f64,
        jitter_frames: u32,
    },
}

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(f, "采样率无效：{value} Hz，必须在 8000 至 384000 之间")
            }
            Self::InvalidBufferSize { value } => {
                write!(
                    f,
                    "缓冲区帧数无效：{value}，必须在 16 至 8192 之间且为 2 的幂"
                )
            }
            Self::InvalidDriftTolerance { ppm } => {
                write!(
                    f,
                    "时钟漂移容差无效：{ppm} ppm，必须为有限非负值且不超过 1000"
                )
            }
            Self::InvalidJitterTolerance { frames } => {
                write!(f, "抖动容差无效：{frames} 帧，不能超过缓冲区大小")
            }
            Self::InvalidQueueCapacity { value } => {
                write!(f, "MIDI 队列容量无效：{value}，必须大于 0 且不超过 4096")
            }
            Self::EmptyPortId => write!(f, "端口标识不能为空"),
            Self::DuplicatePortId { port_id } => write!(f, "端口标识重复：{port_id}"),
            Self::PortNotFound { port_id } => write!(f, "未找到指定端口：{port_id}"),
            Self::IncompatiblePortMedia { source, target } => {
                write!(f, "端口介质类型不匹配：{source} -> {target}")
            }
            Self::InvalidPortDirection { source, target } => {
                write!(
                    f,
                    "端口方向非法，仅允许输出连接至输入：{source} -> {target}"
                )
            }
            Self::DuplicateRoute { source, target } => {
                write!(f, "存在重复路由连接：{source} -> {target}")
            }
            Self::InvalidMidiPayloadLength { len } => {
                write!(f, "MIDI 消息长度无效：{len} 字节")
            }
            Self::InvalidMidiStatus { status } => {
                write!(f, "MIDI 状态字节无效：0x{status:02X}")
            }
            Self::InvalidMidiDataByte { index, value } => {
                write!(f, "MIDI 数据字节无效：位置 {index} 数值 0x{value:02X}")
            }
            Self::FrameTimestampOutOfRange {
                frame_offset,
                buffer_size,
            } => {
                write!(
                    f,
                    "MIDI 帧偏移越界：{frame_offset}，缓冲区大小 {buffer_size}"
                )
            }
            Self::FrameTimestampRegression {
                previous_frame,
                current_frame,
            } => {
                write!(
                    f,
                    "MIDI 帧时间戳回退：上一帧 {previous_frame}，当前帧 {current_frame}"
                )
            }
            Self::InvalidClockDrift { value } => {
                write!(f, "实测时钟漂移无效：{value} ppm，必须为有限数值")
            }
            Self::ClockSyncLost {
                state,
                drift_ppm,
                jitter_frames,
            } => {
                write!(
                    f,
                    "时钟同步异常：{}（漂移 {drift_ppm:.2} ppm，抖动 {jitter_frames} 帧）",
                    state.label_zh()
                )
            }
        }
    }
}

impl Error for BridgeError {}

#[derive(Debug, Clone, PartialEq)]
pub struct BridgeConfig {
    pub sample_rate_hz: u32,
    pub buffer_size_frames: u32,
    pub max_clock_drift_ppm: f64,
    pub max_jitter_frames: u32,
    pub midi_queue_capacity: usize,
    pub drop_policy: DropPolicy,
}

impl BridgeConfig {
    pub fn default_realtime() -> Self {
        Self {
            sample_rate_hz: 48_000,
            buffer_size_frames: 256,
            max_clock_drift_ppm: 50.0,
            max_jitter_frames: 4,
            midi_queue_capacity: 128,
            drop_policy: DropPolicy::DropOldest,
        }
    }

    pub fn validate(&self) -> Result<(), BridgeError> {
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(BridgeError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !(16..=8_192).contains(&self.buffer_size_frames)
            || !self.buffer_size_frames.is_power_of_two()
        {
            return Err(BridgeError::InvalidBufferSize {
                value: self.buffer_size_frames,
            });
        }
        if !self.max_clock_drift_ppm.is_finite()
            || self.max_clock_drift_ppm < 0.0
            || self.max_clock_drift_ppm > 1_000.0
        {
            return Err(BridgeError::InvalidDriftTolerance {
                ppm: self.max_clock_drift_ppm,
            });
        }
        if self.max_jitter_frames > self.buffer_size_frames {
            return Err(BridgeError::InvalidJitterTolerance {
                frames: self.max_jitter_frames,
            });
        }
        if self.midi_queue_capacity == 0 || self.midi_queue_capacity > 4_096 {
            return Err(BridgeError::InvalidQueueCapacity {
                value: self.midi_queue_capacity,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServicePort {
    pub port_id: String,
    pub display_name: String,
    pub direction: PortDirection,
    pub media: PortMediaKind,
    pub channel_index: u16,
    pub latency_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortRoute {
    pub source_port_id: String,
    pub target_port_id: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiFrameEvent {
    pub absolute_frame: u64,
    pub frame_offset: u32,
    pub data: Vec<u8>,
    pub sequence: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockSnapshot {
    pub audio_frame_position: u64,
    pub midi_frame_position: u64,
    pub measured_drift_ppm: f64,
    pub measured_jitter_frames: u32,
    pub monotonic_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteValidationReport {
    pub total_ports: usize,
    pub total_routes: usize,
    pub active_audio_routes: usize,
    pub active_midi_routes: usize,
    pub max_path_latency_frames: u32,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiBridgeBatchResult {
    pub accepted_events: Vec<MidiFrameEvent>,
    pub dropped_count: usize,
    pub underrun_detected: bool,
    pub clock_state: ClockSyncState,
    pub sync_offset_frames: i64,
    pub digest_fnv1a64: u64,
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    let prime: u64 = 0x1000_0000_01b3;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(prime);
    }
    hash
}

pub fn validate_port_routing(
    ports: &[ServicePort],
    routes: &[PortRoute],
) -> Result<RouteValidationReport, BridgeError> {
    let mut port_map: BTreeMap<&str, &ServicePort> = BTreeMap::new();
    for port in ports {
        let trimmed = port.port_id.trim();
        if trimmed.is_empty() {
            return Err(BridgeError::EmptyPortId);
        }
        if port_map.contains_key(trimmed) {
            return Err(BridgeError::DuplicatePortId {
                port_id: trimmed.to_string(),
            });
        }
        port_map.insert(trimmed, port);
    }

    let mut seen_routes: BTreeSet<(&str, &str)> = BTreeSet::new();
    let mut active_audio_routes: usize = 0;
    let mut active_midi_routes: usize = 0;
    let mut max_path_latency_frames: u32 = 0;
    let mut digest: u64 = 0xcbf2_9ce4_8422_2325;

    for (port_id, port) in &port_map {
        digest = fnv1a_update(digest, port_id.as_bytes());
        digest = fnv1a_update(digest, &port.latency_frames.to_le_bytes());
    }

    for route in routes {
        let src_id = route.source_port_id.trim();
        let dst_id = route.target_port_id.trim();
        let src = port_map
            .get(src_id)
            .ok_or_else(|| BridgeError::PortNotFound {
                port_id: src_id.to_string(),
            })?;
        let dst = port_map
            .get(dst_id)
            .ok_or_else(|| BridgeError::PortNotFound {
                port_id: dst_id.to_string(),
            })?;
        if src.direction != PortDirection::Output || dst.direction != PortDirection::Input {
            return Err(BridgeError::InvalidPortDirection {
                source: src_id.to_string(),
                target: dst_id.to_string(),
            });
        }
        if src.media != dst.media {
            return Err(BridgeError::IncompatiblePortMedia {
                source: src_id.to_string(),
                target: dst_id.to_string(),
            });
        }
        if !seen_routes.insert((src_id, dst_id)) {
            return Err(BridgeError::DuplicateRoute {
                source: src_id.to_string(),
                target: dst_id.to_string(),
            });
        }
        if route.enabled {
            match src.media {
                PortMediaKind::Audio => active_audio_routes += 1,
                PortMediaKind::Midi => active_midi_routes += 1,
            }
            let path_latency = src.latency_frames.saturating_add(dst.latency_frames);
            if path_latency > max_path_latency_frames {
                max_path_latency_frames = path_latency;
            }
        }
    }

    for (src_id, dst_id) in &seen_routes {
        digest = fnv1a_update(digest, src_id.as_bytes());
        digest = fnv1a_update(digest, dst_id.as_bytes());
    }

    Ok(RouteValidationReport {
        total_ports: port_map.len(),
        total_routes: seen_routes.len(),
        active_audio_routes,
        active_midi_routes,
        max_path_latency_frames,
        digest_fnv1a64: digest,
    })
}

pub fn evaluate_clock_sync(
    config: &BridgeConfig,
    previous: Option<&ClockSnapshot>,
    current: &ClockSnapshot,
) -> Result<(ClockSyncState, i64), BridgeError> {
    config.validate()?;
    if !current.measured_drift_ppm.is_finite() {
        return Err(BridgeError::InvalidClockDrift {
            value: current.measured_drift_ppm,
        });
    }

    let raw_offset =
        i128::from(current.midi_frame_position) - i128::from(current.audio_frame_position);
    let sync_offset_frames = raw_offset.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;

    if let Some(prev) = previous
        && (current.monotonic_tick < prev.monotonic_tick
            || current.audio_frame_position < prev.audio_frame_position)
    {
        return Ok((ClockSyncState::Discontinuity, sync_offset_frames));
    }

    let drift_abs = current.measured_drift_ppm.abs();
    let unlocked_drift_limit = config.max_clock_drift_ppm * 2.0;
    let unlocked_jitter_limit = config.max_jitter_frames.saturating_mul(2);

    let state = if drift_abs > unlocked_drift_limit
        || current.measured_jitter_frames > unlocked_jitter_limit
    {
        ClockSyncState::Unlocked
    } else if drift_abs > config.max_clock_drift_ppm
        || current.measured_jitter_frames > config.max_jitter_frames
    {
        ClockSyncState::Drifting
    } else {
        ClockSyncState::Locked
    };

    Ok((state, sync_offset_frames))
}

pub fn validate_midi_event(
    config: &BridgeConfig,
    event: &MidiFrameEvent,
) -> Result<(), BridgeError> {
    config.validate()?;
    if event.frame_offset >= config.buffer_size_frames {
        return Err(BridgeError::FrameTimestampOutOfRange {
            frame_offset: event.frame_offset,
            buffer_size: config.buffer_size_frames,
        });
    }
    let len = event.data.len();
    if len == 0 {
        return Err(BridgeError::InvalidMidiPayloadLength { len });
    }
    let status = event.data[0];
    if (status & 0x80) == 0 {
        return Err(BridgeError::InvalidMidiStatus { status });
    }
    if status == 0xF0 {
        if len < 2 || event.data[len - 1] != 0xF7 {
            return Err(BridgeError::InvalidMidiPayloadLength { len });
        }
        for (idx, byte) in event.data[1..len - 1].iter().enumerate() {
            if (byte & 0x80) != 0 {
                return Err(BridgeError::InvalidMidiDataByte {
                    index: idx + 1,
                    value: *byte,
                });
            }
        }
        return Ok(());
    }
    if len > 3 {
        return Err(BridgeError::InvalidMidiPayloadLength { len });
    }
    for (idx, byte) in event.data[1..].iter().enumerate() {
        if (byte & 0x80) != 0 {
            return Err(BridgeError::InvalidMidiDataByte {
                index: idx + 1,
                value: *byte,
            });
        }
    }
    Ok(())
}

pub fn bridge_midi_block(
    config: &BridgeConfig,
    events: &[MidiFrameEvent],
    available_audio_frames: u64,
    previous_clock: Option<&ClockSnapshot>,
    current_clock: &ClockSnapshot,
) -> Result<MidiBridgeBatchResult, BridgeError> {
    config.validate()?;
    let (clock_state, sync_offset_frames) =
        evaluate_clock_sync(config, previous_clock, current_clock)?;

    let underrun_detected = available_audio_frames < u64::from(config.buffer_size_frames);
    let mut validated: Vec<MidiFrameEvent> = Vec::with_capacity(events.len());
    let mut last_frame: Option<u64> = None;

    for event in events {
        validate_midi_event(config, event)?;
        if let Some(prev_frame) = last_frame
            && event.absolute_frame < prev_frame
        {
            return Err(BridgeError::FrameTimestampRegression {
                previous_frame: prev_frame,
                current_frame: event.absolute_frame,
            });
        }
        last_frame = Some(event.absolute_frame);
        validated.push(event.clone());
    }

    let mut dropped_count: usize = 0;
    let accepted_events =
        if underrun_detected && config.drop_policy == DropPolicy::RejectAllOnUnderrun {
            dropped_count = validated.len();
            Vec::new()
        } else if validated.len() > config.midi_queue_capacity {
            let excess = validated.len() - config.midi_queue_capacity;
            dropped_count = excess;
            match config.drop_policy {
                DropPolicy::DropOldest => validated.split_off(excess),
                DropPolicy::DropNewest => {
                    validated.truncate(config.midi_queue_capacity);
                    validated
                }
                DropPolicy::RejectAllOnUnderrun => {
                    validated.truncate(config.midi_queue_capacity);
                    validated
                }
            }
        } else {
            validated
        };

    let mut digest: u64 = 0xcbf2_9ce4_8422_2325;
    digest = fnv1a_update(digest, &available_audio_frames.to_le_bytes());
    digest = fnv1a_update(digest, &sync_offset_frames.to_le_bytes());
    digest = fnv1a_update(digest, &[u8::from(underrun_detected)]);
    for event in &accepted_events {
        digest = fnv1a_update(digest, &event.absolute_frame.to_le_bytes());
        digest = fnv1a_update(digest, &event.frame_offset.to_le_bytes());
        digest = fnv1a_update(digest, &event.data);
        digest = fnv1a_update(digest, &event.sequence.to_le_bytes());
    }

    Ok(MidiBridgeBatchResult {
        accepted_events,
        dropped_count,
        underrun_detected,
        clock_state,
        sync_offset_frames,
        digest_fnv1a64: digest,
    })
}
