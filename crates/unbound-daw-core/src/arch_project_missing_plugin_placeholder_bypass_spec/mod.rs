use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod tests;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const DEFAULT_CHUNK_SIZE: usize = 4096;
const DEFAULT_MAX_PLACEHOLDERS: usize = 512;
const DEFAULT_MAX_BLOB_BYTES: usize = 64 * 1024 * 1024;
const DEFAULT_MAX_TOTAL_BYTES: usize = 512 * 1024 * 1024;
const SNAPSHOT_HEADER: &str = "UBDAW_MISSING_PLUGIN_SPEC_V1";

macro_rules! str_enum {
    ($name:ident, $field:literal { $($var:ident => $s:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $name { $($var,)+ }
        impl $name {
            pub fn as_str(self) -> &'static str { match self { $(Self::$var => $s,)+ } }
            pub fn parse(raw: &str) -> PlaceholderResult<Self> {
                match raw.trim().to_ascii_lowercase().as_str() {
                    $($s => Ok(Self::$var),)+
                    other => Err(PlaceholderError::InvalidIdentifier { field: $field, value: other.to_string() }),
                }
            }
        }
    };
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaceholderError {
    EmptyField(&'static str),
    InvalidIdentifier { field: &'static str, value: String },
    DuplicatePlaceholder(String),
    PlaceholderNotFound(String),
    DuplicateSlotLocation(String, String, u32),
    InvalidPluginVersion(String),
    IncompatibleFormat(String, String),
    IncompatibleChannelLayout(String, String),
    StateDigestMismatch { expected: u64, actual: u64 },
    StateLengthMismatch { expected: usize, actual: usize },
    StateChunkOrderInvalid { expected: usize, actual: usize },
    StateChunkMissing { expected: usize, actual: usize },
    StateBlobTooLarge { actual: usize, limit: usize },
    TotalStateQuotaExceeded { projected: usize, limit: usize },
    PlaceholderLimitExceeded(usize),
    InvalidLifecycleTransition { from: String, to: String },
    InvalidBypassMode { kind: String, mode: String },
    ParamRangeInvalid(u32),
    DuplicateParamMapping(u32),
    DuplicateMappingId(String),
    BackupNotAvailable(String),
    RollbackTokenMismatch { expected: String, actual: String },
    SnapshotHeaderInvalid(String),
    SnapshotLineMalformed { line: usize, detail: String },
    PolicyViolation(String),
    AutomationConflict(String),
    NumericValueInvalid(&'static str),
    ReplacementDescriptorMismatch { expected: String, actual: String },
    RestoreRequiresOriginal(String),
}

impl fmt::Display for PlaceholderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField(field) => write!(f, "字段不能为空：{field}"),
            Self::InvalidIdentifier { field, value } => {
                write!(f, "标识符非法：{field} = {value}")
            }
            Self::DuplicatePlaceholder(id) => write!(f, "占位符标识已存在：{id}"),
            Self::PlaceholderNotFound(id) => write!(f, "未找到占位符：{id}"),
            Self::DuplicateSlotLocation(trk, stg, idx) => {
                write!(f, "轨道插槽已被占用：{trk}/{stg}/{idx}")
            }
            Self::InvalidPluginVersion(raw) => write!(f, "插件版本号非法：{raw}"),
            Self::IncompatibleFormat(src, dst) => write!(f, "插件格式不兼容：{src} -> {dst}"),
            Self::IncompatibleChannelLayout(src, dst) => {
                write!(f, "声道布局不兼容：{src} -> {dst}")
            }
            Self::StateDigestMismatch { expected, actual } => {
                write!(
                    f,
                    "状态摘要不匹配：期望 {expected:#018x}，实际 {actual:#018x}"
                )
            }
            Self::StateLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "状态长度不匹配：期望 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::StateChunkOrderInvalid { expected, actual } => {
                write!(f, "状态分片顺序错误：期望 {expected}，实际 {actual}")
            }
            Self::StateChunkMissing { expected, actual } => {
                write!(f, "状态分片数量不完整：期望 {expected}，实际 {actual}")
            }
            Self::StateBlobTooLarge { actual, limit } => {
                write!(f, "单个插件状态超限：{actual} > {limit} 字节")
            }
            Self::TotalStateQuotaExceeded { projected, limit } => {
                write!(f, "工程状态总容量超限：{projected} > {limit} 字节")
            }
            Self::PlaceholderLimitExceeded(limit) => write!(f, "占位符数量超限：{limit}"),
            Self::InvalidLifecycleTransition { from, to } => {
                write!(f, "非法状态流转：{from} -> {to}")
            }
            Self::InvalidBypassMode { kind, mode } => {
                write!(f, "插件类型 {kind} 不支持旁通模式 {mode}")
            }
            Self::ParamRangeInvalid(pid) => write!(f, "参数映射区间非法：参数 {pid}"),
            Self::DuplicateParamMapping(pid) => write!(f, "源参数存在重复映射：参数 {pid}"),
            Self::DuplicateMappingId(id) => write!(f, "替换映射标识已存在：{id}"),
            Self::BackupNotAvailable(id) => write!(f, "缺少可用原始状态备份：{id}"),
            Self::RollbackTokenMismatch { expected, actual } => {
                write!(f, "回滚令牌不匹配：期望 {expected}，实际 {actual}")
            }
            Self::SnapshotHeaderInvalid(actual) => write!(f, "快照文件头非法：{actual}"),
            Self::SnapshotLineMalformed { line, detail } => {
                write!(f, "快照第 {line} 行解析失败：{detail}")
            }
            Self::PolicyViolation(reason) => write!(f, "违反占位符策略：{reason}"),
            Self::AutomationConflict(id) => write!(f, "自动化绑定冲突：{id}"),
            Self::NumericValueInvalid(field) => write!(f, "数值非法：{field}"),
            Self::ReplacementDescriptorMismatch { expected, actual } => {
                write!(f, "替换源插件标识不匹配：期望 {expected}，实际 {actual}")
            }
            Self::RestoreRequiresOriginal(id) => write!(f, "不满足原样恢复条件：{id}"),
        }
    }
}

impl std::error::Error for PlaceholderError {}

pub type PlaceholderResult<T> = Result<T, PlaceholderError>;

fn check_non_empty(field: &'static str, value: &str) -> PlaceholderResult<()> {
    if value.trim().is_empty() {
        return Err(PlaceholderError::EmptyField(field));
    }
    Ok(())
}

fn check_id(field: &'static str, value: &str) -> PlaceholderResult<()> {
    check_non_empty(field, value)?;
    let ok = value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ':' | '/'));
    if !ok {
        return Err(PlaceholderError::InvalidIdentifier {
            field,
            value: value.to_string(),
        });
    }
    Ok(())
}

fn check_finite(field: &'static str, value: f64) -> PlaceholderResult<()> {
    if !value.is_finite() {
        return Err(PlaceholderError::NumericValueInvalid(field));
    }
    Ok(())
}

fn fnv1a_hash(bytes: &[u8]) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(FNV_PRIME);
    }
    h
}

fn block_xor(bytes: &[u8]) -> u64 {
    let mut acc = 0_u64;
    let mut iter = bytes.chunks_exact(8);
    for c in &mut iter {
        let mut buf = [0_u8; 8];
        buf.copy_from_slice(c);
        acc ^= u64::from_le_bytes(buf);
    }
    let rem = iter.remainder();
    if !rem.is_empty() {
        let mut buf = [0_u8; 8];
        buf[..rem.len()].copy_from_slice(rem);
        acc ^= u64::from_le_bytes(buf);
    }
    acc
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn hex_decode(input: &str) -> Option<Vec<u8>> {
    let raw = input.as_bytes();
    if !raw.len().is_multiple_of(2) {
        return None;
    }
    let nibble = |b: u8| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    };
    let mut out = Vec::with_capacity(raw.len() / 2);
    for pair in raw.chunks_exact(2) {
        out.push((nibble(pair[0])? << 4) | nibble(pair[1])?);
    }
    Some(out)
}

