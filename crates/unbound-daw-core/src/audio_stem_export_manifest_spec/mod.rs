use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const SUPPORTED_SAMPLE_RATES_HZ: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];
const MAX_CUSTOM_CHANNELS: u16 = 64;
const MAX_TEMPLATE_LEN: usize = 128;
const MAX_STEM_COUNT: usize = 1024;
const MAX_PROJECT_ID_LEN: usize = 128;
const MAX_PROJECT_NAME_LEN: usize = 256;
const MIN_LOUDNESS_LUFS: f64 = -70.0;
const MAX_LOUDNESS_LUFS: f64 = -5.0;
const MIN_TRUE_PEAK_DBTP: f64 = -20.0;
const MAX_TRUE_PEAK_DBTP: f64 = 0.0;
const MIN_LRA_LU: f64 = 0.0;
const MAX_LRA_LU: f64 = 30.0;
const MIN_TOLERANCE_LU: f64 = 0.1;
const MAX_TOLERANCE_LU: f64 = 6.0;
const SUPPORTED_MANIFEST_VERSION: u16 = 1;

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

const SHA256_INIT: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

const RESERVED_WIN_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BitDepth {
    Int16,
    Int24,
    Int32,
    Float32,
    Float64,
}

impl BitDepth {
    pub fn bits(self) -> u16 {
        match self {
            Self::Int16 => 16,
            Self::Int24 => 24,
            Self::Int32 | Self::Float32 => 32,
            Self::Float64 => 64,
        }
    }

    pub fn is_float(self) -> bool {
        matches!(self, Self::Float32 | Self::Float64)
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::Int16 => "i16",
            Self::Int24 => "i24",
            Self::Int32 => "i32",
            Self::Float32 => "f32",
            Self::Float64 => "f64",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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

    pub fn tag(self) -> &'static str {
        match self {
            Self::Mono => "mono",
            Self::Stereo => "stereo",
            Self::Lcr => "lcr",
            Self::Quad => "quad",
            Self::Surround51 => "5.1",
            Self::Surround71 => "7.1",
            Self::Atmos714 => "7.1.4",
            Self::Custom(_) => "custom",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioExportFormat {
    Wav,
    Bwf,
    Aiff,
    Flac,
    OggVorbis,
    Mp3,
    Opus,
}

impl AudioExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav | Self::Bwf => "wav",
            Self::Aiff => "aiff",
            Self::Flac => "flac",
            Self::OggVorbis => "ogg",
            Self::Mp3 => "mp3",
            Self::Opus => "opus",
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Bwf => "bwf",
            Self::Aiff => "aiff",
            Self::Flac => "flac",
            Self::OggVorbis => "ogg_vorbis",
            Self::Mp3 => "mp3",
            Self::Opus => "opus",
        }
    }

    pub fn supports_float(self) -> bool {
        matches!(self, Self::Wav | Self::Bwf | Self::Aiff)
    }

    pub fn max_channels(self) -> u16 {
        match self {
            Self::Mp3 => 2,
            Self::Flac => 8,
            Self::OggVorbis | Self::Opus => 255,
            Self::Wav | Self::Bwf | Self::Aiff => MAX_CUSTOM_CHANNELS,
        }
    }

