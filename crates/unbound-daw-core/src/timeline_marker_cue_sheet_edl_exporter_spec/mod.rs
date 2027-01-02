use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const CD_FRAMES_PER_SECOND: u64 = 75;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const MAX_CMX3600_EVENT_CAP: u32 = 9999;
const DEFAULT_CMX3600_EVENT_CAP: u32 = 999;
const DEFAULT_CUE_MAX_TRACKS: usize = 99;
const MIN_CD_TRACK_FRAMES: u64 = 300;
const MAX_TIMECODE_HOURS: u64 = 99;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimecodeFrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997NonDrop,
    Fps2997Drop,
    Fps30,
    Fps50,
    Fps5994Drop,
    Fps60,
}

impl TimecodeFrameRate {
    pub fn nominal_fps(self) -> u64 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997NonDrop | Self::Fps2997Drop | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps5994Drop | Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop | Self::Fps5994Drop)
    }

    pub fn drop_frames_per_minute(self) -> u64 {
        match self {
            Self::Fps2997Drop => 2,
            Self::Fps5994Drop => 4,
            _ => 0,
        }
    }

    pub fn rational_rate(self) -> (u64, u64) {
        match self {
            Self::Fps23976 => (24_000, 1_001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997NonDrop | Self::Fps2997Drop => (30_000, 1_001),
            Self::Fps30 => (30, 1),
            Self::Fps50 => (50, 1),
            Self::Fps5994Drop => (60_000, 1_001),
            Self::Fps60 => (60, 1),
        }
    }

    pub fn fcm_header(self) -> &'static str {
        if self.is_drop_frame() {
            "FCM: DROP FRAME"
        } else {
            "FCM: NON-DROP FRAME"
        }
    }

    pub fn display_label_zh(self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976 帧/秒（非丢帧）",
            Self::Fps24 => "24 帧/秒（非丢帧）",
            Self::Fps25 => "25 帧/秒（非丢帧）",
            Self::Fps2997NonDrop => "29.97 帧/秒（非丢帧）",
            Self::Fps2997Drop => "29.97 帧/秒（丢帧）",
            Self::Fps30 => "30 帧/秒（非丢帧）",
            Self::Fps50 => "50 帧/秒（非丢帧）",
            Self::Fps5994Drop => "59.94 帧/秒（丢帧）",
            Self::Fps60 => "60 帧/秒（非丢帧）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub drop_frame: bool,
}

impl Timecode {
    pub fn from_total_frames(
        total_frames: u64,
        rate: TimecodeFrameRate,
    ) -> Result<Self, ExportError> {
        let fps = rate.nominal_fps();
        let drop = rate.drop_frames_per_minute();
        let adjusted = if drop > 0 {
            let frames_per_min = fps.checked_mul(60).ok_or(ExportError::TimecodeOverflow)?;
            let frames_per_10min = frames_per_min
                .checked_mul(10)
                .and_then(|v| v.checked_sub(drop.saturating_mul(9)))
                .ok_or(ExportError::TimecodeOverflow)?;
            let ten_min_blocks = total_frames / frames_per_10min;
            let rem = total_frames % frames_per_10min;
            let mut extra = ten_min_blocks
                .checked_mul(drop.saturating_mul(9))
                .ok_or(ExportError::TimecodeOverflow)?;
            if rem >= drop {
                let adj_rem = rem - drop;
                let min_step = frames_per_min
                    .checked_sub(drop)
                    .ok_or(ExportError::TimecodeOverflow)?;
                let mins_in_block = adj_rem / min_step;
                extra = extra
                    .checked_add(
                        mins_in_block
                            .checked_mul(drop)
                            .ok_or(ExportError::TimecodeOverflow)?,
                    )
                    .ok_or(ExportError::TimecodeOverflow)?;
            }
            total_frames
                .checked_add(extra)
                .ok_or(ExportError::TimecodeOverflow)?
        } else {
            total_frames
        };

        let frames = adjusted % fps;
        let total_seconds = adjusted / fps;
        let seconds = total_seconds % 60;
        let total_minutes = total_seconds / 60;
        let minutes = total_minutes % 60;
        let hours = total_minutes / 60;

        if hours > MAX_TIMECODE_HOURS {
            return Err(ExportError::TimecodeHourLimitExceeded);
        }

        let hours_u8 = u8::try_from(hours).map_err(|_| ExportError::TimecodeOverflow)?;
        let minutes_u8 = u8::try_from(minutes).map_err(|_| ExportError::TimecodeOverflow)?;
        let seconds_u8 = u8::try_from(seconds).map_err(|_| ExportError::TimecodeOverflow)?;
        let frames_u8 = u8::try_from(frames).map_err(|_| ExportError::TimecodeOverflow)?;

        Ok(Self {
            hours: hours_u8,
            minutes: minutes_u8,
            seconds: seconds_u8,
            frames: frames_u8,
            drop_frame: rate.is_drop_frame(),
        })
    }

