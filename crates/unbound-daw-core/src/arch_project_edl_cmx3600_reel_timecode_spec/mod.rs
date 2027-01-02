use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EdlFrameRate {
    Fps24,
    Fps25,
    Fps2997Df,
    Fps2997Ndf,
    Fps30,
    Fps5994Df,
    Fps5994Ndf,
}

impl EdlFrameRate {
    pub fn nominal_fps(self) -> u64 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Df | Self::Fps2997Ndf | Self::Fps30 => 30,
            Self::Fps5994Df | Self::Fps5994Ndf => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Df | Self::Fps5994Df)
    }

    pub fn drop_frames_per_minute(self) -> u64 {
        match self {
            Self::Fps2997Df => 2,
            Self::Fps5994Df => 4,
            Self::Fps24 | Self::Fps25 | Self::Fps2997Ndf | Self::Fps30 | Self::Fps5994Ndf => 0,
        }
    }

    pub fn frames_per_day(self) -> u64 {
        let nominal = self.nominal_fps();
        let drop_per_min = self.drop_frames_per_minute();
        let total_minutes = 24_u64 * 60;
        let dropped_minutes = total_minutes - (total_minutes / 10);
        total_minutes * 60 * nominal - dropped_minutes * drop_per_min
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fps24 => "24 fps",
            Self::Fps25 => "25 fps",
            Self::Fps2997Df => "29.97 fps DF",
            Self::Fps2997Ndf => "29.97 fps NDF",
            Self::Fps30 => "30 fps",
            Self::Fps5994Df => "59.94 fps DF",
            Self::Fps5994Ndf => "59.94 fps NDF",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FrameCodeMode {
    DropFrame,
    NonDropFrame,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub drop_frame: bool,
}

impl Timecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        drop_frame: bool,
    ) -> Result<Self, EdlError> {
        if hours >= 24 {
            return Err(EdlError::InvalidTimecode {
                raw: format!("{hours:02}:{minutes:02}:{seconds:02}:{frames:02}"),
                reason: "小时必须位于 00 至 23 之间".to_string(),
            });
        }
        if minutes >= 60 {
            return Err(EdlError::InvalidTimecode {
                raw: format!("{hours:02}:{minutes:02}:{seconds:02}:{frames:02}"),
                reason: "分钟必须位于 00 至 59 之间".to_string(),
            });
        }
        if seconds >= 60 {
            return Err(EdlError::InvalidTimecode {
                raw: format!("{hours:02}:{minutes:02}:{seconds:02}:{frames:02}"),
                reason: "秒数必须位于 00 至 59 之间".to_string(),
            });
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame,
        })
    }

    pub fn parse(raw: &str) -> Result<Self, EdlError> {
        let trimmed = raw.trim();
        if trimmed.len() != 11 {
            return Err(EdlError::InvalidTimecode {
                raw: trimmed.to_string(),
                reason: "时间码长度必须为 11 个字符（HH:MM:SS:FF 或 HH:MM:SS;FF）".to_string(),
            });
        }
        let bytes = trimmed.as_bytes();
        if bytes[2] != b':' || bytes[5] != b':' {
            return Err(EdlError::InvalidTimecode {
                raw: trimmed.to_string(),
                reason: "时间码时分秒分隔符必须为冒号".to_string(),
            });
        }
        let drop_frame = match bytes[8] {
            b':' => false,
            b';' => true,
            _ => {
                return Err(EdlError::InvalidTimecode {
                    raw: trimmed.to_string(),
                    reason: "时间码帧分隔符必须为冒号（NDF）或分号（DF）".to_string(),
                });
            }
        };
        let hours = parse_two_digits(&trimmed[0..2], trimmed)?;
        let minutes = parse_two_digits(&trimmed[3..5], trimmed)?;
        let seconds = parse_two_digits(&trimmed[6..8], trimmed)?;
        let frames = parse_two_digits(&trimmed[9..11], trimmed)?;
        Self::new(hours, minutes, seconds, frames, drop_frame)
    }

    pub fn validate_for_rate(self, rate: EdlFrameRate) -> Result<(), EdlError> {
        let nominal = rate.nominal_fps();
        if u64::from(self.frames) >= nominal {
            return Err(EdlError::InvalidTimecode {
                raw: self.to_string(),
                reason: format!(
                    "帧数 {} 超出 {} 的合法范围 0..{}",
                    self.frames,
                    rate.label(),
                    nominal
                ),
            });
        }
        if rate.is_drop_frame() {
            let drop_count = rate.drop_frames_per_minute();
            if self.seconds == 0 && self.minutes % 10 != 0 && u64::from(self.frames) < drop_count {
                return Err(EdlError::InvalidTimecode {
                    raw: self.to_string(),
                    reason: format!(
                        "{} 在非整十分钟的 00 秒跳帧，不允许出现帧号 {:02}",
                        rate.label(),
                        self.frames
                    ),
                });
            }
        }
        Ok(())
    }

    pub fn to_frame_index(self, rate: EdlFrameRate) -> Result<u64, EdlError> {
        self.validate_for_rate(rate)?;
        let nominal = rate.nominal_fps();
        let total_minutes = u64::from(self.hours) * 60 + u64::from(self.minutes);
        let raw_frames = total_minutes * 60 * nominal
            + u64::from(self.seconds) * nominal
            + u64::from(self.frames);
        if rate.is_drop_frame() {
            let drop_count = rate.drop_frames_per_minute();
            let dropped = drop_count * (total_minutes - total_minutes / 10);
            Ok(raw_frames - dropped)
        } else {
            Ok(raw_frames)
        }
    }

    pub fn from_frame_index(frame: u64, rate: EdlFrameRate) -> Result<Self, EdlError> {
        let per_day = rate.frames_per_day();
        let wrapped = frame % per_day;
        let nominal = rate.nominal_fps();
        let adjusted = if rate.is_drop_frame() {
            let drop_count = rate.drop_frames_per_minute();
            let frames_per_min = nominal * 60;
            let frames_per_10min = frames_per_min * 10 - drop_count * 9;
            let d = wrapped / frames_per_10min;
            let m = wrapped % frames_per_10min;
            let extra = if m < drop_count {
                0
            } else {
                (m - drop_count) / (frames_per_min - drop_count)
            };
            wrapped + drop_count * 9 * d + drop_count * extra
        } else {
            wrapped
        };

        let frames = (adjusted % nominal) as u8;
        let total_seconds = adjusted / nominal;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours = ((total_minutes / 60) % 24) as u8;
        Self::new(hours, minutes, seconds, frames, rate.is_drop_frame())
    }

    pub fn convert_rate(
        self,
        from_rate: EdlFrameRate,
        to_rate: EdlFrameRate,
    ) -> Result<Self, EdlError> {
        let frame_idx = self.to_frame_index(from_rate)?;
        Self::from_frame_index(frame_idx, to_rate)
    }

    pub fn span_frames(
        start: Self,
        end: Self,
        rate: EdlFrameRate,
        allow_midnight_rollover: bool,
    ) -> Result<(u64, bool), EdlError> {
        let start_frame = start.to_frame_index(rate)?;
        let end_frame = end.to_frame_index(rate)?;
        if end_frame >= start_frame {
            Ok((end_frame - start_frame, false))
        } else if allow_midnight_rollover {
            let per_day = rate.frames_per_day();
            Ok((per_day - start_frame + end_frame, true))
        } else {
            Err(EdlError::MidnightRolloverDisallowed {
                start: start.to_string(),
                end: end.to_string(),
            })
        }
    }
}

