use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const CHUNK_MAGIC: [u8; 4] = *b"CcnK";
const FX_MAGIC_PARAMS: [u8; 4] = *b"FxCk";
const FX_MAGIC_CHUNK: [u8; 4] = *b"FPCh";
const FX_MAGIC_BANK_PROGRAMS: [u8; 4] = *b"FxBk";
const FX_MAGIC_BANK_CHUNK: [u8; 4] = *b"FBCh";

const COMMON_HEADER_LEN: usize = 28;
const PROGRAM_NAME_LEN: usize = 28;
const FXP_HEADER_LEN: usize = 56;
const FXB_HEADER_LEN: usize = 156;
const CHUNK_SIZE_FIELD_LEN: usize = 4;
const MAGIC_PREFIX_LEN: usize = 8;
const DEFAULT_FORMAT_VERSION: u32 = 1;
const DEFAULT_MAX_FILE_BYTES: usize = 64 * 1024 * 1024;
const DEFAULT_MAX_PARAMS: u32 = 4096;
const DEFAULT_MAX_PROGRAMS: u32 = 1024;
const DEFAULT_MAX_CHUNK_BYTES: u32 = 32 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Vst2FileKind {
    PresetParams,
    PresetChunk,
    BankPrograms,
    BankChunk,
}

impl Vst2FileKind {
    pub fn magic_bytes(self) -> [u8; 4] {
        match self {
            Self::PresetParams => FX_MAGIC_PARAMS,
            Self::PresetChunk => FX_MAGIC_CHUNK,
            Self::BankPrograms => FX_MAGIC_BANK_PROGRAMS,
            Self::BankChunk => FX_MAGIC_BANK_CHUNK,
        }
    }

    pub fn from_magic_bytes(magic: [u8; 4]) -> Option<Self> {
        if magic == FX_MAGIC_PARAMS {
            Some(Self::PresetParams)
        } else if magic == FX_MAGIC_CHUNK {
            Some(Self::PresetChunk)
        } else if magic == FX_MAGIC_BANK_PROGRAMS {
            Some(Self::BankPrograms)
        } else if magic == FX_MAGIC_BANK_CHUNK {
            Some(Self::BankChunk)
        } else {
            None
        }
    }

    pub fn is_preset(self) -> bool {
        matches!(self, Self::PresetParams | Self::PresetChunk)
    }

