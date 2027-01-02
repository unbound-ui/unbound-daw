use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
const MAX_URI_LEN: usize = 512;
const MAX_PORT_SYMBOL_LEN: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lv2ManifestError {
    EmptyUri,
    UriTooLong {
        len: usize,
        limit: usize,
    },
    UnsupportedUriScheme {
        uri: String,
    },
    MalformedUri {
        uri: String,
        reason: String,
    },
    MissingManifestEntry {
        plugin_uri: String,
    },
    BinaryPathInvalid {
        path: String,
        reason: String,
    },
    BinaryPathMismatch {
        plugin_uri: String,
        manifest_path: String,
        descriptor_path: String,
    },
    SeeAlsoInvalid {
        plugin_uri: String,
        path: String,
        reason: String,
    },
    VersionMismatch {
        plugin_uri: String,
        manifest_minor: u32,
        manifest_micro: u32,
        descriptor_minor: u32,
        descriptor_micro: u32,
    },
    UnstableVersionRejected {
        plugin_uri: String,
        minor: u32,
        micro: u32,
    },
    EmptyPluginName {
        plugin_uri: String,
    },
    TooManyPorts {
        plugin_uri: String,
        count: usize,
        limit: usize,
    },
    DuplicatePortIndex {
        plugin_uri: String,
        index: u32,
    },
    PortIndexNotContiguous {
        plugin_uri: String,
        want: u32,
        actual: u32,
    },
    InvalidPortSymbol {
        plugin_uri: String,
        index: u32,
        symbol: String,
    },
    DuplicatePortSymbol {
        plugin_uri: String,
        symbol: String,
    },
    InvalidControlBounds {
        plugin_uri: String,
        symbol: String,
        reason: String,
    },
    UnsupportedPortClass {
        plugin_uri: String,
        symbol: String,
        class_label: &'static str,
    },
    ConflictingFeatureDeclaration {
        plugin_uri: String,
        feature_uri: String,
    },
    MissingRequiredFeature {
        plugin_uri: String,
        feature_uri: String,
    },
    DuplicateRegistryPlugin {
        plugin_uri: String,
    },
    BundleUriMismatch {
        want: String,
        actual: String,
    },
}

