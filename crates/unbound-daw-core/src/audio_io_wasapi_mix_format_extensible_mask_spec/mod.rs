use std::collections::{BTreeMap, BTreeSet};

const WAVE_FORMAT_EXTENSIBLE_TAG: u16 = 0xFFFE;
const EXTENSIBLE_CB_SIZE_MIN: u16 = 22;
const MAX_REASONABLE_CHANNELS: u16 = 64;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const SPEAKER_VALID_BITS_MASK: u32 = 0x0003_FFFF;

const SUBFORMAT_PCM: Guid = Guid {
    data1: 0x0000_0001,
    data2: 0x0000,
    data3: 0x0010,
    data4: [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
};

const SUBFORMAT_IEEE_FLOAT: Guid = Guid {
    data1: 0x0000_0003,
    data2: 0x0000,
    data3: 0x0010,
    data4: [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
};

const SUBFORMAT_ALAW: Guid = Guid {
    data1: 0x0000_0006,
    data2: 0x0000,
    data3: 0x0010,
    data4: [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
};

const SUBFORMAT_MULAW: Guid = Guid {
    data1: 0x0000_0007,
    data2: 0x0000,
    data3: 0x0010,
    data4: [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
};

const SUBFORMAT_DRM: Guid = Guid {
    data1: 0x0000_0009,
    data2: 0x0000,
    data3: 0x0010,
    data4: [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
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

    pub fn to_le_bytes(&self) -> [u8; 16] {
        let d1 = self.data1.to_le_bytes();
        let d2 = self.data2.to_le_bytes();
        let d3 = self.data3.to_le_bytes();
        [
            d1[0],
            d1[1],
            d1[2],
            d1[3],
            d2[0],
            d2[1],
            d3[0],
            d3[1],
            self.data4[0],
            self.data4[1],
            self.data4[2],
            self.data4[3],
            self.data4[4],
            self.data4[5],
            self.data4[6],
            self.data4[7],
        ]
    }

    pub fn to_canonical_string(&self) -> String {
        format!(
            "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            self.data1,
            self.data2,
            self.data3,
            self.data4[0],
            self.data4[1],
            self.data4[2],
            self.data4[3],
            self.data4[4],
            self.data4[5],
            self.data4[6],
            self.data4[7]
        )
    }

    pub fn parse_canonical(input: &str) -> Result<Self, String> {
        let parts: Vec<&str> = input.split('-').collect();
        if parts.len() != 5 {
            return Err(
                "子格式 GUID 格式无效，必须包含 5 段以连字符分隔的十六进制字段".to_string(),
            );
        }
        if parts[0].len() != 8
            || parts[1].len() != 4
            || parts[2].len() != 4
            || parts[3].len() != 4
            || parts[4].len() != 12
        {
            return Err("子格式 GUID 各段长度不符合标准 8-4-4-4-12 规范".to_string());
        }
        let data1 = u32::from_str_radix(parts[0], 16)
            .map_err(|_| "子格式 GUID 第 1 段包含非法十六进制字符".to_string())?;
        let data2 = u16::from_str_radix(parts[1], 16)
            .map_err(|_| "子格式 GUID 第 2 段包含非法十六进制字符".to_string())?;
        let data3 = u16::from_str_radix(parts[2], 16)
            .map_err(|_| "子格式 GUID 第 3 段包含非法十六进制字符".to_string())?;
        let mut data4 = [0u8; 8];
        for i in 0..2 {
            let start = i * 2;
            data4[i] = u8::from_str_radix(&parts[3][start..start + 2], 16)
                .map_err(|_| "子格式 GUID 第 4 段包含非法十六进制字符".to_string())?;
        }
        for i in 0..6 {
            let start = i * 2;
            data4[i + 2] = u8::from_str_radix(&parts[4][start..start + 2], 16)
                .map_err(|_| "子格式 GUID 第 5 段包含非法十六进制字符".to_string())?;
        }
        Ok(Self {
            data1,
            data2,
            data3,
            data4,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WasapiSubFormat {
    Pcm,
    IeeeFloat,
    Alaw,
    Mulaw,
    Drm,
    Unknown(Guid),
}

pub fn subformat_guid(kind: WasapiSubFormat) -> Guid {
    match kind {
        WasapiSubFormat::Pcm => SUBFORMAT_PCM,
        WasapiSubFormat::IeeeFloat => SUBFORMAT_IEEE_FLOAT,
        WasapiSubFormat::Alaw => SUBFORMAT_ALAW,
        WasapiSubFormat::Mulaw => SUBFORMAT_MULAW,
        WasapiSubFormat::Drm => SUBFORMAT_DRM,
        WasapiSubFormat::Unknown(guid) => guid,
    }
}

pub fn classify_subformat(guid: &Guid) -> WasapiSubFormat {
    if *guid == SUBFORMAT_PCM {
        WasapiSubFormat::Pcm
    } else if *guid == SUBFORMAT_IEEE_FLOAT {
        WasapiSubFormat::IeeeFloat
    } else if *guid == SUBFORMAT_ALAW {
        WasapiSubFormat::Alaw
    } else if *guid == SUBFORMAT_MULAW {
        WasapiSubFormat::Mulaw
    } else if *guid == SUBFORMAT_DRM {
        WasapiSubFormat::Drm
    } else {
        WasapiSubFormat::Unknown(*guid)
    }
}

pub fn subformat_label_zh(kind: WasapiSubFormat) -> &'static str {
    match kind {
        WasapiSubFormat::Pcm => "整数 PCM",
        WasapiSubFormat::IeeeFloat => "IEEE 浮点",
        WasapiSubFormat::Alaw => "A-law 压缩",
        WasapiSubFormat::Mulaw => "u-law 压缩",
        WasapiSubFormat::Drm => "DRM 加密",
        WasapiSubFormat::Unknown(_) => "未知子格式",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerPosition {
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

impl SpeakerPosition {
    pub fn bit_mask(&self) -> u32 {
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

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::FrontLeft => "前左",
            Self::FrontRight => "前右",
            Self::FrontCenter => "前中",
            Self::LowFrequency => "低频效果",
            Self::BackLeft => "后左",
            Self::BackRight => "后右",
            Self::FrontLeftOfCenter => "前中偏左",
            Self::FrontRightOfCenter => "前中偏右",
            Self::BackCenter => "后中",
            Self::SideLeft => "侧左",
            Self::SideRight => "侧右",
            Self::TopCenter => "顶中",
            Self::TopFrontLeft => "顶前左",
            Self::TopFrontCenter => "顶前中",
            Self::TopFrontRight => "顶前右",
            Self::TopBackLeft => "顶后左",
            Self::TopBackCenter => "顶后中",
            Self::TopBackRight => "顶后右",
        }
    }
}

fn all_speaker_positions() -> [SpeakerPosition; 18] {
    [
        SpeakerPosition::FrontLeft,
        SpeakerPosition::FrontRight,
        SpeakerPosition::FrontCenter,
        SpeakerPosition::LowFrequency,
        SpeakerPosition::BackLeft,
        SpeakerPosition::BackRight,
        SpeakerPosition::FrontLeftOfCenter,
        SpeakerPosition::FrontRightOfCenter,
        SpeakerPosition::BackCenter,
        SpeakerPosition::SideLeft,
        SpeakerPosition::SideRight,
        SpeakerPosition::TopCenter,
        SpeakerPosition::TopFrontLeft,
        SpeakerPosition::TopFrontCenter,
        SpeakerPosition::TopFrontRight,
        SpeakerPosition::TopBackLeft,
        SpeakerPosition::TopBackCenter,
        SpeakerPosition::TopBackRight,
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerLayout {
    Mono,
    Stereo,
    Quad,
    Surround40,
    Surround51,
    Surround51Side,
    Surround71,
    Surround71Wide,
    Custom,
}

pub fn standard_layout_mask(layout: SpeakerLayout) -> Option<u32> {
    match layout {
        SpeakerLayout::Mono => Some(0x0000_0004),
        SpeakerLayout::Stereo => Some(0x0000_0003),
        SpeakerLayout::Quad => Some(0x0000_0033),
        SpeakerLayout::Surround40 => Some(0x0000_0107),
        SpeakerLayout::Surround51 => Some(0x0000_003F),
        SpeakerLayout::Surround51Side => Some(0x0000_060F),
        SpeakerLayout::Surround71 => Some(0x0000_063F),
        SpeakerLayout::Surround71Wide => Some(0x0000_00FF),
        SpeakerLayout::Custom => None,
    }
}

pub fn classify_speaker_layout(mask: u32) -> SpeakerLayout {
    match mask {
        0x0000_0004 => SpeakerLayout::Mono,
        0x0000_0003 => SpeakerLayout::Stereo,
        0x0000_0033 => SpeakerLayout::Quad,
        0x0000_0107 => SpeakerLayout::Surround40,
        0x0000_003F => SpeakerLayout::Surround51,
        0x0000_060F => SpeakerLayout::Surround51Side,
        0x0000_063F => SpeakerLayout::Surround71,
        0x0000_00FF => SpeakerLayout::Surround71Wide,
        _ => SpeakerLayout::Custom,
    }
}

pub fn suggest_channel_mask_for_channels(channels: u16) -> Option<u32> {
    match channels {
        1 => standard_layout_mask(SpeakerLayout::Mono),
        2 => standard_layout_mask(SpeakerLayout::Stereo),
        4 => standard_layout_mask(SpeakerLayout::Quad),
        6 => standard_layout_mask(SpeakerLayout::Surround51),
        8 => standard_layout_mask(SpeakerLayout::Surround71),
        _ => None,
    }
}

pub fn mask_active_count(mask: u32) -> u32 {
    mask.count_ones()
}

pub fn mask_has_reserved_bits(mask: u32) -> bool {
    (mask & !SPEAKER_VALID_BITS_MASK) != 0
}

pub fn decode_speaker_positions(mask: u32) -> Vec<SpeakerPosition> {
    let mut positions = Vec::new();
    for pos in all_speaker_positions() {
        if (mask & pos.bit_mask()) != 0 {
            positions.push(pos);
        }
    }
    positions
}

pub fn channel_order_map(mask: u32) -> BTreeMap<SpeakerPosition, usize> {
    let mut map = BTreeMap::new();
    for (idx, pos) in decode_speaker_positions(mask).into_iter().enumerate() {
        map.insert(pos, idx);
    }
    map
}

pub fn channel_position_set(mask: u32) -> BTreeSet<SpeakerPosition> {
    let mut set = BTreeSet::new();
    for pos in decode_speaker_positions(mask) {
        set.insert(pos);
    }
    set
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
    pub sub_format: Guid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationPolicy {
    Strict,
    AllowZeroChannelMask,
    AllowNonStandardSubFormat,
    Permissive,
}

impl ValidationPolicy {
    fn allow_zero_mask(self) -> bool {
        matches!(self, Self::AllowZeroChannelMask | Self::Permissive)
    }

    fn allow_unknown_subformat(self) -> bool {
        matches!(self, Self::AllowNonStandardSubFormat | Self::Permissive)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ValidationIssueCode {
    InvalidFormatTag,
    InvalidCbSize,
    InvalidChannelCount,
    InvalidSampleRate,
    InvalidBitsPerSample,
    InvalidBlockAlign,
    InvalidAvgBytesPerSec,
    InvalidValidBitsPerSample,
    ReservedChannelMaskBits,
    EmptyChannelMask,
    ChannelMaskCountMismatch,
    UnsupportedSubFormat,
    SubFormatBitDepthMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError {
    pub code: ValidationIssueCode,
    pub field: &'static str,
    pub message: String,
}

impl ValidationError {
    fn new(code: ValidationIssueCode, field: &'static str, message: String) -> Self {
        Self {
            code,
            field,
            message,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedFormatSummary {
    pub sub_format: WasapiSubFormat,
    pub speaker_layout: SpeakerLayout,
    pub channels: u16,
    pub samples_per_sec: u32,
    pub container_bits: u16,
    pub valid_bits: u16,
    pub active_mask_bits: u32,
    pub is_packed_valid_bits: bool,
}

pub fn validate_wave_format_extensible(
    fmt: &WaveFormatExtensible,
    policy: ValidationPolicy,
) -> Result<ValidatedFormatSummary, Vec<ValidationError>> {
    let mut errors = Vec::new();

    if fmt.format_tag != WAVE_FORMAT_EXTENSIBLE_TAG {
        errors.push(ValidationError::new(
            ValidationIssueCode::InvalidFormatTag,
            "wFormatTag",
            format!("格式标签必须为 0xFFFE，实际值为 0x{:04X}", fmt.format_tag),
        ));
    }

    if fmt.cb_size < EXTENSIBLE_CB_SIZE_MIN {
        errors.push(ValidationError::new(
            ValidationIssueCode::InvalidCbSize,
            "cbSize",
            format!(
                "扩展头大小 cbSize 必须至少为 {} 字节，实际值为 {} 字节",
                EXTENSIBLE_CB_SIZE_MIN, fmt.cb_size
            ),
        ));
    }

    if fmt.channels == 0 || fmt.channels > MAX_REASONABLE_CHANNELS {
        errors.push(ValidationError::new(
            ValidationIssueCode::InvalidChannelCount,
            "nChannels",
            format!(
                "声道数必须在 1 到 {} 之间，实际值为 {}",
                MAX_REASONABLE_CHANNELS, fmt.channels
            ),
        ));
    }

    if fmt.samples_per_sec < MIN_SAMPLE_RATE_HZ || fmt.samples_per_sec > MAX_SAMPLE_RATE_HZ {
        errors.push(ValidationError::new(
            ValidationIssueCode::InvalidSampleRate,
            "nSamplesPerSec",
            format!(
                "采样率必须在 {} Hz 到 {} Hz 之间，实际值为 {} Hz",
                MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ, fmt.samples_per_sec
            ),
        ));
    }

    let bits_valid_container =
        fmt.bits_per_sample > 0 && fmt.bits_per_sample <= 64 && (fmt.bits_per_sample % 8 == 0);
    if !bits_valid_container {
        errors.push(ValidationError::new(
            ValidationIssueCode::InvalidBitsPerSample,
            "wBitsPerSample",
            format!(
                "容器位深必须为 8 到 64 之间的 8 的整数倍，实际值为 {}",
                fmt.bits_per_sample
            ),
        ));
    }

    if fmt.channels > 0 && bits_valid_container {
        let bytes_per_sample = fmt.bits_per_sample / 8;
        match fmt.channels.checked_mul(bytes_per_sample) {
            Some(expected_align) => {
                if fmt.block_align != expected_align {
                    errors.push(ValidationError::new(
                        ValidationIssueCode::InvalidBlockAlign,
                        "nBlockAlign",
                        format!(
                            "块对齐 nBlockAlign 应为 {} 字节，实际值为 {} 字节",
                            expected_align, fmt.block_align
                        ),
                    ));
                }
            }
            None => {
                errors.push(ValidationError::new(
                    ValidationIssueCode::InvalidBlockAlign,
                    "nBlockAlign",
                    "计算块对齐 nBlockAlign 时发生整数溢出".to_string(),
                ));
            }
        }
    }

    if fmt.samples_per_sec > 0 && fmt.block_align > 0 {
        match fmt.samples_per_sec.checked_mul(u32::from(fmt.block_align)) {
            Some(expected_avg) => {
                if fmt.avg_bytes_per_sec != expected_avg {
                    errors.push(ValidationError::new(
                        ValidationIssueCode::InvalidAvgBytesPerSec,
                        "nAvgBytesPerSec",
                        format!(
                            "平均字节率 nAvgBytesPerSec 应为 {} 字节/秒，实际值为 {} 字节/秒",
                            expected_avg, fmt.avg_bytes_per_sec
                        ),
                    ));
                }
            }
            None => {
                errors.push(ValidationError::new(
                    ValidationIssueCode::InvalidAvgBytesPerSec,
                    "nAvgBytesPerSec",
                    "计算平均字节率 nAvgBytesPerSec 时发生整数溢出".to_string(),
                ));
            }
        }
    }

    if fmt.valid_bits_per_sample == 0
        || (bits_valid_container && fmt.valid_bits_per_sample > fmt.bits_per_sample)
    {
        errors.push(ValidationError::new(
            ValidationIssueCode::InvalidValidBitsPerSample,
            "wValidBitsPerSample",
            format!(
                "有效位深 wValidBitsPerSample 必须在 1 到容器位深 {} 之间，实际值为 {}",
                fmt.bits_per_sample, fmt.valid_bits_per_sample
            ),
        ));
    }

    if mask_has_reserved_bits(fmt.channel_mask) {
        errors.push(ValidationError::new(
            ValidationIssueCode::ReservedChannelMaskBits,
            "dwChannelMask",
            format!(
                "扬声器通道掩码包含未定义或保留高位比特，实际掩码为 0x{:08X}",
                fmt.channel_mask
            ),
        ));
    }

    let active_bits = mask_active_count(fmt.channel_mask);
    if fmt.channel_mask == 0 {
        if !policy.allow_zero_mask() {
            errors.push(ValidationError::new(
                ValidationIssueCode::EmptyChannelMask,
                "dwChannelMask",
                "严格模式下扬声器通道掩码 dwChannelMask 不能为零".to_string(),
            ));
        }
    } else if active_bits != u32::from(fmt.channels) {
        errors.push(ValidationError::new(
            ValidationIssueCode::ChannelMaskCountMismatch,
            "dwChannelMask",
            format!(
                "通道掩码置位数为 {}，与声道数 {} 不一致",
                active_bits, fmt.channels
            ),
        ));
    }

    let sub_format = classify_subformat(&fmt.sub_format);
    match sub_format {
        WasapiSubFormat::Pcm => {
            if bits_valid_container && !matches!(fmt.bits_per_sample, 8 | 16 | 24 | 32) {
                errors.push(ValidationError::new(
                    ValidationIssueCode::SubFormatBitDepthMismatch,
                    "wBitsPerSample",
                    format!(
                        "整数 PCM 子格式仅支持 8/16/24/32 位容器位深，实际值为 {}",
                        fmt.bits_per_sample
                    ),
                ));
            }
        }
        WasapiSubFormat::IeeeFloat => {
            if bits_valid_container && !matches!(fmt.bits_per_sample, 32 | 64) {
                errors.push(ValidationError::new(
                    ValidationIssueCode::SubFormatBitDepthMismatch,
                    "wBitsPerSample",
                    format!(
                        "IEEE 浮点子格式仅支持 32/64 位容器位深，实际值为 {}",
                        fmt.bits_per_sample
                    ),
                ));
            }
            if fmt.valid_bits_per_sample != fmt.bits_per_sample {
                errors.push(ValidationError::new(
                    ValidationIssueCode::SubFormatBitDepthMismatch,
                    "wValidBitsPerSample",
                    format!(
                        "IEEE 浮点子格式的有效位深 {} 必须等于容器位深 {}",
                        fmt.valid_bits_per_sample, fmt.bits_per_sample
                    ),
                ));
            }
        }
        WasapiSubFormat::Alaw | WasapiSubFormat::Mulaw => {
            if fmt.bits_per_sample != 8 || fmt.valid_bits_per_sample != 8 {
                errors.push(ValidationError::new(
                    ValidationIssueCode::SubFormatBitDepthMismatch,
                    "wValidBitsPerSample",
                    format!(
                        "{}子格式要求容器位深与有效位深均为 8 位，实际值为 {}/{}",
                        subformat_label_zh(sub_format),
                        fmt.bits_per_sample,
                        fmt.valid_bits_per_sample
                    ),
                ));
            }
        }
        WasapiSubFormat::Drm => {}
        WasapiSubFormat::Unknown(_) => {
            if !policy.allow_unknown_subformat() {
                errors.push(ValidationError::new(
                    ValidationIssueCode::UnsupportedSubFormat,
                    "SubFormat",
                    format!(
                        "不支持的未知子格式 GUID：{}",
                        fmt.sub_format.to_canonical_string()
                    ),
                ));
            }
        }
    }

    if errors.is_empty() {
        Ok(ValidatedFormatSummary {
            sub_format,
            speaker_layout: classify_speaker_layout(fmt.channel_mask),
            channels: fmt.channels,
            samples_per_sec: fmt.samples_per_sec,
            container_bits: fmt.bits_per_sample,
            valid_bits: fmt.valid_bits_per_sample,
            active_mask_bits: active_bits,
            is_packed_valid_bits: fmt.valid_bits_per_sample == fmt.bits_per_sample,
        })
    } else {
        Err(errors)
    }
}

pub fn normalize_extensible_format(
    fmt: &WaveFormatExtensible,
) -> Result<WaveFormatExtensible, ValidationError> {
    if fmt.channels == 0 || fmt.channels > MAX_REASONABLE_CHANNELS {
        return Err(ValidationError::new(
            ValidationIssueCode::InvalidChannelCount,
            "nChannels",
            format!("无法规范化无效声道数：{}", fmt.channels),
        ));
    }
    if fmt.bits_per_sample == 0 || fmt.bits_per_sample > 64 || fmt.bits_per_sample % 8 != 0 {
        return Err(ValidationError::new(
            ValidationIssueCode::InvalidBitsPerSample,
            "wBitsPerSample",
            format!("无法规范化无效容器位深：{}", fmt.bits_per_sample),
        ));
    }
    let bytes_per_sample = fmt.bits_per_sample / 8;
    let block_align = fmt.channels.checked_mul(bytes_per_sample).ok_or_else(|| {
        ValidationError::new(
            ValidationIssueCode::InvalidBlockAlign,
            "nBlockAlign",
            "规范化块对齐时发生整数溢出".to_string(),
        )
    })?;
    let avg_bytes_per_sec = fmt
        .samples_per_sec
        .checked_mul(u32::from(block_align))
        .ok_or_else(|| {
            ValidationError::new(
                ValidationIssueCode::InvalidAvgBytesPerSec,
                "nAvgBytesPerSec",
                "规范化平均字节率时发生整数溢出".to_string(),
            )
        })?;
    let channel_mask = if fmt.channel_mask == 0 {
        suggest_channel_mask_for_channels(fmt.channels).unwrap_or(0)
    } else {
        fmt.channel_mask
    };
    let valid_bits_per_sample = if fmt.valid_bits_per_sample == 0 {
        fmt.bits_per_sample
    } else {
        fmt.valid_bits_per_sample
    };
    Ok(WaveFormatExtensible {
        format_tag: WAVE_FORMAT_EXTENSIBLE_TAG,
        channels: fmt.channels,
        samples_per_sec: fmt.samples_per_sec,
        avg_bytes_per_sec,
        block_align,
        bits_per_sample: fmt.bits_per_sample,
        cb_size: fmt.cb_size.max(EXTENSIBLE_CB_SIZE_MIN),
        valid_bits_per_sample,
        channel_mask,
        sub_format: fmt.sub_format,
    })
}

pub fn audit_format_compatibility_matrix(
    entries: &[(&str, WaveFormatExtensible)],
    policy: ValidationPolicy,
) -> BTreeMap<String, Result<ValidatedFormatSummary, Vec<ValidationError>>> {
    let mut matrix = BTreeMap::new();
    for (name, fmt) in entries {
        matrix.insert(
            (*name).to_string(),
            validate_wave_format_extensible(fmt, policy),
        );
    }
    matrix
}

#[cfg(test)]
mod tests;
