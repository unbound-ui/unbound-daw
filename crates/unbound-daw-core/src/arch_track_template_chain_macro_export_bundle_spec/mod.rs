use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[cfg(test)]
mod tests;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const MAX_ID_LEN: usize = 128;
const MAX_NAME_LEN: usize = 160;
const MIN_GAIN_DB: f64 = -144.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_PAN: f64 = -1.0;
const MAX_PAN: f64 = 1.0;
const MANIFEST_MAGIC: &str = "UNBOUND-DAW-BUNDLE-V1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BundleSpecErrorKind {
    EmptyIdentifier,
    InvalidIdentifier,
    EmptyName,
    InvalidValueRange,
    InvalidColorFormat,
    DuplicateIdentifier,
    MissingReference,
    CycleDetected,
    VersionIncompatible,
    ChecksumMismatch,
    MacroConflict,
    MacroLocked,
    AssetMissing,
    AssetSizeMismatch,
    PolicyViolation,
    QuotaExceeded,
    DepthExceeded,
    CrossProjectBlocked,
    FormatError,
    UnresolvedDependency,
    ImportConflict,
    InvalidState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundleSpecError {
    pub kind: BundleSpecErrorKind,
    pub detail: String,
}

impl BundleSpecError {
    pub fn new(kind: BundleSpecErrorKind, detail: impl Into<String>) -> Self {
        Self {
            kind,
            detail: detail.into(),
        }
    }

    pub fn kind_label(&self) -> &'static str {
        match self.kind {
            BundleSpecErrorKind::EmptyIdentifier => "标识符为空",
            BundleSpecErrorKind::InvalidIdentifier => "标识符格式非法",
            BundleSpecErrorKind::EmptyName => "名称为空",
            BundleSpecErrorKind::InvalidValueRange => "数值超出合法范围",
            BundleSpecErrorKind::InvalidColorFormat => "颜色十六进制格式非法",
            BundleSpecErrorKind::DuplicateIdentifier => "标识符重复",
            BundleSpecErrorKind::MissingReference => "引用目标不存在",
            BundleSpecErrorKind::CycleDetected => "检测到依赖环路",
            BundleSpecErrorKind::VersionIncompatible => "版本不兼容",
            BundleSpecErrorKind::ChecksumMismatch => "校验和不匹配",
            BundleSpecErrorKind::MacroConflict => "宏映射目标冲突",
            BundleSpecErrorKind::MacroLocked => "宏参数已锁定",
            BundleSpecErrorKind::AssetMissing => "依赖资产缺失",
            BundleSpecErrorKind::AssetSizeMismatch => "资产大小不匹配",
            BundleSpecErrorKind::PolicyViolation => "违反导出策略",
            BundleSpecErrorKind::QuotaExceeded => "超出容量配额限制",
            BundleSpecErrorKind::DepthExceeded => "超出最大依赖深度",
            BundleSpecErrorKind::CrossProjectBlocked => "禁止跨工程引用",
            BundleSpecErrorKind::FormatError => "清单文本格式错误",
            BundleSpecErrorKind::UnresolvedDependency => "存在未解析依赖",
            BundleSpecErrorKind::ImportConflict => "导入目标存在冲突",
            BundleSpecErrorKind::InvalidState => "对象状态非法",
        }
    }
}

impl fmt::Display for BundleSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.kind_label(), self.detail)
    }
}

impl std::error::Error for BundleSpecError {}

fn validate_identifier(raw: &str, label: &str) -> Result<String, BundleSpecError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(BundleSpecError::new(
            BundleSpecErrorKind::EmptyIdentifier,
            format!("{label}不能为空"),
        ));
    }
    if trimmed.len() > MAX_ID_LEN {
        return Err(BundleSpecError::new(
            BundleSpecErrorKind::InvalidIdentifier,
            format!("{label}长度超过上限 {MAX_ID_LEN}"),
        ));
    }
    let valid_chars = trimmed.bytes().all(|b| {
        b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.' || b == b':' || b == b'/'
    });
    if !valid_chars {
        return Err(BundleSpecError::new(
            BundleSpecErrorKind::InvalidIdentifier,
            format!("{label}包含非法字符: {trimmed}"),
        ));
    }
    Ok(trimmed.to_string())
}

fn validate_name(raw: &str, label: &str) -> Result<String, BundleSpecError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(BundleSpecError::new(
            BundleSpecErrorKind::EmptyName,
            format!("{label}不能为空"),
        ));
    }
    if trimmed.chars().count() > MAX_NAME_LEN {
        return Err(BundleSpecError::new(
            BundleSpecErrorKind::InvalidValueRange,
            format!("{label}字符数超过上限 {MAX_NAME_LEN}"),
        ));
    }
    Ok(trimmed.to_string())
}

fn validate_hex_color(raw: &str) -> Result<String, BundleSpecError> {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 7 || bytes[0] != b'#' || !bytes[1..].iter().all(|b| b.is_ascii_hexdigit()) {
        return Err(BundleSpecError::new(
            BundleSpecErrorKind::InvalidColorFormat,
            format!("轨道颜色必须为 #RRGGBB 格式，当前值为 {trimmed}"),
        ));
    }
    Ok(trimmed.to_ascii_uppercase())
}

fn validate_finite_range(
    value: f64,
    min: f64,
    max: f64,
    label: &str,
) -> Result<f64, BundleSpecError> {
    if !value.is_finite() {
        return Err(BundleSpecError::new(
            BundleSpecErrorKind::InvalidValueRange,
            format!("{label}必须为有限浮点数"),
        ));
    }
    if value < min || value > max {
        return Err(BundleSpecError::new(
            BundleSpecErrorKind::InvalidValueRange,
            format!("{label}值 {value:.4} 超出允许范围 [{min:.4}, {max:.4}]"),
        ));
    }
    Ok(value)
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv1a_update_str(hash: u64, value: &str) -> u64 {
    let len_bytes = (value.len() as u64).to_le_bytes();
    let h = fnv1a_update(hash, &len_bytes);
    fnv1a_update(h, value.as_bytes())
}

fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    fnv1a_update(hash, &value.to_le_bytes())
}

fn fnv1a_update_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0_f64 } else { value };
    fnv1a_update(hash, &normalized.to_bits().to_le_bytes())
}

pub fn compute_bytes_digest(bytes: &[u8]) -> u64 {
    fnv1a_update(FNV1A_OFFSET_BASIS, bytes)
}

pub fn format_hex_u64(value: u64) -> String {
    format!("{value:016x}")
}

pub fn parse_hex_u64(raw: &str) -> Result<u64, BundleSpecError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 16 {
        return Err(BundleSpecError::new(
            BundleSpecErrorKind::FormatError,
            format!("十六进制摘要长度非法: {trimmed}"),
        ));
    }
    u64::from_str_radix(trimmed, 16).map_err(|_| {
        BundleSpecError::new(
            BundleSpecErrorKind::FormatError,
            format!("无法解析十六进制摘要: {trimmed}"),
        )
    })
}