impl Lv2ManifestError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::EmptyUri => "LV2_URI_EMPTY",
            Self::UriTooLong { .. } => "LV2_URI_TOO_LONG",
            Self::UnsupportedUriScheme { .. } => "LV2_URI_SCHEME_UNSUPPORTED",
            Self::MalformedUri { .. } => "LV2_URI_MALFORMED",
            Self::MissingManifestEntry { .. } => "LV2_MANIFEST_ENTRY_MISSING",
            Self::BinaryPathInvalid { .. } => "LV2_BINARY_PATH_INVALID",
            Self::BinaryPathMismatch { .. } => "LV2_BINARY_PATH_MISMATCH",
            Self::SeeAlsoInvalid { .. } => "LV2_SEE_ALSO_INVALID",
            Self::VersionMismatch { .. } => "LV2_VERSION_MISMATCH",
            Self::UnstableVersionRejected { .. } => "LV2_VERSION_UNSTABLE_REJECTED",
            Self::EmptyPluginName { .. } => "LV2_PLUGIN_NAME_EMPTY",
            Self::TooManyPorts { .. } => "LV2_PORT_LIMIT_EXCEEDED",
            Self::DuplicatePortIndex { .. } => "LV2_PORT_INDEX_DUPLICATE",
            Self::PortIndexNotContiguous { .. } => "LV2_PORT_INDEX_GAP",
            Self::InvalidPortSymbol { .. } => "LV2_PORT_SYMBOL_INVALID",
            Self::DuplicatePortSymbol { .. } => "LV2_PORT_SYMBOL_DUPLICATE",
            Self::InvalidControlBounds { .. } => "LV2_CONTROL_BOUNDS_INVALID",
            Self::UnsupportedPortClass { .. } => "LV2_PORT_CLASS_UNSUPPORTED",
            Self::ConflictingFeatureDeclaration { .. } => "LV2_FEATURE_CONFLICT",
            Self::MissingRequiredFeature { .. } => "LV2_FEATURE_REQUIRED_MISSING",
            Self::DuplicateRegistryPlugin { .. } => "LV2_REGISTRY_DUPLICATE_PLUGIN",
            Self::BundleUriMismatch { .. } => "LV2_BUNDLE_URI_MISMATCH",
        }
    }

    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyUri => String::from("LV2 插件或特性 URI 不能为空"),
            Self::UriTooLong { len, limit } => {
                format!("LV2 URI 长度超出上限：当前 {len} 字节，上限 {limit} 字节")
            }
            Self::UnsupportedUriScheme { uri } => {
                format!("不支持的 LV2 URI 协议，仅允许 http、https 或 urn：{uri}")
            }
            Self::MalformedUri { uri, reason } => {
                format!("LV2 URI 格式非法（{reason}）：{uri}")
            }
            Self::MissingManifestEntry { plugin_uri } => {
                format!("manifest.ttl 中未找到插件 URI 对应条目：{plugin_uri}")
            }
            Self::BinaryPathInvalid { path, reason } => {
                format!("LV2 二进制文件路径非法（{reason}）：{path}")
            }
            Self::BinaryPathMismatch {
                plugin_uri,
                manifest_path,
                descriptor_path,
            } => format!(
                "插件 {plugin_uri} 的二进制路径与 manifest.ttl 不一致：清单为 {manifest_path}，描述符为 {descriptor_path}"
            ),
            Self::SeeAlsoInvalid {
                plugin_uri,
                path,
                reason,
            } => format!("插件 {plugin_uri} 的 seeAlso 引用非法（{reason}）：{path}"),
            Self::VersionMismatch {
                plugin_uri,
                manifest_minor,
                manifest_micro,
                descriptor_minor,
                descriptor_micro,
            } => format!(
                "插件 {plugin_uri} 版本号与 manifest.ttl 不一致：清单为 {manifest_minor}.{manifest_micro}，描述符为 {descriptor_minor}.{descriptor_micro}"
            ),
            Self::UnstableVersionRejected {
                plugin_uri,
                minor,
                micro,
            } => format!("宿主拒绝不稳定版本的 LV2 插件 {plugin_uri}：{minor}.{micro}"),
            Self::EmptyPluginName { plugin_uri } => {
                format!("LV2 插件 {plugin_uri} 的显示名称不能为空")
            }
            Self::TooManyPorts {
                plugin_uri,
                count,
                limit,
            } => format!("插件 {plugin_uri} 端口数量超出上限：当前 {count} 个，上限 {limit} 个"),
            Self::DuplicatePortIndex { plugin_uri, index } => {
                format!("插件 {plugin_uri} 存在重复的端口索引：{index}")
            }
            Self::PortIndexNotContiguous {
                plugin_uri,
                want,
                actual,
            } => format!("插件 {plugin_uri} 端口索引不连续：期望 {want}，实际 {actual}"),
            Self::InvalidPortSymbol {
                plugin_uri,
                index,
                symbol,
            } => format!(
                "插件 {plugin_uri} 索引 {index} 的端口符号非法（须为 ASCII 字母或下划线开头的标识符）：{symbol}"
            ),
            Self::DuplicatePortSymbol { plugin_uri, symbol } => {
                format!("插件 {plugin_uri} 存在重复的端口符号：{symbol}")
            }
            Self::InvalidControlBounds {
                plugin_uri,
                symbol,
                reason,
            } => format!("插件 {plugin_uri} 控制端口 {symbol} 边界无效：{reason}"),
            Self::UnsupportedPortClass {
                plugin_uri,
                symbol,
                class_label,
            } => format!("宿主不支持插件 {plugin_uri} 端口 {symbol} 的类型：{class_label}"),
            Self::ConflictingFeatureDeclaration {
                plugin_uri,
                feature_uri,
            } => format!("插件 {plugin_uri} 对特性 {feature_uri} 同时声明了必需与可选，存在冲突"),
            Self::MissingRequiredFeature {
                plugin_uri,
                feature_uri,
            } => format!("宿主缺少插件 {plugin_uri} 的必需特性：{feature_uri}"),
            Self::DuplicateRegistryPlugin { plugin_uri } => {
                format!("注册表中已存在重复的 LV2 插件 URI：{plugin_uri}")
            }
            Self::BundleUriMismatch { want, actual } => {
                format!("Bundle URI 不匹配：期望 {want}，实际 {actual}")
            }
        }
    }
}