    pub fn is_bank(self) -> bool {
        matches!(self, Self::BankPrograms | Self::BankChunk)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::PresetParams => "FxCk",
            Self::PresetChunk => "FPCh",
            Self::BankPrograms => "FxBk",
            Self::BankChunk => "FBCh",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vst2ValidationPolicy {
    pub max_file_bytes: usize,
    pub max_params: u32,
    pub max_programs: u32,
    pub max_chunk_bytes: u32,
    pub expected_fx_id: Option<u32>,
    pub require_unit_params: bool,
    pub require_exact_byte_size: bool,
    pub require_exact_trailing_bytes: bool,
    pub allowed_format_versions: BTreeSet<u32>,
}

impl Default for Vst2ValidationPolicy {
    fn default() -> Self {
        let mut allowed_format_versions = BTreeSet::new();
        allowed_format_versions.insert(DEFAULT_FORMAT_VERSION);
        Self {
            max_file_bytes: DEFAULT_MAX_FILE_BYTES,
            max_params: DEFAULT_MAX_PARAMS,
            max_programs: DEFAULT_MAX_PROGRAMS,
            max_chunk_bytes: DEFAULT_MAX_CHUNK_BYTES,
            expected_fx_id: None,
            require_unit_params: false,
            require_exact_byte_size: true,
            require_exact_trailing_bytes: true,
            allowed_format_versions,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Vst2ValidationError {
    PayloadTooShort {
        expected_min: usize,
        actual: usize,
    },
    PayloadTooLarge {
        max_bytes: usize,
        actual: usize,
    },
    InvalidChunkMagic {
        found: [u8; 4],
    },
    InvalidFxMagic {
        found: [u8; 4],
    },
    ByteSizeMismatch {
        declared_total: usize,
        actual_total: usize,
    },
    UnsupportedFormatVersion {
        version: u32,
    },
    PluginIdMismatch {
        expected: u32,
        actual: u32,
    },
    InvalidProgramName {
        byte_len: usize,
    },
    CountOverflow {
        field: &'static str,
    },
    ParamCountExceeded {
        max: u32,
        actual: u32,
    },
    ProgramCountExceeded {
        max: u32,
        actual: u32,
    },
    ChunkSizeExceeded {
        max: u32,
        actual: u32,
    },
    ChunkLengthOutOfBounds {
        offset: usize,
        chunk_len: usize,
        available: usize,
    },
    ParameterNotFinite {
        index: usize,
    },
    ParameterOutOfRange {
        index: usize,
        value: f32,
    },
    CurrentProgramOutOfRange {
        current: u32,
        num_programs: u32,
    },
    NestedPresetInvalid {
        program_index: usize,
        reason: String,
    },
    TrailingBytesRemaining {
        remaining: usize,
    },
    InvalidEncoding {
        field: &'static str,
    },
    KindMismatch {
        expected: &'static str,
        actual: &'static str,
    },
}

impl fmt::Display for Vst2ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PayloadTooShort {
                expected_min,
                actual,
            } => write!(
                f,
                "数据长度不足，至少需要 {expected_min} 字节，实际仅 {actual} 字节"
            ),
            Self::PayloadTooLarge { max_bytes, actual } => write!(
                f,
                "数据总长度超出上限，最大允许 {max_bytes} 字节，实际为 {actual} 字节"
            ),
            Self::InvalidChunkMagic { found } => write!(
                f,
                "外层魔数无效，期望 CcnK，实际为 {:02X} {:02X} {:02X} {:02X}",
                found[0], found[1], found[2], found[3]
            ),
            Self::InvalidFxMagic { found } => write!(
                f,
                "子类型魔数无效，期望 FxCk/FPCh/FxBk/FBCh，实际为 {:02X} {:02X} {:02X} {:02X}",
                found[0], found[1], found[2], found[3]
            ),
            Self::ByteSizeMismatch {
                declared_total,
                actual_total,
            } => write!(
                f,
                "大端头声明总长度与实际字节数不一致，声明 {declared_total} 字节，实际 {actual_total} 字节"
            ),
            Self::UnsupportedFormatVersion { version } => {
                write!(f, "不支持的格式版本号：{version}")
            }
            Self::PluginIdMismatch { expected, actual } => write!(
                f,
                "插件标识不匹配，期望 {}，实际为 {}",
                format_fourcc(*expected),
                format_fourcc(*actual)
            ),
            Self::InvalidProgramName { byte_len } => {
                write!(f, "预设名称字节长度超出限制：{byte_len} 字节")
            }
            Self::CountOverflow { field } => write!(f, "字段 {field} 长度计算发生溢出"),
            Self::ParamCountExceeded { max, actual } => {
                write!(f, "参数数量超出上限，最大允许 {max}，实际为 {actual}")
            }
            Self::ProgramCountExceeded { max, actual } => {
                write!(f, "音色库预设数量超出上限，最大允许 {max}，实际为 {actual}")
            }
            Self::ChunkSizeExceeded { max, actual } => {
                write!(
                    f,
                    "分块长度超出上限，最大允许 {max} 字节，实际为 {actual} 字节"
                )
            }
            Self::ChunkLengthOutOfBounds {
                offset,
                chunk_len,
                available,
            } => write!(
                f,
                "偏移 {offset} 处的分块长度越界，声明 {chunk_len} 字节，可用仅 {available} 字节"
            ),
            Self::ParameterNotFinite { index } => {
                write!(f, "第 {index} 个参数值为非有限浮点数")
            }
            Self::ParameterOutOfRange { index, value } => {
                write!(f, "第 {index} 个参数值 {value} 超出归一化范围 0.0..=1.0")
            }
            Self::CurrentProgramOutOfRange {
                current,
                num_programs,
            } => write!(f, "当前预设索引 {current} 超出预设总数 {num_programs}"),
            Self::NestedPresetInvalid {
                program_index,
                reason,
            } => write!(f, "音色库内第 {program_index} 个预设校验失败：{reason}"),
            Self::TrailingBytesRemaining { remaining } => {
                write!(f, "解析完成后仍残留 {remaining} 字节未消费数据")
            }
            Self::InvalidEncoding { field } => {
                write!(f, "字段 {field} 不是有效的 UTF-8 编码文本")
            }
            Self::KindMismatch { expected, actual } => {
                write!(f, "数据子类型不匹配，期望 {expected}，实际为 {actual}")
            }
        }
    }
}

impl std::error::Error for Vst2ValidationError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vst2CommonHeader {
    pub chunk_magic: [u8; 4],
    pub byte_size: u32,
    pub kind: Vst2FileKind,
    pub version: u32,
    pub fx_id: u32,
    pub fx_version: u32,
    pub item_count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vst2PresetRecord {
    pub header: Vst2CommonHeader,
    pub program_name: String,
    pub params: Vec<f32>,
    pub chunk_bytes: Vec<u8>,
    pub total_bytes: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vst2BankRecord {
    pub header: Vst2CommonHeader,
    pub current_program: u32,
    pub programs: Vec<Vst2PresetRecord>,
    pub chunk_bytes: Vec<u8>,
    pub total_bytes: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Vst2Document {
    Preset(Vst2PresetRecord),
    Bank(Vst2BankRecord),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vst2ValidationReport {
    pub kind: Vst2FileKind,
    pub fx_id: u32,
    pub fx_version: u32,
    pub declared_byte_size: u32,
    pub actual_total_bytes: usize,
    pub item_count: u32,
    pub chunk_payload_bytes: usize,
    pub nested_program_kinds: BTreeMap<String, usize>,
    pub warnings: Vec<String>,
}

pub fn format_fourcc(value: u32) -> String {
    let bytes = value.to_be_bytes();
    let mut out = String::with_capacity(4);
    for b in bytes {
        if (0x20..=0x7E).contains(&b) {
            out.push(char::from(b));
        } else {
            out.push('?');
        }
    }
    out
}

fn read_u32_be(bytes: &[u8], offset: usize) -> Result<u32, Vst2ValidationError> {
    let end = offset
        .checked_add(4)
        .ok_or(Vst2ValidationError::CountOverflow { field: "offset" })?;
    let slice = bytes
        .get(offset..end)
        .ok_or(Vst2ValidationError::PayloadTooShort {
            expected_min: end,
            actual: bytes.len(),
        })?;
    let arr: [u8; 4] = slice
        .try_into()
        .map_err(|_| Vst2ValidationError::PayloadTooShort {
            expected_min: end,
            actual: bytes.len(),
        })?;
    Ok(u32::from_be_bytes(arr))
}

fn read_array4(bytes: &[u8], offset: usize) -> Result<[u8; 4], Vst2ValidationError> {
    let end = offset
        .checked_add(4)
        .ok_or(Vst2ValidationError::CountOverflow { field: "offset" })?;
    let slice = bytes
        .get(offset..end)
        .ok_or(Vst2ValidationError::PayloadTooShort {
            expected_min: end,
            actual: bytes.len(),
        })?;
    slice
        .try_into()
        .map_err(|_| Vst2ValidationError::PayloadTooShort {
            expected_min: end,
            actual: bytes.len(),
        })
}

fn read_f32_be(bytes: &[u8], offset: usize) -> Result<f32, Vst2ValidationError> {
    let bits = read_u32_be(bytes, offset)?;
    Ok(f32::from_be_bytes(bits.to_be_bytes()))
}

fn decode_program_name(slice: &[u8]) -> Result<String, Vst2ValidationError> {
    let end = slice.iter().position(|b| *b == 0).unwrap_or(slice.len());
    let text_bytes = slice
        .get(..end)
        .ok_or(Vst2ValidationError::InvalidEncoding {
            field: "program_name",
        })?;
    let text =
        core::str::from_utf8(text_bytes).map_err(|_| Vst2ValidationError::InvalidEncoding {
            field: "program_name",
        })?;
    Ok(text.to_string())
}

fn encode_program_name(name: &str) -> Result<[u8; PROGRAM_NAME_LEN], Vst2ValidationError> {
    let raw = name.as_bytes();
    if raw.len() >= PROGRAM_NAME_LEN {
        return Err(Vst2ValidationError::InvalidProgramName {
            byte_len: raw.len(),
        });
    }
    let mut buf = [0u8; PROGRAM_NAME_LEN];
    if let Some(target) = buf.get_mut(..raw.len()) {
        target.copy_from_slice(raw);
    }
    Ok(buf)
}

pub fn parse_vst2_header(
    bytes: &[u8],
    policy: &Vst2ValidationPolicy,
) -> Result<Vst2CommonHeader, Vst2ValidationError> {
    if bytes.len() > policy.max_file_bytes {
        return Err(Vst2ValidationError::PayloadTooLarge {
            max_bytes: policy.max_file_bytes,
            actual: bytes.len(),
        });
    }
    if bytes.len() < COMMON_HEADER_LEN {
        return Err(Vst2ValidationError::PayloadTooShort {
            expected_min: COMMON_HEADER_LEN,
            actual: bytes.len(),
        });
    }

    let chunk_magic = read_array4(bytes, 0)?;
    if chunk_magic != CHUNK_MAGIC {
        return Err(Vst2ValidationError::InvalidChunkMagic { found: chunk_magic });
    }

    let byte_size = read_u32_be(bytes, 4)?;
    let fx_magic = read_array4(bytes, 8)?;
    let kind = Vst2FileKind::from_magic_bytes(fx_magic)
        .ok_or(Vst2ValidationError::InvalidFxMagic { found: fx_magic })?;

    let version = read_u32_be(bytes, 12)?;
    if !policy.allowed_format_versions.is_empty()
        && !policy.allowed_format_versions.contains(&version)
    {
        return Err(Vst2ValidationError::UnsupportedFormatVersion { version });
    }

    let fx_id = read_u32_be(bytes, 16)?;
    if let Some(expected_fx_id) = policy.expected_fx_id
        && fx_id != expected_fx_id
    {
        return Err(Vst2ValidationError::PluginIdMismatch {
            expected: expected_fx_id,
            actual: fx_id,
        });
    }

    let fx_version = read_u32_be(bytes, 20)?;
    let item_count = read_u32_be(bytes, 24)?;

    Ok(Vst2CommonHeader {
        chunk_magic,
        byte_size,
        kind,
        version,
        fx_id,
        fx_version,
        item_count,
    })
}

fn verify_declared_byte_size(
    header: &Vst2CommonHeader,
    actual_len: usize,
    policy: &Vst2ValidationPolicy,
    warnings: &mut Vec<String>,
) -> Result<(), Vst2ValidationError> {
    let byte_size_usize = usize::try_from(header.byte_size)
        .map_err(|_| Vst2ValidationError::CountOverflow { field: "byte_size" })?;
    let declared_total = MAGIC_PREFIX_LEN
        .checked_add(byte_size_usize)
        .ok_or(Vst2ValidationError::CountOverflow { field: "byte_size" })?;
    if declared_total != actual_len {
        if policy.require_exact_byte_size {
            return Err(Vst2ValidationError::ByteSizeMismatch {
                declared_total,
                actual_total: actual_len,
            });
        }
        warnings.push(format!(
            "大端头声明总长度 {declared_total} 字节与实际 {actual_len} 字节存在偏差"
        ));
    }
    Ok(())
}

fn parse_preset_internal(
    bytes: &[u8],
    policy: &Vst2ValidationPolicy,
    check_exact_len: bool,
    warnings: &mut Vec<String>,
) -> Result<Vst2PresetRecord, Vst2ValidationError> {
    let header = parse_vst2_header(bytes, policy)?;
    if !header.kind.is_preset() {
        return Err(Vst2ValidationError::KindMismatch {
            expected: "FxCk/FPCh",
            actual: header.kind.label(),
        });
    }
    if bytes.len() < FXP_HEADER_LEN {
        return Err(Vst2ValidationError::PayloadTooShort {
            expected_min: FXP_HEADER_LEN,
            actual: bytes.len(),
        });
    }
    if header.item_count > policy.max_params {
        return Err(Vst2ValidationError::ParamCountExceeded {
            max: policy.max_params,
            actual: header.item_count,
        });
    }

    let name_slice = bytes.get(COMMON_HEADER_LEN..FXP_HEADER_LEN).ok_or(
        Vst2ValidationError::PayloadTooShort {
            expected_min: FXP_HEADER_LEN,
            actual: bytes.len(),
        },
    )?;
    let program_name = decode_program_name(name_slice)?;

    let (params, chunk_bytes, consumed) = match header.kind {
        Vst2FileKind::PresetParams => {
            let param_count = usize::try_from(header.item_count).map_err(|_| {
                Vst2ValidationError::CountOverflow {
                    field: "num_params",
                }
            })?;
            let param_bytes_len =
                param_count
                    .checked_mul(4)
                    .ok_or(Vst2ValidationError::CountOverflow {
                        field: "num_params",
                    })?;
            let end = FXP_HEADER_LEN.checked_add(param_bytes_len).ok_or(
                Vst2ValidationError::CountOverflow {
                    field: "num_params",
                },
            )?;
            if bytes.len() < end {
                return Err(Vst2ValidationError::ChunkLengthOutOfBounds {
                    offset: FXP_HEADER_LEN,
                    chunk_len: param_bytes_len,
                    available: bytes.len().saturating_sub(FXP_HEADER_LEN),
                });
            }
            let mut params = Vec::with_capacity(param_count);
            for index in 0..param_count {
                let offset = FXP_HEADER_LEN
                    .checked_add(index.checked_mul(4).ok_or(
                        Vst2ValidationError::CountOverflow {
                            field: "param_index",
                        },
                    )?)
                    .ok_or(Vst2ValidationError::CountOverflow {
                        field: "param_offset",
                    })?;
                let value = read_f32_be(bytes, offset)?;
                if !value.is_finite() {
                    return Err(Vst2ValidationError::ParameterNotFinite { index });
                }
                if policy.require_unit_params && !(0.0..=1.0).contains(&value) {
                    return Err(Vst2ValidationError::ParameterOutOfRange { index, value });
                }
                params.push(value);
            }
            (params, Vec::new(), end)
        }
        Vst2FileKind::PresetChunk => {
            let min_len = FXP_HEADER_LEN.checked_add(CHUNK_SIZE_FIELD_LEN).ok_or(
                Vst2ValidationError::CountOverflow {
                    field: "chunk_header",
                },
            )?;
            if bytes.len() < min_len {
                return Err(Vst2ValidationError::PayloadTooShort {
                    expected_min: min_len,
                    actual: bytes.len(),
                });
            }
            let chunk_size = read_u32_be(bytes, FXP_HEADER_LEN)?;
            if chunk_size > policy.max_chunk_bytes {
                return Err(Vst2ValidationError::ChunkSizeExceeded {
                    max: policy.max_chunk_bytes,
                    actual: chunk_size,
                });
            }
            let chunk_len =
                usize::try_from(chunk_size).map_err(|_| Vst2ValidationError::CountOverflow {
                    field: "chunk_size",
                })?;
            let available = bytes.len().saturating_sub(min_len);
            if chunk_len > available {
                return Err(Vst2ValidationError::ChunkLengthOutOfBounds {
                    offset: min_len,
                    chunk_len,
                    available,
                });
            }
            let end = min_len
                .checked_add(chunk_len)
                .ok_or(Vst2ValidationError::CountOverflow { field: "chunk_end" })?;
            let slice =
                bytes
                    .get(min_len..end)
                    .ok_or(Vst2ValidationError::ChunkLengthOutOfBounds {
                        offset: min_len,
                        chunk_len,
                        available,
                    })?;
            (Vec::new(), slice.to_vec(), end)
        }
        _ => {
            return Err(Vst2ValidationError::KindMismatch {
                expected: "FxCk/FPCh",
                actual: header.kind.label(),
            });
        }
    };

    if check_exact_len {
        verify_declared_byte_size(&header, consumed, policy, warnings)?;
        if bytes.len() > consumed {
            let remaining = bytes.len().saturating_sub(consumed);
            if policy.require_exact_trailing_bytes {
                return Err(Vst2ValidationError::TrailingBytesRemaining { remaining });
            }
            warnings.push(format!("检测到 {remaining} 字节未消费尾部数据"));
        }
    } else {
        let byte_size_usize = usize::try_from(header.byte_size)
            .map_err(|_| Vst2ValidationError::CountOverflow { field: "byte_size" })?;
        let declared_total = MAGIC_PREFIX_LEN
            .checked_add(byte_size_usize)
            .ok_or(Vst2ValidationError::CountOverflow { field: "byte_size" })?;
        if declared_total != consumed && policy.require_exact_byte_size {
            return Err(Vst2ValidationError::ByteSizeMismatch {
                declared_total,
                actual_total: consumed,
            });
        }
    }

    Ok(Vst2PresetRecord {
        header,
        program_name,
        params,
        chunk_bytes,
        total_bytes: consumed,
    })
}

fn parse_bank_internal(
    bytes: &[u8],
    policy: &Vst2ValidationPolicy,
    warnings: &mut Vec<String>,
) -> Result<(Vst2BankRecord, BTreeMap<String, usize>), Vst2ValidationError> {
    let header = parse_vst2_header(bytes, policy)?;
    if !header.kind.is_bank() {
        return Err(Vst2ValidationError::KindMismatch {
            expected: "FxBk/FBCh",
            actual: header.kind.label(),
        });
    }
    if bytes.len() < FXB_HEADER_LEN {
        return Err(Vst2ValidationError::PayloadTooShort {
            expected_min: FXB_HEADER_LEN,
            actual: bytes.len(),
        });
    }
    if header.item_count > policy.max_programs {
        return Err(Vst2ValidationError::ProgramCountExceeded {
            max: policy.max_programs,
            actual: header.item_count,
        });
    }

    let current_program = read_u32_be(bytes, COMMON_HEADER_LEN)?;
    if header.item_count > 0 && current_program >= header.item_count {
        return Err(Vst2ValidationError::CurrentProgramOutOfRange {
            current: current_program,
            num_programs: header.item_count,
        });
    }

    let mut nested_kinds = BTreeMap::new();
    let (programs, chunk_bytes, consumed) = match header.kind {
        Vst2FileKind::BankPrograms => {
            let mut offset = FXB_HEADER_LEN;
            let num_programs = usize::try_from(header.item_count).map_err(|_| {
                Vst2ValidationError::CountOverflow {
                    field: "num_programs",
                }
            })?;
            let mut programs = Vec::with_capacity(num_programs);
            for program_index in 0..num_programs {
                let tail = bytes
                    .get(offset..)
                    .ok_or(Vst2ValidationError::PayloadTooShort {
                        expected_min: offset,
                        actual: bytes.len(),
                    })?;
                let preset =
                    parse_preset_internal(tail, policy, false, warnings).map_err(|err| {
                        Vst2ValidationError::NestedPresetInvalid {
                            program_index,
                            reason: err.to_string(),
                        }
                    })?;
                let label = preset.header.kind.label().to_string();
                let entry = nested_kinds.entry(label).or_insert(0usize);
                *entry = entry.saturating_add(1);
                offset = offset.checked_add(preset.total_bytes).ok_or(
                    Vst2ValidationError::CountOverflow {
                        field: "bank_offset",
                    },
                )?;
                programs.push(preset);
            }
            (programs, Vec::new(), offset)
        }
        Vst2FileKind::BankChunk => {
            let min_len = FXB_HEADER_LEN.checked_add(CHUNK_SIZE_FIELD_LEN).ok_or(
                Vst2ValidationError::CountOverflow {
                    field: "bank_chunk_header",
                },
            )?;
            if bytes.len() < min_len {
                return Err(Vst2ValidationError::PayloadTooShort {
                    expected_min: min_len,
                    actual: bytes.len(),
                });
            }
            let chunk_size = read_u32_be(bytes, FXB_HEADER_LEN)?;
            if chunk_size > policy.max_chunk_bytes {
                return Err(Vst2ValidationError::ChunkSizeExceeded {
                    max: policy.max_chunk_bytes,
                    actual: chunk_size,
                });
            }
            let chunk_len =
                usize::try_from(chunk_size).map_err(|_| Vst2ValidationError::CountOverflow {
                    field: "chunk_size",
                })?;
            let available = bytes.len().saturating_sub(min_len);
            if chunk_len > available {
                return Err(Vst2ValidationError::ChunkLengthOutOfBounds {
                    offset: min_len,
                    chunk_len,
                    available,
                });
            }
            let end = min_len
                .checked_add(chunk_len)
                .ok_or(Vst2ValidationError::CountOverflow { field: "chunk_end" })?;
            let slice =
                bytes
                    .get(min_len..end)
                    .ok_or(Vst2ValidationError::ChunkLengthOutOfBounds {
                        offset: min_len,
                        chunk_len,
                        available,
                    })?;
            (Vec::new(), slice.to_vec(), end)
        }
        _ => {
            return Err(Vst2ValidationError::KindMismatch {
                expected: "FxBk/FBCh",
                actual: header.kind.label(),
            });
        }
    };

    verify_declared_byte_size(&header, consumed, policy, warnings)?;
    if bytes.len() > consumed {
        let remaining = bytes.len().saturating_sub(consumed);
        if policy.require_exact_trailing_bytes {
            return Err(Vst2ValidationError::TrailingBytesRemaining { remaining });
        }
        warnings.push(format!("检测到 {remaining} 字节未消费尾部数据"));
    }

    Ok((
        Vst2BankRecord {
            header,
            current_program,
            programs,
            chunk_bytes,
            total_bytes: consumed,
        },
        nested_kinds,
    ))
}

pub fn parse_vst2_document(
    bytes: &[u8],
    policy: &Vst2ValidationPolicy,
) -> Result<(Vst2Document, Vst2ValidationReport), Vst2ValidationError> {
    let header = parse_vst2_header(bytes, policy)?;
    let mut warnings = Vec::new();
    match header.kind {
        Vst2FileKind::PresetParams | Vst2FileKind::PresetChunk => {
            let preset = parse_preset_internal(bytes, policy, true, &mut warnings)?;
            let report = Vst2ValidationReport {
                kind: preset.header.kind,
                fx_id: preset.header.fx_id,
                fx_version: preset.header.fx_version,
                declared_byte_size: preset.header.byte_size,
                actual_total_bytes: preset.total_bytes,
                item_count: preset.header.item_count,
                chunk_payload_bytes: preset.chunk_bytes.len(),
                nested_program_kinds: BTreeMap::new(),
                warnings,
            };
            Ok((Vst2Document::Preset(preset), report))
        }
        Vst2FileKind::BankPrograms | Vst2FileKind::BankChunk => {
            let (bank, nested_program_kinds) = parse_bank_internal(bytes, policy, &mut warnings)?;
            let report = Vst2ValidationReport {
                kind: bank.header.kind,
                fx_id: bank.header.fx_id,
                fx_version: bank.header.fx_version,
                declared_byte_size: bank.header.byte_size,
                actual_total_bytes: bank.total_bytes,
                item_count: bank.header.item_count,
                chunk_payload_bytes: bank.chunk_bytes.len(),
                nested_program_kinds,
                warnings,
            };
            Ok((Vst2Document::Bank(bank), report))
        }
    }
}

pub fn encode_fxp_params(
    fx_id: u32,
    fx_version: u32,
    program_name: &str,
    params: &[f32],
) -> Result<Vec<u8>, Vst2ValidationError> {
    let num_params =
        u32::try_from(params.len()).map_err(|_| Vst2ValidationError::CountOverflow {
            field: "num_params",
        })?;
    let name_buf = encode_program_name(program_name)?;
    let param_bytes_len =
        params
            .len()
            .checked_mul(4)
            .ok_or(Vst2ValidationError::CountOverflow {
                field: "num_params",
            })?;
    let total_len = FXP_HEADER_LEN
        .checked_add(param_bytes_len)
        .ok_or(Vst2ValidationError::CountOverflow { field: "byte_size" })?;
    let byte_size = u32::try_from(total_len.saturating_sub(MAGIC_PREFIX_LEN))
        .map_err(|_| Vst2ValidationError::CountOverflow { field: "byte_size" })?;

    let mut out = Vec::with_capacity(total_len);
    out.extend_from_slice(&CHUNK_MAGIC);
    out.extend_from_slice(&byte_size.to_be_bytes());
    out.extend_from_slice(&FX_MAGIC_PARAMS);
    out.extend_from_slice(&DEFAULT_FORMAT_VERSION.to_be_bytes());
    out.extend_from_slice(&fx_id.to_be_bytes());
    out.extend_from_slice(&fx_version.to_be_bytes());
    out.extend_from_slice(&num_params.to_be_bytes());
    out.extend_from_slice(&name_buf);
    for (index, value) in params.iter().enumerate() {
        if !value.is_finite() {
            return Err(Vst2ValidationError::ParameterNotFinite { index });
        }
        out.extend_from_slice(&value.to_be_bytes());
    }
    Ok(out)
}

pub fn encode_fxp_chunk(
    fx_id: u32,
    fx_version: u32,
    program_name: &str,
    chunk: &[u8],
) -> Result<Vec<u8>, Vst2ValidationError> {
    let chunk_size =
        u32::try_from(chunk.len()).map_err(|_| Vst2ValidationError::CountOverflow {
            field: "chunk_size",
        })?;
    let name_buf = encode_program_name(program_name)?;
    let total_len = FXP_HEADER_LEN
        .checked_add(CHUNK_SIZE_FIELD_LEN)
        .and_then(|v| v.checked_add(chunk.len()))
        .ok_or(Vst2ValidationError::CountOverflow { field: "byte_size" })?;
    let byte_size = u32::try_from(total_len.saturating_sub(MAGIC_PREFIX_LEN))
        .map_err(|_| Vst2ValidationError::CountOverflow { field: "byte_size" })?;

    let mut out = Vec::with_capacity(total_len);
    out.extend_from_slice(&CHUNK_MAGIC);
    out.extend_from_slice(&byte_size.to_be_bytes());
    out.extend_from_slice(&FX_MAGIC_CHUNK);
    out.extend_from_slice(&DEFAULT_FORMAT_VERSION.to_be_bytes());
    out.extend_from_slice(&fx_id.to_be_bytes());
    out.extend_from_slice(&fx_version.to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&name_buf);
    out.extend_from_slice(&chunk_size.to_be_bytes());
    out.extend_from_slice(chunk);
    Ok(out)
}

pub fn encode_fxb_chunk(
    fx_id: u32,
    fx_version: u32,
    num_programs: u32,
    current_program: u32,
    chunk: &[u8],
) -> Result<Vec<u8>, Vst2ValidationError> {
    if num_programs > 0 && current_program >= num_programs {
        return Err(Vst2ValidationError::CurrentProgramOutOfRange {
            current: current_program,
            num_programs,
        });
    }
    let chunk_size =
        u32::try_from(chunk.len()).map_err(|_| Vst2ValidationError::CountOverflow {
            field: "chunk_size",
        })?;
    let total_len = FXB_HEADER_LEN
        .checked_add(CHUNK_SIZE_FIELD_LEN)
        .and_then(|v| v.checked_add(chunk.len()))
        .ok_or(Vst2ValidationError::CountOverflow { field: "byte_size" })?;
    let byte_size = u32::try_from(total_len.saturating_sub(MAGIC_PREFIX_LEN))
        .map_err(|_| Vst2ValidationError::CountOverflow { field: "byte_size" })?;

    let mut out = Vec::with_capacity(total_len);
    out.extend_from_slice(&CHUNK_MAGIC);
    out.extend_from_slice(&byte_size.to_be_bytes());
    out.extend_from_slice(&FX_MAGIC_BANK_CHUNK);
    out.extend_from_slice(&DEFAULT_FORMAT_VERSION.to_be_bytes());
    out.extend_from_slice(&fx_id.to_be_bytes());
    out.extend_from_slice(&fx_version.to_be_bytes());
    out.extend_from_slice(&num_programs.to_be_bytes());
    out.extend_from_slice(&current_program.to_be_bytes());
    out.resize(FXB_HEADER_LEN, 0);
    out.extend_from_slice(&chunk_size.to_be_bytes());
    out.extend_from_slice(chunk);
    Ok(out)
}

pub fn encode_fxb_programs(
    fx_id: u32,
    fx_version: u32,
    current_program: u32,
    programs: &[Vst2PresetRecord],
) -> Result<Vec<u8>, Vst2ValidationError> {
    let num_programs =
        u32::try_from(programs.len()).map_err(|_| Vst2ValidationError::CountOverflow {
            field: "num_programs",
        })?;
    if num_programs > 0 && current_program >= num_programs {
        return Err(Vst2ValidationError::CurrentProgramOutOfRange {
            current: current_program,
            num_programs,
        });
    }

    let mut nested_bytes = Vec::new();
    for preset in programs {
        let encoded = match preset.header.kind {
            Vst2FileKind::PresetParams => encode_fxp_params(
                preset.header.fx_id,
                preset.header.fx_version,
                &preset.program_name,
                &preset.params,
            )?,
            Vst2FileKind::PresetChunk => encode_fxp_chunk(
                preset.header.fx_id,
                preset.header.fx_version,
                &preset.program_name,
                &preset.chunk_bytes,
            )?,
            _ => {
                return Err(Vst2ValidationError::KindMismatch {
                    expected: "FxCk/FPCh",
                    actual: preset.header.kind.label(),
                });
            }
        };
        nested_bytes.extend_from_slice(&encoded);
    }

    let total_len = FXB_HEADER_LEN
        .checked_add(nested_bytes.len())
        .ok_or(Vst2ValidationError::CountOverflow { field: "byte_size" })?;
    let byte_size = u32::try_from(total_len.saturating_sub(MAGIC_PREFIX_LEN))
        .map_err(|_| Vst2ValidationError::CountOverflow { field: "byte_size" })?;

    let mut out = Vec::with_capacity(total_len);
    out.extend_from_slice(&CHUNK_MAGIC);
    out.extend_from_slice(&byte_size.to_be_bytes());
    out.extend_from_slice(&FX_MAGIC_BANK_PROGRAMS);
    out.extend_from_slice(&DEFAULT_FORMAT_VERSION.to_be_bytes());
    out.extend_from_slice(&fx_id.to_be_bytes());
    out.extend_from_slice(&fx_version.to_be_bytes());
    out.extend_from_slice(&num_programs.to_be_bytes());
    out.extend_from_slice(&current_program.to_be_bytes());
    out.resize(FXB_HEADER_LEN, 0);
    out.extend_from_slice(&nested_bytes);
    Ok(out)
}

#[cfg(test)]
mod tests;
