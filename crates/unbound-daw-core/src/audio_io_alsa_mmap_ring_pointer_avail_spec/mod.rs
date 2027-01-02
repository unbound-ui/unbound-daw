use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlsaPcmDirection {
    Playback,
    Capture,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlsaPcmState {
    Setup,
    Prepared,
    Running,
    Xrun,
    Draining,
    Paused,
    Suspended,
    Disconnected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlsaRingMode {
    Interleaved,
    NonInterleaved,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlsaError {
    InvalidBufferGeometry(String),
    InvalidBoundary(String),
    InvalidPointer(String),
    InvalidStartThreshold(String),
    InvalidAvailMin(String),
    InvalidState(String),
    InvalidCommitOffset {
        expected: u64,
        actual: u64,
    },
    InvalidCommitFrames {
        requested: u64,
        mapped: u64,
    },
    NoActiveMapping,
    MappingAlreadyActive,
    ChannelMismatch(String),
    ArithmeticOverflow(String),
    XrunDetected {
        direction: AlsaPcmDirection,
        avail_frames: u64,
        stop_threshold: u64,
    },
    DeviceDisconnected,
}

impl fmt::Display for AlsaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBufferGeometry(detail) => {
                write!(f, "缓冲区几何参数无效：{}", detail)
            }
            Self::InvalidBoundary(detail) => {
                write!(f, "指针回绕边界无效：{}", detail)
            }
            Self::InvalidPointer(detail) => {
                write!(f, "环形缓冲区指针越界：{}", detail)
            }
            Self::InvalidStartThreshold(detail) => {
                write!(f, "启动阈值配置无效：{}", detail)
            }
            Self::InvalidAvailMin(detail) => {
                write!(f, "最小可用帧阈值无效：{}", detail)
            }
            Self::InvalidState(detail) => {
                write!(f, "当前状态不允许执行此操作：{}", detail)
            }
            Self::InvalidCommitOffset { expected, actual } => {
                write!(
                    f,
                    "提交偏移量与映射区间不一致：期望 {} 帧，实际 {} 帧",
                    expected, actual
                )
            }
            Self::InvalidCommitFrames { requested, mapped } => {
                write!(
                    f,
                    "提交帧数超出已映射区间：请求 {} 帧，已映射 {} 帧",
                    requested, mapped
                )
            }
            Self::NoActiveMapping => write!(f, "当前不存在活动的内存映射区间"),
            Self::MappingAlreadyActive => write!(f, "已存在尚未提交的内存映射区间"),
            Self::ChannelMismatch(detail) => write!(f, "声道区域参数不匹配：{}", detail),
            Self::ArithmeticOverflow(detail) => write!(f, "指针或帧数计算溢出：{}", detail),
            Self::XrunDetected {
                direction,
                avail_frames,
                stop_threshold,
            } => {
                let kind = match direction {
                    AlsaPcmDirection::Playback => "播放欠载",
                    AlsaPcmDirection::Capture => "采集过载",
                };
                write!(
                    f,
                    "检测到 {}：可用帧数 {} 已达到停止阈值 {}",
                    kind, avail_frames, stop_threshold
                )
            }
            Self::DeviceDisconnected => write!(f, "音频设备已断开连接"),
        }
    }
}

impl Error for AlsaError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaRingConfig {
    pub direction: AlsaPcmDirection,
    pub mode: AlsaRingMode,
    pub channels: u16,
    pub buffer_size: u64,
    pub period_size: u64,
    pub boundary: u64,
    pub start_threshold: u64,
    pub stop_threshold: u64,
    pub avail_min: u64,
    pub sample_rate_hz: u32,
    pub bytes_per_sample: u16,
}

impl AlsaRingConfig {
    pub fn default_boundary(buffer_size: u64) -> Result<u64, AlsaError> {
        if buffer_size == 0 {
            return Err(AlsaError::InvalidBufferGeometry(
                "缓冲区帧数必须大于 0".to_string(),
            ));
        }
        let limit = u64::MAX / 2;
        let multiplier = limit / buffer_size;
        if multiplier == 0 {
            return Err(AlsaError::InvalidBoundary(
                "缓冲区过大，无法推导回绕边界".to_string(),
            ));
        }
        Ok(multiplier * buffer_size)
    }