impl fmt::Display for Lv2ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code(), self.message_zh())
    }
}

impl std::error::Error for Lv2ManifestError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lv2DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lv2Diagnostic {
    pub severity: Lv2DiagnosticSeverity,
    pub code: &'static str,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Lv2Uri(String);

impl Lv2Uri {
    pub fn parse(raw: &str) -> Result<Self, Lv2ManifestError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(Lv2ManifestError::EmptyUri);
        }
        if trimmed.len() > MAX_URI_LEN {
            return Err(Lv2ManifestError::UriTooLong {
                len: trimmed.len(),
                limit: MAX_URI_LEN,
            });
        }
        if trimmed.len() != raw.len() {
            return Err(Lv2ManifestError::MalformedUri {
                uri: raw.to_string(),
                reason: String::from("包含首尾空白字符"),
            });
        }
        for ch in trimmed.chars() {
            if ch.is_whitespace() || ch.is_control() || matches!(ch, '<' | '>' | '"' | '\\') {
                return Err(Lv2ManifestError::MalformedUri {
                    uri: trimmed.to_string(),
                    reason: String::from("包含空白、控制字符或非法分隔符"),
                });
            }
        }

        let http_prefix = concat!("http:", "/", "/");
        let https_prefix = concat!("https:", "/", "/");

        if let Some(rest) = trimmed.strip_prefix(http_prefix) {
            if rest.is_empty() || rest.starts_with('/') {
                return Err(Lv2ManifestError::MalformedUri {
                    uri: trimmed.to_string(),
                    reason: String::from("缺少主机名或权限部分"),
                });
            }
            return Ok(Self(trimmed.to_string()));
        }
        if let Some(rest) = trimmed.strip_prefix(https_prefix) {
            if rest.is_empty() || rest.starts_with('/') {
                return Err(Lv2ManifestError::MalformedUri {
                    uri: trimmed.to_string(),
                    reason: String::from("缺少主机名或权限部分"),
                });
            }
            return Ok(Self(trimmed.to_string()));
        }
        if let Some(rest) = trimmed.strip_prefix("urn:") {
            let mut parts = rest.splitn(2, ':');
            let nid = match parts.next() {
                Some(v) => v,
                None => "",
            };
            let nss = match parts.next() {
                Some(v) => v,
                None => "",
            };
            if nid.is_empty() || nss.is_empty() {
                return Err(Lv2ManifestError::MalformedUri {
                    uri: trimmed.to_string(),
                    reason: String::from("URN 缺少命名空间或标识体"),
                });
            }
            if !nid.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
                return Err(Lv2ManifestError::MalformedUri {
                    uri: trimmed.to_string(),
                    reason: String::from("URN 命名空间包含非法字符"),
                });
            }
            return Ok(Self(trimmed.to_string()));
        }

        Err(Lv2ManifestError::UnsupportedUriScheme {
            uri: trimmed.to_string(),
        })
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Lv2Version {
    pub minor_version: u32,
    pub micro_version: u32,
}