fn sanitize_manifest_field(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '|' => out.push_str("\\p"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '=' => out.push_str("\\e"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_manifest_field(raw: &str) -> Result<String, BundleSpecError> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('p') => out.push('|'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('e') => out.push('='),
                _ => {
                    return Err(BundleSpecError::new(
                        BundleSpecErrorKind::FormatError,
                        format!("清单文本包含非法转义序列: {raw}"),
                    ));
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

macro_rules! define_id_type {
    ($name:ident, $label:expr) => {
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);

        impl $name {
            pub fn new(raw: impl AsRef<str>) -> Result<Self, BundleSpecError> {
                Ok(Self(validate_identifier(raw.as_ref(), $label)?))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

define_id_type!(TemplateId, "轨道模板标识");
define_id_type!(ChainId, "效果链标识");
define_id_type!(EffectSlotId, "效果槽位标识");
define_id_type!(MacroId, "宏控制标识");
define_id_type!(MacroBindingId, "宏绑定标识");
define_id_type!(PluginId, "插件标识");
define_id_type!(AssetId, "资产标识");
define_id_type!(BundleId, "导出包标识");
define_id_type!(ProjectId, "工程标识");
define_id_type!(ParamId, "参数标识");

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SemVer {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl SemVer {
    pub fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub fn parse(raw: &str) -> Result<Self, BundleSpecError> {
        let trimmed = raw.trim();
        let parts: Vec<&str> = trimmed.split('.').collect();
        if parts.len() != 3 {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::FormatError,
                format!("语义化版本必须为 x.y.z 格式: {trimmed}"),
            ));
        }
        let major = parts[0].parse::<u16>().map_err(|_| {
            BundleSpecError::new(
                BundleSpecErrorKind::FormatError,
                format!("主版本号非法: {}", parts[0]),
            )
        })?;
        let minor = parts[1].parse::<u16>().map_err(|_| {
            BundleSpecError::new(
                BundleSpecErrorKind::FormatError,
                format!("次版本号非法: {}", parts[1]),
            )
        })?;
        let patch = parts[2].parse::<u16>().map_err(|_| {
            BundleSpecError::new(
                BundleSpecErrorKind::FormatError,
                format!("修订版本号非法: {}", parts[2]),
            )
        })?;
        Ok(Self {
            major,
            minor,
            patch,
        })
    }

    pub fn is_compatible_with(&self, required: SemVer) -> bool {
        if self.major != required.major {
            return false;
        }
        if self.major == 0 {
            return self.minor == required.minor && self.patch >= required.patch;
        }
        (self.minor, self.patch) >= (required.minor, required.patch)
    }

    pub fn is_at_least(&self, minimum: SemVer) -> bool {
        (self.major, self.minor, self.patch) >= (minimum.major, minimum.minor, minimum.patch)
    }
}

impl fmt::Display for SemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackKind {
    Audio,
    Instrument,
    Midi,
    Bus,
    Vca,
    Master,
    Aux,
    Folder,
}

impl TrackKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Audio => "audio",
            Self::Instrument => "instrument",
            Self::Midi => "midi",
            Self::Bus => "bus",
            Self::Vca => "vca",
            Self::Master => "master",
            Self::Aux => "aux",
            Self::Folder => "folder",
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Audio => "音频轨",
            Self::Instrument => "乐器轨",
            Self::Midi => "MIDI轨",
            Self::Bus => "总线轨",
            Self::Vca => "VCA编组轨",
            Self::Master => "主总线轨",
            Self::Aux => "辅助返送轨",
            Self::Folder => "文件夹轨",
        }
    }

    pub fn can_host_effects(&self) -> bool {
        !matches!(self, Self::Midi | Self::Vca | Self::Folder)
    }

    pub fn can_record_audio(&self) -> bool {
        matches!(self, Self::Audio)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround51,
    Surround71,
    AmbisonicsFirstOrder,
}

impl ChannelLayout {
    pub fn channel_count(&self) -> u8 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::AmbisonicsFirstOrder => 4,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Mono => "mono",
            Self::Stereo => "stereo",
            Self::Lcr => "lcr",
            Self::Quad => "quad",
            Self::Surround51 => "5.1",
            Self::Surround71 => "7.1",
            Self::AmbisonicsFirstOrder => "foa",
        }
    }

    pub fn can_feed(&self, target: ChannelLayout) -> bool {
        self.channel_count() <= target.channel_count()
            || (*self == Self::Stereo && target == Self::Mono)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SendMode {
    PreFader,
    PostFader,
    PostPan,
}

impl SendMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::PreFader => "pre_fader",
            Self::PostFader => "post_fader",
            Self::PostPan => "post_pan",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TemplateSendSpec {
    pub target_template_id: Option<TemplateId>,
    pub target_bus_name: String,
    pub gain_db: f64,
    pub pan: f64,
    pub mode: SendMode,
    pub muted: bool,
}

impl TemplateSendSpec {
    pub fn validate(&self) -> Result<(), BundleSpecError> {
        validate_name(&self.target_bus_name, "发送目标总线名称")?;
        validate_finite_range(self.gain_db, MIN_GAIN_DB, MAX_GAIN_DB, "发送增益(dB)")?;
        validate_finite_range(self.pan, MIN_PAN, MAX_PAN, "发送声像")?;
        Ok(())
    }

    pub fn linear_gain(&self) -> f64 {
        if self.muted || self.gain_db <= MIN_GAIN_DB {
            0.0
        } else {
            10.0_f64.powf(self.gain_db / 20.0)
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AutomationSeedPoint {
    pub beat_pos: f64,
    pub value: f64,
    pub curve_tension: f64,
}

impl AutomationSeedPoint {
    pub fn validate(&self) -> Result<(), BundleSpecError> {
        validate_finite_range(self.beat_pos, 0.0, 100_000.0, "自动化种子节拍位置")?;
        validate_finite_range(self.value, 0.0, 1.0, "自动化种子归一化值")?;
        validate_finite_range(self.curve_tension, -1.0, 1.0, "自动化种子曲率张力")?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrackTemplateSpec {
    pub id: TemplateId,
    pub name: String,
    pub category: String,
    pub kind: TrackKind,
    pub layout: ChannelLayout,
    pub color_hex: String,
    pub default_gain_db: f64,
    pub default_pan: f64,
    pub muted: bool,
    pub solo: bool,
    pub record_armed: bool,
    pub monitor_enabled: bool,
    pub chain_id: Option<ChainId>,
    pub sends: Vec<TemplateSendSpec>,
    pub automation_seeds: Vec<AutomationSeedPoint>,
    pub required_tags: BTreeSet<String>,
    pub metadata: BTreeMap<String, String>,
    pub schema_version: SemVer,
}

impl TrackTemplateSpec {
    pub fn new(
        id: TemplateId,
        name: impl Into<String>,
        category: impl Into<String>,
        kind: TrackKind,
        layout: ChannelLayout,
        color_hex: impl Into<String>,
    ) -> Result<Self, BundleSpecError> {
        let valid_name = validate_name(&name.into(), "轨道模板名称")?;
        let valid_category = validate_name(&category.into(), "轨道模板分类")?;
        let valid_color = validate_hex_color(&color_hex.into())?;
        Ok(Self {
            id,
            name: valid_name,
            category: valid_category,
            kind,
            layout,
            color_hex: valid_color,
            default_gain_db: 0.0,
            default_pan: 0.0,
            muted: false,
            solo: false,
            record_armed: false,
            monitor_enabled: false,
            chain_id: None,
            sends: Vec::new(),
            automation_seeds: Vec::new(),
            required_tags: BTreeSet::new(),
            metadata: BTreeMap::new(),
            schema_version: SemVer::new(1, 0, 0),
        })
    }

    pub fn validate(&self) -> Result<(), BundleSpecError> {
        validate_name(&self.name, "轨道模板名称")?;
        validate_name(&self.category, "轨道模板分类")?;
        validate_hex_color(&self.color_hex)?;
        validate_finite_range(
            self.default_gain_db,
            MIN_GAIN_DB,
            MAX_GAIN_DB,
            "默认推子增益(dB)",
        )?;
        validate_finite_range(self.default_pan, MIN_PAN, MAX_PAN, "默认声像")?;
        if self.record_armed && !self.kind.can_record_audio() {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::InvalidState,
                format!(
                    "模板 {} ({}) 不支持启用音频录音预备",
                    self.name,
                    self.kind.label_zh()
                ),
            ));
        }
        if self.chain_id.is_some() && !self.kind.can_host_effects() {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::InvalidState,
                format!(
                    "模板 {} ({}) 不允许挂载插入效果链",
                    self.name,
                    self.kind.label_zh()
                ),
            ));
        }
        for send in &self.sends {
            send.validate()?;
            if let Some(target_id) = &send.target_template_id
                && target_id == &self.id
            {
                return Err(BundleSpecError::new(
                    BundleSpecErrorKind::CycleDetected,
                    format!("轨道模板 {} 存在自环发送引用", self.id),
                ));
            }
        }
        let mut prev_beat: Option<f64> = None;
        for pt in &self.automation_seeds {
            pt.validate()?;
            if let Some(prev) = prev_beat
                && pt.beat_pos < prev
            {
                return Err(BundleSpecError::new(
                    BundleSpecErrorKind::InvalidState,
                    format!("模板 {} 的自动化种子点未按节拍升序排列", self.id),
                ));
            }
            prev_beat = Some(pt.beat_pos);
        }
        Ok(())
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        h = fnv1a_update_str(h, self.id.as_str());
        h = fnv1a_update_str(h, &self.name);
        h = fnv1a_update_str(h, &self.category);
        h = fnv1a_update_str(h, self.kind.as_str());
        h = fnv1a_update_str(h, self.layout.as_str());
        h = fnv1a_update_str(h, &self.color_hex);
        h = fnv1a_update_f64(h, self.default_gain_db);
        h = fnv1a_update_f64(h, self.default_pan);
        h = fnv1a_update_u64(h, u64::from(self.muted));
        h = fnv1a_update_u64(h, u64::from(self.solo));
        h = fnv1a_update_u64(h, u64::from(self.record_armed));
        h = fnv1a_update_u64(h, u64::from(self.monitor_enabled));
        if let Some(cid) = &self.chain_id {
            h = fnv1a_update_str(h, cid.as_str());
        }
        for send in &self.sends {
            if let Some(tid) = &send.target_template_id {
                h = fnv1a_update_str(h, tid.as_str());
            }
            h = fnv1a_update_str(h, &send.target_bus_name);
            h = fnv1a_update_f64(h, send.gain_db);
            h = fnv1a_update_f64(h, send.pan);
            h = fnv1a_update_str(h, send.mode.as_str());
            h = fnv1a_update_u64(h, u64::from(send.muted));
        }
        for tag in &self.required_tags {
            h = fnv1a_update_str(h, tag);
        }
        for (k, v) in &self.metadata {
            h = fnv1a_update_str(h, k);
            h = fnv1a_update_str(h, v);
        }
        h = fnv1a_update_u64(h, u64::from(self.schema_version.major));
        h = fnv1a_update_u64(h, u64::from(self.schema_version.minor));
        h = fnv1a_update_u64(h, u64::from(self.schema_version.patch));
        h
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginFormat {
    Vst3,
    Au,
    Clap,
    Lv2,
    Internal,
}

impl PluginFormat {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Vst3 => "vst3",
            Self::Au => "au",
            Self::Clap => "clap",
            Self::Lv2 => "lv2",
            Self::Internal => "internal",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, BundleSpecError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "vst3" => Ok(Self::Vst3),
            "au" => Ok(Self::Au),
            "clap" => Ok(Self::Clap),
            "lv2" => Ok(Self::Lv2),
            "internal" => Ok(Self::Internal),
            other => Err(BundleSpecError::new(
                BundleSpecErrorKind::FormatError,
                format!("未知插件格式: {other}"),
            )),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginRequirement {
    pub id: PluginId,
    pub name: String,
    pub vendor: String,
    pub format: PluginFormat,
    pub min_version: SemVer,
    pub recommended_version: SemVer,
    pub required_channels: u8,
    pub allow_format_fallback: bool,
    pub fallback_plugin_id: Option<PluginId>,
    pub supports_state_blob: bool,
    pub sha256_hint: String,
}

impl PluginRequirement {
    pub fn validate(&self) -> Result<(), BundleSpecError> {
        validate_name(&self.name, "插件名称")?;
        validate_name(&self.vendor, "插件厂商")?;
        if self.required_channels == 0 || self.required_channels > 64 {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::InvalidValueRange,
                format!("插件 {} 要求通道数必须位于 1..=64", self.id),
            ));
        }
        if !self.recommended_version.is_at_least(self.min_version) {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::VersionIncompatible,
                format!(
                    "插件 {} 推荐版本 {} 低于最低版本 {}",
                    self.id, self.recommended_version, self.min_version
                ),
            ));
        }
        if let Some(fb) = &self.fallback_plugin_id
            && fb == &self.id
        {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::CycleDetected,
                format!("插件 {} 的回退目标不能指向自身", self.id),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChainTopology {
    Serial,
    ParallelSplit,
    MidSideSplit,
    MultibandSplit,
}

impl ChainTopology {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Serial => "serial",
            Self::ParallelSplit => "parallel_split",
            Self::MidSideSplit => "mid_side_split",
            Self::MultibandSplit => "multiband_split",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EffectSlotSpec {
    pub slot_id: EffectSlotId,
    pub order: u32,
    pub plugin_id: PluginId,
    pub display_name: String,
    pub bypassed: bool,
    pub wet_mix: f64,
    pub input_gain_db: f64,
    pub output_gain_db: f64,
    pub preset_name: String,
    pub state_fingerprint: u64,
    pub params: BTreeMap<ParamId, f64>,
    pub sidechain_source: Option<TemplateId>,
    pub latency_samples: u32,
}

impl EffectSlotSpec {
    pub fn validate(&self) -> Result<(), BundleSpecError> {
        validate_name(&self.display_name, "效果槽位显示名")?;
        validate_finite_range(self.wet_mix, 0.0, 1.0, "干湿比")?;
        validate_finite_range(self.input_gain_db, MIN_GAIN_DB, MAX_GAIN_DB, "输入增益(dB)")?;
        validate_finite_range(
            self.output_gain_db,
            MIN_GAIN_DB,
            MAX_GAIN_DB,
            "输出增益(dB)",
        )?;
        for (pid, val) in &self.params {
            validate_finite_range(*val, 0.0, 1.0, &format!("槽位 {} 参数 {pid}", self.slot_id))?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MacroCurve {
    Linear,
    Logarithmic,
    Exponential,
    SCurve,
    Stepped,
    InverseLinear,
}

impl MacroCurve {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Logarithmic => "logarithmic",
            Self::Exponential => "exponential",
            Self::SCurve => "s_curve",
            Self::Stepped => "stepped",
            Self::InverseLinear => "inverse_linear",
        }
    }

    pub fn evaluate(&self, norm: f64) -> f64 {
        let x = norm.clamp(0.0, 1.0);
        match self {
            Self::Linear => x,
            Self::Logarithmic => (1.0 + 9.0 * x).log10(),
            Self::Exponential => (10.0_f64.powf(x) - 1.0) / 9.0,
            Self::SCurve => x * x * (3.0 - 2.0 * x),
            Self::Stepped => (x * 4.0).round() / 4.0,
            Self::InverseLinear => 1.0 - x,
        }
        .clamp(0.0, 1.0)
    }

    pub fn invert(&self, mapped: f64) -> f64 {
        let y = mapped.clamp(0.0, 1.0);
        match self {
            Self::Linear => y,
            Self::Logarithmic => (10.0_f64.powf(y) - 1.0) / 9.0,
            Self::Exponential => (1.0 + 9.0 * y).log10(),
            Self::SCurve => {
                let mut lo = 0.0_f64;
                let mut hi = 1.0_f64;
                for _ in 0..24 {
                    let mid = 0.5 * (lo + hi);
                    if self.evaluate(mid) < y {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                0.5 * (lo + hi)
            }
            Self::Stepped => (y * 4.0).round() / 4.0,
            Self::InverseLinear => 1.0 - y,
        }
        .clamp(0.0, 1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MacroUnit {
    Normalized,
    Percent,
    Decibels,
    Hertz,
    Milliseconds,
    Semitones,
    Ratio,
    Boolean,
}

impl MacroUnit {
    pub fn suffix(&self) -> &'static str {
        match self {
            Self::Normalized => "",
            Self::Percent => "%",
            Self::Decibels => "dB",
            Self::Hertz => "Hz",
            Self::Milliseconds => "ms",
            Self::Semitones => "st",
            Self::Ratio => ":1",
            Self::Boolean => "",
        }
    }

    pub fn format_display(&self, value: f64) -> String {
        match self {
            Self::Boolean => {
                if value >= 0.5 {
                    "开".to_string()
                } else {
                    "关".to_string()
                }
            }
            Self::Normalized => format!("{value:.2}"),
            Self::Percent => format!("{value:.1}%"),
            Self::Decibels => format!("{value:+.1}dB"),
            Self::Hertz => {
                if value >= 1000.0 {
                    format!("{:.2}kHz", value / 1000.0)
                } else {
                    format!("{value:.0}Hz")
                }
            }
            Self::Milliseconds => format!("{value:.1}ms"),
            Self::Semitones => format!("{value:+.1}st"),
            Self::Ratio => format!("{value:.1}:1"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MacroSpec {
    pub id: MacroId,
    pub name: String,
    pub short_label: String,
    pub group: String,
    pub default_value: f64,
    pub current_value: f64,
    pub unit: MacroUnit,
    pub min_display: f64,
    pub max_display: f64,
    pub step_count: Option<u32>,
    pub locked: bool,
    pub bipolar: bool,
}

impl MacroSpec {
    pub fn validate(&self) -> Result<(), BundleSpecError> {
        validate_name(&self.name, "宏名称")?;
        validate_name(&self.short_label, "宏短标签")?;
        validate_finite_range(self.default_value, 0.0, 1.0, "宏默认值")?;
        validate_finite_range(self.current_value, 0.0, 1.0, "宏当前值")?;
        if !self.min_display.is_finite() || !self.max_display.is_finite() {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::InvalidValueRange,
                format!("宏 {} 的显示范围必须为有限数值", self.id),
            ));
        }
        if self.max_display < self.min_display {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::InvalidValueRange,
                format!("宏 {} 的显示上限不能小于下限", self.id),
            ));
        }
        if let Some(steps) = self.step_count
            && steps < 2
        {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::InvalidValueRange,
                format!("宏 {} 的步进档数必须不小于 2", self.id),
            ));
        }
        Ok(())
    }

    pub fn effective_normalized(&self) -> f64 {
        let clamped = self.current_value.clamp(0.0, 1.0);
        if let Some(steps) = self.step_count {
            let max_idx = (steps - 1) as f64;
            (clamped * max_idx).round() / max_idx
        } else {
            clamped
        }
    }

    pub fn display_value(&self) -> f64 {
        let t = self.effective_normalized();
        self.min_display + (self.max_display - self.min_display) * t
    }

    pub fn formatted_display(&self) -> String {
        self.unit.format_display(self.display_value())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MacroBindingSpec {
    pub id: MacroBindingId,
    pub macro_id: MacroId,
    pub target_slot_id: EffectSlotId,
    pub target_param_id: ParamId,
    pub min_value: f64,
    pub max_value: f64,
    pub curve: MacroCurve,
    pub inverted: bool,
    pub weight: f64,
    pub priority: u32,
    pub enabled: bool,
}

impl MacroBindingSpec {
    pub fn validate(&self) -> Result<(), BundleSpecError> {
        validate_finite_range(self.min_value, 0.0, 1.0, "宏绑定最小值")?;
        validate_finite_range(self.max_value, 0.0, 1.0, "宏绑定最大值")?;
        validate_finite_range(self.weight, 0.0, 4.0, "宏绑定权重")?;
        Ok(())
    }

    pub fn map_value(&self, macro_norm: f64) -> (f64, bool) {
        let shaped = self.curve.evaluate(macro_norm);
        let directed = if self.inverted { 1.0 - shaped } else { shaped };
        let raw = self.min_value + (self.max_value - self.min_value) * directed;
        let clamped = raw.clamp(0.0, 1.0);
        (clamped, (clamped - raw).abs() > 1e-12)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MacroTargetKey {
    pub slot_id: EffectSlotId,
    pub param_id: ParamId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MacroConflictPolicy {
    Reject,
    LastWins,
    WeightedBlend,
    PriorityOrder,
}

impl MacroConflictPolicy {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Reject => "reject",
            Self::LastWins => "last_wins",
            Self::WeightedBlend => "weighted_blend",
            Self::PriorityOrder => "priority_order",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MacroConflictRecord {
    pub target: MacroTargetKey,
    pub macro_ids: Vec<MacroId>,
    pub policy_applied: MacroConflictPolicy,
    pub final_value: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MacroEvaluationResult {
    pub resolved_params: BTreeMap<MacroTargetKey, f64>,
    pub conflicts: Vec<MacroConflictRecord>,
    pub clamped_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MacroSnapshot {
    pub label: String,
    pub values: BTreeMap<MacroId, f64>,
    pub fingerprint: u64,
}

impl MacroSnapshot {
    pub fn diff_keys(&self, other: &MacroSnapshot) -> Vec<MacroId> {
        let mut keys = BTreeSet::new();
        for k in self.values.keys() {
            keys.insert(k.clone());
        }
        for k in other.values.keys() {
            keys.insert(k.clone());
        }
        let mut changed = Vec::new();
        for k in keys {
            let a = self.values.get(&k).copied();
            let b = other.values.get(&k).copied();
            let differs = match (a, b) {
                (Some(va), Some(vb)) => (va - vb).abs() > 1e-9,
                (None, None) => false,
                _ => true,
            };
            if differs {
                changed.push(k);
            }
        }
        changed
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EffectChainSpec {
    pub id: ChainId,
    pub name: String,
    pub topology: ChainTopology,
    pub slots: Vec<EffectSlotSpec>,
    pub macros: BTreeMap<MacroId, MacroSpec>,
    pub macro_bindings: Vec<MacroBindingSpec>,
    pub total_latency_budget_samples: u32,
    pub tags: BTreeSet<String>,
    pub schema_version: SemVer,
}

impl EffectChainSpec {
    pub fn new(
        id: ChainId,
        name: impl Into<String>,
        topology: ChainTopology,
        total_latency_budget_samples: u32,
    ) -> Result<Self, BundleSpecError> {
        let valid_name = validate_name(&name.into(), "效果链名称")?;
        Ok(Self {
            id,
            name: valid_name,
            topology,
            slots: Vec::new(),
            macros: BTreeMap::new(),
            macro_bindings: Vec::new(),
            total_latency_budget_samples,
            tags: BTreeSet::new(),
            schema_version: SemVer::new(1, 0, 0),
        })
    }

    pub fn add_slot(&mut self, slot: EffectSlotSpec) -> Result<(), BundleSpecError> {
        slot.validate()?;
        if self.slots.iter().any(|s| s.slot_id == slot.slot_id) {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::DuplicateIdentifier,
                format!("效果链 {} 已存在槽位 {}", self.id, slot.slot_id),
            ));
        }
        self.slots.push(slot);
        self.slots.sort_by_key(|s| (s.order, s.slot_id.clone()));
        Ok(())
    }

    pub fn remove_slot(
        &mut self,
        slot_id: &EffectSlotId,
    ) -> Result<EffectSlotSpec, BundleSpecError> {
        let pos = self
            .slots
            .iter()
            .position(|s| &s.slot_id == slot_id)
            .ok_or_else(|| {
                BundleSpecError::new(
                    BundleSpecErrorKind::MissingReference,
                    format!("效果链 {} 中未找到槽位 {slot_id}", self.id),
                )
            })?;
        self.macro_bindings.retain(|b| &b.target_slot_id != slot_id);
        Ok(self.slots.remove(pos))
    }

    pub fn reorder_slots(&mut self, ordered_ids: &[EffectSlotId]) -> Result<(), BundleSpecError> {
        if ordered_ids.len() != self.slots.len() {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::InvalidState,
                format!("效果链 {} 重排槽位数量不匹配", self.id),
            ));
        }
        let mut seen = BTreeSet::new();
        for sid in ordered_ids {
            if !seen.insert(sid.clone()) {
                return Err(BundleSpecError::new(
                    BundleSpecErrorKind::DuplicateIdentifier,
                    format!("效果链 {} 重排列表存在重复槽位 {sid}", self.id),
                ));
            }
            if !self.slots.iter().any(|s| &s.slot_id == sid) {
                return Err(BundleSpecError::new(
                    BundleSpecErrorKind::MissingReference,
                    format!("效果链 {} 重排列表包含未知槽位 {sid}", self.id),
                ));
            }
        }
        let mut rank_map = BTreeMap::new();
        for (idx, sid) in ordered_ids.iter().enumerate() {
            rank_map.insert(sid.clone(), idx as u32);
        }
        for slot in &mut self.slots {
            if let Some(new_order) = rank_map.get(&slot.slot_id) {
                slot.order = *new_order;
            }
        }
        self.slots.sort_by_key(|s| (s.order, s.slot_id.clone()));
        Ok(())
    }

    pub fn register_macro(&mut self, spec: MacroSpec) -> Result<(), BundleSpecError> {
        spec.validate()?;
        if self.macros.contains_key(&spec.id) {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::DuplicateIdentifier,
                format!("效果链 {} 已存在宏 {}", self.id, spec.id),
            ));
        }
        self.macros.insert(spec.id.clone(), spec);
        Ok(())
    }

    pub fn set_macro_value(
        &mut self,
        macro_id: &MacroId,
        value: f64,
    ) -> Result<(), BundleSpecError> {
        let valid = validate_finite_range(value, 0.0, 1.0, "宏目标值")?;
        let spec = self.macros.get_mut(macro_id).ok_or_else(|| {
            BundleSpecError::new(
                BundleSpecErrorKind::MissingReference,
                format!("效果链 {} 中未找到宏 {macro_id}", self.id),
            )
        })?;
        if spec.locked {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::MacroLocked,
                format!("宏 {macro_id} 已锁定，禁止修改"),
            ));
        }
        spec.current_value = valid;
        Ok(())
    }

    pub fn add_macro_binding(&mut self, binding: MacroBindingSpec) -> Result<(), BundleSpecError> {
        binding.validate()?;
        if self.macro_bindings.iter().any(|b| b.id == binding.id) {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::DuplicateIdentifier,
                format!("效果链 {} 已存在宏绑定 {}", self.id, binding.id),
            ));
        }
        if !self.macros.contains_key(&binding.macro_id) {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::MissingReference,
                format!("宏绑定 {} 引用的宏 {} 不存在", binding.id, binding.macro_id),
            ));
        }
        if !self
            .slots
            .iter()
            .any(|s| s.slot_id == binding.target_slot_id)
        {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::MissingReference,
                format!(
                    "宏绑定 {} 引用的槽位 {} 不存在",
                    binding.id, binding.target_slot_id
                ),
            ));
        }
        self.macro_bindings.push(binding);
        Ok(())
    }

    pub fn estimated_latency_samples(&self) -> u32 {
        let active = self.slots.iter().filter(|s| !s.bypassed);
        match self.topology {
            ChainTopology::Serial => active.map(|s| s.latency_samples).sum(),
            ChainTopology::ParallelSplit
            | ChainTopology::MidSideSplit
            | ChainTopology::MultibandSplit => active.map(|s| s.latency_samples).max().unwrap_or(0),
        }
    }

    pub fn active_plugin_ids(&self) -> BTreeSet<PluginId> {
        self.slots
            .iter()
            .filter(|s| !s.bypassed)
            .map(|s| s.plugin_id.clone())
            .collect()
    }

    pub fn validate(&self) -> Result<(), BundleSpecError> {
        validate_name(&self.name, "效果链名称")?;
        let mut slot_ids = BTreeSet::new();
        for slot in &self.slots {
            slot.validate()?;
            if !slot_ids.insert(slot.slot_id.clone()) {
                return Err(BundleSpecError::new(
                    BundleSpecErrorKind::DuplicateIdentifier,
                    format!("效果链 {} 存在重复槽位 {}", self.id, slot.slot_id),
                ));
            }
        }
        for (mid, spec) in &self.macros {
            if mid != &spec.id {
                return Err(BundleSpecError::new(
                    BundleSpecErrorKind::InvalidState,
                    format!(
                        "效果链 {} 宏键 {mid} 与定义标识 {} 不一致",
                        self.id, spec.id
                    ),
                ));
            }
            spec.validate()?;
        }
        let mut binding_ids = BTreeSet::new();
        for binding in &self.macro_bindings {
            binding.validate()?;
            if !binding_ids.insert(binding.id.clone()) {
                return Err(BundleSpecError::new(
                    BundleSpecErrorKind::DuplicateIdentifier,
                    format!("效果链 {} 存在重复宏绑定 {}", self.id, binding.id),
                ));
            }
            if !self.macros.contains_key(&binding.macro_id) {
                return Err(BundleSpecError::new(
                    BundleSpecErrorKind::MissingReference,
                    format!("宏绑定 {} 指向未知宏 {}", binding.id, binding.macro_id),
                ));
            }
            if !slot_ids.contains(&binding.target_slot_id) {
                return Err(BundleSpecError::new(
                    BundleSpecErrorKind::MissingReference,
                    format!(
                        "宏绑定 {} 指向未知槽位 {}",
                        binding.id, binding.target_slot_id
                    ),
                ));
            }
        }
        let latency = self.estimated_latency_samples();
        if self.total_latency_budget_samples > 0 && latency > self.total_latency_budget_samples {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::QuotaExceeded,
                format!(
                    "效果链 {} 估算延迟 {latency} 采样超出预算 {}",
                    self.id, self.total_latency_budget_samples
                ),
            ));
        }
        Ok(())
    }

    pub fn evaluate_macros(
        &self,
        policy: MacroConflictPolicy,
    ) -> Result<MacroEvaluationResult, BundleSpecError> {
        let mut grouped: BTreeMap<MacroTargetKey, Vec<&MacroBindingSpec>> = BTreeMap::new();
        for binding in &self.macro_bindings {
            if !binding.enabled {
                continue;
            }
            let key = MacroTargetKey {
                slot_id: binding.target_slot_id.clone(),
                param_id: binding.target_param_id.clone(),
            };
            grouped.entry(key).or_default().push(binding);
        }
        let mut resolved_params = BTreeMap::new();
        let mut conflicts = Vec::new();
        let mut clamped_count = 0usize;
        for (target, bindings) in grouped {
            if bindings.len() == 1 {
                let b = bindings[0];
                let macro_spec = self.macros.get(&b.macro_id).ok_or_else(|| {
                    BundleSpecError::new(
                        BundleSpecErrorKind::MissingReference,
                        format!("评估宏时未找到宏 {}", b.macro_id),
                    )
                })?;
                let (val, was_clamped) = b.map_value(macro_spec.effective_normalized());
                if was_clamped {
                    clamped_count += 1;
                }
                resolved_params.insert(target, val);
                continue;
            }
            let macro_ids: Vec<MacroId> = bindings.iter().map(|b| b.macro_id.clone()).collect();
            let final_value = match policy {
                MacroConflictPolicy::Reject => {
                    return Err(BundleSpecError::new(
                        BundleSpecErrorKind::MacroConflict,
                        format!(
                            "目标 {}.{} 同时被 {} 个宏控制",
                            target.slot_id,
                            target.param_id,
                            bindings.len()
                        ),
                    ));
                }
                MacroConflictPolicy::LastWins => {
                    let b = bindings[bindings.len() - 1];
                    let macro_spec = self.macros.get(&b.macro_id).ok_or_else(|| {
                        BundleSpecError::new(
                            BundleSpecErrorKind::MissingReference,
                            format!("评估宏时未找到宏 {}", b.macro_id),
                        )
                    })?;
                    let (val, was_clamped) = b.map_value(macro_spec.effective_normalized());
                    if was_clamped {
                        clamped_count += 1;
                    }
                    val
                }
                MacroConflictPolicy::WeightedBlend => {
                    let mut weighted_sum = 0.0_f64;
                    let mut total_weight = 0.0_f64;
                    for b in &bindings {
                        let macro_spec = self.macros.get(&b.macro_id).ok_or_else(|| {
                            BundleSpecError::new(
                                BundleSpecErrorKind::MissingReference,
                                format!("评估宏时未找到宏 {}", b.macro_id),
                            )
                        })?;
                        let (val, was_clamped) = b.map_value(macro_spec.effective_normalized());
                        if was_clamped {
                            clamped_count += 1;
                        }
                        weighted_sum += val * b.weight;
                        total_weight += b.weight;
                    }
                    if total_weight <= 1e-12 {
                        0.0
                    } else {
                        (weighted_sum / total_weight).clamp(0.0, 1.0)
                    }
                }
                MacroConflictPolicy::PriorityOrder => {
                    let mut best = bindings[0];
                    for b in &bindings[1..] {
                        if b.priority > best.priority
                            || (b.priority == best.priority && b.id > best.id)
                        {
                            best = b;
                        }
                    }
                    let macro_spec = self.macros.get(&best.macro_id).ok_or_else(|| {
                        BundleSpecError::new(
                            BundleSpecErrorKind::MissingReference,
                            format!("评估宏时未找到宏 {}", best.macro_id),
                        )
                    })?;
                    let (val, was_clamped) = best.map_value(macro_spec.effective_normalized());
                    if was_clamped {
                        clamped_count += 1;
                    }
                    val
                }
            };
            conflicts.push(MacroConflictRecord {
                target: target.clone(),
                macro_ids,
                policy_applied: policy,
                final_value,
            });
            resolved_params.insert(target, final_value);
        }
        Ok(MacroEvaluationResult {
            resolved_params,
            conflicts,
            clamped_count,
        })
    }

    pub fn capture_macro_snapshot(
        &self,
        label: impl Into<String>,
    ) -> Result<MacroSnapshot, BundleSpecError> {
        let valid_label = validate_name(&label.into(), "宏快照标签")?;
        let mut values = BTreeMap::new();
        let mut h = FNV1A_OFFSET_BASIS;
        h = fnv1a_update_str(h, self.id.as_str());
        for (mid, spec) in &self.macros {
            let v = spec.current_value.clamp(0.0, 1.0);
            values.insert(mid.clone(), v);
            h = fnv1a_update_str(h, mid.as_str());
            h = fnv1a_update_f64(h, v);
        }
        Ok(MacroSnapshot {
            label: valid_label,
            values,
            fingerprint: h,
        })
    }

    pub fn apply_macro_snapshot(
        &mut self,
        snapshot: &MacroSnapshot,
        skip_locked: bool,
    ) -> Result<usize, BundleSpecError> {
        let mut applied = 0usize;
        for (mid, val) in &snapshot.values {
            let valid = validate_finite_range(*val, 0.0, 1.0, "宏快照值")?;
            let Some(spec) = self.macros.get_mut(mid) else {
                continue;
            };
            if spec.locked {
                if skip_locked {
                    continue;
                }
                return Err(BundleSpecError::new(
                    BundleSpecErrorKind::MacroLocked,
                    format!("无法恢复宏快照，宏 {mid} 已锁定"),
                ));
            }
            spec.current_value = valid;
            applied += 1;
        }
        Ok(applied)
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        h = fnv1a_update_str(h, self.id.as_str());
        h = fnv1a_update_str(h, &self.name);
        h = fnv1a_update_str(h, self.topology.as_str());
        h = fnv1a_update_u64(h, u64::from(self.total_latency_budget_samples));
        for slot in &self.slots {
            h = fnv1a_update_str(h, slot.slot_id.as_str());
            h = fnv1a_update_u64(h, u64::from(slot.order));
            h = fnv1a_update_str(h, slot.plugin_id.as_str());
            h = fnv1a_update_u64(h, u64::from(slot.bypassed));
            h = fnv1a_update_f64(h, slot.wet_mix);
            h = fnv1a_update_u64(h, slot.state_fingerprint);
            for (pid, pv) in &slot.params {
                h = fnv1a_update_str(h, pid.as_str());
                h = fnv1a_update_f64(h, *pv);
            }
        }
        for (mid, mspec) in &self.macros {
            h = fnv1a_update_str(h, mid.as_str());
            h = fnv1a_update_f64(h, mspec.current_value);
            h = fnv1a_update_u64(h, u64::from(mspec.locked));
        }
        for b in &self.macro_bindings {
            h = fnv1a_update_str(h, b.id.as_str());
            h = fnv1a_update_str(h, b.macro_id.as_str());
            h = fnv1a_update_str(h, b.target_slot_id.as_str());
            h = fnv1a_update_str(h, b.target_param_id.as_str());
            h = fnv1a_update_f64(h, b.min_value);
            h = fnv1a_update_f64(h, b.max_value);
            h = fnv1a_update_str(h, b.curve.as_str());
            h = fnv1a_update_u64(h, u64::from(b.inverted));
            h = fnv1a_update_f64(h, b.weight);
            h = fnv1a_update_u64(h, u64::from(b.priority));
            h = fnv1a_update_u64(h, u64::from(b.enabled));
        }
        h
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetKind {
    AudioSample,
    ImpulseResponse,
    MidiClip,
    PluginPreset,
    StateChunk,
    Artwork,
    Documentation,
}

impl AssetKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::AudioSample => "audio_sample",
            Self::ImpulseResponse => "impulse_response",
            Self::MidiClip => "midi_clip",
            Self::PluginPreset => "plugin_preset",
            Self::StateChunk => "state_chunk",
            Self::Artwork => "artwork",
            Self::Documentation => "documentation",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, BundleSpecError> {
        match raw.trim() {
            "audio_sample" => Ok(Self::AudioSample),
            "impulse_response" => Ok(Self::ImpulseResponse),
            "midi_clip" => Ok(Self::MidiClip),
            "plugin_preset" => Ok(Self::PluginPreset),
            "state_chunk" => Ok(Self::StateChunk),
            "artwork" => Ok(Self::Artwork),
            "documentation" => Ok(Self::Documentation),
            other => Err(BundleSpecError::new(
                BundleSpecErrorKind::FormatError,
                format!("未知资产类型: {other}"),
            )),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetManifestEntry {
    pub id: AssetId,
    pub kind: AssetKind,
    pub relative_path: String,
    pub size_bytes: u64,
    pub digest: u64,
    pub required: bool,
    pub source_project_id: Option<ProjectId>,
    pub mime_hint: String,
}

impl AssetManifestEntry {
    pub fn validate(&self) -> Result<(), BundleSpecError> {
        let path = self.relative_path.trim();
        if path.is_empty() {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::InvalidIdentifier,
                format!("资产 {} 的相对路径不能为空", self.id),
            ));
        }
        if path.starts_with('/') || path.starts_with('\\') || path.contains("..") {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::PolicyViolation,
                format!("资产 {} 的相对路径不安全: {path}", self.id),
            ));
        }
        if self.size_bytes == 0 && self.required {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::AssetSizeMismatch,
                format!("必需资产 {} 的字节数不能为零", self.id),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DependencyKind {
    TrackTemplate,
    EffectChain,
    Plugin,
    Asset,
    SendTarget,
    SidechainSource,
    FallbackPlugin,
}

impl DependencyKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::TrackTemplate => "track_template",
            Self::EffectChain => "effect_chain",
            Self::Plugin => "plugin",
            Self::Asset => "asset",
            Self::SendTarget => "send_target",
            Self::SidechainSource => "sidechain_source",
            Self::FallbackPlugin => "fallback_plugin",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, BundleSpecError> {
        match raw.trim() {
            "track_template" => Ok(Self::TrackTemplate),
            "effect_chain" => Ok(Self::EffectChain),
            "plugin" => Ok(Self::Plugin),
            "asset" => Ok(Self::Asset),
            "send_target" => Ok(Self::SendTarget),
            "sidechain_source" => Ok(Self::SidechainSource),
            "fallback_plugin" => Ok(Self::FallbackPlugin),
            other => Err(BundleSpecError::new(
                BundleSpecErrorKind::FormatError,
                format!("未知依赖类型: {other}"),
            )),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DependencyEdge {
    pub from_id: String,
    pub to_id: String,
    pub kind: DependencyKind,
    pub optional: bool,
}

impl DependencyEdge {
    pub fn new(
        from_id: impl Into<String>,
        to_id: impl Into<String>,
        kind: DependencyKind,
        optional: bool,
    ) -> Result<Self, BundleSpecError> {
        let valid_from = validate_identifier(&from_id.into(), "依赖源节点")?;
        let valid_to = validate_identifier(&to_id.into(), "依赖目标节点")?;
        Ok(Self {
            from_id: valid_from,
            to_id: valid_to,
            kind,
            optional,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledPluginInfo {
    pub id: PluginId,
    pub format: PluginFormat,
    pub version: SemVer,
    pub max_channels: u8,
    pub deprecated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostEnvironment {
    pub host_id: String,
    pub daw_version: SemVer,
    pub installed_plugins: BTreeMap<PluginId, InstalledPluginInfo>,
    pub available_assets: BTreeMap<AssetId, u64>,
    pub max_bundle_bytes: u64,
    pub allow_missing_optional: bool,
    pub allow_format_fallback: bool,
}

impl HostEnvironment {
    pub fn new(host_id: impl Into<String>, daw_version: SemVer, max_bundle_bytes: u64) -> Self {
        Self {
            host_id: host_id.into(),
            daw_version,
            installed_plugins: BTreeMap::new(),
            available_assets: BTreeMap::new(),
            max_bundle_bytes,
            allow_missing_optional: true,
            allow_format_fallback: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportBundlePolicy {
    pub include_optional_assets: bool,
    pub include_plugin_state: bool,
    pub require_checksum_verification: bool,
    pub max_dependency_depth: usize,
    pub max_total_bytes: u64,
    pub strict_version_match: bool,
    pub allow_cross_project_refs: bool,
    pub conflict_policy: MacroConflictPolicy,
}

impl ExportBundlePolicy {
    pub fn strict_production() -> Self {
        Self {
            include_optional_assets: false,
            include_plugin_state: true,
            require_checksum_verification: true,
            max_dependency_depth: 16,
            max_total_bytes: 512 * 1024 * 1024,
            strict_version_match: false,
            allow_cross_project_refs: true,
            conflict_policy: MacroConflictPolicy::Reject,
        }
    }

    pub fn permissive_draft() -> Self {
        Self {
            include_optional_assets: true,
            include_plugin_state: true,
            require_checksum_verification: false,
            max_dependency_depth: 32,
            max_total_bytes: 2 * 1024 * 1024 * 1024,
            strict_version_match: false,
            allow_cross_project_refs: true,
            conflict_policy: MacroConflictPolicy::PriorityOrder,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResolutionSeverity {
    Info,
    Warning,
    Error,
}

impl ResolutionSeverity {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "告警",
            Self::Error => "错误",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolutionIssue {
    pub severity: ResolutionSeverity,
    pub code: &'static str,
    pub target_id: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PluginResolutionStatus {
    MatchedExact,
    MatchedCompatible,
    MatchedFallback { fallback_id: PluginId },
    VersionTooOld { found: SemVer, required: SemVer },
    ChannelMismatch { found: u8, required: u8 },
    MissingRequired,
    MissingOptional,
}

impl PluginResolutionStatus {
    pub fn is_satisfied(&self) -> bool {
        matches!(
            self,
            Self::MatchedExact
                | Self::MatchedCompatible
                | Self::MatchedFallback { .. }
                | Self::MissingOptional
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedDependencyPlan {
    pub topo_order: Vec<String>,
    pub resolved_templates: BTreeSet<TemplateId>,
    pub resolved_chains: BTreeSet<ChainId>,
    pub resolved_plugins: BTreeMap<PluginId, PluginResolutionStatus>,
    pub missing_assets: Vec<AssetId>,
    pub total_asset_bytes: u64,
    pub max_depth_observed: usize,
    pub issues: Vec<ResolutionIssue>,
    pub is_ready: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ImportConflictStrategy {
    SkipExisting,
    OverwriteExisting,
    RenameOnConflict,
    FailOnConflict,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportAction {
    pub entity_kind: DependencyKind,
    pub source_id: String,
    pub target_id: String,
    pub status: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportPlan {
    pub bundle_id: BundleId,
    pub target_project_id: ProjectId,
    pub strategy: ImportConflictStrategy,
    pub actions: Vec<ImportAction>,
    pub conflict_count: usize,
    pub skipped_count: usize,
    pub renamed_count: usize,
    pub overwritten_count: usize,
    pub added_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundleDiff {
    pub added_templates: Vec<TemplateId>,
    pub removed_templates: Vec<TemplateId>,
    pub modified_templates: Vec<TemplateId>,
    pub added_chains: Vec<ChainId>,
    pub removed_chains: Vec<ChainId>,
    pub modified_chains: Vec<ChainId>,
    pub added_assets: Vec<AssetId>,
    pub removed_assets: Vec<AssetId>,
    pub changed_asset_digests: Vec<AssetId>,
}

impl BundleDiff {
    pub fn is_empty(&self) -> bool {
        self.added_templates.is_empty()
            && self.removed_templates.is_empty()
            && self.modified_templates.is_empty()
            && self.added_chains.is_empty()
            && self.removed_chains.is_empty()
            && self.modified_chains.is_empty()
            && self.added_assets.is_empty()
            && self.removed_assets.is_empty()
            && self.changed_asset_digests.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundleHealthReport {
    pub bundle_id: BundleId,
    pub template_count: usize,
    pub chain_count: usize,
    pub plugin_count: usize,
    pub asset_count: usize,
    pub edge_count: usize,
    pub total_asset_bytes: u64,
    pub checksum_valid: bool,
    pub macro_conflict_count: usize,
    pub error_count: usize,
    pub warning_count: usize,
    pub ready_for_export: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExportBundleManifest {
    pub bundle_id: BundleId,
    pub name: String,
    pub source_project_id: ProjectId,
    pub source_project_name: String,
    pub created_epoch_sec: u64,
    pub bundle_version: SemVer,
    pub min_daw_version: SemVer,
    pub templates: BTreeMap<TemplateId, TrackTemplateSpec>,
    pub chains: BTreeMap<ChainId, EffectChainSpec>,
    pub plugin_requirements: BTreeMap<PluginId, PluginRequirement>,
    pub assets: BTreeMap<AssetId, AssetManifestEntry>,
    pub edges: BTreeSet<DependencyEdge>,
    pub checksum: u64,
    pub notes: BTreeMap<String, String>,
}

impl ExportBundleManifest {
    pub fn new(
        bundle_id: BundleId,
        name: impl Into<String>,
        source_project_id: ProjectId,
        source_project_name: impl Into<String>,
        created_epoch_sec: u64,
        bundle_version: SemVer,
        min_daw_version: SemVer,
    ) -> Result<Self, BundleSpecError> {
        let valid_name = validate_name(&name.into(), "导出包名称")?;
        let valid_proj_name = validate_name(&source_project_name.into(), "源工程名称")?;
        Ok(Self {
            bundle_id,
            name: valid_name,
            source_project_id,
            source_project_name: valid_proj_name,
            created_epoch_sec,
            bundle_version,
            min_daw_version,
            templates: BTreeMap::new(),
            chains: BTreeMap::new(),
            plugin_requirements: BTreeMap::new(),
            assets: BTreeMap::new(),
            edges: BTreeSet::new(),
            checksum: 0,
            notes: BTreeMap::new(),
        })
    }

    pub fn add_template(&mut self, template: TrackTemplateSpec) -> Result<(), BundleSpecError> {
        template.validate()?;
        if self.templates.contains_key(&template.id) {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::DuplicateIdentifier,
                format!("导出包 {} 已存在轨道模板 {}", self.bundle_id, template.id),
            ));
        }
        self.templates.insert(template.id.clone(), template);
        Ok(())
    }

    pub fn add_chain(&mut self, chain: EffectChainSpec) -> Result<(), BundleSpecError> {
        chain.validate()?;
        if self.chains.contains_key(&chain.id) {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::DuplicateIdentifier,
                format!("导出包 {} 已存在效果链 {}", self.bundle_id, chain.id),
            ));
        }
        self.chains.insert(chain.id.clone(), chain);
        Ok(())
    }

    pub fn add_plugin_requirement(
        &mut self,
        req: PluginRequirement,
    ) -> Result<(), BundleSpecError> {
        req.validate()?;
        if self.plugin_requirements.contains_key(&req.id) {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::DuplicateIdentifier,
                format!("导出包 {} 已存在插件需求 {}", self.bundle_id, req.id),
            ));
        }
        self.plugin_requirements.insert(req.id.clone(), req);
        Ok(())
    }

    pub fn add_asset(&mut self, asset: AssetManifestEntry) -> Result<(), BundleSpecError> {
        asset.validate()?;
        if self.assets.contains_key(&asset.id) {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::DuplicateIdentifier,
                format!("导出包 {} 已存在资产 {}", self.bundle_id, asset.id),
            ));
        }
        self.assets.insert(asset.id.clone(), asset);
        Ok(())
    }

    pub fn add_edge(&mut self, edge: DependencyEdge) {
        self.edges.insert(edge);
    }

    pub fn rebuild_implicit_edges(&mut self) -> Result<usize, BundleSpecError> {
        let mut added = 0usize;
        let templates_snapshot: Vec<TrackTemplateSpec> = self.templates.values().cloned().collect();
        for tpl in templates_snapshot {
            if let Some(cid) = &tpl.chain_id {
                let edge = DependencyEdge::new(
                    tpl.id.as_str(),
                    cid.as_str(),
                    DependencyKind::EffectChain,
                    false,
                )?;
                if self.edges.insert(edge) {
                    added += 1;
                }
            }
            for send in &tpl.sends {
                if let Some(target_tid) = &send.target_template_id {
                    let edge = DependencyEdge::new(
                        tpl.id.as_str(),
                        target_tid.as_str(),
                        DependencyKind::SendTarget,
                        false,
                    )?;
                    if self.edges.insert(edge) {
                        added += 1;
                    }
                }
            }
        }
        let chains_snapshot: Vec<EffectChainSpec> = self.chains.values().cloned().collect();
        for chain in chains_snapshot {
            for slot in &chain.slots {
                let plugin_edge = DependencyEdge::new(
                    chain.id.as_str(),
                    slot.plugin_id.as_str(),
                    DependencyKind::Plugin,
                    slot.bypassed,
                )?;
                if self.edges.insert(plugin_edge) {
                    added += 1;
                }
                if let Some(sc_tid) = &slot.sidechain_source {
                    let sc_edge = DependencyEdge::new(
                        chain.id.as_str(),
                        sc_tid.as_str(),
                        DependencyKind::SidechainSource,
                        true,
                    )?;
                    if self.edges.insert(sc_edge) {
                        added += 1;
                    }
                }
            }
        }
        let plugins_snapshot: Vec<PluginRequirement> =
            self.plugin_requirements.values().cloned().collect();
        for req in plugins_snapshot {
            if let Some(fb) = &req.fallback_plugin_id {
                let fb_edge = DependencyEdge::new(
                    req.id.as_str(),
                    fb.as_str(),
                    DependencyKind::FallbackPlugin,
                    true,
                )?;
                if self.edges.insert(fb_edge) {
                    added += 1;
                }
            }
        }
        Ok(added)
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        h = fnv1a_update_str(h, self.bundle_id.as_str());
        h = fnv1a_update_str(h, &self.name);
        h = fnv1a_update_str(h, self.source_project_id.as_str());
        h = fnv1a_update_str(h, &self.source_project_name);
        h = fnv1a_update_u64(h, self.created_epoch_sec);
        h = fnv1a_update_u64(h, u64::from(self.bundle_version.major));
        h = fnv1a_update_u64(h, u64::from(self.bundle_version.minor));
        h = fnv1a_update_u64(h, u64::from(self.bundle_version.patch));
        h = fnv1a_update_u64(h, u64::from(self.min_daw_version.major));
        h = fnv1a_update_u64(h, u64::from(self.min_daw_version.minor));
        h = fnv1a_update_u64(h, u64::from(self.min_daw_version.patch));
        for (tid, tpl) in &self.templates {
            h = fnv1a_update_str(h, tid.as_str());
            h = fnv1a_update_u64(h, tpl.fingerprint());
        }
        for (cid, chain) in &self.chains {
            h = fnv1a_update_str(h, cid.as_str());
            h = fnv1a_update_u64(h, chain.fingerprint());
        }
        for (pid, req) in &self.plugin_requirements {
            h = fnv1a_update_str(h, pid.as_str());
            h = fnv1a_update_str(h, req.format.as_str());
            h = fnv1a_update_u64(h, u64::from(req.min_version.major));
            h = fnv1a_update_u64(h, u64::from(req.min_version.minor));
            h = fnv1a_update_u64(h, u64::from(req.min_version.patch));
            h = fnv1a_update_u64(h, u64::from(req.required_channels));
        }
        for (aid, entry) in &self.assets {
            h = fnv1a_update_str(h, aid.as_str());
            h = fnv1a_update_str(h, entry.kind.as_str());
            h = fnv1a_update_str(h, &entry.relative_path);
            h = fnv1a_update_u64(h, entry.size_bytes);
            h = fnv1a_update_u64(h, entry.digest);
            h = fnv1a_update_u64(h, u64::from(entry.required));
        }
        for edge in &self.edges {
            h = fnv1a_update_str(h, &edge.from_id);
            h = fnv1a_update_str(h, &edge.to_id);
            h = fnv1a_update_str(h, edge.kind.as_str());
            h = fnv1a_update_u64(h, u64::from(edge.optional));
        }
        for (k, v) in &self.notes {
            h = fnv1a_update_str(h, k);
            h = fnv1a_update_str(h, v);
        }
        h
    }

    pub fn seal(&mut self) -> u64 {
        let sum = self.compute_checksum();
        self.checksum = sum;
        sum
    }

    pub fn verify_checksum(&self) -> bool {
        self.checksum != 0 && self.checksum == self.compute_checksum()
    }

    pub fn total_asset_bytes(&self, include_optional: bool) -> u64 {
        self.assets
            .values()
            .filter(|a| include_optional || a.required)
            .fold(0u64, |acc, a| acc.saturating_add(a.size_bytes))
    }

    pub fn resolve_dependencies(
        &self,
        env: &HostEnvironment,
        policy: &ExportBundlePolicy,
    ) -> Result<ResolvedDependencyPlan, BundleSpecError> {
        let mut issues = Vec::new();
        if policy.require_checksum_verification && !self.verify_checksum() {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::ChecksumMismatch,
                format!("导出包 {} 校验和验证失败", self.bundle_id),
            ));
        }
        if !env.daw_version.is_at_least(self.min_daw_version) {
            issues.push(ResolutionIssue {
                severity: ResolutionSeverity::Error,
                code: "DAW_VERSION_TOO_OLD",
                target_id: env.host_id.clone(),
                message: format!(
                    "宿主版本 {} 低于导出包要求的最低版本 {}",
                    env.daw_version, self.min_daw_version
                ),
            });
        }
        let total_bytes = self.total_asset_bytes(policy.include_optional_assets);
        if total_bytes > policy.max_total_bytes {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::QuotaExceeded,
                format!(
                    "导出包资产总量 {total_bytes} 字节超出策略上限 {}",
                    policy.max_total_bytes
                ),
            ));
        }
        if env.max_bundle_bytes > 0 && total_bytes > env.max_bundle_bytes {
            issues.push(ResolutionIssue {
                severity: ResolutionSeverity::Error,
                code: "HOST_QUOTA_EXCEEDED",
                target_id: env.host_id.clone(),
                message: format!(
                    "导出包资产总量 {total_bytes} 字节超出宿主接收上限 {}",
                    env.max_bundle_bytes
                ),
            });
        }
        for (aid, entry) in &self.assets {
            entry.validate()?;
            if let Some(src_proj) = &entry.source_project_id
                && src_proj != &self.source_project_id
                && !policy.allow_cross_project_refs
            {
                return Err(BundleSpecError::new(
                    BundleSpecErrorKind::CrossProjectBlocked,
                    format!("策略禁止跨工程引用资产 {aid}（来自工程 {src_proj}）"),
                ));
            }
        }
        let mut resolved_templates = BTreeSet::new();
        for (tid, tpl) in &self.templates {
            tpl.validate()?;
            resolved_templates.insert(tid.clone());
            if let Some(cid) = &tpl.chain_id
                && !self.chains.contains_key(cid)
            {
                issues.push(ResolutionIssue {
                    severity: ResolutionSeverity::Error,
                    code: "MISSING_CHAIN",
                    target_id: cid.to_string(),
                    message: format!("轨道模板 {tid} 引用的效果链 {cid} 不存在"),
                });
            }
            for send in &tpl.sends {
                if let Some(target_tid) = &send.target_template_id {
                    if let Some(target_tpl) = self.templates.get(target_tid) {
                        if !tpl.layout.can_feed(target_tpl.layout) {
                            issues.push(ResolutionIssue {
                                severity: ResolutionSeverity::Warning,
                                code: "LAYOUT_MISMATCH",
                                target_id: format!("{tid}->{target_tid}"),
                                message: format!(
                                    "发送端声道布局 {} 与目标 {} 不完全匹配",
                                    tpl.layout.as_str(),
                                    target_tpl.layout.as_str()
                                ),
                            });
                        }
                    } else {
                        issues.push(ResolutionIssue {
                            severity: ResolutionSeverity::Error,
                            code: "MISSING_SEND_TARGET",
                            target_id: target_tid.to_string(),
                            message: format!("轨道模板 {tid} 的发送目标模板 {target_tid} 不存在"),
                        });
                    }
                }
            }
        }
        let mut resolved_chains = BTreeSet::new();
        for (cid, chain) in &self.chains {
            chain.validate()?;
            resolved_chains.insert(cid.clone());
            let _ = chain.evaluate_macros(policy.conflict_policy)?;
            for slot in &chain.slots {
                if !self.plugin_requirements.contains_key(&slot.plugin_id) {
                    issues.push(ResolutionIssue {
                        severity: ResolutionSeverity::Error,
                        code: "UNDECLARED_PLUGIN",
                        target_id: slot.plugin_id.to_string(),
                        message: format!(
                            "效果链 {cid} 槽位 {} 使用的插件 {} 未在依赖清单中声明",
                            slot.slot_id, slot.plugin_id
                        ),
                    });
                }
                if let Some(sc_tid) = &slot.sidechain_source
                    && !self.templates.contains_key(sc_tid)
                {
                    issues.push(ResolutionIssue {
                        severity: ResolutionSeverity::Warning,
                        code: "MISSING_SIDECHAIN_SOURCE",
                        target_id: sc_tid.to_string(),
                        message: format!(
                            "效果链 {cid} 槽位 {} 的侧链源模板 {sc_tid} 未包含在导出包内",
                            slot.slot_id
                        ),
                    });
                }
            }
        }
        let mut resolved_plugins = BTreeMap::new();
        for (pid, req) in &self.plugin_requirements {
            req.validate()?;
            let status = self.evaluate_plugin_requirement(req, env, policy);
            if !status.is_satisfied() {
                issues.push(ResolutionIssue {
                    severity: ResolutionSeverity::Error,
                    code: "PLUGIN_UNRESOLVED",
                    target_id: pid.to_string(),
                    message: format!("插件需求 {pid} ({}) 在目标宿主上未满足", req.name),
                });
            } else if matches!(status, PluginResolutionStatus::MatchedFallback { .. }) {
                issues.push(ResolutionIssue {
                    severity: ResolutionSeverity::Warning,
                    code: "PLUGIN_FALLBACK_USED",
                    target_id: pid.to_string(),
                    message: format!("插件 {pid} 将使用备用插件替代加载"),
                });
            } else if matches!(status, PluginResolutionStatus::MissingOptional) {
                issues.push(ResolutionIssue {
                    severity: ResolutionSeverity::Warning,
                    code: "OPTIONAL_PLUGIN_MISSING",
                    target_id: pid.to_string(),
                    message: format!("可选插件 {pid} 在目标宿主上缺失"),
                });
            }
            resolved_plugins.insert(pid.clone(), status);
        }
        let mut missing_assets = Vec::new();
        for (aid, entry) in &self.assets {
            if !entry.required && !policy.include_optional_assets {
                continue;
            }
            match env.available_assets.get(aid) {
                Some(host_digest) => {
                    if *host_digest != entry.digest {
                        issues.push(ResolutionIssue {
                            severity: ResolutionSeverity::Error,
                            code: "ASSET_DIGEST_MISMATCH",
                            target_id: aid.to_string(),
                            message: format!("宿主资产 {aid} 摘要与导出包清单不一致"),
                        });
                    }
                }
                None => {
                    missing_assets.push(aid.clone());
                    let sev = if entry.required || !env.allow_missing_optional {
                        ResolutionSeverity::Error
                    } else {
                        ResolutionSeverity::Warning
                    };
                    issues.push(ResolutionIssue {
                        severity: sev,
                        code: "ASSET_MISSING",
                        target_id: aid.to_string(),
                        message: format!("目标宿主缺少资产 {aid} ({})", entry.relative_path),
                    });
                }
            }
        }
        let (topo_order, max_depth_observed) =
            self.compute_topo_order(policy.max_dependency_depth)?;
        let has_error = issues
            .iter()
            .any(|item| item.severity == ResolutionSeverity::Error);
        Ok(ResolvedDependencyPlan {
            topo_order,
            resolved_templates,
            resolved_chains,
            resolved_plugins,
            missing_assets,
            total_asset_bytes: total_bytes,
            max_depth_observed,
            issues,
            is_ready: !has_error,
        })
    }

    fn evaluate_plugin_requirement(
        &self,
        req: &PluginRequirement,
        env: &HostEnvironment,
        policy: &ExportBundlePolicy,
    ) -> PluginResolutionStatus {
        if let Some(info) = env.installed_plugins.get(&req.id) {
            if info.max_channels < req.required_channels {
                return PluginResolutionStatus::ChannelMismatch {
                    found: info.max_channels,
                    required: req.required_channels,
                };
            }
            if info.format != req.format
                && !(req.allow_format_fallback && env.allow_format_fallback)
            {
                return PluginResolutionStatus::MissingRequired;
            }
            if policy.strict_version_match {
                if info.version == req.recommended_version {
                    return PluginResolutionStatus::MatchedExact;
                }
                return PluginResolutionStatus::VersionTooOld {
                    found: info.version,
                    required: req.recommended_version,
                };
            }
            if !info.version.is_compatible_with(req.min_version) {
                return PluginResolutionStatus::VersionTooOld {
                    found: info.version,
                    required: req.min_version,
                };
            }
            if info.version == req.recommended_version {
                return PluginResolutionStatus::MatchedExact;
            }
            return PluginResolutionStatus::MatchedCompatible;
        }
        if let Some(fb_id) = &req.fallback_plugin_id
            && let Some(fb_info) = env.installed_plugins.get(fb_id)
            && fb_info.max_channels >= req.required_channels
        {
            return PluginResolutionStatus::MatchedFallback {
                fallback_id: fb_id.clone(),
            };
        }
        let only_bypassed = !self
            .chains
            .values()
            .any(|c| c.slots.iter().any(|s| s.plugin_id == req.id && !s.bypassed));
        if only_bypassed && env.allow_missing_optional {
            PluginResolutionStatus::MissingOptional
        } else {
            PluginResolutionStatus::MissingRequired
        }
    }

    pub fn compute_topo_order(
        &self,
        max_depth: usize,
    ) -> Result<(Vec<String>, usize), BundleSpecError> {
        let mut nodes = BTreeSet::new();
        for tid in self.templates.keys() {
            nodes.insert(tid.as_str().to_string());
        }
        for cid in self.chains.keys() {
            nodes.insert(cid.as_str().to_string());
        }
        for pid in self.plugin_requirements.keys() {
            nodes.insert(pid.as_str().to_string());
        }
        for aid in self.assets.keys() {
            nodes.insert(aid.as_str().to_string());
        }
        for edge in &self.edges {
            nodes.insert(edge.from_id.clone());
            nodes.insert(edge.to_id.clone());
        }
        let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
        let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for node in &nodes {
            indegree.insert(node.clone(), 0);
            adjacency.insert(node.clone(), BTreeSet::new());
        }
        for edge in &self.edges {
            let entry = adjacency.entry(edge.to_id.clone()).or_default();
            if entry.insert(edge.from_id.clone()) {
                let deg = indegree.entry(edge.from_id.clone()).or_insert(0);
                *deg += 1;
            }
        }
        let mut queue = VecDeque::new();
        let mut depth_map: BTreeMap<String, usize> = BTreeMap::new();
        for (node, deg) in &indegree {
            if *deg == 0 {
                queue.push_back(node.clone());
                depth_map.insert(node.clone(), 0);
            }
        }
        let mut order = Vec::with_capacity(nodes.len());
        let mut max_depth_observed = 0usize;
        while let Some(curr) = queue.pop_front() {
            let curr_depth = depth_map.get(&curr).copied().unwrap_or(0);
            if curr_depth > max_depth_observed {
                max_depth_observed = curr_depth;
            }
            if curr_depth > max_depth {
                return Err(BundleSpecError::new(
                    BundleSpecErrorKind::DepthExceeded,
                    format!("依赖节点 {curr} 深度 {curr_depth} 超出上限 {max_depth}"),
                ));
            }
            order.push(curr.clone());
            if let Some(neighbors) = adjacency.get(&curr) {
                for next in neighbors {
                    let next_depth = curr_depth + 1;
                    let slot = depth_map.entry(next.clone()).or_insert(0);
                    if next_depth > *slot {
                        *slot = next_depth;
                    }
                    if let Some(deg) = indegree.get_mut(next) {
                        *deg -= 1;
                        if *deg == 0 {
                            queue.push_back(next.clone());
                        }
                    }
                }
            }
        }
        if order.len() != nodes.len() {
            let stuck: Vec<String> = indegree
                .iter()
                .filter(|(_, d)| **d > 0)
                .map(|(n, _)| n.clone())
                .collect();
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::CycleDetected,
                format!("检测到循环依赖，涉及节点: {}", stuck.join(", ")),
            ));
        }
        Ok((order, max_depth_observed))
    }

    pub fn extract_subbundle(
        &self,
        sub_bundle_id: BundleId,
        sub_name: impl Into<String>,
        roots: &[TemplateId],
    ) -> Result<Self, BundleSpecError> {
        let mut sub = Self::new(
            sub_bundle_id,
            sub_name,
            self.source_project_id.clone(),
            self.source_project_name.clone(),
            self.created_epoch_sec,
            self.bundle_version,
            self.min_daw_version,
        )?;
        let mut tpl_queue = VecDeque::new();
        let mut visited_tpls = BTreeSet::new();
        for rid in roots {
            if !self.templates.contains_key(rid) {
                return Err(BundleSpecError::new(
                    BundleSpecErrorKind::MissingReference,
                    format!("子包根模板 {rid} 不存在于源导出包"),
                ));
            }
            if visited_tpls.insert(rid.clone()) {
                tpl_queue.push_back(rid.clone());
            }
        }
        let mut needed_chains = BTreeSet::new();
        let mut needed_plugins = BTreeSet::new();
        while let Some(tid) = tpl_queue.pop_front() {
            if let Some(tpl) = self.templates.get(&tid) {
                if let Some(cid) = &tpl.chain_id {
                    needed_chains.insert(cid.clone());
                }
                for send in &tpl.sends {
                    if let Some(target_tid) = &send.target_template_id
                        && self.templates.contains_key(target_tid)
                        && visited_tpls.insert(target_tid.clone())
                    {
                        tpl_queue.push_back(target_tid.clone());
                    }
                }
                sub.templates.insert(tid, tpl.clone());
            }
        }
        for cid in needed_chains {
            if let Some(chain) = self.chains.get(&cid) {
                for slot in &chain.slots {
                    needed_plugins.insert(slot.plugin_id.clone());
                    if let Some(sc_tid) = &slot.sidechain_source
                        && self.templates.contains_key(sc_tid)
                        && !sub.templates.contains_key(sc_tid)
                    {
                        if let Some(sc_tpl) = self.templates.get(sc_tid) {
                            sub.templates.insert(sc_tid.clone(), sc_tpl.clone());
                        }
                    }
                }
                sub.chains.insert(cid, chain.clone());
            }
        }
        let mut plugin_queue: VecDeque<PluginId> = needed_plugins.into_iter().collect();
        let mut visited_plugins = BTreeSet::new();
        while let Some(pid) = plugin_queue.pop_front() {
            if !visited_plugins.insert(pid.clone()) {
                continue;
            }
            if let Some(req) = self.plugin_requirements.get(&pid) {
                if let Some(fb) = &req.fallback_plugin_id {
                    plugin_queue.push_back(fb.clone());
                }
                sub.plugin_requirements.insert(pid, req.clone());
            }
        }
        let mut retained_nodes = BTreeSet::new();
        for tid in sub.templates.keys() {
            retained_nodes.insert(tid.as_str().to_string());
        }
        for cid in sub.chains.keys() {
            retained_nodes.insert(cid.as_str().to_string());
        }
        for pid in sub.plugin_requirements.keys() {
            retained_nodes.insert(pid.as_str().to_string());
        }
        for edge in &self.edges {
            if retained_nodes.contains(&edge.from_id) && edge.kind == DependencyKind::Asset {
                if let Ok(aid) = AssetId::new(&edge.to_id)
                    && let Some(entry) = self.assets.get(&aid)
                {
                    sub.assets.insert(aid, entry.clone());
                    sub.edges.insert(edge.clone());
                }
            }
        }
        sub.rebuild_implicit_edges()?;
        sub.seal();
        Ok(sub)
    }

    pub fn plan_import(
        &self,
        target_project_id: ProjectId,
        existing_templates: &BTreeSet<TemplateId>,
        existing_chains: &BTreeSet<ChainId>,
        existing_assets: &BTreeSet<AssetId>,
        strategy: ImportConflictStrategy,
    ) -> Result<ImportPlan, BundleSpecError> {
        let mut actions = Vec::new();
        let mut conflict_count = 0usize;
        let mut skipped_count = 0usize;
        let mut renamed_count = 0usize;
        let mut overwritten_count = 0usize;
        let mut added_count = 0usize;
        let mut push_action =
            |kind: DependencyKind, src: &str, exists: bool| -> Result<(), BundleSpecError> {
                if !exists {
                    added_count += 1;
                    actions.push(ImportAction {
                        entity_kind: kind,
                        source_id: src.to_string(),
                        target_id: src.to_string(),
                        status: "新增",
                    });
                    return Ok(());
                }
                conflict_count += 1;
                match strategy {
                    ImportConflictStrategy::FailOnConflict => Err(BundleSpecError::new(
                        BundleSpecErrorKind::ImportConflict,
                        format!("目标工程 {target_project_id} 已存在对象 {src}"),
                    )),
                    ImportConflictStrategy::SkipExisting => {
                        skipped_count += 1;
                        actions.push(ImportAction {
                            entity_kind: kind,
                            source_id: src.to_string(),
                            target_id: src.to_string(),
                            status: "跳过",
                        });
                        Ok(())
                    }
                    ImportConflictStrategy::OverwriteExisting => {
                        overwritten_count += 1;
                        actions.push(ImportAction {
                            entity_kind: kind,
                            source_id: src.to_string(),
                            target_id: src.to_string(),
                            status: "覆盖",
                        });
                        Ok(())
                    }
                    ImportConflictStrategy::RenameOnConflict => {
                        renamed_count += 1;
                        let renamed = format!("{src}_imp_{}", target_project_id.as_str());
                        actions.push(ImportAction {
                            entity_kind: kind,
                            source_id: src.to_string(),
                            target_id: renamed,
                            status: "重命名导入",
                        });
                        Ok(())
                    }
                }
            };
        for tid in self.templates.keys() {
            push_action(
                DependencyKind::TrackTemplate,
                tid.as_str(),
                existing_templates.contains(tid),
            )?;
        }
        for cid in self.chains.keys() {
            push_action(
                DependencyKind::EffectChain,
                cid.as_str(),
                existing_chains.contains(cid),
            )?;
        }
        for aid in self.assets.keys() {
            push_action(
                DependencyKind::Asset,
                aid.as_str(),
                existing_assets.contains(aid),
            )?;
        }
        Ok(ImportPlan {
            bundle_id: self.bundle_id.clone(),
            target_project_id,
            strategy,
            actions,
            conflict_count,
            skipped_count,
            renamed_count,
            overwritten_count,
            added_count,
        })
    }

    pub fn diff_against(&self, other: &ExportBundleManifest) -> BundleDiff {
        let mut added_templates = Vec::new();
        let mut removed_templates = Vec::new();
        let mut modified_templates = Vec::new();
        for (tid, tpl) in &self.templates {
            match other.templates.get(tid) {
                None => removed_templates.push(tid.clone()),
                Some(o_tpl) if tpl.fingerprint() != o_tpl.fingerprint() => {
                    modified_templates.push(tid.clone())
                }
                _ => {}
            }
        }
        for tid in other.templates.keys() {
            if !self.templates.contains_key(tid) {
                added_templates.push(tid.clone());
            }
        }
        let mut added_chains = Vec::new();
        let mut removed_chains = Vec::new();
        let mut modified_chains = Vec::new();
        for (cid, chain) in &self.chains {
            match other.chains.get(cid) {
                None => removed_chains.push(cid.clone()),
                Some(o_chain) if chain.fingerprint() != o_chain.fingerprint() => {
                    modified_chains.push(cid.clone())
                }
                _ => {}
            }
        }
        for cid in other.chains.keys() {
            if !self.chains.contains_key(cid) {
                added_chains.push(cid.clone());
            }
        }
        let mut added_assets = Vec::new();
        let mut removed_assets = Vec::new();
        let mut changed_asset_digests = Vec::new();
        for (aid, entry) in &self.assets {
            match other.assets.get(aid) {
                None => removed_assets.push(aid.clone()),
                Some(o_entry) if entry.digest != o_entry.digest => {
                    changed_asset_digests.push(aid.clone())
                }
                _ => {}
            }
        }
        for aid in other.assets.keys() {
            if !self.assets.contains_key(aid) {
                added_assets.push(aid.clone());
            }
        }
        BundleDiff {
            added_templates,
            removed_templates,
            modified_templates,
            added_chains,
            removed_chains,
            modified_chains,
            added_assets,
            removed_assets,
            changed_asset_digests,
        }
    }

    pub fn health_report(&self, policy: &ExportBundlePolicy) -> BundleHealthReport {
        let mut error_count = 0usize;
        let mut warning_count = 0usize;
        let mut macro_conflict_count = 0usize;
        let checksum_valid = self.verify_checksum();
        if !checksum_valid {
            error_count += 1;
        }
        if self
            .compute_topo_order(policy.max_dependency_depth)
            .is_err()
        {
            error_count += 1;
        }
        for tpl in self.templates.values() {
            if tpl.validate().is_err() {
                error_count += 1;
            }
            if let Some(cid) = &tpl.chain_id
                && !self.chains.contains_key(cid)
            {
                error_count += 1;
            }
        }
        for chain in self.chains.values() {
            if chain.validate().is_err() {
                error_count += 1;
            }
            match chain.evaluate_macros(policy.conflict_policy) {
                Ok(eval) => {
                    macro_conflict_count += eval.conflicts.len();
                    if !eval.conflicts.is_empty() {
                        warning_count += eval.conflicts.len();
                    }
                }
                Err(_) => {
                    error_count += 1;
                    macro_conflict_count += 1;
                }
            }
            for slot in &chain.slots {
                if !self.plugin_requirements.contains_key(&slot.plugin_id) {
                    error_count += 1;
                }
            }
        }
        for asset in self.assets.values() {
            if asset.validate().is_err() {
                error_count += 1;
            }
            if !asset.required && !policy.include_optional_assets {
                warning_count += 1;
            }
        }
        let total_asset_bytes = self.total_asset_bytes(policy.include_optional_assets);
        if total_asset_bytes > policy.max_total_bytes {
            error_count += 1;
        }
        BundleHealthReport {
            bundle_id: self.bundle_id.clone(),
            template_count: self.templates.len(),
            chain_count: self.chains.len(),
            plugin_count: self.plugin_requirements.len(),
            asset_count: self.assets.len(),
            edge_count: self.edges.len(),
            total_asset_bytes,
            checksum_valid,
            macro_conflict_count,
            error_count,
            warning_count,
            ready_for_export: error_count == 0,
        }
    }

    pub fn encode_summary_manifest(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "{MANIFEST_MAGIC}|id={}|name={}|src_id={}|src_name={}|ts={}|bver={}|min_daw={}|sum={}",
            sanitize_manifest_field(self.bundle_id.as_str()),
            sanitize_manifest_field(&self.name),
            sanitize_manifest_field(self.source_project_id.as_str()),
            sanitize_manifest_field(&self.source_project_name),
            self.created_epoch_sec,
            self.bundle_version,
            self.min_daw_version,
            format_hex_u64(self.checksum),
        ));
        for req in self.plugin_requirements.values() {
            lines.push(format!(
                "PLUGIN|id={}|name={}|vendor={}|fmt={}|min={}|rec={}|ch={}|fb_fmt={}|fb_id={}|state={}|hint={}",
                sanitize_manifest_field(req.id.as_str()),
                sanitize_manifest_field(&req.name),
                sanitize_manifest_field(&req.vendor),
                req.format.as_str(),
                req.min_version,
                req.recommended_version,
                req.required_channels,
                u8::from(req.allow_format_fallback),
                req.fallback_plugin_id
                    .as_ref()
                    .map(|p| sanitize_manifest_field(p.as_str()))
                    .unwrap_or_default(),
                u8::from(req.supports_state_blob),
                sanitize_manifest_field(&req.sha256_hint),
            ));
        }
        for entry in self.assets.values() {
            lines.push(format!(
                "ASSET|id={}|kind={}|path={}|size={}|digest={}|req={}|src={}|mime={}",
                sanitize_manifest_field(entry.id.as_str()),
                entry.kind.as_str(),
                sanitize_manifest_field(&entry.relative_path),
                entry.size_bytes,
                format_hex_u64(entry.digest),
                u8::from(entry.required),
                entry
                    .source_project_id
                    .as_ref()
                    .map(|p| sanitize_manifest_field(p.as_str()))
                    .unwrap_or_default(),
                sanitize_manifest_field(&entry.mime_hint),
            ));
        }
        for edge in &self.edges {
            lines.push(format!(
                "EDGE|from={}|to={}|kind={}|opt={}",
                sanitize_manifest_field(&edge.from_id),
                sanitize_manifest_field(&edge.to_id),
                edge.kind.as_str(),
                u8::from(edge.optional),
            ));
        }
        for (k, v) in &self.notes {
            lines.push(format!(
                "NOTE|k={}|v={}",
                sanitize_manifest_field(k),
                sanitize_manifest_field(v),
            ));
        }
        lines.join("\n")
    }
}

fn parse_kv_fields(parts: &[&str]) -> Result<BTreeMap<String, String>, BundleSpecError> {
    let mut map = BTreeMap::new();
    for part in parts {
        let Some((k, v)) = part.split_once('=') else {
            return Err(BundleSpecError::new(
                BundleSpecErrorKind::FormatError,
                format!("清单字段缺少等号分隔符: {part}"),
            ));
        };
        map.insert(k.to_string(), unescape_manifest_field(v)?);
    }
    Ok(map)
}

fn require_field<'a>(
    fields: &'a BTreeMap<String, String>,
    key: &str,
) -> Result<&'a str, BundleSpecError> {
    fields.get(key).map(|s| s.as_str()).ok_or_else(|| {
        BundleSpecError::new(
            BundleSpecErrorKind::FormatError,
            format!("清单记录缺少必需字段: {key}"),
        )
    })
}

pub fn decode_summary_manifest(text: &str) -> Result<ExportBundleManifest, BundleSpecError> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header_line = lines
        .next()
        .ok_or_else(|| BundleSpecError::new(BundleSpecErrorKind::FormatError, "清单文本为空"))?;
    let header_parts: Vec<&str> = header_line.split('|').collect();
    if header_parts.is_empty() || header_parts[0] != MANIFEST_MAGIC {
        return Err(BundleSpecError::new(
            BundleSpecErrorKind::FormatError,
            "清单魔数头不匹配",
        ));
    }
    let hf = parse_kv_fields(&header_parts[1..])?;
    let bundle_id = BundleId::new(require_field(&hf, "id")?)?;
    let name = require_field(&hf, "name")?;
    let source_project_id = ProjectId::new(require_field(&hf, "src_id")?)?;
    let source_project_name = require_field(&hf, "src_name")?;
    let created_epoch_sec = require_field(&hf, "ts")?.parse::<u64>().map_err(|_| {
        BundleSpecError::new(BundleSpecErrorKind::FormatError, "时间戳字段格式非法")
    })?;
    let bundle_version = SemVer::parse(require_field(&hf, "bver")?)?;
    let min_daw_version = SemVer::parse(require_field(&hf, "min_daw")?)?;
    let checksum = parse_hex_u64(require_field(&hf, "sum")?)?;
    let mut manifest = ExportBundleManifest::new(
        bundle_id,
        name,
        source_project_id,
        source_project_name,
        created_epoch_sec,
        bundle_version,
        min_daw_version,
    )?;
    manifest.checksum = checksum;
    for line in lines {
        let parts: Vec<&str> = line.split('|').collect();
        if parts.is_empty() {
            continue;
        }
        let fields = parse_kv_fields(&parts[1..])?;
        match parts[0] {
            "PLUGIN" => {
                let fb_raw = require_field(&fields, "fb_id")?;
                let fallback_plugin_id = if fb_raw.is_empty() {
                    None
                } else {
                    Some(PluginId::new(fb_raw)?)
                };
                let req = PluginRequirement {
                    id: PluginId::new(require_field(&fields, "id")?)?,
                    name: require_field(&fields, "name")?.to_string(),
                    vendor: require_field(&fields, "vendor")?.to_string(),
                    format: PluginFormat::parse(require_field(&fields, "fmt")?)?,
                    min_version: SemVer::parse(require_field(&fields, "min")?)?,
                    recommended_version: SemVer::parse(require_field(&fields, "rec")?)?,
                    required_channels: require_field(&fields, "ch")?.parse::<u8>().map_err(
                        |_| {
                            BundleSpecError::new(
                                BundleSpecErrorKind::FormatError,
                                "插件通道数字段非法",
                            )
                        },
                    )?,
                    allow_format_fallback: require_field(&fields, "fb_fmt")? == "1",
                    fallback_plugin_id,
                    supports_state_blob: require_field(&fields, "state")? == "1",
                    sha256_hint: require_field(&fields, "hint")?.to_string(),
                };
                manifest.add_plugin_requirement(req)?;
            }
            "ASSET" => {
                let src_raw = require_field(&fields, "src")?;
                let source_project_id = if src_raw.is_empty() {
                    None
                } else {
                    Some(ProjectId::new(src_raw)?)
                };
                let entry = AssetManifestEntry {
                    id: AssetId::new(require_field(&fields, "id")?)?,
                    kind: AssetKind::parse(require_field(&fields, "kind")?)?,
                    relative_path: require_field(&fields, "path")?.to_string(),
                    size_bytes: require_field(&fields, "size")?
                        .parse::<u64>()
                        .map_err(|_| {
                            BundleSpecError::new(
                                BundleSpecErrorKind::FormatError,
                                "资产大小字段非法",
                            )
                        })?,
                    digest: parse_hex_u64(require_field(&fields, "digest")?)?,
                    required: require_field(&fields, "req")? == "1",
                    source_project_id,
                    mime_hint: require_field(&fields, "mime")?.to_string(),
                };
                manifest.add_asset(entry)?;
            }
            "EDGE" => {
                let edge = DependencyEdge::new(
                    require_field(&fields, "from")?,
                    require_field(&fields, "to")?,
                    DependencyKind::parse(require_field(&fields, "kind")?)?,
                    require_field(&fields, "opt")? == "1",
                )?;
                manifest.add_edge(edge);
            }
            "NOTE" => {
                manifest.notes.insert(
                    require_field(&fields, "k")?.to_string(),
                    require_field(&fields, "v")?.to_string(),
                );
            }
            other => {
                return Err(BundleSpecError::new(
                    BundleSpecErrorKind::FormatError,
                    format!("未知清单记录类型: {other}"),
                ));
            }
        }
    }
    Ok(manifest)
}
