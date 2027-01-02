use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArdourVersionFamily {
    Ardour6,
    Ardour7,
    Ardour8,
    Ardour9,
    Unsupported,
}

impl ArdourVersionFamily {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ardour6 => "Ardour 6",
            Self::Ardour7 => "Ardour 7",
            Self::Ardour8 => "Ardour 8",
            Self::Ardour9 => "Ardour 9",
            Self::Unsupported => "不受支持版本",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimecodeFormat {
    Fps23976,
    Fps24,
    Fps24976,
    Fps25,
    Fps29970,
    Fps29970Drop,
    Fps30,
    Fps30Drop,
    Fps59940,
    Fps60,
}

impl TimecodeFormat {
    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps24976 | Self::Fps25 => 25,
            Self::Fps29970 | Self::Fps29970Drop | Self::Fps30 | Self::Fps30Drop => 30,
            Self::Fps59940 | Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps29970Drop | Self::Fps30Drop)
    }

    pub fn as_attr_value(self) -> &'static str {
        match self {
            Self::Fps23976 => "timecode_23976",
            Self::Fps24 => "timecode_24",
            Self::Fps24976 => "timecode_24976",
            Self::Fps25 => "timecode_25",
            Self::Fps29970 => "timecode_2997",
            Self::Fps29970Drop => "timecode_2997drop",
            Self::Fps30 => "timecode_30",
            Self::Fps30Drop => "timecode_30drop",
            Self::Fps59940 => "timecode_5994",
            Self::Fps60 => "timecode_60",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RouteKind {
    AudioTrack,
    MidiTrack,
    AudioBus,
    MidiBus,
    MasterBus,
    MonitorBus,
    FoldbackBus,
    Vca,
}

impl RouteKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AudioTrack => "音频轨",
            Self::MidiTrack => "MIDI 轨",
            Self::AudioBus => "音频总线",
            Self::MidiBus => "MIDI 总线",
            Self::MasterBus => "主总线",
            Self::MonitorBus => "监听总线",
            Self::FoldbackBus => "返送总线",
            Self::Vca => "VCA 编组",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteOrderPolicy {
    AscendingStrict,
    UniqueAnyOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapshotKind {
    Primary,
    NamedBackup,
    AutoSave,
    Pending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ValidationSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArdourRuleCode {
    InvalidRootElement,
    MissingVersionAttribute,
    InvalidVersionFormat,
    UnsupportedVersion,
    InvalidSampleRate,
    UncommonSampleRate,
    InvalidTimecodeFormat,
    IncompatibleDropFrameRate,
    MissingSessionName,
    InvalidRouteId,
    DuplicateRouteId,
    MissingMasterBus,
    MultipleMasterBuses,
    RouteCountLimitExceeded,
    RouteIdNotAscending,
    InvalidSnapshotName,
    DuplicateSnapshotName,
    MissingPrimarySnapshot,
    SnapshotVersionMismatch,
    SnapshotSampleRateMismatch,
    IdCounterBehindMaxRouteId,
    EmptyRouteName,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArdourXmlError {
    InvalidXmlStructure(String),
    MissingRequiredField(String),
    InvalidFieldValue { field: String, reason: String },
    ValidationFailed(Vec<ValidationFinding>),
}

impl fmt::Display for ArdourXmlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidXmlStructure(msg) => write!(f, "Ardour XML 结构无效：{msg}"),
            Self::MissingRequiredField(field) => write!(f, "缺少必需字段：{field}"),
            Self::InvalidFieldValue { field, reason } => {
                write!(f, "字段 {field} 取值无效：{reason}")
            }
            Self::ValidationFailed(items) => {
                write!(f, "Ardour 会话校验失败，共发现 {} 项问题", items.len())
            }
        }
    }
}

impl std::error::Error for ArdourXmlError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArdourSessionVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: Option<u16>,
    pub raw: String,
}