    pub fn validate(&self) -> Result<(), AlsaError> {
        if self.channels == 0 {
            return Err(AlsaError::ChannelMismatch("声道数必须大于 0".to_string()));
        }
        if self.bytes_per_sample == 0 {
            return Err(AlsaError::InvalidBufferGeometry(
                "单采样字节数必须大于 0".to_string(),
            ));
        }
        if self.sample_rate_hz == 0 {
            return Err(AlsaError::InvalidBufferGeometry(
                "采样率必须大于 0".to_string(),
            ));
        }
        if self.buffer_size == 0 {
            return Err(AlsaError::InvalidBufferGeometry(
                "缓冲区帧数必须大于 0".to_string(),
            ));
        }
        if self.period_size == 0 {
            return Err(AlsaError::InvalidBufferGeometry(
                "周期帧数必须大于 0".to_string(),
            ));
        }
        if self.period_size > self.buffer_size {
            return Err(AlsaError::InvalidBufferGeometry(
                "周期帧数不得大于缓冲区帧数".to_string(),
            ));
        }
        if self.boundary < self.buffer_size {
            return Err(AlsaError::InvalidBoundary(
                "回绕边界不得小于缓冲区帧数".to_string(),
            ));
        }
        if !self.boundary.is_multiple_of(self.buffer_size) {
            return Err(AlsaError::InvalidBoundary(
                "回绕边界必须为缓冲区帧数的整数倍".to_string(),
            ));
        }
        if self.boundary > u64::MAX / 2 {
            return Err(AlsaError::InvalidBoundary(
                "回绕边界超出安全有符号差值范围".to_string(),
            ));
        }
        if self.start_threshold > self.boundary {
            return Err(AlsaError::InvalidStartThreshold(
                "启动阈值不得大于回绕边界".to_string(),
            ));
        }
        if self.stop_threshold == 0 {
            return Err(AlsaError::InvalidBufferGeometry(
                "停止阈值必须大于 0".to_string(),
            ));
        }
        if self.avail_min == 0 || self.avail_min > self.buffer_size {
            return Err(AlsaError::InvalidAvailMin(
                "最小可用帧阈值必须在 1 与缓冲区帧数之间".to_string(),
            ));
        }
        Ok(())
    }

    pub fn validate_pointer(&self, ptr: u64) -> Result<(), AlsaError> {
        if ptr >= self.boundary {
            return Err(AlsaError::InvalidPointer(format!(
                "指针 {} 不小于回绕边界 {}",
                ptr, self.boundary
            )));
        }
        Ok(())
    }
}

pub fn wrap_pointer(ptr: u64, boundary: u64) -> Result<u64, AlsaError> {
    if boundary == 0 {
        return Err(AlsaError::InvalidBoundary("回绕边界必须大于 0".to_string()));
    }
    Ok(ptr % boundary)
}

pub fn advance_pointer(ptr: u64, delta: u64, boundary: u64) -> Result<(u64, bool), AlsaError> {
    if boundary == 0 {
        return Err(AlsaError::InvalidBoundary("回绕边界必须大于 0".to_string()));
    }
    if ptr >= boundary {
        return Err(AlsaError::InvalidPointer(format!(
            "起始指针 {} 不小于回绕边界 {}",
            ptr, boundary
        )));
    }
    let delta_mod = delta % boundary;
    let remaining = boundary - ptr;
    if delta_mod >= remaining {
        Ok((delta_mod - remaining, true))
    } else {
        Ok((ptr + delta_mod, delta >= boundary))
    }
}

pub fn pointer_distance(from: u64, to: u64, boundary: u64) -> Result<u64, AlsaError> {
    if boundary == 0 {
        return Err(AlsaError::InvalidBoundary("回绕边界必须大于 0".to_string()));
    }
    if from >= boundary || to >= boundary {
        return Err(AlsaError::InvalidPointer(
            "计算距离时指针超出回绕边界".to_string(),
        ));
    }
    if to >= from {
        Ok(to - from)
    } else {
        Ok(boundary - from + to)
    }
}

pub fn pointer_to_ring_offset(ptr: u64, buffer_size: u64, boundary: u64) -> Result<u64, AlsaError> {
    if buffer_size == 0 {
        return Err(AlsaError::InvalidBufferGeometry(
            "缓冲区帧数必须大于 0".to_string(),
        ));
    }
    if boundary == 0 || !boundary.is_multiple_of(buffer_size) {
        return Err(AlsaError::InvalidBoundary(
            "回绕边界必须为缓冲区帧数的正整数倍".to_string(),
        ));
    }
    if ptr >= boundary {
        return Err(AlsaError::InvalidPointer(format!(
            "指针 {} 不小于回绕边界 {}",
            ptr, boundary
        )));
    }
    Ok(ptr % buffer_size)
}