    pub fn supports_sample_rate(self, rate_hz: u32) -> bool {
        match self {
            Self::Mp3 => matches!(rate_hz, 44_100 | 48_000),
            Self::Opus => rate_hz == 48_000,
            Self::Wav | Self::Bwf | Self::Aiff | Self::Flac | Self::OggVorbis => {
                SUPPORTED_SAMPLE_RATES_HZ.contains(&rate_hz)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemKind {
    AudioTrack,
    Bus,
    Vca,
    ReturnFx,
    Master,
    Submix,
    ClickGuide,
}

impl StemKind {
    pub fn tag(self) -> &'static str {
        match self {
            Self::AudioTrack => "audio_track",
            Self::Bus => "bus",
            Self::Vca => "vca",
            Self::ReturnFx => "return_fx",
            Self::Master => "master",
            Self::Submix => "submix",
            Self::ClickGuide => "click_guide",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessTarget {
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
    pub max_lra_lu: Option<f64>,
    pub tolerance_lu: f64,
}

impl LoudnessTarget {
    pub fn broadcast_ebu_r128() -> Self {
        Self {
            integrated_lufs: -23.0,
            true_peak_dbtp: -1.0,
            max_lra_lu: Some(15.0),
            tolerance_lu: 1.0,
        }
    }

    pub fn streaming_minus_14() -> Self {
        Self {
            integrated_lufs: -14.0,
            true_peak_dbtp: -1.0,
            max_lra_lu: Some(12.0),
            tolerance_lu: 0.5,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemEntry {
    pub id: String,
    pub display_name: String,
    pub kind: StemKind,
    pub channel_layout: ChannelLayout,
    pub naming_template: String,
    pub format_override: Option<AudioExportFormat>,
    pub bit_depth_override: Option<BitDepth>,
    pub loudness_override: Option<LoudnessTarget>,
    pub depends_on: Vec<String>,
    pub start_sample: u64,
    pub end_sample: u64,
    pub tail_ms: u32,
    pub normalize: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemExportManifest {
    pub manifest_version: u16,
    pub project_id: String,
    pub project_name: String,
    pub default_sample_rate_hz: u32,
    pub default_bit_depth: BitDepth,
    pub default_format: AudioExportFormat,
    pub default_loudness: Option<LoudnessTarget>,
    pub stems: Vec<StemEntry>,
    pub created_epoch_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StemManifestError {
    UnsupportedManifestVersion(u16),
    EmptyProjectId,
    ProjectIdTooLong,
    EmptyProjectName,
    ProjectNameTooLong,
    EmptyStemList,
    TooManyStems,
    UnsupportedSampleRate(u32),
    InvalidChannelCount(u16),
    IncompatibleFormatBitDepth {
        format: AudioExportFormat,
        bit_depth: BitDepth,
    },
    FormatChannelLimitExceeded {
        format: AudioExportFormat,
        channels: u16,
        max_channels: u16,
    },
    FormatSampleRateUnsupported {
        format: AudioExportFormat,
        sample_rate_hz: u32,
    },
    InvalidLoudnessValue(&'static str),
    EmptyStemId,
    DuplicateStemId(String),
    EmptyStemDisplayName(String),
    EmptyNamingTemplate(String),
    NamingTemplateTooLong(String),
    IllegalTemplateCharacter {
        stem_id: String,
        ch: char,
    },
    ReservedTemplateName {
        stem_id: String,
        name: String,
    },
    TemplatePathTraversal(String),
    TemplateTrailingChar(String),
    DuplicateRenderedFilename(String),
    InvalidSampleRange {
        stem_id: String,
        start: u64,
        end: u64,
    },
    SelfDependency(String),
    DanglingDependency {
        stem_id: String,
        missing_dep: String,
    },
    DuplicateDependency {
        stem_id: String,
        dep_id: String,
    },
    DependencyCycle(Vec<String>),
    InvalidStateTransition {
        from: ExportBatchPhase,
        to: ExportBatchPhase,
    },
    EmptyManifestHash,
    DuplicateStagedArtifact(String),
    UnknownStagedArtifact(String),
    NoArtifactsToCommit,
    RollbackNotAllowed(ExportBatchPhase),
    EmptyRollbackReason,
}

impl StemManifestError {
    pub fn static_message(&self) -> &'static str {
        match self {
            Self::UnsupportedManifestVersion(_) => "不支持的导出清单版本号",
            Self::EmptyProjectId => "工程标识不能为空",
            Self::ProjectIdTooLong => "工程标识长度超过上限",
            Self::EmptyProjectName => "工程名称不能为空",
            Self::ProjectNameTooLong => "工程名称长度超过上限",
            Self::EmptyStemList => "分轨导出清单不能为空",
            Self::TooManyStems => "分轨数量超过单批次导出上限",
            Self::UnsupportedSampleRate(_) => "不支持的目标采样率",
            Self::InvalidChannelCount(_) => "自定义声道数量超出有效范围",
            Self::IncompatibleFormatBitDepth { .. } => "导出格式与位深组合不兼容",
            Self::FormatChannelLimitExceeded { .. } => "声道数量超出导出格式上限",
            Self::FormatSampleRateUnsupported { .. } => "目标采样率不受该导出格式支持",
            Self::InvalidLoudnessValue(_) => "响度或真峰值目标参数无效",
            Self::EmptyStemId => "分轨标识不能为空",
            Self::DuplicateStemId(_) => "存在重复的分轨标识",
            Self::EmptyStemDisplayName(_) => "分轨显示名称不能为空",
            Self::EmptyNamingTemplate(_) => "分轨命名模板不能为空",
            Self::NamingTemplateTooLong(_) => "分轨命名模板长度超过上限",
            Self::IllegalTemplateCharacter { .. } => "分轨命名模板包含非法字符",
            Self::ReservedTemplateName { .. } => "分轨命名模板命中系统保留文件名",
            Self::TemplatePathTraversal(_) => "分轨命名模板包含越界路径片段",
            Self::TemplateTrailingChar(_) => "分轨命名模板不得以空格或点号结尾",
            Self::DuplicateRenderedFilename(_) => "分轨导出文件名发生重复冲突",
            Self::InvalidSampleRange { .. } => "分轨导出采样区间无效",
            Self::SelfDependency(_) => "分轨存在自依赖",
            Self::DanglingDependency { .. } => "分轨引用了不存在的依赖项",
            Self::DuplicateDependency { .. } => "分轨存在重复依赖声明",
            Self::DependencyCycle(_) => "导出依赖拓扑存在循环依赖",
            Self::InvalidStateTransition { .. } => "原子导出状态机发生非法状态转移",
            Self::EmptyManifestHash => "清单哈希值不能为空",
            Self::DuplicateStagedArtifact(_) => "暂存产物标识重复",
            Self::UnknownStagedArtifact(_) => "未找到指定的暂存产物",
            Self::NoArtifactsToCommit => "当前批次没有任何可提交的暂存产物",
            Self::RollbackNotAllowed(_) => "当前阶段不允许触发回滚",
            Self::EmptyRollbackReason => "回滚原因不能为空",
        }
    }
}

impl fmt::Display for StemManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLoudnessValue(detail) => {
                write!(f, "响度或真峰值目标参数无效：{}", detail)
            }
            Self::UnsupportedManifestVersion(v) => {
                write!(f, "不支持的导出清单版本号：{}", v)
            }
            Self::UnsupportedSampleRate(sr) => {
                write!(f, "不支持的目标采样率：{} 赫兹", sr)
            }
            Self::InvalidChannelCount(ch) => {
                write!(f, "自定义声道数量超出有效范围：{}", ch)
            }
            Self::DuplicateStemId(id) => {
                write!(f, "存在重复的分轨标识：{}", id)
            }
            Self::DuplicateRenderedFilename(name) => {
                write!(f, "分轨导出文件名发生重复冲突：{}", name)
            }
            Self::DanglingDependency {
                stem_id,
                missing_dep,
            } => {
                write!(
                    f,
                    "分轨引用了不存在的依赖项：{} -> {}",
                    stem_id, missing_dep
                )
            }
            Self::DependencyCycle(nodes) => {
                write!(f, "导出依赖拓扑存在循环依赖：{}", nodes.join(" -> "))
            }
            Self::InvalidStateTransition { from, to } => {
                write!(
                    f,
                    "原子导出状态机发生非法状态转移：{} -> {}",
                    from.label(),
                    to.label()
                )
            }
            other => write!(f, "{}", other.static_message()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedStemOutput {
    pub stem_id: String,
    pub rendered_filename: String,
    pub format: AudioExportFormat,
    pub bit_depth: BitDepth,
    pub sample_rate_hz: u32,
    pub channels: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedManifestReport {
    pub manifest_sha256_hex: String,
    pub execution_order: Vec<String>,
    pub parallel_waves: Vec<Vec<String>>,
    pub outputs: Vec<ResolvedStemOutput>,
}

pub fn render_stem_filename(template: &str, stem: &StemEntry, format: AudioExportFormat) -> String {
    let base = template
        .replace("{id}", &stem.id)
        .replace("{name}", &stem.display_name)
        .replace("{kind}", stem.kind.tag())
        .replace("{layout}", stem.channel_layout.tag());
    format!("{}.{}", base, format.extension())
}

fn validate_loudness_target(target: LoudnessTarget) -> Result<(), StemManifestError> {
    if !target.integrated_lufs.is_finite()
        || target.integrated_lufs < MIN_LOUDNESS_LUFS
        || target.integrated_lufs > MAX_LOUDNESS_LUFS
    {
        return Err(StemManifestError::InvalidLoudnessValue(
            "综合响度超出允许区间",
        ));
    }
    if !target.true_peak_dbtp.is_finite()
        || target.true_peak_dbtp < MIN_TRUE_PEAK_DBTP
        || target.true_peak_dbtp > MAX_TRUE_PEAK_DBTP
    {
        return Err(StemManifestError::InvalidLoudnessValue(
            "真峰值上限超出允许区间",
        ));
    }
    if let Some(lra) = target.max_lra_lu
        && (!lra.is_finite() || lra < MIN_LRA_LU || lra > MAX_LRA_LU)
    {
        return Err(StemManifestError::InvalidLoudnessValue(
            "响度动态范围上限超出允许区间",
        ));
    }
    if !target.tolerance_lu.is_finite()
        || target.tolerance_lu < MIN_TOLERANCE_LU
        || target.tolerance_lu > MAX_TOLERANCE_LU
    {
        return Err(StemManifestError::InvalidLoudnessValue(
            "响度容差超出允许区间",
        ));
    }
    Ok(())
}

fn is_illegal_filename_char(ch: char) -> bool {
    matches!(ch, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || ch.is_control()
}

fn extract_stem_prefix(value: &str) -> &str {
    match value.split('.').next() {
        Some(part) => part,
        None => value,
    }
}

fn validate_template_string(stem_id: &str, value: &str) -> Result<(), StemManifestError> {
    if value.trim().is_empty() {
        return Err(StemManifestError::EmptyNamingTemplate(stem_id.to_owned()));
    }
    if value.chars().count() > MAX_TEMPLATE_LEN {
        return Err(StemManifestError::NamingTemplateTooLong(stem_id.to_owned()));
    }
    if value.contains("..") {
        return Err(StemManifestError::TemplatePathTraversal(stem_id.to_owned()));
    }
    if value.ends_with(' ') || value.ends_with('.') {
        return Err(StemManifestError::TemplateTrailingChar(stem_id.to_owned()));
    }
    for ch in value.chars() {
        if is_illegal_filename_char(ch) {
            return Err(StemManifestError::IllegalTemplateCharacter {
                stem_id: stem_id.to_owned(),
                ch,
            });
        }
    }
    let upper = value.to_ascii_uppercase();
    let stem_part = extract_stem_prefix(&upper);
    if RESERVED_WIN_NAMES.contains(&stem_part) {
        return Err(StemManifestError::ReservedTemplateName {
            stem_id: stem_id.to_owned(),
            name: value.to_owned(),
        });
    }
    Ok(())
}

fn validate_rendered_filename(stem_id: &str, filename: &str) -> Result<(), StemManifestError> {
    if filename.trim().is_empty() {
        return Err(StemManifestError::EmptyNamingTemplate(stem_id.to_owned()));
    }
    if filename.contains("..") {
        return Err(StemManifestError::TemplatePathTraversal(stem_id.to_owned()));
    }
    for ch in filename.chars() {
        if is_illegal_filename_char(ch) {
            return Err(StemManifestError::IllegalTemplateCharacter {
                stem_id: stem_id.to_owned(),
                ch,
            });
        }
    }
    let upper_base = extract_stem_prefix(filename).to_ascii_uppercase();
    if RESERVED_WIN_NAMES.contains(&upper_base.as_str()) {
        return Err(StemManifestError::ReservedTemplateName {
            stem_id: stem_id.to_owned(),
            name: filename.to_owned(),
        });
    }
    Ok(())
}

fn validate_format_combo(
    format: AudioExportFormat,
    bit_depth: BitDepth,
    sample_rate_hz: u32,
    layout: ChannelLayout,
) -> Result<(), StemManifestError> {
    let channels = layout.channel_count();
    if channels == 0 || channels > MAX_CUSTOM_CHANNELS {
        return Err(StemManifestError::InvalidChannelCount(channels));
    }
    if !format.supports_sample_rate(sample_rate_hz) {
        return Err(StemManifestError::FormatSampleRateUnsupported {
            format,
            sample_rate_hz,
        });
    }
    if bit_depth.is_float() && !format.supports_float() {
        return Err(StemManifestError::IncompatibleFormatBitDepth { format, bit_depth });
    }
    let max_channels = format.max_channels();
    if channels > max_channels {
        return Err(StemManifestError::FormatChannelLimitExceeded {
            format,
            channels,
            max_channels,
        });
    }
    Ok(())
}

pub fn resolve_export_topology(
    stems: &[StemEntry],
) -> Result<(Vec<String>, Vec<Vec<String>>), StemManifestError> {
    let mut all_ids = BTreeSet::new();
    for stem in stems {
        if stem.id.trim().is_empty() {
            return Err(StemManifestError::EmptyStemId);
        }
        if !all_ids.insert(stem.id.clone()) {
            return Err(StemManifestError::DuplicateStemId(stem.id.clone()));
        }
    }

    let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
    let mut dependents: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for id in &all_ids {
        indegree.insert(id.clone(), 0);
        dependents.insert(id.clone(), Vec::new());
    }

    for stem in stems {
        let mut seen_deps = BTreeSet::new();
        for dep in &stem.depends_on {
            if dep == &stem.id {
                return Err(StemManifestError::SelfDependency(stem.id.clone()));
            }
            if !all_ids.contains(dep) {
                return Err(StemManifestError::DanglingDependency {
                    stem_id: stem.id.clone(),
                    missing_dep: dep.clone(),
                });
            }
            if !seen_deps.insert(dep.clone()) {
                return Err(StemManifestError::DuplicateDependency {
                    stem_id: stem.id.clone(),
                    dep_id: dep.clone(),
                });
            }
            if let Some(list) = dependents.get_mut(dep) {
                list.push(stem.id.clone());
            }
            if let Some(deg) = indegree.get_mut(&stem.id) {
                *deg += 1;
            }
        }
    }

    for list in dependents.values_mut() {
        list.sort();
    }

    let mut ready: Vec<String> = indegree
        .iter()
        .filter_map(|(id, deg)| if *deg == 0 { Some(id.clone()) } else { None })
        .collect();
    ready.sort();

    let mut execution_order = Vec::with_capacity(stems.len());
    let mut parallel_waves = Vec::new();

    while !ready.is_empty() {
        let current_wave = ready;
        let mut next_wave = Vec::new();

        for node in &current_wave {
            execution_order.push(node.clone());
            if let Some(children) = dependents.get(node) {
                for child in children {
                    if let Some(deg) = indegree.get_mut(child) {
                        *deg -= 1;
                        if *deg == 0 {
                            next_wave.push(child.clone());
                        }
                    }
                }
            }
        }

        next_wave.sort();
        parallel_waves.push(current_wave);
        ready = next_wave;
    }

    if execution_order.len() != stems.len() {
        let remaining: Vec<String> = indegree
            .into_iter()
            .filter_map(|(id, deg)| if deg > 0 { Some(id) } else { None })
            .collect();
        return Err(StemManifestError::DependencyCycle(remaining));
    }

    Ok((execution_order, parallel_waves))
}

pub fn validate_manifest(
    manifest: &StemExportManifest,
) -> Result<ValidatedManifestReport, StemManifestError> {
    if manifest.manifest_version != SUPPORTED_MANIFEST_VERSION {
        return Err(StemManifestError::UnsupportedManifestVersion(
            manifest.manifest_version,
        ));
    }
    if manifest.project_id.trim().is_empty() {
        return Err(StemManifestError::EmptyProjectId);
    }
    if manifest.project_id.chars().count() > MAX_PROJECT_ID_LEN {
        return Err(StemManifestError::ProjectIdTooLong);
    }
    if manifest.project_name.trim().is_empty() {
        return Err(StemManifestError::EmptyProjectName);
    }
    if manifest.project_name.chars().count() > MAX_PROJECT_NAME_LEN {
        return Err(StemManifestError::ProjectNameTooLong);
    }
    if !SUPPORTED_SAMPLE_RATES_HZ.contains(&manifest.default_sample_rate_hz) {
        return Err(StemManifestError::UnsupportedSampleRate(
            manifest.default_sample_rate_hz,
        ));
    }
    if let Some(target) = manifest.default_loudness {
        validate_loudness_target(target)?;
    }
    if manifest.stems.is_empty() {
        return Err(StemManifestError::EmptyStemList);
    }
    if manifest.stems.len() > MAX_STEM_COUNT {
        return Err(StemManifestError::TooManyStems);
    }

    let (execution_order, parallel_waves) = resolve_export_topology(&manifest.stems)?;

    let mut stem_map: BTreeMap<&str, &StemEntry> = BTreeMap::new();
    for stem in &manifest.stems {
        stem_map.insert(stem.id.as_str(), stem);
    }

    let mut seen_filenames = BTreeSet::new();
    let mut outputs = Vec::with_capacity(manifest.stems.len());

    for id in &execution_order {
        if let Some(stem) = stem_map.get(id.as_str()) {
            if stem.display_name.trim().is_empty() {
                return Err(StemManifestError::EmptyStemDisplayName(stem.id.clone()));
            }
            if stem.start_sample >= stem.end_sample {
                return Err(StemManifestError::InvalidSampleRange {
                    stem_id: stem.id.clone(),
                    start: stem.start_sample,
                    end: stem.end_sample,
                });
            }
            let format = stem.format_override.unwrap_or(manifest.default_format);
            let bit_depth = stem
                .bit_depth_override
                .unwrap_or(manifest.default_bit_depth);
            validate_format_combo(
                format,
                bit_depth,
                manifest.default_sample_rate_hz,
                stem.channel_layout,
            )?;
            if let Some(target) = stem.loudness_override {
                validate_loudness_target(target)?;
            }
            validate_template_string(&stem.id, &stem.naming_template)?;
            let rendered = render_stem_filename(&stem.naming_template, stem, format);
            validate_rendered_filename(&stem.id, &rendered)?;
            let normalized_key = rendered.to_ascii_lowercase();
            if !seen_filenames.insert(normalized_key) {
                return Err(StemManifestError::DuplicateRenderedFilename(rendered));
            }
            outputs.push(ResolvedStemOutput {
                stem_id: stem.id.clone(),
                rendered_filename: rendered,
                format,
                bit_depth,
                sample_rate_hz: manifest.default_sample_rate_hz,
                channels: stem.channel_layout.channel_count(),
            });
        }
    }

    let manifest_sha256_hex = compute_manifest_sha256_hex(manifest);

    Ok(ValidatedManifestReport {
        manifest_sha256_hex,
        execution_order,
        parallel_waves,
        outputs,
    })
}

fn push_len_prefixed(buf: &mut Vec<u8>, bytes: &[u8]) {
    let len = bytes.len() as u64;
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(bytes);
}

fn push_opt_loudness(buf: &mut Vec<u8>, target: Option<LoudnessTarget>) {
    match target {
        None => buf.push(0),
        Some(t) => {
            buf.push(1);
            buf.extend_from_slice(&t.integrated_lufs.to_bits().to_le_bytes());
            buf.extend_from_slice(&t.true_peak_dbtp.to_bits().to_le_bytes());
            match t.max_lra_lu {
                None => buf.push(0),
                Some(v) => {
                    buf.push(1);
                    buf.extend_from_slice(&v.to_bits().to_le_bytes());
                }
            }
            buf.extend_from_slice(&t.tolerance_lu.to_bits().to_le_bytes());
        }
    }
}

pub fn serialize_canonical_manifest(manifest: &StemExportManifest) -> Vec<u8> {
    let mut buf = Vec::new();
    push_len_prefixed(&mut buf, b"UBD_STEM_MANIFEST_V1");
    buf.extend_from_slice(&manifest.manifest_version.to_le_bytes());
    push_len_prefixed(&mut buf, manifest.project_id.as_bytes());
    push_len_prefixed(&mut buf, manifest.project_name.as_bytes());
    buf.extend_from_slice(&manifest.default_sample_rate_hz.to_le_bytes());
    push_len_prefixed(&mut buf, manifest.default_bit_depth.tag().as_bytes());
    push_len_prefixed(&mut buf, manifest.default_format.tag().as_bytes());
    push_opt_loudness(&mut buf, manifest.default_loudness);
    buf.extend_from_slice(&manifest.created_epoch_ms.to_le_bytes());

    let mut sorted_stems: Vec<&StemEntry> = manifest.stems.iter().collect();
    sorted_stems.sort_by(|a, b| a.id.cmp(&b.id));
    buf.extend_from_slice(&(sorted_stems.len() as u64).to_le_bytes());

    for stem in sorted_stems {
        push_len_prefixed(&mut buf, stem.id.as_bytes());
        push_len_prefixed(&mut buf, stem.display_name.as_bytes());
        push_len_prefixed(&mut buf, stem.kind.tag().as_bytes());
        push_len_prefixed(&mut buf, stem.channel_layout.tag().as_bytes());
        buf.extend_from_slice(&stem.channel_layout.channel_count().to_le_bytes());
        push_len_prefixed(&mut buf, stem.naming_template.as_bytes());
        match stem.format_override {
            None => buf.push(0),
            Some(fmt_override) => {
                buf.push(1);
                push_len_prefixed(&mut buf, fmt_override.tag().as_bytes());
            }
        }
        match stem.bit_depth_override {
            None => buf.push(0),
            Some(bd_override) => {
                buf.push(1);
                push_len_prefixed(&mut buf, bd_override.tag().as_bytes());
            }
        }
        push_opt_loudness(&mut buf, stem.loudness_override);

        let mut sorted_deps: Vec<&str> = stem.depends_on.iter().map(String::as_str).collect();
        sorted_deps.sort();
        buf.extend_from_slice(&(sorted_deps.len() as u64).to_le_bytes());
        for dep in sorted_deps {
            push_len_prefixed(&mut buf, dep.as_bytes());
        }

        buf.extend_from_slice(&stem.start_sample.to_le_bytes());
        buf.extend_from_slice(&stem.end_sample.to_le_bytes());
        buf.extend_from_slice(&stem.tail_ms.to_le_bytes());
        buf.push(u8::from(stem.normalize));
    }

    buf
}

pub fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut state = SHA256_INIT;
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            let base = i * 4;
            w[i] = u32::from_be_bytes([
                chunk[base],
                chunk[base + 1],
                chunk[base + 2],
                chunk[base + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = state[0];
        let mut b = state[1];
        let mut c = state[2];
        let mut d = state[3];
        let mut e = state[4];
        let mut f = state[5];
        let mut g = state[6];
        let mut h = state[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    let mut out = [0u8; 32];
    for (idx, word) in state.iter().enumerate() {
        let bytes = word.to_be_bytes();
        let base = idx * 4;
        out[base] = bytes[0];
        out[base + 1] = bytes[1];
        out[base + 2] = bytes[2];
        out[base + 3] = bytes[3];
    }
    out
}

pub fn sha256_hex(data: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = sha256_bytes(data);
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

pub fn compute_manifest_sha256_hex(manifest: &StemExportManifest) -> String {
    let canonical = serialize_canonical_manifest(manifest);
    sha256_hex(&canonical)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportBatchPhase {
    Pending,
    Validated,
    Staging,
    Committing,
    Committed,
    RollingBack,
    RolledBack,
    Failed,
}

impl ExportBatchPhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "待校验",
            Self::Validated => "已校验",
            Self::Staging => "暂存写入中",
            Self::Committing => "原子提交中",
            Self::Committed => "已提交",
            Self::RollingBack => "回滚中",
            Self::RolledBack => "已回滚",
            Self::Failed => "失败",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedArtifact {
    pub stem_id: String,
    pub temp_path: String,
    pub final_path: String,
    pub backup_path: Option<String>,
    pub sha256_hex: String,
    pub byte_len: u64,
    pub committed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RollbackAction {
    RemoveTempFile {
        stem_id: String,
        path: String,
    },
    RestoreBackup {
        stem_id: String,
        final_path: String,
        backup_path: String,
    },
    RemoveCommittedFile {
        stem_id: String,
        path: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtomicExportStateMachine {
    phase: ExportBatchPhase,
    manifest_hash_hex: String,
    artifacts: Vec<StagedArtifact>,
    commit_order: Vec<String>,
    last_error: Option<String>,
    transition_count: u64,
}

impl AtomicExportStateMachine {
    pub fn new(manifest_hash_hex: String) -> Result<Self, StemManifestError> {
        if manifest_hash_hex.trim().is_empty() {
            return Err(StemManifestError::EmptyManifestHash);
        }
        Ok(Self {
            phase: ExportBatchPhase::Pending,
            manifest_hash_hex,
            artifacts: Vec::new(),
            commit_order: Vec::new(),
            last_error: None,
            transition_count: 0,
        })
    }

    pub fn phase(&self) -> ExportBatchPhase {
        self.phase
    }

    pub fn manifest_hash_hex(&self) -> &str {
        &self.manifest_hash_hex
    }

    pub fn artifacts(&self) -> &[StagedArtifact] {
        &self.artifacts
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    pub fn transition_count(&self) -> u64 {
        self.transition_count
    }

    pub fn mark_validated(&mut self) -> Result<(), StemManifestError> {
        if self.phase != ExportBatchPhase::Pending {
            return Err(StemManifestError::InvalidStateTransition {
                from: self.phase,
                to: ExportBatchPhase::Validated,
            });
        }
        self.phase = ExportBatchPhase::Validated;
        self.transition_count += 1;
        Ok(())
    }

    pub fn begin_staging(&mut self) -> Result<(), StemManifestError> {
        if self.phase != ExportBatchPhase::Validated {
            return Err(StemManifestError::InvalidStateTransition {
                from: self.phase,
                to: ExportBatchPhase::Staging,
            });
        }
        self.phase = ExportBatchPhase::Staging;
        self.transition_count += 1;
        Ok(())
    }

    pub fn record_staged_artifact(
        &mut self,
        artifact: StagedArtifact,
    ) -> Result<(), StemManifestError> {
        if self.phase != ExportBatchPhase::Staging {
            return Err(StemManifestError::InvalidStateTransition {
                from: self.phase,
                to: ExportBatchPhase::Staging,
            });
        }
        if self
            .artifacts
            .iter()
            .any(|existing| existing.stem_id == artifact.stem_id)
        {
            return Err(StemManifestError::DuplicateStagedArtifact(artifact.stem_id));
        }
        self.artifacts.push(artifact);
        Ok(())
    }

    pub fn begin_committing(&mut self) -> Result<(), StemManifestError> {
        if self.phase != ExportBatchPhase::Staging {
            return Err(StemManifestError::InvalidStateTransition {
                from: self.phase,
                to: ExportBatchPhase::Committing,
            });
        }
        if self.artifacts.is_empty() {
            return Err(StemManifestError::NoArtifactsToCommit);
        }
        self.phase = ExportBatchPhase::Committing;
        self.transition_count += 1;
        Ok(())
    }

    pub fn mark_artifact_committed(
        &mut self,
        stem_id: &str,
        backup_path: Option<String>,
    ) -> Result<(), StemManifestError> {
        if self.phase != ExportBatchPhase::Committing {
            return Err(StemManifestError::InvalidStateTransition {
                from: self.phase,
                to: ExportBatchPhase::Committing,
            });
        }
        let Some(artifact) = self
            .artifacts
            .iter_mut()
            .find(|item| item.stem_id == stem_id)
        else {
            return Err(StemManifestError::UnknownStagedArtifact(stem_id.to_owned()));
        };
        if !artifact.committed {
            artifact.committed = true;
            artifact.backup_path = backup_path;
            self.commit_order.push(stem_id.to_owned());
        }
        Ok(())
    }

    pub fn complete_commit(&mut self) -> Result<(), StemManifestError> {
        if self.phase != ExportBatchPhase::Committing {
            return Err(StemManifestError::InvalidStateTransition {
                from: self.phase,
                to: ExportBatchPhase::Committed,
            });
        }
        if self.artifacts.iter().any(|item| !item.committed) {
            return Err(StemManifestError::InvalidStateTransition {
                from: self.phase,
                to: ExportBatchPhase::Committed,
            });
        }
        self.phase = ExportBatchPhase::Committed;
        self.transition_count += 1;
        Ok(())
    }

    pub fn trigger_rollback(
        &mut self,
        reason: String,
    ) -> Result<Vec<RollbackAction>, StemManifestError> {
        if reason.trim().is_empty() {
            return Err(StemManifestError::EmptyRollbackReason);
        }
        if !matches!(
            self.phase,
            ExportBatchPhase::Staging | ExportBatchPhase::Committing
        ) {
            return Err(StemManifestError::RollbackNotAllowed(self.phase));
        }

        self.phase = ExportBatchPhase::RollingBack;
        self.last_error = Some(reason);
        self.transition_count += 1;

        let mut actions = Vec::new();
        for stem_id in self.commit_order.iter().rev() {
            if let Some(item) = self.artifacts.iter().find(|a| &a.stem_id == stem_id)
                && item.committed
            {
                if let Some(backup) = &item.backup_path {
                    actions.push(RollbackAction::RestoreBackup {
                        stem_id: item.stem_id.clone(),
                        final_path: item.final_path.clone(),
                        backup_path: backup.clone(),
                    });
                } else {
                    actions.push(RollbackAction::RemoveCommittedFile {
                        stem_id: item.stem_id.clone(),
                        path: item.final_path.clone(),
                    });
                }
            }
        }

        for item in self.artifacts.iter().rev() {
            if !item.committed {
                actions.push(RollbackAction::RemoveTempFile {
                    stem_id: item.stem_id.clone(),
                    path: item.temp_path.clone(),
                });
            }
        }

        Ok(actions)
    }

    pub fn acknowledge_rollback_complete(&mut self) -> Result<(), StemManifestError> {
        if self.phase != ExportBatchPhase::RollingBack {
            return Err(StemManifestError::InvalidStateTransition {
                from: self.phase,
                to: ExportBatchPhase::RolledBack,
            });
        }
        for item in &mut self.artifacts {
            item.committed = false;
        }
        self.commit_order.clear();
        self.phase = ExportBatchPhase::RolledBack;
        self.transition_count += 1;
        Ok(())
    }

    pub fn mark_failed(&mut self, reason: String) -> Result<(), StemManifestError> {
        if reason.trim().is_empty() {
            return Err(StemManifestError::EmptyRollbackReason);
        }
        if matches!(
            self.phase,
            ExportBatchPhase::Committed | ExportBatchPhase::RolledBack
        ) {
            return Err(StemManifestError::InvalidStateTransition {
                from: self.phase,
                to: ExportBatchPhase::Failed,
            });
        }
        self.last_error = Some(reason);
        self.phase = ExportBatchPhase::Failed;
        self.transition_count += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