impl ArdourSessionVersion {
    pub fn parse(raw: &str) -> Result<Self, ArdourXmlError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(ArdourXmlError::MissingRequiredField("version".to_string()));
        }

        if let Ok(code) = trimmed.parse::<u32>() {
            if code < 1000 {
                return Err(ArdourXmlError::InvalidFieldValue {
                    field: "version".to_string(),
                    reason: format!("会话版本编码过小：{code}"),
                });
            }
            let major = (code / 1000) as u16;
            let minor = (code % 1000) as u16;
            return Ok(Self {
                major,
                minor,
                patch: None,
                raw: trimmed.to_string(),
            });
        }

        let parts: Vec<&str> = trimmed.split('.').collect();
        if parts.len() < 2 || parts.len() > 3 {
            return Err(ArdourXmlError::InvalidFieldValue {
                field: "version".to_string(),
                reason: format!("无法解析版本号：{trimmed}"),
            });
        }

        let major = parts[0]
            .parse::<u16>()
            .map_err(|_| ArdourXmlError::InvalidFieldValue {
                field: "version".to_string(),
                reason: format!("主版本号非数字：{trimmed}"),
            })?;
        let minor = parts[1]
            .parse::<u16>()
            .map_err(|_| ArdourXmlError::InvalidFieldValue {
                field: "version".to_string(),
                reason: format!("次版本号非数字：{trimmed}"),
            })?;
        let patch = if parts.len() == 3 {
            Some(
                parts[2]
                    .parse::<u16>()
                    .map_err(|_| ArdourXmlError::InvalidFieldValue {
                        field: "version".to_string(),
                        reason: format!("修订号非数字：{trimmed}"),
                    })?,
            )
        } else {
            None
        };

        Ok(Self {
            major,
            minor,
            patch,
            raw: trimmed.to_string(),
        })
    }

    pub fn family(&self) -> ArdourVersionFamily {
        match self.major {
            6 => ArdourVersionFamily::Ardour6,
            7 => ArdourVersionFamily::Ardour7,
            8 => ArdourVersionFamily::Ardour8,
            9 => ArdourVersionFamily::Ardour9,
            _ => ArdourVersionFamily::Unsupported,
        }
    }

    pub fn numeric_code(&self) -> u32 {
        u32::from(self.major) * 1000 + u32::from(self.minor)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArdourRouteNode {
    pub id: u64,
    pub name: String,
    pub kind: RouteKind,
    pub active: bool,
    pub channels_in: u16,
    pub channels_out: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArdourSnapshotRecord {
    pub name: String,
    pub kind: SnapshotKind,
    pub xml_version: u32,
    pub sample_rate: u32,
    pub modified_epoch_sec: u64,
    pub route_ids: BTreeSet<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArdourXmlSessionHeader {
    pub root_element: String,
    pub version: ArdourSessionVersion,
    pub session_name: String,
    pub sample_rate: u32,
    pub timecode_format: String,
    pub id_counter: u64,
    pub routes: Vec<ArdourRouteNode>,
    pub snapshots: Vec<ArdourSnapshotRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArdourValidationPolicy {
    pub min_supported_major: u16,
    pub max_supported_major: u16,
    pub allow_uncommon_sample_rate: bool,
    pub max_routes: usize,
    pub require_master_bus: bool,
    pub route_order_policy: RouteOrderPolicy,
    pub require_primary_snapshot: bool,
}

impl Default for ArdourValidationPolicy {
    fn default() -> Self {
        Self {
            min_supported_major: 6,
            max_supported_major: 9,
            allow_uncommon_sample_rate: true,
            max_routes: 512,
            require_master_bus: true,
            route_order_policy: RouteOrderPolicy::UniqueAnyOrder,
            require_primary_snapshot: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationFinding {
    pub severity: ValidationSeverity,
    pub code: ArdourRuleCode,
    pub message: String,
    pub context: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArdourValidationReport {
    pub valid: bool,
    pub error_count: usize,
    pub warning_count: usize,
    pub version_family: ArdourVersionFamily,
    pub route_count: usize,
    pub snapshot_count: usize,
    pub unique_route_ids: BTreeSet<u64>,
    pub route_count_by_kind: BTreeMap<RouteKind, usize>,
    pub findings: Vec<ValidationFinding>,
}

pub fn is_standard_sample_rate(sample_rate: u32) -> bool {
    matches!(
        sample_rate,
        44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000 | 384_000
    )
}

pub fn parse_timecode_format(raw: &str) -> Result<TimecodeFormat, ArdourXmlError> {
    match raw.trim() {
        "timecode_23976" | "23.976" => Ok(TimecodeFormat::Fps23976),
        "timecode_24" | "24" => Ok(TimecodeFormat::Fps24),
        "timecode_24976" | "24.976" => Ok(TimecodeFormat::Fps24976),
        "timecode_25" | "25" => Ok(TimecodeFormat::Fps25),
        "timecode_2997" | "timecode_29970" | "29.97" => Ok(TimecodeFormat::Fps29970),
        "timecode_2997drop" | "29.97drop" | "29.97df" => Ok(TimecodeFormat::Fps29970Drop),
        "timecode_30" | "30" => Ok(TimecodeFormat::Fps30),
        "timecode_30drop" | "30drop" | "30df" => Ok(TimecodeFormat::Fps30Drop),
        "timecode_5994" | "timecode_59940" | "59.94" => Ok(TimecodeFormat::Fps59940),
        "timecode_60" | "60" => Ok(TimecodeFormat::Fps60),
        other => Err(ArdourXmlError::InvalidFieldValue {
            field: "timecode-format".to_string(),
            reason: format!("未知的时间码格式：{other}"),
        }),
    }
}

pub fn parse_root_attributes(
    xml_fragment: &str,
) -> Result<(String, BTreeMap<String, String>), ArdourXmlError> {
    let trimmed = xml_fragment.trim();
    if !trimmed.starts_with('<') {
        return Err(ArdourXmlError::InvalidXmlStructure(
            "根节点必须以 '<' 开头".to_string(),
        ));
    }

    let end_idx = trimmed
        .find('>')
        .ok_or_else(|| ArdourXmlError::InvalidXmlStructure("根节点缺少闭合 '>'".to_string()))?;
    let mut inner = trimmed[1..end_idx].trim();
    if let Some(stripped) = inner.strip_suffix('/') {
        inner = stripped.trim();
    }
    if inner.is_empty() {
        return Err(ArdourXmlError::InvalidXmlStructure(
            "根节点标签名为空".to_string(),
        ));
    }

    let bytes = inner.as_bytes();
    let mut pos = 0usize;
    while pos < bytes.len() && !bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    let tag_name = inner[..pos].to_string();
    let mut attrs = BTreeMap::new();

    while pos < bytes.len() {
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= bytes.len() {
            break;
        }

        let key_start = pos;
        while pos < bytes.len() && bytes[pos] != b'=' && !bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let key = inner[key_start..pos].trim().to_string();
        if key.is_empty() {
            return Err(ArdourXmlError::InvalidXmlStructure(
                "检测到空属性名".to_string(),
            ));
        }

        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= bytes.len() || bytes[pos] != b'=' {
            return Err(ArdourXmlError::InvalidXmlStructure(format!(
                "属性 {key} 缺少 '='"
            )));
        }
        pos += 1;
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= bytes.len() {
            return Err(ArdourXmlError::InvalidXmlStructure(format!(
                "属性 {key} 缺少值"
            )));
        }

        let quote = bytes[pos];
        if quote != b'"' && quote != b'\'' {
            return Err(ArdourXmlError::InvalidXmlStructure(format!(
                "属性 {key} 的值必须使用引号包裹"
            )));
        }
        pos += 1;
        let val_start = pos;
        while pos < bytes.len() && bytes[pos] != quote {
            pos += 1;
        }
        if pos >= bytes.len() {
            return Err(ArdourXmlError::InvalidXmlStructure(format!(
                "属性 {key} 引号未闭合"
            )));
        }
        let value = inner[val_start..pos].to_string();
        pos += 1;
        attrs.insert(key, value);
    }

    Ok((tag_name, attrs))
}

fn push_finding(
    findings: &mut Vec<ValidationFinding>,
    severity: ValidationSeverity,
    code: ArdourRuleCode,
    message: String,
    context: String,
) {
    findings.push(ValidationFinding {
        severity,
        code,
        message,
        context,
    });
}

fn is_valid_snapshot_name(name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return false;
    }
    if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains("..") {
        return false;
    }
    true
}

pub fn validate_ardour_session(
    header: &ArdourXmlSessionHeader,
    policy: &ArdourValidationPolicy,
) -> ArdourValidationReport {
    let mut findings = Vec::new();
    let version_family = header.version.family();

    if header.root_element != "Session" {
        push_finding(
            &mut findings,
            ValidationSeverity::Error,
            ArdourRuleCode::InvalidRootElement,
            format!("根节点必须为 Session，实际为 {}", header.root_element),
            "root".to_string(),
        );
    }

    if header.version.raw.trim().is_empty() {
        push_finding(
            &mut findings,
            ValidationSeverity::Error,
            ArdourRuleCode::MissingVersionAttribute,
            "根节点缺少 version 属性".to_string(),
            "version".to_string(),
        );
    } else if header.version.major < policy.min_supported_major
        || header.version.major > policy.max_supported_major
    {
        push_finding(
            &mut findings,
            ValidationSeverity::Error,
            ArdourRuleCode::UnsupportedVersion,
            format!(
                "会话版本 {} 超出允许范围 [{}, {}]",
                header.version.raw, policy.min_supported_major, policy.max_supported_major
            ),
            "version".to_string(),
        );
    }

    if header.session_name.trim().is_empty() {
        push_finding(
            &mut findings,
            ValidationSeverity::Error,
            ArdourRuleCode::MissingSessionName,
            "会话名称不能为空".to_string(),
            "name".to_string(),
        );
    }

    if header.sample_rate < 8_000 || header.sample_rate > 384_000 {
        push_finding(
            &mut findings,
            ValidationSeverity::Error,
            ArdourRuleCode::InvalidSampleRate,
            format!(
                "采样率 {} Hz 超出合法范围 8000..=384000",
                header.sample_rate
            ),
            "sample-rate".to_string(),
        );
    } else if !is_standard_sample_rate(header.sample_rate) {
        let severity = if policy.allow_uncommon_sample_rate {
            ValidationSeverity::Warning
        } else {
            ValidationSeverity::Error
        };
        push_finding(
            &mut findings,
            severity,
            ArdourRuleCode::UncommonSampleRate,
            format!("采样率 {} Hz 不在标准音频采样率集合内", header.sample_rate),
            "sample-rate".to_string(),
        );
    }

    match parse_timecode_format(&header.timecode_format) {
        Ok(tc) => {
            if tc.is_drop_frame() && header.sample_rate != 48_000 && header.sample_rate != 96_000 {
                push_finding(
                    &mut findings,
                    ValidationSeverity::Warning,
                    ArdourRuleCode::IncompatibleDropFrameRate,
                    format!(
                        "丢帧时间码 {} 建议搭配 48000 Hz 或 96000 Hz，当前为 {} Hz",
                        tc.as_attr_value(),
                        header.sample_rate
                    ),
                    "timecode-format".to_string(),
                );
            }
        }
        Err(_) => {
            push_finding(
                &mut findings,
                ValidationSeverity::Error,
                ArdourRuleCode::InvalidTimecodeFormat,
                format!("无法识别的时间码格式：{}", header.timecode_format),
                "timecode-format".to_string(),
            );
        }
    }

    if header.routes.len() > policy.max_routes {
        push_finding(
            &mut findings,
            ValidationSeverity::Error,
            ArdourRuleCode::RouteCountLimitExceeded,
            format!(
                "路由数量 {} 超过策略上限 {}",
                header.routes.len(),
                policy.max_routes
            ),
            "Routes".to_string(),
        );
    }

    let mut unique_route_ids = BTreeSet::new();
    let mut route_count_by_kind = BTreeMap::new();
    let mut max_route_id = 0u64;
    let mut prev_route_id: Option<u64> = None;

    for route in &header.routes {
        *route_count_by_kind.entry(route.kind).or_insert(0) += 1;

        if route.name.trim().is_empty() {
            push_finding(
                &mut findings,
                ValidationSeverity::Warning,
                ArdourRuleCode::EmptyRouteName,
                format!("路由 ID {} 名称为空", route.id),
                format!("Route:{}", route.id),
            );
        }

        if route.id == 0 {
            push_finding(
                &mut findings,
                ValidationSeverity::Error,
                ArdourRuleCode::InvalidRouteId,
                format!("路由 {} 使用了保留 ID 0", route.name),
                format!("Route:{}", route.name),
            );
            continue;
        }

        if !unique_route_ids.insert(route.id) {
            push_finding(
                &mut findings,
                ValidationSeverity::Error,
                ArdourRuleCode::DuplicateRouteId,
                format!("检测到重复路由 ID：{}", route.id),
                format!("Route:{}", route.id),
            );
        }

        if policy.route_order_policy == RouteOrderPolicy::AscendingStrict {
            if let Some(prev) = prev_route_id
                && route.id <= prev
            {
                push_finding(
                    &mut findings,
                    ValidationSeverity::Error,
                    ArdourRuleCode::RouteIdNotAscending,
                    format!("路由 ID 未严格递增：{} 紧随 {}", route.id, prev),
                    format!("Route:{}", route.id),
                );
            }
            prev_route_id = Some(route.id);
        }

        if route.id > max_route_id {
            max_route_id = route.id;
        }
    }

    let master_count = route_count_by_kind
        .get(&RouteKind::MasterBus)
        .copied()
        .unwrap_or(0);
    if policy.require_master_bus && master_count == 0 {
        push_finding(
            &mut findings,
            ValidationSeverity::Error,
            ArdourRuleCode::MissingMasterBus,
            "会话缺少 Master 主总线路由".to_string(),
            "Routes".to_string(),
        );
    } else if master_count > 1 {
        push_finding(
            &mut findings,
            ValidationSeverity::Error,
            ArdourRuleCode::MultipleMasterBuses,
            format!("会话存在多个 Master 主总线，数量为 {master_count}"),
            "Routes".to_string(),
        );
    }

    if max_route_id > 0 && header.id_counter < max_route_id {
        push_finding(
            &mut findings,
            ValidationSeverity::Error,
            ArdourRuleCode::IdCounterBehindMaxRouteId,
            format!(
                "id-counter ({}) 小于当前最大路由 ID ({max_route_id})",
                header.id_counter
            ),
            "id-counter".to_string(),
        );
    }

    let mut snapshot_names = BTreeSet::new();
    let mut has_primary = false;
    let session_code = header.version.numeric_code();

    for snap in &header.snapshots {
        if !is_valid_snapshot_name(&snap.name) {
            push_finding(
                &mut findings,
                ValidationSeverity::Error,
                ArdourRuleCode::InvalidSnapshotName,
                format!("快照名称包含非法字符或为空：{}", snap.name),
                "Snapshots".to_string(),
            );
        }

        if !snapshot_names.insert(snap.name.clone()) {
            push_finding(
                &mut findings,
                ValidationSeverity::Error,
                ArdourRuleCode::DuplicateSnapshotName,
                format!("检测到重复快照名称：{}", snap.name),
                format!("Snapshot:{}", snap.name),
            );
        }

        if snap.kind == SnapshotKind::Primary {
            has_primary = true;
        }

        if snap.xml_version != session_code {
            push_finding(
                &mut findings,
                ValidationSeverity::Warning,
                ArdourRuleCode::SnapshotVersionMismatch,
                format!(
                    "快照 {} 版本 {} 与会话版本 {} 不一致",
                    snap.name, snap.xml_version, session_code
                ),
                format!("Snapshot:{}", snap.name),
            );
        }

        if snap.sample_rate != header.sample_rate {
            push_finding(
                &mut findings,
                ValidationSeverity::Error,
                ArdourRuleCode::SnapshotSampleRateMismatch,
                format!(
                    "快照 {} 采样率 {} Hz 与会话采样率 {} Hz 不一致",
                    snap.name, snap.sample_rate, header.sample_rate
                ),
                format!("Snapshot:{}", snap.name),
            );
        }
    }

    if policy.require_primary_snapshot && !has_primary {
        push_finding(
            &mut findings,
            ValidationSeverity::Error,
            ArdourRuleCode::MissingPrimarySnapshot,
            "会话缺少 Primary 主快照记录".to_string(),
            "Snapshots".to_string(),
        );
    }

    let error_count = findings
        .iter()
        .filter(|item| item.severity == ValidationSeverity::Error)
        .count();
    let warning_count = findings
        .iter()
        .filter(|item| item.severity == ValidationSeverity::Warning)
        .count();

    ArdourValidationReport {
        valid: error_count == 0,
        error_count,
        warning_count,
        version_family,
        route_count: header.routes.len(),
        snapshot_count: header.snapshots.len(),
        unique_route_ids,
        route_count_by_kind,
        findings,
    }
}

pub fn validate_ardour_session_strict(
    header: &ArdourXmlSessionHeader,
    policy: &ArdourValidationPolicy,
) -> Result<ArdourValidationReport, ArdourXmlError> {
    let report = validate_ardour_session(header, policy);
    if report.valid {
        Ok(report)
    } else {
        Err(ArdourXmlError::ValidationFailed(report.findings))
    }
}

pub fn summarize_report_zh(report: &ArdourValidationReport) -> String {
    let status = if report.valid { "通过" } else { "失败" };
    format!(
        "校验{status} | 版本族: {} | 路由数: {} | 快照数: {} | 错误: {} | 警告: {}",
        report.version_family.as_str(),
        report.route_count,
        report.snapshot_count,
        report.error_count,
        report.warning_count
    )
}

#[cfg(test)]
mod tests;