pub fn calc_playback_avail(
    hw_ptr: u64,
    appl_ptr: u64,
    buffer_size: u64,
    boundary: u64,
) -> Result<u64, AlsaError> {
    if buffer_size == 0 || boundary < buffer_size || !boundary.is_multiple_of(buffer_size) {
        return Err(AlsaError::InvalidBoundary(
            "缓冲区帧数或回绕边界配置无效".to_string(),
        ));
    }
    if hw_ptr >= boundary || appl_ptr >= boundary {
        return Err(AlsaError::InvalidPointer(
            "硬件或应用指针超出回绕边界".to_string(),
        ));
    }
    let mut avail = (hw_ptr as i128) + (buffer_size as i128) - (appl_ptr as i128);
    let b = boundary as i128;
    if avail < 0 {
        avail += b;
    } else if avail >= b {
        avail -= b;
    }
    u64::try_from(avail)
        .map_err(|_| AlsaError::ArithmeticOverflow("播放可用帧数转换为无符号整数失败".to_string()))
}

pub fn calc_capture_avail(hw_ptr: u64, appl_ptr: u64, boundary: u64) -> Result<u64, AlsaError> {
    if boundary == 0 {
        return Err(AlsaError::InvalidBoundary("回绕边界必须大于 0".to_string()));
    }
    if hw_ptr >= boundary || appl_ptr >= boundary {
        return Err(AlsaError::InvalidPointer(
            "硬件或应用指针超出回绕边界".to_string(),
        ));
    }
    let mut avail = (hw_ptr as i128) - (appl_ptr as i128);
    if avail < 0 {
        avail += boundary as i128;
    }
    u64::try_from(avail)
        .map_err(|_| AlsaError::ArithmeticOverflow("采集可用帧数转换为无符号整数失败".to_string()))
}

