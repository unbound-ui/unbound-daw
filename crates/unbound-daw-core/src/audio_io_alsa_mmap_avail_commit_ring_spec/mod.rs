use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_CHANNELS: u32 = 256;
const MAX_SAMPLE_WIDTH_BYTES: u32 = 8;
const MAX_AUDIT_ENTRIES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StreamDirection {
    Playback,
    Capture,
}

impl fmt::Display for StreamDirection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Playback => f.write_str("播放"),
            Self::Capture => f.write_str("录制"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MmapAccessMode {
    Interleaved,
    NonInterleaved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XrunPolicy {
    ReportAndHalt,
    AutoRecoverSilence,
    AutoRecoverDrop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingState {
    Open,
    Setup,
    Prepared,
    Running,
    Paused,
    Xrun,
    Draining,
    Disconnected,
}

impl fmt::Display for RingState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open => f.write_str("已打开"),
            Self::Setup => f.write_str("已配置"),
            Self::Prepared => f.write_str("已就绪"),
            Self::Running => f.write_str("运行中"),
            Self::Paused => f.write_str("已暂停"),
            Self::Xrun => f.write_str("欠载或溢出"),
            Self::Draining => f.write_str("排空中"),
            Self::Disconnected => f.write_str("已断开"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlsaMmapRingConfig {
    pub direction: StreamDirection,
    pub access_mode: MmapAccessMode,
    pub channels: u32,
    pub buffer_size: u64,
    pub period_size: u64,
    pub boundary: u64,
    pub start_threshold: u64,
    pub stop_threshold: u64,
    pub silence_threshold: u64,
    pub silence_size: u64,
    pub xrun_policy: XrunPolicy,
}

impl AlsaMmapRingConfig {
    pub fn default_playback(
        channels: u32,
        buffer_size: u64,
        period_size: u64,
    ) -> Result<Self, AlsaMmapError> {
        let boundary = compute_recommended_boundary(buffer_size, u64::MAX / 4)?;
        let config = Self {
            direction: StreamDirection::Playback,
            access_mode: MmapAccessMode::Interleaved,
            channels,
            buffer_size,
            period_size,
            boundary,
            start_threshold: period_size,
            stop_threshold: buffer_size,
            silence_threshold: 0,
            silence_size: 0,
            xrun_policy: XrunPolicy::ReportAndHalt,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn default_capture(
        channels: u32,
        buffer_size: u64,
        period_size: u64,
    ) -> Result<Self, AlsaMmapError> {
        let boundary = compute_recommended_boundary(buffer_size, u64::MAX / 4)?;
        let config = Self {
            direction: StreamDirection::Capture,
            access_mode: MmapAccessMode::Interleaved,
            channels,
            buffer_size,
            period_size,
            boundary,
            start_threshold: 1,
            stop_threshold: buffer_size,
            silence_threshold: 0,
            silence_size: 0,
            xrun_policy: XrunPolicy::ReportAndHalt,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), AlsaMmapError> {
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(AlsaMmapError::InvalidChannelCount {
                channels: self.channels,
            });
        }
        if self.buffer_size == 0 {
            return Err(AlsaMmapError::InvalidBufferSize {
                buffer_size: self.buffer_size,
            });
        }
        if self.period_size == 0 || self.period_size > self.buffer_size {
            return Err(AlsaMmapError::InvalidPeriodSize {
                period_size: self.period_size,
                buffer_size: self.buffer_size,
            });
        }
        let min_boundary = self
            .buffer_size
            .checked_mul(2)
            .ok_or(AlsaMmapError::ArithmeticOverflow)?;
        if self.boundary < min_boundary || !self.boundary.is_multiple_of(self.buffer_size) {
            return Err(AlsaMmapError::InvalidBoundary {
                boundary: self.boundary,
                buffer_size: self.buffer_size,
            });
        }
        if self.start_threshold > self.boundary {
            return Err(AlsaMmapError::InvalidThreshold {
                name: "启动阈值",
                value: self.start_threshold,
                limit: self.boundary,
            });
        }
        if self.stop_threshold == 0 || self.stop_threshold > self.boundary {
            return Err(AlsaMmapError::InvalidThreshold {
                name: "停止阈值",
                value: self.stop_threshold,
                limit: self.boundary,
            });
        }
        if self.silence_threshold > self.buffer_size {
            return Err(AlsaMmapError::InvalidThreshold {
                name: "静音阈值",
                value: self.silence_threshold,
                limit: self.buffer_size,
            });
        }
        if self.silence_size > self.boundary {
            return Err(AlsaMmapError::InvalidThreshold {
                name: "静音填充长度",
                value: self.silence_size,
                limit: self.boundary,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelAreaBinding {
    pub channel_index: u32,
    pub byte_offset: u64,
    pub byte_step: u64,
    pub sample_width_bytes: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MmapSlice {
    pub offset_frames: u64,
    pub frames: u64,
    pub wrapped_segment: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MmapTransferPlan {
    pub first: MmapSlice,
    pub second: Option<MmapSlice>,
    pub total_frames: u64,
    pub appl_ptr_before: u64,
    pub appl_ptr_after: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AvailSnapshot {
    pub avail_frames: u64,
    pub delay_frames: u64,
    pub hw_ptr: u64,
    pub appl_ptr: u64,
    pub state: RingState,
    pub xrun_detected: bool,
    pub hw_wrapped: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommitReceipt {
    pub committed_frames: u64,
    pub appl_ptr_after: u64,
    pub avail_after: u64,
    pub appl_wrapped: bool,
    pub auto_started: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuditAction {
    Prepared,
    Started,
    Paused,
    Resumed,
    Dropped,
    Draining,
    AvailUpdated,
    MmapBegan,
    MmapCommitted,
    XrunHalted,
    XrunRecovered,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RingAuditEntry {
    pub sequence: u64,
    pub action: AuditAction,
    pub hw_ptr: u64,
    pub appl_ptr: u64,
    pub frames: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RingMetrics {
    pub total_avail_updates: u64,
    pub total_commits: u64,
    pub total_committed_frames: u64,
    pub hw_wrap_count: u64,
    pub appl_wrap_count: u64,
    pub xrun_count: u64,
    pub recovery_count: u64,
    pub split_transfer_count: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AlsaMmapError {
    InvalidChannelCount {
        channels: u32,
    },
    InvalidBufferSize {
        buffer_size: u64,
    },
    InvalidPeriodSize {
        period_size: u64,
        buffer_size: u64,
    },
    InvalidBoundary {
        boundary: u64,
        buffer_size: u64,
    },
    InvalidThreshold {
        name: &'static str,
        value: u64,
        limit: u64,
    },
    InvalidState {
        current: RingState,
        expected: &'static str,
    },
    HwPtrOutOfRange {
        hw_ptr: u64,
        boundary: u64,
    },
    CommitFramesInvalid {
        frames: u64,
    },
    CommitExceedsAvailable {
        requested: u64,
        available: u64,
    },
    MmapBeginNotActive,
    MmapBeginAlreadyActive {
        pending_frames: u64,
    },
    CommitSizeMismatch {
        expected: u64,
        actual: u64,
    },
    ArithmeticOverflow,
    XrunOccurred {
        direction: StreamDirection,
        shortfall_frames: u64,
    },
    DuplicateChannelBinding {
        channel_index: u32,
    },
    InvalidChannelIndex {
        channel_index: u32,
        total_channels: u32,
    },
    InvalidSampleWidth {
        width_bytes: u32,
    },
}

impl fmt::Display for AlsaMmapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannelCount { channels } => {
                write!(f, "声道数无效：{channels}，允许范围为 1 至 {MAX_CHANNELS}")
            }
            Self::InvalidBufferSize { buffer_size } => {
                write!(f, "环形缓冲区大小无效：{buffer_size}，必须大于 0")
            }
            Self::InvalidPeriodSize {
                period_size,
                buffer_size,
            } => {
                write!(
                    f,
                    "周期大小无效：{period_size}，必须大于 0 且不超过缓冲区大小 {buffer_size}"
                )
            }
            Self::InvalidBoundary {
                boundary,
                buffer_size,
            } => {
                write!(
                    f,
                    "指针回绕边界无效：{boundary}，必须为缓冲区大小 {buffer_size} 的整数倍且至少为其两倍"
                )
            }
            Self::InvalidThreshold { name, value, limit } => {
                write!(f, "{name}无效：{value}，超出允许上限 {limit}")
            }
            Self::InvalidState { current, expected } => {
                write!(
                    f,
                    "当前流状态为{current}，不符合操作要求（期望：{expected}）"
                )
            }
            Self::HwPtrOutOfRange { hw_ptr, boundary } => {
                write!(f, "硬件指针超出回绕边界：{hw_ptr} >= {boundary}")
            }
            Self::CommitFramesInvalid { frames } => {
                write!(f, "请求提交或映射的帧数无效：{frames}，必须大于 0")
            }
            Self::CommitExceedsAvailable {
                requested,
                available,
            } => {
                write!(f, "请求帧数 {requested} 超过当前可用帧数 {available}")
            }
            Self::MmapBeginNotActive => f.write_str("当前没有已激活的内存映射事务，无法执行提交"),
            Self::MmapBeginAlreadyActive { pending_frames } => {
                write!(
                    f,
                    "已有未提交的内存映射事务（待提交 {pending_frames} 帧），请先提交"
                )
            }
            Self::CommitSizeMismatch { expected, actual } => {
                write!(f, "提交帧数 {actual} 超过映射申请上限 {expected}")
            }
            Self::ArithmeticOverflow => f.write_str("环形缓冲区指针计算发生算术溢出"),
            Self::XrunOccurred {
                direction,
                shortfall_frames,
            } => {
                write!(
                    f,
                    "{direction}流发生欠载或溢出，差额帧数：{shortfall_frames}"
                )
            }
            Self::DuplicateChannelBinding { channel_index } => {
                write!(f, "声道 {channel_index} 的内存映射区域已绑定，禁止重复注册")
            }
            Self::InvalidChannelIndex {
                channel_index,
                total_channels,
            } => {
                write!(
                    f,
                    "声道索引越界：{channel_index}，总声道数为 {total_channels}"
                )
            }
            Self::InvalidSampleWidth { width_bytes } => {
                write!(
                    f,
                    "采样位宽字节数无效：{width_bytes}，允许范围为 1 至 {MAX_SAMPLE_WIDTH_BYTES}"
                )
            }
        }
    }
}

impl Error for AlsaMmapError {}

pub fn compute_recommended_boundary(
    buffer_size: u64,
    max_limit: u64,
) -> Result<u64, AlsaMmapError> {
    if buffer_size == 0 {
        return Err(AlsaMmapError::InvalidBufferSize { buffer_size });
    }
    let min_boundary = buffer_size
        .checked_mul(2)
        .ok_or(AlsaMmapError::ArithmeticOverflow)?;
    if max_limit < min_boundary {
        return Err(AlsaMmapError::InvalidBoundary {
            boundary: max_limit,
            buffer_size,
        });
    }
    let multiplier = max_limit / buffer_size;
    buffer_size
        .checked_mul(multiplier)
        .ok_or(AlsaMmapError::ArithmeticOverflow)
}

pub fn modular_distance(from_ptr: u64, to_ptr: u64, boundary: u64) -> u64 {
    if to_ptr >= from_ptr {
        to_ptr - from_ptr
    } else {
        (boundary - from_ptr) + to_ptr
    }
}

pub fn advance_ptr(ptr: u64, frames: u64, boundary: u64) -> Result<(u64, bool), AlsaMmapError> {
    let step = frames % boundary;
    let total = u128::from(ptr)
        .checked_add(u128::from(step))
        .ok_or(AlsaMmapError::ArithmeticOverflow)?;
    let boundary_u128 = u128::from(boundary);
    if total >= boundary_u128 {
        let wrapped =
            u64::try_from(total - boundary_u128).map_err(|_| AlsaMmapError::ArithmeticOverflow)?;
        Ok((wrapped, true))
    } else {
        let next = u64::try_from(total).map_err(|_| AlsaMmapError::ArithmeticOverflow)?;
        Ok((next, false))
    }
}

pub struct AlsaMmapRingSpec {
    config: AlsaMmapRingConfig,
    state: RingState,
    hw_ptr: u64,
    appl_ptr: u64,
    pending_begin: Option<MmapTransferPlan>,
    channel_bindings: BTreeMap<u32, ChannelAreaBinding>,
    observed_wrap_epochs: BTreeSet<u64>,
    metrics: RingMetrics,
    audit_log: Vec<RingAuditEntry>,
    next_seq: u64,
}

impl AlsaMmapRingSpec {
    pub fn new(config: AlsaMmapRingConfig) -> Result<Self, AlsaMmapError> {
        config.validate()?;
        Ok(Self {
            config,
            state: RingState::Setup,
            hw_ptr: 0,
            appl_ptr: 0,
            pending_begin: None,
            channel_bindings: BTreeMap::new(),
            observed_wrap_epochs: BTreeSet::new(),
            metrics: RingMetrics::default(),
            audit_log: Vec::new(),
            next_seq: 1,
        })
    }

    pub fn config(&self) -> &AlsaMmapRingConfig {
        &self.config
    }

    pub fn state(&self) -> RingState {
        self.state
    }

    pub fn hw_ptr(&self) -> u64 {
        self.hw_ptr
    }

    pub fn appl_ptr(&self) -> u64 {
        self.appl_ptr
    }

    pub fn metrics(&self) -> &RingMetrics {
        &self.metrics
    }

    pub fn audit_log(&self) -> &[RingAuditEntry] {
        &self.audit_log
    }

    pub fn channel_bindings(&self) -> &BTreeMap<u32, ChannelAreaBinding> {
        &self.channel_bindings
    }

    pub fn has_pending_begin(&self) -> bool {
        self.pending_begin.is_some()
    }

    pub fn observed_wrap_epochs(&self) -> &BTreeSet<u64> {
        &self.observed_wrap_epochs
    }

    pub fn bind_channel_area(&mut self, binding: ChannelAreaBinding) -> Result<(), AlsaMmapError> {
        if binding.channel_index >= self.config.channels {
            return Err(AlsaMmapError::InvalidChannelIndex {
                channel_index: binding.channel_index,
                total_channels: self.config.channels,
            });
        }
        if binding.sample_width_bytes == 0 || binding.sample_width_bytes > MAX_SAMPLE_WIDTH_BYTES {
            return Err(AlsaMmapError::InvalidSampleWidth {
                width_bytes: binding.sample_width_bytes,
            });
        }
        if self.channel_bindings.contains_key(&binding.channel_index) {
            return Err(AlsaMmapError::DuplicateChannelBinding {
                channel_index: binding.channel_index,
            });
        }
        self.channel_bindings.insert(binding.channel_index, binding);
        Ok(())
    }

    pub fn prepare(&mut self) -> Result<(), AlsaMmapError> {
        match self.state {
            RingState::Setup | RingState::Prepared | RingState::Xrun | RingState::Draining => {
                self.hw_ptr = 0;
                self.appl_ptr = 0;
                self.pending_begin = None;
                self.state = RingState::Prepared;
                self.record_audit(AuditAction::Prepared, 0);
                Ok(())
            }
            current => Err(AlsaMmapError::InvalidState {
                current,
                expected: "已配置、已就绪、欠载或溢出或排空中",
            }),
        }
    }

    pub fn start(&mut self) -> Result<(), AlsaMmapError> {
        if self.state != RingState::Prepared {
            return Err(AlsaMmapError::InvalidState {
                current: self.state,
                expected: "已就绪",
            });
        }
        self.state = RingState::Running;
        self.record_audit(AuditAction::Started, 0);
        Ok(())
    }

    pub fn pause(&mut self, enable: bool) -> Result<(), AlsaMmapError> {
        if enable {
            if self.state != RingState::Running {
                return Err(AlsaMmapError::InvalidState {
                    current: self.state,
                    expected: "运行中",
                });
            }
            self.state = RingState::Paused;
            self.record_audit(AuditAction::Paused, 0);
            Ok(())
        } else {
            if self.state != RingState::Paused {
                return Err(AlsaMmapError::InvalidState {
                    current: self.state,
                    expected: "已暂停",
                });
            }
            self.state = RingState::Running;
            self.record_audit(AuditAction::Resumed, 0);
            Ok(())
        }
    }

    pub fn drain(&mut self) -> Result<(), AlsaMmapError> {
        if self.state != RingState::Running && self.state != RingState::Prepared {
            return Err(AlsaMmapError::InvalidState {
                current: self.state,
                expected: "运行中或已就绪",
            });
        }
        self.state = RingState::Draining;
        self.record_audit(AuditAction::Draining, 0);
        Ok(())
    }

    pub fn drop_stream(&mut self) -> Result<(), AlsaMmapError> {
        if self.state == RingState::Disconnected {
            return Err(AlsaMmapError::InvalidState {
                current: self.state,
                expected: "非断开状态",
            });
        }
        self.pending_begin = None;
        self.state = RingState::Setup;
        self.hw_ptr = 0;
        self.appl_ptr = 0;
        self.record_audit(AuditAction::Dropped, 0);
        Ok(())
    }

    pub fn current_avail(&self) -> u64 {
        let boundary = self.config.boundary;
        match self.config.direction {
            StreamDirection::Playback => {
                let hw_plus_buf = (u128::from(self.hw_ptr) + u128::from(self.config.buffer_size))
                    % u128::from(boundary);
                let hw_plus_buf_u64 = match u64::try_from(hw_plus_buf) {
                    Ok(v) => v,
                    Err(_) => return 0,
                };
                modular_distance(self.appl_ptr, hw_plus_buf_u64, boundary)
            }
            StreamDirection::Capture => modular_distance(self.appl_ptr, self.hw_ptr, boundary),
        }
    }

    pub fn current_delay(&self) -> u64 {
        let boundary = self.config.boundary;
        match self.config.direction {
            StreamDirection::Playback => modular_distance(self.hw_ptr, self.appl_ptr, boundary),
            StreamDirection::Capture => modular_distance(self.appl_ptr, self.hw_ptr, boundary),
        }
    }

    pub fn avail_update(&mut self, new_hw_ptr: u64) -> Result<AvailSnapshot, AlsaMmapError> {
        if new_hw_ptr >= self.config.boundary {
            return Err(AlsaMmapError::HwPtrOutOfRange {
                hw_ptr: new_hw_ptr,
                boundary: self.config.boundary,
            });
        }
        if self.state == RingState::Disconnected || self.state == RingState::Open {
            return Err(AlsaMmapError::InvalidState {
                current: self.state,
                expected: "已配置、已就绪、运行中、已暂停或排空中",
            });
        }

        let old_hw_ptr = self.hw_ptr;
        let hw_wrapped = new_hw_ptr < old_hw_ptr
            && modular_distance(old_hw_ptr, new_hw_ptr, self.config.boundary)
                <= self.config.boundary / 2;
        self.hw_ptr = new_hw_ptr;
        self.metrics.total_avail_updates = self
            .metrics
            .total_avail_updates
            .checked_add(1)
            .ok_or(AlsaMmapError::ArithmeticOverflow)?;
        if hw_wrapped {
            self.metrics.hw_wrap_count = self
                .metrics
                .hw_wrap_count
                .checked_add(1)
                .ok_or(AlsaMmapError::ArithmeticOverflow)?;
            self.observed_wrap_epochs.insert(self.metrics.hw_wrap_count);
        }

        let avail = self.current_avail();
        let delay = self.current_delay();
        let xrun_detected = self.is_xrun(avail);
        if xrun_detected {
            let shortfall = avail.saturating_sub(self.config.buffer_size);
            self.metrics.xrun_count = self
                .metrics
                .xrun_count
                .checked_add(1)
                .ok_or(AlsaMmapError::ArithmeticOverflow)?;
            match self.config.xrun_policy {
                XrunPolicy::ReportAndHalt => {
                    self.state = RingState::Xrun;
                    self.pending_begin = None;
                    self.record_audit(AuditAction::XrunHalted, shortfall);
                    return Err(AlsaMmapError::XrunOccurred {
                        direction: self.config.direction,
                        shortfall_frames: shortfall,
                    });
                }
                XrunPolicy::AutoRecoverSilence | XrunPolicy::AutoRecoverDrop => {
                    self.hw_ptr = 0;
                    self.appl_ptr = 0;
                    self.pending_begin = None;
                    self.state = RingState::Prepared;
                    self.metrics.recovery_count = self
                        .metrics
                        .recovery_count
                        .checked_add(1)
                        .ok_or(AlsaMmapError::ArithmeticOverflow)?;
                    self.record_audit(AuditAction::XrunRecovered, shortfall);
                    return Ok(AvailSnapshot {
                        avail_frames: self.current_avail(),
                        delay_frames: self.current_delay(),
                        hw_ptr: self.hw_ptr,
                        appl_ptr: self.appl_ptr,
                        state: self.state,
                        xrun_detected: true,
                        hw_wrapped,
                    });
                }
            }
        }

        self.record_audit(AuditAction::AvailUpdated, avail);
        Ok(AvailSnapshot {
            avail_frames: avail,
            delay_frames: delay,
            hw_ptr: self.hw_ptr,
            appl_ptr: self.appl_ptr,
            state: self.state,
            xrun_detected: false,
            hw_wrapped,
        })
    }

    pub fn mmap_begin(&mut self, requested_frames: u64) -> Result<MmapTransferPlan, AlsaMmapError> {
        if let Some(pending) = self.pending_begin {
            return Err(AlsaMmapError::MmapBeginAlreadyActive {
                pending_frames: pending.total_frames,
            });
        }
        if requested_frames == 0 {
            return Err(AlsaMmapError::CommitFramesInvalid { frames: 0 });
        }
        match self.state {
            RingState::Prepared | RingState::Running | RingState::Draining => {}
            current => {
                return Err(AlsaMmapError::InvalidState {
                    current,
                    expected: "已就绪、运行中或排空中",
                });
            }
        }
        let avail = self.current_avail();
        if avail == 0 || requested_frames > avail {
            return Err(AlsaMmapError::CommitExceedsAvailable {
                requested: requested_frames,
                available: avail,
            });
        }

        let offset = self.appl_ptr % self.config.buffer_size;
        let contiguous = self.config.buffer_size - offset;
        let (first, second) = if requested_frames <= contiguous {
            (
                MmapSlice {
                    offset_frames: offset,
                    frames: requested_frames,
                    wrapped_segment: false,
                },
                None,
            )
        } else {
            let tail = requested_frames - contiguous;
            self.metrics.split_transfer_count = self
                .metrics
                .split_transfer_count
                .checked_add(1)
                .ok_or(AlsaMmapError::ArithmeticOverflow)?;
            (
                MmapSlice {
                    offset_frames: offset,
                    frames: contiguous,
                    wrapped_segment: false,
                },
                Some(MmapSlice {
                    offset_frames: 0,
                    frames: tail,
                    wrapped_segment: true,
                }),
            )
        };

        let (appl_ptr_after, _) =
            advance_ptr(self.appl_ptr, requested_frames, self.config.boundary)?;
        let plan = MmapTransferPlan {
            first,
            second,
            total_frames: requested_frames,
            appl_ptr_before: self.appl_ptr,
            appl_ptr_after,
        };
        self.pending_begin = Some(plan);
        self.record_audit(AuditAction::MmapBegan, requested_frames);
        Ok(plan)
    }

    pub fn mmap_commit(&mut self, committed_frames: u64) -> Result<CommitReceipt, AlsaMmapError> {
        let pending = self
            .pending_begin
            .ok_or(AlsaMmapError::MmapBeginNotActive)?;
        if committed_frames > pending.total_frames {
            return Err(AlsaMmapError::CommitSizeMismatch {
                expected: pending.total_frames,
                actual: committed_frames,
            });
        }
        self.pending_begin = None;

        let (next_appl, appl_wrapped) =
            advance_ptr(self.appl_ptr, committed_frames, self.config.boundary)?;
        self.appl_ptr = next_appl;
        self.metrics.total_commits = self
            .metrics
            .total_commits
            .checked_add(1)
            .ok_or(AlsaMmapError::ArithmeticOverflow)?;
        self.metrics.total_committed_frames = self
            .metrics
            .total_committed_frames
            .checked_add(committed_frames)
            .ok_or(AlsaMmapError::ArithmeticOverflow)?;
        if appl_wrapped {
            self.metrics.appl_wrap_count = self
                .metrics
                .appl_wrap_count
                .checked_add(1)
                .ok_or(AlsaMmapError::ArithmeticOverflow)?;
            self.observed_wrap_epochs
                .insert(self.metrics.appl_wrap_count);
        }

        let mut auto_started = false;
        if self.config.direction == StreamDirection::Playback
            && self.state == RingState::Prepared
            && self.current_delay() >= self.config.start_threshold
            && self.config.start_threshold > 0
        {
            self.state = RingState::Running;
            auto_started = true;
        }

        self.record_audit(AuditAction::MmapCommitted, committed_frames);
        Ok(CommitReceipt {
            committed_frames,
            appl_ptr_after: self.appl_ptr,
            avail_after: self.current_avail(),
            appl_wrapped,
            auto_started,
        })
    }

    pub fn recover_xrun(&mut self) -> Result<(), AlsaMmapError> {
        if self.state != RingState::Xrun {
            return Err(AlsaMmapError::InvalidState {
                current: self.state,
                expected: "欠载或溢出",
            });
        }
        self.hw_ptr = 0;
        self.appl_ptr = 0;
        self.pending_begin = None;
        self.state = RingState::Prepared;
        self.metrics.recovery_count = self
            .metrics
            .recovery_count
            .checked_add(1)
            .ok_or(AlsaMmapError::ArithmeticOverflow)?;
        self.record_audit(AuditAction::XrunRecovered, 0);
        Ok(())
    }

    pub fn audit_fingerprint(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        let prime: u64 = 0x100000001b3;
        for byte in [
            self.hw_ptr.to_le_bytes(),
            self.appl_ptr.to_le_bytes(),
            self.config.buffer_size.to_le_bytes(),
            self.config.boundary.to_le_bytes(),
            self.metrics.total_commits.to_le_bytes(),
            self.metrics.total_committed_frames.to_le_bytes(),
            self.metrics.hw_wrap_count.to_le_bytes(),
            self.metrics.appl_wrap_count.to_le_bytes(),
            self.metrics.xrun_count.to_le_bytes(),
        ]
        .concat()
        {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
        for (ch, area) in &self.channel_bindings {
            for byte in ch.to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(prime);
            }
            for byte in area.byte_offset.to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(prime);
            }
            for byte in area.byte_step.to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(prime);
            }
        }
        hash
    }

    fn is_xrun(&self, avail: u64) -> bool {
        if self.state != RingState::Running && self.state != RingState::Draining {
            return false;
        }
        match self.config.direction {
            StreamDirection::Playback => {
                avail > self.config.buffer_size && avail >= self.config.stop_threshold
            }
            StreamDirection::Capture => avail >= self.config.stop_threshold,
        }
    }

    fn record_audit(&mut self, action: AuditAction, frames: u64) {
        if self.audit_log.len() >= MAX_AUDIT_ENTRIES {
            self.audit_log.remove(0);
        }
        self.audit_log.push(RingAuditEntry {
            sequence: self.next_seq,
            action,
            hw_ptr: self.hw_ptr,
            appl_ptr: self.appl_ptr,
            frames,
        });
        self.next_seq = self.next_seq.saturating_add(1);
    }
}

#[cfg(test)]
mod tests;
