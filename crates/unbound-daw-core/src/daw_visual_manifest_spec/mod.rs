use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

pub const WEBP_TARGET_MAX_BYTES: u64 = 300 * 1024;
pub const WEBP_HARD_MAX_BYTES: u64 = 1024 * 1024;
pub const MP4_SILENT_TARGET_MAX_BYTES: u64 = 1536 * 1024;
pub const MP4_AUDIO_TARGET_MAX_BYTES: u64 = 2 * 1024 * 1024;
pub const MP4_HARD_MAX_BYTES: u64 = 4 * 1024 * 1024;
pub const MP4_MAX_DURATION_MS: u64 = 20_000;
pub const DEFAULT_MIN_AUDIO_PEAK_DBFS: f64 = -50.0;

pub const STANDARD_VIEWPORT_1600X900: ViewportSpec = ViewportSpec {
    width: 1600,
    height: 900,
    scale_percent: 100,
};

pub const HIDPI_VIEWPORT_1280X800: ViewportSpec = ViewportSpec {
    width: 1280,
    height: 800,
    scale_percent: 150,
};

pub const NARROW_VIEWPORT_1024X720: ViewportSpec = ViewportSpec {
    width: 1024,
    height: 720,
    scale_percent: 150,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EvidenceMediaFormat {
    Webp,
    Mp4,
    Png,
    Jpeg,
    Webm,
    Gif,
    Other,
}

impl EvidenceMediaFormat {
    pub fn parse_extension(ext: &str) -> Self {
        let normalized = ext.trim().trim_start_matches('.').to_ascii_lowercase();
        match normalized.as_str() {
            "webp" => Self::Webp,
            "mp4" => Self::Mp4,
            "png" => Self::Png,
            "jpg" | "jpeg" => Self::Jpeg,
            "webm" => Self::Webm,
            "gif" => Self::Gif,
            _ => Self::Other,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Webp => "WebP",
            Self::Mp4 => "MP4",
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::Webm => "WebM",
            Self::Gif => "GIF",
            Self::Other => "未知格式",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThemeVariant {
    Dark,
    Light,
}

impl ThemeVariant {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Dark => "暗色主题",
            Self::Light => "亮色主题",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EvidenceKind {
    StaticState,
    MotionFlow,
}

impl EvidenceKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StaticState => "静态画面",
            Self::MotionFlow => "交互录屏",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FindingSeverity {
    Warning,
    Error,
}

impl FindingSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Warning => "告警",
            Self::Error => "阻断",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ManifestErrorCode {
    EmptyManifest,
    EmptyField,
    InvalidViewport,
    UnsupportedFormat,
    FileTooLarge,
    DurationExceeded,
    MissingFastStart,
    MissingAudioTrack,
    SilentAudioTrack,
    AudioPeakInvalid,
    MissingUiTrigger,
    DuplicateEvidenceKey,
    MissingCoverageCell,
    InvalidSha256,
    SizeOverTargetWarning,
}

impl ManifestErrorCode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EmptyManifest => "证据清单为空",
            Self::EmptyField => "必填字段为空",
            Self::InvalidViewport => "视口分辨率无效",
            Self::UnsupportedFormat => "媒体格式不受支持",
            Self::FileTooLarge => "文件体积超出硬上限",
            Self::DurationExceeded => "视频时长超出上限",
            Self::MissingFastStart => "视频缺少前置索引标记",
            Self::MissingAudioTrack => "交互录屏缺少音轨",
            Self::SilentAudioTrack => "交互录屏音轨接近静音",
            Self::AudioPeakInvalid => "音轨峰值数值非法",
            Self::MissingUiTrigger => "带声录屏缺少交互触发标识",
            Self::DuplicateEvidenceKey => "存在重复的矩阵覆盖条目",
            Self::MissingCoverageCell => "覆盖矩阵存在缺失项",
            Self::InvalidSha256 => "摘要校验码格式无效",
            Self::SizeOverTargetWarning => "文件体积超出建议目标",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ViewportSpec {
    pub width: u32,
    pub height: u32,
    pub scale_percent: u16,
}

impl ViewportSpec {
    pub fn is_valid(self) -> bool {
        self.width >= 320
            && self.width <= 7680
            && self.height >= 240
            && self.height <= 4320
            && self.scale_percent >= 100
            && self.scale_percent <= 400
    }

    pub fn display_key(self) -> String {
        format!("{}x{}@{}%", self.width, self.height, self.scale_percent)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MatrixCellKey {
    pub surface_id: String,
    pub scenario_id: String,
    pub viewport: ViewportSpec,
    pub theme: ThemeVariant,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EvidenceArtifact {
    pub surface_id: String,
    pub scenario_id: String,
    pub kind: EvidenceKind,
    pub format: EvidenceMediaFormat,
    pub file_size_bytes: u64,
    pub duration_ms: Option<u64>,
    pub has_faststart: bool,
    pub has_audio_track: bool,
    pub requires_audio: bool,
    pub audio_peak_dbfs: Option<f64>,
    pub ui_trigger: Option<String>,
    pub sha256_hex: String,
    pub viewport: ViewportSpec,
    pub theme: ThemeVariant,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoverageRequirement {
    pub surface_id: String,
    pub scenario_id: String,
    pub kind: EvidenceKind,
    pub required_viewports: Vec<ViewportSpec>,
    pub required_themes: Vec<ThemeVariant>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ManifestPolicy {
    pub webp_target_bytes: u64,
    pub webp_hard_max_bytes: u64,
    pub mp4_silent_target_bytes: u64,
    pub mp4_audio_target_bytes: u64,
    pub mp4_hard_max_bytes: u64,
    pub mp4_max_duration_ms: u64,
    pub min_audio_peak_dbfs: f64,
}

impl Default for ManifestPolicy {
    fn default() -> Self {
        Self {
            webp_target_bytes: WEBP_TARGET_MAX_BYTES,
            webp_hard_max_bytes: WEBP_HARD_MAX_BYTES,
            mp4_silent_target_bytes: MP4_SILENT_TARGET_MAX_BYTES,
            mp4_audio_target_bytes: MP4_AUDIO_TARGET_MAX_BYTES,
            mp4_hard_max_bytes: MP4_HARD_MAX_BYTES,
            mp4_max_duration_ms: MP4_MAX_DURATION_MS,
            min_audio_peak_dbfs: DEFAULT_MIN_AUDIO_PEAK_DBFS,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticFinding {
    pub severity: FindingSeverity,
    pub code: ManifestErrorCode,
    pub surface_id: String,
    pub scenario_id: String,
    pub message_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestSummary {
    pub total_artifacts: usize,
    pub webp_count: usize,
    pub mp4_count: usize,
    pub total_bytes: u64,
    pub required_cells: usize,
    pub covered_cells: usize,
    pub missing_cells: usize,
    pub error_count: usize,
    pub warning_count: usize,
    pub dark_count: usize,
    pub light_count: usize,
    pub deterministic_digest_hex: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestValidationReport {
    pub passed: bool,
    pub summary: ManifestSummary,
    pub findings: Vec<DiagnosticFinding>,
    pub missing_matrix_cells: Vec<MatrixCellKey>,
}

impl ManifestValidationReport {
    pub fn format_zh_report(&self) -> String {
        let status = if self.passed { "通过" } else { "未通过" };
        let mut out = String::new();
        let _ = writeln!(
            out,
            "视觉交付证据清单校验结果：{status}（摘要 {}）",
            self.summary.deterministic_digest_hex
        );
        let _ = writeln!(
            out,
            "条目总数：{}（WebP {}，MP4 {}），总体积：{} 字节",
            self.summary.total_artifacts,
            self.summary.webp_count,
            self.summary.mp4_count,
            self.summary.total_bytes
        );
        let _ = writeln!(
            out,
            "主题分布：暗色 {} / 亮色 {}",
            self.summary.dark_count, self.summary.light_count
        );
        let _ = writeln!(
            out,
            "覆盖矩阵：{}/{}，缺失 {}，阻断 {}，告警 {}",
            self.summary.covered_cells,
            self.summary.required_cells,
            self.summary.missing_cells,
            self.summary.error_count,
            self.summary.warning_count
        );
        for cell in &self.missing_matrix_cells {
            let _ = writeln!(
                out,
                "缺失矩阵单元：{}/{} [{} / {}]",
                cell.surface_id,
                cell.scenario_id,
                cell.viewport.display_key(),
                cell.theme.label_zh()
            );
        }
        for finding in &self.findings {
            let _ = writeln!(
                out,
                "[{}] {}（{}/{}）：{}",
                finding.severity.label_zh(),
                finding.code.label_zh(),
                finding.surface_id,
                finding.scenario_id,
                finding.message_zh
            );
        }
        out
    }
}

pub fn is_valid_sha256_hex(raw: &str) -> bool {
    raw.len() == 64 && raw.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn detect_media_format_from_bytes(header: &[u8]) -> EvidenceMediaFormat {
    if header.len() >= 12 && header.starts_with(b"RIFF") && &header[8..12] == b"WEBP" {
        return EvidenceMediaFormat::Webp;
    }
    if header.len() >= 8 && &header[4..8] == b"ftyp" {
        return EvidenceMediaFormat::Mp4;
    }
    if header.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        return EvidenceMediaFormat::Png;
    }
    if header.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return EvidenceMediaFormat::Jpeg;
    }
    if header.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        return EvidenceMediaFormat::Webm;
    }
    if header.starts_with(b"GIF87a") || header.starts_with(b"GIF89a") {
        return EvidenceMediaFormat::Gif;
    }
    EvidenceMediaFormat::Other
}

pub fn detect_mp4_faststart(data: &[u8]) -> bool {
    let mut offset: usize = 0;

    while let Some(header) = data.get(offset..offset.saturating_add(8)) {
        let size32 = u32::from_be_bytes([header[0], header[1], header[2], header[3]]);
        let box_type = [header[4], header[5], header[6], header[7]];
        let box_size: u64 = if size32 == 1 {
            let Some(ext) = data.get(offset.saturating_add(8)..offset.saturating_add(16)) else {
                return false;
            };
            let ext_val = u64::from_be_bytes([
                ext[0], ext[1], ext[2], ext[3], ext[4], ext[5], ext[6], ext[7],
            ]);
            if ext_val < 16 {
                return false;
            }
            ext_val
        } else if size32 == 0 {
            data.len().saturating_sub(offset) as u64
        } else if size32 < 8 {
            return false;
        } else {
            u64::from(size32)
        };

        if &box_type == b"moov" {
            return true;
        }
        if &box_type == b"mdat" {
            return false;
        }

        let Ok(step) = usize::try_from(box_size) else {
            return false;
        };
        let Some(next) = offset.checked_add(step) else {
            return false;
        };
        if next <= offset || next > data.len() {
            return false;
        }
        offset = next;
    }

    false
}

fn push_finding(
    findings: &mut Vec<DiagnosticFinding>,
    severity: FindingSeverity,
    code: ManifestErrorCode,
    surface_id: &str,
    scenario_id: &str,
    message_zh: String,
) {
    findings.push(DiagnosticFinding {
        severity,
        code,
        surface_id: surface_id.to_owned(),
        scenario_id: scenario_id.to_owned(),
        message_zh,
    });
}

pub fn validate_artifact(
    artifact: &EvidenceArtifact,
    policy: &ManifestPolicy,
) -> Vec<DiagnosticFinding> {
    let mut findings = Vec::new();
    let surface = artifact.surface_id.as_str();
    let scenario = artifact.scenario_id.as_str();

    if artifact.surface_id.trim().is_empty() {
        push_finding(
            &mut findings,
            FindingSeverity::Error,
            ManifestErrorCode::EmptyField,
            surface,
            scenario,
            "界面标识不能为空。".to_owned(),
        );
    }

    if artifact.scenario_id.trim().is_empty() {
        push_finding(
            &mut findings,
            FindingSeverity::Error,
            ManifestErrorCode::EmptyField,
            surface,
            scenario,
            "场景标识不能为空。".to_owned(),
        );
    }

    if !artifact.viewport.is_valid() {
        push_finding(
            &mut findings,
            FindingSeverity::Error,
            ManifestErrorCode::InvalidViewport,
            surface,
            scenario,
            format!(
                "视口 {} 超出允许范围（宽度 320..=7680，高度 240..=4320，缩放 100%..=400%）。",
                artifact.viewport.display_key()
            ),
        );
    }

    if !is_valid_sha256_hex(&artifact.sha256_hex) {
        push_finding(
            &mut findings,
            FindingSeverity::Error,
            ManifestErrorCode::InvalidSha256,
            surface,
            scenario,
            "校验摘要必须为 64 位十六进制字符串。".to_owned(),
        );
    }

    if artifact.file_size_bytes == 0 {
        push_finding(
            &mut findings,
            FindingSeverity::Error,
            ManifestErrorCode::EmptyField,
            surface,
            scenario,
            "证据文件体积必须大于 0 字节。".to_owned(),
        );
    }

    match artifact.kind {
        EvidenceKind::StaticState => {
            if artifact.format != EvidenceMediaFormat::Webp {
                push_finding(
                    &mut findings,
                    FindingSeverity::Error,
                    ManifestErrorCode::UnsupportedFormat,
                    surface,
                    scenario,
                    format!(
                        "静态画面仅允许 WebP 格式，当前为 {}。",
                        artifact.format.label_zh()
                    ),
                );
            } else if artifact.file_size_bytes > policy.webp_hard_max_bytes {
                push_finding(
                    &mut findings,
                    FindingSeverity::Error,
                    ManifestErrorCode::FileTooLarge,
                    surface,
                    scenario,
                    format!(
                        "WebP 文件体积 {} 字节超出硬上限 {} 字节。",
                        artifact.file_size_bytes, policy.webp_hard_max_bytes
                    ),
                );
            } else if artifact.file_size_bytes >= policy.webp_target_bytes {
                push_finding(
                    &mut findings,
                    FindingSeverity::Warning,
                    ManifestErrorCode::SizeOverTargetWarning,
                    surface,
                    scenario,
                    format!(
                        "WebP 文件体积 {} 字节未低于建议目标 {} 字节。",
                        artifact.file_size_bytes, policy.webp_target_bytes
                    ),
                );
            }
        }
        EvidenceKind::MotionFlow => {
            if artifact.format != EvidenceMediaFormat::Mp4 {
                push_finding(
                    &mut findings,
                    FindingSeverity::Error,
                    ManifestErrorCode::UnsupportedFormat,
                    surface,
                    scenario,
                    format!(
                        "交互录屏仅允许 MP4 格式，当前为 {}。",
                        artifact.format.label_zh()
                    ),
                );
            } else {
                let target_limit = if artifact.requires_audio || artifact.has_audio_track {
                    policy.mp4_audio_target_bytes
                } else {
                    policy.mp4_silent_target_bytes
                };
                if artifact.file_size_bytes > policy.mp4_hard_max_bytes {
                    push_finding(
                        &mut findings,
                        FindingSeverity::Error,
                        ManifestErrorCode::FileTooLarge,
                        surface,
                        scenario,
                        format!(
                            "MP4 文件体积 {} 字节超出硬上限 {} 字节。",
                            artifact.file_size_bytes, policy.mp4_hard_max_bytes
                        ),
                    );
                } else if artifact.file_size_bytes > target_limit {
                    push_finding(
                        &mut findings,
                        FindingSeverity::Warning,
                        ManifestErrorCode::SizeOverTargetWarning,
                        surface,
                        scenario,
                        format!(
                            "MP4 文件体积 {} 字节超出建议目标 {} 字节。",
                            artifact.file_size_bytes, target_limit
                        ),
                    );
                }

                match artifact.duration_ms {
                    Some(ms) if ms > policy.mp4_max_duration_ms => {
                        push_finding(
                            &mut findings,
                            FindingSeverity::Error,
                            ManifestErrorCode::DurationExceeded,
                            surface,
                            scenario,
                            format!(
                                "MP4 时长 {} 毫秒超出上限 {} 毫秒。",
                                ms, policy.mp4_max_duration_ms
                            ),
                        );
                    }
                    Some(0) | None => {
                        push_finding(
                            &mut findings,
                            FindingSeverity::Error,
                            ManifestErrorCode::EmptyField,
                            surface,
                            scenario,
                            "MP4 必须提供大于 0 的有效时长。".to_owned(),
                        );
                    }
                    Some(_) => {}
                }

                if !artifact.has_faststart {
                    push_finding(
                        &mut findings,
                        FindingSeverity::Error,
                        ManifestErrorCode::MissingFastStart,
                        surface,
                        scenario,
                        "MP4 未启用前置索引（moov 须位于 mdat 之前）。".to_owned(),
                    );
                }

                if artifact.requires_audio {
                    if !artifact.has_audio_track {
                        push_finding(
                            &mut findings,
                            FindingSeverity::Error,
                            ManifestErrorCode::MissingAudioTrack,
                            surface,
                            scenario,
                            "已声明需要音轨的交互录屏缺少有效音轨。".to_owned(),
                        );
                    } else {
                        match artifact.audio_peak_dbfs {
                            Some(peak) if !peak.is_finite() => {
                                push_finding(
                                    &mut findings,
                                    FindingSeverity::Error,
                                    ManifestErrorCode::AudioPeakInvalid,
                                    surface,
                                    scenario,
                                    "音轨峰值分贝值必须为有限实数。".to_owned(),
                                );
                            }
                            Some(peak) if peak < policy.min_audio_peak_dbfs => {
                                push_finding(
                                    &mut findings,
                                    FindingSeverity::Error,
                                    ManifestErrorCode::SilentAudioTrack,
                                    surface,
                                    scenario,
                                    format!(
                                        "音轨峰值 {:.1} dBFS 低于非静音阈值 {:.1} dBFS。",
                                        peak, policy.min_audio_peak_dbfs
                                    ),
                                );
                            }
                            None => {
                                push_finding(
                                    &mut findings,
                                    FindingSeverity::Error,
                                    ManifestErrorCode::AudioPeakInvalid,
                                    surface,
                                    scenario,
                                    "带声交互录屏必须提供音轨峰值分贝值。".to_owned(),
                                );
                            }
                            Some(_) => {}
                        }
                    }

                    let trigger_empty = artifact
                        .ui_trigger
                        .as_deref()
                        .is_none_or(|t| t.trim().is_empty());
                    if trigger_empty {
                        push_finding(
                            &mut findings,
                            FindingSeverity::Error,
                            ManifestErrorCode::MissingUiTrigger,
                            surface,
                            scenario,
                            "带声交互录屏必须注明触发音频的界面动作标识。".to_owned(),
                        );
                    }
                }
            }
        }
    }

    findings
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
}

pub fn compute_manifest_digest_hex(
    artifacts: &[EvidenceArtifact],
    requirements: &[CoverageRequirement],
) -> String {
    let mut artifact_keys = BTreeSet::new();
    for item in artifacts {
        let key = format!(
            "A|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            item.surface_id,
            item.scenario_id,
            item.kind.label_zh(),
            item.format.label_zh(),
            item.viewport.display_key(),
            item.theme.label_zh(),
            item.file_size_bytes,
            item.duration_ms.unwrap_or(0),
            u8::from(item.has_faststart),
            u8::from(item.has_audio_track),
            item.sha256_hex.to_ascii_lowercase()
        );
        artifact_keys.insert(key);
    }

    let mut req_keys = BTreeSet::new();
    for req in requirements {
        for &vp in &req.required_viewports {
            for &theme in &req.required_themes {
                let key = format!(
                    "R|{}|{}|{}|{}|{}",
                    req.surface_id,
                    req.scenario_id,
                    req.kind.label_zh(),
                    vp.display_key(),
                    theme.label_zh()
                );
                req_keys.insert(key);
            }
        }
    }

    let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
    for key in req_keys {
        fnv1a_update(&mut hash, key.as_bytes());
        fnv1a_update(&mut hash, b"\n");
    }
    for key in artifact_keys {
        fnv1a_update(&mut hash, key.as_bytes());
        fnv1a_update(&mut hash, b"\n");
    }
    format!("{hash:016x}")
}

pub fn validate_visual_manifest(
    artifacts: &[EvidenceArtifact],
    requirements: &[CoverageRequirement],
    policy: &ManifestPolicy,
) -> ManifestValidationReport {
    let mut findings = Vec::new();
    let mut seen_cells: BTreeMap<MatrixCellKey, usize> = BTreeMap::new();
    let mut webp_count: usize = 0;
    let mut mp4_count: usize = 0;
    let mut total_bytes: u64 = 0;
    let mut dark_count: usize = 0;
    let mut light_count: usize = 0;

    if artifacts.is_empty() {
        push_finding(
            &mut findings,
            FindingSeverity::Error,
            ManifestErrorCode::EmptyManifest,
            "",
            "",
            "视觉交付证据清单为空，至少需要一条有效证据。".to_owned(),
        );
    }

    for artifact in artifacts {
        total_bytes = total_bytes.saturating_add(artifact.file_size_bytes);
        match artifact.format {
            EvidenceMediaFormat::Webp => webp_count += 1,
            EvidenceMediaFormat::Mp4 => mp4_count += 1,
            _ => {}
        }
        match artifact.theme {
            ThemeVariant::Dark => dark_count += 1,
            ThemeVariant::Light => light_count += 1,
        }

        findings.extend(validate_artifact(artifact, policy));

        let cell = MatrixCellKey {
            surface_id: artifact.surface_id.clone(),
            scenario_id: artifact.scenario_id.clone(),
            viewport: artifact.viewport,
            theme: artifact.theme,
        };
        let count = seen_cells.entry(cell.clone()).or_insert(0);
        *count += 1;
        if *count == 2 {
            push_finding(
                &mut findings,
                FindingSeverity::Error,
                ManifestErrorCode::DuplicateEvidenceKey,
                &cell.surface_id,
                &cell.scenario_id,
                format!(
                    "矩阵单元 [{} / {}] 存在重复证据记录。",
                    cell.viewport.display_key(),
                    cell.theme.label_zh()
                ),
            );
        }
    }

    let mut required_set: BTreeSet<MatrixCellKey> = BTreeSet::new();
    for req in requirements {
        for &viewport in &req.required_viewports {
            for &theme in &req.required_themes {
                required_set.insert(MatrixCellKey {
                    surface_id: req.surface_id.clone(),
                    scenario_id: req.scenario_id.clone(),
                    viewport,
                    theme,
                });
            }
        }
    }

    let mut missing_matrix_cells = Vec::new();
    let mut covered_cells: usize = 0;
    for cell in &required_set {
        if seen_cells.contains_key(cell) {
            covered_cells += 1;
        } else {
            missing_matrix_cells.push(cell.clone());
            push_finding(
                &mut findings,
                FindingSeverity::Error,
                ManifestErrorCode::MissingCoverageCell,
                &cell.surface_id,
                &cell.scenario_id,
                format!(
                    "缺少必需矩阵单元 [{} / {}] 的证据。",
                    cell.viewport.display_key(),
                    cell.theme.label_zh()
                ),
            );
        }
    }

    let error_count = findings
        .iter()
        .filter(|f| f.severity == FindingSeverity::Error)
        .count();
    let warning_count = findings
        .iter()
        .filter(|f| f.severity == FindingSeverity::Warning)
        .count();
    let digest = compute_manifest_digest_hex(artifacts, requirements);

    ManifestValidationReport {
        passed: error_count == 0,
        summary: ManifestSummary {
            total_artifacts: artifacts.len(),
            webp_count,
            mp4_count,
            total_bytes,
            required_cells: required_set.len(),
            covered_cells,
            missing_cells: missing_matrix_cells.len(),
            error_count,
            warning_count,
            dark_count,
            light_count,
            deterministic_digest_hex: digest,
        },
        findings,
        missing_matrix_cells,
    }
}

#[cfg(test)]
mod tests;