pub fn calc_contiguous_frames(
    offset_frames: u64,
    avail_frames: u64,
    buffer_size: u64,
) -> Result<u64, AlsaError> {
    if buffer_size == 0 {
        return Err(AlsaError::InvalidBufferGeometry(
            "缓冲区帧数必须大于 0".to_string(),
        ));
    }
    if offset_frames >= buffer_size {
        return Err(AlsaError::InvalidPointer(format!(
            "偏移帧数 {} 不小于缓冲区帧数 {}",
            offset_frames, buffer_size
        )));
    }
    let to_end = buffer_size - offset_frames;
    Ok(avail_frames.min(to_end))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaChannelArea {
    pub channel: u16,
    pub first_bit: u32,
    pub step_bit: u32,
    pub offset_frames: u64,
    pub frames: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmapBeginResult {
    pub offset_frames: u64,
    pub frames: u64,
    pub wrapped_tail: bool,
    pub remaining_avail: u64,
    pub areas: Vec<AlsaChannelArea>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmapCommitResult {
    pub committed_frames: u64,
    pub old_appl_ptr: u64,
    pub new_appl_ptr: u64,
    pub wrapped_boundary: bool,
    pub wrapped_ring: bool,
    pub auto_started: bool,
    pub new_state: AlsaPcmState,
    pub avail_after: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartThresholdDecision {
    pub should_start: bool,
    pub metric_frames: u64,
    pub threshold_frames: u64,
    pub reason: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PollReadiness {
    pub ready: bool,
    pub avail_frames: u64,
    pub avail_min: u64,
    pub missing_frames: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AlsaRingTelemetry {
    pub begin_count: u64,
    pub commit_count: u64,
    pub total_committed_frames: u64,
    pub boundary_wraps: u64,
    pub ring_wraps: u64,
    pub xrun_count: u64,
    pub auto_start_count: u64,
    pub state_transitions: BTreeMap<AlsaPcmState, u64>,
    pub seen_wrap_offsets: BTreeSet<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ActiveMapping {
    offset_frames: u64,
    mapped_frames: u64,
}

#[derive(Debug, Clone)]
pub struct AlsaMmapRing {
    config: AlsaRingConfig,
    state: AlsaPcmState,
    hw_ptr: u64,
    appl_ptr: u64,
    active_mapping: Option<ActiveMapping>,
    telemetry: AlsaRingTelemetry,
}

impl AlsaMmapRing {
    pub fn new(config: AlsaRingConfig) -> Result<Self, AlsaError> {
        config.validate()?;
        let mut telemetry = AlsaRingTelemetry::default();
        telemetry.state_transitions.insert(AlsaPcmState::Setup, 1);
        Ok(Self {
            config,
            state: AlsaPcmState::Setup,
            hw_ptr: 0,
            appl_ptr: 0,
            active_mapping: None,
            telemetry,
        })
    }

    pub fn config(&self) -> &AlsaRingConfig {
        &self.config
    }

    pub fn state(&self) -> AlsaPcmState {
        self.state
    }

    pub fn hw_ptr(&self) -> u64 {
        self.hw_ptr
    }

    pub fn appl_ptr(&self) -> u64 {
        self.appl_ptr
    }

    pub fn telemetry(&self) -> &AlsaRingTelemetry {
        &self.telemetry
    }

    fn set_state(&mut self, next: AlsaPcmState) {
        self.state = next;
        let entry = self.telemetry.state_transitions.entry(next).or_insert(0);
        *entry += 1;
    }

    pub fn prepare(&mut self) -> Result<(), AlsaError> {
        if self.state == AlsaPcmState::Disconnected {
            return Err(AlsaError::DeviceDisconnected);
        }
        self.hw_ptr = 0;
        self.appl_ptr = 0;
        self.active_mapping = None;
        self.set_state(AlsaPcmState::Prepared);
        Ok(())
    }

    pub fn start(&mut self) -> Result<(), AlsaError> {
        match self.state {
            AlsaPcmState::Prepared => {
                self.set_state(AlsaPcmState::Running);
                Ok(())
            }
            AlsaPcmState::Disconnected => Err(AlsaError::DeviceDisconnected),
            _ => Err(AlsaError::InvalidState("仅就绪态允许手动启动".to_string())),
        }
    }

    pub fn pause(&mut self, enable: bool) -> Result<(), AlsaError> {
        match (self.state, enable) {
            (AlsaPcmState::Running, true) => {
                self.set_state(AlsaPcmState::Paused);
                Ok(())
            }
            (AlsaPcmState::Paused, false) => {
                self.set_state(AlsaPcmState::Running);
                Ok(())
            }
            (AlsaPcmState::Disconnected, _) => Err(AlsaError::DeviceDisconnected),
            _ => Err(AlsaError::InvalidState(
                "当前状态不支持暂停或恢复操作".to_string(),
            )),
        }
    }

    pub fn disconnect(&mut self) {
        self.active_mapping = None;
        self.set_state(AlsaPcmState::Disconnected);
    }

    pub fn set_pointers_for_test(&mut self, hw_ptr: u64, appl_ptr: u64) -> Result<(), AlsaError> {
        self.config.validate_pointer(hw_ptr)?;
        self.config.validate_pointer(appl_ptr)?;
        self.hw_ptr = hw_ptr;
        self.appl_ptr = appl_ptr;
        Ok(())
    }

    pub fn avail_frames(&self) -> Result<u64, AlsaError> {
        match self.config.direction {
            AlsaPcmDirection::Playback => calc_playback_avail(
                self.hw_ptr,
                self.appl_ptr,
                self.config.buffer_size,
                self.config.boundary,
            ),
            AlsaPcmDirection::Capture => {
                calc_capture_avail(self.hw_ptr, self.appl_ptr, self.config.boundary)
            }
        }
    }

    pub fn delay_frames(&self) -> Result<u64, AlsaError> {
        match self.config.direction {
            AlsaPcmDirection::Playback => {
                pointer_distance(self.hw_ptr, self.appl_ptr, self.config.boundary)
            }
            AlsaPcmDirection::Capture => {
                calc_capture_avail(self.hw_ptr, self.appl_ptr, self.config.boundary)
            }
        }
    }

    pub fn poll_readiness(&self) -> Result<PollReadiness, AlsaError> {
        let avail_frames = self.avail_frames()?;
        let avail_min = self.config.avail_min;
        let ready = avail_frames >= avail_min;
        let missing_frames = if ready { 0 } else { avail_min - avail_frames };
        Ok(PollReadiness {
            ready,
            avail_frames,
            avail_min,
            missing_frames,
        })
    }

    pub fn evaluate_start_threshold(&self) -> Result<StartThresholdDecision, AlsaError> {
        let threshold_frames = self.config.start_threshold;
        if self.state != AlsaPcmState::Prepared {
            return Ok(StartThresholdDecision {
                should_start: false,
                metric_frames: 0,
                threshold_frames,
                reason: "非就绪态，不触发启动阈值判定",
            });
        }
        if threshold_frames == 0 {
            return Ok(StartThresholdDecision {
                should_start: false,
                metric_frames: 0,
                threshold_frames,
                reason: "启动阈值为 0，需手动启动",
            });
        }
        let metric_frames = match self.config.direction {
            AlsaPcmDirection::Playback => {
                let avail = self.avail_frames()?;
                self.config.buffer_size.saturating_sub(avail)
            }
            AlsaPcmDirection::Capture => self.avail_frames()?,
        };
        if metric_frames >= threshold_frames {
            Ok(StartThresholdDecision {
                should_start: true,
                metric_frames,
                threshold_frames,
                reason: "已达到启动阈值，允许自动启动",
            })
        } else {
            Ok(StartThresholdDecision {
                should_start: false,
                metric_frames,
                threshold_frames,
                reason: "尚未达到启动阈值，继续缓冲",
            })
        }
    }

    pub fn advance_hw_ptr(&mut self, delta_frames: u64) -> Result<AlsaPcmState, AlsaError> {
        if self.state == AlsaPcmState::Disconnected {
            return Err(AlsaError::DeviceDisconnected);
        }
        if self.state != AlsaPcmState::Running && self.state != AlsaPcmState::Draining {
            return Err(AlsaError::InvalidState(
                "仅运行态或排空态允许推进硬件指针".to_string(),
            ));
        }
        let (next_hw, wrapped) = advance_pointer(self.hw_ptr, delta_frames, self.config.boundary)?;
        self.hw_ptr = next_hw;
        if wrapped {
            self.telemetry.boundary_wraps += 1;
            self.telemetry.seen_wrap_offsets.insert(next_hw);
        }
        if self.state == AlsaPcmState::Running {
            let avail = self.avail_frames()?;
            if avail >= self.config.stop_threshold {
                self.telemetry.xrun_count += 1;
                self.set_state(AlsaPcmState::Xrun);
                return Err(AlsaError::XrunDetected {
                    direction: self.config.direction,
                    avail_frames: avail,
                    stop_threshold: self.config.stop_threshold,
                });
            }
        }
        Ok(self.state)
    }

    pub fn mmap_begin(&mut self, requested_frames: u64) -> Result<MmapBeginResult, AlsaError> {
        match self.state {
            AlsaPcmState::Disconnected => return Err(AlsaError::DeviceDisconnected),
            AlsaPcmState::Xrun => {
                return Err(AlsaError::InvalidState(
                    "欠载或过载状态必须先恢复准备态".to_string(),
                ));
            }
            AlsaPcmState::Draining => {
                return Err(AlsaError::InvalidState(
                    "排空态禁止继续开启映射".to_string(),
                ));
            }
            AlsaPcmState::Setup => {
                return Err(AlsaError::InvalidState("初始态尚未准备完成".to_string()));
            }
            AlsaPcmState::Prepared
            | AlsaPcmState::Running
            | AlsaPcmState::Paused
            | AlsaPcmState::Suspended => {}
        }
        if self.active_mapping.is_some() {
            return Err(AlsaError::MappingAlreadyActive);
        }
        let offset_frames =
            pointer_to_ring_offset(self.appl_ptr, self.config.buffer_size, self.config.boundary)?;
        let avail_raw = self.avail_frames()?;
        let avail_clamped = avail_raw.min(self.config.buffer_size);
        let contiguous =
            calc_contiguous_frames(offset_frames, avail_clamped, self.config.buffer_size)?;
        let mapped_frames = requested_frames.min(contiguous);
        let wrapped_tail = offset_frames + mapped_frames == self.config.buffer_size;
        let remaining_avail = avail_clamped.saturating_sub(mapped_frames);
        let areas = self.build_channel_areas(offset_frames, mapped_frames)?;
        self.active_mapping = Some(ActiveMapping {
            offset_frames,
            mapped_frames,
        });
        self.telemetry.begin_count += 1;
        Ok(MmapBeginResult {
            offset_frames,
            frames: mapped_frames,
            wrapped_tail,
            remaining_avail,
            areas,
        })
    }

    pub fn mmap_commit(
        &mut self,
        offset_frames: u64,
        frames: u64,
    ) -> Result<MmapCommitResult, AlsaError> {
        if self.state == AlsaPcmState::Disconnected {
            return Err(AlsaError::DeviceDisconnected);
        }
        let active = self.active_mapping.ok_or(AlsaError::NoActiveMapping)?;
        if offset_frames != active.offset_frames {
            return Err(AlsaError::InvalidCommitOffset {
                expected: active.offset_frames,
                actual: offset_frames,
            });
        }
        if frames > active.mapped_frames {
            return Err(AlsaError::InvalidCommitFrames {
                requested: frames,
                mapped: active.mapped_frames,
            });
        }
        let old_appl_ptr = self.appl_ptr;
        let (new_appl_ptr, wrapped_boundary) =
            advance_pointer(old_appl_ptr, frames, self.config.boundary)?;
        let wrapped_ring = frames > 0 && (active.offset_frames + frames == self.config.buffer_size);
        self.appl_ptr = new_appl_ptr;
        self.active_mapping = None;
        self.telemetry.commit_count += 1;
        self.telemetry.total_committed_frames += frames;
        if wrapped_boundary {
            self.telemetry.boundary_wraps += 1;
            self.telemetry.seen_wrap_offsets.insert(new_appl_ptr);
        }
        if wrapped_ring {
            self.telemetry.ring_wraps += 1;
        }
        let mut auto_started = false;
        if self.state == AlsaPcmState::Prepared {
            let decision = self.evaluate_start_threshold()?;
            if decision.should_start {
                self.set_state(AlsaPcmState::Running);
                self.telemetry.auto_start_count += 1;
                auto_started = true;
            }
        }
        let avail_after = self.avail_frames()?;
        Ok(MmapCommitResult {
            committed_frames: frames,
            old_appl_ptr,
            new_appl_ptr,
            wrapped_boundary,
            wrapped_ring,
            auto_started,
            new_state: self.state,
            avail_after,
        })
    }

    pub fn abort_mapping(&mut self) -> Result<(), AlsaError> {
        if self.active_mapping.is_none() {
            return Err(AlsaError::NoActiveMapping);
        }
        self.active_mapping = None;
        Ok(())
    }

    pub fn plan_full_transfer(&self, total_frames: u64) -> Result<Vec<(u64, u64)>, AlsaError> {
        let mut cursor =
            pointer_to_ring_offset(self.appl_ptr, self.config.buffer_size, self.config.boundary)?;
        let mut remaining = total_frames;
        let mut slices = Vec::new();
        while remaining > 0 {
            let chunk = calc_contiguous_frames(cursor, remaining, self.config.buffer_size)?;
            slices.push((cursor, chunk));
            cursor = (cursor + chunk) % self.config.buffer_size;
            remaining -= chunk;
        }
        Ok(slices)
    }

    fn build_channel_areas(
        &self,
        offset_frames: u64,
        frames: u64,
    ) -> Result<Vec<AlsaChannelArea>, AlsaError> {
        let sample_bits = u32::from(self.config.bytes_per_sample)
            .checked_mul(8)
            .ok_or_else(|| AlsaError::ArithmeticOverflow("采样位宽计算溢出".to_string()))?;
        let channels = u32::from(self.config.channels);
        let mut areas = Vec::with_capacity(self.config.channels as usize);
        match self.config.mode {
            AlsaRingMode::Interleaved => {
                let step_bit = sample_bits.checked_mul(channels).ok_or_else(|| {
                    AlsaError::ArithmeticOverflow("交错模式步长计算溢出".to_string())
                })?;
                for ch in 0..self.config.channels {
                    let first_bit = u32::from(ch).checked_mul(sample_bits).ok_or_else(|| {
                        AlsaError::ArithmeticOverflow("声道起始位计算溢出".to_string())
                    })?;
                    areas.push(AlsaChannelArea {
                        channel: ch,
                        first_bit,
                        step_bit,
                        offset_frames,
                        frames,
                    });
                }
            }
            AlsaRingMode::NonInterleaved => {
                for ch in 0..self.config.channels {
                    areas.push(AlsaChannelArea {
                        channel: ch,
                        first_bit: 0,
                        step_bit: sample_bits,
                        offset_frames,
                        frames,
                    });
                }
            }
        }
        Ok(areas)
    }
}

#[cfg(test)]
mod tests;