    pub fn from_sample(
        sample_pos: u64,
        sample_rate: u32,
        rate: TimecodeFrameRate,
        offset_frames: u64,
    ) -> Result<Self, ExportError> {
        if sample_rate == 0 {
            return Err(ExportError::InvalidSampleRate);
        }
        let (num, den) = rate.rational_rate();
        let numerator = u128::from(sample_pos)
            .checked_mul(u128::from(num))
            .ok_or(ExportError::TimecodeOverflow)?;
        let denominator = u128::from(sample_rate)
            .checked_mul(u128::from(den))
            .ok_or(ExportError::TimecodeOverflow)?;
        let frames_u128 = numerator / denominator;
        let frames = u64::try_from(frames_u128).map_err(|_| ExportError::TimecodeOverflow)?;
        let total = frames
            .checked_add(offset_frames)
            .ok_or(ExportError::TimecodeOverflow)?;
        Self::from_total_frames(total, rate)
    }

    pub fn format_cmx3600(&self) -> String {
        let sep = if self.drop_frame { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

impl fmt::Display for Timecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_cmx3600())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MarkerKind {
    Cue,
    Chapter,
    Section,
    CutPoint,
    LoopStart,
    LoopEnd,
    PunchIn,
    PunchOut,
    Note,
    AdrLine,
}

impl MarkerKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Cue => "提示点",
            Self::Chapter => "章节",
            Self::Section => "段落",
            Self::CutPoint => "剪辑点",
            Self::LoopStart => "循环起点",
            Self::LoopEnd => "循环终点",
            Self::PunchIn => "插录起点",
            Self::PunchOut => "插录终点",
            Self::Note => "备注",
            Self::AdrLine => "对白补录",
        }
    }

    pub fn code_token(self) -> &'static str {
        match self {
            Self::Cue => "CUE",
            Self::Chapter => "CHAPTER",
            Self::Section => "SECTION",
            Self::CutPoint => "CUT",
            Self::LoopStart => "LOOP_IN",
            Self::LoopEnd => "LOOP_OUT",
            Self::PunchIn => "PUNCH_IN",
            Self::PunchOut => "PUNCH_OUT",
            Self::Note => "NOTE",
            Self::AdrLine => "ADR",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum MarkerColorTag {
    #[default]
    Default,
    Red,
    Amber,
    Green,
    Blue,
    Purple,
    Cyan,
    Gray,
}

impl MarkerColorTag {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Default => "默认",
            Self::Red => "红色",
            Self::Amber => "琥珀色",
            Self::Green => "绿色",
            Self::Blue => "蓝色",
            Self::Purple => "紫色",
            Self::Cyan => "青色",
            Self::Gray => "灰色",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineMarker {
    pub id: u64,
    pub name: String,
    pub comment: String,
    pub kind: MarkerKind,
    pub color: MarkerColorTag,
    pub start_sample: u64,
    pub duration_samples: u64,
    pub reel_name: String,
    pub track_label: String,
    pub performer: String,
    pub isrc: String,
    pub locked: bool,
    pub tags: BTreeSet<String>,
}

impl TimelineMarker {
    pub fn end_sample(&self) -> Result<u64, ExportError> {
        self.start_sample
            .checked_add(self.duration_samples)
            .ok_or(ExportError::TimecodeOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueAudioFileFormat {
    Wave,
    Flac,
    Mp3,
    Aiff,
}

impl CueAudioFileFormat {
    pub fn keyword(self) -> &'static str {
        match self {
            Self::Wave => "WAVE",
            Self::Flac => "WAVE",
            Self::Mp3 => "MP3",
            Self::Aiff => "AIFF",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Wave => "WAV 无损音频",
            Self::Flac => "FLAC 无损音频（WAVE 容器标记）",
            Self::Mp3 => "MP3 压缩音频",
            Self::Aiff => "AIFF 无损音频",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EdlTrackChannel {
    Audio1,
    Audio2,
    Audio3,
    Audio4,
    Audio12,
    Video,
}

impl EdlTrackChannel {
    pub fn cmx_token(self) -> &'static str {
        match self {
            Self::Audio1 => "A1",
            Self::Audio2 => "A2",
            Self::Audio3 => "A3",
            Self::Audio4 => "A4",
            Self::Audio12 => "AA",
            Self::Video => "V",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Audio1 => "音频轨 1",
            Self::Audio2 => "音频轨 2",
            Self::Audio3 => "音频轨 3",
            Self::Audio4 => "音频轨 4",
            Self::Audio12 => "立体声音频轨 1-2",
            Self::Video => "视频轨",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    CueSheet,
    Cmx3600Edl,
    Both,
}

impl ExportFormat {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CueSheet => "Cue Sheet 曲目表",
            Self::Cmx3600Edl => "CMX3600 EDL 编辑决策表",
            Self::Both => "Cue Sheet 与 CMX3600 EDL 双格式",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MarkerExportFilter {
    pub include_kinds: BTreeSet<MarkerKind>,
    pub exclude_tags: BTreeSet<String>,
    pub only_locked: bool,
    pub window_start_sample: Option<u64>,
    pub window_end_sample: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueSheetConfig {
    pub album_title: String,
    pub album_performer: String,
    pub audio_file_name: String,
    pub audio_file_format: CueAudioFileFormat,
    pub catalog_number: Option<String>,
    pub sample_rate: u32,
    pub max_tracks: usize,
    pub enforce_min_track_duration_frames: bool,
    pub include_rem_comments: bool,
    pub line_ending_crlf: bool,
}

impl Default for CueSheetConfig {
    fn default() -> Self {
        Self {
            album_title: "未命名工程".to_string(),
            album_performer: "未知创作者".to_string(),
            audio_file_name: "master.wav".to_string(),
            audio_file_format: CueAudioFileFormat::Wave,
            catalog_number: None,
            sample_rate: 48_000,
            max_tracks: DEFAULT_CUE_MAX_TRACKS,
            enforce_min_track_duration_frames: false,
            include_rem_comments: true,
            line_ending_crlf: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdlConfig {
    pub title: String,
    pub frame_rate: TimecodeFrameRate,
    pub sample_rate: u32,
    pub start_timecode_frames: u64,
    pub default_reel: String,
    pub track_channel: EdlTrackChannel,
    pub include_comment_lines: bool,
    pub include_clip_name_line: bool,
    pub max_event_number: u32,
    pub line_ending_crlf: bool,
}

impl Default for EdlConfig {
    fn default() -> Self {
        Self {
            title: "未命名时间轴".to_string(),
            frame_rate: TimecodeFrameRate::Fps25,
            sample_rate: 48_000,
            start_timecode_frames: 90_000,
            default_reel: "AX".to_string(),
            track_channel: EdlTrackChannel::Audio12,
            include_comment_lines: true,
            include_clip_name_line: true,
            max_event_number: DEFAULT_CMX3600_EVENT_CAP,
            line_ending_crlf: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportManifest {
    pub format: ExportFormat,
    pub exported_count: usize,
    pub skipped_count: usize,
    pub skipped_reasons: BTreeMap<String, usize>,
    pub warning_messages: Vec<String>,
    pub byte_len: usize,
    pub line_count: usize,
    pub checksum_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportArtifact {
    pub format: ExportFormat,
    pub content: String,
    pub manifest: ExportManifest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportBundle {
    pub cue_sheet: ExportArtifact,
    pub cmx3600_edl: ExportArtifact,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportError {
    InvalidSampleRate,
    EmptyTitle,
    EmptyAudioFileName,
    InvalidWindowRange,
    NoEligibleMarkers,
    DuplicateMarkerId(u64),
    EmptyMarkerName(u64),
    InvalidCatalogNumber,
    InvalidIsrc(u64),
    TooManyCueTracks { actual: usize, limit: usize },
    TrackTooShort { marker_id: u64, frames: u64 },
    TooManyEdlEvents { actual: usize, limit: u32 },
    InvalidEdlEventCap(u32),
    InvalidReelName(u64),
    TimecodeOverflow,
    TimecodeHourLimitExceeded,
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => write!(f, "采样率必须大于零"),
            Self::EmptyTitle => write!(f, "导出标题不能为空"),
            Self::EmptyAudioFileName => write!(f, "Cue Sheet 音频文件名不能为空"),
            Self::InvalidWindowRange => write!(f, "导出时间窗口起止范围无效"),
            Self::NoEligibleMarkers => write!(f, "筛选后没有可导出的时间轴标记点"),
            Self::DuplicateMarkerId(id) => write!(f, "存在重复的标记点编号：{id}"),
            Self::EmptyMarkerName(id) => write!(f, "标记点名称不能为空（编号：{id}）"),
            Self::InvalidCatalogNumber => write!(f, "目录编号必须为 13 位数字"),
            Self::InvalidIsrc(id) => write!(f, "ISRC 编码格式无效（标记点编号：{id}）"),
            Self::TooManyCueTracks { actual, limit } => {
                write!(
                    f,
                    "Cue Sheet 曲目数量超出上限（当前 {actual}，上限 {limit}）"
                )
            }
            Self::TrackTooShort { marker_id, frames } => {
                write!(
                    f,
                    "曲目时长不足最小 CD 帧限制（标记点编号：{marker_id}，当前 {frames} 帧）"
                )
            }
            Self::TooManyEdlEvents { actual, limit } => {
                write!(f, "EDL 事件数量超出上限（当前 {actual}，上限 {limit}）")
            }
            Self::InvalidEdlEventCap(cap) => {
                write!(
                    f,
                    "EDL 最大事件编号超出允许范围（当前 {cap}，允许 1 至 {MAX_CMX3600_EVENT_CAP}）"
                )
            }
            Self::InvalidReelName(id) => write!(f, "EDL 卷标名称无效（标记点编号：{id}）"),
            Self::TimecodeOverflow => write!(f, "时间码计算发生溢出"),
            Self::TimecodeHourLimitExceeded => write!(f, "时间码小时数超出 99 小时上限"),
        }
    }
}

impl std::error::Error for ExportError {}

pub fn compute_fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

pub fn sample_to_cd_frames(sample_pos: u64, sample_rate: u32) -> Result<u64, ExportError> {
    if sample_rate == 0 {
        return Err(ExportError::InvalidSampleRate);
    }
    let numerator = u128::from(sample_pos)
        .checked_mul(u128::from(CD_FRAMES_PER_SECOND))
        .ok_or(ExportError::TimecodeOverflow)?;
    let frames_u128 = numerator / u128::from(sample_rate);
    u64::try_from(frames_u128).map_err(|_| ExportError::TimecodeOverflow)
}

pub fn format_cue_index_time(cd_frames: u64) -> Result<String, ExportError> {
    let frames = cd_frames % CD_FRAMES_PER_SECOND;
    let total_seconds = cd_frames / CD_FRAMES_PER_SECOND;
    let seconds = total_seconds % 60;
    let minutes = total_seconds / 60;
    if minutes > 99 {
        return Err(ExportError::TimecodeHourLimitExceeded);
    }
    Ok(format!("{minutes:02}:{seconds:02}:{frames:02}"))
}

fn sanitize_cue_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push('\''),
            '\r' | '\n' | '\t' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.trim().to_string()
}

fn sanitize_edl_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\r' | '\n' | '\t' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.trim().to_string()
}

fn sanitize_reel_name(raw: &str, fallback: &str) -> String {
    let source = if raw.trim().is_empty() { fallback } else { raw };
    let mut cleaned = String::with_capacity(8);
    for ch in source.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            cleaned.push(ch.to_ascii_uppercase());
            if cleaned.len() == 8 {
                break;
            }
        }
    }
    if cleaned.is_empty() {
        "AX".to_string()
    } else {
        cleaned
    }
}

fn is_valid_catalog(catalog: &str) -> bool {
    catalog.len() == 13 && catalog.bytes().all(|b| b.is_ascii_digit())
}

fn is_valid_isrc(isrc: &str) -> bool {
    if isrc.len() != 12 {
        return false;
    }
    let bytes = isrc.as_bytes();
    bytes[0..2].iter().all(|b| b.is_ascii_uppercase())
        && bytes[2..5].iter().all(|b| b.is_ascii_alphanumeric())
        && bytes[5..12].iter().all(|b| b.is_ascii_digit())
}

fn increment_reason(map: &mut BTreeMap<String, usize>, reason: &str) {
    let entry = map.entry(reason.to_string()).or_insert(0);
    *entry = entry.saturating_add(1);
}

fn filter_and_sort_markers<'a>(
    markers: &'a [TimelineMarker],
    filter: &MarkerExportFilter,
) -> Result<(Vec<&'a TimelineMarker>, BTreeMap<String, usize>), ExportError> {
    if let (Some(start), Some(end)) = (filter.window_start_sample, filter.window_end_sample)
        && end < start
    {
        return Err(ExportError::InvalidWindowRange);
    }

    let mut seen_ids = BTreeSet::new();
    let mut selected = Vec::new();
    let mut skipped_reasons = BTreeMap::new();

    for marker in markers {
        if !seen_ids.insert(marker.id) {
            return Err(ExportError::DuplicateMarkerId(marker.id));
        }
        if marker.name.trim().is_empty() {
            return Err(ExportError::EmptyMarkerName(marker.id));
        }
        if !filter.include_kinds.is_empty() && !filter.include_kinds.contains(&marker.kind) {
            increment_reason(&mut skipped_reasons, "标记点类型不在导出范围");
            continue;
        }
        if filter.only_locked && !marker.locked {
            increment_reason(&mut skipped_reasons, "未锁定标记点被过滤");
            continue;
        }
        if marker
            .tags
            .iter()
            .any(|tag| filter.exclude_tags.contains(tag))
        {
            increment_reason(&mut skipped_reasons, "命中排除标签");
            continue;
        }
        if let Some(win_start) = filter.window_start_sample
            && marker.start_sample < win_start
        {
            increment_reason(&mut skipped_reasons, "早于导出时间窗口起点");
            continue;
        }
        if let Some(win_end) = filter.window_end_sample
            && marker.start_sample > win_end
        {
            increment_reason(&mut skipped_reasons, "晚于导出时间窗口终点");
            continue;
        }
        selected.push(marker);
    }

    if selected.is_empty() {
        return Err(ExportError::NoEligibleMarkers);
    }

    selected.sort_by_key(|m| (m.start_sample, m.duration_samples, m.id));
    Ok((selected, skipped_reasons))
}

fn join_lines(lines: &[String], crlf: bool) -> String {
    let sep = if crlf { "\r\n" } else { "\n" };
    let mut out = lines.join(sep);
    out.push_str(sep);
    out
}

pub fn export_cue_sheet(
    markers: &[TimelineMarker],
    filter: &MarkerExportFilter,
    config: &CueSheetConfig,
) -> Result<ExportArtifact, ExportError> {
    if config.sample_rate == 0 {
        return Err(ExportError::InvalidSampleRate);
    }
    if config.album_title.trim().is_empty() {
        return Err(ExportError::EmptyTitle);
    }
    if config.audio_file_name.trim().is_empty() {
        return Err(ExportError::EmptyAudioFileName);
    }
    if let Some(ref catalog) = config.catalog_number
        && !is_valid_catalog(catalog)
    {
        return Err(ExportError::InvalidCatalogNumber);
    }

    let (selected, skipped_reasons) = filter_and_sort_markers(markers, filter)?;
    let max_tracks = config.max_tracks.min(DEFAULT_CUE_MAX_TRACKS).max(1);
    if selected.len() > max_tracks {
        return Err(ExportError::TooManyCueTracks {
            actual: selected.len(),
            limit: max_tracks,
        });
    }

    let mut lines = Vec::new();
    let mut warnings = Vec::new();

    if let Some(ref catalog) = config.catalog_number {
        lines.push(format!("CATALOG {catalog}"));
    }
    if config.include_rem_comments {
        lines.push("REM COMMENT \"由 Unbound-DAW 时间轴标记点导出规范生成\"".to_string());
    }
    lines.push(format!(
        "PERFORMER \"{}\"",
        sanitize_cue_text(&config.album_performer)
    ));
    lines.push(format!(
        "TITLE \"{}\"",
        sanitize_cue_text(&config.album_title)
    ));
    lines.push(format!(
        "FILE \"{}\" {}",
        sanitize_cue_text(&config.audio_file_name),
        config.audio_file_format.keyword()
    ));

    for (idx, marker) in selected.iter().enumerate() {
        let track_num = idx + 1;
        let start_frames = sample_to_cd_frames(marker.start_sample, config.sample_rate)?;
        let index_time = format_cue_index_time(start_frames)?;

        if config.enforce_min_track_duration_frames && idx + 1 < selected.len() {
            let next_frames =
                sample_to_cd_frames(selected[idx + 1].start_sample, config.sample_rate)?;
            let span = next_frames.saturating_sub(start_frames);
            if span < MIN_CD_TRACK_FRAMES {
                return Err(ExportError::TrackTooShort {
                    marker_id: marker.id,
                    frames: span,
                });
            }
        }

        if idx > 0 {
            let prev_frames =
                sample_to_cd_frames(selected[idx - 1].start_sample, config.sample_rate)?;
            if start_frames == prev_frames {
                warnings.push(format!(
                    "标记点 {} 与前一标记点在 CD 帧粒度重叠（{}）",
                    marker.id, index_time
                ));
            }
        }

        lines.push(format!("  TRACK {track_num:02} AUDIO"));
        lines.push(format!("    TITLE \"{}\"", sanitize_cue_text(&marker.name)));
        let performer = if marker.performer.trim().is_empty() {
            &config.album_performer
        } else {
            &marker.performer
        };
        lines.push(format!(
            "    PERFORMER \"{}\"",
            sanitize_cue_text(performer)
        ));
        if !marker.isrc.trim().is_empty() {
            let upper = marker.isrc.trim().to_ascii_uppercase();
            if !is_valid_isrc(&upper) {
                return Err(ExportError::InvalidIsrc(marker.id));
            }
            lines.push(format!("    ISRC {upper}"));
        }
        if config.include_rem_comments {
            lines.push(format!("    REM MARKER_KIND {}", marker.kind.code_token()));
            if !marker.comment.trim().is_empty() {
                lines.push(format!(
                    "    REM NOTE \"{}\"",
                    sanitize_cue_text(&marker.comment)
                ));
            }
        }
        lines.push(format!("    INDEX 01 {index_time}"));
    }

    let content = join_lines(&lines, config.line_ending_crlf);
    let skipped_count = skipped_reasons.values().sum();
    let checksum_fnv1a64 = compute_fnv1a64(content.as_bytes());
    let manifest = ExportManifest {
        format: ExportFormat::CueSheet,
        exported_count: selected.len(),
        skipped_count,
        skipped_reasons,
        warning_messages: warnings,
        byte_len: content.len(),
        line_count: lines.len(),
        checksum_fnv1a64,
    };

    Ok(ExportArtifact {
        format: ExportFormat::CueSheet,
        content,
        manifest,
    })
}

pub fn export_cmx3600_edl(
    markers: &[TimelineMarker],
    filter: &MarkerExportFilter,
    config: &EdlConfig,
) -> Result<ExportArtifact, ExportError> {
    if config.sample_rate == 0 {
        return Err(ExportError::InvalidSampleRate);
    }
    if config.title.trim().is_empty() {
        return Err(ExportError::EmptyTitle);
    }
    if config.max_event_number == 0 || config.max_event_number > MAX_CMX3600_EVENT_CAP {
        return Err(ExportError::InvalidEdlEventCap(config.max_event_number));
    }

    let (selected, skipped_reasons) = filter_and_sort_markers(markers, filter)?;
    let max_events_usize = match usize::try_from(config.max_event_number) {
        Ok(v) => v,
        Err(_) => usize::MAX,
    };
    if selected.len() > max_events_usize {
        return Err(ExportError::TooManyEdlEvents {
            actual: selected.len(),
            limit: config.max_event_number,
        });
    }

    let mut lines = Vec::new();
    let mut warnings = Vec::new();
    let fallback_reel = sanitize_reel_name(&config.default_reel, "AX");

    lines.push(format!("TITLE: {}", sanitize_edl_text(&config.title)));
    lines.push(config.frame_rate.fcm_header().to_string());
    lines.push(String::new());

    for (idx, marker) in selected.iter().enumerate() {
        let event_num = idx + 1;
        let reel = sanitize_reel_name(&marker.reel_name, &fallback_reel);
        if reel.is_empty() {
            return Err(ExportError::InvalidReelName(marker.id));
        }

        let end_sample = marker.end_sample()?;
        let effective_end = if marker.duration_samples == 0 {
            let one_frame_samples = u64::from(config.sample_rate) / config.frame_rate.nominal_fps();
            marker
                .start_sample
                .checked_add(one_frame_samples.max(1))
                .ok_or(ExportError::TimecodeOverflow)?
        } else {
            end_sample
        };

        let src_in = Timecode::from_sample(
            marker.start_sample,
            config.sample_rate,
            config.frame_rate,
            0,
        )?;
        let src_out =
            Timecode::from_sample(effective_end, config.sample_rate, config.frame_rate, 0)?;
        let rec_in = Timecode::from_sample(
            marker.start_sample,
            config.sample_rate,
            config.frame_rate,
            config.start_timecode_frames,
        )?;
        let rec_out = Timecode::from_sample(
            effective_end,
            config.sample_rate,
            config.frame_rate,
            config.start_timecode_frames,
        )?;

        if src_in == src_out {
            warnings.push(format!(
                "标记点 {} 时长不足一帧，已按单帧区间导出",
                marker.id
            ));
        }

        let channel_token = if marker.track_label.trim().is_empty() {
            config.track_channel.cmx_token().to_string()
        } else {
            sanitize_edl_text(&marker.track_label).to_ascii_uppercase()
        };

        lines.push(format!(
            "{event_num:03}  {reel:<8} {channel_token:<4} C        {} {} {} {}",
            src_in.format_cmx3600(),
            src_out.format_cmx3600(),
            rec_in.format_cmx3600(),
            rec_out.format_cmx3600()
        ));

        if config.include_clip_name_line {
            lines.push(format!(
                "* FROM CLIP NAME: {}",
                sanitize_edl_text(&marker.name)
            ));
        }
        if config.include_comment_lines {
            let note = sanitize_edl_text(&marker.comment);
            if !note.is_empty() {
                lines.push(format!("* COMMENT: [{}] {}", marker.kind.label_zh(), note));
            } else {
                lines.push(format!(
                    "* COMMENT: [{}] {}",
                    marker.kind.label_zh(),
                    marker.color.label_zh()
                ));
            }
        }
    }

    let content = join_lines(&lines, config.line_ending_crlf);
    let skipped_count = skipped_reasons.values().sum();
    let checksum_fnv1a64 = compute_fnv1a64(content.as_bytes());
    let manifest = ExportManifest {
        format: ExportFormat::Cmx3600Edl,
        exported_count: selected.len(),
        skipped_count,
        skipped_reasons,
        warning_messages: warnings,
        byte_len: content.len(),
        line_count: lines.len(),
        checksum_fnv1a64,
    };

    Ok(ExportArtifact {
        format: ExportFormat::Cmx3600Edl,
        content,
        manifest,
    })
}

pub fn export_bundle(
    markers: &[TimelineMarker],
    filter: &MarkerExportFilter,
    cue_config: &CueSheetConfig,
    edl_config: &EdlConfig,
) -> Result<ExportBundle, ExportError> {
    let cue_sheet = export_cue_sheet(markers, filter, cue_config)?;
    let cmx3600_edl = export_cmx3600_edl(markers, filter, edl_config)?;
    Ok(ExportBundle {
        cue_sheet,
        cmx3600_edl,
    })
}

pub fn count_cue_tracks(cue_text: &str) -> usize {
    cue_text
        .lines()
        .filter(|line| {
            line.trim_start().starts_with("TRACK ") && line.trim_end().ends_with(" AUDIO")
        })
        .count()
}

pub fn count_edl_events(edl_text: &str) -> usize {
    edl_text
        .lines()
        .filter(|line| {
            let mut parts = line.split_whitespace();
            match (parts.next(), parts.next(), parts.next(), parts.next()) {
                (Some(num), Some(_reel), Some(_chan), Some("C")) => {
                    !num.is_empty() && num.bytes().all(|b| b.is_ascii_digit())
                }
                _ => false,
            }
        })
        .count()
}

pub fn artifacts_checksum_match(left: &ExportArtifact, right: &ExportArtifact) -> bool {
    left.manifest.checksum_fnv1a64 == right.manifest.checksum_fnv1a64
        && left.content == right.content
}

#[cfg(test)]
mod tests;