impl fmt::Display for Timecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sep = if self.drop_frame { ';' } else { ':' };
        write!(
            f,
            "{:02}:{:02}:{:02}{sep}{:02}",
            self.hours, self.minutes, self.seconds, self.frames
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EdlAudioChannel {
    A1,
    A2,
    A3,
    A4,
}

impl EdlAudioChannel {
    pub fn label(self) -> &'static str {
        match self {
            Self::A1 => "A1",
            Self::A2 => "A2",
            Self::A3 => "A3",
            Self::A4 => "A4",
        }
    }

    pub fn parse_track_token(raw: &str) -> Result<BTreeSet<Self>, EdlError> {
        let upper = raw.trim().to_ascii_uppercase();
        if upper.is_empty() {
            return Err(EdlError::InvalidChannelToken {
                token: raw.to_string(),
                reason: "通道标记不能为空".to_string(),
            });
        }
        if upper == "V" {
            return Ok(BTreeSet::new());
        }
        if upper == "AA" {
            let mut set = BTreeSet::new();
            set.insert(Self::A1);
            set.insert(Self::A2);
            return Ok(set);
        }
        if upper == "AA/V" || upper == "AAV" {
            let mut set = BTreeSet::new();
            set.insert(Self::A1);
            set.insert(Self::A2);
            return Ok(set);
        }

        let cleaned = upper.replace('/', "");
        let bytes = cleaned.as_bytes();
        let mut idx = 0;
        let mut channels = BTreeSet::new();
        while idx < bytes.len() {
            match bytes[idx] {
                b'V' => {
                    idx += 1;
                }
                b'A' => {
                    if idx + 1 >= bytes.len() {
                        return Err(EdlError::InvalidChannelToken {
                            token: raw.to_string(),
                            reason: "音频通道标记缺少编号（仅支持 A1–A4）".to_string(),
                        });
                    }
                    let ch = match bytes[idx + 1] {
                        b'1' => Self::A1,
                        b'2' => Self::A2,
                        b'3' => Self::A3,
                        b'4' => Self::A4,
                        other => {
                            return Err(EdlError::InvalidChannelToken {
                                token: raw.to_string(),
                                reason: format!(
                                    "不支持的音频通道编号 '{}'（仅支持 A1–A4）",
                                    other as char
                                ),
                            });
                        }
                    };
                    channels.insert(ch);
                    idx += 2;
                }
                _ => {
                    return Err(EdlError::InvalidChannelToken {
                        token: raw.to_string(),
                        reason: "包含未知通道字符，仅支持 V 及 A1–A4".to_string(),
                    });
                }
            }
        }
        Ok(channels)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EdlEditType {
    Cut,
    Dissolve { duration_frames: u32 },
}

impl EdlEditType {
    pub fn label(self) -> String {
        match self {
            Self::Cut => "Cut".to_string(),
            Self::Dissolve { duration_frames } => format!("Dissolve({duration_frames:03})"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdlEvent {
    pub event_number: u32,
    pub reel: String,
    pub track_raw: String,
    pub audio_channels: BTreeSet<EdlAudioChannel>,
    pub edit_type: EdlEditType,
    pub source_in: Timecode,
    pub source_out: Timecode,
    pub record_in: Timecode,
    pub record_out: Timecode,
    pub clip_name: Option<String>,
    pub comments: Vec<String>,
    pub line_number: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdlDocument {
    pub title: Option<String>,
    pub fcm: Option<FrameCodeMode>,
    pub frame_rate: EdlFrameRate,
    pub events: Vec<EdlEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaAssetSpec {
    pub clip_name: String,
    pub reel: Option<String>,
    pub start_tc: Timecode,
    pub duration_frames: u64,
    pub available_channels: BTreeSet<EdlAudioChannel>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConformOptions {
    pub allow_midnight_rollover: bool,
    pub require_clip_name: bool,
    pub max_event_span_frames: Option<u64>,
}

impl Default for ConformOptions {
    fn default() -> Self {
        Self {
            allow_midnight_rollover: true,
            require_clip_name: true,
            max_event_span_frames: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConformIssueKind {
    OfflineMedia,
    SourceRangeOutOfBounds,
    DurationMismatch,
    MidnightRollover,
    ChannelOverlapConflict,
    MissingClipName,
    MissingChannel,
    DuplicateEventNumber,
    SpanExceedsLimit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConformIssue {
    pub kind: ConformIssueKind,
    pub event_number: u32,
    pub clip_name: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConformPlacement {
    pub event_number: u32,
    pub reel: String,
    pub clip_name: String,
    pub audio_channels: BTreeSet<EdlAudioChannel>,
    pub edit_type: EdlEditType,
    pub source_in_frame: u64,
    pub source_out_frame: u64,
    pub record_in_frame: u64,
    pub record_out_frame: u64,
    pub duration_frames: u64,
    pub crossed_midnight: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConformReport {
    pub frame_rate: EdlFrameRate,
    pub placements: Vec<ConformPlacement>,
    pub issues: Vec<ConformIssue>,
    pub offline_clips: BTreeSet<String>,
    pub conflict_event_numbers: BTreeSet<u32>,
    pub total_events: usize,
    pub matched_events: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EdlError {
    EmptyDocument,
    InvalidEventNumber {
        line: usize,
        raw: String,
    },
    InvalidReel {
        line: usize,
        raw: String,
    },
    InvalidChannelToken {
        token: String,
        reason: String,
    },
    InvalidEditType {
        line: usize,
        raw: String,
        reason: String,
    },
    InvalidTimecode {
        raw: String,
        reason: String,
    },
    InvalidEventFormat {
        line: usize,
        reason: String,
    },
    OrphanClipName {
        line: usize,
    },
    EmptyClipName {
        line: usize,
    },
    UnknownFcmMode {
        line: usize,
        raw: String,
    },
    MidnightRolloverDisallowed {
        start: String,
        end: String,
    },
}

impl fmt::Display for EdlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDocument => write!(f, "EDL 文档内容为空"),
            Self::InvalidEventNumber { line, raw } => {
                write!(f, "第 {line} 行事件编号非法：'{raw}'")
            }
            Self::InvalidReel { line, raw } => {
                write!(f, "第 {line} 行卷号非法：'{raw}'")
            }
            Self::InvalidChannelToken { token, reason } => {
                write!(f, "通道标记 '{token}' 无效：{reason}")
            }
            Self::InvalidEditType { line, raw, reason } => {
                write!(f, "第 {line} 行剪辑类型 '{raw}' 无效：{reason}")
            }
            Self::InvalidTimecode { raw, reason } => {
                write!(f, "时间码 '{raw}' 无效：{reason}")
            }
            Self::InvalidEventFormat { line, reason } => {
                write!(f, "第 {line} 行 EDL 事件格式错误：{reason}")
            }
            Self::OrphanClipName { line } => {
                write!(f, "第 {line} 行存在未关联事件的 FROM CLIP NAME 注释")
            }
            Self::EmptyClipName { line } => {
                write!(f, "第 {line} 行 FROM CLIP NAME 注释内容为空")
            }
            Self::UnknownFcmMode { line, raw } => {
                write!(f, "第 {line} 行未知的 FCM 模式：'{raw}'")
            }
            Self::MidnightRolloverDisallowed { start, end } => {
                write!(f, "不允许午夜跨零点时间码区间：{start} -> {end}")
            }
        }
    }
}

pub fn parse_cmx3600_edl(input: &str, default_rate: EdlFrameRate) -> Result<EdlDocument, EdlError> {
    if input.trim().is_empty() {
        return Err(EdlError::EmptyDocument);
    }

    let mut title = None;
    let mut fcm = None;
    let mut events: Vec<EdlEvent> = Vec::new();

    for (idx, raw_line) in input.lines().enumerate() {
        let line_number = idx + 1;
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("TITLE:") {
            title = Some(rest.trim().to_string());
            continue;
        }
        if let Some(rest) = line.strip_prefix("FCM:") {
            let mode_raw = rest.trim().to_ascii_uppercase();
            let parsed = match mode_raw.as_str() {
                "DROP FRAME" => FrameCodeMode::DropFrame,
                "NON-DROP FRAME" => FrameCodeMode::NonDropFrame,
                _ => {
                    return Err(EdlError::UnknownFcmMode {
                        line: line_number,
                        raw: rest.trim().to_string(),
                    });
                }
            };
            fcm = Some(parsed);
            continue;
        }
        if let Some(comment_body) = line.strip_prefix('*') {
            let body = comment_body.trim();
            if let Some(clip_rest) = body.strip_prefix("FROM CLIP NAME:") {
                let clip_name = clip_rest.trim();
                if clip_name.is_empty() {
                    return Err(EdlError::EmptyClipName { line: line_number });
                }
                let last_event = events
                    .last_mut()
                    .ok_or(EdlError::OrphanClipName { line: line_number })?;
                last_event.clip_name = Some(clip_name.to_string());
            } else if let Some(last_event) = events.last_mut() {
                last_event.comments.push(body.to_string());
            }
            continue;
        }

        let event = parse_event_line(line, line_number)?;
        events.push(event);
    }

    let frame_rate = match (fcm, default_rate) {
        (Some(FrameCodeMode::DropFrame), EdlFrameRate::Fps2997Ndf) => EdlFrameRate::Fps2997Df,
        (Some(FrameCodeMode::DropFrame), EdlFrameRate::Fps5994Ndf) => EdlFrameRate::Fps5994Df,
        (Some(FrameCodeMode::NonDropFrame), EdlFrameRate::Fps2997Df) => EdlFrameRate::Fps2997Ndf,
        (Some(FrameCodeMode::NonDropFrame), EdlFrameRate::Fps5994Df) => EdlFrameRate::Fps5994Ndf,
        _ => default_rate,
    };

    for event in &events {
        event.source_in.validate_for_rate(frame_rate)?;
        event.source_out.validate_for_rate(frame_rate)?;
        event.record_in.validate_for_rate(frame_rate)?;
        event.record_out.validate_for_rate(frame_rate)?;
    }

    Ok(EdlDocument {
        title,
        fcm,
        frame_rate,
        events,
    })
}

pub fn plan_audio_conform(
    edl: &EdlDocument,
    available_media: &BTreeMap<String, MediaAssetSpec>,
    options: &ConformOptions,
) -> Result<ConformReport, EdlError> {
    let mut placements = Vec::new();
    let mut issues = Vec::new();
    let mut offline_clips = BTreeSet::new();
    let mut conflict_event_numbers = BTreeSet::new();
    let mut seen_event_numbers = BTreeSet::new();
    let mut intervals_by_channel: BTreeMap<EdlAudioChannel, Vec<(u64, u64, u32)>> = BTreeMap::new();

    for event in &edl.events {
        if !seen_event_numbers.insert(event.event_number) {
            conflict_event_numbers.insert(event.event_number);
            issues.push(ConformIssue {
                kind: ConformIssueKind::DuplicateEventNumber,
                event_number: event.event_number,
                clip_name: event.clip_name.clone(),
                message: format!("事件编号 {:03} 重复出现", event.event_number),
            });
        }

        if event.audio_channels.is_empty() {
            continue;
        }

        let (src_span, src_crossed) = Timecode::span_frames(
            event.source_in,
            event.source_out,
            edl.frame_rate,
            options.allow_midnight_rollover,
        )?;
        let (rec_span, rec_crossed) = Timecode::span_frames(
            event.record_in,
            event.record_out,
            edl.frame_rate,
            options.allow_midnight_rollover,
        )?;
        let crossed_midnight = src_crossed || rec_crossed;
        if crossed_midnight {
            issues.push(ConformIssue {
                kind: ConformIssueKind::MidnightRollover,
                event_number: event.event_number,
                clip_name: event.clip_name.clone(),
                message: format!("事件 {:03} 存在午夜跨零点时间码", event.event_number),
            });
        }

        if let Some(max_span) = options.max_event_span_frames
            && (src_span > max_span || rec_span > max_span)
        {
            conflict_event_numbers.insert(event.event_number);
            issues.push(ConformIssue {
                kind: ConformIssueKind::SpanExceedsLimit,
                event_number: event.event_number,
                clip_name: event.clip_name.clone(),
                message: format!(
                    "事件 {:03} 时长超出上限 {} 帧（源 {} 帧，记录 {} 帧）",
                    event.event_number, max_span, src_span, rec_span
                ),
            });
        }

        if src_span != rec_span {
            conflict_event_numbers.insert(event.event_number);
            issues.push(ConformIssue {
                kind: ConformIssueKind::DurationMismatch,
                event_number: event.event_number,
                clip_name: event.clip_name.clone(),
                message: format!(
                    "事件 {:03} 源时长（{} 帧）与记录时长（{} 帧）不一致",
                    event.event_number, src_span, rec_span
                ),
            });
        }

        let record_in_frame = event.record_in.to_frame_index(edl.frame_rate)?;
        let record_out_frame = record_in_frame + rec_span;
        let source_in_frame = event.source_in.to_frame_index(edl.frame_rate)?;
        let source_out_frame = source_in_frame + src_span;

        for &ch in &event.audio_channels {
            let existing = intervals_by_channel.entry(ch).or_default();
            for &(prev_start, prev_end, prev_ev) in existing.iter() {
                let overlaps = record_in_frame < prev_end && prev_start < record_out_frame;
                if overlaps {
                    conflict_event_numbers.insert(prev_ev);
                    conflict_event_numbers.insert(event.event_number);
                    issues.push(ConformIssue {
                        kind: ConformIssueKind::ChannelOverlapConflict,
                        event_number: event.event_number,
                        clip_name: event.clip_name.clone(),
                        message: format!(
                            "通道 {} 上事件 {:03} 与事件 {:03} 记录区间重叠",
                            ch.label(),
                            event.event_number,
                            prev_ev
                        ),
                    });
                }
            }
            existing.push((record_in_frame, record_out_frame, event.event_number));
        }

        let clip_name = match &event.clip_name {
            Some(name) => name.clone(),
            None => {
                if options.require_clip_name {
                    conflict_event_numbers.insert(event.event_number);
                    issues.push(ConformIssue {
                        kind: ConformIssueKind::MissingClipName,
                        event_number: event.event_number,
                        clip_name: None,
                        message: format!(
                            "事件 {:03} 缺少 FROM CLIP NAME 注释，无法精确重套",
                            event.event_number
                        ),
                    });
                }
                offline_clips.insert(event.reel.clone());
                continue;
            }
        };

        let asset = match available_media.get(&clip_name) {
            Some(found) => found,
            None => {
                offline_clips.insert(clip_name.clone());
                conflict_event_numbers.insert(event.event_number);
                issues.push(ConformIssue {
                    kind: ConformIssueKind::OfflineMedia,
                    event_number: event.event_number,
                    clip_name: Some(clip_name.clone()),
                    message: format!(
                        "事件 {:03} 引用素材 '{clip_name}' 离线或缺失",
                        event.event_number
                    ),
                });
                continue;
            }
        };

        let asset_start = asset.start_tc.to_frame_index(edl.frame_rate)?;
        let (rel_start, _) = Timecode::span_frames(
            asset.start_tc,
            event.source_in,
            edl.frame_rate,
            options.allow_midnight_rollover,
        )?;
        let rel_end = rel_start + src_span;
        if source_in_frame < asset_start && !options.allow_midnight_rollover
            || rel_end > asset.duration_frames
        {
            conflict_event_numbers.insert(event.event_number);
            issues.push(ConformIssue {
                kind: ConformIssueKind::SourceRangeOutOfBounds,
                event_number: event.event_number,
                clip_name: Some(clip_name.clone()),
                message: format!(
                    "事件 {:03} 源区间超出素材 '{clip_name}' 可用长度 {} 帧",
                    event.event_number, asset.duration_frames
                ),
            });
            continue;
        }

        let mut missing_channels = Vec::new();
        for &ch in &event.audio_channels {
            if !asset.available_channels.contains(&ch) {
                missing_channels.push(ch.label());
            }
        }
        if !missing_channels.is_empty() {
            conflict_event_numbers.insert(event.event_number);
            issues.push(ConformIssue {
                kind: ConformIssueKind::MissingChannel,
                event_number: event.event_number,
                clip_name: Some(clip_name.clone()),
                message: format!(
                    "事件 {:03} 素材 '{clip_name}' 缺少音频通道：{}",
                    event.event_number,
                    missing_channels.join(", ")
                ),
            });
            continue;
        }

        placements.push(ConformPlacement {
            event_number: event.event_number,
            reel: event.reel.clone(),
            clip_name,
            audio_channels: event.audio_channels.clone(),
            edit_type: event.edit_type,
            source_in_frame,
            source_out_frame,
            record_in_frame,
            record_out_frame,
            duration_frames: rec_span,
            crossed_midnight,
        });
    }

    let matched_events = placements.len();
    let total_events = edl.events.len();

    Ok(ConformReport {
        frame_rate: edl.frame_rate,
        placements,
        issues,
        offline_clips,
        conflict_event_numbers,
        total_events,
        matched_events,
    })
}

fn parse_two_digits(segment: &str, full_raw: &str) -> Result<u8, EdlError> {
    let value = segment
        .parse::<u8>()
        .map_err(|_| EdlError::InvalidTimecode {
            raw: full_raw.to_string(),
            reason: format!("数字字段 '{segment}' 无法解析为两位整数"),
        })?;
    Ok(value)
}

fn validate_reel(reel: &str, line: usize) -> Result<(), EdlError> {
    if reel.is_empty() || reel.len() > 8 {
        return Err(EdlError::InvalidReel {
            line,
            raw: reel.to_string(),
        });
    }
    let valid = reel
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if !valid {
        return Err(EdlError::InvalidReel {
            line,
            raw: reel.to_string(),
        });
    }
    Ok(())
}

fn parse_event_line(line: &str, line_number: usize) -> Result<EdlEvent, EdlError> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    if tokens.len() < 8 {
        return Err(EdlError::InvalidEventFormat {
            line: line_number,
            reason: "事件行字段不足，至少需要编号、卷号、通道、剪辑类型与四个时间码".to_string(),
        });
    }

    let event_number = tokens[0]
        .parse::<u32>()
        .map_err(|_| EdlError::InvalidEventNumber {
            line: line_number,
            raw: tokens[0].to_string(),
        })?;
    if event_number == 0 {
        return Err(EdlError::InvalidEventNumber {
            line: line_number,
            raw: tokens[0].to_string(),
        });
    }

    let reel = tokens[1].to_string();
    validate_reel(&reel, line_number)?;

    let track_raw = tokens[2].to_string();
    let audio_channels = EdlAudioChannel::parse_track_token(&track_raw)?;

    let edit_token = tokens[3].to_ascii_uppercase();
    let (edit_type, tc_start_idx) = match edit_token.as_str() {
        "C" => (EdlEditType::Cut, 4),
        "D" => {
            if tokens.len() < 9 {
                return Err(EdlError::InvalidEditType {
                    line: line_number,
                    raw: tokens[3].to_string(),
                    reason: "Dissolve 类型缺少过渡帧数或时间码字段".to_string(),
                });
            }
            let duration_frames =
                tokens[4]
                    .parse::<u32>()
                    .map_err(|_| EdlError::InvalidEditType {
                        line: line_number,
                        raw: tokens[4].to_string(),
                        reason: "Dissolve 过渡帧数必须为正整数".to_string(),
                    })?;
            if duration_frames == 0 {
                return Err(EdlError::InvalidEditType {
                    line: line_number,
                    raw: tokens[4].to_string(),
                    reason: "Dissolve 过渡帧数必须大于 0".to_string(),
                });
            }
            (EdlEditType::Dissolve { duration_frames }, 5)
        }
        _ => {
            return Err(EdlError::InvalidEditType {
                line: line_number,
                raw: tokens[3].to_string(),
                reason: "仅支持 Cut（C）与 Dissolve（D）".to_string(),
            });
        }
    };

    if tokens.len() < tc_start_idx + 4 {
        return Err(EdlError::InvalidEventFormat {
            line: line_number,
            reason: "缺少源或记录出入点时间码".to_string(),
        });
    }

    let source_in = Timecode::parse(tokens[tc_start_idx])?;
    let source_out = Timecode::parse(tokens[tc_start_idx + 1])?;
    let record_in = Timecode::parse(tokens[tc_start_idx + 2])?;
    let record_out = Timecode::parse(tokens[tc_start_idx + 3])?;

    Ok(EdlEvent {
        event_number,
        reel,
        track_raw,
        audio_channels,
        edit_type,
        source_in,
        source_out,
        record_in,
        record_out,
        clip_name: None,
        comments: Vec::new(),
        line_number,
    })
}

#[cfg(test)]
mod tests;
