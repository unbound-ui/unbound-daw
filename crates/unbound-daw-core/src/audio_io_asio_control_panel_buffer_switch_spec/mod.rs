use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const TIME_INFO_SYSTEM_TIME_VALID: u32 = 1 << 0;
const TIME_INFO_SAMPLE_POSITION_VALID: u32 = 1 << 1;
const TIME_INFO_SAMPLE_RATE_VALID: u32 = 1 << 2;
const TIME_INFO_SPEED_VALID: u32 = 1 << 3;
const TIME_INFO_SAMPLE_RATE_CHANGED: u32 = 1 << 4;
const TIME_INFO_CLOCK_SOURCE_CHANGED: u32 = 1 << 5;
const TIME_INFO_KNOWN_MASK: u32 = TIME_INFO_SYSTEM_TIME_VALID
    | TIME_INFO_SAMPLE_POSITION_VALID
    | TIME_INFO_SAMPLE_RATE_VALID
    | TIME_INFO_SPEED_VALID
    | TIME_INFO_SAMPLE_RATE_CHANGED
    | TIME_INFO_CLOCK_SOURCE_CHANGED;

const TIME_CODE_VALID: u32 = 1 << 0;
const TIME_CODE_RUNNING: u32 = 1 << 1;
const TIME_CODE_REVERSE: u32 = 1 << 2;
const TIME_CODE_ONSPEED: u32 = 1 << 3;
const TIME_CODE_STILL: u32 = 1 << 4;
const TIME_CODE_SPEED_VALID: u32 = 1 << 5;
const TIME_CODE_KNOWN_MASK: u32 = TIME_CODE_VALID
    | TIME_CODE_RUNNING
    | TIME_CODE_REVERSE
    | TIME_CODE_ONSPEED
    | TIME_CODE_STILL
    | TIME_CODE_SPEED_VALID;

const MIN_VALID_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_VALID_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_VALID_SPEED_RATIO: f64 = 0.1;
const MAX_VALID_SPEED_RATIO: f64 = 10.0;
const SAMPLE_RATE_TOLERANCE_HZ: f64 = 0.5;
const MAX_ENUMERATED_BUFFER_SIZES: usize = 512;

#[derive(Debug, Clone, PartialEq)]
pub enum AsioBufferSwitchError {
    InvalidBufferSizeRange {
        min_size: u32,
        max_size: u32,
        preferred_size: u32,
        granularity: i32,
    },
    UnsupportedBufferSize {
        requested: u32,
        min_size: u32,
        max_size: u32,
        granularity: i32,
    },
    NonPowerOfTwoDisallowed {
        requested: u32,
    },
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidPolicy {
        field: String,
    },
    InvalidStateTransition {
        from: String,
        action: String,
    },
    InvalidDoubleBufferIndex {
        raw_index: i32,
    },
    DoubleBufferFlipSequenceBroken {
        expected: DoubleBufferIndex,
        actual: DoubleBufferIndex,
        consecutive_duplicates: u32,
    },
    UnknownTimeInfoFlagBits {
        unknown_bits: u32,
    },
    UnknownTimeCodeFlagBits {
        unknown_bits: u32,
    },
    InvalidSystemTime {
        previous_ns: Option<u64>,
        current_ns: u64,
    },
    InvalidSamplePosition {
        previous_samples: Option<u64>,
        current_samples: u64,
    },
    SamplePositionJumpExceeded {
        delta_samples: u64,
        max_allowed_samples: u64,
    },
    SampleRateMismatchWithoutChangeFlag {
        session_rate_hz: u32,
        reported_rate_hz: f64,
    },
    InvalidSpeedRatio {
        speed_ratio: f64,
    },
    DependentTimeCodeFlagsWithoutValid {
        raw_flags: u32,
    },
    ConflictingTimeCodeState {
        raw_flags: u32,
    },
    InvalidTimeCodeSpeed {
        time_code_speed: f64,
    },
    MissingRequiredTimeInfoForSync {
        missing_flags: BTreeSet<AsioTimeInfoFlag>,
    },
    InvalidLatencyPair {
        input_frames: u32,
        output_frames: u32,
        buffer_size: u32,
    },
}

