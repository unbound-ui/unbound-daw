use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const ALAC_FOURCC: [u8; 4] = [b'a', b'l', b'a', b'c'];
const STSD_FOURCC: [u8; 4] = [b's', b't', b's', b'd'];
const CHAN_FOURCC: [u8; 4] = [b'c', b'h', b'a', b'n'];
const FRMA_FOURCC: [u8; 4] = [b'f', b'r', b'm', b'a'];
const ALAC_CONFIG_LEN: usize = 24;
const ALAC_FULL_BOX_PAYLOAD_LEN: usize = 28;
const ALAC_ATOM_LEN: usize = 36;
const DEFAULT_FRAME_LENGTH: u32 = 4096;
const MAX_FRAME_LENGTH: u32 = 65535;
const MIN_CHANNELS: u8 = 1;
const MAX_CHANNELS: u8 = 8;
const MIN_SAMPLE_RATE: u32 = 8000;
const MAX_SAMPLE_RATE: u32 = 384000;
const DEFAULT_PB: u8 = 40;
const DEFAULT_MB: u8 = 10;
const DEFAULT_KB: u8 = 14;
const MAX_KB: u8 = 32;
const DEFAULT_MAX_RUN: u16 = 255;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlacAtomKind {
    Stsd,
    Alac,
    Chan,
    Frma,
}

impl AlacAtomKind {
    pub fn from_fourcc(fourcc: [u8; 4]) -> Result<Self, AlacValidationError> {
        if fourcc == STSD_FOURCC {
            Ok(Self::Stsd)
        } else if fourcc == ALAC_FOURCC {
            Ok(Self::Alac)
        } else if fourcc == CHAN_FOURCC {
            Ok(Self::Chan)
        } else if fourcc == FRMA_FOURCC {
            Ok(Self::Frma)
        } else {
            Err(AlacValidationError::InvalidFourCc { found: fourcc })
        }
    }

