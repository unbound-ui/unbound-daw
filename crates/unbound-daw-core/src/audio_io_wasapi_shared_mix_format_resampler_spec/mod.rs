use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFINED_SPEAKER_MASK: u32 = 0x0003_FFFF;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const WAVE_FORMAT_PCM_TAG: u16 = 0x0001;
const WAVE_FORMAT_IEEE_FLOAT_TAG: u16 = 0x0003;
const WAVE_FORMAT_EXTENSIBLE_TAG: u16 = 0xFFFE;
const EXTENSIBLE_MIN_CB_SIZE: u16 = 22;
const MAX_RESAMPLER_RATIO: u64 = 32;
const GAIN_Q15_UNITY: i32 = 32_768;
const GAIN_Q15_MINUS_3DB: i32 = 23_170;
const GAIN_Q15_MINUS_4_5DB: i32 = 19_500;
const GAIN_Q15_MINUS_6DB: i32 = 16_384;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Guid128 {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid128 {
    pub fn pcm() -> Self {
        Self {
            data1: 0x0000_0001,
            data2: 0x0000,
            data3: 0x0010,
            data4: [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
        }
    }

    pub fn ieee_float() -> Self {
        Self {
            data1: 0x0000_0003,
            data2: 0x0000,
            data3: 0x0010,
            data4: [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
        }
    }

    pub fn to_le_bytes(self) -> [u8; 16] {
        let mut out = [0u8; 16];
        out[0..4].copy_from_slice(&self.data1.to_le_bytes());
        out[4..6].copy_from_slice(&self.data2.to_le_bytes());
        out[6..8].copy_from_slice(&self.data3.to_le_bytes());
        out[8..16].copy_from_slice(&self.data4);
        out
    }

    pub fn from_le_bytes(bytes: [u8; 16]) -> Self {
        let data1 = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let data2 = u16::from_le_bytes([bytes[4], bytes[5]]);
        let data3 = u16::from_le_bytes([bytes[6], bytes[7]]);
        let data4 = [
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ];
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WasapiMixSpecError {
    InvalidSampleRate(u32),
    InvalidChannelCount(u16),
    InvalidBitDepth {
        container_bits: u16,
        valid_bits: u16,
    },
    BlockAlignMismatch {
        expected: u16,
        actual: u16,
    },
    AvgBytesPerSecMismatch {
        expected: u32,
        actual: u32,
    },
    CbSizeTooSmall {
        required: u16,
        actual: u16,
    },
    UnsupportedFormatTag(u16),
    UnsupportedSubFormat(Guid128),
    ChannelMaskBitOverflow(u32),
    ChannelMaskCountMismatch {
        channels: u16,
        mask_bits: u16,
    },
    UnmatchedChannelStrict {
        source_channels: u16,
        target_channels: u16,
    },
    ResamplerRatioOutOfRange {
        ratio_num: u64,
        ratio_den: u64,
    },
    EmptyProfileId,
    DuplicateProfileId(String),
    ProfileNotFound(String),
    ProfileLocked(String),
}

impl WasapiMixSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate(rate) => {
                format!(
                    "采样率 {rate} Hz 无效，允许范围为 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::InvalidChannelCount(count) => {
                format!("声道数 {count} 无效，必须大于 0 且不超过 18")
            }
            Self::InvalidBitDepth {
                container_bits,
                valid_bits,
            } => format!("位深组合无效：容器位深 {container_bits} 位，有效位深 {valid_bits} 位"),
            Self::BlockAlignMismatch { expected, actual } => {
                format!("块对齐字节数不匹配：期望 {expected}，实际 {actual}")
            }
            Self::AvgBytesPerSecMismatch { expected, actual } => {
                format!("每秒平均字节数不匹配：期望 {expected}，实际 {actual}")
            }
            Self::CbSizeTooSmall { required, actual } => {
                format!("扩展格式头大小不足：至少需要 {required} 字节，实际 {actual} 字节")
            }
            Self::UnsupportedFormatTag(tag) => {
                format!("不支持的波形格式标签：0x{tag:04X}")
            }
            Self::UnsupportedSubFormat(guid) => {
                format!(
                    "不支持的扩展子格式标识：{:08X}-{:04X}-{:04X}",
                    guid.data1, guid.data2, guid.data3
                )
            }
            Self::ChannelMaskBitOverflow(raw) => {
                format!("通道掩码 0x{raw:08X} 包含未定义的高位标志")
            }
            Self::ChannelMaskCountMismatch {
                channels,
                mask_bits,
            } => format!("声道数与通道掩码置位数量不一致：声道数 {channels}，掩码置位 {mask_bits}"),
            Self::UnmatchedChannelStrict {
                source_channels,
                target_channels,
            } => format!(
                "严格匹配模式下声道无法一一对应：源 {source_channels} 声道，目标 {target_channels} 声道"
            ),
            Self::ResamplerRatioOutOfRange {
                ratio_num,
                ratio_den,
            } => format!("重采样比率 {ratio_num}:{ratio_den} 超出允许上限 {MAX_RESAMPLER_RATIO}:1"),
            Self::EmptyProfileId => "配置标识不能为空".to_string(),
            Self::DuplicateProfileId(id) => format!("配置标识已存在：{id}"),
            Self::ProfileNotFound(id) => format!("未找到指定配置：{id}"),
            Self::ProfileLocked(id) => format!("配置处于锁定状态，拒绝修改：{id}"),
        }
    }
}

impl fmt::Display for WasapiMixSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for WasapiMixSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleEncoding {
    PcmInt16,
    PcmInt24Packed,
    PcmInt24In32,
    PcmInt32,
    IeeeFloat32,
    IeeeFloat64,
}

impl SampleEncoding {
    pub fn container_bits(self) -> u16 {
        match self {
            Self::PcmInt16 => 16,
            Self::PcmInt24Packed => 24,
            Self::PcmInt24In32 | Self::PcmInt32 | Self::IeeeFloat32 => 32,
            Self::IeeeFloat64 => 64,
        }
    }

    pub fn valid_bits(self) -> u16 {
        match self {
            Self::PcmInt16 => 16,
            Self::PcmInt24Packed | Self::PcmInt24In32 => 24,
            Self::PcmInt32 | Self::IeeeFloat32 => 32,
            Self::IeeeFloat64 => 64,
        }
    }

    pub fn from_subformat_and_bits(
        sub_format: Guid128,
        container_bits: u16,
        valid_bits: u16,
    ) -> Result<Self, WasapiMixSpecError> {
        if valid_bits == 0 || valid_bits > container_bits {
            return Err(WasapiMixSpecError::InvalidBitDepth {
                container_bits,
                valid_bits,
            });
        }
        if sub_format == Guid128::ieee_float() {
            return match (container_bits, valid_bits) {
                (32, 32) => Ok(Self::IeeeFloat32),
                (64, 64) => Ok(Self::IeeeFloat64),
                _ => Err(WasapiMixSpecError::InvalidBitDepth {
                    container_bits,
                    valid_bits,
                }),
            };
        }
        if sub_format == Guid128::pcm() {
            return match (container_bits, valid_bits) {
                (16, 16) => Ok(Self::PcmInt16),
                (24, 24) => Ok(Self::PcmInt24Packed),
                (32, 24) => Ok(Self::PcmInt24In32),
                (32, 32) => Ok(Self::PcmInt32),
                _ => Err(WasapiMixSpecError::InvalidBitDepth {
                    container_bits,
                    valid_bits,
                }),
            };
        }
        Err(WasapiMixSpecError::UnsupportedSubFormat(sub_format))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerBit {
    FrontLeft,
    FrontRight,
    FrontCenter,
    LowFrequency,
    BackLeft,
    BackRight,
    FrontLeftOfCenter,
    FrontRightOfCenter,
    BackCenter,
    SideLeft,
    SideRight,
    TopCenter,
    TopFrontLeft,
    TopFrontCenter,
    TopFrontRight,
    TopBackLeft,
    TopBackCenter,
    TopBackRight,
}

impl SpeakerBit {
    pub fn canonical_order() -> [Self; 18] {
        [
            Self::FrontLeft,
            Self::FrontRight,
            Self::FrontCenter,
            Self::LowFrequency,
            Self::BackLeft,
            Self::BackRight,
            Self::FrontLeftOfCenter,
            Self::FrontRightOfCenter,
            Self::BackCenter,
            Self::SideLeft,
            Self::SideRight,
            Self::TopCenter,
            Self::TopFrontLeft,
            Self::TopFrontCenter,
            Self::TopFrontRight,
            Self::TopBackLeft,
            Self::TopBackCenter,
            Self::TopBackRight,
        ]
    }

    pub fn bit(self) -> u32 {
        match self {
            Self::FrontLeft => 0x0000_0001,
            Self::FrontRight => 0x0000_0002,
            Self::FrontCenter => 0x0000_0004,
            Self::LowFrequency => 0x0000_0008,
            Self::BackLeft => 0x0000_0010,
            Self::BackRight => 0x0000_0020,
            Self::FrontLeftOfCenter => 0x0000_0040,
            Self::FrontRightOfCenter => 0x0000_0080,
            Self::BackCenter => 0x0000_0100,
            Self::SideLeft => 0x0000_0200,
            Self::SideRight => 0x0000_0400,
            Self::TopCenter => 0x0000_0800,
            Self::TopFrontLeft => 0x0000_1000,
            Self::TopFrontCenter => 0x0000_2000,
            Self::TopFrontRight => 0x0000_4000,
            Self::TopBackLeft => 0x0000_8000,
            Self::TopBackCenter => 0x0001_0000,
            Self::TopBackRight => 0x0002_0000,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FrontLeft => "前置左声道",
            Self::FrontRight => "前置右声道",
            Self::FrontCenter => "前置中置声道",
            Self::LowFrequency => "低频效果声道",
            Self::BackLeft => "后置左声道",
            Self::BackRight => "后置右声道",
            Self::FrontLeftOfCenter => "前左偏中声道",
            Self::FrontRightOfCenter => "前右偏中声道",
            Self::BackCenter => "后置中置声道",
            Self::SideLeft => "侧置左声道",
            Self::SideRight => "侧置右声道",
            Self::TopCenter => "顶部中置声道",
            Self::TopFrontLeft => "顶前左声道",
            Self::TopFrontCenter => "顶前中置声道",
            Self::TopFrontRight => "顶前右声道",
            Self::TopBackLeft => "顶后左声道",
            Self::TopBackCenter => "顶后中置声道",
            Self::TopBackRight => "顶后右声道",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelMask {
    raw: u32,
}

impl ChannelMask {
    pub fn new(raw: u32) -> Result<Self, WasapiMixSpecError> {
        if raw & !DEFINED_SPEAKER_MASK != 0 {
            return Err(WasapiMixSpecError::ChannelMaskBitOverflow(raw));
        }
        Ok(Self { raw })
    }

    pub fn raw(self) -> u32 {
        self.raw
    }

    pub fn count(self) -> u16 {
        self.raw.count_ones() as u16
    }

    pub fn contains(self, speaker: SpeakerBit) -> bool {
        self.raw & speaker.bit() != 0
    }

    pub fn from_speakers(speakers: &[SpeakerBit]) -> Self {
        let mut raw = 0u32;
        for speaker in speakers {
            raw |= speaker.bit();
        }
        Self { raw }
    }

    pub fn active_speakers(self) -> Vec<SpeakerBit> {
        let mut speakers = Vec::new();
        for speaker in SpeakerBit::canonical_order() {
            if self.contains(speaker) {
                speakers.push(speaker);
            }
        }
        speakers
    }

    pub fn standard_layout_name_zh(self) -> &'static str {
        match self.raw {
            0x0004 => "单声道",
            0x0003 => "立体声",
            0x0033 => "四声道",
            0x003F => "5.1 环绕声（后置）",
            0x060F => "5.1 环绕声（侧置）",
            0x063F => "7.1 环绕声",
            _ => "自定义声道布局",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaveFormatExtensible {
    pub format_tag: u16,
    pub channels: u16,
    pub samples_per_sec: u32,
    pub avg_bytes_per_sec: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
    pub cb_size: u16,
    pub valid_bits_per_sample: u16,
    pub channel_mask: u32,
    pub sub_format: Guid128,
}

impl WaveFormatExtensible {
    pub fn new_extensible_ieee_float(sample_rate_hz: u32, channel_mask: ChannelMask) -> Self {
        let channels = channel_mask.count();
        let bits_per_sample = 32u16;
        let block_align = channels.saturating_mul(bits_per_sample / 8);
        let avg_bytes_per_sec = sample_rate_hz.saturating_mul(u32::from(block_align));
        Self {
            format_tag: WAVE_FORMAT_EXTENSIBLE_TAG,
            channels,
            samples_per_sec: sample_rate_hz,
            avg_bytes_per_sec,
            block_align,
            bits_per_sample,
            cb_size: EXTENSIBLE_MIN_CB_SIZE,
            valid_bits_per_sample: bits_per_sample,
            channel_mask: channel_mask.raw(),
            sub_format: Guid128::ieee_float(),
        }
    }

    pub fn new_extensible_pcm(
        sample_rate_hz: u32,
        channel_mask: ChannelMask,
        container_bits: u16,
        valid_bits: u16,
    ) -> Self {
        let channels = channel_mask.count();
        let block_align = channels.saturating_mul(container_bits / 8);
        let avg_bytes_per_sec = sample_rate_hz.saturating_mul(u32::from(block_align));
        Self {
            format_tag: WAVE_FORMAT_EXTENSIBLE_TAG,
            channels,
            samples_per_sec: sample_rate_hz,
            avg_bytes_per_sec,
            block_align,
            bits_per_sample: container_bits,
            cb_size: EXTENSIBLE_MIN_CB_SIZE,
            valid_bits_per_sample: valid_bits,
            channel_mask: channel_mask.raw(),
            sub_format: Guid128::pcm(),
        }
    }

    pub fn validate(&self) -> Result<ValidatedMixFormat, WasapiMixSpecError> {
        if self.samples_per_sec < MIN_SAMPLE_RATE_HZ || self.samples_per_sec > MAX_SAMPLE_RATE_HZ {
            return Err(WasapiMixSpecError::InvalidSampleRate(self.samples_per_sec));
        }
        if self.channels == 0 || self.channels > 18 {
            return Err(WasapiMixSpecError::InvalidChannelCount(self.channels));
        }
        let (encoding, mask) = match self.format_tag {
            WAVE_FORMAT_EXTENSIBLE_TAG => {
                if self.cb_size < EXTENSIBLE_MIN_CB_SIZE {
                    return Err(WasapiMixSpecError::CbSizeTooSmall {
                        required: EXTENSIBLE_MIN_CB_SIZE,
                        actual: self.cb_size,
                    });
                }
                let enc = SampleEncoding::from_subformat_and_bits(
                    self.sub_format,
                    self.bits_per_sample,
                    self.valid_bits_per_sample,
                )?;
                let validated_mask = ChannelMask::new(self.channel_mask)?;
                if validated_mask.count() != self.channels {
                    return Err(WasapiMixSpecError::ChannelMaskCountMismatch {
                        channels: self.channels,
                        mask_bits: validated_mask.count(),
                    });
                }
                (enc, validated_mask)
            }
            WAVE_FORMAT_IEEE_FLOAT_TAG => {
                let enc = SampleEncoding::from_subformat_and_bits(
                    Guid128::ieee_float(),
                    self.bits_per_sample,
                    self.bits_per_sample,
                )?;
                (enc, default_mask_for_channels(self.channels)?)
            }
            WAVE_FORMAT_PCM_TAG => {
                let enc = SampleEncoding::from_subformat_and_bits(
                    Guid128::pcm(),
                    self.bits_per_sample,
                    self.bits_per_sample,
                )?;
                (enc, default_mask_for_channels(self.channels)?)
            }
            other => return Err(WasapiMixSpecError::UnsupportedFormatTag(other)),
        };

        let expected_block_align = self
            .channels
            .checked_mul(encoding.container_bits() / 8)
            .ok_or(WasapiMixSpecError::InvalidChannelCount(self.channels))?;
        if self.block_align != expected_block_align {
            return Err(WasapiMixSpecError::BlockAlignMismatch {
                expected: expected_block_align,
                actual: self.block_align,
            });
        }
        let expected_avg_bytes = self
            .samples_per_sec
            .checked_mul(u32::from(expected_block_align))
            .ok_or(WasapiMixSpecError::InvalidSampleRate(self.samples_per_sec))?;
        if self.avg_bytes_per_sec != expected_avg_bytes {
            return Err(WasapiMixSpecError::AvgBytesPerSecMismatch {
                expected: expected_avg_bytes,
                actual: self.avg_bytes_per_sec,
            });
        }

        let speakers = mask.active_speakers();
        let fingerprint =
            compute_format_fingerprint(self.samples_per_sec, self.channels, encoding, mask.raw());
        Ok(ValidatedMixFormat {
            sample_rate_hz: self.samples_per_sec,
            channels: self.channels,
            encoding,
            block_align: self.block_align,
            avg_bytes_per_sec: self.avg_bytes_per_sec,
            channel_mask: mask,
            speakers,
            fingerprint,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedMixFormat {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub encoding: SampleEncoding,
    pub block_align: u16,
    pub avg_bytes_per_sec: u32,
    pub channel_mask: ChannelMask,
    pub speakers: Vec<SpeakerBit>,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownmixPolicy {
    DropUnmatched,
    FoldToStereo,
    StrictExactMatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelRouteKind {
    DirectCopy,
    FoldGainQ15(i32),
    UpmixDuplicate,
    LfeDrop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelRouteEntry {
    pub source_index: u16,
    pub source_speaker: SpeakerBit,
    pub target_index: u16,
    pub target_speaker: SpeakerBit,
    pub kind: ChannelRouteKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelMappingPlan {
    pub source_channels: u16,
    pub target_channels: u16,
    pub entries: Vec<ChannelRouteEntry>,
    pub unmapped_source: Vec<SpeakerBit>,
    pub unmapped_target: Vec<SpeakerBit>,
    pub requires_matrix: bool,
    pub fingerprint: u64,
}

pub fn build_channel_mapping_plan(
    source: ChannelMask,
    target: ChannelMask,
    policy: DownmixPolicy,
) -> Result<ChannelMappingPlan, WasapiMixSpecError> {
    let src_speakers = source.active_speakers();
    let tgt_speakers = target.active_speakers();
    let mut tgt_index_by_speaker = BTreeMap::new();
    for (idx, speaker) in tgt_speakers.iter().copied().enumerate() {
        tgt_index_by_speaker.insert(speaker, idx as u16);
    }

    let mut entries = Vec::new();
    let mut matched_targets = BTreeSet::new();
    let mut unmapped_source = Vec::new();
    let mut requires_matrix = false;

    for (src_idx, src_speaker) in src_speakers.iter().copied().enumerate() {
        if let Some(tgt_idx) = tgt_index_by_speaker.get(&src_speaker).copied() {
            entries.push(ChannelRouteEntry {
                source_index: src_idx as u16,
                source_speaker: src_speaker,
                target_index: tgt_idx,
                target_speaker: src_speaker,
                kind: ChannelRouteKind::DirectCopy,
            });
            matched_targets.insert(src_speaker);
            continue;
        }

        match policy {
            DownmixPolicy::StrictExactMatch => {
                return Err(WasapiMixSpecError::UnmatchedChannelStrict {
                    source_channels: source.count(),
                    target_channels: target.count(),
                });
            }
            DownmixPolicy::DropUnmatched => {
                unmapped_source.push(src_speaker);
                requires_matrix = true;
            }
            DownmixPolicy::FoldToStereo => {
                let folded = fold_speaker_to_stereo(
                    src_idx as u16,
                    src_speaker,
                    &tgt_index_by_speaker,
                    &mut entries,
                    &mut matched_targets,
                );
                if folded {
                    requires_matrix = true;
                } else {
                    unmapped_source.push(src_speaker);
                    requires_matrix = true;
                }
            }
        }
    }

    if policy == DownmixPolicy::FoldToStereo
        && src_speakers == [SpeakerBit::FrontCenter]
        && let (Some(left_idx), Some(right_idx)) = (
            tgt_index_by_speaker.get(&SpeakerBit::FrontLeft).copied(),
            tgt_index_by_speaker.get(&SpeakerBit::FrontRight).copied(),
        )
    {
        entries.clear();
        entries.push(ChannelRouteEntry {
            source_index: 0,
            source_speaker: SpeakerBit::FrontCenter,
            target_index: left_idx,
            target_speaker: SpeakerBit::FrontLeft,
            kind: ChannelRouteKind::UpmixDuplicate,
        });
        entries.push(ChannelRouteEntry {
            source_index: 0,
            source_speaker: SpeakerBit::FrontCenter,
            target_index: right_idx,
            target_speaker: SpeakerBit::FrontRight,
            kind: ChannelRouteKind::UpmixDuplicate,
        });
        matched_targets.insert(SpeakerBit::FrontLeft);
        matched_targets.insert(SpeakerBit::FrontRight);
        unmapped_source.clear();
        requires_matrix = true;
    }

    let mut unmapped_target = Vec::new();
    for tgt_speaker in &tgt_speakers {
        if !matched_targets.contains(tgt_speaker) {
            unmapped_target.push(*tgt_speaker);
            requires_matrix = true;
        }
    }

    if policy == DownmixPolicy::StrictExactMatch && !unmapped_target.is_empty() {
        return Err(WasapiMixSpecError::UnmatchedChannelStrict {
            source_channels: source.count(),
            target_channels: target.count(),
        });
    }

    let fingerprint = compute_mapping_fingerprint(source.raw(), target.raw(), &entries);
    Ok(ChannelMappingPlan {
        source_channels: source.count(),
        target_channels: target.count(),
        entries,
        unmapped_source,
        unmapped_target,
        requires_matrix,
        fingerprint,
    })
}

fn fold_speaker_to_stereo(
    src_idx: u16,
    src_speaker: SpeakerBit,
    tgt_index_by_speaker: &BTreeMap<SpeakerBit, u16>,
    entries: &mut Vec<ChannelRouteEntry>,
    matched_targets: &mut BTreeSet<SpeakerBit>,
) -> bool {
    let left_idx = tgt_index_by_speaker.get(&SpeakerBit::FrontLeft).copied();
    let right_idx = tgt_index_by_speaker.get(&SpeakerBit::FrontRight).copied();
    match src_speaker {
        SpeakerBit::LowFrequency => {
            if let Some(target_idx) = left_idx {
                entries.push(ChannelRouteEntry {
                    source_index: src_idx,
                    source_speaker: src_speaker,
                    target_index: target_idx,
                    target_speaker: SpeakerBit::FrontLeft,
                    kind: ChannelRouteKind::LfeDrop,
                });
                return true;
            }
            false
        }
        SpeakerBit::FrontCenter
        | SpeakerBit::TopCenter
        | SpeakerBit::TopFrontCenter
        | SpeakerBit::TopBackCenter => {
            let mut mapped = false;
            if let Some(idx) = left_idx {
                entries.push(ChannelRouteEntry {
                    source_index: src_idx,
                    source_speaker: src_speaker,
                    target_index: idx,
                    target_speaker: SpeakerBit::FrontLeft,
                    kind: ChannelRouteKind::FoldGainQ15(GAIN_Q15_MINUS_3DB),
                });
                matched_targets.insert(SpeakerBit::FrontLeft);
                mapped = true;
            }
            if let Some(idx) = right_idx {
                entries.push(ChannelRouteEntry {
                    source_index: src_idx,
                    source_speaker: src_speaker,
                    target_index: idx,
                    target_speaker: SpeakerBit::FrontRight,
                    kind: ChannelRouteKind::FoldGainQ15(GAIN_Q15_MINUS_3DB),
                });
                matched_targets.insert(SpeakerBit::FrontRight);
                mapped = true;
            }
            mapped
        }
        SpeakerBit::BackCenter => {
            let mut mapped = false;
            if let Some(idx) = left_idx {
                entries.push(ChannelRouteEntry {
                    source_index: src_idx,
                    source_speaker: src_speaker,
                    target_index: idx,
                    target_speaker: SpeakerBit::FrontLeft,
                    kind: ChannelRouteKind::FoldGainQ15(GAIN_Q15_MINUS_4_5DB),
                });
                matched_targets.insert(SpeakerBit::FrontLeft);
                mapped = true;
            }
            if let Some(idx) = right_idx {
                entries.push(ChannelRouteEntry {
                    source_index: src_idx,
                    source_speaker: src_speaker,
                    target_index: idx,
                    target_speaker: SpeakerBit::FrontRight,
                    kind: ChannelRouteKind::FoldGainQ15(GAIN_Q15_MINUS_4_5DB),
                });
                matched_targets.insert(SpeakerBit::FrontRight);
                mapped = true;
            }
            mapped
        }
        SpeakerBit::BackLeft | SpeakerBit::SideLeft | SpeakerBit::FrontLeftOfCenter => {
            if let Some(idx) = left_idx {
                entries.push(ChannelRouteEntry {
                    source_index: src_idx,
                    source_speaker: src_speaker,
                    target_index: idx,
                    target_speaker: SpeakerBit::FrontLeft,
                    kind: ChannelRouteKind::FoldGainQ15(GAIN_Q15_MINUS_3DB),
                });
                matched_targets.insert(SpeakerBit::FrontLeft);
                return true;
            }
            false
        }
        SpeakerBit::BackRight | SpeakerBit::SideRight | SpeakerBit::FrontRightOfCenter => {
            if let Some(idx) = right_idx {
                entries.push(ChannelRouteEntry {
                    source_index: src_idx,
                    source_speaker: src_speaker,
                    target_index: idx,
                    target_speaker: SpeakerBit::FrontRight,
                    kind: ChannelRouteKind::FoldGainQ15(GAIN_Q15_MINUS_3DB),
                });
                matched_targets.insert(SpeakerBit::FrontRight);
                return true;
            }
            false
        }
        SpeakerBit::TopFrontLeft | SpeakerBit::TopBackLeft => {
            if let Some(idx) = left_idx {
                entries.push(ChannelRouteEntry {
                    source_index: src_idx,
                    source_speaker: src_speaker,
                    target_index: idx,
                    target_speaker: SpeakerBit::FrontLeft,
                    kind: ChannelRouteKind::FoldGainQ15(GAIN_Q15_MINUS_6DB),
                });
                matched_targets.insert(SpeakerBit::FrontLeft);
                return true;
            }
            false
        }
        SpeakerBit::TopFrontRight | SpeakerBit::TopBackRight => {
            if let Some(idx) = right_idx {
                entries.push(ChannelRouteEntry {
                    source_index: src_idx,
                    source_speaker: src_speaker,
                    target_index: idx,
                    target_speaker: SpeakerBit::FrontRight,
                    kind: ChannelRouteKind::FoldGainQ15(GAIN_Q15_MINUS_6DB),
                });
                matched_targets.insert(SpeakerBit::FrontRight);
                return true;
            }
            false
        }
        SpeakerBit::FrontLeft | SpeakerBit::FrontRight => false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResamplerQuality {
    Bypass,
    FastLinear,
    BalancedSinc,
    HighPrecisionSinc,
}

impl ResamplerQuality {
    pub fn latency_frames(self) -> u32 {
        match self {
            Self::Bypass => 0,
            Self::FastLinear => 1,
            Self::BalancedSinc => 32,
            Self::HighPrecisionSinc => 128,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriftPolicy {
    IgnoreBelowPpm(u32),
    AdaptiveRatio,
    HardResetOnExceed(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResamplerTriggerReason {
    NoneMatched,
    RateMismatch,
    ClockDriftExceeded,
    FormatRenegotiated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResamplerTriggerDecision {
    pub triggered: bool,
    pub reason: ResamplerTriggerReason,
    pub source_rate_hz: u32,
    pub target_rate_hz: u32,
    pub ratio_num: u64,
    pub ratio_den: u64,
    pub quality: ResamplerQuality,
    pub estimated_latency_frames: u32,
    pub requires_stream_reset: bool,
    pub summary_zh: String,
}

pub fn evaluate_resampler_trigger(
    engine_rate_hz: u32,
    device_mix_rate_hz: u32,
    measured_drift_ppm: u32,
    drift_policy: DriftPolicy,
    preferred_quality: ResamplerQuality,
    format_changed: bool,
) -> Result<ResamplerTriggerDecision, WasapiMixSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&engine_rate_hz) {
        return Err(WasapiMixSpecError::InvalidSampleRate(engine_rate_hz));
    }
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&device_mix_rate_hz) {
        return Err(WasapiMixSpecError::InvalidSampleRate(device_mix_rate_hz));
    }

    let divisor = gcd_u64(u64::from(device_mix_rate_hz), u64::from(engine_rate_hz));
    let ratio_num = u64::from(device_mix_rate_hz) / divisor;
    let ratio_den = u64::from(engine_rate_hz) / divisor;

    if ratio_num > ratio_den.saturating_mul(MAX_RESAMPLER_RATIO)
        || ratio_den > ratio_num.saturating_mul(MAX_RESAMPLER_RATIO)
    {
        return Err(WasapiMixSpecError::ResamplerRatioOutOfRange {
            ratio_num,
            ratio_den,
        });
    }

    let effective_quality = match preferred_quality {
        ResamplerQuality::Bypass => ResamplerQuality::BalancedSinc,
        other => other,
    };

    if format_changed {
        return Ok(ResamplerTriggerDecision {
            triggered: true,
            reason: ResamplerTriggerReason::FormatRenegotiated,
            source_rate_hz: engine_rate_hz,
            target_rate_hz: device_mix_rate_hz,
            ratio_num,
            ratio_den,
            quality: effective_quality,
            estimated_latency_frames: effective_quality.latency_frames(),
            requires_stream_reset: true,
            summary_zh: format!(
                "检测到混音格式重协商，触发重采样 {engine_rate_hz} Hz -> {device_mix_rate_hz} Hz"
            ),
        });
    }

    if engine_rate_hz != device_mix_rate_hz {
        return Ok(ResamplerTriggerDecision {
            triggered: true,
            reason: ResamplerTriggerReason::RateMismatch,
            source_rate_hz: engine_rate_hz,
            target_rate_hz: device_mix_rate_hz,
            ratio_num,
            ratio_den,
            quality: effective_quality,
            estimated_latency_frames: effective_quality.latency_frames(),
            requires_stream_reset: false,
            summary_zh: format!(
                "引擎与共享混音采样率不一致，启用重采样比率 {ratio_num}:{ratio_den}"
            ),
        });
    }

    let (drift_triggered, reset_required) = match drift_policy {
        DriftPolicy::IgnoreBelowPpm(limit) => (measured_drift_ppm > limit, false),
        DriftPolicy::AdaptiveRatio => (measured_drift_ppm > 0, false),
        DriftPolicy::HardResetOnExceed(limit) => {
            (measured_drift_ppm > limit, measured_drift_ppm > limit)
        }
    };

    if drift_triggered {
        return Ok(ResamplerTriggerDecision {
            triggered: true,
            reason: ResamplerTriggerReason::ClockDriftExceeded,
            source_rate_hz: engine_rate_hz,
            target_rate_hz: device_mix_rate_hz,
            ratio_num: 1,
            ratio_den: 1,
            quality: effective_quality,
            estimated_latency_frames: effective_quality.latency_frames(),
            requires_stream_reset: reset_required,
            summary_zh: format!("时钟漂移 {measured_drift_ppm} ppm 超出策略阈值，启动漂移补偿"),
        });
    }

    Ok(ResamplerTriggerDecision {
        triggered: false,
        reason: ResamplerTriggerReason::NoneMatched,
        source_rate_hz: engine_rate_hz,
        target_rate_hz: device_mix_rate_hz,
        ratio_num: 1,
        ratio_den: 1,
        quality: ResamplerQuality::Bypass,
        estimated_latency_frames: 0,
        requires_stream_reset: false,
        summary_zh: "采样率与时钟完全匹配，直通旁路重采样器".to_string(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixFormatProfile {
    pub id: String,
    pub format: ValidatedMixFormat,
    pub downmix_policy: DownmixPolicy,
    pub drift_policy: DriftPolicy,
    pub preferred_quality: ResamplerQuality,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixSwitchPlan {
    pub mapping: ChannelMappingPlan,
    pub resampler: ResamplerTriggerDecision,
    pub total_latency_frames: u32,
}

#[derive(Debug, Default, Clone)]
pub struct WasapiMixProfileRegistry {
    profiles: BTreeMap<String, MixFormatProfile>,
    locked_ids: BTreeSet<String>,
}

impl WasapiMixProfileRegistry {
    pub fn new() -> Self {
        Self {
            profiles: BTreeMap::new(),
            locked_ids: BTreeSet::new(),
        }
    }

    pub fn register(&mut self, profile: MixFormatProfile) -> Result<(), WasapiMixSpecError> {
        if profile.id.trim().is_empty() {
            return Err(WasapiMixSpecError::EmptyProfileId);
        }
        if self.profiles.contains_key(&profile.id) {
            return Err(WasapiMixSpecError::DuplicateProfileId(profile.id));
        }
        self.profiles.insert(profile.id.clone(), profile);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<&MixFormatProfile, WasapiMixSpecError> {
        self.profiles
            .get(id)
            .ok_or_else(|| WasapiMixSpecError::ProfileNotFound(id.to_string()))
    }

    pub fn remove(&mut self, id: &str) -> Result<MixFormatProfile, WasapiMixSpecError> {
        if self.locked_ids.contains(id) {
            return Err(WasapiMixSpecError::ProfileLocked(id.to_string()));
        }
        self.profiles
            .remove(id)
            .ok_or_else(|| WasapiMixSpecError::ProfileNotFound(id.to_string()))
    }

    pub fn lock(&mut self, id: &str) -> Result<(), WasapiMixSpecError> {
        if !self.profiles.contains_key(id) {
            return Err(WasapiMixSpecError::ProfileNotFound(id.to_string()));
        }
        self.locked_ids.insert(id.to_string());
        Ok(())
    }

    pub fn unlock(&mut self, id: &str) -> Result<(), WasapiMixSpecError> {
        if !self.profiles.contains_key(id) {
            return Err(WasapiMixSpecError::ProfileNotFound(id.to_string()));
        }
        self.locked_ids.remove(id);
        Ok(())
    }

    pub fn is_locked(&self, id: &str) -> bool {
        self.locked_ids.contains(id)
    }

    pub fn list_ids(&self) -> Vec<String> {
        self.profiles.keys().cloned().collect()
    }

    pub fn evaluate_switch_plan(
        &self,
        source_id: &str,
        target_id: &str,
        measured_drift_ppm: u32,
        format_changed: bool,
    ) -> Result<MixSwitchPlan, WasapiMixSpecError> {
        let source = self.get(source_id)?;
        let target = self.get(target_id)?;
        let mapping = build_channel_mapping_plan(
            source.format.channel_mask,
            target.format.channel_mask,
            target.downmix_policy,
        )?;
        let resampler = evaluate_resampler_trigger(
            source.format.sample_rate_hz,
            target.format.sample_rate_hz,
            measured_drift_ppm,
            target.drift_policy,
            target.preferred_quality,
            format_changed,
        )?;
        let total_latency_frames = resampler.estimated_latency_frames;
        Ok(MixSwitchPlan {
            mapping,
            resampler,
            total_latency_frames,
        })
    }

    pub fn registry_fingerprint(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        for (id, profile) in &self.profiles {
            hash = fnv1a_update(hash, id.as_bytes());
            hash = fnv1a_update(hash, &profile.format.fingerprint.to_le_bytes());
            let locked_byte = if self.locked_ids.contains(id) {
                1u8
            } else {
                0u8
            };
            hash = fnv1a_update(hash, &[locked_byte]);
        }
        hash
    }
}

pub fn gain_q15_unity() -> i32 {
    GAIN_Q15_UNITY
}

fn default_mask_for_channels(channels: u16) -> Result<ChannelMask, WasapiMixSpecError> {
    let raw = match channels {
        1 => SpeakerBit::FrontCenter.bit(),
        2 => SpeakerBit::FrontLeft.bit() | SpeakerBit::FrontRight.bit(),
        _ => return Err(WasapiMixSpecError::InvalidChannelCount(channels)),
    };
    ChannelMask::new(raw)
}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.max(1)
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn compute_format_fingerprint(
    sample_rate_hz: u32,
    channels: u16,
    encoding: SampleEncoding,
    mask: u32,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_update(hash, &sample_rate_hz.to_le_bytes());
    hash = fnv1a_update(hash, &channels.to_le_bytes());
    hash = fnv1a_update(hash, &encoding.container_bits().to_le_bytes());
    hash = fnv1a_update(hash, &encoding.valid_bits().to_le_bytes());
    hash = fnv1a_update(hash, &mask.to_le_bytes());
    hash
}

fn compute_mapping_fingerprint(
    source_mask: u32,
    target_mask: u32,
    entries: &[ChannelRouteEntry],
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_update(hash, &source_mask.to_le_bytes());
    hash = fnv1a_update(hash, &target_mask.to_le_bytes());
    for entry in entries {
        hash = fnv1a_update(hash, &entry.source_index.to_le_bytes());
        hash = fnv1a_update(hash, &entry.target_index.to_le_bytes());
        hash = fnv1a_update(hash, &entry.source_speaker.bit().to_le_bytes());
        hash = fnv1a_update(hash, &entry.target_speaker.bit().to_le_bytes());
    }
    hash
}

#[cfg(test)]
mod tests;
