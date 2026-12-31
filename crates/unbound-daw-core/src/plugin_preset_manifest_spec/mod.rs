use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub const PRESET_MANIFEST_SCHEMA_VERSION: u32 = 1;
pub const EXTRA_KEY_PRESET_MANIFEST: &str = "daw_plugin_preset_manifest_v1";
pub const MAX_PRESET_ENTRIES: usize = 512;
pub const MAX_PRESET_PARAMS: usize = 128;
pub const MAX_MATRIX_RULES: usize = 64;
pub const MAX_ID_BYTES: usize = 96;
pub const MAX_TITLE_BYTES: usize = 128;
pub const MAX_TAG_COUNT: usize = 16;
pub const MIN_SUPPORTED_SAMPLE_RATE_HZ: u32 = 22_050;
pub const MAX_SUPPORTED_SAMPLE_RATE_HZ: u32 = 192_000;
pub const MAX_ALLOWED_BLOCK_FRAMES: u32 = 4_096;
pub const MAX_NORMALIZED_MILLIS: u16 = 1_000;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;
const CANONICAL_HEADER: &str = "UBDAW_PRESET_MANIFEST_V1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PresetCategory {
    ChannelStrip,
    Equalizer,
    Dynamics,
    Reverb,
    Delay,
    Modulation,
    Saturation,
    Synthesizer,
    Sampler,
    Mastering,
    Utility,
}

