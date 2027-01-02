use std::collections::{BTreeMap, BTreeSet};

const SUPPORTED_SCHEMA_MAJOR: u32 = 1;
const SUPPORTED_SCHEMA_MINOR: u32 = 0;
const MIN_CHANNEL_COUNT: u16 = 1;
const MAX_CHANNEL_COUNT: u16 = 64;
const MAX_RECOMMENDED_WARP_RATIO: f64 = 4.0;
const MIN_RECOMMENDED_WARP_RATIO: f64 = 0.25;
const TIME_EPSILON: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ZipEntryKind {
    ProjectXml,
    MetadataXml,
    AudioAsset,
    PluginState,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZipEntry {
    pub path: String,
    pub size_bytes: u64,
    pub uncompressed_bytes: u64,
}

impl ZipEntry {
    pub fn classify(&self) -> ZipEntryKind {
        let lower = self.path.to_ascii_lowercase();
        if lower == "project.xml" {
            ZipEntryKind::ProjectXml
        } else if lower == "metadata.xml" {
            ZipEntryKind::MetadataXml
        } else if lower.starts_with("audio/") && !lower.ends_with('/') {
            ZipEntryKind::AudioAsset
        } else if lower.starts_with("plugins/") && !lower.ends_with('/') {
            ZipEntryKind::PluginState
        } else {
            ZipEntryKind::Other
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SchemaVersion {
    pub major: u32,
    pub minor: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetadataInfo {
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub producer_app: Option<String>,
    pub producer_version: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackContentType {
    Audio,
    Notes,
    Automation,
    Video,
    Markers,
    Hybrid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelRole {
    Regular,
    Instrument,
    Effect,
    Submix,
    Master,
    Vca,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SendType {
    Pre,
    Post,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimeUnit {
    Beats,
    Seconds,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum InterpolationKind {
    Hold,
    Linear,
    Bezier,
    Exponential,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginFormat {
    Vst2,
    Vst3,
    Clap,
    Au,
    Lv2,
    Builtin,
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoPoint {
    pub time_beats: f64,
    pub bpm: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SendSpec {
    pub id: String,
    pub destination_channel_id: String,
    pub send_type: SendType,
    pub volume: f64,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelSpec {
    pub id: String,
    pub name: String,
    pub role: ChannelRole,
    pub audio_channels: u16,
    pub destination_channel_id: Option<String>,
    pub volume: f64,
    pub pan: f64,
    pub sends: Vec<SendSpec>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PluginRef {
    pub id: String,
    pub name: String,
    pub format: PluginFormat,
    pub state_path: Option<String>,
    pub channel_id: String,
    pub parameters: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackSpec {
    pub id: String,
    pub name: String,
    pub content_types: BTreeSet<TrackContentType>,
    pub channel_id: Option<String>,
    pub parent_track_id: Option<String>,
    pub time_unit: TimeUnit,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WarpPoint {
    pub time: f64,
    pub content_time: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClipSpec {
    pub id: String,
    pub track_id: String,
    pub name: String,
    pub time_unit: TimeUnit,
    pub time: f64,
    pub duration: f64,
    pub play_start: f64,
    pub loop_start: Option<f64>,
    pub loop_end: Option<f64>,
    pub audio_path: Option<String>,
    pub warp_points: Vec<WarpPoint>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutomationTargetKind {
    ChannelVolume,
    ChannelPan,
    SendVolume,
    PluginParameter,
    Tempo,
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AutomationPoint {
    pub time: f64,
    pub value: f64,
    pub interpolation: InterpolationKind,
    pub tension: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AutomationEnvelope {
    pub id: String,
    pub track_id: Option<String>,
    pub target_kind: AutomationTargetKind,
    pub target_id: String,
    pub parameter_id: Option<String>,
    pub time_unit: TimeUnit,
    pub min_value: f64,
    pub max_value: f64,
    pub points: Vec<AutomationPoint>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DawprojectManifest {
    pub schema_version: SchemaVersion,
    pub zip_entries: Vec<ZipEntry>,
    pub metadata: Option<MetadataInfo>,
    pub default_time_unit: TimeUnit,
    pub tempo_map: Vec<TempoPoint>,
    pub tracks: Vec<TrackSpec>,
    pub channels: Vec<ChannelSpec>,
    pub plugins: Vec<PluginRef>,
    pub clips: Vec<ClipSpec>,
    pub automations: Vec<AutomationEnvelope>,
    pub unknown_extensions: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DegradationSeverity {
    Info,
    Warning,
    Lossy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DegradationCategory {
    UnsupportedVersion,
    TimeUnitConversion,
    UnsupportedPluginFormat,
    UnsupportedInterpolation,
    ExtremeWarpRatio,
    UnknownExtension,
    MetadataFallback,
    DroppedAutomationTarget,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DegradationEntry {
    pub severity: DegradationSeverity,
    pub category: DegradationCategory,
    pub subject_id: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DegradationReport {
    pub entries: Vec<DegradationEntry>,
}

impl DegradationReport {
    pub fn push(
        &mut self,
        severity: DegradationSeverity,
        category: DegradationCategory,
        subject_id: impl Into<String>,
        message: impl Into<String>,
    ) {
        self.entries.push(DegradationEntry {
            severity,
            category,
            subject_id: subject_id.into(),
            message: message.into(),
        });
    }

    pub fn count_by_severity(&self, severity: DegradationSeverity) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.severity == severity)
            .count()
    }

    pub fn has_lossy(&self) -> bool {
        self.count_by_severity(DegradationSeverity::Lossy) > 0
    }

    pub fn summary_zh(&self) -> String {
        let info = self.count_by_severity(DegradationSeverity::Info);
        let warn = self.count_by_severity(DegradationSeverity::Warning);
        let lossy = self.count_by_severity(DegradationSeverity::Lossy);
        format!(
            "降级报告：提示 {} 项，警告 {} 项，有损 {} 项",
            info, warn, lossy
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ManifestStats {
    pub zip_entry_count: usize,
    pub audio_asset_count: usize,
    pub plugin_state_count: usize,
    pub track_count: usize,
    pub channel_count: usize,
    pub send_count: usize,
    pub plugin_count: usize,
    pub clip_count: usize,
    pub warp_point_count: usize,
    pub automation_count: usize,
    pub automation_point_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationReport {
    pub errors: Vec<String>,
    pub degradations: DegradationReport,
    pub stats: ManifestStats,
}

impl ValidationReport {
    pub fn is_valid(&self) -> bool {
        self.errors.is_empty()
    }
}

pub fn beats_to_seconds(beats: f64, tempo_map: &[TempoPoint]) -> Result<f64, String> {
    if !beats.is_finite() || beats < 0.0 {
        return Err(format!("拍数时间无效：{}", beats));
    }
    if tempo_map.is_empty() {
        return Err("速度映射表为空，无法执行拍到秒的换算".to_string());
    }
    let mut prev_beats = 0.0;
    let mut prev_bpm = tempo_map[0].bpm;
    if !prev_bpm.is_finite() || prev_bpm <= 0.0 {
        return Err(format!("初始速度 BPM 非法：{}", prev_bpm));
    }
    let mut acc_seconds = 0.0;
    for point in tempo_map {
        if !point.time_beats.is_finite() || point.time_beats < 0.0 {
            return Err(format!("速度点时间非法：{}", point.time_beats));
        }
        if !point.bpm.is_finite() || point.bpm <= 0.0 {
            return Err(format!("速度点 BPM 非法：{}", point.bpm));
        }
        if point.time_beats <= beats {
            if point.time_beats > prev_beats {
                acc_seconds += (point.time_beats - prev_beats) * (60.0 / prev_bpm);
                prev_beats = point.time_beats;
            }
            prev_bpm = point.bpm;
        } else {
            break;
        }
    }
    acc_seconds += (beats - prev_beats) * (60.0 / prev_bpm);
    Ok(acc_seconds)
}

pub fn seconds_to_beats(seconds: f64, tempo_map: &[TempoPoint]) -> Result<f64, String> {
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(format!("秒数时间无效：{}", seconds));
    }
    if tempo_map.is_empty() {
        return Err("速度映射表为空，无法执行秒到拍的换算".to_string());
    }
    let mut prev_beats = 0.0;
    let mut prev_bpm = tempo_map[0].bpm;
    if !prev_bpm.is_finite() || prev_bpm <= 0.0 {
        return Err(format!("初始速度 BPM 非法：{}", prev_bpm));
    }
    let mut acc_seconds = 0.0;
    for point in tempo_map {
        if !point.time_beats.is_finite() || point.time_beats < 0.0 {
            return Err(format!("速度点时间非法：{}", point.time_beats));
        }
        if !point.bpm.is_finite() || point.bpm <= 0.0 {
            return Err(format!("速度点 BPM 非法：{}", point.bpm));
        }
        if point.time_beats > prev_beats {
            let seg_seconds = (point.time_beats - prev_beats) * (60.0 / prev_bpm);
            if acc_seconds + seg_seconds >= seconds {
                let remaining = seconds - acc_seconds;
                return Ok(prev_beats + remaining * (prev_bpm / 60.0));
            }
            acc_seconds += seg_seconds;
            prev_beats = point.time_beats;
        }
        prev_bpm = point.bpm;
    }
    let remaining = seconds - acc_seconds;
    Ok(prev_beats + remaining * (prev_bpm / 60.0))
}

pub fn validate_xml_header(xml_text: &str, expected_root: &str) -> Result<(), String> {
    let trimmed = xml_text.trim();
    if trimmed.is_empty() {
        return Err(format!("XML 文档为空，缺少根节点 {}", expected_root));
    }
    let open_tag = format!("<{}", expected_root);
    let close_tag = format!("</{}>", expected_root);
    if !trimmed.contains(&open_tag) {
        return Err(format!("XML 文档缺少起始标签 {}", open_tag));
    }
    if !trimmed.contains(&close_tag) && !trimmed.contains("/>") {
        return Err(format!("XML 文档缺少闭合标签 {}", close_tag));
    }
    Ok(())
}

pub fn validate_dawproject_manifest(manifest: &DawprojectManifest) -> ValidationReport {
    let mut errors = Vec::new();
    let mut degradations = DegradationReport::default();
    let mut stats = ManifestStats::default();

    validate_schema_version(manifest.schema_version, &mut errors, &mut degradations);
    let (zip_paths, audio_paths, plugin_paths) =
        validate_zip_structure(&manifest.zip_entries, &mut errors, &mut stats);

    if manifest.metadata.is_none() {
        degradations.push(
            DegradationSeverity::Info,
            DegradationCategory::MetadataFallback,
            "metadata.xml",
            "缺少 metadata.xml 元数据信息，已回退为默认工程元数据",
        );
    } else if let Some(meta) = &manifest.metadata {
        if meta.title.trim().is_empty() {
            errors.push("metadata.xml 中的工程标题不能为空".to_string());
        }
    }

    if !zip_paths.contains("metadata.xml") && manifest.metadata.is_some() {
        degradations.push(
            DegradationSeverity::Warning,
            DegradationCategory::MetadataFallback,
            "metadata.xml",
            "清单中存在内存元数据，但 ZIP 压缩包缺少 metadata.xml 条目",
        );
    }

    validate_tempo_map(&manifest.tempo_map, &mut errors);

    for ext in &manifest.unknown_extensions {
        degradations.push(
            DegradationSeverity::Info,
            DegradationCategory::UnknownExtension,
            ext.clone(),
            format!("检测到未识别的扩展特性 {}，导入时将安全忽略", ext),
        );
    }

    let channel_ids = validate_channels(&manifest.channels, &mut errors, &mut stats);
    let track_map = validate_tracks(&manifest.tracks, &channel_ids, &mut errors, &mut stats);
    let send_ids =
        collect_and_validate_sends(&manifest.channels, &channel_ids, &mut errors, &mut stats);
    detect_channel_routing_cycles(&manifest.channels, &channel_ids, &mut errors);
    detect_track_parent_cycles(&manifest.tracks, &track_map, &mut errors);

    let plugin_map = validate_plugins(
        &manifest.plugins,
        &channel_ids,
        &plugin_paths,
        &mut errors,
        &mut degradations,
        &mut stats,
    );

    validate_clips(
        &manifest.clips,
        &track_map,
        &audio_paths,
        manifest.default_time_unit,
        &mut errors,
        &mut degradations,
        &mut stats,
    );

    validate_automations(
        &manifest.automations,
        &track_map,
        &channel_ids,
        &send_ids,
        &plugin_map,
        manifest.default_time_unit,
        &mut errors,
        &mut degradations,
        &mut stats,
    );

    ValidationReport {
        errors,
        degradations,
        stats,
    }
}

fn validate_schema_version(
    version: SchemaVersion,
    errors: &mut Vec<String>,
    degradations: &mut DegradationReport,
) {
    if version.major != SUPPORTED_SCHEMA_MAJOR {
        errors.push(format!(
            "不支持的 DAWproject 主版本号：{}.{}（仅支持 {}.x）",
            version.major, version.minor, SUPPORTED_SCHEMA_MAJOR
        ));
    } else if version.minor > SUPPORTED_SCHEMA_MINOR {
        degradations.push(
            DegradationSeverity::Warning,
            DegradationCategory::UnsupportedVersion,
            format!("{}.{}", version.major, version.minor),
            format!(
                "DAWproject 次版本 {}.{} 高于当前规范 {}.{}，将按兼容模式降级解析",
                version.major, version.minor, SUPPORTED_SCHEMA_MAJOR, SUPPORTED_SCHEMA_MINOR
            ),
        );
    }
}

fn is_safe_zip_path(path: &str) -> Result<(), String> {
    if path.is_empty() || path.trim().is_empty() {
        return Err("ZIP 条目路径不能为空".to_string());
    }
    if path.starts_with('/') || path.starts_with('\\') {
        return Err(format!("ZIP 条目路径禁止使用绝对路径：{}", path));
    }
    if path.contains('\\') {
        return Err(format!("ZIP 条目路径禁止使用反斜杠：{}", path));
    }
    if path.contains('\0') {
        return Err(format!("ZIP 条目路径包含非法空字符：{}", path));
    }
    for segment in path.split('/') {
        if segment == ".." {
            return Err(format!("ZIP 条目路径存在目录穿越风险：{}", path));
        }
    }
    Ok(())
}

fn validate_zip_structure(
    entries: &[ZipEntry],
    errors: &mut Vec<String>,
    stats: &mut ManifestStats,
) -> (BTreeSet<String>, BTreeSet<String>, BTreeSet<String>) {
    let mut all_paths = BTreeSet::new();
    let mut audio_paths = BTreeSet::new();
    let mut plugin_paths = BTreeSet::new();
    let mut has_project_xml = false;

    for entry in entries {
        if let Err(msg) = is_safe_zip_path(&entry.path) {
            errors.push(msg);
            continue;
        }
        if !all_paths.insert(entry.path.clone()) {
            errors.push(format!("ZIP 清单存在重复路径条目：{}", entry.path));
            continue;
        }
        if entry.uncompressed_bytes > 0 && entry.size_bytes == 0 {
            errors.push(format!("ZIP 条目压缩大小异常为 0：{}", entry.path));
        }
        match entry.classify() {
            ZipEntryKind::ProjectXml => {
                has_project_xml = true;
                if entry.uncompressed_bytes == 0 {
                    errors.push("project.xml 文件内容为空".to_string());
                }
            }
            ZipEntryKind::MetadataXml => {
                if entry.uncompressed_bytes == 0 {
                    errors.push("metadata.xml 文件内容为空".to_string());
                }
            }
            ZipEntryKind::AudioAsset => {
                audio_paths.insert(entry.path.clone());
            }
            ZipEntryKind::PluginState => {
                plugin_paths.insert(entry.path.clone());
            }
            ZipEntryKind::Other => {}
        }
    }

    if !has_project_xml {
        errors.push("DAWproject ZIP 清单缺少必需的 project.xml".to_string());
    }

    stats.zip_entry_count = all_paths.len();
    stats.audio_asset_count = audio_paths.len();
    stats.plugin_state_count = plugin_paths.len();

    (all_paths, audio_paths, plugin_paths)
}

fn validate_tempo_map(tempo_map: &[TempoPoint], errors: &mut Vec<String>) {
    if tempo_map.is_empty() {
        errors.push("工程速度映射表不能为空，至少需要一个初始速度点".to_string());
        return;
    }
    let mut prev_time: Option<f64> = None;
    for (idx, point) in tempo_map.iter().enumerate() {
        if !point.time_beats.is_finite() || point.time_beats < 0.0 {
            errors.push(format!(
                "速度点 #{} 的拍数时间非法：{}",
                idx, point.time_beats
            ));
        }
        if !point.bpm.is_finite() || point.bpm <= 0.0 || point.bpm > 999.0 {
            errors.push(format!(
                "速度点 #{} 的 BPM 超出有效范围：{}",
                idx, point.bpm
            ));
        }
        if let Some(prev) = prev_time {
            if point.time_beats <= prev + TIME_EPSILON {
                errors.push(format!(
                    "速度点 #{} 的时间未严格递增：{} <= {}",
                    idx, point.time_beats, prev
                ));
            }
        }
        prev_time = Some(point.time_beats);
    }
}

fn validate_channels(
    channels: &[ChannelSpec],
    errors: &mut Vec<String>,
    stats: &mut ManifestStats,
) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    let mut master_count = 0usize;

    for ch in channels {
        if ch.id.trim().is_empty() {
            errors.push("存在空的通道 ID".to_string());
            continue;
        }
        if !ids.insert(ch.id.clone()) {
            errors.push(format!("通道 ID 重复：{}", ch.id));
        }
        if ch.audio_channels < MIN_CHANNEL_COUNT || ch.audio_channels > MAX_CHANNEL_COUNT {
            errors.push(format!(
                "通道 {} 的声道数超出范围 [{}..={}]: {}",
                ch.id, MIN_CHANNEL_COUNT, MAX_CHANNEL_COUNT, ch.audio_channels
            ));
        }
        if !ch.volume.is_finite() || ch.volume < 0.0 {
            errors.push(format!("通道 {} 的音量数值非法：{}", ch.id, ch.volume));
        }
        if !ch.pan.is_finite() || ch.pan < -1.0 || ch.pan > 1.0 {
            errors.push(format!(
                "通道 {} 的声像数值超出 [-1.0, 1.0]：{}",
                ch.id, ch.pan
            ));
        }
        if ch.role == ChannelRole::Master {
            master_count += 1;
        }
    }

    if master_count == 0 {
        errors.push("混音拓扑缺少 Master 主总线通道".to_string());
    }

    stats.channel_count = channels.len();
    ids
}

fn collect_and_validate_sends(
    channels: &[ChannelSpec],
    channel_ids: &BTreeSet<String>,
    errors: &mut Vec<String>,
    stats: &mut ManifestStats,
) -> BTreeSet<String> {
    let mut send_ids = BTreeSet::new();
    let mut total_sends = 0usize;

    for ch in channels {
        if let Some(dest) = &ch.destination_channel_id {
            if dest == &ch.id {
                errors.push(format!("通道 {} 的输出目标不能指向自身", ch.id));
            } else if !channel_ids.contains(dest) {
                errors.push(format!("通道 {} 的输出目标通道不存在：{}", ch.id, dest));
            }
        }
        for send in &ch.sends {
            total_sends += 1;
            if send.id.trim().is_empty() {
                errors.push(format!("通道 {} 下存在空的发送 ID", ch.id));
            } else if !send_ids.insert(send.id.clone()) {
                errors.push(format!("发送 ID 重复：{}", send.id));
            }
            if send.destination_channel_id == ch.id {
                errors.push(format!("发送 {} 不能回环到源通道 {}", send.id, ch.id));
            } else if !channel_ids.contains(&send.destination_channel_id) {
                errors.push(format!(
                    "发送 {} 指向的目标通道不存在：{}",
                    send.id, send.destination_channel_id
                ));
            }
            if !send.volume.is_finite() || send.volume < 0.0 {
                errors.push(format!("发送 {} 的音量非法：{}", send.id, send.volume));
            }
        }
    }

    stats.send_count = total_sends;
    send_ids
}

fn detect_channel_routing_cycles(
    channels: &[ChannelSpec],
    channel_ids: &BTreeSet<String>,
    errors: &mut Vec<String>,
) {
    let mut adjacency: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for ch in channels {
        let targets = adjacency.entry(ch.id.as_str()).or_default();
        if let Some(dest) = &ch.destination_channel_id {
            if channel_ids.contains(dest) {
                targets.push(dest.as_str());
            }
        }
        for send in &ch.sends {
            if channel_ids.contains(&send.destination_channel_id) {
                targets.push(send.destination_channel_id.as_str());
            }
        }
    }

    let mut state: BTreeMap<&str, u8> = BTreeMap::new();
    for ch in channels {
        let id = ch.id.as_str();
        if state.get(id).copied().unwrap_or(0) == 0 {
            if dfs_has_cycle(id, &adjacency, &mut state) {
                errors.push(format!(
                    "通道与发送路由拓扑检测到循环依赖，涉及通道：{}",
                    id
                ));
            }
        }
    }
}

fn dfs_has_cycle<'a>(
    node: &'a str,
    adjacency: &BTreeMap<&'a str, Vec<&'a str>>,
    state: &mut BTreeMap<&'a str, u8>,
) -> bool {
    state.insert(node, 1);
    if let Some(neighbors) = adjacency.get(node) {
        for &next in neighbors {
            let next_state = state.get(next).copied().unwrap_or(0);
            if next_state == 1 {
                return true;
            }
            if next_state == 0 && dfs_has_cycle(next, adjacency, state) {
                return true;
            }
        }
    }
    state.insert(node, 2);
    false
}

fn validate_tracks<'a>(
    tracks: &'a [TrackSpec],
    channel_ids: &BTreeSet<String>,
    errors: &mut Vec<String>,
    stats: &mut ManifestStats,
) -> BTreeMap<&'a str, &'a TrackSpec> {
    let mut track_map = BTreeMap::new();
    for track in tracks {
        if track.id.trim().is_empty() {
            errors.push("存在空的轨道 ID".to_string());
            continue;
        }
        if track_map.insert(track.id.as_str(), track).is_some() {
            errors.push(format!("轨道 ID 重复：{}", track.id));
        }
        if let Some(ch_id) = &track.channel_id {
            if !channel_ids.contains(ch_id) {
                errors.push(format!("轨道 {} 引用的通道 ID 不存在：{}", track.id, ch_id));
            }
        }
        if let Some(parent_id) = &track.parent_track_id {
            if parent_id == &track.id {
                errors.push(format!("轨道 {} 的父轨道不能指向自身", track.id));
            }
        }
    }

    for track in tracks {
        if let Some(parent_id) = &track.parent_track_id {
            if parent_id != &track.id && !track_map.contains_key(parent_id.as_str()) {
                errors.push(format!(
                    "轨道 {} 引用的父轨道不存在：{}",
                    track.id, parent_id
                ));
            }
        }
    }

    stats.track_count = tracks.len();
    track_map
}

fn detect_track_parent_cycles(
    tracks: &[TrackSpec],
    track_map: &BTreeMap<&str, &TrackSpec>,
    errors: &mut Vec<String>,
) {
    let mut adjacency: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for track in tracks {
        if let Some(parent_id) = &track.parent_track_id {
            if track_map.contains_key(parent_id.as_str()) {
                adjacency
                    .entry(track.id.as_str())
                    .or_default()
                    .push(parent_id.as_str());
            }
        }
    }

    let mut state: BTreeMap<&str, u8> = BTreeMap::new();
    for track in tracks {
        let id = track.id.as_str();
        if state.get(id).copied().unwrap_or(0) == 0 {
            if dfs_has_cycle(id, &adjacency, &mut state) {
                errors.push(format!("轨道分组层级检测到循环引用，涉及轨道：{}", id));
            }
        }
    }
}

fn validate_plugins<'a>(
    plugins: &'a [PluginRef],
    channel_ids: &BTreeSet<String>,
    plugin_paths: &BTreeSet<String>,
    errors: &mut Vec<String>,
    degradations: &mut DegradationReport,
    stats: &mut ManifestStats,
) -> BTreeMap<&'a str, &'a PluginRef> {
    let mut plugin_map = BTreeMap::new();
    for plugin in plugins {
        if plugin.id.trim().is_empty() {
            errors.push("存在空的插件 ID".to_string());
            continue;
        }
        if plugin_map.insert(plugin.id.as_str(), plugin).is_some() {
            errors.push(format!("插件 ID 重复：{}", plugin.id));
        }
        if !channel_ids.contains(&plugin.channel_id) {
            errors.push(format!(
                "插件 {} 挂载的目标通道不存在：{}",
                plugin.id, plugin.channel_id
            ));
        }
        if let Some(path) = &plugin.state_path {
            if !plugin_paths.contains(path) {
                errors.push(format!(
                    "插件 {} 引用的状态文件不在 ZIP 清单中：{}",
                    plugin.id, path
                ));
            }
        }
        if plugin.format == PluginFormat::Unknown {
            degradations.push(
                DegradationSeverity::Lossy,
                DegradationCategory::UnsupportedPluginFormat,
                plugin.id.clone(),
                format!("插件 {} 的格式不受支持，将旁路处理", plugin.name),
            );
        }
    }
    stats.plugin_count = plugins.len();
    plugin_map
}

fn validate_clips(
    clips: &[ClipSpec],
    track_map: &BTreeMap<&str, &TrackSpec>,
    audio_paths: &BTreeSet<String>,
    default_time_unit: TimeUnit,
    errors: &mut Vec<String>,
    degradations: &mut DegradationReport,
    stats: &mut ManifestStats,
) {
    let mut clip_ids = BTreeSet::new();
    let mut total_warp_points = 0usize;

    for clip in clips {
        if clip.id.trim().is_empty() {
            errors.push("存在空的片段 ID".to_string());
            continue;
        }
        if !clip_ids.insert(clip.id.clone()) {
            errors.push(format!("片段 ID 重复：{}", clip.id));
        }
        let track = track_map.get(clip.track_id.as_str()).copied();
        match track {
            None => errors.push(format!(
                "片段 {} 引用的轨道不存在：{}",
                clip.id, clip.track_id
            )),
            Some(t) => {
                if clip.time_unit != t.time_unit {
                    degradations.push(
                        DegradationSeverity::Warning,
                        DegradationCategory::TimeUnitConversion,
                        clip.id.clone(),
                        format!(
                            "片段 {} 时间单位与所属轨道 {} 不一致，将依据速度图换算",
                            clip.id, t.id
                        ),
                    );
                }
            }
        }
        if clip.time_unit != default_time_unit {
            degradations.push(
                DegradationSeverity::Info,
                DegradationCategory::TimeUnitConversion,
                clip.id.clone(),
                format!("片段 {} 使用非默认时间单位，已标记需要时间轴映射", clip.id),
            );
        }
        if !clip.time.is_finite() || clip.time < 0.0 {
            errors.push(format!("片段 {} 的起始时间非法：{}", clip.id, clip.time));
        }
        if !clip.duration.is_finite() || clip.duration <= 0.0 {
            errors.push(format!(
                "片段 {} 的持续时间必须大于 0：{}",
                clip.id, clip.duration
            ));
        }
        if !clip.play_start.is_finite() || clip.play_start < 0.0 {
            errors.push(format!(
                "片段 {} 的播放偏移非法：{}",
                clip.id, clip.play_start
            ));
        }
        if let (Some(ls), Some(le)) = (clip.loop_start, clip.loop_end) {
            if !ls.is_finite() || !le.is_finite() || ls < 0.0 || le <= ls {
                errors.push(format!("片段 {} 的循环区间非法：[{}..{}]", clip.id, ls, le));
            }
        } else if clip.loop_start.is_some() || clip.loop_end.is_some() {
            errors.push(format!("片段 {} 的循环起止点必须成对出现", clip.id));
        }
        if let Some(audio_path) = &clip.audio_path {
            if !audio_paths.contains(audio_path) {
                errors.push(format!(
                    "片段 {} 引用的音频文件不在 ZIP 清单中：{}",
                    clip.id, audio_path
                ));
            }
        }
        total_warp_points += clip.warp_points.len();
        validate_warp_points(&clip.id, &clip.warp_points, errors, degradations);
    }

    stats.clip_count = clips.len();
    stats.warp_point_count = total_warp_points;
}

fn validate_warp_points(
    clip_id: &str,
    warp_points: &[WarpPoint],
    errors: &mut Vec<String>,
    degradations: &mut DegradationReport,
) {
    if warp_points.is_empty() {
        return;
    }
    if warp_points.len() == 1 {
        errors.push(format!(
            "片段 {} 的 WarpPoints 至少需要 2 个锚点以形成有效映射",
            clip_id
        ));
        return;
    }
    let mut prev: Option<&WarpPoint> = None;
    for (idx, wp) in warp_points.iter().enumerate() {
        if !wp.time.is_finite() || wp.time < 0.0 {
            errors.push(format!(
                "片段 {} 的 WarpPoint #{} 目标时间非法：{}",
                clip_id, idx, wp.time
            ));
        }
        if !wp.content_time.is_finite() || wp.content_time < 0.0 {
            errors.push(format!(
                "片段 {} 的 WarpPoint #{} 内容时间非法：{}",
                clip_id, idx, wp.content_time
            ));
        }
        if let Some(p) = prev {
            let dt = wp.time - p.time;
            let dc = wp.content_time - p.content_time;
            if dt <= TIME_EPSILON {
                errors.push(format!(
                    "片段 {} 的 WarpPoint #{} 目标时间未严格递增",
                    clip_id, idx
                ));
            } else if dc <= TIME_EPSILON {
                errors.push(format!(
                    "片段 {} 的 WarpPoint #{} 内容时间未严格递增",
                    clip_id, idx
                ));
            } else {
                let ratio = dc / dt;
                if ratio > MAX_RECOMMENDED_WARP_RATIO || ratio < MIN_RECOMMENDED_WARP_RATIO {
                    degradations.push(
                        DegradationSeverity::Warning,
                        DegradationCategory::ExtremeWarpRatio,
                        clip_id.to_string(),
                        format!(
                            "片段 {} 的 WarpPoint #{} 伸缩倍率 {:.2} 超出推荐范围",
                            clip_id, idx, ratio
                        ),
                    );
                }
            }
        }
        prev = Some(wp);
    }
}

#[allow(clippy::too_many_arguments)]
fn validate_automations(
    automations: &[AutomationEnvelope],
    track_map: &BTreeMap<&str, &TrackSpec>,
    channel_ids: &BTreeSet<String>,
    send_ids: &BTreeSet<String>,
    plugin_map: &BTreeMap<&str, &PluginRef>,
    default_time_unit: TimeUnit,
    errors: &mut Vec<String>,
    degradations: &mut DegradationReport,
    stats: &mut ManifestStats,
) {
    let mut env_ids = BTreeSet::new();
    let mut total_points = 0usize;

    for env in automations {
        if env.id.trim().is_empty() {
            errors.push("存在空的自动化包络 ID".to_string());
            continue;
        }
        if !env_ids.insert(env.id.clone()) {
            errors.push(format!("自动化包络 ID 重复：{}", env.id));
        }
        if let Some(track_id) = &env.track_id {
            match track_map.get(track_id.as_str()) {
                None => errors.push(format!(
                    "自动化包络 {} 引用的轨道不存在：{}",
                    env.id, track_id
                )),
                Some(t) => {
                    if env.time_unit != t.time_unit {
                        degradations.push(
                            DegradationSeverity::Warning,
                            DegradationCategory::TimeUnitConversion,
                            env.id.clone(),
                            format!(
                                "自动化包络 {} 时间单位与所属轨道 {} 不一致，将执行换算",
                                env.id, t.id
                            ),
                        );
                    }
                }
            }
        } else if env.time_unit != default_time_unit {
            degradations.push(
                DegradationSeverity::Info,
                DegradationCategory::TimeUnitConversion,
                env.id.clone(),
                format!("自动化包络 {} 使用非默认时间单位", env.id),
            );
        }

        if !env.min_value.is_finite()
            || !env.max_value.is_finite()
            || env.max_value <= env.min_value
        {
            errors.push(format!(
                "自动化包络 {} 的值域范围非法：[{}..{}]",
                env.id, env.min_value, env.max_value
            ));
        }

        match env.target_kind {
            AutomationTargetKind::ChannelVolume | AutomationTargetKind::ChannelPan => {
                if !channel_ids.contains(&env.target_id) {
                    errors.push(format!(
                        "自动化包络 {} 引用的通道目标不存在：{}",
                        env.id, env.target_id
                    ));
                }
            }
            AutomationTargetKind::SendVolume => {
                if !send_ids.contains(&env.target_id) {
                    errors.push(format!(
                        "自动化包络 {} 引用的发送目标不存在：{}",
                        env.id, env.target_id
                    ));
                }
            }
            AutomationTargetKind::PluginParameter => match plugin_map.get(env.target_id.as_str()) {
                None => errors.push(format!(
                    "自动化包络 {} 引用的插件不存在：{}",
                    env.id, env.target_id
                )),
                Some(plugin) => match &env.parameter_id {
                    None => errors.push(format!("自动化包络 {} 缺少插件参数 ID", env.id)),
                    Some(param) => {
                        if !plugin.parameters.contains(param) {
                            degradations.push(
                                DegradationSeverity::Lossy,
                                DegradationCategory::DroppedAutomationTarget,
                                env.id.clone(),
                                format!(
                                    "自动化包络 {} 引用的插件参数 {} 未在插件清单声明，导入时将丢弃",
                                    env.id, param
                                ),
                            );
                        }
                    }
                },
            },
            AutomationTargetKind::Tempo => {}
            AutomationTargetKind::Unknown => {
                degradations.push(
                    DegradationSeverity::Lossy,
                    DegradationCategory::DroppedAutomationTarget,
                    env.id.clone(),
                    format!("自动化包络 {} 的目标类型不受支持，导入时将忽略", env.id),
                );
            }
        }

        total_points += env.points.len();
        validate_automation_points(env, errors, degradations);
    }

    stats.automation_count = automations.len();
    stats.automation_point_count = total_points;
}

fn validate_automation_points(
    env: &AutomationEnvelope,
    errors: &mut Vec<String>,
    degradations: &mut DegradationReport,
) {
    let mut prev_time: Option<f64> = None;
    let mut warned_bezier = false;
    let mut warned_exponential = false;

    for (idx, pt) in env.points.iter().enumerate() {
        if !pt.time.is_finite() || pt.time < 0.0 {
            errors.push(format!(
                "自动化包络 {} 的控制点 #{} 时间非法：{}",
                env.id, idx, pt.time
            ));
        }
        if !pt.value.is_finite() {
            errors.push(format!(
                "自动化包络 {} 的控制点 #{} 数值非法：{}",
                env.id, idx, pt.value
            ));
        } else if env.max_value > env.min_value
            && (pt.value < env.min_value - TIME_EPSILON || pt.value > env.max_value + TIME_EPSILON)
        {
            errors.push(format!(
                "自动化包络 {} 的控制点 #{} 数值 {} 超出值域 [{}..{}]",
                env.id, idx, pt.value, env.min_value, env.max_value
            ));
        }
        if let Some(tension) = pt.tension {
            if !tension.is_finite() || !(-1.0..=1.0).contains(&tension) {
                errors.push(format!(
                    "自动化包络 {} 的控制点 #{} 张力参数超出 [-1.0, 1.0]：{}",
                    env.id, idx, tension
                ));
            }
        }
        if let Some(prev) = prev_time {
            if pt.time < prev - TIME_EPSILON {
                errors.push(format!(
                    "自动化包络 {} 的控制点 #{} 时间倒流：{} < {}",
                    env.id, idx, pt.time, prev
                ));
            } else if (pt.time - prev).abs() <= TIME_EPSILON {
                errors.push(format!(
                    "自动化包络 {} 的控制点 #{} 存在重复时间戳：{}",
                    env.id, idx, pt.time
                ));
            }
        }
        match pt.interpolation {
            InterpolationKind::Bezier if !warned_bezier => {
                warned_bezier = true;
                degradations.push(
                    DegradationSeverity::Warning,
                    DegradationCategory::UnsupportedInterpolation,
                    env.id.clone(),
                    format!(
                        "自动化包络 {} 使用贝塞尔插值，目标宿主可能降级为线性插值",
                        env.id
                    ),
                );
            }
            InterpolationKind::Exponential if !warned_exponential => {
                warned_exponential = true;
                degradations.push(
                    DegradationSeverity::Warning,
                    DegradationCategory::UnsupportedInterpolation,
                    env.id.clone(),
                    format!(
                        "自动化包络 {} 使用指数插值，目标宿主可能降级为线性插值",
                        env.id
                    ),
                );
            }
            _ => {}
        }
        prev_time = Some(pt.time);
    }
}

#[cfg(test)]
mod tests;