impl fmt::Display for AsioBufferSwitchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBufferSizeRange {
                min_size,
                max_size,
                preferred_size,
                granularity,
            } => write!(
                f,
                "驱动缓冲区范围无效：最小 {}、最大 {}、首选 {}、步进 {}",
                min_size, max_size, preferred_size, granularity
            ),
            Self::UnsupportedBufferSize {
                requested,
                min_size,
                max_size,
                granularity,
            } => write!(
                f,
                "请求的缓冲区大小 {} 不受驱动支持（允许范围 {}..={}，步进 {}）",
                requested, min_size, max_size, granularity
            ),
            Self::NonPowerOfTwoDisallowed { requested } => {
                write!(f, "当前策略禁止非二次幂缓冲区大小：{}", requested)
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率超出有效范围或非有限数值：{}", sample_rate_hz)
            }
            Self::InvalidPolicy { field } => {
                write!(f, "热切缓冲区策略参数无效：{}", field)
            }
            Self::InvalidStateTransition { from, action } => {
                write!(f, "当前状态「{}」不允许执行操作「{}」", from, action)
            }
            Self::InvalidDoubleBufferIndex { raw_index } => {
                write!(f, "双缓冲索引越界：收到 {}，仅允许 0 或 1", raw_index)
            }
            Self::DoubleBufferFlipSequenceBroken {
                expected,
                actual,
                consecutive_duplicates,
            } => write!(
                f,
                "双缓冲索引翻转异常：预期 {}，实际 {}，连续重复次数 {}",
                expected.label(),
                actual.label(),
                consecutive_duplicates
            ),
            Self::UnknownTimeInfoFlagBits { unknown_bits } => {
                write!(f, "时间信息有效位包含未定义保留位：0x{:08X}", unknown_bits)
            }
            Self::UnknownTimeCodeFlagBits { unknown_bits } => {
                write!(f, "时间码有效位包含未定义保留位：0x{:08X}", unknown_bits)
            }
            Self::InvalidSystemTime {
                previous_ns,
                current_ns,
            } => match previous_ns {
                Some(prev) => write!(
                    f,
                    "系统时间戳单调性校验失败：上次 {} 纳秒，当前 {} 纳秒",
                    prev, current_ns
                ),
                None => write!(f, "系统时间戳无效：{}", current_ns),
            },
            Self::InvalidSamplePosition {
                previous_samples,
                current_samples,
            } => match previous_samples {
                Some(prev) => write!(
                    f,
                    "采样位置单调性校验失败：上次 {}，当前 {}",
                    prev, current_samples
                ),
                None => write!(f, "采样位置无效：{}", current_samples),
            },
            Self::SamplePositionJumpExceeded {
                delta_samples,
                max_allowed_samples,
            } => write!(
                f,
                "采样位置跳变超限：增量 {} 采样点，最大允许 {} 采样点",
                delta_samples, max_allowed_samples
            ),
            Self::SampleRateMismatchWithoutChangeFlag {
                session_rate_hz,
                reported_rate_hz,
            } => write!(
                f,
                "回调采样率 {} 赫兹与会话采样率 {} 赫兹不一致，且未置位采样率变更标志",
                reported_rate_hz, session_rate_hz
            ),
            Self::InvalidSpeedRatio { speed_ratio } => {
                write!(f, "时间信息速率比无效：{}", speed_ratio)
            }
            Self::DependentTimeCodeFlagsWithoutValid { raw_flags } => write!(
                f,
                "时间码有效位未置位，但携带了依赖标志位：0x{:08X}",
                raw_flags
            ),
            Self::ConflictingTimeCodeState { raw_flags } => write!(
                f,
                "时间码状态位互斥（运行与静止不可同时置位）：0x{:08X}",
                raw_flags
            ),
            Self::InvalidTimeCodeSpeed { time_code_speed } => {
                write!(f, "时间码速度值无效或与方向标志矛盾：{}", time_code_speed)
            }
            Self::MissingRequiredTimeInfoForSync { missing_flags } => {
                let labels: Vec<&str> = missing_flags.iter().map(|flag| flag.label()).collect();
                write!(f, "传输同步缺少必需的时间信息有效位：{}", labels.join("、"))
            }
            Self::InvalidLatencyPair {
                input_frames,
                output_frames,
                buffer_size,
            } => write!(
                f,
                "延迟帧数配置无效：输入 {} 帧、输出 {} 帧，当前缓冲区 {} 帧",
                input_frames, output_frames, buffer_size
            ),
        }
    }
}

impl std::error::Error for AsioBufferSwitchError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DoubleBufferIndex {
    BufferA,
    BufferB,
}

impl DoubleBufferIndex {
    pub fn from_raw(raw: i32) -> Result<Self, AsioBufferSwitchError> {
        match raw {
            0 => Ok(Self::BufferA),
            1 => Ok(Self::BufferB),
            _ => Err(AsioBufferSwitchError::InvalidDoubleBufferIndex { raw_index: raw }),
        }
    }

    pub fn as_index(self) -> usize {
        match self {
            Self::BufferA => 0,
            Self::BufferB => 1,
        }
    }