impl PresetCategory {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::ChannelStrip => "channel_strip",
            Self::Equalizer => "equalizer",
            Self::Dynamics => "dynamics",
            Self::Reverb => "reverb",
            Self::Delay => "delay",
            Self::Modulation => "modulation",
            Self::Saturation => "saturation",
            Self::Synthesizer => "synthesizer",
            Self::Sampler => "sampler",
            Self::Mastering => "mastering",
            Self::Utility => "utility",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "channel_strip" => Some(Self::ChannelStrip),
            "equalizer" => Some(Self::Equalizer),
            "dynamics" => Some(Self::Dynamics),
            "reverb" => Some(Self::Reverb),
            "delay" => Some(Self::Delay),
            "modulation" => Some(Self::Modulation),
            "saturation" => Some(Self::Saturation),
            "synthesizer" => Some(Self::Synthesizer),
            "sampler" => Some(Self::Sampler),
            "mastering" => Some(Self::Mastering),
            "utility" => Some(Self::Utility),
            _ => None,
        }
    }

    pub fn as_zh_label(self) -> &'static str {
        match self {
            Self::ChannelStrip => "通道条",
            Self::Equalizer => "均衡器",
            Self::Dynamics => "动态处理",
            Self::Reverb => "混响",
            Self::Delay => "延迟",
            Self::Modulation => "调制",
            Self::Saturation => "饱和染色",
            Self::Synthesizer => "合成器",
            Self::Sampler => "采样器",
            Self::Mastering => "母带",
            Self::Utility => "工具",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AbiVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl AbiVersion {
    pub const fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub fn is_compatible_with(self, required: Self) -> bool {
        if self.major != required.major {
            return false;
        }
        if self.minor != required.minor {
            return self.minor > required.minor;
        }
        self.patch >= required.patch
    }

    pub fn format_dotted(self) -> String {
        format!("{}.{}.{}", self.major, self.minor, self.patch)
    }

    pub fn parse_dotted(text: &str) -> Option<Self> {
        let mut parts = text.split('.');
        let major = parts.next()?.parse::<u16>().ok()?;
        let minor = parts.next()?.parse::<u16>().ok()?;
        let patch = parts.next()?.parse::<u16>().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self::new(major, minor, patch))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    MidSide,
    Surround51,
    Surround71,
    Atmos714,
}

impl ChannelLayout {
    pub fn channel_count(self) -> u8 {
        match self {
            Self::Mono => 1,
            Self::Stereo | Self::MidSide => 2,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Atmos714 => 12,
        }
    }

    pub fn as_code(self) -> &'static str {
        match self {
            Self::Mono => "mono",
            Self::Stereo => "stereo",
            Self::MidSide => "mid_side",
            Self::Surround51 => "surround_5_1",
            Self::Surround71 => "surround_7_1",
            Self::Atmos714 => "atmos_7_1_4",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "mono" => Some(Self::Mono),
            "stereo" => Some(Self::Stereo),
            "mid_side" => Some(Self::MidSide),
            "surround_5_1" => Some(Self::Surround51),
            "surround_7_1" => Some(Self::Surround71),
            "atmos_7_1_4" => Some(Self::Atmos714),
            _ => None,
        }
    }

    pub fn as_zh_label(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::MidSide => "中侧声道",
            Self::Surround51 => "环绕声五点一",
            Self::Surround71 => "环绕声七点一",
            Self::Atmos714 => "全景声七点一点四",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HostPlatform {
    Windows,
    MacOs,
    Linux,
}

impl HostPlatform {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::MacOs => "macos",
            Self::Linux => "linux",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "windows" => Some(Self::Windows),
            "macos" => Some(Self::MacOs),
            "linux" => Some(Self::Linux),
            _ => None,
        }
    }

    pub fn as_zh_label(self) -> &'static str {
        match self {
            Self::Windows => "视窗系统",
            Self::MacOs => "苹果桌面系统",
            Self::Linux => "开源桌面系统",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompatibilityStatus {
    Compatible,
    MinorUpgradeRequired,
    AbiIncompatible,
    HostVersionTooOld,
    SampleRateUnsupported,
    ChannelLayoutUnsupported,
    PlatformUnsupported,
    BlockFramesExceeded,
    MissingRule,
}

impl CompatibilityStatus {
    pub fn is_loadable(self) -> bool {
        matches!(self, Self::Compatible | Self::MinorUpgradeRequired)
    }

    pub fn as_zh_label(self) -> &'static str {
        match self {
            Self::Compatible => "完全兼容",
            Self::MinorUpgradeRequired => "建议升级次版本",
            Self::AbiIncompatible => "接口主版本不兼容",
            Self::HostVersionTooOld => "宿主版本过低",
            Self::SampleRateUnsupported => "采样率不受支持",
            Self::ChannelLayoutUnsupported => "声道布局不受支持",
            Self::PlatformUnsupported => "运行平台不受支持",
            Self::BlockFramesExceeded => "缓冲帧数超出上限",
            Self::MissingRule => "缺少兼容矩阵规则",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresetParamValue {
    pub param_id: u32,
    pub normalized_millis: u16,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetEntry {
    pub preset_id: String,
    pub display_name_zh: String,
    pub author: String,
    pub category: PresetCategory,
    pub target_extension_id: String,
    pub min_extension_abi: AbiVersion,
    pub params: BTreeMap<u32, PresetParamValue>,
    pub tags: BTreeSet<String>,
    pub requires_offline_render: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompatMatrixRule {
    pub rule_id: String,
    pub extension_id: String,
    pub min_host_major: u16,
    pub min_host_minor: u16,
    pub supported_abi_major: u16,
    pub min_abi_minor: u16,
    pub supported_sample_rates_hz: BTreeSet<u32>,
    pub supported_layouts: BTreeSet<ChannelLayout>,
    pub supported_platforms: BTreeSet<HostPlatform>,
    pub max_block_frames: u32,
    pub deterministic_verified: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostEnvironment {
    pub host_major: u16,
    pub host_minor: u16,
    pub extension_abi: AbiVersion,
    pub sample_rate_hz: u32,
    pub channel_layout: ChannelLayout,
    pub platform: HostPlatform,
    pub block_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetPackManifest {
    pub schema_version: u32,
    pub pack_id: String,
    pub pack_title_zh: String,
    pub publisher: String,
    pub pack_semver: AbiVersion,
    pub created_at_unix_s: u64,
    pub presets: BTreeMap<String, PresetEntry>,
    pub compat_matrix: BTreeMap<String, CompatMatrixRule>,
    pub extra_metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompatAuditReport {
    pub pack_id: String,
    pub total_presets: usize,
    pub compatible_count: usize,
    pub incompatible_count: usize,
    pub per_preset: BTreeMap<String, CompatibilityStatus>,
    pub blocking_reasons: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetManifestDiff {
    pub added_presets: BTreeSet<String>,
    pub removed_presets: BTreeSet<String>,
    pub modified_presets: BTreeSet<String>,
    pub added_rules: BTreeSet<String>,
    pub removed_rules: BTreeSet<String>,
    pub modified_rules: BTreeSet<String>,
}

impl PresetManifestDiff {
    pub fn is_empty(&self) -> bool {
        self.added_presets.is_empty()
            && self.removed_presets.is_empty()
            && self.modified_presets.is_empty()
            && self.added_rules.is_empty()
            && self.removed_rules.is_empty()
            && self.modified_rules.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresetManifestError {
    UnsupportedSchema {
        found: u32,
    },
    InvalidIdentifier {
        field: &'static str,
        value: String,
    },
    EmptyTextField {
        field: &'static str,
    },
    FieldTooLong {
        field: &'static str,
        len: usize,
        limit: usize,
    },
    TooManyPresets {
        count: usize,
        limit: usize,
    },
    TooManyParams {
        preset_id: String,
        count: usize,
        limit: usize,
    },
    TooManyTags {
        preset_id: String,
        count: usize,
        limit: usize,
    },
    TooManyMatrixRules {
        count: usize,
        limit: usize,
    },
    ParamIdMismatch {
        preset_id: String,
        map_key: u32,
        inner_id: u32,
    },
    PresetKeyMismatch {
        map_key: String,
        inner_id: String,
    },
    RuleKeyMismatch {
        map_key: String,
        inner_id: String,
    },
    ParamValueOutOfRange {
        preset_id: String,
        param_id: u32,
        value: u16,
    },
    InvalidSampleRate {
        rule_id: String,
        rate_hz: u32,
    },
    EmptyCompatibilitySet {
        rule_id: String,
        field: &'static str,
    },
    InvalidBlockFrames {
        rule_id: String,
        frames: u32,
    },
    MissingMatrixRule {
        preset_id: String,
        extension_id: String,
    },
    CanonicalParseError {
        line: usize,
        detail: String,
    },
}

impl fmt::Display for PresetManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchema { found } => {
                write!(f, "预设清单结构版本不受支持：{found}")
            }
            Self::InvalidIdentifier { field, value } => {
                write!(f, "字段“{field}”的标识符非法：{value}")
            }
            Self::EmptyTextField { field } => {
                write!(f, "字段“{field}”不能为空")
            }
            Self::FieldTooLong { field, len, limit } => {
                write!(f, "字段“{field}”长度超出上限：{len} > {limit}")
            }
            Self::TooManyPresets { count, limit } => {
                write!(f, "预设条目数量超出上限：{count} > {limit}")
            }
            Self::TooManyParams {
                preset_id,
                count,
                limit,
            } => {
                write!(f, "预设“{preset_id}”参数数量超出上限：{count} > {limit}")
            }
            Self::TooManyTags {
                preset_id,
                count,
                limit,
            } => {
                write!(f, "预设“{preset_id}”标签数量超出上限：{count} > {limit}")
            }
            Self::TooManyMatrixRules { count, limit } => {
                write!(f, "兼容矩阵规则数量超出上限：{count} > {limit}")
            }
            Self::ParamIdMismatch {
                preset_id,
                map_key,
                inner_id,
            } => {
                write!(
                    f,
                    "预设“{preset_id}”参数键值不一致：{map_key} != {inner_id}"
                )
            }
            Self::PresetKeyMismatch { map_key, inner_id } => {
                write!(f, "预设索引键与内部标识不一致：{map_key} != {inner_id}")
            }
            Self::RuleKeyMismatch { map_key, inner_id } => {
                write!(f, "规则索引键与内部标识不一致：{map_key} != {inner_id}")
            }
            Self::ParamValueOutOfRange {
                preset_id,
                param_id,
                value,
            } => {
                write!(f, "预设“{preset_id}”参数 {param_id} 归一化值越界：{value}")
            }
            Self::InvalidSampleRate { rule_id, rate_hz } => {
                write!(f, "兼容规则“{rule_id}”采样率超出允许范围：{rate_hz}")
            }
            Self::EmptyCompatibilitySet { rule_id, field } => {
                write!(f, "兼容规则“{rule_id}”的“{field}”集合不能为空")
            }
            Self::InvalidBlockFrames { rule_id, frames } => {
                write!(f, "兼容规则“{rule_id}”缓冲帧数非法：{frames}")
            }
            Self::MissingMatrixRule {
                preset_id,
                extension_id,
            } => {
                write!(
                    f,
                    "预设“{preset_id}”缺少扩展“{extension_id}”对应的兼容矩阵规则"
                )
            }
            Self::CanonicalParseError { line, detail } => {
                write!(f, "清单文本第 {line} 行解析失败：{detail}")
            }
        }
    }
}

impl Error for PresetManifestError {}

fn is_valid_identifier(value: &str) -> bool {
    if value.is_empty() || value.len() > MAX_ID_BYTES {
        return false;
    }
    if value.starts_with('.') || value.ends_with('.') || value.contains("..") {
        return false;
    }
    value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

fn check_identifier(field: &'static str, value: &str) -> Result<(), PresetManifestError> {
    if !is_valid_identifier(value) {
        return Err(PresetManifestError::InvalidIdentifier {
            field,
            value: value.to_string(),
        });
    }
    Ok(())
}

fn check_text_field(
    field: &'static str,
    value: &str,
    limit: usize,
) -> Result<(), PresetManifestError> {
    if value.trim().is_empty() {
        return Err(PresetManifestError::EmptyTextField { field });
    }
    if value.len() > limit {
        return Err(PresetManifestError::FieldTooLong {
            field,
            len: value.len(),
            limit,
        });
    }
    Ok(())
}

pub fn validate_manifest(manifest: &PresetPackManifest) -> Result<(), PresetManifestError> {
    if manifest.schema_version != PRESET_MANIFEST_SCHEMA_VERSION {
        return Err(PresetManifestError::UnsupportedSchema {
            found: manifest.schema_version,
        });
    }
    check_identifier("预设包标识", &manifest.pack_id)?;
    check_text_field("预设包标题", &manifest.pack_title_zh, MAX_TITLE_BYTES)?;
    check_text_field("发布者", &manifest.publisher, MAX_TITLE_BYTES)?;

    if manifest.presets.len() > MAX_PRESET_ENTRIES {
        return Err(PresetManifestError::TooManyPresets {
            count: manifest.presets.len(),
            limit: MAX_PRESET_ENTRIES,
        });
    }
    if manifest.compat_matrix.len() > MAX_MATRIX_RULES {
        return Err(PresetManifestError::TooManyMatrixRules {
            count: manifest.compat_matrix.len(),
            limit: MAX_MATRIX_RULES,
        });
    }

    let mut covered_extensions = BTreeSet::new();
    for (map_key, rule) in &manifest.compat_matrix {
        if map_key != &rule.rule_id {
            return Err(PresetManifestError::RuleKeyMismatch {
                map_key: map_key.clone(),
                inner_id: rule.rule_id.clone(),
            });
        }
        check_identifier("规则标识", &rule.rule_id)?;
        check_identifier("扩展标识", &rule.extension_id)?;
        if rule.supported_sample_rates_hz.is_empty() {
            return Err(PresetManifestError::EmptyCompatibilitySet {
                rule_id: rule.rule_id.clone(),
                field: "采样率",
            });
        }
        for &rate_hz in &rule.supported_sample_rates_hz {
            if !(MIN_SUPPORTED_SAMPLE_RATE_HZ..=MAX_SUPPORTED_SAMPLE_RATE_HZ).contains(&rate_hz) {
                return Err(PresetManifestError::InvalidSampleRate {
                    rule_id: rule.rule_id.clone(),
                    rate_hz,
                });
            }
        }
        if rule.supported_layouts.is_empty() {
            return Err(PresetManifestError::EmptyCompatibilitySet {
                rule_id: rule.rule_id.clone(),
                field: "声道布局",
            });
        }
        if rule.supported_platforms.is_empty() {
            return Err(PresetManifestError::EmptyCompatibilitySet {
                rule_id: rule.rule_id.clone(),
                field: "运行平台",
            });
        }
        if rule.max_block_frames == 0 || rule.max_block_frames > MAX_ALLOWED_BLOCK_FRAMES {
            return Err(PresetManifestError::InvalidBlockFrames {
                rule_id: rule.rule_id.clone(),
                frames: rule.max_block_frames,
            });
        }
        covered_extensions.insert(rule.extension_id.as_str());
    }

    for (map_key, preset) in &manifest.presets {
        if map_key != &preset.preset_id {
            return Err(PresetManifestError::PresetKeyMismatch {
                map_key: map_key.clone(),
                inner_id: preset.preset_id.clone(),
            });
        }
        check_identifier("预设标识", &preset.preset_id)?;
        check_text_field("预设显示名", &preset.display_name_zh, MAX_TITLE_BYTES)?;
        check_text_field("预设作者", &preset.author, MAX_TITLE_BYTES)?;
        check_identifier("目标扩展标识", &preset.target_extension_id)?;

        if preset.params.len() > MAX_PRESET_PARAMS {
            return Err(PresetManifestError::TooManyParams {
                preset_id: preset.preset_id.clone(),
                count: preset.params.len(),
                limit: MAX_PRESET_PARAMS,
            });
        }
        if preset.tags.len() > MAX_TAG_COUNT {
            return Err(PresetManifestError::TooManyTags {
                preset_id: preset.preset_id.clone(),
                count: preset.tags.len(),
                limit: MAX_TAG_COUNT,
            });
        }
        for (&param_key, param) in &preset.params {
            if param_key != param.param_id {
                return Err(PresetManifestError::ParamIdMismatch {
                    preset_id: preset.preset_id.clone(),
                    map_key: param_key,
                    inner_id: param.param_id,
                });
            }
            if param.normalized_millis > MAX_NORMALIZED_MILLIS {
                return Err(PresetManifestError::ParamValueOutOfRange {
                    preset_id: preset.preset_id.clone(),
                    param_id: param.param_id,
                    value: param.normalized_millis,
                });
            }
        }
        if !covered_extensions.contains(preset.target_extension_id.as_str()) {
            return Err(PresetManifestError::MissingMatrixRule {
                preset_id: preset.preset_id.clone(),
                extension_id: preset.target_extension_id.clone(),
            });
        }
    }

    Ok(())
}

pub fn evaluate_rule_compatibility(
    rule: &CompatMatrixRule,
    env: &HostEnvironment,
) -> CompatibilityStatus {
    if (env.host_major, env.host_minor) < (rule.min_host_major, rule.min_host_minor) {
        return CompatibilityStatus::HostVersionTooOld;
    }
    if env.extension_abi.major != rule.supported_abi_major {
        return CompatibilityStatus::AbiIncompatible;
    }
    if !rule.supported_platforms.contains(&env.platform) {
        return CompatibilityStatus::PlatformUnsupported;
    }
    if !rule.supported_sample_rates_hz.contains(&env.sample_rate_hz) {
        return CompatibilityStatus::SampleRateUnsupported;
    }
    if !rule.supported_layouts.contains(&env.channel_layout) {
        return CompatibilityStatus::ChannelLayoutUnsupported;
    }
    if env.block_frames == 0 || env.block_frames > rule.max_block_frames {
        return CompatibilityStatus::BlockFramesExceeded;
    }
    if env.extension_abi.minor < rule.min_abi_minor {
        return CompatibilityStatus::MinorUpgradeRequired;
    }
    CompatibilityStatus::Compatible
}

pub fn audit_manifest_compatibility(
    manifest: &PresetPackManifest,
    env: &HostEnvironment,
) -> CompatAuditReport {
    let mut rules_by_ext: BTreeMap<&str, &CompatMatrixRule> = BTreeMap::new();
    for rule in manifest.compat_matrix.values() {
        rules_by_ext
            .entry(rule.extension_id.as_str())
            .or_insert(rule);
    }

    let mut per_preset = BTreeMap::new();
    let mut blocking_reasons = BTreeMap::new();
    let mut compatible_count = 0usize;
    let mut incompatible_count = 0usize;

    for (preset_id, preset) in &manifest.presets {
        let status = match rules_by_ext.get(preset.target_extension_id.as_str()) {
            None => CompatibilityStatus::MissingRule,
            Some(rule) => {
                let rule_status = evaluate_rule_compatibility(rule, env);
                if rule_status == CompatibilityStatus::Compatible
                    && !env
                        .extension_abi
                        .is_compatible_with(preset.min_extension_abi)
                {
                    if env.extension_abi.major != preset.min_extension_abi.major {
                        CompatibilityStatus::AbiIncompatible
                    } else {
                        CompatibilityStatus::MinorUpgradeRequired
                    }
                } else {
                    rule_status
                }
            }
        };
        if status.is_loadable() {
            compatible_count += 1;
        } else {
            incompatible_count += 1;
            blocking_reasons.insert(preset_id.clone(), status.as_zh_label().to_string());
        }
        per_preset.insert(preset_id.clone(), status);
    }

    CompatAuditReport {
        pack_id: manifest.pack_id.clone(),
        total_presets: manifest.presets.len(),
        compatible_count,
        incompatible_count,
        per_preset,
        blocking_reasons,
    }
}

fn escape_field(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 8);
    for ch in raw.chars() {
        match ch {
            '%' => out.push_str("%25"),
            '|' => out.push_str("%7C"),
            '\n' => out.push_str("%0A"),
            '\r' => out.push_str("%0D"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_field(escaped: &str, line_no: usize) -> Result<String, PresetManifestError> {
    let bytes = escaped.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut idx = 0usize;
    while idx < bytes.len() {
        if bytes[idx] == b'%' {
            if idx + 2 >= bytes.len() {
                return Err(PresetManifestError::CanonicalParseError {
                    line: line_no,
                    detail: "转义序列不完整".to_string(),
                });
            }
            let hi = decode_hex_nibble(bytes[idx + 1]).ok_or_else(|| {
                PresetManifestError::CanonicalParseError {
                    line: line_no,
                    detail: "转义十六进制字符非法".to_string(),
                }
            })?;
            let lo = decode_hex_nibble(bytes[idx + 2]).ok_or_else(|| {
                PresetManifestError::CanonicalParseError {
                    line: line_no,
                    detail: "转义十六进制字符非法".to_string(),
                }
            })?;
            out.push((hi << 4) | lo);
            idx += 3;
        } else {
            out.push(bytes[idx]);
            idx += 1;
        }
    }
    String::from_utf8(out).map_err(|_| PresetManifestError::CanonicalParseError {
        line: line_no,
        detail: "字段包含非法文本编码".to_string(),
    })
}

fn decode_hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

pub fn encode_canonical_text(manifest: &PresetPackManifest) -> Result<String, PresetManifestError> {
    validate_manifest(manifest)?;
    let mut lines = Vec::new();
    lines.push(CANONICAL_HEADER.to_string());
    lines.push(format!(
        "PACK|{}|{}|{}|{}|{}|{}",
        manifest.schema_version,
        escape_field(&manifest.pack_id),
        escape_field(&manifest.pack_title_zh),
        escape_field(&manifest.publisher),
        manifest.pack_semver.format_dotted(),
        manifest.created_at_unix_s
    ));

    for (key, value) in &manifest.extra_metadata {
        lines.push(format!(
            "META|{}|{}",
            escape_field(key),
            escape_field(value)
        ));
    }

    for rule in manifest.compat_matrix.values() {
        let rates = rule
            .supported_sample_rates_hz
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let layouts = rule
            .supported_layouts
            .iter()
            .map(|l| l.as_code())
            .collect::<Vec<_>>()
            .join(",");
        let platforms = rule
            .supported_platforms
            .iter()
            .map(|p| p.as_code())
            .collect::<Vec<_>>()
            .join(",");
        lines.push(format!(
            "RULE|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            escape_field(&rule.rule_id),
            escape_field(&rule.extension_id),
            rule.min_host_major,
            rule.min_host_minor,
            rule.supported_abi_major,
            rule.min_abi_minor,
            rates,
            layouts,
            platforms,
            rule.max_block_frames,
            if rule.deterministic_verified { 1 } else { 0 }
        ));
    }

    for preset in manifest.presets.values() {
        let tags = preset
            .tags
            .iter()
            .map(|t| escape_field(t))
            .collect::<Vec<_>>()
            .join(",");
        lines.push(format!(
            "PRESET|{}|{}|{}|{}|{}|{}|{}|{}",
            escape_field(&preset.preset_id),
            escape_field(&preset.display_name_zh),
            escape_field(&preset.author),
            preset.category.as_code(),
            escape_field(&preset.target_extension_id),
            preset.min_extension_abi.format_dotted(),
            if preset.requires_offline_render { 1 } else { 0 },
            tags
        ));
        for param in preset.params.values() {
            lines.push(format!(
                "PARAM|{}|{}|{}|{}",
                escape_field(&preset.preset_id),
                param.param_id,
                param.normalized_millis,
                if param.locked { 1 } else { 0 }
            ));
        }
    }

    Ok(lines.join("\n"))
}

fn parse_err(line: usize, detail: &str) -> PresetManifestError {
    PresetManifestError::CanonicalParseError {
        line,
        detail: detail.to_string(),
    }
}

pub fn decode_canonical_text(input: &str) -> Result<PresetPackManifest, PresetManifestError> {
    let mut iter = input.lines().enumerate();
    let Some((_, header)) = iter.next() else {
        return Err(parse_err(1, "清单内容为空"));
    };
    if header != CANONICAL_HEADER {
        return Err(parse_err(1, "清单头标识不匹配"));
    }

    let mut manifest_opt: Option<PresetPackManifest> = None;
    let mut extra_metadata = BTreeMap::new();
    let mut compat_matrix = BTreeMap::new();
    let mut presets: BTreeMap<String, PresetEntry> = BTreeMap::new();

    for (zero_idx, line) in iter {
        let line_no = zero_idx + 1;
        if line.is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('|').collect();
        let Some(&tag) = cols.first() else {
            return Err(parse_err(line_no, "缺少记录类型标签"));
        };
        match tag {
            "PACK" => {
                if cols.len() != 7 {
                    return Err(parse_err(line_no, "主包记录列数不正确"));
                }
                let schema_version = cols[1]
                    .parse::<u32>()
                    .map_err(|_| parse_err(line_no, "结构版本无法解析"))?;
                let pack_id = unescape_field(cols[2], line_no)?;
                let pack_title_zh = unescape_field(cols[3], line_no)?;
                let publisher = unescape_field(cols[4], line_no)?;
                let pack_semver = AbiVersion::parse_dotted(cols[5])
                    .ok_or_else(|| parse_err(line_no, "语义版本号格式非法"))?;
                let created_at_unix_s = cols[6]
                    .parse::<u64>()
                    .map_err(|_| parse_err(line_no, "时间戳无法解析"))?;
                manifest_opt = Some(PresetPackManifest {
                    schema_version,
                    pack_id,
                    pack_title_zh,
                    publisher,
                    pack_semver,
                    created_at_unix_s,
                    presets: BTreeMap::new(),
                    compat_matrix: BTreeMap::new(),
                    extra_metadata: BTreeMap::new(),
                });
            }
            "META" => {
                if cols.len() != 3 {
                    return Err(parse_err(line_no, "扩展元数据列数不正确"));
                }
                let key = unescape_field(cols[1], line_no)?;
                let value = unescape_field(cols[2], line_no)?;
                extra_metadata.insert(key, value);
            }
            "RULE" => {
                if cols.len() != 12 {
                    return Err(parse_err(line_no, "兼容规则记录列数不正确"));
                }
                let rule_id = unescape_field(cols[1], line_no)?;
                let extension_id = unescape_field(cols[2], line_no)?;
                let min_host_major = cols[3]
                    .parse::<u16>()
                    .map_err(|_| parse_err(line_no, "宿主主版本无法解析"))?;
                let min_host_minor = cols[4]
                    .parse::<u16>()
                    .map_err(|_| parse_err(line_no, "宿主次版本无法解析"))?;
                let supported_abi_major = cols[5]
                    .parse::<u16>()
                    .map_err(|_| parse_err(line_no, "接口主版本无法解析"))?;
                let min_abi_minor = cols[6]
                    .parse::<u16>()
                    .map_err(|_| parse_err(line_no, "接口次版本无法解析"))?;
                let mut supported_sample_rates_hz = BTreeSet::new();
                if !cols[7].is_empty() {
                    for token in cols[7].split(',') {
                        let rate = token
                            .parse::<u32>()
                            .map_err(|_| parse_err(line_no, "采样率数值非法"))?;
                        supported_sample_rates_hz.insert(rate);
                    }
                }
                let mut supported_layouts = BTreeSet::new();
                if !cols[8].is_empty() {
                    for token in cols[8].split(',') {
                        let layout = ChannelLayout::from_code(token)
                            .ok_or_else(|| parse_err(line_no, "声道布局标识非法"))?;
                        supported_layouts.insert(layout);
                    }
                }
                let mut supported_platforms = BTreeSet::new();
                if !cols[9].is_empty() {
                    for token in cols[9].split(',') {
                        let platform = HostPlatform::from_code(token)
                            .ok_or_else(|| parse_err(line_no, "平台标识非法"))?;
                        supported_platforms.insert(platform);
                    }
                }
                let max_block_frames = cols[10]
                    .parse::<u32>()
                    .map_err(|_| parse_err(line_no, "缓冲帧数上限无法解析"))?;
                let deterministic_verified = match cols[11] {
                    "1" => true,
                    "0" => false,
                    _ => return Err(parse_err(line_no, "确定性标志取值非法")),
                };
                compat_matrix.insert(
                    rule_id.clone(),
                    CompatMatrixRule {
                        rule_id,
                        extension_id,
                        min_host_major,
                        min_host_minor,
                        supported_abi_major,
                        min_abi_minor,
                        supported_sample_rates_hz,
                        supported_layouts,
                        supported_platforms,
                        max_block_frames,
                        deterministic_verified,
                    },
                );
            }
            "PRESET" => {
                if cols.len() != 9 {
                    return Err(parse_err(line_no, "预设记录列数不正确"));
                }
                let preset_id = unescape_field(cols[1], line_no)?;
                let display_name_zh = unescape_field(cols[2], line_no)?;
                let author = unescape_field(cols[3], line_no)?;
                let category = PresetCategory::from_code(cols[4])
                    .ok_or_else(|| parse_err(line_no, "预设分类标识非法"))?;
                let target_extension_id = unescape_field(cols[5], line_no)?;
                let min_extension_abi = AbiVersion::parse_dotted(cols[6])
                    .ok_or_else(|| parse_err(line_no, "扩展最低版本格式非法"))?;
                let requires_offline_render = match cols[7] {
                    "1" => true,
                    "0" => false,
                    _ => return Err(parse_err(line_no, "离线渲染标志取值非法")),
                };
                let mut tags = BTreeSet::new();
                if !cols[8].is_empty() {
                    for token in cols[8].split(',') {
                        tags.insert(unescape_field(token, line_no)?);
                    }
                }
                presets.insert(
                    preset_id.clone(),
                    PresetEntry {
                        preset_id,
                        display_name_zh,
                        author,
                        category,
                        target_extension_id,
                        min_extension_abi,
                        params: BTreeMap::new(),
                        tags,
                        requires_offline_render,
                    },
                );
            }
            "PARAM" => {
                if cols.len() != 5 {
                    return Err(parse_err(line_no, "参数记录列数不正确"));
                }
                let preset_id = unescape_field(cols[1], line_no)?;
                let param_id = cols[2]
                    .parse::<u32>()
                    .map_err(|_| parse_err(line_no, "参数标识无法解析"))?;
                let normalized_millis = cols[3]
                    .parse::<u16>()
                    .map_err(|_| parse_err(line_no, "参数值无法解析"))?;
                let locked = match cols[4] {
                    "1" => true,
                    "0" => false,
                    _ => return Err(parse_err(line_no, "锁定标志取值非法")),
                };
                let preset = presets
                    .get_mut(&preset_id)
                    .ok_or_else(|| parse_err(line_no, "参数引用的预设不存在"))?;
                preset.params.insert(
                    param_id,
                    PresetParamValue {
                        param_id,
                        normalized_millis,
                        locked,
                    },
                );
            }
            _ => {
                return Err(parse_err(line_no, "遇到未知记录类型"));
            }
        }
    }

    let mut manifest = manifest_opt.ok_or_else(|| parse_err(1, "缺少主包信息记录"))?;
    manifest.extra_metadata = extra_metadata;
    manifest.compat_matrix = compat_matrix;
    manifest.presets = presets;
    validate_manifest(&manifest)?;
    Ok(manifest)
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

pub fn compute_manifest_fingerprint_fnv1a64(
    manifest: &PresetPackManifest,
) -> Result<u64, PresetManifestError> {
    let encoded = encode_canonical_text(manifest)?;
    Ok(fnv1a_update(FNV1A_OFFSET_BASIS, encoded.as_bytes()))
}

pub fn compute_manifest_fingerprint_hex(
    manifest: &PresetPackManifest,
) -> Result<String, PresetManifestError> {
    let hash = compute_manifest_fingerprint_fnv1a64(manifest)?;
    Ok(format!("{hash:016x}"))
}

pub fn diff_manifests(
    before: &PresetPackManifest,
    after: &PresetPackManifest,
) -> PresetManifestDiff {
    let mut added_presets = BTreeSet::new();
    let mut removed_presets = BTreeSet::new();
    let mut modified_presets = BTreeSet::new();

    for (id, entry) in &after.presets {
        match before.presets.get(id) {
            None => {
                added_presets.insert(id.clone());
            }
            Some(prev) if prev != entry => {
                modified_presets.insert(id.clone());
            }
            Some(_) => {}
        }
    }
    for id in before.presets.keys() {
        if !after.presets.contains_key(id) {
            removed_presets.insert(id.clone());
        }
    }

    let mut added_rules = BTreeSet::new();
    let mut removed_rules = BTreeSet::new();
    let mut modified_rules = BTreeSet::new();

    for (id, rule) in &after.compat_matrix {
        match before.compat_matrix.get(id) {
            None => {
                added_rules.insert(id.clone());
            }
            Some(prev) if prev != rule => {
                modified_rules.insert(id.clone());
            }
            Some(_) => {}
        }
    }
    for id in before.compat_matrix.keys() {
        if !after.compat_matrix.contains_key(id) {
            removed_rules.insert(id.clone());
        }
    }

    PresetManifestDiff {
        added_presets,
        removed_presets,
        modified_presets,
        added_rules,
        removed_rules,
        modified_rules,
    }
}

pub fn filter_presets_by_category(
    manifest: &PresetPackManifest,
    category: PresetCategory,
) -> Vec<&PresetEntry> {
    manifest
        .presets
        .values()
        .filter(|entry| entry.category == category)
        .collect()
}

pub fn filter_presets_by_tag<'a>(
    manifest: &'a PresetPackManifest,
    tag: &str,
) -> Vec<&'a PresetEntry> {
    manifest
        .presets
        .values()
        .filter(|entry| entry.tags.contains(tag))
        .collect()
}

pub fn build_matrix_summary_lines(manifest: &PresetPackManifest) -> Vec<String> {
    let mut lines = Vec::with_capacity(manifest.compat_matrix.len());
    for rule in manifest.compat_matrix.values() {
        let verified = if rule.deterministic_verified {
            "已认证"
        } else {
            "待认证"
        };
        lines.push(format!(
            "{} -> 接口 {}.x | 最低宿主 {}.{} | 帧上限 {} | {}",
            rule.extension_id,
            rule.supported_abi_major,
            rule.min_host_major,
            rule.min_host_minor,
            rule.max_block_frames,
            verified
        ));
    }
    lines
}

#[cfg(test)]
mod tests;