fn esc(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '|' => out.push_str("\\p"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '=' => out.push_str("\\e"),
            other => out.push(other),
        }
    }
    out
}

fn unesc(value: &str, line: usize) -> PlaceholderResult<String> {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('p') => out.push('|'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('e') => out.push('='),
                Some(o) => {
                    return Err(PlaceholderError::SnapshotLineMalformed {
                        line,
                        detail: format!("未知转义 \\{o}"),
                    });
                }
                None => {
                    return Err(PlaceholderError::SnapshotLineMalformed {
                        line,
                        detail: "行尾孤立转义符".to_string(),
                    });
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

str_enum!(PluginFormat, "plugin_format" { Vst3 => "vst3", Clap => "clap", AudioUnit => "au", Lv2 => "lv2", Internal => "internal", Custom => "custom" });

impl PluginFormat {
    pub fn can_bridge_to(self, target: Self) -> bool {
        self == target
            || matches!(
                (self, target),
                (Self::Vst3, Self::Clap)
                    | (Self::Clap, Self::Vst3)
                    | (Self::Vst3, Self::AudioUnit)
                    | (Self::AudioUnit, Self::Vst3)
                    | (Self::Clap, Self::Lv2)
                    | (Self::Lv2, Self::Clap)
            )
    }
}

str_enum!(PluginKind, "plugin_kind" { Instrument => "instrument", AudioEffect => "audio_effect", MidiEffect => "midi_effect", Analyzer => "analyzer", Utility => "utility", Spatializer => "spatializer" });

impl PluginKind {
    pub fn passes_audio_by_default(self) -> bool {
        !matches!(self, Self::Instrument)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    pub build: u32,
}

impl PluginVersion {
    pub fn new(major: u32, minor: u32, patch: u32, build: u32) -> Self {
        Self {
            major,
            minor,
            patch,
            build,
        }
    }

    pub fn parse(raw: &str) -> PlaceholderResult<Self> {
        let s = raw.trim();
        let parts: Vec<&str> = s.split('.').collect();
        if s.is_empty() || parts.len() > 4 {
            return Err(PlaceholderError::InvalidPluginVersion(raw.to_string()));
        }
        let mut n = [0_u32; 4];
        for (i, p) in parts.iter().enumerate() {
            n[i] = p
                .parse::<u32>()
                .map_err(|_| PlaceholderError::InvalidPluginVersion(raw.to_string()))?;
        }
        Ok(Self::new(n[0], n[1], n[2], n[3]))
    }

    pub fn is_backward_compatible_with(self, older: Self) -> bool {
        self.major == older.major && self >= older
    }
}

impl fmt::Display for PluginVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.build > 0 {
            write!(
                f,
                "{}.{}.{}.{}",
                self.major, self.minor, self.patch, self.build
            )
        } else {
            write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround51,
    Surround71,
    Atmos714,
    Custom(u16),
}

impl ChannelLayout {
    pub fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Atmos714 => 12,
            Self::Custom(n) => n,
        }
    }

    pub fn from_count(ch: u16) -> Self {
        match ch {
            1 => Self::Mono,
            2 => Self::Stereo,
            3 => Self::Lcr,
            4 => Self::Quad,
            6 => Self::Surround51,
            8 => Self::Surround71,
            12 => Self::Atmos714,
            other => Self::Custom(other),
        }
    }

    pub fn as_str(self) -> String {
        match self {
            Self::Mono => "mono".to_string(),
            Self::Stereo => "stereo".to_string(),
            Self::Lcr => "lcr".to_string(),
            Self::Quad => "quad".to_string(),
            Self::Surround51 => "5.1".to_string(),
            Self::Surround71 => "7.1".to_string(),
            Self::Atmos714 => "7.1.4".to_string(),
            Self::Custom(n) => format!("custom:{n}"),
        }
    }

    pub fn is_lossless_compatible(self, target: Self) -> bool {
        self.channel_count() <= target.channel_count()
    }

    pub fn requires_fold_down(self, target: Self) -> bool {
        self.channel_count() > target.channel_count()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusLayoutSpec {
    pub main_input: ChannelLayout,
    pub main_output: ChannelLayout,
    pub sidechain_inputs: u16,
    pub aux_outputs: u16,
    pub midi_inputs: u16,
    pub midi_outputs: u16,
}

impl BusLayoutSpec {
    pub fn stereo_effect() -> Self {
        Self {
            main_input: ChannelLayout::Stereo,
            main_output: ChannelLayout::Stereo,
            sidechain_inputs: 0,
            aux_outputs: 0,
            midi_inputs: 0,
            midi_outputs: 0,
        }
    }

    pub fn stereo_instrument() -> Self {
        Self {
            main_input: ChannelLayout::Custom(0),
            main_output: ChannelLayout::Stereo,
            sidechain_inputs: 0,
            aux_outputs: 0,
            midi_inputs: 1,
            midi_outputs: 0,
        }
    }

    pub fn has_sidechain(&self) -> bool {
        self.sidechain_inputs > 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginDescriptor {
    pub plugin_id: String,
    pub vendor: String,
    pub name: String,
    pub format: PluginFormat,
    pub kind: PluginKind,
    pub version: PluginVersion,
    pub bus_layout: BusLayoutSpec,
    pub param_count: u32,
    pub latency_samples: u32,
    pub supports_bypass: bool,
    pub supports_state_chunk: bool,
    pub original_path_hint: String,
}

impl PluginDescriptor {
    pub fn validate(&self) -> PlaceholderResult<()> {
        check_id("plugin_id", &self.plugin_id)?;
        check_non_empty("vendor", &self.vendor)?;
        check_non_empty("name", &self.name)?;
        Ok(())
    }

    pub fn normalized_signature(&self) -> String {
        format!(
            "{}::{}::{}",
            self.vendor.trim().to_ascii_lowercase(),
            self.name.trim().to_ascii_lowercase(),
            self.kind.as_str()
        )
    }
}

str_enum!(StateEncoding, "state_encoding" { RawBinary => "raw_binary", Base64Chunk => "base64_chunk", VendorPresetXml => "vendor_preset_xml", FxpChunk => "fxp_chunk", Vst3ComponentController => "vst3_component_controller" });

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StateDigest {
    pub fnv64: u64,
    pub byte_len: usize,
    pub block_xor: u64,
    pub chunk_count: usize,
}

impl StateDigest {
    pub fn compute(bytes: &[u8], chunk_size: usize) -> Self {
        let cs = chunk_size.max(1);
        let chunk_count = if bytes.is_empty() {
            0
        } else {
            bytes.len().div_ceil(cs)
        };
        Self {
            fnv64: fnv1a_hash(bytes),
            byte_len: bytes.len(),
            block_xor: block_xor(bytes),
            chunk_count,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateChunk {
    pub index: usize,
    pub total: usize,
    pub offset: usize,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateBlob {
    pub encoding: StateEncoding,
    pub schema_version: u32,
    pub original_plugin_version: PluginVersion,
    pub bytes: Vec<u8>,
    pub digest: StateDigest,
    pub sidecar_meta: BTreeMap<String, String>,
    pub immutable_passthrough: bool,
}

impl StateBlob {
    pub fn new(
        encoding: StateEncoding,
        schema_version: u32,
        original_plugin_version: PluginVersion,
        bytes: Vec<u8>,
    ) -> Self {
        let digest = StateDigest::compute(&bytes, DEFAULT_CHUNK_SIZE);
        Self {
            encoding,
            schema_version,
            original_plugin_version,
            bytes,
            digest,
            sidecar_meta: BTreeMap::new(),
            immutable_passthrough: true,
        }
    }

    pub fn byte_len(&self) -> usize {
        self.bytes.len()
    }

    pub fn verify_integrity(&self) -> PlaceholderResult<()> {
        if self.bytes.len() != self.digest.byte_len {
            return Err(PlaceholderError::StateLengthMismatch {
                expected: self.digest.byte_len,
                actual: self.bytes.len(),
            });
        }
        let fnv = fnv1a_hash(&self.bytes);
        if fnv != self.digest.fnv64 {
            return Err(PlaceholderError::StateDigestMismatch {
                expected: self.digest.fnv64,
                actual: fnv,
            });
        }
        let x = block_xor(&self.bytes);
        if x != self.digest.block_xor {
            return Err(PlaceholderError::StateDigestMismatch {
                expected: self.digest.block_xor,
                actual: x,
            });
        }
        Ok(())
    }

    pub fn split_chunks(&self, chunk_size: usize) -> Vec<StateChunk> {
        let cs = chunk_size.max(1);
        if self.bytes.is_empty() {
            return Vec::new();
        }
        let total = self.bytes.len().div_ceil(cs);
        self.bytes
            .chunks(cs)
            .enumerate()
            .map(|(index, slice)| StateChunk {
                index,
                total,
                offset: index * cs,
                bytes: slice.to_vec(),
            })
            .collect()
    }

    pub fn reassemble_chunks(
        encoding: StateEncoding,
        schema_version: u32,
        original_plugin_version: PluginVersion,
        expected: StateDigest,
        chunks: &[StateChunk],
    ) -> PlaceholderResult<Self> {
        if chunks.is_empty() {
            let blob = Self::new(
                encoding,
                schema_version,
                original_plugin_version,
                Vec::new(),
            );
            if expected.byte_len != 0 || expected.fnv64 != blob.digest.fnv64 {
                return Err(PlaceholderError::StateLengthMismatch {
                    expected: expected.byte_len,
                    actual: 0,
                });
            }
            return Ok(blob);
        }
        let total = chunks[0].total;
        if chunks.len() != total {
            return Err(PlaceholderError::StateChunkMissing {
                expected: total,
                actual: chunks.len(),
            });
        }
        let mut bytes = Vec::with_capacity(expected.byte_len);
        for (i, c) in chunks.iter().enumerate() {
            if c.index != i {
                return Err(PlaceholderError::StateChunkOrderInvalid {
                    expected: i,
                    actual: c.index,
                });
            }
            bytes.extend_from_slice(&c.bytes);
        }
        let mut blob = Self::new(encoding, schema_version, original_plugin_version, bytes);
        blob.digest.fnv64 = expected.fnv64;
        blob.digest.byte_len = expected.byte_len;
        blob.digest.block_xor = expected.block_xor;
        blob.verify_integrity()?;
        Ok(blob)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterSnapshot {
    pub param_id: u32,
    pub name: String,
    pub unit: String,
    pub normalized_value: f64,
    pub display_text: String,
    pub is_automatable: bool,
    pub is_bypass_param: bool,
}

impl ParameterSnapshot {
    pub fn validate(&self) -> PlaceholderResult<()> {
        check_non_empty("param_name", &self.name)?;
        check_finite("normalized_value", self.normalized_value)?;
        if !(0.0..=1.0).contains(&self.normalized_value) {
            return Err(PlaceholderError::NumericValueInvalid("normalized_value"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationBinding {
    pub binding_id: String,
    pub param_id: u32,
    pub lane_id: String,
    pub point_count: u32,
    pub preserved_during_placeholder: bool,
}

impl AutomationBinding {
    pub fn validate(&self) -> PlaceholderResult<()> {
        check_id("binding_id", &self.binding_id)?;
        check_id("lane_id", &self.lane_id)?;
        Ok(())
    }
}

str_enum!(MissingReason, "missing_reason" { BinaryNotInstalled => "binary_not_installed", ArchitectureMismatch => "architecture_mismatch", LicenseUnavailable => "license_unavailable", LoadCrashedQuarantined => "load_crashed_quarantined", VersionIncompatible => "version_incompatible", UserForcedPlaceholder => "user_forced_placeholder", SandboxedHostMissing => "sandboxed_host_missing", PathUnresolved => "path_unresolved" });

str_enum!(BypassMode, "bypass_mode" { HardPassThrough => "hard_pass_through", SoftCrossfadePassThrough => "soft_crossfade_pass_through", MuteOutput => "mute_output", WetDryZeroLocked => "wet_dry_zero_locked", InstrumentSilencePassMidi => "instrument_silence_pass_midi" });

impl BypassMode {
    pub fn is_valid_for(self, kind: PluginKind) -> bool {
        match kind {
            PluginKind::Instrument => {
                matches!(self, Self::InstrumentSilencePassMidi | Self::MuteOutput)
            }
            PluginKind::MidiEffect => matches!(
                self,
                Self::HardPassThrough | Self::MuteOutput | Self::InstrumentSilencePassMidi
            ),
            _ => !matches!(self, Self::InstrumentSilencePassMidi),
        }
    }
}

str_enum!(PlaceholderLifecycle, "lifecycle" { ActivePlaceholder => "active_placeholder", ProbePending => "probe_pending", CandidateMatched => "candidate_matched", ReplacementStaged => "replacement_staged", ReplacementVerified => "replacement_verified", RestoredOriginal => "restored_original", ReplacedByMapping => "replaced_by_mapping", PermanentlyRemoved => "permanently_removed" });

impl PlaceholderLifecycle {
    pub fn can_transition_to(self, next: Self) -> bool {
        if self == next {
            return true;
        }
        match self {
            Self::ActivePlaceholder => matches!(
                next,
                Self::ProbePending
                    | Self::CandidateMatched
                    | Self::ReplacementStaged
                    | Self::RestoredOriginal
                    | Self::PermanentlyRemoved
            ),
            Self::ProbePending => matches!(
                next,
                Self::ActivePlaceholder
                    | Self::CandidateMatched
                    | Self::RestoredOriginal
                    | Self::PermanentlyRemoved
            ),
            Self::CandidateMatched => matches!(
                next,
                Self::ActivePlaceholder
                    | Self::ReplacementStaged
                    | Self::RestoredOriginal
                    | Self::PermanentlyRemoved
            ),
            Self::ReplacementStaged => matches!(
                next,
                Self::ActivePlaceholder
                    | Self::ReplacementVerified
                    | Self::ReplacedByMapping
                    | Self::PermanentlyRemoved
            ),
            Self::ReplacementVerified => matches!(
                next,
                Self::ActivePlaceholder | Self::ReplacedByMapping | Self::ReplacementStaged
            ),
            Self::ReplacedByMapping | Self::RestoredOriginal => {
                matches!(next, Self::ActivePlaceholder)
            }
            Self::PermanentlyRemoved => false,
        }
    }
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::PermanentlyRemoved)
    }
}

str_enum!(InsertStage, "insert_stage" { PreFader => "pre_fader", PostFader => "post_fader", MasterBus => "master_bus", SendReturn => "send_return", InputMonitor => "input_monitor" });

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SlotLocation {
    pub track_id: String,
    pub insert_stage: InsertStage,
    pub chain_index: u32,
}

impl SlotLocation {
    pub fn new(
        track_id: &str,
        insert_stage: InsertStage,
        chain_index: u32,
    ) -> PlaceholderResult<Self> {
        check_id("track_id", track_id)?;
        Ok(Self {
            track_id: track_id.to_string(),
            insert_stage,
            chain_index,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoutingContract {
    pub input_channels: u16,
    pub output_channels: u16,
    pub preserve_latency_samples: u32,
    pub midi_thru: bool,
    pub sidechain_pass_through: bool,
    pub phase_invert_preserved: bool,
    pub gain_trim_db: f64,
}

impl RoutingContract {
    pub fn from_descriptor(desc: &PluginDescriptor) -> Self {
        Self {
            input_channels: desc.bus_layout.main_input.channel_count(),
            output_channels: desc.bus_layout.main_output.channel_count(),
            preserve_latency_samples: desc.latency_samples,
            midi_thru: desc.bus_layout.midi_inputs > 0 || desc.kind == PluginKind::MidiEffect,
            sidechain_pass_through: desc.bus_layout.has_sidechain(),
            phase_invert_preserved: true,
            gain_trim_db: 0.0,
        }
    }

    pub fn validate(&self) -> PlaceholderResult<()> {
        check_finite("gain_trim_db", self.gain_trim_db)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BypassEvaluation {
    pub audio_pass_through: bool,
    pub output_silenced: bool,
    pub midi_thru: bool,
    pub wet_mix_effective: f64,
    pub gain_linear: f64,
    pub effective_latency_samples: u32,
    pub sidechain_pass_through: bool,
    pub user_bypass_preserved: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaceholderEntry {
    pub placeholder_id: String,
    pub original_descriptor: PluginDescriptor,
    pub missing_reason: MissingReason,
    pub location: SlotLocation,
    pub lifecycle: PlaceholderLifecycle,
    pub state_blob: StateBlob,
    pub parameter_snapshots: Vec<ParameterSnapshot>,
    pub automation_bindings: Vec<AutomationBinding>,
    pub bypass_mode: BypassMode,
    pub routing_contract: RoutingContract,
    pub original_user_bypassed: bool,
    pub original_user_wet_mix: f64,
    pub detected_at_tick: u64,
    pub last_probed_tick: u64,
    pub notes: String,
    pub active_replacement_id: Option<String>,
    pub backup_state_blob: Option<StateBlob>,
    pub last_rollback_token: Option<String>,
}

impl PlaceholderEntry {
    pub fn evaluate_bypass(&self) -> BypassEvaluation {
        let gain_linear = 10.0_f64.powf(self.routing_contract.gain_trim_db / 20.0);
        let passes = self.original_descriptor.kind.passes_audio_by_default();
        match self.bypass_mode {
            BypassMode::HardPassThrough | BypassMode::SoftCrossfadePassThrough => {
                BypassEvaluation {
                    audio_pass_through: passes,
                    output_silenced: !passes,
                    midi_thru: self.routing_contract.midi_thru,
                    wet_mix_effective: 0.0,
                    gain_linear,
                    effective_latency_samples: self.routing_contract.preserve_latency_samples,
                    sidechain_pass_through: self.routing_contract.sidechain_pass_through,
                    user_bypass_preserved: self.original_user_bypassed,
                }
            }
            BypassMode::MuteOutput => BypassEvaluation {
                audio_pass_through: false,
                output_silenced: true,
                midi_thru: false,
                wet_mix_effective: 0.0,
                gain_linear: 0.0,
                effective_latency_samples: self.routing_contract.preserve_latency_samples,
                sidechain_pass_through: false,
                user_bypass_preserved: self.original_user_bypassed,
            },
            BypassMode::WetDryZeroLocked => BypassEvaluation {
                audio_pass_through: passes,
                output_silenced: false,
                midi_thru: self.routing_contract.midi_thru,
                wet_mix_effective: 0.0,
                gain_linear,
                effective_latency_samples: self.routing_contract.preserve_latency_samples,
                sidechain_pass_through: self.routing_contract.sidechain_pass_through,
                user_bypass_preserved: self.original_user_bypassed,
            },
            BypassMode::InstrumentSilencePassMidi => BypassEvaluation {
                audio_pass_through: false,
                output_silenced: true,
                midi_thru: true,
                wet_mix_effective: 0.0,
                gain_linear: 0.0,
                effective_latency_samples: 0,
                sidechain_pass_through: false,
                user_bypass_preserved: self.original_user_bypassed,
            },
        }
    }

    pub fn transition_to(&mut self, next: PlaceholderLifecycle) -> PlaceholderResult<()> {
        if !self.lifecycle.can_transition_to(next) {
            return Err(PlaceholderError::InvalidLifecycleTransition {
                from: self.lifecycle.as_str().to_string(),
                to: next.as_str().to_string(),
            });
        }
        self.lifecycle = next;
        Ok(())
    }

    pub fn preserved_automation_count(&self) -> usize {
        self.automation_bindings
            .iter()
            .filter(|b| b.preserved_during_placeholder)
            .count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MappingConfidence {
    ExactOriginal,
    VersionUpgrade,
    SameVendorSuccessor,
    FormatBridge,
    FunctionalEquivalent,
    ManualOverride,
}

impl MappingConfidence {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ExactOriginal => "exact_original",
            Self::VersionUpgrade => "version_upgrade",
            Self::SameVendorSuccessor => "same_vendor_successor",
            Self::FormatBridge => "format_bridge",
            Self::FunctionalEquivalent => "functional_equivalent",
            Self::ManualOverride => "manual_override",
        }
    }

    pub fn score(self) -> u16 {
        match self {
            Self::ExactOriginal => 1000,
            Self::VersionUpgrade => 900,
            Self::FormatBridge => 820,
            Self::SameVendorSuccessor => 700,
            Self::ManualOverride => 500,
            Self::FunctionalEquivalent => 400,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateTransferMode {
    PassthroughOriginalState,
    BridgeConvertState,
    DropStateKeepParams,
    KeepBackupInSidecar,
}

impl StateTransferMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PassthroughOriginalState => "passthrough_original_state",
            Self::BridgeConvertState => "bridge_convert_state",
            Self::DropStateKeepParams => "drop_state_keep_params",
            Self::KeepBackupInSidecar => "keep_backup_in_sidecar",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamCurveKind {
    Linear,
    Logarithmic,
    Exponential,
    Stepped,
    Inverted,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamMappingRule {
    pub source_param_id: u32,
    pub target_param_id: u32,
    pub curve: ParamCurveKind,
    pub source_min: f64,
    pub source_max: f64,
    pub target_min: f64,
    pub target_max: f64,
    pub default_fallback: f64,
    pub clamp_output: bool,
    pub quantize_steps: u32,
}

impl ParamMappingRule {
    pub fn validate(&self) -> PlaceholderResult<()> {
        check_finite("source_min", self.source_min)?;
        check_finite("source_max", self.source_max)?;
        check_finite("target_min", self.target_min)?;
        check_finite("target_max", self.target_max)?;
        check_finite("default_fallback", self.default_fallback)?;
        if self.source_max <= self.source_min {
            return Err(PlaceholderError::ParamRangeInvalid(self.source_param_id));
        }
        if self.target_max < self.target_min {
            return Err(PlaceholderError::ParamRangeInvalid(self.target_param_id));
        }
        Ok(())
    }

    pub fn map_value(&self, input: f64) -> f64 {
        let span = self.source_max - self.source_min;
        if !input.is_finite() || span <= f64::EPSILON {
            return self.default_fallback;
        }
        let t = ((input - self.source_min) / span).clamp(0.0, 1.0);
        let curved = match self.curve {
            ParamCurveKind::Linear => t,
            ParamCurveKind::Inverted => 1.0 - t,
            ParamCurveKind::Logarithmic => ((1.0 + 9.0 * t).ln() / 10.0_f64.ln()).clamp(0.0, 1.0),
            ParamCurveKind::Exponential => (t * t).clamp(0.0, 1.0),
            ParamCurveKind::Stepped => {
                let s = self.quantize_steps.max(1) as f64;
                ((t * s).round() / s).clamp(0.0, 1.0)
            }
        };
        let mapped = self.target_min + curved * (self.target_max - self.target_min);
        if self.clamp_output {
            mapped.clamp(self.target_min, self.target_max)
        } else {
            mapped
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelRemapRule {
    pub source_channel: u16,
    pub target_channel: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReplacementMapping {
    pub mapping_id: String,
    pub placeholder_id: String,
    pub source_descriptor: PluginDescriptor,
    pub target_descriptor: PluginDescriptor,
    pub confidence: MappingConfidence,
    pub state_transfer_mode: StateTransferMode,
    pub param_rules: Vec<ParamMappingRule>,
    pub channel_rules: Vec<ChannelRemapRule>,
    pub preserve_bypass_flag: bool,
    pub preserve_wet_mix: bool,
    pub require_latency_recompute: bool,
    pub backup_original_state: bool,
}

impl ReplacementMapping {
    pub fn validate(&self, policy: &PlaceholderPolicy) -> PlaceholderResult<()> {
        check_id("mapping_id", &self.mapping_id)?;
        check_id("placeholder_id", &self.placeholder_id)?;
        self.source_descriptor.validate()?;
        self.target_descriptor.validate()?;
        if !self
            .source_descriptor
            .format
            .can_bridge_to(self.target_descriptor.format)
            && !matches!(
                self.confidence,
                MappingConfidence::ManualOverride | MappingConfidence::FunctionalEquivalent
            )
        {
            return Err(PlaceholderError::IncompatibleFormat(
                self.source_descriptor.format.as_str().to_string(),
                self.target_descriptor.format.as_str().to_string(),
            ));
        }
        let s_out = self.source_descriptor.bus_layout.main_output;
        let d_out = self.target_descriptor.bus_layout.main_output;
        if s_out.requires_fold_down(d_out) && !policy.allow_lossy_channel_fold {
            return Err(PlaceholderError::IncompatibleChannelLayout(
                s_out.as_str(),
                d_out.as_str(),
            ));
        }
        let mut seen = BTreeSet::new();
        for r in &self.param_rules {
            r.validate()?;
            if !seen.insert(r.source_param_id) {
                return Err(PlaceholderError::DuplicateParamMapping(r.source_param_id));
            }
        }
        if policy.require_backup_before_replace && !self.backup_original_state {
            return Err(PlaceholderError::PolicyViolation(
                "替换前必须保留原始状态备份".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MappedParamValue {
    pub source_param_id: u32,
    pub target_param_id: u32,
    pub source_value: f64,
    pub target_value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReplacementPlan {
    pub placeholder_id: String,
    pub mapping_id: String,
    pub confidence: MappingConfidence,
    pub state_transfer_mode: StateTransferMode,
    pub latency_delta_samples: i64,
    pub mapped_params: Vec<MappedParamValue>,
    pub unmapped_param_ids: Vec<u32>,
    pub preserved_automation_ids: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReplacementOutcome {
    pub placeholder_id: String,
    pub mapping_id: String,
    pub rollback_token: String,
    pub state_backup_digest: Option<StateDigest>,
    pub mapped_param_count: usize,
    pub unmapped_param_count: usize,
    pub latency_delta_samples: i64,
    pub lifecycle: PlaceholderLifecycle,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CandidateMatch {
    pub candidate: PluginDescriptor,
    pub confidence: MappingConfidence,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaceholderPolicy {
    pub allow_auto_bypass_on_load: bool,
    pub fail_on_state_digest_mismatch: bool,
    pub max_placeholders_per_project: usize,
    pub max_state_blob_bytes: usize,
    pub max_total_state_bytes: usize,
    pub preserve_automation_on_missing: bool,
    pub default_effect_bypass_mode: BypassMode,
    pub default_instrument_bypass_mode: BypassMode,
    pub allow_lossy_channel_fold: bool,
    pub require_backup_before_replace: bool,
    pub auto_match_format_bridges: bool,
    pub auto_match_newer_versions: bool,
}

impl Default for PlaceholderPolicy {
    fn default() -> Self {
        Self {
            allow_auto_bypass_on_load: true,
            fail_on_state_digest_mismatch: true,
            max_placeholders_per_project: DEFAULT_MAX_PLACEHOLDERS,
            max_state_blob_bytes: DEFAULT_MAX_BLOB_BYTES,
            max_total_state_bytes: DEFAULT_MAX_TOTAL_BYTES,
            preserve_automation_on_missing: true,
            default_effect_bypass_mode: BypassMode::HardPassThrough,
            default_instrument_bypass_mode: BypassMode::InstrumentSilencePassMidi,
            allow_lossy_channel_fold: false,
            require_backup_before_replace: true,
            auto_match_format_bridges: true,
            auto_match_newer_versions: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEvent {
    pub sequence: u64,
    pub tick: u64,
    pub placeholder_id: String,
    pub action: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectMissingSummary {
    pub total_placeholders: usize,
    pub active_count: usize,
    pub restored_count: usize,
    pub replaced_count: usize,
    pub removed_count: usize,
    pub total_preserved_bytes: usize,
    pub total_preserved_automation: usize,
    pub count_by_reason: BTreeMap<MissingReason, usize>,
    pub count_by_format: BTreeMap<PluginFormat, usize>,
    pub count_by_kind: BTreeMap<PluginKind, usize>,
    pub count_by_lifecycle: BTreeMap<PlaceholderLifecycle, usize>,
}

#[derive(Debug, Clone)]
pub struct PlaceholderRegistry {
    policy: PlaceholderPolicy,
    entries: BTreeMap<String, PlaceholderEntry>,
    occupied_slots: BTreeMap<SlotLocation, String>,
    mappings: BTreeMap<String, ReplacementMapping>,
    audit_log: Vec<AuditEvent>,
    next_audit_seq: u64,
}

impl PlaceholderRegistry {
    pub fn new(policy: PlaceholderPolicy) -> Self {
        Self {
            policy,
            entries: BTreeMap::new(),
            occupied_slots: BTreeMap::new(),
            mappings: BTreeMap::new(),
            audit_log: Vec::new(),
            next_audit_seq: 1,
        }
    }

    pub fn policy(&self) -> &PlaceholderPolicy {
        &self.policy
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, id: &str) -> Option<&PlaceholderEntry> {
        self.entries.get(id)
    }

    pub fn get_mapping(&self, id: &str) -> Option<&ReplacementMapping> {
        self.mappings.get(id)
    }

    pub fn audit_log(&self) -> &[AuditEvent] {
        &self.audit_log
    }

    pub fn total_state_bytes(&self) -> usize {
        self.entries.values().map(|e| e.state_blob.byte_len()).sum()
    }

    fn audit(&mut self, tick: u64, id: &str, action: &str, detail: String) {
        let sequence = self.next_audit_seq;
        self.next_audit_seq += 1;
        self.audit_log.push(AuditEvent {
            sequence,
            tick,
            placeholder_id: id.to_string(),
            action: action.to_string(),
            detail,
        });
    }

    pub fn register_missing(&mut self, mut entry: PlaceholderEntry) -> PlaceholderResult<()> {
        check_id("placeholder_id", &entry.placeholder_id)?;
        entry.original_descriptor.validate()?;
        entry.routing_contract.validate()?;
        check_finite("original_user_wet_mix", entry.original_user_wet_mix)?;
        if !(0.0..=1.0).contains(&entry.original_user_wet_mix) {
            return Err(PlaceholderError::NumericValueInvalid(
                "original_user_wet_mix",
            ));
        }
        if !entry
            .bypass_mode
            .is_valid_for(entry.original_descriptor.kind)
        {
            return Err(PlaceholderError::InvalidBypassMode {
                kind: entry.original_descriptor.kind.as_str().to_string(),
                mode: entry.bypass_mode.as_str().to_string(),
            });
        }
        if self.entries.contains_key(&entry.placeholder_id) {
            return Err(PlaceholderError::DuplicatePlaceholder(entry.placeholder_id));
        }
        if self.entries.len() >= self.policy.max_placeholders_per_project {
            return Err(PlaceholderError::PlaceholderLimitExceeded(
                self.policy.max_placeholders_per_project,
            ));
        }
        if self.occupied_slots.contains_key(&entry.location) {
            return Err(PlaceholderError::DuplicateSlotLocation(
                entry.location.track_id,
                entry.location.insert_stage.as_str().to_string(),
                entry.location.chain_index,
            ));
        }
        if self.policy.fail_on_state_digest_mismatch {
            entry.state_blob.verify_integrity()?;
        }
        let sz = entry.state_blob.byte_len();
        if sz > self.policy.max_state_blob_bytes {
            return Err(PlaceholderError::StateBlobTooLarge {
                actual: sz,
                limit: self.policy.max_state_blob_bytes,
            });
        }
        let projected = self.total_state_bytes().saturating_add(sz);
        if projected > self.policy.max_total_state_bytes {
            return Err(PlaceholderError::TotalStateQuotaExceeded {
                projected,
                limit: self.policy.max_total_state_bytes,
            });
        }
        for p in &entry.parameter_snapshots {
            p.validate()?;
        }
        let mut seen = BTreeSet::new();
        for b in &mut entry.automation_bindings {
            b.validate()?;
            if !seen.insert(b.binding_id.clone()) {
                return Err(PlaceholderError::AutomationConflict(b.binding_id.clone()));
            }
            if self.policy.preserve_automation_on_missing {
                b.preserved_during_placeholder = true;
            }
        }
        let id = entry.placeholder_id.clone();
        let tick = entry.detected_at_tick;
        let detail = format!("{} ({sz} 字节)", entry.original_descriptor.name);
        self.occupied_slots
            .insert(entry.location.clone(), id.clone());
        self.entries.insert(id.clone(), entry);
        self.audit(tick, &id, "register_missing", detail);
        Ok(())
    }

    pub fn transition_lifecycle(
        &mut self,
        placeholder_id: &str,
        next: PlaceholderLifecycle,
        tick: u64,
    ) -> PlaceholderResult<()> {
        let entry = self
            .entries
            .get_mut(placeholder_id)
            .ok_or_else(|| PlaceholderError::PlaceholderNotFound(placeholder_id.to_string()))?;
        let from = entry.lifecycle;
        entry.transition_to(next)?;
        entry.last_probed_tick = tick;
        if next.is_terminal() {
            let loc = entry.location.clone();
            self.occupied_slots.remove(&loc);
        }
        self.audit(
            tick,
            placeholder_id,
            "transition_lifecycle",
            format!("{} -> {}", from.as_str(), next.as_str()),
        );
        Ok(())
    }

    pub fn verify_all_states(&self) -> PlaceholderResult<()> {
        for e in self.entries.values() {
            e.state_blob.verify_integrity()?;
            if let Some(b) = &e.backup_state_blob {
                b.verify_integrity()?;
            }
        }
        Ok(())
    }

    pub fn find_candidates(
        &self,
        placeholder_id: &str,
        catalog: &[PluginDescriptor],
    ) -> PlaceholderResult<Vec<CandidateMatch>> {
        let entry = self
            .entries
            .get(placeholder_id)
            .ok_or_else(|| PlaceholderError::PlaceholderNotFound(placeholder_id.to_string()))?;
        let src = &entry.original_descriptor;
        let sig = src.normalized_signature();
        let mut out = Vec::new();
        for c in catalog {
            if c.validate().is_err() || c.kind != src.kind {
                continue;
            }
            if src
                .bus_layout
                .main_output
                .requires_fold_down(c.bus_layout.main_output)
                && !self.policy.allow_lossy_channel_fold
            {
                continue;
            }
            if c.plugin_id == src.plugin_id && c.format == src.format && c.version == src.version {
                out.push(CandidateMatch {
                    candidate: c.clone(),
                    confidence: MappingConfidence::ExactOriginal,
                    reason: "标识、格式与版本完全一致".to_string(),
                });
            } else if self.policy.auto_match_newer_versions
                && c.plugin_id == src.plugin_id
                && c.format == src.format
                && c.version.is_backward_compatible_with(src.version)
            {
                out.push(CandidateMatch {
                    candidate: c.clone(),
                    confidence: MappingConfidence::VersionUpgrade,
                    reason: format!("向后兼容升级：{} -> {}", src.version, c.version),
                });
            } else if self.policy.auto_match_format_bridges
                && c.normalized_signature() == sig
                && src.format.can_bridge_to(c.format)
            {
                out.push(CandidateMatch {
                    candidate: c.clone(),
                    confidence: MappingConfidence::FormatBridge,
                    reason: format!(
                        "跨格式桥接：{} -> {}",
                        src.format.as_str(),
                        c.format.as_str()
                    ),
                });
            } else if c.vendor.eq_ignore_ascii_case(&src.vendor)
                && c.bus_layout.main_output == src.bus_layout.main_output
            {
                out.push(CandidateMatch {
                    candidate: c.clone(),
                    confidence: MappingConfidence::SameVendorSuccessor,
                    reason: "同厂商同声道布局候选".to_string(),
                });
            }
        }
        out.sort_by(|a, b| {
            b.confidence
                .score()
                .cmp(&a.confidence.score())
                .then_with(|| a.candidate.plugin_id.cmp(&b.candidate.plugin_id))
        });
        Ok(out)
    }

    pub fn plan_replacement(&self, m: &ReplacementMapping) -> PlaceholderResult<ReplacementPlan> {
        m.validate(&self.policy)?;
        let entry = self
            .entries
            .get(&m.placeholder_id)
            .ok_or_else(|| PlaceholderError::PlaceholderNotFound(m.placeholder_id.clone()))?;
        if entry.original_descriptor.plugin_id != m.source_descriptor.plugin_id {
            return Err(PlaceholderError::ReplacementDescriptorMismatch {
                expected: entry.original_descriptor.plugin_id.clone(),
                actual: m.source_descriptor.plugin_id.clone(),
            });
        }
        let rule_map: BTreeMap<u32, &ParamMappingRule> = m
            .param_rules
            .iter()
            .map(|r| (r.source_param_id, r))
            .collect();
        let mut mapped_params = Vec::new();
        let mut unmapped_param_ids = Vec::new();
        for s in &entry.parameter_snapshots {
            if let Some(r) = rule_map.get(&s.param_id) {
                mapped_params.push(MappedParamValue {
                    source_param_id: s.param_id,
                    target_param_id: r.target_param_id,
                    source_value: s.normalized_value,
                    target_value: r.map_value(s.normalized_value),
                });
            } else {
                unmapped_param_ids.push(s.param_id);
            }
        }
        let preserved_automation_ids: Vec<String> = entry
            .automation_bindings
            .iter()
            .filter(|b| b.preserved_during_placeholder)
            .map(|b| b.binding_id.clone())
            .collect();
        let mut warnings = Vec::new();
        if !unmapped_param_ids.is_empty() {
            warnings.push(format!("存在 {} 个未映射参数", unmapped_param_ids.len()));
        }
        let latency_delta_samples = i64::from(m.target_descriptor.latency_samples)
            - i64::from(entry.original_descriptor.latency_samples);
        Ok(ReplacementPlan {
            placeholder_id: m.placeholder_id.clone(),
            mapping_id: m.mapping_id.clone(),
            confidence: m.confidence,
            state_transfer_mode: m.state_transfer_mode,
            latency_delta_samples,
            mapped_params,
            unmapped_param_ids,
            preserved_automation_ids,
            warnings,
        })
    }

    pub fn commit_replacement(
        &mut self,
        m: ReplacementMapping,
        tick: u64,
    ) -> PlaceholderResult<ReplacementOutcome> {
        if self.mappings.contains_key(&m.mapping_id) {
            return Err(PlaceholderError::DuplicateMappingId(m.mapping_id));
        }
        let plan = self.plan_replacement(&m)?;
        let seed = format!("{}:{}:{tick}", m.placeholder_id, m.mapping_id);
        let rollback_token = format!("rb_{:016x}", fnv1a_hash(seed.as_bytes()));
        let backup_digest = {
            let e = self
                .entries
                .get_mut(&m.placeholder_id)
                .ok_or_else(|| PlaceholderError::PlaceholderNotFound(m.placeholder_id.clone()))?;
            if matches!(
                e.lifecycle,
                PlaceholderLifecycle::ActivePlaceholder | PlaceholderLifecycle::CandidateMatched
            ) {
                e.transition_to(PlaceholderLifecycle::ReplacementStaged)?;
            }
            e.transition_to(PlaceholderLifecycle::ReplacedByMapping)?;
            let d = if m.backup_original_state {
                let copy = e.state_blob.clone();
                let dig = copy.digest;
                e.backup_state_blob = Some(copy);
                Some(dig)
            } else {
                None
            };
            e.active_replacement_id = Some(m.mapping_id.clone());
            e.last_rollback_token = Some(rollback_token.clone());
            e.last_probed_tick = tick;
            d
        };
        let pid = m.placeholder_id.clone();
        let mid = m.mapping_id.clone();
        self.mappings.insert(mid.clone(), m);
        self.audit(
            tick,
            &pid,
            "commit_replacement",
            format!("{mid} ({rollback_token})"),
        );
        Ok(ReplacementOutcome {
            placeholder_id: pid,
            mapping_id: mid,
            rollback_token,
            state_backup_digest: backup_digest,
            mapped_param_count: plan.mapped_params.len(),
            unmapped_param_count: plan.unmapped_param_ids.len(),
            latency_delta_samples: plan.latency_delta_samples,
            lifecycle: PlaceholderLifecycle::ReplacedByMapping,
        })
    }

    pub fn rollback_replacement(
        &mut self,
        placeholder_id: &str,
        token: &str,
        tick: u64,
    ) -> PlaceholderResult<()> {
        let e = self
            .entries
            .get_mut(placeholder_id)
            .ok_or_else(|| PlaceholderError::PlaceholderNotFound(placeholder_id.to_string()))?;
        let exp = e
            .last_rollback_token
            .as_deref()
            .ok_or_else(|| PlaceholderError::BackupNotAvailable(placeholder_id.to_string()))?;
        if exp != token {
            return Err(PlaceholderError::RollbackTokenMismatch {
                expected: exp.to_string(),
                actual: token.to_string(),
            });
        }
        let backup = e
            .backup_state_blob
            .take()
            .ok_or_else(|| PlaceholderError::BackupNotAvailable(placeholder_id.to_string()))?;
        backup.verify_integrity()?;
        e.state_blob = backup;
        e.active_replacement_id = None;
        e.last_rollback_token = None;
        e.transition_to(PlaceholderLifecycle::ActivePlaceholder)?;
        e.last_probed_tick = tick;
        self.audit(
            tick,
            placeholder_id,
            "rollback_replacement",
            token.to_string(),
        );
        Ok(())
    }

    pub fn restore_original(
        &mut self,
        placeholder_id: &str,
        found: &PluginDescriptor,
        tick: u64,
    ) -> PlaceholderResult<StateBlob> {
        found.validate()?;
        let e = self
            .entries
            .get_mut(placeholder_id)
            .ok_or_else(|| PlaceholderError::PlaceholderNotFound(placeholder_id.to_string()))?;
        if e.original_descriptor.plugin_id != found.plugin_id
            || e.original_descriptor.format != found.format
        {
            return Err(PlaceholderError::RestoreRequiresOriginal(
                placeholder_id.to_string(),
            ));
        }
        e.state_blob.verify_integrity()?;
        e.transition_to(PlaceholderLifecycle::RestoredOriginal)?;
        e.last_probed_tick = tick;
        let blob = e.state_blob.clone();
        self.audit(
            tick,
            placeholder_id,
            "restore_original",
            format!("{} ({:#018x})", found.name, blob.digest.fnv64),
        );
        Ok(blob)
    }

    pub fn summary(&self) -> ProjectMissingSummary {
        let mut s = ProjectMissingSummary {
            total_placeholders: self.entries.len(),
            active_count: 0,
            restored_count: 0,
            replaced_count: 0,
            removed_count: 0,
            total_preserved_bytes: 0,
            total_preserved_automation: 0,
            count_by_reason: BTreeMap::new(),
            count_by_format: BTreeMap::new(),
            count_by_kind: BTreeMap::new(),
            count_by_lifecycle: BTreeMap::new(),
        };
        for e in self.entries.values() {
            s.total_preserved_bytes += e.state_blob.byte_len();
            s.total_preserved_automation += e.preserved_automation_count();
            *s.count_by_reason.entry(e.missing_reason).or_insert(0) += 1;
            *s.count_by_format
                .entry(e.original_descriptor.format)
                .or_insert(0) += 1;
            *s.count_by_kind
                .entry(e.original_descriptor.kind)
                .or_insert(0) += 1;
            *s.count_by_lifecycle.entry(e.lifecycle).or_insert(0) += 1;
            match e.lifecycle {
                PlaceholderLifecycle::RestoredOriginal => s.restored_count += 1,
                PlaceholderLifecycle::ReplacedByMapping => s.replaced_count += 1,
                PlaceholderLifecycle::PermanentlyRemoved => s.removed_count += 1,
                _ => s.active_count += 1,
            }
        }
        s
    }

    pub fn export_snapshot(&self) -> String {
        let mut lines = vec![SNAPSHOT_HEADER.to_string()];
        for e in self.entries.values() {
            let d = &e.original_descriptor;
            let row = format!(
                "ENTRY|id={}|pid={}|v={}|n={}|fmt={}|k={}|ver={}|ic={}|oc={}|sc={}|ax={}|mi={}|mo={}|pc={}|lat={}|sb={}|ss={}|path={}|r={}|trk={}|stg={}|idx={}|lf={}|bm={}|ub={}|wb={}|gb={}|dt={}|pt={}|en={}|sv={}|hx={}|fnv={}|xor={}|nt={}",
                esc(&e.placeholder_id),
                esc(&d.plugin_id),
                esc(&d.vendor),
                esc(&d.name),
                d.format.as_str(),
                d.kind.as_str(),
                d.version,
                d.bus_layout.main_input.channel_count(),
                d.bus_layout.main_output.channel_count(),
                d.bus_layout.sidechain_inputs,
                d.bus_layout.aux_outputs,
                d.bus_layout.midi_inputs,
                d.bus_layout.midi_outputs,
                d.param_count,
                d.latency_samples,
                u8::from(d.supports_bypass),
                u8::from(d.supports_state_chunk),
                esc(&d.original_path_hint),
                e.missing_reason.as_str(),
                esc(&e.location.track_id),
                e.location.insert_stage.as_str(),
                e.location.chain_index,
                e.lifecycle.as_str(),
                e.bypass_mode.as_str(),
                u8::from(e.original_user_bypassed),
                e.original_user_wet_mix.to_bits(),
                e.routing_contract.gain_trim_db.to_bits(),
                e.detected_at_tick,
                e.last_probed_tick,
                e.state_blob.encoding.as_str(),
                e.state_blob.schema_version,
                hex_encode(&e.state_blob.bytes),
                e.state_blob.digest.fnv64,
                e.state_blob.digest.block_xor,
                esc(&e.notes),
            );
            lines.push(row);
            for p in &e.parameter_snapshots {
                lines.push(format!(
                    "PARAM|id={}|pid={}|n={}|u={}|vb={}|dp={}|a={}|b={}",
                    esc(&e.placeholder_id),
                    p.param_id,
                    esc(&p.name),
                    esc(&p.unit),
                    p.normalized_value.to_bits(),
                    esc(&p.display_text),
                    u8::from(p.is_automatable),
                    u8::from(p.is_bypass_param),
                ));
            }
            for a in &e.automation_bindings {
                lines.push(format!(
                    "AUTO|id={}|bid={}|pid={}|ln={}|pts={}|pr={}",
                    esc(&e.placeholder_id),
                    esc(&a.binding_id),
                    a.param_id,
                    esc(&a.lane_id),
                    a.point_count,
                    u8::from(a.preserved_during_placeholder),
                ));
            }
        }
        lines.join("\n")
    }

    pub fn import_snapshot(policy: PlaceholderPolicy, text: &str) -> PlaceholderResult<Self> {
        let mut lines = text.lines();
        let hdr = lines.next().unwrap_or("");
        if hdr != SNAPSHOT_HEADER {
            return Err(PlaceholderError::SnapshotHeaderInvalid(hdr.to_string()));
        }
        let mut reg = Self::new(policy);
        let mut pending: Vec<PlaceholderEntry> = Vec::new();
        let mut by_id: BTreeMap<String, usize> = BTreeMap::new();
        for (i, raw) in lines.enumerate() {
            let ln = i + 2;
            if raw.trim().is_empty() {
                continue;
            }
            let parts: Vec<&str> = raw.split('|').collect();
            let mut kv = BTreeMap::new();
            for item in &parts[1..] {
                let (k, v) = item.split_once('=').ok_or_else(|| {
                    PlaceholderError::SnapshotLineMalformed {
                        line: ln,
                        detail: format!("缺少分隔符：{item}"),
                    }
                })?;
                kv.insert(k, v);
            }
            match parts[0] {
                "ENTRY" => {
                    let id = unesc(req_kv(&kv, "id", ln)?, ln)?;
                    let ver = PluginVersion::parse(req_kv(&kv, "ver", ln)?)?;
                    let hex = req_kv(&kv, "hx", ln)?;
                    let bytes =
                        hex_decode(hex).ok_or_else(|| PlaceholderError::SnapshotLineMalformed {
                            line: ln,
                            detail: "十六进制状态非法".to_string(),
                        })?;
                    let mut blob = StateBlob::new(
                        StateEncoding::parse(req_kv(&kv, "en", ln)?)?,
                        parse_num(req_kv(&kv, "sv", ln)?, ln)?,
                        ver,
                        bytes,
                    );
                    blob.digest.fnv64 = parse_num(req_kv(&kv, "fnv", ln)?, ln)?;
                    blob.digest.block_xor = parse_num(req_kv(&kv, "xor", ln)?, ln)?;
                    if reg.policy.fail_on_state_digest_mismatch {
                        blob.verify_integrity()?;
                    }
                    let desc = PluginDescriptor {
                        plugin_id: unesc(req_kv(&kv, "pid", ln)?, ln)?,
                        vendor: unesc(req_kv(&kv, "v", ln)?, ln)?,
                        name: unesc(req_kv(&kv, "n", ln)?, ln)?,
                        format: PluginFormat::parse(req_kv(&kv, "fmt", ln)?)?,
                        kind: PluginKind::parse(req_kv(&kv, "k", ln)?)?,
                        version: ver,
                        bus_layout: BusLayoutSpec {
                            main_input: ChannelLayout::from_count(parse_num(
                                req_kv(&kv, "ic", ln)?,
                                ln,
                            )?),
                            main_output: ChannelLayout::from_count(parse_num(
                                req_kv(&kv, "oc", ln)?,
                                ln,
                            )?),
                            sidechain_inputs: parse_num(req_kv(&kv, "sc", ln)?, ln)?,
                            aux_outputs: parse_num(req_kv(&kv, "ax", ln)?, ln)?,
                            midi_inputs: parse_num(req_kv(&kv, "mi", ln)?, ln)?,
                            midi_outputs: parse_num(req_kv(&kv, "mo", ln)?, ln)?,
                        },
                        param_count: parse_num(req_kv(&kv, "pc", ln)?, ln)?,
                        latency_samples: parse_num(req_kv(&kv, "lat", ln)?, ln)?,
                        supports_bypass: req_kv(&kv, "sb", ln)? == "1",
                        supports_state_chunk: req_kv(&kv, "ss", ln)? == "1",
                        original_path_hint: unesc(req_kv(&kv, "path", ln)?, ln)?,
                    };
                    let mut routing = RoutingContract::from_descriptor(&desc);
                    routing.gain_trim_db = f64::from_bits(parse_num(req_kv(&kv, "gb", ln)?, ln)?);
                    let loc = SlotLocation::new(
                        &unesc(req_kv(&kv, "trk", ln)?, ln)?,
                        InsertStage::parse(req_kv(&kv, "stg", ln)?)?,
                        parse_num(req_kv(&kv, "idx", ln)?, ln)?,
                    )?;
                    let idx = pending.len();
                    by_id.insert(id.clone(), idx);
                    pending.push(PlaceholderEntry {
                        placeholder_id: id,
                        original_descriptor: desc,
                        missing_reason: MissingReason::parse(req_kv(&kv, "r", ln)?)?,
                        location: loc,
                        lifecycle: PlaceholderLifecycle::parse(req_kv(&kv, "lf", ln)?)?,
                        state_blob: blob,
                        parameter_snapshots: Vec::new(),
                        automation_bindings: Vec::new(),
                        bypass_mode: BypassMode::parse(req_kv(&kv, "bm", ln)?)?,
                        routing_contract: routing,
                        original_user_bypassed: req_kv(&kv, "ub", ln)? == "1",
                        original_user_wet_mix: f64::from_bits(parse_num(
                            req_kv(&kv, "wb", ln)?,
                            ln,
                        )?),
                        detected_at_tick: parse_num(req_kv(&kv, "dt", ln)?, ln)?,
                        last_probed_tick: parse_num(req_kv(&kv, "pt", ln)?, ln)?,
                        notes: unesc(req_kv(&kv, "nt", ln)?, ln)?,
                        active_replacement_id: None,
                        backup_state_blob: None,
                        last_rollback_token: None,
                    });
                }
                "PARAM" => {
                    let id = unesc(req_kv(&kv, "id", ln)?, ln)?;
                    let idx = *by_id
                        .get(&id)
                        .ok_or_else(|| PlaceholderError::PlaceholderNotFound(id))?;
                    pending[idx].parameter_snapshots.push(ParameterSnapshot {
                        param_id: parse_num(req_kv(&kv, "pid", ln)?, ln)?,
                        name: unesc(req_kv(&kv, "n", ln)?, ln)?,
                        unit: unesc(req_kv(&kv, "u", ln)?, ln)?,
                        normalized_value: f64::from_bits(parse_num(req_kv(&kv, "vb", ln)?, ln)?),
                        display_text: unesc(req_kv(&kv, "dp", ln)?, ln)?,
                        is_automatable: req_kv(&kv, "a", ln)? == "1",
                        is_bypass_param: req_kv(&kv, "b", ln)? == "1",
                    });
                }
                "AUTO" => {
                    let id = unesc(req_kv(&kv, "id", ln)?, ln)?;
                    let idx = *by_id
                        .get(&id)
                        .ok_or_else(|| PlaceholderError::PlaceholderNotFound(id))?;
                    pending[idx].automation_bindings.push(AutomationBinding {
                        binding_id: unesc(req_kv(&kv, "bid", ln)?, ln)?,
                        param_id: parse_num(req_kv(&kv, "pid", ln)?, ln)?,
                        lane_id: unesc(req_kv(&kv, "ln", ln)?, ln)?,
                        point_count: parse_num(req_kv(&kv, "pts", ln)?, ln)?,
                        preserved_during_placeholder: req_kv(&kv, "pr", ln)? == "1",
                    });
                }
                other => {
                    return Err(PlaceholderError::SnapshotLineMalformed {
                        line: ln,
                        detail: format!("未知标签：{other}"),
                    });
                }
            }
        }
        for e in pending {
            reg.register_missing(e)?;
        }
        Ok(reg)
    }
}

fn req_kv<'a>(
    map: &BTreeMap<&'a str, &'a str>,
    key: &str,
    line: usize,
) -> PlaceholderResult<&'a str> {
    map.get(key)
        .copied()
        .ok_or_else(|| PlaceholderError::SnapshotLineMalformed {
            line,
            detail: format!("缺少字段：{key}"),
        })
}

fn parse_num<T: std::str::FromStr>(raw: &str, line: usize) -> PlaceholderResult<T> {
    raw.parse::<T>()
        .map_err(|_| PlaceholderError::SnapshotLineMalformed {
            line,
            detail: format!("无法解析数值：{raw}"),
        })
}
