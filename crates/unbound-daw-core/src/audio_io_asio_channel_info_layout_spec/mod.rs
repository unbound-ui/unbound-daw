use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_MASK_WORDS: usize = 4;
const BITS_PER_WORD: usize = 64;
const MAX_ASIO_CHANNELS: u16 = 256;
const MAX_ASIO_NAME_BYTES: usize = 32;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsioChannelDirection {
    Input,
    Output,
}

impl AsioChannelDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Output => "输出",
        }
    }

    fn tag_byte(self) -> u8 {
        match self {
            Self::Input => 1,
            Self::Output => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsioSampleType {
    Int16Msb,
    Int24Msb,
    Int32Msb,
    Float32Msb,
    Float64Msb,
    Int32Msb16,
    Int32Msb18,
    Int32Msb20,
    Int32Msb24,
    Int16Lsb,
    Int24Lsb,
    Int32Lsb,
    Float32Lsb,
    Float64Lsb,
    Int32Lsb16,
    Int32Lsb18,
    Int32Lsb20,
    Int32Lsb24,
    DsdInt8Lsb1,
    DsdInt8Msb1,
    DsdInt8Ner8,
}

impl AsioSampleType {
    pub fn container_bytes(self) -> u8 {
        match self {
            Self::DsdInt8Lsb1 | Self::DsdInt8Msb1 | Self::DsdInt8Ner8 => 1,
            Self::Int16Msb | Self::Int16Lsb => 2,
            Self::Int24Msb | Self::Int24Lsb => 3,
            Self::Int32Msb
            | Self::Float32Msb
            | Self::Int32Msb16
            | Self::Int32Msb18
            | Self::Int32Msb20
            | Self::Int32Msb24
            | Self::Int32Lsb
            | Self::Float32Lsb
            | Self::Int32Lsb16
            | Self::Int32Lsb18
            | Self::Int32Lsb20
            | Self::Int32Lsb24 => 4,
            Self::Float64Msb | Self::Float64Lsb => 8,
        }
    }

    pub fn valid_bits(self) -> u8 {
        match self {
            Self::DsdInt8Lsb1 | Self::DsdInt8Msb1 | Self::DsdInt8Ner8 => 8,
            Self::Int16Msb | Self::Int16Lsb | Self::Int32Msb16 | Self::Int32Lsb16 => 16,
            Self::Int32Msb18 | Self::Int32Lsb18 => 18,
            Self::Int32Msb20 | Self::Int32Lsb20 => 20,
            Self::Int24Msb | Self::Int24Lsb | Self::Int32Msb24 | Self::Int32Lsb24 => 24,
            Self::Int32Msb | Self::Int32Lsb | Self::Float32Msb | Self::Float32Lsb => 32,
            Self::Float64Msb | Self::Float64Lsb => 64,
        }
    }

    pub fn is_little_endian(self) -> bool {
        matches!(
            self,
            Self::Int16Lsb
                | Self::Int24Lsb
                | Self::Int32Lsb
                | Self::Float32Lsb
                | Self::Float64Lsb
                | Self::Int32Lsb16
                | Self::Int32Lsb18
                | Self::Int32Lsb20
                | Self::Int32Lsb24
                | Self::DsdInt8Lsb1
                | Self::DsdInt8Ner8
        )
    }

    pub fn is_float(self) -> bool {
        matches!(
            self,
            Self::Float32Msb | Self::Float64Msb | Self::Float32Lsb | Self::Float64Lsb
        )
    }

    pub fn is_dsd(self) -> bool {
        matches!(
            self,
            Self::DsdInt8Lsb1 | Self::DsdInt8Msb1 | Self::DsdInt8Ner8
        )
    }

    pub fn is_packed_24bit(self) -> bool {
        matches!(self, Self::Int24Msb | Self::Int24Lsb)
    }

    pub fn natural_alignment_bytes(self) -> u8 {
        match self.container_bytes() {
            1 | 3 => 1,
            2 => 2,
            4 => 4,
            _ => 8,
        }
    }

    pub fn is_host_native_friendly(self) -> bool {
        matches!(
            self,
            Self::Int16Lsb
                | Self::Int32Lsb
                | Self::Int32Lsb24
                | Self::Float32Lsb
                | Self::Float64Lsb
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Int16Msb => "16位大端整型",
            Self::Int24Msb => "24位紧缩大端整型",
            Self::Int32Msb => "32位大端整型",
            Self::Float32Msb => "32位大端浮点",
            Self::Float64Msb => "64位大端浮点",
            Self::Int32Msb16 => "32位容器16位有效大端整型",
            Self::Int32Msb18 => "32位容器18位有效大端整型",
            Self::Int32Msb20 => "32位容器20位有效大端整型",
            Self::Int32Msb24 => "32位容器24位有效大端整型",
            Self::Int16Lsb => "16位小端整型",
            Self::Int24Lsb => "24位紧缩小端整型",
            Self::Int32Lsb => "32位小端整型",
            Self::Float32Lsb => "32位小端浮点",
            Self::Float64Lsb => "64位小端浮点",
            Self::Int32Lsb16 => "32位容器16位有效小端整型",
            Self::Int32Lsb18 => "32位容器18位有效小端整型",
            Self::Int32Lsb20 => "32位容器20位有效小端整型",
            Self::Int32Lsb24 => "32位容器24位有效小端整型",
            Self::DsdInt8Lsb1 => "DSD单比特小端字节流",
            Self::DsdInt8Msb1 => "DSD单比特大端字节流",
            Self::DsdInt8Ner8 => "DSD无字节序反转字节流",
        }
    }

    fn tag_byte(self) -> u8 {
        match self {
            Self::Int16Msb => 1,
            Self::Int24Msb => 2,
            Self::Int32Msb => 3,
            Self::Float32Msb => 4,
            Self::Float64Msb => 5,
            Self::Int32Msb16 => 6,
            Self::Int32Msb18 => 7,
            Self::Int32Msb20 => 8,
            Self::Int32Msb24 => 9,
            Self::Int16Lsb => 10,
            Self::Int24Lsb => 11,
            Self::Int32Lsb => 12,
            Self::Float32Lsb => 13,
            Self::Float64Lsb => 14,
            Self::Int32Lsb16 => 15,
            Self::Int32Lsb18 => 16,
            Self::Int32Lsb20 => 17,
            Self::Int32Lsb24 => 18,
            Self::DsdInt8Lsb1 => 19,
            Self::DsdInt8Msb1 => 20,
            Self::DsdInt8Ner8 => 21,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StereoRole {
    Mono,
    Left,
    Right,
}

impl StereoRole {
    fn tag_byte(self) -> u8 {
        match self {
            Self::Mono => 0,
            Self::Left => 1,
            Self::Right => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StereoPairingMode {
    IndependentMono,
    AdjacentEvenOddPairs,
    ExplicitPairs,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StereoPairBinding {
    pub left_channel: u16,
    pub right_channel: u16,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioChannelInfo {
    pub index: u16,
    pub direction: AsioChannelDirection,
    pub name: String,
    pub is_active: bool,
    pub channel_group: u16,
    pub sample_type: AsioSampleType,
    pub clock_domain_id: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct ChannelActivationMask {
    words: [u64; MAX_MASK_WORDS],
}

impl ChannelActivationMask {
    pub fn empty() -> Self {
        Self {
            words: [0; MAX_MASK_WORDS],
        }
    }

    pub fn from_words(words: [u64; MAX_MASK_WORDS]) -> Self {
        Self { words }
    }

    pub fn from_indices(
        direction: AsioChannelDirection,
        indices: &[u16],
    ) -> Result<Self, AsioChannelSpecError> {
        let mut mask = Self::empty();
        for &index in indices {
            mask.set(direction, index)?;
        }
        Ok(mask)
    }

    pub fn set(
        &mut self,
        direction: AsioChannelDirection,
        index: u16,
    ) -> Result<(), AsioChannelSpecError> {
        if index >= MAX_ASIO_CHANNELS {
            return Err(AsioChannelSpecError::ChannelIndexOutOfBounds {
                direction,
                index,
                limit: MAX_ASIO_CHANNELS,
            });
        }
        let word_idx = usize::from(index) / BITS_PER_WORD;
        let bit_idx = usize::from(index) % BITS_PER_WORD;
        self.words[word_idx] |= 1u64 << bit_idx;
        Ok(())
    }

    pub fn clear(
        &mut self,
        direction: AsioChannelDirection,
        index: u16,
    ) -> Result<(), AsioChannelSpecError> {
        if index >= MAX_ASIO_CHANNELS {
            return Err(AsioChannelSpecError::ChannelIndexOutOfBounds {
                direction,
                index,
                limit: MAX_ASIO_CHANNELS,
            });
        }
        let word_idx = usize::from(index) / BITS_PER_WORD;
        let bit_idx = usize::from(index) % BITS_PER_WORD;
        self.words[word_idx] &= !(1u64 << bit_idx);
        Ok(())
    }

    pub fn is_set(&self, index: u16) -> bool {
        if index >= MAX_ASIO_CHANNELS {
            return false;
        }
        let word_idx = usize::from(index) / BITS_PER_WORD;
        let bit_idx = usize::from(index) % BITS_PER_WORD;
        (self.words[word_idx] & (1u64 << bit_idx)) != 0
    }

    pub fn active_count(&self) -> u16 {
        let mut total: u32 = 0;
        for word in self.words {
            total += word.count_ones();
        }
        total as u16
    }

    pub fn highest_active_index(&self) -> Option<u16> {
        let mut word_idx = MAX_MASK_WORDS;
        while word_idx > 0 {
            word_idx -= 1;
            let word = self.words[word_idx];
            if word != 0 {
                let highest_bit = 63 - word.leading_zeros() as usize;
                return Some((word_idx * BITS_PER_WORD + highest_bit) as u16);
            }
        }
        None
    }

    pub fn active_indices(&self) -> Vec<u16> {
        let mut out = Vec::new();
        for (word_idx, &word) in self.words.iter().enumerate() {
            if word == 0 {
                continue;
            }
            let mut remaining = word;
            while remaining != 0 {
                let bit = remaining.trailing_zeros() as usize;
                out.push((word_idx * BITS_PER_WORD + bit) as u16);
                remaining &= remaining - 1;
            }
        }
        out
    }

    pub fn first_out_of_range_bit(&self, channel_count: u16) -> Option<u16> {
        for index in self.active_indices() {
            if index >= channel_count {
                return Some(index);
            }
        }
        None
    }

    pub fn words(&self) -> [u64; MAX_MASK_WORDS] {
        self.words
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioMaskAlignmentPolicy {
    pub max_active_inputs: u16,
    pub max_active_outputs: u16,
    pub block_granularity: u16,
    pub require_contiguous_from_zero: bool,
    pub require_uniform_group_sample_type: bool,
    pub require_uniform_active_sample_type: bool,
    pub forbid_mixed_dsd_and_pcm: bool,
    pub require_driver_active_sync: bool,
    pub input_pairing: StereoPairingMode,
    pub output_pairing: StereoPairingMode,
    pub explicit_input_pairs: Vec<StereoPairBinding>,
    pub explicit_output_pairs: Vec<StereoPairBinding>,
    pub buffer_alignment_bytes: u16,
}

impl Default for AsioMaskAlignmentPolicy {
    fn default() -> Self {
        Self {
            max_active_inputs: 64,
            max_active_outputs: 64,
            block_granularity: 2,
            require_contiguous_from_zero: false,
            require_uniform_group_sample_type: true,
            require_uniform_active_sample_type: false,
            forbid_mixed_dsd_and_pcm: true,
            require_driver_active_sync: false,
            input_pairing: StereoPairingMode::AdjacentEvenOddPairs,
            output_pairing: StereoPairingMode::AdjacentEvenOddPairs,
            explicit_input_pairs: Vec::new(),
            explicit_output_pairs: Vec::new(),
            buffer_alignment_bytes: 32,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioChannelLayoutTable {
    pub driver_id: String,
    pub input_channels: Vec<AsioChannelInfo>,
    pub output_channels: Vec<AsioChannelInfo>,
    pub preferred_buffer_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelBufferSlot {
    pub direction: AsioChannelDirection,
    pub channel_index: u16,
    pub channel_group: u16,
    pub sample_type: AsioSampleType,
    pub stereo_role: StereoRole,
    pub pair_partner: Option<u16>,
    pub bytes_per_frame: u8,
    pub buffer_bytes_unaligned: usize,
    pub buffer_bytes_aligned: usize,
    pub byte_offset: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupChannelSummary {
    pub direction: AsioChannelDirection,
    pub group_id: u16,
    pub total_channels: u16,
    pub active_channels: u16,
    pub sample_types: BTreeSet<AsioSampleType>,
    pub clock_domains: BTreeSet<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaskSyncDiff {
    pub to_activate: Vec<u16>,
    pub to_deactivate: Vec<u16>,
}

impl MaskSyncDiff {
    pub fn is_synced(&self) -> bool {
        self.to_activate.is_empty() && self.to_deactivate.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioActivationAlignmentReport {
    pub driver_id: String,
    pub input_mask: ChannelActivationMask,
    pub output_mask: ChannelActivationMask,
    pub input_sync_diff: MaskSyncDiff,
    pub output_sync_diff: MaskSyncDiff,
    pub active_slots: Vec<ChannelBufferSlot>,
    pub group_summaries: BTreeMap<(AsioChannelDirection, u16), GroupChannelSummary>,
    pub total_buffer_pool_bytes: usize,
    pub paired_stereo_groups: u16,
    pub warnings_zh: Vec<String>,
    pub layout_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryAuditReport {
    pub checked_drivers: usize,
    pub valid_drivers: BTreeSet<String>,
    pub failed_drivers: BTreeMap<String, String>,
    pub total_pool_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AsioChannelSpecError {
    EmptyDriverId,
    ChannelIndexOutOfBounds {
        direction: AsioChannelDirection,
        index: u16,
        limit: u16,
    },
    DuplicateChannelIndex {
        direction: AsioChannelDirection,
        index: u16,
    },
    NonSequentialChannelIndex {
        direction: AsioChannelDirection,
        expected: u16,
        actual: u16,
    },
    DirectionMismatch {
        expected: AsioChannelDirection,
        actual: AsioChannelDirection,
        index: u16,
    },
    EmptyChannelName {
        direction: AsioChannelDirection,
        index: u16,
    },
    ChannelNameTooLong {
        direction: AsioChannelDirection,
        index: u16,
        byte_len: usize,
        max_len: usize,
    },
    InvalidBufferFrames {
        frames: u32,
    },
    InvalidAlignmentBytes {
        alignment: u16,
    },
    InvalidBlockGranularity {
        granularity: u16,
    },
    MaskBitOutOfRange {
        direction: AsioChannelDirection,
        index: u16,
        channel_count: u16,
    },
    ActiveChannelLimitExceeded {
        direction: AsioChannelDirection,
        active: u16,
        limit: u16,
    },
    NonContiguousActiveMask {
        direction: AsioChannelDirection,
        missing_index: u16,
    },
    GranularityAlignmentMismatch {
        direction: AsioChannelDirection,
        active: u16,
        granularity: u16,
    },
    GroupSampleTypeConflict {
        direction: AsioChannelDirection,
        group_id: u16,
    },
    ActiveSampleTypeConflict {
        direction: AsioChannelDirection,
    },
    MixedDsdAndPcmActive,
    DriverActiveStateDrift {
        direction: AsioChannelDirection,
        to_activate: usize,
        to_deactivate: usize,
    },
    StereoPairIncomplete {
        direction: AsioChannelDirection,
        channel: u16,
        partner: u16,
    },
    StereoPairGroupMismatch {
        direction: AsioChannelDirection,
        left: u16,
        right: u16,
        left_group: u16,
        right_group: u16,
    },
    StereoPairSampleTypeMismatch {
        direction: AsioChannelDirection,
        left: u16,
        right: u16,
    },
    InvalidExplicitPair {
        direction: AsioChannelDirection,
        left: u16,
        right: u16,
    },
    OverlappingExplicitPair {
        direction: AsioChannelDirection,
        channel: u16,
    },
    EmptyActivationSelection,
    BufferSizeOverflow,
    RegistryDriverAlreadyExists {
        driver_id: String,
    },
    RegistryDriverNotFound {
        driver_id: String,
    },
}

impl AsioChannelSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyDriverId => "驱动标识不能为空".to_string(),
            Self::ChannelIndexOutOfBounds {
                direction,
                index,
                limit,
            } => format!(
                "{}通道索引 {} 超出最大位掩码上限 {}",
                direction.label_zh(),
                index,
                limit
            ),
            Self::DuplicateChannelIndex { direction, index } => {
                format!("{}通道列表存在重复索引 {}", direction.label_zh(), index)
            }
            Self::NonSequentialChannelIndex {
                direction,
                expected,
                actual,
            } => format!(
                "{}通道索引未从零连续递增，期望 {} 但收到 {}",
                direction.label_zh(),
                expected,
                actual
            ),
            Self::DirectionMismatch {
                expected,
                actual,
                index,
            } => format!(
                "通道 {} 方向不匹配，期望{}通道但声明为{}通道",
                index,
                expected.label_zh(),
                actual.label_zh()
            ),
            Self::EmptyChannelName { direction, index } => {
                format!("{}通道 {} 名称不能为空", direction.label_zh(), index)
            }
            Self::ChannelNameTooLong {
                direction,
                index,
                byte_len,
                max_len,
            } => format!(
                "{}通道 {} 名称字节长度 {} 超过规范上限 {}",
                direction.label_zh(),
                index,
                byte_len,
                max_len
            ),
            Self::InvalidBufferFrames { frames } => {
                format!("首选缓冲帧数 {} 无效，必须大于零", frames)
            }
            Self::InvalidAlignmentBytes { alignment } => {
                format!("缓冲区字节对齐值 {} 无效，必须为非零的二的幂", alignment)
            }
            Self::InvalidBlockGranularity { granularity } => {
                format!("通道激活块对齐粒度 {} 无效，必须大于零", granularity)
            }
            Self::MaskBitOutOfRange {
                direction,
                index,
                channel_count,
            } => format!(
                "{}激活位掩码置位了越界通道 {}，设备仅声明 {} 个通道",
                direction.label_zh(),
                index,
                channel_count
            ),
            Self::ActiveChannelLimitExceeded {
                direction,
                active,
                limit,
            } => format!(
                "{}激活通道数 {} 超过策略允许上限 {}",
                direction.label_zh(),
                active,
                limit
            ),
            Self::NonContiguousActiveMask {
                direction,
                missing_index,
            } => format!(
                "{}激活位掩码未从零号通道连续激活，缺失索引 {}",
                direction.label_zh(),
                missing_index
            ),
            Self::GranularityAlignmentMismatch {
                direction,
                active,
                granularity,
            } => format!(
                "{}激活通道数 {} 未对齐至块粒度 {}",
                direction.label_zh(),
                active,
                granularity
            ),
            Self::GroupSampleTypeConflict {
                direction,
                group_id,
            } => format!(
                "{}通道组 {} 内存在不一致的采样类型",
                direction.label_zh(),
                group_id
            ),
            Self::ActiveSampleTypeConflict { direction } => {
                format!("{}已激活通道间存在不一致的采样类型", direction.label_zh())
            }
            Self::MixedDsdAndPcmActive => {
                "禁止在同一激活集合中混用原生字节流音频格式与脉冲编码调制格式".to_string()
            }
            Self::DriverActiveStateDrift {
                direction,
                to_activate,
                to_deactivate,
            } => format!(
                "{}激活位掩码与驱动上报状态漂移，待开启 {} 路，待关闭 {} 路",
                direction.label_zh(),
                to_activate,
                to_deactivate
            ),
            Self::StereoPairIncomplete {
                direction,
                channel,
                partner,
            } => format!(
                "{}立体声配对不完整，通道 {} 已激活但配对通道 {} 未激活",
                direction.label_zh(),
                channel,
                partner
            ),
            Self::StereoPairGroupMismatch {
                direction,
                left,
                right,
                left_group,
                right_group,
            } => format!(
                "{}立体声配对通道 {} 与 {} 组号不一致，分别为组 {} 与组 {}",
                direction.label_zh(),
                left,
                right,
                left_group,
                right_group
            ),
            Self::StereoPairSampleTypeMismatch {
                direction,
                left,
                right,
            } => format!(
                "{}立体声配对通道 {} 与 {} 采样类型不一致",
                direction.label_zh(),
                left,
                right
            ),
            Self::InvalidExplicitPair {
                direction,
                left,
                right,
            } => format!(
                "{}显式立体声配对声明无效，左通道 {} 与右通道 {} 非法或越界",
                direction.label_zh(),
                left,
                right
            ),
            Self::OverlappingExplicitPair { direction, channel } => format!(
                "{}显式立体声配对表存在通道 {} 重复绑定",
                direction.label_zh(),
                channel
            ),
            Self::EmptyActivationSelection => {
                "输入与输出激活位掩码均为空，至少需激活一路通道".to_string()
            }
            Self::BufferSizeOverflow => "通道缓冲区字节尺寸计算发生整数溢出".to_string(),
            Self::RegistryDriverAlreadyExists { driver_id } => {
                format!("注册表中已存在驱动标识 {}", driver_id)
            }
            Self::RegistryDriverNotFound { driver_id } => {
                format!("注册表中未找到驱动标识 {}", driver_id)
            }
        }
    }
}

impl fmt::Display for AsioChannelSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for AsioChannelSpecError {}

pub fn align_up_usize(value: usize, alignment: usize) -> Result<usize, AsioChannelSpecError> {
    if alignment == 0 || !alignment.is_power_of_two() {
        return Err(AsioChannelSpecError::InvalidAlignmentBytes {
            alignment: alignment as u16,
        });
    }
    let mask = alignment - 1;
    value
        .checked_add(mask)
        .map(|sum| sum & !mask)
        .ok_or(AsioChannelSpecError::BufferSizeOverflow)
}

pub fn extract_driver_active_mask(
    direction: AsioChannelDirection,
    channels: &[AsioChannelInfo],
) -> Result<ChannelActivationMask, AsioChannelSpecError> {
    let mut mask = ChannelActivationMask::empty();
    for ch in channels {
        if ch.is_active {
            mask.set(direction, ch.index)?;
        }
    }
    Ok(mask)
}

pub fn compute_mask_sync_diff(
    requested: ChannelActivationMask,
    driver_reported: ChannelActivationMask,
) -> MaskSyncDiff {
    let mut to_activate = Vec::new();
    let mut to_deactivate = Vec::new();
    for index in 0..MAX_ASIO_CHANNELS {
        let req = requested.is_set(index);
        let drv = driver_reported.is_set(index);
        if req && !drv {
            to_activate.push(index);
        } else if !req && drv {
            to_deactivate.push(index);
        }
    }
    MaskSyncDiff {
        to_activate,
        to_deactivate,
    }
}

pub fn validate_channel_table(
    table: &AsioChannelLayoutTable,
    policy: &AsioMaskAlignmentPolicy,
) -> Result<(), AsioChannelSpecError> {
    if table.driver_id.trim().is_empty() {
        return Err(AsioChannelSpecError::EmptyDriverId);
    }
    if table.preferred_buffer_frames == 0 {
        return Err(AsioChannelSpecError::InvalidBufferFrames {
            frames: table.preferred_buffer_frames,
        });
    }
    if policy.buffer_alignment_bytes == 0 || !policy.buffer_alignment_bytes.is_power_of_two() {
        return Err(AsioChannelSpecError::InvalidAlignmentBytes {
            alignment: policy.buffer_alignment_bytes,
        });
    }
    if policy.block_granularity == 0 {
        return Err(AsioChannelSpecError::InvalidBlockGranularity {
            granularity: policy.block_granularity,
        });
    }

    validate_direction_channels(
        AsioChannelDirection::Input,
        &table.input_channels,
        policy.require_uniform_group_sample_type,
    )?;
    validate_direction_channels(
        AsioChannelDirection::Output,
        &table.output_channels,
        policy.require_uniform_group_sample_type,
    )?;
    Ok(())
}

fn validate_direction_channels(
    direction: AsioChannelDirection,
    channels: &[AsioChannelInfo],
    require_uniform_group_sample_type: bool,
) -> Result<(), AsioChannelSpecError> {
    if channels.len() > usize::from(MAX_ASIO_CHANNELS) {
        return Err(AsioChannelSpecError::ChannelIndexOutOfBounds {
            direction,
            index: MAX_ASIO_CHANNELS,
            limit: MAX_ASIO_CHANNELS,
        });
    }

    let mut seen_indices = BTreeSet::new();
    let mut group_sample_types: BTreeMap<u16, AsioSampleType> = BTreeMap::new();

    for (pos, ch) in channels.iter().enumerate() {
        if ch.direction != direction {
            return Err(AsioChannelSpecError::DirectionMismatch {
                expected: direction,
                actual: ch.direction,
                index: ch.index,
            });
        }
        if ch.index >= MAX_ASIO_CHANNELS {
            return Err(AsioChannelSpecError::ChannelIndexOutOfBounds {
                direction,
                index: ch.index,
                limit: MAX_ASIO_CHANNELS,
            });
        }
        if !seen_indices.insert(ch.index) {
            return Err(AsioChannelSpecError::DuplicateChannelIndex {
                direction,
                index: ch.index,
            });
        }
        let expected_index = pos as u16;
        if ch.index != expected_index {
            return Err(AsioChannelSpecError::NonSequentialChannelIndex {
                direction,
                expected: expected_index,
                actual: ch.index,
            });
        }
        if ch.name.trim().is_empty() {
            return Err(AsioChannelSpecError::EmptyChannelName {
                direction,
                index: ch.index,
            });
        }
        if ch.name.len() > MAX_ASIO_NAME_BYTES {
            return Err(AsioChannelSpecError::ChannelNameTooLong {
                direction,
                index: ch.index,
                byte_len: ch.name.len(),
                max_len: MAX_ASIO_NAME_BYTES,
            });
        }
        if require_uniform_group_sample_type {
            if let Some(&prev_type) = group_sample_types.get(&ch.channel_group) {
                if prev_type != ch.sample_type {
                    return Err(AsioChannelSpecError::GroupSampleTypeConflict {
                        direction,
                        group_id: ch.channel_group,
                    });
                }
            } else {
                group_sample_types.insert(ch.channel_group, ch.sample_type);
            }
        }
    }

    Ok(())
}

fn build_pair_map(
    direction: AsioChannelDirection,
    channels: &[AsioChannelInfo],
    mode: StereoPairingMode,
    explicit_pairs: &[StereoPairBinding],
) -> Result<BTreeMap<u16, (StereoRole, u16)>, AsioChannelSpecError> {
    let mut map = BTreeMap::new();
    let count = channels.len() as u16;

    match mode {
        StereoPairingMode::IndependentMono => {}
        StereoPairingMode::AdjacentEvenOddPairs => {
            let mut idx: u16 = 0;
            while idx + 1 < count {
                let left = idx;
                let right = idx + 1;
                map.insert(left, (StereoRole::Left, right));
                map.insert(right, (StereoRole::Right, left));
                idx += 2;
            }
        }
        StereoPairingMode::ExplicitPairs => {
            for binding in explicit_pairs {
                if binding.left_channel == binding.right_channel
                    || binding.left_channel >= count
                    || binding.right_channel >= count
                {
                    return Err(AsioChannelSpecError::InvalidExplicitPair {
                        direction,
                        left: binding.left_channel,
                        right: binding.right_channel,
                    });
                }
                if map.contains_key(&binding.left_channel) {
                    return Err(AsioChannelSpecError::OverlappingExplicitPair {
                        direction,
                        channel: binding.left_channel,
                    });
                }
                if map.contains_key(&binding.right_channel) {
                    return Err(AsioChannelSpecError::OverlappingExplicitPair {
                        direction,
                        channel: binding.right_channel,
                    });
                }
                map.insert(
                    binding.left_channel,
                    (StereoRole::Left, binding.right_channel),
                );
                map.insert(
                    binding.right_channel,
                    (StereoRole::Right, binding.left_channel),
                );
            }
        }
    }

    Ok(map)
}

fn validate_and_collect_direction(
    direction: AsioChannelDirection,
    channels: &[AsioChannelInfo],
    requested_mask: ChannelActivationMask,
    max_active: u16,
    pairing_mode: StereoPairingMode,
    explicit_pairs: &[StereoPairBinding],
    policy: &AsioMaskAlignmentPolicy,
    preferred_buffer_frames: u32,
    running_offset: &mut usize,
    active_slots: &mut Vec<ChannelBufferSlot>,
    group_summaries: &mut BTreeMap<(AsioChannelDirection, u16), GroupChannelSummary>,
    warnings_zh: &mut Vec<String>,
) -> Result<(MaskSyncDiff, u16, bool, bool), AsioChannelSpecError> {
    let channel_count = channels.len() as u16;
    if let Some(oob) = requested_mask.first_out_of_range_bit(channel_count) {
        return Err(AsioChannelSpecError::MaskBitOutOfRange {
            direction,
            index: oob,
            channel_count,
        });
    }

    let active_count = requested_mask.active_count();
    if active_count > max_active {
        return Err(AsioChannelSpecError::ActiveChannelLimitExceeded {
            direction,
            active: active_count,
            limit: max_active,
        });
    }

    if active_count > 0 && policy.require_contiguous_from_zero {
        for expected in 0..active_count {
            if !requested_mask.is_set(expected) {
                return Err(AsioChannelSpecError::NonContiguousActiveMask {
                    direction,
                    missing_index: expected,
                });
            }
        }
    }

    if active_count > 0 && active_count % policy.block_granularity != 0 {
        return Err(AsioChannelSpecError::GranularityAlignmentMismatch {
            direction,
            active: active_count,
            granularity: policy.block_granularity,
        });
    }

    let driver_mask = extract_driver_active_mask(direction, channels)?;
    let sync_diff = compute_mask_sync_diff(requested_mask, driver_mask);
    if policy.require_driver_active_sync && !sync_diff.is_synced() {
        return Err(AsioChannelSpecError::DriverActiveStateDrift {
            direction,
            to_activate: sync_diff.to_activate.len(),
            to_deactivate: sync_diff.to_deactivate.len(),
        });
    }

    let pair_map = build_pair_map(direction, channels, pairing_mode, explicit_pairs)?;
    let mut paired_count: u16 = 0;
    let mut first_active_sample_type: Option<AsioSampleType> = None;
    let mut has_dsd = false;
    let mut has_pcm = false;
    let mut checked_pairs = BTreeSet::new();

    for ch in channels {
        let entry = group_summaries
            .entry((direction, ch.channel_group))
            .or_insert_with(|| GroupChannelSummary {
                direction,
                group_id: ch.channel_group,
                total_channels: 0,
                active_channels: 0,
                sample_types: BTreeSet::new(),
                clock_domains: BTreeSet::new(),
            });
        entry.total_channels += 1;
        entry.sample_types.insert(ch.sample_type);
        entry.clock_domains.insert(ch.clock_domain_id);

        if !requested_mask.is_set(ch.index) {
            continue;
        }

        entry.active_channels += 1;

        if ch.sample_type.is_dsd() {
            has_dsd = true;
        } else {
            has_pcm = true;
        }

        if policy.require_uniform_active_sample_type {
            if let Some(prev) = first_active_sample_type {
                if prev != ch.sample_type {
                    return Err(AsioChannelSpecError::ActiveSampleTypeConflict { direction });
                }
            } else {
                first_active_sample_type = Some(ch.sample_type);
            }
        }

        let (stereo_role, pair_partner) = match pair_map.get(&ch.index) {
            Some(&(role, partner)) => {
                if !requested_mask.is_set(partner) {
                    return Err(AsioChannelSpecError::StereoPairIncomplete {
                        direction,
                        channel: ch.index,
                        partner,
                    });
                }
                let partner_info = &channels[usize::from(partner)];
                let (left_idx, right_idx, left_info, right_info) = match role {
                    StereoRole::Left => (ch.index, partner, ch, partner_info),
                    StereoRole::Right => (partner, ch.index, partner_info, ch),
                    StereoRole::Mono => (ch.index, partner, ch, partner_info),
                };
                if checked_pairs.insert((left_idx, right_idx)) {
                    if left_info.channel_group != right_info.channel_group {
                        return Err(AsioChannelSpecError::StereoPairGroupMismatch {
                            direction,
                            left: left_idx,
                            right: right_idx,
                            left_group: left_info.channel_group,
                            right_group: right_info.channel_group,
                        });
                    }
                    if left_info.sample_type != right_info.sample_type {
                        return Err(AsioChannelSpecError::StereoPairSampleTypeMismatch {
                            direction,
                            left: left_idx,
                            right: right_idx,
                        });
                    }
                    paired_count += 1;
                }
                (role, Some(partner))
            }
            None => {
                if pairing_mode == StereoPairingMode::AdjacentEvenOddPairs {
                    return Err(AsioChannelSpecError::StereoPairIncomplete {
                        direction,
                        channel: ch.index,
                        partner: ch.index.saturating_add(1),
                    });
                }
                (StereoRole::Mono, None)
            }
        };

        if ch.sample_type.is_packed_24bit() {
            warnings_zh.push(format!(
                "{}通道 {} 使用{}，建议在实时回调层启用解包转换以避免非对齐访问",
                direction.label_zh(),
                ch.index,
                ch.sample_type.label_zh()
            ));
        } else if !ch.sample_type.is_host_native_friendly() && !ch.sample_type.is_dsd() {
            warnings_zh.push(format!(
                "{}通道 {} 使用{}，主机端需执行字节序或有效位转换",
                direction.label_zh(),
                ch.index,
                ch.sample_type.label_zh()
            ));
        }

        let bytes_per_frame = ch.sample_type.container_bytes();
        let unaligned = usize::from(bytes_per_frame)
            .checked_mul(preferred_buffer_frames as usize)
            .ok_or(AsioChannelSpecError::BufferSizeOverflow)?;
        let effective_align = usize::from(policy.buffer_alignment_bytes)
            .max(usize::from(ch.sample_type.natural_alignment_bytes()));
        let aligned = align_up_usize(unaligned, effective_align)?;
        let offset = align_up_usize(*running_offset, effective_align)?;
        *running_offset = offset
            .checked_add(aligned)
            .ok_or(AsioChannelSpecError::BufferSizeOverflow)?;

        active_slots.push(ChannelBufferSlot {
            direction,
            channel_index: ch.index,
            channel_group: ch.channel_group,
            sample_type: ch.sample_type,
            stereo_role,
            pair_partner,
            bytes_per_frame,
            buffer_bytes_unaligned: unaligned,
            buffer_bytes_aligned: aligned,
            byte_offset: offset,
        });
    }

    for ((dir, group_id), summary) in group_summaries.iter() {
        if *dir == direction && summary.active_channels > 0 && summary.clock_domains.len() > 1 {
            warnings_zh.push(format!(
                "{}通道组 {} 跨 {} 个时钟域，请确认硬件字时钟已同步",
                direction.label_zh(),
                group_id,
                summary.clock_domains.len()
            ));
        }
    }

    Ok((sync_diff, paired_count, has_dsd, has_pcm))
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn compute_layout_fingerprint(
    driver_id: &str,
    input_mask: ChannelActivationMask,
    output_mask: ChannelActivationMask,
    slots: &[ChannelBufferSlot],
    total_pool_bytes: usize,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_update(hash, driver_id.as_bytes());
    for word in input_mask.words() {
        hash = fnv1a_update(hash, &word.to_le_bytes());
    }
    for word in output_mask.words() {
        hash = fnv1a_update(hash, &word.to_le_bytes());
    }
    for slot in slots {
        hash = fnv1a_update(hash, &[slot.direction.tag_byte()]);
        hash = fnv1a_update(hash, &slot.channel_index.to_le_bytes());
        hash = fnv1a_update(hash, &slot.channel_group.to_le_bytes());
        hash = fnv1a_update(hash, &[slot.sample_type.tag_byte()]);
        hash = fnv1a_update(hash, &[slot.stereo_role.tag_byte()]);
        hash = fnv1a_update(hash, &(slot.byte_offset as u64).to_le_bytes());
        hash = fnv1a_update(hash, &(slot.buffer_bytes_aligned as u64).to_le_bytes());
    }
    fnv1a_update(hash, &(total_pool_bytes as u64).to_le_bytes())
}

pub fn validate_and_plan_asio_activation(
    table: &AsioChannelLayoutTable,
    requested_input_mask: ChannelActivationMask,
    requested_output_mask: ChannelActivationMask,
    policy: &AsioMaskAlignmentPolicy,
) -> Result<AsioActivationAlignmentReport, AsioChannelSpecError> {
    validate_channel_table(table, policy)?;

    if requested_input_mask.active_count() == 0 && requested_output_mask.active_count() == 0 {
        return Err(AsioChannelSpecError::EmptyActivationSelection);
    }

    let mut running_offset: usize = 0;
    let mut active_slots = Vec::new();
    let mut group_summaries = BTreeMap::new();
    let mut warnings_zh = Vec::new();

    let (input_sync_diff, in_pairs, in_dsd, in_pcm) = validate_and_collect_direction(
        AsioChannelDirection::Input,
        &table.input_channels,
        requested_input_mask,
        policy.max_active_inputs,
        policy.input_pairing,
        &policy.explicit_input_pairs,
        policy,
        table.preferred_buffer_frames,
        &mut running_offset,
        &mut active_slots,
        &mut group_summaries,
        &mut warnings_zh,
    )?;

    let (output_sync_diff, out_pairs, out_dsd, out_pcm) = validate_and_collect_direction(
        AsioChannelDirection::Output,
        &table.output_channels,
        requested_output_mask,
        policy.max_active_outputs,
        policy.output_pairing,
        &policy.explicit_output_pairs,
        policy,
        table.preferred_buffer_frames,
        &mut running_offset,
        &mut active_slots,
        &mut group_summaries,
        &mut warnings_zh,
    )?;

    if policy.forbid_mixed_dsd_and_pcm && (in_dsd || out_dsd) && (in_pcm || out_pcm) {
        return Err(AsioChannelSpecError::MixedDsdAndPcmActive);
    }

    let layout_fingerprint = compute_layout_fingerprint(
        &table.driver_id,
        requested_input_mask,
        requested_output_mask,
        &active_slots,
        running_offset,
    );

    Ok(AsioActivationAlignmentReport {
        driver_id: table.driver_id.clone(),
        input_mask: requested_input_mask,
        output_mask: requested_output_mask,
        input_sync_diff,
        output_sync_diff,
        active_slots,
        group_summaries,
        total_buffer_pool_bytes: running_offset,
        paired_stereo_groups: in_pairs + out_pairs,
        warnings_zh,
        layout_fingerprint,
    })
}

#[derive(Debug, Clone, Default)]
pub struct AsioChannelLayoutRegistry {
    tables: BTreeMap<String, AsioChannelLayoutTable>,
}

impl AsioChannelLayoutRegistry {
    pub fn new() -> Self {
        Self {
            tables: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, table: AsioChannelLayoutTable) -> Result<(), AsioChannelSpecError> {
        if table.driver_id.trim().is_empty() {
            return Err(AsioChannelSpecError::EmptyDriverId);
        }
        if self.tables.contains_key(&table.driver_id) {
            return Err(AsioChannelSpecError::RegistryDriverAlreadyExists {
                driver_id: table.driver_id,
            });
        }
        self.tables.insert(table.driver_id.clone(), table);
        Ok(())
    }

    pub fn remove(
        &mut self,
        driver_id: &str,
    ) -> Result<AsioChannelLayoutTable, AsioChannelSpecError> {
        self.tables
            .remove(driver_id)
            .ok_or_else(|| AsioChannelSpecError::RegistryDriverNotFound {
                driver_id: driver_id.to_string(),
            })
    }

    pub fn get(&self, driver_id: &str) -> Option<&AsioChannelLayoutTable> {
        self.tables.get(driver_id)
    }

    pub fn driver_ids(&self) -> BTreeSet<String> {
        self.tables.keys().cloned().collect()
    }

    pub fn audit_all_with_driver_masks(
        &self,
        policy: &AsioMaskAlignmentPolicy,
    ) -> RegistryAuditReport {
        let mut valid_drivers = BTreeSet::new();
        let mut failed_drivers = BTreeMap::new();
        let mut total_pool_bytes: usize = 0;

        for (driver_id, table) in &self.tables {
            let in_mask = match extract_driver_active_mask(
                AsioChannelDirection::Input,
                &table.input_channels,
            ) {
                Ok(mask) => mask,
                Err(err) => {
                    failed_drivers.insert(driver_id.clone(), err.message_zh());
                    continue;
                }
            };
            let out_mask = match extract_driver_active_mask(
                AsioChannelDirection::Output,
                &table.output_channels,
            ) {
                Ok(mask) => mask,
                Err(err) => {
                    failed_drivers.insert(driver_id.clone(), err.message_zh());
                    continue;
                }
            };
            match validate_and_plan_asio_activation(table, in_mask, out_mask, policy) {
                Ok(report) => {
                    valid_drivers.insert(driver_id.clone());
                    total_pool_bytes =
                        total_pool_bytes.saturating_add(report.total_buffer_pool_bytes);
                }
                Err(err) => {
                    failed_drivers.insert(driver_id.clone(), err.message_zh());
                }
            }
        }

        RegistryAuditReport {
            checked_drivers: self.tables.len(),
            valid_drivers,
            failed_drivers,
            total_pool_bytes,
        }
    }
}

#[cfg(test)]
mod tests;