    pub fn fourcc(self) -> [u8; 4] {
        match self {
            Self::Stsd => STSD_FOURCC,
            Self::Alac => ALAC_FOURCC,
            Self::Chan => CHAN_FOURCC,
            Self::Frma => FRMA_FOURCC,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Stsd => "stsd",
            Self::Alac => "alac",
            Self::Chan => "chan",
            Self::Frma => "frma",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlacChannelLayout {
    Mono,
    Stereo,
    Mpeg3_0B,
    Mpeg4_0B,
    Mpeg5_0D,
    Mpeg5_1D,
    Aac6_1,
    Mpeg7_1B,
}

impl AlacChannelLayout {
    pub fn from_tag(tag: u32) -> Result<Self, AlacValidationError> {
        match tag {
            0x0064_0001 => Ok(Self::Mono),
            0x0065_0002 => Ok(Self::Stereo),
            0x0071_0003 => Ok(Self::Mpeg3_0B),
            0x0074_0004 => Ok(Self::Mpeg4_0B),
            0x0078_0005 => Ok(Self::Mpeg5_0D),
            0x007C_0006 => Ok(Self::Mpeg5_1D),
            0x008E_0007 => Ok(Self::Aac6_1),
            0x007F_0008 => Ok(Self::Mpeg7_1B),
            other => Err(AlacValidationError::UnsupportedChannelLayoutTag { tag: other }),
        }
    }

    pub fn default_for_channels(channels: u8) -> Result<Self, AlacValidationError> {
        match channels {
            1 => Ok(Self::Mono),
            2 => Ok(Self::Stereo),
            3 => Ok(Self::Mpeg3_0B),
            4 => Ok(Self::Mpeg4_0B),
            5 => Ok(Self::Mpeg5_0D),
            6 => Ok(Self::Mpeg5_1D),
            7 => Ok(Self::Aac6_1),
            8 => Ok(Self::Mpeg7_1B),
            other => Err(AlacValidationError::InvalidChannelCount { channels: other }),
        }
    }

    pub fn tag(self) -> u32 {
        match self {
            Self::Mono => 0x0064_0001,
            Self::Stereo => 0x0065_0002,
            Self::Mpeg3_0B => 0x0071_0003,
            Self::Mpeg4_0B => 0x0074_0004,
            Self::Mpeg5_0D => 0x0078_0005,
            Self::Mpeg5_1D => 0x007C_0006,
            Self::Aac6_1 => 0x008E_0007,
            Self::Mpeg7_1B => 0x007F_0008,
        }
    }

    pub fn channel_count(self) -> u8 {
        (self.tag() & 0xFFFF) as u8
    }

    pub fn channel_labels(self) -> &'static [&'static str] {
        match self {
            Self::Mono => &["C"],
            Self::Stereo => &["L", "R"],
            Self::Mpeg3_0B => &["C", "L", "R"],
            Self::Mpeg4_0B => &["C", "L", "R", "Cs"],
            Self::Mpeg5_0D => &["C", "L", "R", "Ls", "Rs"],
            Self::Mpeg5_1D => &["C", "L", "R", "Ls", "Rs", "LFE"],
            Self::Aac6_1 => &["C", "L", "R", "Ls", "Rs", "Cs", "LFE"],
            Self::Mpeg7_1B => &["C", "Lc", "Rc", "L", "R", "Ls", "Rs", "LFE"],
        }
    }

    pub fn validate_for_channels(self, channels: u8) -> Result<(), AlacValidationError> {
        let layout_channels = self.channel_count();
        if layout_channels != channels {
            return Err(AlacValidationError::ChannelLayoutMismatch {
                cookie_channels: channels,
                layout_channels,
                tag: self.tag(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlacValidationError {
    TruncatedData {
        needed: usize,
        actual: usize,
    },
    InvalidAtomSize {
        declared: u32,
        actual: usize,
    },
    InvalidFourCc {
        found: [u8; 4],
    },
    NonZeroVersionFlags {
        version: u8,
        flags: u32,
    },
    IncompatibleVersion {
        version: u8,
    },
    InvalidFrameLength {
        frame_length: u32,
    },
    InvalidBitDepth {
        bit_depth: u8,
    },
    InvalidChannelCount {
        channels: u8,
    },
    InvalidSampleRate {
        sample_rate: u32,
    },
    InvalidRiceParameter {
        name: &'static str,
        value: u8,
    },
    InvalidMaxRun {
        max_run: u16,
    },
    UnsupportedChannelLayoutTag {
        tag: u32,
    },
    ChannelLayoutMismatch {
        cookie_channels: u8,
        layout_channels: u8,
        tag: u32,
    },
    ArithmeticOverflow,
    DuplicateAtom {
        atom: &'static str,
    },
    PolicyRejected {
        reason: String,
    },
}

impl fmt::Display for AlacValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedData { needed, actual } => {
                write!(
                    f,
                    "ALAC 数据长度不足：需要至少 {needed} 字节，实际仅 {actual} 字节"
                )
            }
            Self::InvalidAtomSize { declared, actual } => {
                write!(
                    f,
                    "ALAC 原子长度字段不合法：声明 {declared} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidFourCc { found } => {
                write!(
                    f,
                    "无效的四字符原子标识：[{}, {}, {}, {}]",
                    found[0], found[1], found[2], found[3]
                )
            }
            Self::NonZeroVersionFlags { version, flags } => {
                write!(
                    f,
                    "ALAC FullBox 版本或标志位必须为零：version={version}，flags={flags}"
                )
            }
            Self::IncompatibleVersion { version } => {
                write!(f, "不支持的 ALAC 兼容版本号：{version}，规范要求为 0")
            }
            Self::InvalidFrameLength { frame_length } => {
                write!(
                    f,
                    "ALAC 帧长超出合法范围：{frame_length}，要求在 1..={MAX_FRAME_LENGTH} 之间"
                )
            }
            Self::InvalidBitDepth { bit_depth } => {
                write!(
                    f,
                    "不支持的 ALAC 位深：{bit_depth}，仅允许 16、20、24 或 32 位"
                )
            }
            Self::InvalidChannelCount { channels } => {
                write!(
                    f,
                    "ALAC 声道数超出合法范围：{channels}，要求在 {MIN_CHANNELS}..={MAX_CHANNELS} 之间"
                )
            }
            Self::InvalidSampleRate { sample_rate } => {
                write!(
                    f,
                    "ALAC 采样率超出合法范围：{sample_rate} Hz，要求在 {MIN_SAMPLE_RATE}..={MAX_SAMPLE_RATE} Hz 之间"
                )
            }
            Self::InvalidRiceParameter { name, value } => {
                write!(f, "ALAC 编码参数 {name} 取值不合法：{value}")
            }
            Self::InvalidMaxRun { max_run } => {
                write!(f, "ALAC maxRun 参数必须非零，当前值：{max_run}")
            }
            Self::UnsupportedChannelLayoutTag { tag } => {
                write!(f, "不支持的 ALAC 声道布局标签：0x{tag:08X}")
            }
            Self::ChannelLayoutMismatch {
                cookie_channels,
                layout_channels,
                tag,
            } => {
                write!(
                    f,
                    "声道布局与 Cookie 声道数不一致：Cookie 为 {cookie_channels} 声道，布局标签 0x{tag:08X} 为 {layout_channels} 声道"
                )
            }
            Self::ArithmeticOverflow => write!(f, "计算 ALAC PCM 帧字节数时发生整数溢出"),
            Self::DuplicateAtom { atom } => write!(f, "stsd 描述项中检测到重复的 {atom} 原子"),
            Self::PolicyRejected { reason } => write!(f, "ALAC 校验策略拒绝：{reason}"),
        }
    }
}

impl std::error::Error for AlacValidationError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlacMagicCookie {
    pub frame_length: u32,
    pub compatible_version: u8,
    pub bit_depth: u8,
    pub pb: u8,
    pub mb: u8,
    pub kb: u8,
    pub num_channels: u8,
    pub max_run: u16,
    pub max_frame_bytes: u32,
    pub avg_bit_rate: u32,
    pub sample_rate: u32,
}

impl AlacMagicCookie {
    pub fn default_pcm_config(
        sample_rate: u32,
        bit_depth: u8,
        num_channels: u8,
    ) -> Result<Self, AlacValidationError> {
        let cookie = Self {
            frame_length: DEFAULT_FRAME_LENGTH,
            compatible_version: 0,
            bit_depth,
            pb: DEFAULT_PB,
            mb: DEFAULT_MB,
            kb: DEFAULT_KB,
            num_channels,
            max_run: DEFAULT_MAX_RUN,
            max_frame_bytes: 0,
            avg_bit_rate: 0,
            sample_rate,
        };
        cookie.validate()?;
        Ok(cookie)
    }

    pub fn validate(&self) -> Result<(), AlacValidationError> {
        if self.compatible_version != 0 {
            return Err(AlacValidationError::IncompatibleVersion {
                version: self.compatible_version,
            });
        }
        if self.frame_length == 0 || self.frame_length > MAX_FRAME_LENGTH {
            return Err(AlacValidationError::InvalidFrameLength {
                frame_length: self.frame_length,
            });
        }
        if !matches!(self.bit_depth, 16 | 20 | 24 | 32) {
            return Err(AlacValidationError::InvalidBitDepth {
                bit_depth: self.bit_depth,
            });
        }
        if self.num_channels < MIN_CHANNELS || self.num_channels > MAX_CHANNELS {
            return Err(AlacValidationError::InvalidChannelCount {
                channels: self.num_channels,
            });
        }
        if self.sample_rate < MIN_SAMPLE_RATE || self.sample_rate > MAX_SAMPLE_RATE {
            return Err(AlacValidationError::InvalidSampleRate {
                sample_rate: self.sample_rate,
            });
        }
        if self.pb == 0 {
            return Err(AlacValidationError::InvalidRiceParameter {
                name: "pb",
                value: self.pb,
            });
        }
        if self.mb == 0 {
            return Err(AlacValidationError::InvalidRiceParameter {
                name: "mb",
                value: self.mb,
            });
        }
        if self.kb == 0 || self.kb > MAX_KB {
            return Err(AlacValidationError::InvalidRiceParameter {
                name: "kb",
                value: self.kb,
            });
        }
        if self.max_run == 0 {
            return Err(AlacValidationError::InvalidMaxRun {
                max_run: self.max_run,
            });
        }
        Ok(())
    }

    pub fn parse_from_config(bytes: &[u8]) -> Result<Self, AlacValidationError> {
        if bytes.len() < ALAC_CONFIG_LEN {
            return Err(AlacValidationError::TruncatedData {
                needed: ALAC_CONFIG_LEN,
                actual: bytes.len(),
            });
        }
        let cookie = Self {
            frame_length: read_u32_be(bytes, 0)?,
            compatible_version: bytes[4],
            bit_depth: bytes[5],
            pb: bytes[6],
            mb: bytes[7],
            kb: bytes[8],
            num_channels: bytes[9],
            max_run: read_u16_be(bytes, 10)?,
            max_frame_bytes: read_u32_be(bytes, 12)?,
            avg_bit_rate: read_u32_be(bytes, 16)?,
            sample_rate: read_u32_be(bytes, 20)?,
        };
        cookie.validate()?;
        Ok(cookie)
    }

    pub fn parse_from_full_box_payload(bytes: &[u8]) -> Result<Self, AlacValidationError> {
        if bytes.len() < ALAC_FULL_BOX_PAYLOAD_LEN {
            return Err(AlacValidationError::TruncatedData {
                needed: ALAC_FULL_BOX_PAYLOAD_LEN,
                actual: bytes.len(),
            });
        }
        let version = bytes[0];
        let flags = ((bytes[1] as u32) << 16) | ((bytes[2] as u32) << 8) | (bytes[3] as u32);
        if version != 0 || flags != 0 {
            return Err(AlacValidationError::NonZeroVersionFlags { version, flags });
        }
        Self::parse_from_config(&bytes[4..ALAC_FULL_BOX_PAYLOAD_LEN])
    }

    pub fn parse_from_atom(bytes: &[u8]) -> Result<Self, AlacValidationError> {
        if bytes.len() < ALAC_ATOM_LEN {
            return Err(AlacValidationError::TruncatedData {
                needed: ALAC_ATOM_LEN,
                actual: bytes.len(),
            });
        }
        let declared = read_u32_be(bytes, 0)?;
        if declared != ALAC_ATOM_LEN as u32 {
            return Err(AlacValidationError::InvalidAtomSize {
                declared,
                actual: bytes.len(),
            });
        }
        let fourcc = [bytes[4], bytes[5], bytes[6], bytes[7]];
        if fourcc != ALAC_FOURCC {
            return Err(AlacValidationError::InvalidFourCc { found: fourcc });
        }
        Self::parse_from_full_box_payload(&bytes[8..ALAC_ATOM_LEN])
    }

    pub fn to_config_bytes(&self) -> [u8; ALAC_CONFIG_LEN] {
        let mut out = [0u8; ALAC_CONFIG_LEN];
        write_u32_be(&mut out, 0, self.frame_length);
        out[4] = self.compatible_version;
        out[5] = self.bit_depth;
        out[6] = self.pb;
        out[7] = self.mb;
        out[8] = self.kb;
        out[9] = self.num_channels;
        write_u16_be(&mut out, 10, self.max_run);
        write_u32_be(&mut out, 12, self.max_frame_bytes);
        write_u32_be(&mut out, 16, self.avg_bit_rate);
        write_u32_be(&mut out, 20, self.sample_rate);
        out
    }

    pub fn to_atom_bytes(&self) -> [u8; ALAC_ATOM_LEN] {
        let mut out = [0u8; ALAC_ATOM_LEN];
        write_u32_be(&mut out, 0, ALAC_ATOM_LEN as u32);
        out[4..8].copy_from_slice(&ALAC_FOURCC);
        out[8..12].copy_from_slice(&[0u8; 4]);
        let config = self.to_config_bytes();
        out[12..ALAC_ATOM_LEN].copy_from_slice(&config);
        out
    }

    pub fn pcm_frame_byte_count(&self) -> Result<u64, AlacValidationError> {
        let bytes_per_sample = (self.bit_depth / 8) as u64;
        let channels = self.num_channels as u64;
        let frame_length = self.frame_length as u64;
        let adjusted_bytes_per_sample = if self.bit_depth == 20 {
            3u64
        } else {
            bytes_per_sample
        };
        frame_length
            .checked_mul(channels)
            .and_then(|samples| samples.checked_mul(adjusted_bytes_per_sample))
            .ok_or(AlacValidationError::ArithmeticOverflow)
    }

    pub fn uncompressed_bps(&self) -> Result<u64, AlacValidationError> {
        (self.sample_rate as u64)
            .checked_mul(self.bit_depth as u64)
            .and_then(|v| v.checked_mul(self.num_channels as u64))
            .ok_or(AlacValidationError::ArithmeticOverflow)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlacCompatibilityPolicy {
    pub allowed_bit_depths: BTreeSet<u8>,
    pub allowed_sample_rates: BTreeSet<u32>,
    pub require_default_tuning: bool,
    pub max_frame_length: u32,
}

impl AlacCompatibilityPolicy {
    pub fn standard_studio() -> Self {
        let mut allowed_bit_depths = BTreeSet::new();
        allowed_bit_depths.insert(16);
        allowed_bit_depths.insert(24);
        allowed_bit_depths.insert(32);

        let mut allowed_sample_rates = BTreeSet::new();
        for rate in [44100u32, 48000, 88200, 96000, 176400, 192000] {
            allowed_sample_rates.insert(rate);
        }

        Self {
            allowed_bit_depths,
            allowed_sample_rates,
            require_default_tuning: true,
            max_frame_length: 16384,
        }
    }

    pub fn check_cookie(&self, cookie: &AlacMagicCookie) -> Result<(), AlacValidationError> {
        cookie.validate()?;
        if !self.allowed_bit_depths.contains(&cookie.bit_depth) {
            return Err(AlacValidationError::PolicyRejected {
                reason: format!("位深 {} 不在策略允许集合内", cookie.bit_depth),
            });
        }
        if !self.allowed_sample_rates.contains(&cookie.sample_rate) {
            return Err(AlacValidationError::PolicyRejected {
                reason: format!("采样率 {} Hz 不在策略允许集合内", cookie.sample_rate),
            });
        }
        if cookie.frame_length > self.max_frame_length {
            return Err(AlacValidationError::PolicyRejected {
                reason: format!(
                    "帧长 {} 超过策略上限 {}",
                    cookie.frame_length, self.max_frame_length
                ),
            });
        }
        if self.require_default_tuning
            && (cookie.pb != DEFAULT_PB
                || cookie.mb != DEFAULT_MB
                || cookie.kb != DEFAULT_KB
                || cookie.max_run != DEFAULT_MAX_RUN)
        {
            return Err(AlacValidationError::PolicyRejected {
                reason: "编码调优参数与标准默认配置不一致".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlacStsdAuditReport {
    pub cookie: AlacMagicCookie,
    pub layout: AlacChannelLayout,
    pub is_standard_frame_length: bool,
    pub is_default_tuning: bool,
    pub pcm_frame_bytes: u64,
    pub uncompressed_bps: u64,
    pub checked_fields: BTreeSet<String>,
    pub summary: BTreeMap<String, String>,
    pub warnings: Vec<String>,
}

pub fn audit_alac_stsd_atoms(
    atoms: &[(AlacAtomKind, &[u8])],
    explicit_layout_tag: Option<u32>,
) -> Result<AlacStsdAuditReport, AlacValidationError> {
    let mut seen_atoms = BTreeSet::new();
    let mut alac_cookie: Option<AlacMagicCookie> = None;

    for (kind, payload) in atoms {
        if !seen_atoms.insert(*kind) {
            return Err(AlacValidationError::DuplicateAtom { atom: kind.label() });
        }
        if *kind == AlacAtomKind::Alac {
            let parsed = if payload.len() == ALAC_ATOM_LEN {
                AlacMagicCookie::parse_from_atom(payload)?
            } else if payload.len() == ALAC_FULL_BOX_PAYLOAD_LEN {
                AlacMagicCookie::parse_from_full_box_payload(payload)?
            } else {
                AlacMagicCookie::parse_from_config(payload)?
            };
            alac_cookie = Some(parsed);
        }
    }

    let cookie = alac_cookie.ok_or(AlacValidationError::TruncatedData {
        needed: ALAC_CONFIG_LEN,
        actual: 0,
    })?;

    let layout = match explicit_layout_tag {
        Some(tag) => {
            let parsed = AlacChannelLayout::from_tag(tag)?;
            parsed.validate_for_channels(cookie.num_channels)?;
            parsed
        }
        None => AlacChannelLayout::default_for_channels(cookie.num_channels)?,
    };

    let mut checked_fields = BTreeSet::new();
    for field in [
        "frame_length",
        "compatible_version",
        "bit_depth",
        "pb",
        "mb",
        "kb",
        "num_channels",
        "max_run",
        "sample_rate",
        "channel_layout",
    ] {
        checked_fields.insert(field.to_string());
    }

    let is_standard_frame_length = cookie.frame_length == DEFAULT_FRAME_LENGTH;
    let is_default_tuning = cookie.pb == DEFAULT_PB
        && cookie.mb == DEFAULT_MB
        && cookie.kb == DEFAULT_KB
        && cookie.max_run == DEFAULT_MAX_RUN;

    let mut warnings = Vec::new();
    if !is_standard_frame_length {
        warnings.push(format!(
            "当前帧长为 {}，非 ALAC 标准默认帧长 {}",
            cookie.frame_length, DEFAULT_FRAME_LENGTH
        ));
    }
    if !is_default_tuning {
        warnings
            .push("编码调优参数偏离 Apple 默认值 (pb=40, mb=10, kb=14, max_run=255)".to_string());
    }
    if cookie.num_channels > 2 && explicit_layout_tag.is_none() {
        warnings.push("多声道 ALAC 建议显式携带 chan 声道布局原子".to_string());
    }

    let pcm_frame_bytes = cookie.pcm_frame_byte_count()?;
    let uncompressed_bps = cookie.uncompressed_bps()?;

    let mut summary = BTreeMap::new();
    summary.insert("bit_depth".to_string(), cookie.bit_depth.to_string());
    summary.insert("frame_length".to_string(), cookie.frame_length.to_string());
    summary.insert("num_channels".to_string(), cookie.num_channels.to_string());
    summary.insert("sample_rate".to_string(), cookie.sample_rate.to_string());
    summary.insert("layout_tag".to_string(), format!("0x{:08X}", layout.tag()));
    summary.insert(
        "channel_labels".to_string(),
        layout.channel_labels().join(","),
    );

    Ok(AlacStsdAuditReport {
        cookie,
        layout,
        is_standard_frame_length,
        is_default_tuning,
        pcm_frame_bytes,
        uncompressed_bps,
        checked_fields,
        summary,
        warnings,
    })
}

fn read_u16_be(bytes: &[u8], offset: usize) -> Result<u16, AlacValidationError> {
    let end = offset
        .checked_add(2)
        .ok_or(AlacValidationError::ArithmeticOverflow)?;
    if bytes.len() < end {
        return Err(AlacValidationError::TruncatedData {
            needed: end,
            actual: bytes.len(),
        });
    }
    Ok(u16::from_be_bytes([bytes[offset], bytes[offset + 1]]))
}

fn read_u32_be(bytes: &[u8], offset: usize) -> Result<u32, AlacValidationError> {
    let end = offset
        .checked_add(4)
        .ok_or(AlacValidationError::ArithmeticOverflow)?;
    if bytes.len() < end {
        return Err(AlacValidationError::TruncatedData {
            needed: end,
            actual: bytes.len(),
        });
    }
    Ok(u32::from_be_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]))
}

fn write_u16_be(out: &mut [u8], offset: usize, value: u16) {
    let bytes = value.to_be_bytes();
    out[offset] = bytes[0];
    out[offset + 1] = bytes[1];
}

fn write_u32_be(out: &mut [u8], offset: usize, value: u32) {
    let bytes = value.to_be_bytes();
    out[offset] = bytes[0];
    out[offset + 1] = bytes[1];
    out[offset + 2] = bytes[2];
    out[offset + 3] = bytes[3];
}

#[cfg(test)]
mod tests;
