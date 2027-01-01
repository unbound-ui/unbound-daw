use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

const SCHEMA_VERSION_V1: u32 = 1;
const FORMAT_HEADER: &str = "unbound-daw-midi-mapping-profile-v1";
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MAX_ENTRY_COUNT: usize = 512;
const MAX_TEXT_LEN: usize = 128;
const MAX_TOLERANCE: f64 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiChannelScope {
    Omni,
    Channel(u8),
}

impl MidiChannelScope {
    pub fn as_code(self) -> String {
        match self {
            Self::Omni => String::from("omni"),
            Self::Channel(ch) => format!("ch{ch}"),
        }
    }

    pub fn parse_code(raw: &str) -> Result<Self, ProfileError> {
        if raw == "omni" {
            return Ok(Self::Omni);
        }
        if let Some(rest) = raw.strip_prefix("ch") {
            let num = rest
                .parse::<u8>()
                .map_err(|_| ProfileError::InvalidChannel(raw.to_string()))?;
            if (1..=16).contains(&num) {
                return Ok(Self::Channel(num));
            }
        }
        Err(ProfileError::InvalidChannel(raw.to_string()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CcResolution {
    SevenBit,
    FourteenBit,
}

impl CcResolution {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::SevenBit => "7bit",
            Self::FourteenBit => "14bit",
        }
    }

    pub fn parse_code(raw: &str) -> Result<Self, ProfileError> {
        match raw {
            "7bit" => Ok(Self::SevenBit),
            "14bit" => Ok(Self::FourteenBit),
            _ => Err(ProfileError::InvalidFieldValue {
                field: String::from("resolution"),
                value: raw.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResponseCurve {
    Linear,
    Logarithmic,
    Exponential,
    Step,
    Toggle,
}

impl ResponseCurve {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Logarithmic => "logarithmic",
            Self::Exponential => "exponential",
            Self::Step => "step",
            Self::Toggle => "toggle",
        }
    }

    pub fn parse_code(raw: &str) -> Result<Self, ProfileError> {
        match raw {
            "linear" => Ok(Self::Linear),
            "logarithmic" => Ok(Self::Logarithmic),
            "exponential" => Ok(Self::Exponential),
            "step" => Ok(Self::Step),
            "toggle" => Ok(Self::Toggle),
            _ => Err(ProfileError::InvalidFieldValue {
                field: String::from("curve"),
                value: raw.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TakeoverMode {
    Jump,
    Pickup,
    Scale,
}

impl TakeoverMode {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Jump => "jump",
            Self::Pickup => "pickup",
            Self::Scale => "scale",
        }
    }

    pub fn parse_code(raw: &str) -> Result<Self, ProfileError> {
        match raw {
            "jump" => Ok(Self::Jump),
            "pickup" => Ok(Self::Pickup),
            "scale" => Ok(Self::Scale),
            _ => Err(ProfileError::InvalidFieldValue {
                field: String::from("takeover"),
                value: raw.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictStrategy {
    Reject,
    KeepExisting,
    Overwrite,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiCcMappingEntry {
    pub entry_id: String,
    pub channel_scope: MidiChannelScope,
    pub cc_number: u8,
    pub resolution: CcResolution,
    pub lsb_cc_number: Option<u8>,
    pub parameter_id: String,
    pub parameter_name: String,
    pub range_min: f64,
    pub range_max: f64,
    pub curve: ResponseCurve,
    pub takeover: TakeoverMode,
    pub invert: bool,
    pub soft_takeover_tolerance: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginMidiMappingProfile {
    pub schema_version: u32,
    pub profile_id: String,
    pub profile_name: String,
    pub plugin_id: String,
    pub plugin_name: String,
    pub entries: Vec<MidiCcMappingEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileValidationReport {
    pub entry_count: usize,
    pub seven_bit_count: usize,
    pub fourteen_bit_count: usize,
    pub omni_count: usize,
    pub channel_counts: BTreeMap<u8, usize>,
    pub checksum_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileDiff {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub modified: Vec<String>,
    pub unchanged: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileError {
    UnsupportedSchemaVersion(u32),
    EmptyField(String),
    FieldTooLong {
        field: String,
        len: usize,
        max: usize,
    },
    TooManyEntries {
        count: usize,
        max: usize,
    },
    InvalidChannel(String),
    InvalidCcNumber(u8),
    InvalidLsbConfiguration(String),
    InvalidRange {
        entry_id: String,
        detail: String,
    },
    InvalidTolerance {
        entry_id: String,
        value: String,
    },
    DuplicateEntryId(String),
    DuplicateCcBinding {
        channel: String,
        cc_number: u8,
    },
    InvalidInputValue(String),
    MissingHeader,
    InvalidLine {
        line: usize,
        detail: String,
    },
    UnknownKey(String),
    MissingRequiredField(String),
    InvalidFieldValue {
        field: String,
        value: String,
    },
    ChecksumMismatch {
        found: String,
        required: String,
    },
    PluginMismatch {
        base_plugin_id: String,
        incoming_plugin_id: String,
    },
    MergeConflict {
        entry_id: String,
        detail: String,
    },
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion(v) => {
                write!(f, "不支持的配置方案架构版本：{v}")
            }
            Self::EmptyField(field) => write!(f, "字段不能为空：{field}"),
            Self::FieldTooLong { field, len, max } => {
                write!(f, "字段 {field} 长度超出限制：{len} > {max}")
            }
            Self::TooManyEntries { count, max } => {
                write!(f, "映射条目数量超出上限：{count} > {max}")
            }
            Self::InvalidChannel(raw) => write!(f, "非法的 MIDI 通道定义：{raw}"),
            Self::InvalidCcNumber(cc) => write!(f, "非法的 MIDI CC 编号：{cc}（有效范围 0..=127）"),
            Self::InvalidLsbConfiguration(entry_id) => {
                write!(f, "条目 {entry_id} 的 14 位分辨率 LSB CC 配置非法")
            }
            Self::InvalidRange { entry_id, detail } => {
                write!(f, "条目 {entry_id} 的参数映射范围非法：{detail}")
            }
            Self::InvalidTolerance { entry_id, value } => {
                write!(f, "条目 {entry_id} 的软接管容差非法：{value}")
            }
            Self::DuplicateEntryId(entry_id) => write!(f, "存在重复的映射条目标识：{entry_id}"),
            Self::DuplicateCcBinding { channel, cc_number } => {
                write!(f, "通道 {channel} 的 CC {cc_number} 存在冲突绑定")
            }
            Self::InvalidInputValue(value) => write!(f, "非法的归一化输入值：{value}"),
            Self::MissingHeader => write!(f, "导入文本缺少合法的格式头"),
            Self::InvalidLine { line, detail } => {
                write!(f, "第 {line} 行解析失败：{detail}")
            }
            Self::UnknownKey(key) => write!(f, "存在未知的配置字段：{key}"),
            Self::MissingRequiredField(field) => write!(f, "缺少必填字段：{field}"),
            Self::InvalidFieldValue { field, value } => {
                write!(f, "字段 {field} 取值非法：{value}")
            }
            Self::ChecksumMismatch { found, required } => {
                write!(f, "配置校验和不匹配：实际 {found}，要求 {required}")
            }
            Self::PluginMismatch {
                base_plugin_id,
                incoming_plugin_id,
            } => {
                write!(
                    f,
                    "插件标识不一致：{base_plugin_id} 与 {incoming_plugin_id}"
                )
            }
            Self::MergeConflict { entry_id, detail } => {
                write!(f, "合并条目 {entry_id} 时发生冲突：{detail}")
            }
        }
    }
}

impl Error for ProfileError {}

fn validate_text_field(field: &str, value: &str) -> Result<(), ProfileError> {
    if value.trim().is_empty() {
        return Err(ProfileError::EmptyField(field.to_string()));
    }
    let len = value.chars().count();
    if len > MAX_TEXT_LEN {
        return Err(ProfileError::FieldTooLong {
            field: field.to_string(),
            len,
            max: MAX_TEXT_LEN,
        });
    }
    Ok(())
}

fn validate_entry(entry: &MidiCcMappingEntry) -> Result<(), ProfileError> {
    validate_text_field("entry_id", &entry.entry_id)?;
    validate_text_field("parameter_id", &entry.parameter_id)?;
    validate_text_field("parameter_name", &entry.parameter_name)?;

    if let MidiChannelScope::Channel(ch) = entry.channel_scope
        && !(1..=16).contains(&ch)
    {
        return Err(ProfileError::InvalidChannel(format!("ch{ch}")));
    }

    if entry.cc_number > 127 {
        return Err(ProfileError::InvalidCcNumber(entry.cc_number));
    }

    match (entry.resolution, entry.lsb_cc_number) {
        (CcResolution::SevenBit, None) => {}
        (CcResolution::FourteenBit, Some(lsb)) if lsb <= 127 && lsb != entry.cc_number => {}
        _ => {
            return Err(ProfileError::InvalidLsbConfiguration(
                entry.entry_id.clone(),
            ));
        }
    }

    if !entry.range_min.is_finite() || !entry.range_max.is_finite() {
        return Err(ProfileError::InvalidRange {
            entry_id: entry.entry_id.clone(),
            detail: String::from("边界值必须为有限浮点数"),
        });
    }
    if entry.range_min < 0.0 || entry.range_max > 1.0 || entry.range_min >= entry.range_max {
        return Err(ProfileError::InvalidRange {
            entry_id: entry.entry_id.clone(),
            detail: format!(
                "范围需满足 0.0 <= min < max <= 1.0（当前 {}..{}）",
                entry.range_min, entry.range_max
            ),
        });
    }

    if !entry.soft_takeover_tolerance.is_finite()
        || entry.soft_takeover_tolerance < 0.0
        || entry.soft_takeover_tolerance > MAX_TOLERANCE
    {
        return Err(ProfileError::InvalidTolerance {
            entry_id: entry.entry_id.clone(),
            value: entry.soft_takeover_tolerance.to_string(),
        });
    }

    Ok(())
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn format_f64_canonical(val: f64) -> String {
    let normalized = if val == 0.0 { 0.0 } else { val };
    format!("{normalized:.6}")
}

fn sorted_entries(entries: &[MidiCcMappingEntry]) -> BTreeMap<&str, &MidiCcMappingEntry> {
    let mut map = BTreeMap::new();
    for entry in entries {
        map.insert(entry.entry_id.as_str(), entry);
    }
    map
}

fn escape_value(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '=' => out.push_str("\\="),
            other => out.push(other),
        }
    }
    out
}

fn unescape_value(raw: &str, line: usize) -> Result<String, ProfileError> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('=') => out.push('='),
                Some(other) => {
                    return Err(ProfileError::InvalidLine {
                        line,
                        detail: format!("未知转义序列：\\{other}"),
                    });
                }
                None => {
                    return Err(ProfileError::InvalidLine {
                        line,
                        detail: String::from("行尾存在未闭合转义符"),
                    });
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

fn canonical_body_text(profile: &PluginMidiMappingProfile) -> String {
    let mut lines = Vec::new();
    lines.push(format!("schema_version={}", profile.schema_version));
    lines.push(format!("profile_id={}", escape_value(&profile.profile_id)));
    lines.push(format!(
        "profile_name={}",
        escape_value(&profile.profile_name)
    ));
    lines.push(format!("plugin_id={}", escape_value(&profile.plugin_id)));
    lines.push(format!(
        "plugin_name={}",
        escape_value(&profile.plugin_name)
    ));
    for entry in sorted_entries(&profile.entries).values() {
        lines.push(String::from("[entry]"));
        lines.push(format!("entry_id={}", escape_value(&entry.entry_id)));
        lines.push(format!("channel={}", entry.channel_scope.as_code()));
        lines.push(format!("cc={}", entry.cc_number));
        lines.push(format!("resolution={}", entry.resolution.as_code()));
        match entry.lsb_cc_number {
            Some(lsb) => lines.push(format!("lsb_cc={lsb}")),
            None => lines.push(String::from("lsb_cc=none")),
        }
        lines.push(format!(
            "parameter_id={}",
            escape_value(&entry.parameter_id)
        ));
        lines.push(format!(
            "parameter_name={}",
            escape_value(&entry.parameter_name)
        ));
        lines.push(format!(
            "range_min={}",
            format_f64_canonical(entry.range_min)
        ));
        lines.push(format!(
            "range_max={}",
            format_f64_canonical(entry.range_max)
        ));
        lines.push(format!("curve={}", entry.curve.as_code()));
        lines.push(format!("takeover={}", entry.takeover.as_code()));
        lines.push(format!("invert={}", entry.invert));
        lines.push(format!(
            "tolerance={}",
            format_f64_canonical(entry.soft_takeover_tolerance)
        ));
    }
    lines.join("\n")
}

fn hash_text_hex(text: &str) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update(&mut hash, text.as_bytes());
    format!("{hash:016x}")
}

fn register_binding(
    bindings: &mut BTreeSet<(MidiChannelScope, u8)>,
    scope: MidiChannelScope,
    cc_number: u8,
) -> Result<(), ProfileError> {
    if !bindings.insert((scope, cc_number)) {
        return Err(ProfileError::DuplicateCcBinding {
            channel: scope.as_code(),
            cc_number,
        });
    }
    Ok(())
}

pub fn validate_profile(
    profile: &PluginMidiMappingProfile,
) -> Result<ProfileValidationReport, ProfileError> {
    if profile.schema_version != SCHEMA_VERSION_V1 {
        return Err(ProfileError::UnsupportedSchemaVersion(
            profile.schema_version,
        ));
    }
    validate_text_field("profile_id", &profile.profile_id)?;
    validate_text_field("profile_name", &profile.profile_name)?;
    validate_text_field("plugin_id", &profile.plugin_id)?;
    validate_text_field("plugin_name", &profile.plugin_name)?;

    if profile.entries.len() > MAX_ENTRY_COUNT {
        return Err(ProfileError::TooManyEntries {
            count: profile.entries.len(),
            max: MAX_ENTRY_COUNT,
        });
    }

    let mut seen_ids = BTreeSet::new();
    let mut seen_bindings = BTreeSet::new();
    let mut seven_bit_count = 0usize;
    let mut fourteen_bit_count = 0usize;
    let mut omni_count = 0usize;
    let mut channel_counts = BTreeMap::new();

    for entry in &profile.entries {
        validate_entry(entry)?;
        if !seen_ids.insert(entry.entry_id.as_str()) {
            return Err(ProfileError::DuplicateEntryId(entry.entry_id.clone()));
        }
        register_binding(&mut seen_bindings, entry.channel_scope, entry.cc_number)?;
        if let Some(lsb) = entry.lsb_cc_number {
            register_binding(&mut seen_bindings, entry.channel_scope, lsb)?;
        }
        match entry.resolution {
            CcResolution::SevenBit => seven_bit_count += 1,
            CcResolution::FourteenBit => fourteen_bit_count += 1,
        }
        match entry.channel_scope {
            MidiChannelScope::Omni => omni_count += 1,
            MidiChannelScope::Channel(ch) => {
                let count = channel_counts.entry(ch).or_insert(0);
                *count += 1;
            }
        }
    }

    let checksum_hex = hash_text_hex(&canonical_body_text(profile));
    Ok(ProfileValidationReport {
        entry_count: profile.entries.len(),
        seven_bit_count,
        fourteen_bit_count,
        omni_count,
        channel_counts,
        checksum_hex,
    })
}

pub fn compute_profile_checksum(
    profile: &PluginMidiMappingProfile,
) -> Result<String, ProfileError> {
    let report = validate_profile(profile)?;
    Ok(report.checksum_hex)
}

pub fn export_profile_text(profile: &PluginMidiMappingProfile) -> Result<String, ProfileError> {
    let report = validate_profile(profile)?;
    let body = canonical_body_text(profile);
    Ok(format!(
        "{FORMAT_HEADER}\n{body}\nchecksum={}\n",
        report.checksum_hex
    ))
}

fn take_required(fields: &mut BTreeMap<String, String>, key: &str) -> Result<String, ProfileError> {
    match fields.remove(key) {
        Some(value) => Ok(value),
        None => Err(ProfileError::MissingRequiredField(key.to_string())),
    }
}

fn parse_u8_field(raw: &str, field: &str) -> Result<u8, ProfileError> {
    raw.parse::<u8>()
        .map_err(|_| ProfileError::InvalidFieldValue {
            field: field.to_string(),
            value: raw.to_string(),
        })
}

fn parse_f64_field(raw: &str, field: &str) -> Result<f64, ProfileError> {
    raw.parse::<f64>()
        .map_err(|_| ProfileError::InvalidFieldValue {
            field: field.to_string(),
            value: raw.to_string(),
        })
}

fn parse_bool_field(raw: &str, field: &str) -> Result<bool, ProfileError> {
    match raw {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(ProfileError::InvalidFieldValue {
            field: field.to_string(),
            value: raw.to_string(),
        }),
    }
}

fn finalize_entry(
    fields: &mut BTreeMap<String, String>,
) -> Result<MidiCcMappingEntry, ProfileError> {
    let entry_id = take_required(fields, "entry_id")?;
    let channel_raw = take_required(fields, "channel")?;
    let cc_raw = take_required(fields, "cc")?;
    let resolution_raw = take_required(fields, "resolution")?;
    let lsb_raw = take_required(fields, "lsb_cc")?;
    let parameter_id = take_required(fields, "parameter_id")?;
    let parameter_name = take_required(fields, "parameter_name")?;
    let range_min_raw = take_required(fields, "range_min")?;
    let range_max_raw = take_required(fields, "range_max")?;
    let curve_raw = take_required(fields, "curve")?;
    let takeover_raw = take_required(fields, "takeover")?;
    let invert_raw = take_required(fields, "invert")?;
    let tolerance_raw = take_required(fields, "tolerance")?;

    if let Some((extra_key, _)) = fields.iter().next() {
        return Err(ProfileError::UnknownKey(extra_key.clone()));
    }

    let lsb_cc_number = if lsb_raw == "none" {
        None
    } else {
        Some(parse_u8_field(&lsb_raw, "lsb_cc")?)
    };

    Ok(MidiCcMappingEntry {
        entry_id,
        channel_scope: MidiChannelScope::parse_code(&channel_raw)?,
        cc_number: parse_u8_field(&cc_raw, "cc")?,
        resolution: CcResolution::parse_code(&resolution_raw)?,
        lsb_cc_number,
        parameter_id,
        parameter_name,
        range_min: parse_f64_field(&range_min_raw, "range_min")?,
        range_max: parse_f64_field(&range_max_raw, "range_max")?,
        curve: ResponseCurve::parse_code(&curve_raw)?,
        takeover: TakeoverMode::parse_code(&takeover_raw)?,
        invert: parse_bool_field(&invert_raw, "invert")?,
        soft_takeover_tolerance: parse_f64_field(&tolerance_raw, "tolerance")?,
    })
}

fn split_key_value(raw_line: &str, line_num: usize) -> Result<(String, String), ProfileError> {
    let mut prev_escape = false;
    let mut split_idx = None;
    for (idx, ch) in raw_line.char_indices() {
        if prev_escape {
            prev_escape = false;
            continue;
        }
        if ch == '\\' {
            prev_escape = true;
            continue;
        }
        if ch == '=' {
            split_idx = Some(idx);
            break;
        }
    }
    let idx = match split_idx {
        Some(pos) => pos,
        None => {
            return Err(ProfileError::InvalidLine {
                line: line_num,
                detail: String::from("缺少 key=value 分隔符"),
            });
        }
    };
    let key = raw_line[..idx].trim();
    if key.is_empty() {
        return Err(ProfileError::InvalidLine {
            line: line_num,
            detail: String::from("键名不能为空"),
        });
    }
    let value = unescape_value(&raw_line[idx + 1..], line_num)?;
    Ok((key.to_string(), value))
}

pub fn import_profile_text(input: &str) -> Result<PluginMidiMappingProfile, ProfileError> {
    let mut lines = input.lines().enumerate();
    let first = match lines.next() {
        Some((_, text)) => text.trim_end_matches('\r'),
        None => return Err(ProfileError::MissingHeader),
    };
    if first != FORMAT_HEADER {
        return Err(ProfileError::MissingHeader);
    }

    let mut header_fields = BTreeMap::new();
    let mut entry_fields: Option<BTreeMap<String, String>> = None;
    let mut entries = Vec::new();
    let mut checksum_found: Option<String> = None;

    for (idx, raw) in lines {
        let line_num = idx + 1;
        let line = raw.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        if line == "[entry]" {
            if let Some(mut fields) = entry_fields.take() {
                entries.push(finalize_entry(&mut fields)?);
            }
            entry_fields = Some(BTreeMap::new());
            continue;
        }
        let (key, value) = split_key_value(line, line_num)?;
        if key == "checksum" {
            if checksum_found.is_some() {
                return Err(ProfileError::InvalidLine {
                    line: line_num,
                    detail: String::from("重复的 checksum 字段"),
                });
            }
            checksum_found = Some(value);
            continue;
        }
        if let Some(ref mut fields) = entry_fields {
            if fields.insert(key.clone(), value).is_some() {
                return Err(ProfileError::InvalidLine {
                    line: line_num,
                    detail: format!("条目内字段重复：{key}"),
                });
            }
        } else if header_fields.insert(key.clone(), value).is_some() {
            return Err(ProfileError::InvalidLine {
                line: line_num,
                detail: format!("头部字段重复：{key}"),
            });
        }
    }

    if let Some(mut fields) = entry_fields.take() {
        entries.push(finalize_entry(&mut fields)?);
    }

    let schema_raw = take_required(&mut header_fields, "schema_version")?;
    let schema_version =
        schema_raw
            .parse::<u32>()
            .map_err(|_| ProfileError::InvalidFieldValue {
                field: String::from("schema_version"),
                value: schema_raw,
            })?;
    let profile_id = take_required(&mut header_fields, "profile_id")?;
    let profile_name = take_required(&mut header_fields, "profile_name")?;
    let plugin_id = take_required(&mut header_fields, "plugin_id")?;
    let plugin_name = take_required(&mut header_fields, "plugin_name")?;

    if let Some((extra_key, _)) = header_fields.iter().next() {
        return Err(ProfileError::UnknownKey(extra_key.clone()));
    }

    let profile = PluginMidiMappingProfile {
        schema_version,
        profile_id,
        profile_name,
        plugin_id,
        plugin_name,
        entries,
    };

    let report = validate_profile(&profile)?;
    let found = match checksum_found {
        Some(value) => value,
        None => return Err(ProfileError::MissingRequiredField(String::from("checksum"))),
    };
    if found != report.checksum_hex {
        return Err(ProfileError::ChecksumMismatch {
            found,
            required: report.checksum_hex,
        });
    }

    Ok(profile)
}

pub fn evaluate_mapped_value(
    entry: &MidiCcMappingEntry,
    normalized_input: f64,
) -> Result<f64, ProfileError> {
    validate_entry(entry)?;
    if !normalized_input.is_finite() || !(0.0..=1.0).contains(&normalized_input) {
        return Err(ProfileError::InvalidInputValue(
            normalized_input.to_string(),
        ));
    }
    let shaped = match entry.curve {
        ResponseCurve::Linear => normalized_input,
        ResponseCurve::Logarithmic => (1.0 + 9.0 * normalized_input).log10(),
        ResponseCurve::Exponential => normalized_input * normalized_input,
        ResponseCurve::Step => (normalized_input * 4.0).round() / 4.0,
        ResponseCurve::Toggle => {
            if normalized_input >= 0.5 {
                1.0
            } else {
                0.0
            }
        }
    };
    let oriented = if entry.invert { 1.0 - shaped } else { shaped };
    let mapped = entry.range_min + (entry.range_max - entry.range_min) * oriented;
    Ok(mapped.clamp(entry.range_min, entry.range_max))
}

fn entries_equal_normalized(left: &MidiCcMappingEntry, right: &MidiCcMappingEntry) -> bool {
    left.entry_id == right.entry_id
        && left.channel_scope == right.channel_scope
        && left.cc_number == right.cc_number
        && left.resolution == right.resolution
        && left.lsb_cc_number == right.lsb_cc_number
        && left.parameter_id == right.parameter_id
        && left.parameter_name == right.parameter_name
        && format_f64_canonical(left.range_min) == format_f64_canonical(right.range_min)
        && format_f64_canonical(left.range_max) == format_f64_canonical(right.range_max)
        && left.curve == right.curve
        && left.takeover == right.takeover
        && left.invert == right.invert
        && format_f64_canonical(left.soft_takeover_tolerance)
            == format_f64_canonical(right.soft_takeover_tolerance)
}

pub fn diff_profiles(
    base: &PluginMidiMappingProfile,
    target: &PluginMidiMappingProfile,
) -> Result<ProfileDiff, ProfileError> {
    validate_profile(base)?;
    validate_profile(target)?;
    if base.plugin_id != target.plugin_id {
        return Err(ProfileError::PluginMismatch {
            base_plugin_id: base.plugin_id.clone(),
            incoming_plugin_id: target.plugin_id.clone(),
        });
    }

    let base_map = sorted_entries(&base.entries);
    let target_map = sorted_entries(&target.entries);
    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut modified = Vec::new();
    let mut unchanged = Vec::new();

    for (id, base_entry) in &base_map {
        match target_map.get(id) {
            None => removed.push((*id).to_string()),
            Some(target_entry) => {
                if entries_equal_normalized(base_entry, target_entry) {
                    unchanged.push((*id).to_string());
                } else {
                    modified.push((*id).to_string());
                }
            }
        }
    }

    for id in target_map.keys() {
        if !base_map.contains_key(id) {
            added.push((*id).to_string());
        }
    }

    Ok(ProfileDiff {
        added,
        removed,
        modified,
        unchanged,
    })
}

fn entry_conflicts_with_map(
    candidate: &MidiCcMappingEntry,
    existing: &BTreeMap<String, MidiCcMappingEntry>,
) -> bool {
    for item in existing.values() {
        if item.channel_scope != candidate.channel_scope {
            continue;
        }
        let item_ccs = match item.lsb_cc_number {
            Some(lsb) => [Some(item.cc_number), Some(lsb)],
            None => [Some(item.cc_number), None],
        };
        let cand_ccs = match candidate.lsb_cc_number {
            Some(lsb) => [Some(candidate.cc_number), Some(lsb)],
            None => [Some(candidate.cc_number), None],
        };
        for a in item_ccs.into_iter().flatten() {
            for b in cand_ccs.into_iter().flatten() {
                if a == b {
                    return true;
                }
            }
        }
    }
    false
}

pub fn merge_profiles(
    base: &PluginMidiMappingProfile,
    incoming: &PluginMidiMappingProfile,
    strategy: ConflictStrategy,
) -> Result<PluginMidiMappingProfile, ProfileError> {
    validate_profile(base)?;
    validate_profile(incoming)?;
    if base.plugin_id != incoming.plugin_id {
        return Err(ProfileError::PluginMismatch {
            base_plugin_id: base.plugin_id.clone(),
            incoming_plugin_id: incoming.plugin_id.clone(),
        });
    }

    let mut merged = BTreeMap::new();
    for entry in &base.entries {
        merged.insert(entry.entry_id.clone(), entry.clone());
    }

    for entry in &incoming.entries {
        let same_id = merged.contains_key(&entry.entry_id);
        let cc_conflict = if same_id {
            false
        } else {
            entry_conflicts_with_map(entry, &merged)
        };

        if !same_id && !cc_conflict {
            merged.insert(entry.entry_id.clone(), entry.clone());
            continue;
        }

        match strategy {
            ConflictStrategy::Reject => {
                let detail = if same_id {
                    String::from("存在相同的条目标识")
                } else {
                    String::from("存在相同的通道与 CC 绑定")
                };
                return Err(ProfileError::MergeConflict {
                    entry_id: entry.entry_id.clone(),
                    detail,
                });
            }
            ConflictStrategy::KeepExisting => {}
            ConflictStrategy::Overwrite => {
                if cc_conflict {
                    let keys_to_remove: Vec<String> = merged
                        .iter()
                        .filter(|(_, item)| {
                            item.channel_scope == entry.channel_scope
                                && (item.cc_number == entry.cc_number
                                    || item.lsb_cc_number == Some(entry.cc_number)
                                    || entry.lsb_cc_number == Some(item.cc_number)
                                    || (entry.lsb_cc_number.is_some()
                                        && entry.lsb_cc_number == item.lsb_cc_number))
                        })
                        .map(|(key, _)| key.clone())
                        .collect();
                    for key in keys_to_remove {
                        merged.remove(&key);
                    }
                }
                merged.insert(entry.entry_id.clone(), entry.clone());
            }
        }
    }

    let result = PluginMidiMappingProfile {
        schema_version: base.schema_version,
        profile_id: base.profile_id.clone(),
        profile_name: base.profile_name.clone(),
        plugin_id: base.plugin_id.clone(),
        plugin_name: base.plugin_name.clone(),
        entries: merged.into_values().collect(),
    };
    validate_profile(&result)?;
    Ok(result)
}

#[cfg(test)]
mod tests;