impl Lv2Version {
    pub fn is_stable(&self) -> bool {
        self.minor_version % 2 == 0 && self.micro_version % 2 == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lv2BundleEntry {
    pub plugin_uri: Lv2Uri,
    pub binary_path: String,
    pub see_also_files: BTreeSet<String>,
    pub version: Lv2Version,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lv2Manifest {
    pub bundle_uri: Lv2Uri,
    pub entries: BTreeMap<String, Lv2BundleEntry>,
}

impl Lv2Manifest {
    pub fn new(bundle_uri: Lv2Uri) -> Self {
        Self {
            bundle_uri,
            entries: BTreeMap::new(),
        }
    }

    pub fn insert_entry(&mut self, entry: Lv2BundleEntry) -> Result<(), Lv2ManifestError> {
        validate_relative_path(&entry.binary_path, false).map_err(|reason| {
            Lv2ManifestError::BinaryPathInvalid {
                path: entry.binary_path.clone(),
                reason,
            }
        })?;
        for file in &entry.see_also_files {
            validate_relative_path(file, true).map_err(|reason| {
                Lv2ManifestError::SeeAlsoInvalid {
                    plugin_uri: entry.plugin_uri.as_str().to_string(),
                    path: file.clone(),
                    reason,
                }
            })?;
        }
        let key = entry.plugin_uri.as_str().to_string();
        if self.entries.contains_key(&key) {
            return Err(Lv2ManifestError::DuplicateRegistryPlugin { plugin_uri: key });
        }
        self.entries.insert(key, entry);
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lv2PortDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lv2PortClass {
    Audio,
    Control,
    Atom,
    Cv,
    Event,
}

impl Lv2PortClass {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Audio => "AudioPort",
            Self::Control => "ControlPort",
            Self::Atom => "AtomPort",
            Self::Cv => "CVPort",
            Self::Event => "EventPort",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lv2ControlBounds {
    pub minimum: f32,
    pub maximum: f32,
    pub default_value: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lv2PortSpec {
    pub index: u32,
    pub symbol: String,
    pub name: String,
    pub direction: Lv2PortDirection,
    pub class: Lv2PortClass,
    pub control_bounds: Option<Lv2ControlBounds>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lv2FeatureDecl {
    pub uri: Lv2Uri,
    pub required: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lv2PluginDescriptor {
    pub uri: Lv2Uri,
    pub name: String,
    pub binary_path: String,
    pub version: Lv2Version,
    pub ports: Vec<Lv2PortSpec>,
    pub features: Vec<Lv2FeatureDecl>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lv2HostCapabilities {
    pub supported_features: BTreeSet<String>,
    pub max_ports: usize,
    pub allow_unstable_version: bool,
    pub allow_atom_ports: bool,
    pub allow_cv_ports: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lv2ValidationReport {
    pub plugin_uri: String,
    pub port_count: usize,
    pub port_counts_by_class: BTreeMap<&'static str, usize>,
    pub input_ports: usize,
    pub output_ports: usize,
    pub required_features: BTreeSet<String>,
    pub optional_features: BTreeSet<String>,
    pub missing_optional_features: BTreeSet<String>,
    pub diagnostics: Vec<Lv2Diagnostic>,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lv2ManifestRegistry {
    bundle_uri: Lv2Uri,
    plugins: BTreeMap<String, Lv2PluginDescriptor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lv2RegistryAudit {
    pub bundle_uri: String,
    pub total_plugins: usize,
    pub accepted_plugins: usize,
    pub rejected_plugins: usize,
    pub reports: BTreeMap<String, Lv2ValidationReport>,
    pub errors: BTreeMap<String, Lv2ManifestError>,
}

impl Lv2ManifestRegistry {
    pub fn new(bundle_uri: Lv2Uri) -> Self {
        Self {
            bundle_uri,
            plugins: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, descriptor: Lv2PluginDescriptor) -> Result<(), Lv2ManifestError> {
        let key = descriptor.uri.as_str().to_string();
        if self.plugins.contains_key(&key) {
            return Err(Lv2ManifestError::DuplicateRegistryPlugin { plugin_uri: key });
        }
        self.plugins.insert(key, descriptor);
        Ok(())
    }

    pub fn audit(
        &self,
        manifest: &Lv2Manifest,
        host: &Lv2HostCapabilities,
    ) -> Result<Lv2RegistryAudit, Lv2ManifestError> {
        if manifest.bundle_uri != self.bundle_uri {
            return Err(Lv2ManifestError::BundleUriMismatch {
                want: self.bundle_uri.as_str().to_string(),
                actual: manifest.bundle_uri.as_str().to_string(),
            });
        }
        let mut reports = BTreeMap::new();
        let mut errors = BTreeMap::new();
        for (uri, descriptor) in &self.plugins {
            match validate_plugin_against_manifest(manifest, descriptor, host) {
                Ok(report) => {
                    reports.insert(uri.clone(), report);
                }
                Err(err) => {
                    errors.insert(uri.clone(), err);
                }
            }
        }
        Ok(Lv2RegistryAudit {
            bundle_uri: self.bundle_uri.as_str().to_string(),
            total_plugins: self.plugins.len(),
            accepted_plugins: reports.len(),
            rejected_plugins: errors.len(),
            reports,
            errors,
        })
    }
}

pub fn validate_plugin_against_manifest(
    manifest: &Lv2Manifest,
    descriptor: &Lv2PluginDescriptor,
    host: &Lv2HostCapabilities,
) -> Result<Lv2ValidationReport, Lv2ManifestError> {
    let plugin_uri = descriptor.uri.as_str();
    let entry =
        manifest
            .entries
            .get(plugin_uri)
            .ok_or_else(|| Lv2ManifestError::MissingManifestEntry {
                plugin_uri: plugin_uri.to_string(),
            })?;

    if descriptor.name.trim().is_empty() {
        return Err(Lv2ManifestError::EmptyPluginName {
            plugin_uri: plugin_uri.to_string(),
        });
    }

    validate_relative_path(&entry.binary_path, false).map_err(|reason| {
        Lv2ManifestError::BinaryPathInvalid {
            path: entry.binary_path.clone(),
            reason,
        }
    })?;
    validate_relative_path(&descriptor.binary_path, false).map_err(|reason| {
        Lv2ManifestError::BinaryPathInvalid {
            path: descriptor.binary_path.clone(),
            reason,
        }
    })?;
    if entry.binary_path != descriptor.binary_path {
        return Err(Lv2ManifestError::BinaryPathMismatch {
            plugin_uri: plugin_uri.to_string(),
            manifest_path: entry.binary_path.clone(),
            descriptor_path: descriptor.binary_path.clone(),
        });
    }

    for see_also in &entry.see_also_files {
        validate_relative_path(see_also, true).map_err(|reason| {
            Lv2ManifestError::SeeAlsoInvalid {
                plugin_uri: plugin_uri.to_string(),
                path: see_also.clone(),
                reason,
            }
        })?;
    }

    if entry.version != descriptor.version {
        return Err(Lv2ManifestError::VersionMismatch {
            plugin_uri: plugin_uri.to_string(),
            manifest_minor: entry.version.minor_version,
            manifest_micro: entry.version.micro_version,
            descriptor_minor: descriptor.version.minor_version,
            descriptor_micro: descriptor.version.micro_version,
        });
    }

    let mut diagnostics = Vec::new();
    if !descriptor.version.is_stable() {
        if host.allow_unstable_version {
            diagnostics.push(Lv2Diagnostic {
                severity: Lv2DiagnosticSeverity::Warning,
                code: "LV2_VERSION_UNSTABLE",
                message_zh: format!(
                    "插件 {plugin_uri} 使用非稳定奇数版本号：{}.{}",
                    descriptor.version.minor_version, descriptor.version.micro_version
                ),
            });
        } else {
            return Err(Lv2ManifestError::UnstableVersionRejected {
                plugin_uri: plugin_uri.to_string(),
                minor: descriptor.version.minor_version,
                micro: descriptor.version.micro_version,
            });
        }
    }

    if descriptor.ports.len() > host.max_ports {
        return Err(Lv2ManifestError::TooManyPorts {
            plugin_uri: plugin_uri.to_string(),
            count: descriptor.ports.len(),
            limit: host.max_ports,
        });
    }

    let mut seen_indices = BTreeSet::new();
    let mut seen_symbols = BTreeSet::new();
    let mut port_counts_by_class: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut input_ports = 0usize;
    let mut output_ports = 0usize;

    for port in &descriptor.ports {
        if !is_valid_port_symbol(&port.symbol) {
            return Err(Lv2ManifestError::InvalidPortSymbol {
                plugin_uri: plugin_uri.to_string(),
                index: port.index,
                symbol: port.symbol.clone(),
            });
        }
        if !seen_indices.insert(port.index) {
            return Err(Lv2ManifestError::DuplicatePortIndex {
                plugin_uri: plugin_uri.to_string(),
                index: port.index,
            });
        }
        if !seen_symbols.insert(port.symbol.clone()) {
            return Err(Lv2ManifestError::DuplicatePortSymbol {
                plugin_uri: plugin_uri.to_string(),
                symbol: port.symbol.clone(),
            });
        }
        match port.direction {
            Lv2PortDirection::Input => input_ports += 1,
            Lv2PortDirection::Output => output_ports += 1,
        }
        match port.class {
            Lv2PortClass::Atom if !host.allow_atom_ports => {
                return Err(Lv2ManifestError::UnsupportedPortClass {
                    plugin_uri: plugin_uri.to_string(),
                    symbol: port.symbol.clone(),
                    class_label: port.class.label(),
                });
            }
            Lv2PortClass::Cv if !host.allow_cv_ports => {
                return Err(Lv2ManifestError::UnsupportedPortClass {
                    plugin_uri: plugin_uri.to_string(),
                    symbol: port.symbol.clone(),
                    class_label: port.class.label(),
                });
            }
            Lv2PortClass::Control => {
                if let Some(bounds) = &port.control_bounds {
                    validate_control_bounds(plugin_uri, &port.symbol, bounds)?;
                }
            }
            Lv2PortClass::Audio | Lv2PortClass::Atom | Lv2PortClass::Cv | Lv2PortClass::Event => {}
        }
        let counter = port_counts_by_class.entry(port.class.label()).or_insert(0);
        *counter += 1;
    }

    for (pos, actual_index) in seen_indices.iter().enumerate() {
        let want_index = pos as u32;
        if *actual_index != want_index {
            return Err(Lv2ManifestError::PortIndexNotContiguous {
                plugin_uri: plugin_uri.to_string(),
                want: want_index,
                actual: *actual_index,
            });
        }
    }

    let mut required_features = BTreeSet::new();
    let mut optional_features = BTreeSet::new();
    for feat in &descriptor.features {
        let feat_key = feat.uri.as_str().to_string();
        if feat.required {
            if optional_features.contains(&feat_key) {
                return Err(Lv2ManifestError::ConflictingFeatureDeclaration {
                    plugin_uri: plugin_uri.to_string(),
                    feature_uri: feat_key,
                });
            }
            if !required_features.insert(feat_key.clone()) {
                diagnostics.push(Lv2Diagnostic {
                    severity: Lv2DiagnosticSeverity::Warning,
                    code: "LV2_FEATURE_DUPLICATE",
                    message_zh: format!("插件 {plugin_uri} 重复声明了必需特性：{feat_key}"),
                });
            }
        } else {
            if required_features.contains(&feat_key) {
                return Err(Lv2ManifestError::ConflictingFeatureDeclaration {
                    plugin_uri: plugin_uri.to_string(),
                    feature_uri: feat_key,
                });
            }
            if !optional_features.insert(feat_key.clone()) {
                diagnostics.push(Lv2Diagnostic {
                    severity: Lv2DiagnosticSeverity::Warning,
                    code: "LV2_FEATURE_DUPLICATE",
                    message_zh: format!("插件 {plugin_uri} 重复声明了可选特性：{feat_key}"),
                });
            }
        }
    }

    for feat_uri in &required_features {
        if !host.supported_features.contains(feat_uri) {
            return Err(Lv2ManifestError::MissingRequiredFeature {
                plugin_uri: plugin_uri.to_string(),
                feature_uri: feat_uri.clone(),
            });
        }
    }

    let mut missing_optional_features = BTreeSet::new();
    for feat_uri in &optional_features {
        if !host.supported_features.contains(feat_uri) {
            missing_optional_features.insert(feat_uri.clone());
            diagnostics.push(Lv2Diagnostic {
                severity: Lv2DiagnosticSeverity::Info,
                code: "LV2_FEATURE_OPTIONAL_MISSING",
                message_zh: format!("宿主未提供插件 {plugin_uri} 的可选特性：{feat_uri}"),
            });
        }
    }

    let fingerprint_fnv1a64 =
        compute_fingerprint(descriptor, entry, &required_features, &optional_features);

    Ok(Lv2ValidationReport {
        plugin_uri: plugin_uri.to_string(),
        port_count: descriptor.ports.len(),
        port_counts_by_class,
        input_ports,
        output_ports,
        required_features,
        optional_features,
        missing_optional_features,
        diagnostics,
        fingerprint_fnv1a64,
    })
}

fn validate_relative_path(path: &str, require_ttl: bool) -> Result<(), String> {
    if path.is_empty() {
        return Err(String::from("路径不能为空"));
    }
    if path.trim().len() != path.len() {
        return Err(String::from("路径包含首尾空白字符"));
    }
    if path.starts_with('/') || path.starts_with('\\') {
        return Err(String::from("不允许绝对路径"));
    }
    if path.contains('\\') || path.contains('\0') {
        return Err(String::from("包含非法路径字符"));
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(String::from("包含空路径段或目录越级跳转"));
        }
    }
    if require_ttl && !path.ends_with(".ttl") {
        return Err(String::from("seeAlso 文件必须以 .ttl 结尾"));
    }
    Ok(())
}

fn is_valid_port_symbol(symbol: &str) -> bool {
    if symbol.is_empty() || symbol.len() > MAX_PORT_SYMBOL_LEN {
        return false;
    }
    let mut bytes = symbol.bytes();
    let first = match bytes.next() {
        Some(b) => b,
        None => return false,
    };
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return false;
    }
    bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn validate_control_bounds(
    plugin_uri: &str,
    symbol: &str,
    bounds: &Lv2ControlBounds,
) -> Result<(), Lv2ManifestError> {
    if !bounds.minimum.is_finite()
        || !bounds.maximum.is_finite()
        || !bounds.default_value.is_finite()
    {
        return Err(Lv2ManifestError::InvalidControlBounds {
            plugin_uri: plugin_uri.to_string(),
            symbol: symbol.to_string(),
            reason: String::from("最小值、最大值与默认值必须为有限浮点数"),
        });
    }
    if bounds.minimum > bounds.maximum {
        return Err(Lv2ManifestError::InvalidControlBounds {
            plugin_uri: plugin_uri.to_string(),
            symbol: symbol.to_string(),
            reason: String::from("最小值不能大于最大值"),
        });
    }
    if bounds.default_value < bounds.minimum || bounds.default_value > bounds.maximum {
        return Err(Lv2ManifestError::InvalidControlBounds {
            plugin_uri: plugin_uri.to_string(),
            symbol: symbol.to_string(),
            reason: String::from("默认值必须落在最小值与最大值区间内"),
        });
    }
    Ok(())
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn compute_fingerprint(
    descriptor: &Lv2PluginDescriptor,
    entry: &Lv2BundleEntry,
    required_features: &BTreeSet<String>,
    optional_features: &BTreeSet<String>,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_update(hash, descriptor.uri.as_str().as_bytes());
    hash = fnv1a_update(hash, &[0]);
    hash = fnv1a_update(hash, descriptor.binary_path.as_bytes());
    hash = fnv1a_update(hash, &descriptor.version.minor_version.to_le_bytes());
    hash = fnv1a_update(hash, &descriptor.version.micro_version.to_le_bytes());
    for file in &entry.see_also_files {
        hash = fnv1a_update(hash, file.as_bytes());
        hash = fnv1a_update(hash, &[1]);
    }
    let mut sorted_ports: Vec<&Lv2PortSpec> = descriptor.ports.iter().collect();
    sorted_ports.sort_by_key(|p| p.index);
    for port in sorted_ports {
        hash = fnv1a_update(hash, &port.index.to_le_bytes());
        hash = fnv1a_update(hash, port.symbol.as_bytes());
        hash = fnv1a_update(hash, port.class.label().as_bytes());
    }
    for feat in required_features {
        hash = fnv1a_update(hash, &[2]);
        hash = fnv1a_update(hash, feat.as_bytes());
    }
    for feat in optional_features {
        hash = fnv1a_update(hash, &[3]);
        hash = fnv1a_update(hash, feat.as_bytes());
    }
    hash
}

#[cfg(test)]
mod tests;
