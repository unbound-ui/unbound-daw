use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_XML_DEPTH: usize = 32;
const MIN_BPM_MILLI: u32 = 20_000;
const MAX_BPM_MILLI: u32 = 999_000;
const MAX_CHANNEL_COUNT: u16 = 128;
const MIN_VOLUME_DB_MILLI: i32 = -120_000;
const MAX_VOLUME_DB_MILLI: i32 = 12_000;
const MIN_PAN_MILLI: i32 = -1_000;
const MAX_PAN_MILLI: i32 = 1_000;
const SUPPORTED_SAMPLE_RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];
const SUPPORTED_BIT_DEPTHS: [u16; 3] = [16, 24, 32];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum XmlNodeKind {
    TrackList2,
    List,
    Obj,
    Member,
    Int,
    Float,
    StringValue,
    Bin,
}

impl XmlNodeKind {
    pub fn tag_name(self) -> &'static str {
        match self {
            Self::TrackList2 => "tracklist2",
            Self::List => "list",
            Self::Obj => "obj",
            Self::Member => "member",
            Self::Int => "int",
            Self::Float => "float",
            Self::StringValue => "string",
            Self::Bin => "bin",
        }
    }

    pub fn is_container(self) -> bool {
        matches!(
            self,
            Self::TrackList2 | Self::List | Self::Obj | Self::Member
        )
    }

    pub fn from_tag_name(tag: &str) -> Option<Self> {
        match tag {
            "tracklist2" => Some(Self::TrackList2),
            "list" => Some(Self::List),
            "obj" => Some(Self::Obj),
            "member" => Some(Self::Member),
            "int" => Some(Self::Int),
            "float" => Some(Self::Float),
            "string" => Some(Self::StringValue),
            "bin" => Some(Self::Bin),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlNode {
    pub kind: XmlNodeKind,
    pub name: String,
    pub class_name: Option<String>,
    pub attributes: BTreeMap<String, String>,
    pub value: Option<String>,
    pub children: Vec<XmlNode>,
}

impl XmlNode {
    pub fn new(kind: XmlNodeKind, name: impl Into<String>) -> Self {
        Self {
            kind,
            name: name.into(),
            class_name: None,
            attributes: BTreeMap::new(),
            value: None,
            children: Vec::new(),
        }
    }

    pub fn with_class(mut self, class_name: impl Into<String>) -> Self {
        self.class_name = Some(class_name.into());
        self
    }

    pub fn with_attr(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.attributes.insert(key.into(), value.into());
        self
    }

    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn with_child(mut self, child: XmlNode) -> Self {
        self.children.push(child);
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimeBaseKind {
    Musical,
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FrameRateSpec {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997NonDrop,
    Fps2997Drop,
    Fps30,
    Fps48,
    Fps50,
    Fps5994,
    Fps60,
}

impl FrameRateSpec {
    pub fn rational(self) -> (u64, u64) {
        match self {
            Self::Fps23976 => (24_000, 1_001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997NonDrop | Self::Fps2997Drop => (30_000, 1_001),
            Self::Fps30 => (30, 1),
            Self::Fps48 => (48, 1),
            Self::Fps50 => (50, 1),
            Self::Fps5994 => (60_000, 1_001),
            Self::Fps60 => (60, 1),
        }
    }

    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997NonDrop | Self::Fps2997Drop | Self::Fps30 => 30,
            Self::Fps48 => 48,
            Self::Fps50 => 50,
            Self::Fps5994 | Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timecode {
    pub hours: u32,
    pub minutes: u32,
    pub seconds: u32,
    pub frames: u32,
    pub drop_frame: bool,
}

impl fmt::Display for Timecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sep = if self.drop_frame { ';' } else { ':' };
        write!(
            f,
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoSegment {
    pub start_tick: u64,
    pub bpm_milli: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoMap {
    segments: Vec<TempoSegment>,
}

impl TempoMap {
    pub fn constant(bpm_milli: u32) -> Result<Self, SpecError> {
        Self::new(vec![TempoSegment {
            start_tick: 0,
            bpm_milli,
        }])
    }

    pub fn new(segments: Vec<TempoSegment>) -> Result<Self, SpecError> {
        if segments.is_empty() {
            return Err(SpecError::new(
                ErrorCode::InvalidTempoMap,
                "速度映射不能为空",
            ));
        }
        if segments[0].start_tick != 0 {
            return Err(SpecError::new(
                ErrorCode::InvalidTempoMap,
                "速度映射首个分段起始 Tick 必须为 0",
            ));
        }
        let mut prev_tick: Option<u64> = None;
        for seg in &segments {
            if seg.bpm_milli < MIN_BPM_MILLI || seg.bpm_milli > MAX_BPM_MILLI {
                return Err(SpecError::new(
                    ErrorCode::InvalidTempoMap,
                    format!(
                        "速度值超出允许范围: {} 毫 BPM (允许 {}-{})",
                        seg.bpm_milli, MIN_BPM_MILLI, MAX_BPM_MILLI
                    ),
                ));
            }
            if let Some(prev) = prev_tick
                && seg.start_tick <= prev
            {
                return Err(SpecError::new(
                    ErrorCode::InvalidTempoMap,
                    format!(
                        "速度分段起始 Tick 必须严格递增: {} 不大于 {}",
                        seg.start_tick, prev
                    ),
                ));
            }
            prev_tick = Some(seg.start_tick);
        }
        Ok(Self { segments })
    }

    pub fn segments(&self) -> &[TempoSegment] {
        &self.segments
    }

    pub fn bpm_milli_at_tick(&self, tick: u64) -> u32 {
        let mut current = self.segments[0].bpm_milli;
        for seg in &self.segments {
            if seg.start_tick <= tick {
                current = seg.bpm_milli;
            } else {
                break;
            }
        }
        current
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackKind {
    Audio,
    Midi,
    Instrument,
    Group,
    FxChannel,
    Folder,
    Marker,
    Tempo,
    Signature,
    Video,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EventKind {
    AudioClip,
    MidiPart,
    Marker,
    AutomationPoint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackEventSpec {
    pub event_id: String,
    pub name: String,
    pub kind: EventKind,
    pub time_base: TimeBaseKind,
    pub start_pos: u64,
    pub length: u64,
    pub offset: u64,
    pub media_ref_id: Option<String>,
    pub gain_db_milli: i32,
    pub fade_in_samples: u64,
    pub fade_out_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackSpec {
    pub track_id: String,
    pub name: String,
    pub kind: TrackKind,
    pub time_base: TimeBaseKind,
    pub channel_count: u16,
    pub volume_db_milli: i32,
    pub pan_milli: i32,
    pub muted: bool,
    pub solo: bool,
    pub events: Vec<TrackEventSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaFileRef {
    pub media_id: String,
    pub file_name: String,
    pub relative_path: String,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub bit_depth: u16,
    pub duration_samples: u64,
    pub checksum_sha256: Option<String>,
    pub outside_project_dir: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveSpec {
    pub version_major: u16,
    pub version_minor: u16,
    pub sample_rate_hz: u32,
    pub ppq_resolution: u32,
    pub frame_rate: FrameRateSpec,
    pub default_time_base: TimeBaseKind,
    pub tempo_map: TempoMap,
    pub root_node: XmlNode,
    pub tracks: Vec<TrackSpec>,
    pub media_pool: BTreeMap<String, MediaFileRef>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ErrorCode {
    InvalidRootNode,
    XmlDepthExceeded,
    InvalidNodeName,
    InvalidContainerContent,
    InvalidSampleRate,
    InvalidPpqResolution,
    InvalidTempoMap,
    InvalidTimecode,
    ArithmeticOverflow,
    DuplicateTrackId,
    DuplicateEventId,
    InvalidTrackConfig,
    InvalidEventConfig,
    InvalidMediaPath,
    InvalidMediaSpec,
    MissingMediaReference,
    MediaRangeExceeded,
    SampleRateMismatch,
    ChannelCountMismatch,
    InvalidXmlEscape,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecError {
    pub code: ErrorCode,
    pub message: String,
}

impl SpecError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{:?}] {}", self.code, self.message)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WarningCode {
    OrphanMediaEntry,
    EventOverlapDetected,
    ExternalMediaReference,
    TimeBaseDiffersFromArchive,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecWarning {
    pub code: WarningCode,
    pub message: String,
}

impl SpecWarning {
    pub fn new(code: WarningCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveValidationReport {
    pub is_valid: bool,
    pub xml_node_count: usize,
    pub track_count: usize,
    pub event_count: usize,
    pub media_count: usize,
    pub track_counts_by_kind: BTreeMap<TrackKind, usize>,
    pub referenced_media_ids: BTreeSet<String>,
    pub orphan_media_ids: BTreeSet<String>,
    pub errors: Vec<SpecError>,
    pub warnings: Vec<SpecWarning>,
}

pub fn is_supported_sample_rate(sample_rate_hz: u32) -> bool {
    SUPPORTED_SAMPLE_RATES.contains(&sample_rate_hz)
}

pub fn is_supported_bit_depth(bit_depth: u16) -> bool {
    SUPPORTED_BIT_DEPTHS.contains(&bit_depth)
}

pub fn validate_xml_tree(root: &XmlNode) -> Result<usize, SpecError> {
    if root.kind != XmlNodeKind::TrackList2 {
        return Err(SpecError::new(
            ErrorCode::InvalidRootNode,
            format!("根节点必须为 tracklist2，实际为 {}", root.kind.tag_name()),
        ));
    }
    let mut count = 0usize;
    validate_xml_node_recursive(root, 1, &mut count)?;
    Ok(count)
}

fn validate_xml_node_recursive(
    node: &XmlNode,
    depth: usize,
    count: &mut usize,
) -> Result<(), SpecError> {
    if depth > MAX_XML_DEPTH {
        return Err(SpecError::new(
            ErrorCode::XmlDepthExceeded,
            format!("XML 节点嵌套深度超过上限 {}", MAX_XML_DEPTH),
        ));
    }
    if node.name.trim().is_empty() {
        return Err(SpecError::new(
            ErrorCode::InvalidNodeName,
            format!("节点 {} 名称不能为空", node.kind.tag_name()),
        ));
    }
    for key in node.attributes.keys() {
        if key.trim().is_empty() {
            return Err(SpecError::new(
                ErrorCode::InvalidNodeName,
                format!("节点 {} 存在空属性键名", node.name),
            ));
        }
    }
    if !node.kind.is_container() && !node.children.is_empty() {
        return Err(SpecError::new(
            ErrorCode::InvalidContainerContent,
            format!(
                "叶子节点 {} ({}) 不允许包含子节点",
                node.name,
                node.kind.tag_name()
            ),
        ));
    }
    *count += 1;
    for child in &node.children {
        validate_xml_node_recursive(child, depth + 1, count)?;
    }
    Ok(())
}

pub fn ticks_to_samples(
    ticks: u64,
    ppq_resolution: u32,
    sample_rate_hz: u32,
    tempo_map: &TempoMap,
) -> Result<u64, SpecError> {
    if ppq_resolution == 0 {
        return Err(SpecError::new(
            ErrorCode::InvalidPpqResolution,
            "PPQ 分辨率必须大于 0",
        ));
    }
    if !is_supported_sample_rate(sample_rate_hz) {
        return Err(SpecError::new(
            ErrorCode::InvalidSampleRate,
            format!("不支持的采样率: {} Hz", sample_rate_hz),
        ));
    }
    let segments = tempo_map.segments();
    let mut total_num: u128 = 0;
    let mut prev_bpm: u128 = u128::from(segments[0].bpm_milli);
    let mut seg_idx = 0usize;
    let mut cursor = 0u64;
    let ppq = u128::from(ppq_resolution);
    let sr = u128::from(sample_rate_hz);

    while cursor < ticks {
        while seg_idx < segments.len() && segments[seg_idx].start_tick <= cursor {
            prev_bpm = u128::from(segments[seg_idx].bpm_milli);
            seg_idx += 1;
        }
        let next_boundary = if seg_idx < segments.len() {
            segments[seg_idx].start_tick.min(ticks)
        } else {
            ticks
        };
        let delta_ticks = u128::from(next_boundary - cursor);
        let denom = ppq
            .checked_mul(prev_bpm)
            .ok_or_else(|| SpecError::new(ErrorCode::ArithmeticOverflow, "时间基计算分母溢出"))?;
        let numer = delta_ticks
            .checked_mul(sr)
            .and_then(|v| v.checked_mul(60_000))
            .ok_or_else(|| SpecError::new(ErrorCode::ArithmeticOverflow, "时间基计算分子溢出"))?;
        let seg_samples = numer / denom;
        let rem = numer % denom;
        total_num = total_num
            .checked_add(seg_samples)
            .ok_or_else(|| SpecError::new(ErrorCode::ArithmeticOverflow, "采样点累加溢出"))?;
        if rem.saturating_mul(2) >= denom {
            total_num = total_num
                .checked_add(1)
                .ok_or_else(|| SpecError::new(ErrorCode::ArithmeticOverflow, "采样点进位溢出"))?;
        }
        cursor = next_boundary;
    }

    u64::try_from(total_num)
        .map_err(|_| SpecError::new(ErrorCode::ArithmeticOverflow, "采样点结果超出 u64 范围"))
}

pub fn samples_to_ticks(
    samples: u64,
    ppq_resolution: u32,
    sample_rate_hz: u32,
    tempo_map: &TempoMap,
) -> Result<u64, SpecError> {
    if ppq_resolution == 0 {
        return Err(SpecError::new(
            ErrorCode::InvalidPpqResolution,
            "PPQ 分辨率必须大于 0",
        ));
    }
    if !is_supported_sample_rate(sample_rate_hz) {
        return Err(SpecError::new(
            ErrorCode::InvalidSampleRate,
            format!("不支持的采样率: {} Hz", sample_rate_hz),
        ));
    }
    let segments = tempo_map.segments();
    let mut remaining_samples = u128::from(samples);
    let mut total_ticks: u128 = 0;
    let ppq = u128::from(ppq_resolution);
    let sr = u128::from(sample_rate_hz);
    let scale = sr
        .checked_mul(60_000)
        .ok_or_else(|| SpecError::new(ErrorCode::ArithmeticOverflow, "采样率缩放溢出"))?;

    for idx in 0..segments.len() {
        if remaining_samples == 0 {
            break;
        }
        let seg = segments[idx];
        let bpm = u128::from(seg.bpm_milli);
        let rate_num = ppq
            .checked_mul(bpm)
            .ok_or_else(|| SpecError::new(ErrorCode::ArithmeticOverflow, "速度比率溢出"))?;
        if idx + 1 < segments.len() {
            let seg_ticks = u128::from(segments[idx + 1].start_tick - seg.start_tick);
            let seg_samples = seg_ticks
                .checked_mul(scale)
                .map(|v| (v + rate_num / 2) / rate_num)
                .ok_or_else(|| SpecError::new(ErrorCode::ArithmeticOverflow, "分段采样计算溢出"))?;
            if remaining_samples >= seg_samples {
                total_ticks = total_ticks.checked_add(seg_ticks).ok_or_else(|| {
                    SpecError::new(ErrorCode::ArithmeticOverflow, "Tick 累加溢出")
                })?;
                remaining_samples -= seg_samples;
            } else {
                let partial_ticks = remaining_samples
                    .checked_mul(rate_num)
                    .map(|v| (v + scale / 2) / scale)
                    .ok_or_else(|| {
                        SpecError::new(ErrorCode::ArithmeticOverflow, "部分 Tick 计算溢出")
                    })?;
                total_ticks = total_ticks.checked_add(partial_ticks).ok_or_else(|| {
                    SpecError::new(ErrorCode::ArithmeticOverflow, "Tick 累加溢出")
                })?;
                remaining_samples = 0;
            }
        } else {
            let final_ticks = remaining_samples
                .checked_mul(rate_num)
                .map(|v| (v + scale / 2) / scale)
                .ok_or_else(|| {
                    SpecError::new(ErrorCode::ArithmeticOverflow, "末段 Tick 计算溢出")
                })?;
            total_ticks = total_ticks
                .checked_add(final_ticks)
                .ok_or_else(|| SpecError::new(ErrorCode::ArithmeticOverflow, "Tick 累加溢出"))?;
            remaining_samples = 0;
        }
    }

    u64::try_from(total_ticks)
        .map_err(|_| SpecError::new(ErrorCode::ArithmeticOverflow, "Tick 结果超出 u64 范围"))
}

pub fn samples_to_timecode(
    samples: u64,
    sample_rate_hz: u32,
    frame_rate: FrameRateSpec,
) -> Result<Timecode, SpecError> {
    if !is_supported_sample_rate(sample_rate_hz) {
        return Err(SpecError::new(
            ErrorCode::InvalidSampleRate,
            format!("不支持的采样率: {} Hz", sample_rate_hz),
        ));
    }
    let (fps_num, fps_den) = frame_rate.rational();
    let total_frames_128 = u128::from(samples)
        .checked_mul(u128::from(fps_num))
        .ok_or_else(|| SpecError::new(ErrorCode::ArithmeticOverflow, "帧数计算溢出"))?
        / (u128::from(sample_rate_hz) * u128::from(fps_den));
    let mut frame_index = u64::try_from(total_frames_128)
        .map_err(|_| SpecError::new(ErrorCode::ArithmeticOverflow, "帧编号超出 u64 范围"))?;
    let nominal = u64::from(frame_rate.nominal_fps());

    if frame_rate.is_drop_frame() {
        let drop_frames = 2u64;
        let frames_per_min = 30 * 60 - drop_frames;
        let frames_per_10_min = frames_per_min * 10 + drop_frames;
        let d = frame_index / frames_per_10_min;
        let m = frame_index % frames_per_10_min;
        let adjustment = if m < drop_frames {
            drop_frames * 9 * d
        } else {
            drop_frames * 9 * d + drop_frames * ((m - drop_frames) / frames_per_min)
        };
        frame_index = frame_index
            .checked_add(adjustment)
            .ok_or_else(|| SpecError::new(ErrorCode::ArithmeticOverflow, "丢帧补偿溢出"))?;
    }

    let frames = (frame_index % nominal) as u32;
    let total_secs = frame_index / nominal;
    let seconds = (total_secs % 60) as u32;
    let total_mins = total_secs / 60;
    let minutes = (total_mins % 60) as u32;
    let hours = u32::try_from(total_mins / 60)
        .map_err(|_| SpecError::new(ErrorCode::InvalidTimecode, "小时数超出有效范围"))?;

    Ok(Timecode {
        hours,
        minutes,
        seconds,
        frames,
        drop_frame: frame_rate.is_drop_frame(),
    })
}

pub fn timecode_to_samples(
    tc: Timecode,
    sample_rate_hz: u32,
    frame_rate: FrameRateSpec,
) -> Result<u64, SpecError> {
    if !is_supported_sample_rate(sample_rate_hz) {
        return Err(SpecError::new(
            ErrorCode::InvalidSampleRate,
            format!("不支持的采样率: {} Hz", sample_rate_hz),
        ));
    }
    let nominal = frame_rate.nominal_fps();
    if tc.minutes >= 60 || tc.seconds >= 60 || tc.frames >= nominal {
        return Err(SpecError::new(
            ErrorCode::InvalidTimecode,
            format!("无效的时间码字段: {}", tc),
        ));
    }
    if frame_rate.is_drop_frame()
        && tc.seconds == 0
        && tc.frames < 2
        && !tc.minutes.is_multiple_of(10)
    {
        return Err(SpecError::new(
            ErrorCode::InvalidTimecode,
            format!("29.97 丢帧时间码不允许该帧号: {}", tc),
        ));
    }
    let total_mins = u64::from(tc.hours) * 60 + u64::from(tc.minutes);
    let mut frame_index = total_mins * 60 * u64::from(nominal)
        + u64::from(tc.seconds) * u64::from(nominal)
        + u64::from(tc.frames);
    if frame_rate.is_drop_frame() {
        let dropped = 2 * (total_mins - total_mins / 10);
        frame_index -= dropped;
    }
    let (fps_num, fps_den) = frame_rate.rational();
    let samples_128 = u128::from(frame_index)
        .checked_mul(u128::from(sample_rate_hz))
        .and_then(|v| v.checked_mul(u128::from(fps_den)))
        .ok_or_else(|| SpecError::new(ErrorCode::ArithmeticOverflow, "时间码转采样点溢出"))?
        / u128::from(fps_num);
    u64::try_from(samples_128)
        .map_err(|_| SpecError::new(ErrorCode::ArithmeticOverflow, "采样点结果超出 u64 范围"))
}

pub fn convert_event_time_base(
    event: &TrackEventSpec,
    target_base: TimeBaseKind,
    ppq_resolution: u32,
    sample_rate_hz: u32,
    tempo_map: &TempoMap,
) -> Result<TrackEventSpec, SpecError> {
    if event.time_base == target_base {
        return Ok(event.clone());
    }
    let end_pos = event
        .start_pos
        .checked_add(event.length)
        .ok_or_else(|| SpecError::new(ErrorCode::ArithmeticOverflow, "事件结束位置溢出"))?;
    let (new_start, new_end) = match (event.time_base, target_base) {
        (TimeBaseKind::Musical, TimeBaseKind::Linear) => (
            ticks_to_samples(event.start_pos, ppq_resolution, sample_rate_hz, tempo_map)?,
            ticks_to_samples(end_pos, ppq_resolution, sample_rate_hz, tempo_map)?,
        ),
        (TimeBaseKind::Linear, TimeBaseKind::Musical) => (
            samples_to_ticks(event.start_pos, ppq_resolution, sample_rate_hz, tempo_map)?,
            samples_to_ticks(end_pos, ppq_resolution, sample_rate_hz, tempo_map)?,
        ),
        _ => (event.start_pos, end_pos),
    };
    let mut converted = event.clone();
    converted.time_base = target_base;
    converted.start_pos = new_start;
    converted.length = new_end.saturating_sub(new_start);
    Ok(converted)
}

pub fn validate_media_path(file_name: &str, relative_path: &str) -> Result<(), SpecError> {
    if file_name.trim().is_empty() || relative_path.trim().is_empty() {
        return Err(SpecError::new(
            ErrorCode::InvalidMediaPath,
            "媒体文件名与相对路径不能为空",
        ));
    }
    let illegal_chars = [':', '*', '?', '"', '<', '>', '|'];
    if file_name
        .chars()
        .any(|c| illegal_chars.contains(&c) || c == '/' || c == '\\' || c.is_control())
    {
        return Err(SpecError::new(
            ErrorCode::InvalidMediaPath,
            format!("媒体文件名包含非法字符: {}", file_name),
        ));
    }
    if relative_path
        .chars()
        .any(|c| c.is_control() || illegal_chars.contains(&c))
    {
        return Err(SpecError::new(
            ErrorCode::InvalidMediaPath,
            format!("媒体相对路径包含非法字符: {}", relative_path),
        ));
    }
    if relative_path.starts_with('/') || relative_path.starts_with('\\') {
        return Err(SpecError::new(
            ErrorCode::InvalidMediaPath,
            format!("媒体相对路径不能为绝对路径: {}", relative_path),
        ));
    }
    for segment in relative_path.split(['/', '\\']) {
        if segment == ".." {
            return Err(SpecError::new(
                ErrorCode::InvalidMediaPath,
                format!("媒体相对路径禁止目录穿越: {}", relative_path),
            ));
        }
    }
    Ok(())
}

pub fn validate_sha256_hex(checksum: &str) -> bool {
    checksum.len() == 64 && checksum.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn validate_archive(archive: &ArchiveSpec) -> ArchiveValidationReport {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut track_counts_by_kind: BTreeMap<TrackKind, usize> = BTreeMap::new();
    let mut referenced_media_ids: BTreeSet<String> = BTreeSet::new();
    let mut seen_track_ids: BTreeSet<String> = BTreeSet::new();
    let mut seen_event_ids: BTreeSet<String> = BTreeSet::new();
    let mut total_events = 0usize;

    let xml_node_count = match validate_xml_tree(&archive.root_node) {
        Ok(c) => c,
        Err(err) => {
            errors.push(err);
            0
        }
    };

    if !is_supported_sample_rate(archive.sample_rate_hz) {
        errors.push(SpecError::new(
            ErrorCode::InvalidSampleRate,
            format!("导出工程采样率不支持: {} Hz", archive.sample_rate_hz),
        ));
    }
    if archive.ppq_resolution == 0 {
        errors.push(SpecError::new(
            ErrorCode::InvalidPpqResolution,
            "导出工程 PPQ 分辨率必须大于 0",
        ));
    }

    for (pool_key, media) in &archive.media_pool {
        if pool_key != &media.media_id || media.media_id.trim().is_empty() {
            errors.push(SpecError::new(
                ErrorCode::InvalidMediaSpec,
                format!("媒体池键名与媒体编号不一致: {}", pool_key),
            ));
        }
        if let Err(err) = validate_media_path(&media.file_name, &media.relative_path) {
            errors.push(err);
        }
        if !is_supported_sample_rate(media.sample_rate_hz) {
            errors.push(SpecError::new(
                ErrorCode::InvalidSampleRate,
                format!(
                    "媒体 {} 采样率不支持: {} Hz",
                    media.media_id, media.sample_rate_hz
                ),
            ));
        }
        if media.channel_count == 0 || media.channel_count > MAX_CHANNEL_COUNT {
            errors.push(SpecError::new(
                ErrorCode::InvalidMediaSpec,
                format!(
                    "媒体 {} 声道数超出范围: {}",
                    media.media_id, media.channel_count
                ),
            ));
        }
        if !is_supported_bit_depth(media.bit_depth) {
            errors.push(SpecError::new(
                ErrorCode::InvalidMediaSpec,
                format!("媒体 {} 位深不支持: {}", media.media_id, media.bit_depth),
            ));
        }
        if media.duration_samples == 0 {
            errors.push(SpecError::new(
                ErrorCode::InvalidMediaSpec,
                format!("媒体 {} 时长必须大于 0 采样点", media.media_id),
            ));
        }
        if let Some(ref hash) = media.checksum_sha256
            && !validate_sha256_hex(hash)
        {
            errors.push(SpecError::new(
                ErrorCode::InvalidMediaSpec,
                format!("媒体 {} 的 SHA-256 校验和格式无效", media.media_id),
            ));
        }
        if media.outside_project_dir {
            warnings.push(SpecWarning::new(
                WarningCode::ExternalMediaReference,
                format!(
                    "媒体 {} 引用了外部文件: {}",
                    media.media_id, media.relative_path
                ),
            ));
        }
    }

    for track in &archive.tracks {
        if track.track_id.trim().is_empty() || track.name.trim().is_empty() {
            errors.push(SpecError::new(
                ErrorCode::InvalidTrackConfig,
                "音轨编号与音轨名称不能为空",
            ));
        } else if !seen_track_ids.insert(track.track_id.clone()) {
            errors.push(SpecError::new(
                ErrorCode::DuplicateTrackId,
                format!("存在重复的音轨编号: {}", track.track_id),
            ));
        }
        *track_counts_by_kind.entry(track.kind).or_insert(0) += 1;

        if track.kind == TrackKind::Audio
            && (track.channel_count == 0 || track.channel_count > MAX_CHANNEL_COUNT)
        {
            errors.push(SpecError::new(
                ErrorCode::InvalidTrackConfig,
                format!(
                    "音频轨 {} 声道数超出范围: {}",
                    track.track_id, track.channel_count
                ),
            ));
        }
        if track.volume_db_milli < MIN_VOLUME_DB_MILLI
            || track.volume_db_milli > MAX_VOLUME_DB_MILLI
        {
            errors.push(SpecError::new(
                ErrorCode::InvalidTrackConfig,
                format!(
                    "音轨 {} 音量超出范围: {} 毫 dB",
                    track.track_id, track.volume_db_milli
                ),
            ));
        }
        if track.pan_milli < MIN_PAN_MILLI || track.pan_milli > MAX_PAN_MILLI {
            errors.push(SpecError::new(
                ErrorCode::InvalidTrackConfig,
                format!("音轨 {} 声像超出范围: {}", track.track_id, track.pan_milli),
            ));
        }
        if track.time_base != archive.default_time_base {
            warnings.push(SpecWarning::new(
                WarningCode::TimeBaseDiffersFromArchive,
                format!("音轨 {} 的时间基与工程默认时间基不同", track.track_id),
            ));
        }

        let mut linear_intervals: Vec<(u64, u64, &str)> = Vec::new();
        for event in &track.events {
            total_events += 1;
            if event.event_id.trim().is_empty() || event.name.trim().is_empty() {
                errors.push(SpecError::new(
                    ErrorCode::InvalidEventConfig,
                    format!("音轨 {} 存在空编号或空名称的事件", track.track_id),
                ));
            } else if !seen_event_ids.insert(event.event_id.clone()) {
                errors.push(SpecError::new(
                    ErrorCode::DuplicateEventId,
                    format!("存在重复的事件编号: {}", event.event_id),
                ));
            }
            if matches!(event.kind, EventKind::AudioClip | EventKind::MidiPart) && event.length == 0
            {
                errors.push(SpecError::new(
                    ErrorCode::InvalidEventConfig,
                    format!("事件 {} 长度必须大于 0", event.event_id),
                ));
            }
            if event.fade_in_samples.saturating_add(event.fade_out_samples) > event.length
                && event.kind == EventKind::AudioClip
                && event.time_base == TimeBaseKind::Linear
            {
                errors.push(SpecError::new(
                    ErrorCode::InvalidEventConfig,
                    format!("音频事件 {} 淡入淡出长度之和超过事件总长度", event.event_id),
                ));
            }
            if event.kind == EventKind::AudioClip && event.time_base == TimeBaseKind::Linear {
                let end = event.start_pos.saturating_add(event.length);
                linear_intervals.push((event.start_pos, end, &event.event_id));
            }

            if event.kind == EventKind::AudioClip {
                match &event.media_ref_id {
                    None => {
                        errors.push(SpecError::new(
                            ErrorCode::MissingMediaReference,
                            format!("音频事件 {} 缺少媒体引用编号", event.event_id),
                        ));
                    }
                    Some(media_id) => {
                        referenced_media_ids.insert(media_id.clone());
                        match archive.media_pool.get(media_id) {
                            None => {
                                errors.push(SpecError::new(
                                    ErrorCode::MissingMediaReference,
                                    format!(
                                        "音频事件 {} 引用的媒体 {} 不在媒体池中",
                                        event.event_id, media_id
                                    ),
                                ));
                            }
                            Some(media) => {
                                if media.sample_rate_hz != archive.sample_rate_hz {
                                    errors.push(SpecError::new(
                                        ErrorCode::SampleRateMismatch,
                                        format!(
                                            "音频事件 {} 引用媒体 {} 采样率 ({} Hz) 与工程 ({} Hz) 不一致",
                                            event.event_id,
                                            media_id,
                                            media.sample_rate_hz,
                                            archive.sample_rate_hz
                                        ),
                                    ));
                                }
                                if track.kind == TrackKind::Audio
                                    && media.channel_count != track.channel_count
                                {
                                    errors.push(SpecError::new(
                                        ErrorCode::ChannelCountMismatch,
                                        format!(
                                            "音频事件 {} 引用媒体 {} 声道数 ({}) 与音轨 ({}) 不一致",
                                            event.event_id,
                                            media_id,
                                            media.channel_count,
                                            track.channel_count
                                        ),
                                    ));
                                }
                                if event.time_base == TimeBaseKind::Linear {
                                    let required = event.offset.saturating_add(event.length);
                                    if required > media.duration_samples {
                                        errors.push(SpecError::new(
                                            ErrorCode::MediaRangeExceeded,
                                            format!(
                                                "音频事件 {} 引用范围 ({}) 超出媒体 {} 总时长 ({})",
                                                event.event_id,
                                                required,
                                                media_id,
                                                media.duration_samples
                                            ),
                                        ));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        linear_intervals.sort_by_key(|item| (item.0, item.1));
        for pair in linear_intervals.windows(2) {
            if pair[1].0 < pair[0].1 {
                warnings.push(SpecWarning::new(
                    WarningCode::EventOverlapDetected,
                    format!(
                        "音轨 {} 中事件 {} 与 {} 存在时间重叠",
                        track.track_id, pair[0].2, pair[1].2
                    ),
                ));
            }
        }
    }

    let mut orphan_media_ids = BTreeSet::new();
    for media_id in archive.media_pool.keys() {
        if !referenced_media_ids.contains(media_id) {
            orphan_media_ids.insert(media_id.clone());
            warnings.push(SpecWarning::new(
                WarningCode::OrphanMediaEntry,
                format!("媒体池中存在未被引用的孤立媒体: {}", media_id),
            ));
        }
    }

    ArchiveValidationReport {
        is_valid: errors.is_empty(),
        xml_node_count,
        track_count: archive.tracks.len(),
        event_count: total_events,
        media_count: archive.media_pool.len(),
        track_counts_by_kind,
        referenced_media_ids,
        orphan_media_ids,
        errors,
        warnings,
    }
}

pub fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn unescape_xml(input: &str) -> Result<String, SpecError> {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let after = &rest[pos..];
        if let Some(semi) = after.find(';') {
            let entity = &after[..=semi];
            match entity {
                "&amp;" => out.push('&'),
                "&lt;" => out.push('<'),
                "&gt;" => out.push('>'),
                "&quot;" => out.push('"'),
                "&apos;" => out.push('\''),
                _ => {
                    return Err(SpecError::new(
                        ErrorCode::InvalidXmlEscape,
                        format!("未知的 XML 转义实体: {}", entity),
                    ));
                }
            }
            rest = &after[semi + 1..];
        } else {
            return Err(SpecError::new(
                ErrorCode::InvalidXmlEscape,
                "XML 转义实体缺少结束分号",
            ));
        }
    }
    out.push_str(rest);
    Ok(out)
}

pub fn export_node_xml(node: &XmlNode, indent_level: usize) -> String {
    let mut out = String::new();
    let indent = "  ".repeat(indent_level);
    let tag = node.kind.tag_name();
    out.push_str(&indent);
    out.push('<');
    out.push_str(tag);
    out.push_str(" name=\"");
    out.push_str(&escape_xml(&node.name));
    out.push('"');
    if let Some(ref cls) = node.class_name {
        out.push_str(" class=\"");
        out.push_str(&escape_xml(cls));
        out.push('"');
    }
    for (k, v) in &node.attributes {
        out.push(' ');
        out.push_str(&escape_xml(k));
        out.push_str("=\"");
        out.push_str(&escape_xml(v));
        out.push('"');
    }
    if node.children.is_empty() && node.value.is_none() {
        out.push_str("/>\n");
    } else if node.children.is_empty() {
        out.push('>');
        if let Some(ref val) = node.value {
            out.push_str(&escape_xml(val));
        }
        out.push_str("</");
        out.push_str(tag);
        out.push_str(">\n");
    } else {
        out.push_str(">\n");
        for child in &node.children {
            out.push_str(&export_node_xml(child, indent_level + 1));
        }
        out.push_str(&indent);
        out.push_str("</");
        out.push_str(tag);
        out.push_str(">\n");
    }
    out
}

#[cfg(test)]
mod tests;
