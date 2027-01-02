use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const MAX_RELATIVE_PATH_LEN: usize = 240;
const MAX_PATH_SEGMENT_LEN: usize = 96;
const MAX_RENAME_ATTEMPTS: u32 = 9999;
const SUPPORTED_SAMPLE_RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];
const WINDOWS_RESERVED_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

macro_rules! ensure {
    ($cond:expr, $err:expr) => {
        if !$cond {
            return Err($err);
        }
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SchemaVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl SchemaVersion {
    pub fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub fn is_compatible_with_host(&self, host: SchemaVersion) -> bool {
        self.major == host.major && self.minor <= host.minor
    }

    pub fn satisfies_minimum(&self, req: SchemaVersion) -> bool {
        self.major == req.major && (self.minor, self.patch) >= (req.minor, req.patch)
    }
}

impl fmt::Display for SchemaVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlatformKind {
    Windows,
    MacOs,
    Linux,
}

impl PlatformKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::MacOs => "macOS",
            Self::Linux => "Linux",
        }
    }

    pub fn is_case_insensitive_default(&self) -> bool {
        matches!(self, Self::Windows | Self::MacOs)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleRatePolicy {
    Strict(u32),
    ResampleOnLoad {
        target_hz: u32,
        min_hz: u32,
        max_hz: u32,
    },
    AdoptHost,
}

impl SampleRatePolicy {
    pub fn validate(&self) -> Result<(), BundleManifestError> {
        use BundleManifestError as E;
        match *self {
            Self::Strict(hz) if !SUPPORTED_SAMPLE_RATES.contains(&hz) => Err(
                E::InvalidSampleRatePolicy(format!("严格采样率 {} Hz 不受支持", hz)),
            ),
            Self::ResampleOnLoad {
                target_hz,
                min_hz,
                max_hz,
            } if !SUPPORTED_SAMPLE_RATES.contains(&target_hz)
                || min_hz == 0
                || min_hz > max_hz
                || target_hz < min_hz
                || target_hz > max_hz =>
            {
                Err(E::InvalidSampleRatePolicy(format!(
                    "重采样目标 {} Hz 或区间 [{}, {}] 非法",
                    target_hz, min_hz, max_hz
                )))
            }
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BitDepthPolicy {
    Int16,
    Int24,
    Float32,
    Float64,
}

impl BitDepthPolicy {
    pub fn precision_rank(&self) -> u8 {
        match self {
            Self::Int16 => 1,
            Self::Int24 => 2,
            Self::Float32 => 3,
            Self::Float64 => 4,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Int16 => "16 位整型",
            Self::Int24 => "24 位整型",
            Self::Float32 => "32 位浮点",
            Self::Float64 => "64 位浮点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackRole {
    Audio,
    MidiInstrument,
    AuxBus,
    GroupFolder,
    MasterBus,
    VcaControl,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackSkeleton {
    pub track_id: String,
    pub display_name: String,
    pub role: TrackRole,
    pub parent_track_id: Option<String>,
    pub channel_count: u8,
    pub plugin_slot_ids: Vec<String>,
    pub send_targets: Vec<String>,
    pub initial_gain_db: f32,
    pub initial_pan: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginFormat {
    Vst3,
    Clap,
    AudioUnit,
    Lv2,
    BuiltIn,
}

impl PluginFormat {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Vst3 => "VST3",
            Self::Clap => "CLAP",
            Self::AudioUnit => "AudioUnit",
            Self::Lv2 => "LV2",
            Self::BuiltIn => "内置引擎插件",
        }
    }

    pub fn is_supported_on(&self, platform: PlatformKind) -> bool {
        match self {
            Self::Vst3 | Self::Clap | Self::BuiltIn => true,
            Self::AudioUnit => matches!(platform, PlatformKind::MacOs),
            Self::Lv2 => matches!(platform, PlatformKind::Linux | PlatformKind::MacOs),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationMapping {
    pub param_id: u32,
    pub param_name: String,
    pub lane_id: String,
    pub normalized_default: f32,
    pub curve_points_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginDependency {
    pub slot_id: String,
    pub plugin_uid: String,
    pub vendor: String,
    pub plugin_name: String,
    pub format: PluginFormat,
    pub min_version: SchemaVersion,
    pub is_sampler: bool,
    pub state_blob: Vec<u8>,
    pub state_checksum_fnv64: u64,
    pub automation_mappings: Vec<AutomationMapping>,
    pub referenced_asset_ids: Vec<String>,
    pub bypassed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetKind {
    ImpulseResponse,
    AudioSample,
    MultiSampleMap,
    MidiClip,
    PresetBank,
}

impl AssetKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::ImpulseResponse => "脉冲响应 IR",
            Self::AudioSample => "音频采样",
            Self::MultiSampleMap => "多重采样映射表",
            Self::MidiClip => "MIDI 片段",
            Self::PresetBank => "预设音色库",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetEntry {
    pub asset_id: String,
    pub kind: AssetKind,
    pub relative_path: String,
    pub byte_size: u64,
    pub checksum_fnv64: u64,
    pub required: bool,
    pub original_platform: PlatformKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectTemplateBundleManifest {
    pub manifest_id: String,
    pub template_name: String,
    pub schema_version: SchemaVersion,
    pub author_platform: PlatformKind,
    pub sample_rate_policy: SampleRatePolicy,
    pub bit_depth_policy: BitDepthPolicy,
    pub tempo_bpm: f64,
    pub time_signature_num: u8,
    pub time_signature_den: u8,
    pub tracks: Vec<TrackSkeleton>,
    pub plugins: Vec<PluginDependency>,
    pub assets: Vec<AssetEntry>,
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathSecurityViolation {
    EmptyPath,
    ContainsNullByte,
    AbsoluteOrDrivePath,
    DirectoryTraversal,
    WindowsReservedDeviceName(String),
    IllegalCharacter(char),
    TrailingDotOrSpace(String),
    SegmentTooLong(usize),
    TotalPathTooLong(usize),
}

impl fmt::Display for PathSecurityViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPath => write!(f, "路径不能为空"),
            Self::ContainsNullByte => write!(f, "路径包含非法空字节"),
            Self::AbsoluteOrDrivePath => write!(f, "禁止使用绝对路径、盘符前缀或网络共享路径"),
            Self::DirectoryTraversal => write!(f, "检测到目录遍历父级跳转段"),
            Self::WindowsReservedDeviceName(n) => write!(f, "路径段“{}”命中 Windows 保留设备名", n),
            Self::IllegalCharacter(c) => {
                write!(f, "路径包含非法字符 '{}' (U+{:04X})", c, *c as u32)
            }
            Self::TrailingDotOrSpace(s) => write!(f, "路径段“{}”以句点或空格结尾", s),
            Self::SegmentTooLong(n) => {
                write!(f, "路径段长度 {} 超过上限 {}", n, MAX_PATH_SEGMENT_LEN)
            }
            Self::TotalPathTooLong(n) => {
                write!(f, "路径总长度 {} 超过上限 {}", n, MAX_RELATIVE_PATH_LEN)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct NormalizedBundlePath {
    canonical_posix: String,
    case_fold_key: String,
    segments: Vec<String>,
}

impl NormalizedBundlePath {
    pub fn as_posix(&self) -> &str {
        &self.canonical_posix
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseCollisionIssue {
    pub case_fold_key: String,
    pub colliding_paths: Vec<String>,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathRemapRule {
    pub prefix_token: String,
    pub target_roots: BTreeMap<PlatformKind, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostInstalledPlugin {
    pub plugin_uid: String,
    pub vendor: String,
    pub plugin_name: String,
    pub format: PluginFormat,
    pub installed_version: SchemaVersion,
    pub is_sampler: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostEnvironment {
    pub platform: PlatformKind,
    pub host_schema_version: SchemaVersion,
    pub host_sample_rate_hz: u32,
    pub host_bit_depth: BitDepthPolicy,
    pub installed_plugins: BTreeMap<String, HostInstalledPlugin>,
    pub available_asset_checksums: BTreeMap<String, u64>,
    pub existing_template_names: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DegradationReason {
    PluginNotInstalled,
    FormatUnsupportedOnPlatform {
        required_format: PluginFormat,
        host_platform: PlatformKind,
    },
    VersionTooOld {
        required: SchemaVersion,
        installed: SchemaVersion,
    },
    RequiredSamplerAssetsMissing {
        missing_asset_ids: Vec<String>,
    },
}

impl DegradationReason {
    pub fn description_zh(&self) -> String {
        match self {
            Self::PluginNotInstalled => "当前宿主未安装对应插件".to_string(),
            Self::FormatUnsupportedOnPlatform {
                required_format,
                host_platform,
            } => {
                format!(
                    "格式 {} 不支持在 {} 平台加载",
                    required_format.label_zh(),
                    host_platform.label_zh()
                )
            }
            Self::VersionTooOld {
                required,
                installed,
            } => format!("版本 {} 低于最低要求 {}", installed, required),
            Self::RequiredSamplerAssetsMissing { missing_asset_ids } => {
                format!("采样器关键资产缺失（{}）", missing_asset_ids.join("、"))
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GhostPlaceholder {
    pub slot_id: String,
    pub original_plugin_uid: String,
    pub original_plugin_name: String,
    pub original_vendor: String,
    pub original_format: PluginFormat,
    pub required_min_version: SchemaVersion,
    pub is_sampler: bool,
    pub preserved_state_blob: Vec<u8>,
    pub preserved_state_checksum_fnv64: u64,
    pub preserved_automation_mappings: Vec<AutomationMapping>,
    pub preserved_asset_ids: Vec<String>,
    pub was_bypassed: bool,
    pub reason: DegradationReason,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SlotLoadOutcome {
    Active {
        slot_id: String,
        plugin_uid: String,
        matched_version: SchemaVersion,
    },
    GhostDegraded(GhostPlaceholder),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RestoredPluginSlot {
    pub slot_id: String,
    pub plugin_uid: String,
    pub restored_version: SchemaVersion,
    pub restored_state_blob: Vec<u8>,
    pub restored_automation_mappings: Vec<AutomationMapping>,
    pub restored_asset_ids: Vec<String>,
    pub bypassed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictRenamePolicy {
    NumericSuffix,
    PlatformTagSuffix,
    TimestampTagSuffix(u64),
    RejectOnConflict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictResolution {
    pub original_name: String,
    pub resolved_name: String,
    pub renamed: bool,
    pub notice_zh: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
    Blocking,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditCategory {
    SchemaVersion,
    AudioFormat,
    CaseCollision,
    PluginDependency,
    AssetIntegrity,
    NameConflict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub code: String,
    pub severity: AuditSeverity,
    pub category: AuditCategory,
    pub target_id: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompatibilityGrade {
    FullyCompatible,
    DegradedRecoverable,
    IncompatibleBlocked,
}

impl CompatibilityGrade {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::FullyCompatible => "完全兼容",
            Self::DegradedRecoverable => "可降级无损占位加载",
            Self::IncompatibleBlocked => "不兼容已阻断",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TemplateCompatibilityAuditReport {
    pub manifest_id: String,
    pub grade: CompatibilityGrade,
    pub findings: Vec<AuditFinding>,
    pub slot_outcomes: Vec<SlotLoadOutcome>,
    pub ghost_placeholders: Vec<GhostPlaceholder>,
    pub remapped_asset_paths: BTreeMap<String, String>,
    pub resolved_template_name: ConflictResolution,
}

impl TemplateCompatibilityAuditReport {
    pub fn count_by_severity(&self, severity: AuditSeverity) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == severity)
            .count()
    }

    pub fn summary_zh(&self) -> String {
        let active = self
            .slot_outcomes
            .len()
            .saturating_sub(self.ghost_placeholders.len());
        format!(
            "模板“{}”审计结论：{}（阻断 {}、警告 {}；活跃插件 {}，无损占位 {}，重映射资产 {}）",
            self.manifest_id,
            self.grade.label_zh(),
            self.count_by_severity(AuditSeverity::Blocking),
            self.count_by_severity(AuditSeverity::Warning),
            active,
            self.ghost_placeholders.len(),
            self.remapped_asset_paths.len(),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BundleManifestError {
    EmptyField(&'static str),
    InvalidSampleRatePolicy(String),
    InvalidTempoOrTimeSignature(String),
    DuplicateIdentifier(&'static str, String),
    InvalidTrackTopology(String, String),
    MissingReference(&'static str, String, &'static str, String),
    PluginStateChecksumMismatch(String, u64, u64),
    UnsafeRelativePath(String, PathSecurityViolation),
    InvalidBundleRoot(String, String),
    TemplateNameConflictRejected(String),
    RenameCapacityExhausted(String),
    GhostRestoreRejected(String, String),
}

impl fmt::Display for BundleManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField(field) => write!(f, "必填字段“{}”不能为空", field),
            Self::InvalidSampleRatePolicy(r) => write!(f, "采样率策略非法：{}", r),
            Self::InvalidTempoOrTimeSignature(r) => write!(f, "速度或拍号配置非法：{}", r),
            Self::DuplicateIdentifier(k, id) => write!(f, "检测到重复的{}标识“{}”", k, id),
            Self::InvalidTrackTopology(id, r) => write!(f, "轨道“{}”拓扑结构非法：{}", id, r),
            Self::MissingReference(sk, sid, dk, did) => {
                write!(f, "{}“{}”引用了不存在的{}“{}”", sk, sid, dk, did)
            }
            Self::PluginStateChecksumMismatch(s, e, a) => {
                write!(
                    f,
                    "插件槽位“{}”参数块校验和不匹配：期望 0x{:016x}，实际 0x{:016x}",
                    s, e, a
                )
            }
            Self::UnsafeRelativePath(raw, v) => write!(f, "资产路径“{}”未通过安全校验：{}", raw, v),
            Self::InvalidBundleRoot(r, msg) => write!(f, "打包根目录“{}”无效：{}", r, msg),
            Self::TemplateNameConflictRejected(n) => {
                write!(f, "已存在同名模板“{}”，且策略禁止自动重命名", n)
            }
            Self::RenameCapacityExhausted(n) => write!(f, "模板“{}”冲突重命名次数已达上限", n),
            Self::GhostRestoreRejected(s, r) => write!(f, "占位槽位“{}”恢复失败：{}", s, r),
        }
    }
}

impl Error for BundleManifestError {}

pub fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn path_err(raw: &str, v: PathSecurityViolation) -> BundleManifestError {
    BundleManifestError::UnsafeRelativePath(raw.to_string(), v)
}

fn has_drive_prefix(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

fn validate_path_segment(raw: &str, seg: &str) -> Result<(), BundleManifestError> {
    use PathSecurityViolation as V;
    ensure!(
        seg.len() <= MAX_PATH_SEGMENT_LEN,
        path_err(raw, V::SegmentTooLong(seg.len()))
    );
    ensure!(
        !seg.ends_with('.') && !seg.ends_with(' '),
        path_err(raw, V::TrailingDotOrSpace(seg.to_string()))
    );
    for ch in seg.chars() {
        ensure!(
            !ch.is_control() && !matches!(ch, '<' | '>' | ':' | '"' | '|' | '?' | '*'),
            path_err(raw, V::IllegalCharacter(ch))
        );
    }
    let stem = seg.split('.').next().unwrap_or(seg);
    ensure!(
        !WINDOWS_RESERVED_NAMES.contains(&stem.to_ascii_uppercase().as_str()),
        path_err(raw, V::WindowsReservedDeviceName(seg.to_string()))
    );
    Ok(())
}

pub fn normalize_relative_path(raw: &str) -> Result<NormalizedBundlePath, BundleManifestError> {
    use PathSecurityViolation as V;
    let trimmed = raw.trim();
    ensure!(!trimmed.is_empty(), path_err(raw, V::EmptyPath));
    ensure!(
        !raw.as_bytes().contains(&0),
        path_err(raw, V::ContainsNullByte)
    );
    ensure!(
        !trimmed.starts_with('/') && !trimmed.starts_with('\\') && !has_drive_prefix(trimmed),
        path_err(raw, V::AbsoluteOrDrivePath)
    );
    let mut segments = Vec::new();
    for piece in trimmed.split(['/', '\\']) {
        if piece.is_empty() || piece == "." {
            continue;
        }
        ensure!(piece != "..", path_err(raw, V::DirectoryTraversal));
        validate_path_segment(raw, piece)?;
        segments.push(piece.to_string());
    }
    ensure!(!segments.is_empty(), path_err(raw, V::EmptyPath));
    let canonical_posix = segments.join("/");
    ensure!(
        canonical_posix.len() <= MAX_RELATIVE_PATH_LEN,
        path_err(raw, V::TotalPathTooLong(canonical_posix.len()))
    );
    let case_fold_key = canonical_posix.to_ascii_lowercase();
    Ok(NormalizedBundlePath {
        canonical_posix,
        case_fold_key,
        segments,
    })
}

pub fn detect_case_collisions(paths: &[NormalizedBundlePath]) -> Vec<CaseCollisionIssue> {
    let mut grouped: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for path in paths {
        grouped
            .entry(path.case_fold_key.clone())
            .or_default()
            .insert(path.canonical_posix.clone());
    }
    grouped
        .into_iter()
        .filter(|(_, set)| set.len() > 1)
        .map(|(case_fold_key, set)| {
            let colliding_paths: Vec<String> = set.into_iter().collect();
            let diagnostic_zh = format!("跨平台大小写路径冲突：{}", colliding_paths.join(" 与 "));
            CaseCollisionIssue {
                case_fold_key,
                colliding_paths,
                diagnostic_zh,
            }
        })
        .collect()
}

pub fn remap_path_to_platform(
    norm: &NormalizedBundlePath,
    target: PlatformKind,
    bundle_root: &str,
) -> Result<String, BundleManifestError> {
    let err =
        |m: &str| BundleManifestError::InvalidBundleRoot(bundle_root.to_string(), m.to_string());
    let trimmed = bundle_root.trim();
    ensure!(
        !trimmed.is_empty() && !trimmed.as_bytes().contains(&0),
        err("根目录为空或含空字节")
    );
    match target {
        PlatformKind::Windows => {
            ensure!(has_drive_prefix(trimmed), err("Windows 根目录须含盘符"));
            let root = trimmed.replace('/', "\\");
            Ok(format!(
                "{}\\{}",
                root.trim_end_matches('\\'),
                norm.segments.join("\\")
            ))
        }
        PlatformKind::MacOs | PlatformKind::Linux => {
            ensure!(trimmed.starts_with('/'), err("POSIX 根目录须以 '/' 开头"));
            Ok(format!(
                "{}/{}",
                trimmed.trim_end_matches('/'),
                norm.canonical_posix
            ))
        }
    }
}

pub fn remap_path_with_rules(
    raw_path: &str,
    target: PlatformKind,
    default_root: &str,
    rules: &[PathRemapRule],
) -> Result<String, BundleManifestError> {
    let trimmed = raw_path.trim();
    for rule in rules {
        if let Some(rest) = trimmed.strip_prefix(&rule.prefix_token) {
            let norm = normalize_relative_path(rest.trim_start_matches(['/', '\\']))?;
            let root = rule
                .target_roots
                .get(&target)
                .map(String::as_str)
                .unwrap_or(default_root);
            return remap_path_to_platform(&norm, target, root);
        }
    }
    remap_path_to_platform(&normalize_relative_path(trimmed)?, target, default_root)
}

pub fn validate_manifest(m: &ProjectTemplateBundleManifest) -> Result<(), BundleManifestError> {
    use BundleManifestError as E;
    ensure!(
        !m.manifest_id.trim().is_empty() && !m.template_name.trim().is_empty(),
        E::EmptyField("清单标识或模板名称")
    );
    m.sample_rate_policy.validate()?;
    ensure!(
        m.tempo_bpm.is_finite() && (20.0..=999.0).contains(&m.tempo_bpm),
        E::InvalidTempoOrTimeSignature(format!("速度 {:.2} BPM 越界", m.tempo_bpm))
    );
    ensure!(
        m.time_signature_num > 0
            && m.time_signature_num <= 32
            && matches!(m.time_signature_den, 1 | 2 | 4 | 8 | 16 | 32),
        E::InvalidTempoOrTimeSignature(format!(
            "拍号 {}/{} 无效",
            m.time_signature_num, m.time_signature_den
        ))
    );

    let mut asset_ids = BTreeSet::new();
    let mut norm_paths = BTreeSet::new();
    for a in &m.assets {
        ensure!(!a.asset_id.trim().is_empty(), E::EmptyField("资产标识"));
        ensure!(
            asset_ids.insert(a.asset_id.clone()),
            E::DuplicateIdentifier("资产", a.asset_id.clone())
        );
        let p = normalize_relative_path(&a.relative_path)?;
        ensure!(
            norm_paths.insert(p.canonical_posix),
            E::DuplicateIdentifier("资产路径", a.relative_path.clone())
        );
    }

    let mut slot_ids = BTreeSet::new();
    for p in &m.plugins {
        ensure!(
            !p.slot_id.trim().is_empty() && !p.plugin_uid.trim().is_empty(),
            E::EmptyField("插件标识")
        );
        ensure!(
            slot_ids.insert(p.slot_id.clone()),
            E::DuplicateIdentifier("插件槽位", p.slot_id.clone())
        );
        let actual = compute_fnv1a_64(&p.state_blob);
        ensure!(
            actual == p.state_checksum_fnv64,
            E::PluginStateChecksumMismatch(p.slot_id.clone(), p.state_checksum_fnv64, actual)
        );
        for aid in &p.referenced_asset_ids {
            ensure!(
                asset_ids.contains(aid),
                E::MissingReference("插件槽位", p.slot_id.clone(), "资产", aid.clone())
            );
        }
    }
    validate_tracks(&m.tracks, &slot_ids)
}

fn validate_tracks(
    tracks: &[TrackSkeleton],
    slot_ids: &BTreeSet<String>,
) -> Result<(), BundleManifestError> {
    use BundleManifestError as E;
    let mut map: BTreeMap<&str, &TrackSkeleton> = BTreeMap::new();
    let mut master_count = 0usize;
    for t in tracks {
        ensure!(
            !t.track_id.trim().is_empty() && !t.display_name.trim().is_empty(),
            E::EmptyField("轨道名称或标识")
        );
        ensure!(
            map.insert(t.track_id.as_str(), t).is_none(),
            E::DuplicateIdentifier("轨道", t.track_id.clone())
        );
        if t.role == TrackRole::MasterBus {
            master_count += 1;
            ensure!(
                t.parent_track_id.is_none(),
                E::InvalidTrackTopology(t.track_id.clone(), "主输出总线不能挂载父轨道".to_string())
            );
        }
        ensure!(
            (t.channel_count > 0 || t.role == TrackRole::VcaControl)
                && t.initial_pan.is_finite()
                && (-1.0..=1.0).contains(&t.initial_pan),
            E::InvalidTrackTopology(t.track_id.clone(), "声道数或声像参数越界".to_string())
        );
        for sid in &t.plugin_slot_ids {
            ensure!(
                slot_ids.contains(sid),
                E::MissingReference("轨道", t.track_id.clone(), "插件槽位", sid.clone())
            );
        }
    }
    ensure!(
        master_count <= 1,
        E::InvalidTrackTopology(
            "master".to_string(),
            format!("主输出总线数量 {} 超过上限", master_count)
        )
    );
    for t in tracks {
        if let Some(pid) = &t.parent_track_id {
            ensure!(
                map.contains_key(pid.as_str()),
                E::MissingReference("轨道", t.track_id.clone(), "父轨道", pid.clone())
            );
        }
        for dst in &t.send_targets {
            ensure!(
                map.contains_key(dst.as_str()),
                E::MissingReference("轨道发送", t.track_id.clone(), "目标轨道", dst.clone())
            );
            ensure!(
                dst != &t.track_id,
                E::InvalidTrackTopology(t.track_id.clone(), "禁止轨道向自身反馈发送".to_string())
            );
        }
        let mut seen = BTreeSet::new();
        let mut cur = Some(t.track_id.as_str());
        while let Some(id) = cur {
            ensure!(
                seen.insert(id),
                E::InvalidTrackTopology(t.track_id.clone(), "轨道父子层级存在循环引用".to_string())
            );
            cur = map.get(id).and_then(|x| x.parent_track_id.as_deref());
        }
    }
    Ok(())
}

fn find_free_name(
    existing: &BTreeSet<String>,
    orig: &str,
    base: &str,
    sep: (&str, &str),
    label: &str,
) -> Result<ConflictResolution, BundleManifestError> {
    let mut cand = base.to_string();
    for idx in 1..=MAX_RENAME_ATTEMPTS {
        if idx > 1 {
            cand = format!("{}{}{}{}", base, sep.0, idx, sep.1);
        }
        if !existing.contains(&cand) {
            let notice = format!("同名模板“{}”已按{}策略重命名为“{}”", orig, label, cand);
            return Ok(ConflictResolution {
                original_name: orig.to_string(),
                resolved_name: cand,
                renamed: true,
                notice_zh: Some(notice),
            });
        }
    }
    Err(BundleManifestError::RenameCapacityExhausted(
        orig.to_string(),
    ))
}

pub fn resolve_template_name_conflict(
    desired: &str,
    existing: &BTreeSet<String>,
    policy: ConflictRenamePolicy,
    platform: PlatformKind,
) -> Result<ConflictResolution, BundleManifestError> {
    let trimmed = desired.trim();
    ensure!(
        !trimmed.is_empty(),
        BundleManifestError::EmptyField("模板名称")
    );
    if !existing.contains(trimmed) {
        return Ok(ConflictResolution {
            original_name: trimmed.to_string(),
            resolved_name: trimmed.to_string(),
            renamed: false,
            notice_zh: None,
        });
    }
    match policy {
        ConflictRenamePolicy::RejectOnConflict => Err(
            BundleManifestError::TemplateNameConflictRejected(trimmed.to_string()),
        ),
        ConflictRenamePolicy::NumericSuffix => {
            find_free_name(existing, trimmed, trimmed, (" (", ")"), "序号")
        }
        ConflictRenamePolicy::PlatformTagSuffix => find_free_name(
            existing,
            trimmed,
            &format!("{} [{}]", trimmed, platform.label_zh()),
            (" (", ")"),
            "平台标记",
        ),
        ConflictRenamePolicy::TimestampTagSuffix(stamp) => find_free_name(
            existing,
            trimmed,
            &format!("{}_{}", trimmed, stamp),
            ("_", ""),
            "时间戳",
        ),
    }
}

pub fn build_ghost_placeholder(
    plugin: &PluginDependency,
    reason: DegradationReason,
) -> GhostPlaceholder {
    let role_zh = if plugin.is_sampler {
        "采样器"
    } else {
        "插件"
    };
    let diagnostic_zh = format!(
        "槽位“{}”的{}“{}”已降级为无损占位符：{}；保留 {} 字节参数块与 {} 条自动化映射",
        plugin.slot_id,
        role_zh,
        plugin.plugin_name,
        reason.description_zh(),
        plugin.state_blob.len(),
        plugin.automation_mappings.len(),
    );
    GhostPlaceholder {
        slot_id: plugin.slot_id.clone(),
        original_plugin_uid: plugin.plugin_uid.clone(),
        original_plugin_name: plugin.plugin_name.clone(),
        original_vendor: plugin.vendor.clone(),
        original_format: plugin.format,
        required_min_version: plugin.min_version,
        is_sampler: plugin.is_sampler,
        preserved_state_blob: plugin.state_blob.clone(),
        preserved_state_checksum_fnv64: plugin.state_checksum_fnv64,
        preserved_automation_mappings: plugin.automation_mappings.clone(),
        preserved_asset_ids: plugin.referenced_asset_ids.clone(),
        was_bypassed: plugin.bypassed,
        reason,
        diagnostic_zh,
    }
}

pub fn evaluate_plugin_slot(
    plugin: &PluginDependency,
    host: &HostEnvironment,
    verified_assets: &BTreeSet<String>,
) -> SlotLoadOutcome {
    use DegradationReason as R;
    let degrade = |r: R| SlotLoadOutcome::GhostDegraded(build_ghost_placeholder(plugin, r));
    if !plugin.format.is_supported_on(host.platform) {
        return degrade(R::FormatUnsupportedOnPlatform {
            required_format: plugin.format,
            host_platform: host.platform,
        });
    }
    let Some(inst) = host.installed_plugins.get(&plugin.plugin_uid) else {
        return degrade(R::PluginNotInstalled);
    };
    if inst.format != plugin.format {
        return degrade(R::FormatUnsupportedOnPlatform {
            required_format: plugin.format,
            host_platform: host.platform,
        });
    }
    if !inst.installed_version.satisfies_minimum(plugin.min_version) {
        return degrade(R::VersionTooOld {
            required: plugin.min_version,
            installed: inst.installed_version,
        });
    }
    if plugin.is_sampler {
        let missing: Vec<String> = plugin
            .referenced_asset_ids
            .iter()
            .filter(|id| !verified_assets.contains(*id))
            .cloned()
            .collect();
        if !missing.is_empty() {
            return degrade(R::RequiredSamplerAssetsMissing {
                missing_asset_ids: missing,
            });
        }
    }
    SlotLoadOutcome::Active {
        slot_id: plugin.slot_id.clone(),
        plugin_uid: plugin.plugin_uid.clone(),
        matched_version: inst.installed_version,
    }
}

pub fn try_restore_ghost_placeholder(
    ph: &GhostPlaceholder,
    host: &HostEnvironment,
    verified_assets: &BTreeSet<String>,
) -> Result<RestoredPluginSlot, BundleManifestError> {
    use BundleManifestError as E;
    let actual = compute_fnv1a_64(&ph.preserved_state_blob);
    ensure!(
        actual == ph.preserved_state_checksum_fnv64,
        E::PluginStateChecksumMismatch(
            ph.slot_id.clone(),
            ph.preserved_state_checksum_fnv64,
            actual
        )
    );
    ensure!(
        ph.original_format.is_supported_on(host.platform),
        E::GhostRestoreRejected(ph.slot_id.clone(), "当前平台不支持原始插件格式".to_string())
    );
    let Some(inst) = host.installed_plugins.get(&ph.original_plugin_uid) else {
        return Err(E::GhostRestoreRejected(
            ph.slot_id.clone(),
            format!("宿主未安装插件“{}”", ph.original_plugin_name),
        ));
    };
    ensure!(
        inst.format == ph.original_format
            && inst
                .installed_version
                .satisfies_minimum(ph.required_min_version),
        E::GhostRestoreRejected(
            ph.slot_id.clone(),
            format!("版本 {} 或格式不符", inst.installed_version)
        )
    );
    if ph.is_sampler {
        let missing: Vec<String> = ph
            .preserved_asset_ids
            .iter()
            .filter(|id| !verified_assets.contains(*id))
            .cloned()
            .collect();
        ensure!(
            missing.is_empty(),
            E::GhostRestoreRejected(
                ph.slot_id.clone(),
                format!("采样器资产仍缺失：{}", missing.join("、"))
            )
        );
    }
    Ok(RestoredPluginSlot {
        slot_id: ph.slot_id.clone(),
        plugin_uid: ph.original_plugin_uid.clone(),
        restored_version: inst.installed_version,
        restored_state_blob: ph.preserved_state_blob.clone(),
        restored_automation_mappings: ph.preserved_automation_mappings.clone(),
        restored_asset_ids: ph.preserved_asset_ids.clone(),
        bypassed: ph.was_bypassed,
    })
}

pub fn audit_and_plan_template_load(
    manifest: &ProjectTemplateBundleManifest,
    host: &HostEnvironment,
    bundle_root: &str,
    rename_policy: ConflictRenamePolicy,
) -> Result<TemplateCompatibilityAuditReport, BundleManifestError> {
    use AuditCategory as C;
    use AuditSeverity as S;
    validate_manifest(manifest)?;
    let resolved_template_name = resolve_template_name_conflict(
        &manifest.template_name,
        &host.existing_template_names,
        rename_policy,
        host.platform,
    )?;

    let mut findings = Vec::new();
    let mut add = |code: &str, sev: S, cat: C, tgt: &str, msg: String| {
        findings.push(AuditFinding {
            code: code.to_string(),
            severity: sev,
            category: cat,
            target_id: tgt.to_string(),
            message_zh: msg,
        });
    };

    if let Some(notice) = &resolved_template_name.notice_zh {
        add(
            "ARCH_W83_NAME_CONFLICT",
            S::Info,
            C::NameConflict,
            &manifest.template_name,
            notice.clone(),
        );
    }
    if !manifest
        .schema_version
        .is_compatible_with_host(host.host_schema_version)
    {
        let m = format!(
            "清单版本 {} 与宿主 {} 不兼容",
            manifest.schema_version, host.host_schema_version
        );
        add(
            "ARCH_W83_SCHEMA_INCOMPATIBLE",
            S::Blocking,
            C::SchemaVersion,
            &manifest.manifest_id,
            m,
        );
    }

    let hz = host.host_sample_rate_hz;
    let mid = manifest.manifest_id.as_str();
    match manifest.sample_rate_policy {
        SampleRatePolicy::Strict(req) if hz != req => {
            add(
                "ARCH_W83_SR_STRICT",
                S::Blocking,
                C::AudioFormat,
                mid,
                format!("要求严格采样率 {} Hz，宿主为 {} Hz", req, hz),
            );
        }
        SampleRatePolicy::ResampleOnLoad {
            target_hz,
            min_hz,
            max_hz,
        } => {
            if hz < min_hz || hz > max_hz {
                add(
                    "ARCH_W83_SR_RANGE",
                    S::Error,
                    C::AudioFormat,
                    mid,
                    format!("宿主采样率 {} Hz 超出区间 [{}, {}]", hz, min_hz, max_hz),
                );
            } else if hz != target_hz {
                add(
                    "ARCH_W83_SR_RESAMPLE",
                    S::Warning,
                    C::AudioFormat,
                    mid,
                    format!("采样率 {} Hz 将重采样适配宿主 {} Hz", target_hz, hz),
                );
            }
        }
        SampleRatePolicy::AdoptHost => {
            add(
                "ARCH_W83_SR_ADOPT",
                S::Info,
                C::AudioFormat,
                mid,
                format!("模板自动适配宿主采样率 {} Hz", hz),
            );
        }
        SampleRatePolicy::Strict(_) => {}
    }
    if host.host_bit_depth.precision_rank() < manifest.bit_depth_policy.precision_rank() {
        let m = format!(
            "宿主位深（{}）低于模板位深（{}）",
            host.host_bit_depth.label_zh(),
            manifest.bit_depth_policy.label_zh()
        );
        add("ARCH_W83_BIT_DEPTH", S::Warning, C::AudioFormat, mid, m);
    }

    let mut normalized_paths = Vec::new();
    let mut remapped_asset_paths = BTreeMap::new();
    let mut verified_assets = BTreeSet::new();
    for a in &manifest.assets {
        let norm = normalize_relative_path(&a.relative_path)?;
        let mapped = remap_path_to_platform(&norm, host.platform, bundle_root)?;
        remapped_asset_paths.insert(a.asset_id.clone(), mapped);
        normalized_paths.push(norm);
        match host.available_asset_checksums.get(&a.asset_id) {
            Some(act) if *act == a.checksum_fnv64 => {
                verified_assets.insert(a.asset_id.clone());
            }
            Some(act) => {
                let sev = if a.required { S::Blocking } else { S::Warning };
                let m = format!(
                    "{}“{}”校验和不匹配（期望 0x{:016x}，实际 0x{:016x}）",
                    a.kind.label_zh(),
                    a.asset_id,
                    a.checksum_fnv64,
                    act
                );
                add(
                    "ARCH_W83_ASSET_CORRUPT",
                    sev,
                    C::AssetIntegrity,
                    &a.asset_id,
                    m,
                );
            }
            None => {
                let sev = if a.required { S::Error } else { S::Warning };
                let m = format!(
                    "缺少{}“{}”（{}）",
                    a.kind.label_zh(),
                    a.asset_id,
                    a.relative_path
                );
                add(
                    "ARCH_W83_ASSET_MISSING",
                    sev,
                    C::AssetIntegrity,
                    &a.asset_id,
                    m,
                );
            }
        }
    }

    for col in detect_case_collisions(&normalized_paths) {
        let sev = if host.platform.is_case_insensitive_default() {
            S::Blocking
        } else {
            S::Warning
        };
        add(
            "ARCH_W83_CASE_COLLISION",
            sev,
            C::CaseCollision,
            &col.case_fold_key,
            col.diagnostic_zh,
        );
    }

    let mut slot_outcomes = Vec::new();
    let mut ghost_placeholders = Vec::new();
    for plugin in &manifest.plugins {
        let outcome = evaluate_plugin_slot(plugin, host, &verified_assets);
        if let SlotLoadOutcome::GhostDegraded(ph) = &outcome {
            add(
                "ARCH_W83_GHOST_DEGRADED",
                S::Warning,
                C::PluginDependency,
                &plugin.slot_id,
                ph.diagnostic_zh.clone(),
            );
            ghost_placeholders.push(ph.clone());
        }
        slot_outcomes.push(outcome);
    }

    let grade = if findings.iter().any(|f| f.severity == S::Blocking) {
        CompatibilityGrade::IncompatibleBlocked
    } else if !ghost_placeholders.is_empty()
        || findings
            .iter()
            .any(|f| matches!(f.severity, S::Warning | S::Error))
    {
        CompatibilityGrade::DegradedRecoverable
    } else {
        CompatibilityGrade::FullyCompatible
    };

    Ok(TemplateCompatibilityAuditReport {
        manifest_id: manifest.manifest_id.clone(),
        grade,
        findings,
        slot_outcomes,
        ghost_placeholders,
        remapped_asset_paths,
        resolved_template_name,
    })
}

#[cfg(test)]
mod tests;
