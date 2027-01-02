use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const PTX_MAGIC_BYTES: &[u8; 17] = b"\x030010111100101011";
const MIN_PTX_HEADER_BYTES: usize = 28;
const MAX_BLOCK_NESTING_DEPTH: u8 = 16;
const MIN_SUPPORTED_MAJOR_VERSION: u8 = 10;
const MAX_SUPPORTED_MAJOR_VERSION: u8 = 99;
const PT10_MAX_SESSION_SAMPLES: u64 = u32::MAX as u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PtxEndianness {
    LittleEndian,
    BigEndian,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PtxVersionEra {
    ProTools10,
    ProTools11To12,
    ProTools2018Plus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtxHeaderSignature {
    pub major: u8,
    pub minor: u8,
    pub revision: u8,
    pub endianness: PtxEndianness,
    pub xor_key_seed: u8,
    pub declared_header_bytes: u64,
    pub declared_sample_rate_hz: u32,
}

impl PtxHeaderSignature {
    pub fn version_era(&self) -> Result<PtxVersionEra, PtxHeaderMetaError> {
        if self.major < MIN_SUPPORTED_MAJOR_VERSION || self.major > MAX_SUPPORTED_MAJOR_VERSION {
            return Err(PtxHeaderMetaError::UnsupportedMajorVersion(self.major));
        }
        match self.major {
            10 => Ok(PtxVersionEra::ProTools10),
            11 | 12 => Ok(PtxVersionEra::ProTools11To12),
            _ => Ok(PtxVersionEra::ProTools2018Plus),
        }
    }

    pub fn validate(&self) -> Result<PtxVersionEra, PtxHeaderMetaError> {
        let era = self.version_era()?;
        if self.declared_header_bytes < MIN_PTX_HEADER_BYTES as u64 {
            return Err(PtxHeaderMetaError::InvalidDeclaredHeaderBytes {
                min_bytes: MIN_PTX_HEADER_BYTES as u64,
                actual_bytes: self.declared_header_bytes,
            });
        }
        let _ = PtxSampleRate::from_hz(self.declared_sample_rate_hz)?;
        Ok(era)
    }
}

pub fn parse_ptx_header_bytes(raw: &[u8]) -> Result<PtxHeaderSignature, PtxHeaderMetaError> {
    if raw.len() < MIN_PTX_HEADER_BYTES {
        return Err(PtxHeaderMetaError::HeaderTooShort {
            min_bytes: MIN_PTX_HEADER_BYTES,
            actual_bytes: raw.len(),
        });
    }
    if &raw[..17] != PTX_MAGIC_BYTES {
        return Err(PtxHeaderMetaError::InvalidMagicBytes);
    }
    let endianness = match raw[17] {
        0x00 => PtxEndianness::LittleEndian,
        0x01 => PtxEndianness::BigEndian,
        flag => return Err(PtxHeaderMetaError::InvalidEndiannessFlag(flag)),
    };
    let major = raw[18];
    let minor = raw[19];
    let revision = raw[20];
    let xor_key_seed = raw[21];
    let header_len_raw = [raw[22], raw[23]];
    let rate_raw = [raw[24], raw[25], raw[26], raw[27]];
    let declared_header_bytes = match endianness {
        PtxEndianness::LittleEndian => u16::from_le_bytes(header_len_raw) as u64,
        PtxEndianness::BigEndian => u16::from_be_bytes(header_len_raw) as u64,
    };
    let declared_sample_rate_hz = match endianness {
        PtxEndianness::LittleEndian => u32::from_le_bytes(rate_raw),
        PtxEndianness::BigEndian => u32::from_be_bytes(rate_raw),
    };
    let sig = PtxHeaderSignature {
        major,
        minor,
        revision,
        endianness,
        xor_key_seed,
        declared_header_bytes,
        declared_sample_rate_hz,
    };
    let _ = sig.validate()?;
    Ok(sig)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PtxBlockKind {
    SessionHeader,
    SampleRateConfig,
    AudioFileList,
    RegionCatalog,
    TrackLayout,
    TempoTimebase,
    IoRoutingMatrix,
    MarkerMemory,
    PluginState,
    Custom(u16),
}

impl PtxBlockKind {
    pub fn from_raw_tag(tag: u16) -> Self {
        match tag {
            0x1001 => Self::SessionHeader,
            0x1002 => Self::SampleRateConfig,
            0x1004 => Self::AudioFileList,
            0x100B => Self::RegionCatalog,
            0x1015 => Self::TrackLayout,
            0x1028 => Self::TempoTimebase,
            0x2030 => Self::IoRoutingMatrix,
            0x2067 => Self::MarkerMemory,
            0x2628 => Self::PluginState,
            other => Self::Custom(other),
        }
    }

    pub fn raw_tag(self) -> u16 {
        match self {
            Self::SessionHeader => 0x1001,
            Self::SampleRateConfig => 0x1002,
            Self::AudioFileList => 0x1004,
            Self::RegionCatalog => 0x100B,
            Self::TrackLayout => 0x1015,
            Self::TempoTimebase => 0x1028,
            Self::IoRoutingMatrix => 0x2030,
            Self::MarkerMemory => 0x2067,
            Self::PluginState => 0x2628,
            Self::Custom(tag) => tag,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtxBlockOffsetEntry {
    pub block_id: u32,
    pub kind: PtxBlockKind,
    pub offset: u64,
    pub byte_len: u64,
    pub depth: u8,
    pub checksum: u32,
}

impl PtxBlockOffsetEntry {
    pub fn end_offset(&self) -> Result<u64, PtxHeaderMetaError> {
        self.offset
            .checked_add(self.byte_len)
            .ok_or(PtxHeaderMetaError::BlockOffsetOverflow {
                block_id: self.block_id,
                offset: self.offset,
                byte_len: self.byte_len,
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtxBlockTableSummary {
    pub block_count: usize,
    pub block_counts_by_kind: BTreeMap<PtxBlockKind, usize>,
    pub total_top_level_payload_bytes: u64,
    pub max_observed_depth: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtxBlockOffsetTable {
    pub file_total_bytes: u64,
    pub header_end_offset: u64,
    pub entries: Vec<PtxBlockOffsetEntry>,
}

impl PtxBlockOffsetTable {
    pub fn validate(
        &self,
        require_nonzero_checksum: bool,
    ) -> Result<PtxBlockTableSummary, PtxHeaderMetaError> {
        if self.entries.is_empty() {
            return Err(PtxHeaderMetaError::EmptyBlockTable);
        }

        let mut seen_ids = BTreeSet::new();
        let mut counts_by_kind: BTreeMap<PtxBlockKind, usize> = BTreeMap::new();
        let mut last_end_by_depth: BTreeMap<u8, (u32, u64)> = BTreeMap::new();
        let mut active_ancestors: Vec<(u32, u64, u64)> = Vec::new();
        let mut total_top_level_payload_bytes: u64 = 0;
        let mut max_observed_depth: u8 = 0;
        let mut prev_entry: Option<(u32, u64)> = None;

        for entry in &self.entries {
            if !seen_ids.insert(entry.block_id) {
                return Err(PtxHeaderMetaError::DuplicateBlockId(entry.block_id));
            }
            if entry.offset < self.header_end_offset {
                return Err(PtxHeaderMetaError::BlockBeforeHeaderEnd {
                    block_id: entry.block_id,
                    offset: entry.offset,
                    header_end_offset: self.header_end_offset,
                });
            }
            if entry.byte_len == 0 {
                return Err(PtxHeaderMetaError::ZeroLengthBlock(entry.block_id));
            }
            let end_offset = entry.end_offset()?;
            if end_offset > self.file_total_bytes {
                return Err(PtxHeaderMetaError::BlockOutOfBounds {
                    block_id: entry.block_id,
                    end_offset,
                    file_total_bytes: self.file_total_bytes,
                });
            }
            if entry.depth > MAX_BLOCK_NESTING_DEPTH {
                return Err(PtxHeaderMetaError::BlockDepthExceeded {
                    block_id: entry.block_id,
                    depth: entry.depth,
                    max_depth: MAX_BLOCK_NESTING_DEPTH,
                });
            }
            if require_nonzero_checksum && entry.checksum == 0 {
                return Err(PtxHeaderMetaError::ZeroBlockChecksum(entry.block_id));
            }
            if let Some((prev_id, prev_offset)) = prev_entry {
                if entry.offset < prev_offset {
                    return Err(PtxHeaderMetaError::BlockOrderNotMonotonic {
                        block_id: entry.block_id,
                        offset: entry.offset,
                        previous_block_id: prev_id,
                        previous_offset: prev_offset,
                    });
                }
            }
            prev_entry = Some((entry.block_id, entry.offset));

            let depth_usize = entry.depth as usize;
            if depth_usize > active_ancestors.len() {
                return Err(PtxHeaderMetaError::InvalidNestingJump {
                    block_id: entry.block_id,
                    depth: entry.depth,
                    current_parent_depth: active_ancestors.len() as u8,
                });
            }
            while active_ancestors.len() > depth_usize {
                let popped_depth = (active_ancestors.len() - 1) as u8;
                if popped_depth > entry.depth {
                    let _ = last_end_by_depth.remove(&popped_depth);
                }
                let _ = active_ancestors.pop();
            }

            if depth_usize > 0 {
                let (parent_id, parent_start, parent_end) = active_ancestors[depth_usize - 1];
                if entry.offset < parent_start || end_offset > parent_end {
                    return Err(PtxHeaderMetaError::ChildBlockExceedsParent {
                        block_id: entry.block_id,
                        child_start: entry.offset,
                        child_end: end_offset,
                        parent_block_id: parent_id,
                        parent_start,
                        parent_end,
                    });
                }
            }

            if let Some(&(sibling_id, sibling_end)) = last_end_by_depth.get(&entry.depth) {
                if entry.offset < sibling_end {
                    return Err(PtxHeaderMetaError::OverlappingSiblingBlocks {
                        block_id: entry.block_id,
                        previous_block_id: sibling_id,
                    });
                }
            }

            let _ = last_end_by_depth.insert(entry.depth, (entry.block_id, end_offset));
            active_ancestors.push((entry.block_id, entry.offset, end_offset));

            if entry.depth == 0 {
                total_top_level_payload_bytes = total_top_level_payload_bytes
                    .checked_add(entry.byte_len)
                    .ok_or(PtxHeaderMetaError::BlockOffsetOverflow {
                        block_id: entry.block_id,
                        offset: total_top_level_payload_bytes,
                        byte_len: entry.byte_len,
                    })?;
            }
            if entry.depth > max_observed_depth {
                max_observed_depth = entry.depth;
            }
            let count = counts_by_kind.entry(entry.kind).or_insert(0);
            *count += 1;
        }

        if !counts_by_kind.contains_key(&PtxBlockKind::SessionHeader) {
            return Err(PtxHeaderMetaError::MissingSessionHeaderBlock);
        }
        if !counts_by_kind.contains_key(&PtxBlockKind::SampleRateConfig) {
            return Err(PtxHeaderMetaError::MissingSampleRateConfigBlock);
        }

        Ok(PtxBlockTableSummary {
            block_count: self.entries.len(),
            block_counts_by_kind: counts_by_kind,
            total_top_level_payload_bytes,
            max_observed_depth,
        })
    }

    pub fn find_by_id(&self, block_id: u32) -> Option<&PtxBlockOffsetEntry> {
        self.entries.iter().find(|entry| entry.block_id == block_id)
    }

    pub fn entries_by_kind(&self, kind: PtxBlockKind) -> Vec<&PtxBlockOffsetEntry> {
        self.entries
            .iter()
            .filter(|entry| entry.kind == kind)
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PtxSampleRate {
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
    Hz176400,
    Hz192000,
}

impl PtxSampleRate {
    pub fn from_hz(hz: u32) -> Result<Self, PtxHeaderMetaError> {
        match hz {
            44_100 => Ok(Self::Hz44100),
            48_000 => Ok(Self::Hz48000),
            88_200 => Ok(Self::Hz88200),
            96_000 => Ok(Self::Hz96000),
            176_400 => Ok(Self::Hz176400),
            192_000 => Ok(Self::Hz192000),
            other => Err(PtxHeaderMetaError::UnsupportedSampleRate(other)),
        }
    }

    pub fn as_hz(self) -> u32 {
        match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz88200 => 88_200,
            Self::Hz96000 => 96_000,
            Self::Hz176400 => 176_400,
            Self::Hz192000 => 192_000,
        }
    }

    pub fn is_high_rate(self) -> bool {
        self.as_hz() >= 88_200
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PtxBitDepth {
    Bit16,
    Bit24,
    Bit32Float,
}

impl PtxBitDepth {
    pub fn bits(self) -> u8 {
        match self {
            Self::Bit16 => 16,
            Self::Bit24 => 24,
            Self::Bit32Float => 32,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PtxPullFactor {
    None,
    Up01,
    Down01,
    Up4,
    Down4,
    Up4Up01,
    Down4Down01,
}

impl PtxPullFactor {
    pub fn effective_rate_millihz(self, base: PtxSampleRate) -> u64 {
        let base_mhz = u128::from(base.as_hz()) * 1_000;
        let result = match self {
            Self::None => base_mhz,
            Self::Up01 => (base_mhz * 1_001 + 500) / 1_000,
            Self::Down01 => (base_mhz * 1_000 + 500) / 1_001,
            Self::Up4 => (base_mhz * 25 + 12) / 24,
            Self::Down4 => (base_mhz * 24 + 12) / 25,
            Self::Up4Up01 => (base_mhz * 25 * 1_001 + 12_000) / (24 * 1_000),
            Self::Down4Down01 => (base_mhz * 24 * 1_000 + 12_512) / (25 * 1_001),
        };
        result as u64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PtxTimecodeRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997NonDrop,
    Fps2997Drop,
    Fps30,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtxSessionSampleRateSpec {
    pub header_rate_hz: u32,
    pub block_rate_hz: u32,
    pub bit_depth: PtxBitDepth,
    pub pull_factor: PtxPullFactor,
    pub timecode_rate: PtxTimecodeRate,
    pub session_length_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtxSampleRateAudit {
    pub canonical_rate: PtxSampleRate,
    pub effective_rate_millihz: u64,
    pub bit_depth: PtxBitDepth,
    pub timecode_rate: PtxTimecodeRate,
}

impl PtxSessionSampleRateSpec {
    pub fn validate(&self, era: PtxVersionEra) -> Result<PtxSampleRateAudit, PtxHeaderMetaError> {
        if self.header_rate_hz != self.block_rate_hz {
            return Err(PtxHeaderMetaError::SampleRateMismatch {
                header_rate_hz: self.header_rate_hz,
                block_rate_hz: self.block_rate_hz,
            });
        }
        let canonical_rate = PtxSampleRate::from_hz(self.header_rate_hz)?;
        if self.session_length_samples == 0 {
            return Err(PtxHeaderMetaError::EmptySessionLength);
        }
        if era == PtxVersionEra::ProTools10
            && self.session_length_samples > PT10_MAX_SESSION_SAMPLES
        {
            return Err(PtxHeaderMetaError::SessionLengthExceedsEraLimit {
                actual_samples: self.session_length_samples,
                max_samples: PT10_MAX_SESSION_SAMPLES,
            });
        }
        let effective_rate_millihz = self.pull_factor.effective_rate_millihz(canonical_rate);
        Ok(PtxSampleRateAudit {
            canonical_rate,
            effective_rate_millihz,
            bit_depth: self.bit_depth,
            timecode_rate: self.timecode_rate,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PtxValidationPolicy {
    pub require_nonzero_checksum: bool,
    pub allow_big_endian_legacy: bool,
    pub forbid_asset_sample_rate_conversion: bool,
}

impl Default for PtxValidationPolicy {
    fn default() -> Self {
        Self {
            require_nonzero_checksum: true,
            allow_big_endian_legacy: false,
            forbid_asset_sample_rate_conversion: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PtxValidationWarning {
    LegacyBigEndianHeader,
    ActivePullFactor(PtxPullFactor),
    AssetRequiresSampleRateConversion {
        asset_name: String,
        asset_rate_hz: u32,
        session_rate_hz: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtxHeaderMetaDocument {
    pub header: PtxHeaderSignature,
    pub block_table: PtxBlockOffsetTable,
    pub sample_rate_spec: PtxSessionSampleRateSpec,
    pub referenced_asset_rates_hz: BTreeMap<String, u32>,
    pub policy: PtxValidationPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtxHeaderMetaValidationReport {
    pub version_era: PtxVersionEra,
    pub endianness: PtxEndianness,
    pub sample_rate_audit: PtxSampleRateAudit,
    pub block_summary: PtxBlockTableSummary,
    pub src_required_assets: BTreeSet<String>,
    pub warnings: Vec<PtxValidationWarning>,
}

pub fn validate_ptx_header_meta_spec(
    doc: &PtxHeaderMetaDocument,
) -> Result<PtxHeaderMetaValidationReport, PtxHeaderMetaError> {
    let version_era = doc.header.validate()?;
    let mut warnings = Vec::new();

    if doc.header.endianness == PtxEndianness::BigEndian {
        if !doc.policy.allow_big_endian_legacy {
            return Err(PtxHeaderMetaError::BigEndianHeaderDisallowed);
        }
        warnings.push(PtxValidationWarning::LegacyBigEndianHeader);
    }

    if doc.block_table.header_end_offset < doc.header.declared_header_bytes {
        return Err(PtxHeaderMetaError::InvalidDeclaredHeaderBytes {
            min_bytes: doc.header.declared_header_bytes,
            actual_bytes: doc.block_table.header_end_offset,
        });
    }

    if doc.header.declared_sample_rate_hz != doc.sample_rate_spec.header_rate_hz {
        return Err(PtxHeaderMetaError::SampleRateMismatch {
            header_rate_hz: doc.header.declared_sample_rate_hz,
            block_rate_hz: doc.sample_rate_spec.header_rate_hz,
        });
    }

    let block_summary = doc
        .block_table
        .validate(doc.policy.require_nonzero_checksum)?;
    let sample_rate_audit = doc.sample_rate_spec.validate(version_era)?;

    if doc.sample_rate_spec.pull_factor != PtxPullFactor::None {
        warnings.push(PtxValidationWarning::ActivePullFactor(
            doc.sample_rate_spec.pull_factor,
        ));
    }

    let session_hz = sample_rate_audit.canonical_rate.as_hz();
    let mut src_required_assets = BTreeSet::new();
    for (asset_name, &asset_rate_hz) in &doc.referenced_asset_rates_hz {
        let _ = PtxSampleRate::from_hz(asset_rate_hz)?;
        if asset_rate_hz != session_hz {
            if doc.policy.forbid_asset_sample_rate_conversion {
                return Err(PtxHeaderMetaError::AssetSampleRateConversionForbidden {
                    asset_name: asset_name.clone(),
                    asset_rate_hz,
                    session_rate_hz: session_hz,
                });
            }
            let _ = src_required_assets.insert(asset_name.clone());
            warnings.push(PtxValidationWarning::AssetRequiresSampleRateConversion {
                asset_name: asset_name.clone(),
                asset_rate_hz,
                session_rate_hz: session_hz,
            });
        }
    }

    Ok(PtxHeaderMetaValidationReport {
        version_era,
        endianness: doc.header.endianness,
        sample_rate_audit,
        block_summary,
        src_required_assets,
        warnings,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PtxHeaderMetaError {
    HeaderTooShort {
        min_bytes: usize,
        actual_bytes: usize,
    },
    InvalidMagicBytes,
    InvalidEndiannessFlag(u8),
    UnsupportedMajorVersion(u8),
    InvalidDeclaredHeaderBytes {
        min_bytes: u64,
        actual_bytes: u64,
    },
    BigEndianHeaderDisallowed,
    EmptyBlockTable,
    DuplicateBlockId(u32),
    BlockBeforeHeaderEnd {
        block_id: u32,
        offset: u64,
        header_end_offset: u64,
    },
    ZeroLengthBlock(u32),
    BlockOffsetOverflow {
        block_id: u32,
        offset: u64,
        byte_len: u64,
    },
    BlockOutOfBounds {
        block_id: u32,
        end_offset: u64,
        file_total_bytes: u64,
    },
    BlockDepthExceeded {
        block_id: u32,
        depth: u8,
        max_depth: u8,
    },
    ZeroBlockChecksum(u32),
    BlockOrderNotMonotonic {
        block_id: u32,
        offset: u64,
        previous_block_id: u32,
        previous_offset: u64,
    },
    InvalidNestingJump {
        block_id: u32,
        depth: u8,
        current_parent_depth: u8,
    },
    ChildBlockExceedsParent {
        block_id: u32,
        child_start: u64,
        child_end: u64,
        parent_block_id: u32,
        parent_start: u64,
        parent_end: u64,
    },
    OverlappingSiblingBlocks {
        block_id: u32,
        previous_block_id: u32,
    },
    MissingSessionHeaderBlock,
    MissingSampleRateConfigBlock,
    SampleRateMismatch {
        header_rate_hz: u32,
        block_rate_hz: u32,
    },
    UnsupportedSampleRate(u32),
    EmptySessionLength,
    SessionLengthExceedsEraLimit {
        actual_samples: u64,
        max_samples: u64,
    },
    AssetSampleRateConversionForbidden {
        asset_name: String,
        asset_rate_hz: u32,
        session_rate_hz: u32,
    },
}

impl fmt::Display for PtxHeaderMetaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HeaderTooShort {
                min_bytes,
                actual_bytes,
            } => write!(
                f,
                "文件头字节长度不足：至少需要 {} 字节，实际仅 {} 字节",
                min_bytes, actual_bytes
            ),
            Self::InvalidMagicBytes => write!(f, "文件头魔数标识不匹配，无法识别为有效工程文件"),
            Self::InvalidEndiannessFlag(flag) => write!(f, "不支持的字节序标志值：{}", flag),
            Self::UnsupportedMajorVersion(major) => {
                write!(f, "不支持的工程文件主版本号：{}", major)
            }
            Self::InvalidDeclaredHeaderBytes {
                min_bytes,
                actual_bytes,
            } => write!(
                f,
                "文件头声明长度无效：至少需要 {} 字节，实际声明 {} 字节",
                min_bytes, actual_bytes
            ),
            Self::BigEndianHeaderDisallowed => write!(f, "当前策略禁止大端字节序文件头"),
            Self::EmptyBlockTable => write!(f, "块偏移表不能为空"),
            Self::DuplicateBlockId(block_id) => write!(f, "块编号重复：{}", block_id),
            Self::BlockBeforeHeaderEnd {
                block_id,
                offset,
                header_end_offset,
            } => write!(
                f,
                "块 {} 偏移量 {} 小于文件头结束位置 {}",
                block_id, offset, header_end_offset
            ),
            Self::ZeroLengthBlock(block_id) => write!(f, "块 {} 字节长度不能为零", block_id),
            Self::BlockOffsetOverflow {
                block_id,
                offset,
                byte_len,
            } => write!(
                f,
                "块 {} 偏移量 {} 与长度 {} 相加发生溢出",
                block_id, offset, byte_len
            ),
            Self::BlockOutOfBounds {
                block_id,
                end_offset,
                file_total_bytes,
            } => write!(
                f,
                "块 {} 结束位置 {} 超出文件总长度 {}",
                block_id, end_offset, file_total_bytes
            ),
            Self::BlockDepthExceeded {
                block_id,
                depth,
                max_depth,
            } => write!(
                f,
                "块 {} 嵌套层级 {} 超过允许上限 {}",
                block_id, depth, max_depth
            ),
            Self::ZeroBlockChecksum(block_id) => write!(f, "块 {} 校验和不能为零", block_id),
            Self::BlockOrderNotMonotonic {
                block_id,
                offset,
                previous_block_id,
                previous_offset,
            } => write!(
                f,
                "块偏移表未按偏移量递增排列：块 {} 偏移量 {} 小于前序块 {} 偏移量 {}",
                block_id, offset, previous_block_id, previous_offset
            ),
            Self::InvalidNestingJump {
                block_id,
                depth,
                current_parent_depth,
            } => write!(
                f,
                "块 {} 嵌套层级 {} 跳跃无效，当前父级层级为 {}",
                block_id, depth, current_parent_depth
            ),
            Self::ChildBlockExceedsParent {
                block_id,
                child_start,
                child_end,
                parent_block_id,
                parent_start,
                parent_end,
            } => write!(
                f,
                "子块 {} 范围 {}..{} 超出父块 {} 范围 {}..{}",
                block_id, child_start, child_end, parent_block_id, parent_start, parent_end
            ),
            Self::OverlappingSiblingBlocks {
                block_id,
                previous_block_id,
            } => write!(
                f,
                "同级块 {} 与前序块 {} 存在字节区间重叠",
                block_id, previous_block_id
            ),
            Self::MissingSessionHeaderBlock => write!(f, "缺少必需核心块：会话头块"),
            Self::MissingSampleRateConfigBlock => write!(f, "缺少必需核心块：采样率配置块"),
            Self::SampleRateMismatch {
                header_rate_hz,
                block_rate_hz,
            } => write!(
                f,
                "文件头采样率 {} 与采样率配置块 {} 不一致",
                header_rate_hz, block_rate_hz
            ),
            Self::UnsupportedSampleRate(hz) => write!(f, "不支持的会话采样率：{} 赫兹", hz),
            Self::EmptySessionLength => write!(f, "会话采样总长度必须大于零"),
            Self::SessionLengthExceedsEraLimit {
                actual_samples,
                max_samples,
            } => write!(
                f,
                "版本工程会话采样长度 {} 超出上限 {}",
                actual_samples, max_samples
            ),
            Self::AssetSampleRateConversionForbidden {
                asset_name,
                asset_rate_hz,
                session_rate_hz,
            } => write!(
                f,
                "音频素材 {} 采样率 {} 与会话采样率 {} 不一致且策略禁止重采样",
                asset_name, asset_rate_hz, session_rate_hz
            ),
        }
    }
}

impl Error for PtxHeaderMetaError {}

#[cfg(test)]
mod tests;
