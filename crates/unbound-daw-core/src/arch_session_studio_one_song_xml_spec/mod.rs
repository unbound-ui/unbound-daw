use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum StudioOneTrackKind {
    Audio,
    Instrument,
    Automation,
    Folder,
    Bus,
    Vca,
    Chord,
    Arranger,
    Marker,
    Video,
}

impl StudioOneTrackKind {
    pub fn parse_xml_tag(tag: &str) -> Option<Self> {
        match tag.trim() {
            "AudioTrack" => Some(Self::Audio),
            "MusicTrack" | "InstrumentTrack" => Some(Self::Instrument),
            "AutomationTrack" => Some(Self::Automation),
            "FolderTrack" => Some(Self::Folder),
            "BusTrack" => Some(Self::Bus),
            "VcaTrack" => Some(Self::Vca),
            "ChordTrack" => Some(Self::Chord),
            "ArrangerTrack" => Some(Self::Arranger),
            "MarkerTrack" => Some(Self::Marker),
            "VideoTrack" => Some(Self::Video),
            _ => None,
        }
    }

    pub fn as_xml_tag(self) -> &'static str {
        match self {
            Self::Audio => "AudioTrack",
            Self::Instrument => "MusicTrack",
            Self::Automation => "AutomationTrack",
            Self::Folder => "FolderTrack",
            Self::Bus => "BusTrack",
            Self::Vca => "VcaTrack",
            Self::Chord => "ChordTrack",
            Self::Arranger => "ArrangerTrack",
            Self::Marker => "MarkerTrack",
            Self::Video => "VideoTrack",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum StudioOneChannelKind {
    AudioInput,
    AudioOutput,
    AudioTrack,
    AudioSynth,
    AudioEffect,
    AudioVca,
    AudioSub,
}

impl StudioOneChannelKind {
    pub fn parse_xml_class(class_name: &str) -> Option<Self> {
        match class_name.trim() {
            "AudioInputChannel" => Some(Self::AudioInput),
            "AudioOutputChannel" => Some(Self::AudioOutput),
            "AudioTrackChannel" => Some(Self::AudioTrack),
            "AudioSynthChannel" => Some(Self::AudioSynth),
            "AudioEffectChannel" => Some(Self::AudioEffect),
            "AudioVcaChannel" => Some(Self::AudioVca),
            "AudioSubChannel" => Some(Self::AudioSub),
            _ => None,
        }
    }

    pub fn as_xml_class(self) -> &'static str {
        match self {
            Self::AudioInput => "AudioInputChannel",
            Self::AudioOutput => "AudioOutputChannel",
            Self::AudioTrack => "AudioTrackChannel",
            Self::AudioSynth => "AudioSynthChannel",
            Self::AudioEffect => "AudioEffectChannel",
            Self::AudioVca => "AudioVcaChannel",
            Self::AudioSub => "AudioSubChannel",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum StudioOneXmlSeverity {
    Error,
    Warning,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StudioOneValidationIssue {
    pub severity: StudioOneXmlSeverity,
    pub code: String,
    pub path: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StudioOneDocumentMeta {
    pub format_version: String,
    pub host_name: String,
    pub host_version: String,
    pub title: String,
    pub sample_rate_hz: u32,
    pub frame_rate_fps: f64,
    pub tempo_bpm: f64,
    pub time_signature_num: u16,
    pub time_signature_den: u16,
    pub bit_depth: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StudioOneMediaPoolRef {
    pub media_id: String,
    pub relative_path: String,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StudioOneTrackRef {
    pub track_id: String,
    pub name: String,
    pub kind: StudioOneTrackKind,
    pub parent_folder_id: Option<String>,
    pub output_channel_id: Option<String>,
    pub media_ids: Vec<String>,
    pub muted: bool,
    pub soloed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StudioOneChannelRef {
    pub channel_id: String,
    pub name: String,
    pub kind: StudioOneChannelKind,
    pub parent_bus_id: Option<String>,
    pub vca_id: Option<String>,
    pub channel_count: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StudioOneSongXmlDocument {
    pub meta: StudioOneDocumentMeta,
    pub tracks: Vec<StudioOneTrackRef>,
    pub channels: Vec<StudioOneChannelRef>,
    pub media_pool: Vec<StudioOneMediaPoolRef>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StudioOneValidationReport {
    pub valid: bool,
    pub error_count: usize,
    pub warning_count: usize,
    pub track_count: usize,
    pub channel_count: usize,
    pub media_count: usize,
    pub resolved_media_refs: usize,
    pub issues: Vec<StudioOneValidationIssue>,
}

fn is_supported_sample_rate(rate: u32) -> bool {
    matches!(
        rate,
        22_050 | 32_000 | 44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000 | 384_000
    )
}

fn is_supported_bit_depth(depth: u16) -> bool {
    matches!(depth, 16 | 24 | 32 | 64)
}

fn is_valid_version_token(version: &str) -> bool {
    let trimmed = version.trim();
    if trimmed.is_empty() {
        return false;
    }
    let parts: Vec<&str> = trimmed.split('.').collect();
    if parts.len() < 2 || parts.len() > 4 {
        return false;
    }
    parts
        .iter()
        .all(|segment| !segment.is_empty() && segment.bytes().all(|b| b.is_ascii_digit()))
}

fn is_safe_relative_media_path(path: &str) -> bool {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return false;
    }
    if trimmed.starts_with('/') || trimmed.starts_with('\\') {
        return false;
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return false;
    }
    trimmed
        .split(['/', '\\'])
        .all(|segment| !segment.is_empty() && segment != "..")
}

fn push_issue(
    issues: &mut Vec<StudioOneValidationIssue>,
    severity: StudioOneXmlSeverity,
    code: &str,
    path: String,
    message: String,
) {
    issues.push(StudioOneValidationIssue {
        severity,
        code: code.to_string(),
        path,
        message,
    });
}

fn validate_metadata(meta: &StudioOneDocumentMeta, issues: &mut Vec<StudioOneValidationIssue>) {
    if !is_valid_version_token(&meta.format_version) {
        push_issue(
            issues,
            StudioOneXmlSeverity::Error,
            "S1_META_VERSION_INVALID",
            "Song.meta.format_version".to_string(),
            format!("工程格式版本号无效：{}", meta.format_version),
        );
    }

    if meta.host_name.trim().is_empty() {
        push_issue(
            issues,
            StudioOneXmlSeverity::Error,
            "S1_META_HOST_EMPTY",
            "Song.meta.host_name".to_string(),
            "宿主名称不能为空".to_string(),
        );
    } else if !meta.host_name.contains("Studio One") && !meta.host_name.contains("PreSonus") {
        push_issue(
            issues,
            StudioOneXmlSeverity::Warning,
            "S1_META_HOST_NONSTANDARD",
            "Song.meta.host_name".to_string(),
            format!("宿主名称非标准 Studio One 标识：{}", meta.host_name),
        );
    }

    if meta.host_version.trim().is_empty() {
        push_issue(
            issues,
            StudioOneXmlSeverity::Warning,
            "S1_META_HOST_VERSION_EMPTY",
            "Song.meta.host_version".to_string(),
            "宿主版本号为空，建议补充以便兼容性核对".to_string(),
        );
    }

    if meta.title.trim().is_empty() {
        push_issue(
            issues,
            StudioOneXmlSeverity::Warning,
            "S1_META_TITLE_EMPTY",
            "Song.meta.title".to_string(),
            "工程标题为空".to_string(),
        );
    }

    if !is_supported_sample_rate(meta.sample_rate_hz) {
        push_issue(
            issues,
            StudioOneXmlSeverity::Error,
            "S1_META_SAMPLE_RATE_UNSUPPORTED",
            "Song.meta.sample_rate_hz".to_string(),
            format!("不支持的工程采样率：{} Hz", meta.sample_rate_hz),
        );
    }

    if !is_supported_bit_depth(meta.bit_depth) {
        push_issue(
            issues,
            StudioOneXmlSeverity::Error,
            "S1_META_BIT_DEPTH_UNSUPPORTED",
            "Song.meta.bit_depth".to_string(),
            format!("不支持的工程位深：{} bit", meta.bit_depth),
        );
    }

    if !meta.frame_rate_fps.is_finite() || meta.frame_rate_fps < 1.0 || meta.frame_rate_fps > 240.0
    {
        push_issue(
            issues,
            StudioOneXmlSeverity::Error,
            "S1_META_FRAME_RATE_INVALID",
            "Song.meta.frame_rate_fps".to_string(),
            format!(
                "工程帧率超出有效范围（1 到 240 fps）：{}",
                meta.frame_rate_fps
            ),
        );
    }

    if !meta.tempo_bpm.is_finite() || meta.tempo_bpm < 20.0 || meta.tempo_bpm > 400.0 {
        push_issue(
            issues,
            StudioOneXmlSeverity::Error,
            "S1_META_TEMPO_INVALID",
            "Song.meta.tempo_bpm".to_string(),
            format!("工程速度超出有效范围（20 到 400 BPM）：{}", meta.tempo_bpm),
        );
    }

    if meta.time_signature_num == 0 || meta.time_signature_num > 64 {
        push_issue(
            issues,
            StudioOneXmlSeverity::Error,
            "S1_META_TIMESIG_NUM_INVALID",
            "Song.meta.time_signature_num".to_string(),
            format!(
                "拍号分子超出有效范围（1 到 64）：{}",
                meta.time_signature_num
            ),
        );
    }

    if meta.time_signature_den == 0
        || meta.time_signature_den > 64
        || !meta.time_signature_den.is_power_of_two()
    {
        push_issue(
            issues,
            StudioOneXmlSeverity::Error,
            "S1_META_TIMESIG_DEN_INVALID",
            "Song.meta.time_signature_den".to_string(),
            format!(
                "拍号分母必须为 1 到 64 之间的 2 的幂：{}",
                meta.time_signature_den
            ),
        );
    }
}

fn validate_media_pool<'a>(
    media_pool: &'a [StudioOneMediaPoolRef],
    project_sample_rate_hz: u32,
    issues: &mut Vec<StudioOneValidationIssue>,
) -> BTreeMap<&'a str, &'a StudioOneMediaPoolRef> {
    let mut index = BTreeMap::new();
    for (idx, item) in media_pool.iter().enumerate() {
        let base_path = format!("Song.media_pool[{idx}]");
        let id = item.media_id.trim();
        if id.is_empty() {
            push_issue(
                issues,
                StudioOneXmlSeverity::Error,
                "S1_MEDIA_ID_EMPTY",
                format!("{base_path}.media_id"),
                "媒体池条目缺少有效 ID".to_string(),
            );
            continue;
        }
        if index.insert(id, item).is_some() {
            push_issue(
                issues,
                StudioOneXmlSeverity::Error,
                "S1_MEDIA_ID_DUPLICATE",
                format!("{base_path}.media_id"),
                format!("媒体池 ID 重复：{id}"),
            );
        }

        if !is_safe_relative_media_path(&item.relative_path) {
            push_issue(
                issues,
                StudioOneXmlSeverity::Error,
                "S1_MEDIA_PATH_INVALID",
                format!("{base_path}.relative_path"),
                format!("媒体路径不安全或为空：{}", item.relative_path),
            );
        }

        if !is_supported_sample_rate(item.sample_rate_hz) {
            push_issue(
                issues,
                StudioOneXmlSeverity::Error,
                "S1_MEDIA_SAMPLE_RATE_UNSUPPORTED",
                format!("{base_path}.sample_rate_hz"),
                format!("媒体条目采样率不支持：{} Hz", item.sample_rate_hz),
            );
        } else if is_supported_sample_rate(project_sample_rate_hz)
            && item.sample_rate_hz != project_sample_rate_hz
        {
            push_issue(
                issues,
                StudioOneXmlSeverity::Warning,
                "S1_MEDIA_SAMPLE_RATE_MISMATCH",
                format!("{base_path}.sample_rate_hz"),
                format!(
                    "媒体条目采样率（{} Hz）与工程采样率（{} Hz）不一致",
                    item.sample_rate_hz, project_sample_rate_hz
                ),
            );
        }

        if item.channel_count == 0 || item.channel_count > 64 {
            push_issue(
                issues,
                StudioOneXmlSeverity::Error,
                "S1_MEDIA_CHANNEL_COUNT_INVALID",
                format!("{base_path}.channel_count"),
                format!("媒体条目声道数无效（1 到 64）：{}", item.channel_count),
            );
        }
    }
    index
}

fn has_parent_cycle<'a>(start: &'a str, parents: &BTreeMap<&'a str, &'a str>) -> bool {
    let mut visited = BTreeSet::new();
    let mut cursor = Some(start);
    while let Some(node) = cursor {
        if !visited.insert(node) {
            return true;
        }
        cursor = parents.get(node).copied();
    }
    false
}

fn validate_channels<'a>(
    channels: &'a [StudioOneChannelRef],
    issues: &mut Vec<StudioOneValidationIssue>,
) -> BTreeMap<&'a str, &'a StudioOneChannelRef> {
    let mut index = BTreeMap::new();
    for (idx, ch) in channels.iter().enumerate() {
        let base_path = format!("Song.channels[{idx}]");
        let id = ch.channel_id.trim();
        if id.is_empty() {
            push_issue(
                issues,
                StudioOneXmlSeverity::Error,
                "S1_CHANNEL_ID_EMPTY",
                format!("{base_path}.channel_id"),
                "混音器通道缺少有效 ID".to_string(),
            );
            continue;
        }
        if index.insert(id, ch).is_some() {
            push_issue(
                issues,
                StudioOneXmlSeverity::Error,
                "S1_CHANNEL_ID_DUPLICATE",
                format!("{base_path}.channel_id"),
                format!("混音器通道 ID 重复：{id}"),
            );
        }
        if ch.name.trim().is_empty() {
            push_issue(
                issues,
                StudioOneXmlSeverity::Warning,
                "S1_CHANNEL_NAME_EMPTY",
                format!("{base_path}.name"),
                format!("混音器通道 {id} 名称为空"),
            );
        }
        if ch.channel_count == 0 || ch.channel_count > 64 {
            push_issue(
                issues,
                StudioOneXmlSeverity::Error,
                "S1_CHANNEL_COUNT_INVALID",
                format!("{base_path}.channel_count"),
                format!("通道 {id} 声道数无效（1 到 64）：{}", ch.channel_count),
            );
        }
    }

    let mut bus_parents = BTreeMap::new();
    for (idx, ch) in channels.iter().enumerate() {
        let id = ch.channel_id.trim();
        let base_path = format!("Song.channels[{idx}]");
        if let Some(bus_raw) = ch.parent_bus_id.as_deref() {
            let bus_id = bus_raw.trim();
            if bus_id.is_empty() {
                push_issue(
                    issues,
                    StudioOneXmlSeverity::Error,
                    "S1_CHANNEL_PARENT_BUS_EMPTY",
                    format!("{base_path}.parent_bus_id"),
                    format!("通道 {id} 的父总线引用为空字符串"),
                );
            } else if bus_id == id {
                push_issue(
                    issues,
                    StudioOneXmlSeverity::Error,
                    "S1_CHANNEL_PARENT_BUS_SELF",
                    format!("{base_path}.parent_bus_id"),
                    format!("通道 {id} 不能将自身作为父总线"),
                );
            } else if let Some(target) = index.get(bus_id) {
                if !matches!(
                    target.kind,
                    StudioOneChannelKind::AudioSub | StudioOneChannelKind::AudioOutput
                ) {
                    push_issue(
                        issues,
                        StudioOneXmlSeverity::Warning,
                        "S1_CHANNEL_PARENT_BUS_KIND",
                        format!("{base_path}.parent_bus_id"),
                        format!(
                            "通道 {id} 指向的父总线 {bus_id} 类型为 {:?}，非典型总线或输出通道",
                            target.kind
                        ),
                    );
                }
                if !id.is_empty() {
                    bus_parents.insert(id, bus_id);
                }
            } else {
                push_issue(
                    issues,
                    StudioOneXmlSeverity::Error,
                    "S1_CHANNEL_PARENT_BUS_MISSING",
                    format!("{base_path}.parent_bus_id"),
                    format!("通道 {id} 引用的父总线不存在：{bus_id}"),
                );
            }
        }

        if let Some(vca_raw) = ch.vca_id.as_deref() {
            let vca_id = vca_raw.trim();
            if vca_id.is_empty() {
                push_issue(
                    issues,
                    StudioOneXmlSeverity::Error,
                    "S1_CHANNEL_VCA_EMPTY",
                    format!("{base_path}.vca_id"),
                    format!("通道 {id} 的 VCA 引用为空字符串"),
                );
            } else if vca_id == id {
                push_issue(
                    issues,
                    StudioOneXmlSeverity::Error,
                    "S1_CHANNEL_VCA_SELF",
                    format!("{base_path}.vca_id"),
                    format!("通道 {id} 不能将自身作为 VCA 控制器"),
                );
            } else if let Some(target) = index.get(vca_id) {
                if target.kind != StudioOneChannelKind::AudioVca {
                    push_issue(
                        issues,
                        StudioOneXmlSeverity::Error,
                        "S1_CHANNEL_VCA_KIND_INVALID",
                        format!("{base_path}.vca_id"),
                        format!("通道 {id} 引用的 VCA 目标 {vca_id} 类型不是 AudioVca"),
                    );
                }
            } else {
                push_issue(
                    issues,
                    StudioOneXmlSeverity::Error,
                    "S1_CHANNEL_VCA_MISSING",
                    format!("{base_path}.vca_id"),
                    format!("通道 {id} 引用的 VCA 控制器不存在：{vca_id}"),
                );
            }
        }
    }

    let mut reported_cycles = BTreeSet::new();
    for (idx, ch) in channels.iter().enumerate() {
        let id = ch.channel_id.trim();
        if !id.is_empty() && has_parent_cycle(id, &bus_parents) && reported_cycles.insert(id) {
            push_issue(
                issues,
                StudioOneXmlSeverity::Error,
                "S1_CHANNEL_BUS_CYCLE",
                format!("Song.channels[{idx}].parent_bus_id"),
                format!("通道 {id} 的父总线路由存在循环引用"),
            );
        }
    }

    index
}

fn validate_tracks(
    tracks: &[StudioOneTrackRef],
    channel_index: &BTreeMap<&str, &StudioOneChannelRef>,
    media_index: &BTreeMap<&str, &StudioOneMediaPoolRef>,
    issues: &mut Vec<StudioOneValidationIssue>,
) -> usize {
    let mut track_index = BTreeMap::new();
    for (idx, track) in tracks.iter().enumerate() {
        let base_path = format!("Song.tracks[{idx}]");
        let id = track.track_id.trim();
        if id.is_empty() {
            push_issue(
                issues,
                StudioOneXmlSeverity::Error,
                "S1_TRACK_ID_EMPTY",
                format!("{base_path}.track_id"),
                "轨道缺少有效 ID".to_string(),
            );
            continue;
        }
        if track_index.insert(id, track).is_some() {
            push_issue(
                issues,
                StudioOneXmlSeverity::Error,
                "S1_TRACK_ID_DUPLICATE",
                format!("{base_path}.track_id"),
                format!("轨道 ID 重复：{id}"),
            );
        }
        if track.name.trim().is_empty() {
            push_issue(
                issues,
                StudioOneXmlSeverity::Warning,
                "S1_TRACK_NAME_EMPTY",
                format!("{base_path}.name"),
                format!("轨道 {id} 名称为空"),
            );
        }
    }

    let mut folder_parents = BTreeMap::new();
    let mut used_media_ids = BTreeSet::new();
    let mut resolved_media_refs = 0usize;

    for (idx, track) in tracks.iter().enumerate() {
        let id = track.track_id.trim();
        let base_path = format!("Song.tracks[{idx}]");

        if let Some(folder_raw) = track.parent_folder_id.as_deref() {
            let folder_id = folder_raw.trim();
            if folder_id.is_empty() {
                push_issue(
                    issues,
                    StudioOneXmlSeverity::Error,
                    "S1_TRACK_FOLDER_EMPTY",
                    format!("{base_path}.parent_folder_id"),
                    format!("轨道 {id} 的父文件夹引用为空字符串"),
                );
            } else if folder_id == id {
                push_issue(
                    issues,
                    StudioOneXmlSeverity::Error,
                    "S1_TRACK_FOLDER_SELF",
                    format!("{base_path}.parent_folder_id"),
                    format!("轨道 {id} 不能将自身作为父文件夹"),
                );
            } else if let Some(target) = track_index.get(folder_id) {
                if target.kind != StudioOneTrackKind::Folder {
                    push_issue(
                        issues,
                        StudioOneXmlSeverity::Error,
                        "S1_TRACK_FOLDER_KIND_INVALID",
                        format!("{base_path}.parent_folder_id"),
                        format!("轨道 {id} 引用的父轨道 {folder_id} 不是文件夹轨道"),
                    );
                }
                if !id.is_empty() {
                    folder_parents.insert(id, folder_id);
                }
            } else {
                push_issue(
                    issues,
                    StudioOneXmlSeverity::Error,
                    "S1_TRACK_FOLDER_MISSING",
                    format!("{base_path}.parent_folder_id"),
                    format!("轨道 {id} 引用的父文件夹不存在：{folder_id}"),
                );
            }
        }

        if let Some(out_raw) = track.output_channel_id.as_deref() {
            let out_id = out_raw.trim();
            if out_id.is_empty() {
                push_issue(
                    issues,
                    StudioOneXmlSeverity::Error,
                    "S1_TRACK_OUTPUT_EMPTY",
                    format!("{base_path}.output_channel_id"),
                    format!("轨道 {id} 的输出通道引用为空字符串"),
                );
            } else if !channel_index.contains_key(out_id) {
                push_issue(
                    issues,
                    StudioOneXmlSeverity::Error,
                    "S1_TRACK_OUTPUT_MISSING",
                    format!("{base_path}.output_channel_id"),
                    format!("轨道 {id} 引用的输出通道不存在：{out_id}"),
                );
            }
        }

        let mut seen_on_track = BTreeSet::new();
        for (m_idx, media_raw) in track.media_ids.iter().enumerate() {
            let media_id = media_raw.trim();
            if media_id.is_empty() {
                push_issue(
                    issues,
                    StudioOneXmlSeverity::Error,
                    "S1_TRACK_MEDIA_ID_EMPTY",
                    format!("{base_path}.media_ids[{m_idx}]"),
                    format!("轨道 {id} 包含空的媒体引用 ID"),
                );
                continue;
            }
            if !seen_on_track.insert(media_id) {
                push_issue(
                    issues,
                    StudioOneXmlSeverity::Warning,
                    "S1_TRACK_MEDIA_ID_DUPLICATE",
                    format!("{base_path}.media_ids[{m_idx}]"),
                    format!("轨道 {id} 重复引用媒体 ID：{media_id}"),
                );
            }
            if !matches!(
                track.kind,
                StudioOneTrackKind::Audio | StudioOneTrackKind::Video
            ) {
                push_issue(
                    issues,
                    StudioOneXmlSeverity::Warning,
                    "S1_TRACK_MEDIA_KIND_MISMATCH",
                    format!("{base_path}.media_ids[{m_idx}]"),
                    format!("非音视频轨道 {id} 引用了媒体条目：{media_id}"),
                );
            }
            if media_index.contains_key(media_id) {
                resolved_media_refs += 1;
                used_media_ids.insert(media_id);
            } else {
                push_issue(
                    issues,
                    StudioOneXmlSeverity::Error,
                    "S1_TRACK_MEDIA_MISSING",
                    format!("{base_path}.media_ids[{m_idx}]"),
                    format!("轨道 {id} 引用的媒体条目不存在：{media_id}"),
                );
            }
        }
    }

    let mut reported_cycles = BTreeSet::new();
    for (idx, track) in tracks.iter().enumerate() {
        let id = track.track_id.trim();
        if !id.is_empty() && has_parent_cycle(id, &folder_parents) && reported_cycles.insert(id) {
            push_issue(
                issues,
                StudioOneXmlSeverity::Error,
                "S1_TRACK_FOLDER_CYCLE",
                format!("Song.tracks[{idx}].parent_folder_id"),
                format!("轨道 {id} 的文件夹层级存在循环引用"),
            );
        }
    }

    for media_id in media_index.keys() {
        if !used_media_ids.contains(media_id) {
            push_issue(
                issues,
                StudioOneXmlSeverity::Warning,
                "S1_MEDIA_ORPHAN",
                format!("Song.media_pool[{media_id}]"),
                format!("媒体池条目未被任何轨道引用：{media_id}"),
            );
        }
    }

    resolved_media_refs
}

pub fn validate_song_xml_document(doc: &StudioOneSongXmlDocument) -> StudioOneValidationReport {
    let mut issues = Vec::new();
    validate_metadata(&doc.meta, &mut issues);
    let media_index = validate_media_pool(&doc.media_pool, doc.meta.sample_rate_hz, &mut issues);
    let channel_index = validate_channels(&doc.channels, &mut issues);
    let resolved_media_refs =
        validate_tracks(&doc.tracks, &channel_index, &media_index, &mut issues);

    let error_count = issues
        .iter()
        .filter(|issue| issue.severity == StudioOneXmlSeverity::Error)
        .count();
    let warning_count = issues
        .iter()
        .filter(|issue| issue.severity == StudioOneXmlSeverity::Warning)
        .count();

    StudioOneValidationReport {
        valid: error_count == 0,
        error_count,
        warning_count,
        track_count: doc.tracks.len(),
        channel_count: doc.channels.len(),
        media_count: doc.media_pool.len(),
        resolved_media_refs,
        issues,
    }
}

pub fn parse_song_xml_attributes(tag_line: &str) -> BTreeMap<String, String> {
    let mut attrs = BTreeMap::new();
    let chars: Vec<char> = tag_line.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        while i < chars.len()
            && (chars[i].is_whitespace() || chars[i] == '<' || chars[i] == '/' || chars[i] == '>')
        {
            i += 1;
        }
        let key_start = i;
        while i < chars.len()
            && !chars[i].is_whitespace()
            && chars[i] != '='
            && chars[i] != '/'
            && chars[i] != '>'
        {
            i += 1;
        }
        if i == key_start {
            break;
        }
        let key: String = chars[key_start..i].iter().collect();
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() || chars[i] != '=' {
            continue;
        }
        i += 1;
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() || (chars[i] != '"' && chars[i] != '\'') {
            continue;
        }
        let quote = chars[i];
        i += 1;
        let val_start = i;
        while i < chars.len() && chars[i] != quote {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        let val: String = chars[val_start..i].iter().collect();
        i += 1;
        attrs.insert(key, val);
    }
    attrs
}

pub fn validate_song_meta_xml_line(xml_line: &str) -> Result<StudioOneDocumentMeta, String> {
    let attrs = parse_song_xml_attributes(xml_line);
    let get_required = |key: &str| -> Result<String, String> {
        attrs
            .get(key)
            .cloned()
            .filter(|v| !v.trim().is_empty())
            .ok_or_else(|| format!("缺少必需的 XML 属性：{key}"))
    };
    let sample_rate_raw = get_required("sampleRate")?;
    let sample_rate_hz = sample_rate_raw
        .parse::<u32>()
        .map_err(|_| format!("采样率属性格式错误：{sample_rate_raw}"))?;
    let frame_rate_raw = attrs.get("frameRate").map(String::as_str).unwrap_or("25.0");
    let frame_rate_fps = frame_rate_raw
        .parse::<f64>()
        .map_err(|_| format!("帧率属性格式错误：{frame_rate_raw}"))?;
    let tempo_raw = attrs.get("tempo").map(String::as_str).unwrap_or("120.0");
    let tempo_bpm = tempo_raw
        .parse::<f64>()
        .map_err(|_| format!("速度属性格式错误：{tempo_raw}"))?;
    let num_raw = attrs.get("timeSigNum").map(String::as_str).unwrap_or("4");
    let time_signature_num = num_raw
        .parse::<u16>()
        .map_err(|_| format!("拍号分子属性格式错误：{num_raw}"))?;
    let den_raw = attrs.get("timeSigDen").map(String::as_str).unwrap_or("4");
    let time_signature_den = den_raw
        .parse::<u16>()
        .map_err(|_| format!("拍号分母属性格式错误：{den_raw}"))?;
    let bit_raw = attrs.get("bitDepth").map(String::as_str).unwrap_or("24");
    let bit_depth = bit_raw
        .parse::<u16>()
        .map_err(|_| format!("位深属性格式错误：{bit_raw}"))?;

    Ok(StudioOneDocumentMeta {
        format_version: get_required("version")?,
        host_name: attrs
            .get("host")
            .cloned()
            .unwrap_or_else(|| "PreSonus Studio One".to_string()),
        host_version: attrs.get("hostVersion").cloned().unwrap_or_default(),
        title: attrs.get("title").cloned().unwrap_or_default(),
        sample_rate_hz,
        frame_rate_fps,
        tempo_bpm,
        time_signature_num,
        time_signature_den,
        bit_depth,
    })
}

pub fn build_track_routing_index(doc: &StudioOneSongXmlDocument) -> BTreeMap<String, Vec<String>> {
    let mut routing: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for track in &doc.tracks {
        if let Some(channel_id) = track.output_channel_id.as_deref() {
            let trimmed_ch = channel_id.trim();
            let trimmed_tr = track.track_id.trim();
            if !trimmed_ch.is_empty() && !trimmed_tr.is_empty() {
                routing
                    .entry(trimmed_ch.to_string())
                    .or_default()
                    .push(trimmed_tr.to_string());
            }
        }
    }
    for list in routing.values_mut() {
        list.sort();
    }
    routing
}

pub fn summarize_validation_report(report: &StudioOneValidationReport) -> String {
    let status = if report.valid { "通过" } else { "失败" };
    format!(
        "校验状态：{status}，错误 {} 项，警告 {} 项（轨道 {}，通道 {}，媒体 {}，已解析引用 {}）",
        report.error_count,
        report.warning_count,
        report.track_count,
        report.channel_count,
        report.media_count,
        report.resolved_media_refs
    )
}

#[cfg(test)]
mod tests;