    pub fn flipped(self) -> Self {
        match self {
            Self::BufferA => Self::BufferB,
            Self::BufferB => Self::BufferA,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::BufferA => "缓冲槽A(0)",
            Self::BufferB => "缓冲槽B(1)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsioTimeInfoFlag {
    SystemTimeValid,
    SamplePositionValid,
    SampleRateValid,
    SpeedValid,
    SampleRateChanged,
    ClockSourceChanged,
}

impl AsioTimeInfoFlag {
    pub fn bit(self) -> u32 {
        match self {
            Self::SystemTimeValid => TIME_INFO_SYSTEM_TIME_VALID,
            Self::SamplePositionValid => TIME_INFO_SAMPLE_POSITION_VALID,
            Self::SampleRateValid => TIME_INFO_SAMPLE_RATE_VALID,
            Self::SpeedValid => TIME_INFO_SPEED_VALID,
            Self::SampleRateChanged => TIME_INFO_SAMPLE_RATE_CHANGED,
            Self::ClockSourceChanged => TIME_INFO_CLOCK_SOURCE_CHANGED,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SystemTimeValid => "系统时间有效",
            Self::SamplePositionValid => "采样位置有效",
            Self::SampleRateValid => "采样率有效",
            Self::SpeedValid => "速率比有效",
            Self::SampleRateChanged => "采样率已变更",
            Self::ClockSourceChanged => "时钟源已变更",
        }
    }

    pub fn parse_raw(raw_flags: u32) -> Result<BTreeSet<Self>, AsioBufferSwitchError> {
        let unknown_bits = raw_flags & !TIME_INFO_KNOWN_MASK;
        if unknown_bits != 0 {
            return Err(AsioBufferSwitchError::UnknownTimeInfoFlagBits { unknown_bits });
        }
        let mut set = BTreeSet::new();
        for flag in [
            Self::SystemTimeValid,
            Self::SamplePositionValid,
            Self::SampleRateValid,
            Self::SpeedValid,
            Self::SampleRateChanged,
            Self::ClockSourceChanged,
        ] {
            if (raw_flags & flag.bit()) != 0 {
                set.insert(flag);
            }
        }
        Ok(set)
    }

    pub fn encode_flags(flags: &BTreeSet<Self>) -> u32 {
        flags.iter().fold(0u32, |acc, flag| acc | flag.bit())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsioTimeCodeFlag {
    TimeCodeValid,
    TimeCodeRunning,
    TimeCodeReverse,
    TimeCodeOnspeed,
    TimeCodeStill,
    TimeCodeSpeedValid,
}

impl AsioTimeCodeFlag {
    pub fn bit(self) -> u32 {
        match self {
            Self::TimeCodeValid => TIME_CODE_VALID,
            Self::TimeCodeRunning => TIME_CODE_RUNNING,
            Self::TimeCodeReverse => TIME_CODE_REVERSE,
            Self::TimeCodeOnspeed => TIME_CODE_ONSPEED,
            Self::TimeCodeStill => TIME_CODE_STILL,
            Self::TimeCodeSpeedValid => TIME_CODE_SPEED_VALID,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::TimeCodeValid => "时间码有效",
            Self::TimeCodeRunning => "时间码运行中",
            Self::TimeCodeReverse => "时间码倒放",
            Self::TimeCodeOnspeed => "时间码锁定速率",
            Self::TimeCodeStill => "时间码静止",
            Self::TimeCodeSpeedValid => "时间码速度有效",
        }
    }

    pub fn parse_raw(raw_flags: u32) -> Result<BTreeSet<Self>, AsioBufferSwitchError> {
        let unknown_bits = raw_flags & !TIME_CODE_KNOWN_MASK;
        if unknown_bits != 0 {
            return Err(AsioBufferSwitchError::UnknownTimeCodeFlagBits { unknown_bits });
        }
        let mut set = BTreeSet::new();
        for flag in [
            Self::TimeCodeValid,
            Self::TimeCodeRunning,
            Self::TimeCodeReverse,
            Self::TimeCodeOnspeed,
            Self::TimeCodeStill,
            Self::TimeCodeSpeedValid,
        ] {
            if (raw_flags & flag.bit()) != 0 {
                set.insert(flag);
            }
        }
        Ok(set)
    }

    pub fn encode_flags(flags: &BTreeSet<Self>) -> u32 {
        flags.iter().fold(0u32, |acc, flag| acc | flag.bit())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AsioBufferSizeRange {
    pub min_size: u32,
    pub max_size: u32,
    pub preferred_size: u32,
    pub granularity: i32,
}

impl AsioBufferSizeRange {
    pub fn validate(&self) -> Result<(), AsioBufferSwitchError> {
        if self.min_size == 0
            || self.max_size == 0
            || self.min_size > self.max_size
            || self.preferred_size < self.min_size
            || self.preferred_size > self.max_size
        {
            return Err(AsioBufferSwitchError::InvalidBufferSizeRange {
                min_size: self.min_size,
                max_size: self.max_size,
                preferred_size: self.preferred_size,
                granularity: self.granularity,
            });
        }
        if self.granularity < -1 {
            return Err(AsioBufferSwitchError::InvalidBufferSizeRange {
                min_size: self.min_size,
                max_size: self.max_size,
                preferred_size: self.preferred_size,
                granularity: self.granularity,
            });
        }
        if self.granularity == 0 && self.min_size != self.max_size {
            return Err(AsioBufferSwitchError::InvalidBufferSizeRange {
                min_size: self.min_size,
                max_size: self.max_size,
                preferred_size: self.preferred_size,
                granularity: self.granularity,
            });
        }
        if self.granularity == -1
            && (!self.min_size.is_power_of_two()
                || !self.max_size.is_power_of_two()
                || !self.preferred_size.is_power_of_two())
        {
            return Err(AsioBufferSwitchError::InvalidBufferSizeRange {
                min_size: self.min_size,
                max_size: self.max_size,
                preferred_size: self.preferred_size,
                granularity: self.granularity,
            });
        }
        if !self.is_supported_size(self.preferred_size) {
            return Err(AsioBufferSwitchError::InvalidBufferSizeRange {
                min_size: self.min_size,
                max_size: self.max_size,
                preferred_size: self.preferred_size,
                granularity: self.granularity,
            });
        }
        Ok(())
    }

    pub fn is_supported_size(&self, size: u32) -> bool {
        if size < self.min_size || size > self.max_size || size == 0 {
            return false;
        }
        if self.granularity == 0 {
            size == self.min_size
        } else if self.granularity == -1 {
            size.is_power_of_two()
        } else if self.granularity > 0 {
            let step = self.granularity as u32;
            (size - self.min_size) % step == 0
        } else {
            false
        }
    }

    pub fn enumerate_supported_sizes(&self) -> Result<BTreeSet<u32>, AsioBufferSwitchError> {
        self.validate()?;
        let mut sizes = BTreeSet::new();
        if self.granularity == 0 {
            sizes.insert(self.min_size);
        } else if self.granularity == -1 {
            let mut cur = self.min_size;
            while cur <= self.max_size {
                sizes.insert(cur);
                match cur.checked_mul(2) {
                    Some(next) => cur = next,
                    None => break,
                }
            }
        } else {
            let step = self.granularity as u32;
            let mut cur = self.min_size;
            while cur <= self.max_size && sizes.len() < MAX_ENUMERATED_BUFFER_SIZES {
                sizes.insert(cur);
                match cur.checked_add(step) {
                    Some(next) => cur = next,
                    None => break,
                }
            }
        }
        Ok(sizes)
    }

    pub fn nearest_supported_size(&self, requested: u32) -> Result<u32, AsioBufferSwitchError> {
        let sizes = self.enumerate_supported_sizes()?;
        let mut best = self.preferred_size;
        let mut best_dist = u32::MAX;
        for candidate in sizes {
            let dist = candidate.abs_diff(requested);
            if dist < best_dist || (dist == best_dist && candidate < best) {
                best_dist = dist;
                best = candidate;
            }
        }
        Ok(best)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AsioHotSwitchPolicy {
    pub max_drain_callbacks: u32,
    pub allow_non_power_of_two: bool,
    pub require_mute_fade_on_switch: bool,
    pub max_consecutive_overloads: u32,
    pub max_consecutive_duplicate_flips: u32,
    pub require_time_info_for_transport_sync: bool,
    pub max_time_code_jump_samples: u64,
}

impl Default for AsioHotSwitchPolicy {
    fn default() -> Self {
        Self {
            max_drain_callbacks: 2,
            allow_non_power_of_two: true,
            require_mute_fade_on_switch: true,
            max_consecutive_overloads: 3,
            max_consecutive_duplicate_flips: 0,
            require_time_info_for_transport_sync: true,
            max_time_code_jump_samples: 4_096,
        }
    }
}

impl AsioHotSwitchPolicy {
    pub fn validate(&self) -> Result<(), AsioBufferSwitchError> {
        if self.max_drain_callbacks == 0 || self.max_drain_callbacks > 64 {
            return Err(AsioBufferSwitchError::InvalidPolicy {
                field: String::from("排空回调次数上限必须在 1 到 64 之间"),
            });
        }
        if self.max_consecutive_overloads == 0 {
            return Err(AsioBufferSwitchError::InvalidPolicy {
                field: String::from("连续过载容忍上限必须大于 0"),
            });
        }
        if self.max_time_code_jump_samples == 0 {
            return Err(AsioBufferSwitchError::InvalidPolicy {
                field: String::from("采样位置最大允许跳变必须大于 0"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AsioLatencyPair {
    pub input_frames: u32,
    pub output_frames: u32,
}

impl AsioLatencyPair {
    pub fn validate(&self, buffer_size: u32) -> Result<(), AsioBufferSwitchError> {
        if buffer_size == 0 || self.output_frames < buffer_size {
            return Err(AsioBufferSwitchError::InvalidLatencyPair {
                input_frames: self.input_frames,
                output_frames: self.output_frames,
                buffer_size,
            });
        }
        Ok(())
    }

    pub fn round_trip_frames(self) -> u32 {
        self.input_frames.saturating_add(self.output_frames)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsioDriverMessage {
    ResetRequest,
    BufferSizeChange {
        requested_size: u32,
        host_supports_hot_change: bool,
    },
    ResyncRequest,
    LatenciesChanged(AsioLatencyPair),
    Overload,
    SampleRateDidChange(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AsioSwitchState {
    Stopped,
    Running {
        buffer_size: u32,
        sample_rate_hz: u32,
    },
    PendingHotSwitch {
        current_size: u32,
        target_size: u32,
        sample_rate_hz: u32,
        require_full_reset: bool,
    },
    Draining {
        current_size: u32,
        target_size: u32,
        sample_rate_hz: u32,
        remaining_callbacks: u32,
        require_full_reset: bool,
    },
    ReallocatingBuffers {
        target_size: u32,
        sample_rate_hz: u32,
        require_full_reset: bool,
    },
    Faulted {
        reason: String,
    },
}

impl AsioSwitchState {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Stopped => "已停止",
            Self::Running { .. } => "运行中",
            Self::PendingHotSwitch { .. } => "待执行热切缓冲区",
            Self::Draining { .. } => "排空回调中",
            Self::ReallocatingBuffers { .. } => "重建缓冲区中",
            Self::Faulted { .. } => "故障停机",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AsioTimeInfoSnapshot {
    pub raw_info_flags: u32,
    pub raw_time_code_flags: u32,
    pub system_time_ns: u64,
    pub sample_position: u64,
    pub sample_rate_hz: f64,
    pub speed_ratio: f64,
    pub time_code_samples: u64,
    pub time_code_speed: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AsioTimeInfoAudit {
    pub info_flags: BTreeSet<AsioTimeInfoFlag>,
    pub time_code_flags: BTreeSet<AsioTimeCodeFlag>,
    pub sample_delta: Option<u64>,
    pub system_delta_ns: Option<u64>,
    pub requires_resync: bool,
    pub requires_sample_rate_reconfig: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeInfoBaseline {
    pub last_system_time_ns: Option<u64>,
    pub last_sample_position: Option<u64>,
}

impl Default for TimeInfoBaseline {
    fn default() -> Self {
        Self {
            last_system_time_ns: None,
            last_sample_position: None,
        }
    }
}

pub fn validate_time_info(
    snapshot: &AsioTimeInfoSnapshot,
    session_sample_rate_hz: u32,
    active_buffer_size: u32,
    policy: &AsioHotSwitchPolicy,
    baseline: &mut TimeInfoBaseline,
) -> Result<AsioTimeInfoAudit, AsioBufferSwitchError> {
    let info_flags = AsioTimeInfoFlag::parse_raw(snapshot.raw_info_flags)?;
    let time_code_flags = AsioTimeCodeFlag::parse_raw(snapshot.raw_time_code_flags)?;

    if policy.require_time_info_for_transport_sync {
        let mut missing = BTreeSet::new();
        if !info_flags.contains(&AsioTimeInfoFlag::SystemTimeValid) {
            missing.insert(AsioTimeInfoFlag::SystemTimeValid);
        }
        if !info_flags.contains(&AsioTimeInfoFlag::SamplePositionValid) {
            missing.insert(AsioTimeInfoFlag::SamplePositionValid);
        }
        if !missing.is_empty() {
            return Err(AsioBufferSwitchError::MissingRequiredTimeInfoForSync {
                missing_flags: missing,
            });
        }
    }

    let mut warnings = Vec::new();
    let mut system_delta_ns = None;
    let mut sample_delta = None;
    let mut requires_resync = false;
    let mut requires_sample_rate_reconfig = false;

    if info_flags.contains(&AsioTimeInfoFlag::SystemTimeValid) {
        if snapshot.system_time_ns == 0 {
            return Err(AsioBufferSwitchError::InvalidSystemTime {
                previous_ns: baseline.last_system_time_ns,
                current_ns: snapshot.system_time_ns,
            });
        }
        if let Some(prev_ns) = baseline.last_system_time_ns {
            if snapshot.system_time_ns < prev_ns {
                return Err(AsioBufferSwitchError::InvalidSystemTime {
                    previous_ns: Some(prev_ns),
                    current_ns: snapshot.system_time_ns,
                });
            }
            system_delta_ns = Some(snapshot.system_time_ns - prev_ns);
        }
    }

    if info_flags.contains(&AsioTimeInfoFlag::SamplePositionValid) {
        if let Some(prev_samples) = baseline.last_sample_position {
            if snapshot.sample_position < prev_samples {
                return Err(AsioBufferSwitchError::InvalidSamplePosition {
                    previous_samples: Some(prev_samples),
                    current_samples: snapshot.sample_position,
                });
            }
            let delta = snapshot.sample_position - prev_samples;
            if delta > policy.max_time_code_jump_samples {
                return Err(AsioBufferSwitchError::SamplePositionJumpExceeded {
                    delta_samples: delta,
                    max_allowed_samples: policy.max_time_code_jump_samples,
                });
            }
            if active_buffer_size > 0 && delta != u64::from(active_buffer_size) {
                requires_resync = true;
                warnings.push(format!(
                    "采样位置步进 {} 与当前缓冲区 {} 不一致，建议触发时钟重同步",
                    delta, active_buffer_size
                ));
            }
            sample_delta = Some(delta);
        }
    }

    if info_flags.contains(&AsioTimeInfoFlag::SampleRateValid) {
        if !snapshot.sample_rate_hz.is_finite()
            || snapshot.sample_rate_hz < MIN_VALID_SAMPLE_RATE_HZ
            || snapshot.sample_rate_hz > MAX_VALID_SAMPLE_RATE_HZ
        {
            return Err(AsioBufferSwitchError::InvalidSampleRate {
                sample_rate_hz: snapshot.sample_rate_hz,
            });
        }
        let diff = (snapshot.sample_rate_hz - f64::from(session_sample_rate_hz)).abs();
        if diff > SAMPLE_RATE_TOLERANCE_HZ {
            if info_flags.contains(&AsioTimeInfoFlag::SampleRateChanged) {
                requires_sample_rate_reconfig = true;
            } else {
                return Err(AsioBufferSwitchError::SampleRateMismatchWithoutChangeFlag {
                    session_rate_hz: session_sample_rate_hz,
                    reported_rate_hz: snapshot.sample_rate_hz,
                });
            }
        }
    } else if info_flags.contains(&AsioTimeInfoFlag::SampleRateChanged) {
        requires_sample_rate_reconfig = true;
    }

    if info_flags.contains(&AsioTimeInfoFlag::SpeedValid)
        && (!snapshot.speed_ratio.is_finite()
            || snapshot.speed_ratio < MIN_VALID_SPEED_RATIO
            || snapshot.speed_ratio > MAX_VALID_SPEED_RATIO)
    {
        return Err(AsioBufferSwitchError::InvalidSpeedRatio {
            speed_ratio: snapshot.speed_ratio,
        });
    }

    if info_flags.contains(&AsioTimeInfoFlag::ClockSourceChanged) {
        requires_resync = true;
        warnings.push(String::from("驱动上报外部时钟源已切换，建议重同步传输时钟"));
    }

    let has_tc_valid = time_code_flags.contains(&AsioTimeCodeFlag::TimeCodeValid);
    let has_dependent_tc = time_code_flags.contains(&AsioTimeCodeFlag::TimeCodeRunning)
        || time_code_flags.contains(&AsioTimeCodeFlag::TimeCodeReverse)
        || time_code_flags.contains(&AsioTimeCodeFlag::TimeCodeOnspeed)
        || time_code_flags.contains(&AsioTimeCodeFlag::TimeCodeStill)
        || time_code_flags.contains(&AsioTimeCodeFlag::TimeCodeSpeedValid);

    if has_dependent_tc && !has_tc_valid {
        return Err(AsioBufferSwitchError::DependentTimeCodeFlagsWithoutValid {
            raw_flags: snapshot.raw_time_code_flags,
        });
    }

    let tc_running = time_code_flags.contains(&AsioTimeCodeFlag::TimeCodeRunning);
    let tc_still = time_code_flags.contains(&AsioTimeCodeFlag::TimeCodeStill);
    let tc_reverse = time_code_flags.contains(&AsioTimeCodeFlag::TimeCodeReverse);

    if tc_running && tc_still {
        return Err(AsioBufferSwitchError::ConflictingTimeCodeState {
            raw_flags: snapshot.raw_time_code_flags,
        });
    }

    if time_code_flags.contains(&AsioTimeCodeFlag::TimeCodeSpeedValid) {
        if !snapshot.time_code_speed.is_finite() {
            return Err(AsioBufferSwitchError::InvalidTimeCodeSpeed {
                time_code_speed: snapshot.time_code_speed,
            });
        }
        if tc_still && snapshot.time_code_speed.abs() > f64::EPSILON {
            return Err(AsioBufferSwitchError::InvalidTimeCodeSpeed {
                time_code_speed: snapshot.time_code_speed,
            });
        }
        if tc_reverse && snapshot.time_code_speed > 0.0 {
            return Err(AsioBufferSwitchError::InvalidTimeCodeSpeed {
                time_code_speed: snapshot.time_code_speed,
            });
        }
        if tc_running && !tc_reverse && snapshot.time_code_speed < 0.0 {
            return Err(AsioBufferSwitchError::InvalidTimeCodeSpeed {
                time_code_speed: snapshot.time_code_speed,
            });
        }
    }

    if info_flags.contains(&AsioTimeInfoFlag::SystemTimeValid) {
        baseline.last_system_time_ns = Some(snapshot.system_time_ns);
    }
    if info_flags.contains(&AsioTimeInfoFlag::SamplePositionValid) {
        baseline.last_sample_position = Some(snapshot.sample_position);
    }

    Ok(AsioTimeInfoAudit {
        info_flags,
        time_code_flags,
        sample_delta,
        system_delta_ns,
        requires_resync,
        requires_sample_rate_reconfig,
        warnings,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoubleBufferFlipTracker {
    expected_next: Option<DoubleBufferIndex>,
    last_index: Option<DoubleBufferIndex>,
    switch_count: u64,
    consecutive_duplicates: u32,
    total_anomalies: u64,
    direct_process_count: u64,
    deferred_process_count: u64,
}

impl Default for DoubleBufferFlipTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl DoubleBufferFlipTracker {
    pub fn new() -> Self {
        Self {
            expected_next: None,
            last_index: None,
            switch_count: 0,
            consecutive_duplicates: 0,
            total_anomalies: 0,
            direct_process_count: 0,
            deferred_process_count: 0,
        }
    }

    pub fn record_switch(
        &mut self,
        raw_index: i32,
        direct_process: bool,
        max_consecutive_duplicates: u32,
    ) -> Result<DoubleBufferIndex, AsioBufferSwitchError> {
        let index = DoubleBufferIndex::from_raw(raw_index)?;
        if let Some(expected) = self.expected_next {
            if index != expected {
                self.consecutive_duplicates = self.consecutive_duplicates.saturating_add(1);
                self.total_anomalies = self.total_anomalies.saturating_add(1);
                if self.consecutive_duplicates > max_consecutive_duplicates {
                    return Err(AsioBufferSwitchError::DoubleBufferFlipSequenceBroken {
                        expected,
                        actual: index,
                        consecutive_duplicates: self.consecutive_duplicates,
                    });
                }
            } else {
                self.consecutive_duplicates = 0;
            }
        }
        self.last_index = Some(index);
        self.expected_next = Some(index.flipped());
        self.switch_count = self.switch_count.saturating_add(1);
        if direct_process {
            self.direct_process_count = self.direct_process_count.saturating_add(1);
        } else {
            self.deferred_process_count = self.deferred_process_count.saturating_add(1);
        }
        Ok(index)
    }

    pub fn reset_sequence(&mut self) {
        self.expected_next = None;
        self.last_index = None;
        self.consecutive_duplicates = 0;
    }

    pub fn expected_next(&self) -> Option<DoubleBufferIndex> {
        self.expected_next
    }

    pub fn last_index(&self) -> Option<DoubleBufferIndex> {
        self.last_index
    }

    pub fn switch_count(&self) -> u64 {
        self.switch_count
    }

    pub fn total_anomalies(&self) -> u64 {
        self.total_anomalies
    }

    pub fn direct_process_count(&self) -> u64 {
        self.direct_process_count
    }

    pub fn deferred_process_count(&self) -> u64 {
        self.deferred_process_count
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AsioCallbackDecision {
    pub buffer_index: DoubleBufferIndex,
    pub direct_process: bool,
    pub mute_output: bool,
    pub ready_for_reallocation: bool,
    pub time_audit: AsioTimeInfoAudit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioAuditEntry {
    pub sequence_id: u64,
    pub state_label: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioControllerSummary {
    pub state_label: String,
    pub active_buffer_size: u32,
    pub sample_rate_hz: u32,
    pub latencies: AsioLatencyPair,
    pub total_switches: u64,
    pub total_hot_switches_committed: u64,
    pub consecutive_overloads: u32,
    pub metrics: BTreeMap<String, u64>,
}

#[derive(Debug, Clone)]
pub struct AsioControlPanelBufferSwitchController {
    range: AsioBufferSizeRange,
    policy: AsioHotSwitchPolicy,
    state: AsioSwitchState,
    latencies: AsioLatencyPair,
    flip_tracker: DoubleBufferFlipTracker,
    time_baseline: TimeInfoBaseline,
    consecutive_overloads: u32,
    total_hot_switches_committed: u64,
    resync_requests: u64,
    audit_seq: u64,
    audit_log: BTreeMap<u64, AsioAuditEntry>,
}

impl AsioControlPanelBufferSwitchController {
    pub fn new(
        range: AsioBufferSizeRange,
        policy: AsioHotSwitchPolicy,
        initial_latencies: AsioLatencyPair,
    ) -> Result<Self, AsioBufferSwitchError> {
        range.validate()?;
        policy.validate()?;
        initial_latencies.validate(range.preferred_size)?;
        let mut controller = Self {
            range,
            policy,
            state: AsioSwitchState::Stopped,
            latencies: initial_latencies,
            flip_tracker: DoubleBufferFlipTracker::new(),
            time_baseline: TimeInfoBaseline::default(),
            consecutive_overloads: 0,
            total_hot_switches_committed: 0,
            resync_requests: 0,
            audit_seq: 0,
            audit_log: BTreeMap::new(),
        };
        controller.push_audit(format!(
            "初始化控制面板缓冲区热切控制器，首选缓冲区 {} 帧",
            range.preferred_size
        ));
        Ok(controller)
    }

    pub fn start(
        &mut self,
        buffer_size: u32,
        sample_rate_hz: u32,
    ) -> Result<(), AsioBufferSwitchError> {
        if !matches!(self.state, AsioSwitchState::Stopped) {
            return Err(AsioBufferSwitchError::InvalidStateTransition {
                from: String::from(self.state.label()),
                action: String::from("启动音频流"),
            });
        }
        self.validate_requested_buffer_size(buffer_size)?;
        validate_integer_sample_rate(sample_rate_hz)?;
        self.flip_tracker.reset_sequence();
        self.time_baseline = TimeInfoBaseline::default();
        self.consecutive_overloads = 0;
        self.state = AsioSwitchState::Running {
            buffer_size,
            sample_rate_hz,
        };
        self.push_audit(format!(
            "音频流启动：缓冲区 {} 帧，采样率 {} 赫兹",
            buffer_size, sample_rate_hz
        ));
        Ok(())
    }

    pub fn handle_driver_message(
        &mut self,
        message: AsioDriverMessage,
    ) -> Result<(), AsioBufferSwitchError> {
        match message {
            AsioDriverMessage::BufferSizeChange {
                requested_size,
                host_supports_hot_change,
            } => {
                self.validate_requested_buffer_size(requested_size)?;
                match self.state {
                    AsioSwitchState::Running {
                        buffer_size,
                        sample_rate_hz,
                    } => {
                        let require_full_reset = !host_supports_hot_change;
                        self.state = AsioSwitchState::PendingHotSwitch {
                            current_size: buffer_size,
                            target_size: requested_size,
                            sample_rate_hz,
                            require_full_reset,
                        };
                        self.push_audit(format!(
                            "收到控制面板缓冲区热切请求：{} -> {} 帧（需完整复位：{}）",
                            buffer_size,
                            requested_size,
                            if require_full_reset { "是" } else { "否" }
                        ));
                        Ok(())
                    }
                    _ => Err(AsioBufferSwitchError::InvalidStateTransition {
                        from: String::from(self.state.label()),
                        action: String::from("受理缓冲区热切请求"),
                    }),
                }
            }
            AsioDriverMessage::ResetRequest => match self.state {
                AsioSwitchState::Running {
                    buffer_size,
                    sample_rate_hz,
                } => {
                    self.state = AsioSwitchState::PendingHotSwitch {
                        current_size: buffer_size,
                        target_size: buffer_size,
                        sample_rate_hz,
                        require_full_reset: true,
                    };
                    self.push_audit(String::from("收到驱动完整复位请求，进入待切换状态"));
                    Ok(())
                }
                _ => Err(AsioBufferSwitchError::InvalidStateTransition {
                    from: String::from(self.state.label()),
                    action: String::from("受理驱动复位请求"),
                }),
            },
            AsioDriverMessage::ResyncRequest => {
                self.resync_requests = self.resync_requests.saturating_add(1);
                self.time_baseline = TimeInfoBaseline::default();
                self.push_audit(String::from(
                    "收到驱动重同步请求，已清空时间基准等待下一次回调",
                ));
                Ok(())
            }
            AsioDriverMessage::LatenciesChanged(new_latencies) => {
                let active_size = self
                    .active_buffer_size()
                    .unwrap_or(self.range.preferred_size);
                new_latencies.validate(active_size)?;
                self.latencies = new_latencies;
                self.push_audit(format!(
                    "更新驱动延迟：输入 {} 帧，输出 {} 帧",
                    new_latencies.input_frames, new_latencies.output_frames
                ));
                Ok(())
            }
            AsioDriverMessage::Overload => {
                self.consecutive_overloads = self.consecutive_overloads.saturating_add(1);
                self.push_audit(format!(
                    "驱动上报音频回调过载，当前连续次数 {}",
                    self.consecutive_overloads
                ));
                if self.consecutive_overloads >= self.policy.max_consecutive_overloads {
                    self.state = AsioSwitchState::Faulted {
                        reason: format!(
                            "连续过载达到上限 {} 次，自动进入故障停机保护",
                            self.policy.max_consecutive_overloads
                        ),
                    };
                }
                Ok(())
            }
            AsioDriverMessage::SampleRateDidChange(new_rate_hz) => {
                validate_integer_sample_rate(new_rate_hz)?;
                match self.state {
                    AsioSwitchState::Running { buffer_size, .. } => {
                        self.state = AsioSwitchState::PendingHotSwitch {
                            current_size: buffer_size,
                            target_size: buffer_size,
                            sample_rate_hz: new_rate_hz,
                            require_full_reset: true,
                        };
                        self.push_audit(format!(
                            "驱动上报采样率变更为 {} 赫兹，安排重建缓冲区",
                            new_rate_hz
                        ));
                        Ok(())
                    }
                    _ => Err(AsioBufferSwitchError::InvalidStateTransition {
                        from: String::from(self.state.label()),
                        action: String::from("受理采样率变更"),
                    }),
                }
            }
        }
    }

    pub fn begin_drain(&mut self) -> Result<(), AsioBufferSwitchError> {
        match self.state {
            AsioSwitchState::PendingHotSwitch {
                current_size,
                target_size,
                sample_rate_hz,
                require_full_reset,
            } => {
                self.state = AsioSwitchState::Draining {
                    current_size,
                    target_size,
                    sample_rate_hz,
                    remaining_callbacks: self.policy.max_drain_callbacks,
                    require_full_reset,
                };
                self.push_audit(format!(
                    "开始排空当前缓冲区回调，计划排空 {} 次",
                    self.policy.max_drain_callbacks
                ));
                Ok(())
            }
            _ => Err(AsioBufferSwitchError::InvalidStateTransition {
                from: String::from(self.state.label()),
                action: String::from("开始排空回调"),
            }),
        }
    }

    pub fn on_buffer_switch_time_info(
        &mut self,
        raw_double_buffer_index: i32,
        direct_process: bool,
        time_info: &AsioTimeInfoSnapshot,
    ) -> Result<AsioCallbackDecision, AsioBufferSwitchError> {
        let (active_size, sample_rate_hz, draining_info) = match self.state {
            AsioSwitchState::Running {
                buffer_size,
                sample_rate_hz,
            } => (buffer_size, sample_rate_hz, None),
            AsioSwitchState::PendingHotSwitch {
                current_size,
                sample_rate_hz,
                ..
            } => (current_size, sample_rate_hz, None),
            AsioSwitchState::Draining {
                current_size,
                target_size,
                sample_rate_hz,
                remaining_callbacks,
                require_full_reset,
            } => (
                current_size,
                sample_rate_hz,
                Some((target_size, remaining_callbacks, require_full_reset)),
            ),
            _ => {
                return Err(AsioBufferSwitchError::InvalidStateTransition {
                    from: String::from(self.state.label()),
                    action: String::from("处理双缓冲切换回调"),
                });
            }
        };

        let buffer_index = self.flip_tracker.record_switch(
            raw_double_buffer_index,
            direct_process,
            self.policy.max_consecutive_duplicate_flips,
        )?;

        let time_audit = validate_time_info(
            time_info,
            sample_rate_hz,
            active_size,
            &self.policy,
            &mut self.time_baseline,
        )?;

        self.consecutive_overloads = 0;

        let mut mute_output = false;
        let mut ready_for_reallocation = false;

        if let Some((target_size, remaining, require_full_reset)) = draining_info {
            mute_output = self.policy.require_mute_fade_on_switch;
            if remaining <= 1 {
                self.state = AsioSwitchState::ReallocatingBuffers {
                    target_size,
                    sample_rate_hz,
                    require_full_reset,
                };
                ready_for_reallocation = true;
                self.push_audit(format!(
                    "排空完成，进入缓冲区重建阶段，目标大小 {} 帧",
                    target_size
                ));
            } else {
                self.state = AsioSwitchState::Draining {
                    current_size: active_size,
                    target_size,
                    sample_rate_hz,
                    remaining_callbacks: remaining - 1,
                    require_full_reset,
                };
            }
        } else if matches!(self.state, AsioSwitchState::PendingHotSwitch { .. }) {
            mute_output = self.policy.require_mute_fade_on_switch;
        }

        Ok(AsioCallbackDecision {
            buffer_index,
            direct_process,
            mute_output,
            ready_for_reallocation,
            time_audit,
        })
    }

    pub fn commit_buffer_reallocation(
        &mut self,
        new_latencies: AsioLatencyPair,
    ) -> Result<(), AsioBufferSwitchError> {
        match self.state {
            AsioSwitchState::ReallocatingBuffers {
                target_size,
                sample_rate_hz,
                ..
            } => {
                new_latencies.validate(target_size)?;
                self.latencies = new_latencies;
                self.flip_tracker.reset_sequence();
                self.time_baseline = TimeInfoBaseline::default();
                self.total_hot_switches_committed =
                    self.total_hot_switches_committed.saturating_add(1);
                self.state = AsioSwitchState::Running {
                    buffer_size: target_size,
                    sample_rate_hz,
                };
                self.push_audit(format!(
                    "完成缓冲区热切提交：新缓冲区 {} 帧，延迟 {}/{} 帧",
                    target_size, new_latencies.input_frames, new_latencies.output_frames
                ));
                Ok(())
            }
            _ => Err(AsioBufferSwitchError::InvalidStateTransition {
                from: String::from(self.state.label()),
                action: String::from("提交缓冲区重建结果"),
            }),
        }
    }

    pub fn stop(&mut self) {
        self.flip_tracker.reset_sequence();
        self.time_baseline = TimeInfoBaseline::default();
        self.consecutive_overloads = 0;
        self.state = AsioSwitchState::Stopped;
        self.push_audit(String::from("停止音频流并重置双缓冲与时间基准"));
    }

    pub fn recover_from_fault(&mut self) -> Result<(), AsioBufferSwitchError> {
        if !matches!(self.state, AsioSwitchState::Faulted { .. }) {
            return Err(AsioBufferSwitchError::InvalidStateTransition {
                from: String::from(self.state.label()),
                action: String::from("从故障状态恢复"),
            });
        }
        self.stop();
        Ok(())
    }

    pub fn state(&self) -> &AsioSwitchState {
        &self.state
    }

    pub fn flip_tracker(&self) -> &DoubleBufferFlipTracker {
        &self.flip_tracker
    }

    pub fn audit_log(&self) -> &BTreeMap<u64, AsioAuditEntry> {
        &self.audit_log
    }

    pub fn active_buffer_size(&self) -> Option<u32> {
        match self.state {
            AsioSwitchState::Running { buffer_size, .. } => Some(buffer_size),
            AsioSwitchState::PendingHotSwitch { current_size, .. } => Some(current_size),
            AsioSwitchState::Draining { current_size, .. } => Some(current_size),
            AsioSwitchState::ReallocatingBuffers { target_size, .. } => Some(target_size),
            AsioSwitchState::Stopped | AsioSwitchState::Faulted { .. } => None,
        }
    }

    pub fn status_summary(&self) -> AsioControllerSummary {
        let (active_buffer_size, sample_rate_hz) = match self.state {
            AsioSwitchState::Running {
                buffer_size,
                sample_rate_hz,
            } => (buffer_size, sample_rate_hz),
            AsioSwitchState::PendingHotSwitch {
                current_size,
                sample_rate_hz,
                ..
            } => (current_size, sample_rate_hz),
            AsioSwitchState::Draining {
                current_size,
                sample_rate_hz,
                ..
            } => (current_size, sample_rate_hz),
            AsioSwitchState::ReallocatingBuffers {
                target_size,
                sample_rate_hz,
                ..
            } => (target_size, sample_rate_hz),
            AsioSwitchState::Stopped | AsioSwitchState::Faulted { .. } => {
                (self.range.preferred_size, 0)
            }
        };

        let mut metrics = BTreeMap::new();
        metrics.insert(
            String::from("总回调切换次数"),
            self.flip_tracker.switch_count(),
        );
        metrics.insert(
            String::from("直接处理次数"),
            self.flip_tracker.direct_process_count(),
        );
        metrics.insert(
            String::from("延迟处理次数"),
            self.flip_tracker.deferred_process_count(),
        );
        metrics.insert(
            String::from("翻转异常次数"),
            self.flip_tracker.total_anomalies(),
        );
        metrics.insert(
            String::from("已完成热切次数"),
            self.total_hot_switches_committed,
        );
        metrics.insert(String::from("重同步请求次数"), self.resync_requests);

        AsioControllerSummary {
            state_label: String::from(self.state.label()),
            active_buffer_size,
            sample_rate_hz,
            latencies: self.latencies,
            total_switches: self.flip_tracker.switch_count(),
            total_hot_switches_committed: self.total_hot_switches_committed,
            consecutive_overloads: self.consecutive_overloads,
            metrics,
        }
    }

    fn validate_requested_buffer_size(&self, requested: u32) -> Result<(), AsioBufferSwitchError> {
        if !self.range.is_supported_size(requested) {
            return Err(AsioBufferSwitchError::UnsupportedBufferSize {
                requested,
                min_size: self.range.min_size,
                max_size: self.range.max_size,
                granularity: self.range.granularity,
            });
        }
        if !self.policy.allow_non_power_of_two && !requested.is_power_of_two() {
            return Err(AsioBufferSwitchError::NonPowerOfTwoDisallowed { requested });
        }
        Ok(())
    }

    fn push_audit(&mut self, detail: String) {
        self.audit_seq = self.audit_seq.saturating_add(1);
        let entry = AsioAuditEntry {
            sequence_id: self.audit_seq,
            state_label: String::from(self.state.label()),
            detail,
        };
        self.audit_log.insert(self.audit_seq, entry);
    }
}

fn validate_integer_sample_rate(sample_rate_hz: u32) -> Result<(), AsioBufferSwitchError> {
    let rate = f64::from(sample_rate_hz);
    if !(MIN_VALID_SAMPLE_RATE_HZ..=MAX_VALID_SAMPLE_RATE_HZ).contains(&rate) {
        return Err(AsioBufferSwitchError::InvalidSampleRate {
            sample_rate_hz: rate,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
