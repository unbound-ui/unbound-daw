use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

const SHM_MAGIC_BYTES: [u8; 8] = *b"UBDAWSHM";
const FRAME_MAGIC_VALUE: u32 = 0x5542_4446;
const SPEC_ABI_VERSION: u32 = 1;
const CACHE_LINE_ALIGNMENT: usize = 64;
const HEADER_REGION_BYTES: usize = 128;
const SYNC_CONTROL_BYTES: usize = 128;
const CONTROL_EVENT_SLOT_BYTES: usize = 32;
const MAX_CHANNEL_COUNT: usize = 64;
const MAX_BLOCK_FRAMES: usize = 8192;
const MAX_RING_SLOTS: usize = 64;
const MAX_CONTROL_RING_CAPACITY: usize = 4096;
const DEFAULT_MAX_REGION_BYTES: usize = 64 * 1024 * 1024;
const FNV_OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME_64: u64 = 0x0100_0000_01b3;

pub fn shm_magic() -> [u8; 8] {
    SHM_MAGIC_BYTES
}

pub fn frame_magic() -> u32 {
    FRAME_MAGIC_VALUE
}

pub fn spec_abi_version() -> u32 {
    SPEC_ABI_VERSION
}

pub fn cache_line_bytes() -> usize {
    CACHE_LINE_ALIGNMENT
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RegionSection {
    Header,
    SyncControl,
    AudioInputRing,
    AudioOutputRing,
    MidiInputRing,
    ParamOutputRing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegionSpan {
    pub offset: usize,
    pub size: usize,
}

impl RegionSpan {
    pub fn end(self) -> Option<usize> {
        self.offset.checked_add(self.size)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShmLayoutConfig {
    pub input_channels: usize,
    pub output_channels: usize,
    pub max_block_frames: usize,
    pub audio_ring_slots: usize,
    pub control_ring_capacity: usize,
    pub max_region_bytes: usize,
}

impl ShmLayoutConfig {
    pub fn default_stereo() -> Self {
        Self {
            input_channels: 2,
            output_channels: 2,
            max_block_frames: 512,
            audio_ring_slots: 4,
            control_ring_capacity: 256,
            max_region_bytes: DEFAULT_MAX_REGION_BYTES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandshakeState {
    Disconnected,
    Launching,
    AwaitingHello,
    NegotiatingLayout,
    Ready,
    Bypassed,
    Faulted,
    Restarting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlEventKind {
    MidiNoteOn,
    MidiNoteOff,
    MidiControlChange,
    ParamAutomation,
}

impl ControlEventKind {
    fn tag(self) -> u8 {
        match self {
            Self::MidiNoteOn => 1,
            Self::MidiNoteOff => 2,
            Self::MidiControlChange => 3,
            Self::ParamAutomation => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlEventRecord {
    pub sample_offset: u32,
    pub channel_or_param: u32,
    pub value_a: u32,
    pub value_b: u32,
    pub kind: ControlEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IpcSpecError {
    InvalidChannelCount {
        channels: usize,
        limit: usize,
    },
    InvalidBlockFrames {
        frames: usize,
        limit: usize,
    },
    InvalidRingSlotCount {
        slots: usize,
        limit: usize,
    },
    InvalidControlCapacity {
        capacity: usize,
        limit: usize,
    },
    LayoutArithmeticOverflow,
    RegionExceedsLimit {
        required_bytes: usize,
        limit_bytes: usize,
    },
    SliceOutOfBounds {
        offset: usize,
        length: usize,
        total_bytes: usize,
    },
    UnalignedOffset {
        offset: usize,
        alignment: usize,
    },
    SectionOverlap {
        previous_end: usize,
        next_offset: usize,
    },
    ChannelIndexOutOfRange {
        channel: usize,
        channel_count: usize,
    },
    SlotIndexOutOfRange {
        slot: usize,
        slot_count: usize,
    },
    InvalidControlSection,
    InvalidHandshakeTransition {
        from: HandshakeState,
        to: HandshakeState,
    },
    MagicMismatch,
    AbiVersionMismatch {
        local: u32,
        remote: u32,
    },
    LayoutFingerprintMismatch {
        local: u64,
        remote: u64,
    },
    LayoutSizeMismatch {
        local: usize,
        remote: usize,
    },
    EpochMismatch {
        active: u64,
        remote: u64,
    },
    FrameMagicInvalid,
    FrameHeaderChecksumMismatch {
        computed: u64,
        stored: u64,
    },
    FramePayloadChecksumMismatch {
        computed: u64,
        stored: u64,
    },
    FrameLengthInvalid {
        frames: usize,
        max_frames: usize,
    },
    FrameChannelCountInvalid {
        channels: usize,
        configured: usize,
    },
    FrameEventCountMismatch {
        header_count: usize,
        actual_count: usize,
    },
    SequenceDiscontinuity {
        target: u64,
        actual: u64,
    },
    FutureEpochRejected {
        current: u64,
        frame_epoch: u64,
    },
    InvalidDeadlinePolicy,
    RestartQuarantined {
        max_restarts: u32,
    },
    EpochOverflow,
    SessionNotReady {
        state: HandshakeState,
    },
}

impl fmt::Display for IpcSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannelCount { channels, limit } => {
                write!(
                    f,
                    "音频通道数量无效：{}，允许范围为 1 至 {}",
                    channels, limit
                )
            }
            Self::InvalidBlockFrames { frames, limit } => {
                write!(f, "音频块帧数无效：{}，允许范围为 1 至 {}", frames, limit)
            }
            Self::InvalidRingSlotCount { slots, limit } => {
                write!(
                    f,
                    "音频环形缓冲槽位数无效：{}，须为 2 的幂且在 2 至 {} 之间",
                    slots, limit
                )
            }
            Self::InvalidControlCapacity { capacity, limit } => {
                write!(
                    f,
                    "控制事件环容量无效：{}，须为 2 的幂且在 2 至 {} 之间",
                    capacity, limit
                )
            }
            Self::LayoutArithmeticOverflow => {
                write!(f, "共享内存布局偏移或容量计算发生整数溢出")
            }
            Self::RegionExceedsLimit {
                required_bytes,
                limit_bytes,
            } => {
                write!(
                    f,
                    "共享内存区总大小 {} 字节超出上限 {} 字节",
                    required_bytes, limit_bytes
                )
            }
            Self::SliceOutOfBounds {
                offset,
                length,
                total_bytes,
            } => {
                write!(
                    f,
                    "零拷贝切片访问越界：偏移 {} 长度 {} 超出总大小 {} 字节",
                    offset, length, total_bytes
                )
            }
            Self::UnalignedOffset { offset, alignment } => {
                write!(
                    f,
                    "共享内存偏移 {} 未满足 {} 字节缓存行对齐要求",
                    offset, alignment
                )
            }
            Self::SectionOverlap {
                previous_end,
                next_offset,
            } => {
                write!(
                    f,
                    "共享内存分段发生重叠：前段结束位置 {} 大于后段起始偏移 {}",
                    previous_end, next_offset
                )
            }
            Self::ChannelIndexOutOfRange {
                channel,
                channel_count,
            } => {
                write!(
                    f,
                    "音频通道索引 {} 超出已配置通道数 {}",
                    channel, channel_count
                )
            }
            Self::SlotIndexOutOfRange { slot, slot_count } => {
                write!(f, "环形槽位索引 {} 超出已配置槽位数 {}", slot, slot_count)
            }
            Self::InvalidControlSection => {
                write!(f, "所选共享内存分段不属于控制事件环区域")
            }
            Self::InvalidHandshakeTransition { from, to } => {
                write!(f, "非法握手状态转移：无法从 {:?} 切换至 {:?}", from, to)
            }
            Self::MagicMismatch => write!(f, "共享内存协议魔数校验失败"),
            Self::AbiVersionMismatch { local, remote } => {
                write!(
                    f,
                    "共享内存协议版本不兼容：主机版本 {}，沙箱版本 {}",
                    local, remote
                )
            }
            Self::LayoutFingerprintMismatch { local, remote } => {
                write!(f, "共享内存布局指纹不一致：主机 {}，沙箱 {}", local, remote)
            }
            Self::LayoutSizeMismatch { local, remote } => {
                write!(
                    f,
                    "共享内存布局总字节数不一致：主机 {}，沙箱 {}",
                    local, remote
                )
            }
            Self::EpochMismatch { active, remote } => {
                write!(
                    f,
                    "握手重启世代号不匹配：当前活跃世代 {}，远端上报世代 {}",
                    active, remote
                )
            }
            Self::FrameMagicInvalid => write!(f, "音频块零拷贝帧头魔数无效"),
            Self::FrameHeaderChecksumMismatch { computed, stored } => {
                write!(
                    f,
                    "帧头校验和不匹配：计算值 {}，记录值 {}",
                    computed, stored
                )
            }
            Self::FramePayloadChecksumMismatch { computed, stored } => {
                write!(
                    f,
                    "载荷校验和不匹配：计算值 {}，记录值 {}",
                    computed, stored
                )
            }
            Self::FrameLengthInvalid { frames, max_frames } => {
                write!(
                    f,
                    "音频块帧长无效：{}，允许范围为 1 至 {}",
                    frames, max_frames
                )
            }
            Self::FrameChannelCountInvalid {
                channels,
                configured,
            } => {
                write!(
                    f,
                    "音频块通道数 {} 与布局配置输出通道数 {} 不一致",
                    channels, configured
                )
            }
            Self::FrameEventCountMismatch {
                header_count,
                actual_count,
            } => {
                write!(
                    f,
                    "帧头声明控制事件数 {} 与实际事件数 {} 不一致",
                    header_count, actual_count
                )
            }
            Self::SequenceDiscontinuity { target, actual } => {
                write!(
                    f,
                    "音频块序列号不连续：目标序号 {}，实际序号 {}",
                    target, actual
                )
            }
            Self::FutureEpochRejected {
                current,
                frame_epoch,
            } => {
                write!(
                    f,
                    "拒绝未来重启世代帧：当前世代 {}，帧内世代 {}",
                    current, frame_epoch
                )
            }
            Self::InvalidDeadlinePolicy => write!(f, "实时回调截止时间策略参数无效"),
            Self::RestartQuarantined { max_restarts } => {
                write!(
                    f,
                    "沙箱连续崩溃重启次数已达上限 {}，已进入永久旁路隔离状态",
                    max_restarts
                )
            }
            Self::EpochOverflow => write!(f, "沙箱重启世代号递增发生整数溢出"),
            Self::SessionNotReady { state } => {
                write!(f, "当前沙箱会话状态为 {:?}，尚未就绪无法处理音频块", state)
            }
        }
    }
}

impl std::error::Error for IpcSpecError {}

fn align_up(value: usize, alignment: usize) -> Result<usize, IpcSpecError> {
    if alignment == 0 || !alignment.is_power_of_two() {
        return Err(IpcSpecError::UnalignedOffset {
            offset: value,
            alignment,
        });
    }
    let mask = alignment - 1;
    value
        .checked_add(mask)
        .map(|v| v & !mask)
        .ok_or(IpcSpecError::LayoutArithmeticOverflow)
}

fn fnv1a_step(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME_64);
    }
    hash
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShmRegionLayout {
    magic: [u8; 8],
    abi_version: u32,
    cache_line_bytes: usize,
    config: ShmLayoutConfig,
    audio_plane_stride_bytes: usize,
    audio_in_slot_stride_bytes: usize,
    audio_out_slot_stride_bytes: usize,
    sections: BTreeMap<RegionSection, RegionSpan>,
    total_bytes: usize,
    fingerprint: u64,
}

impl ShmRegionLayout {
    pub fn compute(config: ShmLayoutConfig) -> Result<Self, IpcSpecError> {
        if config.input_channels == 0 || config.input_channels > MAX_CHANNEL_COUNT {
            return Err(IpcSpecError::InvalidChannelCount {
                channels: config.input_channels,
                limit: MAX_CHANNEL_COUNT,
            });
        }
        if config.output_channels == 0 || config.output_channels > MAX_CHANNEL_COUNT {
            return Err(IpcSpecError::InvalidChannelCount {
                channels: config.output_channels,
                limit: MAX_CHANNEL_COUNT,
            });
        }
        if config.max_block_frames == 0 || config.max_block_frames > MAX_BLOCK_FRAMES {
            return Err(IpcSpecError::InvalidBlockFrames {
                frames: config.max_block_frames,
                limit: MAX_BLOCK_FRAMES,
            });
        }
        if config.audio_ring_slots < 2
            || config.audio_ring_slots > MAX_RING_SLOTS
            || !config.audio_ring_slots.is_power_of_two()
        {
            return Err(IpcSpecError::InvalidRingSlotCount {
                slots: config.audio_ring_slots,
                limit: MAX_RING_SLOTS,
            });
        }
        if config.control_ring_capacity < 2
            || config.control_ring_capacity > MAX_CONTROL_RING_CAPACITY
            || !config.control_ring_capacity.is_power_of_two()
        {
            return Err(IpcSpecError::InvalidControlCapacity {
                capacity: config.control_ring_capacity,
                limit: MAX_CONTROL_RING_CAPACITY,
            });
        }

        let raw_plane_bytes = config
            .max_block_frames
            .checked_mul(std::mem::size_of::<f32>())
            .ok_or(IpcSpecError::LayoutArithmeticOverflow)?;
        let audio_plane_stride_bytes = align_up(raw_plane_bytes, CACHE_LINE_ALIGNMENT)?;

        let audio_in_slot_stride_bytes = audio_plane_stride_bytes
            .checked_mul(config.input_channels)
            .ok_or(IpcSpecError::LayoutArithmeticOverflow)?;
        let audio_out_slot_stride_bytes = audio_plane_stride_bytes
            .checked_mul(config.output_channels)
            .ok_or(IpcSpecError::LayoutArithmeticOverflow)?;

        let audio_in_ring_bytes = audio_in_slot_stride_bytes
            .checked_mul(config.audio_ring_slots)
            .ok_or(IpcSpecError::LayoutArithmeticOverflow)?;
        let audio_out_ring_bytes = audio_out_slot_stride_bytes
            .checked_mul(config.audio_ring_slots)
            .ok_or(IpcSpecError::LayoutArithmeticOverflow)?;

        let control_payload_bytes = config
            .control_ring_capacity
            .checked_mul(CONTROL_EVENT_SLOT_BYTES)
            .ok_or(IpcSpecError::LayoutArithmeticOverflow)?;
        let control_ring_bytes = align_up(
            CACHE_LINE_ALIGNMENT
                .checked_add(control_payload_bytes)
                .ok_or(IpcSpecError::LayoutArithmeticOverflow)?,
            CACHE_LINE_ALIGNMENT,
        )?;

        let mut cursor = 0usize;
        let mut sections = BTreeMap::new();

        let header_span = RegionSpan {
            offset: cursor,
            size: HEADER_REGION_BYTES,
        };
        sections.insert(RegionSection::Header, header_span);
        cursor = align_up(
            header_span
                .end()
                .ok_or(IpcSpecError::LayoutArithmeticOverflow)?,
            CACHE_LINE_ALIGNMENT,
        )?;

        let sync_span = RegionSpan {
            offset: cursor,
            size: SYNC_CONTROL_BYTES,
        };
        sections.insert(RegionSection::SyncControl, sync_span);
        cursor = align_up(
            sync_span
                .end()
                .ok_or(IpcSpecError::LayoutArithmeticOverflow)?,
            CACHE_LINE_ALIGNMENT,
        )?;

        let audio_in_span = RegionSpan {
            offset: cursor,
            size: audio_in_ring_bytes,
        };
        sections.insert(RegionSection::AudioInputRing, audio_in_span);
        cursor = align_up(
            audio_in_span
                .end()
                .ok_or(IpcSpecError::LayoutArithmeticOverflow)?,
            CACHE_LINE_ALIGNMENT,
        )?;

        let audio_out_span = RegionSpan {
            offset: cursor,
            size: audio_out_ring_bytes,
        };
        sections.insert(RegionSection::AudioOutputRing, audio_out_span);
        cursor = align_up(
            audio_out_span
                .end()
                .ok_or(IpcSpecError::LayoutArithmeticOverflow)?,
            CACHE_LINE_ALIGNMENT,
        )?;

        let midi_in_span = RegionSpan {
            offset: cursor,
            size: control_ring_bytes,
        };
        sections.insert(RegionSection::MidiInputRing, midi_in_span);
        cursor = align_up(
            midi_in_span
                .end()
                .ok_or(IpcSpecError::LayoutArithmeticOverflow)?,
            CACHE_LINE_ALIGNMENT,
        )?;

        let param_out_span = RegionSpan {
            offset: cursor,
            size: control_ring_bytes,
        };
        sections.insert(RegionSection::ParamOutputRing, param_out_span);
        let total_bytes = align_up(
            param_out_span
                .end()
                .ok_or(IpcSpecError::LayoutArithmeticOverflow)?,
            CACHE_LINE_ALIGNMENT,
        )?;

        if total_bytes > config.max_region_bytes {
            return Err(IpcSpecError::RegionExceedsLimit {
                required_bytes: total_bytes,
                limit_bytes: config.max_region_bytes,
            });
        }

        let mut hash = FNV_OFFSET_BASIS_64;
        hash = fnv1a_step(hash, &SHM_MAGIC_BYTES);
        hash = fnv1a_step(hash, &SPEC_ABI_VERSION.to_le_bytes());
        hash = fnv1a_step(hash, &(config.input_channels as u64).to_le_bytes());
        hash = fnv1a_step(hash, &(config.output_channels as u64).to_le_bytes());
        hash = fnv1a_step(hash, &(config.max_block_frames as u64).to_le_bytes());
        hash = fnv1a_step(hash, &(config.audio_ring_slots as u64).to_le_bytes());
        hash = fnv1a_step(hash, &(config.control_ring_capacity as u64).to_le_bytes());
        hash = fnv1a_step(hash, &(total_bytes as u64).to_le_bytes());

        let layout = Self {
            magic: SHM_MAGIC_BYTES,
            abi_version: SPEC_ABI_VERSION,
            cache_line_bytes: CACHE_LINE_ALIGNMENT,
            config,
            audio_plane_stride_bytes,
            audio_in_slot_stride_bytes,
            audio_out_slot_stride_bytes,
            sections,
            total_bytes,
            fingerprint: hash,
        };
        layout.verify_non_overlapping_aligned()?;
        Ok(layout)
    }

    pub fn magic(&self) -> [u8; 8] {
        self.magic
    }

    pub fn abi_version(&self) -> u32 {
        self.abi_version
    }

    pub fn cache_line_bytes(&self) -> usize {
        self.cache_line_bytes
    }

    pub fn config(&self) -> ShmLayoutConfig {
        self.config
    }

    pub fn total_bytes(&self) -> usize {
        self.total_bytes
    }

    pub fn fingerprint(&self) -> u64 {
        self.fingerprint
    }

    pub fn section_span(&self, section: RegionSection) -> Option<RegionSpan> {
        self.sections.get(&section).copied()
    }

    pub fn sections(&self) -> &BTreeMap<RegionSection, RegionSpan> {
        &self.sections
    }

    pub fn audio_input_plane_offset(
        &self,
        slot: usize,
        channel: usize,
    ) -> Result<usize, IpcSpecError> {
        if slot >= self.config.audio_ring_slots {
            return Err(IpcSpecError::SlotIndexOutOfRange {
                slot,
                slot_count: self.config.audio_ring_slots,
            });
        }
        if channel >= self.config.input_channels {
            return Err(IpcSpecError::ChannelIndexOutOfRange {
                channel,
                channel_count: self.config.input_channels,
            });
        }
        let base = match self.sections.get(&RegionSection::AudioInputRing) {
            Some(span) => span.offset,
            None => return Err(IpcSpecError::LayoutArithmeticOverflow),
        };
        let slot_offset = slot
            .checked_mul(self.audio_in_slot_stride_bytes)
            .ok_or(IpcSpecError::LayoutArithmeticOverflow)?;
        let channel_offset = channel
            .checked_mul(self.audio_plane_stride_bytes)
            .ok_or(IpcSpecError::LayoutArithmeticOverflow)?;
        let offset = base
            .checked_add(slot_offset)
            .and_then(|v| v.checked_add(channel_offset))
            .ok_or(IpcSpecError::LayoutArithmeticOverflow)?;
        self.validate_slice_bounds(offset, self.audio_plane_stride_bytes)?;
        Ok(offset)
    }

    pub fn audio_output_plane_offset(
        &self,
        slot: usize,
        channel: usize,
    ) -> Result<usize, IpcSpecError> {
        if slot >= self.config.audio_ring_slots {
            return Err(IpcSpecError::SlotIndexOutOfRange {
                slot,
                slot_count: self.config.audio_ring_slots,
            });
        }
        if channel >= self.config.output_channels {
            return Err(IpcSpecError::ChannelIndexOutOfRange {
                channel,
                channel_count: self.config.output_channels,
            });
        }
        let base = match self.sections.get(&RegionSection::AudioOutputRing) {
            Some(span) => span.offset,
            None => return Err(IpcSpecError::LayoutArithmeticOverflow),
        };
        let slot_offset = slot
            .checked_mul(self.audio_out_slot_stride_bytes)
            .ok_or(IpcSpecError::LayoutArithmeticOverflow)?;
        let channel_offset = channel
            .checked_mul(self.audio_plane_stride_bytes)
            .ok_or(IpcSpecError::LayoutArithmeticOverflow)?;
        let offset = base
            .checked_add(slot_offset)
            .and_then(|v| v.checked_add(channel_offset))
            .ok_or(IpcSpecError::LayoutArithmeticOverflow)?;
        self.validate_slice_bounds(offset, self.audio_plane_stride_bytes)?;
        Ok(offset)
    }

    pub fn control_slot_offset(
        &self,
        section: RegionSection,
        index: usize,
    ) -> Result<usize, IpcSpecError> {
        match section {
            RegionSection::MidiInputRing | RegionSection::ParamOutputRing => {}
            _ => return Err(IpcSpecError::InvalidControlSection),
        }
        if index >= self.config.control_ring_capacity {
            return Err(IpcSpecError::SlotIndexOutOfRange {
                slot: index,
                slot_count: self.config.control_ring_capacity,
            });
        }
        let base = match self.sections.get(&section) {
            Some(span) => span.offset,
            None => return Err(IpcSpecError::LayoutArithmeticOverflow),
        };
        let item_offset = index
            .checked_mul(CONTROL_EVENT_SLOT_BYTES)
            .ok_or(IpcSpecError::LayoutArithmeticOverflow)?;
        let offset = base
            .checked_add(CACHE_LINE_ALIGNMENT)
            .and_then(|v| v.checked_add(item_offset))
            .ok_or(IpcSpecError::LayoutArithmeticOverflow)?;
        self.validate_slice_bounds(offset, CONTROL_EVENT_SLOT_BYTES)?;
        Ok(offset)
    }

    pub fn validate_slice_bounds(&self, offset: usize, length: usize) -> Result<(), IpcSpecError> {
        let end = offset
            .checked_add(length)
            .ok_or(IpcSpecError::SliceOutOfBounds {
                offset,
                length,
                total_bytes: self.total_bytes,
            })?;
        if end > self.total_bytes {
            return Err(IpcSpecError::SliceOutOfBounds {
                offset,
                length,
                total_bytes: self.total_bytes,
            });
        }
        Ok(())
    }

    pub fn verify_non_overlapping_aligned(&self) -> Result<(), IpcSpecError> {
        let mut previous_end = 0usize;
        for span in self.sections.values() {
            if span.offset % self.cache_line_bytes != 0 {
                return Err(IpcSpecError::UnalignedOffset {
                    offset: span.offset,
                    alignment: self.cache_line_bytes,
                });
            }
            if span.offset < previous_end {
                return Err(IpcSpecError::SectionOverlap {
                    previous_end,
                    next_offset: span.offset,
                });
            }
            let end = span.end().ok_or(IpcSpecError::LayoutArithmeticOverflow)?;
            if end > self.total_bytes {
                return Err(IpcSpecError::SliceOutOfBounds {
                    offset: span.offset,
                    length: span.size,
                    total_bytes: self.total_bytes,
                });
            }
            previous_end = end;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostHello {
    pub magic: [u8; 8],
    pub abi_version: u32,
    pub restart_epoch: u64,
    pub layout_fingerprint: u64,
    pub total_bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SandboxHelloAck {
    pub magic: [u8; 8],
    pub abi_version: u32,
    pub restart_epoch: u64,
    pub layout_fingerprint: u64,
    pub total_bytes: usize,
}

#[derive(Debug, Clone)]
pub struct HandshakeMachine {
    state: HandshakeState,
    local_hello: HostHello,
}

impl HandshakeMachine {
    pub fn new(layout: &ShmRegionLayout, restart_epoch: u64) -> Self {
        Self {
            state: HandshakeState::Disconnected,
            local_hello: HostHello {
                magic: layout.magic(),
                abi_version: layout.abi_version(),
                restart_epoch,
                layout_fingerprint: layout.fingerprint(),
                total_bytes: layout.total_bytes(),
            },
        }
    }

    pub fn state(&self) -> HandshakeState {
        self.state
    }

    pub fn begin_launch(&mut self) -> Result<(), IpcSpecError> {
        match self.state {
            HandshakeState::Disconnected | HandshakeState::Restarting => {
                self.state = HandshakeState::Launching;
                Ok(())
            }
            from => Err(IpcSpecError::InvalidHandshakeTransition {
                from,
                to: HandshakeState::Launching,
            }),
        }
    }

    pub fn mark_process_started(&mut self) -> Result<HostHello, IpcSpecError> {
        if self.state != HandshakeState::Launching {
            return Err(IpcSpecError::InvalidHandshakeTransition {
                from: self.state,
                to: HandshakeState::AwaitingHello,
            });
        }
        self.state = HandshakeState::AwaitingHello;
        Ok(self.local_hello)
    }

    pub fn receive_ack(&mut self, ack: SandboxHelloAck) -> Result<(), IpcSpecError> {
        if self.state != HandshakeState::AwaitingHello {
            return Err(IpcSpecError::InvalidHandshakeTransition {
                from: self.state,
                to: HandshakeState::NegotiatingLayout,
            });
        }
        if ack.magic != self.local_hello.magic {
            self.state = HandshakeState::Faulted;
            return Err(IpcSpecError::MagicMismatch);
        }
        if ack.abi_version != self.local_hello.abi_version {
            self.state = HandshakeState::Faulted;
            return Err(IpcSpecError::AbiVersionMismatch {
                local: self.local_hello.abi_version,
                remote: ack.abi_version,
            });
        }
        if ack.restart_epoch != self.local_hello.restart_epoch {
            self.state = HandshakeState::Faulted;
            return Err(IpcSpecError::EpochMismatch {
                active: self.local_hello.restart_epoch,
                remote: ack.restart_epoch,
            });
        }
        if ack.layout_fingerprint != self.local_hello.layout_fingerprint {
            self.state = HandshakeState::Faulted;
            return Err(IpcSpecError::LayoutFingerprintMismatch {
                local: self.local_hello.layout_fingerprint,
                remote: ack.layout_fingerprint,
            });
        }
        if ack.total_bytes != self.local_hello.total_bytes {
            self.state = HandshakeState::Faulted;
            return Err(IpcSpecError::LayoutSizeMismatch {
                local: self.local_hello.total_bytes,
                remote: ack.total_bytes,
            });
        }
        self.state = HandshakeState::NegotiatingLayout;
        Ok(())
    }

    pub fn confirm_ready(&mut self) -> Result<(), IpcSpecError> {
        if self.state != HandshakeState::NegotiatingLayout {
            return Err(IpcSpecError::InvalidHandshakeTransition {
                from: self.state,
                to: HandshakeState::Ready,
            });
        }
        self.state = HandshakeState::Ready;
        Ok(())
    }

    pub fn enter_bypass(&mut self) -> Result<(), IpcSpecError> {
        match self.state {
            HandshakeState::Ready | HandshakeState::Faulted | HandshakeState::Restarting => {
                self.state = HandshakeState::Bypassed;
                Ok(())
            }
            from => Err(IpcSpecError::InvalidHandshakeTransition {
                from,
                to: HandshakeState::Bypassed,
            }),
        }
    }

    pub fn begin_restart(&mut self, next_epoch: u64) -> Result<(), IpcSpecError> {
        match self.state {
            HandshakeState::Ready
            | HandshakeState::Bypassed
            | HandshakeState::Faulted
            | HandshakeState::AwaitingHello => {
                self.local_hello.restart_epoch = next_epoch;
                self.state = HandshakeState::Restarting;
                Ok(())
            }
            from => Err(IpcSpecError::InvalidHandshakeTransition {
                from,
                to: HandshakeState::Restarting,
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioBlockFrameHeader {
    pub frame_magic: u32,
    pub abi_version: u32,
    pub restart_epoch: u64,
    pub sequence: u64,
    pub frame_count: u32,
    pub channel_count: u32,
    pub control_event_count: u32,
    pub payload_checksum: u64,
    pub header_checksum: u64,
}

pub fn compute_payload_checksum(samples: &[f32], events: &[ControlEventRecord]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS_64;
    for sample in samples {
        hash = fnv1a_step(hash, &sample.to_bits().to_le_bytes());
    }
    for event in events {
        hash = fnv1a_step(hash, &[event.kind.tag()]);
        hash = fnv1a_step(hash, &event.sample_offset.to_le_bytes());
        hash = fnv1a_step(hash, &event.channel_or_param.to_le_bytes());
        hash = fnv1a_step(hash, &event.value_a.to_le_bytes());
        hash = fnv1a_step(hash, &event.value_b.to_le_bytes());
    }
    hash
}

pub fn compute_header_checksum(header: &AudioBlockFrameHeader) -> u64 {
    let mut hash = FNV_OFFSET_BASIS_64;
    hash = fnv1a_step(hash, &header.frame_magic.to_le_bytes());
    hash = fnv1a_step(hash, &header.abi_version.to_le_bytes());
    hash = fnv1a_step(hash, &header.restart_epoch.to_le_bytes());
    hash = fnv1a_step(hash, &header.sequence.to_le_bytes());
    hash = fnv1a_step(hash, &header.frame_count.to_le_bytes());
    hash = fnv1a_step(hash, &header.channel_count.to_le_bytes());
    hash = fnv1a_step(hash, &header.control_event_count.to_le_bytes());
    hash = fnv1a_step(hash, &header.payload_checksum.to_le_bytes());
    hash
}

pub fn build_verified_frame_header(
    restart_epoch: u64,
    sequence: u64,
    frame_count: u32,
    channel_count: u32,
    samples: &[f32],
    events: &[ControlEventRecord],
) -> AudioBlockFrameHeader {
    let payload_checksum = compute_payload_checksum(samples, events);
    let mut header = AudioBlockFrameHeader {
        frame_magic: FRAME_MAGIC_VALUE,
        abi_version: SPEC_ABI_VERSION,
        restart_epoch,
        sequence,
        frame_count,
        channel_count,
        control_event_count: events.len() as u32,
        payload_checksum,
        header_checksum: 0,
    };
    header.header_checksum = compute_header_checksum(&header);
    header
}

pub fn verify_frame_header(
    header: &AudioBlockFrameHeader,
    layout: &ShmRegionLayout,
    samples: &[f32],
    events: &[ControlEventRecord],
) -> Result<(), IpcSpecError> {
    if header.frame_magic != FRAME_MAGIC_VALUE {
        return Err(IpcSpecError::FrameMagicInvalid);
    }
    if header.abi_version != layout.abi_version() {
        return Err(IpcSpecError::AbiVersionMismatch {
            local: layout.abi_version(),
            remote: header.abi_version,
        });
    }
    let computed_header = compute_header_checksum(header);
    if computed_header != header.header_checksum {
        return Err(IpcSpecError::FrameHeaderChecksumMismatch {
            computed: computed_header,
            stored: header.header_checksum,
        });
    }
    let frames = header.frame_count as usize;
    let max_frames = layout.config().max_block_frames;
    if frames == 0 || frames > max_frames {
        return Err(IpcSpecError::FrameLengthInvalid { frames, max_frames });
    }
    let channels = header.channel_count as usize;
    let configured_channels = layout.config().output_channels;
    if channels != configured_channels {
        return Err(IpcSpecError::FrameChannelCountInvalid {
            channels,
            configured: configured_channels,
        });
    }
    let header_events = header.control_event_count as usize;
    if header_events != events.len() {
        return Err(IpcSpecError::FrameEventCountMismatch {
            header_count: header_events,
            actual_count: events.len(),
        });
    }
    let computed_payload = compute_payload_checksum(samples, events);
    if computed_payload != header.payload_checksum {
        return Err(IpcSpecError::FramePayloadChecksumMismatch {
            computed: computed_payload,
            stored: header.payload_checksum,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeadlinePolicy {
    pub sample_rate_hz: u32,
    pub block_frames: usize,
    pub budget_ratio_percent: u8,
    pub consecutive_timeout_trip: u32,
    pub recovery_probe_blocks: u32,
}

impl DeadlinePolicy {
    pub fn validate(&self) -> Result<(), IpcSpecError> {
        if self.sample_rate_hz == 0
            || self.block_frames == 0
            || self.budget_ratio_percent == 0
            || self.budget_ratio_percent > 100
            || self.consecutive_timeout_trip == 0
            || self.recovery_probe_blocks == 0
        {
            return Err(IpcSpecError::InvalidDeadlinePolicy);
        }
        Ok(())
    }

    pub fn deadline_us(&self) -> Result<u64, IpcSpecError> {
        self.validate()?;
        let numerator = (self.block_frames as u128)
            .checked_mul(1_000_000u128)
            .and_then(|v| v.checked_mul(u128::from(self.budget_ratio_percent)))
            .ok_or(IpcSpecError::LayoutArithmeticOverflow)?;
        let denominator = u128::from(self.sample_rate_hz)
            .checked_mul(100u128)
            .ok_or(IpcSpecError::LayoutArithmeticOverflow)?;
        let budget = (numerator / denominator).max(1);
        u64::try_from(budget).map_err(|_| IpcSpecError::LayoutArithmeticOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BypassMode {
    ActiveProcessing,
    SilentFailSafeBypass,
    HalfOpenProbe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputDisposition {
    UseSandboxOutput,
    SilenceBypass,
}

#[derive(Debug, Clone)]
pub struct RealtimeCircuitBreaker {
    policy: DeadlinePolicy,
    deadline_us: u64,
    mode: BypassMode,
    consecutive_timeouts: u32,
    total_timeouts: u64,
    healthy_probe_streak: u32,
}

impl RealtimeCircuitBreaker {
    pub fn new(policy: DeadlinePolicy) -> Result<Self, IpcSpecError> {
        let deadline_us = policy.deadline_us()?;
        Ok(Self {
            policy,
            deadline_us,
            mode: BypassMode::ActiveProcessing,
            consecutive_timeouts: 0,
            total_timeouts: 0,
            healthy_probe_streak: 0,
        })
    }

    pub fn mode(&self) -> BypassMode {
        self.mode
    }

    pub fn deadline_us(&self) -> u64 {
        self.deadline_us
    }

    pub fn consecutive_timeouts(&self) -> u32 {
        self.consecutive_timeouts
    }

    pub fn total_timeouts(&self) -> u64 {
        self.total_timeouts
    }

    pub fn record_block_timing(&mut self, elapsed_us: u64) -> OutputDisposition {
        let timed_out = elapsed_us > self.deadline_us;
        match self.mode {
            BypassMode::ActiveProcessing => {
                if timed_out {
                    self.total_timeouts = self.total_timeouts.saturating_add(1);
                    self.consecutive_timeouts = self.consecutive_timeouts.saturating_add(1);
                    if self.consecutive_timeouts >= self.policy.consecutive_timeout_trip {
                        self.mode = BypassMode::SilentFailSafeBypass;
                        self.healthy_probe_streak = 0;
                    }
                    OutputDisposition::SilenceBypass
                } else {
                    self.consecutive_timeouts = 0;
                    OutputDisposition::UseSandboxOutput
                }
            }
            BypassMode::SilentFailSafeBypass => {
                if timed_out {
                    self.total_timeouts = self.total_timeouts.saturating_add(1);
                }
                OutputDisposition::SilenceBypass
            }
            BypassMode::HalfOpenProbe => {
                if timed_out {
                    self.total_timeouts = self.total_timeouts.saturating_add(1);
                    self.consecutive_timeouts = self.policy.consecutive_timeout_trip;
                    self.healthy_probe_streak = 0;
                    self.mode = BypassMode::SilentFailSafeBypass;
                    OutputDisposition::SilenceBypass
                } else {
                    self.healthy_probe_streak = self.healthy_probe_streak.saturating_add(1);
                    if self.healthy_probe_streak >= self.policy.recovery_probe_blocks {
                        self.mode = BypassMode::ActiveProcessing;
                        self.consecutive_timeouts = 0;
                        self.healthy_probe_streak = 0;
                        OutputDisposition::UseSandboxOutput
                    } else {
                        OutputDisposition::SilenceBypass
                    }
                }
            }
        }
    }

    pub fn begin_half_open_probe(&mut self) -> bool {
        if self.mode == BypassMode::SilentFailSafeBypass {
            self.mode = BypassMode::HalfOpenProbe;
            self.healthy_probe_streak = 0;
            true
        } else {
            false
        }
    }

    pub fn force_bypass(&mut self) {
        self.mode = BypassMode::SilentFailSafeBypass;
        self.healthy_probe_streak = 0;
    }

    pub fn reset_active(&mut self) {
        self.mode = BypassMode::ActiveProcessing;
        self.consecutive_timeouts = 0;
        self.healthy_probe_streak = 0;
    }
}

pub fn fill_fail_safe_silence(buffer: &mut [f32]) {
    for sample in buffer.iter_mut() {
        *sample = 0.0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupervisorHealth {
    Operational,
    Restarting,
    Quarantined,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameAcceptDecision {
    Accept { sequence: u64 },
    DropStaleEpoch { frame_epoch: u64, active_epoch: u64 },
    BypassSilent,
}

#[derive(Debug, Clone)]
pub struct SandboxSessionSupervisor {
    layout: ShmRegionLayout,
    handshake: HandshakeMachine,
    breaker: RealtimeCircuitBreaker,
    active_epoch: u64,
    next_sequence: u64,
    restart_count: u32,
    max_restarts: u32,
    health: SupervisorHealth,
    retired_epochs: BTreeSet<u64>,
    dropped_stale_by_epoch: BTreeMap<u64, u64>,
}

impl SandboxSessionSupervisor {
    pub fn new(
        layout: ShmRegionLayout,
        policy: DeadlinePolicy,
        max_restarts: u32,
    ) -> Result<Self, IpcSpecError> {
        let breaker = RealtimeCircuitBreaker::new(policy)?;
        let handshake = HandshakeMachine::new(&layout, 1);
        Ok(Self {
            layout,
            handshake,
            breaker,
            active_epoch: 1,
            next_sequence: 0,
            restart_count: 0,
            max_restarts,
            health: SupervisorHealth::Operational,
            retired_epochs: BTreeSet::new(),
            dropped_stale_by_epoch: BTreeMap::new(),
        })
    }

    pub fn active_epoch(&self) -> u64 {
        self.active_epoch
    }

    pub fn health(&self) -> SupervisorHealth {
        self.health
    }

    pub fn handshake(&self) -> &HandshakeMachine {
        &self.handshake
    }

    pub fn handshake_mut(&mut self) -> &mut HandshakeMachine {
        &mut self.handshake
    }

    pub fn breaker(&self) -> &RealtimeCircuitBreaker {
        &self.breaker
    }

    pub fn breaker_mut(&mut self) -> &mut RealtimeCircuitBreaker {
        &mut self.breaker
    }

    pub fn retired_epochs(&self) -> &BTreeSet<u64> {
        &self.retired_epochs
    }

    pub fn dropped_stale_by_epoch(&self) -> &BTreeMap<u64, u64> {
        &self.dropped_stale_by_epoch
    }

    pub fn handle_sandbox_crash(&mut self) -> Result<u64, IpcSpecError> {
        self.breaker.force_bypass();
        if self.restart_count >= self.max_restarts {
            self.health = SupervisorHealth::Quarantined;
            let _ = self.handshake.enter_bypass();
            return Err(IpcSpecError::RestartQuarantined {
                max_restarts: self.max_restarts,
            });
        }
        let next_epoch = self
            .active_epoch
            .checked_add(1)
            .ok_or(IpcSpecError::EpochOverflow)?;
        self.retired_epochs.insert(self.active_epoch);
        self.active_epoch = next_epoch;
        self.restart_count = self.restart_count.saturating_add(1);
        self.next_sequence = 0;
        self.health = SupervisorHealth::Restarting;
        self.handshake.begin_restart(next_epoch)?;
        Ok(next_epoch)
    }

    pub fn complete_hot_restart(&mut self, ack: SandboxHelloAck) -> Result<(), IpcSpecError> {
        if self.health == SupervisorHealth::Quarantined {
            return Err(IpcSpecError::RestartQuarantined {
                max_restarts: self.max_restarts,
            });
        }
        self.handshake.begin_launch()?;
        let _ = self.handshake.mark_process_started()?;
        self.handshake.receive_ack(ack)?;
        self.handshake.confirm_ready()?;
        self.breaker.reset_active();
        self.health = SupervisorHealth::Operational;
        Ok(())
    }

    pub fn ingest_frame(
        &mut self,
        header: &AudioBlockFrameHeader,
        samples: &[f32],
        events: &[ControlEventRecord],
        elapsed_us: u64,
        output_buffer: &mut [f32],
    ) -> Result<FrameAcceptDecision, IpcSpecError> {
        if self.health == SupervisorHealth::Quarantined {
            fill_fail_safe_silence(output_buffer);
            return Ok(FrameAcceptDecision::BypassSilent);
        }
        if header.restart_epoch < self.active_epoch {
            let entry = self
                .dropped_stale_by_epoch
                .entry(header.restart_epoch)
                .or_insert(0);
            *entry = entry.saturating_add(1);
            fill_fail_safe_silence(output_buffer);
            return Ok(FrameAcceptDecision::DropStaleEpoch {
                frame_epoch: header.restart_epoch,
                active_epoch: self.active_epoch,
            });
        }
        if header.restart_epoch > self.active_epoch {
            fill_fail_safe_silence(output_buffer);
            return Err(IpcSpecError::FutureEpochRejected {
                current: self.active_epoch,
                frame_epoch: header.restart_epoch,
            });
        }
        if self.handshake.state() != HandshakeState::Ready {
            fill_fail_safe_silence(output_buffer);
            return Err(IpcSpecError::SessionNotReady {
                state: self.handshake.state(),
            });
        }
        verify_frame_header(header, &self.layout, samples, events)?;
        if header.sequence != self.next_sequence {
            fill_fail_safe_silence(output_buffer);
            return Err(IpcSpecError::SequenceDiscontinuity {
                target: self.next_sequence,
                actual: header.sequence,
            });
        }
        self.next_sequence = self.next_sequence.saturating_add(1);
        match self.breaker.record_block_timing(elapsed_us) {
            OutputDisposition::UseSandboxOutput => {
                let copy_len = output_buffer.len().min(samples.len());
                output_buffer[..copy_len].copy_from_slice(&samples[..copy_len]);
                if copy_len < output_buffer.len() {
                    fill_fail_safe_silence(&mut output_buffer[copy_len..]);
                }
                Ok(FrameAcceptDecision::Accept {
                    sequence: header.sequence,
                })
            }
            OutputDisposition::SilenceBypass => {
                fill_fail_safe_silence(output_buffer);
                Ok(FrameAcceptDecision::BypassSilent)
            }
        }
    }
}
